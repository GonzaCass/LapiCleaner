use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CleanerRuleMeta {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String, // "windows", "updates", "browsers", "work", "apps", "dev"
    pub default_enabled: bool,
    pub warning: Option<String>,
    pub active_processes: Vec<String>,
    pub requires_admin: bool,
}

#[derive(Debug, Clone)]
pub struct FileTarget {
    pub base_dir: String,
    pub patterns: Vec<String>,
    pub recursive: bool,
    pub older_than_days: Option<u64>,
    pub exclude_names: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum SpecialAction {
    EmptyRecycleBin,
    FlushDnsCache,
    ClearClipboard,
    CleanRecentDocs,
    CleanExplorerMru,
    CompactBrowserSqlite(Vec<String>),
    CleanWindowsEventLogs,
    CleanWindowsUpdateCache,
    CleanWinSxS,
    CleanWindowsOld,
    CleanOldDrivers,
}

#[derive(Debug, Clone)]
pub struct CleanerRule {
    pub meta: CleanerRuleMeta,
    pub file_targets: Vec<FileTarget>,
    pub special_action: Option<SpecialAction>,
}

fn ft(base_dir: &str, patterns: &[&str], recursive: bool) -> FileTarget {
    FileTarget {
        base_dir: base_dir.to_string(),
        patterns: patterns.iter().map(|s| s.to_string()).collect(),
        recursive,
        older_than_days: None,
        exclude_names: vec![],
    }
}

fn chromium_cache_targets(user_data: &str) -> Vec<FileTarget> {
    let profile_subdirs = [
        "Cache",
        "Code Cache",
        "GPUCache",
        "Media Cache",
        "GrShaderCache",
        "ShaderCache",
        "GraphiteDawnCache",
        "DawnWebGPUCache",
        "DawnGraphiteCache",
        "Service Worker\\CacheStorage",
        "Service Worker\\ScriptCache",
        "component_crx_cache",
    ];
    let mut targets = Vec::new();
    for prof in ["Default", "Profile 1", "Profile 2", "Profile 3"] {
        for sub in profile_subdirs {
            targets.push(ft(&format!("{}\\{}\\{}", user_data, prof, sub), &["*"], true));
        }
    }
    for root_sub in ["GrShaderCache", "ShaderCache", "GraphiteDawnCache", "Crashpad\\reports"] {
        targets.push(ft(&format!("{}\\{}", user_data, root_sub), &["*"], true));
    }
    targets
}

fn chromium_history_targets(user_data: &str) -> Vec<FileTarget> {
    let mut targets = Vec::new();
    for prof in ["Default", "Profile 1", "Profile 2", "Profile 3"] {
        targets.push(ft(
            &format!("{}\\{}", user_data, prof),
            &[
                "History",
                "History-journal",
                "Archived History",
                "Visited Links",
                "Top Sites",
                "Top Sites-journal",
                "Network Action Predictor",
                "History Provider Cache",
                "Shortcuts",
                "Shortcuts-journal",
            ],
            false,
        ));
    }
    targets
}

fn chromium_cookies_targets(user_data: &str) -> Vec<FileTarget> {
    let mut targets = Vec::new();
    for prof in ["Default", "Profile 1", "Profile 2", "Profile 3"] {
        targets.push(ft(
            &format!("{}\\{}\\Network", user_data, prof),
            &["Cookies", "Cookies-journal", "Trust Tokens", "Reporting and NEL"],
            false,
        ));
        targets.push(ft(
            &format!("{}\\{}", user_data, prof),
            &["Cookies", "Cookies-journal", "QuotaManager", "QuotaManager-journal"],
            false,
        ));
    }
    targets
}

fn chromium_sqlite_dirs(user_data: &str) -> Vec<String> {
    ["Default", "Profile 1", "Profile 2"]
        .iter()
        .map(|p| format!("{}\\{}", user_data, p))
        .collect()
}

pub fn build_all_rules() -> Vec<CleanerRule> {
    let mut rules = Vec::new();

    // =========================================================================
    // 1. SISTEMA WINDOWS (Derived from CCleaner 7 ccleaner.ini + enhancements)
    // =========================================================================
    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.temp".into(),
            name: "Archivos Temporales de Windows".into(),
            description: "Limpia %TEMP%, %TMP%, C:\\Windows\\Temp y archivos .tmp/.old huérfanos.".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%TEMP%", &["*"], true),
            ft("%WINDIR%\\Temp", &["*"], true),
            ft("%WINDIR%", &["*.tmp", "*.old"], false),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.recycle_bin".into(),
            name: "Papelera de Reciclaje".into(),
            description: "Vacía de forma nativa la Papelera de Reciclaje de todas las unidades.".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::EmptyRecycleBin),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.memory_dumps".into(),
            name: "Volcados de Memoria y CrashDumps".into(),
            description: "Elimina volcados de pantalla azul (BSOD), Minidump, LiveKernelReports y CrashDumps.".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%WINDIR%", &["memory.dmp"], false),
            ft("%WINDIR%\\MiniDump", &["*.dmp"], false),
            ft("%WINDIR%\\LiveKernelReports", &["*.dmp"], true),
            ft("%LOCALAPPDATA%\\CrashDumps", &["*.dmp"], false),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.thumbnails".into(),
            name: "Caché de Miniaturas e Iconos".into(),
            description: "Limpia thumbcache_*.db e iconcache_*.db del Explorador de Windows.".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer", &["thumbcache_*.db", "iconcache_*.db", "*.tmp"], false),
            ft("%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer\\ThumbCacheToDelete", &["*.db", "*.tmp"], false),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.logs".into(),
            name: "Archivos de Registro (Logs) de Windows".into(),
            description: "Elimina logs acumulados de CBS, Panther, SoftwareDistribution, Debug y .NET (preserva PFRO.log).".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![
            FileTarget {
                base_dir: "%WINDIR%".into(),
                patterns: vec!["*.log".into(), "*.bak".into()],
                recursive: false,
                older_than_days: None,
                exclude_names: vec!["pfro.log".into()],
            },
            ft("%WINDIR%\\Logs", &["*.log", "*.cab"], true),
            ft("%WINDIR%\\Debug", &["*.log", "*.bak"], true),
            ft("%WINDIR%\\Panther", &["setupact.log", "setuperr.log"], true),
            ft("%WINDIR%\\SoftwareDistribution\\DataStore\\Logs", &["*.log"], false),
            ft("%WINDIR%\\inf", &["setupapi.app.log", "setupapi.dev.log"], false),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.wer".into(),
            name: "Informes de Errores de Windows (WER)".into(),
            description: "Elimina archivos archivados y colas de Windows Error Reporting.".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%PROGRAMDATA%\\Microsoft\\Windows\\WER\\ReportArchive", &["*"], true),
            ft("%PROGRAMDATA%\\Microsoft\\Windows\\WER\\ReportQueue", &["*"], true),
            ft("%PROGRAMDATA%\\Microsoft\\Windows\\WER\\Temp", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Windows\\WER\\ReportArchive", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Windows\\WER\\ReportQueue", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Windows\\WER\\Temp", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.d3d_shader".into(),
            name: "Caché de Shaders DirectX (D3DSCache)".into(),
            description: "Limpia shaders compilados antiguos de DirectX para liberar espacio y evitar stuttering.".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\D3DSCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\DirectX Shader Cache", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.delivery_opt".into(),
            name: "Caché de Windows Update y Delivery Optimization".into(),
            description: "Pausa brevemente wuauserv/bits/dosvc, borra descargas residuales de Windows Update y caché P2P, y reinicia los servicios.".into(),
            category: "updates".into(),
            default_enabled: true,
            warning: None,
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::CleanWindowsUpdateCache),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.winsxs".into(),
            name: "Componentes Antiguos de Windows Update (WinSxS)".into(),
            description: "Ejecuta DISM /StartComponentCleanup /ResetBase para eliminar versiones reemplazadas de actualizaciones (puede liberar varios GB).".into(),
            category: "updates".into(),
            default_enabled: true,
            warning: Some("Requiere Administrador. Tarda 1–3 min y consolida las actualizaciones ya instaladas.".into()),
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::CleanWinSxS),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.windows_old".into(),
            name: "Instalaciones Anteriores de Windows (Windows.old / $WINDOWS.~BT)".into(),
            description: "Elimina respaldos gigantes de actualizaciones mayores de Windows (suele liberar 10–30 GB si existe).".into(),
            category: "updates".into(),
            default_enabled: false,
            warning: Some("Requiere Administrador. Después no podrás revertir a la versión anterior de Windows.".into()),
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::CleanWindowsOld),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.old_drivers".into(),
            name: "Drivers Antiguos Duplicados en DriverStore".into(),
            description: "Elimina versiones viejas de drivers (NVIDIA/AMD/Intel/etc.) que Windows Update dejó acumuladas y ya no usa ningún dispositivo.".into(),
            category: "updates".into(),
            default_enabled: true,
            warning: Some("Requiere Administrador. Nunca borra drivers activos ni la versión más reciente.".into()),
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::CleanOldDrivers),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.driver_extracts".into(),
            name: "Instaladores Descomprimidos de Drivers (C:\\NVIDIA y C:\\AMD)".into(),
            description: "Limpia carpetas de descompresión temporal de instaladores NVIDIA/AMD/Downloader que quedan ocupando varios GB.".into(),
            category: "updates".into(),
            default_enabled: true,
            warning: None,
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("C:\\NVIDIA", &["*"], true),
            ft("C:\\AMD", &["*"], true),
            ft("C:\\Intel\\Logs", &["*.log", "*.txt"], true),
            ft("%PROGRAMDATA%\\NVIDIA Corporation\\Downloader", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.defender_cache".into(),
            name: "Windows Defender - Historial de Escaneos y Logs".into(),
            description: "Elimina logs viejos y archivos de historial de escaneo de Defender (no toca firmas ni cuarentena).".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%PROGRAMDATA%\\Microsoft\\Windows Defender\\Scans\\History\\Results\\Quick", &["*"], true),
            ft("%PROGRAMDATA%\\Microsoft\\Windows Defender\\Scans\\History\\Results\\Resource", &["*"], true),
            ft("%PROGRAMDATA%\\Microsoft\\Windows Defender\\Support", &["*.log", "*.cab", "*.txt"], true),
            ft("%PROGRAMDATA%\\Microsoft\\Windows Defender\\Network Inspection System\\Support", &["*.log"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.store_winget".into(),
            name: "Microsoft Store, WebView2 y Caché de Winget".into(),
            description: "Limpia caché de descargas de Microsoft Store, temporales de Winget y WebView2 compartido.".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.WindowsStore_8wekyb3d8bbwe\\LocalCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.WindowsStore_8wekyb3d8bbwe\\AC\\INetCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.WindowsStore_8wekyb3d8bbwe\\TempState", &["*"], true),
            ft("%LOCALAPPDATA%\\Temp\\WinGet", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\\LocalState\\DiagOutputDir", &["*.log"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\EdgeWebView\\User Data\\Default\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\EdgeWebView\\User Data\\Default\\Code Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\EdgeWebView\\User Data\\Default\\GPUCache", &["*"], true),
            ft("%WINDIR%\\Downloaded Program Files", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.prefetch".into(),
            name: "Prefetch Antiguo (>14 días)".into(),
            description: "Elimina archivos .pf de Prefetch que no se usan hace más de 14 días (mantiene los recientes).".into(),
            category: "windows".into(),
            default_enabled: false,
            warning: Some("Requiere Administrador. Los primeros arranques de apps viejas pueden tardar 1 segundo más.".into()),
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![FileTarget {
            base_dir: "%WINDIR%\\Prefetch".into(),
            patterns: vec!["*.pf".into()],
            recursive: false,
            older_than_days: Some(14),
            exclude_names: vec![],
        }],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.etl".into(),
            name: "Event Trace Logs (.etl)".into(),
            description: "Elimina archivos de trazado diagnóstico .etl en Logs, Debug y Explorer.".into(),
            category: "windows".into(),
            default_enabled: false,
            warning: None,
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%WINDIR%\\Logs", &["*.etl"], true),
            ft("%WINDIR%\\Debug", &["*.etl"], false),
            ft("%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer", &["*.etl"], false),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.dns".into(),
            name: "Caché DNS".into(),
            description: "Vacía la tabla de resolución DNS de Windows (ipconfig /flushdns).".into(),
            category: "windows".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::FlushDnsCache),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.recent_jumplists".into(),
            name: "Documentos Recientes y Jump Lists".into(),
            description: "Borra accesos directos recientes y listas de tareas rápidas de la barra de tareas.".into(),
            category: "windows".into(),
            default_enabled: false,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%APPDATA%\\Microsoft\\Windows\\Recent", &["*.lnk"], false),
            ft("%APPDATA%\\Microsoft\\Windows\\Recent\\AutomaticDestinations", &["*"], false),
            ft("%APPDATA%\\Microsoft\\Windows\\Recent\\CustomDestinations", &["*"], false),
        ],
        special_action: Some(SpecialAction::CleanRecentDocs),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.explorer_mru".into(),
            name: "Historial de Búsqueda y Ejecutar (MRU)".into(),
            description: "Limpia RunMRU, TypedPaths, WordWheelQuery y RecentDocs del registro.".into(),
            category: "windows".into(),
            default_enabled: false,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::CleanExplorerMru),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.clipboard".into(),
            name: "Portapapeles".into(),
            description: "Borra el contenido actual guardado en la memoria del portapapeles.".into(),
            category: "windows".into(),
            default_enabled: false,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::ClearClipboard),
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "win.event_logs".into(),
            name: "Registros de Eventos de Windows (Event Viewer)".into(),
            description: "Limpia logs de Application, System y Setup en el Visor de Eventos.".into(),
            category: "windows".into(),
            default_enabled: false,
            warning: Some("Requiere Administrador. Borra historial de eventos del sistema.".into()),
            requires_admin: true,
            active_processes: vec![],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::CleanWindowsEventLogs),
    });

    // =========================================================================
    // 2. NAVEGADORES (Chrome, Edge, Firefox, Brave, Opera/GX, Vivaldi)
    // =========================================================================
    let chromium_browsers = [
        ("chrome", "Google Chrome", "%LOCALAPPDATA%\\Google\\Chrome\\User Data", "chrome.exe"),
        ("edge", "Microsoft Edge", "%LOCALAPPDATA%\\Microsoft\\Edge\\User Data", "msedge.exe"),
        ("brave", "Brave Browser", "%LOCALAPPDATA%\\BraveSoftware\\Brave-Browser\\User Data", "brave.exe"),
        ("vivaldi", "Vivaldi", "%LOCALAPPDATA%\\Vivaldi\\User Data", "vivaldi.exe"),
        ("opera", "Opera", "%APPDATA%\\Opera Software\\Opera Stable", "opera.exe"),
        ("operagx", "Opera GX", "%APPDATA%\\Opera Software\\Opera GX Stable", "opera.exe"),
    ];

    for (slug, display, path, proc_name) in chromium_browsers {
        rules.push(CleanerRule {
            meta: CleanerRuleMeta {
                id: format!("browser.{}.cache", slug),
                name: format!("{} - Caché de Internet y GPU", display),
                description: format!("Caché web, Code Cache, GPUCache, Media Cache y ShaderCache de {}.", display),
                category: "browsers".into(),
                default_enabled: true,
                warning: None,
                requires_admin: false,
                active_processes: vec![proc_name.into()],
            },
            file_targets: chromium_cache_targets(path),
            special_action: None,
        });

        rules.push(CleanerRule {
            meta: CleanerRuleMeta {
                id: format!("browser.{}.history", slug),
                name: format!("{} - Historial de Navegación", display),
                description: format!("Historial web, sitios más visitados y enlaces visitados de {}.", display),
                category: "browsers".into(),
                default_enabled: false,
                warning: None,
                requires_admin: false,
                active_processes: vec![proc_name.into()],
            },
            file_targets: chromium_history_targets(path),
            special_action: None,
        });

        rules.push(CleanerRule {
            meta: CleanerRuleMeta {
                id: format!("browser.{}.cookies", slug),
                name: format!("{} - Cookies y Trackers", display),
                description: format!("Borra cookies y bases de tracking de {}. Cerrará sesiones web.", display),
                category: "browsers".into(),
                default_enabled: false,
                warning: Some("Deberás volver a iniciar sesión en tus sitios web.".into()),
                requires_admin: false,
                active_processes: vec![proc_name.into()],
            },
            file_targets: chromium_cookies_targets(path),
            special_action: None,
        });

        rules.push(CleanerRule {
            meta: CleanerRuleMeta {
                id: format!("browser.{}.vacuum", slug),
                name: format!("{} - Compactar Bases SQLite (VACUUM)", display),
                description: format!("Desfragmenta y compacta las bases de datos SQLite de {} sin perder datos.", display),
                category: "browsers".into(),
                default_enabled: true,
                warning: None,
                requires_admin: false,
                active_processes: vec![proc_name.into()],
            },
            file_targets: vec![],
            special_action: Some(SpecialAction::CompactBrowserSqlite(chromium_sqlite_dirs(path))),
        });
    }

    // Firefox
    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "browser.firefox.cache".into(),
            name: "Mozilla Firefox - Caché de Internet".into(),
            description: "Limpia cache2, startupCache, jumpListCache y crash reports de Firefox.".into(),
            category: "browsers".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["firefox.exe".into()],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Mozilla\\Firefox\\Profiles", &["*cache2*", "*.tmp"], true),
            ft("%APPDATA%\\Mozilla\\Firefox\\Crash Reports", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "browser.firefox.vacuum".into(),
            name: "Mozilla Firefox - Compactar Bases SQLite".into(),
            description: "Ejecuta VACUUM en places.sqlite y bases internas de Firefox para acelerar el inicio.".into(),
            category: "browsers".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["firefox.exe".into()],
        },
        file_targets: vec![],
        special_action: Some(SpecialAction::CompactBrowserSqlite(vec![
            "%APPDATA%\\Mozilla\\Firefox\\Profiles".into(),
        ])),
    });

    // =========================================================================
    // 3. APLICACIONES Y GAMING
    // =========================================================================
    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "app.discord".into(),
            name: "Discord - Caché y Code Cache".into(),
            description: "Elimina imágenes, videos y scripts cacheados por Discord sin cerrar tu sesión.".into(),
            category: "apps".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["Discord.exe".into()],
        },
        file_targets: vec![
            ft("%APPDATA%\\discord\\Cache", &["*"], true),
            ft("%APPDATA%\\discord\\Code Cache", &["*"], true),
            ft("%APPDATA%\\discord\\GPUCache", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "app.spotify".into(),
            name: "Spotify - Caché de Streaming".into(),
            description: "Limpia caché temporal de audio e imágenes de Spotify.".into(),
            category: "apps".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["Spotify.exe".into()],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Spotify\\Storage", &["*"], true),
            ft("%LOCALAPPDATA%\\Spotify\\Browser\\Cache", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "app.steam".into(),
            name: "Steam - Caché Web y Logs".into(),
            description: "Limpia htmlcache, appcache/httpcache y dumps de Steam (no toca tus juegos).".into(),
            category: "apps".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Steam\\htmlcache\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Steam\\htmlcache\\Code Cache", &["*"], true),
            ft("%PROGRAMFILES(X86)%\\Steam\\dumps", &["*"], true),
            ft("%PROGRAMFILES(X86)%\\Steam\\logs", &["*.txt", "*.log"], false),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "app.gpu_shaders".into(),
            name: "NVIDIA / AMD - Caché de Shaders GPU".into(),
            description: "Limpia caché de shaders DXCache, GLCache y AMD DxCache para recuperar GBs.".into(),
            category: "apps".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\NVIDIA\\DXCache", &["*"], true),
            ft("%LOCALAPPDATA%\\NVIDIA\\GLCache", &["*"], true),
            ft("%LOCALAPPDATA%\\AMD\\DxCache", &["*"], true),
            ft("%LOCALAPPDATA%\\AMD\\GLCache", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "app.vscode".into(),
            name: "VS Code - Caché y Logs".into(),
            description: "Elimina Cache, CachedData, GPUCache y logs antiguos de Visual Studio Code.".into(),
            category: "apps".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%APPDATA%\\Code\\Cache", &["*"], true),
            ft("%APPDATA%\\Code\\CachedData", &["*"], true),
            ft("%APPDATA%\\Code\\GPUCache", &["*"], true),
            ft("%APPDATA%\\Code\\logs", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "app.epic".into(),
            name: "Epic Games Launcher - WebCache".into(),
            description: "Limpia webcache y logs del launcher de Epic Games.".into(),
            category: "apps".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\EpicGamesLauncher\\Saved\\webcache", &["*"], true),
            ft("%LOCALAPPDATA%\\EpicGamesLauncher\\Saved\\Logs", &["*.log"], false),
        ],
        special_action: None,
    });

    // =========================================================================
    // 4. TRABAJO Y OFICINA (Office, Outlook, Teams, WorkSpaces, WhatsApp, etc.)
    // =========================================================================
    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.office".into(),
            name: "Microsoft Office (Word, Excel, PowerPoint, M365)".into(),
            description: "Limpia caché WebView/Wef, WebServiceCache, logs OTele y temporales de Office Hub (no borra documentos).".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["WINWORD.EXE".into(), "EXCEL.EXE".into(), "POWERPNT.EXE".into()],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Microsoft\\Office\\16.0\\Wef", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Office\\16.0\\WebServiceCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Office\\16.0\\OfficeFileCache", &["*.tmp", "*.fsf"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Office\\OTele", &["*.etl", "*.log", "*.tmp"], true),
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe\\TempState", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe\\AC\\Temp", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.outlook".into(),
            name: "Microsoft Outlook (Clásico y Nuevo)".into(),
            description: "Elimina caché de adjuntos temporales (Content.Outlook), caché WebView2 de New Outlook y logs (preserva .ost/.pst).".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["OUTLOOK.EXE".into(), "olk.exe".into()],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Microsoft\\Windows\\INetCache\\Content.Outlook", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Outlook", &["*.tmp", "*.log", "*.etl", "*.bak"], false),
            ft("%LOCALAPPDATA%\\Microsoft\\Olk\\EBWebView\\Default\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Olk\\EBWebView\\Default\\Code Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Olk\\EBWebView\\Default\\GPUCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Olk\\EBWebView\\Default\\GrShaderCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Olk\\EBWebView\\Default\\GraphiteDawnCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Olk\\EBWebView\\Default\\Service Worker\\CacheStorage", &["*"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\Olk\\logs", &["*.log", "*.txt", "*.etl"], true),
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.OutlookForWindows_8wekyb3d8bbwe\\TempState", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\Microsoft.OutlookForWindows_8wekyb3d8bbwe\\AC\\Temp", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.teams".into(),
            name: "Microsoft Teams (Clásico y Nuevo)".into(),
            description: "Limpia cachés WebView2, GPUCache, Code Cache y logs de Teams sin cerrar tu sesión.".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["ms-teams.exe".into(), "Teams.exe".into()],
        },
        file_targets: vec![
            // New Teams (MSIX)
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\WV2Profile_tfw\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\WV2Profile_tfw\\Code Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\WV2Profile_tfw\\GPUCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\WV2Profile_tfw\\GrShaderCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\WV2Profile_tfw\\GraphiteDawnCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\WV2Profile_tfw\\Service Worker\\CacheStorage", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\Logs", &["*.log", "*.txt"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\TempState", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\AC\\Temp", &["*"], true),
            // Classic Teams
            ft("%APPDATA%\\Microsoft\\Teams\\Cache", &["*"], true),
            ft("%APPDATA%\\Microsoft\\Teams\\Code Cache", &["*"], true),
            ft("%APPDATA%\\Microsoft\\Teams\\GPUCache", &["*"], true),
            ft("%APPDATA%\\Microsoft\\Teams\\blob_storage", &["*"], true),
            ft("%APPDATA%\\Microsoft\\Teams\\Service Worker\\CacheStorage", &["*"], true),
            ft("%APPDATA%\\Microsoft\\Teams", &["*.log", "logs.txt"], false),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.workspaces".into(),
            name: "Amazon WorkSpaces".into(),
            description: "Limpia logs de conexión, caché WebView2 y dumps de Amazon WorkSpaces (preserva perfiles y registro).".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["workspaces.exe".into()],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\logs", &["*.log", "*.txt", "*.zip"], true),
            ft("%LOCALAPPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\CrashDumps", &["*.dmp"], true),
            ft("%LOCALAPPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\WebView2\\EBWebView\\Default\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\WebView2\\EBWebView\\Default\\Code Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\WebView2\\EBWebView\\Default\\GPUCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\WebView2\\EBWebView\\Default\\GrShaderCache", &["*"], true),
            ft("%APPDATA%\\Amazon Web Services\\Amazon WorkSpaces\\logs", &["*.log", "*.txt"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.whatsapp".into(),
            name: "WhatsApp Desktop".into(),
            description: "Limpia caché WebView2, temporales y logs de WhatsApp Desktop sin tocar tus chats ni tu sesión.".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["WhatsApp.exe".into()],
        },
        file_targets: vec![
            // Store / MSIX WhatsApp (WebView2)
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\LocalCache\\EBWebView\\Default\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\LocalCache\\EBWebView\\Default\\Code Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\LocalCache\\EBWebView\\Default\\GPUCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\LocalCache\\EBWebView\\Default\\GrShaderCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\LocalCache\\EBWebView\\Default\\GraphiteDawnCache", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\LocalCache\\EBWebView\\Default\\Service Worker\\CacheStorage", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\TempState", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\AC\\Temp", &["*"], true),
            ft("%LOCALAPPDATA%\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\LocalState\\logs", &["*.log", "*.txt"], true),
            // Legacy Desktop WhatsApp
            ft("%APPDATA%\\WhatsApp\\Cache", &["*"], true),
            ft("%APPDATA%\\WhatsApp\\Code Cache", &["*"], true),
            ft("%APPDATA%\\WhatsApp\\GPUCache", &["*"], true),
            ft("%APPDATA%\\WhatsApp\\logs", &["*.log", "*.txt"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.slack".into(),
            name: "Slack - Caché y Logs".into(),
            description: "Elimina Cache, Code Cache, GPUCache y logs de Slack sin cerrar espacios de trabajo.".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["slack.exe".into()],
        },
        file_targets: vec![
            ft("%APPDATA%\\Slack\\Cache", &["*"], true),
            ft("%APPDATA%\\Slack\\Code Cache", &["*"], true),
            ft("%APPDATA%\\Slack\\GPUCache", &["*"], true),
            ft("%APPDATA%\\Slack\\Service Worker\\CacheStorage", &["*"], true),
            ft("%APPDATA%\\Slack\\logs", &["*.log", "*.txt"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.zoom".into(),
            name: "Zoom - Caché WebView y Logs".into(),
            description: "Limpia logs de reuniones, volcados y WebviewCache de Zoom (mantiene fondos y ajustes).".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["Zoom.exe".into()],
        },
        file_targets: vec![
            ft("%APPDATA%\\Zoom\\logs", &["*.log", "*.txt", "*.dmp"], true),
            ft("%APPDATA%\\Zoom\\data\\WebviewCache", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.onedrive_logs".into(),
            name: "OneDrive - Logs y Diagnósticos".into(),
            description: "Elimina registros de diagnóstico (.odl/.log) de OneDrive sin tocar tus archivos sincronizados.".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Microsoft\\OneDrive\\logs", &["*.log", "*.odl", "*.odlgz", "*.aodl", "*.txt"], true),
            ft("%LOCALAPPDATA%\\Microsoft\\OneDrive\\setup\\logs", &["*.log", "*.txt"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.adobe".into(),
            name: "Adobe Acrobat / Creative Cloud - Caché y Logs".into(),
            description: "Limpia caché de Acrobat DC, Media Cache Files y logs de Creative Cloud/OOBE.".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Adobe\\Acrobat\\DC\\Cache", &["*"], true),
            ft("%APPDATA%\\Adobe\\Common\\Media Cache Files", &["*"], true),
            ft("%LOCALAPPDATA%\\Adobe\\OOBE", &["*.log"], false),
            ft("%LOCALAPPDATA%\\Adobe\\Creative Cloud Libraries\\logs", &["*.log"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "work.collab_extra".into(),
            name: "Notion / Telegram / Webex - Caché".into(),
            description: "Limpia caché de previews y logs de Notion, Telegram Desktop y Cisco Webex sin cerrar sesiones.".into(),
            category: "work".into(),
            default_enabled: true,
            warning: None,
            requires_admin: false,
            active_processes: vec!["Notion.exe".into(), "Telegram.exe".into()],
        },
        file_targets: vec![
            ft("%APPDATA%\\Notion\\Cache", &["*"], true),
            ft("%APPDATA%\\Notion\\Code Cache", &["*"], true),
            ft("%APPDATA%\\Notion\\GPUCache", &["*"], true),
            ft("%APPDATA%\\Notion\\logs", &["*.log"], true),
            ft("%APPDATA%\\Telegram Desktop\\tdata\\user_data\\cache", &["*"], true),
            ft("%APPDATA%\\Telegram Desktop\\tdata\\user_data\\media_cache", &["*"], true),
            ft("%LOCALAPPDATA%\\WebEx\\wbxcache", &["*"], true),
            ft("%LOCALAPPDATA%\\CiscoSpark\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\CiscoSpark\\logs", &["*.log"], true),
        ],
        special_action: None,
    });

    // =========================================================================
    // 5. DESARROLLO Y PAQUETES (Opcional - enorme ahorro de espacio)
    // =========================================================================
    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "dev.npm".into(),
            name: "NPM / Node.js Cache".into(),
            description: "Limpia la caché de paquetes descargados de npm (%LOCALAPPDATA%\\npm-cache).".into(),
            category: "dev".into(),
            default_enabled: false,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\npm-cache", &["*"], true),
            ft("%APPDATA%\\npm-cache", &["*"], true),
        ],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "dev.pip".into(),
            name: "Python pip Cache".into(),
            description: "Elimina ruedas (.whl) y descargas antiguas en %LOCALAPPDATA%\\pip\\cache.".into(),
            category: "dev".into(),
            default_enabled: false,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![ft("%LOCALAPPDATA%\\pip\\cache", &["*"], true)],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "dev.nuget".into(),
            name: "NuGet HTTP Cache (.NET)".into(),
            description: "Limpia caché temporal v3-cache de NuGet.".into(),
            category: "dev".into(),
            default_enabled: false,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![ft("%LOCALAPPDATA%\\NuGet\\v3-cache", &["*"], true)],
        special_action: None,
    });

    rules.push(CleanerRule {
        meta: CleanerRuleMeta {
            id: "dev.yarn_pnpm_uv".into(),
            name: "Yarn / pnpm / uv / Go Build Cache".into(),
            description: "Elimina cachés de compilación y descargas de Yarn, pnpm, uv (Python) y Go.".into(),
            category: "dev".into(),
            default_enabled: false,
            warning: None,
            requires_admin: false,
            active_processes: vec![],
        },
        file_targets: vec![
            ft("%LOCALAPPDATA%\\Yarn\\Cache", &["*"], true),
            ft("%LOCALAPPDATA%\\pnpm-cache", &["*"], true),
            ft("%LOCALAPPDATA%\\uv\\cache", &["*"], true),
            ft("%LOCALAPPDATA%\\go-build", &["*"], true),
        ],
        special_action: None,
    });

    rules
}
