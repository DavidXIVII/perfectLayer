import assert from "node:assert/strict";
import test from "node:test";
import { categoryEntries, createPreset } from "./ui/loot-filter-categories.js";
import { createFilterDraft, filterRules } from "./ui/loot-filter-draft.js";
import { moveRule, moveTarget, parseFilter, serializeFilter, setDirective, traceDrop } from "./ui/loot-filter-model.js";

test("round trips BOM, sections, comments, disabled blocks and mixed line endings", () => {
  const source = '\ufeff# [[1000]] Currency\r\nShow # tag\r\n\tBaseType == "Orb #1"\n\tContinue\r\n\r\n' +
    '# CompanionIO disabled: Hide\r\n# CompanionIO disabled: \tClass "Currency"\r\n# footer';
  const model = parseFilter(source);
  assert.equal(serializeFilter(model), source);
  const [show, hide] = model.parts.filter(part => typeof part !== "string");
  assert.equal(show.section, "Currency");
  assert.equal(hide.enabled, false);
  setDirective(show, "BaseType", '== "New # Orb"', model.newline);
  hide.enabled = true;
  assert.equal(serializeFilter(model), source.replace('"Orb #1"', '"New # Orb"')
    .replaceAll("# CompanionIO disabled: ", ""));
});

test("preserves rules with Continue during priority moves and fences off imports", () => {
  const source = 'Show\n\tBaseType == "Orb"\n\tContinue\n\nHide\n\tClass "Currency"';
  const model = parseFilter(source);
  const [show, hide] = model.parts.filter(part => typeof part !== "string");
  moveRule(model, hide, -1);
  assert.equal(serializeFilter(model), 'Hide\n\tClass "Currency"\n\nShow\n\tBaseType == "Orb"\n\tContinue\n');
  assert.equal(moveTarget(model, show, -1), 0);
  const imported = parseFilter('Import "base.filter"\n' + source);
  assert.equal(serializeFilter(imported), 'Import "base.filter"\n' + source);
  assert.equal(moveTarget(imported, imported.parts.find(part => typeof part !== "string"), 1), -1);
});

test("checks ordered drops through Continue, unresolved conditions, and imports", () => {
  const source = 'Show\n\tBaseType == "Exalted Orb"\n\tContinue\n\tSetFontSize 30\n' +
    'Hide\n\tBaseType "Orb"\n\tRarity Normal Magic\n\tAreaLevel >= 65\n\tAreaLevel <= 80\n' +
    'Show\n\tClass "Stackable Currency"\n';
  const model = parseFilter(source);
  const item = { BaseType: "Exalted Orb", Class: "Stackable Currency", Rarity: "Normal" };
  assert.equal(traceDrop(model, item).position, 2);
  assert.deepEqual(traceDrop(model, item).unknown.map(({ key }) => key), ["AreaLevel", "AreaLevel"]);
  assert.equal(traceDrop(model, { ...item, AreaLevel: 80 }).visibility, "Hide");
  assert.deepEqual(traceDrop(model, { ...item, AreaLevel: 81 }).steps.map(({ position }) => position), [1, 3]);
  assert.deepEqual(traceDrop(model, { ...item, BaseType: "Greater Exalted Orb", AreaLevel: 80 }).steps.map(({ position }) => position), [2]);
  model.parts[1].enabled = false;
  assert.equal(traceDrop(model, { ...item, AreaLevel: 80 }).visibility, "Show");
  assert.equal(traceDrop(parseFilter('Import "rules.filter"\n' + source), item).steps.length, 0);
  assert.match(traceDrop(parseFilter('Import "rules.filter"\n' + source), item).reason, /Imported/);
});
test("starter strictness leaves currency and waystone rules intact", () => {
  const standard = createPreset("standard");
  const strict = createPreset("strict");
  const visibility = model => categoryEntries(model).map(({ id, rules }) => [id, rules[0].kind]);
  assert.deepEqual(visibility(standard), [["currency", "Show"], ["endgame", "Show"], ["equipment", "Show"]]);
  assert.deepEqual(visibility(strict), [["currency", "Show"], ["endgame", "Show"], ["equipment", "Hide"]]);
});

