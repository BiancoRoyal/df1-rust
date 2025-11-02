//! Fehlertypen f?r die DF1-Protokoll-Implementierung

use thiserror::Error;

/// Result-Typ f?r DF1-Operationen
pub type Result<T> = std::result::Result<T, Df1Error>;

/// Fehlertypen f?r DF1-Protokoll-Operationen
#[derive(Error, Debug)]
pub enum Df1Error {
    #[error("I/O-Fehler: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serieller Port-Fehler: {0}")]
    Serial(#[from] tokio_serial::Error),

    #[error("Timeout beim Warten auf Antwort")]
    Timeout,

    #[error("Ung?ltige Checksumme (erwartet: {expected:#04x}, erhalten: {received:#04x})")]
    InvalidChecksum { expected: u16, received: u16 },

    #[error("Ung?ltiges Frame-Format: {0}")]
    InvalidFrame(String),

    #[error("Ung?ltige Frame-L?nge: {0}")]
    InvalidFrameLength(String),

    #[error("Ung?ltige Adresse: {0}")]
    InvalidAddress(String),

    #[error("NAK empfangen")]
    Nak,

    #[error("DF1-Protokollfehler: Status {status:#04x}")]
    ProtocolError { status: u8 },

    #[error("Ung?ltiger Befehl: {0}")]
    InvalidCommand(String),

    #[error("Nicht unterst?tzter Modus: {0}")]
    UnsupportedMode(String),

    #[error("Verbindungsfehler: {0}")]
    ConnectionError(String),

    #[error("Maximale Anzahl von Wiederholungsversuchen erreicht")]
    MaxRetriesExceeded,

    #[error("DLE-Stuffing-Fehler: {0}")]
    DleStuffingError(String),

    #[error("Dekodierungsfehler: {0}")]
    DecodingError(String),

    #[error("Kodierungsfehler: {0}")]
    EncodingError(String),

    #[error("Antwort-Timeout nach {0}ms")]
    ResponseTimeout(u64),

    #[error("Unerwartete Antwort: {0}")]
    UnexpectedResponse(String),
}

impl Df1Error {
    /// Gibt zur?ck, ob der Fehler als vor?bergehend betrachtet werden kann
    /// und ein Wiederholungsversuch sinnvoll ist
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Df1Error::Timeout
                | Df1Error::Nak
                | Df1Error::ResponseTimeout(_)
                | Df1Error::ProtocolError { status: 0x10 } // Buffer full
                | Df1Error::ProtocolError { status: 0x20 } // Node problem
        )
    }

    /// Konvertiert einen Protokoll-Statuscode in einen Df1Error
    pub fn from_status(status: u8) -> Self {
        Df1Error::ProtocolError { status }
    }
}
