//! `qmac-fixture <dir>`: writes the synthetic Quicken 2017 bundle (invented data) at `dir`.

fn main() {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: qmac-fixture <dir.quicken2017>");
        std::process::exit(2);
    };
    qmac_reader::fixture::bundle(std::path::Path::new(&dir)).unwrap_or_else(|e| {
        eprintln!("qmac-fixture: {e}");
        std::process::exit(1);
    });
}
