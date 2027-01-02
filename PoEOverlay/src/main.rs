#![windows_subsystem = "windows"]

// Keep console diagnostics and the Settings Debug tab on the same event stream.
macro_rules! println {
    ($($arg:tt)*) => {{
        let message = format!($($arg)*);
        std::println!("{message}");
        crate::debug_log::append("INFO", &message);
    }};
}
macro_rules! eprintln {
    ($($arg:tt)*) => {{
        let message = format!($($arg)*);
        std::eprintln!("{message}");
        crate::debug_log::append("ERROR", &message);
    }};
}

mod debug_log;
mod overlay_log_path;
mod shortcuts;
mod game_window;
mod overlay_marker;
mod item_artwork;
mod item_clipboard;
mod item_check;
mod item_prices;
mod instance;
mod inventory_scan;
mod market;
mod storage;
mod ritual_altar;
mod ritual_input;
mod ritual_session;
mod reward_artwork;
mod release_update;
mod ritual_market;
mod ritual_tab;
mod runeshape;
mod runeshape_quotes;
mod scan_feedback;
mod settings_bridge;
mod stack_count;
mod tauri_overlay;
#[path = "../settings-tauri/src/mod.rs"]
mod webview;

use overlay_marker::{OverlayMarker, TrayIcon};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use ritual_tab::Tab;

fn quote_fields<'a>(snapshot: &'a str, item: &str) -> &'a str {
    snapshot
        .lines()
        .skip(1)
        .filter_map(|row| row.split_once('\t'))
        .find_map(|(name, price)| {
            let matches = name.eq_ignore_ascii_case(item)
                || (item == "An Audience with the King"
                    && name.eq_ignore_ascii_case("Audience with the King"));
            (matches && !price.is_empty()).then_some(price)
        })
        .unwrap_or("")
}

fn altar_quote<'a>(snapshot: &'a str, item: &str, id: &str) -> ritual_altar::Quote<'a> {
    let mut legacy_quote = ("", None, None);
    for row in snapshot.lines().skip(1) {
        let mut fields = row.split('\t');
        let (Some(name), Some(price)) = (fields.next(), fields.next()) else {
            continue;
        };
        let mut next_value = || {
            fields
                .next()
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|value| value.is_finite() && *value > 0.0)
        };
        let exalted = next_value();
        let _chaos = next_value();
        let divine = next_value();
        if let Some(row_id) = fields.next().filter(|id| !id.is_empty()) {
            if row_id == id {
                return (price, divine, exalted);
            }
        } else if name.eq_ignore_ascii_case(item) && !price.is_empty() {
            legacy_quote = (price, divine, exalted);
        }
    }
    legacy_quote
}

fn altar_thresholds(path: &std::path::Path) -> (f64, f64, f64) {
    let contents =
        std::fs::read_to_string(path.with_extension("altar-threshold")).unwrap_or_default();
    let mut values = contents.lines().map(|value| {
        value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value >= 0.0)
    });
    (
        values.next().flatten().unwrap_or(0.0),
        values.next().flatten().unwrap_or(200.0),
        values.next().flatten().unwrap_or(0.0),
    )
}

