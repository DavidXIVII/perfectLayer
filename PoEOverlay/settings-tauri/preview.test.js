import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { mkdtemp, rmdir, unlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { readRitualPriceCache } from "./ritual-price-cache.mjs";
import { createPreviewHost } from "./ui/preview-host.js";
import { bindRegexWheel } from "./ui/components/regex-query-box.js";
import {
  archivedRewardPool, briskwrapReference, formatRitualPrice, itemDisplayText, redbeakSample,
  rerollRewards, rewardPrice, rewardSourceLinks, summarizeRewards,
} from "./ui/ritual-fixture.js";
import { statTerms, statToken } from "./ui/ritual-stat-terms.js";

test("settings edits flow into the same preview session without changing fixtures", async () => {
  const preview = createPreviewHost();
  const data = await preview("load");
  data.library.Quantity = "changed outside the host";
  assert.equal((await preview("load")).library.Quantity, "quantity of items");

  const saved = await preview("save_regex", { old: "Quantity", name: "New name", query: "example" });
  assert.deepEqual(saved.windows.Tablets.rows, ["New name"]);
  assert.equal((await preview("load")).library["New name"], "example");
  const deleted = await preview("delete_regex", { name: "New name" });
  assert.deepEqual(deleted.windows.Tablets.rows, []);
  await assert.rejects(preview("save_window", {
    old: "Tablets", name: "Tablets", rows: ["New name"],
  }), /valid searches/);
  assert.equal(deleted.library["New name"], undefined);
  assert.equal((await createPreviewHost()("load")).library["New name"], undefined);
});

test("Quick Regex preview rejects duplicate and stale set edits without changing saved rows", async () => {
  const preview = createPreviewHost();
  await assert.rejects(preview("save_window", {
    name: "  TABLETS  ", rows: [], enabled: false,
  }), /already exists/);
  await assert.rejects(preview("save_window", {
    old: "Missing", name: "Replacement", rows: [], enabled: false,
  }), /changed in another window/);
  await preview("save_window", { name: "Straße", rows: ["Quantity"], enabled: true });
  await assert.rejects(preview("save_window", {
    name: "STRAẞE", rows: [], enabled: false,
  }), /already exists/);
  assert.deepEqual((await preview("load")).windows.Tablets, { enabled: true, rows: ["Quantity"] });
  await preview("save_window", { old: "Tablets", name: "tablets", rows: [], enabled: false });
  assert.deepEqual((await preview("load")).windows.tablets, { enabled: false, rows: [] });
});

test("Moving and renaming a Quick Regex group preserves its rows and saved order", async () => {
  const preview = createPreviewHost();
  await preview("save_window", { name: "Mapping", rows: ["Quantity"], enabled: true });
  await preview("move_window", { name: "Mapping", offset: -1 });
  const before = await preview("load");
  await preview("save_window", { old: "Mapping", name: "Maps", rows: ["Quantity"], enabled: true });
  const after = await preview("load");
  assert.deepEqual(Object.keys(after.windows), Object.keys(before.windows).map(name => name === "Mapping" ? "Maps" : name));
  assert.deepEqual(after.windows.Maps, before.windows.Mapping);
});

test("Builder metadata follows saves and attachments without changing the exact saved regex", async () => {
  const preview = createPreviewHost();
  const builder = { page: "builder", tablet: "Ritual", picked: {} };
  const query = '"quantity of items"';
  await preview("save_regex", { name: "Ritual quantity", query, builder });
  const membership = { name: "Tablets", regex: "Ritual quantity", attached: true };
  await preview("attach_regex", membership);
  await preview("attach_regex", membership);
  await preview("set_window_default", { name: "Tablets", enabled: false });
  const saved = await preview("load");
  assert.deepEqual(saved.builder_drafts["Ritual quantity"], builder);
  assert.equal(saved.library["Ritual quantity"], query);
  assert.deepEqual(saved.windows.Tablets, { enabled: false, rows: ["Quantity", "Ritual quantity"] });
  await preview("save_regex", { old: "Ritual quantity", name: "Ritual quantity", query: "raw text" });
  assert.equal((await preview("load")).builder_drafts["Ritual quantity"], undefined);
});

test("saving Ritual thresholds preserves Overview and Stash settings", async () => {
  const preview = createPreviewHost();
  const initial = await preview("load");
  await preview("apply", { ...initial, league: "Hardcore", currency: "chaos", empty: true });
  await preview("apply_ritual", { thresholds: ["1", "10", "2"] });
  const saved = await preview("load");
  assert.equal(saved.league, "Hardcore");
  assert.equal(saved.currency, "chaos");
  assert.equal(saved.empty, true);
  assert.deepEqual(saved.thresholds, ["1", "10", "2"]);
  await preview("apply", { league: "Hardcore", currency: "divine", empty: true });
  assert.deepEqual((await preview("load")).thresholds, ["1", "10", "2"]);
  const status = await preview("price_status");
  assert.equal(status.refreshing, false);
  assert.ok(Number.isFinite(status.updated_at));
});

test("changing a stash setting preserves the selected currency and price age", async () => {
  const preview = createPreviewHost(undefined, { stale: true });
  const initial = await preview("load");
  const status = await preview("price_status");
  await preview("select_currency", { currency: "chaos" });
  await preview("apply", { empty: true });
  const options = { minimum: 4.5, breakdown: false };
  await preview("apply_stash", options);
  await assert.rejects(preview("apply_stash", { ...options, minimum: -1 }), /non-negative/);
  assert.deepEqual((await preview("load")).stash, options);
  assert.deepEqual(await preview("currency_strip"), {
    league: initial.league, currency: "chaos", empty: true,
  });
  assert.deepEqual(await preview("price_status"), status);
});

test("Runeshaping appearance is saved independently of market settings", async () => {
  const preview = createPreviewHost();
  const initial = await preview("load");
  assert.equal(initial.runeshape_highlight, "badge");
  assert.equal(await preview("apply_runeshape", { highlight: "outline" }), "outline");
  await assert.rejects(preview("apply_runeshape", { highlight: "invalid" }), /highlight/);
  assert.deepEqual(await preview("load"), { ...initial, runeshape_highlight: "outline" });
});

test("refresh changes a stale snapshot once", async () => {
  const preview = createPreviewHost(undefined, { stale: true });
  const before = await preview("price_status");
  assert.ok(Date.now() - before.updated_at >= before.stale_after_seconds * 1000);
  assert.equal(await preview("refresh_prices"), true);
  assert.ok((await preview("price_status")).updated_at > before.updated_at);
  assert.equal(await preview("refresh_prices"), false);
});

test("Settings publishes the same refreshing and current status to every subscriber", async (t) => {
  t.mock.method(globalThis, "BroadcastChannel", class {
    postMessage() {}
  });
  const { createPriceStatus } = await import("./ui/price-status.js");
  const { describePriceStatus } = await import("./ui/components/price-status.js");
  assert.equal(describePriceStatus({ updated_at: Date.now() - 4_000, incomplete: true }).state, "stale");
  assert.equal(describePriceStatus({ updated_at: null, incomplete: true }).state, "unavailable");
  assert.equal(describePriceStatus({ updated_at: Date.now(), sample: true }).state, "sample");
  const preview = createPreviewHost(undefined, { stale: true });
  const before = await preview("price_status");
  const actions = [];
  const priceStatus = createPriceStatus({
    state: {},
    activity: {},
    request(action, payload) {
      actions.push(action);
      return preview(action, payload);
    },
  });
  const seen = [[], []];
  for (const states of seen) priceStatus.subscribe(status => states.push(describePriceStatus(status).state));
  await Promise.all([priceStatus.update(), priceStatus.update()]);
  assert.deepEqual(seen, [
    ["checking", "refreshing", "current"],
    ["checking", "refreshing", "current"],
  ]);
  assert.equal(actions.filter(action => action === "refresh_prices").length, 1);
  assert.ok((await preview("price_status")).updated_at > before.updated_at);
});

test("a price save notifies revisited forms after shared settings settle", async () => {
  const { createSettingsSession } = await import("./ui/settings-session.js");
  const seen = [];
  const session = createSettingsSession(null, () => seen.push(session.state.currency));
  session.activity.applyingPriceSettings = true;
  assert.deepEqual(seen, []);
  session.state.currency = "chaos";
  session.activity.applyingPriceSettings = false;
  session.activity.applyingPriceSettings = false;
  assert.deepEqual(seen, ["chaos"]);
});

test("Regex Builder smooths wheel detents and leaves precision or reduced-motion input native", t => {
  const frames = new Map();
  const motion = Object.assign(new EventTarget(), { matches: false });
  let id = 0;
  let unbind;
  t.after(() => unbind?.());
  const browser = {
    matchMedia: () => motion,
    requestAnimationFrame: step => (frames.set(++id, step), id),
    cancelAnimationFrame: frame => frames.delete(frame),
    WheelEvent: { DOM_DELTA_PIXEL: 0, DOM_DELTA_LINE: 1 },
  };
  for (const [key, value] of Object.entries(browser)) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { value, configurable: true });
    t.after(() => previous ? Object.defineProperty(globalThis, key, previous) : delete globalThis[key]);
  }
  const main = Object.assign(new EventTarget(), {
    scrollTop: 0, scrollHeight: 1000, clientHeight: 400, closest: () => null,
  });
  unbind = bindRegexWheel(main);
  function wheel(deltaY, wheelDeltaY) {
    return main.dispatchEvent(Object.assign(new Event("wheel", { cancelable: true }), {
      deltaMode: 0, deltaX: 0, deltaY, wheelDeltaY,
    }));
  }
  assert.equal(wheel(120, -120), false);
  for (let count = 0; frames.size && count < 20; count++) {
    const [key, step] = frames.entries().next().value;
    frames.delete(key);
    step();
    if (count === 0) assert.ok(main.scrollTop > 0 && main.scrollTop < 120);
  }
  assert.equal(main.scrollTop, 120);
  assert.equal(wheel(3, -3), true);
  motion.matches = true;
  assert.equal(wheel(120, -120), true);
  assert.equal(frames.size, 0);
});

