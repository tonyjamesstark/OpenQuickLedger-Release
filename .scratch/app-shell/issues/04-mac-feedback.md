# 04: feedback from the first Mac build (PR #2), 2026-12-13

Status: ready-for-agent

The user opened the PR #2 build on the Mac and reported these.

## Tasks

- [x] Icons. The DMG window's title-bar icon was scrambled: PNG icp4/icp5 entries in the .icns don't display
      properly inside an app; they're now written as ic04/ic05 ARGB. On macOS 26 the app icon sat in a grey frame;
      the build now also ships `icons/AppIcon.icon` (Icon Composer), compiled to Assets.car by the bundler, and CI
      fails if Assets.car is missing. (c9c6b31)
- [x] Saving the recovery key opens a Save dialog instead of writing to the Desktop (tauri-plugin-dialog, used
      from Rust only, so no new page permissions). Cancel says "Not saved" and Continue stays off.
- [x] Print did nothing: WKWebView ignores window.print(). `printPage()` calls the `print_page` command, which
      asks the web view to print (report, recovery key, File > Print). Since 2026-12-17 it runs the print sheet
      with `runOperation` and answers whether it printed, so cancelling it doesn't count the recovery key as
      printed. Not yet tried on a Mac.
- [x] Redo did nothing in the register after an undo: only text fields had redo. Undo now keeps the step on a
      redo stack; a new change clears it.
- [x] Right-click (Control-click) menus, native, built by the `context_menu` command from ui/menu.js
      `contextItems`; items run through `menuCommand`. Register row: Edit, Duplicate, Delete, Show Splits…, New
      Scheduled Transaction…, Mark as Cleared/Uncleared (not on reconciled rows). Sidebar account: New
      Transaction, Reconcile Account…, Import Bank File…, New Account…. Bill: Mark as Paid…, Skip, Edit Series….
      Text fields keep the system menu; elsewhere the web view's menu is blocked. Found on the way: the cleared
      toggle would have un-reconciled an "R" row; now refused with a message.
- [x] All Transactions: one register of every account, with an Account column (was a placeholder; follow-up in
      interface-design 03). Built in Rust on the mvc branch; changes are made in the account's register.
- [x] "Import Quicken 2017 File": the reader is built (`qmac-reader`, full-app PLAN step 3). Setup brings the file
      in; after setup the menu item says why not. Proving it on the user's real file waits on a copy (PLAN.md §4).

## Verify

- Walkthroughs under `ui/checks/` (context-walkthrough.js is new); `cargo build --release --features e2e`, then the
  e2e suite `node src-tauri/e2e/app-e2e.js`.
- e2e: right-clicks a row with a real pointer (WebKit's menu blocked, a native menu opens, Escape closes it), and
  fills the GTK Save dialog through XTEST (`src-tauri/e2e/xkey.py`, ctypes over libXtst, nothing installed).
- On the Mac (CI build): title-bar icon, Dock and Finder icon without a grey frame, Save dialog (choose a folder,
  save, cancel), Print from a report and from the recovery key (Cancel in the print sheet: the key is not counted
  as printed), right-click menus.
- "Save as a file…" is only on the recovery-key screen (Preferences > Make a recovery key…).
