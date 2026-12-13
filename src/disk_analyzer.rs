use crate::win_util::move_to_recycle_bin;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Serialize)]
pub struct CategoryStat {
    pub name: String,
    pub color: String,
    pub files: u64,
    pub bytes: u64,
    pub percent: f32,
}

#[derive(Debug, Serialize)]
pub struct SizedEntry {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub extension: String,
}

#[derive(Debug, Serialize)]
pub struct DiskAnalysisResult {
    pub root_path: String,
    pub total_files: u64,
    pub total_dirs: u64,
    pub total_bytes: u64,
    pub duration_ms: u64,
    pub categories: Vec<CategoryStat>,
    pub top_folders: Vec<SizedEntry>,
    pub top_files: Vec<SizedEntry>,
}

#[derive(Debug, Serialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub file_size: u64,
    pub wasted_bytes: u64,
    pub paths: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct DuplicateScanResult {
    pub root_path: String,
    pub scanned_files: u64,
    pub group_count: usize,
    pub total_wasted_bytes: u64,
    pub duration_ms: u64,
    pub groups: Vec<DuplicateGroup>,
}

fn classify_ext(ext: &str) -> (&'static str, &'static str) {
    match ext {
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" => ("Videos", "#f43f5e"),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "psd" | "heic" | "raw" => {
            ("Imágenes", "#a855f7")
        }
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" => ("Audio", "#00e5ff"),
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv" | "epub" => {
            ("Documentos", "#3b82f6")
        }
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "iso" | "cab" | "bz2" => {
            ("Comprimidos e ISOs", "#f59e0b")
        }
        "exe" | "msi" | "dll" | "sys" | "apk" | "appx" | "msix" => {
            ("Programas e Instaladores", "#10b981")
        }
        "rs" | "js" | "ts" | "py" | "c" | "cpp" | "h" | "java" | "cs" | "go" | "json" | "html"
        | "css" | "rlib" | "pdb" | "obj" | "lib" => ("Código y Desarrollo", "#ec4899"),
        _ => ("Otros Archivos", "#64748b"),
    }
}

pub fn analyze_disk(root_path: &str) -> Result<DiskAnalysisResult, String> {
    let start = std::time::Instant::now();
    let root = Path::new(root_path);
    if !root.exists() {
        return Err(format!("La ruta '{}' no existe.", root_path));
    }

    let mut total_files = 0u64;
    let mut total_dirs = 0u64;
    let mut total_bytes = 0u64;

    let mut cat_map: HashMap<&'static str, (&'static str, u64, u64)> = HashMap::new();
    let mut folder_sizes: HashMap<PathBuf, u64> = HashMap::new();
    let mut largest_files: Vec<SizedEntry> = Vec::new();

    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        let ft = entry.file_type();
        if ft.is_dir() {
            total_dirs += 1;
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let sz = meta.len();
        total_files += 1;
        total_bytes += sz;

        let p = entry.path();
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let (cat_name, color) = classify_ext(&ext);
        let e = cat_map.entry(cat_name).or_insert((color, 0, 0));
        e.1 += 1;
        e.2 += sz;

        // Attribute size to immediate child folder under root
        if let Ok(rel) = p.strip_prefix(root) {
            if let Some(first) = rel.components().next() {
                let top_child = root.join(first.as_os_str());
                if top_child.is_dir() {
                    *folder_sizes.entry(top_child).or_insert(0) += sz;
                }
            }
        }

        // Maintain top 60 largest files efficiently
        if largest_files.len() < 60 || sz > largest_files.last().map(|f| f.bytes).unwrap_or(0) {
            largest_files.push(SizedEntry {
                name: entry.file_name().to_string_lossy().to_string(),
                path: p.to_string_lossy().to_string(),
                bytes: sz,
                extension: ext,
            });
            largest_files.sort_by(|a, b| b.bytes.cmp(&a.bytes));
            largest_files.truncate(50);
        }
    }

    let mut categories: Vec<CategoryStat> = cat_map
        .into_iter()
        .map(|(name, (color, files, bytes))| CategoryStat {
            name: name.into(),
            color: color.into(),
            files,
            bytes,
            percent: if total_bytes > 0 {
                ((bytes as f64 / total_bytes as f64) * 1000.0).round() as f32 / 10.0
            } else {
                0.0
            },
        })
        .collect();
    categories.sort_by(|a, b| b.bytes.cmp(&a.bytes));

    let mut top_folders: Vec<SizedEntry> = folder_sizes
        .into_iter()
        .map(|(p, bytes)| SizedEntry {
            name: p
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| p.to_string_lossy().to_string()),
            path: p.to_string_lossy().to_string(),
            bytes,
            extension: "folder".into(),
        })
        .collect();
    top_folders.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    top_folders.truncate(20);

    Ok(DiskAnalysisResult {
        root_path: root_path.into(),
        total_files,
        total_dirs,
        total_bytes,
        duration_ms: start.elapsed().as_millis() as u64,
        categories,
        top_folders,
        top_files: largest_files,
    })
}

