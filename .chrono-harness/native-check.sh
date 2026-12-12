#!/usr/bin/env bash
set -euo pipefail
# Cargo uses this checkout's rust-toolchain.toml for both native jobs.
unset RUSTUP_TOOLCHAIN
scratch=${CHRONO_NATIVE_SCRATCH:?expected the directory allocated by chrono-host-bootstrap}
# Execute the two public source files from a fresh consumer directory.
check_portable_contract() {
  local suite="$PWD/crates/pr/tests/contribution_queue_contract"
  local offline="$scratch/offline-contract"
  mkdir "$offline"
  cp "$suite/contract.py" "$suite/historical.json" "$offline/"
  (cd "$scratch" && python3 -I -B "$offline/contract.py" "$CARGO_TARGET_DIR/debug/chrono-pr")
  (
    cd "$offline"
    printf '[]\n' > tape.json
    local status=0
    python3 -I -B contract.py --mock-gh unrecorded </dev/null > response.out 2> response.err || status=$?
    [[ $status == 1 && ! -s response.out && ! -e delivered.jsonl ]]
    [[ $(tail -n 1 response.err) == "AssertionError: ('unexpected request', ['unrecorded'])" ]]
    [[ $(cat calls.jsonl) == '{"args": ["unrecorded"], "stdin": ""}' ]]
  )
}
if [[ $1 == --linux-process-group ]]; then
  export CARGO_TARGET_DIR="$scratch/cargo"
  cargo test --locked --features test-gh --manifest-path crates/pr/Cargo.toml --test lifecycle quiet_descendant
  check_portable_contract
  exit 0
fi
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
cargo build --locked --message-format=json-render-diagnostics --manifest-path "$product" > "$scratch/build.jsonl"
"$CARGO_TARGET_DIR/debug/chrono-pr" verify-contribution-queue "$CARGO_TARGET_DIR/debug/chrono-pr"
check_portable_contract
cargo test --locked --features test-gh --manifest-path crates/pr/Cargo.toml -- --test-threads=2

coverage_failure() {
  echo "E_VERUS_COVERAGE: $*" >&2
  exit 1
}

# Read the exact library selected by Cargo in the build of the tested executable.
stem=$(chrono-host-bootstrap select-native-cargo-library "$(pwd -P)/$product" "$scratch/build.jsonl") ||
  coverage_failure "native library was not identified"
chrono-host-bootstrap check-compiler-sources native "$stem" \
  src/offline_contract.rs src/contribution_queue.rs src/contribution_queue/evidence.rs src/contribution_queue/transport.rs \
  src/verified_snapshot.rs src/snapshot.rs src/notification.rs src/run_watch.rs src/reminders.rs src/lib.rs || coverage_failure "native library differs from required sources"
