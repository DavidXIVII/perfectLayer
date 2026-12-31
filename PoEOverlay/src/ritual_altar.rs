use crate::overlay_marker::{AltarPanel, AltarRow};

const REWARD_CUTOFF_COLOR: [u8; 3] = [217, 131, 132];
const HEADER: [(i32, i32, [u8; 3]); 7] = [
    (680, 198, [192, 178, 137]),
    (700, 202, [202, 177, 99]),
    (812, 175, [118, 94, 63]),
    (907, 210, [215, 181, 101]),
    (1040, 200, [148, 105, 61]),
    (1085, 207, [37, 35, 30]),
    (399, 354, [14, 11, 10]),
];
const GRID_FINGERPRINT: [(i32, i32, [u8; 3]); 8] = [
    (1085, 430, [2, 2, 2]),
    (1112, 450, [17, 12, 3]),
    (1212, 450, [6, 6, 6]),
    (1207, 497, [20, 17, 11]),
    (1167, 722, [7, 7, 7]),
    (1224, 946, [9, 9, 9]),
    (1248, 997, [2, 2, 2]),
    (1250, 781, [4, 3, 3]),
];

pub struct Scan {
    occupied_cells: Vec<(i32, i32)>,
    pub deferred: Vec<(i32, i32)>,
    pub defer_active: bool,
    matches: Vec<Reward>,
    uncertain: Vec<(i32, i32, i32, i32)>,
    excluded: Vec<(i32, i32, i32, i32)>,
}

struct Reward {
    item: AltarItem,
    count: Option<u32>,
    icon: [u32; 32 * 32],
    bounds: (i32, i32, i32, i32),
}

pub type Quote<'a> = (&'a str, Option<f64>, Option<f64>);

#[derive(Clone)]
struct AltarItem {
    name: String,
    id: String,
    learned_price: Option<(f64, f64)>,
    score: f64,
    tentative: bool,
}

pub fn defer_button_contains((x, y): (i32, i32), (left, top): (i32, i32)) -> bool {
    (1100..1194).contains(&(x - left)) && (249..335).contains(&(y - top))
}

pub fn cell_at((x, y): (i32, i32)) -> Option<(i32, i32)> {
    let column = (0..12)
        .map(|i| 407 + (i * 704 + 5) / 10)
        .find(|&left| (left..left + 70).contains(&x))?;
    let row = (0..10)
        .map(|i| 355 + (i * 702 + 5) / 10)
        .find(|&top| (top..top + 70).contains(&y))?;
    Some((column, row))
}

pub fn detect(pixel: impl Fn(i32, i32) -> [u8; 3]) -> Option<Scan> {
    detect_with_catalog(pixel, "", "", || {})
}

pub fn defer_active(pixel: impl Fn(i32, i32) -> [u8; 3]) -> bool {
    // The button tooltip can cover most of the header. In Defer mode both
    // the hourglass and the frame turn red, below the tooltip.
    let red = |x, y| {
        (-5..=5).any(|dy| {
            (-5..=5).any(|dx| {
                let [r, g, b] = pixel(x + dx, y + dy);
                r > 70 && r.saturating_sub(g) > 38 && r.saturating_sub(b) > 34
            })
        })
    };
    let hourglass = [red(1132, 272), red(1148, 277)]
        .into_iter()
        .filter(|&hit| hit)
        .count();
    let frame = [(406, 349), (1256, 359), (397, 460)]
        .into_iter()
        .filter(|&(x, y)| red(x, y))
        .count();
    hourglass >= 1 && frame >= 1 && hourglass + frame >= 3
}

pub fn tooltip_obscures_ritual_panel(pixel: impl Fn(i32, i32) -> [u8; 3]) -> bool {
    let dimmed_header = HEADER[..2]
        .iter()
        .filter(|&&(x, y, expected)| {
            pixel(x, y).into_iter().zip(expected).all(|(actual, expected)| {
                let scaled = u16::from(expected) * 64 / 100;
                u16::from(actual).abs_diff(scaled) <= 12
            })
        })
        .count();
    let lower_grid = GRID_FINGERPRINT[4..]
        .iter()
        .filter(|&&(x, y, expected)| {
            pixel(x, y)
                .into_iter()
                .zip(expected)
                .all(|(actual, expected)| actual.abs_diff(expected) <= 2)
        })
        .count();
    let red_frame = [(406, 349), (1256, 359), (397, 460)]
        .into_iter()
        .filter(|&(x, y)| {
            let [r, g, b] = pixel(x, y);
            r > 70 && r.saturating_sub(g) > 38 && r.saturating_sub(b) > 34
        })
        .count();
    dimmed_header == 2 && lower_grid >= 3 && red_frame >= 2
}

pub fn detect_with_catalog(
    pixel: impl Fn(i32, i32) -> [u8; 3],
    catalog: &str,
    reference: &str,
    progress: impl FnOnce(),
) -> Option<Scan> {
    scan_aligned(pixel, catalog, reference, progress, false, |_, _| {})
}

