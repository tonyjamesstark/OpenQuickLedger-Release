/* Reports (interface ticket 06): report list, five reports, date range and account pickers, drill-down, print. */

const REPORTS = [
  { id: "cat", name: "Category Summary", desc: "Where the money went, grouped by category." },
  { id: "payee", name: "Payee Summary", desc: "Who the money went to." },
  { id: "incexp", name: "Income vs. Expense", desc: "Money in and money out, month by month." },
  { id: "worth", name: "Net Worth Over Time", desc: "What you own minus what you owe, at each month’s end." },
  { id: "txns", name: "Transaction Detail", desc: "Every transaction in the date range, with a total." },
];
const RANGES = [["month", "This Month"], ["lastmonth", "Last Month"], ["year", "This Year"], ["lastyear", "Last Year"],
  ["last12", "Last 12 Months"], ["custom", "Custom Dates…"]];

const repDef = () => REPORTS.find((r) => r.id === state.rep.id);
const monthStart = (iso) => iso.slice(0, 8) + "01";
const monthEnd = (iso) => addDays(addMonths(monthStart(iso), 1), -1);

function repRange() {
  const t = D.today, y = t.slice(0, 4), r = state.rep;
  const lm = addMonths(monthStart(t), -1);
  return {
    month: [monthStart(t), t], lastmonth: [lm, monthEnd(lm)], year: [`${y}-01-01`, t], lastyear: [`${+y - 1}-01-01`, `${+y - 1}-12-31`],
    last12: [addMonths(monthStart(t), -12), addDays(monthStart(t), -1)], custom: [r.from || `${y}-01-01`, r.to || t],
  }[r.range];
}
const rangeText = ([a, b]) => {
  const [ya, yb] = [a.slice(0, 4), b.slice(0, 4)];
  const md = (iso) => `${MONTHS[+iso.slice(5, 7) - 1]} ${+iso.slice(8)}`;
  return ya === yb ? `${md(a)} – ${md(b)}, ${yb}` : `${md(a)}, ${ya} – ${md(b)}, ${yb}`;
};

function repAccounts() {
  const k = state.rep.accts;
  if (k === "all") return D.accounts;
  if (k.startsWith("g:")) return D.accounts.filter((a) => a.group === k.slice(2));
  return D.accounts.filter((a) => a.id === k);
}
const acctsText = () => {
  const k = state.rep.accts;
  return k === "all" ? "All accounts" : k.startsWith("g:") ? `${D.groups.find((g) => g.id === k.slice(2)).name} accounts` : acct(k).name;
};

// One entry per category line: a split gives one per split line. Transfers between accounts are not income or spending.
function repLines([from, to], accounts = repAccounts()) {
  const out = [];
  for (const a of accounts) for (const t of a.txns) {
    if (t.date < from || t.date > to) continue;
    for (const l of t.split || [t]) {
      if (isXfer(l.cat)) continue;
      out.push({ t, a, cat: l.cat || "No category", amt: l.amt });
    }
  }
  return out;
}
const isIncome = (l) => /^Income\b/.test(l.cat) || (l.cat === "No category" && l.amt > 0);
const parentOf = (cat) => cat.split(":")[0].trim();

function sumBy(lines, key) {
  const m = new Map();
  for (const l of lines) m.set(key(l), (m.get(key(l)) || 0) - l.amt);
  return [...m].filter(([, v]) => v !== 0).sort((x, y) => y[1] - x[1]);
}

