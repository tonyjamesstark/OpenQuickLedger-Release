use super::*;

use crate::forms::PwChange;
use crate::testkit::{go, sample, with, Mem};

#[test]
fn boot_sends_every_region_then_only_changes() {
    let mut s = sample();
    let r = go(&mut s, Intent::Refresh);
    assert!(r.regions.is_empty(), "{:?}", r.regions.iter().map(|x| &x.0).collect::<Vec<_>>());
    let r = go(&mut s, Intent::OpenAccount { id: "visa".into() });
    assert!(r.regions.iter().any(|(id, _)| id == "sheet"));
}

/// A store that locks like crates/store: the password, the recovery key, and whether this Mac has the key.
#[derive(Default)]
pub struct VaultState {
    pub book: Option<String>,
    pub pw: Option<String>,
    pub rec: Option<String>,
    pub on_this_mac: bool,
    /// Every change to the keys fails with this, as a full disk or a denied Keychain would.
    pub fail: Option<String>,
    /// Opening fails with this.
    pub broken: Option<String>,
    /// Saving fails with this.
    pub full: Option<String>,
}

pub struct Vault(pub std::sync::Arc<std::sync::Mutex<VaultState>>);

impl Store for Vault {
    fn open(&mut self) -> Result<Opened, String> {
        let v = self.0.lock().unwrap();
        if let Some(e) = &v.broken {
            return Err(e.clone());
        }
        Ok(match (&v.book, v.on_this_mac, &v.pw, &v.rec) {
            (None, ..) => Opened::Fresh,
            (Some(b), true, ..) => Opened::Book(b.clone()),
            (_, false, Some(_), _) => Opened::Locked(Lock::Password),
            (_, false, None, Some(_)) => Opened::Locked(Lock::NoKey),
            _ => return Err("no key".into()),
        })
    }
    fn save(&mut self, json: &str) -> Result<(), String> {
        if let Some(e) = self.0.lock().unwrap().full.clone() {
            return Err(e);
        }
        self.0.lock().unwrap().book = Some(json.into());
        Ok(())
    }
    fn unlock(&mut self, secret: Secret) -> Result<String, Refused> {
        let v = self.0.lock().unwrap();
        if let Some(e) = &v.broken {
            return Err(Refused::Failed(e.clone()));
        }
        let ok = match secret {
            Secret::Password(p) => v.pw.as_deref() == Some(p),
            Secret::Recovery(k) if v.rec.is_none() => return Err(Refused::NoRecoveryKey).map(|()| k.into()),
            Secret::Recovery(k) => v.rec.as_deref() == Some(k),
        };
        if ok {
            Ok(v.book.clone().unwrap())
        } else {
            Err(Refused::Wrong)
        }
    }
    fn set_recovery(&mut self, key: &str) -> Result<(), String> {
        if let Some(e) = self.0.lock().unwrap().fail.clone() {
            return Err(e);
        }
        self.0.lock().unwrap().rec = Some(key.into());
        Ok(())
    }
    fn set_password(&mut self, pw: Option<&str>) -> Result<(), String> {
        if let Some(e) = self.0.lock().unwrap().fail.clone() {
            return Err(e);
        }
        let mut v = self.0.lock().unwrap();
        v.pw = pw.map(Into::into);
        v.on_this_mac = pw.is_none();
        Ok(())
    }
    fn remember(&mut self) -> Result<(), String> {
        if let Some(e) = self.0.lock().unwrap().fail.clone() {
            return Err(e);
        }
        self.0.lock().unwrap().on_this_mac = true;
        Ok(())
    }
}

/// A finished book with a recovery key, `pw` as its password (or none), kept in a Vault.
fn vault(pw: Option<&str>) -> (std::sync::Arc<std::sync::Mutex<VaultState>>, Session) {
    let mut b = Book::from_json(SAMPLE_BOOK).unwrap();
    b.setup = None;
    b.security.key_hash = Some(crate::security::sha256(&crate::security::norm_key(crate::security::SAMPLE_KEY)));
    b.security.pw_hash = pw.map(crate::security::sha256);
    let st = std::sync::Arc::new(std::sync::Mutex::new(VaultState {
        book: Some(b.to_json()),
        pw: pw.map(Into::into),
        rec: Some(crate::security::norm_key(crate::security::SAMPLE_KEY)),
        on_this_mac: pw.is_none(),
        fail: None,
        broken: None,
        full: None,
    }));
    let mut s = Session::new(Box::new(Vault(st.clone())));
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    (st, s)
}

fn gate_title(s: &mut Session) -> String {
    let html = crate::gate::render(s);
    html.split("<h1 id=\"gate-title\">").nth(1).and_then(|x| x.split('<').next()).unwrap_or("").to_string()
}

