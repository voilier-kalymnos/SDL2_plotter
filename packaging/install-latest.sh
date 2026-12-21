#!/bin/sh
set -eu

readonly REPOSITORY="voilier-kalymnos/SDL2_plotter"
readonly DOWNLOAD_PATH="/tmp/sdl2-plotter-latest.deb"
readonly PLOTTER_USER="${1:-${PLOTTER_USER:-${SUDO_USER:-}}}"

log() {
    printf '[sdl2-plotter] %s\n' "$*"
}

if [ "$(id -u)" -ne 0 ]; then
    log "Run this script as root or with sudo."
    exit 1
fi

if [ "$(dpkg --print-architecture)" != "arm64" ]; then
    log "This installer requires an arm64 Raspberry Pi."
    exit 1
fi

if [ -z "$PLOTTER_USER" ]; then
    log "Usage: PLOTTER_USER=USER $0"
    exit 1
fi

if ! id "$PLOTTER_USER" >/dev/null 2>&1; then
    log "User does not exist: $PLOTTER_USER"
    exit 1
fi

if ! command -v curl >/dev/null 2>&1; then
    log "Installing curl"
    apt-get update
    apt-get install --yes ca-certificates curl
fi

log "Finding the latest release"
asset_url=$(
    curl --fail --location --retry 3 --silent --show-error \
        "https://api.github.com/repos/$REPOSITORY/releases/latest" |
        sed -n 's/.*"browser_download_url":[[:space:]]*"\([^"]*_arm64\.deb\)".*/\1/p' |
        head -n 1
)

if [ -z "$asset_url" ]; then
    log "The latest arm64 Debian package was not found."
    exit 1
fi

log "Downloading $asset_url"
curl --fail --location --retry 3 --silent --show-error \
    --output "$DOWNLOAD_PATH" "$asset_url"

log "Installing SDL2 Plotter"
apt-get update
apt-get install --yes "$DOWNLOAD_PATH"

log "Preparing user $PLOTTER_USER"
usermod --append --groups video,render,input "$PLOTTER_USER"
install -d -o "$PLOTTER_USER" -g "$PLOTTER_USER" \
    "/home/$PLOTTER_USER/map" \
    "/home/$PLOTTER_USER/gpx"

systemctl daemon-reload
systemctl enable "sdl2-plotter@$PLOTTER_USER.service"

rm -f "$DOWNLOAD_PATH"
log "Installation complete"

if [ "${PLOTTER_NO_REBOOT:-0}" = "1" ]; then
    log "Reboot skipped because PLOTTER_NO_REBOOT=1"
else
    log "Rebooting"
    systemctl reboot
fi
