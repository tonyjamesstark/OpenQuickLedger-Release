// Quicken 2017 habits: date keys, Cmd-E/D/R, Opt-Cmd-S/N, Edit button, Quicken words.
// Run: node ui/checks/quicken-keys-walkthrough.js "file://$PWD/ui/index.html?sample"
const { webkit } = require('playwright');
const [url] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => { results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`); };

(async () => {
  const b = await webkit.launch();
  const p = await b.newPage({ viewport: { width: 1280, height: 800 } });
  const errors = [];
  p.on('pageerror', (e) => errors.push(e.message));
  await p.goto(url);
  const txt = (sel) => p.$eval(sel, (e) => e.textContent.replace(/\s+/g, ' ').trim());
  const rows = () => p.$$eval('.register tbody tr[data-id]', (r) => r.length);
  const date = () => p.inputValue('.editing [name=date]');

  await p.click('.register tbody tr[data-id]');
  await p.keyboard.press('Meta+n');
  const seq = [
    ['t', '12/10/2026'], ['.', '12/17/2026'], ['>', '12/24/2026'], [',', '12/17/2026'], ['<', '12/10/2026'],
    ['w', '12/6/2026'], ['w', '11/29/2026'], ['k', '12/5/2026'], ['k', '12/12/2026'],
    ['m', '12/1/2026'], ['m', '11/1/2026'], ['h', '11/30/2026'], ['h', '12/31/2026'],
    ['y', '1/1/2026'], ['y', '1/1/2025'], ['r', '12/31/2025'], ['r', '12/31/2026'],
    ['t', '12/10/2026'], ['+', '12/11/2026'], ['-', '12/10/2026'],
  ];
  for (const [key, want] of seq) {
    await p.keyboard.press(key);
    const got = await date();
    check(`date key ${key} -> ${want}`, got === want, got);
  }
  await p.keyboard.press('Escape');

  await p.click('.register tbody tr[data-id]');
  await p.keyboard.press('Meta+e');
  check('Cmd-E edits the selected transaction', (await p.$$('.register tbody tr.editing')).length === 1);
  await p.keyboard.press('Escape');

  await p.click('.register tbody tr[data-id]');
  await p.keyboard.press('Meta+Alt+s');
  check('Opt-Cmd-S opens the split window', await p.evaluate(() => document.querySelector('#split-dlg').open));
  await p.keyboard.press('Escape');
  await p.click('.editing [name=payee]'); await p.keyboard.press('Escape');

  await p.click('.register tbody tr[data-id]');
  await p.keyboard.press('Meta+Alt+n');
  check('Opt-Cmd-N opens a new reminder', await p.evaluate(() => document.querySelector('#form-dlg').open));
  await p.keyboard.press('Escape');
  check('Esc closes the reminder window', !(await p.evaluate(() => document.querySelector('#form-dlg').open)));

  const heads = await p.$$eval('.register thead th', (t) => t.map((e) => e.textContent.trim()));
  check('checking columns say Payment and Deposit', heads.includes('Payment') && heads.includes('Deposit'), heads.join(' | '));
  await p.click('[data-acct=sav]');
  const savHeads = await p.$$eval('.register thead th', (t) => t.map((e) => e.textContent.trim()));
  check('savings columns say Withdrawal and Deposit', savHeads.includes('Withdrawal') && savHeads.includes('Deposit'), savHeads.join(' | '));
  await p.click('[data-acct=chk]');

  const before = await rows();
  await p.click('.register tbody tr[data-id]');
  const payee = await p.$eval('.register tbody tr[aria-selected=true]', (r) => r.children[3].textContent.trim());
  await p.keyboard.press('Meta+d');
  check('Cmd-D duplicates the selected transaction', (await rows()) === before + 1 && (await txt('.msg')).startsWith(`Duplicated “${payee}”`), await txt('.msg'));
  check('…and opens the copy for editing', (await p.inputValue('.editing [name=payee]')) === payee);
  await p.keyboard.press('Escape');

  await p.click('.register tbody tr[data-id]');
  await p.click('[data-act=edit]');
  check('Edit button edits the selected transaction', (await p.$$('.register tbody tr.editing')).length === 1);
  await p.keyboard.press('Escape');

  await p.selectOption('[data-filter=status]', 'uncat');
  check('Uncategorized filter: none in the sample data', (await rows()) === 0);
  await p.selectOption('[data-filter=status]', 'any');
  await p.click('.register tbody tr[data-id]');
  await p.keyboard.press('Meta+n');
  await p.fill('.editing [name=payee]', 'Corner Hardware');
  await p.fill('.editing [name=out]', '12.00');
  await p.press('.editing [name=out]', 'Enter');
  const all = await rows();
  await p.selectOption('[data-filter=status]', 'uncat');
  const uncat = await rows();
  const cats = await p.$$eval('.register tbody tr[data-id]', (r) => r.map((e) => e.children[4].textContent.trim()));
  check('Uncategorized filter keeps only rows with no category', uncat === 1 && uncat < all && cats.every((c) => !c || /uncategorized/i.test(c)), `${uncat} rows: ${[...new Set(cats)].join(', ')}`);
  await p.selectOption('[data-filter=status]', 'any');

  await p.click('[data-view=bills]');
  await p.keyboard.press('Meta+r');
  check('Cmd-R in Bills opens Mark as Paid', await p.evaluate(() => document.querySelector('#form-dlg').open) && (await txt('#form-title')).startsWith('Mark as Paid:'), await txt('#form-title'));
  await p.keyboard.press('Escape');

  check('no page errors', errors.length === 0, errors.join('; '));
  console.log(results.join('\n'));
  await b.close();
  process.exit(results.some((r) => r.startsWith('FAIL')) ? 1 : 0);
})();
