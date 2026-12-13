use crate::win_util::{run_hidden, run_powershell};
use serde::Serialize;
use std::path::Path;
use sysinfo::System;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Serialize)]
pub struct PagefileEntry {
    pub path: String,
    pub allocated_mb: u64,
    pub current_usage_mb: u64,
    pub peak_usage_mb: u64,
}

#[derive(Debug, Serialize)]
pub struct PagingStatus {
    pub physical_ram_mb: u64,
    pub auto_managed: bool,
    pub configured_raw: Vec<String>,
    pub active_pagefiles: Vec<PagefileEntry>,
    pub clear_pagefile_at_shutdown: bool,
    pub hibernation_enabled: bool,
    pub hiberfil_size_mb: u64,
    pub swapfile_size_mb: u64,
    pub memory_compression_enabled: Option<bool>,
    pub recommended_min_mb: u64,
    pub recommended_max_mb: u64,
}

pub fn get_paging_status() -> PagingStatus {
    let mut sys = System::new();
    sys.refresh_memory();
    let ram_mb = sys.total_memory() / (1024 * 1024);

    // Smart recommendation:
    // <= 8GB: 1.5x to 3x RAM; 16GB: 4096-16384 MB; >= 32GB: 4096-16384 MB (avoids wasting 48GB of SSD!)
    let (rec_min, rec_max) = if ram_mb <= 8192 {
        (ram_mb.max(2048), (ram_mb * 2).max(4096))
    } else if ram_mb <= 16384 {
        (4096, 16384)
    } else {
        (4096, 16384)
    };

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mem_path = "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management";
    let mut configured_raw = Vec::new();
    let mut auto_managed = true;
    let mut clear_on_shutdown = false;

    if let Ok(key) = hklm.open_subkey(mem_path) {
        if let Ok(vals) = key.get_value::<Vec<String>, _>("PagingFiles") {
            configured_raw = vals.clone();
            auto_managed = vals.iter().any(|v| v.contains("?:\\pagefile.sys") || v.ends_with(" 0 0"));
        }
        if let Ok(v) = key.get_value::<u32, _>("ClearPageFileAtShutdown") {
            clear_on_shutdown = v == 1;
        }
    }

    // Active pagefile telemetry via CIM/WMI
    let mut active_pagefiles = Vec::new();
    let ps = r#"Get-CimInstance Win32_PageFileUsage -ErrorAction SilentlyContinue | Select-Object Name, AllocatedBaseSize, CurrentUsage, PeakUsage | ConvertTo-Json -Compress"#;
    if let Ok((0, out, _)) = run_powershell(ps) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&out) {
            let arr = match val {
                serde_json::Value::Array(a) => a,
                other if other.is_object() => vec![other],
                _ => vec![],
            };
            for v in arr {
                active_pagefiles.push(PagefileEntry {
                    path: v.get("Name").and_then(|s| s.as_str()).unwrap_or("C:\\pagefile.sys").into(),
                    allocated_mb: v.get("AllocatedBaseSize").and_then(|n| n.as_u64()).unwrap_or(0),
                    current_usage_mb: v.get("CurrentUsage").and_then(|n| n.as_u64()).unwrap_or(0),
                    peak_usage_mb: v.get("PeakUsage").and_then(|n| n.as_u64()).unwrap_or(0),
                });
            }
        }
    }

    // Check hiberfil.sys and swapfile.sys size directly
    let hiberfil_size_mb = std::fs::metadata("C:\\hiberfil.sys")
        .map(|m| m.len() / (1024 * 1024))
        .unwrap_or(0);
    let hibernation_enabled = hiberfil_size_mb > 0
        || Path::new("C:\\hiberfil.sys").exists()
        || hklm
            .open_subkey("SYSTEM\\CurrentControlSet\\Control\\Power")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("HibernateEnabled").ok())
            == Some(1);

    let swapfile_size_mb = std::fs::metadata("C:\\swapfile.sys")
        .map(|m| m.len() / (1024 * 1024))
        .unwrap_or(0);

    // Memory compression status
    let memory_compression_enabled = run_powershell("(Get-MMAgent).MemoryCompression")
        .ok()
        .and_then(|(code, out, _)| {
            if code == 0 {
                match out.trim().to_lowercase().as_str() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                }
            } else {
                None
            }
        });

    PagingStatus {
        physical_ram_mb: ram_mb,
        auto_managed,
        configured_raw,
        active_pagefiles,
        clear_pagefile_at_shutdown: clear_on_shutdown,
        hibernation_enabled,
        hiberfil_size_mb,
        swapfile_size_mb,
        memory_compression_enabled,
        recommended_min_mb: rec_min,
        recommended_max_mb: rec_max,
    }
}

