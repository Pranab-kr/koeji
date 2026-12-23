"""One request per process. No model downloads, network clients or audio files."""
import io
import json
import math
import os
from pathlib import Path
import sys
import wave


def offline(event, args):
    if event in ("socket.connect", "socket.getaddrinfo", "socket.sendto"):
        raise PermissionError("Local inference only")


sys.addaudithook(offline)


def transcribe(path, data):
    import numpy as np
    from scipy.signal import resample_poly

    with wave.open(io.BytesIO(data)) as wav:
        if wav.getnchannels() != 1 or wav.getsampwidth() != 2:
            raise ValueError("Expected mono PCM16")
        rate = wav.getframerate()
        samples = np.frombuffer(wav.readframes(wav.getnframes()), dtype="<i2")
    samples = samples.astype(np.float32) / 32768
    if rate != 16000:
        divisor = math.gcd(rate, 16000)
        samples = resample_poly(samples, 16000 // divisor, rate // divisor)
    if path.suffix == ".onnx":
        import sherpa_onnx

        recognizer = sherpa_onnx.OfflineRecognizer.from_transducer(
            encoder=str(path), decoder=str(path.with_name("decoder.int8.onnx")),
            joiner=str(path.with_name("joiner.int8.onnx")),
            tokens=str(path.with_name("tokens.txt")),
            model_type="nemo_transducer", num_threads=4,
        )
        stream = recognizer.create_stream()
        stream.accept_waveform(16000, samples)
        recognizer.decode_stream(stream)
        return stream.result.text.strip()

    from pywhispercpp.model import Model
    model = Model(str(path), n_threads=4, language="auto", print_progress=False)
    return "".join(segment.text for segment in model.transcribe(samples)).strip()


def rewrite(path, data):
    from llama_cpp import Llama

    request = json.loads(data)
    cpus = os.cpu_count() or 4
    threads = max(4, min(6, cpus // 2))
    batch_threads = max(threads, min(12, cpus))
    ctx = 2048 if len(request["text"]) < 2400 else 4096
    model = Llama(
        model_path=str(path),
        n_ctx=ctx,
        n_threads=threads,
        n_threads_batch=batch_threads,
        verbose=False,
    )
    return generate(model, path, request)


def generate(model, path, request):
    prompt, text = request["prompt"], request["text"]
    if path.name.startswith("openwhispr-"):
        text = f"<transcript>\n{text}\n</transcript>"
    elif path.name.startswith("SpeakoFlow-"):
        prompt = path.with_name("speakoflow-prompt.txt").read_text(encoding="utf-8")
    # All three GGUF templates default to non-thinking generation.
    # Short dictation can trigger repetition loops. Never deliver partial text.
    limit = 1536
    if request.get("clean"):
        tokens = len(model.tokenize(request["text"].encode(), add_bos=False))
        limit = min(limit, max(96, 2 * tokens + 32))
    response = model.create_chat_completion(messages=[
        {"role": "system", "content": prompt},
        {"role": "user", "content": text},
    ], temperature=0, max_tokens=limit)
    choice = response["choices"][0]
    if choice["finish_reason"] != "stop":
        raise ValueError("Incomplete rewrite")
    result = choice["message"]["content"].strip()
    if "<think>" in result or "</think>" in result:
        raise ValueError("Unexpected reasoning markup")
    return result


if __name__ == "__main__":
    path = Path(sys.argv[1]).resolve(strict=True)
    run = transcribe if path.suffix in (".bin", ".onnx") else rewrite
    sys.stdout.buffer.write(run(path, sys.stdin.buffer.read()).encode("utf-8"))
