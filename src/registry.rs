use crate::win_util::{app_data_dir, expand_env_vars, run_hidden};
use chrono::Local;
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Clone, Serialize)]
pub struct RegistryIssue {
    pub id: String,
    pub category: String,
    pub hive: String, // "HKCU" or "HKLM"
    pub key_path: String,
    pub value_name: Option<String>, // None = delete entire subkey
    pub data_preview: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct RegistryFixResult {
    pub fixed_count: usize,
    pub failed_count: usize,
    pub backup_path: Option<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct RegistryBackupItem {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified: String,
}

static LAST_SCAN: OnceLock<Mutex<Vec<RegistryIssue>>> = OnceLock::new();

fn last_scan_store() -> &'static Mutex<Vec<RegistryIssue>> {
    LAST_SCAN.get_or_init(|| Mutex::new(Vec::new()))
}

fn extract_exe_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let expanded = expand_env_vars(trimmed);
    let candidate = if let Some(rest) = expanded.strip_prefix('"') {
        rest.split('"').next().unwrap_or("").to_string()
    } else {
        // Take up to .exe / .dll / .bat / .cmd / .msi / .wav / .ttf / .otf if present
        let lower = expanded.to_lowercase();
        let exts = [".exe", ".dll", ".msi", ".bat", ".cmd", ".wav", ".ttf", ".otf", ".fon", ".ttc"];
        let mut cut = None;
        for ext in exts {
            if let Some(pos) = lower.find(ext) {
                cut = Some(pos + ext.len());
                break;
            }
        }
        if let Some(end) = cut {
            expanded[..end].to_string()
        } else {
            expanded.split_whitespace().next().unwrap_or("").to_string()
        }
    };

    let clean = candidate.trim().trim_matches('"').to_string();
    // Must look like an absolute Windows path (e.g. C:\...)
    if clean.len() >= 3 && clean.as_bytes()[1] == b':' && (clean.as_bytes()[2] == b'\\' || clean.as_bytes()[2] == b'/') {
        Some(clean)
    } else {
        None
    }
}

