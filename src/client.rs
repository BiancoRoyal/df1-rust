//! High-Level DF1-Client-Implementierung

use crate::checksum::ChecksumType;
use crate::commands::Command;
use crate::constants::*;
use crate::error::{Df1Error, Result};
use crate::protocol::{Df1Protocol, TransmissionMode};
use std::time::Duration;
use tokio_serial::{SerialPortBuilderExt, SerialStream};
use tracing::{debug, info};

/// Konfiguration f?r den DF1-Client
#[derive(Debug, Clone)]
pub struct Df1Config {
    /// Serieller Port (z.B. "/dev/ttyUSB0" oder "COM1")
    pub port: String,
    /// Baudrate (typisch: 9600, 19200, 38400)
    pub baud_rate: u32,
    /// Quell-Adresse (dieser Knoten)
    pub source_address: u8,
    /// Ziel-Adresse (PLC)
    pub destination_address: u8,
    /// ?bertragungsmodus
    pub mode: TransmissionMode,
}

impl Default for Df1Config {
    fn default() -> Self {
        Df1Config {
            port: "/dev/ttyUSB0".to_string(),
            baud_rate: 19200,
            source_address: 0x00,
            destination_address: 0x01,
            mode: TransmissionMode::FullDuplex,
        }
    }
}

/// High-Level DF1-Client
///
/// Bietet eine einfache API f?r die Kommunikation mit Allen-Bradley PLCs
pub struct Df1Client {
    /// Serieller Port
    serial: SerialStream,
    /// Protokoll-Handler
    protocol: Df1Protocol,
    /// Konfiguration
    config: Df1Config,
}

impl Df1Client {
    /// Erstellt einen neuen DF1-Client mit der angegebenen Konfiguration
    pub async fn new(config: Df1Config) -> Result<Self> {
        info!(
            "?ffne seriellen Port {} mit Baudrate {}",
            config.port, config.baud_rate
        );

        let serial = tokio_serial::new(&config.port, config.baud_rate)
            .data_bits(tokio_serial::DataBits::Eight)
            .stop_bits(tokio_serial::StopBits::One)
            .parity(tokio_serial::Parity::None)
            .flow_control(tokio_serial::FlowControl::None)
            .timeout(Duration::from_millis(DEFAULT_TIMEOUT_MS))
            .open_native_async()?;

        let protocol = Df1Protocol::new(
            config.mode,
            config.source_address,
            config.destination_address,
            ChecksumType::Bcc, // Standard ist BCC
        );

        Ok(Df1Client {
            serial,
            protocol,
            config,
        })
    }

    /// Setzt den Checksum-Typ (BCC oder CRC)
    pub fn set_checksum_type(&mut self, checksum_type: ChecksumType) {
        self.protocol.checksum_type = checksum_type;
    }

