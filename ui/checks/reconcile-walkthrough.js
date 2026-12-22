// Reconcile walkthrough (ticket 05). Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/reconcile-walkthrough.js http://127.0.0.1:8765/index.html?sample <screenshot dir>
// Worked sample: Acme Visa statement of 12/8/2026. Previous balance 1,996.46; charges 64.20 + 82.15 + 23.48 + 58.40 + 15.49
// + interest 14.32; payment 1,102.65; new balance 1,151.85. Netflix (15.49) starts unticked, so the difference starts at 15.49.
const { webkit } = require('playwright');
const settle = require('./settle');
const [url, out] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`);

(async () => {
  const b = await webkit.launch();
  const p = settle(await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 }));
  const errors = [];
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.goto(url);
  const shot = (n) => p.screenshot({ path: `${out}/${n}.png` });
  const txt = (s) => p.$eval(s, (x) => x.textContent.replace(/\s+/g, ' ').trim());
  const diff = () => txt('.diff b');
  const sections = () => p.$$eval('.recon tr.sect h2', (h) => h.map((x) => x.textContent.replace(/\s+/g, ' ').trim()));
  const tickOf = (payee) => p.$$eval('.recon tr[data-rtx]', (r, py) => r.find((x) => x.querySelector('.who').textContent.includes(py))?.dataset.rtx, payee);

  await p.click('[data-acct=visa]');
  check('register says when it was last reconciled', (await txt('.sheet-head .sub')).includes('last reconciled to the Nov 8 statement'));
  await p.click('.register tbody tr[data-id]');
  await p.keyboard.press('Control+l');
  check('Ctrl-L opens the statement step', await p.evaluate(() => document.querySelector('#form-dlg').open));
  check('statement date defaults to a month after the last one', (await p.inputValue('#f-date')) === '12/8/2026');
  check('shows the previous balance to compare', (await txt('#form-dlg .form-note')).includes('1,996.46'));
  await p.keyboard.press('Enter');
  check('missing balance refused in plain words', (await txt('.form-err')).startsWith('Type the ending balance from the statement'));
  await p.fill('#f-bal', '1');
  check('typing clears the error', (await p.textContent('.form-err')) === '');
  await p.fill('#f-bal', '1,151.85');
  await p.fill('#f-int', '14.32');
  await shot('05-statement');
  await p.keyboard.press('Enter');

  check('difference starts at 15.49', (await diff()) === '15.49', await diff());
  check('difference explained in words', (await txt('.diff .why')).includes('The statement is 15.49 more than your cleared transactions.'));
  check('the hint names the transaction that matches', (await txt('.recon-hint')).includes('“Netflix” on Dec 7 is exactly 15.49'), await txt('.recon-hint'));
  const math = await p.$eval('.recon-math', (x) => x.innerText.replace(/\s+/g, ' ').trim());
  check('math strip adds up', math === 'Last statement 1,996.46 + Charges cleared (5) 242.55 − Payments and credits cleared (1) 1,102.65 = Cleared balance 1,136.36 Statement ending balance 1,151.85', math);
  const s = await sections();
  check('groups with what is left to tick', s.join(' | ') === 'Payments and credits 1 of 1 cleared | Charges 5 of 6 cleared | After the statement date 0 of 1 cleared', s.join(' | '));
  check('interest added, dated the statement date, ticked', await p.$eval(`[data-rtick="${await tickOf('Interest charge')}"]`, (c) => c.checked && c.closest('tr').textContent.includes('Dec 8')));
  check('difference is the largest number on screen', await p.evaluate(() => {
    const size = (el) => parseFloat(getComputedStyle(el).fontSize);
    const d = size(document.querySelector('.diff b'));
    return [...document.querySelectorAll('#sheet *')].every((el) => el.closest('.diff') || size(el) < d);
  }));
  await shot('05-reconcile-off');

  await p.click('[data-rfinish]');
  check('Finish while off asks first', (await txt('#form-title')) === 'Not balanced yet');
  check('Keep looking is the default button', await p.evaluate(() => document.activeElement.textContent === 'Keep looking'));
  await shot('05-not-balanced');
  await p.keyboard.press('Enter');
  check('Return keeps looking', !(await p.evaluate(() => document.querySelector('#form-dlg').open)));

  await p.click(`tr[data-rtx="${await tickOf('Netflix')}"] .who`);
  check('clicking the row ticks it: balanced', (await diff()) === '0.00' && (await txt('.diff .why')).includes('Balanced'));
  check('screen reader hears Balanced', (await p.textContent('#live')) === 'Balanced');
  await shot('05-balanced');

  // keyboard: arrows move, Space unticks, Ctrl-Z puts it back
  await p.focus('.rtick');
  await p.keyboard.press('ArrowDown');
  await p.keyboard.press('ArrowDown');
  const focused = await p.evaluate(() => document.activeElement.closest('tr').querySelector('.who').textContent);
  await p.keyboard.press('Space');
  check('Space unticks the focused row', (await diff()) !== '0.00', `${focused} → ${await diff()}`);
  check('focus stays on that row', await p.evaluate((f) => document.activeElement.closest('tr').querySelector('.who').textContent === f, focused));
  await p.keyboard.press('Control+z');
  check('Ctrl-Z re-ticks it', (await diff()) === '0.00');

  // Add a missing transaction, then the reverse hint
  await p.click('[data-radd]');
  await p.fill('#f-payee', 'Late fee');
  await p.fill('#f-amt', '5');
  await shot('05-add-missing');
  await p.keyboard.press('Enter');
  check('added transaction is ticked and counted', (await diff()) === '5.00' && (await txt('.recon-hint')).includes('You marked “Late fee” on Dec 8 as cleared, and it is exactly 5.00'), await txt('.recon-hint'));
  await p.keyboard.press('Control+z');

  // Edit statement keeps ticks; Finish later keeps everything
  await p.click('[data-rstmt]');
  check('Edit statement shows what was typed', (await p.inputValue('#f-bal')) === '1,151.85' && (await p.inputValue('#f-int')) === '14.32');
  await p.keyboard.press('Enter');
  check('saving the statement does not duplicate interest', (await p.$$('.recon .who')).length === 8 && (await diff()) === '0.00');
  await p.click('[data-rlater]');
  check('Save and Finish Later returns to the register', (await txt('.msg')).includes('Your cleared marks are kept'));
  check('register says a reconcile is in progress', (await txt('.sheet-head .sub')).includes('reconcile in progress (Dec 8 statement)'));
  await p.click('[data-act=reconcile]');
  check('Reconcile… carries on with cleared marks kept', (await diff()) === '0.00' && (await txt('.msg')).includes('Your cleared marks were kept'));

  const rBefore = (await p.book()).accounts.find((a) => a.id === 'visa').txns.filter((t) => t.clr === 'R').length;
  await p.click('[data-rfinish]');
  check('Finish marks them R', (await txt('.msg')).includes('Reconciled to the Dec 8 statement. 7 transactions marked R.'), await txt('.msg'));
  const rs = await p.$$eval('.register .tick[data-state=R]', (x) => x.length);
  check('register shows 7 more R', rs === rBefore + 7, `${rBefore} → ${rs}`);
  check('Home Depot (after the date) is still open', await p.$$eval('.register tbody tr[data-id]', (r) => !r.findLast((x) => x.textContent.includes('Home Depot')).querySelector('.tick[data-state=R]')));
  check('RECONCILED stamp lands by the account name', (await p.getAttribute('.head-stamp', 'aria-label')) === 'Reconciled Dec 8'
    && (await p.$eval('.head-stamp', (x) => x.classList.contains('land'))));
  await p.click('.register tbody tr[data-id]');
  check('…stays while the message does, without landing again', !!(await p.$('.head-stamp:not(.land)')));
  await shot('05-finished-register');
  await p.click('[data-undo]');
  check('Undo takes the stamp away', !(await p.$('.head-stamp')));
  check('Undo puts the reconcile back in progress', (await txt('.sheet-head .sub')).includes('reconcile in progress'));

  // No history yet, and an adjustment
  await p.click('[data-acct=citi]');
  await p.click('[data-act=reconcile]');
  check('first reconcile: date defaults to today', (await p.inputValue('#f-date')) === '12/10/2026');
  await p.fill('#f-bal', '312.40');
  await p.keyboard.press('Enter');
  check('hint finds the unticked Costco Gas', (await txt('.recon-hint')).includes('“Costco Gas” on Dec 3 is exactly 24.99'));
  await p.click('[data-rfinish]');
  await p.click('[data-radjust]');
  check('adjustment finishes with a plain message', (await txt('.msg')).includes('An adjustment of 24.99 was added.'), await txt('.msg'));
  check('adjustment row is in the register, reconciled', await p.$$eval('.register tbody tr[data-id]', (r) => !!r.find((x) => x.textContent.includes('Reconcile adjustment'))?.querySelector('.tick[data-state=R]')));

  await p.click('[data-acct=cu]');
  check('closed account: Reconcile disabled', await p.isDisabled('[data-act=reconcile]'));

  // looks and sizes
  await p.click('[data-acct=visa]');
  await p.click('[data-act=reconcile]');
  await p.click(`tr[data-rtx="${await tickOf('Netflix')}"] .who`);
  for (const look of ['drawer', 'checkbook']) {
    await p.click(`.seg [data-look=${look}]`);
    for (const [w, h] of [[1280, 800], [1920, 1080]]) {
      await p.setViewportSize({ width: w, height: h });
      await shot(`05-reconcile-${look}-${w}`);
    }
    await p.setViewportSize({ width: 1280, height: 800 });
  }
  check('no console errors', errors.length === 0, errors.join(' | '));
  console.log(results.join('\n'));
  await b.close();
})();
