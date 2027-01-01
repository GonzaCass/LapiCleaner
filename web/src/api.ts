export type Drive = { mount_point: string; name: string; file_system: string; available_bytes: number; total_bytes: number; usage_percent: number };
export type Overview = {
  hostname: string; os_name: string; cpu_brand: string; cpu_cores: number; cpu_usage_percent: number; memory_usage_percent: number;
  used_memory_bytes: number; total_memory_bytes: number; uptime_seconds: number; is_admin: boolean; drives: Drive[];
};
export type Sample = { path: string; bytes: number };
/** Un programa que tiene abiertos archivos de la limpieza. */
export type ProgramUse = { id: string; name: string; exe: string; files: number; bytes: number; closable: boolean; why: "system" | "service" | "self" | "background" | "unknown" | null };
export type CloseResult = { id: string; name: string; closed: boolean; reason: "waiting" | "elevated" | "refused" | null };
/** Lo que quedó sin borrar después de limpiar. */
export type CleanLeft = { skipped_locked: number; skipped_denied: number; programs: ProgramUse[]; pending_rules: string[]; closed: CloseResult[] };
export type CleanResult = CleanLeft & { total_deleted_files: number; total_freed_bytes: number; duration_ms: number };
export type EasyGroup = { key: string; label: string; files: number; bytes: number; samples: Sample[]; running_warnings: string[]; admin_limited_items: string[] };
export type EasyScanResult = { total_bytes: number; total_files: number; registry_issues: number; score: number; groups: EasyGroup[]; programs: ProgramUse[] };
export type EasyCleanResult = CleanLeft & { freed_bytes: number; deleted_files: number; ram_freed_mb: number; new_score: number; summary_lines: string[]; is_admin: boolean; registry_failed: number };
export type Rule = { id: string; name: string; description: string; category: string; default_enabled: boolean; requires_admin: boolean; warning: string | null };
export type RuleStat = { id: string; name: string; files_found: number; bytes_found: number; target_locations: string[]; sample_items: Sample[]; running_processes: string[] };
export type RegIssue = { id: string; category: string; hive: string; key_path: string; value_name: string | null; data_preview: string; reason: string };
export type RegBackup = { filename: string; path: string; modified: string; size_bytes: number };
export type Process = { name: string; pid: number; memory_mb: number; cpu_percent: number; is_protected: boolean };
export type PowerPlan = { guid: string; name: string; active: boolean };
export type Paging = {
  physical_ram_mb: number; recommended_min_mb: number; recommended_max_mb: number; auto_managed: boolean;
  active_pagefiles: { allocated_mb: number; current_usage_mb: number; peak_usage_mb: number }[];
  hibernation_enabled: boolean; hiberfil_size_mb: number; swapfile_size_mb: number; clear_pagefile_at_shutdown: boolean; memory_compression_enabled: boolean | null;
};
export type DefragDrive = { letter: string; label: string; media_type: string; file_system: string; free_gb: number; total_gb: number };
export type StartupItem = { id: string; name: string; command: string; source: string; impact: string; enabled: boolean };
export type Service = { name: string; display_name: string; status: string; start_type: string; is_protected: boolean };
export type DiskReport = {
  total_bytes: number; total_files: number; categories: { name: string; bytes: number; percent: number; color: string }[];
  top_folders: { name: string; path: string; bytes: number }[]; top_files: { name: string; path: string; bytes: number }[];
};
export type DupReport = { group_count: number; total_wasted_bytes: number; groups: { hash: string; file_size: number; wasted_bytes: number; paths: string[] }[] };
export type Software = { name: string; publisher: string; version: string; size_mb: number; is_appx: boolean; uninstall_string: string; package_name: string };
export type Tweak = { id: string; name: string; description: string; enabled: boolean; requires_admin: boolean };
export type UpdateInfo = { current_version: string; latest_version: string; update_available: boolean; notes: string | null; asset_size: number; download_url: string | null; release_url: string | null };
export type Message = { message: string };
