use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tauri::Manager;

const LIMIT: u64 = 8 * 1024 * 1024;
static EDIT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn imported_sound_uses_a_unique_filename_in_the_filter_folder() {
    let dir = tempfile::tempdir().unwrap();
    let payload = json!({ "bytes": [73, 68, 51, 4] });
    let first = edit(dir.path(), "load_sound", &payload).unwrap();
    let second = edit(dir.path(), "load_sound", &payload).unwrap();
    assert_ne!(first, second);
    let name = first.as_str().unwrap();
    assert!(name.ends_with(".mp3"));
    assert_eq!(fs::read(dir.path().join(name)).unwrap(), b"ID3\x04");
    assert!(edit(dir.path(), "load_sound", &json!({ "bytes": [0, 1, 2, 3] })).is_err());
}

pub fn open(app: &tauri::App) -> tauri::Result<()> {
    let version = json!(app.package_info().version.to_string());
    tauri::WebviewWindowBuilder::new(
        app,
        "loot-filter",
        tauri::WebviewUrl::App("loot-filter.html".into()),
    )
    .title("CompanionIO Loot Filter")
    .initialization_script(format!("window.__OVERLAY_VERSION__ = {version};"))
    .inner_size(1000., 730.)
    .min_inner_size(670., 470.)
    .center()
    .always_on_top(true)
    .skip_taskbar(true)
    .build()?;
    Ok(())
}

pub fn return_to_game() {
    if let Some(handle) = std::env::args()
        .nth(5)
        .and_then(|value| value.parse::<usize>().ok())
    {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(handle as _);
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Filter exceeds 8 MiB.".into());
    }
    String::from_utf8(bytes).map_err(|_| "This filter needs to be saved as UTF-8.".into())
}

fn filter_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    if name.contains(['/', '\\', ':']) || !name.to_ascii_lowercase().ends_with(".filter") {
        return Err("Choose a local .filter file.".into());
    }
    let path = dir.join(name);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.is_file() => Err("Choose a regular local filter file.".into()),
        Ok(_) => Ok(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path),
        Err(error) => Err(error.to_string()),
    }
}

fn stage(path: &Path, text: &str) -> Result<tempfile::NamedTempFile, String> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())
        .map_err(|error| error.to_string())?;
    file.write_all(text.as_bytes())
        .and_then(|_| file.as_file().sync_all())
        .map_err(|error| error.to_string())?;
    Ok(file)
}

fn write(path: &Path, text: &str, replace: bool) -> Result<(), String> {
    let file = stage(path, text)?;
    if replace {
        file.persist(path)
    } else {
        file.persist_noclobber(path)
    }
    .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn loot_filter(
    window: tauri::WebviewWindow,
    action: String,
    payload: Value,
) -> Result<Value, String> {
    if window.label() != "loot-filter" {
        return Err("Open the loot filter editor first.".into());
    }
    let dir = window
        .app_handle()
        .path()
        .document_dir()
        .map_err(|error| error.to_string())?
        .join("My Games")
        .join("Path of Exile 2");
    tauri::async_runtime::spawn_blocking(move || edit(&dir, &action, &payload))
        .await
        .map_err(|error| error.to_string())?
}

fn online_source(dir: &Path, id: &str) -> Result<(String, String), String> {
    let cache = dir.join("OnlineFilters");
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        || !fs::symlink_metadata(&cache).is_ok_and(|metadata| metadata.is_dir())
    {
        return Err("Choose a cached PoE 2 filter.".into());
    }
    let path = cache.join(id);
    if !fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
        return Err("The cached filter is unavailable.".into());
    }
    let text = read(&path)?;
    let mut lines = text.lines();
    if lines.next().map(|line| line.trim_start_matches('\u{feff}')) != Some("#Online Item Filter") {
        return Err("Unrecognized online filter.".into());
    }
    let headers: Vec<_> = lines.take(10).collect();
    if !headers.contains(&"#realm:poe2") {
        return Err("This cached filter is for a different game.".into());
    }
    let title = headers
        .iter()
        .find_map(|line| line.strip_prefix("#name:"))
        .unwrap_or(id)
        .to_owned();
    Ok((title, text))
}

