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
const METRIC_BUTTON_GAP: u32 = 24;
const BUTTON_HEIGHT: u32 = 60;
const BOLD_FONT_FILE: &str = "assets/Montserrat-Bold.ttf";
const VALUE_FONT_SCALE: u16 = 3;
const VALUE_COLOR: Color = Color::RGB(255, 215, 0);
const METRIC_HEIGHT: u32 = 64;

pub(crate) struct AnchoringPanel<'ttf> {
    title_font: Font<'ttf, 'static>,
    font: Font<'ttf, 'static>,
    button_font: Font<'ttf, 'static>,
    value_font: Font<'ttf, 'static>,
    source_name: &'static str,
}

impl<'ttf> AnchoringPanel<'ttf> {
    pub(crate) fn new(
        ttf: &'ttf Sdl2TtfContext,
        fonts: &FontConfig,
        source: &InputSource,
    ) -> Result<Self, String> {
        Ok(Self {
            title_font: ttf.load_font(&fonts.file, fonts.ui_size.saturating_sub(4))?,
            font: ttf.load_font(&fonts.file, fonts.ui_size)?,
            button_font: ttf.load_font(BOLD_FONT_FILE, fonts.ui_size)?,
            value_font: ttf.load_font(
                BOLD_FONT_FILE,
                fonts.ui_size.saturating_mul(VALUE_FONT_SCALE),
            )?,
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
        super_zoom: bool,
        has_anchor: bool,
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
            &self.title_font,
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
        let info_row = |index: u32| {
            Rect::new(
                12,
                (Self::button_y(3) as u32
                    + BUTTON_HEIGHT
                    + BUTTON_GAP as u32
                    + index * METRIC_HEIGHT) as i32,
                panel_width.saturating_sub(24),
                METRIC_HEIGHT,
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
            row(0),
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
                "Alarm: {}",
                if has_anchor { "Active" } else { "Desactived" }
            ),
            row(1),
            TextAlign::Left,
            if has_anchor {
                Color::RGB(120, 220, 130)
            } else {
                Color::RGB(240, 150, 120)
            },
        )?;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "Distance",
            &distance_m.map_or_else(|| "--".into(), |d| format!("{d:.0} m")),
            Rect::new(
                12,
                (TOP + 48 + 2 * 32) as i32,
                panel_width.saturating_sub(24),
                METRIC_HEIGHT,
            ),
            if alarm {
                Color::RGB(255, 100, 80)
            } else {
                VALUE_COLOR
            },
        )?;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "Radius",
            &format!("{chain_m:.0} m"),
            Rect::new(
                12,
                (TOP + 48 + 2 * 32 + METRIC_HEIGHT + 4) as i32,
                panel_width.saturating_sub(24),
                METRIC_HEIGHT,
            ),
            VALUE_COLOR,
        )?;
        let (decrease, increase) = Self::chain_button_rects(panel_width);
        show_button(canvas, &self.button_font, decrease, "-10 m", false)?;
        show_button(canvas, &self.button_font, increase, "+10 m", false)?;
        let anchor_button = Self::anchor_button_rect(panel_width);
        show_button(
            canvas,
            &self.button_font,
            anchor_button,
            if has_anchor {
                "Raise anchor"
            } else {
                "Drop anchor"
            },
            false,
        )?;
        let (move_anchor, cancel) = Self::move_button_rects(panel_width);
        show_button(canvas, &self.button_font, move_anchor, "Move anchor", false)?;
        show_button(canvas, &self.button_font, cancel, "Cancel", false)?;
        let super_zoom_button = Self::super_zoom_button_rect(panel_width);
        show_button(
            canvas,
            &self.button_font,
            super_zoom_button,
            "Super zoom",
            super_zoom,
        )?;
        let detail_row = if move_mode {
            draw_text(
                canvas,
                &self.font,
                "Click chart to move anchor",
                info_row(0),
                TextAlign::Left,
                Color::RGB(180, 200, 210),
            )?;
            1
        } else {
            0
        };
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "Depth",
            &format_depth(boat.depth_below_surface),
            info_row(detail_row),
            VALUE_COLOR,
        )?;
        draw_metric(
            canvas,
            &self.font,
            &self.value_font,
            "Gust",
            &format_wind(boat.true_wind_speed_max),
            info_row(detail_row + 1),
            VALUE_COLOR,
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

    pub(crate) fn action_at(width: u32, has_anchor: bool, x: i32, y: i32) -> Option<AppAction> {
        let panel_width = (width as f32 * WIDTH_RATIO) as u32;
        let (decrease, increase) = Self::chain_button_rects(panel_width);
        if decrease.contains_point((x, y)) {
            Some(AppAction::DecreaseAnchorChain)
        } else if increase.contains_point((x, y)) {
            Some(AppAction::IncreaseAnchorChain)
        } else {
            let anchor_button = Self::anchor_button_rect(panel_width);
            if anchor_button.contains_point((x, y)) {
                Some(if has_anchor {
                    AppAction::ClearAnchor
                } else {
                    AppAction::SetAnchorAtBoat
                })
            } else {
                let (move_anchor, cancel) = Self::move_button_rects(panel_width);
                if move_anchor.contains_point((x, y)) {
                    Some(AppAction::MoveAnchor)
                } else if cancel.contains_point((x, y)) {
                    Some(AppAction::CancelMoveAnchor)
                } else {
                    let super_zoom = Self::super_zoom_button_rect(panel_width);
                    super_zoom
                        .contains_point((x, y))
                        .then_some(AppAction::ToggleAnchorSuperZoom)
                }
            }
        }
    }

    fn chain_button_rects(panel_width: u32) -> (Rect, Rect) {
        Self::button_rects(panel_width, 0)
    }

    fn anchor_button_rect(panel_width: u32) -> Rect {
        Self::full_button_rect(panel_width, 1)
    }

    fn move_button_rects(panel_width: u32) -> (Rect, Rect) {
        Self::button_rects(panel_width, 2)
    }

    fn super_zoom_button_rect(panel_width: u32) -> Rect {
        Self::full_button_rect(panel_width, 3)
    }

    fn button_rects(panel_width: u32, row: u32) -> (Rect, Rect) {
        let left = 12;
        let available = panel_width.saturating_sub(24) as i32;
        let button_width = ((available - BUTTON_GAP) / 2).max(1) as u32;
        let y = Self::button_y(row);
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

    fn full_button_rect(panel_width: u32, row: u32) -> Rect {
        Rect::new(
            12,
            Self::button_y(row),
            panel_width.saturating_sub(24),
            BUTTON_HEIGHT,
        )
    }

    fn button_y(row: u32) -> i32 {
        (TOP + 48
            + 2 * 32
            + 2 * METRIC_HEIGHT
            + METRIC_BUTTON_GAP
            + row * (BUTTON_HEIGHT + BUTTON_GAP as u32)) as i32
    }
}

fn show_button(
    canvas: &mut WindowCanvas,
    font: &Font<'_, 'static>,
    rect: Rect,
    label: &str,
    active: bool,
) -> Result<(), String> {
    canvas.set_draw_color(if active {
        Color::RGB(55, 125, 75)
    } else {
        Color::RGB(70, 80, 95)
    });
    canvas.fill_rect(rect)?;
    canvas.set_draw_color(Color::RGB(150, 160, 175));
    canvas.draw_rect(rect)?;
    draw_text(canvas, font, label, rect, TextAlign::Centered, Color::WHITE)
}

fn draw_metric(
    canvas: &mut WindowCanvas,
    label_font: &Font<'_, 'static>,
    value_font: &Font<'_, 'static>,
    label: &str,
    value: &str,
    rect: Rect,
    value_color: Color,
) -> Result<(), String> {
    draw_text(
        canvas,
        label_font,
        label,
        Rect::new(rect.x(), rect.y(), rect.width(), 20),
        TextAlign::Centered,
        Color::WHITE,
    )?;
    draw_text(
        canvas,
        value_font,
        value,
        Rect::new(
            rect.x(),
            rect.y() + 24,
            rect.width(),
            rect.height().saturating_sub(24),
        ),
        TextAlign::Centered,
        value_color,
    )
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
        |mps| format!("{:.0} kn", mps * 3600.0 / 1852.0),
    )
}

fn format_depth(depth: Option<f64>) -> String {
    depth.map_or_else(|| "--".into(), |depth| format!("{depth:.0} m"))
}

#[cfg(test)]
mod tests {
    use super::AnchoringPanel;
    use crate::action::AppAction;

