# Diagnose Ritual recognition and pricing

| Symptom | Where to look |
| --- | --- |
| Missing or wrong item in replay | [Scanner](../src/ritual_altar.rs), footprint, artwork match, and Defer state |
| Correct item with a missing or wrong price | [Ritual market cache](../src/ritual_market.rs), active league, and price thresholds |
| Correct price with a wrong row or locator | [Frame state](../src/overlay_marker.rs) and [Tauri rendering](../settings-tauri/ui/live-overlay.js) |

## Investigate a report

1. Follow the [Ritual Replay guide](../tools/ritual-replay/README.md) to reproduce the report and identify the failing recognition stage.
2. When a matching capture is available, check the targeted fix on a full board. Include a similar item or neighboring footprint to catch false positives.
3. If replay recognizes the item, check the active league and the unit quote against the live threshold. Tentative matches skip automatic value highlighting. Open Favours in game to verify panel placement, selection, and rescan behavior against the [in-game overlay design](../DESIGN.md#in-game-panels).

For stale catalog data, inspect `poe-overlay.altar-reference` and `item-artwork` in the active [price cache](../../docs/troubleshooting.md#windows-data-locations). The [artwork cache writer](../src/reward_artwork.rs) prepares these files.
