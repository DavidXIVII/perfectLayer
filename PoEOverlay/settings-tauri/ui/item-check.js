let item = window.__ITEM_CHECK__;
const invoke = (command, payload) => window.__TAURI_INTERNALS__.invoke(command, payload);
const $ = selector => document.querySelector(selector);
const status = $("#status");
const cooldown = $("#cooldown");
const search = $("#search");
const currencyPicker = $("#display-currency");
let displayCurrency = item?.displayCurrency ?? "divine";
currencyPicker.value = displayCurrency;
let retryAt = 0;
let pending = false;
let timer;
let openingTrade = false;
let lastResult;

function addFilter(fieldset, text, selection, minimum, checked, minimumAllowed, {
  badge, supported = true, observedValue = minimum,
} = {}) {
  const row = document.createElement("div");
  row.className = "stat";
  const description = document.createElement("span");
  description.textContent = text;
  if (badge || !supported) {
    const tag = document.createElement("span");
    tag.className = "stat-tag";
    tag.textContent = badge || "Unavailable on Trade";
    description.append(tag);
  }

  let toggle;
  if (selection.property) {
    const property = document.createElement("div");
    property.className = "property-label";
    toggle = document.createElement("button");
    toggle.type = "button";
    toggle.className = "property-inclusion";
    toggle.setAttribute("aria-label", "Include " + text);
    const setIncluded = included => {
      toggle.textContent = included ? "Included" : "Excluded";
      toggle.setAttribute("aria-pressed", String(included));
    };
    setIncluded(Boolean(checked));
    row.isIncluded = () => toggle.getAttribute("aria-pressed") === "true";
    toggle.addEventListener("click", () => setIncluded(!row.isIncluded()));
    property.append(description, toggle);
    row.append(property);
  } else {
    const label = document.createElement("label");
    toggle = document.createElement("input");
    toggle.type = "checkbox";
    toggle.checked = Boolean(checked && supported);
    toggle.disabled = !supported;
    row.isIncluded = () => toggle.checked;
    label.append(toggle, description);
    row.append(label);
  }

  if (Number.isFinite(minimum)) addMinimum(row, toggle, text, selection, minimum, minimumAllowed, observedValue);
  row.selection = selection;
  fieldset.append(row);
  return row;
}

function addMinimum(row, toggle, text, selection, minimum, floor, observedValue) {
  const controls = document.createElement("div");
  controls.className = "minimum-controls";
  const input = document.createElement("input");
  const slider = document.createElement("input");
  const wholeUnits = ["itemLevel", "sockets", "gemLevel", "gemSockets", "mapTier", "mapRevives"].includes(selection.property);
  input.type = "number";
  input.step = wholeUnits ? "1" : "any";
  input.required = true;
  if (floor !== undefined) input.min = floor;
  input.value = minimum;
  input.setAttribute("aria-label", "Minimum " + text);

  slider.type = "range";
  slider.min = floor ?? Math.floor(Math.min(0, minimum * 2));
  slider.max = Math.ceil(Math.max(4, minimum, observedValue) * 1.25);
  slider.step = wholeUnits || [minimum, observedValue].every(Number.isInteger) ? "1" : "0.01";
  slider.value = minimum;
  slider.setAttribute("aria-label", "Adjust minimum " + text);
  row.syncMinimum = () => { input.disabled = slider.disabled = row.hidden || !row.isIncluded(); };
  row.syncMinimum();
  toggle.addEventListener(selection.property ? "click" : "change", row.syncMinimum);
  slider.addEventListener("input", () => { input.value = slider.value; });
  input.addEventListener("input", () => {
    const value = input.valueAsNumber;
    if (!Number.isFinite(value)) return;
    if (value < Number(slider.min) && floor === undefined) slider.min = Math.floor(value);
    if (value > Number(slider.max)) slider.max = Math.ceil(value);
    slider.value = value;
  });
  controls.append(input, slider);
  row.append(controls);
}

function group(label) {
  const element = document.createElement("fieldset");
  const heading = document.createElement("legend");
  heading.textContent = label;
  element.append(heading);
  $("#stats").append(element);
  return element;
}

