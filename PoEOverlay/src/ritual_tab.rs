use std::ffi::c_void;
use std::ptr::null_mut;

#[path = "augment_stash_layouts.rs"]
mod augment_stash_layouts;
use augment_stash_layouts::*;
#[path = "special_stash_layouts.rs"]
mod special_stash_layouts;
use special_stash_layouts::*;

type Handle = *mut c_void;

// Item order from Exile UI's PoE 2 stash layout, positioned against ritual.png.
pub const SLOTS: [(i32, i32, &str); 33] = [
    (272, 259, "An Audience with the King"),
    (407, 259, "Head of the King"),
    (541, 259, "Call of the Shadows"),
    (272, 392, "Omen of Homogenising Coronation"),
    (466, 392, "Omen of Gambling"),
    (548, 392, "Omen of Bartering"),
    (145, 509, "Omen of Sinistral Exaltation"),
    (226, 509, "Omen of Dextral Exaltation"),
    (307, 509, "Omen of Greater Exaltation"),
    (425, 509, "Omen of Sinistral Erasure"),
    (507, 509, "Omen of Dextral Erasure"),
    (588, 509, "Omen of Whittling"),
    (186, 591, "Omen of Homogenising Exaltation"),
    (267, 591, "Omen of Catalysing Exaltation"),
    (425, 591, "Omen of Chaotic Rarity"),
    (507, 591, "Omen of Chaotic Quantity"),
    (588, 591, "Omen of Chaotic Monsters"),
    (669, 591, "Omen of Chaotic Effectiveness"),
    (168, 708, "Omen of Sinistral Annulment"),
    (249, 708, "Omen of Dextral Annulment"),
    (366, 708, "Omen of Chance"),
    (447, 708, "Omen of the Ancients"),
    (565, 708, "Omen of the Blessed"),
    (647, 708, "Omen of Sanctification"),
    (168, 825, "Omen of Dextral Crystallisation"),
    (249, 825, "Omen of Sinistral Crystallisation"),
    (145, 960, "Omen of Resurgence"),
    (226, 960, "Omen of Amelioration"),
    (307, 960, "Omen of Refreshment"),
    (425, 960, "Omen of the Hunt"),
    (507, 960, "Omen of Answered Prayers"),
    (588, 960, "Omen of Secret Compartments"),
    (669, 960, "Omen of Reinforcements"),
];

