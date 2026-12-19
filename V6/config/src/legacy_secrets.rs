// MIT License - Copyright (c) 2026 eripum9

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{collections::BTreeMap, fs, io::ErrorKind, path::Path};

// v5 first reads the fallback (including empty deletion markers), then Credential
// Manager for missing keys, and finally applies inline config values.
fn read_with(
    dir: &Path,
    public: &Value,
    mut credential: impl FnMut(&str) -> Result<Option<String>, String>,
    decrypt: impl Fn(&[u8]) -> Result<Vec<u8>, String>,
) -> Result<BTreeMap<String, String>, String> {
    let public = public.as_object().ok_or("Invalid v5 settings")?;
    let mut secrets = BTreeMap::new();
    let fallback = match fs::read(dir.join("secrets.dpapi.json")) {
        Ok(bytes) => {
            let value: Value =
                serde_json::from_slice(&bytes).map_err(|_| "Invalid v5 secure storage")?;
            Some(
                value
                    .as_object()
                    .ok_or("Invalid v5 secure storage")?
                    .clone(),
            )
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(_) => return Err("Cannot read v5 secure storage".into()),
    };

    let decode = |value: &Value| -> Result<String, String> {
        let value = value.as_str().ok_or("Invalid v5 credential value")?;
        if let Some(encoded) = value.strip_prefix("dpapi:") {
            let encrypted = STANDARD
                .decode(encoded)
                .map_err(|_| "Invalid v5 credential encoding")?;
            let bytes = decrypt(&encrypted).map_err(|_| "Cannot decrypt v5 credential")?;
            let decoded = String::from_utf8(bytes).map_err(|_| "Invalid v5 credential encoding")?;
            if decoded.is_empty() || decoded == value {
                return Err("Cannot decrypt v5 credential".into());
            }
            Ok(decoded)
        } else {
            Ok(value.to_owned())
        }
    };

    if let Some(fallback) = &fallback {
        for &key in super::SECRET_KEYS {
            if let Some(value) = fallback.get(key) {
                secrets.insert(key.to_owned(), decode(value)?);
            }
        }
    }
    for &key in super::SECRET_KEYS {
        if !secrets.contains_key(key)
            && let Some(value) = credential(key)?
        {
            secrets.insert(key.to_owned(), value);
        }
    }
    for &key in super::SECRET_KEYS {
        if let Some(value) = public.get(key) {
            let value = decode(value)?;
            if value.is_empty() {
                secrets.remove(key);
            } else {
                secrets.insert(key.to_owned(), value);
            }
        }
    }
    secrets.retain(|_, v| !v.is_empty());
    Ok(secrets)
}

pub(super) fn read(dir: &Path, public: &Value) -> Result<BTreeMap<String, String>, String> {
    let prefix = credential_prefix(dir)?;
    read_with(
        dir,
        public,
        |key| read_credential(&format!("{prefix}:{key}")),
        |data| super::dpapi(data, false),
    )
}

fn credential_prefix(dir: &Path) -> Result<String, String> {
    // Match Python's abspath().lower(), without canonicalize's extended path prefix.
    let path = std::path::absolute(dir.join("config.json")).map_err(|_| "Invalid v5 path")?;
    let name = path.to_str().ok_or("Invalid v5 path")?.to_lowercase();
    let hash = ring::digest::digest(&ring::digest::SHA256, name.as_bytes());
    let scope = u64::from_be_bytes(hash.as_ref()[..8].try_into().unwrap());
    Ok(format!("AmazonMusicRPC:{scope:016x}"))
}

#[cfg(not(windows))]
fn read_credential(_: &str) -> Result<Option<String>, String> {
    Err("v5 credential storage requires Windows".into())
}

#[cfg(windows)]
fn read_credential(target: &str) -> Result<Option<String>, String> {
    use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredFree, CredReadW};
    let target: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let mut credential = std::ptr::null_mut();
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
        return if std::io::Error::last_os_error().raw_os_error() == Some(1168) {
            Ok(None)
        } else {
            Err("Cannot read v5 credential storage".into())
        };
    }
    if credential.is_null() {
        return Err("Invalid v5 credential storage".into());
    }
    // CredentialBlob is a counted UTF-8 byte sequence, not a wide C string.
    let result = unsafe {
        let entry = &*credential;
        if entry.CredentialBlobSize == 0 {
            Ok(None)
        } else if entry.CredentialBlob.is_null() {
            Err("Invalid v5 credential storage".into())
        } else {
            let bytes =
                std::slice::from_raw_parts(entry.CredentialBlob, entry.CredentialBlobSize as usize);
            String::from_utf8(bytes.to_vec())
                .map(Some)
                .map_err(|_| "Invalid v5 credential encoding".into())
        }
    };
    unsafe {
        CredFree(credential.cast());
    }
    result
}
