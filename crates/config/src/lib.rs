// MIT License - Copyright (c) 2026 eripum9
//! Revisioned v6 settings. `open` takes the v6 profile directory; no v5 file is written.
//! Import is explicit: `import_v5(revision, path)` reads public fields only.
mod legacy_secrets;
mod migration;
pub use migration::{MigrationError, migrate_v5, recover_profile};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

const SECRET_KEYS: &[&str] = &[
    "lastfm_session_key",
    "lastfm_api_secret",
    "listenbrainz_token",
];
pub const LASTFM_APP_KEY: &str = "2c2d97048ae5546831b1b1a025a8f9ec";
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn defaults() -> Value {
    json!({
        "_revision": 0, "discord_client_id": "1479925587697995857", "use_custom_client_id": false,
        "discord_status_display": "artist", "start_on_startup": false, "start_minimized": true,
        "animate_echo": true,
        "track_mappings": {}, "custom_albums": [], "song_link_enabled": true,
        "song_link_provider": "amazon", "amazon_music_link_region": "com", "show_paused": true,
        "lastfm_enabled": false, "lastfm_api_key": LASTFM_APP_KEY,
        "lastfm_username": "", "listenbrainz_enabled": false, "notification_enrichment_enabled": false,
        "amazon_devtools_enabled": false, "amazon_devtools_auto_launch": false,
        "amazon_music_launcher_override": "", "privacy_private_session": false,
        "privacy_blocked_keywords": "", "privacy_disable_scrobbling": true, "game_mode_enabled": false,
        "game_mode_processes": "", "intro_seen": false, "setup_wizard_seen": false,
        "setup_wizard_version": "", "enhanced_metadata_prompt_seen": false,
        "diagnostics_tests_warning_dismissed": false, "settings_window_width": 460,
        "settings_window_height": 800, "diagnostics_window_width": 940,
        "diagnostics_window_height": 700, "automatic_update_checks": true,
        "deezer_lookup_enabled": true, "itunes_lookup_enabled": true
    })
}

fn valid_field(key: &str, value: &Value, default: &Value) -> bool {
    match key {
        "track_mappings" => value.as_object().is_some_and(|entries| {
            entries.values().all(|entry| {
                entry.as_object().is_some_and(|fields| {
                    fields.iter().all(|(k, v)| match k.as_str() {
                        "title" | "artist" | "album" | "art_url" | "track_link" => v.is_string(),
                        "duration" => v.is_number() || v.is_string(),
                        _ => false,
                    })
                })
            })
        }),
        "custom_albums" => value.as_array().is_some_and(|entries| {
            entries.iter().all(|entry| {
                entry.as_object().is_some_and(|fields| {
                    fields.iter().all(|(k, v)| match k.as_str() {
                        "album" | "art_url" => v.is_string(),
                        "aliases" => {
                            v.is_string()
                                || v.as_array().is_some_and(|a| a.iter().all(Value::is_string))
                        }
                        _ => false,
                    })
                })
            })
        }),
        _ if default.is_boolean() => value.is_boolean(),
        _ if default.is_string() => value.is_string(),
        _ if default.is_number() => value.as_u64().is_some(),
        _ => false,
    }
}

fn checked_patch(patch: &Value) -> Result<&Map<String, Value>, String> {
    let fields = patch
        .as_object()
        .ok_or("Settings patch must be an object")?;
    let defaults = defaults();
    for (key, value) in fields {
        let default = defaults
            .get(key)
            .filter(|_| key != "_revision")
            .ok_or("Unknown or private setting")?;
        if !valid_field(key, value, default) {
            return Err("Invalid setting value".into());
        }
    }
    Ok(fields)
}

fn read_public(path: &Path) -> Result<Value, String> {
    let mut result = defaults();
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(result),
        Err(_) => return Err("Cannot read v6 settings".into()),
    };
    let stored: Value = serde_json::from_slice(&bytes).map_err(|_| "Invalid v6 settings")?;
    let fields = stored.as_object().ok_or("Invalid v6 settings")?;
    let revision = fields
        .get("_revision")
        .and_then(Value::as_u64)
        .ok_or("Invalid settings revision")?;
    let mut patch = fields.clone();
    patch.remove("_revision");
    checked_patch(&Value::Object(patch.clone()))?;
    result.as_object_mut().unwrap().extend(patch);
    result["_revision"] = json!(revision);
    Ok(result)
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    let dir = path.parent().ok_or("Invalid settings path")?;
    let temp = dir.join(format!(
        ".v6-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|_| "Cannot create temporary settings")?;
        file.write_all(data)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Cannot write settings")?;
        drop(file);
        replace_file(&temp, path).map_err(|_| "Cannot replace settings")?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(windows)]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to)
}

