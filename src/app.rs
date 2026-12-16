use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use slint::{Model, SharedString, Timer, TimerMode, VecModel};

use crate::config::{AppConfig, RepeatMode, ShuffleMode};
use crate::library::{format_time, Track};
use crate::{AppWindow, TrackRow};

const TICK: Duration = Duration::from_millis(250);
const QUEUE_PREVIEW: usize = 12;

pub struct State {
    pub library: Vec<Track>,
    pub visible: Vec<usize>,
    pub current: Option<usize>,
    pub playing: bool,
    pub position_s: f32,
    pub liked: HashSet<i32>,
    pub history: Vec<usize>,
    /// History index where the current Repeat Off shuffle pass began.
    pub pass_start: usize,
    pub config: AppConfig,
    pub rng: u64,
}

impl State {
    pub fn track(&self) -> Option<&Track> {
        self.current.map(|i| &self.library[i])
    }

    pub fn smart_available(&self) -> bool {
        self.track().is_some_and(|t| t.is_tamil)
    }

    pub fn next_random(&mut self, bound: usize) -> usize {
        // xorshift64*: good enough for shuffle order, no extra dependency.
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) % bound as u64) as usize
    }

    pub fn candidates(&self) -> Vec<usize> {
        let pool = self.visible.clone();
        match self.config.shuffle {
            ShuffleMode::TamilSmart => pool
                .into_iter()
                .filter(|&i| self.library[i].is_tamil)
                .collect(),
            _ => pool,
        }
    }

    /// Picks the next track index. Smart Shuffle currently samples Tamil-only
    /// candidates uniformly; the weighted mood/era/BPM scorer replaces this in Phase 4.
    pub fn pick_next(&mut self, wrap: bool) -> Option<usize> {
        let pool = self.candidates();
        if pool.is_empty() {
            return None;
        }
        match self.config.shuffle {
            ShuffleMode::Off => {
                let pos = self.current.and_then(|c| pool.iter().position(|&i| i == c));
                match pos {
                    Some(p) if p + 1 < pool.len() => Some(pool[p + 1]),
                    Some(_) if wrap => Some(pool[0]),
                    Some(_) => None,
                    None => Some(pool[0]),
                }
            }
            ShuffleMode::Standard | ShuffleMode::TamilSmart => {
                // Repeat Off: every track played since `pass_start` counts, so the
                // pass ends once the pool is exhausted.
                let window = if wrap {
                    pool.len().saturating_sub(1).min(25)
                } else {
                    self.history.len().saturating_sub(self.pass_start)
                };
                let recent: HashSet<usize> =
                    self.history.iter().rev().take(window).copied().collect();
                let fresh: Vec<usize> = pool
                    .iter()
                    .copied()
                    .filter(|i| Some(*i) != self.current && !recent.contains(i))
                    .collect();
                let choices = match (fresh.is_empty(), wrap) {
                    (false, _) => fresh,
                    (true, true) if pool.len() > 1 => pool
                        .into_iter()
                        .filter(|i| Some(*i) != self.current)
                        .collect(),
                    (true, true) => pool,
                    (true, false) => return None,
                };
                let k = self.next_random(choices.len());
                Some(choices[k])
            }
        }
    }

    /// Shuffle modes step back through playback history (consuming it);
    /// Shuffle Off steps back in list order.
    pub fn take_prev(&mut self) -> Option<usize> {
        let pool = self.candidates();
        if self.config.shuffle != ShuffleMode::Off {
            // Skip history entries outside the current pool (e.g. non-Tamil
            // tracks under Smart Shuffle) so stepping back keeps the mode.
            let pos = self.history.iter().rposition(|i| pool.contains(i))?;
            if pos < self.pass_start {
                self.pass_start -= 1;
            }
            return Some(self.history.remove(pos));
        }
        let pos = self
            .current
            .and_then(|c| pool.iter().position(|&i| i == c))?;
        if pos > 0 {
            Some(pool[pos - 1])
        } else {
            pool.last().copied()
        }
    }

    pub fn upcoming(&self) -> Vec<usize> {
        let pool = self.candidates();
        let start = self
            .current
            .and_then(|c| pool.iter().position(|&i| i == c))
            .map_or(0, |p| p + 1);
        pool.iter()
            .cycle()
            .skip(start)
            .take(QUEUE_PREVIEW.min(pool.len().saturating_sub(1)))
            .copied()
            .collect()
    }
}

