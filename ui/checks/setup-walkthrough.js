// First run, accounts and menu commands on an empty book (app-shell ticket 03).
// Run: NODE_PATH=<dir with playwright> node ui/checks/setup-walkthrough.js "file://$PWD/ui/index.html" <screenshot dir>
// Note: no ?sample. Each browser context starts with empty storage, so the app starts empty.
const { webkit } = require('playwright');
const path = require('path');
const fs = require('fs');
const [url, out] = process.argv.slice(2);
const fx = (n) => path.join(__dirname, 'fixtures', n);
const results = [];
const check = (name, ok, detail = '') => results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`);

(async () => {
  const b = await webkit.launch();
  const ctx = await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  const p = await ctx.newPage();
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
  };

  await open();
  check('empty book opens on the welcome screen', (await txt('#gate h1')) === 'Welcome to OpenQuickLedger'
    && await p.evaluate(() => document.body.classList.contains('gated')));
  check('no sample data anywhere', await p.evaluate(() => D.accounts.length === 0 && D.reminders.length === 0 && !window.SAMPLE)
    && (await p.textContent('.band .sample')) === '');
  check('today is the real date', await p.evaluate(() => D.today === localToday()));
  await shot('setup-1-welcome');
  await p.click('#gate [data-setup-go=start]');
  check('three ways to start', (await p.$$('#gate .rep-pick')).length === 3);
  await p.click('[data-setup-quicken]', { force: true });
  check('Quicken file: says it is not ready', (await txt('#gate .gate-note')).includes('isn’t ready yet'));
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
  await p.waitForSelector('#form-dlg[open]', { state: 'detached' });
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
  await p.waitForSelector('#form-dlg[open]', { state: 'detached' });
  await file('bofa-visa.csv');
  check('a .csv during setup: a new account is the choice', (await p.inputValue('#f-acct')) === 'new');
  await p.click('#form-dlg [data-form-cancel]');
  check('card made; empty balance keeps the file’s total', await p.evaluate(() => { const a = D.accounts.find((x) => x.name === 'Costco Visa'); return a.kind === 'card' && a.opening === 0 && a.acctNo === '7712'; }));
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
  await p.click('#gate [data-setup-go=finish]');
  check('finish opens the first register', !(await p.evaluate(() => document.body.classList.contains('gated')))
    && (await txt('.sheet-head h1')) === 'Checking ending 4821' && (await txt('.msg')).startsWith('Setup is finished'));
  await shot('setup-6-register');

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
  await p.evaluate(() => menuCommand('txn-new'));
  check('menu: New Transaction opens the new row', !!(await p.$('.register tr.editing')));
  await p.keyboard.press('Escape');
  await p.evaluate(() => menuCommand('txn-edit'));
  check('menu: Edit with nothing picked says what to do', (await txt('.msg')) === 'Click a transaction first.');
  await p.evaluate(() => menuCommand('view-bills'));
  check('menu: Bills', (await txt('.sheet-head h1')) === 'Bills');
  await p.evaluate(() => menuCommand('txn-new'));
  check('menu: register command elsewhere says where to go', (await txt('.msg')).startsWith('Open an account’s register first'));
  await p.evaluate(() => menuCommand('rep-cat'));
  check('menu: a report opens directly', (await txt('.sheet-head h1')) === 'Category Summary');
  await p.evaluate(() => menuCommand('look-drawer'));
  check('menu: look', await p.evaluate(() => document.documentElement.dataset.look === 'drawer'));
  await p.evaluate(() => menuCommand('new-account'));
  check('menu: New Account…', (await txt('#form-dlg h2')) === 'New account');
  await p.keyboard.press('Escape');

  // Menu commands while a transaction is being edited
  await p.click('.side-item.acct');
  await p.click('.register tbody tr[data-id]');
  const count = () => p.evaluate(() => cur().txns.length);
  const before = await count();
  await p.evaluate(() => menuCommand('txn-edit'));
  const editing = await p.evaluate(() => { state.rep.id = null; return JSON.stringify(state.edit); });
  for (const id of ['txn-delete', 'txn-duplicate', 'bill-new', 'txn-schedule', 'reconcile', 'rep-cat', 'view-bills']) {
    await p.evaluate((x) => menuCommand(x), id);
    const ok = (await txt('.msg')) === 'Save or cancel the transaction you are editing first.' && !(await p.$('#form-dlg[open]'))
      && (await count()) === before && await p.evaluate((e) => JSON.stringify(state.edit) === e && state.view === 'account' && state.rep.id === null, editing);
    check(`menu while editing: ${id} is refused, nothing changes`, ok, `${await txt('.msg')} | ${await p.evaluate(() => JSON.stringify([state.view, state.rep.id, !!state.edit]))} ${await count()}/${before}`);
  }
  await p.evaluate(() => menuCommand('look-checkbook'));
  check('menu while editing: the look still changes', await p.evaluate(() => document.documentElement.dataset.look === 'checkbook' && !!state.edit));
  await p.keyboard.press('Escape');

  // Every key in the browser's table is the key on its menu item, and every menu key is in the table
  const rs = fs.readFileSync(path.join(__dirname, '..', '..', 'src-tauri', 'src', 'menu.rs'), 'utf8');
  const fromMenu = Object.fromEntries([...rs.matchAll(/keyed\("([\w-]+)", "[^"]*", "([^"]+)"\)/g)].map(([, id, k]) => [
    (k.includes('Alt+') ? 'alt+' : '') + (k.includes('Shift+') ? 'shift+' : '') + k.split('+').at(-1).toLowerCase(), id]));
  const table = await p.evaluate(() => KEYS);
  check('menu keys and the browser key table agree', JSON.stringify(Object.entries(fromMenu).sort()) === JSON.stringify(Object.entries(table).sort()),
    JSON.stringify(fromMenu));

  // A file with a duplicated transaction makes its account with the file's balance
  const dupFile = path.join(out, 'dup-4999.qfx');
  const qfx = fs.readFileSync(fx('bofa-checking.qfx'), 'utf8').replace('000012344821', '000012344999');
  const first = qfx.match(/<STMTTRN>[\s\S]*?<\/STMTTRN>\n/)[0];
  fs.writeFileSync(dupFile, qfx.replace(first, first + first));
  await p.setInputFiles('#import-file', dupFile);
  await p.waitForSelector('#form-dlg[open] h2');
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

  // The CSV balance today is the newest row's, whichever way the file runs
  const ledgers = await p.evaluate(() => [
    'Date,Description,Amount,Running Bal.\n12/09/2026,B,-10.00,90.00\n12/01/2026,A,-5.00,100.00\n',
    'Date,Description,Amount,Running Bal.\n12/01/2026,A,-5.00,100.00\n12/09/2026,B,-10.00,90.00\n',
  ].map((t) => parseCSV(t).ledger));
  check('csv balance: newest row, newest-first or oldest-first', ledgers.join() === '9000,9000', ledgers.join());

  check('today follows the clock', await p.evaluate(() => { D.today = '2000-01-01'; renderAll(); return D.today === localToday(); }));

  // Recovery key before password; both kept between launches
  await p.evaluate(() => menuCommand('settings'));
  check('no recovery key: no Turn on password', !(await p.$('[data-pw-on]')) && (await txt('.settings')).includes('Make a recovery key first'));
  await p.click('[data-key-new]');
  check('first key: no talk of an old key', !(await txt('#gate')).includes('old key'));
  await p.click('[data-key-save]');
  await p.click('#gate [type=submit]');
  check('key made: password can be turned on', (await txt('.msg')).startsWith('Your recovery key is made') && !!(await p.$('[data-pw-on]')));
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
  const nBefore = await p.evaluate(() => D.accounts.reduce((n, a) => n + a.txns.length, 0));
  await fileDrop(p);
  check('a file dropped on the password screen is ignored', !(await p.$('#form-dlg[open]'))
    && nBefore === await p.evaluate(() => D.accounts.reduce((n, a) => n + a.txns.length, 0)));
  await p.fill('#g-pw', 'maple street');
  await p.keyboard.press('Enter');
  check('reopen: the saved password opens it', !(await p.evaluate(() => document.body.classList.contains('gated'))));
  check('reopen: recovery key kept', await p.evaluate(async () => D.security.keyHash && D.security.keySaved === D.today));

  // A damaged saved book
  for (const [what, text] of [['not JSON', '{oops'], ['the wrong shape', '{}'], ['accounts not a list', '{"seq":1,"accounts":5}']]) {
    await p.evaluate((t) => localStorage.setItem('book', t), text);
    await open();
    check(`damaged book (${what}): warns, no setup, nothing saved over it`, (await txt('.band .sample')).includes('damaged')
      && !(await p.evaluate(() => document.body.classList.contains('gated'))) && (await txt('#sheet h2')) === 'No accounts yet'
      && await p.evaluate((t) => localStorage.getItem('book') === t, text));
    await p.click('[data-view=bills]');
    check(`damaged book (${what}): the warning stays on other screens`, (await txt('.band .sample')).includes('damaged'));
  }

  // Typing accounts in by hand, from a fresh book
  const p2 = await (await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 })).newPage();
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
  await p2.selectOption('#f-acct', (await p2.$eval('#f-acct option', (o) => o.value)));
  await p2.click('#form-dlg [type=submit]');
  await p2.waitForSelector('#form-dlg[open]', { state: 'detached' });
  check('typed balance, then that account’s older downloads: balance stays as typed',
    (await p2.$eval('.setup-accts', (x) => x.innerText.replace(/\s+/g, ' ').trim())) === 'Savings 13 transactions · balance $18,393.89');
  await p2.click('#gate [data-setup-go=start]');
  await p2.click('#gate [data-setup-go=hand]');
  await p2.screenshot({ path: `${out}/setup-7-hand.png` });
  await p2.click('#gate [data-setup-go=look]');
  await p2.click('#gate [data-setup-go=done]');
  await p2.click('#gate [data-setup-go=finish]');
  check('hand: register opens at the typed balance', (await p2.$eval('.sheet-head h1', (x) => x.textContent)) === 'Savings'
    && (await p2.$eval('.headbal b', (x) => x.textContent)) === '$18,393.89');

  // A file dropped on Welcome is brought in, and setup moves to the bank step
  const p3 = await (await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 })).newPage();
  p3.on('pageerror', (e) => errors.push(e.message));
  await p3.goto(url);
  await p3.waitForSelector('body[data-ready]');
  await fileDrop(p3);
  await p3.waitForSelector('#form-dlg[open] h2');
  await p3.click('#form-dlg [type=submit]');
  await p3.waitForSelector('#form-dlg[open]', { state: 'detached' });
  check('a file dropped on Welcome: imported, setup on the bank step',
    (await p3.$eval('#gate h1', (x) => x.textContent)) === 'Bring in your bank files'
    && (await p3.$eval('#gate .gate-note', (x) => x.textContent)).startsWith('Brought in 2 transactions'),
    await p3.$eval('#gate h1', (x) => x.textContent));

  check('no page errors', !errors.length, errors.join(' | '));
  await b.close();
  console.log(results.join('\n'));
  process.exit(results.some((r) => r.startsWith('FAIL')) ? 1 : 0);
})().catch((e) => { console.log(results.join('\n')); console.error(e.message); process.exit(1); });
