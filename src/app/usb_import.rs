use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};

use crate::catalogue::Catalogue;
use crate::config::FontConfig;
use crate::screen::{draw_text, TextAlign};

const PANEL_WIDTH: u32 = 720;
const PANEL_HEIGHT: u32 = 520;
const ROW_HEIGHT: i32 = 52;
const BUTTON_WIDTH: u32 = 120;
const BUTTON_HEIGHT: u32 = 38;

enum Request {
    Scan,
    Copy {
        source: PathBuf,
        destination: PathBuf,
        settings: PathBuf,
    },
}

pub(crate) enum Response {
    Scanned(Vec<PathBuf>),
    Imported(Result<(PathBuf, Catalogue), String>),
}

pub(crate) struct Worker {
    requests: Option<Sender<Request>>,
    responses: Receiver<Response>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub(crate) fn new() -> Self {
        let (request_tx, request_rx) = mpsc::channel();
        let (response_tx, response_rx) = mpsc::channel();
        let thread = thread::spawn(move || {
            while let Ok(request) = request_rx.recv() {
                let response = match request {
                    Request::Scan => Response::Scanned(scan_removable_storage()),
                    Request::Copy {
                        source,
                        destination,
                        settings,
                    } => Response::Imported(copy_chart(&source, &destination, &settings)),
                };
                if response_tx.send(response).is_err() {
                    break;
                }
            }
        });
        Self {
            requests: Some(request_tx),
            responses: response_rx,
            thread: Some(thread),
        }
    }

    pub(crate) fn scan(&self) {
        if let Some(requests) = &self.requests {
            let _ = requests.send(Request::Scan);
        }
    }

    pub(crate) fn copy(&self, source: PathBuf, destination: PathBuf, settings: PathBuf) {
        if let Some(requests) = &self.requests {
            let _ = requests.send(Request::Copy {
                source,
                destination,
                settings,
            });
        }
    }

    pub(crate) fn responses(&self) -> &Receiver<Response> {
        &self.responses
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.requests.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn copy_chart(
    source: &Path,
    destination: &Path,
    settings: &Path,
) -> Result<(PathBuf, Catalogue), String> {
    if !is_mbtiles(source) {
        return Err("Selected file is not an MBTiles chart".to_string());
    }
    let name = source
        .file_name()
        .ok_or_else(|| "Selected chart has no file name".to_string())?;
    fs::create_dir_all(destination)
        .map_err(|error| format!("Cannot create chart directory: {error}"))?;
    let target = unique_destination(&destination.join(name));
    let temporary = target.with_extension("mbtiles.importing");
    fs::copy(source, &temporary).map_err(|error| format!("Cannot copy chart: {error}"))?;
    if let Err(error) = fs::rename(&temporary, &target) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Cannot install chart: {error}"));
    }
    let catalogue = Catalogue::load(destination, settings);
    Ok((target, catalogue))
}

fn unique_destination(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("chart");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("mbtiles");
    for index in 1.. {
        let candidate = path.with_file_name(format!("{stem} ({index}).{extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!("range is infinite")
}

fn is_mbtiles(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("mbtiles"))
}

pub(crate) fn scan_removable_storage() -> Vec<PathBuf> {
    scan_roots(&removable_roots())
}

pub(crate) fn scan_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for root in roots {
        collect_mbtiles(root, &mut files);
    }
    files.sort();
    files.dedup();
    files
}

fn collect_mbtiles(path: &Path, files: &mut Vec<PathBuf>) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    if metadata.is_file() {
        if is_mbtiles(path) {
            files.push(path.to_path_buf());
        }
        return;
    }
    if !metadata.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        collect_mbtiles(&entry.path(), files);
    }
}

#[cfg(target_os = "windows")]
fn removable_roots() -> Vec<PathBuf> {
    ('A'..='Z')
        .map(|letter| PathBuf::from(format!("{letter}:\\")))
        .collect()
}

#[cfg(not(target_os = "windows"))]
fn removable_roots() -> Vec<PathBuf> {
    ["/media", "/mnt", "/run/media"]
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

pub(crate) enum DialogResult {
    Cancel,
    Submit,
}

pub(crate) struct Dialog<'ttf> {
    font: Font<'ttf, 'static>,
    width: u32,
    height: u32,
    open: bool,
    scanning: bool,
    copying: bool,
    files: Vec<PathBuf>,
    selected: usize,
    first: usize,
    error: Option<String>,
}