pub const FRAGMENT_SLOTS: [(i32, i32, &str); 18] = [
    (326, 368, "Ancient Crisis Fragment"),
    (407, 368, "Weathered Crisis Fragment"),
    (488, 368, "Faded Crisis Fragment"),
    (111, 484, "Breach Splinter"),
    (201, 484, "Breachstone"),
    (406, 484, "Origin Spark"),
    (120, 645, "Breachlord Sac"),
    (370, 645, "Origin Cradle"),
    (74, 779, "An Audience with the King"),
    (164, 779, "Head of the King"),
    (325, 779, "Call of the Shadows"),
    (442, 779, "Simulacrum Splinter"),
    (532, 779, "Simulacrum"),
    (622, 779, "Raven's Reflection"),
    (740, 779, "Kulemak's Invitation"),
    (326, 913, "Deadly Fate"),
    (407, 913, "Cowardly Fate"),
    (488, 913, "Victorious Fate"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Currency { in_folder: bool },
    Ritual,
    Fragments,
    Essences,
    Delirium,
    Abyss,
    Breach,
    Expedition,
    Runes,
    KalguuranRunes,
    SoulCores,
    Idols,
    AncientAugments,
}

impl Tab {
    pub fn max_slots() -> usize {
        STASH_LAYOUTS
            .iter()
            .map(|(tab, _)| tab.slots().len())
            .chain([CURRENCY_SLOTS.len()])
            .max()
            .unwrap()
    }

    pub fn slots(self) -> &'static [(i32, i32, &'static str)] {
        match self {
            Self::Currency { .. } => &CURRENCY_SLOTS,
            Self::Ritual => &SLOTS,
            Self::Fragments => &FRAGMENT_SLOTS,
            Self::Essences => &ESSENCES_SLOTS,
            Self::Delirium => &DELIRIUM_SLOTS,
            Self::Abyss => &ABYSS_SLOTS,
            Self::Breach => &BREACH_SLOTS,
            Self::Expedition => &EXPEDITION_SLOTS,
            Self::Runes => &RUNES_SLOTS,
            Self::KalguuranRunes => &KALGUURAN_RUNES_SLOTS,
            Self::SoulCores => &SOUL_CORES_SLOTS,
            Self::Idols => &IDOLS_SLOTS,
            Self::AncientAugments => &ANCIENT_AUGMENTS_SLOTS,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Currency { .. } => "Currency",
            Self::Ritual => "Ritual",
            Self::Fragments => "Fragments",
            Self::Essences => "Essences",
            Self::Delirium => "Delirium",
            Self::Abyss => "Abyss",
            Self::Breach => "Breach",
            Self::Expedition => "Expedition",
            Self::Runes => "Runes",
            Self::KalguuranRunes => "Kalguuran Runes",
            Self::SoulCores => "Soul Cores",
            Self::Idols => "Idols",
            Self::AncientAugments => "Ancient Augments",
        }
    }

    fn bounds(self, x: i32, y: i32, item: &str) -> (i32, i32, i32, i32) {
        match (self, item) {
            (Self::Currency { in_folder }, _) => {
                let y = y + currency_y_offset(in_folder);
                (x, y - 50, x + 72, y + 22)
            }
            (Self::Ritual, "Head of the King") => (369, y - 56, 521, y + 20),
            (Self::Fragments, "Head of the King") => (x, y - 56, x + 146, y + 20),
            (Self::Fragments, "Breachlord Sac" | "Origin Cradle") => (x, y - 128, x + 147, y + 20),
            (Self::Breach, "Breachlord Sac") => (x, y - 128, x + 150, y + 22),
            (Self::Essences, _) => (x, y - 50, x + 73, y + 22),
            (Self::Ritual | Self::Fragments, _) => (x, y - 56, x + 76, y + 20),
            _ => (x, y - 56, x + 78, y + 22),
        }
    }

    pub fn badge_position(self, x: i32, y: i32, item: &str) -> (i32, i32) {
        let (left, _, right, bottom) = self.bounds(x, y, item);
        (
            (left + right - crate::overlay_marker::PRICE_WIDTH) / 2,
            bottom - 5 - crate::overlay_marker::PRICE_HEIGHT,
        )
    }

    pub fn badge_hovered(self, index: usize, (x, y): (i32, i32)) -> bool {
        let (slot_x, slot_y, item) = self.slots()[index];
        let (badge_x, badge_y) = self.badge_position(slot_x, slot_y, item);
        (badge_x..badge_x + crate::overlay_marker::PRICE_WIDTH).contains(&x)
            && (badge_y..badge_y + crate::overlay_marker::PRICE_HEIGHT).contains(&y)
    }

    pub fn subtab_clicked(self, (x, y): (i32, i32)) -> bool {
        match self {
            Self::Fragments => (338..778).contains(&x) && (193..242).contains(&y),
            Self::Breach => (224..666).contains(&x) && (190..249).contains(&y),
            Self::Runes
            | Self::KalguuranRunes
            | Self::SoulCores
            | Self::Idols
            | Self::AncientAugments => (244..645).contains(&x) && (176..248).contains(&y),
            _ => false,
        }
    }
}