fn scan_aligned(
    pixel: impl Fn(i32, i32) -> [u8; 3],
    catalog: &str,
    reference: &str,
    progress: impl FnOnce(),
    challenger: bool,
    trace: impl Fn((i32, i32, i32, i32), std::fmt::Arguments<'_>),
) -> Option<Scan> {
    let mut best = scan_with_trace(&pixel, catalog, reference, progress, challenger, &trace)?;
    if reference.is_empty() {
        return Some(best);
    }
    // A one-pixel horizontal difference can change the artwork sampled near a slot edge.
    for offset in [1, -1] {
        if !best.has_unresolved() {
            break;
        }
        if let Some(scan) = scan_with_trace(
            |x, y| pixel(x + offset, y), catalog, reference, || {}, challenger, &trace,
        ) && scan.improves_on(&best)
        {
            best = scan;
        }
    }
    Some(best)
}

pub fn favours_visible(pixel: impl Fn(i32, i32) -> [u8; 3]) -> bool {
    let header_matches = HEADER
        .iter()
        .filter(|&&(x, y, expected)| {
            pixel(x, y)
                .iter()
                .zip(expected)
                .all(|(&a, b)| a.abs_diff(b) <= 10)
        })
        .count();
    if header_matches >= 5 {
        return true;
    }
    let grid_matches = GRID_FINGERPRINT
        .iter()
        .filter(|&&(x, y, expected)| {
            let tolerance = if expected[0] >= 17 { 4 } else { 2 };
            pixel(x, y)
                .iter()
                .zip(expected)
                .all(|(&a, b)| a.abs_diff(b) <= tolerance)
        })
        .count();
    // Dark grid samples can also match ordinary gameplay.
    grid_matches >= 7 && defer_active(pixel)
}

fn scan_with_trace(
    pixel: impl Fn(i32, i32) -> [u8; 3],
    catalog: &str,
    reference: &str,
    progress: impl FnOnce(),
    challenger: bool,
    trace: impl Fn((i32, i32, i32, i32), std::fmt::Arguments<'_>),
) -> Option<Scan> {
    // A rescan can capture the previous report's outlines around the artwork.
    let pixel = |x, y| match pixel(x, y) {
        [253, 105, 102]
        | [112, 184, 172]
        | [238, 198, 131]
        | REWARD_CUTOFF_COLOR => [8, 8, 28],
        color => color,
    };
    if !favours_visible(pixel) {
        return None;
    }
    progress();
    let defer_active = defer_active(pixel);
    let mut scan = Scan {
        occupied_cells: Vec::new(),
        deferred: Vec::new(),
        defer_active,
        matches: Vec::new(),
        uncertain: Vec::new(),
        excluded: Vec::new(),
    };
    let mut available = [[false; 12]; 10];
    for (row, cells) in available.iter_mut().enumerate() {
        for (column, available) in cells.iter_mut().enumerate() {
            let row = row as i32;
            let column = column as i32;
            let x = 407 + (column * 704 + 5) / 10;
            let y = 355 + (row * 702 + 5) / 10;
            if !occupied_slot(x, y, pixel) {
                continue;
            }
            scan.occupied_cells.push((x, y));
            *available = challenger;
            if let Some(item) = identify(x, y, pixel, catalog).filter(|item| {
                reference.is_empty() || !item.name.starts_with("Omen of ") || item.score >= 0.90
            }) {
                let icon = std::array::from_fn(|index| {
                    let (ix, iy) = ((index % 32) as i32 * 2, (index / 32) as i32 * 2);
                    let pixels = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                        let [r, g, b] = pixel(x + 3 + ix + dx, y + 3 + iy + dy);
                        let count = ix < 20 && iy < 22 && r >= 235 && g >= 235 && b >= 235;
                        let defer = ix >= 44
                            && iy >= 44
                            && r >= 155
                            && g >= 108
                            && r.saturating_sub(b) > 48;
                        if count || defer {
                            [9, 8, 25]
                        } else {
                            [r, g, b]
                        }
                    });
                    let [r, g, b] = std::array::from_fn(|channel| {
                        (pixels.iter().map(|p| u16::from(p[channel])).sum::<u16>() / 4) as u8
                    });
                    u32::from_be_bytes([0, r, g, b])
                });
                let count = if item.learned_price.is_some() {
                    Some(1)
                } else {
                    reward_count(x, y, pixel)
                };
                scan.matches.push(Reward {
                    item,
                    count,
                    icon,
                    bounds: (x, y, 70, 70),
                });
            } else {
                *available = true;
            }
            let gold = (48..=66)
                .flat_map(|dy| (48..=67).map(move |dx| (x + dx, y + dy)))
                .map(|(x, y)| pixel(x, y))
                .filter(|&[r, g, b]| {
                    r >= 167
                        && g >= 114
                        && i32::from(r) > i32::from(b) + 55
                        && i32::from(g) > i32::from(b) + 24
                })
                .count();
            if gold >= 120 {
                scan.deferred.push((x, y));
            }
        }
    }
    let mut proposals = Vec::new();
    let mut tentative = Vec::new();
    for (mask_edges, mask_center) in [(false, false), (true, false), (true, true)] {
        if !available.iter().flatten().any(|cell| *cell) {
            break;
        }
        let mut independent = available;
        let (rewards, mut uncertain) = reference_matches(
            reference,
            pixel,
            if challenger {
                &mut independent
            } else {
                &mut available
            },
            defer_active,
            (mask_edges, mask_center, None),
            &trace,
            challenger,
        );
        tentative.append(&mut uncertain);
        if challenger {
            proposals.extend(rewards);
        } else {
            scan.matches.extend(rewards);
        }
    }
    if challenger {
        proposals.append(&mut scan.matches);
        scan.matches = resolve_proposals(proposals);
    }
    let recovered = if available.iter().flatten().any(|&cell| cell) && !reference.is_empty() {
        let mut unclaimed = available;
        let (covered, _) = reference_matches(
            reference,
            pixel,
            &mut unclaimed,
            defer_active,
            (false, false, Some(&scan.matches)),
            &trace,
            true,
        );
        resolve_proposals(covered)
    } else {
        Vec::new()
    };
    let reconcile_occupied = challenger || !recovered.is_empty();
    scan.matches.extend(recovered);
    if reconcile_occupied {
        for (row, cells) in available.iter_mut().enumerate() {
            for (column, cell) in cells.iter_mut().enumerate() {
                let x = 407 + (column as i32 * 704 + 5) / 10;
                let y = 355 + (row as i32 * 702 + 5) / 10;
                let claimed = scan.matches.iter().any(|reward| {
                    let (left, top, width, height) = reward.bounds;
                    (left..left + width).contains(&x) && (top..top + height).contains(&y)
                });
                if claimed {
                    *cell = false;
                    if !scan.occupied_cells.contains(&(x, y)) {
                        scan.occupied_cells.push((x, y));
                    }
                }
            }
        }
    }
    scan.uncertain = uncertain_regions(available, |x, y| gold_slot_frame(x, y, pixel));
    if defer_active && !challenger {
        let mut duplicates = Vec::new();
        scan.uncertain.retain(|&(x, y, w, h)| {
            if (w, h) != (70, 70)
                || (16..48).step_by(2).any(|dy| {
                    (12..52).step_by(2).any(|dx| {
                        let [r, g, b] = pixel(x + dx, y + dy);
                        r.max(g).max(b) >= 90 && r.max(g).max(b) - r.min(g).min(b) >= 35
                    })
                })
            {
                return true;
            }
            let mut candidates: Vec<_> = scan
                .matches
                .iter()
                .filter_map(|reward| {
                    let (rx, ry, rw, rh) = reward.bounds;
                    if (rw, rh) != (70, 70) || !reward.item.name.starts_with("Omen of ") {
                        return None;
                    }
                    let score = slot_art_similarity((x, y), (rx, ry), pixel);
                    Some((score, reward))
                })
                .collect();
            candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
            if let Some(&(score, reward)) = candidates.first() {
                let runner_up = candidates
                    .iter()
                    .find(|(_, other)| other.item.id != reward.item.id)
                    .map_or(0.0, |candidate| candidate.0);
                if score < 0.95 || score - runner_up < 0.06 {
                    return true;
                }
                duplicates.push(Reward {
                    item: reward.item.clone(),
                    count: reward_count(x, y, pixel),
                    icon: reward.icon,
                    bounds: (x, y, w, h),
                });
                return false;
            }
            true
        });
        scan.matches.extend(duplicates);
    }
    if defer_active {
        let mut exclude = |bounds| {
            if grey_defer_badge(bounds, pixel) {
                scan.excluded.push(bounds);
                false
            } else {
                true
            }
        };
        scan.matches.retain(|reward| exclude(reward.bounds));
        scan.uncertain.retain(|&bounds| {
            let (_, _, width, height) = bounds;
            (width, height) != (70, 70) || exclude(bounds)
        });
    }
    tentative.retain(|reward| {
        let (x, y, w, h) = reward.bounds;
        let column = ((x - 407 + 35) / 70) as usize;
        let row = ((y - 355 + 35) / 70) as usize;
        available[row..row + (h / 70) as usize].iter().all(|cells| {
            cells[column..column + (w / 70) as usize]
                .iter()
                .all(|&cell| cell)
        }) && !scan.matches.iter().any(|confirmed| {
            let (cx, cy, cw, ch) = confirmed.bounds;
            x < cx + cw && cx < x + w && y < cy + ch && cy < y + h
        }) && !(defer_active && grey_defer_badge(reward.bounds, pixel))
    });
    let tentative = resolve_proposals(tentative);
    let mut separate_outlines = Vec::new();
    scan.uncertain.retain(|&(x, y, w, h)| {
        let width = (w + 35) / 70 * 70;
        let height = (h + 35) / 70 * 70;
        let footprints: Vec<_> = tentative
            .iter()
            .map(|reward| reward.bounds)
            .filter(|&(tx, ty, tw, th)| {
                tx >= x && ty >= y && tx + tw <= x + w + 2 && ty + th <= y + h + 2
            })
            .collect();
        if footprints
            .iter()
            .map(|&(_, _, tw, th)| tw * th)
            .sum::<i32>()
            != width * height
        {
            return true;
        }
        separate_outlines.extend(footprints);
        false
    });
    for reward in &tentative {
        let (x, y, w, h) = reward.bounds;
        scan.uncertain.retain(|&(ux, uy, uw, uh)| {
            !(ux >= x && uy >= y && ux + uw <= x + w + 2 && uy + uh <= y + h + 2)
        });
        separate_outlines.retain(|&(ux, uy, uw, uh)| {
            !(ux >= x && uy >= y && ux + uw <= x + w + 2 && uy + uh <= y + h + 2)
        });
        separate_outlines.push(reward.bounds);
    }
    scan.uncertain.extend(separate_outlines);
    scan.matches.extend(tentative);
    Some(scan)
}

fn grey_defer_badge(
    (x, y, width, height): (i32, i32, i32, i32),
    pixel: impl Fn(i32, i32) -> [u8; 3],
) -> bool {
    // The badge ink is grey, while actionable deferred rewards use gold.
    let badge = (3..22).flat_map(|dy| (3..22).map(move |dx| (dx, dy)));
    let mut grey = 0;
    let mut gold = 0;
    for (dx, dy) in badge {
        let color = pixel(x + width - dx, y + height - dy);
        let [r, g, b] = color;
        grey += usize::from(ritual_count_ink(color, 75));
        gold += usize::from(r >= 120 && g >= 80 && g.saturating_sub(b) > 24);
    }
    let artwork = (12..height - 22)
        .step_by(3)
        .flat_map(|dy| (9..width - 9).step_by(3).map(move |dx| (dx, dy)));
    grey >= 30
        && gold < 10
        && !artwork.into_iter().any(|(dx, dy)| {
            let [r, g, b] = pixel(x + dx, y + dy);
            r.max(g).max(b) >= 75 && r.max(g).max(b) - r.min(g).min(b) > 26
        })
}

fn ritual_count_ink([r, g, b]: [u8; 3], minimum: u8) -> bool {
    let darkest = r.min(g).min(b);
    darkest >= minimum && r.max(g).max(b) - darkest <= 10
}

fn reward_count(x: i32, y: i32, pixel: impl Fn(i32, i32) -> [u8; 3]) -> Option<u32> {
    [245, 125].into_iter().find_map(|minimum| {
        crate::stack_count::read(x, y - 2, |x, y| {
            [u8::from(ritual_count_ink(pixel(x, y), minimum)) * 255; 3]
        })
    })
}

fn empty_flask_signature(signature: &[f64], life: bool) -> Vec<f64> {
    let mut empty = signature.to_vec();
    for pixel in empty.as_chunks_mut::<3>().0 {
        let (fill, other) = if life {
            (pixel[0], pixel[1].max(pixel[2]))
        } else {
            (pixel[2], pixel[0].max(pixel[1]))
        };
        // Suppress saturated liquid while retaining the neutral casing and silhouette.
        if fill > 1.4 * other && fill - other > 12.0 {
            let glass = pixel.iter().copied().fold(f64::INFINITY, f64::min);
            for channel in pixel {
                *channel = glass + (*channel - glass) * 0.25;
            }
        }
    }
    empty
}