#[test]
fn setup_finishes_only_once_the_recovery_key_is_kept_and_the_store_holds_it() {
    let (st, mut s) = vault(None);
    st.lock().unwrap().rec = None;
    s.book.setup = Some("done".into());
    s.book.security.key_hash = None;
    crate::gate::at_boot(&mut s, "");
    go(&mut s, Intent::GateGo { step: "finish".into() });
    assert_eq!(gate_title(&mut s), "Save your recovery key");
    go(&mut s, Intent::GateSubmit);
    assert!(s.book.setup.is_some() && st.lock().unwrap().rec.is_none(), "Continue waits until it is printed or saved");
    go(&mut s, Intent::KeyKept { outcome: crate::controller::KeyOutcome::Printed });
    go(&mut s, Intent::GateSubmit);
    let Some(rec) = st.lock().unwrap().rec.clone() else { panic!("the store has no recovery key") };
    assert!(s.ui.gate.is_none() && s.book.setup.is_none());
    assert_eq!(s.book.security.key_hash, Some(crate::security::sha256(&rec)));
}

#[test]
fn a_locked_book_opens_only_with_its_password_and_saves_nothing_until_then() {
    let (st, mut s) = vault(Some("maple street"));
    assert_eq!(s.locked, Some(Lock::Password));
    assert!(s.book.accounts.is_empty(), "nothing of the book is in memory while locked");
    let before = st.lock().unwrap().book.clone();
    with(&mut s, Intent::GateSubmit, &[("gate.pw", "oak street")]);
    assert!(crate::gate::render(&s).contains("That isn’t the password"));
    assert_eq!(st.lock().unwrap().book, before, "nothing saved over the locked book");
    with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
    assert!(s.ui.gate.is_none() && s.locked.is_none() && !s.book.accounts.is_empty());
}

#[test]
fn forgot_password_the_recovery_key_opens_it_and_a_new_password_locks_it() {
    let (st, mut s) = vault(Some("maple street"));
    go(&mut s, Intent::Forgot);
    with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCB")]);
    assert!(crate::gate::render(&s).contains("That isn’t the recovery key"));
    with(&mut s, Intent::GateSubmit, &[("gate.key", "k7qm 4trx 9w2h pz3n 6ydf 8bca")]);
    assert_eq!(gate_title(&mut s), "Choose a new password");
    with(&mut s, Intent::GateSubmit, &[("gate.pw1", "elm road north"), ("gate.pw2", "elm road north")]);
    assert!(s.ui.gate.is_none());
    let v = st.lock().unwrap();
    assert_eq!((v.pw.as_deref(), v.on_this_mac), (Some("elm road north"), false));
}

#[test]
fn on_a_new_mac_the_recovery_key_opens_it_and_keeps_the_key_there() {
    let (st, mut s) = vault(None);
    assert!(s.ui.gate.is_none(), "the key is on this Mac: no gate");
    st.lock().unwrap().on_this_mac = false;
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    assert_eq!(s.locked, Some(Lock::NoKey));
    with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM4TRX9W2HPZ3N6YDF8BCA")]);
    assert!(s.ui.gate.is_none() && !s.book.accounts.is_empty());
    assert!(st.lock().unwrap().on_this_mac);
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    assert!(s.ui.gate.is_none(), "next time it opens without asking");
}

#[test]
fn preferences_turn_the_password_on_and_off_in_the_store() {
    let (st, mut s) = vault(None);
    go(&mut s, Intent::PasswordForm { kind: PwChange::On });
    with(&mut s, Intent::FormSubmit, &[("form.pw1", "maple street"), ("form.pw2", "maple street")]);
    let pw = |st: &std::sync::Arc<std::sync::Mutex<VaultState>>| {
        let v = st.lock().unwrap();
        (v.pw.clone(), v.on_this_mac)
    };
    assert_eq!(pw(&st), (Some("maple street".into()), false));
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    assert_eq!(s.locked, Some(Lock::Password));
    with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
    go(&mut s, Intent::PasswordForm { kind: PwChange::Change });
    with(
        &mut s,
        Intent::FormSubmit,
        &[("form.cur", "maple street"), ("form.pw1", "oak lane 22"), ("form.pw2", "oak lane 22")],
    );
    assert_eq!(pw(&st), (Some("oak lane 22".into()), false));
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
    assert_eq!(s.locked, Some(Lock::Password), "the old password no longer opens it");
    with(&mut s, Intent::GateSubmit, &[("gate.pw", "oak lane 22")]);
    assert_eq!(s.locked, None);
    go(&mut s, Intent::PasswordForm { kind: PwChange::Off });
    with(&mut s, Intent::FormSubmit, &[("form.cur", "oak lane 22")]);
    assert_eq!(pw(&st), (None, true));
}

