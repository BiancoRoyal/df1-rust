use crate::error::{Df1Error, Result};
use crate::frame::Df1Frame;
use bytes::{BufMut, Bytes};
use serde::{Deserialize, Serialize};

/// DF1 Command-Funktionen
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Command {
    /// Protected Read (mit Wiederholung)
    ProtectedRead = 0x0F,
    /// Protected Write (mit Wiederholung)
    ProtectedWrite = 0x10,
    /// Protected Typed Logical Read
    ProtectedTypedLogicalRead = 0xA1,
    /// Protected Typed Logical Write
    ProtectedTypedLogicalWrite = 0xAA,
    /// Protected Write (ohne Wiederholung)
    ProtectedWriteNoRepeat = 0x11,
    /// Clear Protected Read
    ClearProtectedRead = 0x0E,
    /// Clear Protected Write
    ClearProtectedWrite = 0x0D,
    /// Reset Ring
    ResetRing = 0x0C,
    /// Ring Status
    RingStatus = 0x0B,
    /// Protected Read (ohne Wiederholung)
    ProtectedReadNoRepeat = 0x0A,
}

impl TryFrom<u8> for Command {
    type Error = Df1Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x0F => Ok(Command::ProtectedRead),
            0x10 => Ok(Command::ProtectedWrite),
            0xA1 => Ok(Command::ProtectedTypedLogicalRead),
            0xAA => Ok(Command::ProtectedTypedLogicalWrite),
            0x11 => Ok(Command::ProtectedWriteNoRepeat),
            0x0E => Ok(Command::ClearProtectedRead),
            0x0D => Ok(Command::ClearProtectedWrite),
            0x0C => Ok(Command::ResetRing),
            0x0B => Ok(Command::RingStatus),
            0x0A => Ok(Command::ProtectedReadNoRepeat),
            _ => Err(Df1Error::UnknownCommand(value)),
        }
    }
}

/// DF1 Status-Codes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Status {
    /// Erfolgreich
    Success = 0x00,
    /// Allgemeiner Fehler
    GeneralError = 0x01,
    /// Ung?ltiger Command
    InvalidCommand = 0x02,
    /// Ung?ltige Adresse
    InvalidAddress = 0x03,
    /// Ung?ltige Datentyp-Kombination
    InvalidDataTypeCombination = 0x04,
    /// Ung?ltige Dateinummer
    InvalidFileNumber = 0x05,
    /// Ung?ltige Dateigr??e
    InvalidFileSize = 0x06,
    /// Datei existiert nicht
    FileDoesNotExist = 0x07,
    /// Ung?ltiger Dateityp
    InvalidFileType = 0x08,
    /// Kann nicht aktivieren
    CannotActivate = 0x09,
    /// Bereits aktiviert
    AlreadyActive = 0x0A,
    /// Datei ist gesch?tzt
    FileProtected = 0x0B,
    /// ?berschreitet maximale Dateigr??e
    ExceedsMaxFileSize = 0x0C,
    /// Keine Berechtigung
    NoPermission = 0x0D,
    /// Ung?ltiger Offset
    InvalidOffset = 0x0E,
    /// Ung?ltige Datenl?nge
    InvalidDataLength = 0x0F,
    /// Allgemeiner Fehler (alternativ)
    GeneralErrorAlt = 0xFF,
}

impl TryFrom<u8> for Status {
    type Error = Df1Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x00 => Ok(Status::Success),
            0x01 => Ok(Status::GeneralError),
            0x02 => Ok(Status::InvalidCommand),
            0x03 => Ok(Status::InvalidAddress),
            0x04 => Ok(Status::InvalidDataTypeCombination),
            0x05 => Ok(Status::InvalidFileNumber),
            0x06 => Ok(Status::InvalidFileSize),
            0x07 => Ok(Status::FileDoesNotExist),
            0x08 => Ok(Status::InvalidFileType),
            0x09 => Ok(Status::CannotActivate),
            0x0A => Ok(Status::AlreadyActive),
            0x0B => Ok(Status::FileProtected),
            0x0C => Ok(Status::ExceedsMaxFileSize),
            0x0D => Ok(Status::NoPermission),
            0x0E => Ok(Status::InvalidOffset),
            0x0F => Ok(Status::InvalidDataLength),
            0xFF => Ok(Status::GeneralErrorAlt),
            _ => Err(Df1Error::UnknownStatus(value)),
        }
    }
}

/// Datei-Typen f?r DF1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum FileType {
    /// Binary (B)
    Binary = 0x00,
    /// ASCII (A)
    Ascii = 0x01,
    /// User (U)
    User = 0x02,
    /// Output (O)
    Output = 0x03,
    /// Input (I)
    Input = 0x04,
    /// Status (S)
    Status = 0x05,
    /// Bit (BT)
    Bit = 0x06,
    /// Timer (T)
    Timer = 0x07,
    /// Counter (C)
    Counter = 0x08,
    /// Control (R)
    Control = 0x09,
    /// Integer (N)
    Integer = 0x0A,
    /// Float (F)
    Float = 0x0B,
    /// String (ST)
    String = 0x0C,
}

