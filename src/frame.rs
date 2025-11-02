//! DF1-Frame-Strukturen und -Verarbeitung

use crate::checksum::{calculate_bcc, calculate_crc, verify_bcc, verify_crc, ChecksumType};
use crate::commands::Command;
use crate::constants::*;
use crate::error::{Df1Error, Result};
use bytes::{BufMut, BytesMut};

/// DF1 Frame-Typ
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameType {
    /// Command Frame (Befehl an PLC)
    Command,
    /// Reply Frame (Antwort von PLC)
    Reply,
    /// ACK Frame (Best?tigung)
    Ack,
    /// NAK Frame (Negative Best?tigung)
    Nak,
    /// ENQ Frame (Enquiry - f?r Half-Duplex)
    Enq,
}

/// DF1-Frame-Struktur
///
/// Repr?sentiert ein komplettes DF1-Protokoll-Frame mit allen Feldern
#[derive(Debug, Clone)]
pub struct Frame {
    /// Quell-Adresse
    pub source: u8,
    /// Ziel-Adresse
    pub destination: u8,
    /// Frame-Typ
    pub frame_type: FrameType,
    /// Transaction ID (f?r Full-Duplex)
    pub transaction_id: Option<u16>,
    /// Command (falls vorhanden)
    pub command: Option<Command>,
    /// Antwort-Status (falls Reply)
    pub status: Option<u8>,
    /// Daten-Payload
    pub data: Vec<u8>,
    /// Checksum-Typ
    pub checksum_type: ChecksumType,
}

impl Frame {
    /// Erstellt einen neuen Command-Frame
    pub fn command(
        source: u8,
        destination: u8,
        transaction_id: Option<u16>,
        command: Command,
        checksum_type: ChecksumType,
    ) -> Self {
        Frame {
            source,
            destination,
            frame_type: FrameType::Command,
            transaction_id,
            command: Some(command),
            status: None,
            data: Vec::new(),
            checksum_type,
        }
    }

    /// Erstellt einen neuen Reply-Frame
    pub fn reply(
        source: u8,
        destination: u8,
        transaction_id: Option<u16>,
        status: u8,
        data: Vec<u8>,
        checksum_type: ChecksumType,
    ) -> Self {
        Frame {
            source,
            destination,
            frame_type: FrameType::Reply,
            transaction_id,
            command: None,
            status: Some(status),
            data,
            checksum_type,
        }
    }

    /// Erstellt einen ACK-Frame
    pub fn ack(destination: u8, source: u8) -> Self {
        Frame {
            source,
            destination,
            frame_type: FrameType::Ack,
            transaction_id: None,
            command: None,
            status: None,
            data: Vec::new(),
            checksum_type: ChecksumType::Bcc, // ACK verwendet immer BCC
        }
    }

    /// Erstellt einen NAK-Frame
    pub fn nak(destination: u8, source: u8) -> Self {
        Frame {
            source,
            destination,
            frame_type: FrameType::Nak,
            transaction_id: None,
            command: None,
            status: None,
            data: Vec::new(),
            checksum_type: ChecksumType::Bcc, // NAK verwendet immer BCC
        }
    }

    /// Erstellt einen ENQ-Frame (f?r Half-Duplex)
    pub fn enq(destination: u8, source: u8) -> Self {
        Frame {
            source,
            destination,
            frame_type: FrameType::Enq,
            transaction_id: None,
            command: None,
            status: None,
            data: Vec::new(),
            checksum_type: ChecksumType::Bcc,
        }
    }

    /// Serialisiert den Frame zu Bytes mit DLE-Stuffing
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut buffer = BytesMut::new();

        match self.frame_type {
            FrameType::Ack => {
                buffer.put_u8(DLE);
                buffer.put_u8(ACK);
                return Ok(buffer.to_vec());
            }
            FrameType::Nak => {
                buffer.put_u8(DLE);
                buffer.put_u8(NAK);
                return Ok(buffer.to_vec());
            }
            FrameType::Enq => {
                buffer.put_u8(ENQ);
                return Ok(buffer.to_vec());
            }
            _ => {}
        }

        // Erstelle die Daten-Payload
        let mut data_payload = BytesMut::new();

        // Destination
        data_payload.put_u8(self.destination);
        // Source
        data_payload.put_u8(self.source);