function renderReports() {
  const r = state.rep;
  if (!r.id) return renderReportList();
  const range = repRange();
  const def = repDef();
  const start = repAccounts().flatMap((a) => a.txns.map((t) => t.date)).sort()[0];
  const none = r.id === "worth" && !r.drill ? !start || range[1] < start
    : !repLines(range).filter((l) => r.id === "incexp" || r.id === "txns" ? true : !isIncome(l)).length;
  const body = { cat: repCategory, payee: repPayee, incexp: repIncExp, worth: repWorth, txns: repTxns }[r.drill ? "txns" : r.id](range);
  const opt = (v, t, cur) => `<option value="${v}"${v === cur ? " selected" : ""}>${esc(t)}</option>`;
  const acctOpts = opt("all", "All accounts", r.accts) + D.groups.map((g) => opt(`g:${g.id}`, `${g.name} accounts`, r.accts)).join("")
    + D.accounts.map((a) => opt(a.id, a.name + (a.closed ? " (closed)" : ""), r.accts)).join("");
  const title = r.drill ? `${r.drill.value}: transactions` : def.name;
  $("#sheet").innerHTML = `
    <header class="sheet-head rep-head">
      <div>${r.drill ? `<button class="linkbtn back" data-rep-back>← ${esc(def.name)}</button>` : `<button class="linkbtn back" data-rep-list>← All reports</button>`}
        <h1>${esc(title)}</h1><div class="sub">${rangeText(range)} · ${esc(acctsText())}</div></div>
      <div class="headbal">${body.head}</div>
    </header>
    <div class="filters rep-controls" role="group" aria-label="Report settings">
      <label class="control select"><span class="sr">Dates</span><select data-rep="range">
        ${RANGES.map(([v, t]) => opt(v, t, r.range)).join("")}</select>${icon("down")}</label>
      ${r.range === "custom" ? `<label class="rep-date">From <input class="field" data-rep="from" data-datekeys value="${mdY(range[0])}" autocomplete="off"></label>
        <label class="rep-date">To <input class="field" data-rep="to" data-datekeys value="${mdY(range[1])}" autocomplete="off"></label>` : ""}
      <label class="control select"><span class="sr">Accounts</span><select data-rep="accts">${acctOpts}</select>${icon("down")}</label>
      <span class="rep-err" role="alert">${esc(r.err)}</span>
    </div>
    <div class="table-wrap rep-body">
      <p class="print-only print-head">OpenQuickLedger · printed ${dayName(D.today)}, ${D.today.slice(0, 4)}</p>
      ${none ? `<div class="rep-empty"><p><b>Nothing to show for ${rangeText(range)}${r.accts === "all" ? "" : ` in ${esc(acctsText())}`}.</b></p>
        <p>${start && range[1] < start ? `Your records start on ${dayName(start)}${start.slice(0, 4) === D.today.slice(0, 4) ? `, ${start.slice(0, 4)}` : ""}. ` : ""}Choose other dates or accounts above.</p></div>` : body.html}
    </div>
    <footer class="toolbar" aria-label="Report actions">
      <button class="btn primary" data-rep-print>Print or Save as PDF…</button>
      <span class="msg" role="status" aria-live="polite">${msgHTML()}</span>
    </footer>`;
}

function renderReportList() {
  const lines = repLines([D.today.slice(0, 4) + "-01-01", D.today], D.accounts);
  const spent = lines.filter((l) => !isIncome(l)).reduce((s, l) => s - l.amt, 0);
  const got = lines.filter(isIncome).reduce((s, l) => s + l.amt, 0);
  const worth = D.accounts.reduce((s, a) => s + balance(a), 0);
  const peek = { cat: `Spent this year: ${money(spent)}`, payee: `Spent this year: ${money(spent)}`, incexp: `This year: in ${money(got)}, out ${money(spent)}`,
    worth: `Today: $${money(worth)}`, txns: `${lines.length} lines this year` };
  $("#sheet").innerHTML = `
    <header class="sheet-head"><div><h1>Reports</h1><div class="sub">Choose a report. You can change its dates and accounts, then print it.</div></div></header>
    <div class="table-wrap"><ul class="rep-list" role="list">
      ${REPORTS.map((d) => `<li><button class="rep-pick" data-rep-open="${d.id}"><b>${d.name}</b><span>${d.desc}</span>
        <span class="peek num">${peek[d.id]}</span></button></li>`).join("")}
    </ul></div>`;
}

const share = (v, total) => (!total ? "" : v > 0 && v / total < 0.005 ? "<1%" : `${Math.round((v / total) * 100)}%`);
const barCell = (v, max) => `<td class="barcell" aria-hidden="true"><span class="hbar" style="width:${max > 0 ? Math.max(0.5, (v / max) * 100) : 0}%"></span></td>`;
const drillBtn = (kind, value, label = value) => `<button class="cellbtn" data-drill="${kind}" data-value="${esc(value)}">${esc(label)}</button>`;

