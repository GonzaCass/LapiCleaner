use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn run_hidden(program: &str, args: &[&str]) -> Result<(i32, String, String), String> {
    let output = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo ejecutar {}: {}", program, e))?;

    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Ok((code, stdout, stderr))
}

pub fn run_powershell(script: &str) -> Result<(i32, String, String), String> {
    run_hidden(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    )
}

pub fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

pub fn relaunch_as_admin(parent_hwnd: isize) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_CANCELLED, HWND, S_FALSE, S_OK};
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let raw_str = exe.to_string_lossy().to_string();
    let exe_str = raw_str.strip_prefix(r"\\?\").unwrap_or(&raw_str).to_string();
    let dir_str = Path::new(&exe_str)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let verb = to_wide_null("runas");
    let file = to_wide_null(&exe_str);
    let dir = to_wide_null(&dir_str);

    let (ok, last_err) = unsafe {
        // ShellExecuteExW requires COM STA initialized on the calling thread
        let hr = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let com_inited = hr == S_OK || hr == S_FALSE;

        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.hwnd = parent_hwnd as HWND;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpDirectory = if dir_str.is_empty() {
            std::ptr::null()
        } else {
            dir.as_ptr()
        };
        sei.nShow = SW_SHOWNORMAL;

        let executed = ShellExecuteExW(&mut sei) != 0;
        let err = if executed { 0 } else { GetLastError() };

        if com_inited {
            CoUninitialize();
        }
        (executed, err)
    };

    if ok {
        return Ok(());
    }

    if last_err == ERROR_CANCELLED {
        return Err("Elevación cancelada en el aviso de UAC.".to_string());
    }

    // Fallback via PowerShell Start-Process -Verb RunAs (handles environments where ShellExecuteExW returns non-cancel errors)
    let ps_file = exe_str.replace('\'', "''");
    let ps_dir = dir_str.replace('\'', "''");
    let ps_cmd = if ps_dir.is_empty() {
        format!("Start-Process -FilePath '{}' -Verb RunAs", ps_file)
    } else {
        format!(
            "Start-Process -FilePath '{}' -WorkingDirectory '{}' -Verb RunAs",
            ps_file, ps_dir
        )
    };

    match run_powershell(&ps_cmd) {
        Ok((0, _, _)) => Ok(()),
        Ok((_, _, stderr)) => {
            if stderr.to_lowercase().contains("cancel") {
                Err("Elevación cancelada en el aviso de UAC.".to_string())
            } else {
                Err(format!(
                    "No se pudo elevar automáticamente (Win32 {}). Hacé clic derecho en el ejecutable → 'Ejecutar como administrador'.",
                    last_err
                ))
            }
        }
        Err(_) => Err(format!(
            "No se pudo elevar automáticamente (Win32 {}). Hacé clic derecho en el ejecutable → 'Ejecutar como administrador'.",
            last_err
        )),
    }
}

pub fn open_in_explorer(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if p.is_file() {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", path))
            .spawn()
            .map_err(|e| e.to_string())?;
    } else if p.exists() {
        Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    } else {
        return Err(format!("Ruta no encontrada: {}", path));
    }
    Ok(())
}

pub fn move_to_recycle_bin(path: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FO_DELETE, SHFILEOPSTRUCTW,
    };

    let mut wide: Vec<u16> = OsStr::new(path).encode_wide().collect();
    wide.push(0);
    wide.push(0); // double null-terminated

    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: wide.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    let res = unsafe { SHFileOperationW(&mut op) };
    if res == 0 && op.fAnyOperationsAborted == 0 {
        Ok(())
    } else {
        Err(format!("Error al enviar a papelera (código {})", res))
    }
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let dir = base.join("LapiCleaner");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn expand_env_vars(input: &str) -> String {
    let mut out = input.to_string();
    let vars = [
        ("LOCALAPPDATA", std::env::var("LOCALAPPDATA").unwrap_or_default()),
        ("APPDATA", std::env::var("APPDATA").unwrap_or_default()),
        ("USERPROFILE", std::env::var("USERPROFILE").unwrap_or_default()),
        ("TEMP", std::env::var("TEMP").unwrap_or_default()),
        ("TMP", std::env::var("TMP").unwrap_or_default()),
        ("WINDIR", std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())),
        ("SYSTEMROOT", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())),
        ("PROGRAMDATA", std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into())),
        ("ALLUSERSPROFILE", std::env::var("ALLUSERSPROFILE").unwrap_or_else(|_| "C:\\ProgramData".into())),
        ("PROGRAMFILES", std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into())),
        ("PROGRAMFILES(X86)", std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:\\Program Files (x86)".into())),
        ("PUBLIC", std::env::var("PUBLIC").unwrap_or_else(|_| "C:\\Users\\Public".into())),
    ];

    for (name, val) in vars {
        if val.is_empty() {
            continue;
        }
        let pattern_upper = format!("%{}%", name);
        // Case-insensitive replacement
        let lower_out = out.to_lowercase();
        let lower_pat = pattern_upper.to_lowercase();
        if let Some(pos) = lower_out.find(&lower_pat) {
            out.replace_range(pos..pos + lower_pat.len(), &val);
        }
    }
    out
}

/// Checks if a wildcard pattern (e.g. `*.tmp`, `thumbcache_*.db`, `*.*`, `*`) matches a filename (case-insensitive)
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    if pattern == "*" || pattern == "*.*" {
        return true;
    }
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_idx, mut match_idx) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wildcard_match() {
        assert!(wildcard_match("*.tmp", "cache_123.TMP"));
        assert!(wildcard_match("thumbcache_*.db", "thumbcache_256.db"));
        assert!(!wildcard_match("*.dmp", "memory.log"));
        assert!(wildcard_match("*", "anything.bin"));
    }

    #[test]
    fn test_expand_env_vars() {
        let expanded = expand_env_vars("%WINDIR%\\Temp");
        assert!(!expanded.contains("%WINDIR%"));
        assert!(expanded.to_lowercase().ends_with("\\temp"));
    }
}
