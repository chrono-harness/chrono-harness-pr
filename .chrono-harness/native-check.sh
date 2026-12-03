#!/usr/bin/env bash
set -euo pipefail
scratch=${CHRONO_NATIVE_SCRATCH:?expected the directory allocated by chrono-host-bootstrap}
export TMPDIR="$scratch"
if [ "$(uname -s)" = Linux ]; then
  cat > "$scratch/trace-cc" <<'LINKER'
#!/bin/sh
trace=$(mktemp "$TMPDIR/link-trace.XXXXXXXX")
printf '%s\n' "$@" > "$trace.argv"
/usr/bin/cc -Wl,--trace "$@" > "$trace"
status=$?
cat "$trace"
exit "$status"
LINKER
  chmod 700 "$scratch/trace-cc"
  export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C linker=$scratch/trace-cc"
fi
export RUSTC_LOG=rustc_codegen_ssa::back::link=info
if [[ $1 == --linux-process-group ]]; then
  export CARGO_TARGET_DIR="$scratch/cargo"
  cargo test --locked --features test-gh --manifest-path crates/pr/Cargo.toml --test lifecycle quiet_descendant 2>"$scratch/tests-link.log" || { status=$?; cat "$scratch/tests-link.log" >&2; exit "$status"; }
  : > "$scratch/product-link.log"
python3 - "$scratch/product-link.log" "$scratch/tests-link.log" <<'OBSERVE'
import hashlib
import json
from pathlib import Path
import os
import re
import shlex
import shutil
import subprocess
import sys

def command(*args):
    return subprocess.check_output(args, text=True).strip()

def observe(path):
    path = Path(path).absolute()
    if not path.is_file():
        print(json.dumps({"missing": str(path)}))
        return
    links = []
    resolved = Path(path.anchor)
    for part in path.parts[1:]:
        resolved = resolved / part
        while resolved.is_symlink():
            target = os.readlink(resolved)
            links.append([str(resolved), target])
            resolved = Path(os.path.normpath(resolved.parent / target))
    with path.open("rb") as f:
        digest = hashlib.sha256()
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    print(json.dumps({"path": str(path), "resolved": str(resolved),
                      "links": links, "length": path.stat().st_size, "sha256": digest.hexdigest()}))

paths = set()
sysroot = Path(command("rustc", "--print", "sysroot"))
sdk = Path(command("xcrun", "--show-sdk-path")) if sys.platform == "darwin" else None
system_libraries = set()
link_commands = 0
for log in sys.argv[1:]:
    for line in Path(log).read_text().splitlines():
        if "rustc_codegen_ssa::back::link " not in line or "-o" not in line:
            continue
        argv = shlex.split(line)
        link_commands += 1
        for index, arg in enumerate(argv):
            if arg.startswith(str(sysroot) + "/") and Path(arg).is_file():
                paths.add(arg)
            if arg.startswith("-l") and len(arg) > 2:
                system_libraries.add(arg[2:])
            if arg == "-isysroot":
                sdk = Path(argv[index + 1])
print(json.dumps({"link_commands": link_commands, "sysroot": str(sysroot),
                  "sdk": str(sdk), "libraries": sorted(system_libraries)}))
if sdk:
    for tool in ("cc", "clang", "ld", "ar"):
        paths.add(command("xcrun", "--find", tool))
else:
    trace_dir = Path(sys.argv[1]).parent
    traces = list(trace_dir.glob("link-trace.*"))
    print(json.dumps({"actual_link_driver_calls": sum(p.suffix == ".argv" for p in traces)}))
    for trace in traces:
        for line in trace.read_text().splitlines():
            path = Path(line.strip().split("(", 1)[0])
            if path.is_absolute() and path.is_file() and not str(path).startswith(str(Path(sys.argv[1]).parent) + "/"):
                paths.add(os.path.normpath(path))
    for name in ("cc", "ld", "as", "ar"):
        path = shutil.which(name)
        if path:
            paths.add(path)
    paths.add(command("/usr/bin/cc", "-print-prog-name=collect2"))
for tool in ("cargo", "rustc", "rustfmt"):
    paths.add(command("rustup", "which", tool))
for tool in ("git", "bash", "rustup", "cargo", "rustc", "mise", "cc", "ar", "verus", "chrono-host-bootstrap"):
    tool_path = shutil.which(tool)
    if tool_path:
        paths.add(tool_path)
