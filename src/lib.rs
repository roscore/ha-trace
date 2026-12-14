#![forbid(unsafe_code)]
//! ha-trace: explain *why* a Home Assistant entity changed, using only files the user exported.
//!
//! Everything except `ui` is plain, host-testable Rust. The browser layer lives in `ui`
//! and only exists when compiled for `wasm32`.

pub mod time;
pub mod types;
pub mod yamlio;

#[cfg(target_arch = "wasm32")]
pub mod ui;

pub mod automation;
pub mod detect;
pub mod logbook;
pub mod report;
pub mod samples;
#[cfg(test)]
mod tests;
pub mod timeline;
pub mod trace;
