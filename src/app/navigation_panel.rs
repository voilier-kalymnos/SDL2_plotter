use sdl2::gfx::primitives::DrawRenderer;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;
use sdl2::ttf::{Font, Sdl2TtfContext};
use std::f64::consts::TAU;

use crate::boat::BoatState;
use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};

const PANEL_WIDTH_RATIO: f32 = 0.25;
const BOTTOM_BAR_HEIGHT: u32 = 32;
const TITLE_HEIGHT: u32 = 42;
const METRIC_HEIGHT: u32 = 64;
const METRIC_LABEL_HEIGHT: u32 = 20;
const METRIC_VALUE_TOP: i32 = 24;
const VALUE_FONT_SCALE: u16 = 3;
const ROSE_TOP_GAP: u32 = 12;
const ROSE_RADIUS: i32 = 120;

pub(super) struct NavigationPanel<'ttf> {
    font: Font<'ttf, 'static>,
    value_font: Font<'ttf, 'static>,
}

impl<'ttf> NavigationPanel<'ttf> {
    pub(super) fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        fonts: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf_context.load_font(&fonts.file, fonts.ui_size)?,
            value_font: ttf_context
                .load_font(&fonts.file, fonts.ui_size.saturating_mul(VALUE_FONT_SCALE))?,
        })
    }

    pub(super) fn show(
        &self,
        canvas: &mut WindowCanvas,
        screen_width: u32,
        screen_height: u32,
        boat: &BoatState,
        route_message: &str,
    ) -> Result<(), String> {
        let width = (screen_width as f32 * PANEL_WIDTH_RATIO) as u32;
        let top = crate::topbar::HEIGHT;
        let panel = Rect::new(
            0,
            top as i32,
            width,
            screen_height.saturating_sub(top + BOTTOM_BAR_HEIGHT),
        );

        canvas.set_draw_color(Color::RGBA(25, 30, 38, 235));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(150, 160, 175));
        canvas.draw_rect(panel)?;
        canvas.set_draw_color(Color::RGB(70, 80, 95));
        canvas.fill_rect(Rect::new(0, top as i32, width, TITLE_HEIGHT))?;
        draw_text(
            canvas,
            &self.font,
            "Navigation",
            Rect::new(
                12,
                top as i32 + 6,
                width.saturating_sub(24),
                TITLE_HEIGHT - 12,
            ),
            TextAlign::Left,
            Color::WHITE,
        )?;
        let half_width = width / 2;
        let metric_width = half_width.saturating_sub(18);
        let metric_top = top + TITLE_HEIGHT + 4;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "SOG",
            &format_speed(boat.speed_over_ground),
            Rect::new(12, metric_top as i32, metric_width, METRIC_HEIGHT),
        )?;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "COG",
            &format_angle(boat.position_valid.then_some(boat.course_over_ground)),
            Rect::new(
                half_width as i32 + 6,
                metric_top as i32,
                metric_width,
                METRIC_HEIGHT,
            ),
        )?;
        let rose_top = metric_top + METRIC_HEIGHT + ROSE_TOP_GAP;
        draw_wind_rose(canvas, &self.font, width, rose_top, boat.true_wind_angle)?;
        let metric_bottom = rose_top + (ROSE_RADIUS as u32 * 2) + 52;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "TWS",
            &format_wind_speed_option(boat.true_wind_speed),
            Rect::new(12, metric_bottom as i32, metric_width, METRIC_HEIGHT),
        )?;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "GUST",
            &format_wind_speed_option(boat.true_wind_speed_max),
            Rect::new(
                half_width as i32 + 6,
                metric_bottom as i32,
                metric_width,
                METRIC_HEIGHT,
            ),
        )?;
        let separator_y = metric_bottom + METRIC_HEIGHT + 2;
        canvas.set_draw_color(Color::RGB(100, 110, 125));
        canvas.draw_line(
            Point::new(12, separator_y as i32),
            Point::new(width.saturating_sub(12) as i32, separator_y as i32),
        )?;
        draw_route_summary(
            canvas,
            &self.font,
            &self.value_font,
            route_message,
            separator_y + 10,
            width,
        )?;
        Ok(())
    }
}

fn draw_metric(
    canvas: &mut WindowCanvas,
    label_font: &Font,
    value_font: &Font,
    label: &str,
    value: &str,
    area: Rect,
) -> Result<(), String> {
    draw_text(
        canvas,
        label_font,
        label,
        Rect::new(area.x, area.y, area.width(), METRIC_LABEL_HEIGHT),
        TextAlign::Left,
        Color::RGB(180, 190, 205),
    )?;
    draw_text(
        canvas,
        value_font,
        value,
        Rect::new(
            area.x,
            area.y + METRIC_VALUE_TOP,
            area.width(),
            area.height().saturating_sub(METRIC_VALUE_TOP as u32),
        ),
        TextAlign::Left,
        Color::WHITE,
    )
}

