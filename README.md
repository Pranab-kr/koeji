# Koeji

[Website and demo](https://pranab-kr.github.io/koeji/) · [Setup guide](https://pranab-kr.github.io/koeji/#setup)

Dictate into the app you’re using. Press **Ctrl+Alt+K**, speak, and press it again to paste the transcript. Koeji can run entirely on your device, use a cloud provider, or use a different provider for each stage.

## Install

Download [Koeji v0.1.1](https://github.com/Pranab-kr/koeji/releases/tag/v0.1.1) for your platform.

| Platform | Download | Start |
| --- | --- | --- |
| Windows x64 | [Setup.exe](https://github.com/Pranab-kr/koeji/releases/download/v0.1.1/koeji-0.1.1-windows-x86_64-setup.exe) | Run the installer, then open Koeji from Start. |
| Windows x64 portable | [ZIP](https://github.com/Pranab-kr/koeji/releases/download/v0.1.1/koeji-0.1.1-windows-x86_64.zip) | Extract the entire archive into a new folder and run `koeji.exe`. Keep all five executables together. |
| Linux x86_64 | [Portable archive](https://github.com/Pranab-kr/koeji/releases/download/v0.1.1/koeji-0.1.1-linux-x86_64.tar.zst) | Extract with `tar --zstd -xf koeji-0.1.1-linux-x86_64.tar.zst`. Open the extracted folder and run `./koeji`. |
| Arch Linux x86_64 | [Native package](https://github.com/Pranab-kr/koeji/releases/download/v0.1.1/koeji-0.1.1-1-x86_64.pkg.tar.zst) | Run `sudo pacman -U ./koeji-0.1.1-1-x86_64.pkg.tar.zst`, then `koeji`. |

Windows builds are unsigned and require the Microsoft Visual C++ x64 runtime. Verify downloads against the release’s [SHA256SUMS](https://github.com/Pranab-kr/koeji/releases/download/v0.1.1/SHA256SUMS). See the [upgrade and recovery guide](RELEASE.md) and [Linux desktop setup](https://github.com/Pranab-kr/koeji/blob/v0.1.1/docs/LINUX.md).

## First dictation

1. On **Welcome to Koeji**, choose **Local** to keep audio on your device or **Cloud** to send recordings to a provider.
2. For **Local**, choose a speech model. For **Cloud**, choose a provider and model and enter an API key if needed. Select **Next**. Use **Back** to switch paths.
3. In **Post-processing**, choose a **Rewrite style**. **Raw** (default) keeps the transcript. **Clean** edits punctuation and false starts, **Structured** organizes lists and notes, and **Custom** uses your prompt.
4. For any style except **Raw**, check the rewrite provider and model. Koeji starts with your transcription provider. Groq, OpenAI and Gemini each use one key for both stages. For an OpenAI-compatible service, enter separate transcription and chat endpoints.
5. Select **Download & finish** if any models need installing, or **Finish setup** otherwise. Once **Overview** opens, focus an editor. On Windows and X11, press **Ctrl+Alt+K** to start and again to stop. On Wayland, follow the binding guide under **Settings → Recording**.

Change providers later under **Settings → Transcription** or **Settings → Rewrite**. Change the shortcut under **Settings → Recording**. If delivery fails, use **Copy** or refocus the editor and choose **Retry**. If rewriting fails, the original transcript stays available.

**Set up later** opens Overview for this session. Welcome returns on the next launch if you haven’t saved a profile or dictated anything.

Closing the dashboard leaves Koeji running in the tray. Launch it again to reopen the dashboard. **Quit Koeji** stops the background service and releases loaded models.

## Offline dictation

Choose local transcription and either **Raw** or a local rewriter. Local inference targets x86_64 processors with AVX2, FMA and F16C. Local stages never send a failed request to a cloud provider.

| Model | Role | Approximate download | Setup name |
| --- | --- | ---: | --- |
| Whisper Base | Multilingual transcription | 148 MB | `whisper` |
| Parakeet TDT 0.6B v3 | CPU transcription | 672 MB plus runtime | `parakeet` |
| [OpenWhispr Text Edit](https://huggingface.co/OpenWhispr/openwhispr-text-edit-0.8b-GGUF) | Default Clean rewriter | 529 MB | `openwhispr` |
| [SpeakoFlow Mini](https://huggingface.co/SpeakoFlow/speakoflow-mini) | English Clean rewriter | 542 MB | `speakoflow` |
| [Qwen 3.5](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF) | Clean, Structured and Custom prompts | 533 MB | `qwen` |

Setup downloads selected models from Hugging Face and checks their SHA-256 hashes. Parakeet also downloads its [Sherpa ONNX CPU runtime](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4) from GitHub, about 8 MB on Windows or 10 MB on Linux. **Upgrading from a beta with Parakeet?** Save once online or run `koeji --setup parakeet` before going offline. Existing verified files are reused.

### Settings → Models

- **Automatic** uses Vulkan for Whisper and local rewriting on compatible dedicated or integrated GPUs. Missing or failed GPU support falls back to the CPU. The first run may take longer while the driver compiles shaders.
- **CPU only** can help on slower integrated graphics. CPU inference uses up to four threads per worker. Parakeet always runs on the CPU.
- **Keep models loaded after dictation** defaults to five minutes. Choose immediate unload, 5, 15, 30 or 60 minutes, or until you quit. With caching enabled, model loading starts when recording begins. Each recording gets fresh decoder state.
- **Delete** removes a download and its companion files after confirmation. Deleting Parakeet also removes its runtime. If the model was selected, choose another one or download it again before dictating.

Models live in `%LOCALAPPDATA%\Koeji\local` on Windows and `$XDG_DATA_HOME/koeji/local` (usually `~/.local/share/koeji/local`) on Linux. An absolute `KOEJI_LOCAL_DIR` overrides this. Existing portable `local/` folders are detected automatically.

## Cloud providers and rewrite modes

Configure transcription and rewriting independently. Cloud transcription sends the recording to the chosen provider. Cloud rewriting sends the text and instructions to the chosen provider. On a fresh profile, `--clean` uses Groq for transcription and local OpenWhispr for rewriting.

Save credentials in Settings or use `koeji --set-key NAME`. Windows uses Credential Manager. Linux uses the kernel keyring, which clears on reboot. A non-empty environment variable overrides a stored key.

| Service name | Environment variable |
| --- | --- |
| `Groq` | `GROQ_API_KEY` |
| `OpenAI` | `OPENAI_API_KEY` |
| `Gemini` | `GEMINI_API_KEY` |
| `Audio` | `AUDIO_API_KEY` for compatible transcription |
| `Rewrite` | `REWRITE_API_KEY` for compatible chat completions |

For an OpenAI-compatible provider, enter a trusted full endpoint URL for each stage. Use HTTPS, or HTTP only for loopback addresses.

## Update notifications

The desktop app checks GitHub at startup and every 24 hours for a newer stable release with a package for your platform. When one is available, a compact pop-up appears at the bottom left with a **View release ↗** link to the GitHub release page—nothing is auto-downloaded on Windows or Linux. Checks send only the app version to GitHub; recordings, transcripts and provider keys stay out of the request.

## History and privacy

Koeji buffers audio in memory. It stores raw and final transcripts in an **unencrypted** local SQLite database for 30 days by default. Choose 7, 30, 90 or 365 days in Settings. Clearing history removes transcripts, activity counts and Copy last while keeping settings, credentials, vocabulary and models.

Use **Vocabulary** to add dictionary replacements and multiline snippets. Longest whole-phrase matches win. Koeji protects literal snippets during rewriting. You can also import a copy of the [example rules](docs/rules.example.json).

## Command line

Run these commands from a folder on PATH. For the Windows portable build, use `.\koeji.exe` in PowerShell. Quit any running instance before launching with new startup options.

```sh
koeji --version
koeji --setup whisper openwhispr
koeji --local whisper                       # Raw transcription
koeji --local whisper --clean               # With OpenWhispr
koeji --local parakeet --rewriter qwen      # After setting up both models
koeji --list-mics
koeji --mic "Microphone name"
koeji --simulate                            # Isolated test profile
koeji --daemon                              # Background service only
```

Use `--model ID` or `--clean-model ID` to override cloud model IDs. On Windows, `--hotkey Ctrl+Shift+J` overrides the shortcut at startup.

```sh
koeji status
koeji toggle       # Or start, stop and cancel
koeji copy-last
koeji retry
koeji unload       # Release idle models without deleting them
koeji quit
koeji rules preview docs/rules.example.json "co jee, my sign off"
koeji rules show
koeji rules import docs/rules.example.json
```

## Development

Install stable Rust, CMake, Clang and libclang. Windows builds also need Visual Studio C++ Build Tools, the Windows SDK and the Vulkan SDK. See the [build and packaging guide](RELEASE.md) for installer prerequisites.

```sh
cargo build --locked --workspace
cargo test --locked --workspace
```

[Architecture](https://github.com/Pranab-kr/koeji/blob/main/docs/ARCHITECTURE.md) · [Testing](https://github.com/Pranab-kr/koeji/blob/main/docs/TESTING.md) · [Roadmap](https://github.com/Pranab-kr/koeji/blob/main/docs/ROADMAP.md)
