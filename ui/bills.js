// Bills: Bill & Income Reminders (scheduled transactions), Mark as Paid / Skip, the reminder form, and the PAID stamp.
// Loaded before app.js; uses its globals at call time.

const REPEATS = [
  ["once", "Only once"], ["weekly", "Every week"], ["biweekly", "Every 2 weeks"], ["monthly", "Every month"],
  ["quarterly", "Every 3 months"], ["semiannual", "Every 6 months"], ["yearly", "Every year"],
];
const repeatText = (k) => REPEATS.find(([v]) => v === k)[1];

function initBills() {
  D.reminders.forEach((r) => {
    r.id = ++seq;
    r.split = r.split ? r.split.map(([cat, memo, amt]) => ({ cat, memo, amt })) : null;
  });
  D.entered = D.entered.map((e) => {
    const t = acct(e.acct).txns.find((x) => x.payee === e.payee && x.date === e.date);
    return { id: ++seq, payee: e.payee, acct: e.acct, date: e.date, amt: t.amt, txnId: t.id };
  });
}

function addMonths(iso, n) {
  const [y, m, d] = iso.split("-").map(Number);
  const last = new Date(Date.UTC(y, m - 1 + n + 1, 0)).getUTCDate();
  return isoOf(new Date(Date.UTC(y, m - 1 + n, Math.min(d, last))));
}
function advance(iso, rep) {
  return { weekly: addDays(iso, 7), biweekly: addDays(iso, 14), monthly: addMonths(iso, 1), quarterly: addMonths(iso, 3),
    semiannual: addMonths(iso, 6), yearly: addMonths(iso, 12) }[rep];
}
const daysFrom = (iso) => Math.round((Date.parse(iso) - Date.parse(D.today)) / 864e5);
const dueCount = () => D.reminders.filter((r) => r.amt < 0 && daysFrom(r.next) <= 7).length;
const remCat = (r) => (r.split ? `Split (${r.split.length})` : r.cat || "No category");

function status(r) {
  const n = daysFrom(r.next);
  if (n < 0) return `<span class="st late">${icon("alert")}${-n} day${n === -1 ? "" : "s"} late</span>`;
  if (n === 0) return `<span class="st soon">${icon("clock")}Due today</span>`;
  if (n <= 7) return `<span class="st soon">${icon("clock")}${n === 1 ? "Due tomorrow" : `Due in ${n} days`}</span>`;
  return `<span class="st later">In ${n} days</span>`;
}