pub fn hovered_item(tab: Tab, (x, y): (i32, i32), occupied: &[bool]) -> Option<usize> {
    tab.slots()
        .iter()
        .zip(occupied)
        .position(|(&(label_x, label_y, item), &filled)| {
            let (left, top, right, bottom) = tab.bounds(label_x, label_y, item);
            filled && (left..right).contains(&x) && (top..bottom).contains(&y)
        })
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn GetPixel(dc: Handle, x: i32, y: i32) -> u32;
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateDIBSection(
        dc: Handle,
        info: *const i32,
        usage: u32,
        bits: *mut Handle,
        section: Handle,
        offset: u32,
    ) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn BitBlt(
        output: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        input: Handle,
        left: i32,
        top: i32,
        operation: u32,
    ) -> i32;
    fn DeleteObject(object: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
    fn GdiFlush() -> i32;
}

// shortcut: the sampled Ritual artwork assumes the verified 2560 × 1440 UI layout.
const SAMPLES: [(i32, i32, [u8; 3]); 12] = [
    (111, 220, [19, 15, 15]),
    (216, 304, [94, 53, 49]),
    (398, 314, [62, 56, 51]),
    (641, 351, [48, 44, 40]),
    (759, 307, [52, 48, 46]),
    (110, 647, [58, 39, 39]),
    (799, 683, [42, 40, 35]),
    (768, 836, [47, 43, 39]),
    (377, 833, [57, 38, 34]),
    (112, 873, [34, 29, 24]),
    (799, 940, [19, 15, 13]),
    (389, 931, [34, 23, 20]),
];

const FRAGMENT_SAMPLES: [(i32, i32, [u8; 3]); 12] = [
    (122, 234, [141, 81, 29]),
    (160, 233, [130, 73, 29]),
    (205, 232, [125, 67, 25]),
    (247, 232, [124, 67, 25]),
    (291, 233, [130, 73, 29]),
    (312, 232, [117, 64, 25]),
    (353, 232, [56, 47, 27]),
    (583, 232, [60, 51, 29]),
    (301, 287, [81, 75, 62]),
    (590, 397, [64, 59, 50]),
    (808, 706, [29, 27, 23]),
    (604, 868, [37, 33, 28]),
];

type TabSamples = [(i32, i32, [u8; 3]); 12];
const STASH_LAYOUTS: [(Tab, &TabSamples); 12] = [
    (Tab::Fragments, &FRAGMENT_SAMPLES),
    (Tab::Ritual, &SAMPLES),
    (Tab::Essences, &ESSENCES_SAMPLES),
    (Tab::Delirium, &DELIRIUM_SAMPLES),
    (Tab::Abyss, &ABYSS_SAMPLES),
    (Tab::Breach, &BREACH_SAMPLES),
    (Tab::Expedition, &EXPEDITION_SAMPLES),
    (Tab::Runes, &RUNES_SAMPLES),
    (Tab::KalguuranRunes, &KALGUURAN_RUNES_SAMPLES),
    (Tab::SoulCores, &SOUL_CORES_SAMPLES),
    (Tab::Idols, &IDOLS_SAMPLES),
    (Tab::AncientAugments, &ANCIENT_AUGMENTS_SAMPLES),
];

fn detect_stash_tab(pixel: impl Fn(i32, i32) -> [u8; 3]) -> Option<Tab> {
    [false, true]
        .into_iter()
        .find(|&in_folder| currency_layout_matches(&pixel, currency_y_offset(in_folder)))
        .map(|in_folder| Tab::Currency { in_folder })
        .or_else(|| {
            STASH_LAYOUTS.into_iter().find_map(|(tab, samples)| {
                matches_samples(samples, samples.iter().map(|&(x, y, _)| pixel(x, y))).then_some(tab)
            })
        })
}

fn currency_y_offset(in_folder: bool) -> i32 {
    if in_folder { 47 } else { 0 }
}

fn currency_layout_matches(pixel: impl Fn(i32, i32) -> [u8; 3], offset: i32) -> bool {
    // Look for slot frames in the irregular Currency layout and clear gaps
    // between them. The frames remain visible when a stack is empty.
    const FRAMES: [(i32, i32); 14] = [
        (49, 204), (130, 204), (211, 204), (319, 204), (409, 294), (499, 294), (769, 294),
        (364, 384), (454, 384), (589, 411), (679, 501), (769, 618), (274, 735), (544, 735),
    ];
    const GAPS: [(i32, i32); 4] = [(319, 501), (679, 350), (320, 642), (595, 683)];
    let edge = |(x, y): (i32, i32)| {
        let light = |dy| {
            [17, 28, 41, 52]
                .into_iter()
                .flat_map(|dx| pixel(x + dx, y + offset + dy))
                .map(u16::from)
                .sum::<u16>() / 12
        };
        let peak = (-3..=3).map(light).max().unwrap();
        let above = (-8..=-5).map(light).sum::<u16>() / 4;
        let inside = (5..=9).map(light).min().unwrap();
        peak.saturating_sub(above.max(inside)) >= 25
    };
    FRAMES.into_iter().filter(|&point| edge(point)).count() >= 11
        && GAPS.into_iter().filter(|&point| edge(point)).count() <= 1
}

fn scan_slots(tab: Tab, pixel: impl Fn(i32, i32) -> [u8; 3] + Copy) -> Vec<(bool, Option<u32>)> {
    tab.slots()
        .iter()
        .map(|&(x, y, item)| {
            let (left, top, _, _) = tab.bounds(x, y, item);
            let filled = has_stack_indicator(left, top + 56, pixel);
            let (count_left, count_top) = match tab {
                Tab::Ritual | Tab::Fragments => (left, top),
                _ => (left + 3, top + 3),
            };
            let count = filled
                .then(|| crate::stack_count::read(count_left, count_top, pixel))
                .flatten();
            (filled, count)
        })
        .collect()
}

fn matches_samples(
    samples: &[(i32, i32, [u8; 3])],
    colors: impl IntoIterator<Item = [u8; 3]>,
) -> bool {
    samples
        .iter()
        .zip(colors)
        .filter(|((_, _, expected), actual)| {
            actual
                .iter()
                .zip(expected)
                .all(|(&a, &b)| a.abs_diff(b) <= 8)
        })
        .count()
        >= samples.len().saturating_sub(2)
}

pub enum StashScan {
    Items(Tab, Vec<(bool, Option<u32>)>),
    Runeshape(Vec<u8>),
    Altar(crate::ritual_altar::Scan),
    UniqueTooltip(Vec<u8>),
}

enum CaptureTarget<'a> {
    Stash(Option<(&'a str, &'a str, crate::StashDisplay, &'a mut crate::inventory_scan::GridScan)>),
    Altar { defer_only: bool },
    UniqueTooltip,
}

pub fn scan_stash(
    left: i32, top: i32,
    grids: Option<(&str, &str, crate::StashDisplay, &mut crate::inventory_scan::GridScan)>,
) -> Option<StashScan> {
    capture(left, top, CaptureTarget::Stash(grids), "", "", || {})
}

pub fn scan_altar(
    left: i32,
    top: i32,
    catalog: &str,
    reference: &str,
    defer_only: bool,
    progress: impl FnOnce(),
) -> Option<StashScan> {
    capture(
        left,
        top,
        CaptureTarget::Altar { defer_only },
        catalog,
        reference,
        progress,
    )
}

pub fn unique_tooltip(left: i32, top: i32) -> Option<StashScan> {
    capture(left, top, CaptureTarget::UniqueTooltip, "", "", || {})
}

pub fn favours_visible_on_screen(left: i32, top: i32) -> bool {
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return false;
        }
        let pixel = |x, y| {
            let color = GetPixel(screen, left + x, top + y).to_le_bytes();
            [color[0], color[1], color[2]]
        };
        let visible = crate::ritual_altar::favours_visible(pixel)
            || crate::ritual_altar::tooltip_obscures_ritual_panel(pixel);
        ReleaseDC(null_mut(), screen);
        visible
    }
}

