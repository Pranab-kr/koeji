"""Exercise real X11 selections and simulated dictation inside CI's disposable Xvfb."""
import os
import subprocess as sp
import tempfile
import time
from pathlib import Path

if os.getenv("CI") != "true" or not os.getenv("XVFB_AUTHORITY", os.getenv("XAUTHORITY")):
    raise SystemExit("Run only under xvfb-run on an isolated CI runner")

import tkinter as tk

bin_dir = Path(os.getenv("KOEJI_BIN_DIR", "target/debug")).resolve()


def cli(command):
    return sp.check_output([bin_dir / "koeji", command], text=True, timeout=6).strip()


def wait_until(predicate):
    for _ in range(100):
        root.update()
        if predicate():
            return
        time.sleep(0.05)
    raise AssertionError("X11 smoke test timed out")


def selection():
    return sp.check_output(["xclip", "-selection", "clipboard", "-out"], timeout=2)


def set_selection(value):
    sp.run(["xclip", "-selection", "clipboard"], input=value, check=True)


with tempfile.TemporaryDirectory() as tmp:
    os.environ.update(XDG_RUNTIME_DIR=tmp, XDG_DATA_HOME=tmp)
    os.environ.pop("WAYLAND_DISPLAY", None)
    wm = sp.Popen(["openbox"])
    daemon = sp.Popen([bin_dir / "koeji", "--daemon", "--simulate"])
    try:
        root = tk.Tk(className="KoejiEditor")
        root.title("Koeji smoke editor")
        entry = tk.Entry(root)
        entry.pack()
        wait_until(lambda: Path(tmp, "koeji.sock").exists())
        time.sleep(0.6)
        root.update()
        window = sp.check_output(["xdotool", "search", "--name", "^Koeji smoke editor$"]).strip()
        sp.run(["xdotool", "windowactivate", "--sync", window], check=True, timeout=3)
        entry.focus_force()
        root.update()
        set_selection(b"previous")
        assert cli("start") == "Recording"
        wait_until(lambda: sp.run(["xdotool", "search", "--name", "Koeji pill"], stdout=sp.DEVNULL).returncode == 0)
        assert cli("stop") == "Ready"
        assert cli("retry") == "Sent"
        wait_until(lambda: entry.get() == "Hello from Koeji.")
        wait_until(lambda: selection() == b"previous")
        assert cli("retry") == "Sent"
        wait_until(lambda: entry.get() == "Hello from Koeji." * 2)
        set_selection(b"newer")
        time.sleep(0.9)
        assert selection() == b"newer"
        assert cli("cancel") == "Idle"
        assert cli("copy-last") == "Copied"
        assert selection() == b"Hello from Koeji."
        assert cli("quit") == "Idle"
        daemon.wait(timeout=4)
    finally:
        for child in (daemon, wm):
            if child.poll() is None:
                child.terminate()
                child.wait(timeout=4)
