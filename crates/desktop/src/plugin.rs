// MIT License - Copyright (c) 2026 eripum9
use ring::digest::{SHA256, digest};
use semver::Version;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    os::windows::fs::MetadataExt,
    path::Path,
};
const ID: &str = "amazon-music-rpc.bridge";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const ICON: &str = "amrpc-echo-v6.png";
const PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/echo.png"));
const SCRIPT: &[u8] = include_bytes!("amazify/plugin.js");
const STYLE: &[u8] = include_bytes!("amazify/style.css");

pub fn sync_installed() -> io::Result<()> {
    if let Some(root) = std::env::var_os("APPDATA")
        && Path::new(&root).is_absolute()
    {
        sync_profile(&Path::new(&root).join("Amazify"))?;
    }
    Ok(())
}

// Never follow a junction, symlink or other reparse point into another plugin.
fn ordinary(path: &Path, directory: bool) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_attributes() & 0x400 == 0 && m.is_dir() == directory => Ok(true),
        Ok(_) => Err(io::Error::other("Unexpected Amazify path type")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn sync_profile(root: &Path) -> io::Result<()> {
    let plugins = root.join("plugins");
    if !ordinary(root, true)? || !ordinary(&plugins, true)? {
        return Ok(());
    }
    let dir = plugins.join(ID);
    let state_path = root.join("plugins_state.json");
    let prior = if ordinary(&state_path, false)? {
        if state_path.metadata()?.len() > 2 * 1024 * 1024 {
            return Err(io::Error::other("Amazify plugin state too large"));
        }
        Some(fs::read(&state_path)?)
    } else {
        None
    };
    let mut state: Value = match &prior {
        Some(bytes) => serde_json::from_slice(bytes)?,
        None => json!({"enabled": {}, "installed": {}}),
    };
    // Leave catalog-managed packages and explicit opt-outs under Amazify's control.
    if !state.is_object()
        || state["installed"].get(ID).is_some()
        || state.get("installed").is_some_and(|v| !v.is_object())
    {
        return Ok(());
    }
    if state.get("enabled").is_none() {
        state["enabled"] = json!({});
    }
    if !state["enabled"].is_object() || state["enabled"].get(ID).is_some_and(|v| v != true) {
        return Ok(());
    }
    let manifest = json!({
        "id":ID, "name":"Amazon Music RPC Bridge", "author":"Amazon Music RPC",
        "version":VERSION, "type":"ui", "description":"Shows read-only RPC status in Amazon Music.",
        "entry":"plugin.js", "styles":["style.css"], "assets":{"icon":ICON},
        "permissions":["dom-write","dom-style"],
        "amazonMusic":{"target":"desktop","integration":"amazify"}
    });
    let bytes = serde_json::to_vec_pretty(&manifest)?;
    let files = [
        ("plugin.js", SCRIPT),
        ("style.css", STYLE),
        (ICON, PNG),
        ("manifest.json", &bytes[..]),
    ];
    if ordinary(&dir, true)? {
        // Only repair our exact bundle. Never activate arbitrary pre-existing scripts.
        for (name, data) in files {
            let path = dir.join(name);
            if ordinary(&path, false)?
                && (path.metadata()?.len() != data.len() as u64 || fs::read(&path)? != data)
            {
                return sync(&dir);
            }
        }
        for (name, data) in files {
            let path = dir.join(name);
            if !ordinary(&path, false)? {
                let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
                temp.write_all(data)?;
                temp.persist_noclobber(path)?;
            }
        }
    } else {
        let staging = tempfile::Builder::new()
            .prefix(".rpc-")
            .tempdir_in(&plugins)?;
        for (name, data) in files {
            fs::write(staging.path().join(name), data)?;
        }
        fs::rename(staging.path(), &dir)?;
    }
    if state["enabled"][ID] != true {
        state["enabled"][ID] = json!(true);
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer_pretty(file.as_file_mut(), &state)?;
        file.as_file().sync_all()?;
        if let Some(old) = prior {
            if !ordinary(&state_path, false)? || fs::read(&state_path)? != old {
                return Err(io::Error::other("Amazify state changed during install"));
            }
            file.persist(&state_path)?;
        } else {
            file.persist_noclobber(&state_path)?;
        }
    }
    Ok(())
}

fn repair_v600_script(dir: &Path) -> io::Result<()> {
    // Only the original v6.0.0 bridge, allowing for Windows checkout line endings.
    const ORIGINAL: &[u8; 32] = b"\x32\xa1\x84\x08\x61\xca\x75\x8f\x63\x36\x8e\xd3\x45\x5e\xee\x36\xee\x13\xba\x9a\x2d\xf1\x4c\xec\xc2\xf5\xf9\x60\xae\x95\x58\x4f";
    let path = dir.join("plugin.js");
    if fs::metadata(&path)?.len() > 8192 {
        return Ok(());
    }
    let bytes = fs::read(&path)?;
    let Ok(source) = std::str::from_utf8(&bytes) else {
        return Ok(());
    };
    if digest(&SHA256, source.replace("\r\n", "\n").as_bytes()).as_ref() != ORIGINAL {
        return Ok(());
    }
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(SCRIPT)?;
    file.as_file().sync_all()?;
    if !ordinary(&path, false)? || fs::read(&path)? != bytes {
        return Err(io::Error::other("Amazify bridge changed during repair"));
    }
    file.persist(path)?;
    Ok(())
}

fn sync(dir: &Path) -> io::Result<()> {
    let path = dir.join("manifest.json");
    if !ordinary(&dir.join("plugin.js"), false)?
        || !ordinary(&path, false)?
        || path.metadata()?.len() > 65536
    {
        return Ok(());
    }
    let bytes = fs::read(&path)?;
    let mut manifest: Value = serde_json::from_slice(&bytes)?;
    if manifest["id"] != ID
        || manifest["author"] != "Amazon Music RPC"
        || manifest["entry"] != "plugin.js"
        || !manifest["version"]
            .as_str()
            .and_then(|v| Version::parse(v).ok())
            .is_some_and(|v| v <= Version::parse(VERSION).unwrap())
    {
        return Ok(());
    }
    if manifest["version"] == "6.0.0" {
        repair_v600_script(dir)?;
    }
    // Amazify loads this asset before the first status push and restores it
    // on disconnect. Keep the legacy icon and any user-supplied path intact.
    let standard_icon = matches!(manifest["assets"]["icon"].as_str(), Some("icon.png" | ICON));
    if standard_icon {
        let asset = dir.join(ICON);
        if !ordinary(&asset, false)? {
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            file.write_all(PNG)?;
            file.as_file().sync_all()?;
            file.persist_noclobber(&asset)?;
        } else if asset.metadata()?.len() != PNG.len() as u64 || fs::read(&asset)? != PNG {
            return Err(io::Error::other(
                "Unexpected Echo asset; leaving plugin unchanged",
            ));
        }
    }
    if manifest["version"] == VERSION && (!standard_icon || manifest["assets"]["icon"] == ICON) {
        return Ok(());
    }
    if standard_icon {
        manifest["assets"]["icon"] = ICON.into();
    }
    manifest["version"] = VERSION.into();
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(file.as_file_mut(), &manifest)?;
    file.as_file().sync_all()?;
    if fs::read(&path)? == bytes {
        file.persist(path)?;
    }
    Ok(())
}

#[test]
fn restores_missing_bridge_after_v5_uninstall_and_repairs_incomplete_copy() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    sync_profile(root).unwrap();
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    let plugins = root.join("plugins");
    fs::create_dir(&plugins).unwrap();
    let dir = plugins.join(ID);
    let state = root.join("plugins_state.json");
    fs::write(
        &state,
        br#"{"enabled":{"other":true},"installed":{"other":{"trust":"stock"}}}"#,
    )
    .unwrap();
    sync_profile(root).unwrap();
    let saved: Value = serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
    assert_eq!(saved["enabled"][ID], true);
    assert_eq!(saved["enabled"]["other"], true);
    assert_eq!(saved["installed"]["other"]["trust"], "stock");
    let manifest: Value =
        serde_json::from_slice(&fs::read(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["version"], VERSION);
    assert_eq!(manifest["id"], ID);
    assert_eq!(manifest["assets"]["icon"], ICON);
    assert_eq!(fs::read(dir.join("style.css")).unwrap(), STYLE);
    assert_eq!(fs::read(dir.join(ICON)).unwrap(), PNG);
    fs::remove_file(dir.join("plugin.js")).unwrap();
    sync_profile(root).unwrap();
    assert_eq!(fs::read(dir.join("plugin.js")).unwrap(), SCRIPT);
    let js = std::str::from_utf8(SCRIPT).unwrap();
    assert!(js.contains("__amrpcAmazifyBridge") && !js.contains("fetch("));
}

#[test]
fn upgrades_only_the_shipped_v600_bridge() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    fs::create_dir(root.join("plugins")).unwrap();
    sync_profile(root).unwrap();
    let dir = root.join("plugins").join(ID);
    let manifest = dir.join("manifest.json");
    let script = dir.join("plugin.js");
    let mut old: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    old["version"] = json!("6.0.0");
    let fixed = std::str::from_utf8(SCRIPT).unwrap().replace("\r\n", "\n");
    assert!(!fixed.contains("replaceChildren"));
    let original = fixed.replace(".textContent = \"\";", ".replaceChildren();");
    for candidate in [
        original.clone(),
        original.replace('\n', "\r\n"),
        format!("{original}// custom"),
    ] {
        fs::write(&manifest, old.to_string()).unwrap();
        fs::write(&script, &candidate).unwrap();
        sync_profile(root).unwrap();
        let expected = if candidate.ends_with("// custom") {
            candidate.as_bytes()
        } else {
            SCRIPT
        };
        assert_eq!(fs::read(&script).unwrap(), expected);
        let updated: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        assert_eq!(updated["version"], VERSION);
    }
}

