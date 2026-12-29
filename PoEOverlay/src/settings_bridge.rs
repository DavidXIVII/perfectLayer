use crate::{
    market, ritual_market,
    storage::{atomic_write, lock, lock_wait, read_json, write_json},
};
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use unicode_casefold::UnicodeCaseFold;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
fn string<'a>(data: &'a Value, key: &str) -> io::Result<&'a str> {
    data[key]
        .as_str()
        .ok_or_else(|| invalid(&format!("Expected {key} text.")))
}
pub fn price_directory() -> io::Result<PathBuf> {
    Ok(crate::overlay_log_path::directory()?
        .join("Cache")
        .join("Prices"))
}

pub fn rune_highlight(price: &Path) -> String {
    fs::read_to_string(price.with_extension("runeshape-highlight"))
        .ok()
        .map(|text| text.trim().to_owned())
        .filter(|value| ["badge", "outline", "off"].contains(&value.as_str()))
        .unwrap_or_else(|| "badge".into())
}

fn stash_options(data: &Value) -> io::Result<Value> {
    if data["minimum"]
        .as_f64()
        .is_none_or(|minimum| !minimum.is_finite() || minimum < 0.0)
        || !data["breakdown"].is_boolean()
    {
        return Err(invalid(
            "Enter a valid non-negative stash minimum and hover preference.",
        ));
    }
    Ok(json!({"minimum":data["minimum"], "breakdown":data["breakdown"]}))
}

fn thresholds(data: &Value) -> io::Result<String> {
    let values = data
        .as_array()
        .filter(|values| values.len() == 3)
        .ok_or_else(|| invalid("Enter all three Ritual thresholds."))?;
    let mut text = String::new();
    for value in values {
        let parsed = value
            .as_f64()
            .or_else(|| value.as_str()?.trim().parse().ok())
            .filter(|value: &f64| value.is_finite() && *value >= 0.0)
            .ok_or_else(|| invalid("Enter valid non-negative Ritual thresholds."))?;
        text += &format!("{parsed}\n");
    }
    Ok(text)
}

fn selection(price: &Path) -> market::Selection {
    market::selection(&fs::read_to_string(price).unwrap_or_default())
}

fn selection_json(selected: &market::Selection) -> Value {
    json!({"league":selected.league,"currency":selected.currency,"empty":selected.empty})
}

fn apply_market(price: &Path, data: &Value) -> io::Result<Value> {
    let updated_thresholds = data.get("thresholds").map(thresholds).transpose()?;
    let loading = Path::new(string(data, "loading_path")?);
    let _guard = lock(price)?;
    let mut selected = selection(price);
    for (key, field) in [
        ("league", &mut selected.league),
        ("currency", &mut selected.currency),
    ] {
        if data.get(key).is_some() {
            *field = string(data, key)?.to_owned();
        }
    }
    if let Some(empty) = data.get("empty") {
        selected.empty = empty
            .as_bool()
            .ok_or_else(|| invalid("Expected an empty-price preference."))?;
    }
    fs::File::create(loading)?;
    let result = market::write_snapshot(price, &selected).and_then(|()| {
        if let Some(text) = updated_thresholds {
            atomic_write(&price.with_extension("altar-threshold"), text, None)?;
        }
        Ok(json!(true))
    });
    let _ = fs::remove_file(loading);
    result
}

fn tablet_catalog() -> Value {
    const TABLETS: [&str; 8] = [
        "Expedition",
        "Ritual",
        "Abyss",
        "Delirium",
        "Breach",
        "Temple",
        "Overseer",
        "Irradiated",
    ];
    const GRADES: [&str; 5] = ["S+", "S", "A", "B", "C"];
    let raw = include_str!("../quick_regex_affixes.tsv");
    let catalog: Map<_, _> = TABLETS
        .into_iter()
        .map(|tablet| {
            let mut rows: Vec<_> = raw
                .lines()
                .filter_map(|line| {
                    let [kind, grade, label, fragment] =
                        line.split('\t').collect::<Vec<_>>().try_into().ok()?;
                    (kind == tablet).then_some([grade, label, fragment])
                })
                .collect();
            rows.sort_by_cached_key(|[grade, label, _]| {
                (GRADES.iter().position(|item| item == grade), folded(label))
            });
            (tablet.to_owned(), json!(rows))
        })
        .collect();
    Value::Object(catalog)
}

