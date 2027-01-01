use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", content = "payload")]
pub enum IpcCommand {
    // Dashboard & System Info
    GetSystemOverview,
    RelaunchAsAdmin,
    OpenInExplorer { path: String },
    PickFolder { target: String },
    PickFiles { target: String },

    // Easy Mode (customizable full scan & clean)
    EasyScan {
        options: crate::cleaner::health_check::EasyModeOptions,
    },
    EasyClean {
        options: crate::cleaner::health_check::EasyModeOptions,
        /// Programas que la persona eligió cerrar antes de limpiar.
        #[serde(default)]
        close: Vec<String>,
    },

    // Custom Clean (CCleaner-style rule engine)
    GetCleanerRules,
    CleanerScan { rule_ids: Vec<String> },
    CleanerClean {
        rule_ids: Vec<String>,
        #[serde(default)]
        close: Vec<String>,
        /// Terminar los elegidos que no quieran cerrarse.
        #[serde(default)]
        force: bool,
    },

    // Registry Cleaner
    RegistryScan { categories: Vec<String> },
    RegistryFix { issue_ids: Vec<String> },
    RegistryListBackups,
    RegistryRestoreBackup { path: String },

    // Startup & Services Manager
    StartupList,
    StartupToggle { id: String, enable: bool },
    StartupDelete { id: String },
    ServicesList,
    ServiceControl { name: String, action: String },

    // Performance Optimizer, RAM, Processes, Power Plans, Privacy Tweaks
    OptimizeRam,
    ProcessList,
    ProcessKill { pid: u32 },
    PowerPlansList,
    PowerPlanSet { guid: String },
    PrivacyTweaksGet,
    PrivacyTweakSet { id: String, enable: bool },
    RunSystemUtility { action: String },

    // Paging / Virtual Memory & Hibernation
    PagingGetStatus,
    PagingSetConfig {
        auto_managed: bool,
        drive: String,
        initial_mb: u32,
        max_mb: u32,
    },
    PagingSetClearOnShutdown { enable: bool },
    HibernationSet { enable: bool },
    MemoryCompressionSet { enable: bool },

    // Defragmentation & SSD TRIM
    DefragListDrives,
    DefragRun { drive: String, mode: String },

    // Disk Analyzer & Duplicate Finder
    DiskAnalyze { path: String },
    DuplicateScan { path: String, min_size_kb: u64 },
    DeletePaths { paths: Vec<String>, recycle: bool },

    // Software Uninstaller & AppX Bloatware
    SoftwareList,
    SoftwareUninstall { uninstall_string: String, is_appx: bool, package_name: String },

    // File Shredder & Wipe Free Space
    ShredFiles { paths: Vec<String>, passes: u8 },
    WipeFreeSpace { drive: String, max_mb: u64 },

    // Automatic Updates (GitHub Releases)
    CheckForUpdates,
    InstallUpdate { download_url: String },
}

#[derive(Debug, Serialize)]
pub struct IpcEnvelope {
    pub id: u64,
    pub ok: bool,
    pub data: serde_json::Value,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct IncomingMessage {
    pub id: u64,
    #[serde(flatten)]
    pub command: IpcCommand,
}
