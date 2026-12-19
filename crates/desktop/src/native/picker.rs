// MIT License - Copyright (c) 2026 eripum9
use crate::App;
use amrpc_core::playback::Track;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    io::Cursor,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

slint::slint! {
    #[edition = "1.19"]
    import { Echo } from "echo.slint";
    import { Button, CheckBox, LineEdit, ScrollView, Palette } from "std-widgets.slint";

    export struct TrackRow {
        title: string,
        detail: string,
        selected: bool,
        art: image,
        has-art: bool,
    }

    export component PickerWindow inherits Window {
        in property <image> brand;
        in property <string> echo-mode;
        in property <bool> echo-beat;
        in property <bool> echo-motion;
        pure callback echo-frame(int, float, float, float, float, float, float) -> image;
        icon:root.brand;
        title: "Choose track - Amazon Music RPC";
        min-width: 520px;
        min-height: 500px;
        preferred-width: 620px;
        preferred-height: 620px;
        background: #202020;
        init => { Palette.color-scheme = ColorScheme.dark; }
        default-font-family: "Segoe UI";

        in-out property <string> current-track: "Search Amazon Music";
        in-out property <string> query: "";
        in-out property <string> edit-title: "";
        in-out property <string> edit-artist: "";
        in-out property <string> edit-album: "";
        in-out property <string> error-message: "";
        in-out property <string> search-status: "";
        in-out property <string> page-label: "Page 1";
        in-out property <bool> remember: false;
        in-out property <bool> can-select: false;
        in-out property <bool> can-previous: false;
        in-out property <bool> can-next: false;
        in-out property <[TrackRow]> rows: [];

        callback search(string);
        callback choose();
        callback cancel();
        callback previous();
        callback next();
        callback choose-row(int);
        callback edit-changed();
        callback remember-changed(bool);

        VerticalLayout {
            padding: 18px;
            spacing: 10px;

            HorizontalLayout {
                height: 38px;
                spacing: 10px;
                Echo {
                    width: 36px; height: 36px; mode: root.echo-mode; beat: root.echo-beat;
                    motion: root.echo-motion;
                    paint(size, phase, strength, light, flat, tilt, hop) => {
                        root.echo-frame(size, phase, strength, light, flat, tilt, hop)
                    }
                }
                VerticalLayout {
                    spacing: 2px;
                    Text { text: "Choose the correct track"; color: #f2f2f2; font-size: 16px; font-weight: 700; }
                    Text { text: root.current-track; color: #999999; font-size: 11px; overflow: elide; }
                }
            }

            HorizontalLayout {
                height: 36px;
                spacing: 8px;
                LineEdit { text <=> root.query; placeholder-text: "Track or artist"; edited => { root.search(self.text); } }
                Button { text: "Search"; clicked => { root.search(root.query); } }
            }

            HorizontalLayout {
                spacing: 8px;
                VerticalLayout { spacing: 4px; Text { text: "Title"; color: #a8aeb8; font-size: 11px; } LineEdit { text <=> root.edit-title; edited => { root.edit-changed(); } } }
                VerticalLayout { spacing: 4px; Text { text: "Artist"; color: #a8aeb8; font-size: 11px; } LineEdit { text <=> root.edit-artist; edited => { root.edit-changed(); } } }
                VerticalLayout { spacing: 4px; Text { text: "Album"; color: #a8aeb8; font-size: 11px; } LineEdit { text <=> root.edit-album; edited => { root.edit-changed(); } } }
            }

            Text { text: root.error-message; color: #ff8585; font-size: 11px; visible: root.error-message != ""; }

            ScrollView {
                vertical-stretch: 1;
                content-width: self.width;
                VerticalLayout {
                    spacing: 7px;
                    for row[index] in root.rows: Rectangle {
                        height: 68px;
                        border-radius: 8px;
                        border-width: 1px;
                        border-color: row.selected ? #5865f2 : #3f4147;
                        background: row.selected ? #292b3d : #232428;
                        TouchArea {
                            clicked => { root.choose-row(index); }
                            HorizontalLayout {
                                padding: 8px;
                                spacing: 10px;
                                Rectangle { width: 48px; height: 48px; border-radius: 4px; background: #383838;
                                    Image { source: row.art; width: 48px; height: 48px; image-fit: cover; visible: row.has-art; }
                                    Text { text: "♪"; color: #a8aeb8; font-size: 22px; horizontal-alignment: center; vertical-alignment: center; visible: !row.has-art; }
                                }
                                VerticalLayout {
                                    alignment: center;
                                    spacing: 4px;
                                    Text { text: row.title; color: #f2f2f2; font-size: 12px; font-weight: 700; overflow: elide; }
                                    Text { text: row.detail; color: #a8aeb8; font-size: 11px; overflow: elide; }
                                }
                                Rectangle { width: 16px; height: 16px; border-radius: 8px; border-width: 1px;
                                    border-color: row.selected ? #5865f2 : #696b73;
                                    background: row.selected ? #5865f2 : transparent;
                                }
                            }
                        }
                    }
                }
            }

            Text { text: root.search-status; color: #999999; font-size: 11px; height: 15px; }
            CheckBox { text: "Always use this result for this title"; checked <=> root.remember; toggled => { root.remember-changed(self.checked); } }

            HorizontalLayout {
                height: 44px;
                padding-top: 10px;
                spacing: 8px;
                Rectangle { height: 1px; background: #3f4147; }
                Button { text: "‹"; enabled: root.can-previous; clicked => { root.previous(); } }
                Text { text: root.page-label; color: #a8aeb8; horizontal-alignment: center; vertical-alignment: center; min-width: 54px; }
                Button { text: "›"; enabled: root.can-next; clicked => { root.next(); } }
                Rectangle { horizontal-stretch: 1; }
                Button { text: "Cancel"; clicked => { root.cancel(); } }
                Button { text: "Select"; enabled: root.can-select; clicked => { root.choose(); } }
            }
        }
    }
}

#[derive(Default)]
struct PickerState {
    generation: Option<u64>,
    request_id: u64,
    offset: usize,
    selected: Option<Track>,
    dirty: bool,
    initialized: bool,
    pending_request: Option<(u64, u64)>,
    result_count: usize,
    tracks: Option<Vec<Track>>,
}

pub struct Panel {
    ui: PickerWindow,
    state: Rc<RefCell<PickerState>>,
    image_epoch: Arc<AtomicU64>,
}

impl Panel {
    pub fn new(app: App) -> Result<Self, slint::PlatformError> {
        let ui = PickerWindow::new()?;
        ui.set_brand(super::shell::brand(36));
        ui.on_echo_frame(super::echo::paint);
        let state = Rc::new(RefCell::new(PickerState::default()));
        let image_epoch = Arc::new(AtomicU64::new(0));

        {
            let weak = ui.as_weak();
            let state = state.clone();
            let image_epoch = image_epoch.clone();
            let app = app.clone();
            ui.on_search(move |query| {
                if let Some(ui) = weak.upgrade() {
                    start_search(&ui, &state, &image_epoch, &app, query.to_string(), 0);
                }
            });
        }
        {
            let weak = ui.as_weak();
            let state = state.clone();
            let image_epoch = image_epoch.clone();
            let app = app.clone();
            ui.on_previous(move || {
                if let Some(ui) = weak.upgrade() {
                    let offset = state.borrow().offset.saturating_sub(5);
                    let query = ui.get_query().to_string();
                    start_search(&ui, &state, &image_epoch, &app, query, offset);
                }
            });
        }
        {
            let weak = ui.as_weak();
            let state = state.clone();
            let image_epoch = image_epoch.clone();
            let app = app.clone();
            ui.on_next(move || {
                if let Some(ui) = weak.upgrade() {
                    let offset = state.borrow().offset.saturating_add(5);
                    let query = ui.get_query().to_string();
                    start_search(&ui, &state, &image_epoch, &app, query, offset);
                }
            });
        }
        {
            let weak = ui.as_weak();
            let state = state.clone();
            ui.on_choose_row(move |index| {
                let row_index = index as usize;
                let rows = state.borrow();
                if let Some(track) = rows
                    .tracks
                    .as_ref()
                    .and_then(|tracks| tracks.get(row_index).cloned())
                {
                    drop(rows);
                    state.borrow_mut().selected = Some(track.clone());
                    if let Some(ui) = weak.upgrade() {
                        ui.set_edit_title(track.title.into());
                        ui.set_edit_artist(track.artist.into());
                        ui.set_edit_album(track.album.into());
                        ui.set_can_select(true);
                        set_rows(&ui, &state);
                    }
                }
            });
        }
        {
            let state = state.clone();
            let weak = ui.as_weak();
            ui.on_edit_changed(move || {
                state.borrow_mut().dirty = true;
                if let Some(ui) = weak.upgrade() {
                    state.borrow_mut().selected = None;
                    ui.set_can_select(!ui.get_edit_title().trim().is_empty());
                    set_rows(&ui, &state);
                }
            });
        }
        {
            let weak = ui.as_weak();
            let image_epoch = image_epoch.clone();
            ui.on_cancel(move || {
                if weak.upgrade().is_some() {
                    image_epoch.fetch_add(1, Ordering::AcqRel);
                    super::hide("picker");
                }
            });
        }
        {
            let state = state.clone();
            ui.on_remember_changed(move |remember| {
                let _ = remember;
                state.borrow_mut().dirty = true;
            });
        }
        {
            let weak = ui.as_weak();
            let state = state.clone();
            let app = app.clone();
            ui.on_choose(move || {
                if let Some(ui) = weak.upgrade() {
                    choose(&ui, &state, &app);
                }
            });
        }

        Ok(Self {
            ui,
            state,
            image_epoch,
        })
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

    pub fn refresh(&self, app: &App) {
        refresh_ui(&self.ui, &self.state, &self.image_epoch, app);
    }

    pub fn reply(&self, app: &App, action: &str, value: Value) {
        if action != "search" {
            if action == "correct" {
                if value["ok"] == true {
                    super::hide("picker");
                } else {
                    self.ui
                        .set_error_message(error_text(&value, "Could not apply this correction."));
                    self.ui
                        .set_can_select(!self.ui.get_edit_title().trim().is_empty());
                }
            }
            return;
        }
        let generation = value["generation"].as_u64();
        let request_id = value["request_id"].as_u64();
        let state = self.state.borrow();
        let accepted = state.pending_request.is_some()
            && state.pending_request == generation.zip(request_id)
            && state.generation == generation
            && app.snapshot.read().unwrap()["generation"].as_u64() == generation;
        drop(state);
        if !accepted {
            return;
        }

        let mut state = self.state.borrow_mut();
        state.pending_request = None;
        self.ui.set_error_message(SharedString::default());
        self.ui.set_search_status(SharedString::default());
        if value["ok"] == true {
            let tracks: Vec<Track> = value["tracks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| serde_json::from_value(row.clone()).ok())
                .take(5)
                .collect();
            state.result_count = tracks.len();
            state.tracks = Some(tracks);
            if state.result_count == 0 {
                self.ui.set_search_status(
                    "No matching tracks. You can still enter the correction manually.".into(),
                );
            }
        } else {
            state.result_count = 0;
            state.tracks = Some(Vec::new());
            self.ui
                .set_error_message(error_text(&value, "Search failed."));
        }
        let has_next = state.result_count == 5;
        let page_tracks = state.tracks.clone().unwrap_or_default();
        let page = state.offset / 5 + 1;
        self.ui.set_page_label(format!("Page {page}").into());
        self.ui.set_can_previous(state.offset > 0);
        self.ui.set_can_next(has_next);
        drop(state);
        set_rows(&self.ui, &self.state);
        if value["ok"] == true {
            start_thumbnail_fetch(
                &self.ui,
                &self.image_epoch,
                app,
                generation.unwrap(),
                request_id.unwrap(),
                page_tracks,
            );
        }
    }
}

fn refresh_ui(
    ui: &PickerWindow,
    state: &Rc<RefCell<PickerState>>,
    image_epoch: &Arc<AtomicU64>,
    app: &App,
) {
    let snapshot = app.snapshot.read().unwrap().clone();
    let generation = snapshot["generation"].as_u64().unwrap_or_default();
    let track = snapshot["track"]
        .as_object()
        .and_then(|_| serde_json::from_value::<Track>(snapshot["track"].clone()).ok());
    let current_generation = state.borrow().generation;
    let generation_changed =
        current_generation != Some(generation) || track.is_some() != state.borrow().initialized;

    ui.set_current_track(match track.as_ref() {
        Some(track) => format!("{} - {}", track.title, track.artist).into(),
        None => "No current track".into(),
    });

    if generation_changed {
        let mut s = state.borrow_mut();
        s.generation = Some(generation);
        s.offset = 0;
        s.request_id = s.request_id.wrapping_add(1);
        s.pending_request = None;
        s.selected = None;
        s.tracks = Some(Vec::new());
        s.dirty = false;
        s.initialized = track.is_some();
        drop(s);
        ui.set_query(
            track
                .as_ref()
                .map(|t| t.title.as_str())
                .unwrap_or_default()
                .into(),
        );
        ui.set_edit_title(
            track
                .as_ref()
                .map(|t| t.title.as_str())
                .unwrap_or_default()
                .into(),
        );
        ui.set_edit_artist(
            track
                .as_ref()
                .map(|t| t.artist.as_str())
                .unwrap_or_default()
                .into(),
        );
        ui.set_edit_album(
            track
                .as_ref()
                .map(|t| t.album.as_str())
                .unwrap_or_default()
                .into(),
        );
        ui.set_remember(false);
        ui.set_error_message(SharedString::default());
        ui.set_search_status(SharedString::default());
        ui.set_page_label("Page 1".into());
        ui.set_can_select(track.as_ref().is_some_and(|t| !t.title.trim().is_empty()));
        ui.set_can_previous(false);
        ui.set_can_next(false);
        set_rows(ui, state);
        if track.is_some() && snapshot["private"] != true {
            start_search(ui, state, image_epoch, app, ui.get_query().to_string(), 0);
        }
    }
}

fn start_search(
    ui: &PickerWindow,
    state: &Rc<RefCell<PickerState>>,
    image_epoch: &Arc<AtomicU64>,
    app: &App,
    query: String,
    offset: usize,
) {
    app.cancel_search();
    image_epoch.fetch_add(1, Ordering::AcqRel);
    let query = query.trim().to_owned();
    let snapshot = app.snapshot.read().unwrap().clone();
    let generation = snapshot["generation"].as_u64().unwrap_or_default();
    if state.borrow().generation != Some(generation) || !snapshot["track"].is_object() {
        ui.set_search_status("No active track to correct.".into());
        return;
    }
    let (request_id, can_search) = {
        let mut state = state.borrow_mut();
        state.offset = offset;
        static NEXT: AtomicU64 = AtomicU64::new(1);
        state.request_id = NEXT.fetch_add(1, Ordering::Relaxed);
        state.selected = None;
        state.result_count = 0;
        let can_search = !query.is_empty() && app.snapshot.read().unwrap()["private"] != true;
        state.pending_request = can_search.then_some((generation, state.request_id));
        (state.request_id, can_search)
    };
    image_epoch.store(request_id, Ordering::Release);
    ui.set_error_message(SharedString::default());
    ui.set_can_next(false);
    ui.set_can_previous(offset > 0);
    ui.set_page_label(format!("Page {}", offset / 5 + 1).into());
    if !can_search {
        ui.set_search_status(
            if query.is_empty() {
                "Enter a title or artist to search."
            } else {
                ""
            }
            .into(),
        );
        {
            let mut s = state.borrow_mut();
            s.tracks = Some(Vec::new());
            s.pending_request = None;
        }
        set_rows(ui, state);
        return;
    }
    ui.set_search_status("Searching...".into());
    {
        let mut s = state.borrow_mut();
        s.tracks = Some(Vec::new());
    }
    set_rows(ui, state);
    super::dispatch(
        app,
        "picker",
        "search",
        json!([generation, query, offset, request_id]),
    );
}

fn choose(ui: &PickerWindow, state: &Rc<RefCell<PickerState>>, app: &App) {
    let title = ui.get_edit_title().trim().to_string();
    if title.is_empty() {
        ui.set_error_message("Enter a title before applying the correction.".into());
        return;
    }
    let snapshot = app.snapshot.read().unwrap().clone();
    let generation = snapshot["generation"].as_u64().unwrap_or_default();
    if state.borrow().generation != Some(generation) || snapshot["private"] == true {
        ui.set_error_message("The track changed. Reopen Wrong Song.".into());
        return;
    }
    let base = state
        .borrow()
        .selected
        .clone()
        .or_else(|| serde_json::from_value::<Track>(snapshot["track"].clone()).ok())
        .unwrap_or_default();
    let corrected = Track {
        title,
        artist: ui.get_edit_artist().trim().to_string(),
        album: ui.get_edit_album().trim().to_string(),
        ..base
    };
    ui.set_can_select(false);
    ui.set_error_message(SharedString::default());
    super::dispatch(
        app,
        "picker",
        "correct",
        json!([generation, corrected, ui.get_remember()]),
    );
}

fn set_rows(ui: &PickerWindow, state: &Rc<RefCell<PickerState>>) {
    let s = state.borrow();
    let existing = ui.get_rows();
    let rows = s
        .tracks
        .as_ref()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, track)| TrackRow {
            title: track.title.clone().into(),
            detail: [track.artist.as_str(), track.album.as_str()]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
                .into(),
            selected: s
                .selected
                .as_ref()
                .is_some_and(|selected| selected.key() == track.key())
                && index < 5,
            art: existing
                .row_data(index)
                .map(|row| row.art)
                .unwrap_or_default(),
            has_art: existing.row_data(index).is_some_and(|row| row.has_art),
        })
        .collect::<Vec<_>>();
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
    ui.set_can_select(!ui.get_edit_title().trim().is_empty());
}

const MAX_THUMBNAIL_BYTES: usize = 2 * 1024 * 1024;
const MAX_THUMBNAIL_DIMENSION: u32 = 4096;
const MAX_THUMBNAIL_PIXELS: u64 = 16_777_216;

fn safe_thumbnail_url(raw: &str) -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(raw).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let authority = raw
        .strip_prefix("https://")?
        .split(['/', '?', '#'])
        .next()?;
    if authority.contains('@') || authority.contains(':') {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let allowed = matches!(
        host.as_str(),
        "cdn-images.dzcdn.net" | "e-cdns-images.dzcdn.net"
    ) || (host.ends_with(".mzstatic.com") && host != "mzstatic.com");
    allowed.then_some(url)
}

async fn download_thumbnail(client: &reqwest::Client, url: reqwest::Url) -> Option<Vec<u8>> {
    let mut response = client.get(url).send().await.ok()?;
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|length| length > MAX_THUMBNAIL_BYTES as u64)
    {
        return None;
    }
    if let Some(content_type) = response.headers().get(reqwest::header::CONTENT_TYPE) {
        let content_type = content_type.to_str().ok()?.split(';').next()?.trim();
        if !matches!(content_type, "image/jpeg" | "image/png") {
            return None;
        }
    }
    let mut bytes = Vec::with_capacity(
        response
            .content_length()
            .unwrap_or_default()
            .min(MAX_THUMBNAIL_BYTES as u64) as usize,
    );
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len().saturating_add(chunk.len()) > MAX_THUMBNAIL_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

fn decode_thumbnail(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.is_empty() || bytes.len() > MAX_THUMBNAIL_BYTES {
        return None;
    }
    let format = image::guess_format(bytes).ok()?;
    if !matches!(format, image::ImageFormat::Jpeg | image::ImageFormat::Png) {
        return None;
    }
    let (width, height) = image::ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .ok()?;
    if width == 0
        || height == 0
        || width > MAX_THUMBNAIL_DIMENSION
        || height > MAX_THUMBNAIL_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_THUMBNAIL_PIXELS
    {
        return None;
    }
    let decoded = image::ImageReader::with_format(Cursor::new(bytes), format)
        .decode()
        .ok()?;
    let image = if width > 48 || height > 48 {
        decoded.thumbnail(48, 48).to_rgba8()
    } else {
        decoded.to_rgba8()
    };
    Some((image.width(), image.height(), image.into_raw()))
}

fn start_thumbnail_fetch(
    ui: &PickerWindow,
    image_epoch: &Arc<AtomicU64>,
    app: &App,
    generation: u64,
    request_id: u64,
    tracks: Vec<Track>,
) {
    if tracks.is_empty()
        || app.snapshot.read().unwrap()["private"] == true
        || image_epoch.load(Ordering::Acquire) != request_id
    {
        return;
    }
    let mut cancel = app.search.subscribe();
    let search_nonce = *cancel.borrow();
    let weak = ui.as_weak();
    let epoch = image_epoch.clone();
    let app = app.clone();
    tokio::spawn(async move {
        let client = match reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(1))
            .timeout(Duration::from_secs(4))
            .redirect(reqwest::redirect::Policy::none())
            .build()
        {
            Ok(client) => client,
            Err(_) => return,
        };
        let mut jobs = tokio::task::JoinSet::new();
        for (index, track) in tracks.into_iter().take(5).enumerate() {
            let Some(url) = safe_thumbnail_url(&track.art_url) else {
                continue;
            };
            let client = client.clone();
            let app = app.clone();
            jobs.spawn(async move {
                if app.snapshot.read().unwrap()["private"] == true {
                    return None;
                }
                let bytes = download_thumbnail(&client, url).await?;
                let decoded = tokio::task::spawn_blocking(move || decode_thumbnail(&bytes))
                    .await
                    .ok()??;
                Some((index, decoded))
            });
        }
        let mut images = Vec::new();
        while !jobs.is_empty() {
            tokio::select! {
                biased;
                _ = cancel.changed() => {
                    jobs.abort_all();
                    return;
                }
                result = jobs.join_next() => {
                    if let Some(Ok(Some(image))) = result { images.push(image); }
                }
            }
        }
        if images.is_empty()
            || epoch.load(Ordering::Acquire) != request_id
            || *app.search.borrow() != search_nonce
            || app.snapshot.read().unwrap()["generation"].as_u64() != Some(generation)
            || app.snapshot.read().unwrap()["private"] == true
        {
            return;
        }
        let _ = slint::invoke_from_event_loop(move || {
            if epoch.load(Ordering::Acquire) != request_id
                || *app.search.borrow() != search_nonce
                || app.snapshot.read().unwrap()["generation"].as_u64() != Some(generation)
                || app.snapshot.read().unwrap()["private"] == true
            {
                return;
            }
            let Some(ui) = weak.upgrade() else { return };
            let mut rows: Vec<TrackRow> = ui.get_rows().iter().collect();
            for (index, (width, height, rgba)) in images {
                if let Some(row) = rows.get_mut(index) {
                    row.art = slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
                        &rgba, width, height,
                    ));
                    row.has_art = true;
                }
            }
            ui.set_rows(ModelRc::new(VecModel::from(rows)));
        });
    });
}

fn error_text(value: &Value, fallback: &str) -> SharedString {
    value["error"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback)
        .into()
}

#[cfg(test)]
mod thumbnail_tests {
    use super::*;

    #[test]
    fn thumbnail_hosts_require_https_and_no_authority_extras() {
        for url in [
            "https://cdn-images.dzcdn.net/image/cover/test.jpg",
            "https://e-cdns-images.dzcdn.net/image/cover/test.png",
            "https://is1-ssl.mzstatic.com/image/test.jpg",
        ] {
            assert!(safe_thumbnail_url(url).is_some(), "{url}");
        }
        for url in [
            "http://cdn-images.dzcdn.net/image.jpg",
            "https://cdn-images.dzcdn.net.evil.example/image.jpg",
            "https://user@cdn-images.dzcdn.net/image.jpg",
            "https://cdn-images.dzcdn.net:443/image.jpg",
            "https://example.com/image.jpg",
            "file:///image.jpg",
        ] {
            assert!(safe_thumbnail_url(url).is_none(), "{url}");
        }
    }

    #[test]
    fn decoder_accepts_only_bounded_jpeg_and_png() {
        let png = image::DynamicImage::new_rgba8(2, 2);
        let mut bytes = Cursor::new(Vec::new());
        png.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let decoded = decode_thumbnail(bytes.get_ref()).unwrap();
        assert_eq!((decoded.0, decoded.1), (2, 2));
        assert!(decode_thumbnail(b"not an image").is_none());
    }
}
