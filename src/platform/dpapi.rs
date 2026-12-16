#![allow(dead_code)] // Vault API is consumed by the provider connectors (Phase 3).

//! Windows DPAPI-backed credential vault.
//!
//! Secrets are serialized to JSON in memory, encrypted with `CryptProtectData`
//! (bound to the current Windows user) and written to
//! `%APPDATA%\MonoTamilPlayer\vault.bin`. Plaintext never touches disk.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("DPAPI encryption failed (Win32 error {0})")]
    Protect(u32),
    #[error(
        "DPAPI decryption failed (Win32 error {0}); vault may be corrupt or from another user"
    )]
    Unprotect(u32),
    #[error("vault I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("vault format error: {0}")]
    Format(#[from] serde_json::Error),
    #[error("DPAPI is only available on Windows")]
    Unsupported,
}

// Extra entropy so other apps using plain DPAPI for this user can't trivially decrypt the vault.
const ENTROPY: &[u8] = b"MonoTamilPlayer/vault/v1";

#[cfg(windows)]
mod sys {
    use super::{VaultError, ENTROPY};
    use std::ptr;
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    /// Copies the DPAPI-allocated output and frees it with `LocalFree`.
    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if out.pbData.is_null() {
            return Vec::new();
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        bytes
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, VaultError> {
        let input = blob(plain);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        // SAFETY: all pointers reference live buffers for the duration of the call.
        let ok = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                &entropy,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(VaultError::Protect(unsafe { GetLastError() }));
        }
        Ok(unsafe { take(out) })
    }

    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, VaultError> {
        let input = blob(cipher);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        // SAFETY: all pointers reference live buffers for the duration of the call.
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                &entropy,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(VaultError::Unprotect(unsafe { GetLastError() }));
        }
        Ok(unsafe { take(out) })
    }
}

#[cfg(not(windows))]
mod sys {
    use super::VaultError;
    pub fn protect(_: &[u8]) -> Result<Vec<u8>, VaultError> {
        Err(VaultError::Unsupported)
    }
    pub fn unprotect(_: &[u8]) -> Result<Vec<u8>, VaultError> {
        Err(VaultError::Unsupported)
    }
}

pub use sys::{protect, unprotect};

/// Encrypted key/value store for OAuth tokens, refresh tokens and API keys.
pub struct Vault {
    path: PathBuf,
    entries: BTreeMap<String, String>,
}

impl std::fmt::Debug for Vault {
    // Never print secret values.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("path", &self.path)
            .field("keys", &self.entries.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl Vault {
    pub fn default_path() -> PathBuf {
        crate::config::AppConfig::app_dir().join("vault.bin")
    }

    /// Opens the vault, returning an empty one if the file does not exist yet.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, VaultError> {
        let path = path.into();
        let entries = match fs::read(&path) {
            Ok(cipher) => serde_json::from_slice(&unprotect(&cipher)?)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self { path, entries })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn set(
        &mut self,
        key: impl Into<String>,
        secret: impl Into<String>,
    ) -> Result<(), VaultError> {
        self.entries.insert(key.into(), secret.into());
        self.persist()
    }

    pub fn remove(&mut self, key: &str) -> Result<bool, VaultError> {
        let removed = self.entries.remove(key).is_some();
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    fn persist(&self) -> Result<(), VaultError> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let cipher = protect(&serde_json::to_vec(&self.entries)?)?;
        let tmp = self.path.with_extension("bin.tmp");
        fs::write(&tmp, cipher)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("mtp-vault-{}-{}", std::process::id(), name))
            .join("vault.bin")
    }

    #[test]
    fn protect_roundtrip() {
        let secret = b"spotify-refresh-token-123";
        let cipher = protect(secret).unwrap();
        assert_ne!(cipher.as_slice(), secret.as_slice());
        assert_eq!(unprotect(&cipher).unwrap(), secret);
    }

    #[test]
    fn tampered_cipher_is_rejected() {
        let mut cipher = protect(b"secret").unwrap();
        let last = cipher.len() - 1;
        cipher[last] ^= 0xFF;
        assert!(unprotect(&cipher).is_err());
    }

    #[test]
    fn vault_persists_encrypted() {
        let path = temp_path("persist");
        {
            let mut v = Vault::open(&path).unwrap();
            v.set("spotify.refresh_token", "tok-abc").unwrap();
            v.set("gaana.session", "sess-xyz").unwrap();
        }
        let raw = fs::read(&path).unwrap();
        assert!(
            !raw.windows(7).any(|w| w == b"tok-abc"),
            "plaintext leaked to disk"
        );

        let mut v = Vault::open(&path).unwrap();
        assert_eq!(v.get("spotify.refresh_token"), Some("tok-abc"));
        assert!(v.remove("gaana.session").unwrap());
        assert!(!Vault::open(&path).unwrap().contains("gaana.session"));
        assert!(!format!("{v:?}").contains("tok-abc"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
