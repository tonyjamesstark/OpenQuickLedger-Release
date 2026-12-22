// The page's only script. It knows nothing about accounts: it sends each user action to the Rust controller
// (crates/core, docs/adr/0002-mvc-in-rust.md) with every named control's value, and applies the reply.
//   data-intent          a click sends it            data-dblintent       a double-click sends it
//   data-input-intent    typing sends it             data-change-intent   a change sends it
//   data-keys            {key: intent} for keys pressed inside it (the nearest one only)
//   data-idle-keys       {key: intent} for keys pressed with no row selected and nothing but a button focused
//   data-context         right-click target          data-cancel-intent   Esc on a <dialog>
//   data-datekeys        the keys a date field answers to      data-clears   typing here empties that field
const TAURI = window.__TAURI__?.core;
const $ = (s) => document.querySelector(s);
const named = (n) => document.querySelector(`[name="${CSS.escape(n)}"]`);
let keys = {};
let queue = Promise.resolve();
let pending = 0;

const client = (() => {
  try { return localStorage.client || (localStorage.client = Math.random().toString(36).slice(2)); } catch { return "page"; }
})();

const localToday = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

function fields() {
  const f = {};
  for (const el of document.querySelectorAll("input[name], select[name], textarea[name]")) {
    if (el.type === "radio") { if (el.checked) f[el.name] = el.value; }
    else f[el.name] = el.type === "checkbox" ? (el.checked ? "true" : "") : el.value;
  }
  return f;
}

function post(request) {
  if (TAURI) return TAURI.invoke("dispatch", { request });
  return fetch(`dispatch?client=${client}`, { method: "POST", body: JSON.stringify(request) }).then((r) => {
    if (!r.ok) throw new Error(`dispatch: ${r.status}`);
    return r.json();
  });
}

// Requests go one at a time, each with the fields as they are when it is sent.
// body[data-busy] is set while any are on their way, or a print or save will send one (the walkthroughs wait for
// it to go).
function hold(promise) {
  pending++;
  document.body.dataset.busy = "";
  return Promise.resolve(promise).catch((e) => console.error(e))
    .finally(() => { if (!--pending) delete document.body.dataset.busy; });
}

function send(intent) {
  pending++;
  document.body.dataset.busy = "";
  queue = queue.then(() => {
    const request = { intent, fields: fields(), today: localToday(), active: document.activeElement?.name || null,
      look: document.documentElement.dataset.look };
    return post(request).then((reply) => apply(reply, request.fields));
  }).catch((e) => console.error(e))
    .finally(() => { if (!--pending) delete document.body.dataset.busy; });
  return queue;
}

function setLook(look) {
  document.documentElement.dataset.look = look;
  document.querySelectorAll(".seg button").forEach((b) => b.setAttribute("aria-pressed", b.dataset.look === look));
  try { localStorage.setItem("look", look); } catch {}
}

const printPage = () => (TAURI ? TAURI.invoke("print_page") : Promise.resolve(window.print()));

function apply(r, sent = {}) {
  // A region holding the focused control is replaced with a copy of it: keep the focus and the caret, and what was
  // typed there since the request left.
  const was = document.activeElement;
  const live = was?.name ? { name: was.name, value: was.value, start: was.selectionStart, end: was.selectionEnd,
    atEnd: was.selectionStart != null && was.selectionStart === was.value?.length } : null;
  for (const [id, html] of r.regions) {
    const el = document.getElementById(id);
    if (el) el.innerHTML = html;
  }
  document.body.classList.toggle("gated", r.gated);
  if (live && !was.isConnected) {
    const el = named(live.name);
    if (el) {
      if (live.value !== sent[live.name]) el.value = live.value;
      el.focus();
      try { live.atEnd ? el.setSelectionRange(el.value.length, el.value.length) : el.setSelectionRange(live.start, live.end); } catch {}
    }
  }
  for (const [name, value] of Object.entries(r.values)) {
    const el = named(name);
    if (!el || (el === document.activeElement && name in sent && el.value !== sent[name])) continue;
    const atEnd = el === document.activeElement && el.selectionStart === el.value.length;
    el.value = value;
    if (atEnd) try { el.setSelectionRange(value.length, value.length); } catch {}
  }
  for (const [id, open] of Object.entries(r.dialogs)) {
    const d = document.getElementById(id);
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }
  if (r.invalid) named(r.invalid)?.setAttribute("aria-invalid", "true");
  if (r.to_bottom) { const el = $(r.to_bottom); if (el) el.scrollTop = el.scrollHeight; }
  if (r.focus) {
    const el = $(r.focus[0]);
    el?.focus();
    if (r.focus[1]) el?.select?.();
  }
  if (r.reveal) $(r.reveal)?.scrollIntoView({ block: "nearest" });
  if (r.look) setLook(r.look);
  // Only a print that ran counts: cancelling the print sheet sends nothing, so the screen stays as it was.
  if (r.print) hold(printPage().then((printed) => printed !== false && r.after && send(r.after)));
  if (r.save_key) hold(saveKeyFile(r.save_key).then((outcome) => send({ KeyKept: { outcome } })));
  if (r.pick_file) $("#import-file").click();
  if (r.pick_quicken) hold(pickQuicken().then((path) => send({ QuickenChosen: { path } })));
  if (r.menu && TAURI) TAURI.invoke("context_menu", { items: r.menu });
  if (r.keys) keys = r.keys;
  document.body.dataset.ready = "";
}

