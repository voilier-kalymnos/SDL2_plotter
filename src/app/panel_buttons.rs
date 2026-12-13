use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::{Texture, WindowCanvas};

use super::session::Session;

const SIZE: u32 = 72;
const GAP: i32 = 10;
const MARGIN: i32 = 10;
const STATUS_BAR: i32 = 32;
const BACKGROUND: Color = Color::RGBA(30, 30, 30, 190);
const ACTIVE: Color = Color::RGBA(0, 90, 200, 220);

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Navigation,
    Pypilot,
}

pub(super) struct PanelButtonsView {
    width: u32,
    height: u32,
    steering: Option<Texture>,
    sailboat: Option<Texture>,
}

impl PanelButtonsView {
    pub(super) fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            steering: None,
            sailboat: None,
        }
    }

    pub(super) fn resize(&mut self, width: u32, height: u32) {
        (self.width, self.height) = (width, height);
    }

    pub(super) fn area(&self, kind: Kind) -> Rect {
        area(self.width, self.height, kind)
    }

    pub(super) fn show(
        &mut self,
        canvas: &mut WindowCanvas,
        session: &Session,
    ) -> Result<(), String> {
        self.ensure_icons(canvas)?;
        self.show_one(canvas, Kind::Navigation, session.state.navigation_panel)?;
        self.show_one(canvas, Kind::Pypilot, session.state.pypilot_panel)?;
        Ok(())
    }

    fn show_one(&self, canvas: &mut WindowCanvas, kind: Kind, active: bool) -> Result<(), String> {
        let rect = self.area(kind);
        canvas.set_blend_mode(sdl2::render::BlendMode::Blend);
        canvas.set_draw_color(if active { ACTIVE } else { BACKGROUND });
        canvas.fill_rect(rect)?;
        canvas.set_draw_color(Color::WHITE);
        canvas.draw_rect(rect)?;
        let texture = match kind {
            Kind::Navigation => self.sailboat.as_ref(),
            Kind::Pypilot => self.steering.as_ref(),
        }
        .ok_or("panel icon texture missing")?;
        canvas.copy(texture, None, Some(rect))
    }

    fn ensure_icons(&mut self, canvas: &mut WindowCanvas) -> Result<(), String> {
        if self.steering.is_none() {
            self.steering = Some(upload_icon(
                canvas,
                include_bytes!("../../assets/steering.png"),
            )?);
        }
        if self.sailboat.is_none() {
            self.sailboat = Some(upload_icon(
                canvas,
                include_bytes!("../../assets/sail-boat.png"),
            )?);
        }
        Ok(())
    }
}

fn upload_icon(canvas: &mut WindowCanvas, bytes: &[u8]) -> Result<Texture, String> {
    let image = image::load_from_memory(bytes)
        .map_err(|error| error.to_string())?
        .to_rgba8();
    let mut texture = canvas
        .texture_creator()
        .create_texture_static(
            sdl2::pixels::PixelFormatEnum::RGBA32,
            image.width(),
            image.height(),
        )
        .map_err(|error| error.to_string())?;
    texture.set_blend_mode(sdl2::render::BlendMode::Blend);
    texture
        .update(None, image.as_raw(), image.width() as usize * 4)
        .map_err(|error| error.to_string())?;
    Ok(texture)
}

impl Drop for PanelButtonsView {
    fn drop(&mut self) {
        if let Some(texture) = self.steering.take() {
            unsafe { texture.destroy() };
        }
        if let Some(texture) = self.sailboat.take() {
            unsafe { texture.destroy() };
        }
    }
}

pub(super) fn area(width: u32, height: u32, kind: Kind) -> Rect {
    let centre_y = height as i32 - STATUS_BAR - MARGIN - super::centre_button::SIZE as i32;
    let photo_y = centre_y - GAP - super::photo_button::SIZE as i32;
    let navigation_y = photo_y - GAP - SIZE as i32;
    let y = match kind {
        Kind::Navigation => navigation_y,
        Kind::Pypilot => navigation_y - GAP - SIZE as i32,
    };
    Rect::new(width as i32 - MARGIN - SIZE as i32, y, SIZE, SIZE)
}
