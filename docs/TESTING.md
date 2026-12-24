# Verification plan

## Phase 0 simulator

Install Node.js 24 and run `npm ci --prefix crates/ui` before the first build. Run `npm test --prefix crates/ui` for the React settings tests. Build with `cargo build --locked --workspace`, close Koeji, then run `.\scripts\smoke.ps1 -IdleSeconds 3` on Windows. The script starts a daemon, opens and closes the dashboard, runs two simulated sessions via CLI, checks the mouse activation response and waits for each pill to exit. It never requests Copy or Retry.

On 2026-12-23 the Windows x64 development build passed this check with `-Hotkey Ctrl+Shift+Alt+J`. PowerShell WorkingSet64 divided by 1 MiB after three seconds measured 6.52 MiB for the daemon at startup, 67.54 MiB additional for the open dashboard, 6.52 MiB total after dashboard closure and 6.83 MiB after both pill cycles. These short samples do not establish a release memory budget. Separate probes confirmed duplicate daemon rejection, shortcut conflict reporting and failed Retry with no foreground target.

**Pending interactive check.** The test desktop had no foreground window. On an unlocked desktop run `koeji-daemon.exe --simulate`, open a blank Notepad document, type “A”, press Ctrl+Alt+K twice, click Retry once, then type “B” without refocusing. Expect “AHello from Koeji.B”. Check that Copy puts the exact sample on the clipboard. Dismiss the pill, close the dashboard and repeat using the same daemon.

## Phase 1 verification

The Windows debug build passed the simulator smoke test with a three-second sampling delay. The daemon used 11.43 MiB at startup and after dashboard closure, up from 6.52 MiB in Phase 0. The dashboard added 67.46 MiB. After two pill cycles only the daemon remained at 11.68 MiB. These samples exclude microphone capture and provider traffic.

The Realtek microphone array was enumerated. An invalid device name returned an actionable error. A second daemon was rejected and five simulated start, duplicate start, stop, duplicate stop and cancel cycles returned the expected states. Physical hotkeys, real speech, tray menu clicks and foreground editor delivery still need an interactive desktop.

Live Groq verification passed with synthetic speech using `whisper-large-v3-turbo` and `openai/gpt-oss-20b`. The test checks that both results preserve “Wednesday”. To repeat in Windows PowerShell with an account configured, run the following. This sends a generated WAV and its transcript to Groq and may incur charges.

```powershell
Add-Type -AssemblyName System.Speech
$env:KOEJI_TEST_WAV = "$PWD\target\test.wav"
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
    $voice.SetOutputToWaveFile($env:KOEJI_TEST_WAV)
    $voice.Speak("Please schedule a meeting for Wednesday at ten in the morning.")
} finally { $voice.Dispose() }
cargo test --locked -p koeji-daemon provider::tests::live -- --ignored
```

The separate `cargo test --locked -p koeji-daemon local_microphone_check -- --ignored --nocapture` test opens the default microphone for one second and reports only a sample count. Neither external test runs in routine CI.

Record the commit, OS and desktop version, selected models, target application, observed result and remaining limitations for each run. Use synthetic text and non-sensitive recordings.

## Phase 2 verification

The Windows simulator ran under a temporary LOCALAPPDATA directory. A single sample produced one row and three final words. After daemon restart with all windows closed, posting the tray click callback reopened the dashboard. A keyboard search filtered out the sample. Clear all left the record in place until confirmation, then the database had zero rows, the dashboard showed zero words and `copy-last` reported no previous transcript.

The core tests cover restart, expiry at the exact cutoff, local midnight grouping, Unicode and literal search, shorter retention, individual deletion, settings persistence and clear/reopen. The Windows smoke test measured 12.71 MiB daemon working set at startup, 78.15 MiB additional dashboard memory and 12.95 MiB daemon memory after the pill cycles. These are short debug samples.

## Phase 3 verification

