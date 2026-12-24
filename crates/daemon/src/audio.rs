use cpal::{
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig, traits::*,
};
use koeji_core::State;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering::Relaxed},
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
    failed: AtomicBool,
    full: AtomicBool,
}
pub struct Recording {
    stream: Stream,
    speech: Speech,
    analyzed: usize,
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
            speech: Speech::default(),
            analyzed: 0,
            data,
            rate,
            started: std::time::Instant::now(),
        })
    }
    // Analyze only new samples, outside the audio callback and its lock.
    pub fn level(&mut self) -> u8 {
        let Ok(pcm) = self.data.pcm.lock() else {
            return 0;
        };
        let fresh = pcm[self.analyzed..].to_vec();
        self.analyzed = pcm.len();
        drop(pcm);
        self.speech.feed(&fresh, self.rate);
        self.speech.level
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
    pub fn finish(mut self) -> Result<Vec<u8>, State> {
        drop(self.stream);
        if self.data.failed.load(Relaxed) {
            return Err(State::MicError);
        }
        let data = self.data.pcm.lock().map_err(|_| State::MicError)?;
        self.speech.feed(&data[self.analyzed..], self.rate);
        self.speech.encode(&data, self.rate)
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
                for frame in input.chunks_exact(channels) {
                    if pcm.len() >= max {
                        data.full.store(true, Relaxed);
                        break;
                    }
                    let sample =
                        frame.iter().map(|v| v.to_sample::<f32>()).sum::<f32>() / channels as f32;
                    pcm.push((sample.clamp(-1., 1.) * 32767.) as i16);
                }
            },
            move |_| errors.failed.store(true, Relaxed),
            None,
        )
        .map_err(|_| State::MicError)
}

// The detector sees 16 ms mono frames at 16 kHz. Keep the original PCM for
// transcription. Carry fractional samples between callbacks (e.g. 44.1 kHz).
#[derive(Default)]
struct Speech {
    detector: earshot::Detector,
    frame: Vec<i16>,
    phase: u32,
    weighted: i64,
    level: u8,
    recent: u8,
    heard: bool,
}
impl Speech {
    fn feed(&mut self, samples: &[i16], rate: u32) {
        for &sample in samples {
            let mut remaining = earshot::SAMPLE_RATE as u32;
            while remaining > 0 {
                let take = remaining.min(rate - self.phase);
                self.weighted += i64::from(sample) * i64::from(take);
                self.phase += take;
                remaining -= take;
                if self.phase == rate {
                    self.frame.push((self.weighted / i64::from(rate)) as i16);
                    self.phase = 0;
                    self.weighted = 0;
                    if self.frame.len() == earshot::FRAME_SIZE {
                        let score = self.detector.predict(self.frame.as_slice()).as_f32();
                        let rms = (self
                            .frame
                            .iter()
                            .map(|&x| f32::from(x).powi(2))
                            .sum::<f32>()
                            / earshot::FRAME_SIZE as f32)
                            .sqrt();
                        self.observe(score, rms);
                        self.frame.clear();
                    }
                }
            }
        }
    }
    fn observe(&mut self, score: f32, rms: f32) {
        // Six of eight frames (~100 ms of speech) exclude isolated clicks.
        const MIN_SPEECH_RMS: f32 = 32.;
        let voiced = score >= 0.6 && rms >= MIN_SPEECH_RMS;
        self.recent = (self.recent << 1) | u8::from(voiced);
        self.heard |= self.recent.count_ones() >= 6;
        // Display only. Give quiet words more height and bridge short gaps
        // between the 16 ms detector frames and the pill's 40 ms polls.
        let target = if voiced && self.recent.count_ones() >= 2 {
            // 16 at the speech floor, then 7 per doubling of amplitude.
            // The pill reaches full height at 65 (RMS 4096).
            (16. + 7. * (rms / MIN_SPEECH_RMS).log2()).round().min(100.) as u8
        } else {
            0
        };
        let release = (u16::from(self.level) * 3 / 4) as u8;
        self.level = target.max(release);
    }
    fn encode(&self, samples: &[i16], rate: u32) -> Result<Vec<u8>, State> {
        if !self.heard {
            return Err(State::Empty);
        }
        wav(samples, rate)
    }
}

#[test]
fn quiet_speech_moves_the_meter_without_opening_the_transcription_gate() {
    let mut speech = Speech::default();
    for _ in 0..8 {
        speech.observe(0.95, 31.);
        speech.observe(0.4, 600.);
    }
    assert_eq!(speech.level, 0);
    speech.observe(0.95, 64.);
    assert_eq!(speech.level, 0);
    speech.observe(0.95, 64.);
    assert_eq!(speech.level, 23);
    speech.observe(0., 0.);
    assert_eq!(speech.level, 17);
    for _ in 0..16 {
        speech.observe(0., 0.);
    }
    assert_eq!(speech.level, 0);
    assert!(!speech.heard);
}

#[test]
fn display_response_keeps_loud_speech_and_original_pcm() {
    let mut speech = Speech::default();
    for _ in 0..6 {
        speech.observe(0.9, 4096.);
    }
    assert_eq!(speech.level, 65);
    let samples = [-60i16, 0, 42, 4096].repeat(800);
    let bytes = speech.encode(&samples, 16000).unwrap();
    let original: Vec<_> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    assert_eq!(&bytes[44..], original);
}

#[test]
fn quiet_or_non_speech_capture_never_reaches_transcription() {
    for rate in [8000, 16000, 44100, 48000, 96000] {
        let mut noise = vec![0i16; rate as usize];
        noise[123] = 21000;
        for (i, x) in noise.iter_mut().enumerate().skip(200) {
            *x = ((i * 17) % 43) as i16 - 21;
        }
        let mut speech = Speech::default();
        for part in noise.chunks(397) {
            speech.feed(part, rate)
        }
        assert_eq!(speech.level, 0);
        assert_eq!(speech.frame.len(), 16000 % earshot::FRAME_SIZE);
        assert_eq!(speech.encode(&noise, rate), Err(State::Empty));
    }
}

#[test]
fn meter_stops_in_pauses_but_keeps_a_short_spoken_word() {
    let mut speech = Speech::default();
    for _ in 0..6 {
        speech.observe(0.92, 500.)
    }
    assert!(speech.level > 0);
    speech.feed(&[0; 16000], 16000);
    assert_eq!(speech.level, 0);
    assert!(speech.heard);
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
