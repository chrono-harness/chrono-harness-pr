"""Update an existing fixed mise pin using one exact public GitHub release."""
import argparse
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
import tomllib
from copy import deepcopy
from pathlib import Path


PLATFORMS = {"linux-x64": "linux-x86_64", "macos-arm64": "macos-aarch64"}
CORE = r"(?:0|[1-9][0-9]*)"
VERSION = re.compile(rf"({CORE}\.{CORE}\.{CORE})(?:-([A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*))?")


def version_key(version):
    match = VERSION.fullmatch(version)
    if match is None:
        raise ValueError(f"invalid release version {version!r}")
    core, preview = match.groups()
    identifiers = preview.split(".") if preview else []
    if any(part.isdecimal() and len(part) > 1 and part[0] == "0" for part in identifiers):
        raise ValueError(f"invalid numeric prerelease identifier in {version!r}")
    ordered = tuple((0, int(part)) if part.isdecimal() else (1, part) for part in identifiers)
    return tuple(map(int, core.split("."))), preview is None, ordered


def installed_pin(config, binary):
    tool = config.get("tools", {}).get("http:" + binary)
    if not isinstance(tool, dict) or tool.get("bin") != binary or not isinstance(tool.get("version"), str):
        raise ValueError(f"missing fixed pin for {binary}")
    platforms = tool.get("platforms")
    if not isinstance(platforms, dict) or platforms.keys() != PLATFORMS.keys():
        raise ValueError(f"{binary} requires Linux x86_64 and macOS arm64 pins")
    return tool


def registered_assets(tool, repository, binary):
    tag = "v" + tool["version"]
    for platform, suffix in PLATFORMS.items():
        row = tool["platforms"][platform]
        url = f"https://github.com/{repository}/releases/download/{tag}/{binary}-{suffix}"
        if not isinstance(row, dict) or row.get("url") != url:
            raise ValueError(f"{platform} pin does not match the registered upstream release for {binary}")
        digest = row.get("checksum")
        if not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest):
            raise ValueError(f"missing valid {platform} SHA-256 digest for {binary}")


def resolve_release(repository, binary, tag, channel, release):
    if release.get("html_url") != f"https://github.com/{repository}/releases/tag/{tag}":
        raise ValueError("release URL does not match the registered repository and exact tag")
    if release.get("prerelease") is not (channel == "preview"):
        raise ValueError(f"release does not match the {channel} channel")
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "release.json"
        page.write_text(json.dumps([release]), encoding="utf-8")
        args = ["chrono-host-release", "resolve-install-v1", "--mise-tool",
                binary, repository, tag, *(f"{binary}-{suffix}" for suffix in PLATFORMS.values()), str(page)]
        output = subprocess.run(args, capture_output=True, text=True, check=True, timeout=30).stdout
    candidate = installed_pin(tomllib.loads(output), binary)
    if candidate["version"] != tag[1:]:
        raise ValueError("release resolver selected a different tag")
    registered_assets(candidate, repository, binary)
    return candidate


def replace_section(text, name, changes):
    header = re.escape(f"[{name}]")
    section = rf"(^[ \t]*{header}[ \t]*(?:#[^\r\n]*)?\r?\n)(.*?)(?=^[ \t]*\[|\Z)"

    def replace(match):
        contents = match[2]
        for key, values in changes.items():
            pattern = rf"(^[ \t]*{re.escape(key)}[ \t]*=[ \t]*)([^\r\n]*)"

            def replace_values(assignment):
                value = assignment[2]
                for old, new in values:
                    old_string, new_string = json.dumps(old), json.dumps(new)
                    if value.count(old_string) != 1:
                        raise ValueError(f"cannot find the fixed value of {name}.{key}")
                    value = value.replace(old_string, new_string, 1)
                return assignment[1] + value

            contents, count = re.subn(pattern, replace_values, contents, flags=re.MULTILINE)
            if count != 1:
                raise ValueError(f"expected one fixed assignment for {name}.{key}")
        return match[1] + contents

    updated, count = re.subn(section, replace, text, flags=re.MULTILINE | re.DOTALL)
    if count != 1:
        raise ValueError(f"expected one fixed table for {name}")
    return updated


def update(original, repository, binary, tag, channel, release):
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9-]*/[A-Za-z0-9_.-]+", repository):
        raise ValueError("invalid upstream repository")
    if not re.fullmatch(r"chrono-[a-z0-9]+(?:-[a-z0-9]+)*", binary):
        raise ValueError("invalid component command")
    if not tag.startswith("v"):
        raise ValueError("expected an exact v-prefixed release tag")
    new_key = version_key(tag[1:])
    if channel not in ("stable", "preview") or new_key[1] != (channel == "stable"):
        raise ValueError(f"release tag {tag} does not match the {channel} channel")

    config = tomllib.loads(original)
    current = installed_pin(config, binary)
    registered_assets(current, repository, binary)
    current_key = version_key(current["version"])
    if current_key > new_key:
        return "stale", original

    candidate = resolve_release(repository, binary, tag, channel, release)
    fields = ("url", "checksum")
    changes = {
        platform: [(current["platforms"][platform][field], candidate["platforms"][platform][field])
                   for field in fields]
        for platform in PLATFORMS
    }
    if current_key == new_key:
        if any(old != new for values in changes.values() for old, new in values):
            raise ValueError(f"{binary} already pins {tag} with different release assets")
        return "current", original

    name = f'tools."http:{binary}"'
    updated = replace_section(original, name, {"version": [(current["version"], candidate["version"])]})
    updated = replace_section(updated, name + ".platforms", changes)

    expected = deepcopy(config)
    expected_tool = installed_pin(expected, binary)
    expected_tool["version"] = candidate["version"]
    for platform in PLATFORMS:
        for field in fields:
            expected_tool["platforms"][platform][field] = candidate["platforms"][platform][field]
    if tomllib.loads(updated) != expected:
        raise ValueError("updated pin changed data outside the selected release values")
    return "changed", updated


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pin", type=Path, help="tracked fixed recipe in an isolated checkout")
    parser.add_argument("repository", help="registered upstream repository (owner/name)")
    parser.add_argument("binary", help="registered component command")
    parser.add_argument("tag", help="exact publicly released v-tag")
    parser.add_argument("channel", choices=("stable", "preview"))
    parser.add_argument("release", type=Path, help="unmodified GitHub release API object for the exact tag")
    args = parser.parse_args()
    try:
        metadata = args.pin.lstat()
        if not stat.S_ISREG(metadata.st_mode):
            raise ValueError("expected a regular tracked pin file")
        original = args.pin.read_bytes()
        release = json.loads(args.release.read_bytes())
        if not isinstance(release, dict):
            raise ValueError("expected the GitHub release API object")
        status, result = update(original.decode("utf-8"), args.repository,
                                args.binary, args.tag, args.channel, release)
        if status == "changed":
            with tempfile.TemporaryDirectory(dir=args.pin.parent) as directory:
                replacement = Path(directory) / args.pin.name
                replacement.write_bytes(result.encode("utf-8"))
                replacement.chmod(stat.S_IMODE(metadata.st_mode))
                if args.pin.read_bytes() != original:
                    raise ValueError("pin changed while resolving the release")
                os.replace(replacement, args.pin)
        print(status)
        return 0
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        if isinstance(error, subprocess.CalledProcessError):
            error = (error.stderr or str(error)).strip()
        print(error, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
