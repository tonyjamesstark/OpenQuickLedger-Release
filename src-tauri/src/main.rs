#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;

use std::fs;
use std::sync::Mutex;

use oql_core::{Reply, Request, Session};
use oql_store::{keychain, SqlStore};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// Every user action in the page comes here (ui/driver.js); the reply says what the page must change.
#[tauri::command]
fn dispatch(app: AppHandle, session: State<Mutex<Session>>, request: Request) -> Reply {
    let reply = session.lock().unwrap_or_else(|e| e.into_inner()).dispatch(request);
    if let Some(off) = &reply.menu_off {
        menu::set_off(&app, off);
    }
    reply
}

/// Asks where to save the recovery key with the system Save dialog and writes it there. Returns the file's name and
/// its folder's name, or None if the person cancelled.
#[tauri::command]
async fn save_key_file(app: AppHandle, text: String) -> Result<Option<(String, String)>, String> {
    let Some(chosen) = app
        .dialog()
        .file()
        .set_title("Save your recovery key")
        .set_file_name("OpenQuickLedger recovery key.txt")
        .add_filter("Text", &["txt"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())?;
    let name = |p: Option<&std::ffi::OsStr>| p.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Some((name(path.file_name()), name(path.parent().and_then(|d| d.file_name())))))
}

/// Asks for the Quicken 2017 file with the system Open dialog and returns its path, or None if the person cancelled.
/// A `.quicken2017` file is a bundle: the Mac's Open dialog lets it be picked as one file. The e2e run sets
/// OQL_E2E_QUICKEN to answer without the dialog, which WebDriver can't reach.
#[tauri::command]
async fn pick_quicken(app: AppHandle) -> Result<Option<String>, String> {
    if let Ok(path) = std::env::var("OQL_E2E_QUICKEN") {
        return Ok(Some(path));
    }
    let Some(chosen) = app
        .dialog()
        .file()
        .set_title("Choose your Quicken 2017 file")
        .add_filter("Quicken 2017 file", &["quicken2017", "quicken"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    Ok(Some(chosen.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned()))
}

#[tauri::command]
fn print_page(window: tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return window.with_webview(mac_print).map_err(|e| e.to_string());
    #[cfg(not(target_os = "macos"))]
    window.print().map_err(|e| e.to_string())
}

/// wry's own macOS print (0.58) never sizes the print operation's view, and then the print sheet doesn't show.
/// The same steps, with the view sized to the web view as in Apple's WKWebView printing sample.
#[cfg(target_os = "macos")]
fn mac_print(webview: tauri::webview::PlatformWebview) {
    use objc2_app_kit::NSPrintInfo;
    use objc2_web_kit::WKWebView;
    unsafe {
        let view: &WKWebView = &*webview.inner().cast();
        let Some(window) = view.window() else { return };
        let op = view.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
        if let Some(v) = op.view() {
            v.setFrame(view.bounds());
        }
        op.setShowsPrintPanel(true);
        op.setShowsProgressPanel(true);
        op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&window, None, None, std::ptr::null_mut());
    }
}

#[tauri::command]
fn menu_states(app: AppHandle) -> Vec<(String, bool)> {
    menu::states(&app)
}

/// Shows a right-click menu at the pointer. `items` are (id, text) pairs from the controller (crates/core/src/menu.rs `context`); an empty id
/// is a separator. A chosen item reaches the page as a "menu" event, like a menu-bar item.
#[tauri::command]
fn context_menu(window: tauri::Window, items: Vec<(String, String)>) -> Result<(), String> {
    let app = window.app_handle();
    let menu = tauri::menu::Menu::new(app).map_err(|e| e.to_string())?;
    for (id, text) in items {
        let r = if id.is_empty() {
            menu.append(&tauri::menu::PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?)
        } else {
            menu.append(&tauri::menu::MenuItem::with_id(app, id, text, true, None::<&str>).map_err(|e| e.to_string())?)
        };
        r.map_err(|e| e.to_string())?;
    }
    window.popup_menu(&menu).map_err(|e| e.to_string())
}

fn main() {
    // tauri-driver kills the app, so a coverage build (tools/coverage.sh) writes its counts as it goes.
    #[cfg(coverage)]
    std::thread::spawn(|| loop {
        extern "C" {
            fn __llvm_profile_write_file() -> i32;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        unsafe { __llvm_profile_write_file() };
    });
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // The book lives in the app's data folder: book.db, book.keys and backups/ (crates/store).
            let dir = app.path().app_data_dir()?;
            qmac_reader::sweep();
            app.manage(Mutex::new(Session::new(Box::new(SqlStore::new(&dir, keychain::platform(&dir))))));
            Ok(())
        })
        .menu(menu::build)
        .on_menu_event(|app, event| {
            let _ = app.emit("menu", event.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![dispatch, save_key_file, pick_quicken, print_page, context_menu, menu_states])
        .run(tauri::generate_context!())
        .expect("OpenQuickLedger could not start");
}
