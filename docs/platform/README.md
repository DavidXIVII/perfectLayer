# CompanionIO platform plan

A creator can build, share and update a companion for an application the CompanionIO team has never seen. A user can choose when it runs, what it can observe and how it guides them. Games and desktop software use the same host.

This is a roadmap. The [current product](../../PRODUCT.md) runs on Windows and serves Path of Exile 2. Keep shipping it while extracting one working feature at a time.

## Who owns what?

- **Runtime** owns target discovery, window lifetime, permissions, input, presentation and package lifecycle. Start with the existing Windows, Rust and Tauri stack.
- **Creators** declare targets and decide how to interpret observations, guide the user and verify progress. A simple companion needs only a target and a trigger.
- **Optional integrations** provide reusable application knowledge. Any creator can publish one. An integration can depend on an application API or interpret observations such as visible text.
- **Distribution** connects creators and users through local installation, private sharing and eventually a public registry.

For example, a creator targets `Photoshop.exe` and shows a shortcut guide on demand. They can add visual recognition if the user grants capture access. Another creator might publish a reusable layer event provider. Each step adds value independently. Shipping the first guide requires zero changes to CompanionIO.

## Delivery order

1. [Map the current product](01-map.md) and record the PoE behavior each extraction must preserve.
2. [Extract the runtime](02-runtime.md) and follow an arbitrary Windows application using a creator-supplied target.
3. [Package Quick Regex](03-package.md) and exercise the creator contract with a bundled companion.
4. [Prove cross-application guidance](04-guidance.md) with a desktop tutorial that can see progress and speak privately.
5. [Open distribution](05-distribution.md) once an independent creator can safely deliver a package to another user.

Each stage ends with a demonstration. Keep the contracts provisional through stage 4. A capability earns a place in the public SDK when a creator can use it without depending on host internals.

## First milestone

Run Quick Regex and a voice-guided desktop tutorial in the same build. Switch between their windows, disable either package and confirm the other still works. Repeat with a third, previously unknown executable by changing package data alone. This is the checkpoint before investing in a marketplace.
