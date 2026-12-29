# Stage 3 — Package Quick Regex

[Platform plan](README.md) · Next [Desktop guidance](04-guidance.md)

## Proposed local contract

Begin with a bundled, trusted package. This illustrative manifest defines the first loader test. Verify executable names against supported game installations and preserve existing variants during migration.

```json
{
  "schemaVersion": 1,
  "id": "companionio.poe.quick-regex",
  "version": "1.0.0",
  "targets": [{ "process": "PathOfExile.exe" }],
  "entry": "index.html",
  "permissions": ["overlay", "shortcut", "storage", "clipboard.write"]
}
```

The host validates schema version, unique package ID, target syntax, known permissions and an entry contained inside the package. Reject invalid packages individually and surface an actionable error in Settings.

## Migrate one workflow

1. Register the bundled package in Settings with enable and disable controls. Preserve the current default for existing users.
2. On activation, supply a scoped session and the existing shortcut binding. Transfer registration once so one keystroke opens one panel.
3. Keep regex construction, picker content and search selection in the package. Request placement and clipboard writes through the host. Show a failed copy and retain the selected search for retry.
4. Map existing searches and preferences through the current storage implementation. Preserve sharing with Settings. Test with a populated profile and verify rollback can still read it.
5. On suspension hide the surface and cancel pending work. On disable release shortcuts, listeners and windows. On re-enable restore preferences without duplicating handlers.

## Exit

Open a saved search through the normal shortcut, copy it, restart and repeat. Disable Quick Regex while open and confirm the currency strip still runs. Exercise a malformed manifest and a denied clipboard request. Keep external package loading closed until stage 5 establishes isolation.