Windows delivery now uses fail-open target suitability (blocking desktop/taskbar surfaces, passwords, chrome buttons, read-only fields, and elevated UIPI targets), ignores blinking carets when comparing targets, skips unreadable/metadata clipboard formats instead of aborting paste, suppresses Windows Clipboard History pollution, waits for held hotkey modifiers, and sends timed scan-coded paste chords (`Ctrl+V`, `Ctrl+Shift+V` for modern terminals, `Shift+Insert` for `mintty`) with serialized back-to-back clipboard restoration. The optional `cargo test --locked -p koeji-daemon temporary_editor_delivery -- --ignored --nocapture` test verifies back-to-back delivery (including Unicode) into an edit control and confirms restoration of the original clipboard.

Linux x86-64 GNU passed workspace cross-checks including Clippy (`-D warnings`) for all targets. Hyprland Wayland delivery now supports `hyprctl -j activewindow` (`class`, `initialClass`, and `terminal` tags), prefers native `hyprctl` `send_shortcut`/`sendshortcut` (Lua >= 0.55 and hyprlang <= 0.54) with `wtype` -> `dotool` -> `ydotool` fallbacks, waits for held modifiers via `/dev/input` `EVIOCGKEY` when readable, and snapshots/restores preferred MIME types (including rich/image clipboards) using native process-group deadlines instead of GNU `timeout`. KDE X11 supports `xclip`/`xsel`, `WM_CLASS`/`getwindowclassname`, and clears latched `xdotool` XTEST modifiers after paste. The Linux CI workflow exercises a disposable Xvfb/Openbox editor check; live Hyprland and KDE Plasma X11 desktop testing remain pending. Use [Linux setup](LINUX.md) to repeat the matrix.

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

### React and vanilla dashboard comparison

Windows 11, Core i5-11400H, 16 GB RAM, WebView2 159.0.4402.78. One instrumented release executable embedded both the vanilla assets from `318d43b` and the production React bundle. Both used the same current Rust backend, separate simulator and WebView2 profiles, empty history and an offscreen 1040 × 740 dashboard with background throttling disabled. The test excluded one warm-up per version, then alternated which version started first in 12 pairs.

| Median of 12 warm starts | Vanilla | React |
| --- | ---: | ---: |
| Launch to ready | 513 ms | 535 ms |
| Navigation to ready | 104 ms | 123 ms |
| Private resident memory after 3 s | 122.0 MiB | 123.6 MiB |
| Private committed memory after 3 s | 188.8 MiB | 191.3 MiB |

Launch time starts immediately before process creation. The frontend signaled readiness after the simulator connected, the engine label appeared, the start button was enabled and two animation frames elapsed. This measures dashboard readiness, not microphone startup. Launch times overlapped, with one React run at 996 ms. The median within-pair launch difference was 11 ms. This comparison includes differences in dashboard behavior as well as the framework.

Memory covers the app and its six children. For each launch, psutil 7.2.2 sampled the process tree three times 100 ms apart. Use the median sum of unique resident bytes (USS) to avoid counting shared pages multiple times. One additional 60-second idle check per version measured 110.1 MiB vanilla and 109.5 MiB React. That single pair does not establish a sustained difference.

### Quiet speech display check

Replayed the three synthetic sentences from the audio trials at 100% and 4% amplitude through the detector. At 4%, the estimated 95th-percentile center bar grew from 8.8 to 13.4 logical pixels with logarithmic scaling and a short release. The estimate uses 40 ms polling at ten starting offsets and 60 Hz easing. At full amplitude both versions reached about 22 pixels. Silence stays at 3 pixels.

All six inputs passed the existing speech gate. Encoded WAV payloads matched their respective input samples byte for byte. Whisper Base returned the same words at both levels. Parakeet changed only “10” to “ten”. Extremely faint inputs can still fail the speech gate. These fixtures do not measure microphone hardware or operating-system processing.

## Phase 4 verification

Windows workspace build, formatting and strict Clippy passed. The test suite passed 17 tests, with microphone, clipboard and live Groq tests ignored. The Windows simulator smoke check opened and closed the dashboard and cycled the pill twice. Local HTTP tests used synthetic requests for Groq to Gemini, Gemini to OpenAI, OpenAI to compatible and compatible to Groq. They checked masking and exact multiline restoration. No external provider was called.

