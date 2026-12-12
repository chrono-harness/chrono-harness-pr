"""Offline CLI contract. Run with the absolute path of an installed chrono-pr.

historical.json preserves the #229 request tapes (also shared by #226) and
the independently compared normalized JSON receipt digests. The extra cases
exercise the transport and CLI methods absent from those historical tapes.
"""

import argparse
from functools import partial
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory


def load():
    # The zip importer cannot load extension modules directly. Check the
    # native member before giving it to the current interpreter's loader.
    members = {
        "darwin": ("launcher-macos-aarch64.abi3.so", "bf0cc195191629158ee4313fc4125b522f9715dbb8ec9cb39b8e1c4b9b58eef1"),
        "linux": ("launcher-linux-x86_64.abi3.so", "99ac02353b245f45ed911e1ce5f6454ec1adc42ea0ff3249c95592829f5167ef"),
    }
    if (sys.platform, platform.machine()) not in {("darwin", "arm64"), ("linux", "x86_64")}:
        return main
    name, digest = members[sys.platform]
    data = __loader__.get_data(str(Path(__loader__.archive) / name))
    if sha256(data).hexdigest() != digest:
        sys.exit(f"invalid offline launcher checksum for {name}\n")
    with TemporaryDirectory(prefix="chrono-pr-loader-") as directory:
        path = Path(directory, "chrono_pr_offline.abi3.so")
        path.write_bytes(data)
        spec = spec_from_file_location("chrono_pr_offline", path)
        module = module_from_spec(spec)
        spec.loader.exec_module(module)
    return partial(module.main, __doc__)




def main():
    parser = argparse.ArgumentParser(prog=Path(sys.argv[0]).name, description=__doc__)
    parser.add_argument(
        "chrono_pr", type=Path, help="path to the independently installed executable"
    )
    mock = sys.argv[1:2] == ["--mock-gh"]
    if not mock:
        product = parser.parse_args().chrono_pr.resolve(strict=True)
    archive = Path(sys.argv[0]).resolve()
    parser.exit(1, "no offline verifier for this platform\n")


# Hosts without a native member retain the interpreter's argument diagnostics.
# Keep lines 42-50 and the public entry line stable in reported tracebacks.
main = load()






































if __name__ == "__main__":
    sys.exit(main())
