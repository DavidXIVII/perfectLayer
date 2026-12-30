# Verify Quick Regex searches

Use these checks when changing query generation or updating the search catalog. Verify both the intended match and nearby items that should remain unhighlighted.

## Catalog checks

- For Waystones, compare modifier IDs and fragments against the [poe.re data](https://data.poe.re/current.json). Check property and rarity rules against the [Waystone generator](https://github.com/veiset/poe.re/blob/master/poe2/src/pages/waystone/WaystoneResult.ts) and [rarity helper](https://github.com/veiset/poe.re/blob/master/poe2/src/utils/GenerateRarityRegex.ts).
- For Tablets, use the [English tablet data](https://github.com/veiset/poe.re/blob/master/poe2/generated/tablet/Generated.Tablet.ENGLISH.json). Keep locally assigned grades and verify eligibility by base type. Check collisions before shortening fragments. Extra and increased-chance Strongboxes, extra Azmeri Spirits, extra Ritual rerolls, and discounted rerolls have distinct affixes.
- Run `npm test --prefix PoEOverlay/settings-tauri` from the repository root after building the overlay. The tests cover generated patterns, the character cap, and combinations of required and alternative modifiers.

## Live reference

The November 28, 2026 check used the English PoE 2 client and a Ritual Tablet stash. Slot coordinates are one-based.

| Search | Highlighted slots |
| --- | --- |
| `"chance to be omens"` | (1,4), (1,6), (7,6) |
| `"ritual tablet" "(chance to be omens\|zznevermatch)"` | (1,4), (1,6), (7,6) |
| `"zznevermatch" "(chance to be omens\|zznevermatch)"` | None |

The results support separate quoted required clauses and one quoted group of alternatives. Adding the Rare clause kept the three Omens matches. There was no known Magic positive control, and the quality test was inconclusive. A 250-character ASCII query kept the three hits, while the 251- and 260-character variants yielded none. Use 250 as the current generated-query limit.

When retesting, record the exact game patch and use known positive and negative controls for rarity, quality, and similar affixes. Restore the original search after the check.
