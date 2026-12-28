mod parakeet;
#[path = "../../parakeet_runtime.rs"]
pub mod parakeet_runtime;
pub use parakeet::load_parakeet;

/// Leave a logical CPU for the desktop on smaller machines.
pub fn inference_threads() -> i32 {
    std::thread::available_parallelism().map_or(1, |n| (n.get() - 1).clamp(1, 4) as i32)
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
