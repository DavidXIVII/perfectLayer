mod live_overlay;
mod loot_filter;
mod quick_regex;
mod currency_strip;
mod debug_log;
mod shortcut_settings;
mod item_check_window;
use crate::settings_bridge;
use tauri::Manager;

fn prefer_rounded_corners(window: &tauri::WebviewWindow) {
    use std::ffi::c_void;
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }
    const WINDOW_CORNER_PREFERENCE: u32 = 33;
    const ROUND: u32 = 2;
    if let Ok(hwnd) = window.hwnd() {
        // Windows 11 owns the corner radius and restores square corners when snapped or maximized.
        unsafe {
            DwmSetWindowAttribute(
                hwnd.0,
                WINDOW_CORNER_PREFERENCE,
                (&ROUND as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[tauri::command]
fn window_action(window: tauri::WebviewWindow, action: &str) -> Result<Option<bool>, String> {
    match action {
        "drag" => window.start_dragging(),
        "minimize" => window.minimize(),
        "maximize" => {
            if window.is_maximized().map_err(|error| error.to_string())? {
                window.unmaximize().map_err(|error| error.to_string())?;
                return Ok(Some(false));
            } else {
                window.maximize().map_err(|error| error.to_string())?;
                return Ok(Some(true));
            }
        }
        "close" => {
            if window.label() == "loot-filter" {
                loot_filter::return_to_game();
            }
            window.close()
        }
        _ => return Err("Unknown window action".into()),
    }
    .map(|_| None)
    .map_err(|error| error.to_string())
}

#[tauri::command]
async fn request(action: String, payload: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || call_bridge(&action, payload))
        .await.map_err(|error| error.to_string())?
}

#[tauri::command]
async fn check_stable_update(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || crate::release_update::check(&current))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| {
            crate::debug_log::append("WARN", &format!("Stable update check failed: {error}"));
            error.to_string()
        })
}

#[tauri::command]
async fn download_stable_upgrade(app: tauri::AppHandle, version: String) -> Result<(), String> {
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || crate::release_update::prepare_upgrade(&current, &version))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| {
            crate::debug_log::append("ERROR", &format!("Stable upgrade download failed: {error}"));
            error.to_string()
        })
}

#[tauri::command]
async fn install_stable_upgrade(version: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::release_update::install_upgrade(&version))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| {
            crate::debug_log::append("ERROR", &format!("Stable upgrade could not start: {error}"));
            error.to_string()
        })
}

#[tauri::command]
fn open_portable_update(version: &str) -> Result<(), String> {
    crate::release_update::open_portable_download(version).map_err(|error| error.to_string())
}

fn call_bridge(action: &str, mut payload: serde_json::Value) -> Result<serde_json::Value, String> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(path) = args.get(2) { payload["price_path"] = path.as_str().into(); }
    if let Some(path) = args.get(3) { payload["loading_path"] = path.as_str().into(); }
    settings_bridge::request(action, &payload).map_err(|error| {
        crate::debug_log::append("WARN", &format!("Settings request {action} failed: {error}"));
        error.to_string()
    })
}

pub fn run(mode: &str) {
    let item_check = mode == "--item-check";
    let loot_filter = mode == "--loot-filter";
    let live = mode == "--live-overlay";
    let quick = mode == "--quick-regex";
    let strip = mode == "--currency-strip";
    let parent_index = if live { 2 } else { 4 };
    if let Some(parent) = std::env::args().nth(parent_index).and_then(|value| value.parse::<u32>().ok()) {
        std::thread::spawn(move || unsafe {
            use std::ffi::c_void;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
                fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
                fn CloseHandle(handle: *mut c_void) -> i32;
            }
            let handle = OpenProcess(0x00100000, 0, parent);
            if !handle.is_null() {
                WaitForSingleObject(handle, u32::MAX);
                CloseHandle(handle);
                std::process::exit(0);
            }
        });
    }
    let mut context = tauri::generate_context!();
    if crate::overlay_log_path::is_portable() {
        context.config_mut().identifier.push_str(".portable");
    }
    tauri::Builder::default()
        .manage(live_overlay::LiveOverlay::default())
        .setup(move |app| {
            if item_check {
                return Ok(item_check_window::open(app)?);
            }
            if loot_filter {
                return Ok(loot_filter::open(app)?);
            }
            if live {
                return Ok(live_overlay::start(app)?);
            }
            if quick {
                quick_regex::start(app)?;
                return Ok(());
            }
            if strip {
                currency_strip::start(app)?;
                return Ok(());
            }
            let version = serde_json::json!(app.package_info().version.to_string());
            crate::debug_log::append("DEBUG", &format!("Opened Settings for CompanionIO {version}"));
            let settings_profile = app.path().app_local_data_dir()?.join("settings-webview");
            let window = tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .data_directory(settings_profile)
                .initialization_script(format!("window.__OVERLAY_VERSION__ = {version};"))
                .build()?;
            prefer_rounded_corners(&window);
            window.show()?;
            let _ = window.set_always_on_top(true);
            let _ = window.set_focus();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![item_check_window::item_check_filters, item_check_window::item_trade_search, item_check_window::open_item_trade, loot_filter::loot_filter, request, check_stable_update, download_stable_upgrade, install_stable_upgrade, open_portable_update, window_action, debug_log::read_debug_log, debug_log::copy_log_directory, shortcut_settings::overlay_shortcuts, quick_regex::toggle_quick_regex_overlay, live_overlay::live_frame, live_overlay::ritual_action, currency_strip::strip_ready, currency_strip::drag_strip])
        .build(context)
        .expect("Failed to launch CompanionIO")
        .run(move |_, event| {
            if quick && let tauri::RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