impl<'ttf> Dialog<'ttf> {
    pub(crate) fn new(
        ttf: &'ttf Sdl2TtfContext,
        width: u32,
        height: u32,
        fonts: &FontConfig,
    ) -> Result<Self, String> {
        Ok(Self {
            font: ttf.load_font(&fonts.file, fonts.ui_size)?,
            width,
            height,
            open: false,
            scanning: false,
            copying: false,
            files: Vec::new(),
            selected: 0,
            first: 0,
            error: None,
        })
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        (self.width, self.height) = (width, height);
    }

    pub(crate) fn open(&mut self) {
        self.open = true;
        self.scanning = true;
        self.copying = false;
        self.files.clear();
        self.selected = 0;
        self.first = 0;
        self.error = None;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.scanning = false;
        self.copying = false;
        self.files.clear();
        self.error = None;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn set_files(&mut self, files: Vec<PathBuf>) {
        self.scanning = false;
        self.copying = false;
        self.files = files;
        self.selected = 0;
        self.first = 0;
        self.error = if self.files.is_empty() {
            Some("No .mbtiles chart found on removable storage".to_string())
        } else {
            None
        };
    }

    pub(crate) fn set_error(&mut self, error: String) {
        self.scanning = false;
        self.copying = false;
        self.error = Some(error);
    }

    pub(crate) fn begin_copy(&mut self) {
        self.copying = true;
        self.error = Some("Importing chart...".to_string());
    }

    pub(crate) fn selected_path(&self) -> Option<PathBuf> {
        self.files.get(self.selected).cloned()
    }

    pub(crate) fn key(&mut self, key: Keycode) -> Option<DialogResult> {
        if self.scanning || self.copying {
            return (key == Keycode::Escape).then_some(DialogResult::Cancel);
        }
        match key {
            Keycode::Up => {
                self.selected = self.selected.saturating_sub(1);
                self.keep_selected_visible();
            }
            Keycode::Down if !self.files.is_empty() => {
                self.selected = (self.selected + 1).min(self.files.len() - 1);
                self.keep_selected_visible();
            }
            Keycode::Return | Keycode::KpEnter => return Some(DialogResult::Submit),
            Keycode::Escape => return Some(DialogResult::Cancel),
            _ => {}
        }
        None
    }

    pub(crate) fn handle_click(&mut self, x: i32, y: i32) -> Option<DialogResult> {
        if self.scanning || self.copying {
            return None;
        }
        let point = Point::new(x, y);
        for slot in 0..self.visible_rows() {
            let index = self.first + slot;
            if index >= self.files.len() {
                break;
            }
            if self.row(slot).contains_point(point) {
                self.selected = index;
                return None;
            }
        }
        if self.cancel_button().contains_point(point) {
            Some(DialogResult::Cancel)
        } else if self.import_button().contains_point(point) {
            Some(DialogResult::Submit)
        } else {
            None
        }
    }

    pub(crate) fn show(&self, canvas: &mut WindowCanvas) -> Result<(), String> {
        if !self.open {
            return Ok(());
        }
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 170));
        canvas.fill_rect(Rect::new(0, 0, self.width, self.height))?;
        let panel = self.panel();
        canvas.set_draw_color(Color::RGB(42, 48, 58));
        canvas.fill_rect(panel)?;
        canvas.set_draw_color(Color::RGB(210, 215, 225));
        canvas.draw_rect(panel)?;
        draw_text(
            canvas,
            &self.font,
            "Import from USB",
            Rect::new(panel.x, panel.y + 16, panel.width(), 28),
            TextAlign::Centered,
            Color::WHITE,
        )?;
        let message = if self.scanning {
            "Scanning removable storage..."
        } else if self.copying {
            "Importing chart..."
        } else {
            "Select an MBTiles chart"
        };
        draw_text(
            canvas,
            &self.font,
            message,
            Rect::new(panel.x + 20, panel.y + 52, panel.width() - 40, 28),
            TextAlign::Left,
            Color::RGB(235, 235, 235),
        )?;
        for (index, path) in self
            .files
            .iter()
            .enumerate()
            .skip(self.first)
            .take(self.visible_rows())
        {
            let row = self.row(index - self.first);
            canvas.set_draw_color(if index == self.selected {
                Color::RGB(75, 110, 145)
            } else {
                Color::RGB(60, 68, 80)
            });
            canvas.fill_rect(row)?;
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("chart.mbtiles");
            let parent = path.parent().map(|parent| parent.display().to_string());
            let name = self.fit_text(name, row.width().saturating_sub(16))?;
            let parent = parent
                .as_deref()
                .map(|parent| self.fit_text(parent, row.width().saturating_sub(16)))
                .transpose()?;
            draw_text(
                canvas,
                &self.font,
                &name,
                Rect::new(row.x + 8, row.y + 2, row.width() - 16, 24),
                TextAlign::Left,
                Color::WHITE,
            )?;
            if let Some(parent) = parent {
                draw_text(
                    canvas,
                    &self.font,
                    &parent,
                    Rect::new(row.x + 8, row.y + 26, row.width() - 16, 22),
                    TextAlign::Left,
                    Color::RGB(205, 215, 225),
                )?;
            }
        }
        if let Some(error) = &self.error {
            draw_text(
                canvas,
                &self.font,
                error,
                Rect::new(
                    panel.x + 20,
                    panel.y + panel.height() as i32 - 86,
                    panel.width() - 40,
                    28,
                ),
                TextAlign::Left,
                Color::RGB(255, 150, 150),
            )?;
        }
        let cancel = self.cancel_button();
        canvas.set_draw_color(Color::RGB(90, 98, 110));
        canvas.fill_rect(cancel)?;
        draw_text(
            canvas,
            &self.font,
            "Cancel",
            cancel,
            TextAlign::Centered,
            Color::WHITE,
        )?;
        let import = self.import_button();
        canvas.set_draw_color(Color::RGB(55, 120, 75));
        canvas.fill_rect(import)?;
        draw_text(
            canvas,
            &self.font,
            "Import",
            import,
            TextAlign::Centered,
            Color::WHITE,
        )?;
        Ok(())
    }

    fn panel(&self) -> Rect {
        let width = self.width.min(PANEL_WIDTH);
        let height = self.height.min(PANEL_HEIGHT);
        Rect::new(
            (self.width.saturating_sub(width) / 2) as i32,
            (self.height.saturating_sub(height) / 2) as i32,
            width,
            height,
        )
    }

    fn row(&self, index: usize) -> Rect {
        let panel = self.panel();
        Rect::new(
            panel.x + 20,
            panel.y + 88 + index as i32 * ROW_HEIGHT,
            panel.width().saturating_sub(40),
            ROW_HEIGHT as u32 - 2,
        )
    }

    fn visible_rows(&self) -> usize {
        let panel = self.panel();
        ((panel.height() as i32 - 88 - BUTTON_HEIGHT as i32 - 26) / ROW_HEIGHT).max(1) as usize
    }

    fn fit_text(&self, text: &str, width: u32) -> Result<String, String> {
        if self
            .font
            .size_of(text)
            .map_err(|error| error.to_string())?
            .0
            <= width
        {
            return Ok(text.to_string());
        }
        let suffix = "...";
        let mut fitted = String::new();
        for character in text.chars() {
            let candidate = format!("{fitted}{character}{suffix}");
            if self
                .font
                .size_of(&candidate)
                .map_err(|error| error.to_string())?
                .0
                > width
            {
                break;
            }
            fitted.push(character);
        }
        Ok(format!("{fitted}{suffix}"))
    }

    fn keep_selected_visible(&mut self) {
        let rows = self.visible_rows();
        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + rows {
            self.first = self.selected + 1 - rows;
        }
    }

    fn button(&self, right: bool) -> Rect {
        let panel = self.panel();
        let x = if right {
            panel.x + panel.width() as i32 / 2 + 10
        } else {
            panel.x + panel.width() as i32 / 2 - BUTTON_WIDTH as i32 - 10
        };
        Rect::new(
            x,
            panel.y + panel.height() as i32 - BUTTON_HEIGHT as i32 - 18,
            BUTTON_WIDTH,
            BUTTON_HEIGHT,
        )
    }

    fn cancel_button(&self) -> Rect {
        self.button(false)
    }

    fn import_button(&self) -> Rect {
        self.button(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_filters_mbtiles_case_insensitively_and_recurses() {
        let root = std::env::temp_dir().join(format!("plotter-usb-scan-{}", std::process::id()));
        let nested = root.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(root.join("chart.MBTILES"), b"").unwrap();
        fs::write(nested.join("other.mbtiles"), b"").unwrap();
        fs::write(root.join("notes.txt"), b"").unwrap();
        let files = scan_roots(std::slice::from_ref(&root));
        assert_eq!(files.len(), 2);
        assert!(files.iter().all(|path| is_mbtiles(path)));
        fs::remove_dir_all(root).unwrap();
    }
}
