use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const PANEL_WIDTH: u32 = 720;
const PANEL_HEIGHT: u32 = 520;
const ROW_HEIGHT: i32 = 42;
const BUTTON_WIDTH: u32 = 120;
const SETUP_BUTTON_WIDTH: u32 = 300;
const BUTTON_HEIGHT: u32 = 38;
// `nmcli device wifi rescan` starts an asynchronous NetworkManager scan.
// Keep polling long enough for the first scan, but never block the UI thread.
const SCAN_MAX_ATTEMPTS: usize = 30;
const SCAN_RETRY_DELAY: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Network {
    pub ssid: String,
    pub signal: Option<u8>,
    pub security: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StatusInfo {
    pub wired: ConnectionInfo,
    pub wifi: ConnectionInfo,
    pub radio_active: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConnectionInfo {
    pub connected: bool,
    pub ipv4: Option<String>,
}

#[derive(Debug)]
enum Request {
    Status,
    Activate,
    Scan,
    Connect { ssid: String, password: String },
}

#[derive(Debug)]
pub(crate) enum Response {
    Status(Result<StatusInfo, String>),
    Scanned(Result<Vec<Network>, String>),
    Connected(Result<(), String>),
}

pub(crate) struct Worker {
    requests: Option<Sender<Request>>,
    responses: Receiver<Response>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub(crate) fn new() -> Self {
        let (request_tx, request_rx) = mpsc::channel();
        let (response_tx, response_rx) = mpsc::channel();
        let thread = thread::spawn(move || {
            while let Ok(request) = request_rx.recv() {
                let response = match request {
                    Request::Status => Response::Status(status()),
                    Request::Activate => Response::Status(
                        enable_wifi(&mut |program, args| command(program, args))
                            .and_then(|_| status()),
                    ),
                    Request::Scan => Response::Scanned(scan()),
                    Request::Connect { ssid, password } => {
                        Response::Connected(connect(&ssid, &password))
                    }
                };
                if response_tx.send(response).is_err() {
                    break;
                }
            }
        });
        Self {
            requests: Some(request_tx),
            responses: response_rx,
            thread: Some(thread),
        }
    }

    pub(crate) fn scan(&self) {
        self.send(Request::Scan);
    }

    pub(crate) fn status(&self) {
        self.send(Request::Status);
    }

    pub(crate) fn activate(&self) {
        self.send(Request::Activate);
    }

    pub(crate) fn connect(&self, ssid: String, password: String) {
        self.send(Request::Connect { ssid, password });
    }

    fn send(&self, request: Request) {
        if let Some(sender) = &self.requests {
            let _ = sender.send(request);
        }
    }

    pub(crate) fn responses(&self) -> &Receiver<Response> {
        &self.responses
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.requests.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn scan() -> Result<Vec<Network>, String> {
    scan_with(&mut |program, args| command(program, args))
}

fn status() -> Result<StatusInfo, String> {
    status_with(&mut |program, args| command(program, args))
}

fn status_with<F>(command_runner: &mut F) -> Result<StatusInfo, String>
where
    F: FnMut(&str, &[&str]) -> Result<String, String>,
{
    let devices = command_runner(
        "nmcli",
        &[
            "--terse",
            "--fields",
            "DEVICE,TYPE,STATE",
            "device",
            "status",
        ],
    )
    .map_err(|error| format!("Unable to read network status: {error}"))?;
    let radio = command_runner("nmcli", &["--terse", "--fields", "WIFI", "radio"])
        .map_err(|error| format!("Unable to read Wi-Fi radio status: {error}"))?;
    let addresses = command_runner("ip", &["-4", "-o", "addr", "show"])
        .map_err(|error| format!("Unable to read IPv4 addresses: {error}"))?;
    Ok(parse_status(&devices, &radio, &addresses))
}

fn parse_status(devices: &str, radio: &str, addresses: &str) -> StatusInfo {
    let mut result = StatusInfo {
        radio_active: parse_radio_status(radio),
        ..StatusInfo::default()
    };
    for line in devices.lines() {
        let fields = split_nmcli_fields(line);
        if fields.len() < 3 || fields[2] != "connected" {
            continue;
        }
        match fields[1].as_str() {
            "ethernet" => result.wired.connected = true,
            "wifi" => result.wifi.connected = true,
            _ => {}
        }
    }
    for line in addresses.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let Some(interface) = fields.get(1) else {
            continue;
        };
        let Some(address_index) = fields.iter().position(|field| *field == "inet") else {
            continue;
        };
        let Some(address) = fields.get(address_index + 1) else {
            continue;
        };
        let address = address.split('/').next().unwrap_or(address);
        if is_connected_interface(devices, interface, "ethernet") {
            result.wired.ipv4 = Some(address.to_string());
        } else if is_connected_interface(devices, interface, "wifi") {
            result.wifi.ipv4 = Some(address.to_string());
        }
    }
    result
}

fn is_connected_interface(devices: &str, interface: &str, kind: &str) -> bool {
    devices.lines().any(|line| {
        let fields = split_nmcli_fields(line);
        fields.len() >= 3 && fields[0] == interface && fields[1] == kind && fields[2] == "connected"
    })
}

fn parse_radio_status(output: &str) -> Option<bool> {
    match output.trim().to_ascii_lowercase().as_str() {
        "enabled" | "yes" | "on" => Some(true),
        "disabled" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn scan_with<F>(command_runner: &mut F) -> Result<Vec<Network>, String>
where
    F: FnMut(&str, &[&str]) -> Result<String, String>,
{
    scan_with_wait(command_runner, &mut || thread::sleep(SCAN_RETRY_DELAY))
}

fn scan_with_wait<F, S>(command_runner: &mut F, sleep: &mut S) -> Result<Vec<Network>, String>
where
    F: FnMut(&str, &[&str]) -> Result<String, String>,
    S: FnMut(),
{
    enable_wifi(command_runner)?;

    // NetworkManager 1.52 accepts rescan as a separate device action.
    // Keep both calls as direct processes so SSIDs cannot become shell syntax.
    if let Err(error) = command_runner("nmcli", &["device", "wifi", "rescan"]) {
        let lower = error.to_ascii_lowercase();
        if lower.contains("unavailable")
            || lower.contains("no wi-fi device")
            || lower.contains("no wifi device")
        {
            return Err(format!("No Wi-Fi device is available: {error}"));
        }
        return Err(error);
    }

    for attempt in 0..SCAN_MAX_ATTEMPTS {
        let output = command_runner(
            "nmcli",
            &[
                "--terse",
                "--fields",
                "SSID,SIGNAL,SECURITY",
                "device",
                "wifi",
                "list",
            ],
        )?;
        let networks = parse_scan(&output);
        if !networks.is_empty() {
            return Ok(networks);
        }
        if attempt + 1 < SCAN_MAX_ATTEMPTS {
            sleep();
        }
    }
    Err("No Wi-Fi networks found.".to_string())
}

fn enable_wifi<F>(command_runner: &mut F) -> Result<(), String>
where
    F: FnMut(&str, &[&str]) -> Result<String, String>,
{
    let args = ["radio", "wifi", "on"];
    match command_runner("nmcli", &args) {
        Ok(_) => Ok(()),
        Err(error) if error_indicates_privilege(&error) => {
            command_runner("sudo", &["-n", "nmcli", "radio", "wifi", "on"])
                .map(|_| ())
                .map_err(|error| format!("Unable to enable Wi-Fi radio: {error}"))
        }
        Err(error) => Err(format!("Unable to enable Wi-Fi radio: {error}")),
    }
}

fn connect(ssid: &str, password: &str) -> Result<(), String> {
    let args = ["device", "wifi", "connect", ssid, "password", password];
    match command("nmcli", &args) {
        Ok(_) => Ok(()),
        Err(error) if error_indicates_privilege(&error) => command(
            "sudo",
            &[
                "-n", "nmcli", "device", "wifi", "connect", ssid, "password", password,
            ],
        )
        .map(|_| ())
        .map_err(|error| redact_password(&error, password)),
        Err(error) => Err(redact_password(&error, password)),
    }
}

fn redact_password(error: &str, password: &str) -> String {
    if password.is_empty() {
        error.to_string()
    } else {
        error.replace(password, "<hidden>")
    }
}

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if error.is_empty() {
            format!("{program} failed ({})", output.status)
        } else {
            error
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn error_indicates_privilege(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("permission")
        || lower.contains("privilege")
        || lower.contains("not authorized")
        || lower.contains("authentication")
}

fn unescape_nmcli(value: &str) -> String {
    let mut result = String::new();
    let mut escaped = false;
    for character in value.chars() {
        if escaped {
            result.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else {
            result.push(character);
        }
    }
    if escaped {
        result.push('\\');
    }
    result
}

pub(crate) fn parse_scan(output: &str) -> Vec<Network> {
    let mut networks = Vec::new();
    for line in output.lines() {
        let fields = split_nmcli_fields(line);
        let Some(raw_ssid) = fields.first() else {
            continue;
        };
        let ssid = unescape_nmcli(raw_ssid);
        if ssid.is_empty() {
            continue;
        }
        let signal = fields.get(1).and_then(|value| value.parse().ok());
        let security = fields
            .get(2)
            .map(String::as_str)
            .map(unescape_nmcli)
            .unwrap_or_else(|| "—".to_string());
        if let Some(existing) = networks
            .iter_mut()
            .find(|network: &&mut Network| network.ssid == ssid)
        {
            if signal > existing.signal {
                existing.signal = signal;
                existing.security = security;
            }
        } else {
            networks.push(Network {
                ssid,
                signal,
                security,
            });
        }
    }
    networks.sort_by(|left, right| {
        right
            .signal
            .unwrap_or(0)
            .cmp(&left.signal.unwrap_or(0))
            .then_with(|| left.ssid.cmp(&right.ssid))
    });
    networks
}

fn split_nmcli_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut escaped = false;
    for character in line.chars() {
        if escaped {
            field.push('\\');
            field.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == ':' {
            fields.push(std::mem::take(&mut field));
        } else {
            field.push(character);
        }
    }
    if escaped {
        field.push('\\');
    }
    fields.push(field);
    fields
}

pub(crate) enum DialogResult {
    Cancel,
    Activate,
    Setup,
    Connect,
}

enum State {
    Closed,
    LoadingStatus,
    Status(StatusInfo),
    Scanning,
    Ready,
    Connecting,
    Connected,
    Error(String),
}

pub(crate) struct Dialog<'ttf> {
    font: Font<'ttf, 'static>,
    width: u32,
    height: u32,
    state: State,
    networks: Vec<Network>,
    selected: usize,
    first: usize,
    password: String,
}

impl<'ttf> Dialog<'ttf> {
    pub(crate) fn new(
        ttf: &'ttf Sdl2TtfContext,
        width: u32,
        height: u32,
        fonts: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf.load_font(&fonts.file, fonts.ui_size)?,
            width,
            height,
            state: State::Closed,
            networks: Vec::new(),
            selected: 0,
            first: 0,
            password: String::new(),
        })
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        (self.width, self.height) = (width, height);
    }

    pub(crate) fn open(&mut self) {
        self.state = State::LoadingStatus;
        self.networks.clear();
        self.selected = 0;
        self.first = 0;
        self.password.clear();
    }

    pub(crate) fn close(&mut self) {
        self.state = State::Closed;
        self.password.clear();
    }

    pub(crate) fn is_open(&self) -> bool {
        !matches!(self.state, State::Closed)
    }

    pub(crate) fn set_status(&mut self, result: Result<StatusInfo, String>) {
        self.state = match result {
            Ok(status) => State::Status(status),
            Err(error) => State::Error(error),
        };
    }

    pub(crate) fn begin_activation(&mut self) {
        self.state = State::LoadingStatus;
    }

    pub(crate) fn begin_setup(&mut self) {
        self.state = State::Scanning;
        self.networks.clear();
        self.selected = 0;
        self.first = 0;
        self.password.clear();
    }

    pub(crate) fn set_networks(&mut self, result: Result<Vec<Network>, String>) {
        apply_scan_result(
            &mut self.state,
            &mut self.networks,
            &mut self.selected,
            &mut self.first,
            result,
        );
    }

    pub(crate) fn set_connected(&mut self, result: Result<(), String>) {
        self.state = match result {
            Ok(()) => State::Connected,
            Err(error) => State::Error(error),
        };
    }

    pub(crate) fn begin_connect(&mut self) {
        self.state = State::Connecting;
    }

    pub(crate) fn password(&mut self, text: &str) {
        if matches!(self.state, State::Ready) {
            self.password.push_str(text);
        }
    }

    pub(crate) fn backspace(&mut self) {
        if matches!(self.state, State::Ready) {
            self.password.pop();
        }
    }

    pub(crate) fn selected(&self) -> Option<String> {
        self.networks
            .get(self.selected)
            .map(|network| network.ssid.clone())
    }

    pub(crate) fn password_value(&self) -> &str {
        &self.password
    }

    pub(crate) fn key(&mut self, key: Keycode) -> Option<DialogResult> {
        match self.state {
            State::LoadingStatus | State::Scanning | State::Connecting => {
                (key == Keycode::Escape).then_some(DialogResult::Cancel)
            }
            State::Status(_) => (key == Keycode::Escape).then_some(DialogResult::Cancel),
            State::Ready => match key {
                Keycode::Up => {
                    self.selected = self.selected.saturating_sub(1);
                    self.keep_selected_visible();
                    None
                }
                Keycode::Down if !self.networks.is_empty() => {
                    self.selected = (self.selected + 1).min(self.networks.len() - 1);
                    self.keep_selected_visible();
                    None
                }
                Keycode::Backspace => {
                    self.backspace();
                    None
                }
                Keycode::Return | Keycode::KpEnter => Some(DialogResult::Connect),
                Keycode::Escape => Some(DialogResult::Cancel),
                _ => None,
            },
            State::Connected | State::Error(_) => {
                (key == Keycode::Escape || key == Keycode::Return || key == Keycode::KpEnter)
                    .then_some(DialogResult::Cancel)
            }
            State::Closed => None,
        }
    }

    pub(crate) fn handle_click(&mut self, x: i32, y: i32) -> Option<DialogResult> {
        let point = Point::new(x, y);
        match self.state {
            State::Status(ref status) if self.setup_button().contains_point(point) => {
                Some(status_button_action(status))
            }
            State::Ready => {
                for slot in 0..self.visible_rows() {
                    let index = self.first + slot;
                    if index >= self.networks.len() {
                        break;
                    }
                    if self.row(slot).contains_point(point) {
                        self.selected = index;
                        self.password.clear();
                        return None;
                    }
                }
                if self.connect_button().contains_point(point) {
                    Some(DialogResult::Connect)
                } else if self.cancel_button().contains_point(point) {
                    Some(DialogResult::Cancel)
                } else {
                    None
                }
            }
            State::Connected | State::Error(_) if self.close_button().contains_point(point) => {
                Some(DialogResult::Cancel)
            }
            _ => None,
        }
    }

    pub(crate) fn show(&self, canvas: &mut WindowCanvas) -> Result<(), String> {
        if !self.is_open() {
            return Ok(());
        }
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 175));
        canvas.fill_rect(Rect::new(0, 0, self.width, self.height))?;
        let panel = self.panel();
        canvas.set_draw_color(Color::RGB(42, 48, 58));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(210, 215, 225));
        canvas.draw_rect(panel)?;
        draw_text(
            canvas,
            &self.font,
            "Wi-Fi",
            Rect::new(panel.x, panel.y + 16, panel.width(), 30),
            TextAlign::Centered,
            Color::WHITE,
        )?;
        let message = match &self.state {
            State::LoadingStatus => "Reading network status...",
            State::Scanning => "Scanning nearby networks...",
            State::Connecting => "Connecting...",
            State::Connected => "Wi-Fi connection complete.",
            State::Error(error) => error,
            State::Ready => "Select a network and enter its password.",
            State::Status(_) => "Current network status",
            State::Closed => return Ok(()),
        };
        draw_text(
            canvas,
            &self.font,
            message,
            Rect::new(panel.x + 20, panel.y + 52, panel.width() - 40, 28),
            TextAlign::Left,
            Color::RGB(235, 235, 235),
        )?;
        if let State::Status(status) = &self.state {
            let wired = status_line(&status.wired);
            let wifi = status_line(&status.wifi);
            let radio = match status.radio_active {
                Some(true) => "active",
                Some(false) => "inactive",
                None => "unavailable",
            };
            for (index, text) in [
                format!("Wired: {wired}"),
                format!("Wi-Fi: {wifi}"),
                format!("Wi-Fi radio: {radio}"),
            ]
            .iter()
            .enumerate()
            {
                draw_text(
                    canvas,
                    &self.font,
                    text,
                    Rect::new(
                        panel.x + 24,
                        panel.y + 100 + index as i32 * ROW_HEIGHT,
                        panel.width() - 48,
                        ROW_HEIGHT as u32,
                    ),
                    TextAlign::Left,
                    Color::RGB(235, 235, 235),
                )?;
            }
            let label = status_button_label(status);
            let colour = if status.radio_active == Some(false) {
                Color::RGB(185, 125, 45)
            } else {
                Color::RGB(55, 120, 75)
            };
            self.button(canvas, self.setup_button(), label, colour)?;
        } else if matches!(self.state, State::Ready) {
            for (slot, network) in self
                .networks
                .iter()
                .enumerate()
                .skip(self.first)
                .take(self.visible_rows())
            {
                let row = self.row(slot - self.first);
                canvas.set_draw_color(if slot == self.selected {
                    Color::RGB(75, 110, 145)
                } else {
                    Color::RGB(60, 68, 80)
                });
                canvas.fill_rect(row)?;
                let signal = network
                    .signal
                    .map_or_else(|| "?".to_string(), |value| format!("{value}%"));
                let text = format!("{}    {}    {}", network.ssid, signal, network.security);
                draw_text(
                    canvas,
                    &self.font,
                    &text,
                    Rect::new(row.x + 8, row.y, row.width() - 16, row.height()),
                    TextAlign::Left,
                    Color::WHITE,
                )?;
            }
            draw_text(
                canvas,
                &self.font,
                "Password",
                self.password_label_rect(),
                TextAlign::Left,
                Color::WHITE,
            )?;
            let password_field = self.password_field();
            canvas.set_draw_color(Color::WHITE);
            canvas.fill_rect(password_field)?;
            canvas.set_draw_color(Color::RGB(35, 40, 48));
            canvas.draw_rect(password_field)?;
            draw_text(
                canvas,
                &self.font,
                &password_display(&self.password),
                Rect::new(
                    password_field.x + 8,
                    password_field.y,
                    password_field.width() - 16,
                    password_field.height(),
                ),
                TextAlign::Left,
                Color::RGB(35, 40, 48),
            )?;
            self.button(
                canvas,
                self.cancel_button(),
                "Cancel",
                Color::RGB(90, 98, 110),
            )?;
            self.button(
                canvas,
                self.connect_button(),
                "Connect",
                Color::RGB(55, 120, 75),
            )?;
        } else {
            self.button(
                canvas,
                self.close_button(),
                "Close",
                Color::RGB(90, 98, 110),
            )?;
        }
        Ok(())
    }

    fn button(
        &self,
        canvas: &mut WindowCanvas,
        rect: Rect,
        label: &str,
        colour: Color,
    ) -> Result<(), String> {
        canvas.set_draw_color(colour);
        canvas.fill_rect(rect)?;
        draw_text(
            canvas,
            &self.font,
            label,
            rect,
            TextAlign::Centered,
            Color::WHITE,
        )
    }

    fn panel(&self) -> Rect {
        let width = self.width.min(PANEL_WIDTH);
        let height = self.height.min(PANEL_HEIGHT);
        Rect::new(
            (self.width.saturating_sub(width) / 2) as i32,
            (self.height.saturating_sub(height) / 2) as i32,
            width,
            height,
        )
    }

    fn visible_rows(&self) -> usize {
        let panel = self.panel();
        let rows_bottom = self.password_label_rect().y - 10;
        ((rows_bottom - (panel.y + 88)) / ROW_HEIGHT).max(1) as usize
    }

    fn row(&self, index: usize) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + 20,
            panel.y + 88 + index as i32 * ROW_HEIGHT,
            panel.width().saturating_sub(40),
            ROW_HEIGHT as u32 - 2,
        )
    }

    fn button_rect(&self, right: bool) -> Rect {
        let panel = self.panel();
        let x = if right {
            panel.x + panel.width() as i32 / 2 + 10
        } else {
            panel.x + panel.width() as i32 / 2 - BUTTON_WIDTH as i32 - 10
        };
        Rect::new(
            x,
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 18,
            BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }

    fn cancel_button(&self) -> Rect {
        self.button_rect(false)
    }
    fn connect_button(&self) -> Rect {
        self.button_rect(true)
    }

    fn password_label_rect(&self) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + 20,
            panel.y + panel.height() as i32 - 158,
            panel.width().saturating_sub(40),
            28,
        )
    }

    fn password_field(&self) -> Rect {
        let label = self.password_label_rect();
        Rect::new(label.x, label.y + 28, label.width(), 38)
    }
    fn close_button(&self) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + (panel.width() - BUTTON_WIDTH) as i32 / 2,
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 18,
            BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }

    fn setup_button(&self) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + (panel.width() - SETUP_BUTTON_WIDTH) as i32 / 2,
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 18,
            SETUP_BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }

    fn keep_selected_visible(&mut self) {
        let rows = self.visible_rows();
        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + rows {
            self.first = self.selected + 1 - rows;
        }
    }
}

