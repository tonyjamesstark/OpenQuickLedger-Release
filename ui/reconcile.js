/* Reconcile (interface ticket 05; Quicken 2017 words): statement step, Clr list with a running difference, finish. */

const recSign = (a) => (a.kind === "card" ? -1 : 1);
const reconciledBal = (a) => a.txns.reduce((b, t) => b + (t.clr === "R" ? t.amt : 0), a.opening);
const recWords = (a) => (a.kind === "card"
  ? { plus: "Charges", minus: "Payments and credits", bal: "Statement Ending Balance", outKind: "A charge", inKind: "A payment or credit",
      extras: [["int", "Interest charged", "Interest charge", "Interest Paid", -1], ["fee", "Fees charged", "Card fee", "Bank Fees", -1]] }
  : { plus: "Deposits", minus: "Payments and checks", bal: "Statement Ending Balance", outKind: "A payment", inKind: "A deposit",
      extras: [["int", "Interest earned", "Interest earned", "Income: Interest", 1], ["fee", "Service charges", "Service charge", "Bank Fees", -1]] });

function startReconcile() {
  const a = cur();
  if (a.closed) return say("This account is closed. Click Reopen account above if you need to reconcile it.");
  if (!a.recon) return openStatement(a);
  Object.assign(state, { view: "reconcile", msg: { text: "Carrying on with the reconcile you started. Your cleared marks were kept." } });
  renderAll();
  $(".rtick")?.focus();
}

function openStatement(a) {
  const w = recWords(a), s = recSign(a), r = a.recon;
  const date = r ? r.date : a.lastRec ? addMonths(a.lastRec.date, 1) : D.today;
  const prev = s * reconciledBal(a);
  const extraVal = (k) => { const t = r && a.txns.find((x) => x.id === r.added[k]); return t ? money(Math.abs(t.amt)) : ""; };
  openForm(`
    <header><h2 id="form-title">${r ? "Edit Statement" : "Reconcile"}: ${esc(a.name)}</h2>
      <p>Have the statement in front of you. Type its date and balance.</p></header>
    <div class="form-grid">
      <label for="f-date">Statement Ending Date</label><input class="field short" id="f-date" name="date" value="${mdY(date)}" data-datekeys autocomplete="off">
      <label for="f-bal">${w.bal}</label>
      <div><input class="field short num" id="f-bal" name="bal" value="${r ? money(s * r.bal) : ""}" inputmode="decimal" autocomplete="off">
        <p class="form-note">${a.lastRec
          ? `Last statement (${dayName(a.lastRec.date)}): ${money(prev)}. This statement’s previous balance should say the same.`
          : `Starting balance: ${money(prev)}.`}</p></div>
      ${w.extras.map(([k, label]) => `<label for="f-${k}">${label}</label>
        <input class="field short num" id="f-${k}" name="${k}" value="${extraVal(k)}" placeholder="None" inputmode="decimal" autocomplete="off">`).join("")}
    </div>
    <p class="form-note pad">Interest and fees go into the register on the statement date, already marked cleared.</p>
    <p class="form-err" role="alert"></p>
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel>Cancel</button>
      <button type="submit" class="btn primary">${r ? "Save Statement" : "Start Reconciling"}</button></footer>`,
  (f) => {
    const date = parseDate(f.get("date"));
    if (!date) return formFail("Type the statement ending date as month/day/year, for example 12/8/2026.", "date");
    const bal = parseAmount(f.get("bal"));
    if (!f.get("bal").trim() || Number.isNaN(bal)) return formFail("Type the ending balance from the statement, for example 1,151.85.", "bal");
    const extras = [];
    for (const [k, label, payee, cat, sign] of w.extras) {
      const v = parseAmount(f.get(k));
      if (Number.isNaN(v) || v < 0) return formFail(`Type ${label.toLowerCase()} as an amount, for example 14.32, or leave it blank.`, k);
      if (v) extras.push([k, payee, cat, sign * v]);
    }
    pushUndo(r ? "the change to the statement" : `starting the ${dayName(date)} reconcile`);
    if (r) a.txns = a.txns.filter((t) => !Object.values(r.added).includes(t.id) || t.clr === "R");
    const added = {};
    for (const [k, payee, cat, amt] of extras) {
      const t = { id: ++seq, date, num: "", payee, cat, amt, clr: "c", hand: false, link: null, memo: "", split: null };
      a.txns.push(t);
      added[k] = t.id;
    }
    sortTxns(a);
    a.recon = { date, bal: s * bal, added };
    closeForm();
    Object.assign(state, { view: "reconcile", msg: null });
    renderAll();
    $(".rtick")?.focus();
  });
}

