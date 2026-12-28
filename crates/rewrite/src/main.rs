//! Isolated GGUF worker. Emit nothing until the model produces an end token.
use anyhow::{Context, Result, bail, ensure};
use llama_cpp_2::{
    context::params::LlamaContextParams,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{
        LlamaChatMessage, LlamaModel,
        params::{LlamaModelParams, LlamaSplitMode},
    },
    sampling::LlamaSampler,
};
use std::{io, num::NonZeroU32, path::Path};

#[path = "../../worker.rs"]
mod worker;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().context("missing model")?;
    let path = Path::new(&path);
    let serve = args.next().is_some_and(|arg| arg == "--serve");
    let gpu = serve && args.next().is_some_and(|arg| arg == "--gpu");
    let backend = LlamaBackend::init()?;
    let model = LlamaModel::load_from_file(&backend, path, &model_params(gpu)?)?;
    if serve {
        worker::serve(|data: &[u8]| rewrite(&backend, &model, path, serde_json::from_slice(data)?))
    } else {
        let request = serde_json::from_reader(io::stdin().lock())?;
        print!("{}", rewrite(&backend, &model, path, request)?);
        Ok(())
    }
}

fn model_params(gpu: bool) -> Result<LlamaModelParams> {
    let params = LlamaModelParams::default().with_split_mode(LlamaSplitMode::None);
    if !gpu {
        // A negative main GPU also excludes devices from context initialization.
        return Ok(params.with_main_gpu(-1).with_n_gpu_layers(0));
    }
    #[cfg(not(feature = "vulkan"))]
    bail!("Vulkan support is disabled");
    #[cfg(feature = "vulkan")]
    {
        let devices = llama_cpp_2::list_llama_ggml_backend_devices();
        let index = vulkan_device(&devices).context("no hardware Vulkan device")?;
        Ok(params.with_devices(&[index])?.with_n_gpu_layers(u32::MAX))
    }
}

#[cfg(feature = "vulkan")]
fn vulkan_device(devices: &[llama_cpp_2::LlamaBackendDevice]) -> Option<usize> {
    use llama_cpp_2::LlamaBackendDeviceType::{Gpu, IntegratedGpu};
    devices
        .iter()
        .filter(|d| d.backend == "Vulkan" && matches!(d.device_type, Gpu | IntegratedGpu))
        .filter(|d| {
            // Explicit GGML_VK_VISIBLE_DEVICES can expose software renderers.
            let name = d.description.to_ascii_lowercase();
            !["llvmpipe", "lavapipe", "swiftshader", "software rasterizer"]
                .iter()
                .any(|s| name.contains(s))
        })
        .max_by_key(|d| (d.device_type == Gpu, d.memory_free))
        .map(|d| d.index)
}

// Only model weights are shared. Context, prompt and sampler belong to this request.
fn rewrite(
    backend: &LlamaBackend,
    model: &LlamaModel,
    path: &Path,
    request: serde_json::Value,
) -> Result<String> {
    let text = request["text"].as_str().context("missing transcript")?;
    let prompt = if path
        .file_name()
        .and_then(|p| p.to_str())
        .is_some_and(|s| s.starts_with("SpeakoFlow-"))
    {
        std::fs::read_to_string(path.with_file_name("speakoflow-prompt.txt"))?
    } else {
        request["prompt"]
            .as_str()
            .context("missing prompt")?
            .to_owned()
    };
    let vocab = model.vocab();
    let messages = [
        LlamaChatMessage::new("system".into(), prompt)?,
        LlamaChatMessage::new("user".into(), text.into())?,
    ];
    let mut chat = model.apply_chat_template(&model.chat_template(None)?, &messages, true)?;
    // The built-in ChatML formatter can omit the non-thinking prefix from Qwen 3.5.
    if chat.ends_with("<|im_start|>assistant\n") {
        chat.push_str("<think>\n\n</think>\n\n");
    }
    let input = vocab.tokenize(chat.as_bytes(), true, true);
    let limit = if request["clean"] == true {
        (2 * vocab.tokenize(text.as_bytes(), false, false).len() + 32).clamp(96, 1536)
    } else {
        1536
    };
    let capacity = if text.chars().count() < 2400 {
        2048
    } else {
        4096
    };
    ensure!(
        !input.is_empty() && input.len() < capacity,
        "prompt exceeds context"
    );
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get() as i32);
    let threads = (cores / 2).clamp(1, 4);
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(capacity as u32))
        .with_n_batch(capacity as u32)
        .with_n_threads(threads)
        .with_n_threads_batch(threads);
    let mut ctx = model.new_context(backend, params)?;
    let mut batch = LlamaBatch::new(input.len(), 1);
    batch.add_sequence(&input, 0, false)?;
    ctx.decode(&mut batch)?;
    let mut sampler = LlamaSampler::greedy();
    let mut bytes = Vec::new();
    for pos in input.len()..capacity.min(input.len() + limit) {
        let token = sampler.sample(&ctx, batch.n_tokens() - 1);
        if vocab.is_eog(token) {
            return Ok(checked(&bytes)?.to_owned());
        }
        bytes.extend(vocab.token_to_piece(token, true, None));
        batch.clear();
        batch.add(token, pos as i32, &[0], true)?;
        ctx.decode(&mut batch)?;
    }
    bail!("incomplete rewrite")
}

#[test]
fn cpu_mode_excludes_gpu_devices() {
    let params = model_params(false).unwrap();
    assert_eq!(params.n_gpu_layers(), 0);
    assert_eq!(params.main_gpu(), -1);
    assert_eq!(params.split_mode().unwrap(), LlamaSplitMode::None);
    #[cfg(not(feature = "vulkan"))]
    assert!(model_params(true).is_err());
}

#[cfg(all(test, feature = "vulkan"))]
#[test]
fn prefers_one_discrete_gpu_and_rejects_software() {
    use llama_cpp_2::{
        LlamaBackendDevice,
        LlamaBackendDeviceType::{Gpu, IntegratedGpu},
    };
    let device = |index, description: &str, device_type| LlamaBackendDevice {
        index,
        name: format!("Vulkan{index}"),
        description: description.into(),
        backend: "Vulkan".into(),
        memory_total: 0,
        memory_free: 0,
        device_type,
    };
    let devices = [
        device(0, "llvmpipe (LLVM)", Gpu),
        device(1, "SwiftShader Device", Gpu),
        device(2, "Intel Graphics", IntegratedGpu),
        device(3, "NVIDIA", Gpu),
    ];
    assert_eq!(vulkan_device(&devices[..2]), None);
    assert_eq!(vulkan_device(&devices[..3]), Some(2));
    assert_eq!(vulkan_device(&devices), Some(3));
}

fn checked(bytes: &[u8]) -> Result<&str> {
    let result = std::str::from_utf8(bytes)?.trim();
    ensure!(
        !result.contains("<think>") && !result.contains("</think>"),
        "unexpected reasoning markup"
    );
    Ok(result)
}

#[test]
fn rejects_reasoning_and_invalid_utf8() {
    assert!(checked(b"<think>hidden").is_err());
    assert!(checked(b"hidden</think>final").is_err());
    assert!(checked(&[0xfe]).is_err());
    assert_eq!(checked(" hello 世界 ".as_bytes()).unwrap(), "hello 世界");
}
