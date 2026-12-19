use crate::win_util::{run_hidden, run_powershell};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::Read;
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

    // Preferimos el instalador (LapiCleaner-Setup-*.exe); si no está, cualquier .exe del release.
    let mut ordered: Vec<&Value> = candidates
        .iter()
        .copied()
        .filter(|a| a.get("name").and_then(|s| s.as_str()).unwrap_or("").to_lowercase().contains("setup"))
        .collect();
    ordered.extend(candidates.iter().copied());
    for a in ordered {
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

    let file_name = download_url.rsplit('/').next().unwrap_or("LapiCleaner-Setup.exe");
    let is_setup = file_name.to_lowercase().contains("setup");
    let dir = std::env::temp_dir().join("LapiCleaner-update");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(if is_setup { file_name } else { "LapiCleaner-nueva.exe" });
    let target_str = target.to_string_lossy().to_string();

    let ok = run_hidden("curl.exe", &["-fL", "--max-time", "180", "-o", &target_str, download_url])
        .map(|(code, _, _)| code == 0)
        .unwrap_or(false);
    if !ok {
        let _ = fs::remove_file(&target);
        return Err("No se pudo descargar la actualización. Probá de nuevo o bajala desde GitHub.".into());
    }
    verify_pe_binary(&target)?;

    if !is_setup {
        // Release sin instalador: dejamos la versión nueva lista y abrimos la carpeta.
        let _ = Command::new("explorer.exe").arg(format!("/select,{}", target_str)).spawn();
        return Err("Esta versión no trae instalador. Te dejé el ejecutable nuevo seleccionado en el Explorador.".into());
    }

    // El instalador de Inno Setup cierra LapiCleaner, reemplaza los archivos y lo vuelve a abrir.
    Command::new(&target)
        .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"])
        .spawn()
        .map_err(|e| format!("No se pudo abrir el instalador: {}", e))?;
    Ok("Instalando la actualización. LapiCleaner se va a reabrir solo.".into())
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
