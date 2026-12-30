import { parseFilter, serializeFilter } from "./loot-filter-model.js";

export function filterRules(model) {
  return model.parts.filter(part => typeof part !== "string");
}

export function createFilterDraft(storage, key) {
  let model, original, snapshot, source, lastField;
  let changedRules = new Set();
  const undo = [];
  const redo = [];

  function persist() {
    try {
      if (snapshot && (snapshot.text !== original || source.kind === "starter")) {
        const { name, kind } = source;
        // Keep the existing recovery format usable across an editor update.
        storage.setItem(key, JSON.stringify({
          name, imported: kind === "imported" || kind === "starter" ? name : undefined,
          starterDraft: kind === "starter", original, draft: snapshot,
        }));
      } else {
        storage.removeItem(key);
      }
      return true;
    } catch {
      // A quota failure leaves the previous value in session storage.
      try { storage.removeItem(key); } catch { /* Storage access is disabled. */ }
      return false;
    }
  }

  function open(nextSource, text) {
    source = nextSource;
    original = text;
    model = text === undefined ? undefined : parseFilter(text);
    snapshot = model && { text, selected: -1, changed: [] };
    changedRules = new Set();
    undo.length = redo.length = 0;
    lastField = undefined;
  }

  function record(rules, selected, field) {
    const text = serializeFilter(model);
    const ordered = filterRules(model);
    const changed = new Set(text === original ? [] : changedRules);
    if (text !== original) for (const rule of rules) changed.add(rule);
    if (text !== snapshot.text) {
      if (!field || field !== lastField) {
        undo.push(snapshot);
        while (undo.length > 1 && (undo.length > 30 ||
          undo.reduce((size, entry) => size + entry.text.length, 0) > 8 * 1024 * 1024)) undo.shift();
      }
      redo.length = 0;
      lastField = field;
    }
    snapshot = { text, selected: ordered.indexOf(selected), changed: ordered.flatMap((rule, index) =>
      changed.has(rule) ? [index] : []) };
    changedRules = changed;
  }

  function restore(entry, fallbackIndex = -1) {
    snapshot = entry;
    lastField = undefined;
    model = parseFilter(entry.text);
    const rules = filterRules(model);
    changedRules = new Set(entry.changed.map(index => rules[index]).filter(Boolean));
    return rules[entry.selected >= 0 ? entry.selected : fallbackIndex];
  }

  function step(direction, selected) {
    const [from, to] = direction === "undo" ? [undo, redo] : [redo, undo];
    if (!from.length) return selected;
    const fallbackIndex = filterRules(model).indexOf(selected);
    to.push(snapshot);
    return restore(from.pop(), fallbackIndex);
  }

  function readRecovery() {
    try {
      const entry = JSON.parse(storage.getItem(key));
      if (typeof entry?.name === "string" && typeof entry.original === "string" &&
          typeof entry.draft?.text === "string" && Array.isArray(entry.draft.changed)) return entry;
    } catch {
      return undefined;
    }
  }

  return {
    open, record, step, persist, readRecovery,
    recover(entry) {
      undo.push(snapshot);
      return restore(entry);
    },
    finishEdit() { lastField = undefined; },
    get model() { return model; },
    get original() { return original; },
    get text() { return snapshot?.text; },
    get source() { return source; },
    get changedRules() { return changedRules; },
    get dirty() { return Boolean(snapshot && snapshot.text !== original); },
    get unpublished() { return source?.kind === "starter"; },
    get canUndo() { return undo.length > 0; },
    get canRedo() { return redo.length > 0; },
  };
}
