use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};
use tauri::{Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WindowEvent};

enum Input {
    Toggle,
    Open,
    ToggleOverlay(String),
    ClosePicker(String),
    Move(String, PhysicalPosition<i32>),
    Close(String),
    Quit,
}

pub struct QuickRegexControls(Sender<Input>);

#[tauri::command]
pub fn toggle_quick_regex_overlay(
    controls: tauri::State<'_, QuickRegexControls>,
    id: String,
) -> Result<(), String> {
    controls
        .0
        .send(Input::ToggleOverlay(id))
        .map_err(|error| error.to_string())
}

struct Panel {
    window: WebviewWindow,
    name: Option<String>,
    pending: Option<(PhysicalPosition<i32>, Instant)>,
}

struct Overlay {
    config: Value,
    index: usize,
    shown: bool,
    panel: Option<Panel>,
}

struct Group {
    picker: Panel,
    overlays: BTreeMap<String, Overlay>,
}

pub fn foreground_pid() -> u32 {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
        fn GetWindowThreadProcessId(window: *mut std::ffi::c_void, pid: *mut u32) -> u32;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid
}

fn remember(panel: &Panel, position: PhysicalPosition<i32>) {
    let action = if panel.name.is_some() {
        "quick_regex_position"
    } else {
        "quick_regex_picker_position"
    };
    if let Err(error) = super::call_bridge(
        action,
        json!({"name": panel.name, "position": [position.x, position.y]}),
    ) {
        eprintln!("Could not save Quick Regex position: {error}");
    }
}

fn open_panel(
    app: &tauri::AppHandle,
    send: &Sender<Input>,
    [left, top, right, bottom]: [i32; 4],
    label: &str,
    overlay: &Overlay,
) -> Result<Panel, String> {
    let config = &overlay.config;
    let index = overlay.index;
    let name = config["name"]
        .as_str()
        .ok_or("Quick Regex overlay has no name")?;
    let count = config["rows"].as_array().map_or(0, Vec::len);
    let height = ((count.max(1) * 34 + 44) as f64).min(f64::from((bottom - top).max(78)));
    let window =
        tauri::WebviewWindowBuilder::new(app, label, WebviewUrl::App("quick-regex.html".into()))
            .title(name)
            .visible(false)
            .focused(false)
            .always_on_top(true)
            .decorations(false)
            .skip_taskbar(true)
            .resizable(false)
            .inner_size(270., height)
            .initialization_script(format!("window.quickRegexPanel = {config};"))
            .build()
            .map_err(|error| error.to_string())?;
    let size = window.outer_size().map_err(|error| error.to_string())?;
    let [x, y] = serde_json::from_value::<[i32; 2]>(config["position"].clone()).unwrap_or([
        left + (right - left) / 2 + 18 * index as i32,
        top + 100 + 65 * index as i32,
    ]);
    let position = PhysicalPosition::new(
        x.clamp(left, (right - size.width as i32).max(left)),
        y.clamp(top, (bottom - size.height as i32).max(top)),
    );
    window
        .set_position(position)
        .map_err(|error| error.to_string())?;
    let (send, event_label) = (send.clone(), label.to_owned());
    window.on_window_event(move |event| {
        let input = match event {
            WindowEvent::Moved(position) => Input::Move(event_label.clone(), *position),
            WindowEvent::Destroyed => Input::Close(event_label.clone()),
            _ => return,
        };
        let _ = send.send(input);
    });
    Ok(Panel {
        window,
        name: Some(name.into()),
        pending: None,
    })
}

fn picker_rows(overlays: &BTreeMap<String, Overlay>) -> Vec<Value> {
    let mut entries: Vec<_> = overlays.iter().collect();
    entries.sort_by_key(|(_, overlay)| overlay.index);
    entries.into_iter().map(|(id, overlay)| {
        json!({"id": id, "name": overlay.config["name"], "visible": overlay.shown})
    }).collect()
}