function repCategory(range) {
  const lines = repLines(range).filter((l) => !isIncome(l));
  const total = lines.reduce((s, l) => s - l.amt, 0);
  const parents = sumBy(lines, (l) => parentOf(l.cat));
  const max = parents[0]?.[1] || 0;
  const rows = parents.map(([p, v]) => {
    const kids = sumBy(lines.filter((l) => parentOf(l.cat) === p && l.cat !== p), (l) => l.cat);
    return `<tr class="parent"><td class="clip">${drillBtn("parent", p)}</td>${barCell(v, max)}<td class="num">${money(v)}</td><td class="num share">${share(v, total)}</td></tr>`
      + kids.map(([c, kv]) => `<tr class="child"><td class="clip">${drillBtn("cat", c, c.slice(p.length + 1).trim())}</td><td></td><td class="num">${money(kv)}</td><td></td></tr>`).join("");
  }).join("");
  return { head: `<b class="num">$${money(total)}</b><span>Total spending</span>`,
    html: table(["Category", "", "Amount", "Share"], rows, `<td>Total spending</td><td></td><td class="num">${money(total)}</td><td class="num share">100%</td>`, "rep-cat") };
}

function repPayee(range) {
  const lines = repLines(range).filter((l) => !isIncome(l));
  const total = lines.reduce((s, l) => s - l.amt, 0);
  const payees = sumBy(lines, (l) => l.t.payee);
  const max = payees[0]?.[1] || 0;
  const rows = payees.map(([p, v]) => `<tr><td class="clip">${drillBtn("payee", p)}</td>${barCell(v, max)}<td class="num">${money(v)}</td><td class="num share">${share(v, total)}</td></tr>`).join("");
  return { head: `<b class="num">$${money(total)}</b><span>Total spending · ${payees.length} payees</span>`,
    html: table(["Payee", "", "Amount", "Share"], rows, `<td>Total spending</td><td></td><td class="num">${money(total)}</td><td class="num share">100%</td>`, "rep-cat") };
}

function monthsIn([from, to]) {
  const out = [];
  for (let m = monthStart(from); m <= to; m = addMonths(m, 1)) out.push(m);
  return out;
}
const monthLabel = (m, long) => `${MONTHS[+m.slice(5, 7) - 1]}${long ? " " + m.slice(0, 4) : ""}`;
const axisLabel = (m, year) => `${MONTHS[+m.slice(5, 7) - 1]}${year ? `<small>${m.slice(0, 4)}</small>` : ""}`;
function niceMax(v) {
  if (v <= 0) return 100;
  const p = 10 ** Math.floor(Math.log10(v));
  return [1, 2, 2.5, 5, 10].map((k) => k * p).find((x) => x >= v);
}

