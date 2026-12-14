use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wolfs_game::audio_route::{AudioSink, SampleId, SfxId};
use wolfs_game::options::OPTIONS_KEY;
use wolfs_game::save::SAVE_KEY;
use wolfs_game::store::{MemoryStore, Store};
use wolfs_game::tactics::advisor::TacticsIo;
use wolfs_game::tactics::state::DecisionRequest;
use wolfs_game::ui::screens::Screen;
use wolfs_sim::sim::{Status, WeaponId};

use super::*;
use crate::iris::IRIS_OPEN_SEC;

/// A page whose clock and pointer lock the test sets; lock requests are only counted, the test grants them.
#[derive(Clone, Default)]
struct FakePage {
    now: Rc<Cell<f64>>,
    locked: Rc<Cell<bool>>,
    lock_requests: Rc<Cell<u32>>,
    exits: Rc<Cell<u32>>,
}

impl Platform for FakePage {
    fn now(&self) -> f64 {
        self.now.get()
    }
    fn locked(&self) -> bool {
        self.locked.get()
    }
    fn request_lock(&mut self) {
        self.lock_requests.set(self.lock_requests.get() + 1);
    }
    fn exit_lock(&mut self) {
        self.exits.set(self.exits.get() + 1);
        self.locked.set(false);
    }
    fn random(&mut self) -> f64 {
        0.5
    }
}

#[derive(Default)]
struct NoIo;

impl TacticsIo for NoIo {
    fn now_ms(&self) -> f64 {
        0.0
    }
    fn query_permission(&mut self, _probe: u64) {}
    fn start_health(&mut self, _probe: u64) {}
    fn abort_health(&mut self, _probe: u64) {}
    fn start_decide(&mut self, _flight: u64, _request: &DecisionRequest) {}
    fn abort_decide(&mut self, _flight: u64) {}
}

impl IoQueue for NoIo {
    fn drain(&mut self) -> Vec<IoResult> {
        Vec::new()
    }
}

#[derive(Clone, Default)]
struct SinkLog {
    calls: Rc<RefCell<Vec<String>>>,
}

impl AudioSink for SinkLog {
    fn play(&mut self, id: SfxId, _gain: f64, _pan: f64) {
        self.calls.borrow_mut().push(format!("play {}", id.name()));
    }
    fn play_sample(&mut self, _id: SampleId, _gain: f64, _pan: f64, _rate: f64, _fallback: SfxId) {
        self.calls.borrow_mut().push("sample".into());
    }
    fn siren(&mut self, on: bool) {
        self.calls.borrow_mut().push(format!("siren {on}"));
    }
    fn set_volume(&mut self, v: f64) {
        self.calls.borrow_mut().push(format!("volume {v}"));
    }
    fn unlock(&mut self) {
        self.calls.borrow_mut().push("unlock".into());
    }
    fn menu_music(&mut self, on: bool) {
        self.calls.borrow_mut().push(format!("music {on}"));
    }
}

/// A store the test can read after the app took ownership of its copy.
#[derive(Clone, Default)]
struct SharedStore(Rc<RefCell<MemoryStore>>);

impl Store for SharedStore {
    fn get(&self, key: &str) -> Result<Option<String>, wolfs_game::store::StoreError> {
        self.0.borrow().get(key)
    }
    fn set(&mut self, key: &str, value: &str) -> Result<(), wolfs_game::store::StoreError> {
        self.0.borrow_mut().set(key, value)
    }
}

struct Harness {
    app: GameApp<FakePage, NoIo>,
    page: FakePage,
    store: SharedStore,
    sink: SinkLog,
    ms: f64,
}

impl Harness {
    fn new(search: &str) -> Self {
        let page = FakePage::default();
        page.now.set(1.0);
        let store = SharedStore::default();
        let sink = SinkLog::default();
        let app = GameApp::new(
            page.clone(),
            Config::from_search(search),
            Box::new(store.clone()),
            Box::new(sink.clone()),
            NoIo,
            1000.0,
        );
        Harness { app, page, store, sink, ms: 1000.0 }
    }