impl Group {
    fn open(
        app: &tauri::AppHandle,
        send: &Sender<Input>,
        bounds: [i32; 4],
        generation: u32,
    ) -> Result<Self, String> {
        let configs = super::call_bridge("quick_regex_panels", json!({"include_unpinned": true}))?;
        let mut overlays = BTreeMap::new();
        for (index, config) in configs.as_array().into_iter().flatten().enumerate() {
            let id = format!("quick-regex-{generation}-{index}");
            let mut overlay = Overlay {
                config: config.clone(),
                index,
                shown: false,
                panel: None,
            };
            if config["pinned"].as_bool() == Some(true) {
                overlay.panel = try_open_panel(app, send, bounds, &id, &overlay);
                overlay.shown = overlay.panel.is_some();
            }
            overlays.insert(id, overlay);
        }
        let [left, top, right, bottom] = bounds;
        let label = format!("quick-regex-picker-{generation}");
        let rows = json!(picker_rows(&overlays));
        let height =
            ((overlays.len().max(1) * 34 + 44) as f64).min(f64::from((bottom - top).max(78)));
        let result = tauri::WebviewWindowBuilder::new(
            app,
            &label,
            WebviewUrl::App("quick-regex.html".into()),
        )
        .title("Quick Regex")
        .visible(false)
        .focused(false)
        .always_on_top(true)
        .decorations(false)
        .skip_taskbar(true)
        .resizable(false)
        .inner_size(245., height)
        .initialization_script(format!("window.quickRegexPicker = {rows};"))
        .build();
        let picker = match result {
            Ok(picker) => picker,
            Err(error) => {
                for overlay in overlays.into_values() {
                    if let Some(panel) = overlay.panel {
                        close_panel(panel);
                    }
                }
                return Err(error.to_string());
            }
        };
        if let Ok(size) = picker.outer_size() {
            let [x, y] = super::call_bridge("quick_regex_picker_position", json!({}))
                .ok()
                .and_then(|value| serde_json::from_value::<[i32; 2]>(value).ok())
                .unwrap_or([left + 16, top + 70]);
            let x = x.clamp(left, (right - size.width as i32).max(left));
            let y = y.clamp(top, (bottom - size.height as i32).max(top));
            let _ = picker.set_position(PhysicalPosition::new(x, y));
        }
        let send = send.clone();
        picker.on_window_event(move |event| {
            let input = match event {
                WindowEvent::Moved(position) => Input::Move(label.clone(), *position),
                WindowEvent::Destroyed => Input::ClosePicker(label.clone()),
                _ => return,
            };
            let _ = send.send(input);
        });
        Ok(Self {
            picker: Panel {
                window: picker,
                name: None,
                pending: None,
            },
            overlays,
        })
    }

    fn update_picker(&self) {
        let rows = json!(picker_rows(&self.overlays));
        let _ = self
            .picker
            .window
            .eval(format!("window.updateQuickRegexPicker?.({rows});"));
    }

    fn close(self) {
        close_panel(self.picker);
        for overlay in self.overlays.into_values() {
            if let Some(panel) = overlay.panel {
                close_panel(panel);
            }
        }
    }
}

fn try_open_panel(
    app: &tauri::AppHandle,
    send: &Sender<Input>,
    bounds: [i32; 4],
    id: &str,
    overlay: &Overlay,
) -> Option<Panel> {
    match open_panel(app, send, bounds, id, overlay) {
        Ok(panel) => Some(panel),
        Err(error) => {
            eprintln!("Could not open Quick Regex overlay: {error}");
            None
        }
    }
}

fn close_panel(panel: Panel) {
    if let Some((position, _)) = panel.pending {
        remember(&panel, position);
    }
    let _ = panel.window.destroy();
}

fn follow_game(window: &WebviewWindow, focused: bool) {
    if window.is_visible().is_ok_and(|visible| visible != focused) {
        let _ = if focused {
            window.show()
        } else {
            window.hide()
        };
    }
}

