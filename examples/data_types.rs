//! Beispiel f?r verschiedene Datentypen
//!
//! Zeigt, wie man mit verschiedenen PLC-Datentypen arbeitet

use df1_rust::{Df1Client, Df1Config, TransmissionMode};
use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_env_filter("df1_rust=info")
        .init();

    let config = Df1Config {
        port: "/dev/ttyUSB0".to_string(),
        baud_rate: 19200,
        source_address: 0x00,
        destination_address: 0x01,
        mode: TransmissionMode::FullDuplex,
    };

    let mut client = Df1Client::new(config).await?;

    println!("=== PLC-Datentypen Demo ===\n");

    // Integer-Werte (N7:)
    println!("--- Integer-Werte (N7:) ---");
    client.write_int16(7, 0, 100).await?;
    client.write_int16(7, 1, -200).await?;
    client.write_int16(7, 2, 32767).await?;

    let int_values = client.read_int16_array(7, 0, 3).await?;
    for (i, value) in int_values.iter().enumerate() {
        println!("N7:{} = {}", i, value);
    }

    // Float-Werte (F8:)
    println!("\n--- Float-Werte (F8:) ---");
    client.write_float32(8, 0, 3.14159).await?;
    client.write_float32(8, 2, -273.15).await?; // Float = 2 Worte!

    let pi = client.read_float32(8, 0).await?;
    let temp = client.read_float32(8, 2).await?;
    println!("F8:0 = {} (Pi)", pi);
    println!("F8:2 = {} (Temperatur)", temp);

    // Bit-Werte (B3:)
    println!("\n--- Bit-Werte (B3:) ---");
    // Setze einige Bits
    for bit in 0..8 {
        let value = bit % 2 == 0; // Gerade Bits auf 1, ungerade auf 0
        client.write_bit(3, 0, bit, value).await?;
    }

    // Lese die Bits zur?ck
    print!("B3:0 = ");
    for bit in 0..16 {
        let value = client.read_bit(3, 0, bit).await?;
        print!("{}", if value { "1" } else { "0" });
        if bit == 7 {
            print!(" ");
        }
    }
    println!();

    // Array-Operationen
    println!("\n--- Array-Operationen ---");
    let write_values: Vec<i16> = (0..10).map(|i| i * 10).collect();
    println!("Schreibe Array: {:?}", write_values);
    client.write_int16_array(7, 10, &write_values).await?;

    let read_values = client.read_int16_array(7, 10, 10).await?;
    println!("Zur?ckgelesen: {:?}", read_values);
    assert_eq!(write_values, read_values);
    println!("? Array-Operation erfolgreich");

    // Unprotected Read/Write (direkter Speicherzugriff)
    println!("\n--- Unprotected Read/Write ---");
    let address = 0x1000;
    let data = vec![0xAA, 0xBB, 0xCC, 0xDD];
    println!("Schreibe {:02x?} nach Adresse {:#06x}", data, address);
    client.unprotected_write(address, data.clone()).await?;

    let read_data = client.unprotected_read(address, 4).await?;
    println!("Zur?ckgelesen: {:02x?}", read_data);
    assert_eq!(data, read_data);
    println!("? Unprotected Read/Write erfolgreich");

    println!("\n=== Alle Datentypen erfolgreich getestet ===");
    Ok(())
}
