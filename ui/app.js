const D = window.SAMPLE;
const $ = (s, el = document) => el.querySelector(s);
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
let current = { view: "account", id: "chk" };
let selectedRow = null;

const money = (c, sign = true) => {
  const s = (Math.abs(c) / 100).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  return c < 0 && sign ? "−" + s : s;
};
const fmtDate = (iso) => { const [, m, d] = iso.split("-"); return `${MONTHS[+m - 1]} ${+d}`; };
const icon = (id) => `<svg class="icon" aria-hidden="true"><use href="#i-${id}"/></svg>`;
const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const balance = (a) => a.txns.reduce((b, t) => b + t[4], a.opening);
const cleared = (a) => a.txns.reduce((b, t) => b + (t[5] ? t[4] : 0), a.opening);

function renderSidebar() {
  const box = $("#accounts");
  box.innerHTML = D.groups.map((g) => {
    const accts = D.accounts.filter((a) => a.group === g.id);
    const total = accts.reduce((s, a) => s + balance(a), 0);
    return `<div class="group" role="group" aria-labelledby="g-${g.id}">
      <div class="group-head label" id="g-${g.id}"><span><span class="chip" style="background:${g.chip}"></span>${esc(g.name)}</span>
        <span class="num${total < 0 ? " neg" : ""}">${money(total)}</span></div>
      ${accts.map((a) => {
        const b = balance(a);
        const cur = current.view === "account" && current.id === a.id;
        return `<button class="side-item acct" data-acct="${a.id}" aria-current="${cur}">
          <span title="${esc(a.name)}">${esc(a.name)}</span><span class="num${b < 0 ? " neg" : ""}">${money(b)}</span></button>`;
      }).join("")}
    </div>`;
  }).join("");
  $("#networth").textContent = money(D.accounts.reduce((s, a) => s + balance(a), 0));
  $("#due-count").textContent = D.billsDue ? `${D.billsDue} due` : "";
}

function renderRegister(a) {
  const card = a.kind === "card";
  const outLabel = card ? "Charge" : "Payment";
  const inLabel = card ? "Payment" : "Deposit";
  let run = a.opening;
  const rows = a.txns.map((t, i) => {
    const [date, num, payee, cat, amt, clr, flags = {}] = t;
    run += amt;
    const tick = clr === "R"
      ? `<span class="tick" data-state="R" title="Reconciled. Change it from Reconcile.">R</span>`
      : `<button class="tick" data-state="${clr}" data-i="${i}" aria-label="${clr ? "Cleared. Click to unmark." : "Not cleared. Click to mark cleared."}">${clr ? icon("check") : ""}</button>`;
    return `<tr data-i="${i}" class="${flags.hand ? "hand" : ""}" aria-selected="${selectedRow === i}">
      <td class="col-clr">${tick}</td><td>${fmtDate(date)}</td><td>${esc(num)}</td><td class="clip" title="${esc(payee)}">${esc(payee)}</td>
      <td class="clip${flags.xfer ? " xfer" : ""}" title="${esc(cat)}">${esc(cat)}</td>
      <td class="num">${amt < 0 ? money(-amt) : ""}</td><td class="num">${amt > 0 ? money(amt) : ""}</td>
      <td class="num bal${run < 0 && !card ? " neg" : ""}">${money(run)}</td></tr>`;
  }).join("");
  const b = balance(a);
  const group = D.groups.find((g) => g.id === a.group).name;
  $("#sheet").innerHTML = `
    <header class="sheet-head">
      <div><h1>${esc(a.name)}</h1><div class="sub">${esc(group)} · ${esc(a.note)}</div></div>
      <div class="headbal"><b class="num${b < 0 ? " neg" : ""}">${b < 0 ? "−$" + money(b, false) : "$" + money(b)}</b>
        <span>Balance today · cleared ${money(cleared(a))}</span></div>
    </header>
    <div class="filters" role="search">
      <button class="control">December 2026 ${icon("down")}</button>
      <button class="control">All transactions ${icon("down")}</button>
      <button class="control">Any status ${icon("down")}</button>
      <label class="control search">${icon("search")}<input type="search" placeholder="Search payee, category, amount" aria-label="Search this register"></label>
    </div>
    <div class="table-wrap">
      <table class="register" aria-label="${esc(a.name)} register">
        <thead><tr><th class="col-clr" scope="col"><abbr title="Cleared">Clr</abbr></th><th scope="col" style="width:86px">Date</th>
          <th scope="col" style="width:84px">Check #</th><th scope="col">Payee</th><th scope="col" style="width:22%">Category</th>
          <th scope="col" class="num" style="width:118px">${outLabel}</th><th scope="col" class="num" style="width:118px">${inLabel}</th>
          <th scope="col" class="num bal" style="width:140px">Balance</th></tr></thead>
        <tbody>${rows}
          <tr class="newrow"><td></td><td>${fmtDate(D.today)}</td><td></td><td>New transaction…</td><td></td><td></td><td></td><td class="bal"></td></tr>
        </tbody>
      </table>
    </div>
    <footer class="toolbar">
      <button class="btn primary">${icon("plus")} New</button><button class="btn">Split</button><button class="btn">Delete</button><button class="btn">Schedule</button>
      <span class="sample end">Sample data</span>
      <button class="btn">Reconcile…</button><button class="btn">Import file…</button>
    </footer>`;
}

function renderPlaceholder(title, ticket) {
  $("#sheet").innerHTML = `<div class="placeholder"><h2>${title}</h2><p>This screen is designed in ticket ${ticket}.</p></div>`;
}

function render() {
  renderSidebar();
  if (current.view === "account") renderRegister(D.accounts.find((a) => a.id === current.id));
  else if (current.view === "bills") renderPlaceholder("Bills &amp; Income", "04");
  else if (current.view === "reports") renderPlaceholder("Reports", "06");
  else renderPlaceholder("All Transactions", "03");
}

document.addEventListener("click", (e) => {
  const acct = e.target.closest("[data-acct]");
  if (acct) { current = { view: "account", id: acct.dataset.acct }; selectedRow = null; return render(); }
  const view = e.target.closest("[data-view]");
  if (view) { current = { view: view.dataset.view }; return render(); }
  const tick = e.target.closest("button.tick");
  if (tick) {
    const t = D.accounts.find((a) => a.id === current.id).txns[+tick.dataset.i];
    t[5] = t[5] ? "" : "c";
    return render();
  }
  const row = e.target.closest(".register tbody tr[data-i]");
  if (row) { selectedRow = +row.dataset.i; return render(); }
  const look = e.target.closest("[data-look]:not(html)");
  if (look) {
    document.documentElement.dataset.look = look.dataset.look;
    document.querySelectorAll(".seg button").forEach((b) => b.setAttribute("aria-pressed", b === look));
    try { localStorage.setItem("look", look.dataset.look); } catch {}
  }
});

try {
  const saved = localStorage.getItem("look");
  if (saved) document.querySelector(`.seg button[data-look="${saved}"]`)?.click();
} catch {}
render();
