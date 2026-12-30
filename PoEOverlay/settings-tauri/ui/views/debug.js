import { $ } from "../dom.js";

export function createDebugView(desktop) {
  function render() {
    const page = $("#page");
    page.innerHTML = `
      <p id="debug-status" role="status"></p>
      <div class="debug-actions">
        ${desktop ? '<button type="button" class="secondary" id="copy-log-directory">Copy log folder</button>' : ""}
        <a href="https://github.com/DavidXIVII/perfectLayer/issues/new?template=bug-report.yml" target="_blank" rel="noreferrer">Report a bug on GitHub</a>
        <span id="debug-copy-status" role="status"></span>
      </div>
      <pre id="debug-log" tabindex="0" aria-label="Recent overlay log"></pre>`;
    const status = $("#debug-status");
    const log = $("#debug-log");
    if (!desktop) {
      status.textContent = "Live logs are available in the Windows overlay.";
      log.hidden = true;
      return;
    }

    $("#copy-log-directory").onclick = async () => {
      const feedback = $("#debug-copy-status");
      try {
        await desktop.invoke("copy_log_directory");
        feedback.textContent = "Log folder copied.";
      } catch {
        feedback.textContent = "Couldn’t copy the log folder. Try again.";
      }
    };
    status.textContent = "Reading the overlay log…";
    const visible = () => log.isConnected && !page.hidden;
    async function refresh() {
      if (!visible()) return;
      try {
        const text = await desktop.invoke("read_debug_log");
        if (!visible()) return;
        const message = text ? "Live overlay log" : "Waiting for overlay activity…";
        if (status.textContent !== message) status.textContent = message;
        if (text !== log.textContent) {
          const atBottom = log.scrollHeight - log.scrollTop - log.clientHeight <= 2;
          log.textContent = text;
          if (atBottom) log.scrollTop = log.scrollHeight;
        }
      } catch {
        const message = "Could not read the overlay log. Retrying…";
        if (status.textContent !== message) status.textContent = message;
      }
      if (visible()) setTimeout(refresh, 1000);
    }
    refresh();
  }

  return { render };
}