test("category matching leaves ambiguous imported class lists in the rule editor", () => {
  const model = parseFilter('Show\n    Class == "Stackable Currency" "Rings"\n\nShow\n    Class != "Rings"\n');
  assert.deepEqual(categoryEntries(model), []);
});

test("an unrelated edit preserves unknown fields, a disabled rule, and imports", () => {
  const text = '\ufeff# keep\r\nShow\n    SetFontSize 31\r\n    FutureCondition Value # keep\n\n'
    + '# CompanionIO disabled: Hide\r\n# CompanionIO disabled:     Rarity Rare\r\nImport "other.filter" Optional\n';
  const model = parseFilter(text);
  assert.equal(serializeFilter(model), text);
  setDirective(model.parts.find(part => typeof part !== "string"), "SetFontSize", "35", model.newline);
  assert.equal(serializeFilter(model), text.replace("SetFontSize 31", "SetFontSize 35"));
});

test("failed recovery writes cannot resurrect an earlier edit", () => {
  let saved;
  const draft = createFilterDraft({
    getItem: () => saved,
    removeItem() { saved = undefined; },
    setItem(key, value) {
      if (saved) throw new Error("Quota exceeded");
      saved = value;
    },
  }, "draft");
  draft.open({ name: "starter.filter", kind: "starter" }, "Show\n");
  assert.equal(draft.persist(), true);
  draft.model.parts = ["Hide\n"];
  draft.record([], null);
  assert.equal(draft.persist(), false);
  assert.equal(draft.text, "Hide\n");
  assert.equal(draft.readRecovery(), undefined);
});

test("the draft records multiple affected rules together and drops redo after a new edit", () => {
  const draft = createFilterDraft();
  const original = 'Show\n    BaseType == "Exalted Orb"\n\nHide\n    Class == "Stackable Currency"\n';
  draft.open({ name: "Existing.filter", kind: "local" }, original);
  const [exception, fallback] = filterRules(draft.model);
  setDirective(exception, "SetFontSize", "38", "\n");
  setDirective(fallback, "SetFontSize", "24", "\n");
  draft.record([exception, fallback], exception);
  assert.deepEqual([...draft.changedRules], [exception, fallback]);
  assert.equal(draft.original, original);
  const selected = draft.step("undo", exception);
  assert.equal(draft.text, original);
  assert.equal(draft.dirty, false);
  assert.equal(draft.canRedo, true);
  setDirective(selected, "SetFontSize", "40", "\n");
  draft.record([selected], selected);
  assert.equal(draft.canRedo, false);
  assert.deepEqual([...draft.changedRules], [selected]);
  assert.equal(draft.text, original.replace('"Exalted Orb"\n', '"Exalted Orb"\n\tSetFontSize 40\n'));
});

test("recovery rehydrates a previous editor draft with the original source and edited rule", () => {
  const original = 'Show\r\n    Class == "Stackable Currency"\r\n';
  const edited = original.replace("Show", "Hide");
  let saved = JSON.stringify({
    name: "Existing.filter",
    original,
    draft: { text: edited, selected: 0, changed: [0] },
  });
  const storage = {
    getItem: () => saved,
    setItem: (_, value) => { saved = value; },
    removeItem: () => { saved = undefined; },
  };
  const draft = createFilterDraft(storage, "draft");
  const recovery = draft.readRecovery();
  draft.open({ name: recovery.name, kind: "local" }, recovery.original);
  const selected = draft.recover(recovery.draft);
  assert.equal(selected.kind, "Hide");
  assert.deepEqual([...draft.changedRules], [selected]);
  assert.equal(draft.original, original);
  assert.equal(draft.text, edited);
  assert.equal(draft.persist(), true);
  assert.equal(draft.readRecovery().draft.text, edited);
  draft.step("undo", selected);
  assert.equal(draft.persist(), true);
  assert.equal(saved, undefined);
});
