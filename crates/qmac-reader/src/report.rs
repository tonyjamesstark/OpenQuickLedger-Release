//! The validation report: the checks the mapping must pass, the balances to compare with Quicken's screen, and the
//! values whose meaning still has to be confirmed on a real file.

use serde::Serialize;

use crate::map::{Quicken, Seen, Status};

#[derive(Debug, Serialize)]
pub struct Balance {
    pub account: String,
    pub type_name: String,
    pub active: bool,
    pub txns: usize,
    pub balance: i64,
    pub cleared: i64,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub balances: Vec<Balance>,
    pub checks: Vec<Check>,
    pub seen: Seen,
}

fn money(c: i64) -> String {
    let s = format!("{:03}", c.unsigned_abs());
    let (w, f) = s.split_at(s.len() - 2);
    format!("{}{w}.{f}", if c < 0 { "-" } else { "" })
}

pub fn validate(q: &Quicken, seen: Seen) -> Report {
    let mut splits = vec![];
    for a in &q.accounts {
        for t in &a.txns {
            let sum: i128 = t.lines.iter().map(|l| i128::from(l.amt)).sum();
            if t.lines.len() > 1 && sum != i128::from(t.amt) {
                splits.push(format!(
                    "{}, {} {}: lines add up to {}, amount {}",
                    a.name,
                    t.date,
                    t.payee,
                    money(sum as i64),
                    money(t.amt)
                ));
            }
        }
    }
    let unpaired = seen.unpaired.iter().map(|(a, d, amt)| format!("{a}, {d}, {}", money(*amt))).collect();
    let sub_cent = seen.sub_cent.iter().map(|(w, raw)| format!("{w}: {raw}")).collect();
    let unreadable = seen.unreadable.iter().map(|(w, raw)| format!("{w}: {raw}")).collect();
    let checks = vec![
        Check { name: "Split lines add up to their transaction".into(), ok: splits.is_empty(), detail: splits },
        Check { name: "Every transfer has its other side".into(), ok: seen.unpaired.is_empty(), detail: unpaired },
        Check { name: "No amount smaller than a cent".into(), ok: seen.sub_cent.is_empty(), detail: sub_cent },
        Check { name: "Every amount is a number".into(), ok: seen.unreadable.is_empty(), detail: unreadable },
        Check {
            name: "Every repeating bill's rule is one the app follows".into(),
            ok: seen.rrules.is_empty(),
            detail: seen.rrules.clone(),
        },
    ];
    let balances = q
        .accounts
        .iter()
        .map(|a| {
            let total = |f: &dyn Fn(Status) -> bool| {
                a.txns.iter().filter(|t| f(t.status)).map(|t| i128::from(t.amt)).sum::<i128>() + i128::from(a.opening)
            };
            Balance {
                account: a.name.clone(),
                type_name: a.type_name.clone(),
                active: a.active,
                txns: a.txns.len(),
                balance: total(&|_| true) as i64,
                cleared: total(&|s| s != Status::Uncleared) as i64,
            }
        })
        .collect();
    Report { balances, checks, seen }
}

impl Report {
    pub fn ok(&self) -> bool {
        self.checks.iter().all(|c| c.ok)
    }

    pub fn text(&self) -> String {
        let mut o = String::from("Accounts (compare each balance with Quicken's register):\n");
        for b in &self.balances {
            o += &format!(
                "  {:<32} {:<12} {:>6} txns  balance {:>14}  cleared {:>14}{}\n",
                b.account,
                b.type_name,
                b.txns,
                money(b.balance),
                money(b.cleared),
                if b.active { "" } else { "  (not active)" }
            );
        }
        o += "\nChecks:\n";
        for c in &self.checks {
            o += &format!("  {} {}\n", if c.ok { "ok  " } else { "FAIL" }, c.name);
            for d in c.detail.iter().take(20) {
                o += &format!("         {d}\n");
            }
            if c.detail.len() > 20 {
                o += &format!("         …and {} more\n", c.detail.len() - 20);
            }
        }
        let s = &self.seen;
        o += "\nTo confirm on the real file (meanings assumed until then):\n";
        o += &format!(
            "  reconcile status/override -> count: {:?} (assumed 0 not cleared, 1 cleared, 2 reconciled)\n",
            s.statuses
        );
        o += &format!("  account types: {:?}\n", s.types);
        o += &format!("  time of day of dates (UTC): {:?}\n", s.times);
        o += &format!("  posted date differs from entered: {} (posted used)\n", s.posted_differs);
        o += &format!("  accounts with reconcile info (not read yet): {}\n", s.reconcile_info);
        o += &format!(
            "  left out: {} deleted, {} without an account, {} investment\n",
            s.deleted, s.no_account, s.investment
        );
        o
    }
}
