#!/usr/bin/env bash
set -euo pipefail
[[ "$SOURCE_SHA" =~ ^[a-f0-9]{40}$ ]]
git merge-base --is-ancestor "$SOURCE_SHA" "$GITHUB_SHA"
checked="$(gh api "repos/$GITHUB_REPOSITORY/actions/workflows/delivery.yml/runs" \
  -X GET -f head_sha="$SOURCE_SHA" -f event=push -f branch=main -f status=success \
  --jq '.workflow_runs | length')"
if [[ "$checked" == 0 ]]; then
  echo 'The selected commit needs a successful Verify main commit run.' >&2
  exit 1
fi
baseline="$(gh release view --json tagName --jq .tagName)"
version="$(node scripts/release.mjs --prepare-stable "$baseline" "$SOURCE_SHA")"
if [[ -z "$version" ]]; then
  echo "No release-worthy commits after $baseline at $SOURCE_SHA." >> "$GITHUB_STEP_SUMMARY"
  echo "version=${baseline#v}" >> "$GITHUB_OUTPUT"
  exit 0
fi
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
git add -- PoEOverlay/Cargo.toml PoEOverlay/Cargo.lock CHANGELOG.md
git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit -m "chore(release): v$version" -m "Release-Source: $SOURCE_SHA"
ref="refs/heads/release/v$version"
if existing="$(git rev-parse --verify --quiet "refs/remotes/origin/release/v$version")"; then
  [[ "$(git rev-parse "$existing^")" == "$SOURCE_SHA" ]]
  [[ "$(git rev-parse "$existing^{tree}")" == "$(git rev-parse 'HEAD^{tree}')" ]]
  sha="$existing"
else
  git push origin "HEAD:$ref"
  sha="$(git rev-parse HEAD)"
fi
echo "Release v$version from $SOURCE_SHA ($sha)" >> "$GITHUB_STEP_SUMMARY"
echo "sha=$sha" >> "$GITHUB_OUTPUT"
echo "version=$version" >> "$GITHUB_OUTPUT"
echo "notes_start_tag=$baseline" >> "$GITHUB_OUTPUT"