For manual acceptance, add a multiline signature in Settings and try a duplicate with changed case. Save a dictionary correction, check the preview and reopen Settings. Dictate steps with the signature in each mode. Compare original and final text in History. Test a custom prompt and a missing rewrite key. Check that recovery uses expanded text. Repeat on Linux. Live provider compatibility, interactive editing and physical recording remain manual checks.

## In-app local setup

- Run `cargo test --locked -p koeji clean_install_and_offline_recheck -- --ignored --nocapture` for a temporary first install of uv, Python dependencies and Whisper. This downloads about 148 MB of weights plus the runtime and checks reuse on a second pass.
- Start the dashboard with a fresh absolute `KOEJI_LOCAL_DIR`. In Transcription select Local and Whisper, leave Rewrite on Raw, then choose Set up & save. Confirm progress and verify that no rewrite weights were installed.
- Disconnect before installing a different model. Check that the error stays visible and the previous profile is still active. Reconnect and click Retry. Check the new selection after restarting.
- Verify that saving an already installed model works while disconnected. Test Clean and Structured, including a cloud transcription provider with local rewriting.

## Phase 5 local preview

Windows CPU test on an Intel i5-11400H with a synthetic 3.8-second English meeting request. Each measurement includes interpreter and model startup. One run per stage, with worker-tree working sets sampled approximately every 15 ms. Values are approximate, not performance targets.

| Stage | Model files | Elapsed | Peak sampled working set |
| --- | ---: | ---: | ---: |
| Whisper Base | 148 MB | 3.78 s | 357 MiB |
| Parakeet TDT v3 INT8 | 672 MB | 3.63 s | 836 MiB |
| Qwen 2.5 0.5B Q4_K_M | 491 MB | 1.01 s | 559 MiB |

Both speech workers returned the same sentence. The isolated Qwen measurement used a short filler-removal instruction and lost the meeting request. Use the full Clean prompt and check the original transcript. Workers exited after each stage. Inference uses local files and rejects Python socket connections. This test did not disable the machine's networking.

The Qwen 2.5 results above are historical. To repeat with the current OpenWhispr default, install the three models with `py scripts/setup-local.py whisper parakeet rewrite`. Generate the synthetic WAV using the System.Speech block above, skipping the live Groq command. From PowerShell run

```powershell
$env:KOEJI_LOCAL_DIR = "$PWD/local"
Remove-Item Env:KOEJI_TEST_PARAKEET -ErrorAction SilentlyContinue
cargo test --locked -p koeji-daemon local_round_trip -- --ignored --nocapture
$env:KOEJI_TEST_PARAKEET = "1"
cargo test --locked -p koeji-daemon local_round_trip -- --ignored --nocapture
```

The local desktop test below covers cancellation and physical microphone capture.

Both daemon round trips preserved the meeting, Wednesday, time and morning with the default Clean prompt. A separate cloud-only startup with a nonexistent local directory reached Idle at 12.93 MiB. The only child was the Windows console host.

### Local desktop test

Build with `cargo build --workspace --locked` and install the speech engine and Qwen before disconnecting. Close other Koeji instances. The script needs Python with Tk, an unlocked desktop, the default microphone and clipboard access. It creates a temporary history database and editor, cancels one in-flight transcription, and then verifies exactly one saved local result, the meeting details and the precise pasted text. The normal clipboard restoration path runs. Keep the test editor focused.

Windows PowerShell with speakers and microphone enabled

```powershell
py scripts/local-smoke.py --speak
py scripts/local-smoke.py --model whisper --speak
```

For Linux, run from a desktop session with Python Tk, the desktop delivery tools and unprivileged user/network namespaces enabled. Read the sentence during the second recording. The namespace command isolates the test and its children from external networking without changing the host network. If namespaces are unavailable, disconnect externally and run the Python command directly. Desktop audio, display and clipboard services must be accessible over local sockets.

```sh
unshare --user --map-current-user --net python3 scripts/local-smoke.py --model parakeet
unshare --user --map-current-user --net python3 scripts/local-smoke.py --model whisper
```