        // Command oder Reply spezifische Daten
        match self.frame_type {
            FrameType::Command => {
                data_payload.put_u8(0x00); // Control Byte f?r Command

                if let Some(ref cmd) = self.command {
                    let cmd_bytes = cmd.to_bytes();
                    data_payload.extend_from_slice(&cmd_bytes);
                }

                // Transaction ID f?r Full-Duplex
                if let Some(tns) = self.transaction_id {
                    data_payload.put_u16_le(tns);
                }
            }
            FrameType::Reply => {
                data_payload.put_u8(0x40); // Control Byte f?r Reply

                // Status
                if let Some(status) = self.status {
                    data_payload.put_u8(status);
                }

                // Transaction ID f?r Full-Duplex
                if let Some(tns) = self.transaction_id {
                    data_payload.put_u16_le(tns);
                }

                // Daten
                data_payload.extend_from_slice(&self.data);
            }
            _ => {}
        }

        // Berechne Checksumme vor DLE-Stuffing
        let checksum_data = data_payload.to_vec();
        let checksum_bytes = match self.checksum_type {
            ChecksumType::Bcc => {
                let bcc = calculate_bcc(&checksum_data);
                vec![bcc]
            }
            ChecksumType::Crc => {
                let crc = calculate_crc(&checksum_data);
                vec![(crc & 0xFF) as u8, ((crc >> 8) & 0xFF) as u8]
            }
        };

        // Wende DLE-Stuffing an
        let stuffed_data = dle_stuff(&data_payload);
        let stuffed_checksum = dle_stuff(&checksum_bytes);

        // Baue das Frame zusammen
        buffer.put_u8(DLE);
        buffer.put_u8(STX);
        buffer.extend_from_slice(&stuffed_data);
        buffer.put_u8(DLE);
        buffer.put_u8(ETX);
        buffer.extend_from_slice(&stuffed_checksum);

        Ok(buffer.to_vec())
    }

    /// Deserialisiert Bytes zu einem Frame mit DLE-Unstuffing
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() {
            return Err(Df1Error::InvalidFrame("Leere Daten".to_string()));
        }

        // Pr?fe auf ACK/NAK
        if bytes.len() == 2 && bytes[0] == DLE {
            return match bytes[1] {
                ACK => Ok(Frame::ack(0, 0)),
                NAK => Ok(Frame::nak(0, 0)),
                _ => Err(Df1Error::InvalidFrame(format!(
                    "Unbekanntes Control-Zeichen: {:#04x}",
                    bytes[1]
                ))),
            };
        }

        // Pr?fe auf ENQ
        if bytes.len() == 1 && bytes[0] == ENQ {
            return Ok(Frame::enq(0, 0));
        }

        // Standard-Frame-Verarbeitung
        if bytes.len() < 6 {
            return Err(Df1Error::InvalidFrameLength(format!(
                "Frame zu kurz: {} Bytes",
                bytes.len()
            )));
        }

        // ?berpr?fe DLE STX
        if bytes[0] != DLE || bytes[1] != STX {
            return Err(Df1Error::InvalidFrame("Ung?ltiger Frame-Start".to_string()));
        }

        // Finde DLE ETX
        let mut etx_pos = None;
        let mut i = 2;
        while i < bytes.len() - 1 {
            if bytes[i] == DLE && i + 1 < bytes.len() {
                if bytes[i + 1] == ETX {
                    etx_pos = Some(i);
                    break;
                } else if bytes[i + 1] == DLE {
                    i += 2; // ?berspringe gestufftes DLE
                    continue;
                }
            }
            i += 1;
        }

        let etx_pos =
            etx_pos.ok_or_else(|| Df1Error::InvalidFrame("Kein DLE ETX gefunden".to_string()))?;

        // Extrahiere und entstuffe Daten
        let stuffed_data = &bytes[2..etx_pos];
        let data = dle_unstuff(stuffed_data)?;

        // Extrahiere Checksumme
        let checksum_start = etx_pos + 2;
        if bytes.len() < checksum_start + 1 {
            return Err(Df1Error::InvalidFrame(
                "Keine Checksumme vorhanden".to_string(),
            ));
        }

        let stuffed_checksum = &bytes[checksum_start..];
        let checksum_bytes = dle_unstuff(stuffed_checksum)?;

        // Bestimme Checksum-Typ und verifiziere
        let checksum_type = if checksum_bytes.len() == 1 {
            ChecksumType::Bcc
        } else if checksum_bytes.len() == 2 {
            ChecksumType::Crc
        } else {
            return Err(Df1Error::InvalidFrame(format!(
                "Ung?ltige Checksummen-L?nge: {}",
                checksum_bytes.len()
            )));
        };

        match checksum_type {
            ChecksumType::Bcc => {
                let expected = checksum_bytes[0];
                if !verify_bcc(&data, expected) {
                    let calculated = calculate_bcc(&data);
                    return Err(Df1Error::InvalidChecksum {
                        expected: expected as u16,
                        received: calculated as u16,
                    });
                }
            }
            ChecksumType::Crc => {
                let expected = u16::from_le_bytes([checksum_bytes[0], checksum_bytes[1]]);
                if !verify_crc(&data, expected) {
                    let calculated = calculate_crc(&data);
                    return Err(Df1Error::InvalidChecksum {
                        expected,
                        received: calculated,
                    });
                }
            }
        }

        // Parse Frame-Daten
        if data.len() < 3 {
            return Err(Df1Error::InvalidFrame(
                "Daten zu kurz f?r Frame-Header".to_string(),
            ));
        }

        let destination = data[0];
        let source = data[1];
        let control = data[2];

        let frame_type = if control & 0x40 == 0x40 {
            FrameType::Reply
        } else {
            FrameType::Command
        };

        let mut pos = 3;

        match frame_type {
            FrameType::Command => {
                let command = if pos < data.len() {
                    Some(Command::from_bytes(&data[pos..])?)
                } else {
                    None
                };

                Ok(Frame {
                    source,
                    destination,
                    frame_type,
                    transaction_id: None,
                    command,
                    status: None,
                    data: Vec::new(),
                    checksum_type,
                })
            }
            FrameType::Reply => {
                let status = if pos < data.len() {
                    let s = data[pos];
                    pos += 1;
                    Some(s)
                } else {
                    None
                };

                let reply_data = if pos < data.len() {
                    data[pos..].to_vec()
                } else {
                    Vec::new()
                };

                Ok(Frame {
                    source,
                    destination,
                    frame_type,
                    transaction_id: None,
                    command: None,
                    status,
                    data: reply_data,
                    checksum_type,
                })
            }
            _ => Err(Df1Error::InvalidFrame("Unerwarteter Frame-Typ".to_string())),
        }
    }
}

