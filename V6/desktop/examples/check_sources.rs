// MIT License - Copyright (c) 2026 eripum9
//! Opt-in read-only comparison. No overlay, credentials, song names or Discord traffic.
use serde_json::json;
use tokio::sync::watch;

#[tokio::main]
async fn main() {
    assert!(std::env::var("AMRPC_DEVTOOLS_PORT").is_ok());
    let (_cfg, cfg) = watch::channel(json!({"amazon_devtools_enabled":true}));
    let (_toast, toast) = watch::channel(false);
    let (a, smtc) = watch::channel(None);
    let (b, amazon) = watch::channel(None);
    let (c, status) = watch::channel(String::new());
    tokio::spawn(amrpc_media::run(a, toast));
    tokio::spawn(amrpc_enhanced::run(cfg, b, c));
    for _ in 0..5 {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let a = smtc.borrow().clone();
        let b = amazon.borrow().clone();
        let describe = |t: &amrpc_core::playback::Track| {
            (
                t.status.clone(),
                t.position,
                t.duration,
                !t.art_url.is_empty(),
            )
        };
        println!(
            "SMTC {:?}, Amazon {} {:?}, matching: {:?}",
            a.as_ref().map(describe),
            *status.borrow(),
            b.as_ref().map(describe),
            a.zip(b).map(|(x, y)| x.key() == y.key())
        );
    }
}