function reconFigures(a) {
  const s = recSign(a), r = a.recon;
  const open = a.txns.filter((t) => t.clr !== "R");
  const ticked = open.filter((t) => t.clr === "c");
  const adds = ticked.filter((t) => s * t.amt > 0), subs = ticked.filter((t) => s * t.amt < 0);
  const sum = (xs) => xs.reduce((b, t) => b + Math.abs(t.amt), 0);
  const tickedBal = s * cleared(a);
  return { open, adds, subs, sum, prev: s * reconciledBal(a), tickedBal, stmt: s * r.bal, diff: s * r.bal - tickedBal };
}

function diffHint(a, diff, open) {
  const s = recSign(a), x = money(Math.abs(diff));
  const byDate = (xs) => xs.find((t) => t.date <= a.recon.date) || xs[0];
  const miss = byDate(open.filter((t) => t.clr !== "c" && s * t.amt === diff));
  if (miss) return `“${esc(miss.payee)}” on ${dayName(miss.date)} is exactly ${x}. Is it on the statement?`;
  const extra = open.find((t) => t.clr === "c" && s * t.amt === -diff);
  if (extra) return `You marked “${esc(extra.payee)}” on ${dayName(extra.date)} as cleared, and it is exactly ${x}. Is it really on the statement?`;
  return `Check each amount against the statement. If something on the statement is not in this list, use Add Missing Transaction…`;
}

function renderReconcile() {
  const a = cur(), r = a.recon, w = recWords(a);
  const { open, adds, subs, sum, prev, tickedBal, stmt, diff } = reconFigures(a);
  const inPeriod = open.filter((t) => t.date <= r.date), after = open.filter((t) => t.date > r.date);
  const s = recSign(a);
  const row = (t) => `<tr data-rtx="${t.id}" class="${t.clr === "c" ? "on" : ""}">
      <td class="col-clr"><input type="checkbox" class="rtick" data-rtick="${t.id}" ${t.clr === "c" ? "checked" : ""}
        aria-label="${esc(t.payee)}, ${dayName(t.date)}, ${money(Math.abs(t.amt))}"></td>
      <td>${dayName(t.date)}</td>
      <td class="who"><div class="clip">${esc(t.payee)}</div><div class="what clip">${esc(catText(t) || "No category")}</div></td>
      <td class="num amt">${money(Math.abs(t.amt))}</td>
      <td class="acts"><button class="btn sm quiet" data-redit="${t.id}" aria-label="Edit ${esc(t.payee)}">Edit…</button></td></tr>`;
  const group = (title, xs, note = "") => !xs.length ? "" :
    `<tr class="sect"><td colspan="5"><h2 class="label">${title} <span class="count">${xs.filter((t) => t.clr === "c").length} of ${xs.length} cleared</span></h2>
      ${note ? `<p class="sect-note">${note}</p>` : ""}</td></tr>` + xs.map(row).join("");
  const body = group(w.minus, inPeriod.filter((t) => s * t.amt < 0)) + group(w.plus, inPeriod.filter((t) => s * t.amt > 0))
    + group("After the statement date", after, "These are dated after the statement. Mark one cleared only if it is on this statement.");
  const x = money(Math.abs(diff));
  $("#sheet").innerHTML = `
    <header class="sheet-head recon-head">
      <div><h1>Reconcile ${esc(a.name)}</h1>
        <div class="sub">Statement of ${dayName(r.date)} · <button class="linkbtn" data-rstmt>Edit statement…</button></div></div>
      <div class="diff${diff ? "" : " ok"}">
        <span class="label">Difference</span>
        <b class="num">${diff ? x : "0.00"}</b>
        <span class="why">${diff
          ? (diff > 0 ? `The statement is ${x} more than your cleared transactions.` : `Your cleared transactions are ${x} more than the statement.`)
          : `${icon("check")} Balanced. Click Finish Now.`}</span>
      </div>
    </header>
    <dl class="recon-math" aria-label="How the difference is worked out">
      <div><dt>${a.lastRec ? "Last statement" : "Starting balance"}</dt><dd class="num">${money(prev)}</dd></div>
      <div><dt>+ ${w.plus} cleared (${adds.length})</dt><dd class="num">${money(sum(adds))}</dd></div>
      <div><dt>− ${w.minus} cleared (${subs.length})</dt><dd class="num">${money(sum(subs))}</dd></div>
      <div class="eq"><dt>= Cleared balance</dt><dd class="num">${money(tickedBal)}</dd></div>
      <div class="stmt"><dt>Statement ending balance</dt><dd class="num">${money(stmt)}</dd></div>
    </dl>
    ${diff ? `<p class="recon-hint">${icon("search")}<span>${diffHint(a, diff, open)}</span></p>` : ""}
    <div class="table-wrap">
      <table class="register bills recon" aria-label="Transactions to mark cleared against the statement">
        <colgroup><col style="width:64px"><col style="width:136px"><col><col style="width:140px"><col style="width:110px"></colgroup>
        <thead><tr><th class="col-clr" scope="col"><abbr title="Cleared">Clr</abbr></th><th scope="col">Date</th><th scope="col">Payee</th>
          <th scope="col" class="num">Amount</th><th scope="col"><span class="sr">Actions</span></th></tr></thead>
        <tbody>${body || `<tr class="empty"><td colspan="5">Nothing left to clear. Everything in this account is already reconciled.</td></tr>`}</tbody>
      </table>
    </div>
    <footer class="toolbar" aria-label="Reconcile actions">
      <button class="btn primary" data-rfinish>${icon("check")} Finish Now</button>
      <button class="btn" data-rlater>Save and Finish Later</button>
      <button class="btn" data-radd>${icon("plus")} Add Missing Transaction…</button>
      <span class="msg" role="status" aria-live="polite">${msgHTML()}</span>
    </footer>`;
  $("#live").textContent = diff ? `Difference ${x}` : "Balanced";
}

