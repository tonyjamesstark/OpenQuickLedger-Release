//! Save and open times for a big book: the encrypted store against the old plain book.json write.
//! cargo run --release -p oql_store --example bench -- [transactions]

use std::time::{Duration, Instant};

use oql_core::{Opened, Store};
use oql_store::keychain::MemKeychain;
use oql_store::SqlStore;

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(20_000);
    let mut book = oql_core::model::Book::from_json(include_str!("../../core/fixtures/sample-book.json")).unwrap();
    let proto = book.accounts[0].txns[0].clone();
    for i in 0..n {
        let mut t = proto.clone();
        t.id = 1_000_000 + i as i64;
        t.payee = format!("Payee number {}", i % 400);
        t.memo = "a memo of ordinary length".into();
        t.date = format!("{}-{:02}-{:02}", 2016 + i % 10, 1 + i % 12, 1 + i % 28);
        let a = i % book.accounts.len();
        book.accounts[a].txns.push(t);
    }
    let json = book.to_json();
    let dir = std::env::temp_dir().join(format!("oql-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    println!("{n} transactions, {:.1} MB of JSON", json.len() as f64 / 1e6);

    let runs = 21;
    let plain: Vec<Duration> = (0..runs)
        .map(|i| {
            let j = format!("{json}{}", " ".repeat(i));
            let t = Instant::now();
            let path = dir.join("book.json");
            let tmp = dir.join("book.json.tmp");
            std::fs::write(&tmp, &j).unwrap();
            std::fs::File::open(&tmp).unwrap().sync_all().unwrap();
            if path.exists() {
                std::fs::copy(&path, dir.join("book.json.bak")).unwrap();
            }
            std::fs::rename(&tmp, &path).unwrap();
            t.elapsed()
        })
        .collect();

    let kc = MemKeychain::default();
    let mut s = SqlStore::new(&dir, Box::new(kc.clone()));
    s.open().unwrap();
    let enc: Vec<Duration> = (0..runs)
        .map(|i| {
            let j = format!("{json}{}", " ".repeat(i));
            let t = Instant::now();
            s.save(&j).unwrap();
            t.elapsed()
        })
        .collect();
    drop(s);
    let open: Vec<Duration> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            let mut s = SqlStore::new(&dir, Box::new(kc.clone()));
            assert!(matches!(s.open().unwrap(), Opened::Book(_)));
            t.elapsed()
        })
        .collect();
    let wrap: Vec<Duration> = (0..5)
        .map(|_| {
            let t = Instant::now();
            oql_store::wrap::wrap("maple street", &[7; 32]);
            t.elapsed()
        })
        .collect();
    println!("save, plain book.json (write, fsync, .bak, rename): median {:?}", median(plain));
    println!("save, encrypted store:                             median {:?}", median(enc));
    println!("open, encrypted store (read + decrypt):            median {:?}", median(open));
    println!("password or recovery key check (Argon2id 64 MiB):  median {:?}", median(wrap));
    let _ = std::fs::remove_dir_all(&dir);
}
