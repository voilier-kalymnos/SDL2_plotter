use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};

const PANEL_WIDTH: u32 = 900;
const PANEL_HEIGHT: u32 = 620;
const BUTTON_WIDTH: u32 = 120;
const BUTTON_HEIGHT: u32 = 38;
const LINE_HEIGHT: i32 = 27;

const HELP_LINES: &[(&str, bool)] = &[
    ("SDL2 Plotter is a marine chart application.", false),
    (
        "It displays electronic charts and your vessel position.",
        false,
    ),
    ("Setup", true),
    ("Setup is the configuration wizard for SDL2 Plotter.", false),
    ("Select the source of your vessel position:", false),
    ("Signal K, NMEA 0183, USB GPS or GPSD.", false),
    ("Choose fullscreen or windowed mode.", false),
    (
        "Enable or disable streaming, AIS, collision alerts and pypilot.",
        false,
    ),
    ("Enter the pypilot network address when required.", false),
    ("Open App > Settings to change these options.", false),
    ("Chart Manager", true),
    ("Chart Manager controls the available chart files.", false),
    (
        "Rename charts and choose their type: chart, satellite or map.",
        false,
    ),
    ("Organize charts into layers and change their order.", false),
    ("Hide charts that you do not want to use.", false),
    (
        "Lock the current chart when automatic switching is not wanted.",
        false,
    ),
    ("Update", true),
    ("Update checks GitHub for a newer version.", false),
    (
        "If one is available, it downloads and installs the update.",
        false,
    ),
    (
        "When complete, the message says: Update completed. Restart required.",
        false,
    ),
    (
        "Close and start SDL2 Plotter again to use the new version.",
        false,
    ),
    ("Do not turn off the computer during the update.", false),
    ("Fullscreen", true),
    ("Use fullscreen on a dedicated chart-table display.", false),
    ("Use windowed mode when working from a desktop.", false),
    (
        "Restart the application after changing this setting.",
        false,
    ),
    ("Streaming", true),
    (
        "Streaming shows the chart on a tablet or another computer.",
        false,
    ),
    ("The devices must use the same local network.", false),
    ("Enable streaming in Setup, then open this address:", false),
    ("http://RPI_ADDRESS:8090/", false),
    (
        "Replace RPI_ADDRESS with the address of the plotter computer.",
        false,
    ),
    (
        "The tablet and the main display use the same chart view.",
        false,
    ),
    (
        "Touch controls can pan, zoom, center and open navigation panels.",
        false,
    ),
    ("The direct video stream is available at:", false),
    ("http://RPI_ADDRESS:8090/stream", false),
    ("Basic use", true),
    ("Use Center to return to your vessel.", false),
    ("Enable Follow to keep the vessel centered.", false),
    (
        "Use the menus for routes, waypoints, tracks, AIS and measurements.",
        false,
    ),
    ("This application is a navigation aid.", false),
    (
        "Always check official charts, instruments and surrounding conditions.",
        false,
    ),
];

pub(super) struct HelpDialog<'ttf> {
    font: Font<'ttf, 'static>,
    screen_width: u32,
    screen_height: u32,
    open: bool,
    scroll: usize,
}

impl<'ttf> HelpDialog<'ttf> {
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
            scroll: 0,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        (self.screen_width, self.screen_height) = (width, height);
    }

    pub fn open(&mut self) {
        self.open = true;
        self.scroll = 0;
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

    pub fn scroll(&mut self, amount: i32) {
        let visible = self.visible_lines();
        let maximum = HELP_LINES.len().saturating_sub(visible);
        if amount > 0 {
            self.scroll = self.scroll.saturating_sub(amount as usize);
        } else {
            self.scroll = (self.scroll + amount.unsigned_abs() as usize).min(maximum);
        }
    }

    pub fn show(&self, canvas: &mut WindowCanvas) -> Result<(), String> {
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 175));
        canvas.fill_rect(Rect::new(0, 0, self.screen_width, self.screen_height))?;

        let panel = self.panel();
        canvas.set_draw_color(Color::RGB(42, 48, 58));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(210, 215, 225));
        canvas.draw_rect(panel)?;

        draw_text(
            canvas,
            &self.font,
            "SDL2 Plotter Help",
            Rect::new(panel.x, panel.y + 18, panel.width(), 32),
            TextAlign::Centered,
            Color::WHITE,
        )?;

        let mut y = panel.y + 62;
        let visible = self.visible_lines();
        for (text, heading) in HELP_LINES.iter().skip(self.scroll).take(visible) {
            draw_text(
                canvas,
                &self.font,
                text,
                Rect::new(panel.x + 24, y, panel.width() - 48, LINE_HEIGHT as u32),
                TextAlign::Left,
                if *heading {
                    Color::RGB(150, 200, 235)
                } else {
                    Color::RGB(235, 235, 235)
                },
            )?;
            y += LINE_HEIGHT;
        }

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

    fn visible_lines(&self) -> usize {
        let panel = self.panel();
        let content_height = self.close_button().y.saturating_sub(panel.y + 62).max(0) as u32;
        (content_height / LINE_HEIGHT as u32).max(1) as usize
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
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 14,
            BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }
}
