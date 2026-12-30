import { esc } from "../dom.js";
import { tierBounds, reviveBounds, yieldBounds, waystoneYields, waystoneRarities } from "../waystone-properties.js";

export function waystonePropertyFields(waystoneProperties) {
  const field = (key, label, bounds, group = "", placeholder = "Any") => `
    <label>${label}
      <input type="number" data-waystone-property="${key}" aria-label="${group ? `${group} ${label}` : label}"
        min="${bounds.min}" max="${bounds.max}" step="1" inputmode="numeric"
        placeholder="${placeholder}" value="${esc(waystoneProperties[key] ?? "")}">
    </label>`;
  const checkbox = (key, label) => `
    <label class="waystone-check">
      <input type="checkbox" data-waystone-property="${key}" ${waystoneProperties[key] ? "checked" : ""}>
      ${label}
    </label>`;
  const choices = (key, options, selected) => options.map(([value, label]) => `
    <label class="waystone-check">
      <input type="radio" name="${key}" data-waystone-property="${key}" value="${value}" ${value === selected ? "checked" : ""}>
      ${label}
    </label>`).join("");
  return `
    <section class="waystone-properties" aria-labelledby="waystone-properties-heading">
      <img class="waystone-art" src="./art/waystone-tier-15.webp" alt="" width="108" height="108">
      <h2 id="waystone-properties-heading">Tier &amp; revives</h2>
      <div class="waystone-ranges">
        <fieldset><legend>Tier</legend>
          ${field("tierMin", "Min", tierBounds, "Tier", tierBounds.min)}
          ${field("tierMax", "Max", tierBounds, "Tier", tierBounds.max)}
        </fieldset>
        <fieldset aria-describedby="waystone-revive-help"><legend>Revives</legend>
          ${field("revivesMin", "Min", reviveBounds, "Revives", reviveBounds.min)}
          ${field("revivesMax", "Max", reviveBounds, "Revives", reviveBounds.max)}
        </fieldset>
      </div>
      <p id="waystone-revive-help" class="waystone-revive-help">Set <strong>both revive bounds to 0</strong> to find Waystones with <strong>six or more modifiers.</strong> The revive count can’t distinguish exactly eight.</p>
      <section class="waystone-yield-section" aria-labelledby="waystone-yield-title">
        <h2 id="waystone-yield-title">Minimum yield (%)</h2>
        <div class="waystone-yields">
          ${waystoneYields.map(({ key, label }) => field(key, label, yieldBounds)).join("")}
        </div>
        <div class="waystone-yield-options">
          <fieldset>
            <legend>Match yield</legend>
            <div class="waystone-choices">
              ${choices("yieldMatch", [["all", "All minimums"], ["any", "Any minimum"]], waystoneProperties.yieldMatch ?? "all")}
            </div>
          </fieldset>
          ${checkbox("roundYield", "Round down to tens")}
        </div>
      </section>
      <section class="waystone-state" aria-labelledby="waystone-state-title">
        <h2 id="waystone-state-title">Rarity &amp; state</h2>
        <div class="waystone-state-fields">
          <fieldset>
            <legend>Rarity</legend>
            <div class="waystone-choices">
              ${waystoneRarities.map(rarity => checkbox(rarity, rarity[0].toUpperCase() + rarity.slice(1))).join("")}
            </div>
          </fieldset>
          <fieldset>
            <legend>Corruption</legend>
            <div class="waystone-choices">
              ${choices("corruption", [["", "Any"], ["corrupted", "Corrupted"], ["uncorrupted", "Uncorrupted"]], waystoneProperties.corruption ?? "")}
            </div>
          </fieldset>
          <fieldset>
            <legend>Effects</legend>
            ${checkbox("delirious", "Delirious")}
          </fieldset>
        </div>
      </section>
    </section>`;
}
