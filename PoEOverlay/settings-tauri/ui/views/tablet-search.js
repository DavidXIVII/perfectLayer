import { $, esc } from "../dom.js";
import { bindRegexQueryBox, regexQueryBox } from "../components/regex-query-box.js";

export function createTabletSearchView(session) {
  const { state } = session;
  let tablet = "Ritual";
  let picked = {};

  function query(){let required=[],alternatives=[];for(let [fragment,v] of Object.entries(picked))(v.group==="all"?required:alternatives).push(fragment);return [...required.map(x=>`"${x}"`),...(alternatives.length?[`"(${alternatives.join("|")})"`]:[])].join(" ")}
  function render(){
    const rows=state.catalog[tablet]||[];
    $("#page").innerHTML=`
      ${regexQueryBox("Choose a mod to start")}
      <div class="builder-toolbar">
        <div><label for="tablet">Tablet type</label><select id="tablet">${Object.keys(state.catalog).map(t=>`<option value="${esc(t)}" ${t===tablet?"selected":""}>${esc(t)}</option>`).join("")}</select></div>
        <div class="affix-search"><label for="filter">Find a mod</label><input id="filter" placeholder="e.g. Omens" autocomplete="off"></div>
      </div>
      <div class="builder-layout">
        <div class="catalog"><div class="catalog-heading"><span>Mod</span><span>Match rule</span></div><div class="list" id="affixes">${rows.map(([grade,label,fragment],i)=>`<div class="affix-row" data-label="${esc(label.toLowerCase())}"><span class="grade">${esc(grade)}</span><div class="affix-copy"><span>${esc(label)}</span><span class="affix-type">${esc(state.affix_types[label]||"")}</span></div><select class="affix-match" data-index="${i}" aria-label="Match rule for ${esc(label)}">${[["", "Ignore"], ["all", "Required"], ["any", "One of"]].map(([value, text])=>`<option value="${value}" ${(picked[fragment]?.group || "")===value?"selected":""}>${text}</option>`).join("")}</select></div>`).join("")}</div></div>
        <aside class="selection-panel">
          <h2>Your search</h2>
          ${[["all", "Must have all"], ["any", "Must have at least one"]].map(([group, title])=>`
            <div class="selection-group"><h3>${title}</h3><div class="selection-list">
              ${Object.entries(picked).filter(([, item])=>item.group===group).map(([fragment, item])=>`
                <div class="selected-affix"><span>${esc(item.label)}</span><button class="text-button" data-unpick="${esc(fragment)}" aria-label="Remove ${esc(item.label)}">Remove</button></div>
              `).join("") || "<span>No mods selected</span>"}
            </div></div>`).join("")}
        </aside>
      </div>`;
    $("#tablet").onchange=event=>{
      tablet=event.target.value;
      const valid=new Set(state.catalog[tablet].map(row=>row[2]));
      for(const fragment of Object.keys(picked))if(!valid.has(fragment))delete picked[fragment];
      render();
    };
    function refreshSelection(selector) {
      const filter = $("#filter").value;
      render();
      $("#filter").value = filter;
      $("#filter").dispatchEvent(new Event("input"));
      ($(selector) || $("#filter")).focus();
    }
    document.querySelectorAll("[data-index]").forEach(select=>select.onchange=()=>{
      const [,label,fragment]=rows[Number(select.dataset.index)];
      if(select.value) picked[fragment]={group:select.value,label};
      else delete picked[fragment];
      refreshSelection(`[data-index="${select.dataset.index}"]`);
    });
    document.querySelectorAll("[data-unpick]").forEach(button=>button.onclick=()=>{
      delete picked[button.dataset.unpick];
      const index = rows.findIndex(row=>row[2]===button.dataset.unpick);
      refreshSelection(`[data-index="${index}"]:not([hidden] *)`);
    });
    $("#filter").oninput=event=>document.querySelectorAll("[data-label]").forEach(row=>row.hidden=!row.dataset.label.includes(event.target.value.trim().toLowerCase()));
    const updatePreview = bindRegexQueryBox($("#page"), session, () => {
      tablet = "Ritual";
      picked = {};
      render();
      $("#page [data-search-reset]").focus();
    }, snapshot);
    updatePreview(query());
  }
  function snapshot() { return { page: "builder", tablet, picked }; }
  function restore(saved) {
    if (!Object.hasOwn(state.catalog, saved.tablet)) throw new Error("Tablet unavailable.");
    tablet = saved.tablet;
    picked = { ...saved.picked };
  }
  return { render, restore, snapshot };
}
