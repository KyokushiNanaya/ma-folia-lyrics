#!/bin/sh
# Starts ma-folia-lyrics in an existing desktop session. The installer copies this beside the binary.

set -u

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
config=${FOLIA_CONFIG:-${XDG_CONFIG_HOME:-$HOME/.config}/folia/config.toml}
state=${XDG_STATE_HOME:-$HOME/.local/state}/folia
log=$state/autostart.log
# Redirect before anything can fail so unattended starts leave a useful trace.
if ! mkdir -p "$state" 2>/dev/null || ! : >>"$log" 2>/dev/null; then
    log=${TMPDIR:-/tmp}/ma-folia-lyrics-$(id -u).log
    : >>"$log" || exit 1
fi
exec >>"$log" 2>&1
printf '\n[%s] launcher invoked by %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$(id -un)"

if [ -n "${MA_FOLIA_HOME:-}" ]; then
    app_home=$MA_FOLIA_HOME
elif [ -f "$script_dir/folia" ]; then
    app_home=$script_dir
elif [ -f "$script_dir/../folia" ]; then
    app_home=$(CDPATH= cd -- "$script_dir/.." && pwd)
elif [ -f "$HOME/.local/share/folia/folia" ]; then
    app_home=$HOME/.local/share/folia
else
    printf '%s\n' "error: cannot find the folia executable; run packaging/install-autostart.sh first"
    exit 127
fi

runtime=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
if [ -d "$runtime" ]; then
    XDG_RUNTIME_DIR=$runtime
    export XDG_RUNTIME_DIR
fi

# A desktop login starts only one lyric display. The lock also covers delayed starts at one login.
if command -v flock >/dev/null 2>&1; then
    lock=${XDG_RUNTIME_DIR:-/tmp}/ma-folia-lyrics-$(id -u).lock
    exec 9>"$lock"
    if ! flock -n 9; then
        exit 0
    fi
fi

printf '[%s] starting ma-folia-lyrics from %s\n' "$(date '+%H:%M:%S')" "$app_home"

# Recover the graphical environment when this is run from a manual SSH command instead of the desktop.
if [ -n "${WAYLAND_DISPLAY:-}" ]; then
    case $WAYLAND_DISPLAY in
        /*) wayland_socket=$WAYLAND_DISPLAY ;;
        *) wayland_socket=${XDG_RUNTIME_DIR:-}/$WAYLAND_DISPLAY ;;
    esac
    if [ ! -S "$wayland_socket" ]; then
        unset WAYLAND_DISPLAY
    fi
fi
if [ -z "${WAYLAND_DISPLAY:-}" ] && [ -n "${XDG_RUNTIME_DIR:-}" ]; then
    for socket in "$XDG_RUNTIME_DIR"/wayland-*; do
        if [ -S "$socket" ]; then
            WAYLAND_DISPLAY=${socket##*/}
            export WAYLAND_DISPLAY
            break
        fi
    done
fi
if [ -z "${DISPLAY:-}" ]; then
    for socket in /tmp/.X11-unix/X*; do
        if [ -S "$socket" ]; then
            DISPLAY=":${socket##*/X}"
            export DISPLAY
            break
        fi
    done
fi
if [ -n "${DISPLAY:-}" ] && [ -z "${XAUTHORITY:-}" ] && [ -f "$HOME/.Xauthority" ]; then
    XAUTHORITY=$HOME/.Xauthority
    export XAUTHORITY
fi

app=$app_home/folia
if [ ! -x "$app" ]; then
    printf '%s\n' "$app is not executable; trying to restore its execute permission"
    chmod u+x "$app" 2>/dev/null || true
    if [ ! -x "$app" ]; then
        printf '%s\n' "error: cannot execute $app; reinstall it with packaging/install-autostart.sh"
        exit 126
    fi
fi
if [ ! -r "$config" ]; then
    printf '%s\n' "error: cannot read $config; edit it and check the token file before starting"
    exit 78
fi
cd "$app_home" || exit 1

printf 'app=%s config=%s DISPLAY=%s WAYLAND_DISPLAY=%s\n' \
    "$app" "$config" "${DISPLAY:-}" "${WAYLAND_DISPLAY:-}"

disable_x11_blanking() {
    command -v xset >/dev/null 2>&1 || return 1
    xset s off >/dev/null 2>&1 || return 1
    xset s noblank >/dev/null 2>&1 || return 1
    xset -dpms >/dev/null 2>&1 || return 1
}

keeper=
cleanup() {
    if [ -n "$keeper" ]; then
        kill "$keeper" 2>/dev/null || true
    fi
}
trap cleanup EXIT

if [ -n "${DISPLAY:-}" ] && disable_x11_blanking; then
    printf '%s\n' 'X11 screen blanking and DPMS disabled for this session'
    # Some desktop panels apply their power settings after login; keep them disabled while the display runs.
    (
        while kill -0 "$$" 2>/dev/null; do
            sleep 30
            disable_x11_blanking >/dev/null 2>&1 || true
        done
    ) &
    keeper=$!
elif [ -n "${WAYLAND_DISPLAY:-}" ]; then
    printf '%s\n' 'Wayland session: disable screen blanking in the desktop settings; xset cannot control it'
else
    printf '%s\n' 'error: no graphical display is available (DISPLAY and WAYLAND_DISPLAY are unset)'
    exit 1
fi

"$app" --config "$config"
status=$?
printf '[%s] ma-folia-lyrics exited with status %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$status"
exit "$status"
