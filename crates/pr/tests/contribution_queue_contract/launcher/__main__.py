"""Offline CLI contract. Run with the absolute path of an installed chrono-pr.

historical.json preserves the #229 request tapes (also shared by #226) and
the independently compared normalized JSON receipt digests. The extra cases
exercise the transport and CLI methods absent from those historical tapes.
"""

from functools import partial
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import sys
from tempfile import TemporaryDirectory


def load():
    # The zip importer cannot load extension modules directly. Check the
    # native member before giving it to the current interpreter's loader.
    members = {
        "darwin": ("launcher-macos-aarch64.abi3.so", "1d9ee49397c8b0adb24c21ef7d43d3f2cfb5c1bea2105a72b231a6a1080b8dbc"),
        "linux": ("launcher-linux-x86_64.abi3.so", "c9e321c234d0bba0a63bab2dce981041a18db42d6203e4f51417a496f8203c91"),
    }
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


main = load()
# Keep the public entry line for CPython traceback compatibility.

























































if __name__ == "__main__":
    sys.exit(main())
