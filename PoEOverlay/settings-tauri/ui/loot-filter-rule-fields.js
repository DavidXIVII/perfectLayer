import { directive, setDirective } from "./loot-filter-model.js";
import { element } from "./dom.js";
import { dropColors, color, range } from "./loot-filter-elements.js";

const safeNames = /^(?:==|=)?\s*(?:"[^"#\r\n]+"(?:\s+|$))+$/;
const conditions = [
  ["BaseType", "Base type", value => safeNames.test(value)],
  ["Class", "Item class", value => safeNames.test(value)],
  ["Rarity", "Rarity", value => /^(?:(?:<=|>=|==|=|<|>)\s+)?(?:Normal|Magic|Rare|Unique)$/.test(value)],
  ["Corrupted", "Corrupted (True or False)", value => /^(True|False)$/.test(value)],
  ...[["ItemLevel", "Item level"], ["AreaLevel", "Area level"], ["StackSize", "Stack size"],
    ["WaystoneTier", "Waystone tier"], ["Quality", "Quality"], ["Sockets", "Sockets"], ["GemLevel", "Gem level"]]
    .map(([key, label]) => [key, label, value => /^(?:(?:<=|>=|==|=|<|>)\s+)?\d{1,5}$/.test(value)]),
];
const appearance = [
  ["SetTextColor", "Text color", color],
  ["SetBackgroundColor", "Background color", color],
  ["SetBorderColor", "Border color", color],
  ["SetFontSize", "Label size", value => range(value, 18, 45)],
  ["PlayAlertSound", "Built-in sound ID and volume", value => {
    const [id, volume, extra] = value.split(/\s+/);
    return !extra && range(id, 1, 16) && (volume === undefined || range(volume, 0, 300));
  }],
];
export const editableDirectives = new Set([...conditions, ...appearance].map(([key]) => key));

export function renderRuleFields({ rule, newline, views, synchronize, report, record, updatePreview }) {
  const fields = () => rule.lines.slice(1).map(directive).filter(Boolean);
  for (const [heading, items] of [["Appearance", appearance], ["Matching", conditions]]) {
    const panel = views.get(heading).panel;
    const container = element("div");
    container.className = "filter-fields";
    panel.append(container);
    const extra = element("details");
    extra.className = "filter-extra-fields";
    extra.append(element("summary", heading === "Appearance" ? "Exact values and built-in sound" : "Add a condition"));
    const extraFields = element("div");
    extraFields.className = "filter-fields";
    const conditionPicker = element("select");
    if (heading === "Matching") {
      const choose = element("label", "Condition");
      conditionPicker.append(new Option("Choose a condition", ""));
      conditionPicker.onchange = () => {
        for (const label of extraFields.children) {
          label.hidden = label.dataset.key !== conditionPicker.value;
          if (!label.hidden) continue;
          const input = label.querySelector("input");
          input.value = "";
          input.setCustomValidity("");
        }
        controls();
        report("");
      };
      choose.append(conditionPicker);
      extra.append(choose);
    }
    extra.append(extraFields);
    panel.append(extra);
    for (const [key, text, validate] of items) {
      const matches = fields().filter(field => field.key === key);
      const editable = heading === "Matching" && matches.length ? matches : [matches[0]];
      for (const [occurrence, match] of editable.entries()) {
        const label = element("label", text);
        const field = element("input");
        field.value = match?.value ?? "";
        field.disabled = heading === "Appearance" && matches.length > 1;
        if (field.disabled) label.append(" (multiple lines)");
        label.append(field);
        const fallback = dropColors[key];
        if (fallback || key === "SetFontSize") {
          const quick = element("label", text);
          const control = element("input");
          control.type = fallback ? "color" : "range";
          control.disabled = field.disabled;
          control.min = "18";
          control.max = "45";
          const sync = () => {
            control.value = fallback
              ? color(field.value) ? "#" + field.value.trim().split(/\s+/).slice(0, 3)
                .map(channel => Number(channel).toString(16).padStart(2, "0")).join("") : fallback
              : range(field.value, 18, 45) ? field.value : "28";
            if (!fallback) control.setAttribute("aria-valuetext", control.value + " pixels");
          };
          sync();
          control.oninput = () => {
            const alpha = color(field.value) ? field.value.trim().split(/\s+/)[3] : undefined;
            field.value = fallback
              ? [...control.value.slice(1).matchAll(/../g)].map(([hex]) => parseInt(hex, 16))
                .concat(alpha === undefined ? [] : [alpha]).join(" ")
              : control.value;
            field.dispatchEvent(new Event("input"));
          };
          field.addEventListener("input", sync);
          quick.append(control);
          container.append(quick);
        }
        if (heading === "Matching" && !matches.length) {
          conditionPicker.append(new Option(text, key));
          label.dataset.key = key;
          label.hidden = true;
        }
        (heading === "Matching" && matches.length ? container : extraFields).append(label);
        field.addEventListener("input", () => {
          const value = field.value.trim();
          const valid = value ? validate(value) : heading === "Appearance" || !matches.length;
          field.setCustomValidity(valid ? "" : "Enter a valid filter value. Existing conditions require a value.");
          synchronize();
          if (!valid) {
            report(field.validationMessage);
            return;
          }
          report("");
          setDirective(rule, key, value, newline, occurrence);
          if (heading === "Matching" && value && label.parentElement === extraFields) {
            container.append(label);
            label.hidden = false;
            conditionPicker.querySelector('option[value="' + key + '"]').remove();
            conditionPicker.value = "";
            field.focus();
          }
          record([rule], field);
          updatePreview();
        });
      }
    }
  }
}
