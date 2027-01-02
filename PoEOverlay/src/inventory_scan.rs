use crate::{
    StashDisplay,
    overlay_marker::{OverlayMarker, PRICE_HEIGHT, PRICE_WIDTH},
    stack_count,
};
use std::io;

type Pixel = [u8; 3];
type Signature = [f64; 432];

struct Grid {
    left: i32,
    top: i32,
    rows: i32,
    pitch: (i32, i32),
    close: (i32, i32),
    artwork_inset: i32,
}

// Client coordinates for the mouse and keyboard layout at 2560 × 1440.
const INVENTORY: Grid = Grid {
    left: 1693,
    top: 786,
    rows: 5,
    pitch: (704, 702),
    close: (2515, 90),
    artwork_inset: 2,
};
const STASH: Grid = Grid {
    left: 22,
    top: 168,
    rows: 12,
    pitch: (700, 700),
    close: (838, 90),
    artwork_inset: 1,
};

struct Artwork<'a> {
    name: &'a str,
    shape: Signature,
}

struct Stack {
    x: i32,
    y: i32,
    name: String,
    label: String,
    fields: String,
    count: Option<u32>,
}

#[derive(Default)]
pub struct GridScan {
    stacks: Vec<Stack>,
    pub inventory_prices: Option<usize>,
    pub stash_prices: Option<usize>,
}

impl GridScan {
    pub fn recognized(&self) -> bool {
        self.inventory_prices.is_some() || self.stash_prices.is_some()
    }
}

impl Grid {
    fn visible(&self, pixel: &impl Fn(i32, i32) -> Pixel) -> bool {
        let (x, y) = self.close;
        let reds = (x - 12..=x + 12)
            .step_by(2)
            .flat_map(|x| (y - 12..=y + 12).step_by(2).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                let [r, g, b] = pixel(x, y);
                r >= 75 && r > g.saturating_add(24) && r > b.saturating_add(29)
            })
            .count();
        let dark_cells = (0..self.rows)
            .flat_map(|row| (0..12).map(move |column| (row, column)))
            .filter(|&(row, column)| {
                let (left, top) = self.cell(column, row);
                [6, 64]
                    .into_iter()
                    .any(|offset| pixel(left + offset, top + 60).into_iter().all(|n| n < 48))
            })
            .count();
        reds >= 8 && dark_cells >= (self.rows * 9) as usize
    }

    fn cell(&self, column: i32, row: i32) -> (i32, i32) {
        (
            self.left + (column * self.pitch.0 + 5) / 10,
            self.top + (row * self.pitch.1 + 5) / 10,
        )
    }

    fn slot_at(&self, (x, y): (i32, i32)) -> Option<(i32, i32)> {
        let column = (0..12)
            .find(|&column| (self.cell(column, 0).0..self.cell(column + 1, 0).0).contains(&x))?;
        let row = (0..self.rows)
            .find(|&row| (self.cell(0, row).1..self.cell(0, row + 1).1).contains(&y))?;
        Some((column, row))
    }
}

pub(crate) fn grid_badge_at((x, y): (i32, i32)) -> Option<(i32, i32)> {
    [INVENTORY, STASH].iter().find_map(|grid| {
        let (column, row) = grid.slot_at((x, y))?;
        let (left, top) = grid.cell(column, row);
        Some(grid_badge_position(left, top))
    })
}

fn grid_badge_position(left: i32, top: i32) -> (i32, i32) {
    (left + (70 - PRICE_WIDTH) / 2, top + 65 - PRICE_HEIGHT)
}

pub(crate) fn hovered_item_badge(
    bounds: crate::game_window::ClientRect,
    (x, y): (i32, i32),
) -> Option<(i32, i32)> {
    if !bounds.supports_price_scans() {
        return None;
    }
    let cursor = (x - bounds.left, y - bounds.top);
    let (grid, (column, row)) = [INVENTORY, STASH]
        .into_iter()
        .find_map(|grid| grid.slot_at(cursor).map(|slot| (grid, slot)))?;
    let (right, bottom) = grid.cell(12, grid.rows);
    crate::ritual_tab::capture_pixels(
        bounds.left + grid.left,
        bounds.top + grid.top,
        right - grid.left,
        bottom - grid.top,
        |pixel| {
            grid.highlighted_badge((column, row), |x, y| pixel(x - grid.left, y - grid.top))
                .map(|(left, top)| (bounds.left + left, bounds.top + top))
        },
    )
    .flatten()
}

