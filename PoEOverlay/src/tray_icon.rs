use super::{DefSubclassProc, OverlayMarker, SetWindowSubclass};
use std::cell::Cell;
use std::io;
use std::ptr::null;
use std::{thread, time::Duration};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::*};

const TRAY_MESSAGE: u32 = WM_APP + 1;
const SHOW_SETTINGS: u32 = WM_APP + 2;
const TRAY_ID: u32 = 1;
const EXIT: usize = 1;
const SETTINGS: usize = 2;
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

pub struct TrayIcon {
    _window: OverlayMarker,
    state: Box<TrayState>,
}

struct TrayState {
    icon: NOTIFYICONDATAW,
    taskbar_created: u32,
    version_four: Cell<bool>,
    exit_requested: Cell<bool>,
    settings_requested: Cell<bool>,
}

impl TrayIcon {
    pub fn new() -> io::Result<Self> {
        let window = OverlayMarker::create(&activation_title()?, false, 0)?;
        let mut tooltip = [0; 128];
        for (slot, letter) in tooltip.iter_mut().zip("CompanionIO".encode_utf16()) {
            *slot = letter;
        }
        let tray = Self {
            state: Box::new(TrayState {
                icon: NOTIFYICONDATAW {
                    cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: window.0,
                    uID: TRAY_ID,
                    uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                    uCallbackMessage: TRAY_MESSAGE,
                    hIcon: load_icon()?,
                    szTip: tooltip,
                    Anonymous: NOTIFYICONDATAW_0 {
                        uVersion: NOTIFYICON_VERSION_4,
                    },
                    ..Default::default()
                },
                taskbar_created: unsafe {
                    RegisterWindowMessageW(windows_sys::core::w!("TaskbarCreated"))
                },
                version_four: Cell::new(false),
                exit_requested: Cell::new(false),
                settings_requested: Cell::new(false),
            }),
            _window: window,
        };
        let state = (&*tray.state as *const TrayState) as usize;
        if unsafe { SetWindowSubclass(tray.state.icon.hWnd, tray_message, 3, state) } == 0 {
            return Err(io::Error::other("Could not register the tray window"));
        }
        tray.state.show();
        Ok(tray)
    }

    pub fn exit_requested(&self) -> bool {
        self.state.exit_requested.get()
    }

    pub fn take_settings_request(&self) -> bool {
        self.state.settings_requested.replace(false)
    }

    pub fn activate_existing() -> io::Result<bool> {
        let title: Vec<u16> = activation_title()?.encode_utf16().chain([0]).collect();
        // The first process may have claimed the mutex just before creating its tray window.
        for _ in 0..20 {
            let window = unsafe { FindWindowW(null(), title.as_ptr()) };
            if !window.is_null() {
                let pid = crate::game_window::window_process_id(window as usize);
                unsafe {
                    AllowSetForegroundWindow(pid);
                    if PostMessageW(window, SHOW_SETTINGS, 0, 0) != 0 {
                        return Ok(true);
                    }
                }
            }
            thread::sleep(Duration::from_millis(25));
        }
        Ok(false)
    }
}

fn activation_title() -> io::Result<String> {
    let executable = std::env::current_exe()?.canonicalize()?;
    let identity = crate::market::digest(&executable.to_string_lossy(), 16);
    Ok(format!("CompanionIO tray {identity}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_launch_uses_the_existing_tray_settings_request() {
        let tray = TrayIcon::new().unwrap();
        assert!(!tray.take_settings_request());
        assert!(TrayIcon::activate_existing().unwrap());
        OverlayMarker::dispatch_messages();
        assert!(tray.take_settings_request());
        assert!(!tray.take_settings_request());
    }
}

impl TrayState {
    fn show(&self) {
        unsafe {
            if Shell_NotifyIconW(NIM_ADD, &self.icon) != 0 {
                self.version_four
                    .set(Shell_NotifyIconW(NIM_SETVERSION, &self.icon) != 0);
            } else {
                eprintln!("Could not add the CompanionIO icon to the Windows notification area.");
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.state.icon);
            RemoveWindowSubclass(self.state.icon.hWnd, Some(tray_message), 3);
            DestroyIcon(self.state.icon.hIcon);
        }
    }
}

unsafe extern "system" fn tray_message(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
    _: usize,
    state: usize,
) -> isize {
    let state = unsafe { &*(state as *const TrayState) };
    if message == state.taskbar_created && message != 0 {
        state.show();
        return 0;
    }
    if message == SHOW_SETTINGS {
        state.settings_requested.set(true);
        return 0;
    }
    if message == WM_COMMAND && lparam == 0 {
        match wparam {
            EXIT => state.exit_requested.set(true),
            SETTINGS => state.settings_requested.set(true),
            _ => return unsafe { DefSubclassProc(window, message, wparam, lparam) },
        }
        return 0;
    }
    if message == TRAY_MESSAGE {
        let event = lparam as u32 & 0xffff;
        let version_four = state.version_four.get();
        if event == WM_LBUTTONUP || (version_four && matches!(event, NIN_SELECT | NIN_KEYSELECT)) {
            state.settings_requested.set(true);
        }
        let open_menu = if version_four {
            event == WM_CONTEXTMENU
        } else {
            event == WM_RBUTTONUP
        };
        if open_menu {
            let mut position = POINT::default();
            if version_four {
                position.x = (wparam as u16 as i16).into();
                position.y = ((wparam >> 16) as u16 as i16).into();
            } else {
                unsafe { GetCursorPos(&mut position) };
            }
            show_menu(window, position);
        }
        return 0;
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn show_menu(window: HWND, position: POINT) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(
            menu,
            MF_STRING,
            SETTINGS,
            windows_sys::core::w!("Open Settings"),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            EXIT,
            windows_sys::core::w!("Exit CompanionIO"),
        );
        SetForegroundWindow(window);
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON,
            position.x,
            position.y,
            0,
            window,
            null(),
        );
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }
}

fn load_icon() -> io::Result<HICON> {
    let file = include_bytes!("../icons/icon.ico");
    // The first ICO directory entry gives the resource offset and size.
    let size = u32::from_le_bytes(file[14..18].try_into().unwrap()) as usize;
    let offset = u32::from_le_bytes(file[18..22].try_into().unwrap()) as usize;
    let resource = file
        .get(offset..offset.saturating_add(size))
        .ok_or_else(|| io::Error::other("Invalid CompanionIO icon"))?;
    // CreateIconFromResourceEx requires DWORD-aligned data.
    let (words, tail) = resource.as_chunks::<4>();
    let mut aligned: Vec<_> = words.iter().copied().map(u32::from_le_bytes).collect();
    if !tail.is_empty() {
        let mut last = [0; 4];
        last[..tail.len()].copy_from_slice(tail);
        aligned.push(u32::from_le_bytes(last));
    }
    let icon = unsafe {
        CreateIconFromResourceEx(
            aligned.as_ptr().cast(),
            size as u32,
            1,
            0x0003_0000,
            0,
            0,
            LR_DEFAULTSIZE,
        )
    };
    if icon.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(icon)
}
