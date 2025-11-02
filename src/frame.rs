use crate::crc;
use crate::error::Df1Error;

/// Data Link Escape.
pub const DLE: u8 = 0x10;
/// Start of Text.
pub const STX: u8 = 0x02;
/// End of Text.
pub const ETX: u8 = 0x03;
/// End of Transmission.
pub const EOT: u8 = 0x04;
/// Enquiry.
pub const ENQ: u8 = 0x05;
/// Acknowledge.
pub const ACK: u8 = 0x06;
/// Negative acknowledge.
pub const NAK: u8 = 0x15;

/// Darstellung eines DF1-Rahmens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub destination: u8,
    pub source: u8,
    pub command: u8,
    pub status: u8,
    pub tns: u16,
    pub data: Vec<u8>,
}

impl Frame {
    /// Erstellt einen neuen Anfrage-Rahmen (Status wird auf 0 gesetzt).
    pub fn request(destination: u8, source: u8, command: u8, tns: u16, data: Vec<u8>) -> Self {
        Self {
            destination,
            source,
            command,
            status: 0,
            tns,
            data,
        }
    }

    /// Erstellt einen neuen Rahmen mit frei w?hlbarem Status.
    pub fn with_status(
        destination: u8,
        source: u8,
        command: u8,
        status: u8,
        tns: u16,
        data: Vec<u8>,
    ) -> Self {
        Self {
            destination,
            source,
            command,
            status,
            tns,
            data,
        }
    }

    /// Serialisiert den Rahmen einschliesslich DLE-Stuffing und CRC.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut stuffed = Vec::with_capacity(self.data.len() + 8);
        stuffed.push(self.destination);
        stuffed.push(self.source);
        stuffed.push(self.command);
        stuffed.push(self.status);
        stuffed.extend_from_slice(&self.tns.to_le_bytes());
        stuffed.extend_from_slice(&self.data);

        let mut payload = Vec::with_capacity(stuffed.len() + 4);
        payload.extend_from_slice(&[DLE, STX]);

        for byte in stuffed {
            payload.push(byte);
            if byte == DLE {
                payload.push(DLE);
            }
        }

        payload.extend_from_slice(&[DLE, ETX]);

        let crc = crc::compute(&payload[2..]);
        payload.extend_from_slice(&crc.to_le_bytes());

        payload
    }

    /// Dekodiert einen vollst?ndigen DF1-Rahmen (einschliesslich DLE STX/ETX + CRC).
    pub fn decode(raw: &[u8]) -> Result<Self, Df1Error> {
        if raw.len() < 9 {
            return Err(Df1Error::frame_error("Rahmen zu kurz"));
        }

        if raw[0] != DLE || raw[1] != STX {
            return Err(Df1Error::frame_error(
                "Rahmen enthaelt kein DLE STX am Anfang",
            ));
        }

        let mut cursor = 2;
        let mut dle_pending = false;
        let mut unstuffed = Vec::with_capacity(raw.len());
        let mut crc_index = None;

        while cursor < raw.len() {
            let byte = raw[cursor];
            cursor += 1;

            if dle_pending {
                match byte {
                    DLE => {
                        unstuffed.push(DLE);
                        dle_pending = false;
                    }
                    ETX => {
                        crc_index = Some(cursor);
                        break;
                    }
                    _ => {
                        return Err(Df1Error::frame_error(format!(
                            "unerwartete DLE-Sequenz: {byte:#04x}"
                        )));
                    }
                }
            } else if byte == DLE {
                dle_pending = true;
            } else {
                unstuffed.push(byte);
            }
        }

        let crc_index = crc_index.ok_or_else(|| Df1Error::frame_error("ETX nicht gefunden"))?;
        if raw.len() < crc_index + 2 {
            return Err(Df1Error::frame_error("CRC-Felder fehlen"));
        }

        let received_crc = u16::from_le_bytes([raw[crc_index], raw[crc_index + 1]]);

        if !crc::validate(&raw[2..crc_index], received_crc) {
            let expected = crc::compute(&raw[2..crc_index]);
            return Err(Df1Error::Crc {
                expected,
                actual: received_crc,
            });
        }

        if unstuffed.len() < 6 {
            return Err(Df1Error::frame_error("Rahmeninhalt zu kurz"));
        }

        let destination = unstuffed[0];
        let source = unstuffed[1];
        let command = unstuffed[2];
        let status = unstuffed[3];
        let tns = u16::from_le_bytes([unstuffed[4], unstuffed[5]]);
        let data = unstuffed[6..].to_vec();

        Ok(Self {
            destination,
            source,
            command,
            status,
            tns,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_roundtrip() {
        let frame = Frame::request(
            0x01,
            0x64,
            0x0F,
            0x1234,
            vec![0x89, 0x00, 0x05, 0x00, 0x02, 0x00],
        );
        let encoded = frame.encode();
        let decoded = Frame::decode(&encoded).expect("decode");
        assert_eq!(frame.destination, decoded.destination);
        assert_eq!(frame.source, decoded.source);
        assert_eq!(frame.command, decoded.command);
        assert_eq!(frame.status, decoded.status);
        assert_eq!(frame.tns, decoded.tns);
        assert_eq!(frame.data, decoded.data);
    }

    #[test]
    fn stuffing_and_crc() {
        let frame = Frame::request(0x10, 0x20, 0x0F, 0x4242, vec![DLE, 0x00, DLE, ETX]);
        let encoded = frame.encode();
        assert!(encoded.contains(&DLE));
        Frame::decode(&encoded).expect("decode");
    }
}
