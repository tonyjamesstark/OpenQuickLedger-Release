#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

// ponytail: one JSON document until the SQLite store (data-store ticket 01) replaces it.
fn book_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("book.json"))
}

#[tauri::command]
fn load_book(app: AppHandle) -> Result<Option<String>, String> {
    match fs::read_to_string(book_path(&app)?) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Writes a temporary file, flushes it to disk, keeps the previous book as book.json.bak, then renames the new one
/// into place, so a crash leaves either the old book or the new one, never half of one.
#[tauri::command]
fn save_book(app: AppHandle, json: String) -> Result<(), String> {
    let path = book_path(&app)?;
    let tmp = path.with_extension("json.tmp");
    let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(json.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
    if path.exists() {
        fs::copy(&path, path.with_extension("json.bak")).map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Writes the recovery key to the Desktop under a name not already taken, and returns that name.
#[tauri::command]
fn save_key_file(app: AppHandle, text: String) -> Result<String, String> {
    let paths = app.path();
    let dir = paths.desktop_dir().or_else(|_| paths.home_dir().map(|h| h.join("Desktop"))).map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = (1..)
        .map(|n| match n {
            1 => "OpenQuickLedger recovery key.txt".to_string(),
            n => format!("OpenQuickLedger recovery key {n}.txt"),
        })
        .find(|name| !dir.join(name).exists())
        .expect("an unused name");
    fs::write(dir.join(&name), text).map_err(|e| e.to_string())?;
    Ok(name)
}

fn main() {
    tauri::Builder::default()
        .menu(menu::build)
        .on_menu_event(|app, event| {
            let _ = app.emit("menu", event.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![load_book, save_book, save_key_file])
        .run(tauri::generate_context!())
        .expect("OpenQuickLedger could not start");
}