test("Ritual equipment and Omen text link their specific gameplay terms", () => {
  const [omen] = archivedRewardPool({ small: [{ name: "Omen of Light", type: "Omen" }] });
  const glossaryTitles = text => text.split(statToken)
    .filter((_, index) => index % 2)
    .flatMap(token => statTerms[token.toLowerCase()]?.title ?? []);

  const flaskModifier = briskwrapReference.explicit.find(text => text.includes("Life Flask"));
  assert.deepEqual(glossaryTitles(flaskModifier), ["Flasks", "Corpses"]);
  assert.deepEqual(glossaryTitles(omen.effects[0]), ["Orb of Annulment", "Desecrated Modifiers"]);
  assert.deepEqual(glossaryTitles("Armour Break lowers Armour"), ["Armour Break", "Armour"]);
});

test("Ritual reward links use wiki names and the archived poe.ninja league", () => {
  const league = "Forbidden Rites";
  const ring = {
    name: "Kalandra's Touch", category: "Ring", unique: true, sourceId: "kalandras-touch-ring",
  };
  assert.deepEqual(rewardSourceLinks(ring, league), [
    ["Wiki", "https://poe2db.tw/us/Kalandras_Touch"],
    ["poe.ninja", "https://poe.ninja/poe2/economy/forbiddenrites/unique-accessories/kalandras-touch-ring"],
  ]);
  assert.equal(rewardSourceLinks(briskwrapReference, league)[1][1],
    "https://poe.ninja/poe2/economy/forbiddenrites/unique-armours/briskwrap-rhoahide-coat");
  assert.equal(rewardSourceLinks({ name: "An Audience with the King" }, league)[1][1],
    "https://poe.ninja/poe2/economy/forbiddenrites/omens/an-audience-with-the-king");
});

