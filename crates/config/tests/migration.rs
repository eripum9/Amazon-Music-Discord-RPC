// MIT License - Copyright (c) 2026 eripum9
#![cfg(windows)]
use amrpc_config::{MigrationError, Store, migrate_v5, recover_profile};
use serde_json::json;
use std::fs;

#[test]
#[ignore = "Requires Python v5 source and a Windows user credential store"]
fn python_v5_to_native_profile() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("AmazonMusicRPC");
    let dst = dir.path().join("v6");
    fs::create_dir(&src).unwrap();
    // Keep v5's path-derived credential names inside a fresh, random test scope.
    let python = |code: &str| {
        std::process::Command::new("python")
            .args(["-B", "-c", code])
            .arg(&src)
            .current_dir(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../legacy/v5/Windows"
            ))
            .status()
            .unwrap()
            .success()
    };
    let setup = python(
        r#"
import sys, os, config as v5
v5.CONFIG_PATH = os.path.join(sys.argv[1], 'config.json')
store = v5._credential_store()
assert store.write('lastfm_session_key', 'example-session')
assert store.write('listenbrainz_token', 'stale')
assert store.write('lastfm_api_secret', 'deleted')
with v5._exclusive_config_lock():
    v5._atomic_write_json(v5._secret_path(), v5.protect_sensitive_config({
        'listenbrainz_token': 'example-token', 'lastfm_api_secret': ''
    }))
    v5._atomic_write_json(v5.CONFIG_PATH, v5._public_config({
        **v5.DEFAULTS, 'privacy_private_session': True, 'lastfm_enabled': True,
        'listenbrainz_enabled': True, 'setup_wizard_seen': True, '_revision': 43
    }))
"#,
    );
    let result = if setup {
        migrate_v5(&src, &dst, false, false)
    } else {
        Err(MigrationError::Source)
    };
    assert!(python(
        r#"
import sys, os, config as v5
v5.CONFIG_PATH = os.path.join(sys.argv[1], 'config.json')
store = v5._credential_store()
for key in v5.SENSITIVE_CONFIG_KEYS:
    assert store.delete(key)
"#
    ));
    assert!(setup);
    result.unwrap();
    let store = Store::open(dst.clone()).unwrap();
    let config = store.snapshot();
    assert_eq!(config["privacy_private_session"], true);
    assert_eq!(config["lastfm_enabled"], true);
    assert_eq!(config["listenbrainz_enabled"], true);
    assert_eq!(
        store.secret("lastfm_session_key").unwrap(),
        "example-session"
    );
    assert_eq!(store.secret("listenbrainz_token").unwrap(), "example-token");
    assert!(store.secret("lastfm_api_secret").unwrap().is_empty());
    assert!(
        !fs::read_to_string(dst.join("config-v6.json"))
            .unwrap()
            .contains("example-")
    );
}

