// All Transactions: every account in one list, its own filters and sort, and changes made right here.
// Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/all-walkthrough.js http://127.0.0.1:8765/index.html?sample <screenshot dir>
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
  const txt = (s) => p.$eval(s, (x) => x.textContent.replace(/\s+/g, ' ').trim());
  const rows = () => p.$$eval('.register tbody tr[data-id]', (r) => r.map((x) => ({ id: +x.dataset.id, acct: x.dataset.acct,
    date: x.children[1].textContent.trim(), clr: x.querySelector('.tick')?.dataset.state,
    payee: ((c) => { const k = c.cloneNode(true); k.querySelector('.memo')?.remove(); return k.textContent.trim(); })(x.children[3]) })));
  const book = await p.book();
  const shown = (hidden) => book.accounts.filter((a) => hidden || !a.hidden).reduce((n, a) => n + a.txns.length, 0);

  // A register filter set first must not carry over
  await p.selectOption('[name="filter.status"]', 'rec');
  await p.click('[data-view=all]');
  check('sidebar marks All Transactions as open', (await p.getAttribute('[data-view=all]', 'aria-current')) === 'true');
  check('heading', (await txt('h1')) === 'All Transactions');
  let r = await rows();
  check('every transaction of every shown account', r.length === shown(false), `${r.length} vs ${shown(false)}`);
  check('the count says so', (await txt('#all-count b')) === String(r.length));
  check('its own filters: not the register’s', (await p.inputValue('[name="filter.status"]')) === 'any');
  const accts = new Set(r.map((x) => x.acct));
  check('rows from several accounts, each with its account name', accts.size >= 5
    && await p.$$eval('.register tbody tr[data-id]', (rs) => rs.every((x) => x.children[2].textContent.trim().length > 0)), [...accts].join(', '));
  const iso = (id) => book.accounts.flatMap((a) => a.txns).find((t) => t.id === id).date;
  check('oldest first, newest at the bottom', r.every((x, i) => !i || iso(r[i - 1].id) <= iso(x.id)));
  check('scrolled to the newest', await p.$eval('.table-wrap', (w) => w.scrollTop > 0 && w.scrollTop + w.clientHeight >= w.scrollHeight - 2));
  await p.keyboard.press('ArrowUp');
  check('↑ with nothing selected selects the newest row', await p.evaluate(() =>
    document.activeElement.matches('#rows tr[aria-selected="true"]') && document.activeElement === document.querySelector('#rows tr:last-child')));
  await p.screenshot({ path: `${out}/all.png` });

  // Search and filters
  await p.fill('[name="filter.q"]', 'kroger');
  r = await rows();
  check('search narrows across accounts', r.length > 0 && r.every((x) => /kroger/i.test(x.payee)), `${r.length} rows`);
  check('…and keeps the typing in the box', (await p.inputValue('[name="filter.q"]')) === 'kroger'
    && await p.evaluate(() => document.activeElement.name === 'filter.q'));
  await p.press('[name="filter.q"]', 'Escape');
  check('Esc clears the search', (await rows()).length === shown(false));
  await p.selectOption('[name="filter.type"]', 'in');
  r = await rows();
  const amt = (id) => book.accounts.flatMap((a) => a.txns).find((t) => t.id === id).amt;
  check('Money in: only money in', r.length > 0 && r.every((x) => amt(x.id) > 0));
  await p.selectOption('[name="filter.date"]', 'month');
  await p.fill('[name="filter.q"]', 'zzzz nothing');
  check('no match: says so, with Reset Filters', (await txt('.register tr.empty')).startsWith('No transactions match these filters.'));
  await p.click('.register tr.empty [data-reset]');
  check('Reset Filters shows them all again', (await rows()).length === shown(false) && (await p.inputValue('[name="filter.q"]')) === '');

  // Hidden accounts follow the sidebar
  await p.click('[data-toggle-hidden]');
  check('showing hidden accounts adds theirs', (await rows()).length === shown(true));
  await p.click('[data-toggle-hidden]');

  // Selecting and keys
  r = await rows();
  // A split line's leg opens only in its split, so pick a row whose next one is not such a leg.
  const legLinks = new Set(book.accounts.flatMap((a) => a.txns.flatMap((t) => (t.split || []).map((l) => l.link).filter(Boolean))));
  const isLeg = (id) => book.accounts.some((a) => a.txns.some((t) => t.id === id && legLinks.has(t.link)));
  let k = r.length - 2;
  while (isLeg(r[k].id)) k--;
  const pick = r[k - 1];
  await p.click(`.register tr[data-id="${pick.id}"] td:nth-child(4)`);
  check('click selects', (await p.getAttribute(`.register tr[data-id="${pick.id}"]`, 'aria-selected')) === 'true'
    && await p.evaluate(() => !document.querySelector('[data-act=edit]').disabled));
  await p.keyboard.press('ArrowDown');
  const next = r[k];
  check('↓ moves to the next row', (await p.getAttribute(`.register tr[data-id="${next.id}"]`, 'aria-selected')) === 'true'
    && await p.evaluate((id) => document.activeElement.dataset.id === String(id), next.id));
  await p.keyboard.press('Enter');
  const owner = book.accounts.find((a) => a.txns.some((t) => t.id === next.id));
  check('Return edits it right here, its account shown in the row', (await txt('h1')) === 'All Transactions'
    && (await p.getAttribute('.register tr.editing', 'data-id')) === String(next.id)
    && (await txt('.register tr.editing td:nth-child(3)')) === owner.name, await txt('h1'));
  await p.keyboard.press('Escape');
  check('Esc leaves it as it was, still here', !(await p.$('.register tr.editing')) && (await txt('h1')) === 'All Transactions');

  // The account cell goes to the register at that transaction
  const other = (await rows()).find((x) => x.acct !== owner.id && !book.accounts.find((a) => a.id === x.acct).closed && !isLeg(x.id));
  await p.click(`.register tr[data-id="${other.id}"] [data-go]`);
  const oa = book.accounts.find((a) => a.id === other.acct);
  check('the account name opens its register at the transaction', (await txt('h1')).startsWith(oa.name)
    && (await p.getAttribute('.register tr[aria-selected=true]', 'data-id')) === String(other.id));

  // Double-click edits here, and the change shows in the register
  await p.click('[data-view=all]');
  await p.dblclick(`.register tr[data-id="${other.id}"] td:nth-child(4)`);
  await p.fill('.editing [name="edit.payee"]', 'Renamed here');
  await p.fill('.editbar [name="edit.memo"]', 'a note');
  await p.press('.editing [name="edit.payee"]', 'Enter');
  check('double-click, type, Return: saved here', (await txt('h1')) === 'All Transactions'
    && (await rows()).find((x) => x.id === other.id)?.payee === 'Renamed here'
    && (await txt(`.register tr[data-id="${other.id}"] .memo`)) === 'a note', await txt('.msg'));
  await p.click(`[data-acct=${other.acct}]`);
  check('…and its register shows the change', !!(await p.$(`.register tr[data-id="${other.id}"]:has-text("Renamed here")`)));

  // Cleared ticks, Delete with Undo, and the right-click menu, on rows of different accounts
  await p.click('[data-view=all]');
  r = await rows();
  const unc = r.filter((x) => x.clr === '' && !book.accounts.find((a) => a.id === x.acct).closed).at(-1);
  await p.click(`.register tr[data-id="${unc.id}"] .tick`);
  let fresh = await p.book();
  const clrOf = (bk, id) => bk.accounts.flatMap((a) => a.txns).find((t) => t.id === id)?.clr;
  check('a tick here marks it cleared in its account', clrOf(fresh, unc.id) === 'c'
    && (await p.getAttribute(`.register tr[data-id="${unc.id}"] .tick`, 'data-state')) === 'c');
  r = await rows();
  const at = r.findIndex((x) => x.id === unc.id);
  await p.keyboard.press('Delete');
  fresh = await p.book();
  const after = r[at + 1] || r[at - 1];
  check('Delete removes it with an Undo, and picks the next row here', !clrOf(fresh, unc.id) && !!(await p.$('[data-undo]'))
    && (await p.getAttribute('.register tr[aria-selected=true]', 'data-id')) === String(after.id));
  await p.click('[data-undo]');
  check('Undo brings it back', (await rows()).some((x) => x.id === unc.id));
  const menuOf = (id) => p.evaluate(async (id) => {
    const orig = window.apply;
    let menu;
    window.apply = (reply, sent) => { menu = reply.menu; return orig(reply, sent); };
    try { await send({ ContextMenu: { on: { Txn: id } } }); } finally { window.apply = orig; }
    return (menu || []).map(([, t]) => t || '—');
  }, id);
  const items = await menuOf(unc.id);
  check('right-click lists the row’s commands and Go to Register', items.includes('Edit Transaction') && items.includes('Delete Transaction')
    && items.at(-1) === 'Go to Register' && !items.includes('New Scheduled Transaction…'), items.join(' | '));
  await p.menu('txn-edit');
  check('…and Edit Transaction edits it here', (await p.getAttribute('.register tr.editing', 'data-id')) === String(unc.id)
    && (await txt('h1')) === 'All Transactions');
  await p.keyboard.press('Escape');

  // Sorting by a column header, apart from the register's
  await p.click('[data-sort=acct]');
  r = await rows();
  const nameOf = (id) => book.accounts.find((a) => a.id === id).name.toLowerCase();
  check('Account header groups the rows by account, A to Z', r.every((x, i) => !i || nameOf(r[i - 1].acct) <= nameOf(x.acct))
    && (await p.getAttribute('th:has([data-sort=acct])', 'aria-sort')) === 'ascending');
  await p.click('[data-sort=acct]');
  r = await rows();
  check('…again, Z to A', r.every((x, i) => !i || nameOf(r[i - 1].acct) >= nameOf(x.acct)));
  await p.click('[data-acct=chk]');
  check('the register keeps its date order', !(await p.$('th[aria-sort]:not(:has([data-sort=date]))')));
  await p.click('[data-view=all]');
  await p.click('[data-sort=date]');

  // Find (Cmd-F) goes to this screen's search
  await p.menu('find');
  check('Find goes to the search box', await p.evaluate(() => document.activeElement.name === 'filter.q'));
  await p.click('.seg [data-look=checkbook]');
  await p.screenshot({ path: `${out}/all-checkbook.png` });

  check('no console errors', errors.length === 0, errors.join(' | '));
  await b.close();
  console.log(results.join('\n'));
  process.exit(results.some((x) => x.startsWith('FAIL')) ? 1 : 0);
})();