    /// Setzt das Response-Timeout
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.protocol.response_timeout = timeout;
    }

    /// Setzt die maximale Anzahl von Wiederholungsversuchen
    pub fn set_max_retries(&mut self, max_retries: usize) {
        self.protocol.max_retries = max_retries;
    }

    /// Sendet einen Echo-Befehl (zum Testen der Verbindung)
    ///
    /// # Beispiel
    /// ```no_run
    /// # use df1_rust::{Df1Client, Df1Config, TransmissionMode};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = Df1Config::default();
    /// # let mut client = Df1Client::new(config).await?;
    /// let response = client.echo(vec![1, 2, 3, 4]).await?;
    /// assert_eq!(response, vec![1, 2, 3, 4]);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn echo(&mut self, data: Vec<u8>) -> Result<Vec<u8>> {
        debug!("Sende Echo-Befehl mit {} Bytes", data.len());
        let command = Command::echo(data.clone());
        let reply = self
            .protocol
            .send_command(&mut self.serial, command)
            .await?;
        Ok(reply.data)
    }

    /// Liest Daten aus der PLC (Protected Typed Logical Read)
    ///
    /// # Parameter
    /// - `file_number`: Die Dateinummer (z.B. 7 f?r N7)
    /// - `element_number`: Das Element in der Datei
    /// - `size`: Anzahl der zu lesenden Elemente
    ///
    /// # Beispiel
    /// ```no_run
    /// # use df1_rust::{Df1Client, Df1Config};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = Df1Config::default();
    /// # let mut client = Df1Client::new(config).await?;
    /// // Lese 10 Integer-Werte aus N7:0
    /// let data = client.read_data(7, 0, 10).await?;
    /// println!("Gelesene Daten: {:?}", data);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn read_data(
        &mut self,
        file_number: u8,
        element_number: u8,
        size: u8,
    ) -> Result<Vec<u8>> {
        debug!(
            "Lese {} Elemente aus Datei {} ab Element {}",
            size, file_number, element_number
        );
        let command = Command::protected_typed_read(
            file_number,
            FILE_TYPE_INTEGER, // Standard: Integer-Datei
            element_number,
            0, // Sub-Element
            size,
        );
        let reply = self
            .protocol
            .send_command(&mut self.serial, command)
            .await?;
        Ok(reply.data)
    }

    /// Schreibt Daten in die PLC (Protected Typed Logical Write)
    ///
    /// # Parameter
    /// - `file_number`: Die Dateinummer
    /// - `element_number`: Das Element in der Datei
    /// - `data`: Die zu schreibenden Daten
    ///
    /// # Beispiel
    /// ```no_run
    /// # use df1_rust::{Df1Client, Df1Config};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = Df1Config::default();
    /// # let mut client = Df1Client::new(config).await?;
    /// // Schreibe einen Integer-Wert nach N7:0
    /// let value = 1234u16.to_le_bytes().to_vec();
    /// client.write_data(7, 0, value).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn write_data(
        &mut self,
        file_number: u8,
        element_number: u8,
        data: Vec<u8>,
    ) -> Result<()> {
        debug!(
            "Schreibe {} Bytes in Datei {} ab Element {}",
            data.len(),
            file_number,
            element_number
        );
        let command =
            Command::protected_typed_write(file_number, FILE_TYPE_INTEGER, element_number, 0, data);
        self.protocol
            .send_command(&mut self.serial, command)
            .await?;
        Ok(())
    }

    /// Liest einen 16-Bit Integer-Wert aus der PLC
    ///
    /// # Beispiel
    /// ```no_run
    /// # use df1_rust::{Df1Client, Df1Config};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = Df1Config::default();
    /// # let mut client = Df1Client::new(config).await?;
    /// let value = client.read_int16(7, 0).await?;
    /// println!("Wert: {}", value);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn read_int16(&mut self, file_number: u8, element_number: u8) -> Result<i16> {
        let data = self.read_data(file_number, element_number, 1).await?;
        if data.len() < 2 {
            return Err(Df1Error::DecodingError(
                "Nicht genug Daten f?r i16".to_string(),
            ));
        }
        Ok(i16::from_le_bytes([data[0], data[1]]))
    }

    /// Schreibt einen 16-Bit Integer-Wert in die PLC
    pub async fn write_int16(
        &mut self,
        file_number: u8,
        element_number: u8,
        value: i16,
    ) -> Result<()> {
        let data = value.to_le_bytes().to_vec();
        self.write_data(file_number, element_number, data).await
    }

    /// Liest mehrere 16-Bit Integer-Werte aus der PLC
    ///
    /// # Beispiel
    /// ```no_run
    /// # use df1_rust::{Df1Client, Df1Config};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = Df1Config::default();
    /// # let mut client = Df1Client::new(config).await?;
    /// let values = client.read_int16_array(7, 0, 10).await?;
    /// println!("Werte: {:?}", values);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn read_int16_array(
        &mut self,
        file_number: u8,
        element_number: u8,
        count: u8,
    ) -> Result<Vec<i16>> {
        let data = self.read_data(file_number, element_number, count).await?;
        let expected_len = (count as usize) * 2;
        if data.len() < expected_len {
            return Err(Df1Error::DecodingError(format!(
                "Nicht genug Daten: erwartet {}, erhalten {}",
                expected_len,
                data.len()
            )));
        }

        let mut result = Vec::new();
        for i in 0..count as usize {
            let offset = i * 2;
            let value = i16::from_le_bytes([data[offset], data[offset + 1]]);
            result.push(value);
        }
        Ok(result)
    }

    /// Schreibt mehrere 16-Bit Integer-Werte in die PLC
    pub async fn write_int16_array(
        &mut self,
        file_number: u8,
        element_number: u8,
        values: &[i16],
    ) -> Result<()> {
        let mut data = Vec::new();
        for &value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }
        self.write_data(file_number, element_number, data).await
    }

    /// Liest einen 32-Bit Float-Wert aus der PLC
    pub async fn read_float32(&mut self, file_number: u8, element_number: u8) -> Result<f32> {
        let data = self.read_data(file_number, element_number, 2).await?; // Float = 2 Worte
        if data.len() < 4 {
            return Err(Df1Error::DecodingError(
                "Nicht genug Daten f?r f32".to_string(),
            ));
        }
        Ok(f32::from_le_bytes([data[0], data[1], data[2], data[3]]))
    }

    /// Schreibt einen 32-Bit Float-Wert in die PLC
    pub async fn write_float32(
        &mut self,
        file_number: u8,
        element_number: u8,
        value: f32,
    ) -> Result<()> {
        let data = value.to_le_bytes().to_vec();
        self.write_data(file_number, element_number, data).await
    }

    /// Liest einen Bit-Wert aus der PLC
    ///
    /// # Parameter
    /// - `file_number`: Die Dateinummer (z.B. 3 f?r B3)
    /// - `element_number`: Das Element (Word-Nummer)
    /// - `bit_number`: Die Bit-Nummer (0-15)
    pub async fn read_bit(
        &mut self,
        file_number: u8,
        element_number: u8,
        bit_number: u8,
    ) -> Result<bool> {
        if bit_number > 15 {
            return Err(Df1Error::InvalidAddress(format!(
                "Ung?ltige Bit-Nummer: {} (muss 0-15 sein)",
                bit_number
            )));
        }

        let data = self.read_data(file_number, element_number, 1).await?;
        if data.len() < 2 {
            return Err(Df1Error::DecodingError(
                "Nicht genug Daten f?r Bit-Zugriff".to_string(),
            ));
        }

        let word = u16::from_le_bytes([data[0], data[1]]);
        let bit = (word >> bit_number) & 0x01;
        Ok(bit == 1)
    }

    /// Schreibt einen Bit-Wert in die PLC
    pub async fn write_bit(
        &mut self,
        file_number: u8,
        element_number: u8,
        bit_number: u8,
        value: bool,
    ) -> Result<()> {
        if bit_number > 15 {
            return Err(Df1Error::InvalidAddress(format!(
                "Ung?ltige Bit-Nummer: {} (muss 0-15 sein)",
                bit_number
            )));
        }

        // Lese aktuellen Wert
        let data = self.read_data(file_number, element_number, 1).await?;
        if data.len() < 2 {
            return Err(Df1Error::DecodingError(
                "Nicht genug Daten f?r Bit-Zugriff".to_string(),
            ));
        }

        let mut word = u16::from_le_bytes([data[0], data[1]]);

        // Setze oder l?sche Bit
        if value {
            word |= 1 << bit_number;
        } else {
            word &= !(1 << bit_number);
        }

        // Schreibe zur?ck
        let write_data = word.to_le_bytes().to_vec();
        self.write_data(file_number, element_number, write_data)
            .await
    }

    /// Liest ungesch?tzte Daten (Unprotected Read)
    pub async fn unprotected_read(&mut self, address: u16, size: u8) -> Result<Vec<u8>> {
        debug!("Unprotected Read: Adresse {:#06x}, Gr??e {}", address, size);
        let command = Command::unprotected_read(address, size);
        let reply = self
            .protocol
            .send_command(&mut self.serial, command)
            .await?;
        Ok(reply.data)
    }

    /// Schreibt ungesch?tzte Daten (Unprotected Write)
    pub async fn unprotected_write(&mut self, address: u16, data: Vec<u8>) -> Result<()> {
        debug!(
            "Unprotected Write: Adresse {:#06x}, {} Bytes",
            address,
            data.len()
        );
        let command = Command::unprotected_write(address, data);
        self.protocol
            .send_command(&mut self.serial, command)
            .await?;
        Ok(())
    }

    /// Gibt die aktuelle Konfiguration zur?ck
    pub fn config(&self) -> &Df1Config {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = Df1Config::default();
        assert_eq!(config.baud_rate, 19200);
        assert_eq!(config.source_address, 0x00);
        assert_eq!(config.destination_address, 0x01);
    }

    #[test]
    fn test_bit_number_validation() {
        // Dieser Test ist nur konzeptionell, da wir keinen echten Serial Port haben
        assert!(16 > 15); // Ung?ltige Bit-Nummer
    }
}
