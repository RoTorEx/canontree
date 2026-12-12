"""Download (with SHA-256 verification) and exec the native CanonTree binary."""

from __future__ import annotations

import hashlib
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

from . import __version__


def _asset_name() -> str:
    sys_name = platform.system().lower()
    machine = platform.machine().lower()
    if sys_name == "darwin" and machine in ("arm64", "aarch64"):
        return "canontree-macos-aarch64.tar.gz"
    if sys_name == "darwin" and machine in ("x86_64", "amd64"):
        return "canontree-macos-x86_64.tar.gz"
    if sys_name == "linux" and machine in ("arm64", "aarch64"):
        return "canontree-linux-aarch64.tar.gz"
    if sys_name == "linux" and machine in ("x86_64", "amd64"):
        return "canontree-linux-x86_64.tar.gz"
    raise RuntimeError(f"Unsupported platform {sys_name}/{machine} for prebuilt canontree binary.")


def _cache_root() -> Path:
    if env_dir := os.environ.get("CANONTREE_CACHE_DIR"):
        return Path(env_dir)
    if platform.system().lower() == "darwin":
        return Path.home() / "Library" / "Caches" / "canontree"
    xdg = os.environ.get("XDG_CACHE_HOME")
    base = Path(xdg) if xdg else (Path.home() / ".cache")
    return base / "canontree"


def _fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": f"canontree-pypi/{__version__}"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return resp.read()


def ensure_binary() -> Path:
    cache_dir = _cache_root() / f"v{__version__}"
    bin_path = cache_dir / "canontree"
    if bin_path.is_file() and os.access(bin_path, os.X_OK):
        return bin_path

    repo = os.environ.get("CANONTREE_REPO", "RoTorEx/canontree")
    asset = _asset_name()
    base = f"https://github.com/{repo}/releases/download/v{__version__}"
    tar_bytes = _fetch(f"{base}/{asset}")
    sums_text = _fetch(f"{base}/SHA256SUMS").decode("utf-8", "replace")

    expected = None
    for line in sums_text.splitlines():
        parts = line.strip().split()
        if len(parts) >= 2 and parts[1].lstrip("*").endswith(asset):
            expected = parts[0].lower()
            break
    if not expected:
        raise RuntimeError(f"Missing SHA-256 entry for {asset} in v{__version__} SHA256SUMS")

    actual = hashlib.sha256(tar_bytes).hexdigest().lower()
    if actual != expected:
        raise RuntimeError(f"SHA-256 mismatch for {asset}: expected {expected}, got {actual}")

    with tempfile.TemporaryDirectory(prefix="canontree-pypi-") as tmp:
        tmp_path = Path(tmp)
        tar_path = tmp_path / asset
        tar_path.write_bytes(tar_bytes)
        with tarfile.open(tar_path, "r:gz") as tf:
            member = tf.extractfile("canontree")
            if member is None:
                raise RuntimeError("Archive did not contain 'canontree' executable")
            raw_bin = member.read()
        cache_dir.mkdir(parents=True, exist_ok=True)
        staged = cache_dir / f".canontree.{os.getpid()}"
        staged.write_bytes(raw_bin)
        staged.chmod(0o755)
        staged.replace(bin_path)
    return bin_path


def main() -> int:
    try:
        binary = ensure_binary()
    except Exception as exc:  # noqa: BLE001
        print(f"canontree: {exc}", file=sys.stderr)
        return 1
    if os.name != "nt":
        os.execv(str(binary), [str(binary), *sys.argv[1:]])
    return subprocess.call([str(binary), *sys.argv[1:]])


if __name__ == "__main__":
    raise SystemExit(main())
