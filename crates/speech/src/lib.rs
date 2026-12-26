use anyhow::{Context, Result};
use std::path::Path;
/// Respect limited CPU affinity and cgroup quotas on small desktops and VMs.
pub fn inference_threads() -> i32 {
    std::thread::available_parallelism().map_or(4, |n| n.get().min(4) as i32)
}

pub fn parakeet(path: &Path, samples: &[f32]) -> Result<String> {
    use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig};
    let file = |name: &str| path.with_file_name(name).to_str().map(str::to_owned);
    let mut config = OfflineRecognizerConfig::default();
    let model = &mut config.model_config;
    model.transducer.encoder = file("encoder.int8.onnx");
    model.transducer.decoder = file("decoder.int8.onnx");
    model.transducer.joiner = file("joiner.int8.onnx");
    model.tokens = file("tokens.txt");
    model.model_type = Some("nemo_transducer".into());
    model.num_threads = inference_threads();
    let recognizer = OfflineRecognizer::create(&config).context("failed to load Parakeet")?;
    let stream = recognizer.create_stream();
    stream.accept_waveform(16000, samples);
    recognizer.decode(&stream);
    Ok(stream.get_result().context("decoding failed")?.text)
}

// Match resample_poly's centered low-pass filter (10 lobes, Kaiser beta 5).
// Evaluate only the taps for each output phase, with zero extension at both ends.
pub fn resample<const OUT: usize>(input: Vec<f32>, rate: usize) -> Vec<f32> {
    if rate == OUT {
        return input;
    }
    let (mut a, mut b) = (rate, OUT);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let (up, down) = (OUT / a, rate / a);
    let scale = up.max(down);
    let radius = 10 * scale;
    let mut taps: Vec<f64> = (0..=radius)
        .map(|i| {
            if i == 0 {
                return 1.;
            }
            let x = i as f64 / scale as f64;
            let angle = x * std::f64::consts::PI;
            angle.sin() / angle * i0(5. * (1. - (x / 10.).powi(2)).sqrt()) / i0(5.)
        })
        .collect();
    let gain = up as f64 / (2. * taps.iter().sum::<f64>() - 1.);
    for t in &mut taps {
        *t *= gain;
    }
    (0..(input.len() * up).div_ceil(down))
        .map(|n| {
            let center = n * down;
            let first = center.saturating_sub(radius).div_ceil(up);
            let end = ((center + radius) / up + 1).min(input.len());
            (first..end)
                .map(|i| f64::from(input[i]) * taps[center.abs_diff(i * up)])
                .sum::<f64>() as f32
        })
        .collect()
}

fn i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1., 1.);
    for k in 1..18 {
        term *= (x / (2. * k as f64)).powi(2);
        sum += term;
    }
    sum
}

#[test]
fn duration_gain_and_alias_rejection() {
    for rate in [8000, 16000, 44100, 48000, 96000] {
        let out = resample::<16000>(vec![0.5; rate], rate);
        assert_eq!(out.len(), 16000);
        assert!(out[100..15900].iter().all(|v| (v - 0.5).abs() < 0.001));
    }
    let out = resample::<16000>([1., -1.].repeat(24000), 48000);
    assert!(out[100..15900].iter().all(|v| v.abs() < 0.001));
}
