//! Qué programas tienen abiertos los archivos a borrar, y cómo cerrarlos sin perder trabajo.

use crate::optimizer::PROTECTED_PROCS;
use crate::win_util::to_wide_null;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessesToUpdate, System};
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// Otro programa lo tiene abierto.
    InUse,
    /// Falta permiso para borrarlo.
    Denied,
    /// Ya no está: no hay nada que informar.
    Gone,
}

pub fn classify(path: &Path, err: &std::io::Error) -> Blocked {
    match err.raw_os_error() {
        Some(32 | 33 | 1224) => Blocked::InUse,
        Some(2 | 3) => Blocked::Gone,
        // Un programa en ejecución también contesta «acceso denegado».
        _ if !users_of(path).is_empty() => Blocked::InUse,
        _ => Blocked::Denied,
    }
}

/// Dice si otro programa impediría borrar el archivo, sin tocarlo.
pub fn is_in_use(path: &Path) -> bool {
    const DELETE: u32 = 0x0001_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    std::fs::OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(7)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(path)
        .is_err_and(|e| matches!(e.raw_os_error(), Some(32 | 33)))
}

#[repr(C)]
struct IoStatus {
    status: isize,
    info: usize,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationFile(file: *mut core::ffi::c_void, io: *mut IoStatus, out: *mut core::ffi::c_void, len: u32, class: i32) -> i32;
}

/// Procesos que tienen abierto un archivo.
pub fn users_of(path: &Path) -> Vec<u32> {
    const READ_ATTRIBUTES: u32 = 0x80;
    const PROCESS_IDS_USING_FILE: i32 = 47;
    let Ok(file) = std::fs::OpenOptions::new().access_mode(READ_ATTRIBUTES).share_mode(7).open(path) else {
        return Vec::new();
    };
    // Cantidad de procesos y después sus identificadores, todo en palabras de la máquina.
    let mut buf = vec![0usize; 512];
    let mut io = IoStatus { status: 0, info: 0 };
    let status = unsafe {
        NtQueryInformationFile(file.as_raw_handle() as _, &mut io, buf.as_mut_ptr() as _, std::mem::size_of_val(&buf[..]) as u32, PROCESS_IDS_USING_FILE)
    };
    if status < 0 {
        return Vec::new();
    }
    let count = (buf[0] as u32 as usize).min(buf.len() - 1);
    let me = std::process::id();
    let mut pids: Vec<u32> = buf[1..=count].iter().map(|p| *p as u32).collect();
    // Este mismo proceso aparece por el archivo que se acaba de abrir para preguntar.
    pids.retain(|p| *p != me);
    pids.sort_unstable();
    pids.dedup();
    pids
}

#[derive(Debug, Clone)]
struct Proc {
    parent: Option<u32>,
    name: String,
    exe: String,
    start: u64,
}

/// Un programa que tiene abiertos archivos de la limpieza.
#[derive(Debug, Clone, Serialize)]
pub struct ProgramUse {
    /// Procesos principales, como `pid:inicio`. Así nunca se cierra uno distinto del que se mostró.
    pub id: String,
    pub name: String,
    pub exe: String,
    pub files: u64,
    pub bytes: u64,
    pub closable: bool,
    /// Por qué no se puede cerrar: `system`, `service`, `self`, `background` o `unknown`.
    pub why: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloseResult {
    pub id: String,
    pub name: String,
    pub closed: bool,
    /// `waiting` (muestra un aviso), `elevated` o `refused`.
    pub reason: Option<&'static str>,
}

pub struct Snapshot {
    procs: HashMap<u32, Proc>,
    windowed: HashSet<u32>,
    me: u32,
    session: u32,
}

fn session_of(pid: u32) -> Option<u32> {
    let mut id = 0u32;
    (unsafe { windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId(pid, &mut id) } != 0).then_some(id)
}

fn read_processes() -> HashMap<u32, Proc> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .iter()
        .map(|(pid, p)| {
            let proc = Proc {
                parent: p.parent().map(Pid::as_u32),
                name: p.name().to_string_lossy().to_string(),
                exe: p.exe().map(|e| e.to_string_lossy().to_string()).unwrap_or_default(),
                start: p.start_time(),
            };
            (pid.as_u32(), proc)
        })
        .collect()
}

