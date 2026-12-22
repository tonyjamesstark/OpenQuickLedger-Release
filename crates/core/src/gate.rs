//! Screens that cover the app (#gate): first-run setup, the password, and the recovery key. Fields are named
//! "gate.<name>"; what is typed is kept in `Ui::gate_vals`.

use crate::controller::{Intent, KeyOutcome, Lock, Refused, Secret, Session, Store};
use crate::format::{day_name, esc, signed_money};
use crate::forms::{self, FormKind, PwChange};
use crate::menu::MenuId;
use crate::security::{self, SAMPLE_KEY};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    /// The key made during setup.
    First,
    /// A new key made from Preferences.
    New,
    Forgot,
    /// The key to the accounts is missing on this Mac.
    NoKey,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Gate {
    Setup { step: String, path: String, note: String },
    Unlock { err: String },
    Recover { why: Why, err: String },
    NewPass { why: Why, err: String },
    Key { why: Why, key: String, saved: bool, note: String },
}

/// The gate a book opens with: setup until it is finished, then the password if one is set. In sample mode the
/// walkthroughs open screens directly: #locked (password on), #setup (the recovery key screen), #nokey.
pub fn at_boot(s: &mut Session, hash: &str) {
    if s.sample {
        match hash {
            "#locked" => {
                s.book.security.pw_hash = Some(security::sha256("maple street"));
                open(s, Gate::Unlock { err: String::new() });
            }
            "#setup" => {
                open(s, Gate::Key { why: Why::First, key: SAMPLE_KEY.into(), saved: false, note: String::new() })
            }
            "#nokey" => open(s, Gate::Recover { why: Why::NoKey, err: String::new() }),
            _ => {}
        }
        return;
    }
    match s.locked {
        Some(Lock::Password) => return open(s, Gate::Unlock { err: String::new() }),
        Some(Lock::NoKey) => return open(s, Gate::Recover { why: Why::NoKey, err: String::new() }),
        None => {}
    }
    if s.save_blocked.is_some() {
        return;
    }
    if let Some(step) = s.book.setup.clone() {
        open(s, Gate::Setup { step, path: String::new(), note: String::new() });
    } else if s.book.security.pw_hash.is_some() {
        open(s, Gate::Unlock { err: String::new() });
    }
}

fn open(s: &mut Session, g: Gate) {
    s.ui.gate_vals.clear();
    let focus = match &g {
        Gate::Setup { .. } => {
            "#gate [data-setup-look][aria-checked=true], #gate .btn.primary:not([disabled]), #gate .rep-pick, #gate [data-setup-go]"
        }
        Gate::Key { .. } => "#gate [data-key-print]",
        _ => "#gate input:not([type=checkbox])",
    };
    if let Gate::Setup { step, .. } = &g {
        s.book.setup = Some(step.clone());
    }
    s.ui.gate = Some(g);
    s.focus(focus, false);
}

fn close(s: &mut Session, msg: &str) {
    s.ui.gate = None;
    s.ui.gate_vals.clear();
    s.ui.msg = (!msg.is_empty()).then(|| crate::controller::Msg { text: msg.into(), undo: false });
    if s.list().sel.is_some() {
        s.focus_row();
    } else {
        s.focus("[data-new], #sheet h1", false);
    }
}

/// Changes the store's keys; nothing in sample mode, whose book isn't the one on disk.
pub fn keep(s: &mut Session, f: impl FnOnce(&mut dyn Store) -> Result<(), String>) -> Result<(), String> {
    if s.sample {
        Ok(())
    } else {
        f(s.store())
    }
}

fn refused(s: &mut Session, r: Refused, wrong: &str) {
    match r {
        Refused::Wrong => fail(s, wrong),
        Refused::NoRecoveryKey => fail(s, NO_KEY_MADE),
        Refused::Failed(e) => {
            fail(s, &format!("Couldn’t open your accounts ({e}). Quit OpenQuickLedger and open it again."))
        }
    }
}

