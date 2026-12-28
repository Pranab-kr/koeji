# Development roadmap

Koeji v0.1.0 covers short, user-triggered dictation on Windows and Linux. See the [release guide](../RELEASE.md) for installation and [verification guide](TESTING.md) for repeatable tests.

## Next checks

- Repeat the full record, cancel, paste and retry flow in real editors and terminals on Windows, Hyprland and KDE X11.
- Measure idle and peak memory across the app and both workers, including after the configured unload timeout.
- Test cold and warm dictation with a dedicated GPU, integrated graphics and CPU-only hardware. Include notebooks on battery.
- Verify offline upgrades with existing model directories, saved profiles and custom shortcuts.
- Revisit sharing Vulkan code when both speech and rewrite engines support a compatible GGML backend interface.
