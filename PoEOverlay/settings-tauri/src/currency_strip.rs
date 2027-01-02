use serde_json::json;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Manager, PhysicalPosition, WebviewUrl, WebviewWindow};

struct Strip {
    origin: [i32; 2],
    drag: Mutex<Option<PhysicalPosition<i32>>>,
    rendered: AtomicBool,
}

#[tauri::command]
pub fn strip_ready(window: WebviewWindow) -> Result<(), String> {
    let strip = window
        .try_state::<Strip>()
        .ok_or("Currency strip is unavailable")?;
    strip.rendered.store(true, Ordering::Release);
    Ok(())
}

#[tauri::command]
pub fn drag_strip(window: WebviewWindow, phase: &str, dx: f64, dy: f64) -> Result<(), String> {
    let strip = window
        .try_state::<Strip>()
        .ok_or("Currency strip is unavailable")?;
    let mut drag = strip.drag.lock().map_err(|error| error.to_string())?;
    match phase {
        "start" => *drag = Some(window.outer_position().map_err(|error| error.to_string())?),
        "move" | "end" => {
            let Some(base) = *drag else {
                return Ok(());
            };
            let scale = window.scale_factor().map_err(|error| error.to_string())?;
            let size = window.outer_size().map_err(|error| error.to_string())?;
            let [left, top] = strip.origin;
            let x = (base.x + (dx * scale).round() as i32)
                .clamp(left, (left + 2560 - size.width as i32).max(left));
            let y = (base.y + (dy * scale).round() as i32)
                .clamp(top, (top + 1440 - size.height as i32).max(top));
            window
                .set_position(PhysicalPosition::new(x, y))
                .map_err(|error| error.to_string())?;
            if phase == "end" {
                *drag = None;
                drop(drag);
                super::call_bridge(
                    "currency_strip_position",
                    json!({"position": [x - left, y - top]}),
                )?;
            }
        }
        "cancel" => *drag = None,
        _ => return Err("Unknown currency strip drag action".into()),
    }
    Ok(())
}

pub fn start(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let missing =
        || io::Error::other("Currency strip requires prices, a loading file, and game bounds");
    let prices = PathBuf::from(args.get(2).ok_or_else(missing)?);
    let dismiss = PathBuf::from(args.get(3).ok_or_else(missing)?).with_extension("dismiss");
    let left = args.get(5).ok_or_else(missing)?.parse::<i32>()?;
    let top = args.get(6).ok_or_else(missing)?.parse::<i32>()?;
    let owner = args.get(8).ok_or_else(missing)?.parse::<u32>()?;
    app.manage(Strip {
        origin: [left, top],
        drag: Mutex::new(None),
        rendered: AtomicBool::new(false),
    });
    let window = tauri::WebviewWindowBuilder::new(
        app,
        "currency-strip",
        WebviewUrl::App("currency-strip.html".into()),
    )
    .title("Price currency")
    .visible(false)
    .focused(false)
    .focusable(false)
    .always_on_top(true)
    .decorations(false)
    .resizable(false)
    .shadow(false)
    .transparent(true)
    .skip_taskbar(true)
    // Match the picker width in currency-strip.css and leave room for its content.
    .inner_size(232., 80.)
    .build()?;
    let size = window.outer_size()?;
    let saved = std::fs::read_to_string(prices.with_extension("panel-position"))
        .ok()
        .and_then(|text| {
            text.split_whitespace()
                .map(str::parse::<i32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()
        })
        .and_then(|values| <[i32; 2]>::try_from(values).ok());
    let (center, default_y) = if args.get(7).is_some_and(|panel| panel == "Inventory") {
        (2115, 1150)
    } else {
        (443, 1023)
    };
    let [mut x, y] = saved.unwrap_or([center - size.width as i32 / 2, default_y]);
    if args.get(7).is_some_and(|tab| tab == "Essences")
        && x < 542
        && x + size.width as i32 > 348
        && y < 1108
        && y + size.height as i32 > 1042
    {
        x = 700 - size.width as i32 / 2;
    }
    window.set_position(PhysicalPosition::new(
        left + x.clamp(0, (2560 - size.width as i32).max(0)),
        top + y.clamp(0, (1440 - size.height as i32).max(0)),
    ))?;
    std::thread::spawn(move || {
        while let Ok(visible) = window.is_visible() {
            let foreground = super::quick_regex::foreground_pid();
            let show = window.state::<Strip>().rendered.load(Ordering::Acquire)
                && !dismiss.exists()
                && (foreground == owner || foreground == std::process::id());
            if show != visible {
                let _ = if show { window.show() } else { window.hide() };
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    });
    Ok(())
}
