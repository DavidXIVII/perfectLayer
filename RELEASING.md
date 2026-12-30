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

[PR CI](.github/workflows/ci.yml) builds the Windows app for the Settings preview tests and runs Rust tests, offline Ritual replay, and release and Pages checks. Manual CI runs also run the Settings browser tests. Open the Windows check summary for results.

[Delivery](.github/workflows/delivery.yml) builds the Windows app and runs the full checks when a push updates `main`, including PR merges. The public site deploys as part of a Stable release. Set **GitHub Actions** as the source under **Settings → Pages**. To build the site locally, run `node scripts/build-pages.mjs`.

### Cut a Stable release

Before the first public release, test Setup on clean Windows x64, including a machine without WebView2. Check Settings, price refresh, league switching, browser examples, live overlays, Ritual rerolls, and preferences after an upgrade.

1. Fetch the release tags and run `node scripts/release.mjs`. The highest-impact Conventional Commit sets the bump. Breaking changes bump major from 1.0 onward and minor before 1.0. Features bump minor. Fixes and performance improvements bump patch. Compatibility metadata alone leaves the version unchanged.
2. If `main` requires PRs, run `node scripts/release.mjs --apply` on a clean branch. Open a PR with the Cargo version changes and squash-merge it as `chore(release): vX.Y.Z`. Open **Actions → Cut Stable release → Run workflow** and choose `main` to tag that commit. If the workflow has permission to write directly to `main`, it can also create and push the version-bump commit itself. Contributors can merge regular PRs without editing either version file.
3. The same run checks the tagged commit and builds and tests the installer and portable EXE in parallel. When both jobs pass, it publishes the binaries and `SHA256SUMS.txt`, then builds and deploys the site from that same tagged commit. If testing, publishing, or deployment fails after the tag is pushed, use **Re-run failed jobs** on that run.
4. Check that all three files appear on the GitHub release and that the Pages download links work. Record only the PoE 2 patch you tested, using its exact label from the [official patch notes](https://pathofexile2.com/community/patch-notes). Track this separately from the CompanionIO version.

Repository rules must allow the release workflow's `GITHUB_TOKEN` to create the version tag. If the workflow writes directly to `main`, a concurrent update can reject the atomic push. In that case, start a new run from current `main`.