function toggleTick(id) {
  const t = cur().txns.find((x) => x.id === id);
  if (!t || t.clr === "R") return;
  pushUndo(`the cleared mark on “${t.payee}”`);
  t.clr = t.clr ? "" : "c";
  state.msg = null;
  renderAll();
  $(`[data-rtick="${id}"]`)?.focus();
}

function finishReconcile(a, extra = "") {
  const n = a.txns.filter((t) => t.clr === "c").length;
  a.txns.forEach((t) => { if (t.clr === "c") t.clr = "R"; });
  a.lastRec = { date: a.recon.date, bal: a.recon.bal };
  delete a.recon;
  Object.assign(state, { view: "account", sel: null });
  a.recStamp = "land";
  say(`Reconciled to the ${dayName(a.lastRec.date)} statement. ${n} transaction${n === 1 ? "" : "s"} marked R.${extra}`, true);
  a.recStamp = state.msg;
}

function openNotBalanced(a, diff) {
  const x = money(Math.abs(diff));
  openForm(`
    <header><h2 id="form-title">Not balanced yet</h2>
      <p>The sum of your cleared transactions does not match your ending balance: it is ${x} away. Usually that is a missed tick, a missing transaction, or an amount typed differently.</p></header>
    <p class="form-note pad">An adjustment adds a transaction called “Reconcile adjustment” for ${x} so the two match. Use it only if you can’t find the difference.</p>
    <footer><button type="button" class="btn" data-radjust>Add Adjustment</button><span class="end"></span>
      <button type="button" class="btn" data-rlater>Save and Finish Later</button>
      <button type="submit" class="btn primary" autofocus>Keep looking</button></footer>`,
  () => { closeForm(); $(".rtick:not(:checked)")?.focus(); });
}

