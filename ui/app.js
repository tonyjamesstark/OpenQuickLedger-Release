const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const FILTERS = { date: "all", type: "all", status: "any", q: "" };

let seq = 0;

const state = { view: "account", id: null, sel: null, edit: null, filters: { ...FILTERS }, showHidden: false, msg: null };
state.rep = { id: null, range: "year", from: "", to: "", accts: "all", drill: null, err: "" };
const undoStack = [];

/* ---------- formatting and parsing ---------- */

const money = (c, sign = true) => {
  const s = (Math.abs(c) / 100).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  return c < 0 && sign ? "−" + s : s;
};
const signedMoney = (c) => (c < 0 ? "−$" + money(c, false) : "$" + money(c));
const fmtDate = (iso) => {
  const [y, m, d] = iso.split("-");
  return y === D.today.slice(0, 4) ? `${MONTHS[+m - 1]} ${+d}` : `${+m}/${+d}/${y}`;
};
const dayName = (iso) => { const [y, m, d] = iso.split("-"); return `${MONTHS[+m - 1]} ${+d}${y === D.today.slice(0, 4) ? "" : ", " + y}`; };
const mdY = (iso) => { const [y, m, d] = iso.split("-"); return `${+m}/${+d}/${y}`; };
const isoOf = (dt) => dt.toISOString().slice(0, 10);
const addDays = (iso, n) => { const dt = new Date(iso + "T00:00:00Z"); dt.setUTCDate(dt.getUTCDate() + n); return isoOf(dt); };
function parseDate(s) {
  s = s.trim();
  let m = s.match(/^(\d{4})-(\d{1,2})-(\d{1,2})$/);
  if (m) return validDate(+m[1], +m[2], +m[3]);
  m = s.match(/^(\d{1,2})[/.-](\d{1,2})(?:[/.-](\d{2}|\d{4}))?$/);
  if (!m) return null;
  let y = m[3] ? +m[3] : +D.today.slice(0, 4);
  if (y < 100) y += 2000;
  return validDate(y, +m[1], +m[2]);
}
// Quicken 2017's date keys (help page "Keyboard Shortcuts"). Pressing a period key again moves a
// whole period: m on the 1st goes to the previous month's 1st, h on the last day to next month's.
function dateKey(k, iso) {
  const [y, m, d] = iso.split("-").map(Number);
  const ymd = (yy, mm, dd) => isoOf(new Date(Date.UTC(yy, mm - 1, dd)));
  const dow = new Date(iso + "T00:00:00Z").getUTCDay();
  switch (k.toLowerCase()) {
    case "t": return D.today;
    case "+": case "=": return addDays(iso, 1);
    case "-": case "−": return addDays(iso, -1);
    case ".": case ">": return addDays(iso, 7);
    case ",": case "<": return addDays(iso, -7);
    case "w": return addDays(iso, dow === 0 ? -7 : -dow);
    case "k": return addDays(iso, dow === 6 ? 7 : 6 - dow);
    case "m": return d === 1 ? ymd(y, m - 1, 1) : ymd(y, m, 1);
    case "h": { const last = ymd(y, m + 1, 0); return iso === last ? ymd(y, m + 2, 0) : last; }
    case "y": return m === 1 && d === 1 ? ymd(y - 1, 1, 1) : ymd(y, 1, 1);
    case "r": return m === 12 && d === 31 ? ymd(y + 1, 12, 31) : ymd(y, 12, 31);
    default: return null;
  }
}
function validDate(y, mo, d) {
  const dt = new Date(Date.UTC(y, mo - 1, d));
  return dt.getUTCFullYear() === y && dt.getUTCMonth() === mo - 1 && dt.getUTCDate() === d ? isoOf(dt) : null;
}
function parseAmount(s) {
  s = s.replace(/[$,\s]/g, "").replace("−", "-");
  if (s === "") return 0;
  if (!/^-?(\d+\.?\d{0,2}|\.\d{1,2})$/.test(s)) return NaN;
  return Math.round(parseFloat(s) * 100);
}
const icon = (id) => `<svg class="icon" aria-hidden="true"><use href="#i-${id}"/></svg>`;
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

/* ---------- model ---------- */

const acct = (id) => D.accounts.find((a) => a.id === id);
const acctByName = (name) => D.accounts.find((a) => a.name === name);
const cur = () => acct(state.id);
const balance = (a) => a.txns.reduce((b, t) => b + t.amt, a.opening);
const cleared = (a) => a.txns.reduce((b, t) => b + (t.clr ? t.amt : 0), a.opening);
// Quicken 2017's money-out / money-in column names per account type (AccountTypes.plist).
const LABELS = { bank: ["Payment", "Deposit"], savings: ["Withdrawal", "Deposit"], card: ["Charge", "Payment"],
  cash: ["Spend", "Receive"], asset: ["Decrease", "Increase"], debt: ["Increase", "Decrease"] };
const labels = (a) => LABELS[a.type || a.kind] || LABELS.bank;
const sortTxns = (a) => a.txns.sort((x, y) => (x.date < y.date ? -1 : x.date > y.date ? 1 : x.id - y.id));
const isXfer = (cat) => /^Transfer: /.test(cat || "");
const catText = (t) => (t.split ? `Split (${t.split.length})` : t.cat);

function findLinked(link, notId) {
  if (!link) return null;
  for (const a of D.accounts) for (const t of a.txns) if (t.link === link && t.id !== notId) return { a, t };
  return null;
}

