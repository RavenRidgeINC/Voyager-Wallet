//! Planets and QR codes as plain shapes, so the web app and Android draw the same thing.
mod planet;
mod qr;

pub use planet::{Planet, Shape, planet};
pub use qr::{Qr, qr};
