// MIT License - Copyright (c) 2026 eripum9
use crate::{App, Command, show};
use amrpc_core::playback::Track;
use serde_json::{Value, json};
use std::{io::Write, time::Duration};
use tokio::task::spawn_blocking;

type Reply = Result<Value, String>;
const REPO: &str = "https://github.com/eripum9/Amazon-Music-Discord-RPC";
const STORE_ID: &str = "AmazonMobileLLC.AmazonMusic_kc6t79cpj4tp0!AmazonMobileLLC.AmazonMusic";

pub async fn handle(app: &App, label: &'static str, action: &str, a: Value) -> Reply {
    let ok = json!({"ok":true});
    let c = app.config();
    let text = |i: usize| a[i].as_str().unwrap_or_default().trim().to_string();
    let flag = |i: usize| a[i] == true;
    if label == "drawer" && !matches!(action, "private" | "game_mode" | "toggle_rpc") {
        crate::native::hide(label);
    }
    if label == "picker" {
        let generation = a[0].as_u64().ok_or("Missing track")?;
        let valid = || {
            let s = app.snapshot.read().unwrap();
            s["generation"] == generation && s["track"].is_object() && s["private"] == false
        };
        if !valid() {
            return Err("No active track".into());
        }
        match action {
            "search" => {
                let query = text(1);
                if query.len() > 1024 || a[2].as_u64().unwrap_or(0) > 995 {
                    return Err("Search limit reached".into());
                }
                let mut cancel = app.search.subscribe();
                let tracks = tokio::select! {
                    biased;
                    _=cancel.changed()=>return Err("Search cancelled".into()),
                    result=amrpc_services::search(query,a[2].as_u64().unwrap_or_default() as usize,c)=>result?,
                };
                if !valid() {
                    return Err("Track changed".into());
                }
                return Ok(json!({"ok":true,"tracks":tracks}));
            }
            "correct" => {
                let track = Track::from_metadata(&a[1], "correction").ok_or("Missing title")?;
                let (tx, rx) = tokio::sync::oneshot::channel();
                app.send(Command::Correct(generation, track, flag(2), tx))
                    .await?;
                rx.await.map_err(|_| "Playback unavailable")??;
                crate::native::hide(label);
                return Ok(ok);
            }
            _ => return Err("Unknown picker action".into()),
        }
    }
    if label == "diagnostics" {
        return match action {
            "get_test_warning" => Ok(json!({"dismissed":c["diagnostics_tests_warning_dismissed"]})),
            "dismiss_test_warning" => {
                app.apply(&c, json!({"diagnostics_tests_warning_dismissed":true}))
                    .await
            }
            "set_config_flag"
                if matches!(
                    text(0).as_str(),
                    "intro_seen"
                        | "setup_wizard_seen"
                        | "privacy_private_session"
                        | "diagnostics_tests_warning_dismissed"
                ) && a[1].is_boolean() =>
            {
                app.apply(&c, json!({text(0):flag(1)})).await
            }
            "open_report_issue" => browse(format!("{REPO}/issues/new/choose")).await,
            "run_tests" => {
                let mut rows = vec![
                    json!({"name":"Public settings","status":"pass","detail":"Revision loaded"}),
                ];
                for card in app.snapshot.read().unwrap()["cards"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    rows.push(json!({"name":card["label"],"status":if card["state"]=="good"{"pass"}else{"warn"},"detail":card["value"]}));
                }
                Ok(json!(rows))
            }
            "export_diagnostics_report" => export(app, true).await,
            _ => Err("Unknown diagnostics action".into()),
        };
    }
    if !matches!(label, "drawer" | "settings") {
        return Err("Unknown window".into());
    }
    match action {
        "settings" | "diagnostics" | "open_diagnostics" | "wrong_song" => {
            show(match action {
                "settings" => "settings",
                "wrong_song" => "picker",
                _ => "diagnostics",
            });
            return Ok(ok);
        }
        "private" | "game_mode" => {
            let key = if action == "private" {
                "privacy_private_session"
            } else {
                "game_mode_enabled"
            };
            return app.apply(&c, json!({key:c[key]!=true})).await;
        }
        "quit" | "toggle_rpc" => {
            app.send(if action == "quit" {
                Command::Quit
            } else {
                Command::Toggle
            })
            .await?;
            return Ok(ok);
        }
        "launch_amazon" | "launch_amazon_devtools" | "test_amazon_launcher" => {
            if app.preview {
                return Err("Launch unavailable in preview".into());
            }
            let mut cfg = c;
            if label == "settings" && action == "launch_amazon_devtools" && flag(0) {
                cfg["amazon_devtools_enabled"] = json!(true);
            }
            if action == "test_amazon_launcher" {
                cfg["amazon_music_launcher_override"] = json!(text(0))
            }
            if action != "test_amazon_launcher" {
                cfg["previous_metadata_port"] = json!(app.store.last_metadata_port());
            }
            if let Some(port) = amrpc_enhanced::launch(cfg).await?
                && action != "test_amazon_launcher"
                && app.store.remember_metadata_port(port).is_err()
            {
                app.log_line("[Amazon] Could not save the verified reconnect port.");
            }
            return Ok(ok);
        }
        "updates" | "check_for_updates" => {
            let result = updates().await?;
            if action == "updates" {
                let msg = if result["has_update"] == true {
                    "A new release is available on GitHub."
                } else {
                    "No newer stable version is available."
                };
                rfd::AsyncMessageDialog::new()
                    .set_title("Amazon Music RPC")
                    .set_description(msg)
                    .show()
                    .await;
            }
            return Ok(result);
        }
        _ => (),
    }
    if label != "settings" {
        return Err("Unknown drawer action".into());
    }
    match action{
        "save_settings"|"complete_setup_wizard"|"dismiss_intro"=>{
            let mut patch=a[0].clone();
            let fields=patch.as_object_mut().ok_or("Invalid settings")?;
            if fields.remove("_revision").as_ref()!=Some(&c["_revision"]){return Err("Settings revision conflict".into())}
            let token=fields.remove("listenbrainz_token").and_then(|v|v.as_str().map(|s|s.trim().to_owned())).unwrap_or_default();
            let ready = app.providers(&c);
            if fields.get("lastfm_enabled")==Some(&Value::Bool(true)) && !ready.lastfm {
                return Err("Complete Last.fm authorization first.".into());
            }
            if fields.get("listenbrainz_enabled")==Some(&Value::Bool(true)) && token.is_empty() && !ready.listenbrainz {
                return Err("Enter a ListenBrainz token first.".into());
            }
            for (from,to) in [("client_id","discord_client_id"),("use_custom","use_custom_client_id")]{
                if let Some(v)=fields.remove(from){fields.insert(to.into(),v);}
            }
            if action!="save_settings"{
                fields.extend(json!({"intro_seen":true,"enhanced_metadata_prompt_seen":true,"setup_wizard_seen":true,"setup_wizard_version":env!("CARGO_PKG_VERSION")}).as_object().unwrap().clone());
            }
            if fields.keys().any(|k|k=="track_mappings"||k.starts_with("lastfm_api")||k=="lastfm_username"){return Err("Invalid field".into())}
            let startup=fields.contains_key("start_on_startup")||fields.contains_key("start_minimized");
            let current=app.save(&c,patch).await?;
            let credential_result=if !token.is_empty() && current["listenbrainz_enabled"]==true {
                set_credential(app,"listenbrainz_token",token,&current).await
            } else {Ok(())};
            app.send(Command::Settings(current.clone())).await?;
            credential_result?;
            if startup&&!app.preview{set_startup(&current)?}
            Ok(json!({"ok":true,"config":app.ui_config()}))
        }
        "set_enhanced_metadata_prompt"=>app.apply(&c,json!({"amazon_devtools_enabled":flag(0),"amazon_devtools_auto_launch":flag(0)&&flag(1),"enhanced_metadata_prompt_seen":true})).await,
        "get_launcher_candidates"=>Ok(json!({"ok":true,"override":c["amazon_music_launcher_override"],"candidates":[{"label":"Microsoft Store","value":STORE_ID,"selected":c["amazon_music_launcher_override"]==STORE_ID}]})),
        "set_amazon_launcher_override"=>app.apply(&c,json!({"amazon_music_launcher_override":text(0)})).await,
        "set_amazon_devtools_launcher"=>{
            if app.preview{return Err("Shortcut installation is disabled in preview mode.".into())}
            let install=flag(0);
            spawn_blocking(move||crate::shortcut::set(install)).await.map_err(|_|"Shortcut service unavailable")??;
            Ok(json!({"ok":true,"installed":install,"path":crate::shortcut::path()?}))
        }
        "validate_lb_token"=>Ok(json!({"valid":true,"user_name":amrpc_services::listenbrainz_validate_token(&text(0)).await?})),
        "lastfm_auth"|"lastfm_complete_auth"=>{
            let mut pending=app.auth.try_lock().map_err(|_|"Last.fm authorization is already in progress.")?;
            let store=app.store.clone();
            let config=c.clone();
            let secret=spawn_blocking(move||crate::lastfm::secret(&store,&config)).await.map_err(|_|"Last.fm credentials unavailable")??;
            let key=c["lastfm_api_key"].as_str().unwrap_or_default();
            if action=="lastfm_auth"{
                let (token,url)=amrpc_services::lastfm_begin_auth(key,&secret).await?;
                let opened=browse(url).await?;
                *pending=Some(token);
                Ok(opened)
            }else{
                let token=pending.as_deref().ok_or("Start Last.fm authorization first.")?;
                let (session,name)=amrpc_services::lastfm_complete_auth(key,&secret,token).await?;
                *pending=None;
                set_credential(app,"lastfm_session_key",session,&c).await?;
                app.apply(&c,json!({"lastfm_enabled":true,"lastfm_username":name})).await?;
                Ok(json!({"ok":true,"username":name}))
            }
        }
        "clear_scrobbling_tokens"=>{
            let mut pending=app.auth.lock().await;
            *pending=None;
            app.apply(&c,json!({"lastfm_enabled":false,"lastfm_username":"","listenbrainz_enabled":false})).await?;
            let current=app.config();
            for k in ["lastfm_session_key","listenbrainz_token"]{set_credential(app,k,String::new(),&current).await?}
            Ok(json!({"ok":true,"config":app.ui_config()}))
        }
        "open_url" if matches!(text(0).as_str(),"https://github.com/eripum9/Amazon-Music-Discord-RPC/issues"|"https://listenbrainz.org/settings/"|"https://eripum9.github.io/Amazon-Music-Discord-RPC/wiki/notification-setup/")=>browse(text(0)).await,
        "export_settings" if flag(0)=>Err("This preview exports public settings only.".into()),
        "export_settings"=>export(app,false).await,
        "import_settings"=>{
            let file=rfd::AsyncFileDialog::new().add_filter("Settings",&["json"]).pick_file().await.ok_or("Import cancelled")?;
            let _guard=app.writes.lock().await;
            let store=app.store.clone();
            let current=spawn_blocking(move||store.import_v5(c["_revision"].as_u64().unwrap(),file.path())).await.map_err(|_|"Cannot read settings")??;
            app.replace(current.clone());
            app.send(Command::Settings(current)).await?;
            Ok(json!({"ok":true,"config":app.ui_config()}))
        }
        _=>Err("Unsupported settings action".into())
    }
}

