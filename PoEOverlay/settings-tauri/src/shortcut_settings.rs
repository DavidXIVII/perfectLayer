use crate::shortcuts::{self, Bindings};
use std::{fs, path::Path, sync::Mutex};

fn save(path: &Path, bindings: Bindings) -> Result<Bindings, String> {
    static WRITER: Mutex<()> = Mutex::new(());
    let bindings =
        shortcuts::decode(&serde_json::to_string(&bindings).map_err(|error| error.to_string())?)?;
    let json = serde_json::to_string_pretty(&bindings).map_err(|error| error.to_string())?;
    let _guard = WRITER.lock().map_err(|error| error.to_string())?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&temporary, json)?;
        fs::rename(&temporary, path)
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(temporary);
        return Err(format!("Could not save shortcuts: {error}"));
    }
    Ok(bindings)
}

#[tauri::command]
pub async fn overlay_shortcuts(
    window: tauri::WebviewWindow,
    bindings: Option<Bindings>,
) -> Result<Bindings, String> {
    if window.label() != "main" {
        return Err("Shortcuts are available only in Settings.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let path = shortcuts::path().map_err(|error| error.to_string())?;
        match bindings {
            Some(bindings) => save(&path, bindings),
            None => Ok(shortcuts::load(Some(&path))),
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_updates_and_preserves_them_when_validation_fails() {
        let path = std::env::temp_dir().join(format!(
            "companionio-shortcuts-test-{}.json",
            std::process::id()
        ));
        let mut bindings = shortcuts::load(None);
        save(&path, bindings.clone()).unwrap();
        bindings.insert("stash".into(), "Ctrl+7".into());
        bindings.insert("ritual".into(), "Ctrl+7".into());
        save(&path, bindings.clone()).unwrap();
        let mut invalid = bindings.clone();
        invalid.insert("settings".into(), "Ctrl+7".into());
        assert!(save(&path, invalid).is_err());
        let saved = shortcuts::load(Some(&path));
        fs::remove_file(path).unwrap();
        assert_eq!(saved, bindings);
    }
}