fn draw_route_summary(
    canvas: &mut WindowCanvas,
    label_font: &Font,
    value_font: &Font,
    message: &str,
    top: u32,
    width: u32,
) -> Result<(), String> {
    let (title, values): (&str, Vec<&str>) =
        if let Some((title, values)) = message.split_once(" :  ") {
            (title, values.split(" / ").collect())
        } else if let Some((_, value)) = message.split_once(" : ") {
            ("Route", vec![value])
        } else {
            ("Route", vec![message])
        };
    draw_text(
        canvas,
        label_font,
        title,
        Rect::new(12, top as i32, width.saturating_sub(24), 22),
        TextAlign::Left,
        Color::RGB(180, 190, 205),
    )?;
    for (index, line) in values.iter().enumerate() {
        if index == 0 {
            draw_text(
                canvas,
                value_font,
                line,
                Rect::new(12, (top + 22) as i32, width.saturating_sub(24), 44),
                TextAlign::Left,
                Color::WHITE,
            )?;
            continue;
        }
        let (label, value) = line.split_once(" : ").unwrap_or(("", line));
        let row_top = top + 66 + (index as u32 - 1) * 66;
        draw_text(
            canvas,
            label_font,
            if label == "DTD" {
                "Distance to destination"
            } else {
                label
            },
            Rect::new(12, row_top as i32, width.saturating_sub(24), 22),
            TextAlign::Left,
            Color::RGB(180, 190, 205),
        )?;
        draw_text(
            canvas,
            value_font,
            value,
            Rect::new(12, (row_top + 22) as i32, width.saturating_sub(24), 44),
            TextAlign::Left,
            Color::WHITE,
        )?;
    }
    Ok(())
}

fn draw_wind_rose(
    canvas: &mut WindowCanvas,
    font: &Font,
    panel_width: u32,
    top: u32,
    angle: Option<f64>,
) -> Result<(), String> {
    let radius = ROSE_RADIUS.min(panel_width.saturating_sub(40) as i32 / 2);
    if radius < 20 {
        return Ok(());
    }
    let center_x = panel_width as i32 / 2;
    let center_y = top as i32 + radius + 24;
    let Some((cx, cy)) = to_i16(center_x, center_y) else {
        return Ok(());
    };
    let Ok(r) = i16::try_from(radius) else {
        return Ok(());
    };
    let grid = Color::RGB(150, 160, 175);
    canvas.circle(cx, cy, r, crate::screen::gfx(grid))?;
    canvas.circle(cx, cy, r / 2, crate::screen::gfx(Color::RGB(80, 90, 105)))?;
    for direction in [0.0, std::f64::consts::FRAC_PI_2] {
        let dx = (direction.sin() * f64::from(radius)).round() as i32;
        let dy = (direction.cos() * f64::from(radius)).round() as i32;
        let Some((x1, y1)) = to_i16(center_x - dx, center_y + dy) else {
            continue;
        };
        let Some((x2, y2)) = to_i16(center_x + dx, center_y - dy) else {
            continue;
        };
        canvas.line(x1, y1, x2, y2, crate::screen::gfx(grid))?;
    }
    draw_text(
        canvas,
        font,
        "0",
        Rect::new(center_x - 8, top as i32, 16, 22),
        TextAlign::Centered,
        Color::WHITE,
    )?;
    draw_text(
        canvas,
        font,
        "90",
        Rect::new(center_x + radius - 4, center_y - 11, 28, 22),
        TextAlign::Left,
        Color::WHITE,
    )?;
    draw_text(
        canvas,
        font,
        "180",
        Rect::new(center_x - 18, center_y + radius - 4, 36, 22),
        TextAlign::Centered,
        Color::WHITE,
    )?;
    draw_text(
        canvas,
        font,
        "270",
        Rect::new(center_x - radius - 30, center_y - 11, 28, 22),
        TextAlign::Left,
        Color::WHITE,
    )?;
    if let Some(angle) = angle.filter(|angle| angle.is_finite()) {
        let angle = angle.rem_euclid(TAU);
        let end_x = center_x + (angle.sin() * f64::from(radius - 10)).round() as i32;
        let end_y = center_y - (angle.cos() * f64::from(radius - 10)).round() as i32;
        if let Some((x, y)) = to_i16(end_x, end_y) {
            canvas.thick_line(cx, cy, x, y, 3, crate::screen::gfx(Color::YELLOW))?;
            canvas.filled_circle(x, y, 4, crate::screen::gfx(Color::YELLOW))?;
        }
    } else {
        canvas.circle(cx, cy, 5, crate::screen::gfx(Color::RGB(120, 120, 120)))?;
    }
    Ok(())
}

fn to_i16(x: i32, y: i32) -> Option<(i16, i16)> {
    Some((i16::try_from(x).ok()?, i16::try_from(y).ok()?))
}

fn format_speed(speed_mps: f64) -> String {
    format!("{:.1} kn", speed_mps * 3600.0 / 1852.0)
}

fn format_wind_speed_option(speed_mps: Option<f64>) -> String {
    speed_mps.map_or_else(
        || "--".into(),
        |speed| format!("{:.0} kn", speed * 3600.0 / 1852.0),
    )
}

fn format_angle(angle: Option<f64>) -> String {
    angle.map_or_else(
        || "--".into(),
        |radians| format!("{:.0}°", radians.to_degrees().rem_euclid(360.0)),
    )
}
