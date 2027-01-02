use std::{collections::BTreeMap, fs, path::Path};

const DEFAULTS: &str = include_str!("../settings-tauri/ui/shortcut-defaults.json");
pub const PRICE_ACTIONS: [&str; 3] = ["stash", "runeshape", "ritual"];
const EXCLUSIVE: [&str; 6] = [
    "settings",
    "tooltip",
    "quickRegex",
    "lootFilter",
    "itemCheck",
    "itemAdvanced",
];

pub type Bindings = BTreeMap<String, String>;

pub fn path() -> std::io::Result<std::path::PathBuf> {
    Ok(crate::overlay_log_path::directory()?.join("shortcuts.json"))
}

pub fn decode(data: &str) -> Result<Bindings, String> {
    let mut bindings: Bindings = serde_json::from_str(data).map_err(|error| error.to_string())?;
    if let Some(keys) = bindings.remove("scan") {
        for action in PRICE_ACTIONS {
            bindings
                .entry(action.into())
                .or_insert_with(|| keys.clone());
        }
    }
    if !bindings.contains_key("lootFilter") {
        let keys = std::iter::once('F')
            .chain('A'..='Z')
            .map(|key| format!("Ctrl+Shift+{key}"))
            .find(|candidate| !bindings.values().any(|saved| saved == candidate))
            .ok_or("Choose a shortcut for the loot filter editor.")?;
        bindings.insert("lootFilter".into(), keys);
    }
    for (action, preferred) in [("itemCheck", "Ctrl+Q"), ("itemAdvanced", "Ctrl+Alt+Q")] {
        if !bindings.contains_key(action) {
            let keys = std::iter::once(preferred.to_owned())
                .chain(
                    ["Ctrl+", "Ctrl+Alt+", "Ctrl+Shift+"]
                        .into_iter()
                        .flat_map(|prefix| {
                            "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
                                .chars()
                                .map(move |key| format!("{prefix}{key}"))
                        }),
                )
                .find(|candidate| !bindings.values().any(|saved| saved == candidate))
                .ok_or("Choose a shortcut for item checks.")?;
            bindings.insert(action.into(), keys);
        }
    }
    if bindings.len() != PRICE_ACTIONS.len() + EXCLUSIVE.len()
        || PRICE_ACTIONS
            .iter()
            .chain(&EXCLUSIVE)
            .any(|action| bindings.get(*action).and_then(|keys| chord(keys)).is_none())
    {
        return Err(
            "Choose Ctrl, Ctrl+Shift, or Ctrl+Alt with a letter, number, or Space for each shortcut.".into(),
        );
    }
    let mut used: std::collections::BTreeSet<_> = PRICE_ACTIONS
        .iter()
        .map(|action| &bindings[*action])
        .collect();
    if EXCLUSIVE
        .iter()
        .any(|action| !used.insert(&bindings[*action]))
    {
        return Err("Only the Stash, Runeshaping, and Ritual toggles can share shortcuts.".into());
    }
    Ok(bindings)
}

pub fn chord(keys: &str) -> Option<(u8, bool, bool)> {
    let key = keys.strip_prefix("Ctrl+")?;
    let (key, shift) = key
        .strip_prefix("Shift+")
        .map_or((key, false), |key| (key, true));
    let (key, alt) = if shift {
        (key, false)
    } else {
        key.strip_prefix("Alt+")
            .map_or((key, false), |key| (key, true))
    };
    match key.as_bytes() {
        b"Space" => Some((b' ', shift, alt)),
        [byte] if byte.is_ascii_uppercase() || byte.is_ascii_digit() => Some((*byte, shift, alt)),
        _ => None,
    }
}

pub fn load(path: Option<&Path>) -> Bindings {
    path.and_then(|path| fs::read_to_string(path).ok())
        .and_then(|data| decode(&data).ok())
        .unwrap_or_else(|| decode(DEFAULTS).expect("valid default shortcuts"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_a_saved_shared_scan_key_when_splitting_price_actions() {
        let legacy = r#"{"settings":"Ctrl+C","scan":"Ctrl+7","tooltip":"Ctrl+Shift+Z","quickRegex":"Ctrl+Shift+R"}"#;
        let bindings = decode(legacy).unwrap();
        assert_eq!(bindings["settings"], "Ctrl+C");
        for action in ["stash", "runeshape", "ritual"] {
            assert_eq!(bindings.get(action).map(String::as_str), Some("Ctrl+7"));
        }
    }

    #[test]
    fn accepts_custom_chords_and_rejects_duplicate_or_invalid_bindings() {
        assert_eq!(
            chord(&decode(DEFAULTS).unwrap()["tooltip"]),
            Some((b'Z', true, false))
        );
        assert_eq!(
            chord(&decode(DEFAULTS).unwrap()["settings"]),
            Some((b' ', true, false))
        );
        let custom = DEFAULTS.replace("Ctrl+Shift+Space", "Ctrl+Shift+8");
        assert_eq!(
            chord(&decode(&custom).unwrap()["settings"]),
            Some((b'8', true, false))
        );
        assert!(decode(&DEFAULTS.replace("Ctrl+Shift+Space", "Ctrl+Z")).is_err());
        assert!(decode(&DEFAULTS.replace("Ctrl+Shift+Space", "Alt+C")).is_err());
    }

    #[test]
    fn adds_item_check_shortcuts_without_conflicting_with_saved_bindings() {
        let legacy = r#"{"settings":"Ctrl+Shift+Space","stash":"Ctrl+Z","runeshape":"Ctrl+Z","ritual":"Ctrl+Z","tooltip":"Ctrl+Shift+Z","quickRegex":"Ctrl+Shift+R","lootFilter":"Ctrl+Shift+F"}"#;
        let bindings = decode(legacy).unwrap();
        assert_eq!(bindings["itemCheck"], "Ctrl+Q");
        assert_eq!(bindings["itemAdvanced"], "Ctrl+Alt+Q");

        let with_conflicts = legacy
            .replace("\"tooltip\":\"Ctrl+Shift+Z\"", "\"tooltip\":\"Ctrl+Q\"")
            .replace(
                "\"quickRegex\":\"Ctrl+Shift+R\"",
                "\"quickRegex\":\"Ctrl+Alt+Q\"",
            );
        let migrated = decode(&with_conflicts).unwrap();
        assert_ne!(migrated["itemCheck"], "Ctrl+Q");
        assert_ne!(migrated["itemAdvanced"], "Ctrl+Alt+Q");
    }
}