const WRONG_PW: &str = "That isn’t the password. Check that Caps Lock is off, then type it again.";
const WRONG_KEY: &str = "That isn’t the recovery key for these accounts. Check each group against your printed copy.";
const NO_KEY_MADE: &str =
    "No recovery key was made for these accounts, so only the password opens them. Use your password instead.";

fn val<'a>(s: &'a Session, name: &str) -> &'a str {
    s.ui.gate_vals.get(name).map(String::as_str).unwrap_or("")
}

fn fail(s: &mut Session, msg: &str) {
    if let Some(Gate::Unlock { err } | Gate::Recover { err, .. } | Gate::NewPass { err, .. }) = &mut s.ui.gate {
        *err = msg.into();
    }
    let field = ["pw", "key", "pw1"].into_iter().find(|n| s.ui.gate_vals.contains_key(*n)).unwrap_or("pw");
    s.focus(&format!("#gate [name=\"gate.{field}\"]"), true);
    s.reply().invalid = Some(format!("gate.{field}"));
}

pub fn setup_note(s: &mut Session, note: &str) {
    if let Some(Gate::Setup { note: n, .. }) = &mut s.ui.gate {
        *n = note.into();
    }
}

/// After a bank file is brought in during setup: back to the bank-files step, saying what came in.
pub fn imported(s: &mut Session, note: &str) {
    let Some(Gate::Setup { step, .. }) = &s.ui.gate else { return };
    if step != "bank" && step != "hand" {
        open(s, Gate::Setup { step: "bank".into(), path: "bank".into(), note: String::new() });
    }
    setup_note(s, note);
}

/// Preferences' actions, outside the gate.
pub fn handle_outside(s: &mut Session, i: &Intent) -> bool {
    match i {
        Intent::PasswordForm { kind } => forms::open(s, FormKind::Password(*kind)),
        Intent::NewKey => {
            if s.blocked_by_edit() {
                return true;
            }
            open(s, Gate::Key { why: Why::New, key: security::new_key(), saved: false, note: String::new() })
        }
        _ => return false,
    }
    true
}

