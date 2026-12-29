import { $ } from "../dom.js";

export function createRitualView({ state, activity, call, message }, priceStatus) {
  let ritualFrame;
  let resizeObserver;
  let syncApply;

  function setVisible(visible) {
    if (ritualFrame) ritualFrame.hidden = !visible;
  }

  function render() {
    if (ritualFrame) {
      syncApply?.();
      ritualFrame.dispatchEvent(new Event("ritual-preview-shown"));
      return;
    }
    const frame = document.createElement("iframe");
    frame.className = "ritual-preview-frame";
    frame.priceStatus = priceStatus;
    frame.title = "Ritual settings and playground";
    frame.height = "420";
    frame.onload = () => {
      resizeObserver?.disconnect();
      const doc = frame.contentDocument;
      const form = doc?.querySelector("#ritual-threshold-form");
      if (!form) return;
      const content = doc.querySelector("main");
      resizeObserver = new ResizeObserver(() => {
        const height = Math.ceil(content.getBoundingClientRect().height);
        if (height && frame.height !== String(height)) frame.height = String(height);
      });
      resizeObserver.observe(content, { box: "border-box" });
      const fields = [...form.querySelectorAll("[name=threshold]")];
      const apply = form.querySelector("#save-ritual-thresholds");
      form.querySelector("#maximum-label").textContent = "Preview cap (Divine)";
      syncApply = () => {
        const valid = fields.every(field => field.validity.valid);
        const changed = fields.some((field, index) => field.valueAsNumber !== Number(state.thresholds[index]));
        apply.disabled = activity.applyingPriceSettings || !valid || !changed;
      };
      fields.forEach((field, index) => { field.value = state.thresholds[index]; });
      form.querySelector("#highlight").dispatchEvent(new Event("input", { bubbles: true }));
      apply.hidden = false;
      syncApply();
      form.addEventListener("input", syncApply);
      form.addEventListener("submit", async event => {
        event.preventDefault();
        if (apply.disabled) return;
        const thresholds = fields.map(field => field.value);
        activity.applyingPriceSettings = true;
        syncApply();
        try {
          await call("apply_ritual", { thresholds, price_path: state.price_path });
          state.thresholds = thresholds;
          message("Settings applied.");
        } catch {
          // The shared request displays the failure. Keep the preview edits available to retry.
        } finally {
          activity.applyingPriceSettings = false;
          syncApply();
        }
      });
    };
    frame.src = new URLSearchParams(location.search).has("sample")
      ? "./ritual.html?embedded&sample" : "./ritual.html?embedded";
    ritualFrame = frame;
    $("#page").after(frame);
  }
  return { render, setVisible };
}