test("Ritual displays game labels and keeps the 1.0 Redbeak apart from archived rolls and prices", () => {
  const legacy = {
    name: "Redbeak", type: "Shortsword", sourceId: "redbeak-shortsword",
    category: "[Sword|One Hand Sword]", requirements: ["Level: 50"], divine: 8822,
    explicit: ["100% increased Attack Damage while on Low Life"],
  };
  const sample = redbeakSample(legacy);
  assert.equal(itemDisplayText(legacy.category), "One Hand Sword");
  assert.equal(itemDisplayText("[LowLife|Low Life] and [Attack] Speed"), "Low Life and Attack Speed");
  assert.deepEqual(sample.requirements, ["Level 1"]);
  assert.deepEqual(sample.skills, ["Parry"]);
  assert.equal(sample.divine, undefined);
  assert.ok(sample.explicit.includes("100% increased Damage while on Low Life"));
  assert.equal(rewardSourceLinks(sample, "Forbidden Rites")[1][1],
    "https://poe.ninja/poe2/economy/conquerorsofwraeclast/unique-weapons/redbeak-shortsword");
});

test("Ritual preview ships a patch-pinned unique snapshot with item links", () => {
  const catalog = JSON.parse(readFileSync(new URL("./ui/ritual-reward-catalog.json", import.meta.url)));
  assert.equal(catalog.schemaVersion, 1);
  assert.equal(catalog.gameVersion, "1.0.1");
  for (const name of ["Goldshaper", "Gatecrasher", "Zalatl's Ire"]) {
    assert.ok(catalog.uniques.some(item => item.name === name), name);
  }
  assert.equal(catalog.league, "Conquerors of Wraeclast");
  assert.ok(Number.isFinite(Date.parse(catalog.capturedAt)));
  assert.equal(new Set(catalog.uniques.map(item => item.marketSection)).size, 8);
  assert.equal(new Set(catalog.uniques.map(item => item.sourceId)).size, catalog.uniques.length);
  assert.ok(catalog.uniques.every(item => item.size.every(dimension => Number.isInteger(dimension) && dimension > 0)));
  const whittling = catalog.small.find(item => item.sourceId === "omen-of-whittling");
  assert.equal(archivedRewardPool(catalog).find(item => item.sourceId === whittling.sourceId).icon, whittling.icon);
  const widest = catalog.uniques.filter(item => item.size[0] > 2);
  const wideOffer = rerollRewards([], widest);
  assert.deepEqual(new Set(wideOffer.map(([item]) => item.sourceId)), new Set(widest.map(item => item.sourceId)));

  const redbeak = catalog.uniques.find(item => item.sourceId === "redbeak-shortsword");
  assert.ok(redbeak.explicit.some(text => itemDisplayText(text).includes("past 20 seconds")));
  assert.ok([...catalog.small, ...catalog.uniques].every(item =>
    !Object.hasOwn(item, "divine") && !Object.hasOwn(item, "exalted")));
});

