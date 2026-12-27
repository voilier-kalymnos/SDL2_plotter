use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;
use sdl2::ttf::{Font, Sdl2TtfContext};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

const PANEL_WIDTH: u32 = 720;
const PANEL_HEIGHT: u32 = 560;
const ROW_HEIGHT: i32 = 34;
const ROWS_VISIBLE: usize = 11;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    pub code: String,
    pub label: String,
}

#[derive(Debug)]
enum Request {
    List,
    Apply(String),
}

#[derive(Debug)]
pub(crate) enum Response {
    Listed(Result<Vec<Layout>, String>),
    Applied(Result<(), String>),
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
                    Request::List => Response::Listed(list_layouts()),
                    Request::Apply(layout) => Response::Applied(apply_layout(&layout)),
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

    pub(crate) fn list(&self) {
        self.send(Request::List);
    }

    pub(crate) fn apply(&self, layout: String) {
        self.send(Request::Apply(layout));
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

fn list_layouts() -> Result<Vec<Layout>, String> {
    let output = command("localectl", &["list-x11-keymap-layouts"])?;
    let mut layouts = output
        .lines()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(|code| Layout {
            code: code.to_string(),
            label: layout_label(code),
        })
        .collect::<Vec<_>>();
    layouts.sort_by(|left, right| left.label.cmp(&right.label));
    layouts.dedup_by(|left, right| left.code == right.code);
    if layouts.is_empty() {
        Err("No keyboard layout was found.".to_string())
    } else {
        Ok(layouts)
    }
}

fn apply_layout(layout: &str) -> Result<(), String> {
    command_with_privilege("localectl", &["set-x11-keymap", layout])?;
    command("setxkbmap", &[layout])?;
    Ok(())
}

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "{program}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn command_with_privilege(program: &str, args: &[&str]) -> Result<(), String> {
    match command(program, args) {
        Ok(_) => Ok(()),
        Err(error) => {
            let mut sudo_args = vec!["-n", program];
            sudo_args.extend(args);
            command("sudo", &sudo_args)
                .map(|_| ())
                .map_err(|sudo_error| format!("{error}; privileged command failed: {sudo_error}"))
        }
    }
}

fn layout_label(code: &str) -> String {
    let name = match code {
        "be" => "Belgian",
        "br" => "Brazilian",
        "ca" => "Canadian",
        "ch" => "Swiss",
        "de" => "German",
        "dk" => "Danish",
        "es" => "Spanish",
        "fi" => "Finnish",
        "fr" => "French",
        "gb" => "British",
        "gr" => "Greek",
        "hu" => "Hungarian",
        "it" => "Italian",
        "jp" => "Japanese",
        "nl" => "Dutch",
        "no" => "Norwegian",
        "pl" => "Polish",
        "pt" => "Portuguese",
        "ru" => "Russian",
        "se" => "Swedish",
        "tr" => "Turkish",
        "us" => "English (US)",
        _ => code,
    };
    format!("{name} ({code})")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DialogResult {
    Cancel,
    Apply,
}

pub(crate) struct Dialog<'ttf> {
    font: Font<'ttf, 'static>,
    width: u32,
    height: u32,
    open: bool,
    loading: bool,
    applying: bool,
    layouts: Vec<Layout>,
    selected: usize,
    first: usize,
    error: Option<String>,
}

impl<'ttf> Dialog<'ttf> {
    pub(crate) fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        width: u32,
        height: u32,
        fonts: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf_context.load_font(&fonts.file, fonts.ui_size)?,
            width,
            height,
            open: false,
            loading: false,
            applying: false,
            layouts: Vec::new(),
            selected: 0,
            first: 0,
            error: None,
        })
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    pub(crate) fn open(&mut self) {
        self.open = true;
        self.loading = true;
        self.applying = false;
        self.layouts.clear();
        self.selected = 0;
        self.first = 0;
        self.error = None;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.loading = false;
        self.applying = false;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn set_layouts(&mut self, result: Result<Vec<Layout>, String>) {
        self.loading = false;
        match result {
            Ok(layouts) => self.layouts = layouts,
            Err(error) => self.error = Some(error),
        }
    }

    pub(crate) fn set_applied(&mut self, result: Result<(), String>) {
        self.applying = false;
        if let Err(error) = result {
            self.error = Some(error);
        }
    }

    pub(crate) fn selected_layout(&self) -> Option<&str> {
        self.layouts
            .get(self.selected)
            .map(|layout| layout.code.as_str())
    }

    pub(crate) fn begin_apply(&mut self) {
        self.applying = true;
        self.error = None;
    }

    pub(crate) fn key(&mut self, key: Keycode) -> Option<DialogResult> {
        if key == Keycode::Escape {
            return Some(DialogResult::Cancel);
        }
        if self.loading || self.applying || self.layouts.is_empty() {
            return None;
        }
        match key {
            Keycode::Up => {
                self.selected = self.selected.saturating_sub(1);
                self.keep_selected_visible();
            }
            Keycode::Down => {
                self.selected = (self.selected + 1).min(self.layouts.len() - 1);
                self.keep_selected_visible();
            }
            Keycode::Return | Keycode::KpEnter => return Some(DialogResult::Apply),
            _ => {}
        }
        None
    }

    pub(crate) fn handle_click(&mut self, x: i32, y: i32) -> Option<DialogResult> {
        let panel = panel_rect(self.width, self.height);
        if !panel.contains_point((x, y)) {
            return None;
        }
        if self.loading || self.applying {
            return None;
        }
        if y >= panel.y() + 90 && y < panel.y() + 90 + ROW_HEIGHT * ROWS_VISIBLE as i32 {
            let row = ((y - panel.y() - 90) / ROW_HEIGHT) as usize;
            let index = self.first + row;
            if index < self.layouts.len() {
                self.selected = index;
            }
        } else if y >= panel.bottom() - 58 {
            if x < panel.center().x() {
                return Some(DialogResult::Cancel);
            }
            return Some(DialogResult::Apply);
        }
        None
    }

    pub(crate) fn show(&self, canvas: &mut WindowCanvas) -> Result<(), String> {
        let panel = panel_rect(self.width, self.height);
        canvas.set_draw_color(Color::RGBA(20, 25, 32, 250));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(150, 160, 175));
        canvas.draw_rect(panel)?;
        draw_text(
            canvas,
            &self.font,
            "Keyboard layout",
            Rect::new(panel.x() + 24, panel.y() + 18, panel.width() - 48, 34),
            TextAlign::Left,
            Color::WHITE,
        )?;
        if self.loading {
            draw_text(
                canvas,
                &self.font,
                "Reading installed layouts...",
                Rect::new(panel.x() + 24, panel.y() + 100, panel.width() - 48, 34),
                TextAlign::Centered,
                Color::RGB(220, 220, 220),
            )?;
        } else if let Some(error) = &self.error {
            draw_text(
                canvas,
                &self.font,
                error,
                Rect::new(panel.x() + 24, panel.y() + 100, panel.width() - 48, 80),
                TextAlign::Centered,
                Color::RGB(240, 150, 120),
            )?;
        } else {
            for (row, index) in (self.first..self.layouts.len())
                .take(ROWS_VISIBLE)
                .enumerate()
            {
                let rect = Rect::new(
                    panel.x() + 24,
                    panel.y() + 90 + row as i32 * ROW_HEIGHT,
                    panel.width() - 48,
                    ROW_HEIGHT as u32 - 2,
                );
                canvas.set_draw_color(if index == self.selected {
                    Color::RGB(50, 125, 190)
                } else {
                    Color::RGB(55, 65, 78)
                });
                canvas.fill_rect(rect)?;
                draw_text(
                    canvas,
                    &self.font,
                    &self.layouts[index].label,
                    rect,
                    TextAlign::Left,
                    Color::WHITE,
                )?;
            }
        }
        let button_y = panel.bottom() - 52;
        draw_text(
            canvas,
            &self.font,
            "Cancel",
            Rect::new(panel.x() + 24, button_y, panel.width() / 2 - 30, 38),
            TextAlign::Centered,
            Color::RGB(220, 220, 220),
        )?;
        draw_text(
            canvas,
            &self.font,
            if self.applying {
                "Applying..."
            } else {
                "Apply and restart"
            },
            Rect::new(panel.center().x() + 6, button_y, panel.width() / 2 - 30, 38),
            TextAlign::Centered,
            Color::RGB(120, 220, 130),
        )?;
        Ok(())
    }

    fn keep_selected_visible(&mut self) {
        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + ROWS_VISIBLE {
            self.first = self.selected + 1 - ROWS_VISIBLE;
        }
    }
}

fn panel_rect(width: u32, height: u32) -> Rect {
    Rect::new(
        width.saturating_sub(PANEL_WIDTH) as i32 / 2,
        height.saturating_sub(PANEL_HEIGHT) as i32 / 2,
        PANEL_WIDTH.min(width),
        PANEL_HEIGHT.min(height),
    )
}

#[cfg(test)]
mod tests {
    use super::layout_label;

    #[test]
    fn known_layouts_have_readable_labels() {
        assert_eq!(layout_label("fr"), "French (fr)");
        assert_eq!(layout_label("us"), "English (US) (us)");
    }

    #[test]
    fn unknown_layouts_keep_their_system_code() {
        assert_eq!(layout_label("custom"), "custom (custom)");
    }
}