fn luminance_signature(samples: &[f64]) -> Vec<f64> {
    let mut values: Vec<_> = samples
        .as_chunks::<3>()
        .0
        .iter()
        .map(|rgb| rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722)
        .collect();
    let norm = values.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 0.0 {
        values.iter_mut().for_each(|v| *v /= norm);
    }
    values
}

// Panel outlines and Defer badges cover the perimeter of the in-game artwork.
fn mask_gear_edges(signature: &mut [f64], w: usize, h: usize, mask_center: bool) {
    let socket_radius = if w == 1 && h == 1 { 5 } else { 12 };
    for (i, rgb) in signature.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        if i / 12 == 0
            || i / 12 == 11
            || i % 12 == 0
            || i % 12 == 11
            || (mask_center
                && (2 * (i / 12) + 1).abs_diff(12) * h <= socket_radius
                && (2 * (i % 12) + 1).abs_diff(12) * w <= socket_radius)
            || (w * h > 1 && i / 12 >= 9 && i % 12 >= 9)
        {
            rgb.fill(0.0);
        }
    }
}

fn chroma_signature(samples: &[f64]) -> Vec<f64> {
    let mut chroma: Vec<_> = samples
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|rgb| [rgb[0] - rgb[1], rgb[2] - rgb[1]])
        .collect();
    let norm = chroma.iter().map(|value| value * value).sum::<f64>().sqrt();
    if norm >= 30.0 {
        chroma.iter_mut().for_each(|value| *value /= norm);
    } else {
        chroma.fill(0.0);
    }
    chroma
}

fn mask_single_slot_ui(signature: &mut [f64]) {
    for (index, channels) in signature.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (x, y) = (index % 12, index / 12);
        if x == 0 || y == 0 || x == 11 || y == 11 || (x < 4 && y < 4) || (x > 7 && y > 7) {
            channels.fill(0.0);
        }
    }
}

fn best_artwork_match<'a>(scores: &[f64], identity: impl Fn(usize) -> &'a str) -> (usize, f64) {
    let best = (0..scores.len())
        .max_by(|&a, &b| scores[a].total_cmp(&scores[b]))
        .expect("an artwork footprint has candidates");
    let other = (0..scores.len())
        .filter(|&index| identity(index) != identity(best))
        .map(|index| scores[index])
        .fold(0.0_f64, f64::max);
    (best, scores[best] - other)
}

fn slot_art_similarity(
    (x, y): (i32, i32),
    (rx, ry): (i32, i32),
    pixel: impl Fn(i32, i32) -> [u8; 3],
) -> f64 {
    // Compare visible strokes inside both icons, away from the quantity and Defer badge.
    let patch = |ox, oy, sx, sy| {
        let mut sum = [0.0; 3];
        for dy in 0..4 {
            for dx in 0..4 {
                for (v, c) in sum.iter_mut().zip(pixel(ox + sx + dx, oy + sy + dy)) {
                    *v += f64::from(c);
                }
            }
        }
        sum
    };
    let mut product = 0.0;
    let mut energy = [0.0; 2];
    for sy in (16..48).step_by(4) {
        for sx in (12..52).step_by(4) {
            let luminance = |rgb: [f64; 3]| {
                let [r, g, b] = rgb;
                ((r - 128.) * 0.2126 + (g - 128.) * 0.7152 + (b - 448.) * 0.0722).max(0.)
            };
            let a = luminance(patch(x, y, sx, sy));
            let b = luminance(patch(rx, ry, sx, sy));
            product += a * b;
            energy[0] += a * a;
            energy[1] += b * b;
        }
    }
    if energy.iter().all(|e| *e > 256000.) {
        product / (energy[0] * energy[1]).sqrt()
    } else {
        0.0
    }
}

fn occupied_slot(x: i32, y: i32, pixel: impl Fn(i32, i32) -> [u8; 3]) -> bool {
    let blue = |dx, dy| {
        let [r, g, b] = pixel(x + dx, y + dy);
        i32::from(b) > i32::from(r) + 10 && i32::from(b) > i32::from(g) + 5
    };
    let interior = [6, 12, 20, 30, 40, 50, 61]
        .into_iter()
        .flat_map(|dy| [6, 13, 23, 34, 45, 55, 64].map(|dx| (dx, dy)));
    if interior.filter(|&(dx, dy)| blue(dx, dy)).nth(4).is_some() {
        return true;
    }
    // Broad artwork can leave only a narrow strip of slot background visible.
    let edge_hits = (8..62)
        .step_by(4)
        .filter(|&n| blue(4, n) || blue(65, n) || blue(n, 4) || blue(n, 65))
        .take(8)
        .count();
    edge_hits == 8 || gold_slot_frame(x, y, pixel)
}

fn gold_slot_frame(x: i32, y: i32, pixel: impl Fn(i32, i32) -> [u8; 3]) -> bool {
    [2..=6, 62..=67].into_iter().all(|edge| {
        (18..48)
            .filter(|dy| {
                edge.clone().any(|dx| {
                    let [r, g, b] = pixel(x + dx, y + dy);
                    r >= 145 && g >= 100 && r.saturating_sub(b) >= 55 && g.saturating_sub(b) >= 30
                })
            })
            .count()
            >= 12
    })
}

fn uncertain_regions(
    mut cells: [[bool; 12]; 10],
    individually_framed: impl Fn(i32, i32) -> bool,
) -> Vec<(i32, i32, i32, i32)> {
    let mut regions = Vec::new();
    // A slot with its own visible frame is a separate reward.
    for (row, line) in cells.iter_mut().enumerate() {
        for (column, occupied) in line.iter_mut().enumerate() {
            let x = 407 + (column as i32 * 704 + 5) / 10;
            let y = 355 + (row as i32 * 702 + 5) / 10;
            if *occupied && individually_framed(x, y) {
                *occupied = false;
                regions.push((x, y, 70, 70));
            }
        }
    }
    for row in 0..10 {
        for column in 0..12 {
            if !cells[row][column] {
                continue;
            }
            let mut best = (1, 1);
            let mut width = 4.min(12 - column);
            for (offset, line) in cells[row..].iter().take(4).enumerate() {
                width = line[column..column + width]
                    .iter()
                    .take_while(|&&filled| filled)
                    .count();
                if width == 0 {
                    break;
                }
                if width * (offset + 1) > best.0 * best.1 {
                    best = (width, offset + 1);
                }
            }
            let (width, height) = best;
            for line in &mut cells[row..row + height] {
                line[column..column + width].fill(false);
            }
            regions.push((
                407 + (column as i32 * 704 + 5) / 10,
                355 + (row as i32 * 702 + 5) / 10,
                (width as i32 * 704 + 5) / 10,
                (height as i32 * 702 + 5) / 10,
            ));
        }
    }
    regions
}
fn resolve_proposals(mut proposals: Vec<Reward>) -> Vec<Reward> {
    proposals.sort_by(|a, b| b.item.score.total_cmp(&a.item.score));
    let mut seen = std::collections::HashSet::new();
    proposals.retain(|reward| seen.insert((reward.bounds, reward.item.id.clone())));
    let conflicted: Vec<_> = proposals
        .iter()
        .enumerate()
        .map(|(index, reward)| {
            let (x, y, width, height) = reward.bounds;
            proposals.iter().enumerate().any(|(other_index, other)| {
                let (ox, oy, ow, oh) = other.bounds;
                index != other_index
                    && x < ox + ow
                    && ox < x + width
                    && y < oy + oh
                    && oy < y + height
            })
        })
        .collect();
    proposals
        .into_iter()
        .zip(conflicted)
        .filter_map(|(reward, conflict)| (!conflict).then_some(reward))
        .collect()
}

#[test]
fn overlapping_proposals_leave_disjoint_rewards_available() {
    let proposal = |id: &str, bounds| Reward {
        item: AltarItem {
            name: id.into(),
            id: id.into(),
            score: 0.95,
            tentative: false,
            learned_price: None,
        },
        count: Some(1),
        icon: [0; 1024],
        bounds,
    };
    let rewards = [
        proposal("single", (407, 355, 70, 70)),
        proposal("large", (407, 355, 140, 210)),
        proposal("disjoint", (618, 355, 70, 70)),
        proposal("disjoint", (618, 355, 70, 70)),
    ];
    for reverse in [false, true] {
        let mut order = [0, 1, 2, 3];
        if reverse {
            order.reverse();
        }
        let accepted = resolve_proposals(
            order
                .map(|i| {
                    let reward = &rewards[i];
                    proposal(&reward.item.id, reward.bounds)
                })
                .into(),
        );
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].item.id, "disjoint");
    }
}

