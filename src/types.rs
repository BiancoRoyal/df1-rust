/// DF1-Dateitypen fuer Typed Logical Read/Write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FileType {
    Output = 0x82,
    Input = 0x83,
    Status = 0x84,
    Bit = 0x85,
    Timer = 0x86,
    Counter = 0x87,
    Control = 0x88,
    Integer = 0x89,
    Floating = 0x8A,
    String = 0x8B,
    ASCII = 0x8C,
    Bcd = 0x8D,
    Boolean = 0x8E,
}

impl FileType {
    /// Gibt den Rohwert zurueck, der im DF1-Rahmen uebertragen wird.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Berechnet die Anzahl Bytes, die ein Element dieses Dateityps typischerweise umfasst.
    ///
    /// Die Werte basieren auf den Angaben aus der DF1-Referenz fuer SLC/PLC-5.
    #[must_use]
    pub const fn element_byte_width(self) -> u16 {
        match self {
            FileType::Output | FileType::Input | FileType::Status => 2,
            FileType::Bit => 1,
            FileType::Timer | FileType::Counter | FileType::Control => 6,
            FileType::Integer | FileType::Boolean => 2,
            FileType::Floating => 4,
            FileType::String => 84,
            FileType::ASCII => 2,
            FileType::Bcd => 2,
        }
    }
}

/// PLC-Betriebsmodi fuer das Kommando "Change Mode" (0x21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PlcMode {
    Program = 0x06,
    Run = 0x0A,
    RemoteProgram = 0x02,
    RemoteRun = 0x03,
    RemoteTest = 0x04,
    Test = 0x0B,
}

impl PlcMode {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Beschreibung einer DF1-Adresse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Address {
    pub file: u8,
    pub file_type: FileType,
    pub element: u16,
    pub sub_element: u8,
}

impl Address {
    /// Erstellt eine Adresse ohne Sub-Element.
    #[must_use]
    pub const fn new(file_type: FileType, file: u8, element: u16) -> Self {
        Self {
            file,
            file_type,
            element,
            sub_element: 0,
        }
    }

    /// Erstellt eine Adresse inklusive Sub-Element.
    #[must_use]
    pub const fn with_sub_element(
        file_type: FileType,
        file: u8,
        element: u16,
        sub_element: u8,
    ) -> Self {
        Self {
            file,
            file_type,
            element,
            sub_element,
        }
    }

    #[must_use]
    pub(crate) fn encode(&self) -> [u8; 6] {
        let element_bytes = self.element.to_le_bytes();
        [
            self.file,
            self.file_type.as_u8(),
            element_bytes[0],
            element_bytes[1],
            self.sub_element,
            0x00,
        ]
    }
}
