// MIT License - Copyright (c) 2026 eripum9
// Native settings window. Credentials are only kept in the transient draft.
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

slint::slint! {
    #[edition = "1.19"]
    import { Echo } from "echo.slint";
    import { Button, ComboBox, LineEdit, Palette, ScrollView } from "std-widgets.slint";

    export struct SettingRow {
        key: string, label: string, detail: string, kind: string,
        value: string, checked: bool, options: [string], selected: int,
        second-key: string, second-label: string,
    }
    export struct SettingSection { key: string, title: string, expanded: bool, rows: [SettingRow] }

    export component SettingsWindow inherits Window {
        title: "Amazon Music RPC - Settings";
        icon: root.brand;
        preferred-width: 540px; preferred-height: 800px; min-width: 440px; min-height: 480px;
        background: #202020; default-font-family: "Segoe UI";
        init => { Palette.color-scheme = ColorScheme.dark; }
        in property <image> brand;
        in property <string> echo-mode;
        in property <bool> echo-beat;
        in property <bool> echo-motion;
        pure callback echo-frame(int, float, float, float, float, float, float) -> image;
        in property <[SettingSection]> sections;
        in property <string> version;
        in property <string> source: "Waiting for Amazon Music";
        in property <string> status;
        in property <bool> dirty;
        in property <bool> busy;
        callback toggle-section(string);
        callback edit(string, string);
        callback run-action(string);
        callback save();
        callback discard();
        callback close-panel();

        VerticalLayout {
            padding: 18px; spacing: 10px;
            HorizontalLayout {
                height: 48px; spacing: 10px;
                Echo {
                    width: 48px; height: 48px; mode: root.echo-mode; beat: root.echo-beat;
                    motion: root.echo-motion;
                    paint(size, phase, strength, light, flat, tilt, hop) => {
                        root.echo-frame(size, phase, strength, light, flat, tilt, hop)
                    }
                }
                VerticalLayout {
                    Text { text: "Amazon Music RPC"; color: #ffffff; font-size: 19px; font-weight: 700; }
                    Text { text: "Discord Rich Presence for Amazon Music"; color: #aaaaaa; font-size: 11px; }
                }
                Rectangle { horizontal-stretch: 1; }
                Rectangle {
                    width: 88px; height: 26px; border-radius: 5px; background: #383838;
                    Text { text: root.version; color: #bbbbbb; font-size: 10px; horizontal-alignment: center; vertical-alignment: center; overflow: elide; }
                }
            }
            Rectangle {
                height: 36px; border-radius: 5px; background: #262626; border-width: 1px; border-color: #3d3d3d;
                Rectangle { x: 11px; y: 14px; width: 8px; height: 8px; border-radius: 4px; background: root.source == "Amazon metadata: Found" ? #43b581 : root.source == "Amazon metadata: Unavailable" ? #faa61a : #888888; }
                Text { x: 28px; y: 0; width: parent.width - 38px; height: parent.height; vertical-alignment: center; text: root.source; color: #bbbbbb; overflow: elide; }
            }
            ScrollView {
                vertical-stretch: 1;
                content-width: self.width;
                VerticalLayout {
                    padding: 2px; spacing: 10px; alignment: start;
                    for section in root.sections : Rectangle {
                        background: #2d2d2d; border-color: #3d3d3d; border-width: 1px; border-radius: 8px;
                        VerticalLayout {
                            padding: 6px; padding-bottom: section.expanded ? 14px : 6px; spacing: 8px; alignment: start;
                            Rectangle {
                                height: 38px; border-radius: 6px;
                                background: hit.has-hover ? #393939 : transparent;
                                border-width: keyboard.has-focus ? 1px : 0px;
                                border-color: #a6acff;
                                accessible-role: button;
                                accessible-label: section.title;
                                accessible-expandable: true;
                                accessible-expanded: section.expanded;
                                accessible-action-default => { root.toggle-section(section.key); }
                                accessible-action-expand => { if (!section.expanded) { root.toggle-section(section.key); } }
                                forward-focus: keyboard;
                                HorizontalLayout {
                                    padding-left: 7px; padding-right: 7px; spacing: 10px;
                                    Image {
                                        width: 18px; height: 38px; image-fit: contain;
                                        source: section.key == "startup" ? @image-url("../../icons/lucide/monitor.svg") :
                                            section.key == "metadata" ? @image-url("../../icons/lucide/audio-lines.svg") :
                                            section.key == "discord" ? @image-url("../../icons/lucide/message-circle.svg") :
                                            section.key == "privacy" ? @image-url("../../icons/lucide/shield-check.svg") :
                                            section.key == "scrobbling" ? @image-url("../../icons/lucide/music.svg") :
                                            section.key == "game" ? @image-url("../../icons/lucide/gamepad-2.svg") :
                                            section.key == "artwork" ? @image-url("../../icons/lucide/image.svg") :
                                            section.key == "launcher" ? @image-url("../../icons/lucide/headphones.svg") :
                                            section.key == "network" ? @image-url("../../icons/lucide/network.svg") :
                                            @image-url("../../icons/lucide/database-backup.svg");
                                        colorize: section.key == "metadata" ? #38d4df :
                                            section.key == "discord" ? #a6acff :
                                            section.key == "scrobbling" ? #ff757c :
                                            section.key == "game" ? #bda3ff :
                                            section.key == "artwork" ? #ffaf52 :
                                            section.key == "launcher" ? #38d4df : section.key == "network" ? #a6acff : #61d99d;
                                    }
                                    Text { text: section.title; vertical-alignment: center; color: #ffffff; font-size: 15px; font-weight: 650; horizontal-stretch: 1; }
                                    Image {
                                        width: 18px; height: 38px; image-fit: contain;
                                        colorize: hit.has-hover ? #ffffff : #bcbcbc;
                                        source: section.expanded ? @image-url("../../icons/lucide/chevron-down.svg")
                                            : @image-url("../../icons/lucide/chevron-right.svg");
                                    }
                                }
                                hit := TouchArea {
                                    mouse-cursor: pointer;
                                    clicked => { root.toggle-section(section.key); }
                                }
                                keyboard := FocusScope {
                                    width: 0px;
                                    key-pressed(event) => {
                                        if (event.text == Key.Space || event.text == Key.Return
                                            || (event.text == Key.RightArrow && !section.expanded)
                                            || (event.text == Key.LeftArrow && section.expanded)) {
                                            root.toggle-section(section.key);
                                            return accept;
                                        }
                                        return reject;
                                    }
                                }
                            }
                            for row in section.rows : VerticalLayout {
                              padding-left: 8px; padding-right: 8px; spacing: 5px;
                              if row.kind == "action" : HorizontalLayout {
                                spacing: 6px;
                                Button { text: row.label; primary: row.key=="launch_amazon_devtools" || row.key == "lastfm_auth" || row.key == "listenbrainz_url"; enabled: !root.busy; clicked => { root.run-action(row.key); } }
                                if row.second-key != "" : Button { text: row.second-label; primary: row.second-key == "lastfm_complete_auth" || row.second-key == "validate_lb_token"; enabled: !root.busy; clicked => { root.run-action(row.second-key); } }
                              }
                              if row.kind != "action" : HorizontalLayout {
                                spacing: 8px;
                                VerticalLayout {
                                    horizontal-stretch: 1;
                                    Text { text: row.label; color: #e4e4e4; font-size: 13px; wrap: word-wrap; }
                                    if row.detail != "" : Text { text: row.detail; color: #999999; font-size: 11px; wrap: word-wrap; }
                                }
                                if row.kind == "bool" : Rectangle {
                                    width: 40px; height: 22px; border-radius: 11px;
                                    background: row.checked ? #5865f2 : #555555;
                                    accessible-role: switch;
                                    accessible-label: row.label;
                                    accessible-enabled: !root.busy;
                                    accessible-checkable: true;
                                    accessible-checked: row.checked;
                                    accessible-action-default => { if (!root.busy) { root.edit(row.key, row.checked ? "false" : "true"); } }
                                    forward-focus: switch-focus;
                                    Rectangle {
                                        x: row.checked ? 20px : 2px; y: 2px;
                                        width: 18px; height: 18px; border-radius: 9px; background: #ffffff;
                                    }
                                    TouchArea { enabled: !root.busy; clicked => { root.edit(row.key, row.checked ? "false" : "true"); } }
                                    switch-focus := FocusScope {
                                        enabled: !root.busy; width: 0px;
                                        key-pressed(event) => {
                                            if (event.text == Key.Space || event.text == Key.Return) {
                                                root.edit(row.key, row.checked ? "false" : "true");
                                                return accept;
                                            }
                                            return reject;
                                        }
                                    }
                                }
                            }
                              if row.kind == "text" || row.kind == "secret" : LineEdit {
                                text: row.value; enabled: !root.busy;
                                input-type: row.kind == "secret" ? password : text;
                                edited => { root.edit(row.key, self.text); }
                            }
                              if row.kind == "choice" : ComboBox {
                                model: row.options; current-index: row.selected; enabled: !root.busy;
                                selected(value) => { root.edit(row.key, value); }
                              }
                            }
                        }
                    }
                }
            }
            if root.status != "" : Text { text: root.status; color: #f0bf75; font-size: 11px; wrap: word-wrap; }
            HorizontalLayout {
                spacing: 8px;
                Text { text: root.dirty ? "Unsaved changes" : "Settings are up to date"; color: #aaaaaa; font-size: 11px; vertical-alignment: center; horizontal-stretch: 1; }
                Button { text: "Discard"; enabled: root.dirty && !root.busy; clicked => { root.discard(); } }
                Button { text: "Save"; primary: true; min-width:72px; enabled: root.dirty && !root.busy; clicked => { root.save(); } }
            }
        }
    }
}

#[derive(Default)]
struct Draft {
    base: Value,
    values: Value,
    token: String,
    candidates: Vec<(String, String)>,
    busy: bool,
    expanded: BTreeSet<String>,
    conflict: bool,
    confirm_clear: bool,
    status: String,
}

// Only these keys can be edited. Derived status fields and credentials are never
// copied from ui_config into a settings patch.
const CATEGORIES: &[(&str, &str)] = &[
    ("startup", "Startup & Presence"),
    ("metadata", "Amazon Metadata"),
    ("discord", "Discord & Song Links"),
    ("privacy", "Privacy"),
    ("scrobbling", "Scrobbling"),
    ("game", "Game Mode"),
    ("artwork", "Custom Album Art"),
    ("launcher", "Advanced Launcher"),
    ("network", "Network & Updates"),
    ("tools", "Backup & Support"),
];
const FIELDS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "start_on_startup",
        "Start on Windows startup",
        "Launch automatically when you log in",
        "bool",
        "startup",
    ),
    (
        "start_minimized",
        "Start minimized",
        "Start hidden in the system tray",
        "bool",
        "startup",
    ),
    (
        "animate_echo",
        "Animate Echo",
        "Playback and hover effects in RPC and Amazon Music",
        "bool",
        "startup",
    ),
    (
        "show_paused",
        "Show paused state",
        "Keep presence visible when music is paused",
        "bool",
        "startup",
    ),
    (
        "discord_status_display",
        "Discord status display",
        "",
        "choice",
        "startup",
    ),
    (
        "amazon_devtools_enabled",
        "Enhanced Amazon metadata",
        "Use local Amazon Music metadata",
        "bool",
        "metadata",
    ),
    (
        "amazon_devtools_auto_launch",
        "Reconnect automatically",
        "Retry when the metadata connection is unavailable",
        "bool",
        "metadata",
    ),
    (
        "notification_enrichment_enabled",
        "Notification fallback",
        "Read Amazon Music notifications locally when needed",
        "bool",
        "metadata",
    ),
    (
        "song_link_enabled",
        "Show listen button",
        "Add a listen link to Discord presence",
        "bool",
        "discord",
    ),
    (
        "song_link_provider",
        "Button source",
        "",
        "choice",
        "discord",
    ),
    (
        "amazon_music_link_region",
        "Amazon Music region",
        "",
        "choice",
        "discord",
    ),
    (
        "use_custom_client_id",
        "Use custom Discord application ID",
        "",
        "bool",
        "discord",
    ),
    (
        "discord_client_id",
        "Discord application ID",
        "",
        "text",
        "discord",
    ),
    (
        "privacy_private_session",
        "Private session",
        "Hide presence and protected activity",
        "bool",
        "privacy",
    ),
    (
        "privacy_disable_scrobbling",
        "Disable scrobbling while private",
        "Do not scrobble hidden tracks",
        "bool",
        "privacy",
    ),
    (
        "privacy_blocked_keywords",
        "Blocked keywords",
        "Comma-separated track, artist, or album keywords",
        "text",
        "privacy",
    ),
    (
        "lastfm_enabled",
        "Last.fm scrobbling",
        "Send tracks and now playing updates",
        "bool",
        "scrobbling",
    ),
    (
        "listenbrainz_enabled",
        "ListenBrainz scrobbling",
        "Send tracks and now playing updates",
        "bool",
        "scrobbling",
    ),
    (
        "listenbrainz_token",
        "ListenBrainz token",
        "Leave blank to keep the saved token",
        "secret",
        "scrobbling",
    ),
    (
        "game_mode_enabled",
        "Game Mode",
        "Suppress automatic wrong-song picker popups",
        "bool",
        "game",
    ),
    (
        "game_mode_processes",
        "Auto-enable for apps",
        "Comma-separated process names",
        "text",
        "game",
    ),
    (
        "custom_albums",
        "Custom album art",
        "Match album names or aliases to a custom cover image URL",
        "albums",
        "artwork",
    ),
    (
        "amazon_music_launcher_override",
        "Advanced launcher",
        "AppID or executable path; empty for automatic detection",
        "text",
        "launcher",
    ),
    (
        "automatic_update_checks",
        "Automatic update checks",
        "Check GitHub at startup",
        "bool",
        "network",
    ),
    (
        "deezer_lookup_enabled",
        "Deezer lookup",
        "Find fallback artwork, duration and links",
        "bool",
        "network",
    ),
    (
        "itunes_lookup_enabled",
        "iTunes artwork fallback",
        "Try iTunes when preferred artwork is unavailable",
        "bool",
        "network",
    ),
];

fn choices(key: &str) -> &'static [&'static str] {
    match key {
        "song_link_provider" => &["amazon", "deezer"],
        "amazon_music_link_region" => &[
            "com", "de", "co.uk", "fr", "it", "es", "co.jp", "ca", "com.au", "com.br", "com.mx",
        ],
        "discord_status_display" => &["artist", "album", "track", "application"],
        _ => &[],
    }
}
fn changed(d: &Draft) -> bool {
    !d.token.is_empty()
        || FIELDS
            .iter()
            .any(|(key, _, _, _, _)| *key != "listenbrainz_token" && d.values[*key] != d.base[*key])
}
fn row(key: &str, label: &str, detail: &str, kind: &str, d: &Draft) -> SettingRow {
    let value = if key == "listenbrainz_token" {
        d.token.clone()
    } else {
        d.values[key].as_str().unwrap_or_default().to_owned()
    };
    let opts = choices(key);
    SettingRow {
        key: key.into(),
        label: label.into(),
        detail: detail.into(),
        kind: kind.into(),
        checked: d.values[key] == true,
        selected: opts.iter().position(|v| *v == value).unwrap_or(0) as i32,
        options: ModelRc::new(VecModel::from(
            opts.iter()
                .map(|s| SharedString::from(*s))
                .collect::<Vec<_>>(),
        )),
        value: value.into(),
        second_key: "".into(),
        second_label: "".into(),
    }
}
fn category_rows(category: &str, d: &Draft) -> Vec<SettingRow> {
    let mut rows = Vec::new();
    for (key, label, detail, kind, group) in FIELDS {
        if *group != category {
            continue;
        }
        if *key == "notification_enrichment_enabled" {
            rows.push(row(
                "launch_amazon_devtools",
                "Launch Amazon Music",
                "",
                "action",
                d,
            ));
            let (action, label) = if d.base["amazon_devtools_launcher_installed"] == true {
                ("remove_launcher", "Remove shortcut")
            } else {
                ("install_launcher", "Add Start Menu shortcut")
            };
            rows.push(row(action, label, "", "action", d));
        }
        if (matches!(*key, "song_link_provider" | "amazon_music_link_region")
            && d.values["song_link_enabled"] != true)
            || (*key == "amazon_music_link_region" && d.values["song_link_provider"] != "amazon")
            || (*key == "discord_client_id" && d.values["use_custom_client_id"] != true)
            || (*key == "listenbrainz_token" && d.values["listenbrainz_enabled"] != true)
        {
            continue;
        }
        if *key == "custom_albums" {
            if let Some(albums) = d.values[*key].as_array() {
                for (index, album) in albums.iter().enumerate() {
                    for (field, title, description) in [
                        ("album", "Album", "Album name"),
                        ("aliases", "Alternative names", "Separate names with commas"),
                        ("art_url", "Cover image URL", "Image URL"),
                    ] {
                        let mut item = row(
                            &format!("album:{index}:{field}"),
                            title,
                            description,
                            "text",
                            d,
                        );
                        let value = if field == "aliases" {
                            match &album[field] {
                                Value::Array(values) => values
                                    .iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                Value::String(value) => value.clone(),
                                _ => String::new(),
                            }
                        } else {
                            album[field].as_str().unwrap_or_default().to_owned()
                        };
                        item.value = value.into();
                        rows.push(item);
                    }
                    rows.push(row(
                        &format!("remove_album:{index}"),
                        &format!("Remove album {}", index + 1),
                        "",
                        "action",
                        d,
                    ));
                }
            }
            rows.push(row("add_album", "Add Album Art", "", "action", d));
        } else {
            rows.push(row(key, label, detail, kind, d));
        }
        let actions: &[(&str, &str)] = match *key {
            "amazon_music_launcher_override" => &[
                ("get_launcher_candidates", "Choose launcher"),
                ("launcher_auto", "Use automatic detection"),
                ("test_amazon_launcher", "Test selected launcher"),
            ],
            "notification_enrichment_enabled" => &[("notification_help", "Notification setup")],
            "lastfm_enabled" if d.values["lastfm_enabled"] == true => &[
                ("lastfm_auth", "Authenticate"),
                ("lastfm_complete_auth", "Complete authentication"),
            ],
            "listenbrainz_token" => &[
                ("listenbrainz_url", "Get token"),
                ("validate_lb_token", "Validate token"),
            ],
            _ => &[],
        };
        for (action, text) in actions {
            rows.push(row(action, text, "", "action", d));
            if *action == "get_launcher_candidates" {
                for (index, (label, _)) in d.candidates.iter().enumerate() {
                    rows.push(row(&format!("candidate:{index}"), label, "", "action", d));
                }
            }
        }
    }
    match category {
        "scrobbling" => rows.push(row(
            "clear_scrobbling_tokens",
            "Clear scrobbling tokens",
            "",
            "action",
            d,
        )),
        "network" => rows.push(row(
            "check_for_updates",
            "Check for updates",
            "",
            "action",
            d,
        )),
        "tools" => {
            for (key, label) in [
                ("export_settings", "Export settings"),
                ("import_settings", "Import settings"),
                ("open_diagnostics", "Open Diagnostics"),
                ("wizard", "Run Setup Wizard"),
                ("report_issue", "Report issue"),
            ] {
                rows.push(row(key, label, "", "action", d));
            }
        }
        _ => (),
    }
    let mut section_rows: Vec<SettingRow> = Vec::new();
    for item in rows {
        if item.kind == "action"
            && !item.key.starts_with("candidate:")
            && section_rows.last().is_some_and(|previous| {
                previous.kind == "action"
                    && previous.second_key.is_empty()
                    && !previous.key.starts_with("candidate:")
            })
        {
            let previous = section_rows.last_mut().unwrap();
            previous.second_key = item.key;
            previous.second_label = item.label;
        } else {
            section_rows.push(item);
        }
    }
    section_rows
}

fn sections(d: &Draft) -> Vec<SettingSection> {
    CATEGORIES
        .iter()
        .map(|&(key, title)| {
            let expanded = d.expanded.contains(key);
            SettingSection {
                key: key.into(),
                title: title.into(),
                expanded,
                rows: if expanded {
                    ModelRc::new(VecModel::from(category_rows(key, d)))
                } else {
                    ModelRc::default()
                },
            }
        })
        .collect()
}

fn render(ui: &SettingsWindow, d: &Draft) {
    let sections = sections(d);
    ui.set_sections(ModelRc::new(VecModel::from(sections)));
    ui.set_dirty(changed(d));
    ui.set_busy(d.busy);
    ui.set_status(d.status.as_str().into());
}

fn initial_layout(store: &amrpc_config::Store) -> BTreeSet<String> {
    store
        .expanded_sections()
        .unwrap_or_else(|| BTreeSet::from(["startup".into(), "metadata".into()]))
}

fn layout_writer(app: crate::App) -> tokio::sync::watch::Sender<BTreeSet<String>> {
    let (writer, mut changes) = tokio::sync::watch::channel(BTreeSet::new());
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let expanded = changes.borrow_and_update().clone();
            let store = app.store.clone();
            if !matches!(
                tokio::task::spawn_blocking(move || store.save_expanded_sections(&expanded)).await,
                Ok(Ok(()))
            ) {
                app.log_line("[Settings] Could not save expanded categories.");
            }
        }
    });
    writer
}

pub struct Panel {
    ui: SettingsWindow,
    draft: Rc<RefCell<Draft>>,
}

impl Panel {
    pub fn new(app: crate::App) -> Result<Self, slint::PlatformError> {
        let ui = SettingsWindow::new()?;
        ui.set_brand(super::shell::brand(48));
        ui.on_echo_frame(super::echo::paint);
        ui.set_version(format!("v{}", env!("CARGO_PKG_VERSION")).into());
        let draft = Rc::new(RefCell::new(Draft {
            expanded: initial_layout(&app.store),
            ..Draft::default()
        }));
        {
            let weak = ui.as_weak();
            let d = draft.clone();
            let layout = layout_writer(app.clone());
            ui.on_toggle_section(move |key| {
                let mut d = d.borrow_mut();
                let key = key.as_str();
                if !d.expanded.remove(key) {
                    d.expanded.insert(key.into());
                }
                d.confirm_clear = false;
                layout.send_replace(d.expanded.clone());
                if let Some(ui) = weak.upgrade() {
                    render(&ui, &d);
                }
            });
        }
        {
            let weak = ui.as_weak();
            let d = draft.clone();
            ui.on_edit(move |key, value| {
                let mut d = d.borrow_mut();

                let key = key.as_str();
                if key == "listenbrainz_enabled" && value != "true" {
                    d.token.clear();
                }
                if key == "listenbrainz_token" {
                    d.token = value.to_string();
                } else if let Some(rest) = key.strip_prefix("album:") {
                    if let Some((index, field)) = rest.split_once(':')
                        && matches!(field, "album" | "aliases" | "art_url")
                        && let Some(album) = index.parse::<usize>().ok().and_then(|i| {
                            d.values["custom_albums"]
                                .as_array_mut()
                                .and_then(|a| a.get_mut(i))
                        })
                    {
                        album[field] = json!(value.as_str());
                    }
                } else if FIELDS.iter().any(|(k, _, _, _, _)| *k == key) {
                    let kind = FIELDS.iter().find(|(k, _, _, _, _)| *k == key).unwrap().3;
                    d.values[key] = if kind == "bool" {
                        json!(value == "true")
                    } else {
                        json!(value.as_str())
                    };
                }
                d.status.clear();
                let after = changed(&d);
                if let Some(ui) = weak.upgrade() {
                    if FIELDS.iter().any(|(k, _, _, kind, _)| {
                        *k == key && (*kind == "bool" || *k == "song_link_provider")
                    }) {
                        render(&ui, &d);
                    } else {
                        ui.set_dirty(after);
                        ui.set_status("".into());
                    }
                }
            });
        }
        {
            let weak = ui.as_weak();
            let d = draft.clone();
            let app = app.clone();
            ui.on_save(move || {
                let mut d = d.borrow_mut();
                if d.busy || !changed(&d) { return; }
                if d.conflict { d.status = "Settings changed elsewhere. Discard and review the latest settings before saving.".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); } return; }
                if d.values["custom_albums"] != d.base["custom_albums"] {
                    let invalid = d.values["custom_albums"].as_array().is_none_or(|albums| albums.iter().any(|album| ["album", "art_url"].iter().any(|key| album[*key].as_str().is_none_or(|s| s.trim().is_empty()))));
                    if invalid { d.status = "Each custom album needs an album name and cover image URL.".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); } return; }
                }
                if d.values["use_custom_client_id"] == true && !d.values["discord_client_id"].as_str().is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) {
                    d.status = "Enter a numeric Discord application ID.".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); } return;
                }
                let mut patch = serde_json::Map::new(); patch.insert("_revision".into(), d.base["_revision"].clone());
                for (key, _, _, _, _) in FIELDS { if *key != "listenbrainz_token" && d.values[*key] != d.base[*key] { patch.insert((*key).into(), d.values[*key].clone()); } }
                if d.values["listenbrainz_enabled"]==true && !d.token.is_empty() { patch.insert("listenbrainz_token".into(), json!(d.token)); }
                d.busy = true; d.status = "Saving...".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); }
                super::dispatch(&app, "settings", "save_settings", json!([patch]));
            });
        }
        {
            let weak = ui.as_weak();
            let d = draft.clone();
            let app = app.clone();
            ui.on_discard(move || {
                let mut d = d.borrow_mut();
                d.base = app.ui_config();
                d.values = d.base.clone();
                d.token.clear();
                d.conflict = false;
                d.status.clear();
                if let Some(ui) = weak.upgrade() {
                    render(&ui, &d);
                }
            });
        }
        {
            let weak = ui.as_weak();
            let d = draft.clone();
            let app = app.clone();
            ui.on_run_action(move |action| {
                let action = action.as_str(); let mut d = d.borrow_mut();
                if d.busy { return; }
                if action == "check_for_updates" && changed(&d) {
                    d.status = "Save or discard your changes before updating.".into();
                    if let Some(ui) = weak.upgrade() {render(&ui, &d);}
                    return;
                }
                if action == "add_album" || action.starts_with("remove_album:") {

                    if let Some(albums) = d.values["custom_albums"].as_array_mut() {
                        if action == "add_album" {
                            albums.push(json!({"album":"", "aliases":[], "art_url":""}));
                        } else if let Some(index) = action.strip_prefix("remove_album:").and_then(|i| i.parse::<usize>().ok()).filter(|i| *i < albums.len()) {
                            albums.remove(index);
                        }
                    }
                    d.status.clear();
                    if let Some(ui) = weak.upgrade() { render(&ui, &d); }
                        return;
                }
                if action == "wizard" {
                    if changed(&d) { d.status = "Save or discard your changes before opening setup.".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); } }
                    else { super::show("wizard"); }
                    return;
                }
                if action == "launcher_auto" || action.starts_with("candidate:") {
                    let value = if action == "launcher_auto" { Some(String::new()) } else {
                        action.strip_prefix("candidate:").and_then(|i| i.parse::<usize>().ok()).and_then(|i| d.candidates.get(i)).map(|(_, value)| value.clone())
                    };
                    if let Some(value) = value {
                        d.values["amazon_music_launcher_override"] = json!(value); d.status.clear();
                        if let Some(ui) = weak.upgrade() { render(&ui, &d); }
                            }
                    return;
                }
                if action == "clear_scrobbling_tokens" && !d.confirm_clear {
                    d.confirm_clear = true; d.status = "Select Clear scrobbling tokens again to disconnect both services.".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); } return;
                }
                // Operations that mutate settings or credentials must not race a draft.
                if changed(&d) && matches!(action, "import_settings" | "clear_scrobbling_tokens") {
                    d.status = "Save or discard your changes first.".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); } return;
                }
                let (name, args) = match action {
                    "install_launcher" => ("set_amazon_devtools_launcher", json!([true])),
                    "remove_launcher" => ("set_amazon_devtools_launcher", json!([false])),
                    "notification_help" => ("open_url", json!(["https://eripum9.github.io/Amazon-Music-Discord-RPC/wiki/notification-setup/"])),
                    "listenbrainz_url" => ("open_url", json!(["https://listenbrainz.org/settings/"])),
                    "report_issue" => ("open_url", json!(["https://github.com/eripum9/Amazon-Music-Discord-RPC/issues"])),
                    "validate_lb_token" => (action, json!([d.token])),
                    "launch_amazon_devtools" => (action,json!([d.values["amazon_devtools_enabled"]])),
                    "test_amazon_launcher" => (action, json!([d.values["amazon_music_launcher_override"]])),
                    "export_settings" => (action, json!([false])),
                    _ => (action, json!([])),
                };
                d.confirm_clear = false; d.busy = true; d.status = "Working...".into(); if let Some(ui) = weak.upgrade() { render(&ui, &d); }
                super::dispatch(&app, "settings", name, args);
            });
        }
        ui.on_close_panel(|| super::hide("settings"));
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
    pub fn update_source(&self, app: &crate::App) {
        let snapshot = app.snapshot.read().unwrap();
        let source = snapshot["devtools"]
            .as_str()
            .unwrap_or("Waiting for Amazon Music");
        self.ui
            .set_source(format!("Amazon metadata: {source}").into());
    }
    pub fn refresh(&self, app: &crate::App) {
        self.update_source(app);
        let latest = app.ui_config();
        let mut d = self.draft.borrow_mut();
        if d.busy {
            return;
        }
        if !changed(&d) {
            if d.base != latest {
                d.base = latest.clone();
                d.values = latest;
                d.conflict = false;
                render(&self.ui, &d);
            }
            return;
        }
        if d.base["_revision"] != latest["_revision"] {
            let mut conflict = false;
            for (key, _, _, _, _) in FIELDS {
                if *key == "listenbrainz_token" {
                    continue;
                }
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
                d.status = "Settings changed elsewhere. Discard and review before saving.".into();
            } else {
                d.base = latest;
            }
            render(&self.ui, &d);
        }
    }
    pub fn reply(&self, app: &crate::App, action: &str, value: Value) {
        let mut d = self.draft.borrow_mut();
        d.busy = false;
        if value["ok"] == false {
            d.status = value["error"]
                .as_str()
                .unwrap_or("Action failed")
                .to_owned();
            if d.status.contains("revision conflict") {
                d.conflict = true;
            }
        } else {
            d.status = match action {
                "save_settings" => {
                    d.token.clear();
                    d.base = app.ui_config();
                    d.values = d.base.clone();
                    d.conflict = false;
                    "Settings saved".into()
                }
                "validate_lb_token" => {
                    format!("Token valid: {}", value["user_name"].as_str().unwrap_or(""))
                }
                "check_for_updates" => {
                    if value["launched"] == true {
                        "Installer opened. Complete setup to update.".into()
                    } else if value["has_update"] == true {
                        format!(
                            "Update available: {}",
                            value["version"].as_str().unwrap_or("")
                        )
                    } else {
                        "No newer stable version available".into()
                    }
                }
                "set_amazon_devtools_launcher" => {
                    d.base["amazon_devtools_launcher_installed"] = value["installed"].clone();
                    "Start menu launcher updated".into()
                }
                "lastfm_auth" => "Authorize in your browser, then complete authentication.".into(),
                "lastfm_complete_auth" => {
                    let latest = app.ui_config();
                    for (key, _, _, _, _) in FIELDS {
                        if *key == "lastfm_enabled" || d.values[*key] == d.base[*key] {
                            d.values[*key] = latest[*key].clone();
                        } else if latest[*key] != d.base[*key] && latest[*key] != d.values[*key] {
                            d.conflict = true;
                        }
                    }
                    d.base = latest;
                    "Last.fm connected.".into()
                }
                "get_launcher_candidates" => {
                    d.candidates = value["candidates"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|entry| {
                            Some((
                                entry["label"].as_str()?.to_owned(),
                                entry["value"].as_str()?.to_owned(),
                            ))
                        })
                        .collect();
                    if d.candidates.is_empty() {
                        "No launchers found".into()
                    } else {
                        "Choose a launcher above, then save.".into()
                    }
                }
                _ => "Done".into(),
            };
            if matches!(action, "import_settings" | "clear_scrobbling_tokens") {
                d.base = app.ui_config();
                d.values = d.base.clone();
                d.conflict = false;
            }
        }
        render(&self.ui, &d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    #[test]
    fn layout_survives_restart_without_saving_settings() {
        let dir = tempfile::tempdir().unwrap();
        let open = || amrpc_config::Store::open(dir.path().into()).unwrap();
        let store = open();
        let original = store.snapshot();
        assert_eq!(
            initial_layout(&store),
            BTreeSet::from(["startup".into(), "metadata".into()])
        );
        for layout in [
            BTreeSet::from(["scrobbling".into(), "privacy".into()]),
            BTreeSet::new(),
        ] {
            store.save_expanded_sections(&layout).unwrap();
            let reopened = open();
            assert_eq!(initial_layout(&reopened), layout);
            assert_eq!(reopened.snapshot(), original);
        }
    }

    #[test]
    fn every_setting_is_reachable_and_folding_preserves_the_draft() {
        let mut d = Draft {
            expanded: CATEGORIES.iter().map(|(key, _)| key.to_string()).collect(),
            values: json!({"lastfm_enabled":true,"listenbrainz_enabled":true,
                "use_custom_client_id":true,"song_link_enabled":true,"song_link_provider":"amazon",
                "custom_albums":[{"album":"Sample"}]}),
            token: "unsaved".into(),
            ..Draft::default()
        };
        let categories = sections(&d);
        assert_eq!(d.expanded.len(), categories.len());
        for (key, _, _, _, category) in FIELDS {
            let group = categories.iter().find(|c| c.key == *category).unwrap();
            let field = if *key == "custom_albums" {
                "album:0:album"
            } else {
                key
            };
            assert!(group.rows.iter().any(|r| r.key == field), "missing {key}");
        }
        d.expanded.clear();
        assert!(
            sections(&d)
                .iter()
                .all(|s| !s.expanded && s.rows.row_count() == 0)
        );
        d.expanded.insert("scrobbling".into());
        let rows = category_rows("scrobbling", &d);
        for key in [
            "lastfm_enabled",
            "lastfm_auth",
            "listenbrainz_enabled",
            "clear_scrobbling_tokens",
        ] {
            assert!(rows.iter().any(|r| r.key == key));
        }
        assert!(
            rows.iter()
                .any(|r| r.key == "listenbrainz_token" && r.value == "unsaved")
        );
        assert!(changed(&d));
    }
}
