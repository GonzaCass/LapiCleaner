pub mod actions;
pub mod health_check;
pub mod rules;

use crate::cleaner::rules::{build_all_rules, CleanerRule, CleanerRuleMeta, FileTarget, SpecialAction};
use crate::win_util::{expand_env_vars, wildcard_match};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use sysinfo::System;
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize)]
pub struct SampleFileItem {
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuleScanResult {
    pub id: String,
    pub name: String,
    pub category: String,
    pub files_found: u64,
    pub bytes_found: u64,
    pub running_processes: Vec<String>,
    pub requires_admin: bool,
    pub sample_items: Vec<SampleFileItem>,
    pub target_locations: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CleanerScanSummary {
    pub total_files: u64,
    pub total_bytes: u64,
    pub duration_ms: u64,
    pub results: Vec<RuleScanResult>,
}

#[derive(Debug, Serialize)]
pub struct CleanerCleanSummary {
    pub total_deleted_files: u64,
    pub total_freed_bytes: u64,
    pub skipped_locked: u64,
    pub duration_ms: u64,
    pub details: Vec<String>,
}

pub fn list_rule_metadata() -> Vec<CleanerRuleMeta> {
    build_all_rules().into_iter().map(|r| r.meta).collect()
}

fn collect_target_files(target: &FileTarget) -> Vec<(PathBuf, u64)> {
    let expanded = expand_env_vars(&target.base_dir);
    let root = Path::new(&expanded);
    if !root.exists() {
        return Vec::new();
    }

    let cutoff = target.older_than_days.map(|days| {
        SystemTime::now()
            .checked_sub(Duration::from_secs(days * 86_400))
            .unwrap_or(SystemTime::UNIX_EPOCH)
    });

    let max_depth = if target.recursive { usize::MAX } else { 1 };
    let mut found = Vec::new();

    for entry in WalkDir::new(root)
        .max_depth(max_depth)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        let lower_name = fname.to_lowercase();
        if target.exclude_names.iter().any(|ex| ex == &lower_name) {
            continue;
        }
        let matches = target
            .patterns
            .iter()
            .any(|pat| wildcard_match(pat, &fname));
        if !matches {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Some(cut) = cutoff {
                if let Ok(mtime) = meta.modified() {
                    if mtime > cut {
                        continue;
                    }
                }
            }
            found.push((entry.into_path(), meta.len()));
        }
    }
    found
}

fn get_running_process_names() -> HashSet<String> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

pub fn scan_rules(rule_ids: &[String]) -> CleanerScanSummary {
    let start = std::time::Instant::now();
    let running = get_running_process_names();
    let id_set: HashSet<&str> = rule_ids.iter().map(|s| s.as_str()).collect();
    let all_rules: Vec<CleanerRule> = build_all_rules()
        .into_iter()
        .filter(|r| id_set.is_empty() || id_set.contains(r.meta.id.as_str()))
        .collect();

    let results: Vec<RuleScanResult> = all_rules
        .par_iter()
        .map(|rule| {
            let mut files_found = 0u64;
            let mut bytes_found = 0u64;
            let mut top_samples: Vec<SampleFileItem> = Vec::new();
            let mut target_locations: Vec<String> = Vec::new();

            for t in &rule.file_targets {
                let items = collect_target_files(t);
                if !items.is_empty() && target_locations.len() < 4 {
                    target_locations.push(t.base_dir.clone());
                }
                for (p, sz) in items {
                    files_found += 1;
                    bytes_found += sz;
                    if top_samples.len() < 25 {
                        top_samples.push(SampleFileItem {
                            path: p.to_string_lossy().to_string(),
                            bytes: sz,
                        });
                    } else if sz > top_samples.last().map(|s| s.bytes).unwrap_or(0) {
                        top_samples.pop();
                        top_samples.push(SampleFileItem {
                            path: p.to_string_lossy().to_string(),
                            bytes: sz,
                        });
                        top_samples.sort_by(|a, b| b.bytes.cmp(&a.bytes));
                    }
                }
            }
            top_samples.sort_by(|a, b| b.bytes.cmp(&a.bytes));

            if let Some(action) = &rule.special_action {
                match action {
                    SpecialAction::EmptyRecycleBin => {
                        let (items, sz) = actions::query_recycle_bin_stats();
                        files_found += items;
                        bytes_found += sz;
                        if items > 0 {
                            top_samples.push(SampleFileItem {
                                path: format!("Papelera de Reciclaje ({} elementos)", items),
                                bytes: sz,
                            });
                        }
                    }
                    SpecialAction::FlushDnsCache => {
                        files_found += 1;
                        top_samples.push(SampleFileItem {
                            path: "Tabla de resolución DNS de Windows (ipconfig /flushdns)".into(),
                            bytes: 0,
                        });
                    }
                    SpecialAction::ClearClipboard => {
                        files_found += 1;
                        top_samples.push(SampleFileItem {
                            path: "Contenido actual en memoria del Portapapeles".into(),
                            bytes: 0,
                        });
                    }
                    SpecialAction::CleanExplorerMru | SpecialAction::CleanRecentDocs => {
                        let c = actions::count_explorer_mru();
                        files_found += c;
                        if c > 0 {
                            top_samples.push(SampleFileItem {
                                path: format!("Entradas MRU del Explorador ({} claves)", c),
                                bytes: 0,
                            });
                        }
                    }
                    SpecialAction::CompactBrowserSqlite(dirs) => {
                        let (dbs, est) = actions::estimate_sqlite_compact(dirs);
                        files_found += dbs;
                        bytes_found += est;
                        if dbs > 0 {
                            top_samples.push(SampleFileItem {
                                path: format!("Compactación VACUUM en {} bases SQLite (sin borrar datos)", dbs),
                                bytes: est,
                            });
                        }
                    }
                    SpecialAction::CleanWindowsEventLogs => {
                        files_found += 3;
                        top_samples.push(SampleFileItem {
                            path: "Event Logs de Windows: Application, System y Setup".into(),
                            bytes: 0,
                        });
                    }
                    SpecialAction::CleanWindowsUpdateCache => {
                        let (f, b) = actions::estimate_windows_update_cache();
                        files_found += f;
                        bytes_found += b;
                        if f > 0 || b > 0 {
                            top_samples.push(SampleFileItem {
                                path: "C:\\Windows\\SoftwareDistribution\\Download + DeliveryOptimization + USOShared".into(),
                                bytes: b,
                            });
                        }
                    }
                    SpecialAction::CleanWinSxS => {
                        let (f, b) = actions::estimate_winsxs_temp();
                        files_found += f;
                        bytes_found += b;
                        top_samples.push(SampleFileItem {
                            path: "DISM /Online /Cleanup-Image /StartComponentCleanup /ResetBase (WinSxS)".into(),
                            bytes: b,
                        });
                    }
                    SpecialAction::CleanWindowsOld => {
                        let (f, b) = actions::estimate_windows_old();
                        files_found += f;
                        bytes_found += b;
                        if f > 0 || b > 0 {
                            top_samples.push(SampleFileItem {
                                path: "C:\\Windows.old / C:\\$WINDOWS.~BT / C:\\$Windows.~WS".into(),
                                bytes: b,
                            });
                        }
                    }
                    SpecialAction::CleanOldDrivers => {
                        let list = actions::list_obsolete_oem_drivers();
                        files_found += list.len() as u64;
                        for (inf, label) in list.into_iter().take(15) {
                            top_samples.push(SampleFileItem {
                                path: format!("Driver antiguo sin uso: {} ({})", label, inf),
                                bytes: 0,
                            });
                        }
                    }
                }
            }

            let active: Vec<String> = rule
                .meta
                .active_processes
                .iter()
                .filter(|p| running.contains(&p.to_lowercase()))
                .cloned()
                .collect();

            RuleScanResult {
                id: rule.meta.id.clone(),
                name: rule.meta.name.clone(),
                category: rule.meta.category.clone(),
                files_found,
                bytes_found,
                running_processes: active,
                requires_admin: rule.meta.requires_admin,
                sample_items: top_samples,
                target_locations,
            }
        })
        .collect();

    let total_files = results.iter().map(|r| r.files_found).sum();
    let total_bytes = results.iter().map(|r| r.bytes_found).sum();

    CleanerScanSummary {
        total_files,
        total_bytes,
        duration_ms: start.elapsed().as_millis() as u64,
        results,
    }
}

pub fn clean_rules(rule_ids: &[String]) -> CleanerCleanSummary {
    clean_rules_with_progress(rule_ids, |_, _| {})
}

pub fn clean_rules_with_progress<F>(rule_ids: &[String], mut on_progress: F) -> CleanerCleanSummary
where
    F: FnMut(u8, &str),
{
    let start = std::time::Instant::now();
    let running = get_running_process_names();
    let id_set: HashSet<&str> = rule_ids.iter().map(|s| s.as_str()).collect();
    let selected: Vec<CleanerRule> = build_all_rules()
        .into_iter()
        .filter(|r| id_set.contains(r.meta.id.as_str()))
        .collect();

    let total_rules = selected.len().max(1);
    let mut total_deleted = 0u64;
    let mut total_freed = 0u64;
    let mut skipped_locked = 0u64;
    let mut details = Vec::new();

    for (idx, rule) in selected.into_iter().enumerate() {
        let pct = (10 + ((idx * 65) / total_rules)) as u8;
        on_progress(pct, &format!("Limpiando: {}", rule.meta.name));

        let mut rule_deleted = 0u64;
        let mut rule_freed = 0u64;

        let browser_is_open = rule
            .meta
            .active_processes
            .iter()
            .any(|p| running.contains(&p.to_lowercase()));

        // Collect and delete files in parallel per rule for blazing speed
        let all_files: Vec<(PathBuf, u64)> = rule
            .file_targets
            .par_iter()
            .flat_map(|t| collect_target_files(t))
            .collect();

        let (del_cnt, freed_sz, lock_cnt) = all_files
            .par_iter()
            .fold(
                || (0u64, 0u64, 0u64),
                |(d, f, l), (p, sz)| match std::fs::remove_file(p) {
                    Ok(()) => (d + 1, f + *sz, l),
                    Err(_) => (d, f, l + 1),
                },
            )
            .reduce(|| (0, 0, 0), |(d1, f1, l1), (d2, f2, l2)| (d1 + d2, f1 + f2, l1 + l2));

        rule_deleted += del_cnt;
        rule_freed += freed_sz;
        skipped_locked += lock_cnt;

        if let Some(action) = &rule.special_action {
            match action {
                SpecialAction::EmptyRecycleBin => {
                    if let Ok((items, sz)) = actions::empty_recycle_bin() {
                        rule_deleted += items;
                        rule_freed += sz;
                        if items > 0 {
                            details.push(format!("Papelera vaciada ({} elementos)", items));
                        }
                    }
                }
                SpecialAction::FlushDnsCache => {
                    if let Ok(msg) = actions::flush_dns_cache() {
                        rule_deleted += 1;
                        details.push(msg);
                    }
                }
                SpecialAction::ClearClipboard => {
                    if actions::clear_clipboard().is_ok() {
                        rule_deleted += 1;
                        details.push("Portapapeles limpiado.".into());
                    }
                }
                SpecialAction::CleanExplorerMru | SpecialAction::CleanRecentDocs => {
                    let c = actions::clean_explorer_mru();
                    rule_deleted += c;
                    if c > 0 {
                        details.push(format!("{} entradas MRU limpiadas.", c));
                    }
                }
                SpecialAction::CompactBrowserSqlite(dirs) => {
                    if !browser_is_open {
                        let (c, saved) = actions::compact_sqlite_dbs(dirs);
                        rule_deleted += c;
                        rule_freed += saved;
                        if c > 0 {
                            details.push(format!(
                                "{}: {} bases SQLite compactadas ({:.1} KB)",
                                rule.meta.name,
                                c,
                                saved as f64 / 1024.0
                            ));
                        }
                    }
                }
                SpecialAction::CleanWindowsEventLogs => {
                    if let Ok(c) = actions::clean_windows_event_logs() {
                        rule_deleted += c;
                        details.push(format!("{} registros de eventos limpiados.", c));
                    }
                }
                SpecialAction::CleanWindowsUpdateCache => {
                    let (d, f, note) = actions::clean_windows_update_cache();
                    rule_deleted += d;
                    rule_freed += f;
                    details.push(note);
                }
                SpecialAction::CleanWinSxS => {
                    on_progress(pct, "Optimizando WinSxS con DISM (puede tardar 1-2 min)...");
                    match actions::clean_winsxs_components() {
                        Ok(msg) => {
                            rule_deleted += 1;
                            details.push(msg);
                        }
                        Err(err) => {
                            details.push(format!("WinSxS omitido: {}", err));
                        }
                    }
                }
                SpecialAction::CleanWindowsOld => {
                    on_progress(pct, "Eliminando instalaciones anteriores (Windows.old)...");
                    match actions::clean_windows_old() {
                        Ok((d, f, msg)) => {
                            rule_deleted += d;
                            rule_freed += f;
                            if d > 0 || f > 0 {
                                details.push(msg);
                            }
                        }
                        Err(err) => {
                            details.push(format!("Windows.old omitido: {}", err));
                        }
                    }
                }
                SpecialAction::CleanOldDrivers => {
                    on_progress(pct, "Limpiando drivers obsoletos en DriverStore...");
                    match actions::clean_obsolete_oem_drivers() {
                        Ok((d, msg)) => {
                            rule_deleted += d;
                            if d > 0 {
                                details.push(msg);
                            }
                        }
                        Err(err) => {
                            details.push(format!("DriverStore omitido: {}", err));
                        }
                    }
                }
            }
        }

        if rule_deleted > 0 || rule_freed > 0 {
            total_deleted += rule_deleted;
            total_freed += rule_freed;
            details.push(format!(
                "{}: {} elementos ({:.2} MB)",
                rule.meta.name,
                rule_deleted,
                rule_freed as f64 / (1024.0 * 1024.0)
            ));
        }
    }

    CleanerCleanSummary {
        total_deleted_files: total_deleted,
        total_freed_bytes: total_freed,
        skipped_locked,
        duration_ms: start.elapsed().as_millis() as u64,
        details,
    }
}
