"""Offline CLI contract. Run with the absolute path of an installed chrono-pr.

historical.json preserves the #229 request tapes (also shared by #226) and
the independently compared normalized JSON receipt digests. The extra cases
exercise the transport and CLI methods absent from those historical tapes.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import zipfile


def exception_from(failure):
    kind = failure["exception"]
    if kind == "AssertionError":
        if isinstance(failure.get("tuple"), list):
            return AssertionError(tuple(failure["tuple"]))
        detail = failure["detail"]
        return AssertionError(tuple(detail) if failure.get("tuple") else detail)
    if kind == "OSError":
        number = failure["errno"]
        return OSError(number, os.strerror(number), failure["path"])
    if kind == "JSONDecodeError":
        try:
            json.loads(failure["document"])
        except ValueError as error:
            return error
    if kind == "KeyError":
        return KeyError(failure["key"])
    if kind == "ValueError":
        return ValueError("bad query field: %r" % failure["field"])
    return RuntimeError(str(failure))


def main():
    parser = argparse.ArgumentParser(prog=Path(sys.argv[0]).name, description=__doc__)
    parser.add_argument(
        "chrono_pr", type=Path, help="path to the independently installed executable"
    )
    mock = sys.argv[1:2] == ["--mock-gh"]
    if not mock:
        product = parser.parse_args().chrono_pr.resolve(strict=True)
    archive = Path(sys.argv[0]).resolve()
    fixture = archive.with_name("historical.json")
    assets = {
        ("Darwin", "arm64"): (
            "chrono-pr-macos-aarch64",
            "3bbd32078b550fa0b70b5b2c35f415cc9061c038f8db3c12bbab53741a4ac6f2",
        ),
        ("Linux", "x86_64"): (
            "chrono-pr-linux-x86_64",
            "922904543af3e7cc2f84be0e8f90623d015896751e126833bd24486ee90824bd",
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
        command = [verifier, "verify-contribution-queue"]
        receipt = Path(directory) / "exception.json"
        command.extend(["--mock-gh", receipt, *sys.argv[2:]] if mock else ["--python-errors", "--historical", fixture, product])
        result = subprocess.run(command, stderr=None if mock else subprocess.PIPE)
        if not mock and result.stderr:
            try:
                failure = json.loads(result.stderr)
            except (ValueError, UnicodeDecodeError):
                failure = None
            if isinstance(failure, dict) and "exception" in failure:
                error = exception_from(failure)
                if "case" in failure:
                    raise AssertionError(failure["case"]) from error
                raise error
            sys.stderr.buffer.write(result.stderr)
        if mock and receipt.exists():
            failure = json.loads(receipt.read_bytes())
            raise exception_from(failure)
        return result.returncode if result.returncode >= 0 else 128 - result.returncode


if __name__ == "__main__":
    sys.exit(main())
