//! Source tokens in the OS credential store: Windows Credential Manager
//! (generic credentials named `Discoverium/<key>`, e.g.
//! `Discoverium/github-creds`). Other systems have no store yet, so tokens
//! can't be saved there.

use std::sync::Arc;

use discoverium_core::sources::config::{SecretStore, Secrets};

/// The credential store for this system.
pub fn store() -> Secrets {
    Arc::new(CredentialStore { prefix: "Discoverium/" })
}

struct CredentialStore {
    prefix: &'static str,
}

#[cfg(windows)]
mod imp {
    use anyhow::bail;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn get(target: &str) -> anyhow::Result<Option<String>> {
        let name = wide(target);
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: name is NUL-terminated; on success `cred` points to a
        // buffer we free with CredFree after copying the blob out.
        unsafe {
            if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred) == 0 {
                let err = GetLastError();
                if err == ERROR_NOT_FOUND {
                    return Ok(None);
                }
                bail!("Credential Manager error {err}");
            }
            let c = &*cred;
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
            CredFree(cred as *const _);
            Ok(Some(String::from_utf8(bytes)?))
        }
    }

    pub fn set(target: &str, user: &str, value: &str) -> anyhow::Result<()> {
        let mut name = wide(target);
        let mut user = wide(user);
        let mut blob = value.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: name.as_mut_ptr(),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: user.as_mut_ptr(),
            ..Default::default()
        };
        // SAFETY: every pointer refers to a live buffer for the call.
        if unsafe { CredWriteW(&cred, 0) } == 0 {
            bail!("Credential Manager error {}", unsafe { GetLastError() });
        }
        Ok(())
    }

    pub fn delete(target: &str) -> anyhow::Result<()> {
        let name = wide(target);
        // SAFETY: name is NUL-terminated.
        unsafe {
            if CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) == 0 {
                let err = GetLastError();
                if err != ERROR_NOT_FOUND {
                    bail!("Credential Manager error {err}");
                }
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use anyhow::bail;
    pub fn get(_: &str) -> anyhow::Result<Option<String>> {
        Ok(None)
    }
    pub fn set(_: &str, _: &str, _: &str) -> anyhow::Result<()> {
        bail!("saving tokens isn't supported on this system yet")
    }
    pub fn delete(_: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

impl SecretStore for CredentialStore {
    fn get(&self, key: &str) -> anyhow::Result<Option<String>> {
        imp::get(&format!("{}{key}", self.prefix))
    }
    fn set(&self, key: &str, value: &str) -> anyhow::Result<()> {
        imp::set(&format!("{}{key}", self.prefix), key, value)
    }
    fn delete(&self, key: &str) -> anyhow::Result<()> {
        imp::delete(&format!("{}{key}", self.prefix))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Writes, reads and deletes one throwaway entry
    /// (`DiscoveriumTest/<pid>`), leaving nothing behind.
    #[test]
    fn round_trip_in_credential_manager() {
        let s = CredentialStore { prefix: "DiscoveriumTest/" };
        let key = format!("{}", std::process::id());
        s.set(&key, "value-123").unwrap();
        assert_eq!(s.get(&key).unwrap().as_deref(), Some("value-123"));
        s.set(&key, "value-456").unwrap();
        assert_eq!(s.get(&key).unwrap().as_deref(), Some("value-456"));
        s.delete(&key).unwrap();
        assert_eq!(s.get(&key).unwrap(), None);
        s.delete(&key).unwrap();
    }
}
