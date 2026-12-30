# Develop and test CompanionIO

Run these commands from the repository root. The Windows build uses stable Rust with MSVC, Visual Studio C++ Build Tools, WebView2, Node.js 24, and PowerShell.

## Build and preview

```powershell
cargo build --manifest-path PoEOverlay/Cargo.toml --locked
npm ci --prefix PoEOverlay/settings-tauri
npm run dev --prefix PoEOverlay/settings-tauri
```

The Vite index links to Settings and the overlay demos. Vite reads the local price cache through the latest built EXE. Open `ritual.html?sample` for a priced example using sample data, as on the published site.

## Run the desktop app

Run `powershell -NoProfile -File scripts/run-windows.ps1` to build and restart CompanionIO. See the [tool guides and shortcuts](../../docs/tools.md) and [Windows packaging steps](../../RELEASING.md#prepare-a-windows-package).

## Verify changes

```powershell
cargo test --manifest-path PoEOverlay/Cargo.toml --locked
npm test --prefix PoEOverlay/settings-tauri
npm run test:browser --prefix PoEOverlay/settings-tauri
```

The Vite preview can use a built Windows EXE to load live cache data. For live changes, open the affected Settings page, try the in-game shortcut, and check focus and display scaling.

For Ritual matching changes, run Cargo tests, then use [Ritual Replay](../tools/ritual-replay/README.md) with a labeled capture for new recognition regressions.

For release tooling changes, run `node --test scripts/release.test.mjs` and `node scripts/build-pages.mjs`.

## Code map

| Area | Entry points |
| --- | --- |
| Game focus, input, and overlay sessions | [Runtime loop](../src/main.rs), [game-window bounds](../src/game_window.rs), and [scan feedback](../src/scan_feedback.rs) |
| Ritual and stash capture | [Panel capture](../src/ritual_tab.rs), [Ritual scan timing and retries](../src/ritual_session.rs), and [Ritual matcher](../src/ritual_altar.rs) |
| Price data and preferences | [Market snapshots](../src/market.rs), [artwork catalog](../src/reward_artwork.rs), [Settings bridge](../src/settings_bridge.rs), and [file storage](../src/storage.rs) |
| Desktop and browser UI | [Tauri entry point](src/mod.rs) and [Settings views](ui/views/) |

## Validate game-window sizes

Price recognition currently samples a fixed 2560 × 1440 game layout. To add support for other sizes, capture how the game actually lays out each panel. Use panel anchors to map recognition samples and overlay placement, and validate clicks against the same mapping. Resizing a known capture can test coordinate transforms, while native captures are needed to verify the game's layout and icon rendering.

Start with 1920 × 1080, 2560 × 1440, 3840 × 2160, and one ultrawide size such as 3440 × 1440. Record each capture's client size, game display mode, game UI scale if adjustable, and Windows display scale. Capture Ritual Favours, a supported stash tab, and Runeshaping with known items and expected label positions. Include an empty panel and a non-reward screen to check for false detections. Use windowed and borderless modes and repeat a representative case at 100% and 150% Windows scaling.

Replay saved captures for repeatable recognition checks. Do a live pass for window moves, focus changes, clicks, and marker alignment at each newly supported size. Windows scaling and game client size are separate measurements.

## Ritual preview data

The bundled catalog records item metadata and its source, league, and game version. Desktop and local Vite previews get prices from the local cache. If prices are unavailable, the playground can still reroll and shows missing quotes.

Threshold edits update the preview as you type. **Apply settings** saves the three live thresholds. The preview cap and rerolls apply to the playground. Follow the [content refresh guide](../docs/content-refresh.md) to update bundled game data.

## Artwork references

- Oriath Harbour and The Hideaway artwork from the [PoE2 1.0 press kit](https://pathofexile2.com/fullrelease).
- RitualRune minimap icon, [Scroll of Wisdom](https://poe2db.tw/us/Scroll_of_Wisdom), and [Ritual Tablet](https://poe2db.tw/us/Ritual_Tablet) via [PoE2DB](https://poe2db.tw/Ritual).
- Divine Orb inventory icon from the [PoE2 Wiki](https://www.poe2wiki.net/wiki/File:Divine_Orb_inventory_icon.png).
