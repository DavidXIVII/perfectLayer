use crate::ritual_input::RitualInput;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};

#[derive(Default)]
struct Frames {
    pending: Mutex<Map<String, Value>>,
    available: Condvar,
}

struct Host {
    child: Child,
    frames: Arc<Frames>,
    actions: Receiver<RitualInput>,
    ritual_owner: Option<u64>,
    ritual_panel: Value,
    ritual_outline: Value,
    ritual_selection_changed: bool,
    bounds: Option<[i32; 4]>,
    markers: BTreeMap<u64, Marker>,
    next_marker: u64,
    changed: bool,
}

struct Marker {
    style: &'static str,
    text: String,
    bounds: [i32; 4],
    opacity: u8,
}

pub struct WebMarker(u64);

impl WebMarker {
    pub fn create(style: &'static str, text: &str) -> Option<Self> {
        HOST.with_borrow_mut(|host| {
            let host = host.as_mut()?;
            let id = host.next_marker;
            host.next_marker += 1;
            host.markers.insert(
                id,
                Marker {
                    style,
                    text: text.into(),
                    bounds: [0; 4],
                    opacity: 255,
                },
            );
            Some(Self(id))
        })
    }

    fn update(&self, update: impl FnOnce(&mut Marker) -> bool) {
        HOST.with_borrow_mut(|host| {
            if let Some(host) = host
                && let Some(marker) = host.markers.get_mut(&self.0)
            {
                host.changed |= update(marker);
            }
        });
    }

    pub fn position(
        &self,
        left: i32,
        top: i32,
        size: Option<(i32, i32)>,
        style: Option<&'static str>,
    ) {
        let [origin_x, origin_y] = HOST
            .with_borrow(|host| host.as_ref().and_then(|host| host.bounds))
            .map_or([0, 0], |[x, y, _, _]| [x, y]);
        self.update(|marker| {
            let previous = (marker.bounds, marker.style);
            marker.bounds[0] = left - origin_x;
            marker.bounds[1] = top - origin_y;
            if let Some((w, h)) = size {
                marker.bounds[2] = w;
                marker.bounds[3] = h;
            }
            if let Some(style) = style {
                marker.style = style;
            }
            previous != (marker.bounds, marker.style)
        });
    }

    pub fn text(&self, text: &str) {
        self.update(|marker| {
            if marker.text == text {
                return false;
            }
            text.clone_into(&mut marker.text);
            true
        });
    }
    pub fn opacity(&self, opacity: u8) {
        self.update(|marker| std::mem::replace(&mut marker.opacity, opacity) != opacity);
    }
}

impl Drop for WebMarker {
    fn drop(&mut self) {
        let _ = HOST.try_with(|host| {
            if let Some(host) = &mut *host.borrow_mut() {
                host.changed |= host.markers.remove(&self.0).is_some();
            }
        });
    }
}

thread_local! { static HOST: RefCell<Option<Host>> = const { RefCell::new(None) }; }

pub fn start(mut command: Command) -> io::Result<()> {
    let mut child = command
        .arg(std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().expect("overlay input is piped");
    let output = child.stdout.take().expect("overlay output is piped");
    let frames = Arc::new(Frames::default());
    let writer = Arc::clone(&frames);
    std::thread::spawn(move || {
        loop {
            let pending = writer.pending.lock().expect("overlay frame mutex");
            let mut pending = writer
                .available
                .wait_while(pending, |updates| updates.is_empty())
                .expect("overlay frame mutex");
            let updates = std::mem::take(&mut *pending);
            drop(pending);
            if serde_json::to_writer(&mut input, &updates).is_err()
                || input.write_all(b"\n").is_err()
            {
                break;
            }
        }
    });
    let (send_action, actions) = mpsc::channel();
    let input_thread = std::thread::current();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str(&line)
                && let Some(action) = RitualInput::parse(&value)
            {
                if send_action.send(action).is_err() {
                    break;
                }
                input_thread.unpark();
            }
        }
    });
    HOST.with_borrow_mut(|host| {
        *host = Some(Host {
            child,
            frames,
            actions,
            ritual_owner: None,
            ritual_panel: Value::Null,
            ritual_outline: Value::Null,
            ritual_selection_changed: false,
            bounds: None,
            markers: BTreeMap::new(),
            next_marker: 0,
            changed: false,
        })
    });
    Ok(())
}

fn check_host() {
    HOST.with_borrow_mut(|host| {
        if host
            .as_mut()
            .is_some_and(|host| !matches!(host.child.try_wait(), Ok(None)))
        {
            eprintln!("Tauri overlay exited.");
            *host = None;
        }
    });
}

