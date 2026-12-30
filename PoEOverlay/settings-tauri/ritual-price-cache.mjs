import { execFile } from "node:child_process";
import { stat } from "node:fs/promises";
import { join } from "node:path";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";

const run = promisify(execFile);
const overlay = fileURLToPath(new URL("../", import.meta.url));
const defaultPricePath = join(process.env.LOCALAPPDATA || overlay, "CompanionIO", "Cache", "Prices", "poe-overlay.tsv");
const candidates = ["target/dist/CompanionIO.exe", "target/release/poe-overlay.exe", "target/debug/poe-overlay.exe"];

async function runPriceCache(path, mode) {
  const executables = await Promise.all(candidates.map(async name => {
    const path = join(overlay, name);
    const info = await stat(path).catch(error => {
      if (error.code !== "ENOENT") throw error;
    });
    return info?.isFile() ? { path, modified: info.mtimeMs } : null;
  }));
  const executable = executables.filter(Boolean).sort((a, b) => b.modified - a.modified)[0];
  if (!executable) throw new Error("Build the Windows overlay before using local price previews.");
  const { stdout } = await run(executable.path, ["--price-cache", mode, path], {
    cwd: overlay, windowsHide: true, maxBuffer: 8 * 1024 * 1024,
  });
  return JSON.parse(stdout);
}

export function readRitualPriceCache(path = defaultPricePath) {
  return runPriceCache(path, "snapshot");
}

export function readPriceStatus() {
  return runPriceCache(defaultPricePath, "status");
}

export function refreshRitualPriceCache() {
  return runPriceCache(defaultPricePath, "refresh");
}