#[test]
fn replacing_a_preview_is_explicit_and_never_resurrects_cleared_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("v5");
    let dst = dir.path().join("v6");
    fs::create_dir(&src).unwrap();
    let source = json!({
        "setup_wizard_seen":true,"privacy_private_session":true,"privacy_blocked_keywords":"podcast",
        "listenbrainz_enabled":true,"lastfm_enabled":true,"lastfm_username":"example",
        "amazon_music_link_region":".DE","discord_status_display":" TRACK ",
        "track_mappings":{"song|artist":{"title":"Title","duration":180}},
        "custom_albums":[{"album":"Album","aliases":["Deluxe"],"art_url":"https://example.com/art"}],
        "_revision":67,"listenbrainz_token":"dummy-lb","lastfm_session_key":"dummy-fm",
        "lastfm_api_secret":"dummy-secret","lastfm_api_key":"custom",
        "amazon_devtools_enabled":false,"unknown":"ignored"
    }).to_string();
    fs::write(src.join("config.json"), &source).unwrap();
    let old = Store::open(dst.clone()).unwrap();
    old.update(0, json!({"animate_echo":false})).unwrap();
    old.save_expanded_sections(&["scrobbling".to_string()].into())
        .unwrap();
    old.set_secret("listenbrainz_token", "preview").unwrap();
    assert_eq!(
        migrate_v5(&src, &dst, false, true),
        Err(MigrationError::Existing)
    );
    migrate_v5(&src, &dst, true, true).unwrap();
    let store = Store::open(dst.clone()).unwrap();
    let current = store.snapshot();
    assert_eq!(current["start_on_startup"], true);
    assert_eq!(current["_revision"], 1);
    assert_eq!(current["privacy_private_session"], true);
    assert_eq!(current["amazon_music_link_region"], "de");
    assert_eq!(current["discord_status_display"], "track");
    assert_eq!(current["animate_echo"], false);
    assert_eq!(current["track_mappings"]["song|artist"]["duration"], 180);
    assert_eq!(current["custom_albums"][0]["aliases"][0], "Deluxe");
    assert!(current.get("unknown").is_none());
    assert!(store.expanded_sections().unwrap().contains("scrobbling"));
    assert!(
        !fs::read_to_string(dst.join("config-v6.json"))
            .unwrap()
            .contains("dummy-")
    );
    assert_eq!(store.secret("listenbrainz_token").unwrap(), "dummy-lb");
    assert_eq!(store.secret("lastfm_session_key").unwrap(), "dummy-fm");
    assert_eq!(store.secret("lastfm_api_secret").unwrap(), "dummy-secret");
    assert_eq!(
        Store::open(dir.path().join("v6.before-v5"))
            .unwrap()
            .secret("listenbrainz_token")
            .unwrap(),
        "preview"
    );
    assert!(store.migration_pending().unwrap());
    store.finish_migration().unwrap();
    store.set_secret("listenbrainz_token", "").unwrap();
    store
        .update(1, json!({"listenbrainz_enabled":false}))
        .unwrap();
    migrate_v5(&src, &dst, true, true).unwrap();
    assert!(store.secret("listenbrainz_token").unwrap().is_empty());
    assert_eq!(store.snapshot()["listenbrainz_enabled"], false);
    assert!(!store.migration_pending().unwrap());
    assert_eq!(fs::read_to_string(src.join("config.json")).unwrap(), source);
}

#[test]
fn bad_input_or_locked_source_never_changes_the_live_profile() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("v5");
    let dst = dir.path().join("v6");
    fs::create_dir(&src).unwrap();
    let store = Store::open(dst.clone()).unwrap();
    let original = store
        .update(0, json!({"privacy_private_session":true}))
        .unwrap();
    store.set_secret("lastfm_session_key", "preview").unwrap();
    let config = src.join("config.json");
    fs::write(&config, r#"{"privacy_private_session":"bad"}"#).unwrap();
    assert_eq!(
        migrate_v5(&src, &dst, true, false),
        Err(MigrationError::Source)
    );
    fs::write(&config, r#"{"show_paused":true}"#).unwrap();
    fs::write(
        src.join("secrets.dpapi.json"),
        r#"{"lastfm_session_key":"dpapi:AAAA"}"#,
    )
    .unwrap();
    let lock = fs::File::create(src.join("config.json.lock")).unwrap();
    lock.lock().unwrap();
    assert_eq!(
        migrate_v5(&src, &dst, true, false),
        Err(MigrationError::Busy)
    );
    drop(lock);
    assert_eq!(
        migrate_v5(&src, &dst, true, false),
        Err(MigrationError::Credentials)
    );
    assert_eq!(store.snapshot(), original);
    assert_eq!(store.secret("lastfm_session_key").unwrap(), "preview");
    assert!(!dst.join("migrated-v5").exists());
    assert!(!dir.path().join("v6.before-v5").exists());
}

#[test]
fn interrupted_swap_recovers_without_ever_restoring_a_retired_backup() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("v6");
    let swap = dir.path().join("v6.v5-swap");
    let backup = dir.path().join("v6.before-v5");
    fs::create_dir(&swap).unwrap();
    recover_profile(&live).unwrap();
    assert!(live.is_dir());
    fs::rename(&live, &swap).unwrap();
    fs::create_dir(&live).unwrap();
    recover_profile(&live).unwrap();
    assert!(backup.is_dir());
    fs::remove_dir(&live).unwrap();
    recover_profile(&live).unwrap();
    assert!(!live.exists());
}
