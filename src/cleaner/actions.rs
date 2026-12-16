use crate::win_util::{expand_env_vars, run_hidden};
use std::path::Path;
use walkdir::WalkDir;
use winreg::enums::*;
use winreg::RegKey;

pub fn query_recycle_bin_stats() -> (u64, u64) {
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr == 0 {
        (info.i64NumItems.max(0) as u64, info.i64Size.max(0) as u64)
    } else {
        (0, 0)
    }
}

pub fn empty_recycle_bin() -> Result<(u64, u64), String> {
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    let (items, bytes) = query_recycle_bin_stats();
    if items == 0 && bytes == 0 {
        return Ok((0, 0));
    }
    let hr = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    if hr == 0 || hr == -2147418113 {
        // S_OK or already empty
        Ok((items, bytes))
    } else {
        Err(format!("SHEmptyRecycleBinW falló (HRESULT 0x{:08x})", hr as u32))
    }
}

pub fn flush_dns_cache() -> Result<String, String> {
    let (code, stdout, stderr) = run_hidden("ipconfig.exe", &["/flushdns"])?;
    if code == 0 {
        Ok(if stdout.is_empty() {
            "Caché DNS vaciada correctamente.".into()
        } else {
            stdout
        })
    } else {
        Err(format!("ipconfig /flushdns error: {}", stderr))
    }
}

pub fn clear_clipboard() -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) != 0 {
            let ok = EmptyClipboard();
            CloseClipboard();
            if ok != 0 {
                return Ok(());
            }
        }
    }
    Err("No se pudo abrir el portapapeles.".into())
}

pub fn clean_explorer_mru() -> u64 {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let keys = [
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\RunMRU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\TypedPaths",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\WordWheelQuery",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\RecentDocs",
    ];
    let mut cleaned = 0u64;
    for path in keys {
        if let Ok(key) = hkcu.open_subkey_with_flags(path, KEY_READ | KEY_WRITE) {
            let names: Vec<String> = key
                .enum_values()
                .filter_map(|v| v.ok().map(|(n, _)| n))
                .collect();
            for n in names {
                if key.delete_value(&n).is_ok() {
                    cleaned += 1;
                }
            }
        }
    }
    cleaned
}

pub fn count_explorer_mru() -> u64 {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let keys = [
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\RunMRU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\TypedPaths",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\WordWheelQuery",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\RecentDocs",
    ];
    let mut count = 0u64;
    for path in keys {
        if let Ok(key) = hkcu.open_subkey(path) {
            count += key.enum_values().count() as u64;
        }
    }
    count
}

fn find_sqlite_dbs(dirs: &[String]) -> Vec<std::path::PathBuf> {
    let mut dbs = Vec::new();
    let known_names = [
        "history",
        "web data",
        "favicons",
        "shortcuts",
        "top sites",
        "places.sqlite",
        "cookies.sqlite",
        "favicons.sqlite",
        "formhistory.sqlite",
        "webappsstore.sqlite",
    ];

    for raw in dirs {
        let expanded = expand_env_vars(raw);
        let root = Path::new(&expanded);
        if !root.exists() {
            continue;
        }
        // Firefox Profiles folder needs depth 2; Chromium profile folders only need depth 1
        let depth = if expanded.to_lowercase().contains("firefox") { 2 } else { 1 };
        for entry in WalkDir::new(root).max_depth(depth).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }
            let fname = entry.file_name().to_string_lossy().to_lowercase();
            if known_names.iter().any(|k| *k == fname) {
                dbs.push(entry.into_path());
            }
        }
    }
    dbs
}

pub fn estimate_sqlite_compact(dirs: &[String]) -> (u64, u64) {
    let dbs = find_sqlite_dbs(dirs);
    let mut total_savings = 0u64;
    for p in &dbs {
        if let Ok(meta) = std::fs::metadata(p) {
            total_savings += meta.len() / 10;
        }
    }
    (dbs.len() as u64, total_savings)
}

pub fn compact_sqlite_dbs(dirs: &[String]) -> (u64, u64) {
    let dbs = find_sqlite_dbs(dirs);
    let mut compacted = 0u64;
    let mut saved_bytes = 0u64;
    for p in dbs {
        let before = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        // Skip huge DBs (> 80 MB) to keep cleaning snappy
        if before > 80 * 1024 * 1024 {
            continue;
        }
        if let Ok(conn) = rusqlite::Connection::open(&p) {
            let _ = conn.busy_timeout(std::time::Duration::from_millis(200));
            if conn.execute_batch("VACUUM;").is_ok() {
                compacted += 1;
                drop(conn);
                let after = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(before);
                saved_bytes += before.saturating_sub(after);
            }
        }
    }
    (compacted, saved_bytes)
}

