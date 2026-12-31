import { cp, mkdir, readFile, writeFile, access } from "node:fs/promises";
import { resolve } from "node:path";
import { currentBuildVersion } from "./release.mjs";

const output = resolve(process.argv[2] ?? "PoEOverlay/target/pages");
await mkdir(output, { recursive: true });
await cp(new URL("../docs/site/", import.meta.url), output, { recursive: true });
await cp(new URL("../PoEOverlay/icons/icon.ico", import.meta.url), resolve(output, "icon.ico"));
await cp(new URL("../PoEOverlay/settings-tauri/ui/", import.meta.url), resolve(output, "examples"), { recursive: true });
await writeFile(resolve(output, "examples/build-version.json"), JSON.stringify({ version: currentBuildVersion() }));

const changelog = await readFile(new URL("../CHANGELOG.md", import.meta.url), "utf8");
const escapeHtml = text => text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
// shortcut: release headings and plain bullet text, use a Markdown renderer if release notes need rich formatting.
const releases = changelog.split(/^## /m).slice(1).flatMap(section => {
  const [version, ...lines] = section.trim().split(/\r?\n/);
  if (version === "Unreleased") return [];
  const notes = lines.filter(line => line.trim());
  if (!/^\d+\.\d+\.\d+$/.test(version) || !notes.length || notes.some(note => !note.startsWith("- "))) {
    throw new Error("Use a version heading and plain bullets for each changelog release.");
  }
  const items = notes.map(note => `<li>${escapeHtml(note.slice(2))}</li>`).join("\n");
  return [`<section aria-labelledby="v${version}"><h2 id="v${version}">${version}</h2><ul>\n${items}\n</ul></section>`];
});
const changelogPath = resolve(output, "changelog.html");
const changelogTemplate = await readFile(changelogPath, "utf8");
if (!releases.length || !changelogTemplate.includes("<!-- stable-changelog -->")) {
  throw new Error("The changelog page requires a template marker and at least one release.");
}
await writeFile(changelogPath, changelogTemplate.replace("<!-- stable-changelog -->", () => releases.join("\n")));

// Check the landing page's local links before handing the directory to Pages.
const indexPath = resolve(output, "index.html");
let index = await readFile(indexPath, "utf8");
const previewVersion = process.env.COMPANION_PREVIEW_INSTALLER_VERSION;
if (previewVersion && !process.env.CI) {
  if (!/^[0-9]+[.][0-9]+[.][0-9]+(?:-dev[+]g[a-f0-9]+)?$/.test(previewVersion)) {
    throw new Error("Invalid preview installer version");
  }
  index = index.replaceAll(
    '<span class="download-version" hidden></span>',
    `<span class="download-version">v${previewVersion}</span>`
  );
  await writeFile(indexPath, index);
}
for (const [, target] of index.matchAll(/href="\.\/([^"?#]+)/g)) {
  await access(resolve(output, target));
}
console.log(output);
