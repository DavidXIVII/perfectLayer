use crate::{
    market::{self, digest, hex, positive, rate, valid_text},
    storage::{atomic_write, fresh, lock, modified, read_json, write_json},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::{Compression, write::GzEncoder};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
    sync::LazyLock,
    time::{SystemTime, UNIX_EPOCH},
};
use unicode_casefold::UnicodeCaseFold;
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};

#[derive(Debug)]
struct Row {
    y: i32,
    count: u32,
    name: String,
}

fn ocr(pixels: &image::RgbaImage) -> io::Result<Vec<(i32, String)>> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                RoUninitialize();
            }
        }
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(io::Error::other)?;
    let _apartment = Apartment;
    let language = Language::CreateLanguage(&HSTRING::from("en-US")).map_err(io::Error::other)?;
    let engine = OcrEngine::TryCreateFromLanguage(&language)
        .map_err(|_| io::Error::other("Windows English OCR language support is unavailable."))?;
    let mut bgra = pixels.as_raw().clone();
    let (rgba, remainder) = bgra.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in rgba {
        pixel.swap(0, 2);
    }
    let writer = DataWriter::new().map_err(io::Error::other)?;
    writer.WriteBytes(&bgra).map_err(io::Error::other)?;
    let buffer = writer.DetachBuffer().map_err(io::Error::other)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        pixels.width() as i32,
        pixels.height() as i32,
    )
    .map_err(io::Error::other)?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .and_then(|action| action.join())
        .map_err(io::Error::other)?;
    let mut lines = Vec::new();
    for line in result.Lines().map_err(io::Error::other)? {
        let words = line.Words().map_err(io::Error::other)?;
        if let Ok(first) = words.GetAt(0) {
            let bounds = first.BoundingRect().map_err(io::Error::other)?;
            let y = (bounds.Y + bounds.Height / 2.0).round_ties_even() as i32;
            lines.push((y, line.Text().map_err(io::Error::other)?.to_string()));
        }
    }
    Ok(lines)
}

fn rows(lines: &[(i32, String)]) -> Vec<Row> {
    static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[•·]\s*[x×]\s*").unwrap());
    static COUNT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^([0-9]+|[iln])\s*[x×]\s*").unwrap());
    lines
        .iter()
        .filter_map(|(y, text)| {
            if !(18..=714).contains(y) {
                return None;
            }
            let text = text
                .trim_start_matches([' ', '\t', ',', '.', ';', ':', '|'])
                .trim()
                .replace('’', "'");
            let text = BULLET
                .find(&text)
                .map(|prefix| &text[prefix.end()..])
                .filter(|text| COUNT.is_match(text))
                .unwrap_or(&text);
            let (count, name) = COUNT.captures(text).map_or((1, text), |matched| {
                (
                    matched[1].parse().unwrap_or(1),
                    &text[matched.get(0).unwrap().end()..],
                )
            });
            (!name.is_empty()).then(|| Row {
                y: *y,
                count,
                name: name.into(),
            })
        })
        .collect()
}

fn normalized(text: &str) -> String {
    text.replace('’', "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .case_fold()
        .collect()
}

fn lookup(name: &str, quotes: &BTreeMap<String, f64>) -> Option<f64> {
    let key = normalized(name);
    if let Some(&price) = quotes.get(&key) {
        return Some(price);
    }
    let stripped = key.replace('\'', "");
    let mut matches = quotes
        .iter()
        .filter(|(candidate, _)| candidate.replace(['’', '\''], "") == stripped);
    let quote = *matches.next()?.1;
    matches.next().is_none().then_some(quote)
}

fn category(name: &str) -> Vec<&'static str> {
    let name = normalized(name);
    if name.starts_with("skill:") || name.starts_with("support:") {
        return vec![];
    }
    if name.split_whitespace().any(|word| word == "rune") {
        vec!["Runes"]
    } else if name.ends_with(" orb") || name.contains("orb of ") {
        vec!["Currency"]
    } else if name.starts_with("uncut ") {
        vec!["UncutGems"]
    } else if name.contains("verisium") {
        vec!["Verisium"]
    } else if [" alloy", " flux", " ore"]
        .into_iter()
        .any(|suffix| name.ends_with(suffix))
    {
        vec!["Expedition", "Verisium"]
    } else {
        vec![]
    }
}

fn divine_quotes<'a>(rows: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, f64> {
    rows.into_iter()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = normalized(fields.next()?);
            let price: f64 = fields.nth(3)?.parse().ok()?;
            (price.is_finite() && price > 0.0).then_some((name, price))
        })
        .collect()
}