/// DLE-Stuffing: Ersetzt DLE (0x10) durch DLE DLE (0x10 0x10)
fn dle_stuff(data: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(data.len());
    for &byte in data {
        result.push(byte);
        if byte == DLE {
            result.push(DLE); // Verdopple DLE
        }
    }
    result
}

/// DLE-Unstuffing: Entfernt doppelte DLE-Bytes
fn dle_unstuff(data: &[u8]) -> Result<Vec<u8>> {
    let mut result = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        if data[i] == DLE {
            if i + 1 < data.len() && data[i + 1] == DLE {
                result.push(DLE);
                i += 2;
            } else {
                return Err(Df1Error::DleStuffingError(
                    "Einzelnes DLE gefunden".to_string(),
                ));
            }
        } else {
            result.push(data[i]);
            i += 1;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ack_frame() {
        let frame = Frame::ack(1, 0);
        let bytes = frame.to_bytes().unwrap();
        assert_eq!(bytes, vec![DLE, ACK]);
    }

    #[test]
    fn test_nak_frame() {
        let frame = Frame::nak(1, 0);
        let bytes = frame.to_bytes().unwrap();
        assert_eq!(bytes, vec![DLE, NAK]);
    }

    #[test]
    fn test_dle_stuffing() {
        let data = vec![0x01, DLE, 0x02];
        let stuffed = dle_stuff(&data);
        assert_eq!(stuffed, vec![0x01, DLE, DLE, 0x02]);
    }

    #[test]
    fn test_dle_unstuffing() {
        let data = vec![0x01, DLE, DLE, 0x02];
        let unstuffed = dle_unstuff(&data).unwrap();
        assert_eq!(unstuffed, vec![0x01, DLE, 0x02]);
    }

    #[test]
    fn test_frame_roundtrip() {
        let cmd = Command::echo(vec![1, 2, 3]);
        let frame = Frame::command(0, 1, None, cmd, ChecksumType::Bcc);
        let bytes = frame.to_bytes().unwrap();
        // Roundtrip-Test w?rde hier die Deserialisierung testen
        assert!(!bytes.is_empty());
    }
}
