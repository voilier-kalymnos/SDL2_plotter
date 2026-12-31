use crate::action::AppAction;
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
const BUTTON_GAP: i32 = 8;
const BUTTON_HEIGHT: u32 = 30;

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
        move_mode: bool,
        alarm: bool,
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
        draw_text(
            canvas,
            &self.font,
            "Anchoring",
            Rect::new(12, TOP as i32 + 6, panel_width.saturating_sub(24), 30),
            TextAlign::Left,
            Color::WHITE,
        )?;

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
        let (decrease, increase) = Self::chain_button_rects(panel_width);
        show_button(canvas, &self.font, decrease, "-10 m")?;
        show_button(canvas, &self.font, increase, "+10 m")?;
        let (drop, raise) = Self::anchor_button_rects(panel_width);
        show_button(canvas, &self.font, drop, "Drop")?;
        show_button(canvas, &self.font, raise, "Raise")?;
        let (move_anchor, cancel) = Self::move_button_rects(panel_width);
        show_button(canvas, &self.font, move_anchor, "Move anchor")?;
        show_button(canvas, &self.font, cancel, "Cancel")?;
        draw_text(
            canvas,
            &self.font,
            if move_mode {
                "Click chart to move anchor"
            } else if alarm {
                if distance_m.is_none() {
                    "ALARME : POSITION INDISPONIBLE"
                } else {
                    "ALARME DE DÉRIVE"
                }
            } else {
                "Alarme : automatique"
            },
            row(7),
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
            row(8),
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
            row(9),
            TextAlign::Left,
            Color::RGB(180, 190, 205),
        )?;
        Ok(())
    }

    pub(crate) fn contains(width: u32, height: u32, x: i32, y: i32) -> bool {
        Rect::new(
            0,
            TOP as i32,
            (width as f32 * WIDTH_RATIO) as u32,
            height.saturating_sub(TOP + BOTTOM),
        )
        .contains_point((x, y))
    }

    pub(crate) fn action_at(width: u32, x: i32, y: i32) -> Option<AppAction> {
        let (decrease, increase) = Self::chain_button_rects((width as f32 * WIDTH_RATIO) as u32);
        if decrease.contains_point((x, y)) {
            Some(AppAction::DecreaseAnchorChain)
        } else if increase.contains_point((x, y)) {
            Some(AppAction::IncreaseAnchorChain)
        } else {
            let (drop, raise) = Self::anchor_button_rects((width as f32 * WIDTH_RATIO) as u32);
            if drop.contains_point((x, y)) {
                Some(AppAction::SetAnchorAtBoat)
            } else if raise.contains_point((x, y)) {
                Some(AppAction::ClearAnchor)
            } else {
                let (move_anchor, cancel) =
                    Self::move_button_rects((width as f32 * WIDTH_RATIO) as u32);
                if move_anchor.contains_point((x, y)) {
                    Some(AppAction::MoveAnchor)
                } else if cancel.contains_point((x, y)) {
                    Some(AppAction::CancelMoveAnchor)
                } else {
                    None
                }
            }
        }
    }

    fn chain_button_rects(panel_width: u32) -> (Rect, Rect) {
        Self::button_rects(panel_width, 4)
    }

    fn anchor_button_rects(panel_width: u32) -> (Rect, Rect) {
        Self::button_rects(panel_width, 5)
    }

    fn move_button_rects(panel_width: u32) -> (Rect, Rect) {
        Self::button_rects(panel_width, 6)
    }

    fn button_rects(panel_width: u32, row: u32) -> (Rect, Rect) {
        let left = 12;
        let available = panel_width.saturating_sub(24) as i32;
        let button_width = ((available - BUTTON_GAP) / 2).max(1) as u32;
        let y = (TOP + 48 + row * 32) as i32;
        (
            Rect::new(left, y, button_width, BUTTON_HEIGHT),
            Rect::new(
                left + button_width as i32 + BUTTON_GAP,
                y,
                button_width,
                BUTTON_HEIGHT,
            ),
        )
    }
}

fn show_button(
    canvas: &mut WindowCanvas,
    font: &Font<'_, 'static>,
    rect: Rect,
    label: &str,
) -> Result<(), String> {
    canvas.set_draw_color(Color::RGBA(50, 60, 75, 230));
    canvas.fill_rect(rect)?;
    canvas.set_draw_color(Color::RGB(180, 190, 205));
    canvas.draw_rect(rect)?;
    draw_text(canvas, font, label, rect, TextAlign::Centered, Color::WHITE)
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

#[cfg(test)]
mod tests {
    use super::AnchoringPanel;
    use crate::action::AppAction;

    #[test]
    fn chain_buttons_map_to_chain_actions() {
        let width = 640;
        assert_eq!(
            AnchoringPanel::action_at(width, 20, 32 + 48 + 4 * 32 + 10),
            Some(AppAction::DecreaseAnchorChain)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, 130, 32 + 48 + 4 * 32 + 10),
            Some(AppAction::IncreaseAnchorChain)
        );
    }

    #[test]
    fn anchor_buttons_map_to_drop_and_raise_actions() {
        let width = 640;
        let y = 32 + 48 + 5 * 32 + 10;
        assert_eq!(
            AnchoringPanel::action_at(width, 20, y),
            Some(AppAction::SetAnchorAtBoat)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, 130, y),
            Some(AppAction::ClearAnchor)
        );
    }

    #[test]
    fn move_buttons_map_to_move_and_cancel_actions() {
        let width = 640;
        let y = 32 + 48 + 6 * 32 + 10;
        assert_eq!(
            AnchoringPanel::action_at(width, 20, y),
            Some(AppAction::MoveAnchor)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, 130, y),
            Some(AppAction::CancelMoveAnchor)
        );
    }
}
