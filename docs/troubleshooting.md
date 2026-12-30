# Troubleshoot CompanionIO

| Symptom | What to check |
| --- | --- |
| Settings shortcut does nothing | Focus Path of Exile 2 or open Settings directly from the CompanionIO tray icon. |
| Price scan reports an unsupported window size | Set the game client area to 2560 × 1440. The message shows the detected width and height. |
| Item is recognized without a price | Check that the selected league matches the game. In Overview, check whether prices are refreshing, stale, or incomplete. |
| Expected Ritual reward is absent | Check the minimum price in Settings → Ritual. For a unique, hover it in Favours until the tooltip opens and press Ctrl+Shift+Z. |
| Runeshaping reports missing English OCR | Install Windows English language support and retry the scan. |

If a problem persists, open **Report a bug** from Settings → Debug or the [GitHub issue form](https://github.com/DavidXIVII/perfectLayer/issues/new?template=bug-report.yml). Include the CompanionIO version, game patch, league, game client size, and steps to reproduce it. For a recognition problem, include a screenshot with the relevant tooltip. Review the Debug output before sharing it.

## Windows data locations

The locations below apply to an installed copy. Portable copies use their own `%LOCALAPPDATA%\CompanionIO-Portable` folder for prices, preferences, and logs. They keep saved searches in its `Regex` subfolder and use a separate WebView profile. Existing shared data stays with the installed profile. Both copies can still open the same Path of Exile 2 filter files when you select them.

In **Settings → Debug**, select **Copy log folder** to find the log for the copy you are running. New entries show their level, UTC Unix time in milliseconds, and Windows process ID. Review the log before sharing excerpts.

| Location | Contents |
| --- | --- |
| `%LOCALAPPDATA%\CompanionIO\Cache\Prices` | Price snapshot, market feeds, price preferences, and recognition catalog |
| `%LOCALAPPDATA%\CompanionIO\Cache\Prices\item-artwork` | Downloaded artwork, thumbnails, signatures, and artwork index |
| `%LOCALAPPDATA%\CompanionIO\shortcuts.json` | Shortcut bindings |
| `%LOCALAPPDATA%\CompanionIO\overlay.log` | Debug log |
| `%LOCALAPPDATA%\PoEOverlay` | Saved regexes, Quick Regex sets, and picker position |
| `%LOCALAPPDATA%\com.perfectlayer.poeoverlay.settings\settings-webview` | Settings WebView2 profile |

Leave these data files in place during an upgrade.
