#!/usr/bin/env bash
# Linux only. Requires private fixtures, a desktop build and the real native bridge.
# Restrict captures to the window controls. Never print saves, game pixels or paths.
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
bin=${POKEBRUTE_BIN:-target/native-preview/brutemon}
if [[ -z ${POKEBRUTE_BIN:-} && ! -e $bin ]]; then
    bin=target/native-preview/pokebrute
fi
bridge=${POKEBRUTE_BACKEND:-build/native/libpokebrute_runtime.so}

fail() { echo "Failed: $*" >&2; exit 1; }
for tool in python3 sway swaymsg grim wtype tesseract timeout sha256sum; do
    command -v "$tool" >/dev/null || fail "missing $tool"
done
[[ -x "$bin" && -f "$bridge" ]] || fail "build the desktop and native bridge first"
work=$(mktemp -d)
cleanup() {
    if [[ -n ${app_pid:-} ]]; then
        kill "$app_pid" 2>/dev/null || true
        wait "$app_pid" 2>/dev/null || true
    fi
    if [[ -n ${sway_pid:-} ]]; then
        kill "$sway_pid" 2>/dev/null || true
        wait "$sway_pid" 2>/dev/null || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

# Neither compositor IPC nor keyboard input may reach an existing desktop.
unset DISPLAY SWAYSOCK WAYLAND_DISPLAY WAYLAND_SOCKET POKEBRUTE_SESSIONS
export HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data"
export XDG_RUNTIME_DIR="$work/runtime" XDG_SESSION_TYPE=wayland SLINT_BACKEND=winit-software
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR"
printf '%s\n' 'output * mode 1280x840' 'default_border none' >"$work/sway.conf"
WLR_BACKENDS=headless WLR_RENDERER=pixman sway -c "$work/sway.conf" >/dev/null 2>&1 &
sway_pid=$!
export WAYLAND_DISPLAY=wayland-1 SWAYSOCK="$XDG_RUNTIME_DIR/sway-ipc.$UID.$sway_pid.sock"
for ((i = 0; i < 100; i++)); do
    [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" && -S "$SWAYSOCK" ]] && break
    sleep 0.1
done
[[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" && -S "$SWAYSOCK" ]] || fail "headless sway startup"

export OMP_THREAD_LIMIT=1
expect_label() {
    local expected=$1 crop=$2 i
    for ((i = 0; i < 15; i++)); do
        kill -0 "$app_pid" 2>/dev/null || fail "$game desktop exited"
        if timeout 3 grim -g "$crop" -s 3 - 2>/dev/null |
            timeout 3 tesseract stdin stdout --psm 7 2>/dev/null |
            grep -iw "$expected" >/dev/null; then
            return
        fi
        sleep 0.2
    done
    fail "$game desktop did not show $expected"
}

# The game has focus at launch and after each toggle. Space there would send Select.
toggle_pause() {
    # Only the Game Boy sessions have an enabled Hand over button before Pause.
    local tabs=(-k Tab)
    if [[ $rom != *.gba ]]; then
        tabs+=(-s 100 -k Tab)
    fi
    timeout 5 wtype -s 150 "${tabs[@]}" -s 80 -k space -s 150
}

for rom in red.gb blue.gb yellow.gb crystal.gbc leafgreen.gba emerald.gba; do
    game=${rom%.*}
    dir=".local/fixtures/$game"
    save="$dir/progress.sav"
    [[ -f "$dir/$rom" && -f "$save" ]] || fail "missing $game fixtures"
    sha256sum "$dir/$rom" "$save" >"$work/checksums"
    session=$(timeout 30 "$bin" prepare --rom "$dir/$rom" --save "$save" \
        --sessions "$work/sessions" 2>/dev/null) || fail "$game prepare"
    [[ "$session" == "$work/sessions/"* && -d "$session" ]] || fail "$game session location"
    timeout 30 "$bin" inspect --rom "$dir/$rom" --save "$save" >/dev/null 2>&1 || fail "$game inspect"
    timeout 90 "$bin" smoke --session "$session" --backend "$bridge" >/dev/null 2>&1 || fail "$game smoke"
    timeout -k 5 60 "$bin" play --session "$session" --backend "$bridge" >/dev/null 2>&1 &
    app_pid=$!
    expect_label Pause '957,20 86x34'
    toggle_pause
    expect_label Resume '957,20 86x34'
    toggle_pause
    expect_label Pause '957,20 86x34'
    swaymsg kill >/dev/null
    wait "$app_pid" || fail "$game desktop close"
    app_pid=
    sha256sum --check --status "$work/checksums" || fail "$game fixture changed"
    echo "$game passed prepare, inspect, smoke, pause, resume, close and fixture checks"
done

# Use a separate new game. A progress save cannot authorize the Episode 1 route.
game=crystal
rom=.local/fixtures/crystal/crystal.gbc
sha256sum "$rom" >"$work/checksums"
session=$(timeout 30 "$bin" prepare --rom "$rom" --sessions "$work/episode" 2>/dev/null) ||
    fail "$game new game prepare"
[[ "$session" == "$work/episode/"* && -d "$session" ]] || fail "$game new game location"
timeout -k 5 120 "$bin" play --session "$session" --backend "$bridge" >/dev/null 2>&1 &
app_pid=$!
controller='750,18 192x36'
activity='930,175 330x30'
expect_label 'Controller: You' "$controller"
timeout 5 wtype -s 200 -k Tab -s 100 -k space -s 350
expect_label 'Watch Crystal Episode 1' '962,368 265x22'
# From the removed Hand over button: Pause, speed, settings, More, game,
# Find a starter, Watch Crystal Episode 1. The route grind is unavailable.
tabs=()
for ((i = 0; i < 7; i++)); do
    tabs+=(-k Tab -s 120)
done
timeout 5 wtype -s 250 "${tabs[@]}" -k space -s 350
expect_label 'Watching Crystal Episode 1' "$activity"
expect_label 'Controller: Co-player' "$controller"
# A gameplay key must leave the episode running. Only explicit takeover ends it.
timeout 5 wtype -s 200 -k Down -s 500
expect_label 'Controller: Co-player' "$controller"
timeout 5 wtype -s 200 -k t -s 350
expect_label 'You took control' "$activity"
expect_label 'Controller: You' "$controller"
swaymsg kill >/dev/null
wait "$app_pid" || fail "$game episode close"
app_pid=
sha256sum --check --status "$work/checksums" || fail "$game fixture changed"
echo "$game passed new game, Episode 1 handover, retained control after Down and explicit takeover checks"

# Start in a separate library with a blank party so no level can complete.
# Wait for publication without competing for the writer lock. Verify via CLI.
export POKEBRUTE_SESSIONS="$work/goals"
session=$(timeout 30 "$bin" prepare --rom "$rom" --sessions "$POKEBRUTE_SESSIONS" 2>/dev/null) ||
    fail "goal session prepare"
[[ "$session" == "$POKEBRUTE_SESSIONS/"* && -d "$session" ]] || fail "goal session location"
timeout -k 5 60 "$bin" play --backend "$bridge" >/dev/null 2>&1 &
app_pid=$!
goal_keys() {
    local key
    for key in "$@"; do
        kill -0 "$app_pid" 2>/dev/null || fail "library exited"
        timeout 3 wtype -s 120 -k "$key" -s 600
    done
}
expect_goal() {
    local i
    for ((i = 0; i < 20; i++)); do
        if (( $1 > 0 )) && ! python3 -c '
import json, sys
with open(sys.argv[1], "rb") as handle:
    sys.exit(len(json.load(handle)["journal"]["events"]) < int(sys.argv[2]))
' "$session/party-goals.json" "$1" 2>/dev/null; then
            sleep 0.2
            continue
        fi
        if timeout 3 "$bin" party-goal --session "$session" --action history 2>/dev/null |
            python3 -c '
import json, sys
page = json.load(sys.stdin)
events = [(r["action"], r["state"], r["progress"]["target"]) for r in page["entries"]]
expected = [("start", "active", 11), ("pause", "paused", 11), ("retarget", "paused", 12), ("resume", "active", 12),
            ("pause", "paused", 12), ("resume", "active", 12)]
n = int(sys.argv[1])
sys.exit(events != expected[:n][::-1] or page["events"] != n or page["authorizes_input"])
' "$1" 2>/dev/null; then
            return
        fi
        sleep 0.2
    done
    fail "unexpected goal history after $1 actions"
}
sleep 4
goal_keys Return Right Left Left
sleep 1
goal_keys Right Return Return
expect_goal 0
goal_keys Return Right Return
expect_goal 1
goal_keys Down Return Right Return
expect_goal 2
goal_keys Down Right Return Right Return
expect_goal 3
goal_keys Return Right Return
expect_goal 4

# Change the goal in a second client while the window is reading history.
# Returning to the panel must fetch the new token before Resume can succeed.
goal_keys Up Up Return Left Right
expect_goal 4
goal_cli() {
    timeout 5 "$bin" party-goal --session "$session" --action "$@" 2>/dev/null
}
token=$(goal_cli status | python3 -c 'import json, sys; print(json.load(sys.stdin)["token"])')
goal_cli pause --expect "$token" --preview | python3 -c '
import json, sys
p = json.load(sys.stdin)
sys.exit(not p["preview"] or p["proposed_state"] != "paused" or "token" in p)
'
expect_goal 4
goal_cli pause --expect "$token" >/dev/null
expect_goal 5
goal_keys Escape Return Right Return
expect_goal 6
goal_keys Escape
swaymsg kill >/dev/null
wait "$app_pid" || fail "library close"
app_pid=
sha256sum --check --status "$work/checksums" || fail "goal fixture changed"
echo "Library passed stats navigation, default refusal, start, pause, retarget, resume and history handback"
