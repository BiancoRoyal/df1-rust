//! CRC-Modul gemaess DF1-Spezifikation (CRC-16, Polynom 0xA001, Initialwert 0x0000).

/// Polynom der DF1-CRC (umgekehrte Darstellung 0xA001).
const POLYNOMIAL: u16 = 0xA001;

/// Berechnet die CRC-16-Pruefsumme fuer den uebergebenen Datenstrom.
#[must_use]
pub fn compute(data: &[u8]) -> u16 {
    let mut crc: u16 = 0x0000;

    for &byte in data {
        crc ^= u16::from(byte);

        for _ in 0..8 {
            if (crc & 0x0001) != 0 {
                crc = (crc >> 1) ^ POLYNOMIAL;
            } else {
                crc >>= 1;
            }
        }
    }

    crc
}

/// Validiert eine empfangene CRC-Pruefsumme.
#[must_use]
pub fn validate(data: &[u8], expected: u16) -> bool {
    compute(data) == expected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_crc_is_zero() {
        assert_eq!(compute(&[]), 0);
    }

    #[test]
    fn known_vector() {
        // Modbus/DF1-CRC von "AB" (0x41, 0x42) ergibt 0x61B0
        assert_eq!(compute(b"AB"), 0x61B0);
    }
}
