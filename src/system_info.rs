use serde::Serialize;
use sysinfo::{Disks, System};

#[derive(Debug, Serialize)]
pub struct DriveSummary {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub kind: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Serialize)]
pub struct SystemOverview {
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub cpu_usage_percent: f32,
    pub total_memory_bytes: u64,
    pub used_memory_bytes: u64,
    pub memory_usage_percent: f32,
    pub total_swap_bytes: u64,
    pub used_swap_bytes: u64,
    pub uptime_seconds: u64,
    pub process_count: usize,
    pub is_admin: bool,
    pub drives: Vec<DriveSummary>,
}

pub fn collect_overview() -> SystemOverview {
    let mut sys = System::new_all();
    // Brief pause for accurate CPU usage sampling
    std::thread::sleep(std::time::Duration::from_millis(120));
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let cpu_usage = sys.global_cpu_usage();
    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "CPU x86_64".into());
    let cpu_cores = sys.cpus().len();

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let mem_pct = if total_mem > 0 {
        (used_mem as f64 / total_mem as f64 * 100.0) as f32
    } else {
        0.0
    };

    let disks = Disks::new_with_refreshed_list();
    let mut drives = Vec::new();
    for d in disks.list() {
        let total = d.total_space();
        let avail = d.available_space();
        let used = total.saturating_sub(avail);
        let pct = if total > 0 {
            (used as f64 / total as f64 * 100.0) as f32
        } else {
            0.0
        };
        drives.push(DriveSummary {
            name: d.name().to_string_lossy().to_string(),
            mount_point: d.mount_point().to_string_lossy().to_string(),
            file_system: d.file_system().to_string_lossy().to_string(),
            kind: format!("{:?}", d.kind()),
            total_bytes: total,
            available_bytes: avail,
            used_bytes: used,
            usage_percent: pct,
        });
    }

    SystemOverview {
        hostname: System::host_name().unwrap_or_else(|| "Windows PC".into()),
        os_name: System::long_os_version().unwrap_or_else(|| "Windows".into()),
        os_version: System::os_version().unwrap_or_default(),
        cpu_brand,
        cpu_cores,
        cpu_usage_percent: cpu_usage,
        total_memory_bytes: total_mem,
        used_memory_bytes: used_mem,
        memory_usage_percent: mem_pct,
        total_swap_bytes: sys.total_swap(),
        used_swap_bytes: sys.used_swap(),
        uptime_seconds: System::uptime(),
        process_count: sys.processes().len(),
        is_admin: crate::win_util::is_elevated(),
        drives,
    }
}
