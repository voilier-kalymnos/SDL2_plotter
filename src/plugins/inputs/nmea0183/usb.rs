//! Direct serial input for USB GPS receivers.

use std::io::{self, Read};
use std::thread;
use std::time::Duration;

use crate::config::UsbConfig;
use crate::feed::LiveFeed;

use super::transport::LineSplitter;
use super::{publish_line, Decoder};

const READ_TIMEOUT: Duration = Duration::from_secs(1);
const RETRY_DELAY: Duration = Duration::from_secs(5);

pub(super) async fn run(config: UsbConfig, feed: LiveFeed) {
    let result = tokio::task::spawn_blocking(move || run_blocking(config, feed)).await;
    if let Err(error) = result {
        crate::diagnostics::record("ERROR", format!("Tâche USB GPS arrêtée: {error}"));
    }
}

fn run_blocking(config: UsbConfig, feed: LiveFeed) -> ! {
    let mut decoder = Decoder::with_talker(&config.talker);
    let mut last_bound = std::time::Instant::now();
    let mut attempt = 0u64;

    loop {
        attempt += 1;
        match serialport::new(&config.port, config.baud_rate)
            .timeout(READ_TIMEOUT)
            .open()
        {
            Ok(mut port) => {
                crate::diagnostics::record(
                    "INFO",
                    format!(
                        "GPS USB connecté sur {} à {} bauds (tentative {attempt})",
                        config.port, config.baud_rate
                    ),
                );
                attempt = 0;
                let mut splitter = LineSplitter::default();
                let mut buffer = [0u8; 512];
                loop {
                    match port.read(&mut buffer) {
                        Ok(0) => {
                            crate::diagnostics::record(
                                "WARN",
                                format!("GPS USB: {} a fermé le port", config.port),
                            );
                            break;
                        }
                        Ok(count) => {
                            for line in splitter.push(&buffer[..count]) {
                                publish_line(&mut decoder, &feed, &line, &mut last_bound);
                            }
                        }
                        Err(error) if is_timeout(&error) => {}
                        Err(error) => {
                            crate::diagnostics::record(
                                "WARN",
                                format!("GPS USB: erreur de lecture sur {}: {error}", config.port),
                            );
                            break;
                        }
                    }
                }
            }
            Err(error) => {
                crate::diagnostics::record(
                    "WARN",
                    format!(
                        "GPS USB: ouverture de {} échouée (tentative {attempt}): {error}",
                        config.port
                    ),
                );
            }
        }
        thread::sleep(RETRY_DELAY);
    }
}

fn is_timeout(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}