/// Archivo en uso del que no se pudo saber el programa.
const UNKNOWN: u32 = u32::MAX;

/// Piezas de Windows y de los controladores de video que viven fuera de la carpeta de Windows.
const COMPONENTS: &[&str] = &[
    "openconsole.exe", "tabtip.exe", "msedgewebview2.exe", "securityhealthsystray.exe", "amdrsserv.exe", "amdrssrcext.exe",
    "radeonsoftware.exe", "cncmd.exe", "atieclxx.exe", "nvcontainer.exe", "nvidia overlay.exe", "nvdisplay.container.exe", "igfxem.exe",
];

/// Nombres de ayudantes que pertenecen al programa que los abrió.
fn is_helper(name: &str) -> bool {
    let n = name.to_lowercase();
    ["webview2", "webhelper", "crashpad", "cefsharp", "qtwebengine"].iter().any(|h| n.contains(h))
}

fn same_app(child: &Proc, parent: &Proc) -> bool {
    if parent.start > child.start || parent.exe.is_empty() {
        return false;
    }
    let (c, p) = (child.exe.to_lowercase(), parent.exe.to_lowercase());
    if c == p {
        return true;
    }
    if in_windows(&parent.exe) {
        return false;
    }
    if is_helper(&child.name) {
        return true;
    }
    // Ayudantes guardados dentro de la carpeta del programa, como los de Steam.
    match Path::new(&p).parent() {
        Some(dir) => dir.components().count() >= 4 && Path::new(&c).starts_with(dir),
        None => false,
    }
}

fn in_windows(exe: &str) -> bool {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    Path::new(&exe.to_lowercase()).starts_with(root.to_lowercase())
}

impl Snapshot {
    pub fn take() -> Self {
        let me = std::process::id();
        Snapshot {
            procs: read_processes(),
            windowed: windows().into_iter().filter(|w| !w.console).map(|w| w.pid).collect(),
            me,
            session: session_of(me).unwrap_or(1),
        }
    }

    /// Sube desde un proceso ayudante hasta el principal del mismo programa.
    fn root(&self, pid: u32) -> u32 {
        let mut cur = pid;
        for _ in 0..12 {
            let Some(child) = self.procs.get(&cur) else { break };
            let Some(up) = child.parent else { break };
            match self.procs.get(&up) {
                Some(parent) if same_app(child, parent) => cur = up,
                _ => break,
            }
        }
        cur
    }

    fn family(&self, root: u32) -> HashSet<u32> {
        self.procs.keys().copied().filter(|p| self.root(*p) == root).collect()
    }

    /// LapiCleaner o el programa desde el que se lo abrió.
    fn is_self(&self, root: u32) -> bool {
        let mut cur = Some(self.me);
        for _ in 0..12 {
            match cur {
                Some(p) if p == root => return true,
                Some(p) => cur = self.procs.get(&p).and_then(|x| x.parent),
                None => break,
            }
        }
        false
    }

