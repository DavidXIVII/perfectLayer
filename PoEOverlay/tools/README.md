# Replay the Ritual scanner

Replay checks recognized names, footprints, and quantities against a saved capture. Use it to reproduce recognition issues before testing the live overlay.

The self-tests reconstruct Ritual slots from 554 signatures in `ritual-icon-catalog.tsv`, covering all 510 cached uniques, 36 Omens, and eight regular tablets from one Conquerors of Wraeclast snapshot. Every icon must resolve to its exact identity and footprint against the full fixture catalog. The suite also checks repeated Exaltation Omens, tooltip-verified artwork, and shared icons that must remain unresolved. The fixture runs offline in Cargo and the replay self-test. Its prices are placeholders.

## Refresh the icon fixture

Refresh the snapshot when a game update adds items or changes artwork, item IDs, footprints, or the signature format. For a live misidentification, keep the old case and add the capture or a tooltip-verified sample so the original failure remains covered. A price-only change needs no refresh. When an existing icon starts failing after a matcher change, investigate that failure before replacing the fixture.

Refresh the app's artwork catalog for the league you want to test, then generate a candidate from its saved reference file. From `PoEOverlay` run:

```powershell
$catalog = "$env:LOCALAPPDATA\CompanionIO\Cache\Prices\poe-overlay.altar-reference"
.\tools\replay-ritual.ps1 -FixtureFrom $catalog -League 'Conquerors of Wraeclast'
git diff --no-index -- tools/ritual-icon-catalog.tsv target/ritual-icon-catalog.candidate.tsv
```

The command writes a candidate under `target`. Review additions, removals, and identity or footprint changes before replacing the checked-in TSV. Update the expected totals in [the recognition test](../src/ritual_altar.rs) and the snapshot description above if coverage changed. Run `cargo test --locked` and `.\tools\replay-ritual.ps1 -SelfTest`, then commit the reviewed fixture and any regression cases together. PR CI always uses the checked-in snapshot.

## Prepare a capture

Run from `PoEOverlay` on Windows with Rust available. Provide a full 2560 × 1440 capture or a raw BGRA frame of that size. For an unscaled image crop, supply `-CropOrigin 'x,y'` to place it in the full frame.

The replay reads `poe-overlay.altar-reference` and `poe-overlay.altar-uniques` from `.poe-overlay` in this directory. Copy the available catalog files from `%LOCALAPPDATA%\CompanionIO\Cache\Prices` if needed. Pass `-League` to match the league recorded in the catalog.

```powershell
.\tools\replay-ritual.ps1 -SelfTest
.\tools\replay-ritual.ps1 -Frame 'screens\capture.png' -League 'League from catalog' -Expected 'tools\ritual-172035.tsv' -Focus '477,636,70,70' -Mode both
```

Use a capture that corresponds to the chosen expectation file. The expectation files are checked in. Provide the matching screenshots or raw frames locally.

## Read the results

- Expectations are tab-separated. Each row records the name, x, y, width, height, and exact quantity. Use `tentative` for suggested matches and `deferred` for excluded footprints.
- Fixtures are partial by default. `# complete` fixtures report unexpected footprints too. A mismatch exits with code 1. Omit `-Expected` to inspect without assertions.
- `-Focus` prints the matching scores and occupancy around one footprint. `-Mode both` compares the production baseline with the experimental challenger.
- Use the [Ritual troubleshooting guide](../docs/ritual-handoff.md) to follow up on price display and live behavior.