fn reference_matches(
    reference: &str,
    pixel: impl Fn(i32, i32) -> [u8; 3],
    available: &mut [[bool; 12]; 10],
    defer_active: bool,
    (mask_edges, mask_center, covered): (bool, bool, Option<&[Reward]>),
    trace: impl Fn((i32, i32, i32, i32), std::fmt::Arguments<'_>),
    collect_only: bool,
) -> (Vec<Reward>, Vec<Reward>) {
    let mut templates: [Vec<_>; 16] = std::array::from_fn(|_| Vec::new());
    for line in reference.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, id, width, height, divine, exalted, image, flags @ ..] = fields.as_slice()
        else {
            continue;
        };
        let stackable = flags == ["stack"];
        let (Ok(w), Ok(h), Ok(d), Ok(e)) = (
            width.parse::<usize>(),
            height.parse::<usize>(),
            divine.parse::<f64>(),
            exalted.parse::<f64>(),
        ) else {
            continue;
        };
        if (mask_center && (h < 2 || stackable))
            || !(1..=4).contains(&w)
            || !(1..=4).contains(&h)
            || !d.is_finite()
            || d <= 0.0
            || !e.is_finite()
            || e <= 0.0
        {
            continue;
        }
        // Tooltip-verified samples supplement the clean icon when Ritual dims the artwork.
        let samples = include_str!("ritual_altar_unique_overrides.tsv")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(item_id, signature)| (item_id == *id).then_some(signature));
        for image in std::iter::once(*image).chain(samples) {
            if image.len() != 864 || !image.is_ascii() {
                continue;
            }
            let signature: Option<Vec<f64>> = (0..432)
                .map(|index| {
                    u8::from_str_radix(&image[index * 2..index * 2 + 2], 16)
                        .ok()
                        .map(f64::from)
                })
                .collect();
            if let Some(mut signature) = signature {
                if stackable {
                    mask_single_slot_ui(&mut signature);
                } else if mask_edges {
                    mask_gear_edges(&mut signature, w, h, mask_center);
                }
                let empty = (id.ends_with(" Life Flask") || id.ends_with(" Mana Flask"))
                    .then(|| empty_flask_signature(&signature, id.ends_with(" Life Flask")));
                for signature in std::iter::once(signature).chain(empty) {
                    let norm = signature.iter().map(|v| v * v).sum::<f64>().sqrt();
                    if norm > 32.0 {
                        let luminance = luminance_signature(&signature);
                        templates[(h - 1) * 4 + w - 1]
                            .push((*name, *id, d, e, signature, norm, stackable, luminance));
                    }
                }
            }
        }
    }
    let mut matches = Vec::new();
    let mut close_matches = Vec::new();
    for (shape, candidates) in templates.iter().enumerate() {
        if candidates.is_empty() {
            continue;
        }
        let (w, h) = (shape % 4 + 1, shape / 4 + 1);
        if covered.is_some() && w * h == 1 {
            continue;
        }
        for row in 0..=10 - h {
            for col in 0..=12 - w {
                let (x, y) = (
                    407 + (col as i32 * 704 + 5) / 10,
                    355 + (row as i32 * 702 + 5) / 10,
                );
                let (width, height) = (70 * w as i32, 70 * h as i32);
                let bounds = (x, y, width, height);
                let occupied = available[row..row + h]
                    .iter()
                    .flat_map(|cells| &cells[col..col + w])
                    .filter(|&&cell| cell)
                    .count();
                let valid_footprint = if let Some(confirmed) = covered {
                    occupied < w * h && occupied * 2 >= w * h && !confirmed.iter().any(|reward| {
                        let (rx, ry, rw, rh) = reward.bounds;
                        x < rx + rw && rx < x + width && y < ry + rh && ry < y + height
                    })
                } else {
                    occupied == w * h
                };
                if !valid_footprint {
                    trace(
                        bounds,
                        format_args!("footprint skipped: empty or claimed cell"),
                    );
                    continue;
                }
                // A socket marker can cover the centre of an equipment icon.
                if mask_center
                    && ![(0, 0), (-8, 0), (8, 0), (0, -8), (0, 8)]
                        .into_iter()
                        .all(|(dx, dy)| {
                            pixel(x + width / 2 + dx, y + height / 2 + dy)
                                .into_iter()
                                .all(|channel| channel < 45)
                        })
                {
                    continue;
                }
                let sample = |left, top, width, height| {
                    let mut sampled = Vec::with_capacity(432);
                    for sy in 0..12 {
                        for sx in 0..12 {
                            let mut colors = [0u16; 3];
                            for dy in [1, 3, 5, 7] {
                                for dx in [1, 3, 5, 7] {
                                    let color = pixel(
                                        left + (8 * sx + dx) * width / 96,
                                        top + (8 * sy + dy) * height / 96,
                                    );
                                    for (sum, channel) in colors.iter_mut().zip(color) {
                                        *sum += u16::from(channel);
                                    }
                                }
                            }
                            for (channel, background) in [8, 8, 28].into_iter().enumerate() {
                                let value = f64::from(colors[channel]) / 16.0;
                                sampled.push((value - f64::from(background)).max(0.0));
                            }
                        }
                    }
                    sampled
                };
                let mut sampled = sample(x, y, width, height);
                let mut interior = Vec::new();
                if w == 1 && h == 1 {
                    interior = sampled.clone();
                    mask_single_slot_ui(&mut interior);
                }
                if mask_edges {
                    mask_gear_edges(&mut sampled, w, h, mask_center);
                }
                let norm = sampled.iter().map(|v| v * v).sum::<f64>().sqrt();
                let interior_norm = interior.iter().map(|v| v * v).sum::<f64>().sqrt();
                let minimum_signal = if w * h > 1 { 32.0 } else { 48.0 };
                if norm < minimum_signal {
                    trace(bounds, format_args!("artwork signal too low: {norm:.1}"));
                    continue;
                }
                let mut scores: Vec<_> = candidates
                    .iter()
                    .map(|candidate| {
                        let (pixels, norm) = if candidate.6 && interior_norm > 0.0 {
                            (&interior, interior_norm)
                        } else {
                            (&sampled, norm)
                        };
                        let score = pixels
                            .iter()
                            .zip(&candidate.4)
                            .map(|(a, b)| a * b)
                            .sum::<f64>()
                            / (norm * candidate.5);
                        (score, candidate)
                    })
                    .collect();
                scores.sort_by(|a, b| b.0.total_cmp(&a.0));
                let (score, winner) = scores[0];
                let runner_up = scores
                    .iter()
                    .find(|(_, other)| other.1 != winner.1)
                    .map_or(0.0, |pair| pair.0);
                let gap = score - runner_up;
                trace(
                    bounds,
                    format_args!(
                        "RGB masked={mask_edges}, center={mask_center}: {} {score:.3}, gap {gap:.3}",
                        winner.0
                    ),
                );
                // An exact, distinct signature can identify near-neighbours without guessing
                // from the weaker shape-only matches.
                let near_exact = !mask_edges && score >= 0.995 && gap >= 0.015;
                if covered.is_some() {
                    // Broad artwork can obscure the slot background in part of its footprint.
                    if !winner.6 && (near_exact || (score >= 0.985 && gap >= 0.065)) {
                        matches.push((score, row, col, w, h, winner));
                    }
                    continue;
                }
                if mask_center {
                    if score >= 0.96 && gap >= 0.12 {
                        matches.push((score, row, col, w, h, winner));
                    }
                    continue;
                }
                if winner.6 && score >= 0.93 && mask_edges {
                    // Similar Omen silhouettes can differ mainly in the colour of their strokes.
                    let chroma = chroma_signature(&interior);
                    let compare = |candidate: &Vec<f64>| {
                        chroma
                            .iter()
                            .zip(chroma_signature(candidate))
                            .map(|(a, b)| a * b)
                            .sum::<f64>()
                    };
                    let chroma_score = compare(&winner.4);
                    let next_chroma = candidates
                        .iter()
                        .filter(|other| other.6 && other.1 != winner.1)
                        .map(|other| compare(&other.4))
                        .fold(0.0_f64, f64::max);
                    trace(
                        bounds,
                        format_args!(
                            "Chroma: {} {chroma_score:.3}, gap {:.3}",
                            winner.0,
                            chroma_score - next_chroma
                        ),
                    );
                    if chroma_score >= 0.72 && chroma_score - next_chroma >= 0.23 {
                        matches.push((score, row, col, w, h, winner));
                        continue;
                    }
                    if gap < 0.03 && chroma_score < 0.30 {
                        let mut color_candidates: Vec<_> = scores
                            .iter()
                            .take_while(|(rgb, _)| score - rgb <= 0.025)
                            .filter(|(_, candidate)| candidate.6)
                            .map(|&(rgb, candidate)| (compare(&candidate.4), rgb, candidate))
                            .collect();
                        color_candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
                        if let Some(&(color, rgb, candidate)) = color_candidates.first() {
                            let next = color_candidates
                                .iter()
                                .find(|(_, _, other)| other.1 != candidate.1)
                                .map_or(0.0, |entry| entry.0);
                            if candidate.1 != winner.1 && color >= 0.72 && color - next >= 0.23 {
                                trace(
                                    bounds,
                                    format_args!(
                                        "Color match: {} {color:.3}, gap {:.3}",
                                        candidate.0,
                                        color - next
                                    ),
                                );
                                matches.push((rgb, row, col, w, h, candidate));
                                continue;
                            }
                        }
                    }
                }
                let dimmed_gear = w * h > 1 && norm < 48.0;
                if mask_edges && score >= 0.97 && (0.02..0.06).contains(&gap) {
                    close_matches.push((score, row, col, w, h, winner));
                }
                if near_exact
                    || (score >= 0.95 && gap >= 0.06)
                    || (score >= 0.92 && gap >= 0.10)
                    || (score >= 0.82 && gap >= 0.14)
                    || (winner.6 && score >= 0.935 && gap >= 0.075)
                    || (dimmed_gear && score >= 0.78 && gap >= 0.19)
                {
                    matches.push((score, row, col, w, h, winner));
                } else if mask_edges && score >= 0.85 && (w * h == 1 || gap >= 0.10)
                    && let Some((score, candidate)) = {
                        // Re-rank every identity with the same alignment and its own UI mask.
                        let identity = |index: usize| scores[index].1.1;
                        let mut peak_scores: Vec<_> = scores.iter().map(|(score, _)| *score).collect();
                        let mut aligned_scores = peak_scores.clone();
                        let mut best_score = score;
                        let mut aligned_gap = gap;
                        for (dx, dy, percent) in [
                            (0, 0, 91), (0, 0, 96), (0, 0, 104), (0, 0, 109),
                            (-2, -2, 100), (2, 2, 100), (-2, 2, 100), (2, -2, 100),
                            (-2, 0, 100), (2, 0, 100), (0, -2, 100), (0, 2, 100),
                        ] {
                            let scaled_width = (width * percent + 50) / 100;
                            let scaled_height = (height * percent + 50) / 100;
                            let mut gear = sample(
                                x + (width - scaled_width) / 2 + dx,
                                y + (height - scaled_height) / 2 + dy,
                                scaled_width,
                                scaled_height,
                            );
                            let mut stack = gear.clone();
                            mask_gear_edges(&mut gear, w, h, false);
                            if w * h == 1 {
                                mask_single_slot_ui(&mut stack);
                            }
                            let energy = |pixels: &[f64]| pixels.iter().map(|v| v * v).sum::<f64>().sqrt();
                            let gear_norm = energy(&gear);
                            let stack_norm = energy(&stack);
                            for (index, &(_, candidate)) in scores.iter().enumerate() {
                                let (pixels, norm) = if candidate.6 {
                                    (&stack, stack_norm)
                                } else {
                                    (&gear, gear_norm)
                                };
                                let score = if norm >= 48.0 {
                                    pixels.iter().zip(&candidate.4).map(|(a, b)| a * b).sum::<f64>()
                                        / (norm * candidate.5)
                                } else {
                                    0.0
                                };
                                aligned_scores[index] = score;
                                peak_scores[index] = peak_scores[index].max(score);
                            }
                            let (best, lead) = best_artwork_match(&aligned_scores, identity);
                            if aligned_scores[best] > best_score {
                                best_score = aligned_scores[best];
                                aligned_gap = lead;
                            }
                        }
                        let (best, overall_gap) = best_artwork_match(&peak_scores, identity);
                        let candidate = scores[best].1;
                        trace(bounds, format_args!("Aligned artwork: {}, {best_score:.3}, same-alignment lead {aligned_gap:.3}, overall lead {overall_gap:.3}", candidate.0));
                        (best_score >= 0.96 && aligned_gap >= 0.06 && overall_gap >= 0.05)
                            .then_some((best_score, candidate))
                    }
                {
                    matches.push((score, row, col, w, h, candidate));
                } else if defer_active
                    || (winner.6 && mask_edges && score >= 0.90 && gap >= 0.08)
                    || (w * h > 1 && norm < 100.0)
                {
                    // Loot filters can dim equipment even with Defer off.
                    let dim_candidate = (w * h > 1 && norm < 100.0 && score >= 0.80 && gap >= 0.06)
                        .then_some(winner.1);
                    let dim_shape_candidate =
                        (mask_edges && w * h > 1 && norm < 65.0 && score >= 0.75 && gap >= 0.17)
                            .then_some(winner.1);
                    let color_winner = winner.1;
                    let color_score = score;
                    let color_gap = gap;
                    let stackable = winner.6;
                    let luminance = luminance_signature(&sampled);
                    let interior_luminance = luminance_signature(&interior);
                    for (score, candidate) in &mut scores {
                        let pixels = if candidate.6 {
                            &interior_luminance
                        } else {
                            &luminance
                        };
                        *score = pixels.iter().zip(&candidate.7).map(|(a, b)| a * b).sum();
                    }
                    scores.sort_by(|a, b| b.0.total_cmp(&a.0));
                    let (score, winner) = scores[0];
                    let runner_up = scores
                        .iter()
                        .find(|(_, other)| other.1 != winner.1)
                        .map_or(0.0, |pair| pair.0);
                    trace(
                        bounds,
                        format_args!(
                            "luminance masked={mask_edges}, center={mask_center}: {} {score:.3}, gap {:.3}",
                            winner.0,
                            score - runner_up
                        ),
                    );
                    if (defer_active || (w * h > 1 && norm < 100.0))
                        && ((score >= 0.94 && score - runner_up >= 0.14)
                            || (dim_candidate == Some(winner.1)
                                && score >= 0.83
                                && score - runner_up >= 0.06)
                            || (dim_shape_candidate == Some(winner.1)
                                && score >= 0.79
                                && score - runner_up >= 0.18)
                            || (color_winner == winner.1
                                && ((stackable
                                    && color_score >= 0.93
                                    && score >= 0.94
                                    && score - runner_up >= 0.02
                                    && color_gap + score - runner_up >= 0.05)
                                    || (stackable
                                        && color_score >= 0.90
                                        && color_gap >= 0.029
                                        && score >= 0.935
                                        && score - runner_up >= 0.024
                                        && (48..67)
                                            .flat_map(|dy| (48..67).map(move |dx| (dx, dy)))
                                            .filter(|&(dx, dy)| {
                                                ritual_count_ink(pixel(x + dx, y + dy), 75)
                                            })
                                            .take(30)
                                            .count()
                                            == 30)
                                    || (!stackable
                                        && w * h == 1
                                        && mask_edges
                                        && color_score >= 0.945
                                        && color_gap >= 0.05
                                        && score >= 0.96
                                        && score - runner_up >= 0.03)
                                    || (w * h > 1
                                        && color_score >= 0.90
                                        && color_gap >= 0.12
                                        && score >= 0.93
                                        && score - runner_up >= 0.09)
                                    || (w * h > 1
                                        && mask_edges
                                        && color_score >= 0.74
                                        && color_gap >= 0.15
                                        && score >= 0.83
                                        && score - runner_up >= 0.18))))
                    {
                        matches.push((score - 0.12, row, col, w, h, winner));
                    } else if color_winner == winner.1
                        && ((!mask_edges
                            && stackable
                            && color_score >= 0.90
                            && color_gap >= 0.12
                            && score >= 0.88
                            && score - runner_up >= 0.07)
                            || (mask_edges
                                && ((color_score >= 0.94
                                    && color_gap >= 0.04
                                    && score >= 0.94
                                    && score - runner_up >= 0.04)
                                    || (!stackable
                                        && w * h == 1
                                        && color_score >= 0.945
                                        && color_gap >= 0.06
                                        && score >= 0.95
                                        && score - runner_up >= 0.025)
                                    || (!stackable
                                        && w * h == 1
                                        && color_score >= 0.895
                                        && color_gap >= 0.04
                                        && score >= 0.895
                                        && score - runner_up >= 0.035
                                        && color_gap + score - runner_up >= 0.075)
                                    || (stackable
                                        && w * h == 1
                                        && color_score >= 0.90
                                        && color_gap >= 0.08
                                        && score >= 0.90
                                        && score - runner_up >= 0.055)
                                    || (!stackable
                                        && w * h > 1
                                        && color_score >= 0.73
                                        && color_gap >= 0.14
                                        && score >= 0.825
                                        && score - runner_up >= 0.145))))
                    {
                        close_matches.push((color_score, row, col, w, h, winner));
                    }
                }
            }
        }
    }
    matches.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut rewards = Vec::new();
    let mut tentative = Vec::new();
    for ((score, row, col, w, h, winner), uncertain_match) in matches
        .into_iter()
        .map(|hit| (hit, false))
        .chain(close_matches.into_iter().map(|hit| (hit, true)))
    {
        let cells = &mut available[row..row + h];
        if !collect_only
            && !cells
                .iter()
                .all(|line| line[col..col + w].iter().all(|&cell| cell))
        {
            continue;
        }
        if !collect_only && !uncertain_match {
            for line in cells {
                line[col..col + w].fill(false);
            }
        }
        let (x, y) = (
            407 + (col as i32 * 704 + 5) / 10,
            355 + (row as i32 * 702 + 5) / 10,
        );
        let longest = w.max(h) as i32;
        let icon = std::array::from_fn(|index| {
            let (ix, iy) = ((index % 32) as i32, (index / 32) as i32);
            let (dx, dy) = (
                (ix - 16) * longest * 70 / 32 + w as i32 * 35,
                (iy - 16) * longest * 70 / 32 + h as i32 * 35,
            );
            let [r, g, b] = if (0..w as i32 * 70).contains(&dx) && (0..h as i32 * 70).contains(&dy)
            {
                pixel(x + dx, y + dy)
            } else {
                [9, 8, 25]
            };
            u32::from_be_bytes([0, r, g, b])
        });
        let output = if uncertain_match {
            &mut tentative
        } else {
            &mut rewards
        };
        output.push(Reward {
            item: AltarItem {
                name: winner.0.into(),
                id: winner.1.into(),
                learned_price: Some((winner.2, winner.3)),
                score,
                tentative: uncertain_match,
            },
            count: if winner.6 {
                reward_count(x, y, &pixel)
            } else {
                Some(1)
            },
            icon,
            bounds: (x, y, 70 * w as i32, 70 * h as i32),
        });
    }
    (rewards, tentative)
}

