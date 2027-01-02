use crate::{
    market::{self, digest, hex, positive, rate, valid_text},
    storage::{atomic_write, fresh, lock, modified},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use image::{
    ImageReader, RgbaImage,
    imageops::{FilterType, resize},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, PartialEq)]
struct Entry {
    name: String,
    id: String,
    divine: f64,
    exalted: f64,
    width: u32,
    height: u32,
    stack: bool,
}

fn icon_shape(url: &str) -> Option<(u32, u32)> {
    let url = reqwest::Url::parse(url).ok()?;
    if url.scheme() != "https" || url.host_str() != Some("web.poecdn.com") || url.port().is_some() {
        return None;
    }
    let encoded = url.path().strip_prefix("/gen/image/")?.split('/').next()?;
    let meta: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(encoded.trim_end_matches('=')).ok()?)
            .ok()?;
    let width = meta[2]["w"].as_u64().filter(|w| (1..=4).contains(w))?;
    let height = meta[2]["h"].as_u64().filter(|h| (1..=4).contains(h))?;
    Some((width as u32, height as u32))
}

fn exchange_artwork(category: &str, name: &str, image: &str) -> Option<(String, u32, u32)> {
    if image.starts_with("/gen/image/") {
        let url = format!("https://web.poecdn.com{image}");
        let (width, height) = icon_shape(&url).unwrap_or((1, 1));
        return Some((url, width, height));
    }
    let url = reqwest::Url::parse(image).ok()?;
    if url.scheme() != "https" || url.host_str() != Some("assets.poe.ninja") || url.port().is_some()
    {
        return None;
    }
    let path = url.path();
    let supported = (category == "Ritual"
        && name.starts_with("Omen of ")
        && path.starts_with("/poe2/items/omen/"))
        || (category == "Currency" && path.starts_with("/poe2/items/stackablecurrency/"));
    (supported && path.ends_with(".webp")).then(|| (image.to_owned(), 1, 1))
}

fn inventory_artwork(category: &str, name: &str, image: &str) -> Option<String> {
    if matches!(category, "UncutGems" | "LineageSupportGems") {
        return None;
    }
    if let Some((url, 1, 1)) = exchange_artwork(category, name, image) {
        return Some(url);
    }
    let url = reqwest::Url::parse(image).ok()?;
    (url.origin().ascii_serialization() == "https://assets.poe.ninja"
        && (url.path().starts_with("/poe2/items/stackablecurrency/")
            || url.path().starts_with("/poe2/items/soulcore/"))
        && url.path().ends_with(".webp"))
    .then(|| url.into())
}

fn name_id(item: &Value) -> Option<(&str, &str)> {
    let name = item["name"].as_str().filter(|name| valid_text(name))?;
    let id = item["itemId"]
        .as_str()
        .filter(|id| valid_text(id))
        .or_else(|| item["detailsId"].as_str().filter(|id| valid_text(id)))?;
    Some((name, id))
}

fn reference_entries(
    feeds: &[Value],
    currency_core: &Value,
) -> (BTreeMap<String, Entry>, BTreeMap<String, String>) {
    let mut entries: BTreeMap<String, Entry> = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    let mut quotes: BTreeMap<String, (&str, Option<f64>)> = BTreeMap::new();
    for feed in feeds {
        let core = if feed["core"].is_object() {
            &feed["core"]
        } else {
            currency_core
        };
        for item in feed["lines"].as_array().into_iter().flatten() {
            if item["corrupted"].as_bool() == Some(true) {
                continue;
            }
            let Some(name) = item["name"].as_str().filter(|name| valid_text(name)) else {
                continue;
            };
            let Some(value) = positive(&item["primaryValue"]) else {
                continue;
            };
            let Some(divine) = rate(core, "divine")
                .map(|rate| rate * value)
                .filter(|n| n.is_finite())
            else {
                continue;
            };
            quotes
                .entry(name.to_lowercase())
                .and_modify(|(_, existing)| {
                    if *existing != Some(divine) {
                        *existing = None;
                    }
                })
                .or_insert((name, Some(divine)));

            let Some((_, id)) = name_id(item) else {
                continue;
            };
            let Some(exalted) = rate(core, "exalted")
                .map(|rate| rate * value)
                .filter(|n| n.is_finite())
            else {
                continue;
            };
            let Some(icon) = item["icon"].as_str() else {
                continue;
            };
            let Some((width, height)) = icon_shape(icon) else {
                continue;
            };
            let entry = Entry {
                name: name.into(),
                id: id.into(),
                divine,
                exalted,
                width,
                height,
                stack: false,
            };
            if let Some(old) = entries.get(icon) {
                if old.name != entry.name {
                    ambiguous.insert(icon);
                }
                if old.divine <= divine {
                    continue;
                }
            }
            entries.insert(icon.into(), entry);
        }
    }
    entries.retain(|icon, _| !ambiguous.contains(icon.as_str()));
    let quotes = quotes
        .into_iter()
        .filter_map(|(key, (name, value))| Some((key, format!("{name}\t\t\t\t{}", value?))))
        .collect();
    (entries, quotes)
}