function repIncExp(range) {
  const lines = repLines(range);
  const ms = monthsIn(range);
  const by = ms.map((m) => {
    const ls = lines.filter((l) => l.t.date.slice(0, 7) === m.slice(0, 7));
    return { m, inc: ls.filter(isIncome).reduce((s, l) => s + l.amt, 0), out: ls.filter((l) => !isIncome(l)).reduce((s, l) => s - l.amt, 0) };
  });
  const tot = by.reduce((s, x) => ({ inc: s.inc + x.inc, out: s.out + x.out }), { inc: 0, out: 0 });
  const top = niceMax(Math.max(...by.map((x) => Math.max(x.inc, x.out))));
  const years = new Set(ms.map((m) => m.slice(0, 4))).size > 1;
  const net = (v) => `<td class="num${v < 0 ? " neg" : ""}">${v < 0 ? "−" : "+"}${money(Math.abs(v))}</td>`;
  const chart = `<figure class="chart cols" aria-hidden="true">
      <div class="plot">${[1, 0.75, 0.5, 0.25, 0].map((f) => `<span class="gl" style="bottom:${f * 100}%"><i>${money(top * f).replace(/\.00$/, "")}</i></span>`).join("")}
        ${by.map((x) => `<div class="col"><span class="bar inc" style="height:${(x.inc / top) * 100}%"></span><span class="bar out" style="height:${(x.out / top) * 100}%"></span>
          <span class="xl">${axisLabel(x.m, years && (x.m.slice(5, 7) === "01" || x === by[0]))}</span></div>`).join("")}</div>
      <figcaption class="legend"><span><i class="key inc"></i>Income</span><span><i class="key out"></i>Spending</span>
        <span class="scale">Same scale for every month</span></figcaption></figure>`;
  const rows = by.map((x) => `<tr><td>${monthLabel(x.m, true)}</td><td class="num">${money(x.inc)}</td><td class="num">${money(x.out)}</td>${net(x.inc - x.out)}</tr>`).join("");
  return { head: `<b class="num${tot.inc - tot.out < 0 ? " neg" : ""}">${tot.inc - tot.out < 0 ? "−" : "+"}$${money(Math.abs(tot.inc - tot.out))}</b><span>Income ${money(tot.inc)} · spending ${money(tot.out)}</span>`,
    html: chart + table(["Month", "Income", "Spending", "Difference"], rows, `<td>Total</td><td class="num">${money(tot.inc)}</td><td class="num">${money(tot.out)}</td>${net(tot.inc - tot.out)}`, "rep-months") };
}

function repWorth(range) {
  const accts = repAccounts();
  const at = (a, d) => a.txns.reduce((b, t) => b + (t.date <= d ? t.amt : 0), a.opening);
  const pts = monthsIn(range).map((m) => {
    const d = monthEnd(m) < D.today ? monthEnd(m) : D.today;
    let own = 0, owe = 0;
    for (const a of accts) { const v = at(a, d); v >= 0 ? (own += v) : (owe -= v); }
    return { m, d, own, owe, net: own - owe };
  });
  const lo = Math.min(...pts.map((p) => p.net)), hi = Math.max(...pts.map((p) => p.net));
  const step = niceMax(Math.max(hi - lo, Math.abs(hi) * 0.02, 10000) / 4);
  const y0 = Math.floor(lo / step) * step - (hi - lo < step ? 2 * step : 0), y1 = Math.max(y0 + step * 4, Math.ceil(hi / step) * step);
  const yp = (v) => 100 - ((v - y0) / (y1 - y0)) * 100;
  const xp = (i) => (pts.length === 1 ? 50 : (i / (pts.length - 1)) * 100);
  const ticks = []; for (let v = y0; v <= y1 + 1; v += step) ticks.push(v);
  const years = new Set(pts.map((p) => p.m.slice(0, 4))).size > 1;
  const chart = `<figure class="chart line" aria-hidden="true"><div class="plot">
      ${ticks.map((v) => `<span class="gl" style="bottom:${100 - yp(v)}%"><i>${money(v).replace(/\.00$/, "")}</i></span>`).join("")}
      <svg viewBox="0 0 100 100" preserveAspectRatio="none"><polyline points="${pts.map((p, i) => `${xp(i)},${yp(p.net)}`).join(" ")}"/></svg>
      ${pts.map((p, i) => `<span class="dot" style="left:${xp(i)}%;top:${yp(p.net)}%"></span>`).join("")}
      <div class="xls">${pts.map((p, i) => `<span style="left:${xp(i)}%">${axisLabel(p.m, years && (p.m.slice(5, 7) === "01" || i === 0))}</span>`).join("")}</div>
    </div><figcaption class="legend"><span class="scale">Axis starts at ${money(y0).replace(/\.00$/, "")}, not zero, so changes are visible</span></figcaption></figure>`;
  const rows = pts.map((p, i) => `<tr><td>${p.d === D.today ? `Today (${dayName(p.d)})` : dayName(p.d)}</td>
    <td class="num">${money(p.own)}</td><td class="num">${money(p.owe)}</td><td class="num strong">${money(p.net)}</td>
    <td class="num">${i ? `${p.net - pts[i - 1].net < 0 ? "−" : "+"}${money(Math.abs(p.net - pts[i - 1].net))}` : ""}</td></tr>`).join("");
  const last = pts[pts.length - 1], first = pts[0];
  return { head: `<b class="num">$${money(last.net)}</b><span>${pts.length < 2 || !D.accounts.length ? "Net worth" : last.net === first.net ? `No change since ${dayName(first.d)}` : `${last.net - first.net < 0 ? "Down" : "Up"} ${money(Math.abs(last.net - first.net))} since ${dayName(first.d)}`}</span>`,
    html: chart + table(["Month end", "You own", "You owe", "Net worth", "Change"], rows, "", "rep-months") };
}

