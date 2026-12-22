//! A synthetic Quicken 2017 store (ModelBundle 22 tables and column names, `docs/research/quicken-2017-model.md`)
//! with invented data, for tests, the walkthroughs and the e2e run until the real file is here. Entity numbers are
//! deliberately unlike any real file's, so nothing can depend on them. `qmac-fixture <dir>` writes it as a bundle.

use std::path::Path;

use rusqlite::{params, Connection};

/// Seconds since 2001-01-01 for 12:00 UTC on that day, as Quicken 2017 stores a date.
pub fn at(date: &str) -> f64 {
    let p: Vec<i64> = date.split('-').map(|x| x.parse().unwrap()).collect();
    let (y, m, d) = (p[0] - i64::from(p[1] <= 2), p[1], p[2]);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468 - 11_323;
    (days * 86_400 + 12 * 3600) as f64
}

const DDL: &str = "
CREATE TABLE Z_PRIMARYKEY (Z_ENT INTEGER PRIMARY KEY, Z_NAME VARCHAR, Z_SUPER INTEGER, Z_MAX INTEGER);
CREATE TABLE Z_METADATA (Z_VERSION INTEGER PRIMARY KEY, Z_UUID VARCHAR(255), Z_PLIST BLOB);
CREATE TABLE ZACCOUNTTYPE (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZIMPLICITSIGN INTEGER,
  ZPARENT INTEGER, ZQUICKENID INTEGER, ZCREATIONTIMESTAMP TIMESTAMP, ZGUID VARCHAR, ZNAME VARCHAR);
CREATE TABLE ZACCOUNT (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZACTIVE INTEGER, ZDELETIONCOUNT INTEGER,
  ZLASTCHECKNUM INTEGER, ZTYPE INTEGER, ZOPENINGBALANCEPLACEHOLDER INTEGER, ZQUICKENID INTEGER, ZUSEDINREPORTS INTEGER,
  ZCREATIONTIMESTAMP TIMESTAMP, ZCREDITLIMIT DECIMAL, ZGUID VARCHAR, ZNAME VARCHAR, ZNOTES VARCHAR,
  ZONLINEBANKINGACCOUNTNUMBER VARCHAR, ZCURRENCY VARCHAR, ZRECONCILEINFO BLOB, ZFILTERS BLOB);
CREATE TABLE ZTAG (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZDELETIONCOUNT INTEGER, ZQUICKENID INTEGER,
  ZBUDGETABLE INTEGER, ZTYPE INTEGER, ZRETIRED INTEGER, ZPARENTCATEGORY INTEGER, ZCUSTOM INTEGER,
  ZCREATIONTIMESTAMP TIMESTAMP, ZGUID VARCHAR, ZINTERNALNAME VARCHAR, ZNAME VARCHAR);
CREATE TABLE ZUSERPAYEE (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZDELETIONCOUNT INTEGER,
  ZQUICKENID INTEGER, ZGUID VARCHAR, ZNAME VARCHAR, ZCITY VARCHAR, ZPHONENUMBER VARCHAR);
CREATE TABLE ZTRANSACTION (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZDELETIONCOUNT INTEGER,
  ZEXCLUDEFROMREPORTS INTEGER, ZLOCKED INTEGER, ZMATCHED INTEGER, ZQUICKENID INTEGER, ZRECONCILESTATUS INTEGER,
  ZTYPE INTEGER, ZUSERSTATUSOVERRIDE INTEGER, ZACCOUNT INTEGER, ZOPENINGBALANCEACCOUNT INTEGER, ZSENDACCOUNT INTEGER,
  ZTARGETACCOUNT INTEGER, ZFLAG INTEGER, ZUSERPAYEE INTEGER, ZAUTOPOST INTEGER, ZSCRIPTEDENDCOUNT INTEGER,
  ZCREATIONTIMESTAMP TIMESTAMP, ZENTEREDDATE TIMESTAMP, ZPOSTEDDATE TIMESTAMP, ZSCRIPTEDENDDATE TIMESTAMP,
  ZAMOUNT DECIMAL, ZGUID VARCHAR, ZNOTE VARCHAR, ZREFERENCE VARCHAR, ZCHECKNUMBER VARCHAR, ZRECURRENCEEND BLOB);
