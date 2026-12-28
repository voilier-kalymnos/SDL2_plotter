use crate::boat::BoatState;
use crate::config::{FontConfig, PypilotConfig};
use crate::screen::{draw_text, TextAlign};
use mdns_sd::{ServiceDaemon, ServiceEvent};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;
use sdl2::ttf::{Font, Sdl2TtfContext};
use serde_json::Value;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const PANEL_WIDTH_RATIO: f32 = 0.20;
const TOPBAR_HEIGHT: u32 = crate::topbar::HEIGHT;
const BOTTOMBAR_HEIGHT: u32 = 32;
const TITLE_HEIGHT: u32 = 42;
const BUTTON_HEIGHT: u32 = 80;
const GAP: i32 = 6;
const BOLD_FONT_FILE: &str = "assets/Montserrat-Bold.ttf";
const VALUE_COLOR: Color = Color::RGB(255, 215, 0);
const HEADING_VALUE_TOP: u32 = 36;
const HEADING_VALUE_HEIGHT: u32 = 80;
const CONTROLS_TOP: u32 = HEADING_VALUE_TOP + HEADING_VALUE_HEIGHT + 10;

const MODE_COMPASS: &str = "compass";
const MODE_GPS: &str = "gps";
const MODE_WIND: &str = "wind";
const MODE_TRUE_WIND: &str = "true wind";
const MODE_NAV: &str = "nav";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Command {
    AdjustHeading(i32),
    Engage(&'static str, Option<f64>),
    Disengage,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Snapshot {
    pub connected: bool,
    pub enabled: bool,
    pub mode: Option<String>,
    pub heading_command: Option<f64>,
    pub heading: Option<f64>,
    pub error: Option<String>,
}

pub(crate) struct Client {
    commands: mpsc::SyncSender<Command>,
    snapshot: Arc<RwLock<Snapshot>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Client {
    pub(crate) fn start(config: &PypilotConfig) -> Self {
        let (commands, command_receiver) = mpsc::sync_channel(32);
        let snapshot = Arc::new(RwLock::new(Snapshot::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_snapshot = Arc::clone(&snapshot);
        let worker_stop = Arc::clone(&stop);
        let address = config.address.clone();
        let thread = thread::spawn(move || {
            run_client(address, command_receiver, worker_snapshot, worker_stop)
        });
        Self {
            commands,
            snapshot,
            stop,
            thread: Some(thread),
        }
    }

    pub(crate) fn send(&self, command: Command) {
        if self.commands.try_send(command).is_err() {
            crate::diagnostics::record("WARN", "Commande pypilot ignorée: file pleine");
        }
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        self.snapshot
            .read()
            .map(|state| state.clone())
            .unwrap_or_default()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run_client(
    address: String,
    commands: mpsc::Receiver<Command>,
    snapshot: Arc<RwLock<Snapshot>>,
    stop: Arc<AtomicBool>,
) {
    let mut stream = None;
    let mut input = Vec::new();
    let mut retry_at = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        if stream.is_none() && retry_at.elapsed() >= Duration::from_secs(1) {
            match connect(&address) {
                Ok((mut candidate, connected_address)) => {
                    if let Err(error) = send_watch(&mut candidate) {
                        crate::diagnostics::record(
                            "WARN",
                            format!("Connexion pypilot refusée: {error}"),
                        );
                        retry_at = Instant::now();
                    } else {
                        crate::diagnostics::record(
                            "INFO",
                            format!("Connexion pypilot établie: {connected_address}"),
                        );
                        set_connected(&snapshot, true, None);
                        stream = Some(candidate);
                        retry_at = Instant::now();
                    }
                }
                Err(error) => {
                    set_connected(&snapshot, false, Some(error.to_string()));
                    retry_at = Instant::now();
                }
            }
        }

        if let Some(socket) = stream.as_mut() {
            let mut disconnected = false;
            for command in commands.try_iter() {
                if let Err(error) = send_command(socket, command, &snapshot) {
                    set_connected(&snapshot, false, Some(error.to_string()));
                    disconnected = true;
                    break;
                }
            }
            if disconnected {
                stream = None;
                continue;
            }

            let mut bytes = [0u8; 2048];
            match socket.read(&mut bytes) {
                Ok(0) => {
                    set_connected(&snapshot, false, Some("Connexion fermée".into()));
                    stream = None;
                }
                Ok(size) => {
                    input.extend_from_slice(&bytes[..size]);
                    while let Some(end) = input.iter().position(|byte| *byte == b'\n') {
                        let line: Vec<u8> = input.drain(..=end).collect();
                        if let Ok(text) = std::str::from_utf8(&line) {
                            apply_message(text.trim(), &snapshot);
                        }
                    }
                }
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(error) => {
                    set_connected(&snapshot, false, Some(error.to_string()));
                    stream = None;
                }
            }
        } else {
            for command in commands.try_iter() {
                if let Command::Disengage = command {
                    set_connected(&snapshot, false, None);
                }
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn connect(address: &str) -> std::io::Result<(TcpStream, SocketAddr)> {
    let address = if address == "auto" {
        discover_address()?
    } else {
        address.to_string()
    };
    let mut addresses = address.to_socket_addrs()?;
    let address = addresses
        .next()
        .ok_or_else(|| std::io::Error::new(ErrorKind::InvalidInput, "adresse pypilot vide"))?;
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(1))?;
    stream.set_read_timeout(Some(Duration::from_millis(100)))?;
    stream.set_write_timeout(Some(Duration::from_secs(1)))?;
    Ok((stream, address))
}

fn discover_address() -> std::io::Result<String> {
    let daemon = ServiceDaemon::new()
        .map_err(|error| std::io::Error::other(format!("mDNS indisponible: {error}")))?;
    let receiver = daemon
        .browse("_pypilot._tcp.local.")
        .map_err(|error| std::io::Error::other(format!("recherche mDNS impossible: {error}")))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    let result = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break None;
        }
        match receiver.recv_timeout(remaining.min(Duration::from_millis(250))) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                if let Some(address) = info.get_addresses_v4().into_iter().next() {
                    break Some(format!("{address}:{}", info.get_port()));
                }
            }
            Ok(_) => {}
            Err(_) => break None,
        }
    };
    let _ = daemon.shutdown();
    result.ok_or_else(|| {
        std::io::Error::new(ErrorKind::NotFound, "service pypilot introuvable par mDNS")
    })
}

fn send_watch(stream: &mut TcpStream) -> std::io::Result<()> {
    stream.write_all(
        br#"watch={"ap.enabled":true,"ap.mode":true,"ap.heading_command":true,"ap.heading":true}
"#,
    )
}

fn send_command(
    stream: &mut TcpStream,
    command: Command,
    snapshot: &Arc<RwLock<Snapshot>>,
) -> std::io::Result<()> {
    let state = snapshot
        .read()
        .map(|state| state.clone())
        .unwrap_or_default();
    match command {
        Command::AdjustHeading(delta) => {
            let current = state.heading_command.or(state.heading).unwrap_or(0.0);
            writeln!(stream, "ap.heading_command={}", current + f64::from(delta))?;
        }
        Command::Engage(mode, requested_heading) => {
            let heading = requested_heading
                .or(state.heading_command)
                .or(state.heading)
                .unwrap_or(0.0);
            writeln!(stream, "ap.heading_command={heading}")?;
            writeln!(stream, "ap.enabled=true")?;
            writeln!(stream, "ap.mode=\"{mode}\"")?;
        }
        Command::Disengage => {
            writeln!(stream, "ap.mode=\"gps\"")?;
            writeln!(stream, "ap.enabled=false")?;
        }
    }
    Ok(())
}

pub(crate) fn heading_for_mode(mode: &str, boat: &BoatState, fallback: Option<f64>) -> Option<f64> {
    let radians = match mode {
        MODE_GPS if boat.position_valid => Some(boat.course_over_ground),
        MODE_TRUE_WIND => boat.true_wind_angle,
        MODE_WIND => boat.apparent_wind_angle,
        _ => fallback,
    }?;
    let degrees = radians.to_degrees();
    Some(if matches!(mode, MODE_WIND | MODE_TRUE_WIND) {
        (degrees + 180.0).rem_euclid(360.0) - 180.0
    } else {
        degrees.rem_euclid(360.0)
    })
}

fn set_connected(snapshot: &Arc<RwLock<Snapshot>>, connected: bool, error: Option<String>) {
    if let Ok(mut state) = snapshot.write() {
        state.connected = connected;
        state.error = error;
        if !connected {
            state.enabled = false;
        }
    }
}

fn apply_message(line: &str, snapshot: &Arc<RwLock<Snapshot>>) {
    let Some((name, encoded)) = line.split_once('=') else {
        return;
    };
    if name == "error" {
        set_connected(snapshot, true, Some(encoded.to_string()));
        return;
    }
    let Ok(value) = serde_json::from_str::<Value>(encoded) else {
        crate::diagnostics::record("WARN", "Message pypilot invalide");
        return;
    };
    let Ok(mut state) = snapshot.write() else {
        return;
    };
    match name {
        "ap.enabled" => state.enabled = value.as_bool().unwrap_or(false),
        "ap.mode" => state.mode = value.as_str().map(str::to_string),
        "ap.heading_command" => state.heading_command = value.as_f64(),
        "ap.heading" => state.heading = value.as_f64(),
        _ => {}
    }
    state.error = None;
}

pub(crate) struct Panel<'ttf> {
    font: Font<'ttf, 'static>,
    button_font: Font<'ttf, 'static>,
    value_font: Font<'ttf, 'static>,
}

impl<'ttf> Panel<'ttf> {
    pub(crate) fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        fonts: &FontConfig,
    ) -> Result<Self, String> {
        let panel_size = fonts.ui_size.saturating_add(8);
        let value_size = fonts.ui_size.saturating_mul(4);
        Ok(Self {
            font: ttf_context.load_font(&fonts.file, panel_size)?,
            button_font: ttf_context.load_font(BOLD_FONT_FILE, panel_size)?,
            value_font: ttf_context.load_font(BOLD_FONT_FILE, value_size)?,
        })
    }

    pub(crate) fn show(
        &self,
        canvas: &mut WindowCanvas,
        screen_width: u32,
        screen_height: u32,
        state: &Snapshot,
    ) -> Result<(), String> {
        let width = panel_width(screen_width);
        let top = TOPBAR_HEIGHT;
        let panel = Rect::new(
            0,
            top as i32,
            width,
            screen_height.saturating_sub(top + BOTTOMBAR_HEIGHT),
        );
        canvas.set_draw_color(Color::RGBA(25, 30, 38, 245));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(150, 160, 175));
        canvas.draw_rect(panel)?;
        canvas.set_draw_color(Color::RGB(70, 80, 95));
        canvas.fill_rect(Rect::new(0, top as i32, width, TITLE_HEIGHT))?;
        draw_text(
            canvas,
            &self.font,
            "Pypilot",
            Rect::new(12, top as i32 + 6, width.saturating_sub(24), 28),
            TextAlign::Left,
            Color::WHITE,
        )?;
        let status = if state.connected {
            "Connected"
        } else {
            "Disconnected"
        };
        draw_text(
            canvas,
            &self.font,
            status,
            Rect::new(
                12,
                (top + TITLE_HEIGHT) as i32,
                width.saturating_sub(24),
                26,
            ),
            TextAlign::Left,
            if state.connected {
                Color::RGB(120, 220, 130)
            } else {
                Color::RGB(240, 150, 120)
            },
        )?;
        draw_text(
            canvas,
            &self.value_font,
            &format_heading(state.heading_command.or(state.heading)),
            Rect::new(
                12,
                (top + TITLE_HEIGHT + HEADING_VALUE_TOP) as i32,
                width.saturating_sub(24),
                HEADING_VALUE_HEIGHT,
            ),
            TextAlign::Centered,
            VALUE_COLOR,
        )?;
        for (rect, label, delta) in heading_buttons(width, top) {
            draw_button(
                canvas,
                &self.button_font,
                rect,
                label,
                state.enabled,
                delta.is_some(),
            )?;
        }
        for (rect, label, mode) in mode_buttons(width, top) {
            let active = state.enabled && state.mode.as_deref() == Some(mode);
            draw_button(canvas, &self.button_font, rect, label, active, true)?;
        }
        let standby = standby_button(width, top);
        draw_button(
            canvas,
            &self.button_font,
            standby,
            "STANDBY",
            !state.enabled,
            true,
        )?;
        if let Some(error) = &state.error {
            draw_text(
                canvas,
                &self.font,
                error,
                Rect::new(12, standby.bottom() + 8, width.saturating_sub(24), 42),
                TextAlign::Left,
                Color::RGB(240, 150, 120),
            )?;
        }
        Ok(())
    }

    pub(crate) fn command_at(&self, screen_width: u32, x: i32, y: i32) -> Option<Command> {
        if x < 0 || x >= panel_width(screen_width) as i32 || y < TOPBAR_HEIGHT as i32 {
            return None;
        }
        let point = Point::new(x, y);
        for (rect, _, delta) in heading_buttons(panel_width(screen_width), TOPBAR_HEIGHT) {
            if rect.contains_point(point) {
                return delta.map(Command::AdjustHeading);
            }
        }
        for (rect, _, mode) in mode_buttons(panel_width(screen_width), TOPBAR_HEIGHT) {
            if rect.contains_point(point) {
                return Some(Command::Engage(mode, None));
            }
        }
        standby_button(panel_width(screen_width), TOPBAR_HEIGHT)
            .contains_point(point)
            .then_some(Command::Disengage)
    }

    pub(crate) fn contains(&self, screen_width: u32, screen_height: u32, x: i32, y: i32) -> bool {
        panel_contains(screen_width, screen_height, x, y)
    }
}

fn panel_width(screen_width: u32) -> u32 {
    (screen_width as f32 * PANEL_WIDTH_RATIO) as u32
}

fn panel_contains(screen_width: u32, screen_height: u32, x: i32, y: i32) -> bool {
    x >= 0
        && x < panel_width(screen_width) as i32
        && y >= TOPBAR_HEIGHT as i32
        && y < screen_height.saturating_sub(BOTTOMBAR_HEIGHT) as i32
}

fn heading_buttons(width: u32, top: u32) -> Vec<(Rect, &'static str, Option<i32>)> {
    let y = top + TITLE_HEIGHT + CONTROLS_TOP;
    let half = (width.saturating_sub(3 * GAP as u32)) / 2;
    [-10, 10, -1, 1]
        .into_iter()
        .enumerate()
        .map(|(index, delta)| {
            let row = index / 2;
            let column = index % 2;
            (
                Rect::new(
                    GAP + column as i32 * (half as i32 + GAP),
                    (y + row as u32 * (BUTTON_HEIGHT + GAP as u32)) as i32,
                    half,
                    BUTTON_HEIGHT,
                ),
                match delta {
                    -10 => "-10",
                    10 => "+10",
                    -1 => "-1",
                    1 => "+1",
                    _ => unreachable!(),
                },
                Some(delta),
            )
        })
        .collect()
}

fn mode_buttons(width: u32, top: u32) -> Vec<(Rect, &'static str, &'static str)> {
    let y = top + TITLE_HEIGHT + CONTROLS_TOP + 2 * (BUTTON_HEIGHT + GAP as u32) + GAP as u32;
    let half = (width.saturating_sub(3 * GAP as u32)) / 2;
    [
        ("Compass", MODE_COMPASS),
        ("Nav", MODE_NAV),
        ("Wind", MODE_WIND),
        ("True wind", MODE_TRUE_WIND),
        ("GPS", MODE_GPS),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (label, mode))| {
        let row = index / 2;
        let column = index % 2;
        (
            Rect::new(
                GAP + column as i32 * (half as i32 + GAP),
                (y + row as u32 * (BUTTON_HEIGHT + GAP as u32)) as i32,
                half,
                BUTTON_HEIGHT,
            ),
            label,
            mode,
        )
    })
    .collect()
}

fn standby_button(width: u32, top: u32) -> Rect {
    let y = top
        + TITLE_HEIGHT
        + CONTROLS_TOP
        + 2 * (BUTTON_HEIGHT + GAP as u32)
        + GAP as u32
        + 3 * (BUTTON_HEIGHT + GAP as u32);
    Rect::new(
        GAP,
        y as i32,
        width.saturating_sub(2 * GAP as u32),
        BUTTON_HEIGHT,
    )
}

fn draw_button(
    canvas: &mut WindowCanvas,
    font: &Font,
    rect: Rect,
    label: &str,
    active: bool,
    enabled: bool,
) -> Result<(), String> {
    canvas.set_draw_color(if active {
        Color::RGB(55, 125, 75)
    } else if enabled {
        Color::RGB(70, 80, 95)
    } else {
        Color::RGB(45, 50, 58)
    });
    canvas.fill_rect(rect)?;
    canvas.set_draw_color(Color::RGB(150, 160, 175));
    canvas.draw_rect(rect)?;
    draw_text(
        canvas,
        font,
        label,
        rect,
        TextAlign::Centered,
        if enabled {
            Color::WHITE
        } else {
            Color::RGB(120, 125, 135)
        },
    )
}

fn format_heading(value: Option<f64>) -> String {
    value
        .filter(|value| value.is_finite())
        .map(|value| format!("{:03.0}°", value.rem_euclid(360.0)))
        .unwrap_or_else(|| "---°".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pypilot_lines_update_the_snapshot() {
        let snapshot = Arc::new(RwLock::new(Snapshot::default()));
        apply_message("ap.enabled=true", &snapshot);
        apply_message("ap.mode=\"compass\"", &snapshot);
        apply_message("ap.heading_command=1.5", &snapshot);
        let state = snapshot.read().unwrap();
        assert!(state.enabled);
        assert_eq!(state.mode.as_deref(), Some(MODE_COMPASS));
        assert_eq!(state.heading_command, Some(1.5));
    }

    #[test]
    fn headings_are_formatted_as_true_degrees() {
        assert_eq!(format_heading(Some(180.0)), "180°");
        assert_eq!(format_heading(None), "---°");
    }

    #[test]
    fn mode_heading_uses_cog_or_wind_angle() {
        let mut boat = BoatState::default();
        boat.position_valid = true;
        boat.course_over_ground = 1.0;
        boat.true_wind_angle = Some(2.0);
        boat.apparent_wind_angle = Some(3.0);

        assert_eq!(
            heading_for_mode(MODE_GPS, &boat, None),
            Some(1.0_f64.to_degrees())
        );
        assert_eq!(
            heading_for_mode(MODE_TRUE_WIND, &boat, None),
            Some(2.0_f64.to_degrees())
        );
        assert_eq!(
            heading_for_mode(MODE_WIND, &boat, None),
            Some(3.0_f64.to_degrees())
        );
    }

    #[test]
    fn panel_contains_only_its_visible_area() {
        assert!(panel_contains(1000, 800, 10, TOPBAR_HEIGHT as i32));
        assert!(!panel_contains(1000, 800, 10, 20));
        assert!(!panel_contains(1000, 800, 250, 200));
        assert!(!panel_contains(
            1000,
            800,
            10,
            800 - BOTTOMBAR_HEIGHT as i32
        ));
    }
}
