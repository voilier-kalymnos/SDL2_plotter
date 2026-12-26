use sdl2::gfx::primitives::DrawRenderer;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;
use sdl2::ttf::{Font, Sdl2TtfContext};
use std::f64::consts::TAU;

use crate::boat::BoatState;
use crate::config::{FontConfig, InputSource};
use crate::plugins::gps_speed::CogMode;
use crate::screen::{draw_text, TextAlign};

const PANEL_WIDTH_RATIO: f32 = 0.20;
const BOTTOM_BAR_HEIGHT: u32 = 32;
const TITLE_HEIGHT: u32 = 42;
const POSITION_HEIGHT: u32 = 26;
const STATUS_HEIGHT: u32 = 26;
const METRIC_HEIGHT: u32 = 64;
const METRIC_LABEL_HEIGHT: u32 = 20;
const METRIC_VALUE_TOP: i32 = 24;
const VALUE_FONT_SCALE: u16 = 3;
const BOLD_FONT_FILE: &str = "assets/Montserrat-Bold.ttf";
const VALUE_COLOR: Color = Color::RGB(255, 215, 0);
const ROSE_TOP_GAP: u32 = 12;
const ROSE_DIAMETER_RATIO: f32 = 0.8;
const ROSE_INNER_RADIUS_RATIO: f32 = 0.85;

pub(crate) struct NavigationPanel<'ttf> {
    font: Font<'ttf, 'static>,
    value_font: Font<'ttf, 'static>,
    source_name: String,
}

impl<'ttf> NavigationPanel<'ttf> {
    pub(crate) fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        fonts: &FontConfig,
        _panel_width: u32,
        source: &InputSource,
    ) -> Result<Self, String> {
        let panel = Self {
            font: ttf_context.load_font(&fonts.file, fonts.ui_size)?,
            value_font: ttf_context.load_font(
                BOLD_FONT_FILE,
                fonts.ui_size.saturating_mul(VALUE_FONT_SCALE),
            )?,
            source_name: source_label(source).to_string(),
        };
        Ok(panel)
    }

    pub(crate) fn show(
        &mut self,
        canvas: &mut WindowCanvas,
        screen_width: u32,
        screen_height: u32,
        boat: &BoatState,
        cog_mode: CogMode,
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
        let status = format!(
            "Source: {} - {}",
            self.source_name,
            if boat.source_connected {
                "Connected"
            } else {
                "Disconnected"
            }
        );
        draw_text(
            canvas,
            &self.font,
            &status,
            Rect::new(
                12,
                (top + TITLE_HEIGHT) as i32,
                width.saturating_sub(24),
                STATUS_HEIGHT,
            ),
            TextAlign::Left,
            if boat.source_connected {
                Color::RGB(120, 220, 130)
            } else {
                Color::RGB(240, 150, 120)
            },
        )?;
        draw_text(
            canvas,
            &self.font,
            &format!(
                "Position: {}",
                format_position(boat.position_valid, boat.latitude, boat.longitude,)
            ),
            Rect::new(
                12,
                (top + TITLE_HEIGHT + STATUS_HEIGHT) as i32,
                width.saturating_sub(24),
                POSITION_HEIGHT,
            ),
            TextAlign::Left,
            Color::RGB(120, 220, 130),
        )?;
        let source_separator_y = top + TITLE_HEIGHT + STATUS_HEIGHT + POSITION_HEIGHT + 1;
        canvas.set_draw_color(Color::RGB(100, 110, 125));
        canvas.draw_line(
            Point::new(12, source_separator_y as i32),
            Point::new(width.saturating_sub(12) as i32, source_separator_y as i32),
        )?;
        let half_width = width / 2;
        let metric_width = half_width.saturating_sub(18);
        let metric_top = source_separator_y + 7;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "SOG",
            &format_speed(boat.speed_over_ground),
            Rect::new(12, metric_top as i32, metric_width, METRIC_HEIGHT),
            TextAlign::Left,
        )?;
        draw_text(
            canvas,
            &self.font,
            cog_mode_label(cog_mode),
            Rect::new(
                half_width.saturating_sub(32) as i32,
                (metric_top + 2) as i32,
                64,
                METRIC_LABEL_HEIGHT,
            ),
            TextAlign::Centered,
            VALUE_COLOR,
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
            TextAlign::Right,
        )?;
        let depth_top = metric_top + METRIC_HEIGHT;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "DEPTH",
            &format_depth(boat.depth_below_surface),
            Rect::new(
                12,
                depth_top as i32,
                width.saturating_sub(24),
                METRIC_HEIGHT,
            ),
            TextAlign::Centered,
        )?;
        let depth_separator_y = depth_top + METRIC_HEIGHT + 2;
        canvas.set_draw_color(Color::RGB(100, 110, 125));
        canvas.draw_line(
            Point::new(12, depth_separator_y as i32),
            Point::new(width.saturating_sub(12) as i32, depth_separator_y as i32),
        )?;
        let rose_top = depth_top + METRIC_HEIGHT + ROSE_TOP_GAP;
        draw_wind_rose_static(canvas, &self.font, width, rose_top)?;
        draw_wind_pointer(canvas, width, rose_top, boat.true_wind_angle)?;
        let metric_bottom = rose_top + rose_height(width);
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "TWS",
            &format_wind_speed_option(boat.true_wind_speed),
            Rect::new(12, metric_bottom as i32, metric_width, METRIC_HEIGHT),
            TextAlign::Left,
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
            TextAlign::Right,
        )?;
        let wind_separator_y = metric_bottom + METRIC_HEIGHT + 2;
        canvas.set_draw_color(Color::RGB(100, 110, 125));
        canvas.draw_line(
            Point::new(12, wind_separator_y as i32),
            Point::new(width.saturating_sub(12) as i32, wind_separator_y as i32),
        )?;
        draw_route_summary(
            canvas,
            &self.font,
            &self.value_font,
            route_message,
            wind_separator_y + 10,
            width,
        )?;
        Ok(())
    }
}

