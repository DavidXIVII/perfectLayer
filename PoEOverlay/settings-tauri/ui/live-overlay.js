import { addRitualReward, mountRitualRewards, setRitualRewardMark, showRitualMessage } from "./ritual.js";
import { loadRitualCatalog } from "./ritual-fixture.js";

const surface = new URLSearchParams(location.search).get("surface") ?? "sample";
document.body.dataset.surface = surface;
const stage = document.querySelector("#overlay-stage");
const panel = document.querySelector(".identified");
const outline = document.querySelector("#outline-layer");
const markerLayer = document.querySelector("#marker-layer");
const { rows, clear, caption } = mountRitualRewards(panel);
const pages = document.createElement("div");
pages.id = "ritual-pages";
pages.innerHTML = '<button type="button" aria-label="Previous rewards">‹</button><span></span><button type="button" aria-label="More rewards">›</button>';
panel.append(pages);
const desktop = window.__TAURI_INTERNALS__;
let activeReport;
let receivedFrame = false;
let pendingSelection;
const rewardIcons = new Map();

function sendRitualAction(action) {
  if (activeReport === undefined) return;
  desktop.invoke("ritual_action", { input: { report: activeReport, action } }).catch(console.error);
}

function scaleStage() {
  const scale = surface === "sample" ? Math.min(innerWidth / 1740, (innerHeight - 42) / 1120) : 1 / devicePixelRatio;
  stage.style.transform = `scale(${scale})`;
  stage.style.width = `${innerWidth / scale}px`;
  stage.style.height = `${(innerHeight - (surface === "sample" ? 42 : 0)) / scale}px`;
}

function rewardIcon(pixels, cell) {
  const key = cell?.join(",");
  const cached = rewardIcons.get(key);
  if (cached && pixels.length === cached.pixels.length && pixels.every((pixel, index) => pixel === cached.pixels[index])) {
    return cached.canvas;
  }
  const canvas = document.createElement("canvas");
  const size = Math.sqrt(pixels?.length || 0);
  if (size !== 32 && size !== 64) return canvas;
  canvas.width = canvas.height = size;
  const context = canvas.getContext("2d");
  const bitmap = context.createImageData(size, size);
  const colors = bitmap.data;
  for (let index = 0, offset = 0; index < pixels.length; index++, offset += 4) {
    const pixel = pixels[index];
    colors[offset] = (pixel >>> 16) & 255;
    colors[offset + 1] = (pixel >>> 8) & 255;
    colors[offset + 2] = pixel & 255;
    colors[offset + 3] = 255;
  }
  context.putImageData(bitmap, 0, 0);
  if (key) rewardIcons.set(key, { canvas, pixels });
  return canvas;
}

function renderOutline(groups) {
  outline.replaceChildren();
  for (const [style, cells] of Object.entries(groups ?? {})) {
    for (const [x, y, w, h] of cells) {
      const marker = document.createElement("div");
      const filtered = style === "filtered";
      marker.className = `${filtered ? "reward-outline" : "ritual-spark"} ${style}`;
      marker.style.left = `${x - 407 + (filtered ? w - 15 : w * 0.92)}px`;
      marker.style.top = `${y - 355 + (filtered ? 6 : h * 0.23)}px`;
      if (!filtered) marker.style.width = "13.3px";
      outline.append(marker);
    }
  }
}

function renderMarkers(markers, [left, top]) {
  markerLayer.replaceChildren();
  for (const { style, text = "", bounds: [x, y, width, height], opacity } of markers) {
    const marker = document.createElement("div");
    marker.className = "price-marker";
    marker.dataset.style = style;
    marker.dataset.currency = text.at(-1) ?? "";
    marker.style.left = `${x - left}px`;
    marker.style.top = `${y - top}px`;
    marker.style.width = `${width}px`;
    marker.style.height = `${height}px`;
    marker.style.opacity = opacity / 255;
    if (style === "startup") {
      marker.style.setProperty("--marker-scale", height / 72);
      const [title, status] = text.split("\n");
      const name = document.createElement("b");
      name.textContent = title;
      const message = document.createElement("span");
      message.textContent = status;
      marker.append(name, message);
    } else if (style === "stash-card") {
      const columns = document.createElement("div");
      columns.innerHTML = '<span></span><span></span><span>Each</span><b>Total</b>';
      marker.append(columns);
      text.split("\n").forEach((line, index) => {
        const row = document.createElement("div");
        const [unit, each, total] = line.split("\t");
        const icon = document.createElement("img");
        icon.src = `./art/stash-${["divine", "chaos", "exalted"][index]}.png`;
        icon.alt = "";
        const name = document.createElement("span");
        name.textContent = unit;
        const perItem = document.createElement("span");
        perItem.textContent = each;
        const value = document.createElement("b");
        value.textContent = total;
        row.append(icon, name, perItem, value);
        marker.append(row);
      });
    } else marker.textContent = text;
    markerLayer.append(marker);
  }
}

function renderPanel(ritual) {
  rows.replaceChildren();
  panel.toggleAttribute("data-compact", ritual.count >= 10);
  caption.textContent = ritual.filtered ? `${ritual.filtered} identified below minimum`
    : ritual.count ? `${ritual.priced} priced reward types` : "";
  clear.hidden = !ritual.canClear;
  pages.hidden = ritual.count <= 15;
  if (!pages.hidden) {
    const end = ritual.offset + ritual.rows.length;
    pages.querySelector("span").textContent = `${ritual.offset + 1}–${end} of ${ritual.count}`;
    pages.firstElementChild.disabled = ritual.offset === 0;
    pages.lastElementChild.disabled = end >= ritual.count;
  }

  for (const reward of ritual.rows) {
    const icon = reward.src ? Object.assign(document.createElement("img"), { src: reward.src, alt: "" })
      : rewardIcon(reward.icon, reward.cell);
    const select = surface === "sample" ? () => toggleSampleReward(reward.id)
      : () => sendRitualAction({ kind: "select", cell: reward.cell });
    const row = addRitualReward(rows, { ...reward, icon }, select);
    if (reward.cell) row.dataset.cell = reward.cell.join(",");
  }
  if (!ritual.rows.length) {
    showRitualMessage(rows, {
      scanning: "Analyzing Ritual rewards…",
      error: "Could not analyze Ritual rewards.",
    }[ritual.status] ?? (ritual.filtered ? "All identified rewards are below your price minimum." : "No rewards found."));
  }
}

