# Native inference

Koeji uses separate speech and rewrite workers. Whisper and llama.cpp currently use incompatible GGML backend interfaces. Keep their Vulkan code separate. CPU inference is available for both stages, and the Parakeet runtime loads only when selected. See [architecture](ARCHITECTURE.md) and [verification](TESTING.md).

## Updating the optional Parakeet runtime

The [Sherpa ONNX v2.0.4 C API](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/c-api/c-api.h) defines the offline recognizer types in `crates/speech/src/parakeet/api.rs`. The checked-in x64 bindings keep builds independent of upstream downloads. Regenerate them with bindgen 0.72.1 from the matching header, preserve the attribution and run Rustfmt.

```sh
bindgen c-api.h --allowlist-function 'SherpaOnnx(CreateOfflineRecognizer|DestroyOfflineRecognizer|CreateOfflineStream|DestroyOfflineStream|AcceptWaveformOffline|DecodeOfflineStream|GetOfflineStreamResultAsJson|DestroyOfflineStreamResultJson)' \
  --no-derive-debug --no-derive-copy --no-doc-comments --no-layout-tests \
  --dynamic-loading Sherpa --dynamic-link-require-all --wrap-unsafe-ops
```

Update the versioned directory, archive names and SHA-256 values in `crates/parakeet_runtime.rs` along with the release URL. Check both upstream x64 CPU-only no-TTS archives, including their import dependencies and individual library hashes. Only explicitly listed files are installed. Retest setup, repair, offline transcription, worker reuse and deletion on Linux and Windows before release.
