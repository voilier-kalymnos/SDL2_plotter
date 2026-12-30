use crate::action::AppAction;
use crate::config::FontConfig;
use crate::plugins::gps_speed::CogMode;
use crate::screen::{draw_text, TextAlign};
use crate::Mode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::{BlendMode, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};

const COLOR: Color = Color::RGBA(220, 220, 220, 200);
const HOVER_COLOR: Color = Color::RGB(170, 195, 230);
const BORDER_COLOR: Color = Color::RGB(120, 120, 120);

const ITEM_WIDTH: u32 = 96; // largeur d'un titre dans la barre
const MENU_WIDTH: u32 = 170; // largeur d'un menu déroulant
const ENTRY_HEIGHT: u32 = 28; // hauteur d'une entrée du menu
pub const HEIGHT: u32 = 32; // hauteur de la barre

struct Entry {
    label: String,
    action: AppAction,
}

struct Menu {
    title: &'static str,
    entries: Vec<Entry>,
}

fn entry(label: &str, action: AppAction) -> Entry {
    Entry {
        label: label.to_string(),
        action,
    }
}

/// Menu state and hit testing. Knows nothing about SDL so it can be
/// driven from tests; `Topbar` wraps it with the font and the drawing.
pub struct MenuBar {
    menus: Vec<Menu>,
    open: Option<usize>,        // menu actuellement déroulé
    hover_title: Option<usize>, // titre survolé
    hover_entry: Option<usize>, // entrée survolée (dans le menu ouvert)
}

pub struct Topbar<'ttf> {
    font: Font<'ttf, 'static>,
    width: u32,
    bar: MenuBar,
}

