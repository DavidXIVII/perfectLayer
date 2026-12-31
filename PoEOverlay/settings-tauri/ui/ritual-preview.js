import {
  archivedRewardPool, briskwrapReference, formatRitualPrice, guidingPalmReference, itemDisplayText, loadRitualCatalog,
  redbeakSample, rerollRewards, rewardPrice, rewardSourceLinks, summarizeRewards,
} from "./ritual-fixture.js";
import { element } from "./dom.js";
import { statTerms, statToken } from "./ritual-stat-terms.js";
import { addRitualReward, mountRitualRewards, setRitualRewardMark, showRitualMessage } from "./ritual.js";
import { renderPriceStatus } from "./components/price-status.js";
import { listenForPriceCacheChanges, loadBrowserRitualPrices } from "./price-cache.js";

const grid = document.querySelector("#favours");
const tooltip = document.querySelector("#item-info");
const statDetails = document.querySelector("#stat-details");
const reroll = document.querySelector("#reroll");
const analyser = document.querySelector(".identified");
const { rows: prices, clear: clearMarks, caption } = mountRitualRewards(analyser);
const sources = document.querySelector("#reward-sources");
const previewParams = new URLSearchParams(location.search);
const priceStatus = previewParams.has("embedded") ? window.frameElement?.priceStatus : null;
document.documentElement.classList.toggle("settings-embedded", Boolean(priceStatus));
const priceIndicator = document.querySelector("#ritual-price-status");
priceIndicator.hidden = Boolean(priceStatus);
if (!priceStatus) renderPriceStatus(priceIndicator, { checking: true });
if (!previewParams.has("embedded")) document.querySelector(".preview-heading").hidden = false;
let sharedPrices;
let marketLeague;
let rewards = [];
let automaticHighlights = true;
let active;
let pinned = false;
let hoverDismissal;
let statAnchor;
let thresholdFrame;

function dismiss() {
  clearTimeout(hoverDismissal);
  if (statDetails.open) statDetails.close();
  statAnchor = undefined;
  active?.reward.slot.setAttribute("aria-expanded", "false");
  active = undefined;
  pinned = false;
  tooltip.hidden = true;
}

function scheduleHoverDismissal() {
  clearTimeout(hoverDismissal);
  if (!pinned && !statDetails.open) hoverDismissal = setTimeout(dismiss, 180);
}

function placePopup(popup, trigger, beside = false) {
  const anchor = trigger.getBoundingClientRect();
  const gutter = 12;
  const gap = 8;
  const width = popup.offsetWidth;
  const height = popup.offsetHeight;
  const right = anchor.right + gap;
  const leftOfAnchor = anchor.left - width - gap;
  const below = anchor.bottom + gap;
  const above = anchor.top - height - gap;
  let left = anchor.left + (anchor.width - width) / 2;
  let top = below + height <= innerHeight - gutter || above < gutter ? below : above;
  if (beside && right + width <= innerWidth - gutter) {
    left = right;
    top = anchor.top;
  } else if (beside && leftOfAnchor >= gutter) {
    left = leftOfAnchor;
    top = anchor.top;
  }
  popup.style.left = `${Math.max(gutter, Math.min(left, innerWidth - width - gutter))}px`;
  popup.style.top = `${Math.max(gutter, Math.min(top, innerHeight - height - gutter))}px`;
}

function appendStatText(line, text) {
  for (const [index, part] of itemDisplayText(text).split(statToken).entries()) {
    const term = index % 2 ? statTerms[part.toLowerCase()] : undefined;
    if (!term) {
      line.append(index % 2 ? element("b", part) : part);
      continue;
    }
    const control = element("button", part, "stat-term");
    control.type = "button";
    control.setAttribute("aria-haspopup", "dialog");
    control.setAttribute("aria-controls", "stat-details");
    control.onclick = () => {
      clearTimeout(hoverDismissal);
      document.querySelector("#stat-title").textContent = term.title;
      document.querySelector("#stat-description").replaceChildren(
        ...term.explanation.split("\n\n").map(paragraph => element("p", paragraph)),
      );
      statAnchor = control;
      statDetails.showModal();
      placePopup(statDetails, control);
    };
    line.append(control);
  }
}

