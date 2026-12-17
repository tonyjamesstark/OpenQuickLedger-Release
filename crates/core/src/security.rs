//! The app password and the recovery key as the screens see them. What protects the file is the store
//! (crates/store): it wraps the database key with each (Argon2id). The book keeps their SHA-256 hashes only to
//! check a password typed while it is open, and for sample mode, whose book isn't on disk.

use sha2::{Digest, Sha256};

use crate::model::Book;

/// The sample book's recovery key.
pub const SAMPLE_KEY: &str = "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA";
const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn pw_matches(book: &Book, pw: &str) -> bool {
    book.security.pw_hash.as_deref() == Some(sha256(pw).as_str())
}

/// What a typed key stands for: capitals, spaces and dashes don't matter, and O, I and L read as 0, 1 and 1.
pub fn norm_key(s: &str) -> String {
    s.to_uppercase().chars().map(|c| match c {
        'O' => '0',
        'I' | 'L' => '1',
        c => c,
    }).filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// "k7qm4trx" -> "K7QM-4TRX", at most six groups of four.
pub fn group_key(s: &str) -> String {
    let clean: Vec<char> = s.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect();
    clean.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

pub fn new_key() -> String {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("the system has a random source");
    group_key(&b.iter().map(|x| CROCKFORD[(*x % 32) as usize] as char).collect::<String>())
}

pub fn key_matches(book: &Book, typed: &str) -> bool {
    book.security.key_hash.as_deref() == Some(sha256(&norm_key(typed)).as_str())
}

pub fn new_pass_error(a: &str, b: &str) -> String {
    if a.is_empty() {
        return "Type a password in the first box.".into();
    }
    if a.chars().count() < 6 {
        return "Use at least 6 characters. A short sentence is easy to remember, for example “blue door on maple street”.".into();
    }
    if a != b {
        return "The two boxes don’t match. Type the same password in both.".into();
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_key_opens_the_sample_book() {
        let b = crate::model::tests::sample();
        assert!(key_matches(&b, "k7qm 4trx 9w2h pz3n 6ydf 8bca"));
        assert!(!key_matches(&b, "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCB"));
    }

    #[test]
    fn keys_group_and_normalize() {
        assert_eq!(group_key("k7qm4trx9"), "K7QM-4TRX-9");
        assert_eq!(norm_key("io-l0"), "1010");
        let k = new_key();
        assert_eq!(k.len(), 29);
        assert_eq!(group_key(&k), k);
    }

    #[test]
    fn a_new_password_is_long_enough_and_typed_the_same_twice() {
        assert_eq!(new_pass_error("", ""), "Type a password in the first box.");
        assert!(new_pass_error("abc", "abc").starts_with("Use at least 6 characters."));
        assert!(new_pass_error("maple street", "maple stret").starts_with("The two boxes don’t match."));
        assert_eq!(new_pass_error("maple street", "maple street"), "");
    }
}
