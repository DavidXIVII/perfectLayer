import { esc } from "../dom.js";
import { STASH_SEARCH_LIMIT } from "../stash-search.js";
import { bindSearchActions, searchActions } from "./search-actions.js";

export function bindRegexWheel(scroller) {
  const listeners = new AbortController();
  const options = { signal: listeners.signal };
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
  let surface = scroller;
  let target;
  let frame;
  let previousPosition;

  function stop() {
    cancelAnimationFrame(frame);
    frame = target = previousPosition = undefined;
  }

  function step() {
    const position = surface.scrollTop;
    const remaining = target - position;
    if (Math.abs(remaining) <= 1) {
      surface.scrollTop = target;
      stop();
      return;
    }
    if (position === previousPosition) {
      stop();
      return;
    }
    previousPosition = position;
    surface.scrollTop = position + Math.sign(remaining) * Math.max(1, Math.abs(remaining) * 0.45);
    frame = requestAnimationFrame(step);
  }

  scroller.addEventListener("wheel", event => {
    // Keep precision scrolling, zoom, and wheels over native form controls with the browser.
    const discrete = event.deltaMode === WheelEvent.DOM_DELTA_LINE ||
      (event.deltaMode === WheelEvent.DOM_DELTA_PIXEL && Math.abs(event.deltaY) >= 40 &&
        event.wheelDeltaY && event.wheelDeltaY % 120 === 0);
    if (!discrete || !event.cancelable || reducedMotion.matches || event.deltaX ||
        event.ctrlKey || event.shiftKey || event.target.closest("textarea, select, input[type=number]")) {
      stop();
      return;
    }
    const delta = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? event.deltaY * 16 : event.deltaY;
    const list = event.target.closest("body[data-view=crafting] .waystone-mods.list");
    const scrollsHere = list && (delta < 0
      ? list.scrollTop > 0
      : list.scrollTop < list.scrollHeight - list.clientHeight - 1);
    const nextSurface = scrollsHere ? list : scroller;
    if (nextSurface !== surface) {
      stop();
      surface = nextSurface;
    }
    const max = surface.scrollHeight - surface.clientHeight;
    const next = Math.max(0, Math.min(max, (target ?? surface.scrollTop) + delta));
    if (next === surface.scrollTop && frame === undefined) return;
    event.preventDefault();
    target = next;
    if (frame === undefined) frame = requestAnimationFrame(step);
  }, { ...options, passive: false });
  scroller.addEventListener("pointerdown", stop, options);
  scroller.addEventListener("keydown", stop, options);
  reducedMotion.addEventListener("change", stop, options);
  return () => {
    stop();
    listeners.abort();
  };
}

export function regexQueryBox(placeholder) {
  return `
    <div class="regex-query-bar">
      <div class="regex-query-field">
        <label for="regex-query">Length <span id="regex-length"></span></label>
        <textarea id="regex-query" class="preview" aria-label="Search query" readonly rows="3" placeholder="${esc(placeholder)}"></textarea>
        <p id="regex-limit" role="status" hidden></p>
      </div>
      ${searchActions()}
    </div>`;
}

export function bindRegexQueryBox(root, session, reset, snapshot) {
  const box = root.querySelector(".regex-query-bar");
  const field = box.querySelector("#regex-query");
  const length = box.querySelector("#regex-length");
  const status = box.querySelector("#regex-limit");
  const updateActions = bindSearchActions(box, session, () => field.value, reset, snapshot);

  return (query, error = "") => {
    field.value = query;
    length.textContent = `· ${query.length}/${STASH_SEARCH_LIMIT}`;
    status.textContent = error || (query.length > STASH_SEARCH_LIMIT
      ? `Remove filters until the search fits in ${STASH_SEARCH_LIMIT} characters.` : "");
    status.hidden = !status.textContent;
    updateActions();
  };
}
