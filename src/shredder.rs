use rand::RngCore;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use sysinfo::Disks;

#[derive(Debug, Serialize)]
pub struct ShredResult {
    pub shredded_files: usize,
    pub total_bytes_overwritten: u64,
    pub passes: u8,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct WipeFreeSpaceResult {
    pub drive: String,
    pub wiped_mb: u64,
    pub duration_ms: u64,
    pub message: String,
}

fn overwrite_pass(file: &mut fs::File, len: u64, mode: u8) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    let mut buf = vec![0u8; 65536];
    let mut rng = rand::thread_rng();
    let mut remaining = len;

    while remaining > 0 {
        let chunk = (remaining as usize).min(buf.len());
        match mode {
            0 => buf[..chunk].fill(0x00),
            1 => buf[..chunk].fill(0xFF),
            _ => rng.fill_bytes(&mut buf[..chunk]),
        }
        file.write_all(&buf[..chunk])?;
        remaining -= chunk as u64;
    }
    file.sync_all()?;
    Ok(())
}

pub fn shred_files(paths: &[String], passes: u8) -> ShredResult {
    let passes = match passes {
        1 => 1,
        7 => 7,
        _ => 3, // DoD 5220.22-M (0x00, 0xFF, Random)
    };
    let mut shredded_files = 0usize;
    let mut total_bytes_overwritten = 0u64;
    let mut errors = Vec::new();

    for raw in paths {
        let p = Path::new(raw);
        if !p.exists() || !p.is_file() {
            errors.push(format!("No es un archivo válido: {}", raw));
            continue;
        }
        let len = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        match OpenOptions::new().write(true).open(p) {
            Ok(mut f) => {
                let mut ok = true;
                for pass_idx in 0..passes {
                    let mode = match pass_idx % 3 {
                        0 => 0,
                        1 => 1,
                        _ => 2,
                    };
                    if let Err(e) = overwrite_pass(&mut f, len, mode) {
                        errors.push(format!("{}: {}", raw, e));
                        ok = false;
                        break;
                    }
                    total_bytes_overwritten += len;
                }
                drop(f);
                if ok {
                    // Rename to random name to scrub MFT filename before unlink
                    let mut final_path = p.to_path_buf();
                    if let Some(parent) = p.parent() {
                        let rand_name = format!("~shred_{:016x}.tmp", rand::random::<u64>());
                        let candidate = parent.join(rand_name);
                        if fs::rename(p, &candidate).is_ok() {
                            final_path = candidate;
                        }
                    }
                    match fs::remove_file(&final_path) {
                        Ok(()) => shredded_files += 1,
                        Err(e) => errors.push(format!("{}: {}", raw, e)),
                    }
                }
            }
            Err(e) => errors.push(format!("{}: {}", raw, e)),
        }
    }

    ShredResult {
        shredded_files,
        total_bytes_overwritten,
        passes,
        errors,
    }
}

pub fn wipe_free_space(drive: &str, max_mb: u64) -> Result<WipeFreeSpaceResult, String> {
    let start = std::time::Instant::now();
    let drv_char = drive
        .chars()
        .next()
        .unwrap_or('C')
        .to_ascii_uppercase();
    let mount_prefix = format!("{}:\\", drv_char);

    let disks = Disks::new_with_refreshed_list();
    let avail_bytes = disks
        .list()
        .iter()
        .find(|d| d.mount_point().to_string_lossy().to_uppercase().starts_with(&mount_prefix))
        .map(|d| d.available_space())
        .ok_or_else(|| format!("Unidad {} no encontrada.", mount_prefix))?;

    // Always keep at least 512 MB free so Windows never stalls
    let reserve = 512u64 * 1024 * 1024;
    if avail_bytes <= reserve {
        return Err("Espacio libre insuficiente (se reservan al menos 512 MB por seguridad).".into());
    }

    let safe_max_mb = (avail_bytes - reserve) / (1024 * 1024);
    let target_mb = max_mb.clamp(64, safe_max_mb.min(16384));

    let temp_dir = format!("{}LapiCleaner_WipeTmp", mount_prefix);
    let _ = fs::create_dir_all(&temp_dir);
    let wipe_file = Path::new(&temp_dir).join(format!("wipe_{:08x}.dat", rand::random::<u32>()));

    let mut f = fs::File::create(&wipe_file)
        .map_err(|e| format!("No se pudo crear archivo en {} (¿requiere Admin en raíz?): {}", mount_prefix, e))?;

    let chunk = vec![0u8; 4 * 1024 * 1024]; // 4 MB zero buffer
    let mut written_mb = 0u64;
    while written_mb < target_mb {
        if f.write_all(&chunk).is_err() {
            break;
        }
        written_mb += 4;
    }
    let _ = f.sync_all();
    drop(f);
    let _ = fs::remove_file(&wipe_file);
    let _ = fs::remove_dir(&temp_dir);

    Ok(WipeFreeSpaceResult {
        drive: mount_prefix,
        wiped_mb: written_mb,
        duration_ms: start.elapsed().as_millis() as u64,
        message: format!(
            "{} MB de espacio libre sobrescritos con ceros y liberados de forma segura.",
            written_mb
        ),
    })
}
