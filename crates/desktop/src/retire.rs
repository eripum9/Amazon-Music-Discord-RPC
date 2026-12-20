// MIT License - Copyright (c) 2026 eripum9
//! v5 cleanup after successful profile and startup migration.
//! Exit codes: 10 busy, 11 migration incomplete, 12 invalid installation,
//! 13 registry error, 14 filesystem error, 15 shortcut inspection error.
use std::{
    fs, io,
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_NAME_NORMALIZED,
            FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FileDispositionInfo, GetFinalPathNameByHandleW,
            GetLongPathNameW, SetFileInformationByHandle,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW,
            KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
        },
    },
    core::{Interface, PCWSTR},
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE},
};

const MIGRATION: i32 = 11;
const INSTALL: i32 = 12;
const REGISTRY: i32 = 13;
const FILES: i32 = 14;
const SHORTCUT: i32 = 15;
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F2B3A1E-4C5D-6E7F-8A9B-0C1D2E3F4A5B}_is1";
const APP: &str = "AmazonMusicRPC.exe";
const UNINS: &str = "unins000.exe";
const FILE_NAMES: &[&str] = &[
    APP,
    "icon.png",
    "icon.ico",
    UNINS,
    "unins000.dat",
    "unins000.msg",
];

fn validate_migration_and_was_retired(profile: &Path) -> Result<bool, i32> {
    checked_ancestors(profile).map_err(|_| MIGRATION)?;
    let retired = profile.join("retired-v5");
    let previously_retired = exists(&retired).map_err(|_| MIGRATION)?;
    if previously_retired && !regular(&retired).map_err(|_| MIGRATION)? {
        return Err(MIGRATION);
    }
    if !regular(&profile.join("migrated-v5")).map_err(|_| MIGRATION)?
        || fs::read(profile.join("migrated-v5")).map_err(|_| MIGRATION)? != b"1"
        || exists(&profile.join("startup-v5.pending")).map_err(|_| MIGRATION)?
        || !regular(&profile.join("config-v6.json")).map_err(|_| MIGRATION)?
        || amrpc_config::Store::open(profile.to_owned()).is_err()
    {
        return Err(MIGRATION);
    }
    Ok(previously_retired)
}

fn legacy_startup(
    run: &RegKey,
    install: &Path,
    previously_retired: bool,
) -> Result<Option<String>, i32> {
    let command: String = match run.get_value("AmazonMusicRPC") {
        Ok(value) => value,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(MIGRATION),
    };
    let expected = format!("\"{}\" --startup", install.join(APP).display());
    if !previously_retired || !command.eq_ignore_ascii_case(&expected) {
        return Err(MIGRATION);
    }
    Ok(Some(command))
}

pub fn run() -> Result<(), i32> {
    let _guard = crate::migration::guard()?;
    let profile = crate::migration::profile().map_err(|_| MIGRATION)?;
    let previously_retired = validate_migration_and_was_retired(&profile)?;
    let local = known_folder(&FOLDERID_LocalAppData)?;
    let install = local.join("Programs").join("Amazon Music RPC");
    let exe = std::env::current_exe().map_err(|_| INSTALL)?;
    if !exe
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("amazon-music-rpc-v6.exe"))
        || exe.parent().is_none_or(|p| same_path(p, &install))
        || !regular(&exe).map_err(|_| INSTALL)?
    {
        return Err(INSTALL);
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let startup = match hkcu.open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_READ | KEY_WRITE,
    ) {
        Ok(key) => Some(key),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(_) => return Err(REGISTRY),
    };
    let old_startup = match &startup {
        Some(key) => legacy_startup(key, &install, previously_retired)?,
        None => None,
    };
    let current = hkcu
        .open_subkey(
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Amazon Music RPC v6 Native",
        )
        .map_err(|_| INSTALL)?;
    let dir: String = current.get_value("InstallLocation").map_err(|_| INSTALL)?;
    if !same_path(&exe, &Path::new(&dir).join("amazon-music-rpc-v6.exe"))
        || current
            .get_value::<String, _>("DisplayVersion")
            .as_deref()
            .ok()
            != Some(env!("CARGO_PKG_VERSION"))
    {
        return Err(INSTALL);
    }
    let key = match hkcu.open_subkey_with_flags(UNINSTALL, KEY_READ | KEY_WRITE) {
        Ok(k) => k,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(REGISTRY),
    };
    let read = |name| key.get_value::<String, _>(name).map_err(|_| REGISTRY);
    let entry = Registration {
        name: read("DisplayName")?,
        publisher: read("Publisher")?,
        version: read("DisplayVersion")?,
        location: read("InstallLocation")?,
        app_path: read("Inno Setup: App Path")?,
        uninstall: read("UninstallString")?,
    };
    if !entry.matches(&install) {
        return Err(INSTALL);
    }
    let programs = known_folder(&FOLDERID_Programs)?;
    let desktop = known_folder(&FOLDERID_Desktop)?;
    let mut links = Vec::new();
    {
        let group = programs.join("Amazon Music RPC");
        for (name, target, args) in [
            ("Amazon Music RPC.lnk", APP, ""),
            ("Uninstall Amazon Music RPC.lnk", UNINS, ""),
            ("Amazon Music Metadata.lnk", APP, "--launch-amazon-devtools"),
            (
                "Amazon Music Beta Metadata.lnk",
                APP,
                "--launch-amazon-devtools",
            ),
        ] {
            links.push((group.join(name), install.join(target), args));
        }
    }
    links.push((desktop.join("Amazon Music RPC.lnk"), install.join(APP), ""));
    remove_installation(&install, &links)?;
    if old_startup.is_some() {
        let startup = startup.as_ref().ok_or(REGISTRY)?;
        if legacy_startup(startup, &install, previously_retired)? != old_startup {
            return Err(MIGRATION);
        }
        startup
            .delete_value("AmazonMusicRPC")
            .map_err(|_| REGISTRY)?;
    }
    drop(key);
    hkcu.delete_subkey(UNINSTALL).map_err(|_| REGISTRY)?;
    if !previously_retired {
        fs::File::create_new(profile.join("retired-v5")).map_err(|_| FILES)?;
    }
    Ok(())
}

