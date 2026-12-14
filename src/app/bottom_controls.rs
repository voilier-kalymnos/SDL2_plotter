use std::sync::Arc;

use image::RgbaImage;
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
    Photo,
    Centre,
    Navigation,
    Pypilot,
}

pub(super) struct BottomControlsView<'ttf> {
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
        Ok(())
    }
}

pub(super) fn area(width: u32, height: u32, button: Button) -> Rect {
    let centre_y = height as i32 - STATUS_BAR - MARGIN - SIZE as i32;
    let photo_y = centre_y - GAP - SIZE as i32;
    let navigation_y = photo_y - GAP - SIZE as i32;
    let y = match button {
        Button::Centre => centre_y,
        Button::Photo => photo_y,
        Button::Navigation => navigation_y,
        Button::Pypilot => navigation_y - GAP - SIZE as i32,
    };
    Rect::new(width as i32 - MARGIN - SIZE as i32, y, SIZE, SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_are_stacked_without_overlap() {
        let buttons = [
            Button::Photo,
            Button::Centre,
            Button::Navigation,
            Button::Pypilot,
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
}
