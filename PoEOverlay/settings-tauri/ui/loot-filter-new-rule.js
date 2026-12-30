import { $ } from "./dom.js";
import { addItemOverride } from "./loot-filter-model.js";
import { filterBaseNames, rulesNamingBase } from "./loot-filter-rules.js";

export function mountNewRule({ draft, blocked, onAdded }) {
  function openNewRule(base = "", rarity = "") {
    $("#known-bases").replaceChildren(...filterBaseNames(draft.model).sort().map(base => new Option(base)));
    $("#new-rule").reset();
    $("#new-rarity").value = rarity;
    $("#new-base").setCustomValidity("");
    $("#new-max-area").setCustomValidity("");
    $("#new-area-error").textContent = "";
    $("#new-rule-related").textContent = "";
    if (base) {
      $("#new-base").value = base;
      $("#new-base").oninput();
    }
    $("#add-rule").showModal();
  }
  $("#add").onclick = () => openNewRule();
  $("#cancel-new-rule").onclick = () => $("#add-rule").close();
  $("#new-base").oninput = () => {
    const field = $("#new-base");
    const base = field.value.trim();
    field.setCustomValidity(base && !/["#\u0000-\u001f]/.test(base) ? "" : "Enter one exact item name without quotes.");
    const count = base ? rulesNamingBase(draft.model, base).length : 0;
    $("#new-rule-related").textContent = count ? count + " existing " + (count === 1 ? "rule names" : "rules name") + " this item." : "";
  };
  $("#new-min-area").oninput = $("#new-max-area").oninput = () => {
    const min = $("#new-min-area");
    const max = $("#new-max-area");
    const message = min.value && max.value && min.valueAsNumber > max.valueAsNumber
      ? "Maximum area level must be at least the minimum." : "";
    max.setCustomValidity(message);
    $("#new-area-error").textContent = message;
  };
  $("#new-rule").onsubmit = event => {
    event.preventDefault();
    const { model } = draft;
    if (!model || model.imports || blocked()) return;
    $("#new-base").oninput();
    $("#new-max-area").oninput();
    if (!event.currentTarget.reportValidity()) return;
    const rule = addItemOverride(model, {
      base: $("#new-base").value.trim(),
      kind: $("#new-visibility").value,
      rarity: $("#new-rarity").value,
      min: $("#new-min-area").value,
      max: $("#new-max-area").value,
    });
    if (!rule) return;
    $("#add-rule").close();
    onAdded(rule);
  };

  return openNewRule;
}
