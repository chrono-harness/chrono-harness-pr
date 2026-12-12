#!/bin/sh
set -eu
launcher=$(command -p mktemp -d /tmp/pr-retention.XXXXXXXX)
trap 'rm -rf -- "$launcher"' EXIT
trap 'exit 1' HUP INT TERM
rustc --edition=2024 "$(dirname "$0")/setup_check_retention.rs" -o "$launcher/setup"
"$launcher/setup"