CREATE TABLE ZCASHFLOWTRANSACTIONENTRY (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZDELETIONCOUNT INTEGER,
  ZQUICKENID INTEGER, ZSEQUENCENUMBER INTEGER, ZCATEGORYTAG INTEGER, ZPARENT INTEGER, Z50_PARENT INTEGER,
  ZAMOUNT DECIMAL, ZGUID VARCHAR, ZNOTE VARCHAR, ZTRANSFER VARCHAR);
CREATE TABLE ZSCHEDULEENTRY (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZDELETIONCOUNT INTEGER,
  ZQUICKENID INTEGER, ZTRANSACTION INTEGER, ZGUID VARCHAR, ZPATTERN VARCHAR);
CREATE TABLE ZDOCUMENTPROPERTY (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, ZINTVALUE INTEGER,
  ZDATEVALUE TIMESTAMP, ZNAME VARCHAR, ZSTRINGVALUE VARCHAR, ZBINARYVALUE BLOB);
CREATE TABLE Z_31USERTAGS (Z_31CASHFLOWTRANSACTIONENTRIES INTEGER, Z_77USERTAGS INTEGER);
";

const ENTITIES: [(i64, &str, i64); 14] = [
    (5, "Account", 0),
    (6, "AccountType", 0),
    (31, "CashFlowTransactionEntry", 0),
    (17, "DocumentProperty", 0),
    (73, "Tag", 0),
    (74, "AccountTag", 73),
    (75, "CashFlowTag", 73),
    (76, "CategoryTag", 75),
    (77, "UserTag", 75),
    (50, "Transaction", 0),
    (51, "CashFlowTransaction", 50),
    (52, "SmartCashFlowTransaction", 51),
    (53, "InvestmentTransaction", 50),
    (88, "UserPayee", 0),
];
const SCHEDULE_ENT: (i64, &str, i64) = (41, "ScheduleEntry", 0);

