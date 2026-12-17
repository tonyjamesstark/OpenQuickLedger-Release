// The page sends each action to the Rust controller and applies the reply when it comes back. This makes every
// Playwright action on `p` wait for that reply, so a check right after it sees the new page.
module.exports = function settle(p) {
  const idle = () => p.waitForFunction(() => location.protocol === 'about:' || (document.body?.hasAttribute('data-ready') && !document.body.hasAttribute('data-busy')));
  const wrap = (obj, names) => {
    for (const n of names) {
      const f = obj[n].bind(obj);
      obj[n] = async (...a) => { const r = await f(...a); await idle(); return r; };
    }
  };
  wrap(p, ['click', 'dblclick', 'fill', 'selectOption', 'goto', 'check', 'uncheck', 'press', 'type']);
  wrap(p.keyboard, ['press', 'type', 'down', 'up']);
  wrap(p.mouse, ['click', 'dblclick']);
  const L = Object.getPrototypeOf(p.locator('body'));
  if (!L.__settled) {
    L.__settled = true;
    for (const n of ['click', 'dblclick', 'fill', 'press', 'type', 'selectOption', 'check', 'uncheck']) {
      const f = L[n];
      L[n] = async function (...a) {
        const r = await f.apply(this, a);
        await this.page().waitForFunction(() => !document.body.hasAttribute('data-busy'));
        return r;
      };
    }
  }
  p.idle = idle;
  // The book as the controller holds it (the dev server's GET /book for this page's session).
  p.book = () => p.evaluate(async () => (await fetch(`book?client=${localStorage.client}`)).json());
  // Changes the controller's book (fn gets it as JSON and changes it), then redraws the page.
  p.editBook = async (fn) => {
    const b = await p.book();
    fn(b);
    await p.evaluate(async (b) => {
      await fetch(`book?client=${localStorage.client}`, { method: 'POST', body: JSON.stringify(b) });
      send('Refresh');
    }, b);
    await idle();
  };
  // A menu-bar item, as the app's menu sends it.
  p.menu = async (id) => { await p.evaluate((i) => menuChoice(i), id); await idle(); };
  return p;
};