fn altar_catalog(path: &std::path::Path, snapshot: Option<&str>, extension: &str) -> String {
    let league = snapshot_league(snapshot);
    let catalog = std::fs::read_to_string(path.with_extension(extension)).unwrap_or_default();
    catalog
        .lines()
        .filter_map(|row| {
            let (row_league, record) = row.split_once('\t')?;
            (row_league == league).then_some(record)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn snapshot_league(snapshot: Option<&str>) -> &str {
    snapshot.and_then(|data| data.lines().next())
        .and_then(|header| header.split('\t').next())
        .unwrap_or("")
}

fn show_empty_slots(snapshot: &str) -> bool {
    snapshot.lines().next().is_some_and(|header| header.split('\t').nth(2) == Some("show-empty"))
}

#[derive(Clone, Copy, PartialEq)]
struct StashDisplay {
    minimum: f64,
    breakdown: bool,
}

impl StashDisplay {
    fn read(path: &std::path::Path) -> Self {
        let saved = std::fs::read(path.with_extension("stash-display.json"))
            .ok()
            .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok());
        let minimum = saved.as_ref().and_then(|data| data["minimum"].as_f64());
        let breakdown = saved.as_ref().and_then(|data| data["breakdown"].as_bool());
        match (minimum, breakdown) {
            (Some(minimum), Some(breakdown)) if minimum >= 0.0 => Self { minimum, breakdown },
            _ => Self { minimum: 0.0, breakdown: true },
        }
    }

    fn allows_price(self, quote: &str) -> bool {
        let mut fields = quote.split('\t');
        fields.next().is_some_and(|label| !label.is_empty())
            && (self.minimum == 0.0
                || fields.next()
                    .and_then(|price| price.parse::<f64>().ok())
                    .is_some_and(|price| price.is_finite() && price >= self.minimum))
    }
}

fn scan_rewards(
    left: i32,
    top: i32,
    catalog: &str,
    reference: &str,
    defer_only: bool,
    loading: &mut Option<overlay_marker::AltarPanel>,
) -> Option<ritual_tab::StashScan> {
    ritual_tab::scan_altar(left, top, catalog, reference, defer_only, || {
        *loading = Some(overlay_marker::AltarPanel::scanning(left, top));
        OverlayMarker::dispatch_messages();
    })
}

fn stack_breakdown(fields: &str, count: Option<u32>) -> String {
    let Some(count) = count else {
        return "Stack count unavailable\nReopen the overlay to read it again".into();
    };
    let mut fields = fields.split('\t');
    let unit_price = fields.next().unwrap_or("");
    let mut text = format!("{count} items × {unit_price} each");
    for (unit, value) in ["Exalted", "Chaos", "Divine"].into_iter().zip(fields) {
        if let Ok(value) = value.parse::<f64>()
            && value.is_finite()
            && value > 0.0
        {
            let total = value * f64::from(count);
            let total = if total < 0.01 {
                format!("{total:.6}")
            } else {
                format!("{total:.2}")
            };
            text.push_str(&format!("\n{total} {unit}"));
        }
    }
    if !text.contains('\n') {
        text.push_str("\nRefresh prices for currency totals");
    }
    text
}

fn compact_stash_amount(value: f64) -> Option<String> {
    if value >= 1_000_000_000_000.0 {
        return Some(format!("{value:.2e}"));
    }
    let (scale, suffix) = if value >= 1_000_000_000.0 {
        (1_000_000_000.0, "b")
    } else if value >= 1_000_000.0 {
        (1_000_000.0, "m")
    } else if value >= 1_000.0 {
        (1_000.0, "k")
    } else {
        return None;
    };
    Some(format!("{}{suffix}", (value / scale * 10.0).floor() / 10.0))
}

fn stash_breakdown(fields: &str, count: Option<u32>) -> String {
    let mut rates = fields.split('\t').skip(1);
    let exalted = rates.next();
    let chaos = rates.next();
    let divine = rates.next();
    [("Divine", divine), ("Chaos", chaos), ("Exalted", exalted)]
        .map(|(unit, rate)| {
            let value = rate
                .and_then(|rate| rate.parse::<f64>().ok())
                .filter(|value| value.is_finite() && *value > 0.0);
            let mut each = value.map_or_else(|| "—".into(), |value| value.to_string());
            if let Some(compact) = value.and_then(compact_stash_amount) {
                each = compact;
            } else if let Some(point) = each.find('.') {
                each.truncate(point + 3);
                each.truncate(each.trim_end_matches('0').trim_end_matches('.').len());
            }
            let total = value
                .zip(count)
                .map(|(value, count)| {
                    let total = value * f64::from(count);
                    if let Some(compact) = compact_stash_amount(total) {
                        compact
                    } else if total < 0.01 {
                        format!("{total:.6}")
                    } else {
                        format!("{total:.2}")
                    }
                })
                .unwrap_or_else(|| "—".into());
            format!("{unit}\t{each}\t{total}")
        })
        .join("\n")
}

fn outside_stash_contents((x, y): (i32, i32), (left, top): (i32, i32)) -> bool {
    !(0..885).contains(&(x - left)) || !(166..1240).contains(&(y - top))
}

fn shortcut_pressed(
    chord: (u8, bool, bool),
    modifiers: (bool, bool, bool, bool),
    keys_down: &[bool; 256],
    keys_were_down: &[bool; 256],
) -> bool {
    let (key, needs_shift, needs_alt) = chord;
    let (control, shift, alt, windows) = modifiers;
    let key = usize::from(key);
    control && !windows && shift == needs_shift && alt == needs_alt && keys_down[key] && !keys_were_down[key]
}

#[derive(Debug, PartialEq, Eq)]
enum PriceShortcutTarget {
    Ritual,
    CloseRuneshaping,
    CloseStash,
    Detect,
}

fn price_shortcut_target(
    ritual_requested: bool,
    ritual_active: bool,
    close_runeshaping: bool,
    close_stash: bool,
    favours_visible: impl FnOnce() -> bool,
) -> PriceShortcutTarget {
    if ritual_requested && (ritual_active || favours_visible()) {
        PriceShortcutTarget::Ritual
    } else if close_runeshaping {
        PriceShortcutTarget::CloseRuneshaping
    } else if close_stash {
        PriceShortcutTarget::CloseStash
    } else {
        PriceShortcutTarget::Detect
    }
}

fn stash_dismissal(now: u8, previous: u8, outside: bool) -> Option<&'static str> {
    let pressed = now & !previous;
    if pressed & 1 != 0 {
        Some("Escape")
    } else if pressed & 8 != 0 {
        Some("inventory key")
    } else if pressed & 2 != 0 && outside {
        Some("click outside the stash")
    } else if pressed & 4 != 0 {
        Some("movement key")
    } else if pressed & OverlayMarker::SPACE_INPUT != 0 {
        Some("Space")
    } else {
        None
    }
}

fn runeshape_dismissed(input: u8, previous_input: u8) -> bool {
    stash_dismissal(input, previous_input, true).is_some()
}

fn refresh_opacity(opacity: u8, loading: bool) -> u8 {
    if loading {
        opacity.saturating_sub(20)
    } else {
        opacity.saturating_add(4)
    }
}

fn session_opacity(opacity: u8, focused: bool, opening: bool) -> u8 {
    if !focused {
        0
    } else if opening {
        opacity.saturating_add(8)
    } else {
        opacity.saturating_sub(64)
    }
}

fn session_lost_focus(game_available: bool, foreground: u32, panel: Option<u32>) -> bool {
    !game_available && foreground != 0 && panel != Some(foreground)
}

fn started_game(last_window: &mut Option<usize>, current_window: Option<usize>) -> bool {
    if current_window.is_none() || *last_window == current_window {
        return false;
    }
    *last_window = current_window;
    true
}

fn main() -> std::process::ExitCode {
    if let Some(mode @ ("--settings" | "--live-overlay" | "--quick-regex" | "--currency-strip" | "--loot-filter" | "--item-check")) =
        std::env::args_os().nth(1).as_deref().and_then(std::ffi::OsStr::to_str)
    {
        webview::run(mode);
        return std::process::ExitCode::SUCCESS;
    }
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("CompanionIO: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let command_name = command.as_deref().and_then(std::ffi::OsStr::to_str);
    if command_name == Some("--license") {
        print!("{}", include_str!("../../LICENSE"));
        return Ok(());
    }
    if command_name == Some("--price-cache") {
        let mode = args.next();
        let path = args.next().map(PathBuf::from)
            .ok_or_else(|| io::Error::other("A price snapshot path is required"))?;
        let result = match mode.as_deref().and_then(std::ffi::OsStr::to_str) {
            Some("snapshot") => ritual_market::read_prices(&path, true)?,
            Some("status") if path.is_file() => ritual_market::price_status(&path, false)?,
            Some("refresh") if path.is_file() => serde_json::json!(market::refresh(&path, true, false)?),
            Some("status" | "refresh") => serde_json::Value::Null,
            _ => return Err(io::Error::other("Unknown price cache command")),
        };
        serde_json::to_writer(std::io::stdout().lock(), &result)?;
        return Ok(());
    }
    if command_name == Some("--check-runtime") {
        let settings = settings_bridge::request("load", &serde_json::json!({}))?;
        if !settings["catalog"].is_object() || !settings["affix_types"].is_object() {
            return Err(io::Error::other("The runtime could not load the game catalogs"));
        }
        return Ok(());
    }
    if command.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unknown command. Start CompanionIO without command-line arguments.",
        ));
    }
    let Some(_instance) = instance::claim()? else {
        if !TrayIcon::activate_existing()? {
            instance::show_running_notice();
        }
        return Ok(());
    };
    let profile = if overlay_log_path::is_portable() { "portable" } else { "installed" };
    println!("CompanionIO started with the {profile} profile.");
    if !game_window::enable_per_monitor_dpi() {
        return Err(io::Error::other(
            "Could not enable per-monitor DPI awareness",
        ));
    }
    let tray = TrayIcon::new()?;
    tauri_overlay::start(webview_command("--live-overlay")?)?;

    let directory = settings_bridge::price_directory()?;
    std::fs::create_dir_all(&directory)?;
    let price_path = directory.join("poe-overlay.tsv");
    let mut snapshot = match std::fs::read_to_string(&price_path) {
        Ok(data) => Some(data),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let labels = (0..Tab::max_slots())
        .map(|_| {
            let marker = OverlayMarker::new(" ")?;
            marker.set_opacity(0)?;
            marker.show(0, 0)?;
            Ok(marker)
        })
        .collect::<io::Result<Vec<_>>>()?;
    let price_path = std::path::absolute(price_path)?;

    let mut initialize_prices = snapshot.is_none().then(|| {
        let path = price_path.clone();
        std::thread::spawn(move || market::initialize(&path))
    });
    let loading_path = price_path.with_extension(format!("{}.loading", std::process::id()));
    let dismiss_path = loading_path.with_extension("dismiss");
    let quick_regex_request = loading_path.with_extension("quick-regex-open");
    let _ = std::fs::remove_file(&quick_regex_request);

    let shortcut_path = shortcuts::path().ok();
    let mut bindings = shortcuts::load(shortcut_path.as_deref());
    let mut last_shortcut_reload = std::time::Instant::now();
    println!(
        "In PoE 2: {} toggles stash and inventory, {} checks an item, and {} opens Item Check.",
        bindings["stash"], bindings["itemCheck"], bindings["itemAdvanced"],
    );

    let mut enabled = false;
    let mut tab = Tab::Ritual;
    let mut occupied = Vec::new();
    let mut stack_counts = Vec::new();
    let breakdown = OverlayMarker::new(" ")?;
    breakdown.set_opacity(0)?;
    let mut previous_breakdown = None;
    let mut previous = None;
    let mut previous_hover = None;
    let mut keys_were_down = [false; 256];
    let mut loot_filter: Option<Child> = None;
    let mut quick_regex: Option<Child> = None;
    let mut quick_regex_game = None;
    let mut settings: Option<Child> = None;
    let mut league_panel = false;
    let mut league_settings_requested = false;
    let mut tray_settings_requested = false;
    let mut strip_attempted = false;
    let mut last_reload = std::time::Instant::now();
    let mut last_price_read = last_reload;
    let mut price_stamp = None;
    let mut was_loading = false;
    let mut opacity = 255;
    let mut session_alpha = 0;

    let mut previous_input = OverlayMarker::stash_input();
    let mut hover_reported = false;
    let mut rune_prices = runeshape::RunePrices::default();
    let mut altar_panel: Option<overlay_marker::AltarPanel> = None;
    let mut altar_scan = None;
    let mut rendered_market = None;
    let mut ritual_market = ritual_market::RitualMarket::new();
    let mut price_revision = 0_u64;
    let mut thresholds = altar_thresholds(&price_path);
    let mut stash_display = StashDisplay::read(&price_path);
    let mut altar_owner = 0;
    let mut altar_suspended = false;
    let mut last_favours_check = std::time::Instant::now();
    let mut catalog_job: Option<std::thread::JoinHandle<io::Result<()>>> = None;
    let mut catalog_attempt = None::<(String, std::time::Instant)>;
    let mut ritual_session = ritual_session::RitualSession::default();
    let mut last_game_window = None;
    let mut startup_notice: Option<overlay_marker::StartupNotice> = None;
    let mut scan_feedback: Option<scan_feedback::ScanFeedback> = None;
    let mut item_prices = item_prices::ItemPrices::default();
    let mut grid_prices = inventory_scan::GridPrices::default();
    loop {
        let mut prices_changed = false;
        let mut stash_display_changed = false;
        if initialize_prices.as_ref().is_some_and(|job| job.is_finished()) {
            match initialize_prices.take().unwrap().join() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => eprintln!("Could not initialize the active league: {error}"),
                Err(_) => eprintln!("The active league initialization worker panicked."),
            }
            if let Ok(data) = std::fs::read_to_string(&price_path)
                && snapshot.as_ref() != Some(&data)
            {
                snapshot = Some(data);
                prices_changed = true;
            }
        }
        if catalog_job.as_ref().is_some_and(|job| job.is_finished()) {
            match catalog_job.take().unwrap().join() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => eprintln!("Could not refresh the Ritual artwork catalog: {error}"),
                Err(_) => eprintln!("The Ritual artwork catalog worker panicked."),
            }
        }
        OverlayMarker::dispatch_messages();
        if tray.exit_requested() {
            return Ok(());
        }
        tray_settings_requested |= tray.take_settings_request();
        let mut shortcuts_changed = false;
        if last_shortcut_reload.elapsed() >= Duration::from_secs(1) {
            last_shortcut_reload = std::time::Instant::now();
            let saved = shortcuts::load(shortcut_path.as_deref());
            shortcuts_changed = saved != bindings;
            bindings = saved;
        }
        let mut keys_down = [false; 256];
        for chord in bindings.values().filter_map(|binding| shortcuts::chord(binding)) {
            keys_down[usize::from(chord.0)] = OverlayMarker::key_down(chord.0);
        }
        let control = OverlayMarker::key_down(0x11);
        let shift = OverlayMarker::key_down(0x10);
        let alt = OverlayMarker::key_down(0x12);
        let windows = [0x5b, 0x5c].into_iter().any(OverlayMarker::key_down);
        let triggered = |action: &str| {
            !shortcuts_changed && shortcuts::chord(&bindings[action]).is_some_and(|chord| {
                shortcut_pressed(chord, (control, shift, alt, windows), &keys_down, &keys_were_down)
            })
        };
        let tooltip_requested = triggered("tooltip");
        let [stash_toggled, runeshape_toggled, ritual_toggled] =
            shortcuts::PRICE_ACTIONS.map(triggered);
        let loot_filter_requested = triggered("lootFilter");
        let regex_requested = triggered("quickRegex");
        let settings_requested = triggered("settings");
        let requested_item_check = ["itemAdvanced", "itemCheck"].into_iter().find(|action| triggered(action));
        keys_were_down = keys_down;
        let input = OverlayMarker::stash_input();
        let dismissal_previous = if control || shift || alt || windows {
            previous_input | OverlayMarker::SPACE_INPUT
        } else {
            previous_input
        };
        let active_game = game_window::active_poe2_window();
        if loot_filter_requested
            && let Some((window, _)) = active_game
            && !loot_filter.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
        {
            loot_filter = match webview_command("--loot-filter")?
                .arg(&price_path).arg(&loading_path).arg(std::process::id().to_string())
                .arg(window.to_string())
                .creation_flags(0x08000000).spawn()
            {
                Ok(child) => Some(child),
                Err(error) => {
                    eprintln!("Could not open the loot filter editor: {error}");
                    None
                }
            };
        }
        let game = active_game.as_ref().map(|(_, bounds)| bounds);
        tauri_overlay::place_game(game);
        if scan_feedback.as_ref().is_some_and(|notice| !notice.is_current(active_game.as_ref())) {
            scan_feedback = None;
        }
        let item_notice = item_prices.poll(active_game, input & !dismissal_previous != 0, &price_path, &loading_path);
        if let Err(error) = &item_notice {
            eprintln!("Item check failed: {error}");
        }
        if let Some(action) = requested_item_check {
            println!("{} detected for item check. Foreground PoE 2: {}.", bindings[action], active_game.is_some());
        }
        if let Some(target) = active_game {
            match item_notice {
                Ok(Some(message)) => scan_feedback = scan_feedback::ScanFeedback::show(target, &message),
                Err(error) => scan_feedback = scan_feedback::ScanFeedback::show(target, &error.to_string()),
                Ok(None) => {}
            }
            if let Some(action) = requested_item_check {
                item_prices.start(&price_path, target, action == "itemAdvanced");
            }
        }
        if game.is_none()
            || startup_notice
                .as_ref()
                .is_some_and(|notice| !notice.update())
        {
            startup_notice = None;
        }
        if let Some((window, bounds)) = &active_game
            && started_game(&mut last_game_window, Some(*window))
        {
            startup_notice = match OverlayMarker::startup_notice(*window, bounds) {
                Ok(notice) => Some(notice),
                Err(error) => {
                    eprintln!("Could not show the CompanionIO startup notice: {error}");
                    None
                }
            };
        }
        if let Some(child) = &mut quick_regex
            && !matches!(child.try_wait(), Ok(None))
        {
            quick_regex = None;
        }
        let open_regex = game.is_some() && std::fs::remove_file(&quick_regex_request).is_ok();
        if (open_regex || regex_requested)
            && let Some((window, bounds)) = active_game
        {
            let owner = game_window::window_process_id(window);
            let target = (window, owner, bounds);
            if let Some(mut child) = quick_regex.take() {
                use std::io::Write;
                let delivered = quick_regex_game == Some(target)
                    && child.stdin.as_mut().is_some_and(|input| {
                        input.write_all(if open_regex { b"open\n" } else { b"toggle\n" }).is_ok()
                    });
                if delivered {
                    quick_regex = Some(child);
                } else {
                    if child.kill().is_ok() {
                        let _ = child.wait();
                    }
                }
            }
            if quick_regex.is_none() {
                let mut command = webview_command("--quick-regex")?;
                command.arg(&price_path).arg(&loading_path).arg(std::process::id().to_string());
                match command
                    .creation_flags(0x08000000)
                    .stdin(std::process::Stdio::piped())
                    .args([
                        owner.to_string(),
                        bounds.left.to_string(),
                        bounds.top.to_string(),
                        bounds.right.to_string(),
                        bounds.bottom.to_string(),
                    ])
                    .spawn()
                {
                    Ok(child) => {
                        quick_regex = Some(child);
                        quick_regex_game = Some(target);
                    }
                    Err(error) => eprintln!("Could not open Quick Regex: {error}"),
                }
            }
        }
        let mut loading = settings.is_some() && loading_path.exists();
        let mut settings_finished = false;
        if settings.is_some() {
            let finished = settings.as_mut().and_then(|child| match child.try_wait() {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("Could not check settings process: {error}");
                    None
                }
            });
            if let Some(status) = finished {
                settings_finished = true;
                settings = None;
                loading = false;
                if league_panel {
                    strip_attempted = false;
                }
                if !status.success() {
                    eprintln!("Settings panel exited with {status}.");
                }
            }
        }
        if !loading && (settings_finished || was_loading
            || ((settings.is_some() || game.is_some()) && last_reload.elapsed() >= Duration::from_millis(250)))
        {
            last_reload = std::time::Instant::now();
            // Rebuilt snapshots can retain the feed timestamp even when prices change.
            let stamp = std::fs::metadata(&price_path).ok().map(|file| (file.modified().ok(), file.len()));
            if (settings_finished || was_loading || stamp != price_stamp
                || last_price_read.elapsed() >= Duration::from_secs(5))
                && let Ok(data) = std::fs::read_to_string(&price_path)
            {
                last_price_read = last_reload;
                price_stamp = stamp;
                if snapshot.as_deref() != Some(&data) {
                    snapshot = Some(data);
                    prices_changed = true;
                }
            }
            thresholds = altar_thresholds(&price_path);
            let next_display = StashDisplay::read(&price_path);
            stash_display_changed = next_display != stash_display;
            stash_display = next_display;
        }
        was_loading = loading;
        let market_league = snapshot_league(snapshot.as_deref());
        if prices_changed {
            price_revision += 1;
        }
        league_settings_requested |= settings_requested && game.is_some();
        if game.is_none() {
            league_settings_requested = false;
        }
        if (tray_settings_requested || league_settings_requested)
            && league_panel
            && let Some(child) = &settings
            && game_window::focus_settings_window(child.id())
        {
            tray_settings_requested = false;
            league_settings_requested = false;
        }
        let open_league = (tray_settings_requested || league_settings_requested)
            && initialize_prices.is_none();
        if (stash_toggled || runeshape_toggled || ritual_toggled || tooltip_requested)
            && let Some(game_window) = active_game
        {
            let bounds = &game_window.1;
            scan_feedback = None;
            let mut feedback = None;
            let mut close_altar = false;
            let unsupported_size;
            if bounds.supports_price_scans() {
                let shortcut_target = price_shortcut_target(
                    ritual_toggled && !tooltip_requested,
                    altar_panel.is_some() || ritual_session.has_pending_scan(),
                    runeshape_toggled && rune_prices.is_active(),
                    stash_toggled && (enabled || grid_prices.currency_panel().is_some()),
                    || ritual_tab::favours_visible_on_screen(bounds.left, bounds.top),
                );
                if tooltip_requested {
                    close_altar = true;
                    rune_prices.hide();
                    if let Some(cell) = OverlayMarker::cursor_position()
                        .and_then(|(x, y)| ritual_altar::cell_at((x - bounds.left, y - bounds.top)))
                        && let Some(ritual_tab::StashScan::UniqueTooltip(bitmap)) =
                            ritual_tab::unique_tooltip(bounds.left, bounds.top)
                    {
                        if let Err(error) = rune_prices.start_scan(bitmap, &price_path, Some(cell))
                        {
                            eprintln!("Could not scan unique tooltip: {error}");
                            feedback = Some("Could not start the tooltip scan. Try again.");
                        } else {
                            enabled = false;
                            println!("Looking up the Ritual unique tooltip.");
                        }
                    } else {
                        feedback = Some("Hover a unique reward in Ritual Favours, then scan its tooltip.");
                    }
                } else if shortcut_target == PriceShortcutTarget::Ritual {
                    enabled = false;
                    grid_prices.clear();
                    rune_prices.hide();
                    altar_panel = None;
                    ritual_session.cancel();
                    ritual_session.request_scan(std::time::Instant::now());
                    println!("Ritual shortcut selected Favours.");
                } else if shortcut_target == PriceShortcutTarget::CloseRuneshaping {
                    rune_prices.hide();
                } else if shortcut_target == PriceShortcutTarget::CloseStash {
                    if enabled {
                        println!("{} overlay closed with {}.", tab.name(), bindings["stash"]);
                    } else {
                        println!("Stash and inventory grid prices closed with {}.", bindings["stash"]);
                    }
                    enabled = false;
                    grid_prices.clear();
                } else {
                    let data = snapshot.as_deref().unwrap_or_default();
                    let catalog = if stash_toggled {
                        inventory_scan::cached_artwork(&price_path, market_league)
                    } else {
                        String::new()
                    };
                    let mut grids = inventory_scan::GridScan::default();
                    let scan = ritual_tab::scan_stash(bounds.left, bounds.top, stash_toggled.then_some((
                        data, &catalog, stash_display, &mut grids,
                    )));
                    let grid_recognized = grids.recognized();
                    let stash_has_no_prices = grids.stash_prices == Some(0);
                    if grid_recognized {
                        strip_attempted = false;
                        for (panel, count) in [("Inventory", grids.inventory_prices), ("Regular stash", grids.stash_prices)] {
                            if let Some(count) = count {
                                println!("{panel} grid detected. Showing {count} stack prices from {} cached icons.", catalog.lines().count());
                            }
                        }
                        grid_prices.show(game_window, grids)?;
                    }
                    match scan {
                        Some(ritual_tab::StashScan::Items(detected, slots)) if stash_toggled => {
                            close_altar = true;
                            rune_prices.hide();
                            tab = detected;
                            (occupied, stack_counts) = slots.into_iter().unzip();
                            enabled = true;
                            prices_changed = true;
                            hover_reported = false;
                            strip_attempted = false;
                            let (known_quotes, visible_quotes) = snapshot.as_deref().map_or((0, 0), |data| {
                                let show_empty = show_empty_slots(data);
                                tab.slots().iter().zip(&occupied).fold(
                                    (0, 0), |(known, visible), ((_, _, item), &filled)| {
                                        let quote = quote_fields(data, item);
                                        let displayed = stash_display.allows_price(quote) && (show_empty || filled);
                                        (known + usize::from(!quote.is_empty()), visible + usize::from(displayed))
                                    },
                                )
                            });
                            println!(
                                "{} recognized. {known_quotes}/{} slots have quotes.",
                                tab.name(),
                                tab.slots().len()
                            );
                            if known_quotes == 0 {
                                feedback = Some("No cached prices for this stash tab.");
                            } else if visible_quotes == 0 {
                                feedback = Some(if stash_display.minimum > 0.0 {
                                    "No visible stash prices meet your minimum."
                                } else {
                                    "No priced stacks detected in this stash tab."
                                });
                            }
                        }
                        Some(ritual_tab::StashScan::Runeshape(bitmap)) if runeshape_toggled => {
                            if let Err(error) = rune_prices.start(bitmap, &price_path) {
                                eprintln!("Could not scan Runeshape rewards: {error}");
                                feedback = Some("Could not start the Runeshaping scan. Try again.");
                            } else {
                                enabled = false;
                                close_altar = true;
                            }
                        }
                        Some(
                            ritual_tab::StashScan::Altar(_)
                            | ritual_tab::StashScan::UniqueTooltip(_),
                        ) => {
                            unreachable!("stash capture cannot scan the altar")
                        }
                        None if stash_toggled && grid_recognized => {
                            if !grid_prices.visible() || stash_has_no_prices {
                                feedback = Some(if catalog.is_empty() {
                                    "Item artwork cache is being prepared. Try again after it refreshes."
                                } else if stash_has_no_prices {
                                    "No stacks with cached prices recognized in this stash tab."
                                } else {
                                    "No recognized stacks with cached prices in the open grids."
                                });
                            }
                        }
                        None if ritual_toggled => {
                            ritual_session.request_scan(std::time::Instant::now());
                        }
                        None if stash_toggled => {
                            feedback = Some("Open your inventory or a supported stash tab and scan again.");
                        }
                        _ if ritual_toggled => {
                            feedback = Some("Open Ritual Favours and press the Ritual shortcut again.");
                        }
                        _ if runeshape_toggled => {
                            feedback = Some("Open the Runeshaping window and press the Runeshaping shortcut again.");
                        }
                        _ => {}
                    }
                }
            } else {
                let (width, height) = bounds.size();
                unsupported_size = format!(
                    "Game window detected at {width} × {height}.\nSet the game to 2560 × 1440 to scan prices."
                );
                feedback = Some(unsupported_size.as_str());
            }
            if close_altar {
                altar_panel = None;
                ritual_session.cancel();
            }
            if let Some(message) = feedback {
                println!("{message}");
                scan_feedback = scan_feedback::ScanFeedback::show(game_window, message);
            }
        }
        if stash_toggled
            && game.is_none()
            && !league_panel
            && settings
                .as_ref()
                .is_some_and(|child| child.id() == game_window::foreground_process_id())
        {
            enabled = false;
        }
        let game_origin = game
            .as_ref()
            .filter(|bounds| bounds.supports_price_scans())
            .map(|bounds| (bounds.left, bounds.top));
        let pressed = input & !dismissal_previous;
        let over_currency_picker = !league_panel && pressed & 2 != 0
            && settings.as_ref().is_some_and(|child| {
                OverlayMarker::cursor_position().is_some_and(|cursor| {
                    game_window::over_currency_picker(child.id(), cursor)
                })
            });
        if prices_changed && let Some(data) = snapshot.as_deref() {
            grid_prices.refresh_prices(data, stash_display)?;
        }
        grid_prices.update(active_game, !stash_toggled && (
            stash_dismissal(input, dismissal_previous, !over_currency_picker).is_some() || stash_display_changed
        ), stash_display.breakdown)?;
        if pressed & 2 != 0
            && rune_prices.is_active()
            && let Some(origin) = game_origin
            && let Some(cursor) = OverlayMarker::cursor_position()
            && let Err(error) = rune_prices.open_trade_at(cursor, origin)
        {
            eprintln!("{error}");
        }
        if runeshape_dismissed(input, dismissal_previous) {
            rune_prices.hide();
        }
        let mut resumed_altar = false;
        if altar_panel.is_some()
            && active_game.as_ref().is_some_and(|(window, _)| *window != altar_owner)
        {
            altar_panel = None;
            ritual_session.cancel();
        }
        if let Some(panel) = &mut altar_panel {
            if let Some((left, top)) = game_origin {
                let check_due = altar_suspended
                    || (!ritual_session.panel_hidden()
                        && last_favours_check.elapsed() >= Duration::from_millis(300));
                if check_due {
                    last_favours_check = std::time::Instant::now();
                }
                if check_due && !ritual_tab::favours_visible_on_screen(left, top) {
                    altar_panel = None;
                    ritual_session.cancel();
                } else if altar_suspended {
                    panel.resume(left, top);
                    altar_suspended = false;
                    resumed_altar = true;
                } else {
                    panel.move_with_game(left, top);
                }
            } else if !altar_suspended {
                panel.suspend();
                altar_suspended = true;
            }
        }
        let altar_click = if !resumed_altar && pressed & 2 != 0 && game_origin.is_some() {
            OverlayMarker::cursor_position()
        } else {
            None
        };
        let panel_click = altar_click.is_some_and(|cursor| {
            altar_panel
                .as_ref()
                .is_some_and(|panel| panel.contains(cursor))
        });
        let reward_click = altar_click
            .zip(game_origin)
            .is_some_and(|((x, y), (left, top))| {
                ritual_altar::cell_at((x - left, y - top)).is_some()
            });
        let over_defer_button = altar_panel.is_some() && altar_click
            .zip(game_origin)
            .is_some_and(|(cursor, origin)| ritual_altar::defer_button_contains(cursor, origin));
        ritual_session.update_focus(game_origin.is_some());
        if game_origin.is_some() && !resumed_altar
            && stash_dismissal(input, dismissal_previous, !(panel_click || reward_click || over_defer_button)).is_some()
        {
            altar_panel = None;
            ritual_session.cancel();
        }
        if altar_panel.is_none() {
            altar_scan = None;
            ritual_session.clear_hover();
        }
        let now = std::time::Instant::now();
        if ritual_session.update_defer_click(
            over_defer_button,
            input & 2 == 0 && previous_input & 2 != 0,
            altar_panel.is_some(),
            now,
        ) {
            altar_scan = None;
            if let Some(panel) = &altar_panel {
                panel.suspend();
            }
        }
        if game_origin.is_some() && pressed & OverlayMarker::SPACE_INPUT != 0 {
            altar_panel = None;
            altar_scan = None;
            ritual_session.cancel();
        }
        let over_rewards = game_origin.zip(OverlayMarker::cursor_position())
            .is_some_and(|((left, top), (x, y))| ritual_altar::cell_at((x - left, y - top)).is_some());
        if ritual_session.take_hover_rescan(
            now,
            over_rewards,
            input & 2 == 0 && !altar_suspended && game_origin.is_some() && altar_scan.is_some(),
        )
            && let Some((left, top)) = game_origin
            && let Some((previous, league)) = &altar_scan
        {
            let catalog = altar_catalog(&price_path, snapshot.as_deref(), "altar-uniques");
            let reference = altar_catalog(&price_path, snapshot.as_deref(), "altar-reference");
            if league == market_league
                && let Some(ritual_tab::StashScan::Altar(scan)) =
                    ritual_tab::scan_altar(left, top, &catalog, &reference, false, || {})
                && scan.improves_on(previous)
            {
                altar_scan = Some((scan, market_league.to_owned()));
                rendered_market = None;
            }
        }
        if let Some(kind) = ritual_session.take_scan(std::time::Instant::now(), input & 2 != 0) {
            let catalog = altar_catalog(&price_path, snapshot.as_deref(), "altar-uniques");
            let reference = altar_catalog(&price_path, snapshot.as_deref(), "altar-reference");
            let mut loading = None;
            let defer_only = matches!(kind, ritual_session::ScanKind::Defer { .. });
            if let Some((left, top)) = game_origin
                && let Some(ritual_tab::StashScan::Altar(scan)) =
                    scan_rewards(left, top, &catalog, &reference, defer_only, &mut loading)
            {
                enabled = false;
                grid_prices.clear();
                rune_prices.hide();
                altar_owner = active_game.as_ref().map_or(0, |(window, _)| *window);
                altar_suspended = false;
                last_favours_check = std::time::Instant::now();
                println!(
                    "Ritual Favours scanned (Defer mode: {}).",
                    scan.defer_active
                );
                altar_panel = Some(match loading {
                    Some(panel) => panel,
                    None => overlay_marker::AltarPanel::scanning(left, top),
                });
                ritual_session.scan_finished(std::time::Instant::now(), scan.has_unresolved());
                altar_scan = Some((scan, market_league.to_owned()));
                rendered_market = None;
                if let Some(game_window) = active_game {
                    scan_feedback = scan_feedback::ScanFeedback::show(game_window, "Ritual Favours scanned.");
                }
            } else {
                let abandon = ritual_session.scan_failed(std::time::Instant::now(), kind);
                if abandon {
                    altar_panel = None;
                }
                if !ritual_session.has_pending_scan()
                    && let Some(game_window) = active_game
                {
                    scan_feedback = scan_feedback::ScanFeedback::show(game_window, "Could not scan Ritual Favours.");
                }
            }
        }
        if altar_scan.is_some() && ritual_market.poll(&price_path, market_league) {
            price_revision += 1;
        }
        let actions = tauri_overlay::take_ritual_actions();
        if !altar_suspended && !ritual_session.panel_hidden() {
            let market = (price_revision, thresholds);
            if rendered_market != Some(market)
                && let Some((scan, scan_league)) = &altar_scan
                && let Some(panel) = altar_panel.take()
            {
                altar_panel = Some(scan.update_panel(
                    thresholds,
                    &price_path,
                    panel,
                    scan_league == market_league,
                    |item, id| {
                        let (divine, exalted) = ritual_market.unique_quote(market_league, id);
                        if divine.is_some() || exalted.is_some() {
                            ("", divine, exalted)
                        } else {
                            snapshot.as_deref().map_or(("", None, None), |data| altar_quote(data, item, id))
                        }
                    },
                ));
                rendered_market = Some(market);
            }
            if let Some(panel) = &altar_panel {
                for action in actions {
                    panel.handle_ritual_action(action);
                }
                panel.update_hover(OverlayMarker::cursor_position());
            }
        }
        if snapshot.is_some()
            && catalog_job.is_none()
            && catalog_attempt.as_ref().is_none_or(|(league, at)| {
                league != market_league || at.elapsed() >= storage::PRICE_CACHE_TTL
            })
        {
            catalog_attempt = Some((market_league.to_owned(), std::time::Instant::now()));
            let path = price_path.clone();
            catalog_job = Some(std::thread::spawn(move || reward_artwork::refresh_catalog(&path)));
        }
        if let Err(error) = rune_prices.poll(game_origin) {
            eprintln!("Could not display Runeshape prices: {error}");
            if let Some(game_window) = active_game.filter(|(_, bounds)| bounds.supports_price_scans()) {
                let message = if error.to_string().contains("Windows English OCR") {
                    "Windows English OCR is unavailable.\nInstall English language support, then scan again."
                } else {
                    "Could not read the rewards.\nOpen the reward panel or tooltip and scan again."
                };
                scan_feedback = scan_feedback::ScanFeedback::show(game_window, message);
            }
        }
        if rune_prices.is_active()
            && game_origin.is_some_and(|origin| {
                OverlayMarker::cursor_position()
                    .is_some_and(|cursor| rune_prices.cursor_over_rewards(cursor, origin))
            })
        {
            rune_prices.hide();
        }
        if enabled
            && session_lost_focus(
                game_origin.is_some(),
                game_window::foreground_process_id(),
                settings.as_ref().map(Child::id),
            )
        {
            enabled = false;
            println!("{} overlay closed because PoE 2 lost focus.", tab.name());
        }
        if enabled
            && !stash_toggled
            && let Some(game_origin) = game_origin
        {
            let outside_contents = OverlayMarker::cursor_position().is_some_and(|cursor| {
                (outside_stash_contents(cursor, game_origin)
                    || tab.subtab_clicked((cursor.0 - game_origin.0, cursor.1 - game_origin.1)))
                    && !over_currency_picker
            });
            if let Some(reason) = stash_dismissal(input, dismissal_previous, outside_contents) {
                enabled = false;
                println!("{} overlay dismissed: {reason}.", tab.name());
            }
        }
        previous_input = input;
        let strip_panel = if enabled { Some(tab.name()) } else { grid_prices.currency_panel() };
        if strip_panel.is_none() && loading && !league_panel && !dismiss_path.exists() {
            let _ = std::fs::write(&dismiss_path, []);
        }
        if !loading
            && (strip_panel.is_none() || open_league)
            && !league_panel
            && (session_alpha == 0 || game_origin.is_none() || open_league)
            && let Some(mut child) = settings.take()
        {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&dismiss_path);
        }
        let strip_target = strip_panel.zip(game).filter(|_| !strip_attempted && game_origin.is_some());
        if settings.is_none()
            && initialize_prices.is_none()
            && (open_league || strip_target.is_some())
        {
            let _ = std::fs::remove_file(&dismiss_path);
            league_panel = open_league;
            if !league_panel {
                strip_attempted = true;
            }
            let mode = if league_panel { "--settings" } else { "--currency-strip" };
            let mut panel_command = webview_command(mode)?;
            panel_command.arg(&price_path).arg(&loading_path).arg(std::process::id().to_string());
            if !league_panel && let Some((panel, bounds)) = strip_target {
                panel_command.arg(bounds.left.to_string()).arg(bounds.top.to_string())
                    .arg(panel).arg(game_window::foreground_process_id().to_string());
            }
            match panel_command.spawn() {
                Ok(child) => {
                    settings = Some(child);
                    if league_panel {
                        league_settings_requested = false;
                        tray_settings_requested = false;
                    }
                }
                Err(error) => {
                    eprintln!("Could not launch overlay panel: {error}");
                }
            }
        }
        let next_session_alpha = session_opacity(
            session_alpha,
            game_origin.is_some() && altar_panel.is_none() && !rune_prices.is_active(),
            enabled,
        );
        let origin = game_origin.filter(|_| next_session_alpha > 0);
        let cursor = origin.and_then(|(left, top)| {
            OverlayMarker::cursor_position().map(|(x, y)| (x - left, y - top))
        });
        let hover = cursor.and_then(|cursor| ritual_tab::hovered_item(tab, cursor, &occupied));
        let hovered_badge = hover.filter(|&index| {
            let (_, _, item) = tab.slots()[index];
            cursor.is_some_and(|cursor| tab.badge_hovered(index, cursor))
                && snapshot
                    .as_deref()
                    .is_some_and(|data| stash_display.allows_price(quote_fields(data, item)))
        });
        if hover.is_some() && !hover_reported {
            println!("Hover a price tag for stack totals.");
            hover_reported = true;
        }
        let next_opacity = refresh_opacity(opacity, loading);
        let detail = hovered_badge.filter(|_| stash_display.breakdown && enabled && !loading && next_opacity == 255);
        let stash_card = tab != Tab::Ritual && detail.is_some();
        let moved = origin != previous;
        if detail != previous_breakdown || prices_changed || (stash_card && moved) {
            if let Some(index) = detail
                && let Some((left, top)) = origin
                && let Some(data) = snapshot.as_deref()
            {
                let (x, y, item) = tab.slots()[index];
                let (x, y) = tab.badge_position(x, y, item);
                let fields = quote_fields(data, item);
                if stash_card {
                    breakdown.set_text(&stash_breakdown(fields, stack_counts[index]))?;
                    let below = y + overlay_marker::PRICE_HEIGHT + 13;
                    let width = overlay_marker::STASH_CARD_WIDTH;
                    let (card_x, card_y) = if below + overlay_marker::STASH_CARD_HEIGHT <= 1014 {
                        ((x + (overlay_marker::PRICE_WIDTH - width) / 2).clamp(20, 867 - width), below)
                    } else {
                        (x + overlay_marker::PRICE_WIDTH + 18, y)
                    };
                    breakdown.show_stash_card(left + card_x, top + card_y)?;
                } else {
                    breakdown.set_text(&stack_breakdown(fields, stack_counts[index]))?;
                    breakdown.show_breakdown(left + x + overlay_marker::PRICE_WIDTH + 2, top + y)?;
                }
                breakdown.set_opacity(255)?;
            } else {
                breakdown.set_opacity(0)?;
            }
            previous_breakdown = detail;
        }
        let tooltip_slot = hover.filter(|_| stash_card || hovered_badge.is_none());
        if moved
            || prices_changed
            || stash_display_changed
            || tooltip_slot != previous_hover
            || next_opacity != opacity
            || next_session_alpha != session_alpha
        {
            let show_empty = snapshot.as_deref().is_some_and(show_empty_slots);
            for (index, marker) in labels.iter().enumerate() {
                let Some(&(x, y, item)) = tab.slots().get(index) else {
                    marker.set_opacity(0)?;
                    continue;
                };
                let fields = snapshot.as_deref().map_or("", |data| quote_fields(data, item));
                let price = fields.split('\t').next().unwrap_or("");
                if prices_changed {
                    marker.set_text(price)?;
                }
                if let Some((left, top)) = origin
                    && (moved || prices_changed)
                {
                    let (x, y) = tab.badge_position(x, y, item);
                    marker.show_stash_price(left + x, top + y)?;
                }
                if origin.is_some()
                    && tooltip_slot.is_none_or(|hovered| hovered == index)
                    && (occupied[index] || show_empty)
                    && stash_display.allows_price(fields)
                {
                    marker.set_opacity(
                        (u16::from(next_opacity) * u16::from(next_session_alpha) / 255) as u8,
                    )?;
                } else {
                    marker.set_opacity(0)?;
                }
            }
            previous = origin;
            previous_hover = tooltip_slot;
            opacity = next_opacity;
        }
        session_alpha = next_session_alpha;
        tauri_overlay::flush();
        std::thread::park_timeout(Duration::from_millis(25));
    }
}

