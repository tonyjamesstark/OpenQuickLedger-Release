// File import (ticket 07): bank downloads as QFX/OFX or CSV. As in Quicken for Mac there is no accept step: downloads go
// straight into the register. One that matches a transaction typed by hand keeps what was typed; the rest are marked New.
let dlSeq = 0;

const toCents = (s) => {
  const m = String(s).replace(/[$,\s"]/g, "").match(/^(-?)(\d*)(?:\.(\d{1,2}))?$/);
  if (!m || (!m[2] && !m[3])) return NaN;
  return (m[1] ? -1 : 1) * (Number(m[2] || 0) * 100 + Number((m[3] || "0").padEnd(2, "0")));
};
const payeeKey = (s) => s.toUpperCase().replace(/[^A-Z]/g, "");
const daysBetween = (a, b) => Math.round((Date.parse(b) - Date.parse(a)) / 864e5);

function parseQFX(text) {
  const tag = (s, name) => (s.match(new RegExp(`<${name}>([^<\\r\\n]*)`, "i")) || [])[1]?.trim() || "";
  const rows = [];
  let bad = 0;
  for (const [, b] of text.matchAll(/<STMTTRN>([\s\S]*?)(?=<\/STMTTRN>|<STMTTRN>|<\/BANKTRANLIST>)/gi)) {
    const d = tag(b, "DTPOSTED");
    const date = /^\d{8}/.test(d) ? validDate(+d.slice(0, 4), +d.slice(4, 6), +d.slice(6, 8)) : null;
    const amt = toCents(tag(b, "TRNAMT"));
    const text = [tag(b, "NAME"), tag(b, "MEMO")].filter(Boolean).join(" ").replace(/&amp;/g, "&");
    if (!date || Number.isNaN(amt) || !tag(b, "FITID")) { bad++; continue; }
    rows.push({ date, amt, text, num: tag(b, "CHECKNUM"), fitid: tag(b, "FITID") });
  }
  const ledger = text.match(/<LEDGERBAL>[\s\S]*?<BALAMT>([^<\r\n]*)/i);
  const type = /<CCACCTFROM>/i.test(text) ? "card"
    : /^(SAVINGS|MONEYMRKT)$/i.test(tag(text, "ACCTTYPE")) ? "savings" : "checking";
  const acctNo = tag(text, "ACCTID").replace(/\D/g, "").slice(-4);
  return { acctNo, rows, bad, type, ledger: ledger ? toCents(ledger[1]) : null };
}

function csvRows(text) {
  const out = [];
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim()) continue;
    const cells = [];
    let cell = "", q = false;
    for (let i = 0; i < line.length; i++) {
      const c = line[i];
      if (q) { if (c === '"' && line[i + 1] === '"') { cell += '"'; i++; } else if (c === '"') q = false; else cell += c; }
      else if (c === '"') q = true;
      else if (c === ",") { cells.push(cell.trim()); cell = ""; }
      else cell += c;
    }
    out.push([...cells, cell.trim()]);
  }
  return out;
}

function parseCSV(text) {
  const lines = csvRows(text);
  const h = lines.findIndex((r) => r.some((c) => /^(posted )?date$/i.test(c)) && r.some((c) => /^amount$/i.test(c)));
  if (h < 0) return null;
  const col = (re) => lines[h].findIndex((c) => re.test(c));
  const [dateCol, textCol, amtCol, refCol, numCol, balCol] = [col(/^(posted )?date$/i), col(/^(description|payee)$/i),
    col(/^amount$/i), col(/^reference/i), col(/^(check|num)/i), col(/^running bal/i)];
  if (textCol < 0) return null;
  const rows = [], seen = {}, bals = [];
  let bad = 0;
  for (const r of lines.slice(h + 1)) {
    const date = parseDate(r[dateCol] || "");
    const bal = balCol >= 0 ? toCents(r[balCol] || "") : NaN;
    if (date && !Number.isNaN(bal)) bals.push({ date, bal });
    if (!r[amtCol] && /^beginning balance/i.test(r[textCol] || "")) continue;
    const amt = toCents(r[amtCol] || "");
    if (!date || Number.isNaN(amt)) { bad++; continue; }
    const base = r[refCol] || `${date}|${amt}|${r[textCol]}`;
    seen[base] = (seen[base] || 0) + 1;
    rows.push({ date, amt, text: r[textCol], num: numCol >= 0 ? r[numCol] : "", fitid: `csv:${base}#${seen[base]}` });
  }
  // The balance today is the running balance on the newest day: the first such row in a newest-first file, the last
  // in an oldest-first one.
  const newestFirst = bals.length > 1 && bals[0].date > bals[bals.length - 1].date;
  const latest = bals.reduce((m, b) => (b.date > m ? b.date : m), "");
  const onLatest = bals.filter((b) => b.date === latest);
  const ledger = onLatest.length ? onLatest[newestFirst ? 0 : onLatest.length - 1].bal : null;
  return { acctNo: "", rows, bad, type: null, ledger };
}

