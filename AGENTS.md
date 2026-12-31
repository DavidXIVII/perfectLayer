# Repository instructions

## Start here

- **Stack.** CompanionIO is a Windows x64 overlay written in Rust 2024 with Win32 APIs and Tauri 2/WebView2. Settings and the browser preview use HTML, CSS, JavaScript, and Vite.
- **Code.** Start in [`PoEOverlay/src`](PoEOverlay/src/) for the native overlay, [`settings-tauri/src`](PoEOverlay/settings-tauri/src/) for Tauri commands, and [`settings-tauri/ui`](PoEOverlay/settings-tauri/ui/) for views and shared components. See the [code map](PoEOverlay/settings-tauri/README.md#code-map) for feature entry points.
- **Design.** Read the [Settings design](DESIGN.md) or [in-game overlay design](PoEOverlay/DESIGN.md) for the surface you're changing. Reuse the shared UI components where they fit.
- **Windows.** Use stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools, WebView2, Node.js 24, and PowerShell. Follow the [development guide](PoEOverlay/settings-tauri/README.md) to build, run, and test.
- **PRs.** Branch from `main`, run the affected checks, and open the PR against `main` using the [PR checklist](.github/pull_request_template.md). Use a Conventional Commit title for a squash merge. List the checks you ran and report anything that requires Windows. Wait for **CI / Windows checks** before merging.

## Every commit

1. Review the staged diff and run the relevant checks.
2. Use Conventional Commits for commit messages and squash titles. Use `fix(scope): ...` for compatible fixes and `feat(scope): ...` for compatible features. Mark breaking changes with `!` and a `BREAKING CHANGE:` footer. For changes without release impact, use `refactor`, `docs`, `test`, `build`, `ci`, `chore`, or `style`.
3. Check `git config --get core.hooksPath`. Commit with `.githooks` or another hook that runs `scripts/commit-message.mjs`. Resolve any hook rejection before retrying.
4. After committing, verify the build label and confirm the rebuilt overlay and Settings WebView run. The post-commit hook runs `scripts/run-windows.ps1` when `overlay.runAfterCommit` is enabled. Run the script directly if the hook is disabled or fails. Report any blocker.
5. Run `node scripts/release.mjs` to check the pending version bump.

## Releases

Follow the [development guide](PoEOverlay/settings-tauri/README.md#run-the-desktop-app) to set up Git hooks and the [release guide](RELEASING.md) to package or publish. GitHub Actions sets the public release version and publishes the downloads.

## Ritual recognition

See [Replay the Ritual scanner](PoEOverlay/tools/ritual-replay/README.md) for diagnosing user screenshots and [Ritual troubleshooting](PoEOverlay/docs/ritual-handoff.md) for live pricing and display issues.
