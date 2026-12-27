#!/bin/sh
# Installs the built packages and starts them. Run as root on Ubuntu, with Node.js installed.
# Usage: smoke-linux.sh <folder with the wheel and npm tarballs>
set -eu
dist=$(realpath "$1")

apt-get update
apt-get install -y libfontconfig1 libvulkan1 mesa-vulkan-drivers python3-venv xauth xvfb

work=$(mktemp -d)
export HOME="$work/home"
mkdir -p "$HOME"
cd "$work"

# Starts $1 in a virtual display. It must still be running after 15 s, with its window open and
# its menu entry added.
opens_window() {
    rm -rf "$HOME/.local"
    status=0
    timeout 15 xvfb-run -a "$1" || status=$?
    if [ "$status" -ne 124 ] || ! grep -q "window opened" "$HOME"/.local/state/rcalc/logs/*; then
        echo "rcalc did not stay open (exit $status)" >&2
        exit 1
    fi
    entry="$HOME/.local/share/applications/rcalc.desktop"
    if [ ! -f "$entry" ]; then
        echo "rcalc did not add its menu entry" >&2
        exit 1
    fi
    "$1" --remove-shortcut
    if [ -e "$entry" ]; then
        echo "rcalc did not remove its menu entry" >&2
        exit 1
    fi
}

# The wheel first: it must work with its bundled libraries.
python3 -m venv venv
venv/bin/pip install "$dist"/*.whl
opens_window "$work/venv/bin/rcalc"

apt-get install -y libxcb1 libxkbcommon0 libxkbcommon-x11-0
npm install -g --prefix "$work/npm" --ignore-scripts --offline \
    "$dist"/rcalc-gui-linux-x64-*.tgz "$dist"/rcalc-gui-[0-9]*.tgz
opens_window "$work/npm/bin/rcalc"
