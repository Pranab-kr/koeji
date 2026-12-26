//! Opt-in audio experiment. Do not log transcripts or save captured samples.
use anyhow::{Context, Result, ensure};
use koeji_speech::{parakeet, resample};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const RATE: usize = 48000;
const FRAME: usize = 480;

fn trim(x: &[f32]) -> Vec<f32> {
    let mut active = x
        .chunks(FRAME)
        .enumerate()
        .filter(|(_, f)| f.iter().map(|v| v * v).sum::<f32>() > FRAME as f32 * 1e-5);
    let Some((first, _)) = active.next() else {
        return x.to_vec();
    };
    let last = active.next_back().map_or(first, |(i, _)| i);
    x[first.saturating_sub(15) * FRAME..x.len().min((last + 16) * FRAME)].to_vec()
}

fn denoise(x: &[f32]) -> Vec<f32> {
    let mut state = nnnoiseless::DenoiseState::new();
    let mut input = x
        .iter()
        .map(|f| f.clamp(-1., 1.) * 32767.)
        .collect::<Vec<_>>();
    input.resize((x.len().div_ceil(FRAME) + 1) * FRAME, 0.);
    let mut output = vec![0.; input.len()];
    for (i, o) in input.chunks(FRAME).zip(output.chunks_mut(FRAME)) {
        state.process_frame(o, i);
    }
    output[FRAME..FRAME + x.len()]
        .iter()
        .map(|v| v / 32768.)
        .collect()
}

fn acoustic(x: Vec<f32>) -> Result<Vec<f32>> {
    use cpal::traits::*;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };
    let host = cpal::default_host();
    let input = host.default_input_device().context("no microphone")?;
    let output = host.default_output_device().context("no speakers")?;
    let frames = x.len() + RATE * 3 / 4;
    let recorded = Arc::new(Mutex::new(Vec::with_capacity(frames)));
    let data = recorded.clone();
    let failed = Arc::new(AtomicBool::new(false));
    let signal = failed.clone();
    let capture = input.build_input_stream(
        &cpal::StreamConfig {
            channels: 1,
            sample_rate: cpal::SampleRate(RATE as u32),
            buffer_size: cpal::BufferSize::Default,
        },
        move |x: &[f32], _| data.lock().unwrap().extend_from_slice(x),
        move |_| signal.store(true, Ordering::Release),
        None,
    )?;
    let duration = Duration::from_secs_f64(x.len() as f64 / RATE as f64 + 0.5);
    let mut samples = x.into_iter();
    let signal = failed.clone();
    let speaker = output.build_output_stream(
        &cpal::StreamConfig {
            channels: 2,
            sample_rate: cpal::SampleRate(RATE as u32),
            buffer_size: cpal::BufferSize::Default,
        },
        move |buf: &mut [f32], _| {
            for pair in buf.chunks_mut(2) {
                pair.fill(samples.next().unwrap_or_default());
            }
        },
        move |_| signal.store(true, Ordering::Release),
        None,
    )?;
    capture.play()?;
    std::thread::sleep(Duration::from_millis(250));
    speaker.play()?;
    std::thread::sleep(duration);
    drop(speaker);
    drop(capture);
    let result = std::mem::take(&mut *recorded.lock().unwrap());
    ensure!(
        !failed.load(Ordering::Acquire) && result.iter().any(|v| *v != 0.),
        "device error or empty capture"
    );
    Ok(result)
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
fn errors(expected: &[String], actual: &[String]) -> usize {
    let mut row = (0..=actual.len()).collect::<Vec<_>>();
    for (n, word) in expected.iter().enumerate() {
        let prev = row;
        row = vec![n + 1];
        for (i, got) in actual.iter().enumerate() {
            row.push((prev[i + 1].min(row[i]) + 1).min(prev[i] + usize::from(got != word)));
        }
    }
    row[actual.len()]
}

fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    ensure!(
        args.len() == 2 || (args.len() == 3 && args[2] == "--acoustic"),
        "expected WAV REFERENCE [--acoustic]"
    );
    let root = PathBuf::from(std::env::var_os("KOEJI_LOCAL_DIR").context("set KOEJI_LOCAL_DIR")?);
    let mut wav = hound::WavReader::open(&args[0])?;
    let spec = wav.spec();
    ensure!(
        spec.channels == 1
            && spec.bits_per_sample == 16
            && (8000..=384000).contains(&spec.sample_rate),
        "expected mono PCM16"
    );
    let x = resample::<RATE>(
        wav.samples::<i16>()
            .map(|v| v.map(|v| f32::from(v) / 32768.))
            .collect::<Result<_, _>>()?,
        spec.sample_rate as usize,
    );
    let expected = words(&args[1]);
    ensure!(!expected.is_empty(), "provide reference words");
    let audible = |f: &f32| f.abs() > 0.01;
    let first = x.iter().position(audible).context("no speech")?;
    let last = x.iter().rposition(audible).unwrap();
    let mut base = vec![0.; RATE / 2];
    base.extend_from_slice(&x);
    base.resize(base.len() + RATE / 2, 0.);
    let mut seed = 42_u64;
    let mut noise = || {
        let mut uniform = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((seed >> 32) as f32 + 1.) / u32::MAX as f32
        };
        (-2. * uniform().ln()).sqrt() * (std::f32::consts::TAU * uniform()).cos()
    };
    let fan = base
        .iter()
        .enumerate()
        .map(|(i, s)| s + 0.025 * ((std::f32::consts::TAU * i as f32 / 400.).sin() + noise()))
        .collect();
    let mut clicks = base.clone();
    for (i, x) in clicks.iter_mut().enumerate() {
        let k = i % 7200;
        if k < 960 {
            *x += 0.25 * noise() * (-(k as f32) / 200.).exp();
        }
    }
    let quiet = base.iter().map(|v| v * 0.04).collect();
    type Filter = fn(&[f32]) -> Vec<f32>;
    let filters: [Filter; 3] = [<[f32]>::to_vec, trim, denoise];
    for (case, samples) in [
        ("baseline", base),
        ("fan", fan),
        ("typing", clicks),
        ("quiet", quiet),
        ("tight", x[first..=last].to_vec()),
    ] {
        let samples = if args.len() == 3 {
            acoustic(samples)?
        } else {
            samples
        };
        for (name, filter) in ["untreated", "trim", "denoise"].into_iter().zip(filters) {
            let mut timings = [Duration::ZERO; 3];
            let mut filtered = vec![];
            for d in &mut timings {
                let start = Instant::now();
                filtered = filter(&samples);
                *d = start.elapsed();
            }
            timings.sort();
            let actual = words(&parakeet(
                &root.join("encoder.int8.onnx"),
                &resample::<16000>(filtered, RATE),
            )?);
            println!(
                "{case} {name} edits={}/{} edges={} median={:?}",
                errors(&expected, &actual),
                expected.len(),
                expected.first() == actual.first() && expected.last() == actual.last(),
                timings[1]
            );
        }
    }
    Ok(())
}

#[test]
fn word_edits_and_filter_duration() {
    assert_eq!(errors(&words("Hello, WORLD"), &words("hello new world")), 1);
    assert_eq!(denoise(&[0.; 1234]).len(), 1234);
}
