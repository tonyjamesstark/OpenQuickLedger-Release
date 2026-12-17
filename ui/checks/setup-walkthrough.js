// First run, accounts and menu commands on an empty book (app-shell ticket 03).
// Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/setup-walkthrough.js http://127.0.0.1:8765/index.html <screenshot dir>
// Note: no ?sample. Each browser context is a new client of the dev server, with an empty book.
const { webkit } = require('playwright');
const path = require('path');
const fs = require('fs');
const settle = require('./settle');
const [url, out] = process.argv.slice(2);
const fx = (n) => path.join(__dirname, 'fixtures', n);
const results = [];
const check = (name, ok, detail = '') => results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`);
const d = new Date();
const today = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
// The recovery key step: print it (window.print stubbed), then Continue.
const keyStep = async (p) => {
  await p.evaluate(() => { window.print = () => {}; });
  await p.click('#gate [data-key-print]');
  await p.click('#gate [type=submit]');
};
const newPage = async (b) => settle(await (await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 })).newPage());

(async () => {
  const b = await webkit.launch();
  const p = await newPage(b);
  const errors = [];
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  const shot = (n) => p.screenshot({ path: `${out}/${n}.png` });
  const txt = (s) => p.$eval(s, (x) => x.innerText.replace(/\s+/g, ' ').trim());
  const open = async () => { await p.goto(url); await p.waitForSelector('body[data-ready]'); };
  const file = async (name) => {
    await p.click('[data-setup-file]');
    await p.setInputFiles('#import-file', fx(name));
    await p.waitForSelector('#form-dlg[open] h2');
    await p.idle();
  };
  const store = (text) => p.evaluate(async (t) => {
    const r = await fetch(`store?client=${localStorage.client}`, t == null ? {} : { method: 'POST', body: t });
    return r.text();
  }, text);

  await open();
  check('empty book opens on the welcome screen', (await txt('#gate h1')) === 'Welcome to OpenQuickLedger'
    && await p.evaluate(() => document.body.classList.contains('gated')));
  check('no sample data anywhere', await (async () => { const D = await p.book(); return D.accounts.length === 0 && D.reminders.length === 0; })()
    && (await p.textContent('#band-note')) === '');
  await shot('setup-1-welcome');
  await p.click('#gate [data-setup-go=start]');
  check('three ways to start', (await p.$$('#gate .rep-pick')).length === 3);
  p.once('dialog', (d) => d.dismiss());
  await p.click('[data-setup-quicken]');
  await p.idle();
  check('Quicken file: cancelling the picker says so', (await txt('#gate .gate-note')) === 'No file was chosen.');
  await shot('setup-2-start');

  // Bank files: each makes its account
  await p.click('#gate [data-setup-go=bank]');
  check('bank: Continue waits for an account', await p.$eval('#gate [data-setup-go=look]', (x) => x.disabled));
  await file('bofa-checking.qfx');
  check('first file: sets up its account', (await txt('#form-dlg h2')) === 'Set up the account for this file');
  check('name and kind come from the file', (await p.inputValue('#f-name')) === 'Checking ending 4821' && (await p.inputValue('#f-type')) === 'checking');
  check('balance comes from the file', (await p.inputValue('#f-bal')) === '4,167.89');
  await shot('setup-3-new-from-file');
  await p.keyboard.press('Enter');
  check('back on the bank step, file counted', (await txt('#gate .gate-note')).startsWith('Brought in 13 transactions')
    && (await txt('.setup-accts')).includes('Checking ending 4821 13 transactions · balance $4,167.89'), await txt('.setup-accts'));
  await file('costco-citi-7712.qfx');
  check('second file, unknown number: a new account is the choice', (await p.inputValue('#f-acct')) === 'new'
    && (await p.inputValue('#f-type')) === 'card' && !(await p.$eval('[data-new-fields]', (x) => x.hidden)));
  check('kind list for a file: bank kinds only', (await p.$$eval('#f-type option', (o) => o.length)) === 4);
  await p.selectOption('#f-acct', (await p.$eval('#f-acct option', (o) => o.value)));
  check('choosing an existing account hides the new-account fields', await p.$eval('[data-new-fields]', (x) => x.hidden));
  await p.selectOption('#f-acct', 'new');
  await p.fill('#f-name', 'Checking ending 4821');
  await p.keyboard.press('Enter');
  check('a name already in use is refused', (await txt('#form-dlg .form-err')).startsWith('There is already an account called'));
  await p.fill('#f-name', 'Costco Visa');
  await p.fill('#f-bal', '');
  await p.keyboard.press('Enter');
  await file('bofa-visa.csv');
  check('a .csv during setup: a new account is the choice', (await p.inputValue('#f-acct')) === 'new');
  await p.click('#form-dlg [data-form-cancel]');
  check('card made; empty balance keeps the file’s total', await (async () => { const a = (await p.book()).accounts.find((x) => x.name === 'Costco Visa'); return a.kind === 'card' && a.opening === 0 && a.acctNo === '7712'; })());
  await shot('setup-4-bank');

  // Look, done
  await p.click('#gate [data-setup-go=look]');
  await p.click('[data-setup-look=checkbook]');
  check('look applies at once', await p.evaluate(() => document.documentElement.dataset.look === 'checkbook')
    && (await p.getAttribute('[data-setup-look=checkbook]', 'aria-checked')) === 'true');
  await shot('setup-5-look');
  await p.click('#gate [data-setup-go=done]');
  check('done: counts', (await txt('#gate p')) === '2 accounts, 15 transactions.', await txt('#gate p'));
  await p.click('#gate [data-setup-go=back], #gate [data-setup-go=look]');
  check('Back goes to the look', (await txt('#gate h1')) === 'Choose how it looks');
  await p.click('#gate [data-setup-go=done]');
  check('done: the recovery key is the last step', (await txt('#gate')).includes('One last step: a recovery key'));
  await p.click('#gate [data-setup-go=finish]');
  check('Continue asks for the recovery key, with no way past it', (await txt('#gate h1')) === 'Save your recovery key'
    && await p.$eval('#gate [type=submit]', (x) => x.disabled) && !(await p.$('[data-gate-cancel]')));
  await shot('setup-6-key');
  await keyStep(p);
  check('printing the key and Continue opens the first register', !(await p.evaluate(() => document.body.classList.contains('gated')))
    && (await txt('.sheet-head h1')) === 'Checking ending 4821' && (await txt('.msg')).startsWith('Setup is finished'));
  await shot('setup-7-register');

  // Kept between launches
  await open();
  check('reopen: no setup, accounts kept', !(await p.evaluate(() => document.body.classList.contains('gated')))
    && (await p.$$('.side-item.acct')).length === 2 && (await txt('.headbal b')) === '$4,167.89');
  check('reopen: look kept', await p.evaluate(() => document.documentElement.dataset.look === 'checkbook'));

  // New account any time
  await p.click('[data-new-acct]');
  await p.fill('#f-name', 'House');
  await p.selectOption('#f-type', 'asset');
  await p.fill('#f-bal', '410,000');
  await p.keyboard.press('Enter');
  check('add account: register opens', (await txt('.sheet-head h1')) === 'House' && (await txt('.headbal b')) === '$410,000.00');
  await p.click('[data-new-acct]');
  await p.selectOption('#f-type', 'debt');
  check('loan: asks what is owed', (await txt('label[for=f-bal]')) === 'Amount owed today');
  await p.fill('#f-name', 'Mortgage');
  await p.fill('#f-bal', '87,409.35');
  await p.keyboard.press('Enter');
  check('loan is owed (negative)', (await txt('.headbal b')) === '−$87,409.35' && (await txt('#networth')) === '326,359.07', await txt('#networth'));
  await p.click('[data-undo]');
  check('undo removes the added account', (await p.$$('.side-item.acct')).length === 3);

  // Menu commands
  await p.click('.side-item.acct');
  await p.menu('txn-new');
  check('menu: New Transaction opens the new row', !!(await p.$('.register tr.editing')));
  await p.keyboard.press('Escape');
  await p.menu('txn-edit');
  check('menu: Edit with nothing picked says what to do', (await txt('.msg')) === 'Click a transaction first.');
  await p.menu('view-bills');
  check('menu: Bills', (await txt('.sheet-head h1')) === 'Bills');
  await p.menu('txn-new');
  check('menu: register command elsewhere says where to go', (await txt('.msg')).startsWith('Open an account’s register first'));
  await p.menu('rep-cat');
  check('menu: a report opens directly', (await txt('.sheet-head h1')) === 'Category Summary');
  await p.menu('look-drawer');
  check('menu: look', await p.evaluate(() => document.documentElement.dataset.look === 'drawer'));
  await p.menu('new-account');
  check('menu: New Account…', (await txt('#form-dlg h2')) === 'New account');
  await p.keyboard.press('Escape');

  // Menu commands while a transaction is being edited
  await p.click('.side-item.acct');
  await p.click('.register tbody tr[data-id]');
  const count = async () => (await p.book()).accounts.reduce((n, a) => n + a.txns.length, 0);
  const before = await count();
  const title = await txt('.sheet-head h1');
  await p.menu('txn-edit');
  const editing = await p.getAttribute('.register tr.editing', 'data-id');
  for (const id of ['txn-delete', 'txn-duplicate', 'bill-new', 'txn-schedule', 'reconcile', 'rep-cat', 'view-bills']) {
    await p.menu(id);
    const ok = (await txt('.msg')) === 'Save or cancel the transaction you are editing first.' && !(await p.$('#form-dlg[open]'))
      && (await count()) === before && (await p.getAttribute('.register tr.editing', 'data-id')) === editing
      && (await txt('.sheet-head h1')) === title;
    check(`menu while editing: ${id} is refused, nothing changes`, ok, `${await txt('.msg')} | ${await count()}/${before}`);
  }
  await p.menu('look-checkbook');
  check('menu while editing: the look still changes', await p.evaluate(() => document.documentElement.dataset.look === 'checkbook')
    && !!(await p.$('.register tr.editing')));
  await p.keyboard.press('Escape');

  // Every key in the browser's table is the key on its menu item, and every menu key is in the table
  const rs = fs.readFileSync(path.join(__dirname, '..', '..', 'src-tauri', 'src', 'menu.rs'), 'utf8');
  const fromMenu = Object.fromEntries([...rs.matchAll(/keyed\("([\w-]+)", "[^"]*", "([^"]+)"\)/g)].map(([, id, k]) => [
    (k.includes('Alt+') ? 'alt+' : '') + (k.includes('Shift+') ? 'shift+' : '') + k.split('+').at(-1).toLowerCase(), id]));
  const table = await p.evaluate(() => keys);
  check('menu keys and the browser key table agree', JSON.stringify(Object.entries(fromMenu).sort()) === JSON.stringify(Object.entries(table).sort()),
    JSON.stringify(fromMenu));

  // A file with a duplicated transaction makes its account with the file's balance
  const dupFile = path.join(out, 'dup-4999.qfx');
  const qfx = fs.readFileSync(fx('bofa-checking.qfx'), 'utf8').replace('000012344821', '000012344999');
  const first = qfx.match(/<STMTTRN>[\s\S]*?<\/STMTTRN>\n/)[0];
  fs.writeFileSync(dupFile, qfx.replace(first, first + first));
  await p.setInputFiles('#import-file', dupFile);
  await p.waitForSelector('#form-dlg[open] h2');
  await p.idle();
  check('a file naming another account number: a new account is the choice, even from a register',
    (await p.inputValue('#f-acct')) === 'new');
  await p.click('#form-dlg [type=submit]');
  await p.waitForSelector('#form-dlg[open] .imp-sum');
  check('duplicate in the file: left out, balance is the file’s', (await txt('.imp-sum')).includes('1 was already here')
    && (await txt('.headbal b')) === '$4,167.89', await txt('.headbal b'));
  await p.click('#form-dlg [data-form-cancel]');

  // A card with a credit balance
  await p.click('[data-new-acct]');
  await p.fill('#f-name', 'Store card');
  await p.selectOption('#f-type', 'card');
  await p.fill('#f-bal', '-25.00');
  await p.keyboard.press('Enter');
  check('card with a credit (minus sign): balance is positive', (await txt('.headbal b')) === '$25.00', await txt('.headbal b'));


  // The key made in setup lets a password be turned on; a new key replaces it; both kept between launches
  await p.menu('settings');
  check('key from setup: Turn on password is offered', !!(await p.$('[data-pw-on]')) && !(await txt('.settings')).includes('Make a recovery key first'));
  await p.click('[data-key-new]');
  check('a new key says the old one stops working', (await txt('#gate')).includes('Your old key stops working'));
  await p.click('[data-key-save]');
  await p.click('#gate [type=submit]');
  check('new key in use: throw away the old one', (await txt('.msg')).startsWith('Your new recovery key is in use') && !!(await p.$('[data-pw-on]')));
  await p.click('[data-pw-on]');
  await p.fill('#f-pw1', 'maple street');
  await p.fill('#f-pw2', 'maple street');
  await p.keyboard.press('Enter');
  await open();
  check('reopen: asks for the password', (await txt('#gate h1')) === 'OpenQuickLedger' && !!(await p.$('#g-pw')));
  const fileDrop = async (pg) => pg.evaluate(async (text) => {
    const dt = new DataTransfer();
    dt.items.add(new File([text], 'drop.qfx'));
    document.body.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true }));
    await new Promise((r) => setTimeout(r, 300));
  }, fs.readFileSync(fx('costco-citi-7712.qfx'), 'utf8'));
  const nBefore = await count();
  await fileDrop(p);
  await p.idle();
  check('a file dropped on the password screen is ignored', !(await p.$('#form-dlg[open]')) && nBefore === await count());
  await p.fill('#g-pw', 'maple street');
  await p.keyboard.press('Enter');
  check('reopen: the saved password opens it', !(await p.evaluate(() => document.body.classList.contains('gated'))));
  const sec = (await p.book()).security;
  check('reopen: recovery key kept, made today by the clock', !!sec.keyHash && sec.keySaved === today, JSON.stringify(sec));

  // A damaged saved book
  for (const [what, text] of [['not JSON', '{oops'], ['the wrong shape', '{}'], ['accounts not a list', '{"seq":1,"accounts":5}']]) {
    await store(text);
    await open();
    check(`damaged book (${what}): warns, no setup, nothing saved over it`, (await txt('#band-note')).includes('damaged')
      && !(await p.evaluate(() => document.body.classList.contains('gated'))) && (await txt('#sheet h2')) === 'No accounts yet'
      && (await store()) === text);
    await p.click('[data-view=bills]');
    check(`damaged book (${what}): the warning stays on other screens`, (await txt('#band-note')).includes('damaged'));
  }

  // Typing accounts in by hand, from a fresh book
  const p2 = await newPage(b);
  p2.on('pageerror', (e) => errors.push(e.message));
  await p2.goto(url);
  await p2.waitForSelector('body[data-ready]');
  await p2.click('#gate [data-setup-go=start]');
  await p2.click('#gate [data-setup-go=hand]');
  await p2.goto(url);
  await p2.waitForSelector('body[data-ready]');
  check('quit part-way: setup reopens at the same step', (await p2.$eval('#gate h1', (x) => x.textContent)) === 'Your accounts');
  await p2.click('[data-setup-add]');
  await p2.keyboard.press('Enter');
  check('hand: a name is needed', (await p2.$eval('#form-dlg .form-err', (x) => x.textContent)).startsWith('Type a name'));
  await p2.fill('#f-name', 'Savings');
  await p2.selectOption('#f-type', 'savings');
  await p2.fill('#f-bal', '18,393.89');
  await p2.keyboard.press('Enter');
  check('hand: listed with its balance', (await p2.$eval('.setup-accts', (x) => x.innerText.replace(/\s+/g, ' ').trim())) === 'Savings balance $18,393.89');
  await p2.click('#gate [data-setup-go=start]');
  await p2.click('#gate [data-setup-go=bank]');
  await p2.click('[data-setup-file]');
  await p2.setInputFiles('#import-file', fx('bofa-checking.qfx'));
  await p2.waitForSelector('#form-dlg[open] h2');
  await p2.idle();
  await p2.selectOption('#f-acct', (await p2.$eval('#f-acct option', (o) => o.value)));
  await p2.click('#form-dlg [type=submit]');
  check('typed balance, then that account’s older downloads: balance stays as typed',
    (await p2.$eval('.setup-accts', (x) => x.innerText.replace(/\s+/g, ' ').trim())) === 'Savings 13 transactions · balance $18,393.89');
  await p2.click('#gate [data-setup-go=start]');
  await p2.click('#gate [data-setup-go=hand]');
  await p2.screenshot({ path: `${out}/setup-8-hand.png` });
  await p2.click('#gate [data-setup-go=look]');
  await p2.click('#gate [data-setup-go=done]');
  await p2.click('#gate [data-setup-go=finish]');
  await keyStep(p2);
  check('hand: register opens at the typed balance', (await p2.$eval('.sheet-head h1', (x) => x.textContent)) === 'Savings'
    && (await p2.$eval('.headbal b', (x) => x.textContent)) === '$18,393.89');

  // A file dropped on Welcome is brought in, and setup moves to the bank step
  const p3 = await newPage(b);
  p3.on('pageerror', (e) => errors.push(e.message));
  await p3.goto(url);
  await p3.waitForSelector('body[data-ready]');
  await fileDrop(p3);
  await p3.waitForSelector('#form-dlg[open] h2');
  await p3.idle();
  await p3.click('#form-dlg [type=submit]');
  check('a file dropped on Welcome: imported, setup on the bank step',
    (await p3.$eval('#gate h1', (x) => x.textContent)) === 'Bring in your bank files'
    && (await p3.$eval('#gate .gate-note', (x) => x.textContent)).startsWith('Brought in 2 transactions'),
    await p3.$eval('#gate h1', (x) => x.textContent));

  check('no page errors', !errors.length, errors.join(' | '));
  await b.close();
  console.log(results.join('\n'));
  process.exit(results.some((r) => r.startsWith('FAIL')) ? 1 : 0);
})().catch((e) => { console.log(results.join('\n')); console.error(e.message); process.exit(1); });
