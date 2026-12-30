import { $, element } from "./dom.js";
import { categoryEntries } from "./loot-filter-categories.js";
import { directive, traceDrop } from "./loot-filter-model.js";
import { baseNames, categoryFor, changeVisibility, labelFor } from "./loot-filter-rules.js";
import { button, ruleStyles, styleDrop } from "./loot-filter-elements.js";

export function mountCustomization({ detail, blocked, record, openRule, inspectSample }) {
  let category;
  function tierName(rule) {
    const tier = rule.lines[0].match(/\$tier->(\S+)/)?.[1];
    if (!tier) return labelFor(rule);
    return /^[a-z]$/i.test(tier) ? "Tier " + tier.toUpperCase() : tier.replaceAll("_", " ");
  }

  function render(model, preferred) {
    if (preferred) category = preferred;
    detail.replaceChildren();
    detail.classList.add("filter-overview");
    const groups = new Map();
    const mapped = new Set();
    const entries = categoryEntries(model);
    for (const entry of entries) {
      groups.set(entry.label, entry.rules);
      for (const rule of entry.rules) mapped.add(rule);
    }
    for (const rule of model.parts) {
      if (typeof rule === "string" || mapped.has(rule)) continue;
      const name = categoryFor(rule);
      if (!groups.has(name)) groups.set(name, []);
      groups.get(name).push(rule);
    }
    if (!groups.has(category)) category = groups.has("Currency") ? "Currency" : groups.keys().next().value;
    const title = element("h2", "Customize drops");
    title.tabIndex = -1;
    const sections = $("#categories");
    sections.replaceChildren();
    const board = element("div");
    board.className = "filter-example-board";
    function draw() {
      board.replaceChildren();
      for (const rule of groups.get(category) ?? []) {
        const values = new Map(rule.lines.slice(1).map(directive).filter(Boolean).map(field => [field.key, field.value]));
        const bases = baseNames(values.get("BaseType"));
        const item = bases[0] || baseNames(values.get("Class"))[0] || labelFor(rule);
        const row = element("div");
        row.className = "tier-row";
        const drop = button("", () => openRule(rule));
        drop.className = "tier-edit";
        const example = element("span", item);
        example.className = "filter-preview";
        styleDrop(example, values);
        example.style.fontSize = Math.max(14, parseFloat(example.style.fontSize) * 0.55) + "px";
        const name = tierName(rule);
        drop.append(element("strong", name === item ? "Edit style" : name), example);
        const visible = element("label", rule.enabled ? (rule.kind === "Hide" ? "Hidden" : rule.kind === "Show" ? "Shown" : "Minimal") : "Disabled");
        const check = element("input");
        check.type = "checkbox";
        const exactBases = values.has("BaseType") && /^==\s+/.test(values.get("BaseType"));
        check.disabled = model.imports || !rule.enabled || rule.kind === "Minimal" || (!mapped.has(rule) && !exactBases);
        check.checked = rule.enabled && rule.kind === "Show";
        check.setAttribute("aria-label", "Show " + name + " · " + item);
        check.onchange = () => {
          if (blocked()) { check.checked = !check.checked; return; }
          changeVisibility(rule);
          visible.lastChild.textContent = check.checked ? "Shown" : "Hidden";
          record(rule);
          renderSample();
        };
        visible.prepend(check);
        row.append(drop, check.disabled ? element("span", visible.lastChild.textContent + " · edit in Rules") : visible);
        if (bases.length > 1) {
          const items = element("details");
          items.append(element("summary", bases.length + " items"));
          items.ontoggle = () => {
            if (!items.open || items.childElementCount > 1) return;
            const choices = element("div");
            choices.className = "filter-buttons";
            choices.append(...bases.map(base => button(base, () => openRule(rule, { base }))));
            items.append(choices);
          };
          row.append(items);
        }
        board.append(row);
      }
      if (!board.childElementCount) board.append(element("p", "Add an item rule to get started."));
    }
    const sample = element("div");
    sample.className = "filter-category-sample";
    function renderSample() {
      sample.replaceChildren();
      const item = entries.find(entry => entry.label === category)?.sample;
      if (!item) return;
      const { steps, visibility } = traceDrop(model, item);
      const result = visibility === "Show" ? "Shown" : visibility === "Hide" ? "Hidden" : "Unresolved";
      const preview = button(item.BaseType + " · " + result, () => inspectSample(item));
      if (visibility === "Show") {
        styleDrop(preview, ruleStyles(steps.map(step => step.rule)));
      }
      sample.append(element("strong", "Sample result"), preview);
    }
    for (const [name, rows] of groups) {
      const choice = button(name + " (" + rows.length + ")", () => {
        category = name;
        for (const entry of sections.children) entry.setAttribute("aria-pressed", String(entry === choice));
        draw();
        renderSample();
      });
      choice.setAttribute("aria-pressed", String(name === category));
      sections.append(choice);
    }
    detail.append(title, element("p", "Choose a category to change its rules."), sample, board);
    draw();
    renderSample();
  }

  return render;
}
