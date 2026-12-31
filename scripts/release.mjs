import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { classifyCommit } from "./commit-message.mjs";

const rootUrl = new URL("../", import.meta.url);
const root = fileURLToPath(rootUrl);
const stableVersion = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
const changelogPath = new URL("CHANGELOG.md", rootUrl);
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
  const tags = git("tag", "--sort=-version:refname", "--list", "v[0-9]*")
    .split("\n").filter(tag => stableVersion.test(tag.slice(1)));
  for (const tag of tags) {
    const source = releaseSource(tag);
    try {
      git("merge-base", "--is-ancestor", source, "HEAD");
      return { version: tag.slice(1), source };
    } catch (error) {
      if (error.status !== 1) throw error;
    }
  }
  return null;
}

function releaseSource(tag) {
  const commit = git("rev-parse", "--verify", "--end-of-options", `refs/tags/${tag}^{commit}`);
  const source = git("show", "-s", "--format=%(trailers:key=Release-Source,valueonly)", commit);
  if (!source) return commit;
  if (source !== git("rev-parse", `${commit}^`)) throw new Error(`Invalid release source on ${tag}.`);
  return source;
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
  const release = nearestRelease();
  const head = git("rev-parse", "HEAD");
  const isRelease = release?.version === current && release.source === head;
  return buildLabel(release?.version ?? current, isRelease ? [] : commitsSince(release?.source), head.slice(0, 7), isRelease);
}

function writeVersion(files, next) {
  for (const file of files) {
    writeFileSync(file.path, file.content.replace(file.pattern, (_, before, _version, after) => before + next + after));
  }
}

export function releaseNotes(version, commits, changelog) {
  const notes = commits.filter(message => ["major", "minor", "patch"].includes(classifyCommit(message)));
  const bullets = notes.map(message => `- ${message.split(/\r?\n/, 1)[0].replace(/^[^:]+: /, "")}`);
  const history = changelog.split(/^## /m).slice(1).filter(section => stableVersion.test(section.split(/\r?\n/, 1)[0]));
  return ["# Changelog", `## ${version}\n\n${bullets.join("\n")}`, ...history.map(section => `## ${section.trim()}`)].join("\n\n") + "\n";
}

function prepareStable(tag, source) {
  if (!stableVersion.test(tag.slice(1)) || !tag.startsWith("v") || !/^[a-f0-9]{40}$/.test(source)) {
    throw new Error("Expected a Stable tag and a full source commit SHA.");
  }
  if (git("status", "--porcelain")) throw new Error("Start the release from a clean working tree.");
  const baseline = releaseSource(tag);
  git("switch", "--detach", source);
  const commits = commitsSince(baseline);
  const version = nextVersion(tag.slice(1), commits);
  if (version === tag.slice(1)) return;
  const { files } = readManifests();
  const priorTag = `refs/tags/${tag}`;
  const changelog = git("ls-tree", "--name-only", priorTag, "--", "CHANGELOG.md")
    ? git("show", `${priorTag}:CHANGELOG.md`)
    : git("ls-tree", "--name-only", "HEAD", "--", "CHANGELOG.md") ? readFileSync(changelogPath, "utf8") : "";
  writeVersion(files, version);
  writeFileSync(changelogPath, releaseNotes(version, commits, changelog));
  console.log(version);
}

function run(args) {
  if (args.length === 2 && args[0] === "--sync-stable-version") {
    const version = args[1];
    if (!stableVersion.test(version)) throw new Error("Expected a published Stable version.");
    const { files, current } = readManifests();
    if (current.localeCompare(version, "en", { numeric: true }) < 0) writeVersion(files, version);
    return;
  }
  if (args.length === 3 && args[0] === "--prepare-stable") {
    prepareStable(args[1], args[2]);
    return;
  }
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
  const release = from === undefined ? nearestRelease() : null;
  from ??= release?.source;
  const baselineVersion = release?.version ?? current;
  const next = nextVersion(baselineVersion, commitsSince(from));
  console.log(`Overlay ${baselineVersion} → ${next} (${from || "branch history"})`);
  if (apply && next !== baselineVersion) {
    if (git("status", "--porcelain")) throw new Error("Start the release from a clean working tree.");
    writeVersion(files, next);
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
