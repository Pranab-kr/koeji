# Product brief

## Why build Koeji?

The motivating issue was memory use during everyday dictation. The original discussion reported roughly 800–900 MB on Windows and 1.3 GB on Wayland with OpenWhispr. Those observations are context, not controlled benchmarks. Measure the entire Koeji process tree with the dashboard closed and after repeated recordings.

## The first usable interaction

1. Focus an editor and toggle dictation. A small floating pill opens without taking keyboard focus. Four or five bars follow microphone level.
2. Toggle again to stop. The microphone closes and the pill shows a transcribing pulse. Cancel discards the session and suppresses any late result.
3. When rewriting is enabled, show the selected mode and a subtle progress indicator. Skip this step for Raw.
4. Deliver text once. Show a brief checkmark for confirmed insertion. If the desktop only reports a sent shortcut, say "Paste sent" and keep Copy accessible.
5. If no target is available, focus changed unexpectedly, or delivery failed, offer **Copy**, **Retry paste** and **Dismiss**. Retry uses the existing text and a newly selected target. Dismissing the pill leaves **Copy last** available until the next successful transcript or explicit clearing.

A missing microphone or failed transcription has no new text to copy. Show the cause and a useful next action. Keep the previous transcript clearly labeled. A rewrite failure still leaves a usable transcript.

## Text behavior

| Mode | Expected result |
| --- | --- |
| Raw | Apply enabled snippets and dictionary rules without a model rewrite. Keep original provider text separately. |
| Clean | Remove fillers and obvious false starts, fix punctuation and preserve intent. “Tuesday, no, Wednesday” becomes “Wednesday.” |
| Structured | Turn spoken steps into a list or organize notes into sections without inventing tasks, names or deadlines. |
| Custom | Apply an editable prompt such as an email or issue template. |

A spoken trigger such as “my sign off” can expand to a multiline signature. Preserve literal expansions through rewriting. Keep transcription and rewriting independently configurable so someone can mix providers or stay fully local.

## Desktop experience

Keep the tray available when the dashboard closes. Provide microphone, shortcut, model and provider settings, snippet editing, searchable history with raw and final text, and a GitHub-style daily word-count heatmap. Use minimal motion and distinct text labels even with animations disabled.

## Scope boundary

Build for short, user-triggered dictation. Meeting capture, speaker identification, semantic note search, agent actions and feature parity with OpenWhispr are outside this roadmap. Audio denoising is a later experiment separate from text cleanup.