pub fn handle(s: &mut Session, i: &Intent) {
    // The New account form opens over the setup screen.
    if s.ui.form.is_some() {
        return forms::handle(s, i);
    }
    let Some(g) = s.ui.gate.clone() else { return };
    match (i, &g) {
        (Intent::GateTyped, _) => {
            if let Some(Gate::Unlock { err } | Gate::Recover { err, .. } | Gate::NewPass { err, .. }) = &mut s.ui.gate {
                err.clear();
            }
            if let Some(k) = s.ui.gate_vals.get("key") {
                let grouped = security::group_key(k);
                if grouped != *k {
                    s.ui.gate_vals.insert("key".into(), grouped.clone());
                    s.reply().values.insert("gate.key".into(), grouped);
                }
            }
        }
        (Intent::GateSubmit, _) => submit(s, g),
        (Intent::Forgot, Gate::Unlock { .. }) => open(s, Gate::Recover { why: Why::Forgot, err: String::new() }),
        (Intent::GateBack, _) => open(s, Gate::Unlock { err: String::new() }),
        (Intent::GateCancel, Gate::Key { .. }) => {
            let msg = if s.book.security.key_hash.is_some() {
                "Kept your recovery key as it was."
            } else {
                "No recovery key was made."
            };
            close(s, msg)
        }
        (Intent::KeyPrint, Gate::Key { .. }) => {
            s.reply().print = true;
            s.reply().after = Some(Intent::KeyKept { outcome: KeyOutcome::Printed });
        }
        (Intent::KeySave, Gate::Key { key, .. }) => {
            let text = format!("OpenQuickLedger recovery key\n\n{key}\n\nMade {}, {}.\n\
                It opens your accounts if you forget your password or move to a new Mac.\n\
                Keep it with your important papers. Anyone who has it and a copy of your file can open your accounts.\n",
                day_name(&s.today, &s.today), &s.today[..4]);
            s.reply().save_key = Some(text);
        }
        (Intent::KeyKept { outcome }, Gate::Key { .. }) => {
            let (saved, note) = match outcome {
                KeyOutcome::Printed | KeyOutcome::Downloaded => (true, "Done. You can continue.".to_string()),
                KeyOutcome::Saved { file, folder } => {
                    (true, format!("Saved as “{file}” in your {folder} folder. You can continue."))
                }
                KeyOutcome::Cancelled => (false, "Not saved. Choose Save as a file… again, or Print… the key.".into()),
                KeyOutcome::Failed { error } => {
                    (false, format!("Couldn’t save the file ({error}). Print the key instead, or try again."))
                }
            };
            if let Some(Gate::Key { saved: sv, note: n, .. }) = &mut s.ui.gate {
                *sv = *sv || saved;
                *n = note;
            }
        }
        (Intent::GateGo { step }, Gate::Setup { .. }) => setup_go(s, step),
        (Intent::SetupQuicken, Gate::Setup { .. }) => s.reply().pick_quicken = true,
        (Intent::Menu { id }, Gate::Setup { .. }) if id == "import-quicken" => s.reply().pick_quicken = true,
        (Intent::QuickenChosen { path: None }, Gate::Setup { .. }) => setup_note(s, "No file was chosen."),
        (Intent::QuickenChosen { path: Some(path) }, Gate::Setup { .. }) => {
            let mut book = s.book.clone();
            match crate::quicken::read_into(&mut book, path) {
                Ok(notes) => {
                    s.book = book;
                    s.ui.quicken_notes = notes;
                    open(s, Gate::Setup { step: "quicken".into(), path: "quicken".into(), note: String::new() });
                }
                Err(why) => setup_note(s, &why),
            }
        }
        (Intent::SetupAdd, Gate::Setup { .. }) => forms::open(s, FormKind::NewAccount { for_setup: true }),
        (Intent::SetupLook { look }, Gate::Setup { .. }) => {
            s.ui.look = look.clone();
            s.reply().look = Some(look.clone());
        }
        (Intent::FileChosen { .. }, Gate::Setup { .. }) => crate::import::file_chosen(s, i),
        (Intent::Menu { id }, Gate::Setup { .. }) if MenuId::parse(id) == Some(MenuId::Import) => {
            s.reply().pick_file = true
        }
        _ => {}
    }
}

fn setup_go(s: &mut Session, step: &str) {
    if step == "finish" {
        let key = if s.sample { SAMPLE_KEY.into() } else { security::new_key() };
        return open(s, Gate::Key { why: Why::First, key, saved: false, note: String::new() });
    }
    let path = match &s.ui.gate {
        Some(Gate::Setup { path, .. }) => path.clone(),
        _ => String::new(),
    };
    let path = if step == "bank" || step == "hand" { step.to_string() } else { path };
    if (step == "look" || step == "done") && s.book.accounts.is_empty() {
        return;
    }
    open(s, Gate::Setup { step: step.into(), path, note: String::new() });
}

