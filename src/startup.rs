use crate::win_util::{expand_env_vars, run_hidden, run_powershell};
use serde::Serialize;
use std::path::Path;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Clone, Serialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: String, // "HKCU Run", "HKLM Run", "HKLM Run (32-bit)", "Startup Folder"
    pub enabled: bool,
    pub impact: String, // "Alto", "Medio", "Bajo"
    pub hive: String,
    pub reg_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WindowsServiceItem {
    pub name: String,
    pub display_name: String,
    pub status: String,     // "Running", "Stopped"
    pub start_type: String, // "Automatic", "Manual", "Disabled"
    pub is_protected: bool,
}

fn is_approved_enabled(hive: winreg::HKEY, approved_path: &str, name: &str) -> bool {
    let root = RegKey::predef(hive);
    if let Ok(key) = root.open_subkey(approved_path) {
        if let Ok(val) = key.get_raw_value(name) {
            if let Some(&first) = val.bytes.first() {
                // In Windows StartupApproved: 0x02 or 0x06 = Enabled; 0x03 or 0x07 = Disabled
                return first == 2 || first == 6 || first == 0;
            }
        }
    }
    true
}

fn estimate_impact(cmd: &str) -> String {
    let lower = cmd.to_lowercase();
    if lower.contains("steam")
        || lower.contains("discord")
        || lower.contains("teams")
        || lower.contains("onedrive")
        || lower.contains("adobe")
        || lower.contains("epic")
        || lower.contains("spotify")
        || lower.contains("chrome")
        || lower.contains("edge")
    {
        "Alto".into()
    } else if lower.contains("update") || lower.contains("helper") || lower.contains("tray") {
        "Medio".into()
    } else {
        "Bajo".into()
    }
}

pub fn list_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    let reg_sources = [
        (
            "HKCU",
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
            "HKCU Run",
        ),
        (
            "HKLM",
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
            "HKLM Run",
        ),
        (
            "HKLM",
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run32",
            "HKLM Run (32-bit)",
        ),
    ];

    for (hive_str, hive_id, path, approved_path, label) in reg_sources {
        let root = RegKey::predef(hive_id);
        if let Ok(key) = root.open_subkey(path) {
            for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
                let cmd = val.to_string();
                let enabled = is_approved_enabled(hive_id, approved_path, &name);
                items.push(StartupItem {
                    id: format!("reg|{}|{}|{}|{}", hive_str, path, approved_path, name),
                    name,
                    impact: estimate_impact(&cmd),
                    command: cmd,
                    source: label.into(),
                    enabled,
                    hive: hive_str.into(),
                    reg_path: path.into(),
                });
            }
        }
    }

    // Startup folders
    let folders = [
        (
            "%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            "Carpeta Inicio (Usuario)",
        ),
        (
            "%PROGRAMDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\StartUp",
            "Carpeta Inicio (Todos)",
        ),
    ];

    for (raw, label) in folders {
        let dir = expand_env_vars(raw);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let p = entry.path();
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let is_disabled = fname.ends_with(".disabled");
                items.push(StartupItem {
                    id: format!("file|{}", p.to_string_lossy()),
                    name: fname.trim_end_matches(".disabled").to_string(),
                    command: p.to_string_lossy().to_string(),
                    source: label.into(),
                    enabled: !is_disabled,
                    impact: estimate_impact(&fname),
                    hive: "FS".into(),
                    reg_path: dir.clone(),
                });
            }
        }
    }

    items
}

pub fn toggle_startup_item(id: &str, enable: bool) -> Result<String, String> {
    let parts: Vec<&str> = id.splitn(5, '|').collect();
    if parts.first() == Some(&"reg") && parts.len() == 5 {
        let hive = if parts[1] == "HKCU" {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        };
        let approved_path = parts[3];
        let name = parts[4];
        let root = RegKey::predef(hive);
        let (key, _) = root
            .create_subkey(approved_path)
            .map_err(|e| format!("Sin permisos para modificar {} (ejecuta como Admin): {}", approved_path, e))?;

        let mut bytes = [0u8; 12];
        bytes[0] = if enable { 0x02 } else { 0x03 };
        let reg_val = winreg::RegValue {
            vtype: REG_BINARY,
            bytes: bytes.to_vec(),
        };
        key.set_raw_value(name, &reg_val)
            .map_err(|e| format!("Error al actualizar estado de inicio: {}", e))?;
        return Ok(format!(
            "{} {}",
            name,
            if enable { "activado" } else { "desactivado" }
        ));
    } else if parts.first() == Some(&"file") && parts.len() >= 2 {
        let path_str = id.strip_prefix("file|").unwrap_or("");
        let p = Path::new(path_str);
        if !p.exists() {
            return Err("El archivo de inicio ya no existe.".into());
        }
        let target = if enable {
            path_str.trim_end_matches(".disabled").to_string()
        } else if !path_str.ends_with(".disabled") {
            format!("{}.disabled", path_str)
        } else {
            path_str.to_string()
        };
        std::fs::rename(p, &target).map_err(|e| format!("No se pudo renombrar: {}", e))?;
        return Ok("Estado actualizado.".into());
    }
    Err("Identificador de inicio inválido.".into())
}

