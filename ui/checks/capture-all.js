// Every screen in both looks at 1280x800 and 1920x1080, plus static 1280 snapshots for the design detector (ticket 09).
// Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/capture-all.js http://127.0.0.1:8765/index.html?sample <screenshot dir> [<snapshot dir>]
const { webkit } = require('playwright');
const fs = require('fs');
const path = require('path');
const settle = require('./settle');
const [url, out, snaps] = process.argv.slice(2);
const fixture = path.join(__dirname, 'fixtures', 'bofa-checking.qfx');

const screens = {
  register: async (p) => p.click('[data-acct=chk]'),
  card: async (p) => p.click('[data-acct=visa]'),
  all: async (p) => p.click('[data-view=all]'),
  bills: async (p) => p.click('[data-view=bills]'),
  reports: async (p) => p.click('[data-view=reports]'),
  category: async (p) => { await p.click('[data-view=reports]'); await p.click('[data-rep-open=cat]'); },
  networth: async (p) => { await p.click('[data-view=reports]'); await p.click('[data-rep-open=worth]'); },
  reconcile: async (p) => {
    await p.click('[data-acct=visa]'); await p.click('[data-act=reconcile]');
    await p.fill('#f-bal', '1,151.85'); await p.fill('#f-int', '14.32'); await p.keyboard.press('Enter');
  },
  import: async (p) => { await p.click('[data-acct=chk]'); await p.setInputFiles('#import-file', fixture); await p.waitForSelector('#form-dlg[open]'); await p.idle(); },
  settings: async (p) => p.menu('settings'),
  unlock: '#locked',
  setup: '#setup',
};

(async () => {
  const b = await webkit.launch();
  const p = settle(await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 }));
  const errs = [];
  p.on('pageerror', (e) => errs.push(e.message));
  for (const look of ['drawer', 'checkbook']) {
    for (const [name, how] of Object.entries(screens)) {
      await p.setViewportSize({ width: 1280, height: 800 });
      await p.goto('about:blank');
      await p.goto(url + (typeof how === 'string' ? how : ''));
      await p.evaluate((l) => { document.documentElement.dataset.look = l; document.querySelectorAll('[data-look]').forEach((x) => x.tagName === 'BUTTON' && x.setAttribute('aria-pressed', x.dataset.look === l)); }, look);
      if (typeof how === 'function') await how(p);
      await p.mouse.move(0, 0);
      if (snaps) {
        const html = await p.evaluate(() => {
          const d = document.documentElement.cloneNode(true);
          d.querySelectorAll('script').forEach((s) => s.remove());
          d.querySelectorAll('dialog[open]').forEach((x) => x.setAttribute('data-was-open', ''));
          return '<!doctype html>' + d.outerHTML;
        });
        fs.writeFileSync(`${snaps}/_snap09-${name}-${look}.html`, html);
      }
      for (const [w, h] of [[1280, 800], [1920, 1080]]) {
        await p.setViewportSize({ width: w, height: h });
        await p.screenshot({ path: `${out}/${name}-${look}-${w}.png` });
      }
    }
  }
  await b.close();
  console.log(errs.length ? 'page errors: ' + errs.join(' | ') : 'ok, no page errors');
})();