impl Grid {
    fn highlighted_badge(
        &self,
        (column, row): (i32, i32),
        pixel: impl Fn(i32, i32) -> Pixel,
    ) -> Option<(i32, i32)> {
        let highlighted: Vec<_> = (0..self.rows)
            .flat_map(|row| (0..12).map(move |column| (column, row)))
            .map(|(column, row)| {
                let (x, y) = self.cell(column, row);
                [7, 16, 35, 54, 63]
                    .into_iter()
                    .flat_map(|dx| [7, 16, 35, 54, 63].into_iter().map(move |dy| (dx, dy)))
                    .filter(|&(dx, dy)| {
                        let [r, g, b] = pixel(x + dx, y + dy);
                        g >= r.saturating_add(7) && g >= b.saturating_add(7)
                    })
                    .count()
                    >= 8
            })
            .collect();
        let mut best = None;
        let mut largest = 0;
        for left in (column - 3).max(0)..=column {
            for top in (row - 3).max(0)..=row {
                for right in column + 1..=(left + 4).min(12) {
                    for bottom in row + 1..=(top + 4).min(self.rows) {
                        let area = (right - left) * (bottom - top);
                        if area > largest
                            && (top..bottom)
                                .all(|y| (left..right).all(|x| highlighted[(y * 12 + x) as usize]))
                        {
                            best = Some((self.cell(left, top), self.cell(right, bottom)));
                            largest = area;
                        }
                    }
                }
            }
        }
        best.map(|((left, _), (right, bottom))| {
            ((left + right - PRICE_WIDTH) / 2, bottom - 5 - PRICE_HEIGHT)
        })
    }
}

fn normalize(mut signature: Signature) -> Option<Signature> {
    for (i, channels) in signature.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (x, y) = (i % 12, i / 12);
        if x == 0 || y == 0 || x == 11 || y == 11 || (x < 4 && y < 4) || (x > 7 && y > 7) {
            channels.fill(0.0);
        }
    }
    let norm = signature.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm < 90.0 {
        return None;
    }
    Some(signature.map(|v| v / norm))
}

fn artwork(catalog: &str) -> Vec<Artwork<'_>> {
    catalog
        .lines()
        .filter_map(|line| {
            let (name, hex) = line.split_once('\t')?;
            if hex.len() != 864 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            let signature = std::array::from_fn(|i| {
                f64::from(u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            });
            Some(Artwork {
                name,
                shape: normalize(signature)?,
            })
        })
        .collect()
}