    fn why_not(&self, root: u32) -> Option<&'static str> {
        let p = match self.procs.get(&root) {
            Some(p) => p,
            None => return Some("unknown"),
        };
        if self.is_self(root) {
            Some("self")
        } else if PROTECTED_PROCS.contains(&p.name.to_lowercase().as_str()) || COMPONENTS.contains(&p.name.to_lowercase().as_str()) || p.exe.is_empty() || in_windows(&p.exe) {
            Some("system")
        } else if session_of(root) != Some(self.session) {
            Some("service")
        } else if self.family(root).is_disjoint(&self.windowed) {
            Some("background")
        } else {
            None
        }
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.procs.values().any(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// Junta los archivos en uso por programa. `also` son programas que conviene cerrar aunque no traben archivos.
    pub fn programs(&self, locked: &[(std::path::PathBuf, u64)], also: &[String]) -> Vec<ProgramUse> {
        let mut by_root: HashMap<u32, (u64, u64)> = HashMap::new();
        // Windows tarda en contestar quién usa cada archivo: se le pregunta por varios a la vez.
        let users: Vec<Vec<u32>> = locked.par_iter().map(|(path, _)| users_of(path)).collect();
        for ((_, size), pids) in locked.iter().zip(users) {
            let roots: HashSet<u32> = pids.into_iter().map(|p| self.root(p)).collect();
            for r in if roots.is_empty() { HashSet::from([UNKNOWN]) } else { roots } {
                let e = by_root.entry(r).or_default();
                e.0 += 1;
                e.1 += size;
            }
        }
        for (pid, p) in &self.procs {
            if also.iter().any(|a| a.eq_ignore_ascii_case(&p.name)) {
                by_root.entry(self.root(*pid)).or_default();
            }
        }

        // Varias ventanas independientes del mismo programa van en una sola línea.
        let mut out: Vec<ProgramUse> = Vec::new();
        for (root, (files, bytes)) in by_root {
            let why = self.why_not(root);
            let (exe, fallback, start) = match self.procs.get(&root) {
                Some(p) => (p.exe.clone(), p.name.clone(), p.start),
                None => (String::new(), "Programa sin identificar".to_string(), 0),
            };
            let id = if why.is_none() { format!("{root}:{start}") } else { String::new() };
            let name = description(&exe).unwrap_or(fallback);
            if let Some(same) = out.iter_mut().find(|o| o.why == why && o.exe == exe && o.name == name) {
                same.files += files;
                same.bytes += bytes;
                if !id.is_empty() {
                    same.id = format!("{},{id}", same.id);
                }
                continue;
            }
            out.push(ProgramUse { id, name, exe, files, bytes, closable: why.is_none(), why });
        }
        out.sort_by(|a, b| b.closable.cmp(&a.closable).then(b.files.cmp(&a.files)).then(a.name.cmp(&b.name)));
        out
    }
}

/// Nombre que el programa muestra en Windows, como «Google Chrome».
fn description(exe: &str) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    if exe.is_empty() {
        return None;
    }
    let path = to_wide_null(exe);
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr() as _) == 0 {
            return None;
        }
        let query = |key: &str| -> Option<(*const u16, usize)> {
            let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
            let ok = VerQueryValueW(data.as_ptr() as _, to_wide_null(key).as_ptr(), &mut ptr, &mut len) != 0;
            (ok && !ptr.is_null() && len > 0).then_some((ptr as *const u16, len as usize))
        };
        let (lang, bytes) = query("\\VarFileInfo\\Translation")?;
        if bytes < 4 {
            return None;
        }
        let key = format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", *lang, *lang.add(1));
        let (text, len) = query(&key)?;
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        let text = text.trim_matches(['\0', ' ']).to_string();
        (!text.is_empty()).then_some(text)
    }
}

struct Window {
    hwnd: isize,
    pid: u32,
    visible: bool,
    owned: bool,
    console: bool,
}

fn windows() -> Vec<Window> {
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> i32 {
        let out = &mut *(out as *mut Vec<Window>);
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        // Ventanas internas que Windows le crea a cualquier programa.
        if class == "IME" || class == "MSCTFIME UI" {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let mut r = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let mut cloaked = 0u32;
        windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(hwnd, 14, &mut cloaked as *mut u32 as _, 4);
        out.push(Window {
            hwnd: hwnd as isize,
            pid,
            visible: IsWindowVisible(hwnd) != 0 && r.right > r.left && r.bottom > r.top && cloaked == 0,
            // Un cuadro que cuelga de otra ventana a la vista. Muchas principales cuelgan de una invisible.
            owned: IsWindowVisible(GetWindow(hwnd, GW_OWNER)) != 0,
            // Cerrar una consola corta lo que esté corriendo sin preguntar.
            console: class == "ConsoleWindowClass" || class == "PseudoConsoleWindow",
        });
        1
    }
    let mut out: Vec<Window> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut out as *mut _ as LPARAM) };
    out
}

