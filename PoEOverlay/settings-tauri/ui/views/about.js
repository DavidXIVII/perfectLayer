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

export function createAboutView(overlayVersion) {
  function render() {
    $("#page").innerHTML = `
      <dl class="about-versions">
        <div class="about-build">
          <dt>Overlay Version</dt>
          <dd>${esc(overlayVersion ?? "Unavailable")}</dd>
        </div>
        <div class="about-patch">
          <dt>Path Of Exile 2 Version</dt>
          <dd>${esc(release.poePatch)}
            <a href="${release.patchLink}" target="_blank" rel="noreferrer">View Path of Exile 2 patch notes</a>
          </dd>
        </div>
      </dl>
      <section class="about-credits" aria-labelledby="about-credits-title">
        <h2 id="about-credits-title">Acknowledgments</h2>
        <p>Thank you to <a href="https://www.grindinggear.com/" target="_blank" rel="noreferrer">Grinding Gear Games</a> for Path of Exile 2 and its press-kit artwork.</p>
        <h3>Community tools</h3>
        <p>Overlay references from <a href="https://github.com/Lailloken/Exile-UI" target="_blank" rel="noreferrer">Exile UI</a>, <a href="https://github.com/Kvan7/Exiled-Exchange-2" target="_blank" rel="noreferrer">Exiled Exchange 2</a>, <a href="https://github.com/SnosMe/awakened-poe-trade" target="_blank" rel="noreferrer">Awakened PoE Trade</a>, <a href="https://github.com/Sidekick-Poe/Sidekick" target="_blank" rel="noreferrer">Sidekick</a>, and <a href="https://github.com/maluramichael/poe2overlay" target="_blank" rel="noreferrer">PoE2 Overlay by maluramichael</a>.</p>
        <p>Data and references from <a href="https://poe.re/" target="_blank" rel="noreferrer">poe.re</a>, <a href="https://poe.ninja/" target="_blank" rel="noreferrer">poe.ninja</a>, <a href="https://poe2db.tw/" target="_blank" rel="noreferrer">PoE2DB</a>, and the <a href="https://www.poe2wiki.net/" target="_blank" rel="noreferrer">PoE2 Wiki</a>.</p>
        <h3>Open source</h3>
        <p>Built with <a href="https://tauri.app/" target="_blank" rel="noreferrer">Tauri</a>, <a href="https://crates.io/crates/tauri-build" target="_blank" rel="noreferrer">tauri-build</a>, <a href="https://github.com/serde-rs/json" target="_blank" rel="noreferrer">serde_json</a>, <a href="https://crates.io/crates/windows-sys" target="_blank" rel="noreferrer">windows-sys</a>, <a href="https://vite.dev/" target="_blank" rel="noreferrer">Vite</a>, and <a href="https://github.com/SuperchupuDev/tinyglobby" target="_blank" rel="noreferrer">tinyglobby</a>. Typeface by Juan Pablo del Peral (<a href="./art/alegreya-OFL.txt" target="_blank" rel="noreferrer">Alegreya license</a>).</p>
      </section>`;
  }

  return { render };
}
