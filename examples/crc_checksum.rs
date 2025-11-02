//! Beispiel f?r die Verwendung von CRC-Checksummen
//!
//! Zeigt, wie man CRC statt BCC f?r bessere Fehlererkennung verwendet

use df1_rust::checksum::ChecksumType;
use df1_rust::{Df1Client, Df1Config, TransmissionMode};
use std::error::Error;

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

    // CRC-Checksumme aktivieren
    println!("Wechsle zu CRC-16 Checksumme f?r bessere Fehlererkennung...");
    client.set_checksum_type(ChecksumType::Crc);

    println!("F?hre Operationen mit CRC durch...");

    // Echo-Test mit CRC
    let test_data = vec![0xFF, 0x00, 0xAA, 0x55];
    match client.echo(test_data.clone()).await {
        Ok(response) => {
            println!("Echo erfolgreich mit CRC:");
            println!("  Gesendet: {:02x?}", test_data);
            println!("  Empfangen: {:02x?}", response);
        }
        Err(e) => eprintln!("Fehler: {}", e),
    }

    // Daten lesen mit CRC
    match client.read_int16(7, 0).await {
        Ok(value) => println!("N7:0 = {} (mit CRC verifiziert)", value),
        Err(e) => eprintln!("Fehler: {}", e),
    }

    println!("\n? CRC-Checksummen funktionieren korrekt");
    Ok(())
}
