# CompanionIO tool guides

[Windows setup and interactive examples](https://davidxivii.github.io/perfectLayer/guide.html) · [Troubleshooting](troubleshooting.md)

Start CompanionIO and open Settings from its tray icon, or press **Ctrl+Shift+Space** while Path of Exile 2 is focused. Choose your league in **Overview** and check the price status. Price scans need a **2560 × 1440 client area** measured inside the game window frame. The shortcuts below are defaults and can be changed under **Settings → Shortcuts**.

## Ritual rewards

1. Open **Ritual Favours** and press **Ctrl+Z**.
2. Select a reward in the report to locate its slots in the game grid.
3. To scan a unique reward, hover until its tooltip opens and press **Ctrl+Shift+Z**. Press **Ctrl+Z** again after a reroll to refresh the report.

The report sorts matching rewards by estimated value. Rewards can be absent when they fall below your Settings threshold, recognition misses them, or the price feed has no matching quote.

## Stash prices

1. Open a supported stash tab or section and press **Ctrl+Z**.
2. Hover over a priced stack to see its per-item value and total. In **Settings → Stash**, adjust the price threshold and hover display.

Supported tabs and sections include Currency, Ritual, Fragments, Essences, Delirium, Abyss, Breach, Expedition, Runes, Kalguuran Runes, Soul Cores, Idols, and Ancient Augments. Prices are estimates from the selected league. Unsupported layouts and items without matching quotes may show no price.

## Runeshaping

1. Open the **Runeshaping** window and press **Ctrl+Z**.
2. Compare the estimates shown beside recognized rewards. Open a trade search when the overlay offers one.
3. Choose a different highlight style under **Settings → Runeshaping** if needed.

Recognition requires Windows English OCR support. If the overlay reports that it is missing, install English language support in Windows and retry. Some rewards have a trade search or an estimate depending on what the scan and price feed can match.

## Quick Regex

1. Organize saved searches into named sets under **Settings → Quick Regex**.
2. With the game focused, press **Ctrl+Shift+R** and choose a set.
3. Click a search to copy it, then paste it into the game's search field.

Sets marked **Show by default** open alongside the picker. Searches are copied as saved for you to paste manually.

## Regex Builder and Index

1. Select **Regex Builder** in Settings and choose Waystones, Tablets, Relics, Vendor items, or Item Crafting.
2. Pick the modifiers or properties you want. Copy the result into the corresponding game search field, or save it under a name.
3. Use **Regex Index** to find, edit, and copy saved searches, or add them to a Quick Regex set.

The builder uses the supported item types and modifiers shown in its menus. Test a query in the game before relying on it for a search.

## Loot Filter Editor

1. Find **Open Loot Filter Editor** under **Settings → Shortcuts** and use its binding.
2. Create a starter filter, import a filter, or select an existing local filter. Edit the rules and use the item test to check which rule matches a sample.
3. Review and publish the draft, then select or reload the filter in Path of Exile 2. Use **Restore backup** if you need the previous saved version.

The item test can stop when it reaches rules that depend on imported filter contents. Check the published filter in game before relying on it.