pub fn set_paging_config(
    auto_managed: bool,
    drive: &str,
    initial_mb: u32,
    max_mb: u32,
) -> Result<String, String> {
    let drv = drive
        .chars()
        .next()
        .unwrap_or('C')
        .to_ascii_uppercase();

    if !auto_managed {
        if initial_mb < 256 || max_mb < initial_mb {
            return Err("Tamaño inválido: mínimo 256 MB y el máximo debe ser >= inicial.".into());
        }
    }

    let script = if auto_managed {
        "$cs = Get-CimInstance Win32_ComputerSystem; Set-CimInstance -InputObject $cs -Property @{AutomaticManagedPagefile=$true}".to_string()
    } else {
        format!(
            "$cs = Get-CimInstance Win32_ComputerSystem; Set-CimInstance -InputObject $cs -Property @{{AutomaticManagedPagefile=$false}}; \
             $pf = Get-CimInstance Win32_PageFileSetting -Filter \"Name='{}:\\\\pagefile.sys'\" -ErrorAction SilentlyContinue; \
             if ($pf) {{ Set-CimInstance -InputObject $pf -Property @{{InitialSize={}; MaximumSize={}}} }} \
             else {{ New-CimInstance -ClassName Win32_PageFileSetting -Property @{{Name='{}:\\pagefile.sys'; InitialSize={}; MaximumSize={}}} }}",
            drv, initial_mb, max_mb, drv, initial_mb, max_mb
        )
    };

    let (code, _, stderr) = run_powershell(&script)?;
    if code == 0 {
        Ok(if auto_managed {
            "Paginación configurada en modo Automático (administrado por Windows). Reinicia para aplicar.".into()
        } else {
            format!(
                "Archivo de paginación en {}:\\ configurado ({} MB – {} MB). Reinicia Windows para aplicar los cambios.",
                drv, initial_mb, max_mb
            )
        })
    } else {
        Err(format!(
            "No se pudo cambiar la paginación (requiere ejecutar como Administrador): {}",
            stderr
        ))
    }
}

pub fn set_clear_pagefile_on_shutdown(enable: bool) -> Result<String, String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey_with_flags(
            "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management",
            KEY_SET_VALUE,
        )
        .map_err(|e| format!("Requiere Administrador: {}", e))?;
    key.set_value("ClearPageFileAtShutdown", &(if enable { 1u32 } else { 0u32 }))
        .map_err(|e| e.to_string())?;
    Ok(if enable {
        "ClearPageFileAtShutdown activado (borra pagefile.sys al apagar para mayor privacidad).".into()
    } else {
        "ClearPageFileAtShutdown desactivado (apagado más rápido).".into()
    })
}

pub fn set_hibernation(enable: bool) -> Result<String, String> {
    let arg = if enable { "on" } else { "off" };
    let (code, _, stderr) = run_hidden("powercfg.exe", &["/hibernate", arg])?;
    if code == 0 {
        Ok(if enable {
            "Hibernación activada (hiberfil.sys restaurado).".into()
        } else {
            "Hibernación desactivada y hiberfil.sys eliminado — ¡espacio liberado al instante!".into()
        })
    } else {
        Err(format!(
            "Error al cambiar hibernación (requiere Administrador): {}",
            stderr
        ))
    }
}

pub fn set_memory_compression(enable: bool) -> Result<String, String> {
    let cmd = if enable {
        "Enable-MMAgent -MemoryCompression"
    } else {
        "Disable-MMAgent -MemoryCompression"
    };
    let (code, _, stderr) = run_powershell(cmd)?;
    if code == 0 {
        Ok(if enable {
            "Compresión de memoria de Windows activada.".into()
        } else {
            "Compresión de memoria desactivada (menor uso de CPU en sistemas con mucha RAM).".into()
        })
    } else {
        Err(format!(
            "Error al cambiar compresión de memoria (requiere Administrador): {}",
            stderr
        ))
    }
}
