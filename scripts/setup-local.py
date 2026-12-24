"""Install only the selected local stages. Run with Python 3 and uv."""
import argparse
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import urllib.request
import urllib.error

ROOT = Path(__file__).resolve().parents[1] / "local" if "__file__" in globals() else None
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
    print("Checking", name)
    if target.exists() and digest(target) == expected:
        print(name, "already verified")
        return
    url = f"https://huggingface.co/{repo}/resolve/main/{name}"
    with tempfile.TemporaryDirectory(dir=root) as folder:
        temp = Path(folder) / name
        with urllib.request.urlopen(url, timeout=240) as response, temp.open("wb") as out:
            total = int(response.headers.get("Content-Length", 0))
            size = 0
            while block := response.read(1024 * 1024):
                out.write(block)
                size += len(block)
                if size == total or size % (4 * 1024 * 1024) == 0:
                    suffix = f" of {total // 1000000} MB" if total else ""
                    print(f"Downloading {name} - {size // 1000000} MB{suffix}")
        print("Verifying", name)
        if digest(temp) != expected:
            raise ValueError(f"Checksum failed for {name}. Retry the download.")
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
        raise ValueError("Could not verify the SpeakoFlow prompt.")
    target.write_bytes(prompt)


def check_modules(python, imports, packages):
    check = "from importlib.metadata import version; import sys; "
    check += "; ".join(imports)
    check += "; sys.exit(any(version(p) != v for p, v in (s.split('==') for s in sys.argv[1:])))"
    return subprocess.run(
        [str(python), "-I", "-c", check, *packages],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    ).returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", choices=["parakeet", "whisper", "rewrite", *REWRITERS], nargs="+")
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--uv", default="uv", help=argparse.SUPPRESS)
    parser.add_argument("--probe", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    stages = set(args.stage)
    if "rewrite" in stages:
        stages.add("openwhispr")
    root = args.root.resolve()
    root.mkdir(parents=True, exist_ok=True)
    env = root / "venv"
    python = env / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
    if not python.exists():
        if args.probe:
            sys.exit(42)
        subprocess.run([args.uv, "venv", "--python", "3.11", str(env)], check=True)

    packages, imports, models = [], [], []
    if stages.intersection(("whisper", "parakeet")):
        packages.extend(["numpy==2.4.6", "scipy==1.17.1"])
        imports.extend(["import numpy", "from scipy.signal import resample_poly"])
    if "parakeet" in stages:
        packages.append("sherpa-onnx==2.0.4")
        imports.append("import sherpa_onnx")
        models.extend(("encoder", "decoder", "joiner", "tokens"))
    if "whisper" in stages:
        packages.append("pywhispercpp==1.5.1")
        imports.append("from pywhispercpp.model import Model")
        models.append("whisper")
    if stages.intersection(REWRITERS):
        packages.append("llama-cpp-python==0.3.38")
        imports.append("from llama_cpp import Llama")
        models.extend(model for model in REWRITERS if model in stages)
    if args.probe:
        if not check_modules(python, imports, packages):
            sys.exit(42)
    else:
        print("Installing local inference packages...")
        pip = [args.uv, "pip", "install", "--no-config", "--python", str(python),
               "--only-binary", ":all:"]
        if stages.intersection(REWRITERS):
            pip.extend(["--extra-index-url", "https://abetlen.github.io/llama-cpp-python/whl/cpu"])
        subprocess.run(pip + packages, check=True, timeout=900)
        if not check_modules(python, imports, packages):
            raise ValueError("Could not load the local inference packages. Check your Python environment.")
    for model in models:
        if model == "speakoflow":
            install_speakoflow_prompt(root)
        install(root, model)


if __name__ == "__main__":
    if sys.platform == "win32":
        sys.stdout.reconfigure(encoding="utf-8")
    try:
        main()
    except (subprocess.SubprocessError, FileNotFoundError):
        print("ERROR: Could not install Python packages. Check uv, your connection and free disk space.")
        sys.exit(1)
    except (urllib.error.URLError, TimeoutError) as error:
        print(f"ERROR: Model download failed ({error}). Check access to Hugging Face and retry.")
        sys.exit(1)
    except (ValueError, OSError, IndexError) as error:
        print(f"ERROR: Local setup failed: {error}")
        sys.exit(1)
