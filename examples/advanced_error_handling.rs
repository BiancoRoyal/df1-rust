//! Fortgeschrittene Fehlerbehandlung
//!
//! Zeigt verschiedene Fehlerszenarien und wie man damit umgeht

use df1_rust::{Df1Client, Df1Config, Df1Error, TransmissionMode};
use std::error::Error;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_env_filter("df1_rust=debug")
        .init();

    let config = Df1Config {
        port: "/dev/ttyUSB0".to_string(),
        baud_rate: 19200,
        source_address: 0x00,
        destination_address: 0x01,
        mode: TransmissionMode::FullDuplex,
    };

    let mut client = Df1Client::new(config).await?;

    // Timeout konfigurieren
    client.set_timeout(Duration::from_secs(5));
    client.set_max_retries(3);

    println!("=== Fehlerbehandlung Demo ===\n");

    // Verschiedene Fehlertypen behandeln
    match client.read_int16(7, 0).await {
        Ok(value) => println!("? Erfolgreich gelesen: {}", value),
        Err(Df1Error::Timeout) => {
            eprintln!("? Timeout - PLC antwortet nicht");
            eprintln!("  L?sungsvorschlag: Verbindung pr?fen");
        }
        Err(Df1Error::InvalidChecksum { expected, received }) => {
            eprintln!("? Checksummen-Fehler");
            eprintln!("  Erwartet: {:#04x}", expected);
            eprintln!("  Erhalten: {:#04x}", received);
            eprintln!("  L?sungsvorschlag: Kabel pr?fen, CRC verwenden");
        }
        Err(Df1Error::ProtocolError { status }) => {
            eprintln!("? Protokollfehler: Status {:#04x}", status);
            match status {
                0x10 => eprintln!("  ? PLC-Buffer voll, sp?ter versuchen"),
                0x20 => eprintln!("  ? PLC-Problem, PLC-Status pr?fen"),
                0x30 => eprintln!("  ? Zielknoten fehlt"),
                0x40 => eprintln!("  ? Illegaler Befehl"),
                _ => eprintln!("  ? Unbekannter Status"),
            }
        }
        Err(Df1Error::Nak) => {
            eprintln!("? NAK empfangen - Frame wurde abgelehnt");
            eprintln!("  L?sungsvorschlag: Frame erneut senden");
        }
        Err(Df1Error::MaxRetriesExceeded) => {
            eprintln!("? Maximale Wiederholungsversuche erreicht");
            eprintln!("  L?sungsvorschlag: Verbindung neu aufbauen");
        }
        Err(e) => eprintln!("? Anderer Fehler: {}", e),
    }

    // Robuste Leseoperation mit Retry-Logik
    println!("\n=== Robuste Leseoperation ===");
    let mut attempts = 0;
    let max_retries = 3;
    let delay = Duration::from_millis(500);

    loop {
        attempts += 1;
        match client.read_int16(7, 0).await {
            Ok(value) => {
                if attempts > 1 {
                    println!("? Erfolgreich nach {} Versuchen: {}", attempts, value);
                } else {
                    println!("? Erfolgreich: {}", value);
                }
                break;
            }
            Err(e) if e.is_transient() && attempts < max_retries => {
                println!("  Versuch {} fehlgeschlagen: {}", attempts, e);
                println!("  Warte {:?} vor erneutem Versuch...", delay);
                tokio::time::sleep(delay).await;
            }
            Err(e) => {
                eprintln!("? Fehlgeschlagen nach {} Versuchen: {}", attempts, e);
                break;
            }
        }
    }

    Ok(())
}