fn source_label(source: &InputSource) -> &'static str {
    match source {
        InputSource::Signalk => "Signal K",
        InputSource::Nmea0183 => "NMEA 0183",
        InputSource::Usb => "USB GPS",
        InputSource::Gpsd => "GPSD",
        InputSource::Nmea2k => "NMEA 2000",
        InputSource::Unknown(_) => "Unknown",
    }
}

fn cog_mode_label(mode: CogMode) -> &'static str {
    match mode {
        CogMode::Direct => "DIRECT",
        CogMode::Fast => "FAST",
        CogMode::Slow => "SLOW",
    }
}

fn draw_metric(
    canvas: &mut WindowCanvas,
    label_font: &Font,
    value_font: &Font,
    label: &str,
    value: &str,
    area: Rect,
    align: TextAlign,
) -> Result<(), String> {
    draw_text(
        canvas,
        label_font,
        label,
        Rect::new(area.x, area.y, area.width(), METRIC_LABEL_HEIGHT),
        align,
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
        align,
        VALUE_COLOR,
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
                VALUE_COLOR,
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
            VALUE_COLOR,
        )?;
    }
    Ok(())
}

fn draw_wind_rose_static(
    canvas: &mut WindowCanvas,
    font: &Font,
    panel_width: u32,
    top: u32,
) -> Result<(), String> {
    let radius = rose_radius(panel_width);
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
    let inner_radius = (f32::from(r) * ROSE_INNER_RADIUS_RATIO).round() as i16;
    let grid = Color::RGB(150, 160, 175);
    canvas.filled_circle(cx, cy, r, crate::screen::gfx(Color::RGB(70, 80, 95)))?;
    canvas.filled_circle(
        cx,
        cy,
        inner_radius,
        crate::screen::gfx(Color::RGB(25, 30, 38)),
    )?;
    canvas.circle(cx, cy, r, crate::screen::gfx(grid))?;
    canvas.circle(
        cx,
        cy,
        inner_radius,
        crate::screen::gfx(Color::RGB(80, 90, 105)),
    )?;
    for degrees in (0..360).step_by(10) {
        let angle = f64::from(degrees).to_radians();
        let inner_radius = if degrees % 30 == 0 {
            radius - 11
        } else {
            radius - 6
        };
        let outer_x = center_x + (angle.sin() * f64::from(radius)).round() as i32;
        let outer_y = center_y - (angle.cos() * f64::from(radius)).round() as i32;
        let inner_x = center_x + (angle.sin() * f64::from(inner_radius)).round() as i32;
        let inner_y = center_y - (angle.cos() * f64::from(inner_radius)).round() as i32;
        let (Some((x1, y1)), Some((x2, y2))) = (to_i16(inner_x, inner_y), to_i16(outer_x, outer_y))
        else {
            continue;
        };
        canvas.line(x1, y1, x2, y2, crate::screen::gfx(grid))?;

        if degrees % 30 == 0 {
            let label_radius = radius + 8;
            let label_x = center_x + (angle.sin() * f64::from(label_radius)).round() as i32;
            let label_y = center_y - (angle.cos() * f64::from(label_radius)).round() as i32;
            let label_degrees = if degrees > 180 {
                degrees - 360
            } else {
                degrees
            };
            draw_text(
                canvas,
                font,
                &label_degrees.to_string(),
                Rect::new(label_x - 18, label_y - 11, 36, 22),
                TextAlign::Centered,
                Color::WHITE,
            )?;
        }
    }
    Ok(())
}

