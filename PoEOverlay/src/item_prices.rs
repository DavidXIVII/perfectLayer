use crate::{
    game_window::ClientRect,
    item_check,
    overlay_marker::{OverlayMarker, PRICE_HEIGHT, PRICE_WIDTH},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    thread::JoinHandle,
};

type Game = (usize, ClientRect);

fn price_badge_position(bounds: ClientRect, (x, y): (i32, i32)) -> (i32, i32) {
    let slot = bounds
        .supports_price_scans()
        .then(|| crate::inventory_scan::grid_badge_at((x - bounds.left, y - bounds.top)))
        .flatten();
    let (left, top) = slot.map_or((x - PRICE_WIDTH - 8, y + 8), |(left, top)| {
        (bounds.left + left, bounds.top + top)
    });
    (
        left.clamp(bounds.left, (bounds.right - PRICE_WIDTH).max(bounds.left)),
        top.clamp(bounds.top, (bounds.bottom - PRICE_HEIGHT).max(bounds.top)),
    )
}

struct PriceCheck {
    worker: JoinHandle<io::Result<CheckResult>>,
    game: Game,
    cursor: (i32, i32),
    badge_position: (i32, i32),
    cancelled: bool,
}

enum CheckResult {
    Search(Value),
    Advanced(String),
}

#[derive(Default)]
pub struct ItemPrices {
    check: Option<PriceCheck>,
    badge_game: Option<Game>,
    badges: BTreeMap<(i32, i32), OverlayMarker>,
    panel: Option<Child>,
}

impl ItemPrices {
    pub fn start(&mut self, prices: &Path, game: Game, advanced: bool) {
        if self.check.is_some() || self.panel.is_some() {
            println!("Item check ignored because a check or Item Check window is already open.");
            return;
        }
        let Some(cursor) = OverlayMarker::cursor_position().filter(|&(x, y)| {
            (game.1.left..game.1.right).contains(&x) && (game.1.top..game.1.bottom).contains(&y)
        }) else {
            println!("Item check ignored because the cursor is outside the game client.");
            return;
        };
        let badge_position = if advanced {
            cursor
        } else {
            crate::inventory_scan::hovered_item_badge(game.1, cursor)
                .unwrap_or_else(|| price_badge_position(game.1, cursor))
        };
        let path = prices.to_owned();
        self.check = Some(PriceCheck {
            worker: std::thread::spawn(move || {
                let text = item_check::capture_item_text(game, cursor)?;
                println!("Item check copied valid item details.");
                if advanced {
                    Ok(CheckResult::Advanced(text))
                } else {
                    item_check::trade_search(&path, &text, None).map(CheckResult::Search)
                }
            }),
            game,
            cursor,
            badge_position,
            cancelled: false,
        });
    }

    pub fn poll(
        &mut self,
        game: Option<Game>,
        dismissed: bool,
        prices: &Path,
        loading: &Path,
    ) -> io::Result<Option<String>> {
        if self
            .panel
            .as_mut()
            .is_some_and(|child| !matches!(child.try_wait(), Ok(None)))
        {
            self.panel = None;
        }
        if self.badge_game != game || dismissed {
            self.badges.clear();
            self.badge_game = None;
        }
        let Some(check) = &mut self.check else {
            return Ok(None);
        };
        check.cancelled |= dismissed || game != Some(check.game);
        if !check.worker.is_finished() {
            return Ok(None);
        }
        let check = self.check.take().unwrap();
        if check.cancelled {
            println!("Item check cancelled after game focus, client bounds, or input changed.");
            return Ok(None);
        }
        let result = check
            .worker
            .join()
            .map_err(|_| io::Error::other("Item search could not finish."))??;
        match result {
            CheckResult::Advanced(text) => {
                if !item_check::same_hover(check.cursor, OverlayMarker::cursor_position()) {
                    println!("Advanced Item Check cancelled because the hovered position changed.");
                    return Ok(None);
                }
                self.panel = Some(open_window(
                    prices.to_owned(),
                    loading,
                    check.game.0,
                    &text,
                )?);
                println!("Advanced Item Check window started.");
            }
            CheckResult::Search(result) => {
                println!(
                    "Item check result: {}.",
                    result["status"].as_str().unwrap_or("unknown")
                );
                if let Some(wait) = result["retryAfter"].as_u64() {
                    return Ok(Some(format!(
                        "Trade searches paused. Try again in {wait}s."
                    )));
                }
                if result["status"] == "no-listings" {
                    return Ok(Some("No comparable listings found.".into()));
                }
                let Some(price) = result["summary"]["average"].as_str() else {
                    return Ok(Some("Could not compare prices across currencies. Open advanced search to see listings.".into()));
                };
                let text = if result["status"] == "stack" {
                    price.to_owned()
                } else {
                    format!("~{price}")
                };
                let (left, top) = check.badge_position;
                if let Some(marker) = self.badges.get(&(left, top)) {
                    marker.set_text(&text)?;
                } else {
                    let marker = OverlayMarker::new(&text)?;
                    marker.show_stash_price(left, top)?;
                    self.badges.insert((left, top), marker);
                }
                self.badge_game = Some(check.game);
                if result["broader"] == true {
                    return Ok(Some(
                        "Estimate uses a wider search for comparable items.".into(),
                    ));
                }
                if result["baseOnly"] == true {
                    return Ok(Some("Estimate compares the base item only.".into()));
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_stays_at_cell_bottom_as_the_cursor_moves_inside_the_slot() {
        let bounds = ClientRect {
            left: 100,
            top: 50,
            right: 2660,
            bottom: 1490,
        };
        let a = price_badge_position(bounds, (1810, 848));
        let b = price_badge_position(bounds, (1850, 890));
        assert_eq!(a, (1799, 885));
        assert_eq!(a, b);
    }

    #[test]
    fn badge_outside_the_grid_uses_the_left_side_and_stays_on_screen() {
        let bounds = ClientRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(price_badge_position(bounds, (300, 500)), (234, 508));
        assert_eq!(price_badge_position(bounds, (12, 1079)), (0, 1064));
    }
}

fn open_window(prices: PathBuf, loading: &Path, window: usize, text: &str) -> io::Result<Child> {
    let mut child = crate::webview_command("--item-check")?
        .arg(prices)
        .arg(loading)
        .arg(std::process::id().to_string())
        .arg(window.to_string())
        .stdin(Stdio::piped())
        .spawn()?;
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id());
    }
    if let Err(error) = child.stdin.take().unwrap().write_all(text.as_bytes()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok(child)
}