window.renderLiveOverlay = frame => {
  receivedFrame = true;
  if (activeReport !== frame?.report) rewardIcons.clear();
  activeReport = frame?.report;
  panel.hidden = !frame?.panel || (surface !== "panel" && surface !== "sample");
  if (!panel.hidden) {
    renderPanel(frame.ritual);
    if (frame.selection) window.renderRitualSelection(frame.selection);
    if (pendingSelection && pendingSelection.report === activeReport) {
      window.renderRitualSelection(pendingSelection);
    }
    pendingSelection = undefined;
  }
  if (surface === "outline" || surface === "sample") renderOutline(frame?.outlines);
  if (surface === "markers" || surface === "sample") renderMarkers(frame?.markers ?? [], frame?.markerBounds ?? [0, 0]);
};

window.renderRitualSelection = selection => {
  if (!receivedFrame) {
    pendingSelection = selection;
    return;
  }
  if (activeReport !== selection.report) return;
  const marked = new Set(selection.marked.map(cell => cell.join(",")));
  for (const row of rows.rows) {
    const name = row.querySelector(".inspect-reward");
    if (!name) continue;
    row.removeAttribute("data-highlighted");
    setRitualRewardMark(row, name, marked.has(row.dataset.cell));
  }
  clear.hidden = marked.size === 0;
};

scaleStage();
window.addEventListener("resize", scaleStage);
if (desktop) {
  const initialFrame = await desktop.invoke("live_frame");
  if (!receivedFrame) window.renderLiveOverlay(initialFrame);
  if (surface === "panel") {
    clear.onclick = () => sendRitualAction({ kind: "clear" });
    pages.firstElementChild.onclick = () => sendRitualAction({ kind: "page", direction: -1 });
    pages.lastElementChild.onclick = () => sendRitualAction({ kind: "page", direction: 1 });
    panel.addEventListener("wheel", event => {
      if (event.deltaY) sendRitualAction({ kind: "scroll", direction: Math.sign(event.deltaY) });
    }, { passive: true });
  }
} else if (surface === "sample") {
  document.querySelector("#sample-controls").hidden = false;
  panel.style.left = "1308px";
  panel.style.top = "251px";
  outline.style.left = "407px";
  outline.style.top = "355px";
  document.querySelector("#sample-status").onchange = renderSample;
  const sampleSurface = document.querySelector("#sample-surface");
  const example = new URLSearchParams(location.search).get("example");
  if ([...sampleSurface.options].some(option => option.value === example)) sampleSurface.value = example;
  sampleSurface.onchange = renderSample;
  clear.onclick = () => { marked.clear(); renderSample(); };
}

const sampleRewards = [
  { id: 0, sourceId: "omen-of-whittling", name: "Omen of Whittling", value: "3d", similarity: 98, bounds: [407, 355, 70, 70] },
  { id: 1, sourceId: "briskwrap-rhoahide-coat", name: "Briskwrap", value: "2e", similarity: 95, bounds: [477, 355, 140, 210] },
];
const marked = new Set([0]);
const sampleMarkers = {
  stash: [
    { style: "price", text: "3d", bounds: [455, 400, 58, 16], opacity: 255 },
    { style: "price", text: "145e", bounds: [542, 400, 58, 16], opacity: 255 },
    { style: "stash-card", text: "Divine\t3\t6\nChaos\t90\t180\nExalted\t360\t720", bounds: [499, 430, 290, 116], opacity: 255 },
  ],
  runeshape: [
    { style: "runeshape", text: "45e", bounds: [670, 360, 104, 20], opacity: 255 },
    { style: "trade", text: "Trade search", bounds: [670, 400, 104, 20], opacity: 255 },
  ],
  startup: [{ style: "startup", text: "CompanionIO\nOverlay active", bounds: [900, 720, 312, 72], opacity: 255 }],
};

function toggleSampleReward(id) {
  if (!marked.delete(id)) marked.add(id);
  renderSample();
}

function renderSample() {
  const view = document.querySelector("#sample-surface").value;
  const statusControl = document.querySelector("#sample-status");
  statusControl.closest("label").hidden = view !== "ritual";
  if (view !== "ritual") {
    window.renderLiveOverlay({ markers: sampleMarkers[view] });
    return;
  }
  const status = statusControl.value;
  const rows = status === "results" ? sampleRewards.map(row => ({ ...row, marked: marked.has(row.id) })) : [];
  window.renderLiveOverlay({
    panel: true, ritual: { status, rows, count: rows.length, priced: rows.length, canClear: rows.some(row => row.marked) },
    outlines: { marked: rows.filter(row => row.marked).map(row => row.bounds) },
  });
}

if (surface === "sample") {
  renderSample();
  try {
    const catalog = await loadRitualCatalog();
    const icons = new Map([...catalog.small, ...catalog.uniques].map(item => [item.sourceId, item.icon]));
    for (const reward of sampleRewards) reward.src = icons.get(reward.sourceId);
    renderSample();
  } catch (error) {
    console.warn("Could not load sample reward artwork", error);
  }
}
