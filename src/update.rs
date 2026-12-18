use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};
use serde_json::Value;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const RELEASES_API: &str =
    "https://api.github.com/repos/voilier-kalymnos/SDL2_plotter/releases/latest";
const PANEL_WIDTH: u32 = 560;
const PANEL_HEIGHT: u32 = 260;
const BUTTON_WIDTH: u32 = 130;
const BUTTON_HEIGHT: u32 = 38;

#[derive(Clone, Debug)]
struct Release {
    version: String,
    url: String,
    name: String,
}

enum WorkerEvent {
    Available(Release),
    UpToDate,
    Installed { service_restart: bool },
    RestartScheduled,
    Error(String),
}

enum State {
    Closed,
    Checking,
    Available(Release),
    UpToDate,
    Installing,
    ReadyToRestart { service_restart: bool },
    SchedulingRestart,
    Restarting { service_restart: bool },
    Error(String),
}

pub(crate) struct UpdateDialog<'ttf> {
    font: Font<'ttf, 'static>,
    screen_width: u32,
    screen_height: u32,
    state: State,
    receiver: Option<Receiver<WorkerEvent>>,
    spinner: usize,
    last_spin: Instant,
}

impl<'ttf> UpdateDialog<'ttf> {
    pub(crate) fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        screen_width: u32,
        screen_height: u32,
        font_config: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf_context.load_font(&font_config.file, font_config.ui_size)?,
            screen_width,
            screen_height,
            state: State::Closed,
            receiver: None,
            spinner: 0,
            last_spin: Instant::now(),
        })
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        (self.screen_width, self.screen_height) = (width, height);
    }

    pub(crate) fn start(&mut self) {
        if !matches!(self.state, State::Closed) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.state = State::Checking;
        std::thread::spawn(move || {
            let result = match fetch_latest() {
                Ok(Some(release)) => sender.send(WorkerEvent::Available(release)),
                Ok(None) => sender.send(WorkerEvent::UpToDate),
                Err(error) => sender.send(WorkerEvent::Error(error)),
            };
            let _ = result;
        });
        crate::diagnostics::record("INFO", "Recherche de mise à jour démarrée");
    }

    pub(crate) fn is_open(&self) -> bool {
        !matches!(self.state, State::Closed)
    }

    pub(crate) fn tick(&mut self) -> bool {
        let mut changed = false;
        if let Some(receiver) = self.receiver.take() {
            match receiver.try_recv() {
                Ok(event) => {
                    self.state = match event {
                        WorkerEvent::Available(release) => {
                            crate::diagnostics::record(
                                "INFO",
                                format!("Version {} disponible", release.version),
                            );
                            State::Available(release)
                        }
                        WorkerEvent::UpToDate => {
                            crate::diagnostics::record("INFO", "Aucune mise à jour disponible");
                            State::UpToDate
                        }
                        WorkerEvent::Installed { service_restart } => {
                            crate::diagnostics::record(
                                "INFO",
                                "Mise à jour installée; confirmation de redémarrage requise",
                            );
                            State::ReadyToRestart { service_restart }
                        }
                        WorkerEvent::RestartScheduled => {
                            crate::diagnostics::record("INFO", "Redémarrage du service demandé");
                            State::Restarting {
                                service_restart: true,
                            }
                        }
                        WorkerEvent::Error(error) => {
                            crate::diagnostics::record(
                                "ERROR",
                                format!("Mise à jour impossible: {error}"),
                            );
                            State::Error(error)
                        }
                    };
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.receiver = Some(receiver);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state = State::Error("Le worker de mise à jour s'est arrêté".to_string());
                    changed = true;
                }
            }
        }
        if matches!(
            self.state,
            State::Checking | State::Installing | State::SchedulingRestart
        ) && self.last_spin.elapsed() >= Duration::from_millis(120)
        {
            self.spinner = (self.spinner + 1) % 8;
            self.last_spin = Instant::now();
            changed = true;
        }
        changed
    }

    pub(crate) fn should_stop(&self) -> bool {
        matches!(self.state, State::Restarting { .. })
    }

    pub(crate) fn should_spawn_restart(&self) -> bool {
        matches!(
            self.state,
            State::Restarting {
                service_restart: false
            }
        )
    }

    pub(crate) fn handle_event(&mut self, event: &Event) -> bool {
        match event {
            Event::KeyDown {
                keycode: Some(Keycode::Escape),
                repeat: false,
                ..
            } => {
                if matches!(
                    self.state,
                    State::Available(_)
                        | State::ReadyToRestart { .. }
                        | State::UpToDate
                        | State::Error(_)
                ) {
                    self.state = State::Closed;
                    true
                } else {
                    false
                }
            }
            Event::KeyDown {
                keycode: Some(Keycode::Return | Keycode::KpEnter),
                repeat: false,
                ..
            } => self.confirm_or_close(),
            Event::MouseButtonUp {
                mouse_btn: sdl2::mouse::MouseButton::Left,
                x,
                y,
                ..
            } => self.handle_click(*x, *y),
            _ => false,
        }
    }

    fn handle_click(&mut self, x: i32, y: i32) -> bool {
        match self.state {
            State::Available(_) if self.update_button().contains_point(Point::new(x, y)) => {
                self.begin_install();
                true
            }
            State::ReadyToRestart { .. }
                if self.restart_button().contains_point(Point::new(x, y)) =>
            {
                self.request_restart();
                true
            }
            State::Available(_) | State::UpToDate | State::Error(_)
                if self.close_button().contains_point(Point::new(x, y)) =>
            {
                self.state = State::Closed;
                true
            }
            State::ReadyToRestart { .. }
                if self.close_button().contains_point(Point::new(x, y)) =>
            {
                self.state = State::Closed;
                true
            }
            _ => false,
        }
    }

    fn confirm_or_close(&mut self) -> bool {
        match self.state {
            State::Available(_) => {
                self.begin_install();
                true
            }
            State::ReadyToRestart { .. } => {
                self.request_restart();
                true
            }
            State::UpToDate | State::Error(_) => {
                self.state = State::Closed;
                true
            }
            _ => false,
        }
    }

    fn begin_install(&mut self) {
        let State::Available(release) = &self.state else {
            return;
        };
        let release = release.clone();
        let version = release.version.clone();
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.state = State::Installing;
        std::thread::spawn(move || {
            let event = match install_release(&release) {
                Ok(service_restart) => WorkerEvent::Installed { service_restart },
                Err(error) => WorkerEvent::Error(error),
            };
            let _ = sender.send(event);
        });
        crate::diagnostics::record(
            "INFO",
            format!("Installation de la version {version} démarrée"),
        );
    }

    fn request_restart(&mut self) {
        let State::ReadyToRestart { service_restart } = self.state else {
            return;
        };
        if !service_restart {
            self.state = State::Restarting {
                service_restart: false,
            };
            crate::diagnostics::record("INFO", "Redémarrage de plotter demandé");
            return;
        }

        let service = service_name();
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.state = State::SchedulingRestart;
        std::thread::spawn(move || {
            let event = match command(
                "sudo",
                &["-n", "systemctl", "restart", "--no-block", &service],
            ) {
                Ok(_) => WorkerEvent::RestartScheduled,
                Err(error) => WorkerEvent::Error(error),
            };
            let _ = sender.send(event);
        });
        crate::diagnostics::record("INFO", "Demande de redémarrage du service démarrée");
    }

    pub(crate) fn show(&self, canvas: &mut WindowCanvas) -> Result<(), String> {
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 180));
        canvas.fill_rect(Rect::new(0, 0, self.screen_width, self.screen_height))?;

        let panel = self.panel();
        canvas.set_draw_color(Color::RGB(42, 48, 58));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(210, 215, 225));
        canvas.draw_rect(panel)?;

        draw_text(
            canvas,
            &self.font,
            "Mise à jour SDL2 Plotter",
            Rect::new(panel.x, panel.y + 20, panel.width(), 30),
            TextAlign::Centered,
            Color::WHITE,
        )?;
        let message = match &self.state {
            State::Checking => "Recherche d'une nouvelle version...",
            State::Available(release) => {
                return self.show_available(canvas, panel, release);
            }
            State::UpToDate => "Pas de mise à jour disponible.",
            State::Installing => "Installation en cours...",
            State::ReadyToRestart { .. } => {
                return self.show_restart_confirmation(canvas, panel);
            }
            State::SchedulingRestart | State::Restarting { .. } => "Redémarrage...",
            State::Error(error) => error,
            State::Closed => return Ok(()),
        };
        draw_text(
            canvas,
            &self.font,
            message,
            Rect::new(panel.x + 20, panel.y + 75, panel.width() - 40, 48),
            TextAlign::Centered,
            Color::RGB(235, 235, 235),
        )?;
        if matches!(
            self.state,
            State::Checking | State::Installing | State::SchedulingRestart
        ) {
            self.draw_spinner(canvas, panel)?;
        } else if matches!(self.state, State::UpToDate | State::Error(_)) {
            self.draw_button(canvas, self.close_button(), "Close")?;
        }
        Ok(())
    }

    fn show_restart_confirmation(
        &self,
        canvas: &mut WindowCanvas,
        panel: Rect,
    ) -> Result<(), String> {
        draw_text(
            canvas,
            &self.font,
            "Mise à jour installée. Redémarrer maintenant ?",
            Rect::new(panel.x + 20, panel.y + 75, panel.width() - 40, 48),
            TextAlign::Centered,
            Color::RGB(235, 235, 235),
        )?;
        self.draw_button(canvas, self.restart_button(), "Restart")?;
        self.draw_button(canvas, self.close_button(), "Cancel")?;
        Ok(())
    }

    fn show_available(
        &self,
        canvas: &mut WindowCanvas,
        panel: Rect,
        release: &Release,
    ) -> Result<(), String> {
        draw_text(
            canvas,
            &self.font,
            &format!("Version {} disponible", release.version),
            Rect::new(panel.x + 20, panel.y + 75, panel.width() - 40, 32),
            TextAlign::Centered,
            Color::RGB(235, 235, 235),
        )?;
        self.draw_button(canvas, self.update_button(), "Update")?;
        self.draw_button(canvas, self.close_button(), "Cancel")?;
        Ok(())
    }

    fn draw_button(
        &self,
        canvas: &mut WindowCanvas,
        button: Rect,
        label: &str,
    ) -> Result<(), String> {
        canvas.set_draw_color(Color::RGB(90, 98, 110));
        canvas.fill_rect(button)?;
        draw_text(
            canvas,
            &self.font,
            label,
            button,
            TextAlign::Centered,
            Color::WHITE,
        )
    }

    fn draw_spinner(&self, canvas: &mut WindowCanvas, panel: Rect) -> Result<(), String> {
        let centre = Point::new(panel.center().x, panel.y + 150);
        for index in 0..8 {
            let active = (index + self.spinner) % 8;
            let alpha = 40 + (active as u8 * 25);
            let angle = index as f64 * std::f64::consts::TAU / 8.0;
            let end = Point::new(
                centre.x + (angle.cos() * 18.0) as i32,
                centre.y + (angle.sin() * 18.0) as i32,
            );
            canvas.set_draw_color(Color::RGBA(230, 235, 245, alpha));
            canvas.draw_line(centre, end)?;
        }
        Ok(())
    }

    fn panel(&self) -> Rect {
        let width = self.screen_width.min(PANEL_WIDTH);
        let height = self.screen_height.min(PANEL_HEIGHT);
        Rect::new(
            (self.screen_width.saturating_sub(width) / 2) as i32,
            (self.screen_height.saturating_sub(height) / 2) as i32,
            width,
            height,
        )
    }

    fn update_button(&self) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + 45,
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 18,
            BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }

    fn close_button(&self) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + panel.width() as i32 - BUTTON_WIDTH as i32 - 45,
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 18,
            BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }

    fn restart_button(&self) -> Rect {
        self.update_button()
    }
}

