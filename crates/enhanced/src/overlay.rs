// MIT License - Copyright (c) 2026 eripum9

use serde_json::{Value, json};

fn echo_state(data: &Value) -> Value {
    if data.is_null() {
        return Value::Null;
    }
    let visible = data["rpc"] == true && data["private"] != true;
    let mode = match data["echo"].as_str() {
        Some(mode @ ("playing" | "paused" | "connecting" | "disconnected")) if visible => mode,
        _ => "idle",
    };
    json!({"mode":mode,"beat":visible && data["beat"] == true,"animate":data["animate"] == true})
}

fn echo_callback(data: &Value) -> String {
    let svg = serde_json::to_string(include_str!("../../../assets/echo.svg")).unwrap();
    let state = echo_state(data);
    format!(
        "button => ({}) (button, {state}, {svg})",
        include_str!("echo.js")
    )
}

// Protocol 1 accepts a read-only status summary. Keep its API version independent
// of the product version and never forward a title, credential or command.
pub fn plugin_expression(data: &Value) -> String {
    let private = data["private"] == true;
    let source = match data["track"]["status"].as_str() {
        _ if private => "Hidden",
        Some("paused") => "Paused",
        Some("playing") => "Playing",
        _ => "Waiting",
    };
    let version = data["version"]
        .as_str()
        .filter(|s| {
            s.len() <= 48
                && s.bytes()
                    .all(|c| c.is_ascii_digit() || b".-dev".contains(&c))
        })
        .unwrap_or_default();
    let state = json!({"ok":!data.is_null(),"app":"AmazonMusicRPC","version":version,"snapshot":{
        "rpc":if data["rpc"]==true {"On"}else{"Off"},
        "discord":if data["discord"]==true {"Connected"}else{"Waiting"},
        "devtools_status":if data.is_null(){"Waiting"}else{"Found"},
        "presence":if private {"Private"}else if data["rpc"]==true {"Standard"}else{"Hidden"},
        "private":private,"source":source
    }});
    let echo = echo_callback(data);
    format!(
        r#"(()=>{{
          const bridge = window.__amrpcAmazifyBridge;
          if (!bridge || bridge.version !== 1 || typeof bridge.receiveState !== 'function') return false;
          if (!bridge.receiveState({state})) return false;
          const button = document.querySelector('button.amrpc-amazify-button[data-amazify-plugin-id="amazon-music-rpc.bridge"]');
          if (button) ({echo})(button);
          return !!button;
        }})()"#
    )
}

/// Builds a read-only overlay update for an already validated Amazon Music target.
/// Evaluate repeatedly while enabled; evaluate with `Value::Null` to remove it.
pub fn expression(payload: &Value) -> String {
    let data = if payload.is_null() {
        Value::Null
    } else {
        // Never send track metadata, arbitrary provider strings, or unknown keys to the page.
        let allowed = |value: &Value, options: &[&str]| {
            let value = value
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            options
                .iter()
                .find(|item| **item == value)
                .copied()
                .unwrap_or("")
                .to_owned()
        };
        let status = allowed(&payload["track"]["status"], &["playing", "paused"]);
        let source = allowed(
            &payload["track"]["source"],
            &[
                "smtc",
                "devtools",
                "cdp",
                "notification",
                "toast",
                "native_backend",
                "unknown",
            ],
        );
        let devtools = allowed(
            &payload["devtools"],
            &[
                "found",
                "waiting",
                "unavailable",
                "launching",
                "restarting",
                "error",
            ],
        );
        json!({
            "rpc": payload["rpc"].as_bool().unwrap_or(false),
            "discord": payload["discord"].as_bool().unwrap_or(false),
            "private": payload["private"].as_bool().unwrap_or(false),
            "game": payload["game"].as_bool().unwrap_or(false),
            "devtools": devtools,
            "track": if payload["track"].is_object() { json!({"status": status, "source": source}) } else { Value::Null },
        })
    };
    format!(
        "({})({}, {})",
        include_str!("overlay.js"),
        data,
        echo_callback(payload)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_exposes_only_public_motion() {
        let mut data =
            json!({"rpc":true,"echo":"playing","beat":true,"animate":true,"title":"secret-title"});
        assert_eq!(
            echo_state(&data),
            json!({"mode":"playing","beat":true,"animate":true})
        );
        data["private"] = json!(true);
        assert_eq!(
            echo_state(&data),
            json!({"mode":"idle","beat":false,"animate":true})
        );
        data["echo"] = json!("invalid-motion");
        for script in [plugin_expression(&data), expression(&data)] {
            assert!(!script.contains("secret-title") && !script.contains("invalid-motion"));
        }
        assert!(echo_state(&Value::Null).is_null());
    }

    #[test]
    fn overlay_scripts_support_amazon_music_952() {
        for script in [expression(&json!({})), plugin_expression(&json!({}))] {
            assert!(!script.contains("?."));
            assert!(!script.contains("replaceChildren"));
            assert!(!script.contains(".getAnimations("));
        }
    }

    #[test]
    fn plugin_status_is_versioned_and_redacted() {
        let script = plugin_expression(
            &json!({"version":"6.0.0-dev.1","private":true,"track":{"status":"playing","title":"private-title"}}),
        );
        assert!(script.contains("6.0.0-dev.1") && script.contains("bridge.version !== 1"));
        assert!(!script.contains("private-title") && !script.contains("Playing"));
    }

    #[test]
    fn never_serializes_track_details_or_unrecognized_values() {
        let script = expression(&json!({"rpc": true, "devtools": "secret-marker", "track": {
            "title": "secret-title", "artist": "secret-artist", "source": "secret-source", "status": "paused"
        }}));
        for secret in [
            "secret-marker",
            "secret-title",
            "secret-artist",
            "secret-source",
        ] {
            assert!(!script.contains(secret));
        }
        assert!(script.contains("\"status\":\"paused\""));
    }

    #[test]
    fn null_payload_is_a_removal_request() {
        assert!(expression(&Value::Null).contains(")(null, "));
    }
}
