import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { classifyCommit } from "./commit-message.mjs";

const rootUrl = new URL("../", import.meta.url);
const root = fileURLToPath(rootUrl);
const stableVersion = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
const manifests = [
  ["PoEOverlay/Cargo.toml", /^(version = ")([^"]+)(")/m],
  ["PoEOverlay/Cargo.lock", /(name = "poe-overlay"\r?\nversion = ")([^"]+)(")/],
];

export function nextVersion(version, commits) {
  if (!stableVersion.test(version)) throw new Error("Expected a stable overlay version.");
  const [major, minor, patch] = version.split(".").map(Number);
  const bumps = commits.map(classifyCommit);
  if (bumps.includes("major") && major > 0) return `${major + 1}.0.0`;
  if (bumps.includes("major") || bumps.includes("minor")) return `${major}.${minor + 1}.0`;
  if (bumps.includes("patch")) return `${major}.${minor}.${patch + 1}`;
  return version;
}

function readManifests() {
  const files = manifests.map(([file, pattern]) => {
    const path = new URL(file, rootUrl);
    const content = readFileSync(path, "utf8");
    return { file, path, pattern, content, version: content.match(pattern)?.[2] };
  });
  const current = files[0].version;
  for (const file of files) {
    if (!stableVersion.test(file.version) || file.version !== current) {
      throw new Error(`Overlay version is missing or differs in ${file.file}.`);
    }
  }
  return { files, current };
}

function nearestRelease() {
  const tags = git("tag", "--merged", "HEAD", "--list", "v[0-9]*")
    .split("\n").filter(tag => stableVersion.test(tag.slice(1)));
  if (!tags.length) return null;
  return git("describe", "--tags", "--abbrev=0", ...tags.flatMap(tag => ["--match", tag]), "HEAD");
}

function commitsSince(from) {
  const baseline = from ? git("rev-parse", "--verify", "--end-of-options", `${from}^{commit}`) : null;
  if (baseline) git("merge-base", "--is-ancestor", baseline, "HEAD");
  return git("log", "--no-merges", "--format=%B%x00", baseline ? `${baseline}..HEAD` : "HEAD")
    .split("\0").map(message => message.trim()).filter(Boolean);
}

export function buildLabel(current, commits, shortCommit, isRelease) {
  return isRelease ? current : `${nextVersion(current, commits)}-dev+g${shortCommit}`;
}

export function isReleaseCommit(subject, version) {
  return subject.replace(/ \(#\d+\)$/, "") === `chore(release): v${version}`;
}

export function currentBuildVersion() {
  const { current } = readManifests();
  // The post-commit build runs before a stable release is tagged.
  if (isReleaseCommit(git("log", "-1", "--format=%s"), current)) return current;
  const from = nearestRelease();
  const head = git("rev-parse", "HEAD");
  const isRelease = from === `v${current}` && git("rev-parse", `${from}^{commit}`) === head;
  return buildLabel(from ? from.slice(1) : current, isRelease ? [] : commitsSince(from), head.slice(0, 7), isRelease);
}

function run(args) {
  if (args.length === 1 && args[0] === "--build-version") {
    console.log(currentBuildVersion());
    return;
  }
  let from;
  let apply = false;
  for (let index = 0; index < args.length; index++) {
    if (args[index] === "--apply") apply = true;
    else if (args[index] === "--from" && args[index + 1] && !args[index + 1].startsWith("-")) from = args[++index];
    else throw new Error("Usage: node scripts/release.mjs [--from <ref>] [--apply] or --build-version");
  }
  const { files, current } = readManifests();
  if (from === undefined) {
    from = nearestRelease();
    if (from && from.slice(1) !== current) throw new Error(`Current version ${current} differs from release tag ${from}.`);
  }
  const next = nextVersion(current, commitsSince(from));
  console.log(`Overlay ${current} → ${next} (${from || "branch history"})`);
  if (apply && next !== current) {
    if (git("status", "--porcelain")) throw new Error("Start the release from a clean working tree.");
    for (const file of files) {
      writeFileSync(file.path, file.content.replace(file.pattern, (_, before, _version, after) => before + next + after));
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    run(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