fn folded(text: &str) -> String {
    text.case_fold().collect()
}

struct Shelf {
    library: PathBuf,
    windows: PathBuf,
    picker: PathBuf,
}
impl Shelf {
    fn new() -> io::Result<Self> {
        let root = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Local AppData is unavailable"))?
            .join("PoEOverlay");
        Ok(Self::in_directory(&root))
    }

    fn in_directory(root: &Path) -> Self {
        Self {
            library: root.join("regex-library.json"),
            windows: root.join("regex-windows.json"),
            picker: root.join("quick-regex-picker.json"),
        }
    }

    fn state_path(&self) -> PathBuf {
        self.library.with_file_name("regex-state.json")
    }

    fn read_state(&self) -> io::Result<(Map<String, Value>, Value)> {
        let state = read_json(&self.state_path())?;
        let (library, windows) = if state.is_null() {
            (read_json(&self.library)?, read_json(&self.windows)?)
        } else {
            let library = state.get("library").ok_or_else(|| invalid("The regex state file is invalid."))?;
            let windows = state.get("windows").ok_or_else(|| invalid("The regex state file is invalid."))?;
            (library.clone(), windows.clone())
        };
        let entries = Self::entries(library)?;
        if !windows.is_null() {
            Self::groups(&windows, &entries)?;
        }
        Ok((entries, windows))
    }

    fn entries(raw: Value) -> io::Result<Map<String, Value>> {
        if raw.is_null() {
            return Ok(Map::new());
        }
        raw.as_object()
            .filter(|entries| entries.values().all(|entry| query_text(entry).is_some()))
            .cloned()
            .ok_or_else(|| invalid("The regex library file is invalid."))
    }

    fn groups(raw: &Value, entries: &Map<String, Value>) -> io::Result<Map<String, Value>> {
        if raw.is_null() {
            let rows: Vec<_> = entries.keys().collect();
            return Ok(Map::from_iter([(
                "My searches".into(),
                json!({"enabled":true,"rows":rows}),
            )]));
        }
        raw.as_object()
            .filter(|groups| {
                groups.values().all(|group| {
                    group.is_object()
                        && group.get("rows").is_none_or(|rows| {
                            rows.as_array()
                                .is_some_and(|rows| rows.iter().all(Value::is_string))
                        })
                })
            })
            .cloned()
            .ok_or_else(|| invalid("The shortcut windows file is invalid."))
    }

    fn library_state(&self) -> io::Result<Value> {
        let (entries, windows) = self.read_state()?;
        let groups = Self::groups(&windows, &entries)?;
        Ok(Self::view_state(entries, groups))
    }

    fn view_state(entries: Map<String, Value>, groups: Map<String, Value>) -> Value {
        let library: Map<String, Value> = entries.iter()
            .map(|(name, entry)| (name.clone(), json!(query_text(entry))))
            .collect();
        let builder_drafts: Map<String, Value> = entries.into_iter()
            .filter_map(|(name, entry)| Some((name, entry.get("builder")?.clone())))
            .collect();
        json!({"library": library, "windows": groups, "builder_drafts": builder_drafts})
    }

    fn quick_regex_panels(&self, include_unpinned: bool) -> io::Result<Value> {
        let (entries, windows) = self.read_state()?;
        let groups = Self::groups(&windows, &entries)?;
        let panels: Vec<_> = groups
            .into_iter()
            .filter_map(|(name, group)| {
                let enabled = group["enabled"].as_bool().unwrap_or(false);
                if !include_unpinned && !enabled {
                    return None;
                }
                let rows: Vec<_> = group["rows"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|row| {
                        let name = row.as_str()?;
                        Some(json!({"name":name,"query":query_text(entries.get(name)?)?}))
                    })
                    .collect();
                let mut panel = json!({"name":name,"position":group["position"],"rows":rows});
                if include_unpinned {
                    panel["pinned"] = json!(enabled);
                }
                Some(panel)
            })
            .collect();
        Ok(json!(panels))
    }

