"""Build a portable x64 ZIP using only the release binaries and public setup files."""
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile
import struct

root = Path(__file__).resolve().parents[1]
output = root / "dist/koeji-0.1.0-2-windows-x86_64.zip"
output.parent.mkdir(exist_ok=True)
files = {}
for name in ("koeji.exe", "koeji-ui.exe", "koeji-daemon.exe"):
    path = root / "target/release" / name
    with path.open("rb") as stream:
        stream.seek(60)
        stream.seek(struct.unpack("<I", stream.read(4))[0])
        if stream.read(6) != b"PE\0\0\x64\x86":
            raise ValueError(f"Expected x64 Windows executable: {name}")
    files[name] = path
for name in ("README.md", "RELEASE.md", "docs/TESTING.md", "docs/rules.example.json",
             "docs/LINUX.md", "scripts/setup-local.py", "scripts/local-smoke.py"):
    files[name] = root / name
temp = output.with_suffix(".partial")
with ZipFile(temp, "w", compression=ZIP_DEFLATED) as archive:
    for name, path in files.items():
        archive.write(path, name)
with ZipFile(temp) as archive:
    if archive.testzip() or set(archive.namelist()) != set(files):
        raise ValueError("Invalid release archive")
temp.replace(output)
print(output)