fn update_panel(panel: &mut Panel, focused: bool) {
    if let Some((position, due)) = panel.pending
        && Instant::now() >= due
    {
        remember(panel, position);
        panel.pending = None;
    }
    follow_game(&panel.window, focused);
}

pub fn start(app: &mut tauri::App) -> io::Result<()> {
    let arguments: Vec<_> = std::env::args().skip(5).collect();
    let [owner, left, top, right, bottom] = arguments
        .iter()
        .map(|arg| arg.parse::<i32>())
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .and_then(|args| args.try_into().ok())
        .ok_or_else(|| io::Error::other("Quick Regex requires a process ID and game bounds"))?;
    let app = app.handle().clone();
    let (send, input) = mpsc::channel();
    app.manage(QuickRegexControls(send.clone()));
    let keys = send.clone();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let command = match line.as_str() {
                "toggle" => Input::Toggle,
                "open" => Input::Open,
                _ => continue,
            };
            if keys.send(command).is_err() {
                return;
            }
        }
        let _ = keys.send(Input::Quit);
    });
    std::thread::spawn(move || {
        let mut generation = 0;
        let bounds = [left, top, right, bottom];
        let open = |generation| match Group::open(&app, &send, bounds, generation) {
            Ok(group) => Some(group),
            Err(error) => {
                eprintln!("Could not open Quick Regex: {error}");
                None
            }
        };
        let mut group = open(generation);
        loop {
            match input.recv_timeout(Duration::from_millis(40)) {
                Ok(Input::Open) => {
                    if let Some(previous) = group.take() {
                        previous.close();
                    }
                    generation += 1;
                    group = open(generation);
                }
                Ok(Input::Toggle) => {
                    if let Some(group) = group.take() {
                        group.close();
                    } else {
                        generation += 1;
                        group = open(generation);
                    }
                }
                Ok(Input::ClosePicker(id)) => {
                    if group
                        .as_ref()
                        .is_some_and(|group| group.picker.window.label() == id)
                        && let Some(group) = group.take()
                    {
                        group.close();
                    }
                }
                Ok(Input::ToggleOverlay(id)) => {
                    if let Some(group) = &mut group
                        && let Some(overlay) = group.overlays.get_mut(&id)
                    {
                        if !overlay.shown && overlay.panel.is_none() {
                            overlay.panel = try_open_panel(&app, &send, bounds, &id, overlay);
                        }
                        overlay.shown = !overlay.shown && overlay.panel.is_some();
                        group.update_picker();
                    }
                }
                Ok(Input::Close(id)) => {
                    if let Some(group) = &mut group
                        && let Some(overlay) = group.overlays.get_mut(&id)
                    {
                        if let Some(panel) = overlay.panel.take()
                            && let Some((position, _)) = panel.pending
                        {
                            remember(&panel, position);
                        }
                        overlay.shown = false;
                        group.update_picker();
                    }
                }
                Ok(Input::Move(id, position)) => {
                    if let Some(group) = &mut group {
                        let panel = if group.picker.window.label() == id {
                            Some(&mut group.picker)
                        } else {
                            group
                                .overlays
                                .get_mut(&id)
                                .and_then(|overlay| overlay.panel.as_mut())
                        };
                        if let Some(panel) = panel {
                            panel.pending =
                                Some((position, Instant::now() + Duration::from_millis(350)));
                        }
                    }
                }
                Ok(Input::Quit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let focused =
                matches!(foreground_pid(), pid if pid == owner as u32 || pid == std::process::id());
            if let Some(group) = &mut group {
                update_panel(&mut group.picker, focused);
                for overlay in group.overlays.values_mut() {
                    if let Some(panel) = &mut overlay.panel {
                        update_panel(panel, focused && overlay.shown);
                    }
                }
            }
        }
        if let Some(group) = group {
            group.close();
        }
        app.exit(0);
    });
    Ok(())
}
