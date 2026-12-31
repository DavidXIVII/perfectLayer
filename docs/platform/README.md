# CompanionIO platform plan

Extend the [Windows overlay for Path of Exile 2](../../PRODUCT.md) so creators can build companions for other games and desktop apps. The host manages windows and permissions. Packages declare their targets and provide the guidance. Users choose when a package runs and what it can observe.

## Delivery order

1. [Map the current product](01-map.md) and record the PoE behavior each extraction must preserve.
2. [Extract the runtime](02-runtime.md) and follow an arbitrary Windows application using a creator-supplied target.
3. [Package Quick Regex](03-package.md) and exercise the creator contract with a bundled companion.
4. [Prove cross-application guidance](04-guidance.md) with a desktop tutorial that can see progress and speak privately.
5. [Open distribution](05-distribution.md) once an independent creator can safely deliver a package to another user.

Keep the package API provisional until Quick Regex and the desktop tutorial run together and a guide can target a third app through package data alone.
