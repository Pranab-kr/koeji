"""Install only the selected local stages. Run with Python 3 and uv."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parents[1] / "local"
PARAKEET = "csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"
MODELS = {
    "encoder": (PARAKEET, "encoder.int8.onnx", "269c3819b33395c9a85b68afa6378d76cb52ccb2f38cb9e657285c23e0a1ebe8"),
    "decoder": (PARAKEET, "decoder.int8.onnx", "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5"),
    "joiner": (PARAKEET, "joiner.int8.onnx", "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98"),
    "tokens": (PARAKEET, "tokens.txt", "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d"),
    "whisper": ("ggerganov/whisper.cpp", "ggml-base.bin", "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe"),
    "rewrite": ("Qwen/Qwen2.5-0.5B-Instruct-GGUF", "qwen2.5-0.5b-instruct-q4_k_m.gguf", "74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db"),
}


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def install(root, stage):
    repo, name, expected = MODELS[stage]
    target = root / name
    if target.exists() and digest(target) == expected:
        print(name, "already verified")
        return
    url = f"https://huggingface.co/{repo}/resolve/main/{name}"
    with tempfile.TemporaryDirectory(dir=root) as folder:
        temp = Path(folder) / name
        with urllib.request.urlopen(url, timeout=240) as response, temp.open("wb") as out:
            shutil.copyfileobj(response, out)
        if digest(temp) != expected:
            sys.exit(f"Checksum failed for {name}")
        temp.replace(target)
    print(name, target.stat().st_size, "bytes verified")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", choices=["parakeet", "whisper", "rewrite"], nargs="+")
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args()
    root = args.root.resolve()
    root.mkdir(parents=True, exist_ok=True)
    env = root / "venv"
    python = env / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
    if not python.exists():
        subprocess.run(["uv", "venv", "--python", "3.11", str(env)], check=True)
    pip = ["uv", "pip", "install", "--python", str(python), "--only-binary", ":all:"]
    if "parakeet" in args.stage:
        subprocess.run(pip + ["sherpa-onnx==2.0.4", "numpy==2.4.6", "scipy==1.17.1"], check=True)
        for part in ("encoder", "decoder", "joiner", "tokens"):
            install(root, part)
    if "whisper" in args.stage:
        subprocess.run(pip + ["pywhispercpp==1.5.1", "numpy==2.4.6", "scipy==1.17.1"], check=True)
        install(root, "whisper")
    if "rewrite" in args.stage:
        subprocess.run(pip + ["llama-cpp-python==0.3.38", "--extra-index-url",
                              "https://abetlen.github.io/llama-cpp-python/whl/cpu"], check=True)
        install(root, "rewrite")


if __name__ == "__main__":
    main()
