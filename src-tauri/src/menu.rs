//! The menu bar, built from the core's catalogue (`oql_core::menu::BAR`). Custom items are sent to the page as a
//! "menu" event carrying the item id; ui/driver.js sends it to the controller, which runs the matching action. Cut,
//! Copy, Paste and Select All are the system's own.

use oql_core::menu::{Entry, Sys, BAR};
use tauri::menu::{AboutMetadata, Menu, MenuItem, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let mut menus: Vec<Submenu<R>> = vec![];
    for (title, entries) in BAR {
        let mut b = SubmenuBuilder::new(app, *title);
        for e in *entries {
            b = match (e.item(), e) {
                (Some((id, words, keys)), _) => b.item(&MenuItem::with_id(app, id.id(), words, true, keys)?),
                (None, Entry::System(item)) => system(b, *item),
                (None, _) => b.separator(),
            };
        }
        let m = b.build()?;
        #[cfg(target_os = "macos")]
        if *title == "Window" {
            m.set_as_windows_menu_for_nsapp()?;
        }
        menus.push(m);
    }
    let refs: Vec<&dyn tauri::menu::IsMenuItem<R>> = menus.iter().map(|m| m as _).collect();
    Menu::with_items(app, &refs)
}

fn system<'m, R: Runtime>(b: SubmenuBuilder<'m, R, AppHandle<R>>, item: Sys) -> SubmenuBuilder<'m, R, AppHandle<R>> {
    match item {
        Sys::About => b.about(Some(AboutMetadata {
            name: Some("OpenQuickLedger".into()),
            version: Some(env!("CARGO_PKG_VERSION").into()),
            comments: Some("Opens your Quicken 2017 for Mac files".into()),
            license: Some("GPL-3.0-or-later".into()),
            ..Default::default()
        })),
        Sys::Services => b.services(),
        Sys::Hide => b.hide(),
        Sys::HideOthers => b.hide_others(),
        Sys::ShowAll => b.show_all(),
        Sys::Quit => b.quit(),
        Sys::CloseWindow => b.close_window(),
        Sys::Cut => b.cut(),
        Sys::Copy => b.copy(),
        Sys::Paste => b.paste(),
        Sys::SelectAll => b.select_all(),
        Sys::Fullscreen => b.fullscreen(),
        Sys::Minimize => b.minimize(),
        Sys::Maximize => b.maximize(),
    }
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
    bar.items()
        .unwrap_or_default()
        .iter()
        .filter_map(|top| top.as_submenu().cloned())
        .flat_map(|sub| sub.items().unwrap_or_default())
        .filter_map(|it| it.as_menuitem().map(|mi| (mi.id().as_ref().to_string(), mi.is_enabled().unwrap_or(false))))
        .collect()
}