pub fn delete_startup_item(id: &str) -> Result<String, String> {
    let parts: Vec<&str> = id.splitn(5, '|').collect();
    if parts.first() == Some(&"reg") && parts.len() == 5 {
        let hive = if parts[1] == "HKCU" {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        };
        let reg_path = parts[2];
        let name = parts[4];
        let root = RegKey::predef(hive);
        let key = root
            .open_subkey_with_flags(reg_path, KEY_SET_VALUE)
            .map_err(|e| format!("Sin permisos para eliminar (ejecuta como Admin): {}", e))?;
        key.delete_value(name).map_err(|e| e.to_string())?;
        return Ok(format!("{} eliminado del inicio.", name));
    } else if let Some(path_str) = id.strip_prefix("file|") {
        std::fs::remove_file(path_str).map_err(|e| e.to_string())?;
        return Ok("Acceso directo eliminado.".into());
    }
    Err("Identificador inválido.".into())
}

const PROTECTED_SERVICES: &[&str] = &[
    "rpcss",
    "dcomlaunch",
    "lsm",
    "samss",
    "plugplay",
    "power",
    "brokerinfrastructure",
    "eventlog",
    "dhcp",
    "dnscache",
    "nsi",
    "bfe",
    "mpssvc",
    "winmgmt",
    "cryptsvc",
    "trustedinstaller",
    "windefend",
    "securityhealthservice",
];

pub fn list_services() -> Vec<WindowsServiceItem> {
    let script = r#"Get-Service | Select-Object Name, DisplayName, @{N='Status';E={$_.Status.ToString()}}, @{N='StartType';E={$_.StartType.ToString()}} | Sort-Object Status, DisplayName | ConvertTo-Json -Compress"#;
    let Ok((0, out, _)) = run_powershell(script) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&out) else {
        return Vec::new();
    };

    let arr = match val {
        serde_json::Value::Array(a) => a,
        other => vec![other],
    };

    arr.into_iter()
        .filter_map(|v| {
            let name = v.get("Name")?.as_str()?.to_string();
            let display_name = v
                .get("DisplayName")
                .and_then(|s| s.as_str())
                .unwrap_or(&name)
                .to_string();
            let status = v
                .get("Status")
                .and_then(|s| s.as_str())
                .unwrap_or("Unknown")
                .to_string();
            let start_type = v
                .get("StartType")
                .and_then(|s| s.as_str())
                .unwrap_or("Manual")
                .to_string();
            let lower = name.to_lowercase();
            let is_protected = PROTECTED_SERVICES.iter().any(|p| *p == lower);
            Some(WindowsServiceItem {
                name,
                display_name,
                status,
                start_type,
                is_protected,
            })
        })
        .collect()
}

pub fn control_service(name: &str, action: &str) -> Result<String, String> {
    let lower = name.to_lowercase();
    if PROTECTED_SERVICES.iter().any(|p| *p == lower) && (action == "stop" || action == "disable") {
        return Err(format!(
            "El servicio '{}' es crítico para Windows y está protegido contra detención.",
            name
        ));
    }

    let args: Vec<&str> = match action {
        "start" => vec!["start", name],
        "stop" => vec!["stop", name],
        "auto" => vec!["config", name, "start=", "auto"],
        "manual" => vec!["config", name, "start=", "demand"],
        "disable" => vec!["config", name, "start=", "disabled"],
        _ => return Err("Acción de servicio no soportada.".into()),
    };

    let (code, stdout, stderr) = run_hidden("sc.exe", &args)?;
    if code == 0 {
        Ok(format!("Servicio '{}' actualizado ({}).", name, action))
    } else {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        Err(format!(
            "No se pudo modificar '{}' (¿requiere Administrador?): {}",
            name, msg
        ))
    }
}