async fn set_credential(
    app: &App,
    key: &'static str,
    value: String,
    base: &Value,
) -> Result<(), String> {
    let _guard = app.writes.lock().await;
    if app.config()["_revision"] != base["_revision"] {
        return Err("Settings changed, please try again".into());
    }
    let store = app.store.clone();
    spawn_blocking(move || store.set_secret(key, &value))
        .await
        .map_err(|_| "Credential access unavailable")?
}

fn set_startup(c: &Value) -> Result<(), String> {
    let run = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|_| "Startup registry unavailable")?
        .0;
    write_startup(&run, c)
}

pub(crate) fn write_startup(run: &winreg::RegKey, c: &Value) -> Result<(), String> {
    let key = "AmazonMusicRPCv6";
    if c["start_on_startup"] == true {
        let exe = std::env::current_exe().map_err(|_| "Invalid executable")?;
        let arg = if c["start_minimized"] == true {
            "--startup"
        } else {
            "--settings"
        };
        run.set_value(key, &format!("\"{}\" {arg}", exe.display()))
            .map_err(|_| "Cannot enable startup")?;
    } else if let Err(e) = run.delete_value(key)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err("Cannot disable startup".into());
    }
    Ok(())
}

async fn browse(url: String) -> Reply {
    spawn_blocking(move || open::that(url))
        .await
        .map_err(|_| "Browser unavailable")?
        .map_err(|_| "Browser unavailable")?;
    Ok(json!({"ok":true}))
}

