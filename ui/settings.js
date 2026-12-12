// App password, unlock and recovery key screens (ticket 11; data-store ticket 01).
// Prototype only: the password sits in memory as plain text to drive the screens. The real app derives a key from it
// (Argon2id), wraps the database key with it, and never stores the password.
const SEC = { password: null, recovery: "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA", keySaved: "2026-12-10" };
const CROCKFORD = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const normKey = (s) => s.toUpperCase().replace(/O/g, "0").replace(/[IL]/g, "1").replace(/[^0-9A-Z]/g, "");
const groupKey = (s) => s.toUpperCase().replace(/[^0-9A-Z]/g, "").slice(0, 24).match(/.{1,4}/g)?.join("-") || "";
const newKey = () => groupKey([...crypto.getRandomValues(new Uint8Array(24))].map((b) => CROCKFORD[b % 32]).join(""));
// gate: null (app open) | { screen: "unlock" | "recover" | "newpass" | "setup", why, key, saved }
let gate = null;

function openGate(g) {
  gate = g;
  document.body.classList.add("gated");
  renderGate();
}
function closeGate(msg) {
  gate = null;
  document.body.classList.remove("gated");
  $("#gate").innerHTML = "";
  state.msg = msg ? { text: msg, undo: false } : null;
  renderAll();
  ($(".register tbody tr[aria-selected=true]") || $("[data-new]") || $("#sheet h1"))?.focus?.();
}

const pwField = (name, label, auto) => `<label class="gate-lbl" for="g-${name}">${label}</label>
  <input class="field big" type="password" id="g-${name}" name="${name}" autocomplete="${auto}" spellcheck="false">`;

function renderGate() {
  const g = gate;
  let body;
  if (g.screen === "unlock") {
    body = `<h1 id="gate-title">OpenQuickLedger</h1>
      <label class="gate-lbl" for="g-pw">Type your password</label>
      <input class="field big" type="password" id="g-pw" name="pw" autocomplete="current-password" spellcheck="false">
      <p class="gate-err" role="alert"></p><p class="gate-caps" hidden>Caps Lock is on.</p>
      <button type="submit" class="btn primary big">Open</button>
      <button type="button" class="linkbtn gate-link" data-forgot>Forgot password?</button>`;
  } else if (g.screen === "recover") {
    body = `<h1 id="gate-title">Type your recovery key</h1>
      <p>${g.why === "nokey"
        ? "OpenQuickLedger can’t find the key to your accounts on this Mac. That happens after moving to a new Mac or restoring it from a backup. Your recovery key opens them."
        : "It’s the key you printed or saved when you set up OpenQuickLedger: six groups of four letters and numbers."}</p>
      <label class="sr" for="g-key">Recovery key</label>
      <input class="field big rkey-in" id="g-key" name="key" autocomplete="off" autocapitalize="characters" spellcheck="false"
        placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX" aria-describedby="g-key-note">
      <p class="gate-note" id="g-key-note">Capitals, spaces and dashes don’t matter.</p>
      <p class="gate-err" role="alert"></p>
      <button type="submit" class="btn primary big">Continue</button>
      ${g.why === "forgot" ? `<button type="button" class="linkbtn gate-link" data-gate-back>Back to the password</button>` : ""}`;
  } else if (g.screen === "newpass") {
    body = `<h1 id="gate-title">Choose a new password</h1>
      <p>Your recovery key worked. Choose a password to use from now on.</p>
      ${pwField("pw1", "New password", "new-password")}${pwField("pw2", "Type it again", "new-password")}
      <label class="check"><input type="checkbox" data-showpw> Show password</label>
      <p class="gate-err" role="alert"></p>
      <button type="submit" class="btn primary big">Save and open</button>`;
  } else {
    const fresh = g.why === "first";
    body = `<h1 id="gate-title">${fresh ? "Save your recovery key" : "Your new recovery key"}</h1>
      <p>If you forget your password or move to a new Mac, this key is the only way to open your accounts.
        Nobody else has a copy: not the developer, not Apple.</p>
      <p class="rkey" aria-label="Recovery key: ${[...g.key.replace(/-/g, "")].join(" ")}">${g.key.split("-").map((x) => `<span>${x}</span>`).join("")}</p>
      <p class="print-only">Made ${dayName(D.today)}, ${D.today.slice(0, 4)}. OpenQuickLedger recovery key.</p>
      <p class="gate-keep">Keep it with your important papers. Anyone who has it and a copy of your file can open your accounts.
        ${fresh ? "" : "Your old key stops working when you click Continue."}</p>
      <div class="gate-row"><button type="button" class="btn big" data-key-print>Print…</button>
        <button type="button" class="btn big" data-key-save>Save as a file…</button></div>
      <p class="gate-note" id="g-cont-note" role="status">${g.saved ? "Done. You can continue." : "Print it or save it first, then Continue."}</p>
      <div class="gate-row"><button type="submit" class="btn primary big" ${g.saved ? "" : "disabled"} aria-describedby="g-cont-note">Continue</button>
        ${fresh ? "" : `<button type="button" class="btn big" data-gate-cancel>Cancel</button>`}</div>`;
  }
  $("#gate").innerHTML = `<form class="gate-card${g.screen === "setup" ? " wide" : ""}" novalidate aria-labelledby="gate-title">${body}</form>`;
  ($("#gate input:not([type=checkbox])") || $("#gate [data-key-print]"))?.focus();
}

