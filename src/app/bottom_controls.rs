use std::sync::Arc;

use image::RgbaImage;
use sdl2::gfx::primitives::DrawRenderer;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;
use sdl2::ttf::Sdl2TtfContext;

use super::centre_button::CentreButtonView;
use super::panel_buttons::PanelButtonsView;
use super::photo_button::PhotoButtonView;
use super::session::Session;
use crate::config::FontConfig;

pub(super) const SIZE: u32 = 72;

const GAP: i32 = 10;
const MARGIN: i32 = 10;
const STATUS_BAR: i32 = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Button {
    Follow,
    Orientation,
    Photo,
    Centre,
    Navigation,
    Pypilot,
    PreviousWaypoint,
    NextWaypoint,
}

pub(super) struct BottomControlsView<'ttf> {
    font: sdl2::ttf::Font<'ttf, 'static>,
    photo: PhotoButtonView<'ttf>,
    centre: CentreButtonView,
    panels: PanelButtonsView,
    width: u32,
    height: u32,
}

impl<'ttf> BottomControlsView<'ttf> {
    pub(super) fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        width: u32,
        height: u32,
        fonts: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf_context.load_font(&fonts.file, fonts.ui_size)?,
            photo: PhotoButtonView::new(ttf_context, width, height, fonts)?,
            centre: CentreButtonView::new(width, height),
            panels: PanelButtonsView::new(width, height),
            width,
            height,
        })
    }

    pub(super) fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.photo.resize(width, height);
        self.centre.resize(width, height);
        self.panels.resize(width, height);
    }

    pub(super) fn hit_test(&self, x: u32, y: u32, photo_enabled: bool) -> Option<Button> {
        let point = (x as i32, y as i32);
        [
            (Button::Follow, true),
            (Button::Orientation, true),
            (Button::NextWaypoint, true),
            (Button::PreviousWaypoint, true),
            (Button::Centre, true),
            (Button::Photo, photo_enabled),
            (Button::Navigation, true),
            (Button::Pypilot, true),
        ]
        .into_iter()
        .find_map(|(button, enabled)| {
            (enabled && area(self.width, self.height, button).contains_point(point))
                .then_some(button)
        })
    }

    pub(super) fn photo_area(&self) -> Rect {
        area(self.width, self.height, Button::Photo)
    }

    pub(super) fn centre_area(&self) -> Rect {
        area(self.width, self.height, Button::Centre)
    }

    pub(super) fn show(
        &mut self,
        canvas: &mut WindowCanvas,
        session: &Session,
        thumbnail: Option<&Arc<RgbaImage>>,
    ) -> Result<(), String> {
        if let Some(button) = session.photo_button() {
            self.photo.show(canvas, &button, thumbnail);
        }
        self.centre.show(canvas, session.centre_button())?;
        self.panels.show(canvas, session)?;
        self.show_orientation_button(
            canvas,
            area(self.width, self.height, Button::Orientation),
            session.orientation_label(),
        )?;
        self.show_follow_button(
            canvas,
            area(self.width, self.height, Button::Follow),
            session.state.follow,
        )?;
        show_waypoint_button(
            canvas,
            area(self.width, self.height, Button::PreviousWaypoint),
            false,
        )?;
        show_waypoint_button(
            canvas,
            area(self.width, self.height, Button::NextWaypoint),
            true,
        )?;
        Ok(())
    }

    fn show_orientation_button(
        &self,
        canvas: &mut WindowCanvas,
        rect: Rect,
        label: &str,
    ) -> Result<(), String> {
        canvas.set_blend_mode(sdl2::render::BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(30, 30, 30, 190));
        canvas.fill_rect(rect)?;
        canvas.set_draw_color(Color::RGB(255, 255, 255));
        canvas.draw_rect(rect)?;
        crate::screen::draw_text(
            canvas,
            &self.font,
            label,
            rect,
            crate::screen::TextAlign::Centered,
            Color::WHITE,
        )
    }

    fn show_follow_button(
        &self,
        canvas: &mut WindowCanvas,
        rect: Rect,
        follow: bool,
    ) -> Result<(), String> {
        canvas.set_blend_mode(sdl2::render::BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(30, 30, 30, 190));
        canvas.fill_rect(rect)?;
        canvas.set_draw_color(if follow {
            Color::RGB(170, 195, 230)
        } else {
            Color::RGB(255, 255, 255)
        });
        canvas.draw_rect(rect)?;
        crate::screen::draw_text(
            canvas,
            &self.font,
            if follow { "FOLLOW" } else { "FREE" },
            rect,
            crate::screen::TextAlign::Centered,
            Color::WHITE,
        )
    }
}