function appendUniqueDetails(item) {
  if (item.category) tooltip.append(element("p", itemDisplayText(item.category), "item-type"));
  const properties = [...(item.properties ?? [])];
  if (item.limitedTo !== undefined) properties.push(`Limited to: ${item.limitedTo}`);
  if (item.radius) properties.push(`Radius: ${item.radius}`);
  for (const raw of properties) {
    const text = itemDisplayText(raw);
    const property = element("p", "", "property");
    const colon = text.indexOf(":");
    if (colon < 0) property.textContent = text;
    else {
      const value = element("b", text.slice(colon + 1).trim());
      if (item.accentedProperties?.includes(text.slice(0, colon))) value.className = "defence-value";
      appendStatText(property, text.slice(0, colon + 1));
      property.append(" ", value);
    }
    tooltip.append(property);
  }
  if (item.requirements?.length) {
    const requirements = element("p", "Requires: ", "requirements");
    const values = item.requirements.map(value => itemDisplayText(value)
      .replace(/^Level:\s*/, "Level ")
      .replace(/^(Str|Dex|Int):\s*(.+)$/, "$2 $1"));
    requirements.append(element("b", values.join(", ")));
    tooltip.append(requirements);
  }
  for (const name of item.skills ?? []) {
    const skill = element("p", "", "granted-skill");
    if (item.skillIcon) {
      const icon = element("img");
      icon.src = `./art/${item.skillIcon}`;
      icon.alt = "";
      skill.append(icon);
    }
    const skillName = element("span", "", "skill-name");
    appendStatText(skillName, name);
    skill.append("Grants Skill: ", skillName);
    tooltip.append(skill);
  }
  for (const modifiers of [item.implicit, item.explicit, item.utility]) {
    if (!modifiers?.length) continue;
    const group = element("div", "", "modifier-group");
    for (const text of modifiers) {
      const line = element("p", "", "modifier-row");
      appendStatText(line, text);
      group.append(line);
    }
    tooltip.append(group);
  }
}

function showRewardSources(item) {
  const pricedItem = sharedPrices ? { ...item, referenceLeague: undefined } : item;
  sources.replaceChildren(element("span", item.name));
  for (const [label, href] of rewardSourceLinks(pricedItem, marketLeague)) {
    const link = element("a", label);
    link.href = href;
    link.target = "_blank";
    link.rel = "noopener";
    sources.append(link);
  }
  sources.hidden = false;
}

function inspect(reward, pin = false) {
  dismiss();
  const trigger = reward.slot;
  active = { reward, trigger };
  pinned = pin;
  const { item, slot } = reward;
  slot.setAttribute("aria-expanded", "true");
  const header = element("header", "", "item-info-heading");
  const heading = element("h2", item.name);
  if (item.unique) heading.append(element("span", item.type, "base-type"));
  const pinButton = element("button", "Pin", "item-info-pin");
  pinButton.type = "button";
  pinButton.setAttribute("aria-label", "Pin item details");
  pinButton.setAttribute("aria-pressed", String(pin));
  pinButton.onclick = () => {
    clearTimeout(hoverDismissal);
    pinned = !pinned;
    tooltip.toggleAttribute("data-pinned", pinned);
    pinButton.setAttribute("aria-pressed", String(pinned));
    if (pinned) showRewardSources(item);
  };
  header.append(heading, pinButton);
  tooltip.replaceChildren(header);
  if (item.unique) appendUniqueDetails(item);
  else {
    if (item.type === "Omen") tooltip.append(element("p", item.type, "item-type"));
    for (const text of item.info ?? []) {
      const stack = text.replace(/^Stack Size: \d+(?= \/ )/, `Stack Size: ${reward.quantity}`);
      tooltip.append(element("p", stack, "stack"));
    }
    if (item.effects?.length) {
      const effect = element("p", "", "effect");
      appendStatText(effect, item.effects.join("\n"));
      tooltip.append(effect);
    }
  }
  if (item.usage) tooltip.append(element("p", item.usage, "usage"));
  if (item.flavour) tooltip.append(element("p", item.flavour, "flavour"));
  tooltip.toggleAttribute("data-pinned", pin);
  tooltip.toggleAttribute("data-unique", Boolean(item.unique));
  tooltip.hidden = false;
  placePopup(tooltip, trigger, true);
  if (pin) showRewardSources(item);
}