paths.update(("/bin/bash","/usr/bin/git"))
for name in ('jq','python3'):
    command_path = shutil.which(name)
    if command_path:
        paths.add(command_path)
        paths.add(str(Path(command_path).resolve()))
print(json.dumps({'host_programs':{name:{'path':shutil.which(name),'resolved':str(Path(shutil.which(name)).resolve()),'version':command(name,'--version')} for name in ('jq','python3') if shutil.which(name)}}))
# The same absolute Git program identifies both macOS host policies.
print(json.dumps({"system_git_version": command("/usr/bin/git", "--version")}))
for name in sorted(system_libraries) if sdk else []:
    path = sdk / "usr/lib" / ("lib" + name + ".tbd")
    paths.add(str(path))
    if path.is_file():
        for install_name in re.findall(r"/usr/lib/system/lib[A-Za-z0-9_+.\-]+[.]dylib", path.read_text()):
            member = sdk / (install_name[1:-len(".dylib")] + ".tbd")
            paths.add(str(member))
verus = Path(shutil.which('verus')).resolve()
bundle = ['verus','rust_verify','z3','vstd.vir','libvstd.rlib','libverus_builtin.rlib']
bundle += ['libverus_builtin_macros','libverus_state_machines_macros']
suffix = '.dylib' if sdk else '.so'
bundle = [item + suffix if item.endswith('macros') else item for item in bundle]
paths.update(str(verus.parent / item) for item in bundle)
paths.update(str(path) for path in (sysroot / 'lib').glob('librustc_driver-*'))
print(json.dumps({'verus_dir':str(verus.parent),'versions':{tool:command(tool,'--version') for tool in ('/bin/bash','cargo','rustc','rustfmt','rustup','verus')}}))
for path in sorted(paths):
    observe(path)
OBSERVE

  exit 0
fi
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .github/release -p test_plan.py
export TMPDIR="$scratch"
export CARGO_TARGET_DIR="$scratch/cargo"
# Only this product may come from a local path. Check the resolved graph used
# by the binary and its test fixture, then run Cargo offline from that point.
cargo metadata --locked --all-features --manifest-path crates/pr/Cargo.toml --format-version 1 > "$scratch/dependencies.json"
jq -e --arg product "$(pwd -P)/crates/pr/Cargo.toml" '
  all(.packages[];
    if .source == null then .manifest_path == $product
    elif (.source | startswith("registry+")) then true
    elif (.source | startswith("git+")) then
      (.source | test("github\\.com[:/]((chrono-harness/)|(ChronoAIProject/chrono-harness([./?#]|$)))"; "i") | not)
    else false end)
' "$scratch/dependencies.json" >/dev/null || { echo 'unexpected source in the product or test dependency graph' >&2; exit 1; }
export CARGO_NET_OFFLINE=true
cargo fmt --check --manifest-path crates/pr/Cargo.toml
product=crates/pr/Cargo.toml
cargo build --locked --message-format=json-render-diagnostics --manifest-path "$product" > "$scratch/build.jsonl" 2>"$scratch/product-link.log" || { status=$?; cat "$scratch/product-link.log" >&2; exit "$status"; }
cargo test --locked --features test-gh --manifest-path crates/pr/Cargo.toml -- --test-threads=2 2>"$scratch/tests-link.log" || { status=$?; cat "$scratch/tests-link.log" >&2; exit "$status"; }
python3 - "$scratch/product-link.log" "$scratch/tests-link.log" <<'OBSERVE'
import hashlib
import json
from pathlib import Path
import os
import re
import shlex
import shutil
import subprocess
import sys

def command(*args):
    return subprocess.check_output(args, text=True).strip()

def observe(path):
    path = Path(path).absolute()
    if not path.is_file():
        print(json.dumps({"missing": str(path)}))
        return
    links = []
    resolved = Path(path.anchor)
    for part in path.parts[1:]:
        resolved = resolved / part
        while resolved.is_symlink():
            target = os.readlink(resolved)
            links.append([str(resolved), target])
            resolved = Path(os.path.normpath(resolved.parent / target))
    with path.open("rb") as f:
        digest = hashlib.sha256()
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    print(json.dumps({"path": str(path), "resolved": str(resolved),
                      "links": links, "length": path.stat().st_size, "sha256": digest.hexdigest()}))

