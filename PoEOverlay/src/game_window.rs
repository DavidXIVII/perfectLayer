#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_both_poe2_title_and_executable() {
        assert!(is_poe2("Path of Exile 2", "PathOfExileSteam.exe"));
        assert!(is_poe2("Path of Exile 2", "PathOfExile.exe"));
        assert!(is_poe2("Path of Exile 2", "PathOfExile_x64Steam.exe"));
        assert!(!is_poe2("Path of Exile", "PathOfExile.exe"));
        assert!(!is_poe2("Path of Exile 2", "notepad.exe"));
    }
}
use std::ffi::c_void;

type Handle = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClientRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ClientRect {
    pub fn size(&self) -> (i32, i32) {
        (self.right - self.left, self.bottom - self.top)
    }

    pub fn supports_price_scans(&self) -> bool {
        self.size() == (2560, 1440)
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> Handle;
    fn GetWindowTextW(window: Handle, text: *mut u16, capacity: i32) -> i32;
    fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    fn IsIconic(window: Handle) -> i32;
    fn GetClientRect(window: Handle, rect: *mut ClientRect) -> i32;
    fn MapWindowPoints(from: Handle, to: Handle, points: *mut ClientRect, count: u32) -> i32;
    fn SetProcessDpiAwarenessContext(context: isize) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn QueryFullProcessImageNameW(
        process: Handle,
        flags: u32,
        path: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn GetLastError() -> u32;
    fn SetLastError(error: u32);
}

pub fn enable_per_monitor_dpi() -> bool {
    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2.
    unsafe { SetProcessDpiAwarenessContext(-4) != 0 }
}

pub fn foreground_process_id() -> u32 {
    window_process_id(unsafe { GetForegroundWindow() } as usize)
}

pub fn over_currency_picker(process: u32, (x, y): (i32, i32)) -> bool {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{FindWindowExW, GetWindowRect, IsWindowVisible},
    };

    let mut window = null_mut();
    loop {
        window = unsafe {
            FindWindowExW(
                null_mut(),
                window,
                null(),
                windows_sys::core::w!("Price currency"),
            )
        };
        if window.is_null() {
            return false;
        }
        if window_process_id(window as usize) == process && unsafe { IsWindowVisible(window) } != 0
        {
            let mut bounds = RECT::default();
            return (unsafe { GetWindowRect(window, &mut bounds) } != 0)
                && (bounds.left..bounds.right).contains(&x)
                && (bounds.top..bounds.bottom).contains(&y);
        }
    }
}

pub fn window_process_id(window: usize) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window as Handle, &mut pid) };
    pid
}

pub fn focus_settings_window(process_id: u32) -> bool {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
    };
    let mut window = null_mut();
    loop {
        window = unsafe {
            FindWindowExW(
                null_mut(),
                window,
                null(),
                windows_sys::core::w!("CompanionIO Settings"),
            )
        };
        if window.is_null() {
            return false;
        }
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(window, &mut owner) };
        if owner == process_id {
            unsafe {
                if IsIconic(window) != 0 {
                    ShowWindowAsync(window, SW_RESTORE);
                }
                return IsWindowVisible(window) != 0
                    && IsIconic(window) == 0
                    && SetForegroundWindow(window) != 0;
            }
        }
    }
}

fn is_poe2(title: &str, executable: &str) -> bool {
    title == "Path of Exile 2"
        && [
            "PathOfExile.exe",
            "PathOfExileSteam.exe",
            "PathOfExile_x64.exe",
            "PathOfExile_x64Steam.exe",
        ]
        .iter()
        .any(|name| executable.eq_ignore_ascii_case(name))
}

pub fn active_poe2_window() -> Option<(usize, ClientRect)> {
    // Win32 writes only to the supplied buffers. Close the process handle after querying it.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() || IsIconic(window) != 0 {
            return None;
        }

        let mut title = [0; 32];
        let title_len = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        if title_len <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&title[..title_len as usize]);
        if title != "Path of Exile 2" {
            return None;
        }

        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        // PROCESS_QUERY_LIMITED_INFORMATION.
        let process = OpenProcess(0x1000, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut path = [0; 32_768];
        let mut length = path.len() as u32;
        let queried = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
        CloseHandle(process);
        if queried == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&path[..length as usize]);
        let executable = path.rsplit('\\').next()?;
        if !is_poe2(&title, executable) {
            return None;
        }

        let mut rect = ClientRect::default();
        if GetClientRect(window, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 {
            return None;
        }
        SetLastError(0);
        let mapped = MapWindowPoints(window, std::ptr::null_mut(), &mut rect, 2);
        if (mapped == 0 && GetLastError() != 0) || GetForegroundWindow() != window {
            return None;
        }
        Some((window as usize, rect))
    }
}
