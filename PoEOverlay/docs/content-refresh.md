# PoE 2 content refresh

The **Scan PoE 2 content updates** Action runs two independent daily checks and can also run manually from `main`.

- **poe.re catalog revisions.** When the Waystone, Relic, or crafting catalogs change, the job runs the catalog tests and opens or updates a PR on `automation/poe-search-catalogs`. Keep edits to that branch in the workflow. Enable **Allow GitHub Actions to create and approve pull requests** in the repository Actions settings and approve the PR's workflow runs when GitHub prompts. Merge after Windows checks pass, then use the Stable release workflow to package the catalogs.
- **Official GGG patches and hotfixes.** The job opens one compatibility review issue for the latest patch if it is newer than the verified patch in `release-info.json`. Use the linked release notes to check affected features before updating compatibility.

After a game patch or feed update, run these read-only checks from `PoEOverlay/settings-tauri`. Resolve failed requests before updating data.

```sh
node refresh-search-catalogs.mjs --check
node refresh-ritual-preview.mjs --check
```

1. Record the exact game patch label, its [official patch notes](https://pathofexile2.com/community/patch-notes) link, and the feed revisions.
2. Run `node refresh-search-catalogs.mjs --write <poe.re data version>` using the version reported by the check. Review crafting, Waystone, and Relic changes. Compare the Tablet feed with [affix fragments](../quick_regex_affixes.tsv) and [base eligibility](../settings-tauri/affix-types.json). Preserve local grades and check similar modifiers for collisions. Follow the [Quick Regex checks](quick-regex-search.md).
3. Confirm the league, then run `node refresh-ritual-preview.mjs <game version> [required unique names...]`. Quote multiword arguments separately. Review additions and removals against the patch notes. If a required unique is missing, wait for the feed before retrying.
4. Build and run the affected [Rust and Settings checks](../settings-tauri/README.md#verify-changes). Verify affected prices and recognition in game before updating [release compatibility](../settings-tauri/ui/release-info.json). Record any checks still pending.
