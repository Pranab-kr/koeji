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
REWRITERS = ("qwen", "openwhispr", "speakoflow")
MODELS = {
    "openwhispr": ("OpenWhispr/openwhispr-text-edit-0.8b-GGUF", "openwhispr-text-edit-0.8b-v1-Q4_K_M.gguf", "ff8c0e370a6be9cc4e0cc7937fe2cc14a3257a657d73e72c688e6de5248733a2"),
    "speakoflow": ("SpeakoFlow/speakoflow-mini", "SpeakoFlow-Mini-0.8B-Q4_K_M.gguf", "530e0a5d4e9314e3bae2c92aecf3ab39ca48e8cfecac41372058f9fcb742329d"),
    "encoder": (PARAKEET, "encoder.int8.onnx", "269c3819b33395c9a85b68afa6378d76cb52ccb2f38cb9e657285c23e0a1ebe8"),
    "decoder": (PARAKEET, "decoder.int8.onnx", "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5"),
    "joiner": (PARAKEET, "joiner.int8.onnx", "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98"),
    "tokens": (PARAKEET, "tokens.txt", "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d"),
    "whisper": ("ggerganov/whisper.cpp", "ggml-base.bin", "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe"),
    "qwen": ("unsloth/Qwen3.5-0.8B-GGUF", "Qwen3.5-0.8B-Q4_K_M.gguf", "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517"),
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


def install_speakoflow_prompt(root):
    # This fine-tune requires its exact published system prompt.
    target = root / "speakoflow-prompt.txt"
    expected = "42f35a44da18cd6f6b8c22a8d65d83ede15e4b798b71de4c3b0533ddeb3349af"
    if target.exists() and digest(target) == expected:
        return
    url = "https://huggingface.co/SpeakoFlow/speakoflow-mini/raw/835431771f72820251fe6c6b4b07f12b000e2647/README.md"
    with urllib.request.urlopen(url, timeout=60) as response:
        card = response.read().decode()
    fence = chr(96) * 3
    prompt = card.split("### The system prompt")[1].split(fence + "text\n")[1].split("\n" + fence)[0].encode()
    if hashlib.sha256(prompt).hexdigest() != expected:
        sys.exit("Unexpected SpeakoFlow prompt")
    target.write_bytes(prompt)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", choices=["parakeet", "whisper", "rewrite", *REWRITERS], nargs="+")
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args()
    if "rewrite" in args.stage:
        args.stage.append("openwhispr")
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
    if set(REWRITERS).intersection(args.stage):
        subprocess.run(pip + ["llama-cpp-python==0.3.38", "--extra-index-url",
                              "https://abetlen.github.io/llama-cpp-python/whl/cpu"], check=True)
        for model in REWRITERS:
            if model in args.stage:
                if model == "speakoflow":
                    install_speakoflow_prompt(root)
                install(root, model)


if __name__ == "__main__":
    main()
