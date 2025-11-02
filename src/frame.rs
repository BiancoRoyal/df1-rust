use crate::error::{Df1Error, Result};
use bytes::{BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};

/// DF1 Frame-Start-Byte (DLE STX)
pub const DLE: u8 = 0x10;
pub const STX: u8 = 0x02;
pub const ETX: u8 = 0x03;
pub const ACK: u8 = 0x06;
pub const NAK: u8 = 0x15;
pub const ENQ: u8 = 0x05;

/// DF1 Frame-Typen
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum FrameType {
    /// Enquiry - Anfrage zur ?bertragung
    Enquiry = ENQ,
    /// Acknowledge - Best?tigung
    Acknowledge = ACK,
    /// Negative Acknowledge - Ablehnung
    NegativeAcknowledge = NAK,
    /// Datenframe
    Data = STX,
}

impl TryFrom<u8> for FrameType {
    type Error = Df1Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            ENQ => Ok(FrameType::Enquiry),
            ACK => Ok(FrameType::Acknowledge),
            NAK => Ok(FrameType::NegativeAcknowledge),
            STX => Ok(FrameType::Data),
            _ => Err(Df1Error::InvalidFrame(format!("Unknown frame type: {value:02X}"))),
        }
    }
}

/// DF1 Frame-Struktur
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Df1Frame {
    /// Zielstation (Target Station)
    pub destination: u8,
    /// Quellstation (Source Station)
    pub source: u8,
    /// Command-Funktion
    pub command: u8,
    /// Status (bei Response)
    pub status: u8,
    /// Transaktionsnummer
    pub transaction: u16,
    /// Datenbereich
    pub data: Bytes,
}

impl Df1Frame {
    /// Erstellt einen neuen DF1 Frame
    pub fn new(
        destination: u8,
        source: u8,
        command: u8,
        status: u8,
        transaction: u16,
        data: Bytes,
    ) -> Self {
        Self {
            destination,
            source,
            command,
            status,
            transaction,
            data,
        }
    }

    /// Erstellt einen Request-Frame
    pub fn request(
        destination: u8,
        source: u8,
        command: u8,
        transaction: u16,
        data: Bytes,
    ) -> Self {
        Self::new(destination, source, command, 0x00, transaction, data)
    }

    /// Erstellt einen Response-Frame
    pub fn response(
        destination: u8,
        source: u8,
        command: u8,
        status: u8,
        transaction: u16,
        data: Bytes,
    ) -> Self {
        Self::new(destination, source, command, status, transaction, data)
    }

    /// Serialisiert den Frame in Bytes mit BCC-Checksum
    pub fn serialize(&self) -> Bytes {
        let mut buf = BytesMut::new();
        
        // DLE STX
        buf.put_u8(DLE);
        buf.put_u8(STX);
        
        // Destination, Source, Command, Status
        buf.put_u8(self.destination);
        buf.put_u8(self.source);
        buf.put_u8(self.command);
        buf.put_u8(self.status);
        
        // Transaction Number (LSB, MSB)
        buf.put_u8((self.transaction & 0xFF) as u8);
        buf.put_u8((self.transaction >> 8) as u8);
        
        // Datenbereich (mit DLE-Escaping)
        for &byte in self.data.iter() {
            if byte == DLE {
                buf.put_u8(DLE);
            }
            buf.put_u8(byte);
        }
        
        // DLE ETX
        buf.put_u8(DLE);
        buf.put_u8(ETX);
        
        // BCC-Checksum berechnen (XOR aller Bytes zwischen STX und ETX)
        let bcc = self.calculate_bcc(&buf[2..buf.len() - 2]);
        buf.put_u8(bcc);
        
        buf.freeze()
    }

    /// Berechnet die BCC-Checksum (XOR aller Bytes zwischen STX und ETX)
    fn calculate_bcc(&self, data: &[u8]) -> u8 {
        data.iter().fold(0u8, |acc, &b| acc ^ b)
    }

    /// Parst einen DF1 Frame aus Bytes
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 10 {
            return Err(Df1Error::InvalidFrame(
                format!("Frame too short: {} bytes", data.len()),
            ));
        }

        // Pr?fe DLE STX am Anfang
        if data[0] != DLE || data[1] != STX {
            return Err(Df1Error::InvalidFrame(
                format!("Invalid start sequence: {:02X} {:02X}", data[0], data[1]),
            ));
        }

        let mut idx = 2;
        let destination = data[idx];
        idx += 1;
        let source = data[idx];
        idx += 1;
        let command = data[idx];
        idx += 1;
        let status = data[idx];
        idx += 1;
        
