//! SDL events in, gestures and actions out. Nothing in here decides what a
//! click means: the recogniser turns events into gestures and the mode's
//! tool on `Session` acts on them. What stays here is what needs SDL: the
//! text input for a waypoint name, the cursor, and dragging the chart
//! texture while the user pans.

use sdl2::event::Event;
use sdl2::keyboard::Mod;
use sdl2::rect::Point;
use std::time::{Duration, Instant};

use super::bottom_controls::Button;
use super::chart_manager::{kind_tap, Cell, ChartEdit, Hit, KindTap};
use super::export_dialog::ExportDialogResult;
use super::gesture::Gesture;
use super::import_dialog::ImportDialogResult;
use super::tools::{ClickRequest, Target};
use super::usb_import::DialogResult as UsbImportDialogResult;
use super::{AppAction, Mouse, Plotter};
use crate::screen::Screen;
use crate::Mode;

/// How often a chart drag redraws the chart under the finger: often
/// enough that what it uncovers fills in, rarely enough to stay smooth.
const DRAG_REDRAW_INTERVAL: Duration = Duration::from_millis(100);

impl Plotter<'_> {
    /// Every event while the chart manager is open: taps on its cells,
    /// the wheel for pages, typing a name, Escape to close.
    pub(super) fn handle_chart_manager_event(&mut self, event: &Event) {
        let rows = self.session.catalogue.files().len();
        match event {
            Event::MouseButtonDown {
                mouse_btn: sdl2::mouse::MouseButton::Left,
                x,
                y,
                ..
            } => match self.chart_manager.hit(*x, *y, rows) {
                Some(hit) => self.chart_manager_hit(hit),
                None => self.chart_manager.confirm_kind = None,
            },
            Event::MouseWheel { y, .. } => self.chart_manager.page(-y.signum(), rows),
            Event::TextInput { text, .. } => {
                if let Some((_, buffer)) = self.chart_manager.typing.as_mut() {
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if buffer.chars().count() < 64 {
                            buffer.push(c);
                        }
                    }
                }
            }
            Event::KeyDown {
                keycode: Some(keycode),
                repeat: false,
                ..
            } => match (*keycode, self.chart_manager.typing.is_some()) {
                (sdl2::keyboard::Keycode::Return | sdl2::keyboard::Keycode::KpEnter, true) => {
                    if let Some((file, name)) = self.chart_manager.typing.take() {
                        self.text_input.stop();
                        self.session.edit_chart(&file, ChartEdit::Rename(name));
                    }
                }
                (sdl2::keyboard::Keycode::Backspace, true) => {
                    if let Some((_, buffer)) = self.chart_manager.typing.as_mut() {
                        buffer.pop();
                    }
                }
                (sdl2::keyboard::Keycode::Escape, true) => {
                    self.chart_manager.typing = None;
                    self.text_input.stop();
                }
                (sdl2::keyboard::Keycode::Escape, false) => self.close_chart_manager(),
                _ => {}
            },
            _ => return,
        }
        self.dirty = true;
    }

    fn chart_manager_hit(&mut self, hit: Hit) {
        // Any tap but the confirming one drops a pending kind change.
        let waiting = self.chart_manager.confirm_kind.take().map(|(file, _)| file);
        let rows = self.session.catalogue.files().len();
        let (index, cell) = match hit {
            Hit::Close => return self.close_chart_manager(),
            Hit::ImportUsb => {
                self.usb_import_dialog.open();
                self.usb_import_worker.scan();
                return;
            }
            Hit::ToggleLock => {
                self.execute_action(AppAction::ToggleLock);
                return;
            }
            Hit::NextPage => return self.chart_manager.page(1, rows),
            Hit::PreviousPage => return self.chart_manager.page(-1, rows),
            Hit::Row(index, cell) => (index, cell),
        };
        let Some(file) = self.session.catalogue.files().get(index) else {
            return;
        };
        let (name, display, reviewed) = (file.file_name.clone(), file.name.clone(), file.reviewed);
        let edit = match cell {
            Cell::Up => ChartEdit::Up,
            Cell::Down => ChartEdit::Down,
            Cell::Layer => ChartEdit::NextLayer,
            Cell::Role => match kind_tap(&self.session.catalogue, &name, waiting.as_deref()) {
                KindTap::Apply => ChartEdit::CycleRole,
                KindTap::Ask(prompt) => {
                    self.chart_manager.confirm_kind = Some((name, prompt));
                    return;
                }
            },
            Cell::Shown => ChartEdit::ToggleHidden,
            Cell::Zooms => return,
            Cell::Name if !reviewed => ChartEdit::Review,
            Cell::Name => {
                self.chart_manager.typing = Some((name, display));
                self.text_input.start();
                return;
            }
            Cell::Where => {
                self.close_chart_manager();
                self.session.locate_chart(&name);
                return;
            }
            Cell::Delete => {
                self.close_chart_manager();
                self.session.request_delete_chart(&name);
                return;
            }
        };
        self.session.edit_chart(&name, edit);
    }

    pub(super) fn handle_keyboard_event(&mut self, event: &Event, screen: &mut Screen<'_>) {
        if let Event::KeyDown {
            keycode: Some(keycode),
            keymod,
            repeat: false,
            ..
        } = event
        {
            let fast = keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
            let ctrl = keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
            if ctrl && *keycode == sdl2::keyboard::Keycode::Q {
                self.execute_action(AppAction::Quit);
                return;
            }
            if ctrl && *keycode == sdl2::keyboard::Keycode::W {
                crate::diagnostics::record("INFO", "Fenêtre minimisée par raccourci clavier");
                screen.canvas.window_mut().minimize();
                return;
            }
            let distance = if fast { 1000 } else { 100 };
            let action = match *keycode {
                sdl2::keyboard::Keycode::Escape if self.session.selected_ais.is_some() => {
                    self.session.selected_ais = None;
                    self.dirty = true;
                    None
                }
                sdl2::keyboard::Keycode::Escape => match self.session.mode {
                    Mode::Measurement => {
                        self.session.mesure.clear();
                        self.dirty = true;
                        None
                    }
                    Mode::EditRoute => None,
                    Mode::EditWaypoint => None,
                },
                sdl2::keyboard::Keycode::Up => Some(AppAction::Pan(0, distance)),
                sdl2::keyboard::Keycode::Down => Some(AppAction::Pan(0, -distance)),
                sdl2::keyboard::Keycode::Left => Some(AppAction::Pan(distance, 0)),
                sdl2::keyboard::Keycode::Right => Some(AppAction::Pan(-distance, 0)),
                sdl2::keyboard::Keycode::KpPlus => Some(AppAction::ZoomIn),
                sdl2::keyboard::Keycode::KpMinus => Some(AppAction::ZoomOut),
                sdl2::keyboard::Keycode::F => Some(AppAction::ToggleFollow),
                sdl2::keyboard::Keycode::L => Some(AppAction::ToggleLock),
                sdl2::keyboard::Keycode::I => Some(AppAction::NextPhoto),
                sdl2::keyboard::Keycode::H if ctrl => Some(AppAction::SetHeadingUp),
                sdl2::keyboard::Keycode::C if ctrl => Some(AppAction::SetCourseUp(true)),
                sdl2::keyboard::Keycode::C => Some(AppAction::OpenChartManager),
                sdl2::keyboard::Keycode::Tab => Some(AppAction::CycleMode),
                sdl2::keyboard::Keycode::P => Some(AppAction::PreviousWaypoint),
                sdl2::keyboard::Keycode::N if ctrl => Some(AppAction::SetCourseUp(false)),
                sdl2::keyboard::Keycode::N => Some(AppAction::NextWaypoint),
                sdl2::keyboard::Keycode::W => Some(AppAction::AddWaypointAtBoat),
                sdl2::keyboard::Keycode::B => Some(AppAction::ToggleGoto),
                sdl2::keyboard::Keycode::D => Some(AppAction::ToggleNavigationPanel),
                _ => None,
            };
            if let Some(action) = action {
                self.execute_action(action);
            }
        }
    }

    pub(super) fn handle_topbar_event(&mut self, x: u32, y: u32, screen: &mut Screen<'_>) {
        if let Some(action) = self.topbar.event(x, y) {
            if action == AppAction::MinimizeWindow {
                crate::diagnostics::record("INFO", "Fenêtre minimisée depuis le menu");
                screen.canvas.window_mut().minimize();
                self.topbar.close();
            } else {
                self.execute_action(action);
            }
        }
    }

    pub(super) fn match_event(
        &mut self,
        event: Event,
        screen: &mut Screen<'_>,
        texture: &mut sdl2::render::Texture,
    ) -> Result<(), String> {
        if let Event::Quit { .. } = event {
            // Falls through to the normal handling below.
        } else if self.export_dialog.is_open() {
            self.handle_export_dialog_event(&event);
            self.dirty = true;
            return Ok(());
        } else if self.usb_import_dialog.is_open() {
            self.handle_usb_import_event(&event);
            return Ok(());
        } else if self.chart_manager.is_open() {
            self.handle_chart_manager_event(&event);
            return Ok(());
        } else if self.wifi_dialog.is_open() {
            self.handle_wifi_event(&event);
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        if self.keyboard_dialog.is_open() {
            self.handle_keyboard_layout_event(&event);
            return Ok(());
        }

        #[cfg(target_os = "linux")]
        if self.update.is_open() {
            if self.update.handle_event(&event) {
                self.dirty = true;
            }
            return Ok(());
        }
        if self.session.confirmation.is_open() {
            match event {
                Event::KeyDown {
                    keycode: Some(sdl2::keyboard::Keycode::Escape),
                    repeat: false,
                    ..
                } => {
                    self.session.confirmation.resolve(false);
                    self.dirty = true;
                }
                Event::KeyDown {
                    keycode:
                        Some(sdl2::keyboard::Keycode::Return | sdl2::keyboard::Keycode::KpEnter),
                    repeat: false,
                    ..
                } => {
                    if let Some(action) = self.session.confirmation.resolve(true) {
                        self.apply_confirmation(action);
                    }
                }
                Event::MouseButtonUp {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    if let Some(confirm) = self.confirm_dialog.handle_click(x, y) {
                        if let Some(action) = self.session.confirmation.resolve(confirm) {
                            self.apply_confirmation(action);
                        } else {
                            self.dirty = true;
                        }
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        if self.about_dialog.is_open() {
            match event {
                Event::KeyDown {
                    keycode: Some(sdl2::keyboard::Keycode::Escape),
                    repeat: false,
                    ..
                } => self.about_dialog.close(),
                Event::MouseButtonUp {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } => self.about_dialog.handle_click(x, y),
                _ => {}
            }
            self.dirty = true;
            return Ok(());
        }
        if self.help_dialog.is_open() {
            match event {
                Event::KeyDown {
                    keycode: Some(sdl2::keyboard::Keycode::Escape),
                    repeat: false,
                    ..
                } => self.help_dialog.close(),
                Event::MouseButtonUp {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } => self.help_dialog.handle_click(x, y),
                Event::MouseWheel { y, .. } => self.help_dialog.scroll(y),
                _ => {}
            }
            self.dirty = true;
            return Ok(());
        }
        if self.import_dialog.is_open() {
            match event {
                Event::KeyDown {
                    keycode: Some(keycode),
                    repeat: false,
                    ..
                } => match self.import_dialog.key(keycode) {
                    Some(ImportDialogResult::Cancel) => self.import_dialog.close(),
                    Some(ImportDialogResult::Submit) => self.submit_import(),
                    None => {}
                },
                Event::MouseButtonUp {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } => match self.import_dialog.handle_click(x, y) {
                    Some(ImportDialogResult::Cancel) => self.import_dialog.close(),
                    Some(ImportDialogResult::Submit) => self.submit_import(),
                    None => {}
                },
                _ => {}
            }
            self.dirty = true;
            return Ok(());
        }
        if self.session.state.pypilot_panel {
            if self.topbar.is_open() {
                match event {
                    Event::MouseMotion { x, y, .. } => {
                        if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) {
                            if self.topbar.motion(x, y) {
                                self.dirty = true;
                            }
                        }
                        return Ok(());
                    }
                    Event::MouseButtonDown {
                        mouse_btn: sdl2::mouse::MouseButton::Left,
                        x,
                        y,
                        ..
                    } => {
                        if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) {
                            self.handle_mouse_down(x, y, screen);
                        }
                        return Ok(());
                    }
                    Event::MouseButtonUp {
                        mouse_btn: sdl2::mouse::MouseButton::Left,
                        ..
                    } => return Ok(()),
                    _ => {}
                }
            }
            let inside = match event {
                Event::MouseButtonDown { x, y, .. }
                | Event::MouseButtonUp { x, y, .. }
                | Event::MouseMotion { x, y, .. } => {
                    self.pypilot_panel.as_ref().is_some_and(|panel| {
                        panel.contains(screen.screen_width, screen.screen_height, x, y)
                    })
                }
                _ => false,
            };
            if inside {
                self.mouse = Mouse::Arrow;
                if let Event::MouseButtonUp {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } = event
                {
                    if let (Some(panel), Some(client)) = (&self.pypilot_panel, &self.pypilot_client)
                    {
                        if let Some(command) = panel.command_at(screen.screen_width, x, y) {
                            match command {
                                crate::plugins::pypilot::Command::Engage(mode, _) => {
                                    let snapshot = client.snapshot();
                                    let heading = crate::plugins::pypilot::heading_for_mode(
                                        mode,
                                        &self.session.boat,
                                        snapshot.heading_command.or(snapshot.heading),
                                    );
                                    if heading.is_some() {
                                        client.send(crate::plugins::pypilot::Command::Engage(
                                            mode, heading,
                                        ));
                                    } else {
                                        crate::diagnostics::record(
                                            "WARN",
                                            format!(
                                                "Consigne pypilot indisponible pour le mode {mode}"
                                            ),
                                        );
                                    }
                                }
                                command => client.send(command),
                            }
                        }
                    }
                }
                self.dirty = true;
                return Ok(());
            }
        }
        if self.session.state.anchor_panel {
            if self.topbar.is_open() {
                match event {
                    Event::MouseMotion { x, y, .. } => {
                        if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) {
                            if self.topbar.motion(x, y) {
                                self.dirty = true;
                            }
                        }
                        return Ok(());
                    }
                    Event::MouseButtonDown {
                        mouse_btn: sdl2::mouse::MouseButton::Left,
                        x,
                        y,
                        ..
                    } => {
                        if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) {
                            self.handle_mouse_down(x, y, screen);
                        }
                        return Ok(());
                    }
                    Event::MouseButtonUp {
                        mouse_btn: sdl2::mouse::MouseButton::Left,
                        ..
                    } => return Ok(()),
                    _ => {}
                }
            }
            let inside = match event {
                Event::MouseButtonDown { x, y, .. }
                | Event::MouseButtonUp { x, y, .. }
                | Event::MouseMotion { x, y, .. } => {
                    crate::plugins::anchoring_panel::AnchoringPanel::contains(
                        screen.screen_width,
                        screen.screen_height,
                        x,
                        y,
                    )
                }
                _ => false,
            };
            if inside {
                self.mouse = Mouse::Arrow;
                if let Event::MouseButtonUp {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } = event
                {
                    if let Some(action) = crate::plugins::anchoring_panel::AnchoringPanel::action_at(
                        screen.screen_width,
                        self.session.state.anchor_position.is_some(),
                        x,
                        y,
                    ) {
                        self.execute_action(action);
                    }
                }
                self.dirty = true;
                return Ok(());
            }
        }
        if self.session.anchor_move_mode {
            if let Event::MouseButtonUp {
                mouse_btn: sdl2::mouse::MouseButton::Left,
                x,
                y,
                ..
            } = event
            {
                if let Some(position) = self.session.renderer.view().to_lonlat(Point::new(x, y)) {
                    self.execute_action(AppAction::SetAnchorAt(position));
                }
            }
            self.mouse = Mouse::Arrow;
            self.dirty = true;
            return Ok(());
        }

        match &event {
            Event::KeyDown {
                keycode, repeat, ..
            } => {
                crate::diagnostics::record(
                    "DEBUG",
                    format!("Événement clavier: touche={keycode:?}, répétition={repeat}"),
                );
                self.handle_keyboard_event(&event, screen);
            }
            Event::TextInput { .. } => {
                crate::diagnostics::record("DEBUG", "Événement de saisie texte");
                self.handle_keyboard_event(&event, screen);
            }
            Event::MouseButtonDown {
                mouse_btn, x, y, ..
            } => {
                crate::diagnostics::record(
                    "DEBUG",
                    format!("Souris bouton enfoncé: {mouse_btn:?} ({x}, {y})"),
                );
                self.handle_mouse_event(&event, screen, texture)?;
            }
            Event::MouseButtonUp {
                mouse_btn, x, y, ..
            } => {
                crate::diagnostics::record(
                    "DEBUG",
                    format!("Souris bouton relâché: {mouse_btn:?} ({x}, {y})"),
                );
                self.handle_mouse_event(&event, screen, texture)?;
            }
            Event::MouseWheel { y, .. } => {
                crate::diagnostics::record("DEBUG", format!("Molette souris: {y}"));
                self.handle_mouse_event(&event, screen, texture)?;
            }
            Event::MouseMotion { .. } => {
                self.handle_mouse_event(&event, screen, texture)?;
            }
            Event::Quit { .. } => {
                crate::diagnostics::record("INFO", "Événement SDL Quit reçu");
                self.session.running = false;
            }
            Event::RenderTargetsReset { .. } | Event::RenderDeviceReset { .. } => {
                self.device_reset = true;
                self.dirty = true;
            }
            Event::Window { win_event, .. } => {
                crate::diagnostics::record(
                    "DEBUG",
                    format!("Événement fenêtre SDL: {win_event:?}"),
                );
                // Maximised, restored or dragged to a new size; a minimised
                // window reports nothing worth drawing for.
                if let sdl2::event::WindowEvent::SizeChanged(width, height) = *win_event {
                    if screen.is_fullscreen_mode() {
                        screen.ensure_fullscreen();
                    } else if width > 0 && height > 0 {
                        self.resized = Some((width as u32, height as u32));
                    }
                }
                if matches!(win_event, sdl2::event::WindowEvent::Restored) {
                    screen.ensure_fullscreen();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_export_dialog_event(&mut self, event: &Event) {
        match event {
            Event::TextInput { text, .. } => self.export_dialog.input(text),
            Event::KeyDown {
                keycode: Some(sdl2::keyboard::Keycode::Backspace),
                repeat: false,
                ..
            } => self.export_dialog.backspace(),
            Event::KeyDown {
                keycode: Some(sdl2::keyboard::Keycode::Tab),
                repeat: false,
                ..
            } => self.export_dialog.next_field(),
            Event::KeyDown {
                keycode: Some(sdl2::keyboard::Keycode::Escape),
                repeat: false,
                ..
            } => {
                self.export_dialog.close();
                self.text_input.stop();
            }
            Event::KeyDown {
                keycode: Some(sdl2::keyboard::Keycode::Return | sdl2::keyboard::Keycode::KpEnter),
                repeat: false,
                ..
            } => self.submit_export(),
            Event::MouseButtonUp {
                mouse_btn: sdl2::mouse::MouseButton::Left,
                x,
                y,
                ..
            } => match self.export_dialog.handle_click(*x, *y) {
                Some(ExportDialogResult::Cancel) => {
                    self.export_dialog.close();
                    self.text_input.stop();
                }
                Some(ExportDialogResult::Submit) => self.submit_export(),
                None => {}
            },
            _ => {}
        }
    }

    pub(super) fn handle_mouse_event(
        &mut self,
        event: &Event,
        screen: &mut Screen<'_>,
        texture: &mut sdl2::render::Texture,
    ) -> Result<(), String> {
        match event {
            Event::MouseButtonDown {
                mouse_btn, x, y, ..
            } => {
                if *mouse_btn == sdl2::mouse::MouseButton::Left {
                    if let (Ok(x), Ok(y)) = (u32::try_from(*x), u32::try_from(*y)) {
                        self.handle_mouse_down(x, y, screen);
                    }
                }
            }
            Event::MouseButtonUp {
                mouse_btn, x, y, ..
            } => {
                if *mouse_btn == sdl2::mouse::MouseButton::Left {
                    self.handle_mouse_up(Point::new(*x, *y));
                }
            }
            Event::MouseMotion { x, y, .. } => {
                if let (Ok(ux), Ok(uy)) = (u32::try_from(*x), u32::try_from(*y)) {
                    self.handle_mouse_motion(ux, uy, screen, texture)?;
                }
            }
            Event::MouseWheel { y, direction, .. } => {
                let delta = match direction {
                    sdl2::mouse::MouseWheelDirection::Flipped => -y.signum(),
                    _ => y.signum(),
                };
                if delta > 0 {
                    self.execute_action(AppAction::ZoomIn);
                } else if delta < 0 {
                    self.execute_action(AppAction::ZoomOut);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_usb_import_event(&mut self, event: &Event) {
        match event {
            Event::KeyDown {
                keycode: Some(keycode),
                repeat: false,
                ..
            } => match self.usb_import_dialog.key(*keycode) {
                Some(UsbImportDialogResult::Cancel) => self.usb_import_dialog.close(),
                Some(UsbImportDialogResult::Submit) => self.submit_usb_import(),
                None => {}
            },
            Event::MouseButtonUp {
                mouse_btn: sdl2::mouse::MouseButton::Left,
                x,
                y,
                ..
            } => match self.usb_import_dialog.handle_click(*x, *y) {
                Some(UsbImportDialogResult::Cancel) => self.usb_import_dialog.close(),
                Some(UsbImportDialogResult::Submit) => self.submit_usb_import(),
                None => {}
            },
            _ => {}
        }
        self.dirty = true;
    }

    fn submit_usb_import(&mut self) {
        let Some(source) = self.usb_import_dialog.selected_path() else {
            self.usb_import_dialog
                .set_error("Select an MBTiles chart".to_string());
            return;
        };
        self.usb_import_worker.copy(
            source,
            self.chart_directory.clone(),
            self.chart_settings.clone(),
        );
        self.usb_import_dialog.begin_copy();
    }

    fn handle_wifi_event(&mut self, event: &Event) {
        match event {
            Event::TextInput { text, .. } => self.wifi_dialog.password(text),
            Event::KeyDown {
                keycode: Some(keycode),
                repeat: false,
                ..
            } => match self.wifi_dialog.key(*keycode) {
                Some(crate::app::wifi::DialogResult::Cancel) => {
                    self.wifi_dialog.close();
                    self.text_input.stop();
                }
                Some(crate::app::wifi::DialogResult::Activate) => self.activate_wifi(),
                Some(crate::app::wifi::DialogResult::Setup) => self.start_wifi_setup(),
                Some(crate::app::wifi::DialogResult::Connect) => self.submit_wifi(),
                None => {}
            },
            Event::MouseButtonUp {
                mouse_btn: sdl2::mouse::MouseButton::Left,
                x,
                y,
                ..
            } => match self.wifi_dialog.handle_click(*x, *y) {
                Some(crate::app::wifi::DialogResult::Cancel) => {
                    self.wifi_dialog.close();
                    self.text_input.stop();
                }
                Some(crate::app::wifi::DialogResult::Activate) => self.activate_wifi(),
                Some(crate::app::wifi::DialogResult::Setup) => self.start_wifi_setup(),
                Some(crate::app::wifi::DialogResult::Connect) => self.submit_wifi(),
                None => {}
            },
            _ => {}
        }
        self.dirty = true;
    }

    #[cfg(target_os = "linux")]
    fn handle_keyboard_layout_event(&mut self, event: &Event) {
        match event {
            Event::KeyDown {
                keycode: Some(keycode),
                repeat: false,
                ..
            } => match self.keyboard_dialog.key(*keycode) {
                Some(crate::app::keyboard::DialogResult::Cancel) => {
                    self.keyboard_dialog.close();
                }
                Some(crate::app::keyboard::DialogResult::Apply) => {
                    if let Some(layout) = self.keyboard_dialog.selected_layout().map(str::to_owned)
                    {
                        self.keyboard_dialog.begin_apply();
                        self.keyboard_worker.apply(layout);
                    }
                }
                None => {}
            },
            Event::MouseButtonUp {
                mouse_btn: sdl2::mouse::MouseButton::Left,
                x,
                y,
                ..
            } => match self.keyboard_dialog.handle_click(*x, *y) {
                Some(crate::app::keyboard::DialogResult::Cancel) => {
                    self.keyboard_dialog.close();
                }
                Some(crate::app::keyboard::DialogResult::Apply) => {
                    if let Some(layout) = self.keyboard_dialog.selected_layout().map(str::to_owned)
                    {
                        self.keyboard_dialog.begin_apply();
                        self.keyboard_worker.apply(layout);
                    }
                }
                None => {}
            },
            _ => {}
        }
        self.dirty = true;
    }

    fn submit_wifi(&mut self) {
        let Some(ssid) = self.wifi_dialog.selected() else {
            return;
        };
        let password = self.wifi_dialog.password_value().to_string();
        self.wifi_worker.connect(ssid, password);
        self.wifi_dialog.begin_connect();
    }

    fn start_wifi_setup(&mut self) {
        self.wifi_dialog.begin_setup();
        self.wifi_worker.scan();
    }

    fn activate_wifi(&mut self) {
        self.wifi_dialog.begin_activation();
        self.wifi_worker.activate();
    }

    fn handle_mouse_down(&mut self, x: u32, y: u32, screen: &mut Screen<'_>) {
        // An open AIS details window takes the next tap, anywhere, to close.
        if self.session.selected_ais.take().is_some() {
            self.dirty = true;
            return;
        }
        if self.topbar.mouse(x, y) {
            self.handle_topbar_event(x, y, screen);
            // Opening, switching or closing a menu changes the frame even
            // when no entry was chosen; without this the menu is only drawn
            // when something else (a Signal K update) redraws.
            self.dirty = true;
        } else if self.topbar.is_open() {
            self.topbar.close();
            self.dirty = true;
        } else {
            match self
                .bottom_controls
                .hit_test(x, y, self.session.photo_button().is_some())
            {
                Some(Button::Follow) => self.execute_action(if self.session.state.follow {
                    AppAction::FollowOff
                } else {
                    AppAction::FollowOn
                }),
                Some(Button::Centre) => {
                    // The button takes the tap even while greyed (no fix yet).
                    if self.session.centre_button().enabled {
                        self.execute_action(AppAction::CentreOnBoat);
                    }
                }
                Some(Button::Photo) => self.execute_action(AppAction::NextPhoto),
                Some(Button::Orientation) => self.execute_action(AppAction::CycleOrientation),
                Some(Button::Navigation) => self.execute_action(AppAction::ToggleNavigationPanel),
                Some(Button::Pypilot) => self.execute_action(AppAction::TogglePypilotPanel),
                Some(Button::PreviousWaypoint) => self.execute_action(AppAction::PreviousWaypoint),
                Some(Button::NextWaypoint) => self.execute_action(AppAction::NextWaypoint),
                None => self
                    .gestures
                    .press(Point::new(x as i32, y as i32), Instant::now()),
            }
        }
    }

    fn handle_mouse_up(&mut self, at: Point) {
        match self.gestures.release(at) {
            Some(Gesture::Click(at)) => {
                // A tap on an AIS target opens its details, in any mode.
                if let Some(context) = self.session.ais_at(at) {
                    self.session.selected_ais = Some(context);
                    self.dirty = true;
                    return;
                }
                if let Some(ClickRequest::NameWaypoint(position)) = self.session.click(at) {
                    self.export_dialog.open_waypoint(position);
                    self.text_input.start();
                }
                self.dirty = true;
            }
            Some(Gesture::DragEnd { origin, at }) => {
                match self.grab.take() {
                    Some(Target::Chart) => {
                        self.session
                            .end_chart_drag((at.x - origin.x, at.y - origin.y));
                    }
                    Some(target) => self.session.drag_end(target),
                    None => {}
                }
                self.mouse = Mouse::Cross;
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn handle_mouse_motion(
        &mut self,
        x: u32,
        y: u32,
        screen: &mut Screen<'_>,
        texture: &mut sdl2::render::Texture,
    ) -> Result<(), String> {
        if self.topbar.motion(x, y) {
            self.dirty = true;
        }
        if self.topbar.mouse(x, y) {
            self.mouse = Mouse::Arrow;
            return Ok(());
        }
        if self.grab.is_none()
            && self
                .bottom_controls
                .hit_test(x, y, self.session.photo_button().is_some())
                .is_some()
        {
            self.mouse = Mouse::Arrow;
            return Ok(());
        }
        let at = Point::new(x as i32, y as i32);
        match self.gestures.motion(at) {
            Some(Gesture::DragStart { origin, at }) => {
                // The grab is decided once, at the press, and then locked.
                self.grab = Some(self.session.target_at(origin));
                self.drag_redrawn = Instant::now();
                self.session.start_chart_drag();
                self.drag(origin, at, screen, texture)
            }
            Some(Gesture::DragMove { origin, at }) => self.drag(origin, at, screen, texture),
            _ => {
                self.mouse = match self.session.target_at(at) {
                    Target::RoutePoint(_) | Target::Waypoint(_) | Target::MeasureMark => {
                        Mouse::Move
                    }
                    Target::RouteHandle(_) => Mouse::Arrow,
                    Target::Chart => Mouse::Cross,
                };
                Ok(())
            }
        }
    }

    fn drag(
        &mut self,
        origin: Point,
        at: Point,
        screen: &mut Screen<'_>,
        texture: &mut sdl2::render::Texture,
    ) -> Result<(), String> {
        match self.grab {
            Some(Target::Chart) => {
                // The chart is dragged as a texture for immediacy. Every
                // DRAG_REDRAW_INTERVAL the drag so far becomes a pan and the
                // texture is redrawn there from loaded tiles, so what the
                // drag uncovers fills in before the release.
                let total = (at.x - origin.x, at.y - origin.y);
                if self.drag_redrawn.elapsed() >= DRAG_REDRAW_INTERVAL
                    && self.session.chart_drag_shift(total) != (0, 0)
                {
                    self.session.drag_chart(total);
                    self.redraw_chart_texture(texture)?;
                    self.drag_redrawn = Instant::now();
                }
                screen.drag_map(
                    texture,
                    self.session.chart_drag_shift(total),
                    self.session.renderer.placement(),
                )?;
                self.mouse = Mouse::Hand;
            }
            Some(target) => {
                let moved = self.session.drag_to(target, at);
                if moved {
                    self.mouse = Mouse::Move;
                    self.dirty = true;
                }
            }
            None => {}
        }
        Ok(())
    }

    /// Called once per loop iteration: fires the long press when due.
    pub(super) fn fire_long_press(&mut self) {
        if let Some(Gesture::LongPress(at)) = self.gestures.tick(Instant::now()) {
            if self.session.long_press(at) {
                self.mouse = Mouse::Cross;
                self.dirty = true;
            }
        }
    }

    /// True while the chart texture is being dragged, when the frame is
    /// presented by `drag` rather than by `display`.
    pub(super) fn dragging_chart(&self) -> bool {
        self.gestures.is_dragging() && self.grab == Some(Target::Chart)
    }
}