fn submit(s: &mut Session, g: Gate) {
    match g {
        Gate::Unlock { .. } => {
            let pw = val(s, "pw").to_string();
            if pw.is_empty() {
                return fail(s, "Type your password, then press Return.");
            }
            if s.locked.is_some() {
                return match s.unlock(Secret::Password(&pw)) {
                    Ok(()) => close(s, ""),
                    Err(r) => refused(s, r, WRONG_PW),
                };
            }
            if !security::pw_matches(&s.book, &pw) {
                return fail(s, WRONG_PW);
            }
            // A book from before the store only had the password's hash: from now on it locks the file too.
            let _ = keep(s, |st| st.set_password(Some(&pw)));
            close(s, "")
        }
        Gate::Recover { why, .. } => {
            let key = security::norm_key(val(s, "key"));
            if s.locked.is_some() {
                if let Err(r) = s.unlock(Secret::Recovery(&key)) {
                    return refused(s, r, WRONG_KEY);
                }
            } else {
                if s.book.security.key_hash.is_none() {
                    return fail(s, NO_KEY_MADE);
                }
                if !security::key_matches(&s.book, &key) {
                    return fail(s, WRONG_KEY);
                }
            }
            if why == Why::NoKey && s.book.security.pw_hash.is_none() {
                if let Err(e) = keep(s, |st| st.remember()) {
                    return close(s, &format!("Your accounts are open, but the key couldn’t be saved on this Mac ({e}), so the recovery key will be asked for again next time."));
                }
                return close(s, "Your accounts are open. The key is saved on this Mac again.");
            }
            open(s, Gate::NewPass { why, err: String::new() })
        }
        Gate::NewPass { .. } => {
            let pw = val(s, "pw1").to_string();
            let err = security::new_pass_error(&pw, val(s, "pw2"));
            if !err.is_empty() {
                return fail(s, &err);
            }
            if let Err(e) = keep(s, |st| st.set_password(Some(&pw))) {
                return fail(s, &format!("Couldn’t set the new password ({e}). Choose Save and open to try again."));
            }
            s.book.security.pw_hash = Some(security::sha256(&pw));
            close(s, "Your new password is set. Your accounts are open.")
        }
        Gate::Key { why, key, saved: true, .. } => {
            let norm = security::norm_key(&key);
            if let Err(e) = keep(s, |st| st.set_recovery(&norm)) {
                if let Some(Gate::Key { note, .. }) = &mut s.ui.gate {
                    *note = format!("Couldn’t keep the new key ({e}). Choose Continue to try again.");
                }
                return;
            }
            let had = s.book.security.key_hash.is_some();
            s.book.security.key_hash = Some(security::sha256(&norm));
            s.book.security.key_saved = Some(s.today.clone());
            if why == Why::First {
                s.book.setup = None;
                s.open_account(None);
                return close(s, "Setup is finished. Your accounts are ready.");
            }
            close(
                s,
                if had {
                    "Your new recovery key is in use. Throw away the old one."
                } else {
                    "Your recovery key is made. A password can be turned on now, if you want one."
                },
            )
        }
        _ => {}
    }
}

/* ---------- view ---------- */

fn on(i: &Intent) -> String {
    format!(" data-intent=\"{}\"", esc(&serde_json::to_string(i).unwrap()))
}

fn typed() -> String {
    format!(" data-input-intent=\"{}\"", esc(&serde_json::to_string(&Intent::GateTyped).unwrap()))
}