function configure() {
  $("#stats").replaceChildren();
  $("#name").textContent = item.name;
  const socketCount = item.properties?.find(property => property.key === "sockets")?.value;
  $("#base").textContent = [item.baseType, item.rarity, item.class, item.itemLevel && "Item level " + item.itemLevel,
    Number.isFinite(socketCount) && socketCount + " sockets",
    item.unidentified && "Unidentified"].filter(Boolean).join(" · ");
  const conditions = $("#conditions");
  conditions.replaceChildren();
  for (const [label, state] of [["Corrupted", item.corrupted], ["Mirrored", item.mirrored], ["Sanctified", item.sanctified]]) {
    if (typeof state !== "boolean") continue;
    const group = document.createElement("div");
    const name = document.createElement("dt");
    const value = document.createElement("dd");
    name.textContent = label;
    value.textContent = state ? "Yes" : "No";
    group.append(name, value);
    conditions.append(group);
  }
  conditions.hidden = !conditions.children.length;
  if (item.marketSearch === false) {
    status.textContent = item.cachedQuote ? "" : "No cached price for this item.";
    $("#price-label").textContent = "Cached unit price";
    $(".estimate").hidden = !item.cachedQuote;
    $("#average").textContent = item.cachedQuote ?? "";
    updateAvailability();
    return;
  }
  const properties = (item.properties ?? []).filter(property => property.key !== "sockets");
  if (item.itemLevel || properties.length || item.standardBase) {
    const fieldset = group("Item properties");
    for (const property of properties) {
      const unit = property.key === "criticalChance" ? "%" : "";
      addFilter(fieldset, property.label + " " + property.value + unit, { property: property.key },
        property.minimum, property.checked, 0, {
          observedValue: property.value,
          badge: property.qualityNormalized ? "At 20% quality" : undefined,
        });
    }
    if (item.itemLevel) addFilter(fieldset, "Item level", { property: "itemLevel" }, item.itemLevel, false, 1);
    if (item.standardBase) {
      addFilter(fieldset, "Compare standard base", { property: "standardBase" }, undefined, false);
    }
  }
  if (Number.isFinite(socketCount)) {
    addFilter(group("Sockets"), socketCount + " sockets", { property: "sockets" }, socketCount, false, 0);
  }
  const pseudos = [];
  if (item.totals?.length) {
    const fieldset = group("Pseudo stats");
    for (const stat of item.totals) {
      const unit = stat.key === "pseudo.pseudo_total_elemental_resistance" ? "%" : "";
      const badge = stat.sources > 1 ? "Pseudo ×" + stat.sources : "Pseudo";
      const row = addFilter(fieldset, stat.value + unit + " " + stat.label, { pseudo: stat.key },
        stat.minimum, stat.checked, 0, { badge, observedValue: stat.value });
      pseudos.push({ row, contributors: stat.contributors ?? [] });
    }
  }
  for (const [kind, title] of [
    ["implicit", "Implicit"], ["explicit", "Explicit modifiers"], ["rune", "Augments"],
    ["enchant", "Enchants"], ["fractured", "Fractured"], ["crafted", "Crafted"], ["desecrated", "Desecrated"],
  ]) {
    const entries = item.modifiers.filter(modifier => modifier.kind === kind);
    if (!entries.length) continue;
    const fieldset = group(title);
    for (const modifier of entries) {
      addFilter(fieldset, modifier.text, { index: modifier.index }, modifier.minimum,
        modifier.checked, undefined, { supported: modifier.supported, observedValue: modifier.value });
    }
    if (kind === "explicit") {
      const rows = [...fieldset.querySelectorAll(".stat")];
      const updateVisibility = () => {
        const covered = new Set(pseudos.filter(({ row }) => row.isIncluded()).flatMap(({ contributors }) => contributors));
        for (const row of rows) {
          row.hidden = covered.has(row.selection.index);
          row.syncMinimum?.();
        }
        fieldset.hidden = rows.every(row => row.hidden);
      };
      for (const { row } of pseudos) {
        row.querySelector('input[type="checkbox"]').addEventListener("change", updateVisibility);
      }
      updateVisibility();
    }
  }
}

function updateAvailability() {
  const seconds = Math.max(0, Math.ceil((retryAt - Date.now()) / 1000));
  const marketDisabled = item?.marketSearch === false || pending || seconds > 0;
  search.disabled = marketDisabled;
  $("#trade").disabled = marketDisabled || openingTrade;
  cooldown.hidden = !seconds;
  cooldown.textContent = seconds ? "Trade searches paused · Try again in " + seconds + "s" : "";
  if (!seconds) clearInterval(timer);
}

function renderPrices() {
  if (!lastResult) return;
  const { summary, listings } = lastResult;
  $("#average").textContent = summary?.prices?.[displayCurrency] ?? summary?.average ?? "";
  const rows = $("tbody").rows;
  for (const [index, listing] of listings.entries()) {
    const original = listing.amount + " " + listing.currency;
    const converted = listing.prices?.[displayCurrency];
    const cell = rows[index].cells[0];
    cell.textContent = converted ?? original;
    cell.title = converted ? original : "";
  }
}