/// A profile consists only of v6-prefixed files in `dir`.
pub struct Store {
    dir: PathBuf,
    cache: Mutex<Value>,
}
impl Store {
    // Layout changes must not invalidate an in-progress settings edit or a v5 import.
    pub fn expanded_sections(&self) -> Option<BTreeSet<String>> {
        let bytes = fs::read(self.dir.join("settings-layout-v6.json")).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn save_expanded_sections(&self, sections: &BTreeSet<String>) -> Result<(), String> {
        let data = serde_json::to_vec(sections).map_err(|_| "Cannot serialize settings layout")?;
        atomic_write(&self.dir.join("settings-layout-v6.json"), &data)
    }

    pub fn last_metadata_port(&self) -> Option<u16> {
        let mut bytes = [0; 2];
        let mut file = File::open(self.dir.join("metadata-v6.port")).ok()?;
        if file.metadata().ok()?.len() != 2 {
            return None;
        }
        std::io::Read::read_exact(&mut file, &mut bytes).ok()?;
        Some(u16::from_le_bytes(bytes))
    }

    pub fn remember_metadata_port(&self, port: u16) -> Result<(), String> {
        atomic_write(&self.dir.join("metadata-v6.port"), &port.to_le_bytes())
    }

    pub fn open(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(|_| "Cannot create v6 profile")?;
        let store = Self {
            dir,
            cache: Mutex::new(defaults()),
        };
        let _lock = store.lock()?;
        *store
            .cache
            .lock()
            .map_err(|_| "Settings cache unavailable")? = read_public(&store.public_path())?;
        Ok(store)
    }
    fn public_path(&self) -> PathBuf {
        self.dir.join("config-v6.json")
    }
    fn lock(&self) -> Result<File, String> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.dir.join("config-v6.lock"))
            .map_err(|_| "Cannot open settings lock")?;
        file.lock().map_err(|_| "Cannot lock settings")?;
        Ok(file)
    }
    /// Returns the last valid snapshot if the profile cannot be read; `open` and `update` report errors.
    pub fn snapshot(&self) -> Value {
        if let Ok(_lock) = self.lock()
            && let Ok(value) = read_public(&self.public_path())
        {
            if let Ok(mut cache) = self.cache.lock() {
                *cache = value.clone();
            }
            return value;
        }
        self.cache
            .lock()
            .map(|value| value.clone())
            .unwrap_or_else(|_| defaults())
    }
    pub fn update(&self, revision: u64, patch: Value) -> Result<Value, String> {
        let fields = checked_patch(&patch)?;
        let _lock = self.lock()?;
        let mut current = read_public(&self.public_path())?;
        if current["_revision"].as_u64() != Some(revision) {
            return Err("Settings revision conflict".into());
        }
        let next = revision
            .checked_add(1)
            .ok_or("Settings revision exhausted")?;
        current.as_object_mut().unwrap().extend(fields.clone());
        current["_revision"] = json!(next);
        atomic_write(
            &self.public_path(),
            &serde_json::to_vec_pretty(&current).map_err(|_| "Cannot serialize settings")?,
        )?;
        if let Ok(mut cache) = self.cache.lock() {
            *cache = current.clone();
        }
        Ok(current)
    }
    /// Explicitly import v5 config.json or an exported settings file, never credentials.
    pub fn import_v5(&self, revision: u64, path: &Path) -> Result<Value, String> {
        if let (Ok(source), Ok(destination)) =
            (fs::canonicalize(path), fs::canonicalize(self.public_path()))
            && source == destination
        {
            return Err("Import source must not be the v6 settings file".into());
        }
        let bytes = fs::read(path).map_err(|_| "Cannot read v5 settings")?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| "Invalid v5 settings")?;
        let source = value
            .get("config")
            .filter(|v| v.is_object())
            .unwrap_or(&value)
            .as_object()
            .ok_or("Invalid v5 settings")?;
        let defaults = defaults();
        let mut patch = Map::new();
        for (key, value) in source {
            if let Some(default) = defaults.get(key).filter(|_| key != "_revision") {
                let mut value = value.clone();
                if key == "track_mappings"
                    && let Some(entries) = value.as_object_mut()
                {
                    entries.retain(|_, entry| {
                        if let Some(fields) = entry.as_object_mut() {
                            fields.retain(|k, v| match k.as_str() {
                                "title" | "artist" | "album" | "art_url" | "track_link" => {
                                    v.is_string()
                                }
                                "duration" => v.is_number() || v.is_string(),
                                _ => false,
                            });
                            !fields.is_empty()
                        } else {
                            false
                        }
                    });
                }
                if valid_field(key, &value, default) {
                    patch.insert(key.clone(), value);
                }
            }
        }
        self.update(revision, Value::Object(patch))
    }
    pub fn secret(&self, key: &str) -> Result<String, String> {
        if !SECRET_KEYS.contains(&key) {
            return Err("Unknown credential field".into());
        }
        let _lock = self.lock()?;
        let data = match fs::read(self.dir.join(format!("secret-v6-{key}.bin"))) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
            Err(_) => return Err("Cannot read credential".into()),
        };
        String::from_utf8(dpapi(&data, false)?).map_err(|_| "Invalid credential encoding".into())
    }
    pub fn set_secret(&self, key: &str, value: &str) -> Result<(), String> {
        if !SECRET_KEYS.contains(&key) {
            return Err("Unknown credential field".into());
        }
        let _lock = self.lock()?;
        let path = self.dir.join(format!("secret-v6-{key}.bin"));
        if value.is_empty() {
            return match fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(_) => Err("Cannot delete credential".into()),
            };
        }
        atomic_write(&path, &dpapi(value.as_bytes(), true)?)
    }
}

