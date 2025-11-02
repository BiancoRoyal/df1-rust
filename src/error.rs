use std::io;
use std::time::Duration;

use thiserror::Error;

/// Fehler, die w?hrend der DF1-Kommunikation auftreten k?nnen.
#[derive(Debug, Error)]
pub enum Df1Error {
    /// Fehler beim Zugriff auf das zugrunde liegende I/O-Objekt.
    #[error("I/O-Fehler: {0}")]
    Io(#[from] io::Error),

    /// Rahmen konnte nicht korrekt dekodiert werden.
    #[error("Ung?ltiger DF1-Rahmen: {0}")]
    Frame(String),

    /// Die CRC-Pr?fsumme stimmte nicht mit dem berechneten Wert ?berein.
    #[error("CRC-Pr?fsumme ung?ltig (erwartet {expected:04X}, erhalten {actual:04X})")]
    Crc { expected: u16, actual: u16 },

    /// Der Kommunikationspartner antwortete mit einem NAK.
    #[error("Befehl wurde mit NAK beantwortet")]
    NegativeAck,

    /// Es wurde ein unbekanntes ACK/NAK-Kennzeichen empfangen.
    #[error("Unerwartete Handshake-Antwort: {0:#04x}")]
    UnexpectedAck(u8),

    /// Es wurde kein ACK innerhalb der vorgegebenen Zeit empfangen.
    #[error("Timeout beim Warten auf ACK nach {timeout:?}")]
    AckTimeout { timeout: Duration },

    /// Es wurde keine Antwort innerhalb der vorgegebenen Zeit empfangen.
    #[error("Timeout beim Warten auf Antwort nach {timeout:?}")]
    ReplyTimeout { timeout: Duration },

    /// Antwort enth?lt einen von der SPS gemeldeten Fehlercode.
    #[error("PLC meldet Fehlercode {code:#04x} (erweitert {extended:#04x})")]
    PlcError { code: u8, extended: u8 },

    /// Antwortkennung entspricht nicht dem gesendeten TNS.
    #[error(
        "Antwort enthielt nicht die erwartete TNS-Kennung (erwartet {expected}, erhalten {actual})"
    )]
    MismatchedTns { expected: u16, actual: u16 },

    /// Antwort kam von einer anderen Station als erwartet.
    #[error(
        "Antwort-Adressen stimmen nicht mit der Anfrage ?berein (Quelle {actual_source:#04x}, Ziel {actual_dest:#04x})"
    )]
    MismatchedStations { actual_source: u8, actual_dest: u8 },

    /// Verallgemeinerter Rahmen-Status, falls ein nicht n?her spezifizierter Fehler ?bertragen wurde.
    #[error("SPS meldet Status {status:#04x}")]
    Status { status: u8 },
}

impl Df1Error {
    pub(crate) fn frame_error(msg: impl Into<String>) -> Self {
        Self::Frame(msg.into())
    }
}
