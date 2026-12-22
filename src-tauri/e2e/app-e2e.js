// End-to-end checks on the BUILT app, not a browser page: tauri-driver + WebKitWebDriver (Linux).
// Build first: (cd src-tauri && cargo build --release --features e2e). Run: node src-tauri/e2e/app-e2e.js
// Needs tauri-driver (cargo install tauri-driver) and WebKitWebDriver (apt: webkit2gtk-driver).
// The app runs with a throwaway HOME, so it never touches real app data. No npm packages: the
// W3C WebDriver protocol is plain HTTP.
const { spawn, spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

if (!process.env.DISPLAY) {
  const r = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x900x24', process.execPath, __filename, ...process.argv.slice(2)], { stdio: 'inherit' });
  process.exit(r.status ?? 1);
}

// OQL_APP picks another build, such as the instrumented one tools/coverage.sh makes.
const APP = process.env.OQL_APP || path.resolve(__dirname, '../../target/release/openquickledger');
let PORT = 0;
const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'oql-e2e-'));
// An e2e build's pick_quicken answers with this file instead of the Open dialog (src-tauri/src/main.rs).
const quicken = path.join(home, 'Home.quicken2017');
const env = { ...process.env, OQL_E2E_QUICKEN: quicken, HOME: home, XDG_DATA_HOME: `${home}/.local/share`, XDG_CONFIG_HOME: `${home}/.config`, XDG_CACHE_HOME: `${home}/.cache` };
const results = [];
const check = (name, ok, detail = '') => { results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function wd(method, url, body) {
  const r = await fetch(`http://127.0.0.1:${PORT}${url}`, { method, headers: { 'content-type': 'application/json' }, body: body && JSON.stringify(body) });
  const j = await r.json();
  if (j.value && j.value.error) throw new Error(`${j.value.error}: ${j.value.message}`);
  return j.value;
}

function client(sid) {
  const s = `/session/${sid}`;
  const c = {
    sid,
    exec: (fn, ...args) => wd('POST', `${s}/execute/sync`, { script: `return (${fn}).apply(null, arguments)`, args }),
    find: async (css) => {
      try { return (await wd('POST', `${s}/element`, { using: 'css selector', value: css }))[ELEMENT]; }
      catch (e) { throw new Error(`${e.message} ${css}`); }
    },
    click: async (css) => wd('POST', `${s}/element/${await c.find(css)}/click`, {}),
    type: async (css, text) => wd('POST', `${s}/element/${await c.find(css)}/value`, { text }),
    // A key pressed with whatever has the focus (WebDriver key codes, e.g. \uE013 for ↑).
    press: (key) => wd('POST', `${s}/actions`, { actions: [{ type: 'key', id: 'kb', actions: [{ type: 'keyDown', value: key }, { type: 'keyUp', value: key }] }] }),
    text: (css) => c.exec((q) => { const e = document.querySelector(q); return e ? e.textContent.replace(/\s+/g, ' ').trim() : null; }, css),
    count: (css) => c.exec((q) => document.querySelectorAll(q).length, css),
    title: () => wd('GET', `${s}/title`),
    url: () => wd('GET', `${s}/url`),
    // A page that is navigating can't answer yet: that counts as not yet.
    until: async (fn, ms = 5000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await fn().catch(() => false)) return true; await sleep(100); } return false; },
    quit: () => wd('DELETE', s),
  };
  return c;
}

// The UTC days the app was launched on since the data folder was last emptied: the store makes at most one backup a
// day, by UTC, so a run across midnight may make two.
const launchDays = new Set();

