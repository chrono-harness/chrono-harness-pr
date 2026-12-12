#!/usr/bin/env bash
set -euo pipefail
platform=$1
destination=$2
case "$OSTYPE/$HOSTTYPE" in
    darwin*/arm64) native=darwin-arm64 ;;
    linux*/x86_64) native=linux-x86_64 ;;
    *) echo "$0: unsupported build host $OSTYPE/$HOSTTYPE" >&2; exit 1 ;;
esac
script=${BASH_SOURCE[0]}
case $script in
    */*) directory=${script%/*} ;;
    *) directory=. ;;
esac
exec "$directory/../.github/release/python/$native/build-release" "$0" crates/pr/Cargo.toml chrono-pr "$platform" "$destination"
