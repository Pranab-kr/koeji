"""Build a portable x86_64 Linux tarball using the release binary and public setup files."""
import io
import struct
import tarfile
import time
from pathlib import Path

VERSION = "0.1.0-beta.2"
PREFIX = f"koeji-{VERSION}-linux-x86_64"


def read_lf(path: Path) -> bytes:
    return path.read_bytes().replace(b"\r\n", b"\n")


def add_bytes(tf: tarfile.TarFile, name: str, data: bytes, mode: int, mtime: int) -> None:
    info = tarfile.TarInfo(name=name)
    info.size = len(data)
    info.mode = mode
    info.uid = 0
    info.gid = 0
    info.uname = "root"
    info.gname = "root"
    info.mtime = mtime
    info.type = tarfile.REGTYPE
    tf.addfile(info, io.BytesIO(data))


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    binary = root / "target/release/koeji"
    data = binary.read_bytes()
    if (
        len(data) < 64
        or data[:4] != b"\x7fELF"
        or data[4] != 2
        or data[5] != 1
        or struct.unpack_from("<H", data, 18)[0] != 62
    ):
        raise ValueError(f"Expected x86_64 Linux ELF executable: {binary}")

    output = root / f"dist/{PREFIX}.tar.gz"
    output.parent.mkdir(exist_ok=True)
    now = int(time.time())

    entries: list[tuple[str, bytes, int]] = [(f"{PREFIX}/koeji", data, 0o755)]
    for name in (
        "README.md",
        "RELEASE.md",
        "docs/LINUX.md",
        "docs/TESTING.md",
        "docs/rules.example.json",
        "scripts/setup-local.py",
        "scripts/local-smoke.py",
    ):
        entries.append((f"{PREFIX}/{name}", read_lf(root / name), 0o644))
    for src, dst in (
        ("packaging/arch/koeji.desktop", f"{PREFIX}/packaging/koeji.desktop"),
        (
            "packaging/arch/koeji-daemon.service",
            f"{PREFIX}/packaging/koeji-daemon.service",
        ),
    ):
        entries.append((dst, read_lf(root / src), 0o644))

    temp = output.with_suffix(".partial")
    with tarfile.open(temp, "w:gz") as archive:
        for name, content, mode in entries:
            add_bytes(archive, name, content, mode, now)

    with tarfile.open(temp, "r:gz") as archive:
        members = {m.name: m for m in archive.getmembers()}
        expected = {name for name, _, _ in entries}
        if set(members) != expected:
            raise ValueError("Invalid release archive contents")
        if (members[f"{PREFIX}/koeji"].mode & 0o111) == 0:
            raise ValueError("Missing executable mode on koeji binary")

    temp.replace(output)
    print(f"{output} ({output.stat().st_size / (1024 * 1024):.2f} MiB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
