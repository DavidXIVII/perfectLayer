use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    process::Command,
    sync::Mutex,
    time::Duration,
};

const INSTALLER: &str = "CompanionIO-Setup.exe";
const MAX_INSTALLER_BYTES: u64 = 1024 * 1024 * 1024;
static UPGRADE: Mutex<Upgrade> = Mutex::new(Upgrade::Idle);

enum Upgrade {
    Idle,
    Ready {
        version: String,
        size: u64,
        digest: String,
    },
    Started,
}

fn version_core(version: &str) -> Option<[u64; 3]> {
    let parts: [&str; 3] = version.split('.').collect::<Vec<_>>().try_into().ok()?;
    let [major, minor, patch] = parts.map(str::parse::<u64>);
    if parts.iter().any(|part| {
        !part.bytes().all(|byte| byte.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0'))
    }) {
        return None;
    }
    Some([major.ok()?, minor.ok()?, patch.ok()?])
}

fn newer_stable<'a>(release: &'a Value, installed: &str) -> io::Result<Option<&'a str>> {
    let tag = release["tag_name"]
        .as_str()
        .and_then(|tag| tag.strip_prefix('v'))
        .ok_or_else(|| io::Error::other("Missing Stable release version."))?;
    let latest =
        version_core(tag).ok_or_else(|| io::Error::other("Invalid Stable release version."))?;
    let (core, suffix) = installed
        .find(['-', '+'])
        .map_or((installed, ""), |index| installed.split_at(index));
    let current =
        version_core(core).ok_or_else(|| io::Error::other("Invalid CompanionIO version."))?;
    if release["draft"].as_bool() != Some(false) || release["prerelease"].as_bool() != Some(false) {
        return Err(io::Error::other("Stable release metadata was unavailable."));
    }
    if latest < current || (latest == current && !suffix.starts_with('-')) {
        return Ok(None);
    }
    let has_asset = |name| {
        release["assets"].as_array().is_some_and(|assets| {
            assets
                .iter()
                .any(|asset| asset["name"].as_str() == Some(name))
        })
    };
    if !has_asset("CompanionIO-Setup.exe") || !has_asset("CompanionIO.exe") {
        return Err(io::Error::other(
            "Stable release downloads were unavailable.",
        ));
    }
    Ok(Some(tag))
}

fn latest_release() -> io::Result<Value> {
    let bytes = crate::market::fetch(
        "https://api.github.com/repos/DavidXIVII/perfectLayer/releases/latest",
        &[],
        5,
        256 * 1024,
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub(crate) fn installed_copy() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};

    let key: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CompanionIO"
        .encode_utf16()
        .chain([0])
        .collect();
    let read = |name: &str| {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut buffer = vec![0u16; 32_768];
        let mut bytes = (buffer.len() * 2) as u32;
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        (result == 0 && bytes >= 2)
            .then(|| String::from_utf16_lossy(&buffer[..bytes as usize / 2 - 1]))
    };
    let Some((directory, binary)) = read("InstallLocation").zip(read("MainBinaryName")) else {
        return false;
    };
    let directory = PathBuf::from(directory.trim_matches('"'));
    if !directory.is_absolute()
        || std::path::Path::new(&binary)
            .file_name()
            .and_then(|name| name.to_str())
            != Some(binary.as_str())
    {
        return false;
    }
    let executable = std::env::current_exe().and_then(fs::canonicalize).ok();
    executable.is_some() && executable == directory.join(binary).canonicalize().ok()
}

fn installer_path(version: &str) -> io::Result<PathBuf> {
    Ok(crate::overlay_log_path::directory()?
        .with_file_name("CompanionIO-Updates")
        .join(format!("CompanionIO-{version}-Setup.exe")))
}

pub fn check(installed: &str) -> io::Result<Value> {
    let can_upgrade = installed_copy();
    if can_upgrade && version_core(installed).is_some() {
        // Setup may still have the file locked while the upgraded app opens.
        let _ = fs::remove_file(installer_path(installed)?);
    }
    let release = latest_release()?;
    let version = newer_stable(&release, installed)?;
    crate::debug_log::append(
        "DEBUG",
        &format!(
            "Stable update check: running={installed} available={version:?} installed_copy={can_upgrade}"
        ),
    );
    Ok(json!({
        "version": version,
        "can_upgrade": can_upgrade,
    }))
}

fn download_url(version: &str, asset: &str) -> String {
    format!("https://github.com/DavidXIVII/perfectLayer/releases/download/v{version}/{asset}")
}

fn copy_verified(
    mut source: impl Read,
    mut target: impl Write,
    size: u64,
    digest: &str,
) -> io::Result<()> {
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut remaining = size;
    loop {
        let count = source.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        remaining = remaining
            .checked_sub(count as u64)
            .ok_or_else(|| io::Error::other("The installer exceeded its published size."))?;
        hash.update(&buffer[..count]);
        target.write_all(&buffer[..count])?;
    }
    if remaining != 0 || crate::market::hex(&hash.finalize()) != digest {
        return Err(io::Error::other(
            "The installer did not match its published checksum.",
        ));
    }
    Ok(())
}

