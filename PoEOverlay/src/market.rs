use crate::storage::{atomic_write, fresh, lock, modified, read_json, write_json};
use reqwest::blocking::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

pub const CURRENCIES: [&str; 3] = ["divine", "exalted", "chaos"];
pub const UNIQUE_CATEGORIES: [&str; 8] = [
    "UniqueAccessories",
    "UniqueArmours",
    "UniqueWeapons",
    "UniqueJewels",
    "UniqueCharms",
    "UniqueFlasks",
    "UniqueSanctumRelics",
    "UniqueTablets",
];
const SHARED: [&str; 4] = ["Currency", "Runes", "SoulCores", "Idols"];
pub const EXCHANGE: [&str; 14] = [
    "Currency",
    "Fragments",
    "Abyss",
    "UncutGems",
    "LineageSupportGems",
    "Essences",
    "SoulCores",
    "Idols",
    "Runes",
    "Ritual",
    "Expedition",
    "Delirium",
    "Breach",
    "Verisium",
];

pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|&byte| {
            [
                DIGITS[(byte >> 4) as usize] as char,
                DIGITS[(byte & 15) as usize] as char,
            ]
        })
        .collect()
}

pub fn digest(text: &str, bytes: usize) -> String {
    hex(&Sha256::digest(text.as_bytes())[..bytes])
}

pub fn cache_path(prices: &Path, league: &str, category: &str, unique: bool) -> PathBuf {
    let prefix = if unique { "ritual" } else { "runeshape" };
    prices.with_file_name(format!(
        "{prefix}-{}-{}.json",
        category.to_ascii_lowercase(),
        digest(league, 8)
    ))
}

pub fn valid_text(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains(['\t', '\r', '\n'])
}
pub fn positive(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n > 0.0)
}
pub fn rate(core: &Value, unit: &str) -> Option<f64> {
    if core["primary"].as_str() == Some(unit) {
        Some(1.0)
    } else {
        positive(&core["rates"][unit])
    }
}

fn client() -> io::Result<&'static Client> {
    static HTTP: OnceLock<Result<Client, String>> = OnceLock::new();
    HTTP.get_or_init(|| {
        Client::builder()
            .user_agent("CompanionIO")
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| error.to_string())
    })
    .as_ref()
    .map_err(|message| io::Error::other(message.clone()))
}

pub fn fetch(url: &str, query: &[(&str, &str)], seconds: u64, limit: usize) -> io::Result<Vec<u8>> {
    let mut response = client()?
        .get(url)
        .query(query)
        .timeout(Duration::from_secs(seconds))
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(io::Error::other)?;
    if !response.status().is_success() {
        return Err(io::Error::other(format!("HTTP {}", response.status())));
    }
    let mut bytes = Vec::new();
    response
        .by_ref()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::other("Response exceeded size limit"));
    }
    Ok(bytes)
}

pub fn economy(endpoint: &str, query: &[(&str, &str)], seconds: u64) -> io::Result<Value> {
    let url = format!("https://poe.ninja/poe2/api/economy/{endpoint}");
    Ok(serde_json::from_slice(&fetch(
        &url,
        query,
        seconds,
        24 * 1024 * 1024,
    )?)?)
}

fn valid_overview(overview: &Value) -> bool {
    overview["lines"].is_array() && overview["core"].is_object()
}

pub fn cached_overview_for_league(mut saved: Value, league: &str) -> Option<Value> {
    (saved["league"].as_str() == Some(league) && valid_overview(&saved["overview"]))
        .then(|| saved["overview"].take())
}

pub fn cached_feed(path: &Path, league: &str) -> Option<Value> {
    cached_overview_for_league(read_json(path).ok()?, league)
}

fn fetch_overview(cache: &Path, league: &str, category: &str, unique: bool) -> io::Result<Value> {
    load_overview(cache, league, category, unique, |feed| Ok(feed.clone()))
}

fn load_overview<T>(
    cache: &Path,
    league: &str,
    category: &str,
    unique: bool,
    decode: impl Fn(&Value) -> io::Result<T>,
) -> io::Result<T> {
    if fresh(modified(cache))
        && let Some(overview) = cached_feed(cache, league)
        && let Ok(result) = decode(&overview)
    {
        return Ok(result);
    }
    let endpoint = if unique {
        "stash/current/item/overview"
    } else {
        "exchange/current/overview"
    };
    let overview = economy(endpoint, &[("league", league), ("type", category)], 10)?;
    if !valid_overview(&overview) {
        return Err(io::Error::other(format!("Invalid {category} overview")));
    }
    let result = decode(&overview)?;
    write_json(cache, &json!({"league": league, "overview": overview}))?;
    Ok(result)
}