/// Le avisa a la ventana que la sesión termina: es lo que entienden los programas que se esconden al lado del reloj.
fn end_session(hwnd: isize) -> bool {
    const CLOSE_APP: LPARAM = 1;
    unsafe {
        let mut answer = 0usize;
        let sent = SendMessageTimeoutW(hwnd as HWND, WM_QUERYENDSESSION, 0, CLOSE_APP, SMTO_ABORTIFHUNG, 3000, &mut answer);
        let agrees = sent != 0 && answer != 0;
        SendMessageTimeoutW(hwnd as HWND, WM_ENDSESSION, agrees as usize, CLOSE_APP, SMTO_ABORTIFHUNG, 3000, &mut answer);
        agrees
    }
}

struct Target {
    id: String,
    name: String,
    root: u32,
    start: u64,
    family: HashSet<u32>,
    asked: bool,
    reason: Option<&'static str>,
}

fn alive(procs: &HashMap<u32, Proc>, t: &Target) -> bool {
    procs.get(&t.root).is_some_and(|p| p.start == t.start)
}

/// Pide que se cierren los programas elegidos. Con `force` termina los que no quisieron cerrarse.
pub fn close_programs<F: FnMut(&str)>(ids: &[String], force: bool, mut on_progress: F) -> Vec<CloseResult> {
    let snap = Snapshot::take();
    let mut targets: Vec<Target> = Vec::new();
    for id in ids.iter().flat_map(|i| i.split(',')) {
        let Some((pid, start)) = id.split_once(':').and_then(|(p, s)| Some((p.parse::<u32>().ok()?, s.parse::<u64>().ok()?))) else { continue };
        // Si ya no es el mismo proceso que se mostró, no se toca.
        let Some(p) = snap.procs.get(&pid).filter(|p| p.start == start) else { continue };
        if snap.why_not(pid).is_some() || targets.iter().any(|t| t.root == pid) {
            continue;
        }
        targets.push(Target {
            id: id.to_string(),
            name: description(&p.exe).unwrap_or_else(|| p.name.clone()),
            root: pid,
            start,
            family: snap.family(pid),
            asked: false,
            reason: None,
        });
    }
    if targets.is_empty() {
        return Vec::new();
    }

    // Primero como si se tocara la X: si hay algo sin guardar, el programa pregunta.
    let list = windows();
    for t in &mut targets {
        on_progress(&format!("Cerrando {}…", t.name));
        for w in list.iter().filter(|w| t.family.contains(&w.pid) && w.visible && !w.owned && !w.console) {
            if unsafe { PostMessageW(w.hwnd as HWND, WM_CLOSE, 0, 0) } == 0 && unsafe { GetLastError() } == 5 {
                t.reason = Some("elevated");
            }
        }
    }

    let begin = Instant::now();
    let mut asked_at = begin;
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let procs = read_processes();
        if !targets.iter().any(|t| alive(&procs, t) && t.reason != Some("elevated")) {
            break;
        }
        let list = windows();
        let mut waiting = None;
        for t in targets.iter_mut().filter(|t| alive(&procs, t) && t.reason != Some("elevated")) {
            let mine: Vec<&Window> = list.iter().filter(|w| t.family.contains(&w.pid) && !w.console).collect();
            if mine.iter().any(|w| w.visible) {
                t.reason = Some("waiting");
                waiting = Some(t.name.clone());
            } else if !t.asked && begin.elapsed() > Duration::from_millis(1500) {
                // Sin ventanas a la vista y todavía abierto: quedó al lado del reloj.
                t.asked = true;
                t.reason = Some("refused");
                for w in mine {
                    end_session(w.hwnd);
                }
                asked_at = Instant::now();
            }
        }
        match waiting {
            Some(name) if begin.elapsed() > Duration::from_secs(3) => on_progress(&format!("{name} te está preguntando algo. Respondé para seguir.")),
            None if targets.iter().all(|t| t.asked || !alive(&procs, t) || t.reason == Some("elevated")) && asked_at.elapsed() > Duration::from_secs(5) => break,
            _ => {}
        }
        if begin.elapsed() > Duration::from_secs(if force { 6 } else { 30 }) {
            break;
        }
    }

    if force {
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        for t in &targets {
            let pids = std::iter::once(t.root).chain(t.family.iter().copied());
            for pid in pids {
                let same = snap.procs.get(&pid).map(|p| p.start);
                if let Some(p) = sys.process(Pid::from_u32(pid)).filter(|p| Some(p.start_time()) == same) {
                    p.kill();
                }
            }
        }
    }

    // Los ayudantes sueltan los archivos un instante después que el principal.
    let end = Instant::now();
    let procs = loop {
        let procs = read_processes();
        let busy = targets.iter().any(|t| (!alive(&procs, t) || force) && t.family.iter().any(|p| procs.get(p).is_some_and(|x| snap.procs.get(p).is_some_and(|o| o.start == x.start))));
        if !busy || end.elapsed() > Duration::from_secs(4) {
            break procs;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    targets
        .into_iter()
        .map(|t| {
            let closed = !alive(&procs, &t);
            CloseResult { closed, reason: if closed { None } else { t.reason.or(Some("refused")) }, id: t.id, name: t.name }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_who_uses_a_file() {
        let path = std::env::temp_dir().join(format!("lapicleaner-uso-{}.txt", std::process::id()));
        std::fs::write(&path, "x").unwrap();
        assert!(!is_in_use(&path));
        {
            // Abierto sin permitir que otros lo borren, como hacen los navegadores.
            let _held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
            assert!(is_in_use(&path));
            let err = std::fs::remove_file(&path).unwrap_err();
            assert_eq!(classify(&path, &err), Blocked::InUse);
        }
        assert!(!is_in_use(&path));
        std::fs::remove_file(&path).unwrap();
        let err = std::fs::remove_file(&path).unwrap_err();
        assert_eq!(classify(&path, &err), Blocked::Gone);
    }

    fn proc(exe: &str, parent: Option<u32>, start: u64) -> Proc {
        Proc { parent, name: exe.rsplit('\\').next().unwrap().into(), exe: exe.into(), start }
    }

    #[test]
    fn helpers_belong_to_their_program() {
        let snap = Snapshot {
            procs: HashMap::from([
                (1, proc("C:\\Windows\\explorer.exe", None, 1)),
                (2, proc("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", Some(1), 2)),
                (3, proc("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", Some(2), 3)),
                (4, proc("C:\\Program Files (x86)\\Steam\\steam.exe", Some(1), 2)),
                (5, proc("C:\\Program Files (x86)\\Steam\\bin\\cef\\steamwebhelper.exe", Some(4), 3)),
                (6, proc("C:\\Program Files\\WindowsApps\\MSTeams\\ms-teams.exe", Some(1), 2)),
                (7, proc("C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\msedgewebview2.exe", Some(6), 3)),
                // El identificador del padre se reusó: es más nuevo que el hijo.
                (8, proc("C:\\Juegos\\Otro\\App\\juego.exe", Some(9), 2)),
                (9, proc("C:\\Juegos\\Otro\\App\\juego.exe", Some(1), 50)),
            ]),
            windowed: HashSet::new(),
            me: 999,
            session: 1,
        };
        assert_eq!(snap.root(3), 2);
        assert_eq!(snap.root(5), 4);
        assert_eq!(snap.root(7), 6);
        assert_eq!(snap.root(8), 8);
        assert_eq!(snap.root(2), 2);
        assert_eq!(snap.why_not(1), Some("system"));
    }
}