function showResults(result) {
  lastResult = result;
  status.textContent = result.listings.length
    ? result.listings.length + (result.cached ? " saved listings" : " matching listings")
    : item.standardBase && !result.standardBase
      ? "No matches for the Runemastered base. Try the standard base or adjust a filter."
      : "No matching listings. Try lowering a minimum or unchecking a modifier.";
  if (result.standardBase && result.listings.length) {
    status.textContent += " for the standard " + result.standardBase + " base";
  }
  $(".estimate").hidden = !result.summary;
  if (!result.summary && result.listings.length) {
    status.textContent += " · Average unavailable for these currencies";
  } else if (result.summary?.count < result.listings.length) {
    status.textContent += " · " + result.summary.count + " included in the average";
  }
  const missing = result.unsupportedModifiers;
  $("#unsupported").hidden = !missing.length;
  $("#unsupported").textContent = missing.length ? "Unable to match these filters: " + missing.join("; ") : "";
  const rows = result.listings.map(listing => {
    const row = document.createElement("tr");
    const date = new Date(listing.listed || undefined);
    const elapsed = Math.max(0, Math.floor((Date.now() - date.getTime()) / 60000));
    const age = isNaN(elapsed) ? "—" : elapsed < 60 ? elapsed + "m ago" :
      elapsed < 1440 ? Math.floor(elapsed / 60) + "h ago" : Math.floor(elapsed / 1440) + "d ago";
    for (const value of ["", listing.seller || "—", age]) {
      row.insertCell().textContent = value;
    }
    return row;
  });
  $("tbody").replaceChildren(...rows);
  renderPrices();
  $("table").hidden = !rows.length;
}

function selectedFilters() {
  return Array.from(document.querySelectorAll(".stat"))
    .filter(row => !row.hidden && row.isIncluded())
    .map(row => {
      const min = row.querySelector('input[type="number"]')?.valueAsNumber;
      return Number.isFinite(min) ? { ...row.selection, min } : row.selection;
    });
}

$("#filters").onsubmit = async event => {
  event.preventDefault();
  if (search.disabled) return;
  const selected = selectedFilters();
  pending = true;
  updateAvailability();
  status.textContent = "Searching listings…";
  try {
    const result = await invoke("item_trade_search", { selected });
    if (result.status === "rate-limited") {
      status.textContent = lastResult ? "Showing previous results." : "Trade limit reached.";
      retryAt = Date.now() + result.retryAfter * 1000;
      clearInterval(timer);
      timer = setInterval(updateAvailability, 250);
    } else {
      showResults(result);
    }
  } catch (error) {
    status.textContent = String(error) + (lastResult ? " Showing previous results." : "");
  } finally {
    pending = false;
    updateAvailability();
  }
};
$("#trade").onclick = async () => {
  if (!$("#filters").reportValidity()) return;
  openingTrade = true;
  updateAvailability();
  try {
    await invoke("open_item_trade", { selected: selectedFilters() });
  } catch (error) {
    status.textContent = String(error);
  } finally {
    openingTrade = false;
    updateAvailability();
  }
};
$("#close").onclick = () => invoke("window_action", { action: "close" });
currencyPicker.onchange = async () => {
  const currency = currencyPicker.value;
  const errorMessage = $("#currency-error");
  errorMessage.hidden = true;
  currencyPicker.disabled = true;
  try {
    await invoke("request", { action: "select_currency", payload: { currency } });
    displayCurrency = currency;
    if (item.marketSearch === false) {
      item = await invoke("item_check_filters");
      configure();
    } else {
      renderPrices();
    }
  } catch (error) {
    currencyPicker.value = displayCurrency;
    errorMessage.textContent = String(error);
    errorMessage.hidden = false;
  } finally {
    currencyPicker.disabled = false;
  }
};
$("#titlebar").onpointerdown = event => {
  if (event.button === 0 && !event.target.closest("button")) void invoke("window_action", { action: "drag" });
};
document.addEventListener("keydown", event => {
  if (event.key !== "Escape" && event.code !== "Space") return;
  event.preventDefault();
  if (!event.repeat) $("#close").click();
});
async function loadFilters() {
  pending = true;
  $("#stats").inert = true;
  updateAvailability();
  status.textContent = "Loading trade stats…";
  try {
    item = await invoke("item_check_filters");
    configure();
    status.textContent = "Choose your filters and search for listings.";
  } catch (error) {
    status.textContent = String(error);
  } finally {
    pending = false;
    $("#stats").inert = false;
    updateAvailability();
  }
}

if (item) {
  configure();
  if (item.marketSearch !== false && item.catalogReady === false) void loadFilters();
}
else {
  status.textContent = "Open Item Check from the in-game shortcut.";
  search.disabled = true;
  currencyPicker.disabled = true;
  $("#trade").disabled = true;
}
