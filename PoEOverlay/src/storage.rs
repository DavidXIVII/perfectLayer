use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::Path,
};

pub fn lock(path: &Path) -> io::Result<File> {
    let file = open_lock(path)?;
    file.try_lock()?;
    Ok(file)
}

pub fn lock_wait(path: &Path) -> io::Result<File> {
    let file = open_lock(path)?;
    file.lock()?;
    Ok(file)
}

fn open_lock(path: &Path) -> io::Result<File> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))
}

pub fn atomic_write(
    path: &Path,
    content: impl AsRef<[u8]>,
    time: Option<std::time::SystemTime>,
) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(content.as_ref())?;
    if let Some(time) = time {
        file.as_file().set_modified(time)?;
    }
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

pub fn read_json(path: &Path) -> io::Result<serde_json::Value> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(serde_json::Value::Null),
        Err(error) => Err(error),
    }
}

pub fn write_json(path: &Path, value: &serde_json::Value) -> io::Result<()> {
    atomic_write(path, serde_json::to_vec_pretty(value)?, None)
}

pub fn modified(path: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

pub const PRICE_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(3600);

pub fn fresh(time: Option<std::time::SystemTime>) -> bool {
    time.and_then(|time| time.elapsed().ok())
        .is_some_and(|age| age < PRICE_CACHE_TTL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn competing_writer_can_retry_after_the_first_writer_releases_the_lock() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let guard = lock(&path).unwrap();
        assert!(lock(&path).is_err());
        drop(guard);
        assert!(lock(&path).is_ok());
    }

    #[test]
    fn failed_replace_leaves_the_target_and_cleans_up_the_temporary_file() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("occupied");
        fs::create_dir(&target).unwrap();
        let existing = target.join("saved");
        fs::write(&existing, "saved data").unwrap();
        assert!(atomic_write(&target, "replacement", None).is_err());
        assert_eq!(fs::read_to_string(existing).unwrap(), "saved data");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
