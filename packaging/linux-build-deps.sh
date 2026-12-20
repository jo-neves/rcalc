#!/bin/sh
# Installs what GPUI needs to build on Debian and Ubuntu. Run as root.
set -eu
apt-get update
apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
    libxcb1-dev libvulkan-dev libfontconfig-dev libasound2-dev libssl-dev
