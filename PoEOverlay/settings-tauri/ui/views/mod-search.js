import { $, esc } from "../dom.js";
import { bindRegexQueryBox, regexQueryBox } from "../components/regex-query-box.js";
import { waystonePropertyFields } from "../components/waystone-property-fields.js";
import waystoneCatalog from "../waystone-mods.json" with { type: "json" };
import relicCatalog from "../relic-mods.json" with { type: "json" };
import itemCatalog from "../item-search-data.json" with { type: "json" };
import { waystoneQuery, stashSearch, itemClassClause, craftClauses } from "../stash-search.js";

const vendorMods = [
  ["Quality", "y: \\+"], ["Rune sockets", "ts: s"], ["Movement speed", "% increased mov"],
  ["Fire resistance", "re res"], ["Cold resistance", "ld res"],
  ["Lightning resistance", "ng res"], ["Chaos resistance", "os res"],
  ["Maximum life", "\\d to maximum life$"], ["Maximum mana", "\\d to maximum mana$"], ["Spirit", "\\d to spirit$"],
  ["Attack speed", "ck spe"], ["Cast speed", "st spe"], ["Item rarity", "d rari"],
  ["Physical damage", "ysical damage($| to)"], ["Spell damage", "ell.*ge$"],
  ["Increased skill levels", "^\\+.* skills$"],
].map(([text, pattern], id) => ({ id, name: text, text, pattern }));

