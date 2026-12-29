use std::{io, path::PathBuf};

pub fn directory() -> io::Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .filter(|path| !path.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Local AppData is unavailable"))?;
    Ok(PathBuf::from(root).join("CompanionIO"))
}

pub fn path() -> io::Result<PathBuf> {
    Ok(directory()?.join("overlay.log"))
}