function openReconTxn(a, t) {
  const w = recWords(a);
  const isNew = !t;
  const base = t || { date: a.recon.date, payee: "", cat: "", amt: 0, split: null };
  const isIn = base.amt > 0;
  const radio = (v, text, on) => `<label class="seg-opt"><input type="radio" name="kind" value="${v}"${on ? " checked" : ""}><span>${text}</span></label>`;
  openForm(`
    <header><h2 id="form-title">${isNew ? "Add Missing Transaction" : `Edit: ${esc(base.payee)}`}</h2>
      <p>${isNew ? "Something on the statement that isn’t in your register. It is added already marked cleared." : "Change it to match the statement."}</p></header>
    <div class="form-grid">
      <span class="lbl" id="kind-l">This is</span>
      <div class="seg-radio" role="radiogroup" aria-labelledby="kind-l">${radio("out", w.outKind, !isIn)}${radio("in", w.inKind, isIn)}</div>
      <label for="f-date">Date</label><input class="field short" id="f-date" name="date" value="${mdY(base.date)}" data-datekeys autocomplete="off">
      <label for="f-payee">Payee</label><input class="field" id="f-payee" name="payee" value="${esc(base.payee)}" list="payee-list" autocomplete="off">
      <label for="f-cat">Category</label>${base.split ? `<span class="form-static">Split (${base.split.length})</span>`
        : `<input class="field" id="f-cat" name="cat" value="${esc(base.cat)}" list="cat-list" autocomplete="off">`}
      <label for="f-amt">Amount</label>
      <div><input class="field short num" id="f-amt" name="amt" value="${isNew ? "" : money(Math.abs(base.amt))}" inputmode="decimal" autocomplete="off" ${base.split ? "readonly" : ""}>
        ${base.split ? `<p class="form-note">Split into ${base.split.length} lines. Change the lines in the register.</p>` : ""}</div>
    </div>
    <p class="form-err" role="alert"></p>
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel>Cancel</button>
      <button type="submit" class="btn primary">${isNew ? "Add as Cleared" : "Save"}</button></footer>`,
  (f) => {
    const date = parseDate(f.get("date"));
    if (!date) return formFail("Type the date as month/day/year, for example 12/8/2026.", "date");
    const payee = (f.get("payee") || "").trim();
    if (!payee) return formFail("Type who the payee is.", "payee");
    const mag = base.split ? Math.abs(base.amt) : parseAmount(f.get("amt"));
    if (Number.isNaN(mag) || mag <= 0) return formFail("Type the amount, for example 15.49.", "amt");
    const cat = base.split ? "" : (f.get("cat") || "").trim();
    if (isXfer(cat) && (!acctByName(cat.slice(10)) || acctByName(cat.slice(10)) === a))
      return formFail(`There is no other account called “${cat.slice(10)}”. Choose one from the list.`, "cat");
    pushUndo(`${isNew ? "adding" : "the change to"} “${payee}”`);
    const amt = f.get("kind") === "in" ? mag : -mag;
    const tx = t || { id: ++seq, num: "", clr: "c", hand: true, link: null, memo: "", split: null };
    Object.assign(tx, { date, payee, cat: base.split ? tx.cat : cat, amt });
    if (isNew) a.txns.push(tx);
    syncTransfer(a, tx);
    sortTxns(a);
    closeForm();
    state.msg = { text: `${isNew ? "Added and cleared" : "Saved"} “${payee}”, ${money(mag)}.`, undo: true };
    renderAll();
    $(`[data-rtick="${tx.id}"]`)?.focus();
  });
}

function reconClick(el) {
  const a = cur();
  if (el("[data-rstmt]")) return openStatement(a), true;
  if (el("[data-rlater]")) return finishLater(a), true;
  if (el("[data-radd]")) return openReconTxn(a, null), true;
  if (el("[data-redit]")) return openReconTxn(a, a.txns.find((t) => t.id === +el("[data-redit]").dataset.redit)), true;
  if (el("[data-rfinish]")) {
    const { diff } = reconFigures(a);
    if (diff) return openNotBalanced(a, diff), true;
    pushUndo(`reconciling to the ${dayName(a.recon.date)} statement`);
    return finishReconcile(a), true;
  }
  const row = el("tr[data-rtx]");
  if (row) return toggleTick(+row.dataset.rtx), true;
  return false;
}

function finishLater(a) {
  if (fdlg().open) closeForm();
  Object.assign(state, { view: "account", sel: null });
  say(`Your cleared marks are kept. Click Reconcile… to carry on with the ${dayName(a.recon.date)} statement.`);
}

function reconFormClick(el) {
  const a = cur();
  if (el("[data-rlater]")) return finishLater(a), true;
  if (el("[data-radjust]")) {
    const { diff } = reconFigures(a);
    pushUndo(`reconciling to the ${dayName(a.recon.date)} statement`);
    a.txns.push({ id: ++seq, date: a.recon.date, num: "", payee: "Reconcile adjustment", cat: "", amt: recSign(a) * diff,
      clr: "c", hand: false, link: null, memo: "", split: null });
    sortTxns(a);
    closeForm();
    return finishReconcile(a, ` An adjustment of ${money(Math.abs(diff))} was added.`), true;
  }
  return false;
}
