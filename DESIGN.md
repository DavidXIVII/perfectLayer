# CompanionIO Settings design

Settings gives players a place to configure pricing and organize searches before returning to the game. See the [product brief](PRODUCT.md) for behavior and the [in-game design](PoEOverlay/DESIGN.md) for live surfaces.

## Layout and controls

- Use dark, artwork-backed navigation, readable warm text, and brass for the active destination and primary actions. Keep regex fields monospaced.
- Open on **Overview**. Keep the navigation order stable. Group **Shortcuts** and **Debug** under **Settings**, and the five search builders under **Regex Builder**.
- Preserve the desktop title bar’s move, resize, minimize, and close controls. Check keyboard focus and Windows scaling at the configured default size of 1440 × 900 and minimum size of 940 × 650.
- Keep labels, inputs, focus rings, and disabled states consistent. Preserve entered values when a save fails.

## Workflows

- **Overview** shows the league, currency, and price freshness. Show progress and failures near the affected control.
- **Ritual** shows a representative Favours grid next to the rewards panel. Use the same selection and locator as the live overlay. Keep threshold controls below the scene. **Apply settings** saves the three live thresholds.
- **Stash** and **Runeshaping** show previews beside the controls that change them.
- **Regex Builder** keeps search filters, results, and generated output easy to compare. Show the 250-character limit and keep copy and save actions visible. In the Tablet builder, required and alternative affixes have independent controls.
- **Regex Index** keeps editing, copying, and deletion accessible. Confirm before discarding an edited draft.
- **Quick Regex** shows named overlays, ordered searches, and which overlays appear by default. Keep temporary visibility and the saved default easy to distinguish.

## Review

Check long labels, empty data, failed saves, and keyboard navigation in both the desktop app and [browser previews](PoEOverlay/settings-tauri/README.md). Verify desktop layout at default and minimum window sizes.
