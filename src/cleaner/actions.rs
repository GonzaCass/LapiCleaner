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
