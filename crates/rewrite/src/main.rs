//! Isolated GGUF worker. Emit nothing until the model produces an end token.
use anyhow::{Context, Result, bail, ensure};
use llama_cpp_2::{
    context::params::LlamaContextParams,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaChatMessage, LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
};
use std::{io, num::NonZeroU32, path::Path};

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).context("missing model")?;
    let path = Path::new(&path);
    let request: serde_json::Value = serde_json::from_reader(io::stdin().lock())?;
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
    let backend = LlamaBackend::init()?;
    let model = LlamaModel::load_from_file(
        &backend,
        path,
        &LlamaModelParams::default().with_n_gpu_layers(0),
    )?;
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
    let threads = (cores / 2).clamp(4, 6).min(cores);
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(capacity as u32))
        .with_n_batch(capacity as u32)
        .with_n_threads(threads)
        .with_n_threads_batch(cores.clamp(threads, 12));
    let mut ctx = model.new_context(&backend, params)?;
    let mut batch = LlamaBatch::new(input.len(), 1);
    batch.add_sequence(&input, 0, false)?;
    ctx.decode(&mut batch)?;
    let mut sampler = LlamaSampler::greedy();
    let mut bytes = Vec::new();
    for pos in input.len()..capacity.min(input.len() + limit) {
        let token = sampler.sample(&ctx, batch.n_tokens() - 1);
        if vocab.is_eog(token) {
            print!("{}", checked(&bytes)?);
            return Ok(());
        }
        bytes.extend(vocab.token_to_piece(token, true, None));
        batch.clear();
        batch.add(token, pos as i32, &[0], true)?;
        ctx.decode(&mut batch)?;
    }
    bail!("incomplete rewrite")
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