fn edit(dir: &Path, action: &str, payload: &Value) -> Result<Value, String> {
    let _guard = EDIT_LOCK
        .lock()
        .map_err(|_| "Could not lock the filter editor.")?;
    if action == "list" {
        let mut files: Vec<_> = fs::read_dir(dir)
            .map_err(|error| format!("{}: {error}", dir.display()))?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.to_ascii_lowercase().ends_with(".filter"))
            .collect();
        files.sort_by_key(|name| name.to_ascii_lowercase());
        let config = read(&dir.join("poe2_production_Config.ini")).unwrap_or_default();
        let selected = config
            .lines()
            .find_map(|line| line.trim().strip_prefix("item_filter="));
        let online: Vec<_> = fs::read_dir(dir.join("OnlineFilters"))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter_map(|id| {
                online_source(dir, &id)
                    .ok()
                    .map(|(title, _)| json!({"id": id, "title": title}))
            })
            .collect();
        return Ok(
            json!({"files": files, "online": online, "selected": selected, "directory": dir}),
        );
    }
    if action == "import" {
        return save_copy(dir, payload);
    }
    if action == "load_sound" {
        let bytes = payload["bytes"]
            .as_array()
            .filter(|bytes| (4..=2 * 1024 * 1024).contains(&bytes.len()))
            .ok_or("Choose an MP3 up to 2 MiB.")?;
        let bytes: Vec<u8> = bytes
            .iter()
            .map(|byte| byte.as_u64().and_then(|byte| u8::try_from(byte).ok()))
            .collect::<Option<_>>()
            .ok_or("Invalid sound data.")?;
        if !bytes.starts_with(b"ID3") && !(bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0) {
            return Err("Choose a supported MP3 file.".into());
        }
        let mut sound = tempfile::Builder::new()
            .prefix("CompanionIO-alert-")
            .suffix(".mp3")
            .tempfile_in(dir)
            .map_err(|error| error.to_string())?;
        sound
            .write_all(&bytes)
            .and_then(|_| sound.as_file().sync_all())
            .map_err(|error| error.to_string())?;
        let name = sound
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Could not name the sound file.")?
            .to_owned();
        sound.keep().map_err(|error| error.to_string())?;
        return Ok(Value::String(name));
    }
    let name = payload["name"].as_str().ok_or("Choose a filter.")?;
    if let Some(id) = name.strip_prefix("online:") {
        let (_, source) = online_source(dir, id)?;
        return match action {
            "read" => Ok(Value::String(source)),
            "copy" if payload["original"].as_str() == Some(source.as_str()) => {
                save_copy(dir, payload)
            }
            "copy" => {
                Err("The followed filter changed on disk. Reload it before saving a copy.".into())
            }
            _ => Err("Save followed filters as a local copy.".into()),
        };
    }
    let source = filter_path(dir, name)?;
    if action == "read" {
        return read(&source).map(Value::String);
    }
    let current = read(&source)?;
    if payload["original"].as_str() != Some(current.as_str()) {
        return Err("The filter changed on disk. Reload it before saving or restoring.".into());
    }
    let backup = source.with_extension("filter.companionio-backup");
    match action {
        "copy" => save_copy(dir, payload),
        "apply" => {
            let draft = draft(payload)?;
            if fs::symlink_metadata(&backup)
                .is_ok_and(|entry| !entry.is_file() || entry.permissions().readonly())
            {
                return Err("The filter backup cannot be replaced.".into());
            }
            let previous = stage(&backup, &current)?;
            let replacement = stage(&source, draft)?;
            if read(&source)? != current {
                return Err("The filter changed during save. Reload it before editing.".into());
            }
            replacement
                .persist(&source)
                .map_err(|error| error.to_string())?;
            if let Err(error) = previous.persist(&backup) {
                let (_, recovery) = error
                    .file
                    .keep()
                    .map_err(|error| format!("Filter published, but backup failed: {error}"))?;
                return Err(format!(
                    "Filter published. Previous version saved at {}",
                    recovery.display()
                ));
            }
            Ok(Value::Null)
        }
        "restore" => {
            if !fs::symlink_metadata(&backup).is_ok_and(|entry| entry.is_file()) {
                return Err("No backup is available for this filter.".into());
            }
            let previous = read(&backup)?;
            if read(&source)? != current {
                return Err("The filter changed during restore. Reload it before editing.".into());
            }
            write(&source, &previous, true)?;
            Ok(Value::String(previous))
        }
        _ => Err("Unknown filter operation.".into()),
    }
}