fn status_line(info: &ConnectionInfo) -> String {
    if !info.connected {
        return "not connected".to_string();
    }
    match &info.ipv4 {
        Some(address) => format!("connected ({address})"),
        None => "connected (IPv4 unavailable)".to_string(),
    }
}

fn password_display(password: &str) -> String {
    if password.is_empty() {
        "-".to_string()
    } else {
        "*".repeat(password.chars().count())
    }
}

fn status_button_label(status: &StatusInfo) -> &'static str {
    if status.radio_active == Some(false) {
        "Do you want to activate wifi"
    } else {
        "Do you want to setup wifi"
    }
}

fn status_button_action(status: &StatusInfo) -> DialogResult {
    if status.radio_active == Some(false) {
        DialogResult::Activate
    } else {
        DialogResult::Setup
    }
}

fn apply_scan_result(
    state: &mut State,
    networks: &mut Vec<Network>,
    selected: &mut usize,
    first: &mut usize,
    result: Result<Vec<Network>, String>,
) {
    match result {
        Ok(networks_found) if networks_found.is_empty() => {
            *state = State::Error("No Wi-Fi networks found.".to_string());
        }
        Ok(networks_found) => {
            *networks = networks_found;
            *selected = 0;
            *first = 0;
            *state = State::Ready;
        }
        Err(error) => *state = State::Error(error),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_scan_result, error_indicates_privilege, parse_scan, parse_status, password_display,
        redact_password, scan_with, scan_with_wait, status_button_action, status_button_label,
        status_with, ConnectionInfo, DialogResult, Network, State, StatusInfo,
    };

    #[test]
    fn parses_and_deduplicates_nmcli_scan_output() {
        assert_eq!(
            parse_scan("Harbor\\:Net:42:WPA2\nHarbor\\:Net:78:WPA3\nGuest Wi-Fi:9:--\n"),
            vec![
                Network {
                    ssid: "Harbor:Net".into(),
                    signal: Some(78),
                    security: "WPA3".into()
                },
                Network {
                    ssid: "Guest Wi-Fi".into(),
                    signal: Some(9),
                    security: "--".into()
                },
            ]
        );
    }

    #[test]
    fn detects_only_privilege_errors_for_sudo_retry() {
        assert!(error_indicates_privilege("Error: insufficient privileges"));
        assert!(error_indicates_privilege("not authorized"));
        assert!(!error_indicates_privilege("No network with SSID found"));
    }

    #[test]
    fn redacts_passwords_from_command_errors() {
        assert_eq!(
            redact_password("connection failed for secret", "secret"),
            "connection failed for <hidden>"
        );
    }

    #[test]
    fn password_display_uses_placeholder_and_masking() {
        assert_eq!(password_display(""), "-");
        assert_eq!(password_display("secret"), "******");
        assert_eq!(password_display("été"), "***");
    }

    #[test]
    fn scan_enables_radio_before_rescan_and_list() {
        let mut calls = Vec::new();
        let result = scan_with(&mut |program, args| {
            calls.push(format!("{program} {}", args.join(" ")));
            Ok(if args.contains(&"--terse") {
                "Harbor:80:WPA2\n".to_string()
            } else {
                String::new()
            })
        });

        assert_eq!(
            calls,
            vec![
                "nmcli radio wifi on",
                "nmcli device wifi rescan",
                "nmcli --terse --fields SSID,SIGNAL,SECURITY device wifi list",
            ]
        );
        assert_eq!(result.unwrap()[0].ssid, "Harbor");
    }

    #[test]
    fn scan_reports_radio_activation_failure_and_stops() {
        let mut calls = Vec::new();
        let result = scan_with(&mut |program, args| {
            calls.push(format!("{program} {}", args.join(" ")));
            Err("radio operation failed".to_string())
        });

        assert_eq!(
            result,
            Err("Unable to enable Wi-Fi radio: radio operation failed".to_string())
        );
        assert_eq!(calls, vec!["nmcli radio wifi on"]);
    }

    #[test]
    fn scan_retries_radio_activation_with_non_interactive_sudo() {
        let mut calls = Vec::new();
        let result = scan_with(&mut |program, args| {
            calls.push(format!("{program} {}", args.join(" ")));
            match calls.len() {
                1 => Err("not authorized".to_string()),
                2 => Ok(String::new()),
                3 => Ok(String::new()),
                _ => Ok("Harbor:80:WPA2\n".to_string()),
            }
        });

        assert!(result.is_ok());
        assert_eq!(
            calls[..2],
            ["nmcli radio wifi on", "sudo -n nmcli radio wifi on",]
        );
    }

    #[test]
    fn scan_retries_listing_until_networks_are_available() {
        let mut list_attempts = 0;
        let mut waits = 0;
        let result = scan_with_wait(
            &mut |program, args| {
                if program == "nmcli" && args.contains(&"--terse") {
                    list_attempts += 1;
                    if list_attempts < 15 {
                        return Ok(String::new());
                    }
                    return Ok("Harbor:80:WPA2\n".to_string());
                }
                Ok(String::new())
            },
            &mut || waits += 1,
        );

        assert_eq!(result.unwrap()[0].ssid, "Harbor");
        assert_eq!(list_attempts, 15);
        assert_eq!(waits, 14);
    }

    #[test]
    fn discovered_networks_refresh_a_scanning_dialog() {
        let mut state = State::Scanning;
        let mut networks = Vec::new();
        let mut selected = 0;
        let mut first = 0;

        apply_scan_result(
            &mut state,
            &mut networks,
            &mut selected,
            &mut first,
            Ok(vec![Network {
                ssid: "Harbor".into(),
                signal: Some(80),
                security: "WPA2".into(),
            }]),
        );

        assert!(matches!(state, State::Ready));
        assert_eq!(networks[0].ssid, "Harbor");
        assert_eq!(selected, 0);
        assert_eq!(first, 0);
    }

    #[test]
    fn parses_connection_status_and_ipv4_addresses() {
        let status = parse_status(
            "eth0:ethernet:connected\nwlan0:wifi:connected\nlo:loopback:connected\n",
            "enabled\n",
            "2: eth0    inet 192.168.1.10/24 brd 192.168.1.255 scope global eth0\n\
             3: wlan0   inet 10.0.0.5/24 brd 10.0.0.255 scope global wlan0\n",
        );
        assert_eq!(
            status,
            super::StatusInfo {
                wired: ConnectionInfo {
                    connected: true,
                    ipv4: Some("192.168.1.10".into()),
                },
                wifi: ConnectionInfo {
                    connected: true,
                    ipv4: Some("10.0.0.5".into()),
                },
                radio_active: Some(true),
            }
        );
    }

    #[test]
    fn status_runs_nmcli_and_ip_without_shell_interpolation() {
        let mut calls = Vec::new();
        let status = status_with(&mut |program, args| {
            calls.push(format!("{program} {}", args.join(" ")));
            match program {
                "nmcli" if args.contains(&"radio") => Ok("disabled".into()),
                "nmcli" => Ok("eth0:ethernet:disconnected\n".into()),
                "ip" => Ok(String::new()),
                _ => unreachable!(),
            }
        })
        .unwrap();
        assert_eq!(status.radio_active, Some(false));
        assert_eq!(
            calls,
            vec![
                "nmcli --terse --fields DEVICE,TYPE,STATE device status",
                "nmcli --terse --fields WIFI radio",
                "ip -4 -o addr show",
            ]
        );
    }

    #[test]
    fn inactive_radio_offers_activation_then_setup_after_refresh() {
        let inactive = StatusInfo {
            radio_active: Some(false),
            ..StatusInfo::default()
        };
        assert_eq!(
            status_button_label(&inactive),
            "Do you want to activate wifi"
        );
        assert!(matches!(
            status_button_action(&inactive),
            DialogResult::Activate
        ));

        let state = match State::Status(inactive) {
            State::Status(_) => State::LoadingStatus,
            state => state,
        };
        assert!(matches!(state, State::LoadingStatus));
        let active = StatusInfo {
            radio_active: Some(true),
            ..StatusInfo::default()
        };
        let state = State::Status(active.clone());
        assert_eq!(status_button_label(&active), "Do you want to setup wifi");
        assert!(matches!(status_button_action(&active), DialogResult::Setup));
        assert!(matches!(state, State::Status(status) if status.radio_active == Some(true)));
    }
}
