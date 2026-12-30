use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

const MAX_BYTES: u64 = 64 * 1024;

#[tauri::command]
pub fn copy_log_directory(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Debug logs are available only in Settings.".into());
    }
    let directory = crate::overlay_log_path::directory().map_err(|error| error.to_string())?;
    crate::settings_bridge::copy(&directory.to_string_lossy()).map_err(|error| error.to_string())
}

fn recent_log(mut reader: impl Read + Seek) -> io::Result<String> {
    let length = reader.seek(SeekFrom::End(0))?;
    let start = length.saturating_sub(MAX_BYTES);
    reader.seek(SeekFrom::Start(start.saturating_sub(1)))?;
    let mut bytes = Vec::new();
    reader
        .take(length - start + u64::from(start > 0))
        .read_to_end(&mut bytes)?;
    let first = if start == 0 {
        0
    } else {
        bytes
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(bytes.len(), |index| index + 1)
    };
    Ok(String::from_utf8_lossy(&bytes[first..]).into_owned())
}

#[tauri::command]
pub async fn read_debug_log(window: tauri::WebviewWindow) -> Result<String, String> {
    if window.label() != "main" {
        return Err("Debug logs are available only in Settings.".into());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let path = crate::overlay_log_path::path().map_err(|error| error.to_string())?;
        match File::open(path) {
            Ok(file) => recent_log(file).map_err(|error| error.to_string()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(error.to_string()),
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn recent_log_keeps_complete_lines_within_the_read_limit() {
        let mut log = "a".repeat(MAX_BYTES as usize);
        log.push_str("\nINFO Scanned rewards\n");
        assert_eq!(
            recent_log(Cursor::new(log)).unwrap(),
            "INFO Scanned rewards\n"
        );
        let log = format!("old\n{}", "new\n".repeat(MAX_BYTES as usize / 4));
        assert_eq!(
            recent_log(Cursor::new(log)).unwrap().len(),
            MAX_BYTES as usize
        );
        assert_eq!(
            recent_log(Cursor::new("INFO Started\n")).unwrap(),
            "INFO Started\n"
        );
    }
}