#[test]
fn sample_mode_never_changes_the_stores_keys() {
    let st = std::sync::Arc::new(std::sync::Mutex::new(VaultState::default()));
    let mut s = Session::new(Box::new(Vault(st.clone())));
    go(&mut s, Intent::Boot { sample: true, hash: String::new() });
    go(&mut s, Intent::PasswordForm { kind: PwChange::On });
    with(&mut s, Intent::FormSubmit, &[("form.pw1", "maple street"), ("form.pw2", "maple street")]);
    assert!(s.book.security.pw_hash.is_some());
    let v = st.lock().unwrap();
    assert!(v.pw.is_none() && v.book.is_none());
}

#[test]
fn a_damaged_book_blocks_saving() {
    let damaged = r#"{"seq":1,"accounts":5}"#;
    let st = std::sync::Arc::new(std::sync::Mutex::new(VaultState {
        book: Some(damaged.into()),
        pw: None,
        rec: None,
        on_this_mac: true,
        fail: None,
        broken: None,
        full: None,
    }));
    let mut s = Session::new(Box::new(Vault(st.clone())));
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    assert!(s.save_blocked.as_deref().unwrap().contains("damaged"));
    go(&mut s, Intent::Menu { id: "new-account".into() });
    with(&mut s, Intent::FormSubmit, &[("form.name", "Wallet"), ("form.type", "cash"), ("form.bal", "20")]);
    assert!(s.book.accounts.iter().any(|a| a.name == "Wallet"), "the change is made in the window");
    assert_eq!(st.lock().unwrap().book.as_deref(), Some(damaged), "and nothing is saved over the damaged book");
}

fn fail(st: &std::sync::Arc<std::sync::Mutex<VaultState>>) {
    st.lock().unwrap().fail = Some("the disk is full".into());
}

#[test]
fn when_the_store_cant_open_the_book_it_says_so_and_keeps_asking() {
    let (st, mut s) = vault(Some("maple street"));
    st.lock().unwrap().broken = Some("the disk is full".into());
    with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
    assert!(crate::gate::render(&s)
        .contains("Couldn’t open your accounts (the disk is full). Quit OpenQuickLedger and open it again."));
    assert_eq!(s.locked, Some(Lock::Password));
}

#[test]
fn a_book_without_a_recovery_key_says_only_the_password_opens_it() {
    let (st, mut s) = vault(Some("maple street"));
    st.lock().unwrap().rec = None;
    go(&mut s, Intent::Forgot);
    with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA")]);
    assert!(crate::gate::render(&s).contains("No recovery key was made for these accounts"));
    assert_eq!(s.locked, Some(Lock::Password));

    let (_, mut s) = vault(None);
    s.book.security.key_hash = None;
    s.book.security.pw_hash = Some(crate::security::sha256("maple street"));
    crate::gate::at_boot(&mut s, "");
    go(&mut s, Intent::Forgot);
    with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA")]);
    assert!(crate::gate::render(&s).contains("No recovery key was made for these accounts"));
}

#[test]
fn a_new_password_the_store_cant_keep_is_not_set() {
    let (st, mut s) = vault(Some("maple street"));
    go(&mut s, Intent::Forgot);
    with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA")]);
    fail(&st);
    with(&mut s, Intent::GateSubmit, &[("gate.pw1", "elm road north"), ("gate.pw2", "elm road north")]);
    assert!(crate::gate::render(&s).contains("Couldn’t set the new password (the disk is full)."));
    assert_eq!(st.lock().unwrap().pw.as_deref(), Some("maple street"));
    assert_eq!(gate_title(&mut s), "Choose a new password");
}

#[test]
fn on_a_new_mac_a_key_that_cant_be_kept_still_opens_the_book_and_says_so() {
    let (st, mut s) = vault(None);
    st.lock().unwrap().on_this_mac = false;
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    fail(&st);
    with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM4TRX9W2HPZ3N6YDF8BCA")]);
    assert!(s.ui.gate.is_none() && !s.book.accounts.is_empty());
    assert!(s.ui.msg.as_ref().unwrap().text.contains("the key couldn’t be saved on this Mac (the disk is full)"));
    assert!(!st.lock().unwrap().on_this_mac);
}

