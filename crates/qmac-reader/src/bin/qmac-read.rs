//! `qmac-read <file> [--json]`: reads a Quicken 2017 file read-only and prints the check report, or the mapped data.

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("usage: qmac-read <file.quicken2017 or its data file> [--json]");
        std::process::exit(2);
    };
    match qmac_reader::read(Path::new(path)) {
        Ok((q, report)) if args.iter().any(|a| a == "--json") => {
            println!("{}", serde_json::to_string_pretty(&q).unwrap());
            std::process::exit(i32::from(!report.ok()));
        }
        Ok((_, report)) => {
            print!("{}", report.text());
            std::process::exit(i32::from(!report.ok()));
        }
        Err(e) => {
            eprintln!("qmac-read: {e:?}");
            std::process::exit(2);
        }
    }
}
