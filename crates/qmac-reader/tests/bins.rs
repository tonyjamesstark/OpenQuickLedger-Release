use std::path::PathBuf;
use std::process::{Command, Output};

fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("qmac-bin-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fixture_tool(args: &[&std::path::Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_qmac-fixture")).args(args).output().unwrap()
}

fn read_tool(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_qmac-read")).args(args).output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn qmac_fixture_without_a_folder_prints_the_usage() {
    let o = fixture_tool(&[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("usage: qmac-fixture <dir.quicken2017>"));
}

#[test]
fn qmac_fixture_writes_a_bundle_that_can_be_read() {
    let b = scratch("fixture").join("Home.quicken2017");
    let o = fixture_tool(&[&b]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(b.join("data").is_file());
    assert!(qmac_reader::read(&b).is_ok());
}

#[test]
fn qmac_fixture_says_so_when_it_cannot_write_there() {
    let d = scratch("fixture-blocked");
    std::fs::write(d.join("file"), "x").unwrap();
    let o = fixture_tool(&[&d.join("file").join("Home.quicken2017")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o.stderr).starts_with("qmac-fixture: "), "{}", text(&o.stderr));
}

#[test]
fn qmac_read_without_a_file_prints_the_usage_even_with_only_a_flag() {
    for args in [vec![], vec![std::ffi::OsStr::new("--json")]] {
        let o = read_tool(&args);
        assert_eq!(o.status.code(), Some(2));
        assert!(text(&o.stderr).contains("usage: qmac-read <file.quicken2017 or its data file> [--json]"));
        assert!(o.stdout.is_empty());
    }
}

#[test]
fn qmac_read_of_a_missing_file_fails_without_output() {
    let d = scratch("missing");
    let o = read_tool(&[d.join("nothing").as_os_str()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("qmac-read: Missing"), "{}", text(&o.stderr));
    assert!(o.stdout.is_empty());
}

#[test]
fn qmac_read_prints_the_check_report_and_fails_while_a_check_fails() {
    let b = scratch("report").join("Home.quicken2017");
    qmac_reader::fixture::bundle(&b).unwrap();
    let o = read_tool(&[b.as_os_str()]);
    let out = text(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "the fixture's daily rule is one the app doesn't follow");
    assert!(out.starts_with("Accounts (compare each balance with Quicken's register):"));
    assert!(out.contains("Everyday Checking") && out.contains("1215.49"), "{out}");
    assert!(out.contains("FAIL Every repeating bill's rule is one the app follows"));
    assert!(out.contains("FREQ=DAILY"));
}

#[test]
fn qmac_read_succeeds_when_every_check_passes() {
    let b = scratch("passes").join("Home.quicken2017");
    qmac_reader::fixture::bundle(&b).unwrap();
    rusqlite::Connection::open(b.join("data"))
        .unwrap()
        .execute_batch("UPDATE ZSCHEDULEENTRY SET ZPATTERN = 'FREQ=WEEKLY' WHERE Z_PK = 2")
        .unwrap();
    let o = read_tool(&[b.as_os_str()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stdout));
    assert!(!text(&o.stdout).contains("FAIL"));
}

#[test]
fn qmac_read_json_prints_the_mapped_data_and_leaves_the_file_alone() {
    let b = scratch("json").join("Home.quicken2017");
    qmac_reader::fixture::bundle(&b).unwrap();
    let before = std::fs::read(b.join("data")).unwrap();
    let o = read_tool(&[std::ffi::OsStr::new("--json"), b.as_os_str()]);
    assert_eq!(o.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let names: Vec<&str> = v["accounts"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Rainy Day Savings") && !names.contains(&"Deleted One"));
    assert_eq!(v["schedules"][0]["repeat"], "monthly");
    assert_eq!(std::fs::read(b.join("data")).unwrap(), before);
}
