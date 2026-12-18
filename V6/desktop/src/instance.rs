// MIT License - Copyright (c) 2026 eripum9
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::Threading::{
            CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForMultipleObjects,
        },
    },
    core::{HSTRING, w},
};

const MODES: &[&str] = &[
    "quit",
    "settings",
    "diagnostics",
    "picker",
    "drawer",
    "launch",
    "wizard",
];

pub fn mode(args: &[String]) -> &'static str {
    for s in args {
        return match s.as_str() {
            "--settings" => "settings",
            "--wizard" => "wizard",
            "--diagnostics" | "--console" => "diagnostics",
            "--picker" => "picker",
            "--tray" => "drawer",
            "--quit" => "quit",
            "--startup" => "startup",
            "--launch-amazon-devtools" => "launch",
            _ => continue,
        };
    }
    "default"
}

pub struct Instance {
    _lock: OwnedHandle,
    events: Vec<OwnedHandle>,
}
pub fn claim(mode: &str) -> windows::core::Result<Option<Instance>> {
    // Open all command events before competing for the mutex. A second launch
    // can signal the winner even while its tray is still being initialized.
    let mut events = vec![];
    for name in MODES {
        let name = HSTRING::from(format!(r"Local\AmazonMusicRPC.v6.{name}"));
        let event = unsafe { CreateEventW(None, false, false, &name)? };
        events.push(unsafe { OwnedHandle::from_raw_handle(event.0) });
    }
    unsafe {
        let lock = CreateMutexW(None, false, w!("Local\\AmazonMusicRPC.v6.instance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS || mode == "quit" {
            CloseHandle(lock)?;
            let mode = if mode == "default" { "settings" } else { mode };
            if let Some(i) = MODES.iter().position(|k| *k == mode) {
                SetEvent(HANDLE(events[i].as_raw_handle()))?;
            }
            return Ok(None);
        }
        Ok(Some(Instance {
            _lock: OwnedHandle::from_raw_handle(lock.0),
            events,
        }))
    }
}
impl Instance {
    pub fn listen(&self) -> std::io::Result<()> {
        let events = self
            .events
            .iter()
            .map(|e| e.try_clone())
            .collect::<Result<Vec<_>, _>>()?;
        std::thread::Builder::new()
            .name("window-requests".into())
            .spawn(move || {
                let handles: Vec<_> = events.iter().map(|e| HANDLE(e.as_raw_handle())).collect();
                loop {
                    let result = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                    let Some(mode) = MODES.get(result.0 as usize) else {
                        break;
                    };
                    crate::native::route(mode);
                    if *mode == "quit" {
                        break;
                    }
                }
            })?;
        Ok(())
    }
}
