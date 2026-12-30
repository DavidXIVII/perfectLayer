import { $ } from "./dom.js";
import { createSettingsSession } from "./settings-session.js";
import { createPriceStatus } from "./price-status.js";
import { createSettingsPage } from "./components/settings-page.js";
import { bindRegexWheel } from "./components/regex-query-box.js";
import { bindTitlebar } from "./components/titlebar.js";
import { createAboutView, previewBuildVersion } from "./views/about.js";
import { createDebugView } from "./views/debug.js";
import { createShortcutsView } from "./views/shortcuts.js";
import { createOverviewView } from "./views/overview.js";
import { createRitualView } from "./views/ritual.js";
import { createStashView } from "./views/stash.js";
import { createRuneshapeView } from "./views/runeshape.js";
import { createTabletSearchView } from "./views/tablet-search.js";
import { createSavedSearchesView } from "./views/saved-searches.js";
import { createQuickRegexView } from "./views/quick-regex.js";

const pages = {
  main: ["Overview"],
  about: ["CompanionIO", "Overlay for Path of Exile 2"],
  debug: ["Settings"],
  shortcuts: ["Settings"],
  ritual: ["Ritual"],
  stash: ["Stash"],
  runeshape: ["Runeshaping"],
  builder: ["Tablet Regex", "Filter tablets by type and modifiers."],
  waystones: ["Waystone Regex", "Filter waystones by tier, properties, and modifiers."],
  relics: ["Relic Regex", "Filter relics by their modifiers."],
  vendor: ["Vendor Regex", "Highlight items with the modifiers you want at vendors."],
  crafting: ["Crafting Regex", "Filter crafting bases and modifiers by item type."],
  library: ["Regex Index", "Manage saved regexes and Quick Regex overlay groups."],
  "regex-edit": ["Regex Builder", "Edit a saved regex."],
};
const pageShortcuts = {
  main: ["Open Settings", "settings"],
  ritual: ["Toggle Ritual prices", "ritual"],
  stash: ["Toggle Stash prices", "stash"],
  runeshape: ["Toggle Runeshaping prices", "runeshape"],
  library: ["Open Quick Regex", "quickRegex"],
  shortcuts: ["Open Settings", "settings"],
  debug: ["Open Settings", "settings"],
};
const desktop = window.__TAURI_INTERNALS__;
const overlayVersion = desktop ? window.__OVERLAY_VERSION__ : await previewBuildVersion();
const pricePages = new Set(["main", "stash", "ritual", "runeshape"]);
let waitingForPriceSave = false;
const session = createSettingsSession(desktop, () => {
  if (waitingForPriceSave) render();
});
const { activity, message } = session;
const priceStatus = createPriceStatus(session);
const shell = createSettingsPage(overlayVersion);
const versionButton = $("#settings-version");
const versionLabel = versionButton.textContent;
const about = createAboutView(overlayVersion, desktop, latest => {
  versionButton.textContent = latest ? `${versionLabel} · Update available` : versionLabel;
});
const overview = createOverviewView(session, desktop, priceStatus);
const ritual = createRitualView(session, priceStatus);
const quickRegex = createQuickRegexView(session);
const savedSearches = createSavedSearchesView(session, quickRegex, navigate, openSavedBuilder);
const shortcuts = createShortcutsView(desktop, message);
const views = {
  main: overview,
  about,
  debug: createDebugView(desktop),
  shortcuts,
  ritual,
  stash: createStashView(session),
  runeshape: createRuneshapeView(session),
  builder: createTabletSearchView(session),
  library: savedSearches,
  "regex-edit": savedSearches.editor,
};
let page = "main";
const modPages = ["waystones", "relics", "vendor", "crafting"];
let loadingModViews;
let navigation = 0;
let unbindRegexWheel;
const settingsButtons = document.querySelectorAll("#nav [data-page], #settings-version");
const regexNav = $("#regex-nav");
const regexButtons = [...regexNav.querySelectorAll("[data-subpage]")];
const settingsNav = $("#settings-nav");
const settingsTabs = [...settingsNav.querySelectorAll("[data-subpage]")];

function loadModViews() {
  loadingModViews ??= import("./views/mod-search.js").then(({ createModSearchView }) => {
    for (const id of modPages) views[id] = createModSearchView(id, session);
  }).catch(error => {
    loadingModViews = undefined;
    throw error;
  });
  return loadingModViews;
}