fn fetch_latest() -> Result<Option<Release>, String> {
    let response = command(
        "curl",
        &[
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--header",
            "User-Agent: SDL2-Plotter",
            RELEASES_API,
        ],
    )?;
    let release: Value = serde_json::from_str(&response)
        .map_err(|error| format!("réponse GitHub invalide: {error}"))?;
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or_else(|| "version GitHub absente".to_string())?;
    let remote_version = tag.trim_start_matches('v');
    if !is_newer(remote_version, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let asset = release
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|assets| {
            assets.iter().find(|asset| {
                asset
                    .get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|name| name.ends_with("_arm64.deb"))
            })
        })
        .ok_or_else(|| format!("aucun paquet ARM64 dans la release {tag}"))?;
    Ok(Some(Release {
        version: remote_version.to_string(),
        url: asset
            .get("browser_download_url")
            .and_then(Value::as_str)
            .ok_or_else(|| "URL du paquet GitHub absente".to_string())?
            .to_string(),
        name: asset
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "nom du paquet GitHub absent".to_string())?
            .to_string(),
    }))
}

fn install_release(release: &Release) -> Result<bool, String> {
    let path = std::env::temp_dir().join(&release.name);
    let path_string = path.to_string_lossy().into_owned();
    command(
        "curl",
        &[
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--header",
            "User-Agent: SDL2-Plotter",
            "--output",
            &path_string,
            &release.url,
        ],
    )?;
    let result = command("sudo", &["-n", "apt-get", "install", "--yes", &path_string]);
    let _ = std::fs::remove_file(&path);
    result?;
    command("sudo", &["-n", "systemctl", "daemon-reload"])?;
    let service = service_name();
    let active = Command::new("systemctl")
        .args(["is-active", "--quiet", &service])
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if active {
        crate::diagnostics::record("INFO", "Service plotter détecté");
    }
    Ok(active)
}

fn service_name() -> String {
    let user = std::env::var("USER").unwrap_or_else(|_| "dietpi".to_string());
    format!("sdl2-plotter@{user}.service")
}

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if error.is_empty() {
            format!("{program} a échoué ({})", output.status)
        } else {
            error
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn is_newer(remote: &str, current: &str) -> bool {
    version_parts(remote) > version_parts(current)
}

fn version_parts(version: &str) -> [u64; 3] {
    let mut parts = [0; 3];
    for (index, part) in version.split('.').take(3).enumerate() {
        parts[index] = part
            .split_once('-')
            .map_or(part, |(stable, _)| stable)
            .parse()
            .unwrap_or(0);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::{is_newer, version_parts};

    #[test]
    fn compares_release_versions() {
        assert!(is_newer("0.2.8", "0.2.7"));
        assert!(!is_newer("0.2.7", "0.2.7"));
        assert!(!is_newer("0.2.6", "0.2.7"));
    }

    #[test]
    fn ignores_release_suffixes() {
        assert_eq!(version_parts("1.2.3-beta.1"), [1, 2, 3]);
    }
}
