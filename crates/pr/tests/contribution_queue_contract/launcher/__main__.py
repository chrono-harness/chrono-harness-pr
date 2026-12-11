"""Offline CLI contract. Run with the absolute path of an installed chrono-pr.

historical.json preserves the #229 request tapes (also shared by #226) and
the independently compared normalized JSON receipt digests. The extra cases
exercise the transport and CLI methods absent from those historical tapes.
"""

import argparse
import hashlib
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import zipfile


def main():
    parser = argparse.ArgumentParser(prog=Path(sys.argv[0]).name, description=__doc__)
    parser.add_argument(
        "chrono_pr", type=Path, help="path to the independently installed executable"
    )
    product = parser.parse_args().chrono_pr.resolve(strict=True)
    archive = Path(sys.argv[0]).resolve()
    fixture = archive.with_name("historical.json")
    assets = {
        ("Darwin", "arm64"): (
            "chrono-pr-macos-aarch64",
            "64fcd58a3a8e5764d2f845ed949fc75ca2bbeca557b61bfe47ace7cead16d6c9",
        ),
        ("Linux", "x86_64"): (
            "chrono-pr-linux-x86_64",
            "f88585e2cdd361e40faf6ace2c3e774b0e9e08ea608e4f7f42d3714e4fddcdcb",
        ),
    }
    recipe = assets.get((platform.system(), platform.machine()))
    if recipe is None:
        parser.exit(1, "no offline verifier for this platform\n")
    asset, checksum = recipe
    with zipfile.ZipFile(archive) as bundle:
        payload = bundle.read(asset)
    if hashlib.sha256(payload).hexdigest() != checksum:
        parser.exit(1, f"invalid offline verifier checksum for {asset}\n")
    with tempfile.TemporaryDirectory(prefix="chrono-pr-verifier-") as directory:
        verifier = Path(directory) / "chrono-pr"
        verifier.write_bytes(payload)
        verifier.chmod(0o700)
        command = [verifier, "verify-contribution-queue", "--historical", fixture, product]
        result = subprocess.run(command)
        return result.returncode if result.returncode >= 0 else 128 - result.returncode


if __name__ == "__main__":
    sys.exit(main())
