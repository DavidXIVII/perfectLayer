use std::ffi::c_void;
use std::io;
use std::ptr::null_mut;

#[path = "tray_icon.rs"]
mod tray_icon;
pub use tray_icon::TrayIcon;

type Handle = *mut c_void;

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Paint {
    dc: Handle,
    erase: i32,
    rect: Rect,
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Message {
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    x: i32,
    y: i32,
    private: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Handle;
    fn SetLayeredWindowAttributes(window: Handle, key: u32, alpha: u8, flags: u32) -> i32;
    fn SetWindowPos(
        window: Handle,
        after: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: u32,
    ) -> i32;
    fn IsWindowVisible(window: Handle) -> i32;
    fn UpdateWindow(window: Handle) -> i32;
    fn DestroyWindow(window: Handle) -> i32;
    fn PeekMessageW(message: *mut Message, window: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn SetWindowTextW(window: Handle, text: *const u16) -> i32;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn WindowFromPoint(point: Point) -> Handle;
    fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    fn BeginPaint(window: Handle, paint: *mut Paint) -> Handle;
    fn EndPaint(window: Handle, paint: *const Paint) -> i32;
    fn GetClientRect(window: Handle, rect: *mut Rect) -> i32;
    fn GetDpiForWindow(window: Handle) -> u32;
    fn SystemParametersInfoW(action: u32, parameter: u32, value: *mut c_void, flags: u32) -> i32;
    fn GetWindowTextW(window: Handle, text: *mut u16, capacity: i32) -> i32;
    fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
    fn DrawTextW(dc: Handle, text: *const u16, length: i32, rect: *mut Rect, format: u32) -> i32;
    fn InvalidateRect(window: Handle, rect: *const Rect, erase: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn CreateRoundRectRgn(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> Handle;
    fn FrameRgn(dc: Handle, region: Handle, brush: Handle, width: i32, height: i32) -> i32;
    fn FillRgn(dc: Handle, region: Handle, brush: Handle) -> i32;
    fn SetStretchBltMode(dc: *mut c_void, mode: i32) -> i32;
    fn StretchDIBits(
        dc: Handle,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        source_x: i32,
        source_y: i32,
        source_width: i32,
        source_height: i32,
        data: *const u32,
        info: *const i32,
        usage: u32,
        operation: u32,
    ) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        output: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(
        window: Handle,
        callback: unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize,
        id: usize,
        data: usize,
    ) -> i32;
    fn DefSubclassProc(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
}

unsafe extern "system" fn paint_price(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    _: usize,
    style: usize,
) -> isize {
    const WM_PAINT: u32 = 0x000f;
    unsafe {
        if message != WM_PAINT {
            return DefSubclassProc(window, message, wparam, lparam);
        }
        let mut paint = std::mem::MaybeUninit::zeroed();
        let dc = BeginPaint(window, paint.as_mut_ptr());
        if dc.is_null() {
            return 0;
        }
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(window, &mut rect) != 0 {
            if style == STARTUP_NOTICE_STYLE {
                draw_startup_notice(dc, &rect, GetDpiForWindow(window).max(96) as i32);
                EndPaint(window, paint.as_ptr());
                return 0;
            }
            let mut text = [0; 256];
            let len = GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32);
            let suffix = (len > 0).then(|| text[len as usize - 1]);
            let expanded = rect.bottom > 20;
            let no_quote = text[..len.max(0) as usize]
                .iter()
                .copied()
                .eq("No quote".encode_utf16());
            let (edge, ink) = if no_quote {
                (rgb(87, 65, 46), rgb(188, 160, 126))
            } else {
                price_colors(if expanded { None } else { suffix })
            };
            let rune = style == 1;
            let stash_badge = !rune && !expanded;
            let bronze = CreateSolidBrush(if rune { rgb(76, 79, 108) } else { edge });
            let charcoal = CreateSolidBrush(if rune {
                rgb(21, 23, 35)
            } else {
                rgb(24, 22, 20)
            });
            if !bronze.is_null() {
                FillRect(dc, &rect, bronze);
                DeleteObject(bronze);
            }
            rect.left += if stash_badge { 2 } else { 1 };
            rect.top += 1;
            rect.right -= 1;
            rect.bottom -= 1;
            if !charcoal.is_null() {
                FillRect(dc, &rect, charcoal);
                DeleteObject(charcoal);
            }
            SetBkMode(dc, 1);
            SetTextColor(dc, ink);
            if expanded {
                let copy = String::from_utf16_lossy(&text[..len.max(0) as usize]);
                if copy.starts_with("Divine\t") {
                    draw_stash_card(dc, &copy);
                    EndPaint(window, paint.as_ptr());
                    return 0;
                }
                let mut lines = copy.lines();
                let draw = |content: &str, y, color, align: u32| {
                    let wide: Vec<_> = content.encode_utf16().collect();
                    let mut row = Rect {
                        left: 12,
                        top: y,
                        right: rect.right - 11,
                        bottom: y + 18,
                    };
                    SetTextColor(dc, color);
                    DrawTextW(
                        dc,
                        wide.as_ptr(),
                        wide.len() as i32,
                        &mut row,
                        align | 0x0024,
                    );
                };
                if let Some(formula) = lines.next() {
                    draw(formula, 7, rgb(244, 218, 172), 0);
                }
                let rule = CreateSolidBrush(rgb(102, 75, 48));
                if !rule.is_null() {
                    let divider = Rect {
                        left: 12,
                        top: 29,
                        right: rect.right - 11,
                        bottom: 30,
                    };
                    FillRect(dc, &divider, rule);
                    DeleteObject(rule);
                }
                for (index, line) in lines.enumerate() {
                    let y = 34 + index as i32 * 18;
                    if let Some((amount, unit @ ("Exalted" | "Chaos" | "Divine"))) =
                        line.rsplit_once(' ')
                    {
                        draw(unit, y, rgb(207, 180, 144), 0);
                        draw(amount, y, rgb(255, 233, 191), 2);
                    } else {
                        draw(line, y, rgb(207, 180, 144), 0);
                    }
                }
            } else {
                if rune {
                    let sigil = CreateSolidBrush(rgb(172, 181, 230));
                    if !sigil.is_null() {
                        for dy in -3_i32..=3 {
                            let radius = 3 - dy.abs();
                            FillRect(
                                dc,
                                &Rect {
                                    left: 9 - radius,
                                    right: 10 + radius,
                                    top: 10 + dy,
                                    bottom: 11 + dy,
                                },
                                sigil,
                            );
                        }
                        DeleteObject(sigil);
                    }
                    rect.left += 14;
                }
                let face = b"Segoe UI\0".map(u16::from);
                let font = if stash_badge {
                    let height = if len >= 9 { -10 } else { -12 };
                    CreateFontW(height, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr())
                } else {
                    null_mut()
                };
                let previous = if font.is_null() {
                    null_mut()
                } else {
                    SelectObject(dc, font)
                };
                DrawTextW(dc, text.as_ptr(), len, &mut rect, 0x0001 | 0x0004 | 0x0020);
                if !font.is_null() {
                    if !previous.is_null() {
                        SelectObject(dc, previous);
                    }
                    DeleteObject(font);
                }
            }
        }
        EndPaint(window, paint.as_ptr());
        0
    }
}

unsafe fn draw_stash_card(dc: Handle, rows: &str) {
    const ICONS: [&[u8; 18 * 18 * 4]; 3] = [
        include_bytes!("../assets/stash-divine.bgra"),
        include_bytes!("../assets/stash-chaos.bgra"),
        include_bytes!("../assets/stash-exalted.bgra"),
    ];
    let draw = |text: &str, left, right, top, color, align: u32| unsafe {
        let wide: Vec<_> = text.encode_utf16().collect();
        let mut rect = Rect { left, top, right, bottom: top + 26 };
        SetTextColor(dc, color);
        DrawTextW(dc, wide.as_ptr(), wide.len() as i32, &mut rect, align | 0x0024 | 0x0800);
    };
    let ivory = rgb(235, 223, 206);
    let gold = rgb(255, 218, 155);
    unsafe {
        let face = b"Segoe UI\0".map(u16::from);
        let font = CreateFontW(-17, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
        let previous = if font.is_null() { null_mut() } else { SelectObject(dc, font) };
        draw("Each", 102, 185, 3, rgb(203, 181, 149), 2);
        draw("Total", 195, 278, 3, gold, 2);
        let rule = CreateSolidBrush(rgb(102, 75, 48));
        if !rule.is_null() {
            FillRect(dc, &Rect { left: 10, top: 30, right: 278, bottom: 31 }, rule);
            DeleteObject(rule);
        }
        let info = [40, 18, -18, (32 << 16) | 1, 0, 0, 0, 0, 0, 0];
        for (index, (line, icon)) in rows.lines().zip(ICONS).enumerate() {
            let y = 33 + index as i32 * 26;
            let mut cells = line.split('\t');
            let (Some(unit), Some(each), Some(total)) =
                (cells.next(), cells.next(), cells.next())
            else {
                continue;
            };
            StretchDIBits(dc, 10, y + 4, 18, 18, 0, 0, 18, 18, icon.as_ptr().cast(),
                info.as_ptr(), 0, 0x00cc0020);
            draw(unit, 34, 101, y, ivory, 0);
            draw(each, 102, 185, y, ivory, 2);
            draw(total, 195, 278, y, gold, 2);
        }
        if !previous.is_null() {
            SelectObject(dc, previous);
        }
        if !font.is_null() {
            DeleteObject(font);
        }
    }
}

pub struct AltarRow {
    pub name: String,
    pub price: String,
    pub total: String,
    pub icon: Vec<u32>,
    pub highlighted: bool,
    pub similarity: Option<u8>,
    pub tentative: bool,
    pub bounds: Vec<(i32, i32, i32, i32)>,
}

impl AltarRow {
    fn outlined(&self, index: usize, selected: Option<u128>) -> bool {
        selected.map_or(self.highlighted, |bits| bits & (1 << index) != 0)
    }
}

pub(crate) const REWARD_CUTOFF_COLOR: [u8; 3] = [217, 131, 132];

pub struct AltarPanel {
    report: u64,
    content: AltarContent,
    origin: (i32, i32),
    outline_hidden: std::cell::Cell<bool>,
    occupied_cells: Vec<(i32, i32)>,
}

struct AltarContent {
    rows: Vec<AltarRow>,
    selected: std::cell::Cell<Option<u128>>,
    scroll: std::cell::Cell<usize>,
    filtered: Vec<(i32, i32, i32, i32)>,
    uncertain: Vec<(i32, i32, i32, i32)>,
    scanning: bool,
}

const ALTAR_WIDTH: i32 = 354;
const ALTAR_HEADER: i32 = 104;
const ALTAR_ROW_HEIGHT: i32 = 56;
const ALTAR_COMPACT_ROW_HEIGHT: i32 = 48;
const ALTAR_VISIBLE_ROWS: usize = 15;
const ALTAR_SCROLL_HEIGHT: i32 = 28;
const ALTAR_X: i32 = 1308;
const ALTAR_Y: i32 = 251;
fn altar_row_height(rows: usize) -> i32 {
    if rows >= 10 {
        ALTAR_COMPACT_ROW_HEIGHT
    } else {
        ALTAR_ROW_HEIGHT
    }
}

fn altar_height(rows: usize) -> i32 {
    ALTAR_HEADER + altar_row_height(rows) * rows.clamp(1, ALTAR_VISIBLE_ROWS) as i32 + 8
        + if rows > ALTAR_VISIBLE_ROWS { ALTAR_SCROLL_HEIGHT } else { 0 }
}

impl AltarPanel {
    #[cfg(test)]
    pub fn show(
        left: i32,
        top: i32,
        rows: Vec<AltarRow>,
        filtered: Vec<(i32, i32, i32, i32)>,
        occupied_cells: Vec<(i32, i32)>,
        uncertain: Vec<(i32, i32, i32, i32)>,
    ) -> Self {
        Self::create(left, top).finish(rows, filtered, occupied_cells, uncertain)
    }

    fn create(left: i32, top: i32) -> Self {
        static NEXT_ALTAR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            report: NEXT_ALTAR.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            content: AltarContent {
                rows: Vec::new(),
                selected: std::cell::Cell::new(None),
                scroll: std::cell::Cell::new(0),
                filtered: Vec::new(),
                uncertain: Vec::new(),
                scanning: true,
            },
            origin: (left + ALTAR_X, top + ALTAR_Y),
            outline_hidden: std::cell::Cell::new(false),
            occupied_cells: Vec::new(),
        }
    }

    pub fn finish(
        mut self,
        rows: Vec<AltarRow>,
        filtered: Vec<(i32, i32, i32, i32)>,
        occupied_cells: Vec<(i32, i32)>,
        uncertain: Vec<(i32, i32, i32, i32)>,
    ) -> Self {
        if let Some(selected) = self.content.selected.get() {
            let remapped = rows.iter().enumerate().fold(0, |mask, (index, row)| {
                let was_selected = self.content.rows.iter().enumerate().any(|(old, previous)| {
                    selected & (1 << old) != 0 && previous.bounds.first() == row.bounds.first()
                });
                mask | if was_selected { 1 << index } else { 0 }
            });
            self.content.selected.set(Some(remapped));
        }
        self.content.rows = rows;
        update_altar_scroll(&self.content, 0);
        self.content.filtered = filtered;
        self.content.uncertain = uncertain;
        self.content.scanning = false;
        self.occupied_cells = occupied_cells;
        self.publish_tauri();
        self
    }

    pub fn scanning(left: i32, top: i32) -> Self {
        let panel = Self::create(left, top);
        panel.publish_tauri();
        panel
    }

    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        (0..ALTAR_WIDTH).contains(&(x - self.origin.0))
            && (0..altar_height(self.content.rows.len())).contains(&(y - self.origin.1))
    }

    pub fn update_hover(&self, cursor: Option<(i32, i32)>) {
        let hidden = cursor.is_some_and(|(x, y)| {
            let (x, y) = (x - self.origin.0 + ALTAR_X, y - self.origin.1 + ALTAR_Y);
            self.occupied_cells
                .iter()
                .any(|&(left, top)| (left..left + 70).contains(&x) && (top..top + 70).contains(&y))
        });
        if self.outline_hidden.replace(hidden) != hidden {
            crate::tauri_overlay::update_ritual_outline(self.report, self.tauri_outline());
        }
    }

    pub fn handle_ritual_action(&self, input: crate::ritual_input::RitualInput) {
        use crate::ritual_input::RitualAction;
        if self.report != input.report {
            return;
        }
        match input.action {
            RitualAction::Select([x, y, width, height]) => {
                if let Some(index) = self.content.rows.iter()
                    .position(|row| row.bounds.first() == Some(&(x, y, width, height)))
                {
                    self.toggle_selection(index);
                }
            }
            RitualAction::Clear => self.clear_selection(),
            RitualAction::Scroll(direction) => self.scroll(direction),
            RitualAction::Page(direction) => self.scroll(direction * ALTAR_VISIBLE_ROWS as isize),
        }
    }

    fn clear_selection(&self) {
        self.content.selected.set(Some(0));
        self.repaint_selection();
    }

    fn toggle_selection(&self, index: usize) {
        let picked = 1 << index;
        self.content.selected.set(Some(self.content.selected.get().unwrap_or(0) ^ picked));
        self.repaint_selection();
    }

    pub fn suspend(&self) {
        crate::tauri_overlay::hide_ritual(self.report);
    }

    pub fn resume(&mut self, left: i32, top: i32) {
        self.origin = (left + ALTAR_X, top + ALTAR_Y);
        self.publish_tauri();
    }

    pub fn move_with_game(&mut self, left: i32, top: i32) {
        if self.origin != (left + ALTAR_X, top + ALTAR_Y) {
            self.resume(left, top);
        }
    }

    fn repaint_selection(&self) {
        let selected = self.content.selected.get().unwrap_or(0);
        let marked = self.content.rows.iter().enumerate()
            .filter(|(index, _)| selected & (1 << index) != 0)
            .filter_map(|(_, row)| row.bounds.first().copied())
            .collect();
        crate::tauri_overlay::update_ritual_selection(self.report, marked, self.tauri_outline());
    }

    fn scroll(&self, delta: isize) {
        if update_altar_scroll(&self.content, delta) {
            self.publish_tauri();
        }
    }

    fn publish_tauri(&self) {
        crate::tauri_overlay::show_ritual(self.report, self.tauri_frame());
    }

    fn tauri_frame(&self) -> serde_json::Value {
        use serde_json::json;
        let selected = self.content.selected.get();
        let offset = self.content.scroll.get();
        let rows = &self.content.rows;
        let view: Vec<_> = rows.iter().enumerate().skip(offset).take(ALTAR_VISIBLE_ROWS).map(|(id, row)| {
            json!({
                "id": id, "cell": row.bounds.first(), "name": row.name, "value": row.total,
                "detail": if row.price.is_empty() || row.price == row.total { String::new() } else { format!("{} each", row.price) },
                "icon": row.icon, "similarity": row.similarity, "tentative": row.tentative,
                "marked": selected.is_some() && row.outlined(id, selected),
                "highlighted": selected.is_none() && row.highlighted,
            })
        }).collect();
        let (x, y) = self.origin;
        let mut frame = self.tauri_outline();
        frame["panel"] = json!([x, y, ALTAR_WIDTH, altar_height(rows.len())]);
        frame["ritual"] = json!({
            "status": if self.content.scanning { "scanning" } else { "results" },
            "rows": view, "count": rows.len(), "priced": rows.iter().filter(|row| !row.price.is_empty()).count(),
            "offset": offset, "canClear": rows.iter().enumerate().any(|(id, row)| row.outlined(id, selected)),
            "filtered": self.content.filtered.len(),
        });
        frame
    }

    fn tauri_outline(&self) -> serde_json::Value {
        use serde_json::{Value, json};
        if self.outline_hidden.get() || self.content.scanning {
            return Value::Null;
        }
        let selected = self.content.selected.get();
        let marked: Vec<_> = self.content.rows.iter().enumerate().filter(|(id, row)| row.outlined(*id, selected))
            .flat_map(|(_, row)| row.bounds.iter().copied()).collect();
        if marked.is_empty() && self.content.filtered.is_empty() && self.content.uncertain.is_empty() {
            return Value::Null;
        }
        let (x, y) = self.origin;
        json!({
            "outline": [x - ALTAR_X + 407, y - ALTAR_Y + 355, 844, 704],
            "outlines": { "marked": marked, "filtered": self.content.filtered, "uncertain": self.content.uncertain },
        })
    }
}

impl Drop for AltarPanel {
    fn drop(&mut self) {
        self.suspend();
    }
}

fn update_altar_scroll(content: &AltarContent, delta: isize) -> bool {
    let max = content.rows.len().saturating_sub(ALTAR_VISIBLE_ROWS);
    let offset = content.scroll.get().saturating_add_signed(delta).min(max);
    content.scroll.replace(offset) != offset
}

const fn rgb(red: u8, green: u8, blue: u8) -> u32 {
    red as u32 | ((green as u32) << 8) | ((blue as u32) << 16)
}

fn price_colors(suffix: Option<u16>) -> (u32, u32) {
    match suffix.and_then(|value| u8::try_from(value).ok()) {
        Some(b'e') => (rgb(119, 102, 72), rgb(240, 220, 173)),
        Some(b'c') => (rgb(136, 86, 65), rgb(245, 192, 160)),
        _ => (rgb(151, 108, 64), rgb(250, 215, 156)),
    }
}

const STARTUP_NOTICE_STYLE: usize = 2;
const STARTUP_TRANSPARENT: u32 = rgb(255, 0, 255);
const STARTUP_WAYPOINT: &[u8; 144 * 144 * 4] = include_bytes!("../assets/startup-waypoint.bgra");
const STARTUP_NAME: &str = "CompanionIO";
const STARTUP_STATUS: &str = "Overlay active";

fn draw_startup_notice(dc: Handle, bounds: &Rect, dpi: i32) {
    let scale = |value| value * dpi / 96;
    let title_face = b"Georgia\0".map(u16::from);
    let status_face = b"Segoe UI\0".map(u16::from);
    unsafe {
        let background = CreateSolidBrush(STARTUP_TRANSPARENT);
        if !background.is_null() {
            FillRect(dc, bounds, background);
            DeleteObject(background);
        }
        SetStretchBltMode(dc, 3); // COLORONCOLOR preserves the transparency key.
        let region = CreateRoundRectRgn(
            scale(72), scale(5), bounds.right, bounds.bottom - scale(5), scale(12), scale(12),
        );
        if !region.is_null() {
            for (color, outline) in [(rgb(38, 35, 33), false), (rgb(111, 90, 69), true)] {
                let brush = CreateSolidBrush(color);
                if brush.is_null() {
                    continue;
                }
                if outline {
                    FrameRgn(dc, region, brush, scale(1), scale(1));
                } else {
                    FillRgn(dc, region, brush);
                }
                DeleteObject(brush);
            }
            DeleteObject(region);
        }
        let bitmap_info = [40_i32, 144, -144, 0x0020_0001, 0, 0, 0, 0, 0, 0];
        StretchDIBits(
            dc, 0, 0, scale(72), scale(72), 0, 0, 144, 144,
            STARTUP_WAYPOINT.as_ptr().cast(), bitmap_info.as_ptr(), 0, 0x00cc0020,
        );

        SetBkMode(dc, 1);
        for (text, face, y, size, weight, color) in [
            ("COMPANIONIO", title_face.as_ptr(), 15, 21, 700, rgb(244, 221, 184)),
            (STARTUP_STATUS, status_face.as_ptr(), 40, 14, 400, rgb(237, 226, 210)),
        ] {
            let font = CreateFontW(-scale(size), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 4, 0, face);
            let previous = if font.is_null() { null_mut() } else { SelectObject(dc, font) };
            let text: Vec<_> = text.encode_utf16().collect();
            let mut row = Rect {
                left: scale(89),
                top: scale(y),
                right: bounds.right - scale(14),
                bottom: bounds.bottom,
            };
            SetTextColor(dc, color);
            DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut row, 0x8020);
            if !previous.is_null() {
                SelectObject(dc, previous);
            }
            if !font.is_null() {
                DeleteObject(font);
            }
        }
    }
}

pub struct StartupNotice {
    marker: OverlayMarker,
    shown: std::time::Instant,
    left: i32,
    top: i32,
    drop: i32,
}

fn startup_exit_ms(elapsed_ms: u128, animated: bool) -> Option<u32> {
    match elapsed_ms {
        3000.. => None,
        2780.. if animated => Some((elapsed_ms - 2780) as u32),
        _ => Some(0),
    }
}

impl StartupNotice {
    pub fn update(&self) -> bool {
        let Some(exit_ms) = startup_exit_ms(self.shown.elapsed().as_millis(), self.drop != 0) else {
            return false;
        };
        if exit_ms == 0 {
            return true;
        }
        let opacity = (255 - 255 * exit_ms / 220) as u8;
        let top = self.top + self.drop * exit_ms as i32 / 220;
        self.marker.position(self.left, top, None).is_ok()
            && if self.marker.1.is_some() {
                self.marker.set_opacity(opacity).is_ok()
            } else {
                unsafe { SetLayeredWindowAttributes(self.marker.0, STARTUP_TRANSPARENT, opacity, 3) != 0 }
            }
    }
}

#[cfg(test)]
#[test]
fn startup_notice_holds_then_fades_or_dismisses_without_motion() {
    assert_eq!(startup_exit_ms(2779, true), Some(0));
    assert_eq!(startup_exit_ms(2890, true), Some(110));
    assert_eq!(startup_exit_ms(2999, false), Some(0));
    assert_eq!(startup_exit_ms(3000, true), None);
    assert_eq!(startup_exit_ms(3000, false), None);
}

pub struct OverlayMarker(Handle, Option<crate::tauri_overlay::WebMarker>);
pub const PRICE_WIDTH: i32 = 58;
pub const STASH_CARD_WIDTH: i32 = 290;
pub const STASH_CARD_HEIGHT: i32 = 116;
pub const PRICE_HEIGHT: i32 = 16;

impl OverlayMarker {
    pub const SPACE_INPUT: u8 = 1 << 4;
    pub fn trade_link(label: &str) -> io::Result<Self> {
        let Some(marker) = crate::tauri_overlay::WebMarker::create("trade", label) else {
            return Self::create(label, false, 1);
        };
        // Keep the trade hit area non-activating while Tauri paints the label.
        let mut input = Self::create("", false, 0)?;
        input.set_opacity(1)?;
        input.1 = Some(marker);
        Ok(input)
    }

    pub fn new(label: &str) -> io::Result<Self> {
        Self::create_marker(label, "price", true, 0)
    }

    pub fn rune_price(label: &str) -> io::Result<Self> {
        Self::create_marker(label, "runeshape", true, 1)
    }

    pub fn best_rune_price(label: &str, outlined: bool) -> io::Result<Self> {
        if outlined
            && let Some(marker) = crate::tauri_overlay::WebMarker::create("runeshape-outline", label)
        {
            return Ok(Self(null_mut(), Some(marker)));
        }
        Self::create_marker(&format!("Top · {label}"), "runeshape-best", true, 1)
    }

    fn create_marker(label: &str, style: &'static str, click_through: bool, paint_style: usize) -> io::Result<Self> {
        if let Some(marker) = crate::tauri_overlay::WebMarker::create(style, label) {
            Ok(Self(null_mut(), Some(marker)))
        } else {
            Self::create(label, click_through, paint_style)
        }
    }

    fn create(label: &str, click_through: bool, paint_style: usize) -> io::Result<Self> {
        const WS_EX_TOOLWINDOW: u32 = 0x80;
        const WS_EX_LAYERED: u32 = 0x80000;
        const WS_EX_TRANSPARENT: u32 = 0x20;
        const WS_EX_NOACTIVATE: u32 = 0x08000000;
        const WS_POPUP: u32 = 0x80000000;
        const SS_WHITERECT: u32 = 6;
        const LWA_ALPHA: u32 = 2;
        let class: Vec<_> = "STATIC\0".encode_utf16().collect();
        const SS_CENTER: u32 = 1;
        const SS_CENTERIMAGE: u32 = 0x200;
        let title: Vec<_> = label.encode_utf16().chain([0]).collect();
        let (style, width, height) = if label.is_empty() {
            (SS_WHITERECT, 160, 64)
        } else {
            (SS_CENTER | SS_CENTERIMAGE, PRICE_WIDTH, PRICE_HEIGHT)
        };
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | if click_through { WS_EX_TRANSPARENT } else { 0 },
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP | style,
                0,
                0,
                width,
                height,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            if window.is_null() {
                return Err(io::Error::last_os_error());
            }
            let marker = Self(window, None);
            if !label.is_empty()
                && SetWindowSubclass(window, paint_price, 1, paint_style) == 0
            {
                return Err(io::Error::other(
                    "Could not initialize price label painting",
                ));
            }
            if SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(marker)
        }
    }

    pub fn show(&self, left: i32, top: i32) -> io::Result<()> {
        self.position(left, top, None)
    }

    pub fn show_stash_price(&self, left: i32, top: i32) -> io::Result<()> {
        self.position_with_style(left, top, Some((PRICE_WIDTH, PRICE_HEIGHT)), Some("price"))
    }

    pub fn show_breakdown(&self, left: i32, top: i32) -> io::Result<()> {
        self.position_with_style(left, top, Some((216, 96)), Some("breakdown"))
    }

    pub fn stash_feedback(bounds: &crate::game_window::ClientRect, message: &str) -> io::Result<Self> {
        let marker = Self::new(message)?;
        let width = 410.min(bounds.right - bounds.left);
        let left = bounds.left + (bounds.right - bounds.left - width) / 2;
        let top = (bounds.bottom - 120).max(bounds.top);
        marker.position_with_style(left, top, Some((width, 54)), Some("breakdown"))?;
        Ok(marker)
    }

    pub fn startup_notice(
        game_window: usize,
        bounds: &crate::game_window::ClientRect,
    ) -> io::Result<StartupNotice> {
        let dpi = unsafe { GetDpiForWindow(game_window as Handle) }.max(96) as i32;
        let scale = |value| value * dpi / 96;
        let marker = Self::create_marker(
            &format!("{STARTUP_NAME}\n{STARTUP_STATUS}"),
            "startup",
            true,
            STARTUP_NOTICE_STYLE,
        )?;
        let margin = scale(16);
        let width = scale(312);
        let height = scale(72);
        if bounds.right - bounds.left < width + margin * 2
            || bounds.bottom - bounds.top < height + margin * 2
        {
            return Err(io::Error::other("Game window is too small for the startup notice"));
        }
        if marker.1.is_none() && unsafe { SetLayeredWindowAttributes(marker.0, STARTUP_TRANSPARENT, 255, 3) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut animation = 0_i32;
        let animated = unsafe {
            SystemParametersInfoW(0x1042, 0, (&mut animation as *mut i32).cast(), 0) != 0
        } && animation != 0;
        let left = bounds.left + (bounds.right - bounds.left - width) / 2;
        let bottom_gap = ((bounds.bottom - bounds.top) / 6 + scale(24)).max(margin);
        let top = (bounds.bottom - bottom_gap - height).max(bounds.top + margin);
        marker.position(left, top, Some((width, height)))?;
        Ok(StartupNotice {
            marker,
            shown: std::time::Instant::now(),
            left,
            top,
            drop: if animated { scale(8) } else { 0 },
        })
    }

    pub fn show_stash_card(&self, left: i32, top: i32) -> io::Result<()> {
        self.position_with_style(left, top, Some((STASH_CARD_WIDTH, STASH_CARD_HEIGHT)), Some("stash-card"))
    }

    pub fn show_rune_price(&self, left: i32, top: i32) -> io::Result<()> {
        self.position(left, top, Some((104, 20)))
    }

    fn position(&self, left: i32, top: i32, size: Option<(i32, i32)>) -> io::Result<()> {
        self.position_with_style(left, top, size, None)
    }

    fn position_with_style(&self, left: i32, top: i32, size: Option<(i32, i32)>, style: Option<&'static str>) -> io::Result<()> {
        if let Some(marker) = &self.1 {
            marker.position(left, top, size, style);
            if self.0.is_null() { return Ok(()); }
        }
        const SWP_NOSIZE: u32 = 1;
        const SWP_NOACTIVATE: u32 = 0x10;
        const SWP_SHOWWINDOW: u32 = 0x40;
        let topmost = (-1_isize) as Handle;
        let (width, height) = size.unwrap_or_default();
        let positioned = unsafe {
            SetWindowPos(
                self.0,
                topmost,
                left,
                top,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | if size.is_none() { SWP_NOSIZE } else { 0 },
            )
        };
        if positioned == 0 {
            return Err(io::Error::last_os_error());
        }
        unsafe {
            UpdateWindow(self.0);
            if IsWindowVisible(self.0) == 0 {
                return Err(io::Error::other("Windows reports the marker is hidden"));
            }
        }
        Ok(())
    }

    pub fn set_opacity(&self, opacity: u8) -> io::Result<()> {
        if let Some(marker) = &self.1 {
            marker.opacity(opacity);
            return Ok(());
        }
        const LWA_ALPHA: u32 = 2;
        if unsafe { SetLayeredWindowAttributes(self.0, 0, opacity, LWA_ALPHA) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn set_text(&self, text: &str) -> io::Result<()> {
        if let Some(marker) = &self.1 {
            marker.text(text);
            return Ok(());
        }
        let text: Vec<_> = text.encode_utf16().chain([0]).collect();
        if unsafe { SetWindowTextW(self.0, text.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        unsafe { InvalidateRect(self.0, std::ptr::null(), 0) };
        Ok(())
    }

    pub fn key_down(key: u8) -> bool {
        unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
    }


    pub fn cursor_position() -> Option<(i32, i32)> {
        let mut point = Point { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut point) } != 0).then_some((point.x, point.y))
    }

    pub fn process_at_cursor((x, y): (i32, i32)) -> u32 {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(WindowFromPoint(Point { x, y }), &mut pid) };
        pid
    }

    pub fn stash_input() -> u8 {
        const VK_ESCAPE: i32 = 0x1b;
        const VK_LBUTTON: i32 = 0x01;
        unsafe {
            let escape = GetAsyncKeyState(VK_ESCAPE) < 0;
            let click = GetAsyncKeyState(VK_LBUTTON) < 0;
            let control_down = GetAsyncKeyState(0x11) < 0;
            let movement = !control_down
                && b"WASD"
                    .iter()
                    .any(|&key| GetAsyncKeyState(i32::from(key)) < 0);
            let inventory = !control_down && GetAsyncKeyState(i32::from(b'I')) < 0;
            let space = GetAsyncKeyState(0x20) < 0;
            u8::from(escape)
                | (u8::from(click) << 1)
                | (u8::from(movement) << 2)
                | (u8::from(inventory) << 3)
                | (u8::from(space) * Self::SPACE_INPUT)
        }
    }

    pub fn dispatch_messages() {
        const PM_REMOVE: u32 = 1;
        let mut message = std::mem::MaybeUninit::uninit();
        unsafe {
            while PeekMessageW(message.as_mut_ptr(), null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(message.assume_init_ref());
            }
        }
    }
}

impl Drop for OverlayMarker {
    fn drop(&mut self) {
        if !self.0.is_null() { unsafe { DestroyWindow(self.0) }; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ritual_reward_selection_moves_and_reset_clears_selection() {
        use crate::ritual_input::{RitualAction, RitualInput};
        let row = |index| AltarRow {
            name: "Sample reward".into(),
            price: "200e".into(),
            total: "200e".into(),
            icon: vec![],
            highlighted: true,
            similarity: Some(98),
            tentative: false,
            bounds: vec![(407, 355 + 70 * index, 70, 70)],
        };
        let panel = AltarPanel::show(0, 0, (0..35).map(row).collect(), vec![], vec![], vec![]);
        let action = |action| panel.handle_ritual_action(RitualInput { report: panel.report, action });
        assert!(!panel.contains((ALTAR_X - 1, ALTAR_Y)));
        assert!(panel.contains((ALTAR_X + 1, ALTAR_Y)));
        assert!(panel.content.rows[0].outlined(0, panel.content.selected.get()));
        action(RitualAction::Select([407, 355, 70, 70]));
        assert_eq!(panel.content.selected.get(), Some(1));
        assert!(!panel.content.rows[1].outlined(1, panel.content.selected.get()));
        action(RitualAction::Select([407, 425, 70, 70]));
        assert_eq!(panel.content.selected.get(), Some(3));
        action(RitualAction::Clear);
        assert_eq!(panel.content.selected.get(), Some(0));
        action(RitualAction::Page(1));
        action(RitualAction::Page(1));
        assert_eq!(panel.tauri_frame()["ritual"]["offset"], 20);
        action(RitualAction::Select([407, 355 + 70 * 34, 70, 70]));
        assert_eq!(panel.content.selected.get(), Some(1 << 34));
        action(RitualAction::Page(-1));
        assert_eq!(panel.tauri_frame()["ritual"]["offset"], 5);
    }

    #[test]
    fn ritual_hover_only_hides_outlines_over_occupied_slots() {
        let panel = AltarPanel::show(
            10,
            20,
            vec![],
            vec![],
            vec![(407, 355)],
            vec![(407, 355, 70, 70)],
        );
        assert!(panel.content.rows.is_empty());
        assert_eq!(panel.content.uncertain, [(407, 355, 70, 70)]);
        panel.update_hover(Some((420, 380)));
        assert!(panel.outline_hidden.get());
        panel.update_hover(Some((500, 380)));
        assert!(!panel.outline_hidden.get());
    }

    #[test]
    fn tauri_ritual_frame_tracks_selection_cutoffs_and_game_movement() {
        let row = AltarRow {
            name: "Sample reward".into(),
            price: "2e".into(),
            total: "4e".into(),
            icon: vec![],
            highlighted: true,
            similarity: Some(94),
            tentative: false,
            bounds: vec![(407, 355, 70, 70), (477, 355, 70, 70)],
        };
        let mut panel = AltarPanel::show(0, 0, vec![row], vec![(547, 355, 70, 70)], vec![(407, 355)], vec![]);
        let frame = panel.tauri_frame();
        assert_eq!(frame["ritual"]["rows"][0]["detail"], "2e each");
        assert_eq!(frame["ritual"]["rows"][0]["similarity"], 94);
        assert_eq!(frame["outlines"]["marked"].as_array().unwrap().len(), 2);
        assert_eq!(frame["ritual"]["filtered"], 1);
        panel.handle_ritual_action(crate::ritual_input::RitualInput {
            report: panel.report,
            action: crate::ritual_input::RitualAction::Clear,
        });
        assert_eq!(panel.tauri_frame()["outlines"]["marked"].as_array().unwrap().len(), 0);
        panel.move_with_game(20, 30);
        assert_eq!(panel.tauri_frame()["panel"][0], ALTAR_X + 20);
        panel.update_hover(Some((440, 415)));
        assert!(panel.tauri_frame()["outline"].is_null());
    }

    #[test]
    fn tauri_clicks_use_report_and_cell_and_marks_follow_reordered_rewards() {
        use crate::ritual_input::{RitualAction, RitualInput};
        let row = |name: &str, x, value: &str| AltarRow {
            name: name.into(),
            price: value.into(),
            total: value.into(),
            icon: vec![],
            highlighted: false,
            similarity: None,
            tentative: false,
            bounds: vec![(x, 355, 70, 70)],
        };
        let alpha = (407, 355, 70, 70);
        let beta = (477, 355, 70, 70);
        let mut panel = AltarPanel::show(0, 0, vec![
            row("Alpha", alpha.0, "10e"), row("Beta", beta.0, "5e"),
        ], vec![], vec![], vec![]);
        panel.report = 42;

        assert!(panel.contains((ALTAR_X + 20, ALTAR_Y + ALTAR_HEADER + 1)));
        assert_eq!(panel.content.selected.get(), None);
        panel.handle_ritual_action(RitualInput { report: 1, action: RitualAction::Select([beta.0, 355, 70, 70]) });
        assert_eq!(panel.content.selected.get(), None);
        panel.handle_ritual_action(RitualInput { report: 42, action: RitualAction::Select([beta.0, 355, 70, 70]) });
        assert_eq!(panel.content.selected.get(), Some(0b10));

        let refreshed = panel.finish(vec![
            row("Beta", beta.0, "30e"), row("Alpha", alpha.0, "10e"),
        ], vec![], vec![], vec![]);
        assert_eq!(refreshed.tauri_frame()["ritual"]["rows"][0]["value"], "30e");
        assert_eq!(refreshed.tauri_frame()["outlines"]["marked"], serde_json::json!([beta]));
        refreshed.handle_ritual_action(RitualInput { report: 42, action: RitualAction::Clear });
        assert_eq!(refreshed.content.selected.get(), Some(0));
    }

    #[test]
    fn ritual_report_reuses_the_visible_analyzing_window() {
        let loading = AltarPanel::scanning(0, 0);
        let owner = loading.report;
        assert_eq!(loading.tauri_frame()["ritual"]["status"], "scanning");
        let report = loading.finish(vec![], vec![], vec![], vec![]);
        assert_eq!(report.report, owner);
        assert_eq!(report.tauri_frame()["ritual"]["status"], "results");
    }

    #[test]
    fn grouped_ritual_selection_marks_each_match_and_clears_when_filtered_out() {
        use crate::ritual_input::{RitualAction, RitualInput};
        let group = [(407, 355, 70, 70), (548, 495, 70, 70)];
        let equipment = (618, 565, 70, 140);
        let row = |name: &str, bounds: Vec<_>| AltarRow {
            name: name.into(),
            price: "5e".into(),
            total: "10e".into(),
            icon: vec![],
            highlighted: false,
            similarity: None,
            tentative: false,
            bounds,
        };
        let panel = AltarPanel::show(
            0,
            0,
            vec![
                row("Grouped reward", group.to_vec()),
                row("Equipment", vec![equipment]),
            ],
            vec![],
            vec![],
            vec![],
        );
        let report = panel.report;
        let select = |bounds| RitualInput {
            report,
            action: RitualAction::Select(bounds),
        };

        panel.handle_ritual_action(select([548, 495, 70, 70]));
        assert!(panel.tauri_outline().is_null());
        panel.handle_ritual_action(select([407, 355, 70, 70]));
        assert_eq!(
            panel.tauri_outline()["outlines"]["marked"],
            serde_json::json!(group)
        );
        panel.handle_ritual_action(select([618, 565, 70, 70]));
        assert_eq!(
            panel.tauri_outline()["outlines"]["marked"],
            serde_json::json!(group)
        );
        panel.handle_ritual_action(select([618, 565, 70, 140]));
        assert_eq!(
            panel.tauri_outline()["outlines"]["marked"],
            serde_json::json!([group[0], group[1], equipment])
        );
        panel.handle_ritual_action(select([407, 355, 70, 70]));
        assert_eq!(
            panel.tauri_outline()["outlines"]["marked"],
            serde_json::json!([equipment])
        );

        let refreshed = panel.finish(
            vec![row("Grouped reward", group.to_vec())],
            vec![],
            vec![],
            vec![],
        );
        assert!(refreshed.tauri_outline().is_null());
    }

    #[test]
    fn shows_a_marker_and_changes_opacity() {
        let marker = OverlayMarker::new("Sample 12e").unwrap();
        marker.show(0, 0).unwrap();
        OverlayMarker::dispatch_messages();
        marker.set_opacity(0).unwrap();
        marker.set_text("15e").unwrap();
        marker.set_opacity(255).unwrap();
    }
}
