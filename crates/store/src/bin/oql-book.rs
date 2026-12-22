//! `oql-book <data folder> [--recovery KEY | --password PW]`: prints the saved book as JSON, opened the way the app
//! opens it (the Keychain key, or the secret given), so like the app it makes today's backup if there is none. For checks
//! and for helping by hand.

use oql_core::{Opened, Secret, Store};
use oql_store::{keychain, SqlStore};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(dir) = args.first() else {
        eprintln!("usage: oql-book <data folder> [--recovery KEY | --password PW]");
        std::process::exit(2);
    };
    let dir = std::path::Path::new(dir);
    if !dir.join("book.db").exists() {
        eprintln!("oql-book: no book.db in {}", dir.display());
        std::process::exit(1);
    }
    let mut s = SqlStore::new(dir, keychain::platform(dir));
    let secret = args.get(2).map(String::as_str);
    let r = match (args.get(1).map(String::as_str), secret) {
        (Some("--recovery"), Some(k)) => {
            s.unlock(Secret::Recovery(&oql_core::security::norm_key(k))).map_err(|e| format!("{e:?}"))
        }
        (Some("--password"), Some(p)) => s.unlock(Secret::Password(p)).map_err(|e| format!("{e:?}")),
        _ => match s.open() {
            Ok(Opened::Book(j)) => Ok(j),
            Ok(Opened::Fresh) => Err("nothing saved yet".into()),
            Ok(Opened::Locked(l)) => Err(format!("locked ({l:?})")),
            Err(e) => Err(e),
        },
    };
    match r {
        Ok(j) => println!("{j}"),
        Err(e) => {
            eprintln!("oql-book: {e}");
            std::process::exit(1);
        }
    }
}
