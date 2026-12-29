# Build and release CompanionIO

Run these commands from the repository root on Windows.

## Local test builds

To set up the commit hook and enable automatic rebuilds after commits, run:

```powershell
git config --local core.hooksPath .githooks
git config --local overlay.runAfterCommit true
```

If you use another hook, have it run `scripts/commit-message.mjs`. Follow the [commit checks](AGENTS.md#every-commit).

Run `powershell -NoProfile -File scripts/run-windows.ps1` to build and restart manually. Close any open Settings, Quick Regex, or Loot Filter windows before rebuilding. Run `node scripts/release.mjs --build-version` to see the label embedded in the EXE and shown in Settings, for example `0.4.0-dev+g75c046c`.

## Prepare a Windows package

On a Windows account without CompanionIO installed, run:

```powershell
powershell -NoProfile -File scripts/build-installer.ps1
powershell -NoProfile -File scripts/test-windows-install.ps1
```

Both files are in `PoEOverlay/target/dist`.

- `CompanionIO-Setup.exe` installs for the current user. Interactive Setup asks before installing the bundled WebView2 Runtime if needed. Silent Setup installs it automatically when needed.
- `CompanionIO.exe` is the portable build. It requires WebView2.

The test covers install, reinstall, and uninstall. It checks that preferences survive and that Setup leaves no loose runtime scripts.

### Test an upgrade

Close CompanionIO on a clean interactive Windows test account and run:

```powershell
pwsh -NoProfile -File scripts/build-installer.ps1 -UpgradeFixture
pwsh -NoProfile -File scripts/build-installer.ps1
pwsh -NoProfile -File scripts/test-windows-install.ps1 -PreviousInstaller PoEOverlay/target/upgrade-fixture/CompanionIO-Setup.exe
```

The fixture is version `0.0.0` and uses the candidate's NSIS configuration. You can pass an older Stable installer to `-PreviousInstaller` instead. Delivery tests the fixture and the newest older Stable installer when available.

The test checks that Setup closes the old app, installs the exact candidate EXE, and preserves saved searches, Quick Regex sets and positions, shortcuts, and stash preferences. On interactive Windows it also opens Settings to check the version and saved data. Hosted delivery uses `-SkipSettingsWebView` because the runner did not expose the Settings page to DevTools. See [Windows data locations](docs/troubleshooting.md#windows-data-locations).

In interactive Setup, choose **Do not uninstall** for an in-place upgrade. Setup verifies a backup under `%LOCALAPPDATA%\CompanionIO-UpgradeBackups` before replacing the old app. Look for a `COMPLETE` file in the backup. The upgrade test first blocks backup creation and checks that the installed app and preferences survive. It then retries and verifies the backup contents.

## Publish through GitHub

[CI](.github/workflows/ci.yml) builds the Windows app and runs the Rust, Ritual replay, Settings, browser, and Pages checks on PRs and manual runs. Open the Windows check summary for results. Ritual recognition tests use the checked-in artwork signatures offline.

[CD](.github/workflows/delivery.yml) runs when a push updates `main`, including PR merges. It tests the merged commit, attaches both Windows packages to the run, and deploys the site. Set **GitHub Actions** as the source under **Settings → Pages**. To build the site locally, run `node scripts/build-pages.mjs`.

### Cut a Stable release

Before the first public release, test Setup on clean Windows x64, including a machine without WebView2. Check Settings, price refresh, league switching, browser examples, live overlays, Ritual rerolls, and preferences after an upgrade. Once those checks pass and the repository permissions are ready, set `PUBLISH_WINDOWS_RELEASES` to `true` in the repository variables.

1. Fetch the release tags and run `node scripts/release.mjs`. The highest-impact Conventional Commit sets the bump. Breaking changes bump major from 1.0 onward and minor before 1.0. Features bump minor. Fixes and performance improvements bump patch. Compatibility metadata alone leaves the version unchanged.
2. From a clean tree, run `node scripts/release.mjs --apply` once to update `Cargo.toml` and `Cargo.lock`. Rebuild and test both packages.
3. Squash-merge the release PR with the title `chore(release): vX.Y.Z`. CD tags the tested commit and publishes the installer, portable EXE, and `SHA256SUMS.txt`. Regular merges produce test builds.
4. Check that all three files appear on the GitHub release and that the Pages download links work. Record only the PoE 2 patch you tested, using its exact label from the [official patch notes](https://pathofexile2.com/community/patch-notes). Track this separately from the CompanionIO version.
