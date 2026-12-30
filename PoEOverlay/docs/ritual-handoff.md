# Diagnose Ritual recognition and pricing

| Symptom | Where to look |
| --- | --- |
| Missing or wrong item in replay | [Scanner](../src/ritual_altar.rs), footprint, artwork match, and Defer state |
| Correct item with a missing or wrong price | [Ritual market cache](../src/ritual_market.rs), active league, and price thresholds |
| Correct price with a wrong row or locator | [Frame state](../src/overlay_marker.rs) and [Tauri rendering](../settings-tauri/ui/live-overlay.js) |

## Recognition and display

The scanner samples a calibrated 12 × 10 grid at 2560 × 1440. It checks occupied cells before matching item footprints. Artwork similarity compares different identities for the same footprint. Alternate artwork for one item shares its identity. Tentative matches show red confidence text and skip automatic value highlighting.

The panel sorts qualifying rewards by estimated value. Price cutoffs use the unit quote. A rose chevron marks recognized items below the configured minimum. Selection fills the reward row with warm charcoal and locates each matching Favours slot with a gold spark. Red markers denote uncertain locations. Returning items with native gold Defer badges remain eligible.

## Data used by the scanner

The live app stores the league snapshot and catalog under `%LOCALAPPDATA%\CompanionIO\Cache\Prices`. The `poe-overlay.altar-reference` file holds identities, footprints, signatures, and prices. The `item-artwork` folder holds downloaded artwork, thumbnails, and their index. [The artwork cache writer](../src/reward_artwork.rs) prepares these files.

## Investigate a report

1. Follow the [Ritual Replay guide](../tools/ritual-replay/README.md) to reproduce the report and identify the failing recognition stage.
2. When a matching capture is available, check the targeted fix on a full board. Include a similar item or neighboring footprint to catch false positives.
3. If replay recognizes the item, check the league quote and live thresholds. Open Favours in game to verify panel placement, selection, and rescan behavior.