    fn update_library(&self, action: &str, data: &Value) -> io::Result<Value> {
        let remove = action == "delete_regex";
        let quick = !remove && data["quick_regex"].as_bool() == Some(true);
        let old = if remove {
            Some(string(data, "name")?)
        } else if quick {
            None
        } else {
            data["old"].as_str()
        };
        let path = self.state_path();
        let _guard = lock_wait(&path)?;
        let (mut entries, mut windows) = self.read_state()?;
        if old.is_some_and(|key| {
            entries.get(key).is_none_or(|entry| {
                data.get("original_query").is_some_and(|original| original.as_str() != query_text(entry))
                    || data.get("original_builder").is_some_and(|original| {
                        original != entry.get("builder").unwrap_or(&Value::Null)
                    })
            })
        }) {
            return Err(invalid(
                "This entry changed in another window. Reopen the library.",
            ));
        }
        let name = if remove {
            None
        } else {
            let name = string(data, "name")?.trim();
            let query = string(data, "query")?;
            if name.is_empty() || query.trim().is_empty() {
                return Err(invalid("Enter a name and a regex."));
            }
            if query.encode_utf16().count() > 250 {
                return Err(invalid("Regex exceeds 250 characters."));
            }
            if entries
                .keys()
                .any(|key| folded(key) == folded(name) && Some(key.as_str()) != old)
            {
                return Err(invalid("That name is already in the library."));
            }
            let entry = match data.get("builder") {
                Some(builder) if builder.is_object() => json!({"query": query, "builder": builder}),
                _ => json!(query),
            };
            entries.insert(name.to_owned(), entry);
            Some(name)
        };
        let mut quick_set = None;
        if !windows.is_null() && (quick || old.is_some() && old != name) {
            let mut groups = Self::groups(&windows, &entries)?;
            if quick {
                let set = groups
                    .keys()
                    .find(|key| folded(key) == "favorites")
                    .cloned()
                    .unwrap_or_else(|| "Favorites".into());
                let group = groups
                    .entry(set.clone())
                    .or_insert_with(|| json!({"enabled":true,"rows":[]}));
                let rows = group
                    .as_object_mut()
                    .unwrap()
                    .entry("rows")
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .unwrap();
                rows.push(json!(name));
                quick_set = Some(set);
            } else if let Some(old) = old {
                for group in groups.values_mut() {
                    if let Some(rows) = group["rows"].as_array_mut() {
                        rows.retain_mut(|row| {
                            if row.as_str() != Some(old) {
                                return true;
                            }
                            if let Some(name) = name {
                                *row = json!(name);
                                return true;
                            }
                            false
                        });
                    }
                }
            }
            windows = json!(groups);
        }
        if let Some(old) = old.filter(|old| Some(*old) != name) {
            entries.shift_remove(old);
        }
        let groups = Self::groups(&windows, &entries)?;
        write_json(&path, &json!({"library":entries,"windows":windows}))?;
        let mut state = Self::view_state(entries, groups);
        if quick {
            state["quick_regex_set"] = json!(quick_set.as_deref().unwrap_or("My searches"));
        }
        Ok(state)
    }

