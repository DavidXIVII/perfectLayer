import { $ } from "../dom.js";
import defaults from "../shortcut-defaults.json" with { type: "json" };

const labels = {
  settings: "Open Settings",
  stash: "Show / Hide Stash and Inventory Prices",
  runeshape: "Show / Hide Runeshaping Overlay",
  ritual: "Scan / Refresh Ritual Overlay",
  tooltip: "Scan Ritual unique tooltip",
  quickRegex: "Show / Hide Quick Regex Overlay",
  lootFilter: "Open Loot Filter Editor",
  itemCheck: "Check hovered item price",
  itemAdvanced: "Open detailed item search",
};
const options = ["Ctrl+", "Ctrl+Shift+", "Ctrl+Alt+"].flatMap(prefix =>
  [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", "Space"].map(key => prefix + key));

export function createShortcutsView(desktop, message) {
  let bindings = defaults;
  let saving = false;

  async function load() {
    if (!desktop) return;
    try {
      bindings = await desktop.invoke("overlay_shortcuts");
    } catch (error) {
      message(String(error));
    }
  }

  function render() {
    $("#page").innerHTML = `
      <p>Price overlays can share a shortcut.</p>
      <form id="shortcut-form">
        ${Object.entries(labels).map(([action, label]) => `
          <label for="shortcut-${action}">${label}</label>
          <select id="shortcut-${action}" name="${action}">
            ${options.map(keys => `<option value="${keys}">${keys.replaceAll("+", " + ")}</option>`).join("")}
          </select>`).join("")}
        <div class="toolbar">
          <button class="primary" type="submit" disabled>Save shortcuts</button>
          <p role="status">${desktop ? "" : "Edit shortcuts in the Windows overlay."}</p>
        </div>
      </form>`;
    const form = $("#shortcut-form");
    const submit = form.querySelector("button[type=submit]");
    const status = form.querySelector("[role=status]");
    const selects = [...form.querySelectorAll("select")];
    for (const select of selects) {
      select.value = bindings[select.name];
      select.disabled = !desktop;
    }
    function update() {
      const shared = new Set(["stash", "runeshape", "ritual"].map(action => form.elements[action].value));
      const exclusive = ["settings", "tooltip", "quickRegex", "lootFilter", "itemCheck", "itemAdvanced"].map(action => form.elements[action].value);
      const duplicate = new Set(exclusive).size !== exclusive.length || exclusive.some(keys => shared.has(keys));
      submit.disabled = !desktop || saving || duplicate || selects.every(select => select.value === bindings[select.name]);
      status.textContent = duplicate ? "Only the Stash, Runeshaping, and Ritual toggles can share shortcuts." : "";
    }
    form.addEventListener("change", update);
    form.addEventListener("submit", async event => {
      event.preventDefault();
      if (submit.disabled) return;
      saving = true;
      const next = Object.fromEntries(new FormData(form));
      for (const select of selects) select.disabled = true;
      update();
      try {
        bindings = await desktop.invoke("overlay_shortcuts", { bindings: next });
        message("Shortcuts saved.");
      } catch (error) {
        message(String(error));
      } finally {
        saving = false;
        for (const select of selects) select.disabled = false;
        update();
      }
    });
  }

  return { render, load, keys: action => bindings[action].replaceAll("+", " + "), confirmDiscard: () => !saving };
}