export function createModSearchView(page, session) {
  const defaultDraft = () => ({
    picks: new Map(),
    match: "all",
    itemClass: "",
    base: "",
    rarity: page === "crafting" ? "rare" : "",
  });
  let draft = defaultDraft();
  let waystoneProperties = {};

  function render() {
    const isWaystone = page === "waystones";
    const isCrafting = page === "crafting";
    const isVendor = page === "vendor";
    const itemGroup = itemCatalog.classes.find(group => group.name === draft.itemClass);
    const mods = isCrafting ? (itemGroup?.mods || []) : isVendor ? vendorMods
      : page === "relics" ? relicCatalog.mods : waystoneCatalog.mods;
    const credit = isCrafting ? itemCatalog.credit : isVendor ? "https://poe2.re/vendor"
      : page === "relics" ? relicCatalog.credit : waystoneCatalog.credit;
    const modsById = new Map(mods.map(mod => [String(mod.id), mod]));
    const modRows = entries => entries.map(mod => `
      <div class="affix-row" data-mod="${mod.id}">
        <span class="affix-copy" id="mod-${mod.id}">${esc(mod.text)}</span>
        <div class="mod-picks" role="group" aria-labelledby="mod-${mod.id}">
          ${[["want", "Want"], ["avoid", "Avoid"]].map(([value, label]) =>
            `<button type="button" data-pick="${value}" aria-pressed="${draft.picks.get(mod.id) === value}">${label}</button>`).join("")}
        </div>
      </div>`).join("");
    const modifierList = isWaystone
      ? [["prefix", "Prefixes"], ["suffix", "Suffixes"]].map(([affix, title]) => `
        <section class="waystone-mod-group" data-mod-group aria-labelledby="waystone-${affix}-heading">
          <h3 id="waystone-${affix}-heading">${title}</h3>
          ${modRows(mods.filter(mod => mod.affix === affix))}
        </section>`).join("")
      : modRows(mods);
    const renderOptions = (values, selected) => values.map(([value, label]) =>
      `<option value="${esc(value)}" ${selected === value ? "selected" : ""}>${esc(label)}</option>`).join("");
    const itemClasses = itemCatalog.classes.map(group => [group.name, group.name]);
    const rarities = isCrafting ? [["rare", "Rare"], ["magic", "Magic"]]
      : [["", "Any rarity"], ["normal", "Normal"], ["magic", "Magic"], ["rare", "Rare"]];
    const placeholder = isWaystone ? "Set a property or choose a mod"
      : isCrafting ? "Choose an item base" : "Choose a filter to start";

    $("#page").innerHTML = `
      ${regexQueryBox(placeholder)}
      ${isCrafting || isVendor ? `<div class="builder-toolbar search-filters">
        <div><label for="search-class">Item class</label>
          <select id="search-class">${renderOptions([["", isCrafting ? "Choose a class" : "Any class"], ...itemClasses], draft.itemClass)}</select>
        </div>
        ${isCrafting ? `<div><label for="search-base">Item base</label>
          <select id="search-base" ${itemGroup ? "" : "disabled"}>${renderOptions([
            ["", "Choose a base"], ...(itemGroup?.bases || []).map(base => [base, base])
          ], draft.base)}</select>
        </div>` : ""}
        <div><label for="search-rarity">Rarity</label>
          <select id="search-rarity">${renderOptions(rarities, draft.rarity)}</select>
        </div>
      </div>` : ""}
        <div class="mod-search-main">
        ${isWaystone ? waystonePropertyFields(waystoneProperties) : ""}
        <section class="catalog" aria-label="Modifiers">
          ${isWaystone ? "<h2>Modifiers</h2>" : ""}
          <div class="mod-controls">
            <div>
              <label for="waystone-filter">Find a mod</label>
              <input id="waystone-filter" type="search" placeholder="Search modifiers" ${mods.length ? "" : "disabled"}>
            </div>
            <div>
              <label for="waystone-match">Match wanted mods</label>
              <select id="waystone-match"><option value="all">All wanted mods</option><option value="any">Any wanted mod</option></select>
            </div>
            <label class="mod-selected"><input id="mod-selected-only" type="checkbox" ${mods.length ? "" : "disabled"}> Selected only</label>
          </div>
          <p id="waystone-selection" role="status"></p>
          <div class="${isWaystone ? "" : "list "}waystone-mods" ${mods.length ? "" : "hidden"}>
            ${modifierList}
          </div>
          <p id="no-waystone-mods" class="empty" ${mods.length ? "hidden" : ""}>${mods.length ? "No matching mods." : "Choose an item class to see its mods."}</p>
          <small>English client · <a href="${credit}" target="_blank" rel="noreferrer">Mod patterns by poe2.re</a></small>
        </section>
      </div>`;

    const panel = $("#page");
    const matchField = $("#waystone-match");
    const filterField = $("#waystone-filter");
    const selectedOnly = $("#mod-selected-only");
    const propertyInputs = [...panel.querySelectorAll("[data-waystone-property]")];
    const rows = [...panel.querySelectorAll("[data-mod]")];
    const modGroups = [...panel.querySelectorAll("[data-mod-group]")];
    const updatePreview = bindRegexQueryBox(panel, session, () => {
      draft = defaultDraft();
      waystoneProperties = {};
      render();
      $("#page [data-search-reset]").focus();
    }, snapshot);
    matchField.value = draft.match;
    if (isCrafting || isVendor) {
      $("#search-class").onchange = event => {
        draft.itemClass = event.target.value;
        draft.base = "";
        if (isCrafting) draft.picks.clear();
        if (isCrafting) {
          render();
          $("#search-class").focus();
        } else updateQuery();
      };
      if (isCrafting) $("#search-base").onchange = event => {
        draft.base = event.target.value;
        updateQuery();
      };
      $("#search-rarity").onchange = event => {
        draft.rarity = event.target.value;
        updateQuery();
      };
    }

    function updateQuery() {
      const wanted = [];
      const avoided = [];
      for (const mod of mods) {
        const pick = draft.picks.get(mod.id);
        if (pick === "want") wanted.push(mod.pattern);
        if (pick === "avoid") avoided.push(mod.pattern);
      }
      const hasMods = wanted.length || avoided.length;
      let query = "";
      let error = "";
      if (isCrafting) {
        query = draft.base
          ? stashSearch(craftClauses(draft.itemClass, draft.base, draft.rarity, itemGroup.bases), wanted, avoided, draft.match)
          : "";
      } else if (isVendor) {
        const required = [];
        if (draft.itemClass) required.push(itemClassClause(draft.itemClass));
        if (draft.rarity) required.push(`^rarity: ${draft.rarity}$`);
        query = stashSearch(required, wanted, avoided, draft.match);
      } else if (page === "relics") {
        query = hasMods ? stashSearch([itemClassClause("Relics")], wanted, avoided, draft.match) : "";
      } else if (isWaystone) {
        if (propertyInputs.some(input => input.validity.badInput)) {
          error = "Enter a whole number for each selected property.";
        } else {
          try {
            query = waystoneQuery(wanted, avoided, draft.match, waystoneProperties);
          } catch (invalidProperty) {
            if (!(invalidProperty instanceof RangeError)) throw invalidProperty;
            error = invalidProperty.message;
          }
        }
      }
      $("#waystone-selection").textContent = `${wanted.length} wanted · ${avoided.length} avoided`;
      updatePreview(query, error);
    }

    propertyInputs.forEach(input => {
      input.oninput = () => {
        waystoneProperties[input.dataset.waystoneProperty] = input.type === "checkbox" ? input.checked : input.value;
        updateQuery();
      };
    });

    function filterRows() {
      const filter = filterField.value.trim().toLowerCase();
      rows.forEach(row => {
        const { id, name = "", text } = modsById.get(row.dataset.mod);
        row.hidden = (selectedOnly.checked && !draft.picks.has(id)) || !`${name} ${text}`.toLowerCase().includes(filter);
      });
      for (const group of modGroups) {
        group.hidden = !group.querySelector("[data-mod]:not([hidden])");
      }
      const empty = $("#no-waystone-mods");
      empty.hidden = rows.some(row => !row.hidden);
      if (rows.length) empty.textContent = selectedOnly.checked && !draft.picks.size ? "No modifiers selected." : "No matching mods.";
    }
    for (const row of rows) {
      const { id } = modsById.get(row.dataset.mod);
      const buttons = [...row.querySelectorAll("[data-pick]")];
      for (const button of buttons) {
        button.onclick = () => {
          const pick = button.dataset.pick;
          if (draft.picks.get(id) === pick) draft.picks.delete(id);
          else draft.picks.set(id, pick);
          for (const choice of buttons) {
            choice.setAttribute("aria-pressed", String(draft.picks.get(id) === choice.dataset.pick));
          }
          updateQuery();
          if (selectedOnly.checked) {
            filterRows();
            if (row.hidden) selectedOnly.focus();
          }
        };
      }
    }
    filterField.oninput = filterRows;
    selectedOnly.onchange = filterRows;
    matchField.onchange = () => {
      draft.match = matchField.value;
      updateQuery();
    };
    updateQuery();
  }
  function snapshot() {
    return { page, fields: { ...draft, picks: [...draft.picks] }, properties: waystoneProperties };
  }

  function restore(saved) {
    draft = { ...defaultDraft(), ...saved.fields, picks: new Map(saved.fields.picks) };
    waystoneProperties = { ...saved.properties };
  }

  return { render, restore, snapshot };
}
