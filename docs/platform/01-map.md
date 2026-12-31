# Stage 1 — Map the current product

[Platform plan](README.md) · Next [Runtime](02-runtime.md)

1. Trace the [Quick Regex shortcut](../../PoEOverlay/settings-tauri/src/quick_regex.rs) through window selection, picker visibility, clipboard, and saved positions. Compare window lookup and focus behavior with the [currency strip](../../PoEOverlay/settings-tauri/src/currency_strip.rs).
2. Record the build, display scale, active window, shortcut result, and panel placement with zero, one, and two game windows. Switch to Settings and another app, close the owner, then restart and check saved searches, shortcuts, and position. Mark unavailable cases as pending.
3. Identify [Tauri commands](../../PoEOverlay/settings-tauri/src/mod.rs) that touch native resources. Trace a [Ritual scan](../../PoEOverlay/docs/ritual-handoff.md) to distinguish capture, item recognition, and reward advice.

Commit the baseline and ownership notes before extracting foreground lookup. Leave storage and package loading for later stages.