test("Ritual rerolls can repeat an Omen in separate slots with one per cell", t => {
  t.mock.method(Math, "random", () => 0);
  const omens = ["Whittling", "Refreshment", "Light", "Chance", "Resurgence", "Putrefaction"]
    .map(name => ({ name: `Omen of ${name}`, type: "Omen" }));
  const offers = rerollRewards(omens, []);
  assert.ok(offers.length > omens.length);
  assert.equal(new Set(offers.map(([, cell]) => cell.join(","))).size, offers.length);
  for (const [item, cell, quantity = 1] of offers) {
    assert.equal(item.type, "Omen");
    assert.equal(cell.length, 2);
    assert.equal(quantity, 1);
  }
});

test("Ritual prices use the current desktop league and omit missing or mismatched quotes", async t => {
  const dir = await mkdtemp(join(tmpdir(), "ritual-prices-"));
  const path = join(dir, "poe-overlay.tsv");
  const league = "Conquerors of Wraeclast";
  const key = createHash("sha256").update(league).digest("hex").slice(0, 16);
  const weapons = join(dir, `ritual-uniqueweapons-${key}.json`);
  const staleLeague = join(dir, `ritual-uniquearmours-${key}.json`);
  t.after(async () => {
    for (const file of [path, weapons, staleLeague]) await unlink(file).catch(() => {});
    await rmdir(dir);
  });

  assert.equal(await readRitualPriceCache(path), null);
  await writeFile(path, `${league}\tdivine\nOmen of Whittling\t3d\t360\t72\t3\tomen-of-whittling\n`);
  const overview = {
    core: { primary: "exalted", rates: { divine: 0.01 } },
    lines: [{ detailsId: "redbeak-shortsword", primaryValue: 20 }],
  };
  await writeFile(weapons, JSON.stringify({ league, overview }));
  await writeFile(staleLeague, JSON.stringify({
    league: "Forbidden Rites",
    overview: { ...overview, lines: [{ detailsId: "briskwrap-rhoahide-coat", primaryValue: 99 }] },
  }));
  const cache = await readRitualPriceCache(path);
  assert.equal(cache.league, league);
  assert.deepEqual(rewardPrice({ sourceId: "omen-of-whittling", divine: 1 }, cache), { divine: 3, exalted: 360 });
  assert.deepEqual(rewardPrice({ unique: true, sourceId: "redbeak-shortsword" }, cache), { divine: 0.2, exalted: 20 });
  assert.deepEqual(rewardPrice({ unique: true, sourceId: "briskwrap-rhoahide-coat", divine: 99 }, cache), {});
});

