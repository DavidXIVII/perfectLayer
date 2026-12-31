#!/usr/bin/env bash
set -euo pipefail

[[ "$RELEASE_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
tag="v$RELEASE_VERSION"
if [[ "$(gh release view --json tagName --jq .tagName)" != "$tag" ]]; then
  echo "Skipping $tag because it is no longer the latest Stable release."
  exit 0
fi

node scripts/release.mjs --sync-stable-version "$RELEASE_VERSION"
if git diff --quiet; then
  echo "main already has $tag or a newer version."
  exit 0
fi

branch="chore/sync-stable-$tag"
title="chore: sync Cargo version to $tag"
if [[ -n "$(gh pr list --base main --head "$branch" --state all --json url --jq '.[].url')" ]]; then
  exit 0
fi

if existing="$(git rev-parse --verify --quiet "refs/remotes/origin/$branch")"; then
  # Recover a retry after the branch was pushed but before its PR was opened.
  git restore --worktree -- PoEOverlay/Cargo.toml PoEOverlay/Cargo.lock
  git merge-base --is-ancestor "$existing^" origin/main
  git switch --detach "$existing^"
  node scripts/release.mjs --sync-stable-version "$RELEASE_VERSION"
  git diff --quiet "$existing"
else
  git add -- PoEOverlay/Cargo.toml PoEOverlay/Cargo.lock
  git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit -m "$title"
  git push origin "HEAD:refs/heads/$branch"
fi

gh pr create --base main --head "$branch" --title "$title" \
  --body "Sync the Cargo manifests with published Stable $tag. Merge after Windows checks pass."
