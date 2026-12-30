import { $ } from "./dom.js";
import { createPreviewHost } from "./preview-host.js";
import { loadBrowserPriceStatus, refreshBrowserPrices } from "./price-cache.js";

export function writePreviewClipboard(text) {
  if (navigator.clipboard) return navigator.clipboard.writeText(text);
  // The HTTP Tailscale preview has no asynchronous clipboard API.
  const previous = document.activeElement;
  const field = document.createElement("textarea");
  field.value = text;
  field.readOnly = true;
  field.className = "clipboard-buffer";
  document.body.append(field);
  try {
    field.select();
    if (!document.execCommand("copy")) throw new Error("Clipboard unavailable.");
  } finally {
    field.remove();
    previous?.focus({ preventScroll: true });
  }
}

export function createSettingsSession(desktop, onPriceSettingsSettled = () => {}) {
  const state = {};
  let noticeTimeout;
  let applyingPriceSettings = false;
  const activity = {
    get applyingPriceSettings() { return applyingPriceSettings; },
    set applyingPriceSettings(pending) {
      const settled = applyingPriceSettings && !pending;
      applyingPriceSettings = pending;
      if (settled) onPriceSettingsSettled();
    },
  };

  const previewHost = createPreviewHost(writePreviewClipboard, { stale: true });
  const request = async (action, payload) => {
    if (desktop) return desktop.invoke("request", { action, payload });
    if (action === "price_status") {
      return (await loadBrowserPriceStatus()) ?? { ...await previewHost(action, payload), sample: true };
    }
    if (action === "refresh_prices") return (await refreshBrowserPrices()) ?? previewHost(action, payload);
    return previewHost(action, payload);
  };

  function message(text) {
    const notice = $("#notice");
    notice.textContent = text;
    notice.classList.add("show");
    clearTimeout(noticeTimeout);
    noticeTimeout = setTimeout(() => notice.classList.remove("show"), 3500);
  }

  async function call(action, payload = {}) {
    try {
      return await request(action, payload);
    } catch (error) {
      message(String(error));
      throw error;
    }
  }

  async function savePriceSettings(changes, control) {
    if (activity.applyingPriceSettings) return;
    const { price_path, loading_path } = state;
    activity.applyingPriceSettings = true;
    control.disabled = true;
    try {
      await call("apply", { price_path, loading_path, ...changes });
      Object.assign(state, changes);
      message("Settings applied.");
    } finally {
      activity.applyingPriceSettings = false;
      control.disabled = false;
    }
  }

  async function copy(query) {
    try {
      await call("copy", { query });
      message("Copied. Paste into Highlight Items.");
    } catch {
      message("Clipboard unavailable. Try again.");
    }
  }
  async function load(pricePath, loadingPath) {
    Object.assign(state, await call("load", { price_path: pricePath }));
    state.price_path = pricePath;
    state.loading_path = loadingPath;
  }
  return { state, activity, request, call, message, savePriceSettings, copy, load };
}