test("Ritual only prices an exact variant from the local cache", () => {
  const catalog = JSON.parse(readFileSync(new URL("./ui/ritual-reward-catalog.json", import.meta.url)));
  const ids = [
    "doryanis-prototype-runemastered-scale-mail", "ghostmarch-runemastered-threaded-shoes",
    "innsmouth-runemastered-shabby-hood", "legionstride-runemastered-rough-greaves",
    "thunderfist-runemastered-utility-wraps",
  ];
  for (const id of ids) {
    const item = catalog.uniques.find(entry => entry.sourceId === id);
    const baseId = id.replace("-runemastered-", "-");
    const cache = { league: catalog.league, uniques: { [baseId]: { divine: 0.01 } } };
    assert.deepEqual(rewardPrice({ ...item, divine: 99 }), {});
    assert.deepEqual(rewardPrice(item, cache), {});
    const summary = summarizeRewards([{ item }], { minimum: 0, highlight: 1, hide: 0 },
      ({ item }) => rewardPrice(item, cache));
    assert.equal(summary.total, 0);
    assert.equal(summary.unpriced, 1);
    assert.equal(summary.entries[0].highlighted, false);
    cache.uniques[id] = { divine: 2 };
    assert.deepEqual(rewardPrice(item, cache), { divine: 2 });
  }
});

test("Ritual analyser groups matching stacks and uses in-game denomination rules", () => {
  const omen = { name: "Omen", sourceId: "omen", divine: 0.5, exalted: 200 };
  const ring = { name: "Ring", sourceId: "ring", divine: 0.75 };
  const rewards = [{ item: ring }, { item: omen, quantity: 1 }, { item: omen, quantity: 2 }];
  const thresholds = { minimum: 0, maximum: 1, hide: 0, highlight: 100 };
  const { entries, visible, total } = summarizeRewards(rewards, thresholds, ({ item }) => item);
  assert.equal(entries.length, 3);
  assert.equal(visible.length, 2);
  assert.equal(visible[0].rewards.length, 2);
  assert.equal(visible[0].quantity, 3);
  assert.equal(total, 2.25);
  assert.equal(formatRitualPrice(omen), "200e");
  assert.equal(formatRitualPrice(omen, 2), "1d");
  assert.equal(formatRitualPrice({ divine: 0.4, exalted: 160 }, 2), "320e");
  assert.equal(formatRitualPrice(visible[0].price, visible[0].quantity), "1.5d");
});
import { waystoneQuery, craftClauses, stashSearch } from "./ui/stash-search.js";
import { waystonePropertyClauses, waystoneYields } from "./ui/waystone-properties.js";