/// Writes the fixture store at `path` (a new file).
pub fn build(path: &Path) -> rusqlite::Result<()> {
    let db = Connection::open(path)?;
    db.execute_batch(DDL)?;
    for (e, n, s) in ENTITIES.iter().chain([&SCHEDULE_ENT]) {
        db.execute("INSERT INTO Z_PRIMARYKEY VALUES (?1, ?2, ?3, 0)", params![e, n, s])?;
    }
    db.execute("INSERT INTO Z_METADATA VALUES (1, 'FIXTURE', NULL)", [])?;
    for (pk, name) in [(1, "CHECKING"), (2, "SAVINGS"), (3, "CREDITCARD"), (4, "ASSET"), (5, "LIABILITY")] {
        db.execute(
            "INSERT INTO ZACCOUNTTYPE (Z_PK, Z_ENT, ZNAME, ZIMPLICITSIGN) VALUES (?1, 6, ?2, 1)",
            params![pk, name],
        )?;
    }
    // pk, name, type, active, opening placeholder, account number
    type AccountRow = (i64, &'static str, i64, i64, Option<i64>, &'static str);
    let accounts: [AccountRow; 6] = [
        (1, "Everyday Checking", 1, 1, Some(100), "000012344821"),
        (2, "Rainy Day Savings", 2, 1, None, ""),
        (3, "Rewards Visa", 3, 1, None, "4111"),
        (4, "House", 4, 1, Some(101), ""),
        (5, "Old Credit Union", 1, 0, None, ""),
        (6, "Car Loan", 5, 1, Some(102), ""),
    ];
    for (pk, name, ty, active, open, no) in accounts {
        db.execute(
            "INSERT INTO ZACCOUNT (Z_PK, Z_ENT, ZNAME, ZTYPE, ZACTIVE, ZOPENINGBALANCEPLACEHOLDER, ZQUICKENID, \
            ZONLINEBANKINGACCOUNTNUMBER, ZDELETIONCOUNT, ZGUID) VALUES (?1, 5, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)",
            params![pk, name, ty, active, open, 9000 + pk, (!no.is_empty()).then_some(no), format!("acct-{pk}")],
        )?;
    }
    db.execute("INSERT INTO ZACCOUNT (Z_PK, Z_ENT, ZNAME, ZTYPE, ZACTIVE, ZDELETIONCOUNT) VALUES (7, 5, 'Deleted One', 1, 1, 1)", [])?;
    // Categories: pk, name, parent.
    let cats: [(i64, &str, Option<i64>); 11] = [
        (1, "Groceries", None),
        (2, "Utilities", None),
        (3, "Electric", Some(2)),
        (4, "Water", Some(2)),
        (5, "Income", None),
        (6, "Pension", Some(5)),
        (7, "Mortgage Interest", None),
        (8, "Home Insurance", None),
        (9, "Property Tax", None),
        (10, "Dining", None),
        (11, "Loan Interest", None),
    ];
    for (pk, name, parent) in cats {
        db.execute("INSERT INTO ZTAG (Z_PK, Z_ENT, ZNAME, ZPARENTCATEGORY, ZDELETIONCOUNT, ZTYPE) VALUES (?1, 76, ?2, ?3, 0, ?4)",
            params![pk, name, parent, if name == "Income" || name == "Pension" { 2 } else { 1 }])?;
    }
    db.execute("INSERT INTO ZTAG (Z_PK, Z_ENT, ZNAME) VALUES (40, 77, 'Vacation')", [])?;
    for (pk, name) in [
        (1, "Kroger"),
        (2, "Pension Fund"),
        (3, "City Power & Light"),
        (4, "Mr. Cooper"),
        (5, "City Water"),
        (6, "Corner Café"),
        (7, "Shell"),
        (8, "Credit Union"),
    ] {
        db.execute("INSERT INTO ZUSERPAYEE (Z_PK, Z_ENT, ZNAME) VALUES (?1, 88, ?2)", params![pk, name])?;
    }

    let mut t = Txns { db: &db, entry: 0 };
    // Opening balances.
    t.add(100, 51, 1, "2026-01-01", V("2500.00"), None, 2, &[(None, "", V("2500.00"), None)])?;
    t.add(101, 51, 4, "2026-01-01", V("350000"), None, 0, &[(None, "", V("350000"), None)])?;
    t.add(102, 51, 6, "2026-01-01", V("-12000"), None, 0, &[(None, "", V("-12000"), None)])?;
    // Checking: amounts stored as REAL, as TEXT and as an inexact float.
    t.add(110, 51, 1, "2026-12-01", R(1915.22), Some(2), 2, &[(Some(6), "", R(1915.22), None)])?;
    t.add(111, 51, 1, "2026-12-04", V("-96.18"), Some(1), 1, &[(Some(1), "weekly shop", V("-96.18"), None)])?;
    t.add(112, 51, 1, "2026-12-03", R(-128.47), Some(3), 1, &[(Some(3), "", R(-128.47), None)])?;
    t.add(113, 51, 1, "2026-12-06", R(0.1 + 0.2 - 12.5), Some(6), 0, &[(Some(10), "", R(0.1 + 0.2 - 12.5), None)])?;
    t.add(
        114,
        51,
        1,
        "2026-12-09",
        R(-1612.88),
        Some(4),
        0,
        &[
            (Some(7), "interest", R(-1102.4), None),
            (Some(8), "escrow", R(-210.48), None),
            (Some(9), "", R(-300.0), None),
        ],
    )?;
    t.check(114, "1043")?;
    // Transfer to savings, linked by the entries' ZTRANSFER (each names the other side's entry).
    t.add(115, 51, 1, "2026-12-05", V("-500"), None, 1, &[(None, "", V("-500"), Some(2002))])?;
    t.add(116, 51, 2, "2026-12-05", V("500"), None, 1, &[(None, "", V("500"), Some(2001))])?;
    // Car payment: a split whose principal line is a transfer to the loan, the two entries naming each other.
    t.add(
        125,
        51,
        1,
        "2026-12-10",
        V("-400"),
        Some(8),
        0,
        &[(Some(11), "", V("-50"), None), (None, "principal", V("-350"), Some(2004))],
    )?;
    t.add(126, 51, 6, "2026-12-10", V("350"), Some(8), 0, &[(None, "", V("350"), Some(1999))])?;
    // Card payment, linked only by ZTARGETACCOUNT on both legs.
    t.add(117, 51, 1, "2026-12-08", R(-450.0), None, 0, &[(None, "", R(-450.0), None)])?;
    t.target(117, 3)?;
    t.add(118, 51, 3, "2026-12-08", R(450.0), None, 0, &[(None, "", R(450.0), None)])?;
    t.target(118, 1)?;
    // Card charges.
    t.add(119, 51, 3, "2026-12-02", R(-42.75), Some(6), 0, &[(Some(10), "", R(-42.75), None)])?;
    t.add(120, 51, 3, "2026-12-07", R(-61.2), Some(7), 0, &[])?;
    // Left out: a deleted one, a scaffold without an account, an investment row.
    t.add(121, 51, 1, "2026-12-07", R(-999.0), Some(1), 0, &[(Some(1), "", R(-999.0), None)])?;
    db.execute("UPDATE ZTRANSACTION SET ZDELETIONCOUNT = 1 WHERE Z_PK = 121", [])?;
    db.execute("INSERT INTO ZTRANSACTION (Z_PK, Z_ENT, ZAMOUNT) VALUES (122, 51, 0)", [])?;
    t.add(123, 53, 1, "2026-12-07", R(-10.0), None, 0, &[])?;
    // Closed account, with history.
    t.add(124, 51, 5, "2025-06-30", R(-25.0), Some(8), 2, &[])?;
    // Repeating bills.
    t.add(130, 52, 1, "2027-01-06", R(-68.4), Some(5), 0, &[(Some(4), "", R(-68.4), None)])?;
    t.add(131, 52, 1, "2026-12-15", R(-5.0), Some(6), 0, &[(Some(10), "", R(-5.0), None)])?;
    db.execute(
        "INSERT INTO ZSCHEDULEENTRY (Z_PK, Z_ENT, ZTRANSACTION, ZPATTERN) VALUES \
        (1, 41, 130, 'FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=6'), (2, 41, 131, 'FREQ=DAILY;INTERVAL=1')",
        [],
    )?;
    db.execute(
        "INSERT INTO ZDOCUMENTPROPERTY (Z_PK, Z_ENT, ZNAME, ZSTRINGVALUE) VALUES (1, 17, 'FileVersion', '22')",
        [],
    )?;
    Ok(())
}

