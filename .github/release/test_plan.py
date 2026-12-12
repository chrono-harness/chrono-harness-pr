"""Exercise chrono-pr's release configuration with the Rust command boundary mocked."""
from pathlib import Path
import platform
import sys
import unittest


class ReleasePlan(unittest.TestCase):
    def test_dev_check_selects_the_host_binary_preview(self):
        directory = Path(__file__).resolve().parent
        sys.path.insert(0, str(directory / "python" / (sys.platform + "-" + platform.machine())))
        import pr_release
        pr_release.verify(self, directory.parents[1])


if __name__ == "__main__":
    unittest.main()