fn artwork_directory(prices: &Path) -> io::Result<PathBuf> {
    let assets = prices.with_file_name("item-artwork");
    fs::create_dir_all(&assets)?;
    if !assets.join("item-icon-map.tsv").exists() {
        let legacy = prices.with_file_name("altar-artwork");
        if let Ok(files) = fs::read_dir(legacy) {
            for source in files.flatten().map(|entry| entry.path()) {
                if !source
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| matches!(ext, "png" | "bgra" | "sig"))
                {
                    continue;
                }
                let Some(name) = source.file_name() else {
                    continue;
                };
                let destination = assets.join(name);
                if source.is_file() && !destination.exists() {
                    fs::copy(source, destination)?;
                }
            }
            if let Ok(map) = fs::read(prices.with_extension("altar-icon-map")) {
                atomic_write(&assets.join("item-icon-map.tsv"), map, None)?;
            }
        }
    }
    Ok(assets)
}

fn decode(bytes: &[u8]) -> io::Result<RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    reader.limits(limits);
    Ok(reader.decode().map_err(io::Error::other)?.into_rgba8())
}

fn thumbnail(bitmap: &RgbaImage) -> Vec<u8> {
    let scale = 64.0 / bitmap.width().max(bitmap.height()) as f64;
    let w = (bitmap.width() as f64 * scale).round_ties_even().max(1.0) as u32;
    let h = (bitmap.height() as f64 * scale).round_ties_even().max(1.0) as u32;
    let bitmap = resize(bitmap, w, h, FilterType::CatmullRom);
    let (left, top) = (
        ((64 - w) as f64 / 2.0).round_ties_even() as usize,
        ((64 - h) as f64 / 2.0).round_ties_even() as usize,
    );
    let mut canvas = [15, 15, 18, 255].repeat(64 * 64);
    for (x, y, pixel) in bitmap.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        let blend = |value: u8, background: u8| {
            ((u16::from(value) * u16::from(a) + u16::from(background) * (255 - u16::from(a)) + 127)
                / 255) as u8
        };
        let offset = ((top + y as usize) * 64 + left + x as usize) * 4;
        canvas[offset..offset + 4].copy_from_slice(&[
            blend(b, 15),
            blend(g, 15),
            blend(r, 18),
            255,
        ]);
    }
    canvas
}

fn signature(bitmap: &RgbaImage) -> String {
    let mut pixels = Vec::with_capacity(432);
    for y in 0..12 {
        for x in 0..12 {
            let mut rgb = [0.0; 3];
            for dy in [1, 3, 5, 7] {
                for dx in [1, 3, 5, 7] {
                    let [r, g, b, a] = bitmap
                        .get_pixel(
                            (8 * x + dx) * bitmap.width() / 96,
                            (8 * y + dy) * bitmap.height() / 96,
                        )
                        .0;
                    for (sum, (value, base)) in rgb.iter_mut().zip([(r, 8.0), (g, 8.0), (b, 28.0)])
                    {
                        *sum += (f64::from(value) - base) * f64::from(a) / 255.0;
                    }
                }
            }
            pixels.extend(rgb.map(|sum| (sum / 16.0).max(0.0).round_ties_even() as u8));
        }
    }
    hex(&pixels)
}

fn is_webp(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| url.path().ends_with(".webp"))
}

