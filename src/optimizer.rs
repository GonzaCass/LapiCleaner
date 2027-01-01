use crate::win_util::run_hidden;
use serde::Serialize;
use sysinfo::{Pid, System};
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Serialize)]
pub struct RamOptimizeResult {
    pub before_used_mb: f64,
    pub after_used_mb: f64,
    pub freed_mb: f64,
    pub processes_trimmed: usize,
}

#[derive(Debug, Serialize)]
pub struct ProcessItem {
    pub pid: u32,
    pub name: String,
    pub memory_mb: f64,
    pub cpu_percent: f32,
    pub is_protected: bool,
}

#[derive(Debug, Serialize)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Serialize)]
pub struct PrivacyTweak {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub enabled: bool, // true = privacy/optimization tweak is ACTIVE
    pub requires_admin: bool,
}

pub fn optimize_ram() -> RamOptimizeResult {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
    };

    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, false);
    let before = sys.used_memory() as f64 / (1024.0 * 1024.0);
    let self_pid = std::process::id();

    let mut trimmed = 0usize;
    for (pid, proc_info) in sys.processes() {
        let raw_pid = pid.as_u32();
        if raw_pid <= 100 || raw_pid == self_pid {
            continue;
        }
        let name = proc_info.name().to_string_lossy().to_lowercase();
        // Never trim our own WebView2 UI or critical Windows kernel/desktop processes
        if name.contains("webview2")
            || name.contains("lapicleaner")
            || name == "msmpeng.exe"
            || PROTECTED_PROCS.iter().any(|p| *p == name)
        {
            continue;
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, raw_pid);
            if !h.is_null() {
                if EmptyWorkingSet(h) != 0 {
                    trimmed += 1;
                }
                CloseHandle(h);
            }
        }
    }

    std::thread::sleep(std::time::Duration::from_millis(120));
    sys.refresh_memory();
    let after = sys.used_memory() as f64 / (1024.0 * 1024.0);
    let freed = (before - after).max(0.0);

    RamOptimizeResult {
        before_used_mb: (before * 10.0).round() / 10.0,
        after_used_mb: (after * 10.0).round() / 10.0,
        freed_mb: (freed * 10.0).round() / 10.0,
        processes_trimmed: trimmed,
    }
}

pub const PROTECTED_PROCS: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
    "dwm.exe",
    "svchost.exe",
    "explorer.exe",
    "lapicleaner.exe",
];

