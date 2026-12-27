#!/usr/bin/env bash
# Opens the window on a Linux computer without a screen, with the simulated game, and takes pictures of it. See docs/window.md.
#
#   tools/window.sh start             builds the window and opens it
#   tools/window.sh shot FILE.png     takes a picture
#   tools/window.sh click X Y         clicks on that pixel of the picture
#   tools/window.sh scroll X Y LINES  scrolls there, up if LINES is below 0
#   tools/window.sh type TEXT         types into the field that was clicked
#   tools/window.sh key NAME          presses a key, such as Return or ctrl+a
#   tools/window.sh size WIDE HIGH    makes the window that size, such as 420 800. It opens with 1240 800
#   tools/window.sh stop              closes the window
set -euo pipefail

cd "$(dirname "$0")/.."
repository=$PWD
# Its settings and logs go here, not into the repository
folder=${TMPDIR:-/tmp}/rust4gw-window
# Pictures and descriptions of skills, for a computer that cannot reach the wiki
skills=${SKILL_PICTURES:-/mnt/project-files/skill-pictures}
# A folder with recordings (.jsonl) to try that page with
recordings=${RECORDINGS:-}

fail() {
    echo "$*" >&2
    exit 1
}
[ "$(uname)" = Linux ] || fail "This is only for Linux. On Windows, start rust4gw.exe."

is_open() {
    # A program that ended can stay in the list as Z
    [ -e "$folder/window.pid" ] && ps -o stat= -p "$(cat "$folder/window.pid")" | grep -q '^[^Z]'
}
stop() {
    for name in window screen; do
        if [ -e "$folder/$name.pid" ]; then
            kill "$(cat "$folder/$name.pid")" 2>/dev/null || true
            rm "$folder/$name.pid"
        fi
    done
}
shot() {
    # The pointer would light up what is below it
    xdotool mousemove 3199 1999
    sleep 0.3
    local wide high
    read -r wide high <"$folder/size"
    import -window root -crop "$((wide * 2))x$((high * 2))+0+0" +repage "$1"
}
start() {
    for program in Xvfb xdotool import identify; do
        command -v $program >/dev/null || fail "$program is missing. docs/window.md says what to install."
    done
    local driver
    driver=$(ls /usr/share/vulkan/icd.d/lvp_icd*.json 2>/dev/null | head -1)
    [ -n "$driver" ] || fail "The Vulkan driver without a graphics card is missing. docs/window.md says what to install."

    # Separately, see docs/python.md
    cargo build -p bot
    cargo build -p gw-python --features interpreter || echo "Without gw-python, Python bots cannot be started." >&2

    stop
    # Always the same at the start: default settings, and copies of the bots, because the window can write there
    rm -rf "$folder/home"
    mkdir -p "$folder/home/data"
    cp -r bots skills "$folder/home/"
    # It only reads these, and they are large
    ln -s "$repository/world" "$folder/home/world"
    echo 1240 800 >"$folder/size"
    if [ -d "$skills" ]; then
        cp -r "$skills/." "$folder/home/data/"
    fi

    if [ -n "$recordings" ]; then
        mkdir -p "$folder/home/logs/recordings"
        ln -s "$(realpath "$recordings")"/*.jsonl "$folder/home/logs/recordings/"
        # Notes are written by the window
        cp "$recordings/notes.json" "$folder/home/logs/recordings/" 2>/dev/null || true
    fi

    # Xvfb takes the first number that is free, and says which
    rm -f "$folder/display"
    nohup Xvfb -displayfd 3 -screen 0 3200x2000x24 3>"$folder/display" >"$folder/screen.log" 2>&1 &
    echo $! >"$folder/screen.pid"
    for _ in {1..50}; do
        [ ! -s "$folder/display" ] || break
        sleep 0.1
    done
    [ -s "$folder/display" ] || fail "Xvfb did not start, see $folder/screen.log"
    export DISPLAY=:$(cat "$folder/display")

    # Twice the size, so that text is sharp
    (
        cd "$folder/home"
        GPUI_X11_SCALE_FACTOR=2 VK_ICD_FILENAMES=$driver nohup "$repository/target/debug/rust4gw" >"$folder/window.log" 2>&1 &
        echo $! >"$folder/window.pid"
    )
    for _ in {1..60}; do
        sleep 0.5
        is_open || fail "The window closed again, see $folder/window.log"
        local window
        window=$(xdotool search --name Rust4GW 2>/dev/null | tail -1) || continue
        xdotool windowmove "$window" 0 0
        # Or else keys only arrive while the pointer is over the window
        xdotool windowfocus "$window"
        shot "$folder/first.png"
        # The empty screen has one colour
        if [ "$(identify -format %k "$folder/first.png")" -gt 1 ]; then
            echo "The window is open."
            return
        fi
    done
    fail "The window showed nothing for 30 seconds, see $folder/window.log"
}

command=${1:-}
[ $# = 0 ] || shift
case $command in
start) start ;;
stop) stop ;;
shot | click | scroll | type | key | size)
    is_open || fail "The window is not open. Open it with: tools/window.sh start"
    export DISPLAY=:$(cat "$folder/display")
    case $command in
    shot) shot "${1:?FILE.png is missing}" ;;
    click) xdotool mousemove "$1" "$2" click 1 ;;
    scroll)
        button=5
        [ "$3" -ge 0 ] || button=4
        xdotool mousemove "$1" "$2" click --repeat "${3#-}" --delay 30 $button
        ;;
    type) xdotool type --delay 40 -- "$1" ;;
    key) xdotool key -- "$1" ;;
    size)
        xdotool windowsize "$(xdotool search --name Rust4GW | tail -1)" "$(($1 * 2))" "$(($2 * 2))"
        echo "$1 $2" >"$folder/size"
        ;;
    esac
    # Time to draw
    sleep 0.5
    ;;
*) sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' "$0" ;;
esac
