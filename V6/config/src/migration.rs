// MIT License - Copyright (c) 2026 eripum9
//! Local installer handoff only. The JSON backup importer never calls this module.
use super::{SECRET_KEYS, Store, defaults, legacy_secrets, valid_field};
use serde_json::{Value, json};
use std::{fs, path::Path};

#[derive(Debug, PartialEq, Eq)]
pub enum MigrationError {
    Busy,
    Source,
    Credentials,
    Destination,
    Existing,
}

const DONE: &str = "migrated-v5";
const PENDING: &str = "startup-v5.pending";

fn sibling(profile: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = profile.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

// Call only while holding the desktop single-instance mutex. A crash between
// the two sibling renames must not make the next launch create a blank profile.
pub fn recover_profile(profile: &Path) -> std::io::Result<()> {
    let previous = sibling(profile, ".v5-swap");
    if previous.try_exists()? {
        if previous.is_symlink() || !previous.is_dir() {
            return Err(std::io::Error::other("Invalid v6 profile backup"));
        }
        if profile.try_exists()? {
            fs::rename(previous, sibling(profile, ".before-v5"))?;
        } else {
            fs::rename(previous, profile)?;
        }
    }
    Ok(())
}

fn public_patch(source: &Value, startup: bool) -> Result<Value, MigrationError> {
    let source = source.as_object().ok_or(MigrationError::Source)?;
    let fields = defaults();
    let mut patch = json!({});
    for (key, value) in source {
        if matches!(
            key.as_str(),
            "_revision" | "animate_echo" | "start_on_startup"
        ) {
            continue;
        }
        let Some(default) = fields.get(key) else {
            continue;
        };
        if !valid_field(key, value, default) {
            return Err(MigrationError::Source);
        }
        patch[key] = value.clone();
    }
    if patch.as_object().unwrap().is_empty() {
        return Err(MigrationError::Source);
    }
    // v5 reads the actual Run entry rather than the possibly stale JSON flag.
    patch["start_on_startup"] = json!(startup);
    if !source.contains_key("setup_wizard_seen") {
        patch["setup_wizard_seen"] = json!(true);
    }
    for (key, choices, fallback) in [
        (
            "discord_status_display",
            &["artist", "application", "track", "album"][..],
            "artist",
        ),
        (
            "amazon_music_link_region",
            &[
                "com", "de", "co.uk", "fr", "it", "es", "co.jp", "ca", "com.au", "com.br", "com.mx",
            ][..],
            "com",
        ),
    ] {
        if let Some(raw) = patch[key].as_str() {
            let value = raw.trim().to_ascii_lowercase();
            let value = if key == "amazon_music_link_region" {
                value.trim_start_matches('.')
            } else {
                &value
            };
            patch[key] = json!(if choices.contains(&value) {
                value
            } else {
                fallback
            });
        }
    }
    Ok(patch)
}

/// Stage and verify everything before changing the live profile. The caller
/// holds both instance guards and passes only the current user's fixed paths.
pub fn migrate_v5(
    source: &Path,
    profile: &Path,
    replace: bool,
    startup: bool,
) -> Result<(), MigrationError> {
    use MigrationError::*;
    recover_profile(profile).map_err(|_| Destination)?;
    if profile.is_symlink() || source.is_symlink() {
        return Err(Destination);
    }
    if profile.join(DONE).try_exists().map_err(|_| Destination)? {
        return Ok(());
    }
    let existing = profile.try_exists().map_err(|_| Destination)?;
    if existing && !replace {
        return Err(Existing);
    }
    let previous = sibling(profile, ".v5-swap");
    if sibling(profile, ".before-v5")
        .try_exists()
        .map_err(|_| Destination)?
    {
        return Err(Destination);
    }

    // Python takes a byte-range lock on the first byte of this file.
    let lock = source.join("config.json.lock");
    let _guard = if lock.try_exists().map_err(|_| Source)? {
        let file = fs::File::open(lock).map_err(|_| Busy)?;
        file.try_lock_shared().map_err(|_| Busy)?;
        Some(file)
    } else {
        None
    };
    let config = source.join("config.json");
    if config.is_symlink() || source.join("secrets.dpapi.json").is_symlink() {
        return Err(Source);
    }
    let saved: Value =
        serde_json::from_slice(&fs::read(config).map_err(|_| Source)?).map_err(|_| Source)?;
    let mut patch = public_patch(&saved, startup)?;
    let secrets = legacy_secrets::read(source, &saved).map_err(|_| Credentials)?;
    let parent = profile.parent().ok_or(Destination)?;
    let stage = tempfile::Builder::new()
        .prefix(".rpc-v6-")
        .tempdir_in(parent)
        .map_err(|_| Destination)?;
    let staged = Store::open(stage.path().to_owned()).map_err(|_| Destination)?;
    if existing {
        let current = Store::open(profile.to_owned()).map_err(|_| Destination)?;
        patch["animate_echo"] = current.snapshot()["animate_echo"].clone();
        if let Some(layout) = current.expanded_sections() {
            staged
                .save_expanded_sections(&layout)
                .map_err(|_| Destination)?;
        }
    }
    let expected = staged.update(0, patch).map_err(|_| Destination)?;
    for (key, secret) in &secrets {
        staged.set_secret(key, secret).map_err(|_| Credentials)?;
    }
    let verify = Store::open(stage.path().to_owned()).map_err(|_| Destination)?;
    if verify.snapshot() != expected {
        return Err(Destination);
    }
    for key in SECRET_KEYS {
        if verify.secret(key).map_err(|_| Credentials)?
            != secrets.get(*key).map(String::as_str).unwrap_or_default()
        {
            return Err(Credentials);
        }
    }
    fs::write(stage.path().join(PENDING), b"1").map_err(|_| Destination)?;
    fs::write(stage.path().join(DONE), b"1").map_err(|_| Destination)?;
    if existing {
        fs::rename(profile, &previous).map_err(|_| Destination)?;
    }
    if fs::rename(stage.path(), profile).is_err() {
        recover_profile(profile).map_err(|_| Destination)?;
        return Err(Destination);
    }
    let _ = stage.keep();
    recover_profile(profile).map_err(|_| Destination)?;
    Ok(())
}

impl Store {
    pub fn migration_pending(&self) -> std::io::Result<bool> {
        self.dir.join(PENDING).try_exists()
    }
    pub fn finish_migration(&self) -> std::io::Result<()> {
        fs::remove_file(self.dir.join(PENDING))
    }
}