    /// Advances the clock by `sec` and runs one frame.
    fn frame(&mut self, sec: f64) -> FramePlan {
        self.ms += sec * 1000.0;
        self.page.now.set(self.ms / 1000.0);
        self.app.frame(self.ms)
    }

    fn wait(&mut self, sec: f64) {
        self.ms += sec * 1000.0;
        self.page.now.set(self.ms / 1000.0);
    }

    fn key(&mut self, code: &str) -> bool {
        self.app.on_key_down(code, false)
    }

    /// Title -> New Game -> intro -> any key -> playing, lock granted.
    fn start_playing(&mut self) {
        self.key("Enter");
        assert_eq!(self.app.ui.screen, Screen::Intro);
        self.wait(1.0);
        self.key("KeyX");
        assert_eq!(self.app.ui.screen, Screen::Playing);
        self.page.locked.set(true);
        self.app.on_pointer_lock_change();
    }
}

#[test]
fn boots_on_the_title_with_stored_options_applied() {
    let h = Harness::new("");
    assert_eq!(h.app.ui.screen, Screen::Title);
    assert!(!h.app.ui.has_save);
    assert!(h.sink.calls.borrow().contains(&"volume 0.8".to_string()));
    assert!(h.app.session.is_none());
}

#[test]
fn new_game_starts_a_session_saves_it_and_asks_for_the_lock() {
    let mut h = Harness::new("");
    h.start_playing();
    assert!(h.app.session.is_some());
    assert_eq!(h.page.lock_requests.get(), 1);
    assert!(h.store.get(SAVE_KEY).unwrap().is_some(), "the autosave is written on level entry");
}

#[test]
fn the_sim_steps_only_while_playing_with_the_lock() {
    let mut h = Harness::new("");
    h.start_playing();
    h.frame(0.0);
    let t0 = h.app.session.as_ref().unwrap().world.tick;
    h.frame(0.1);
    let t1 = h.app.session.as_ref().unwrap().world.tick;
    assert!(t1 > t0, "locked play steps the sim");
    h.page.locked.set(false);
    h.app.on_pointer_lock_change();
    assert_eq!(h.app.ui.screen, Screen::Paused);
    h.frame(0.5);
    h.frame(0.5);
    assert_eq!(h.app.session.as_ref().unwrap().world.tick, t1, "paused: no steps");
}

#[test]
fn held_keys_move_the_player_and_blur_drops_them() {
    let mut h = Harness::new("");
    h.start_playing();
    h.frame(0.0);
    let x0 = h.app.session.as_ref().unwrap().world.player.pos;
    assert!(h.key("KeyW"), "a game key is kept from the page while locked");
    h.frame(0.2);
    let x1 = h.app.session.as_ref().unwrap().world.player.pos;
    assert_ne!(x0, x1);
    h.app.on_blur();
    assert_eq!(h.app.ui.screen, Screen::Paused);
    assert!(h.app.input.state.held.is_empty());
}

#[test]
fn pausing_freezes_the_last_world_frame_under_the_screen() {
    let mut h = Harness::new("");
    h.start_playing();
    let live = h.frame(0.1);
    assert!(live.world.is_some());
    assert!(live.screen.is_none(), "locked play draws no screen");
    h.page.locked.set(false);
    h.app.on_pointer_lock_change();
    let first = h.frame(0.1);
    let frozen_time = first.world.as_ref().unwrap().time;
    let later = h.frame(1.0);
    assert_eq!(later.world.as_ref().unwrap().time, frozen_time, "the frozen frame keeps its time");
    assert!(later.screen.is_some());
}

#[test]
fn unlocked_play_draws_the_click_to_play_screen_and_a_click_asks_again() {
    let mut h = Harness::new("");
    h.key("Enter");
    h.wait(1.0);
    h.key("KeyX");
    let plan = h.frame(0.1);
    assert!(plan.world.is_some());
    assert!(plan.screen.is_some());
    h.app.on_mouse_down(0, (160.0, 80.0));
    assert_eq!(h.page.lock_requests.get(), 2);
}

