# CompanionIO

[![Stable release](https://img.shields.io/github/v/release/DavidXIVII/perfectLayer?label=stable)](https://github.com/DavidXIVII/perfectLayer/releases/latest)
[![Main checks](https://github.com/DavidXIVII/perfectLayer/actions/workflows/delivery.yml/badge.svg?branch=main)](https://github.com/DavidXIVII/perfectLayer/actions/workflows/delivery.yml)

CompanionIO is a Windows overlay for Path of Exile 2. It helps you compare rewards, price items in your stash, and reuse searches while you play.

[Website and interactive demos](https://davidxivii.github.io/perfectLayer/) · [Download Stable](https://github.com/DavidXIVII/perfectLayer/releases/latest/download/CompanionIO-Setup.exe) · [Changelog](CHANGELOG.md)

## Features

- **Ritual rewards** surfaces valuable Favours and helps you find them in the reward grid. [Ritual guide](docs/tools.md#ritual-rewards)
- **Stash prices** shows estimated prices for supported stash items and the value of a stack. [Stash guide](docs/tools.md#stash-prices)
- **Runeshaping** helps you compare reward estimates and open available trade searches. [Runeshaping guide](docs/tools.md#runeshaping)
- **Quick Regex and Regex Builder** help you make, organize, and reuse in-game searches. [Quick Regex guide](docs/tools.md#quick-regex) · [Regex Builder guide](docs/tools.md#regex-builder-and-index)
- **Loot Filter Editor** lets you adjust and test rules before publishing a local filter. [Loot Filter guide](docs/tools.md#loot-filter-editor)

## Getting started

Run **CompanionIO-Setup.exe** on Windows x64. Setup can install WebView2 if needed. The portable EXE requires WebView2 to be installed already. Live price estimates require an internet connection and a supported game panel.

Start CompanionIO, open Settings from the tray icon, and choose your Path of Exile 2 league. See the [tool guides](docs/tools.md) for shortcuts and feature requirements, or [troubleshooting](docs/troubleshooting.md) if a scan fails.

## Contribute

| Goal | Guide |
| --- | --- |
| Start working in the repo | [Contributor and agent guide](AGENTS.md#start-here) |
| Build, run, or test the desktop app and browser previews | [Development guide](PoEOverlay/settings-tauri/README.md) |
| Review product behavior | [Product brief](PRODUCT.md) |
| Check the visual direction | [Settings design](DESIGN.md) and [in-game design](PoEOverlay/DESIGN.md) |
| Update supported game data | [Content refresh](PoEOverlay/docs/content-refresh.md) |
| Investigate a recognition or search regression | [Ritual scanner diagnosis](PoEOverlay/docs/ritual-handoff.md), [replay and fixture maintenance](PoEOverlay/tools/ritual-replay/README.md), and [Quick Regex verification](PoEOverlay/docs/quick-regex-search.md) |
| Prepare a PR or ship a release | [PR checklist](.github/pull_request_template.md) and [release guide](RELEASING.md) |
