import { $, element } from "./dom.js";
import { directive } from "./loot-filter-model.js";
import { filterRules } from "./loot-filter-draft.js";
import { button } from "./loot-filter-elements.js";

export function baseNames(value) {
  return [...(value ?? "").matchAll(/"([^"]+)"/g)].map(match => match[1]);
}

export function filterBaseNames(model) {
  const names = new Set();
  for (const rule of model.parts) {
    if (typeof rule === "string") continue;
    for (const line of rule.lines.slice(1)) {
      const field = directive(line);
      if (field?.key === "BaseType") for (const base of baseNames(field.value)) names.add(base);
    }
  }
  return [...names];
}

export function rulesNamingBase(model, base) {
  const name = base.toLowerCase();
  return model.parts.filter(rule => typeof rule !== "string" &&
    rule.lines.some(line => {
      const field = directive(line);
      return field?.key === "BaseType" && baseNames(field.value).some(value => value.toLowerCase() === name);
    }));
}

export function rulePosition(model, rule) {
  return model.parts.slice(0, model.parts.indexOf(rule)).filter(part => typeof part !== "string").length + 1;
}

export function categoryFor(rule) {
  const type = rule.lines[0].match(/\$type->(\S+)/)?.[1];
  if (type === "companionio-item") return "Item overrides";
  if (type === "currency") return "Currency";
  if (type === "currency->leveling") return "Campaign currency";
  return rule.section || type?.replaceAll("->", " / ") || "General";
}

export function changeVisibility(rule) {
  const next = rule.kind === "Show" ? "Hide" : "Show";
  rule.lines[0] = rule.lines[0].replace(/^(\s*)(Show|Hide)/, "$1" + next);
  rule.kind = next;
}

export function labelFor(rule, query = "") {
  const bases = rule.lines.slice(1).map(directive)
    .filter(field => field?.key === "BaseType").flatMap(field => baseNames(field.value));
  if (bases.length) return (matchingBase(bases, query) || bases[0]) + (bases.length > 1 ? " +" + (bases.length - 1) : "");
  return rule.lines.slice(1).map(directive)
    .filter(field => field && ["BaseType", "Class", "Rarity", "AreaLevel", "ItemLevel", "StackSize"].includes(field.key))
    .map(({ key, value }) => ["BaseType", "Class"].includes(key)
      ? [...value.matchAll(/"([^"]+)"/g)].map(match => match[1]).join(", ") || value
      : value)
    .join(" · ") || rule.section || "General rule";
}

export function matchingBase(bases, query) {
  return query && (bases.find(base => base.toLowerCase() === query)
    ?? bases.find(base => base.toLowerCase().includes(query)));
}

export function mountRuleList({ draft, getSelection, openRule }) {
  const search = $("#search");
  const rules = $("#rules");
  const panel = $("#rule-browser");
  const compact = matchMedia("(max-width: 720px)");
  let sectionsBeforeSearch;
  panel.open = !compact.matches;
  compact.addEventListener("change", event => { panel.open = !event.matches; });

  function render() {
    const { model } = draft;
    const selected = getSelection();
    let open = new Set([...rules.querySelectorAll("details[open]")].map(group => group.dataset.section));
    const scroll = rules.scrollTop;
    rules.replaceChildren();
    const query = search.value.trim().toLowerCase();
    if (query) sectionsBeforeSearch ??= open;
    else if (sectionsBeforeSearch) {
      open = sectionsBeforeSearch;
      sectionsBeforeSearch = undefined;
    }
    const ordered = filterRules(model);
    const positions = new Map(ordered.map((rule, index) => [rule, index + 1]));
    const matches = query ? ordered.filter(rule =>
      [rule.section, ...rule.lines].some(line => line.toLowerCase().includes(query))) : ordered;
    const exact = new Set(query ? rulesNamingBase(model, query) : []);
    const sorted = exact.size ? [...matches.filter(rule => exact.has(rule)), ...matches.filter(rule => !exact.has(rule))] : matches;
    let group;
    let exactGroup;
    for (const rule of sorted) {
      if (exact.size && exact.has(rule) !== exactGroup) {
        exactGroup = exact.has(rule);
        const heading = element("p", exactGroup ? "Exact item matches" : "Other matches");
        heading.className = "filter-search-heading";
        rules.append(heading);
        group = undefined;
      }
      const section = rule.lines[0].includes("$type->companionio-item") ? "Item overrides" : rule.section || "General";
      if (group?.dataset.section !== section) {
        group = element("details");
        group.dataset.section = section;
        group.open = Boolean(query) || open.has(section) || !rules.firstChild || selected?.section === rule.section;
        group.append(element("summary", section));
        rules.append(group);
      }
      const row = button("", () => {
        if (openRule(rule) && compact.matches) panel.open = false;
      });
      row.className = "rule-button";
      row.setAttribute("aria-current", String(rule === selected));
      const label = element("span", labelFor(rule, query));
      const scope = rule.lines.slice(1).map(directive).filter(field =>
        field && ["AreaLevel", "StackSize", "ItemLevel"].includes(field.key));
      if (scope.length) label.append(element("small", scope.map(({ key, value }) =>
        ({ AreaLevel: "Area", StackSize: "Stack", ItemLevel: "Item level" })[key] + " " + value).join(" · ")));
      const priority = positions.get(rule);
      const continues = rule.lines.slice(1).some(line => directive(line)?.key === "Continue");
      row.append(element("small", String(priority)), label,
        element("span", rule.enabled ? rule.kind + (continues ? " · Continue" : "") : "Disabled"));
      group.append(row);
    }
    if (!rules.firstChild) rules.append(element("p", query ? "No matching rules." : "This filter has no rules."));
    $("#rule-count").textContent = query ? matches.length + " of " + ordered.length : String(ordered.length);
    rules.scrollTop = scroll;
  }

  search.oninput = render;
  return {
    render,
    get query() { return search.value.trim().toLowerCase(); },
    reset() { search.value = ""; sectionsBeforeSearch = undefined; },
    focus() { panel.open = true; search.focus(); },
  };
}
