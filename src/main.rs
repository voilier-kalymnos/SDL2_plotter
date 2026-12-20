// Install SDL2 driver
// sudo apt update && sudo apt install -y libsdl2-2.0-0
// sudo apt install -y libsdl2-ttf-2.0-0 libsdl2-image-2.0-0 libsdl2-mixer-2.0-0
// sudo apt install libdrm-dev libgbm-dev libegl1-mesa-dev
// pkill -9 plotter
// sudo apt install libsdl2-gfx-1.0-0

mod action;
mod alarm;
mod app;
mod boat;
mod buttombar;
mod catalogue;
mod config;
mod diagnostics;
mod feed;
mod geo_data;
mod gps;
mod gpx;
mod mbtiles_renderer;
mod mesure;
mod overlay;
mod plugins;
mod route;
mod screen;
mod setup;
mod state;
mod topbar;
mod track;
#[cfg(target_os = "linux")]
mod update;
mod waypoints;

const DEFAULT_PLOTTER: &str = "default/plotter.toml";

#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub enum Mode {
    EditRoute,
    EditWaypoint,
    #[default]
    Measurement,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if let Err(error) = diagnostics::init(std::path::Path::new("plotter.log")) {
        eprintln!("Impossible d'ouvrir plotter.log : {error}");
    }
    let default_panic_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        crate::diagnostics::record_panic(&panic.to_string());
        default_panic_hook(panic);
    }));
    diagnostics::record(
        "INFO",
        format!(
            "Démarrage de plotter (pid={}, cwd={:?})",
            std::process::id(),
            std::env::current_dir()
        ),
    );
    let result = run().await;
    if let Err(error) = &result {
        diagnostics::record("ERROR", format!("{error:#}"));
    }
    if result.as_ref().is_ok_and(|restart| *restart) {
        diagnostics::record("INFO", "Attente avant le redémarrage de plotter");
        std::thread::sleep(std::time::Duration::from_secs(2));
        restart_application()?;
    }
    result.map(|_| ())
}

async fn run() -> anyhow::Result<bool> {
    let config_path = std::path::Path::new(DEFAULT_PLOTTER);
    let config_was_missing = !config_path.exists();
    let mut config = config::AppConfig::load_or_create(config_path)?;
    let setup_marker = std::path::Path::new("default/.setup-complete");
    let first_run = !setup_marker.exists()
        && (config_was_missing || config_matches_package_default(config_path));
    let mut sdl = screen::MoteurSdl::init().map_err(anyhow::Error::msg)?;
    if first_run {
        let mut setup_config = config.clone();
        setup::run(
            &sdl.context,
            &sdl.ttf_context,
            &mut sdl.event_pump,
            &mut setup_config,
        )
        .map_err(anyhow::Error::msg)?;
        setup_config.save(config_path)?;
        crate::geo_data::atomic_write(setup_marker, b"completed\n")?;
        config = setup_config;
    }
    force_kmsdrm_fullscreen(
        &mut config,
        std::env::var("SDL_VIDEODRIVER").ok().as_deref(),
    );
    diagnostics::record("INFO", "SDL initialisé");
    let mut screen = screen::Screen::new(
        &sdl.ttf_context,
        &sdl.context,
        &config.window,
        &config.fonts,
        &config.appearance,
    )
    .map_err(anyhow::Error::msg)?;
    diagnostics::record("INFO", "Fenêtre SDL initialisée");

    let texture_creator = screen.canvas.texture_creator();
    let mut texture =
        app::chart_texture(&texture_creator, screen.screen_width, screen.screen_height)
            .map_err(anyhow::Error::msg)?;
    let streamer =
        plugins::stream::Streamer::start_or_disable(config.plugins.streaming, &config.streaming);
    let alarm_sound = match sdl.context.audio() {
        Ok(audio) => match alarm::AlarmSound::new(&audio) {
            Ok(sound) => Some(sound),
            Err(error) => {
                diagnostics::record("WARN", format!("Alarme sonore indisponible: {error}"));
                None
            }
        },
        Err(error) => {
            diagnostics::record(
                "WARN",
                format!("Sous-système audio SDL indisponible: {error}"),
            );
            None
        }
    };
    let log_level = diagnostics::Level::parse(&config.diagnostics.level)
        .expect("diagnostics.level was validated when the configuration loaded");
    if std::env::var_os(diagnostics::LEVEL_ENV_VAR).is_none() {
        diagnostics::set_min_level(log_level);
    }
    let mut plotter = app::Plotter::new(
        &sdl.context,
        &sdl.ttf_context,
        screen.screen_width,
        screen.screen_height,
        &config,
        streamer,
        alarm_sound,
        app::Files::from_config(&config),
    )?;
    let today = plugins::magnetic::decimal_year(chrono::Utc::now().date_naive());
    if config.plugins.magnetic {
        if let Some(warning) = plugins::magnetic::start_warning(today) {
            diagnostics::record("WARN", warning);
        }
    }
    diagnostics::record("INFO", "Application initialisée");
    let result = plotter.main_loop(
        &sdl.context,
        &mut sdl.event_pump,
        &mut screen,
        &texture_creator,
        &mut texture,
        config_path,
    );
    let restart = result.is_ok() && plotter.restart_requested();
    result.map(|()| restart)
}

fn restart_application() -> anyhow::Result<()> {
    let executable = std::env::current_exe()?;
    std::process::Command::new(executable)
        .args(std::env::args_os().skip(1))
        .spawn()
        .map_err(|error| anyhow::anyhow!("Impossible de redémarrer plotter: {error}"))?;
    diagnostics::record("INFO", "Redémarrage de plotter lancé");
    Ok(())
}

fn config_matches_package_default(path: &std::path::Path) -> bool {
    let snapshot = path.with_file_name(".plotter.toml.package-default");
    match (std::fs::read(path), std::fs::read(snapshot)) {
        (Ok(config), Ok(snapshot)) => config == snapshot,
        _ => false,
    }
}

fn force_kmsdrm_fullscreen(config: &mut config::AppConfig, video_driver: Option<&str>) {
    if video_driver.is_some_and(|driver| driver.eq_ignore_ascii_case("kmsdrm")) {
        config.window.fullscreen = true;
    }
}

#[cfg(test)]
mod tests {
    use super::force_kmsdrm_fullscreen;
    use crate::config::AppConfig;

    #[test]
    fn kmsdrm_always_uses_fullscreen() {
        let mut config = AppConfig::default();
        config.window.fullscreen = false;

        force_kmsdrm_fullscreen(&mut config, Some("kmsdrm"));

        assert!(config.window.fullscreen);
    }

    #[test]
    fn desktop_driver_keeps_the_user_choice() {
        let mut config = AppConfig::default();
        config.window.fullscreen = false;

        force_kmsdrm_fullscreen(&mut config, Some("x11"));

        assert!(!config.window.fullscreen);
    }
}
