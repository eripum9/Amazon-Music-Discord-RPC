// MIT License - Copyright (c) 2026 eripum9
//! Native Windows trust checks. An executable name or launch PID alone is never sufficient.
use quick_xml::{Reader, events::Event};
use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows::{
    Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::Shell::{AO_NONE, ApplicationActivationManager, IApplicationActivationManager},
    },
    core::HSTRING,
};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, WAIT_TIMEOUT},
    NetworkManagement::IpHelper::*,
    Networking::WinSock::{AF_INET, AF_INET6},
    Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
    System::Threading::*,
};

const FAMILY: &str = "AmazonMobileLLC.AmazonMusic_kc6t79cpj4tp0";
const APP_ID: &str = "AmazonMobileLLC.AmazonMusic";
const EXES: [&str; 2] = ["amazon music.exe", "amazonmusic.exe"];

fn package_name(name: &str) -> bool {
    let parts: Vec<_> = name.split('_').collect();
    let [app, version, arch, resource, publisher] = parts.as_slice() else {
        return false;
    };
    app.eq_ignore_ascii_case(APP_ID)
        && publisher.eq_ignore_ascii_case("kc6t79cpj4tp0")
        && version.split('.').count() == 4
        && version
            .split('.')
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        && matches!(
            arch.to_ascii_lowercase().as_str(),
            "x86" | "x64" | "arm" | "arm64" | "neutral"
        )
        && resource.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn local(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && &bytes[1..3] == b":\\"
        && !path.chars().any(char::is_control)
        && !path[3..].contains(['/', ':'])
        && path[3..]
            .split('\\')
            .all(|part| !part.is_empty() && !part.ends_with(['.', ' ']))
}

fn executable(path: &str) -> bool {
    local(path)
        && EXES.iter().any(|e| {
            path.rsplit('\\')
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(e))
        })
}

fn desktop_match(image: &str, launcher: &str) -> bool {
    executable(image)
        && image.eq_ignore_ascii_case(&launcher.replace('/', "\\"))
        && image.rsplit('\\').nth(1).is_some_and(|p| {
            p.eq_ignore_ascii_case("amazon music") || p.eq_ignore_ascii_case("amazonmusic")
        })
}

fn store_root(root: &str, full: &str) -> bool {
    let mut parts = root.rsplit('\\');
    local(root)
        && package_name(full)
        && parts.next().is_some_and(|p| p.eq_ignore_ascii_case(full))
        && parts
            .next()
            .is_some_and(|p| p.eq_ignore_ascii_case("WindowsApps"))
}

fn registered_root(full: &str) -> Option<String> {
    if !package_name(full) {
        return None;
    }
    let name: Vec<_> = full.encode_utf16().chain([0]).collect();
    let mut buffer = vec![0u16; 32768];
    let mut len = buffer.len() as u32;
    // SAFETY: NUL-terminated package name and writable UTF-16 storage of the supplied length.
    if unsafe { GetPackagePathByFullName(name.as_ptr(), &mut len, buffer.as_mut_ptr()) }
        != ERROR_SUCCESS
    {
        return None;
    }
    let root = String::from_utf16(buffer.get(..len.checked_sub(1)? as usize)?).ok()?;
    store_root(&root, full).then_some(root)
}

fn trusted(image: &str, launcher: &str) -> bool {
    if !executable(image) || !Path::new(image).is_file() {
        return false;
    }
    if let Some(full) = image.split('\\').find(|s| package_name(s)) {
        return registered_root(full).is_some_and(|root| {
            image
                .get(..root.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(&root))
                && image.as_bytes().get(root.len()) == Some(&b'\\')
        });
    }
    desktop_match(image, launcher)
}

fn table(family: u16, class: TCP_TABLE_CLASS) -> Option<Vec<u32>> {
    let mut data = Vec::<u32>::new();
    for _ in 0..4 {
        let mut size = (data.len() * 4) as u32;
        let buffer = if data.is_empty() {
            std::ptr::null_mut()
        } else {
            data.as_mut_ptr().cast()
        };
        // SAFETY: DWORD-aligned buffer of exactly size bytes, or null on the sizing call.
        let result = unsafe { GetExtendedTcpTable(buffer, &mut size, 0, family.into(), class, 0) };
        match result {
            ERROR_INSUFFICIENT_BUFFER
                if size as usize > data.len() * 4 && size <= 16 * 1024 * 1024 =>
            {
                data.resize(size.div_ceil(4) as usize, 0)
            }
            ERROR_SUCCESS if size >= 4 && size as usize <= data.len() * 4 => {
                data.truncate(size as usize / 4);
                return Some(data);
            }
            _ => return None,
        }
    }
    None
}

