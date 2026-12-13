//! GPSD JSON input over TCP.

use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::boat::{BoatState, FixGuard};
use crate::config::GpsdConfig;
use crate::feed::LiveFeed;

use super::nmea0183::transport::LineSplitter;

const WATCH: &[u8] = br#"?WATCH={"enable":true,"json":true,"scaled":true}
"#;
const MAX_JSON_LINE: usize = 8192;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// The GPSD source task. It reconnects forever and never blocks the SDL
/// thread.
pub async fn run(config: GpsdConfig, feed: LiveFeed) {
    crate::diagnostics::record(
        "INFO",
        format!("Tâche GPSD démarrée, adresse {}", config.address),
    );
    let mut attempt = 0u64;
    let mut decoder = Decoder::default();

    loop {
        attempt += 1;
        match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(&config.address)).await {
            Ok(Ok(mut stream)) => {
                if let Err(error) = stream.write_all(WATCH).await {
                    crate::diagnostics::record(
                        "WARN",
                        format!("GPSD: impossible d'envoyer WATCH: {error}"),
                    );
                    tokio::time::sleep(retry_delay(attempt)).await;
                    continue;
                }
                crate::diagnostics::record(
                    "INFO",
                    format!("GPSD: connecté à {} (tentative {attempt})", config.address),
                );
                attempt = 0;
                let mut splitter = LineSplitter::with_max(MAX_JSON_LINE);
                let mut buffer = [0u8; 2048];
                loop {
                    match tokio::time::timeout(READ_TIMEOUT, stream.read(&mut buffer)).await {
                        Ok(Ok(0)) => {
                            crate::diagnostics::record(
                                "WARN",
                                format!("GPSD: {} a fermé la connexion", config.address),
                            );
                            break;
                        }
                        Ok(Ok(count)) => {
                            for line in splitter.push(&buffer[..count]) {
                                if let Some(update) = crate::diagnostics::survive(|| {
                                    decoder.apply(&line, Instant::now())
                                }) {
                                    if update.boat_changed {
                                        let mut boat = decoder.boat;
                                        boat.source_connected = true;
                                        let _ = feed.boat.send(boat);
                                    }
                                    if let Some(position) = update.track_point {
                                        let _ = feed.track.send(position);
                                    }
                                }
                            }
                        }
                        Ok(Err(error)) => {
                            crate::diagnostics::record(
                                "WARN",
                                format!("GPSD: erreur de lecture: {error}"),
                            );
                            break;
                        }
                        Err(_) => {
                            crate::diagnostics::record(
                                "WARN",
                                format!(
                                    "GPSD: aucune donnée depuis {}s; reconnexion",
                                    READ_TIMEOUT.as_secs()
                                ),
                            );
                            break;
                        }
                    }
                }
            }
            Ok(Err(error)) => {
                crate::diagnostics::record(
                    "WARN",
                    format!(
                        "GPSD: connexion à {} échouée (tentative {attempt}): {error}",
                        config.address
                    ),
                );
            }
            Err(_) => {
                crate::diagnostics::record(
                    "WARN",
                    format!("GPSD: connexion à {} trop longue", config.address),
                );
            }
        }
        tokio::time::sleep(retry_delay(attempt)).await;
    }
}

fn retry_delay(attempt: u64) -> Duration {
    Duration::from_secs(attempt.clamp(1, 10))
}

#[derive(Debug, Default)]
struct Update {
    boat_changed: bool,
    track_point: Option<(f64, f64)>,
}

struct Decoder {
    boat: BoatState,
    guard: FixGuard,
}

impl Default for Decoder {
    fn default() -> Self {
        Self {
            boat: BoatState::default(),
            guard: FixGuard::default(),
        }
    }
}

