import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const site = "https://pathofexile2.com";
// shortcut: the public website listing is internal, update this endpoint if GGG changes its patch page.
const listing = `${site}/internal-api/community/posts?limit=40&offset=0&sort=new&tags[]=patch-notes`;
const response = await fetch(listing, { signal: AbortSignal.timeout(15000) });
assert.ok(response.ok, `GGG patch listing: HTTP ${response.status}`);
const { data } = await response.json();
assert.ok(Array.isArray(data), "GGG patch listing did not return posts");
const patch = data.find(post =>
  post.type === "patch_notes" && post.author?.staff && post.locale === "en_US" && !post.pinned &&
  /^\d+\.\d+\.\d+[a-z]?(?: Hotfix(?: \d+)?| Patch Notes)?(?: \([^()]+\))?$/i.test(post.title)
);
assert.ok(Number.isSafeInteger(patch?.id) && patch.id > 0, "GGG patch listing did not return a versioned patch");

const release = JSON.parse(await readFile(new URL(
  "../PoEOverlay/settings-tauri/ui/release-info.json", import.meta.url
), "utf8"));
const verified = /^https:\/\/pathofexile2\.com\/community\/post\/(\d+)$/.exec(release.patchLink);
assert.ok(verified, "Expected an official patch post in release-info.json");
const url = `${site}/community/post/${patch.id}`;
console.log(JSON.stringify({ title: patch.title, url, review: patch.id > Number(verified[1]) }));