impl TryFrom<u8> for FileType {
    type Error = Df1Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x00 => Ok(FileType::Binary),
            0x01 => Ok(FileType::Ascii),
            0x02 => Ok(FileType::User),
            0x03 => Ok(FileType::Output),
            0x04 => Ok(FileType::Input),
            0x05 => Ok(FileType::Status),
            0x06 => Ok(FileType::Bit),
            0x07 => Ok(FileType::Timer),
            0x08 => Ok(FileType::Counter),
            0x09 => Ok(FileType::Control),
            0x0A => Ok(FileType::Integer),
            0x0B => Ok(FileType::Float),
            0x0C => Ok(FileType::String),
            _ => Err(Df1Error::InvalidFrame(format!("Unknown file type: {value:02X}"))),
        }
    }
}

/// Adresse f?r DF1-Zugriffe
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// Dateinummer
    pub file_number: u8,
    /// Dateityp
    pub file_type: FileType,
    /// Elementnummer
    pub element: u16,
    /// Sub-Element (f?r Bit-Zugriffe)
    pub sub_element: u8,
}

impl Address {
    /// Erstellt eine neue Adresse
    pub fn new(file_number: u8, file_type: FileType, element: u16, sub_element: u8) -> Self {
        Self {
            file_number,
            file_type,
            element,
            sub_element,
        }
    }

    /// Erstellt eine Adresse f?r einen Integer-Wert
    pub fn integer(file_number: u8, element: u16) -> Self {
        Self::new(file_number, FileType::Integer, element, 0)
    }

    /// Erstellt eine Adresse f?r einen Bit-Wert
    pub fn bit(file_number: u8, element: u16, sub_element: u8) -> Self {
        Self::new(file_number, FileType::Bit, element, sub_element)
    }

    /// Serialisiert die Adresse in Bytes
    pub fn serialize(&self) -> Bytes {
        let mut buf = bytes::BytesMut::new();
        buf.put_u8(self.file_number);
        buf.put_u8(self.file_type as u8);
        buf.put_u16_le(self.element);
        buf.put_u8(self.sub_element);
        buf.freeze()
    }
}

/// Read-Request f?r Protected Read
#[derive(Debug, Clone)]
pub struct ReadRequest {
    /// Start-Adresse
    pub start_address: Address,
    /// Anzahl der zu lesenden Elemente
    pub element_count: u16,
}

impl ReadRequest {
    /// Erstellt einen neuen Read-Request
    pub fn new(start_address: Address, element_count: u16) -> Self {
        Self {
            start_address,
            element_count,
        }
    }

    /// Konvertiert den Request in einen DF1 Frame
    pub fn to_frame(&self, destination: u8, source: u8, transaction: u16) -> Df1Frame {
        let mut data = bytes::BytesMut::new();
        data.extend_from_slice(&self.start_address.serialize());
        data.put_u16_le(self.element_count);
        
        Df1Frame::request(
            destination,
            source,
            Command::ProtectedRead as u8,
            transaction,
            data.freeze(),
        )
    }
}

/// Write-Request f?r Protected Write
#[derive(Debug, Clone)]
pub struct WriteRequest {
    /// Start-Adresse
    pub start_address: Address,
    /// Zu schreibende Daten
    pub data: Bytes,
}

impl WriteRequest {
    /// Erstellt einen neuen Write-Request
    pub fn new(start_address: Address, data: Bytes) -> Self {
        Self {
            start_address,
            data,
        }
    }

    /// Konvertiert den Request in einen DF1 Frame
    pub fn to_frame(&self, destination: u8, source: u8, transaction: u16) -> Df1Frame {
        let mut payload = bytes::BytesMut::new();
        payload.extend_from_slice(&self.start_address.serialize());
        payload.put_u16_le(self.data.len() as u16);
        payload.extend_from_slice(&self.data);
        
        Df1Frame::request(
            destination,
            source,
            Command::ProtectedWrite as u8,
            transaction,
            payload.freeze(),
        )
    }
}

/// Response vom PLC
#[derive(Debug, Clone)]
pub struct ReadResponse {
    /// Status
    pub status: Status,
    /// Gelesene Daten
    pub data: Bytes,
}

impl ReadResponse {
    /// Parst eine Response aus einem Frame
    pub fn from_frame(frame: &Df1Frame) -> Result<Self> {
        let status = Status::try_from(frame.status)?;
        Ok(Self {
            status,
            data: frame.data.clone(),
        })
    }
}

/// Write-Response vom PLC
#[derive(Debug, Clone)]
pub struct WriteResponse {
    /// Status
    pub status: Status,
}

impl WriteResponse {
    /// Parst eine Response aus einem Frame
    pub fn from_frame(frame: &Df1Frame) -> Result<Self> {
        let status = Status::try_from(frame.status)?;
        Ok(Self {
            status,
        })
    }
}
