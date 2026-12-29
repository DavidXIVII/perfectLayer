# CompanionIO product brief

See the [CompanionIO platform plan](docs/platform/README.md) for the planned expansion to creator-built companions for games and desktop applications.

<!-- impeccable:product-schema 1 -->

## Platform

web

CompanionIO runs on Windows alongside Path of Exile 2. A Rust executable hosts the Settings and in-game Tauri WebViews. The [browser preview](PoEOverlay/settings-tauri/README.md) uses the same frontend views.

## Goal

Help players make quick decisions in game. Show the active league and price age at a glance, surface valuable rewards, and make saved searches easy to copy and reuse.

## Settings

Open on **Overview**. Show the active league, display currency, and whether prices are current, refreshing, or unavailable. A league selection takes effect without a separate Apply action.

| Area | Purpose |
| --- | --- |
| Ritual | Preview Favours, locate rewards, and save price thresholds |
| Stash | Configure the price minimum and hover breakdown |
| Runeshaping | Choose the reward highlight style |
| Quick Regex | Organize saved searches into named overlays |
| Regex Builder | Build searches for Waystones, Tablets, Relics, Vendor items, and Item Crafting |
| Regex Index | Save, find, edit, and copy searches |
| Settings | Configure shortcuts and view diagnostics |

## In game

- Show matching Ritual rewards in descending estimated value. Selecting a reward marks its row and locates the matching Favours slots.
- Show stash prices and stack breakdowns. Show Runeshaping reward prices or a trade search where supported.
- **Ctrl+Shift+R** opens the Quick Regex picker and overlays marked **Show by default**. Clicking a search copies it for manual paste. Remember overlay positions and follow game focus.
- Preserve saved regex text verbatim. A browser example should clearly identify its sample data.
