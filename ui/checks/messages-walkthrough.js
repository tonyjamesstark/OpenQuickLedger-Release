// Messages, errors and undo across screens (ticket 08). Run: NODE_PATH=<dir with playwright> node ui/checks/messages-walkthrough.js "file://$PWD/ui/index.html?sample" <screenshot dir>
const { webkit } = require('playwright');
const fs = require('fs');
const path = require('path');
const [url, out] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`);

// Source audit: the rules hold everywhere, not only on the paths walked below.
const ui = path.join(__dirname, '..');
const src = ['app.js', 'bills.js', 'reconcile.js', 'reports.js', 'import.js', 'settings.js', 'setup.js', 'menu.js'].map((f) => [f, fs.readFileSync(path.join(ui, f), 'utf8')]);
const all = src.map(([, s]) => s).join('\n');
check('no "are you sure" prompts (confirm/alert)', !/\b(confirm|alert)\(/.test(all));
check('every undo point is labelled', !/pushUndo\(\)/.test(all), (all.match(/pushUndo\(\)/g) || []).length + ' unlabelled');
const errors = [];
for (const [f, s] of src) {
  for (const m of s.matchAll(/\b(?:fail|formFail)\(\s*(`[^`]*`|"[^"]*")/g)) errors.push([f, m[1]]);
  for (const m of s.matchAll(/importError\(\s*(?:`[^`]*`|"[^"]*"),\s*(?:[^,]*\?\s*)?(`[^`]*`|"[^"]*")/g)) errors.push([f, m[1]]);
  for (const m of s.matchAll(/r\.err = ("[^"]+")/g)) errors.push([f, m[1]]);
}
const action = /\b(Type|Choose|Click|Check|Open|Reopen|Drop|Download|Use|Save)\b/i;
const vague = errors.filter(([, e]) => !action.test(e));
check(`all ${errors.length} error messages say what to do`, errors.length > 25 && !vague.length, vague.map(([f, e]) => `${f}: ${e}`).join(' | '));

(async () => {
  const b = await webkit.launch();
  const p = await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  const errs = [];
  p.on('pageerror', (e) => errs.push(e.message));
  await p.goto(url);
  const shot = (n) => p.screenshot({ path: `${out}/${n}.png` });
  const txt = async (s) => (await p.$(s)) ? p.$eval(s, (x) => x.innerText.replace(/\s+/g, ' ').trim()) : '';
  const rows = () => p.$$eval('.register tbody tr[data-id]', (r) => r.length);
  const rowOf = (payee) => p.$$eval('.register tbody tr[data-id]', (r, payee) => r.findLast((x) => x.children[3].textContent.includes(payee))?.dataset.id, payee);

  // Labelled undo in the register
  await p.click('[data-acct=chk]');
  const n0 = await rows();
  await p.click(`.register tr[data-id="${await rowOf('AT&T')}"] td:nth-child(4)`);
  await p.keyboard.press('Delete');
  check('delete says what went', (await txt('.msg')).startsWith('Deleted “AT&T”, 84.99.') && (await rows()) === n0 - 1);
  check('Undo button names what it undoes', (await p.getAttribute('.msg [data-undo]', 'aria-label')) === 'Undo deleting “AT&T”, 84.99');
  await shot('08-deleted');
  await p.click('.msg [data-undo]');
  check('undo says what it undid', (await txt('.msg')) === 'Undid deleting “AT&T”, 84.99.' && (await rows()) === n0);
  await shot('08-undid');

  // Reconciled transactions: unmark and delete, both undoable
  const ss = await rowOf('Social Security');
  await p.click(`.register tr[data-id="${ss}"] .tick[data-state=R]`);
  check('clicking R unmarks it, and says what that means', (await p.getAttribute(`.register tr[data-id="${ss}"] .tick`, 'data-state')) === 'c'
    && (await txt('.msg')).startsWith('“Social Security” is no longer marked reconciled.'));
  await p.keyboard.press('Control+z');
  check('Ctrl-Z puts the R back', (await p.getAttribute(`.register tr[data-id="${ss}"] .tick`, 'data-state')) === 'R'
    && (await txt('.msg')) === 'Undid unmarking “Social Security” as reconciled.');
  await p.click(`.register tr[data-id="${ss}"] td:nth-child(4)`);
  await p.keyboard.press('Delete');
  check('a reconciled transaction can be deleted, with a plain warning', (await txt('.msg')).includes('It had been reconciled, so the reconciled balance changed'));
  await p.keyboard.press('Control+z');
  check('…and undone', (await rows()) === n0);

  // Messages don't follow you to another screen; undo works from any screen
  await p.click(`.register tr[data-id="${await rowOf('Kroger')}"] td:nth-child(4)`);
  await p.keyboard.press('Delete');
  await p.click('[data-view=reports]');
  check('moving to another screen clears the message', (await txt('#sheet .msg')) === '');
  await p.click('[data-rep-open=txns]');
  await p.keyboard.press('Control+z');
  check('Ctrl-Z on Reports undoes and says so there', (await txt('.toolbar .msg')).startsWith('Undid deleting “Kroger”'));

  // Bills: skip, then undo by name
  await p.click('[data-view=bills]');
  const due = await p.$eval('.bills tr[data-rid] [data-skip]', (x) => x.closest('tr').dataset.rid);
  const payee = await p.$eval(`.bills tr[data-rid="${due}"] .clip`, (x) => x.firstChild.textContent.trim());
  await p.click(`.bills tr[data-rid="${due}"] [data-skip]`);
  check('Undo on Bills names the bill', (await p.getAttribute('.msg [data-undo]', 'aria-label')) === `Undo skipping “${payee}”`, payee);
  await p.click('.msg [data-undo]');
  check('…and undoes it', (await txt('.msg')) === `Undid skipping “${payee}”.`);
  await p.keyboard.press('Control+z');
  await p.keyboard.press('Control+z');
  await p.keyboard.press('Control+z');
  await p.keyboard.press('Control+z');
  check('nothing left to undo: said plainly', (await txt('.msg')) === 'Nothing to undo.');

  // Errors in place: what happened and what to do
  await p.click('[data-acct=chk]');
  await p.click('[data-new]');
  await p.fill('.editing [name=payee]', 'Test');
  await p.fill('.editing [name=out]', 'abc');
  await p.keyboard.press('Enter');
  check('bad amount: says how to type it', (await txt('.editbar .err')) === 'Type the payment as a number, for example 68.40.');
  await p.fill('.editing [name=out]', '5');
  await p.fill('.editing [name=cat]', 'Transfer: Nowhere');
  await p.keyboard.press('Enter');
  check('unknown transfer account: says to choose from the list', (await txt('.editbar .err')).endsWith('Choose one from the list.'));
  await shot('08-error');
  await p.keyboard.press('Escape');

  // Empty states say why and what to do
  await p.click('[data-toggle-hidden]');
  await p.click('[data-acct=store]');
  check('empty register: says how to add', (await txt('.register tr.empty')).startsWith('No transactions yet. Click New'));
  await p.click('[data-toggle-hidden]');
  await p.click('[data-view=reports]');
  for (const id of ['cat', 'payee', 'incexp', 'worth', 'txns']) {
    if (await p.$('[data-rep-list]')) await p.click('[data-rep-list]');
    await p.click(`[data-rep-open=${id}]`);
    await p.selectOption('[data-rep=range]', 'custom');
    await p.fill('[data-rep=from]', '1/1/2020'); await p.press('[data-rep=from]', 'Tab');
    await p.fill('[data-rep=to]', '12/31/2020'); await p.press('[data-rep=to]', 'Tab');
    const e = await txt('.rep-empty');
    check(`${id} report, dates before the records: empty state`, e.startsWith('Nothing to show for Jan 1 – Dec 31, 2020.') && e.includes('Your records start on Feb 29, 2024.') && !(await p.$('.chart')), e);
    if (id === 'cat') await shot('08-report-empty');
    await p.selectOption('[data-rep=range]', 'year');
  }
  await p.click('[data-rep-list]');
  await p.click('[data-rep-open=worth]');
  await p.selectOption('[data-rep=range]', 'custom');
  await p.fill('[data-rep=from]', '4/1/2024'); await p.press('[data-rep=from]', 'Tab');
  await p.fill('[data-rep=to]', '12/31/2024'); await p.press('[data-rep=to]', 'Tab');
  const ticks = await p.$$eval('.chart .gl i', (x) => x.map((i) => i.textContent));
  check('flat net worth: axis steps are whole, distinct amounts', ticks.length >= 4 && new Set(ticks).size === ticks.length && ticks.every((t) => !t.includes('.')), ticks.join(' / '));
  check('dates show the year once', !(await txt('.rep-months')).match(/, 2024, 2024/));
  await shot('08-worth-flat');
  await p.click('[data-rep-list]');
  await p.click('[data-rep-open=cat]');
  await p.selectOption('[data-rep=range]', 'lastyear');
  await p.selectOption('[data-rep=accts]', 'cu');
  check('one closed account, a year with nothing: names the account', (await txt('.rep-empty')).startsWith('Nothing to show for Jan 1 – Dec 31, 2025 in Credit Union Checking.'), await txt('.rep-empty'));

  check('no page errors', errs.length === 0, errs.join(' | '));
  await b.close();
  console.log(results.join('\n'));
})();