function pushUndo(label) {
  undoStack.push({ label, snap: JSON.stringify({ accounts: D.accounts, reminders: D.reminders, entered: D.entered, seq }) });
  if (undoStack.length > 50) undoStack.shift();
}
function undo() {
  const u = undoStack.pop();
  if (!u) return say("Nothing to undo.");
  const s = JSON.parse(u.snap);
  Object.assign(D, { accounts: s.accounts, reminders: s.reminders, entered: s.entered });
  seq = s.seq;
  state.edit = null;
  if (!acct(state.id)?.txns.some((t) => t.id === state.sel)) state.sel = null;
  if (fdlg().open) closeForm();
  say(`Undid ${u.label}.`);
}

function syncTransfer(a, t) {
  const cp = findLinked(t.link, t.id);
  const target = !t.split && isXfer(t.cat) ? acctByName(t.cat.slice(10)) : null;
  if (!target) {
    if (cp) cp.a.txns.splice(cp.a.txns.indexOf(cp.t), 1);
    t.link = null;
    return;
  }
  if (cp && cp.a !== target) { cp.a.txns.splice(cp.a.txns.indexOf(cp.t), 1); }
  if (cp && cp.a === target) {
    Object.assign(cp.t, { date: t.date, payee: t.payee, amt: -t.amt, cat: `Transfer: ${a.name}` });
  } else {
    t.link = t.link || "L" + ++seq;
    target.txns.push({ id: ++seq, date: t.date, num: "", payee: t.payee, cat: `Transfer: ${a.name}`, amt: -t.amt,
      clr: "", hand: t.hand, link: t.link, memo: "", split: null });
  }
  sortTxns(target);
}

/* ---------- filters ---------- */

function inFilter(t, f) {
  const today = D.today;
  if (f.date === "month" && t.date.slice(0, 7) !== today.slice(0, 7)) return false;
  if (f.date === "last30" && (t.date < addDays(today, -30) || t.date > today)) return false;
  if (f.date === "lastmonth") {
    const lm = addDays(today.slice(0, 8) + "01", -1).slice(0, 7);
    if (t.date.slice(0, 7) !== lm) return false;
  }
  if (f.date === "year" && t.date.slice(0, 4) !== today.slice(0, 4)) return false;
  if (f.type === "out" && t.amt >= 0) return false;
  if (f.type === "in" && t.amt <= 0) return false;
  if (f.status === "unc" && t.clr) return false;
  if (f.status === "clr" && t.clr !== "c") return false;
  if (f.status === "rec" && t.clr !== "R") return false;
  if (f.status === "unrev" && !t.unrev) return false;
  if (f.status === "uncat" && (t.cat || t.split)) return false;
  if (f.status === "lastdl" && (t.dl == null || t.dl !== cur().lastDl)) return false;
  const q = f.q.trim().toLowerCase();
  if (q) {
    const hay = [t.payee, catText(t), t.num, t.memo, money(Math.abs(t.amt)), (Math.abs(t.amt) / 100).toFixed(2),
      ...(t.split || []).flatMap((l) => [l.cat, l.memo])].join(" ").toLowerCase();
    if (!hay.includes(q.replace(/^\$/, ""))) return false;
  }
  return true;
}
const filtersActive = () => Object.keys(FILTERS).some((k) => state.filters[k] !== FILTERS[k]);

/* ---------- sidebar ---------- */

function renderSidebar() {
  const hiddenCount = D.accounts.filter((a) => a.hidden).length;
  $("#accounts").innerHTML = D.groups.map((g) => {
    const all = D.accounts.filter((a) => a.group === g.id);
    if (!all.length) return "";
    const shown = all.filter((a) => !a.hidden || state.showHidden).sort((x, y) => !!x.closed - !!y.closed);
    const total = all.reduce((s, a) => s + balance(a), 0);
    return `<div class="group" role="group" aria-labelledby="g-${g.id}">
      <div class="group-head label" id="g-${g.id}"><span><span class="chip" style="background:${g.chip}"></span>${esc(g.name)}</span>
        <span class="num${total < 0 ? " neg" : ""}">${money(total)}</span></div>
      ${shown.map((a) => {
        const b = balance(a);
        const on = (state.view === "account" || state.view === "reconcile") && state.id === a.id;
        const un = a.txns.filter((t) => t.unrev).length;
        const dot = un ? `<span class="dl-dot" title="${un} from the bank not reviewed"><span class="sr">, ${un} not reviewed</span></span>` : "";
        const tag = a.closed ? `<span class="tag">Closed</span>` : a.hidden ? `<span class="tag">Hidden</span>` : "";
        return `<button class="side-item acct${a.closed ? " closed" : ""}" data-acct="${a.id}" aria-current="${on}">
          <span title="${esc(a.name)}">${esc(a.name)}</span>${dot}${tag}<span class="num${b < 0 ? " neg" : ""}">${money(b)}</span></button>`;
      }).join("")}
    </div>`;
  }).join("") + (hiddenCount
    ? `<button class="show-hidden" data-toggle-hidden aria-pressed="${state.showHidden}">${state.showHidden ? "Hide hidden accounts" : `Show hidden accounts (${hiddenCount})`}</button>`
    : "") + `<button class="show-hidden add-acct" data-new-acct>${icon("plus")} Add account</button>`;
  $("#networth").textContent = money(D.accounts.reduce((s, a) => s + balance(a), 0));
  const due = dueCount();
  $("#due-count").textContent = due ? `${due} due` : "";
  $$("[data-view]").forEach((b) => b.setAttribute("aria-current", state.view === b.dataset.view));
}

/* ---------- register ---------- */

