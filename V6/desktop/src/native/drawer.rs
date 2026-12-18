// MIT License - Copyright (c) 2026 eripum9
use crate::App;
use serde_json::{Value, json};
use slint::{ComponentHandle, VecModel};
use std::rc::Rc;

slint::slint! {
    #[edition = "1.19"]
    import { Echo } from "echo.slint";
    export struct Metric { label:string, value:string, tint:color }
    component Caption inherits Text {
        color:#9297a1; font-size:10px; font-weight:700; vertical-alignment:center;
    }
    component Line inherits Text {
        color:#f4f5f7; font-size:12px; vertical-alignment:center; overflow:elide;
    }
    component Card inherits Rectangle {
        background:#292b30; border-width:1px; border-color:#3a3d44; border-radius:8px;
    }
    export component Drawer inherits Window {
        title:"Amazon Music RPC"; no-frame:true; always-on-top:true;
        width:336px; height:464px; default-font-family:"Segoe UI";
        background:#202020;
        in property <string> status;
        in property <color> tint;
        in property <string> echo-mode;
        in property <bool> echo-beat;
        in property <bool> echo-motion;
        pure callback echo-frame(int, float, float, float, float, float, float) -> image;
        in property <string> song;
        in property <string> artist;
        in property <string> album;
        in property <bool> hidden-session;
        in property <bool> running;
        in property <bool> gaming;
        in property <[Metric]> metrics;
        callback action(string);
        Rectangle {
            border-color:#414141; border-width:1px; border-radius:10px;
            VerticalLayout {
                padding:14px; spacing:6px;
                HorizontalLayout {
                    height:26px; spacing:8px;
                    Echo {
                        width: 24px; height: 24px; mode: root.echo-mode; beat: root.echo-beat;
                        motion: root.echo-motion;
                        paint(size, phase, strength, light, flat, tilt, hop) => {
                            root.echo-frame(size, phase, strength, light, flat, tilt, hop)
                        }
                    }
                    Line {text:"Amazon Music RPC"; font-weight:700; font-size:14px; horizontal-stretch:1;}
                    Rectangle {
                        width:74px; height:22px; background:root.tint;border-radius:11px;
                        Line {text:root.status; horizontal-alignment:center; color:#151515; font-weight:750; font-size:10px;}
                    }
                }
                Card {
                    height:74px;
                    VerticalLayout {
                        padding:10px; spacing:2px;
                        Line {text:root.song;font-weight:700;font-size:14px;}
                        Line {text:root.artist;color:#d0d2d7;visible:root.artist!="";}
                        Line {text:root.album;color:#9297a1;font-size:11px;visible:root.album!="";}
                    }
                }
                Card {
                    height:55px;
                    HorizontalLayout {
                        padding:10px; spacing:8px;
                        VerticalLayout {
                            horizontal-stretch:1;
                            Line {text:"Private session"; font-weight:650;font-size:12px;}
                            Line {text:root.hidden-session ? "Discord presence is hidden" : "Hide Discord presence while enabled";color:#9297a1;font-size:10px;}
                        }
                        Rectangle {
                            width:43px; height:23px; border-radius:12px;
                            background: root.hidden-session ? #5865f2 : toggle.has-hover ? #777 : #50535a;
                            Rectangle {
                                x:root.hidden-session ? 22px : 3px; y:3px;
                                width:17px; height:17px; background:white; border-radius:9px;
                                animate x {duration:100ms;}
                            }
                        }
                    }
                    accessible-role:checkbox;accessible-label:"Private session";accessible-checked:root.hidden-session;
                    accessible-action-default => {root.action("private");}
                    toggle:=TouchArea {mouse-cursor:pointer;clicked=>{root.action("private");}}
                }
                Caption {text:"MINI DIAGNOSTICS";height:15px;}
                VerticalLayout {
                    height:102px;
                    for row in root.metrics: HorizontalLayout {
                        spacing:7px;
                        Rectangle {width:6px; Rectangle {width:6px; height:6px; y:(parent.height - self.height) / 2; border-radius:3px; background:row.tint;}}
                        Line {text:row.label;color:#aeb2bb;width:68px;font-size:11px;}
                        Line {text:row.value;horizontal-alignment:right;horizontal-stretch:1;font-weight:600;font-size:11px;color:#e3e5e9;}
                    }
                }
                Rectangle {height:1px; background:#3a3d44;}
                Caption {text:"ACTIONS";height:15px;}
                Rectangle {
                    for label[i] in ["Settings","Diagnostics","Amazon","Wrong Song",root.running?"Stop RPC":"Start RPC","Updates","Game Mode","Quit"]: Rectangle {
                        width:(parent.width - 18px) / 4; height:48px;
                        x:mod(i,4) * (self.width + 6px);
                        y:floor(i / 4) * 54px;
                        border-width:1px;
                        border-color:i==7 ? #63383d : (i==4 && root.running) || (i==6 && root.gaming) ? #425789 : #3c3f46;
                        border-radius:6px;
                        background:hit.pressed ? #51545c : hit.has-hover ? (i==7 ? #5c3036 : #3e4659) : i==7 ? #30272a : (i==4 && root.running) || (i==6 && root.gaming) ? #283548 : #303238;
                        accessible-role:button;accessible-label:label;
                        property <string> command:["settings","diagnostics","launch_amazon","wrong_song","toggle_rpc","updates","game_mode","quit"][i];
                        accessible-action-default => {root.action(command);}
                        VerticalLayout {
                            alignment:center; spacing:1px;
                            Image {
                                height:16px;image-fit:contain;horizontal-alignment:center;colorize:i==7 ? #ff9797 : i==4 || i==6 ? #a6acff : #dedede;
                                source:[@image-url("../../icons/lucide/settings.svg"),@image-url("../../icons/lucide/activity.svg"),@image-url("../../icons/lucide/external-link.svg"),@image-url("../../icons/lucide/pencil-line.svg"),root.running?@image-url("../../icons/lucide/circle-pause.svg"):@image-url("../../icons/lucide/circle-play.svg"),@image-url("../../icons/lucide/refresh-cw.svg"),@image-url("../../icons/lucide/gamepad-2.svg"),@image-url("../../icons/lucide/log-out.svg")][i];
                            }
                            Line {text:label; font-size:11px; font-weight:650; color:i==7 ? #f0959d : white; horizontal-alignment:center;}
                        }
                        hit:=TouchArea {mouse-cursor:pointer;clicked=>{root.action(parent.command);}}
                    }
                }
            }
        }
    }
}

pub struct Panel(Drawer);
fn tint(s: &str) -> slint::Color {
    let (r, g, b) = match s.to_lowercase().as_str() {
        "running" | "connected" | "found" | "standard" | "amazon metadata" => (67, 181, 129),
        "private" | "paused" | "waiting" | "retrying" => (250, 166, 26),
        "disconnected" | "stopped" | "unavailable" | "error" => (240, 71, 71),
        _ => (150, 150, 150),
    };
    slint::Color::from_rgb_u8(r, g, b)
}
fn clock(s: f64) -> String {
    let t = s as u64;
    format!("{}:{:02}", t / 60, t % 60)
}
pub(super) fn source_label(source: &str) -> String {
    match source.to_ascii_lowercase().as_str() {
        "smtc" | "native_backend" => "Windows media controls".into(),
        "cdp" | "amazon_devtools" => "Amazon Music player".into(),
        "notification" | "toast" => "Amazon Music notifications".into(),
        "" => "Waiting".into(),
        _ => source
            .split(['_', '-'])
            .map(|part| {
                let mut chars = part.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

impl Panel {
    pub fn new(app: App) -> Result<Self, slint::PlatformError> {
        let ui = Drawer::new()?;
        ui.on_echo_frame(super::echo::paint);
        ui.on_action(move |action| super::dispatch(&app, "drawer", action.as_str(), json!([])));
        Ok(Self(ui))
    }
    pub fn echo(&self, mode: &str, beat: bool, motion: bool) {
        let ui = &self.0;
        ui.set_echo_motion(motion);
        ui.set_echo_mode(mode.into());
        ui.set_echo_beat(beat);
    }
    pub fn window(&self) -> &slint::Window {
        self.0.window()
    }
    pub fn refresh(&self, app: &App) {
        let s = app.snapshot.read().unwrap();
        let private =
            s["private"] == true || app.public.read().unwrap()["privacy_private_session"] == true;
        let running = s["rpc"] == true;
        let t = if private { &Value::Null } else { &s["track"] };
        let text = |v: &Value, default: &str| {
            v.as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(default)
                .to_owned()
        };
        let status = if private {
            "Private"
        } else if t["status"] == "paused" {
            "Paused"
        } else if running {
            "Running"
        } else {
            "Stopped"
        };
        self.0.set_status(status.into());
        self.0.set_tint(tint(status));
        self.0.set_hidden_session(private);
        self.0.set_running(running);
        self.0.set_gaming(s["game"] == true);
        self.0.set_song(
            text(
                &t["title"],
                if private {
                    "Private session"
                } else {
                    "No track detected"
                },
            )
            .into(),
        );
        self.0.set_artist(
            text(
                &t["artist"],
                if private {
                    "Discord presence is hidden"
                } else if running {
                    "Waiting for Amazon Music"
                } else {
                    "Start RPC to resume"
                },
            )
            .into(),
        );
        let source = source_label(t["source"].as_str().unwrap_or(""));
        let mut meta = text(&t["album"], "");
        if let (Some(pos), Some(end)) = (t["position"].as_f64(), t["duration"].as_f64())
            && end > 0.
        {
            if !meta.is_empty() {
                meta.push_str(" \u{b7} ");
            }
            meta.push_str(&format!("{} / {}", clock(pos), clock(end)));
        }
        self.0.set_album(meta.into());
        let rows = [
            (
                "RPC",
                if running { "Running" } else { "Stopped" }.to_owned(),
            ),
            (
                "Discord",
                if s["discord"] == true {
                    "Connected"
                } else {
                    "Disconnected"
                }
                .to_owned(),
            ),
            (
                "DevTools",
                source_label(s["devtools"].as_str().unwrap_or("")),
            ),
            ("Source", source),
            (
                "Privacy",
                if private { "Private" } else { "Standard" }.to_owned(),
            ),
        ];
        self.0.set_metrics(
            Rc::new(VecModel::from(
                rows.into_iter()
                    .map(|(label, value)| Metric {
                        label: label.into(),
                        tint: tint(&value),
                        value: value.into(),
                    })
                    .collect::<Vec<_>>(),
            ))
            .into(),
        );
    }
    pub fn reply(&self, _: &App, _: &str, _: Value) {}
}