function repTxns(range) {
  const r = state.rep;
  let lines = repLines(range);
  if (r.drill) lines = lines.filter((l) => !isIncome(l) && (r.drill.kind === "payee" ? l.t.payee === r.drill.value
    : r.drill.kind === "parent" ? parentOf(l.cat) === r.drill.value : l.cat === r.drill.value));
  lines.sort((x, y) => (x.t.date < y.t.date ? -1 : x.t.date > y.t.date ? 1 : 0));
  const total = lines.reduce((s, l) => s + l.amt, 0);
  const rows = lines.map((l) => `<tr><td>${fmtDate(l.t.date)}</td><td class="clip">${esc(l.a.name)}</td><td class="clip">${esc(l.t.payee)}</td>
    <td class="clip">${esc(l.cat)}${l.t.split ? ' <span class="from-split">(part of a split)</span>' : ""}</td><td class="num">${l.amt < 0 ? "−" : ""}${money(Math.abs(l.amt))}</td></tr>`).join("");
  const spentView = !!r.drill;
  return { head: `<b class="num">${spentView ? "$" + money(-total) : (total < 0 ? "−$" : "$") + money(Math.abs(total))}</b><span>${lines.length} transaction${lines.length === 1 ? "" : "s"}${spentView ? " · total spent" : " · total, money in minus money out"}</span>`,
    html: table(["Date", "Account", "Payee", "Category", "Amount"], rows,
      `<td colspan="4">Total</td><td class="num">${total < 0 ? "−" : ""}${money(Math.abs(total))}</td>`, "rep-txns") };
}

function table(heads, rows, foot, cls) {
  return `<table class="register report ${cls}">
    <thead><tr>${heads.map((h, i) => `<th scope="col"${i && h && h !== "Account" && h !== "Payee" && h !== "Category" ? ' class="num"' : ""}>${h ? h : '<span class="sr">Chart</span>'}</th>`).join("")}</tr></thead>
    <tbody>${rows}</tbody>${foot ? `<tfoot><tr>${foot}</tr></tfoot>` : ""}</table>`;
}

function reportsClick(el) {
  const r = state.rep;
  const open = el("[data-rep-open]");
  if (open) { Object.assign(r, { id: open.dataset.repOpen, drill: null, err: "" }); renderAll(); $("[data-rep-list]")?.focus(); return true; }
  if (el("[data-rep-list]")) { Object.assign(r, { id: null, drill: null }); renderAll(); $(`[data-rep-open]`)?.focus(); return true; }
  if (el("[data-rep-back]")) { const d = r.drill; r.drill = null; renderAll(); $(`[data-drill][data-value="${CSS.escape(d.value)}"]`)?.focus(); return true; }
  const d = el("[data-drill]");
  if (d) { r.drill = { kind: d.dataset.drill, value: d.dataset.value }; renderAll(); $("[data-rep-back]")?.focus(); return true; }
  if (el("[data-rep-print]")) { window.print(); return true; }
  return false;
}

function reportsChange(input) {
  const r = state.rep, k = input.dataset.rep;
  r.err = "";
  if (k === "range") {
    if (input.value === "custom") [r.from, r.to] = repRange();
    r.range = input.value;
  } else if (k === "accts") r.accts = input.value;
  else {
    const iso = parseDate(input.value);
    if (!iso) r.err = "Type the date as month/day/year, for example 1/1/2026.";
    else if ((k === "from" && iso > r.to) || (k === "to" && iso < r.from)) r.err = "The From date is after the To date. Type an earlier From date or a later To date.";
    else r[k] = iso;
  }
  renderAll();
  $(`[data-rep="${k}"]`)?.focus();
}
