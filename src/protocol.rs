//! DF1-Protokoll-Implementierung mit Full-Duplex und Half-Duplex Modi

use crate::checksum::ChecksumType;
use crate::commands::Command;
use crate::constants::*;
use crate::error::{Df1Error, Result};
use crate::frame::{Frame, FrameType};
use bytes::{BufMut, BytesMut};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;
use tracing::{debug, trace, warn};

/// ?bertragungsmodus f?r DF1-Kommunikation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransmissionMode {
    /// Full-Duplex-Modus (Master-Slave, keine Token)
    FullDuplex,
    /// Half-Duplex-Modus (Master-Slave mit Polling)
    HalfDuplex,
}

/// DF1-Protokoll-Handler
pub struct Df1Protocol {
    /// ?bertragungsmodus
    pub mode: TransmissionMode,
    /// Quell-Adresse (dieser Knoten)
    pub source_address: u8,
    /// Ziel-Adresse (PLC)
    pub destination_address: u8,
    /// Checksum-Typ
    pub checksum_type: ChecksumType,
    /// N?chste Transaction ID (f?r Full-Duplex)
    transaction_id: u16,
    /// Timeout f?r Antworten
    pub response_timeout: Duration,
    /// Maximale Wiederholungsversuche
    pub max_retries: usize,
}

impl Df1Protocol {
    /// Erstellt einen neuen DF1-Protokoll-Handler
    pub fn new(
        mode: TransmissionMode,
        source_address: u8,
        destination_address: u8,
        checksum_type: ChecksumType,
    ) -> Self {
        Df1Protocol {
            mode,
            source_address,
            destination_address,
            checksum_type,
            transaction_id: 0,
            response_timeout: Duration::from_millis(DEFAULT_TIMEOUT_MS),
            max_retries: RETRY_COUNT,
        }
    }

