use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};

const PANEL_WIDTH: u32 = 560;
const PANEL_HEIGHT: u32 = 220;
const BUTTON_WIDTH: u32 = 120;
const BUTTON_HEIGHT: u32 = 38;

pub(super) struct AboutDialog<'ttf> {
    font: Font<'ttf, 'static>,
    screen_width: u32,
    screen_height: u32,
    open: bool,
}

impl<'ttf> AboutDialog<'ttf> {
    pub fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        screen_width: u32,
        screen_height: u32,
        font_config: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf_context.load_font(&font_config.file, font_config.ui_size)?,
            screen_width,
            screen_height,
            open: false,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        (self.screen_width, self.screen_height) = (width, height);
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn handle_click(&mut self, x: i32, y: i32) {
        if self.close_button().contains_point(Point::new(x, y)) {
            self.close();
        }
    }

    pub fn show(&self, canvas: &mut WindowCanvas) -> Result<(), String> {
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
            "SDL2 Plotter",
            Rect::new(panel.x, panel.y + 22, panel.width(), 30),
            TextAlign::Centered,
            Color::WHITE,
        )?;
        draw_text(
            canvas,
            &self.font,
            concat!("Version ", env!("CARGO_PKG_VERSION")),
            Rect::new(panel.x, panel.y + 70, panel.width(), 28),
            TextAlign::Centered,
            Color::RGB(235, 235, 235),
        )?;
        draw_text(
            canvas,
            &self.font,
            "https://github.com/voilier-kalymnos/SDL2_plotter",
            Rect::new(panel.x + 16, panel.y + 108, panel.width() - 32, 28),
            TextAlign::Centered,
            Color::RGB(180, 205, 235),
        )?;

        let close = self.close_button();
        canvas.set_draw_color(Color::RGB(90, 98, 110));
        canvas.fill_rect(close)?;
        draw_text(
            canvas,
            &self.font,
            "Close",
            close,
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

    fn close_button(&self) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + (panel.width() - BUTTON_WIDTH) as i32 / 2,
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 18,
            BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }
}
