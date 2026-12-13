// Register walkthrough (tickets 02-03). Run: NODE_PATH=<dir with playwright> node ui/checks/register-walkthrough.js "file://$PWD/ui/index.html?sample" <screenshot dir>
const { webkit } = require('playwright');
const [url, out] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => { results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`); };

(async () => {
  const b = await webkit.launch();
  const p = await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  const errors = [];
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.goto(url);
  const rows = () => p.$$eval('.register tbody tr[data-id]:not(.editing)', (r) => r.length);
  const msg = () => p.textContent('.msg');
  const shot = (n) => p.screenshot({ path: `${out}/${n}.png` });

  // keyboard-only new transaction with autofill and date keys
  let before = await rows();
  await p.click('.register tbody tr[data-id]');
  await p.keyboard.press('Control+n');
  check('Ctrl-N opens a new editing row with date focused', await p.evaluate(() => document.activeElement.name === 'date'));
  await p.keyboard.press('t'); await p.keyboard.press('-');
  check('date keys: t then − gives yesterday', (await p.inputValue('.editing [name=date]')) === '12/9/2026', await p.inputValue('.editing [name=date]'));
  await p.keyboard.press('Tab'); await p.keyboard.press('Tab');
  await p.keyboard.type('Chevron'); await p.keyboard.press('Tab');
  check('payee autofill fills category', (await p.inputValue('.editing [name=cat]')) === 'Auto: Fuel');
  check('autofill focuses the amount', await p.evaluate(() => document.activeElement.name === 'out'));
  await shot('03-edit-autofill');
  await p.keyboard.type('61.20'); await p.keyboard.press('Enter');
  check('Return saves: one more row', (await rows()) === before + 1);
  check('save message', (await msg()).includes('Added “Chevron”, 61.20.'), await msg());
  await shot('03-saved');
  await p.keyboard.press('Control+z');
  check('Ctrl-Z undoes the add', (await rows()) === before);

  // validation
  await p.click('[data-new]');
  await p.fill('.editing [name=payee]', 'Test');
  await p.keyboard.press('Enter');
  check('missing amount refused with plain message', (await p.textContent('.err')).includes('Type an amount under Payment or Deposit'), await p.textContent('.err'));
  await p.fill('.editing [name=date]', '13/45/2026');
  await p.fill('.editing [name=out]', '5');
  await p.keyboard.press('Enter');
  check('bad date refused', (await p.textContent('.err')).includes('month/day/year'));
  await shot('03-error');
  await p.click('[data-cancel]');
  check('Cancel leaves no editing row', !(await p.$('.editing')));

  // transfer creates the other side
  await p.click('[data-new]');
  await p.fill('.editing [name=payee]', 'Card payment');
  await p.fill('.editing [name=cat]', 'Transfer: Costco Citi Visa');
  await p.fill('.editing [name=out]', '100');
  await p.click('[data-save]');
  await p.click('[data-acct=citi]');
  const citi = await p.$$eval('.register tbody tr[data-id]', (r) => r.map((x) => x.textContent.replace(/\s+/g, ' ')));
  check('transfer appears in Costco Citi Visa as a 100.00 payment', citi.some((t) => t.includes('Card payment') && t.includes('Transfer: BofA Checking') && t.includes('100.00')), citi.at(-1));
  await p.click('[data-acct=chk]');
  before = await rows();

  // split window
  await p.locator('[data-split-open]').last().click();
  check('Split window opens', await p.evaluate(() => document.querySelector('#split-dlg').open));
  await shot('03-split');
  await p.fill('#split-dlg [data-line="2"][name=amt]', '400');
  check('unbalanced split: Done disabled', await p.isDisabled('[data-split-done]'));
  check('left to assign shows 25.00', (await p.textContent('.split-sum')).includes('25.00'));
  await shot('03-split-off');
  await p.click('[data-adjust]');
  check('Make the amount: Done enabled', !(await p.isDisabled('[data-split-done]')));
  await p.click('[data-split-done]');
  await p.click('[data-save]');
  const mort = await p.$$eval('.register tbody tr[data-id]', (r) => r.map((x) => x.textContent.replace(/\s+/g, ' ')).findLast((t) => t.includes('Mr. Cooper')));
  check('split saved with new total 1,587.88', mort.includes('1,587.88'), mort);
  await p.keyboard.press('Control+z');

  // filters and search
  await p.selectOption('[data-filter=status]', 'unc');
  const unc = await rows();
  await p.fill('[data-filter=q]', 'at&t');
  check('status filter + search narrows to AT&T', (await rows()) === 1 && unc >= 2, `${unc} → ${await rows()}`);
  await p.fill('[data-filter=q]', 'zzzz');
  check('empty state with Reset', !!(await p.$('tr.empty [data-reset]')));
  await shot('03-empty');
  await p.click('tr.empty [data-reset]');
  check('Reset restores all rows', (await rows()) === before);

  // keyboard select, delete, undo
  await p.click('.register tbody tr[data-id]:nth-last-child(5)');
  await p.keyboard.press('ArrowDown');
  await shot('03-focus');
  await p.keyboard.press('Delete');
  check('Delete key removes the row with an Undo', (await rows()) === before - 1 && !!(await p.$('[data-undo]')), await msg());
  await p.click('[data-undo]');
  check('Undo button restores it', (await rows()) === before);
  await p.keyboard.press('Enter');
  check('Return on a selected row edits it', !!(await p.$('.editing')));
  await p.keyboard.press('Escape');

  // closed and hidden accounts
  await p.click('[data-acct=cu]');
  check('closed account: notice, New disabled, no new row', !!(await p.$('.notice')) && (await p.isDisabled('[data-new].btn')) && !(await p.$('.newrow')));
  await shot('02-closed');
  check('hidden account not listed', !(await p.$('[data-acct=store]')));
  await p.click('[data-toggle-hidden]');
  check('Show hidden lists it', !!(await p.$('[data-acct=store]')));
  await shot('02-hidden-shown');

  // both looks at both sizes, with an editing row
  for (const look of ['drawer', 'checkbook']) {
    await p.click(`.seg [data-look=${look}]`);
    await p.click('[data-acct=chk]');
    for (const [w, h] of [[1280, 800], [1920, 1080]]) {
      await p.setViewportSize({ width: w, height: h });
      await p.click('[data-new]');
      await p.fill('.editing [name=payee]', 'Chevron');
      await p.press('.editing [name=payee]', 'Tab');
      await shot(`03-edit-${look}-${w}`);
      await p.keyboard.press('Escape');
      await p.locator('[data-split-open]').last().click();
      await shot(`03-split-${look}-${w}`);
      await p.keyboard.press('Escape');
    }
    await p.setViewportSize({ width: 1280, height: 800 });
  }
  check('no console errors', errors.length === 0, errors.join(' | '));
  console.log(results.join('\n'));
  await b.close();
})();
