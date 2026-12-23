# Koeji

Koeji is a planned lightweight Rust dictation app for Windows, Hyprland on Wayland, and KDE on X11. Press a shortcut, speak, and get text in the active app. If the cursor was in the wrong place, recover the transcript without recording again.

**Status — planning only.** There is no executable or Cargo workspace yet. Start with [Phase 0](docs/ROADMAP.md#phase-0--prove-the-desktop-basics).

## Project guide

- [Product brief](docs/PRODUCT.md) defines what a successful dictation feels like and what stays out of scope.
- [Development roadmap](docs/ROADMAP.md) lists ordered tasks and a demonstration for each phase.
- [Architecture](docs/ARCHITECTURE.md) describes proposed Rust components, data flow and desktop integrations.
- [Test plan](docs/TESTING.md) covers failure recovery, platform checks and memory measurements.

The first usable build targets **Windows with Groq transcription and optional Groq cleanup**. Local text history will default to **30 days**, with adjustable retention and Clear all history in Settings. Local inference and audio filtering come later.
