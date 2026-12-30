use std::{io, path::PathBuf, sync::OnceLock};

fn local_data() -> io::Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .filter(|path| !path.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Local AppData is unavailable"))?;
    Ok(PathBuf::from(root))
}

pub fn is_portable() -> bool {
    static PORTABLE: OnceLock<bool> = OnceLock::new();
    *PORTABLE.get_or_init(|| !crate::release_update::installed_copy())
}

pub fn directory() -> io::Result<PathBuf> {
    Ok(local_data()?.join(if is_portable() {
        "CompanionIO-Portable"
    } else {
        "CompanionIO"
    }))
}

pub fn regex_directory() -> io::Result<PathBuf> {
    if is_portable() {
        Ok(directory()?.join("Regex"))
    } else {
        Ok(local_data()?.join("PoEOverlay"))
    }
}

pub fn path() -> io::Result<PathBuf> {
    Ok(directory()?.join("overlay.log"))
}