impl Scan {
    pub fn has_unresolved(&self) -> bool {
        !self.uncertain.is_empty()
    }

    pub fn improves_on(&self, previous: &Self) -> bool {
        let confirmed = |scan: &Self| {
            scan.matches.iter().filter(|reward| !reward.item.tentative).count()
        };
        confirmed(self) > confirmed(previous)
            && previous.matches.iter().filter(|reward| !reward.item.tentative).all(|old| {
                self.matches.iter().any(|reward| {
                    !reward.item.tentative && reward.bounds == old.bounds && reward.item.id == old.item.id
                })
            })
    }

    pub fn update_panel<'a>(
        &self,
        (minimum, highlight, minimum_exalted): (f64, f64, f64),
        prices: &std::path::Path,
        panel: AltarPanel,
        scan_league_matches: bool,
        quote: impl Fn(&str, &str) -> Quote<'a>,
    ) -> AltarPanel {
        let artwork = crate::item_artwork::ItemArtwork::open(prices);
        let mut groups = std::collections::BTreeMap::new();
        for reward in &self.matches {
            let group = groups
                .entry((&reward.item.id, reward.item.tentative))
                .or_insert((reward, 0, true, Vec::new(), 1.0_f64));
            group.1 += reward.count.unwrap_or(1);
            group.2 &= reward.count.is_some();
            group.3.push(reward.bounds);
            group.4 = group.4.min(reward.item.score);
        }
        let mut filtered = Vec::new();
        let mut rows: Vec<_> = groups
            .into_values()
            .filter_map(|(reward, count, exact, bounds, score)| {
                let item = &reward.item;
                let learned = item.learned_price.filter(|_| scan_league_matches);
                let (price, divine, exalted) = reward_quote(quote(&item.name, &item.id), learned);
                let value = divine.unwrap_or(0.0);
                let priced = !price.is_empty() || divine.is_some() || exalted.is_some();
                if priced
                    && (divine.is_some_and(|unit| unit < minimum)
                        || exalted.is_some_and(|unit| unit < minimum_exalted))
                {
                    filtered.extend(bounds);
                    return None;
                }
                Some((
                    value * f64::from(count),
                    AltarRow {
                        name: if count > 1 || !exact {
                            let prefix = if exact { "" } else { "\u{2265}" };
                            format!("{prefix}{count} \u{00d7} {}", item.name)
                        } else {
                            item.name.clone()
                        },
                        price: altar_price(divine, exalted, 1).unwrap_or_else(|| price.into()),
                        total: if !priced {
                            "No quote".into()
                        } else {
                            altar_price(divine, exalted, count)
                                .or_else(|| (count == 1).then(|| price.into()))
                                .map(|total| {
                                    if exact || total == "\u{2014}" {
                                        total
                                    } else {
                                        format!("\u{2265}{total}")
                                    }
                                })
                                .unwrap_or_else(|| "\u{2014}".into())
                        },
                        icon: artwork
                            .thumbnail(&item.id)
                            .unwrap_or_else(|| reward.icon.to_vec()),
                        highlighted: !item.tentative
                            && exalted.is_some_and(|unit| unit >= highlight),
                        tentative: item.tentative,
                        similarity: Some((score * 100.0).round().clamp(0.0, 100.0) as u8),
                        bounds,
                    },
                ))
            })
            .collect();
        filtered.sort();
        filtered.dedup();
        rows.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        let rows = rows.into_iter().map(|(_, row)| row).collect();
        panel.finish(rows, filtered, self.occupied_cells.clone(), self.uncertain.clone())
    }
}

