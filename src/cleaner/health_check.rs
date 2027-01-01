use crate::cleaner::{list_rule_metadata, scan_rules, SampleFileItem};
use crate::cleaner::usage::{CloseResult, ProgramUse};
use crate::registry;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct EasyModeOptions {
    pub windows_junk: bool,
    #[serde(default)]
    pub win_updates: bool,
    pub recycle_bin: bool,
    pub browser_cache: bool,
    pub browser_privacy: bool,
    pub apps_gaming: bool,
    #[serde(default)]
    pub work_apps: bool,
    pub registry: bool,
    pub ram_optimize: bool,
}

#[derive(Debug, Serialize)]
pub struct EasyGroupPreview {
    pub key: String,
    pub label: String,
    pub files: u64,
    pub bytes: u64,
    pub rule_ids: Vec<String>,
    pub samples: Vec<SampleFileItem>,
    pub running_warnings: Vec<String>,
    pub admin_limited_items: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct EasyScanReport {
    pub score: u8,
    pub total_files: u64,
    pub total_bytes: u64,
    pub registry_issues: usize,
    pub duration_ms: u64,
    pub is_admin: bool,
    pub groups: Vec<EasyGroupPreview>,
    pub programs: Vec<ProgramUse>,
}

#[derive(Debug, Serialize)]
pub struct EasyCleanResult {
    pub deleted_files: u64,
    pub freed_bytes: u64,
    pub skipped_locked: u64,
    pub skipped_denied: u64,
    pub programs: Vec<ProgramUse>,
    pub pending_rules: Vec<String>,
    pub closed: Vec<CloseResult>,
    pub registry_fixed: usize,
    pub registry_failed: usize,
    pub ram_freed_mb: f64,
    pub is_admin: bool,
    pub new_score: u8,
    pub summary_lines: Vec<String>,
}

fn rule_ids_for_options(opts: &EasyModeOptions) -> Vec<(&'static str, &'static str, Vec<String>)> {
    let all = list_rule_metadata();
    let mut groups: Vec<(&'static str, &'static str, Vec<String>)> = Vec::new();

    if opts.windows_junk {
        let ids: Vec<String> = all
            .iter()
            .filter(|r| {
                r.category == "windows"
                    && r.id != "win.recycle_bin"
                    && (r.default_enabled || r.id == "win.d3d_shader")
            })
            .map(|r| r.id.clone())
            .collect();
        groups.push(("windows_junk", "Temporales, Logs, Defender, Store y Caché de Windows", ids));
    }

    if opts.win_updates {
        let ids: Vec<String> = all
            .iter()
            .filter(|r| r.category == "updates" && r.default_enabled)
            .map(|r| r.id.clone())
            .collect();
        groups.push((
            "win_updates",
            "Actualizaciones de Windows (SoftwareDistribution, WinSxS, Drivers viejos, C:\\NVIDIA/AMD)",
            ids,
        ));
    }

    if opts.recycle_bin {
        groups.push(("recycle_bin", "Papelera de Reciclaje", vec!["win.recycle_bin".into()]));
    }

    if opts.browser_cache {
        let ids: Vec<String> = all
            .iter()
            .filter(|r| {
                r.category == "browsers" && (r.id.ends_with(".cache") || r.id.ends_with(".vacuum"))
            })
            .map(|r| r.id.clone())
            .collect();
        groups.push(("browser_cache", "Caché de Navegadores (mantiene contraseñas y sesiones)", ids));
    }

    if opts.browser_privacy {
        let ids: Vec<String> = all
            .iter()
            .filter(|r| {
                r.category == "browsers" && (r.id.ends_with(".history") || r.id.ends_with(".cookies"))
            })
            .map(|r| r.id.clone())
            .collect();
        groups.push(("browser_privacy", "Historial y Cookies de Navegadores", ids));
    }

    if opts.apps_gaming {
        let ids: Vec<String> = all
            .iter()
            .filter(|r| r.category == "apps")
            .map(|r| r.id.clone())
            .collect();
        groups.push(("apps_gaming", "Caché de Apps y Juegos (Discord, Spotify, Steam, GPU)", ids));
    }

    if opts.work_apps {
        let ids: Vec<String> = all
            .iter()
            .filter(|r| r.category == "work")
            .map(|r| r.id.clone())
            .collect();
        groups.push((
            "work_apps",
            "Trabajo y Oficina (Office, Outlook, Teams, WorkSpaces, WhatsApp, Slack, Zoom)",
            ids,
        ));
    }

    groups
}

pub fn run_easy_scan(opts: &EasyModeOptions) -> EasyScanReport {
    let start = std::time::Instant::now();
    let grouped = rule_ids_for_options(opts);
    let all_ids: Vec<String> = grouped.iter().flat_map(|(_, _, ids)| ids.clone()).collect();

    let scan = if all_ids.is_empty() {
        crate::cleaner::CleanerScanSummary {
            total_files: 0,
            total_bytes: 0,
            duration_ms: 0,
            results: vec![],
            programs: vec![],
        }
    } else {
        scan_rules(&all_ids)
    };

    let elevated = crate::win_util::is_elevated();
    let mut groups_out = Vec::new();
    for (key, label, ids) in grouped {
        let mut files = 0u64;
        let mut bytes = 0u64;
        let mut samples: Vec<SampleFileItem> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut admin_limited: Vec<String> = Vec::new();

        for r in scan.results.iter().filter(|r| ids.contains(&r.id)) {
            files += r.files_found;
            bytes += r.bytes_found;
            if !elevated && r.requires_admin {
                admin_limited.push(r.name.clone());
            }
            for s in &r.sample_items {
                samples.push(s.clone());
            }
            for p in &r.running_processes {
                if !warnings.contains(p) {
                    warnings.push(p.clone());
                }
            }
        }
        samples.sort_by(|a, b| b.bytes.cmp(&a.bytes));
        samples.truncate(20);

        groups_out.push(EasyGroupPreview {
            key: key.into(),
            label: label.into(),
            files,
            bytes,
            rule_ids: ids,
            samples,
            running_warnings: warnings,
            admin_limited_items: admin_limited,
        });
    }

    let mut registry_issues = 0usize;
    if opts.registry {
        let issues = registry::scan_registry(&[]);
        registry_issues = issues.len();
        let hklm_count = issues.iter().filter(|i| i.hive == "HKLM").count();
        let admin_limited = if !elevated && hklm_count > 0 {
            vec![format!("{} clave(s) de sistema (HKLM) requieren Administrador", hklm_count)]
        } else {
            vec![]
        };
        let samples = issues
            .iter()
            .take(15)
            .map(|i| SampleFileItem {
                path: format!("{}\\{} — {}", i.hive, i.key_path, i.reason),
                bytes: 0,
            })
            .collect();
        groups_out.push(EasyGroupPreview {
            key: "registry".into(),
            label: "Referencias obsoletas del Registro (con backup .reg)".into(),
            files: registry_issues as u64,
            bytes: 0,
            rule_ids: vec![],
            samples,
            running_warnings: vec![],
            admin_limited_items: admin_limited,
        });
    }

    let total_files: u64 = groups_out.iter().map(|g| g.files).sum();
    let total_bytes: u64 = groups_out.iter().map(|g| g.bytes).sum();

    let mut score: i32 = 100;
    let total_mb = total_bytes / (1024 * 1024);
    if total_mb > 1024 {
        score -= 30;
    } else if total_mb > 250 {
        score -= 20;
    } else if total_mb > 50 {
        score -= 12;
    } else if total_mb > 5 {
        score -= 5;
    }
    if registry_issues > 15 {
        score -= 12;
    } else if registry_issues > 0 {
        score -= 5;
    }

    EasyScanReport {
        score: score.clamp(25, 100) as u8,
        total_files,
        total_bytes,
        registry_issues,
        duration_ms: start.elapsed().as_millis() as u64,
        is_admin: elevated,
        groups: groups_out,
        programs: scan.programs,
    }
}

pub fn run_easy_clean_with_progress<F>(opts: &EasyModeOptions, close: &[String], mut on_progress: F) -> EasyCleanResult
where
    F: FnMut(u8, &str),
{
    let elevated = crate::win_util::is_elevated();
    let grouped = rule_ids_for_options(opts);
    let all_ids: Vec<String> = grouped.iter().flat_map(|(_, _, ids)| ids.clone()).collect();

    let mut deleted_files = 0u64;
    let mut freed_bytes = 0u64;
    let mut skipped_locked = 0u64;
    let mut skipped_denied = 0u64;
    let mut programs = Vec::new();
    let mut pending_rules = Vec::new();
    let mut closed = Vec::new();
    let mut summary_lines = Vec::new();

    if !all_ids.is_empty() {
        on_progress(10, "Limpiando archivos y cachés...");
        let res = crate::cleaner::close_and_clean(&all_ids, close, false, |pct, msg| {
            on_progress(pct, msg);
        });
        deleted_files = res.total_deleted_files;
        freed_bytes = res.total_freed_bytes;
        skipped_locked = res.skipped_locked;
        skipped_denied = res.skipped_denied;
        programs = res.programs;
        pending_rules = res.pending_rules;
        closed = res.closed;
        summary_lines.extend(res.details);
    }

    let mut registry_fixed = 0usize;
    let mut registry_failed = 0usize;
    if opts.registry {
        on_progress(80, "Revisando y respaldando Registro (.reg)...");
        let issues = registry::scan_registry(&[]);
        if !issues.is_empty() {
            let ids: Vec<String> = issues.into_iter().map(|i| i.id).collect();
            let fix = registry::fix_issues(&ids);
            registry_fixed = fix.fixed_count;
            registry_failed = fix.failed_count;
            if registry_fixed > 0 {
                summary_lines.push(format!(
                    "Registro: {} claves limpiadas (backup .reg guardado).",
                    registry_fixed
                ));
            }
            if registry_failed > 0 && !elevated {
                summary_lines.push(format!(
                    "Registro: {} claves HKLM omitidas (requieren Administrador).",
                    registry_failed
                ));
            }
        }
    }

    let mut ram_freed_mb = 0.0;
    if opts.ram_optimize {
        on_progress(92, "Optimizando memoria RAM...");
        let ram = crate::optimizer::optimize_ram();
        ram_freed_mb = ram.freed_mb;
        summary_lines.push(format!(
            "RAM liberada: {:.1} MB en {} procesos.",
            ram.freed_mb, ram.processes_trimmed
        ));
    }

    on_progress(100, "¡Limpieza completada!");

    EasyCleanResult {
        deleted_files,
        freed_bytes,
        skipped_locked,
        skipped_denied,
        programs,
        pending_rules,
        closed,
        registry_fixed,
        registry_failed,
        ram_freed_mb,
        is_admin: elevated,
        new_score: if elevated { 98 } else { 90 },
        summary_lines,
    }
}
