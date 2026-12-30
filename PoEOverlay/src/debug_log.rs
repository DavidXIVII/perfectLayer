use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::sync::Once;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn append(level: &str, message: &str) {
    static WARN: Once = Once::new();
    let write = || -> io::Result<()> {
        let path = crate::overlay_log_path::path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let pid = std::process::id();
        let message = message.replace(['\r', '\n'], " ");
        file.write_all(format!("{level} unix_ms={unix_ms} pid={pid} {message}\n").as_bytes())
    };
    if let Err(error) = write() {
        WARN.call_once(|| std::eprintln!("Could not save the overlay log: {error}"));
    }
}
