"""Run the chrono-pr release plan command."""
import platform
import sys
from pathlib import Path


if __name__ == "__main__":
    directory = Path(__file__).parent
    sys.path.insert(0, str(directory / "python" / (sys.platform + "-" + platform.machine())))
    import pr_release
    raise SystemExit(pr_release.run(True, __file__, directory / "diagnostic-sources.json"))