pub fn scan_registry(categories: &[String]) -> Vec<RegistryIssue> {
    let filter: HashSet<&str> = categories.iter().map(|s| s.as_str()).collect();
    let want = |cat: &str| filter.is_empty() || filter.contains(cat);

    let mut issues = Vec::new();
    let mut seq = 0usize;
    let mut next_id = || {
        seq += 1;
        format!("reg_{}", seq)
    };

    // 1. Missing Shared DLLs
    if want("MissingSharedDlls") {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let path = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs";
        if let Ok(key) = hklm.open_subkey(path) {
            for (name, _) in key.enum_values().filter_map(|v| v.ok()) {
                if let Some(p) = extract_exe_path(&name) {
                    if !Path::new(&p).exists() {
                        issues.push(RegistryIssue {
                            id: next_id(),
                            category: "MissingSharedDlls".into(),
                            hive: "HKLM".into(),
                            key_path: path.into(),
                            value_name: Some(name.clone()),
                            data_preview: p,
                            reason: "DLL compartida ya no existe en disco.".into(),
                        });
                    }
                }
            }
        }
    }

    // 2. Application Paths
    if want("ApplicationPaths") {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let base = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths";
        if let Ok(key) = hklm.open_subkey(base) {
            for sub_name in key.enum_keys().filter_map(|k| k.ok()) {
                let full_sub = format!("{}\\{}", base, sub_name);
                if let Ok(sub) = hklm.open_subkey(&full_sub) {
                    if let Ok(val) = sub.get_value::<String, _>("") {
                        if let Some(p) = extract_exe_path(&val) {
                            if !Path::new(&p).exists() {
                                issues.push(RegistryIssue {
                                    id: next_id(),
                                    category: "ApplicationPaths".into(),
                                    hive: "HKLM".into(),
                                    key_path: full_sub,
                                    value_name: None,
                                    data_preview: p,
                                    reason: "Ruta de aplicación apunta a un ejecutable eliminado.".into(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. MUICache (stale cached app names for removed binaries)
    if want("MUICache") {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let path = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache";
        if let Ok(key) = hkcu.open_subkey(path) {
            for (name, _) in key.enum_values().filter_map(|v| v.ok()) {
                if name.starts_with("LangID") || name.starts_with('@') {
                    continue;
                }
                if let Some(p) = extract_exe_path(&name) {
                    if !Path::new(&p).exists() {
                        issues.push(RegistryIssue {
                            id: next_id(),
                            category: "MUICache".into(),
                            hive: "HKCU".into(),
                            key_path: path.into(),
                            value_name: Some(name.clone()),
                            data_preview: p,
                            reason: "Entrada de caché MUI de un programa que ya no existe.".into(),
                        });
                    }
                }
            }
        }
    }

    // 4. RunAtStartup (broken Run entries)
    if want("RunAtStartup") {
        let run_locations = [
            ("HKCU", HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            ("HKLM", HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run"),
            ("HKLM", HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run"),
        ];
        for (hive_str, hive_id, path) in run_locations {
            let root = RegKey::predef(hive_id);
            if let Ok(key) = root.open_subkey(path) {
                for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
                    let s = val.to_string();
                    if let Some(p) = extract_exe_path(&s) {
                        if !Path::new(&p).exists() {
                            issues.push(RegistryIssue {
                                id: next_id(),
                                category: "RunAtStartup".into(),
                                hive: hive_str.into(),
                                key_path: path.into(),
                                value_name: Some(name),
                                data_preview: p,
                                reason: "Programa de inicio apunta a un archivo inexistente.".into(),
                            });
                        }
                    }
                }
            }
        }
    }

    // 5. Fonts
    if want("Fonts") {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let path = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        if let Ok(key) = hklm.open_subkey(path) {
            for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
                let f = val.to_string().trim().to_string();
                if f.is_empty() {
                    continue;
                }
                let full = if f.contains(':') {
                    expand_env_vars(&f)
                } else {
                    format!("{}\\Fonts\\{}", windir, f)
                };
                if !Path::new(&full).exists() {
                    issues.push(RegistryIssue {
                        id: next_id(),
                        category: "Fonts".into(),
                        hive: "HKLM".into(),
                        key_path: path.into(),
                        value_name: Some(name),
                        data_preview: full,
                        reason: "Archivo de fuente registrado ya no existe.".into(),
                    });
                }
            }
        }
    }

    // 6. FirewallRules referencing missing executables
    if want("FirewallRules") {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let path = "SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy\\FirewallRules";
        if let Ok(key) = hklm.open_subkey(path) {
            for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
                let s = val.to_string();
                if let Some(idx) = s.find("|App=") {
                    let rest = &s[idx + 5..];
                    let app_raw = rest.split('|').next().unwrap_or("");
                    let expanded = expand_env_vars(app_raw);
                    if let Some(p) = extract_exe_path(&expanded) {
                        if !p.to_lowercase().contains("\\windows\\") && !Path::new(&p).exists() {
                            issues.push(RegistryIssue {
                                id: next_id(),
                                category: "FirewallRules".into(),
                                hive: "HKLM".into(),
                                key_path: path.into(),
                                value_name: Some(name),
                                data_preview: p,
                                reason: "Regla de Firewall huérfana para un ejecutable eliminado.".into(),
                            });
                        }
                    }
                }
            }
        }
    }

    // 7. Obsolete Uninstall entries
    if want("ObsoleteSoftware") {
        let uninstall_paths = [
            ("HKCU", HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
            ("HKLM", HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
            ("HKLM", HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        ];
        for (hive_str, hive_id, base) in uninstall_paths {
            let root = RegKey::predef(hive_id);
            if let Ok(key) = root.open_subkey(base) {
                for sub_name in key.enum_keys().filter_map(|k| k.ok()) {
                    let full_sub = format!("{}\\{}", base, sub_name);
                    if let Ok(sub) = root.open_subkey(&full_sub) {
                        let sys_comp: u32 = sub.get_value("SystemComponent").unwrap_or(0);
                        if sys_comp == 1 {
                            continue;
                        }
                        if let Ok(uninst) = sub.get_value::<String, _>("UninstallString") {
                            let lower = uninst.to_lowercase();
                            if lower.contains("msiexec") || lower.contains("rundll32") {
                                continue;
                            }
                            if let Some(p) = extract_exe_path(&uninst) {
                                if !Path::new(&p).exists() {
                                    issues.push(RegistryIssue {
                                        id: next_id(),
                                        category: "ObsoleteSoftware".into(),
                                        hive: hive_str.into(),
                                        key_path: full_sub,
                                        value_name: None,
                                        data_preview: p,
                                        reason: "Desinstalador de programa apunta a un archivo eliminado.".into(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 8. SoundEvents
    if want("SoundEvents") {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let base = "AppEvents\\Schemes\\Apps\\.Default";
        if let Ok(key) = hkcu.open_subkey(base) {
            for event_name in key.enum_keys().filter_map(|k| k.ok()) {
                let curr_path = format!("{}\\{}\\.Current", base, event_name);
                if let Ok(curr) = hkcu.open_subkey(&curr_path) {
                    if let Ok(wav) = curr.get_value::<String, _>("") {
                        if let Some(p) = extract_exe_path(&wav) {
                            if !Path::new(&p).exists() {
                                issues.push(RegistryIssue {
                                    id: next_id(),
                                    category: "SoundEvents".into(),
                                    hive: "HKCU".into(),
                                    key_path: curr_path,
                                    value_name: Some("".into()),
                                    data_preview: p,
                                    reason: "Archivo .wav de evento de sonido no encontrado.".into(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(mut guard) = last_scan_store().lock() {
        *guard = issues.clone();
    }
    issues
}

fn escape_reg_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Fast native pure-Rust .reg backup of the exact values/keys being modified (zero reg.exe hangs!)
fn create_backup(selected: &[RegistryIssue]) -> Option<String> {
    let dir = app_data_dir().join("backups");
    let _ = std::fs::create_dir_all(&dir);
    let ts = Local::now().format("%Y%m%d_%H%M%S");
    let backup_file = dir.join(format!("registry_backup_{}.reg", ts));

    let mut content = String::from(
        "Windows Registry Editor Version 5.00\r\n; LapiCleaner Automatic Registry Backup\r\n\r\n",
    );

    // Group selected values by (hive, key_path)
    let mut by_key: std::collections::BTreeMap<(&str, &str), Vec<&RegistryIssue>> =
        std::collections::BTreeMap::new();
    for item in selected {
        by_key
            .entry((item.hive.as_str(), item.key_path.as_str()))
            .or_default()
            .push(item);
    }

    for ((hive, key_path), items) in by_key {
        let root_name = if hive == "HKCU" {
            "HKEY_CURRENT_USER"
        } else {
            "HKEY_LOCAL_MACHINE"
        };
        let root = RegKey::predef(if hive == "HKCU" {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        });
        let Ok(key) = root.open_subkey(key_path) else {
            continue;
        };

        content.push_str(&format!("[{}\\{}]\r\n", root_name, key_path));
        let dump_all = items.iter().any(|i| i.value_name.is_none());

        let write_val = |buf: &mut String, name: &str, rv: &winreg::RegValue| {
            let lhs = if name.is_empty() {
                "@".to_string()
            } else {
                format!("\"{}\"", escape_reg_str(name))
            };
            match rv.vtype {
                REG_SZ => {
                    let s = rv.to_string();
                    buf.push_str(&format!("{}=\"{}\"\r\n", lhs, escape_reg_str(&s)));
                }
                REG_DWORD if rv.bytes.len() == 4 => {
                    let v = u32::from_le_bytes([rv.bytes[0], rv.bytes[1], rv.bytes[2], rv.bytes[3]]);
                    buf.push_str(&format!("{}=dword:{:08x}\r\n", lhs, v));
                }
                _ => {
                    let hex: Vec<String> = rv.bytes.iter().map(|b| format!("{:02x}", b)).collect();
                    let tcode = rv.vtype.clone() as u32;
                    buf.push_str(&format!("{}=hex({:x}):{}\r\n", lhs, tcode, hex.join(",")));
                }
            }
        };

        if dump_all {
            for (vname, rv) in key.enum_values().filter_map(|v| v.ok()) {
                write_val(&mut content, &vname, &rv);
            }
        } else {
            for item in items {
                if let Some(vname) = &item.value_name {
                    if let Ok(rv) = key.get_raw_value(vname) {
                        write_val(&mut content, vname, &rv);
                    }
                }
            }
        }
        content.push_str("\r\n");
    }

    if std::fs::write(&backup_file, content.as_bytes()).is_ok() {
        Some(backup_file.to_string_lossy().to_string())
    } else {
        None
    }
}

pub fn fix_issues(issue_ids: &[String]) -> RegistryFixResult {
    let id_set: HashSet<&str> = issue_ids.iter().map(|s| s.as_str()).collect();
    let selected: Vec<RegistryIssue> = last_scan_store()
        .lock()
        .map(|g| {
            g.iter()
                .filter(|i| id_set.contains(i.id.as_str()))
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    if selected.is_empty() {
        return RegistryFixResult {
            fixed_count: 0,
            failed_count: 0,
            backup_path: None,
            errors: vec!["No hay elementos seleccionados.".into()],
        };
    }

    let backup_path = create_backup(&selected);
    let mut fixed_count = 0usize;
    let mut failed_count = 0usize;
    let mut errors = Vec::new();

    for issue in &selected {
        let root = if issue.hive == "HKCU" {
            RegKey::predef(HKEY_CURRENT_USER)
        } else {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        };

        let res = if let Some(val_name) = &issue.value_name {
            match root.open_subkey_with_flags(&issue.key_path, KEY_SET_VALUE) {
                Ok(key) => key.delete_value(val_name),
                Err(e) => Err(e),
            }
        } else {
            root.delete_subkey_all(&issue.key_path)
        };

        match res {
            Ok(()) => fixed_count += 1,
            Err(e) => {
                failed_count += 1;
                if errors.len() < 10 {
                    errors.push(format!("{}\\{}: {}", issue.hive, issue.key_path, e));
                }
            }
        }
    }

    RegistryFixResult {
        fixed_count,
        failed_count,
        backup_path,
        errors,
    }
}

pub fn list_backups() -> Vec<RegistryBackupItem> {
    let dir = app_data_dir().join("backups");
    let mut list = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("reg") {
                if let Ok(meta) = entry.metadata() {
                    let modified = meta
                        .modified()
                        .ok()
                        .map(|t| {
                            let dt: chrono::DateTime<Local> = t.into();
                            dt.format("%Y-%m-%d %H:%M:%S").to_string()
                        })
                        .unwrap_or_default();
                    list.push(RegistryBackupItem {
                        filename: entry.file_name().to_string_lossy().to_string(),
                        path: p.to_string_lossy().to_string(),
                        size_bytes: meta.len(),
                        modified,
                    });
                }
            }
        }
    }
    list.sort_by(|a, b| b.modified.cmp(&a.modified));
    list
}

pub fn restore_backup(path: &str) -> Result<String, String> {
    if !Path::new(path).exists() {
        return Err("Archivo de backup no encontrado.".into());
    }
    let (code, stdout, stderr) = run_hidden("reg.exe", &["import", path])?;
    if code == 0 {
        Ok(if stdout.is_empty() {
            "Backup de registro restaurado exitosamente.".into()
        } else {
            stdout
        })
    } else {
        Err(format!("Error al restaurar backup (¿requiere Admin?): {}", stderr))
    }
}
