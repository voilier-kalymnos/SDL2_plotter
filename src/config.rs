use anyhow::{bail, Context};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
#[derive(Default)]
pub struct AppConfig {
    pub input: InputConfig,
    pub signalk: SignalKConfig,
    pub nmea0183: Nmea0183Config,
    pub usb: UsbConfig,
    pub gpsd: GpsdConfig,
    pub charts: ChartsConfig,
    pub window: WindowConfig,
    pub fonts: FontConfig,
    pub appearance: AppearanceConfig,
    pub rendering: RenderingConfig,
    pub plugins: PluginsConfig,
    pub diagnostics: DiagnosticsConfig,
    pub paths: PathsConfig,
    pub pypilot: PypilotConfig,
    pub nmea_output: NmeaOutputConfig,
    pub streaming: StreamingConfig,
    pub track: TrackConfig,
    pub collision: CollisionConfig,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct DiagnosticsConfig {
    /// Lowest level written to `plotter.log`.
    pub level: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct PathsConfig {
    /// Directory used for GPX import and export.
    pub gpx_directory: String,
}

/// Where live boat data comes from. One source at a time, chosen at start.
/// Read from a word in the toml; a word the app does not know is kept as
/// `Unknown`, so a typo never stops the start (see `input_error`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "String", into = "String")]
pub enum InputSource {
    #[default]
    Signalk,
    Nmea0183,
    Usb,
    Gpsd,
    /// Accepted, not supported yet: the app runs with no live data.
    Nmea2k,
    Unknown(String),
}

impl From<String> for InputSource {
    fn from(word: String) -> Self {
        match word.as_str() {
            "signalk" => Self::Signalk,
            "nmea0183" => Self::Nmea0183,
            "usb" => Self::Usb,
            "gpsd" => Self::Gpsd,
            "nmea2k" => Self::Nmea2k,
            _ => Self::Unknown(word),
        }
    }
}

impl From<InputSource> for String {
    fn from(source: InputSource) -> Self {
        match source {
            InputSource::Signalk => "signalk".into(),
            InputSource::Nmea0183 => "nmea0183".into(),
            InputSource::Usb => "usb".into(),
            InputSource::Gpsd => "gpsd".into(),
            InputSource::Nmea2k => "nmea2k".into(),
            InputSource::Unknown(word) => word,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct InputConfig {
    pub source: InputSource,
    pub heading_source: HeadingSource,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HeadingSource {
    /// Magnetic heading, corrected to true with variation when available.
    #[default]
    Magnetic,
    /// True heading.
    True,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// The plotter connects to `address`.
    #[default]
    Tcp,
    /// The plotter binds `address` and listens.
    Udp,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Nmea0183Config {
    pub transport: Transport,
    pub address: String,
    /// Read position sentences (RMC, GGA, GLL, VTG) from this talker only
    /// (for example "GN"), for a
    /// multiplexer that mixes two GPS receivers. Empty: every talker.
    pub talker: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct UsbConfig {
    /// Serial device path, for example `/dev/ttyUSB0` or `COM3`.
    pub port: String,
    pub baud_rate: u32,
    /// Read position sentences from this talker only. Empty: every talker.
    pub talker: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct GpsdConfig {
    /// GPSD TCP address, usually `127.0.0.1:2947`.
    pub address: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct SignalKConfig {
    pub url: String,
    pub paths: SignalKPaths,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct SignalKPaths {
    pub position: String,
    pub course_over_ground: String,
    pub speed_over_ground: String,
    pub true_wind_speed: String,
    pub true_wind_speed_max: String,
    pub true_wind_angle: String,
    pub apparent_wind_angle: String,
    pub depth_below_surface: String,
    /// Legacy true-heading path. New configurations use `input.heading_source`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    /// Radians, east positive.
    pub magnetic_variation: String,
    /// ISO 8601 UTC date and time from the GPS, for the magnetic model.
    pub datetime: String,
    pub ais_position: String,
    pub ais_name: String,
    pub ais_course_over_ground: String,
    pub ais_speed_over_ground: String,
    /// `{id, name}`; `id` is the AIS ship type.
    pub ais_ship_type: String,
    /// Text such as "anchored" or "fishing".
    pub ais_nav_state: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct ChartsConfig {
    pub directory: String,
    pub default: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct WindowConfig {
    pub title: String,
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct FontConfig {
    pub file: String,
    pub window_size: u16,
    pub ui_size: u16,
    /// AIS target names on the chart.
    pub label_size: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct AppearanceConfig {
    /// The round marker's radius, when no direction is known.
    pub boat_size: i16,
    /// The heading line's length.
    pub boat_circle_radius: i16,
    /// The hull: centre to bow, in pixels.
    pub boat_hull_size: i16,
    pub mark_size: i16,
    pub route_point_size: i16,
    pub route_width: u8,
    pub cog_length: f64,
    pub cog_width: u8,
    pub ais_course_length: i16,
    pub ais_course_width: u8,
    pub ais_size: i16,
    pub ais_outline_size: i16,
    pub boat_color: [u8; 4],
    /// The boat marker while there is no fix.
    pub boat_no_fix_color: [u8; 4],
    pub measure_color: [u8; 4],
    pub route_color: [u8; 4],
    pub track_color: [u8; 4],
    pub waypoint_color: [u8; 4],
    /// The chart manager's "Where" outline.
    pub coverage_color: [u8; 4],
    pub cog_color: [u8; 4],
    /// AIS target colours by ship type (see `overlay::Category`).
    pub ais_cargo_color: [u8; 4],
    pub ais_tanker_color: [u8; 4],
    pub ais_passenger_color: [u8; 4],
    pub ais_high_speed_color: [u8; 4],
    pub ais_service_color: [u8; 4],
    pub ais_fishing_color: [u8; 4],
    pub ais_leisure_color: [u8; 4],
    pub ais_other_color: [u8; 4],
    pub ais_outline_color: [u8; 4],
    pub map_background_color: [u8; 4],
    pub line_color: [u8; 4],
    pub night_overlay_color: [u8; 4],
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct RenderingConfig {
    pub tile_cache_size: usize,
    pub prefetch_margin: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct TrackConfig {
    pub checkpoint_interval_seconds: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct PluginsConfig {
    pub navigation_panel: bool,
    pub pypilot: bool,
    pub gps_speed: bool,
    pub ais: bool,
    pub collision: bool,
    pub track: bool,
    pub magnetic: bool,
    pub streaming: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct PypilotConfig {
    /// TCP address of the pypilot server.
    pub address: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct NmeaOutputConfig {
    /// Enable the NMEA 0183 APB TCP output.
    pub enabled: bool,
    /// Connect to the address, or listen for the navigation server.
    pub transport: NmeaOutputTransport,
    /// TCP address of the navigation instrument or multiplexer.
    pub address: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NmeaOutputTransport {
    #[default]
    Tcp,
    Server,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct CollisionConfig {
    pub cpa_nm: f64,
    pub tcpa_minutes: f64,
    pub proximity_nm: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct StreamingConfig {
    pub bind_address: String,
    pub port: u16,
    pub fps: u32,
    pub jpeg_quality: u8,
}

impl AppConfig {
    pub fn load_or_create(path: &Path) -> anyhow::Result<Self> {
        let config = match fs::read_to_string(path) {
            Ok(contents) => toml::from_str(&contents).with_context(|| {
                format!("Impossible de lire la configuration {}", path.display())
            })?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let config = Self::default();
                let contents = toml::to_string_pretty(&config)?;
                crate::geo_data::atomic_write(path, contents.as_bytes()).with_context(|| {
                    format!("Impossible de créer la configuration {}", path.display())
                })?;
                config
            }
            Err(error) => {
                return Err(error).with_context(|| {
                    format!("Impossible de lire la configuration {}", path.display())
                });
            }
        };
        config.validate()?;
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        self.validate()?;
        let contents = toml::to_string_pretty(self)?;
        crate::geo_data::atomic_write(path, contents.as_bytes()).with_context(|| {
            format!(
                "Impossible de sauvegarder la configuration {}",
                path.display()
            )
        })?;
        Ok(())
    }

    /// Why the live-data source cannot start, if it cannot: a bad Signal K
    /// URL or path, a bad NMEA 0183 address or talker, a bad USB port or
    /// talker, or an unknown or unsupported `[input] source`. The app then
    /// logs it as an ERROR and
    /// runs with no live data; it is never a reason to stop.
    pub fn input_error(&self) -> Option<String> {
        match &self.input.source {
            InputSource::Signalk => {
                let url = if self.signalk.url.contains("://") {
                    self.signalk.url.clone()
                } else {
                    format!("ws://{}", self.signalk.url)
                };
                match url::Url::parse(&url) {
                    Ok(url) if matches!(url.scheme(), "ws" | "wss") => {}
                    _ => {
                        return Some(format!(
                            "signalk.url doit être une adresse ou une URL WebSocket valide: {:?}",
                            self.signalk.url
                        ))
                    }
                }
                let paths = [
                    self.signalk.paths.position.as_str(),
                    self.signalk.paths.course_over_ground.as_str(),
                    self.signalk.paths.speed_over_ground.as_str(),
                    self.signalk.paths.true_wind_speed.as_str(),
                    self.signalk.paths.true_wind_speed_max.as_str(),
                    self.signalk.paths.true_wind_angle.as_str(),
                    self.signalk.paths.apparent_wind_angle.as_str(),
                    self.signalk
                        .paths
                        .heading
                        .as_deref()
                        .unwrap_or("navigation.headingTrue"),
                    self.signalk.paths.magnetic_variation.as_str(),
                    self.signalk.paths.datetime.as_str(),
                    self.signalk.paths.ais_position.as_str(),
                    self.signalk.paths.ais_name.as_str(),
                    self.signalk.paths.ais_course_over_ground.as_str(),
                    self.signalk.paths.ais_speed_over_ground.as_str(),
                    self.signalk.paths.ais_ship_type.as_str(),
                    self.signalk.paths.ais_nav_state.as_str(),
                ];
                if paths.iter().any(|path| path.trim().is_empty()) {
                    return Some("Les chemins Signal K ne peuvent pas être vides".into());
                }
                None
            }
            InputSource::Nmea0183 => {
                if !is_host_and_port(&self.nmea0183.address) {
                    return Some(format!(
                        "nmea0183.address doit être hôte:port (par ex. 127.0.0.1:10110): {:?}",
                        self.nmea0183.address
                    ));
                }
                let talker = &self.nmea0183.talker;
                if !talker.is_empty()
                    && !(talker.len() == 2 && talker.bytes().all(|b| b.is_ascii_uppercase()))
                {
                    return Some(format!(
                        "nmea0183.talker doit être vide ou deux lettres majuscules (par ex. GN): {talker:?}"
                    ));
                }
                None
            }
            InputSource::Usb => {
                if self.usb.port.trim().is_empty() {
                    return Some("usb.port ne peut pas être vide".into());
                }
                if !(300..=115_200).contains(&self.usb.baud_rate) {
                    return Some(format!(
                        "usb.baud_rate doit être entre 300 et 115200: {}",
                        self.usb.baud_rate
                    ));
                }
                let talker = &self.usb.talker;
                if !talker.is_empty()
                    && !(talker.len() == 2 && talker.bytes().all(|b| b.is_ascii_uppercase()))
                {
                    return Some(format!(
                        "usb.talker doit être vide ou deux lettres majuscules (par ex. GN): {talker:?}"
                    ));
                }
                None
            }
            InputSource::Gpsd => {
                if !is_host_and_port(&self.gpsd.address) {
                    return Some(format!(
                        "gpsd.address doit être hôte:port (par ex. 127.0.0.1:2947): {:?}",
                        self.gpsd.address
                    ));
                }
                None
            }
            InputSource::Nmea2k => Some("Entrée NMEA 2000 pas encore prise en charge".into()),
            InputSource::Unknown(word) => Some(format!(
                "input.source inconnue: {word:?} (signalk, nmea0183, usb, gpsd ou nmea2k)"
            )),
        }
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        if crate::diagnostics::Level::parse(&self.diagnostics.level).is_none() {
            bail!("diagnostics.level doit être debug, info, warn, error ou panic");
        }
        if self.paths.gpx_directory.trim().is_empty() {
            bail!("paths.gpx_directory ne peut pas être vide");
        }
        if self.charts.directory.is_empty() || self.charts.default.is_empty() {
            bail!("charts.directory et charts.default ne peuvent pas être vides");
        }
        if self.window.width == 0 || self.window.height == 0 {
            bail!("window.width et window.height doivent être supérieurs à zéro");
        }
        if self.fonts.file.is_empty()
            || self.fonts.window_size == 0
            || self.fonts.ui_size == 0
            || self.fonts.label_size == 0
        {
            bail!("fonts.file, fonts.window_size, fonts.ui_size et fonts.label_size doivent être renseignés");
        }
        let appearance_sizes = [
            self.appearance.boat_size,
            self.appearance.boat_circle_radius,
            self.appearance.boat_hull_size,
            self.appearance.mark_size,
            self.appearance.route_point_size,
            self.appearance.ais_course_length,
            self.appearance.ais_size,
            self.appearance.ais_outline_size,
        ];
        if appearance_sizes.iter().any(|size| *size <= 0)
            || self.appearance.route_width == 0
            || self.appearance.cog_width == 0
            || self.appearance.ais_course_width == 0
            || !self.appearance.cog_length.is_finite()
            || self.appearance.cog_length <= 0.0
            || self.appearance.cog_length > i16::MAX as f64
        {
            bail!(
                "Les tailles de appearance doivent être positives et cog_length ne pas dépasser {}",
                i16::MAX
            );
        }
        if self.rendering.tile_cache_size == 0
            || !(0..=16).contains(&self.rendering.prefetch_margin)
        {
            bail!("rendering.tile_cache_size doit être positif et prefetch_margin compris entre 0 et 16");
        }
        if self.track.checkpoint_interval_seconds == 0 {
            bail!("track.checkpoint_interval_seconds doit être supérieur à zéro");
        }
        if self.nmea_output.enabled && !is_host_and_port(&self.nmea_output.address) {
            bail!(
                "nmea_output.address doit être hôte:port (par ex. 192.168.3.10:10110): {:?}",
                self.nmea_output.address
            );
        }
        if !self.collision.cpa_nm.is_finite()
            || self.collision.cpa_nm <= 0.0
            || !self.collision.tcpa_minutes.is_finite()
            || self.collision.tcpa_minutes <= 0.0
            || !self.collision.proximity_nm.is_finite()
            || self.collision.proximity_nm <= 0.0
        {
            bail!(
                "collision.cpa_nm, collision.tcpa_minutes et collision.proximity_nm doivent être positifs"
            );
        }
        if self.plugins.streaming
            && (self.streaming.port == 0
                || self.streaming.bind_address.trim().is_empty()
                || !(1..=30).contains(&self.streaming.fps)
                || self.streaming.jpeg_quality == 0)
        {
            bail!("streaming.port, streaming.bind_address, streaming.fps et streaming.jpeg_quality doivent être valides");
        }
        Ok(())
    }
}

/// `host:port` or `ip:port`, with a port from 1 to 65535. A host name is
/// looked up when the TCP client connects or the UDP socket binds.
fn is_host_and_port(address: &str) -> bool {
    if address.parse::<std::net::SocketAddr>().is_ok() {
        return true;
    }
    address.rsplit_once(':').is_some_and(|(host, port)| {
        !host.is_empty()
            && !host.contains([':', ' ', '[', ']'])
            && port.parse::<u16>().is_ok_and(|port| port > 0)
    })
}

impl Default for DiagnosticsConfig {
    fn default() -> Self {
        Self {
            level: "info".into(),
        }
    }
}

impl Default for PathsConfig {
    fn default() -> Self {
        Self {
            gpx_directory: "~/gpx".into(),
        }
    }
}

impl Default for Nmea0183Config {
    fn default() -> Self {
        Self {
            transport: Transport::Tcp,
            address: "127.0.0.1:10110".into(),
            talker: String::new(),
        }
    }
}

impl Default for UsbConfig {
    fn default() -> Self {
        Self {
            port: "/dev/ttyUSB0".into(),
            baud_rate: 4800,
            talker: String::new(),
        }
    }
}

impl Default for GpsdConfig {
    fn default() -> Self {
        Self {
            address: "127.0.0.1:2947".into(),
        }
    }
}

impl Default for SignalKConfig {
    fn default() -> Self {
        Self {
            url: "192.168.3.2".into(),
            paths: SignalKPaths::default(),
        }
    }
}

impl Default for SignalKPaths {
    fn default() -> Self {
        Self {
            position: "navigation.position".into(),
            course_over_ground: "navigation.courseOverGroundTrue".into(),
            speed_over_ground: "navigation.speedOverGround".into(),
            true_wind_speed: "environment.wind.speedTrue".into(),
            true_wind_speed_max: "environment.wind.speedTrue.Max".into(),
            true_wind_angle: "environment.wind.angleTrue".into(),
            apparent_wind_angle: "environment.wind.angleApparent".into(),
            depth_below_surface: "environment.depth.belowSurface".into(),
            heading: None,
            magnetic_variation: "navigation.magneticVariation".into(),
            datetime: "navigation.datetime".into(),
            ais_position: "navigation.position".into(),
            ais_name: "name".into(),
            ais_course_over_ground: "navigation.courseOverGroundTrue".into(),
            ais_speed_over_ground: "navigation.speedOverGround".into(),
            ais_ship_type: "design.aisShipType".into(),
            ais_nav_state: "navigation.state".into(),
        }
    }
}

impl Default for ChartsConfig {
    fn default() -> Self {
        Self {
            directory: "map".into(),
            default: "assets/OSM.mbtiles".into(),
        }
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "KALYMNOS".into(),
            fullscreen: true,
            width: 1600,
            height: 800,
        }
    }
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            file: "assets/Montserrat-Regular.ttf".into(),
            window_size: 28,
            ui_size: 16,
            label_size: 14,
        }
    }
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            boat_size: 9,
            boat_circle_radius: 50,
            boat_hull_size: 27,
            mark_size: 6,
            route_point_size: 6,
            route_width: 3,
            cog_length: 250.0,
            cog_width: 4,
            ais_course_length: 28,
            ais_course_width: 2,
            ais_size: 7,
            ais_outline_size: 9,
            boat_color: [255, 0, 0, 255],
            boat_no_fix_color: [128, 128, 128, 255],
            measure_color: [0, 0, 255, 255],
            route_color: [255, 0, 0, 255],
            track_color: [255, 0, 0, 255],
            waypoint_color: [220, 30, 30, 255],
            coverage_color: [255, 140, 0, 255],
            cog_color: [0, 0, 255, 255],
            ais_cargo_color: [0, 125, 0, 255],
            ais_tanker_color: [150, 0, 150, 255],
            ais_passenger_color: [0, 70, 200, 255],
            ais_high_speed_color: [185, 150, 0, 255],
            ais_service_color: [0, 130, 140, 255],
            ais_fishing_color: [215, 85, 0, 255],
            ais_leisure_color: [105, 45, 175, 255],
            ais_other_color: [95, 95, 95, 255],
            ais_outline_color: [0, 0, 0, 255],
            map_background_color: [250, 250, 250, 255],
            line_color: [0, 0, 255, 255],
            night_overlay_color: [255, 0, 0, 255],
        }
    }
}

impl Default for RenderingConfig {
    fn default() -> Self {
        Self {
            tile_cache_size: 512,
            prefetch_margin: 2,
        }
    }
}

impl Default for TrackConfig {
    fn default() -> Self {
        Self {
            checkpoint_interval_seconds: 15,
        }
    }
}

impl Default for PluginsConfig {
    fn default() -> Self {
        Self {
            navigation_panel: true,
            pypilot: false,
            gps_speed: true,
            ais: true,
            collision: true,
            track: true,
            magnetic: true,
            streaming: true,
        }
    }
}

impl Default for PypilotConfig {
    fn default() -> Self {
        Self {
            address: "auto".into(),
        }
    }
}

impl Default for StreamingConfig {
    fn default() -> Self {
        Self {
            bind_address: "0.0.0.0".into(),
            port: 8080,
            fps: 5,
            jpeg_quality: 70,
        }
    }
}

impl Default for NmeaOutputConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            transport: NmeaOutputTransport::Tcp,
            address: "127.0.0.1:10111".into(),
        }
    }
}

impl Default for CollisionConfig {
    fn default() -> Self {
        Self {
            cpa_nm: 0.5,
            tcpa_minutes: 15.0,
            proximity_nm: 2.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AppConfig;
    use super::{HeadingSource, InputSource, Transport};

    #[test]
    fn ais_labels_are_half_the_chart_text_size_by_default() {
        let config = AppConfig::default();
        assert_eq!(config.fonts.label_size * 2, config.fonts.window_size);
        let mut bad = AppConfig::default();
        bad.fonts.label_size = 0;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn a_config_without_an_input_table_reads_signal_k() {
        let config: AppConfig = toml::from_str("").unwrap();
        assert_eq!(config.input.source, InputSource::Signalk);
        assert_eq!(config.diagnostics.level, "info");
        assert_eq!(config.paths.gpx_directory, "~/gpx");
        assert_eq!(config.nmea0183.transport, Transport::Tcp);
        assert_eq!(config.nmea0183.address, "127.0.0.1:10110");
        assert_eq!(config.input.heading_source, HeadingSource::Magnetic);
        assert_eq!(config.signalk.paths.heading, None);
        assert!(config.plugins.magnetic);
        assert_eq!(config.appearance.boat_color, [255, 0, 0, 255]);
        assert_eq!(config.appearance.boat_no_fix_color, [128, 128, 128, 255]);
    }

    #[test]
    fn heading_source_accepts_magnetic_and_true() {
        let magnetic: AppConfig =
            toml::from_str("[input]\nheading_source = \"magnetic\"\n").unwrap();
        assert_eq!(magnetic.input.heading_source, HeadingSource::Magnetic);
        let true_heading: AppConfig =
            toml::from_str("[input]\nheading_source = \"true\"\n").unwrap();
        assert_eq!(true_heading.input.heading_source, HeadingSource::True);
        assert!(toml::from_str::<AppConfig>("[input]\nheading_source = \"invalid\"\n").is_err());
    }

    #[test]
    fn legacy_signalk_heading_path_is_still_read() {
        let config: AppConfig =
            toml::from_str("[signalk.paths]\nheading = \"navigation.headingTrue\"\n").unwrap();
        assert_eq!(
            config.signalk.paths.heading.as_deref(),
            Some("navigation.headingTrue")
        );
    }

    #[test]
    fn nmea0183_input_reads_its_own_table() {
        let config: AppConfig = toml::from_str(
            "[input]
source = \"nmea0183\"
[nmea0183]
transport = \"udp\"
address = \"0.0.0.0:10110\"
",
        )
        .unwrap();
        assert_eq!(config.input.source, InputSource::Nmea0183);
        assert_eq!(config.nmea0183.transport, Transport::Udp);
        assert_eq!(config.nmea0183.address, "0.0.0.0:10110");
        config.validate().unwrap();
    }

    #[test]
    fn usb_input_reads_its_own_table() {
        let config: AppConfig = toml::from_str(
            "[input]
source = \"usb\"
[usb]
port = \"COM3\"
baud_rate = 9600
talker = \"GN\"
",
        )
        .unwrap();
        assert_eq!(config.input.source, InputSource::Usb);
        assert_eq!(config.usb.port, "COM3");
        assert_eq!(config.usb.baud_rate, 9600);
        assert_eq!(config.usb.talker, "GN");
        config.validate().unwrap();
        assert_eq!(config.input_error(), None);
    }

    #[test]
    fn gpsd_input_reads_its_own_table() {
        let config: AppConfig =
            toml::from_str("[input]\nsource = \"gpsd\"\n[gpsd]\naddress = \"gpsd.local:2947\"\n")
                .unwrap();
        assert_eq!(config.input.source, InputSource::Gpsd);
        assert_eq!(config.gpsd.address, "gpsd.local:2947");
        config.validate().unwrap();
        assert_eq!(config.input_error(), None);
    }

    #[test]
    fn an_unknown_diagnostics_level_is_rejected() {
        let mut config = AppConfig::default();
        config.diagnostics.level = "verbose".into();
        assert!(config.validate().is_err());
    }

    #[test]
    fn an_empty_gpx_directory_is_rejected() {
        let mut config = AppConfig::default();
        config.paths.gpx_directory = " ".into();
        assert!(config.validate().is_err());
    }

    #[test]
    fn a_bad_nmea0183_address_is_an_input_error_not_a_start_error() {
        let mut config = AppConfig::default();
        config.nmea0183.address = "not an address".into();
        assert_eq!(config.input_error(), None, "signalk chosen");
        config.input.source = InputSource::Nmea0183;
        config.validate().unwrap();
        assert!(config.input_error().unwrap().contains("nmea0183.address"));
        for bad in ["", "10110", "host:", ":10110", "host:99999"] {
            config.nmea0183.address = bad.into();
            assert!(config.input_error().is_some(), "{bad:?}");
        }
    }

    #[test]
    fn a_bad_usb_setting_is_an_input_error_not_a_start_error() {
        let mut config = AppConfig::default();
        config.input.source = InputSource::Usb;
        config.usb.port.clear();
        assert!(config.input_error().unwrap().contains("usb.port"));
        config.usb.port = "COM3".into();
        config.usb.baud_rate = 0;
        assert!(config.input_error().unwrap().contains("usb.baud_rate"));
        config.usb.baud_rate = 4800;
        config.usb.talker = "gn".into();
        assert!(config.input_error().unwrap().contains("usb.talker"));
    }

    #[test]
    fn a_bad_gpsd_address_is_an_input_error_not_a_start_error() {
        let mut config = AppConfig::default();
        config.input.source = InputSource::Gpsd;
        for bad in ["", "2947", "gpsd:", ":2947", "gpsd:99999"] {
            config.gpsd.address = bad.into();
            assert!(config.input_error().unwrap().contains("gpsd.address"));
        }
    }

    #[test]
    fn a_hostname_is_a_valid_nmea0183_address() {
        let mut config = AppConfig::default();
        config.input.source = InputSource::Nmea0183;
        for good in ["gateway.local:10110", "127.0.0.1:10110", "[::1]:10110"] {
            config.nmea0183.address = good.into();
            assert_eq!(config.input_error(), None, "{good}");
        }
    }

    #[test]
    fn the_signal_k_url_is_checked_only_when_signal_k_is_chosen() {
        let mut config = AppConfig::default();
        config.signalk.url = "http://wrong".into();
        config.validate().unwrap();
        assert!(config.input_error().unwrap().contains("signalk.url"));
        config.input.source = InputSource::Nmea0183;
        assert_eq!(config.input_error(), None);
    }

    #[test]
    fn an_empty_variation_or_date_path_is_an_input_error() {
        let mut config = AppConfig::default();
        assert_eq!(config.input_error(), None);
        config.signalk.paths.magnetic_variation = " ".into();
        assert!(config.input_error().is_some());
        config.signalk.paths.magnetic_variation = "navigation.magneticVariation".into();
        config.signalk.paths.datetime = String::new();
        assert!(config.input_error().is_some());
    }

    #[test]
    fn the_nmea0183_talker_is_empty_or_two_capital_letters() {
        let mut config = AppConfig::default();
        config.input.source = InputSource::Nmea0183;
        assert_eq!(config.nmea0183.talker, "");
        assert_eq!(config.input_error(), None);
        config.nmea0183.talker = "GN".into();
        assert_eq!(config.input_error(), None);
        for bad in ["gn", "G", "GPS", "G1"] {
            config.nmea0183.talker = bad.into();
            config.validate().unwrap();
            assert!(config.input_error().is_some(), "{bad}");
        }
    }

    #[test]
    fn an_unknown_source_word_is_an_input_error_not_a_start_error() {
        let config: AppConfig = toml::from_str("[input]\nsource = \"nmea\"\n").unwrap();
        assert_eq!(config.input.source, InputSource::Unknown("nmea".into()));
        config.validate().unwrap();
        assert!(config.input_error().unwrap().contains("nmea"));
        let back = toml::to_string(&config).unwrap();
        assert!(
            back.contains("source = \"nmea\""),
            "kept as written: {back}"
        );
    }

    #[test]
    fn nmea2k_is_not_supported_yet() {
        let config: AppConfig = toml::from_str("[input]\nsource = \"nmea2k\"\n").unwrap();
        assert_eq!(config.input.source, InputSource::Nmea2k);
        config.validate().unwrap();
        assert!(config.input_error().unwrap().contains("NMEA 2000"));
    }

    #[test]
    fn omitted_fields_use_defaults() {
        let config: AppConfig = toml::from_str("[window]\nwidth = 1024").unwrap();
        assert_eq!(config.window.width, 1024);
        assert_eq!(config.window.height, 800);
        assert_eq!(config.rendering.tile_cache_size, 512);
        assert!(config.plugins.gps_speed);
        assert!(config.plugins.ais);
        assert!(config.plugins.collision);
        assert!(config.plugins.track);
        config.validate().unwrap();
    }

    #[test]
    fn plugins_can_be_disabled_separately() {
        let config: AppConfig = toml::from_str(
            "[plugins]\nnavigation_panel = false\ngps_speed = true\nais = false\ncollision = true",
        )
        .unwrap();
        assert!(!config.plugins.navigation_panel);
        assert!(config.plugins.gps_speed);
        assert!(!config.plugins.ais);
        assert!(config.plugins.collision);
        config.validate().unwrap();
    }

    #[test]
    fn default_configuration_round_trips() {
        let serialized = toml::to_string(&AppConfig::default()).unwrap();
        let config: AppConfig = toml::from_str(&serialized).unwrap();
        config.validate().unwrap();
    }

    #[test]
    fn invalid_websocket_url_is_an_input_error() {
        let mut config = AppConfig::default();
        config.signalk.url = "http://localhost".into();
        assert!(config.input_error().is_some());
        config.signalk.url = "ws://192.168.3.2/signalk/v1/stream".into();
        config.signalk.paths.position = " ".into();
        assert!(config.input_error().unwrap().contains("chemins"));
    }

    #[test]
    fn a_signal_k_server_address_without_scheme_is_valid() {
        let mut config = AppConfig::default();
        config.signalk.url = "192.168.3.2".into();
        assert_eq!(config.input_error(), None);
        config.signalk.url = "wss://signalk.example".into();
        assert_eq!(config.input_error(), None);
    }

    #[test]
    fn invalid_appearance_sizes_are_rejected() {
        let mut config = AppConfig::default();
        config.appearance.boat_size = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn missing_configuration_is_created_with_defaults() {
        let path =
            std::env::temp_dir().join(format!("plotter-config-test-{}.toml", std::process::id()));
        let config = AppConfig::load_or_create(&path).unwrap();
        assert_eq!(config.window.width, 1600);
        assert!(path.exists());
        std::fs::remove_file(path).unwrap();
    }
}
