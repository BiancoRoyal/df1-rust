//! DF1-Protokoll-Befehle und Command-Codes

use crate::error::{Df1Error, Result};
use bytes::{BufMut, BytesMut};

/// DF1 Command Codes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CommandCode {
    /// Echo-Befehl (0x06) - Testet die Verbindung
    Echo = 0x06,
    /// Protected Typed Logical Read mit Three Address Fields (0x0F 0xA2)
    ProtectedTypedLogicalRead = 0xA2,
    /// Protected Typed Logical Write mit Three Address Fields (0x0F 0xAA)
    ProtectedTypedLogicalWrite = 0xAA,
    /// Unprotected Read (0x01)
    UnprotectedRead = 0x01,
    /// Unprotected Write (0x08)
    UnprotectedWrite = 0x08,
    /// Physical Read (0x02)
    PhysicalRead = 0x02,
    /// Physical Write (0x03)
    PhysicalWrite = 0x03,
    /// Diagnostic Status (0x06) - wird meist nicht verwendet
    DiagnosticStatus = 0x07,
}

impl CommandCode {
    /// Konvertiert einen u8 zu einem CommandCode
    pub fn from_u8(value: u8) -> Result<Self> {
        match value {
            0x06 => Ok(CommandCode::Echo),
            0xA2 => Ok(CommandCode::ProtectedTypedLogicalRead),
            0xAA => Ok(CommandCode::ProtectedTypedLogicalWrite),
            0x01 => Ok(CommandCode::UnprotectedRead),
            0x08 => Ok(CommandCode::UnprotectedWrite),
            0x02 => Ok(CommandCode::PhysicalRead),
            0x03 => Ok(CommandCode::PhysicalWrite),
            _ => Err(Df1Error::InvalidCommand(format!(
                "Unbekannter Command Code: {:#04x}",
                value
            ))),
        }
    }
}

/// DF1-Befehl mit Daten
#[derive(Debug, Clone)]
pub struct Command {
    /// Command Code
    pub code: CommandCode,
    /// Funktionscode (0x0F f?r protected typed commands)
    pub function_code: Option<u8>,
    /// Befehlsdaten
    pub data: Vec<u8>,
}

impl Command {
    /// Erstellt einen neuen Echo-Befehl
    pub fn echo(data: Vec<u8>) -> Self {
        Command {
            code: CommandCode::Echo,
            function_code: None,
            data,
        }
    }

    /// Erstellt einen Protected Typed Logical Read-Befehl
    ///
    /// # Parameter
    /// - `file_number`: Die Dateinummer (z.B. N7 = 7)
    /// - `file_type`: Der Dateityp (z.B. 0x89 f?r Integer)
    /// - `element_number`: Das Element in der Datei
    /// - `sub_element`: Das Sub-Element (optional, 0 wenn nicht verwendet)
    /// - `size`: Anzahl der zu lesenden Elemente
    pub fn protected_typed_read(
        file_number: u8,
        file_type: u8,
        element_number: u8,
        sub_element: u8,
        size: u8,
    ) -> Self {
        let mut data = BytesMut::new();
        data.put_u8(size); // Byte Size
        data.put_u8(file_number);
        data.put_u8(file_type);
        data.put_u8(element_number);
        data.put_u8(sub_element);

        Command {
            code: CommandCode::ProtectedTypedLogicalRead,
            function_code: Some(0x0F),
            data: data.to_vec(),
        }
    }

    /// Erstellt einen Protected Typed Logical Write-Befehl
    ///
    /// # Parameter
    /// - `file_number`: Die Dateinummer
    /// - `file_type`: Der Dateityp
    /// - `element_number`: Das Element in der Datei
    /// - `sub_element`: Das Sub-Element
    /// - `data`: Die zu schreibenden Daten
    pub fn protected_typed_write(
        file_number: u8,
        file_type: u8,
        element_number: u8,
        sub_element: u8,
        write_data: Vec<u8>,
    ) -> Self {
        let mut data = BytesMut::new();
        data.put_u8(write_data.len() as u8); // Byte Size
        data.put_u8(file_number);
        data.put_u8(file_type);
        data.put_u8(element_number);
        data.put_u8(sub_element);
        data.extend_from_slice(&write_data);

        Command {
            code: CommandCode::ProtectedTypedLogicalWrite,
            function_code: Some(0x0F),
            data: data.to_vec(),
        }
    }

    /// Erstellt einen Unprotected Read-Befehl
    pub fn unprotected_read(address: u16, size: u8) -> Self {
        let mut data = BytesMut::new();
        data.put_u16_le(address); // Adresse (Little Endian)
        data.put_u8(size); // Gr??e in Bytes

        Command {
            code: CommandCode::UnprotectedRead,
            function_code: None,
            data: data.to_vec(),
        }
    }

    /// Erstellt einen Unprotected Write-Befehl
    pub fn unprotected_write(address: u16, write_data: Vec<u8>) -> Self {
        let mut data = BytesMut::new();
        data.put_u16_le(address); // Adresse (Little Endian)
        data.extend_from_slice(&write_data);

        Command {
            code: CommandCode::UnprotectedWrite,
            function_code: None,
            data: data.to_vec(),
        }
    }

    /// Serialisiert den Befehl zu Bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = BytesMut::new();

        if let Some(func) = self.function_code {
            bytes.put_u8(func);
        }
        bytes.put_u8(self.code as u8);
        bytes.extend_from_slice(&self.data);

        bytes.to_vec()
    }

    /// Deserialisiert einen Befehl aus Bytes
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() {
            return Err(Df1Error::InvalidCommand("Leere Befehlsdaten".to_string()));
        }

        let (function_code, cmd_start) = if bytes[0] == 0x0F && bytes.len() > 1 {
            (Some(bytes[0]), 1)
        } else {
            (None, 0)
        };

        if bytes.len() <= cmd_start {
            return Err(Df1Error::InvalidCommand(
                "Unzureichende Befehlsdaten".to_string(),
            ));
        }

        let code = CommandCode::from_u8(bytes[cmd_start])?;
        let data = if bytes.len() > cmd_start + 1 {
            bytes[cmd_start + 1..].to_vec()
        } else {
            Vec::new()
        };

        Ok(Command {
            code,
            function_code,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_echo_command() {
        let data = vec![1, 2, 3, 4];
        let cmd = Command::echo(data.clone());
        assert_eq!(cmd.code, CommandCode::Echo);
        assert_eq!(cmd.data, data);
    }

    #[test]
    fn test_protected_typed_read() {
        let cmd = Command::protected_typed_read(7, 0x89, 0, 0, 10);
        assert_eq!(cmd.code, CommandCode::ProtectedTypedLogicalRead);
        assert_eq!(cmd.function_code, Some(0x0F));
    }

    #[test]
    fn test_command_serialization() {
        let cmd = Command::echo(vec![1, 2, 3]);
        let bytes = cmd.to_bytes();
        assert_eq!(bytes[0], CommandCode::Echo as u8);
    }

    #[test]
    fn test_command_deserialization() {
        let bytes = vec![0x06, 1, 2, 3];
        let cmd = Command::from_bytes(&bytes).unwrap();
        assert_eq!(cmd.code, CommandCode::Echo);
        assert_eq!(cmd.data, vec![1, 2, 3]);
    }
}
