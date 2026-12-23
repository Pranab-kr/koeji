# Development roadmap

**Phase 6 — Release candidate 0.1.0-2.** The [verification log](TESTING.md) covers Windows delivery, simulator checks and pending Linux desktop checks.

## Phase 0 — Prove the desktop basics

- [x] Create a Cargo workspace for core logic, daemon, CLI and GPUI. Keep the core testable without a display or API key.
- [x] On Windows, connect a configurable toggle to a fake transcript through local IPC. Reject a second daemon and report shortcut conflicts.
- [x] Prototype the GPUI pill with Copy and Retry. Measure idle memory before and after closing the UI.
- [x] Add formatting, lint and test checks for the workspace.
- [ ] Verify physical hotkey presses, editor focus, clipboard contents and Retry insertion on an unlocked desktop.

**Demo** — Type in Notepad, trigger a simulated session, then keep typing in the same document. Close the dashboard and repeat. Record the memory baseline.

## Phase 1 — Windows daily dictation

- [x] Select a microphone, capture bounded audio, display level bars and support stop and cancel. Leave noise filtering off.
- [x] Configure a Groq credential and transcription model. Handle timeouts, invalid credentials, rate limits and empty responses.
- [x] Add Raw and optional Groq Clean modes. Keep the transcript available when cleanup fails.
- [x] Implement paste, Copy, Retry paste and Copy last using the [delivery rules](ARCHITECTURE.md#delivery). Expose recovery through the tray even after the pill closes.
- [ ] Run the [Windows checks](TESTING.md) with real speech and compare resource use with Phase 0.

**Demo** — Dictate into an editor, repeat without a text cursor, then recover the second result without another provider call. Test both Groq stages independently. This is the first usable build.

## Phase 2 — History and dashboard

- [x] Add SQLite migrations, searchable raw and final transcripts, copy actions and individual deletion.
- [x] Default to 30 days of text history. Add retention settings and a confirmed Clear all history action in Settings.
- [x] Render a 52-week daily word-count heatmap from retained rows. Explain why older dates have no data.
- [x] Add dashboard controls for microphone, shortcut, Groq models and rewrite mode. Verify tray operation with all windows closed.

**Demo** — Seed data around the retention cutoff, restart and verify expiry. Clear all, reopen and verify the list, search, heatmap and Copy last are empty.

## Phase 3 — Linux desktop support

- [x] Port capture and local IPC. Expose CLI start, stop, toggle, cancel and copy-last commands.
- [x] Implement desktop delivery backends, overlay windows and [binding examples](LINUX.md).
- [ ] Test Hyprland compositor bindings, overlay focus, clipboard ownership and paste fallback.
- [ ] Test KDE X11 shortcuts, active-window changes and paste into editors and terminals. Document dependencies and example bindings.

**Demo** — Complete the desktop matrix on both Linux sessions. Record any compositor limitations and retest Windows.

## Phase 4 — Snippets and rewrite profiles

- [x] Add CLI import, preview, duplicate detection and deterministic phrase matching for snippets and dictionary entries. Protect literal snippets in Clean mode.
- [x] Build dashboard editors for snippets and dictionary entries.
- [x] Add Structured and Custom modes with editable prompts. Protect literal expansions and preserve the original transcript.
- [x] Add Gemini and OpenAI for transcription and rewriting. Support configurable compatible endpoints by capability and allow separate model choices per stage.

**Demo** — Dictate a numbered list with a multiline signature. Compare Raw, Clean and Structured, then mix Groq transcription with Gemini cleanup. Verify snippet text survives exactly.

## Phase 5 — Local operation

- [x] Evaluate an optional local speech backend and a small local rewrite model. Document setup, model size and hardware measurements.
- [x] Load only selected models, unload after inactivity and make cloud use explicit per stage.
- [x] Verify Windows microphone capture, cancellation during inference, local rewrite, editor paste and model unload with both speech engines.
- [ ] Repeat with external networking disabled on Windows and Linux. See the [desktop test](TESTING.md#local-desktop-test).

**Demo** — With external networking disabled, complete a local recording, rewrite and paste. Verify cloud-only startup loads no model and measure memory after local unload.

## Phase 6 — Optional audio cleanup and release

- [x] Compare untreated, trimmed and RNNoise inputs on synthetic speech with the [audio benchmark](TESTING.md#phase-6-audio-benchmark).
- [x] Repeat the five cases through speakers and a physical microphone with simulated fan and typing noise.
- [x] Retain untreated audio. Neither tested filter improved overall recognition, so neither is exposed.
- [x] Package Windows x64 and Arch Linux x86_64 builds and document [setup and recovery](../RELEASE.md).
- [x] Verify first dictation, Clear all and restart on a fresh Windows application profile.
- [ ] Complete the clean-OS [desktop test matrix](TESTING.md) on Windows and Linux, including genuine fan and keyboard noise.

**Demo** — Publish measured quality and latency differences in the project notes. Verify a fresh install can complete first dictation and clear its history.
