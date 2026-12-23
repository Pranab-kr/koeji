# /// script
# requires-python = ">=3.11,<3.12"
# dependencies = ["numpy==2.4.6", "scipy==1.17.1", "pyrnnoise==0.4.6", "sherpa-onnx==2.0.4"]
# ///
"""Compare independent input treatments on a local WAV. No network or transcript logs."""
import argparse
import math
import re
import time
import wave
from pathlib import Path
from statistics import median

import numpy as np
from pyrnnoise import RNNoise
import sherpa_onnx
from scipy.signal import resample_poly

RATE = 48000
FRAME = 480


def load(path):
    with wave.open(str(path)) as wav:
        if wav.getnchannels() != 1 or wav.getsampwidth() != 2:
            raise ValueError("Use mono 16-bit PCM")
        rate = wav.getframerate()
        x = np.frombuffer(wav.readframes(wav.getnframes()), "<i2").astype(np.float32) / 32768
    divisor = math.gcd(rate, RATE)
    return resample_poly(x, RATE // divisor, rate // divisor)


def cases(x):
    rng = np.random.default_rng(42)
    padded = np.pad(x, RATE // 2)
    yield "baseline", padded
    t = np.arange(len(padded)) / RATE
    fan = np.sin(2 * np.pi * 120 * t) + rng.normal(size=len(t))
    yield "fan proxy", padded + .025 * fan
    clicks = padded.copy()
    for i in range(0, len(clicks) - 960, 7200):
        clicks[i:i+960] += .25 * rng.normal(size=960) * np.exp(-np.arange(960)/200)
    yield "typing proxy", clicks
    yield "quiet", padded * .04
    # Remove only leading/trailing near-silence to stress the first and last words.
    voiced = np.flatnonzero(np.abs(x) > .01)
    if not len(voiced):
        raise ValueError("Reference needs audible speech")
    yield "tight edges", x[voiced[0]:voiced[-1]+1]


def acoustic(x):
    """Exercise speakers and microphone only when explicitly requested."""
    import sounddevice as sd

    # Keep a tail for device latency and flush the playback buffer.
    playback = np.pad(x, (RATE // 4, RATE // 2))
    recorded = sd.playrec(playback, RATE, channels=1, dtype="float32", blocking=True)
    if sd.get_status() or not np.any(recorded):
        raise RuntimeError("Audio overrun, underrun or no microphone signal")
    return recorded[:, 0].copy()


def trim(x):
    frames = np.pad(x, (0, -len(x) % FRAME)).reshape(-1, FRAME)
    active = np.flatnonzero(np.mean(frames**2, axis=1) > 1e-5)
    if not len(active):
        return x
    return x[max(0, active[0]-15)*FRAME:(active[-1]+16)*FRAME]


def denoise(x):
    # Flush the one-frame processing delay and preserve the original duration.
    pcm = np.rint(np.pad(x, (0, FRAME + (-len(x) % FRAME))) * 32767).astype(np.int16)
    frames = RNNoise(sample_rate=RATE).denoise_chunk(pcm, partial=True)
    y = np.concatenate([frame.reshape(-1) for _, frame in frames])
    if len(y) < len(x) + FRAME:
        raise ValueError("Missing RNNoise output")
    return y[FRAME:len(x)+FRAME].astype(np.float32) / 32768


def words(text):
    return re.findall(r"[\w']+", text.casefold())


def errors(ref, hyp):
    row = list(range(len(hyp)+1))
    for i, word in enumerate(ref, 1):
        prev, row = row, [i]
        for j, guess in enumerate(hyp, 1):
            row.append(min(prev[j]+1, row[-1]+1, prev[j-1]+(word != guess)))
    return row[-1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--acoustic", action="store_true",
                        help="Play each case and record the default microphone in memory")
    parser.add_argument("wav", type=Path)
    parser.add_argument("reference", help="Expected words using the recognizer's number format")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1]/"local")
    args = parser.parse_args()
    ref = words(args.reference)
    if not ref:
        parser.error("Provide reference words")
    model = sherpa_onnx.OfflineRecognizer.from_transducer(
        **{k: str(args.root / f"{k}.int8.onnx") for k in ("encoder", "decoder", "joiner")},
        tokens=str(args.root / "tokens.txt"), model_type="nemo_transducer", num_threads=4)
    print("Case,Filter,Seconds,Median filter ms,Word errors,Reference words,First/last correct")
    for name, samples in cases(load(args.wav)):
        samples = np.clip(samples, -1, 1).astype(np.float32)
        if args.acoustic:
            samples = acoustic(samples)
        for method, process in [("raw", lambda a: a), ("trim", trim), ("rnnoise", denoise)]:
            timings = []
            for _ in range(3):
                start = time.perf_counter()
                y = process(samples)
                timings.append((time.perf_counter()-start)*1000)
            stream = model.create_stream()
            stream.accept_waveform(16000, resample_poly(y, 1, 3))
            model.decode_stream(stream)
            hyp = words(stream.result.text)
            edges = bool(hyp) and ref[0] == hyp[0] and ref[-1] == hyp[-1]
            print(f"{name},{method},{len(y)/RATE:.3f},{median(timings):.2f},{errors(ref,hyp)},{len(ref)},{edges}")


if __name__ == "__main__":
    main()
