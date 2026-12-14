//! Where the database key is kept so the app opens without asking: the macOS login Keychain; on Linux
//! (development only) a file only the user can read.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::wrap::Key;

pub trait Keychain: Send {
    fn get(&self) -> Result<Option<Key>, String>;
    fn set(&self, k: &Key) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

fn parse(bytes: &[u8]) -> Option<Key> {
    let s = std::str::from_utf8(bytes).ok()?.trim();
    (s.len() == 64).then_some(())?;
    let v: Option<Vec<u8>> = (0..64).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect();
    v?.try_into().ok()
}

/// ponytail: Linux is for development; a real Linux build would use the Secret Service.
pub struct FileKeychain(pub PathBuf);

impl Keychain for FileKeychain {
    fn get(&self) -> Result<Option<Key>, String> {
        match std::fs::read(&self.0) {
            Ok(b) => Ok(parse(&b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn set(&self, k: &Key) -> Result<(), String> {
        use std::io::Write;
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut f = o.open(&self.0).map_err(|e| e.to_string())?;
        f.write_all(crate::wrap::key_hex(k).as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.0) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

/// For tests: shared, so a test can take the key away between opens.
#[derive(Clone, Default)]
pub struct MemKeychain(pub Arc<Mutex<Option<Key>>>);

impl MemKeychain {
    pub fn get_key(&self) -> Option<Key> {
        *self.0.lock().unwrap()
    }
}

impl Keychain for MemKeychain {
    fn get(&self) -> Result<Option<Key>, String> {
        Ok(*self.0.lock().unwrap())
    }
    fn set(&self, k: &Key) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(*k);
        Ok(())
    }
    fn delete(&self) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub struct MacKeychain;

#[cfg(target_os = "macos")]
const SERVICE: &str = "org.openquickledger.app";
#[cfg(target_os = "macos")]
const ACCOUNT: &str = "book key";

#[cfg(target_os = "macos")]
impl Keychain for MacKeychain {
    fn get(&self) -> Result<Option<Key>, String> {
        use security_framework::passwords::get_generic_password;
        match get_generic_password(SERVICE, ACCOUNT) {
            Ok(b) => Ok(parse(&b)),
            // errSecItemNotFound
            Err(e) if e.code() == -25300 => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn set(&self, k: &Key) -> Result<(), String> {
        security_framework::passwords::set_generic_password(SERVICE, ACCOUNT, crate::wrap::key_hex(k).as_bytes())
            .map_err(|e| e.to_string())
    }
    fn delete(&self) -> Result<(), String> {
        match security_framework::passwords::delete_generic_password(SERVICE, ACCOUNT) {
            Err(e) if e.code() != -25300 => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

/// The Keychain this platform uses for the book in `dir`.
pub fn platform(dir: &std::path::Path) -> Box<dyn Keychain> {
    #[cfg(target_os = "macos")]
    {
        let _ = dir;
        Box::new(MacKeychain)
    }
    #[cfg(not(target_os = "macos"))]
    Box::new(FileKeychain(dir.join("keychain")))
}
