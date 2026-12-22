//! Monkey test: seeded random walks through the app as the page would drive it. Each step picks one of the controls
//! the current regions actually carry (data-intent, keys, typing, right-click, menus), fills the named fields with
//! awkward values, and answers file pickers, prints and key saves. After every step: no panic, the book still saves
//! and loads back, and no typed text reaches the page unescaped.
//!
//! With `OQL_TRACE=<dir>` each walk also writes `<dir>/<seed>.tsv`: per step the intent, a hash of the reply and a
//! hash of the book (with `OQL_TRACE_FULL` too, the reply and the book themselves). Two builds that write the same
//! traces behave the same on these walks.

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use serde_json::Value;

    use crate::controller::{Intent, KeyOutcome, Request, Session, SAMPLE_TODAY};
    use crate::model::Book;
    use crate::testkit::Mem;

    const VALUES: &[&str] = &[
        "",
        " ",
        "0",
        "5",
        "68.40",
        "-25",
        ".5",
        "1,234.56",
        "99,999,999,999.99",
        "100000000000",
        "9223372036854775807",
        "-9223372036854775808",
        "12.345",
        "abc",
        "12/10/2026",
        "12/9",
        "2026-12-10",
        "2/30/2026",
        "13/45/2026",
        "20",
        "1/1/1",
        "t",
        "+",
        "é",
        "２０２６１２０１",
        "😀",
        "Kroger",
        "Chevron",
        "Acme Savings",
        "Transfer: Acme Savings",
        "Transfer: Nowhere",
        "Groceries",
        "Auto: Fuel",
        "<b>HTML</b>",
        "<script>x</script>",
        "\"'&<>",
        "secret-password-1",
        "x",
        "true",
        "monthly",
        "once",
        "1",
        "2",
        "-1",
        "999",
    ];
    const TODAYS: &[&str] = &[SAMPLE_TODAY, "2027-01-01", "2026-02-28", "2024-02-29", "20", "", "2026-1é-1", "garbage"];
    const KEYS: &[&str] = &["t", "+", "-", "m", "h", "y", "r", "=", "x"];
    const HOSTILE: &[&str] = &["<b>HTML</b>", "<script>x</script>"];
    const QFX: &str = include_str!("../../../ui/checks/fixtures/acme-checking.qfx");
    const CSV: &str = include_str!("../../../ui/checks/fixtures/acme-visa.csv");

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
        fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
            &v[self.below(v.len())]
        }
    }

    fn unescape(s: &str) -> String {
        s.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
    }

    /// The values of every ` name="…"` attribute in the HTML.
    fn attrs(html: &str, name: &str) -> Vec<String> {
        let pat = format!(" {name}=\"");
        html.match_indices(&pat)
            .filter_map(|(at, _)| {
                let rest = &html[at + pat.len()..];
                rest.find('"').map(|end| unescape(&rest[..end]))
            })
            .collect()
    }

    /// The bar's items with no key, then those with one (the order the walks were first recorded in).
    fn menu_ids() -> Vec<String> {
        let items = || crate::menu::bar_items();
        items().filter(|i| i.1.is_none()).chain(items().filter(|i| i.1.is_some())).map(|i| i.0.id()).collect()
    }

    /// Every action a region shows, as the driver would send it.
    fn actions(html: &str) -> Vec<Value> {
        let mut out = vec![];
        {
            for a in ["data-intent", "data-dblintent", "data-input-intent", "data-change-intent", "data-cancel-intent"]
            {
                out.extend(attrs(html, a).iter().filter_map(|j| serde_json::from_str(j).ok()));
            }
            for j in attrs(html, "data-context") {
                if let Ok(on) = serde_json::from_str::<Value>(&j) {
                    out.push(serde_json::json!({ "ContextMenu": { "on": on } }));
                }
            }
            for a in ["data-keys", "data-idle-keys"] {
                for j in attrs(html, a) {
                    if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&j) {
                        out.extend(m.into_iter().map(|(_, v)| v));
                    }
                }
            }
        }
        out
    }

    fn file(r: &mut Rng) -> (String, String) {
        let date = *r.pick(&["<DTPOSTED>2026120é<X>", "<DTPOSTED>2<X>", "<DTPOSTED>"]);
        let amt = *r.pick(&["<TRNAMT>99999999999999999<X>", "<TRNAMT>1e5<X>", "<TRNAMT>"]);
        let mangled = QFX.replacen("<DTPOSTED>", date, 1).replacen("<TRNAMT>", amt, 1);
        let (name, text) = *r.pick(&[
            ("bank.qfx", QFX),
            ("visa.csv", CSV),
            ("odd.qfx", mangled.as_str()),
            ("empty.qfx", ""),
            ("junk.csv", "a,b\n\"unterminated,é\n"),
            ("photo.jpg", "\u{0}\u{1}binary"),
        ]);
        (name.into(), text.into())
    }

    /// One region of the page as the walk last saw it: the actions it offers and the fields it names.
    struct Region {
        actions: Vec<Value>,
        names: Vec<String>,
    }

    /// Walks `steps` random actions and returns the names of the intents it sent.
    /// `book` replaces the sample's book right after it boots.
    fn walk(seed: u64, sample: bool, book: Option<&str>, steps: usize) -> BTreeSet<String> {
        let mut r = Rng(seed);
        crate::security::KEY_SEED.set(Some(seed));
        let mut s = Session::new(Box::new(Mem(None)));
        let mut page = BTreeMap::new();
        let menus: Vec<Value> = menu_ids().iter().map(|id| serde_json::json!({ "Menu": { "id": id } })).collect();
        let mut sent = BTreeSet::new();
        let mut names: Vec<String> = vec![];
        let mut next = Some(serde_json::json!({ "Boot": { "sample": sample, "hash": "" } }));
        let mut log = vec![];
        let mut last_json = String::new();
        let mut trace = std::env::var_os("OQL_TRACE").map(|d| {
            std::fs::create_dir_all(&d).unwrap();
            std::io::BufWriter::new(
                std::fs::File::create(std::path::Path::new(&d).join(format!("{seed}.tsv"))).unwrap(),
            )
        });
        let hash = |s: &str| s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        for step in 0..steps {
            assert_eq!(
                s.book.bad_links(),
                Vec::<String>::new(),
                "seed {seed} step {step}: a transfer link joins the wrong sides after {:?}",
                log.last()
            );
            let intent = next.take().unwrap_or_else(|| {
                if r.below(12) == 0 && !names.is_empty() {
                    serde_json::json!({ "DateKey": { "key": r.pick(KEYS), "field": r.pick(&names) } })
                } else {
                    // A region first, then one of its actions, so a register's hundreds of rows don't drown the rest.
                    let groups: Vec<&Vec<Value>> = std::iter::once(&menus)
                        .chain(page.values().map(|g: &Region| &g.actions))
                        .filter(|a| !a.is_empty())
                        .collect();
                    let g = *r.pick(&groups);
                    r.pick(g).clone()
                }
            });
            let mut fields = BTreeMap::new();
            for n in &names {
                if r.below(3) == 0 {
                    fields.insert(n.clone(), r.pick(VALUES).to_string());
                }
            }
            let today = if r.below(20) == 0 { r.pick(TODAYS) } else { SAMPLE_TODAY };
            log.push(intent.to_string());
            sent.insert(match &intent {
                Value::Object(m) => m.keys().next().unwrap().clone(),
                v => v.as_str().unwrap_or("?").to_string(),
            });
            let Ok(intent) = serde_json::from_value::<Intent>(intent.clone()) else {
                panic!("seed {seed} step {step}: the page carries an intent the controller can't read: {intent}");
            };
            let req = Request { intent, fields, today: today.into(), ..Default::default() };
            let reply = catch_unwind(AssertUnwindSafe(|| s.dispatch(req))).unwrap_or_else(|_| {
                panic!(
                    "seed {seed} step {step} panicked; last actions:\n{}",
                    log[log.len().saturating_sub(8)..].join("\n")
                )
            });
            if step == 0 {
                if let Some(b) = book {
                    s.replace_book(b).unwrap();
                    next = Some(Value::from("Refresh"));
                }
            }
            for (id, html) in &reply.regions {
                for bad in HOSTILE {
                    assert!(!html.contains(bad), "seed {seed} step {step}: {bad} reached region {id} unescaped");
                }
                page.insert(id.clone(), Region { actions: actions(html), names: attrs(html, "name") });
            }
            names = page.values().flat_map(|g| g.names.iter().cloned()).collect();
            let json = s.book_json();
            if let Some(t) = trace.as_mut() {
                use std::io::Write;
                let r = serde_json::to_string(&reply).unwrap();
                let fixture = quicken_fixture().to_string_lossy().into_owned();
                let shown = log.last().unwrap().replace(&fixture, "<quicken file>");
                if std::env::var_os("OQL_TRACE_FULL").is_some() {
                    writeln!(t, "{step}\t{shown}\t{r}\t{json}").unwrap();
                } else {
                    writeln!(t, "{step}\t{shown}\t{:016x}\t{:016x}", hash(&r), hash(&json)).unwrap();
                }
            }
            if json != last_json {
                assert!(
                    Book::from_json(&json).is_ok(),
                    "seed {seed} step {step}: the book no longer loads back\n{}",
                    log[log.len().saturating_sub(8)..].join("\n")
                );
                last_json = json;
            }
            next = if next.is_some() {
                next
            } else if reply.pick_file {
                let (name, text) = file(&mut r);
                Some(serde_json::json!({ "FileChosen": { "name": name, "text": text, "more": false } }))
            } else if reply.pick_quicken {
                let path = match r.below(4) {
                    0 => None,
                    1 => Some("/nowhere/Home.quicken2017".to_string()),
                    _ => Some(quicken_fixture().to_string_lossy().into_owned()),
                };
                Some(serde_json::json!({ "QuickenChosen": { "path": path } }))
            } else if reply.save_key.is_some() {
                let outcome = r
                    .pick(&[
                        KeyOutcome::Cancelled,
                        KeyOutcome::Printed,
                        KeyOutcome::Saved { file: "key.txt".into(), folder: "Documents".into() },
                        KeyOutcome::Failed { error: "disk full".into() },
                    ])
                    .clone();
                Some(serde_json::json!({ "KeyKept": { "outcome": outcome } }))
            } else if let Some(items) = reply.menu.as_ref().filter(|m| !m.is_empty() && r.below(2) == 0) {
                let id = &r.pick(items).0;
                (!id.is_empty()).then(|| serde_json::json!({ "Menu": { "id": id } }))
            } else {
                reply.after.as_ref().map(|a| serde_json::to_value(a).unwrap())
            };
        }
        sent
    }

    /// The synthetic Quicken 2017 file, written once per test run.
    fn quicken_fixture() -> std::path::PathBuf {
        static PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        PATH.get_or_init(|| crate::testkit::quicken_file("monkey")).clone()
    }

    /// Runs `walk` for MONKEY_SCALE times `n` seeds (with --release for a long run), each on its own thread, and
    /// returns every kind of action sent.
    fn walks(n: u64, walk: impl Fn(u64) -> BTreeSet<String> + Sync) -> BTreeSet<String> {
        let n = n * std::env::var("MONKEY_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        let walk = &walk;
        std::thread::scope(|sc| {
            let all: Vec<_> = (1..=n).map(|seed| sc.spawn(move || walk(seed))).collect();
            all.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
        })
    }

    #[test]
    fn random_walks_from_the_sample_book() {
        let sent = walks(6, |seed| walk(seed * 7919, true, None, 150));
        assert!(sent.len() >= 33, "only {} kinds of action were tried: {sent:?}", sent.len());
    }

    #[test]
    fn random_walks_from_a_first_run() {
        let sent = walks(4, |seed| walk(seed * 104_729, false, None, 120));
        assert!(sent.len() >= 20, "only {} kinds of action were tried: {sent:?}", sent.len());
        assert!(sent.contains("QuickenChosen"), "a Quicken file was never brought in: {sent:?}");
    }

    #[test]
    fn random_walks_through_a_book_of_huge_amounts() {
        let mut b = crate::model::tests::sample();
        for (i, a) in b.accounts.iter_mut().enumerate() {
            a.opening = if i % 2 == 0 { i64::MAX } else { -i64::MAX };
            for (j, t) in a.txns.iter_mut().enumerate() {
                t.amt = if j % 3 == 0 { -i64::MAX } else { i64::MAX - j as i64 };
            }
        }
        for r in &mut b.reminders {
            r.amt = -i64::MAX;
        }
        let json = b.to_json();
        walks(3, |seed| walk(seed * 15_485_863, true, Some(&json), 120));
    }
}
