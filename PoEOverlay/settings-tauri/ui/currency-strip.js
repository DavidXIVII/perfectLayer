import { createPreviewHost } from "./preview-host.js";

const desktop = window.__TAURI_INTERNALS__;
const host = desktop
  ? (action, payload = {}) => desktop.invoke("request", { action, payload })
  : createPreviewHost();
const strip = document.querySelector("#currencies");
const buttons = [...strip.querySelectorAll("button")];
let currency = "divine";

function select(value) {
  currency = value;
  for (const button of buttons) button.setAttribute("aria-pressed", String(button.dataset.currency === value));
}

for (const button of buttons) button.onclick = async () => {
  const next = button.dataset.currency;
  if (next === currency) return;
  const previous = currency;
  select(next);
  for (const control of buttons) control.disabled = true;
  try {
    await host("select_currency", { currency: next });
  } catch (error) {
    strip.title = String(error);
    select(previous);
  } finally {
    for (const control of buttons) control.disabled = false;
  }
};

select((await host("currency_strip")).currency);
if (desktop) {
  await desktop.invoke("strip_ready");
  let drag;
  strip.oncontextmenu = event => event.preventDefault();
  strip.onpointerdown = event => {
    if (event.button !== 2) return;
    drag = { x: event.screenX, y: event.screenY };
    strip.setPointerCapture(event.pointerId);
    desktop.invoke("drag_strip", { phase: "start", dx: 0, dy: 0 });
  };
  const move = (event, phase) => {
    if (!drag) return;
    desktop.invoke("drag_strip", { phase, dx: event.screenX - drag.x, dy: event.screenY - drag.y });
    if (phase !== "move") drag = undefined;
  };
  strip.onpointermove = event => move(event, "move");
  strip.onpointerup = event => move(event, "end");
  strip.onpointercancel = event => move(event, "cancel");
}
