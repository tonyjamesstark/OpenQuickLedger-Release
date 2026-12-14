// Right-click menus (app-shell ticket 04): what each menu lists, and that each item does what it says.
// A browser page keeps its own menu, so this sends the right-click to the controller itself, reads the menu from the
// reply, and runs the ids as the app does when an item is chosen.
// Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/context-walkthrough.js http://127.0.0.1:8765/index.html?sample
const { webkit } = require('playwright');
const settle = require('./settle');
const [url] = process.argv.slice(2);
const results = [];
const check = (name, ok, detail = '') => { results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`); };

(async () => {
  const b = await webkit.launch();
  const p = settle(await b.newPage({ viewport: { width: 1280, height: 800 } }));
  const errors = [];
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  try {
    await p.goto(url);
    // The menu the controller answers a right-click on this element with: item words ('—' a separator), undefined
    // when it answers with none, null when the element has no menu at all.
    const items = async (sel, n = 0) => {
      const r = await p.evaluate(async ([s, i]) => {
        const el = document.querySelectorAll(s)[i]?.closest('[data-context]');
        if (!el) return null;
        const orig = window.apply;
        let menu;
        window.apply = (reply, sent) => { menu = reply.menu; return orig(reply, sent); };
        try { await send({ ContextMenu: { on: JSON.parse(el.dataset.context) } }); } finally { window.apply = orig; }
        return menu ? menu.map(([, text]) => text || '—') : 'none';
      }, [sel, n]);
      await p.idle();
      return r === 'none' ? undefined : r;
    };
    const row = (id) => `.register tr[data-id="${id}"]`;
    const run = (id) => p.menu(id);
    const msg = () => p.$eval('.msg', (e) => e.textContent.replace(/\s+/g, ' ').trim()).catch(() => '');
    const rows = () => p.$$eval('.register tbody tr[data-id]', (r) => r.length);
    const selected = () => p.$eval('.register tbody tr[aria-selected=true]', (r) => +r.dataset.id).catch(() => null);
    const curTxns = async () => {
      const id = await p.$eval('.side-item.acct[aria-current=true]', (a) => a.dataset.acct);
      return (await p.book()).accounts.find((a) => a.id === id).txns;
    };

    const second = await p.$eval('.register tbody tr[data-id]:nth-child(2)', (r) => +r.dataset.id);
    const txn = await items('.register tbody tr[data-id]', 1);
    check('a register row lists the transaction actions', JSON.stringify(txn.slice(0, 6)) === JSON.stringify(
      ['Edit Transaction', 'Duplicate Transaction', 'Delete Transaction', '—', 'Show Splits…', 'New Scheduled Transaction…']), txn.join(' | '));
    check('right-clicking a row selects it', (await selected()) === second);

    const n0 = await rows();
    await run('txn-duplicate');
    check('Duplicate Transaction from the menu adds a row, open for editing', (await rows()) === n0 + 1
      && (await p.$$('.register tr.editing')).length === 1, await msg());
    await p.keyboard.press('Escape');
    await run('undo');
    await items(row(second));
    await run('txn-delete');
    check('Delete Transaction from the menu removes the row', (await rows()) === n0 - 1, await msg());
    await run('undo');

    const unclr = (await curTxns()).find((t) => !t.clr).id;
    const clrItems = await items(row(unclr));
    check('an uncleared row offers Mark as Cleared', clrItems.includes('Mark as Cleared'), clrItems.join(' | '));
    await run('txn-clear');
    check('Mark as Cleared clears it', (await curTxns()).find((t) => t.id === unclr).clr === 'c');
    const again = await items(row(unclr));
    check('…and then offers Mark as Uncleared', again.includes('Mark as Uncleared'), again.join(' | '));
    await run('undo');
    const rec = (await curTxns()).find((t) => t.clr === 'R')?.id;
    if (rec) {
      const recItems = await items(row(rec));
      check('a reconciled row offers no cleared mark', !recItems.some((t) => /Cleared/.test(t)), recItems.join(' | '));
    }

    await run('txn-edit');
    const editing = await items('.register tbody tr[data-id]:not(.editing)', 0);
    check('no row menu while a transaction is being edited', editing === undefined, String(editing));
    await p.keyboard.press('Escape');

    const accts = await p.$$eval('.side-item.acct', (a) => a.map((x) => x.dataset.acct));
    const acctItems = await items('.side-item.acct', 1);
    check('a sidebar account lists its actions', JSON.stringify(acctItems) === JSON.stringify(
      ['New Transaction', 'Reconcile Account…', 'Import Bank File…', '—', 'New Account…']), acctItems.join(' | '));
    check('right-clicking an account opens its register',
      (await p.$eval('.side-item.acct[aria-current=true]', (a) => a.dataset.acct)) === accts[1]);
    await run('reconcile');
    check('Reconcile Account… from the menu starts the reconcile', await p.isVisible('#form-dlg[open]'));
    await p.keyboard.press('Escape');

    await p.click('[data-view=bills]');
    const payee = await p.$eval('.bills tr[data-rid] .who .clip', (e) => e.textContent);
    const billItems = await items('.bills tr[data-rid]');
    check('a bill lists Mark as Paid…, Skip, Edit Series…', JSON.stringify(billItems) === JSON.stringify(['Mark as Paid…', 'Skip', 'Edit Series…']), billItems.join(' | '));
    const rid = await p.$eval('.bills tr[data-rid]', (r) => r.dataset.rid);
    await run(`bill-skip:${rid}`);
    check('Skip from the menu skips that bill', (await msg()).startsWith(`Skipped “${payee}”`), await msg());
    await run(`bill-enter:${rid}`);
    check('Mark as Paid… from the menu opens it', await p.isVisible('#form-dlg[open]'));
    await p.keyboard.press('Escape');

    check('the background has no menu', (await items('.sheet-head')) === null);
    check('no page errors', errors.length === 0, errors.join('; '));
  } catch (e) {
    check('run completed', false, e.message);
  }
  await b.close();
  console.log(results.join('\n'));
  process.exit(results.some((r) => r.startsWith('FAIL')) ? 1 : 0);
})();
