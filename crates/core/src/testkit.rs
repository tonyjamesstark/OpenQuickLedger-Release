//! Test support shared across modules.

use std::path::PathBuf;
use std::sync::OnceLock;

use crate::controller::{Intent, Opened, Refused, Reply, Request, Secret, Session, Store, SAMPLE_TODAY};

/// A store that keeps the book in memory and never locks it.
pub struct Mem(pub Option<String>);
impl Store for Mem {
    fn open(&mut self) -> Result<Opened, String> {
        Ok(self.0.clone().map_or(Opened::Fresh, Opened::Book))
    }
    fn save(&mut self, json: &str) -> Result<(), String> {
        self.0 = Some(json.into());
        Ok(())
    }
    fn unlock(&mut self, _: Secret) -> Result<String, Refused> {
        Err(Refused::Failed("nothing is locked".into()))
    }
    fn set_recovery(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn set_password(&mut self, _: Option<&str>) -> Result<(), String> {
        Ok(())
    }
    fn remember(&mut self) -> Result<(), String> {
        Ok(())
    }
}

pub fn go(s: &mut Session, intent: Intent) -> Reply {
    s.dispatch(Request { intent, today: SAMPLE_TODAY.into(), ..Default::default() })
}

pub fn with(s: &mut Session, intent: Intent, fields: &[(&str, &str)]) -> Reply {
    let fields = fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    s.dispatch(Request { intent, fields, today: SAMPLE_TODAY.into(), ..Default::default() })
}

pub fn sample() -> Session {
    let mut s = Session::new(Box::new(Mem(None)));
    go(&mut s, Intent::Boot { sample: true, hash: String::new() });
    s
}

/// This run's scratch folder, under the build's target folder (so CARGO_TARGET_DIR is followed). Folders left by
/// runs more than an hour old are removed.
fn scratch() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let exe = std::env::current_exe().unwrap();
        let root = exe.ancestors().nth(2).unwrap().join("oql-tests");
        for e in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_secs() > 3600);
            if old {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
        let d = root.join(std::process::id().to_string());
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    })
}

/// A fresh copy of the synthetic Quicken 2017 file, for a test to read or change. Built once per run.
pub fn quicken_file(name: &str) -> PathBuf {
    static TEMPLATE: OnceLock<PathBuf> = OnceLock::new();
    let template = TEMPLATE.get_or_init(|| {
        let b = scratch().join("template").join("Home.quicken2017");
        qmac_reader::fixture::bundle(&b).unwrap();
        b
    });
    let b = scratch().join(name).join("Home.quicken2017");
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(&b).unwrap();
    std::fs::copy(template.join("data"), b.join("data")).unwrap();
    b
}

/// What a person reads in `html`: tags dropped, the usual entities decoded, spaces collapsed.
pub fn text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
