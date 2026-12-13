use crate::win_util::{run_powershell, CREATE_NO_WINDOW};
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO_SLUG: &str = "GonzaCass/LapiCleaner";
const ALLOWED_DL_PREFIX: &str = "https://github.com/GonzaCass/LapiCleaner/releases/download/";

#[derive(Debug, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub download_url: Option<String>,
    pub release_url: String,
    pub notes: String,
    pub published_at: String,
}

fn parse_semver(raw: &str) -> (u32, u32, u32) {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let mut parts = cleaned
        .split(['.', '-'])
        .take(3)
        .map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn check_for_updates() -> Result<UpdateInfo, String> {
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/{}/releases/latest' \
         -Headers @{{'User-Agent'='LapiCleaner/{}'; 'Accept'='application/vnd.github+json'}} -TimeoutSec 10; \
         $r | Select-Object tag_name, html_url, body, published_at, @{{N='assets';E={{@($_.assets | Select-Object name, size, browser_download_url)}}}} | ConvertTo-Json -Depth 4 -Compress",
        REPO_SLUG, CURRENT_VERSION
    );

    let (code, stdout, stderr) = run_powershell(&script)?;
    if code != 0 || stdout.is_empty() {
        return Err(if stderr.is_empty() {
            "No se pudo consultar GitHub Releases.".into()
        } else {
            format!("Error al consultar actualizaciones: {}", stderr)
        });
    }

    let val: serde_json::Value =
        serde_json::from_str(&stdout).map_err(|e| format!("Respuesta inválida: {}", e))?;

    let latest_tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(CURRENT_VERSION)
        .to_string();
    let release_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/GonzaCass/LapiCleaner/releases/latest")
        .to_string();
    let notes = val
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let published_at = val
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut asset_name = None;
    let mut asset_size = 0u64;
    let mut download_url = None;

    if let Some(assets) = val.get("assets").and_then(|a| a.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|s| s.as_str()).unwrap_or("");
            let url = a
                .get("browser_download_url")
                .and_then(|s| s.as_str())
                .unwrap_or("");
            if name.to_lowercase().ends_with(".exe") && url.starts_with(ALLOWED_DL_PREFIX) {
                asset_name = Some(name.to_string());
                asset_size = a.get("size").and_then(|n| n.as_u64()).unwrap_or(0);
                download_url = Some(url.to_string());
                break;
            }
        }
    }

    let update_available = parse_semver(&latest_tag) > parse_semver(CURRENT_VERSION);

    Ok(UpdateInfo {
        current_version: format!("v{}", CURRENT_VERSION),
        latest_version: latest_tag,
        update_available,
        asset_name,
        asset_size,
        download_url,
        release_url,
        notes,
        published_at,
    })
}

fn verify_pe_binary(path: &Path) -> Result<(), String> {
    let meta = fs::metadata(path).map_err(|e| format!("No se encontró el archivo descargado: {}", e))?;
    if meta.len() < 512 * 1024 {
        return Err("El ejecutable descargado está incompleto.".into());
    }
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 2];
    f.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != b"MZ" {
        return Err("El archivo descargado no es un ejecutable PE válido de Windows.".into());
    }
    Ok(())
}

pub fn download_and_schedule_install(download_url: &str) -> Result<String, String> {
    if !download_url.starts_with(ALLOWED_DL_PREFIX) || !download_url.to_lowercase().ends_with(".exe") {
        return Err("URL de actualización no autorizada.".into());
    }
    if download_url.contains('\'') || download_url.contains('"') || download_url.contains('`') {
        return Err("Caracteres inválidos en la URL de actualización.".into());
    }

    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "No se pudo determinar la carpeta del ejecutable.".to_string())?;
    let staged_exe = exe_dir.join("lapicleaner.update.exe");
    let staged_str = staged_exe.to_string_lossy().to_string();

    // Download via TLS 1.2+ PowerShell Invoke-WebRequest
    let dl_script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing -TimeoutSec 120",
        download_url,
        staged_str.replace('\'', "''")
    );
    let (code, _, stderr) = run_powershell(&dl_script)?;
    if code != 0 {
        let _ = fs::remove_file(&staged_exe);
        return Err(format!("Error al descargar actualización: {}", stderr));
    }

    if let Err(e) = verify_pe_binary(&staged_exe) {
        let _ = fs::remove_file(&staged_exe);
        return Err(e);
    }

    // Write tiny self-replacing batch helper in %TEMP%
    let bat_path = std::env::temp_dir().join(format!("lapicleaner_upd_{}.cmd", std::process::id()));
    let cur_str = current_exe.to_string_lossy().to_string();
    let bat_body = format!(
        "@echo off\r\n\
         ping 127.0.0.1 -n 2 >nul\r\n\
         :retry\r\n\
         move /Y \"{}\" \"{}\" >nul 2>&1\r\n\
         if errorlevel 1 (\r\n\
           ping 127.0.0.1 -n 2 >nul\r\n\
           goto retry\r\n\
         )\r\n\
         start \"\" \"{}\"\r\n\
         del \"%~f0\" >nul 2>&1\r\n",
        staged_str, cur_str, cur_str
    );
    fs::write(&bat_path, bat_body.as_bytes()).map_err(|e| e.to_string())?;

    Command::new("cmd.exe")
        .args(["/C", &bat_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo iniciar el instalador de actualización: {}", e))?;

    Ok("Actualización descargada. Reiniciando LapiCleaner...".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_semver() {
        assert_eq!(parse_semver("v1.1.0"), (1, 1, 0));
        assert_eq!(parse_semver("1.2.3"), (1, 2, 3));
        assert!(parse_semver("v1.2.0") > parse_semver("1.1.0"));
        assert!(!(parse_semver("v1.1.0") > parse_semver("1.1.0")));
    }
}
