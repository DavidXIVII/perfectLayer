// Standalone design study. All listings, characters and conversion rates are fictional.
const $ = selector => document.querySelector(selector);
const art = "../../PoEOverlay/settings-tauri/ui/art/";
const icons = {
  divine: art + "stash-divine.png", chaos: art + "stash-chaos.png", exalted: art + "stash-exalted.png",
  flames: "items/fireessence.webp", battle: "items/attackessence.webp", electricity: "items/lightningessence.webp",
  whittling: "items/whittling.webp", light: "items/light.webp", gambling: "items/gambling.webp",
};
const stacks = {
  divine: ["Divine Orb", 100], chaos: ["Chaos Orb", 1], exalted: ["Exalted Orb", 0.25],
  flames: ["Essence of Flames", 8], battle: ["Essence of Battle", 5], electricity: ["Essence of Electricity", 11],
  whittling: ["Omen of Whittling", 320], light: ["Omen of Light", 65], gambling: ["Omen of Gambling", 12],
};
// Each row holds item level, implicit roll and five explicit rolls, in display order.
const gear = {
  "gold-ring": ["Doom Coil", "Gold Ring", 1, [
    "Item level", "+#% increased Rarity of Items found", "+# to maximum Life", "+#% to Fire Resistance",
    "+#% to Cold Resistance", "+# to Dexterity", "+# to maximum Mana",
  ]],
  "sapphire-ring": ["Frost Band", "Sapphire Ring", 0.8, [
    "Item level", "+#% to Cold Resistance", "+# to maximum Life", "+#% to Lightning Resistance",
    "+#% to Fire Resistance", "+# to Strength", "+# to maximum Mana",
  ]],
  amulet: ["Tempest Beads", "Stellar Amulet", 1.5, [
    "Item level", "+# to all Attributes", "+# to maximum Life", "+#% to Fire Resistance",
    "+#% to Lightning Resistance", "+# to Intelligence", "+# to maximum Mana",
  ]],
  boots: ["Rift Stride", "Wrapped Sandals", 1.2, [
    "Item level", "+# to Energy Shield", "+# to maximum Life", "#% increased Movement Speed",
    "+#% to Fire Resistance", "+# to Dexterity", "+# to maximum Mana",
  ]],
  helmet: ["Havoc Crest", "Felt Cap", 0.6, [
    "Item level", "+# to Evasion Rating", "+# to maximum Life", "+#% to Cold Resistance",
    "+#% to Fire Resistance", "+# to Dexterity", "+# to maximum Mana",
  ]],
  armour: ["Viper Carapace", "Knight Armour", 2, [
    "Item level", "+# to Strength", "+# to maximum Life", "+#% to Cold Resistance",
    "+#% to Lightning Resistance", "+# to Dexterity", "+# to Armour",
  ]],
  gloves: ["Dire Grasp", "Jewelled Gloves", 0.9, [
    "Item level", "+# to Energy Shield", "+# to maximum Life", "+#% to Cold Resistance",
    "+#% to Fire Resistance", "+# to Intelligence", "+# to maximum Mana",
  ]],
};
const rolls = [82, 14, 96, 35, 32, 21, 58];
const minimums = [80, 12, 85, 30, 28, 18, 50];
const listings = [
  // Asking price in Divines, seller, age and comparable rolls.
  [0.4, "Ember", "2m", [77, 9, 61, 30, 32, 12, 51]],
  [0.6, "Hollow", "12m", [82, 12, 89, 15, 33, 18, 52]],
  [0.8, "Solace", "4m", [81, 10, 93, 34, 19, 20, 32]],
  [1, "AshenVale", "3m", [79, 9, 86, 31, 29, 8, 47]],
  [1, "OriathExile", "7m", [82, 12, 94, 30, 31, 13, 56]],
  [1.1, "Silverthorn", "16m", [80, 8, 91, 32, 34, 22, 21]],
  [1.2, "Duskweaver", "22m", [78, 11, 89, 34, 35, 20, 42]],
  [1.2, "VaalSeeker", "31m", [82, 15, 103, 35, 32, 17, 61]],
  [1.3, "Moonspire", "48m", [81, 9, 92, 35, 36, 19, 59]],
  [1.4, "Wraeclast", "1h", [83, 14, 105, 31, 32, 20, 41]],
  [1.5, "HollowCrown", "1h", [81, 14, 98, 34, 33, 22, 52]],
  [1.6, "RustAndRuin", "2h", [83, 13, 112, 33, 38, 18, 68]],
  [1.7, "Oakbound", "3h", [84, 15, 117, 35, 39, 24, 65]],
  [2.5, "Starfall", "4h", [84, 15, 122, 35, 40, 25, 68]],
];
const slots = {
  stash: [
    ["divine",1,1,7], ["chaos",2,1,18], ["exalted",3,1,20], ["divine",4,1,2],
    ["battle",1,2,6], ["flames",2,2,3], ["electricity",3,2,8], ["flames",4,2,5],
    ["whittling",1,3,2], ["light",2,3,4], ["gambling",3,3,5], ["light",4,3,1],
    ["helmet",6,1,0,2,2], ["armour",8,1,0,2,3], ["sapphire-ring",11,1], ["amulet",12,1],
    ["chaos",1,5,12], ["exalted",2,5,14], ["electricity",3,5,4], ["gambling",4,5,1],
  ],
  inventory: [
    ["boots",1,1,0,2,2], ["gloves",3,1,0,2,2], ["gold-ring",5,1],
    ["divine",8,1,3], ["chaos",9,1,12], ["exalted",10,1,8], ["light",11,1,2], ["whittling",12,1,1],
    ["battle",8,2,4], ["flames",9,2,7], ["electricity",10,2,3], ["gambling",11,2,1],
    ["exalted",1,5,20], ["chaos",2,5,17], ["divine",3,5,2],
  ],
};
let mode;
let selected;
let previous = "scan";
let retryAfter = 0;
let countdown;
const savedListings = new Map();
const quickListings = new Map();
const decimal = n => Number(n.toFixed(2));
const price = chaos => chaos >= 100 ? decimal(chaos / 100) + "d" : chaos + "c";
const defaultFilters = () => minimums.map((n, i) => i >= 2 && i <= 4 ? n : null);
const matches = filters => listings.filter(([, , , stats]) =>
  filters.every((minimum, i) => minimum === null || stats[i] >= minimum)).slice(0, 10);