function renderBills() {
  const t = D.today;
  const rs = [...D.reminders].sort((a, b) => (a.next < b.next ? -1 : a.next > b.next ? 1 : a.id - b.id));
  const sections = [
    ["Late", rs.filter((r) => r.next < t)],
    ["Due in the next 7 days", rs.filter((r) => r.next >= t && daysFrom(r.next) <= 7)],
    ["Due in the next 30 days", rs.filter((r) => daysFrom(r.next) > 7 && daysFrom(r.next) <= 30)],
    ["Later", rs.filter((r) => daysFrom(r.next) > 30)],
  ];
  const next30 = rs.filter((r) => daysFrom(r.next) <= 30);
  const billsSum = next30.filter((r) => r.amt < 0).reduce((s, r) => s - r.amt, 0);
  const incSum = next30.filter((r) => r.amt > 0).reduce((s, r) => s + r.amt, 0);
  const entered = D.entered.filter((e) => e.date.slice(0, 7) === t.slice(0, 7)).sort((a, b) => (a.date < b.date ? 1 : -1));

  const head = (title, n) => `<tr class="sect"><td colspan="5"><h2 class="label">${title} <span class="count">${n}</span></h2></td></tr>`;
  const sub = (r) => [repeatText(r.repeat), remCat(r), acct(r.acct)?.name].filter(Boolean).map(esc).join(" · ");
  const row = (r) => `<tr data-rid="${r.id}" class="${r.next < t ? "is-late" : ""}">
      <td class="due">${dayName(r.next)}</td>
      <td class="who"><div class="clip">${esc(r.payee)}</div><div class="what">${sub(r)}</div></td>
      <td class="num amt">${r.amt > 0 ? "+" : ""}${money(Math.abs(r.amt))}</td>
      <td class="stcell">${status(r)}</td>
      <td class="acts"><button class="btn sm" data-enter="${r.id}" aria-label="Mark ${esc(r.payee)} as paid">Mark as Paid…</button>
        <button class="btn sm" data-skip="${r.id}" aria-label="Skip this ${esc(r.payee)} reminder">Skip</button>
        <button class="btn sm quiet" data-edit-rem="${r.id}" aria-label="Edit the ${esc(r.payee)} series">Edit Series…</button></td></tr>`;
  const done = (e) => {
    const land = e.fresh; delete e.fresh;
    const word = e.amt > 0 ? "Received" : "Paid";
    return `<tr class="entered" data-eid="${e.id}">
      <td class="due">${dayName(e.date)}</td>
      <td class="who"><div class="clip">${esc(e.payee)}</div><div class="what">${esc(acct(e.acct)?.name || "")}</div></td>
      <td class="num amt">${e.amt > 0 ? "+" : ""}${money(Math.abs(e.amt))}</td>
      <td class="stcell"><span class="stamp${land ? " land" : ""}" role="img" aria-label="${word} ${dayName(e.date)}">${word} ${dayName(e.date)}</span></td>
      <td class="acts"><button class="linkbtn" data-goto="${e.id}">Show in register</button></td></tr>`;
  };
  const body = sections.filter(([, list]) => list.length).map(([title, list]) => head(title, list.length) + list.map(row).join("")).join("")
    + (entered.length ? head("Paid this month", entered.length) + entered.map(done).join("") : "");

  $("#sheet").innerHTML = `
    <header class="sheet-head">
      <div><h1>Bills</h1><div class="sub">Bill &amp; Income Reminders, soonest first</div></div>
      <div class="headbal"><b class="num">$${money(billsSum)}</b><span>Bills in the next 30 days · income ${money(incSum)}</span></div>
    </header>
    <div class="table-wrap">
      <table class="register bills" aria-label="Bill and income reminders">
        <colgroup><col style="width:136px"><col><col style="width:124px"><col style="width:168px"><col style="width:262px"></colgroup>
        <thead><tr><th scope="col">Due</th><th scope="col">Payee</th><th scope="col" class="num">Amount</th><th scope="col">Status</th>
          <th scope="col"><span class="sr">Actions</span></th></tr></thead>
        <tbody>${body || `<tr class="empty"><td colspan="5">No reminders are scheduled. Use New Reminder… to add one.</td></tr>`}</tbody>
      </table>
    </div>
    <footer class="toolbar" aria-label="Bills actions">
      <button class="btn primary" data-new-rem>${icon("plus")} New Reminder…</button>
      <span class="msg" role="status" aria-live="polite">${msgHTML()}</span>
    </footer>`;
}

/* ---------- forms in #form-dlg ---------- */

let onFormSubmit = null;
let editingRem = null;
const fdlg = () => $("#form-dlg");
const acctOptions = (selId) => D.accounts.filter((a) => !a.closed || a.id === selId)
  .map((a) => `<option value="${a.id}"${a.id === selId ? " selected" : ""}>${esc(a.name)}</option>`).join("");
const selectBox = (name, opts, label) =>
  `<span class="control select wide"><select name="${name}" id="f-${name}" ${label ? `aria-label="${label}"` : ""}>${opts}</select>${icon("down")}</span>`;

function openForm(html, submit) {
  fdlg().innerHTML = `<form novalidate>${html}</form>`;
  onFormSubmit = submit;
  fdlg().showModal();
  const first = $("#form-dlg input:not([type=radio]):not([readonly]), #form-dlg select");
  first?.focus();
  first?.select?.();
}
function formFail(msg, field) {
  $("#form-dlg .form-err").textContent = msg;
  $$("#form-dlg [aria-invalid]").forEach((x) => x.removeAttribute("aria-invalid"));
  const el = field && $(`#form-dlg [name="${field}"]`);
  if (el) { el.setAttribute("aria-invalid", "true"); el.focus(); el.select?.(); }
}
function closeForm() { fdlg().close(); onFormSubmit = null; }

