use crate::win_util::run_powershell;
use serde::Serialize;
use std::collections::HashSet;
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Serialize)]
pub struct InstalledSoftware {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size_mb: f64,
    pub install_date: String,
    pub uninstall_string: String,
    pub is_appx: bool,
    pub package_name: String,
}

pub fn list_installed_software() -> Vec<InstalledSoftware> {
    let mut list = Vec::new();
    let mut seen = HashSet::new();

    let hives = [
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ];

    for (hive, path) in hives {
        let root = RegKey::predef(hive);
        let Ok(key) = root.open_subkey(path) else {
            continue;
        };
        for sub_name in key.enum_keys().filter_map(|k| k.ok()) {
            let Ok(sub) = key.open_subkey(&sub_name) else {
                continue;
            };
            let sys_comp: u32 = sub.get_value("SystemComponent").unwrap_or(0);
            if sys_comp == 1 {
                continue;
            }
            let Ok(name) = sub.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let clean_name = name.trim().to_string();
            if clean_name.is_empty() || !seen.insert(clean_name.to_lowercase()) {
                continue;
            }
            let uninstall_string: String = sub.get_value("UninstallString").unwrap_or_default();
            if uninstall_string.trim().is_empty() {
                continue;
            }
            let publisher: String = sub.get_value("Publisher").unwrap_or_else(|_| "Desconocido".into());
            let version: String = sub.get_value("DisplayVersion").unwrap_or_else(|_| "—".into());
            let size_kb: u32 = sub.get_value("EstimatedSize").unwrap_or(0);
            let install_date: String = sub.get_value("InstallDate").unwrap_or_else(|_| "—".into());

            list.push(InstalledSoftware {
                name: clean_name,
                publisher,
                version,
                size_mb: ((size_kb as f64 / 1024.0) * 10.0).round() / 10.0,
                install_date,
                uninstall_string,
                is_appx: false,
                package_name: String::new(),
            });
        }
    }

    // Also include removable Windows Store / AppX bloatware apps
    let ps = r#"Get-AppxPackage | Where-Object { -not $_.IsFramework -and -not $_.NonRemovable -and $_.SignatureKind -ne 'System' } | Select-Object Name, PackageFullName, Version, Publisher | ConvertTo-Json -Compress"#;
    if let Ok((0, out, _)) = run_powershell(ps) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&out) {
            let arr = match val {
                serde_json::Value::Array(a) => a,
                other if other.is_object() => vec![other],
                _ => vec![],
            };
            for v in arr {
                let name = v.get("Name").and_then(|s| s.as_str()).unwrap_or("").to_string();
                let full = v
                    .get("PackageFullName")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string();
                if name.is_empty() || full.is_empty() {
                    continue;
                }
                let friendly = name
                    .rsplit('.')
                    .next()
                    .unwrap_or(&name)
                    .to_string();
                list.push(InstalledSoftware {
                    name: format!("{} (Store/AppX)", friendly),
                    publisher: "Microsoft Store / AppX".into(),
                    version: v.get("Version").and_then(|s| s.as_str()).unwrap_or("—").into(),
                    size_mb: 0.0,
                    install_date: "—".into(),
                    uninstall_string: String::new(),
                    is_appx: true,
                    package_name: full,
                });
            }
        }
    }

    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

pub fn launch_uninstall(uninstall_string: &str, is_appx: bool, package_name: &str) -> Result<String, String> {
    if is_appx {
        if package_name.is_empty() {
            return Err("Nombre de paquete AppX vacío.".into());
        }
        // Validate safe package name characters
        if !package_name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '~'))
        {
            return Err("Nombre de paquete inválido.".into());
        }
        let script = format!("Remove-AppxPackage -Package '{}'", package_name);
        let (code, _, stderr) = run_powershell(&script)?;
        if code == 0 {
            return Ok(format!("Aplicación Store '{}' desinstalada.", package_name));
        } else {
            return Err(format!("No se pudo quitar la app Store: {}", stderr));
        }
    }

    if uninstall_string.trim().is_empty() {
        return Err("Este programa no tiene comando de desinstalación.".into());
    }

    Command::new("cmd.exe")
        .args(["/C", "start", "", uninstall_string])
        .spawn()
        .map_err(|e| format!("No se pudo iniciar el desinstalador: {}", e))?;

    Ok("Desinstalador iniciado. Sigue las instrucciones en pantalla.".into())
}
