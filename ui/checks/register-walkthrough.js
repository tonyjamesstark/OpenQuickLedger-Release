// Register walkthrough (tickets 02-03). Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/register-walkthrough.js http://127.0.0.1:8765/index.html?sample <screenshot dir>
const { webkit } = require('playwright');
const [url, out] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => { results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`); };

(async () => {
  const b = await webkit.launch();
  const p = require('./settle')(await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 }));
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
  check('Ctrl-N opens a new editing row with date focused', await p.evaluate(() => document.activeElement.name === 'edit.date'));
  await p.keyboard.press('t'); await p.keyboard.press('-');
  check('date keys: t then − gives yesterday', (await p.inputValue('.editing [name="edit.date"]')) === '12/9/2026', await p.inputValue('.editing [name="edit.date"]'));
  await p.keyboard.press('Tab'); await p.keyboard.press('Tab');
  await p.keyboard.type('Chevron'); await p.keyboard.press('Tab');
  check('payee autofill fills category', (await p.inputValue('.editing [name="edit.cat"]')) === 'Auto: Fuel');
  check('autofill focuses the amount', await p.evaluate(() => document.activeElement.name === 'edit.out'));
  await shot('03-edit-autofill');
  await p.keyboard.type('61.20'); await p.keyboard.press('Enter');
  check('Return saves: one more row', (await rows()) === before + 1);
  check('save message', (await msg()).includes('Added “Chevron”, 61.20.'), await msg());
  await shot('03-saved');
  await p.keyboard.press('Control+z');
  check('Ctrl-Z undoes the add', (await rows()) === before);
  await p.keyboard.press('Control+Shift+z');
  check('Shift-Ctrl-Z redoes the add', (await rows()) === before + 1 && (await msg()).includes('Redid adding “Chevron”.'), await msg());
  await p.keyboard.press('Control+z');
  check('…and Ctrl-Z undoes it again', (await rows()) === before);

  // validation
  await p.click('[data-new]');
  await p.fill('.editing [name="edit.payee"]', 'Test');
  await p.keyboard.press('Enter');
  check('missing amount refused with plain message', (await p.textContent('.err')).includes('Type an amount under Payment or Deposit'), await p.textContent('.err'));
  await p.fill('.editing [name="edit.date"]', '13/45/2026');
  await p.fill('.editing [name="edit.out"]', '5');
  await p.keyboard.press('Enter');
  check('bad date refused', (await p.textContent('.err')).includes('month/day/year'));
  await shot('03-error');
  await p.click('[data-cancel]');
  check('Cancel leaves no editing row', !(await p.$('.editing')));

  // transfer creates the other side
  await p.click('[data-new]');
  await p.fill('.editing [name="edit.payee"]', 'Card payment');
  await p.fill('.editing [name="edit.cat"]', 'Transfer: Costco Citi Visa');
  await p.fill('.editing [name="edit.out"]', '100');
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
  await p.fill('#split-dlg [name="split.2.amt"]', '400');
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

  // a split's transfer line (the principal) keeps its leg in the Mortgage account in step
  await p.locator('[data-split-open]').last().click();
  await p.fill('#split-dlg [name="split.0.amt"]', '400.00');
  await p.click('[data-adjust]');
  await p.click('[data-split-done]');
  await p.click('[data-save]');
  await p.click('[data-acct=mort]');
  const legs = await p.$$eval('.register tbody tr[data-id]', (r) => r.map((x) => x.textContent.replace(/\s+/g, ' ')));
  check('the principal line’s new amount shows in Mortgage', legs.at(-1).includes('Mr. Cooper') && legs.at(-1).includes('400.00')
    && legs.at(-1).includes('Transfer: BofA Checking') && legs.length === 24, `${legs.length}: ${legs.at(-1)}`);
  await p.locator('.register tbody tr[data-id]').last().dblclick();
  check('its leg there points back to the split', !(await p.$('.editbar')) && (await msg()).startsWith('This is one line of a split in BofA Checking'), await msg());
  await p.click('[data-acct=chk]');
  await p.keyboard.press('Control+z');

  // filters and search
  await p.selectOption('[name="filter.status"]', 'unc');
  const unc = await rows();
  await p.fill('[name="filter.q"]', 'at&t');
  check('status filter + search narrows to AT&T', (await rows()) === 1 && unc >= 2, `${unc} → ${await rows()}`);
  await p.fill('[name="filter.q"]', 'zzzz');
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

  // keys work with nothing focused: a register just opened from the sidebar, and after Esc on a new transaction
  const sel = () => p.evaluate(() => ({ id: document.querySelector('#rows tr[aria-selected="true"]')?.dataset.id ?? null, active: document.activeElement.tagName }));
  await p.click('[data-acct=sav]');
  await p.click('[data-acct=chk]');
  await p.keyboard.press('ArrowUp');
  let s1 = await sel();
  check('↑ after opening a register from the sidebar selects a row', s1.id !== null && s1.active === 'TR', JSON.stringify(s1));
  await p.keyboard.press('ArrowUp');
  const s2 = await sel();
  check('…and ↑ again moves up', s2.id !== null && s2.id !== s1.id, JSON.stringify(s2));
  await p.keyboard.press('Enter');
  check('…and Return edits it', !!(await p.$('.editing')));
  await p.keyboard.press('Escape');
  await p.click('[data-new]');
  await p.keyboard.press('Escape');
  check('Esc on a new transaction leaves no editing row', !(await p.$('.editing')));
  await p.keyboard.press('ArrowDown');
  s1 = await sel();
  check('↓ after Esc on a new transaction selects a row', s1.id !== null && s1.active === 'TR', JSON.stringify(s1));
  await p.keyboard.press('Delete');
  check('…and Delete removes it with an Undo', (await rows()) === before - 1 && !!(await p.$('[data-undo]')), await msg());
  if (await p.$('[data-undo]')) await p.click('[data-undo]');

  // memo and the details panel
  await p.click('[data-acct=chk]');
  const kroger = p.locator('#rows tr[data-id]').filter({ hasText: 'Kroger' }).last();
  await kroger.locator('td').nth(1).click();
  await p.keyboard.press('Enter');
  await p.fill('.editbar [name="edit.memo"]', 'birthday cake');
  await p.press('.editbar [name="edit.memo"]', 'Enter');
  check('a memo is saved and shown under the payee', (await kroger.locator('.memo').textContent().catch(() => '')) === 'birthday cake');
  check('details start hidden', !(await p.$('#details')));
  await kroger.locator('td').nth(1).click();
  await p.click('[data-act=details]');
  let det = await p.textContent('#details').catch(() => '');
  check('Details button shows the selected transaction with its memo', det.includes('Kroger') && det.includes('birthday cake'), det);
  check('…and the button reads as pressed', (await p.getAttribute('[data-act=details]', 'aria-pressed')) === 'true');
  const payeeW = () => p.evaluate(() => document.querySelector('table.register thead th:nth-child(4)').getBoundingClientRect().width);
  check('at 1280 the Payee column keeps its room', (await payeeW()) > 150, String(await payeeW()));
  await p.setViewportSize({ width: 1700, height: 950 });
  const side = await p.evaluate(() => { const r = document.querySelector('#details').getBoundingClientRect(); return r.height > 400 && r.width < 400; });
  check('at 1700 details sit beside the register, Payee still readable', side && (await payeeW()) > 150, String(await payeeW()));
  await p.setViewportSize({ width: 1280, height: 800 });
  await p.locator('#rows tr[data-id]').filter({ hasText: 'Mr. Cooper' }).last().locator('td').nth(1).click();
  det = await p.textContent('#details');
  check('a split shows its lines, transfer lines as links', det.includes('Split into') && !!(await p.$('#details button[data-go] >> text=Transfer: Mortgage')), det);
  await p.click('#details >> text=Transfer: Mortgage');
  check('…and the link opens the other account at the leg', (await p.textContent('h1')).includes('Mortgage'));
  det = await p.textContent('#details');
  check('the leg says where its split lives, Edit is off', det.includes('One line of a split in BofA Checking.') && await p.isDisabled('#details .details-acts button'), det);
  await p.click('#details >> text=Go to');
  check('…and Go to returns to the split', (await p.textContent('h1')).includes('BofA Checking'));
  await p.click('[data-details-close]');
  check('the close button hides details', !(await p.$('#details')));
  await p.menu('details');
  check('View > Show or Hide Details shows them again', !!(await p.$('#details')));
  await p.menu('details');

  // sort by column header, from a register opened fresh (nothing selected)
  await p.click('[data-acct=sav]');
  await p.click('[data-acct=chk]');
  const col = (n) => p.$$eval('#rows tr[data-id]', (rs, n) => rs.map(r => r.cells[n].textContent.trim()), n);
  const cents = (xs) => xs.map(x => x ? Math.round(parseFloat(x.replace(/,/g, '')) * 100) : null);
  await p.click('[data-sort=out]');
  let pay = cents(await col(5));
  let n = pay.indexOf(null);
  check('Payment header sorts smallest payment first, blanks last', n > 0 && pay.slice(0, n).every((x, i, a) => !i || a[i - 1] <= x) && pay.slice(n).every(x => x === null));
  check('…the header says so, and Balance goes blank off date order', (await p.getAttribute('th:has([data-sort=out])', 'aria-sort')) === 'ascending' && (await col(7)).every(x => x === ''));
  check('…and the list shows its top', (await p.$eval('.table-wrap', e => e.scrollTop)) === 0);
  await p.click('[data-sort=out]');
  pay = cents(await col(5));
  check('clicking again sorts largest first, blanks still last', pay[0] >= pay[1] && pay[0] === Math.max(...pay.filter(x => x !== null)) && pay.at(-1) === null);
  await p.keyboard.press('ArrowDown');
  check('arrow keys follow the sorted order', (await p.getAttribute('#rows tr[aria-selected="true"]', 'data-id')) === (await p.getAttribute('#rows tr[data-id] >> nth=0', 'data-id')));
  await p.click('[data-sort=payee]');
  const names = (await col(3)).map(x => x.toLowerCase());
  check('Payee header sorts A to Z', names.every((x, i) => !i || names[i - 1].localeCompare(x, 'en') <= 0 || names[i - 1] <= x));
  await p.click('[data-sort=date]');
  check('Date header brings the running balance back', (await col(7)).every(x => x !== ''));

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
      await p.fill('.editing [name="edit.payee"]', 'Chevron');
      await p.press('.editing [name="edit.payee"]', 'Tab');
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
