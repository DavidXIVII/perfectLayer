import { categoryEntries } from "./loot-filter-categories.js";
import { element } from "./dom.js";
import { button, styleDrop } from "./loot-filter-elements.js";
import { directive, moveRule, moveTarget, setDirective } from "./loot-filter-model.js";
import { editableDirectives, renderRuleFields } from "./loot-filter-rule-fields.js";
import { createRulePreview } from "./loot-filter-rule-preview.js";
import { baseNames, categoryFor, changeVisibility, labelFor, matchingBase, rulePosition, rulesNamingBase } from "./loot-filter-rules.js";

export function mountRuleEditor({
  detail, draft, getQuery, openRule, showCategories, inspectItem, blocked, record, synchronize,
  run, report, browserOnly, loadSoundFile,
}) {
  const loadedSounds = new Map();
  function renderRule(rule, view = "Appearance") {
    const { model } = draft;
    const rerender = (panel = "Appearance") => renderRule(rule, panel);
    detail.classList.remove("filter-overview");
    detail.replaceChildren();
    if (!rule) {
      detail.append(element("p", "Select a rule to edit its conditions and appearance."));
      return;
    }
    const fields = () => rule.lines.slice(1).map(directive).filter(Boolean);
    const title = element("h2", labelFor(rule, getQuery()));
    title.tabIndex = -1;
    const heading = element("div");
    heading.className = "filter-rule-heading";
    const ruleState = element("span", rule.enabled ? rule.kind : "Disabled");
    const back = button("Back to categories", () => {
      if (blocked()) return;
      showCategories(categoryEntries(model).find(entry => entry.rules.includes(rule))?.label ?? categoryFor(rule));
    });
    heading.append(title, ruleState, back);
    detail.append(heading);
    if (rule.kind === "Minimal") {
      detail.append(element("p", "This block is preserved as written."));
      return;
    }
    const toolbar = element("div");
    toolbar.className = "toolbar";
    const matchTools = element("div");
    matchTools.className = "toolbar";
    const visibility = button(rule.kind === "Show" ? "Change to Hide" : "Change to Show", () => {
      if (blocked()) return;
      changeVisibility(rule);
      record([rule]);
      rerender("Behavior");
      detail.querySelector("h2").focus();
    });
    const toggle = button(rule.enabled ? "Disable rule" : "Enable rule", () => {
      if (blocked()) return;
      rule.enabled = !rule.enabled;
      record([rule]);
      rerender("Behavior");
      detail.querySelector("h2").focus();
    });
    const actions = element("div");
    actions.className = "filter-buttons filter-rule-actions";
    actions.append(visibility, toggle);
    detail.append(actions);
    const baseTypes = fields().filter(field => field.key === "BaseType");
    const exact = baseTypes.length === 1 && baseTypes[0].value.match(/^==\s+((?:"[^"]+"\s*)+)$/)?.[1];
    const bases = exact ? [...exact.matchAll(/"([^"]+)"/g)].map(match => match[1]) : [];
    if (bases.length > 1 && new Set(bases.map(base => base.toLowerCase())).size === bases.length) {
      const split = button("Edit one base", () => {
        if (blocked()) return;
        const picker = element("select");
        picker.setAttribute("aria-label", "Choose one base to edit");
        picker.append(new Option("Choose one base", ""), ...bases.map(base => new Option(base, base)));
        picker.onchange = () => {
          if (!picker.value || blocked()) return;
          const isolated = { ...rule, lines: [...rule.lines] };
          const joined = items => "== " + items.map(base => '"' + base + '"').join(" ");
          setDirective(isolated, "BaseType", joined([picker.value]), model.newline);
          setDirective(rule, "BaseType", joined(bases.filter(base => base !== picker.value)), model.newline);
          if (!/[\r\n]$/.test(isolated.lines.at(-1))) isolated.lines[isolated.lines.length - 1] += model.newline;
          model.parts.splice(model.parts.indexOf(rule), 0, isolated);
          record([rule, isolated], undefined, isolated);
          openRule(isolated, { view: "Matching" });
        };
        split.replaceWith(picker);
        picker.focus();
      });
      heading.append(split);
    }
    for (const [direction, label] of [[-1, "Move up"], [1, "Move down"]]) {
      const move = button(label, () => {
        if (blocked()) return;
        moveRule(model, rule, direction);
        record([rule]);
        rerender("Behavior");
        detail.querySelector("h2").focus();
        report("Rule priority changed. Overlapping rules can produce a different result.");
      });
      move.disabled = moveTarget(model, rule, direction) === -1;
      toolbar.append(move);
    }
    const { previewPanel, sample, sampleLabel, preview } = createRulePreview({
      detail, rule, bases, newline: model.newline, loadedSounds, blocked, run, loadSoundFile,
      browserOnly, record, rerender, report, inspectItem,
    });
    detail.append(previewPanel);

    const navigation = element("div");
    navigation.className = "filter-editor-views";
    navigation.setAttribute("role", "group");
    navigation.setAttribute("aria-label", "Rule settings");
    const views = new Map();
    for (const name of ["Appearance", "Matching", "Behavior"]) {
      const panel = element("section");
      panel.className = "filter-editor-view";
      panel.id = "rule-view-" + name.toLowerCase();
      panel.setAttribute("aria-label", name);
      panel.hidden = name !== view;
      const tab = button(name, () => {
        if (blocked()) return;
        for (const [key, { panel, tab }] of views) {
          const active = key === name;
          panel.hidden = !active;
          tab.setAttribute("aria-pressed", String(active));
        }
      });
      tab.setAttribute("aria-pressed", String(name === view));
      tab.setAttribute("aria-controls", panel.id);
      navigation.append(tab);
      views.set(name, { panel, tab });
    }
    const inspector = element("div");
    inspector.className = "filter-inspector";
    inspector.append(navigation, ...Array.from(views.values(), ({ panel }) => panel));
    detail.append(inspector);
    const behavior = views.get("Behavior").panel;
    behavior.append(element("p", "Rule " + rulePosition(model, rule) + " in filter order. Rules are checked from top to bottom."));
    behavior.append(toolbar);
    if (fields().some(field => field.key === "Continue")) {
      behavior.append(element("p", "Later matching rules can also affect this drop."));
    }
    const matching = views.get("Matching").panel;
    matching.append(matchTools);
    const additional = element("details");
    additional.append(element("summary", "Other directives on this rule"));
    const additionalFields = element("pre");
    additional.append(additionalFields);
    const related = element("details");
    const relatedItems = element("div");
    related.append(element("summary", "Rules that name this preview item"), relatedItems);
    const raw = element("pre");
    const updatePreview = () => {
      const values = new Map(fields().map(field => [field.key, field.value]));
      const choices = [...new Set(fields().filter(field => field.key === "BaseType")
        .flatMap(field => baseNames(field.value)))];
      if (Array.from(sample.options, option => option.value).join("\0") !== choices.join("\0")) {
        const current = sample.value || matchingBase(choices, getQuery());
        sample.replaceChildren(...choices.map(base => new Option(base, base)));
        if (choices.includes(current)) sample.value = current;
      }
      sampleLabel.hidden = choices.length < 2 || !rule.enabled || rule.kind === "Hide";
      preview.textContent = !rule.enabled
        ? "Rule disabled"
        : rule.kind === "Hide"
        ? "Hidden by this rule"
        : sample.value || "Sample loot label";
      styleDrop(preview, values);
      raw.textContent = rule.lines.join("");
      title.textContent = labelFor(rule, getQuery());
      const directives = fields();
      additionalFields.textContent = directives.filter(field => !editableDirectives.has(field.key) ||
        directives.filter(other => other.key === field.key).length > 1)
        .map(({ key, value }) => (key + " " + value).trimEnd()).join("\n");
      additional.hidden = !additionalFields.textContent;
      related.hidden = !sample.value;
      if (related.open) drawRelated();
    };
    function drawRelated() {
      const matches = rulesNamingBase(model, sample.value).filter(candidate => candidate !== rule);
      relatedItems.replaceChildren(element("p", "These rules name this item. Class, area level and other conditions still decide what matches."));
      for (const candidate of matches) {
        relatedItems.append(button("Rule " + rulePosition(model, candidate) + " · " + (candidate.enabled ? candidate.kind : "Disabled") + " · " + categoryFor(candidate), () => {
          if (blocked()) return;
          openRule(candidate, { view: "Matching", base: sample.value });
        }));
      }
      if (!matches.length) relatedItems.append(element("p", "No other rule names this item. Broader rules can still match it."));
    }
    related.ontoggle = () => { if (related.open) drawRelated(); };
    sample.onchange = updatePreview;
    renderRuleFields({ rule, newline: model.newline, views, synchronize, report, record, updatePreview });
    matching.append(additional, related);
    const rawDetails = element("details");
    rawDetails.append(element("summary", "Rule source"), raw);
    behavior.append(rawDetails);
    updatePreview();
  }

  return renderRule;
}
