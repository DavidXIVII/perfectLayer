import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";

const [mode, requestedPatch] = process.argv.slice(2);
assert.ok((mode === "--check" && !requestedPatch) ||
  (mode === "--write" && /^\d+(\.\d+)+$/.test(requestedPatch ?? "")),
  "Usage: node refresh-search-catalogs.mjs --check | --write <poe.re data version>");

const host = "https://data.poe.re";
async function fetchJson(url) {
  const response = await fetch(url, { signal: AbortSignal.timeout(15000) });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return response.json();
}

const patch = requestedPatch ?? (await fetchJson(`${host}/current.json`)).current.poe2.patch;
assert.match(patch, /^\d+(\.\d+)+$/);
const source = path => `${host}/generated/poe2/${patch}/${path}.ENGLISH.min.json`;
const paths = ["waystone/Generated.Waystone", "relic/Generated.Relic",
  "item/Generated.Basetypes.Item", "item/Generated.Item", "tablet/Generated.Tablet"];
const urls = paths.map(source);
const files = ["waystone-mods", "relic-mods", "item-search-data"].map(name =>
  new URL(`./ui/${name}.json`, import.meta.url));
const raw = await Promise.all(files.map(file => readFile(file, "utf8")));
const [waystone, relic, items] = raw.map(data => JSON.parse(data.trim()));
const [waystones, relics, bases, modifiers, tablets] = await Promise.all(urls.map(fetchJson));

const byId = (a, b) => a.id - b.id;
const waystoneMods = waystones.tokens.map(({ id, regex, rawText, options }) => ({
  id, affix: options.prefix ? "prefix" : "suffix", name: options.name,
  text: rawText.replaceAll("|", " / "), pattern: regex,
}));
const relicMods = relics.map(({ id, name, regex }) => ({ id, name, text: name, pattern: regex }));
for (const [catalog, mods] of [[waystone, waystoneMods], [relic, relicMods]]) {
  const current = new Map(mods.map(mod => [mod.id, mod]));
  assert.ok(mods.length && current.size === mods.length);
  console.log(`${catalog.credit}: ${mods.length} upstream mods`);
  if (mode === "--write") {
    const ordered = catalog.mods.map(mod => current.get(mod.id)).filter(Boolean);
    const previousIds = new Set(catalog.mods.map(mod => mod.id));
    ordered.push(...mods.filter(mod => !previousIds.has(mod.id)).sort(byId));
    catalog.mods = ordered;
  }
}

const classes = items.classes.map(({ name }) => {
  const base = bases.find(group => group.name === name);
  const group = modifiers.find(group => group.basetype === name);
  const texts = new Map();
  for (const { category, modifiers: mods } of group.categoryRegex) {
    if (category !== "prefix" && category !== "suffix") continue;
    for (const { desc, regex } of mods) {
      const text = desc.replaceAll("|", " / ");
      if (!texts.has(text)) texts.set(text, regex);
    }
  }
  assert.ok(base.items.length && texts.size, `Empty crafting class: ${name}`);
  return {
    name, bases: [...new Set(base.items)].sort((a, b) => a.localeCompare(b, "en")),
    mods: [...texts].map(([text, pattern], id) => ({ id, name: text, text, pattern })),
  };
});

const tabletRows = await readFile(new URL("../quick_regex_affixes.tsv", import.meta.url), "utf8");
const patterns = new Map(tablets.tokens.map(token => [token.rawText, token.regex]));
assert.ok(patterns.size);
const review = new Set();
for (const row of tabletRows.trimEnd().split(/\r?\n/)) {
  const [, , label, pattern] = row.split("\t");
  if (patterns.get(label) !== pattern) review.add(label);
}
const tabletPatch = "1.0.1.2.2";
if (patch !== tabletPatch) {
  console.log(`Review Tablet eligibility, grades and ${review.size} differing local labels or patterns against ${urls[4]}.`);
}

if (mode === "--write") {
  const next = [
    { ...waystone, source: urls[0] },
    { ...relic, source: urls[1] },
    { ...items, sources: urls.slice(2, 4), classes },
  ];
  for (const [index, catalog] of next.entries()) {
    const previous = JSON.parse(raw[index].trim());
    const dataKey = index === 2 ? "classes" : "mods";
    const sourceKey = index === 2 ? "sources" : "source";
    const unchanged = JSON.stringify(previous[dataKey]) === JSON.stringify(catalog[dataKey]);
    let data = JSON.stringify(catalog, null, 2) + "\n";
    if (unchanged) {
      data = [previous[sourceKey]].flat().reduce((content, url) =>
        content.replace(url, url.replace(/\/poe2\/[^/]+\//, `/poe2/${patch}/`)), raw[index]);
    }
    if (data !== raw[index]) await writeFile(files[index], data);
  }
}
const localPatches = new Set([waystone.source, relic.source, ...items.sources]
  .map(url => new URL(url).pathname.split("/")[3]));
const state = mode === "--write" || (localPatches.size === 1 && localPatches.has(patch))
  ? "catalog sources current"
  : `review needed, bundled sources: ${[...localPatches].join(", ")}`;
console.log(`poe.re ${patch}; ${state}; ${classes.length} crafting classes.`);