function setMark(reward, marked) {
  reward.marked = marked;
  reward.slot.toggleAttribute("data-marked", marked);
}

function clearAutomaticHighlights() {
  automaticHighlights = false;
  for (const frame of [grid, prices]) {
    for (const highlighted of frame.querySelectorAll("[data-highlighted]")) {
      highlighted.removeAttribute("data-highlighted");
    }
  }
}

function createRewardIcon(item, priority = "auto") {
  const icon = element("img");
  icon.alt = "";
  icon.draggable = false;
  icon.fetchPriority = priority;
  icon.addEventListener("error", () => {
    icon.src = "./art/ritual-rewards-emblem.png";
  }, { once: true });
  icon.src = item.icon.startsWith("https://") ? item.icon : `./art/${item.icon}`;
  return icon;
}

function createSlot(item, [column, row, width = 1, height = 1], id, quantity, icon, deferred) {
  const slot = element("button", "", "favour");
  slot.type = "button";
  slot.setAttribute("aria-label", quantity > 1 ? `${quantity} × ${item.name}` : item.name);
  slot.setAttribute("aria-controls", "item-info");
  slot.setAttribute("aria-expanded", "false");
  slot.toggleAttribute("data-unique", Boolean(item.unique));
  if (deferred) {
    slot.setAttribute("aria-label", `${slot.getAttribute("aria-label")} (deferred)`);
    const badge = element("span", "", "favour-defer");
    badge.setAttribute("aria-hidden", "true");
    slot.append(badge);
  }
  slot.style.setProperty("--slot-columns", width);
  const spark = element("span", "", "ritual-spark");
  spark.setAttribute("aria-hidden", "true");
  slot.append(spark);
  slot.style.gridColumn = `${column} / span ${width}`;
  slot.style.gridRow = `${row} / span ${height}`;
  icon.fetchPriority = "auto";
  slot.append(icon);
  if (quantity > 1) {
    const count = element("span", String(quantity), "favour-quantity");
    count.setAttribute("aria-hidden", "true");
    slot.append(count);
  }
  const reward = {
    item, slot, id, quantity, marked: false, large: width * height > 1,
  };
  slot.onpointerenter = event => {
    if (event.pointerType === "mouse" && !pinned && !statDetails.open) inspect(reward);
  };
  slot.onpointerleave = () => {
    if (active?.reward === reward && !slot.matches(":focus-visible")) scheduleHoverDismissal();
  };
  slot.onfocus = () => {
    if (!pinned && active?.reward !== reward && slot.matches(":focus-visible")) inspect(reward);
  };
  slot.onblur = event => {
    if (!pinned && active?.reward === reward && !tooltip.contains(event.relatedTarget)) dismiss();
  };
  slot.onclick = event => {
    const mouseClick = event.pointerType ? event.pointerType === "mouse" : matchMedia("(hover: hover)").matches;
    if (event.detail === 0 || !mouseClick) inspect(reward, true);
  };
  return reward;
}

