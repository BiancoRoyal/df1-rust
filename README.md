# df1-rust

Eine moderne, reine Rust-Implementierung des Allen-Bradley-DF1-Protokolls. Das Crate bildet den kompletten Nachrichtenfluss inklusive DLE-Stuffing, CRC-16, ACK/NAK-Handshake, TNS-Verwaltung sowie zahlreicher Standardkommandos (Typed Logical Read/Write, Mask Write, geschuetzte Kommandos, Link-/I/O-Status u. v. m.) ab.

## Highlights

- aktueller Rust-Toolchain (stable 1.91.0) inklusive `rustfmt` und `clippy`
- Transport-abstrakter `Df1Client` (beliebige `Read`/`Write`-Streams oder eigene Transportschicht)
- vollstaendige DF1-Rahmenbehandlung (DLE-Stuffing, CRC, Stations- und TNS-Pruefung)
- Komfort-APIs fuer Integer-, Float- und Bit-Zugriffe sowie passwortgeschuetzte Befehle
- umfangreiche Tests (CRC, Framing, End-to-End mit Mock-Transport)

## Installation

```toml
[dependencies]
df1 = { path = "../df1" } # oder via Git einbinden
log = "0.4"
```

> Hinweis: Das Crate nutzt das `log`-Oekosystem fuer optionale Debug-Ausgaben. Binden Sie nach Bedarf z. B. `env_logger` ein.

## Schnellstart

```rust
use std::time::Duration;

use df1::{Address, Df1Client, FileType};

fn main() -> Result<(), df1::Df1Error> {
    let port = serialport::new("/dev/ttyUSB0", 19_200)
        .timeout(Duration::from_millis(100))
        .open()?;

    let mut client = Df1Client::builder(port)
        .source(0x01)
        .destination(0x64)
        .retries(3)
        .build();

    // Integer lesen
    let addr = Address::new(FileType::Integer, 7, 0);
    let ints = client.read_words(addr, 4)?;

    // Float schreiben
    let float_addr = Address::new(FileType::Floating, 8, 0);
    client.write_floats(float_addr, &[1.0, 2.5])?;

    println!("{:?}", ints);
    Ok(())
}
```

## API-Ueberblick

- `Df1Client::read_words`, `write_words`: 16-Bit-Registerzugriffe
- `Df1Client::read_floats`, `write_floats`: 32-Bit-Gleitkommawerte
- `Df1Client::read_bits`, `write_bits`, `mask_write`: Bit-orientierte Operationen
- `Df1Client::protected_*`: Passwortgeschuetzte Typed-Logical-Befehle
- `Df1Client::read_link_status`, `read_io_status`, `change_mode`, `clear_faults`
- `Df1Client::read_typed_bytes`, `write_typed_bytes`: Zugriff auf rohe Nutzdaten
- `Command`, `Frame`, `Transport`: Low-Level-API fuer Spezialfaelle

Der integrierte Mock-Transport (siehe `client::tests::end_to_end_read_words`) demonstriert, wie sich DF1-Kommunikation ohne echte Hardware testen laesst.

## Tests

```
cargo test
```

## Lizenz

Dual lizenziert unter MIT und Apache-2.0.