pub(super) fn area(width: u32, height: u32, button: Button) -> Rect {
    let centre_y = height as i32 - STATUS_BAR - MARGIN - SIZE as i32;
    let photo_y = centre_y - GAP - SIZE as i32;
    let navigation_y = photo_y - GAP - SIZE as i32;
    let pypilot_y = navigation_y - GAP - SIZE as i32;
    let y = match button {
        Button::Follow => pypilot_y - 4 * (GAP + SIZE as i32),
        Button::Orientation => pypilot_y - 3 * (GAP + SIZE as i32),
        Button::Centre => centre_y,
        Button::Photo => photo_y,
        Button::Navigation => navigation_y,
        Button::Pypilot => pypilot_y,
        Button::NextWaypoint => pypilot_y - GAP - SIZE as i32,
        Button::PreviousWaypoint => pypilot_y - 2 * (GAP + SIZE as i32),
    };
    let x = width as i32 - MARGIN - SIZE as i32;
    Rect::new(x, y, SIZE, SIZE)
}

fn show_waypoint_button(canvas: &mut WindowCanvas, rect: Rect, right: bool) -> Result<(), String> {
    const BACKGROUND: Color = Color::RGBA(30, 30, 30, 190);
    const SYMBOL: Color = Color::RGB(255, 255, 255);

    canvas.set_blend_mode(sdl2::render::BlendMode::Blend);
    canvas.set_draw_color(BACKGROUND);
    canvas.fill_rect(rect)?;
    canvas.set_draw_color(SYMBOL);
    canvas.draw_rect(rect)?;

    let centre = rect.center();
    let (Ok(x), Ok(y)) = (i16::try_from(centre.x()), i16::try_from(centre.y())) else {
        return Ok(());
    };
    let half = (SIZE / 4) as i16;
    let tip = if right { x + half } else { x - half };
    let base = if right { x - half } else { x + half };
    let wing = (SIZE / 6) as i16;
    let colour = crate::screen::gfx(SYMBOL);
    canvas.thick_line(base, y, tip, y, 4, colour)?;
    canvas.thick_line(
        tip,
        y,
        tip - if right { wing } else { -wing },
        y - wing,
        4,
        colour,
    )?;
    canvas.thick_line(
        tip,
        y,
        tip - if right { wing } else { -wing },
        y + wing,
        4,
        colour,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_are_stacked_without_overlap() {
        let buttons = [
            Button::Follow,
            Button::Orientation,
            Button::Photo,
            Button::Centre,
            Button::Navigation,
            Button::Pypilot,
            Button::PreviousWaypoint,
            Button::NextWaypoint,
        ];
        let areas: Vec<_> = buttons
            .into_iter()
            .map(|button| area(1280, 800, button))
            .collect();
        for (index, current) in areas.iter().enumerate() {
            for other in areas.iter().skip(index + 1) {
                assert!(!current.has_intersection(*other));
            }
        }
    }

    #[test]
    fn waypoint_buttons_share_the_top_control_row_on_the_right() {
        let previous = area(640, 480, Button::PreviousWaypoint);
        let next = area(640, 480, Button::NextWaypoint);
        let pypilot = area(640, 480, Button::Pypilot);

        assert_eq!(pypilot.right(), 630);
        assert_eq!(previous.x(), next.x());
        assert_eq!(next.x(), pypilot.x());
        assert_eq!(next.bottom() + 10, pypilot.y());
        assert_eq!(previous.bottom() + 10, next.y());
        assert!(!next.has_intersection(pypilot));
    }

    #[test]
    fn follow_button_is_above_the_other_right_side_controls() {
        let follow = area(640, 480, Button::Follow);
        let orientation = area(640, 480, Button::Orientation);

        assert_eq!(follow.x(), orientation.x());
        assert_eq!(follow.bottom() + 10, orientation.y());
    }
}
