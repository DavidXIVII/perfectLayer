use crate::market;
use serde_json::{Map, Value, json};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type CacheFiles = Vec<(PathBuf, SystemTime, u64)>;

pub struct RitualMarket {
    next_check: Instant,
    source: Option<(String, CacheFiles)>,
    pending: Option<Receiver<io::Result<Value>>>,
    cache: Value,
}

impl RitualMarket {
    pub fn new() -> Self {
        Self {
            next_check: Instant::now(),
            source: None,
            pending: None,
            cache: Value::Null,
        }
    }

    pub fn poll(&mut self, path: &Path, league: &str) -> bool {
        let mut changed = false;
        if let Some(job) = &self.pending {
            match job.try_recv() {
                Ok(Ok(cache)) => {
                    self.pending = None;
                    changed = unique_prices(&self.cache, league) != unique_prices(&cache, league);
                    self.cache = cache;
                }
                Ok(Err(error)) => {
                    eprintln!("Could not read the Ritual market cache: {error}");
                    self.retry();
                }
                Err(TryRecvError::Disconnected) => self.retry(),
                Err(TryRecvError::Empty) => return false,
            }
        }
        if Instant::now() < self.next_check || league.is_empty() {
            return changed;
        }
        self.next_check = Instant::now() + Duration::from_secs(1);
        let source = (league.to_owned(), unique_cache_files(path));
        if self.source.as_ref() != Some(&source) {
            self.source = Some(source);
            let (send, job) = mpsc::channel();
            let path = path.to_owned();
            std::thread::spawn(move || {
                let _ = send.send(read_prices(&path, true));
            });
            self.pending = Some(job);
        }
        changed
    }

    fn retry(&mut self) {
        self.pending = None;
        self.source = None;
        self.next_check = Instant::now() + Duration::from_secs(10);
    }

    pub fn unique_quote(&self, league: &str, id: &str) -> (Option<f64>, Option<f64>) {
        let Some(quote) = unique_prices(&self.cache, league).and_then(|prices| prices.get(id))
        else {
            return (None, None);
        };
        (quote["divine"].as_f64(), quote["exalted"].as_f64())
    }
}

fn unique_prices<'a>(cache: &'a Value, league: &str) -> Option<&'a Value> {
    (cache["league"].as_str() == Some(league)).then(|| &cache["uniques"])
}

fn unique_cache_files(path: &Path) -> CacheFiles {
    let mut files: Vec<_> = path
        .parent()
        .and_then(|parent| std::fs::read_dir(parent).ok())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            if !name.starts_with("ritual-unique") || !name.ends_with(".json") {
                return None;
            }
            let metadata = entry.metadata().ok()?;
            Some((entry.path(), metadata.modified().ok()?, metadata.len()))
        })
        .collect();
    files.sort_unstable();
    files
}

fn read_with_timestamp(path: &Path) -> io::Result<(String, u128)> {
    let mut file = File::open(path)?;
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    let timestamp = file
        .metadata()?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    Ok((text, timestamp))
}

fn quote(divine: Option<f64>, exalted: Option<f64>) -> Map<String, Value> {
    [("divine", divine), ("exalted", exalted)]
        .into_iter()
        .filter_map(|(key, value)| {
            let value = value.filter(|value| value.is_finite() && *value > 0.0)?;
            Some((key.to_owned(), json!(value)))
        })
        .collect()
}

pub fn read_prices(prices: &Path, include_quotes: bool) -> io::Result<Value> {
    let (text, mut updated_at) = match read_with_timestamp(prices) {
        Ok(snapshot) => snapshot,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Value::Null),
        Err(error) => return Err(error),
    };
    let mut rows = text.lines();
    let Some(league) = rows
        .next()
        .and_then(|row| row.split('\t').next())
        .filter(|name| !name.is_empty())
    else {
        return Ok(Value::Null);
    };

    let mut exchange = Map::new();
    if include_quotes {
        for row in rows {
            let mut fields = row.split('\t').chain(std::iter::repeat(""));
            let name = fields.next().unwrap_or_default();
            let exalted = fields.nth(1).and_then(|value| value.trim().parse().ok());
            let divine = fields.nth(1).and_then(|value| value.trim().parse().ok());
            let id = fields.next().unwrap_or_default();
            let value = quote(divine, exalted);
            if !name.is_empty() && !value.is_empty() {
                exchange.insert(
                    if id.is_empty() {
                        name.to_lowercase()
                    } else {
                        id.to_owned()
                    },
                    Value::Object(value),
                );
            }
        }
    }

    let mut uniques = Map::new();
    let mut revision = vec![updated_at.to_string()];
    for category in market::UNIQUE_CATEGORIES {
        let path = market::cache_path(prices, league, category, true);
        let (text, timestamp) = match read_with_timestamp(&path) {
            Ok(cache) => cache,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let Ok(cache) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let Some(overview) = market::cached_overview_for_league(cache, league) else {
            continue;
        };
        revision.push(format!("{category}:{timestamp}"));
        updated_at = updated_at.min(timestamp);
        if !include_quotes {
            continue;
        }
        let divine = market::rate(&overview["core"], "divine");
        let exalted = market::rate(&overview["core"], "exalted");
        for item in overview["lines"].as_array().into_iter().flatten() {
            let Some(id) = item["detailsId"].as_str().filter(|id| !id.is_empty()) else {
                continue;
            };
            let Some(price) = market::positive(&item["primaryValue"]) else {
                continue;
            };
            if item["corrupted"].as_bool() == Some(true) {
                continue;
            }
            let value = quote(
                divine.map(|rate| price * rate),
                exalted.map(|rate| price * rate),
            );
            if !value.is_empty() {
                let value = Value::Object(value);
                if let Some(alias) = item["itemId"].as_str().filter(|alias| !alias.is_empty()) {
                    uniques.insert(alias.to_owned(), value.clone());
                }
                uniques.insert(id.to_owned(), value);
            }
        }
    }

    Ok(json!({
        "league": league, "updatedAt": updated_at,
        "incomplete": market::incomplete(&text) || revision.len() != market::UNIQUE_CATEGORIES.len() + 1,
        "revision": revision.join(":"), "exchange": exchange, "uniques": uniques
    }))
}

