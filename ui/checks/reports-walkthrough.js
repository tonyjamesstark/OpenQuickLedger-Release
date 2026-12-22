// Reports walkthrough (ticket 06). Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/reports-walkthrough.js http://127.0.0.1:8765/index.html?sample <output dir>
// WebKit drives the screens; Chromium prints PDFs to check the one-page layout (set CHROME to a Chromium binary if Playwright's own is missing).
const { webkit, chromium } = require('playwright');
const fs = require('fs');
const settle = require('./settle');
const [url, out] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`);
const num = (s) => Math.round(parseFloat(s.replace(/[^0-9.\-−]/g, '').replace('−', '-')) * 100);

(async () => {
  const b = await webkit.launch();
  const p = settle(await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 }));
  const errors = [];
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.goto(url);
  await p.evaluate(() => { window.print = () => { window.__printed = (window.__printed || 0) + 1; }; });
  const shot = (n) => p.screenshot({ path: `${out}/${n}.png` });
  const txt = (s) => p.$eval(s, (x) => x.innerText.replace(/\s+/g, ' ').trim());
  // Independent sum straight from the account data, for cross-checking report totals.
  const spentIn = async (from, to, ids) => {
    const D = await p.book();
    let s = 0;
    for (const a of D.accounts) if (!ids || ids.includes(a.id)) for (const t of a.txns) if (t.date >= from && t.date <= to)
      for (const l of t.split || [t]) if (!/^Transfer: /.test(l.cat || '') && !/^Income\b/.test(l.cat || '') && !(!l.cat && l.amt > 0)) s -= l.amt;
    return s;
  };

  await p.click('[data-view=reports]');
  check('sidebar marks Reports as open', (await p.getAttribute('[data-view=reports]', 'aria-current')) === 'true');
  check('five reports listed', (await p.$$('[data-rep-open]')).length === 5);
  await shot('06-list');

  // Spending by category, this year
  await p.click('[data-rep-open=cat]');
  check('defaults to this year, all accounts', (await txt('.rep-head .sub')) === 'Jan 1 – Dec 10, 2026 · All accounts', await txt('.rep-head .sub'));
  const want = await spentIn('2026-01-01', '2026-12-10');
  check('total matches the registers (transfers left out)', num(await txt('.headbal b')) === want && num(await txt('.report tfoot td:nth-child(3)')) === want, `${await txt('.headbal b')} vs ${want / 100}`);
  const cats = await p.$$eval('.rep-cat tr.parent td:first-child', (x) => x.map((c) => c.textContent.trim()));
  check('no transfer or income categories', !cats.some((c) => /Transfer|Mortgage$|Income/.test(c)), cats.join(', '));
  check('split lines counted by their own category', cats.includes('Mortgage Interest') && cats.includes('Escrow'));
  const amounts = await p.$$eval('.rep-cat tr.parent td:nth-child(3)', (x) => x.map((c) => c.textContent));
  check('largest first', amounts.map(num).every((v, i, a) => !i || a[i - 1] >= v));
  check('parents add up to the total', amounts.map(num).reduce((s, v) => s + v, 0) === want);
  await shot('06-category');

  // Drill down and back
  const util = num(await p.$eval('[data-drill=parent][data-value="Utilities"]', (x) => x.closest('tr').children[2].textContent));
  await p.click('[data-drill=parent][data-value="Utilities"]');
  check('drill-down lists the transactions', (await txt('h1')) === 'Utilities: transactions' && num(await txt('.headbal b')) === util, await txt('.headbal span'));
  check('focus lands on Back', await p.evaluate(() => document.activeElement.matches('[data-rep-back]')));
  await shot('06-drill');
  await p.click('[data-rep-back]');
  check('Back returns to the category report, focus on Utilities', (await txt('h1')) === 'Category Summary'
    && await p.evaluate(() => document.activeElement.dataset.value === 'Utilities'));

  // Last year, one account
  await p.selectOption('[data-rep=range]', 'lastyear');
  check('Last year covers 2025', (await txt('.rep-head .sub')).startsWith('Jan 1 – Dec 31, 2025'));
  check('last year total matches', num(await txt('.headbal b')) === await spentIn('2025-01-01', '2025-12-31'));
  await p.selectOption('[data-rep=accts]', 'visa');
  check('one account: Acme Visa only', (await txt('.rep-head .sub')).endsWith('Acme Visa') && num(await txt('.headbal b')) === await spentIn('2025-01-01', '2025-12-31', ['visa']));
  await p.selectOption('[data-rep=accts]', 'g:banking');
  check('a group of accounts', num(await txt('.headbal b')) === await spentIn('2025-01-01', '2025-12-31', ['chk', 'sav', 'cu']));
  await p.selectOption('[data-rep=accts]', 'all');

  // Custom dates with date keys and a bad date
  await p.selectOption('[data-rep=range]', 'custom');
  check('custom starts from the dates in use', (await p.inputValue('[data-rep=from]')) === '1/1/2025' && (await p.inputValue('[data-rep=to]')) === '12/31/2025');
  await p.fill('[data-rep=from]', '13/40/2025');
  await p.press('[data-rep=from]', 'Tab');
  check('bad date refused in plain words', (await txt('.rep-err')).startsWith('Type the date as month/day/year'));
  await p.fill('[data-rep=from]', '7/1/2025');
  await p.press('[data-rep=from]', 'Tab');
  await p.focus('[data-rep=to]');
  await p.keyboard.press('t');
  check('date keys work: t gives today', (await txt('.rep-head .sub')).startsWith('Jul 1, 2025 – Dec 10, 2026'), await txt('.rep-head .sub'));
  check('custom total matches', num(await txt('.headbal b')) === await spentIn('2025-07-01', '2026-12-10'));
  await shot('06-custom');
  await p.selectOption('[data-rep=range]', 'year');

  // Spending by payee
  await p.click('[data-rep-list]');
  await p.click('[data-rep-open=payee]');
  const payees = await p.$$eval('.rep-cat tbody td:nth-child(3)', (x) => x.map((c) => c.textContent));
  check('payees largest first, same total', payees.map(num).every((v, i, a) => !i || a[i - 1] >= v) && num(await txt('.headbal b')) === want);
  await p.click('[data-drill=payee][data-value="Kroger"]');
  check('payee drill-down', (await txt('h1')) === 'Kroger: transactions' && (await p.$$('.rep-txns tbody tr')).length > 10);
  await p.click('[data-rep-back]');

  // Income and spending: one fixed scale
  await p.click('[data-rep-list]');
  await p.click('[data-rep-open=incexp]');
  await p.selectOption('[data-rep=range]', 'last12');
  check('last 12 months: 12 columns and 12 rows', (await p.$$('.chart .col')).length === 12 && (await p.$$('.rep-months tbody tr')).length === 12);
  const scale = await p.evaluate(() => {
    const plot = document.querySelector('.chart .plot').getBoundingClientRect();
    const top = parseFloat(document.querySelector('.chart .gl i').textContent.replace(/,/g, ''));
    const rows = [...document.querySelectorAll('.rep-months tbody tr')].map((r) => [...r.children].slice(1, 3).map((c) => parseFloat(c.textContent.replace(/,/g, ''))));
    const bars = [...document.querySelectorAll('.chart .col')].map((c) => [...c.querySelectorAll('.bar')].map((x) => x.getBoundingClientRect().height));
    return rows.every((r, i) => r.every((v, j) => Math.abs(bars[i][j] - (v / top) * plot.height) < 1.5));
  });
  check('every bar drawn against the same scale', scale);
  const sumCol = (n) => p.$$eval(`.rep-months tbody td:nth-child(${n})`, (x) => x.map((c) => c.textContent));
  check('totals add up', (await sumCol(2)).map(num).reduce((s, v) => s + v, 0) === num(await txt('.rep-months tfoot td:nth-child(2)')));
  await shot('06-incexp');

  // Net worth: today's value matches the sidebar
  await p.click('[data-rep-list]');
  await p.click('[data-rep-open=worth]');
  await p.selectOption('[data-rep=range]', 'year');
  check('net worth today matches the sidebar', num(await txt('.headbal b')) === num(await txt('#networth'))
    && (await p.$$eval('.rep-months tbody tr', (r) => r.at(-1).textContent)).includes('Today'));
  await shot('06-worth');

  // Transaction list
  await p.click('[data-rep-list]');
  await p.click('[data-rep-open=txns]');
  check('transaction list: lines with a total', (await p.$$('.rep-txns tbody tr')).length > 200 && !!(await p.$('.rep-txns tfoot')));

  // Print
  await p.click('[data-rep-list]');
  await p.click('[data-rep-open=cat]');
  await p.click('[data-rep-print]');
  check('Print button opens the print dialog', (await p.evaluate(() => window.__printed)) === 1);
  await p.emulateMedia({ media: 'print' });
  check('print hides the sidebar and controls', await p.evaluate(() => getComputedStyle(document.querySelector('.sidebar')).display === 'none'
    && getComputedStyle(document.querySelector('.rep-controls')).display === 'none' && getComputedStyle(document.querySelector('.print-head')).display === 'block'));
  await p.emulateMedia({ media: 'screen' });

  for (const look of ['drawer', 'checkbook']) {
    await p.click(`.seg [data-look=${look}]`);
    for (const [id, name] of [['cat', 'category'], ['incexp', 'incexp'], ['worth', 'worth']]) {
      await p.click('[data-rep-list]');
      await p.click(`[data-rep-open=${id}]`);
      for (const [w, h] of [[1280, 800], [1920, 1080]]) {
        await p.setViewportSize({ width: w, height: h });
        await shot(`06-${name}-${look}-${w}`);
      }
      await p.setViewportSize({ width: 1280, height: 800 });
    }
  }
  check('no console errors', errors.length === 0, errors.join(' | '));
  await b.close();

  // PDFs from Chromium: each summary report on one Letter page.
  const c = await chromium.launch({ executablePath: process.env.CHROME || undefined });
  const cp = settle(await c.newPage());
  await cp.goto(url);
  for (const [id, range] of [['cat', 'year'], ['cat', 'lastyear'], ['payee', 'year'], ['incexp', 'last12'], ['worth', 'last12']]) {
    await cp.click('[data-view=reports]');
    if (await cp.$('[data-rep-list]')) await cp.click('[data-rep-list]');
    await cp.click(`[data-rep-open=${id}]`);
    await cp.selectOption('[data-rep=range]', range);
    const file = `${out}/06-print-${id}-${range}.pdf`;
    await cp.pdf({ path: file, format: 'Letter', printBackground: true });
    const pages = (fs.readFileSync(file, 'latin1').match(/\/Type\s*\/Page[^s]/g) || []).length;
    check(`print: ${id} ${range} fits one page`, pages === 1, `${pages} pages`);
  }
  await cp.screenshot({ path: `${out}/06-print-preview.png` });
  await c.close();
  console.log(results.join('\n'));
})();