        // Transaction Number (LSB, MSB)
        let transaction = u16::from_le_bytes([data[idx], data[idx + 1]]);
        idx += 2;

        // Datenbereich parsen (mit DLE-Escaping)
        let mut payload = BytesMut::new();
        let mut etx_pos = None;

        while idx < data.len() - 2 {
            if data[idx] == DLE && data[idx + 1] == ETX {
                etx_pos = Some(idx);
                break;
            }
            
            if data[idx] == DLE && idx + 1 < data.len() && data[idx + 1] == DLE {
                // Escaped DLE
                payload.put_u8(DLE);
                idx += 2;
            } else {
                payload.put_u8(data[idx]);
                idx += 1;
            }
        }

        let etx_pos = etx_pos.ok_or_else(|| {
            Df1Error::InvalidFrame("ETX sequence not found".to_string())
        })?;

        // BCC-Checksum pr?fen
        let expected_bcc = data[etx_pos + 2];
        let calculated_bcc = data[2..etx_pos]
            .iter()
            .fold(0u8, |acc, &b| acc ^ b);
        
        if expected_bcc != calculated_bcc {
            return Err(Df1Error::ChecksumMismatch {
                expected: calculated_bcc,
                actual: expected_bcc,
            });
        }

        Ok(Self {
            destination,
            source,
            command,
            status,
            transaction,
            data: payload.freeze(),
        })
    }

    /// Gibt die L?nge des serialisierten Frames zur?ck
    pub fn serialized_len(&self) -> usize {
        // DLE STX + Header (6 bytes) + DLE ETX + BCC
        let escaped_data_len = self.data.iter().map(|&b| {
            if b == DLE { 2 } else { 1 }
        }).sum::<usize>();
        
        2 + 6 + escaped_data_len + 2 + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Address, FileType, ReadRequest, WriteRequest};
    use bytes::Bytes;

    #[test]
    fn test_frame_serialize_parse() {
        let frame = Df1Frame::request(0x00, 0x01, 0x0F, 0x0001, Bytes::from(&b"test"[..]));
        let serialized = frame.serialize();
        let parsed = Df1Frame::parse(&serialized).unwrap();
        
        assert_eq!(frame.destination, parsed.destination);
        assert_eq!(frame.source, parsed.source);
        assert_eq!(frame.command, parsed.command);
        assert_eq!(frame.transaction, parsed.transaction);
        assert_eq!(frame.data, parsed.data);
    }

    #[test]
    fn test_dle_escaping() {
        let data = Bytes::from(&[DLE, 0x01, 0x02, DLE, 0x03][..]);
        let frame = Df1Frame::request(0x00, 0x01, 0x0F, 0x0001, data);
        let serialized = frame.serialize();
        let parsed = Df1Frame::parse(&serialized).unwrap();
        
        assert_eq!(frame.data, parsed.data);
    }

    #[test]
    fn test_address_serialization() {
        let addr = Address::integer(7, 0);
        let serialized = addr.serialize();
        assert_eq!(serialized.len(), 5);
        assert_eq!(serialized[0], 7);
        assert_eq!(serialized[1], FileType::Integer as u8);
    }

    #[test]
    fn test_read_request_to_frame() {
        let address = Address::integer(7, 0);
        let request = ReadRequest::new(address, 5);
        let frame = request.to_frame(0x00, 0x01, 0x0001);
        
        assert_eq!(frame.destination, 0x00);
        assert_eq!(frame.source, 0x01);
        assert_eq!(frame.command, 0x0F); // ProtectedRead
        assert_eq!(frame.transaction, 0x0001);
    }

    #[test]
    fn test_write_request_to_frame() {
        let address = Address::integer(7, 0);
        let data = Bytes::from(&[0x01, 0x02, 0x03][..]);
        let request = WriteRequest::new(address, data.clone());
        let frame = request.to_frame(0x00, 0x01, 0x0001);
        
        assert_eq!(frame.destination, 0x00);
        assert_eq!(frame.source, 0x01);
        assert_eq!(frame.command, 0x10); // ProtectedWrite
        assert_eq!(frame.transaction, 0x0001);
    }

    #[test]
    fn test_address_bit() {
        let addr = Address::bit(0, 0, 5);
        assert_eq!(addr.file_number, 0);
        assert_eq!(addr.file_type, FileType::Bit);
        assert_eq!(addr.element, 0);
        assert_eq!(addr.sub_element, 5);
    }

    #[test]
    fn test_address_integer() {
        let addr = Address::integer(7, 42);
        assert_eq!(addr.file_number, 7);
        assert_eq!(addr.file_type, FileType::Integer);
        assert_eq!(addr.element, 42);
        assert_eq!(addr.sub_element, 0);
    }
}
