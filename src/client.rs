use crate::command::{Address, ReadRequest, ReadResponse, WriteRequest, WriteResponse};
use crate::error::{Df1Error, Result};
use crate::frame::Df1Frame;
use async_trait::async_trait;
use bytes::{BufMut, Bytes};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;
use tokio_serial::{SerialPortBuilderExt, SerialStream};

/// Konfiguration f?r DF1-Verbindung
#[derive(Debug, Clone)]
pub struct Df1Config {
    /// Zielstation (PLC-Adresse)
    pub destination: u8,
    /// Quellstation (PC-Adresse)
    pub source: u8,
    /// Timeout f?r Transaktionen
    pub timeout: Duration,
    /// Maximale Anzahl Wiederholungen bei Fehlern
    pub max_retries: u32,
    /// Retry-Delay zwischen Wiederholungen
    pub retry_delay: Duration,
}

impl Default for Df1Config {
    fn default() -> Self {
        Self {
            destination: 0x00,
            source: 0x01,
            timeout: Duration::from_secs(5),
            max_retries: 3,
            retry_delay: Duration::from_millis(100),
        }
    }
}

impl Df1Config {
    /// Erstellt eine neue Konfiguration
    pub fn new(destination: u8, source: u8) -> Self {
        Self {
            destination,
            source,
            ..Default::default()
        }
    }
}

/// DF1 Client f?r die Kommunikation mit einem PLC
#[derive(Debug)]
pub struct Df1Client {
    /// Serial-Port-Verbindung
    port: SerialStream,
    /// Konfiguration
    config: Df1Config,
    /// N?chste Transaktionsnummer
    next_transaction: u16,
}

impl Df1Client {
    /// Erstellt einen neuen DF1 Client
    pub async fn new(port_path: &str, config: Df1Config) -> Result<Self> {
        let port = tokio_serial::new(port_path, 9600)
            .open_native_async()
            .map_err(|e| Df1Error::SerialPort(format!("Failed to open port: {}", e)))?;

        Ok(Self {
            port,
            config,
            next_transaction: 1,
        })
    }

    /// Erstellt einen neuen DF1 Client mit Baudrate
    pub async fn with_baudrate(port_path: &str, baudrate: u32, config: Df1Config) -> Result<Self> {
        let port = tokio_serial::new(port_path, baudrate)
            .open_native_async()
            .map_err(|e| Df1Error::SerialPort(format!("Failed to open port: {}", e)))?;

        Ok(Self {
            port,
            config,
            next_transaction: 1,
        })
    }

    /// Liest Daten vom PLC
    pub async fn read(&mut self, request: ReadRequest) -> Result<ReadResponse> {
        self.send_request_with_retry(request).await
    }

    /// Schreibt Daten zum PLC
    pub async fn write(&mut self, request: WriteRequest) -> Result<WriteResponse> {
        self.send_write_request_with_retry(request).await
    }

    /// Sendet einen Request mit Retry-Logik
    async fn send_request_with_retry(&mut self, request: ReadRequest) -> Result<ReadResponse> {
        let mut last_error = None;

        for attempt in 0..=self.config.max_retries {
            match self.send_read_request(&request).await {
                Ok(response) => {
                    if response.status == crate::command::Status::Success {
                        return Ok(response);
                    } else {
                        return Err(Df1Error::ProtocolError(response.status as u8));
                    }
                }
                Err(e) => {
                    last_error = Some(e);
                    if attempt < self.config.max_retries {
                        tokio::time::sleep(self.config.retry_delay).await;
                    }
                }
            }
        }

        Err(last_error.unwrap_or(Df1Error::Timeout))
    }

