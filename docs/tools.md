# CompanionIO tool guides

[Windows setup and interactive examples](https://davidxivii.github.io/perfectLayer/guide.html) · [Troubleshooting](troubleshooting.md)

Start CompanionIO and open Settings from its tray icon, or press **Ctrl+Shift+Space** while Path of Exile 2 is focused. Choose your league in **Overview** and check the price status. Price scans need a **2560 × 1440 client area** measured inside the game window frame. The shortcuts below are defaults and can be changed under **Settings → Shortcuts**.

## Ritual rewards

1. Open **Ritual Favours** and press **Ctrl+Z**.
2. Select a reward in the report to locate its slots in the game grid.
3. To scan a unique reward, hover until its tooltip opens and press **Ctrl+Shift+Z**. Press **Ctrl+Z** again after a reroll to refresh the report.

If a reward or price is missing, see [troubleshooting](troubleshooting.md).

## Stash and inventory prices

1. Open your inventory or stash and press **Ctrl+Z**. The supported layouts use cached quotes.
2. Hover over a priced stack to see its per-item value and total. In **Settings → Stash**, adjust the price threshold and hover display.

Supported tabs and sections include Currency, Ritual, Fragments, Essences, Delirium, Abyss, Breach, Expedition, Runes, Kalguuran Runes, Soul Cores, Idols, and Ancient Augments. Prices are estimates from the selected league. Unsupported layouts and items without matching quotes may show no price.

Choose **Exalted Orb**, **Chaos Orb**, or **Divine Orb** from the picker shown by **Ctrl+Z**, or under **Display currency** in Settings or Item Check. The preference applies to stash and inventory price labels and equipment checks.

The inventory and regular stash grid match known one-cell stack artwork. Items with identical icons can be skipped. Hover a known stack and use **Ctrl+Q** to look up its name from the game's copied item details.

## Equipment price check

- Hover an item in the inventory or stash and press **Ctrl+Q**. CompanionIO copies the English item text and shows the average asking price of up to ten comparable listings from the selected league.
- Skill gems use level and support sockets for comparison. Waystones use tier and waystone drop chance when the copied item lists them. Known currency, essence, omen, and uncut gem prices can come from the local cache.
- Checked prices stay visible as you hover or check other items. The overlay clears them when you close the panel, interact with the game, or switch focus.
- Press **Ctrl+Alt+Q** for Item Check. Use **Included** or **Excluded** for properties such as Armour, Item level, and sockets. Type a minimum or adjust its slider. Checked pseudo stats hide the explicit modifiers they cover. Uncheck the relevant pseudo stats to reveal those modifiers.
- Weapon DPS uses the copied damage ranges and attacks per second. Physical damage is estimated at 20% quality when the item can still be improved. You can include DPS, attack speed, or critical hit chance as separate Trade filters.
- Unique armour starts with a defence filter when available. You can select individual rolls to refine the search. For a Runemastered unique, include **Compare standard base** to price the standard version with the same filters.
- Close Item Check with **Space**, **Esc**, or a click outside the panel. It also closes when you switch to another app.
- **Search listings** and **Open trade search** both use the selected filters plus the copied item’s rarity and corrupted, mirrored, and sanctified states.
- Changing **Display currency** updates the listings and average already shown. When a conversion rate is unavailable, prices can appear in their listed currency.
- Quick and advanced checks share cached listings and cooldowns. If the market pauses searches, wait for the cooldown before trying again. Stash and inventory scans still use their local price cache.

## Runeshaping

1. Open the **Runeshaping** window and press **Ctrl+Z**.
2. Compare the estimates shown beside recognized rewards. Open a trade search when the overlay offers one.
3. Choose a different highlight style under **Settings → Runeshaping** if needed.

Recognition requires Windows English OCR support.

## Quick Regex

1. Organize saved searches into named sets under **Settings → Quick Regex**.
2. With the game focused, press **Ctrl+Shift+R** and choose a set.
3. Click a search to copy it, then paste it into the game's search field.

Sets marked **Show by default** open alongside the picker.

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
