//! # DF1 Protocol Implementation in Rust
//!
//! Eine vollst?ndige, moderne Rust-Implementierung des Allen-Bradley DF1-Protokolls.
//!
//! Das DF1-Protokoll ist ein serielles Kommunikationsprotokoll f?r Allen-Bradley PLCs.
//! Diese Bibliothek unterst?tzt:
//! - Full-Duplex und Half-Duplex Modi
//! - BCC und CRC Checksummen
//! - Alle Standard-DF1-Befehle (Read, Write, Echo, etc.)
//! - Asynchrone Kommunikation mit tokio
//!
//! ## Beispiel
//!
//! ```no_run
//! use df1_rust::{Df1Client, Df1Config, TransmissionMode};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = Df1Config {
//!         port: "/dev/ttyUSB0".to_string(),
//!         baud_rate: 19200,
//!         source_address: 0x00,
//!         destination_address: 0x01,
//!         mode: TransmissionMode::FullDuplex,
//!     };
//!     
//!     let mut client = Df1Client::new(config).await?;
//!     let data = client.read_data(0x00, 0x0000, 10).await?;
//!     println!("Gelesene Daten: {:?}", data);
//!     Ok(())
//! }
//! ```

pub mod checksum;
pub mod client;
pub mod commands;
pub mod error;
pub mod frame;
pub mod protocol;

pub use client::{Df1Client, Df1Config};
pub use commands::{Command, CommandCode};
pub use error::{Df1Error, Result};
pub use frame::{Frame, FrameType};
pub use protocol::TransmissionMode;

/// DF1 Protokoll-Konstanten
pub mod constants {
    // Control Characters
    pub const DLE: u8 = 0x10; // Data Link Escape
    pub const STX: u8 = 0x02; // Start of Text
    pub const ETX: u8 = 0x03; // End of Text
    pub const SOH: u8 = 0x01; // Start of Header
    pub const EOT: u8 = 0x04; // End of Transmission
    pub const ENQ: u8 = 0x05; // Enquiry
    pub const ACK: u8 = 0x06; // Acknowledge
    pub const NAK: u8 = 0x15; // Negative Acknowledge

    // Status Codes
    pub const STS_SUCCESS: u8 = 0x00;
    pub const STS_DST_NODE_OUT_OF_BUFFER: u8 = 0x10;
    pub const STS_DST_NODE_PROBLEM: u8 = 0x20;
    pub const STS_DST_NODE_MISSING: u8 = 0x30;
    pub const STS_ILLEGAL_CMD: u8 = 0x40;
    pub const STS_HOST_PROBLEM: u8 = 0x50;
    pub const STS_REMOTE_NODE_MISSING: u8 = 0x60;
    pub const STS_DUPLICATE_TOKEN: u8 = 0x80;

    // File Types
    pub const FILE_TYPE_OUTPUT: u8 = 0x00;
    pub const FILE_TYPE_INPUT: u8 = 0x01;
    pub const FILE_TYPE_STATUS: u8 = 0x02;
    pub const FILE_TYPE_BIT: u8 = 0x03;
    pub const FILE_TYPE_TIMER: u8 = 0x04;
    pub const FILE_TYPE_COUNTER: u8 = 0x05;
    pub const FILE_TYPE_CONTROL: u8 = 0x06;
    pub const FILE_TYPE_INTEGER: u8 = 0x07;
    pub const FILE_TYPE_FLOAT: u8 = 0x08;

    // Timeout-Werte (in Millisekunden)
    pub const DEFAULT_TIMEOUT_MS: u64 = 5000;
    pub const ACK_TIMEOUT_MS: u64 = 1000;
    pub const RETRY_COUNT: usize = 3;
}
