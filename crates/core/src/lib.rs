//! OpenQuickLedger's core: the model (the book), the controller (one `Session` per window) and the views (HTML per
//! page region). The Tauri shell and the dev server only carry requests and replies. docs/adr/0002-mvc-in-rust.md.

pub mod all;
pub mod bills;
pub mod controller;
pub mod format;
pub mod forms;
pub mod gate;
pub mod import;
pub mod menu;
pub mod model;
pub mod quicken;
#[cfg(test)]
mod monkey;
pub mod reconcile;
pub mod reports;
pub mod register;
pub mod security;
pub mod views;

pub use controller::*;
