import { $ } from "./dom.js";
import { mountCustomization } from "./loot-filter-customize.js";
import { createFilterDraft } from "./loot-filter-draft.js";
import { mountFilterFiles } from "./loot-filter-files.js";
import { mountNewRule } from "./loot-filter-new-rule.js";
import { mountRuleEditor } from "./loot-filter-rule-editor.js";
import { mountRuleList } from "./loot-filter-rules.js";
import { mountItemTest } from "./loot-filter-test-items.js";

const detail = $("#detail");
const workspace = $("#workspace");
const draft = createFilterDraft(sessionStorage, "loot-filter-draft-v1:" + window.location.pathname);
let view = "customize";
let selected;
let busy = false;
let recoverable = true;

const blocked = () => busy || Boolean(detail.querySelector("input:invalid"));
const report = message => { $("#status").textContent = message; };

function setView(next) {
  view = next;
  workspace.dataset.view = next;
  $("#rule-browser").hidden = next !== "rules";
  $("#categories").hidden = next !== "customize";
  detail.hidden = next === "test" || next === "compare";
  $("#drop-check").hidden = next !== "test";
  $("#compare-filter").hidden = next !== "compare";
  for (const [mode, selector] of [["customize", "#browse-mode"], ["rules", "#rules-mode"], ["test", "#check-drop"], ["compare", "#compare-mode"]]) {
    $(selector).setAttribute("aria-pressed", String(next === mode));
  }
}

function renderComparison() {
  $("#original-source").textContent = draft.original;
  $("#draft-source").textContent = draft.text;
  $("#compare-state").textContent = draft.dirty ? "Draft differs from the original." : "The draft matches the original.";
}

function synchronize() {
  workspace.inert = busy;
  const loaded = Boolean(draft.model);
  $("#filter-start").hidden = loaded;
  workspace.hidden = !loaded;
  $("#filter-views").hidden = !loaded;
  $("#draft-toolbar").hidden = !loaded;
  $("#add").disabled = !loaded || draft.model.imports || blocked();
  $("#check-drop").disabled = !loaded || blocked();
  $("#undo-edit").disabled = busy || !draft.canUndo;
  $("#redo-edit").disabled = busy || !draft.canRedo;
  $("#draft-state").textContent = draft.dirty
    ? (recoverable ? "Draft has changes" : "Draft has changes. Publish or download before reloading.")
    : draft.unpublished ? "New draft · not published" : "No draft changes";
  files.update();
}

async function run(work) {
  if (busy) return;
  busy = true;
  report("");
  synchronize();
  try { await work(); }
  catch (error) { report(String(error)); }
  finally { busy = false; synchronize(); }
}

function keepDraft() {
  recoverable = draft.persist();
  synchronize();
}

function record(rules, field, selection = selected) {
  selected = selection;
  draft.record(rules, selected, field);
  ruleList.render();
  keepDraft();
}

function showCategories(category, focus = false) {
  if (!draft.model) return;
  setView("customize");
  customize(draft.model, category);
  if (focus) detail.querySelector("h2")?.focus();
}

function openRule(rule, { view: panel = "Appearance", base } = {}) {
  if (!draft.model || blocked()) return false;
  selected = rule;
  setView("rules");
  ruleList.render();
  renderRule(rule, panel);
  const select = detail.querySelector(".filter-preview-choice select");
  if (base && select && Array.from(select.options).some(option => option.value === base)) {
    select.value = base;
    select.dispatchEvent(new Event("change"));
  }
  if (rule) detail.querySelector("h2")?.focus();
  else ruleList.focus();
  return true;
}

function showTest(base) {
  if (!draft.model || blocked()) return;
  setView("test");
  itemTest.open(base);
}

function renderSnapshot() {
  ruleList.render();
  if (view === "rules" && selected) renderRule(selected);
  else if (view === "test") itemTest.refresh();
  else if (view === "compare") renderComparison();
  else showCategories();
  keepDraft();
}

function openDraft(source, text) {
  draft.open(source, text);
  selected = undefined;
  ruleList.reset();
  if (draft.model) {
    setView("customize");
    renderSnapshot();
  } else keepDraft();
}

const files = mountFilterFiles({
  draft, openDraft, blocked, isBusy: () => busy, run, report,
  recoverDraft(entry) {
    selected = draft.recover(entry);
    renderSnapshot();
    report("Recovered your unsaved draft from this tab.");
  },
});
const ruleList = mountRuleList({ draft, getSelection: () => selected, openRule });
const openNewRule = mountNewRule({
  draft, blocked,
  onAdded(rule) {
    ruleList.reset();
    record([rule], undefined, rule);
    openRule(rule, { view: "Matching" });
    report("Item rule added to the draft.");
  },
});
const itemTest = mountItemTest({ draft, blocked, openRule, openNewRule, showTest });
const renderRule = mountRuleEditor({
  detail, draft, blocked, record, synchronize, report, run, openRule, getQuery: () => ruleList.query,
  showCategories: category => showCategories(category, true), inspectItem: showTest,
  browserOnly: files.browserOnly, loadSoundFile: files.loadSoundFile,
});
const customize = mountCustomization({
  detail, blocked, openRule, record: rule => record([rule]),
  inspectSample(item) {
    showTest();
    itemTest.useSample(item);
  },
});

$("#browse-mode").onclick = () => { if (!blocked()) showCategories(undefined, true); };
$("#rules-mode").onclick = () => openRule(selected);
$("#check-drop").onclick = () => showTest(detail.querySelector(".filter-preview-choice select")?.value);
$("#compare-mode").onclick = () => {
  if (blocked()) return;
  setView("compare");
  renderComparison();
  $("#compare-title").focus();
};
detail.addEventListener("focusout", () => draft.finishEdit());
for (const [direction, message] of [["undo", "Draft edit undone."], ["redo", "Draft edit restored."]]) {
  $("#" + direction + "-edit").onclick = () => {
    selected = draft.step(direction, selected);
    renderSnapshot();
    report(message);
  };
}
$("#get-started").onclick = () => $("#starter").click();
$("#open-existing").onclick = () => $("#import").click();

if (window.__OVERLAY_VERSION__) {
  $("#filter-version").textContent = "Build " + window.__OVERLAY_VERSION__;
  $("#filter-version").hidden = false;
}
run(files.initialize);