fn partial_hash(path: &Path, size: u64) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 16384];
    let n = f.read(&mut buf).ok()?;
    hasher.update(&buf[..n]);
    if size > 32768 {
        if f.seek(SeekFrom::End(-16384)).is_ok() {
            if let Ok(n2) = f.read(&mut buf) {
                hasher.update(&buf[..n2]);
            }
        }
    }
    Some(hasher.finalize().to_hex().to_string())
}

fn full_hash(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().to_hex().to_string())
}

pub fn find_duplicates(root_path: &str, min_size_kb: u64) -> Result<DuplicateScanResult, String> {
    let start = std::time::Instant::now();
    let root = Path::new(root_path);
    if !root.exists() {
        return Err(format!("La ruta '{}' no existe.", root_path));
    }

    let min_bytes = min_size_kb.max(1) * 1024;
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut scanned_files = 0u64;

    // Stage 1: Group by exact byte size
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let sz = meta.len();
        scanned_files += 1;
        if sz >= min_bytes {
            by_size.entry(sz).or_default().push(entry.into_path());
        }
    }

    let size_candidates: Vec<(u64, Vec<PathBuf>)> = by_size
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .collect();

    // Stage 2 & 3: Partial BLAKE3 -> Full BLAKE3 in parallel
    let groups: Vec<DuplicateGroup> = size_candidates
        .par_iter()
        .flat_map(|(size, paths)| {
            let mut partial_map: HashMap<String, Vec<&PathBuf>> = HashMap::new();
            for p in paths {
                if let Some(ph) = partial_hash(p, *size) {
                    partial_map.entry(ph).or_default().push(p);
                }
            }
            let mut full_map: HashMap<String, Vec<String>> = HashMap::new();
            for (_, p_group) in partial_map {
                if p_group.len() < 2 {
                    continue;
                }
                for p in p_group {
                    if let Some(fh) = full_hash(p) {
                        full_map
                            .entry(fh)
                            .or_default()
                            .push(p.to_string_lossy().to_string());
                    }
                }
            }
            full_map
                .into_iter()
                .filter(|(_, ps)| ps.len() >= 2)
                .map(|(hash, ps)| {
                    let wasted = *size * (ps.len() as u64 - 1);
                    DuplicateGroup {
                        hash: hash[..16].to_string(),
                        file_size: *size,
                        wasted_bytes: wasted,
                        paths: ps,
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect();

    let mut sorted = groups;
    sorted.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));
    let total_wasted_bytes: u64 = sorted.iter().map(|g| g.wasted_bytes).sum();
    let group_count = sorted.len();
    sorted.truncate(150);

    Ok(DuplicateScanResult {
        root_path: root_path.into(),
        scanned_files,
        group_count,
        total_wasted_bytes,
        duration_ms: start.elapsed().as_millis() as u64,
        groups: sorted,
    })
}

pub fn delete_paths(paths: &[String], recycle: bool) -> (usize, usize, Vec<String>) {
    let mut deleted = 0usize;
    let mut failed = 0usize;
    let mut errors = Vec::new();

    for p in paths {
        let res = if recycle {
            move_to_recycle_bin(p)
        } else {
            let path = Path::new(p);
            if path.is_dir() {
                std::fs::remove_dir_all(path).map_err(|e| e.to_string())
            } else {
                std::fs::remove_file(path).map_err(|e| e.to_string())
            }
        };
        match res {
            Ok(()) => deleted += 1,
            Err(e) => {
                failed += 1;
                if errors.len() < 10 {
                    errors.push(format!("{}: {}", p, e));
                }
            }
        }
    }
    (deleted, failed, errors)
}