function gateFail(msg) {
  $("#gate .gate-err").textContent = msg;
  const f = $("#gate input:not([type=checkbox])");
  f.setAttribute("aria-invalid", "true");
  f.focus();
  f.select();
}

function gateSubmit(f) {
  const g = gate;
  if (g.screen === "unlock") {
    if (f.get("pw") === SEC.password) return closeGate();
    return gateFail(f.get("pw") ? "That isn’t the password. Check that Caps Lock is off, then type it again." : "Type your password, then press Return.");
  }
  if (g.screen === "recover") {
    if (normKey(f.get("key")) !== normKey(SEC.recovery)) {
      return gateFail("That isn’t the recovery key for these accounts. Check each group against your printed copy.");
    }
    if (g.why === "nokey" && !SEC.password) return closeGate("Your accounts are open. The key is saved on this Mac again.");
    return openGate({ screen: "newpass", why: g.why });
  }
  if (g.screen === "newpass") {
    const err = newPassError(f.get("pw1"), f.get("pw2"));
    if (err) return gateFail(err);
    SEC.password = f.get("pw1");
    return closeGate("Your new password is set. Your accounts are open.");
  }
  if (g.screen === "setup" && g.saved) {
    if (g.why === "new") Object.assign(SEC, { recovery: g.key, keySaved: D.today });
    return closeGate(g.why === "first" ? "Setup is finished. Your accounts are ready." : "Your new recovery key is in use. Throw away the old one.");
  }
}

function newPassError(a, b) {
  if (!a) return "Type a password in the first box.";
  if (a.length < 6) return "Use at least 6 characters. A short sentence is easy to remember, for example “blue door on maple street”.";
  if (a !== b) return "The two boxes don’t match. Type the same password in both.";
  return "";
}

