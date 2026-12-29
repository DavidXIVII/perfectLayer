import { getPriceAge } from "../price-age.js";

const dateDisplay = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

export function describePriceStatus({ updated_at, refreshing, stale_after_seconds, incomplete, checking, unavailable, sample }) {
  if (checking) return { state: "checking", text: "Checking prices…" };
  if (refreshing && !Number.isFinite(updated_at)) return { state: "refreshing", text: "Refreshing…" };
  if (unavailable) return { state: "unavailable", text: "Price status unavailable" };
  if (sample) return { state: "sample", text: "Sample prices" };
  const { elapsed, age, stale } = getPriceAge(updated_at, stale_after_seconds);
  if (elapsed === null) return { state: "unavailable", text: "No prices yet" };
  const state = refreshing ? "refreshing" : incomplete || stale ? "stale" : "current";
  const label = refreshing ? "Refreshing prices" : incomplete ? "Prices incomplete" : stale ? "Prices stale" : "Prices current";
  return { state, text: age, label, updatedAt: updated_at };
}

export function renderPriceStatus(container, status, { showLabel = false } = {}) {
  if (!container) return;
  const { state, text, label, updatedAt } = describePriceStatus(status);
  container.classList.add("price-status");
  container.setAttribute("role", "status");
  container.dataset.state = state;
  const tag = updatedAt === undefined ? "span" : "time";
  let timestamp = container.firstElementChild;
  if (timestamp?.localName !== tag) {
    timestamp = container.ownerDocument.createElement(tag);
    container.replaceChildren(timestamp);
  }
  const display = showLabel && label ? `${label} · ${text}` : text;
  if (timestamp.textContent !== display) timestamp.textContent = display;
  if (updatedAt !== undefined) {
    timestamp.setAttribute("aria-label", `${label}. Last fetch ${text}.`);
    timestamp.title = `${label}. Last fetch ${dateDisplay.format(updatedAt)}.`;
    timestamp.dateTime = new Date(updatedAt).toISOString();
  }
}
