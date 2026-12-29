import { $, element } from "./dom.js";
import { sampleDrops } from "./loot-filter-categories.js";
import { button, ruleStyles, styleDrop } from "./loot-filter-elements.js";
import { parseCopiedDrop, parseFilter, traceDrop } from "./loot-filter-model.js";
import { filterBaseNames } from "./loot-filter-rules.js";

export function mountItemTest({ draft, blocked, openRule, openNewRule, showTest }) {
  const dropCheckForm = $("#drop-check-form");
  const overrideCheckedDrop = $("#override-checked-drop");
  const copiedDrop = $("#copied-drop");
  const checkedLabel = $("#drop-check-preview");
  const checkDetails = $("#drop-item-details");
  function openDropCheck(base) {
    if (base && base !== dropCheckForm.elements.BaseType.value) {
      for (const key of ["Class", "Rarity", "ItemLevel", "StackSize", "Quality", "Corrupted", "Mirrored"]) {
        dropCheckForm.elements[key].value = "";
      }
      dropCheckForm.elements.BaseType.value = base;
      copiedDrop.value = "";
      $("#copied-drop-status").textContent = "";
    }
    $("#drop-check-result").textContent = "";
    $("#drop-check-before").textContent = "";
    $("#drop-check-steps").hidden = true;
    checkedLabel.hidden = true;
    checkDetails.open = !copiedDrop.value;
    overrideCheckedDrop.hidden = true;
    $("#drop-check-title").focus();
    if (dropCheckForm.elements.BaseType.value && dropCheckForm.checkValidity()) dropCheckForm.requestSubmit();
  }
  dropCheckForm.oninput = () => {
    $("#drop-check-result").textContent = "";
    $("#drop-check-before").textContent = "";
    $("#drop-check-steps").hidden = true;
    checkedLabel.hidden = true;
    overrideCheckedDrop.hidden = true;
  };
  function fillCopiedDrop(item) {
    for (const [key, value] of Object.entries(item)) dropCheckForm.elements[key].value = value;
    $("#copied-drop-status").textContent = item.BaseType
      ? "Loaded " + item.BaseType + ". Area level comes from the zone, so enter it if a rule asks."
      : "Item details loaded. Confirm the exact base type before checking rules.";
    checkDetails.open = !item.BaseType;
    if (item.BaseType) dropCheckForm.requestSubmit();
    else dropCheckForm.elements.BaseType.focus();
  }
  const samples = $("#sample-drop");
  sampleDrops.forEach(({ BaseType }, index) => samples.append(new Option(BaseType, String(index))));
  samples.onchange = () => {
    const item = sampleDrops[samples.value];
    if (item) useSample(item);
  };
  function useSample(item) {
    samples.value = String(sampleDrops.indexOf(item));
    copiedDrop.value = "";
    $("#copied-drop-status").textContent = "";
    for (const field of dropCheckForm.elements) if (field.name) field.value = item[field.name] ?? "";
    dropCheckForm.requestSubmit();
  }
  copiedDrop.oninput = event => {
    event.stopPropagation();
    dropCheckForm.oninput();
    const text = copiedDrop.value.trim();
    if (!text) {
      $("#copied-drop-status").textContent = "";
      return;
    }
    const item = parseCopiedDrop(text, filterBaseNames(draft.model));
    if (item) fillCopiedDrop(item);
    else $("#copied-drop-status").textContent = "Paste the full English item text copied from PoE 2.";
  };
  document.addEventListener("paste", event => {
    if (!draft.model || blocked() || document.querySelector("dialog[open]") ||
        event.target.closest?.("input, textarea, select, [contenteditable=true]")) return;
    const text = event.clipboardData?.getData("text/plain");
    if (!text || !text.includes("Rarity:")) return;
    const item = parseCopiedDrop(text, filterBaseNames(draft.model));
    if (!item) return;
    event.preventDefault();
    showTest();
    copiedDrop.value = text;
    fillCopiedDrop(item);
  });
  dropCheckForm.onsubmit = event => {
    event.preventDefault();
    const item = Object.fromEntries(new FormData(dropCheckForm));
    for (const key of ["BaseType", "Class"]) item[key] = item[key].trim();
    overrideCheckedDrop.hidden = true;
    if (!item.BaseType) {
      $("#drop-check-result").textContent = "Enter the item's base type.";
      $("#drop-check-steps").hidden = true;
      return;
    }
    for (const key of ["AreaLevel", "ItemLevel", "StackSize", "Quality"]) {
      if (item[key] !== "") item[key] = Number(item[key]);
    }
    const { model, original } = draft;
    if (!model) return;
    const { steps, visibility, position, unknown, reason, unresolvedRule } = traceDrop(model, item);
    const openTracedRule = (rule, view) => openRule(rule, { view, base: item.BaseType });
    checkedLabel.hidden = !["Show", "Hide"].includes(visibility);
    if (!checkedLabel.hidden) {
      const label = $("#checked-item-label");
      const values = ruleStyles(steps.map(step => step.rule));
      checkedLabel.dataset.visibility = visibility;
      label.textContent = visibility === "Hide" ? item.BaseType + " · Hidden" : item.BaseType;
      label.setAttribute("aria-label", label.textContent + ". Open rule " + steps.at(-1).position);
      if (visibility === "Show") styleDrop(label, values);
      else label.removeAttribute("style");
      label.onclick = () => openTracedRule(steps.at(-1).rule, "Appearance");
    }
    const missing = [...new Set((unknown ?? []).map(({ key }) => key))]
      .map(key => dropCheckForm.elements.namedItem(key)).filter(field => field?.value === "");
    const unsupported = (unknown ?? []).filter(({ key }) => !missing.some(field => field.name === key));
    const before = draft.dirty ? traceDrop(parseFilter(original), item) : { steps, visibility };
    const describe = result => {
      const match = result.steps.at(-1);
      return result.visibility && match ? result.visibility + " (rule " + match.position + ")" : "Undetermined";
    };
    $("#drop-check-before").textContent = "Original: " + describe(before) + " · Draft: " + describe({ steps, visibility });
    $("#drop-check-result").textContent = visibility
      ? "Rule " + steps.at(-1).position + (visibility === "Show" ? " shows this drop. Select the label to edit the rule."
        : visibility === "Hide" ? " hides this drop. Select the label to edit the rule."
        : " stops the check with " + visibility + ".")
      : unknown ? [
        missing.length ? "Rule " + position + " needs the item details below." : "",
        unsupported.length ? "The checker can’t evaluate " +
          unsupported.map(({ key, value }) => (key + " " + value).trimEnd()).join(", ") +
          " in rule " + position + "." : "",
      ].filter(Boolean).join(" ")
      : reason ?? "No stopping rule matched the supplied details.";
    const entries = $("#drop-check-steps");
    entries.replaceChildren();
    const addEntry = (rule, label, view) => {
      const entry = element("li");
      entry.append(button(label, () => openTracedRule(rule, view)));
      entries.append(entry);
    };
    for (const step of steps) {
      addEntry(step.rule, "Rule " + step.position + " · " + step.rule.kind + (step.continues ? " · Continue" : ""), "Behavior");
    }
    if (unresolvedRule) {
      for (const field of missing) {
        const entry = element("li");
        entry.append(button("Enter " + field.labels[0].firstChild.textContent.toLowerCase(), () => {
          for (let section = field.closest("details"); section; section = section.parentElement.closest("details")) section.open = true;
          field.focus();
        }));
        entries.append(entry);
      }
      addEntry(unresolvedRule, "Inspect rule " + position, "Matching");
    }
    entries.hidden = !entries.childElementCount;
    if (!model.imports) {
      overrideCheckedDrop.hidden = false;
      overrideCheckedDrop.onclick = () => {
        openNewRule(item.BaseType, item.Rarity);
      };
    }
  };

  return {
    open: openDropCheck,
    useSample,
    refresh() { if (dropCheckForm.checkValidity()) dropCheckForm.requestSubmit(); },
  };
}