function openEnter(rid) {
  const r = D.reminders.find((x) => x.id === rid);
  const income = r.amt > 0;
  const date = r.next < D.today ? D.today : r.next;
  openForm(`
    <header><h2 id="form-title">Mark as Paid: ${esc(r.payee)}</h2>
      <p>Records it in the register. Change anything that is different this time.</p></header>
    <div class="form-grid">
      <label for="f-date">Date</label><input class="field short" id="f-date" name="date" value="${mdY(date)}" data-datekeys autocomplete="off">
      <label for="f-amt">Amount</label>
      <div><input class="field short num" id="f-amt" name="amt" value="${money(Math.abs(r.amt))}" inputmode="decimal" autocomplete="off" ${r.split ? "readonly" : ""}>
        ${r.split ? `<p class="form-note">This bill is split (${r.split.length} lines). Change the lines in the register after entering it.</p>`
          : `<label class="check"><input type="checkbox" name="future"> Use this amount for future ${income ? "deposits" : "bills"} too</label>`}</div>
      <label for="f-acct">${income ? "Into account" : "From account"}</label>${selectBox("acct", acctOptions(r.acct))}
      <label for="f-cat">Category</label>${r.split ? `<span class="form-static">Split (${r.split.length})</span>`
        : `<input class="field" id="f-cat" name="cat" value="${esc(r.cat)}" list="cat-list" autocomplete="off">`}
    </div>
    <p class="form-err" role="alert"></p>
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel>Cancel</button>
      <button type="submit" class="btn primary">Mark as Paid</button></footer>`,
  (f) => {
    const date = parseDate(f.get("date"));
    if (!date) return formFail("Type the date as month/day/year, for example 12/10/2026.", "date");
    const mag = r.split ? Math.abs(r.amt) : parseAmount(f.get("amt"));
    if (Number.isNaN(mag) || mag <= 0) return formFail("Type the amount, for example 68.40.", "amt");
    const a = acct(f.get("acct"));
    const cat = r.split ? "" : (f.get("cat") || "").trim();
    if (isXfer(cat) && (!acctByName(cat.slice(10)) || acctByName(cat.slice(10)) === a))
      return formFail(`There is no other account called “${cat.slice(10)}”. Choose one from the list.`, "cat");
    const amt = income ? mag : -mag;
    pushUndo(`marking “${r.payee}” as paid`);
    const t = { id: ++seq, date, num: "", payee: r.payee, cat, split: r.split && r.split.map((l) => ({ ...l })), amt, clr: "", hand: false, link: null, memo: "" };
    a.txns.push(t);
    syncTransfer(a, t);
    sortTxns(a);
    D.entered.push({ id: ++seq, payee: r.payee, acct: a.id, date, amt, txnId: t.id, fresh: true });
    if (f.get("future")) r.amt = amt;
    if (r.repeat === "once") D.reminders.splice(D.reminders.indexOf(r), 1);
    else r.next = advance(r.next, r.repeat);
    closeForm();
    sayBills(`Marked “${r.payee}” as paid, ${money(mag)}, in ${a.name}.` + (r.repeat === "once" ? "" : ` Next due ${dayName(r.next)}.`));
  });
}

function skip(rid) {
  const r = D.reminders.find((x) => x.id === rid);
  pushUndo(`skipping “${r.payee}”`);
  const was = r.next;
  if (r.repeat === "once") D.reminders.splice(D.reminders.indexOf(r), 1);
  else r.next = advance(r.next, r.repeat);
  sayBills(`Skipped “${r.payee}” due ${dayName(was)}.` + (r.repeat === "once" ? "" : ` Next due ${dayName(r.next)}.`));
}

function sayBills(text) {
  state.msg = { text, undo: true };
  renderAll();
  ($(".bills [data-enter]") || $("[data-new-rem]"))?.focus();
}

