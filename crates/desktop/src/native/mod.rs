// MIT License - Copyright (c) 2026 eripum9
mod diagnostics;
mod drawer;
mod echo;
mod picker;
mod settings;
mod shell;
mod wizard;

use crate::{App, bridge};
use serde_json::{Value, json};
use slint::{
    Window,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            event::{ElementState, WindowEvent},
            keyboard::{Key, NamedKey},
        },
    },
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

trait View {
    fn window(&self) -> &Window;
    fn echo(&self, mode: &str, beat: bool, motion: bool);
    fn source(&self, _: &App) {}
    fn refresh(&self, app: &App);
    fn reply(&self, app: &App, action: &str, value: Value);
}
macro_rules! panel {
    ($module:ident) => {
        impl View for $module::Panel {
            fn echo(&self, mode: &str, beat: bool, motion: bool) {
                self.echo(mode, beat, motion)
            }
            fn window(&self) -> &Window {
                self.window()
            }
            fn refresh(&self, app: &App) {
                self.refresh(app)
            }
            fn reply(&self, app: &App, action: &str, value: Value) {
                self.reply(app, action, value)
            }
        }
    };
}
impl View for settings::Panel {
    fn echo(&self, mode: &str, beat: bool, motion: bool) {
        self.echo(mode, beat, motion)
    }
    fn window(&self) -> &Window {
        self.window()
    }
    fn refresh(&self, app: &App) {
        self.refresh(app)
    }
    fn reply(&self, app: &App, action: &str, value: Value) {
        self.reply(app, action, value)
    }
    fn source(&self, app: &App) {
        self.update_source(app)
    }
}
panel!(diagnostics);
panel!(picker);
panel!(drawer);
panel!(wizard);

struct Desktop {
    app: App,
    views: RefCell<HashMap<&'static str, Rc<dyn View>>>,
    blur: RefCell<Option<Instant>>,
    pending: RefCell<HashMap<&'static str, Instant>>,
}
thread_local! { static DESKTOP:RefCell<Option<Desktop>>=const{RefCell::new(None)}; }

fn on_ui(f: impl FnOnce(&Desktop) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        DESKTOP.with_borrow(|d| {
            if let Some(d) = d {
                f(d)
            }
        })
    });
}
pub fn initialize(app: App) -> Result<tray_icon::TrayIcon, Box<dyn std::error::Error>> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
    DESKTOP.set(Some(Desktop {
        app,
        views: Default::default(),
        blur: Default::default(),
        pending: Default::default(),
    }));
    shell::tray()
}
pub fn shutdown() {
    DESKTOP.set(None);
}

pub fn refresh(config: bool) {
    on_ui(move |d| {
        let private = d.app.public.read().unwrap()["privacy_private_session"] == true
            || d.app.snapshot.read().unwrap()["private"] == true;
        for (label, panel) in d.views.borrow().iter() {
            if panel.window().is_visible() {
                d.update_echo(panel.as_ref());
            }
            if panel.window().is_visible() && *label == "settings" && !config {
                panel.source(&d.app);
            } else if (panel.window().is_visible() || private) && (config || *label != "settings") {
                panel.refresh(&d.app);
            }
        }
    })
}
pub fn show(label: &'static str) {
    let start = Instant::now();
    on_ui(move |d| d.display(label, start));
}
pub fn hide(label: &'static str) {
    on_ui(move |d| d.hide(label));
}
pub fn route(mode: &'static str) {
    match mode {
        "quit" => on_ui(|d| dispatch(&d.app, "drawer", "quit", json!([]))),
        "launch" => on_ui(|d| dispatch(&d.app, "drawer", "launch_amazon", json!([]))),
        "settings" | "drawer" | "diagnostics" | "picker" | "wizard" => show(mode),
        _ => (),
    }
}
fn toggle_drawer() {
    let start = Instant::now();
    on_ui(move |d| {
        if d.views
            .borrow()
            .get("drawer")
            .is_some_and(|p| p.window().is_visible())
        {
            d.hide("drawer");
        } else if !d
            .blur
            .take()
            .is_some_and(|t| t.elapsed() < Duration::from_millis(220))
        {
            d.display("drawer", start);
        }
    })
}
fn dispatch(app: &App, label: &'static str, action: &str, args: Value) {
    let app = app.clone();
    let action = action.to_owned();
    let search = (action == "search").then(|| app.search.subscribe());
    tokio::spawn(async move {
        if let Some(mut pending) = search {
            tokio::select! {
                biased;
                _=pending.changed()=>return,
                _=tokio::time::sleep(Duration::from_millis(220))=>{}
            }
        }
        let context = if action == "search" {
            Some((args[0].clone(), args[3].clone()))
        } else {
            None
        };
        let scope = if label == "wizard" { "settings" } else { label };
        let mut reply = bridge::handle(&app, scope, &action, args)
            .await
            .unwrap_or_else(|error| json!({"ok":false,"error":error}));
        if let Some((generation, id)) = context {
            reply["generation"] = generation;
            reply["request_id"] = id;
        }
        if label == "drawer"
            && let Some(message) = reply["error"].as_str()
        {
            rfd::AsyncMessageDialog::new()
                .set_title("Amazon Music RPC")
                .set_description(message)
                .show()
                .await;
        }
        on_ui(move |d| {
            if let Some(panel) = d.views.borrow().get(label) {
                panel.reply(&d.app, &action, reply)
            }
        });
    });
}

