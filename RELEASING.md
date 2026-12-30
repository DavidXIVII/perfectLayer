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

The fixture is version `0.0.0` and uses the candidate's NSIS configuration. The Stable workflow tests the newest older Stable installer when available and uses the fixture otherwise.

The test checks that Setup closes the old app, installs the exact candidate EXE, and preserves saved searches, Quick Regex sets and positions, shortcuts, and stash preferences. On interactive Windows it also opens Settings to check the version and saved data. The hosted Stable workflow uses `-SkipSettingsWebView` because the runner did not expose the Settings page to DevTools. See [Windows data locations](docs/troubleshooting.md#windows-data-locations).

In interactive Setup, choose **Do not uninstall** for an in-place upgrade. Setup verifies a backup under `%LOCALAPPDATA%\CompanionIO-UpgradeBackups` before replacing the old app. Look for a `COMPLETE` file in the backup. The upgrade test first blocks backup creation and checks that the installed app and preferences survive. It then retries and verifies the backup contents.

## Publish through GitHub

[PR CI](.github/workflows/ci.yml) builds the Windows app and runs Rust tests, Ritual reward recognition tests, and Settings and loot filter tests, including browser tests. Open the Windows check summary for results.

[Verify main commit](.github/workflows/delivery.yml) compiles the exact commit pushed to `main`, including PR merges. A successful run qualifies that SHA for Stable. The public site deploys as part of a Stable release. Set **GitHub Actions** as the source under **Settings → Pages**. To build the site locally, run `node scripts/build-pages.mjs`.

### Cut a Stable release

Before the first public release, test Setup on clean Windows x64, including a machine without WebView2. Check Settings, price refresh, league switching, browser examples, live overlays, Ritual rerolls, and preferences after an upgrade.

1. Choose the last commit you want to ship and confirm that its **Verify main commit** run passed. Copy the full SHA.
2. Open **Actions → Publish Stable release → Run workflow** on `main` and enter the source SHA. The action uses the latest published Stable release and the Conventional Commits up to your selected commit to calculate the version. Features bump minor, fixes and performance changes bump patch, and breaking changes bump major from 1.0 onward and minor before 1.0. If there is no eligible bump, the workflow stops.
3. The workflow tests the release automation, then creates a commit with the Cargo bump and app changelog on `release/vX.Y.Z`. It builds the download page and verifies the Windows packages in parallel. Package checks cover the portable EXE version and runtime, clean install, reinstall, uninstall, and a running-app upgrade from the previous Stable installer or the upgrade fixture if none is available. Once both jobs pass, the workflow tags the release commit, publishes the installer, portable EXE, and `SHA256SUMS.txt`, then deploys the verified download page. Use **Re-run failed jobs** to retry a failing release job.
4. Check that all three files appear on the GitHub release and that the Pages download links work. Record only the PoE 2 patch you tested, using its exact label from the [official patch notes](https://pathofexile2.com/community/patch-notes). Track this separately from the CompanionIO version.

Repository rules must allow the workflow to create `release/v*` branches and version tags. The release commit records its source SHA so subsequent releases can calculate the bump even though the tag is on the release branch. Keep feature and fix PRs on `main`.

When editing workflows, keep CI display names in sync with [PR test report](.github/workflows/pr-test-report.yml). Stable preparation looks up successful runs by the [main workflow file](.github/workflows/delivery.yml), preserving the SHA eligibility history when its display name changes.