    /// Sendet einen Befehl und wartet auf Antwort
    pub async fn send_command<IO: AsyncReadExt + AsyncWriteExt + Unpin>(
        &mut self,
        io: &mut IO,
        command: Command,
    ) -> Result<Frame> {
        let mut retries = 0;

        loop {
            match self.try_send_command(io, command.clone()).await {
                Ok(reply) => return Ok(reply),
                Err(e) if e.is_transient() && retries < self.max_retries => {
                    retries += 1;
                    warn!(
                        "Vor?bergehender Fehler beim Senden des Befehls (Versuch {}/{}): {}",
                        retries, self.max_retries, e
                    );
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(e) => {
                    return Err(e);
                }
            }
        }
    }

    /// Versucht, einen Befehl zu senden (ein Versuch)
    async fn try_send_command<IO: AsyncReadExt + AsyncWriteExt + Unpin>(
        &mut self,
        io: &mut IO,
        command: Command,
    ) -> Result<Frame> {
        match self.mode {
            TransmissionMode::FullDuplex => self.send_command_full_duplex(io, command).await,
            TransmissionMode::HalfDuplex => self.send_command_half_duplex(io, command).await,
        }
    }

    /// Sendet einen Befehl im Full-Duplex-Modus
    async fn send_command_full_duplex<IO: AsyncReadExt + AsyncWriteExt + Unpin>(
        &mut self,
        io: &mut IO,
        command: Command,
    ) -> Result<Frame> {
        // Inkrementiere Transaction ID
        let tns = self.transaction_id;
        self.transaction_id = self.transaction_id.wrapping_add(1);

        // Erstelle Command-Frame
        let frame = Frame::command(
            self.source_address,
            self.destination_address,
            Some(tns),
            command,
            self.checksum_type,
        );

        // Sende Frame
        let frame_bytes = frame.to_bytes()?;
        trace!("Sende Frame: {:02x?}", frame_bytes);
        io.write_all(&frame_bytes).await?;
        io.flush().await?;

        // Warte auf ACK
        let ack = self.receive_frame_with_timeout(io).await?;
        if ack.frame_type != FrameType::Ack {
            return Err(Df1Error::UnexpectedResponse(format!(
                "Erwartet ACK, erhalten: {:?}",
                ack.frame_type
            )));
        }
        debug!("ACK empfangen");

        // Warte auf Reply
        let reply = self.receive_frame_with_timeout(io).await?;
        if reply.frame_type != FrameType::Reply {
            return Err(Df1Error::UnexpectedResponse(format!(
                "Erwartet Reply, erhalten: {:?}",
                reply.frame_type
            )));
        }

        // Sende ACK f?r Reply
        let ack_frame = Frame::ack(self.destination_address, self.source_address);
        let ack_bytes = ack_frame.to_bytes()?;
        io.write_all(&ack_bytes).await?;
        io.flush().await?;
        debug!("ACK f?r Reply gesendet");

        // Pr?fe Status
        if let Some(status) = reply.status {
            if status != STS_SUCCESS {
                return Err(Df1Error::from_status(status));
            }
        }

        Ok(reply)
    }

    /// Sendet einen Befehl im Half-Duplex-Modus
    async fn send_command_half_duplex<IO: AsyncReadExt + AsyncWriteExt + Unpin>(
        &mut self,
        io: &mut IO,
        command: Command,
    ) -> Result<Frame> {
        // Sende ENQ um Token anzufordern
        let enq = Frame::enq(self.destination_address, self.source_address);
        let enq_bytes = enq.to_bytes()?;
        trace!("Sende ENQ: {:02x?}", enq_bytes);
        io.write_all(&enq_bytes).await?;
        io.flush().await?;

        // Warte auf ACK f?r ENQ
        let ack = self.receive_frame_with_timeout(io).await?;
        if ack.frame_type != FrameType::Ack {
            return Err(Df1Error::UnexpectedResponse(
                "Erwartet ACK auf ENQ".to_string(),
            ));
        }
        debug!("ACK auf ENQ empfangen, sende Command");

        // Erstelle und sende Command-Frame
        let frame = Frame::command(
            self.source_address,
            self.destination_address,
            None, // Keine Transaction ID im Half-Duplex
            command,
            self.checksum_type,
        );

        let frame_bytes = frame.to_bytes()?;
        trace!("Sende Command Frame: {:02x?}", frame_bytes);
        io.write_all(&frame_bytes).await?;
        io.flush().await?;

        // Warte auf ACK
        let ack = self.receive_frame_with_timeout(io).await?;
        if ack.frame_type != FrameType::Ack {
            return Err(Df1Error::UnexpectedResponse(
                "Erwartet ACK auf Command".to_string(),
            ));
        }
        debug!("ACK auf Command empfangen");

        // Warte auf Reply
        let reply = self.receive_frame_with_timeout(io).await?;
        if reply.frame_type != FrameType::Reply {
            return Err(Df1Error::UnexpectedResponse(format!(
                "Erwartet Reply, erhalten: {:?}",
                reply.frame_type
            )));
        }

        // Sende ACK f?r Reply
        let ack_frame = Frame::ack(self.destination_address, self.source_address);
        let ack_bytes = ack_frame.to_bytes()?;
        io.write_all(&ack_bytes).await?;
        io.flush().await?;
        debug!("ACK f?r Reply gesendet");

        // Sende EOT um Token freizugeben
        let mut eot = BytesMut::new();
        eot.extend_from_slice(&[EOT]);
        io.write_all(&eot).await?;
        io.flush().await?;
        debug!("EOT gesendet, Token freigegeben");

        // Pr?fe Status
        if let Some(status) = reply.status {
            if status != STS_SUCCESS {
                return Err(Df1Error::from_status(status));
            }
        }

        Ok(reply)
    }

    /// Empf?ngt ein Frame mit Timeout
    async fn receive_frame_with_timeout<IO: AsyncReadExt + Unpin>(
        &self,
        io: &mut IO,
    ) -> Result<Frame> {
        match timeout(self.response_timeout, self.receive_frame(io)).await {
            Ok(result) => result,
            Err(_) => Err(Df1Error::ResponseTimeout(
                self.response_timeout.as_millis() as u64
            )),
        }
    }

    /// Empf?ngt ein Frame vom Stream
    async fn receive_frame<IO: AsyncReadExt + Unpin>(&self, io: &mut IO) -> Result<Frame> {
        let mut buffer = BytesMut::with_capacity(1024);

        // Lese erstes Byte
        let mut byte = [0u8; 1];
        io.read_exact(&mut byte).await?;
        buffer.put_u8(byte[0]);

        // Pr?fe auf ENQ
        if byte[0] == ENQ {
            trace!("ENQ empfangen");
            return Frame::from_bytes(&buffer);
        }

        // Pr?fe auf DLE
        if byte[0] != DLE {
            return Err(Df1Error::InvalidFrame(format!(
                "Erwartet DLE oder ENQ, erhalten: {:#04x}",
                byte[0]
            )));
        }

        // Lese zweites Byte
        io.read_exact(&mut byte).await?;
        buffer.put_u8(byte[0]);

        // Pr?fe auf ACK/NAK
        if byte[0] == ACK || byte[0] == NAK {
            trace!("ACK/NAK empfangen");
            return Frame::from_bytes(&buffer);
        }

        // STX erwartet f?r Daten-Frame
        if byte[0] != STX {
            return Err(Df1Error::InvalidFrame(format!(
                "Erwartet STX nach DLE, erhalten: {:#04x}",
                byte[0]
            )));
        }

        // Lese bis DLE ETX
        let mut found_etx = false;
        while !found_etx {
            io.read_exact(&mut byte).await?;
            buffer.put_u8(byte[0]);

            if byte[0] == DLE {
                // Peek n?chstes Byte
                io.read_exact(&mut byte).await?;
                buffer.put_u8(byte[0]);

                if byte[0] == ETX {
                    found_etx = true;
                }
                // Wenn es ein gestufftes DLE ist, weitermachen
            }
        }

        // Lese Checksumme (mindestens 1 Byte f?r BCC)
        io.read_exact(&mut byte).await?;
        buffer.put_u8(byte[0]);

        // Wenn es ein DLE ist, lese das n?chste Byte (gestufftes DLE oder Teil von CRC)
        if byte[0] == DLE {
            io.read_exact(&mut byte).await?;
            buffer.put_u8(byte[0]);
        }

        // F?r CRC, versuche ein weiteres Byte zu lesen (mit Timeout)
        if let Ok(Ok(_)) = timeout(Duration::from_millis(50), io.read_exact(&mut byte)).await {
            buffer.put_u8(byte[0]);
            // Wenn es ein DLE ist, lese das n?chste
            if byte[0] == DLE {
                if let Ok(Ok(_)) =
                    timeout(Duration::from_millis(50), io.read_exact(&mut byte)).await
                {
                    buffer.put_u8(byte[0]);
                }
            }
        }

        trace!("Frame empfangen: {:02x?}", buffer);
        Frame::from_bytes(&buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protocol_creation() {
        let protocol =
            Df1Protocol::new(TransmissionMode::FullDuplex, 0x00, 0x01, ChecksumType::Bcc);
        assert_eq!(protocol.mode, TransmissionMode::FullDuplex);
        assert_eq!(protocol.source_address, 0x00);
        assert_eq!(protocol.destination_address, 0x01);
    }

    #[test]
    fn test_transaction_id_increment() {
        let mut protocol =
            Df1Protocol::new(TransmissionMode::FullDuplex, 0x00, 0x01, ChecksumType::Bcc);
        let id1 = protocol.transaction_id;
        protocol.transaction_id = protocol.transaction_id.wrapping_add(1);
        let id2 = protocol.transaction_id;
        assert_eq!(id2, id1 + 1);
    }
}