fn webview_command(mode: &str) -> io::Result<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command.creation_flags(0x08000000).arg(mode);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_notice_shows_once_per_game_window() {
        let mut last = None;
        assert!(!started_game(&mut last, None));
        assert!(started_game(&mut last, Some(42)));
        assert!(!started_game(&mut last, None));
        assert!(!started_game(&mut last, Some(42)));
        assert!(started_game(&mut last, Some(84)));
    }

    #[test]
    fn stash_card_shows_unit_prices_and_totals_in_display_order() {
        assert_eq!(
            stash_breakdown("10d\t15000\t150.125\t10", Some(10)),
            "Divine\t10\t100.00\nChaos\t150.12\t1.5k\nExalted\t15k\t150k"
        );
        assert_eq!(compact_stash_amount(999.99), None);
        assert_eq!(compact_stash_amount(1_000.0).as_deref(), Some("1k"));
        assert_eq!(
            stash_breakdown("3c\t19.125\t3.125\t0.0125", Some(8)),
            "Divine\t0.01\t0.10\nChaos\t3.12\t25.00\nExalted\t19.12\t153.00"
        );
        assert_eq!(
            stash_breakdown("3c\t19.125\t\t", None),
            "Divine\t—\t—\nChaos\t—\t—\nExalted\t19.12\t—"
        );
        assert_eq!(
            stash_breakdown("1c\t0.29\t1.5\t1e-5", None),
            "Divine\t0\t—\nChaos\t1.5\t—\nExalted\t0.29\t—"
        );
    }

    #[test]
    fn stack_totals_use_unrounded_rates_in_all_three_currencies() {
        assert_eq!(
            stack_breakdown("3c\t19.125\t3.125\t0.0125", Some(8)),
            "8 items × 3c each\n153.00 Exalted\n25.00 Chaos\n0.10 Divine"
        );
        assert!(stack_breakdown("3c", Some(8)).contains("Refresh prices"));
        assert!(stack_breakdown("3c", None).starts_with("Stack count unavailable"));
    }

    #[test]
    fn uses_exact_item_names_and_reports_missing_quotes() {
        let data = "Standard\r\nOmen of Dextral Exaltation\t4e\r\n";
        assert_eq!(quote_fields(data, "omen of dextral exaltation").split('\t').next(), Some("4e"));
        assert_eq!(quote_fields(data, "Omen of Sinistral Exaltation"), "");
    }

    #[test]
    fn stash_minimum_uses_the_per_item_exalted_quote() {
        let display = StashDisplay { minimum: 5.0, breakdown: true };
        assert!(display.allows_price("1d\t5\t2\t1"));
        assert!(!display.allows_price("7c\t4.99\t7\t1"));
        assert!(!display.allows_price("7c\tinf"));
        assert!(!display.allows_price("1d"));
        assert!(StashDisplay { minimum: 0.0, ..display }.allows_price("1d"));
    }

    #[test]
    fn favours_win_the_shared_shortcut_even_with_grid_prices_open() {
        use PriceShortcutTarget::*;

        assert_eq!(price_shortcut_target(true, false, false, true, || true), Ritual);
        assert_eq!(price_shortcut_target(true, false, false, false, || true), Ritual);
        assert_eq!(price_shortcut_target(true, true, false, true, || false), Ritual);
        assert_eq!(price_shortcut_target(true, false, false, true, || false), CloseStash);
        assert_eq!(price_shortcut_target(true, false, true, false, || false), CloseRuneshaping);
        assert_eq!(price_shortcut_target(false, false, false, false, || panic!("Ritual was not requested")), Detect);
    }

    #[test]
    fn clicks_on_tabs_or_in_the_world_are_outside_stash_contents() {
        assert!(outside_stash_contents((938, 190), (100, 100)));
        assert!(outside_stash_contents((1200, 650), (100, 100)));
        assert!(outside_stash_contents((245, 1370), (100, 100)));
        assert!(!outside_stash_contents((645, 1295), (100, 100)));
        assert!(!outside_stash_contents((245, 609), (100, 100)));
    }

    #[test]
    fn apply_fades_once_in_each_direction_without_overshooting() {
        let dimmed = (0..15).fold(255, |alpha, _| refresh_opacity(alpha, true));
        assert_eq!(dimmed, 0);
        assert_eq!(refresh_opacity(dimmed, false), 4);
        assert_eq!(
            (0..63).fold(dimmed, |alpha, _| refresh_opacity(alpha, false)),
            252
        );
        assert_eq!(
            (0..64).fold(dimmed, |alpha, _| refresh_opacity(alpha, false)),
            255
        );
    }

    #[test]
    fn idle_refresh_opacity_stays_at_full_brightness() {
        assert_eq!(refresh_opacity(255, false), 255);
    }

    #[test]
    fn session_fades_within_game_and_hides_immediately_on_focus_loss() {
        assert_eq!(session_opacity(0, true, true), 8);
        assert_eq!(session_opacity(255, true, false), 191);
        assert_eq!(
            (0..4).fold(255, |alpha, _| session_opacity(alpha, true, false)),
            0
        );
        assert_eq!(session_opacity(255, false, true), 0);
    }

    #[test]
    fn only_new_stash_close_inputs_dismiss_prices() {
        assert_eq!(stash_dismissal(0b111, 0b111, true), None);
        assert_eq!(stash_dismissal(0b010, 0, false), None);
        assert_eq!(
            stash_dismissal(0b010, 0, true),
            Some("click outside the stash")
        );
        assert_eq!(stash_dismissal(0b001, 0, false), Some("Escape"));
        assert_eq!(stash_dismissal(0b100, 0, false), Some("movement key"));
        assert_eq!(stash_dismissal(0b1000, 0, false), Some("inventory key"));
        assert_eq!(stash_dismissal(0b1000, 0b1000, false), None);
        let space = OverlayMarker::SPACE_INPUT;
        assert_eq!(stash_dismissal(space, 0, false), Some("Space"));
        assert_eq!(stash_dismissal(space, space, false), None);
    }

    #[test]
    fn shortcut_requires_a_primary_key_press_and_exact_modifiers() {
        let up = [false; 256];
        let mut down = up;
        down[usize::from(b'Z')] = true;
        assert!(shortcut_pressed((b'Z', false, false), (true, false, false, false), &down, &up));
        assert!(!shortcut_pressed((b'Z', false, false), (true, false, true, false), &down, &up));
        assert!(!shortcut_pressed((b'Z', false, false), (false, false, false, false), &down, &up));
        assert!(!shortcut_pressed((b'Z', true, false), (true, true, false, false), &down, &down));
    }

    #[test]
    fn new_movement_or_space_input_dismisses_runeshape_prices() {
        for input in [1, 2, 4, 8, OverlayMarker::SPACE_INPUT] {
            assert!(runeshape_dismissed(input, 0));
            assert!(!runeshape_dismissed(input, input));
        }
    }

    #[test]
    fn switching_to_another_app_ends_the_check_but_opening_our_panel_does_not() {
        assert!(session_lost_focus(false, 30, Some(20)));
        assert!(session_lost_focus(false, 30, None));
        assert!(!session_lost_focus(false, 20, Some(20)));
        assert!(!session_lost_focus(false, 0, Some(20)));
        assert!(!session_lost_focus(true, 30, None));
    }
}
#[test]
fn altar_quote_survives_renames_and_accepts_old_snapshots() {
    let snapshot =
        "League\tdivine\nOld Name\t1d\t1\t1\t1\tdifferent-id\nNew Name\t2d\t2\t2\t2\titem-id\n";
    assert_eq!(
        altar_quote(snapshot, "Old Name", "item-id"),
        ("2d", Some(2.0), Some(2.0))
    );
    assert_eq!(
        altar_quote(snapshot, "Old Name", "missing-id"),
        ("", None, None)
    );
    assert_eq!(
        altar_quote("League\tdivine\nOld Name\t1d\n", "Old Name", "item-id"),
        ("1d", None, None)
    );
}
