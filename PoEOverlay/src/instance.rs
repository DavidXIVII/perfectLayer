use std::{
    io,
    os::windows::io::{FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MessageBoxW},
    },
    core::w,
};

pub fn claim() -> io::Result<Option<OwnedHandle>> {
    claim_named(w!("Local\\CompanionIO.Overlay"))
}

fn claim_named(name: *const u16) -> io::Result<Option<OwnedHandle>> {
    let (handle, error) = unsafe {
        let handle = CreateMutexW(null(), 0, name);
        (handle, GetLastError())
    };
    if handle.is_null() {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    Ok((error != ERROR_ALREADY_EXISTS).then_some(handle))
}

pub fn show_running_notice() {
    unsafe {
        MessageBoxW(
            null_mut(),
            w!(
                "CompanionIO is already running. To switch copies, exit CompanionIO from the system tray first."
            ),
            w!("CompanionIO"),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_overlay_holds_the_session_lock_until_it_exits() {
        let name: Vec<u16> = format!("Local\\CompanionIO.Tests.{}", std::process::id())
            .encode_utf16()
            .chain([0])
            .collect();
        let first = claim_named(name.as_ptr()).unwrap().unwrap();
        assert!(claim_named(name.as_ptr()).unwrap().is_none());
        drop(first);
        assert!(claim_named(name.as_ptr()).unwrap().is_some());
    }
}
