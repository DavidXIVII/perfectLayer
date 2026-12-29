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

The [replay tool](../tools/README.md) reads catalog copies from `PoEOverlay/.poe-overlay`. Production uses the baseline matcher. Replay can also compare the experimental challenger.

## Investigate a report

1. Save the full capture under `PoEOverlay/screens`. Record the league, item tooltip, slot or footprint, and whether it was new, returning with a gold badge, or greyed after deferral.
2. Replay the capture with its expected matches and inspect the suspect footprint. Check occupancy, a footprint claimed by another match, and RGB, brightness, and chroma evidence. Coordinates passed to `-Focus` are pixel x, y, width, and height.
3. Compare a focused case with at least one whole-board fixture. Useful cases include `010619` for close Omen artwork, `005941` and `005946` for Defer on and off, `000131` for empty flask artwork, and `193130-complete` for the full board.
4. If replay recognizes the item, check the league quote and live thresholds. Then open Favours in game to verify panel placement, selection, and rescan behavior.
