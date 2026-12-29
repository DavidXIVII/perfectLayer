import { cp, mkdir, readFile, writeFile, access } from "node:fs/promises";
import { resolve } from "node:path";
import { currentBuildVersion } from "./release.mjs";

const output = resolve(process.argv[2] ?? "PoEOverlay/target/pages");
await mkdir(output, { recursive: true });
await cp(new URL("../docs/site/", import.meta.url), output, { recursive: true });
await cp(new URL("../PoEOverlay/settings-tauri/ui/", import.meta.url), resolve(output, "examples"), { recursive: true });
await writeFile(resolve(output, "examples/build-version.json"), JSON.stringify({ version: currentBuildVersion() }));

// Check the landing page's local links before handing the directory to Pages.
const indexPath = resolve(output, "index.html");
let index = await readFile(indexPath, "utf8");
const previewVersion = process.env.COMPANION_PREVIEW_INSTALLER_VERSION;
if (previewVersion && !process.env.CI) {
  if (!/^[0-9]+[.][0-9]+[.][0-9]+(?:-dev[+]g[a-f0-9]+)?$/.test(previewVersion)) {
    throw new Error("Invalid preview installer version");
  }
  index = index.replace(
    '<span id="installer-version" hidden></span>',
    `<span id="installer-version">Local v${previewVersion}</span>`
  );
  await writeFile(indexPath, index);
}
for (const [, target] of index.matchAll(/href="\.\/([^"?#]+)/g)) {
  await access(resolve(output, target));
}
console.log(output);
