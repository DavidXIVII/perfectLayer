import { $ } from "../dom.js";

export function createStashView({ state, activity, call, message, savePriceSettings }) {
  function render() {
    const each = { divine: "3d", chaos: "90c", exalted: "360e" }[state.currency] ?? "3d";
    $("#page").innerHTML = `
      <div class="stash-settings">
        <div class="stash-pickers">
          <div class="stash-picker">
            <label for="stash-empty">Empty-slot prices</label>
            <input id="stash-empty" type="checkbox" role="switch" aria-describedby="stash-empty-hint">
            <p id="stash-empty-hint">Shows price tags even when a slot is empty.</p>
          </div>
          <div class="stash-picker">
            <label for="stash-breakdown">Stack breakdown</label>
            <input id="stash-breakdown" type="checkbox" role="switch" aria-describedby="stash-breakdown-hint">
            <p id="stash-breakdown-hint">Hover a price tag to see each price and the stack total.</p>
          </div>
        </div>
        <figure class="stash-example">
          <figcaption>In-game example</figcaption>
          <div class="stash-example-slots">
            <div class="stash-example-slot" role="group" aria-label="Occupied slot, stack of two">
              <img src="./art/stash-divine.png" alt="Divine Orb">
              <span class="stash-example-count">2</span>
              <span class="stash-example-price">${each}</span>
            </div>
            <div class="stash-example-slot" role="group" aria-label="Empty slot">
              <span class="stash-example-price" id="stash-example-empty">${each}</span>
            </div>
          </div>
          <table id="stash-example-breakdown" aria-label="Example stack breakdown">
            <thead><tr><th scope="col">Currency</th><th scope="col">Each</th><th scope="col">Total</th></tr></thead>
            <tbody>
              <tr><th scope="row">Divine</th><td>3</td><td>6</td></tr>
              <tr><th scope="row">Chaos</th><td>90</td><td>180</td></tr>
              <tr><th scope="row">Exalted</th><td>360</td><td>720</td></tr>
            </tbody>
          </table>
        </figure>
      </div>`;
    const empty = $("#stash-empty");
    const breakdown = $("#stash-breakdown");
    const emptyPrice = $("#stash-example-empty");
    const breakdownExample = $("#stash-example-breakdown");

    function updateExample() {
      emptyPrice.hidden = !empty.checked;
      breakdownExample.hidden = !breakdown.checked;
    }

    empty.checked = state.empty;
    breakdown.checked = state.stash.breakdown;
    updateExample();

    empty.onchange = breakdown.onchange = async event => {
      if (activity.applyingPriceSettings) return;
      const control = event.currentTarget;
      const show = control.checked;
      empty.disabled = breakdown.disabled = true;
      updateExample();
      try {
        if (control === empty) {
          await savePriceSettings({ empty: show }, empty);
        } else {
          activity.applyingPriceSettings = true;
          state.stash = await call("apply_stash", { price_path: state.price_path, ...state.stash, breakdown: show });
          message("Stash settings saved.");
        }
      } catch {
        control.checked = control === empty ? state.empty : state.stash.breakdown;
      } finally {
        if (control === breakdown) activity.applyingPriceSettings = false;
        empty.disabled = breakdown.disabled = false;
        updateExample();
      }
    };
  }
  return { render };
}