pub fn cached_overview(prices: &Path, league: &str, category: &str, unique: bool) -> Option<Value> {
    let saved = prices.with_extension(format!("{}.json", category.to_ascii_lowercase()));
    let cache = if !unique
        && matches!(category, "Fragments" | "Breach")
        && cached_feed(&saved, league).is_some()
    {
        saved
    } else {
        cache_path(prices, league, category, unique)
    };
    let attempt = cache.with_extension("attempt");
    let existing = || cached_feed(&cache, league);
    if fresh(modified(&cache))
        && let Some(overview) = existing()
    {
        return Some(overview);
    }
    let Ok(_guard) = lock(&attempt.with_extension("attempt-guard")) else {
        return existing();
    };
    if recent_attempt(&attempt) {
        return existing();
    }
    if atomic_write(&attempt, b"1", None).is_err() {
        return existing();
    }
    match fetch_overview(&cache, league, category, unique) {
        Ok(value) => Some(value),
        Err(error) => {
            eprintln!("{category} feed unavailable: {error}");
            existing()
        }
    }
}

fn recent_attempt(path: &Path) -> bool {
    modified(path)
        .and_then(|time| time.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(60))
}

pub fn incomplete(text: &str) -> bool {
    text.lines()
        .next()
        .is_some_and(|header| header.ends_with("\tincomplete"))
}

#[derive(Clone)]
pub struct Selection {
    pub league: String,
    pub currency: String,
    pub empty: bool,
}

pub fn selection(text: &str) -> Selection {
    let mut parts = text.lines().next().unwrap_or_default().split('\t');
    Selection {
        league: parts.next().unwrap_or_default().to_owned(),
        currency: parts
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("divine")
            .to_owned(),
        empty: parts.next() == Some("show-empty"),
    }
}

pub fn format_price(value: f64, mut currency: &str, core: &Value) -> String {
    let conversion = rate(core, currency).unwrap_or(1.0);
    let mut amount = value * conversion;
    if amount >= 1000.0 {
        let mut higher: Vec<_> = CURRENCIES
            .into_iter()
            .filter_map(|unit| {
                let rate = rate(core, unit)?;
                (rate < conversion).then_some((rate, unit))
            })
            .collect();
        higher.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
        if let Some(&(next, unit)) = higher
            .iter()
            .rev()
            .find(|(r, _)| value * r < 1000.0)
            .or_else(|| higher.first())
        {
            amount = value * next;
            currency = unit;
        }
    }
    format_amount(amount, currency)
}

pub fn format_price_in_currency(value: f64, currency: &str, core: &Value) -> Option<String> {
    let amount = value * rate(core, currency)?;
    (amount.is_finite() && amount > 0.0).then(|| format_amount(amount, currency))
}

fn format_amount(amount: f64, currency: &str) -> String {
    let number = if amount >= 1000.0 {
        let rounded = format!("{:.1}", amount / 1000.0);
        format!("{}k", rounded.strip_suffix(".0").unwrap_or(&rounded))
    } else {
        let decimals = (2.0 - amount.log10().floor()).clamp(0.0, 8.0) as usize;
        let number = format!("{amount:.decimals$}");
        let trimmed = if decimals == 0 {
            &number
        } else {
            number.trim_end_matches('0').trim_end_matches('.')
        };
        if trimmed == "0" {
            "<0.00000001".to_owned()
        } else {
            trimmed.to_owned()
        }
    };
    format!(
        "{number}{}",
        match currency {
            "exalted" => "e",
            "chaos" => "c",
            _ => "d",
        }
    )
}

