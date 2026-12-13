// Adding accounts, and the first-run setup (app-shell ticket 03). Setup draws in #gate, like the password screens,
// as the gate screen "start"; D.setup keeps its step so a quit part-way through reopens it there.

const typeOf = (v) => ACCOUNT_TYPES.find((t) => t.value === v) || ACCOUNT_TYPES[0];
const isOwed = (v) => ["card", "debt"].includes(typeOf(v).kind);
const typeOptions = (sel, types = ACCOUNT_TYPES) =>
  types.map((t) => `<option value="${t.value}"${t.value === sel ? " selected" : ""}>${esc(t.words)}</option>`).join("");

function nameError(name) {
  if (!name) return "Type a name for the account, for example “BofA Checking”.";
  if (D.accounts.some((a) => a.name.toLowerCase() === name.toLowerCase())) {
    return `There is already an account called “${name}”. Choose another name.`;
  }
  return "";
}

// bal is the balance today (for a card or loan, the amount owed), or null when none was typed. Imports later take
// transactions dated up to balDate as already counted in it.
function createAccount({ name, type, bal, acctNo = "", note = "" }) {
  const t = typeOf(type);
  const a = { id: "a" + ++seq, group: t.group, name, kind: t.kind, opening: bal == null ? 0 : isOwed(type) ? -bal : bal,
    note, txns: [] };
  if (bal != null) a.balDate = D.today;
  if (t.type) a.type = t.type;
  if (acctNo) a.acctNo = acctNo;
  D.accounts.push(a);
  return a;
}

const balanceFields = (type, value = "") => `
  <label for="f-bal">${isOwed(type) ? "Amount owed today" : "Balance today"}</label>
  <input class="field short num" id="f-bal" name="bal" value="${esc(value)}" inputmode="decimal" autocomplete="off"
    aria-describedby="f-bal-note">
  <span></span><span class="form-note" id="f-bal-note">${isOwed(type)
    ? "What you owe on it right now. If it has a credit, type it with a minus sign. Leave it empty if nothing."
    : "As your bank shows it today. Leave it empty if it is new."}</span>`;

const accountFields = ({ name = "", type = "checking", bal = "", types } = {}) => `
  <label for="f-name">Name</label><input class="field" id="f-name" name="name" value="${esc(name)}" autocomplete="off"
    placeholder="For example, BofA Checking">
  <label for="f-type">Kind of account</label>${selectBox("type", typeOptions(type, types))}
  <div class="form-sub" data-bal-fields>${balanceFields(type, bal)}</div>`;

// Reads accountFields back: { name, type, bal } or, when something is wrong, { err, field }.
function readAccount(f) {
  const name = f.get("name").trim();
  const err = nameError(name);
  if (err) return { err, field: "name" };
  const typed = f.get("bal").trim();
  const bal = parseAmount(typed);
  if (Number.isNaN(bal)) return { err: "Type the balance as a number, for example 1,250.00.", field: "bal" };
  return { name, type: f.get("type"), bal: typed ? bal : null };
}

function openNewAccount(done) {
  openForm(`
    <header><h2 id="form-title">New account</h2>
      <p>Add a checking, savings or credit card account, or something you own or owe.</p></header>
    <div class="form-grid">${accountFields()}</div>
    <p class="form-err" role="alert"></p>
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel>Cancel</button>
      <button type="submit" class="btn primary">Add account</button></footer>`,
  (f) => {
    const r = readAccount(f);
    if (r.err) return formFail(r.err, r.field);
    pushUndo(`adding the account “${r.name}”`);
    const a = createAccount(r);
    closeForm();
    if (done) return done(a);
    Object.assign(state, { view: "account", id: a.id, sel: null, edit: null, filters: { ...FILTERS } });
    say(`Added the account “${a.name}”. Click New to type in a transaction, or Import file… to bring them in from the bank.`,
      true);
  });
}

/* ---------- first run ---------- */

const openSetup = () => openGate({ screen: "start", step: D.setup || "welcome" });

const LOOKS = [
  ["drawer", "File Drawer", "Calm grey and blue, like folders in a cabinet."],
  ["checkbook", "Checkbook", "Green rows, like the register in a paper checkbook."],
];
const SETUP_BACK = { start: "welcome", bank: "start", hand: "start", done: "look" };

function setupAccountList() {
  if (!D.accounts.length) return `<p class="setup-none">No accounts yet.</p>`;
  return `<ul class="setup-accts">${D.accounts.map((a) => {
    const n = a.txns.length;
    return `<li><b>${esc(a.name)}</b><span>${n ? `${n} transaction${n === 1 ? "" : "s"} · ` : ""}balance
      ${signedMoney(balance(a))}</span></li>`;
  }).join("")}</ul>`;
}

