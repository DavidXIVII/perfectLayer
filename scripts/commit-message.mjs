import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const conventional = /^(feat|fix|perf|docs|refactor|test|build|ci|chore|style|revert)(?:\([a-z0-9][a-z0-9./-]*\))?(!)?: \S.*$/;

export function classifyCommit(message) {
  const lines = message.split(/\r?\n/).filter(line => !line.startsWith("#"));
  const subject = lines.shift()?.trim();
  const match = subject?.match(conventional);
  if (!match) return null;
  if (match[2] || lines.some(line => /^BREAKING[ -]CHANGE: \S/.test(line))) return "major";
  if (match[1] === "feat") return "minor";
  if (["fix", "perf"].includes(match[1])) return "patch";
  return "none";
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const file = process.argv[2];
  if (!file || classifyCommit(readFileSync(file, "utf8").replace(/^\uFEFF/, "")) === null) {
    console.error("Use a Conventional Commit such as fix(regex): keep the overlay position");
    process.exitCode = 1;
  }
}