pub fn items(feed: &Value) -> &[Value] {
    feed["items"]
        .as_array()
        .or_else(|| feed["core"]["items"].as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub fn quote_rows(feed: &Value, currency: &str) -> io::Result<Vec<String>> {
    let core = &feed["core"];
    if rate(core, currency).is_none() {
        return Err(io::Error::other(format!("No {currency} conversion rate")));
    }
    let names: std::collections::HashMap<_, _> = items(feed)
        .iter()
        .filter_map(|item| Some((item["id"].as_str()?, item["name"].as_str()?)))
        .collect();
    let mut rows = Vec::new();
    for line in feed["lines"].as_array().into_iter().flatten() {
        let Some(id) = line["id"].as_str().filter(|id| valid_text(id)) else {
            continue;
        };
        let Some(&name) = names.get(id).filter(|name| valid_text(name)) else {
            continue;
        };
        let Some(value) = positive(&line["primaryValue"]) else {
            continue;
        };
        let Some(label) = format_price_in_currency(value, currency, core) else {
            continue;
        };
        let units = ["exalted", "chaos", "divine"].map(|unit| {
            rate(core, unit)
                .map(|rate| value * rate)
                .filter(|value| value.is_finite())
                .map(|value| value.to_string())
                .unwrap_or_default()
        });
        rows.push(format!(
            "{name}\t{label}\t{}\t{}\t{}\t{id}",
            units[0], units[1], units[2]
        ));
    }
    if rows.is_empty()
        && feed["lines"]
            .as_array()
            .is_some_and(|lines| !lines.is_empty())
    {
        return Err(io::Error::other("No usable prices in the exchange feed"));
    }
    Ok(rows)
}

pub fn write_snapshot(path: &Path, selected: &Selection) -> io::Result<()> {
    write_snapshot_with(path, selected, |cache, category| {
        load_overview(cache, &selected.league, category, false, |feed| {
            quote_rows(feed, &selected.currency)
        })
    })
}

fn write_snapshot_with(
    path: &Path,
    selected: &Selection,
    fetch: impl Fn(&Path, &str) -> io::Result<Vec<String>> + Sync,
) -> io::Result<()> {
    if !valid_text(&selected.league) || !CURRENCIES.contains(&selected.currency.as_str()) {
        return Err(io::Error::other(
            "Choose a league and a valid display currency.",
        ));
    }
    let ritual = path.with_extension("json");
    let fragments = path.with_extension("fragments.json");
    let mut rows = fetch(&ritual, "Ritual")?;
    let mut names: HashSet<_> = rows
        .iter()
        .filter_map(|row| row.split('\t').next())
        .map(str::to_lowercase)
        .collect();
    let mut append =
        |extra: Vec<String>| {
            rows.extend(extra.into_iter().filter(|row| {
                names.insert(row.split('\t').next().unwrap_or_default().to_lowercase())
            }));
        };
    append(fetch(&fragments, "Fragments")?);
    let mut partial = false;
    let categories = SHARED
        .into_iter()
        .chain([
            "Breach",
            "Essences",
            "Delirium",
            "Abyss",
            "Expedition",
            "Verisium",
        ])
        .collect::<Vec<_>>();
    let load = |category: &str| {
        let cache = if SHARED.contains(&category) {
            cache_path(path, &selected.league, category, false)
        } else {
            path.with_extension(format!("{}.json", category.to_ascii_lowercase()))
        };
        let result = fetch(&cache, category);
        (cache, result)
    };
    // Bound concurrent requests and merge in the original category priority order.
    for batch in categories.chunks(3) {
        std::thread::scope(|scope| {
            let jobs: Vec<_> = batch
                .iter()
                .map(|category| scope.spawn(|| load(category)))
                .collect();
            for (category, job) in batch.iter().zip(jobs) {
                let (cache, result) = job.join().unwrap();
                match result {
                    Ok(extra) => append(extra),
                    Err(error) => {
                        partial = true;
                        eprintln!("Could not refresh {category} prices: {error}");
                        if let Some(feed) = cached_feed(&cache, &selected.league)
                            && let Ok(extra) = quote_rows(&feed, &selected.currency)
                        {
                            append(extra);
                        }
                    }
                }
            }
        });
    }
    let status = if partial { "\tincomplete" } else { "" };
    let flag = if selected.empty { "\tshow-empty" } else { "" };
    let text = format!(
        "{}\t{}{flag}{status}\n{}\n",
        selected.league,
        selected.currency,
        rows.join("\n")
    );
    let time = modified(&ritual)
        .zip(modified(&fragments))
        .map(|(a, b)| a.min(b));
    atomic_write(path, text, time)
}

fn decode_leagues(data: &Value) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    data.as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = entry["id"].as_str().filter(|id| valid_text(id))?;
            let name = entry["name"].as_str().filter(|name| valid_text(name))?;
            seen.insert(id).then(|| (id.to_owned(), name.to_owned()))
        })
        .collect()
}

