// MIT License - Copyright (c) 2026 eripum9
//! Enhanced metadata is opt-in. The reader never starts, restarts or kills an app.
#[cfg(any(windows, test))]
mod metadata;
#[cfg(windows)]
mod native;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod session;

use amrpc_core::playback::Track;
use serde_json::Value;
use tokio::sync::watch;

fn disabled(config: &Value) -> Option<&'static str> {
    if config["amazon_devtools_enabled"] != true {
        Some("Disabled")
    } else if config["privacy_private_session"] == true {
        Some("Private")
    } else {
        None
    }
}

fn publish<T: PartialEq>(tx: &watch::Sender<T>, value: T) {
    tx.send_if_modified(|old| {
        if *old == value {
            return false;
        }
        *old = value;
        true
    });
}

pub async fn run(
    mut config: watch::Receiver<Value>,
    tx: watch::Sender<Option<Track>>,
    status: watch::Sender<String>,
) {
    #[cfg(windows)]
    let mut reader = session::Reader::default();
    loop {
        let current = config.borrow_and_update().clone();
        if let Some(reason) = disabled(&current) {
            #[cfg(windows)]
            {
                reader.remove_overlay().await;
                reader = session::Reader::default();
            }
            publish(&tx, None);
            publish(&status, reason.to_owned());
            if config.changed().await.is_err() {
                break;
            }
            continue;
        }
        #[cfg(not(windows))]
        {
            publish(&tx, None);
            publish(&status, "Unsupported".to_owned());
            if config.changed().await.is_err() {
                break;
            }
        }
        #[cfg(windows)]
        {
            let result = tokio::select! {
                biased;
                change=config.changed()=>{if change.is_err(){break} continue},
                result=reader.read(&current)=>result,
            };
            if config.has_changed().unwrap_or(true) {
                continue;
            }
            let (track, state, delay) = result;
            // The desktop worker checks blocked keywords on both raw and corrected
            // metadata. Suppressing a match here could expose an incomplete SMTC fallback.
            publish(&tx, track);
            publish(&status, state.to_owned());
            if state == "Unavailable" && current["amazon_devtools_auto_launch"] != true {
                tokio::select! {
                    result=config.changed()=>if result.is_err(){break},
                    _=session::port_changed()=>(),
                }
                continue;
            }
            tokio::select! {
                change=config.changed()=>if change.is_err(){break},
                _=reader.wait(delay)=>(),
            }
        }
    }
    publish(&tx, None);
    publish(&status, "Disabled".into());
}

/// Explicit, user-requested launch. A successful result requires a verified page.
pub async fn launch(config: Value) -> Result<Option<u16>, String> {
    if disabled(&config).is_some() {
        return Err("Enhanced metadata is disabled or private".into());
    }
    #[cfg(windows)]
    {
        session::launch(&config).await
    }
    #[cfg(not(windows))]
    {
        Err("Enhanced metadata requires Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Starts the installed Microsoft Store Amazon Music app with enhanced metadata"]
    async fn live_store_launch() {
        let port = launch(json!({"amazon_devtools_enabled":true}))
            .await
            .unwrap();
        println!("Verified Amazon Music metadata session: {port:?}");
    }
    #[tokio::test]
    async fn disabled_reader_clears_and_never_launches() {
        let (cfg, rx) = watch::channel(json!({"amazon_devtools_auto_launch":true}));
        let (tx, mut tracks) = watch::channel(Some(Track::default()));
        let (status, mut states) = watch::channel(String::new());
        let task = tokio::spawn(run(rx, tx, status));
        tracks.changed().await.unwrap();
        assert!(tracks.borrow().is_none());
        assert!(launch(json!({})).await.is_err());
        let private = json!({"amazon_devtools_enabled":true,"privacy_private_session":true});
        assert!(launch(private.clone()).await.is_err());
        cfg.send(private).unwrap();
        states.wait_for(|s| s == "Private").await.unwrap();
        drop(cfg);
        task.await.unwrap();
        assert_eq!(*states.borrow(), "Disabled");
    }
}
