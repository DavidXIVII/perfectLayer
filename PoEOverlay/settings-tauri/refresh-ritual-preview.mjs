// Run explicitly to refresh the browser fixture. The preview makes no pricing API calls.
import { readFile, rename, writeFile } from "node:fs/promises";

const league = "Conquerors of Wraeclast";
const [versionOrCheck, ...requiredUniques] = process.argv.slice(2);
const check = versionOrCheck === "--check";
if (!check && !/^\d+\.\d+\.\d+[a-z]?$/.test(versionOrCheck ?? "")) {
  throw new Error("Usage: node refresh-ritual-preview.mjs --check | <game-version> [required unique names...]");
}
const api = "https://poe.ninja/poe2/api/economy";
const sections = [
  ["UniqueWeapons", "unique-weapons"], ["UniqueArmours", "unique-armours"],
  ["UniqueAccessories", "unique-accessories"], ["UniqueFlasks", "unique-flasks"],
  ["UniqueCharms", "unique-charms"], ["UniqueJewels", "unique-jewels"],
  ["UniqueSanctumRelics", "unique-relics"], ["UniqueTablets", "unique-tablets"],
];

async function overview(endpoint, type) {
  const query = new URLSearchParams({ league, type });
  const response = await fetch(`${api}/${endpoint}?${query}`, {
    headers: { "User-Agent": "PoEOverlay Ritual browser preview snapshot" },
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) throw new Error(`${type}: HTTP ${response.status}`);
  const result = await response.json();
  if (!result.lines?.length) {
    throw new Error(`${type}: missing catalog entries`);
  }
  return result;
}

function iconSize(icon) {
  const url = new URL(icon);
  const match = url.pathname.match(/^\/gen\/image\/([^/]+)/);
  if (url.hostname !== "web.poecdn.com" || !match) return undefined;
  const [, , data] = JSON.parse(Buffer.from(match[1], "base64url").toString("utf8"));
  return Number.isInteger(data.w) && data.w > 0 && Number.isInteger(data.h) && data.h > 0
    ? [data.w, data.h] : undefined;
}

const ritual = await overview("exchange/current/overview", "Ritual");

const seen = new Set();
const uniques = [];
for (const [type, section] of sections) {
  const data = await overview("stash/current/item/overview", type);
  for (const line of data.lines) {
    if (line.corrupted) continue;
    const size = iconSize(line.icon);
    if (!size || !line.detailsId || !line.name || !line.baseType || seen.has(line.detailsId)) {
      throw new Error(`Invalid or duplicate item identity for ${line.name} (${line.detailsId})`);
    }
    seen.add(line.detailsId);
    const item = {
      name: line.name, type: line.baseType, icon: line.icon, size, unique: true,
      category: line.category, sourceId: line.detailsId, marketSection: section,
    };
    if (line.flavourText) item.flavour = line.flavourText;
    for (const [key, source] of [
      ["properties", "propertyModifiers"], ["requirements", "requirementModifiers"],
      ["skills", "grantedSkillModifiers"], ["implicit", "implicitModifiers"],
      ["explicit", "explicitModifiers"], ["utility", "utilityModifiers"],
    ]) {
      const lines = (line[source] ?? []).filter(mod => !mod.optional && mod.text).map(mod => mod.text);
      if (lines.length) item[key] = lines;
    }
    uniques.push(item);
  }
}

const ritualItems = new Map(ritual.items.map(item => [item.id, item]));
const missing = requiredUniques.filter(name => !uniques.some(item => item.name === name));
if (missing.length) throw new Error(`Missing required market entries: ${missing.join(", ")}`);
const small = ritual.lines.map(line => {
  const item = ritualItems.get(line.id);
  if (!item?.detailsId || !item.name || !item.image) throw new Error(`Missing Ritual item ${line.id}`);
  return {
    name: item.name, icon: item.image, sourceId: item.detailsId,
    type: item.name.startsWith("Omen of ") ? "Omen" : "Ritual reward",
  };
});
const byId = (a, b) => a.sourceId.localeCompare(b.sourceId, "en");
const catalog = {
  schemaVersion: 1, gameVersion: versionOrCheck, league, capturedAt: new Date().toISOString(),
  source: "https://poe.ninja/docs/api",
  small: small.sort(byId), uniques: uniques.sort(byId),
};
const target = new URL("./ui/ritual-reward-catalog.json", import.meta.url);
if (check) {
  const previous = JSON.parse(await readFile(target, "utf8"));
  for (const key of ["uniques", "small"]) {
    const known = new Set(previous[key].map(item => item.name));
    const added = [...new Set(catalog[key].map(item => item.name))].filter(name => !known.has(name));
    console.log(`${key}: ${added.length ? added.sort().join(", ") : "no new names"}`);
  }
} else {
  const staged = new URL(`./ui/.ritual-reward-catalog-${process.pid}.json`, import.meta.url);
  await writeFile(staged, JSON.stringify(catalog, null, 2) + "\n");
  await rename(staged, target);
  console.log(`Saved ${uniques.length} unique entries and ${small.length} Ritual rewards from ${league}.`);
}