/* ---------- entry points ---------- */

function openImportHelp() {
  openForm(`
    <header><h2 id="form-title">Import a bank file</h2>
      <p>Brings in transactions downloaded from your bank’s website. Ones you already typed in are matched, not doubled.</p></header>
    <div class="dropzone"><span>Drag the file here, or</span>
      <button type="button" class="btn primary" data-imp-choose>Choose file…</button></div>
    <p class="form-note pad">At Bank of America: open the account, choose <b>Download</b>, pick the dates, and save it as a
      <b>Quicken</b> file (.qfx) or a <b>spreadsheet</b> (.csv). It goes to your Downloads folder.</p>
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel>Cancel</button></footer>`,
  () => {});
  $("[data-imp-choose]").focus();
}

async function importFiles(files) {
  if (fdlg().open) closeForm();
  if (files.length > 1) return importError("One file at a time", "Drop or choose one bank file, then the next one after it is done.");
  importFile(files[0].name, await files[0].text());
}

function importError(title, text) {
  openForm(`<header><h2 id="form-title">${esc(title)}</h2><p>${text}</p></header>
    <footer><span class="end"></span><button type="submit" class="btn primary">OK</button></footer>`, closeForm);
}

function importFile(file, text) {
  const name = `“${esc(file)}”`;
  const p = /<OFX>/i.test(text) ? parseQFX(text) : parseCSV(text);
  if (!p) {
    return /\.csv$/i.test(file)
      ? importError("Can’t read this spreadsheet", `${name} doesn’t have the columns a bank download has (a date, a description and an amount). Download it from the bank’s website again, as a spreadsheet (.csv) or a Quicken file (.qfx).`)
      : importError("Can’t import this file", `${name} isn’t a bank download OpenQuickLedger can read. On the bank’s website, download the transactions as a Quicken file (.qfx) or a spreadsheet (.csv), then import that.`);
  }
  if (!p.rows.length) {
    return importError("No transactions in this file", p.bad
      ? `None of the transactions in ${name} could be read. Download it from the bank’s website again; if it happens again, the file may be damaged.`
      : `${name} has no transactions in it. Check the dates you picked on the bank’s website, then download it again.`);
  }
  const known = p.acctNo && D.accounts.find((a) => a.acctNo === p.acctNo);
  if (known && known.closed) {
    return importError("This account is closed",
      `${name} is for ${esc(known.name)}, which is closed. Open its register, choose Reopen account, then import again.`);
  }
  if (known) return importInto(known, p, file);
  const choices = D.accounts.filter((a) => !a.closed && !a.hidden && ["bank", "card"].includes(a.kind));
  // From a register, the file most likely belongs to it, unless the file and the account name different account
  // numbers; during setup, most likely to an account not added yet.
  const inRegister = !gate && state.view === "account" && choices.includes(cur()) && !(p.acctNo && cur().acctNo);
  const chosen = inRegister ? cur().id : p.acctNo || gate || !choices.length ? "new" : choices[0].id;
  const type = p.type || "checking";
  const option = (value, words) => `<option value="${value}"${value === chosen ? " selected" : ""}>${esc(words)}</option>`;
  const opts = choices.map((a) => option(a.id, a.name)).join("") + option("new", "A new account…");
  const bal = p.ledger == null ? "" : money(isOwed(type) ? -p.ledger : p.ledger);
  const bankTypes = ACCOUNT_TYPES.filter((t) => ["bank", "card"].includes(t.kind));
  openForm(`
    <header><h2 id="form-title">${choices.length ? "Which account is this file for?" : "Set up the account for this file"}
      </h2><p>${p.acctNo ? `${name} is for an account ending in ${p.acctNo}.`
        : `${name} doesn’t say which account it came from.`}</p></header>
    <div class="form-grid">
      ${choices.length ? `<label for="f-acct">Account</label>${selectBox("acct", opts)}`
        : `<input type="hidden" name="acct" value="new">`}
      <div class="form-sub" data-new-fields ${chosen === "new" ? "" : "hidden"}>${accountFields({ type, bal,
        types: bankTypes, name: p.acctNo ? `${typeOf(type).words} ending ${p.acctNo}` : "" })}</div>
    </div>
    <p class="form-err" role="alert"></p>
    ${p.acctNo ? `<p class="form-note pad">OpenQuickLedger will remember this next time.</p>` : ""}
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel>Cancel</button>
      <button type="submit" class="btn primary">Import ${p.rows.length} transaction${p.rows.length === 1 ? "" : "s"}</button></footer>`,
  (f) => {
    if (f.get("acct") !== "new") { closeForm(); return importInto(acct(f.get("acct")), p, file); }
    const r = readAccount(f);
    if (r.err) return formFail(r.err, r.field);
    closeForm();
    pushUndo(`importing “${file}”`);
    const a = createAccount({ ...r, acctNo: p.acctNo, note: p.acctNo ? `account ending ${p.acctNo}` : "" });
    finishImport(a, p, file, mergeRows(a, p));
  });
}