    fn update_windows(&self, action: &str, data: &Value) -> io::Result<Value> {
        let path = self.state_path();
        let _guard = lock_wait(&path)?;
        let (entries, windows) = self.read_state()?;
        let mut groups = Self::groups(&windows, &entries)?;
        let raw_name = string(data, "name")?;
        match action {
            "set_window_default" | "attach_regex" => {
                let group = groups.get_mut(raw_name)
                    .ok_or_else(|| invalid("This overlay group no longer exists."))?;
                if action == "set_window_default" {
                    group["enabled"] = json!(data["enabled"].as_bool()
                        .ok_or_else(|| invalid("Choose a valid opening mode."))?);
                } else {
                    let name = string(data, "regex")?;
                    let attached = data["attached"].as_bool()
                        .ok_or_else(|| invalid("Choose whether to attach this regex."))?;
                    if !entries.contains_key(name) {
                        return Err(invalid("This regex no longer exists."));
                    }
                    let rows = group.as_object_mut().unwrap().entry("rows")
                        .or_insert_with(|| json!([])).as_array_mut().unwrap();
                    if attached {
                        if !rows.iter().any(|row| row.as_str() == Some(name)) {
                            rows.push(json!(name));
                        }
                    } else {
                        rows.retain(|row| row.as_str() != Some(name));
                    }
                }
            }
            "move_window" => {
                let index = groups.keys().position(|name| name == raw_name);
                let offset = data["offset"].as_i64().filter(|offset| matches!(offset, -1 | 1));
                let (Some(index), Some(offset)) = (index, offset) else {
                    return Err(invalid("Choose a valid overlay group and direction."));
                };
                let target = index as i64 + offset;
                if !(0..groups.len() as i64).contains(&target) {
                    return Err(invalid("The overlay group is already at the end of the list."));
                }
                let mut ordered: Vec<_> = groups.into_iter().collect();
                ordered.swap(index, target as usize);
                groups = ordered.into_iter().collect();
            }
            "quick_regex_position" => {
                let position = position(data)?;
                if let Some(group) = groups.get_mut(raw_name) {
                    group["position"] = json!(position);
                    write_json(&path, &json!({"library":entries,"windows":groups}))?;
                }
                return Ok(json!(true));
            }
            "delete_window" => {
                if groups.shift_remove(raw_name).is_none() {
                    return Err(invalid(
                        "This set changed in another window. Reopen Settings.",
                    ));
                }
            }
            _ => {
                let old = data["old"].as_str();
                let name = raw_name.trim();
                let rows = data["rows"]
                    .as_array()
                    .filter(|rows| rows.iter().all(|row| {
                        row.as_str().is_some_and(|name| entries.contains_key(name))
                    }));
                if name.is_empty() || rows.is_none() {
                    return Err(invalid("Enter a set name and valid searches."));
                }
                if old.is_some_and(|old| !groups.contains_key(old)) {
                    return Err(invalid(
                        "This set changed in another window. Reopen Settings.",
                    ));
                }
                if groups
                    .keys()
                    .any(|key| folded(key) == folded(name) && Some(key.as_str()) != old)
                {
                    return Err(invalid("A set with that name already exists."));
                }
                let mut group = old
                    .and_then(|old| groups.get(old).cloned())
                    .unwrap_or_else(|| json!({}));
                group["enabled"] = json!(data["enabled"].as_bool().unwrap_or(false));
                group["rows"] = json!(rows);
                if let Some(old) = old.filter(|old| *old != name) {
                    groups = groups.into_iter().map(|(key, value)| {
                        if key == old { (name.to_owned(), group.clone()) } else { (key, value) }
                    }).collect();
                } else {
                    groups.insert(name.to_owned(), group);
                }
            }
        }
        let groups = json!(groups);
        write_json(&path, &json!({"library":entries,"windows":groups}))?;
        Ok(groups)
    }
}

fn query_text(entry: &Value) -> Option<&str> {
    entry.as_str().or_else(|| entry.get("query")?.as_str())
}

fn position(data: &Value) -> io::Result<[i64; 2]> {
    data["position"]
        .as_array()
        .filter(|values| values.len() == 2)
        .and_then(|values| Some([values[0].as_i64()?, values[1].as_i64()?]))
        .ok_or_else(|| invalid("Enter a valid window position."))
}

