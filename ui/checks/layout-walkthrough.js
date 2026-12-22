// Nothing is cut off, covered or too small, on every main screen, in both looks, from a 13" laptop to a large monitor.
// NODE_PATH=<dir with playwright> node ui/checks/layout-walkthrough.js http://127.0.0.1:8765/index.html?sample
const { webkit } = require('playwright');
const settle = require('./settle');
const url = process.argv[2];

const report = (i) => async (p) => { await p.click('[data-view=reports]'); await p.click(`.rep-pick >> nth=${i}`); };
const statement = async (p) => { await p.click('[data-acct=visa]'); await p.click('[data-act=reconcile]'); };
const screens = {
  register: (p) => p.click('[data-acct=chk]'),
  'edit row': async (p) => { await p.click('[data-acct=chk]'); await p.click('.newbtn'); },
  details: async (p) => { await p.click('[data-acct=chk]'); await p.click('#rows tr[data-id] >> nth=-1'); await p.click('[data-act=details]'); },
  'all transactions': (p) => p.click('[data-view=all]'),
  bills: (p) => p.click('[data-view=bills]'),
  'report list': (p) => p.click('[data-view=reports]'),
  'category summary': report(0), 'payee summary': report(1), 'income vs expense': report(2), 'net worth': report(3), detail: report(4),
  statement,
  reconcile: async (p) => { await statement(p); await p.fill('#f-bal', '1,151.85'); await p.keyboard.press('Enter'); },
  preferences: (p) => p.menu('settings'),
};

const problems = () => {
  const out = new Set();
  const shown = (e) => e.getClientRects().length > 0 && !e.closest('.sr, script');
  for (const e of document.querySelectorAll('.table-wrap, .sheet, .dlg[open], .accounts')) {
    if (e.scrollWidth > e.clientWidth + 1) out.add(`${e.className} is ${e.scrollWidth - e.clientWidth}px too wide`);
  }
  for (const e of document.querySelectorAll('input.field')) {
    if (shown(e) && e.scrollWidth > e.clientWidth + 1) out.add(`${e.name} cuts off “${e.value}”`);
  }
  for (const e of document.querySelectorAll('.register th')) {
    const text = document.createRange();
    text.selectNodeContents(e);
    const room = e.getBoundingClientRect().width - parseFloat(getComputedStyle(e).paddingLeft);
    if (!e.querySelector('.sr') && text.getBoundingClientRect().width > room + 1) out.add(`column head “${e.innerText.trim()}” doesn't fit`);
  }
  for (const e of document.querySelectorAll('.register tbody tr:not(.sect, .empty) td:not(.clip)')) {
    const text = document.createRange();
    text.selectNodeContents(e);
    if (e.innerText.trim() && text.getBoundingClientRect().right > e.getBoundingClientRect().right - 4) out.add(`“${e.innerText.trim().slice(0, 20)}” runs into the next column`);
  }
  for (const note of document.querySelectorAll('.form-note')) {
    const field = note.previousElementSibling;
    if (field?.matches('.field') && note.getBoundingClientRect().top < field.getBoundingClientRect().bottom) out.add('a note is under its field');
  }
  const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const e = texts.currentNode.parentElement;
    const words = texts.currentNode.data.trim();
    if (words && shown(e) && parseFloat(getComputedStyle(e).fontSize) < 15) out.add(`“${words.slice(0, 20)}” is under 15px`);
  }
  return [...out];
};

(async () => {
  const b = await webkit.launch();
  for (const width of [1280, 1440, 1920]) {
    for (const look of ['drawer', 'checkbook']) {
      const bad = [];
      for (const [name, open] of Object.entries(screens)) {
        const c = await b.newContext({ viewport: { width, height: 800 } });
        const p = settle(await c.newPage());
        await p.goto(url);
        await p.evaluate((l) => setLook(l), look);
        await open(p);
        bad.push(...(await p.evaluate(problems)).map((x) => `${name}: ${x}`));
        await c.close();
      }
      console.log(`${bad.length ? 'FAIL' : 'PASS'} everything fits at ${width}, ${look}${bad.length ? '\n  ' + bad.join('\n  ') : ''}`);
      if (bad.length) process.exitCode = 1;
    }
  }
  await b.close();
})();
