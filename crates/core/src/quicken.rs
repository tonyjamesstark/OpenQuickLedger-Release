//! Bringing in a Quicken 2017 file (crates/qmac-reader): the shell asks for the file and the reader reads a private
//! copy of it. During setup its accounts, transactions, categories and repeating bills become the book; later they
//! are added to it (`add_to_book`): each account, transaction and bill keeps Quicken's ID, so bringing the file in
//! again adds only what is new: what is already there isn't doubled or changed, and what was deleted here comes
//! back.

use std::collections::BTreeSet;
use std::path::Path;

use qmac_reader::{Quicken, ReadError};

use crate::controller::Session;
use crate::format::esc;
use crate::import::ImportForm;
use crate::model::Book;
use build::to_book;
use merge::add_to_book;

mod build;
mod merge;

/// Reads the file at `path` into `book`, replacing its accounts, categories and bills. Returns what the person
/// should know about what came in, in plain words; or, when nothing could be read, why.
pub fn read_into(book: &mut Book, path: &str) -> Result<Vec<String>, String> {
    let (q, notes) = read(path)?;
    let mut all = to_book(&q, book);
    all.extend(notes);
    Ok(all)
}

/// Reads the file, with notes on what its own checks found.
fn read(path: &str) -> Result<(Quicken, Vec<String>), String> {
    let (q, report) = qmac_reader::read(Path::new(path)).map_err(why)?;
    Ok((q, notes(&report)))
}

fn why(e: ReadError) -> String {
    match e {
        ReadError::Missing => "There’s no Quicken file there. Choose the file whose name ends in .quicken2017.".to_string(),
        ReadError::NotQuicken => "That isn’t a Quicken 2017 file, or it has a password. If it has one, turn the password off in Quicken 2017, quit Quicken, then choose the file again.".to_string(),
        ReadError::Unreadable(why) => format!("Couldn’t read that file ({why}). Quit Quicken 2017 if it is open, then choose the file again."),
    }
}

fn notes(report: &qmac_reader::Report) -> Vec<String> {
    let mut notes = vec![];
    let splits = report.checks.first().map_or(0, |c| c.detail.len());
    if splits > 0 {
        notes.push(format!(
            "{} whose lines don’t add up to its amount. Check {} against Quicken.",
            count(splits, "split transaction", "split transactions"),
            pick(splits, "it", "them")
        ));
    }
    let unpaired = report.seen.unpaired.len();
    if unpaired > 0 {
        notes.push(format!(
            "{} without its other side in the other account. Check {} against Quicken.",
            count(unpaired, "transfer", "transfers"),
            pick(unpaired, "it", "them")
        ));
    }
    let sub_cent = report.seen.sub_cent.len();
    if sub_cent > 0 {
        notes.push(format!(
            "{} had a part smaller than a cent and {} rounded to the nearest cent.",
            count(sub_cent, "amount", "amounts"),
            pick(sub_cent, "was", "were")
        ));
    }
    let unreadable: Vec<String> = report.seen.unreadable.iter().map(|(w, _)| w.clone()).collect();
    if !unreadable.is_empty() {
        notes.push(format!(
            "{} couldn’t be read and came in as 0.00. Type the right {} from Quicken: {}.",
            count(unreadable.len(), "amount", "amounts"),
            pick(unreadable.len(), "one", "ones"),
            few(&unreadable)
        ));
    }
    notes
}

/// File > Import Quicken 2017 File… after setup: adds the file to the book as one undoable step and shows what came in.
pub fn chosen(s: &mut Session, path: &str) {
    let (q, notes) = match read(path) {
        Ok(r) => r,
        Err(why) => {
            return crate::import::open(
                s,
                ImportForm::Error { title: "Couldn’t bring in that file".into(), text: esc(&why) },
            )
        }
    };
    let file = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut book = s.book.clone();
    let mut items = add_to_book(&q, &mut book);
    items.extend(notes);
    let seq = book.seq;
    book.seq = s.book.seq;
    let undo = book != s.book;
    if undo {
        book.seq = seq;
        s.push_undo(&format!("bringing in “{file}”"));
        s.book = book;
    }
    crate::import::open(s, ImportForm::Quicken { file, items, undo });
}

/// Quicken's ID, kept on what came in; none when the file has none.
pub(super) fn qid(guid: &str) -> Option<String> {
    (!guid.is_empty()).then(|| guid.to_string())
}

pub(super) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", pick(n, one, many))
}

pub(super) fn pick<'a>(n: usize, one: &'a str, many: &'a str) -> &'a str {
    if n == 1 {
        one
    } else {
        many
    }
}

/// Up to five places, then how many more.
pub(super) fn few(at: &[String]) -> String {
    let mut s = at.iter().take(5).cloned().collect::<Vec<_>>().join("; ");
    if at.len() > 5 {
        s.push_str(&format!("; and {} more", at.len() - 5));
    }
    s
}

/// `base`, or the first of `nth(2)`, `nth(3)`, … not yet in `taken` (names compared in any case); taken from then on.
pub(super) fn free_name(taken: &mut BTreeSet<String>, base: &str, nth: impl Fn(usize) -> String) -> String {
    let mut name = base.to_string();
    let mut n = 1;
    while !taken.insert(name.to_lowercase()) {
        n += 1;
        name = nth(n);
    }
    name
}

#[cfg(test)]
mod tests;
