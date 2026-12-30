import { $, esc } from "../dom.js";
import release from "../release-info.json" with { type: "json" };

export async function previewBuildVersion() {
  try {
    const response = await fetch("./build-version.json", { cache: "no-store" });
    if (response.ok) {
      const { version } = await response.json();
      if (typeof version === "string") return version;
    }
  } catch {
    // The static preview can be served without Vite's build metadata.
  }
  return null;
}

export function createAboutView(overlayVersion, desktop, onUpdate) {
  let checking = false;
  let canUpgrade = false;
  let upgradePhase = "idle";
  let upgradeStatus = "";
  let latest = null;
  let status = "";

  function paintUpdate() {
    const button = $("#check-stable-update");
    if (!button) return;
    button.disabled = checking || upgradePhase === "downloading" || upgradePhase === "installing";
    $("#stable-update-status").textContent = status;
    const downloads = $("#stable-update-downloads");
    downloads.hidden = !latest;
    $("#stable-update-upgrade").hidden = !canUpgrade;
    $("#stable-update-portable").hidden = canUpgrade;
    $("#stable-update-help").hidden = canUpgrade;
    $("#stable-update-upgrade").disabled = button.disabled;
    $("#update-dialog-status").textContent = upgradeStatus;
    $("#confirm-update-install").hidden = upgradePhase !== "ready";
    $("#close-update-dialog").textContent = upgradePhase === "ready" ? "Not now" : "Close";
  }

  async function downloadUpgrade() {
    if (!latest || !canUpgrade || checking) return;
    const dialog = $("#update-dialog");
    if (!dialog.open) dialog.showModal();
    if (upgradePhase !== "idle") return;
    upgradePhase = "downloading";
    upgradeStatus = "Downloading and verifying the installer…";
    paintUpdate();
    try {
      await desktop.invoke("download_stable_upgrade", { version: latest });
      upgradePhase = "ready";
      upgradeStatus = "The update is ready. Setup will close CompanionIO and reopen it after installation.";
    } catch {
      upgradePhase = "idle";
      upgradeStatus = "Couldn’t download the update. Close this dialog and try again.";
    } finally {
      paintUpdate();
    }
  }

  async function installUpgrade() {
    if (upgradePhase !== "ready") return;
    upgradePhase = "installing";
    upgradeStatus = "Starting Setup…";
    paintUpdate();
    try {
      await desktop.invoke("install_stable_upgrade", { version: latest });
      upgradeStatus = "Setup started. CompanionIO will close to install the update.";
    } catch {
      upgradePhase = "idle";
      upgradeStatus = "Couldn’t start Setup. Close this dialog and download the update again.";
    } finally {
      paintUpdate();
    }
  }

  async function downloadPortable() {
    try {
      await desktop.invoke("open_portable_update", { version: latest });
    } catch {
      status = "Couldn’t open the download. Try again later.";
      paintUpdate();
    }
  }

  async function checkUpdate() {
    if (!desktop || checking || upgradePhase === "downloading" || upgradePhase === "installing") return;
    checking = true;
    status = "Checking for updates…";
    paintUpdate();
    try {
      const { version, can_upgrade } = await desktop.invoke("check_stable_update");
      if (version !== null && !/^\d+\.\d+\.\d+$/.test(version)) throw new Error("Invalid version");
      if (version !== latest) upgradePhase = "idle";
      latest = version;
      canUpgrade = can_upgrade === true;
      status = latest ? `Stable v${latest} is available.` : "You’re up to date with Stable.";
      onUpdate(latest);
    } catch {
      status = "Couldn’t check for updates. Try again later.";
    } finally {
      checking = false;
      paintUpdate();
    }
  }

  function render() {
    $("#page").innerHTML = `
      <dl class="about-versions">
        <div class="about-build">
          <dt>CompanionIO version</dt>
          <dd>
            <div class="about-version-line">
              <span>${esc(overlayVersion ?? "Unavailable")}</span>
              ${desktop ? '<button type="button" class="secondary" id="check-stable-update">Check for updates</button>' : ""}
            </div>
            ${desktop ? `
              <p id="stable-update-status" role="status"></p>
              <div id="stable-update-downloads" hidden>
                <div class="about-update-actions">
                  <button type="button" class="primary" id="stable-update-upgrade" hidden>Download latest version</button>
                  <button type="button" class="primary" id="stable-update-portable">Download latest version</button>
                </div>
                <p id="stable-update-help">Close CompanionIO before replacing the portable EXE.</p>
              </div>` : ""}
          </dd>
        </div>
        <div class="about-patch">
          <dt>Path Of Exile 2 Version</dt>
          <dd>${esc(release.poePatch)}
            <a href="${release.patchLink}" target="_blank" rel="noreferrer">View Path of Exile 2 patch notes</a>
          </dd>
        </div>
      </dl>
      ${desktop ? `
        <dialog id="update-dialog" aria-labelledby="update-dialog-title">
          <h2 id="update-dialog-title">CompanionIO update</h2>
          <p id="update-dialog-status" role="status"></p>
          <div class="about-update-actions">
            <button type="button" class="primary" id="confirm-update-install" hidden>Install and restart</button>
            <form method="dialog"><button type="submit" class="secondary" id="close-update-dialog" autofocus>Close</button></form>
          </div>
        </dialog>` : ""}
      <section class="about-credits" aria-labelledby="about-credits-title">
        <h2 id="about-credits-title">Acknowledgments</h2>
        <p>Thank you to <a href="https://www.grindinggear.com/" target="_blank" rel="noreferrer">Grinding Gear Games</a> for Path of Exile 2 and its press-kit artwork.</p>
        <h3>Community tools</h3>
        <p>Overlay references from <a href="https://github.com/Lailloken/Exile-UI" target="_blank" rel="noreferrer">Exile UI</a>, <a href="https://github.com/Kvan7/Exiled-Exchange-2" target="_blank" rel="noreferrer">Exiled Exchange 2</a>, <a href="https://github.com/SnosMe/awakened-poe-trade" target="_blank" rel="noreferrer">Awakened PoE Trade</a>, <a href="https://github.com/Sidekick-Poe/Sidekick" target="_blank" rel="noreferrer">Sidekick</a>, and <a href="https://github.com/maluramichael/poe2overlay" target="_blank" rel="noreferrer">PoE2 Overlay by maluramichael</a>.</p>
        <p>Data and references from <a href="https://poe.re/" target="_blank" rel="noreferrer">poe.re</a>, <a href="https://poe.ninja/" target="_blank" rel="noreferrer">poe.ninja</a>, <a href="https://poe2db.tw/" target="_blank" rel="noreferrer">PoE2DB</a>, and the <a href="https://www.poe2wiki.net/" target="_blank" rel="noreferrer">PoE2 Wiki</a>.</p>
        <h3>Open source</h3>
        <p>Built with <a href="https://tauri.app/" target="_blank" rel="noreferrer">Tauri</a>, <a href="https://crates.io/crates/tauri-build" target="_blank" rel="noreferrer">tauri-build</a>, <a href="https://github.com/serde-rs/json" target="_blank" rel="noreferrer">serde_json</a>, <a href="https://crates.io/crates/windows-sys" target="_blank" rel="noreferrer">windows-sys</a>, <a href="https://vite.dev/" target="_blank" rel="noreferrer">Vite</a>, and <a href="https://github.com/SuperchupuDev/tinyglobby" target="_blank" rel="noreferrer">tinyglobby</a>. Typeface by Juan Pablo del Peral (<a href="./art/alegreya-OFL.txt" target="_blank" rel="noreferrer">Alegreya license</a>).</p>
      </section>`;
    if (desktop) {
      $("#check-stable-update").onclick = checkUpdate;
      $("#stable-update-upgrade").onclick = downloadUpgrade;
      $("#confirm-update-install").onclick = installUpgrade;
      $("#stable-update-portable").onclick = downloadPortable;
      paintUpdate();
    }
  }

  return { render, checkUpdate };
}