function updatePrices() {
  const thresholds = Object.fromEntries(["minimum", "highlight", "hide"].map(id => [
    id, Math.max(0, document.getElementById(id).valueAsNumber || 0),
  ]));
  const cap = document.querySelector("#maximum").valueAsNumber;
  thresholds.maximum = Number.isFinite(cap) ? Math.max(0, cap) : Infinity;
  const { entries, visible, total, unpriced } = summarizeRewards(
    rewards, thresholds, ({ item }) => rewardPrice(item, sharedPrices),
  );
  const visibleSlots = new Set(visible.flatMap(({ rewards }) => rewards));
  for (const { reward, highlighted } of entries) {
    reward.slot.toggleAttribute("data-highlighted", automaticHighlights && highlighted);
    if (reward.marked && !visibleSlots.has(reward)) setMark(reward, false);
  }
  const priced = visible.length - unpriced;
  document.querySelector("#visible-value").textContent = formatRitualPrice({ divine: total });
  caption.textContent = `${priced} priced ${priced === 1 ? "reward type" : "reward types"}`;
  analyser.toggleAttribute("data-compact", visible.length >= 10);
  clearMarks.hidden = !rewards.some(reward => reward.marked)
    && !(automaticHighlights && entries.some(entry => entry.highlighted));
  prices.replaceChildren();
  for (const { reward, rewards: group, price, highlighted, quantity } of visible) {
    const { item, id } = reward;
    const marked = group.every(entry => entry.marked);
    const itemName = quantity > 1 ? `${quantity} × ${item.name}` : item.name;
    const value = formatRitualPrice(price, quantity);
    const detail = quantity > 1 && value !== "—" ? `${formatRitualPrice(price)} each` : "";
    addRitualReward(prices, {
      id, name: itemName, marked, highlighted: automaticHighlights && highlighted,
      icon: createRewardIcon(item), value: value === "—" ? "No live quote" : value,
      detail,
    }, (row, name) => {
      dismiss();
      if (automaticHighlights) clearAutomaticHighlights();
      const picked = !group.every(entry => entry.marked);
      for (const entry of rewards) {
        if (entry.marked) setMark(entry, false);
      }
      for (const previous of prices.querySelectorAll("[data-marked]")) {
        setRitualRewardMark(previous, previous.querySelector(".inspect-reward"), false);
      }
      for (const entry of group) setMark(entry, picked);
      setRitualRewardMark(row, name, picked);
      clearMarks.hidden = !rewards.some(entry => entry.marked);
      if (picked) reward.slot.scrollIntoView({ block: "nearest", inline: "nearest" });
      showRewardSources(item);
    });
  }
  if (!visible.length) showRitualMessage(prices, "No rewards meet these thresholds.");
}

function roll(offer, icons = []) {
  dismiss();
  rewards = offer.map(([item, slot, quantity = 1, deferred = false], id) =>
    createSlot(item, slot, id, quantity, icons[id] ?? createRewardIcon(item), deferred));
  automaticHighlights = true;
  sources.hidden = true;
  grid.replaceChildren(...rewards.map(({ slot }) => slot));
  updatePrices();
}

document.querySelector("#thresholds").oninput = event => {
  if (event.target.id === "highlight") {
    automaticHighlights = true;
    for (const reward of rewards) setMark(reward, false);
  }
  if (thresholdFrame === undefined) {
    thresholdFrame = requestAnimationFrame(() => {
      thresholdFrame = undefined;
      updatePrices();
    });
  }
};
document.querySelector("#ritual-threshold-form").onsubmit = event => event.preventDefault();
clearMarks.onclick = () => {
  clearAutomaticHighlights();
  for (const reward of rewards) if (reward.marked) setMark(reward, false);
  for (const row of prices.querySelectorAll("[data-marked]")) {
    setRitualRewardMark(row, row.querySelector(".inspect-reward"), false);
  }
  clearMarks.hidden = true;
};
tooltip.onpointerenter = () => clearTimeout(hoverDismissal);
tooltip.onpointerleave = scheduleHoverDismissal;
document.addEventListener("click", event => {
  if (statDetails.contains(event.target)) return;
  if (pinned && !tooltip.contains(event.target) && !event.target.closest(".favour")) dismiss();
});
statDetails.addEventListener("click", event => {
  if (event.target === statDetails) statDetails.close();
});
document.addEventListener("keydown", event => {
  if (event.key !== "Escape" || statDetails.open) return;
  if (tooltip.contains(document.activeElement)) active?.trigger.focus({ preventScroll: true });
  dismiss();
});
window.addEventListener("scroll", () => { if (!pinned && !statDetails.open) dismiss(); }, { passive: true });
window.addEventListener("resize", () => {
  if (active && pinned) placePopup(tooltip, active.trigger.isConnected ? active.trigger : active.reward.slot, true);
  else dismiss();
  if (statDetails.open) placePopup(statDetails, statAnchor);
});

