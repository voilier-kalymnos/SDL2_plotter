#!/bin/bash
set -Eeuo pipefail

readonly PACKAGE_PATH="/boot/sdl2-plotter.deb"
readonly DOWNLOAD_PATH="/tmp/sdl2-plotter.deb"
readonly PLOTTER_USER="${PLOTTER_USER:-dietpi}"
readonly PACKAGE_URL="${PLOTTER_DEB_URL:-}"

log() {
    printf '[sdl2-plotter] %s\n' "$*"
}

if ! id "$PLOTTER_USER" >/dev/null 2>&1; then
    log "User does not exist: $PLOTTER_USER"
    exit 1
fi

if [[ -f "$PACKAGE_PATH" ]]; then
    package="$PACKAGE_PATH"
elif [[ -n "$PACKAGE_URL" ]]; then
    log "Downloading package"
    curl --fail --location --retry 3 --output "$DOWNLOAD_PATH" "$PACKAGE_URL"
    package="$DOWNLOAD_PATH"
else
    log "Place the package at $PACKAGE_PATH before first boot"
    log "or set PLOTTER_DEB_URL in this script"
    exit 1
fi

log "Installing SDL2 Plotter"
apt-get update
apt-get install --yes "$package"

usermod --append --groups video,render,input "$PLOTTER_USER"
install -d -o "$PLOTTER_USER" -g "$PLOTTER_USER" \
    "/home/$PLOTTER_USER/map" \
    "/home/$PLOTTER_USER/gpx"

systemctl daemon-reload
systemctl enable "sdl2-plotter@$PLOTTER_USER.service"

log "Installation complete"
log "The service will start after the first reboot"
