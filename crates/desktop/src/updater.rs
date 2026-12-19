// MIT License - Copyright (c) 2026 eripum9
use crate::App;
use reqwest::{Client, StatusCode, Url};
use ring::digest::{Context, SHA256};
use semver::Version;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    time::Duration,
};
use tokio::sync::Mutex;

const LATEST: &str =
    "https://api.github.com/repos/eripum9/Amazon-Music-Discord-RPC/releases/latest";
const DOWNLOADS: &str = "https://github.com/eripum9/Amazon-Music-Discord-RPC/releases/download";
const SETUP: &str = "AmazonMusicRPC_Setup.exe";
const CHECKSUM: &str = "AmazonMusicRPC_Setup.exe.sha256";
const MAX_SETUP: u64 = 150 * 1024 * 1024;
const MAX_CHECKSUM: u64 = 64 * 1024;
const MAX_METADATA: u64 = 2 * 1024 * 1024;
const NETWORK: &str = "Could not download the update from GitHub. Try again later.";
const INVALID: &str = "The release is missing valid Windows update files.";
const INTEGRITY: &str = "The installer failed SHA-256 verification. Nothing was run.";
const DISK: &str = "Could not save the update. Check your disk space and permissions.";
static ACTIVE: Mutex<()> = Mutex::const_new(());
type Result<T> = std::result::Result<T, &'static str>;

struct Asset {
    url: String,
    size: u64,
    digest: Option<String>,
}
struct Release {
    version: Version,
    setup: Asset,
    checksum: Asset,
}

fn sha(text: &str) -> Result<String> {
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(INVALID);
    }
    Ok(text.to_ascii_lowercase())
}

fn parse_checksum(bytes: &[u8]) -> Result<String> {
    let line = std::str::from_utf8(bytes).map_err(|_| INVALID)?.trim();
    if line.lines().count() != 1 {
        return Err(INVALID);
    }
    let mut parts = line.split_ascii_whitespace();
    let hash = sha(parts.next().ok_or(INVALID)?)?;
    if let Some(name) = parts.next()
        && (name.strip_prefix('*').unwrap_or(name) != SETUP || parts.next().is_some())
    {
        return Err(INVALID);
    }
    Ok(hash)
}

fn release(data: &Value, current: &Version) -> Result<Option<Release>> {
    if data["draft"] != false || data["prerelease"] != false {
        return Err(INVALID);
    }
    let tag = data["tag_name"].as_str().ok_or(INVALID)?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| INVALID)?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err(INVALID);
    }
    if version.cmp_precedence(current).is_le() {
        return Ok(None);
    }
    let assets = data["assets"].as_array().ok_or(INVALID)?;
    let asset = |name: &str, limit: u64| -> Result<Asset> {
        let mut matches = assets.iter().filter(|a| a["name"] == name);
        let item = matches.next().ok_or(INVALID)?;
        let url = format!("{DOWNLOADS}/{tag}/{name}");
        if matches.next().is_some()
            || item["browser_download_url"] != url
            || item["state"] != "uploaded"
        {
            return Err(INVALID);
        }
        let size = item["size"]
            .as_u64()
            .filter(|n| (1..=limit).contains(n))
            .ok_or(INVALID)?;
        let digest = match &item["digest"] {
            Value::Null => None,
            Value::String(s) => Some(sha(s.strip_prefix("sha256:").ok_or(INVALID)?)?),
            _ => return Err(INVALID),
        };
        Ok(Asset { url, size, digest })
    };
    Ok(Some(Release {
        version,
        setup: asset(SETUP, MAX_SETUP)?,
        checksum: asset(CHECKSUM, MAX_CHECKSUM)?,
    }))
}

fn trusted_redirect(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.fragment().is_none()
        && url.path() != "/"
        && matches!(
            url.host_str(),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        )
}

// The initial URL is fixed by release(), never taken verbatim from the network.
// Disable automatic redirects so every hop is checked before issuing a request.
async fn fetch(client: &Client, asset: Option<&Asset>, mut sink: impl Write) -> Result<()> {
    let mut url = Url::parse(asset.map_or(LATEST, |a| &a.url)).map_err(|_| INVALID)?;
    let limit = asset.map_or(MAX_METADATA, |a| a.size);
    for hop in 0..=5 {
        let mut response = client.get(url.clone()).send().await.map_err(|_| NETWORK)?;
        if matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308)
            && asset.is_some()
            && hop < 5
        {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(INVALID)?;
            url = url.join(location).map_err(|_| INVALID)?;
            if !trusted_redirect(&url) {
                return Err(INVALID);
            }
            continue;
        }
        if response.status() != StatusCode::OK {
            return Err(NETWORK);
        }
        if response.content_length().is_some_and(|n| n > limit) {
            return Err(INVALID);
        }
        let mut size = 0;
        let mut hash = Context::new(&SHA256);
        while let Some(chunk) = response.chunk().await.map_err(|_| NETWORK)? {
            size += chunk.len() as u64;
            if size > limit {
                return Err(INVALID);
            }
            hash.update(&chunk);
            sink.write_all(&chunk).map_err(|_| DISK)?;
        }
        if let Some(asset) = asset {
            if size != asset.size {
                return Err(INVALID);
            }
            if let Some(expected) = &asset.digest
                && hex(hash) != *expected
            {
                return Err(INTEGRITY);
            }
        }
        return Ok(());
    }
    Err(INVALID)
}