pub fn clean_windows_event_logs() -> Result<u64, String> {
    let logs = ["Application", "System", "Setup"];
    let mut cleared = 0u64;
    for log in logs {
        if let Ok((0, _, _)) = run_hidden("wevtutil.exe", &["cl", log]) {
            cleared += 1;
        }
    }
    if cleared == 0 {
        return Err("Requiere permisos de Administrador para limpiar los Event Logs.".into());
    }
    Ok(cleared)
}

fn dir_stats(root: &Path) -> (u64, u64) {
    if !root.exists() {
        return (0, 0);
    }
    let mut files = 0u64;
    let mut bytes = 0u64;
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                files += 1;
                bytes += m.len();
            }
        }
    }
    (files, bytes)
}

fn clear_dir_contents(root: &Path) -> (u64, u64) {
    if !root.exists() {
        return (0, 0);
    }
    let mut deleted = 0u64;
    let mut freed = 0u64;
    // Delete files first, then empty subdirs bottom-up
    for entry in WalkDir::new(root)
        .contents_first(true)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let p = entry.path();
        if entry.file_type().is_file() {
            let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(p).is_ok() {
                deleted += 1;
                freed += sz;
            }
        } else if entry.file_type().is_dir() {
            let _ = std::fs::remove_dir(p);
        }
    }
    (deleted, freed)
}

const WU_DIRS: &[&str] = &[
    "%WINDIR%\\SoftwareDistribution\\Download",
    "%WINDIR%\\SoftwareDistribution\\PostRebootEventCache.V2",
    "%WINDIR%\\ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache",
    "%WINDIR%\\ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Logs",
    "%PROGRAMDATA%\\USOShared\\Logs",
];

pub fn estimate_windows_update_cache() -> (u64, u64) {
    let mut files = 0u64;
    let mut bytes = 0u64;
    for raw in WU_DIRS {
        let expanded = expand_env_vars(raw);
        let (f, b) = dir_stats(Path::new(&expanded));
        files += f;
        bytes += b;
    }
    (files, bytes)
}

