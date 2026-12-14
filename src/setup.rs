use crate::config::{AppConfig, InputSource};
use crate::screen::{draw_text, TextAlign};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;
use sdl2::ttf::Sdl2TtfContext;
use sdl2::{EventPump, Sdl};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 640;
const PANEL_WIDTH: u32 = 820;
const TEXT_LIMIT: usize = 120;

pub(crate) fn run(
    context: &Sdl,
    ttf_context: &Sdl2TtfContext,
    event_pump: &mut EventPump,
    config: &mut AppConfig,
) -> Result<bool, String> {
    let window = context
        .video()?
        .window("SDL2 Plotter - Setup", WIDTH, HEIGHT)
        .position_centered()
        .resizable()
        .build()
        .map_err(|error| error.to_string())?;
    let mut canvas = window
        .into_canvas()
        .present_vsync()
        .build()
        .map_err(|error| error.to_string())?;
    let font = ttf_context.load_font(&config.fonts.file, config.fonts.ui_size)?;
    let mut draft = config.clone();
    let mut step = 0;
    let mut source = source_index(&config.input.source);
    let mut value = String::new();
    let text_input = context.video()?.text_input();
    let mut editing = false;
    let mut restart = true;

    loop {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    repeat: false,
                    ..
                } => return Ok(false),
                Event::TextInput { text, .. } if editing => {
                    for character in text.chars().filter(|character| !character.is_control()) {
                        if value.chars().count() < TEXT_LIMIT {
                            value.push(character);
                        }
                    }
                }
                Event::KeyDown {
                    keycode: Some(keycode),
                    repeat: false,
                    ..
                } => match (step, keycode) {
                    (0, Keycode::Up) => source = (source + 3) % 4,
                    (0, Keycode::Down) => source = (source + 1) % 4,
                    (0, Keycode::Return | Keycode::KpEnter) => {
                        value = source_value(&draft, source);
                        step = 1;
                        editing = true;
                        text_input.start();
                    }
                    (1, Keycode::Backspace) => {
                        value.pop();
                    }
                    (1, Keycode::Return | Keycode::KpEnter) => {
                        apply_source_value(&mut draft, source, &value);
                        step = 2;
                        editing = false;
                        text_input.stop();
                    }
                    (2, Keycode::Left | Keycode::Right) => {
                        draft.window.fullscreen = !draft.window.fullscreen
                    }
                    (2, Keycode::Return | Keycode::KpEnter) => step = 3,
                    (3, Keycode::Left | Keycode::Right) => {
                        draft.plugins.streaming = !draft.plugins.streaming
                    }
                    (3, Keycode::Return | Keycode::KpEnter) => step = 4,
                    (4, Keycode::Left | Keycode::Right) => {
                        draft.plugins.ais = !draft.plugins.ais;
                        draft.plugins.collision = draft.plugins.ais;
                    }
                    (4, Keycode::Return | Keycode::KpEnter) => step = 5,
                    (5, Keycode::Left | Keycode::Right) => {
                        draft.plugins.pypilot = !draft.plugins.pypilot
                    }
                    (5, Keycode::Return | Keycode::KpEnter) => {
                        value = draft.pypilot.address.clone();
                        step = 6;
                        editing = true;
                        text_input.start();
                    }
                    (6, Keycode::Backspace) => {
                        value.pop();
                    }
                    (6, Keycode::Return | Keycode::KpEnter) => {
                        draft.pypilot.address = value.trim().to_owned();
                        step = 7;
                        editing = false;
                        text_input.stop();
                    }
                    (7, Keycode::Left | Keycode::Right) => restart = !restart,
                    (7, Keycode::Return | Keycode::KpEnter) => {
                        draft.validate().map_err(|error| error.to_string())?;
                        *config = draft;
                        return Ok(restart);
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        draw(&mut canvas, &font, step, source, &value, &draft, restart)?;
        canvas.present();
    }
}

fn draw(
    canvas: &mut WindowCanvas,
    font: &sdl2::ttf::Font<'_, 'static>,
    step: usize,
    source: usize,
    value: &str,
    config: &AppConfig,
    restart: bool,
) -> Result<(), String> {
    canvas.set_draw_color(Color::RGB(20, 25, 32));
    canvas.clear();
    let panel_x = (WIDTH - PANEL_WIDTH) as i32 / 2;
    draw_text(
        canvas,
        font,
        "Initial setup",
        Rect::new(panel_x, 42, PANEL_WIDTH, 48),
        TextAlign::Centered,
        Color::WHITE,
    )?;
    draw_text(
        canvas,
        font,
        "Enter: confirm   Escape: cancel without saving",
        Rect::new(panel_x, 560, PANEL_WIDTH, 32),
        TextAlign::Centered,
        Color::RGB(170, 180, 190),
    )?;

    match step {
        0 => {
            draw_text(
                canvas,
                font,
                "Which source provides the boat position?",
                Rect::new(panel_x, 130, PANEL_WIDTH, 42),
                TextAlign::Centered,
                Color::WHITE,
            )?;
            draw_text(
                canvas,
                font,
                "Choose the device or service that provides GPS position data.",
                Rect::new(panel_x, 172, PANEL_WIDTH, 28),
                TextAlign::Centered,
                Color::RGB(170, 180, 190),
            )?;
            for (index, label) in ["Signal K", "NMEA 0183", "GPS USB", "GPSD"]
                .iter()
                .enumerate()
            {
                let color = if index == source {
                    Color::RGB(50, 125, 190)
                } else {
                    Color::RGB(65, 72, 82)
                };
                let rect = Rect::new(
                    panel_x + 120,
                    215 + index as i32 * 58,
                    PANEL_WIDTH - 240,
                    44,
                );
                canvas.set_draw_color(color);
                canvas.fill_rect(rect)?;
                draw_text(canvas, font, label, rect, TextAlign::Centered, Color::WHITE)?;
            }
        }
        1 => question(
            canvas,
            font,
            source_prompt(source),
            "Enter the address or device path used by the selected source.",
            value,
            panel_x,
        )?,
        2 => choice(
            canvas,
            font,
            "Use fullscreen mode?",
            "Fullscreen is recommended for a dedicated chart-table display.",
            if config.window.fullscreen {
                "Yes"
            } else {
                "No"
            },
            panel_x,
        )?,
        3 => choice(
            canvas,
            font,
            "Enable MJPEG streaming?",
            "This lets a tablet view the chart through the configured stream address.",
            if config.plugins.streaming {
                "Yes"
            } else {
                "No"
            },
            panel_x,
        )?,
        4 => choice(
            canvas,
            font,
            "Enable AIS and collision alerts?",
            "AIS shows nearby vessels. Collision alerts warn about close approaches.",
            if config.plugins.ais { "Yes" } else { "No" },
            panel_x,
        )?,
        5 => choice(
            canvas,
            font,
            "Enable pypilot?",
            "Enable this to connect to the pypilot autopilot service.",
            if config.plugins.pypilot { "Yes" } else { "No" },
            panel_x,
        )?,
        6 => question(
            canvas,
            font,
            "Pypilot TCP address (example: 192.168.3.3:23322)",
            "Use the pypilot computer IP address and port 23322. Use auto for mDNS discovery.",
            value,
            panel_x,
        )?,
        7 => summary(canvas, font, config, restart, panel_x)?,
        _ => {}
    }
    Ok(())
}

fn question(
    canvas: &mut WindowCanvas,
    font: &sdl2::ttf::Font<'_, 'static>,
    prompt: &str,
    hint: &str,
    value: &str,
    panel_x: i32,
) -> Result<(), String> {
    draw_text(
        canvas,
        font,
        prompt,
        Rect::new(panel_x, 150, PANEL_WIDTH, 44),
        TextAlign::Centered,
        Color::WHITE,
    )?;
    draw_text(
        canvas,
        font,
        hint,
        Rect::new(panel_x, 205, PANEL_WIDTH, 28),
        TextAlign::Centered,
        Color::RGB(170, 180, 190),
    )?;
    let field = Rect::new(panel_x + 40, 255, PANEL_WIDTH - 80, 52);
    canvas.set_draw_color(Color::RGB(55, 62, 72));
    canvas.fill_rect(field)?;
    if !value.is_empty() {
        draw_text(canvas, font, value, field, TextAlign::Left, Color::WHITE)?;
    }
    let text_width = font.size_of(value).map_err(|error| error.to_string())?.0;
    let cursor_x = (field.x + 8 + text_width as i32).min(field.right() - 6);
    canvas.set_draw_color(Color::RGB(100, 210, 240));
    canvas.draw_line(
        Point::new(cursor_x, field.y + 10),
        Point::new(cursor_x, field.bottom() - 10),
    )
}

fn choice(
    canvas: &mut WindowCanvas,
    font: &sdl2::ttf::Font<'_, 'static>,
    prompt: &str,
    hint: &str,
    value: &str,
    panel_x: i32,
) -> Result<(), String> {
    draw_text(
        canvas,
        font,
        prompt,
        Rect::new(panel_x, 170, PANEL_WIDTH, 44),
        TextAlign::Centered,
        Color::WHITE,
    )?;
    draw_text(
        canvas,
        font,
        hint,
        Rect::new(panel_x, 215, PANEL_WIDTH, 28),
        TextAlign::Centered,
        Color::RGB(170, 180, 190),
    )?;
    draw_text(
        canvas,
        font,
        &format!("<  {value}  >"),
        Rect::new(panel_x, 285, PANEL_WIDTH, 52),
        TextAlign::Centered,
        Color::RGB(90, 180, 220),
    )
}

fn summary(
    canvas: &mut WindowCanvas,
    font: &sdl2::ttf::Font<'_, 'static>,
    config: &AppConfig,
    restart: bool,
    panel_x: i32,
) -> Result<(), String> {
    draw_text(
        canvas,
        font,
        "Setup summary",
        Rect::new(panel_x, 105, PANEL_WIDTH, 40),
        TextAlign::Centered,
        Color::WHITE,
    )?;
    let rows = [
        format!("Position source: {}", source_label(&config.input.source)),
        format!(
            "Source address: {}",
            source_value(config, source_index(&config.input.source))
        ),
        format!("Charts folder: {}", config.charts.directory),
        format!("Default chart: {}", config.charts.default),
        format!("GPX folder: {}", config.paths.gpx_directory),
        format!(
            "Fullscreen: {}",
            if config.window.fullscreen {
                "Yes"
            } else {
                "No"
            }
        ),
        format!(
            "MJPEG streaming: {}",
            if config.plugins.streaming {
                "Yes"
            } else {
                "No"
            }
        ),
        format!(
            "Stream address: {}:{}",
            stream_host(&config.streaming.bind_address),
            config.streaming.port
        ),
        format!(
            "AIS and collision alerts: {}",
            if config.plugins.ais { "Yes" } else { "No" }
        ),
        format!(
            "pypilot: {}",
            if config.plugins.pypilot { "Yes" } else { "No" }
        ),
        format!("Pypilot source: {}", config.pypilot.address),
    ];
    for (index, row) in rows.iter().enumerate() {
        draw_text(
            canvas,
            font,
            row,
            Rect::new(panel_x + 60, 125 + index as i32 * 27, PANEL_WIDTH - 120, 24),
            TextAlign::Left,
            Color::RGB(225, 230, 235),
        )?;
    }
    draw_text(
        canvas,
        font,
        &format!(
            "Restart application now? <  {}  >",
            if restart { "Yes" } else { "No" }
        ),
        Rect::new(panel_x, 455, PANEL_WIDTH, 42),
        TextAlign::Centered,
        Color::RGB(90, 180, 220),
    )
}

fn source_index(source: &InputSource) -> usize {
    match source {
        InputSource::Signalk => 0,
        InputSource::Nmea0183 => 1,
        InputSource::Usb => 2,
        InputSource::Gpsd => 3,
        _ => 0,
    }
}

fn source_label(source: &InputSource) -> &'static str {
    match source {
        InputSource::Signalk => "Signal K",
        InputSource::Nmea0183 => "NMEA 0183",
        InputSource::Usb => "USB GPS",
        InputSource::Gpsd => "GPSD",
        _ => "Unknown",
    }
}