pub fn price_status(prices: &Path, refreshing: bool) -> io::Result<Value> {
    let cache = read_prices(prices, false)?;
    Ok(json!({
        "league": cache["league"], "updated_at": cache["updatedAt"],
        "incomplete": cache["incomplete"].as_bool().unwrap_or(false), "refreshing": refreshing,
        "stale_after_seconds": crate::storage::PRICE_CACHE_TTL.as_secs()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_existing_market_cache_and_reports_the_same_age_in_settings() {
        let directory = tempfile::tempdir().unwrap();
        let prices = directory.path().join("prices.tsv");
        let legacy = directory.path().join("ritual-uniqueweapons-f9d47d44ec57f936.json");
        let other_league = directory.path().join("ritual-uniquearmours-f9d47d44ec57f936.json");
        std::fs::write(
            &prices,
            "Test League\tdivine\nCatalysing\t25e\t25\t1\t0.25\tomen-catalysing\n",
        )
        .unwrap();
        std::fs::write(&legacy, json!({
            "league": "Test League",
            "overview": {
                "core": {"primary": "divine", "rates": {"exalted": 100}},
                "lines": [
                    {"detailsId": "redbeak-shortsword", "itemId": "Redbeak Shortsword", "primaryValue": 2},
                    {"detailsId": "redbeak-shortsword", "itemId": "Redbeak Shortsword", "primaryValue": 70, "corrupted": true},
                    {"detailsId": "invalid-value", "primaryValue": -1}
                ]
            }
        }).to_string()).unwrap();
        std::fs::write(
            &other_league,
            json!({
                "league": "Other League",
                "overview": {"core": {"primary": "divine"}, "lines": []}
            })
            .to_string(),
        )
        .unwrap();
        let cache = read_prices(&prices, true).unwrap();
        let status = price_status(&prices, true).unwrap();

        assert_eq!(
            cache["exchange"]["omen-catalysing"],
            json!({"divine": 0.25, "exalted": 25.0})
        );
        assert_eq!(
            cache["uniques"]["redbeak-shortsword"],
            json!({"divine": 2.0, "exalted": 200.0})
        );
        assert_eq!(
            cache["uniques"]["Redbeak Shortsword"],
            cache["uniques"]["redbeak-shortsword"]
        );
        assert!(cache["uniques"].get("invalid-value").is_none());
        assert_eq!(cache["incomplete"], true);
        assert!(
            !cache["revision"]
                .as_str()
                .unwrap()
                .contains("UniqueArmours")
        );
        assert_eq!(status["updated_at"], cache["updatedAt"]);
        assert_eq!(status["stale_after_seconds"], 3600);
        assert_eq!(status["refreshing"], true);
    }

    #[test]
    fn changed_unique_quotes_update_the_active_league_only() {
        let mut market = RitualMarket::new();
        market.cache = json!({"league": "First", "uniques": {"item": {"divine": 2.0}}});
        market.next_check = Instant::now() + Duration::from_secs(1);
        let (send, receive) = mpsc::channel();
        market.pending = Some(receive);
        send.send(Ok(
            json!({"league": "First", "uniques": {"item": {"divine": 5.0}}}),
        ))
        .unwrap();
        assert!(market.poll(Path::new("unused.tsv"), "First"));
        assert_eq!(market.unique_quote("First", "item"), (Some(5.0), None));
        assert_eq!(market.unique_quote("Second", "item"), (None, None));
        assert!(!market.poll(Path::new("unused.tsv"), "First"));
    }
}
