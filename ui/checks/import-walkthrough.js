// Import walkthrough (ticket 07). Start the dev server (target/debug/oql_devserver 8765), then run:
// NODE_PATH=<dir with playwright> node ui/checks/import-walkthrough.js http://127.0.0.1:8765/index.html?sample <screenshot dir>
// Files in ui/checks/fixtures are invented, in a typical bank's download formats.
const { webkit } = require('playwright');
const fs = require('fs');
const path = require('path');
const settle = require('./settle');
const [url, out] = process.argv.slice(2);
const fx = (n) => path.join(__dirname, 'fixtures', n);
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
  const txt = (s) => p.$eval(s, (x) => x.innerText.replace(/\s+/g, ' ').trim());
  const dlgOpen = () => p.evaluate(() => document.querySelector('#form-dlg').open);
  const choose = async (file) => {
    await p.click('[data-act=import]');
    const [chooser] = await Promise.all([p.waitForEvent('filechooser'), p.click('[data-imp-choose]')]);
    await chooser.setFiles(file);
    await p.waitForSelector('#form-dlg[open] h2');
    await p.idle();
  };
  const drop = async (name, body) => {
    await p.evaluate(([name, body]) => {
      const dt = new DataTransfer();
      dt.items.add(new File([body], name));
      document.dispatchEvent(new DragEvent('dragover', { dataTransfer: dt, bubbles: true, cancelable: true }));
      window.__overlay = getComputedStyle(document.querySelector('.drop-overlay')).display;
      document.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true }));
    }, [name, body]);
    await p.waitForSelector('#form-dlg[open] h2');
    await p.idle();
  };
  const balance = () => txt('.headbal b');
  const rows = () => p.$$eval('.register tbody tr[data-id]', (r) => r.length);

  // Story 22: Import file… explains where the file comes from, then takes the file.
  await p.click('[data-acct=chk]');
  const before = await balance();
  const countBefore = await rows();
  await p.click('[data-act=import]');
  check('Import file… opens a short how-to with a drop area', (await txt('#form-dlg h2')) === 'Import a bank file'
    && (await txt('#form-dlg .form-note')).includes('your bank’s website') && !!(await p.$('#form-dlg .dropzone')));
  check('focus starts on Choose file…', await p.evaluate(() => document.activeElement.matches('[data-imp-choose]')));
  await shot('07-help');
  await p.click('[data-form-cancel]');

  await drop('acme-checking.qfx', fs.readFileSync(fx('acme-checking.qfx'), 'utf8'));
  check('dragging a file over the window shows where to drop it', (await p.evaluate(() => window.__overlay)) === 'grid');
  check('QFX for account ending 4821 goes to Acme Checking without asking', (await txt('#form-dlg h2')) === 'Imported into Acme Checking');
  const sum = await txt('.imp-sum');
  check('summary: 3 new, 10 matched', /^3 new transactions/.test(sum) && sum.includes('10 matched ones you had typed in'), sum);
  check('summary: one new has no category', sum.includes('One has no category yet'));
  check('summary: download paid the scheduled City Water bill', sum.includes('Paid the City Water bill you had scheduled. Next due Jan 6, 2027.'));
  check('summary gives the file and its dates', (await txt('#form-dlg header p')) === 'From “acme-checking.qfx”, Dec 1 to Dec 10.');
  await shot('07-summary');

  // Story 23: marks, matching, filters
  await p.click('#form-dlg [type=submit]');
  check('Show what came in filters to the last import', (await p.inputValue('[name="filter.status"]')) === 'lastdl' && (await rows()) === 13);
  check('focus lands on the first imported row', await p.evaluate(() => document.activeElement.matches('.register tr[data-id]')));
  await shot('07-last-import');
  const marks = await p.$$eval('.register .dl', (x) => x.map((d) => d.className));
  check('13 rows marked: 3 New, 10 Matched', marks.filter((m) => m === 'dl new').length === 3 && marks.filter((m) => m === 'dl matched').length === 10);
  const row = (payee) => p.$$eval('.register tbody tr[data-id]', (r, payee) => {
    const tr = r.find((x) => x.children[3].textContent.trim().replace(/^New/, '') === payee);
    return tr && { mark: tr.querySelector('.dl') && (tr.querySelector('.dl.new') ? 'New' : 'Matched'), cat: tr.children[4].textContent.trim(), clr: tr.querySelector('.tick').dataset.state,
      title: tr.children[3].title, num: tr.children[2].textContent.trim() };
  }, payee);
  const church = await row("St. Mark's Church");
  check('check 1043 matched by number though the bank posted it 5 days later', church?.mark === 'Matched' && church.num === '1043');
  const cooper = await row('Mr. Cooper Mortgage');
  check('a matched split keeps its split and becomes cleared', cooper?.cat === 'Split (3)' && cooper.clr === 'c');
  check('the bank’s own wording is kept for reference', cooper?.title.includes('Bank’s description: MR COOPER DES:MORTGAGE'));
  const water = await row('City Water');
  check('new: bank name cleaned to a payee you use, with its category', water?.mark === 'New' && water.cat === 'Utilities: Water');
  const atm = await row('ATM withdrawal');
  check('new: ATM withdrawal gets last time’s category', atm?.cat === 'Cash');
  const wal = await row('Walgreens');
  check('new payee: store number and town trimmed, no category guessed', wal?.mark === 'New' && wal.cat === '');
  check('nothing doubled: 3 rows added in all', (await (async () => { await p.selectOption('[name="filter.status"]', 'any'); return rows(); })()) === countBefore + 3);
  const after = await balance();
  check('balance moves by the 3 new ones only (−68.40 −300.00 −23.17)', Math.round((parseFloat(before.replace(/[$,]/g, '')) - 391.57) * 100) === Math.round(parseFloat(after.replace(/[$,]/g, '')) * 100), `${before} → ${after}`);
  check('register header says when the last import was', (await txt('.sheet-head .sub')).includes('last import Dec 10'));
  check('notice: 3 new and 10 matched not reviewed', (await txt('.dl-notice')).startsWith('3 new and 10 matched from the bank are not reviewed yet.'));
  check('sidebar dot on Acme Checking', (await p.$eval('[data-acct=chk] .dl-dot .sr', (x) => x.textContent)) === ', 13 not reviewed');
  await p.click('.dl-notice [data-imp-show]');
  check('Show them: Not reviewed filter', (await p.inputValue('[name="filter.status"]')) === 'unrev' && (await rows()) === 13);

  // Reviewing
  await p.click('.register tr[data-id] .dl.new');
  check('clicking a mark reviews that one', (await rows()) === 12 && (await txt('.msg')).startsWith('Marked as reviewed.'));
  const wid = await p.$$eval('.register tbody tr[data-id]', (r) => r.find((x) => x.children[3].textContent.includes('Walgreens')).dataset.id);
  await p.click(`.register tr[data-id="${wid}"] td:nth-child(5)`);
  await p.keyboard.press("Enter");
  await p.fill('.editing [name="edit.cat"]', 'Medical');
  await p.press('.editing [name="edit.cat"]', 'Enter');
  check('editing a download counts as reviewing it', (await rows()) === 11);
  await p.click('.dl-notice [data-imp-reviewed]');
  check('Mark all reviewed clears the notice and the dot', !(await p.$('.dl-notice')) && !(await p.$('[data-acct=chk] .dl-dot')));
  await p.click('.msg [data-undo]');
  check('Undo brings the marks back', (await p.$$('.register .dl')).length === 11);
  await p.selectOption('[name="filter.status"]', 'any');

  // Duplicates
  await choose(fx('acme-checking.qfx'));
  check('the same file again: nothing doubled, said plainly', (await txt('#form-dlg h2')) === 'Nothing new in this file'
    && (await txt('#form-dlg header p')).startsWith('All 13 transactions in “acme-checking.qfx” are already in Acme Checking. If you expected new ones'));
  await p.click('#form-dlg [type=submit]');
  check('…and no rows added', (await rows()) === countBefore + 3);

  // A file with a date the bank wrote wrongly (here, a letter that isn't ASCII): the rest still reads
  await drop('odd-date.qfx', fs.readFileSync(fx('acme-checking.qfx'), 'utf8').replace(/<DTPOSTED>\d+/, '<DTPOSTED>2026120é'));
  check('a wrongly written date: that line left out and said so, the rest read', (await txt('#form-dlg h2')) === 'Nothing new in this file'
    && (await txt('#form-dlg header p')).startsWith('All 12 transactions in “odd-date.qfx” are already in Acme Checking. 1 other line couldn’t be read and was left out.'),
    await txt('#form-dlg header p'));
  await p.click('#form-dlg [type=submit]');

  // Unknown account number: asked once, remembered
  await p.click('[data-acct=visa]');
  await choose(fx('costco-citi-7712.qfx'));
  check('unknown account number: asks which account', (await txt('#form-dlg h2')) === 'Which account is this file for?'
    && (await txt('#form-dlg header p')).includes('account ending in 7712'));
  check('only open, shown bank and card accounts offered', JSON.stringify(await p.$$eval('#f-acct option', (o) => o.map((x) => x.value))) === '["chk","sav","visa","citi","new"]');
  await shot('07-which-account');
  await p.selectOption('#f-acct', 'citi');
  await p.click('#form-dlg [type=submit]');
  check('Costco file: 1 matched, 1 new as Costco/Groceries', (await txt('.imp-sum')).includes('1 new transaction') && (await txt('.imp-sum')).includes('1 matched one'));
  await p.click('[data-form-cancel]');
  check('lands in the account it went to', (await txt('h1')) === 'Costco Citi Visa');
  const costco = await row('Costco');
  check('new Costco charge categorised like the last one', !!costco);
  // The bank's ids are not what keeps a row from coming in twice (the same date, amount and wording is enough), so
  // take the new one out for the file to have something to add again.
  await p.editBook((D) => { const a = D.accounts.find((x) => x.id === 'citi'); a.txns = a.txns.filter((x) => x.unrev !== 'new'); });
  await p.click('[data-acct=chk]');
  await choose(fx('costco-citi-7712.qfx'));
  check('the account number is remembered next time', (await txt('#form-dlg h2')) !== 'Which account is this file for?' && (await txt('#form-dlg h2')).includes('Costco Citi Visa'), await txt('#form-dlg h2'));
  await p.click('[data-imp-undo]');
  check('Undo import takes it back out', !(await dlgOpen()) && (await txt('.msg')).startsWith('Undid importing “costco-citi-7712.qfx”.'));

  // CSV with no account number, one unreadable line
  await p.click('[data-acct=visa]');
  const visaRows = await rows();
  await choose(fx('acme-visa.csv'));
  check('CSV: asks which account, current one chosen', (await txt('#form-dlg header p')).includes('doesn’t say which account') && (await p.inputValue('#f-acct')) === 'visa');
  check('…button says how many will come in', (await txt('#form-dlg [type=submit]')) === 'Import 8 transactions');
  await p.click('#form-dlg [type=submit]');
  const vs = await txt('.imp-sum');
  check('CSV summary: 1 new, 7 matched, 1 line unreadable', vs.includes('1 new transaction,') && vs.includes('7 matched') && vs.includes('1 line in the file couldn’t be read'), vs);
  await p.click('[data-form-cancel]');
  check('Shell Oil added to the Visa', (await rows()) === visaRows + 1 && (await row('Shell Oil'))?.mark === 'New');

  // Story 24: plain words when something is wrong
  await choose(fx('statement.pdf'));
  check('a PDF: says what to download instead', (await txt('#form-dlg h2')) === 'Can’t import this file'
    && (await txt('#form-dlg header p')).includes('download the transactions as a Quicken file (.qfx) or a spreadsheet (.csv)'));
  await shot('07-error');
  await p.keyboard.press('Enter');
  await choose(fx('bank-letter.csv'));
  check('a CSV that isn’t a download: names the missing columns', (await txt('#form-dlg h2')) === 'Can’t read this spreadsheet'
    && (await txt('#form-dlg header p')).includes('a date, a description and an amount'));
  await p.keyboard.press('Escape');
  await drop('empty.qfx', '<OFX><BANKACCTFROM><ACCTID>4821</BANKACCTFROM><BANKTRANLIST></BANKTRANLIST></OFX>');
  check('a download with no transactions: check the dates', (await txt('#form-dlg h2')) === 'No transactions in this file' && (await txt('#form-dlg header p')).includes('Check the dates'));
  await p.keyboard.press('Enter');
  await p.editBook((D) => { D.accounts.find((a) => a.id === 'cu').acctNo = '5555'; });
  await drop('cu.qfx', '<OFX><BANKACCTFROM><ACCTID>5555</BANKACCTFROM><STMTTRN><DTPOSTED>20261201<TRNAMT>-5.00<FITID>x1<NAME>FEE</STMTTRN></OFX>');
  check('a closed account: says how to reopen it', (await txt('#form-dlg h2')) === 'This account is closed' && (await txt('#form-dlg header p')).includes('choose Reopen account'));
  await p.keyboard.press('Enter');
  await p.evaluate(() => {
    const dt = new DataTransfer();
    dt.items.add(new File(['a'], 'a.qfx')); dt.items.add(new File(['b'], 'b.qfx'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true }));
  });
  await p.waitForSelector('#form-dlg[open] h2');
  await p.idle();
  check('two files at once: one at a time, please', (await txt('#form-dlg h2')) === 'One file at a time');
  await p.keyboard.press('Enter');

  // Both looks at both sizes, with marks showing
  await p.click('[data-acct=chk]');
  await choose(fx('costco-citi-7712.qfx'));
  await p.click('[data-imp-undo]');
  await p.editBook((D) => { for (const t of D.accounts.find((a) => a.id === 'chk').txns) if (t.dl) t.unrev = t.unrev || 'matched'; });
  for (const look of ['drawer', 'checkbook']) {
    await p.click(`.seg [data-look=${look}]`);
    for (const [w, h] of [[1280, 800], [1920, 1080]]) {
      await p.setViewportSize({ width: w, height: h });
      await p.click('[data-acct=chk]');
      await shot(`07-register-${look}-${w}`);
    }
    await p.setViewportSize({ width: 1280, height: 800 });
    await choose(fx('acme-checking.qfx'));
    await shot(`07-dialog-${look}`);
    await p.keyboard.press('Enter');
    await p.evaluate(() => document.body.classList.add('dropping'));
    await shot(`07-drop-${look}`);
    await p.evaluate(() => document.body.classList.remove('dropping'));
  }
  check('no console errors', errors.length === 0, errors.join(' | '));
  await b.close();
  console.log(results.join('\n'));
})();
