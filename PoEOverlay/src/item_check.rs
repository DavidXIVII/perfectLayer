use crate::market;
use regex::Regex;
use serde_json::{Value, json};
use std::{
    io::{self, Read},
    path::Path,
    sync::OnceLock,
    time::{Duration, Instant},
};

const TRADE_API: &str = "https://www.pathofexile.com/api/trade2";
const CACHE_TTL: Duration = Duration::from_secs(45);
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const EXPLICIT_ATTACK_SPEED: &str = "explicit.stat_681332047";
const TOTAL_ELEMENTAL_RESISTANCE: &str = "pseudo.pseudo_total_elemental_resistance";

#[derive(Clone, Debug, PartialEq)]
pub struct ItemModifier {
    pub text: String,
    pub value: Option<f64>,
    roll_bounds: Option<(f64, f64)>,
    from_affix: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedItem {
    pub name: String,
    pub base_type: String,
    pub rarity: String,
    pub item_level: Option<u32>,
    pub corrupted: bool,
    pub mirrored: bool,
    pub sanctified: bool,
    pub unidentified: bool,
    class: String,
    properties: Vec<ItemProperty>,
    pub modifiers: Vec<ItemModifier>,
}

#[derive(Clone, Debug, PartialEq)]
struct ItemProperty {
    key: &'static str,
    label: &'static str,
    value: f64,
    quality_normalized: bool,
}

struct PseudoStat {
    key: &'static str,
    label: &'static str,
    value: f64,
    minimum: f64,
    sources: Vec<usize>,
}

#[derive(Clone)]
struct StatDefinition {
    id: String,
    text: String,
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn item_value(text: &str) -> Option<f64> {
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    let number = NUMBER.get_or_init(|| Regex::new(r"[-+]?(?:\d+(?:\.\d+)?|\.\d+)").unwrap());
    number.find(text)?.as_str().parse().ok()
}

fn is_item_metadata(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    [
        "item level:",
        "quality:",
        "quality (",
        "requires ",
        "requires:",
        "sockets:",
        "stack size:",
        "level:",
        "monster level:",
        "revives available:",
        "pack size:",
        "item rarity:",
        "magic monsters:",
        "rare monsters:",
        "waystone drop chance:",
        "experience:",
        "armour:",
        "evasion rating:",
        "energy shield:",
        "block chance:",
        "runic ward:",
        "physical damage:",
        "elemental damage:",
        "fire damage:",
        "cold damage:",
        "lightning damage:",
        "chaos damage:",
        "critical hit chance:",
        "attacks per second:",
        "weapon range:",
        "requirements:",
        "str:",
        "dex:",
        "int:",
        "waystone tier:",
        "area level:",
        "unidentified",
        "corrupted",
        "twice corrupted",
        "double corrupted",
        "mirrored",
        "sanctified",
        "fractured item",
        "synthesised item",
        "influenced",
        "split",
        "cannot be modified",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

fn clean_rolls(text: &str) -> (String, Option<(f64, f64)>) {
    static RANGE: OnceLock<Regex> = OnceLock::new();
    let regex = RANGE.get_or_init(|| {
        Regex::new(
            r"([+-]?\d+(?:\.\d+)?)\s*\(\s*([+-]?\d+(?:\.\d+)?)\s*[-–—]\s*([+-]?\d+(?:\.\d+)?)\s*\)",
        )
        .unwrap()
    });
    let bounds = regex.captures(text).and_then(|captures| {
        let first = captures[2].parse::<f64>().ok()?;
        let last = captures[3].parse::<f64>().ok()?;
        Some((first.min(last), first.max(last)))
    });
    (regex.replace_all(text, "$1").into_owned(), bounds)
}

const ITEM_PROPERTIES: &[(&str, &str, &str)] = &[
    ("Armour:", "armour", "Armour"),
    ("Evasion Rating:", "evasion", "Evasion"),
    ("Energy Shield:", "energyShield", "Energy Shield"),
    ("Runic Ward:", "ward", "Runic Ward"),
    ("Block Chance:", "block", "Block Chance"),
    ("Attacks per Second:", "attackSpeed", "Attacks per Second"),
    (
        "Critical Hit Chance:",
        "criticalChance",
        "Critical Hit Chance",
    ),
    ("Quality:", "quality", "Quality"),
    ("Sockets:", "sockets", "Sockets"),
];

const WAYSTONE_PROPERTIES: &[(&str, &str, &str)] = &[
    ("Pack Size:", "mapPackSize", "Pack Size"),
    ("Item Rarity:", "mapItemRarity", "Item Rarity"),
    ("Magic Monsters:", "mapMagicMonsters", "Magic Monsters"),
    ("Rare Monsters:", "mapRareMonsters", "Rare Monsters"),
    ("Revives Available:", "mapRevives", "Revives Available"),
    (
        "Waystone Drop Chance:",
        "mapDropChance",
        "Waystone Drop Chance",
    ),
];

fn item_property(
    prefix: &str,
    key: &'static str,
    label: &'static str,
    lines: &[&str],
) -> Option<ItemProperty> {
    let text = lines
        .iter()
        .find_map(|line| line.strip_prefix(prefix))
        .or_else(|| {
            (key == "quality")
                .then(|| {
                    lines.iter().find_map(|line| {
                        line.strip_prefix("Quality (")?
                            .split_once("):")
                            .map(|(_, value)| value)
                    })
                })
                .flatten()
        })?;
    let value = match key {
        "sockets" => text
            .split_whitespace()
            .filter(|socket| *socket == "S")
            .count() as f64,
        "gemSockets" => text
            .split_whitespace()
            .filter(|socket| *socket == "G")
            .count() as f64,
        _ => item_value(&text.replace(',', ""))?,
    };
    (value.is_finite() && value >= 0.).then_some(ItemProperty {
        key,
        label,
        value,
        quality_normalized: false,
    })
}

fn is_uncut_gem(class: &str) -> bool {
    matches!(
        class,
        "Uncut Skill Gems" | "Uncut Spirit Gems" | "Uncut Support Gems"
    )
}

fn supports_market_search(item: &ParsedItem) -> bool {
    matches!(
        item.rarity.as_str(),
        "Rare" | "Unique" | "Magic" | "Normal" | "Gem"
    ) || is_uncut_gem(&item.class)
}

fn damage_average(text: &str) -> f64 {
    static RANGE: OnceLock<Regex> = OnceLock::new();
    let range = RANGE.get_or_init(|| {
        Regex::new(r"(\d+(?:,\d{3})*(?:\.\d+)?)\s*[-–—]\s*(\d+(?:,\d{3})*(?:\.\d+)?)").unwrap()
    });
    range
        .captures_iter(text)
        .filter_map(|endpoints| {
            let min = endpoints[1].replace(',', "").parse::<f64>().ok()?;
            let max = endpoints[2].replace(',', "").parse::<f64>().ok()?;
            (min <= max).then_some(min / 2. + max / 2.)
        })
        .sum()
}

fn weapon_dps(lines: &[&str], item: &ParsedItem) -> Vec<ItemProperty> {
    let value = |key| {
        item.properties
            .iter()
            .find(|p| p.key == key)
            .map(|p| p.value)
    };
    let Some(speed) = value("attackSpeed") else {
        return Vec::new();
    };
    let damage = |prefix| {
        lines
            .iter()
            .find_map(|line| line.strip_prefix(prefix))
            .map(damage_average)
    };
    let quality = value("quality").unwrap_or(0.);
    let normalize = quality < 20.
        && !item.corrupted
        && !item.mirrored
        && !item.sanctified
        && !lines
            .iter()
            .any(|line| line.eq_ignore_ascii_case("Cannot be modified"));
    let physical_damage = damage("Physical Damage:").unwrap_or(0.);
    let physical = physical_damage
        * speed
        * if normalize {
            120. / (100. + quality)
        } else {
            1.
        };
    let elemental = damage("Elemental Damage:").unwrap_or_else(|| {
        ["Fire Damage:", "Cold Damage:", "Lightning Damage:"]
            .into_iter()
            .filter_map(damage)
            .sum()
    }) * speed;
    let chaos = damage("Chaos Damage:").unwrap_or(0.) * speed;
    let normalized_physical = normalize && physical > 0.;
    [
        ("physicalDps", "Physical DPS", physical, normalized_physical),
        ("elementalDps", "Elemental DPS", elemental, false),
        (
            "totalDps",
            "Total DPS",
            physical + elemental + chaos,
            normalized_physical,
        ),
    ]
    .into_iter()
    .filter(|(key, _, value, _)| {
        value.is_finite()
            && *value > 0.
            && (*key != "totalDps" || chaos > 0. || (physical > 0. && elemental > 0.))
    })
    .map(|(key, label, value, quality_normalized)| ItemProperty {
        key,
        label,
        value,
        quality_normalized,
    })
    .collect()
}

pub fn parse_item(text: &str) -> Result<ParsedItem, String> {
    if text.trim().is_empty() {
        return Err("No item text was copied. Hover an item and try again.".into());
    }
    if text.len() > 64 * 1024 {
        return Err("The copied item text is too large to parse.".into());
    }

    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let rarity_at = lines
        .iter()
        .position(|line| line.to_ascii_lowercase().starts_with("rarity:"))
        .ok_or_else(|| "Copied text is not a supported English item description.".to_owned())?;
    let rarity = lines[rarity_at]
        .split_once(':')
        .map(|(_, rarity)| rarity.trim())
        .filter(|rarity| !rarity.is_empty())
        .ok_or_else(|| "The copied item description has no rarity.".to_owned())?
        .to_owned();

    let class = lines[..rarity_at]
        .iter()
        .find_map(|line| line.strip_prefix("Item Class:"))
        .map(str::trim)
        .filter(|class| !class.is_empty())
        .or_else(|| (rarity == "Gem").then_some("Gems"))
        .ok_or_else(|| "The copied item description has no item class.".to_owned())?;

    let item_header: Vec<_> = lines[rarity_at + 1..]
        .iter()
        .take_while(|line| !line.starts_with("--------"))
        .copied()
        .collect();
    let base_type = item_header
        .last()
        .copied()
        .filter(|line| !line.is_empty())
        .ok_or_else(|| "The copied item description has no base type.".to_owned())?;
    let name = if item_header.len() > 1 {
        item_header[0]
    } else {
        base_type
    };

    let mut item_level = None;
    for line in &lines {
        if let Some(level) = line.strip_prefix("Item Level:") {
            item_level = level.trim().parse().ok();
        }
    }

    let mut properties: Vec<_> = if rarity == "Gem" {
        [
            ("Level:", "gemLevel", "Gem Level"),
            ("Quality:", "quality", "Quality"),
            ("Sockets:", "gemSockets", "Gem Sockets"),
        ]
        .into_iter()
        .filter_map(|(prefix, key, label)| item_property(prefix, key, label, &lines))
        .collect()
    } else {
        ITEM_PROPERTIES
            .iter()
            .filter_map(|&(prefix, key, label)| item_property(prefix, key, label, &lines))
            .collect()
    };
    if class == "Waystones" {
        if let Some(tier) = base_type
            .strip_prefix("Waystone (Tier ")
            .and_then(|tier| tier.strip_suffix(')'))
            .and_then(|tier| tier.parse::<u32>().ok())
        {
            properties.push(ItemProperty {
                key: "mapTier",
                label: "Waystone Tier",
                value: f64::from(tier),
                quality_normalized: false,
            });
        }
        properties.extend(
            WAYSTONE_PROPERTIES
                .iter()
                .filter_map(|&(prefix, key, label)| item_property(prefix, key, label, &lines)),
        );
    }
    let mut after_header = false;
    let mut modifiers = Vec::new();
    let mut source = None;
    let mut modifier_effect = None;
    for line in &lines[rarity_at + 1..] {
        if line.starts_with("--------") {
            after_header = true;
            source = None;
            modifier_effect = None;
            continue;
        }
        if line.starts_with('{') {
            modifier_effect = line
                .trim_end_matches('}')
                .rsplit_once('—')
                .and_then(|(_, effect)| effect.trim().strip_suffix("% Increased"))
                .and_then(|percent| percent.parse::<f64>().ok())
                .filter(|percent| percent.is_finite() && *percent > 0.);
            let header = line.to_ascii_lowercase();
            source = [
                ("implicit", "implicit"),
                ("desecrated", "desecrated"),
                ("fractured", "fractured"),
                ("rune", "rune"),
                ("augment", "rune"),
                ("enchant", "enchant"),
                ("crafted", "crafted"),
                ("prefix", "explicit"),
                ("suffix", "explicit"),
            ]
            .into_iter()
            .find_map(|(word, kind)| header.starts_with(&format!("{{ {word} ")).then_some(kind));
            continue;
        }
        if !after_header
            || is_item_metadata(line)
            || line.ends_with(':')
            || line.starts_with("Note:")
            || line.starts_with("~")
        {
            continue;
        }
        let (mut text, mut roll_bounds) =
            clean_rolls(line.strip_suffix(" — Unscalable Value").unwrap_or(line));
        if let Some(effect) = modifier_effect
            && let Some((value, _)) = resistance_bonus(modifier_source(&text).0)
            && let Some((roll, tail)) = text.split_once('%')
        {
            let scale = |value: f64| (value + value * effect / 100.).trunc();
            let value = scale(value);
            let sign = if roll.starts_with('+') { "+" } else { "" };
            text = format!("{sign}{value}%{tail}");
            roll_bounds = roll_bounds.map(|(min, max)| (scale(min), scale(max)));
        }
        if let Some(kind) = source
            && kind != "explicit"
            && modifier_source(&text).1 == "explicit."
        {
            text.push_str(&format!(" ({kind})"));
        }
        modifiers.push(ItemModifier {
            value: item_value(&text),
            text,
            roll_bounds,
            from_affix: source.is_some(),
        });
    }

    if name.is_empty() || base_type.is_empty() {
        return Err("The copied item description is incomplete.".into());
    }

    let market_base = if rarity == "Normal" {
        base_type.strip_prefix("Superior ").unwrap_or(base_type)
    } else {
        base_type
    };
    let mut item = ParsedItem {
        name: name.to_owned(),
        base_type: market_base.to_owned(),
        rarity,
        item_level,
        corrupted: lines.iter().any(|line| {
            [
                "Corrupted",
                "Corrupted Twice",
                "Twice Corrupted",
                "Double Corrupted",
            ]
            .iter()
            .any(|state| line.eq_ignore_ascii_case(state))
        }),
        mirrored: lines
            .iter()
            .any(|line| line.eq_ignore_ascii_case("Mirrored")),
        sanctified: lines
            .iter()
            .any(|line| line.eq_ignore_ascii_case("Sanctified")),
        unidentified: lines.contains(&"Unidentified"),
        class: class.to_owned(),
        properties,
        modifiers,
    };
    let dps = weapon_dps(&lines, &item);
    item.properties.splice(..0, dps);
    Ok(item)
}

impl ParsedItem {
    pub fn to_json(&self, prices: &Path) -> Value {
        let snapshot = std::fs::read_to_string(prices).unwrap_or_default();
        let market_search = supports_market_search(self);
        let cached_quote = (!market_search)
            .then(|| snapshot_quote(&snapshot, &self.name))
            .flatten();
        let saved =
            crate::storage::read_json(&prices.with_extension("trade-session.stats.json")).ok();
        let catalog = saved.as_ref().map(stat_definitions).unwrap_or_default();
        let matched = matched_modifiers(self, &catalog);
        let totals = pseudo_totals(self, &catalog);
        let recommended = quick_selections(self, &matched, &totals);
        json!({
            "name": self.name,
            "displayCurrency": market::selection(&snapshot).currency,
            "marketSearch": market_search,
            "cachedQuote": cached_quote,
            "baseType": self.base_type,
            "standardBase": standard_unique_base(self),
            "class": self.class,
            "rarity": self.rarity,
            "catalogReady": !catalog.is_empty() || self.modifiers.is_empty(),
            "itemLevel": self.item_level,
            "corrupted": self.corrupted,
            "mirrored": self.mirrored,
            "sanctified": self.sanctified,
            "unidentified": self.unidentified,
            "properties": self.properties.iter().map(|property| json!({
                "key": property.key, "label": property.label,
                "value": if property.key.ends_with("Dps") { property.value.round() } else { property.value },
                "qualityNormalized": property.quality_normalized,
                "minimum": property_minimum(property), "checked": recommended.iter().any(|filter| filter["property"] == property.key),
            })).collect::<Vec<_>>(),
            "totals": totals.iter().map(|total| json!({
                "key": total.key, "label": total.label, "value": total.value,
                "sources": total.sources.len(), "contributors": total.sources,
                "minimum": total.minimum, "checked": recommended.iter().any(|filter| filter["pseudo"] == total.key),
            })).collect::<Vec<_>>(),
            "modifiers": self.modifiers.iter().enumerate().filter_map(|(index, modifier)| {
                let stat = matched[index].as_ref();
                if !catalog.is_empty() && stat.is_none() && !modifier.from_affix { return None; }
                let value = stat.map_or(modifier.value, |(_, value)| *value);
                Some(json!({
                "index": index,
                "text": modifier_source(&modifier.text).0,
                "kind": modifier_source(&modifier.text).1.trim_end_matches('.'),
                "minimum": value.map(|value| {
                    if self.rarity == "Unique" {
                        unique_roll_minimum(modifier, value).unwrap_or_else(|| suggested_minimum(value))
                    } else {
                        suggested_minimum(value)
                    }
                }),
                "value": value,
                "supported": catalog.is_empty() || stat.is_some(),
                "checked": recommended.iter().any(|filter| filter["index"] == index),
            }))}).collect::<Vec<_>>(),
        })
    }
}

fn trade_catalog(trade: &mut TradeSession, name: &str) -> io::Result<Value> {
    let path = trade.path.with_extension(format!("{name}.json"));
    let saved = crate::storage::read_json(&path).ok().filter(|data| {
        data["result"]
            .as_array()
            .is_some_and(|groups| !groups.is_empty())
    });
    if let Some(data) = saved.as_ref().filter(|_| {
        crate::storage::modified(&path)
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age < Duration::from_secs(24 * 3600))
    }) {
        return Ok(data.clone());
    }
    match trade.request(name, client()?.get(format!("{TRADE_API}/data/{name}"))) {
        Ok(data)
            if data["result"]
                .as_array()
                .is_some_and(|groups| !groups.is_empty()) =>
        {
            crate::storage::write_json(&path, &data)?;
            Ok(data)
        }
        Ok(_) => saved.ok_or_else(|| io::Error::other("Trade catalog is unavailable.")),
        Err(error) => saved.ok_or(error),
    }
}

fn catalog_entries(data: &Value) -> impl Iterator<Item = &Value> {
    data["result"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| group["entries"].as_array().into_iter().flatten())
}

fn stat_catalog(trade: &mut TradeSession) -> io::Result<Vec<StatDefinition>> {
    let data = trade_catalog(trade, "stats")?;
    Ok(stat_definitions(&data))
}

pub fn load_item_filters(prices: &Path, text: &str) -> io::Result<Value> {
    let item = parse_item(text).map_err(io::Error::other)?;
    if supports_market_search(&item) && !item.modifiers.is_empty() {
        let mut trade = TradeSession::open(prices)?;
        trade_catalog(&mut trade, "stats")?;
    }
    Ok(item.to_json(prices))
}

fn stat_definitions(data: &Value) -> Vec<StatDefinition> {
    catalog_entries(data)
        .filter(|entry| entry.get("option").is_none())
        .filter_map(|entry| {
            Some(StatDefinition {
                id: entry["id"].as_str()?.to_owned(),
                text: entry["text"].as_str()?.to_owned(),
            })
        })
        .collect()
}

fn magic_base<'a>(name: &str, catalog: &'a Value) -> Option<&'a str> {
    let name = format!(" {name} ");
    catalog_entries(catalog)
        .filter(|entry| entry.get("name").is_none())
        .filter_map(|entry| entry["type"].as_str())
        .filter(|base| name.contains(&format!(" {base} ")))
        .max_by_key(|base| base.len())
}

fn modifier_source(text: &str) -> (&str, &str) {
    for (suffix, kind) in [
        (" (implicit)", "implicit."),
        (" (rune)", "rune."),
        (" (augmented)", "rune."),
        (" (added rune)", "rune."),
        (" (enchant)", "enchant."),
        (" (fractured)", "fractured."),
        (" (crafted)", "crafted."),
        (" (desecrated)", "desecrated."),
    ] {
        if let Some(line) = text.strip_suffix(suffix) {
            return (line, kind);
        }
    }
    (text, "explicit.")
}

fn match_template(template: &str, line: &str) -> Option<Vec<f64>> {
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    let number = NUMBER.get_or_init(|| Regex::new(r"^[-+]?(?:\d+(?:\.\d+)?|\.\d+)").unwrap());
    let template = normalized(template);
    let mut remaining = normalized(line);
    let mut parts = template.split('#');
    let first = parts.next()?;
    remaining = remaining.strip_prefix(first)?.to_owned();
    let mut values = Vec::new();
    for literal in parts {
        let matched = number.find(&remaining)?;
        values.push(matched.as_str().parse().ok()?);
        remaining = remaining[matched.end()..].to_owned();
        remaining = remaining.strip_prefix(literal)?.to_owned();
    }
    remaining.is_empty().then_some(values)
}

fn resistance_bonus(line: &str) -> Option<(f64, f64)> {
    [
        ("#% to Fire Resistance", 1.),
        ("#% to Cold Resistance", 1.),
        ("#% to Lightning Resistance", 1.),
        ("#% to Fire and Cold Resistances", 2.),
        ("#% to Fire and Lightning Resistances", 2.),
        ("#% to Cold and Lightning Resistances", 2.),
        ("#% to all Elemental Resistances", 3.),
    ]
    .into_iter()
    .find_map(|(pattern, count)| Some((*match_template(pattern, line)?.first()?, count)))
}

fn matched_modifiers<'a>(
    item: &ParsedItem,
    definitions: &'a [StatDefinition],
) -> Vec<Option<(&'a str, Option<f64>)>> {
    item.modifiers
        .iter()
        .map(|modifier| {
            let (line, kind) = modifier_source(&modifier.text);
            definitions
                .iter()
                .filter(|stat| stat.id.starts_with(kind))
                .find_map(|stat| {
                    let mut values = match_template(&stat.text, line).or_else(|| {
                        if stat.text != "#% increased Attack Speed" {
                            return None;
                        }
                        let mut values = match_template("#% reduced Attack Speed", line)?;
                        // Trade catalogues both directions under increased attack speed.
                        values[0] = -values[0];
                        Some(values)
                    })?;
                    let value = match values.len() {
                        0 => None,
                        1 => values.pop(),
                        2 if line.contains(" to ") => Some((values[0] + values[1]) / 2.0),
                        _ => return None,
                    };
                    Some((stat.id.as_str(), value))
                })
        })
        .collect()
}

