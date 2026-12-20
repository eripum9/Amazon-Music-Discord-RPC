// MIT License - Copyright (c) 2026 eripum9
use amrpc_config::{LASTFM_APP_KEY, Store};
use serde_json::Value;

// Public desktop application signing material shared with v5 (SECURITY.md).
// Never use this for a different application or persist it in public settings.
const APP_SECRET: &str = "5d9fecd9d4836815d5c1f05cde9a611c";

pub fn default_secret(config: &Value) -> Option<String> {
    std::env::var("AMRPC_LASTFM_API_SECRET")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| (config["lastfm_api_key"] == LASTFM_APP_KEY).then(|| APP_SECRET.to_owned()))
}

pub fn secret(store: &Store, config: &Value) -> Result<String, String> {
    let saved = store.secret("lastfm_api_secret")?;
    if !saved.trim().is_empty() {
        return Ok(saved);
    }
    default_secret(config)
        .ok_or_else(|| "The custom Last.fm application needs its matching API secret.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_profile_can_sign_without_persisting_application_secret() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        let config = store.snapshot();
        assert_eq!(config["lastfm_api_key"], LASTFM_APP_KEY);
        let signing = secret(&store, &config).unwrap();
        assert!(!signing.is_empty());
        assert!(!config.to_string().contains(&signing));
        assert!(store.secret("lastfm_api_secret").unwrap().is_empty());
        store.set_secret("lastfm_api_secret", "custom").unwrap();
        assert!(secret(&store, &config).unwrap() == "custom");
    }

    #[tokio::test]
    #[ignore = "Contacts Last.fm for an unapproved token; never opens a browser or signs in"]
    async fn request_application_token() {
        let (token, url) = amrpc_services::lastfm_begin_auth(LASTFM_APP_KEY, APP_SECRET)
            .await
            .unwrap();
        assert!(!token.is_empty() && url.starts_with("https://www.last.fm/api/auth/"));
        assert!(url.contains(&token));
    }
}
