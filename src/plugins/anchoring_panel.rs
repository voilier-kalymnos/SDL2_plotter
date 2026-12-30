use crate::boat::BoatState;
use crate::config::{FontConfig, InputSource};
use crate::screen::{draw_text, TextAlign};
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};

const WIDTH_RATIO: f32 = 0.28;
const TOP: u32 = crate::topbar::HEIGHT;
const BOTTOM: u32 = 32;

pub(crate) struct AnchoringPanel<'ttf> {
    font: Font<'ttf, 'static>,
    source_name: &'static str,
}

impl<'ttf> AnchoringPanel<'ttf> {
    pub(crate) fn new(
        ttf: &'ttf Sdl2TtfContext,
        fonts: &FontConfig,
        source: &InputSource,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf.load_font(&fonts.file, fonts.ui_size)?,
            source_name: source_label(source),
        })
    }

    // The panel receives independent live values so it stays SDL-only.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn show(
        &self,
        canvas: &mut WindowCanvas,
        width: u32,
        height: u32,
        boat: &BoatState,
        distance_m: Option<f64>,
        chain_m: f64,
        alarm: bool,
        alarm_enabled: bool,
        trace_enabled: bool,
    ) -> Result<(), String> {
        let panel_width = (width as f32 * WIDTH_RATIO) as u32;
        let panel = Rect::new(
            0,
            TOP as i32,
            panel_width,
            height.saturating_sub(TOP + BOTTOM),
        );
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(25, 30, 38, 240));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(150, 160, 175));
        canvas.draw_rect(panel)?;
        canvas.set_draw_color(Color::RGB(70, 80, 95));
        canvas.fill_rect(Rect::new(0, TOP as i32, panel_width, 42))?;

        let row = |index: u32| {
            Rect::new(
                12,
                (TOP + 48 + index * 32) as i32,
                panel_width.saturating_sub(24),
                28,
            )
        };
        draw_text(
            canvas,
            &self.font,
            "Mouillage",
            row(0),
            TextAlign::Left,
            Color::WHITE,
        )?;
        draw_text(
            canvas,
            &self.font,
            &format!(
                "Source: {} - {}",
                self.source_name,
                if boat.source_connected {
                    "Connected"
                } else {
                    "Disconnected"
                }
            ),
            row(1),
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
                "Distance : {}",
                distance_m.map_or_else(|| "--".into(), |d| format!("{d:.1} m"))
            ),
            row(2),
            TextAlign::Left,
            if alarm {
                Color::RGB(255, 100, 80)
            } else {
                Color::WHITE
            },
        )?;
        draw_text(
            canvas,
            &self.font,
            &format!("Chaîne / rayon : {chain_m:.0} m"),
            row(3),
            TextAlign::Left,
            Color::WHITE,
        )?;
        draw_text(
            canvas,
            &self.font,
            if alarm {
                "ALARME DE DÉRIVE"
            } else if alarm_enabled {
                "Alarme : active"
            } else {
                "Alarme : inactive"
            },
            row(4),
            TextAlign::Left,
            if alarm {
                Color::RGB(255, 100, 80)
            } else {
                Color::RGB(180, 200, 210)
            },
        )?;
        draw_text(
            canvas,
            &self.font,
            &format!(
                "Trace : {}",
                if trace_enabled { "active" } else { "inactive" }
            ),
            row(5),
            TextAlign::Left,
            Color::RGB(180, 190, 205),
        )?;
        draw_text(
            canvas,
            &self.font,
            &format!(
                "Vent : {} / {}",
                format_wind(boat.true_wind_speed),
                format_wind_angle(boat.true_wind_angle)
            ),
            row(6),
            TextAlign::Left,
            Color::RGB(180, 190, 205),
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

fn format_wind(speed: Option<f64>) -> String {
    speed.map_or_else(
        || "--".into(),
        |mps| format!("{:.1} kn", mps * 3600.0 / 1852.0),
    )
}

fn format_wind_angle(angle: Option<f64>) -> String {
    angle.map_or_else(
        || "--".into(),
        |radians| format!("{:.0}°", radians.to_degrees()),
    )
}
