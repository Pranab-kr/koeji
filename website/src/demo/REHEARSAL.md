# Rehearsal for the email demo

The Stageshow `ai-chat` example supplied the desktop window, bottom crop, word-by-word reveal and held result. The chat is now an email draft. The kit here retains only the light window, cursorless playback, keycaps, transitions and text needed by this scene. See the MIT license in `kit/LICENSE`.

## Story

The first Ctrl + Alt + K starts a simulated recording. An italic caption shows what the speaker says. The second shortcut stops recording, Clean removes the hesitation, and the final text appears in the draft. The result stays visible until replay. Reduced motion shows the finished draft immediately. The demo never records audio or sends mail.

## Checks

- Reviewed the gold still, the opening and payoff, contact sheets at 600 and 358 CSS pixels, all five marked states and close-ups of both keypresses and the paste.
- Checked the integrated page in Edge on Windows from 320 to 1440 pixels. Tested replay by mouse and keyboard, replay during playback, changing the reduced-motion preference, and completion.
- The early narrow layout made the window taller than wide. Shortening the mobile crop and matching its gutters fixed this. The recording control now sits inside the email window. The status slot has an even width, and the cleaned text keeps its own compositing layer.
- A bundled test stylesheet made the recorder treat the kit's original keycap rules as overrides. Rechecked with the actual Vite source files. A first-load web font shift disappeared when the email window kept its native system font.
- The desktop composition passed visual review. The scene uses a real greeting and an insertion point where the gold used a previous chat message.

The Stageshow gate for both widths and the marked states ended with

```
rehearsal passed (necessary, not sufficient: references/verify.md and the fresh eye in review.md still stand)
```

Screenshot recording had sampling gaps. Separate Chromium motion scans without screenshots covered 11.5 seconds at both widths, with complete coverage and no detected jumps. The integrated desktop recording also flagged possible subpixel movement during the microphone transition. No visible jump appeared in the close-ups. Physical phones, Safari and Firefox were not checked.