function renderSetup() {
  const g = gate;
  D.setup = g.step;
  const prev = SETUP_BACK[g.step] || g.path || "start";
  const back = `<button type="button" class="btn big" data-setup-go="${prev}">Back</button>`;
  const next = (to, text = "Continue", on = true) =>
    `<button type="button" class="btn primary big" data-setup-go="${to}" ${on ? "" : "disabled"}>${text}</button>`;
  const note = (dflt = "") => `<p class="gate-note" role="status">${g.note || dflt}</p>`;
  const steps = {
    welcome: () => `<h1 id="gate-title">Welcome to OpenQuickLedger</h1>
      <p>It keeps your bank and credit card accounts, your bills and your reports, laid out the way Quicken 2017
        did.</p>
      <p>Setting up takes a few minutes. Your Quicken file is never changed.</p>
      ${next("start", "Get started")}`,
    start: () => `<h1 id="gate-title">How do you want to start?</h1>
      <ul class="rep-list setup-choices" role="list">
        <li><button type="button" class="rep-pick" aria-disabled="true" data-setup-quicken>
          <b>Bring in my Quicken 2017 file</b>
          <span>Not ready yet. A later version reads it; until then your Quicken file stays as it is.</span>
        </button></li>
        <li><button type="button" class="rep-pick" data-setup-go="bank">
          <b>Bring in downloads from my bank</b>
          <span>Files saved from your bank’s website (.qfx, .ofx or .csv). Each one sets up its account.</span>
        </button></li>
        <li><button type="button" class="rep-pick" data-setup-go="hand">
          <b>Type in my accounts</b>
          <span>Name each account and give its balance today. Bank files can come in later.</span></button></li>
      </ul>
      ${note()}
      <div class="gate-row">${back}</div>`,
    bank: () => `<h1 id="gate-title">Bring in your bank files</h1>
      <p>At Bank of America: open the account, choose <b>Download</b>, pick the dates, and save it as a <b>Quicken</b>
        file (.qfx) or a <b>spreadsheet</b> (.csv). Do this for each account, then bring the files in here one at a
        time.</p>
      ${setupAccountList()}
      ${note("Drag a file onto this window, or choose it.")}
      <div class="gate-row"><button type="button" class="btn big${D.accounts.length ? "" : " primary"}" data-setup-file>
        Choose file…</button></div>
      <div class="gate-row">${back}${next("look", "Continue", D.accounts.length > 0)}</div>`,
    hand: () => `<h1 id="gate-title">Your accounts</h1>
      <p>Add each account you keep track of: checking, savings, credit cards, and loans if you like.</p>
      ${setupAccountList()}
      ${note()}
      <div class="gate-row"><button type="button" class="btn big${D.accounts.length ? "" : " primary"}" data-setup-add>
        ${icon("plus")} Add an account…</button></div>
      <div class="gate-row">${back}${next("look", "Continue", D.accounts.length > 0)}</div>`,
    look: () => `<h1 id="gate-title">Choose how it looks</h1>
      <p>Both show the same things. You can change it later from the View menu.</p>
      <div class="setup-looks" role="radiogroup" aria-labelledby="gate-title">${LOOKS.map(([v, name, desc]) => {
        const on = document.documentElement.dataset.look === v;
        return `<button type="button" class="rep-pick look-${v}" role="radio" aria-checked="${on}"
          data-setup-look="${v}">
          <span class="swatch" aria-hidden="true"></span><b>${name}</b><span>${desc}</span></button>`;
      }).join("")}</div>
      <div class="gate-row">${back}${next("done")}</div>`,
    done: () => {
      const n = D.accounts.reduce((s, a) => s + a.txns.length, 0), k = D.accounts.length;
      return `<h1 id="gate-title">You’re set up</h1>
      <p>${k} account${k === 1 ? "" : "s"}${n ? `, ${n} transaction${n === 1 ? "" : "s"}` : ""}.</p>
      <p>To add more later, use <b>New Account…</b> or <b>Import Bank File…</b> in the File menu. A password can be
        turned on in Preferences, once you have made a recovery key there.</p>
      <div class="gate-row">${back}${next("finish", "Open my accounts")}</div>`;
    },
  };
  $("#gate").innerHTML = `<form class="gate-card wide setup" novalidate aria-labelledby="gate-title">
    ${steps[g.step]()}</form>`;
  saveBook();
  ($("#gate [data-setup-look][aria-checked=true]") || $("#gate .btn.primary:not([disabled])")
    || $("#gate [data-setup-go]"))?.focus();
}

function setupGo(step) {
  if (step === "finish") {
    D.setup = null;
    Object.assign(state, { view: "account", id: null, sel: null });
    return closeGate("Setup is finished. Your accounts are ready.");
  }
  if (step === "bank" || step === "hand") gate.path = step;
  Object.assign(gate, { step, note: "" });
  renderSetup();
}

function setupClick(el) {
  const go = el("[data-setup-go]");
  if (go && !go.disabled) return setupGo(go.dataset.setupGo);
  if (el("[data-setup-quicken]")) {
    gate.note = "Reading Quicken 2017 files isn’t ready yet. For now, start from your bank’s downloads or type in your accounts.";
    return renderSetup();
  }
  if (el("[data-setup-file]")) return $("#import-file").click();
  if (el("[data-setup-add]")) {
    return openNewAccount((a) => { gate.note = `Added “${a.name}”. Add another, or Continue.`; renderSetup(); });
  }
  const look = el("[data-setup-look]");
  if (look) { setLook(look.dataset.setupLook); return renderSetup(); }
}

// A file brought in during setup, from any step, lands on the bank step with its account listed.
function setupImported(a, res, file) {
  const n = res.added.length + res.matched.length;
  if (!["bank", "hand"].includes(gate.step)) Object.assign(gate, { step: "bank", path: "bank" });
  gate.note = `Brought in ${n} transaction${n === 1 ? "" : "s"} from “${file}” into ${a.name}. Add the next file, or Continue.`;
  renderSetup();
}

GATE_SCREENS.start = { render: renderSetup, click: setupClick, imported: setupImported };

// Changes inside the account form: the kind of account changes the balance wording; in import, choosing
// "A new account…" shows its fields.
function accountFormChange(t) {
  if (t.name === "type") {
    const box = $("#form-dlg [data-bal-fields]");
    if (box) box.innerHTML = balanceFields(t.value, $("#f-bal")?.value || "");
  }
  if (t.name === "acct") {
    $("#form-dlg [data-new-fields]").hidden = t.value !== "new";
    if (t.value === "new") $("#f-name").focus();
  }
}
