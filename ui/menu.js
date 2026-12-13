// The menu bar's commands (src-tauri/src/menu.rs sends each item's id here) and their keys. In the app the menu
// items carry the keys; in a browser page the keydown handler looks them up in KEYS. Either way menuCommand runs them.
// Items that don't apply right now say why. ponytail: never greyed out; that needs a state sync with Rust.

// "alt+" and "shift+" prefixes, then the key, for Cmd (or Ctrl) plus that key. Matches the accelerators in menu.rs.
const KEYS = { ",": "settings", p: "print", z: "undo", "shift+z": "redo", f: "find", n: "txn-new", e: "txn-edit",
  d: "txn-duplicate", "alt+s": "txn-split", "shift+n": "split-add", "alt+n": "txn-schedule", l: "reconcile",
  r: "bill-paid" };
const keyCombo = (e) => (e.altKey ? "alt+" : "") + (e.shiftKey ? "shift+" : "")
  + (/^Key[A-Z]$/.test(e.code) ? e.code.slice(3).toLowerCase() : e.key);
const isTyping = () => !!document.activeElement?.matches?.("textarea, input:not([type=checkbox], [type=radio], [type=button])");
// Commands that change nothing in the book, so they run while a transaction is being edited.
const WHILE_EDITING = ["look-drawer", "look-checkbook", "import-quicken", "txn-split", "split-add"];

const QUICKEN_LATER = "Reading Quicken 2017 files comes in a later version. Until then, keep using Quicken 2017 alongside, or use Import Bank File… to bring in your bank’s downloads.";

function menuCommand(id) {
  if (gate) return;
  if (id === "undo" || id === "redo") {
    if (isTyping()) return document.execCommand(id);
    if (id === "redo" || fdlg().open || dlg().open) return;
  }
  if (dlg().open) return id === "split-add" && addSplitLine();
  if (fdlg().open) return;
  if (!WHILE_EDITING.includes(id) && blockedByEdit()) return;
  const show = (view) => { Object.assign(state, { view, msg: null }); renderAll(); };
  const inRegister = () => {
    if (state.view !== "account" || !cur()) return say("Open an account’s register first: click it on the left."), false;
    if (cur().closed) return say("This account is closed. Click Reopen account above to make changes."), false;
    return true;
  };
  const picked = () => {
    if (!inRegister()) return false;
    if (state.sel == null) return say("Click a transaction first."), false;
    return true;
  };
  switch (id) {
    case "settings": return show("settings");
    case "new-account": return openNewAccount();
    case "import": return openImportHelp();
    case "import-quicken": return importError("Not ready yet", QUICKEN_LATER);
    case "print": return state.view === "reports" && state.rep.id ? window.print() : say("Open a report first, then print it.");
    case "undo": return undo(), renderAll({ focusRow: true });
    case "find": return state.view === "account" ? $("[data-filter=q]").focus() : say("Open an account’s register to search it.");
    case "view-bills": return show("bills");
    case "view-reports": state.rep.id = null; return show("reports");
    case "look-drawer": return setLook("drawer");
    case "look-checkbook": return setLook("checkbook");
    case "toggle-hidden": state.showHidden = !state.showHidden; return renderAll();
    case "txn-new": return inRegister() && startEdit("new");
    case "txn-edit": return picked() && startEdit(state.sel);
    case "txn-duplicate": return picked() && duplicateSelected();
    case "txn-delete": return picked() && deleteSelected();
    case "txn-split": case "split-add":
      if (state.edit) return openSplit();
      if (picked()) { startEdit(state.sel); if (state.edit) openSplit(); }
      return;
    case "txn-schedule": return inRegister() && newReminder(cur().txns.find((t) => t.id === state.sel));
    case "show-unreviewed": return inRegister() && showDownloads("unrev");
    case "mark-reviewed": {
      if (!inRegister()) return;
      const ids = cur().txns.filter((t) => t.unrev).map((t) => t.id);
      return ids.length ? markReviewed(ids) : say("Everything from the bank has been reviewed.");
    }
    case "reconcile": return inRegister() && startReconcile();
    case "bill-new": return D.accounts.length ? newReminder() : say("Add an account first: the reminder needs one to pay from.");
    case "bill-paid": {
      if (state.view !== "bills") return say("Open Bills first, then choose the bill to mark as paid.");
      const rid = document.activeElement?.closest?.("tr[data-rid]")?.dataset.rid || $(".bills tr[data-rid]")?.dataset.rid;
      return rid ? openEnter(+rid) : say("No bills are waiting.");
    }
  }
  if (id.startsWith("rep-")) { Object.assign(state.rep, { id: id.slice(4), drill: null }); return show("reports"); }
}