function saveKeyFile(key) {
  const text = `OpenQuickLedger recovery key\n\n${key}\n\nMade ${dayName(D.today)}, ${D.today.slice(0, 4)}.\n`
    + "It opens your accounts if you forget your password or move to a new Mac.\n"
    + "Keep it with your important papers. Anyone who has it and a copy of your file can open your accounts.\n";
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  a.download = "OpenQuickLedger recovery key.txt";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

function gateClick(el) {
  if (el("[data-forgot]")) return openGate({ screen: "recover", why: "forgot" });
  if (el("[data-gate-back]")) return openGate({ screen: "unlock" });
  if (el("[data-gate-cancel]")) return closeGate("Kept your recovery key as it was.");
  const pr = el("[data-key-print]"), sv = el("[data-key-save]");
  if (pr || sv) {
    if (pr) window.print(); else saveKeyFile(gate.key);
    gate.saved = true;
    $("#gate [type=submit]").disabled = false;
    $("#g-cont-note").textContent = "Done. You can continue.";
  }
}

/* ---------- Settings screen ---------- */

function renderSettings() {
  const on = !!SEC.password;
  $("#sheet").innerHTML = `
    <header class="sheet-head"><div><h1>Settings</h1><div class="sub">Password and recovery key</div></div></header>
    <div class="table-wrap settings">
      <section aria-labelledby="s-pw"><h2 id="s-pw">Password</h2>
        <p class="state">${on ? "<b>On.</b> OpenQuickLedger asks for it each time it opens."
          : "<b>Off.</b> Anyone who can use this Mac can open OpenQuickLedger. Your accounts are still stored encrypted."}</p>
        <div class="gate-row">${on ? `<button class="btn" data-pw-change>Change password…</button><button class="btn" data-pw-off>Turn off password…</button>`
          : `<button class="btn primary" data-pw-on>Turn on password…</button>`}</div></section>
      <section aria-labelledby="s-key"><h2 id="s-key">Recovery key</h2>
        <p class="state">Opens your accounts if you forget the password or move to a new Mac. You saved it on ${dayName(SEC.keySaved)}, ${SEC.keySaved.slice(0, 4)}.</p>
        <div class="gate-row"><button class="btn" data-key-new>Make a new recovery key…</button></div>
        <p class="form-note">Do this if the printed key is lost or someone else may have seen it.</p></section>
    </div>
    <footer class="toolbar" aria-label="Settings"><span class="msg" role="status" aria-live="polite">${msgHTML()}</span></footer>`;
}

function pwForm(kind) {
  const cur = kind !== "on" ? `<label for="f-cur">Current password</label><input class="field" type="password" id="f-cur" name="cur" autocomplete="current-password">` : "";
  const nw = kind !== "off" ? `<label for="f-pw1">New password</label><input class="field" type="password" id="f-pw1" name="pw1" autocomplete="new-password">
    <label for="f-pw2">Type it again</label><input class="field" type="password" id="f-pw2" name="pw2" autocomplete="new-password">
    <span></span><label class="check"><input type="checkbox" data-showpw> Show password</label>` : "";
  const t = { on: ["Turn on password", "OpenQuickLedger will ask for it each time it opens. If you forget it, your recovery key still opens your accounts."],
    change: ["Change password", "Type the password you use now, then the new one."],
    off: ["Turn off password", "OpenQuickLedger will open without asking. Your accounts stay encrypted, and this Mac keeps the key."] }[kind];
  openForm(`
    <header><h2 id="form-title">${t[0]}</h2><p>${t[1]}</p></header>
    <div class="form-grid">${cur}${nw}</div>
    <p class="form-err" role="alert"></p>
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel>Cancel</button>
      <button type="submit" class="btn primary">${t[0]}</button></footer>`,
  (f) => {
    if (kind !== "on" && f.get("cur") !== SEC.password) return formFail("That isn’t your current password. Check that Caps Lock is off, then type it again.", "cur");
    if (kind !== "off") { const err = newPassError(f.get("pw1"), f.get("pw2")); if (err) return formFail(err, err.includes("match") ? "pw2" : "pw1"); }
    SEC.password = kind === "off" ? null : f.get("pw1");
    closeForm();
    state.msg = { text: { on: "Password is on. OpenQuickLedger will ask for it the next time it opens.", change: "Password changed. Use the new one from now on.",
      off: "Password is off. Your accounts stay encrypted on this Mac." }[kind], undo: false };
    renderAll();
    $(`[data-pw-${kind === "off" ? "on" : "change"}]`)?.focus();
  });
}

function settingsClick(el) {
  if (el("[data-pw-on]")) return pwForm("on"), true;
  if (el("[data-pw-change]")) return pwForm("change"), true;
  if (el("[data-pw-off]")) return pwForm("off"), true;
  if (el("[data-key-new]")) return openGate({ screen: "setup", why: "new", key: newKey(), saved: false }), true;
  return false;
}

function initSettings() {
  document.addEventListener("submit", (e) => {
    if (!e.target.closest("#gate")) return;
    e.preventDefault();
    gateSubmit(new FormData(e.target));
  });
  document.addEventListener("input", (e) => {
    if (!e.target.closest("#gate")) return;
    e.target.removeAttribute("aria-invalid");
    $("#gate .gate-err") && ($("#gate .gate-err").textContent = "");
    if (e.target.name === "key" && e.target.selectionStart === e.target.value.length) e.target.value = groupKey(e.target.value);
  });
  for (const ev of ["keydown", "keyup"]) document.addEventListener(ev, (e) => {
    const caps = $("#gate .gate-caps");
    if (caps && e.getModifierState) caps.hidden = !e.getModifierState("CapsLock");
  });
  // Prototype entry points: #locked (password on), #setup (first run), #nokey (key missing on this Mac).
  if (location.hash === "#locked") { SEC.password = "maple street"; openGate({ screen: "unlock" }); }
  if (location.hash === "#setup") openGate({ screen: "setup", why: "first", key: SEC.recovery, saved: false });
  if (location.hash === "#nokey") openGate({ screen: "recover", why: "nokey" });
}
