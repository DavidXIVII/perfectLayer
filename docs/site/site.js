const picker = document.querySelector(".demo-picker");
const frame = document.querySelector("#demo-frame");
const guide = document.querySelector("#demo-guide");
const fullPreview = document.querySelector("#demo-open");
const narrate = document.querySelector("#demo-narrate");
const controls = document.querySelector(".frame-controls");
const previous = document.querySelector("#demo-previous");
const next = document.querySelector("#demo-next");
const position = document.querySelector("#demo-position");
const choices = [...picker.querySelectorAll("[data-demo]")];
const stack = document.querySelector("#stack");
const stacks = [...stack.querySelectorAll("button")];

function inspectStack(button) {
  const count = Number(button.value);
  for (const item of stacks) item.setAttribute("aria-pressed", String(item === button));
  stack.querySelector("output").textContent = count + " × 120 Exalted = " + count * 120 + " Exalted";
}

for (const button of stacks) {
  button.addEventListener("click", () => inspectStack(button));
  button.addEventListener("pointerenter", () => inspectStack(button));
}
inspectStack(stacks[0]);

const narration = new Audio();
let active = 0;

function stopNarration() {
  narration.pause();
  narration.currentTime = 0;
  narrate.textContent = "Play narration";
}

function showGuide(choice) {
  const [before, shortcut, after] = choice.dataset.guide.split(/(Ctrl(?:\+\w+)+)/);
  const keys = document.createElement("kbd");
  keys.textContent = shortcut;
  guide.replaceChildren(before, keys, after);
}

showGuide(choices[0]);

function showExample(index) {
  index = (index + choices.length) % choices.length;
  if (index === active) return;
  const choice = choices[index];
  stopNarration();
  choices[active].setAttribute("aria-pressed", "false");
  active = index;
  choice.setAttribute("aria-pressed", "true");
  position.textContent = `${choice.textContent} · Sample data`;
  showGuide(choice);
  fullPreview.href = choice.dataset.demo;
  frame.title = `${choice.textContent} interactive preview`;
  frame.hidden = choice.dataset.demo.includes("example=stash");
  stack.hidden = !frame.hidden;
  frame.src = frame.hidden ? "about:blank" : choice.dataset.demo;
}

picker.addEventListener("click", event => {
  const choice = event.target.closest("button[data-demo]");
  if (!choice) return;
  showExample(choices.indexOf(choice));
});

previous.hidden = next.hidden = false;
previous.addEventListener("click", () => showExample(active - 1));
next.addEventListener("click", () => showExample(active + 1));
controls.addEventListener("keydown", event => {
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  event.preventDefault();
  showExample(active + (event.key === "ArrowRight" ? 1 : -1));
});

function allowSwipe(surface) {
  let start;
  surface.addEventListener("touchstart", event => {
    start = event.touches.length === 1 &&
      !event.target.closest("button, a, input, select, textarea, [contenteditable]")
      ? event.touches[0] : undefined;
  }, { passive: true });
  surface.addEventListener("touchcancel", () => { start = undefined; });
  surface.addEventListener("touchend", event => {
    if (!start) return;
    const end = [...event.changedTouches].find(touch => touch.identifier === start.identifier);
    if (end) {
      const x = end.clientX - start.clientX;
      const y = end.clientY - start.clientY;
      if (Math.abs(x) >= 55 && Math.abs(x) > Math.abs(y) * 1.5) {
        showExample(active + (x < 0 ? 1 : -1));
      }
    }
    start = undefined;
  }, { passive: true });
}

allowSwipe(controls);
let swipeDocument;
function connectFrameSwipe() {
  const current = frame.contentDocument;
  if (!current || current === swipeDocument) return;
  swipeDocument = current;
  allowSwipe(current);
  const style = current.createElement("link");
  style.rel = "stylesheet";
  style.href = new URL("./embedded.css", location.href).href;
  current.head.append(style);
}
frame.addEventListener("load", connectFrameSwipe);
connectFrameSwipe();

narrate.hidden = false;
narration.addEventListener("ended", stopNarration);
narrate.addEventListener("click", async () => {
  if (!narration.paused) {
    stopNarration();
    return;
  }
  narration.src = choices[active].dataset.audio;
  narrate.textContent = "Stop narration";
  try {
    await narration.play();
  } catch (error) {
    if (error.name !== "AbortError") narrate.textContent = "Retry narration";
  }
});
window.addEventListener("pagehide", stopNarration);


async function showInstaller() {
  const download = document.querySelector(".download");
  const version = document.querySelector("#installer-version");
  const response = await fetch("https://api.github.com/repos/DavidXIVII/perfectLayer/releases/latest");
  if (!response.ok) return;
  const release = await response.json();
  const installer = release.assets.find(asset => asset.name === "CompanionIO-Setup.exe");
  if (!installer || !release.tag_name) return;
  download.href = installer.browser_download_url;
  download.firstElementChild.textContent = "Download for Windows";
  version.textContent = release.tag_name;
  version.hidden = false;
}

showInstaller().catch(() => {
  // Keep the releases link available when version lookup is offline.
});
