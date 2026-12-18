// MIT License - Copyright (c) 2026 eripum9
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{cell::Cell, rc::Rc};

slint::slint! {
    #[edition = "1.19"]
    import { Echo } from "echo.slint";
    import { Button, ScrollView, CheckBox, Palette } from "std-widgets.slint";

    export struct Card { label: string, value: string, detail: string, state: string }
    export struct TestRow { name: string, detail: string, status: string }

    export component DiagnosticsWindow inherits Window {
        in property <image> brand;
        in property <string> echo-mode;
        in property <bool> echo-beat;
        in property <bool> echo-motion;
        pure callback echo-frame(int, float, float, float, float, float, float) -> image;
        icon:root.brand;
        title: "Diagnostics - Amazon Music RPC";
        preferred-width: 940px; preferred-height: 700px; min-width: 700px; min-height: 520px;
        background: #202020;
        default-font-family: "Segoe UI";
        init => { Palette.color-scheme = ColorScheme.dark; }
        in property <[Card]> cards;
        in property <[TestRow]> results;
        in property <string> version;
        in property <string> track-title: "No current track";
        in property <string> track-meta: "Waiting for Amazon Music";
        in property <string> paths;
        in property <string> log;
        in property <string> status: "";
        in-out property <bool> paused: false;
        in-out property <bool> tests-visible: false;
        in-out property <bool> warning-visible: false;
        in-out property <bool> warning-dismiss: false;
        callback action(string);

        VerticalLayout {
            padding: 18px; spacing: 10px;
            HorizontalLayout {
                height: 48px; spacing: 10px;
                Echo {
                    width: 46px; height: 46px; mode: root.echo-mode; beat: root.echo-beat;
                    motion: root.echo-motion;
                    paint(size, phase, strength, light, flat, tilt, hop) => {
                        root.echo-frame(size, phase, strength, light, flat, tilt, hop)
                    }
                }
                VerticalLayout {
                    horizontal-stretch: 1; spacing: 2px;
                    Text { text: "Diagnostics"; color: white; font-size: 19px; font-weight: 700; }
                    Text { text: "Amazon Music RPC"; color: #aaaaaa; font-size: 11px; }
                }
                Rectangle {
                    width: 88px; height: 26px; border-radius: 5px; background: #383838;
                    Text { text: "v" + root.version; color: #bbbbbb; font-size: 10px; horizontal-alignment: center; vertical-alignment: center; overflow: elide; }
                }
            }
            HorizontalLayout {
                spacing: 6px; alignment: start;
                Button { text: "Refresh"; clicked => { root.action("refresh"); } }
                Button { text: "Export Report"; clicked => { root.action("export_diagnostics_report"); } }
                Button { text: "Tests"; clicked => { root.action("tests"); } }
                Button { text: "Report Issue"; clicked => { root.action("open_report_issue"); } }
                Button { text: root.paused ? "Resume Log" : "Pause Log"; clicked => { root.paused = !root.paused; if (!root.paused) { root.action("refresh"); } } }
                Rectangle { horizontal-stretch: 1; }
                Button { text: "Close"; clicked => { root.action("close"); } }
            }
            body := ScrollView {
                vertical-stretch: 1;
                content-width: self.width;
                VerticalLayout {
                    padding: 2px; spacing: 10px; alignment: start;
                    for row in [0, 1, 2] : HorizontalLayout {
                        spacing: 10px;
                        for col in [0, 1, 2] : status-card := Rectangle {
                            property <Card> card: root.cards[row * 3 + col];
                            height: 96px; min-width: 100px; preferred-width: 200px; horizontal-stretch: 1; background: #2d2d2d;
                            border-color: #3d3d3d; border-width: 1px; border-radius: 8px;
                            VerticalLayout {
                                padding: 12px; spacing: 4px; alignment: start;
                                HorizontalLayout {
                                    height: 20px; spacing: 8px;
                                    Image {
                                        width: 17px; height: 17px; image-fit: contain;
                                        source: status-card.card.label == "RPC" ? @image-url("../../icons/lucide/activity.svg") :
                                            status-card.card.label == "Discord" ? @image-url("../../icons/lucide/message-circle.svg") :
                                            status-card.card.label == "Amazon Music" ? @image-url("../../icons/lucide/music.svg") :
                                            status-card.card.label == "Source" ? @image-url("../../icons/lucide/headphones.svg") :
                                            status-card.card.label == "Notifications" ? @image-url("../../icons/lucide/monitor.svg") :
                                            status-card.card.label == "Amazon Metadata" ? @image-url("../../icons/lucide/audio-lines.svg") :
                                            status-card.card.label == "Privacy" ? @image-url("../../icons/lucide/shield-check.svg") :
                                            status-card.card.label == "Artwork" ? @image-url("../../icons/lucide/image.svg") : @image-url("../../icons/lucide/disc-3.svg");
                                        colorize: status-card.card.label == "Privacy" ? #61d99d : status-card.card.label == "Amazon Music" || status-card.card.label == "Source" || status-card.card.label == "Amazon Metadata" ? #38d4df : status-card.card.label == "Scrobbling" ? #ffaf52 : #a6acff;
                                    }
                                    Text { text: status-card.card.label; color: #e4e4e4; font-size: 12px; font-weight: 650; overflow: elide; vertical-alignment: center; horizontal-stretch: 1; }
                                }
                                HorizontalLayout {
                                    height: 20px; spacing: 8px;
                                    Rectangle {
                                        width: 8px; height: 20px;
                                        Rectangle {
                                            width: 8px; height: 8px; y: (parent.height - self.height) / 2;
                                            border-radius: 4px;
                                            background: status-card.card.state == "good" ? #43b581 : status-card.card.state == "bad" ? #f04747 : status-card.card.state == "idle" ? #999999 : #faa61a;
                                        }
                                    }
                                    Text { text: status-card.card.value; color: white; font-size: 15px; font-weight: 650; vertical-alignment: center; overflow: elide; horizontal-stretch: 1; }
                                }
                                Text { text: status-card.card.detail; color: #aaaaaa; font-size: 11px; overflow: elide; }
                            }
                        }
                    }
                    Rectangle {
                        height: 64px; background: #2d2d2d; border-color: #3d3d3d; border-width: 1px; border-radius: 8px;
                        HorizontalLayout {
                            padding: 12px; spacing: 10px;
                            Image { source: @image-url("../../icons/lucide/music.svg"); colorize: #38d4df; width: 17px; height: 17px; image-fit: contain; }
                            VerticalLayout {
                                horizontal-stretch: 1;
                                Text { text: root.track-title; color: white; font-weight: 600; overflow: elide; }
                                Text { text: root.track-meta; color: #aaaaaa; font-size: 11px; overflow: elide; }
                            }
                            Text { text: root.paths; color: #aaaaaa; font-size: 10px; horizontal-alignment: right; vertical-alignment: center; overflow: elide; }
                        }
                    }
                    if root.tests-visible : Rectangle {
                        min-height: tests-layout.preferred-height; background: #2d2d2d; border-color: #3d3d3d; border-width: 1px; border-radius: 8px;
                        tests-layout := VerticalLayout {
                            padding: 12px; spacing: 8px;
                            HorizontalLayout {
                                spacing: 8px;
                                Image { source: @image-url("../../icons/lucide/activity.svg"); colorize: #a6acff; width: 17px; height: 17px; image-fit: contain; }
                                Text { text: "Development Tests"; color: white; font-size: 15px; font-weight: 650; vertical-alignment: center; horizontal-stretch: 1; }
                                Button { text: "Run Tests"; primary: true; clicked => { root.action("run_tests"); } }
                                Button { text: "Hide"; clicked => { root.tests-visible = false; } }
                            }
                            HorizontalLayout {
                                spacing: 8px; alignment: start;
                                Button { text: "Reset Intro"; clicked => { root.action("reset_intro"); } }
                                Button { text: "Reset Tests Warning"; clicked => { root.action("reset_warning"); } }
                                Button { text: "Clear Private Session"; clicked => { root.action("clear_private"); } }
                            }
                            for result in root.results : VerticalLayout {
                                spacing: 2px;
                                Text { text: result.name + "  (" + result.status + ")"; color: result.status == "pass" ? #76d99a : #e8c67a; font-size: 12px; font-weight: 600; }
                                Text { text: result.detail; color: #aaaaaa; font-size: 11px; wrap: word-wrap; }
                            }
                        }
                    }
                    Rectangle {
                        height: max(150px, body.height - 398px); background: #181818; border-color: #3d3d3d; border-width: 1px; border-radius: 8px;
                        VerticalLayout {
                            padding: 12px; spacing: 8px;
                            HorizontalLayout {
                                spacing: 8px;
                                Image { source: @image-url("../../icons/lucide/activity.svg"); colorize: #61d99d; width: 17px; height: 17px; image-fit: contain; }
                                Text { text: "Console"; color: white; font-weight: 650; horizontal-stretch: 1; }
                                Text { text: "console.log  " + root.status; color: #aaaaaa; font-size: 11px; }
                            }
                            ScrollView {
                                content-width: self.width;
                                Text { x: 0px; y: 0px; width: parent.width; vertical-alignment:top; horizontal-alignment:left; text: root.log; color: #cccccc; font-family: "Consolas"; font-size: 11px; wrap: word-wrap; }
                            }
                        }
                    }
                }
            }
        }
        if root.warning-visible : Rectangle {
            background: #121212b0;
            TouchArea {}
            Rectangle {
                width: 440px; height: 220px; x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
                background: #2d2d2d; border-color: #4a4a4a; border-width: 1px; border-radius: 6px;
                VerticalLayout {
                    padding: 20px; spacing: 12px;
                    Text { text: "Development Area"; color: white; font-size: 18px; font-weight: 600; }
                    Text { text: "This area is meant for development. Only continue if you know what you are doing."; color: #bbbbbb; font-size: 13px; wrap: word-wrap; }
                    CheckBox { text: "Don't show again"; checked <=> root.warning-dismiss; }
                    HorizontalLayout {
                        alignment: end; spacing: 8px;
                        Button { text: "Cancel"; clicked => { root.warning-visible = false; } }
                        Button { text: "Continue"; primary: true; clicked => { root.action("accept_warning"); } }
                    }
                }
            }
        }
    }
}

pub struct Panel {
    ui: DiagnosticsWindow,
    config_write: Rc<Cell<u8>>,
}

fn str_value(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

impl Panel {
    pub fn new(app: crate::App) -> Result<Self, slint::PlatformError> {
        let ui = DiagnosticsWindow::new()?;
        ui.set_brand(super::shell::brand(46));
        ui.on_echo_frame(super::echo::paint);
        let weak = ui.as_weak();
        let config_write = Rc::new(Cell::new(0));
        let pending = config_write.clone();
        ui.on_action(move |action| {
            let Some(ui) = weak.upgrade() else { return };
            let action = action.as_str();
            match action {
                "close" => super::hide("diagnostics"),
                "refresh" => update(&ui, &app),
                "tests" => super::dispatch(&app, "diagnostics", "get_test_warning", json!([])),
                "accept_warning" => {
                    ui.set_warning_visible(false);
                    ui.set_tests_visible(true);
                    if ui.get_warning_dismiss() {
                        super::dispatch(&app, "diagnostics", "dismiss_test_warning", json!([]));
                    }
                    ui.set_status("Running tests...".into());
                    super::dispatch(&app, "diagnostics", "run_tests", json!([]));
                }
                "reset_intro" => {
                    if pending.get() != 0 {
                        return;
                    }
                    pending.set(1);
                    super::dispatch(
                        &app,
                        "diagnostics",
                        "set_config_flag",
                        json!(["intro_seen", false]),
                    );
                }
                "reset_warning" | "clear_private" => {
                    if pending.get() != 0 {
                        return;
                    }
                    pending.set(3);
                    let key = if action == "reset_warning" {
                        "diagnostics_tests_warning_dismissed"
                    } else {
                        "privacy_private_session"
                    };
                    super::dispatch(&app, "diagnostics", "set_config_flag", json!([key, false]));
                }
                "run_tests" | "export_diagnostics_report" | "open_report_issue" => {
                    ui.set_status(
                        if action == "run_tests" {
                            "Running tests..."
                        } else {
                            "Working..."
                        }
                        .into(),
                    );
                    super::dispatch(&app, "diagnostics", action, json!([]));
                }
                _ => {}
            }
        });
        Ok(Self { ui, config_write })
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
        update(&self.ui, app);
    }

    pub fn reply(&self, app: &crate::App, action: &str, value: Value) {
        if value["ok"] == false {
            if action == "set_config_flag" {
                self.config_write.set(0);
            }
            self.ui.set_status(str_value(&value["error"]).into());
            return;
        }
        match action {
            "get_test_warning" => {
                if value["dismissed"] == true {
                    self.ui.set_tests_visible(true);
                    self.ui.set_status("Running tests...".into());
                    super::dispatch(app, "diagnostics", "run_tests", json!([]));
                } else {
                    self.ui.set_warning_dismiss(false);
                    self.ui.set_warning_visible(true);
                }
            }
            "run_tests" => {
                let rows = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|r| TestRow {
                        name: str_value(&r["name"]).into(),
                        detail: str_value(&r["detail"]).into(),
                        status: str_value(&r["status"]).into(),
                    })
                    .collect::<Vec<_>>();
                self.ui.set_results(ModelRc::new(VecModel::from(rows)));
                self.ui.set_status("Tests complete".into());
            }
            "set_config_flag" if self.config_write.get() == 1 => {
                self.config_write.set(2);
                super::dispatch(
                    app,
                    "diagnostics",
                    "set_config_flag",
                    json!(["setup_wizard_seen", false]),
                );
            }
            "set_config_flag" => {
                self.config_write.set(0);
                self.ui.set_status("Setting updated".into());
            }
            "export_diagnostics_report" => self.ui.set_status("Report exported".into()),
            "open_report_issue" => self.ui.set_status("Issue page opened".into()),
            _ => {}
        }
    }
}

fn update(ui: &DiagnosticsWindow, app: &crate::App) {
    let snapshot = app.snapshot.read().unwrap().clone();
    let cards = snapshot["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Card {
            label: str_value(&c["label"]).into(),
            value: if c["label"] == "Source" {
                super::drawer::source_label(str_value(&c["value"])).into()
            } else {
                str_value(&c["value"]).into()
            },
            detail: str_value(&c["detail"]).into(),
            state: str_value(&c["state"]).into(),
        })
        .collect::<Vec<_>>();
    ui.set_cards(ModelRc::new(VecModel::from(cards)));
    ui.set_version(str_value(&snapshot["app_version"]).into());
    let track = &snapshot["track"];
    let title = str_value(&track["title"]);
    ui.set_track_title(
        if title.is_empty() {
            "No current track"
        } else {
            title
        }
        .into(),
    );
    let meta = ["artist", "album", "status"]
        .iter()
        .map(|k| str_value(&track[*k]))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    ui.set_track_meta(if meta.is_empty() {
        "Waiting for Amazon Music".into()
    } else {
        SharedString::from(meta)
    });
    ui.set_paths(
        format!(
            "{}\n{}",
            str_value(&snapshot["updated_at_text"]),
            str_value(&snapshot["log_path"])
        )
        .into(),
    );
    if !ui.get_paused() {
        let log = app.log.lock().unwrap();
        ui.set_log(log.as_str().into());
    }
}