fn hex(hash: Context) -> String {
    hash.finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// Deny write/delete sharing while hashing and through CreateProcess.
fn verified(path: &Path, size: u64, expected: &str) -> Result<fs::File> {
    let mut file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .map_err(|_| DISK)?;
    if file.metadata().map_err(|_| DISK)?.len() != size {
        return Err(INTEGRITY);
    }
    let mut hash = Context::new(&SHA256);
    let mut chunk = [0; 65536];
    loop {
        let n = file.read(&mut chunk).map_err(|_| DISK)?;
        if n == 0 {
            break;
        }
        hash.update(&chunk[..n]);
    }
    if hex(hash) != expected {
        return Err(INTEGRITY);
    }
    Ok(file)
}

async fn ask(text: String) -> bool {
    rfd::AsyncMessageDialog::new()
        .set_title("Amazon Music RPC update")
        .set_description(text)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        .await
        == rfd::MessageDialogResult::Yes
}

async fn download(client: &Client, release: &Release) -> Result<(tempfile::TempDir, fs::File)> {
    let mut bytes = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(20),
        fetch(client, Some(&release.checksum), &mut bytes),
    )
    .await
    .map_err(|_| NETWORK)??;
    let expected = parse_checksum(&bytes)?;
    if release
        .setup
        .digest
        .as_ref()
        .is_some_and(|d| d != &expected)
    {
        return Err(INTEGRITY);
    }
    let dir = tempfile::Builder::new()
        .prefix("AmazonMusicRPC-update-")
        .tempdir()
        .map_err(|_| DISK)?;
    let path = dir.path().join(SETUP);
    let mut file = fs::File::create_new(&path).map_err(|_| DISK)?;
    tokio::time::timeout(
        Duration::from_secs(150),
        fetch(client, Some(&release.setup), &mut file),
    )
    .await
    .map_err(|_| NETWORK)??;
    file.sync_all().map_err(|_| DISK)?;
    drop(file);
    let lock = verified(&path, release.setup.size, &expected)?;
    Ok((dir, lock))
}

async fn install(client: &Client, release: &Release) -> Result<bool> {
    let (dir, lock) = download(client, release).await?;
    let path = dir.path().join(SETUP);
    if !ask(format!("Amazon Music RPC v{} passed SHA-256 verification.\n\nThis installer is unsigned. Save any changes before continuing. Setup will close RPC when installation starts.\n\nRun setup now?",release.version)).await {
        return Ok(false);
    }
    let mut child = std::process::Command::new(&path)
        .current_dir(dir.path())
        .spawn()
        .map_err(|_| "Could not launch the verified installer.")?;
    drop(lock);
    // Setup uses the normal --quit path when the user commits the install.
    // Cancelling setup leaves the running tray and playback intact.
    std::thread::spawn(move || {
        let _ = child.wait();
        drop(dir);
    });
    Ok(true)
}

async fn run(app: &App, background: bool, drawer: bool) -> Result<Value> {
    let _guard = ACTIVE
        .try_lock()
        .map_err(|_| "Another update check or download is already running.")?;
    let client = client()?;
    let data = latest(&client).await?;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let Some(release) = release(&data, &current)? else {
        if drawer {
            rfd::AsyncMessageDialog::new()
                .set_title("Amazon Music RPC")
                .set_description("No newer stable version is available.")
                .show()
                .await;
        }
        return Ok(json!({"has_update":false}));
    };
    let mut launched = false;
    if !app.preview && (!background || app.config()["automatic_update_checks"]==true)
        && ask(format!("Amazon Music RPC v{} is available. You have v{current}.\n\nDownload the Windows installer ({:.1} MiB) and verify its SHA-256 checksum?",release.version,release.setup.size as f64/1048576.)).await {
        app.log_line("[Updates] Downloading Windows installer.");
        launched=match install(&client,&release).await {
            Ok(ok)=>ok,
            Err(error)=>{
                if background {
                    rfd::AsyncMessageDialog::new().set_title("Amazon Music RPC update").set_description(error).set_level(rfd::MessageLevel::Error).show().await;
                }
                return Err(error)
            }
        };
    }
    Ok(json!({"has_update":true,"version":release.version.to_string(),"launched":launched}))
}

pub async fn check(app: &App, drawer: bool) -> std::result::Result<Value, String> {
    run(app, false, drawer).await.map_err(str::to_owned)
}

pub async fn check_in_background(app: App) {
    tokio::time::sleep(Duration::from_secs(8)).await;
    if !app.preview
        && app.config()["automatic_update_checks"] == true
        && let Err(error) = run(&app, true, false).await
    {
        app.log_line(&format!("[Updates] {error}"));
    }
}

fn client() -> Result<Client> {
    Client::builder()
        .user_agent(concat!("AmazonMusicRPC/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .https_only(true)
        .build()
        .map_err(|_| NETWORK)
}
async fn latest(client: &Client) -> Result<Value> {
    let mut data = Vec::new();
    tokio::time::timeout(Duration::from_secs(12), fetch(client, None, &mut data))
        .await
        .map_err(|_| NETWORK)??;
    serde_json::from_slice(&data).map_err(|_| INVALID)
}

#[cfg(test)]
mod tests;