async function launch() {
  const t = Date.now();
  launchDays.add(new Date().toISOString().slice(0, 10));
  const v = await wd('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': { application: APP } } } });
  const c = client(v.sessionId);
  await c.until(async () => (await c.count('body[data-ready]')) > 0, 60000);
  c.startedIn = ((Date.now() - t) / 1000).toFixed(1);
  // Count CSP refusals from here on (inline styles, scripts, images the policy blocks).
  await c.exec(() => { window.__csp = []; document.addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`)); });
  return c;
}

// The saved book as JSON, opened the way the app opens it (crates/store/src/bin/oql-book.rs).
const ROOT = path.join(__dirname, '../..');
const savedBook = (dir, ...secret) => {
  const r = spawnSync('cargo', ['run', '-q', '-p', 'oql_store', '--bin', 'oql-book', '--', dir, ...secret], { cwd: ROOT });
  return r.status === 0 ? JSON.parse(r.stdout) : null;
};
// What anyone without the key gets from the file: Python's plain SQLite.
const plainSqlite = (file) => spawnSync('python3', ['-c', 'import sqlite3,sys\ntry:\n print(sqlite3.connect(sys.argv[1]).execute("select count(*) from sqlite_master").fetchone())\nexcept Exception as e:\n print(e)', file]).stdout.toString().trim();

function findFiles(dir, re, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) findFiles(p, re, out); else if (re.test(e.name)) out.push(p);
  }
  return out;
}

(async () => {
  if (!fs.existsSync(APP)) { console.error(`No app at ${APP}: build it first.`); process.exit(2); }
  PORT = await new Promise((ok) => { const srv = require('net').createServer().listen(0, '127.0.0.1', () => { const { port } = srv.address(); srv.close(() => ok(port)); }); });
  const driver = spawn('tauri-driver', ['--port', String(PORT)], { env, stdio: ['ignore', 'ignore', 'pipe'] });
  let driverErr = '';
  driver.stderr.on('data', (d) => { driverErr += d; });
  try {
    const ready = await (async () => { for (let i = 0; i < 100; i++) { try { await wd('GET', '/status'); return true; } catch { await sleep(100); } } return false; })();
    if (!ready) throw new Error('tauri-driver did not start: ' + driverErr);

    // A plain Quicken copy left by a read that crashed (pid 1 is never the app's), two hours old: launching sweeps
    // it. Copies less than an hour old are spared, since another app's read may still be using one.
    const leftover = path.join(os.tmpdir(), 'openquickledger-quicken-1-0-0');
    fs.mkdirSync(leftover, { recursive: true });
    fs.writeFileSync(path.join(leftover, 'data'), 'a plain copy');
    const twoHoursAgo = new Date(Date.now() - 2 * 3600 * 1000);
    fs.utimesSync(leftover, twoHoursAgo, twoHoursAgo);
    let c = await launch();
    check('a Quicken copy left by a crash is gone after launch', !fs.existsSync(leftover));
    check('a fresh install opens on setup, with no sample data', (await c.text('#gate h1')) === 'Welcome to OpenQuickLedger'
      && (await c.count('[data-acct]')) === 0, `ready in ${c.startedIn}s; ${await c.text('#gate h1')}`);
    const fixture = spawnSync('cargo', ['run', '-q', '-p', 'qmac_reader', '--bin', 'qmac-fixture', '--', quicken], { cwd: path.join(__dirname, '../..') });
    if (fixture.status !== 0) throw new Error('qmac-fixture: ' + fixture.stderr);
    const quickenBefore = fs.readFileSync(path.join(quicken, 'data'));
    await c.click('#gate [data-setup-go=start]');
    await c.until(async () => (await c.count('[data-setup-quicken]')) > 0, 3000);
    await c.click('[data-setup-quicken]');
    check('setup brings in a Quicken 2017 file', await c.until(async () => (await c.text('#gate h1')) === 'Here’s what came in from Quicken', 10000),
      `${await c.text('#gate h1')}: ${await c.text('#gate .gate-note')}`);
    check('…with its balances', ((await c.text('.setup-accts')) || '').includes('Everyday Checking8 transactions · balance $1,215.49'), await c.text('.setup-accts'));
    check('…and leaves the Quicken file as it was', fs.readFileSync(path.join(quicken, 'data')).equals(quickenBefore)
      && fs.readdirSync(quicken).join() === 'data', fs.readdirSync(quicken).join());
    const copies = fs.readdirSync(os.tmpdir()).filter((n) => n.startsWith('openquickledger-quicken-'));
    check('…and keeps no copy of it in the temp folder', copies.length === 0, copies.join());
    const dataDir = path.join(home, '.local/share/org.openquickledger.app');
    const keysNow = () => { try { return JSON.parse(fs.readFileSync(path.join(dataDir, 'book.keys'), 'utf8')); } catch { return {}; } };
    for (const step of ['look', 'done', 'finish']) {
      await c.click(`#gate [data-setup-go=${step}]`);
      await c.until(async () => step === 'finish' ? (await c.count('#gate .rkey')) > 0 : (await c.count(`#gate [data-setup-go=${step === 'look' ? 'done' : 'finish'}]`)) > 0, 3000);
    }
    check('setup ends on the recovery key, and Continue waits for it', (await c.text('#gate h1')) === 'Save your recovery key'
      && await c.exec(() => document.querySelector('#gate [type=submit]').disabled) && !keysNow().recovery);
    await c.exec(() => send({ KeyKept: { outcome: 'Printed' } }));
    await c.until(async () => !(await c.exec(() => document.querySelector('#gate [type=submit]').disabled)), 3000);
    await c.click('#gate [type=submit]');
    check('…once printed, setup finishes and book.keys holds the wrapped recovery key',
      await c.until(async () => (await c.count('[data-acct]')) > 0 && !(await c.count('#gate .rkey')), 5000)
      && !!keysNow().recovery);
    await c.quit();
    check('the book is saved encrypted: plain SQLite reads “file is not a database”', plainSqlite(path.join(dataDir, 'book.db')) === 'file is not a database'
      && !fs.readFileSync(path.join(dataDir, 'book.db')).includes('Everyday Checking'), plainSqlite(path.join(dataDir, 'book.db')));
    check('…and opens with the key kept for it', (savedBook(dataDir)?.accounts || []).some((a) => a.name === 'Everyday Checking'));
    // An install from before the store kept book.json: put the sample book there alone, as if set up, and reopen.
    for (const f of fs.readdirSync(dataDir)) fs.rmSync(path.join(dataDir, f), { recursive: true, force: true });
    launchDays.clear();
    fs.writeFileSync(path.join(dataDir, 'book.json'), fs.readFileSync(path.join(__dirname, '../../crates/core/fixtures/sample-book.json')));
    c = await launch();
    await c.until(async () => (await c.count('.register tbody tr[data-id]')) > 0, 10000);
    check('the built app opens on the register', (await c.text('h1')) === 'Acme Checking', `ready in ${c.startedIn}s`);
    check('window title', (await c.title()) === 'OpenQuickLedger', await c.title());
    check('served from the app, not a file or web URL', /^(tauri|http:\/\/tauri\.localhost)/.test(await c.url()), await c.url());
    const menuOn = async () => {
      await c.exec(() => { window.__menu = null; window.__TAURI__.core.invoke('menu_states').then((v) => { window.__menu = v; }); });
      await c.until(async () => (await c.exec(() => window.__menu)) !== null, 3000);
      return Object.fromEntries(await c.exec(() => window.__menu));
    };
    let m = await menuOn();
    check('the menu bar greys out what can’t apply: Undo, Edit Transaction, Print Report', m.undo === false && m['txn-edit'] === false
      && m.print === false && m['txn-new'] === true && m['view-all'] === true, JSON.stringify(m));
    await c.click('.register tbody tr[data-id]:nth-last-child(2) td:nth-child(2)');
    await c.until(async () => (await menuOn())['txn-edit'] === true, 3000);
    m = await menuOn();
    check('…and turns Edit Transaction on once a row is picked', m['txn-edit'] === true && m['txn-delete'] === true && m.undo === false, JSON.stringify(m));

    const views = [['[data-view=bills]', 'h1', 'Bills'], ['[data-view=reports]', 'h1', 'Reports'], ['[data-view=all]', 'h1', 'All Transactions'],
      ['#band-prefs button', 'h1', 'Preferences'], ['[data-acct=chk]', 'h1', 'Acme Checking']];
    for (const [sel, h, want] of views) {
      await c.click(sel);
      await c.until(async () => (await c.text(h)) === want, 3000);
      const got = await c.text(h);
      check(`${want} opens`, got === want, got);
    }
    await c.click('[data-view=reports]');
    await c.until(async () => (await c.count('[data-rep-open]')) > 0, 3000);
    const reports = await c.exec(() => [...document.querySelectorAll('[data-rep-open]')].map((b) => b.dataset.repOpen));
    check('report list', reports.length === 5, reports.join(', '));
    for (const r of reports) {
      await c.click(`[data-rep-open="${r}"]`);
      const ok = await c.until(async () => (await c.count('#sheet table, #sheet .chart')) > 0, 3000);
      check(`report draws: ${await c.text('h1')}`, ok);
      await c.click('[data-rep-list]');
      await c.until(async () => (await c.count('[data-rep-open]')) > 0, 3000);
    }
    await c.click('[data-acct=visa]');
    await c.until(async () => (await c.text('h1')) === 'Acme Visa', 3000);
    await c.click('[data-act=reconcile]');
    check('Reconcile opens its statement form', await c.until(async () => (await c.exec(() => document.querySelector('#form-dlg').open)), 3000));
    await c.exec(() => send('FormCancel'));
    await c.until(async () => !(await c.exec(() => document.querySelector('#form-dlg').open)), 3000);
    await c.click('[data-acct=chk]');
    await c.until(async () => (await c.text('h1')) === 'Acme Checking', 3000);
    const before = await c.count('.register tbody tr[data-id]');
    await c.click('[data-new]');
    await c.until(async () => (await c.count('.editing [name="edit.payee"]')) > 0);
    await c.type('.editing [name="edit.payee"]', 'Corner Hardware');
    await c.type('.editing [name="edit.out"]', '12.00\uE007');
    check('a new transaction is saved', await c.until(async () => (await c.count('.register tbody tr[data-id]')) === before + 1), await c.text('.msg'));
    await c.click('[data-acct=sav]');
    await c.until(async () => (await c.text('h1')) !== 'Acme Checking', 3000);
    await c.click('[data-acct=chk]');
    await c.until(async () => (await c.text('h1')) === 'Acme Checking', 3000);
    await c.press('\uE013');
    check('↑ right after opening a register from the sidebar selects a row', await c.until(async () => (await c.count('#rows tr[aria-selected="true"]')) === 1, 3000),
      await c.exec(() => document.activeElement.tagName));

    const csp = await c.exec(() => window.__csp);
    check('no content-security-policy refusals on any screen', csp.length === 0, csp.slice(0, 3).join('; '));

    await c.click('[data-look=checkbook]');
    check('Checkbook look applied', (await c.exec(() => document.documentElement.dataset.look)) === 'checkbook');
    await c.quit();
    c = await launch();
    const look = await c.exec(() => document.documentElement.dataset.look);
    check('the chosen look survives quitting and reopening', look === 'checkbook', look);
    check('the accounts and the new transaction survive reopening', (await c.text('h1')) === 'Acme Checking'
      && savedBook(dataDir).accounts.find((a) => a.id === 'chk').txns.some((t) => t.payee === 'Corner Hardware'));
    const book = findFiles(home, /^book\.(db|json)$/);
    check('the old book.json became book.db, and no plain copy is left', book.length === 1 && /org\.openquickledger\.app\/book\.db$/.test(book[0])
      && findFiles(home, /^book\.json/).length === 0, book.join(', '));
    check('a backup was made a day, encrypted', [1, launchDays.size].includes(findFiles(dataDir, /^book-\d{4}-\d\d-\d\d\.db$/).length)
      && plainSqlite(findFiles(dataDir, /^book-.*\.db$/)[0]) === 'file is not a database');

    // Recovery key and password, through the store. The key is "printed" from the page (the Save dialog is checked
    // at the end, in sample mode).
    await c.click('#band-prefs button');
    await c.until(async () => (await c.count('[data-key-new]')) > 0, 3000);
    await c.click('[data-key-new]');
    await c.until(async () => (await c.count('#gate .rkey')) > 0, 3000);
    const recovery = (await c.exec(() => [...document.querySelectorAll('#gate .rkey span')].map((x) => x.textContent).join('-')));
    await c.exec(() => send({ KeyKept: { outcome: 'Printed' } }));
    await c.until(async () => !(await c.exec(() => document.querySelector('#gate [type=submit]').disabled)), 3000);
    await c.click('#gate [type=submit]');
    await c.until(async () => (await c.count('#gate .rkey')) === 0, 3000);
    const keysFile = () => JSON.parse(fs.readFileSync(path.join(dataDir, 'book.keys'), 'utf8'));
    check('a new recovery key is kept, wrapped, in book.keys', /^[0-9A-Z]{4}(-[0-9A-Z]{4}){5}$/.test(recovery) && keysFile().recovery
      && !fs.readFileSync(path.join(dataDir, 'book.keys'), 'utf8').includes(recovery.replace(/-/g, '')), recovery);
    await c.click('[data-pw-on]');
    await c.until(async () => (await c.count('#f-pw1')) > 0, 3000);
    await c.type('#f-pw1', 'maple street');
    await c.type('#f-pw2', 'maple street\uE007');
    await c.until(async () => (await c.count('[data-pw-change]')) > 0, 3000);
    check('password on: the key leaves the Keychain', keysFile().password && !fs.existsSync(path.join(dataDir, 'keychain')));
    await c.quit();
    c = await launch();
    check('relaunched with the password on: it asks, and shows nothing of the book', (await c.text('#gate h1')) === 'OpenQuickLedger'
      && (await c.count('#g-pw')) === 1 && (await c.count('[data-acct]')) === 0, await c.text('#gate h1'));
    await c.type('#g-pw', 'oak street\uE007');
    check('a wrong password is refused in plain words', await c.until(async () => ((await c.text('#gate .gate-err')) || '').startsWith('That isn’t the password'), 5000));
    await c.exec(() => { document.querySelector('#g-pw').value = ''; });
    await c.type('#g-pw', 'maple street\uE007');
    check('the password opens it', await c.until(async () => (await c.count('[data-acct=chk]')) > 0 && (await c.count('#gate h1')) === 0, 10000));
    await c.click('#band-prefs button');
    await c.until(async () => (await c.count('[data-pw-off]')) > 0, 3000);
    await c.click('[data-pw-off]');
    await c.until(async () => (await c.count('#f-cur')) > 0, 3000);
    await c.type('#f-cur', 'maple street\uE007');
    check('password off: the key is back in the Keychain', await c.until(async () => fs.existsSync(path.join(dataDir, 'keychain')), 5000) && !keysFile().password);
    await c.quit();
    fs.rmSync(path.join(dataDir, 'keychain'));
    c = await launch();
    check('on a Mac without the key it asks for the recovery key', (await c.text('#gate h1')) === 'Type your recovery key' && (await c.count('[data-acct]')) === 0,
      await c.text('#gate h1'));
    await c.type('#g-key', recovery.toLowerCase().replace(/-/g, ' ') + '\uE007');
    check('the recovery key opens it and keeps the key on this Mac', await c.until(async () => (await c.count('[data-acct=chk]')) > 0, 10000)
      && fs.existsSync(path.join(dataDir, 'keychain')));
    await c.quit();
    c = await launch();
    check('…so the next launch asks nothing', (await c.count('[data-acct=chk]')) > 0 && (await c.count('#gate h1')) === 0);
    const keysBefore = fs.readFileSync(path.join(dataDir, 'book.keys'), 'utf8');

    // Right-click a row with a real pointer: the page must block WebKit's own menu and ask Rust for the app's, and a
    // menu window must appear. Choosing an item needs the real Mac (WebDriver can't reach a native menu). Last
    // before the Save dialog check, as the open menu takes the pointer.
    await c.click('[data-acct=chk]');
    const wins = () => spawnSync('xwininfo', ['-root', '-tree']).stdout.toString().split('\n').filter((l) => /^\s+0x/.test(l)).length;
    await c.exec(() => { window.__prev = null; document.addEventListener('contextmenu', (e) => { window.__prev = e.defaultPrevented; }); });
    const w0 = wins();
    await wd('POST', `/session/${c.sid}/actions`, { actions: [{ type: 'pointer', id: 'mouse', parameters: { pointerType: 'mouse' }, actions: [
      { type: 'pointerMove', origin: 'viewport', ...(await c.exec(() => {
        const at = (b) => ({ x: Math.round(b.x + 10), y: Math.round(b.y + b.height / 2) });
        return [...document.querySelectorAll('.register tbody tr[data-id] td.clip')].map((td) => at(td.getBoundingClientRect()))
          .find(({ x, y }) => document.elementFromPoint(x, y)?.closest('.register tbody tr[data-id]'));
      })) },
      { type: 'pointerDown', button: 2 }, { type: 'pointerUp', button: 2 }] }] });
    await c.until(async () => wins() > w0, 3000);
    const w1 = wins();
    spawnSync('python3', [path.join(__dirname, 'xkey.py'), 'Escape']);
    await c.until(async () => wins() < w1, 3000);
    const w2 = wins();
    // The command returns once its menu closes (it runs on the main thread, as a Mac menu does).
    await c.exec(() => { window.__ctx = 'asked'; window.__TAURI__.core.invoke('context_menu', { items: [['txn-edit', 'Edit Transaction'], ['', '']] })
      .then(() => { window.__ctx = 'shown'; }, (e) => { window.__ctx = `error: ${e}`; }); });
    await c.until(async () => wins() > w2, 3000);
    spawnSync('python3', [path.join(__dirname, 'xkey.py'), 'Escape']);
    await c.until(async () => (await c.exec(() => window.__ctx)) !== 'asked', 3000);
    const ctx = await c.exec(() => window.__ctx);
    check('right-clicking a row shows the app’s own menu, not the web view’s', (await c.exec(() => window.__prev)) === true
      && w1 > w0 && w2 < w1 && ctx === 'shown', `web view menu blocked: ${await c.exec(() => window.__prev)}; windows ${w0} -> ${w1}, ${w2} after Escape; context_menu: ${ctx}`);

    // Print or Save as PDF… on a report: the system's Print dialog opens (GTK here, AppKit's print sheet on the Mac).
    await c.click('[data-view=reports]');
    await c.until(async () => (await c.count('[data-rep-open=cat]')) > 0, 5000);
    await c.click('[data-rep-open=cat]');
    await c.until(async () => (await c.count('[data-rep-print]')) > 0, 5000);
    const pre = spawnSync("xwininfo", ["-root", "-tree"]).stdout.toString();
    await c.click('[data-rep-print]');
    const printDlg = await c.until(async () => /"Print"/.test(spawnSync('xwininfo', ['-root', '-tree']).stdout) && !/"Print"/.test(pre), 10000);
    spawnSync('python3', [path.join(__dirname, 'xkey.py'), 'Escape']);
    const closed = await c.until(async () => !/"Print"/.test(spawnSync('xwininfo', ['-root', '-tree']).stdout), 5000);
    check('Print or Save as PDF… on a report opens the Print dialog', printDlg && closed, `dialog ${printDlg ? 'opened' : 'not found'}; closed ${closed}`);

    await c.exec(() => { location.href = location.pathname + '?sample#setup'; });
    await c.until(async () => (await c.count('[data-key-save]')) > 0, 30000);
    await c.click('[data-key-save]');
    // The Save dialog is the system's own (GTK here, AppKit on the Mac). WebDriver can't reach it, so type a place into
    // it through XTEST, then check the key was written there and the page says where.
    const dialog = await c.until(async () => /"Save your recovery key"/.test(spawnSync('xwininfo', ['-root', '-tree']).stdout), 10000);
    const none = findFiles(home, /recovery key|my-key/i).length === 0;
    const target = path.join(home, 'Papers', 'my-key.txt');
    fs.mkdirSync(path.dirname(target));
    // The dialog can be up before its name field takes keys, and nothing outside GTK says when it does, so type the
    // place again while the dialog is still up. Ctrl+A makes each try replace the last.
    const open = () => /"Save your recovery key"/.test(spawnSync('xwininfo', ['-root', '-tree']).stdout);
    let tries = 0;
    let written = false;
    while (!written && tries < 5 && (tries === 0 || open())) {
      tries++;
      spawnSync('python3', [path.join(__dirname, 'xkey.py'), 'ctrl+a', `text:${target}`, 'Return']);
      written = await c.until(async () => fs.existsSync(target), 2000);
    }
    written ||= await c.until(async () => fs.existsSync(target), 3000);
    const note = await c.until(async () => (await c.text('#g-cont-note')).startsWith('Saved as'), 3000) && await c.text('#g-cont-note');
    check('Save as a file… opens the Save dialog, writes nothing until a place is chosen, then writes there', dialog && none && written
      && fs.readFileSync(target, 'utf8').includes('K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA') && note === 'Saved as “my-key.txt” in your Papers folder. You can continue.',
      `dialog ${dialog ? 'open' : 'not found'}; written ${written} after ${tries} ${tries === 1 ? 'try' : 'tries'}; note “${await c.text('#g-cont-note')}”`);
    check('sample mode never touches the real keys', fs.readFileSync(path.join(dataDir, 'book.keys'), 'utf8') === keysBefore);
    await c.quit();
  } catch (e) {
    check('run completed', false, e.message);
  } finally {
    driver.kill();
    fs.rmSync(home, { recursive: true, force: true });
  }
  console.log(results.join('\n'));
  process.exit(results.some((r) => r.startsWith('FAIL')) ? 1 : 0);
})();