// Each gate screen's text is built from its own parts first, which reads better than one format! for all of them.
#[allow(clippy::format_in_format_args)]
pub fn render(s: &Session) -> String {
    let Some(g) = &s.ui.gate else { return String::new() };
    let wide = matches!(g, Gate::Setup { .. });
    let keys = esc(&serde_json::json!({ "Enter": Intent::GateSubmit }).to_string());
    let body = match g {
        Gate::Setup { step, path, note } => {
            return format!(
                "<form class=\"gate-card wide setup\" novalidate aria-labelledby=\"gate-title\">{}</form>",
                setup(s, step, path, note)
            )
        }
        Gate::Unlock { err } => format!(
            r#"<h1 id="gate-title">OpenQuickLedger</h1>
      <label class="gate-lbl" for="g-pw">Type your password</label>
      <input class="field big" type="password" id="g-pw" name="gate.pw" value="{pw}" autocomplete="current-password" spellcheck="false"{typed}>
      <p class="gate-err" role="alert">{err}</p><p class="gate-caps" data-capslock hidden>Caps Lock is on.</p>
      <button type="submit" class="btn primary big"{submit}>Open</button>
      <button type="button" class="linkbtn gate-link" data-forgot{forgot}>Forgot password?</button>"#,
            pw = esc(val(s, "pw")),
            typed = typed(),
            err = esc(err),
            submit = on(&Intent::GateSubmit),
            forgot = on(&Intent::Forgot)
        ),
        Gate::Recover { why, err } => format!(
            r#"<h1 id="gate-title">Type your recovery key</h1>
      <p>{words}</p>
      <label class="sr" for="g-key">Recovery key</label>
      <input class="field big rkey-in" id="g-key" name="gate.key" value="{key}" autocomplete="off" autocapitalize="characters" spellcheck="false"
        placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX" aria-describedby="g-key-note"{typed}>
      <p class="gate-note" id="g-key-note">Capitals, spaces and dashes don’t matter.</p>
      <p class="gate-err" role="alert">{err}</p>
      <button type="submit" class="btn primary big"{submit}>Continue</button>
      {back}"#,
            words = if *why == Why::NoKey {
                "OpenQuickLedger can’t find the key to your accounts on this Mac. That happens after moving to a new Mac or restoring it from a backup. Your recovery key opens them."
            } else {
                "It’s the key you printed or saved when you set up OpenQuickLedger: six groups of four letters and numbers."
            },
            key = esc(val(s, "key")),
            typed = typed(),
            err = esc(err),
            submit = on(&Intent::GateSubmit),
            back = if *why == Why::Forgot {
                format!("<button type=\"button\" class=\"linkbtn gate-link\" data-gate-back{}>Back to the password</button>", on(&Intent::GateBack))
            } else {
                String::new()
            }
        ),
        Gate::NewPass { err, .. } => {
            let ty = if val(s, "show") == "true" { "text" } else { "password" };
            let pw = |name: &str, label: &str| {
                format!("<label class=\"gate-lbl\" for=\"g-{name}\">{label}</label>\
                <input class=\"field big\" type=\"{ty}\" id=\"g-{name}\" name=\"gate.{name}\" value=\"{}\" autocomplete=\"new-password\" spellcheck=\"false\"{}>",
                esc(val(s, name)), typed())
            };
            format!(
                r#"<h1 id="gate-title">Choose a new password</h1>
      <p>Your recovery key worked. Choose a password to use from now on.</p>
      {pw1}{pw2}
      <label class="check"><input type="checkbox" name="gate.show" data-showpw{checked}{refresh}> Show password</label>
      <p class="gate-err" role="alert">{err}</p>
      <button type="submit" class="btn primary big"{submit}>Save and open</button>"#,
                pw1 = pw("pw1", "New password"),
                pw2 = pw("pw2", "Type it again"),
                checked = if ty == "text" { " checked" } else { "" },
                refresh = format!(" data-change-intent=\"{}\"", esc(&serde_json::to_string(&Intent::Refresh).unwrap())),
                err = esc(err),
                submit = on(&Intent::GateSubmit)
            )
        }
        Gate::Key { why, key, saved, note } => {
            let fresh = *why == Why::First || s.book.security.key_hash.is_none();
            let spelled: Vec<String> = key.replace('-', "").chars().map(String::from).collect();
            format!(
                r#"<h1 id="gate-title">{title}</h1>
      <p>If you forget your password or move to a new Mac, this key is the only way to open your accounts.
        Nobody else has a copy: not the developer, not Apple.</p>
      <p class="rkey" aria-label="Recovery key: {spelled}">{groups}</p>
      <p class="print-only">Made {made}, {year}. OpenQuickLedger recovery key.</p>
      <p class="gate-keep">Keep it with your important papers. Anyone who has it and a copy of your file can open your accounts.
        {old}</p>
      <div class="gate-row"><button type="button" class="btn big" data-key-print{print}>Print…</button>
        <button type="button" class="btn big" data-key-save{save}>Save as a file…</button></div>
      <p class="gate-note" id="g-cont-note" role="status">{note}</p>
      <div class="gate-row"><button type="submit" class="btn primary big"{submit}{off} aria-describedby="g-cont-note">Continue</button>
        {cancel}</div>"#,
                title = if fresh { "Save your recovery key" } else { "Your new recovery key" },
                spelled = spelled.join(" "),
                groups = key.split('-').map(|x| format!("<span>{x}</span>")).collect::<String>(),
                made = day_name(&s.today, &s.today),
                year = &s.today[..4],
                old = if fresh { "" } else { "Your old key stops working when you click Continue." },
                print = on(&Intent::KeyPrint),
                save = on(&Intent::KeySave),
                note = if !note.is_empty() {
                    esc(note)
                } else if *saved {
                    "Done. You can continue.".into()
                } else {
                    "Print it or save it first, then Continue.".into()
                },
                submit = on(&Intent::GateSubmit),
                off = if *saved { "" } else { " disabled" },
                cancel = if *why == Why::New {
                    format!(
                        "<button type=\"button\" class=\"btn big\" data-gate-cancel{}>Cancel</button>",
                        on(&Intent::GateCancel)
                    )
                } else {
                    String::new()
                }
            )
        }
    };
    format!(
        "<form class=\"gate-card{}\" novalidate aria-labelledby=\"gate-title\" data-keys=\"{keys}\">{body}</form>",
        if wide { " wide" } else { "" }
    )
}

