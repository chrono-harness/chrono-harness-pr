#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
case ${BASH_VERSINFO[5]} in
  arm64-apple-darwin*|aarch64-apple-darwin*) platform=macos-aarch64 ;;
  x86_64-*-linux*) platform=linux-x86_64 ;;
  *) echo "$0: unsupported check host ${BASH_VERSINFO[5]}" >&2; exit 1 ;;
esac
exec ".chrono-harness/check/chrono-pr-development-check-$platform" public "$0" "${BASH_VERSINFO[0]}" "$@"