fn rows(table: &[u32], width: usize) -> Option<impl Iterator<Item = &[u32]>> {
    let (&n, data) = table.split_first()?;
    if n > 131072 {
        return None;
    }
    Some(data.get(..n as usize * width)?.chunks_exact(width))
}

fn listeners(port: u16) -> Option<BTreeSet<u32>> {
    let ipv4 = table(AF_INET, TCP_TABLE_OWNER_PID_LISTENER)?;
    let ipv6 = table(AF_INET6, TCP_TABLE_OWNER_PID_LISTENER)?;
    listener_pids(port, &ipv4, &ipv6)
}

fn listener_pids(port: u16, ipv4: &[u32], ipv6: &[u32]) -> Option<BTreeSet<u32>> {
    let mut pids = BTreeSet::new();
    // Both Win32 row layouts end with the PID. The local port is network-order
    // in the third IPv4 DWORD, or the sixth DWORD after the IPv6 address and scope.
    for (data, width, port_index) in [
        (ipv4, size_of::<MIB_TCPROW_OWNER_PID>() / 4, 2),
        (ipv6, size_of::<MIB_TCP6ROW_OWNER_PID>() / 4, 5),
    ] {
        for row in rows(data, width)? {
            if u16::from_be(row[port_index] as u16) == port {
                let pid = row[width - 1];
                pids.insert(pid);
                if pid == 0 || pids.len() > 128 {
                    return None;
                }
            }
        }
    }
    Some(pids)
}

pub struct Owners {
    port: u16,
    pids: BTreeSet<u32>,
    handles: Vec<OwnedHandle>,
}

impl Owners {
    pub fn acquire(port: u16, launcher: &str) -> Option<Self> {
        let pids = listeners(port)?;
        if pids.is_empty() {
            return None;
        }
        let mut handles = Vec::new();
        for &pid in &pids {
            // SAFETY: No borrowed pointers. Retain the handles through the second snapshot
            // and the full WebSocket lifetime so a recycled PID cannot keep our trust.
            let handle = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                    0,
                    pid,
                )
            };
            if handle.is_null() {
                return None;
            }
            // SAFETY: OpenProcess returned a fresh, non-null process handle.
            let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
            let mut buffer = vec![0u16; 32768];
            let mut len = buffer.len() as u32;
            // SAFETY: live process handle and writable buffer sized in UTF-16 units.
            if unsafe {
                QueryFullProcessImageNameW(handle.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut len)
            } == 0
            {
                return None;
            }
            let image = String::from_utf16(buffer.get(..len as usize)?).ok()?;
            if !trusted(&image, launcher) {
                return None;
            }
            handles.push(handle);
        }
        let owners = Self {
            port,
            pids,
            handles,
        };
        owners.valid().then_some(owners)
    }

    pub fn valid(&self) -> bool {
        listeners(self.port).as_ref() == Some(&self.pids)
            && self.handles.iter().all(|h| {
                // SAFETY: the owned process handle remains open until this method returns.
                unsafe { WaitForSingleObject(h.as_raw_handle(), 0) == WAIT_TIMEOUT }
            })
    }

    // Verify the actual server half of our new loopback connection before sending CDP.
    pub fn accepts(&self, client: u16) -> Option<()> {
        let data = table(AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS)?;
        (self.pids.contains(&peer_pid(&data, self.port, client)?) && self.valid()).then_some(())
    }
}

fn peer_pid(data: &[u32], port: u16, client: u16) -> Option<u32> {
    let localhost = u32::from_ne_bytes([127, 0, 0, 1]);
    let mut matches = rows(data, size_of::<MIB_TCPROW_OWNER_PID>() / 4)?.filter(|r| {
        r[0] == MIB_TCP_STATE_ESTAB as u32
            && r[1] == localhost
            && u16::from_be(r[2] as u16) == port
            && r[3] == localhost
            && u16::from_be(r[4] as u16) == client
    });
    let pid = matches.next()?[5];
    (matches.next().is_none() && pid != 0).then_some(pid)
}