#[derive(Default)]
struct PseudoAmount {
    value: f64,
    lower_bound: f64,
    sources: Vec<usize>,
}

impl PseudoAmount {
    fn add(&mut self, index: usize, value: f64, known_minimum: Option<f64>, multiplier: f64) {
        if value == 0.0 {
            return;
        }
        self.value += value * multiplier;
        self.lower_bound += known_minimum
            .unwrap_or_else(|| suggested_minimum(value))
            .min(value)
            * multiplier;
        self.sources.push(index);
    }
}

fn pseudo_totals(item: &ParsedItem, definitions: &[StatDefinition]) -> Vec<PseudoStat> {
    let mut life = PseudoAmount::default();
    let mut strength = PseudoAmount::default();
    let mut resistance = PseudoAmount::default();
    for (index, modifier) in item.modifiers.iter().enumerate() {
        let (line, kind) = modifier_source(&modifier.text);
        let contribute = |target: &mut PseudoAmount, patterns: &[&str], multiplier| {
            if let Some(value) = patterns.iter().find_map(|pattern| {
                match_template(pattern, line).and_then(|values| values.first().copied())
            }) {
                // An applied socket augment has a fixed value when no roll range is shown.
                let lower = modifier
                    .roll_bounds
                    .map(|(min, _)| min)
                    .or((kind == "rune.").then_some(value));
                target.add(index, value, lower, multiplier);
            }
        };
        contribute(&mut life, &["# to maximum Life"], 1.);
        contribute(
            &mut strength,
            &[
                "# to Strength",
                "# to all Attributes",
                "# to Strength and Dexterity",
                "# to Strength and Intelligence",
            ],
            1.,
        );
        if let Some((value, count)) = resistance_bonus(line) {
            let lower = modifier
                .roll_bounds
                .map(|(min, _)| min)
                .or((kind == "rune.").then_some(value));
            resistance.add(index, value, lower, count);
        }
    }
    if life.value > 0.0 {
        life.value += strength.value * 2.0;
        life.lower_bound += strength.lower_bound * 2.0;
        life.sources.extend(&strength.sources);
    }
    [
        ("pseudo.pseudo_total_life", "Total maximum Life", life),
        (
            TOTAL_ELEMENTAL_RESISTANCE,
            "Total Elemental Resistance",
            resistance,
        ),
        ("pseudo.pseudo_total_strength", "Total Strength", strength),
    ]
    .into_iter()
    .filter(|(key, _, amount)| amount.value > 0.0 && definitions.iter().any(|stat| stat.id == *key))
    .map(|(key, label, amount)| PseudoStat {
        key,
        label,
        value: amount.value,
        minimum: (if key == TOTAL_ELEMENTAL_RESISTANCE && unique_accessory(item) {
            (amount.value * 0.95).ceil()
        } else {
            suggested_minimum(amount.value)
        })
        .max(amount.lower_bound.floor())
        .min(amount.value),
        sources: amount.sources,
    })
    .collect()
}