pub fn to_row(t: &Track) -> TrackRow {
    TrackRow {
        id: t.id,
        title: t.title.into(),
        artist: t.artist.into(),
        album: t.album.into(),
        source: t.source.into(),
        quality: t.quality_short().into(),
        lossless: t.lossless(),
        duration: format_time(t.duration_s).into(),
        is_tamil: t.is_tamil,
    }
}

pub fn shuffle_to_int(m: ShuffleMode) -> i32 {
    match m {
        ShuffleMode::Off => 0,
        ShuffleMode::Standard => 1,
        ShuffleMode::TamilSmart => 2,
    }
}

pub fn repeat_to_int(m: RepeatMode) -> i32 {
    match m {
        RepeatMode::Off => 0,
        RepeatMode::All => 1,
        RepeatMode::One => 2,
    }
}

pub struct App {
    pub ui: slint::Weak<AppWindow>,
    pub state: RefCell<State>,
    pub tracks_model: Rc<VecModel<TrackRow>>,
    pub queue_model: Rc<VecModel<TrackRow>>,
    pub timer: Timer,
}

impl App {
    pub fn ui(&self) -> Option<AppWindow> {
        self.ui.upgrade()
    }

    pub fn refilter(&self) {
        let Some(ui) = self.ui() else { return };
        let query = ui.get_search_text().trim().to_lowercase();
        let tamil_only = ui.get_tamil_filter();
        let mut s = self.state.borrow_mut();
        s.visible = (0..s.library.len())
            .filter(|&i| {
                let t = &s.library[i];
                (!tamil_only || t.is_tamil) && t.matches(&query)
            })
            .collect();
        let rows: Vec<TrackRow> = s.visible.iter().map(|&i| to_row(&s.library[i])).collect();
        let tamil = s.visible.iter().filter(|&&i| s.library[i].is_tamil).count();
        let lossless = s
            .visible
            .iter()
            .filter(|&&i| s.library[i].lossless())
            .count();
        drop(s);
        self.tracks_model.set_vec(rows);
        ui.set_library_subheading(SharedString::from(format!(
            "{} tracks · {} Tamil · {} lossless · demo catalogue (local scanner arrives in Phase 2)",
            self.tracks_model.row_count(),
            tamil,
            lossless
        )));
        self.sync_queue();
    }

    pub fn sync_queue(&self) {
        let s = self.state.borrow();
        let rows: Vec<TrackRow> = s
            .upcoming()
            .into_iter()
            .map(|i| to_row(&s.library[i]))
            .collect();
        drop(s);
        self.queue_model.set_vec(rows);
    }

    pub fn sync_player(&self) {
        let Some(ui) = self.ui() else { return };
        let s = self.state.borrow();
        match s.track() {
            Some(t) => {
                ui.set_has_track(true);
                ui.set_now_playing(to_row(t));
                ui.set_total(format_time(t.duration_s).into());
                ui.set_elapsed(format_time(s.position_s as u32).into());
                ui.set_position((s.position_s / t.duration_s.max(1) as f32).clamp(0.0, 1.0));
                ui.set_audio_badge(t.audio_badge(s.config.exclusive_mode).into());
                ui.set_liked(s.liked.contains(&t.id));
            }
            None => {
                ui.set_has_track(false);
                ui.set_position(0.0);
            }
        }
        ui.set_playing(s.playing);
        ui.set_smart_available(s.smart_available());
        ui.set_shuffle_mode(shuffle_to_int(s.config.shuffle));
        ui.set_repeat_mode(repeat_to_int(s.config.repeat));
        ui.set_muted(s.config.muted);
    }

    pub fn set_playing(self: &Rc<Self>, playing: bool) {
        self.state.borrow_mut().playing = playing;
        if playing {
            let weak = Rc::downgrade(self);
            self.timer.start(TimerMode::Repeated, TICK, move || {
                if let Some(app) = weak.upgrade() {
                    app.tick();
                }
            });
        } else {
            self.timer.stop();
        }
    }

    pub fn play_index(self: &Rc<Self>, index: usize) {
        self.play(index, true);
    }

    pub fn play_previous(self: &Rc<Self>, index: usize) {
        self.play(index, false);
    }

    fn play(self: &Rc<Self>, index: usize, record_history: bool) {
        {
            let mut s = self.state.borrow_mut();
            if let Some(prev) = s.current.filter(|_| record_history) {
                s.history.push(prev);
                if s.history.len() > 200 {
                    s.history.remove(0);
                    s.pass_start = s.pass_start.saturating_sub(1);
                }
            }
            s.current = Some(index);
            s.position_s = 0.0;
            // Smart Shuffle is gated to Tamil seeds; fall back to Standard otherwise.
            if s.config.shuffle == ShuffleMode::TamilSmart && !s.library[index].is_tamil {
                s.config.shuffle = ShuffleMode::Standard;
            }
        }
        self.set_playing(true);
        self.sync_player();
        self.sync_queue();
    }

