use std::io::{self, BufRead, Write};
use std::sync::Mutex;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow};

const SURFACES: [(&str, &str, &str, bool); 3] = [
    ("price-markers", "markers", "markerBounds", true),
    ("ritual-outline", "outline", "outline", true),
    ("ritual-panel", "panel", "panel", false),
];

#[derive(Default)]
pub struct LiveOverlay {
    frames: Mutex<serde_json::Map<String, serde_json::Value>>,
}

#[tauri::command]
pub fn live_frame(
    window: WebviewWindow,
    state: tauri::State<'_, LiveOverlay>,
) -> Result<serde_json::Value, String> {
    let surface = SURFACES
        .iter()
        .find(|(label, _, _, _)| *label == window.label())
        .map(|(_, surface, _, _)| *surface)
        .ok_or("Unknown overlay window")?;
    state
        .frames
        .lock()
        .map(|frames| {
            let mut frame = frames.get(surface).cloned().unwrap_or_default();
            if surface == "panel"
                && frame.is_object()
                && let Some(selection) = frames.get("panelSelection")
            {
                frame["selection"] = selection.clone();
            }
            frame
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn ritual_action(window: WebviewWindow, input: serde_json::Value) -> Result<(), String> {
    if window.label() != "ritual-panel" || !input.is_object() {
        return Err("Invalid Ritual input".into());
    }
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{input}")
        .and_then(|_| stdout.flush())
        .map_err(|error| error.to_string())
}

fn show_frame(window: &WebviewWindow, bounds: Option<[i32; 4]>, frame: &str) -> tauri::Result<()> {
    let Some([x, y, width, height]) = bounds else {
        if window.is_visible()? {
            window.hide()?;
        }
        return Ok(());
    };
    let size = PhysicalSize::new(width as u32, height as u32);
    let position = PhysicalPosition::new(x, y);
    if window.inner_size()? != size {
        window.set_size(size)?;
    }
    if window.outer_position()? != position {
        window.set_position(position)?;
    }
    window.eval(format!("window.renderLiveOverlay?.({frame})"))?;
    if !window.is_visible()? {
        window.show()?;
    }
    Ok(())
}

pub fn start(app: &mut tauri::App) -> tauri::Result<()> {
    for (name, surface, _, click_through) in SURFACES {
        let window = tauri::WebviewWindowBuilder::new(
            app,
            name,
            WebviewUrl::App(format!("live-overlay.html?surface={surface}").into()),
        )
        .title(match surface {
            "panel" => "PoE2 Ritual rewards",
            "outline" => "PoE2 Ritual highlights",
            _ => "PoE2 price markers",
        })
        .visible(false)
        .focused(false)
        .focusable(false)
        .always_on_top(true)
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .build()?;
        window.set_ignore_cursor_events(click_through)?;
    }
    let app = app.handle().clone();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let Ok(updates) =
                serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&line)
            else {
                continue;
            };
            let state = app.state::<LiveOverlay>();
            for (label, surface, key, _) in SURFACES {
                let Some(frame) = updates.get(surface) else {
                    continue;
                };
                if let Ok(mut latest) = state.frames.lock() {
                    if surface == "panel" {
                        latest.remove("panelSelection");
                    }
                    latest.insert(surface.into(), frame.clone());
                }
                let bounds = serde_json::from_value::<[i32; 4]>(frame[key].clone())
                    .ok()
                    .filter(|bounds| bounds[2] > 0 && bounds[3] > 0);
                if let Some(window) = app.get_webview_window(label)
                    && let Err(error) = show_frame(&window, bounds, &frame.to_string())
                {
                    eprintln!("Could not update {label}: {error}");
                }
            }
            if let Some(selection) = updates.get("panelSelection") {
                if let Ok(mut frames) = state.frames.lock() {
                    if frames.get("panel").is_none_or(|frame| {
                        !frame["report"].is_u64() || frame["report"] != selection["report"]
                    }) {
                        continue;
                    }
                    frames.insert("panelSelection".into(), selection.clone());
                }
                if let Some(window) = app.get_webview_window("ritual-panel")
                    && let Err(error) = window.eval(format!("window.renderRitualSelection?.({selection})"))
                {
                    eprintln!("Could not update Ritual selection: {error}");
                }
            }
        }
        app.exit(0);
    });
    Ok(())
}