paths = set()
sysroot = Path(command("rustc", "--print", "sysroot"))
sdk = Path(command("xcrun", "--show-sdk-path")) if sys.platform == "darwin" else None
system_libraries = set()
link_commands = 0
for log in sys.argv[1:]:
    for line in Path(log).read_text().splitlines():
        if "rustc_codegen_ssa::back::link " not in line or "-o" not in line:
            continue
        argv = shlex.split(line)
        link_commands += 1
        for index, arg in enumerate(argv):
            if arg.startswith(str(sysroot) + "/") and Path(arg).is_file():
                paths.add(arg)
            if arg.startswith("-l") and len(arg) > 2:
                system_libraries.add(arg[2:])
            if arg == "-isysroot":
                sdk = Path(argv[index + 1])
print(json.dumps({"link_commands": link_commands, "sysroot": str(sysroot),
                  "sdk": str(sdk), "libraries": sorted(system_libraries)}))
if sdk:
    for tool in ("cc", "clang", "ld", "ar"):
        paths.add(command("xcrun", "--find", tool))
else:
    trace_dir = Path(sys.argv[1]).parent
    traces = list(trace_dir.glob("link-trace.*"))
    print(json.dumps({"actual_link_driver_calls": sum(p.suffix == ".argv" for p in traces)}))
    for trace in traces:
        for line in trace.read_text().splitlines():
            path = Path(line.strip().split("(", 1)[0])
            if path.is_absolute() and path.is_file() and not str(path).startswith(str(Path(sys.argv[1]).parent) + "/"):
                paths.add(os.path.normpath(path))
    for name in ("cc", "ld", "as", "ar"):
        path = shutil.which(name)
        if path:
            paths.add(path)
    paths.add(command("/usr/bin/cc", "-print-prog-name=collect2"))
for tool in ("cargo", "rustc", "rustfmt"):
    paths.add(command("rustup", "which", tool))
for tool in ("git", "bash", "rustup", "cargo", "rustc", "mise", "cc", "ar", "verus", "chrono-host-bootstrap"):
    tool_path = shutil.which(tool)
    if tool_path:
        paths.add(tool_path)
paths.update(("/bin/bash","/usr/bin/git"))
for name in ('jq','python3'):
    command_path = shutil.which(name)
    if command_path:
        paths.add(command_path)
        paths.add(str(Path(command_path).resolve()))
print(json.dumps({'host_programs':{name:{'path':shutil.which(name),'resolved':str(Path(shutil.which(name)).resolve()),'version':command(name,'--version')} for name in ('jq','python3') if shutil.which(name)}}))
# The same absolute Git program identifies both macOS host policies.
print(json.dumps({"system_git_version": command("/usr/bin/git", "--version")}))
for name in sorted(system_libraries) if sdk else []:
    path = sdk / "usr/lib" / ("lib" + name + ".tbd")
    paths.add(str(path))
    if path.is_file():
        for install_name in re.findall(r"/usr/lib/system/lib[A-Za-z0-9_+.\-]+[.]dylib", path.read_text()):
            member = sdk / (install_name[1:-len(".dylib")] + ".tbd")
            paths.add(str(member))
verus = Path(shutil.which('verus')).resolve()
bundle = ['verus','rust_verify','z3','vstd.vir','libvstd.rlib','libverus_builtin.rlib']
bundle += ['libverus_builtin_macros','libverus_state_machines_macros']
suffix = '.dylib' if sdk else '.so'
bundle = [item + suffix if item.endswith('macros') else item for item in bundle]
paths.update(str(verus.parent / item) for item in bundle)
paths.update(str(path) for path in (sysroot / 'lib').glob('librustc_driver-*'))
print(json.dumps({'verus_dir':str(verus.parent),'versions':{tool:command(tool,'--version') for tool in ('/bin/bash','cargo','rustc','rustfmt','rustup','verus')}}))
for path in sorted(paths):
    observe(path)
OBSERVE


coverage_failure() {
  echo "E_VERUS_COVERAGE: $*" >&2
  exit 1
}

# Read the exact library selected by Cargo in the build of the tested executable.
stem=$(chrono-host-bootstrap select-native-cargo-library "$(pwd -P)/$product" "$scratch/build.jsonl") ||
  coverage_failure "native library was not identified"
chrono-host-bootstrap check-compiler-sources native "$stem" \
  src/verified_snapshot.rs src/snapshot.rs src/notification.rs src/subscription.rs src/run_watch.rs src/reminders.rs src/lib.rs || coverage_failure "native library differs from required sources"
