import { $, esc } from "../dom.js";

const PAGE_SIZE = 50;

export function createSavedSearchesView({ state, call, message }, groups, navigate, openBuilder) {
  let filter = "";
  let page = 0;
  let draft;
  let saving = false;

  async function openEditor(name, duplicate = false) {
    const opened = draft = {
      old: duplicate ? null : name,
      name: duplicate ? name + " copy" : name ?? "",
      query: name === null ? "" : state.library[name],
      originalQuery: name === null ? undefined : state.library[name],
      originalBuilder: state.builder_drafts?.[name] ?? null
    };
    if (!await openBuilder(opened, name === null ? undefined : state.builder_drafts?.[name]) && draft === opened) {
      navigate("regex-edit");
      $("#regex-name")?.focus();
    }
  }

  function renderList(container) {
    const windows = Object.keys(state.windows);
    container.innerHTML = `
      <div class="regex-index-toolbar">
        <h2>All regexes</h2>
        <input type="search" id="regex-filter" aria-label="Search saved regexes" placeholder="Search saved regexes" value="${esc(filter)}">
        <button class="primary" id="new-regex">New regex</button>
      </div>
      <div id="regex-results"></div>
      <div class="regex-pagination" id="regex-pagination" hidden>
        <button type="button" class="secondary" id="regex-prev" aria-label="Previous page">Previous</button>
        <span id="regex-range" role="status"></span>
        <button type="button" class="secondary" id="regex-next" aria-label="Next page">Next</button>
      </div>`;
    const results = $("#regex-results");
    const pagination = $("#regex-pagination");
    const previous = $("#regex-prev");
    const next = $("#regex-next");
    const entries = Object.keys(state.library).sort((a, b) => a.localeCompare(b))
      .map(name => ({ name, key: name.toLowerCase(), query: state.library[name].toLowerCase() }));

    function renderRows() {
      const term = filter.trim().toLowerCase();
      const matches = term ? entries.filter(entry => entry.key.includes(term) || entry.query.includes(term)) : entries;
      page = Math.min(page, Math.max(0, Math.ceil(matches.length / PAGE_SIZE) - 1));
      const start = page * PAGE_SIZE;
      const names = matches.slice(start, start + PAGE_SIZE).map(entry => entry.name);
      pagination.hidden = matches.length <= PAGE_SIZE;
      $("#regex-range").textContent = `${start + 1}–${start + names.length} of ${matches.length}`;
      previous.disabled = page === 0;
      next.disabled = start + names.length >= matches.length;
      if (!names.length) {
        results.innerHTML = '<p class="empty" role="status">No matching saved regexes.</p>';
        return;
      }
      results.innerHTML = `<table class="regex-index-table">
        <thead><tr><th scope="col">Name</th><th scope="col">Groups</th><th scope="col">Actions</th></tr></thead>
        <tbody>${names.map(name => {
          const attached = windows.filter(group => state.windows[group].rows?.includes(name));
          return `<tr data-regex="${esc(name)}">
            <th scope="row">${esc(name)}</th>
            <td data-groups>${esc(attached.join(", ") || "Unattached")}</td>
            <td><div class="regex-row-actions">
              <button class="secondary" data-edit>Edit</button>
              <details><summary class="secondary">Attach</summary><div class="regex-dropdown">
                ${windows.map(group => `<label><input type="checkbox" data-group="${esc(group)}" ${attached.includes(group) ? "checked" : ""}> ${esc(group)}</label>`).join("") || '<span>Create an overlay group first.</span>'}
              </div></details>
              <details><summary class="secondary" aria-label="More actions for ${esc(name)}">⋯</summary><div class="regex-dropdown">
                <button class="text-button" data-duplicate>Duplicate</button>
                <button class="text-button danger" data-delete>Delete</button>
              </div></details>
            </div></td>
          </tr>`;
        }).join("")}</tbody></table>`;

      for (const row of results.querySelectorAll("[data-regex]")) {
        const name = row.dataset.regex;
        row.querySelector("[data-edit]").onclick = () => openEditor(name);
        row.querySelector("[data-duplicate]").onclick = () => openEditor(name, true);
        row.querySelector("[data-delete]").onclick = async event => {
          if (!confirm(`Delete “${name}” from the index and all groups?`)) return;
          const button = event.currentTarget;
          button.disabled = true;
          try {
            Object.assign(state, await call("delete_regex", { name, original_query: state.library[name], original_builder: state.builder_drafts?.[name] ?? null }));
            if (row.isConnected) {
              groups.render();
              $("#regex-filter").focus();
            }
          } catch {
            button.disabled = false;
          }
        };
        const memberships = [...row.querySelectorAll("[data-group]")];
        for (const checkbox of memberships) {
          checkbox.onchange = async () => {
            const group = checkbox.dataset.group;
            const checked = checkbox.checked;
            results.inert = true;
            try {
              state.windows = await call("attach_regex", { name: group, regex: name, attached: checked });
              const attached = windows.filter(key => state.windows[key].rows?.includes(name));
              row.querySelector("[data-groups]").textContent = attached.join(", ") || "Unattached";
            } catch {
              checkbox.checked = !checked;
            } finally {
              results.inert = false;
              if (checkbox.isConnected) checkbox.focus();
            }
          };
        }
      }
    }

    $("#regex-filter").oninput = event => {
      filter = event.target.value;
      page = 0;
      renderRows();
    };
    previous.onclick = () => { page--; renderRows(); };
    next.onclick = () => { page++; renderRows(); };
    $("#new-regex").onclick = () => openEditor(null);
    renderRows();
  }

  const editor = {
    reset() { draft = null; },
    confirmDiscard() {
      if (saving) return false;
      return !draft || ($("#regex-name")?.value === draft.name && $("#regex-text")?.value === draft.query)
        || confirm("Discard changes to this regex?");
    },
    render() {
      $("#page").innerHTML = `<form id="regex-editor" class="panel">
        <h2>${draft.old === null ? "New regex" : "Edit regex"}</h2>
        <label for="regex-name">Name</label>
        <input id="regex-name" required value="${esc(draft.name)}">
        <label for="regex-text">Regex</label>
        <textarea id="regex-text" required></textarea>
        <div class="footer">
          <button type="button" class="secondary" id="cancel-regex">Cancel</button>
          <button class="primary" type="submit">Save</button>
        </div>
      </form>`;
      $("#regex-text").value = draft.query;
      $("#cancel-regex").onclick = () => navigate("library");
      $("#regex-editor").onsubmit = async event => {
        event.preventDefault();
        if (saving) return;
        const form = event.currentTarget;
        const name = $("#regex-name").value;
        const query = $("#regex-text").value;
        saving = true;
        for (const control of form.elements) control.disabled = true;
        form.setAttribute("aria-busy", "true");
        try {
          Object.assign(state, await call("save_regex", { old: draft.old, name, query, original_query: draft.originalQuery, original_builder: draft.originalBuilder }));
          saving = false;
          if (form.isConnected) {
            Object.assign(draft, { name, query });
            navigate("library");
          }
          message("Regex saved.");
        } catch {
          for (const control of form.elements) control.disabled = false;
          form.removeAttribute("aria-busy");
          $("#regex-name")?.focus();
        } finally {
          saving = false;
        }
      };
    }
  };

  return { render: () => groups.render(renderList), confirmDiscard: groups.confirmDiscard, editor };
}
