use crate::types::Address;

/// DF1-Befehlscodes gemaess Rockwell-Dokumentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CommandCode {
    PlcReadDiagnosticStatus = 0x03,
    PlcWriteDiagnosticStatus = 0x04,
    DlRead = 0x0F,
    DlWrite = 0x10,
    DlMaskWrite = 0x11,
    DlProtectedRead = 0x12,
    DlProtectedWrite = 0x13,
    PlcForceSingleIo = 0x07,
    PlcUnforceSingleIo = 0x08,
    PlcForceMultipleIo = 0x09,
    PlcUnforceMultipleIo = 0x0A,
    PlcReadIoStatus = 0x0B,
    PlcReadScannerStatus = 0x0C,
    PlcReadQueueStatus = 0x0D,
    PlcReset = 0x0E,
    PlcChangeMode = 0x21,
    PlcClearFaults = 0x50,
}

impl CommandCode {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// DF1-Befehl mit Nutzlast und optionaler Antworterwartung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    code: CommandCode,
    payload: Vec<u8>,
    expects_reply: bool,
}

impl Command {
    /// Erstellt einen neuen Befehl mit Antworterwartung.
    #[must_use]
    pub fn new(code: CommandCode, payload: Vec<u8>) -> Self {
        Self {
            code,
            payload,
            expects_reply: true,
        }
    }

    /// Erstellt einen Befehl mit explizitem Reply-Flag.
    #[must_use]
    pub fn with_reply(code: CommandCode, payload: Vec<u8>, expects_reply: bool) -> Self {
        Self {
            code,
            payload,
            expects_reply,
        }
    }

    #[must_use]
    pub const fn code(&self) -> CommandCode {
        self.code
    }

    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    #[must_use]
    pub fn into_payload(self) -> Vec<u8> {
        self.payload
    }

    #[must_use]
    pub const fn expects_reply(&self) -> bool {
        self.expects_reply
    }

    /// Typed Logical Read (0x0F): Liest `count` Elemente aus der angegebenen Datei.
    #[must_use]
    pub fn typed_logical_read(address: Address, count: u16) -> Self {
        let mut payload = Vec::with_capacity(8);
        payload.extend_from_slice(&address.encode());
        payload.extend_from_slice(&count.to_le_bytes());
        Self::new(CommandCode::DlRead, payload)
    }

    /// Typed Logical Write (0x10): Schreibt 16-Bit-Werte.
    #[must_use]
    pub fn typed_logical_write_words(address: Address, words: &[u16]) -> Self {
        let mut payload = Vec::with_capacity(8 + words.len() * 2);
        payload.extend_from_slice(&address.encode());
        payload.extend_from_slice(&(words.len() as u16).to_le_bytes());
        for word in words {
            payload.extend_from_slice(&word.to_le_bytes());
        }
        Self::new(CommandCode::DlWrite, payload)
    }

    /// Typed Logical Write (0x10): Schreibt Rohbytes (z. B. fuer Bit-Dateien).
    #[must_use]
    pub fn typed_logical_write_bytes(address: Address, data: &[u8]) -> Self {
        let mut payload = Vec::with_capacity(8 + data.len());
        payload.extend_from_slice(&address.encode());
        payload.extend_from_slice(&(data.len() as u16).to_le_bytes());
        payload.extend_from_slice(data);
        Self::new(CommandCode::DlWrite, payload)
    }

    /// Typed Logical Mask Write (0x11): wendet eine Bit-Maske an.
    #[must_use]
    pub fn typed_logical_mask_write(address: Address, and_mask: u16, or_mask: u16) -> Self {
        let mut payload = Vec::with_capacity(10);
        payload.extend_from_slice(&address.encode());
        payload.extend_from_slice(&1u16.to_le_bytes());
        payload.extend_from_slice(&and_mask.to_le_bytes());
        payload.extend_from_slice(&or_mask.to_le_bytes());
        Self::new(CommandCode::DlMaskWrite, payload)
    }

    /// Protected Typed Logical Read (0x12) mit Passwort.
    #[must_use]
    pub fn protected_typed_logical_read(address: Address, count: u16, password: u16) -> Self {
        let mut payload = Vec::with_capacity(10);
        payload.extend_from_slice(&address.encode());
        payload.extend_from_slice(&count.to_le_bytes());
        payload.extend_from_slice(&password.to_le_bytes());
        Self::new(CommandCode::DlProtectedRead, payload)
    }

    /// Protected Typed Logical Write (0x13) mit Passwort.
    #[must_use]
    pub fn protected_typed_logical_write(address: Address, data: &[u8], password: u16) -> Self {
        let mut payload = Vec::with_capacity(10 + data.len());
        payload.extend_from_slice(&address.encode());
        payload.extend_from_slice(&(data.len() as u16).to_le_bytes());
        payload.extend_from_slice(&password.to_le_bytes());
        payload.extend_from_slice(data);
        Self::new(CommandCode::DlProtectedWrite, payload)
    }

    /// Fordert den aktuellen Link-Status der Steuerung an.
    #[must_use]
    pub fn read_link_status() -> Self {
        Self::new(CommandCode::PlcReadDiagnosticStatus, Vec::new())
    }

    /// Fordert den I/O-Status an.
    #[must_use]
    pub fn read_io_status() -> Self {
        Self::new(CommandCode::PlcReadIoStatus, Vec::new())
    }

    /// Setzt die Steuerung in den angegebenen Betriebsmodus (Run, Prog, Test).
    #[must_use]
    pub fn change_mode(mode: u8) -> Self {
        Self::new(CommandCode::PlcChangeMode, vec![mode])
    }

    /// Loescht anstehende Fehler in der Steuerung.
    #[must_use]
    pub fn clear_faults() -> Self {
        Self::new(CommandCode::PlcClearFaults, Vec::new())
    }

    /// Erstellt einen benutzerdefinierten Befehl.
    #[must_use]
    pub fn raw(code: CommandCode, payload: Vec<u8>, expects_reply: bool) -> Self {
        Self::with_reply(code, payload, expects_reply)
    }
}