impl Desktop {
    fn update_echo(&self, panel: &dyn View) {
        let animate = self.app.public.read().unwrap()["animate_echo"] == true;
        let snapshot = self.app.snapshot.read().unwrap();
        let mode = snapshot["echo"].as_str().unwrap_or("idle");
        panel.echo(
            mode,
            snapshot["beat"] == true,
            !panel.window().is_minimized() && animate,
        );
    }

    fn hide(&self, label: &str) {
        if matches!(label, "picker" | "wizard") {
            if label == "picker" {
                self.app.cancel_search();
            }
            if let Some(panel) = self.views.borrow_mut().remove(label) {
                let _ = panel.window().hide();
            }
            return;
        }
        if let Some(panel) = self.views.borrow().get(label) {
            panel.echo("idle", false, false);
            let _ = panel.window().hide();
        }
    }
    fn create(&self, label: &'static str) -> Result<Rc<dyn View>, slint::PlatformError> {
        let app = self.app.clone();
        let panel: Rc<dyn View> = match label {
            "settings" => Rc::new(settings::Panel::new(app)?),
            "diagnostics" => Rc::new(diagnostics::Panel::new(app)?),
            "picker" => Rc::new(picker::Panel::new(app)?),
            "drawer" => Rc::new(drawer::Panel::new(app)?),
            "wizard" => Rc::new(wizard::Panel::new(app)?),
            _ => unreachable!(),
        };
        let w = panel.window();
        w.on_close_requested(move || {
            hide(label);
            slint::CloseRequestResponse::KeepWindowShown
        });
        let resize = matches!(label, "settings" | "diagnostics");
        let app = self.app.clone();
        if resize {
            let config = app.config();
            if let (Some(width), Some(height)) = (
                config[format!("{label}_window_width")].as_f64(),
                config[format!("{label}_window_height")].as_f64(),
            ) {
                w.set_size(slint::LogicalSize::new(width as f32, height as f32));
            }
        }
        let timer = slint::Timer::default();
        w.on_winit_window_event(move|win,event|{
            if matches!(event, WindowEvent::Resized(_) | WindowEvent::Occluded(_)) {
                on_ui(move |d| {
                    if let Some(panel) = d.views.borrow().get(label)
                        && panel.window().is_visible() {
                        d.update_echo(panel.as_ref());
                    }
                });
            }
            match event {
                WindowEvent::RedrawRequested=>{
                    if let Some(start)=DESKTOP.with_borrow(|d|d.as_ref()?.pending.borrow_mut().remove(label)){
                        on_ui(move|_|eprintln!("{label} redraw_ms={}",start.elapsed().as_millis()));
                    }
                }
                WindowEvent::Focused(false) if label=="drawer" && win.is_visible()=>{
                    on_ui(|d|{d.blur.replace(Some(Instant::now())); d.hide("drawer");});
                }
                WindowEvent::KeyboardInput{event,..} if event.state==ElementState::Pressed && event.logical_key==Key::Named(NamedKey::Escape) && matches!(label,"drawer"|"picker")=>{
                    hide(label);
                    return EventResult::PreventDefault
                }
                WindowEvent::Resized(size) if resize && size.width>0 && size.height>0=>{
                    let scale=win.scale_factor();
                    let width=(size.width as f32/scale).round() as u32;
                    let height=(size.height as f32/scale).round() as u32;
                    let app=app.clone();
                    timer.start(slint::TimerMode::SingleShot,Duration::from_millis(650),move||{
                        let app=app.clone();
                        tokio::spawn(async move{
                            let base=app.config();
                            let patch=json!({format!("{label}_window_width"):width,format!("{label}_window_height"):height});
                            if patch.as_object().unwrap().iter().any(|(key,v)|base[key]!=*v){let _=app.apply(&base,patch).await;}
                        });
                    });
                }
                _=>()
            }
            EventResult::Propagate
        });
        self.views.borrow_mut().insert(label, panel.clone());
        Ok(panel)
    }
    fn display(&self, label: &'static str, click: Instant) {
        let previous = self.views.borrow().get(label).cloned();
        let repeat = previous.is_some();
        let panel = match previous.map(Ok).unwrap_or_else(|| self.create(label)) {
            Ok(panel) => panel,
            Err(e) => {
                eprintln!("{label} unavailable: {e}");
                return;
            }
        };
        let w = panel.window();
        let focused = w.is_visible();
        if !focused {
            self.pending.borrow_mut().insert(label, click);
            panel.refresh(&self.app);
        }
        if label == "drawer" {
            shell::position(w);
        }
        if let Err(e) = w.show() {
            eprintln!("{label} show failed: {e}");
            return;
        }
        self.update_echo(panel.as_ref());
        shell::focus(w, label == "drawer");
        eprintln!(
            "{label} repeat={repeat} focus={focused} show_ms={}",
            click.elapsed().as_millis()
        );
    }
}

pub fn benchmark() {
    tokio::spawn(async {
        for label in ["settings", "diagnostics", "picker", "drawer", "wizard"] {
            show(label);
            tokio::time::sleep(Duration::from_millis(600)).await;
            for _ in 0..3 {
                hide(label);
                tokio::time::sleep(Duration::from_millis(130)).await;
                show(label);
                tokio::time::sleep(Duration::from_millis(170)).await;
                show(label);
                tokio::time::sleep(Duration::from_millis(120)).await;
            }
            hide(label);
        }
        route("quit");
    });
}