fn property_minimum(property: &ItemProperty) -> f64 {
    match property.key {
        "sockets" | "quality" | "criticalChance" | "gemLevel" | "gemSockets" | "mapTier" => {
            property.value
        }
        "attackSpeed" => attack_speed_minimum(property.value),
        "physicalDps" | "elementalDps" | "totalDps" => (property.value * 0.9).round(),
        _ => suggested_minimum(property.value),
    }
}

fn attack_speed_minimum(value: f64) -> f64 {
    ((value * 100.).round() * 0.9).floor() / 100.
}

fn unique_accessory(item: &ParsedItem) -> bool {
    item.rarity == "Unique"
        && !item.unidentified
        && matches!(item.class.as_str(), "Rings" | "Amulets" | "Belts")
}

fn unique_roll_minimum(modifier: &ItemModifier, value: f64) -> Option<f64> {
    let (min, max) = modifier.roll_bounds?;
    (min < max && (min..=max).contains(&value))
        .then(|| ((value - (max - min) / 10.).floor()).max(min))
}

fn defence_property(item: &ParsedItem) -> Option<&ItemProperty> {
    item.properties
        .iter()
        .find(|property| property.key == "armour")
        .or_else(|| {
            let mut properties = item
                .properties
                .iter()
                .filter(|property| matches!(property.key, "evasion" | "energyShield" | "ward"));
            let first = properties.next()?;
            properties.next().is_none().then_some(first)
        })
}

fn quick_selections(
    item: &ParsedItem,
    matched: &[Option<(&str, Option<f64>)>],
    totals: &[PseudoStat],
) -> Vec<Value> {
    if item.rarity == "Gem" || item.class == "Waystones" {
        return item
            .properties
            .iter()
            .filter(|property| {
                matches!(property.key, "gemLevel" | "mapTier" | "mapDropChance")
                    || (property.key == "gemSockets" && property.value > 2.)
            })
            .map(|property| json!({"property":property.key, "min":property_minimum(property)}))
            .collect();
    }
    if unique_accessory(item)
        && let Some(total) = totals
            .iter()
            .find(|total| total.key == TOTAL_ELEMENTAL_RESISTANCE)
    {
        return vec![json!({"pseudo": total.key, "min": total.minimum})];
    }
    let defence = defence_property(item);
    if item.rarity == "Unique" && !item.unidentified && defence.is_none() {
        let rolls = matched
            .iter()
            .zip(&item.modifiers)
            .enumerate()
            .filter_map(|(index, (stat, modifier))| {
                let (id, value) = stat.as_ref()?;
                if !id.starts_with("explicit.") {
                    return None;
                }
                let min = unique_roll_minimum(modifier, (*value)?)?;
                Some(json!({"index": index, "min": min}))
            })
            .take(3)
            .collect::<Vec<_>>();
        if !rolls.is_empty() {
            return rolls;
        }
    }
    let mut selection = Vec::new();
    if let Some(property) = defence {
        selection.push(json!({"property": property.key, "min": property_minimum(property)}));
    }
    let property = |key| item.properties.iter().find(|property| property.key == key);
    let variable_weapon = matches!(item.rarity.as_str(), "Rare" | "Magic") && !item.unidentified;
    let damage = if variable_weapon {
        let physical = property("physicalDps");
        let total = property("totalDps");
        physical
            .filter(|physical| total.is_none_or(|total| physical.value >= total.value * 0.67))
            .or(total)
            .or_else(|| property("elementalDps"))
    } else {
        None
    };
    let weapon_metric = damage
        .or_else(|| property("attackSpeed").filter(|_| !item.unidentified))
        .map(|property| json!({"property": property.key, "min": property_minimum(property)}));
    if !variable_weapon {
        selection.extend(weapon_metric);
        return selection;
    }
    selection.extend(
        totals
            .iter()
            .filter(|total| total.key != "pseudo.pseudo_total_strength")
            .map(|total| json!({"pseudo": total.key, "min": total.minimum})),
    );
    if selection.is_empty() && damage.is_none() {
        selection.extend(
            matched
                .iter()
                .enumerate()
                .filter_map(|(index, stat)| {
                    let (id, value) = stat.as_ref()?;
                    if weapon_metric.is_some() && *id == EXPLICIT_ATTACK_SPEED {
                        return None;
                    }
                    let explicit = modifier_source(&item.modifiers[index].text).1 == "explicit.";
                    explicit.then(|| json!({"index": index, "min": value.map(suggested_minimum)}))
                })
                .take(2),
        );
    }
    if let Some(metric) = weapon_metric {
        selection.insert(0, metric);
    }
    selection
}

fn query_filters(
    item: &ParsedItem,
    selected: &[Value],
    definitions: &[StatDefinition],
) -> (Vec<Value>, Vec<String>) {
    if !selected.iter().any(|filter| filter["index"].is_u64()) {
        return (Vec::new(), Vec::new());
    }
    let matched = matched_modifiers(item, definitions);
    let mut filters = Vec::new();
    let mut unsupported = Vec::new();
    for selection in selected {
        let Some(index) = selection["index"].as_u64().map(|index| index as usize) else {
            continue;
        };
        let Some(modifier) = item.modifiers.get(index) else {
            unsupported.push("Unknown modifier".into());
            continue;
        };
        let Some((id, value)) = matched[index] else {
            unsupported.push(modifier.text.clone());
            continue;
        };
        let mut filter = json!({
            "id": id,
            "disabled": false,
        });
        if let Some(value) = value {
            let min = selection["min"].as_f64().unwrap_or(value);
            if !min.is_finite() {
                unsupported.push(modifier.text.clone());
                continue;
            }
            filter["value"] = json!({"min": min});
        }
        filters.push(filter);
    }
    filters.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
    filters.dedup_by(|left, right| left["id"] == right["id"]);
    (filters, unsupported)
}

fn search_payload(item: &ParsedItem, filters: Vec<Value>, item_level: Option<u32>) -> Value {
    let mut query = json!({
        "status": {"option": "securable"},
        "type": item.base_type,
        "stats": [{"type": "and", "filters": filters}],
    });
    if item.rarity.eq_ignore_ascii_case("unique") {
        query["name"] = json!(item.name);
    }
    if is_uncut_gem(&item.class) {
        return json!({"query": query, "sort": {"price": "asc"}});
    }
    if item.rarity == "Gem" {
        query["filters"]["misc_filters"]["filters"]["corrupted"] =
            json!({"option": item.corrupted.to_string()});
        return json!({"query": query, "sort": {"price": "asc"}});
    }
    query["filters"]["type_filters"]["filters"]["rarity"] =
        json!({"option": item.rarity.to_ascii_lowercase()});
    for (key, state) in [
        ("corrupted", item.corrupted),
        ("mirrored", item.mirrored),
        ("sanctified", item.sanctified),
        ("identified", !item.unidentified),
    ] {
        query["filters"]["misc_filters"]["filters"][key] = json!({"option": state.to_string()});
    }
    if let Some(level) = item_level {
        query["filters"]["type_filters"]["filters"]["ilvl"] = json!({"min": level});
    }
    json!({"query": query, "sort": {"price": "asc"}})
}

fn standard_unique_base(item: &ParsedItem) -> Option<&str> {
    (item.rarity == "Unique")
        .then(|| item.base_type.strip_prefix("Runemastered "))
        .flatten()
}

fn selected_item_level(selected: &[Value]) -> io::Result<Option<u32>> {
    selected
        .iter()
        .find(|selection| selection["property"] == "itemLevel")
        .map(|selection| {
            selection["min"]
                .as_u64()
                .and_then(|level| u32::try_from(level).ok())
                .filter(|level| *level > 0)
                .ok_or_else(|| io::Error::other("Enter a valid minimum item level."))
        })
        .transpose()
}

fn comparable_category(class: &str) -> Option<&'static str> {
    Some(match class {
        "Body Armours" => "armour.chest",
        "Boots" => "armour.boots",
        "Gloves" => "armour.gloves",
        "Helmets" => "armour.helmet",
        "Quivers" => "armour.quiver",
        "Shields" => "armour.shield",
        "Tower Shields" => "armour.towershield",
        "Targes" => "armour.targe",
        "Crest Shields" => "armour.crestshield",
        "Foci" => "armour.focus",
        "Bucklers" => "armour.buckler",
        "Rings" => "accessory.ring",
        "Amulets" => "accessory.amulet",
        "Belts" => "accessory.belt",
        "Bows" => "weapon.bow",
        "Crossbows" => "weapon.crossbow",
        "Daggers" => "weapon.dagger",
        "One Hand Axes" => "weapon.oneaxe",
        "One Hand Maces" => "weapon.onemace",
        "Spears" => "weapon.spear",
        "Flails" => "weapon.flail",
        "Two Hand Axes" => "weapon.twoaxe",
        "Two Hand Maces" => "weapon.twomace",
        "Quarterstaves" => "weapon.warstaff",
        "Talismans" => "weapon.talisman",
        "Staves" => "weapon.staff",
        "Sceptres" => "weapon.sceptre",
        "Wands" => "weapon.wand",
        _ => return None,
    })
}