fn prepare_artwork(
    assets: &Path,
    url: &str,
    needs_signature: bool,
    failures: &mut u32,
) -> io::Result<(String, String)> {
    let webp = is_webp(url);
    let file = assets.join(format!(
        "{}.{}",
        digest(url, 32),
        if webp { "webp" } else { "png" }
    ));
    let bgra = file.with_extension("bgra");
    let sig = file.with_extension("sig");
    let saved = fs::read_to_string(&sig)
        .ok()
        .filter(|s| s.len() == 864 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let has_thumbnail = fs::metadata(&bgra).is_ok_and(|metadata| metadata.len() == 16384);
    if has_thumbnail && (!needs_signature || saved.is_some()) {
        return Ok((
            bgra.file_name().unwrap().to_string_lossy().into_owned(),
            saved.unwrap_or_default(),
        ));
    }
    let bitmap = if file.is_file() {
        decode(&fs::read(&file)?)?
    } else {
        if *failures >= 5 {
            return Err(io::Error::other("Artwork CDN is unavailable"));
        }
        let fetched = market::fetch(url, &[], 4, 512 * 1024);
        std::thread::sleep(Duration::from_millis(150));
        let bytes = fetched.inspect_err(|_| *failures += 1)?;
        let bitmap = decode(&bytes)?;
        atomic_write(&file, bytes, None)?;
        *failures = 0;
        bitmap
    };
    if !has_thumbnail {
        atomic_write(&bgra, thumbnail(&bitmap), None)?;
    }
    let fingerprint = if needs_signature {
        let fingerprint = saved.unwrap_or_else(|| signature(&bitmap));
        atomic_write(&sig, &fingerprint, None)?;
        fingerprint
    } else {
        String::new()
    };
    Ok((
        bgra.file_name().unwrap().to_string_lossy().into_owned(),
        fingerprint,
    ))
}

pub fn refresh_catalog(prices: &Path) -> io::Result<()> {
    if let Err(error) = market::refresh(prices, false, true) {
        eprintln!("Keeping existing stash prices: {error}");
    }
    let selected = market::selection(&fs::read_to_string(prices)?);
    let league = &selected.league;
    if !valid_text(league) {
        return Ok(());
    }
    let core_path = prices.with_extension("json");
    let Some(ritual) = market::cached_feed(&core_path, league) else {
        return Ok(());
    };
    let assets = artwork_directory(prices)?;
    let output = prices.with_extension("altar-reference");
    let inventory_output = prices.with_extension("inventory-reference");
    let _guard = lock(&output.with_extension("altar-reference.guard"))?;
    let attempt = assets.join(format!("{}.rewards-attempt", digest(league, 8)));
    let attempt_time = modified(&attempt);
    if fresh(attempt_time)
        && modified(&core_path) <= attempt_time
        && inventory_output.is_file()
        && fs::read_to_string(&output).is_ok_and(|text| {
            text.lines().next().and_then(|line| line.split('\t').next()) == Some(league)
        })
    {
        return Ok(());
    }
    atomic_write(&attempt, [], None)?;

    let stash: Vec<_> = market::UNIQUE_CATEGORIES
        .into_iter()
        .chain(["PrecursorTablets"])
        .filter_map(|category| market::cached_overview(prices, league, category, true))
        .collect();
    let (mut entries, mut quotes) = reference_entries(&stash, &ritual["core"]);
    let mut exchange = BTreeMap::new();
    let mut inventory_icons = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    for category in market::EXCHANGE {
        let feed = if category == "Ritual" {
            Some(ritual.clone())
        } else {
            market::cached_overview(prices, league, category, false)
        };
        let Some(feed) = feed else { continue };
        let items: BTreeMap<_, _> = market::items(&feed)
            .iter()
            .filter_map(|item| Some((item["id"].as_str()?, item)))
            .collect();
        for row in market::quote_rows(&feed, "divine").unwrap_or_default() {
            let mut fields = row.split('\t');
            let name = fields.next().unwrap_or_default();
            let exalted = fields.nth(1).and_then(|s| s.parse::<f64>().ok());
            let divine = fields.nth(1).and_then(|s| s.parse::<f64>().ok());
            let id = fields.next().unwrap_or_default();
            let image = items
                .get(id)
                .and_then(|item| item["image"].as_str());
            if let Some(url) = image.and_then(|image| inventory_artwork(category, name, image)) {
                inventory_icons.insert(name.to_owned(), url);
            }
            let url = image.and_then(|image| exchange_artwork(category, name, image));
            if let Some((url, width, height)) = url
                && let (Some(divine), Some(exalted)) = (divine, exalted)
            {
                let entry = Entry {
                    name: name.into(),
                    id: id.into(),
                    divine,
                    exalted,
                    width,
                    height,
                    stack: true,
                };
                if exchange
                    .insert(url.clone(), entry.clone())
                    .is_some_and(|previous| previous != entry)
                {
                    ambiguous.insert(url);
                }
            }
            quotes.insert(name.to_lowercase(), row);
        }
    }
    for (url, entry) in exchange {
        if !ambiguous.contains(&url) {
            entries.entry(url).or_insert(entry);
        }
    }
    for item in market::items(&ritual) {
        if item["category"].as_str() != Some("Ritual") {
            continue;
        }
        let Some(image) = item["image"]
            .as_str()
            .filter(|image| image.starts_with("/gen/image/"))
        else {
            continue;
        };
        let Some(name) = item["name"].as_str().filter(|s| valid_text(s)) else {
            continue;
        };
        let Some(id) = item["id"].as_str().filter(|s| valid_text(s)) else {
            continue;
        };
        entries
            .entry(format!("https://web.poecdn.com{image}"))
            .or_insert_with(|| Entry {
                name: name.into(),
                id: id.into(),
                divine: 0.0,
                exalted: 0.0,
                width: 0,
                height: 0,
                stack: false,
            });
    }

    let mut references = String::new();
    let mut icon_map = BTreeMap::new();
    let mut failures = 0;
    for (url, entry) in entries {
        let Ok((thumbnail, signature)) =
            prepare_artwork(&assets, &url, entry.width > 0, &mut failures)
        else {
            continue;
        };
        icon_map.insert(entry.id.clone(), thumbnail);
        if entry.width > 0 {
            use std::fmt::Write;
            let _ = writeln!(
                references,
                "{league}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                entry.name,
                entry.id,
                entry.width,
                entry.height,
                entry.divine,
                entry.exalted,
                signature,
                if entry.stack { "stack" } else { "" }
            );
        }
    }
    publish_catalog(prices, &output, &assets, league, references, quotes, icon_map)?;
    let mut inventory = format!("{league}\n");
    for (name, url) in inventory_icons {
        if let Ok((_, fingerprint)) = prepare_artwork(&assets, &url, true, &mut failures) {
            use std::fmt::Write;
            let _ = writeln!(inventory, "{name}\t{fingerprint}");
        }
    }
    let _selection_guard = lock(prices)?;
    if market::selection(&fs::read_to_string(prices)?).league == *league {
        atomic_write(&inventory_output, inventory, None)?;
    }
    Ok(())
}

fn publish_catalog(
    prices: &Path,
    output: &Path,
    assets: &Path,
    league: &str,
    references: String,
    quotes: BTreeMap<String, String>,
    icon_map: BTreeMap<String, String>,
) -> io::Result<()> {
    let _selection_guard = lock(prices)?;
    if market::selection(&fs::read_to_string(prices)?).league != league {
        return Ok(());
    }
    if !quotes.is_empty() {
        atomic_write(
            &prices.with_extension("reward-quotes"),
            format!(
                "{league}\n{}\n",
                quotes.into_values().collect::<Vec<_>>().join("\n")
            ),
            None,
        )?;
    }
    if !references.is_empty() {
        atomic_write(output, references, None)?;
    }
    if !icon_map.is_empty() {
        let map = icon_map
            .into_iter()
            .map(|(id, file)| format!("{id}\t{file}\n"))
            .collect::<String>();
        atomic_write(&assets.join("item-icon-map.tsv"), map, None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn completed_refresh_cannot_publish_after_the_league_changes() {
        let directory = tempfile::tempdir().unwrap();
        let prices = directory.path().join("prices.tsv");
        let output = prices.with_extension("altar-reference");
        let quote_file = prices.with_extension("reward-quotes");
        let icons = directory.path().join("item-icon-map.tsv");
        fs::write(&prices, "Current League\tdivine\n").unwrap();
        for file in [&output, &quote_file, &icons] {
            fs::write(file, "current cache").unwrap();
        }
        let publish = |league| {
            publish_catalog(
                &prices, &output, directory.path(), league, "fresh reference".into(),
                BTreeMap::from([("reward".into(), "fresh quote".into())]),
                BTreeMap::from([("reward".into(), "icon.bgra".into())]),
            )
        };
        publish("Previous League").unwrap();
        for file in [&output, &quote_file, &icons] {
            assert_eq!(fs::read_to_string(file).unwrap(), "current cache");
        }
        publish("Current League").unwrap();
        assert_eq!(fs::read_to_string(output).unwrap(), "fresh reference");
        assert_eq!(fs::read_to_string(quote_file).unwrap(), "Current League\nfresh quote\n");
        assert_eq!(fs::read_to_string(icons).unwrap(), "reward\ticon.bgra\n");
    }

    #[test]
    fn catalog_keeps_exact_variants_and_rejects_shared_artwork() {
        let icon = |suffix: &str, width, height| {
            let metadata = json!([null, null, {"w": width, "h": height}]);
            let encoded = URL_SAFE_NO_PAD.encode(metadata.to_string());
            format!("https://web.poecdn.com/gen/image/{encoded}/{suffix}")
        };
        let regular = icon("regular", 2, 3);
        let variant = icon("runeforged", 2, 4);
        let shared = icon("shared", 1, 1);
        let core = json!({"primary": "divine", "rates": {"exalted": 300}});
        let feeds = [json!({"lines": [
            {"name":"Test Unique","itemId":"Test Unique Base","icon":regular,"primaryValue":2},
            {"name":"Test Unique","itemId":"Test Unique Base","icon":regular,"primaryValue":9},
            {"name":"Test Unique","itemId":"Test Unique Runeforged Base","icon":variant,"primaryValue":4},
            {"name":"First Ring","itemId":"First Ring Base","icon":shared,"primaryValue":1},
            {"name":"Second Ring","itemId":"Second Ring Base","icon":shared,"primaryValue":1},
            {"name":"Corrupted Unique","itemId":"Corrupted Unique Base","icon":icon("corrupted", 1, 1),
                "primaryValue":1,"corrupted":true},
            {"name":"Invalid Footprint","itemId":"Invalid Footprint Base","icon":icon("oversized", 5, 1),
                "primaryValue":1},
            {"name":"Missing Price","itemId":"Missing Price Base","icon":icon("unpriced", 1, 1)}
        ]})];

        let (entries, quotes) = reference_entries(&feeds, &core);
        assert_eq!(entries.len(), 2);
        let regular = &entries[&regular];
        let variant = &entries[&variant];
        assert_eq!(
            (regular.id.as_str(), regular.width, regular.height),
            ("Test Unique Base", 2, 3)
        );
        assert_eq!((regular.divine, regular.exalted), (2.0, 600.0));
        assert_eq!(
            (variant.id.as_str(), variant.width, variant.height),
            ("Test Unique Runeforged Base", 2, 4)
        );
        assert_eq!((variant.divine, variant.exalted), (4.0, 1200.0));
        assert!(!quotes.contains_key("test unique"));
    }

    #[test]
    fn prepares_a_cached_icon_and_rebuilds_a_damaged_signature_offline() {
        let directory = tempfile::tempdir().unwrap();
        let url = "https://web.poecdn.com/gen/image/example";
        let key = digest(url, 32);
        let image = RgbaImage::from_pixel(16, 24, image::Rgba([24, 40, 76, 255]));
        image.save(directory.path().join(format!("{key}.png"))).unwrap();
        let fingerprint = directory.path().join(format!("{key}.sig"));
        fs::write(&fingerprint, "truncated").unwrap();
        let mut failures = 6;

        let (thumbnail, signature) = prepare_artwork(directory.path(), url, true, &mut failures).unwrap();

        assert_eq!(signature, "102030".repeat(144));
        assert_eq!(fs::read_to_string(fingerprint).unwrap(), signature);
        assert_eq!(fs::metadata(directory.path().join(thumbnail)).unwrap().len(), 64 * 64 * 4);
        assert_eq!(failures, 6);
    }

    #[test]
    fn generated_artwork_uses_existing_signature_and_thumbnail_formats() {
        let image = RgbaImage::from_pixel(10, 20, image::Rgba([24, 40, 76, 255]));
        let signature = signature(&image);
        assert_eq!(signature, "102030".repeat(144));
        assert_eq!(thumbnail(&image).len(), 64 * 64 * 4);
        assert!(
            exchange_artwork(
                "Ritual",
                "Omen of Testing",
                "https://evil.invalid/gen/image/123"
            )
            .is_none()
        );
    }
}