fn copy(query: &str) -> io::Result<()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE},
    };
    let content: Vec<u16> = query.encode_utf16().chain([0]).collect();
    let class = [83, 84, 65, 84, 73, 67, 0]; // STATIC
    unsafe {
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        );
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = (|| {
            let memory = GlobalAlloc(GMEM_MOVEABLE, content.len() * size_of::<u16>());
            if memory.is_null() {
                return Err(io::Error::last_os_error());
            }
            let address = GlobalLock(memory).cast::<u16>();
            if address.is_null() {
                let error = io::Error::last_os_error();
                GlobalFree(memory);
                return Err(error);
            }
            std::ptr::copy_nonoverlapping(content.as_ptr(), address, content.len());
            GlobalUnlock(memory);
            if OpenClipboard(window) == 0 {
                GlobalFree(memory);
                return Err(io::Error::other("Clipboard is busy. Try again."));
            }
            let success = EmptyClipboard() != 0 && !SetClipboardData(13, memory).is_null();
            CloseClipboard();
            if success {
                Ok(())
            } else {
                GlobalFree(memory);
                Err(io::Error::other("Could not write to the clipboard."))
            }
        })();
        DestroyWindow(window);
        result
    }
}

pub fn request(action: &str, data: &Value) -> io::Result<Value> {
    let price = match data["price_path"].as_str().filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => price_directory()?.join("poe-overlay.tsv"),
    };
    let price = price.as_path();
    match action {
        "open_quick_regex" => {
            let loading = Path::new(string(data, "loading_path")?);
            std::fs::write(loading.with_extension("quick-regex-open"), [])?;
            Ok(json!(true))
        }
        "ritual_preview_prices" => ritual_market::read_prices(price, true),
        "price_status" => ritual_market::price_status(
            price,
            data["loading_path"]
                .as_str()
                .is_some_and(|path| Path::new(path).exists()),
        ),
        "currency_strip" => Ok(selection_json(&selection(price))),
        "select_currency" | "apply" => apply_market(price, data),
        "refresh_prices" => Ok(json!(market::refresh(price, true, false)?)),
        "refresh_leagues" => Ok(json!(market::leagues(price, true))),
        "apply_ritual" => {
            let _guard = lock(price)?;
            atomic_write(
                &price.with_extension("altar-threshold"),
                thresholds(&data["thresholds"])?,
                None,
            )?;
            Ok(json!(true))
        }
        "apply_stash" => {
            let _guard = lock(price)?;
            let options = stash_options(data)?;
            write_json(&price.with_extension("stash-display.json"), &options)?;
            Ok(options)
        }
        "apply_runeshape" => {
            let highlight = string(data, "highlight")?;
            if !["badge", "outline", "off"].contains(&highlight) {
                return Err(invalid("Choose a valid Runeshaping highlight."));
            }
            atomic_write(
                &price.with_extension("runeshape-highlight"),
                format!("{highlight}\n"),
                None,
            )?;
            Ok(json!(highlight))
        }
        "currency_strip_position" => {
            let [x, y] = position(data)?;
            atomic_write(
                &price.with_extension("panel-position"),
                format!("{x} {y}"),
                None,
            )?;
            Ok(json!(true))
        }
        "load" => {
            let shelf = Shelf::new()?;
            let mut settings = selection_json(&selection(price));
            let saved =
                fs::read_to_string(price.with_extension("altar-threshold")).unwrap_or_default();
            let thresholds: Vec<_> = (0..3)
                .map(|index| saved.lines().nth(index).unwrap_or(["0", "200", "0"][index]))
                .collect();
            let state = shelf.library_state()?;
            settings["stash"] = read_json(&price.with_extension("stash-display.json"))
                .and_then(|saved| stash_options(&saved))
                .unwrap_or_else(|_| json!({"minimum":0,"breakdown":true}));
            settings["thresholds"] = json!(thresholds);
            settings["runeshape_highlight"] = json!(rune_highlight(price));
            settings["leagues"] = json!(market::leagues(price, false));
            settings["catalog"] = tablet_catalog();
            settings["affix_types"] =
                serde_json::from_str(include_str!("../settings-tauri/affix-types.json"))?;
            settings["library"] = state["library"].clone();
            settings["windows"] = state["windows"].clone();
            settings["builder_drafts"] = state["builder_drafts"].clone();
            Ok(settings)
        }
        "save_regex" | "delete_regex" => Shelf::new()?.update_library(action, data),
        "quick_regex_position" | "save_window" | "delete_window" | "move_window"
        | "set_window_default" | "attach_regex" => {
            Shelf::new()?.update_windows(action, data)
        }
        "quick_regex_picker_position" => {
            let shelf = Shelf::new()?;
            if data.get("position").is_none() {
                return read_json(&shelf.picker);
            }
            let _guard = lock(&shelf.picker)?;
            write_json(&shelf.picker, &json!(position(data)?))?;
            Ok(json!(true))
        }
        "quick_regex_panels" => Shelf::new()?
            .quick_regex_panels(data["include_unpinned"].as_bool().unwrap_or(false)),
        "copy" => {
            copy(string(data, "query")?)?;
            Ok(json!(true))
        }
        _ => Err(invalid("Unknown operation.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_display_currency_from_cached_feeds_and_preserves_settings() {
        let directory = tempfile::tempdir().unwrap();
        let price = directory.path().join("prices.tsv");
        let loading = directory.path().join("prices.loading");
        fs::write(&price, "Test League\tdivine\tshow-empty\n").unwrap();
        let feed = json!({
            "league": "Test League",
            "overview": {
                "core": {"primary":"divine","rates":{"exalted":250,"chaos":90}},
                "items": [{"id":"omen","name":"Omen"}],
                "lines": [{"id":"omen","primaryValue":2}]
            }
        });
        for extension in [
            "json",
            "fragments.json",
            "breach.json",
            "essences.json",
            "delirium.json",
            "abyss.json",
            "expedition.json",
            "verisium.json",
        ] {
            write_json(&price.with_extension(extension), &feed).unwrap();
        }
        for category in ["Currency", "Runes", "SoulCores", "Idols"] {
            write_json(
                &market::cache_path(&price, "Test League", category, false),
                &feed,
            )
            .unwrap();
        }
        request(
            "apply_ritual",
            &json!({"price_path":price,"thresholds":["0","120","2"]}),
        )
        .unwrap();
        request(
            "apply_runeshape",
            &json!({"price_path":price,"highlight":"outline"}),
        )
        .unwrap();
        request(
            "select_currency",
            &json!({"price_path":price,"loading_path":loading,"currency":"chaos"}),
        )
        .unwrap();
        assert!(!loading.exists());
        assert_eq!(
            fs::read_to_string(price.with_extension("altar-threshold")).unwrap(),
            "0\n120\n2\n"
        );
        assert_eq!(rune_highlight(&price), "outline");
        assert_eq!(
            fs::read_to_string(&price).unwrap(),
            "Test League\tchaos\tshow-empty\nOmen\t180c\t500\t180\t2\tomen\n"
        );
    }

    #[test]
    fn updates_saved_regex_assignments_and_preserves_positions() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = Shelf::in_directory(dir.path());
        write_json(&shelf.library, &json!({"Old":"search"})).unwrap();
        write_json(
            &shelf.windows,
            &json!({"Ritual":{"enabled":true,"rows":["Old"],"position":[5,10]}}),
        )
        .unwrap();
        let state = shelf
            .update_library(
                "save_regex",
                &json!({"old":"Old","name":"New","query":"  search  "}),
            )
            .unwrap();
        assert_eq!(state["windows"]["Ritual"]["rows"], json!(["New"]));
        let stale = json!({"old":"Ritual","name":"Ritual","rows":["Old"]});
        assert!(shelf.update_windows("save_window", &stale).is_err());
        assert_eq!(shelf.library_state().unwrap()["windows"]["Ritual"]["rows"], json!(["New"]));
        assert_eq!(state["windows"]["Ritual"]["position"], json!([5, 10]));
        assert_eq!(state["library"], json!({"New":"  search  "}));
        assert!(
            shelf
                .update_library("save_regex", &json!({"name":"new","query":"duplicate"}))
                .is_err()
        );
        let state = shelf
            .update_library("delete_regex", &json!({"name":"New"}))
            .unwrap();
        assert_eq!(state["windows"]["Ritual"]["rows"], json!([]));
    }

    #[test]
    fn builder_saves_preserve_legacy_searches_and_exact_quick_regex_payloads() {
        let directory = tempfile::tempdir().unwrap();
        let shelf = Shelf::in_directory(directory.path());
        write_json(&shelf.library, &json!({"Legacy":"old|text", "Edited":"quantity"})).unwrap();
        write_json(&shelf.windows, &json!({
            "On demand":{"enabled":false,"rows":["Legacy"]},
            "Mapping":{"enabled":true,"position":[5,10],"rows":["Legacy","Edited","Missing"]}
        })).unwrap();
        let builder = json!({"page":"waystones","fields":{"picks":[]}});
        let query = r#"  "quantity|rarity"  "#;
        shelf.update_library("save_regex", &json!({
            "old":"Edited","name":"Builder","query":query,"builder":builder
        })).unwrap();

        let state = shelf.library_state().unwrap();
        assert_eq!(state["library"], json!({"Legacy":"old|text","Builder":query}));
        assert_eq!(state["builder_drafts"], json!({"Builder":builder}));
        let mapping = json!({"name":"Mapping","position":[5,10],"rows":[
            {"name":"Legacy","query":"old|text"},{"name":"Builder","query":query}
        ]});
        assert_eq!(shelf.quick_regex_panels(false).unwrap(), json!([mapping]));

        shelf.update_windows("move_window", &json!({"name":"Mapping","offset":-1})).unwrap();
        let mut pinned = mapping;
        pinned["pinned"] = json!(true);
        assert_eq!(shelf.quick_regex_panels(true).unwrap(), json!([
            pinned,
            {"name":"On demand","position":null,"pinned":false,
             "rows":[{"name":"Legacy","query":"old|text"}]}
        ]));

        let raw = fs::read_to_string(shelf.state_path()).unwrap();
        assert!(serde_json::from_str::<std::collections::BTreeMap<String, String>>(&raw).is_err(),
            "The legacy string-only format cannot represent Builder metadata");
    }

    #[cfg(windows)]
    #[test]
    fn regex_state_rejects_stale_edits_and_failed_deletes_preserve_assignments() {
        let directory = tempfile::tempdir().unwrap();
        let shelf = Shelf::in_directory(directory.path());
        write_json(&shelf.library, &json!({"Search":"original"})).unwrap();
        write_json(&shelf.windows, &json!({"Group":{"enabled":true,"rows":["Search"]}})).unwrap();
        shelf.update_library("save_regex", &json!({
            "old":"Search", "name":"Search", "query":"first", "original_query":"original"
        })).unwrap();
        assert!(shelf.update_library("save_regex", &json!({
            "old":"Search", "name":"Search", "query":"second", "original_query":"original"
        })).is_err());

        let before = shelf.library_state().unwrap();
        let path = shelf.state_path();
        let original_permissions = fs::metadata(&path).unwrap().permissions();
        let mut readonly_permissions = original_permissions.clone();
        readonly_permissions.set_readonly(true);
        fs::set_permissions(&path, readonly_permissions).unwrap();
        let result = shelf.update_library("delete_regex", &json!({"name":"Search"}));
        fs::set_permissions(&path, original_permissions).unwrap();
        assert!(result.is_err());
        assert_eq!(shelf.library_state().unwrap(), before);
        assert_eq!(before["library"]["Search"], "first");
        assert_eq!(before["windows"]["Group"]["rows"], json!(["Search"]));
    }

    #[test]
    fn quick_regex_open_request_is_scoped_to_the_overlay_session() {
        let directory = tempfile::tempdir().unwrap();
        let price = directory.path().join("prices.tsv");
        let loading = price.with_extension("42.loading");
        let result = request("open_quick_regex", &json!({"price_path":price,"loading_path":loading})).unwrap();
        assert_eq!(result, json!(true));
        assert!(loading.with_extension("quick-regex-open").is_file());
        assert!(!price.with_extension("43.quick-regex-open").exists());
    }
}
