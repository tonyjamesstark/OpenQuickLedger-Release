# 0002: Formal MVC, with the model, controller and views in Rust

Date: 2026-12-13. Status: accepted.

## Context

The first app kept everything in about 2,600 lines of browser JavaScript: the book, the money rules (balances,
transfers, splits, import merging, reconcile), the screens and the event handling. Rust only loaded and saved
one JSON file. The developer chose to stay on Tauri (rather than a native SwiftUI front end) and asked for a
formal model-view-controller split with as much as possible in Rust.

## Decision

- **A Rust core crate, `crates/core` (`oql_core`), holds all three parts.** It has no Tauri dependency.
  - **Model** (`model`): the book (accounts, transactions, splits, transfers, reminders, reconcile state,
    security), its JSON file format (unchanged, version 1), and every money rule as a function on the book.
    Amounts are `i64` cents.
  - **Controller** (`controller`): a `Session` holds the book, the interface state (which screen, which
    account, selection, filters, the transaction being edited, the message, undo and redo) and today's date.
    Every user action is a typed `Intent` (a serde enum). `Session::dispatch(intent)` applies it and returns
    a `Reply`.
  - **Views** (`views`): functions from the session to HTML, one per region of the window (sidebar, sheet,
    dialogs, the lock and setup screens). They read the model and interface state and never change them.
    Text is escaped by one helper.
- **The page is a thin driver, `ui/driver.js`, with no knowledge of the book.** Elements say what they do in
  `data-intent` attributes (JSON). The driver sends clicks, form submits and named inputs to Rust, then puts the
  returned HTML into its regions and applies the reply's focus, dialog and scroll instructions. What stays in
  the page is what only the web view can do: focus, opening `<dialog>`s, preventing a key's default action, and
  the look setting.
- **A `Reply` carries only the regions whose HTML changed.** The session keeps the last HTML sent per region.
  This keeps typing in the register search box cheap without a diffing library. A region inside another
  ("sheet/rows") is sent again whenever its parent is. When a region holding the focused control is replaced, the
  driver keeps the focus and caret, and keeps what was typed after the request left.
- **Two shells call `dispatch`:**
  - the Tauri app (`src-tauri`): one `dispatch` command. Menu-bar and right-click choices go to the page as a
    "menu" event, and the page sends them on as `Intent::Menu`. That costs one hop, but every request then carries
    the page's current field values, so the controller never acts on stale input. Save dialogs, printing and
    menus stay native.
  - `crates/devserver`: a small HTTP server (std only) that serves `ui/` and answers `POST /dispatch`, so the
    Playwright walkthroughs keep running in a browser against the same Rust controller.
- **Tests:** `cargo test` covers the model and controller directly. The walkthroughs and the e2e suite check the
  whole app through the page.

## Consequences

- Every rule has one home, in Rust, with unit tests. A later native front end would reuse the model and
  controller and replace only the views and the driver.
- Each action is a round trip to Rust. Inside the app that is microseconds; the region cache keeps the HTML
  sent small.
- The walkthroughs stop reaching into page globals (`D`, `state`, `menuCommand`); they read the page, or ask the
  dev server's `GET /book` for the book.
- Markup moves from JavaScript template strings to Rust `format!` strings. The CSS and the markup's classes stay,
  so the design and the walkthroughs' selectors are unchanged.
- Sample mode (`?sample`) becomes a `Boot` intent flag; the sample book is a JSON fixture in the core crate.