fn reward_quote(quote: Quote<'_>, learned: Option<(f64, f64)>) -> Quote<'_> {
    match (quote, learned) {
        ((price, None, None), Some((divine, exalted))) => (price, Some(divine), Some(exalted)),
        _ => quote,
    }
}

fn altar_price(divine: Option<f64>, exalted: Option<f64>, count: u32) -> Option<String> {
    let quantity = f64::from(count);
    let divine_total = divine.map(|unit| unit * quantity);
    match (divine_total, exalted) {
        (Some(total), _) if total >= 1.0 => Some(total_price(total, 'd')),
        (_, Some(unit)) => Some(total_price(unit * quantity, 'e')),
        (Some(total), None) => Some(total_price(total, 'd')),
        (None, None) => None,
    }
}

fn total_price(amount: f64, suffix: char) -> String {
    if !amount.is_finite() || amount <= 0.0 {
        return "\u{2014}".into();
    }
    if amount < 0.00000001 {
        return format!("<0.00000001{suffix}");
    }
    let decimals = (3.0 - amount.log10().floor()).clamp(0.0, 8.0) as usize;
    let formatted = format!("{amount:.decimals$}");
    let number = if decimals == 0 {
        &formatted
    } else {
        formatted.trim_end_matches('0').trim_end_matches('.')
    };
    format!("{number}{suffix}")
}

fn identify(
    x: i32,
    y: i32,
    pixel: impl Fn(i32, i32) -> [u8; 3],
    catalog: &str,
) -> Option<AltarItem> {
    // Compare the interior artwork, excluding the count and the defer badge.
    let mut samples = Vec::with_capacity(180);
    for row in 3..11 {
        for column in 3..11 {
            if row >= 9 && column >= 9 {
                continue;
            }
            let [r, g, b] = pixel(x + column * 5 + 2, y + row * 5 + 2);
            samples.extend([
                r.saturating_sub(8),
                g.saturating_sub(8),
                b.saturating_sub(32),
            ]);
        }
    }
    let energy: f64 = samples.iter().map(|&v| f64::from(v).powi(2)).sum();
    if energy < 1000.0 {
        return None;
    }
    let mut candidates: Vec<_> = include_str!("ritual_altar_icons.tsv")
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some((fields.next()?, fields.next()?, fields.next()?, None))
        })
        .chain(catalog.lines().filter_map(|line| {
            let mut fields = line.split('\t');
            let (name, id, template) = (fields.next()?, fields.next()?, fields.next()?);
            let divine = fields.next()?.parse::<f64>().ok()?;
            let exalted = fields.next()?.parse::<f64>().ok()?;
            if !divine.is_finite() || divine <= 0.0 || !exalted.is_finite() || exalted <= 0.0 {
                return None;
            }
            Some((name, id, template, Some((divine, exalted))))
        }))
        .filter_map(|(name, id, template, price)| {
            let mut product = 0.0;
            let mut template_energy = 0.0;
            for (index, &sample) in samples.iter().enumerate() {
                let value = f64::from(
                    u8::from_str_radix(template.get(index * 2..index * 2 + 2)?, 16).ok()?,
                );
                product += value * f64::from(sample);
                template_energy += value * value;
            }
            Some((name, id, price, product / (energy * template_energy).sqrt()))
        })
        .collect();
    candidates.sort_by(|a, b| b.3.total_cmp(&a.3));
    let &(name, id, learned_price, score) = candidates.first()?;
    let runner_up = candidates
        .iter()
        .find(|&&(_, other, _, _)| other != id)
        .map_or(0.0, |candidate| candidate.3);
    let cutoff = if learned_price.is_some() { 0.97 } else { 0.88 };
    (score >= cutoff && score - runner_up >= 0.12).then(|| AltarItem {
        tentative: false,
        name: name.into(),
        id: id.into(),
        learned_price,
        score,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON_CATALOG: &str = include_str!("../tools/ritual-replay/ritual-icon-catalog.tsv");

    type FixtureIcon<'a> = ((i32, i32, i32, i32), &'a str);

    fn scan_fixture_icons(catalog: &str, icons: &[FixtureIcon<'_>]) -> Scan {
        let icons: Vec<_> = icons
            .iter()
            .map(|&(bounds, signature)| {
                assert_eq!(signature.len(), 864);
                let rgb: Vec<_> = (0..432)
                    .map(|index| u8::from_str_radix(&signature[index * 2..index * 2 + 2], 16).unwrap())
                    .collect();
                (bounds, rgb)
            })
            .collect();
        detect_with_catalog(
            |x, y| {
                if let Some(&(_, _, color)) = HEADER.iter().find(|&&(sx, sy, _)| (sx, sy) == (x, y)) {
                    return color;
                }
                for &((left, top, width, height), ref rgb) in &icons {
                    if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
                        let column = (x - left) * 12 / width;
                        let row = (y - top) * 12 / height;
                        let offset = (row * 12 + column) as usize * 3;
                        return std::array::from_fn(|channel| {
                            rgb[offset + channel].saturating_add([8, 8, 28][channel])
                        });
                    }
                }
                [0; 3]
            },
            "",
            catalog,
            || {},
        )
        .expect("the fixture contains a Ritual header")
    }

    fn fixture_icon(id: &str) -> &str {
        ICON_CATALOG
            .lines()
            .find_map(|line| {
                let mut fields = line.split('\t');
                (fields.nth(1) == Some(id)).then(|| fields.nth(4).unwrap())
            })
            .expect("icon is present in the fixture")
    }

    fn captured_icon(id: &str) -> &str {
        include_str!("ritual_altar_unique_overrides.tsv")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .find_map(|(item, icon)| (item == id).then_some(icon))
            .expect("a tooltip-verified sample exists")
    }

    #[test]
    fn matches_unique_icons_to_exact_identities_and_footprints() {
        let expected = [
            ("Call of the Brotherhood", "Call of the Brotherhood Topaz Ring", (407, 355, 70, 70)),
            ("Polcirkeln", "Polcirkeln Sapphire Ring", (477, 355, 70, 70)),
            ("The Sentry", "The Sentry Gothic Quarterstaff", (548, 425, 140, 280)),
            ("Edge of Confluence", "Edge of Confluence Arced Blade", (689, 425, 140, 280)),
            ("Hoghunt", "Hoghunt Felled Greatclub", (829, 425, 140, 280)),
            ("Redbeak", "Redbeak Shortsword", (407, 706, 140, 210)),
            ("Bluetongue", "Bluetongue Shortsword", (548, 706, 140, 210)),
        ];
        let icons: Vec<_> = expected
            .iter()
            .map(|&(_, id, bounds)| (bounds, fixture_icon(id)))
            .collect();
        let scan = scan_fixture_icons(ICON_CATALOG, &icons);
        let mut actual: Vec<_> = scan
            .matches
            .iter()
            .map(|reward| {
                (
                    reward.item.name.as_str(),
                    reward.item.id.as_str(),
                    reward.bounds,
                    reward.item.tentative,
                )
            })
            .collect();
        actual.sort_unstable();
        let mut expected = expected.map(|(name, id, bounds)| (name, id, bounds, false));
        expected.sort_unstable();
        assert_eq!(actual, expected);
        assert!(scan.uncertain.is_empty());
    }

    #[test]
    fn matches_tooltip_verified_ritual_artwork_to_the_same_unique() {
        for (id, bounds) in [
            ("Call of the Brotherhood Topaz Ring", (407, 706, 70, 70)),
            ("The Sentry Gothic Quarterstaff", (477, 776, 140, 280)),
        ] {
            let scan = scan_fixture_icons(ICON_CATALOG, &[(bounds, captured_icon(id))]);
            assert_eq!(scan.matches.len(), 1, "{id}");
            let reward = &scan.matches[0];
            assert_eq!(reward.item.id, id);
            assert_eq!(reward.bounds, bounds);
            assert!(!reward.item.tentative, "{id}");
            assert!(scan.uncertain.is_empty(), "{id}");
        }
    }

    #[test]
    fn does_not_confirm_a_unique_when_two_catalog_items_share_its_icon() {
        let id = "Polcirkeln Sapphire Ring";
        let signature = fixture_icon(id);
        let catalog = format!(
            "{ICON_CATALOG}\nDifferent ring\tDifferent Sapphire Ring\t1\t1\t1\t1\t{signature}"
        );
        let bounds = (407, 355, 70, 70);
        let scan = scan_fixture_icons(&catalog, &[(bounds, signature)]);
        assert!(scan.matches.is_empty());
        assert_eq!(scan.uncertain, [bounds]);
    }

    #[test]
    fn recognizes_ritual_icon_catalog_without_cross_matching() {
        let mut failures = Vec::new();
        let lines: Vec<_> = ICON_CATALOG.lines().collect();
        assert_eq!(lines.len(), 554);
        assert_eq!(lines.iter().filter(|line| line.starts_with("Omen of ")).count(), 36);
        for line in lines {
            let fields: Vec<_> = line.split('\t').collect();
            let [name, id, width, height, _, _, signature, ..] = fields.as_slice() else {
                panic!("invalid icon fixture row");
            };
            let bounds = (
                407,
                355,
                width.parse::<i32>().unwrap() * 70,
                height.parse::<i32>().unwrap() * 70,
            );
            let scan = scan_fixture_icons(ICON_CATALOG, &[(bounds, signature)]);
            let actual: Vec<_> = scan
                .matches
                .iter()
                .map(|reward| {
                    (
                        reward.item.name.as_str(),
                        reward.item.id.as_str(),
                        reward.bounds,
                        reward.item.tentative,
                    )
                })
                .collect();
            if actual != [(*name, *id, bounds, false)] || !scan.uncertain.is_empty() {
                failures.push(format!("{id}: {actual:?}, uncertain {:?}", scan.uncertain));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn recognizes_large_uniques_that_cover_the_slot_background() {
        let bounds = (407, 355, 140, 280);
        for id in [
            "Chernobog's Pillar Blacksteel Tower Shield",
            "Chober Chaber Leaden Greathammer",
        ] {
            let scan = scan_fixture_icons(ICON_CATALOG, &[(bounds, fixture_icon(id))]);
            assert_eq!(scan.matches.len(), 1, "{id}");
            assert_eq!(scan.matches[0].item.id, id);
            assert_eq!(scan.matches[0].bounds, bounds);
            assert_eq!(scan.occupied_cells.len(), 8, "{id}");
            assert!(scan.uncertain.is_empty(), "{id}");
        }
    }

    #[test]
    fn repeated_dextral_omens_do_not_hide_or_replace_similar_omens() {
        let dextral = "omen-of-dextral-exaltation";
        let catalysing = "omen-of-catalysing-exaltation";
        let sinistral = "omen-of-sinistral-exaltation";
        let greater = "omen-of-greater-exaltation";
        let mut expected = [
            (dextral, (477, 566, 70, 70)),
            (dextral, (407, 846, 70, 70)),
            (catalysing, (477, 846, 70, 70)),
            (sinistral, (548, 846, 70, 70)),
            (greater, (618, 846, 70, 70)),
        ];
        let icons = [
            (expected[0].1, captured_icon(dextral)),
            (expected[1].1, fixture_icon(dextral)),
            (expected[2].1, captured_icon(catalysing)),
            (expected[3].1, fixture_icon(sinistral)),
            (expected[4].1, captured_icon(greater)),
        ];
        let scan = scan_fixture_icons(ICON_CATALOG, &icons);
        assert!(scan.matches.iter().all(|reward| !reward.item.tentative));
        let mut actual: Vec<_> = scan
            .matches
            .iter()
            .map(|reward| (reward.item.id.as_str(), reward.bounds))
            .collect();
        actual.sort_unstable();
        expected.sort_unstable();
        assert_eq!(actual, expected);
        assert!(scan.uncertain.is_empty());
    }

    #[test]
    fn recognizes_ritual_panel_when_tooltip_covers_the_hourglass() {
        let pixel = |x, y| match (x, y) {
            (680, 198) => [123, 114, 86],
            (700, 202) => [130, 113, 61],
            (1167, 722) => [7, 7, 7],
            (1224, 946) => [9, 9, 9],
            (1248, 997) => [2, 2, 2],
            (1250, 781) => [4, 3, 3],
            (406, 349) => [92, 44, 47],
            (397, 460) => [134, 19, 39],
            _ => [0, 0, 0],
        };
        assert!(!defer_active(pixel));
        assert!(tooltip_obscures_ritual_panel(pixel));
        assert!(!tooltip_obscures_ritual_panel(|_, _| [0, 0, 0]));
    }

    #[test]
    fn socket_mask_preserves_single_slot_artwork() {
        let mut signature = [1.0; 432];
        mask_gear_edges(&mut signature, 1, 1, true);
        let sample = |column: usize, row: usize| signature[(row * 12 + column) * 3];
        assert_eq!(sample(5, 5), 0.0);
        assert_eq!(sample(2, 2), 1.0);
        assert_eq!(sample(9, 9), 1.0);
    }

    #[test]
    fn socket_mask_keeps_a_fixed_size_on_taller_equipment() {
        let mut signature = [1.0; 432];
        mask_gear_edges(&mut signature, 2, 4, true);
        let sample = |column: usize, row: usize| signature[(row * 12 + column) * 3];
        assert_eq!(sample(5, 5), 0.0);
        assert_eq!(sample(5, 3), 1.0);
        assert_eq!(sample(2, 5), 1.0);
    }

    #[test]
    fn grey_artwork_requires_badge_ink_to_be_excluded() {
        let bounds = (0, 0, 70, 70);
        assert!(!grey_defer_badge(bounds, |_, _| [30; 3]));
        assert!(grey_defer_badge(bounds, |x, y| {
            if x >= 52 && y >= 52 { [95; 3] } else { [30; 3] }
        }));
        assert!(!grey_defer_badge(bounds, |x, y| {
            if x >= 52 && y >= 52 {
                [180, 135, 30]
            } else {
                [30; 3]
            }
        }));
    }

    #[test]
    fn ritual_labels_do_not_contain_garbled_symbols() {
        let source = include_str!("ritual_altar.rs");
        for garbled in [
            "\u{c3}\u{2014}",
            "\u{e2}\u{2030}\u{a5}",
            "\u{e2}\u{20ac}\u{201d}",
        ] {
            assert!(
                !source.contains(garbled),
                "Ritual label source contains garbled text: {garbled:?}"
            );
        }
    }

    #[test]
    fn occupied_art_can_leave_only_a_strip_of_slot_background() {
        assert!(occupied_slot(0, 0, |x, _| if x == 4 {
            [8, 8, 28]
        } else {
            [18; 3]
        }));
        assert!(!occupied_slot(0, 0, |_, _| [18; 3]));
    }

    #[test]
    fn single_slot_mask_keeps_artwork_and_drops_game_badges() {
        let mut signature = [1.0; 432];
        mask_single_slot_ui(&mut signature);
        let pixel = |x: usize, y: usize| signature[(12 * y + x) * 3];
        assert_eq!(pixel(2, 2), 0.0);
        assert_eq!(pixel(9, 9), 0.0);
        assert_eq!(pixel(0, 6), 0.0);
        assert_eq!(pixel(6, 6), 1.0);
    }

    #[test]
    fn aligned_artwork_ranks_distinct_identities() {
        let ids = ["first", "second", "second", "third"];
        let (index, lead) = best_artwork_match(&[0.89, 0.97, 0.98, 0.83], |index| ids[index]);
        assert_eq!(index, 2);
        assert!((lead - 0.09).abs() < 1e-9);
        let (_, lead) = best_artwork_match(&[0.98, 0.97, 0.98, 0.83], |index| ids[index]);
        assert_eq!(lead, 0.0);
    }

    #[test]
    fn dimmed_artwork_preserves_its_luminance_pattern() {
        let clean = luminance_signature(&[0.0, 80.0, 180.0, 0.0, 20.0, 40.0]);
        let dimmed = luminance_signature(&[35.0, 35.0, 35.0, 9.0, 9.0, 9.0]);
        let different = luminance_signature(&[9.0, 9.0, 9.0, 35.0, 35.0, 35.0]);
        assert!(clean.iter().zip(dimmed).map(|(a, b)| a * b).sum::<f64>() > 0.99);
        assert!(clean.iter().zip(different).map(|(a, b)| a * b).sum::<f64>() < 0.60);
    }

    #[test]
    fn dimmed_count_ink_keeps_gray_digits_and_rejects_colored_artwork() {
        assert!(ritual_count_ink([140, 140, 141], 125));
        assert!(!ritual_count_ink([140, 140, 141], 245));
        assert!(!ritual_count_ink([130, 150, 170], 125));
    }

    #[test]
    fn current_ritual_quote_takes_precedence_over_recognition_prices() {
        let learned = Some((2.0, 400.0));
        let current = ("20e", Some(0.1), Some(20.0));
        assert_eq!(reward_quote(current, learned), current);
        assert_eq!(
            reward_quote(("", None, None), learned),
            ("", Some(2.0), Some(400.0))
        );

        let exalted_only = ("20e", None, Some(20.0));
        let (_, divine, exalted) = reward_quote(exalted_only, learned);
        assert_eq!((divine, exalted), (None, Some(20.0)));
        assert_eq!(altar_price(divine, exalted, 2).as_deref(), Some("40e"));
    }

    #[test]
    fn exalted_unit_price_can_have_a_divine_total() {
        assert_eq!(
            altar_price(Some(0.5), Some(200.0), 1).as_deref(),
            Some("200e")
        );
        assert_eq!(
            altar_price(Some(0.5), Some(200.0), 2).as_deref(),
            Some("1d")
        );
        assert_eq!(
            altar_price(Some(0.4), Some(160.0), 2).as_deref(),
            Some("320e")
        );
        assert_eq!(
            altar_price(Some(1.5), Some(600.0), 1).as_deref(),
            Some("1.5d")
        );
    }

    #[test]
    fn detects_gold_only_in_occupied_cells_of_the_favours_panel() {
        let scan = detect(|x, y| {
            if let Some((_, _, rgb)) = HEADER.iter().find(|&&(sx, sy, _)| x == sx && y == sy) {
                *rgb
            } else if (455..=474).contains(&x) && (403..=421).contains(&y) {
                [220, 155, 45]
            } else if (407..547).contains(&x) && (355..425).contains(&y) {
                [8, 8, 35]
            } else {
                [0; 3]
            }
        })
        .unwrap();
        assert_eq!(scan.occupied_cells, [(407, 355), (477, 355)]);
        assert_eq!(scan.uncertain, [(407, 355, 141, 70)]);
        assert_eq!(scan.deferred, [(407, 355)]);
        assert!(detect(|_, _| [0; 3]).is_none());
    }

    #[test]
    fn four_uncertain_tiles_get_one_outline() {
        let mut cells = [[false; 12]; 10];
        cells[0][2..4].fill(true);
        cells[1][2..4].fill(true);
        assert_eq!(
            uncertain_regions(cells, |_, _| false),
            [(548, 355, 141, 140)]
        );
    }

    #[test]
    fn a_framed_reward_does_not_merge_into_an_adjacent_unknown_area() {
        let mut cells = [[false; 12]; 10];
        cells[0][0..3].fill(true);
        assert_eq!(
            uncertain_regions(cells, |x, y| (x, y) == (407, 355)),
            [(407, 355, 70, 70), (477, 355, 141, 70)]
        );
    }

    #[test]
    fn red_hourglass_and_frame_colors_alone_do_not_identify_a_panel() {
        let pixel = |x, y| match (x, y) {
            (1132, 272) | (1148, 277) | (406, 349) | (1256, 359) | (397, 460) => [130, 24, 40],
            _ => [0; 3],
        };
        assert!(defer_active(pixel));
        assert!(detect(pixel).is_none());
    }

    #[test]
    fn matching_dark_grid_without_favours_ui_does_not_start_a_scan() {
        let pixel = |x, y| {
            GRID_FINGERPRINT.iter()
                .find(|&&(sx, sy, _)| (sx, sy) == (x, y))
                .map_or([0; 3], |&(_, _, color)| color)
        };
        assert!(!favours_visible(pixel));
        assert!(detect_with_catalog(pixel, "", "", || {
            panic!("gameplay without the Favours UI must not start recognition");
        }).is_none());
    }

    #[test]
    fn partial_header_and_grid_do_not_start_a_ritual_scan() {
        let almost_ritual: std::collections::BTreeMap<_, _> = HEADER[..4]
            .iter()
            .chain(&GRID_FINGERPRINT[..6])
            .map(|&(x, y, color)| ((x, y), color))
            .collect();
        let scan = detect_with_catalog(
            |x, y| almost_ritual.get(&(x, y)).copied().unwrap_or([48; 3]),
            "",
            "",
            || panic!("a near match must not start recognition"),
        );
        assert!(scan.is_none());
    }

    #[test]
    fn overlay_marks_and_one_sided_gold_do_not_create_rewards() {
        let scan = detect(|x, y| {
            if let Some(&(_, _, color)) = HEADER.iter().find(|&&(sx, sy, _)| (sx, sy) == (x, y)) {
                color
            } else if (410..=412).contains(&x) && (373..403).contains(&y) {
                [220, 155, 45]
            } else if (455..=474).contains(&x) && (403..=421).contains(&y) {
                [238, 198, 131]
            } else {
                [0; 3]
            }
        })
        .unwrap();
        assert!(scan.occupied_cells.is_empty());
        assert!(scan.matches.is_empty());
        assert!(scan.deferred.is_empty());
        assert!(scan.uncertain.is_empty());
    }

    #[test]
    fn red_hourglass_and_frame_identify_defer_mode_without_the_title() {
        let scan = detect(|x, y| match (x, y) {
            (1132, 272) | (1148, 277) | (406, 349) | (1256, 359) | (397, 460) => [130, 24, 40],
            _ => GRID_FINGERPRINT
                .iter()
                .find(|&&(sx, sy, _)| (sx, sy) == (x, y))
                .map_or([0; 3], |&(_, _, color)| color),
        })
        .unwrap();
        assert!(scan.defer_active);
        assert!(defer_button_contains((1144, 274), (0, 0)));
        assert!(!defer_button_contains((1099, 274), (0, 0)));
    }
}

#[cfg(test)]
#[path = "ritual_replay_expectations.rs"]
mod replay_expectations;