fn capture(
    left: i32,
    top: i32,
    target: CaptureTarget<'_>,
    catalog: &str,
    reference: &str,
    progress: impl FnOnce(),
) -> Option<StashScan> {
    const X: i32 = 70;
    const Y: i32 = 160;
    let capture_grid = matches!(target, CaptureTarget::Stash(Some(_)));
    let capture_x = if capture_grid {
        0
    } else if matches!(target, CaptureTarget::Stash(_)) {
        40
    } else {
        X
    };
    let capture_y = if capture_grid { 0 } else { Y };
    let (width, height) = if capture_grid {
        (2560, 1170)
    } else if matches!(target, CaptureTarget::UniqueTooltip) {
        (2460, 1190)
    } else {
        (1260 - capture_x, 910)
    };
    capture_pixels(left + capture_x, top + capture_y, width, height, |sample| {
        let pixel = |x, y| sample(x - capture_x, y - capture_y);
        let mut occupied = None;
        let rune_header = [
            (85, 167, [66, 69, 68]),
            (95, 175, [90, 80, 64]),
            (140, 170, [92, 87, 78]),
            (490, 170, [161, 150, 132]),
            (610, 178, [137, 126, 110]),
            (702, 170, [135, 126, 104]),
            (736, 180, [129, 116, 90]),
            (750, 190, [98, 96, 88]),
        ];
        if matches!(target, CaptureTarget::UniqueTooltip) {
            if crate::ritual_altar::detect(pixel).is_some()
                || crate::ritual_altar::tooltip_obscures_ritual_panel(pixel)
            {
                occupied = Some(StashScan::UniqueTooltip(crate::runeshape::bitmap(
                    (X, Y, width, height),
                    pixel,
                )));
            }
        } else if let CaptureTarget::Altar { defer_only } = target {
            if !defer_only || crate::ritual_altar::defer_active(pixel) {
                occupied = crate::ritual_altar::detect_with_catalog(
                    pixel, catalog, reference, progress,
                )
                .map(StashScan::Altar);
            }
        } else if matches_samples(
            &rune_header,
            rune_header.iter().map(|&(x, y, _)| pixel(x, y)),
        ) {
            occupied =
                Some(StashScan::Runeshape(crate::runeshape::reward_bitmap(pixel)));
        }
        if matches!(target, CaptureTarget::Stash(_))
            && occupied.is_none()
            && let Some(tab) = detect_stash_tab(pixel)
        {
            occupied = Some(StashScan::Items(tab, scan_slots(tab, pixel)));
        }
        if let CaptureTarget::Stash(Some((snapshot, catalog, display, grids))) = target {
            *grids = crate::inventory_scan::scan(pixel, snapshot, catalog, display, occupied.is_none());
        }
        occupied
    }).flatten()
}