impl Decoder {
    fn apply(&mut self, line: &str, now: Instant) -> Update {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return Update::default();
        };
        match value.get("class").and_then(Value::as_str) {
            Some("TPV") => self.tpv(&value, now),
            Some("ATT") => self.att(&value, now),
            _ => Update::default(),
        }
    }

    fn tpv(&mut self, value: &Value, now: Instant) -> Update {
        let Some(mode) = number(value, "mode") else {
            return Update::default();
        };
        if mode < 2.0 {
            self.boat.position_valid = false;
            return Update {
                boat_changed: true,
                track_point: None,
            };
        }

        let (Some(latitude), Some(longitude)) = (number(value, "lat"), number(value, "lon")) else {
            return Update::default();
        };
        let position = (longitude, latitude);
        if !crate::geo_data::valid_position(position) || !self.guard.accept(position, now) {
            return Update::default();
        }
        self.boat.longitude = longitude;
        self.boat.latitude = latitude;
        self.boat.position_valid = true;
        self.boat.fixed_at = Some(now);
        if let Some(speed) = number(value, "speed").filter(|speed| *speed >= 0.0) {
            self.boat.speed_over_ground = speed;
        }
        if let Some(track) = number(value, "track") {
            self.boat.course_over_ground = track.to_radians().rem_euclid(std::f64::consts::TAU);
        }
        if let Some(time) = value.get("time").and_then(Value::as_str) {
            if let Ok(date) = chrono::DateTime::parse_from_rfc3339(time) {
                self.boat.gps_date = Some(date.date_naive());
            }
        }
        Update {
            boat_changed: true,
            track_point: Some(position),
        }
    }

    fn att(&mut self, value: &Value, now: Instant) -> Update {
        let mut changed = false;
        if let Some(heading) = number(value, "heading") {
            self.boat.heading = Some(heading.to_radians().rem_euclid(std::f64::consts::TAU));
            self.boat.heading_at = Some(now);
            changed = true;
        }
        if let Some(variation) = number(value, "magvar").or_else(|| number(value, "mag_var")) {
            self.boat.variation = Some(variation);
            self.boat.variation_at = Some(now);
            changed = true;
        }
        Update {
            boat_changed: changed,
            track_point: None,
        }
    }
}

fn number(value: &Value, field: &str) -> Option<f64> {
    value
        .get(field)
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpv_updates_position_speed_course_and_date() {
        let now = Instant::now();
        let mut decoder = Decoder::default();
        let update = decoder.apply(
            r#"{"class":"TPV","mode":3,"lat":48.4,"lon":-4.5,"speed":5.2,"track":90.0,"time":"2026-12-11T04:00:00Z"}"#,
            now,
        );
        assert!(update.boat_changed);
        assert_eq!(update.track_point, Some((-4.5, 48.4)));
        assert!(decoder.boat.position_valid);
        assert_eq!(decoder.boat.speed_over_ground, 5.2);
        assert!((decoder.boat.course_over_ground - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(
            decoder.boat.gps_date,
            chrono::NaiveDate::from_ymd_opt(2026, 12, 11)
        );
    }

    #[test]
    fn a_tpv_without_fix_keeps_the_position_and_marks_it_invalid() {
        let now = Instant::now();
        let mut decoder = Decoder::default();
        decoder.apply(r#"{"class":"TPV","mode":3,"lat":48.4,"lon":-4.5}"#, now);
        let update = decoder.apply(r#"{"class":"TPV","mode":1}"#, now);
        assert!(update.boat_changed);
        assert!(!decoder.boat.position_valid);
        assert_eq!(decoder.boat.position(), (-4.5, 48.4));
    }

    #[test]
    fn att_updates_true_heading_and_magnetic_variation() {
        let now = Instant::now();
        let mut decoder = Decoder::default();
        let update = decoder.apply(r#"{"class":"ATT","heading":180.0,"mag_var":-3.5}"#, now);
        assert!(update.boat_changed);
        assert!((decoder.boat.heading.unwrap() - std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(decoder.boat.variation, Some(-3.5));
    }

    #[test]
    fn invalid_tpv_coordinates_are_ignored() {
        let mut decoder = Decoder::default();
        let update = decoder.apply(
            r#"{"class":"TPV","mode":3,"lat":91.0,"lon":0.0}"#,
            Instant::now(),
        );
        assert!(!update.boat_changed);
        assert!(!decoder.boat.position_valid);
    }
}