fn build_payload(
    item: &ParsedItem,
    selected: &[Value],
    definitions: &[StatDefinition],
    totals: &[PseudoStat],
    broader: bool,
) -> io::Result<Value> {
    let (mut filters, unsupported) = query_filters(item, selected, definitions);
    if !unsupported.is_empty() {
        return Err(io::Error::other(format!(
            "Trade could not match {} selected modifier(s). Uncheck them and try again.",
            unsupported.len()
        )));
    }
    for selection in selected
        .iter()
        .filter(|selection| selection.get("pseudo").is_some())
    {
        let total = totals
            .iter()
            .find(|total| selection["pseudo"] == total.key)
            .ok_or_else(|| io::Error::other("This total is unavailable as a trade filter."))?;
        let min = selection["min"].as_f64().unwrap_or_else(|| total.minimum);
        filters.push(json!({"id": total.key, "disabled": false, "value": {"min": min}}));
    }
    filters.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    filters.dedup_by(|a, b| a["id"] == b["id"]);
    let weapon_filter_selected = selected.iter().any(|filter| {
        matches!(
            filter["property"].as_str(),
            Some("attackSpeed" | "criticalChance" | "physicalDps" | "elementalDps" | "totalDps")
        )
    }) || filters
        .iter()
        .any(|filter| filter["id"] == EXPLICIT_ATTACK_SPEED);
    let mut payload = search_payload(item, filters, selected_item_level(selected)?);
    for selection in selected {
        let Some(key) = selection["property"].as_str() else {
            continue;
        };
        let (group, field) = match key {
            "itemLevel" => continue,
            "standardBase" => {
                let base = standard_unique_base(item).ok_or_else(|| {
                    io::Error::other("This item has no standard base to compare.")
                })?;
                payload["query"]["type"] = json!(base);
                continue;
            }
            "armour" => ("equipment_filters", "ar"),
            "evasion" => ("equipment_filters", "ev"),
            "energyShield" => ("equipment_filters", "es"),
            "ward" => ("equipment_filters", "ward"),
            "block" => ("equipment_filters", "block"),
            "attackSpeed" => ("equipment_filters", "aps"),
            "criticalChance" => ("equipment_filters", "crit"),
            "physicalDps" => ("equipment_filters", "pdps"),
            "elementalDps" => ("equipment_filters", "edps"),
            "totalDps" => ("equipment_filters", "dps"),
            "sockets" => ("equipment_filters", "rune_sockets"),
            "quality" => ("type_filters", "quality"),
            "gemLevel" => ("misc_filters", "gem_level"),
            "gemSockets" => ("misc_filters", "gem_sockets"),
            "mapTier" => ("map_filters", "map_tier"),
            "mapPackSize" => ("map_filters", "map_packsize"),
            "mapItemRarity" => ("map_filters", "map_iir"),
            "mapMagicMonsters" => ("map_filters", "map_magic_monsters"),
            "mapRareMonsters" => ("map_filters", "map_rare_monsters"),
            "mapRevives" => ("map_filters", "map_revives"),
            "mapDropChance" => ("map_filters", "map_bonus"),
            _ => return Err(io::Error::other("Unknown item property.")),
        };
        let min = selection["min"]
            .as_f64()
            .filter(|min| *min >= 0.)
            .ok_or_else(|| io::Error::other("Enter a valid property minimum."))?;
        payload["query"]["filters"][group]["filters"][field] = json!({"min":min});
    }
    let category = match item.class.as_str() {
        "One Hand Swords" if weapon_filter_selected => Some("weapon.onesword"),
        "Two Hand Swords" if weapon_filter_selected => Some("weapon.twosword"),
        "Waystones"
            if selected
                .iter()
                .any(|filter| filter["property"] == "mapTier") =>
        {
            Some("map.waystone")
        }
        _ => comparable_category(&item.class),
    };
    if item.rarity == "Rare"
        && (!selected.is_empty() || broader)
        && let Some(category) = category
    {
        let query = payload["query"].as_object_mut().unwrap();
        query.remove("type");
        payload["query"]["filters"]["type_filters"]["filters"]["category"] =
            json!({"option": category});
    }
    Ok(payload)
}

fn client() -> io::Result<&'static reqwest::blocking::Client> {
    static CLIENT: OnceLock<Result<reqwest::blocking::Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .user_agent("CompanionIO (https://github.com/DavidXIVII/perfectLayer)")
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(|error| io::Error::other(error.clone()))
}

#[derive(Debug)]
struct TradeWait(u64);

impl std::fmt::Display for TradeWait {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "Trade searches paused. Try again in {}s.",
            self.0.div_ceil(1000)
        )
    }
}

impl std::error::Error for TradeWait {}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn rules_pause(headers: &reqwest::header::HeaderMap) -> u64 {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
    };
    let triples = |value: &str| -> Vec<[u64; 3]> {
        value
            .split(',')
            .filter_map(|part| {
                let mut fields = part.trim().split(':').map(str::parse::<u64>);
                Some([
                    fields.next()?.ok()?,
                    fields.next()?.ok()?,
                    fields.next()?.ok()?,
                ])
            })
            .collect()
    };
    let mut pause = 0;
    for rule in header("x-rate-limit-rules")
        .split(',')
        .map(str::trim)
        .filter(|rule| !rule.is_empty())
    {
        let base = format!("x-rate-limit-{rule}");
        let limits = triples(header(&base));
        for [count, window, restricted] in triples(header(&format!("{base}-state"))) {
            pause = pause.max(restricted);
            for &[maximum, period, _] in &limits {
                let budget = if maximum >= 3 { maximum - 1 } else { maximum };
                if window == period && count >= budget {
                    pause = pause.max(period);
                }
            }
        }
    }
    pause
}

struct TradeSession {
    path: std::path::PathBuf,
    state: Value,
    _lock: std::fs::File,
}

impl TradeSession {
    fn open(prices: &Path) -> io::Result<Self> {
        let path = prices.with_extension("trade-session.json");
        let lock = crate::storage::lock(&path).map_err(|_| {
            io::Error::other("Another item search is in progress. Try again shortly.")
        })?;
        let mut state = crate::storage::read_json(&path)?;
        if !state.is_object() {
            state = json!({"cache": {}, "policy": {}, "routes": {}});
        }
        if let Some(cache) = state["cache"].as_object_mut() {
            cache.retain(|_, entry| {
                entry[0]
                    .as_u64()
                    .is_some_and(|at| now_ms().saturating_sub(at) < CACHE_TTL.as_millis() as u64)
            });
        }
        Ok(Self {
            path,
            state,
            _lock: lock,
        })
    }

    fn save(&self) -> io::Result<()> {
        crate::storage::write_json(&self.path, &self.state)
    }

    fn cached(&self, key: &str) -> Option<Value> {
        self.state["cache"][key].get(1).cloned()
    }

    fn remember(&mut self, key: &str, value: &Value) -> io::Result<()> {
        let cache = self.state["cache"]
            .as_object_mut()
            .ok_or_else(|| io::Error::other("Invalid trade cache."))?;
        if cache.len() >= 128
            && let Some(oldest) = cache
                .iter()
                .min_by_key(|(_, value)| value[0].as_u64())
                .map(|(key, _)| key.clone())
        {
            cache.remove(&oldest);
        }
        cache.insert(key.to_owned(), json!([now_ms(), value]));
        self.save()
    }

    fn request(
        &mut self,
        route: &str,
        request: reqwest::blocking::RequestBuilder,
    ) -> io::Result<Value> {
        let policy = self.state["routes"][route].as_str().unwrap_or(route);
        let until = self.state["blockedUntil"]
            .as_u64()
            .unwrap_or(0)
            .max(self.state["policy"][policy].as_u64().unwrap_or(0))
            .max(self.state["policy"][route].as_u64().unwrap_or(0));
        let wait = until.saturating_sub(now_ms());
        if wait > 0 {
            return Err(io::Error::other(TradeWait(wait)));
        }
        let response = request
            .timeout(Duration::from_secs(12))
            .send()
            .map_err(|error| {
                io::Error::other(format!("Could not reach the trade service: {error}"))
            })?;
        let headers = response.headers();
        let policy = headers
            .get("x-rate-limit-policy")
            .and_then(|value| value.to_str().ok())
            .unwrap_or(route);
        let seconds = rules_pause(headers);
        self.state["routes"][route] = json!(policy);
        self.state["policy"][policy] = json!(now_ms().saturating_add(seconds.saturating_mul(1000)));
        // Leave at least two seconds between uncached searches even if headers are absent.
        if route == "search" && policy != route {
            self.state["policy"][route] = json!(now_ms() + 2000);
        } else if route == "search" && seconds < 2 {
            self.state["policy"][route] = json!(now_ms() + 2000);
        }
        if response.status().as_u16() == 429 {
            let retry = headers
                .get("retry-after")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(60);
            let wait = retry.max(seconds).max(1).saturating_mul(1000);
            self.state["blockedUntil"] = json!(now_ms().saturating_add(wait));
            self.save()?;
            return Err(io::Error::other(TradeWait(wait)));
        }
        if response.status().is_client_error() {
            self.state["policy"][route] =
                json!(now_ms().saturating_add(seconds.max(5).saturating_mul(1000)));
        }
        self.save()?;
        let response = response
            .error_for_status()
            .map_err(|error| io::Error::other(format!("Trade request failed: {error}")))?;
        let mut bytes = Vec::new();
        response
            .take(MAX_RESPONSE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(io::Error::other("Trade response exceeded the size limit."));
        }
        serde_json::from_slice(&bytes).map_err(io::Error::other)
    }
}

fn request_search(trade: &mut TradeSession, league: &str, payload: &Value) -> io::Result<Value> {
    let mut url =
        reqwest::Url::parse(&format!("{TRADE_API}/search/poe2/")).map_err(io::Error::other)?;
    url.path_segments_mut()
        .map_err(|_| io::Error::other("Invalid trade search URL."))?
        .pop_if_empty()
        .push(league);
    let response = trade.request(
        "search",
        client()?
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(payload)?),
    )?;
    let ids = response["result"]
        .as_array()
        .ok_or_else(|| io::Error::other("Trade search returned no result list."))?;
    Ok(
        json!({"id": response["id"], "total": response["total"], "result": ids.iter().take(10).collect::<Vec<_>>()}),
    )
}

fn request_listings(trade: &mut TradeSession, search: &Value) -> io::Result<Value> {
    let id = search["id"]
        .as_str()
        .ok_or_else(|| io::Error::other("Trade search returned no identifier."))?;
    let ids: Vec<_> = search["result"]
        .as_array()
        .into_iter()
        .flatten()
        .take(10)
        .filter_map(Value::as_str)
        .collect();
    if ids.is_empty() {
        return Ok(json!({"result": []}));
    }
    let mut url = reqwest::Url::parse(&format!("{TRADE_API}/fetch/")).map_err(io::Error::other)?;
    url.path_segments_mut()
        .map_err(|_| io::Error::other("Invalid trade listing URL."))?
        .pop_if_empty()
        .push(&ids.join(","));
    url.query_pairs_mut().append_pair("query", id);
    trade.request("fetch", client()?.get(url))
}

fn currency_core(prices: &Path, league: &str) -> io::Result<Value> {
    let feed = market::cached_feed(
        &market::cache_path(prices, league, "Currency", false),
        league,
    )
    .or_else(|| market::cached_feed(&prices.with_extension("json"), league))
    .ok_or_else(|| io::Error::other("Cached currency conversion rates are unavailable."))?;
    Ok(with_exchange_rates(&feed))
}