pub(crate) fn capture_pixels<T>(
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    read: impl FnOnce(&dyn Fn(i32, i32) -> [u8; 3]) -> T,
) -> Option<T> {
    const SRCCOPY: u32 = 0x00cc0020;
    // Sample a single screen capture for each manual scan.
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(screen);
        // Top-down BGRA so every slot and OCR crop reads from the same memory copy.
        let info = [40, width, -height, (32 << 16) | 1, 0, 0, 0, 0, 0, 0];
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(screen, info.as_ptr(), 0, &mut bits, null_mut(), 0);
        let mut occupied = None;
        if !memory.is_null() && !bitmap.is_null() && !bits.is_null() {
            let previous = SelectObject(memory, bitmap);
            if !previous.is_null() && previous as isize != -1 {
                if BitBlt(
                    memory,
                    0,
                    0,
                    width,
                    height,
                    screen,
                    left,
                    top,
                    SRCCOPY,
                ) != 0
                {
                    GdiFlush();
                    let pixels = std::slice::from_raw_parts(
                        bits.cast::<u8>(),
                        (width * height * 4) as usize,
                    );
                    let pixel = |x: i32, y: i32| {
                        let offset = ((y * width + x) * 4) as usize;
                        [pixels[offset + 2], pixels[offset + 1], pixels[offset]]
                    };
                    occupied = Some(read(&pixel));
                }
                SelectObject(memory, previous);
            }
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !memory.is_null() {
            DeleteDC(memory);
        }
        ReleaseDC(null_mut(), screen);
        occupied
    }
}

fn has_stack_indicator(x: i32, y: i32, pixel: impl Fn(i32, i32) -> [u8; 3]) -> bool {
    // shortcut: count near-white stack text at the slot's upper-left, use glyph matching if themes vary.
    (x + 7..x + 31)
        .flat_map(|x| (y - 49..y - 31).map(move |y| (x, y)))
        .filter(|&(x, y)| pixel(x, y).iter().all(|&channel| channel >= 220))
        .take(8)
        .count()
        == 8
}

#[cfg(test)]
mod tests {
    #[test]
    fn currency_labels_and_hover_share_the_same_slots_inside_a_folder() {
        let normal = Tab::Currency { in_folder: false };
        let folder = Tab::Currency { in_folder: true };
        for (index, &(x, y, item)) in normal.slots().iter().enumerate() {
            let (badge_x, badge_y) = normal.badge_position(x, y, item);
            assert_eq!(folder.badge_position(x, y, item), (badge_x, badge_y + 47));
            let mut occupied = [false; CURRENCY_SLOTS.len()];
            occupied[index] = true;
            let point = (badge_x + 10, badge_y + 49);
            assert_eq!(hovered_item(folder, point, &occupied), Some(index));
            assert!(folder.badge_hovered(index, point));
        }
        assert!(Tab::max_slots() >= normal.slots().len());
    }

    #[test]
    fn stash_layouts_match_their_signatures_and_keep_badges_hoverable() {
        for (tab, samples) in STASH_LAYOUTS {
            assert_eq!(
                detect_stash_tab(|x, y| samples
                    .iter()
                    .find(|&&(sx, sy, _)| (sx, sy) == (x, y))
                    .map_or([255; 3], |&(_, _, color)| color)),
                Some(tab),
            );
            for (index, &(x, y, item)) in tab.slots().iter().enumerate() {
                let (left, _, right, bottom) = tab.bounds(x, y, item);
                let (badge_x, badge_y) = tab.badge_position(x, y, item);
                assert!(badge_x >= left + 5);
                assert!(badge_x + crate::overlay_marker::PRICE_WIDTH <= right - 5);
                assert_eq!(badge_y + crate::overlay_marker::PRICE_HEIGHT, bottom - 5);
                assert!(tab.badge_hovered(index, (badge_x + crate::overlay_marker::PRICE_WIDTH / 2, badge_y)));
            }
        }
    }

