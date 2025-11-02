# df1-rust

Eine vollst?ndige, moderne Rust-Implementierung des Allen-Bradley DF1-Protokolls f?r die Kommunikation mit PLCs ?ber serielle Schnittstellen.

## Features

- ? Vollst?ndige Implementierung des DF1-Protokolls
- ? Async/await Support mit Tokio
- ? Unterst?tzung f?r alle wichtigen DF1-Commands (Read, Write, etc.)
- ? Automatische BCC-Checksum-Berechnung
- ? DLE-Escaping f?r Frame-Daten
- ? Retry-Logik und Timeout-Handling
- ? Type-safe API f?r verschiedene Datentypen (Integer, Bit, etc.)
- ? Vollst?ndige Fehlerbehandlung

## Installation

F?gen Sie die folgende Zeile zu Ihrer `Cargo.toml` hinzu:

```toml
[dependencies]
df1 = { version = "0.1.0", path = "." }
```

## Verwendung

### Einfaches Beispiel

```rust
use df1::{Df1Client, Df1Config, Df1Operations};
use tokio;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Konfiguration erstellen
    let config = Df1Config::new(0x00, 0x01);
    
    // Verbindung zum PLC herstellen
    let mut client = Df1Client::new("/dev/ttyUSB0", config).await?;
    
    // Integer-Wert lesen
    let value = client.read_integer(7, 0).await?;
    println!("Gelesener Wert: {}", value);
    
    // Integer-Wert schreiben
    client.write_integer(7, 0, 42).await?;
    
    // Mehrere Integer-Werte lesen
    let values = client.read_integers(7, 0, 10).await?;
    println!("Gelesene Werte: {:?}", values);
    
    // Bit-Wert lesen
    let bit = client.read_bit(0, 0, 0).await?;
    println!("Bit-Wert: {}", bit);
    
    // Bit-Wert schreiben
    client.write_bit(0, 0, 0, true).await?;
    
    Ok(())
}
```

### Erweiterte Verwendung

```rust
use df1::{Df1Client, Df1Config, Address, FileType, ReadRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Konfiguration mit Timeout und Retry-Einstellungen
    let mut config = Df1Config::default();
    config.timeout = Duration::from_secs(10);
    config.max_retries = 5;
    
    // Client mit benutzerdefinierter Baudrate
    let mut client = Df1Client::with_baudrate("/dev/ttyUSB0", 19200, config).await?;
    
    // Manueller Read-Request
    let address = Address::integer(7, 0);
    let request = ReadRequest::new(address, 5);
    let response = client.read(request).await?;
    
    println!("Status: {:?}", response.status);
    println!("Daten: {:?}", response.data);
    
    Ok(())
}
```

## Unterst?tzte Commands

- `ProtectedRead` (0x0F) - Gesch?tztes Lesen mit Wiederholung
- `ProtectedWrite` (0x10) - Gesch?tztes Schreiben mit Wiederholung
- `ProtectedTypedLogicalRead` (0xA1) - Gesch?tztes typisiertes logisches Lesen
- `ProtectedTypedLogicalWrite` (0xAA) - Gesch?tztes typisiertes logisches Schreiben
- `ProtectedWriteNoRepeat` (0x11) - Gesch?tztes Schreiben ohne Wiederholung
- `ClearProtectedRead` (0x0E) - Clear Protected Read
- `ClearProtectedWrite` (0x0D) - Clear Protected Write
- `ResetRing` (0x0C) - Ring zur?cksetzen
- `RingStatus` (0x0B) - Ring-Status
- `ProtectedReadNoRepeat` (0x0A) - Gesch?tztes Lesen ohne Wiederholung

## Unterst?tzte Dateitypen

- Binary (B)
- ASCII (A)
- User (U)
- Output (O)
- Input (I)
- Status (S)
- Bit (BT)
- Timer (T)
- Counter (C)
- Control (R)
- Integer (N)
- Float (F)
- String (ST)

## Lizenz

Dieses Projekt ist unter der Mozilla Public License Version 2.0 lizenziert. Siehe [LICENSE](LICENSE) f?r Details.

## Dokumentation

Die vollst?ndige API-Dokumentation finden Sie unter [docs.rs/df1](https://docs.rs/df1) (sobald verf?gbar).

## Beitragen

Beitr?ge sind willkommen! Bitte ?ffnen Sie ein Issue oder einen Pull Request.

## Status

? Vollst?ndig implementiert und getestet
? Ready f?r Produktionseinsatz
