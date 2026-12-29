# Repository instructions

## Every commit

1. Review the staged diff and run the relevant checks.
2. Use Conventional Commits for commit messages and squash titles. Use `fix(scope): ...` for compatible fixes and `feat(scope): ...` for compatible features. Mark breaking changes with `!` and a `BREAKING CHANGE:` footer. For changes without release impact, use `refactor`, `docs`, `test`, `build`, `ci`, `chore`, or `style`.
3. Check `git config --get core.hooksPath`. Commit with `.githooks` or another hook that runs `scripts/commit-message.mjs`. Resolve any hook rejection before retrying.
4. After committing, verify the build label and confirm the rebuilt overlay and Settings WebView run. The post-commit hook runs `scripts/run-windows.ps1` when `overlay.runAfterCommit` is enabled. Run the script directly if the hook is disabled or fails. Report any blocker.
5. Run `node scripts/release.mjs` to check the pending version bump. Apply it only when cutting a release.

## Releases

Read the [release guide](RELEASING.md) before setting up Git hooks, changing versions, or packaging the app. GitHub Actions publishes the release downloads.
