#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod library;
mod platform;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use slint::{ModelRc, SharedString, Timer, VecModel};

use app::{App, State};
use config::{AppConfig, AudioQuality, RepeatMode, ShuffleMode};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let config = AppConfig::load_from(&AppConfig::default_path());
    let ui = AppWindow::new()?;

    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1;

    let app = Rc::new(App {
        ui: ui.as_weak(),
        state: RefCell::new(State {
            library: library::demo_tracks(),
            visible: Vec::new(),
            current: None,
            playing: false,
            position_s: 0.0,
            liked: HashSet::new(),
            history: Vec::new(),
            pass_start: 0,
            config: config.clone(),
            rng: seed,
        }),
        tracks_model: Rc::new(VecModel::default()),
        queue_model: Rc::new(VecModel::default()),
        timer: Timer::default(),
    });

    ui.set_tracks(ModelRc::from(app.tracks_model.clone()));
    ui.set_queue(ModelRc::from(app.queue_model.clone()));
    ui.set_platforms(ModelRc::new(VecModel::from(
        [
            "Local Files",
            "Spotify",
            "YouTube Music",
            "Apple Music",
            "Gaana",
        ]
        .iter()
        .enumerate()
        .map(|(i, n)| PlatformStatus {
            name: (*n).into(),
            connected: i == 0,
        })
        .collect::<Vec<_>>(),
    )));
    ui.set_playlists(ModelRc::new(VecModel::from(
        [
            "Late Night Tamil",
            "Ilaiyaraaja Essentials",
            "Kuthu Mode",
            "Hi-Res Picks",
        ]
        .iter()
        .map(|s| SharedString::from(*s))
        .collect::<Vec<_>>(),
    )));
    ui.set_quality_labels(ModelRc::new(VecModel::from(
        AudioQuality::ALL
            .iter()
            .map(|q| SharedString::from(q.label()))
            .collect::<Vec<_>>(),
    )));
    ui.set_volume(config.volume);
    ui.set_exclusive_mode(config.exclusive_mode);
    ui.set_monochrome_covers(config.monochrome_covers);
    ui.set_quality_index(config.quality.index() as i32);
    ui.set_crossfade(config.crossfade_secs / 12.0);
    ui.set_show_queue(config.show_queue);

    app.refilter();
    app.sync_player();

    let a = app.clone();
    ui.on_search_changed(move |_| a.refilter());

    let a = app.clone();
    ui.on_play_track(move |id| {
        let idx = a.state.borrow().library.iter().position(|t| t.id == id);
        if let Some(i) = idx {
            a.play_index(i);
        }
    });

    let a = app.clone();
    ui.on_toggle_play(move || {
        let (has, playing, first) = {
            let s = a.state.borrow();
            (s.current.is_some(), s.playing, s.visible.first().copied())
        };
        if has {
            a.set_playing(!playing);
            a.sync_player();
        } else if let Some(i) = first {
            a.play_index(i);
        }
    });

    let a = app.clone();
    ui.on_next(move || {
        let next = a.state.borrow_mut().pick_next(true);
        if let Some(i) = next {
            a.play_index(i);
        }
    });

    let a = app.clone();
    ui.on_prev(move || {
        let restart = a.state.borrow().position_s > 3.0;
        if restart {
            a.state.borrow_mut().position_s = 0.0;
            a.sync_player();
            return;
        }
        let prev = a.state.borrow_mut().take_prev();
        if let Some(i) = prev {
            a.play_previous(i);
        }
    });

    let a = app.clone();
    ui.on_cycle_shuffle(move || {
        {
            let mut s = a.state.borrow_mut();
            let smart_ok = s.smart_available();
            s.config.shuffle = match s.config.shuffle {
                ShuffleMode::Off => ShuffleMode::Standard,
                ShuffleMode::Standard if smart_ok => ShuffleMode::TamilSmart,
                ShuffleMode::Standard | ShuffleMode::TamilSmart => ShuffleMode::Off,
            };
        }
        a.sync_player();
        a.sync_queue();
        a.save_config();
    });

    let a = app.clone();
    ui.on_cycle_repeat(move || {
        {
            let mut s = a.state.borrow_mut();
            s.config.repeat = match s.config.repeat {
                RepeatMode::Off => RepeatMode::All,
                RepeatMode::All => RepeatMode::One,
                RepeatMode::One => RepeatMode::Off,
            };
        }
        a.sync_player();
        a.save_config();
    });

    let a = app.clone();
    ui.on_toggle_like(move || {
        {
            let mut s = a.state.borrow_mut();
            if let Some(id) = s.track().map(|t| t.id) {
                if !s.liked.remove(&id) {
                    s.liked.insert(id);
                }
            }
        }
        a.sync_player();
    });

    let a = app.clone();
    ui.on_toggle_mute(move || {
        {
            let mut s = a.state.borrow_mut();
            s.config.muted = !s.config.muted;
        }
        a.sync_player();
        a.save_config();
    });

    let a = app.clone();
    ui.on_seek(move |fraction| {
        {
            let mut s = a.state.borrow_mut();
            if let Some(d) = s.track().map(|t| t.duration_s as f32) {
                s.position_s = fraction.clamp(0.0, 1.0) * d;
            }
        }
        a.sync_player();
    });

    let a = app.clone();
    ui.on_volume_changed(move |v| {
        {
            let mut s = a.state.borrow_mut();
            s.config.volume = v.clamp(0.0, 1.0);
            if v > 0.0 {
                s.config.muted = false;
            }
        }
        a.sync_player();
    });

    let a = app.clone();
    ui.on_settings_changed(move || {
        let Some(ui) = a.ui() else { return };
        {
            let mut s = a.state.borrow_mut();
            s.config.exclusive_mode = ui.get_exclusive_mode();
            s.config.monochrome_covers = ui.get_monochrome_covers();
            s.config.quality = AudioQuality::from_index(ui.get_quality_index().max(0) as usize);
            s.config.crossfade_secs = (ui.get_crossfade() * 12.0).round();
        }
        a.sync_player();
        a.save_config();
    });

    ui.run()?;

    if let Some(ui) = app.ui() {
        app.state.borrow_mut().config.show_queue = ui.get_show_queue();
    }
    app.save_config();
    Ok(())
}