// In the app Rust shows the Save dialog and writes the file (a blob download writes nothing in the app window); in a
// browser page it is downloaded.
async function saveKeyFile(text) {
  if (TAURI) {
    try {
      const saved = await TAURI.invoke("save_key_file", { text });
      return saved ? { Saved: { file: saved[0], folder: saved[1] } } : "Cancelled";
    } catch (e) { return { Failed: { error: String(e) } }; }
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  a.download = "OpenQuickLedger recovery key.txt";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  return "Downloaded";
}

// In the app the system Open dialog picks the bundle; a browser page can't give a file's path, so it asks for one
// (the dev server reads it on its own machine).
async function pickQuicken() {
  if (TAURI) {
    try { return await TAURI.invoke("pick_quicken"); } catch { return null; }
  }
  // A browser page has no Open dialog: the walkthroughs set the file's path here first.
  return window.oqlQuickenFile ?? null;
}

function sendFiles(files) {
  if (files.length) hold(files[0].text().then((text) => send({ FileChosen: { name: files[0].name, text, more: files.length > 1 } })));
}

const intentOf = (el, attr) => JSON.parse(el.getAttribute(attr));
const isTyping = () => !!document.activeElement?.matches?.("textarea, input:not([type=checkbox], [type=radio], [type=button])");

function menuChoice(id) {
  if ((id === "undo" || id === "redo") && isTyping()) return document.execCommand(id);
  send({ Menu: { id } });
}

document.addEventListener("click", (e) => {
  const look = e.target.closest("[data-look]:not(html)");
  if (look) return setLook(look.dataset.look);
  const el = e.target.closest("[data-intent]");
  if (el) send(intentOf(el, "data-intent"));
});

document.addEventListener("dblclick", (e) => {
  if (e.target.closest("button")) return;
  const el = e.target.closest("[data-dblintent]");
  if (el) send(intentOf(el, "data-dblintent"));
});

document.addEventListener("input", (e) => {
  const t = e.target;
  t.removeAttribute?.("aria-invalid");
  if (t.dataset.clears && t.value) { const other = named(t.dataset.clears); if (other) other.value = ""; }
  const el = t.closest?.("[data-input-intent]");
  if (el) send(intentOf(el, "data-input-intent"));
});

document.addEventListener("change", (e) => {
  if (e.target.id === "import-file") {
    const files = [...e.target.files];
    e.target.value = "";
    return sendFiles(files);
  }
  const el = e.target.closest?.("[data-change-intent]");
  if (el) send(intentOf(el, "data-change-intent"));
});

const hasFiles = (e) => [...(e.dataTransfer?.types || [])].includes("Files");
document.addEventListener("dragover", (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  e.dataTransfer.dropEffect = "copy";
  document.body.classList.add("dropping");
});
document.addEventListener("dragleave", (e) => { if (!e.relatedTarget) document.body.classList.remove("dropping"); });
document.addEventListener("drop", (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  document.body.classList.remove("dropping");
  sendFiles([...e.dataTransfer.files]);
});

for (const ev of ["keydown", "keyup"]) document.addEventListener(ev, (e) => {
  if (!e.getModifierState) return;
  for (const el of document.querySelectorAll("[data-capslock]")) el.hidden = !e.getModifierState("CapsLock");
});

document.addEventListener("submit", (e) => e.preventDefault());

document.addEventListener("cancel", (e) => {
  if (!e.target.hasAttribute?.("data-cancel-intent")) return;
  e.preventDefault();
  send(intentOf(e.target, "data-cancel-intent"));
}, true);

const keyCombo = (e) => (e.altKey ? "alt+" : "") + (e.shiftKey ? "shift+" : "")
  + (/^Key[A-Z]$/.test(e.code) ? e.code.slice(3).toLowerCase() : e.key);

document.addEventListener("keydown", (e) => {
  const t = e.target;
  const mod = e.metaKey || e.ctrlKey;
  if (!mod && t.dataset?.datekeys?.includes(e.key) && e.key.length === 1) {
    e.preventDefault();
    return send({ DateKey: { key: e.key, field: t.name } });
  }
  if (mod) {
    const id = keys[keyCombo(e)];
    // In the app the menu item has the same key and sends it itself.
    if (!id || TAURI || (["undo", "redo"].includes(id) && isTyping())) return;
    e.preventDefault();
    return send({ Menu: { id } });
  }
  // With nothing focused, or only a button (a register just opened from the sidebar, an edit just cancelled), keys go
  // to the selected row, else to the view's idle keys.
  const idle = (t === document.body || t.tagName === "BUTTON") && !$("dialog[open]");
  const box = t.closest?.("[data-keys]") || (idle && $('#rows [tabindex="0"][data-keys]'));
  const map = box ? box.dataset.keys : idle && $("[data-idle-keys]")?.dataset.idleKeys;
  const intent = map && JSON.parse(map)[e.key];
  if (!intent) return;
  if (e.key === "Enter" && ["BUTTON", "SELECT", "TEXTAREA"].includes(t.tagName)) return;
  e.preventDefault();
  send(intent);
});

document.addEventListener("contextmenu", (e) => {
  if (!TAURI || e.target.closest("input, textarea")) return;
  e.preventDefault();
  const el = e.target.closest("[data-context]");
  if (el) send({ ContextMenu: { on: intentOf(el, "data-context") } });
});

try { const saved = localStorage.getItem("look"); if (saved) setLook(saved); } catch {}
window.__TAURI__?.event.listen("menu", (e) => menuChoice(e.payload));
send({ Boot: { sample: new URLSearchParams(location.search).has("sample"), hash: location.hash } });