fn draw_wind_pointer(
    canvas: &mut WindowCanvas,
    panel_width: u32,
    top: u32,
    angle: Option<f64>,
) -> Result<(), String> {
    let radius = rose_radius(panel_width);
    if radius < 20 {
        return Ok(());
    }
    let center_x = panel_width as i32 / 2;
    let center_y = top as i32 + radius + 24;
    let Some((cx, cy)) = to_i16(center_x, center_y) else {
        return Ok(());
    };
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

fn rose_height(panel_width: u32) -> u32 {
    let radius = rose_radius(panel_width);
    (radius.max(0) as u32) * 2 + 52
}

fn rose_radius(panel_width: u32) -> i32 {
    (panel_width as f32 * ROSE_DIAMETER_RATIO / 2.0).round() as i32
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

fn format_depth(depth_m: Option<f64>) -> String {
    depth_m.map_or_else(|| "--".into(), |depth| format!("{depth:.1} m"))
}

fn format_angle(angle: Option<f64>) -> String {
    angle.map_or_else(
        || "--".into(),
        |radians| format!("{:.0}°", radians.to_degrees().rem_euclid(360.0)),
    )
}

fn format_position(position_valid: bool, latitude: f64, longitude: f64) -> String {
    if !position_valid || !crate::geo_data::valid_position((longitude, latitude)) {
        return "--".into();
    }

    format!(
        "{} {}",
        format_coordinate(latitude, 2, 'N', 'S'),
        format_coordinate(longitude, 3, 'E', 'W')
    )
}

fn format_coordinate(value: f64, degree_width: usize, positive: char, negative: char) -> String {
    let hemisphere = if value.is_sign_negative() {
        negative
    } else {
        positive
    };
    let total_seconds = value.abs() * 3600.0;
    let mut degrees = (total_seconds / 3600.0).floor() as u32;
    let mut minutes = ((total_seconds - f64::from(degrees) * 3600.0) / 60.0).floor() as u32;
    let mut seconds = total_seconds - f64::from(degrees) * 3600.0 - f64::from(minutes) * 60.0;
    seconds = (seconds * 10.0).round() / 10.0;
    if seconds >= 60.0 {
        seconds = 0.0;
        minutes += 1;
    }
    if minutes >= 60 {
        minutes = 0;
        degrees += 1;
    }

    format!("{degrees:0degree_width$}°{minutes:02}′{seconds:04.1}″ {hemisphere}")
}

#[cfg(test)]
mod tests {
    use super::format_position;

    #[test]
    fn formats_position_as_latitude_then_longitude_with_hemispheres() {
        assert_eq!(
            format_position(true, 36.95, 26.98),
            "36°57′00.0″ N 026°58′48.0″ E"
        );
    }

    #[test]
    fn formats_west_and_south_positions() {
        assert_eq!(
            format_position(true, -33.5, -70.5),
            "33°30′00.0″ S 070°30′00.0″ W"
        );
    }

    #[test]
    fn formats_invalid_positions_with_placeholder() {
        assert_eq!(format_position(false, 36.95, 26.98), "--");
        assert_eq!(format_position(true, 91.0, 26.98), "--");
    }
}