const mean = (rows, factor) => decimal(rows.reduce((sum, [amount]) => sum + amount * factor, 0) / rows.length);
const icon = name => icons[name] || "items/" + name + ".png";

for (const [board, entries] of Object.entries(slots)) {
  for (const [id, x, y, count, w = 1, h = 1] of entries) {
    const cell = document.createElement("button");
    cell.dataset.id = id;
    cell.dataset.count = count || 1;
    cell.style.gridArea = y + " / " + x + " / span " + h + " / span " + w;
    const name = (stacks[id] || gear[id])[0];
    cell.setAttribute("aria-label", name);
    cell.innerHTML = '<img alt="" src="' + icon(id) + '">' +
      (count ? '<span class="qty">' + count + '</span>' : '') + '<span class="price-marker"></span>';
    $("#" + board).append(cell);
    if (id === "gold-ring") selected = cell;
    cell.onclick = () => {
      selected = cell;
      show(gear[id] ? "quick" : "scan");
      describe(cell);
    };
    cell.onmouseenter = cell.onfocus = () => describe(cell);
    cell.onmouseleave = cell.onblur = () => describe(selected);
  }
}

function describe(cell) {
  const id = cell.dataset.id;
  const count = Number(cell.dataset.count);
  const stack = stacks[id];
  let text;
  if (stack) {
    const units = [["Divine", .01], ["Chaos", 1], ["Exalted", 4]];
    const rows = units.map(([unit, rate]) => {
      const each = stack[1] * rate;
      const amount = n => Number(n.toFixed(4));
      return '<tr><td><img alt="" src="' + icon(unit.toLowerCase()) + '">' + unit +
        '</td><td>' + amount(each) + '</td><td>' + amount(each * count) + '</td></tr>';
    });
    text = '<strong>' + stack[0] + ' × ' + count + '</strong>' +
      '<table><thead><tr><th>Currency</th><th>Each</th><th>Total</th></tr></thead><tbody>' +
      rows.join("") + '</tbody></table>';
  } else if (mode === "quick" && selected === cell) {
    const rows = quickListings.get(id);
    text = '<strong>' + gear[id][0] + ' · ' + gear[id][1] + '</strong>';
    if (rows) text += '<b>' + mean(rows, gear[id][2]) + ' Divine</b> average across ' +
      rows.length + ' listings · Ctrl + Alt + Q to refine';
    if (secondsLeft()) text += (rows ? '<br>Showing saved estimate · ' : '') + waitMessage();
  } else {
    text = '<strong>' + gear[id][0] + ' · ' + gear[id][1] + '</strong>Select gear or press <b>Ctrl + Q</b> for a price estimate.';
  }
  $("#detail").innerHTML = text;
}