/// Writes a `.quicken2017` bundle (a folder with the store as `data`) at `dir`.
pub fn bundle(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let data = dir.join("data");
    let _ = std::fs::remove_file(&data);
    build(&data).map_err(std::io::Error::other)
}

#[allow(non_snake_case)]
fn V(s: &str) -> rusqlite::types::Value {
    rusqlite::types::Value::Text(s.into())
}

#[allow(non_snake_case)]
fn R(f: f64) -> rusqlite::types::Value {
    rusqlite::types::Value::Real(f)
}

struct Txns<'a> {
    db: &'a Connection,
    entry: i64,
}

type Entry<'e> = (Option<i64>, &'e str, rusqlite::types::Value, Option<i64>);

impl Txns<'_> {
    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        pk: i64,
        ent: i64,
        acct: i64,
        date: &str,
        amt: rusqlite::types::Value,
        payee: Option<i64>,
        status: i64,
        entries: &[Entry],
    ) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO ZTRANSACTION (Z_PK, Z_ENT, ZACCOUNT, ZENTEREDDATE, ZAMOUNT, ZUSERPAYEE, \
            ZRECONCILESTATUS, ZDELETIONCOUNT, ZQUICKENID, ZGUID) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9)",
            params![pk, ent, acct, at(date), amt, payee, status, 5000 + pk, format!("txn-{pk}")],
        )?;
        for (seq, (cat, memo, amt, transfer)) in entries.iter().enumerate() {
            self.entry += 1;
            // Transfer entries are numbered so the two sides can name each other: 2001, 2002.
            let q = transfer.map_or(1000 + self.entry, |other| 4003 - other);
            self.db.execute("INSERT INTO ZCASHFLOWTRANSACTIONENTRY (Z_PK, Z_ENT, ZPARENT, Z50_PARENT, ZSEQUENCENUMBER, \
                ZCATEGORYTAG, ZNOTE, ZAMOUNT, ZTRANSFER, ZQUICKENID, ZDELETIONCOUNT) VALUES (?1, 31, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0)",
                params![self.entry, pk, ent, seq as i64, cat, (!memo.is_empty()).then_some(*memo), amt,
                    transfer.map(|x| x.to_string()), q])?;
        }
        Ok(())
    }

    fn check(&self, pk: i64, num: &str) -> rusqlite::Result<()> {
        self.db.execute("UPDATE ZTRANSACTION SET ZCHECKNUMBER = ?2 WHERE Z_PK = ?1", params![pk, num]).map(|_| ())
    }

    fn target(&self, pk: i64, acct: i64) -> rusqlite::Result<()> {
        self.db.execute("UPDATE ZTRANSACTION SET ZTARGETACCOUNT = ?2 WHERE Z_PK = ?1", params![pk, acct]).map(|_| ())
    }
}
