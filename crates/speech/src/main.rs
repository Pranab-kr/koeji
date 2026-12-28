//! One-shot CPU recognizer or persistent worker with per-recording decoder state.
use anyhow::{Context, Result, ensure};
use std::{io, path::Path};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[path = "../../worker.rs"]
mod worker;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().context("missing model")?;
    let path = Path::new(&path);
    let serve = args.next().is_some_and(|arg| arg == "--serve");
    let gpu = serve && args.next().is_some_and(|arg| arg == "--gpu");
    if path.ends_with("encoder.int8.onnx") {
        return run(serve, koeji_speech::load_parakeet(path)?);
    }

    let mut config = WhisperContextParameters::default();
    // Vulkan builds enable GPU by default. Explicitly disable it for CPU retries.
    config.use_gpu(gpu);
    if gpu {
        #[cfg(feature = "vulkan")]
        ensure!(
            !whisper_rs::vulkan::list_devices().is_empty(),
            "no Vulkan GPU"
        );
        #[cfg(not(feature = "vulkan"))]
        anyhow::bail!("Vulkan support not compiled");
    }
    let model = WhisperContext::new_with_params(path, config)?;
    run(serve, |samples| whisper(&model, samples))
}

fn run(serve: bool, transcribe: impl Fn(&[f32]) -> Result<String>) -> Result<()> {
    if serve {
        return worker::serve(|data: &[u8]| transcribe(&read_wav(data)?));
    }
    let text = transcribe(&read_wav(io::stdin().lock())?)?;
    print!("{}", text.trim());
    Ok(())
}

fn read_wav(input: impl io::Read) -> Result<Vec<f32>> {
    let mut wav = hound::WavReader::new(input)?;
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
    Ok(koeji_speech::resample::<16000>(
        samples,
        spec.sample_rate as usize,
    ))
}

fn whisper(model: &WhisperContext, samples: &[f32]) -> Result<String> {
    let mut state = model.create_state()?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(koeji_speech::inference_threads());
    // A null language requests auto-detection without allocating a C string per call.
    params.set_language(None);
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

#[test]
fn wav_requests_decode_independently() -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    for sample in [16384_i16, -8192] {
        let mut data = io::Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut data, spec)?;
        writer.write_sample(sample)?;
        writer.finalize()?;
        let wav = data.into_inner();
        assert!(read_wav(&wav[..wav.len() - 1]).is_err());
        assert_eq!(read_wav(wav.as_slice())?, [f32::from(sample) / 32768.]);
    }
    Ok(())
}