fn source_value(config: &AppConfig, source: usize) -> String {
    match source {
        0 => config.signalk.url.clone(),
        1 => config.nmea0183.address.clone(),
        2 => config.usb.port.clone(),
        _ => config.gpsd.address.clone(),
    }
}

fn apply_source_value(config: &mut AppConfig, source: usize, value: &str) {
    config.input.source = match source {
        0 => InputSource::Signalk,
        1 => InputSource::Nmea0183,
        2 => InputSource::Usb,
        _ => InputSource::Gpsd,
    };
    match source {
        0 => config.signalk.url = value.trim().to_owned(),
        1 => config.nmea0183.address = value.trim().to_owned(),
        2 => config.usb.port = value.trim().to_owned(),
        _ => config.gpsd.address = value.trim().to_owned(),
    }
}

fn source_prompt(source: usize) -> &'static str {
    match source {
        0 => "Signal K server address",
        1 => "NMEA 0183 address (example: 127.0.0.1:10110)",
        2 => "USB serial port (example: /dev/ttyUSB0)",
        _ => "GPSD address (example: 127.0.0.1:2947)",
    }
}

fn stream_host(bind_address: &str) -> String {
    let bind_address = bind_address.trim();
    if !matches!(bind_address, "0.0.0.0" | "::" | "[::]") {
        return bind_address.to_owned();
    }

    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("8.8.8.8:80")?;
            socket.local_addr()
        })
        .map(|address| address.ip().to_string())
        .unwrap_or_else(|_| bind_address.to_owned())
}