fn identify<'a>(sample: &Signature, candidates: &'a [Artwork<'a>]) -> Option<&'a str> {
    let mut best = None;
    let mut high = 0.0;
    let mut next = 0.0_f64;
    for candidate in candidates {
        let score: f64 = sample
            .iter()
            .zip(candidate.shape.iter())
            .map(|(a, b)| a * b)
            .sum();
        if score > high {
            if best != Some(candidate.name) {
                next = high;
            }
            high = score;
            best = Some(candidate.name);
        } else if best != Some(candidate.name) {
            next = next.max(score);
        }
    }
    let margin = high - next;
    // Distinct items can share most of their artwork. Only use the
    // tighter margin when the sampled icon is an excellent match overall.
    best.filter(|_| (high >= 0.93 && margin >= 0.035) || (high >= 0.985 && margin >= 0.008))
}

pub fn scan(
    pixel: impl Fn(i32, i32) -> Pixel,
    snapshot: &str,
    catalog: &str,
    display: StashDisplay,
    regular_stash: bool,
) -> GridScan {
    let mut result = GridScan::default();
    let candidates = artwork(catalog);
    for (grid, stash) in
        std::iter::once((INVENTORY, false)).chain(regular_stash.then_some((STASH, true)))
    {
        if !grid.visible(&pixel) {
            continue;
        }
        let visible = if stash {
            &mut result.stash_prices
        } else {
            &mut result.inventory_prices
        };
        *visible = Some(0);
        if candidates.is_empty() {
            continue;
        }
        let before = result.stacks.len();
        for row in 0..grid.rows {
            for column in 0..12 {
                let (x, y) = grid.cell(column, row);
                let shape = std::array::from_fn(|i| {
                    let (channel, sx, sy) = (i % 3, i / 3 % 12, i / 36);
                    let base = [8., 8., 28.][channel];
                    let mut sum = 0;
                    for dy in [1, 3, 5, 7] {
                        for dx in [1, 3, 5, 7] {
                            sum += u16::from(
                                pixel(
                                    x + grid.artwork_inset + ((8 * sx + dx) * 70 / 96) as i32,
                                    y + grid.artwork_inset + ((8 * sy + dy) * 70 / 96) as i32,
                                )[channel],
                            );
                        }
                    }
                    (f64::from(sum) / 16. - base).max(0.)
                });
                let Some(name) = normalize(shape).and_then(|shape| identify(&shape, &candidates))
                else {
                    continue;
                };
                let fields = super::quote_fields(snapshot, name);
                if display.allows_price(fields) {
                    result.stacks.push(Stack {
                        x,
                        y,
                        name: name.to_owned(),
                        label: fields.split('\t').next().unwrap_or_default().to_owned(),
                        fields: fields.to_owned(),
                        count: stack_count::read(x, y, &pixel),
                    });
                }
            }
        }
        *visible = Some(result.stacks.len() - before);
    }
    result
}

pub fn cached_artwork(prices: &std::path::Path, league: &str) -> String {
    let catalog =
        std::fs::read_to_string(prices.with_extension("inventory-reference")).unwrap_or_default();
    if let Some((_, rows)) = catalog
        .split_once('\n')
        .filter(|(saved_league, rows)| *saved_league == league && !rows.is_empty())
    {
        return rows.to_owned();
    }
    // Omen and currency signatures in the Ritual cache cover the first scan while artwork refreshes.
    super::altar_catalog(prices, Some(league), "altar-reference")
        .lines()
        .filter_map(|row| {
            let mut fields = row.split('\t');
            let name = fields.next()?;
            let signature = fields.nth(5)?;
            (fields.next() == Some("stack")).then(|| format!("{name}\t{signature}\n"))
        })
        .collect()
}

#[derive(Default)]
pub struct GridPrices {
    game: Option<(usize, crate::game_window::ClientRect)>,
    stash_open: bool,
    markers: Vec<(Stack, OverlayMarker)>,
    hover: Option<usize>,
    breakdown: Option<OverlayMarker>,
}

impl GridPrices {
    pub fn visible(&self) -> bool {
        !self.markers.is_empty()
    }

    pub fn currency_panel(&self) -> Option<&'static str> {
        self.game.map(|_| {
            if self.stash_open {
                "Stash"
            } else {
                "Inventory"
            }
        })
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn refresh_prices(&mut self, snapshot: &str, display: StashDisplay) -> io::Result<()> {
        self.hover = None;
        self.breakdown = None;
        self.markers
            .retain(|(stack, _)| display.allows_price(crate::quote_fields(snapshot, &stack.name)));
        for (stack, marker) in &mut self.markers {
            let fields = crate::quote_fields(snapshot, &stack.name);
            let label = fields.split('\t').next().unwrap_or_default();
            if label != stack.label {
                marker.set_text(label)?;
                stack.label = label.to_owned();
            }
            stack.fields = fields.to_owned();
        }
        Ok(())
    }

    pub fn show(
        &mut self,
        game: (usize, crate::game_window::ClientRect),
        scan: GridScan,
    ) -> io::Result<()> {
        let (_, rect) = game;
        let mut markers = Vec::with_capacity(scan.stacks.len());
        for stack in scan.stacks {
            let marker = OverlayMarker::new(&stack.label)?;
            let (x, y) = grid_badge_position(stack.x, stack.y);
            marker.show_stash_price(rect.left + x, rect.top + y)?;
            markers.push((stack, marker));
        }
        self.markers = markers;
        self.stash_open = scan.stash_prices.is_some();
        self.game = Some(game);
        Ok(())
    }

    pub fn update(
        &mut self,
        game: Option<(usize, crate::game_window::ClientRect)>,
        dismissed: bool,
        breakdown: bool,
    ) -> io::Result<()> {
        if dismissed || self.game != game {
            self.clear();
        }
        let Some((_, rect)) = self.game else {
            return Ok(());
        };
        let next = OverlayMarker::cursor_position()
            .and_then(|(x, y)| {
                let (x, y) = (x - rect.left, y - rect.top);
                self.markers.iter().position(|(stack, _)| {
                    (stack.x..stack.x + 70).contains(&x)
                        && (stack.y + 65 - PRICE_HEIGHT..stack.y + 65).contains(&y)
                })
            })
            .filter(|_| breakdown);
        if self.hover == next {
            return Ok(());
        }
        self.hover = next;
        self.breakdown = None;
        if let Some(index) = next {
            let stack = &self.markers[index].0;
            let marker = OverlayMarker::new(&super::stash_breakdown(&stack.fields, stack.count))?;
            let width = crate::overlay_marker::STASH_CARD_WIDTH;
            let x = (rect.left + stack.x + 35 - width / 2).clamp(rect.left, rect.right - width);
            marker.show_stash_card(x, rect.top + stack.y + 70)?;
            self.breakdown = Some(marker);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_uses_the_same_footprint_from_each_highlighted_weapon_cell() {
        let pixel = |x, y| {
            if (1763..1904).contains(&x) && (786..1067).contains(&y) {
                [5, 24, 5]
            } else {
                [5, 5, 24]
            }
        };
        for slot in [(1, 0), (1, 3), (2, 2)] {
            assert_eq!(INVENTORY.highlighted_badge(slot, pixel), Some((1804, 1046)));
        }
        assert_eq!(INVENTORY.highlighted_badge((3, 0), pixel), None);
    }

    #[test]
    fn regular_stash_uses_the_measured_twelve_by_twelve_cell_bounds() {
        assert_eq!(STASH.cell(0, 0), (22, 168));
        assert_eq!(STASH.slot_at((517, 664)), Some((7, 7)));
        assert_eq!(STASH.slot_at((862, 664)), None);
    }

    #[test]
    fn regular_stash_scan_prices_a_known_stack_in_the_correct_cell() {
        let (x, y) = STASH.cell(7, 7);
        let pixel = |px, py| {
            if (STASH.close.0 - 12..=STASH.close.0 + 12).contains(&px)
                && (STASH.close.1 - 12..=STASH.close.1 + 12).contains(&py)
            {
                [130, 20, 15]
            } else if (x..x + 70).contains(&px) && (y..y + 70).contains(&py) {
                [28, 108, 188]
            } else {
                [8, 8, 28]
            }
        };
        let artwork = format!("Test Essence\t{}", "1464a0".repeat(144));
        let snapshot = "League\tchaos\nTest Essence\t3c\t6\t3\t0.1";
        let scan = scan(
            pixel,
            snapshot,
            &artwork,
            StashDisplay {
                minimum: 0.,
                breakdown: true,
            },
            true,
        );
        assert!(scan.recognized());
        assert_eq!(scan.stash_prices, Some(1));
        assert_eq!(scan.inventory_prices, None);
        assert_eq!(scan.stacks.len(), 1);
        assert_eq!((scan.stacks[0].x, scan.stacks[0].y), (x, y));
        assert_eq!(scan.stacks[0].label, "3c");
    }

    #[test]
    fn near_perfect_matches_can_distinguish_similar_icons() {
        let mut sample = [0.0; 432];
        sample[210] = 1.0;
        let icon = |name, similarity: f64| {
            let mut shape = [0.0; 432];
            shape[210] = similarity;
            shape[211] = (1.0 - similarity.powi(2)).sqrt();
            Artwork { name, shape }
        };
        let strong = [icon("Electricity", 0.991), icon("Mind", 0.982)];
        assert_eq!(identify(&sample, &strong), Some("Electricity"));
        let weaker = [icon("Electricity", 0.963), icon("Mind", 0.954)];
        assert_eq!(identify(&sample, &weaker), None);
    }

    #[test]
    fn ambiguous_artwork_has_no_price_label() {
        let mut template = [0.0; 432];
        template[210] = 120.0;
        let shape = normalize(template).unwrap();
        let mut entries = vec![Artwork { name: "Orb", shape }];
        assert_eq!(identify(&shape, &entries), Some("Orb"));
        entries.push(Artwork {
            name: "Greater Orb",
            shape,
        });
        assert_eq!(identify(&shape, &entries), None);
    }
}
