// MIT License - Copyright (c) 2026 eripum9
use super::{
    metadata::{Target, track},
    native::{self, Owners},
};
use amrpc_core::playback::Track;
use futures_util::{SinkExt, StreamExt};
use reqwest::{Client, redirect::Policy};
use serde_json::{Value, json};
use std::{
    env,
    fs::File,
    io::Read,
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    sync::{Arc, LazyLock},
    time::Duration,
};
use tokio::{
    net::TcpStream,
    sync::{Mutex, watch},
    task::spawn_blocking,
    time::{Instant, sleep, timeout},
};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

const MAX: usize = 1024 * 1024;
const PORT_RANGE: std::ops::RangeInclusive<u16> = 49152..=60999;
const DEADLINE: Duration = Duration::from_secs(4);
const SAMPLE: Duration = Duration::from_millis(1500);
static PORT: LazyLock<watch::Sender<u16>> = LazyLock::new(|| watch::channel(0).0);
static LAUNCH: Mutex<()> = Mutex::const_new(());

pub async fn port_changed() {
    let _ = PORT.subscribe().changed().await;
}

fn launcher(cfg: &Value) -> &str {
    cfg["amazon_music_launcher_override"]
        .as_str()
        .unwrap_or_default()
        .trim()
}

fn shared_port() -> Option<u16> {
    env::var("AMRPC_DEVTOOLS_PORT")
        .ok()?
        .trim()
        .parse()
        .ok()
        .filter(|p| PORT_RANGE.contains(p))
}

