#!/bin/sh
set -eu

bad_target() {
    printf '%s\n' 'linked scratch requires a leased physical checkout' >&2
    exit 2
}
bad_producer() {
    printf '%s\n' 'cannot verify the selected native scratch producer' >&2
    exit 2
}

# Worktree runs this committed program from the coordinator under both leases.
[ "$#" = 1 ] && [ -n "${CHRONO_PROCESS_FDS-}" ] || bad_target
case $1 in /*) ;; *) bad_target ;; esac
root=$(pwd -P) || bad_target
[ "$1" != "$root" ] || bad_target
producer="$root/.chrono-harness/bin/chrono-host-bootstrap"
row=$(command grep '^chrono-host-bootstrap = ' .chrono-harness/state/tool-selection/versions.toml) || bad_producer
case $row in *'
'*) bad_producer ;; esac
version=${row#*\"}
version=${version%%\"*}
linux=${row#*sha256:}
linux=${linux%%\"*}
mac=${row##*sha256:}
mac=${mac%\"\]}
case $version in ''|*[!0-9A-Za-z.-]*) bad_producer ;; esac
case $linux$mac in *[!0-9a-f]*) bad_producer ;; esac
[ "${#linux}" = 64 ] && [ "${#mac}" = 64 ] &&
    [ "$row" = "chrono-host-bootstrap = [\"$version\", \"sha256:$linux\", \"sha256:$mac\"]" ] || bad_producer
platform=$(command uname -sm) || bad_producer
case $platform in
    'Darwin arm64')
        expected=$mac
        actual=$(command shasum -a 256 "$producer") || bad_producer ;;
    'Linux x86_64')
        expected=$linux
        actual=$(command sha256sum "$producer") || bad_producer ;;
    *) bad_producer ;;
esac
[ "${actual%% *}" = "$expected" ] || bad_producer

# The producer uses cwd for scratch and Git ownership. Never select a tool there.
cd -P "$1" && [ "$(pwd -P)" = "$1" ] || bad_target
command "$producer" native-scratch maintain 86400