impl MenuBar {
    /// The menu bar. Layers are chosen in the chart manager and photos
    /// with the photo button, so the App menu holds the manager.
    pub fn new(
        ais_enabled: bool,
        track_enabled: bool,
        magnetic_enabled: bool,
        gps_speed_enabled: bool,
    ) -> Self {
        let mut app_entries = vec![
            entry("Chart manager...", AppAction::OpenChartManager),
            entry("Settings...", AppAction::OpenSetup),
            entry("Help", AppAction::Help),
            entry("Hide : Ctrl+W", AppAction::MinimizeWindow),
            entry("Exit : Ctrl+Q", AppAction::Quit),
        ];
        app_entries.insert(2, entry("Update...", AppAction::Update));
        #[cfg(target_os = "linux")]
        app_entries.insert(3, entry("Wi-Fi...", AppAction::OpenWifi));
        #[cfg(target_os = "linux")]
        app_entries.insert(4, entry("Keyboard...", AppAction::OpenKeyboard));
        let mut menus = vec![
            Menu {
                title: "App",
                entries: app_entries,
            },
            Menu {
                title: "Route",
                entries: vec![
                    entry("Clear", AppAction::ClearRoute),
                    entry("Export GPX", AppAction::ExportRouteGpx),
                    entry("Import GPX", AppAction::ImportRouteGpx),
                    entry("Previous Wp : P", AppAction::PreviousWaypoint),
                    entry("Next Wp : N", AppAction::NextWaypoint),
                    entry("Show", AppAction::ShowRoute),
                    entry("Hide", AppAction::HideRoute),
                ],
            },
            Menu {
                title: "Waypoints",
                entries: vec![
                    entry("Clear", AppAction::ClearWaypoints),
                    entry("Export GPX", AppAction::ExportWaypointsGpx),
                    entry("Import GPX", AppAction::ImportWaypointsGpx),
                    entry("Add at coord...", AppAction::CreateWaypoint),
                    entry("Add at boat : W", AppAction::AddWaypointAtBoat),
                    entry("Show", AppAction::ShowWaypoints),
                    entry("Hide", AppAction::HideWaypoints),
                ],
            },
            Menu {
                title: "Anchoring",
                entries: vec![
                    entry("Panel", AppAction::ToggleAnchoringPanel),
                    entry("Set at boat", AppAction::SetAnchorAtBoat),
                    entry("Clear", AppAction::ClearAnchor),
                    entry("Enable/disable alarm", AppAction::ToggleAnchorAlarm),
                    entry("Show/hide trace", AppAction::ToggleAnchorTrace),
                ],
            },
            Menu {
                title: "Mode",
                entries: vec![
                    entry("Measurement", AppAction::SetMode(Mode::Measurement)),
                    entry("Edit Route", AppAction::SetMode(Mode::EditRoute)),
                    entry("Edit Waypoint", AppAction::SetMode(Mode::EditWaypoint)),
                ],
            },
            Menu {
                title: "Orientation",
                entries: vec![
                    entry("North Up : Ctrl+N", AppAction::SetCourseUp(false)),
                    entry("Course Up : Ctrl+C", AppAction::SetCourseUp(true)),
                    entry("Heading Up", AppAction::SetHeadingUp),
                    entry("Magnetic bearings", AppAction::ToggleMagnetic),
                ],
            },
        ];
        if ais_enabled {
            menus.insert(
                4,
                Menu {
                    title: "AIS",
                    entries: vec![
                        entry("Show", AppAction::ShowAis),
                        entry("Hide", AppAction::HideAis),
                        entry("Enable/disable alarm", AppAction::ToggleAisAlarm),
                    ],
                },
            );
        }
        if gps_speed_enabled {
            menus.insert(
                2,
                Menu {
                    title: "COS/SOG",
                    entries: vec![
                        entry("Direct", AppAction::SetCogMode(CogMode::Direct)),
                        entry("Fast (10 s)", AppAction::SetCogMode(CogMode::Fast)),
                        entry("Slow (60 s)", AppAction::SetCogMode(CogMode::Slow)),
                    ],
                },
            );
        }
        if track_enabled {
            menus.insert(
                3,
                Menu {
                    title: "Track",
                    entries: vec![
                        entry("Clear", AppAction::ClearTrack),
                        entry("Export GPX", AppAction::ExportTrackGpx),
                        entry("Import GPX", AppAction::ImportTrackGpx),
                        entry("Show", AppAction::ShowTrack),
                        entry("Hide", AppAction::HideTrack),
                    ],
                },
            );
        }
        if !magnetic_enabled {
            if let Some(menu) = menus.iter_mut().find(|menu| menu.title == "Orientation") {
                menu.entries
                    .retain(|entry| entry.action != AppAction::ToggleMagnetic);
            }
        }
        MenuBar {
            menus,
            open: None,
            hover_title: None,
            hover_entry: None,
        }
    }

    // ---------- Tests de position ----------

    fn menu_at(&self, x: u32) -> Option<usize> {
        let i = (x / ITEM_WIDTH) as usize;
        (i < self.menus.len()).then_some(i)
    }

    fn entry_at(&self, x: u32, y: u32) -> Option<usize> {
        let i = self.open?;
        let x0 = i as u32 * ITEM_WIDTH;
        if y < HEIGHT || x < x0 || x >= x0 + MENU_WIDTH {
            return None;
        }
        let j = ((y - HEIGHT) / ENTRY_HEIGHT) as usize;
        (j < self.menus[i].entries.len()).then_some(j)
    }

    // ---------- Événements ----------

    /// À appeler sur un clic gauche.
    /// Returns the action of the entry chosen, if the click chose one.
    pub fn event(&mut self, x: u32, y: u32) -> Option<AppAction> {
        // Clic dans la barre : ouvre / ferme le menu
        if y < HEIGHT {
            self.open = match self.menu_at(x) {
                Some(i) if self.open != Some(i) => Some(i),
                _ => None,
            };
            self.hover_entry = None;
            return None;
        }

        // Clic dans le menu déroulant
        if let (Some(i), Some(j)) = (self.open, self.entry_at(x, y)) {
            let action = self.menus[i].entries[j].action;
            self.open = None;
            self.hover_entry = None;
            return Some(action);
        }

        // Clic ailleurs : on ferme le menu
        self.open = None;
        self.hover_entry = None;
        None
    }

