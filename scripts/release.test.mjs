import assert from "node:assert/strict";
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