fn gem_trade_url(league: &str, reward: &str) -> Option<String> {
    static GEM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:skill|support)(?:\s+level\s+([0-9]{1,2}))?\s*:\s*(.+)$").unwrap()
    });
    let matched = GEM.captures(reward)?;
    let name = matched[2].split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return None;
    }
    let mut query =
        json!({"status":{"option":"securable"},"type":name,"stats":[{"type":"and","filters":[]}]});
    if let Some(level) = matched.get(1) {
        let level: u32 = level.as_str().parse().ok()?;
        if level == 0 {
            return None;
        }
        query["filters"] = json!({"misc_filters":{"filters":{"gem_level":{"min":level}}}});
    }
    let mut zip = GzEncoder::new(Vec::new(), Compression::default());
    serde_json::to_writer(&mut zip, &query).ok()?;
    let payload = URL_SAFE_NO_PAD.encode(zip.finish().ok()?);
    let mut url = reqwest::Url::parse("https://www.pathofexile.com/trade2/search/poe2/").ok()?;
    url.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .push(league)
        .push(&payload);
    Some(url.into())
}

fn price_rows(
    rows: &[Row],
    league: &str,
    quotes: &BTreeMap<String, f64>,
    highlight: &str,
) -> Vec<String> {
    let priced: Vec<_> = rows
        .iter()
        .map(|row| {
            let link = gem_trade_url(league, &row.name);
            let quote = if link.is_some() {
                None
            } else if normalized(&row.name) == "divine orb" {
                Some(1.0)
            } else {
                lookup(&row.name, quotes)
            };
            let total = quote
                .map(|quote| quote * f64::from(row.count))
                .filter(|total| total.is_finite() && *total > 0.0)
                .unwrap_or_default();
            (row.y, link, total)
        })
        .collect();
    let highest = priced
        .iter()
        .map(|(_, _, price)| *price)
        .fold(0.0, f64::max);
    let core = json!({"primary":"divine"});
    priced
        .into_iter()
        .map(|(y, link, total)| {
            if let Some(link) = link {
                return format!("{y}\tTrade search\t{link}");
            }
            if total == 0.0 {
                return format!("{y}\tNo quote");
            }
            let label = market::format_price(total, "divine", &core);
            if highlight != "off" && (highest - total).abs() <= highest.max(total) * 1e-9 {
                format!("{y}\t{highlight}\t{label}")
            } else {
                format!("{y}\t{label}")
            }
        })
        .collect()
}

fn rune_detail_quote(prices: &Path, league: &str, name: &str) -> Option<f64> {
    static SLUG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)*$").unwrap());
    let slug = normalized(name).replace('\'', "").replace(' ', "-");
    if slug.len() > 100 || !SLUG.is_match(&slug) {
        return None;
    }
    let cache = prices.with_file_name(format!(
        "runeshape-rune-detail-{}.json",
        digest(&format!("{league}\t{slug}"), 12)
    ));
    let saved = read_json(&cache).ok().unwrap_or_default();
    let last = positive(&saved["divine"]).or_else(|| positive(&saved));
    if fresh(modified(&cache)) {
        return last;
    }
    let value = match market::economy(
        "exchange/current/details",
        &[("league", league), ("type", "Runes"), ("id", &slug)],
        4,
    ) {
        Ok(data) => {
            let item = &data["item"];
            if item["detailsId"].as_str() != Some(&slug)
                || item["name"].as_str().map(normalized).as_deref() != Some(&normalized(name))
            {
                None
            } else {
                ["divine", "exalted", "chaos"].into_iter().find_map(|unit| {
                    let rate_value = data["pairs"]
                        .as_array()?
                        .iter()
                        .find(|pair| pair["id"] == unit)
                        .and_then(|pair| positive(&pair["rate"]))?;
                    if unit == "divine" {
                        Some(rate_value)
                    } else {
                        Some(
                            rate_value * rate(&data["core"], "divine")?
                                / rate(&data["core"], unit)?,
                        )
                    }
                })
            }
        }
        Err(error) => {
            eprintln!("Could not refresh {name} from poe.ninja: {error}");
            last
        }
    };
    let _ = write_json(&cache, &json!({"divine":value}));
    value
}

#[derive(Debug, PartialEq)]
struct Unique {
    name: String,
    id: String,
    divine: f64,
    exalted: f64,
    corrupted: bool,
}

