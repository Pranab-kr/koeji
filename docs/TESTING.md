# Verification

## Native workspace

Build the workers before running local acceptance tests. The simulator needs an isolated graphical session. Its paste test replaces clipboard contents. Keep it off a desktop with personal data.

```sh
cargo fmt --all -- --check
cargo build --locked --workspace
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked -p koeji --example smoke
CI=true xvfb-run -a target/debug/examples/smoke --simulate
```

On Linux install Openbox, Xvfb, xauth, xdotool and xclip. Windows uses `target\debug\examples\smoke.exe --simulate` in a disposable interactive session. Close other instances first. Set `KOEJI_BIN_DIR` to test a packaged application. The test launches a temporary daemon and GPUI editor, cancels one recording and verifies delivery twice. Windows checks the pill’s mouse activation response. Linux checks clipboard restoration and newer clipboard preservation.

## Local models

Run `koeji --setup whisper parakeet openwhispr` using an absolute temporary `KOEJI_LOCAL_DIR`. For the first-install test, run `cargo test --locked -p koeji clean_install_and_offline_recheck -- --ignored --nocapture`. It downloads Whisper Base into a temporary directory and asserts the second pass only checks cached files.

Set `KOEJI_TEST_WAV` to a mono PCM16 WAV saying “Please schedule a meeting for Wednesday at ten in the morning.” Use `cargo test --locked -p koeji-daemon local_round_trip -- --ignored --nocapture`. Repeat with `KOEJI_TEST_PARAKEET=1`. Set `KOEJI_TEST_REWRITER` to `qwen` or `speakoflow` after installing those models. Run disconnected to verify offline use.

For a full Linux package check, include `[test-models]` in the push commit message. The job extracts the portable archive, downloads about 2.4 GB of pinned weights and runs the two speech models with each of the three rewriters. The fixed test voice pauses before and after the meeting time. Use `KOEJI_BIN_DIR` to point the local test at an extracted package.

For the microphone test, run `target/debug/examples/smoke --live parakeet openwhispr`. Keep the test editor focused. Speak briefly during cancellation, then say the test sentence when prompted. The test uses a temporary database, compares the pasted result with the saved final text and checks that exactly one session completed. Capture and clipboard access require a real desktop.

See [native migration checks](NATIVE.md) for visual comparisons and platform acceptance. Historical measurements below describe previous builds and do not establish native performance.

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

### Quiet speech display check

Replayed the three synthetic sentences from the audio trials at 100% and 4% amplitude through the detector. At 4%, the estimated 95th-percentile center bar grew from 8.8 to 13.4 logical pixels with logarithmic scaling and a short release. The estimate uses 40 ms polling at ten starting offsets and 60 Hz easing. At full amplitude both versions reached about 22 pixels. Silence stays at 3 pixels.

All six inputs passed the existing speech gate. Encoded WAV payloads matched their respective input samples byte for byte. Whisper Base returned the same words at both levels. Parakeet changed only “10” to “ten”. Extremely faint inputs can still fail the speech gate. These fixtures do not measure microphone hardware or operating-system processing.

## Historical test records

The [pre-migration verification log](https://github.com/Pranab-kr/koeji/blob/3d81e0a/docs/TESTING.md) includes Windows memory measurements, React comparisons, editor delivery, cloud trials and audio experiments. Retest on the current build before using any prior measurement.

## Audio experiment

With Parakeet installed and `KOEJI_LOCAL_DIR` set, run `cargo run --release -p koeji-speech --example bench_audio -- input.wav "expected words"`. Add `--acoustic` only to play each case through the default speakers and record the microphone. This requires 48 kHz float capture and stereo playback. Compare word edits, first and last word preservation and median processing time. The denoiser uses the Rust nnnoiseless implementation. Its results may differ from the old Python RNNoise wrapper. Neither trimming nor denoising is enabled in normal dictation.