pub async fn check_in_background() {
    tokio::time::sleep(Duration::from_secs(8)).await;
    if let Ok(result) = updates().await
        && result["has_update"] == true
    {
        let answer = rfd::AsyncMessageDialog::new()
            .set_title("Amazon Music RPC")
            .set_description("A new version is available. Open the GitHub release page?")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            .await;
        if answer == rfd::MessageDialogResult::Yes {
            let _ = browse(format!("{REPO}/releases/latest")).await;
        }
    }
}

async fn updates() -> Reply {
    let response = reqwest::Client::builder()
        .user_agent("AmazonMusicRPC/6")
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "HTTP unavailable")?
        .get("https://api.github.com/repos/eripum9/Amazon-Music-Discord-RPC/releases/latest")
        .send()
        .await
        .map_err(|_| "GitHub unavailable")?
        .error_for_status()
        .map_err(|_| "GitHub unavailable")?;
    let data: Value = response
        .json()
        .await
        .map_err(|_| "Unexpected GitHub response")?;
    let version = semver::Version::parse(
        data["tag_name"]
            .as_str()
            .unwrap_or("")
            .trim_start_matches('v'),
    )
    .map_err(|_| "Invalid version")?;
    Ok(
        json!({"has_update":version>semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap(),"version":version.to_string(),"release_url":format!("{REPO}/releases/latest")}),
    )
}

async fn export(app: &App, report: bool) -> Reply {
    let name = if report {
        "AmazonMusicRPC_Diagnostics.zip"
    } else {
        "AmazonMusicRPC_Settings.json"
    };
    let file = rfd::AsyncFileDialog::new()
        .set_file_name(name)
        .save_file()
        .await
        .ok_or("Export cancelled")?;
    let path = file.path().to_owned();
    let contents = if report {
        let mut snap = app.snapshot.read().unwrap().clone();
        snap["track"] = Value::Null;
        snap
    } else {
        json!({"config":app.config()})
    };
    let bytes = serde_json::to_vec_pretty(&contents).map_err(|_| "Export unavailable")?;
    spawn_blocking(move || -> std::io::Result<()> {
        if report {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
            zip.start_file("diagnostics.json", zip::write::SimpleFileOptions::default())?;
            zip.write_all(&bytes)?;
            zip.finish()?;
        } else {
            std::fs::write(path, bytes)?
        }
        Ok(())
    })
    .await
    .map_err(|_| "Export failed")?
    .map_err(|_| "Could not write export")?;
    Ok(json!({"ok":true,"path":file.path()}))
}
