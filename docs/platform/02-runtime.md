# Stage 2 — Extract the Windows runtime

[Platform plan](README.md) · Next [First package](03-package.md)

## First change

Move foreground lookup into a shared native module and update both callers together. Preserve the current policies for the strip and Quick Regex, including focus inside the overlay. Replay the stage 1 baseline. Keep this change independently reversible.

## From process to target window

1. Accept an exact executable basename from a local target declaration. Match case-insensitively on Windows. A name is a discovery hint and confers no privileges.
2. Enumerate eligible top-level windows at startup and reconcile on focus, creation, geometry and destruction changes. Handle applications already running. Skip inaccessible candidates and report why the target is unavailable.
3. Track each window separately using a host-owned session ID. Revalidate the owner before acting and retire the session on destruction. Process IDs and window handles can be reused.
4. Expose the active session, client bounds, scale and visibility. Convert client-relative placement at the host boundary. Recompute after resize or monitor changes.
5. Route scoped shortcuts to the active session. Associate companion panels with that session so interacting with a panel preserves its owner. Suspend on unrelated focus or minimize. Release resources on exit.

Multiple matches follow the focused window by default. Preserve explicit window selection for existing PoE users. Keep executable matching in package data. Avoid an application allowlist in the host.

## Output and permissions

Provide a host-owned panel and a short sound cue first. Bind each request to a package and live target session. Reject requests after suspension. Treat window discovery, reading pixels, clipboard writes and audio playback as distinct capabilities. A shortcut guide can work with just scoped input and presentation.

## Exit

Use a local test declaration for an installed desktop executable. Start it before and after the host, open two windows, move one across displays, minimize, restore and close it. Confirm the panel follows only its owner and shortcuts stop on focus loss. Change only the declaration to follow another executable. Replay both PoE consumers before merging.
