import { $ } from "../dom.js";

const previewGifts = [
  ["Breath of Aldur", "0.0138d"],
  ["Ire of Aldur", "0.0132d"],
  ["Passion of Aldur", "0.0367d"],
  ["Betrayal of Aldur", "0.0278d"],
];
const bestPreviewGift = previewGifts.reduce((best, gift) =>
  parseFloat(gift[1]) > parseFloat(best[1]) ? gift : best);

export function createRuneshapeView({ state, activity, call, message }) {
  function render() {
    $("#page").innerHTML = `
      <div class="runeshape-settings">
        <div class="runeshape-display">
          <label for="runeshape-highlight">Highlight the highest-value reward</label>
          <select id="runeshape-highlight" aria-describedby="runeshape-scan-hint">
            <option value="badge">Gold badge</option>
            <option value="outline">Gold outline</option>
            <option value="off">Off</option>
          </select>
          <p id="runeshape-scan-hint">Scroll and rescan to check more rewards.</p>
        </div>
        <figure class="runeshape-preview">
          <figcaption>In-game example</figcaption>
          <div class="runeshape-preview-frame">
            <img src="./art/runeshape-preview.jpg" alt="The Runeshape Combinations panel" width="880" height="425">
            <ul aria-label="Sample reward prices">
              ${previewGifts.map(gift => `
                <li class="runeshape-preview-price" data-style="runeshape" ${gift === bestPreviewGift ? 'id="runeshape-preview-best"' : ""}>
                  <span class="visually-hidden">${gift[0]}: </span><span>${gift[1]}</span>
                  ${gift === bestPreviewGift ? '<span class="runeshape-preview-star" role="img" aria-label="Highest value" hidden>✦</span>' : ""}
                </li>`).join("")}
            </ul>
          </div>
        </figure>
      </div>`;
    const highlight = $("#runeshape-highlight");
    const price = $("#runeshape-preview-best");
    highlight.value = state.runeshape_highlight;

    function update() {
      const badge = highlight.value === "badge";
      price.dataset.style = badge ? "runeshape-best"
        : highlight.value === "outline" ? "runeshape-outline" : "runeshape";
      price.querySelector(".runeshape-preview-star").hidden = !badge;
    }

    highlight.onchange = async () => {
      if (activity.applyingPriceSettings || highlight.value === state.runeshape_highlight) return;
      activity.applyingPriceSettings = highlight.disabled = true;
      update();
      try {
        state.runeshape_highlight = await call("apply_runeshape", {
          price_path: state.price_path,
          highlight: highlight.value,
        });
        message("Runeshaping settings saved.");
      } catch {
        highlight.value = state.runeshape_highlight;
      } finally {
        activity.applyingPriceSettings = highlight.disabled = false;
        update();
      }
    };
    update();
  }
  return { render };
}
