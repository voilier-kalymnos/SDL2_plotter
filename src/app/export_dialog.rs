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
    CreateWaypoint,
}

impl ExportKind {
    fn title(self) -> &'static str {
        match self {
            Self::Route => "Export route",
            Self::Track => "Export track",
            Self::Waypoints => "Export waypoints",
            Self::Waypoint => "Name waypoint",
            Self::CreateWaypoint => "New waypoint",
        }
    }

    fn field_label(self) -> &'static str {
        match self {
            Self::Waypoint => "Waypoint name",
            Self::CreateWaypoint => "Name",
            _ => "File name",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Waypoint => "Enter a name for this waypoint",
            Self::CreateWaypoint => {
                "Coordinates: DMS or DDM, for example 1°14'4.2\" W or 1 14.070 W"
            }
            Self::Route | Self::Track | Self::Waypoints => {
                "Saved in export/ with the .gpx extension"
            }
        }
    }

    fn submit_label(self) -> &'static str {
        match self {
            Self::Waypoint => "Save",
            Self::CreateWaypoint => "Save",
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
    longitude_degrees: String,
    longitude_minutes: String,
    longitude_seconds: String,
    latitude_degrees: String,
    latitude_minutes: String,
    latitude_seconds: String,
    longitude_east: bool,
    latitude_north: bool,
    coordinate_format: CoordinateFormat,
    focused_field: WaypointField,
    cursor_visible: bool,
    last_cursor_toggle: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CoordinateFormat {
    Dms,
    Ddm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaypointField {
    Name,
    LongitudeDegrees,
    LongitudeMinutes,
    LongitudeSeconds,
    LatitudeDegrees,
    LatitudeMinutes,
    LatitudeSeconds,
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
            longitude_degrees: String::new(),
            longitude_minutes: String::new(),
            longitude_seconds: String::new(),
            latitude_degrees: String::new(),
            latitude_minutes: String::new(),
            latitude_seconds: String::new(),
            longitude_east: true,
            latitude_north: true,
            coordinate_format: CoordinateFormat::Dms,
            focused_field: WaypointField::Name,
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
        self.longitude_degrees.clear();
        self.longitude_minutes.clear();
        self.longitude_seconds.clear();
        self.latitude_degrees.clear();
        self.latitude_minutes.clear();
        self.latitude_seconds.clear();
        self.longitude_east = true;
        self.latitude_north = true;
        self.coordinate_format = CoordinateFormat::Dms;
        self.focused_field = WaypointField::Name;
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
    pub(super) fn coordinates(&self) -> Result<(f64, f64), String> {
        let longitude = self.coordinate(
            &self.longitude_degrees,
            &self.longitude_minutes,
            &self.longitude_seconds,
            180.0,
            self.longitude_east,
        )?;
        let latitude = self.coordinate(
            &self.latitude_degrees,
            &self.latitude_minutes,
            &self.latitude_seconds,
            90.0,
            self.latitude_north,
        )?;
        Ok((longitude, latitude))
    }
    fn coordinate(
        &self,
        degrees: &str,
        minutes: &str,
        seconds: &str,
        maximum: f64,
        positive: bool,
    ) -> Result<f64, String> {
        parse_coordinate_parts(
            degrees,
            minutes,
            seconds,
            self.coordinate_format,
            maximum,
            positive,
        )
    }
    pub(super) fn input(&mut self, text: &str) {
        self.overwrite_requested = false;
        for character in text.chars().filter(|character| !character.is_control()) {
            let field = match self.kind {
                Some(ExportKind::CreateWaypoint) => match self.focused_field {
                    WaypointField::Name => &mut self.name,
                    WaypointField::LongitudeDegrees => &mut self.longitude_degrees,
                    WaypointField::LongitudeMinutes => &mut self.longitude_minutes,
                    WaypointField::LongitudeSeconds => &mut self.longitude_seconds,
                    WaypointField::LatitudeDegrees => &mut self.latitude_degrees,
                    WaypointField::LatitudeMinutes => &mut self.latitude_minutes,
                    WaypointField::LatitudeSeconds => &mut self.latitude_seconds,
                },
                _ => &mut self.name,
            };
            if field.chars().count() >= 64 {
                break;
            }
            field.push(character);
        }
        self.error = None;
    }

    pub(super) fn backspace(&mut self) {
        self.overwrite_requested = false;
        match self.kind {
            Some(ExportKind::CreateWaypoint) => match self.focused_field {
                WaypointField::Name => self.name.pop(),
                WaypointField::LongitudeDegrees => self.longitude_degrees.pop(),
                WaypointField::LongitudeMinutes => self.longitude_minutes.pop(),
                WaypointField::LongitudeSeconds => self.longitude_seconds.pop(),
                WaypointField::LatitudeDegrees => self.latitude_degrees.pop(),
                WaypointField::LatitudeMinutes => self.latitude_minutes.pop(),
                WaypointField::LatitudeSeconds => self.latitude_seconds.pop(),
            },
            _ => self.name.pop(),
        };
        self.error = None;
    }

    pub(super) fn next_field(&mut self) {
        if self.kind != Some(ExportKind::CreateWaypoint) {
            return;
        }
        self.focused_field = next_waypoint_field(self.focused_field, self.coordinate_format);
    }

    fn select_format(&mut self, format: CoordinateFormat) {
        self.coordinate_format = format;
        if format == CoordinateFormat::Ddm {
            self.focused_field = match self.focused_field {
                WaypointField::LongitudeSeconds => WaypointField::LongitudeMinutes,
                WaypointField::LatitudeSeconds => WaypointField::LatitudeMinutes,
                field => field,
            };
        }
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

    pub(super) fn handle_click(&mut self, x: i32, y: i32) -> Option<ExportDialogResult> {
        let point = Point::new(x, y);
        if self.cancel_button().contains_point(point) {
            Some(ExportDialogResult::Cancel)
        } else if self.export_button().contains_point(point) {
            Some(ExportDialogResult::Submit)
        } else if self.kind == Some(ExportKind::CreateWaypoint) {
            if self.field_rect(WaypointField::Name).contains_point(point) {
                self.focused_field = WaypointField::Name;
            } else if let Some(field) = visible_fields(self.coordinate_format)
                .into_iter()
                .find(|field| self.field_rect(*field).contains_point(point))
            {
                self.focused_field = field;
            } else if self.hemisphere_button(false, true).contains_point(point) {
                self.longitude_east = true;
            } else if self.hemisphere_button(false, false).contains_point(point) {
                self.longitude_east = false;
            } else if self.hemisphere_button(true, true).contains_point(point) {
                self.latitude_north = true;
            } else if self.hemisphere_button(true, false).contains_point(point) {
                self.latitude_north = false;
            } else if self
                .format_button(CoordinateFormat::Dms)
                .contains_point(point)
            {
                self.select_format(CoordinateFormat::Dms);
            } else if self
                .format_button(CoordinateFormat::Ddm)
                .contains_point(point)
            {
                self.select_format(CoordinateFormat::Ddm);
            }
            None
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
        self.draw_field(canvas, WaypointField::Name)?;
        if kind == ExportKind::CreateWaypoint {
            for (label, fields) in [
                (
                    "Longitude",
                    [
                        WaypointField::LongitudeDegrees,
                        WaypointField::LongitudeMinutes,
                        WaypointField::LongitudeSeconds,
                    ],
                ),
                (
                    "Latitude",
                    [
                        WaypointField::LatitudeDegrees,
                        WaypointField::LatitudeMinutes,
                        WaypointField::LatitudeSeconds,
                    ],
                ),
            ] {
                let first = self.field_rect(fields[0]);
                draw_text(
                    canvas,
                    &self.font,
                    label,
                    Rect::new(panel.x + 20, first.y, 105, 28),
                    TextAlign::Left,
                    Color::RGB(235, 235, 235),
                )?;
                for (index, field) in fields.into_iter().enumerate() {
                    if self.coordinate_format == CoordinateFormat::Dms || index < 2 {
                        self.draw_field(canvas, field)?;
                    }
                }
                let north_or_east = if label == "Longitude" {
                    self.longitude_east
                } else {
                    self.latitude_north
                };
                for (positive, text) in [
                    (true, if label == "Longitude" { "E" } else { "N" }),
                    (false, if label == "Longitude" { "W" } else { "S" }),
                ] {
                    let button = self.hemisphere_button(label == "Latitude", positive);
                    canvas.set_draw_color(if north_or_east == positive {
                        Color::RGB(55, 120, 75)
                    } else {
                        Color::RGB(90, 98, 110)
                    });
                    canvas.fill_rect(button)?;
                    draw_text(
                        canvas,
                        &self.font,
                        text,
                        button,
                        TextAlign::Centered,
                        Color::WHITE,
                    )?;
                }
            }
            draw_text(
                canvas,
                &self.font,
                "Format",
                Rect::new(panel.x + 20, panel.y + 310, 105, 28),
                TextAlign::Left,
                Color::RGB(235, 235, 235),
            )?;
            for (format, label) in [
                (CoordinateFormat::Dms, "DMS"),
                (CoordinateFormat::Ddm, "DDM"),
            ] {
                let button = self.format_button(format);
                canvas.set_draw_color(if self.coordinate_format == format {
                    Color::RGB(55, 120, 75)
                } else {
                    Color::RGB(90, 98, 110)
                });
                canvas.fill_rect(button)?;
                draw_text(
                    canvas,
                    &self.font,
                    label,
                    button,
                    TextAlign::Centered,
                    Color::WHITE,
                )?;
            }
        }
        draw_text(
            canvas,
            &self.font,
            kind.hint(),
            Rect::new(
                panel.x + 20,
                panel.y
                    + if kind == ExportKind::CreateWaypoint {
                        350
                    } else {
                        108
                    },
                panel.width() - 40,
                28,
            ),
            TextAlign::Left,
            Color::RGB(190, 195, 205),
        )?;
        if let Some(error) = &self.error {
            draw_text(
                canvas,
                &self.font,
                error,
                Rect::new(
                    panel.x + 20,
                    panel.y
                        + if kind == ExportKind::CreateWaypoint {
                            378
                        } else {
                            136
                        },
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
        let height = self
            .screen_height
            .min(if self.kind == Some(ExportKind::CreateWaypoint) {
                450
            } else {
                PANEL_HEIGHT
            });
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

    fn field_rect(&self, field: WaypointField) -> Rect {
        let panel = self.panel();
        let (y, x, width) = match field {
            WaypointField::Name => (panel.y + 58, panel.x + 140, panel.width() - 165),
            WaypointField::LongitudeDegrees | WaypointField::LatitudeDegrees => (
                panel.y
                    + if matches!(field, WaypointField::LongitudeDegrees) {
                        108
                    } else {
                        208
                    },
                panel.x + 140,
                58,
            ),
            WaypointField::LongitudeMinutes | WaypointField::LatitudeMinutes => (
                panel.y
                    + if matches!(field, WaypointField::LongitudeMinutes) {
                        108
                    } else {
                        208
                    },
                panel.x + 205,
                58,
            ),
            WaypointField::LongitudeSeconds | WaypointField::LatitudeSeconds => (
                panel.y
                    + if matches!(field, WaypointField::LongitudeSeconds) {
                        108
                    } else {
                        208
                    },
                panel.x + 270,
                72,
            ),
        };
        Rect::new(x, y, width, 36)
    }

    fn format_button(&self, format: CoordinateFormat) -> Rect {
        let panel = self.panel();
        let x = panel.x
            + if format == CoordinateFormat::Dms {
                140
            } else {
                250
            };
        Rect::new(x, panel.y + 310, 100, 32)
    }

    fn hemisphere_button(&self, latitude: bool, positive: bool) -> Rect {
        let panel = self.panel();
        let y = panel.y + if latitude { 208 } else { 108 };
        let x = panel.x + if positive { 355 } else { 410 };
        Rect::new(x, y, 48, 36)
    }

    fn draw_field(&self, canvas: &mut WindowCanvas, field: WaypointField) -> Result<(), String> {
        let value = self.field_value(field);
        let field_rect = self.field_rect(field);
        canvas.set_draw_color(Color::RGB(235, 238, 242));
        canvas.fill_rect(field_rect)?;
        if !value.is_empty() {
            draw_text(
                canvas,
                &self.font,
                value,
                Rect::new(
                    field_rect.x + 8,
                    field_rect.y,
                    field_rect.width() - 16,
                    field_rect.height(),
                ),
                TextAlign::Left,
                Color::RGB(25, 30, 35),
            )?;
        }
        if self.focused_field == field {
            canvas.set_draw_color(Color::RGB(55, 120, 75));
            canvas.draw_rect(field_rect)?;
            if self.cursor_visible {
                let text_width = self
                    .font
                    .size_of(value)
                    .map_err(|error| error.to_string())?
                    .0;
                let cursor_x = (field_rect.x + 8 + text_width as i32).min(field_rect.right() - 8);
                canvas.set_draw_color(Color::RGB(25, 30, 35));
                canvas.draw_line(
                    Point::new(cursor_x, field_rect.y + 8),
                    Point::new(cursor_x, field_rect.bottom() - 8),
                )?;
            }
        }
        Ok(())
    }

    fn field_value(&self, field: WaypointField) -> &str {
        match field {
            WaypointField::Name => &self.name,
            WaypointField::LongitudeDegrees => &self.longitude_degrees,
            WaypointField::LongitudeMinutes => &self.longitude_minutes,
            WaypointField::LongitudeSeconds => &self.longitude_seconds,
            WaypointField::LatitudeDegrees => &self.latitude_degrees,
            WaypointField::LatitudeMinutes => &self.latitude_minutes,
            WaypointField::LatitudeSeconds => &self.latitude_seconds,
        }
    }
}

fn visible_fields(format: CoordinateFormat) -> Vec<WaypointField> {
    match format {
        CoordinateFormat::Dms => vec![
            WaypointField::Name,
            WaypointField::LongitudeDegrees,
            WaypointField::LongitudeMinutes,
            WaypointField::LongitudeSeconds,
            WaypointField::LatitudeDegrees,
            WaypointField::LatitudeMinutes,
            WaypointField::LatitudeSeconds,
        ],
        CoordinateFormat::Ddm => vec![
            WaypointField::Name,
            WaypointField::LongitudeDegrees,
            WaypointField::LongitudeMinutes,
            WaypointField::LatitudeDegrees,
            WaypointField::LatitudeMinutes,
        ],
    }
}

fn next_waypoint_field(current: WaypointField, format: CoordinateFormat) -> WaypointField {
    let fields = visible_fields(format);
    let index = fields
        .iter()
        .position(|field| *field == current)
        .unwrap_or(0);
    fields[(index + 1) % fields.len()]
}

fn parse_coordinate_parts(
    degrees: &str,
    minutes: &str,
    seconds: &str,
    format: CoordinateFormat,
    maximum: f64,
    positive: bool,
) -> Result<f64, String> {
    let degrees = degrees
        .trim()
        .parse::<f64>()
        .map_err(|_| "Invalid degrees".to_string())?;
    let minutes = minutes
        .trim()
        .parse::<f64>()
        .map_err(|_| "Invalid minutes".to_string())?;
    let seconds = if format == CoordinateFormat::Dms {
        seconds
            .trim()
            .parse::<f64>()
            .map_err(|_| "Invalid seconds".to_string())?
    } else {
        0.0
    };
    if !degrees.is_finite()
        || !minutes.is_finite()
        || !seconds.is_finite()
        || degrees < 0.0
        || degrees > maximum
        || !(0.0..60.0).contains(&minutes)
        || !(0.0..60.0).contains(&seconds)
        || (degrees == maximum && (minutes != 0.0 || seconds != 0.0))
    {
        return Err("Coordinate is outside its valid range".to_string());
    }
    let numeric = match format {
        CoordinateFormat::Dms => degrees.abs() + minutes / 60.0 + seconds / 3600.0,
        CoordinateFormat::Ddm => degrees.abs() + minutes / 60.0,
    };
    Ok(if positive { numeric } else { -numeric })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_degrees_minutes_seconds() {
        assert_eq!(
            parse_coordinate_parts("1", "14", "4.2", CoordinateFormat::Dms, 180.0, false).unwrap(),
            -(1.0 + 14.0 / 60.0 + 4.2 / 3600.0)
        );
    }

    #[test]
    fn parses_degrees_and_decimal_minutes() {
        let value =
            parse_coordinate_parts("1", "14.070", "", CoordinateFormat::Ddm, 180.0, false).unwrap();
        assert!((value + 1.2345).abs() < 1e-10);
        assert!(parse_coordinate_parts("91", "0", "", CoordinateFormat::Ddm, 90.0, true).is_err());
    }

    #[test]
    fn waypoint_tab_order_contains_only_visible_coordinate_fields() {
        assert_eq!(
            visible_fields(CoordinateFormat::Dms),
            vec![
                WaypointField::Name,
                WaypointField::LongitudeDegrees,
                WaypointField::LongitudeMinutes,
                WaypointField::LongitudeSeconds,
                WaypointField::LatitudeDegrees,
                WaypointField::LatitudeMinutes,
                WaypointField::LatitudeSeconds,
            ]
        );
        assert_eq!(
            visible_fields(CoordinateFormat::Ddm),
            vec![
                WaypointField::Name,
                WaypointField::LongitudeDegrees,
                WaypointField::LongitudeMinutes,
                WaypointField::LatitudeDegrees,
                WaypointField::LatitudeMinutes,
            ]
        );
        assert_eq!(
            next_waypoint_field(WaypointField::Name, CoordinateFormat::Dms),
            WaypointField::LongitudeDegrees
        );
        assert_eq!(
            next_waypoint_field(WaypointField::LatitudeSeconds, CoordinateFormat::Dms),
            WaypointField::Name
        );
        assert_eq!(
            next_waypoint_field(WaypointField::LongitudeMinutes, CoordinateFormat::Ddm),
            WaypointField::LatitudeDegrees
        );
        assert_eq!(
            next_waypoint_field(WaypointField::LatitudeMinutes, CoordinateFormat::Ddm),
            WaypointField::Name
        );
    }
}
