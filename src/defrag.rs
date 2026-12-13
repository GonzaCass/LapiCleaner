use crate::win_util::{run_hidden, run_powershell};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct DefragDriveInfo {
    pub letter: String,
    pub label: String,
    pub file_system: String,
    pub media_type: String, // "SSD", "HDD", "NVMe", "Unknown"
    pub health_status: String,
    pub total_gb: f64,
    pub free_gb: f64,
    pub recommended_action: String,
}

#[derive(Debug, Serialize)]
pub struct DefragRunResult {
    pub drive: String,
    pub mode: String,
    pub success: bool,
    pub output: String,
}

pub fn list_defrag_drives() -> Vec<DefragDriveInfo> {
    let ps = r#"
$vols = Get-Volume | Where-Object { $_.DriveLetter -and $_.DriveType -eq 'Fixed' }
$res = @()
foreach ($v in $vols) {
    $media = 'Unknown'
    $health = $v.HealthStatus.ToString()
    try {
        $part = Get-Partition -DriveLetter $v.DriveLetter -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($part) {
            $disk = Get-PhysicalDisk -ErrorAction SilentlyContinue | Where-Object { $_.DeviceId -eq $part.DiskNumber } | Select-Object -First 1
            if ($disk) {
                if ($disk.BusType -eq 'NVMe') { $media = 'NVMe SSD' }
                elseif ($disk.MediaType -eq 'SSD') { $media = 'SSD' }
                elseif ($disk.MediaType -eq 'HDD') { $media = 'HDD' }
                else { $media = $disk.MediaType.ToString() }
                $health = $disk.HealthStatus.ToString()
            }
        }
    } catch {}
    $res += [PSCustomObject]@{
        Letter = $v.DriveLetter.ToString()
        Label = if ($v.FileSystemLabel) { $v.FileSystemLabel } else { 'Disco Local' }
        FileSystem = if ($v.FileSystem) { $v.FileSystem } else { 'NTFS' }
        MediaType = $media
        HealthStatus = $health
        TotalGB = [math]::Round($v.Size / 1GB, 1)
        FreeGB = [math]::Round($v.SizeRemaining / 1GB, 1)
    }
}
$res | ConvertTo-Json -Compress
"#;

    let Ok((0, out, _)) = run_powershell(ps) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&out) else {
        return Vec::new();
    };
    let arr = match val {
        serde_json::Value::Array(a) => a,
        other if other.is_object() => vec![other],
        _ => vec![],
    };

    arr.into_iter()
        .filter_map(|v| {
            let letter = v.get("Letter")?.as_str()?.to_string();
            let media_type = v
                .get("MediaType")
                .and_then(|s| s.as_str())
                .unwrap_or("Unknown")
                .to_string();
            let recommended_action = if media_type.contains("SSD") {
                "Re-TRIM (Optimizar SSD)".into()
            } else if media_type == "HDD" {
                "Analizar y Desfragmentar HDD".into()
            } else {
                "Optimización Inteligente (/O)".into()
            };
            Some(DefragDriveInfo {
                letter,
                label: v.get("Label").and_then(|s| s.as_str()).unwrap_or("Disco").into(),
                file_system: v.get("FileSystem").and_then(|s| s.as_str()).unwrap_or("NTFS").into(),
                media_type,
                health_status: v.get("HealthStatus").and_then(|s| s.as_str()).unwrap_or("Healthy").into(),
                total_gb: v.get("TotalGB").and_then(|n| n.as_f64()).unwrap_or(0.0),
                free_gb: v.get("FreeGB").and_then(|n| n.as_f64()).unwrap_or(0.0),
                recommended_action,
            })
        })
        .collect()
}

pub fn run_defrag(drive: &str, mode: &str) -> DefragRunResult {
    let drv_char = drive
        .chars()
        .next()
        .unwrap_or('C')
        .to_ascii_uppercase();
    let target = format!("{}:", drv_char);

    let flag = match mode {
        "analyze" => "/A",
        "trim" => "/L",
        "defrag" => "/D",
        "consolidate" => "/X",
        _ => "/O", // Auto optimal per media type (TRIM on SSD, Defrag on HDD)
    };

    match run_hidden("defrag.exe", &[&target, flag, "/V"]) {
        Ok((code, stdout, stderr)) => {
            let combined = if stderr.is_empty() {
                stdout
            } else if stdout.is_empty() {
                stderr
            } else {
                format!("{}\n{}", stdout, stderr)
            };
            DefragRunResult {
                drive: target,
                mode: mode.to_string(),
                success: code == 0,
                output: if combined.is_empty() {
                    if code == 0 {
                        "Optimización completada correctamente.".into()
                    } else {
                        "Requiere ejecutar LapiCleaner como Administrador.".into()
                    }
                } else {
                    combined
                },
            }
        }
        Err(e) => DefragRunResult {
            drive: target,
            mode: mode.to_string(),
            success: false,
            output: e,
        },
    }
}