function renderRegister() {
  const a = cur();
  const [outL, inL] = labels(a);
  const b = balance(a);
  const group = D.groups.find((g) => g.id === a.group).name;
  const f = state.filters;
  const opt = (name, value, text) => `<option value="${value}"${f[name] === value ? " selected" : ""}>${text}</option>`;
  const sel = state.sel != null && a.txns.some((t) => t.id === state.sel);
  const recStamp = a.recStamp && a.lastRec && (a.recStamp === "land" || a.recStamp === state.msg)
    ? `<span class="stamp head-stamp${a.recStamp === "land" ? " land" : ""}" role="img" aria-label="Reconciled ${dayName(a.lastRec.date)}">Reconciled ${dayName(a.lastRec.date)}</span>` : "";
  $("#sheet").innerHTML = `
    <header class="sheet-head">
      <div><h1>${esc(a.name)}${recStamp}</h1><div class="sub">${[group, a.note].filter(Boolean).map(esc).join(" · ")}${a.recon ? ` · reconcile in progress (${dayName(a.recon.date)} statement)` : a.lastRec ? ` · last reconciled to the ${dayName(a.lastRec.date)} statement` : ""}${a.lastImport ? ` · last import ${dayName(a.lastImport)}` : ""}</div></div>
      <div class="headbal"><b class="num${b < 0 ? " neg" : ""}">${signedMoney(b)}</b>
        <span>Balance today · cleared ${money(cleared(a))}</span></div>
    </header>
    ${a.closed ? `<div class="notice">${icon("lock")}<span>This account is closed. Its history is kept, but it takes no new transactions.</span>
      <button class="linkbtn" data-reopen>Reopen account</button></div>` : ""}
    ${importNotice(a)}
    <div class="filters" role="search" aria-label="Filter this register">
      <label class="control select"><span class="sr">Dates</span><select data-filter="date">
        ${opt("date", "all", "All Dates")}${opt("date", "month", "This Month")}${opt("date", "lastmonth", "Last Month")}
        ${opt("date", "last30", "Last 30 Days")}${opt("date", "year", "This Year")}</select>${icon("down")}</label>
      <label class="control select"><span class="sr">Transaction type</span><select data-filter="type">
        ${opt("type", "all", "Any Type")}${opt("type", "out", outL + "s")}${opt("type", "in", inL + "s")}</select>${icon("down")}</label>
      <label class="control select"><span class="sr">Status</span><select data-filter="status">
        ${opt("status", "any", "Any Status")}${opt("status", "unc", "Uncleared")}${opt("status", "clr", "Cleared")}
        ${opt("status", "rec", "Reconciled")}${opt("status", "uncat", "Uncategorized")}<optgroup label="Downloads">${opt("status", "unrev", "Not Reviewed")}${opt("status", "lastdl", "Last Downloaded")}</optgroup></select>${icon("down")}</label>
      <button class="linkbtn" data-reset ${filtersActive() ? "" : "hidden"}>Reset Filters</button>
      <label class="control search">${icon("search")}<input type="search" data-filter="q" value="${esc(f.q)}"
        placeholder="Search payee, category, amount" aria-label="Search this register"></label>
    </div>
    <div class="table-wrap">
      <table class="register" aria-label="${esc(a.name)} register">
        <colgroup><col class="w-clr"><col class="w-date"><col class="w-chk"><col><col class="w-cat"><col class="w-amt"><col class="w-amt"><col class="w-bal"></colgroup>
        <thead><tr><th class="col-clr" scope="col"><abbr title="Cleared">Clr</abbr></th><th scope="col">Date</th>
          <th scope="col">Check #</th><th scope="col">Payee</th><th scope="col">Category</th>
          <th scope="col" class="num">${outL}</th><th scope="col" class="num">${inL}</th>
          <th scope="col" class="num bal">Balance</th></tr></thead>
        <tbody></tbody>
      </table>
    </div>
    <footer class="toolbar" aria-label="Register actions">
      <button class="btn primary" data-new ${a.closed ? "disabled" : ""}>${icon("plus")} New</button>
      <button class="btn" data-act="edit" ${sel && !a.closed ? "" : "disabled"}>Edit</button>
      <button class="btn" data-act="split" ${sel && !a.closed ? "" : "disabled"}>Split…</button>
      <button class="btn" data-act="delete" ${sel && !a.closed ? "" : "disabled"}>Delete</button>
      <button class="btn" data-act="schedule">Schedule…</button>
      <span class="msg" role="status" aria-live="polite"></span>
      <button class="btn" data-act="reconcile" ${a.closed ? "disabled" : ""}>Reconcile…</button><button class="btn" data-act="import">Import file…</button>
    </footer>`;
  renderRows();
  if (state.sel == null && !state.edit) $(".table-wrap").scrollTop = $(".table-wrap").scrollHeight;
}

function renderRows(fresh = false) {
  if (!fresh) readDraft();
  const a = cur();
  const card = a.kind === "card";
  let run = a.opening;
  const runs = new Map(a.txns.map((t) => [t.id, (run += t.amt)]));
  const vis = a.txns.filter((t) => inFilter(t, state.filters) || state.edit?.id === t.id);
  let html = vis.map((t) => (state.edit?.id === t.id ? editRows(a) : viewRow(t, runs.get(t.id), card))).join("");
  if (!vis.length && a.txns.length && filtersActive()) {
    html += `<tr class="empty"><td colspan="8">No transactions match these filters. <button class="linkbtn" data-reset>Reset Filters</button></td></tr>`;
  } else if (!a.txns.length && !state.edit) {
    html += `<tr class="empty"><td colspan="8">No transactions yet. Click New to type one in, or Import file… to bring them in from the bank.</td></tr>`;
  }
  if (!a.closed) {
    html += state.edit?.id === "new" ? editRows(a)
      : `<tr class="newrow"><td></td><td>${fmtDate(D.today)}</td><td></td>
         <td colspan="4"><button class="newbtn" data-new>New transaction…</button></td><td class="bal"></td></tr>`;
  }
  $(".register tbody").innerHTML = html;
  $("[data-reset]")?.toggleAttribute("hidden", !filtersActive());
  $(".msg").innerHTML = msgHTML();
}

