//! Grundlegendes Verwendungsbeispiel f?r df1-rust
//!
//! Dieses Beispiel zeigt, wie man:
//! - Eine Verbindung zur PLC herstellt
//! - Daten liest und schreibt
//! - Mit Fehlern umgeht

use df1_rust::{Df1Client, Df1Config, TransmissionMode};
use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // Logging aktivieren
    tracing_subscriber::fmt()
        .with_env_filter("df1_rust=debug")
        .init();

    // Konfiguration erstellen
    let config = Df1Config {
        port: "/dev/ttyUSB0".to_string(),
        baud_rate: 19200,
        source_address: 0x00,
        destination_address: 0x01,
        mode: TransmissionMode::FullDuplex,
    };

    println!("Verbinde mit PLC auf {}...", config.port);

    // Client erstellen
    let mut client = Df1Client::new(config).await?;

    println!("Verbindung hergestellt!");

    // Echo-Test
    println!("\n=== Echo-Test ===");
    let test_data = vec![1, 2, 3, 4, 5];
    let response = client.echo(test_data.clone()).await?;
    println!("Gesendet: {:?}", test_data);
    println!("Empfangen: {:?}", response);
    assert_eq!(test_data, response, "Echo-Test fehlgeschlagen!");
    println!("? Echo-Test erfolgreich");

    // Integer-Wert lesen
    println!("\n=== Integer-Wert lesen ===");
    match client.read_int16(7, 0).await {
        Ok(value) => println!("N7:0 = {}", value),
        Err(e) => println!("Fehler beim Lesen: {}", e),
    }

    // Integer-Wert schreiben
    println!("\n=== Integer-Wert schreiben ===");
    let new_value = 1234;
    match client.write_int16(7, 0, new_value).await {
        Ok(_) => {
            println!("N7:0 auf {} gesetzt", new_value);
            // Verifizieren durch Zur?cklesen
            if let Ok(read_back) = client.read_int16(7, 0).await {
                println!("Zur?ckgelesen: {}", read_back);
                assert_eq!(read_back, new_value, "Wert stimmt nicht ?berein!");
                println!("? Schreiben erfolgreich verifiziert");
            }
        }
        Err(e) => println!("Fehler beim Schreiben: {}", e),
    }

    // Array von Werten lesen
    println!("\n=== Array lesen ===");
    match client.read_int16_array(7, 0, 10).await {
        Ok(values) => {
            println!("N7:0-9:");
            for (i, value) in values.iter().enumerate() {
                println!("  N7:{} = {}", i, value);
            }
        }
        Err(e) => println!("Fehler beim Lesen des Arrays: {}", e),
    }

    // Bit lesen
    println!("\n=== Bit-Zugriff ===");
    match client.read_bit(3, 0, 5).await {
        Ok(bit_value) => println!("B3:0/5 = {}", bit_value),
        Err(e) => println!("Fehler beim Bit-Lesen: {}", e),
    }

    // Bit setzen und l?schen
    println!("Setze B3:0/5...");
    if let Err(e) = client.write_bit(3, 0, 5, true).await {
        println!("Fehler beim Bit-Setzen: {}", e);
    } else {
        println!("? Bit gesetzt");
    }

    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;

    println!("L?sche B3:0/5...");
    if let Err(e) = client.write_bit(3, 0, 5, false).await {
        println!("Fehler beim Bit-L?schen: {}", e);
    } else {
        println!("? Bit gel?scht");
    }

    println!("\n=== Fertig ===");
    Ok(())
}