pub fn list_top_processes() -> Vec<ProcessItem> {
    let mut sys = System::new_all();
    std::thread::sleep(std::time::Duration::from_millis(120));
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let mut list: Vec<ProcessItem> = sys
        .processes()
        .iter()
        .map(|(pid, proc_info)| {
            let name = proc_info.name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let is_protected = pid.as_u32() <= 4 || PROTECTED_PROCS.iter().any(|p| *p == lower);
            ProcessItem {
                pid: pid.as_u32(),
                name,
                memory_mb: ((proc_info.memory() as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0,
                cpu_percent: (proc_info.cpu_usage() * 10.0).round() / 10.0,
                is_protected,
            }
        })
        .collect();

    list.sort_by(|a, b| {
        b.memory_mb
            .partial_cmp(&a.memory_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    list.truncate(80);
    list
}

pub fn kill_process(pid: u32) -> Result<String, String> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let target = Pid::from_u32(pid);
    if let Some(p) = sys.process(target) {
        let name = p.name().to_string_lossy().to_string();
        if PROTECTED_PROCS.iter().any(|pr| *pr == name.to_lowercase()) {
            return Err(format!("'{}' es un proceso protegido del sistema.", name));
        }
        if p.kill() {
            Ok(format!("Proceso '{}' (PID {}) finalizado.", name, pid))
        } else {
            Err(format!("No se pudo terminar '{}' (¿requiere Administrador?).", name))
        }
    } else {
        Err("El proceso ya no está en ejecución.".into())
    }
}

pub fn list_power_plans() -> Vec<PowerPlan> {
    let Ok((0, out, _)) = run_hidden("powercfg.exe", &["/list"]) else {
        return Vec::new();
    };
    let mut plans = Vec::new();
    for line in out.lines() {
        if let Some(guid_pos) = line.find("GUID:") {
            let rest = line[guid_pos + 5..].trim();
            let mut parts = rest.splitn(2, ' ');
            let guid = parts.next().unwrap_or("").trim().to_string();
            let tail = parts.next().unwrap_or("").trim();
            let active = tail.ends_with('*');
            let name = tail
                .trim_end_matches('*')
                .trim()
                .trim_start_matches('(')
                .trim_end_matches(')')
                .to_string();
            if !guid.is_empty() {
                plans.push(PowerPlan { guid, name, active });
            }
        }
    }
    plans
}

pub fn set_power_plan(guid: &str) -> Result<String, String> {
    if guid == "ultimate_create" {
        let _ = run_hidden(
            "powercfg.exe",
            &["-duplicatescheme", "e9a42b02-d5df-448d-aa00-03f14749eb61"],
        );
        return Ok("Plan 'Máximo Rendimiento' desbloqueado. Recargando planes...".into());
    }
    let (code, _, stderr) = run_hidden("powercfg.exe", &["/setactive", guid])?;
    if code == 0 {
        Ok("Plan de energía activado correctamente.".into())
    } else {
        Err(format!("Error al cambiar plan de energía: {}", stderr))
    }
}

fn read_dword(hive: winreg::HKEY, path: &str, name: &str) -> Option<u32> {
    RegKey::predef(hive)
        .open_subkey(path)
        .ok()?
        .get_value::<u32, _>(name)
        .ok()
}

pub fn get_privacy_tweaks() -> Vec<PrivacyTweak> {
    vec![
        PrivacyTweak {
            id: "advertising_id".into(),
            name: "Bloquear ID de Publicidad de Windows".into(),
            description: "Impide que las apps usen tu identificador publicitario para rastreo entre aplicaciones.".into(),
            category: "Privacidad".into(),
            enabled: read_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled") == Some(0),
            requires_admin: false,
        },
        PrivacyTweak {
            id: "bing_search".into(),
            name: "Desactivar Búsqueda Web (Bing) en el Menú Inicio".into(),
            description: "Hace que la búsqueda de Windows sea instantánea, local y sin enviar tus consultas a Bing.".into(),
            category: "Privacidad".into(),
            enabled: read_dword(HKEY_CURRENT_USER, "Software\\Policies\\Microsoft\\Windows\\Explorer", "DisableSearchBoxSuggestions") == Some(1),
            requires_admin: false,
        },
        PrivacyTweak {
            id: "telemetry_min".into(),
            name: "Reducir Telemetría de Windows al Mínimo".into(),
            description: "Configura AllowTelemetry=0 en Políticas de DataCollection para minimizar envíos diagnósticos.".into(),
            category: "Privacidad".into(),
            enabled: read_dword(HKEY_LOCAL_MACHINE, "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection", "AllowTelemetry") == Some(0),
            requires_admin: true,
        },
        PrivacyTweak {
            id: "tips_suggestions".into(),
            name: "Desactivar Sugerencias y Anuncios de Windows".into(),
            description: "Elimina consejos, apps sugeridas y notificaciones promocionales de ContentDeliveryManager.".into(),
            category: "Sin Anuncios".into(),
            enabled: read_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", "SubscribedContent-338389Enabled") == Some(0),
            requires_admin: false,
        },
        PrivacyTweak {
            id: "game_mode".into(),
            name: "Activar Modo de Juego (Game Mode)".into(),
            description: "Prioriza CPU/GPU para juegos y reduce interrupciones en segundo plano.".into(),
            category: "Rendimiento".into(),
            enabled: read_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\GameBar", "AutoGameModeEnabled").unwrap_or(1) == 1,
            requires_admin: false,
        },
        PrivacyTweak {
            id: "delivery_opt_p2p".into(),
            name: "Desactivar Subida P2P de Windows Update".into(),
            description: "Evita que Windows use tu ancho de banda para subir actualizaciones a otros PCs en internet.".into(),
            category: "Red y Rendimiento".into(),
            enabled: read_dword(HKEY_LOCAL_MACHINE, "SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization", "DODownloadMode") == Some(0),
            requires_admin: true,
        },
        PrivacyTweak {
            id: "fast_menus".into(),
            name: "Menús Ultra-Rápidos (MenuShowDelay = 50ms)".into(),
            description: "Reduce el retardo predeterminado de 400ms al abrir menús de Windows para una sensación más ágil.".into(),
            category: "Rendimiento".into(),
            enabled: RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey("Control Panel\\Desktop")
                .ok()
                .and_then(|k| k.get_value::<String, _>("MenuShowDelay").ok())
                .and_then(|v| v.parse::<u32>().ok())
                .map(|ms| ms <= 100)
                .unwrap_or(false),
            requires_admin: false,
        },
    ]
}

pub fn set_privacy_tweak(id: &str, enable: bool) -> Result<String, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    match id {
        "advertising_id" => {
            let (k, _) = hkcu
                .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo")
                .map_err(|e| e.to_string())?;
            k.set_value("Enabled", &(if enable { 0u32 } else { 1u32 }))
                .map_err(|e| e.to_string())?;
            Ok("ID de Publicidad actualizado.".into())
        }
        "bing_search" => {
            let (k, _) = hkcu
                .create_subkey("Software\\Policies\\Microsoft\\Windows\\Explorer")
                .map_err(|e| e.to_string())?;
            k.set_value("DisableSearchBoxSuggestions", &(if enable { 1u32 } else { 0u32 }))
                .map_err(|e| e.to_string())?;
            Ok("Búsqueda Web en Menú Inicio actualizada (reinicia Explorer para aplicar).".into())
        }
        "telemetry_min" => {
            let (k, _) = hklm
                .create_subkey("SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection")
                .map_err(|e| format!("Requiere Administrador: {}", e))?;
            k.set_value("AllowTelemetry", &(if enable { 0u32 } else { 3u32 }))
                .map_err(|e| e.to_string())?;
            Ok("Política de telemetría actualizada.".into())
        }
        "tips_suggestions" => {
            let (k, _) = hkcu
                .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager")
                .map_err(|e| e.to_string())?;
            let val = if enable { 0u32 } else { 1u32 };
            for name in [
                "SubscribedContent-338389Enabled",
                "SubscribedContent-338393Enabled",
                "SubscribedContent-353694Enabled",
                "SystemPaneSuggestionsEnabled",
                "SoftLandingEnabled",
            ] {
                let _ = k.set_value(name, &val);
            }
            Ok("Sugerencias y anuncios de Windows actualizados.".into())
        }
        "game_mode" => {
            let (k, _) = hkcu
                .create_subkey("Software\\Microsoft\\GameBar")
                .map_err(|e| e.to_string())?;
            k.set_value("AutoGameModeEnabled", &(if enable { 1u32 } else { 0u32 }))
                .map_err(|e| e.to_string())?;
            Ok("Modo de Juego actualizado.".into())
        }
        "delivery_opt_p2p" => {
            let (k, _) = hklm
                .create_subkey("SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization")
                .map_err(|e| format!("Requiere Administrador: {}", e))?;
            k.set_value("DODownloadMode", &(if enable { 0u32 } else { 1u32 }))
                .map_err(|e| e.to_string())?;
            Ok("Delivery Optimization P2P actualizado.".into())
        }
        "fast_menus" => {
            let (k, _) = hkcu
                .create_subkey("Control Panel\\Desktop")
                .map_err(|e| e.to_string())?;
            k.set_value("MenuShowDelay", &(if enable { "50" } else { "400" }))
                .map_err(|e| e.to_string())?;
            Ok("Velocidad de menús actualizada.".into())
        }
        _ => Err("Ajuste desconocido.".into()),
    }
}

pub fn run_system_utility(action: &str) -> Result<String, String> {
    let (code, stdout, stderr) = match action {
        "flush_dns" => run_hidden("ipconfig.exe", &["/flushdns"])?,
        "winsock_reset" => run_hidden("netsh.exe", &["winsock", "reset"])?,
        "dism_check" => run_hidden("dism.exe", &["/Online", "/Cleanup-Image", "/CheckHealth"])?,
        "dism_component_cleanup" => run_hidden("dism.exe", &["/Online", "/Cleanup-Image", "/StartComponentCleanup"])?,
        "winget_list" => run_hidden("winget.exe", &["upgrade", "--include-unknown"])?,
        _ => return Err("Utilidad no reconocida.".into()),
    };
    if code == 0 {
        Ok(if stdout.is_empty() { "Operación completada.".into() } else { stdout })
    } else {
        let combined = format!("{}\n{}", stdout, stderr).trim().to_string();
        Err(if combined.is_empty() {
            format!("El comando terminó con código {} (¿requiere Administrador?).", code)
        } else {
            combined
        })
    }
}
