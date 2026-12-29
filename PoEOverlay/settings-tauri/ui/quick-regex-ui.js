import { createPreviewHost } from "./preview-host.js";
import { writePreviewClipboard } from "./settings-session.js";

const desktop = window.__TAURI_INTERNALS__;
const request = desktop
  ? (action, payload) => desktop.invoke("request", { action, payload })
  : createPreviewHost(writePreviewClipboard);
const panel = window.quickRegexPanel ?? {
  name: "My searches",
  rows: [{ name: "Quantity", query: "quantity of items" }],
};
const title = document.querySelector("h1");
const searches = document.querySelector("#quick-searches");
const status = document.querySelector("#quick-status");
const copyStatus = document.querySelector("#quick-copy-status");
const pickerPreview = !desktop && new URLSearchParams(location.search).has("picker");
if (window.quickRegexPicker || pickerPreview) {
  title.textContent = "Quick Regex";
  const demo = pickerPreview ? [
    { id: "waystones", name: "Waystones", visible: true },
    { id: "ritual", name: "Ritual tablets", visible: false },
  ] : null;
  const renderPicker = rows => {
    const focus = document.activeElement?.dataset.overlay;
    searches.replaceChildren();
    status.hidden = rows.length > 0;
    status.textContent = rows.length ? "" : "Create an overlay in Quick Regex settings.";
    for (const { id, name, visible } of rows) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "quick-overlay-choice";
      button.dataset.overlay = id;
      button.setAttribute("aria-pressed", String(visible));
      const label = document.createElement("span");
      label.textContent = name;
      const action = document.createElement("span");
      action.textContent = visible ? "Hide" : "Show";
      button.append(label, action);
      button.onclick = async () => {
        if (demo) {
          const row = demo.find(row => row.id === id);
          row.visible = !row.visible;
          renderPicker(demo);
          return;
        }
        try {
          await desktop.invoke("toggle_quick_regex_overlay", { id });
        } catch {
          status.textContent = "Could not change overlay visibility.";
          status.hidden = false;
        }
      };
      searches.append(button);
      if (focus === id) button.focus({ preventScroll: true });
    }
  };
  window.updateQuickRegexPicker = renderPicker;
  renderPicker(demo ?? window.quickRegexPicker);
} else {
  title.textContent = panel.name;
  if (!panel.rows.length) {
    status.textContent = "No saved searches in this overlay.";
    status.hidden = false;
  }
  for (const { name, query } of panel.rows) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = name;
    let reset;
    button.onclick = async () => {
      try {
        await request("copy", { query });
        button.textContent = "Copied to clipboard";
        button.dataset.copied = "true";
        copyStatus.textContent = `${name} copied to clipboard.`;
      } catch {
        button.textContent = "Could not copy";
        delete button.dataset.copied;
        copyStatus.textContent = `Could not copy ${name}.`;
      }
      clearTimeout(reset);
      reset = setTimeout(() => {
        button.textContent = name;
        delete button.dataset.copied;
        copyStatus.textContent = "";
      }, 1100);
    };
    searches.append(button);
  }
}

const close = document.querySelector("#close-quick");
close.onclick = () => {
  if (desktop) desktop.invoke("window_action", { action: "close" });
  else location.href = "./preview.html";
};
if (desktop) {
  const header = title.closest("header");
  header.classList.add("quick-drag-handle");
  header.onpointerdown = event => {
    if (event.button === 0 && !event.target.closest("button")) {
      desktop.invoke("window_action", { action: "drag" });
    }
  };
}