async function loadSharedPrices() {
  try {
    const host = previewParams.has("embedded") ? window.parent : window;
    const desktop = host.__TAURI_INTERNALS__;
    if (desktop) return await desktop.invoke("request", { action: "ritual_preview_prices", payload: {} });
    if (previewParams.has("sample")) {
      return {
        league: "Sample",
        exchange: {
          "omen-of-catalysing-exaltation": { divine: 0.223, exalted: 22.3 },
          "omen-of-dextral-exaltation": { divine: 0.088, exalted: 8.8 },
          "omen-of-the-ancients": { divine: 0.072, exalted: 7.2 },
        },
        uniques: {
          "asphyxias-wrath-broadhead-quiver": { divine: 0.09, exalted: 9 },
          "briskwrap-rhoahide-coat": { divine: 0.012, exalted: 1.2 },
        },
      };
    }
    const cache = await loadBrowserRitualPrices();
    return cache?.league && Number.isFinite(cache.updatedAt) && cache.exchange && cache.uniques ? cache : null;
  } catch {
    return null;
  }
}

function showPriceSource(caption) {
  if (!sharedPrices) {
    caption.textContent = "Ritual prices are unavailable.";
    if (!priceStatus) renderPriceStatus(priceIndicator, { unavailable: true });
    return;
  }
  if (previewParams.has("sample") && marketLeague === "Sample") {
    caption.textContent = "Example prices";
    priceIndicator.hidden = true;
    return;
  }
  const link = element("a", "poe.ninja");
  link.href = `https://poe.ninja/poe2/economy/${encodeURIComponent(marketLeague.toLowerCase().replaceAll(" ", ""))}`;
  link.target = "_blank";
  link.rel = "noopener";
  caption.replaceChildren(`${marketLeague} · `, link, " cache");
  if (!priceStatus) {
    renderPriceStatus(priceIndicator, {
      updated_at: sharedPrices.updatedAt,
      incomplete: sharedPrices.incomplete,
    });
  }
}