fn draft(payload: &Value) -> Result<&str, String> {
    payload["draft"]
        .as_str()
        .filter(|text| text.len() as u64 <= LIMIT && !text.contains('\0'))
        .ok_or_else(|| "The edited filter is invalid or exceeds 8 MiB.".into())
}

fn save_copy(dir: &Path, payload: &Value) -> Result<Value, String> {
    let name = payload["target"].as_str().ok_or("Give the copy a name.")?;
    write(&filter_path(dir, name)?, draft(payload)?, false)?;
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_poe2_filter_only_saves_to_a_new_local_copy() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("OnlineFilters");
        fs::create_dir(&cache).unwrap();
        let original = "#Online Item Filter\n#name:Test\n#realm:poe2\nShow\n";
        fs::write(cache.join("abc"), original).unwrap();
        let args = json!({"name":"online:abc", "original":original, "draft":"Hide\n", "target":"copy.filter"});
        assert!(edit(dir.path(), "apply", &args).is_err());
        edit(dir.path(), "copy", &args).unwrap();
        assert!(edit(dir.path(), "copy", &args).is_err());
        assert_eq!(fs::read_to_string(cache.join("abc")).unwrap(), original);
        assert_eq!(
            fs::read_to_string(dir.path().join("copy.filter")).unwrap(),
            "Hide\n"
        );
    }

    #[test]
    fn stale_save_preserves_the_applied_filter_and_backup() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("local.filter"), "Show\r\n").unwrap();
        let draft = json!({"name":"local.filter", "original":"Show\r\n", "draft":"Hide\r\n"});
        edit(dir.path(), "apply", &draft).unwrap();
        assert_eq!(
            edit(dir.path(), "apply", &draft).unwrap_err(),
            "The filter changed on disk. Reload it before saving or restoring."
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("local.filter")).unwrap(),
            "Hide\r\n"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("local.filter.companionio-backup")).unwrap(),
            "Show\r\n"
        );
    }

    #[test]
    fn failed_publish_keeps_the_last_backup() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("local.filter");
        let backup = source.with_extension("filter.companionio-backup");
        fs::write(&source, "Show").unwrap();
        fs::write(&backup, "Earlier").unwrap();
        let _reader = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&source)
            .unwrap();
        let payload = json!({"name":"local.filter","original":"Show","draft":"Hide"});
        assert!(edit(dir.path(), "apply", &payload).is_err());
        assert_eq!(fs::read_to_string(backup).unwrap(), "Earlier");
        assert_eq!(fs::read_to_string(source).unwrap(), "Show");
    }

    #[test]
    fn restore_writes_the_original_bytes_to_disk() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("local.filter");
        fs::write(&source, "Show\r\n").unwrap();
        let draft = json!({"name":"local.filter", "original":"Show\r\n", "draft":"Hide\r\n"});
        edit(dir.path(), "apply", &draft).unwrap();
        assert_eq!(
            edit(
                dir.path(),
                "restore",
                &json!({"name":"local.filter", "original":"Hide\r\n"})
            )
            .unwrap(),
            "Show\r\n"
        );
        assert_eq!(fs::read_to_string(source).unwrap(), "Show\r\n");
    }

    #[test]
    fn filter_names_cannot_refer_to_a_parent_directory() {
        let dir = tempfile::tempdir().unwrap();
        assert!(filter_path(dir.path(), "../local.filter").is_err());
    }
}
