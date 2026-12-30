import { $ } from "../dom.js";

export function bindTitlebar(desktop, message) {
  if (desktop) {
    const windowAction = async action => {
      try {
        const maximized = await desktop.invoke("window_action", { action });
        if (typeof maximized === "boolean") {
          const titlebar = $("#titlebar");
          const button = $("#maximize");
          const label = maximized ? "Restore window size" : "Maximize";
          titlebar.toggleAttribute("data-maximized", maximized);
          button.title = label;
          button.setAttribute("aria-label", label);
        }
      } catch (error) {
        message(String(error));
      }
    };
    for (const id of ["minimize", "maximize", "close"]) document.getElementById(id).addEventListener("click", () => windowAction(id));
    document.getElementById("titlebar").addEventListener("mousedown", event => { if (event.button === 0 && !event.target.closest("button")) windowAction("drag"); });
    document.getElementById("titlebar").addEventListener("dblclick", event => { if (!event.target.closest("button")) windowAction("maximize"); });
  } else {
    document.querySelector(".window-actions").style.display = "none";
  }
}
