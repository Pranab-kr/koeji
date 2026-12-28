//! Keep all Sherpa calls in the isolated speech worker. The library is loaded
//! only for Parakeet and outlives its recognizer, streams and results.
#[allow(non_snake_case, dead_code, clippy::all)]
mod api;

use crate::parakeet_runtime as runtime;
use anyhow::{Context, Result, ensure};
use std::{
    ffi::{CStr, CString},
    path::Path,
};

struct Recognizer {
    api: api::Sherpa,
    handle: *const api::SherpaOnnxOfflineRecognizer,
}

impl Drop for Recognizer {
    fn drop(&mut self) {
        // SAFETY: the constructor accepted only a non-null owned handle.
        unsafe { self.api.SherpaOnnxDestroyOfflineRecognizer(self.handle) }
    }
}

impl Recognizer {
    fn transcribe(&self, samples: &[f32]) -> Result<String> {
        let n = i32::try_from(samples.len())?;
        let api = &self.api;
        // SAFETY: decoding is synchronous. The sample slice lives through
        // decoding. Release both C allocations before parsing the copied JSON.
        let json = unsafe {
            let stream = api.SherpaOnnxCreateOfflineStream(self.handle);
            ensure!(!stream.is_null(), "failed to create Parakeet stream");
            api.SherpaOnnxAcceptWaveformOffline(stream, 16000, samples.as_ptr(), n);
            api.SherpaOnnxDecodeOfflineStream(self.handle, stream);
            let result = api.SherpaOnnxGetOfflineStreamResultAsJson(stream);
            api.SherpaOnnxDestroyOfflineStream(stream);
            ensure!(!result.is_null(), "Parakeet decoding failed");
            let bytes = CStr::from_ptr(result).to_bytes().to_vec();
            api.SherpaOnnxDestroyOfflineStreamResultJson(result);
            bytes
        };
        let value: serde_json::Value = serde_json::from_slice(&json)?;
        Ok(value["text"]
            .as_str()
            .context("missing Parakeet text")?
            .to_owned())
    }
}

pub fn load_parakeet(path: &Path) -> Result<impl Fn(&[f32]) -> Result<String>> {
    let root = path
        .parent()
        .context("missing model directory")?
        .canonicalize()?;
    let dir = root.join(runtime::DIR);
    ensure!(
        runtime::ready(&dir),
        "Missing or damaged Parakeet runtime. Run koeji --setup parakeet."
    );
    let path = dir.join(runtime::API);
    // SAFETY: use the pinned, verified x64 libraries and bindings from the
    // same release. Linux resolves libonnxruntime via the C API's $ORIGIN.
    #[cfg(target_os = "linux")]
    let api = unsafe { api::Sherpa::new(&path)? };
    #[cfg(windows)]
    let api = unsafe {
        use libloading::os::windows::{
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
        };
        let lib = Library::load_with_flags(
            &path,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?;
        api::Sherpa::from_library(lib)?
    };
    let file = |name| -> Result<CString> {
        Ok(CString::new(
            root.join(name).to_str().context("non-UTF8 model path")?,
        )?)
    };
    let encoder = file("encoder.int8.onnx")?;
    let decoder = file("decoder.int8.onnx")?;
    let joiner = file("joiner.int8.onnx")?;
    let tokens = file("tokens.txt")?;
    // SAFETY: Sherpa specifies zero initialization for this C struct of
    // numeric fields and nullable pointers. It copies strings on creation.
    let mut config: api::SherpaOnnxOfflineRecognizerConfig = unsafe { std::mem::zeroed() };
    config.feat_config.sample_rate = 16000;
    config.feat_config.feature_dim = 80;
    config.max_active_paths = 4;
    let model = &mut config.model_config;
    model.transducer.encoder = encoder.as_ptr();
    model.transducer.decoder = decoder.as_ptr();
    model.transducer.joiner = joiner.as_ptr();
    model.tokens = tokens.as_ptr();
    model.model_type = c"nemo_transducer".as_ptr();
    model.num_threads = crate::inference_threads();
    let handle = unsafe { api.SherpaOnnxCreateOfflineRecognizer(&config) };
    ensure!(!handle.is_null(), "failed to load Parakeet");
    let recognizer = Recognizer { api, handle };
    Ok(move |samples: &[f32]| recognizer.transcribe(samples))
}