async function openSavedBuilder(draft, metadata) {
  const request = ++navigation;
  if (modPages.includes(metadata?.page) && !views[metadata.page]) {
    try {
      await loadModViews();
    } catch {
      return request !== navigation;
    }
    if (request !== navigation) return true;
  }
  const view = Object.hasOwn(views, metadata?.page) ? views[metadata.page] : null;
  if (!view?.restore) return false;
  const previous = view.snapshot();
  try {
    view.restore(metadata);
    session.builderEdit = {
      ...draft,
      initialName: draft.name,
      restore: () => view.restore(previous),
      cancel: () => navigate("library"),
      saved: () => navigate("library", true),
    };
    navigate(metadata.page);
    if ($("#regex-query")?.value === draft.query) {
      $("#search-save-form input").focus();
      return true;
    }
  } catch {
    // The exact saved pattern remains editable when a saved form cannot be restored.
  }
  view.restore(previous);
  delete session.builderEdit;
  return false;
}

async function navigate(id, saved = false) {
  const request = ++navigation;
  if (modPages.includes(id) && !views[id]) {
    try {
      await loadModViews();
    } catch {
      if (request === navigation) message("Could not load Regex Builder. Try again.");
      return;
    }
    if (request !== navigation) return;
  }
  if (id === page && activity.applyingPriceSettings && pricePages.has(id)) return;
  if (id === "shortcuts" && page === id) return;
  if (id !== page && views[page].confirmDiscard?.() === false) return;
  if (id !== page && session.builderEdit && page !== "library") {
    const edit = session.builderEdit;
    if (!saved && edit.saving) return;
    const changed = edit.name !== edit.initialName || $("#regex-query")?.value !== edit.query;
    if (!saved && changed && !confirm("Discard changes to this regex?")) return;
    edit.restore();
    delete session.builderEdit;
  }
  if (id !== page && page === "regex-edit") savedSearches.editor.reset();
  page = id;
  render();
  if (page === "about") shell.focusTitle();
}

function render() {
  const [name, description] = pages[page];
  const regexPage = regexButtons.some(button => button.dataset.subpage === page);
  const settingsPage = settingsTabs.some(button => button.dataset.subpage === page);
  const section = settingsPage ? "settings" : regexPage || page === "regex-edit" ? "builder" : page;
  const [action, binding] = pageShortcuts[page] ?? ["", ""];
  shell.render({
    page, section, name, description, action,
    keys: binding ? shortcuts.keys(binding) : "",
    embedded: page === "ritual",
  });
  ritual.setVisible(page === "ritual");
  for (const button of settingsButtons) {
    button.disabled = false;
    if (button.dataset.page === section) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
  views[page].render();
  $("#open-quick-regex").hidden = page !== "library" || !desktop;
  unbindRegexWheel?.();
  unbindRegexWheel = $("#page .regex-query-bar") ? bindRegexWheel($("#page").closest("main")) : undefined;
  waitingForPriceSave = pricePages.has(page) && activity.applyingPriceSettings;
  const pageContent = $("#page-content");
  pageContent.inert = waitingForPriceSave;
  pageContent.setAttribute("aria-busy", String(waitingForPriceSave));
  shell.paintPriceStatus(priceStatus.current);
  regexNav.hidden = !regexPage;
  settingsNav.hidden = !settingsPage;
  for (const button of [...regexButtons, ...settingsTabs]) {
    if (button.dataset.subpage === page) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
}

for (const button of settingsButtons) {
  const page = button.dataset.page;
  button.onclick = () => navigate(page === "builder" ? "waystones" : page === "settings" ? "shortcuts" : page);
}
for (const button of [...regexButtons, ...settingsTabs]) {
  button.onclick = () => navigate(button.dataset.subpage);
}

bindTitlebar(desktop, message);
$("#open-quick-regex").onclick = async () => {
  try {
    await session.call("open_quick_regex");
    message("Return to Path of Exile 2 to open Quick Regex.");
  } catch {
    // The Settings session reports request errors.
  }
};
priceStatus.subscribe(shell.paintPriceStatus);
function updateVisiblePriceStatus() {
  if (!document.hidden) void priceStatus.update();
}
setInterval(updateVisiblePriceStatus, 15_000);
document.addEventListener("visibilitychange", updateVisiblePriceStatus);

try {
  await Promise.all([session.load(window.__SETTINGS_PRICE__ || "", window.__SETTINGS_LOADING__ || ""), shortcuts.load()]);
  const example = new URLSearchParams(location.search).get("page");
  if (!desktop && example === "windows") page = "library";
  else if (!desktop && modPages.includes(example)) {
    await loadModViews();
    page = example;
  }
  else if (!desktop && example && example !== "regex-edit" && Object.hasOwn(views, example)) page = example;
  render();
  priceStatus.update();
  if (desktop) {
    void about.checkUpdate();
    session.request("refresh_leagues", { price_path: session.state.price_path })
      .then(overview.updateLeagues)
      .catch(() => {});
  }
} catch {
  $("#page").textContent = "Could not load overlay settings.";
}
