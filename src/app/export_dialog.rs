use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};
use std::time::{Duration, Instant};

use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};

const PANEL_WIDTH: u32 = 560;
const PANEL_HEIGHT: u32 = 250;
const BUTTON_WIDTH: u32 = 120;
const BUTTON_HEIGHT: u32 = 38;
const BUTTON_GAP: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExportKind {
    Route,
    Track,
    Waypoints,
    Waypoint,
}

impl ExportKind {
    fn title(self) -> &'static str {
        match self {
            Self::Route => "Export route",
            Self::Track => "Export track",
            Self::Waypoints => "Export waypoints",
            Self::Waypoint => "Name waypoint",
        }
    }

    fn field_label(self) -> &'static str {
        match self {
            Self::Waypoint => "Waypoint name",
            _ => "File name",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Waypoint => "Enter a name for this waypoint",
            Self::Route | Self::Track | Self::Waypoints => {
                "Saved in export/ with the .gpx extension"
            }
        }
    }

    fn submit_label(self) -> &'static str {
        match self {
            Self::Waypoint => "Save",
            _ => "Export",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExportDialogResult {
    Cancel,
    Submit,
}

pub(super) struct ExportDialog<'ttf> {
    font: Font<'ttf, 'static>,
    screen_width: u32,
    screen_height: u32,
    kind: Option<ExportKind>,
    name: String,
    error: Option<String>,
    overwrite_requested: bool,
    waypoint_position: Option<(f64, f64)>,
    cursor_visible: bool,
    last_cursor_toggle: Instant,
}

impl<'ttf> ExportDialog<'ttf> {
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
            name: String::new(),
            error: None,
            overwrite_requested: false,
            waypoint_position: None,
            cursor_visible: true,
            last_cursor_toggle: Instant::now(),
        })
    }

    pub(super) fn resize(&mut self, width: u32, height: u32) {
        (self.screen_width, self.screen_height) = (width, height);
    }

    pub(super) fn open(&mut self, kind: ExportKind) {
        self.kind = Some(kind);
        self.name.clear();
        self.error = None;
        self.overwrite_requested = false;
        self.waypoint_position = None;
        self.cursor_visible = true;
        self.last_cursor_toggle = Instant::now();
    }

    pub(super) fn open_waypoint(&mut self, position: (f64, f64)) {
        self.open(ExportKind::Waypoint);
        self.waypoint_position = Some(position);
    }

    pub(super) fn close(&mut self) {
        self.kind = None;
        self.error = None;
        self.overwrite_requested = false;
        self.waypoint_position = None;
    }

    pub(super) fn is_open(&self) -> bool {
        self.kind.is_some()
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn kind(&self) -> Option<ExportKind> {
        self.kind
    }

    pub(super) fn waypoint_position(&self) -> Option<(f64, f64)> {
        self.waypoint_position
    }
    pub(super) fn input(&mut self, text: &str) {
        self.overwrite_requested = false;
        for character in text.chars().filter(|character| !character.is_control()) {
            if self.name.chars().count() >= 64 {
                break;
            }
            self.name.push(character);
        }
        self.error = None;
    }

    pub(super) fn backspace(&mut self) {
        self.overwrite_requested = false;
        self.name.pop();
        self.error = None;
    }

    pub(super) fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }

    pub(super) fn request_overwrite(&mut self) {
        self.overwrite_requested = true;
        self.error = Some("File already exists. Press Overwrite to replace it.".to_string());
    }

    pub(super) fn overwrite_requested(&self) -> bool {
        self.overwrite_requested
    }

    pub(super) fn tick(&mut self, now: Instant) -> bool {
        if self.kind.is_none()
            || now.duration_since(self.last_cursor_toggle) < Duration::from_millis(500)
        {
            return false;
        }
        self.cursor_visible = !self.cursor_visible;
        self.last_cursor_toggle = now;
        true
    }

    pub(super) fn handle_click(&self, x: i32, y: i32) -> Option<ExportDialogResult> {
        let point = Point::new(x, y);
        if self.cancel_button().contains_point(point) {
            Some(ExportDialogResult::Cancel)
        } else if self.export_button().contains_point(point) {
            Some(ExportDialogResult::Submit)
        } else {
            None
        }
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
            Rect::new(panel.x, panel.y + 18, panel.width(), 28),
            TextAlign::Centered,
            Color::WHITE,
        )?;
        draw_text(
            canvas,
            &self.font,
            kind.field_label(),
            Rect::new(panel.x + 20, panel.y + 62, 120, 32),
            TextAlign::Left,
            Color::RGB(235, 235, 235),
        )?;
        let field = Rect::new(panel.x + 140, panel.y + 58, panel.width() - 165, 40);
        canvas.set_draw_color(Color::RGB(235, 238, 242));
        canvas.fill_rect(field)?;
        if !self.name.is_empty() {
            draw_text(
                canvas,
                &self.font,
                &self.name,
                Rect::new(field.x + 8, field.y, field.width() - 16, field.height()),
                TextAlign::Left,
                Color::RGB(25, 30, 35),
            )?;
        }
        if self.cursor_visible {
            let text_width = if self.name.is_empty() {
                0
            } else {
                self.font
                    .size_of(&self.name)
                    .map_err(|error| error.to_string())?
                    .0
            };
            let cursor_x = (field.x + 8 + text_width as i32).min(field.right() - 8);
            canvas.set_draw_color(Color::RGB(25, 30, 35));
            canvas.draw_line(
                Point::new(cursor_x, field.y + 8),
                Point::new(cursor_x, field.bottom() - 8),
            )?;
        }
        draw_text(
            canvas,
            &self.font,
            kind.hint(),
            Rect::new(panel.x + 20, panel.y + 108, panel.width() - 40, 28),
            TextAlign::Left,
            Color::RGB(190, 195, 205),
        )?;
        if let Some(error) = &self.error {
            draw_text(
                canvas,
                &self.font,
                error,
                Rect::new(panel.x + 20, panel.y + 136, panel.width() - 40, 28),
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
        let export = self.export_button();
        canvas.set_draw_color(Color::RGB(55, 120, 75));
        canvas.fill_rect(export)?;
        draw_text(
            canvas,
            &self.font,
            if self.overwrite_requested {
                "Overwrite"
            } else {
                kind.submit_label()
            },
            export,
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

    fn button_rect(&self, export: bool) -> Rect {
        let panel = self.panel();
        let center_x = panel.x + panel.width() as i32 / 2;
        let x = if export {
            center_x + BUTTON_GAP / 2
        } else {
            center_x - BUTTON_WIDTH as i32 - BUTTON_GAP / 2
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

    fn export_button(&self) -> Rect {
        self.button_rect(true)
    }
}
