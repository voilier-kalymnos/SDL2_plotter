# Development Practices

This document summarizes the rules used for SDL2 Plotter. It is a reference
for future changes.

## 1. Keep the chart running

SDL2 Plotter is a navigation instrument. The chart must keep drawing when an
optional service fails.

- Log recoverable errors.
- Do not stop the application for a recoverable error.
- Never make the SDL loop wait for the network, disk or encoding.
- A slow or unavailable plugin must reduce its own features, not block the chart.

## 2. Separate the model, interface and services

- `Session` owns navigation state and rules.
- Data modules stay independent from SDL.
- SDL widgets display state but do not own business rules.
- Network and disk services use separate tasks or threads.
- Threads exchange data through channels drained by the main loop.

Put each new rule in the module that owns it. Avoid duplicating one policy in
several modules.

## 3. Use explicit configuration

Operator options belong in `default/plotter.toml`.

- Defaults must allow a valid startup.
- Each new option needs a default value and validation.
- Optional plugins are enabled separately in `[plugins]`.
- User paths use `~`, such as `~/map` and `~/gpx`.
- Invalid network input disables the affected source without stopping the app.

Plugins are compiled modules. No dynamic loading is used. Diagnostics remain
core infrastructure and are not a plugin.

## 4. Add every optional feature as a plugin

Any feature that can be enabled or disabled must follow the plugin design from
the start.

Before coding:

1. Decide whether the feature is required or optional.
2. If it is optional, create its module in `src/plugins/`.
3. Add a boolean setting in `[plugins]` with a safe default.
4. Do not load its resources when it is disabled.
5. Hide its menus and controls when it is disabled.
6. Keep its behavior in `Session` or in its owning service.
7. Add tests for both enabled and disabled states.
8. Document the option in `README.md` and `default/plotter.toml`.

Required features stay in the application core. Do not turn a required feature
into a plugin only to follow a convention.

## 5. Protect user data

Every file written by the application must remain valid after a power loss.

- Build file content in memory.
- Write it with `geo_data::atomic_write`.
- Validate coordinates on input and before saving.
- Treat a missing file as an empty collection or a default value.
- Set corrupt files aside and log the error.
- Never write tests to `default/`, `export/` or the repository.

MBTiles files are installation data. Routes, tracks, waypoints and GPX files
are user data.

## 6. Keep one source of truth for the view

`ChartView` is the source of truth for projection, hit testing, bounds and
rotation.

- Change state, then call `Session::sync_view`.
- Do not repeat centre or coordinate calculations in the interface.
- Use the same view for charts and overlays.
- Clip coordinates before any SDL conversion to `i16`.

## 7. Use one action interface

Menus, shortcuts and gestures must produce an `AppAction`. `Session` then
applies the behavior.

To add an action:

1. Add the variant in `action.rs`.
2. Add its name and menu entry.
3. Implement it in `app/actions.rs`.
4. Add a test at the `Session` level.
5. Use the existing confirmation flow for destructive actions.

## 8. Test public behavior

Tests must check behavior, not private implementation details.

Give priority to tests for:

- GPS and projection;
- catalogue and chart selection;
- `Session` actions and tools;
- gestures with an injected clock;
- persistence with temporary files;
- Signal K and NMEA 0183 decoding;
- overlays and clipping;
- services with controlled inputs.

Before a functional change:

```bash
cargo fmt -- --check
cargo test
cargo clippy --all-targets -- -D warnings
```

Rendering or streaming changes also require benchmarks and a manual test of the
release binary on the target device.

## 9. Prepare a simple distribution

For 64-bit Raspberry Pi OS, the `.deb` package should provide:

- the optimized binary;
- the required SDL runtime libraries;
- the initial configuration;
- the font and the small default chart;
- the `sdl2-plotter` command;
- an entry in the graphical application menu.

Additional charts belong in `~/map`. GPX files belong in `~/gpx`. The package
also installs `sdl2-plotter@.service` for DietPi installations without a
desktop. It is not enabled automatically; enable it for the selected user with
`sudo systemctl enable --now sdl2-plotter@dietpi.service`.