    pub fn tick(self: &Rc<Self>) {
        let finished = {
            let mut s = self.state.borrow_mut();
            let Some(dur) = s.track().map(|t| t.duration_s as f32) else {
                return;
            };
            s.position_s += TICK.as_secs_f32();
            s.position_s >= dur
        };
        if finished {
            self.on_track_end();
        } else {
            self.sync_player();
        }
    }

    pub fn on_track_end(self: &Rc<Self>) {
        let repeat = self.state.borrow().config.repeat;
        if repeat == RepeatMode::One {
            self.state.borrow_mut().position_s = 0.0;
            self.sync_player();
            return;
        }
        let next = self.state.borrow_mut().pick_next(repeat == RepeatMode::All);
        match next {
            Some(i) => self.play_index(i),
            None => {
                let mut s = self.state.borrow_mut();
                s.position_s = 0.0;
                // The Repeat Off shuffle pass is complete; the next start begins a fresh one.
                s.pass_start = s.history.len();
                drop(s);
                self.set_playing(false);
                self.sync_player();
            }
        }
    }

    pub fn save_config(&self) {
        let cfg = self.state.borrow().config.clone();
        if let Err(e) = cfg.save_to(&AppConfig::default_path()) {
            eprintln!("failed to save config: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::demo_tracks;

    fn state(shuffle: ShuffleMode) -> State {
        let library = demo_tracks();
        let visible = (0..library.len()).collect();
        State {
            library,
            visible,
            current: Some(0),
            playing: true,
            position_s: 0.0,
            liked: HashSet::new(),
            history: Vec::new(),
            pass_start: 0,
            config: AppConfig {
                shuffle,
                ..AppConfig::default()
            },
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }

    #[test]
    fn empty_filter_yields_no_candidates() {
        let mut s = state(ShuffleMode::Standard);
        s.visible.clear();
        assert!(s.candidates().is_empty());
        assert_eq!(s.pick_next(true), None);
    }

    #[test]
    fn shuffle_with_repeat_off_stops_after_every_track() {
        let mut s = state(ShuffleMode::Standard);
        let mut played = HashSet::from([0]);
        while let Some(i) = s.pick_next(false) {
            assert!(played.insert(i), "track {i} repeated");
            if let Some(c) = s.current {
                s.history.push(c);
            }
            s.current = Some(i);
        }
        assert_eq!(played.len(), s.library.len());
    }

    #[test]
    fn shuffle_previous_follows_history() {
        let mut s = state(ShuffleMode::Standard);
        s.history = vec![7, 3];
        assert_eq!(s.take_prev(), Some(3));
        assert_eq!(s.take_prev(), Some(7));
        assert_eq!(s.take_prev(), None);
    }

    #[test]
    fn new_shuffle_pass_after_previous_one_ended() {
        let mut s = state(ShuffleMode::Standard);
        s.history = (1..s.library.len()).collect();
        assert_eq!(s.pick_next(false), None);
        s.pass_start = s.history.len();
        assert!(s.pick_next(false).is_some());
        assert_eq!(s.history.len(), s.library.len() - 1);
    }

    #[test]
    fn next_never_repeats_current_when_history_covers_pool() {
        let mut s = state(ShuffleMode::Standard);
        s.history = (1..s.library.len()).collect();
        for _ in 0..50 {
            assert_ne!(s.pick_next(true), Some(0));
        }
    }

    #[test]
    fn filtered_previous_keeps_hidden_history() {
        let mut s = state(ShuffleMode::Standard);
        s.history = vec![4, 9];
        s.visible = vec![0, 4];
        assert_eq!(s.take_prev(), Some(4));
        assert_eq!(s.history, vec![9]);
        assert_eq!(s.take_prev(), None);
        assert_eq!(s.history, vec![9]);
    }

    #[test]
    fn smart_shuffle_previous_skips_non_tamil_history() {
        let mut s = state(ShuffleMode::TamilSmart);
        let tamil = s.library.iter().position(|t| t.is_tamil).unwrap();
        let other = s.library.iter().position(|t| !t.is_tamil).unwrap();
        s.history = vec![tamil, other];
        assert_eq!(s.take_prev(), Some(tamil));
    }
}