function openReminder(r, fromRegister = false) {
  const isNew = !D.reminders.includes(r);
  editingRem = r;
  const income = r.amt > 0;
  const radio = (v, text, on) => `<label class="seg-opt"><input type="radio" name="kind" value="${v}"${on ? " checked" : ""}><span>${text}</span></label>`;
  openForm(`
    <header><h2 id="form-title">${isNew ? "New Reminder" : `Edit Series: ${esc(r.payee)}`}</h2>
      <p>${isNew ? "A bill or income that repeats. It shows in Bills until you mark it as paid or skip it." : "Changes apply from the next due date."}</p></header>
    <div class="form-grid">
      <span class="lbl" id="kind-l">This is</span>
      <div class="seg-radio" role="radiogroup" aria-labelledby="kind-l">${radio("bill", "A bill (money out)", !income)}${radio("income", "Income (money in)", income)}</div>
      <label for="f-payee">Payee</label><input class="field" id="f-payee" name="payee" value="${esc(r.payee)}" list="payee-list" autocomplete="off">
      <label for="f-amt">Amount</label>
      <div><input class="field short num" id="f-amt" name="amt" value="${r.amt ? money(Math.abs(r.amt)) : ""}" inputmode="decimal" autocomplete="off" ${r.split ? "readonly" : ""}>
        ${r.split ? `<p class="form-note">Split into ${r.split.length} lines; the amount is their total.</p>` : ""}</div>
      <label for="f-acct">Account</label>${selectBox("acct", acctOptions(r.acct))}
      <label for="f-cat">Category</label>${r.split ? `<span class="form-static">Split (${r.split.length})</span>`
        : `<input class="field" id="f-cat" name="cat" value="${esc(r.cat)}" list="cat-list" autocomplete="off">`}
      <label for="f-repeat">Repeats</label>${selectBox("repeat", REPEATS.map(([v, t]) => `<option value="${v}"${v === r.repeat ? " selected" : ""}>${t}</option>`).join(""))}
      <label for="f-next">Next due</label><input class="field short" id="f-next" name="next" value="${mdY(r.next)}" data-datekeys autocomplete="off">
    </div>
    <p class="form-err" role="alert"></p>
    <footer>${isNew ? "" : `<button type="button" class="btn danger" data-del-rem>Delete Reminder</button>`}<span class="end"></span>
      <button type="button" class="btn" data-form-cancel>Cancel</button><button type="submit" class="btn primary">Save Reminder</button></footer>`,
  (f) => {
    const payee = (f.get("payee") || "").trim();
    if (!payee) return formFail("Type who the payee is.", "payee");
    const mag = r.split ? Math.abs(r.amt) : parseAmount(f.get("amt"));
    if (Number.isNaN(mag) || mag <= 0) return formFail("Type the amount, for example 68.40.", "amt");
    const next = parseDate(f.get("next"));
    if (!next) return formFail("Type the next due date as month/day/year, for example 1/15/2027.", "next");
    const cat = r.split ? "" : (f.get("cat") || "").trim();
    const a = acct(f.get("acct"));
    if (isXfer(cat) && (!acctByName(cat.slice(10)) || acctByName(cat.slice(10)) === a))
      return formFail(`There is no other account called “${cat.slice(10)}”. Choose one from the list.`, "cat");
    pushUndo(`${isNew ? "adding" : "the change to"} the reminder for “${payee}”`);
    Object.assign(r, { payee, amt: f.get("kind") === "income" ? mag : -mag, acct: a.id, cat, repeat: f.get("repeat"), next });
    if (isNew) D.reminders.push(r);
    closeForm();
    state.msg = { text: `${isNew ? "Added a reminder" : "Saved the reminder"} for “${payee}”, next due ${dayName(next)}.`, undo: true };
    renderAll();
    if (!fromRegister) $(`.bills tr[data-rid="${r.id}"] [data-edit-rem]`)?.focus();
  });
}

function newReminder(fromTxn) {
  const base = { id: ++seq, payee: "", amt: 0, acct: state.view === "account" ? state.id : "chk", cat: "", repeat: "monthly", next: addMonths(D.today, 1), split: null };
  if (fromTxn) Object.assign(base, { payee: fromTxn.payee, amt: fromTxn.amt, cat: fromTxn.cat,
    split: fromTxn.split && fromTxn.split.map((l) => ({ ...l })), next: addMonths(fromTxn.date, 1) });
  openReminder(base, !!fromTxn);
}

function billsClick(el) {
  const n = (s, k) => +el(s).dataset[k];
  if (el("[data-enter]")) return openEnter(n("[data-enter]", "enter")), true;
  if (el("[data-skip]")) return skip(n("[data-skip]", "skip")), true;
  if (el("[data-edit-rem]")) return openReminder(D.reminders.find((r) => r.id === n("[data-edit-rem]", "editRem"))), true;
  if (el("[data-new-rem]")) return newReminder(), true;
  if (el("[data-goto]")) {
    const e = D.entered.find((x) => x.id === n("[data-goto]", "goto"));
    Object.assign(state, { view: "account", id: e.acct, sel: e.txnId, msg: null, filters: { ...FILTERS } });
    renderAll({ focusRow: true });
    return true;
  }
  return false;
}

function formClick(el) {
  if (el("[data-form-cancel]")) return closeForm();
  if (el("[data-del-rem]")) {
    const payee = $("#f-payee").value || "this payee";
    const r = editingRem;
    pushUndo(`deleting the reminder for “${payee}”`);
    if (D.reminders.includes(r)) D.reminders.splice(D.reminders.indexOf(r), 1);
    closeForm();
    state.msg = { text: `Deleted the reminder for “${payee}”.`, undo: true };
    renderAll();
    $("[data-new-rem]")?.focus();
  }
}
