import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { classifyCommit } from "./commit-message.mjs";
import { buildLabel, isReleaseCommit, nextVersion } from "./release.mjs";

test("commit classification follows the project bump rules", () => {
  assert.equal(classifyCommit("Fix the picker"), null);
  assert.equal(classifyCommit("fix(regex): fix picker focus"), "patch");
  assert.equal(classifyCommit("perf(regex): reduce refresh work"), "patch");
  assert.equal(classifyCommit("feat(regex): add the picker"), "minor");
  assert.equal(classifyCommit("refactor(regex): extract picker state"), "none");
  assert.equal(classifyCommit("feat(regex)!: replace search format"), "major");
  assert.equal(classifyCommit("fix: change search format\n\nBREAKING CHANGE: old files are incompatible"), "major");
});

test("release bumps once at the highest impact and preserves pre-1.0 semantics", () => {
  assert.equal(nextVersion("1.2.3", ["fix: repair focus", "feat: add overlays", "docs: update guide"]), "1.3.0");
  assert.equal(nextVersion("1.2.3", ["feat!: change settings"]), "2.0.0");
  assert.equal(nextVersion("0.1.3", ["feat!: change settings"]), "0.2.0");
  assert.equal(nextVersion("0.1.3", ["Old commit", "refactor: rename helper"]), "0.1.3");
});

test("test builds use the planned release version and source revision", () => {
  assert.equal(buildLabel("0.2.0", ["feat(regex): group mods"], "75c046c", false), "0.3.0-dev+g75c046c");
  assert.equal(buildLabel("0.2.0", ["fix(regex): fix a pattern"], "a001234", false), "0.2.1-dev+ga001234");
  assert.equal(buildLabel("0.2.0", [], "75c046c", true), "0.2.0");
});

test("release squash merges match the manifest version and optional PR suffix", () => {
  assert.equal(isReleaseCommit("chore(release): v0.4.0", "0.4.0"), true);
  assert.equal(isReleaseCommit("chore(release): v0.4.0 (#42)", "0.4.0"), true);
  assert.equal(isReleaseCommit("chore(release): v0.3.0 (#42)", "0.4.0"), false);
  assert.equal(isReleaseCommit("feat(overlay): redesign Ritual (#42)", "0.4.0"), false);
});

test("Stable prepares only the selected commit and uses its source for the next release", t => {
  const cwd = mkdtempSync(join(tmpdir(), "companionio-release-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const run = (command, ...args) => execFileSync(command, args, { cwd, encoding: "utf8", stdio: "pipe" }).trim();
  const git = (...args) => run("git", ...args);
  const release = (...args) => run(process.execPath, "scripts/release.mjs", ...args);
  git("init", "-b", "main");
  git("config", "user.name", "Release test");
  git("config", "user.email", "release-test@example.invalid");
  git("config", "commit.gpgsign", "false");
  mkdirSync(join(cwd, "scripts"));
  for (const name of ["release.mjs", "commit-message.mjs"]) {
    cpSync(new URL(name, import.meta.url), join(cwd, "scripts", name));
  }
  mkdirSync(join(cwd, "PoEOverlay"));
  writeFileSync(join(cwd, "PoEOverlay", "Cargo.toml"), 'version = "0.4.0"\n');
  writeFileSync(join(cwd, "PoEOverlay", "Cargo.lock"), 'name = "poe-overlay"\nversion = "0.4.0"\n');
  writeFileSync(join(cwd, "CHANGELOG.md"), "# Changelog\n\n## 0.4.0\n\n- Initial release.\n");
  git("add", ".");
  git("commit", "-m", "chore(release): v0.4.0");
  git("tag", "v0.4.0");
  git("commit", "--allow-empty", "-m", "fix: ship selected fix");
  const source = git("rev-parse", "HEAD");
  git("commit", "--allow-empty", "-m", "feat: keep future feature on main");
  const main = git("rev-parse", "HEAD");

  assert.equal(release("--prepare-stable", "v0.4.0", source), "0.4.1");
  assert.equal(git("rev-parse", "HEAD"), source);
  const changelog = readFileSync(join(cwd, "CHANGELOG.md"), "utf8");
  assert.match(changelog, /## 0\.4\.1\n\n- ship selected fix/);
  assert.match(changelog, /## 0\.4\.0/);
  assert.doesNotMatch(changelog, /future feature/);
  git("add", ".");
  git("commit", "-m", "chore(release): v0.4.1", "-m", `Release-Source: ${source}`);
  git("tag", "v0.4.1");
  assert.equal(release("--prepare-stable", "v0.4.1", source), "");
  assert.equal(git("status", "--porcelain"), "");
  git("switch", "main");
  assert.equal(git("rev-parse", "HEAD"), main);
  assert.match(release("--build-version"), /^0\.5\.0-dev\+g/);
  release("--sync-stable-version", "0.4.1");
  release("--sync-stable-version", "0.4.0");
  for (const file of ["Cargo.toml", "Cargo.lock"]) {
    assert.match(readFileSync(join(cwd, "PoEOverlay", file), "utf8"), /version = "0\.4\.1"/);
  }
  assert.equal(git("diff", "--name-only"), "PoEOverlay/Cargo.lock\nPoEOverlay/Cargo.toml");
  git("add", "PoEOverlay");
  git("commit", "-m", "chore: sync Cargo version to v0.4.1");
  const syncedMain = git("rev-parse", "HEAD");
  assert.equal(release("--prepare-stable", "v0.4.1", syncedMain), "0.5.0");
});