fn amazify(root: PathBuf) -> Option<u16> {
    let read = |file: &str| -> Option<Value> {
        let mut bytes = Vec::new();
        File::open(root.join(file))
            .ok()?
            .take((MAX + 1) as u64)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > MAX {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    };
    if read("plugins_state.json")?["enabled"]["amazon-music-rpc.bridge"] != true {
        return None;
    }
    let state = read("devtools_state.json")?;
    let port = &state["last_port"];
    let port = port
        .as_u64()
        .and_then(|v| u16::try_from(v).ok())
        .or_else(|| port.as_str()?.parse().ok())?;
    (port != 0).then_some(port)
}

async fn plugin_port() -> Option<u16> {
    let root = PathBuf::from(env::var_os("APPDATA")?).join("Amazify");
    spawn_blocking(move || amazify(root)).await.ok()?
}

fn remembered(cfg: &Value) -> Option<u16> {
    if cfg["amazon_devtools_auto_launch"] != true
        || cfg["amazon_devtools_enabled"] != true
        || cfg["privacy_private_session"] == true
    {
        return None;
    }
    let port = u16::try_from(cfg["previous_metadata_port"].as_u64()?).ok()?;
    PORT_RANGE.contains(&port).then_some(port)
}

// A port is only a hint. No port scans or fallback to a common debugging port.
fn candidates(plugin: Option<u16>, selected: u16, cfg: &Value) -> Vec<u16> {
    let mut ports = Vec::new();
    for port in [plugin, Some(selected), shared_port(), remembered(cfg)]
        .into_iter()
        .flatten()
    {
        if port != 0 && !ports.contains(&port) {
            ports.push(port)
        }
    }
    ports
}

async fn discover(port: u16) -> Option<Target> {
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .timeout(Duration::from_millis(1500))
        .build()
        .ok()?;
    let mut response = client
        .get(format!("http://127.0.0.1:{port}/json/list"))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() || response.content_length().is_some_and(|n| n > MAX as u64)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX - body.len() {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    let pages: Value = serde_json::from_slice(&body).ok()?;
    pages
        .as_array()?
        .iter()
        .find_map(|p| Target::parse(p, port))
}

struct Session {
    displayed: Option<(Value, Instant)>,
    port: u16,
    owner: Arc<Owners>,
    launcher: String,
    socket: WebSocketStream<TcpStream>,
    target: Target,
    checked: Instant,
    sequence: u64,
}

impl Session {
    async fn connect(port: u16, launcher: &str) -> Option<Self> {
        let path = launcher.to_owned();
        let owner = Arc::new(
            spawn_blocking(move || Owners::acquire(port, &path))
                .await
                .ok()??,
        );
        let target = discover(port).await?;
        // Never follow a supplied hostname or redirect. The peer must match the pinned owners.
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await.ok()?;
        let client = stream.local_addr().ok()?.port();
        let check = Arc::clone(&owner);
        spawn_blocking(move || check.accepts(client)).await.ok()??;
        let endpoint = format!("ws://127.0.0.1:{port}/devtools/page/{}", target.id);
        let limits = WebSocketConfig::default()
            .max_message_size(Some(MAX))
            .max_frame_size(Some(MAX));
        let (socket, _) = client_async_with_config(endpoint, stream, Some(limits))
            .await
            .ok()?;
        Some(Self {
            displayed: None,
            port,
            owner,
            launcher: launcher.into(),
            socket,
            target,
            checked: Instant::now(),
            sequence: 0,
        })
    }

    async fn valid(&self) -> bool {
        let owner = Arc::clone(&self.owner);
        spawn_blocking(move || owner.valid()).await.unwrap_or(false)
    }

    async fn overlay(&mut self, data: &Value, plugin: bool) -> Option<()> {
        if self.displayed.as_ref().is_some_and(|(previous, when)| {
            previous == data && when.elapsed() < Duration::from_secs(12)
        }) {
            return Some(());
        }
        if !self.valid().await {
            return None;
        }
        self.sequence += 1;
        let body = if plugin {
            super::overlay::plugin_expression(data)
        } else {
            super::overlay::expression(data)
        };
        let script = self.target.guarded(&body);
        let result = call(&mut self.socket, script, self.sequence).await?;
        self.displayed = (result == true).then(|| (data.clone(), Instant::now()));
        Some(())
    }

    async fn sample(&mut self, region: &str) -> Option<Option<Track>> {
        if !self.valid().await {
            return None;
        }
        // The socket pins the page ID; the script checks location and title before each read.
        // Also expire the discovery result to detect replacement targets on a live listener.
        if self.checked.elapsed() >= Duration::from_secs(10) {
            if discover(self.port).await? != self.target {
                return None;
            }
            self.checked = Instant::now();
        }
        self.sequence += 1;
        let payload = evaluate(&mut self.socket, &self.target, self.sequence).await?;
        if !self.valid().await {
            return None;
        }
        Some(track(&payload, region))
    }
}

async fn evaluate<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(
    socket: &mut WebSocketStream<S>,
    target: &Target,
    id: u64,
) -> Option<Value> {
    let result = call(socket, target.expression(), id).await?;
    matches!(result["status"].as_str(), Some("found" | "no_match")).then_some(result)
}

async fn call<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(
    socket: &mut WebSocketStream<S>,
    script: String,
    id: u64,
) -> Option<Value> {
    let request = json!({"id":id,"method":"Runtime.evaluate","params":{
        "expression":script,"returnByValue":true,"timeout":3000
    }});
    socket
        .send(Message::Text(request.to_string().into()))
        .await
        .ok()?;
    for _ in 0..32 {
        let frame = socket.next().await?.ok()?;
        let Message::Text(text) = frame else {
            if frame.is_close() {
                return None;
            }
            continue;
        };
        let mut response: Value = serde_json::from_str(&text).ok()?;
        if response["id"] != id {
            continue;
        }
        if response.get("error").is_some() || response.pointer("/result/exceptionDetails").is_some()
        {
            return None;
        }
        let result = response.pointer_mut("/result/result/value")?;
        return Some(result.take());
    }
    None
}

pub struct Reader {
    selected: watch::Receiver<u16>,
    connection: Option<Session>,
    plugin: Option<u16>,
    checked: Option<Instant>,
    failures: u32,
}

impl Default for Reader {
    fn default() -> Self {
        Self {
            selected: PORT.subscribe(),
            connection: None,
            plugin: None,
            checked: None,
            failures: 0,
        }
    }
}

impl Reader {
    pub async fn remove_overlay(&mut self) {
        if let Some(session) = &mut self.connection {
            let plugin = self.plugin == Some(session.port);
            let _ = timeout(
                Duration::from_millis(300),
                session.overlay(&Value::Null, plugin),
            )
            .await;
        }
    }
    async fn sample(&mut self, cfg: &Value) -> Option<Option<Track>> {
        let selected = *self.selected.borrow_and_update();
        if self
            .checked
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(10))
        {
            let plugin = plugin_port().await;
            if self.plugin != plugin {
                self.connection = None
            }
            self.plugin = plugin;
            self.checked = Some(Instant::now());
        }
        let region = cfg["amazon_music_link_region"].as_str().unwrap_or("com");
        let path = launcher(cfg);
        let ports = candidates(self.plugin, selected, cfg);
        // Taking ownership ensures cancellation drops a half-completed request.
        let mut connection = self
            .connection
            .take()
            .filter(|s| s.launcher == path && ports.contains(&s.port));
        if connection.is_none() {
            for port in ports {
                connection = Session::connect(port, path).await;
                if connection.is_some() {
                    break;
                }
            }
        }
        let mut session = connection?;
        let track = session.sample(region).await?;
        let plugin = self.plugin == Some(session.port);
        if let Some(data) = cfg.get("overlay")
            && !matches!(
                timeout(Duration::from_millis(500), session.overlay(data, plugin)).await,
                Ok(Some(()))
            )
        {
            // Abandon an interrupted CDP exchange, but keep the valid transport reading.
            return Some(track);
        }
        if self.selected.has_changed().unwrap_or(true) {
            return None;
        }
        self.connection = Some(session);
        Some(track)
    }

    pub async fn read(&mut self, cfg: &Value) -> (Option<Track>, &'static str, Duration) {
        match timeout(DEADLINE, self.sample(cfg)).await {
            Ok(Some(value)) => {
                self.failures = 0;
                let state = if value.is_some() { "Found" } else { "Waiting" };
                (value, state, SAMPLE)
            }
            _ => {
                self.connection = None;
                let delay = Duration::from_secs(1 << self.failures);
                self.failures = (self.failures + 1).min(4);
                (None, "Unavailable", delay)
            }
        }
    }

    pub async fn wait(&mut self, delay: Duration) {
        tokio::select! {
            _=sleep(delay)=>(),
            _=self.selected.changed()=>{self.connection=None;self.checked=None;self.failures=0;}
        }
    }
}

fn reserve() -> Option<TcpListener> {
    if let Some(port) = shared_port() {
        return TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok();
    }
    (0..64)
        .find_map(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, rand::random_range(PORT_RANGE))).ok())
}

