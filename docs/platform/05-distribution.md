# Stage 5 — Enable independent creators and distribution

[Platform plan](README.md)

## Creator workflow

Publish the versioned manifest schema, scoped API reference, sample shortcut guide and local validation command together. Document how to declare a target, request a permission, handle denial and test activation. Have an independent creator build a guide for an application absent from the examples.

## Trust boundary before external code

Run third-party code in an isolated environment with a narrow host bridge. Bind caller identity to the executing package. Enforce grants on every native operation, including network access, storage and capture. Block direct access to internal Tauri commands. Stop outstanding work on revocation. Verify that a package cannot read another package’s storage or observe a different window.

## Delivery sequence

1. **Local installation.** Validate archive paths and size limits, publisher identity, artifact integrity and runtime compatibility before activation. Show requested access and targets. Preserve the installed version on failure.
2. **Private sharing.** Deliver a versioned artifact directly to a second user. Stage updates separately, prompt for expanded permissions and switch only after validation. Retain a compatible rollback path for settings and package data. Test interrupted installation.
3. **Optional integrations.** Let creators publish providers with named, versioned events. Resolve dependencies before activation. Display provider permissions independently. Handle missing or incompatible providers with a clear explanation and retain basic functionality where possible.
4. **Public registry.** Add publisher verification, searchable listings, version history, reporting, review and revocation. Show target applications and permissions before installation. Support disabling or removing a package independently of its publisher.

## Exit

A creator publishes a guide for a previously unknown application. A second user installs it, denies optional capture, uses the basic guide, updates it and rolls back a failed update. Demonstrate rejection of a tampered artifact and unauthorized native calls. Uninstall the guide and verify its listeners and grants are gone. Complete the private delivery exercise before opening public submissions.
