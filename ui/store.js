// The book: everything the user has entered, kept as one JSON document (app-shell ticket 03).
// In the app it is book.json in the app data folder (Rust load_book / save_book); in a plain browser page,
// localStorage.
// index.html?sample loads the invented sample book from checks/fixtures instead, and never saves.
// ponytail: JSON document until the SQLite store and its encryption (data-store ticket 01) exist.
const SAMPLE_MODE = new URLSearchParams(location.search).has("sample");
const TAURI = window.__TAURI__?.core || null;

const localToday = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

const GROUPS = [
  { id: "banking", name: "Banking", chip: "var(--bank)" },
  { id: "cards", name: "Credit Cards", chip: "var(--card)" },
  { id: "property", name: "Property & Debt", chip: "var(--prop)" },
];
// Account types offered when adding one. `type` is the register's sub-type, where it differs from `kind`.
const ACCOUNT_TYPES = [
  { value: "checking", words: "Checking", kind: "bank", group: "banking" },
  { value: "savings", words: "Savings", kind: "bank", type: "savings", group: "banking" },
  { value: "card", words: "Credit card", kind: "card", group: "cards" },
  { value: "cash", words: "Cash", kind: "bank", type: "cash", group: "banking" },
  { value: "asset", words: "Something you own (a house, a car)", kind: "asset", group: "property" },
  { value: "debt", words: "A loan or mortgage", kind: "debt", group: "property" },
];
const DEFAULT_CATEGORIES = ["Auto: Fuel", "Auto: Insurance", "Auto: Service", "Bank Fees", "Cash", "Clothing", "Dining",
  "Entertainment", "Gifts: Charity", "Gifts: Family", "Groceries", "Home Repair", "Household", "Income: Interest",
  "Income: Other", "Income: Pension", "Income: Social Security", "Insurance", "Interest Paid", "Medical",
  "Mortgage Interest", "Taxes", "Travel", "Utilities: Electric", "Utilities: Gas", "Utilities: Phone", "Utilities: Water"];

// setup: the first-run step to reopen at, or null once setup is finished.
const D = { today: localToday(), categories: [...DEFAULT_CATEGORIES], groups: GROUPS, accounts: [], reminders: [],
  entered: [], security: { pwHash: null, keyHash: null, keySaved: null }, setup: "welcome" };

let saveBlocked = null;
let lastSaved = null;
let saving = Promise.resolve();

const loadScript = (src) => new Promise((ok, bad) => {
  const s = document.createElement("script");
  s.src = src;
  s.onload = ok;
  s.onerror = () => bad(new Error(`could not load ${src}`));
  document.head.append(s);
});

// The sample book is written compactly as arrays; turn it into the saved shape.
function fromSample(S) {
  const lines = (split) => (split ? split.map(([cat, memo, amt]) => ({ cat, memo, amt })) : null);
  const toTxn = ([date, num, payee, cat, amt, clr, f = {}]) => ({
    id: ++seq, date, num, payee, cat, amt, clr, hand: !!f.hand, link: f.link || null, memo: f.memo || "",
    split: lines(f.split),
  });
  Object.assign(D, { today: S.today, categories: S.categories, groups: S.groups, setup: null });
  D.accounts = S.accounts.map((a) => ({ ...a, txns: a.txns.map(toTxn) }));
  D.reminders = S.reminders.map((r) => ({ ...r, id: ++seq, split: lines(r.split) }));
  D.entered = S.entered.map((e) => {
    const t = D.accounts.find((a) => a.id === e.acct).txns.find((x) => x.payee === e.payee && x.date === e.date);
    return { id: ++seq, payee: e.payee, acct: e.acct, date: e.date, amt: t.amt, txnId: t.id };
  });
}

async function loadBook() {
  if (SAMPLE_MODE) {
    await loadScript("checks/fixtures/sample-data.js");
    await loadScript("checks/fixtures/sample-history.js");
    return fromSample(window.SAMPLE);
  }
  let text = null;
  try {
    text = TAURI ? await TAURI.invoke("load_book") : localStorage.getItem("book");
  } catch (e) {
    saveBlocked = `OpenQuickLedger couldn’t read your saved accounts (${e}). Nothing will be saved until it is fixed.`;
    return;
  }
  if (!text) return;
  let b = null;
  try { b = JSON.parse(text); } catch {}
  if (!isBook(b)) {
    saveBlocked = "Your saved accounts file is damaged, so OpenQuickLedger left it as it is and won’t save over it. "
      + "A copy from before the last change is next to it, named book.json.bak.";
    return;
  }
  Object.assign(D, { categories: b.categories, groups: b.groups, accounts: b.accounts, reminders: b.reminders,
    entered: b.entered, setup: b.setup ?? null });
  Object.assign(D.security, b.security);
  seq = b.seq;
  dlSeq = b.dlSeq || 0;
  lastSaved = text;
}

const isList = (x, each = () => true) => Array.isArray(x) && x.every((v) => v && typeof v === "object" && each(v));
const isBook = (b) => !!b && typeof b === "object" && Number.isInteger(b.seq) && Array.isArray(b.categories)
  && isList(b.groups) && isList(b.reminders) && isList(b.entered)
  && (b.security == null || typeof b.security === "object")
  && isList(b.accounts, (a) => typeof a.id === "string" && Number.isInteger(a.opening) && isList(a.txns,
    (t) => Number.isInteger(t.amt) && typeof t.date === "string"));

// Fields that only drive an animation are left out.
const bookJSON = () => JSON.stringify({ v: 1, seq, dlSeq, categories: D.categories, groups: D.groups,
  accounts: D.accounts, reminders: D.reminders, entered: D.entered, security: D.security, setup: D.setup },
(k, v) => (k === "fresh" || k === "recStamp" ? undefined : v));

// Writes only when something in the book changed. Writes run one at a time, in order.
// ponytail: called after every render rather than at each change, so a change that is never followed by a render
// (none today) would not be saved until the next one.
function saveBook() {
  if (SAMPLE_MODE || saveBlocked) return;
  const json = bookJSON();
  if (json === lastSaved) return;
  lastSaved = json;
  saving = saving.then(async () => {
    try {
      if (TAURI) await TAURI.invoke("save_book", { json });
      else localStorage.setItem("book", json);
    } catch (e) {
      lastSaved = null;
      state.msg = { text: `Couldn’t save your changes: ${e}. They are still on screen; try again, or quit and reopen.`, undo: false };
      $(".msg") && ($(".msg").innerHTML = msgHTML());
    }
  });
}
