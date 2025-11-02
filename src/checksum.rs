//! Checksum-Berechnungen f?r DF1-Protokoll (BCC und CRC)

use crc::{Crc, CRC_16_IBM_SDLC};

/// CRC-16 f?r DF1-Protokoll (verwendet IBM SDLC/HDLC Variante)
const CRC16: Crc<u16> = Crc::<u16>::new(&CRC_16_IBM_SDLC);

/// Checksum-Typ f?r DF1-Frames
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumType {
    /// Block Check Character (einfache XOR-basierte Checksumme)
    Bcc,
    /// Cyclic Redundancy Check (16-bit CRC)
    Crc,
}

/// Berechnet die BCC (Block Check Character) Checksumme
///
/// BCC wird durch XOR aller Bytes in den Daten berechnet
pub fn calculate_bcc(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |acc, &byte| acc ^ byte)
}

/// Berechnet die CRC-16 Checksumme
///
/// Verwendet die IBM SDLC/HDLC CRC-16 Variante, die von DF1 verwendet wird
pub fn calculate_crc(data: &[u8]) -> u16 {
    CRC16.checksum(data)
}

/// Verifiziert eine BCC-Checksumme
pub fn verify_bcc(data: &[u8], expected_bcc: u8) -> bool {
    calculate_bcc(data) == expected_bcc
}

/// Verifiziert eine CRC-Checksumme
pub fn verify_crc(data: &[u8], expected_crc: u16) -> bool {
    calculate_crc(data) == expected_crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bcc_calculation() {
        let data = b"Hello";
        let bcc = calculate_bcc(data);
        assert!(verify_bcc(data, bcc));
    }

    #[test]
    fn test_bcc_known_value() {
        // Test mit bekanntem Wert
        let data = &[0x01, 0x02, 0x03, 0x04];
        let bcc = calculate_bcc(data);
        assert_eq!(bcc, 0x01 ^ 0x02 ^ 0x03 ^ 0x04);
    }

    #[test]
    fn test_crc_calculation() {
        let data = b"Hello";
        let crc = calculate_crc(data);
        assert!(verify_crc(data, crc));
    }

    #[test]
    fn test_crc_empty_data() {
        let data = &[];
        let crc = calculate_crc(data);
        // CRC f?r leere Daten ist 0 (nach Finalisierung)
        assert_eq!(crc, 0x0000);
    }

    #[test]
    fn test_bcc_verify_fail() {
        let data = b"Test";
        let wrong_bcc = 0xFF;
        assert!(!verify_bcc(data, wrong_bcc));
    }

    #[test]
    fn test_crc_verify_fail() {
        let data = b"Test";
        let wrong_crc = 0xFFFF;
        assert!(!verify_crc(data, wrong_crc));
    }
}