fn manifest_exe(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) | Event::Empty(tag) if tag.local_name().as_ref() == "Application" => {
                let attr = tag.try_get_attribute("Executable").ok()??;
                let exe = attr
                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                    .ok()?
                    .replace('/', "\\");
                if executable(&format!("C:\\{exe}")) {
                    return Some(exe);
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

fn package_exe(root: &str) -> Option<PathBuf> {
    let path = Path::new(root);
    let mut xml = String::new();
    let manifest = File::open(path.join("AppxManifest.xml"))
        .ok()
        .and_then(|f| f.take(1024 * 1024).read_to_string(&mut xml).ok())
        .and_then(|_| manifest_exe(&xml));
    manifest
        .as_deref()
        .into_iter()
        .chain(EXES)
        .map(|name| path.join(name))
        .find(|p| p.is_file())
}

fn installed() -> Option<PathBuf> {
    let family: Vec<_> = FAMILY.encode_utf16().chain([0]).collect();
    let mut buffer = vec![0u16; 32768];
    let mut names = [std::ptr::null_mut(); 128];
    let mut chars = buffer.len() as u32;
    let mut count = names.len() as u32;
    // SAFETY: both output arrays are bounded by their respective count parameters.
    if unsafe {
        GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut chars,
            buffer.as_mut_ptr(),
        )
    } != ERROR_SUCCESS
    {
        return None;
    }
    for ptr in names.get(..count as usize)? {
        let offset = (*ptr as usize).checked_sub(buffer.as_ptr() as usize)? / 2;
        let tail = buffer.get(offset..)?;
        let full = String::from_utf16(&tail[..tail.iter().position(|&n| n == 0)?]).ok()?;
        if let Some(root) = registered_root(&full)
            && let Some(exe) = package_exe(&root)
        {
            return Some(exe);
        }
    }
    None
}

fn activate_store(argument: &str) -> windows::core::Result<()> {
    // Balance only our own COM initialization. Drop the interface on this worker
    // before leaving the apartment, including when activation fails.
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if init != RPC_E_CHANGED_MODE {
            init.ok()?;
        }
        let result = CoCreateInstance::<_, IApplicationActivationManager>(
            &ApplicationActivationManager,
            None,
            CLSCTX_INPROC_SERVER,
        )
        .and_then(|manager| {
            manager.ActivateApplication(
                &HSTRING::from(format!("{FAMILY}!{APP_ID}")),
                &HSTRING::from(argument),
                AO_NONE,
            )
        });
        if init.is_ok() {
            CoUninitialize();
        }
        result.map(|_| ())
    }
}

fn launch_result(
    direct: std::io::Result<()>,
    store: bool,
    activate: impl FnOnce() -> windows::core::Result<()>,
) -> Result<(), String> {
    let Err(error) = direct else { return Ok(()) };
    if !store {
        return Err(format!("Amazon Music launch failed: {error}"));
    }
    activate().map_err(|e| {
        format!(
            "Amazon Music launch failed: {error}. Store activation failed ({:#010x}).",
            e.code().0
        )
    })
}

