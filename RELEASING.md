# Build and release CompanionIO

## Publish Stable

Ship general-availability releases through GitHub Actions.

1. Copy the full SHA of the commit on `main` you want to ship. Its **Verify main commit** run must have passed.
2. Open **Actions → Cut a Stable release (manual) → Run workflow**, select `main`, and enter the SHA.
3. Check the GitHub release and the public download page. If a job fails, use **Re-run failed jobs**. If the run succeeds without publishing, check the run summary for **No release-worthy commits**.

The workflow sets the version and writes the changelog. **Stable release packages (automatic)** verifies the packages, publishes the release, and deploys the download page. GitHub’s **Draft a new release** button bypasses those checks.

The workflow opens a PR if the Cargo version on `main` is behind the published Stable version. This also works when the run finds no release-worthy commits. Approve the PR’s Windows CI run if GitHub prompts, then merge it once the checks pass.

## Prepare a Windows package

For local package testing, run from the repository root on a Windows account without CompanionIO installed.

```powershell
powershell -NoProfile -File scripts/build-installer.ps1
powershell -NoProfile -File scripts/test-windows-install.ps1
```

The installer and portable EXE are in `PoEOverlay/target/dist`. The test checks clean install, reinstall, uninstall, and preference preservation. Test interactive Setup separately on a clean Windows x64 machine without WebView2 when changing the installer.

### Test an upgrade

Close CompanionIO on a clean interactive Windows test account and run:

```powershell
pwsh -NoProfile -File scripts/build-installer.ps1 -UpgradeFixture
pwsh -NoProfile -File scripts/build-installer.ps1
pwsh -NoProfile -File scripts/test-windows-install.ps1 -PreviousInstaller PoEOverlay/target/upgrade-fixture/CompanionIO-Setup.exe
```

The test checks backup failure recovery, the installed version, and saved preferences. Interactive runs also open Settings. For a manual in-place upgrade, choose **Do not uninstall** and look for a `COMPLETE` file under `%LOCALAPPDATA%\CompanionIO-UpgradeBackups`.

## Release automation setup

Allow the workflow to create `release/v*` branches and version tags. Set **GitHub Actions** as the source under **Settings → Pages**.
Under **Settings → Actions → General → Workflow permissions**, enable **Allow GitHub Actions to create and approve pull requests**. The workflow uses this permission to open the version-sync PR.