#[test]
fn death_runs_the_death_camera_then_closes_the_iris() {
    let mut h = Harness::new("");
    h.start_playing();
    h.frame(0.1);
    h.app.session.as_mut().unwrap().world.status = Status::Dead;
    h.frame(0.02);
    assert_eq!(h.app.ui.screen, Screen::Dead);
    let p = h.frame(0.1);
    let v = p.world.unwrap();
    assert!(v.death.is_some());
    assert!(!v.crosshair);
    assert!(p.screen.unwrap().death_cam.is_some());
    assert_eq!(p.iris, 0.0, "the camera falls before the iris moves");
    let p = h.frame(2.0);
    assert_eq!(p.iris, 1.0);
}

#[test]
fn restart_after_death_opens_the_iris() {
    let mut h = Harness::new("");
    h.start_playing();
    h.frame(0.1);
    h.app.session.as_mut().unwrap().world.status = Status::Dead;
    h.frame(0.02);
    h.wait(3.0);
    h.key("KeyX");
    assert_eq!(h.app.ui.screen, Screen::Playing);
    assert_eq!(h.app.session.as_ref().unwrap().world.status, Status::Playing, "the level restarted");
    let p = h.frame(0.0);
    assert_eq!(p.iris, 1.0);
    let p = h.frame(IRIS_OPEN_SEC);
    assert_eq!(p.iris, 0.0);
}

#[test]
fn the_lift_leads_to_the_summary_with_its_rows() {
    let mut h = Harness::new("");
    h.start_playing();
    h.frame(0.1);
    h.app.session.as_mut().unwrap().world.status = Status::Complete;
    h.frame(0.02);
    assert_eq!(h.app.ui.screen, Screen::Summary);
    let p = h.frame(0.1);
    let info = p.screen.unwrap();
    assert_eq!(info.summary.unwrap().1.len(), 3);
    assert!(h.sink.calls.borrow().contains(&"siren false".to_string()), "leaving play mutes the siren");
}

#[test]
fn quitting_keeps_the_save_and_offers_continue() {
    let mut h = Harness::new("");
    h.start_playing();
    h.page.locked.set(false);
    h.app.on_pointer_lock_change();
    assert_eq!(h.app.ui.screen, Screen::Paused);
    // Pause: Resume, Options, Quit to title.
    h.wait(1.0);
    h.key("ArrowDown");
    h.key("ArrowDown");
    h.key("Enter");
    assert_eq!(h.app.ui.screen, Screen::Title);
    assert!(h.app.session.is_none());
    assert!(h.app.ui.has_save);
}

#[test]
fn dev_cheats_need_dev_and_a_session() {
    let mut h = Harness::new("?dev");
    assert!(h.key("F1"), "a cheat key is kept from the page");
    assert!(h.app.session.is_none());
    h.start_playing();
    h.key("F1");
    let p = &h.app.session.as_ref().unwrap().world.player;
    assert_eq!(p.weapons, vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg]);
    h.key("F2");
    assert!(h.app.session.as_ref().unwrap().world.player.god);
    h.key("F3");
    assert!(h.frame(0.1).frame_time_ms.is_some());
    h.key("F4");
    assert!(h.frame(0.1).tactics_log);

    let mut plain = Harness::new("");
    plain.start_playing();
    assert!(!plain.key("F1"));
    assert_eq!(plain.app.session.as_ref().unwrap().world.player.weapons.len(), 2);
}

#[test]
fn dev_sessions_never_touch_the_real_autosave() {
    for search in ["?dev", "?give=all", "?level=boss"] {
        let mut h = Harness::new(search);
        h.start_playing();
        assert!(h.store.get(SAVE_KEY).unwrap().is_none(), "{search}");
    }
}

