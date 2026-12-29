# CompanionIO

CompanionIO is a Windows x64 overlay for Path of Exile 2. It shows stash and Runeshaping prices, identifies Ritual rewards, and keeps saved searches available in game.

## Use CompanionIO

Download **CompanionIO-Setup.exe** from [Windows releases](https://github.com/DavidXIVII/perfectLayer/releases). Setup includes WebView2 for PCs that need it. The portable **CompanionIO.exe** runs on PCs with WebView2 already installed. Live prices need an internet connection. Runeshaping recognition uses Windows English OCR support.

1. Start CompanionIO and click its Windows tray icon to open Settings.
2. In **Overview**, select your league and wait for the price status to show that prices are current.
3. Focus Path of Exile 2 and open the panel you want to scan. Stash, Ritual, and Runeshaping price scans currently require a **2560 × 1440 game window**. The size refers to the area inside the window frame.

| Default shortcut | Action |
| --- | --- |
| Ctrl+Shift+Space | Open Settings while the game is focused |
| Ctrl+Z | Scan the current panel or refresh an open Ritual report |
| Ctrl+Shift+Z | Scan a unique reward while hovering its tooltip in Ritual Favours |
| Ctrl+Shift+R | Open or hide Quick Regex |

Change these bindings under **Settings → Shortcuts**.

Supported stash tabs and sections include Currency, Ritual, Fragments, Essences, Delirium, Abyss, Breach, Expedition, Runes, Kalguuran Runes, Soul Cores, Idols, and Ancient Augments.

See the [troubleshooting guide](docs/troubleshooting.md) for scan failures, price status, and Windows data locations.

## Contribute

| Goal | Guide |
| --- | --- |
| Build, run, or test the desktop app and browser previews | [Development guide](PoEOverlay/settings-tauri/README.md) |
| Review product behavior | [Product brief](PRODUCT.md) |
| Check the visual direction | [Settings design](DESIGN.md) and [in-game design](PoEOverlay/DESIGN.md) |
| Update supported game data | [Content refresh](PoEOverlay/docs/content-refresh.md) |
| Investigate a recognition or search regression | [Ritual scanner diagnosis](PoEOverlay/docs/ritual-handoff.md), [replay and fixture maintenance](PoEOverlay/tools/README.md), and [Quick Regex verification](PoEOverlay/docs/quick-regex-search.md) |
| Prepare a PR or ship a release | [PR checklist](.github/pull_request_template.md) and [release guide](RELEASING.md) |
