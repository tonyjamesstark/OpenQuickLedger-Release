// First run from a Quicken 2017 file (.scratch/full-app/qmac-reader.md): setup reads the synthetic file that
// target/debug/qmac-fixture writes, shows what came in, and the book starts from it.
// Start the dev server (target/debug/oql_devserver 8765), build qmac_reader, then run:
// NODE_PATH=<dir with playwright> node ui/checks/quicken-walkthrough.js http://127.0.0.1:8765/index.html <screenshot dir>
// Note: no ?sample. In a browser page the driver takes the file's path from window.oqlQuickenFile; the dev server reads it.
const { webkit } = require('playwright');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { execFileSync } = require('child_process');
const settle = require('./settle');
const [url, out] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`);

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'oql-quicken-'));
const bundle = path.join(dir, 'Home & Family.quicken2017');
execFileSync(path.join(process.env.CARGO_TARGET_DIR || path.join(__dirname, '..', '..', 'target'), 'debug', 'qmac-fixture'), [bundle]);
const files = () => fs.readdirSync(bundle).map((n) => [n, fs.readFileSync(path.join(bundle, n)).toString('base64')]);
const before = JSON.stringify(files());

(async () => {
  const b = await webkit.launch();
  const p = settle(await (await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 })).newPage());
  const errors = [];
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  const shot = (n) => p.screenshot({ path: `${out}/${n}.png` });
  const txt = (s) => p.$eval(s, (x) => x.innerText.replace(/\s+/g, ' ').trim());
  const choose = async (answer) => {
    await p.evaluate((f) => { window.oqlQuickenFile = f; }, answer ?? null);
    await p.click('[data-setup-quicken]');
    await p.idle();
  };

  await p.goto(url);
  await p.waitForSelector('body[data-ready]');
  await p.click('#gate [data-setup-go=start]');
  check('the Quicken choice is offered, not greyed out', !(await p.$eval('[data-setup-quicken]', (x) => x.hasAttribute('aria-disabled')))
    && (await txt('[data-setup-quicken] span')).includes('Your Quicken file isn’t changed'));

  await choose(path.join(dir, 'nothing here.quicken2017'));
  check('a missing file: plain words, still on the start step', (await txt('#gate .gate-note')).startsWith('There’s no Quicken file there')
    && (await txt('#gate h1')) === 'How do you want to start?');
  const notQuicken = path.join(dir, 'letter.txt');
  fs.writeFileSync(notQuicken, 'Dear bank,');
  await choose(notQuicken);
  check('not a Quicken file: mentions a password', (await txt('#gate .gate-note')).includes('password'));
  check('nothing came in from those', (await p.book()).accounts.length === 0);

  await choose(bundle);
  check('the file is read: what came in', (await txt('#gate h1')) === 'Here’s what came in from Quicken', await txt('#gate h1'));
  const head = await txt('#gate p');
  check('counts', head.startsWith('6 accounts, 14 transactions,') && head.includes('2 bills'), head);
  const list = await txt('.setup-accts');
  check('balances to compare with Quicken', list.includes('Everyday Checking 8 transactions · balance $1,215.49')
    && list.includes('Car Loan 1 transaction · balance −$11,650.00'), list);
  check('the closed account says so', list.includes('Old Credit Union 1 transaction · closed · balance'), list);
  const notes = await txt('.setup-notes');
  check('a bill on a schedule it can’t follow is named', notes.includes('Corner Café') && notes.includes('only once'), notes);
  await shot('quicken-1-came-in');

  const D = await p.book();
  const ck = D.accounts.find((a) => a.name === 'Everyday Checking');
  const xfer = ck.txns.find((t) => t.amt === -50000);
  const other = D.accounts.find((a) => a.name === 'Rainy Day Savings').txns.find((t) => t.link === xfer.link);
  check('a transfer and its other side are linked', xfer.cat === 'Transfer: Rainy Day Savings' && other && other.cat === 'Transfer: Everyday Checking');
  check('a split keeps its lines', ck.txns.find((t) => t.num === '1043').split.length === 3);
  check('cleared and reconciled marks', ck.txns.filter((t) => t.clr === 'R').length === 1 && ck.txns.filter((t) => t.clr === 'c').length === 3);
  check('the Quicken file is byte for byte unchanged', JSON.stringify(files()) === before);

  await choose(null);
  check('cancelling “Choose another file…” keeps what came in', (await txt('#gate .gate-note')) === 'No file was chosen.'
    && (await p.book()).accounts.length === 6);
  await choose(bundle);
  check('choosing it again replaces, not doubles', (await p.book()).accounts.length === 6
    && (await txt('#gate h1')) === 'Here’s what came in from Quicken');

  await p.click('#gate [data-setup-go=look]');
  check('Continue: the look step', (await txt('#gate h1')) === 'Choose how it looks');
  await p.click('#gate [data-setup-go=quicken]');
  check('Back from the look step returns to what came in', (await txt('#gate h1')) === 'Here’s what came in from Quicken');
  await p.click('#gate [data-setup-go=look]');
  await p.click('#gate [data-setup-go=done]');
  check('done: counts', (await txt('#gate p')).startsWith('6 accounts, 14 transactions'), await txt('#gate p'));
  await p.click('#gate [data-setup-go=finish]');
  check('then the recovery key', (await txt('#gate h1')) === 'Save your recovery key');
  await p.evaluate(() => { window.print = () => {}; });
  await p.click('#gate [data-key-print]');
  await p.click('#gate [type=submit]');
  check('the book opens', !(await p.evaluate(() => document.body.classList.contains('gated'))));
  check('…with the key recorded and setup over', await p.book().then((bk) => !!bk.security.keyHash && bk.setup == null));
  check('the sidebar has the accounts', (await txt('.sidebar')).includes('Everyday Checking') && (await txt('.sidebar')).includes('Rewards Visa'));
  await p.click(`[data-acct=${(await p.book()).accounts.find((a) => a.name === 'Everyday Checking').id}]`);
  check('the register shows the Quicken transactions', (await p.$$('#rows tr[data-id]')).length === 8);
  await shot('quicken-2-register');
  await p.click('[data-view=bills]');
  check('bills came in', (await txt('#sheet')).includes('City Water'));

  await p.click(`[data-acct=${(await p.book()).accounts.find((a) => a.name === 'Everyday Checking').id}]`);
  const ckTx = (await p.book()).accounts.find((a) => a.name === 'Everyday Checking').txns;
  const plain = ckTx.slice(0, -1).find((t) => !t.clr && !t.split?.length && !t.link);
  await p.click(`#rows tr[data-id="${plain.id}"]`);
  await p.keyboard.press('Delete');
  check('one Quicken transaction deleted', (await p.$$('#rows tr[data-id]')).length === 7, String((await p.$$('#rows tr[data-id]')).length) + ' ' + await txt('#msg'));
  const kept = JSON.stringify((await p.book()).accounts);
  await p.evaluate((f) => { window.oqlQuickenFile = f; }, bundle);
  await p.menu('import-quicken');
  await p.idle();
  check('the bring-in dialog opens', !!(await p.$('#form-dlg[open] h2')), await txt('#msg'));
  check('File > Import Quicken 2017 File… in a book in use brings it in', (await txt('#form-dlg h2')) === 'Brought in from Quicken');
  const sum = await txt('#form-dlg .imp-sum');
  check('…the one deleted here comes back, nothing else', sum.includes('Everyday Checking: 1 transaction came in, 7 were already there. So its balance is $1,215.49')
    && sum.includes('Rainy Day Savings: 0 transactions came in') && !sum.includes('new account'), sum);
  check('…nothing doubled', (await p.book()).accounts.length === 6 && (await p.book()).accounts.reduce((n, a) => n + a.txns.length, 0) === 14);
  await shot('quicken-3-into-book');
  await p.click('#form-dlg [data-imp-undo]');
  check('Undo puts the book back as it was', JSON.stringify((await p.book()).accounts) === kept);
  check('the Quicken file is still unchanged', JSON.stringify(files()) === before);

  // The one deleted, typed again here two days later: it has no Quicken ID, so the file's comes in beside it, and the
  // window says why and names it.
  const [y, m, d] = plain.date.split('-').map(Number);
  await p.click('[data-new]');
  await p.fill('.editing [name="edit.date"]', `${m}/${d + 2}/${y}`);
  await p.fill('.editing [name="edit.payee"]', plain.payee);
  await p.fill('.editing [name="edit.out"]', (-plain.amt / 100).toFixed(2));
  await p.keyboard.press('Enter');
  await p.idle();
  await p.evaluate((f) => { window.oqlQuickenFile = f; }, bundle);
  await p.menu('import-quicken');
  await p.idle();
  const warn = await txt('#form-dlg .imp-sum');
  check('a transaction without a Quicken ID: the window says how they were matched', warn.includes('weren’t brought in from Quicken, so they were matched by date, payee and amount'), warn);
  check('…and names the one that may be here twice', warn.includes(`1 transaction may now show twice: Everyday Checking, ${m}/${d}/${y}, ${plain.payee}`), warn);
  await shot('quicken-4-without-ids');
  await p.click('#form-dlg [data-imp-undo]');
  check('no page errors', errors.length === 0, errors.join(' | '));

  await b.close();
  fs.rmSync(dir, { recursive: true, force: true });
  console.log(results.join('\n'));
  process.exit(results.some((r) => r.startsWith('FAIL')) ? 1 : 0);
})().catch((e) => { console.log(results.join('\n')); console.error(e); process.exit(1); });
