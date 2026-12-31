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

Close any open Settings, Quick Regex, or Loot Filter windows, then run `powershell -NoProfile -File scripts/run-windows.ps1` to build and restart CompanionIO. Run `node scripts/release.mjs --build-version` to check the version label embedded in the EXE.

Set up the commit hook and optional automatic rebuild from the repository root.

```powershell
git config --local core.hooksPath .githooks
git config --local overlay.runAfterCommit true
```

If you use another hook, have it run `scripts/commit-message.mjs`. Follow the [commit checks](../../AGENTS.md#every-commit).

## Verify changes

```powershell
cargo test --manifest-path PoEOverlay/Cargo.toml --locked
npm test --prefix PoEOverlay/settings-tauri
npm run test:browser --prefix PoEOverlay/settings-tauri
```

For live changes, open the affected Settings page, try the in-game shortcut, and check focus and display scaling.

For Ritual matching changes, run Cargo tests, then use [Ritual Replay](../tools/ritual-replay/README.md) with a labeled capture for new recognition regressions.

For release tooling changes, run `node --test scripts/release.test.mjs` and `node scripts/build-pages.mjs`. Keep CI display names in sync with the [PR test report](../../.github/workflows/pr-test-report.yml).

## Code map

| Area | Entry points |
| --- | --- |
| Game focus, input, and overlay sessions | [Runtime loop](../src/main.rs), [game-window bounds](../src/game_window.rs), and [scan feedback](../src/scan_feedback.rs) |
| Ritual and stash capture | [Panel capture](../src/ritual_tab.rs), [Ritual scan timing and retries](../src/ritual_session.rs), and [Ritual matcher](../src/ritual_altar.rs) |
| Price data and preferences | [Market snapshots](../src/market.rs), [artwork catalog](../src/reward_artwork.rs), [Settings bridge](../src/settings_bridge.rs), and [file storage](../src/storage.rs) |
| Desktop and browser UI | [Tauri entry point](src/mod.rs) and [Settings views](ui/views/) |

For changes to recognition at other window sizes, follow the [capture and live checks](../DESIGN.md#review). To update bundled game data, use the [content refresh guide](../docs/content-refresh.md).

## Artwork references

- Oriath Harbour and The Hideaway artwork from the [PoE2 1.0 press kit](https://pathofexile2.com/fullrelease).
- RitualRune minimap icon, [Scroll of Wisdom](https://poe2db.tw/us/Scroll_of_Wisdom), and [Ritual Tablet](https://poe2db.tw/us/Ritual_Tablet) via [PoE2DB](https://poe2db.tw/Ritual).
- Divine Orb inventory icon from the [PoE2 Wiki](https://www.poe2wiki.net/wiki/File:Divine_Orb_inventory_icon.png).
