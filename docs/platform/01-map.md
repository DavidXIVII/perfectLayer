# Stage 1 — Map the current product

[Platform plan](README.md) · Next [Runtime](02-runtime.md)

## Trace one interaction

Start with the Quick Regex shortcut. Follow registration, the selected game window, open and close behavior, saved searches, clipboard writes and position persistence. For each boundary record its caller, data, owner, failure behavior and an observable check. Repeat for a second consumer before extracting shared code.

## Initial evidence

- [Quick Regex](../../PoEOverlay/settings-tauri/src/quick_regex.rs) defines foreground process lookup and lets its own UI retain focus. Document when the picker appears and how it selects an owner.
- [Currency strip](../../PoEOverlay/settings-tauri/src/currency_strip.rs) also calls that lookup. Use it as the second consumer. Each surface may have a different visibility policy.
- [Tauri command registration](../../PoEOverlay/settings-tauri/src/mod.rs) exposes feature commands together. Inventory which commands touch native resources before designing the package boundary.
- [Quick Regex behavior](../../PoEOverlay/docs/quick-regex-search.md) and [Ritual handoff](../../PoEOverlay/docs/ritual-handoff.md) provide starting points for distinguishing search and reward logic from shared facilities.

## Baseline to collect

Run with zero, one and two game windows. Record the active window, shortcut result, panel placement and visibility after switching to Settings, another application and back. Close the owner while the panel is open. Restart and check saved searches, shortcuts and position. Record the build and display scale alongside results. Mark unavailable scenarios as pending.

Trace one Ritual scan separately. Identify where pixels become items and where items become recommendations. Capture belongs to the host, item interpretation to PoE knowledge and recommendations to the companion. Keep single-use logic local until another consumer needs it.

## Exit

Commit the ownership inventory and reproducible baseline with the first extraction proposal. Start with foreground lookup shared by Quick Regex and the strip. Defer changes to persisted data and package loading until the window behavior is reproducible.