/// Safely stops wuauserv/bits/dosvc (if elevated), cleans Windows Update download & Delivery Optimization caches,
/// and ALWAYS restarts the services afterwards.
pub fn clean_windows_update_cache() -> (u64, u64, String) {
    let elevated = crate::win_util::is_elevated();
    let services = ["wuauserv", "bits", "dosvc"];
    if elevated {
        for svc in services {
            let _ = run_hidden("net.exe", &["stop", svc, "/y"]);
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }

    let mut deleted = 0u64;
    let mut freed = 0u64;
    for raw in WU_DIRS {
        let expanded = expand_env_vars(raw);
        let (d, f) = clear_dir_contents(Path::new(&expanded));
        deleted += d;
        freed += f;
    }

    if elevated {
        for svc in ["bits", "wuauserv", "dosvc"] {
            let _ = run_hidden("net.exe", &["start", svc]);
        }
    }

    let note = if elevated {
        format!(
            "Caché de Windows Update limpiada ({} archivos, {:.1} MB; servicios reiniciados).",
            deleted,
            freed as f64 / (1024.0 * 1024.0)
        )
    } else {
        format!(
            "Caché de Windows Update limpiada parcialmente ({} archivos; ejecutá como Admin para detener wuauserv y limpiar todo).",
            deleted
        )
    };
    (deleted, freed, note)
}

pub fn estimate_winsxs_temp() -> (u64, u64) {
    let p = expand_env_vars("%WINDIR%\\WinSxS\\Temp");
    let (f, b) = dir_stats(Path::new(&p));
    (f.max(1), b)
}

/// Runs official Microsoft DISM component store cleanup (/StartComponentCleanup /ResetBase)
pub fn clean_winsxs_components() -> Result<String, String> {
    if !crate::win_util::is_elevated() {
        return Err("WinSxS requiere ejecutar LapiCleaner como Administrador.".into());
    }
    let (code, stdout, stderr) = run_hidden(
        "dism.exe",
        &[
            "/Online",
            "/Cleanup-Image",
            "/StartComponentCleanup",
            "/ResetBase",
        ],
    )?;
    if code == 0 {
        Ok("Almacén de componentes WinSxS optimizado (/StartComponentCleanup /ResetBase).".into())
    } else {
        // Fallback without /ResetBase in case a pending reboot blocks ResetBase
        let (code2, _, _) = run_hidden(
            "dism.exe",
            &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
        )?;
        if code2 == 0 {
            Ok("Almacén WinSxS limpiado (/StartComponentCleanup).".into())
        } else {
            let msg = if !stderr.is_empty() { stderr } else { stdout };
            Err(format!("DISM WinSxS falló (código {}): {}", code, msg))
        }
    }
}

const WIN_OLD_DIRS: &[&str] = &[
    "C:\\Windows.old",
    "C:\\$WINDOWS.~BT",
    "C:\\$Windows.~WS",
    "C:\\ESD\\Windows",
];

pub fn estimate_windows_old() -> (u64, u64) {
    let mut files = 0u64;
    let mut bytes = 0u64;
    for raw in WIN_OLD_DIRS {
        let p = Path::new(raw);
        if p.exists() {
            let (f, b) = dir_stats(p);
            files += f;
            bytes += b;
        }
    }
    (files, bytes)
}

pub fn clean_windows_old() -> Result<(u64, u64, String), String> {
    let (est_files, est_bytes) = estimate_windows_old();
    if est_files == 0 && est_bytes == 0 {
        return Ok((0, 0, "No se encontraron instalaciones anteriores (Windows.old).".into()));
    }
    if !crate::win_util::is_elevated() {
        return Err("Eliminar Windows.old / $WINDOWS.~BT requiere ejecutar como Administrador.".into());
    }

    let mut removed_any = false;
    for raw in WIN_OLD_DIRS {
        let p = Path::new(raw);
        if !p.exists() {
            continue;
        }
        // Take ownership and remove safely using built-in Windows tools
        let _ = run_hidden("takeown.exe", &["/F", raw, "/A", "/R", "/D", "Y"]);
        let _ = run_hidden("icacls.exe", &[raw, "/grant", "Administrators:F", "/T", "/C", "/Q"]);
        let _ = run_hidden("cmd.exe", &["/C", "rmdir", "/S", "/Q", raw]);
        if !p.exists() {
            removed_any = true;
        }
    }

    let (rem_files, rem_bytes) = estimate_windows_old();
    let del_files = est_files.saturating_sub(rem_files);
    let freed_bytes = est_bytes.saturating_sub(rem_bytes);
    if removed_any || freed_bytes > 0 {
        Ok((
            del_files,
            freed_bytes,
            format!(
                "Instalaciones anteriores de Windows eliminadas ({:.2} GB liberados).",
                freed_bytes as f64 / (1024.0 * 1024.0 * 1024.0)
            ),
        ))
    } else {
        Err("No se pudo eliminar Windows.old (algunos archivos siguen protegidos por TrustedInstaller).".into())
    }
}

/// Finds superseded, unused third-party OEM drivers in DriverStore (never active or newest versions).
pub fn list_obsolete_oem_drivers() -> Vec<(String, String)> {
    let script = r#"
$active = @{}
Get-CimInstance Win32_PnPSignedDriver -ErrorAction SilentlyContinue | ForEach-Object {
    if ($_.InfName) { $active[$_.InfName.ToLower()] = $true }
}
$all = Get-WindowsDriver -Online -ErrorAction SilentlyContinue
if (-not $all) { '[]'; exit 0 }
$obsolete = @()
$groups = $all | Group-Object OriginalFileName, ProviderName, ClassName
foreach ($g in $groups) {
    if ($g.Count -le 1) { continue }
    $sorted = $g.Group | Sort-Object { try { [version]$_.Version } catch { [version]'0.0.0.0' } }, Date -Descending
    # Always keep index 0 (newest version) and any driver currently active on a device
    for ($i = 1; $i -lt $sorted.Count; $i++) {
        $drv = $sorted[$i]
        $inf = $drv.Driver
        if ($inf -and -not $active.ContainsKey($inf.ToLower())) {
            $obsolete += [PSCustomObject]@{ Inf = $inf; Label = "$($drv.ProviderName) - $($drv.ClassName) ($($drv.Version))" }
        }
    }
}
$obsolete | ConvertTo-Json -Compress
"#;
    let Ok((0, out, _)) = crate::win_util::run_powershell(script) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&out) else {
        return Vec::new();
    };
    let arr = match val {
        serde_json::Value::Array(a) => a,
        other if other.is_object() => vec![other],
        _ => vec![],
    };
    arr.into_iter()
        .filter_map(|v| {
            let inf = v.get("Inf")?.as_str()?.to_string();
            let label = v.get("Label").and_then(|s| s.as_str()).unwrap_or(&inf).to_string();
            Some((inf, label))
        })
        .collect()
}

/// Deletes superseded unused OEM drivers via `pnputil /delete-driver oemXX.inf` (WITHOUT /force for maximum safety!)
pub fn clean_obsolete_oem_drivers() -> Result<(u64, String), String> {
    if !crate::win_util::is_elevated() {
        return Err("Limpiar drivers antiguos de DriverStore requiere Administrador.".into());
    }
    let list = list_obsolete_oem_drivers();
    if list.is_empty() {
        return Ok((0, "DriverStore limpio: no se encontraron drivers antiguos duplicados.".into()));
    }
    let mut removed = 0u64;
    for (inf, _) in &list {
        // Deliberately NO /force flag so Windows kernel refuses to remove any driver still referenced
        if let Ok((0, _, _)) = run_hidden("pnputil.exe", &["/delete-driver", inf]) {
            removed += 1;
        }
    }
    Ok((
        removed,
        format!(
            "DriverStore: {} paquete(s) de drivers antiguos eliminados sin afectar dispositivos activos.",
            removed
        ),
    ))
}