fn with_exchange_rates(feed: &Value) -> Value {
    let mut core = feed["core"].clone();
    let Some(rates) = core["rates"].as_object_mut() else {
        return core;
    };
    for line in feed["lines"].as_array().into_iter().flatten() {
        if let (Some(id), Some(value)) =
            (line["id"].as_str(), market::positive(&line["primaryValue"]))
        {
            let rate = value.recip();
            if rate.is_finite() {
                rates.entry(id.to_owned()).or_insert_with(|| json!(rate));
            }
        }
    }
    core
}

fn amount_in_primary(amount: f64, currency: &str, core: &Value) -> Option<f64> {
    let rate = market::rate(core, currency)?;
    (rate.is_finite() && rate > 0.0)
        .then_some(amount / rate)
        .filter(|amount| amount.is_finite() && *amount > 0.0)
}

fn price_labels(value: f64, core: &Value) -> Value {
    Value::Object(
        market::CURRENCIES
            .into_iter()
            .filter_map(|currency| {
                market::format_price_in_currency(value, currency, core)
                    .map(|label| (currency.to_owned(), json!(label)))
            })
            .collect(),
    )
}

fn trade_link(league: &str, payload: &Value) -> io::Result<String> {
    let mut url = reqwest::Url::parse("https://www.pathofexile.com/trade2/search/poe2/")
        .map_err(io::Error::other)?;
    url.path_segments_mut()
        .map_err(|_| io::Error::other("Invalid trade link."))?
        .pop_if_empty()
        .push(league);
    url.query_pairs_mut()
        .append_pair("q", &serde_json::to_string(payload)?);
    Ok(url.into())
}

pub fn same_hover(start: (i32, i32), current: Option<(i32, i32)>) -> bool {
    current.is_some_and(|(x, y)| x.abs_diff(start.0) <= 8 && y.abs_diff(start.1) <= 8)
}