pub fn launch(launcher: &str, port: u16, reservation: std::net::TcpListener) -> Result<(), String> {
    let automatic =
        launcher.is_empty() || launcher.eq_ignore_ascii_case(&format!("{FAMILY}!{APP_ID}"));
    let (path, store) = if automatic {
        (
            installed().ok_or("Amazon Music Store installation could not be verified")?,
            true,
        )
    } else {
        let image = launcher.replace('/', "\\");
        if !trusted(&image, launcher) {
            return Err("Unverified Amazon Music launcher override".into());
        }
        let store = image.split('\\').any(package_name);
        (PathBuf::from(image), store)
    };
    let argument = format!("--remote-debugging-port={port}");
    drop(reservation);
    let direct = Command::new(&path)
        .arg(&argument)
        .current_dir(path.parent().ok_or("Invalid Amazon Music installation")?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ());
    // Some Store installs reject CreateProcess, while others ignore activation
    // arguments. Only retry a failed spawn, never an already running process.
    launch_result(direct, store, || activate_store(&argument))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_failed_store_spawn_uses_activation() {
        let denied = || Err(std::io::Error::from_raw_os_error(5));
        launch_result(Ok(()), true, || panic!("duplicate launch")).unwrap();
        assert!(launch_result(denied(), false, || panic!("desktop override")).is_err());
        launch_result(denied(), true, || Ok(())).unwrap();
        let error = launch_result(denied(), true, || {
            Err(windows::core::Error::from_hresult(
                windows::Win32::Foundation::E_ACCESSDENIED,
            ))
        })
        .unwrap_err();
        assert!(error.contains("0x80070005"));
    }
    #[test]
    fn exact_package_and_directory() {
        let full = "AmazonMobileLLC.AmazonMusic_9.5.2.0_x86__kc6t79cpj4tp0";
        let root = format!(r"C:\Program Files\WindowsApps\{full}");
        assert!(store_root(&root, full));
        for invalid in [
            full.replace("x86", "fake"),
            full.replace("9.5.2", "9"),
            full.replace("kc6", "abc"),
            format!("Fake{full}"),
        ] {
            assert!(!package_name(&invalid))
        }
        assert!(!store_root(&root.replace("WindowsApps", "Downloads"), full));
        assert!(!store_root(&root.replace("9.5", "9.4"), full));
        assert!(!store_root(&root.replace("C:", r"\\server"), full));
    }

    #[test]
    fn exact_desktop_path_and_safe_manifest() {
        let path = r"C:\Amazon Music\Amazon Music.exe";
        assert!(desktop_match(path, &path.to_lowercase()));
        assert!(!desktop_match(path, ""));
        assert!(!desktop_match(path, r"D:\Amazon Music\Amazon Music.exe"));
        assert!(!desktop_match(
            r"C:\Temp\Amazon Music.exe",
            r"C:\Temp\Amazon Music.exe"
        ));
        for bad in [
            r"..\Amazon Music.exe",
            r"C:\Amazon Music.exe",
            r"\\host\Amazon Music.exe",
            r"app\Amazon Music Helper.exe",
            r"app\..\Amazon Music.exe",
            r"app/&#46;&#46;/Amazon Music.exe",
        ] {
            assert!(manifest_exe(&format!(r#"<Application Executable="{bad}"/>"#)).is_none());
        }
        assert_eq!(
            manifest_exe(r#"<Application Executable="app\Amazon Music.exe"/>"#).as_deref(),
            Some(r"app\Amazon Music.exe")
        );
        assert_eq!(
            manifest_exe(r#"<m:Application xmlns:m="urn:test" Executable="app/Amazon&#32;Music.exe"></m:Application>"#).as_deref(),
            Some(r"app\Amazon Music.exe")
        );
    }

    #[test]
    fn bounded_tcp_tables() {
        assert!(rows(&[1, 2, 3], 6).is_none());
        assert!(rows(&[u32::MAX], 6).is_none());
        assert_eq!(rows(&[1, 2, 3, 4, 5, 6, 7], 6).unwrap().count(), 1);
    }

    #[test]
    fn both_address_families_must_be_accounted_for() {
        let port = 52856u16;
        let v4 = [1, 2, 0, port.to_be() as u32, 0, 0, 41];
        let mut v6 = [0; 1 + size_of::<MIB_TCP6ROW_OWNER_PID>() / 4];
        v6[0] = 1;
        v6[6] = port.to_be() as u32;
        v6[13] = 2;
        v6[14] = 42;
        let expected = listener_pids(port, &v4, &v6).unwrap();
        assert_eq!(expected, BTreeSet::from([41, 42]));
        assert_ne!(listener_pids(port, &v4, &[0]).unwrap(), expected);
        assert!(listener_pids(port, &v4, &v6[..14]).is_none());
        v6[14] = 0;
        assert!(listener_pids(port, &v4, &v6).is_none());
        assert!(listener_pids(port + 1, &v4, &v6).unwrap().is_empty());
    }

    #[test]
    fn connected_peer_must_be_unique_and_loopback() {
        let ip = u32::from_ne_bytes([127, 0, 0, 1]);
        let row = [
            5,
            ip,
            52856u16.to_be() as u32,
            ip,
            52001u16.to_be() as u32,
            41,
        ];
        let mut table = vec![1];
        table.extend(row);
        assert_eq!(peer_pid(&table, 52856, 52001), Some(41));
        assert_eq!(peer_pid(&table, 52856, 52002), None);
        table[2] = 0;
        assert_eq!(peer_pid(&table, 52856, 52001), None);
        table[2] = ip;
        table[0] = 2;
        table.extend(row);
        assert_eq!(peer_pid(&table, 52856, 52001), None);
    }
}
