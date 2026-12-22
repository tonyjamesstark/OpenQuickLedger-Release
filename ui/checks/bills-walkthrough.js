// Bills & Income walkthrough (ticket 04). Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/bills-walkthrough.js http://127.0.0.1:8765/index.html?sample <screenshot dir>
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
  const sections = () => p.$$eval('.bills tr.sect h2', (h) => h.map((x) => x.textContent.replace(/\s+/g, ' ').trim()));
  const rowText = (payee) => p.$$eval('.bills tbody tr[data-rid]', (r, py) => (r.find((x) => x.textContent.includes(py)) || {}).textContent?.replace(/\s+/g, ' '), payee);
  const rid = (payee) => p.$$eval('.bills tbody tr[data-rid]', (r, py) => r.find((x) => x.querySelector('.who').textContent.includes(py))?.dataset.rid, payee);
  const msg = () => p.textContent('.msg');

  check('sidebar shows 3 due', (await p.textContent('#due-count')) === '3 due', await p.textContent('#due-count'));
  await p.click('[data-view=bills]');
  const s = await sections();
  check('sections in order with counts', s.join(' | ') === 'Late 1 | Due in the next 7 days 2 | Due in the next 30 days 5 | Later 2 | Paid this month 5', s.join(' | '));
  check('late shown in words, not colour alone', (await rowText('City Water')).includes('4 days late'));
  check('due soon in words', (await rowText('State Farm')).includes('Due in 2 days'));
  check('entered rows carry the PAID / RECEIVED stamp', (await p.$$eval('.stamp', (x) => x.map((s) => s.textContent))).join(',') === 'Paid Dec 10,Paid Dec 9,Paid Dec 3,Received Dec 1,Received Dec 1');
  await shot('04-bills');

  // Enter with a changed amount, used for future bills too
  await p.click(`[data-enter="${await rid('City Water')}"]`);
  check('Enter dialog: late bill dated today', (await p.inputValue('#f-date')) === '12/10/2026');
  await p.fill('#f-amt', '71.25');
  await p.check('[name="form.future"]');
  await shot('04-enter-dialog');
  await p.keyboard.press('Enter');
  check('Return submits; message names next due', (await msg()).includes('Marked “City Water” as paid, 71.25, in Acme Checking. Next due Jan 6, 2027.'), await msg());
  check('stamp lands on the new entered row', !!(await p.$('.stamp.land')));
  await p.waitForTimeout(120);
  await shot('04-stamp-landing');
  const s2 = await sections(), dc = await p.textContent('#due-count');
  check('late section gone, sidebar 2 due', !s2.some((x) => /^Late \d/.test(x)) && dc === '2 due', JSON.stringify([s2, dc]));
  check('future amount now 71.25', (await rowText('City Water')).includes('71.25'));
  await p.click('[data-goto]');
  const sel = await p.$eval('.register tr[aria-selected=true]', (r) => r.textContent.replace(/\s+/g, ' '));
  check('Show in register selects the entered transaction', sel.includes('City Water') && sel.includes('71.25'), sel);
  await p.click('[data-view=bills]');
  await p.keyboard.press('Control+z');
  check('Undo restores the late bill', /^Late \d/.test((await sections())[0]));

  // Skip
  await p.click(`[data-skip="${await rid('State Farm')}"]`);
  check('Skip advances to next month', (await msg()).includes('Skipped “State Farm Insurance” due Dec 12. Next due Jan 12, 2027.'), await msg());

  // Transfer bill lands in the card account
  await p.click(`[data-enter="${await rid('Costco Citi Visa')}"]`);
  await p.click('#form-dlg [type=submit]');
  await p.click('[data-acct=citi]');
  const citi = await p.$$eval('.register tbody tr[data-id]', (r) => r.map((x) => x.textContent.replace(/\s+/g, ' ')));
  check('transfer bill shows as a payment in Costco Citi Visa', citi.some((t) => t.includes('Costco Citi Visa') && t.includes('312.40')), citi.at(-1));
  await p.click('[data-view=bills]');

  // Edit a reminder
  await p.click(`[data-edit-rem="${await rid('Netflix')}"]`);
  await p.fill('#f-amt', '17.99');
  await shot('04-edit-reminder');
  await p.click('#form-dlg [type=submit]');
  check('edited amount saved', (await rowText('Netflix')).includes('17.99'));

  // New reminder with validation and date keys
  await p.click('[data-new-rem]');
  await p.keyboard.press('Enter');
  check('empty payee refused in plain words', (await p.textContent('.form-err')) === 'Type who the payee is.');
  await p.fill('#f-payee', 'YMCA');
  check('typing clears the field error', !(await p.$('#f-payee[aria-invalid]')));
  await p.fill('#f-amt', '30');
  await p.click('#f-next'); await p.keyboard.press('t'); await p.keyboard.press('+');
  check('date keys in the form', (await p.inputValue('#f-next')) === '12/11/2026');
  await shot('04-new-reminder');
  await p.keyboard.press('Enter');
  check('new reminder listed as due tomorrow', (await rowText('YMCA'))?.includes('Due tomorrow'), await rowText('YMCA'));

  // Delete with undo
  await p.click(`[data-edit-rem="${await rid('YMCA')}"]`);
  await p.click('[data-del-rem]');
  check('delete removes it', !(await rowText('YMCA')));
  await p.click('[data-undo]');
  check('undo brings it back', !!(await rowText('YMCA')));

  // Esc closes a form without changes
  await p.click(`[data-edit-rem="${await rid('AT&T')}"]`);
  await p.fill('#f-amt', '1.00');
  await p.keyboard.press('Escape');
  check('Esc cancels without saving', (await rowText('AT&T')).includes('84.99'));

  // Schedule… from the register
  await p.click('[data-acct=chk]');
  await p.click('.register tbody tr[data-id]:nth-last-child(5)');
  const payee = await p.$eval('.register tr[aria-selected=true] td:nth-child(4)', (x) => x.textContent);
  await p.click('[data-act=schedule]');
  check('Schedule… prefills from the selected transaction', (await p.inputValue('#f-payee')) === payee, payee);
  await p.keyboard.press('Escape');

  // reduced motion: stamp appears without animation
  await p.emulateMedia({ reducedMotion: 'reduce' });
  await p.click('[data-view=bills]');
  await p.click(`[data-enter="${await rid('City Water')}"]`);
  await p.click('#form-dlg [type=submit]');
  check('reduced motion: no stamp animation', (await p.$eval('.stamp.land', (s) => getComputedStyle(s).animationName)) === 'none');
  await p.emulateMedia({ reducedMotion: 'no-preference' });

  for (const look of ['drawer', 'checkbook']) {
    await p.click(`.seg [data-look=${look}]`);
    for (const [w, h] of [[1280, 800], [1920, 1080]]) {
      await p.setViewportSize({ width: w, height: h });
      await shot(`04-bills-${look}-${w}`);
    }
    await p.setViewportSize({ width: 1280, height: 800 });
  }
  check('no console errors', errors.length === 0, errors.join(' | '));
  console.log(results.join('\n'));
  await b.close();
})();