    #[test]
    fn augment_page_changes_dismiss_the_previous_prices() {
        for tab in [
            Tab::Runes,
            Tab::KalguuranRunes,
            Tab::SoulCores,
            Tab::Idols,
            Tab::AncientAugments,
        ] {
            for x in [280, 363, 446, 529, 612] {
                assert!(tab.subtab_clicked((x, 215)));
            }
            assert!(!tab.subtab_clicked((280, 268)));
        }
    }

    #[test]
    fn breach_catalysts_signature_rejects_the_inactive_button() {
        let pixel = |x, y| {
            if [(264, 235), (322, 235), (377, 235)].contains(&(x, y)) {
                return [100, 83, 42];
            }
            BREACH_SAMPLES
                .iter()
                .find(|&&(sx, sy, _)| (sx, sy) == (x, y))
                .map_or([255; 3], |&(_, _, color)| color)
        };
        assert_eq!(detect_stash_tab(pixel), None);
    }

    use super::*;

    #[test]
    fn fragment_badges_are_centered_and_hide_across_the_entire_wide_slot() {
        let tab = Tab::Fragments;
        let (x, y, item) = FRAGMENT_SLOTS[9];
        assert_eq!(tab.badge_position(x, y, item), (208, 778));
        let mut occupied = [false; FRAGMENT_SLOTS.len()];
        occupied[9] = true;
        assert_eq!(hovered_item(tab, (300, 740), &occupied), Some(9));
        assert_eq!(hovered_item(tab, (320, 740), &occupied), None);
    }

    #[test]
    fn fragment_fingerprint_requires_the_selected_fragments_button() {
        let mut colors = FRAGMENT_SAMPLES.map(|sample| sample.2);
        assert!(matches_samples(&FRAGMENT_SAMPLES, colors));
        colors[..6].fill([56, 47, 27]);
        assert!(!matches_samples(&FRAGMENT_SAMPLES, colors));
    }

    #[test]
    fn accepts_ritual_and_rejects_currency_tab() {
        assert!(matches_samples(&SAMPLES, SAMPLES.map(|sample| sample.2)));
        assert!(!matches_samples(
            &SAMPLES,
            [
                [6, 6, 30],
                [11, 7, 29],
                [44, 43, 39],
                [51, 50, 46],
                [38, 38, 34],
                [37, 37, 33],
                [7, 7, 31],
                [30, 30, 27],
                [63, 56, 45],
                [33, 33, 29],
                [31, 30, 27],
                [11, 11, 11],
            ]
        ));
        assert!(!matches_samples(&SAMPLES, [[0, 0, 0]; 12]));
    }

    #[test]
    fn distinguishes_bright_stack_indicators_from_empty_artwork() {
        assert!(has_stack_indicator(145, 509, |_, _| [240, 240, 240]));
        assert!(has_stack_indicator(548, 392, |_, _| [255, 255, 255]));
        assert!(!has_stack_indicator(145, 509, |_, _| [50, 38, 20]));
    }

    #[test]
    fn only_hides_badges_over_occupied_item_slots() {
        let mut occupied = [false; SLOTS.len()];
        occupied[6] = true;
        assert_eq!(hovered_item(Tab::Ritual, (183, 485), &occupied), Some(6));
        assert_eq!(hovered_item(Tab::Ritual, (265, 485), &occupied), None);
        assert_eq!(hovered_item(Tab::Ritual, (224, 485), &occupied), None);
        occupied[1] = true;
        assert_eq!(hovered_item(Tab::Ritual, (375, 231), &occupied), Some(1));
    }

    #[test]
    fn slot_edge_hides_other_prices_without_opening_the_breakdown() {
        let mut occupied = [false; SLOTS.len()];
        occupied[21] = true;
        assert_eq!(hovered_item(Tab::Ritual, (480, 720), &occupied), Some(21));
        assert!(Tab::Ritual.badge_hovered(21, (480, 720)));
        assert_eq!(hovered_item(Tab::Ritual, (480, 725), &occupied), Some(21));
        assert!(!Tab::Ritual.badge_hovered(21, (480, 725)));
        assert_eq!(hovered_item(Tab::Ritual, (449, 720), &occupied), Some(21));
        assert!(!Tab::Ritual.badge_hovered(21, (449, 720)));
        assert_eq!(hovered_item(Tab::Ritual, (480, 728), &occupied), None);
    }
}
