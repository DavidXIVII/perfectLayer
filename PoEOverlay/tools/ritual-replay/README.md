# Replay the Ritual scanner

Replay checks recognized names, footprints, and quantities against a saved capture. Use it to reproduce recognition issues before testing the live overlay.

## Replay a user report

Ask for the original full screenshot with Favours open, ideally an unobscured 2560 × 1440 PNG. Ask for the missed item names, their slots, and the league if available. The image alone is enough to start.

Run from `PoEOverlay` on Windows with stable Rust and the Windows linker. The wrapper builds the replay utility automatically.

```powershell
.\tools\ritual-replay\replay.ps1 -Frame 'screens\capture.png'
```

The same command accepts an unscaled crop that contains the full Favours header and grid with a little margin. Replay searches for the panel at the scanner's native pixel scale. If it cannot find a unique offset and you know where the crop starts in the 2560 × 1440 frame, pass `-CropOrigin '390,175'` using the actual origin. A resized image or an item-only crop can lack the required pixels. Raw BGRA frames must be 2560 × 1440.

Without a league, replay uses the checked-in artwork fixture. For a closer comparison to a live report, pass the capture's league. Replay looks for matching reference rows in `.poe-overlay` first, then in `%LOCALAPPDATA%\CompanionIO\Cache\Prices`. It reads learned artwork from the same directory when available. Use the reporter's catalog snapshot if available.

```powershell
.\tools\ritual-replay\replay.ps1 -Frame 'screens\capture.png' -League 'League from capture' -Focus '407,355,70,70'
.\tools\ritual-replay\replay.ps1 -Frame 'screens\capture.png' -Expected 'screens\capture-expected.tsv'
```

Expectations are optional. Use a TSV matching the capture with one row per item containing its name, x, y, width, height, and quantity. Use `any` when the quantity is unknown, `tentative` for a suggested match, `deferred` for an excluded footprint, or `unknown` to label an unresolved footprint. Add `# complete` on its own line to check for unexpected or duplicate footprints. A mismatch exits with code 1. Save the TSV beside the capture and pass its path with `-Expected`.

## Read the results

- Check `Catalog` first. `Baseline` is the production matcher. `-Mode both` also runs the challenger.
- Add the printed offset to reported x and y to locate a slot in the replay image. Pass canonical `x,y,width,height` to `-Focus` to see occupied cells, candidate scores, and the gap to the next identity. The first cell is at `(407, 355)` with about 70 pixels between cells.
- Use the final list for accepted, tentative, deferred, and unresolved results. Focus candidates are provisional. `Defer: true` describes the board mode. `count=None` means the quantity is unknown.

## Turn a finding into a fix

| Replay result | Check in the app |
| --- | --- |
| Panel not located or grid not detected | First verify the screenshot scale, crop, and header. If a native, unobscured capture still fails, inspect `favours_visible` and `scan_aligned` in [the scanner](../../src/ritual_altar.rs). If the same capture works in replay, check the pixels and client offset passed by `scan_rewards` in [the live app](../../src/main.rs). |
| Too few occupied cells or `footprint skipped` | Look for artwork covering the slot background, an obstruction, or a neighboring accepted match that claimed the cell. Check `occupied_slot` and footprint selection in [the scanner](../../src/ritual_altar.rs). |
| Right footprint, wrong candidate, low similarity, or small gap | Verify the item's name with a tooltip and check its identity, dimensions, and signature in the league catalog. For missing or stale reference data, trace generation in [the artwork cache writer](../../src/reward_artwork.rs). For a valid reference with a repeatable mismatch, inspect `identify` or `reference_matches` in [the scanner](../../src/ritual_altar.rs). Keep a close lookalike in the regression test before changing acceptance rules. |
| Incorrect defer exclusion or quantity | Check the badge and count regions in the capture. Inspect `grey_defer_badge` and `reward_count` in [the scanner](../../src/ritual_altar.rs) and the digit reader in [stack_count.rs](../../src/stack_count.rs). |
| Correct recognition but the overlay is missing the item or shows the wrong price | Check live league selection, price cutoffs, and rendering in the [Ritual troubleshooting guide](../../docs/ritual-handoff.md). |

1. Record the replay command, capture, catalog source, and suspect footprint. When the identity is verified, add an expectation for that footprint. For example, this partial TSV checks the name and ignores the quantity:

   ```text
   Kalandra's Touch	407	355	70	70	any
   ```

2. Reproduce the failure before editing. Add a focused assertion beside the code that failed. [The scanner tests](../../src/ritual_altar.rs) already have `scan_fixture_icons` for catalog matching and examples for occupied cells, shared artwork, and Defer. Use a tooltip-verified sample when a specific artwork variant caused the report.
3. Rerun the same replay with the same capture, catalog, and expectations. Check a similar item or neighboring footprint for false positives. From `PoEOverlay`, run `cargo test --locked` and `cargo build --locked`. If the issue depends on live capture, pricing, or rendering, open Favours in game and repeat the original action with the rebuilt app.

Replay runs production recognition with stubbed overlay drawing types. Live capture, pricing, and rendering require the application.

## Refresh the icon fixture

Refresh the snapshot when a game update adds items or changes artwork, item IDs, footprints, or the signature format. For a live misidentification, keep the old case and add the capture or a tooltip-verified sample so the original failure remains covered. A price-only change needs no refresh. When an existing icon starts failing after a matcher change, investigate that failure before replacing the fixture.

Refresh the app's artwork catalog for the league you want to test, then generate a candidate from its saved reference file. From `PoEOverlay` run:

```powershell
$catalog = "$env:LOCALAPPDATA\CompanionIO\Cache\Prices\poe-overlay.altar-reference"
.\tools\ritual-replay\replay.ps1 -FixtureFrom $catalog -League 'Conquerors of Wraeclast'
git diff --no-index -- tools/ritual-replay/ritual-icon-catalog.tsv target/ritual-icon-catalog.candidate.tsv
```

The command writes a candidate under `target`. Review additions, removals, and identity or footprint changes before replacing the checked-in TSV. Update the expected totals in [the recognition test](../../src/ritual_altar.rs) if coverage changed. Run `cargo test --locked`, then commit the reviewed fixture and any regression cases together. PR CI uses the checked-in snapshot.