fn unique_quote(lines: &[(i32, String)], feeds: &[Value], fallback: &Value) -> Option<Unique> {
    let names: Vec<_> = lines.iter().map(|(_, text)| normalized(text)).collect();
    let pairs: BTreeSet<_> = names
        .windows(2)
        .map(|pair| (pair[0].as_str(), pair[1].as_str()))
        .collect();
    let corrupted = names.iter().any(|name| name == "corrupted");
    let mut found = None;
    for feed in feeds {
        let core = if feed["core"].is_object() {
            &feed["core"]
        } else {
            fallback
        };
        for item in feed["lines"].as_array().into_iter().flatten() {
            let (Some(name), Some(base)) = (
                item["name"].as_str().filter(|s| !s.is_empty()),
                item["baseType"].as_str().filter(|s| !s.is_empty()),
            ) else {
                continue;
            };
            if !pairs.contains(&(normalized(name).as_str(), normalized(base).as_str()))
                || item["corrupted"].as_bool().unwrap_or(false) != corrupted
            {
                continue;
            }
            let (Some(price), Some(divine)) =
                (positive(&item["primaryValue"]), rate(core, "divine"))
            else {
                continue;
            };
            let divine = price * divine;
            if !divine.is_finite() {
                continue;
            }
            let quote = Unique {
                name: name.into(),
                id: item["itemId"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| item["detailsId"].as_str())
                    .unwrap_or_default()
                    .into(),
                divine,
                exalted: price * rate(core, "exalted").unwrap_or_default(),
                corrupted,
            };
            if found.as_ref().is_some_and(|existing| existing != &quote) {
                return None;
            }
            found = Some(quote);
        }
    }
    found
}

