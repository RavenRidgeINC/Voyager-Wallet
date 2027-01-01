//! The browser app. Everything except `browser` is plain Rust that also compiles and is tested on Linux.
//!
//! `App` holds the state and answers events with `Effect`s. The pages are strings of HTML.
//! `browser` applies both to the document. It is the only part that sees the DOM, the network or storage.
pub mod activity;
pub mod app;
pub mod change;
pub mod holdings;
pub mod identity;
pub mod motion;
pub mod pages;
pub mod reason;
pub mod route;
pub mod sample;
pub mod sheets;
pub mod store;
pub mod text;

#[cfg(target_arch = "wasm32")]
mod browser;
