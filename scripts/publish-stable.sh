#!/usr/bin/env bash
set -euo pipefail
[[ "$RELEASE_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ "$NOTES_START_TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
tag="v$RELEASE_VERSION"
tagged_commit="$(git rev-parse --verify --quiet "refs/tags/$tag^{commit}" || true)"
if [[ -n "$tagged_commit" && "$tagged_commit" != "$RELEASE_SHA" ]]; then
  echo "$tag does not point to the prepared release commit." >&2
  exit 1
fi
sha256sum CompanionIO-Setup.exe CompanionIO.exe > SHA256SUMS.txt
if draft="$(gh release view "$tag" --json isDraft --jq .isDraft)"; then
  if [[ "$draft" == "false" ]]; then
    echo "$tag is already published."
    exit 0
  fi
  gh release upload "$tag" CompanionIO-Setup.exe CompanionIO.exe SHA256SUMS.txt --clobber
  gh release edit "$tag" --draft=false
else
  gh release create "$tag" --target "$RELEASE_SHA" --generate-notes --notes-start-tag "$NOTES_START_TAG" CompanionIO-Setup.exe CompanionIO.exe SHA256SUMS.txt
fi
