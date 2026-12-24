"""Live local dictation acceptance test. Uses the default microphone and clipboard."""
import argparse
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import tempfile
import time
import tkinter as tk

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--model", choices=["whisper", "parakeet"], default="parakeet")
parser.add_argument("--rewriter", choices=["qwen", "openwhispr", "speakoflow"], default="openwhispr")
parser.add_argument("--speak", action="store_true", help="play the test sentence over speakers")
parser.add_argument("--bin-dir", type=Path, help="Use an extracted release directory")
args = parser.parse_args()
windows = os.name == "nt"
binary = args.bin_dir.resolve() if args.bin_dir else Path(__file__).resolve().parents[1] / "target" / "debug"
suffix = ".exe" if windows else ""
phrase = "Please schedule a meeting for Wednesday at ten in the morning."
flags = sp.CREATE_NO_WINDOW if windows else 0


def cli(command):
    result = sp.run([binary / ("koeji" + suffix), command], env=env,
                    text=True, capture_output=True, timeout=6, creationflags=flags)
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    return result.stdout.strip()


def wait(seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        root.update()
        time.sleep(.015)


def record(seconds, playback=False, cancelling=False):
    root.lift()
    entry.focus_force()
    wait(.3)
    if root.focus_get() != entry:
        raise RuntimeError("Test editor needs focus")
    if cli("start") != "Recording":
        raise RuntimeError("Cannot start microphone")
    label.config(text="Recording · " + phrase)
    if cancelling:
        label.config(text="Checking cancellation. Wait for the next recording.")
    wait(.5)
    if playback:
        cmd = (["powershell.exe", "-NoProfile", "-Command",
                f"Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak('{phrase}')"]
               if windows else ["espeak", phrase])
        sp.run(cmd, check=True, timeout=20, creationflags=flags)
    wait(seconds)
    label.config(text="Processing on device. Keep this editor focused.")
    if cli("stop") != "Transcribing":
        raise RuntimeError("No recording")


with tempfile.TemporaryDirectory() as tmp:
    env = dict(os.environ, LOCALAPPDATA=tmp, XDG_DATA_HOME=tmp)
    db = Path(tmp, "Koeji" if windows else "koeji", "history.sqlite3")
    probe = sp.run([binary / ("koeji" + suffix), "status"], env=env,
                   capture_output=True, timeout=6, creationflags=flags)
    missing = b"Start koeji-daemon first." if windows else b"Check koeji-daemon"
    if probe.returncode != 1 or missing not in probe.stderr:
        raise RuntimeError("Close the existing daemon before running the test")
    if windows:
        import ctypes
        ctypes.windll.user32.SetProcessDPIAware()
    root = tk.Tk()
    root.title("Koeji offline test")
    label = tk.Label(root, text="Checking cancellation. Wait for Recording before speaking.")
    label.pack(padx=10, pady=10)
    entry = tk.Text(root, width=76, height=4)
    entry.pack(padx=10, pady=10)
    root.update()
    daemon = sp.Popen([binary / ("koeji" + suffix), "--daemon", "--local", args.model, "--rewriter", args.rewriter],
                      env=env, creationflags=flags)
    ready = False
    try:
        for _ in range(60):
            wait(.1)
            if daemon.poll() is not None:
                raise RuntimeError("Close any running Koeji daemon and check local setup")
            if db.exists():
                try:
                    ready = cli("status") == "Idle"
                except RuntimeError:
                    continue
                if ready:
                    break
        if not ready or daemon.poll() is not None:
            raise RuntimeError("Daemon unavailable")
        record(.6, cancelling=True)
        wait(.25)
        if cli("cancel") != "Idle":
            raise RuntimeError("Cancel failed")
        wait(.9)
        label.config(text="Get ready to say " + phrase)
        wait(1)
        record(.6 if args.speak else 7, args.speak)
        deadline = time.monotonic() + 370
        while time.monotonic() < deadline:
            wait(.15)
            state = cli("status")
            if state not in ("Transcribing", "Cleaning"):
                break
        wait(1.2)
        connection = sqlite3.connect(db)
        try:
            rows = connection.execute("SELECT raw, final, model, rewrite, failed FROM transcripts").fetchall()
        finally:
            connection.close()
        if len(rows) != 1:
            raise RuntimeError("Expected one completed session after cancellation")
        raw, final, model, rewrite, failed = rows[0]
        if failed or not model.startswith("Local /") or "Local /" not in (rewrite or ""):
            raise RuntimeError("Both stages must succeed locally")
        if not final or entry.get("1.0", "end-1c").replace("\r\n", "\n") != final.replace("\r\n", "\n"):
            raise RuntimeError(f"Editor did not receive exact final text ({state})")
        for text in (raw, final):
            if not (all(word in text.lower() for word in ("meeting", "wednesday", "morning"))
                    and ("ten" in text.lower() or "10" in text)):
                raise RuntimeError("Paste succeeded but the requested sentence was not preserved")
        print("Passed microphone, cancellation, local transcription, rewrite and editor paste")
    finally:
        try:
            if ready and daemon.poll() is None:
                cli("quit")
                daemon.wait(timeout=8)
        finally:
            if daemon.poll() is None:
                daemon.terminate()
                daemon.wait(timeout=8)
            root.destroy()
