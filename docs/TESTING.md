# Verification plan

All checks are pending. Record the commit, OS and desktop version, selected models, target application, observed result and remaining limitations for each run. Use synthetic text and non-sensitive recordings.

## Windows checks

1. Start in Notepad, then try a browser input and Windows Terminal. Dictate Unicode and multiline text. Check that the pill leaves focus alone and text appears exactly once.
2. Start with no editable field. If the target is known to be invalid, expect Copy and Retry. If delivery is uncertain, verify Copy last still works after dismissal. Refocus an editor and retry without another transcription or history row.
3. Switch apps while transcription is pending. Verify the text does not land in the new app automatically.
4. Change the clipboard during delivery. Verify the newer clipboard survives. Explicit Copy should keep the transcript.
5. Deny microphone access, unplug the device and try a conflicting shortcut. Confirm each error is actionable and a later session can start.
6. Try Groq Raw and Clean with a short self-correction. Check Raw skips rewriting. Simulate a failed rewrite and recover the original text.

## Desktop matrix

Run the same interaction checks with native apps on each desktop. Replace Pending with a dated result and evidence when exercised.

| Environment | Trigger and cancel | Focus and overlay | Editor and terminal | Copy and retry | Idle memory |
| --- | --- | --- | --- | --- | --- |
| Windows | Pending | Pending | Pending | Pending | Pending |
| Hyprland Wayland | Pending | Pending | Pending | Pending | Pending |
| KDE X11 | Pending | Pending | Pending | Pending | Pending |

On Hyprland, test compositor bindings with the paste helper present and absent. On KDE, test a shortcut conflict and clipboard manager interaction. Distinguish confirmed insertion from a sent paste command.

## Automated coverage

- Use fake capture, clock, providers and delivery to test cancellation, duplicate commands, stale responses, empty audio, timeout, authentication failure and rate limiting. Assert no duplicate paste or unrequested cloud fallback.
- Check punctuation, overlapping snippets, Unicode, nonrecursive expansion, missing placeholders and multiline text.
- Seed rows just inside and outside 30 days. Verify restart, daily expiry, a shorter retention setting, local midnight, single deletion and Clear all. Confirm snippets survive and cleared text cannot be found through search or Copy last.
- After scaffolding, run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`. Keep live provider calls outside routine tests.

## Resource measurements

Use release builds on the same machine. Record the process tree, measurement tool and metric. Measure idle memory and CPU after one minute, peak recording memory, stop-to-text latency and memory one minute after closing the dashboard. Repeat after 20 sessions to identify growth. Separate cloud-only runs from local inference and report model load and unload times. Set performance budgets after collecting the first baseline.
