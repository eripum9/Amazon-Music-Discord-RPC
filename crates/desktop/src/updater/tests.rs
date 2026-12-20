// MIT License - Copyright (c) 2026 eripum9
use super::*;

fn fixture() -> Value {
    let assets = [SETUP, CHECKSUM].map(|name| {
        json!({
            "name": name, "size": 92, "state":"uploaded",
            "browser_download_url": format!("{DOWNLOADS}/v6.0.0/{name}")
        })
    });
    json!({"tag_name":"v6.0.0","draft":false,"prerelease":false,"assets":assets})
}

#[test]
fn only_upgrade_to_stable_releases() {
    let current = Version::parse("6.0.0-dev.7").unwrap();
    let mut data = fixture();
    assert!(release(&data, &current).unwrap().is_some());
    for v in [Version::new(6, 0, 0), Version::new(6, 0, 1)] {
        assert!(release(&data, &v).unwrap().is_none());
    }
    for key in ["draft", "prerelease"] {
        data[key] = json!(true);
        assert!(release(&data, &current).is_err());
        data[key] = json!(false);
    }
    data["tag_name"] = json!("v6.0.1-preview");
    assert!(release(&data, &current).is_err());
}

#[test]
fn require_unambiguous_release_assets() {
    let current = Version::new(5, 1, 0);
    for (field, bad) in [
        ("size", json!(0)),
        ("size", json!(MAX_SETUP + 1)),
        ("digest", json!("sha256:not-a-hash")),
        (
            "browser_download_url",
            json!(format!("{DOWNLOADS}/v5.1.0/{SETUP}")),
        ),
        (
            "browser_download_url",
            json!("https://example.org/setup.exe"),
        ),
        ("state", json!("pending")),
    ] {
        let mut data = fixture();
        data["assets"][0][field] = bad;
        assert!(release(&data, &current).is_err());
    }
    let mut data = fixture();
    let checksum = data["assets"].as_array_mut().unwrap().pop().unwrap();
    assert!(release(&data, &current).is_err());
    data["assets"]
        .as_array_mut()
        .unwrap()
        .extend([checksum.clone(), checksum]);
    assert!(release(&data, &current).is_err());
}

#[test]
fn require_single_correct_checksum() {
    let hash = "AB".repeat(32);
    for suffix in [
        "",
        "  AmazonMusicRPC_Setup.exe\r\n",
        " *AmazonMusicRPC_Setup.exe",
    ] {
        assert_eq!(
            parse_checksum(format!("{hash}{suffix}").as_bytes()).unwrap(),
            hash.to_lowercase()
        );
    }
    for suffix in [
        "  wrong.exe",
        "  AmazonMusicRPC_Setup.exe extra",
        "\nsecond",
        "A",
    ] {
        assert!(parse_checksum(format!("{hash}{suffix}").as_bytes()).is_err());
    }
}

#[test]
fn redirects_are_restricted_to_github_asset_hosts() {
    assert!(trusted_redirect(
        &Url::parse("https://release-assets.githubusercontent.com/o/1?sig=x").unwrap()
    ));
    for url in [
        "https://objects.githubusercontent.com.evil.example/o",
        "http://objects.githubusercontent.com/o",
        "https://objects.githubusercontent.com:8080/o",
        "https://user@objects.githubusercontent.com/o",
        "https://objects.githubusercontent.com/o#fragment",
    ] {
        assert!(!trusted_redirect(&Url::parse(url).unwrap()));
    }
}

#[test]
fn installer_is_locked_after_verification() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(SETUP);
    fs::write(&path, b"abc").unwrap();
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(verified(&path, 4, expected).is_err());
    let lock = verified(&path, 3, expected).unwrap();
    assert!(fs::write(&path, b"xyz").is_err());
    assert!(fs::remove_file(&path).is_err());
    drop(lock);
    fs::write(&path, b"xyz").unwrap();
    assert!(verified(&path, 3, expected).is_err());
}

#[tokio::test]
#[ignore = "Downloads the public Windows release from GitHub without running it"]
async fn live_release_download() {
    let client = client().unwrap();
    let data = latest(&client).await.unwrap();
    let release = release(&data, &Version::new(0, 0, 0)).unwrap().unwrap();
    let (dir, lock) = download(&client, &release).await.unwrap();
    println!(
        "Verified {} bytes for v{}.",
        lock.metadata().unwrap().len(),
        release.version
    );
    drop(lock);
    dir.close().unwrap();
}
