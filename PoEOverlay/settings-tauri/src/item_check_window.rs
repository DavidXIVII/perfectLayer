use serde_json::Value;
use std::{
    io::{self, Read},
    path::PathBuf,
    time::Duration,
};
use tauri::Manager;
use windows_sys::Win32::{
    Foundation::RECT,
    UI::{
        Input::KeyboardAndMouse::{
            VK_ESCAPE, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_SPACE, VK_XBUTTON1, VK_XBUTTON2,
        },
        WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, IsWindow, SetForegroundWindow},
    },
};

const LABEL: &str = "item-check";

struct ItemCheck {
    text: String,
    prices: PathBuf,
}

pub fn open(app: &tauri::App) -> tauri::Result<()> {
    let prices = std::env::args_os()
        .nth(2)
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("Missing price cache path."))?;
    let owner = std::env::args()
        .nth(5)
        .and_then(|value| value.parse::<usize>().ok());
    let mut text = String::new();
    io::stdin().take(64 * 1024 + 1).read_to_string(&mut text)?;
    let item = crate::item_check::parse_item(&text).map_err(io::Error::other)?;
    let script = format!("window.__ITEM_CHECK__ = {};", item.to_json(&prices));
    app.manage(ItemCheck { text, prices });
    let window = tauri::WebviewWindowBuilder::new(
        app,
        LABEL,
        tauri::WebviewUrl::App("item-check.html".into()),
    )
    .title("CompanionIO Item Check")
    .always_on_top(true)
    .decorations(false)
    .skip_taskbar(true)
    .inner_size(880., 630.)
    .min_inner_size(630., 460.)
    .center()
    .visible(false)
    .focused(false)
    .initialization_script(script)
    .build()?;
    let window_handle = window.hwnd()?.0 as usize;
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::CloseRequested { .. })
            && let Some(game) = owner
            && unsafe { GetForegroundWindow() } as usize == window_handle
        {
            unsafe { SetForegroundWindow(game as _) };
        }
    });
    if owner
        .is_some_and(|game| outside_game_and_panel(unsafe { GetForegroundWindow() } as usize, game))
    {
        return window.destroy();
    }
    window.show()?;
    let _ = window.set_focus();
    watch_dismissal(window, window_handle, owner);
    Ok(())
}

fn outside_game_and_panel(foreground: usize, game: usize) -> bool {
    foreground != 0
        && foreground != game
        && crate::game_window::window_process_id(foreground) != std::process::id()
}

fn watch_dismissal(window: tauri::WebviewWindow, handle: usize, owner: Option<usize>) {
    use crate::overlay_marker::OverlayMarker;

    let mouse_buttons = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2];
    let close_keys = [VK_ESCAPE, VK_SPACE];
    let key_down = |key| OverlayMarker::key_down(key as u8);
    let mut buttons_were_down = mouse_buttons.map(key_down);
    let mut keys_were_down = close_keys.map(key_down);
    std::thread::spawn(move || {
        let hwnd = handle as _;
        while unsafe { IsWindow(hwnd) } != 0 {
            let foreground = unsafe { GetForegroundWindow() } as usize;
            let lost_game = owner.is_some_and(|game| {
                outside_game_and_panel(foreground, game) || unsafe { IsWindow(game as _) } == 0
            });
            let buttons_down = mouse_buttons.map(key_down);
            let clicked = buttons_down
                .iter()
                .zip(buttons_were_down)
                .any(|(&down, was_down)| down && !was_down);
            let clicked_outside = clicked
                && OverlayMarker::cursor_position().is_some_and(|(x, y)| {
                    let mut bounds = RECT::default();
                    (unsafe { GetWindowRect(hwnd, &mut bounds) } != 0)
                        && (!(bounds.left..bounds.right).contains(&x)
                            || !(bounds.top..bounds.bottom).contains(&y))
                });
            if lost_game || clicked_outside {
                let _ = window.destroy();
                break;
            }
            let keys_down = close_keys.map(key_down);
            // Cover the game and native window while the WebView is loading.
            if (foreground == handle || owner == Some(foreground))
                && keys_down
                    .iter()
                    .zip(keys_were_down)
                    .any(|(&down, was_down)| down && !was_down)
            {
                let _ = window.close();
                break;
            }
            buttons_were_down = buttons_down;
            keys_were_down = keys_down;
            std::thread::sleep(Duration::from_millis(10));
        }
    });
}

#[tauri::command]
pub async fn item_check_filters(window: tauri::WebviewWindow) -> Result<Value, String> {
    if window.label() != LABEL {
        return Err("Item filters are available in Item Check.".into());
    }
    let state = window.state::<ItemCheck>();
    let (prices, text) = (state.prices.clone(), state.text.clone());
    tauri::async_runtime::spawn_blocking(move || {
        crate::item_check::load_item_filters(&prices, &text).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn item_trade_search(
    window: tauri::WebviewWindow,
    selected: Vec<Value>,
) -> Result<Value, String> {
    if window.label() != LABEL || selected.len() > 128 {
        return Err("Invalid item search request.".into());
    }
    let state = window.state::<ItemCheck>();
    let (prices, text) = (state.prices.clone(), state.text.clone());
    tauri::async_runtime::spawn_blocking(move || {
        crate::item_check::trade_search(&prices, &text, Some(&selected))
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_item_trade(
    window: tauri::WebviewWindow,
    selected: Vec<Value>,
) -> Result<(), String> {
    if window.label() != LABEL || selected.len() > 128 {
        return Err("Trade links are available in Item Check.".into());
    }
    let state = window.state::<ItemCheck>();
    let (prices, text) = (state.prices.clone(), state.text.clone());
    let url = tauri::async_runtime::spawn_blocking(move || {
        crate::item_check::selected_trade_url(&prices, &text, &selected)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())??;
    let target: Vec<u16> = url.encode_utf16().chain([0]).collect();
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::core::w!("open"),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if result as isize <= 32 {
        Err("Could not open the trade search.".into())
    } else {
        Ok(())
    }
}