#[test]
fn leaves_disabled_managed_malformed_and_foreign_plugins_alone() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    let dir = root.join("plugins").join(ID);
    fs::create_dir(root.join("plugins")).unwrap();
    let state = root.join("plugins_state.json");
    for data in [
        json!({"enabled":{(ID):false}}),
        json!({"installed":{(ID):{}}}),
        json!({"enabled":[]}),
    ] {
        let bytes = serde_json::to_vec(&data).unwrap();
        fs::write(&state, &bytes).unwrap();
        sync_profile(root).unwrap();
        assert!(!dir.exists());
        assert_eq!(fs::read(&state).unwrap(), bytes);
    }
    fs::write(&state, b"{").unwrap();
    assert!(sync_profile(root).is_err());
    assert!(!dir.exists());
    fs::remove_file(&state).unwrap();
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("plugin.js"), b"custom").unwrap();
    sync_profile(root).unwrap();
    assert!(!state.exists());
    assert_eq!(fs::read(dir.join("plugin.js")).unwrap(), b"custom");
    assert!(!dir.join("manifest.json").exists());
}

#[test]
fn echo_is_present_before_the_first_push_and_after_a_v5_reinstall() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("manifest.json");
    fs::write(root.join("plugin.js"), "legacy").unwrap();
    fs::write(root.join("icon.png"), "original").unwrap();
    for version in ["6.0.0-dev.4", VERSION, "5.1.0"] {
        let m = serde_json::json!({"id":ID,"version":version,"author":"Amazon Music RPC",
            "entry":"plugin.js","assets":{"icon":"icon.png","other":"other.png"}});
        fs::write(&path, m.to_string()).unwrap();
        sync(root).unwrap();
        let current: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(current["assets"]["icon"], ICON);
        assert_eq!(current["assets"]["other"], "other.png");
        assert_eq!(current["version"], VERSION);
        assert_eq!(fs::read(root.join("icon.png")).unwrap(), b"original");
        let png = fs::read(root.join(ICON)).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().width(), 96);
        assert_eq!(png, PNG);
        sync(root).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("plugin.js")).unwrap(),
            "legacy"
        );
        fs::remove_file(root.join(ICON)).unwrap();
        sync(root).unwrap();
        assert!(root.join(ICON).is_file());
    }
}

#[test]
fn sync_only_updates_an_existing_older_rpc_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("manifest.json");
    fs::write(dir.path().join("plugin.js"), "legacy").unwrap();
    for (id, old, expected, icon) in [
        (ID, "5.1.0", VERSION, "custom.png"),
        (ID, "99.1.1", "99.1.1", "icon.png"),
        ("other", "5.1.0", "5.1.0", "icon.png"),
    ] {
        let mut m = serde_json::json!({"id":id,"version":old,"author":"Amazon Music RPC","entry":"plugin.js","assets":{"icon":icon},"other":true});
        fs::write(&path, m.to_string()).unwrap();
        sync(dir.path()).unwrap();
        assert!(!dir.path().join(ICON).exists());
        m["version"] = expected.into();
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
            m
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("plugin.js")).unwrap(),
            "legacy"
        );
    }
}
