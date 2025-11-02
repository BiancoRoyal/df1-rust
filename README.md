# df1-rust

[![Rust](https://img.shields.io/badge/rust-1.82%2B-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

Eine vollst?ndige, moderne Rust-Implementierung des Allen-Bradley DF1-Protokolls.

## Features

? **Vollst?ndige DF1-Protokoll-Implementierung**
- Full-Duplex und Half-Duplex ?bertragungsmodi
- BCC und CRC Checksummen-Unterst?tzung
- Alle Standard-DF1-Befehle (Read, Write, Echo, etc.)
- DLE-Stuffing/Unstuffing
- Automatische Fehlerbehandlung und Retry-Logik

?? **Modern und Performant**
- Asynchrone I/O mit Tokio
- Zero-Copy Operationen wo m?glich
- Type-Safe API
- Umfangreiche Fehlerbehandlung mit `thiserror`

?? **Einfach zu Verwenden**
- High-Level Client-API
- Intuitive Methoden f?r h?ufige Operationen
- Ausf?hrliche Dokumentation und Beispiele

?? **Flexible Konfiguration**
- Konfigurierbare Timeouts und Retry-Versuche
- Unterst?tzung f?r verschiedene Baudrates
- Anpassbare Adressen und Modi

## Installation

F?gen Sie dies zu Ihrer `Cargo.toml` hinzu:

```toml
[dependencies]
df1-rust = "0.1"
tokio = { version = "1.40", features = ["full"] }
```

## Schnellstart

```rust
use df1_rust::{Df1Client, Df1Config, TransmissionMode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Konfiguration erstellen
    let config = Df1Config {
        port: "/dev/ttyUSB0".to_string(),
        baud_rate: 19200,
        source_address: 0x00,
        destination_address: 0x01,
        mode: TransmissionMode::FullDuplex,
    };

    // Client erstellen
    let mut client = Df1Client::new(config).await?;

    // Daten lesen
    let value = client.read_int16(7, 0).await?;
    println!("N7:0 = {}", value);

    // Daten schreiben
    client.write_int16(7, 0, 1234).await?;
    println!("N7:0 auf 1234 gesetzt");

    Ok(())
}
```

## Verwendungsbeispiele

### Echo-Test (Verbindung testen)

```rust
let response = client.echo(vec![1, 2, 3, 4]).await?;
assert_eq!(response, vec![1, 2, 3, 4]);
```

### Integer-Werte lesen

```rust
// Einzelnen Wert lesen
let value = client.read_int16(7, 0).await?;
println!("N7:0 = {}", value);

// Array von Werten lesen
let values = client.read_int16_array(7, 0, 10).await?;
println!("N7:0-9 = {:?}", values);
```

### Integer-Werte schreiben

```rust
// Einzelnen Wert schreiben
client.write_int16(7, 0, 1234).await?;

// Array schreiben
let values = vec![100, 200, 300, 400];
client.write_int16_array(7, 0, &values).await?;
```

### Float-Werte

```rust
// Float lesen
let value = client.read_float32(8, 0).await?;
println!("F8:0 = {}", value);

// Float schreiben
client.write_float32(8, 0, 3.14159).await?;
```

### Bit-Operationen

```rust
// Bit lesen (z.B. B3:0/5)
let bit_value = client.read_bit(3, 0, 5).await?;
println!("B3:0/5 = {}", bit_value);

// Bit setzen
client.write_bit(3, 0, 5, true).await?;

// Bit l?schen
client.write_bit(3, 0, 5, false).await?;
```

### Half-Duplex Modus

```rust
let config = Df1Config {
    port: "/dev/ttyUSB0".to_string(),
    baud_rate: 9600,
    source_address: 0x00,
    destination_address: 0x01,
    mode: TransmissionMode::HalfDuplex,  // Half-Duplex aktivieren
};

let mut client = Df1Client::new(config).await?;
let value = client.read_int16(7, 0).await?;
```

### CRC Checksumme verwenden

```rust
use df1_rust::checksum::ChecksumType;

let mut client = Df1Client::new(config).await?;
client.set_checksum_type(ChecksumType::Crc);  // CRC statt BCC verwenden
```

### Timeout und Retries konfigurieren

```rust
use std::time::Duration;

let mut client = Df1Client::new(config).await?;
client.set_timeout(Duration::from_secs(10));  // 10 Sekunden Timeout
client.set_max_retries(5);  // Maximal 5 Wiederholungsversuche
```

### Unprotected Read/Write

```rust
// Direkter Speicherzugriff per Adresse
let data = client.unprotected_read(0x1000, 10).await?;
client.unprotected_write(0x1000, vec![1, 2, 3, 4]).await?;
```

## Low-Level API

F?r erweiterte Anwendungsf?lle steht die Low-Level API zur Verf?gung:

```rust
use df1_rust::{Frame, Command, commands::CommandCode, frame::FrameType};
use df1_rust::checksum::ChecksumType;

// Frame manuell erstellen
let command = Command::echo(vec![1, 2, 3]);
let frame = Frame::command(0x00, 0x01, Some(0x0001), command, ChecksumType::Bcc);

// Frame serialisieren
let bytes = frame.to_bytes()?;

// Frame deserialisieren
let parsed_frame = Frame::from_bytes(&bytes)?;
```

## Unterst?tzte Befehle

| Befehl | Beschreibung | Command Code |
|--------|--------------|--------------|
| Echo | Verbindungstest | 0x06 |
| Protected Typed Logical Read | Daten aus typisierter Datei lesen | 0x0F 0xA2 |
| Protected Typed Logical Write | Daten in typisierte Datei schreiben | 0x0F 0xAA |
| Unprotected Read | Direkter Speicherzugriff (Lesen) | 0x01 |
| Unprotected Write | Direkter Speicherzugriff (Schreiben) | 0x08 |
| Physical Read | Physikalischer Speicherzugriff (Lesen) | 0x02 |
| Physical Write | Physikalischer Speicherzugriff (Schreiben) | 0x03 |

## Unterst?tzte Datentypen

- **Output (O:)** - Ausg?nge
- **Input (I:)** - Eing?nge
- **Status (S:)** - Statusw?rter
- **Bit (B3:)** - Bit-Dateien
- **Timer (T4:)** - Timer
- **Counter (C5:)** - Z?hler
- **Control (R6:)** - Steuerw?rter
- **Integer (N7:)** - Integer-Dateien
- **Float (F8:)** - Float-Dateien

## Architektur

Das Projekt ist in mehrere Module aufgeteilt:

```
df1-rust/
??? src/
?   ??? lib.rs           # ?ffentliche API und Re-Exports
?   ??? client.rs        # High-Level Client-Implementierung
?   ??? protocol.rs      # DF1-Protokoll-Logik (Full/Half-Duplex)
?   ??? frame.rs         # Frame-Strukturen und Serialisierung
?   ??? commands.rs      # DF1-Befehle
?   ??? checksum.rs      # BCC und CRC Berechnungen
?   ??? error.rs         # Fehlertypen
??? examples/            # Beispiele
??? Cargo.toml
??? README.md
```

## Fehlerbehandlung

Die Bibliothek verwendet einen robusten Fehlerbehandlungsmechanismus mit `thiserror`:

```rust
use df1_rust::Df1Error;

match client.read_int16(7, 0).await {
    Ok(value) => println!("Wert: {}", value),
    Err(Df1Error::Timeout) => println!("Timeout beim Lesen"),
    Err(Df1Error::InvalidChecksum { expected, received }) => {
        println!("Checksummen-Fehler: erwartet {:#04x}, erhalten {:#04x}", 
                 expected, received);
    }
    Err(Df1Error::ProtocolError { status }) => {
        println!("Protokollfehler: Status {:#04x}", status);
    }
    Err(e) => println!("Anderer Fehler: {}", e),
}
```

### Transiente Fehler

Einige Fehler werden als vor?bergehend betrachtet und f?hren automatisch zu Wiederholungsversuchen:
- Timeouts
- NAK-Empfang
- Buffer-Full-Fehler
- Node-Problem-Fehler

## Protokoll-Details

### Frame-Struktur

DF1-Frames haben folgende Struktur:

```
Full-Duplex Command:
DLE STX [DST] [SRC] [CMD] [DATA...] [TNS_LOW] [TNS_HIGH] DLE ETX [BCC/CRC]

Full-Duplex Reply:
DLE STX [DST] [SRC] [CMD|0x40] [STS] [DATA...] [TNS_LOW] [TNS_HIGH] DLE ETX [BCC/CRC]

ACK/NAK:
DLE ACK  oder  DLE NAK
```

### DLE-Stuffing

Wenn das DLE-Zeichen (0x10) in den Daten vorkommt, wird es verdoppelt:
- `0x10` ? `0x10 0x10`

Dies wird automatisch von der Bibliothek behandelt.

### Checksummen

**BCC (Block Check Character)**
- Einfaches XOR aller Bytes
- 1 Byte Checksumme
- Standard f?r die meisten Anwendungen

**CRC-16 (IBM SDLC)**
- 16-Bit CRC
- 2 Bytes Checksumme
- Bessere Fehlererkennung

## Logging

Die Bibliothek verwendet `tracing` f?r strukturiertes Logging:

```rust
use tracing_subscriber;

// Logging aktivieren
tracing_subscriber::fmt()
    .with_env_filter("df1_rust=debug")
    .init();

// Jetzt werden Debug-Meldungen ausgegeben
let mut client = Df1Client::new(config).await?;
```

## Tests

```bash
# Unit-Tests ausf?hren
cargo test

# Tests mit Logging
RUST_LOG=df1_rust=debug cargo test

# Docs testen
cargo test --doc
```

## Kompatibilit?t

Getestet mit:
- Allen-Bradley SLC 500 Serie
- Allen-Bradley MicroLogix Serie
- Allen-Bradley PLC-5 Serie

## Hardware-Anforderungen

- RS-232 oder RS-485 Serieller Port
- USB-zu-Serial-Adapter (z.B. FTDI, Prolific)
- DF1-kompatible PLC oder Simulator

## Plattformen

- Linux (getestet)
- Windows (sollte funktionieren mit COM-Ports)
- macOS (sollte funktionieren)

## Bekannte Einschr?nkungen

- Keine Master-Funktionalit?t (nur Client/Slave)
- Kein DH-485 oder Data Highway Plus Support
- Keine Block-Transfer-Befehle

## Beitr?ge

Beitr?ge sind willkommen! Bitte ?ffnen Sie einen Issue oder Pull Request auf GitHub.

## Lizenz

MIT License - siehe [LICENSE](LICENSE) Datei

## Referenzen

- [Allen-Bradley DF1 Protocol Manual](https://literature.rockwellautomation.com/idc/groups/literature/documents/rm/1770-rm516_-en-p.pdf)
- [Rockwell Automation Technical Documentation](https://www.rockwellautomation.com/)

## Autor

DF1 Rust Contributors

## Changelog

### Version 0.1.0 (2024)
- Erste Ver?ffentlichung
- Full-Duplex und Half-Duplex Support
- BCC und CRC Checksummen
- Alle grundlegenden DF1-Befehle
- Umfassende Dokumentation und Beispiele
