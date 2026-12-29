import { PRICE_CACHE_SECONDS } from "./price-age.js";
import { STASH_SEARCH_LIMIT } from "./stash-search.js";

function caselessSetName(name) {
  // Match Python's casefold equivalence, including expansions and final sigma.
  return Array.from(name, character => {
    if (character === "ı") return character;
    if (character === "ẞ") return "ss";
    return character.toUpperCase().toLowerCase();
  }).join("");
}

export function createPreviewHost(writeClipboard, { stale = false } = {}) {
  let updatedAt = Date.now() - (stale ? 94 * 60_000 : 0);
  const state = {
    league: stale ? "Conquerors of Wraeclast" : "Standard",
    leagues: stale
      ? [["Conquerors of Wraeclast", "Conquerors of Wraeclast"], ["Hardcore Conquerors of Wraeclast", "Hardcore Conquerors of Wraeclast"]]
      : [["Standard", "Standard"], ["Hardcore", "Hardcore"]],
    currency: "divine",
    empty: false,
    stash: { minimum: 0, breakdown: true },
    runeshape_highlight: "badge",
    thresholds: ["0", "200", "0"],
    catalog: { Ritual: [["T1", "Increased quantity of items", "quantity of items"]] },
    affix_types: {},
    library: { Quantity: "quantity of items" },
    builder_drafts: {},
    windows: { Tablets: { enabled: true, rows: ["Quantity"] } },
  };

  function validateThresholds(thresholds) {
    if (thresholds.length !== 3 || thresholds.some(value => !value.trim() || !Number.isFinite(Number(value)) || Number(value) < 0)) {
      throw new Error("Enter valid non-negative thresholds.");
    }
  }

  return async (action, data) => {
    switch (action) {
      case "load":
        return structuredClone(state);
      case "currency_strip":
        return { league: state.league, currency: state.currency, empty: state.empty };
      case "select_currency":
        state.currency = data.currency;
        return true;
      case "price_status":
        return { updated_at: updatedAt, refreshing: false, stale_after_seconds: PRICE_CACHE_SECONDS };
      case "refresh_prices":
        if (Date.now() - updatedAt < PRICE_CACHE_SECONDS * 1000) return false;
        await new Promise(resolve => setTimeout(resolve, 500));
        updatedAt = Date.now();
        return true;
      case "apply": {
        const { league, currency, empty, thresholds } = data;
        if (thresholds !== undefined) validateThresholds(thresholds);
        if (league !== undefined && state.league !== league) {
          state.league = league;
          updatedAt = Date.now();
        }
        if (currency !== undefined) state.currency = currency;
        if (empty !== undefined) state.empty = empty;
        if (thresholds !== undefined) state.thresholds = [...thresholds];
        return true;
      }
      case "apply_ritual":
        validateThresholds(data.thresholds);
        state.thresholds = [...data.thresholds];
        return true;
      case "apply_stash": {
        const { minimum, breakdown } = data;
        if (!Number.isFinite(minimum) || minimum < 0 || typeof breakdown !== "boolean") {
          throw new Error("Enter a valid non-negative stash minimum and hover preference.");
        }
        state.stash = { minimum, breakdown };
        return { ...state.stash };
      }
      case "copy":
        await writeClipboard(data.query);
        return true;
      case "apply_runeshape":
        if (!["badge", "outline", "off"].includes(data.highlight)) {
          throw new Error("Choose a valid Runeshaping highlight.");
        }
        state.runeshape_highlight = data.highlight;
        return state.runeshape_highlight;
      case "save_regex": {
        const name = data.name.trim();
        if (!name || !data.query.trim()) throw new Error("Enter a name and search text.");
        if (data.query.length > STASH_SEARCH_LIMIT) throw new Error(`Search text exceeds ${STASH_SEARCH_LIMIT} characters.`);
        if (data.old != null && !Object.hasOwn(state.library, data.old)) throw new Error("This entry changed in another window.");
        if (Object.keys(state.library).some(existing => existing !== data.old && caselessSetName(existing) === caselessSetName(name))) {
          throw new Error("That name is already in the library.");
        }
        delete state.builder_drafts[data.old ?? name];
        if (data.builder) Object.defineProperty(state.builder_drafts, name, {
          value: structuredClone(data.builder), enumerable: true, configurable: true, writable: true,
        });
        if (data.quick_regex) {
          const setName = Object.keys(state.windows).find(key => caselessSetName(key) === "favorites") || "Favorites";
          const group = state.windows[setName] ??= { enabled: true, rows: [] };
          if (!group.rows.includes(name)) group.rows.push(name);
          state.library[name] = data.query;
          return structuredClone({ library: state.library, windows: state.windows, builder_drafts: state.builder_drafts, quick_regex_set: setName });
        }
        if (data.old && data.old !== name) {
          delete state.library[data.old];
          for (const group of Object.values(state.windows)) {
            group.rows = group.rows.map(row => row === data.old ? name : row);
          }
        }
        state.library[name] = data.query;
        break;
      }
      case "delete_regex":
        delete state.builder_drafts[data.name];
        delete state.library[data.name];
        for (const group of Object.values(state.windows)) {
          group.rows = group.rows.filter(row => row !== data.name);
        }
        break;
      case "save_window": {
        const name = data.name.trim();
        const { old, enabled, rows } = data;
        if (!name || !Array.isArray(rows) ||
            rows.some(row => typeof row !== "string" || !Object.hasOwn(state.library, row))) {
          throw new Error("Enter a set name and valid searches.");
        }
        if (old != null && !Object.hasOwn(state.windows, old)) {
          throw new Error("This set changed in another window. Reopen Settings.");
        }
        const key = caselessSetName(name);
        if (Object.keys(state.windows).some(existing => existing !== old && caselessSetName(existing) === key)) {
          throw new Error("A set with that name already exists.");
        }
        const saved = { ...state.windows[old], enabled: Boolean(enabled), rows: [...rows] };
        state.windows = old == null
          ? { ...state.windows, [name]: saved }
          : Object.fromEntries(Object.entries(state.windows).map(([key, value]) =>
              key === old ? [name, saved] : [key, value]));
        return structuredClone(state.windows);
      }
      case "move_window": {
        const entries = Object.entries(state.windows);
        const index = entries.findIndex(([name]) => name === data.name);
        const target = index + data.offset;
        if (index < 0 || ![-1, 1].includes(data.offset) || target < 0 || target >= entries.length) {
          throw new Error("Choose a valid overlay group and direction.");
        }
        [entries[index], entries[target]] = [entries[target], entries[index]];
        state.windows = Object.fromEntries(entries);
        return structuredClone(state.windows);
      }
      case "set_window_default":
      case "attach_regex": {
        if (!Object.hasOwn(state.windows, data.name)) throw new Error("This overlay group no longer exists.");
        const group = state.windows[data.name];
        if (action === "set_window_default") {
          group.enabled = data.enabled;
        } else {
          if (!Object.hasOwn(state.library, data.regex)) throw new Error("This regex no longer exists.");
          const rows = group.rows.filter(name => name !== data.regex);
          if (data.attached && !group.rows.includes(data.regex)) group.rows.push(data.regex);
          if (!data.attached) group.rows = rows;
        }
        return structuredClone(state.windows);
      }
      case "delete_window":
        if (!Object.hasOwn(state.windows, data.name)) {
          throw new Error("This set changed in another window. Reopen Settings.");
        }
        delete state.windows[data.name];
        return structuredClone(state.windows);
      default:
        throw new Error("Unknown preview action.");
    }
    return structuredClone({ library: state.library, windows: state.windows, builder_drafts: state.builder_drafts });
  };
}
