use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::sync::Once;

pub fn append(level: &str, message: &str) {
    static WARN: Once = Once::new();
    let write = || -> io::Result<()> {
        let path = crate::overlay_log_path::path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        file.write_all(format!("{level} {message}\n").as_bytes())
    };
    if let Err(error) = write() {
        WARN.call_once(|| std::eprintln!("Could not save the overlay log: {error}"));
    }
}