    /// À appeler sur MouseMotion : gère le survol.
    /// Returns true when the highlighted title, entry or open menu changed,
    /// so the caller knows the bar needs redrawing.
    pub fn motion(&mut self, x: u32, y: u32) -> bool {
        let before = (self.open, self.hover_title, self.hover_entry);
        self.hover_title = if y < HEIGHT { self.menu_at(x) } else { None };

        // Quand un menu est ouvert, survoler un autre titre l'ouvre (comme un vrai menu)
        if self.open.is_some() {
            if let Some(i) = self.hover_title {
                self.open = Some(i);
            }
        }
        self.hover_entry = self.entry_at(x, y);
        before != (self.open, self.hover_title, self.hover_entry)
    }

    /// true si la souris est sur la barre ou sur le menu déroulé
    /// (pour ne pas transmettre l'événement à la carte).
    pub fn mouse(&self, x: u32, y: u32) -> bool {
        y <= HEIGHT || self.entry_at(x, y).is_some()
    }

    /// Ferme le menu (par ex. sur la touche Échap).
    pub fn close(&mut self) {
        self.open = None;
        self.hover_entry = None;
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

impl<'ttf> Topbar<'ttf> {
    // Optional plugin state controls which entries appear in the menu.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        ttf_context: &'ttf Sdl2TtfContext,
        width: u32,
        font_config: &FontConfig,
        ais_enabled: bool,
        track_enabled: bool,
        magnetic_enabled: bool,
        gps_speed_enabled: bool,
    ) -> Result<Self, String> {
        let font = ttf_context.load_font(&font_config.file, font_config.ui_size)?;
        Ok(Topbar {
            font,
            width,
            bar: MenuBar::new(
                ais_enabled,
                track_enabled,
                magnetic_enabled,
                gps_speed_enabled,
            ),
        })
    }

    /// The window is now `width` wide.
    pub fn resize(&mut self, width: u32) {
        self.width = width;
    }

    pub fn event(&mut self, x: u32, y: u32) -> Option<AppAction> {
        self.bar.event(x, y)
    }

    pub fn motion(&mut self, x: u32, y: u32) -> bool {
        self.bar.motion(x, y)
    }

    pub fn mouse(&self, x: u32, y: u32) -> bool {
        self.bar.mouse(x, y)
    }

    pub fn close(&mut self) {
        self.bar.close()
    }

    pub fn is_open(&self) -> bool {
        self.bar.is_open()
    }

    // ---------- Affichage ----------
    pub fn show(&self, canvas: &mut WindowCanvas) {
        canvas.set_blend_mode(BlendMode::Blend);

        // Barre
        canvas.set_draw_color(COLOR);
        let _ = canvas.fill_rect(Rect::new(0, 0, self.width, HEIGHT));

        for (i, menu) in self.bar.menus.iter().enumerate() {
            let x0 = (i as u32 * ITEM_WIDTH) as i32;
            if self.bar.open == Some(i) || self.bar.hover_title == Some(i) {
                canvas.set_draw_color(HOVER_COLOR);
                let _ = canvas.fill_rect(Rect::new(x0, 0, ITEM_WIDTH, HEIGHT));
            }
            let _ = draw_text(
                canvas,
                &self.font,
                menu.title,
                Rect::new(x0, 0, ITEM_WIDTH, HEIGHT),
                TextAlign::Centered,
                Color::BLACK,
            );
        }

        // Menu déroulant (dessiné par-dessus la carte)
        if let Some(i) = self.bar.open {
            let menu = &self.bar.menus[i];
            let x0 = (i as u32 * ITEM_WIDTH) as i32;
            let h = menu.entries.len() as u32 * ENTRY_HEIGHT;

            canvas.set_draw_color(COLOR);
            let _ = canvas.fill_rect(Rect::new(x0, HEIGHT as i32, MENU_WIDTH, h));

            for (j, entry) in menu.entries.iter().enumerate() {
                let y = (HEIGHT + j as u32 * ENTRY_HEIGHT) as i32;
                if self.bar.hover_entry == Some(j) {
                    canvas.set_draw_color(HOVER_COLOR);
                    let _ = canvas.fill_rect(Rect::new(x0, y, MENU_WIDTH, ENTRY_HEIGHT));
                }
                // texte aligné à gauche avec une marge de 10 px
                let _ = draw_text(
                    canvas,
                    &self.font,
                    &entry.label,
                    Rect::new(x0 + 10, y, MENU_WIDTH - 10, ENTRY_HEIGHT),
                    TextAlign::Left,
                    Color::BLACK,
                );
            }

            canvas.set_draw_color(BORDER_COLOR);
            let _ = canvas.draw_rect(Rect::new(x0, HEIGHT as i32, MENU_WIDTH, h));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> MenuBar {
        MenuBar::new(true, true, true, true)
    }

    #[test]
    fn panel_actions_are_not_in_the_app_menu() {
        let bar = MenuBar::new(true, true, true, true);
        assert!(bar.menus[0].entries.iter().all(|entry| {
            !matches!(
                entry.action,
                AppAction::ToggleNavigationPanel | AppAction::TogglePypilotPanel
            )
        }));
        let anchoring = bar
            .menus
            .iter()
            .find(|menu| menu.title == "Anchoring")
            .unwrap();
        assert!(anchoring.entries.iter().all(|entry| {
            !matches!(
                entry.action,
                AppAction::IncreaseAnchorChain | AppAction::DecreaseAnchorChain
            )
        }));
    }

    #[test]
    fn app_menu_opens_the_update_entry() {
        let mut bar = bar();
        bar.event(10, 10);
        let update_index = bar.menus[0]
            .entries
            .iter()
            .position(|entry| entry.action == AppAction::Update)
            .unwrap();
        assert_eq!(
            bar.event(
                10,
                HEIGHT + update_index as u32 * ENTRY_HEIGHT + ENTRY_HEIGHT / 2
            ),
            Some(AppAction::Update)
        );
    }

    #[test]
    fn app_menu_contains_configuration() {
        let bar = bar();
        assert!(bar.menus[0]
            .entries
            .iter()
            .any(|entry| entry.action == AppAction::OpenSetup));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn app_menu_contains_wifi_configuration() {
        let bar = bar();
        assert!(bar.menus[0]
            .entries
            .iter()
            .any(|entry| { entry.label == "Wi-Fi..." && entry.action == AppAction::OpenWifi }));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn app_menu_contains_keyboard_configuration() {
        let bar = bar();
        assert!(bar.menus[0].entries.iter().any(|entry| {
            entry.label == "Keyboard..." && entry.action == AppAction::OpenKeyboard
        }));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn app_menu_does_not_contain_wifi_configuration() {
        let bar = bar();
        assert!(bar.menus[0]
            .entries
            .iter()
            .all(|entry| entry.action != AppAction::OpenWifi));
    }

    #[test]
    fn disabled_ais_plugin_has_no_ais_menu() {
        let bar = MenuBar::new(false, true, true, true);
        assert!(bar.menus.iter().all(|menu| menu.title != "AIS"));
    }

    #[test]
    fn disabled_magnetic_plugin_has_no_magnetic_bearings_entry() {
        let bar = MenuBar::new(true, true, false, true);
        let orientation = bar
            .menus
            .iter()
            .find(|menu| menu.title == "Orientation")
            .unwrap();
        assert!(orientation
            .entries
            .iter()
            .all(|entry| entry.action != AppAction::ToggleMagnetic));
    }

    #[test]
    fn disabled_track_plugin_has_no_track_menu() {
        let bar = MenuBar::new(true, false, true, true);
        assert!(bar.menus.iter().all(|menu| menu.title != "Track"));
    }

    #[test]
    fn cos_sog_menu_maps_all_runtime_modes_when_estimator_is_enabled() {
        let bar = MenuBar::new(true, true, true, true);
        let cog = bar
            .menus
            .iter()
            .find(|menu| menu.title == "COS/SOG")
            .unwrap();
        assert_eq!(
            cog.entries
                .iter()
                .map(|entry| entry.action)
                .collect::<Vec<_>>(),
            vec![
                AppAction::SetCogMode(CogMode::Direct),
                AppAction::SetCogMode(CogMode::Fast),
                AppAction::SetCogMode(CogMode::Slow),
            ]
        );
    }

    #[test]
    fn cos_sog_menu_is_hidden_when_estimator_is_disabled() {
        let bar = MenuBar::new(true, true, true, false);
        assert!(bar.menus.iter().all(|menu| menu.title != "COS/SOG"));
    }

    // Titles sit at x = index * ITEM_WIDTH; "Route" is the second menu.
    const ROUTE_X: u32 = ITEM_WIDTH + 10;

    #[test]
    fn clicking_a_title_opens_its_menu_and_clicking_again_closes_it() {
        let mut bar = bar();
        assert_eq!(bar.event(ROUTE_X, 10), None);
        assert!(bar.is_open());
        assert_eq!(bar.event(ROUTE_X, 10), None);
        assert!(!bar.is_open());
    }

    #[test]
    fn clicking_an_entry_of_the_open_menu_selects_it_and_closes_the_menu() {
        let mut bar = bar();
        bar.event(ROUTE_X, 10);
        let second_entry_y = HEIGHT + ENTRY_HEIGHT + ENTRY_HEIGHT / 2;
        assert_eq!(
            bar.event(ROUTE_X, second_entry_y),
            Some(AppAction::ExportRouteGpx)
        );
        assert!(!bar.is_open());
    }

    #[test]
    fn the_app_menu_contains_the_chart_manager_without_the_lock() {
        let mut bar = bar();
        bar.event(10, 10);
        assert_eq!(bar.event(10, HEIGHT + 5), Some(AppAction::OpenChartManager));
        assert_ne!(
            bar.event(10, HEIGHT + ENTRY_HEIGHT + 5),
            Some(AppAction::ToggleLock)
        );
    }

    #[test]
    fn hovering_reports_a_change_only_when_the_highlight_moves() {
        let mut bar = bar();
        assert!(bar.motion(ROUTE_X, 10), "entering a title highlights it");
        assert!(!bar.motion(ROUTE_X + 5, 12), "still on the same title");
        assert!(
            bar.motion(ROUTE_X, HEIGHT + 100),
            "leaving the bar clears it"
        );
        assert!(
            !bar.motion(ROUTE_X, HEIGHT + 200),
            "nothing highlighted either way"
        );
    }

    #[test]
    fn hovering_another_title_while_open_switches_menus() {
        let mut bar = bar();
        bar.event(ROUTE_X, 10);
        assert!(bar.motion(3 * ITEM_WIDTH + 10, 10));
        let first_entry_y = HEIGHT + ENTRY_HEIGHT / 2;
        assert_eq!(
            bar.event(3 * ITEM_WIDTH + 10, first_entry_y),
            Some(AppAction::ClearTrack)
        );
    }

    #[test]
    fn every_entry_of_every_menu_maps_to_an_action() {
        let mut bar = bar();
        let menus = bar.menus.len();
        for i in 0..menus {
            let x = i as u32 * ITEM_WIDTH + 10;
            let entries = bar.menus[i].entries.len();
            assert!(entries > 0, "menu {i} is empty");
            for j in 0..entries {
                bar.close();
                bar.event(x, 10);
                let y = HEIGHT + j as u32 * ENTRY_HEIGHT + 5;
                assert!(bar.event(x, y).is_some(), "menu {i} entry {j}");
            }
        }
    }

    #[test]
    fn the_bar_claims_clicks_on_titles_and_on_open_entries_only() {
        let mut bar = bar();
        assert!(bar.mouse(ROUTE_X, 10));
        assert!(
            !bar.mouse(ROUTE_X, HEIGHT + 10),
            "closed: the chart gets it"
        );
        bar.event(ROUTE_X, 10);
        assert!(bar.mouse(ROUTE_X, HEIGHT + 10), "open: the entry gets it");
    }
}
