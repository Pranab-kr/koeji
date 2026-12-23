use cpal::{
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig, traits::*,
};
use koeji_core::State;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
};

pub fn list() -> Result<(), Box<dyn std::error::Error>> {
    for device in cpal::default_host().input_devices()? {
        println!("{}", device.name()?);
    }
    Ok(())
}

#[derive(Default)]
struct Buffer {
    pcm: Mutex<Vec<i16>>,
    level: AtomicU8,
    failed: AtomicBool,
    full: AtomicBool,
}
pub struct Recording {
    stream: Stream,
    data: Arc<Buffer>,
    rate: u32,
    started: std::time::Instant,
}
impl Recording {
    pub fn open(name: Option<&str>) -> Result<Self, State> {
        let host = cpal::default_host();
        let device = match name {
            Some(name) => host
                .input_devices()
                .map_err(|_| State::MicError)?
                .find(|d| d.name().as_deref() == Ok(name)),
            None => host.default_input_device(),
        }
        .ok_or(State::MicError)?;
        let config = device.default_input_config().map_err(|_| State::MicError)?;
        let rate = config.sample_rate().0;
        if !(8000..=96000).contains(&rate) {
            return Err(State::MicError);
        }
        let data = Arc::new(Buffer::default());
        let stream = match config.sample_format() {
            SampleFormat::F32 => capture::<f32>,
            SampleFormat::I16 => capture::<i16>,
            SampleFormat::U16 => capture::<u16>,
            SampleFormat::I32 => capture::<i32>,
            _ => return Err(State::MicError),
        }(&device, &config.config(), data.clone())?;
        stream.play().map_err(|_| State::MicError)?;
        Ok(Self {
            stream,
            data,
            rate,
            started: std::time::Instant::now(),
        })
    }
    pub fn level(&self) -> u8 {
        self.data.level.load(Relaxed)
    }
    pub fn error(&self) -> Option<State> {
        if self.data.failed.load(Relaxed) {
            Some(State::MicError)
        } else if self.data.full.load(Relaxed) || self.started.elapsed().as_secs() >= 120 {
            Some(State::Limit)
        } else {
            None
        }
    }
    pub fn finish(self) -> Result<Vec<u8>, State> {
        drop(self.stream);
        if self.data.failed.load(Relaxed) {
            return Err(State::MicError);
        }
        let data = self.data.pcm.lock().map_err(|_| State::MicError)?;
        wav(&data, self.rate)
    }
}

fn capture<T: SizedSample + Sample>(
    device: &Device,
    config: &StreamConfig,
    data: Arc<Buffer>,
) -> Result<Stream, State>
where
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let max = config.sample_rate.0 as usize * 120;
    let errors = data.clone();
    device
        .build_input_stream(
            config,
            move |input: &[T], _| {
                let Ok(mut pcm) = data.pcm.try_lock() else {
                    return;
                };
                let mut peak = 0.0f32;
                for frame in input.chunks_exact(channels) {
                    if pcm.len() >= max {
                        data.full.store(true, Relaxed);
                        break;
                    }
                    let sample =
                        frame.iter().map(|v| v.to_sample::<f32>()).sum::<f32>() / channels as f32;
                    peak = peak.max(sample.abs());
                    pcm.push((sample.clamp(-1., 1.) * 32767.) as i16);
                }
                data.level
                    .store((peak.sqrt() * 100.).min(100.) as u8, Relaxed);
            },
            move |_| errors.failed.store(true, Relaxed),
            None,
        )
        .map_err(|_| State::MicError)
}

fn wav(samples: &[i16], rate: u32) -> Result<Vec<u8>, State> {
    if samples.len() < rate as usize / 5 || samples.iter().all(|s| *s == 0) {
        return Err(State::Empty);
    }
    let len = samples.len() as u32 * 2;
    let mut bytes = Vec::with_capacity(44 + len as usize);
    bytes.extend(b"RIFF");
    bytes.extend((36 + len).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 2).to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(len.to_le_bytes());
    for sample in samples {
        bytes.extend(sample.to_le_bytes())
    }
    Ok(bytes)
}

#[test]
fn wav_header_and_empty_audio() {
    assert_eq!(wav(&[0; 3200], 16000), Err(State::Empty));
    assert_eq!(wav(&[1; 100], 16000), Err(State::Empty));
    let data = wav(&[2; 3200], 16000).unwrap();
    assert_eq!(data.len(), 6444);
    assert_eq!(&data[24..28], &16000u32.to_le_bytes());
    assert_eq!(&data[40..44], &6400u32.to_le_bytes());
}

#[test]
#[ignore = "Opens the default microphone for one second without saving or uploading audio"]
fn local_microphone_check() {
    let capture = Recording::open(None).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(1));
    drop(capture.stream);
    let count = capture.data.pcm.lock().unwrap().len();
    println!("Received {count} frames at {} Hz", capture.rate);
    assert!(!capture.data.failed.load(Relaxed));
    assert!(count > 0);
}
