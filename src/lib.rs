//! DF1 Protocol Implementation
//!
//! Eine vollst?ndige, moderne Rust-Implementierung des Allen-Bradley DF1-Protokolls
//! f?r die Kommunikation mit PLCs ?ber serielle Schnittstellen.
//!
//! # Beispiel
//!
//! ```no_run
//! use df1::{Df1Client, Df1Config, Df1Operations};
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let config = Df1Config::new(0x00, 0x01);
//! let mut client = Df1Client::new("/dev/ttyUSB0", config).await?;
//!
//! // Lese einen Integer-Wert
//! let value = client.read_integer(7, 0).await?;
//! println!("Gelesener Wert: {}", value);
//!
//! // Schreibe einen Integer-Wert
//! client.write_integer(7, 0, 42).await?;
//!
//! // Lese einen Bit-Wert
//! let bit = client.read_bit(0, 0, 0).await?;
//! println!("Bit-Wert: {}", bit);
//!
//! # Ok(())
//! # }
//! ```

pub mod command;
pub mod error;
pub mod frame;
pub mod client;

pub use command::{
    Address, Command, FileType, ReadRequest, ReadResponse, Status, WriteRequest, WriteResponse,
};
pub use error::{Df1Error, Result};
pub use frame::{Df1Frame, FrameType};
pub use client::{Df1Client, Df1Config, Df1Operations};
