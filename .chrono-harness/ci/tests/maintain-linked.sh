#!/bin/sh
set -eu

# Run the actual adapter in a subshell with no real external commands.
exercise() (
    scenario=$1
    coordinator='/project with spaces'
    linked='/task with spaces/*'
    linux=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    mac=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
    CHRONO_PROCESS_FDS=202,203
    export CHRONO_PROCESS_FDS
    here=$coordinator
    set -- "$linked"
    case $scenario in
        no_lock) unset CHRONO_PROCESS_FDS ;;
        no_path) set -- ;;
        relative) set -- relative ;;
        extra) set -- "$linked" another ;;
        self) set -- "$coordinator" ;;
    esac
    pwd() {
        [ "$#" = 1 ] && [ "$1" = -P ] || exit 90
        printf '%s\n' "$here"
    }
    cd() {
        [ "$#" = 2 ] && [ "$1" = -P ] && [ "$2" = "$linked" ] || exit 91
        if [ "$scenario" = gone ]; then return 1; fi
        here=$linked
        if [ "$scenario" = alias ]; then here=/replacement; fi
    }
    command() {
        if IFS= read -r input || [ -n "$input" ]; then exit 101; fi
        case $1 in
            grep)
                [ "$here" = "$coordinator" ] && [ "$#" = 3 ] &&
                    [ "$2" = '^chrono-host-bootstrap = ' ] &&
                    [ "$3" = .chrono-harness/state/tool-selection/versions.toml ] || exit 92
                row="chrono-host-bootstrap = [\"0.2.2\", \"sha256:$linux\", \"sha256:$mac\"]"
                case $scenario in
                    no_receipt) return 1 ;;
                    duplicate) printf '%s\n' "$row" ;;
                    malformed) printf '%s\n' 'chrono-host-bootstrap = []'; return ;;
                esac
                printf '%s\n' "$row" ;;
            uname)
                [ "$#" = 2 ] && [ "$2" = -sm ] || exit 93
                case $scenario in
                    linux) printf '%s\n' 'Linux x86_64' ;;
                    unsupported) printf '%s\n' 'Linux aarch64' ;;
                    *) printf '%s\n' 'Darwin arm64' ;;
                esac ;;
            shasum|sha256sum)
                [ "$here" = "$coordinator" ] || exit 94
                if [ "$scenario" = linux ]; then
                    [ "$1" = sha256sum ] || exit 95
                    sum=$linux
                else
                    [ "$#" = 4 ] && [ "$1 $2 $3" = 'shasum -a 256' ] || exit 96
                    shift 2
                    sum=$mac
                fi
                [ "$#" = 2 ] && [ "$2" = "$coordinator/.chrono-harness/bin/chrono-host-bootstrap" ] || exit 97
                case $scenario in
                    missing) return 1 ;;
                    replacement) sum=$linux ;;
                esac
                printf '%s  %s\n' "$sum" "$2" ;;
            "$coordinator/.chrono-harness/bin/chrono-host-bootstrap")
                [ "$#" = 4 ] && [ "$2 $3 $4" = 'native-scratch maintain 86400' ] &&
                    [ "$here" = "$linked" ] && [ "$CHRONO_PROCESS_FDS" = '202,203' ] || exit 98
                case $scenario in
                    linux|success) printf '%s\n' 'removed 1' ;;
                    retained) printf '%s\n' 'removed 0' ;;
                    failed) printf '%s\n' 'producer failed' >&2; return 17 ;;
                    *) exit 99 ;;
                esac ;;
            *) exit 100 ;;
        esac
    }
    . ./.chrono-harness/maintain-linked.sh
)

check() {
    actual=$(
        {
            status=0
            error=$(exercise "$1" </dev/null 2>&1 >&3) || status=$?
            printf '|%s|%s' "$status" "$error"
        } 3>&1
    )
    if [ "$2" = 0 ]; then
        expected="$3
|0|"
    else
        expected="|$2|$3"
    fi
    if [ "$actual" != "$expected" ]; then
        printf '%s expected "%s", got "%s"\n' "$1" "$expected" "$actual" >&2
        exit 1
    fi
}

check success 0 'removed 1'
check linux 0 'removed 1'
check retained 0 'removed 0'
check failed 17 'producer failed'
for invalid in no_lock no_path relative extra self gone alias; do
    check "$invalid" 2 'linked scratch requires a leased physical checkout'
done
for invalid in unsupported no_receipt duplicate malformed missing replacement; do
    check "$invalid" 2 'cannot verify the selected native scratch producer'
done