    #[test]
    fn chain_buttons_map_to_chain_actions() {
        let width = 640;
        assert_eq!(
            AnchoringPanel::action_at(width, false, 20, 32 + 48 + 2 * 32 + 2 * 64 + 24 + 10),
            Some(AppAction::DecreaseAnchorChain)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, false, 130, 32 + 48 + 2 * 32 + 2 * 64 + 24 + 10),
            Some(AppAction::IncreaseAnchorChain)
        );
    }

    #[test]
    fn anchor_buttons_map_to_drop_and_raise_actions() {
        let width = 640;
        let y = 32 + 48 + 2 * 32 + 2 * 64 + 24 + (60 + 8) + 10;
        assert_eq!(
            AnchoringPanel::action_at(width, false, 20, y),
            Some(AppAction::SetAnchorAtBoat)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, false, 130, y),
            Some(AppAction::SetAnchorAtBoat)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, false, 20, y),
            Some(AppAction::SetAnchorAtBoat)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, true, 20, y),
            Some(AppAction::ClearAnchor)
        );
    }

    #[test]
    fn move_buttons_map_to_move_and_cancel_actions() {
        let width = 640;
        let y = 32 + 48 + 2 * 32 + 2 * 64 + 24 + 2 * (60 + 8) + 10;
        assert_eq!(
            AnchoringPanel::action_at(width, false, 20, y),
            Some(AppAction::MoveAnchor)
        );
        assert_eq!(
            AnchoringPanel::action_at(width, false, 130, y),
            Some(AppAction::CancelMoveAnchor)
        );
    }

    #[test]
    fn super_zoom_button_maps_to_toggle_action() {
        let width = 640;
        let y = 32 + 48 + 2 * 32 + 2 * 64 + 24 + 3 * (60 + 8) + 10;
        assert_eq!(
            AnchoringPanel::action_at(width, false, 20, y),
            Some(AppAction::ToggleAnchorSuperZoom)
        );
    }

    #[test]
    fn depth_format_matches_navigation_panel() {
        assert_eq!(super::format_depth(Some(12.34)), "12 m");
        assert_eq!(super::format_depth(None), "--");
    }
}
