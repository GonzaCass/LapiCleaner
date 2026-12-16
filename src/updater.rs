use crate::win_util::{run_hidden, run_powershell, CREATE_NO_WINDOW};
use serde::Serialize;
use serde_json::Value;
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

fn fetch_latest_release_raw_json() -> Result<String, String> {
    let api_url = format!("https://api.github.com/repos/{}/releases/latest", REPO_SLUG);
    let ua = format!("User-Agent: LapiCleaner/{}", CURRENT_VERSION);

    // Primary: curl.exe (built into Windows 10/11) returns untouched raw GitHub JSON in ~150ms
    if let Ok((0, stdout, _)) = run_hidden(
        "curl.exe",
        &[
            "-fsSL",
            "--max-time",
            "12",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "Cache-Control: no-cache",
            "-H",
            &ua,
            &api_url,
        ],
    ) {
        if stdout.trim_start().starts_with('{') {
            return Ok(stdout);
        }
    }

    // Fallback: PowerShell Invoke-WebRequest .Content (raw JSON string, avoiding ConvertTo-Json array mangling)
    let ps_script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         (Invoke-WebRequest -Uri '{}' -Headers @{{'User-Agent'='LapiCleaner/{}'; 'Accept'='application/vnd.github+json'; 'Cache-Control'='no-cache'}} -UseBasicParsing -TimeoutSec 12).Content",
        api_url, CURRENT_VERSION
    );
    let (code, stdout, stderr) = run_powershell(&ps_script)?;
    if code != 0 || !stdout.trim_start().starts_with('{') {
        return Err(if stderr.is_empty() {
            "No se pudo consultar GitHub Releases.".into()
        } else {
            format!("Error al consultar actualizaciones: {}", stderr)
        });
    }
    Ok(stdout)
}

fn extract_exe_asset(val: &Value) -> (Option<String>, u64, Option<String>) {
    let candidates: Vec<&Value> = match val.get("assets") {
        Some(Value::Array(arr)) => arr.iter().collect(),
        Some(Value::Object(obj)) => {
            if let Some(Value::Array(arr)) = obj.get("value") {
                arr.iter().collect()
            } else {
                vec![val.get("assets").unwrap()]
            }
        }
        _ => Vec::new(),
    };

    for a in candidates {
        let name = a.get("name").and_then(|s| s.as_str()).unwrap_or("");
        let url = a
            .get("browser_download_url")
            .and_then(|s| s.as_str())
            .unwrap_or("");
        if name.to_lowercase().ends_with(".exe") && url.starts_with(ALLOWED_DL_PREFIX) {
            let size = a.get("size").and_then(|n| n.as_u64()).unwrap_or(0);
            return (Some(name.to_string()), size, Some(url.to_string()));
        }
    }
    (None, 0, None)
}

fn parse_release_info(raw_json: &str, current_ver: &str) -> Result<UpdateInfo, String> {
    let val: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Respuesta JSON inválida: {}", e))?;

    let latest_tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(current_ver)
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

    let (asset_name, asset_size, download_url) = extract_exe_asset(&val);
    let update_available = parse_semver(&latest_tag) > parse_semver(current_ver);

    Ok(UpdateInfo {
        current_version: format!("v{}", current_ver.trim_start_matches(['v', 'V'])),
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

pub fn check_for_updates() -> Result<UpdateInfo, String> {
    let raw = fetch_latest_release_raw_json()?;
    parse_release_info(&raw, CURRENT_VERSION)
}

fn verify_pe_binary(path: &Path) -> Result<(), String> {
    let meta =
        fs::metadata(path).map_err(|e| format!("No se encontró el archivo descargado: {}", e))?;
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
    if !download_url.starts_with(ALLOWED_DL_PREFIX)
        || !download_url.to_lowercase().ends_with(".exe")
    {
        return Err("URL de actualización no autorizada.".into());
    }
    if download_url.contains('\'') || download_url.contains('"') || download_url.contains('`') {
        return Err("Caracteres inválidos en la URL de actualización.".into());
    }

    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let raw_cur = current_exe.to_string_lossy().to_string();
    let cur_str = raw_cur.strip_prefix(r"\\?\").unwrap_or(&raw_cur).to_string();
    let exe_dir = Path::new(&cur_str)
        .parent()
        .ok_or_else(|| "No se pudo determinar la carpeta del ejecutable.".to_string())?;

    // Check write permission in target folder upfront
    let probe_path = exe_dir.join(".lapi_upd_probe.tmp");
    if fs::write(&probe_path, b"ok").is_err() {
        return Err(
            "La carpeta actual requiere permisos de Administrador para sobrescribir el ejecutable. Reiniciá como Admin e intentá de nuevo."
                .into(),
        );
    }
    let _ = fs::remove_file(&probe_path);

    let staged_exe = exe_dir.join("lapicleaner.update.exe");
    let staged_str = staged_exe.to_string_lossy().to_string();

    // Primary download via curl.exe (fast, native S3 redirect handling)
    let curl_ok = run_hidden(
        "curl.exe",
        &["-fL", "--max-time", "120", "-o", &staged_str, download_url],
    )
    .map(|(code, _, _)| code == 0)
    .unwrap_or(false);

    if !curl_ok {
        // Fallback via PowerShell TLS 1.2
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
    }

    if let Err(e) = verify_pe_binary(&staged_exe) {
        let _ = fs::remove_file(&staged_exe);
        return Err(e);
    }

    // UTF-8 self-replacing batch helper in %TEMP%
    let bat_path =
        std::env::temp_dir().join(format!("lapicleaner_upd_{}.cmd", std::process::id()));
    let bat_body = format!(
        "@echo off\r\n\
         chcp 65001 >nul\r\n\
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

    #[test]
    fn test_parse_release_info_variants() {
        // Standard GitHub API array
        let gh_json = r#"{
            "tag_name": "v1.3.3",
            "html_url": "https://github.com/GonzaCass/LapiCleaner/releases/tag/v1.3.3",
            "body": "Fixes",
            "published_at": "2026-12-16T18:00:00Z",
            "assets": [
                {
                    "name": "LapiCleaner-v1.3.3-windows-x64.exe",
                    "size": 2464768,
                    "browser_download_url": "https://github.com/GonzaCass/LapiCleaner/releases/download/v1.3.3/LapiCleaner-v1.3.3-windows-x64.exe"
                }
            ]
        }"#;
        let info = parse_release_info(gh_json, "1.1.0").unwrap();
        assert!(info.update_available);
        assert_eq!(info.latest_version, "v1.3.3");
        assert!(info.download_url.is_some());

        // Live GitHub API check simulating older client v1.1.0
        if let Ok(raw) = fetch_latest_release_raw_json() {
            let live = parse_release_info(&raw, "1.0.0").unwrap();
            assert!(live.update_available);
            assert!(live.download_url.is_some());
        }
    }
}