/* ---------- matching ---------- */

function findMatch(a, r) {
  let best = null, gap = Infinity;
  for (const t of a.txns) {
    if (t.fitid || t.amt !== r.amt) continue;
    const d = daysBetween(t.date, r.date);
    const ok = r.num && t.num === r.num ? Math.abs(d) <= 90 : d >= -3 && d <= 7;
    if (ok && Math.abs(d) < gap) { best = t; gap = Math.abs(d); }
  }
  return best;
}

function cleanPayee(text) {
  const k = payeeKey(text);
  let best = "";
  for (const a of D.accounts) for (const t of a.txns) {
    const pk = payeeKey(t.payee);
    if (pk.length >= 3 && k.startsWith(pk) && pk.length > payeeKey(best).length) best = t.payee;
  }
  if (best) return best;
  const base = text.replace(/\s+#?\s*\d[\d\-*#]*(\s.*)?$/, "").replace(/\s{2,}.*$/, "") || text;
  return base.toLowerCase().replace(/(^|[\s&/-])[a-z]/g, (c) => c.toUpperCase());
}

function lastCat(payee) {
  let found = null;
  for (const a of D.accounts) for (const t of a.txns)
    if (t.payee === payee && t.cat && !t.split && !isXfer(t.cat) && (!found || t.date > found.date)) found = t;
  return found ? found.cat : "";
}

function billFor(a, t) {
  return D.reminders.find((r) => r.acct === a.id && r.amt === t.amt && !r.split
    && payeeKey(t.payee).startsWith(payeeKey(r.payee)) && Math.abs(daysBetween(r.next, t.date)) <= 10);
}

function importInto(a, p, file) {
  pushUndo(`importing “${file}”`);
  finishImport(a, p, file, mergeRows(a, p));
}

// A transaction dated up to the day a balance was typed is already in that balance, so the opening absorbs it.
function mergeRows(a, p) {
  const res = { added: [], matched: [], dup: 0, bills: [] };
  const batch = ++dlSeq;
  for (const r of p.rows) {
    if (a.txns.some((t) => t.fitid === r.fitid)) { res.dup++; continue; }
    const m = findMatch(a, r);
    if (m) {
      Object.assign(m, { fitid: r.fitid, bank: r.text, unrev: "matched", dl: batch, clr: m.clr || "c" });
      res.matched.push(m);
      continue;
    }
    const payee = cleanPayee(r.text);
    const t = { id: ++seq, date: r.date, num: r.num, payee, cat: lastCat(payee), split: null, amt: r.amt, clr: "c",
      hand: false, link: null, memo: "", fitid: r.fitid, bank: r.text, unrev: "new", dl: batch };
    const rem = billFor(a, t);
    if (rem) {
      Object.assign(t, { payee: rem.payee, cat: t.cat || rem.cat });
      D.entered.push({ id: ++seq, payee: rem.payee, acct: a.id, date: t.date, amt: t.amt, txnId: t.id });
      if (rem.repeat === "once") D.reminders.splice(D.reminders.indexOf(rem), 1);
      else rem.next = advance(rem.next, rem.repeat);
      res.bills.push(rem);
    }
    if (a.balDate && t.date <= a.balDate) a.opening -= t.amt;
    a.txns.push(t);
    res.added.push(t);
  }
  res.batch = batch;
  return res;
}

function finishImport(a, p, file, res) {
  if (!res.added.length && !res.matched.length) {
    undoStack.pop();
    return importError("Nothing new in this file", `All ${p.rows.length} transactions in “${esc(file)}” are already in
      ${esc(a.name)}. If you expected new ones, download a later range of dates from the bank.`);
  }
  if (p.acctNo) a.acctNo = p.acctNo;
  sortTxns(a);
  Object.assign(a, { lastDl: res.batch, lastImport: D.today });
  Object.assign(state, { view: "account", id: a.id, sel: null, edit: null, msg: null, filters: { ...FILTERS } });
  renderAll();
  const imported = gate && GATE_SCREENS[gate.screen]?.imported;
  if (imported) return imported(a, res, file);
  openSummary(a, res, p, file);
}

function openSummary(a, res, p, file) {
  const dates = p.rows.map((r) => r.date).sort();
  const n = (x, one, many) => `<b>${x}</b> ${x === 1 ? one : many}`;
  const nocat = res.added.filter((t) => !t.cat).length;
  const items = [
    res.added.length && `${n(res.added.length, "new transaction", "new transactions")}, marked <span class="dl new">New</span>.
      ${nocat ? `${nocat === 1 ? "One has" : `${nocat} have`} no category yet.` : "Categories come from the last time you paid each payee."}`,
    res.matched.length && `${n(res.matched.length, "matched one you had typed in", "matched ones you had typed in")}, marked
      <span class="dl matched" role="img" aria-label="a blue ring"></span>. What you typed is kept.`,
    ...res.bills.map((r) => `Paid the <b>${esc(r.payee)}</b> bill you had scheduled. ${r.next ? `Next due ${dayName(r.next)}.` : ""}`),
    res.dup && `${n(res.dup, "was already here and was left out", "were already here and were left out")}.`,
    p.bad && `${n(p.bad, "line in the file couldn’t be read and was left out", "lines in the file couldn’t be read and were left out")}.`,
  ].filter(Boolean);
  openForm(`
    <header><h2 id="form-title">Imported into ${esc(a.name)}</h2>
      <p>From “${esc(file)}”, ${dayName(dates[0])} to ${dayName(dates[dates.length - 1])}.</p></header>
    <ul class="imp-sum">${items.map((x) => `<li>${x}</li>`).join("")}</ul>
    <footer><button type="button" class="btn" data-imp-undo>Undo import</button><span class="end"></span>
      <button type="button" class="btn" data-form-cancel>Close</button>
      <button type="submit" class="btn primary">Show what came in</button></footer>`,
  () => { closeForm(); showDownloads("lastdl"); });
  $("#form-dlg [type=submit]").focus();
}

function showDownloads(status) {
  state.filters = { ...FILTERS, status };
  state.sel = cur().txns.find((t) => inFilter(t, state.filters))?.id ?? null;
  renderAll({ focusRow: true });
}

function markReviewed(ids) {
  const one = cur().txns.find((t) => t.id === ids[0]);
  pushUndo(ids.length === 1 ? `marking “${one.payee}” as reviewed` : `marking ${ids.length} transactions as reviewed`);
  for (const t of cur().txns) if (ids.includes(t.id)) delete t.unrev;
  say(ids.length === 1 ? "Marked as reviewed." : `Marked ${ids.length} transactions as reviewed.`, true);
}

function importNotice(a) {
  const un = a.txns.filter((t) => t.unrev);
  if (!un.length) return "";
  const nw = un.filter((t) => t.unrev === "new").length;
  const parts = [nw && `${nw} new`, un.length - nw && `${un.length - nw} matched`].filter(Boolean).join(" and ");
  return `<div class="notice dl-notice"><span class="dl-dot" aria-hidden="true"></span>
    <span>${parts} from the bank ${un.length === 1 ? "is" : "are"} not reviewed yet.</span>
    ${state.filters.status === "unrev" ? "" : `<button class="linkbtn" data-imp-show>Show them</button>`}
    <button class="linkbtn" data-imp-reviewed>Mark all reviewed</button></div>`;
}

function importClick(el) {
  if (el("[data-imp-show]")) return showDownloads("unrev"), true;
  if (el("[data-imp-reviewed]")) return markReviewed(cur().txns.filter((t) => t.unrev).map((t) => t.id)), true;
  const rv = el("[data-review]");
  if (rv) { state.sel = +rv.dataset.review; return markReviewed([state.sel]), true; }
  return false;
}

function importFormClick(el) {
  if (el("[data-imp-choose]")) return $("#import-file").click(), true;
  if (el("[data-imp-undo]")) return undo(), true;
  return false;
}

/* ---------- drag and drop ---------- */

const hasFiles = (e) => [...(e.dataTransfer?.types || [])].includes("Files");
document.addEventListener("dragover", (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  e.dataTransfer.dropEffect = "copy";
  document.body.classList.add("dropping");
});
document.addEventListener("dragleave", (e) => { if (!e.relatedTarget) document.body.classList.remove("dropping"); });
document.addEventListener("drop", (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  document.body.classList.remove("dropping");
  if (gate && !GATE_SCREENS[gate.screen]?.imported) return;
  if (state.edit) return say(`${EDITING} Then drop the file again.`);
  if (e.dataTransfer.files.length) importFiles([...e.dataTransfer.files]);
});
function initImport() {
  $("#import-file").addEventListener("change", (e) => {
    const files = [...e.target.files];
    e.target.value = "";
    if (files.length) importFiles(files);
  });
}
