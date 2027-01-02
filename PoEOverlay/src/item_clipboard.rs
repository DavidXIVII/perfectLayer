use std::{
    io,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HANDLE, HWND},
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
            GetClipboardFormatNameW, GetClipboardSequenceNumber, OpenClipboard, SetClipboardData,
        },
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    },
    UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE},
};

const TEXT: u32 = 13;
const BITMAP: u32 = 2;
const PALETTE: u32 = 9;

#[link(name = "ole32")]
unsafe extern "system" {
    fn OleDuplicateData(source: HANDLE, format: u16, flags: u32) -> HANDLE;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn DeleteObject(object: HANDLE) -> i32;
}

struct OpenClipboardGuard;

impl OpenClipboardGuard {
    fn open(owner: HWND) -> io::Result<Self> {
        let until = Instant::now() + Duration::from_millis(150);
        loop {
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Self);
            }
            if Instant::now() >= until {
                return Err(io::Error::other("Clipboard is busy. Try again."));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for OpenClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

struct Format {
    id: u32,
    handle: HANDLE,
}

impl Drop for Format {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                if matches!(self.id, BITMAP | PALETTE) {
                    DeleteObject(self.handle);
                } else {
                    GlobalFree(self.handle);
                }
            }
        }
    }
}

pub struct ClipboardBackup {
    formats: Vec<Format>,
    pub sequence: u32,
}

fn private_ole_metadata(format: u32) -> bool {
    let mut buffer = [0u16; 80];
    let len = unsafe { GetClipboardFormatNameW(format, buffer.as_mut_ptr(), buffer.len() as i32) };
    // These registered formats describe the original OLE owner, rather than copied content.
    len > 0
        && matches!(
            String::from_utf16_lossy(&buffer[..len as usize]).as_str(),
            "DataObject" | "Ole Private Data"
        )
}

impl ClipboardBackup {
    pub fn capture() -> io::Result<Self> {
        let _guard = OpenClipboardGuard::open(null_mut())?;
        let mut formats = Vec::new();
        let mut size = 0usize;
        let mut id = 0;
        loop {
            id = unsafe { EnumClipboardFormats(id) };
            if id == 0 {
                break;
            }
            if private_ole_metadata(id) {
                continue;
            }
            let original = unsafe { GetClipboardData(id) };
            if original.is_null() {
                return Err(io::Error::other(
                    "Could not back up an existing clipboard format.",
                ));
            }
            if !matches!(id, BITMAP | PALETTE) {
                let bytes = unsafe { GlobalSize(original) };
                if bytes == 0 || matches!(id, 3 | 14 | 0x80..=0x8f | 0x200..=0x3ff) {
                    return Err(io::Error::other(
                        "The clipboard contains a format that cannot be safely restored.",
                    ));
                }
                size = size.saturating_add(bytes);
                if size > 128 * 1024 * 1024 {
                    return Err(io::Error::other(
                        "The clipboard is too large to back up for an item check.",
                    ));
                }
            }
            let handle = unsafe { OleDuplicateData(original, id as u16, 0) };
            if handle.is_null() {
                return Err(io::Error::other(
                    "Could not duplicate an existing clipboard format.",
                ));
            }
            formats.push(Format { id, handle });
        }
        if formats.is_empty() && unsafe { EnumClipboardFormats(0) } != 0 {
            return Err(io::Error::other("Could not back up clipboard contents."));
        }
        Ok(Self {
            formats,
            sequence: unsafe { GetClipboardSequenceNumber() },
        })
    }

    pub fn restore(mut self, copied_sequence: u32) -> io::Result<()> {
        let window = unsafe {
            CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = (|| {
            let _guard = OpenClipboardGuard::open(window)?;
            if unsafe { GetClipboardSequenceNumber() } != copied_sequence {
                return Ok(());
            }
            if unsafe { EmptyClipboard() } == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut restored = true;
            for format in &mut self.formats {
                if unsafe { SetClipboardData(format.id, format.handle) }.is_null() {
                    restored = false;
                } else {
                    // Clipboard now owns this handle.
                    format.handle = null_mut();
                }
            }
            if restored {
                Ok(())
            } else {
                Err(io::Error::other(
                    "Could not restore every clipboard format.",
                ))
            }
        })();
        unsafe {
            DestroyWindow(window);
        }
        result
    }
}

pub fn read_text() -> io::Result<Option<String>> {
    let _guard = OpenClipboardGuard::open(null_mut())?;
    let handle = unsafe { GetClipboardData(TEXT) };
    if handle.is_null() {
        return Ok(None);
    }
    let size = unsafe { GlobalSize(handle) };
    if size == 0 || size % size_of::<u16>() != 0 || size > 128 * 1024 {
        return Err(io::Error::other("The clipboard text has an invalid size."));
    }
    let text = unsafe { GlobalLock(handle).cast::<u16>() };
    if text.is_null() {
        return Err(io::Error::last_os_error());
    }
    let units = unsafe { std::slice::from_raw_parts(text, size / size_of::<u16>()) };
    let length = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    let decoded = String::from_utf16(&units[..length]).map_err(io::Error::other);
    unsafe {
        GlobalUnlock(handle);
    }
    decoded.map(Some)
}