pub async fn launch(cfg: &Value) -> Result<Option<u16>, String> {
    let _guard = LAUNCH
        .try_lock()
        .map_err(|_| "Amazon Music launch already in progress")?;
    let path = launcher(cfg);
    let selected = *PORT.borrow();
    for port in candidates(plugin_port().await, selected, cfg) {
        if let Ok(Some(_)) = timeout(DEADLINE, Session::connect(port, path)).await {
            // Wake the reader, without persisting an Amazify hint past plugin disablement.
            PORT.send_replace(selected);
            return Ok(None);
        }
    }
    let reservation = reserve().ok_or("Could not reserve a private Amazon Music metadata port")?;
    let port = reservation
        .local_addr()
        .map_err(|_| "Could not select metadata port")?
        .port();
    let launch_path = path.to_owned();
    spawn_blocking(move || native::launch(&launch_path, port, reservation))
        .await
        .map_err(|_| "Amazon Music launcher unavailable")??;
    PORT.send_replace(port);
    let ready = async {
        let mut delay = Duration::from_millis(500);
        loop {
            sleep(delay).await;
            if Session::connect(port, path).await.is_some() {
                break;
            }
            delay = (delay * 2).min(Duration::from_secs(3));
        }
    };
    timeout(Duration::from_secs(45), ready)
        .await
        .map_err(|_| "Amazon Music did not expose a verified metadata page. Close it and retry.")?;
    PORT.send_replace(port);
    Ok(Some(port))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::tungstenite::protocol::Role;

    #[test]
    fn reconnect_hint_needs_consent_and_private_range() {
        let mut cfg = json!({"previous_metadata_port":58485,"amazon_devtools_enabled":true});
        assert_eq!(remembered(&cfg), None);
        cfg["amazon_devtools_auto_launch"] = json!(true);
        assert_eq!(remembered(&cfg), Some(58485));
        cfg["privacy_private_session"] = json!(true);
        assert_eq!(remembered(&cfg), None);
        cfg["privacy_private_session"] = json!(false);
        for port in [0, 9222, 61000, 65536] {
            cfg["previous_metadata_port"] = json!(port);
            assert_eq!(remembered(&cfg), None);
        }
    }

    #[tokio::test]
    async fn uses_one_socket_ignores_other_ids_and_rejects_navigation() {
        let target = Target::parse(
            &json!({
                "type":"page","title":"Amazon Music","url":"https://music.amazon.fr/",
                "id":"page","webSocketDebuggerUrl":"ws://[::1]:50001/devtools/page/page"
            }),
            50001,
        )
        .unwrap();
        let (a, b) = tokio::io::duplex(8192);
        let mut client = WebSocketStream::from_raw_socket(a, Role::Client, None).await;
        let mut server = WebSocketStream::from_raw_socket(b, Role::Server, None).await;
        let peer = async move {
            for id in 1..=3 {
                let frame = server.next().await.unwrap().unwrap();
                let req: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
                assert_eq!(req["id"], id);
                assert_eq!(req["method"], "Runtime.evaluate");
                assert!(req["params"].get("contextId").is_none());
                let probe = req["params"]["expression"].as_str().unwrap();
                assert!(probe.contains("location.href") && probe.contains("titleLink.href"));
                assert!(!probe.contains("indexedDB") && !probe.contains("localStorage"));
                let reply = |id: i32, status: &str| {
                    Message::Text(
                        json!({
                            "id":id,"result":{"result":{"value":{"status":status}}}
                        })
                        .to_string()
                        .into(),
                    )
                };
                server.send(reply(0, "changed")).await.unwrap();
                server
                    .send(reply(id, if id == 3 { "changed" } else { "no_match" }))
                    .await
                    .unwrap();
            }
        };
        let reads = async {
            for id in 1..=2 {
                assert_eq!(
                    evaluate(&mut client, &target, id).await.unwrap()["status"],
                    "no_match"
                );
            }
            assert!(evaluate(&mut client, &target, 3).await.is_none());
        };
        tokio::join!(peer, reads);
    }
}