fn account_list(s: &Session) -> String {
    if s.book.accounts.is_empty() {
        return "<p class=\"setup-none\">No accounts yet.</p>".into();
    }
    let items: String = s
        .book
        .accounts
        .iter()
        .map(|a| {
            let n = a.txns.len();
            format!(
                "<li><b>{}</b><span>{}{}balance\n      {}</span></li>",
                esc(&a.name),
                if n > 0 { format!("{n} transaction{} · ", if n == 1 { "" } else { "s" }) } else { String::new() },
                if a.closed { "closed · " } else { "" },
                signed_money(a.balance())
            )
        })
        .collect();
    format!("<ul class=\"setup-accts\">{items}</ul>")
}

pub(crate) const LOOKS: [(&str, &str, &str); 2] = [
    ("drawer", "File Drawer", "Calm grey and blue, like folders in a cabinet."),
    ("checkbook", "Checkbook", "Green rows, like the register in a paper checkbook."),
];

fn setup(s: &Session, step: &str, path: &str, note: &str) -> String {
    let prev = match step {
        "start" => "welcome",
        "bank" | "hand" | "quicken" => "start",
        "done" => "look",
        _ if !path.is_empty() => path,
        _ => "start",
    };
    let go = |to: &str| on(&Intent::GateGo { step: to.into() });
    let back = format!("<button type=\"button\" class=\"btn big\" data-setup-go=\"{prev}\"{}>Back</button>", go(prev));
    let next = |to: &str, text: &str, enabled: bool| {
        format!(
            "<button type=\"button\" class=\"btn primary big\" data-setup-go=\"{to}\"{}{}>{text}</button>",
            go(to),
            if enabled { "" } else { " disabled" }
        )
    };
    let note_p = |dflt: &str| {
        format!("<p class=\"gate-note\" role=\"status\">{}</p>", if note.is_empty() { esc(dflt) } else { esc(note) })
    };
    let any = !s.book.accounts.is_empty();
    match step {
        "start" => format!(r#"<h1 id="gate-title">How do you want to start?</h1>
      <ul class="rep-list setup-choices" role="list">
        <li><button type="button" class="rep-pick" data-setup-quicken{quicken}>
          <b>Bring in my Quicken 2017 file</b>
          <span>{quicken_words}</span>
        </button></li>
        <li><button type="button" class="rep-pick" data-setup-go="bank"{bank}>
          <b>Bring in downloads from my bank</b>
          <span>Files saved from your bank’s website (.qfx, .ofx or .csv). Each one sets up its account.</span>
        </button></li>
        <li><button type="button" class="rep-pick" data-setup-go="hand"{hand}>
          <b>Type in my accounts</b>
          <span>Name each account and give its balance today. Bank files can come in later.</span></button></li>
      </ul>
      {note}
      <div class="gate-row">{back}</div>"#,
            quicken = on(&Intent::SetupQuicken), bank = go("bank"),
            quicken_words = if any { format!("Replaces the {} already here with the ones in your Quicken file.",
                if s.book.accounts.len() == 1 { "account".to_string() } else { format!("{} accounts", s.book.accounts.len()) }) }
                else { "Your accounts, transactions, categories and bills come in. Your Quicken file isn’t changed.".into() }, hand = go("hand"), note = note_p("")),
        "bank" => format!(r#"<h1 id="gate-title">Bring in your bank files</h1>
      <p>On your bank’s website: open the account, choose <b>Download</b> (some banks say <b>Export</b>), pick the dates, and save it as a <b>Quicken</b>
        file (.qfx) or a <b>spreadsheet</b> (.csv). Do this for each account, then bring the files in here one at a
        time.</p>
      {list}
      {note}
      <div class="gate-row"><button type="button" class="btn big{primary}" data-setup-file{file}>
        Choose file…</button></div>
      <div class="gate-row">{back}{next}</div>"#,
            list = account_list(s), note = note_p("Drag a file onto this window, or choose it."),
            primary = if any { "" } else { " primary" }, file = on(&Intent::Menu { id: MenuId::Import.id() }),
            next = next("look", "Continue", any)),
        "hand" => format!(r##"<h1 id="gate-title">Your accounts</h1>
      <p>Add each account you keep track of: checking, savings, credit cards, and loans if you like.</p>
      {list}
      {note}
      <div class="gate-row"><button type="button" class="btn big{primary}" data-setup-add{add}>
        <svg class="icon" aria-hidden="true"><use href="#i-plus"/></svg> Add an account…</button></div>
      <div class="gate-row">{back}{next}</div>"##,
            list = account_list(s), note = note_p(""), primary = if any { "" } else { " primary" },
            add = on(&Intent::SetupAdd), next = next("look", "Continue", any)),
        "quicken" => {
            let n: usize = s.book.accounts.iter().map(|a| a.txns.len()).sum();
            let k = s.book.accounts.len();
            let notes: String = s.ui.quicken_notes.iter().map(|x| format!("<li>{}</li>", esc(x))).collect();
            format!(r#"<h1 id="gate-title">Here’s what came in from Quicken</h1>
      <p>{k} account{ks}, {n} transaction{ns}, {c} categor{cs} and {b} bill{bs}. Before you stop using Quicken 2017,
        check that each balance here matches the one Quicken shows.</p>
      {list}
      {notes}
      {note}
      <div class="gate-row"><button type="button" class="btn big" data-setup-quicken{again}>Choose another file…</button></div>
      <div class="gate-row">{back}{next}</div>"#,
                ks = if k == 1 { "" } else { "s" }, ns = if n == 1 { "" } else { "s" },
                c = s.book.categories.len(), cs = if s.book.categories.len() == 1 { "y" } else { "ies" },
                b = s.book.reminders.len(), bs = if s.book.reminders.len() == 1 { "" } else { "s" },
                list = account_list(s), note = note_p(""), again = on(&Intent::SetupQuicken),
                notes = if notes.is_empty() { String::new() } else { format!("<ul class=\"setup-notes\">{notes}</ul>") },
                next = next("look", "Continue", k > 0))
        }
        "look" => format!(r#"<h1 id="gate-title">Choose how it looks</h1>
      <p>Both show the same things. You can change it later from the View menu.</p>
      <div class="setup-looks" role="radiogroup" aria-labelledby="gate-title">{looks}</div>
      <div class="gate-row">{back}{next}</div>"#,
            looks = LOOKS.iter().map(|(v, name, desc)| format!(
                "<button type=\"button\" class=\"rep-pick look-{v}\" role=\"radio\" aria-checked=\"{}\"\n          data-setup-look=\"{v}\"{}>\
                <span class=\"swatch\" aria-hidden=\"true\"></span><b>{name}</b><span>{desc}</span></button>",
                s.ui.look == *v, on(&Intent::SetupLook { look: v.to_string() }))).collect::<String>(),
            next = next("done", "Continue", true)),
        "done" => {
            let n: usize = s.book.accounts.iter().map(|a| a.txns.len()).sum();
            let k = s.book.accounts.len();
            format!(r#"<h1 id="gate-title">You’re set up</h1>
      <p>{k} account{ks}{txns}.</p>
      <p>To add more later, use <b>New Account…</b> or <b>Import Bank File…</b> in the File menu.</p>
      <p>One last step: a recovery key, so you can always get back into your accounts.</p>
      <div class="gate-row">{back}{next}</div>"#,
                ks = if k == 1 { "" } else { "s" },
                txns = if n > 0 { format!(", {n} transaction{}", if n == 1 { "" } else { "s" }) } else { String::new() },
                next = next("finish", "Continue", true))
        }
        _ => format!(r#"<h1 id="gate-title">Welcome to OpenQuickLedger</h1>
      <p>It keeps your bank and credit card accounts, your bills and your reports, laid out the way Quicken 2017
        did.</p>
      <p>Setting up takes a few minutes. Your Quicken file is never changed.</p>
      {}"#, next("start", "Get started", true)),
    }
}

/// The Preferences sheet.
pub fn settings(s: &Session) -> String {
    let sec = &s.book.security;
    let pw_buttons = if sec.pw_hash.is_some() {
        format!("<button class=\"btn\" data-pw-change{}>Change password…</button>\n      <button class=\"btn\" data-pw-off{}>Turn off password…</button>",
            on(&Intent::PasswordForm { kind: PwChange::Change }), on(&Intent::PasswordForm { kind: PwChange::Off }))
    } else if sec.key_hash.is_some() {
        format!(
            "<button class=\"btn primary\" data-pw-on{}>Turn on password…</button>",
            on(&Intent::PasswordForm { kind: PwChange::On })
        )
    } else {
        String::new()
    };
    let saved = sec.key_saved.as_deref();
    format!(
        r#"
    <header class="sheet-head"><div><h1>Preferences</h1><div class="sub">Password and recovery key</div></div></header>
    <div class="table-wrap settings">
      <section aria-labelledby="s-pw"><h2 id="s-pw">Password</h2>
        <p class="state">{pw_state}</p>
        {first}
        <div class="gate-row">{pw_buttons}</div></section>
      <section aria-labelledby="s-key"><h2 id="s-key">Recovery key</h2>
        <p class="state">Opens your accounts if you forget the password or move to a new Mac. {key_state}</p>
        <div class="gate-row"><button class="btn{primary}" data-key-new{new_key}>
          {key_btn}</button></div>
        <p class="form-note">{key_note}</p></section>
    </div>
    <footer class="toolbar" aria-label="Preferences">
      <span class="msg" id="msg" role="status" aria-live="polite"></span></footer>"#,
        pw_state = if sec.pw_hash.is_some() {
            "<b>On.</b> OpenQuickLedger asks for it each time it opens."
        } else {
            "<b>Off.</b> Anyone who can use this Mac can open OpenQuickLedger."
        },
        first = if sec.key_hash.is_some() || sec.pw_hash.is_some() {
            ""
        } else {
            "<p class=\"form-note\">Make a recovery key first, below. It opens your accounts if the\n          password is ever forgotten.</p>"
        },
        key_state = match saved {
            Some(d) => format!("You saved it on {}, {}.", day_name(d, d), &d[..4]),
            None => "<b>Not made yet.</b>".into(),
        },
        primary = if saved.is_some() { "" } else { " primary" },
        new_key = on(&Intent::NewKey),
        key_btn = if saved.is_some() { "Make a new recovery key…" } else { "Make a recovery key…" },
        key_note = if saved.is_some() {
            "Do this if the printed key is lost or someone else may have seen it."
        } else {
            "Print it or save it, and keep it with your important papers."
        }
    )
}
