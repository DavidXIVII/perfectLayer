# Replay the Ritual scanner

Replay checks recognized names, footprints, and quantities against a saved capture. Use it to reproduce recognition issues before testing the live overlay.

Cargo tests reconstruct Ritual slots from 554 signatures in `ritual-icon-catalog.tsv`, covering all 510 cached uniques, 36 Omens, and eight regular tablets from one Conquerors of Wraeclast snapshot. Every icon must resolve to its exact identity and footprint against the full fixture catalog. The suite also checks repeated Exaltation Omens, tooltip-verified artwork, and shared icons that must remain unresolved. The fixture runs offline in Cargo. Its prices are placeholders.

## Build the replay utility

Use Windows with a current stable Rust toolchain and the Windows linker. From the repository root:

```powershell
Set-Location PoEOverlay
.\tools\ritual-replay\build.ps1
```

`build.ps1` compiles the command-line runner and prints the path to `PoEOverlay\target\ritual-replay.exe`. The utility has no Cargo dependencies. `replay.ps1` invokes the same builder automatically, converts the screenshot to BGRA, and runs the executable. Rerun the wrapper after editing the scanner to test the new code.

This directory holds the two entry points, the Rust runner, and the bundled artwork catalog. The runner shares recognition code with the app. Run `cargo test --locked` from `PoEOverlay` for automated recognition coverage.

## Replay a user report

Ask for the original full screenshot with Favours open, ideally an unobscured 2560 × 1440 PNG. Ask for the missed item names, their slots, and the league if available. The image alone is enough to start.

Run from `PoEOverlay` on Windows with Rust installed:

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

This excerpt comes from a focused replay of a fixture image:

```text
Baseline
Add (0, 0) to reported positions to locate them in the replay frame.
Catalog: bundled recognition fixture
Focus 407,355,70,70: 1 occupied cells
  (407, 355, 70, 70) RGB masked=false, center=false: Kalandra's Touch 0.997, gap 0.293
Defer: false
Kalandra's Touch (407, 355, 70, 70) count=Some(1) similarity=0.997
Excluded as deferred: []
Uncertain: []
```

- Check `Catalog` first so you know which artwork the scan used. `Baseline` is the production matcher. `-Mode both` also runs the experimental challenger.
- Bounds are `x,y,width,height` in canonical frame pixels. Add the printed offset to x and y to locate the slot in the replay frame. For example, a crop offset of `(-390, -175)` puts canonical `(407, 355)` at crop pixel `(17, 180)`. With `-CropOrigin`, the replay frame includes the padding.
- Skim the final list for accepted matches, `tentative` suggestions, `Excluded as deferred` footprints, and `Uncertain` outlines. `Defer: true` describes the board mode. `count=None` means the scan did not determine a quantity.
- Replay prints artwork evidence for uncertain regions. For a wrong or missing match, rerun with `-Focus` at the intended footprint. The first cell begins at `(407, 355)` and the grid pitch is about 70 pixels. The focused trace shows how many cells looked occupied, which candidate led each matching pass, and its lead over the closest different identity. The example's RGB score is `0.997` and its lead is `0.293`. These scores are similarities. The acceptance rules vary with the matching pass.
- A candidate in the trace is provisional. Masked, aligned, RGB, chroma, and luminance passes can nominate different items, and the scan can retry alignment. Use the final match list to see what the scan accepted.

## Turn a finding into a fix

| Replay result | Check in the app |
| --- | --- |
| Panel not located or grid not detected | First verify the screenshot scale, crop, and header. If a native, unobscured capture still fails, inspect `favours_visible` and `scan_aligned` in [the scanner](../../src/ritual_altar.rs). If the same capture works in replay, check the pixels and client offset passed by `scan_rewards` in [the live app](../../src/main.rs). |
| Too few occupied cells or `footprint skipped` | Look for artwork covering the slot background, an obstruction, or a neighboring accepted match that claimed the cell. Check `occupied_slot` and footprint selection in [the scanner](../../src/ritual_altar.rs). |
| Right footprint, wrong candidate, low similarity, or small gap | Verify the item's name with a tooltip and check its identity, dimensions, and signature in the league catalog. For missing or stale reference data, trace generation in [the artwork cache writer](../../src/reward_artwork.rs). For a valid reference with a repeatable mismatch, inspect `identify` or `reference_matches` in [the scanner](../../src/ritual_altar.rs). Keep a close lookalike in the regression test before changing acceptance rules. |
| Incorrect defer exclusion or quantity | Check the badge and count regions in the capture. Inspect `grey_defer_badge` and `reward_count` in [the scanner](../../src/ritual_altar.rs) and the digit reader in [stack_count.rs](../../src/stack_count.rs). |
| Correct recognition but the overlay is missing the item or shows the wrong price | Check live league selection, price cutoffs, and rendering in the [Ritual troubleshooting guide](../../docs/ritual-handoff.md). |

A stable icon can produce different sampled pixels when its placement shifts by one pixel or the game draws a tooltip, stack digits, socket marker, or Defer shading over it. The same pixels can also produce a different result with a missing reference or a near-identical candidate in a different catalog.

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

The command writes a candidate under `target`. Review additions, removals, and identity or footprint changes before replacing the checked-in TSV. Update the expected totals in [the recognition test](../../src/ritual_altar.rs) and the snapshot description above if coverage changed. Run `cargo test --locked`, then commit the reviewed fixture and any regression cases together. PR CI always uses the checked-in snapshot.
