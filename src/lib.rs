//! # df1
//!
//! Eine moderne, reine Rust-Implementierung des DF1-Protokolls f?r Allen-Bradley-Steuerungen.
//!
//! Das Crate bietet eine flexible `Df1Client`-Implementierung, mit der sich typische DF1-Kommandos
//! wie `Typed Logical Read` und `Typed Logical Write` ausf?hren lassen. Das Protokoll-Handling
//! (Framing, CRC, DLE-Stuffing, ACK-/NAK-Sequenzen) erfolgt vollst?ndig im Hintergrund.

mod client;
mod command;
mod crc;
mod error;
mod frame;
mod transport;
mod types;

pub use crate::client::{Df1Client, Df1ClientBuilder};
pub use crate::command::{Command, CommandCode};
pub use crate::error::Df1Error;
pub use crate::frame::Frame;
pub use crate::transport::Transport;
pub use crate::types::{Address, FileType, PlcMode};
