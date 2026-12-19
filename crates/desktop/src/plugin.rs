// MIT License - Copyright (c) 2026 eripum9
use semver::Version;
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};
const ID: &str = "amazon-music-rpc.bridge";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const ICON: &str = "amrpc-echo-v6.png";
const PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/echo.png"));

pub fn sync_installed() -> io::Result<()> {
    if let Some(root) = std::env::var_os("APPDATA") {
        sync(&Path::new(&root).join("Amazify/plugins").join(ID))?;
    }
    Ok(())
}

fn sync(dir: &Path) -> io::Result<()> {
    let path = dir.join("manifest.json");
    if !dir.join("plugin.js").is_file()
        || !path.is_file()
        || dir.is_symlink()
        || path.is_symlink()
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
    // Amazify loads this asset before the first status push and restores it
    // on disconnect. Keep the legacy icon and any user-supplied path intact.
    let standard_icon = matches!(manifest["assets"]["icon"].as_str(), Some("icon.png" | ICON));
    if standard_icon {
        let asset = dir.join(ICON);
        if asset.is_symlink() {
            return Ok(());
        }
        if !asset.exists() {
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
