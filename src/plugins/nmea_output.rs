use crate::config::{NmeaOutputConfig, NmeaOutputTransport};
use std::io::Write;
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError, TrySendError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) struct NmeaOutput {
    sentences: mpsc::SyncSender<String>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl NmeaOutput {
    pub(crate) fn start(config: &NmeaOutputConfig) -> Option<Self> {
        if !config.enabled {
            return None;
        }
        let (sentences, receiver) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let transport = config.transport;
        let address = config.address.clone();
        let thread = thread::spawn(move || match transport {
            NmeaOutputTransport::Tcp => run_client(address, receiver, worker_stop),
            NmeaOutputTransport::Server => run_server(address, receiver, worker_stop),
        });
        Some(Self {
            sentences,
            stop,
            thread: Some(thread),
        })
    }

    pub(crate) fn send(&self, sentence: String) {
        match self.sentences.try_send(sentence) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                crate::diagnostics::record("WARN", "Sortie NMEA ignorée: file pleine")
            }
            Err(TrySendError::Disconnected(_)) => {
                crate::diagnostics::record("WARN", "Sortie NMEA indisponible")
            }
        }
    }
}

impl Drop for NmeaOutput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run_client(address: String, receiver: mpsc::Receiver<String>, stop: Arc<AtomicBool>) {
    let mut stream = None;
    while !stop.load(Ordering::Relaxed) {
        let mut sentence = match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(sentence) => sentence,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        loop {
            match receiver.try_recv() {
                Ok(newest) => sentence = newest,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if stream.is_none() {
            match connect(&address) {
                Ok(candidate) => {
                    crate::diagnostics::record(
                        "INFO",
                        format!("Sortie NMEA connectée à {address}"),
                    );
                    stream = Some(candidate);
                }
                Err(error) => {
                    crate::diagnostics::record(
                        "WARN",
                        format!("Sortie NMEA: connexion à {address} échouée: {error}"),
                    );
                    continue;
                }
            }
        }
        if let Some(candidate) = stream.as_mut() {
            if let Err(error) = candidate.write_all(sentence.as_bytes()) {
                crate::diagnostics::record("WARN", format!("Sortie NMEA interrompue: {error}"));
                stream = None;
            }
        }
    }
}

fn run_server(address: String, receiver: mpsc::Receiver<String>, stop: Arc<AtomicBool>) {
    let listener = loop {
        match TcpListener::bind(&address) {
            Ok(listener) => break listener,
            Err(error) => {
                crate::diagnostics::record(
                    "ERROR",
                    format!("Sortie NMEA: écoute impossible sur {address}: {error}"),
                );
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_secs(2));
            }
        }
    };
    if let Err(error) = listener.set_nonblocking(true) {
        crate::diagnostics::record(
            "ERROR",
            format!("Sortie NMEA: écoute non bloquante impossible: {error}"),
        );
        return;
    }
    crate::diagnostics::record("INFO", format!("Sortie NMEA en écoute sur {address}"));

    let mut stream = None;
    let mut latest = None;
    let mut pending = None;
    while !stop.load(Ordering::Relaxed) {
        loop {
            match receiver.try_recv() {
                Ok(sentence) => {
                    latest = Some(sentence.clone());
                    pending = Some(sentence);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if stream.is_none() {
            match listener.accept() {
                Ok((candidate, peer)) => {
                    if let Err(error) = candidate.set_nonblocking(false) {
                        crate::diagnostics::record(
                            "WARN",
                            format!("Sortie NMEA: mode bloquant impossible: {error}"),
                        );
                        continue;
                    }
                    if let Err(error) = candidate.set_write_timeout(Some(WRITE_TIMEOUT)) {
                        crate::diagnostics::record(
                            "WARN",
                            format!("Sortie NMEA: délai d'écriture impossible: {error}"),
                        );
                    }
                    crate::diagnostics::record("INFO", format!("Sortie NMEA connectée par {peer}"));
                    stream = Some(candidate);
                    if let (Some(candidate), Some(sentence)) = (stream.as_mut(), latest.as_ref()) {
                        if let Err(error) = candidate.write_all(sentence.as_bytes()) {
                            crate::diagnostics::record(
                                "WARN",
                                format!("Sortie NMEA interrompue: {error}"),
                            );
                            stream = None;
                        } else {
                            pending = None;
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => crate::diagnostics::record(
                    "WARN",
                    format!("Sortie NMEA: erreur d'écoute: {error}"),
                ),
            }
        }
        if let (Some(candidate), Some(sentence)) = (stream.as_mut(), pending.take()) {
            if let Err(error) = candidate.write_all(sentence.as_bytes()) {
                crate::diagnostics::record("WARN", format!("Sortie NMEA interrompue: {error}"));
                stream = None;
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn connect(address: &str) -> std::io::Result<TcpStream> {
    let address = address
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| std::io::Error::other("adresse sans destination"))?;
    let stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT)?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    Ok(stream)
}

pub(crate) fn apb_sentence(bearing_deg: f64, waypoint_id: usize) -> String {
    let body = format!(
        "GPAPB,A,A,0.00,L,N,V,V,{bearing_deg:.1},T,WP{},{bearing_deg:.1},T,{bearing_deg:.1},T",
        waypoint_id + 1
    );
    sentence(body)
}

pub(crate) fn rmb_sentence(
    distance_nm: f64,
    bearing_deg: f64,
    destination: (f64, f64),
    waypoint_id: usize,
) -> String {
    let (longitude, latitude) = destination;
    let (latitude, north) = coordinate(latitude, 2);
    let (longitude, east) = coordinate(longitude, 3);
    let north_south = if north { "N" } else { "S" };
    let east_west = if east { "E" } else { "W" };
    let body = format!(
        "GPRMB,A,0.00,L,,WP{},{latitude},{north_south},{longitude},{east_west},{distance_nm:.2},{bearing_deg:.1},0.0,A,A",
        waypoint_id + 1,
    );
    sentence(body)
}

fn coordinate(value: f64, degrees_width: usize) -> (String, bool) {
    let positive = value >= 0.0;
    let absolute = value.abs();
    let degrees = absolute.trunc();
    let minutes = (absolute - degrees) * 60.0;
    (
        format!("{degrees:0width$}{minutes:07.4}", width = degrees_width),
        positive,
    )
}

fn sentence(body: String) -> String {
    let checksum = body.bytes().fold(0u8, |checksum, byte| checksum ^ byte);
    format!("${body}*{checksum:02X}\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apb_sentence_contains_true_bearing_waypoint_and_checksum() {
        let sentence = apb_sentence(123.4, 2);
        assert_eq!(
            sentence,
            "$GPAPB,A,A,0.00,L,N,V,V,123.4,T,WP3,123.4,T,123.4,T*12\r\n"
        );
    }

    #[test]
    fn rmb_sentence_formats_destination_coordinates_and_checksum() {
        let sentence = rmb_sentence(12.34, 123.4, (-123.1773333, 49.286), 2);
        assert_eq!(
            sentence,
            "$GPRMB,A,0.00,L,,WP3,4917.1600,N,12310.6400,W,12.34,123.4,0.0,A,A*65\r\n"
        );
    }
}
