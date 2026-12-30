import { $, element } from "./dom.js";
import { createPreset } from "./loot-filter-categories.js";
import { serializeFilter } from "./loot-filter-model.js";
import { labelFor, rulePosition } from "./loot-filter-rules.js";

export function mountFilterFiles({ draft, openDraft, recoverDraft, blocked, isBusy, run, report }) {
  const desktop = window.__TAURI_INTERNALS__;
  const browserOnly = !desktop || Boolean(window.__LOOT_FILTER_DEMO__);
  const invoke = (action, payload = {}) => desktop.invoke("loot_filter", { action, payload });
  const source = $("#source");
  const selection = $("#selection");
  const importFile = $("#import-file");
  const starterDialog = $("#starter-dialog");
  const dialog = $("#dialog");
  const apply = $("#apply");
  const copy = $("#copy");
  const restore = $("#restore");
  let followed = new Map();
  let action, closing;

  function selectDraft() {
    const current = draft.source;
    source.value = !current ? "" : ["starter", "imported"].includes(current.kind) ? "import" : current.name;
  }

  function showFile(file, text, note) {
    source.querySelector('option[value="import"]')?.remove();
    if (["starter", "imported"].includes(file.kind)) {
      source.append(new Option(file.name + " (" + note + ")", "import"));
    }
    openDraft(file, text);
    selectDraft();
    selection.textContent = file.kind === "starter" ? "Publish a copy to use this starter filter in PoE 2."
      : file.kind === "imported" ? (browserOnly ? "Download a copy to keep your edits." : "Save a copy to add this filter to PoE 2.")
      : file.kind === "followed" ? "Followed filter · publish edits as a local copy."
      : "Local filter · " + file.name;
  }

  async function read(name) {
    const kind = followed.has(name) ? "followed" : "local";
    showFile({ name, kind }, await invoke("read", { name }));
  }

  async function list(preferred) {
    const { files, online, selected, directory } = await invoke("list");
    followed = new Map((online ?? []).map(filter => ["online:" + filter.id, filter.title]));
    source.replaceChildren(new Option("Choose a filter", ""), ...files.map(file => new Option(file, file)));
    if (followed.size) {
      const group = element("optgroup");
      group.label = "Followed filters";
      for (const [id, title] of followed) group.append(new Option(title, id));
      source.append(group);
    }
    const saved = files.includes(selected) ? selected : "online:" + selected;
    const exists = key => files.includes(key) || followed.has(key);
    source.value = exists(preferred) ? preferred : exists(saved) ? saved : "";
    selection.textContent = directory ? "PoE 2 filter folder: " + directory : "";
    return source.value;
  }

  async function refresh(preferred) {
    const file = await list(preferred);
    if (file) await read(file);
    else openDraft(undefined, undefined);
  }

  function canDiscard(message) {
    return !isBusy() && ((!draft.unpublished && !draft.dirty && !blocked()) || window.confirm(message));
  }

  source.onchange = () => {
    const file = source.value;
    if (!file || !canDiscard("Discard this draft?")) return selectDraft();
    run(async () => {
      try { await read(file); }
      catch (error) { selectDraft(); throw error; }
    });
  };
  $("#starter").onclick = () => {
    if (canDiscard("Discard this draft and start a new filter?")) starterDialog.showModal();
  };
  $("#cancel-starter").onclick = () => starterDialog.close();
  $("#starter-form").onsubmit = event => {
    event.preventDefault();
    starterDialog.close();
    const strictness = $("#strictness").value;
    const name = strictness === "strict" ? "CompanionIO Strict.filter" : "CompanionIO Standard.filter";
    showFile({ name, kind: "starter" }, serializeFilter(createPreset(strictness)), "draft");
  };

  $("#import").onclick = () => {
    if (canDiscard("Discard this draft and open another file?")) importFile.click();
  };
  importFile.onchange = () => {
    const [file] = importFile.files;
    importFile.value = "";
    if (!file) return;
    run(async () => {
      if (!/\.filter$/i.test(file.name) || file.size > 8 * 1024 * 1024) throw new Error("Choose a .filter file up to 8 MiB.");
      const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(await file.arrayBuffer());
      if (text.includes("\0")) throw new Error("Choose a UTF-8 text filter.");
      showFile({ name: file.name, kind: "imported" }, text, "opened file");
      if (draft.model.imports || /\bCustomAlertSound(?:Optional)?\b/.test(text)) {
        report("Relative imports and custom sounds must also be available in the PoE 2 filter folder.");
      }
    });
  };
  $("#reload").onclick = () => {
    if (canDiscard("Discard this draft and read the filter again?")) run(() => refresh(source.value));
  };
  $("#close").onclick = () => {
    if (!canDiscard("Discard this draft and return to the game?")) return;
    closing = true;
    desktop.invoke("window_action", { action: "close" }).catch(error => {
      closing = false;
      report(String(error));
    });
  };
  window.addEventListener("beforeunload", event => {
    if (!closing && (draft.unpublished || draft.dirty || blocked())) event.preventDefault();
  });

  function review(next) {
    action = next;
    const { name, kind } = draft.source;
    const isCopy = next === "copy";
    const isRestore = next === "restore";
    $("#review-title").textContent = isRestore ? "Restore previous filter" : browserOnly ? "Download filter" : "Review & publish";
    $("#confirm").textContent = browserOnly ? "Download" : isCopy ? "Publish copy" : isRestore ? "Restore" : "Publish and back up";
    $("#copy-label").hidden = !isCopy;
    $("#copy-name").required = isCopy;
    $("#copy-name").value = (followed.get(name) ?? name).replace(/\.filter$/i, "") + (kind === "starter" ? "" : " (CompanionIO)");
    const edited = new Set(draft.changedRules);
    $("#summary").textContent = isRestore
      ? "Restore the previous saved version of " + name + ". Any draft changes will be discarded."
      : edited.size + " edited " + (edited.size === 1 ? "rule" : "rules") +
        ". The game filter will " + (isCopy ? "be written as a new file." : "replace " + name + " after a backup.");
    const list = $("#edited-rules");
    list.replaceChildren();
    if (!isRestore) {
      for (const rule of draft.model.parts) {
        if (!edited.has(rule)) continue;
        const row = element("li");
        const details = element("details");
        details.append(element("summary", "Rule " + rulePosition(draft.model, rule) + " · " + labelFor(rule) + " · " + (rule.enabled ? rule.kind : "Disabled")),
          element("pre", rule.lines.join("")));
        row.append(details);
        list.append(row);
      }
    }
    list.hidden = !list.childElementCount;
    dialog.showModal();
  }

  apply.onclick = () => review("apply");
  copy.onclick = () => review("copy");
  restore.onclick = () => review("restore");
  $("#cancel").onclick = () => dialog.close();
  $("#review").onsubmit = event => {
    event.preventDefault();
    const target = $("#copy-name").value.trim().replace(/\.filter$/i, "") + ".filter";
    const { source: file, original, text } = draft;
    const publishing = action;
    dialog.close();
    if (browserOnly) {
      const link = element("a");
      link.href = URL.createObjectURL(new Blob([text], { type: "application/octet-stream" }));
      link.download = target;
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 60000);
      report("Download requested for " + target + ".");
      return;
    }
    run(async () => {
      const mode = publishing === "copy" && ["imported", "starter"].includes(file.kind) ? "import" : publishing;
      const result = await invoke(mode, { name: file.name, original, draft: text, target });
      if (publishing === "copy") {
        try { await list(target); }
        catch { source.append(new Option(target, target)); }
        showFile({ name: target, kind: "local" }, text);
        report("Copy saved. Select " + target + " under PoE 2 Options → Game → Item Filter.");
      } else {
        showFile(file, publishing === "restore" ? result : text);
        report("Saved. Use Reload beside Item Filter in PoE 2 Options → Game.");
      }
    });
  };

  return {
    browserOnly,
    loadSoundFile: (bytes, index) => browserOnly ? "Demo-alert-" + index + ".mp3"
      : invoke("load_sound", { bytes: Array.from(new Uint8Array(bytes)) }),
    update() {
      const busy = isBusy();
      const kind = draft.source?.kind;
      source.disabled = busy;
      $("#reload").disabled = busy;
      $("#import").disabled = busy;
      $("#starter").disabled = busy;
      $("#close").hidden = browserOnly;
      $(".filter-file-actions").hidden = !desktop;
      apply.hidden = browserOnly || kind !== "local";
      apply.disabled = apply.hidden || !draft.dirty || blocked();
      copy.disabled = !kind || blocked();
      copy.className = apply.hidden ? "primary" : "secondary";
      copy.textContent = browserOnly ? "Review download" : "Review copy";
      restore.hidden = browserOnly;
      restore.disabled = kind !== "local" || busy;
    },
    async initialize() {
      const recovery = draft.readRecovery();
      try { if (desktop) await refresh(recovery?.name); }
      catch (error) { if (!recovery) throw error; }
      if (!recovery) {
        if (browserOnly && window.__LOOT_FILTER_PREVIEW_FILE__) {
          const { name, text } = await window.__LOOT_FILTER_PREVIEW_FILE__;
          showFile({ name, kind: "imported" }, text, "current PoE 2 filter");
        }
        return;
      }
      if (recovery.imported || draft.source?.name !== recovery.name || draft.original !== recovery.original) {
        showFile({ name: recovery.name, kind: recovery.starterDraft ? "starter" : "imported" }, recovery.original, "recovered draft");
      }
      recoverDraft(recovery.draft);
    },
  };
}
