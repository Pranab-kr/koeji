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

Windows and Linux CI run automatically on pull requests, pushes to `main` and tags. For a branch without a PR, select the platform in GitHub Actions, choose **Run workflow** and select the branch.

## First launch

Use a fresh test account for each path. Launch Koeji without arguments. Use **Quit Koeji** between launches since closing the dashboard keeps the tray running.

- Select **Set up later**. Reopen the dashboard from the tray and confirm Overview stays open. Quit and relaunch without saving or dictating. Expect **Welcome to Koeji** again.
- Choose **Cloud**, then **Back** and **Local**. Select Whisper Base and **Next**. Confirm **Post-processing** defaults to **Raw** without rewrite fields. Select **Download & finish** and verify that only Whisper installs before Overview opens.
- Choose **Cloud** and a named provider with no stored or environment key. Try **Next** with a blank key and check the error. Enter a test key, select a transcription model and continue. Under **Rewrite style**, choose **Clean**. Verify the same provider is selected and one key covers both stages. Choose a rewrite model and select **Finish setup**.
- Try **Structured** and **Custom** with a different rewrite provider. Check the custom prompt and verify that OpenAI-compatible transcription and chat endpoints stay independent.
- After setup, quit and relaunch. Check that Overview opens directly and Settings retains both stages and the chosen style. Also check that prior dictations, `--simulate` and explicit provider overrides such as `--local whisper` with Whisper installed bypass setup.

## Arch packages

Version tags (`v*`) run two independent builds. **Arch Linux Package** builds the native `koeji` package from source and runs the workspace tests. **Linux** also packages the Ubuntu-built executables as `koeji-bin` once Linux verification passes. The two packages conflict because they install the same files. Use the native package for releases.

Changes to the Arch packaging files or workflow trigger a native build on PRs. To repeat it manually, run **Arch Linux Package** and optionally select a source tag. To test the binary package, include `[test-arch]` in the latest same-repository PR commit or enable **Package and verify the Linux binaries on Arch** on a manual Linux run.

Each package installs in a fresh Arch container. Before installing X11 test tools, CI checks dynamic linking and starts both workers without model arguments. It then runs the installed app under Xvfb. Only verified packages are uploaded as `koeji-arch-x86_64` or `koeji-bin-arch-x86_64`.

## Local models

Run `koeji --setup whisper parakeet openwhispr` using an absolute temporary `KOEJI_LOCAL_DIR`. For the first-install test, run `cargo test --locked -p koeji clean_install_and_offline_recheck -- --ignored --nocapture`. It downloads Whisper Base into a temporary directory and asserts the second pass only checks cached files.

Run `cargo test --locked -p koeji runtime_install_reuse_repair_and_delete -- --ignored` to verify the optional runtime in a temporary folder. Verify that a fresh Whisper setup leaves the Parakeet runtime absent. To check an upgrade, save Parakeet with existing weights and no runtime. Only the runtime should download. Repeat with networking disabled.

Set `KOEJI_TEST_WAV` to a mono PCM16 WAV saying “Please schedule a meeting for Wednesday at ten in the morning.” Use `cargo test --locked -p koeji-daemon local_round_trip -- --ignored --nocapture`. Repeat with `KOEJI_TEST_PARAKEET=1`. Set `KOEJI_TEST_REWRITER` to `qwen` or `speakoflow` after installing those models. Run disconnected to verify offline use. The test repeats the request and requires the same worker PIDs. It prints whether each worker used GPU mode. Repeat with `KOEJI_TEST_CPU=1` to check forced CPU. On Linux, unset that flag and run with `VK_DRIVER_FILES=/nonexistent KOEJI_TEST_EXPECT_FALLBACK=1` to verify that both workers fall back to CPU automatically.

In a disposable model directory, check **Settings → Models** at both supported window sizes. Change the idle duration, switch tabs, save, and reopen the dashboard to check persistence. Confirm Cancel keeps a download and Delete removes only its own files. During a recording the daemon must reject unloading. After a completed dictation, confirm idle workers exit on timeout, model change, `koeji unload` or Quit.

For a full Linux package check, enable **Test all six offline model combinations** on a manual run, or include `[test-models]` in the latest commit of a same-repository PR or a push to `main` or a tag. The job extracts the portable archive, downloads about 2.4 GB of pinned weights and runs the two speech models with each of the three rewriters. The fixed test voice pauses before and after the meeting time. Use `KOEJI_BIN_DIR` to point the local test at an extracted package.

For the microphone test, run `target/debug/examples/smoke --live parakeet openwhispr`. Keep the test editor focused. On Linux, enable AT-SPI accessibility so the daemon can identify the focused edit field. Speak for two seconds at the cancellation prompt, then say the test sentence at the second prompt. The test uses a temporary database, compares the pasted result with the saved final text and checks that exactly one session completed. Capture and clipboard access require a real desktop.

## Windows installer and portable ZIP

The Windows packaging job builds both downloads from the same files and checks silent installation, upgrade and full removal. For a manual check, use a fresh non-administrator account. Verify the Start menu shortcut, upgrade over a previous version and confirm that the profile and downloads survive, then uninstall and confirm that both the install directory and `%LOCALAPPDATA%\Koeji` are removed. Extract the ZIP separately and verify both CPU and Vulkan startup. On a machine without a Vulkan driver, confirm automatic CPU fallback.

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

## Resource measurements

Use release builds on the same machine. Record the process tree, measurement tool and metric. Measure idle memory and CPU after one minute, peak recording memory, stop-to-text latency and memory one minute after closing the dashboard. Repeat after 20 sessions to identify growth. Separate cloud-only runs from local inference and report model load and unload times. Set performance budgets after collecting the first baseline.

## Earlier results

The [beta 3 verification log](https://github.com/Pranab-kr/koeji/blob/v0.1.0-beta.3/docs/TESTING.md) records earlier desktop and audio experiments. Run the checks above before drawing conclusions about a new build.
