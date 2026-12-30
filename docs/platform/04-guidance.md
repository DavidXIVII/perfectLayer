# Stage 4 — Prove desktop and audio guidance

[Platform plan](README.md) · Next [Distribution](05-distribution.md)

## Build a second companion

Create a Notepad tutorial using the same loader and scoped services as Quick Regex. Declare `notepad.exe` in its manifest. Keep tutorial wording, target selection and completion rules in the package. Use a blank practice document and a user-initiated Start action.

1. Show a prompt to type a practice phrase. Speak it once if speech is enabled.
2. With permission, read the focused editor through Windows accessibility APIs. Compare the phrase locally. Avoid storing document contents. If the editor is unavailable or permission is denied, offer manual confirmation and label that step as user-confirmed.
3. On a match, advance once and show a completion cue. Ignore duplicate observations. Cancel pending speech and observation when the target loses focus. Resume at the same step after revalidating the window.
4. Provide repeat, pause and stop controls. Stop closes the panel and releases the observation subscription.

## Observation levels

A creator can start with hotkeys alone. Add scoped accessibility events or region capture and OCR when needed. Require separate grants and discard stale results after a session change. If recognition is ambiguous, ask for confirmation before advancing. A reusable application-specific event provider is optional.

## Audio and stream behavior

Let users independently select text, cues and speech, adjust volume and choose an output device. Keep audience output opt-in. A private cue must stop if its selected route disappears. Display the text and let the user choose a new route. Desktop capture can include sound sent to headphones, so verify privacy against an actual recording before describing a configuration as private.

## Exit

Run the tutorial alongside Quick Regex. Test automatic completion, denied observation, duplicate events, focus switching, muted speech and device removal. Verify a recording contains only intended public cues and visuals. Then retarget a simple shortcut guide to an unrelated application using package data alone. Any required host special case goes back to stage 2.
