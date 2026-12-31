# CompanionIO in-game overlay

Use the in-game overlay to surface prices and saved searches without interrupting play. This brief covers the startup notice, price panels, and Quick Regex windows. See the [Settings design](../DESIGN.md) for desktop configuration.

## Visual direction

Pair near-black metal with warm ivory type and thin copper edges. Use the engraved waypoint emblem on the startup notice. Price badges and dense rows use solid backgrounds, simple dividers, and aligned values.

| Role | Starting value |
| --- | --- |
| Overlay surface | Soot black `#171514` |
| Raised or hovered row | Warm charcoal `#26211E` |
| Primary text | Warm ivory `#F2E4D4` |
| Secondary text | Muted fawn `#C8B4A4` |
| Copper edge | `#8F654C`, with a brief `#EDAA78` highlight on startup |
| Ritual row selection | Warm charcoal `#2B2520` across the row |
| Corners | 10–12 logical pixels for panels. Price badges use a smaller radius |

Use serif type for the CompanionIO wordmark and roomier panel titles. Use Segoe UI for controls, tooltips, quantities, and prices. Apply monitor DPI scaling to text, padding, and corners. Keep body text at least 4.5:1 against its panel.

## Startup toast

- Show **CompanionIO** and **Overlay active**.
- Place a dimensional basalt and bronze waystone next to a warm charcoal panel with a fine bronze border and softly rounded corners.
- Left-align the warm ivory, small-cap serif wordmark and the smaller Segoe UI status line. Verify both lines at the actual toast size.
- Center the 312 × 72 logical pixel toast horizontally in the lower part of the game window with space above the bottom HUD. Check it on the login screen and during play.
- Make the text readable on the first frame and hold the toast still while it is read. Move the group down by about 8 logical pixels while fading to transparent over the last 220 ms of its three-second lifetime. Use a static dismissal when Windows animations are disabled.
- Preserve click-through, avoid taking focus, dismiss when the game loses focus, and show once per game window.

## In-game panels

- **Ritual rewards** sits beside Favours. Use the compact brass nameplate, skull, and restrained crimson trim. Sort qualifying rewards by estimated value, wrap long names, and align prices. A selected row fills with warm charcoal. In Favours, center a small gold spark 92% across and 23% down each matching slot. Preserve native Defer badges and keep the Settings preview consistent with these cues.
- **Stash prices** keep the smallest labels readable at a glance. Apply the richer frame treatment to the breakdown, where it has room. Preserve the existing rarity and currency cues and make numbers readable without depending on color.
- **Quick search** uses a compact header and a consistent copy affordance. Confirm a successful copy in the row without resizing or shifting the window. Preserve saved positions, drag behavior, and focus handling.
- **Runeshape prices** share the styling of compact price labels while retaining their identifying cue.

## Review

Capture the login screen and live play at normal and high DPI. Check focus switching, click-through, animation settings, long reward names, scanning, missing prices, and copy feedback. Test Ritual selection with single, grouped, multi-cell, and deferred rewards, then reroll and check that selection clears.

When adding a client size beyond 2560 × 1440, capture unscaled Ritual, stash, and Runeshaping panels with known items. Record client size, display mode, and Windows scaling. Include an empty panel and a non-reward screen to catch false matches. Verify marker placement and clicks after moving or refocusing the game window.
