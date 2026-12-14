//! The menu bar, with Quicken 2017's menu names. Custom items are sent to the page as a "menu" event carrying the
//! item id; ui/driver.js sends it to the controller, and crates/core/src/menu.rs runs the matching action. Its `KEYS`
//! table repeats the keys set here, for a browser page (ui/checks/setup-walkthrough.js checks that the two agree). Cut, Copy, Paste and Select All are the system's own.

use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

fn item<R: Runtime>(app: &AppHandle<R>, id: &str, text: &str, keys: Option<&str>) -> tauri::Result<MenuItem<R>> {
    MenuItem::with_id(app, id, text, true, keys)
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let plain = |id: &str, text: &str| item(app, id, text, None);
    let keyed = |id: &str, text: &str, keys: &str| item(app, id, text, Some(keys));

    let app_menu = SubmenuBuilder::new(app, "OpenQuickLedger")
        .about(Some(AboutMetadata {
            name: Some("OpenQuickLedger".into()),
            version: Some(env!("CARGO_PKG_VERSION").into()),
            comments: Some("Opens your Quicken 2017 for Mac files".into()),
            license: Some("GPL-3.0-or-later".into()),
            ..Default::default()
        }))
        .separator()
        .item(&keyed("settings", "Preferences…", "CmdOrCtrl+,")?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;

    let file = SubmenuBuilder::new(app, "File")
        .item(&plain("new-account", "New Account…")?)
        .separator()
        .item(&plain("import", "Import Bank File…")?)
        .item(&plain("import-quicken", "Import Quicken 2017 File…")?)
        .separator()
        .item(&keyed("print", "Print Report…", "CmdOrCtrl+P")?)
        .separator()
        .close_window()
        .build()?;

    let edit = SubmenuBuilder::new(app, "Edit")
        .item(&keyed("undo", "Undo", "CmdOrCtrl+Z")?)
        .item(&keyed("redo", "Redo", "Shift+CmdOrCtrl+Z")?)
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&keyed("find", "Find in Register", "CmdOrCtrl+F")?)
        .build()?;

    let view = SubmenuBuilder::new(app, "View")
        .item(&plain("view-all", "All Transactions")?)
        .item(&plain("view-bills", "Bills")?)
        .item(&plain("view-reports", "Reports")?)
        .separator()
        .item(&keyed("details", "Show or Hide Details", "Shift+CmdOrCtrl+I")?)
        .separator()
        .item(&plain("look-drawer", "Look: File Drawer")?)
        .item(&plain("look-checkbook", "Look: Checkbook")?)
        .separator()
        .fullscreen()
        .build()?;

    // Delete has no key here: a bare Delete key in the menu would take it from text fields. The register handles it.
    let transactions = SubmenuBuilder::new(app, "Transactions")
        .item(&keyed("txn-new", "New Transaction", "CmdOrCtrl+N")?)
        .item(&keyed("txn-edit", "Edit Transaction", "CmdOrCtrl+E")?)
        .item(&keyed("txn-duplicate", "Duplicate Transaction", "CmdOrCtrl+D")?)
        .item(&plain("txn-delete", "Delete Transaction")?)
        .separator()
        .item(&keyed("txn-split", "Show Splits…", "Alt+CmdOrCtrl+S")?)
        .item(&keyed("split-add", "Add Split Line", "Shift+CmdOrCtrl+N")?)
        .item(&keyed("txn-schedule", "New Scheduled Transaction…", "Alt+CmdOrCtrl+N")?)
        .separator()
        .item(&plain("show-unreviewed", "Show Not Reviewed")?)
        .item(&plain("mark-reviewed", "Mark All as Reviewed")?)
        .build()?;

    let accounts = SubmenuBuilder::new(app, "Accounts")
        .item(&plain("new-account", "New Account…")?)
        .item(&keyed("reconcile", "Reconcile Account…", "CmdOrCtrl+L")?)
        .separator()
        .item(&plain("toggle-hidden", "Show or Hide Hidden Accounts")?)
        .build()?;

    let bills = SubmenuBuilder::new(app, "Bills")
        .item(&plain("view-bills", "Show Bills")?)
        .item(&keyed("bill-paid", "Mark as Paid…", "CmdOrCtrl+R")?)
        .item(&plain("bill-new", "New Reminder…")?)
        .build()?;

    let reports = SubmenuBuilder::new(app, "Reports")
        .item(&plain("view-reports", "All Reports")?)
        .separator()
        .item(&plain("rep-cat", "Category Summary")?)
        .item(&plain("rep-payee", "Payee Summary")?)
        .item(&plain("rep-incexp", "Income vs. Expense")?)
        .item(&plain("rep-worth", "Net Worth Over Time")?)
        .item(&plain("rep-txns", "Transaction Detail")?)
        .build()?;

    let window: Submenu<R> = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .separator()
        .item(&PredefinedMenuItem::close_window(app, None)?)
        .build()?;
    #[cfg(target_os = "macos")]
    window.set_as_windows_menu_for_nsapp()?;

    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &transactions, &accounts, &bills, &reports, &window])
}

/// Greys out the items in `off` and turns every other item with an id back on, in every submenu.
pub fn set_off<R: Runtime>(app: &AppHandle<R>, off: &[String]) {
    let Some(bar) = app.menu() else { return };
    for top in bar.items().unwrap_or_default() {
        let Some(sub) = top.as_submenu() else { continue };
        for it in sub.items().unwrap_or_default() {
            if let Some(mi) = it.as_menuitem() {
                let _ = mi.set_enabled(!off.iter().any(|id| mi.id() == id.as_str()));
            }
        }
    }
}

/// Each menu-bar item with an id and whether it is on, for the end-to-end checks (WebDriver can't see the menu bar).
pub fn states<R: Runtime>(app: &AppHandle<R>) -> Vec<(String, bool)> {
    let Some(bar) = app.menu() else { return vec![] };
    bar.items().unwrap_or_default().iter().filter_map(|top| top.as_submenu().cloned())
        .flat_map(|sub| sub.items().unwrap_or_default())
        .filter_map(|it| it.as_menuitem().map(|mi| (mi.id().as_ref().to_string(), mi.is_enabled().unwrap_or(false))))
        .collect()
}