pub fn capture_item_text(
    game: (usize, crate::game_window::ClientRect),
    cursor: (i32, i32),
) -> io::Result<String> {
    use crate::overlay_marker::OverlayMarker;
    use windows_sys::Win32::{
        System::DataExchange::{GetClipboardOwner, GetClipboardSequenceNumber},
        UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_C,
            VK_CONTROL,
        },
    };
    let target_is_current = || {
        crate::game_window::active_poe2_window() == Some(game)
            && same_hover(cursor, OverlayMarker::cursor_position())
    };
    let deadline = Instant::now() + Duration::from_millis(1500);
    while [0x12, 0x10, b'C'].into_iter().any(OverlayMarker::key_down) {
        if Instant::now() >= deadline || !target_is_current() {
            return Err(io::Error::other(
                "Release the shortcut while hovering the item.",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let previous = crate::item_clipboard::ClipboardBackup::capture()?;
    let before = previous.sequence;
    if !target_is_current() || unsafe { GetClipboardSequenceNumber() } != before {
        return Err(io::Error::other(
            "Item or clipboard changed. Hover the item and try again.",
        ));
    }
    let control_held = OverlayMarker::key_down(0x11);
    let keys = [
        (VK_CONTROL, 0),
        (VK_C, 0),
        (VK_C, KEYEVENTF_KEYUP),
        (VK_CONTROL, KEYEVENTF_KEYUP),
    ]
    .map(|(key, flags)| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    });
    // Keep a physically held Ctrl key down so the game's input follows the player's keys.
    let keys = if control_held { &keys[1..3] } else { &keys[..] };
    if unsafe { SendInput(keys.len() as u32, keys.as_ptr(), size_of::<INPUT>() as i32) }
        != keys.len() as u32
    {
        return Err(io::Error::other(
            "Could not send Ctrl+C to Path of Exile 2.",
        ));
    }
    let deadline = Instant::now() + Duration::from_millis(1200);
    let owner = crate::game_window::window_process_id(game.0);
    let mut clipboard_changed = false;
    loop {
        let sequence = unsafe { GetClipboardSequenceNumber() };
        clipboard_changed |= sequence != before;
        if sequence != before
            && let Ok(Some(text)) = crate::item_clipboard::read_text()
            && unsafe { GetClipboardSequenceNumber() } == sequence
        {
            let parsed = parse_item(&text);
            let from_game = owner != 0
                && crate::game_window::window_process_id(unsafe { GetClipboardOwner() } as usize)
                    == owner;
            if from_game || (parsed.is_ok() && target_is_current()) {
                previous.restore(sequence)?;
                if target_is_current() {
                    parsed.map_err(io::Error::other)?;
                    return Ok(text);
                }
                return Err(io::Error::other(
                    "Hover or game focus changed during the copy.",
                ));
            }
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Err(io::Error::other(if clipboard_changed {
        "The clipboard changed but no English PoE 2 item was copied."
    } else {
        "PoE 2 did not update the clipboard after Ctrl+C. Hover an item and try again."
    }))
}

pub fn trade_search(
    prices: &Path,
    item_text: &str,
    selected: Option<&[Value]>,
) -> io::Result<Value> {
    let result = search_item(prices, item_text, selected);
    if let Err(error) = &result
        && let Some(wait) = error
            .get_ref()
            .and_then(|error| error.downcast_ref::<TradeWait>())
    {
        return Ok(json!({"status": "rate-limited", "retryAfter": wait.0.div_ceil(1000)}));
    }
    result
}

fn snapshot_quote<'a>(snapshot: &'a str, name: &str) -> Option<&'a str> {
    crate::quote_fields(snapshot, name)
        .split('\t')
        .next()
        .filter(|quote| !quote.is_empty())
}

fn search_item(prices: &Path, text: &str, selected: Option<&[Value]>) -> io::Result<Value> {
    let mut item = parse_item(text).map_err(io::Error::other)?;
    let snapshot = std::fs::read_to_string(prices)?;
    let selection = market::selection(&snapshot);
    if selected.is_none()
        && let Some(quote) = snapshot_quote(&snapshot, &item.name)
    {
        return Ok(json!({"status": "stack", "summary": {"average": quote}}));
    }
    if !supports_market_search(&item) {
        return Err(io::Error::other(
            "Use Ctrl+Z for known stackable items, or Ctrl+Q for their cached price.",
        ));
    }
    if selection.league.is_empty() {
        return Err(io::Error::other(
            "Select a league in Settings before checking item prices.",
        ));
    }
    let quick = selected.is_none();
    let mut trade = TradeSession::open(prices)?;
    resolve_base_type(&mut item, &mut trade)?;
    let quick_needs_catalog = (matches!(item.rarity.as_str(), "Magic" | "Rare")
        && item.class != "Waystones")
        || (item.rarity == "Unique"
            && (unique_accessory(&item) || defence_property(&item).is_none()));
    let definitions = if quick && quick_needs_catalog && !item.modifiers.is_empty()
        || selected.is_some_and(|filters| {
            filters
                .iter()
                .any(|filter| filter.get("index").is_some() || filter.get("pseudo").is_some())
        }) {
        stat_catalog(&mut trade)?
    } else {
        Vec::new()
    };
    let totals = pseudo_totals(&item, &definitions);
    let defaults = quick_selections(&item, &matched_modifiers(&item, &definitions), &totals);
    let selected = selected.unwrap_or(&defaults);
    let mut payload = build_payload(&item, selected, &definitions, &totals, false)?;
    let (mut sample, mut cached) = listing_sample(&mut trade, &selection.league, &payload)?;
    let mut broader = false;
    let standard_base = if selected
        .iter()
        .any(|filter| filter["property"] == "standardBase")
    {
        standard_unique_base(&item)
    } else {
        None
    };
    let keep_unique_rolls = item.rarity == "Unique"
        && selected
            .iter()
            .any(|filter| filter.get("index").is_some() || filter.get("pseudo").is_some());
    if quick
        && cached
        && !keep_unique_rolls
        && item.rarity != "Gem"
        && item.class != "Waystones"
        && !selected.is_empty()
        && sample["listings"].as_array().is_some_and(Vec::is_empty)
    {
        let relaxed = selected
            .iter()
            .take(2)
            .map(|entry| {
                let mut entry = entry.clone();
                if let Some(min) = entry["min"].as_f64() {
                    entry["min"] = json!(if entry["property"] == "attackSpeed" {
                        attack_speed_minimum(min)
                    } else {
                        suggested_minimum(min)
                    });
                }
                entry
            })
            .collect::<Vec<_>>();
        let fallback = build_payload(&item, &relaxed, &definitions, &totals, true)?;
        if fallback != payload {
            match listing_sample(&mut trade, &selection.league, &fallback) {
                Ok(result) => {
                    (sample, cached) = result;
                    payload = fallback;
                    broader = true;
                }
                Err(error) if error.get_ref().is_some_and(|cause| cause.is::<TradeWait>()) => {}
                Err(error) => return Err(error),
            }
        }
    }

    let core = currency_core(prices, &selection.league).unwrap_or_default();
    let mut listings = Vec::new();
    let mut comparable = Vec::new();
    for row in sample["listings"].as_array().into_iter().flatten().take(10) {
        let listing = &row["listing"];
        let price = &listing["price"];
        let (Some(amount), Some(currency)) = (
            market::positive(&price["amount"]),
            price["currency"].as_str(),
        ) else {
            continue;
        };
        let value = amount_in_primary(amount, currency, &core);
        if let Some(value) = value {
            comparable.push(value);
        }
        let labels = value.map(|value| price_labels(value, &core));
        listings.push(json!({
            "amount": amount, "currency": currency, "prices": labels,
            "seller": listing["account"]["name"], "listed": listing["indexed"],
        }));
    }
    let summary = if !comparable.is_empty() {
        let count = comparable.len();
        let average = comparable
            .iter()
            .map(|value| value / count as f64)
            .sum::<f64>();
        let labels = price_labels(average, &core);
        let display = labels[&selection.currency].as_str().or_else(|| {
            market::CURRENCIES
                .iter()
                .find_map(|unit| labels[*unit].as_str())
        });
        display
            .map(|label| json!({"average": label, "prices": labels, "count": count}))
            .or_else(|| same_currency_summary(&listings))
    } else {
        same_currency_summary(&listings)
    };
    Ok(json!({
        "status": if listings.is_empty() { "no-listings" } else { "ready" },
        "summary": summary, "listings": listings, "cached": cached, "unsupportedModifiers": [], "broader": broader,
        "baseOnly": quick && selected.is_empty() && item.rarity == "Rare" && !item.unidentified,
        "matched": sample["search"]["total"], "standardBase": standard_base,
        "tradeUrl": trade_link(&selection.league, &payload)?,
    }))
}

fn resolve_base_type(item: &mut ParsedItem, trade: &mut TradeSession) -> io::Result<()> {
    if item.rarity == "Magic" && !item.unidentified {
        let catalog = trade_catalog(trade, "items")?;
        item.base_type = magic_base(&item.base_type, &catalog)
            .ok_or_else(|| io::Error::other("Could not match the item's base type."))?
            .to_owned();
    }
    Ok(())
}

pub fn selected_trade_url(prices: &Path, text: &str, selected: &[Value]) -> io::Result<String> {
    let mut item = parse_item(text).map_err(io::Error::other)?;
    if !supports_market_search(&item) {
        return Err(io::Error::other(
            "Trade listings are unavailable for this item.",
        ));
    }
    let league = market::selection(&std::fs::read_to_string(prices)?).league;
    if league.is_empty() {
        return Err(io::Error::other(
            "Select a league in Settings before opening Trade.",
        ));
    }
    let mut trade = TradeSession::open(prices)?;
    resolve_base_type(&mut item, &mut trade)?;
    let definitions = if selected
        .iter()
        .any(|filter| filter.get("index").is_some() || filter.get("pseudo").is_some())
    {
        stat_catalog(&mut trade)?
    } else {
        Vec::new()
    };
    let totals = pseudo_totals(&item, &definitions);
    trade_link(
        &league,
        &build_payload(&item, selected, &definitions, &totals, false)?,
    )
}

fn listing_sample(
    trade: &mut TradeSession,
    league: &str,
    payload: &Value,
) -> io::Result<(Value, bool)> {
    let key = market::digest(&format!("{}\t{payload}", league), 16);
    let listing_key = format!("{key}-listings");
    let saved = trade.cached(&listing_key);
    let cached = saved.is_some();
    let sample = if let Some(saved) = saved {
        saved
    } else {
        let search = if let Some(search) = trade.cached(&key) {
            search
        } else {
            let search = request_search(trade, league, payload)?;
            trade.remember(&key, &search)?;
            search
        };
        let listings = request_listings(trade, &search)?;
        if !listings["result"].is_array() {
            return Err(io::Error::other("Trade service returned no listing data."));
        }
        let observations = listings["result"]
            .as_array()
            .unwrap()
            .iter()
            .take(10)
            .map(|row| {
                let listing = &row["listing"];
                json!({"listing": {
                    "price": listing["price"],
                    "indexed": listing["indexed"],
                    "account": { "name": listing["account"]["name"] },
                }})
            })
            .collect::<Vec<_>>();
        let sample = json!({"search": {"id": search["id"], "total": search["total"]}, "listings": observations});
        trade.remember(&listing_key, &sample)?;
        sample
    };
    Ok((sample, cached))
}

fn same_currency_summary(listings: &[Value]) -> Option<Value> {
    let currency = listings.first()?["currency"].as_str()?;
    let count = listings.len();
    let average = listings.iter().try_fold(0.0, |sum, listing| {
        (listing["currency"] == currency)
            .then_some(sum + listing["amount"].as_f64()? / count as f64)
    })?;
    let core = json!({"primary": currency});
    let label = if market::CURRENCIES.contains(&currency) {
        market::format_price(average, currency, &core)
    } else {
        format!("{average:.2} {currency}")
    };
    Some(json!({"average": label, "count": count}))
}

fn suggested_minimum(value: f64) -> f64 {
    (value - value.abs() * 0.1).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_check_replays_each_listing_family_without_network() {
        let directory = tempfile::tempdir().unwrap();
        let prices = directory.path().join("prices.tsv");
        let league = "Test League";
        std::fs::write(&prices, format!("{league}\tchaos\nGreater Essence of Electricity\t2c\t40\t2\t0.1\nOmen of Whittling\t4c\t80\t4\t0.2\nDivine Orb\t20c\t400\t20\t1\n")).unwrap();
        crate::storage::write_json(
            &prices.with_extension("json"),
            &json!({"league": league, "overview": {"lines": [], "core": {"primary": "divine", "rates": {"chaos":20., "exalted":400.}}}}),
        ).unwrap();
        crate::storage::write_json(
            &prices.with_extension("trade-session.items.json"),
            &json!({"result":[{"entries":[{"type":"Temple Maul"}]}]}),
        )
        .unwrap();
        let cases = [
            (
                "Item Class: Boots\nRarity: Rare\nDoom Pace\nIron Greaves\n--------\nArmour: 490\n",
                "/query/filters/type_filters/filters/category/option",
                json!("armour.boots"),
            ),
            (
                "Item Class: Helmets\nRarity: Normal\nSuperior Divine Crown\n--------\nQuality: +10%\nArmour: 490\n",
                "/query/type",
                json!("Divine Crown"),
            ),
            (
                "Item Class: Bows\nRarity: Rare\nDoom Flight\nIron Bow\n--------\nPhysical Damage: 100-200\nAttacks per Second: 2.00\n",
                "/query/filters/type_filters/filters/category/option",
                json!("weapon.bow"),
            ),
            (
                "Item Class: Two Hand Maces\nRarity: Magic\nHeavy Temple Maul of the Brute\n--------\nAttacks per Second: 1.1\n",
                "/query/type",
                json!("Temple Maul"),
            ),
            (
                "Item Class: Amulets\nRarity: Unique\nTest Pendant\nAmber Amulet\n--------\nItem Level: 61\n",
                "/query/name",
                json!("Test Pendant"),
            ),
            (
                "Item Class: Waystones\nRarity: Rare\nDoom Path\nWaystone (Tier 15)\n--------\nPack Size: +25% (augmented)\nRevives Available: 0\nWaystone Drop Chance: +80% (augmented)\n",
                "/query/filters/map_filters/filters/map_tier/min",
                json!(15.),
            ),
            (
                "Rarity: Gem\nSpark\n--------\nLevel: 19\nQuality: +11% (augmented)\n--------\nSockets: G G G G\n",
                "/query/filters/misc_filters/filters/gem_sockets/min",
                json!(4.),
            ),
            (
                "Item Class: Uncut Spirit Gems\nRarity: Currency\nUncut Spirit Gem (Level 19)\n--------\nRight Click to engrave the gem.\n",
                "/query/type",
                json!("Uncut Spirit Gem (Level 19)"),
            ),
            (
                "Item Class: Tablet\nRarity: Rare\nDoom Map\nPrecursor Tablet\n--------\nItem Level: 81\n",
                "/query/type",
                json!("Precursor Tablet"),
            ),
            (
                "Item Class: Jewels\nRarity: Rare\nDoom Stone\nRuby\n--------\nItem Level: 81\n",
                "/query/type",
                json!("Ruby"),
            ),
        ];
        for (text, field, expected) in cases {
            let mut item = parse_item(text).unwrap();
            let mut trade = TradeSession::open(&prices).unwrap();
            trade.state["blockedUntil"] = json!(now_ms() + 60_000);
            resolve_base_type(&mut item, &mut trade).unwrap();
            let selection = quick_selections(&item, &[], &[]);
            let payload = build_payload(&item, &selection, &[], &[], false).unwrap();
            assert_eq!(payload.pointer(field), Some(&expected), "{}", item.name);
            if item.rarity == "Gem" {
                assert_eq!(
                    payload["query"]["filters"]["misc_filters"]["filters"]["gem_level"]["min"],
                    19.
                );
                assert!(payload["query"]["filters"].get("type_filters").is_none());
            }
            let key = market::digest(&format!("{league}\t{payload}"), 16);
            trade
                .remember(
                    &format!("{key}-listings"),
                    &json!({
                        "search": {"total":2},
                        "listings": [
                            {"listing":{"price":{"amount":2.,"currency":"divine"}}},
                            {"listing":{"price":{"amount":40.,"currency":"chaos"}}}
                        ]
                    }),
                )
                .unwrap();
            drop(trade);
            let result = trade_search(&prices, text, None).unwrap();
            assert_eq!(result["status"], "ready", "{}", item.name);
            assert_eq!(result["summary"]["average"], "40c", "{}", item.name);
            assert_eq!(result["cached"], true);
            let advanced = trade_search(&prices, text, Some(&selection)).unwrap();
            assert_eq!(advanced["summary"], result["summary"]);
            let url = selected_trade_url(&prices, text, &selection).unwrap();
            assert_eq!(result["tradeUrl"], url);
        }
        for (class, name, expected) in [
            ("Stackable Currency", "Greater Essence of Electricity", "2c"),
            ("Stackable Currency", "Omen of Whittling", "4c"),
            ("Stackable Currency", "Divine Orb", "20c"),
        ] {
            let copied = format!(
                "Item Class: {class}\nRarity: Currency\n{name}\n--------\nStack Size: 1/10"
            );
            let result = trade_search(&prices, &copied, None).unwrap();
            assert_eq!(result["status"], "stack");
            assert_eq!(result["summary"]["average"], expected);
            let view = load_item_filters(&prices, &copied).unwrap();
            assert_eq!(view["marketSearch"], false);
            assert_eq!(view["cachedQuote"], expected);
        }
    }

    const RARE_ITEM: &str = "Item Class: Rings\r\nRarity: Rare\r\nDoom Coil\r\nAmethyst Ring\r\n--------\r\nItem Level: 80\r\n--------\r\n+47 to maximum Life\r\n+28% to Fire Resistance\r\n--------\r\nRequires Level 65\r\n";

    #[test]
    fn blood_price_defaults_to_armour_and_keeps_the_rolls_available() {
        let item = parse_item(
            r#"Item Class: Helmets
Rarity: Unique
Blood Price
Runemastered Fierce Greathelm
--------
Quality: +20% (augmented)
Armour: 774 (augmented)
Runic Ward: 29 (augmented)
--------
Requires: Level 55, 78 Str
--------
Sockets: S
--------
Item Level: 81
--------
+75 to maximum Life (rune)
--------
{ Unique Modifier — Armour }
93(80-100)% increased Armour
{ Unique Modifier — Life }
+190(180-220) to maximum Life
{ Unique Modifier — Life, Damage }
Attacks gain added Physical damage equal to 17(15-20)% of their Life Cost
{ Unique Modifier }
Enemies in your Presence have at least 10% of Life Reserved
{ Unique Modifier — Life, Mana }
Blood Magic — Unscalable Value
{ Unique Modifier }
Extra blood — Unscalable Value
--------
"All of life's maladies can be mastered. What is
mastered can be utilised. Blood fever is no exception."
- Toromai of the Rongokurai Tribe
--------
Corrupted
"#,
        )
        .unwrap();
        let definitions = [
            ("explicit.stat_2866361420", "#% increased Armour"),
            ("explicit.stat_3299347043", "# to maximum Life"),
            (
                "explicit.stat_755071031",
                "Attacks gain added Physical damage equal to #% of their Life Cost",
            ),
        ]
        .map(|(id, text)| StatDefinition {
            id: id.into(),
            text: text.into(),
        });
        let matched = matched_modifiers(&item, &definitions);
        let checked = quick_selections(&item, &matched, &[]);
        assert_eq!(checked, [json!({"property": "armour", "min": 696.})]);
        let payload = build_payload(&item, &checked, &definitions, &[], false).unwrap();
        let query = &payload["query"];
        assert_eq!(query["name"], "Blood Price");
        assert_eq!(query["type"], "Runemastered Fierce Greathelm");
        assert_eq!(standard_unique_base(&item), Some("Fierce Greathelm"));
        assert_eq!(
            query["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "true"
        );
        assert_eq!(
            query["filters"]["equipment_filters"]["filters"]["ar"]["min"],
            696.
        );
        assert_eq!(query["stats"][0]["filters"], json!([]));
        let manual = [1, 2, 3].map(|index| {
            let value = matched[index].unwrap().1.unwrap();
            let min = unique_roll_minimum(&item.modifiers[index], value).unwrap();
            json!({"index": index, "min": min})
        });
        let rolled = build_payload(&item, &manual, &definitions, &[], false).unwrap();
        assert_eq!(
            rolled["query"]["stats"][0]["filters"],
            json!([
                {"id": "explicit.stat_2866361420", "disabled": false, "value": {"min": 91.}},
                {"id": "explicit.stat_3299347043", "disabled": false, "value": {"min": 186.}},
                {"id": "explicit.stat_755071031", "disabled": false, "value": {"min": 16.}},
            ])
        );
        let mut comparison = checked;
        comparison.push(json!({"property": "standardBase"}));
        let standard = build_payload(&item, &comparison, &definitions, &[], false).unwrap();
        assert_eq!(standard["query"]["type"], "Fierce Greathelm");
        assert_eq!(standard["query"]["filters"], query["filters"]);
    }

    #[test]
    fn bereks_grip_search_compares_both_resistances_at_the_observed_roll() {
        let item = parse_item("Item Class: Rings\nRarity: Unique\nBerek's Grip\nTwo-Stone Ring\n--------\nQuality (Lightning Modifiers): +20% (augmented)\n--------\n{ Implicit Modifier — Elemental, Cold, Lightning, Resistance — 20% Increased }\n+15(12-16)% to Cold and Lightning Resistances\n--------\n{ Unique Modifier — Attribute }\n+15(10-20) to Dexterity and Intelligence\n{ Unique Modifier — Elemental, Cold, Lightning, Resistance — 20% Increased }\n+20(10-20)% to Cold and Lightning Resistances\n").unwrap();
        assert_eq!(item.modifiers.len(), 3);
        assert_eq!(
            item.modifiers[0].text,
            "+18% to Cold and Lightning Resistances (implicit)"
        );
        assert_eq!(item.modifiers[1].text, "+15 to Dexterity and Intelligence");
        assert_eq!(
            item.modifiers[2].text,
            "+24% to Cold and Lightning Resistances"
        );
        let definitions = [StatDefinition {
            id: TOTAL_ELEMENTAL_RESISTANCE.into(),
            text: "+#% total Elemental Resistance".into(),
        }];
        let totals = pseudo_totals(&item, &definitions);
        assert_eq!(totals.len(), 1);
        assert_eq!((totals[0].value, totals[0].minimum), (84., 80.));
        assert_eq!(totals[0].sources, [0, 2]);
        let selected = quick_selections(&item, &[], &totals);
        let query = build_payload(&item, &selected, &definitions, &totals, false).unwrap();
        assert_eq!(query["query"]["name"], "Berek's Grip");
        assert_eq!(query["query"]["type"], "Two-Stone Ring");
        assert_eq!(
            query["query"]["stats"][0]["filters"],
            json!([
                {"id": TOTAL_ELEMENTAL_RESISTANCE, "disabled": false, "value": {"min": 80.}}
            ])
        );
        assert_eq!(
            query["query"]["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "false"
        );
    }

    #[test]
    fn physical_sword_prefers_dps_and_sends_the_trade_minimum() {
        let item = parse_item("Item Class: Two Hand Swords\nRarity: Rare\nStorm Bite\nTest Sword\n--------\nPhysical Damage: 351-404 (augmented)\nAttacks per Second: 1.46\nCritical Hit Chance: 5.00%\n").unwrap();
        let properties = item
            .to_json(Path::new(""))
            .get("properties")
            .unwrap()
            .clone();
        assert_eq!(properties[0]["value"], 661.);
        assert_eq!(properties[0]["qualityNormalized"], true);
        assert_eq!(properties[0]["checked"], true);
        assert_eq!(properties[1]["key"], "attackSpeed");
        assert_eq!(properties[1]["checked"], false);
        let mut selected = quick_selections(&item, &[], &[]);
        assert_eq!(selected, [json!({"property": "physicalDps", "min": 595.})]);
        selected.push(json!({"property": "criticalChance", "min": 5.}));
        let query = build_payload(&item, &selected, &[], &[], false).unwrap();
        let filters = &query["query"]["filters"];
        assert_eq!(filters["equipment_filters"]["filters"]["pdps"]["min"], 595.);
        assert_eq!(filters["equipment_filters"]["filters"]["crit"]["min"], 5.);
        assert_eq!(
            filters["type_filters"]["filters"]["category"]["option"],
            "weapon.twosword"
        );
        let link = reqwest::Url::parse(&trade_link("Test League", &query).unwrap()).unwrap();
        let (_, encoded) = link.query_pairs().find(|(key, _)| key == "q").unwrap();
        assert_eq!(serde_json::from_str::<Value>(&encoded).unwrap(), query);
    }

    #[test]
    fn calculates_mixed_damage_without_reapplying_modifiers_or_quality() {
        let text = "Item Class: One Hand Swords\nRarity: Rare\nTest Sword\n--------\nQuality: +10% (augmented)\nPhysical Damage: 44-66\nFire Damage: 20-40 (fire)\nCold Damage: 10-30 (cold)\nChaos Damage: 8-12\nAttacks per Second: 2.00\n--------\nAdds 20 to 40 Fire Damage\n";
        let uncorrupted = parse_item(text).unwrap();
        let p_dps = |item: &ParsedItem| item.properties[0].value;
        assert!((p_dps(&uncorrupted) - 120.).abs() < 1e-9);
        let item = parse_item(&format!("{text}--------\nCorrupted\n")).unwrap();
        assert_eq!(p_dps(&item), 110.);
        assert!(!item.properties[0].quality_normalized);
        assert_eq!(item.properties[1].value, 100.);
        assert_eq!(item.properties[2].value, 230.);
        assert_eq!(damage_average("1,200-1,400 (fire), 20–40 (cold)"), 1330.);
        assert_eq!(item.modifiers.len(), 1);
        let mut selected = quick_selections(&item, &[], &[]);
        assert_eq!(selected, [json!({"property": "totalDps", "min": 207.})]);
        selected.push(json!({"property": "elementalDps", "min": 98.}));
        let query = build_payload(&item, &selected, &[], &[], false).unwrap();
        let equipment = &query["query"]["filters"]["equipment_filters"]["filters"];
        assert_eq!(equipment["dps"]["min"], 207.);
        assert_eq!(equipment["edps"]["min"], 98.);
    }

    #[test]
    fn sword_checks_send_fractional_attack_speed_and_keep_local_modifiers_selectable() {
        let item = parse_item("Item Class: One Hand Swords\nRarity: Rare\nStorm Bite\nTest Sword\n--------\nAttacks per Second: 1.57 (augmented)\n--------\n17(15-18)% increased Attack Speed\nAdds 20 to 30 Physical Damage\n").unwrap();
        let definitions = [
            ("explicit.stat_681332047", "#% increased Attack Speed"),
            ("explicit.physical", "Adds # to # Physical Damage"),
        ]
        .map(|(id, text)| StatDefinition {
            id: id.into(),
            text: text.into(),
        });
        let checked = quick_selections(&item, &matched_modifiers(&item, &definitions), &[]);
        assert_eq!(checked[0], json!({"property": "attackSpeed", "min": 1.41}));
        assert_eq!(checked[1]["index"], 1);
        assert_eq!(checked.len(), 2);
        let manual = [
            json!({"property": "attackSpeed", "min": 1.53}),
            json!({"index": 0, "min": 16}),
        ];
        let query = build_payload(&item, &manual, &definitions, &[], false).unwrap();
        assert!(query["query"].get("type").is_none());
        assert_eq!(
            query["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "weapon.onesword"
        );
        assert_eq!(
            query["query"]["filters"]["equipment_filters"]["filters"]["aps"]["min"],
            1.53
        );
        assert_eq!(
            query["query"]["stats"][0]["filters"][0]["value"]["min"],
            16.
        );
        let without_aps = build_payload(&item, &manual[1..], &definitions, &[], false).unwrap();
        assert!(without_aps["query"]["filters"]["equipment_filters"]["filters"]["aps"].is_null());
        assert_eq!(
            without_aps["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "weapon.onesword"
        );
        let same_base = build_payload(&item, &[], &definitions, &[], false).unwrap();
        assert_eq!(same_base["query"]["type"], "Test Sword");
        let link = reqwest::Url::parse(&trade_link("Test League", &query).unwrap()).unwrap();
        let (_, encoded) = link.query_pairs().find(|(key, _)| key == "q").unwrap();
        assert_eq!(serde_json::from_str::<Value>(&encoded).unwrap(), query);
    }

    #[test]
    fn reduced_attack_speed_matches_the_signed_trade_stat() {
        let item = parse_item("Item Class: Two Hand Maces\nRarity: Unique\nHoghunt\nFelled Greatclub\n--------\nAttacks per Second: 1.08 (augmented)\n--------\n10% reduced Attack Speed\n").unwrap();
        let definitions = [StatDefinition {
            id: "explicit.stat_681332047".into(),
            text: "#% increased Attack Speed".into(),
        }];
        assert_eq!(
            matched_modifiers(&item, &definitions),
            [Some(("explicit.stat_681332047", Some(-10.)))]
        );
        let (filters, unsupported) = query_filters(&item, &[json!({"index": 0})], &definitions);
        assert!(unsupported.is_empty());
        assert_eq!(filters[0]["value"]["min"], -10.);
        assert_eq!(
            quick_selections(&item, &[], &[]),
            [json!({"property": "attackSpeed", "min": 0.97})]
        );
    }

    #[test]
    fn life_pseudo_includes_applied_runes_and_sends_the_roll_floor() {
        let item = parse_item("Item Class: Body Armours\nRarity: Rare\nSol Suit\nAbyssal Cuirass\n--------\nArmour: 1733\n--------\n+150 to maximum Life (rune)\n--------\n+229(225-250) to maximum Life\n+17(17-20) to Strength\n+35(31-35)% to Fire Resistance\n+43(41-45)% to Lightning Resistance\n").unwrap();
        let definitions = [
            "pseudo.pseudo_total_life",
            "pseudo.pseudo_total_elemental_resistance",
            "pseudo.pseudo_total_strength",
        ]
        .map(|id| StatDefinition {
            id: id.into(),
            text: String::new(),
        });
        let totals = pseudo_totals(&item, &definitions);
        let by_key = |key| totals.iter().find(|total| total.key == key).unwrap();
        let life = by_key("pseudo.pseudo_total_life");
        assert_eq!((life.value, life.minimum), (413., 409.));
        assert_eq!(life.sources, [0, 1, 2]);
        let resistance = by_key("pseudo.pseudo_total_elemental_resistance");
        assert_eq!((resistance.value, resistance.minimum), (78., 72.));
        assert_eq!(by_key("pseudo.pseudo_total_strength").minimum, 17.);
        let quick = quick_selections(&item, &[], &totals);
        let payload = build_payload(&item, &quick, &definitions, &totals, false).unwrap();
        let filters = payload["query"]["stats"][0]["filters"].as_array().unwrap();
        assert!(filters.iter().any(|filter| {
            filter["id"] == life.key && filter["value"]["min"].as_f64() == Some(409.)
        }));
    }

    #[test]
    fn includes_armour_and_item_conditions_in_quick_search_and_keeps_advanced_properties_optional()
    {
        let text = "Item Class: Body Armours\nRarity: Unique\nTest Armour\nVaal Cuirass\n--------\nArmour: 1,680 (augmented)\nEvasion Rating: 411\n--------\nSockets: S S\n--------\nItem Level: 82\n";
        let plain = parse_item(text).unwrap();
        let quick = quick_selections(&plain, &[], &[]);
        let query = build_payload(&plain, &quick, &[], &[], false).unwrap();
        let filters = &query["query"]["filters"];
        assert_eq!(
            filters["type_filters"]["filters"]["rarity"]["option"],
            "unique"
        );
        assert_eq!(
            filters["equipment_filters"]["filters"]["ar"]["min"].as_f64(),
            Some(1512.)
        );
        for field in ["corrupted", "mirrored", "sanctified"] {
            assert_eq!(filters["misc_filters"]["filters"][field]["option"], "false");
        }
        let marked = parse_item(&format!(
            "{text}--------\nCorrupted Twice\n--------\nMirrored\n--------\nSanctified\n"
        ))
        .unwrap();
        assert!(marked.modifiers.is_empty());
        let selected = [
            json!({"property":"sockets","min":2}),
            json!({"property":"itemLevel","min":81}),
        ];
        let draft = build_payload(&marked, &selected, &[], &[], false).unwrap();
        let filters = &draft["query"]["filters"];
        for field in ["corrupted", "mirrored", "sanctified"] {
            assert_eq!(filters["misc_filters"]["filters"][field]["option"], "true");
        }
        assert_eq!(filters["type_filters"]["filters"]["ilvl"]["min"], 81);
        assert_eq!(
            filters["equipment_filters"]["filters"]["rune_sockets"]["min"].as_f64(),
            Some(2.)
        );
        assert!(filters["equipment_filters"]["filters"].get("ar").is_none());
        let link = reqwest::Url::parse(&trade_link("Test League", &draft).unwrap()).unwrap();
        let (_, encoded) = link.query_pairs().find(|(key, _)| key == "q").unwrap();
        assert_eq!(serde_json::from_str::<Value>(&encoded).unwrap(), draft);
    }

    #[test]
    fn advanced_armour_copy_builds_grouped_filters_and_roundtrips_the_trade_link() {
        let copied = "Item Class: Body Armours\nRarity: Rare\nDoom Shell\nVaal Cuirass\n--------\nArmour: 1733 (augmented)\nQuality: +20%\n--------\nRequires: Level 73, 121 Str\n--------\nSockets: S S\n--------\nItem Level: 82\n--------\n{ Implicit Modifier — Elemental }\n+12(10-15)% to Lightning Resistance\n--------\n{ Prefix Modifier \"Prime\" (Tier: 1) — Life }\n+229(225-250) to maximum Life\n{ Prefix Modifier \"Encased\" (Tier: 5) — Armour }\n+163(160-190) to Armour\n{ Suffix Modifier \"of the Lion\" (Tier: 5) — Attribute }\n+17(17-20) to Strength\n+35(31-35)% to Fire Resistance\n";
        let item = parse_item(copied).unwrap();
        assert_eq!(item.modifiers.len(), 5);
        assert_eq!(
            modifier_source(&item.modifiers[0].text),
            ("+12% to Lightning Resistance", "implicit.")
        );
        assert_eq!(item.modifiers[1].text, "+229 to maximum Life");
        assert_eq!(item.modifiers[1].value, Some(229.));
        assert!(
            item.properties
                .iter()
                .any(|p| p.key == "sockets" && p.value == 2.)
        );
        let definitions = [
            ("implicit.lightning", "#% to Lightning Resistance"),
            ("explicit.life", "# to maximum Life"),
            ("explicit.armour", "# to Armour"),
            ("explicit.strength", "# to Strength"),
            ("explicit.fire", "#% to Fire Resistance"),
            ("pseudo.pseudo_total_life", "# total maximum Life"),
            (
                "pseudo.pseudo_total_elemental_resistance",
                "#% total Elemental Resistance",
            ),
            ("pseudo.pseudo_total_strength", "# total to Strength"),
        ]
        .map(|(id, text)| StatDefinition {
            id: id.into(),
            text: text.into(),
        });
        let totals = pseudo_totals(&item, &definitions);
        assert!(totals.iter().any(|p| p.key == "pseudo.pseudo_total_life"
            && p.value == 263.
            && p.sources.len() == 2));
        assert!(
            totals
                .iter()
                .any(|p| p.key == "pseudo.pseudo_total_elemental_resistance"
                    && p.value == 47.
                    && p.sources.len() == 2)
        );
        let mut selected =
            quick_selections(&item, &matched_modifiers(&item, &definitions), &totals);
        assert_eq!(selected.len(), 3);
        selected.push(json!({"property":"sockets","min":2}));
        selected.push(json!({"index":0,"min":11}));
        let query = build_payload(&item, &selected, &definitions, &totals, false).unwrap();
        let filters = &query["query"]["filters"];
        assert_eq!(
            filters["type_filters"]["filters"]["category"]["option"],
            "armour.chest"
        );
        assert_eq!(
            filters["equipment_filters"]["filters"]["ar"]["min"].as_f64(),
            Some(1559.)
        );
        assert_eq!(
            filters["equipment_filters"]["filters"]["rune_sockets"]["min"].as_f64(),
            Some(2.)
        );
        assert_eq!(
            query["query"]["stats"][0]["filters"][0]["id"],
            "implicit.lightning"
        );
        let url = reqwest::Url::parse(&trade_link("Test League", &query).unwrap()).unwrap();
        assert_eq!(url.path(), "/trade2/search/poe2/Test%20League");
        let (_, encoded) = url.query_pairs().find(|(key, _)| key == "q").unwrap();
        let decoded: Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, query);
    }

    #[test]
    fn header_budget_accounts_for_all_rules_and_leaves_headroom() {
        use reqwest::header::{HeaderMap, HeaderValue};
        let mut headers = HeaderMap::new();
        for (name, value) in [
            ("x-rate-limit-rules", "ip, account"),
            ("x-rate-limit-ip", "6:5:15,12:60:90"),
            ("x-rate-limit-ip-state", "4:5:0,11:60:0"),
            ("x-rate-limit-account", "10:30:40"),
            ("x-rate-limit-account-state", "1:30:0"),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        assert_eq!(rules_pause(&headers), 60);
        headers.insert(
            "x-rate-limit-account-state",
            HeaderValue::from_static("10:30:75"),
        );
        assert_eq!(rules_pause(&headers), 75);
    }

    #[test]
    fn a_fetch_rate_limit_blocks_new_searches_across_processes_and_preserves_cache() {
        use std::{io::Write, net::TcpListener};
        let directory = tempfile::tempdir().unwrap();
        let prices = directory.path().join("prices.tsv");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            assert!(socket.read(&mut request).unwrap() > 0);
            socket.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 17\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        });
        let mut first = TradeSession::open(&prices).unwrap();
        assert!(TradeSession::open(&prices).is_err());
        first.remember("ring-listings", &json!([10])).unwrap();
        let error = first
            .request("fetch", client().unwrap().get(&url))
            .unwrap_err();
        assert_eq!(
            error
                .get_ref()
                .unwrap()
                .downcast_ref::<TradeWait>()
                .unwrap()
                .0,
            17000
        );
        drop(first);
        server.join().unwrap();
        let mut second = TradeSession::open(&prices).unwrap();
        assert_eq!(second.cached("ring-listings"), Some(json!([10])));
        let error = second
            .request("search", client().unwrap().post(&url))
            .unwrap_err();
        assert!(
            error
                .get_ref()
                .unwrap()
                .downcast_ref::<TradeWait>()
                .unwrap()
                .0
                > 0
        );
    }

    #[test]
    fn computes_the_arithmetic_mean_when_all_listings_use_the_same_currency() {
        let listings = [
            json!({"amount": 2.0, "currency": "divine"}),
            json!({"amount": 2.0, "currency": "divine"}),
            json!({"amount": 8.0, "currency": "divine"}),
        ];
        assert_eq!(same_currency_summary(&listings).unwrap()["average"], "4d");
    }

    #[test]
    fn parses_rare_item_header_metadata_and_modifiers() {
        let item = parse_item(RARE_ITEM).unwrap();
        assert_eq!(item.name, "Doom Coil");
        assert_eq!(item.base_type, "Amethyst Ring");
        assert_eq!(item.rarity, "Rare");
        assert_eq!(item.item_level, Some(80));
        assert_eq!(item.modifiers.len(), 2);
        assert_eq!(item.modifiers[0].value, Some(47.0));
    }

    #[test]
    fn rejects_clipboard_text_that_is_not_an_item() {
        assert!(parse_item("hello from the clipboard").is_err());
        assert!(parse_item("").is_err());
    }

    #[test]
    fn builds_unique_search_by_name_and_keeps_rare_base_searchable() {
        let unique = ParsedItem {
            name: "Test Unique".into(),
            base_type: "Gold Ring".into(),
            rarity: "Unique".into(),
            item_level: Some(70),
            corrupted: false,
            mirrored: false,
            sanctified: false,
            unidentified: false,
            class: "Rings".into(),
            properties: Vec::new(),
            modifiers: Vec::new(),
        };
        let unique_query = search_payload(&unique, Vec::new(), Some(70))["query"].clone();
        assert_eq!(unique_query["name"], "Test Unique");
        assert_eq!(unique_query["type"], "Gold Ring");
        assert_eq!(
            unique_query["filters"]["type_filters"]["filters"]["ilvl"]["min"],
            70
        );

        let mut rare = unique;
        rare.name = "Doom Coil".into();
        rare.rarity = "Rare".into();
        assert!(
            search_payload(&rare, Vec::new(), None)["query"]
                .get("name")
                .is_none()
        );
    }

    #[test]
    fn maps_single_value_trade_stats_and_reports_unavailable_modifiers() {
        let item = parse_item(RARE_ITEM).unwrap();
        let definitions = vec![
            StatDefinition {
                id: "explicit.life".into(),
                text: "# to maximum Life".into(),
            },
            StatDefinition {
                id: "explicit.fire_resistance".into(),
                text: "#% to Fire Resistance".into(),
            },
        ];
        let (filters, unsupported) = query_filters(
            &item,
            &[json!({"index":0,"min":40}), json!({"index":1,"min":20})],
            &definitions,
        );
        assert_eq!(filters.len(), 2);
        assert!(unsupported.is_empty());
        assert_eq!(filters[1]["value"]["min"].as_f64(), Some(40.0));
        assert_eq!(filters[0]["id"], "explicit.fire_resistance");
    }

    #[test]
    fn keeps_non_numeric_modifiers_selectable_and_filters_them_by_stat_id() {
        let item = ParsedItem {
            name: "Test Item".into(),
            base_type: "Test Base".into(),
            rarity: "Unique".into(),
            item_level: None,
            corrupted: false,
            mirrored: false,
            sanctified: false,
            unidentified: false,
            class: "Rings".into(),
            properties: Vec::new(),
            modifiers: vec![ItemModifier {
                text: "Cannot be Frozen".into(),
                value: None,
                roll_bounds: None,
                from_affix: false,
            }],
        };
        let definitions = vec![StatDefinition {
            id: "explicit.cannot_be_frozen".into(),
            text: "Cannot be Frozen".into(),
        }];
        let (filters, unsupported) = query_filters(&item, &[json!({"index":0})], &definitions);
        assert!(unsupported.is_empty());
        assert_eq!(filters[0]["id"], "explicit.cannot_be_frozen");
        assert!(filters[0].get("value").is_none());
    }

    #[test]
    fn rejects_invalid_selected_item_level_filters() {
        assert_eq!(
            selected_item_level(&[json!({"property":"itemLevel","min":80})]).unwrap(),
            Some(80)
        );
        assert!(selected_item_level(&[json!({"property":"itemLevel","min":0})]).is_err());
    }

    #[test]
    fn calculates_display_rates_only_from_valid_positive_inputs() {
        let core = json!({"primary":"divine","rates":{"divine":1.0,"exalted":0.01}});
        assert_eq!(amount_in_primary(2.0, "divine", &core), Some(2.0));
        assert_eq!(amount_in_primary(100.0, "exalted", &core), Some(10_000.0));
        assert_eq!(amount_in_primary(1.0, "unknown", &core), None);
    }

    #[test]
    fn trade_prices_can_convert_regal_orbs_from_cached_currency_quotes() {
        let core = with_exchange_rates(&json!({
            "core": {"primary": "divine", "rates": {"exalted": 300.0}},
            "lines": [{"id": "regal", "primaryValue": 0.002}]
        }));
        assert_eq!(amount_in_primary(100.0, "regal", &core), Some(0.2));
        assert_eq!(amount_in_primary(60.0, "exalted", &core), Some(0.2));
        assert_eq!(
            price_labels(10.0, &core),
            json!({"divine": "10d", "exalted": "3ke"})
        );
    }
}