    /// Sendet einen Write-Request mit Retry-Logik
    async fn send_write_request_with_retry(
        &mut self,
        request: WriteRequest,
    ) -> Result<WriteResponse> {
        let mut last_error = None;

        for attempt in 0..=self.config.max_retries {
            match self.send_write_request(&request).await {
                Ok(response) => {
                    if response.status == crate::command::Status::Success {
                        return Ok(response);
                    } else {
                        return Err(Df1Error::ProtocolError(response.status as u8));
                    }
                }
                Err(e) => {
                    last_error = Some(e);
                    if attempt < self.config.max_retries {
                        tokio::time::sleep(self.config.retry_delay).await;
                    }
                }
            }
        }

        Err(last_error.unwrap_or(Df1Error::Timeout))
    }

    /// Sendet einen Read-Request
    async fn send_read_request(&mut self, request: &ReadRequest) -> Result<ReadResponse> {
        let transaction = self.next_transaction();
        let frame = request.to_frame(self.config.destination, self.config.source, transaction);

        self.send_frame(&frame).await?;
        let response_frame = self.receive_frame().await?;

        // Pr?fe Transaktionsnummer
        if response_frame.transaction != transaction {
            return Err(Df1Error::InvalidFrame(format!(
                "Transaction mismatch: expected {}, got {}",
                transaction, response_frame.transaction
            )));
        }

        ReadResponse::from_frame(&response_frame)
    }

    /// Sendet einen Write-Request
    async fn send_write_request(&mut self, request: &WriteRequest) -> Result<WriteResponse> {
        let transaction = self.next_transaction();
        let frame = request.to_frame(self.config.destination, self.config.source, transaction);

        self.send_frame(&frame).await?;
        let response_frame = self.receive_frame().await?;

        // Pr?fe Transaktionsnummer
        if response_frame.transaction != transaction {
            return Err(Df1Error::InvalidFrame(format!(
                "Transaction mismatch: expected {}, got {}",
                transaction, response_frame.transaction
            )));
        }

        WriteResponse::from_frame(&response_frame)
    }

    /// Sendet einen Frame zum PLC
    async fn send_frame(&mut self, frame: &Df1Frame) -> Result<()> {
        let data = frame.serialize();
        self.port
            .write_all(&data)
            .await
            .map_err(|e| Df1Error::Io(e))?;
        self.port.flush().await.map_err(|e| Df1Error::Io(e))?;
        Ok(())
    }

    /// Empf?ngt einen Frame vom PLC
    async fn receive_frame(&mut self) -> Result<Df1Frame> {
        let mut buffer = bytes::BytesMut::new();
        let mut state = FrameParseState::WaitingForStart;

        loop {
            let byte = timeout(self.config.timeout, self.port.read_u8())
                .await
                .map_err(|_| Df1Error::Timeout)?
                .map_err(|e| Df1Error::Io(e))?;

            buffer.put_u8(byte);

            match state {
                FrameParseState::WaitingForStart => {
                    if byte == crate::frame::DLE {
                        state = FrameParseState::WaitingForStx;
                    } else {
                        buffer.clear();
                    }
                }
                FrameParseState::WaitingForStx => {
                    if byte == crate::frame::STX {
                        state = FrameParseState::ReadingFrame;
                    } else {
                        buffer.clear();
                        state = FrameParseState::WaitingForStart;
                    }
                }
                FrameParseState::ReadingFrame => {
                    // Pr?fe auf DLE ETX Sequenz
                    if buffer.len() >= 2 {
                        let len = buffer.len();
                        if buffer[len - 2] == crate::frame::DLE
                            && buffer[len - 1] == crate::frame::ETX
                        {
                            // Frame vollst?ndig, BCC folgt
                            state = FrameParseState::WaitingForBcc;
                        }
                    }
                }
                FrameParseState::WaitingForBcc => {
                    // BCC empfangen, Frame ist vollst?ndig
                    return Df1Frame::parse(&buffer);
                }
            }
        }
    }

    /// Gibt die n?chste Transaktionsnummer zur?ck und inkrementiert
    fn next_transaction(&mut self) -> u16 {
        let transaction = self.next_transaction;
        self.next_transaction = self.next_transaction.wrapping_add(1);
        transaction
    }

