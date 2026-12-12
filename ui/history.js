// Sample data only: Jan 2025 to Nov 2026 of invented, repeatable history so reports have something to show.
// Each account's opening balance is moved back by the history's total, so today's balances do not change.
(() => {
  const D = window.SAMPLE;
  let s = 20261210;
  const rnd = () => ((s = (s * 1103515245 + 12345) % 2147483648) / 2147483648);
  const cents = (lo, hi) => Math.round((lo + rnd() * (hi - lo)) * 100);
  const pick = (xs) => xs[Math.floor(rnd() * xs.length)];
  const iso = (y, m, d) => `${y}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
  const months = [];
  for (let y = 2025, m = 1; y < 2026 || m <= 11; m === 12 ? ((y += 1), (m = 1)) : (m += 1)) months.push([y, m]);

  const H = { chk: [], sav: [], visa: [], mort: [] };
  let link = 0;
  const xfer = (date, from, fromName, to, toName, payeeFrom, payeeTo, amt) => {
    const l = "H" + ++link;
    H[from].push([date, "", payeeFrom, `Transfer: ${toName}`, -amt, "R", { link: l }]);
    H[to].push([date, "", payeeTo, `Transfer: ${fromName}`, amt, "R", { link: l }]);
  };

  // Mortgage: work back from the balance before the Dec 2026 payment.
  const PI = 118788, rate = 72865 / 8740935;
  const mortPay = [];
  let owed = 8740935;
  for (let i = months.length - 1; i >= 0; i--) {
    const before = Math.round((owed + PI) / (1 + rate));
    const interest = Math.round(before * rate);
    mortPay[i] = { principal: PI - interest, interest };
    owed = before;
  }

  const power = [142, 128, 110, 92, 88, 121, 158, 166, 139, 98, 104, 131];
  let check = 1043 - months.length - 9;
  let lastCard = 95000;
  months.forEach(([y, m], i) => {
    const old = y === 2025;
    const c = H.chk, v = H.visa;
    c.push([iso(y, m, 1), "", "Social Security", "Income: Social Security", old ? 276000 : 284000, "R"]);
    c.push([iso(y, m, 1), "", "Pension Fund", "Income: Pension", 191522, "R"]);
    if (m === 2 || m === 8) c.push([iso(y, m, 1), "", "County Property Tax", "Taxes", old ? -238000 : -245000, "R"]);
    c.push([iso(y, m, 2), String(check++), "St. Mark's Church", "Gifts: Charity", -15000, "R", { hand: true }]);
    c.push([iso(y, m, 3), "", "City Power & Light", "Utilities: Electric", -(power[m - 1] * 100 + cents(-8, 8)), "R"]);
    c.push([iso(y, m, 4), "", "Kroger", "Groceries", -cents(70, 125), "R"]);
    xfer(iso(y, m, 5), "chk", "BofA Checking", "visa", "BofA Visa", "Payment to BofA Visa", "Payment from BofA Checking", lastCard);
    c.push([iso(y, m, 6), "", "City Water", "Utilities: Water", -cents(58, 74), "R"]);
    c.push([iso(y, m, 8), "", "Chevron", "Auto: Fuel", -cents(45, 65), "R"]);
    const p = mortPay[i];
    c.push([iso(y, m, 9), "", "Mr. Cooper Mortgage", "", -(PI + (old ? 41000 : 42500)), "R", { split: [
      ["Transfer: Mortgage", "Principal", -p.principal], ["Mortgage Interest", "Interest", -p.interest],
      ["Escrow: Tax & Insurance", "Escrow", old ? -41000 : -42500]] }]);
    H.mort.push([iso(y, m, 9), "", "Mr. Cooper Mortgage", "Transfer: BofA Checking", p.principal, "R"]);
    c.push([iso(y, m, 10), "", "AT&T", "Utilities: Phone", old ? -7999 : -8499, "R"]);
    c.push([iso(y, m, 12), "", "State Farm Insurance", "Insurance", old ? -13600 : -14200, "R"]);
    c.push([iso(y, m, 14), "", "ATM withdrawal", "Cash", -30000, "R"]);
    if ([3, 7, 10].includes(m)) c.push([iso(y, m, 11), String(check++), pick(["Card for Emma", "Card for Jack", "Card for Lily"]), "Gifts: Family", -10000, "R", { hand: true }]);
    if (m === 12) c.push([iso(y, m, 16), String(check++), "Christmas gifts", "Gifts: Family", -60000, "R", { hand: true }]);
    if (m === 4 || m === 10) c.push([iso(y, m, 16), "", "Toyota Service Center", "Auto: Service", -cents(350, 700), "R"]);
    if (m === 5 || m === 11) c.push([iso(y, m, 21), "", "Bright Smile Dental", "Medical", -cents(150, 220), "R"]);
    if (m === 9) c.push([iso(y, m, 24), String(check++), "ABC Plumbing", "Home Repair", -cents(700, 1100), "R", { hand: true }]);
    if (m % 3 === 2) c.push([iso(y, m, 15), "", "Family Medical Group", "Medical", -pick([4500, 4500, 12000]), "R"]);
    c.push([iso(y, m, 18), "", "Kroger", "Groceries", -cents(70, 125), "R"]);
    xfer(iso(y, m, 20), "chk", "BofA Checking", "sav", "BofA Savings", "Transfer to savings", "Transfer from checking", y === 2026 && m === 11 ? 170000 : 70000);
    c.push([iso(y, m, 22), "", "Chevron", "Auto: Fuel", -cents(45, 65), "R"]);
    H.sav.push([iso(y, m, new Date(Date.UTC(y, m, 0)).getUTCDate()), "", "Interest paid", "Income: Interest", cents(4.5, 6.5), "R"]);

    // Card charges for the month; the next month's payment covers them. Visa history stops at its last statement (Nov 8, 2026).
    const last = y === 2026 && m === 11 ? 8 : 28;
    const charges = [
      ...Array.from({ length: m === 12 ? 4 : 1 + Math.floor(rnd() * 2) }, () => ["Amazon", "Household", cents(18, 90)]),
      ["Trader Joe's", "Groceries", cents(55, 95)], ["Trader Joe's", "Groceries", cents(55, 95)],
      ["CVS Pharmacy", "Medical", cents(12, 40)],
      ...(m % 2 ? [["Kohl's", "Clothing", cents(40, 120)]] : []),
      [pick(["Olive Garden", "Panera Bread", "The Cheesecake Factory"]), "Dining", cents(25, 80)],
      ["Netflix", "Entertainment", 1549],
      ...([4, 5, 9].includes(m) ? [["The Home Depot", "Home Repair", cents(80, 260)]] : []),
      ...((old && m === 6) || (!old && m === 3) ? [["Southwest Airlines", "Travel", cents(300, 480)], ["Marriott", "Travel", cents(220, 420)]] : []),
    ];
    let total = 0;
    for (const [payee, cat, amt] of charges) {
      const day = payee === "Netflix" ? 7 : 1 + Math.floor(rnd() * last);
      if (day > last) continue;
      v.push([iso(y, m, day), "", payee, cat, -amt, "R"]);
      total += amt;
    }
    lastCard = total;
  });

  D.categories.push("Cash", "Clothing", "Gifts: Family");
  D.categories.sort();
  for (const [id, txns] of Object.entries(H)) {
    const a = D.accounts.find((x) => x.id === id);
    txns.sort((x, y) => (x[0] < y[0] ? -1 : x[0] > y[0] ? 1 : 0));
    a.opening -= txns.reduce((b, t) => b + t[4], 0);
    a.txns = [...txns, ...a.txns];
  }
  D.accounts.find((a) => a.id === "visa").txns.sort((x, y) => (x[0] < y[0] ? -1 : x[0] > y[0] ? 1 : 0));
})();
