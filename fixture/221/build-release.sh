#!/usr/bin/env bash
set -euo pipefail
platform=$1
destination=$2
case "${BASH_VERSINFO[5]}" in
    arm64-apple-darwin*|aarch64-apple-darwin*) native=darwin-arm64 ;;
    x86_64-*-linux*) native=linux-x86_64 ;;
    *) echo "$0: unsupported build host ${BASH_VERSINFO[5]}" >&2; exit 1 ;;
esac
script=${BASH_SOURCE[0]}
case $script in
    */*) directory=${script%/*} ;;
    *) directory=. ;;
esac
exec "$directory/../.github/release/python/$native/build-release" "$0" crates/pr/Cargo.toml chrono-pr "$platform" "$destination" "${BASH_VERSINFO[0]}"
