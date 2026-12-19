// MIT License - Copyright (c) 2026 eripum9
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, rc::Rc};

slint::slint! {
    #[edition = "1.19"]
    import { Echo } from "echo.slint";
    import { Button, CheckBox, ComboBox, LineEdit, ScrollView, Palette } from "std-widgets.slint";
    export struct WizardRow { key: string, label: string, detail: string, kind: string, value: string, checked: bool, options: [string], selected: int }
    export component WizardWindow inherits Window {
        title: "Amazon Music RPC - Setup";
        icon: root.brand;
        preferred-width: 490px; preferred-height: 620px; min-width: 440px; min-height: 480px;
        background: #202020; default-font-family: "Segoe UI";
        init => { Palette.color-scheme = ColorScheme.dark; }
        in property <int> step;
        in property <image> brand;
        in property <string> echo-mode;
        in property <bool> echo-beat;
        in property <bool> echo-motion;
        pure callback echo-frame(int, float, float, float, float, float, float) -> image;
        in property <string> heading;
        in property <string> copy;
        in property <[WizardRow]> rows;
        in property <string> status;
        in property <bool> busy;
        in property <bool> conflict;
        callback edit(string, string);
        callback action(string);
        VerticalLayout {
            padding: 22px; spacing: 12px;
            HorizontalLayout {
                spacing: 5px;
                for dot[i] in [0,1,2,3,4,5,6,7] : Rectangle { height: 5px; border-radius: 2px; background: i <= root.step ? #5865f2 : #454545; }
            }
            HorizontalLayout {
                height: 48px; spacing: 12px;
                Echo {
                    width: 46px; height: 46px; mode: root.echo-mode; beat: root.echo-beat;
                    motion: root.echo-motion;
                    paint(size, phase, strength, light, flat, tilt, hop) => {
                        root.echo-frame(size, phase, strength, light, flat, tilt, hop)
                    }
                }
                VerticalLayout {
                    Text { text: "STEP " + (root.step + 1) + " OF 8"; color: #a4abff; font-size: 11px; font-weight: 700; }
                    Text { text: root.heading; color: white; font-size: 22px; font-weight: 700; }
                }
            }
            Text { text: root.copy; color: #bbbbbb; font-size: 13px; wrap: word-wrap; }
            ScrollView {
                vertical-stretch: 1; content-width: self.width;
                VerticalLayout {
                    spacing: 8px; alignment: start;
                    for row in root.rows : Rectangle {
                        background: row.kind=="auth" ? #352628 : row.kind=="secret" ? #352f27 : #2d2d2d;
                        border-color: row.checked ? #626bc7 : row.kind=="auth" ? #74383d : row.kind=="secret" ? #634c31 : #3d3d3d; border-width: 1px; border-radius: 6px;
                        height: row.kind == "info" || row.kind == "bool" ? 60px : row.kind == "secret" ? 138px : 100px;
                        VerticalLayout {
                            padding: 12px; spacing: 4px; alignment: center;
                            HorizontalLayout {
                                spacing: 8px;
                                VerticalLayout {
                                    horizontal-stretch: 1;
                                    Text { text: row.label; color: row.kind=="auth" ? #ff8585 : row.kind=="secret" ? #ffc378 : #eeeeee; font-size: 13px; font-weight: 600; wrap: word-wrap; }
                                    Text { text: row.detail; color: #aaaaaa; font-size: 11px; wrap: word-wrap; }
                                }
                                if row.kind == "bool" : CheckBox { checked: row.checked; enabled: !root.busy; toggled => { root.edit(row.key, self.checked ? "true" : "false"); } }
                            }
                            if row.kind == "text" || row.kind == "secret" : LineEdit { text: row.value; input-type: row.kind == "secret" ? password : text; enabled: !root.busy; placeholder-text: row.key == "discord_client_id" ? "Numeric application ID" : row.kind == "secret" ? "ListenBrainz token" : "Example: podcast, audiobook"; edited => { root.edit(row.key, self.text); } }
                            if row.kind == "secret" : HorizontalLayout {
                                spacing: 8px;
                                Button { text: "Get token"; enabled: !root.busy; clicked => { root.action("listenbrainz_url"); } }
                                Button { text: "Validate token"; primary:true; enabled: !root.busy; clicked => { root.action("validate_lb_token"); } }
                            }
                            if row.kind == "auth" : HorizontalLayout {
                                spacing: 8px;
                                Button { text: "Authorize"; primary:true; enabled: !root.busy; clicked => { root.action("lastfm_auth"); } }
                                Button { text: "Complete authorization"; enabled: !root.busy; clicked => { root.action("lastfm_complete_auth"); } }
                            }
                            if row.kind == "choice" : ComboBox { model: row.options; current-index: row.selected; enabled: !root.busy; selected(value) => { root.edit(row.key, value); } }
                            if row.kind == "action" : Button { text: "Launch Amazon Music Now"; enabled: !root.busy; clicked => { root.action("launch"); } }
                        }
                    }
                }
            }
            if root.status != "" : Text { text: root.status; color: #f0bf75; font-size: 12px; wrap: word-wrap; }
            HorizontalLayout {
                spacing: 8px;
                Button { text: "Skip setup"; enabled: !root.busy; clicked => { root.action("skip"); } }
                if root.conflict : Button { text: "Reload settings"; enabled: !root.busy; clicked => { root.action("reload"); } }
                Rectangle { horizontal-stretch: 1; }
                if root.step > 0 : Button { text: "Back"; enabled: !root.busy; clicked => { root.action("back"); } }
                Button { text: root.step == 7 ? "Finish" : "Next"; primary: true; min-width:80px; enabled: !root.busy; clicked => { root.action("next"); } }
            }
        }
    }
}

const KEYS: &[&str] = &[
    "use_custom_client_id",
    "discord_client_id",
    "show_paused",
    "amazon_devtools_enabled",
    "amazon_devtools_auto_launch",
    "privacy_private_session",
    "privacy_disable_scrobbling",
    "privacy_blocked_keywords",
    "song_link_enabled",
    "song_link_provider",
    "amazon_music_link_region",
    "lastfm_enabled",
    "listenbrainz_enabled",
    "start_on_startup",
    "start_minimized",
    "automatic_update_checks",
    "notification_enrichment_enabled",
];
const REGIONS: &[&str] = &[
    "com", "de", "co.uk", "fr", "it", "es", "co.jp", "ca", "com.au", "com.br", "com.mx",
];
const TITLES: &[&str] = &[
    "Amazon Music RPC",
    "Discord Presence",
    "Amazon Metadata",
    "Privacy Controls",
    "Listen Button",
    "Scrobbling",
    "Startup and Updates",
    "Ready",
];
const COPY: &[&str] = &[
    "Set up the important options once, then the app can keep running quietly from the tray.",
    "Choose how the app should appear on Discord.",
    "Enhanced metadata gives more accurate track info, artwork, pause state, and timing through a local connection.",
    "Private session hides Discord presence. Keyword filters can hide matching tracks, artists, or albums.",
    "Choose the button Discord should show on your presence.",
    "Connect your accounts or leave both services off.",
    "Choose how the app should behave when Windows starts.",
    "Review the current source status, then finish setup.",
];

#[derive(Default)]
struct Draft {
    base: Value,
    values: Value,
    step: usize,
    busy: bool,
    conflict: bool,
    status: String,
    initialized: bool,
    token: String,
    token_valid: bool,
}

fn init(d: &mut Draft, latest: Value) {
    d.base = latest.clone();
    d.values = latest;
    d.step = 0;
    d.conflict = false;
    d.status.clear();
    d.token.clear();
    d.token_valid = false;
    d.initialized = true;
}
fn valid_client_id(d: &Draft) -> bool {
    d.values["use_custom_client_id"] != true
        || d.values["discord_client_id"]
            .as_str()
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}
fn missing_connection(d: &Draft) -> Option<&'static str> {
    if d.values["lastfm_enabled"] == true && d.base["lastfm_connected"] != true {
        return Some("Complete Last.fm authorization or turn Last.fm off.");
    }
    if d.values["listenbrainz_enabled"] == true
        && (d.token.trim().is_empty() && d.base["listenbrainz_token_present"] != true
            || !d.token.is_empty() && !d.token_valid)
    {
        return Some("Enter and validate a ListenBrainz token or turn ListenBrainz off.");
    }
    None
}
fn patch(d: &Draft) -> Value {
    let mut fields = serde_json::Map::new();
    fields.insert("_revision".into(), d.base["_revision"].clone());
    for key in KEYS {
        if d.values[*key] != d.base[*key] {
            fields.insert((*key).into(), d.values[*key].clone());
        }
    }
    if d.values["listenbrainz_enabled"] == true && !d.token.is_empty() {
        fields.insert("listenbrainz_token".into(), json!(d.token));
    }
    Value::Object(fields)
}
fn rebase(d: &mut Draft, latest: Value) {
    let mut conflict = false;
    for key in KEYS {
        if d.values[*key] != d.base[*key] {
            if latest[*key] != d.base[*key] && latest[*key] != d.values[*key] {
                conflict = true;
            }
        } else {
            d.values[*key] = latest[*key].clone();
        }
    }
    if conflict {
        d.conflict = true;
        d.status =
            "Settings changed elsewhere. Reload settings and review your choices before finishing."
                .into();
    } else {
        d.base = latest;
    }
}
fn row(d: &Draft, key: &str, label: &str, detail: &str, kind: &str, options: &[&str]) -> WizardRow {
    let value = if key == "listenbrainz_token" {
        &d.token
    } else {
        d.values[key].as_str().unwrap_or("")
    };
    WizardRow {
        key: key.into(),
        label: label.into(),
        detail: detail.into(),
        kind: kind.into(),
        value: value.into(),
        checked: d.values[key] == true,
        selected: options.iter().position(|v| *v == value).unwrap_or(0) as i32,
        options: ModelRc::new(VecModel::from(
            options
                .iter()
                .map(|s| SharedString::from(*s))
                .collect::<Vec<_>>(),
        )),
    }
}
fn render(ui: &WizardWindow, d: &Draft, source: &str) {
    let mut rows = Vec::new();
    let mut add = |k, l, detail, kind, opts: &[&str]| rows.push(row(d, k, l, detail, kind, opts));
    match d.step {
        0 => {
            add(
                "",
                "Discord Rich Presence",
                "Shows song, artist, album art, timer, and pause state.",
                "info",
                &[],
            );
            add(
                "",
                "Change settings any time",
                "The app runs quietly in the Windows tray.",
                "info",
                &[],
            );
        }
        1 => {
            add(
                "use_custom_client_id",
                "Use custom app ID",
                "Use your own Discord application.",
                "bool",
                &[],
            );
            if d.values["use_custom_client_id"] == true {
                add(
                    "discord_client_id",
                    "Application ID",
                    "Enter the numeric ID from the Discord developer portal.",
                    "text",
                    &[],
                );
            }
            add(
                "show_paused",
                "Show paused",
                "Keep presence visible while paused. Discord must be open.",
                "bool",
                &[],
            );
        }
        2 => {
            add(
                "amazon_devtools_enabled",
                "Enhanced metadata",
                "Use a local DevTools connection instead of fallback alone.",
                "bool",
                &[],
            );
            add(
                "amazon_devtools_auto_launch",
                "Reconnect automatically",
                "Retry when the metadata connection is unavailable.",
                "bool",
                &[],
            );
            add(
                "",
                "Microsoft Store Amazon Music",
                "Close Amazon Music before launching with enhanced metadata.",
                "action",
                &[],
            );
        }
        3 => {
            add(
                "privacy_private_session",
                "Private session",
                "Hide Discord presence.",
                "bool",
                &[],
            );
            add(
                "privacy_disable_scrobbling",
                "Pause scrobbling in private",
                "Recommended.",
                "bool",
                &[],
            );
            add(
                "privacy_blocked_keywords",
                "Blocked keywords",
                "Separate keywords with commas.",
                "text",
                &[],
            );
        }
        4 => {
            add(
                "song_link_enabled",
                "Listen button",
                "Show a listen link on your presence.",
                "bool",
                &[],
            );
            add(
                "song_link_provider",
                "Button source",
                "Amazon Music or Deezer.",
                "choice",
                &["amazon", "deezer"],
            );
            add(
                "amazon_music_link_region",
                "Amazon Music region",
                "",
                "choice",
                REGIONS,
            );
        }
        5 => {
            add(
                "lastfm_enabled",
                "Last.fm",
                "Enable scrobbling.",
                "bool",
                &[],
            );
            if d.values["lastfm_enabled"] == true {
                add(
                    "",
                    "Last.fm authorization",
                    if d.base["lastfm_connected"] == true {
                        "Connected. Authorize again to change accounts."
                    } else {
                        "Completing authorization saves your connection immediately."
                    },
                    "auth",
                    &[],
                );
            }
            add(
                "listenbrainz_enabled",
                "ListenBrainz",
                "Enable scrobbling.",
                "bool",
                &[],
            );
            if d.values["listenbrainz_enabled"] == true {
                add(
                    "listenbrainz_token",
                    "ListenBrainz token",
                    if d.base["listenbrainz_token_present"] == true {
                        "Saved token available. Leave blank to keep it."
                    } else {
                        "Validate your token here. Finish saves it securely."
                    },
                    "secret",
                    &[],
                );
            }
        }
        6 => {
            add(
                "start_on_startup",
                "Start with Windows",
                "Start the tray app automatically.",
                "bool",
                &[],
            );
            add(
                "start_minimized",
                "Start minimized",
                "Recommended for tray use.",
                "bool",
                &[],
            );
            add(
                "automatic_update_checks",
                "Automatic update checks",
                "Check GitHub at startup.",
                "bool",
                &[],
            );
            add(
                "notification_enrichment_enabled",
                "Notifications fallback",
                "Use Amazon Music notifications.",
                "bool",
                &[],
            );
        }
        _ => {
            add("", "Metadata source", source, "info", &[]);
            add(
                "",
                "Enhanced metadata",
                if d.values["amazon_devtools_enabled"] == true {
                    "Enabled"
                } else {
                    "Fallback mode"
                },
                "info",
                &[],
            );
            add(
                "",
                "Privacy",
                if d.values["privacy_private_session"] == true {
                    "Private session"
                } else {
                    "Standard"
                },
                "info",
                &[],
            );
        }
    }
    ui.set_step(d.step as i32);
    ui.set_heading(TITLES[d.step].into());
    ui.set_copy(COPY[d.step].into());
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
    ui.set_status(d.status.as_str().into());
    ui.set_busy(d.busy);
    ui.set_conflict(d.conflict);
}
fn source(app: &crate::App) -> String {
    app.snapshot.read().unwrap()["devtools"]
        .as_str()
        .unwrap_or("Waiting for Amazon Music")
        .to_owned()
}

pub struct Panel {
    ui: WizardWindow,
    draft: Rc<RefCell<Draft>>,
}
impl Panel {
    pub fn new(app: crate::App) -> Result<Self, slint::PlatformError> {
        let ui = WizardWindow::new()?;
        ui.set_brand(super::shell::brand(48));
        ui.on_echo_frame(super::echo::paint);
        let draft = Rc::new(RefCell::new(Draft::default()));
        {
            let weak = ui.as_weak();
            let d = draft.clone();
            let app = app.clone();
            ui.on_edit(move |key, value| {
                let mut d = d.borrow_mut();
                let key = key.as_str();
                if key == "listenbrainz_token" && !d.busy {
                    d.token = value.to_string();
                    d.token_valid = false;
                    d.status.clear();
                    return;
                }
                if d.busy || !KEYS.contains(&key) {
                    return;
                }
                let is_bool = !matches!(
                    key,
                    "privacy_blocked_keywords"
                        | "song_link_provider"
                        | "amazon_music_link_region"
                        | "discord_client_id"
                );
                d.values[key] = if is_bool {
                    json!(value == "true")
                } else {
                    json!(value.as_str())
                };
                if key == "amazon_devtools_enabled" {
                    d.values["amazon_devtools_auto_launch"] = json!(value == "true");
                }
                if key == "listenbrainz_enabled" && value != "true" {
                    d.token.clear();
                    d.token_valid = false;
                }
                d.status.clear();
                // Rebuilding a text input on each keystroke would discard focus.
                if key != "privacy_blocked_keywords"
                    && key != "discord_client_id"
                    && let Some(ui) = weak.upgrade()
                {
                    render(&ui, &d, &source(&app));
                }
            });
        }
        {
            let weak = ui.as_weak();
            let d = draft.clone();
            let app = app.clone();
            ui.on_action(move |action| {
                let mut d = d.borrow_mut(); if d.busy { return; }
                match action.as_str() {
                    "back" => d.step = d.step.saturating_sub(1),
                    "reload" => init(&mut d, app.ui_config()),
                    "launch" if d.values["amazon_devtools_enabled"] != true || d.values["privacy_private_session"] == true => d.status = "Enable enhanced metadata and turn off private session first.".into(),
                    "launch" => { d.busy = true; d.status = "Launching Amazon Music...".into(); super::dispatch(&app, "wizard", "launch_amazon_devtools", json!([true])); }
                    "skip" => { d.token.clear(); d.token_valid = false; d.busy = true; d.status = "Finishing setup...".into(); super::dispatch(&app, "wizard", "dismiss_intro", json!([{ "_revision": d.base["_revision"] }])); }
                    "listenbrainz_url" => { d.busy = true; super::dispatch(&app, "wizard", "open_url", json!(["https://listenbrainz.org/settings/"])); }
                    "validate_lb_token" if !d.token.is_empty() => { d.busy = true; d.status = "Validating token...".into(); super::dispatch(&app, "wizard", "validate_lb_token", json!([d.token])); }
                    "validate_lb_token" => d.status = "Enter a ListenBrainz token first.".into(),
                    "lastfm_auth" | "lastfm_complete_auth" => { d.busy = true; d.status = "Connecting to Last.fm...".into(); super::dispatch(&app, "wizard", action.as_str(), json!([])); }
                    "next" if d.step == 1 && !valid_client_id(&d) => d.status = "Enter a numeric Discord application ID before continuing.".into(),
                    "next" if d.step == 5 && missing_connection(&d).is_some() => d.status = missing_connection(&d).unwrap().into(),
                    "next" if d.step < 7 => { d.status.clear(); d.step += 1; },
                    "next" => {
                        let latest = app.ui_config();
                        if d.conflict || latest["_revision"] != d.base["_revision"] { d.conflict = true; d.status = "Settings changed elsewhere. Reload settings and review your choices before finishing.".into(); }
                        else if !valid_client_id(&d) { d.step = 1; d.status = "Enter a numeric Discord application ID before continuing.".into(); }
                        else if let Some(message)=missing_connection(&d) { d.step=5; d.status=message.into(); }
                        else {
                            let patch = patch(&d);
                            d.busy = true; d.status = "Saving setup...".into(); super::dispatch(&app, "wizard", "complete_setup_wizard", json!([patch]));
                        }
                    }
                    _ => ()
                }
                if let Some(ui) = weak.upgrade() { render(&ui, &d, &source(&app)); }
            });
        }
        Ok(Self { ui, draft })
    }
    pub fn echo(&self, mode: &str, beat: bool, motion: bool) {
        let ui = &self.ui;
        ui.set_echo_motion(motion);
        ui.set_echo_mode(mode.into());
        ui.set_echo_beat(beat);
    }
    pub fn window(&self) -> &slint::Window {
        self.ui.window()
    }
    pub fn refresh(&self, app: &crate::App) {
        let latest = app.ui_config();
        let mut d = self.draft.borrow_mut();
        let first = !d.initialized;
        if first {
            init(&mut d, latest.clone());
        }
        let changed = !first && !d.busy && d.base["_revision"] != latest["_revision"];
        if changed {
            rebase(&mut d, latest);
        }
        // Avoid replacing controls during routine snapshot refreshes while editing.
        if first
            || !self.ui.window().is_visible()
            || d.step == 7
            || d.conflict
            || (changed && d.step != 3)
        {
            render(&self.ui, &d, &source(app));
        }
    }
    pub fn reply(&self, app: &crate::App, action: &str, value: Value) {
        if !matches!(
            action,
            "complete_setup_wizard"
                | "dismiss_intro"
                | "launch_amazon_devtools"
                | "validate_lb_token"
                | "open_url"
                | "lastfm_auth"
                | "lastfm_complete_auth"
        ) {
            return;
        }
        let mut d = self.draft.borrow_mut();
        d.busy = false;
        if value["ok"] == false {
            let error = value["error"].as_str().unwrap_or("Please try again.");
            if error.contains("revision conflict") {
                d.conflict = true;
                d.status = "Settings changed elsewhere. Reload settings and review your choices before finishing.".into();
            } else {
                d.status = format!("Could not complete the action: {error}");
            }
        } else if action == "launch_amazon_devtools" {
            d.status = "Amazon Music launch requested.".into();
        } else if action == "validate_lb_token" {
            d.token_valid = value["valid"] == true;
            d.status = if d.token_valid {
                format!(
                    "Token validated for {}.",
                    value["user_name"].as_str().unwrap_or("ListenBrainz")
                )
            } else {
                "Token validation failed.".into()
            };
        } else if action == "lastfm_auth" {
            d.status = "Authorize in your browser, then complete authorization here.".into();
        } else if action == "lastfm_complete_auth" {
            // The bridge saves this connection immediately. Rebase other unsaved edits.
            rebase(&mut d, app.ui_config());
            if !d.conflict {
                d.status = "Last.fm authorization saved.".into();
            }
        } else if action == "open_url" {
            d.status = "ListenBrainz settings opened.".into();
        } else {
            d.token.clear();
            d.token_valid = false;
            d.initialized = false;
            super::hide("wizard");
            super::show("settings");
        }
        render(&self.ui, &d, &source(app));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Draft {
        let mut d = Draft::default();
        init(
            &mut d,
            json!({"_revision": 1, "use_custom_client_id": false, "discord_client_id": "123", "show_paused": false, "listenbrainz_enabled": false, "lastfm_enabled": false}),
        );
        d
    }

    #[test]
    fn custom_id_validation_and_changed_fields() {
        let mut d = draft();
        d.values["use_custom_client_id"] = json!(true);
        d.values["discord_client_id"] = json!("12x");
        assert!(!valid_client_id(&d));
        d.values["discord_client_id"] = json!("456");
        assert!(valid_client_id(&d));
        assert_eq!(
            patch(&d),
            json!({"_revision": 1, "use_custom_client_id": true, "discord_client_id": "456"})
        );
    }

    #[test]
    fn cannot_enable_unconfigured_services() {
        let mut d = Draft {
            values: json!({"lastfm_enabled":true,"listenbrainz_enabled":true}),
            base: json!({}),
            ..Default::default()
        };
        assert!(missing_connection(&d).unwrap().contains("Last.fm"));
        d.base["lastfm_connected"] = json!(true);
        assert!(missing_connection(&d).unwrap().contains("ListenBrainz"));
        d.base["listenbrainz_token_present"] = json!(true);
        assert_eq!(missing_connection(&d), None);
    }
    #[test]
    fn token_only_in_enabled_finish_patch() {
        let mut d = draft();
        d.token = "draft-token".into();
        assert!(patch(&d).get("listenbrainz_token").is_none());
        d.values["listenbrainz_enabled"] = json!(true);
        assert_eq!(patch(&d)["listenbrainz_token"], "draft-token");
        init(&mut d, json!({"_revision": 2}));
        assert!(d.token.is_empty());
    }

    #[test]
    fn auth_rebase_preserves_unrelated_draft_and_detects_conflicts() {
        let mut d = draft();
        d.values["show_paused"] = json!(true);
        d.values["lastfm_enabled"] = json!(true);
        let mut latest = d.base.clone();
        latest["_revision"] = json!(2);
        latest["lastfm_enabled"] = json!(true);
        rebase(&mut d, latest);
        assert!(!d.conflict);
        assert_eq!(patch(&d), json!({"_revision": 2, "show_paused": true}));
        d.values["discord_client_id"] = json!("456");
        let mut latest = d.base.clone();
        latest["_revision"] = json!(3);
        latest["discord_client_id"] = json!("789");
        rebase(&mut d, latest);
        assert!(d.conflict);
        assert_eq!(d.values["discord_client_id"], "456");
    }
}