fn learn_unique(
    pixels: &image::RgbaImage,
    prices: &Path,
    league: &str,
    item: &Unique,
    (x, y): (i32, i32),
) -> io::Result<()> {
    if item.corrupted
        || !item.exalted.is_finite()
        || item.exalted <= 0.0
        || ![league, &item.id, &item.name].into_iter().all(valid_text)
        || pixels.dimensions() != (2460, 1190)
        || !(407..=1182).contains(&x)
        || !(355..=987).contains(&y)
    {
        return Ok(());
    }
    let mut signature = Vec::new();
    for row in 3..11 {
        for column in 3..11 {
            if row >= 9 && column >= 9 {
                continue;
            }
            let [r, g, b, _] = pixels
                .get_pixel(
                    (x - 70 + column * 5 + 2) as u32,
                    (y - 160 + row * 5 + 2) as u32,
                )
                .0;
            signature.extend([
                r.saturating_sub(8),
                g.saturating_sub(8),
                b.saturating_sub(32),
            ]);
        }
    }
    if signature
        .iter()
        .map(|value| u32::from(*value).pow(2))
        .sum::<u32>()
        < 1000
    {
        return Ok(());
    }
    let catalog = prices.with_extension("altar-uniques");
    let _guard = lock(&catalog.with_extension("altar-uniques.guard"))?;
    let existing = match fs::read_to_string(&catalog) {
        Ok(existing) => existing,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let key = format!(
        "{league}\t{}\t{}\t{}\t",
        item.name,
        item.id,
        hex(&signature)
    );
    let mut output: String = existing
        .lines()
        .filter(|line| !line.starts_with(&key))
        .map(|line| format!("{line}\n"))
        .collect();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    output += &format!("{key}{}\t{}\t{now}\n", item.divine, item.exalted);
    atomic_write(&catalog, output, None)
}

pub fn scan(bitmap: &[u8], prices: &Path, cell: Option<(i32, i32)>) -> io::Result<Vec<String>> {
    let pixels = image::load_from_memory_with_format(bitmap, image::ImageFormat::Bmp)
        .map_err(io::Error::other)?
        .into_rgba8();
    let lines = ocr(&pixels)?;
    let text = fs::read_to_string(prices)?;
    let selected = market::selection(&text);
    let league = &selected.league;
    if let Some(cell) = cell {
        let Some(reference) = market::cached_feed(&prices.with_extension("json"), league) else {
            return Err(io::Error::other(
                "Currency rates are for a different league",
            ));
        };
        let feeds: Vec<_> = market::UNIQUE_CATEGORIES
            .into_iter()
            .filter_map(|category| market::cached_overview(prices, league, category, true))
            .collect();
        if let Some(item) = unique_quote(&lines, &feeds, &reference["core"]) {
            if let Err(error) = learn_unique(&pixels, prices, league, &item, cell) {
                eprintln!("Could not save the Ritual recognition sample: {error}");
            }
            return Ok(vec![format!(
                "-1\t{}\t{}",
                item.name,
                market::format_price(item.divine, "divine", &json!({"primary":"divine"}))
            )]);
        }
        return Ok(vec!["-1\tUnique reward\tNo verified quote".into()]);
    }

    let rows = rows(&lines);
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let mut quotes = divine_quotes(text.lines().skip(1));
    if let Ok(catalog) = fs::read_to_string(prices.with_extension("reward-quotes")) {
        let mut lines = catalog.lines();
        if lines.next() == Some(league) {
            for (name, value) in divine_quotes(lines) {
                quotes.entry(name).or_insert(value);
            }
        }
    }
    let mut categories = BTreeSet::new();
    for row in &rows {
        let categories_for_row = category(&row.name);
        if categories_for_row.contains(&"Runes")
            || (lookup(&row.name, &quotes).is_none() && normalized(&row.name) != "divine orb")
        {
            categories.extend(categories_for_row);
        }
    }
    for category in categories {
        if let Some(feed) = market::cached_overview(prices, league, category, false)
            && let Ok(rows) = market::quote_rows(&feed, "divine")
        {
            let mut fresh = divine_quotes(rows.iter().map(String::as_str));
            if let Some(divine) = rate(&feed["core"], "divine") {
                for unit in market::CURRENCIES {
                    if let Some(unit_rate) = rate(&feed["core"], unit) {
                        fresh
                            .entry(format!("{unit} orb"))
                            .or_insert(divine / unit_rate);
                    }
                }
            }
            quotes.extend(fresh);
        }
    }
    let missing_runes: BTreeSet<_> = rows
        .iter()
        .filter(|row| {
            category(&row.name).contains(&"Runes") && lookup(&row.name, &quotes).is_none()
        })
        .map(|row| normalized(&row.name))
        .collect();
    for rune in missing_runes {
        if let Some(quote) = rune_detail_quote(prices, league, &rune) {
            quotes.insert(rune, quote);
        }
    }
    Ok(price_rows(
        &rows,
        league,
        &quotes,
        &crate::settings_bridge::rune_highlight(prices),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Windows English OCR"]
    fn recognizes_a_reward_from_pixels_without_a_helper_process() {
        let pixels = image::load_from_memory(include_bytes!("../tools/runeshape-ocr-fixture.png"))
            .unwrap()
            .into_rgba8();
        let lines = ocr(&pixels).unwrap();
        let rows = rows(&lines);
        assert!(
            rows.iter()
                .any(|row| normalized(&row.name) == "divine orb" && row.count == 2),
            "{lines:?}"
        );
    }

    #[test]
    fn ocr_rows_preserve_quantities_currency_and_gem_trade_links() {
        let input = rows(&[
            (50, "• x 2 × Divine Orb".into()),
            (72, "Support Level 3: Test Gem".into()),
            (99, String::new()),
        ]);
        let prices = price_rows(&input, "Test League", &BTreeMap::new(), "badge");
        assert_eq!(prices[0], "50\tbadge\t2d");
        assert!(prices[1].starts_with(
            "72\tTrade search\thttps://www.pathofexile.com/trade2/search/poe2/Test%20League/"
        ));
    }

    #[test]
    fn ocr_rejects_reward_text_outside_the_board_and_similar_currency_names() {
        let input = rows(&[
            (17, "Divine Orb".into()),
            (18, "Divine Orb".into()),
            (80, "Divine 0rb".into()),
            (81, "Greater Divine Orb".into()),
            (82, "2 ×".into()),
            (714, "2 × Divine Orb".into()),
            (715, "Divine Orb".into()),
        ]);
        assert_eq!(
            price_rows(&input, "Test League", &BTreeMap::new(), "badge"),
            ["18\t1d", "80\tNo quote", "81\tNo quote", "714\tbadge\t2d"]
        );
    }

    #[test]
    fn apostrophe_fallback_rejects_ambiguous_quotes_but_keeps_exact_matches() {
        let mut quotes = BTreeMap::from([("test's rune".into(), 2.0)]);
        assert_eq!(lookup("Tests Rune", &quotes), Some(2.0));
        quotes.insert("te'sts rune".into(), 10.0);

        assert_eq!(lookup("Tests Rune", &quotes), None);
        assert_eq!(lookup(" TEST’S   RUNE ", &quotes), Some(2.0));
    }

    #[test]
    fn market_rows_drop_missing_and_invalid_prices() {
        let quotes = divine_quotes([
            "Valid Rune\tid\t1\t2\t1.25",
            "Missing Rune\tid\t1\t2",
            "NaN Rune\tid\t1\t2\tNaN",
            "Infinite Rune\tid\t1\t2\tinf",
            "Negative Rune\tid\t1\t2\t-2",
            "Free Rune\tid\t1\t2\t0",
        ]);
        assert_eq!(quotes, BTreeMap::from([("valid rune".into(), 1.25)]));
    }
}