    /// Trennt die Verbindung
    pub fn disconnect(self) -> Result<()> {
        // Port wird automatisch geschlossen beim Drop
        Ok(())
    }
}

/// Zust?nde f?r Frame-Parsing
#[derive(Debug, Clone, Copy)]
enum FrameParseState {
    WaitingForStart,
    WaitingForStx,
    ReadingFrame,
    WaitingForBcc,
}

/// Trait f?r asynchrone DF1-Operationen
#[async_trait]
pub trait Df1Operations {
    /// Liest einen Integer-Wert
    async fn read_integer(&mut self, file_number: u8, element: u16) -> Result<i16>;
    
    /// Liest mehrere Integer-Werte
    async fn read_integers(&mut self, file_number: u8, start_element: u16, count: u16) -> Result<Vec<i16>>;
    
    /// Schreibt einen Integer-Wert
    async fn write_integer(&mut self, file_number: u8, element: u16, value: i16) -> Result<()>;
    
    /// Schreibt mehrere Integer-Werte
    async fn write_integers(&mut self, file_number: u8, start_element: u16, values: &[i16]) -> Result<()>;
    
    /// Liest einen Bit-Wert
    async fn read_bit(&mut self, file_number: u8, element: u16, sub_element: u8) -> Result<bool>;
    
    /// Schreibt einen Bit-Wert
    async fn write_bit(&mut self, file_number: u8, element: u16, sub_element: u8, value: bool) -> Result<()>;
}

#[async_trait]
impl Df1Operations for Df1Client {
    async fn read_integer(&mut self, file_number: u8, element: u16) -> Result<i16> {
        let address = Address::integer(file_number, element);
        let request = ReadRequest::new(address, 1);
        let response = self.read(request).await?;
        
        if response.data.len() < 2 {
            return Err(Df1Error::InvalidDataLength(response.data.len()));
        }
        
        Ok(i16::from_le_bytes([response.data[0], response.data[1]]))
    }
    
    async fn read_integers(&mut self, file_number: u8, start_element: u16, count: u16) -> Result<Vec<i16>> {
        let address = Address::integer(file_number, start_element);
        let request = ReadRequest::new(address, count);
        let response = self.read(request).await?;
        
        if response.data.len() < (count as usize * 2) {
            return Err(Df1Error::InvalidDataLength(response.data.len()));
        }
        
        let mut result = Vec::new();
        for i in 0..count as usize {
            let offset = i * 2;
            result.push(i16::from_le_bytes([
                response.data[offset],
                response.data[offset + 1],
            ]));
        }
        
        Ok(result)
    }
    
    async fn write_integer(&mut self, file_number: u8, element: u16, value: i16) -> Result<()> {
        let address = Address::integer(file_number, element);
        let data = Bytes::from(value.to_le_bytes().to_vec());
        let request = WriteRequest::new(address, data);
        self.write(request).await?;
        Ok(())
    }
    
    async fn write_integers(&mut self, file_number: u8, start_element: u16, values: &[i16]) -> Result<()> {
        let address = Address::integer(file_number, start_element);
        let mut data = bytes::BytesMut::new();
        for value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }
        let request = WriteRequest::new(address, data.freeze());
        self.write(request).await?;
        Ok(())
    }
    
    async fn read_bit(&mut self, file_number: u8, element: u16, sub_element: u8) -> Result<bool> {
        let address = Address::bit(file_number, element, sub_element);
        let request = ReadRequest::new(address, 1);
        let response = self.read(request).await?;
        
        if response.data.is_empty() {
            return Err(Df1Error::InvalidDataLength(0));
        }
        
        Ok(response.data[0] != 0)
    }
    
    async fn write_bit(&mut self, file_number: u8, element: u16, sub_element: u8, value: bool) -> Result<()> {
        let address = Address::bit(file_number, element, sub_element);
        let data = Bytes::from(vec![if value { 1u8 } else { 0u8 }]);
        let request = WriteRequest::new(address, data);
        self.write(request).await?;
        Ok(())
    }
}