struct Registration {
    name: String,
    publisher: String,
    version: String,
    location: String,
    app_path: String,
    uninstall: String,
}
impl Registration {
    fn matches(&self, install: &Path) -> bool {
        let version = self.version.split('.').collect::<Vec<_>>();
        let version_ok = version.len() >= 2
            && version.len() <= 4
            && version[0] == "5"
            && version
                .iter()
                .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()));
        self.name == "Amazon Music RPC"
            && self.publisher == "PumpgunStudios"
            && version_ok
            && same_path(Path::new(&self.location), install)
            && same_path(Path::new(&self.app_path), install)
            && self.uninstall.len() >= 2
            && self.uninstall.starts_with('"')
            && self.uninstall.ends_with('"')
            && same_path(
                Path::new(&self.uninstall[1..self.uninstall.len() - 1]),
                &install.join(UNINS),
            )
    }
}

// Reject relative, device, UNC, traversal and alternate data stream paths.
fn ordinary(path: &Path) -> bool {
    let mut parts = path.components();
    matches!(parts.next(), Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
        && matches!(parts.next(), Some(Component::RootDir))
        && parts.all(|p| {
            matches!(p, Component::Normal(s) if {
                let s = s.to_string_lossy();
                !s.contains(':') && !s.ends_with('.') && !s.ends_with(' ')
            })
        })
}
fn same_path(a: &Path, b: &Path) -> bool {
    ordinary(a)
        && ordinary(b)
        && a.as_os_str()
            .to_string_lossy()
            .trim_end_matches('\\')
            .eq_ignore_ascii_case(b.as_os_str().to_string_lossy().trim_end_matches('\\'))
}

// Windows may expose TEMP or a user profile through a short directory alias.
// Expand only existing parents, never aliases for the file we intend to remove.
fn long_parent(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    let wide: Vec<u16> = parent.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut buffer = vec![0u16; 32768];
    let len = unsafe { GetLongPathNameW(PCWSTR(wide.as_ptr()), Some(&mut buffer)) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    Some(PathBuf::from(String::from_utf16(&buffer[..len]).ok()?).join(path.file_name()?))
}

fn matches_file(actual: &Path, expected: &Path) -> bool {
    same_path(actual, expected)
        || (ordinary(expected)
            && long_parent(expected).is_some_and(|full| same_path(actual, &full)))
}
fn exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn regular(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) => Ok(m.is_file() && m.file_attributes() & 0x400 == 0),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn checked_ancestors(path: &Path) -> io::Result<()> {
    if !ordinary(path) {
        return Err(io::Error::other("nonlocal path"));
    }
    for p in path.ancestors() {
        match fs::symlink_metadata(p) {
            Ok(m) if m.file_attributes() & 0x400 == 0 => (),
            Ok(_) => return Err(io::Error::other("reparse point")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
// Check the resolved path on the same handle we will mark for deletion.
// Reject junctions, file links, and files being modified before touching any file.
fn pin(path: &Path) -> io::Result<Option<fs::File>> {
    checked_ancestors(path)?;
    let file = match fs::OpenOptions::new()
        .access_mode(DELETE.0 | FILE_READ_ATTRIBUTES.0)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let metadata = file.metadata()?;
    let mut buffer = vec![0u16; 32768];
    let len = unsafe {
        GetFinalPathNameByHandleW(
            HANDLE(file.as_raw_handle()),
            &mut buffer,
            FILE_NAME_NORMALIZED,
        )
    } as usize;
    let resolved = buffer
        .get(..len)
        .and_then(|b| String::from_utf16(b).ok())
        .ok_or_else(|| io::Error::other("invalid path"))?;
    if !metadata.is_file()
        || metadata.file_attributes() & 0x400 != 0
        || !resolved
            .strip_prefix(r"\\?\")
            .is_some_and(|p| matches_file(Path::new(p), path))
    {
        return Err(io::Error::other("unexpected file"));
    }
    Ok(Some(file))
}

fn remove_installation(install: &Path, links: &[(PathBuf, PathBuf, &str)]) -> Result<(), i32> {
    let mut owned = Vec::new();
    for (link, target, args) in links {
        checked_ancestors(link).map_err(|_| SHORTCUT)?;
        if regular(link).map_err(|_| SHORTCUT)? {
            let bytes = fs::read(link).map_err(|_| SHORTCUT)?;
            if shortcut_matches(link, target, args)? {
                let file = pin(link).map_err(|_| SHORTCUT)?.ok_or(SHORTCUT)?;
                if fs::read(link).map_err(|_| SHORTCUT)? != bytes {
                    return Err(SHORTCUT);
                }
                owned.push(file);
            }
        }
    }
    for name in FILE_NAMES {
        if let Some(file) = pin(&install.join(name)).map_err(|_| FILES)? {
            owned.push(file);
        }
    }
    let delete = FILE_DISPOSITION_INFO { DeleteFile: true };
    for file in owned {
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileDispositionInfo,
                (&delete as *const FILE_DISPOSITION_INFO).cast(),
                std::mem::size_of_val(&delete) as u32,
            )
        }
        .map_err(|_| FILES)?;
    }
    Ok(())
}
fn known_folder(id: &windows::core::GUID) -> Result<PathBuf, i32> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|_| SHORTCUT)?;
        let result = p.to_string().map(PathBuf::from).map_err(|_| SHORTCUT);
        CoTaskMemFree(Some(p.0.cast()));
        result
    }
}
fn shortcut_matches(path: &Path, target: &Path, args: &str) -> Result<bool, i32> {
    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() }
            }
        }
    }
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if !hr.is_ok() && hr.0 as u32 != 0x80010106 {
            return Err(SHORTCUT);
        }
        let _com = Com(hr.is_ok());
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|_| SHORTCUT)?;
        let persist: IPersistFile = link.cast().map_err(|_| SHORTCUT)?;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        persist
            .Load(PCWSTR(wide.as_ptr()), STGM_READ)
            .map_err(|_| SHORTCUT)?;
        let mut dest = [0u16; 32768];
        let mut arguments = [0u16; 32768];
        link.GetPath(&mut dest, std::ptr::null_mut(), 0)
            .map_err(|_| SHORTCUT)?;
        link.GetArguments(&mut arguments).map_err(|_| SHORTCUT)?;
        let decode = |buf: &[u16]| {
            String::from_utf16(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
                .map_err(|_| SHORTCUT)
        };
        Ok(matches_file(Path::new(&decode(&dest)?), target) && decode(&arguments)? == args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_cleanup_requires_a_completed_migration_even_on_repeat() {
        let temp = tempfile::tempdir().unwrap();
        let profile = temp.path().join("v6");
        let source = temp.path().join("v5");
        fs::create_dir(&source).unwrap();
        fs::write(
            source.join("config.json"),
            br#"{"privacy_private_session":true}"#,
        )
        .unwrap();
        assert_eq!(validate_migration_and_was_retired(&profile), Err(MIGRATION));
        amrpc_config::migrate_v5(&source, &profile, false, false).unwrap();
        assert_eq!(validate_migration_and_was_retired(&profile), Err(MIGRATION));
        let store = amrpc_config::Store::open(profile.clone()).unwrap();
        store.finish_migration().unwrap();
        assert_eq!(validate_migration_and_was_retired(&profile), Ok(false));
        fs::write(profile.join("retired-v5"), b"").unwrap();
        assert_eq!(validate_migration_and_was_retired(&profile), Ok(true));
        fs::write(profile.join("startup-v5.pending"), b"").unwrap();
        assert_eq!(validate_migration_and_was_retired(&profile), Err(MIGRATION));
        assert!(source.join("config.json").is_file());
        assert_eq!(store.snapshot()["privacy_private_session"], true);
    }
    #[test]
    fn repeat_startup_requires_the_exact_standard_command() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let path = format!(r"Software\AmazonMusicRPCRetireTest-{}", std::process::id());
        let (run, _) = hkcu.create_subkey(&path).unwrap();
        let install = Path::new(r"C:\Users\test\AppData\Local\Programs\Amazon Music RPC");
        let command = format!("\"{}\" --startup", install.join(APP).display());
        assert_eq!(legacy_startup(&run, install, true), Ok(None));
        run.set_value("AmazonMusicRPC", &command).unwrap();
        assert_eq!(
            legacy_startup(&run, install, true),
            Ok(Some(command.clone()))
        );
        assert_eq!(legacy_startup(&run, install, false), Err(MIGRATION));
        run.set_value("AmazonMusicRPC", &format!("{command} --extra"))
            .unwrap();
        assert_eq!(legacy_startup(&run, install, true), Err(MIGRATION));
        run.set_value(
            "AmazonMusicRPC",
            &r#""C:\Other\AmazonMusicRPC.exe" --startup"#,
        )
        .unwrap();
        assert_eq!(legacy_startup(&run, install, true), Err(MIGRATION));
        drop(run);
        hkcu.delete_subkey(&path).unwrap();
    }
    #[test]
    fn registration_requires_exact_identity_and_paths() {
        let root = Path::new(r"C:\Users\test\AppData\Local\Programs\Amazon Music RPC");
        let mut r = Registration {
            name: "Amazon Music RPC".into(),
            publisher: "PumpgunStudios".into(),
            version: "5.1.0".into(),
            location: root.display().to_string(),
            app_path: root.display().to_string(),
            uninstall: format!("\"{}\"", root.join(UNINS).display()),
        };
        assert!(r.matches(root));
        r.version = "6.0.0".into();
        assert!(!r.matches(root));
        r.version = "5.1.0".into();
        r.uninstall.push_str(" /silent");
        assert!(!r.matches(root));
        r.uninstall = format!("\"{}\"", root.join(UNINS).display());
        r.location.push_str(r"\..");
        assert!(!r.matches(root));
    }
    #[test]
    fn fixture_removes_only_known_files() {
        let temp = tempfile::tempdir().unwrap();
        let app = temp.path().join("Amazon Music RPC");
        fs::create_dir(&app).unwrap();
        fs::write(app.join(APP), b"fixture").unwrap();
        fs::write(app.join("other.txt"), b"keep").unwrap();
        remove_installation(&app, &[]).unwrap();
        assert!(!app.join(APP).exists());
        assert_eq!(fs::read(app.join("other.txt")).unwrap(), b"keep");
        remove_installation(&app, &[]).unwrap();
    }
    #[test]
    fn locked_installation_stays_intact() {
        let temp = tempfile::tempdir().unwrap();
        let app = temp.path();
        fs::write(app.join(APP), b"fixture").unwrap();
        fs::write(app.join(UNINS), b"locked").unwrap();
        let _lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(app.join(UNINS))
            .unwrap();
        assert_eq!(remove_installation(app, &[]), Err(FILES));
        assert!(app.join(APP).is_file());
    }
    #[test]
    fn removes_only_shortcuts_with_matching_target_and_arguments() {
        let temp = tempfile::tempdir().unwrap();
        let app = temp.path();
        let exe = app.join(APP);
        fs::write(&exe, b"fixture").unwrap();
        let owned = app.join("owned.lnk");
        let other = app.join("other.lnk");
        crate::shortcut::set_at(&owned, &exe, true).unwrap();
        crate::shortcut::set_at(&other, &exe, true).unwrap();
        remove_installation(
            app,
            &[
                (owned.clone(), exe.clone(), "--launch-amazon-devtools"),
                (other.clone(), exe, ""),
            ],
        )
        .unwrap();
        assert!(!owned.exists());
        assert!(other.is_file());
    }
    #[test]
    fn missing_and_odd_paths_fail_closed() {
        let temp = tempfile::tempdir().unwrap();
        assert!(!regular(&temp.path().join("missing")).unwrap());
        assert!(!ordinary(Path::new(r"C:\a\..\b")));
        assert!(!ordinary(Path::new(r"\\server\share\app")));
        assert!(!ordinary(Path::new(r"C:\app\file:stream")));
    }
}
