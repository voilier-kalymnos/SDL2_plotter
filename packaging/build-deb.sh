#!/bin/sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n 1)
ARCH=$(dpkg --print-architecture)
BUILD_DIR="$ROOT/target/deb/sdl2-plotter"
OUTPUT_DIR="$ROOT/dist"
DEFAULT_CHART="${PLOTTER_DEFAULT_CHART:-$ROOT/assets/OSM.mbtiles}"

if [ "$ARCH" != "arm64" ]; then
    echo "This package must be built on a Raspberry Pi arm64 system." >&2
    echo "Detected architecture: $ARCH" >&2
    exit 1
fi

if ! command -v dpkg-deb >/dev/null 2>&1; then
    echo "dpkg-deb is required to build the package." >&2
    exit 1
fi

if [ ! -f "$DEFAULT_CHART" ]; then
    echo "The default chart is missing: $DEFAULT_CHART" >&2
    echo "Set PLOTTER_DEFAULT_CHART to an MBTiles file before building." >&2
    exit 1
fi

cargo build --release --manifest-path "$ROOT/Cargo.toml"

rm -rf "$BUILD_DIR"
mkdir -p \
    "$BUILD_DIR/DEBIAN" \
    "$BUILD_DIR/opt/sdl2-plotter/assets" \
    "$BUILD_DIR/opt/sdl2-plotter/default" \
    "$BUILD_DIR/usr/share/applications" \
    "$BUILD_DIR/usr/bin" \
    "$BUILD_DIR/usr/lib/systemd/system" \
    "$OUTPUT_DIR"

cp "$ROOT/packaging/deb/DEBIAN/control" "$BUILD_DIR/DEBIAN/control"
cp "$ROOT/packaging/sdl2-plotter" "$BUILD_DIR/usr/bin/sdl2-plotter"
cp "$ROOT/packaging/sdl2-plotter.desktop" \
    "$BUILD_DIR/usr/share/applications/sdl2-plotter.desktop"
cp "$ROOT/packaging/sdl2-plotter@.service" \
    "$BUILD_DIR/usr/lib/systemd/system/sdl2-plotter@.service"
cp "$ROOT/target/release/plotter" "$BUILD_DIR/opt/sdl2-plotter/plotter"
cp "$ROOT/assets/Montserrat-Regular.ttf" "$ROOT/assets/Montserrat-Bold.ttf" \
    "$BUILD_DIR/opt/sdl2-plotter/assets/"
cp "$ROOT/assets/steering.svg" "$ROOT/assets/sail-boat.svg" \
    "$ROOT/assets/MaterialDesignIcons-LICENSE.txt" \
    "$BUILD_DIR/opt/sdl2-plotter/assets/"
cp "$DEFAULT_CHART" "$BUILD_DIR/opt/sdl2-plotter/assets/OSM.mbtiles"
cp "$ROOT/default/plotter.toml" "$BUILD_DIR/opt/sdl2-plotter/default/"

sed -i "s/^Version: .*/Version: $VERSION/" "$BUILD_DIR/DEBIAN/control"
chmod 0755 "$BUILD_DIR/opt/sdl2-plotter/plotter"
chmod 0755 "$BUILD_DIR/usr/bin/sdl2-plotter"

dpkg-deb --build --root-owner-group \
    "$BUILD_DIR" "$OUTPUT_DIR/sdl2-plotter_${VERSION}_${ARCH}.deb"
echo "Package created: $OUTPUT_DIR/sdl2-plotter_${VERSION}_${ARCH}.deb"
