//! Single-request CPU recognizer. No model discovery, network or temporary WAV.
use anyhow::{Context, Result, ensure};
use std::{io, path::Path};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).context("missing model")?;
    let path = Path::new(&path);
    let mut wav = hound::WavReader::new(io::stdin().lock())?;
    let spec = wav.spec();
    ensure!(
        spec.channels == 1
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int,
        "expected mono PCM16"
    );
    ensure!(
        (8000..=384000).contains(&spec.sample_rate),
        "unsupported sample rate"
    );
    let samples = wav
        .samples::<i16>()
        .map(|s| s.map(|v| f32::from(v) / 32768.))
        .collect::<Result<Vec<_>, _>>()?;
    ensure!(!samples.is_empty(), "empty input");
    let samples = koeji_speech::resample::<16000>(samples, spec.sample_rate as usize);
    let text = if path.ends_with("encoder.int8.onnx") {
        koeji_speech::parakeet(path, &samples)?
    } else {
        whisper(path, &samples)?
    };
    // Windows workers also send UTF-8 through the pipe.
    print!("{}", text.trim());
    Ok(())
}

fn whisper(path: &Path, samples: &[f32]) -> Result<String> {
    let model = WhisperContext::new_with_params(path, WhisperContextParameters::default())?;
    let mut state = model.create_state()?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(koeji_speech::inference_threads());
    params.set_language(Some("auto"));
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    state.full(params, samples)?;
    let mut text = String::new();
    for segment in state.as_iter() {
        text.push_str(segment.to_str()?);
    }
    Ok(text)
}