Windows testing used the Realtek microphone and locally synthesized speech. Both speech engines passed with Qwen Clean. No internet sockets were observed in sampled daemon or inference-worker processes. The workers exited, and the daemon was about 16.7 MiB after unloading. Wi-Fi was enabled. Disconnected-host and Linux desktop tests remain outstanding.

Additional Clean checks found that Qwen retained a spoken self-correction and changed a deadline from "by Monday" to "on Monday". Local Clean now rejects changes to selected English deadline and negation words and uses the existing rewrite failure recovery. Check the original for other meaning changes.

## Phase 6 audio benchmark

Use `py scripts/setup-local.py parakeet` first. The benchmark runs separately from the daemon, uses the local Parakeet weights and prints measurements without logging transcripts. Its isolated Python dependencies are downloaded by uv on first use. Run against a 16-bit mono WAV with a reference using the expected number format.

```powershell
uv run --script scripts/bench-audio.py target/test.wav "Please schedule a meeting for Wednesday at 10 in the morning."
```

Windows trial on the i5-11400H used System.Speech with the sentence above (speak "ten"), "Pack the blue folder before lunch and leave it by the door." and "Send the final report to Mira on Friday afternoon." Each sentence ran in five conditions. The baseline adds half a second at each end. Fan and keyboard proxies use seeded noise and bursts. Quiet speech uses 4% amplitude. Tight edges remove near-silence at both ends. Each condition ran untreated, with edge trimming alone and with RNNoise alone.

| Input | Word errors / 160 reference words | Both boundary words correct | Median filter time |
| --- | --- | --- | --- |
| Untreated | 12 | 15/15 | 0 ms |
| Edge trim | 13 | 15/15 | 0.27 ms |
| RNNoise | 13 | 14/15 | 415.64 ms |

Times are medians of three filter calls per case, then the median across 15 cases. They include Python wrapper overhead and exclude model loading and recognition. Word edits ignore punctuation and case. RNNoise improved one quiet sample but degraded two others. Trimming introduced an error on a clean sample. Keep both experimental until a broader physical recording trial demonstrates a benefit. These synthetic conditions do not establish performance on real microphones.

### Phase 6 microphone and package verification

For an acoustic trial, run the same benchmark with explicit speaker and microphone access. This plays five variations and captures one microphone input per variation. Each treatment uses the same captured samples. No captured WAVs are saved.

```powershell
uv run --with sounddevice==0.5.6 --script scripts/bench-audio.py target/test.wav "Please schedule a meeting for Wednesday at 10 in the morning." --acoustic
```

Two System.Speech sentences (the meeting and blue folder examples above) played through Realtek speakers into a Realtek microphone array. The fan and typing sounds were generated proxies. The input includes playback latency and a tail. Tight edges describe the source before playback. These ten short recordings are a regression check of this implementation on one machine. The first run overlapped a release build, so timings are indicative.

| Treatment | Word errors / 115 words | Both edge words correct | Median filter time |
| --- | ---: | ---: | ---: |
| Untreated | 11 | 9/10 | 0 ms |
| Edge trim | 15 | 8/10 | 0.91 ms |
| RNNoise | 78 | 2/10 | 520 ms |

RNNoise damaged several microphone samples and trimming hurt quiet speech. Neither is enabled or offered as a production option. Retest with real keyboards, physical fans and other devices before reconsidering.

Windows x64 release candidate 0.1.0-2 was extracted to a separate folder. A fresh virtual environment used checksum-verified cached weights and an empty application data directory. Parakeet and OpenWhispr completed a live microphone-to-editor cycle after a cancelled recording. After restarting the packaged daemon, Settings / Clear all history / Confirm removed the row. The database contained zero transcripts and the clear counter was one. Another restart returned Idle and Copy last reported no previous transcript. This was a fresh application profile on the development host, not a clean operating system.

The Arch package was cross-compiled against an Arch sysroot. Its ELF architecture, interpreter and dynamic dependencies were inspected. The Arch workflow installs the package and exercises simulated X11 delivery under Xvfb with a new account. That workflow and real Linux desktop tests have not run here. The Windows ZIP is unsigned. See [release instructions](../RELEASE.md).