pub fn prepare_upgrade(installed: &str, version: &str) -> io::Result<()> {
    let mut upgrade = UPGRADE
        .try_lock()
        .map_err(|_| io::Error::other("An upgrade is already downloading."))?;
    if !installed_copy() {
        return Err(io::Error::other(
            "Automatic upgrades are available for installed copies.",
        ));
    }
    match &*upgrade {
        Upgrade::Started => return Err(io::Error::other("Setup has already started.")),
        Upgrade::Ready { version: ready, .. } if ready == version => return Ok(()),
        _ => {}
    }
    let release = latest_release()?;
    if newer_stable(&release, installed)? != Some(version) {
        return Err(io::Error::other(
            "The available version changed. Check for updates again.",
        ));
    }
    let installer = release["assets"]
        .as_array()
        .and_then(|assets| {
            assets
                .iter()
                .find(|asset| asset["name"].as_str() == Some(INSTALLER))
        })
        .ok_or_else(|| io::Error::other("The Stable installer is unavailable."))?;
    let size = installer["size"]
        .as_u64()
        .filter(|size| (1..=MAX_INSTALLER_BYTES).contains(size))
        .ok_or_else(|| io::Error::other("Invalid installer size."))?;
    let digest = installer["digest"]
        .as_str()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|digest| digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| io::Error::other("The installer has no valid published checksum."))?;
    crate::debug_log::append(
        "INFO",
        &format!("Downloading Stable installer v{version} ({size} bytes)."),
    );
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent("CompanionIO")
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5
                && matches!(
                    attempt.url().host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.error("Unexpected installer download redirect.")
            }
        }))
        .build()
        .map_err(io::Error::other)?;
    let response = client
        .get(download_url(version, INSTALLER))
        .send()
        .map_err(|error| io::Error::other(error.without_url()))?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(io::Error::other(format!(
            "Installer download returned HTTP {}.",
            response.status()
        )));
    }
    let path = installer_path(version)?;
    let directory = path.parent().expect("installer path has a directory");
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    let digest = digest.to_ascii_lowercase();
    copy_verified(response, &mut file, size, &digest)?;
    file.as_file().sync_all()?;
    drop(file.persist(&path)?);
    *upgrade = Upgrade::Ready {
        version: version.to_owned(),
        size,
        digest,
    };
    crate::debug_log::append(
        "INFO",
        &format!("Verified the installer for v{version}; awaiting approval."),
    );
    Ok(())
}

pub fn install_upgrade(version: &str) -> io::Result<()> {
    let mut upgrade = UPGRADE
        .try_lock()
        .map_err(|_| io::Error::other("An upgrade is busy."))?;
    let Upgrade::Ready {
        version: ready,
        size,
        digest,
    } = &*upgrade
    else {
        return Err(io::Error::other(
            "Download and verify an update before installing.",
        ));
    };
    if ready != version || !installed_copy() {
        return Err(io::Error::other(
            "This copy has no matching update ready to install.",
        ));
    }
    let path = installer_path(version)?;
    let result = (|| {
        let mut installer = fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(&path)?;
        copy_verified(&mut installer, io::sink(), *size, digest)?;
        Command::new(&path).args(["/P", "/UPDATE", "/R"]).spawn()
    })();
    if let Err(error) = result {
        *upgrade = Upgrade::Idle;
        let _ = fs::remove_file(path);
        return Err(error);
    }
    *upgrade = Upgrade::Started;
    crate::debug_log::append(
        "INFO",
        &format!("Started Setup for v{version} after approval."),
    );
    Ok(())
}

pub fn open_portable_download(version: &str) -> io::Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    version_core(version).ok_or_else(|| io::Error::other("Invalid Stable release version."))?;
    let url: Vec<u16> = download_url(version, "CompanionIO.exe")
        .encode_utf16()
        .chain([0])
        .collect();
    let opened = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if opened as isize <= 32 {
        return Err(io::Error::other(
            "Windows could not open the download link.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn update_checks_use_numeric_stable_versions_and_never_offer_a_downgrade() {
        let mut release = json!({
            "tag_name": "v0.4.10", "draft": false, "prerelease": false,
            "assets": [{"name": "CompanionIO-Setup.exe"}, {"name": "CompanionIO.exe"}]
        });
        assert_eq!(newer_stable(&release, "0.4.9").unwrap(), Some("0.4.10"));
        assert_eq!(
            newer_stable(&release, "0.4.10-dev+g123").unwrap(),
            Some("0.4.10")
        );
        assert_eq!(newer_stable(&release, "0.4.10+custom").unwrap(), None);
        assert_eq!(newer_stable(&release, "0.5.0-dev+g123").unwrap(), None);
        release["prerelease"] = json!(true);
        assert!(newer_stable(&release, "0.4.9").is_err());
        release["prerelease"] = json!(false);
        release["assets"] = json!([{"name": "CompanionIO.exe"}]);
        assert!(newer_stable(&release, "0.4.9").is_err());
    }

    #[test]
    fn installer_stream_requires_matching_size_and_digest() {
        let bytes = b"installer";
        let digest = crate::market::hex(&Sha256::digest(bytes));
        let mut output = Vec::new();
        copy_verified(&bytes[..], &mut output, bytes.len() as u64, &digest).unwrap();
        assert_eq!(output, bytes);
        assert!(copy_verified(&bytes[..], io::sink(), 1, &digest).is_err());
        assert!(copy_verified(&bytes[..], io::sink(), 10, &digest).is_err());
        assert!(copy_verified(&b"corrupted"[..], io::sink(), bytes.len() as u64, &digest).is_err());
    }
}