pub fn leagues(path: &Path, refresh: bool) -> Vec<(String, String)> {
    let cache = path.with_extension("leagues.json");
    if refresh && let Ok(data) = economy("leagues", &[], 5) {
        let values = decode_leagues(&data);
        if !values.is_empty() {
            let _ = write_json(&cache, &data);
            return values;
        }
    }
    decode_leagues(&read_json(&cache).unwrap_or_default())
}

pub fn initialize(path: &Path) -> io::Result<()> {
    let _guard = lock(path)?;
    if path.exists() {
        return Ok(());
    }
    let (league, _) = leagues(path, true)
        .into_iter()
        .next()
        .ok_or_else(|| io::Error::other("Could not load the active league list"))?;
    let primary = fetch_overview(&path.with_extension("json"), &league, "Ritual", false)?;
    let currency = primary["core"]["primary"]
        .as_str()
        .unwrap_or("divine")
        .to_owned();
    write_snapshot(
        path,
        &Selection {
            league,
            currency,
            empty: false,
        },
    )
}

pub fn refresh(path: &Path, uniques: bool, backfill: bool) -> io::Result<bool> {
    let _guard = lock(path)?;
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    let selected = selection(&text);
    let mut changed = modified(path)
        .and_then(|time| time.elapsed().ok())
        .is_some_and(|age| age >= crate::storage::PRICE_CACHE_TTL);
    changed |= incomplete(&text);
    if backfill && !changed {
        let ids: HashSet<_> = text
            .lines()
            .skip(1)
            .filter_map(|row| row.rsplit_once('\t').map(|(_, id)| id))
            .collect();
        changed = !ids.contains("divine") || !ids.contains("lesser-desert-rune");
    }
    if changed {
        write_snapshot(path, &selected)?;
    }
    if uniques {
        for category in UNIQUE_CATEGORIES {
            let cache = cache_path(path, &selected.league, category, true);
            let previous = modified(&cache);
            if !fresh(previous) || cached_feed(&cache, &selected.league).is_none() {
                cached_overview(path, &selected.league, category, true);
                changed |= modified(&cache) != previous;
            }
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_refresh_uses_only_matching_league_quotes_and_recovers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prices.tsv");
        let selected = selection("First\tdivine\tshow-empty");
        let feed = json!({
            "core":{"primary":"divine"},
            "items":[{"id":"orb","name":"Orb"}],
            "lines":[{"id":"orb","primaryValue":2}]
        });
        let cache = path.with_extension("breach.json");
        for league in ["First", "Second"] {
            write_json(&cache, &json!({"league":league,"overview":feed})).unwrap();
            write_snapshot_with(&path, &selected, |_, category| {
                if category == "Breach" {
                    return Err(io::Error::other("offline"));
                }
                Ok(Vec::new())
            })
            .unwrap();
            let text = fs::read_to_string(&path).unwrap();
            assert!(incomplete(&text));
            assert!(selection(&text).empty);
            assert_eq!(text.contains("Orb\t2d"), league == "First");
        }
        write_snapshot_with(&path, &selected, |_, _| quote_rows(&feed, "divine")).unwrap();
        let text = fs::read_to_string(path).unwrap();
        assert!(!incomplete(&text));
        assert_eq!(text.lines().count(), 2);
    }

    #[test]
    fn invalid_cache_and_failed_attempt_do_not_block_an_hour_of_refreshes() {
        let invalid = json!({"core":{"primary":"divine"},"lines":[{"id":"bad"}]});
        assert!(quote_rows(&invalid, "divine").is_err());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("feed.json");
        write_json(&path, &json!({"league":"First","overview":{"lines":[]}})).unwrap();
        assert!(cached_feed(&path, "First").is_none());
        let attempt = path.with_extension("attempt");
        atomic_write(&attempt, [], None).unwrap();
        assert!(recent_attempt(&attempt));
        let past = std::time::SystemTime::now() - Duration::from_secs(61);
        atomic_write(&attempt, [], Some(past)).unwrap();
        assert!(!recent_attempt(&attempt));
    }

    #[test]
    fn quotes_keep_legacy_snapshot_fields_and_convert_denomination() {
        let feed = json!({
            "items":[{"id":"omen","name":"Omen"}],
            "core":{"primary":"divine","rates":{"exalted":250,"chaos":90}},
            "lines":[{"id":"omen","primaryValue":10}]
        });
        assert_eq!(
            quote_rows(&feed, "exalted").unwrap(),
            ["Omen\t2.5ke\t2500\t900\t10\tomen"]
        );
    }
}
