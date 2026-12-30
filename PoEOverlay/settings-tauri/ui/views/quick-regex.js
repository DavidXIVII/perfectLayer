import { $, esc } from "../dom.js";

export function createQuickRegexView({ state, call, message }) {
  let setDraft;
  let setSnapshot;
  let renderIndex;

  function confirmDiscard() {
    if (!setDraft) return true;
    readSetDraft();
    return JSON.stringify(setDraft) === setSnapshot || confirm("Discard unsaved overlay changes?");
  }

  function reset() {
    setDraft = null;
  }

  function readSetDraft() {
    if (setDraft && $("#set-name")) {
      setDraft.name = $("#set-name").value;
      setDraft.enabled = $("#set-enabled").checked;
    }
  }

  function openSet(name) {
    const saved = name === null ? null : state.windows[name];
    setDraft = {
      old: name,
      name: name || "",
      enabled: saved ? Boolean(saved.enabled) : true,
      rows: [...(saved?.rows ?? [])]
    };
    setSnapshot = JSON.stringify(setDraft);
  }
  function render(allRegexes = renderIndex) {
    renderIndex = allRegexes;
    const names = Object.keys(state.windows);
    const available = setDraft ? Object.keys(state.library)
      .filter(name=>!setDraft.rows.includes(name))
      .sort((a,b)=>a.localeCompare(b)) : [];
    const selected = setDraft?.old;
    $("#page").innerHTML = `
      <div class="set-layout">
        <section class="set-sidebar">
          <button id="all-regexes" class="set-choice ${setDraft ? "" : "active"}" aria-pressed="${!setDraft}">All regexes</button>
          <div class="set-heading"><h2>Overlay groups</h2><button id="new-set" class="text-button">New group</button></div>
          <div class="set-list">${names.map((name, index) => `<div class="regex-group-row">
            <button class="set-choice ${name===selected?"active":""}" data-set="${esc(name)}"><span>${esc(name)}</span><small>${state.windows[name].enabled?"Opens by default":"On demand"}</small></button>
            <input class="regex-group-default" type="checkbox" role="switch" data-group-default="${esc(name)}" aria-label="Open ${esc(name)} by default" ${state.windows[name].enabled ? "checked" : ""}>
            <button class="icon-button" data-move-group="${esc(name)}" data-offset="-1" aria-label="Move ${esc(name)} up" ${index === 0 ? "disabled" : ""}>↑</button>
            <button class="icon-button" data-move-group="${esc(name)}" data-offset="1" aria-label="Move ${esc(name)} down" ${index === names.length - 1 ? "disabled" : ""}>↓</button>
          </div>`).join("") || '<p class="empty">Create an overlay to group saved searches.</p>'}</div>
        </section>
        <section class="set-editor" id="regex-index-content">${setDraft ? `
          <div class="set-editor-header"><div><h2>${selected ? "Edit overlay" : "New overlay"}</h2></div></div>
          <div class="set-fields">
            <div><label for="set-name">Overlay name</label><input id="set-name" maxlength="100" value="${esc(setDraft.name)}" placeholder="e.g. Ritual tablets"></div>
            <label class="set-enable"><input id="set-enabled" type="checkbox" ${setDraft.enabled?"checked":""}> Show by default</label>
          </div>
          <div class="set-rows-heading"><div><h3>Saved searches in this overlay</h3><p>Click a search in game to copy it.</p></div><span>${setDraft.rows.length} selected</span></div>
          <div class="set-rows">${setDraft.rows.map((name,index)=>`<div class="set-row"><span class="set-row-name">${esc(name)}${name in state.library?"":' <small>Unavailable</small>'}</span><button class="icon-button" data-up="${index}" aria-label="Move ${esc(name)} up" ${index===0?"disabled":""}>↑</button><button class="icon-button" data-down="${index}" aria-label="Move ${esc(name)} down" ${index===setDraft.rows.length-1?"disabled":""}>↓</button><button class="text-button" data-remove="${index}">Remove</button></div>`).join("") || '<p class="empty">No searches added yet.</p>'}</div>
          <div class="set-add"><select id="available-search" aria-label="Choose a saved search">${available.map(name=>`<option value="${esc(name)}">${esc(name)}</option>`).join("")||'<option value="">No available saved searches</option>'}</select><button class="text-button" id="add-search" ${available.length?"":"disabled"}>Add search</button></div>
          <div class="set-footer">${selected ? '<button class="text-button danger" id="delete-set">Delete overlay</button>' : '<span></span>'}<div><button class="secondary" id="cancel-set">Cancel</button><button class="primary" id="save-set">Save overlay</button></div></div>
        ` : ""}</section>
      </div>`;
    document.querySelectorAll("[data-set]").forEach(button=>button.onclick=()=>{
      if (button.dataset.set===setDraft?.old || !confirmDiscard()) return;
      openSet(button.dataset.set); render();
    });
    document.querySelectorAll("[data-move-group]").forEach(button => button.onclick = async () => {
      const { moveGroup: name, offset } = button.dataset;
      const sidebar = button.closest(".set-sidebar");
      sidebar.inert = true;
      try {
        state.windows = await call("move_window", { name, offset: Number(offset) });
        if (sidebar.isConnected) {
          readSetDraft();
          render();
          [...document.querySelectorAll("[data-set]")].find(choice => choice.dataset.set === name)?.focus();
        }
      } catch {
        sidebar.inert = false;
        button.focus();
      } finally {
        sidebar.inert = false;
      }
    });
    $("#new-set").onclick=()=>{if(confirmDiscard()){openSet(null);render();$("#set-name").focus()}};
    document.querySelectorAll("[data-group-default]").forEach(input => input.onchange = async () => {
      const name = input.dataset.groupDefault;
      const enabled = input.checked;
      input.disabled = true;
      try {
        state.windows = await call("set_window_default", { name, enabled });
        if (input.isConnected) {
          const choice = input.previousElementSibling;
          choice.querySelector("small").textContent = enabled ? "Opens by default" : "On demand";
          if (setDraft?.old === name) {
            setDraft.enabled = enabled;
            $("#set-enabled").checked = enabled;
            setSnapshot = JSON.stringify({ ...JSON.parse(setSnapshot), enabled });
          }
        }
      } catch {
        input.checked = !enabled;
      } finally {
        input.disabled = false;
      }
    });
    $("#all-regexes").onclick = () => {
      if (!setDraft || !confirmDiscard()) return;
      reset();
      render();
      $("#all-regexes").focus();
    };
    if (!setDraft) {
      renderIndex($("#regex-index-content"));
      return;
    }
    $("#cancel-set").onclick=()=>{if(confirmDiscard()){openSet(setDraft.old && state.windows[setDraft.old] ? setDraft.old : (names[0] ?? null));render()}};
    $("#add-search").onclick=()=>{readSetDraft();const name=$("#available-search").value;if(name&&!setDraft.rows.includes(name))setDraft.rows.push(name);render()};
    for (const action of ["up","down","remove"]) {
      document.querySelectorAll("[data-"+action+"]").forEach(button=>button.onclick=()=>{
        readSetDraft();
        const index=Number(button.dataset[action]);
        if(action==="remove")setDraft.rows.splice(index,1);
        else {
          const target=index+(action==="up"?-1:1);
          if(target>=0 && target<setDraft.rows.length)
            [setDraft.rows[index],setDraft.rows[target]]=[setDraft.rows[target],setDraft.rows[index]];
        }
        render();
      });
    }
    const save = $("#save-set");
    save.onclick = async () => {
      readSetDraft();
      const name = setDraft.name.trim();
      if (!name) {
        message("Enter an overlay name.");
        $("#set-name").focus();
        return;
      }
      save.disabled = true;
      try {
        const { old, enabled, rows } = setDraft;
        state.windows = await call("save_window", { old, name, enabled, rows });
        if (save.isConnected) {
          openSet(name);
          render();
        }
        message("Overlay saved.");
      } catch {
        save.disabled = false;
      }
    };
    const remove = $("#delete-set");
    if (remove) remove.onclick = async () => {
      if (!confirm(`Delete the overlay “${setDraft.old}”? Its saved searches will remain in the library.`)) return;
      remove.disabled = true;
      try {
        state.windows = await call("delete_window", { name: setDraft.old });
        if (remove.isConnected) {
          openSet(Object.keys(state.windows).sort()[0] ?? null);
          render();
        }
        message("Overlay deleted.");
      } catch {
        remove.disabled = false;
      }
    };
  }
  return { render, confirmDiscard, reset };
}