#[cfg(not(windows))]
fn dpapi(_: &[u8], _: bool) -> Result<Vec<u8>, String> {
    Err("DPAPI requires Windows".into())
}

#[cfg(windows)]
fn dpapi(data: &[u8], protect: bool) -> Result<Vec<u8>, String> {
    use std::{ffi::c_void, ptr};
    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            description: *const u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *mut c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const Blob,
            description: *mut *mut u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *mut c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }
    let input = Blob {
        len: u32::try_from(data.len()).map_err(|_| "Credential too large")?,
        data: data.as_ptr() as *mut u8,
    };
    let mut output = Blob {
        len: 0,
        data: ptr::null_mut(),
    };
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                1,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                1,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err("DPAPI operation failed".into());
    }
    let result = if output.len == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(output.data, output.len as usize).to_vec() }
    };
    unsafe {
        LocalFree(output.data.cast());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, thread};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "amrpc-config-test-{}-{}",
                std::process::id(),
                NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn revisions_persist_and_reject_invalid_updates() {
        let dir = Temp::new();
        let a = Store::open(dir.0.clone()).unwrap();
        let b = Store::open(dir.0.clone()).unwrap();
        assert_eq!(a.snapshot()["_revision"], 0);
        assert_eq!(
            a.update(0, json!({"show_paused": false})).unwrap()["_revision"],
            1
        );
        assert_eq!(b.snapshot()["show_paused"], false);
        assert!(b.update(0, json!({"show_paused": true})).is_err());
        assert!(
            b.update(1, json!({"lastfm_session_key": "private"}))
                .is_err()
        );
        assert!(
            b.update(
                1,
                json!({"track_mappings": {"song": {"listenbrainz_token": "private"}}})
            )
            .is_err()
        );
        assert_eq!(
            Store::open(dir.0.clone()).unwrap().snapshot()["_revision"],
            1
        );
    }
    #[test]
    fn concurrent_stores_do_not_lose_updates() {
        let dir = Temp::new();
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let path = dir.0.clone();
                let barrier = barrier.clone();
                thread::spawn(move || {
                    let store = Store::open(path).unwrap();
                    barrier.wait();
                    store.update(0, json!({"show_paused": false})).is_ok()
                })
            })
            .collect();
        assert_eq!(
            threads
                .into_iter()
                .map(|t| t.join().unwrap())
                .filter(|ok| *ok)
                .count(),
            1
        );
    }
    #[test]
    fn import_is_explicit_public_and_never_writes_source() {
        let dir = Temp::new();
        let source = dir.0.join("v5.json");
        let original = json!({"config": {"show_paused": false, "_revision": 99, "lastfm_session_key": "secret", "listenbrainz_token": "secret", "unknown": true, "track_mappings": {"song": {"title": "fixed", "extra": "secret"}}}}).to_string();
        fs::write(&source, &original).unwrap();
        let store = Store::open(dir.0.clone()).unwrap();
        let imported = store.import_v5(0, &source).unwrap();
        assert_eq!(imported["_revision"], 1);
        assert_eq!(imported["show_paused"], false);
        assert_eq!(imported["track_mappings"]["song"], json!({"title":"fixed"}));
        assert!(!imported.to_string().contains("secret"));
        assert_eq!(fs::read_to_string(source).unwrap(), original);
    }
    #[test]
    fn malformed_disk_settings_are_not_overwritten() {
        let dir = Temp::new();
        let store = Store::open(dir.0.clone()).unwrap();
        fs::write(dir.0.join("config-v6.json"), "not json").unwrap();
        assert!(store.update(0, json!({"show_paused": true})).is_err());
        assert_eq!(store.snapshot()["_revision"], 0);
    }
    #[cfg(windows)]
    #[test]
    fn dpapi_secrets_never_appear_in_public_json() {
        let dir = Temp::new();
        let store = Store::open(dir.0.clone()).unwrap();
        store
            .set_secret("listenbrainz_token", "a test credential")
            .unwrap();
        assert_eq!(
            store.secret("listenbrainz_token").unwrap(),
            "a test credential"
        );
        assert!(!store.snapshot().to_string().contains("a test credential"));
        assert!(
            !String::from_utf8_lossy(
                &fs::read(dir.0.join("secret-v6-listenbrainz_token.bin")).unwrap()
            )
            .contains("a test credential")
        );
        store.set_secret("listenbrainz_token", "").unwrap();
        assert_eq!(store.secret("listenbrainz_token").unwrap(), "");
        assert!(store.set_secret("other", "private").is_err());
    }
}
