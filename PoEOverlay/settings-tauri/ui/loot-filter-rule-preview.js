import { element } from "./dom.js";
import { button } from "./loot-filter-elements.js";
import { directive, setDirective } from "./loot-filter-model.js";

export function createRulePreview({
  detail, rule, bases, newline, loadedSounds, blocked, run, loadSoundFile,
  browserOnly, record, rerender, report, inspectItem,
}) {
  const fields = () => rule.lines.slice(1).map(directive).filter(Boolean);
  const stage = element("div");
  stage.className = "filter-preview-stage";
  const surrounding = element("div");
  surrounding.className = "filter-sample-drops";
  surrounding.setAttribute("aria-hidden", "true");
  surrounding.append(element("span", "Gold"), element("span", "Iron Ring"));
  const preview = element("output");
  preview.className = "filter-preview";
  stage.append(surrounding, preview);
  const soundFields = fields().filter(field => /^CustomAlertSound(?:Optional)?$/.test(field.key));
  const soundPath = soundFields.at(-1)?.value.match(/^"([^"]+)"/)?.[1];
  const audio = loadedSounds.get(soundPath);
  const picker = element("input");
  picker.type = "file";
  picker.accept = ".mp3,audio/mpeg";
  picker.hidden = true;
  const loadSound = button("Load sound", () => {
    if (!blocked()) picker.click();
  });
  loadSound.disabled = !rule.enabled || rule.kind === "Hide" || soundFields.length > 1;
  picker.onchange = () => {
    const file = picker.files[0];
    picker.value = "";
    if (!file || blocked()) return;
    run(async () => {
      if (!/\.mp3$/i.test(file.name) || !file.size || file.size > 2 * 1024 * 1024) {
        throw new Error("Choose an MP3 up to 2 MiB.");
      }
      const bytes = await file.arrayBuffer();
      const context = new AudioContext();
      let clip;
      try { clip = await context.decodeAudioData(bytes.slice(0)); }
      catch { throw new Error("This MP3 could not be decoded."); }
      finally { await context.close(); }
      const path = await loadSoundFile(bytes, loadedSounds.size + 1);
      loadedSounds.set(path, { name: file.name, clip });
      if (soundFields[0]?.key === "CustomAlertSoundOptional") {
        setDirective(rule, "CustomAlertSoundOptional", "", newline);
      }
      const volume = soundFields[0]?.value.match(/"\s+(\d+)$/)?.[1];
      setDirective(rule, "CustomAlertSound", '"' + path + '"' + (volume ? " " + volume : ""), newline);
      record([rule]);
      rerender();
      detail.querySelector(".filter-drop-controls button").focus();
      report(browserOnly
        ? "Place a copy of your sound named " + path + " beside the downloaded filter."
        : "Sound copied to the PoE 2 folder. Save the filter to use it in game.");
    });
  };
  const testDrop = button("Test drop", async () => {
    preview.getAnimations().forEach(animation => animation.cancel());
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
      preview.animate([{ opacity: 0.45 }, { opacity: 1 }], { duration: 260, easing: "ease-out" });
    }
    if (audio && rule.enabled && rule.kind !== "Hide") {
      const context = new AudioContext();
      const playback = context.createBufferSource();
      playback.buffer = audio.clip;
      const gain = context.createGain();
      gain.gain.value = Number(soundFields.at(-1)?.value.match(/"\s+(\d+)$/)?.[1] ?? 100) / 100;
      playback.connect(gain).connect(context.destination);
      playback.onended = () => context.close();
      playback.start();
    }
  });
  const dropControls = element("div");
  dropControls.className = "filter-drop-controls";
  dropControls.append(testDrop, loadSound, button("Check rules", () => {
    if (!blocked()) inspectItem(sample.value);
  }), picker, element("span", audio?.name ?? soundPath ?? ""));
  const previewPanel = element("div");
  previewPanel.className = "filter-drop-preview";
  const sample = element("select");
  const sampleLabel = element("label", "Preview item");
  sampleLabel.className = "filter-preview-choice";
  sampleLabel.append(sample);
  if (bases.length > 1) previewPanel.append(element("p", "Changes apply to all " + bases.length + " items. Use Edit one base to customize just one."));
  previewPanel.append(sampleLabel);
  previewPanel.append(stage, dropControls);
  return { previewPanel, sample, sampleLabel, preview };

}
