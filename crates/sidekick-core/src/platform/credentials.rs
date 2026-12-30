//! API key storage in Windows Credential Manager, encrypted by Windows for this account.

use windows::{
    Win32::{
        Foundation::ERROR_NOT_FOUND,
        Security::Credentials::{
            CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
            CredReadW, CredWriteW,
        },
    },
    core::{HSTRING, PWSTR},
};

use crate::{CoreError, Result, secret::Secret};

fn failed(action: &str) -> CoreError {
    CoreError::new("credentials", format!("Windows Credential Manager couldn't {action} the key."))
}

pub fn save(target: &str, secret: &Secret) -> Result<()> {
    let mut blob = secret.expose().as_bytes().to_vec();
    if blob.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
        return Err(CoreError::new("bad_key", "That key is too long."));
    }
    let mut target: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let mut user: Vec<u16> = "Sidekick".encode_utf16().chain([0]).collect();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        // This PC only: never synced with a roaming profile.
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: every pointer refers to a buffer that outlives the call.
    let result = unsafe { CredWriteW(&credential, 0) };
    blob.fill(0);
    result.map_err(|_| failed("save"))
}

pub fn load(target: &str) -> Result<Option<Secret>> {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: on success Windows returns a valid allocation, which is freed below.
    unsafe {
        match CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut found) {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
            Err(_) => return Err(failed("read")),
        }
        let c = &*found;
        let bytes = if c.CredentialBlobSize == 0 {
            &[][..]
        } else {
            std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)
        };
        let secret = std::str::from_utf8(bytes).ok().filter(|s| !s.is_empty()).map(Secret::new);
        CredFree(found.cast());
        Ok(secret)
    }
}

pub fn delete(target: &str) -> Result<()> {
    // SAFETY: plain call with a valid string.
    match unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) } {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(()),
        Err(_) => Err(failed("delete")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_in_credential_manager() {
        let target = format!("SidekickTest/{}", crate::new_id());
        assert!(load(&target).unwrap().is_none());
        save(&target, &Secret::new("test-value")).unwrap();
        assert_eq!(load(&target).unwrap().unwrap().expose(), "test-value");
        delete(&target).unwrap();
        assert!(load(&target).unwrap().is_none());
        delete(&target).unwrap();
    }
}
