import { $ } from "../dom.js";
import release from "../release-info.json" with { type: "json" };
import { renderPriceStatus } from "./price-status.js";

export function createSettingsPage(overlayVersion) {
  const heading = $("#page-heading");
  const title = $("#title");
  const subtitle = $("#subtitle");
  const shortcut = $("#page-shortcut");
  const market = $("#page-price-status");
  const main = heading.parentElement;
  $("#settings-version").textContent = `PoE 2 ${release.poeVersion} · Overlay${overlayVersion ? ` ${overlayVersion}` : ""}`;

  function render({ page, section, name, description = "", action, keys, embedded = false }) {
    document.body.dataset.view = page;
    main.dataset.page = section;
    heading.hidden = false;
    $("#page").hidden = embedded;
    title.textContent = name;
    subtitle.textContent = description;
    shortcut.hidden = !keys;
    shortcut.textContent = keys;
    shortcut.title = action;
    shortcut.setAttribute("aria-label", keys ? `${action}: ${keys}` : "");
  }

  function focusTitle() {
    main.scrollTop = 0;
    window.scrollTo(0, 0);
    title.focus({ preventScroll: true });
  }

  function paintPriceStatus(status) {
    const overviewMarket = $("#overview-price-status");
    market.parentElement.hidden = Boolean(overviewMarket);
    renderPriceStatus(overviewMarket ?? market, status, { showLabel: Boolean(overviewMarket) });
    market.title = market.textContent;
  }

  return { render, focusTitle, paintPriceStatus };
}
