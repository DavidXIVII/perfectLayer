# PoE 2 content refresh

Use this guide to update bundled search data and the Ritual preview catalog after a game patch or upstream feed change. Run these read-only checks from `PoEOverlay/settings-tauri`. Review any failed request before treating the data as current.

```sh
node refresh-search-catalogs.mjs --check
node refresh-ritual-preview.mjs --check
```

1. Read the [official patch notes](https://pathofexile2.com/community/patch-notes). Record the exact published label and direct link alongside the feed revisions. A game hotfix can appear before either feed changes.
2. Run `node refresh-search-catalogs.mjs --write <poe.re data version>` with the version reported by the check. Review changes to supported crafting classes, Waystone and Relic mods. Compare the versioned Tablet feed against `quick_regex_affixes.tsv` and `settings-tauri/affix-types.json`. Preserve local grades and per-base eligibility. Check that new fragments still distinguish similar modifiers. Review the [Waystone shortcut checks](quick-regex-search.md) when property text changes.
3. Verify the configured league, then run `node refresh-ritual-preview.mjs <published game version> <required unique names...>`. Quote each multiword item name separately. The importer validates all eight market sections and refuses to replace the snapshot when a required unique is absent. Review market additions and removals against the official notes. The preview is a market snapshot and listings can arrive after patch deployment.
4. Check any affected live price or recognition paths. The desktop pulls league market data into its local cache. Refresh prices and verify reward art or recognition in-game when a patch affects them. Update the release compatibility metadata after testing the actual game patch.
5. From the repository root, build the Windows executable and run the Rust and Settings tests in the [development guide](../settings-tauri/README.md#verify-changes). Record the files changed, checks run, and any game verification still pending.

## Historical record for the 1.0.1 refresh

- [GGG 1.0.1 Patch Notes](https://pathofexile2.com/community/post/24252). The patch enabled drops for Goldshaper, Gatecrasher, and Zalatl's Ire. The refreshed poe.ninja snapshot contains all three and has 792 uncorrupted unique entries and 39 Ritual rewards.
- [poe.re 1.0.1.2.2 data](https://data.poe.re/current.json). Updated the crafting, Waystone, and Relic source pins. Crafting includes Enriched Crimson Amulet, Enriched Bloodstone Amulet, and the Puppet Master stack modifier. Waystone and Relic rows matched the previous snapshots.
- Reviewed the Tablet token diff. Updated the Expedition Vaal Relics and Ritual reroll fragments. Retained the local Strongbox, Shrine, Essence, and Azmeri Spirit fragments that distinguish similar modifiers.
- Removed live price quotes from the bundled catalog and importer. The current preview shows missing quotes until prices are available.
- Live recognition and release compatibility were still pending at the end of this refresh.
- The [1.0.1 Hotfix 3 notes](https://pathofexile2.com/community/post/25208) describe gameplay fixes, including a fix for duplicate skills on Runeforged uniques. The notes list no changes to the bundled search catalogs or the Ritual preview data. Live overlay compatibility with this hotfix has yet to be verified.
