//! Beispiel f?r Half-Duplex-Modus
//!
//! Zeigt die Verwendung des DF1-Protokolls im Half-Duplex-Modus

use df1_rust::{Df1Client, Df1Config, TransmissionMode};
use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // Logging aktivieren
    tracing_subscriber::fmt()
        .with_env_filter("df1_rust=debug")
        .init();

    // Konfiguration f?r Half-Duplex
    let config = Df1Config {
        port: "/dev/ttyUSB0".to_string(),
        baud_rate: 9600, // Half-Duplex verwendet oft niedrigere Baudrate
        source_address: 0x00,
        destination_address: 0x01,
        mode: TransmissionMode::HalfDuplex, // Half-Duplex aktivieren
    };

    println!("Verbinde mit PLC im Half-Duplex-Modus...");
    let mut client = Df1Client::new(config).await?;
    println!("Verbindung hergestellt!");

    // Im Half-Duplex-Modus sendet der Master ENQ, wartet auf ACK,
    // sendet dann den Befehl und gibt mit EOT das Token wieder frei.
    // Dies wird automatisch von der Bibliothek behandelt.

    println!("\n=== Daten lesen im Half-Duplex-Modus ===");
    match client.read_int16(7, 0).await {
        Ok(value) => println!("N7:0 = {}", value),
        Err(e) => eprintln!("Fehler: {}", e),
    }

    println!("\n=== Daten schreiben im Half-Duplex-Modus ===");
    match client.write_int16(7, 1, 5678).await {
        Ok(_) => println!("N7:1 auf 5678 gesetzt"),
        Err(e) => eprintln!("Fehler: {}", e),
    }

    Ok(())
}