function show(next) {
  if (next === "advanced" && mode === next) return;
  if (next === "advanced" && mode !== next) previous = mode || "quick";
  mode = next;
  if (mode !== "scan" && !gear[selected.dataset.id]) selected = $('[data-id="gold-ring"]');
  const advanced = mode === "advanced";
  $("#advanced").hidden = !advanced;
  $("#boards").inert = advanced;
  $("#detail").hidden = advanced;
  document.querySelectorAll("nav [data-mode]").forEach(button => {
    button.setAttribute("aria-pressed", button.dataset.mode === mode);
  });
  for (const cell of document.querySelectorAll(".grid button")) {
    const id = cell.dataset.id;
    const tag = cell.querySelector(".price-marker");
    const quick = selected === cell && mode !== "scan";
    if (quick && !secondsLeft() && !quickListings.has(id)) {
      quickListings.set(id, matches(defaultFilters()));
    }
    const rows = quickListings.get(id);
    cell.classList.toggle("selected", quick);
    tag.hidden = !stacks[id] && !(quick && rows);
    if (tag.hidden) continue;
    tag.textContent = stacks[id] ? price(stacks[id][1]) : mean(rows, gear[id][2]) + "d";
    tag.dataset.currency = tag.textContent.slice(-1);
  }
  if (advanced) renderFilters(savedListings.get(selected.dataset.id)?.filters);
  else describe(selected);
  updateCooldown();
}

function renderFilters(filters = defaultFilters(), runSearch = true) {
  const id = selected.dataset.id;
  const [name, base, , stats] = gear[id];
  $("h1").textContent = name;
  $("#base").textContent = base + "  ·  Rare  ·  Item level " + rolls[0];
  $("#art").src = icon(id);
  for (const group of ["properties","implicit","explicit"]) $("#" + group).replaceChildren();
  stats.forEach((stat, i) => {
    const row = document.createElement("div");
    const label = stat.replace("#", rolls[i]);
    row.className = "mod";
    row.innerHTML = '<label><input type="checkbox">' + label + '</label><input type="number" min="0" max="999">';
    const [toggle, minimum] = row.querySelectorAll("input");
    minimum.setAttribute("aria-label", "Minimum " + label);
    minimum.required = true;
    minimum.value = filters[i] ?? minimums[i];
    toggle.checked = filters[i] !== null;
    minimum.disabled = !toggle.checked;
    toggle.onchange = () => { minimum.disabled = !toggle.checked; };
    $("#" + (i === 0 ? "properties" : i === 1 ? "implicit" : "explicit")).append(row);
  });
  if (runSearch) search();
}

function search() {
  const id = selected.dataset.id;
  if (secondsLeft()) {
    renderListings(savedListings.get(id)?.rows);
    return;
  }
  const filters = Array.from(document.querySelectorAll('input[type="number"]'), input => input.disabled ? null : input.valueAsNumber);
  const rows = matches(filters);
  savedListings.set(id, { filters, rows });
  renderListings(rows);
}

function renderListings(rows) {
  const factor = gear[selected.dataset.id][2];
  const orb = '<img alt="Divine Orb" src="' + icons.divine + '">';
  $("#average").innerHTML = rows?.length ? orb + mean(rows, factor) + ' Divine' : '—';
  $("#count").textContent = rows ? rows.length + (rows.length === 1 ? " listing" : " listings") : "";
  $("#empty").hidden = !rows || rows.length > 0;
  $(".results tbody").innerHTML = (rows ?? []).map(([amount, seller, age]) =>
    '<tr><td>' + orb + decimal(amount * factor) + '</td><td>' + seller + '</td><td>' + age + ' ago</td></tr>').join("");
}

function secondsLeft() {
  return Math.max(0, Math.ceil((retryAfter - Date.now()) / 1000));
}

function waitMessage() {
  return "Trade searches paused · Try again in " + secondsLeft() + "s";
}

function updateCooldown() {
  const waiting = secondsLeft() > 0;
  const status = $("#trade-status");
  status.hidden = !waiting;
  status.textContent = waiting ? waitMessage() +
    (savedListings.has(selected.dataset.id) ? " · Showing previous results" : "") : "";
  $("button[type=submit]").disabled = waiting;
  $("#simulate-limit").disabled = waiting;
  if (!waiting) clearInterval(countdown);
  if (mode === "quick") describe(selected);
}

$("form").onsubmit = event => { event.preventDefault(); search(); };
$("form").onreset = event => {
  event.preventDefault();
  renderFilters(defaultFilters(), false);
  $("#count").textContent = "Filters reset";
};
$("form").oninput = () => { $("#count").textContent = "Filters changed"; };
$("#close").onclick = () => show(previous);
document.querySelectorAll("nav [data-mode]").forEach(button => button.onclick = () => show(button.dataset.mode));
$("#simulate-limit").onclick = () => {
  retryAfter = Date.now() + 15000;
  updateCooldown();
  countdown = setInterval(updateCooldown, 250);
};
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && mode === "advanced") return show(previous);
  if (!event.ctrlKey || event.shiftKey || event.metaKey) return;
  const action = event.code === "KeyQ" ? (event.altKey ? "advanced" : "quick")
    : event.code === "KeyZ" && !event.altKey ? "scan" : null;
  if (!action) return;
  event.preventDefault();
  if (event.repeat) return;
  const hovered = $(".grid button:hover") || $(".grid button:focus");
  if (mode !== "advanced" && hovered && gear[hovered.dataset.id]) selected = hovered;
  show(action);
});
show("advanced");
