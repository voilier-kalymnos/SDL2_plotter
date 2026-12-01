use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};
use std::path::{Path, PathBuf};

use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};

const PANEL_WIDTH: u32 = 640;
const PANEL_HEIGHT: u32 = 390;
const ROW_HEIGHT: i32 = 34;
const BUTTON_WIDTH: u32 = 120;
const BUTTON_HEIGHT: u32 = 38;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImportKind {
    Route,
    Track,
    Waypoints,
}

impl ImportKind {
    fn title(self) -> &'static str {
        match self {
            Self::Route => "Import route",
            Self::Track => "Import track",
            Self::Waypoints => "Import waypoints",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Route => "route",
            Self::Track => "track",
            Self::Waypoints => "waypoint",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImportDialogResult {
    Cancel,
    Submit,
}

pub(super) struct ImportDialog<'ttf> {
    font: Font<'ttf, 'static>,
    screen_width: u32,
    screen_height: u32,
    kind: Option<ImportKind>,
    files: Vec<PathBuf>,
    selected: usize,
    error: Option<String>,
}

impl<'ttf> ImportDialog<'ttf> {
    pub(super) fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        screen_width: u32,
        screen_height: u32,
        font_config: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf_context.load_font(&font_config.file, font_config.ui_size)?,
            screen_width,
            screen_height,
            kind: None,
            files: Vec::new(),
            selected: 0,
            error: None,
        })
    }

    pub(super) fn resize(&mut self, width: u32, height: u32) {
        (self.screen_width, self.screen_height) = (width, height);
    }

    pub(super) fn open(&mut self, kind: ImportKind, directory: &Path) {
        self.kind = Some(kind);
        self.files = std::fs::read_dir(directory)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension()
                            .is_some_and(|extension| extension.eq_ignore_ascii_case("gpx"))
                    })
                    .filter(|path| {
                        std::fs::read_to_string(path)
                            .map(|content| Self::contains_kind(&content, kind))
                            .unwrap_or(false)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.files.sort();
        self.selected = 0;
        self.error = if self.files.is_empty() {
            let directory = directory
                .canonicalize()
                .unwrap_or_else(|_| directory.to_path_buf());
            Some(format!(
                "No {} GPX file found in {}",
                kind.label(),
                directory.display()
            ))
        } else {
            None
        };
    }

    fn contains_kind(content: &str, kind: ImportKind) -> bool {
        let tag = match kind {
            ImportKind::Route => "rte",
            ImportKind::Track => "trk",
            ImportKind::Waypoints => "wpt",
        };
        content.split('<').any(|part| {
            part.strip_prefix(tag).is_some_and(|rest| {
                rest.is_empty()
                    || rest.starts_with('>')
                    || rest.starts_with('/')
                    || rest.starts_with(char::is_whitespace)
            })
        })
    }

    pub(super) fn close(&mut self) {
        self.kind = None;
        self.files.clear();
        self.error = None;
    }

    pub(super) fn is_open(&self) -> bool {
        self.kind.is_some()
    }

    pub(super) fn selected_path(&self) -> Option<&Path> {
        self.files.get(self.selected).map(PathBuf::as_path)
    }

    pub(super) fn kind(&self) -> Option<ImportKind> {
        self.kind
    }

    pub(super) fn key(&mut self, keycode: Keycode) -> Option<ImportDialogResult> {
        match keycode {
            Keycode::Up => {
                self.selected = self.selected.saturating_sub(1);
                None
            }
            Keycode::Down => {
                if !self.files.is_empty() {
                    self.selected = (self.selected + 1).min(self.files.len() - 1);
                }
                None
            }
            Keycode::Return | Keycode::KpEnter => Some(ImportDialogResult::Submit),
            Keycode::Escape => Some(ImportDialogResult::Cancel),
            _ => None,
        }
    }

    pub(super) fn handle_click(&mut self, x: i32, y: i32) -> Option<ImportDialogResult> {
        let point = Point::new(x, y);
        for index in 0..self.files.len() {
            if self.row(index).contains_point(point) {
                self.selected = index;
                return None;
            }
        }
        if self.cancel_button().contains_point(point) {
            Some(ImportDialogResult::Cancel)
        } else if self.import_button().contains_point(point) {
            Some(ImportDialogResult::Submit)
        } else {
            None
        }
    }

    pub(super) fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }

    pub(super) fn show(&self, canvas: &mut WindowCanvas) -> Result<(), String> {
        let Some(kind) = self.kind else {
            return Ok(());
        };
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 170));
        canvas.fill_rect(Rect::new(0, 0, self.screen_width, self.screen_height))?;
        let panel = self.panel();
        canvas.set_draw_color(Color::RGB(42, 48, 58));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(210, 215, 225));
        canvas.draw_rect(panel)?;
        draw_text(
            canvas,
            &self.font,
            kind.title(),
            Rect::new(panel.x, panel.y + 16, panel.width(), 28),
            TextAlign::Centered,
            Color::WHITE,
        )?;
        draw_text(
            canvas,
            &self.font,
            "Select a GPX file from export/",
            Rect::new(panel.x + 20, panel.y + 52, panel.width() - 40, 28),
            TextAlign::Left,
            Color::RGB(235, 235, 235),
        )?;
        for (index, path) in self.files.iter().enumerate() {
            let row = self.row(index);
            canvas.set_draw_color(if index == self.selected {
                Color::RGB(75, 110, 145)
            } else {
                Color::RGB(60, 68, 80)
            });
            canvas.fill_rect(row)?;
            draw_text(
                canvas,
                &self.font,
                &path.file_name().unwrap_or_default().to_string_lossy(),
                Rect::new(row.x + 8, row.y, row.width() - 16, row.height()),
                TextAlign::Left,
                Color::WHITE,
            )?;
        }
        if let Some(error) = &self.error {
            draw_text(
                canvas,
                &self.font,
                error,
                Rect::new(
                    panel.x + 20,
                    panel.y + panel.height() as i32 - 86,
                    panel.width() - 40,
                    28,
                ),
                TextAlign::Left,
                Color::RGB(255, 150, 150),
            )?;
        }
        let cancel = self.cancel_button();
        canvas.set_draw_color(Color::RGB(90, 98, 110));
        canvas.fill_rect(cancel)?;
        draw_text(
            canvas,
            &self.font,
            "Cancel",
            cancel,
            TextAlign::Centered,
            Color::WHITE,
        )?;
        let import = self.import_button();
        canvas.set_draw_color(Color::RGB(55, 120, 75));
        canvas.fill_rect(import)?;
        draw_text(
            canvas,
            &self.font,
            "Import",
            import,
            TextAlign::Centered,
            Color::WHITE,
        )?;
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

    fn row(&self, index: usize) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + 20,
            panel.y + 88 + index as i32 * ROW_HEIGHT,
            panel.width().saturating_sub(40),
            ROW_HEIGHT as u32 - 2,
        )
    }

    fn button_rect(&self, import: bool) -> Rect {
        let panel = self.panel();
        let x = if import {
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

    fn import_button(&self) -> Rect {
        self.button_rect(true)
    }
}