#[test]
fn a_new_recovery_key_the_store_cant_keep_is_not_used() {
    let (st, mut s) = vault(None);
    s.book.security.key_hash = None;
    s.book.security.key_saved = None;
    let html = crate::testkit::text(&crate::gate::settings(&s));
    assert!(html.contains("Not made yet.") && html.contains("Make a recovery key first, below."), "{html}");
    go(&mut s, Intent::NewKey);
    go(&mut s, Intent::KeyKept { outcome: KeyOutcome::Failed { error: "no room".into() } });
    assert!(crate::gate::render(&s).contains("Couldn’t save the file (no room). Print the key instead, or try again."));
    go(&mut s, Intent::KeyKept { outcome: KeyOutcome::Printed });
    fail(&st);
    go(&mut s, Intent::GateSubmit);
    assert!(
        crate::gate::render(&s).contains("Couldn’t keep the new key (the disk is full). Choose Continue to try again.")
    );
    assert!(s.book.security.key_hash.is_none());
    st.lock().unwrap().fail = None;
    go(&mut s, Intent::GateSubmit);
    assert_eq!(
        s.ui.msg.as_ref().unwrap().text,
        "Your recovery key is made. A password can be turned on now, if you want one."
    );
    assert!(crate::gate::settings(&s).contains("Make a new recovery key…"));
}

#[test]
fn saved_accounts_that_cant_be_read_are_never_saved_over() {
    let (st, mut s) = vault(None);
    let before = st.lock().unwrap().book.clone();
    st.lock().unwrap().broken = Some("permission denied".into());
    go(&mut s, Intent::Boot { sample: false, hash: String::new() });
    assert_eq!(s.save_blocked.as_deref(),
            Some("OpenQuickLedger couldn’t read your saved accounts (permission denied). Nothing will be saved until it is fixed."));
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    st.lock().unwrap().broken = None;
    go(&mut s, Intent::PasswordForm { kind: PwChange::On });
    assert_eq!(st.lock().unwrap().book, before);
}

#[test]
fn a_save_that_fails_says_so_and_keeps_the_change_on_screen() {
    let (st, mut s) = vault(None);
    st.lock().unwrap().full = Some("the disk is full".into());
    go(&mut s, Intent::OpenAccount { id: "chk".into() });
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::SaveEdit, &[("edit.payee", "Bakery"), ("edit.out", "4.50")]);
    assert_eq!(
        s.ui.msg.as_ref().unwrap().text,
        "Couldn’t save your changes: the disk is full. They are still on screen; try again, or quit and reopen."
    );
    assert!(s.cur().unwrap().txns.iter().any(|t| t.payee == "Bakery"));
    st.lock().unwrap().full = None;
    go(&mut s, Intent::Refresh);
    assert!(st.lock().unwrap().book.as_deref().unwrap().contains("Bakery"), "saved once the disk has room");
}

#[test]
fn undo_keeps_the_last_fifty_steps() {
    let mut s = sample();
    for i in 0..55 {
        s.push_undo(&format!("step {i}"));
    }
    assert_eq!(s.undo.len(), 50);
    assert_eq!(s.undo[0].label, "step 5");
    assert_eq!(s.undo_label(), Some("step 54"));
}

#[test]
fn a_password_the_store_cant_change_stays_as_it_was() {
    let (st, mut s) = vault(None);
    go(&mut s, Intent::PasswordForm { kind: PwChange::On });
    fail(&st);
    let r = with(&mut s, Intent::FormSubmit, &[("form.pw1", "maple street"), ("form.pw2", "maple street")]);
    assert_eq!(
        s.ui.form.as_ref().unwrap().err,
        "Couldn’t change the password (the disk is full). Choose Save to try again."
    );
    assert_eq!(r.invalid.as_deref(), Some("form.pw1"));
    assert!(s.book.security.pw_hash.is_none() && st.lock().unwrap().pw.is_none());
}

#[test]
fn a_bills_link_opens_on_bills() {
    let mut s = Session::new(Box::new(Mem(None)));
    go(&mut s, Intent::Boot { sample: true, hash: "#bills".into() });
    assert_eq!(s.ui.view, View::Bills);
}

#[test]
fn a_new_action_clears_what_could_be_redone() {
    let mut s = sample();
    let id = s.cur().unwrap().txns[0].id;
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::Delete);
    go(&mut s, Intent::Undo);
    assert!(s.can_step(false));
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::Duplicate);
    assert!(!s.can_step(false), "redo went with the new action");
}

#[test]
fn undo_closes_a_transaction_being_edited() {
    let mut s = sample();
    let id = s.cur().unwrap().txns[0].id;
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::Delete);
    go(&mut s, Intent::Edit { id: None });
    assert!(s.ui.edit.is_some());
    go(&mut s, Intent::Undo);
    assert!(s.ui.edit.is_none());
    assert!(s.cur().unwrap().txn(id).is_some());
}