test("builder Save adds the exact query to the library and a Quick Regex set", async () => {
  const preview = createPreviewHost(() => assert.fail("Save must not write to the clipboard"));
  const previous = await preview("load", {});
  const result = await preview("save_regex", { name: "Late maps", query: "delir", quick_regex: true });
  assert.equal(result.library["Late maps"], "delir");
  assert.equal(result.quick_regex_set, "Favorites");
  assert.deepEqual(result.windows.Favorites, { enabled: true, rows: ["Late maps"] });
  for (const [name, set] of Object.entries(previous.windows)) assert.deepEqual(result.windows[name], set);
});
import waystoneCatalog from "./ui/waystone-mods.json" with { type: "json" };

test("Waystone searches combine required, alternative, and excluded mods", () => {
  assert.equal(waystoneQuery([], [], "all"), "");
  assert.equal(waystoneQuery(["tak", "gn"], ["aim", "dur"], "all"),
    '"tak" "gn" "!aim|dur"');
  assert.equal(waystoneQuery(["f l", "eble"], [], "any"), '"f l|eble"');
  assert.equal(waystoneQuery([], ["gn"], "all"), '"!gn"');
  assert.equal(waystoneQuery([], [], "all", { delirious: true }), "delir");
});

test("Relic, Vendor, and Item Crafting searches keep item constraints separate from mod alternatives", () => {
  assert.equal(stashSearch(["^item class: relics$"], ["lif", "oss"], [], "any"),
    '"^item class: relics$" "lif|oss"');
  assert.equal(stashSearch(["^item class: boots$"], ["y: \\+"], [], "all"),
    '"^item class: boots$" "y: \\+"');
  assert.equal(stashSearch(craftClauses("Wands", "Bone Wand", "rare"), ["mana$"], [], "all"),
    '"^item class: wands$" "^rarity: rare$" "^bone wand$" "mana$"');
  const [, rarity, magicBase] = craftClauses("Wands", "Bone Wand", "magic");
  assert.equal(rarity, "^rarity: magic$");
  assert.ok(new RegExp(magicBase, "i").test("Sage's Bone Wand of the Fox"));
  const overlap = craftClauses("Rings", "Breach Ring", "magic", ["Breach Ring", "Refined Breach Ring"]);
  assert.equal(overlap.at(-1), "!(^| )(refined breach ring)( |$)");
});

test("compact Waystone patterns distinguish their mod from other catalog mods", () => {
  assert.equal(waystoneCatalog.mods.filter(mod => mod.affix === "prefix").length, 14);
  assert.equal(waystoneCatalog.mods.filter(mod => mod.affix === "suffix").length, 18);
  for (const mod of waystoneCatalog.mods) {
    const pattern = new RegExp(mod.pattern, "i");
    for (const candidate of waystoneCatalog.mods) {
      const matches = candidate.text.split(" / ").some(line => pattern.test(line));
      assert.equal(matches, candidate.id === mod.id, `${mod.pattern} against ${candidate.name}`);
    }
  }
});

test("Waystone properties filter exact yield minimums, tier bounds, and zero revives", () => {
  const properties = { tierMin: "9", tierMax: "12", revivesMax: "0", itemQuantity: "35", packSize: "18" };
  const query = waystoneQuery([], ["gn"], "all", properties);
  const matches = (item, text) => [...text.matchAll(/"([^"]+)"/g)].every(([, pattern]) => {
    const excluded = pattern.startsWith("!");
    const regex = new RegExp(excluded ? pattern.slice(1) : pattern, "im");
    return regex.test(item) !== excluded;
  });
  const item = "Waystone (Tier 10)\nRevives Available: 0\nItem Quantity: +35%\nPack Size: +18%";
  assert.ok(matches(item, query));
  assert.ok(!matches(item.replace("Tier 10", "Tier 13"), query));
  assert.ok(!matches(item.replace("Available: 0", "Available: 1"), query));
  assert.ok(!matches(item.replace("+35%", "+34%"), query));
  assert.ok(!matches(item.replace("+35%", "-35%"), query));
  assert.ok(!matches(item.replace("Item Quantity:", "Monster Quantity:"), query));
  assert.ok(matches(item.replace("+35%", "+1200%"), query));
  assert.ok(matches(item.replace("+35%", "+34%"), waystoneQuery([], [], "all", { ...properties, yieldMatch: "any" })));
  assert.throws(() => waystoneQuery([], [], "all", { tierMin: "12", tierMax: "9" }), /Minimum tier/);
});

