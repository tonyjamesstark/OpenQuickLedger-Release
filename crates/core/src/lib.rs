//! OpenQuickLedger's core: the model (the book), the controller (one `Session` per window) and the views (HTML per
//! page region). The Tauri shell and the dev server only carry requests and replies. docs/adr/0002-mvc-in-rust.md.

pub mod all;
pub mod bills;
pub mod controller;
pub mod format;
pub mod forms;
pub mod gate;
pub mod import;
pub mod list;
pub mod menu;
pub mod model;
#[cfg(test)]
mod monkey;
mod nav;
pub mod quicken;
pub mod reconcile;
pub mod register;
pub mod reports;
pub mod security;
#[cfg(test)]
mod testkit;
pub mod views;

pub use controller::*;
