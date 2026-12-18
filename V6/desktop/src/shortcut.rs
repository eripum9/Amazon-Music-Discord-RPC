// MIT License - Copyright (c) 2026 eripum9
use ::windows::{
    Win32::{
        System::Com::CoTaskMemFree,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile,
        },
        UI::Shell::{
            FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
        },
    },
    core::{Interface, PCWSTR},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const NAME: &str = "Amazon Music (RPC v6).lnk";
const ARGS: &str = "--launch-amazon-devtools";
static NEXT: AtomicU64 = AtomicU64::new(0);

pub fn path() -> Result<PathBuf, String> {
    unsafe {
        let value = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)
            .map_err(|_| "Could not locate the current user's Start menu".to_string())?;
        let result = value
            .to_string()
            .map(PathBuf::from)
            .map(|p| p.join(NAME))
            .map_err(|_| "Invalid Start menu path".to_string());
        CoTaskMemFree(Some(value.0.cast()));
        result
    }
}

pub fn set(install: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|_| "Could not locate the executable".to_string())?;
    set_at(&path()?, &exe, install)
}

fn record_path(path: &Path) -> PathBuf {
    path.with_extension("lnk.amrpc-v6-owner")
}

fn regular_bytes(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("Could not inspect shortcut".into()),
        Ok(m) if !m.file_type().is_file() => {
            Err("Shortcut or ownership record is not a regular file".into())
        }
        Ok(_) => fs::read(path)
            .map(Some)
            .map_err(|_| "Could not read shortcut".into()),
    }
}

pub(crate) fn set_at(path: &Path, exe: &Path, install: bool) -> Result<(), String> {
    let record = record_path(path);
    let link = regular_bytes(path)?;
    let owner = regular_bytes(&record)?;
    match (link, owner) {
        (Some(a), Some(b)) if a == b => {
            if !install {
                fs::remove_file(path).map_err(|_| "Could not remove shortcut".to_string())?;
                fs::remove_file(record)
                    .map_err(|_| "Could not remove ownership record".to_string())?;
            }
            return Ok(());
        }
        (None, None) if !install => return Ok(()),
        (None, None) => {}
        _ => return Err("Shortcut or ownership record was modified; leaving it untouched".into()),
    }
    let parent = path.parent().ok_or("Invalid shortcut path")?;
    fs::create_dir_all(parent).map_err(|_| "Could not create Start menu directory")?;
    let temp = TempDir::new(parent)?;
    let staged = temp.0.join(NAME);
    create_link(&staged, exe)?;
    let bytes = fs::read(&staged).map_err(|_| "Could not read staged shortcut")?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&record)
        .map_err(|_| "Could not create shortcut ownership record")?;
    if file.write_all(&bytes).is_err() {
        drop(file);
        let _ = fs::remove_file(&record);
        return Err("Could not write shortcut ownership record".into());
    }
    drop(file);
    if fs::hard_link(&staged, path).is_err() {
        let _ = fs::remove_file(&record);
        return Err("Could not install shortcut; existing files were preserved".into());
    }
    Ok(())
}

struct TempDir(PathBuf);
impl TempDir {
    fn new(parent: &Path) -> Result<Self, String> {
        for _ in 0..100 {
            let p = parent.join(format!(
                ".amrpc-v6-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&p) {
                Ok(()) => return Ok(Self(p)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err("Could not stage shortcut".into()),
            }
        }
        Err("Could not stage shortcut".into())
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn create_link(path: &Path, exe: &Path) -> Result<(), String> {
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
        let initialized = hr.is_ok();
        if !initialized && hr.0 as u32 != 0x80010106 {
            return Err("Could not initialize COM".into());
        }
        let _com = Com(initialized);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|_| "Could not create shell link")?;
        link.SetPath(PCWSTR(wide(exe.as_os_str()).as_ptr()))
            .map_err(|_| "Could not set shortcut target")?;
        link.SetArguments(PCWSTR(wide(ARGS.as_ref()).as_ptr()))
            .map_err(|_| "Could not set shortcut arguments")?;
        let persist: IPersistFile = link.cast().map_err(|_| "Could not save shell link")?;
        persist
            .Save(PCWSTR(wide(path.as_os_str()).as_ptr()), true)
            .map_err(|_| "Could not save shell link")?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "shortcut_tests.rs"]
mod tests;
