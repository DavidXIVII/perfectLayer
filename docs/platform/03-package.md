# Stage 3 — Package Quick Regex

[Platform plan](README.md) · Next [Desktop guidance](04-guidance.md)

Start with a bundled, trusted package. Verify executable names before migration and preserve existing variants. This is the first loader test manifest.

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

Keep the picker and regex logic in the package. The host supplies a session, the existing shortcut, placement, and clipboard access. Keep the selection available after a failed copy and use the current storage so saved searches still work in Settings and after rollback.

Expose enable and disable in Settings with the current default. Hide and cancel work on suspension. Release windows, shortcuts, and listeners on disable. Restore preferences on re-enable and verify one shortcut opens one picker.

## Exit

Open a saved search through the normal shortcut, copy it, restart and repeat. Disable Quick Regex while open and confirm the currency strip still runs. Exercise a malformed manifest and a denied clipboard request. Keep external package loading closed until stage 5 establishes isolation.
