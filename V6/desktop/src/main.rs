// MIT License - Copyright (c) 2026 eripum9
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod instance;
mod lastfm;
mod migration;
mod native;
mod plugin;
mod retire;
mod runtime;
mod shortcut;
mod updater;

use amrpc_config::Store;
use runtime::Command;
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex, RwLock},
    time::Instant,
};

use native::show;
use tokio::sync::mpsc;

type App = Arc<State>;
struct State {
    store: Arc<Store>,
    public: RwLock<Value>,
    snapshot: RwLock<Value>,
    log: Mutex<String>,
    auth: tokio::sync::Mutex<Option<String>>,
    commands: mpsc::Sender<Command>,
    search: tokio::sync::watch::Sender<u64>,
    preview: bool,
    writes: tokio::sync::Mutex<()>,
    profile: std::path::PathBuf,
}

impl State {
    fn log_line(&self, line: &str) {
        let mut logs = self.log.lock().unwrap();
        if logs.len() + line.len() + 1 > 65536 {
            logs.clear();
        }
        logs.push_str(line);
        logs.push('\n');
    }
    fn providers(&self, config: &Value) -> runtime::Providers {
        let saved = |name| self.profile.join(format!("secret-v6-{name}.bin")).is_file();
        runtime::Providers {
            lastfm: saved("lastfm_session_key")
                && (saved("lastfm_api_secret") || lastfm::default_secret(config).is_some()),
            listenbrainz: saved("listenbrainz_token"),
        }
    }
    fn config(&self) -> Value {
        self.public.read().unwrap().clone()
    }
    fn ui_config(&self) -> Value {
        let mut v = self.config();
        v.as_object_mut().unwrap().remove("track_mappings");
        let providers = self.providers(&v);
        v["listenbrainz_token_present"] = json!(providers.listenbrainz);
        v["lastfm_connected"] = json!(providers.lastfm);
        let snap = self.snapshot.read().unwrap();
        v["source_summary"] = json!({"label":snap["devtools"],"detail":snap["track"]["source"]});
        if let Ok(path) = shortcut::path() {
            v["amazon_devtools_launcher_installed"] = json!(path.is_file());
            v["amazon_devtools_launcher_path"] = json!(path);
        }
        v
    }
    fn cancel_search(&self) {
        self.search.send_modify(|g| *g = g.wrapping_add(1));
    }
    async fn save(&self, base: &Value, patch: Value) -> Result<Value, String> {
        let _guard = self.writes.lock().await;
        let store = self.store.clone();
        let revision = base["_revision"].as_u64().ok_or("Missing revision")?;
        let value = tokio::task::spawn_blocking(move || store.update(revision, patch))
            .await
            .map_err(|_| "Settings unavailable")??;
        self.replace(value.clone());
        Ok(value)
    }
    fn replace(&self, v: Value) {
        *self.public.write().unwrap() = v;
        native::refresh(true);
    }
    async fn apply(&self, base: &Value, patch: Value) -> Result<Value, String> {
        let value = self.save(base, patch).await?;
        self.send(Command::Settings(value)).await?;
        Ok(json!({"ok":true,"config":self.ui_config()}))
    }
    async fn send(&self, cmd: Command) -> Result<(), String> {
        self.commands
            .send(cmd)
            .await
            .map_err(|_| "RPC is closing".into())
    }
    async fn credentials(&self, mut c: Value) -> Result<Value, String> {
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            if c["lastfm_enabled"] == true {
                c["lastfm_session_key"] = json!(store.secret("lastfm_session_key")?);
                c["lastfm_api_secret"] = json!(lastfm::secret(&store, &c)?);
            }
            if c["listenbrainz_enabled"] == true {
                c["listenbrainz_token"] = json!(store.secret("listenbrainz_token")?);
            }
            Ok(c)
        })
        .await
        .map_err(|_| "Credential access failed")?
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 2 && args[1] == "--retire-v5" {
        std::process::exit(retire::run().err().unwrap_or(0));
    }
    if args.get(1).is_some_and(|s| s == "--migrate-v5") {
        let replace = match &args[2..] {
            [] => false,
            [flag] if flag == "--replace-preview" => true,
            _ => std::process::exit(1),
        };
        std::process::exit(migration::run(replace).unwrap_or_else(|code| code));
    }
    let mode = instance::mode(&args);
    let bench = args.iter().any(|a| a == "--benchmark");
    let preview = bench || args.iter().any(|a| a == "--preview");
    let _instance = if preview {
        None
    } else {
        let Some(instance) = instance::claim(mode)? else {
            return Ok(());
        };
        Some(instance)
    };
    let temp = preview
        .then(|| tempfile::Builder::new().prefix("amrpc-preview").tempdir())
        .transpose()?;
    let profile = match &temp {
        Some(dir) => dir.path().to_owned(),
        None => migration::profile()?,
    };
    if !preview {
        amrpc_config::recover_profile(&profile)?;
    }
    let store = Arc::new(Store::open(profile.clone()).map_err(std::io::Error::other)?);
    if !preview && store.migration_pending()? {
        rfd::MessageDialog::new()
            .set_title("Amazon Music RPC")
            .set_description("Your v5 profile was copied, but Windows integration did not finish. Close both versions and run the v6 installer again to finish migration.")
            .set_level(rfd::MessageLevel::Warning)
            .show();
        return Ok(());
    }
    let config = store.snapshot();
    let first = config["setup_wizard_seen"] != true;
    let minimized = config["start_minimized"] == true;
    let check = !preview && !first && config["automatic_update_checks"] == true;
    let (commands, rx) = mpsc::channel(32);
    let state = Arc::new(State {
        store,
        public: RwLock::new(config),
        profile,
        commands,
        snapshot: RwLock::new(json!({})),
        auth: Default::default(),
        log: Mutex::default(),
        preview,
        writes: Default::default(),
        search: tokio::sync::watch::channel(0).0,
    });
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()?;
    let _entered = runtime.enter();
    let _tray = native::initialize(state.clone())?;
    eprintln!("tray_ready_ms={}", start.elapsed().as_millis());
    if let Some(instance) = &_instance {
        instance.listen()?
    }
    if check {
        tokio::spawn(updater::check_in_background(state.clone()));
    }
    if !preview {
        tokio::task::spawn_blocking(|| {
            if let Err(error) = plugin::sync_installed() {
                eprintln!("Amazify bridge manifest: {error}");
            }
        });
    }
    tokio::spawn(runtime::run(state, rx));
    if bench {
        native::benchmark()
    } else {
        native::route(if mode == "default" && first {
            "wizard"
        } else if mode == "default" && !preview && !minimized {
            "settings"
        } else {
            mode
        });
    }
    let result = slint::run_event_loop_until_quit();
    native::shutdown();
    drop(_entered);
    runtime.shutdown_timeout(std::time::Duration::from_secs(1));
    result?;
    Ok(())
}
