#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cleaner;
mod defrag;
mod disk_analyzer;
mod icon;
mod ipc;
mod optimizer;
mod paging;
mod registry;
mod shredder;
mod startup;
mod system_info;
mod uninstaller;
mod updater;
mod win_util;

use ipc::{IncomingMessage, IpcCommand, IpcEnvelope};
use serde_json::{json, Value};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::{WindowBuilderExtWindows, WindowExtWindows},
    window::{ResizeDirection, WindowBuilder},
};
use wry::{http, WebViewBuilder};

const INDEX_HTML: &str = include_str!("../assets/index.html");
const STYLES_CSS: &str = include_str!("../assets/styles.css");
const APP_JS: &str = include_str!("../assets/app.js");
const KIT_CSS: &str = include_str!("../assets/lapi-kit.css");
const CHROME_JS: &str = include_str!("../assets/window-chrome.js");

enum UserEvent {
    IpcResponse(String),
    Progress(String),
    ExitApp,
    Window(String),
}

fn emit_progress(proxy: &EventLoopProxy<UserEvent>, pct: u8, text: &str) {
    if let Ok(s) = serde_json::to_string(&json!({ "pct": pct, "text": text })) {
        let _ = proxy.send_event(UserEvent::Progress(s));
    }
}

fn dispatch_command(
    cmd: IpcCommand,
    proxy: &EventLoopProxy<UserEvent>,
    main_hwnd: isize,
) -> Result<Value, String> {
    match cmd {
        IpcCommand::GetSystemOverview => {
            Ok(serde_json::to_value(system_info::collect_overview()).unwrap())
        }
        IpcCommand::RelaunchAsAdmin => {
            win_util::relaunch_as_admin(main_hwnd)?;
            let _ = proxy.send_event(UserEvent::ExitApp);
            Ok(json!({ "relaunched": true }))
        }
        IpcCommand::OpenInExplorer { path } => {
            win_util::open_in_explorer(&path)?;
            Ok(json!({ "opened": true }))
        }
        IpcCommand::PickFolder { target } => {
            let folder = rfd::FileDialog::new()
                .set_title("Seleccionar carpeta")
                .pick_folder()
                .map(|p| p.to_string_lossy().to_string());
            Ok(json!({ "target": target, "path": folder }))
        }
        IpcCommand::PickFiles { target } => {
            let files: Vec<String> = rfd::FileDialog::new()
                .set_title("Seleccionar archivos para destruir de forma segura")
                .pick_files()
                .unwrap_or_default()
                .into_iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            Ok(json!({ "target": target, "paths": files }))
        }

        // Easy Mode
        IpcCommand::EasyScan { options } => {
            Ok(serde_json::to_value(cleaner::health_check::run_easy_scan(&options)).unwrap())
        }
        IpcCommand::EasyClean { options } => {
            let res = cleaner::health_check::run_easy_clean_with_progress(&options, |pct, msg| {
                emit_progress(proxy, pct, msg);
            });
            Ok(serde_json::to_value(res).unwrap())
        }

        // Custom Clean
        IpcCommand::GetCleanerRules => {
            Ok(serde_json::to_value(cleaner::list_rule_metadata()).unwrap())
        }
        IpcCommand::CleanerScan { rule_ids } => {
            Ok(serde_json::to_value(cleaner::scan_rules(&rule_ids)).unwrap())
        }
        IpcCommand::CleanerClean { rule_ids } => {
            Ok(serde_json::to_value(cleaner::clean_rules(&rule_ids)).unwrap())
        }

        // Registry
        IpcCommand::RegistryScan { categories } => {
            Ok(serde_json::to_value(registry::scan_registry(&categories)).unwrap())
        }
        IpcCommand::RegistryFix { issue_ids } => {
            Ok(serde_json::to_value(registry::fix_issues(&issue_ids)).unwrap())
        }
        IpcCommand::RegistryListBackups => {
            Ok(serde_json::to_value(registry::list_backups()).unwrap())
        }
        IpcCommand::RegistryRestoreBackup { path } => {
            let msg = registry::restore_backup(&path)?;
            Ok(json!({ "message": msg }))
        }

        // Startup & Services
        IpcCommand::StartupList => {
            Ok(serde_json::to_value(startup::list_startup_items()).unwrap())
        }
        IpcCommand::StartupToggle { id, enable } => {
            let msg = startup::toggle_startup_item(&id, enable)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::StartupDelete { id } => {
            let msg = startup::delete_startup_item(&id)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::ServicesList => {
            Ok(serde_json::to_value(startup::list_services()).unwrap())
        }
        IpcCommand::ServiceControl { name, action } => {
            let msg = startup::control_service(&name, &action)?;
            Ok(json!({ "message": msg }))
        }

        // Optimizer, RAM, Processes, Power Plans, Privacy Tweaks
        IpcCommand::OptimizeRam => {
            Ok(serde_json::to_value(optimizer::optimize_ram()).unwrap())
        }
        IpcCommand::ProcessList => {
            Ok(serde_json::to_value(optimizer::list_top_processes()).unwrap())
        }
        IpcCommand::ProcessKill { pid } => {
            let msg = optimizer::kill_process(pid)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::PowerPlansList => {
            Ok(serde_json::to_value(optimizer::list_power_plans()).unwrap())
        }
        IpcCommand::PowerPlanSet { guid } => {
            let msg = optimizer::set_power_plan(&guid)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::PrivacyTweaksGet => {
            Ok(serde_json::to_value(optimizer::get_privacy_tweaks()).unwrap())
        }
        IpcCommand::PrivacyTweakSet { id, enable } => {
            let msg = optimizer::set_privacy_tweak(&id, enable)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::RunSystemUtility { action } => {
            let out = optimizer::run_system_utility(&action)?;
            Ok(json!({ "output": out }))
        }

        // Paging & Hibernation
        IpcCommand::PagingGetStatus => {
            Ok(serde_json::to_value(paging::get_paging_status()).unwrap())
        }
        IpcCommand::PagingSetConfig {
            auto_managed,
            drive,
            initial_mb,
            max_mb,
        } => {
            let msg = paging::set_paging_config(auto_managed, &drive, initial_mb, max_mb)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::PagingSetClearOnShutdown { enable } => {
            let msg = paging::set_clear_pagefile_on_shutdown(enable)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::HibernationSet { enable } => {
            let msg = paging::set_hibernation(enable)?;
            Ok(json!({ "message": msg }))
        }
        IpcCommand::MemoryCompressionSet { enable } => {
            let msg = paging::set_memory_compression(enable)?;
            Ok(json!({ "message": msg }))
        }

        // Defrag & SSD TRIM
        IpcCommand::DefragListDrives => {
            Ok(serde_json::to_value(defrag::list_defrag_drives()).unwrap())
        }
        IpcCommand::DefragRun { drive, mode } => {
            Ok(serde_json::to_value(defrag::run_defrag(&drive, &mode)).unwrap())
        }

        // Disk Analyzer & Duplicates
        IpcCommand::DiskAnalyze { path } => {
            let res = disk_analyzer::analyze_disk(&path)?;
            Ok(serde_json::to_value(res).unwrap())
        }
        IpcCommand::DuplicateScan { path, min_size_kb } => {
            let res = disk_analyzer::find_duplicates(&path, min_size_kb)?;
            Ok(serde_json::to_value(res).unwrap())
        }
        IpcCommand::DeletePaths { paths, recycle } => {
            let (deleted, failed, errors) = disk_analyzer::delete_paths(&paths, recycle);
            Ok(json!({ "deleted": deleted, "failed": failed, "errors": errors }))
        }

        // Software Uninstaller
        IpcCommand::SoftwareList => {
            Ok(serde_json::to_value(uninstaller::list_installed_software()).unwrap())
        }
        IpcCommand::SoftwareUninstall {
            uninstall_string,
            is_appx,
            package_name,
        } => {
            let msg = uninstaller::launch_uninstall(&uninstall_string, is_appx, &package_name)?;
            Ok(json!({ "message": msg }))
        }

        // File Shredder & Wipe Free Space
        IpcCommand::ShredFiles { paths, passes } => {
            Ok(serde_json::to_value(shredder::shred_files(&paths, passes)).unwrap())
        }
        IpcCommand::WipeFreeSpace { drive, max_mb } => {
            let res = shredder::wipe_free_space(&drive, max_mb)?;
            Ok(serde_json::to_value(res).unwrap())
        }

        // Automatic Updates
        IpcCommand::CheckForUpdates => {
            let info = updater::check_for_updates()?;
            Ok(serde_json::to_value(info).unwrap())
        }
        IpcCommand::InstallUpdate { download_url } => {
            let msg = updater::download_and_schedule_install(&download_url)?;
            let _ = proxy.send_event(UserEvent::ExitApp);
            Ok(json!({ "message": msg }))
        }
    }
}

fn set_round_corners(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2 (Windows 11)
    let val: i32 = 2;
    unsafe {
        DwmSetWindowAttribute(hwnd as _, 33, &val as *const i32 as *const _, std::mem::size_of::<i32>() as u32);
    }
}

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let (icon_rgba, icon_w, icon_h) = icon::build_rgba_icon(2);
    let win_icon = tao::window::Icon::from_rgba(icon_rgba, icon_w, icon_h).ok();

    let window = WindowBuilder::new()
        .with_title("LapiCleaner")
        .with_inner_size(LogicalSize::new(1240.0, 800.0))
        .with_min_inner_size(LogicalSize::new(940.0, 620.0))
        .with_theme(Some(tao::window::Theme::Dark))
        .with_window_icon(win_icon)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .build(&event_loop)
        .expect("No se pudo crear la ventana");

    let main_hwnd = window.hwnd();
    set_round_corners(main_hwnd as isize);
    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_background_color((9, 9, 11, 255))
        .with_custom_protocol("lapicleaner".into(), move |_id, request| {
            let path = request.uri().path();
            let (mime, body) = match path {
                "/styles.css" => ("text/css; charset=utf-8", STYLES_CSS.as_bytes()),
                "/app.js" => ("application/javascript; charset=utf-8", APP_JS.as_bytes()),
                "/lapi-kit.css" => ("text/css; charset=utf-8", KIT_CSS.as_bytes()),
                "/window-chrome.js" => ("application/javascript; charset=utf-8", CHROME_JS.as_bytes()),
                _ => ("text/html; charset=utf-8", INDEX_HTML.as_bytes()),
            };
            http::Response::builder()
                .header(http::header::CONTENT_TYPE, mime)
                .status(200)
                .body(body.to_vec().into())
                .unwrap()
        })
        .with_ipc_handler(move |req| {
            let raw = req.body().to_string();
            if let Some(cmd) = raw.strip_prefix("win:") {
                let _ = ipc_proxy.send_event(UserEvent::Window(cmd.to_string()));
                return;
            }
            let proxy_clone = ipc_proxy.clone();
            std::thread::spawn(move || {
                let envelope = match serde_json::from_str::<IncomingMessage>(&raw) {
                    Ok(msg) => match dispatch_command(msg.command, &proxy_clone, main_hwnd) {
                        Ok(data) => IpcEnvelope {
                            id: msg.id,
                            ok: true,
                            data,
                            error: None,
                        },
                        Err(err) => IpcEnvelope {
                            id: msg.id,
                            ok: false,
                            data: Value::Null,
                            error: Some(err),
                        },
                    },
                    Err(e) => IpcEnvelope {
                        id: 0,
                        ok: false,
                        data: Value::Null,
                        error: Some(format!("Error parseando comando IPC: {}", e)),
                    },
                };
                if let Ok(json_str) = serde_json::to_string(&envelope) {
                    let _ = proxy_clone.send_event(UserEvent::IpcResponse(json_str));
                }
            });
        })
        .with_url("http://lapicleaner.localhost/")
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::ExitApp) => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::Window(cmd)) => {
                let dir = |d| { let _ = window.drag_resize_window(d); };
                match cmd.as_str() {
                    "drag" => { let _ = window.drag_window(); }
                    "min" => window.set_minimized(true),
                    "max" => window.set_maximized(!window.is_maximized()),
                    "close" => *control_flow = ControlFlow::Exit,
                    "n" => dir(ResizeDirection::North),
                    "s" => dir(ResizeDirection::South),
                    "e" => dir(ResizeDirection::East),
                    "w" => dir(ResizeDirection::West),
                    "ne" => dir(ResizeDirection::NorthEast),
                    "nw" => dir(ResizeDirection::NorthWest),
                    "se" => dir(ResizeDirection::SouthEast),
                    "sw" => dir(ResizeDirection::SouthWest),
                    _ => {}
                }
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                let js = format!("window.__lapiWin && window.__lapiWin({});", window.is_maximized());
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::IpcResponse(json_str)) => {
                let safe = json_str.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
                let script = format!("window.__lapiReceive({});", safe);
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::Progress(json_str)) => {
                let safe = json_str.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
                let script = format!("window.__lapiProgress && window.__lapiProgress({});", safe);
                let _ = webview.evaluate_script(&script);
            }
            _ => {}
        }
    });
}