#[test]
fn level_boss_plays_the_arena_with_the_give_all_loadout() {
    let mut h = Harness::new("?level=boss&give=all");
    h.start_playing();
    let w = &h.app.session.as_ref().unwrap().world;
    assert_eq!(w.level.source.id, "bossArena");
    assert_eq!(w.player.weapons.len(), 4);
}

#[test]
fn options_changes_apply_live_and_are_saved() {
    let mut h = Harness::new("");
    // Title: New Game, Options, Preview (Continue only with a save).
    h.key("ArrowDown");
    h.key("Enter");
    assert_eq!(h.app.ui.screen, Screen::Options);
    // Brightness, Mouse sensitivity, Volume: lower the volume one step.
    h.key("ArrowDown");
    h.key("ArrowDown");
    h.key("ArrowLeft");
    assert!(h.sink.calls.borrow().iter().any(|c| c == "volume 0.75"));
    let stored = h.store.get(OPTIONS_KEY).unwrap().unwrap();
    assert!(stored.contains("0.75"), "{stored}");
    assert!(h.frame(0.1).screen.unwrap().tactics.is_some(), "the options screen shows the Tactical AI status");
}

#[test]
fn every_keydown_and_click_unlocks_audio() {
    let mut h = Harness::new("");
    h.key("KeyQ");
    h.app.on_mouse_down(0, (0.0, 0.0));
    let unlocks = h.sink.calls.borrow().iter().filter(|c| *c == "unlock").count();
    assert_eq!(unlocks, 2);
}

/// Network calls that finish when the test says so.
#[derive(Default)]
struct QueuedIo {
    permission_probes: Vec<u64>,
    done: Vec<IoResult>,
}

impl TacticsIo for QueuedIo {
    fn now_ms(&self) -> f64 {
        0.0
    }
    fn query_permission(&mut self, probe: u64) {
        self.permission_probes.push(probe);
    }
    fn start_health(&mut self, _probe: u64) {}
    fn abort_health(&mut self, _probe: u64) {}
    fn start_decide(&mut self, _flight: u64, _request: &DecisionRequest) {}
    fn abort_decide(&mut self, _flight: u64) {}
}

impl IoQueue for QueuedIo {
    fn drain(&mut self) -> Vec<IoResult> {
        std::mem::take(&mut self.done)
    }
}

#[test]
fn finished_network_calls_reach_the_advisor_on_the_next_frame() {
    let page = FakePage::default();
    let mut store = MemoryStore::new();
    store.set(OPTIONS_KEY, r#"{"version":1,"gamma":1,"sensitivity":1,"volume":0.8,"tacticalAi":true}"#).unwrap();
    let mut app = GameApp::new(page, Config::from_search(""), Box::new(store), Box::new(SinkLog::default()), QueuedIo::default(), 0.0);
    assert_eq!(app.tactics_status(), TacticsStatus::Checking, "a stored On probes the server at page load");
    let probe = app.tactics.advisor.io.permission_probes[0];
    app.tactics.advisor.io.done.push(IoResult::Permission(probe, LoopbackPermission::Denied));
    assert_eq!(app.tactics_status(), TacticsStatus::Checking);
    app.frame(16.0);
    assert_eq!(app.tactics_status(), TacticsStatus::Denied);
}

#[test]
fn menu_music_plays_on_the_title_and_intro_and_stops_for_play_sending_only_changes() {
    let mut h = Harness::new("");
    h.frame(0.016);
    h.frame(0.016);
    let music = |h: &Harness| h.sink.calls.borrow().iter().filter(|c| c.starts_with("music")).cloned().collect::<Vec<_>>();
    assert_eq!(music(&h), vec!["music true"], "on at the title, sent once");
    h.start_playing();
    h.frame(0.016);
    h.frame(0.016);
    assert_eq!(music(&h), vec!["music true", "music false"], "off in play");
    h.page.locked.set(false);
    h.app.on_pointer_lock_change();
    h.frame(0.016);
    assert_eq!(h.app.ui.screen, Screen::Paused);
    assert_eq!(music(&h).len(), 2, "the pause stays quiet");
}