async function loadPool() {
  const priceSource = document.querySelector("#price-source");
  const initialPrices = loadSharedPrices();
  try {
    const catalog = await loadRitualCatalog();
    marketLeague = catalog.league;
    const small = archivedRewardPool(catalog);
    const samples = new Map([
      ["guiding-palm-of-the-eye-shrine-sceptre", guidingPalmReference],
      ["briskwrap-rhoahide-coat", briskwrapReference],
    ]);
    const redbeak = catalog.uniques.find(item => item.sourceId === "redbeak-shortsword");
    if (redbeak) samples.set(redbeak.sourceId, redbeakSample(redbeak));
    const uniques = catalog.uniques.map(item => {
      const sample = samples.get(item.sourceId);
      return sample ? {
        ...sample, icon: item.icon, sourceId: item.sourceId, marketSection: item.marketSection,
      } : item;
    });
    const referenceId = {
      "guiding-palm": "guiding-palm-of-the-eye-shrine-sceptre",
      briskwrap: "briskwrap-rhoahide-coat", redbeak: "redbeak-shortsword",
    }[previewParams.get("reference")];
    const sample = samples.get(referenceId);
    const original = catalog.uniques.find(item => item.sourceId === referenceId);
    const reference = sample && original ? { ...sample, icon: original.icon, sourceId: referenceId } : undefined;
    const candidates = reference ? uniques.filter(item => item.name !== reference.name) : uniques;
    const items = new Map([...catalog.small, ...catalog.uniques].map(item => [item.sourceId, item]));
    const sampleOffer = [
      ["omen-of-catalysing-exaltation", [1, 2], 1, true],
      ["omen-of-dextral-exaltation", [1, 1], 1, true],
      ["omen-of-dextral-exaltation", [1, 3], 1, true],
      ["omen-of-the-ancients", [1, 4], 1, true],
      ["omen-of-the-ancients", [2, 10], 1, false],
      ["asphyxias-wrath-broadhead-quiver", [2, 1, 2, 3], 1, false],
      ["briskwrap-rhoahide-coat", [3, 6, 2, 3], 1, false],
    ].flatMap(([id, ...slot]) => items.has(id) ? [[items.get(id), ...slot]] : []);
    roll(reference || !sampleOffer.length ? rerollRewards(small, candidates, [], reference) : sampleOffer);
    let upcoming;
    const nextOffer = () => {
      const previousLarge = rewards.filter(({ large }) => large)
        .map(({ item }) => item.name);
      return rerollRewards(small, uniques, previousLarge);
    };
    const previewVisible = () => !document.hidden && !window.frameElement?.hidden;
    const prepareNextOffer = () => {
      if (upcoming || !previewVisible()) return;
      const offer = nextOffer();
      const icons = offer.map(([item]) => createRewardIcon(item, "low"));
      for (const icon of icons) void icon.decode().catch(() => {});
      upcoming = { offer, icons };
    };
    const prepareAfterPaint = () => requestAnimationFrame(() => setTimeout(prepareNextOffer, 0));
    reroll.onclick = () => {
      const { offer, icons } = upcoming ?? { offer: nextOffer() };
      upcoming = undefined;
      roll(offer, icons);
      prepareAfterPaint();
    };
    reroll.disabled = false;
    if (reference) inspect(rewards.find(({ item }) => item === reference), true);
    prepareAfterPaint();
    let readingPrices = false;
    const syncPrices = async (request = loadSharedPrices) => {
      if (readingPrices || !previewVisible()) return;
      readingPrices = true;
      try {
        const cache = await request();
        if (!previewVisible()) return;
        const previousPrices = sharedPrices;
        sharedPrices = cache?.league && [cache.exchange, cache.uniques].some(quotes =>
          Object.values(quotes ?? {}).some(quote => quote.divine > 0 || quote.exalted > 0)) ? cache : null;
        if (sharedPrices) marketLeague = sharedPrices.league;
        if (sharedPrices?.revision !== previousPrices?.revision ||
            sharedPrices?.updatedAt !== previousPrices?.updatedAt ||
            sharedPrices?.league !== previousPrices?.league) {
          updatePrices();
          if (pinned && active) showRewardSources(active.reward.item);
        }
        showPriceSource(priceSource);
      } finally {
        readingPrices = false;
      }
    };
    const refresh = () => syncPrices();
    void syncPrices(() => initialPrices);
    const unsubscribe = priceStatus?.subscribe(status => {
      if (!status.refreshing && status.league && (status.league !== sharedPrices?.league ||
          status.updated_at !== sharedPrices?.updatedAt)) refresh();
    });
    if (unsubscribe) window.addEventListener("pagehide", unsubscribe, { once: true });
    window.setInterval(refresh, 60_000);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    window.frameElement?.addEventListener("ritual-preview-shown", () => {
      prepareAfterPaint();
      refresh();
    });
    listenForPriceCacheChanges(refresh);
  } catch {
    priceSource.textContent = "The Ritual preview snapshot could not be loaded.";
    if (!priceStatus) renderPriceStatus(priceIndicator, { unavailable: true });
  }
}

loadPool();
