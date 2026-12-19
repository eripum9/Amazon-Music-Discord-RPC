// MIT License - Copyright (c) 2026 eripum9
//! Exit codes are consumed by tools/native.nsi. No credentials enter NSIS or argv.
use amrpc_config::{MigrationError, Store};
use std::{
    io,
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
    },
    core::w,
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const BUSY: i32 = 10;
const SOURCE: i32 = 11;
const CREDENTIALS: i32 = 12;
const PROFILE: i32 = 13;
const EXISTING: i32 = 14;
const STARTUP: i32 = 15;
const SHORTCUT: i32 = 16;
const LEGACY_RUN: &str = "AmazonMusicRPC";

pub fn profile() -> io::Result<PathBuf> {
    let dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("Missing APPDATA"))?;
    Ok(dir.join("dev.eripum9.amazonmusicrpc.v6"))
}

fn legacy_startup(run: &RegKey) -> Result<Option<String>, i32> {
    let command: String = match run.get_value(LEGACY_RUN) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(STARTUP),
    };
    let path = command
        .trim()
        .strip_suffix(" --startup")
        .unwrap_or(command.trim())
        .trim_matches('"');
    let exe = Path::new(path);
    if !exe.is_absolute()
        || !exe
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("AmazonMusicRPC.exe"))
    {
        return Err(STARTUP);
    }
    Ok(Some(command))
}

fn handoff(run: &RegKey, old: Option<String>, config: &serde_json::Value) -> Result<(), i32> {
    if old.is_some() && config["start_on_startup"] != true {
        return Err(STARTUP);
    }
    crate::bridge::write_startup(run, config).map_err(|_| STARTUP)?;
    if old.is_some() {
        if legacy_startup(run)? != old {
            return Err(STARTUP);
        }
        run.delete_value(LEGACY_RUN).map_err(|_| STARTUP)?;
    }
    Ok(())
}

pub fn guard() -> Result<(crate::instance::Instance, OwnedHandle), i32> {
    let _v6 = crate::instance::claim("migration")
        .map_err(|_| BUSY)?
        .ok_or(BUSY)?;
    let _v5 = unsafe {
        let handle =
            CreateMutexW(None, false, w!("AmazonMusicRPC_SingleInstance")).map_err(|_| BUSY)?;
        let busy = GetLastError() == ERROR_ALREADY_EXISTS;
        let guard = OwnedHandle::from_raw_handle(handle.0);
        if busy {
            return Err(BUSY);
        }
        guard
    };
    Ok((_v6, _v5))
}

pub fn run(replace: bool) -> Result<i32, i32> {
    let _guard = guard()?;
    let profile = profile().map_err(|_| PROFILE)?;
    let run = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|_| STARTUP)?
        .0;
    let link = crate::shortcut::path().map_err(|_| SHORTCUT)?;
    migrate(profile, &run, &link, replace)
}

fn migrate(profile: PathBuf, run: &RegKey, link: &Path, replace: bool) -> Result<i32, i32> {
    let root = profile.parent().ok_or(PROFILE)?;
    let old = legacy_startup(run)?;
    amrpc_config::migrate_v5(
        &root.join("AmazonMusicRPC"),
        &profile,
        replace,
        old.is_some(),
    )
    .map_err(|e| match e {
        MigrationError::Busy => BUSY,
        MigrationError::Source => SOURCE,
        MigrationError::Credentials => CREDENTIALS,
        MigrationError::Destination => PROFILE,
        MigrationError::Existing => EXISTING,
    })?;
    let store = Store::open(profile).map_err(|_| PROFILE)?;
    if store.migration_pending().map_err(|_| PROFILE)? {
        let programs = link.parent().ok_or(SHORTCUT)?.join("Amazon Music RPC");
        if !link.exists()
            && [
                "Amazon Music Metadata.lnk",
                "Amazon Music Beta Metadata.lnk",
            ]
            .iter()
            .any(|name| programs.join(name).is_file())
        {
            let exe = std::env::current_exe().map_err(|_| SHORTCUT)?;
            crate::shortcut::set_at(link, &exe, true).map_err(|_| SHORTCUT)?;
        }
        let config = store.snapshot();
        let missing_fm = config["lastfm_enabled"] == true
            && (store
                .secret("lastfm_session_key")
                .map_err(|_| CREDENTIALS)?
                .trim()
                .is_empty()
                || crate::lastfm::secret(&store, &config).is_err());
        let missing_lb = config["listenbrainz_enabled"] == true
            && store
                .secret("listenbrainz_token")
                .map_err(|_| CREDENTIALS)?
                .trim()
                .is_empty();
        handoff(run, old, &config)?;
        store.finish_migration().map_err(|_| PROFILE)?;
        return Ok(match (missing_fm, missing_lb) {
            (true, false) => 21,
            (false, true) => 22,
            (true, true) => 23,
            _ => 0,
        });
    }
    Ok(0)
}

#[test]
fn installer_handoff_uses_a_separate_registry_key_and_start_menu() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = root.join("AmazonMusicRPC");
    let dst = root.join("v6");
    let programs = root.join("Programs");
    let shortcut = programs.join("Amazon Music (RPC v6).lnk");
    fs::create_dir(&src).unwrap();
    fs::create_dir_all(programs.join("Amazon Music RPC")).unwrap();
    let v5_link = programs.join(r"Amazon Music RPC\Amazon Music Metadata.lnk");
    fs::write(&v5_link, b"example").unwrap();
    fs::write(
        src.join("config.json"),
        r#"{"start_on_startup":false,"start_minimized":false,"show_paused":true,"lastfm_enabled":true,"listenbrainz_enabled":true}"#,
    )
    .unwrap();

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = format!(
        r"Software\AMRPC-test-{}",
        root.file_name().unwrap().to_string_lossy()
    );
    let (run, _) = hkcu.create_subkey(&path).unwrap();
    run.set_value(LEGACY_RUN, &"unrecognized.exe").unwrap();
    assert_eq!(migrate(dst.clone(), &run, &shortcut, false), Err(STARTUP));
    assert!(!dst.exists());
    run.set_value(
        LEGACY_RUN,
        &r#""C:\Apps\Amazon Music RPC\AmazonMusicRPC.exe" --startup"#,
    )
    .unwrap();
    assert_eq!(migrate(dst.clone(), &run, &shortcut, false), Ok(23));
    let store = Store::open(dst.clone()).unwrap();
    assert!(!store.migration_pending().unwrap());
    assert_eq!(store.snapshot()["start_on_startup"], true);
    assert_eq!(legacy_startup(&run).unwrap(), None);
    let command: String = run.get_value("AmazonMusicRPCv6").unwrap();
    assert!(command.ends_with("\" --settings"));
    assert!(shortcut.is_file());
    assert_eq!(fs::read(v5_link).unwrap(), b"example");
    run.delete_value("AmazonMusicRPCv6").unwrap();
    migrate(dst, &run, &shortcut, false).unwrap();
    assert!(run.get_raw_value("AmazonMusicRPCv6").is_err());
    drop(run);
    hkcu.delete_subkey(path).unwrap();
}