const dlMark = (t) => `<button class="dl ${t.unrev}" data-review="${t.id}"
  title="${t.unrev === "new" ? "New from the bank" : "Matched to one you typed"}. Click to mark as reviewed."
  aria-label="${t.unrev === "new" ? "New from the bank" : "Matched to one you typed"}, not reviewed. Mark as reviewed.">${t.unrev === "new" ? "New" : ""}</button>`;

const msgHTML = () => !state.msg ? "" : esc(state.msg.text) + (state.msg.undo && undoStack.length
  ? ` <button class="linkbtn" data-undo aria-label="Undo ${esc(undoStack[undoStack.length - 1].label)}">Undo</button>` : "");

function viewRow(t, run, card) {
  const a = cur();
  const tick = t.clr === "R"
    ? `<button class="tick" data-state="R" data-unrec="${t.id}" ${a.closed ? "disabled" : ""} title="Reconciled. Click to unmark it."
        aria-label="Reconciled. Click to unmark it.">R</button>`
    : `<button class="tick" data-state="${t.clr}" data-tick="${t.id}" ${a.closed ? "disabled" : ""}
        aria-label="${t.clr ? "Cleared. Click to unmark." : "Not cleared. Click to mark cleared."}">${t.clr ? icon("check") : ""}</button>`;
  const cat = t.split
    ? `<button class="cellbtn" data-split-open="${t.id}" title="${esc(t.split.map((l) => l.cat).join(", "))}">${catText(t)}</button>`
    : esc(t.cat);
  const on = state.sel === t.id;
  return `<tr data-id="${t.id}" class="${t.hand ? "hand" : ""}" aria-selected="${on}" tabindex="${on ? 0 : -1}">
    <td class="col-clr">${tick}</td><td>${fmtDate(t.date)}</td><td>${esc(t.num)}</td>
    <td class="clip" title="${esc(t.payee)}${t.bank ? `&#10;Bank’s description: ${esc(t.bank)}` : ""}">${t.unrev ? dlMark(t) : ""}${esc(t.payee)}</td>
    <td class="clip${isXfer(t.cat) && !t.split ? " xfer" : ""}" title="${esc(catText(t))}">${cat}</td>
    <td class="num">${t.amt < 0 ? money(-t.amt) : ""}</td><td class="num">${t.amt > 0 ? money(t.amt) : ""}</td>
    <td class="num bal${run < 0 && !card ? " neg" : ""}">${money(run)}</td></tr>`;
}

/* ---------- editing ---------- */

function draftFrom(t) {
  return { id: t.id, date: mdY(t.date), num: t.num, payee: t.payee, cat: t.cat, split: t.split && t.split.map((l) => ({ ...l })),
    out: t.amt < 0 ? money(-t.amt) : "", in: t.amt > 0 ? money(t.amt) : "", clr: t.clr };
}

function editRows(a) {
  const d = state.edit.draft;
  const [outL, inL] = labels(a);
  const field = (name, label, extra = "") =>
    `<input class="field${name === "out" || name === "in" ? " num" : ""}" name="${name}" value="${esc(d[name] || "")}"
      aria-label="${label}" autocomplete="off" ${extra}>`;
  const tick = d.clr === "R" ? `<span class="tick" data-state="R">R</span>`
    : `<span class="tick" data-state="${d.clr || ""}">${d.clr ? icon("check") : ""}</span>`;
  return `<tr class="editing" data-id="${state.edit.id}">
    <td class="col-clr">${tick}</td>
    <td>${field("date", "Date", 'aria-describedby="edit-hint" data-datekeys')}</td>
    <td>${field("num", "Check number", 'inputmode="numeric"')}</td>
    <td>${field("payee", "Payee", 'list="payee-list"')}</td>
    <td>${d.split
      ? `<button class="cellbtn" data-split-edit>Split (${d.split.length}) · edit…</button>`
      : field("cat", "Category", 'list="cat-list"')}</td>
    <td>${field("out", outL, 'inputmode="decimal"')}</td>
    <td>${field("in", inL, 'inputmode="decimal"')}</td>
    <td class="bal"></td></tr>
  <tr class="editbar"><td colspan="7"><div class="editbar-in">
      <span class="err" role="alert">${esc(state.edit.error || "")}</span>
      <span class="hint" id="edit-hint" ${state.edit.error ? "hidden" : ""}>Return saves, Esc cancels. In the date: t is today, + and − move a day.</span>
      <span class="actions"><button class="btn" data-split-edit>Split…</button>
        <button class="btn" data-cancel>Cancel</button><button class="btn primary" data-save>Save</button></span>
    </div></td><td class="bal"></td></tr>`;
}

function readDraft() {
  if (!state.edit) return;
  for (const el of $$(".editing input")) state.edit.draft[el.name] = el.value;
}

function draftAmount(d) {
  const o = parseAmount(d.out || ""), i = parseAmount(d.in || "");
  return { o, i, amt: i - o };
}

function startEdit(id) {
  const a = cur();
  if (a.closed) return say("This account is closed. Click Reopen account above to make changes.");
  if (blockedByEdit()) return;
  if (id === "new") {
    state.edit = { id: "new", draft: { id: "new", date: mdY(D.today), num: "", payee: "", cat: "", split: null, out: "", in: "", clr: "" } };
  } else {
    const t = a.txns.find((x) => x.id === id);
    if (!t) return;
    state.sel = id;
    state.edit = { id, draft: draftFrom(t) };
  }
  state.msg = null;
  renderAll({ focusField: "date" });
}

function cancelEdit() {
  const id = state.edit?.id;
  state.edit = null;
  renderAll({ focusRow: id !== "new" });
}

function fail(msg, field) {
  state.edit.error = msg;
  renderRows();
  $(".editbar")?.scrollIntoView({ block: "nearest" });
  focusField(field);
  if (field) $(`.editing [name="${field}"]`)?.setAttribute("aria-invalid", "true");
}

function saveEdit() {
  readDraft();
  const a = cur();
  const d = state.edit.draft;
  const [outL, inL] = labels(a);
  const date = parseDate(d.date);
  if (!date) return fail("Type the date as month/day/year, for example 12/10/2026.", "date");
  if (!d.payee.trim()) return fail("Type who the payee is.", "payee");
  const { o, i, amt } = draftAmount(d);
  if (Number.isNaN(o)) return fail(`Type the ${outL.toLowerCase()} as a number, for example 68.40.`, "out");
  if (Number.isNaN(i)) return fail(`Type the ${inL.toLowerCase()} as a number, for example 68.40.`, "in");
  if (o && i) return fail(`Use either ${outL} or ${inL}, not both.`, "out");
  if (!amt) return fail(`Type an amount under ${outL} or ${inL}.`, "out");
  if (d.split) {
    const sum = d.split.reduce((s, l) => s + l.amt, 0);
    if (sum !== amt) return fail(`The split lines add up to ${money(Math.abs(sum))}, but the amount is ${money(Math.abs(amt))}. Open Split… to fix it.`, null);
  }
  const cat = (d.cat || "").trim();
  if (!d.split && isXfer(cat)) {
    const target = acctByName(cat.slice(10));
    if (!target || target === a) return fail(`There is no other account called “${cat.slice(10)}”. Choose one from the list.`, "cat");
    if (target.closed) return fail(`${target.name} is closed. Reopen it first, or choose another account.`, "cat");
  }
  pushUndo(state.edit.id === "new" ? `adding “${d.payee.trim()}”` : `the change to “${d.payee.trim()}”`);
  let t;
  if (state.edit.id === "new") {
    t = { id: ++seq, clr: "", hand: true, link: null, memo: "" };
    a.txns.push(t);
  } else {
    t = a.txns.find((x) => x.id === state.edit.id);
  }
  delete t.unrev;
  Object.assign(t, { date, num: d.num.trim(), payee: d.payee.trim(), cat: d.split ? "" : cat, split: d.split, amt });
  syncTransfer(a, t);
  sortTxns(a);
  const isNew = state.edit.id === "new";
  state.edit = null;
  state.sel = t.id;
  state.msg = { text: `${isNew ? "Added" : "Saved"} “${t.payee}”, ${money(Math.abs(amt))}.`, undo: true };
  renderAll({ focusRow: true });
}

function autofill(payee) {
  const d = state.edit?.draft;
  if (!d || d.id !== "new") return;
  readDraft();
  if (d.cat || d.out || d.in || d.split) return;
  let last = null;
  for (const a of [cur(), ...D.accounts.filter((x) => x !== cur())])
    for (const t of a.txns) if (t.payee.toLowerCase() === payee.trim().toLowerCase() && (!last || t.date >= last.date)) last = t;
  if (!last) return;
  Object.assign(d, { payee: last.payee, cat: last.cat, split: last.split && last.split.map((l) => ({ ...l })),
    out: last.amt < 0 ? money(-last.amt) : "", in: last.amt > 0 ? money(last.amt) : "" });
  state.edit.error = "";
  renderRows(true);
  $(".hint").textContent = `Filled in from your last “${last.payee}” transaction. Change anything that differs.`;
  focusField(last.amt < 0 ? "out" : "in");
}

function focusField(name) {
  const el = name && $(`.editing [name="${name}"]`);
  if (el) { el.focus(); el.select(); }
}

/* ---------- split window ---------- */

const dlg = () => $("#split-dlg");
let splitLines = [];
let splitSign = -1;

function openSplit() {
  readDraft();
  const d = state.edit.draft;
  const { amt } = draftAmount(d);
  const total = Number.isNaN(amt) ? 0 : amt;
  splitSign = total > 0 || (d.in && !d.out) ? 1 : -1;
  splitLines = d.split ? d.split.map((l) => ({ ...l })) : [{ cat: d.cat || "", memo: "", amt: total }, { cat: "", memo: "", amt: 0 }];
  renderSplit(total);
  dlg().showModal();
  $("#split-dlg input")?.focus();
}

function splitTotal() { return Number(dlg().dataset.total); }

function renderSplit(total) {
  const d = state.edit.draft;
  const kind = splitSign < 0 ? labels(cur())[0].toLowerCase() : labels(cur())[1].toLowerCase();
  dlg().dataset.total = total;
  dlg().innerHTML = `<form method="dialog">
    <header><h2 id="split-title">Split “${esc(d.payee || "New transaction")}”</h2>
      <p>Spread this ${kind} across several categories. The lines must add up to the amount.</p></header>
    <table class="split-lines"><colgroup><col style="width:42%"><col><col style="width:140px"><col style="width:52px"></colgroup>
      <thead><tr><th scope="col">Category</th><th scope="col">Memo</th><th scope="col" class="num">Amount</th><th scope="col"><span class="sr">Remove</span></th></tr></thead>
      <tbody>${splitLines.map((l, n) => `<tr>
        <td><input class="field" data-line="${n}" name="cat" value="${esc(l.cat)}" list="cat-list" aria-label="Line ${n + 1} category" autocomplete="off"></td>
        <td><input class="field" data-line="${n}" name="memo" value="${esc(l.memo)}" aria-label="Line ${n + 1} memo" autocomplete="off"></td>
        <td><input class="field num" data-line="${n}" name="amt" value="${esc(l.raw ?? (l.amt ? money(l.amt * splitSign) : ""))}" inputmode="decimal" aria-label="Line ${n + 1} amount" autocomplete="off"></td>
        <td><button type="button" class="iconbtn" data-remove-line="${n}" aria-label="Remove line ${n + 1}" ${splitLines.length < 2 ? "disabled" : ""}>${icon("x")}</button></td></tr>`).join("")}
      </tbody></table>
    <div class="split-add"><button type="button" class="btn" data-add-line>${icon("plus")} Add line</button></div>
    <dl class="split-sum" aria-live="polite"></dl>
    <footer><button type="button" class="btn" data-adjust hidden></button><span class="end"></span>
      <button type="button" class="btn" data-split-cancel>Cancel</button>
      <button type="button" class="btn primary" data-split-done>Done</button></footer></form>`;
  updateSplitSum();
}

function addSplitLine() {
  readSplit();
  splitLines.push({ cat: "", memo: "", amt: 0 });
  renderSplit(splitTotal());
  $$("#split-dlg input[name=cat]").at(-1).focus();
}

function readSplit() {
  for (const el of $$("#split-dlg input")) {
    const l = splitLines[+el.dataset.line];
    if (el.name === "amt") { const v = parseAmount(el.value); l.amt = Number.isNaN(v) ? NaN : v * splitSign; l.raw = el.value; }
    else l[el.name] = el.value;
  }
}

function updateSplitSum() {
  readSplit();
  const total = splitTotal();
  const bad = splitLines.some((l) => Number.isNaN(l.amt));
  const sum = splitLines.reduce((s, l) => s + (Number.isNaN(l.amt) ? 0 : l.amt), 0);
  const left = total - sum;
  $(".split-sum").innerHTML = `<dt>Amount</dt><dd class="num">${money(Math.abs(total))}</dd>
    <dt>Lines add up to</dt><dd class="num">${money(sum * splitSign)}</dd>
    <dt>Left to assign</dt><dd class="num${left ? " off" : ""}">${money(left * splitSign)}</dd>
    ${bad ? `<dt class="off wide">One of the amounts is not a number.</dt>` : ""}`;
  const adj = $("[data-adjust]");
  adj.hidden = !left || bad || !sum;
  adj.textContent = `Make the amount ${money(Math.abs(sum))}`;
  $("[data-split-done]").disabled = !!left || bad;
}

function closeSplit(apply) {
  if (apply) {
    readSplit();
    const lines = splitLines.filter((l) => l.cat.trim() || l.memo.trim() || l.amt);
    const d = state.edit.draft;
    const total = splitTotal();
    if (lines.length <= 1) { d.split = null; d.cat = lines[0]?.cat.trim() || d.cat; }
    else d.split = lines.map((l) => ({ cat: l.cat.trim(), memo: l.memo.trim(), amt: l.amt }));
    readDraft();
    d.out = total < 0 ? money(-total) : "";
    d.in = total > 0 ? money(total) : "";
    state.edit.error = "";
  }
  dlg().close();
  renderRows(true);
  $(".editbar [data-save]")?.focus();
}

/* ---------- actions ---------- */

const EDITING = "Save or cancel the transaction you are editing first.";
const blockedByEdit = () => !!state.edit && (say(EDITING), true);

function say(text, undoable = false) {
  state.msg = { text, undo: undoable };
  if (state.edit) renderAll({ focusField: document.activeElement?.closest(".editing") ? document.activeElement.name : "date" });
  else renderAll({ focusRow: true });
}

function deleteSelected() {
  const a = cur();
  const t = a.txns.find((x) => x.id === state.sel);
  if (!t || a.closed) return;
  pushUndo(`deleting “${t.payee}”, ${money(Math.abs(t.amt))}`);
  const cp = findLinked(t.link, t.id);
  if (cp) cp.a.txns.splice(cp.a.txns.indexOf(cp.t), 1);
  const vis = a.txns.filter((x) => inFilter(x, state.filters));
  const next = vis[vis.indexOf(t) + 1] || vis[vis.indexOf(t) - 1];
  a.txns.splice(a.txns.indexOf(t), 1);
  state.sel = next ? next.id : null;
  say(`Deleted “${t.payee}”, ${money(Math.abs(t.amt))}${cp ? `, and its transfer in ${cp.a.name}` : ""}.${t.clr === "R" ? " It had been reconciled, so the reconciled balance changed by that much." : ""}`, true);
}

// Quicken's Duplicate Transaction (Cmd-D): a new, uncleared copy on the same date, opened for editing.
function duplicateSelected() {
  const a = cur();
  const t = a.txns.find((x) => x.id === state.sel);
  if (!t || a.closed) return;
  pushUndo(`duplicating “${t.payee}”`);
  const c = { ...t, id: ++seq, clr: "", hand: true, link: null, num: "", split: t.split && t.split.map((l) => ({ ...l })) };
  delete c.unrev; delete c.dl;
  a.txns.push(c);
  syncTransfer(a, c);
  sortTxns(a);
  state.sel = c.id;
  startEdit(c.id);
  say(`Duplicated “${t.payee}”, ${money(Math.abs(t.amt))}.`, true);
}

function moveSel(step) {
  const vis = cur().txns.filter((t) => inFilter(t, state.filters));
  if (!vis.length) return;
  const i = vis.findIndex((t) => t.id === state.sel);
  const n = i < 0 ? (step > 0 ? 0 : vis.length - 1) : Math.min(vis.length - 1, Math.max(0, i + step));
  state.sel = vis[n].id;
  renderAll({ focusRow: true });
}

function renderPlaceholder(title, ticket) {
  $("#sheet").innerHTML = `<div class="placeholder"><h2>${title}</h2><p>This screen is designed in ticket ${ticket}.</p></div>`;
}

function renderNoAccounts() {
  $("#sheet").innerHTML = `<div class="placeholder"><h2>No accounts yet</h2>
    <p>Add an account and type in its balance, or bring one in from a file downloaded from your bank.</p>
    <div class="gate-row center"><button class="btn primary" data-new-acct>${icon("plus")} Add account…</button>
      <button class="btn" data-act="import">Import Bank File…</button></div></div>`;
}

function setLook(look) {
  document.documentElement.dataset.look = look;
  $$(".seg button").forEach((b) => b.setAttribute("aria-pressed", b.dataset.look === look));
  try { localStorage.setItem("look", look); } catch {}
}

// The account views need an account: without one they show the first open one, or "empty" when there are none.
function pickView() {
  if (!["account", "reconcile", "empty"].includes(state.view)) return;
  if (!cur()) state.id = (D.accounts.find((a) => !a.hidden && !a.closed) || D.accounts[0])?.id ?? null;
  if (!state.id) state.view = "empty";
  else if (state.view === "empty") state.view = "account";
}

function renderAll(opts = {}) {
  if (!SAMPLE_MODE) D.today = localToday();
  pickView();
  renderSidebar();
  if (state.view === "empty") renderNoAccounts();
  else if (state.view === "account") renderRegister();
  else if (state.view === "bills") renderBills();
  else if (state.view === "reconcile") cur().recon ? renderReconcile() : ((state.view = "account"), renderRegister());
  else if (state.view === "reports") renderReports();
  else if (state.view === "settings") renderSettings();
  else renderPlaceholder("All Transactions", "03, after the single-account register");
  $("#payee-list").innerHTML = [...new Set(D.accounts.flatMap((a) => a.txns.map((t) => t.payee)))].sort()
    .map((p) => `<option value="${esc(p)}">`).join("");
  const xfers = D.accounts.filter((a) => a.id !== state.id && !a.closed).map((a) => `Transfer: ${a.name}`);
  $("#cat-list").innerHTML = [...D.categories, ...xfers].map((c) => `<option value="${esc(c)}">`).join("");
  if (state.edit) $(".editbar")?.scrollIntoView({ block: "nearest" });
  if (opts.focusField) focusField(opts.focusField);
  else if (opts.focusRow) $(`.register tr[data-id="${state.sel}"]`)?.focus();
  saveBook();
}

document.addEventListener("click", (e) => {
  const el = (s) => e.target.closest(s);
  const sp = el("[data-showpw]");
  if (sp) sp.closest("form").querySelectorAll("input[autocomplete$=password]").forEach((x) => { x.type = sp.checked ? "text" : "password"; });
  if (el("#gate")) return gateClick(el);
  if (el("#split-dlg")) {
    if (el("[data-add-line]")) addSplitLine();
    else if (el("[data-remove-line]")) { readSplit(); splitLines.splice(+el("[data-remove-line]").dataset.removeLine, 1); renderSplit(splitTotal()); }
    else if (el("[data-adjust]")) { readSplit(); renderSplit(splitLines.reduce((s, l) => s + l.amt, 0)); $("[data-split-done]").focus(); }
    else if (el("[data-split-done]")) closeSplit(true);
    else if (el("[data-split-cancel]")) closeSplit(false);
    return;
  }
  if (el("#form-dlg")) return importFormClick(el) || reconFormClick(el) || formClick(el);
  if (state.view === "bills" && billsClick(el)) return;
  if (state.view === "reconcile" && reconClick(el)) return;
  if (state.view === "reports" && reportsClick(el)) return;
  if (state.view === "settings" && settingsClick(el)) return;
  const look = el("[data-look]:not(html)");
  if (look) return setLook(look.dataset.look);
  if (el("[data-save]")) return saveEdit();
  if (el("[data-cancel]")) return cancelEdit();
  if (el("[data-split-edit]")) return openSplit();
  if (el("[data-undo]")) return undo(), renderAll({ focusRow: true });
  if (state.edit && (el("[data-acct]") || el("[data-new-acct]") || el("[data-view]") || el(".register tbody tr[data-id]:not(.editing)") || el("[data-new]") || el("[data-act]"))) {
    if (!el(".editing") && !el(".editbar")) return say(EDITING);
  }
  if (el("[data-new-acct]")) return openNewAccount();
  if (el("[data-toggle-hidden]")) { state.showHidden = !state.showHidden; return renderAll(); }
  const ac = el("[data-acct]");
  if (ac) { Object.assign(state, { view: "account", id: ac.dataset.acct, sel: null, msg: null, filters: { ...FILTERS } }); return renderAll(); }
  const view = el("[data-view]");
  if (view) { Object.assign(state, { view: view.dataset.view, msg: null }); return renderAll(); }
  if (el("[data-reopen]")) { pushUndo(`reopening ${cur().name}`); cur().closed = false; return say(`${cur().name} is open again.`, true); }
  if (el("[data-reset]")) { state.filters = { ...FILTERS }; return renderAll(); }
  if (state.view === "account" && importClick(el)) return;
  if (el("[data-new]")) return startEdit("new");
  const so = el("[data-split-open]");
  if (so) { startEdit(+so.dataset.splitOpen); return state.edit && openSplit(); }
  const act = el("[data-act]")?.dataset.act;
  if (act === "delete") return deleteSelected();
  if (act === "edit") return startEdit(state.sel);
  if (act === "split") { startEdit(state.sel); return state.edit && openSplit(); }
  if (act === "reconcile") return startReconcile();
  if (act === "schedule") return newReminder(cur().txns.find((t) => t.id === state.sel));
  if (act === "import") return openImportHelp();
  const unrec = el("[data-unrec]");
  if (unrec) {
    const t = cur().txns.find((x) => x.id === +unrec.dataset.unrec);
    pushUndo(`unmarking “${t.payee}” as reconciled`);
    t.clr = "c";
    state.sel = t.id;
    return say(`“${t.payee}” is no longer marked reconciled. It stays cleared, and the next reconcile will list it.`, true);
  }
  const tick = el("button.tick[data-tick]");
  if (tick) {
    const t = cur().txns.find((x) => x.id === +tick.dataset.tick);
    pushUndo(`the cleared mark on “${t.payee}”`);
    t.clr = t.clr ? "" : "c";
    state.sel = t.id;
    return renderAll();
  }
  const row = el(".register tbody tr[data-id]:not(.editing)");
  if (row) { state.sel = +row.dataset.id; renderAll({ focusRow: true }); }
});

document.addEventListener("dblclick", (e) => {
  const row = e.target.closest(".register tbody tr[data-id]:not(.editing)");
  if (row && !e.target.closest("button")) startEdit(+row.dataset.id);
});

document.addEventListener("input", (e) => {
  if (e.target.closest("#split-dlg")) return updateSplitSum();
  const f = e.target.dataset.filter;
  if (f === "q") { state.filters.q = e.target.value; renderRows(); }
  if (e.target.closest(".editing, #form-dlg")) e.target.removeAttribute("aria-invalid");
  if (e.target.closest("#form-dlg") && $("#form-dlg .form-err")) $("#form-dlg .form-err").textContent = "";
  if (e.target.name === "out" && e.target.value) $('.editing [name="in"]').value = "";
  if (e.target.name === "in" && e.target.value) $('.editing [name="out"]').value = "";
});

document.addEventListener("change", (e) => {
  if (e.target.closest("#form-dlg")) return accountFormChange(e.target);
  if (e.target.dataset.rep) return reportsChange(e.target);
  const f = e.target.dataset.filter;
  if (f && f !== "q") { state.filters[f] = e.target.value; renderAll(); $(`[data-filter="${f}"]`).focus(); }
  if (e.target.closest(".editing") && e.target.name === "payee") autofill(e.target.value);
});

$("#split-dlg").addEventListener("cancel", (e) => { e.preventDefault(); closeSplit(false); });

document.addEventListener("submit", (e) => {
  if (!e.target.closest("#form-dlg")) return;
  e.preventDefault();
  onFormSubmit?.(new FormData(e.target));
});

document.addEventListener("keydown", (e) => {
  if (gate) return;
  const mod = e.metaKey || e.ctrlKey;
  const k = e.key;
  const keyed = e.target.dataset?.datekeys !== undefined && !mod && dateKey(k, parseDate(e.target.value) || D.today);
  if (keyed) {
    e.preventDefault();
    e.target.value = mdY(keyed);
    if (e.target.dataset.rep) reportsChange(e.target);
    return;
  }
  if (fdlg().open) return;
  const id = mod ? KEYS[keyCombo(e)] : null;
  if (id) {
    // In the app the menu item has the same key and sends it to menuCommand itself.
    if (TAURI || (["undo", "redo"].includes(id) && isTyping())) return;
    e.preventDefault();
    return menuCommand(id);
  }
  if (dlg().open) {
    if (k === "Enter" && e.target.tagName === "INPUT") {
      e.preventDefault();
      if (!$("[data-split-done]").disabled) closeSplit(true);
    }
    return;
  }
  const inEdit = e.target.closest?.(".editing, .editbar");
  if (inEdit) {
    if (k === "Enter" && e.target.tagName === "INPUT") { e.preventDefault(); return saveEdit(); }
    if (k === "Escape") { e.preventDefault(); return cancelEdit(); }
    return;
  }
  if (state.view === "reconcile" && e.target.classList?.contains("rtick") && (k === "ArrowDown" || k === "ArrowUp")) {
    e.preventDefault();
    const ticks = $$(".rtick");
    return ticks[Math.min(ticks.length - 1, Math.max(0, ticks.indexOf(e.target) + (k === "ArrowDown" ? 1 : -1)))].focus();
  }
  if (["INPUT", "SELECT", "TEXTAREA"].includes(e.target.tagName)) {
    if (k === "Escape" && e.target.dataset.filter === "q") { e.target.value = ""; state.filters.q = ""; renderRows(); }
    return;
  }
  if (state.view !== "account" || (e.target.tagName === "BUTTON" && (!e.target.closest("tr") || !k.startsWith("Arrow")))) return;
  if (k === "ArrowDown" || k === "ArrowUp") { e.preventDefault(); return moveSel(k === "ArrowDown" ? 1 : -1); }
  if (k === "Enter" && state.sel != null) { e.preventDefault(); return startEdit(state.sel); }
  if ((k === "Delete" || k === "Backspace") && state.sel != null) { e.preventDefault(); return deleteSelected(); }
});

async function boot() {
  try {
    const saved = localStorage.getItem("look");
    if (saved) setLook(saved);
  } catch {}
  await loadBook();
  const band = $(".band .sample");
  if (saveBlocked) {
    Object.assign(band, { textContent: saveBlocked, className: "sample blocked" });
    band.setAttribute("role", "alert");
  } else if (!SAMPLE_MODE) band.textContent = "";
  initImport();
  initSettings();
  window.__TAURI__?.event.listen("menu", (e) => menuCommand(e.payload));
  if (location.hash === "#bills") state.view = "bills";
  if (SAMPLE_MODE) await sampleGates();
  renderAll();
  if (!SAMPLE_MODE && !saveBlocked) {
    if (D.setup) openSetup();
    else if (D.security.pwHash) openGate({ screen: "unlock" });
  }
  document.body.dataset.ready = "";
}
boot();
