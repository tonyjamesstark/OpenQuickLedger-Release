//! The database key wrapped by a secret (the recovery key or the password): Argon2id stretches the secret into a
//! key, XChaCha20-Poly1305 seals the database key with it. A wrong secret fails the seal's check.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};

pub type Key = [u8; 32];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Wrap {
    /// Argon2id memory in KiB, passes, lanes: kept so they can be raised later without breaking old files.
    pub m: u32,
    pub t: u32,
    pub p: u32,
    pub salt: String,
    pub nonce: String,
    pub sealed: String,
}

const M: u32 = 64 * 1024;
const T: u32 = 3;
const P: u32 = 1;

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the system has a random source");
    b
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    s.len().is_multiple_of(2).then_some(())?;
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn stretch(secret: &str, salt: &[u8], m: u32, t: u32, p: u32) -> Option<Key> {
    let params = Params::new(m, t, p, Some(32)).ok()?;
    let mut out = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into(secret.as_bytes(), salt, &mut out).ok()?;
    Some(out)
}

pub fn wrap(secret: &str, key: &Key) -> Wrap {
    let salt: [u8; 16] = random();
    let nonce: [u8; 24] = random();
    let kek = stretch(secret, &salt, M, T, P).expect("fixed Argon2 parameters are valid");
    let sealed = XChaCha20Poly1305::new(&kek.into()).encrypt(XNonce::from_slice(&nonce), key.as_slice())
        .expect("sealing 32 bytes can't fail");
    Wrap { m: M, t: T, p: P, salt: hex(&salt), nonce: hex(&nonce), sealed: hex(&sealed) }
}

/// The database key, or None when `secret` isn't the one it was wrapped with (or the wrap is damaged).
pub fn unwrap(secret: &str, w: &Wrap) -> Option<Key> {
    // A damaged or hostile file must not ask for gigabytes or hours.
    if w.m > 4 * 1024 * 1024 || w.t > 64 || w.p > 16 {
        return None;
    }
    let nonce = unhex(&w.nonce).filter(|n| n.len() == 24)?;
    let kek = stretch(secret, &unhex(&w.salt)?, w.m, w.t, w.p)?;
    let key = XChaCha20Poly1305::new(&kek.into()).decrypt(XNonce::from_slice(&nonce), unhex(&w.sealed)?.as_slice()).ok()?;
    key.try_into().ok()
}

pub fn key_hex(k: &Key) -> String {
    hex(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_secret_unwraps() {
        let k: Key = random();
        let w = wrap("blue door on maple street", &k);
        assert_eq!(unwrap("blue door on maple street", &w), Some(k));
        assert_eq!(unwrap("blue door on maple stree", &w), None);
        let mut bad = w.clone();
        bad.sealed.replace_range(0..2, if &bad.sealed[0..2] == "00" { "01" } else { "00" });
        assert_eq!(unwrap("blue door on maple street", &bad), None);
        assert_eq!(unwrap("x", &Wrap { m: u32::MAX, ..w.clone() }), None);
        assert_eq!(unwrap("x", &Wrap { nonce: "zz".into(), ..w }), None);
    }
}
