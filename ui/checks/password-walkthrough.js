// Password, unlock and recovery key walkthrough (ticket 11). Run: NODE_PATH=<dir with playwright> node ui/checks/password-walkthrough.js "http://127.0.0.1:8765/index.html?sample" (cargo run -p oql_devserver) <screenshot dir>
// Entry points: index.html#locked (password "maple street"), #setup (first run), #nokey (key missing on this Mac).
const { webkit } = require('playwright');
const [url, out] = process.argv.slice(2);
const KEY = 'K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA';
const results = [];
const check = (name, ok, detail = '') => results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`);

(async () => {
  const b = await webkit.launch();
  const p = require('./settle')(await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, acceptDownloads: true }));
  const keyHash = (k) => require('crypto').createHash('sha256').update(k.toUpperCase().replace(/O/g, '0').replace(/[IL]/g, '1').replace(/[^0-9A-Z]/g, '')).digest('hex');
  const errs = [];
  p.on('pageerror', (e) => errs.push(e.message));
  const shot = (n) => p.screenshot({ path: `${out}/${n}.png` });
  const txt = async (s) => (await p.$(s)) ? p.$eval(s, (x) => x.innerText.replace(/\s+/g, ' ').trim()) : '';
  const visible = (s) => p.$eval(s, (x) => getComputedStyle(x).display !== 'none');
  const focused = (s) => p.evaluate((s) => document.activeElement.matches(s), s);
  const go = async (hash) => { await p.goto('about:blank'); await p.goto(url + hash); await p.evaluate(() => { window.print = () => { window.__printed = (window.__printed || 0) + 1; }; }); };

  // Unlock
  await go('#locked');
  check('locked: only the gate shows, the accounts are hidden', await visible('#gate') && !(await visible('.sidebar')) && !(await visible('main')));
  check('one password field, the app name, Open, Forgot', (await p.$$('#gate input')).length === 1 && (await txt('#gate h1')) === 'OpenQuickLedger'
    && (await txt('label[for=g-pw]')) === 'Type your password' && !!(await p.$('#gate [data-forgot]')));
  check('focus starts in the password field', await focused('#g-pw'));
  check('the field is large (54px tall, 22px type)', await p.$eval('#g-pw', (x) => x.getBoundingClientRect().height >= 54 && getComputedStyle(x).fontSize === '22px'));
  await shot('11-unlock');
  await p.keyboard.press('Enter');
  check('empty: asks for the password', (await txt('.gate-err')) === 'Type your password, then press Return.');
  await p.keyboard.type('maple');
  check('typing clears the message', (await txt('.gate-err')) === '');
  let t0 = Date.now();
  await p.keyboard.press('Enter');
  await p.idle();
  const first = Date.now() - t0;
  check('wrong password: plain words', (await txt('.gate-err')) === 'That isn’t the password. Check that Caps Lock is off, then type it again.');
  check('field keeps focus, text selected for retyping', await focused('#g-pw') && await p.$eval('#g-pw', (x) => x.selectionStart === 0 && x.selectionEnd === x.value.length));
  check('marked invalid for VoiceOver', (await p.getAttribute('#g-pw', 'aria-invalid')) === 'true');
  const tries = [];
  for (let i = 0; i < 5; i++) {
    await p.fill('#g-pw', 'wrong' + i);
    t0 = Date.now();
    await p.keyboard.press('Enter');
    await p.idle();
    tries.push(Date.now() - t0);
  }
  // A lockout would make later tries slower than the first; a slow machine makes them all slow alike.
  check('no lockout or delay after several tries', Math.max(...tries) < 3 * first + 1000 && !(await p.$eval('#g-pw', (x) => x.disabled)),
    `first ${first} ms, then ${tries.join(', ')} ms`);
  await shot('11-unlock-wrong');
  await p.evaluate(() => document.querySelector('#g-pw').dispatchEvent(new KeyboardEvent('keydown', { key: 'a', bubbles: true, modifierCapsLock: true })));
  check('Caps Lock on is pointed out', !(await p.$eval('.gate-caps', (x) => x.hidden)));
  await p.fill('#g-pw', 'maple street');
  await p.keyboard.press('Enter');
  check('right password opens the accounts', !(await visible('#gate')) && await visible('.sidebar') && (await txt('h1')) === 'Acme Checking');
  check('keys reach the app once open (Cmd-N)', await (async () => { await p.keyboard.press('Control+n'); return !!(await p.$('.editing')); })());

  // Forgot password → recovery key → new password
  await go('#locked');
  await p.keyboard.press('Control+n');
  check('app shortcuts do nothing while locked', !(await p.$('.editing')));
  await p.click('[data-forgot]');
  check('Forgot password? asks for the recovery key', (await txt('#gate h1')) === 'Type your recovery key' && await focused('#g-key'));
  await p.keyboard.type('k7qm4trx');
  check('the key is grouped as it is typed', (await p.inputValue('#g-key')) === 'K7QM-4TRX');
  await p.fill('#g-key', 'AAAA-BBBB-CCCC-DDDD-EEEE-FFFF');
  await p.keyboard.press('Enter');
  check('wrong key: plain words, says how to check', (await txt('.gate-err')).startsWith('That isn’t the recovery key for these accounts. Check each group'));
  await shot('11-recover-wrong');
  await p.click('[data-gate-back]');
  check('Back returns to the password', !!(await p.$('#g-pw')));
  await p.click('[data-forgot]');
  await p.fill('#g-key', 'k7qm 4trx 9w2h pz3n 6ydf 8bca'.replace('0', 'O'));
  await p.keyboard.press('Enter');
  check('key accepted in lower case with spaces', (await txt('#gate h1')) === 'Choose a new password');
  await p.fill('#g-pw1', 'tiny');
  await p.keyboard.press('Enter');
  check('too short: says how long, with an easy example', (await txt('.gate-err')).startsWith('Use at least 6 characters. A short sentence'));
  await p.fill('#g-pw1', 'blue door on oak');
  await p.fill('#g-pw2', 'blue door on oat');
  await p.keyboard.press('Enter');
  check('the two boxes differ: says so', (await txt('.gate-err')) === 'The two boxes don’t match. Type the same password in both.');
  await p.check('#gate [data-showpw]');
  check('Show password reveals both boxes', (await p.$$eval('#gate input[autocomplete=new-password]', (x) => x.map((i) => i.type))).join() === 'text,text');
  await shot('11-newpass');
  await p.fill('#g-pw2', 'blue door on oak');
  await p.keyboard.press('Enter');
  check('new password set, accounts open, said plainly', !(await visible('#gate')) && (await txt('.msg')) === 'Your new password is set. Your accounts are open.');

  // Key missing on this Mac, letters easily confused
  await go('#nokey');
  check('key missing: explains why in plain words', (await txt('#gate p')).startsWith('OpenQuickLedger can’t find the key to your accounts on this Mac.'));
  await shot('11-nokey');
  await p.fill('#g-key', KEY.replace('K7QM', 'K7QM').replace('PZ3N', 'PZ3N').replace('9W2H', '9W2H').toLowerCase().replace(/-/g, ''));
  await p.keyboard.press('Enter');
  check('with no password set, the key opens the accounts', !(await visible('#gate')) && (await txt('.msg')).startsWith('Your accounts are open.'));
  await go('#nokey');
  await p.fill('#g-key', 'K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA'.replace('0', 'O'));
  await p.evaluate(() => { document.querySelector('#g-key').value = 'K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA'.replace(/1/g, 'I'); });
  await p.keyboard.press('Enter');
  check('O/0 and I/1 mix-ups are forgiven', !(await visible('#gate')));

  // First run: recovery key cannot be skipped
  await go('#setup');
  check('setup: the key in large grouped characters', (await txt('.rkey')) === KEY.replace(/-/g, ' ') && await p.$eval('.rkey', (x) => parseFloat(getComputedStyle(x).fontSize) >= 30));
  check('VoiceOver reads the key one character at a time', (await p.getAttribute('.rkey', 'aria-label')).startsWith('Recovery key: K 7 Q M 4'));
  check('Continue is disabled until printed or saved', await p.$eval('#gate [type=submit]', (x) => x.disabled) && (await txt('#g-cont-note')) === 'Print it or save it first, then Continue.');
  check('no way past it: no Cancel, no Skip', !(await p.$('[data-gate-cancel]')) && !(await txt('#gate')).match(/skip|later/i));
  await shot('11-setup');
  await p.keyboard.press('Enter');
  check('Return does not get past it', await visible('#gate'));
  const [dl] = await Promise.all([p.waitForEvent('download'), p.click('[data-key-save]')]);
  const body = await (await dl.createReadStream()).toArray().then((c) => Buffer.concat(c).toString());
  check('Save writes a plain text file with the key', dl.suggestedFilename() === 'OpenQuickLedger recovery key.txt' && body.includes(KEY) && body.includes('important papers'));
  check('…and Continue opens up', !(await p.$eval('#gate [type=submit]', (x) => x.disabled)) && (await txt('#g-cont-note')) === 'Done. You can continue.');
  await p.emulateMedia({ media: 'print' });
  check('printing shows the key sheet only', await p.evaluate(() => getComputedStyle(document.querySelector('.rkey')).display !== 'none'
    && getComputedStyle(document.querySelector('[data-key-print]')).display === 'none' && getComputedStyle(document.querySelector('.print-only')).display === 'block'));
  await shot('11-setup-print');
  await p.emulateMedia({ media: 'screen' });
  await go('#setup');
  await p.click('[data-key-print]');
  check('Print also opens Continue', (await p.evaluate(() => window.__printed)) === 1 && !(await p.$eval('#gate [type=submit]', (x) => x.disabled)));
  await p.click('#gate [type=submit]');
  check('Continue finishes setup', !(await visible('#gate')) && (await txt('.msg')) === 'Setup is finished. Your accounts are ready.');

  // Settings › Password
  await go('');
  await p.keyboard.press('Control+,');
  check('Cmd-, opens Preferences', (await txt('h1')) === 'Preferences' && (await p.getAttribute('.band-btn', 'aria-current')) === 'true');
  check('password off: says what that means', (await txt('.settings section')).includes('Off. Anyone who can use this Mac can open OpenQuickLedger.') && !(await txt('.settings')).includes('encrypt'));
  await shot('11-settings-off');
  await p.click('[data-pw-on]');
  await p.fill('#f-pw1', 'abc');
  await p.keyboard.press('Enter');
  check('turn on: too short refused', (await txt('#form-dlg .form-err')).startsWith('Use at least 6'));
  await p.fill('#f-pw1', 'maple street');
  await p.fill('#f-pw2', 'maple street');
  await p.keyboard.press('Enter');
  check('turn on: done, and says when it will be asked', (await txt('.msg')) === 'Password is on. OpenQuickLedger will ask for it the next time it opens.' && (await txt('.settings .state')).startsWith('On.'));
  await shot('11-settings-on');
  await p.click('[data-pw-change]');
  await p.fill('#f-cur', 'nope');
  await p.fill('#f-pw1', 'red gate on elm');
  await p.fill('#f-pw2', 'red gate on elm');
  await p.keyboard.press('Enter');
  check('change: wrong current password refused, field marked', (await txt('#form-dlg .form-err')).startsWith('That isn’t your current password.') && (await p.getAttribute('#f-cur', 'aria-invalid')) === 'true');
  await shot('11-change-wrong');
  await p.fill('#f-cur', 'maple street');
  await p.keyboard.press('Enter');
  check('change: done', (await txt('.msg')) === 'Password changed. Use the new one from now on.');
  await p.click('[data-pw-off]');
  check('turn off: claims no encryption', (await txt('#form-dlg header p')) === 'OpenQuickLedger will open without asking.');
  await p.fill('#f-cur', 'red gate on elm');
  await p.keyboard.press('Enter');
  check('turn off: done', (await txt('.msg')) === 'Password is off. OpenQuickLedger opens without asking.' && !!(await p.$('[data-pw-on]')));

  // New recovery key from Settings
  await p.click('[data-key-new]');
  const k2 = (await txt('.rkey')).replace(/ /g, '-');
  check('new key: a different key, with Cancel and a warning about the old one', k2 !== KEY && /^([0-9A-Z]{4}-){5}[0-9A-Z]{4}$/.test(k2)
    && !!(await p.$('[data-gate-cancel]')) && (await txt('#gate')).includes('Your old key stops working when you click Continue.'));
  await p.click('[data-gate-cancel]');
  check('Cancel keeps the old key', (await p.book()).security.keyHash === keyHash(KEY) && (await txt('.msg')) === 'Kept your recovery key as it was.');
  await p.click('[data-key-new]');
  const k3 = (await txt('.rkey')).replace(/ /g, '-');
  await p.click('[data-key-print]');
  await p.click('#gate [type=submit]');
  check('Continue switches to the new key', (await p.book()).security.keyHash === keyHash(k3) && (await txt('.msg')).startsWith('Your new recovery key is in use.'));

  // Both looks, both sizes
  for (const look of ['drawer', 'checkbook']) {
    for (const [hash, name] of [['#locked', 'unlock'], ['#setup', 'setup'], ['', 'settings']]) {
      await go(hash);
      await p.evaluate((l) => { document.documentElement.dataset.look = l; }, look);
      if (!hash) await p.click('.band-btn');
      for (const [w, h] of [[1280, 800], [1920, 1080]]) {
        await p.setViewportSize({ width: w, height: h });
        await shot(`11-${name}-${look}-${w}`);
      }
      await p.setViewportSize({ width: 1280, height: 800 });
    }
  }
  check('no page errors', errs.length === 0, errs.join(' | '));
  await b.close();
  console.log(results.join('\n'));
})();