test("Waystone rarity and state are independent of wanted mods and yield matching", () => {
  const props = { rare: true, normal: true, corruption: "uncorrupted", delirious: true };
  assert.equal(waystoneQuery(["gn", "tak"], [], "any", props),
    '"y: [rn]" !corr delir "gn|tak"');
  assert.equal(waystoneQuery([], [], "all", { corruption: "corrupted" }),
    "corr");
  assert.equal(waystoneQuery([], [], "all", {
    rare: true, magic: true, normal: true, tierMin: 1, tierMax: 16, revivesMin: 0, revivesMax: 6,
  }), "");
  const rounded = waystoneQuery([], [], "all", { packSize: 85, roundYield: true });
  const threshold = new RegExp(rounded.slice(1, -1), "i");
  assert.ok(threshold.test("Pack Size: +80%"));
  assert.ok(!threshold.test("Pack Size: +79%"));
});

test("compact yield shortcuts match the intended header and reject below-threshold values", () => {
  const thresholds = [1, 9, 10, 20, 38, 99, 100, 250, 999];
  const otherLines = ["Rarity: Rare", "Waystone (Tier 15)", "Revives Available: 0",
    "Item Level: 82", "Monster Level: 81", "Corrupted", "Players in Area are 30% Delirious",
    ...waystoneCatalog.mods.flatMap(mod => mod.text.split(" / "))];
  for (const { key, label } of waystoneYields) {
    for (const minimum of thresholds) {
      const [clause] = waystonePropertyClauses({ [key]: minimum }).required;
      const pattern = new RegExp(clause, "i");
      assert.ok(pattern.test(`${label}: +${minimum}%`), clause);
      assert.ok(pattern.test(`${label}: +1000%`), clause);
      assert.ok(!pattern.test(`${label}: +${minimum - 1}%`), clause);
      assert.ok(!pattern.test(`${label}: -${minimum}%`), clause);
      const otherHeaders = waystoneYields.filter(yieldStat => yieldStat.key !== key)
        .map(yieldStat => `${yieldStat.label}: +1000%`);
      assert.ok(![...otherHeaders, ...otherLines].some(line => pattern.test(line)), clause);
    }
  }
  const allYields = Object.fromEntries(waystoneYields.map(({ key }) => [key, 20]));
  const result = waystoneQuery(["nu"], ["gn"], "all", { ...allYields, tierMin: 15, revivesMax: 0, rare: true });
  assert.ok(result.length <= 250, `${result.length}/250`);
});
test("a newer Settings notice gets its full display time", async t => {
  const broadcastChannel = globalThis.BroadcastChannel;
  globalThis.BroadcastChannel = undefined;
  const { createSettingsSession } = await import("./ui/settings-session.js").finally(() => {
    globalThis.BroadcastChannel = broadcastChannel;
  });
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const classes = new Set();
  const notice = { classList: { add: name => classes.add(name), remove: name => classes.delete(name) } };
  Object.defineProperty(globalThis, "document", {
    value: { querySelector: () => notice }, configurable: true,
  });
  t.after(() => { delete globalThis.document; });

  const { message } = createSettingsSession(null);
  message("Settings applied.");
  t.mock.timers.tick(3000);
  message("Clipboard unavailable. Try again.");
  t.mock.timers.tick(500);
  assert.equal(notice.textContent, "Clipboard unavailable. Try again.");
  assert.ok(classes.has("show"));
  t.mock.timers.tick(3000);
  assert.equal(classes.has("show"), false);
});
