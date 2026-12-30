use crate::overlay_marker::OverlayMarker;
use std::io;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
pub const REWARD_TOP: i32 = 195;
const PRICE_LEFT: i32 = 786;
const GIFT_LEFT: i32 = 68;
const GIFT_RIGHT: i32 = 724;

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        window: *mut std::ffi::c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> isize;
}

pub fn reward_bitmap(pixel: impl Fn(i32, i32) -> [u8; 3]) -> Vec<u8> {
    bitmap((276, REWARD_TOP, 448, 724), pixel)
}

pub fn bitmap(
    (left, top, width, height): (i32, i32, i32, i32),
    pixel: impl Fn(i32, i32) -> [u8; 3],
) -> Vec<u8> {
    let mut bmp = Vec::with_capacity((54 + width * height * 3) as usize);
    bmp.extend(b"BM");
    for value in [54 + width * height * 3, 0, 54, 40, width, -height] {
        bmp.extend(value.to_le_bytes());
    }
    bmp.extend([1, 0, 24, 0]);
    bmp.extend([0; 24]);
    for y in top..top + height {
        for x in left..left + width {
            let [r, g, b] = pixel(x, y);
            bmp.extend([b, g, r]);
        }
    }
    bmp
}

type QueuedScan = (Vec<u8>, PathBuf, Option<(i32, i32)>);

#[derive(Default)]
pub struct RunePrices {
    pending: Option<JoinHandle<io::Result<Vec<String>>>>,
    queued: Option<QueuedScan>,
    markers: Vec<(i32, OverlayMarker, Option<String>)>,
    show_results: bool,
}

impl RunePrices {
    pub fn is_active(&self) -> bool {
        self.show_results || self.queued.is_some()
    }

    pub fn cursor_over_rewards(&self, (x, y): (i32, i32), (left, top): (i32, i32)) -> bool {
        self.markers
            .iter()
            .any(|(row, _, _)| cursor_over_reward_row((x - left, y - top), *row))
    }

    pub fn open_trade_at(&self, (x, y): (i32, i32), (left, top): (i32, i32)) -> io::Result<()> {
        let (x, y) = (x - left, y - top);
        for (row, _, url) in &self.markers {
            if let Some(url) = url
                && (PRICE_LEFT..PRICE_LEFT + 104).contains(&x)
                && (row - 10..row + 10).contains(&y)
            {
                let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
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
                if opened <= 32 {
                    return Err(io::Error::other(format!(
                        "Windows could not open the trade link ({opened})"
                    )));
                }
                break;
            }
        }
        Ok(())
    }

    pub fn start(&mut self, bitmap: Vec<u8>, prices: &Path) -> io::Result<()> {
        self.start_scan(bitmap, prices, None)
    }

    pub fn start_scan(
        &mut self,
        bitmap: Vec<u8>,
        prices: &Path,
        cell: Option<(i32, i32)>,
    ) -> io::Result<()> {
        if self.pending.is_some() {
            self.show_results = false;
            self.queued = Some((bitmap, prices.to_owned(), cell));
            return Ok(());
        }
        let prices = prices.to_owned();
        self.pending = Some(std::thread::spawn(move || {
            crate::runeshape_quotes::scan(&bitmap, &prices, cell)
        }));
        self.show_results = true;
        Ok(())
    }

    pub fn hide(&mut self) {
        self.show_results = false;
        self.queued = None;
        self.markers.clear();
    }

    pub fn poll(&mut self, origin: Option<(i32, i32)>) -> io::Result<()> {
        if origin.is_none() {
            self.hide();
        }
        if !self.pending.as_ref().is_some_and(|job| job.is_finished()) {
            return Ok(());
        }
        let result = self
            .pending
            .take()
            .unwrap()
            .join()
            .map_err(|_| io::Error::other("Runeshaping scan worker stopped"))?;
        if let Some((bitmap, prices, cell)) = self.queued.take() {
            return self.start_scan(bitmap, &prices, cell);
        }
        if self.show_results
            && let Some((left, top)) = origin
        {
            self.markers.clear();
            for line in result? {
                let Some((y, price)) = line.split_once('\t') else {
                    continue;
                };
                let Ok(y) = y.parse::<i32>() else {
                    continue;
                };
                if y == -1
                    && let Some((name, quote)) = price.split_once('\t')
                {
                    let marker = OverlayMarker::rune_price(&format!("{name}\n{quote}"))?;
                    marker.show_breakdown(left + 1280, top + 355)?;
                    self.markers.push((-1000, marker, None));
                    continue;
                }
                if !(18..=714).contains(&y) || price.trim().is_empty() {
                    continue;
                }
                let (marker, link) = if let Some(url) = price.strip_prefix("Trade search\t") {
                    if !url.starts_with("https://www.pathofexile.com/trade2/search/poe2/")
                        || url.bytes().any(|byte| !byte.is_ascii_graphic())
                    {
                        continue;
                    }
                    (
                        OverlayMarker::trade_link("Trade search")?,
                        Some(url.to_owned()),
                    )
                } else if let Some(value) = price.strip_prefix("badge\t") {
                    (OverlayMarker::best_rune_price(value, false)?, None)
                } else if let Some(value) = price.strip_prefix("outline\t") {
                    (OverlayMarker::best_rune_price(value, true)?, None)
                } else {
                    (OverlayMarker::rune_price(price)?, None)
                };
                marker.show_rune_price(left + PRICE_LEFT, top + REWARD_TOP + y - 10)?;
                self.markers.push((REWARD_TOP + y, marker, link));
            }
        }
        Ok(())
    }
}

fn cursor_over_reward_row((x, y): (i32, i32), center: i32) -> bool {
    (GIFT_LEFT..GIFT_RIGHT).contains(&x) && (center - 26..center + 26).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reward_hover_excludes_blank_space_and_price_column() {
        assert!(cursor_over_reward_row((710, 580), 580));
        assert!(!cursor_over_reward_row((786, 580), 580));
        assert!(!cursor_over_reward_row((710, 610), 580));
        assert!(!cursor_over_reward_row((40, 580), 580));
    }
}