impl Host {
    fn publish_markers(&mut self) {
        let [left, top, _, _] = self.bounds.unwrap_or_default();
        let markers: Vec<_> = self.markers.values().filter(|marker| marker.opacity > 0 && marker.bounds[2] > 0)
            .map(|marker| {
                let [x, y, w, h] = marker.bounds;
                json!({"style": marker.style, "text": marker.text, "bounds": [left + x, top + y, w, h], "opacity": marker.opacity})
            }).collect();
        let bounds = self.bounds.filter(|_| !markers.is_empty());
        self.frames.queue([(
            "markers",
            json!({"markerBounds": bounds, "markers": markers}),
        )]);
        self.changed = false;
    }

    fn publish_ritual(&mut self, panel: Value, outline: Value) {
        let mut updates = Vec::new();
        if self.ritual_panel != panel || self.ritual_selection_changed {
            self.ritual_panel = panel.clone();
            updates.push(("panel", panel));
            self.ritual_selection_changed = false;
        }
        if self.ritual_outline != outline {
            self.ritual_outline = outline.clone();
            updates.push(("outline", outline));
        }
        self.frames.queue(updates);
    }
}

impl Frames {
    fn queue(&self, updates: impl IntoIterator<Item = (&'static str, Value)>) {
        if let Ok(mut pending) = self.pending.lock() {
            for (surface, frame) in updates {
                if surface == "panel" {
                    pending.remove("panelSelection");
                }
                pending.insert(surface.into(), frame);
            }
            if !pending.is_empty() {
                self.available.notify_one();
            }
        }
    }
}

pub fn update_ritual_selection(owner: u64, marked: Vec<(i32, i32, i32, i32)>, outline: Value) {
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host
            && host.ritual_owner == Some(owner)
        {
            host.ritual_selection_changed = true;
            let mut updates = vec![("panelSelection", json!({"report": owner, "marked": marked}))];
            if host.ritual_outline != outline {
                host.ritual_outline = outline.clone();
                updates.push(("outline", outline));
            }
            host.frames.queue(updates);
        }
    });
}

pub fn show_ritual(owner: u64, mut frame: Value) {
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host {
            host.ritual_owner = Some(owner);
            let panel = json!({"panel": frame["panel"].take(), "ritual": frame["ritual"].take(), "report": owner});
            let outline = if frame["outline"].is_null() { Value::Null } else {
                json!({"outline": frame["outline"].take(), "outlines": frame["outlines"].take()})
            };
            host.publish_ritual(panel, outline);
        }
    });
}

pub fn update_ritual_outline(owner: u64, outline: Value) {
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host
            && host.ritual_owner == Some(owner)
            && host.ritual_outline != outline
        {
            host.ritual_outline = outline.clone();
            host.frames.queue([("outline", outline)]);
        }
    });
}

pub fn hide_ritual(owner: u64) {
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host
            && host.ritual_owner == Some(owner)
        {
            host.ritual_owner = None;
            host.publish_ritual(Value::Null, Value::Null);
        }
    });
}

pub fn place_game(bounds: Option<&crate::game_window::ClientRect>) {
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host {
            let bounds = bounds.map(|rect| {
                [
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                ]
            });
            if host.bounds != bounds {
                host.bounds = bounds;
                host.changed = true;
            }
        }
    });
}

pub fn flush() {
    check_host();
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host
            && host.changed
        {
            host.publish_markers();
        }
    });
}

pub fn take_ritual_actions() -> Vec<RitualInput> {
    HOST.with_borrow(|host| {
        host.as_ref()
            .map_or_else(Vec::new, |host| host.actions.try_iter().collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_updates_coalesce_without_replacing_pending_ritual_updates() {
        let frames = Frames::default();
        frames.queue([("panel", json!({"ritual": {"rows": ["Omen"]}}))]);
        frames.queue([("markers", json!({"markers": [1]}))]);
        frames.queue([("markers", json!({"markers": [2]}))]);
        let mut pending = frames.pending.lock().unwrap();
        assert_eq!(pending["panel"]["ritual"]["rows"], json!(["Omen"]));
        assert_eq!(pending["markers"], json!({"markers": [2]}));
        pending.clear();
        drop(pending);
        frames.queue([("markers", json!({"markers": [3]}))]);
        assert!(!frames.pending.lock().unwrap().contains_key("panel"));
    }

    #[test]
    fn new_panel_frames_supersede_queued_selection_updates() {
        let frames = Frames::default();
        frames.queue([("panelSelection", json!({"report": 1, "marked": [[1, 2, 3, 4]]}))]);
        frames.queue([("panel", json!({"report": 2}))]);
        assert!(!frames.pending.lock().unwrap().contains_key("panelSelection"));
        frames.queue([("panelSelection", json!({"report": 2, "marked": []}))]);
        let pending = frames.pending.lock().unwrap();
        assert_eq!(pending["panel"]["report"], 2);
        assert_eq!(pending["panelSelection"]["report"], 2);
    }
}
