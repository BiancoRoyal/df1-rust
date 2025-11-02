use thiserror::Error;

/// Fehler, die bei der DF1-Kommunikation auftreten k?nnen
#[derive(Debug, Error)]
pub enum Df1Error {
    /// Frame-Format-Fehler
    #[error("Invalid frame format: {0}")]
    InvalidFrame(String),

    /// Checksum-Fehler
    #[error("Checksum mismatch: expected {expected:02X}, got {actual:02X}")]
    ChecksumMismatch { expected: u8, actual: u8 },

    /// Timeout-Fehler
    #[error("Timeout while waiting for response")]
    Timeout,

    /// IO-Fehler
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Serial-Port-Fehler
    #[error("Serial port error: {0}")]
    SerialPort(String),

    /// Protokoll-Fehler vom PLC
    #[error("PLC protocol error: {0:02X}")]
    ProtocolError(u8),

    /// Unbekannter Command-Typ
    #[error("Unknown command type: {0:02X}")]
    UnknownCommand(u8),

    /// Unbekannter Status-Code
    #[error("Unknown status code: {0:02X}")]
    UnknownStatus(u8),

    /// Ung?ltige Adresse
    #[error("Invalid address: {0}")]
    InvalidAddress(String),

    /// Ung?ltige Datenl?nge
    #[error("Invalid data length: {0}")]
    InvalidDataLength(usize),

    /// Nicht verbunden
    #[error("Not connected to PLC")]
    NotConnected,

    /// Verbindungsfehler
    #[error("Connection error: {0}")]
    ConnectionError(String),
}

/// Result-Typ f?r DF1-Operationen
pub type Result<T> = std::result::Result<T, Df1Error>;
