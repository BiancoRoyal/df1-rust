use std::io::{self, ErrorKind};
use std::time::{Duration, Instant};

use log::{debug, trace, warn};

use crate::command::Command;
use crate::error::Df1Error;
use crate::frame::{self, Frame};
use crate::transport::Transport;
use crate::types::{Address, FileType, PlcMode};

const DEFAULT_ACK_TIMEOUT: Duration = Duration::from_millis(150);
const DEFAULT_REPLY_TIMEOUT: Duration = Duration::from_millis(750);
const DEFAULT_RETRIES: u8 = 3;

/// Vollstaendiger DF1-Client mit ACK/NAK-Handshake und Frame-Handling.
pub struct Df1Client<T> {
    transport: T,
    source: u8,
    destination: u8,
    next_tns: u16,
    retries: u8,
    use_handshake: bool,
    ack_timeout: Duration,
    reply_timeout: Duration,
}

impl<T> Df1Client<T>
where
    T: Transport,
{
    /// Erstellt einen Client mit Standardparametern.
    #[must_use]
    pub fn new(transport: T, source: u8, destination: u8) -> Self {
        Self {
            transport,
            source,
            destination,
            next_tns: 1,
            retries: DEFAULT_RETRIES,
            use_handshake: true,
            ack_timeout: DEFAULT_ACK_TIMEOUT,
            reply_timeout: DEFAULT_REPLY_TIMEOUT,
        }
    }

    /// Startet einen Builder zur detaillierten Konfiguration.
    #[must_use]
    pub fn builder(transport: T) -> Df1ClientBuilder<T> {
        Df1ClientBuilder::new(transport)
    }

    /// Liefert die aktuell verwendeten Quell- und Zieladressen.
    #[must_use]
    pub fn stations(&self) -> (u8, u8) {
        (self.source, self.destination)
    }

    /// Setzt die Link-IDs zur Laufzeit neu.
    pub fn set_stations(&mut self, source: u8, destination: u8) {
        self.source = source;
        self.destination = destination;
    }

    /// Aktiviert oder deaktiviert den ACK/NAK-Handshake.
    pub fn set_handshake(&mut self, enabled: bool) {
        self.use_handshake = enabled;
    }

    /// Setzt individuelle Werte fuer Timeouts und Wiederholungszaehler.
    pub fn set_timeouts(&mut self, ack_timeout: Duration, reply_timeout: Duration) {
        self.ack_timeout = ack_timeout;
        self.reply_timeout = reply_timeout;
    }

    /// Setzt die maximale Anzahl automatischer Wiederholungen.
    pub fn set_retries(&mut self, retries: u8) {
        self.retries = retries;
    }

    /// Gewaehrt direkten Zugriff auf den unterliegenden Transport.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Gibt den Transport zurueck und zerlegt den Client.
    pub fn into_inner(self) -> T {
        self.transport
    }

    /// Fuehrt einen beliebigen DF1-Befehl aus und gibt die Nutzdaten zurueck.
    pub fn execute(&mut self, command: Command) -> Result<Vec<u8>, Df1Error> {
        let frame = self.execute_raw(command)?;
        Ok(normalize_payload(frame.data))
    }

    /// Fuehrt einen DF1-Befehl aus und liefert den kompletten Antwort-Rahmen.
    pub fn execute_raw(&mut self, command: Command) -> Result<Frame, Df1Error> {
        let tns = self.allocate_tns();
        let encoded = Frame::request(
            self.destination,
            self.source,
            command.code().as_u8(),
            tns,
            command.into_payload(),
        )
        .encode();

        for attempt in 0..=self.retries {
            trace!("Sende DF1-Rahmen, Versuch {}", attempt + 1);
            self.send_frame(&encoded)?;

            if self.use_handshake {
                match self.wait_for_ack() {
                    Ok(()) => {}
                    Err(err) => {
                        warn!("ACK fehlgeschlagen: {err}");
                        if attempt == self.retries {
                            return Err(err);
                        }
                        continue;
                    }
                }
            }

            match self.read_matching_response(tns) {
                Ok(response) => {
                    if self.use_handshake {
                        self.send_ack()?;
                    }

                    if response.status != 0 {
                        let extended = response.data.get(0).copied().unwrap_or(0);
                        return Err(Df1Error::PlcError {
                            code: response.status,
                            extended,
                        });
                    }

                    return Ok(response);
                }
                Err(err @ Df1Error::ReplyTimeout { .. }) => {
                    warn!("Timeout bei Antwort: {err}");
                    if attempt == self.retries {
                        return Err(err);
                    }
                }
                Err(err) => return Err(err),
            }
        }

        Err(Df1Error::ReplyTimeout {
            timeout: self.reply_timeout,
        })
    }

    /// Liest Integer-Werte (16 Bit) aus einer Datei.
    pub fn read_words(&mut self, address: Address, count: u16) -> Result<Vec<u16>, Df1Error> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let payload = self.execute(Command::typed_logical_read(address, count))?;
        expect_byte_len(payload, (count as usize) * 2).map(|data| {
            data.chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect()
        })
    }

    /// Schreibt Integer-Werte (16 Bit) in eine Datei.
    pub fn write_words(&mut self, address: Address, words: &[u16]) -> Result<(), Df1Error> {
        if words.is_empty() {
            return Ok(());
        }
        self.execute(Command::typed_logical_write_words(address, words))?
            .is_empty()
            .then_some(())
            .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    /// Liest Gleitkommawerte (32 Bit) aus der angegebenen Datei.
    pub fn read_floats(&mut self, address: Address, count: u16) -> Result<Vec<f32>, Df1Error> {
        if count == 0 {
            return Ok(Vec::new());
        }
        if address.file_type != FileType::Floating {
            debug!(
                "read_floats fuer Dateityp {:?} aufgerufen (erwartet Floating)",
                address.file_type
            );
        }
        let words = count
            .checked_mul(2)
            .ok_or_else(|| Df1Error::frame_error("Angeforderte Elementanzahl zu gross"))?;
        let payload = self.execute(Command::typed_logical_read(address, words))?;
        let data = expect_byte_len(payload, (count as usize) * 4)?;
        Ok(data
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect())
    }

    /// Schreibt Gleitkommawerte (32 Bit) in eine Datei.
    pub fn write_floats(&mut self, address: Address, values: &[f32]) -> Result<(), Df1Error> {
        if values.is_empty() {
            return Ok(());
        }
        if address.file_type != FileType::Floating {
            debug!(
                "write_floats fuer Dateityp {:?} aufgerufen (erwartet Floating)",
                address.file_type
            );
        }
        let mut buffer = Vec::with_capacity(values.len() * 4);
        for value in values {
            buffer.extend_from_slice(&value.to_le_bytes());
        }
        self.write_typed_bytes(address, &buffer)
    }

    /// Liest einzelne Bits. Rueckgabewerte werden als bool-Puffer geliefert.
    pub fn read_bits(&mut self, address: Address, bit_count: u16) -> Result<Vec<bool>, Df1Error> {
        if bit_count == 0 {
            return Ok(Vec::new());
        }
        let word_count = ((bit_count as usize + 15) / 16) as u16;
        let payload = self.execute(Command::typed_logical_read(address, word_count))?;
        let data = expect_byte_len(payload, (word_count as usize) * 2)?;

        let mut result = Vec::with_capacity(bit_count as usize);
        for chunk in data.chunks_exact(2) {
            let word = u16::from_le_bytes([chunk[0], chunk[1]]);
            for bit in 0..16 {
                if result.len() == bit_count as usize {
                    break;
                }
                result.push((word >> bit) & 1 == 1);
            }
        }

        Ok(result)
    }

    /// Schreibt einzelne Bits (bzw. ein Bitfeld) in eine Datei.
    pub fn write_bits(&mut self, address: Address, bits: &[bool]) -> Result<(), Df1Error> {
        if bits.is_empty() {
            return Ok(());
        }
        let word_count = (bits.len() + 15) / 16;
        let mut words = Vec::with_capacity(word_count);
        for chunk in bits.chunks(16) {
            let mut word = 0u16;
            for (idx, value) in chunk.iter().enumerate() {
                if *value {
                    word |= 1 << idx;
                }
            }
            words.push(word);
        }

        let bytes: Vec<u8> = words.into_iter().flat_map(|w| w.to_le_bytes()).collect();
        self.execute(Command::typed_logical_write_bytes(address, &bytes))?
            .is_empty()
            .then_some(())
            .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    /// Fuehrt einen Mask Write durch (AND/OR).
    pub fn mask_write(
        &mut self,
        address: Address,
        and_mask: u16,
        or_mask: u16,
    ) -> Result<(), Df1Error> {
        self.execute(Command::typed_logical_mask_write(
            address, and_mask, or_mask,
        ))?
        .is_empty()
        .then_some(())
        .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    /// Passwortgeschuetztes Lesen von 16-Bit-Werten.
    pub fn protected_read_words(
        &mut self,
        address: Address,
        count: u16,
        password: u16,
    ) -> Result<Vec<u16>, Df1Error> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let payload = self.execute(Command::protected_typed_logical_read(
            address, count, password,
        ))?;
        expect_byte_len(payload, (count as usize) * 2).map(|data| {
            data.chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect()
        })
    }

    /// Passwortgeschuetztes Schreiben von 16-Bit-Werten.
    pub fn protected_write_words(
        &mut self,
        address: Address,
        words: &[u16],
        password: u16,
    ) -> Result<(), Df1Error> {
        if words.is_empty() {
            return Ok(());
        }
        let buffer: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        self.execute(Command::protected_typed_logical_write(
            address, &buffer, password,
        ))?
        .is_empty()
        .then_some(())
        .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    /// Passwortgeschuetztes Schreiben von Rohbytes.
    pub fn protected_write_bytes(
        &mut self,
        address: Address,
        data: &[u8],
        password: u16,
    ) -> Result<(), Df1Error> {
        if data.is_empty() {
            return Ok(());
        }
        self.execute(Command::protected_typed_logical_write(
            address, data, password,
        ))?
        .is_empty()
        .then_some(())
        .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    /// Liest Rohbytes ohne Interpretation (Typed Logical Read).
    pub fn read_typed_bytes(&mut self, address: Address, count: u16) -> Result<Vec<u8>, Df1Error> {
        self.execute(Command::typed_logical_read(address, count))
    }

    /// Schreibt Rohbytes (Typed Logical Write) fuer bereits vorliegende Daten.
    pub fn write_typed_bytes(&mut self, address: Address, data: &[u8]) -> Result<(), Df1Error> {
        if data.is_empty() {
            return Ok(());
        }
        self.execute(Command::typed_logical_write_bytes(address, data))?
            .is_empty()
            .then_some(())
            .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    /// Liefert den Link-Status der Steuerung (Kommando 0x03).
    pub fn read_link_status(&mut self) -> Result<Vec<u8>, Df1Error> {
        self.execute(Command::read_link_status())
    }

    /// Liefert den I/O-Status der Steuerung.
    pub fn read_io_status(&mut self) -> Result<Vec<u8>, Df1Error> {
        self.execute(Command::read_io_status())
    }

    /// Wechselt den PLC-Betriebsmodus.
    pub fn change_mode(&mut self, mode: PlcMode) -> Result<(), Df1Error> {
        self.execute(Command::change_mode(mode.as_u8()))?
            .is_empty()
            .then_some(())
            .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    /// Loescht anstehende Fehler in der Steuerung.
    pub fn clear_faults(&mut self) -> Result<(), Df1Error> {
        self.execute(Command::clear_faults())?
            .is_empty()
            .then_some(())
            .ok_or_else(|| Df1Error::frame_error("Antwort enthaelt unerwartete Daten"))
    }

    fn send_frame(&mut self, bytes: &[u8]) -> Result<(), Df1Error> {
        self.transport.write_all(bytes)?;
        self.transport.flush()?;
        Ok(())
    }

    fn wait_for_ack(&mut self) -> Result<(), Df1Error> {
        self.transport
            .set_read_timeout(Some(self.ack_timeout))
            .unwrap_or(());

        let mut buffer = [0u8; 1];
        loop {
            match self.transport.read(&mut buffer) {
                Ok(0) => {
                    return Err(Df1Error::AckTimeout {
                        timeout: self.ack_timeout,
                    })
                }
                Ok(_) => match buffer[0] {
                    frame::ACK => return Ok(()),
                    frame::NAK => return Err(Df1Error::NegativeAck),
                    frame::DLE => {
                        let mut follow = [0u8; 1];
                        self.transport.read_exact(&mut follow)?;
                        match follow[0] {
                            frame::ACK => return Ok(()),
                            frame::NAK => return Err(Df1Error::NegativeAck),
                            frame::EOT | frame::ENQ => continue,
                            other => return Err(Df1Error::UnexpectedAck(other)),
                        }
                    }
                    frame::EOT | frame::ENQ => continue,
                    other => return Err(Df1Error::UnexpectedAck(other)),
                },
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(err) if is_timeout(&err) => {
                    return Err(Df1Error::AckTimeout {
                        timeout: self.ack_timeout,
                    })
                }
                Err(err) => return Err(Df1Error::Io(err)),
            }
        }
    }

    fn read_matching_response(&mut self, expected_tns: u16) -> Result<Frame, Df1Error> {
        self.transport
            .set_read_timeout(Some(self.reply_timeout))
            .unwrap_or(());

        let start = Instant::now();
        loop {
            if self.reply_timeout != Duration::MAX && start.elapsed() > self.reply_timeout {
                return Err(Df1Error::ReplyTimeout {
                    timeout: self.reply_timeout,
                });
            }

            let raw = self.read_raw_frame()?;
            let frame = Frame::decode(&raw)?;

            if frame.tns != expected_tns {
                debug!(
                    "Ignoriere Rahmen mit TNS {:04x} (erwartet {:04x})",
                    frame.tns, expected_tns
                );
                continue;
            }

            if frame.destination != self.source || frame.source != self.destination {
                debug!(
                    "Rahmen von unerwarteter Station (src {:02x}, dst {:02x})",
                    frame.source, frame.destination
                );
                continue;
            }

            return Ok(frame);
        }
    }

    fn read_raw_frame(&mut self) -> Result<Vec<u8>, Df1Error> {
        let mut buffer = Vec::with_capacity(64);
        let mut byte = [0u8; 1];

        // Suche nach DLE STX
        loop {
            match self.transport.read(&mut byte) {
                Ok(0) => {
                    return Err(Df1Error::ReplyTimeout {
                        timeout: self.reply_timeout,
                    })
                }
                Ok(_) => {
                    match byte[0] {
                        frame::DLE => {
                            let mut next = [0u8; 1];
                            self.transport.read_exact(&mut next)?;
                            match next[0] {
                                frame::STX => {
                                    buffer.push(frame::DLE);
                                    buffer.push(frame::STX);
                                    break;
                                }
                                frame::ACK => {
                                    trace!("Empfange zwischengeschaltetes ACK");
                                    continue;
                                }
                                frame::NAK => return Err(Df1Error::NegativeAck),
                                frame::EOT | frame::ENQ => continue,
                                other => {
                                    // Ausnahmsweise behandeln wir das Zeichen als normalen Datenstrom
                                    buffer.push(frame::DLE);
                                    buffer.push(other);
                                    break;
                                }
                            }
                        }
                        frame::ACK => {
                            trace!("Ignoriere einzelnes ACK");
                            continue;
                        }
                        frame::NAK => return Err(Df1Error::NegativeAck),
                        frame::EOT | frame::ENQ => continue,
                        _ => continue,
                    }
                }
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(err) if is_timeout(&err) => {
                    return Err(Df1Error::ReplyTimeout {
                        timeout: self.reply_timeout,
                    })
                }
                Err(err) => return Err(Df1Error::Io(err)),
            }
        }

        let mut dle_pending = false;
        loop {
            self.transport.read_exact(&mut byte)?;
            buffer.push(byte[0]);

            if dle_pending {
                match byte[0] {
                    frame::ETX => {
                        let mut crc = [0u8; 2];
                        self.transport.read_exact(&mut crc)?;
                        buffer.extend_from_slice(&crc);
                        break;
                    }
                    frame::DLE => {
                        dle_pending = false;
                    }
                    _ => {
                        dle_pending = false;
                    }
                }
            } else if byte[0] == frame::DLE {
                dle_pending = true;
            }
        }

        Ok(buffer)
    }

    fn send_ack(&mut self) -> Result<(), Df1Error> {
        self.transport.write_all(&[frame::ACK])?;
        self.transport.flush()?;
        Ok(())
    }

    fn allocate_tns(&mut self) -> u16 {
        let current = self.next_tns;
        self.next_tns = self.next_tns.wrapping_add(1);
        current
    }
}

/// Builder fuer einen DF1-Client.
pub struct Df1ClientBuilder<T> {
    transport: T,
    source: u8,
    destination: u8,
    retries: u8,
    handshaking: bool,
    ack_timeout: Duration,
    reply_timeout: Duration,
}

impl<T> Df1ClientBuilder<T>
where
    T: Transport,
{
    fn new(transport: T) -> Self {
        Self {
            transport,
            source: 0x10,
            destination: 0x01,
            retries: DEFAULT_RETRIES,
            handshaking: true,
            ack_timeout: DEFAULT_ACK_TIMEOUT,
            reply_timeout: DEFAULT_REPLY_TIMEOUT,
        }
    }

    #[must_use]
    pub fn source(mut self, source: u8) -> Self {
        self.source = source;
        self
    }

    #[must_use]
    pub fn destination(mut self, destination: u8) -> Self {
        self.destination = destination;
        self
    }

    #[must_use]
    pub fn retries(mut self, retries: u8) -> Self {
        self.retries = retries;
        self
    }

    #[must_use]
    pub fn ack_timeout(mut self, timeout: Duration) -> Self {
        self.ack_timeout = timeout;
        self
    }

    #[must_use]
    pub fn reply_timeout(mut self, timeout: Duration) -> Self {
        self.reply_timeout = timeout;
        self
    }

    #[must_use]
    pub fn handshake(mut self, enabled: bool) -> Self {
        self.handshaking = enabled;
        self
    }

    pub fn build(self) -> Df1Client<T> {
        Df1Client {
            transport: self.transport,
            source: self.source,
            destination: self.destination,
            next_tns: 1,
            retries: self.retries,
            use_handshake: self.handshaking,
            ack_timeout: self.ack_timeout,
            reply_timeout: self.reply_timeout,
        }
    }
}

fn is_timeout(err: &io::Error) -> bool {
    matches!(err.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
}

fn normalize_payload(mut data: Vec<u8>) -> Vec<u8> {
    if data.is_empty() {
        return data;
    }

    if data.len() >= 1 && data[0] as usize == data.len() - 1 {
        data.remove(0);
    } else if data.len() >= 2 {
        let length = u16::from_le_bytes([data[0], data[1]]) as usize;
        if length == data.len() - 2 {
            data.drain(0..2);
        }
    }

    data
}

fn expect_byte_len(mut data: Vec<u8>, expected: usize) -> Result<Vec<u8>, Df1Error> {
    data = normalize_payload(data);
    if data.len() != expected {
        return Err(Df1Error::frame_error(format!(
            "unerwartete Datenlaenge: erwartet {}, erhalten {}",
            expected,
            data.len()
        )));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    use crate::command::CommandCode;
    use crate::frame;

    #[derive(Default)]
    struct MockTransport {
        read: VecDeque<u8>,
        written: Vec<u8>,
    }

    impl MockTransport {
        fn with_bytes(bytes: Vec<u8>) -> Self {
            Self {
                read: VecDeque::from(bytes),
                written: Vec::new(),
            }
        }
    }

    impl Transport for MockTransport {
        fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
            self.written.extend_from_slice(buf);
            Ok(())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }

        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.read.is_empty() {
                return Err(io::Error::new(io::ErrorKind::WouldBlock, "leer"));
            }

            let mut idx = 0;
            while idx < buf.len() && !self.read.is_empty() {
                buf[idx] = self.read.pop_front().unwrap();
                idx += 1;
            }
            Ok(idx)
        }
    }

    #[test]
    fn normalize_strips_byte_prefix() {
        let data = normalize_payload(vec![4, 1, 2, 3, 4]);
        assert_eq!(data, vec![1, 2, 3, 4]);
    }

    #[test]
    fn normalize_strips_word_prefix() {
        let data = normalize_payload(vec![2, 0, 1, 2]);
        assert_eq!(data, vec![1, 2]);
    }

    #[test]
    fn normalize_keeps_plain_payload() {
        let data = normalize_payload(vec![1, 2, 3]);
        assert_eq!(data, vec![1, 2, 3]);
    }

    #[test]
    fn expect_byte_len_checks() {
        expect_byte_len(vec![2, 0, 1, 2], 2).expect("len");
        let err = expect_byte_len(vec![2, 0, 1, 2, 3], 2).unwrap_err();
        assert!(matches!(err, Df1Error::Frame(_)));
    }

    #[test]
    fn end_to_end_read_words() {
        let tns = 1u16;
        let response_frame = Frame::with_status(
            0x01,
            0x64,
            CommandCode::DlRead.as_u8(),
            0,
            tns,
            vec![2, 0, 0x34, 0x12],
        );
        let mut response_bytes = response_frame.encode();
        let mut inbound = vec![frame::ACK];
        inbound.append(&mut response_bytes);

        let mock = MockTransport::with_bytes(inbound);
        let mut client = Df1Client::new(mock, 0x01, 0x64);
        let address = Address::new(FileType::Integer, 7, 0);

        let values = client.read_words(address, 1).expect("read_words");
        assert_eq!(values, vec![0x1234]);

        let transport = client.into_inner();
        assert_eq!(transport.written.last().copied(), Some(frame::ACK));

        let request_bytes = &transport.written[..transport.written.len() - 1];
        let request_frame = Frame::decode(request_bytes).expect("decode request");
        assert_eq!(request_frame.command, CommandCode::DlRead.as_u8());
        assert_eq!(request_frame.tns, tns);
        assert_eq!(request_frame.source, 0x01);
        assert_eq!(request_frame.destination, 0x64);
    }
}
