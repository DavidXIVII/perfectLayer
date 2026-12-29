import { STASH_SEARCH_LIMIT } from "../stash-search.js";

export function searchActions() {
  return `
    <div class="search-actions" role="group" aria-label="Search actions">
      <button type="button" class="text-button" data-search-copy>Copy</button>
      <button type="button" class="text-button" data-search-save aria-controls="search-save-form" aria-expanded="false">Save</button>
      <button type="button" class="text-button" data-search-reset>Reset</button>
    </div>
    <form id="search-save-form" class="search-save-form" hidden>
      <label>Search name<input name="searchName" required autocomplete="off"></label>
      <button type="submit" class="secondary">Save to Quick Regex</button>
    </form>`;
}

export function bindSearchActions(root, { state, call, copy, message, builderEdit }, getQuery, reset, snapshot) {
  const copyButton = root.querySelector("[data-search-copy]");
  const saveButton = root.querySelector("[data-search-save]");
  const resetButton = root.querySelector("[data-search-reset]");
  const form = root.querySelector("#search-save-form");
  const nameField = form.elements.searchName;
  const submit = form.querySelector("button");
  let saving = false;
  if (builderEdit) {
    nameField.value = builderEdit.name;
    nameField.oninput = () => {
      builderEdit.name = nameField.value;
      update();
    };
    saveButton.hidden = true;
    submit.textContent = "Save regex";
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.className = "secondary";
    cancel.textContent = "Cancel";
    cancel.onclick = builderEdit.cancel;
    form.append(cancel);
    form.hidden = false;
  }

  function update() {
    const query = getQuery();
    const valid = Boolean(query.trim()) && query.length <= STASH_SEARCH_LIMIT;
    copyButton.disabled = !valid;
    saveButton.disabled = !valid || saving;
    resetButton.disabled = saving;
    submit.disabled = saveButton.disabled || !nameField.value.trim();
  }

  function showForm(visible) {
    form.hidden = !visible;
    saveButton.setAttribute("aria-expanded", String(visible));
    if (visible) nameField.focus();
  }

  copyButton.onclick = () => copy(getQuery());
  saveButton.onclick = () => showForm(form.hidden);
  resetButton.onclick = () => {
    reset();
    root.closest("main")?.scrollTo(0, 0);
  };
  if (!builderEdit) nameField.oninput = update;
  form.onsubmit = async event => {
    event.preventDefault();
    if (submit.disabled) return;
    const name = nameField.value.trim();
    const query = getQuery();
    saving = true;
    const editSurface = builderEdit ? root.closest("#page") : null;
    if (editSurface) {
      builderEdit.saving = true;
      editSurface.inert = true;
      editSurface.setAttribute("aria-busy", "true");
    }
    update();
    try {
      const builder = snapshot?.();
      const result = await call("save_regex", builderEdit
        ? { old: builderEdit.old, name, query, builder,
            original_query: builderEdit.originalQuery, original_builder: builderEdit.originalBuilder }
        : { name, query, quick_regex: true, builder });
      Object.assign(state, result);
      if (builderEdit) {
        if (form.isConnected) builderEdit.saved();
        message("Regex saved.");
        return;
      }
      const set = result.quick_regex_set;
      message(state.windows[set]?.enabled
        ? `Saved “${name}” to Quick Regex.`
        : `Saved “${name}” to ${set}. Show it from the in-game Quick Regex picker.`);
      if (form.isConnected) {
        form.reset();
        showForm(false);
      }
    } catch {
      // The request reports the error and keeps the search name available for retry.
    } finally {
      saving = false;
      if (editSurface) {
        builderEdit.saving = false;
        editSurface.inert = false;
        editSurface.removeAttribute("aria-busy");
      }
      if (form.isConnected) {
        update();
        if (form.hidden) saveButton.focus();
      }
    }
  };
  update();
  return update;
}
