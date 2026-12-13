// End-to-end checks on the BUILT app, not a browser page: tauri-driver + WebKitWebDriver (Linux).
// Build first: (cd src-tauri && cargo build --release). Run: node src-tauri/e2e/app-e2e.js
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

const APP = path.resolve(__dirname, '../target/release/openquickledger');
const PORT = 4444;
const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'oql-e2e-'));
const env = { ...process.env, HOME: home, XDG_DATA_HOME: `${home}/.local/share`, XDG_CONFIG_HOME: `${home}/.config`, XDG_CACHE_HOME: `${home}/.cache` };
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
    exec: (fn, ...args) => wd('POST', `${s}/execute/sync`, { script: `return (${fn}).apply(null, arguments)`, args }),
    find: async (css) => (await wd('POST', `${s}/element`, { using: 'css selector', value: css }))[ELEMENT],
    click: async (css) => wd('POST', `${s}/element/${await c.find(css)}/click`, {}),
    type: async (css, text) => wd('POST', `${s}/element/${await c.find(css)}/value`, { text }),
    text: (css) => c.exec((q) => { const e = document.querySelector(q); return e ? e.textContent.replace(/\s+/g, ' ').trim() : null; }, css),
    count: (css) => c.exec((q) => document.querySelectorAll(q).length, css),
    title: () => wd('GET', `${s}/title`),
    url: () => wd('GET', `${s}/url`),
    until: async (fn, ms = 5000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await fn()) return true; await sleep(100); } return false; },
    quit: () => wd('DELETE', s),
  };
  return c;
}

async function launch() {
  const t = Date.now();
  const v = await wd('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': { application: APP } } } });
  const c = client(v.sessionId);
  await c.until(async () => (await c.count('body[data-ready]')) > 0, 60000);
  c.startedIn = ((Date.now() - t) / 1000).toFixed(1);
  // Count CSP refusals from here on (inline styles, scripts, images the policy blocks).
  await c.exec(() => { window.__csp = []; document.addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`)); });
  return c;
}

function findFiles(dir, re, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) findFiles(p, re, out); else if (re.test(e.name)) out.push(p);
  }
  return out;
}

(async () => {
  if (!fs.existsSync(APP)) { console.error(`No app at ${APP}: build it first.`); process.exit(2); }
  const driver = spawn('tauri-driver', ['--port', String(PORT)], { env, stdio: ['ignore', 'ignore', 'pipe'] });
  let driverErr = '';
  driver.stderr.on('data', (d) => { driverErr += d; });
  try {
    const ready = await (async () => { for (let i = 0; i < 100; i++) { try { await wd('GET', '/status'); return true; } catch { await sleep(100); } } return false; })();
    if (!ready) throw new Error('tauri-driver did not start: ' + driverErr);

    let c = await launch();
    check('a fresh install opens on setup, with no sample data', (await c.text('#gate h1')) === 'Welcome to OpenQuickLedger'
      && (await c.exec(() => D.accounts.length)) === 0, `ready in ${c.startedIn}s`);
    // Fill the book with the sample data through the page, as if set up; it is saved like any change.
    await c.exec(() => { (async () => {
      await loadScript('checks/fixtures/sample-data.js'); await loadScript('checks/fixtures/sample-history.js');
      fromSample(window.SAMPLE); state.id = 'chk'; closeGate();
    })(); });
    await c.until(async () => (await c.count('.register tbody tr[data-id]')) > 0, 10000);
    check('the built app opens on the register', (await c.text('h1')) === 'BofA Checking', `ready in ${c.startedIn}s`);
    check('window title', (await c.title()) === 'OpenQuickLedger', await c.title());
    check('served from the app, not a file or web URL', /^(tauri|http:\/\/tauri\.localhost)/.test(await c.url()), await c.url());

    const views = [['[data-view=bills]', 'h1', 'Bills'], ['[data-view=reports]', 'h1', 'Reports'], ['[data-view=all]', '.placeholder h2', 'All Transactions'],
      ['[data-view=settings]', 'h1', 'Preferences'], ['[data-acct=chk]', 'h1', 'BofA Checking']];
    for (const [sel, h, want] of views) {
      await c.click(sel);
      const got = await c.text(h);
      check(`${want} opens`, got === want, got);
    }
    await c.click('[data-view=reports]');
    const reports = await c.exec(() => [...document.querySelectorAll('[data-rep-open]')].map((b) => b.dataset.repOpen));
    check('report list', reports.length === 5, reports.join(', '));
    for (const r of reports) {
      await c.click(`[data-rep-open="${r}"]`);
      const ok = await c.until(async () => (await c.count('main svg, main table')) > 0, 3000);
      check(`report draws: ${await c.text('h1')}`, ok);
      await c.click('[data-rep-list]');
    }
    await c.click('[data-acct=visa]');
    await c.click('[data-act=reconcile]');
    check('Reconcile opens its statement form', await c.until(async () => (await c.exec(() => document.querySelector('#form-dlg').open)), 3000));
    await c.exec(() => document.querySelector('#form-dlg').close());

    await c.click('[data-acct=chk]');
    const before = await c.count('.register tbody tr[data-id]');
    await c.click('[data-new]');
    await c.type('.editing [name=payee]', 'Corner Hardware');
    await c.type('.editing [name=out]', '12.00');
    check('a new transaction is saved', await c.until(async () => (await c.count('.register tbody tr[data-id]')) === before + 1), await c.text('.msg'));

    const csp = await c.exec(() => window.__csp);
    check('no content-security-policy refusals on any screen', csp.length === 0, csp.slice(0, 3).join('; '));

    await c.click('[data-look=checkbook]');
    check('Checkbook look applied', (await c.exec(() => document.documentElement.dataset.look)) === 'checkbook');
    await c.quit();
    c = await launch();
    const look = await c.exec(() => document.documentElement.dataset.look);
    check('the chosen look survives quitting and reopening', look === 'checkbook', look);
    check('the accounts and the new transaction survive reopening', (await c.text('h1')) === 'BofA Checking'
      && (await c.exec(() => D.accounts.find((a) => a.id === 'chk').txns.some((t) => t.payee === 'Corner Hardware'))));
    const book = findFiles(home, /^book\.json$/);
    check('the book is saved in the app data folder', book.length === 1 && /org\.openquickledger\.app/.test(book[0]), book.join(', '));

    await c.exec(() => { location.href = location.pathname + '?sample#setup'; });
    await sleep(1500);
    await c.until(async () => (await c.count('[data-key-save]')) > 0, 30000);
    await c.click('[data-key-save]');
    await sleep(3000);
    const saved = findFiles(home, /recovery key/i);
    check('Save as a file… writes the recovery key to the Desktop and says so', saved.length === 1
      && /Desktop/.test(saved[0]) && fs.readFileSync(saved[0], 'utf8').includes('K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA')
      && (await c.text('#g-cont-note')).startsWith('Saved on your Desktop as “OpenQuickLedger recovery key.txt”'), saved.length ? saved.map((f) => path.relative(home, f)).join(', ') : `no file anywhere under the app's HOME; the app still says “${await c.text('#g-cont-note')}”`);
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
