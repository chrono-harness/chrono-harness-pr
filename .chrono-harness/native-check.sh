#!/usr/bin/env bash
set -euo pipefail
case ${BASH_VERSINFO[5]} in
  arm64-apple-darwin*|aarch64-apple-darwin*) platform=macos-aarch64 ;;
  x86_64-*-linux*) platform=linux-x86_64 ;;
  *) echo "$0: unsupported check host ${BASH_VERSINFO[5]}" >&2; exit 1 ;;
esac
case ${BASH_SOURCE[0]} in
  */*) directory=${BASH_SOURCE[0]%/*} ;;
  *) directory=. ;;
esac
exec "$directory/check/chrono-pr-development-check-$platform" native "$0" "${BASH_VERSINFO[0]}" "$@"
