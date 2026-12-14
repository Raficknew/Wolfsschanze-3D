//! The game around the simulation: screens, session, options, input, feedback trackers, sound routing, the tactics
//! advisor and the frame loop (port of `src/game.ts`). Nothing here touches the DOM: the browser layer
//! (`browser.rs`) feeds events in through the `on_*` methods, calls `frame` once per animation frame and draws the
//! returned [`FramePlan`]. Platform services come in through [`Platform`] and [`IoQueue`], so tests drive it natively.

use wolfs_game::audio_route::{AudioSink, Footsteps, route_events};
use wolfs_game::dev::{DevCheat, DevLevels, dev_cheat, dev_flags, dev_levels, dev_loadout, give_all, session_uses_memory_store, smooth_frame_ms, toggle_god};
use wolfs_game::feedback::{DeathCam, DynLight, FlashTracker, HitConfirm, HitMark, MessageMark, MessageTracker, WinceTracker, death_cam};
use wolfs_game::flow::{Effect, FROZEN_SCREENS, lock_granted, loop_change, screen_change};
use wolfs_game::frame::FrameClock;
use wolfs_game::input::Input;
use wolfs_game::options::{Options, load_options, save_options};
use wolfs_game::save::load_save;
use wolfs_game::session::Session;
use wolfs_game::store::{MemoryStore, Store};
use wolfs_game::tactics::advisor::{DecideOutcome, TacticsAdvisor, TacticsIo};
use wolfs_game::tactics::log::TacticsLog;
use wolfs_game::tactics::{LoopbackPermission, TacticsStatus};
use wolfs_game::tactics_host::TacticsHost;
use wolfs_game::ui::menu::{UiResult, UiState, enter_from_play, initial_ui, ui_key, ui_pointer};
use wolfs_game::ui::screens::{OptionsFrom, Screen, ScreenEvent, menu_music_on, next_screen};
use wolfs_game::ui::summary::summary_rows;
use wolfs_game::ui::text;
use wolfs_game::ui::summary::SummaryRow;
use wolfs_overlay::{ScreenInfo, SummaryInfo};
use wolfs_sim::level::LevelSource;
use wolfs_sim::level::data::{boss_arena_level, campaign};
use wolfs_sim::sim::ai::tactics::squads;
use wolfs_sim::sim::{Command, Loadout, Status, step, take_events};

use crate::iris::{IrisCue, iris};

/// What the game needs from the page besides events.
pub trait Platform {
    /// Seconds on the render clock (`performance.now() / 1000`), the clock input event times are read on.
    fn now(&self) -> f64;
    /// The pointer is locked to the game canvas.
    fn locked(&self) -> bool;
    /// Asks for the pointer lock; every refusal (a throw or a rejected promise) is swallowed: playing then stays
    /// unlocked, shows "Click to play", and a click asks again.
    fn request_lock(&mut self);
    fn exit_lock(&mut self);
    /// `Math.random()`, for the sound routing's pitch variation (never the simulation).
    fn random(&mut self) -> f64;
    /// `console.debug`, for the dev session's tactics log.
    fn debug(&self, _msg: &str) {}
}

/// An outcome the platform's [`TacticsIo`] collected from a network call, handed to the advisor on the next frame.
#[derive(Clone, Debug, PartialEq)]
pub enum IoResult {
    Permission(u64, LoopbackPermission),
    Health(u64, bool),
    Decide(u64, DecideOutcome),
}

/// A [`TacticsIo`] whose calls finish later; their outcomes are collected and drained once per frame.
pub trait IoQueue: TacticsIo {
    fn drain(&mut self) -> Vec<IoResult>;
}

/// What the page's URL asks for (`?dev`, `?give=all`, `?level=boss`).
#[derive(Clone, Debug)]
pub struct Config {
    /// Levels in play order: the campaign, or the boss arena alone for `?level=boss`.
    pub levels: Vec<LevelSource>,
    /// `?level=boss` (a dev level set).
    pub dev_levels: bool,
    /// `?give=all`: the start (and restart) loadout.
    pub dev_loadout: Option<Loadout>,
    /// `?dev` (any value): F1-F4 cheats, and every decision logged to the console.
    pub dev: bool,
}

impl Config {
    pub fn from_search(search: &str) -> Config {
        let boss = dev_levels(search) == DevLevels::BossArena;
        Config {
            levels: if boss { vec![boss_arena_level()] } else { campaign() },
            dev_levels: boss,
            dev_loadout: dev_loadout(search),
            dev: dev_flags(search).enabled,
        }
    }
}

/// The world as one frame shows it (or as a frozen screen keeps it).
#[derive(Clone, Debug, PartialEq)]
pub struct WorldView {
    pub time: f64,
    pub dyn_lights: Vec<DynLight>,
    pub hit: Option<HitMark>,
    pub message: Option<MessageMark>,
    pub wince: bool,
    pub death: Option<DeathCam>,
    pub crosshair: bool,
}

/// Owned screen extras for one frame; `info()` lends them to the overlay as its borrowed `ScreenInfo`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenPlan {
    /// The finished level's name and summary rows.
    pub summary: Option<(String, Vec<SummaryRow>)>,
    /// While the death camera runs.
    pub death_cam: Option<DeathCam>,
    /// The Tactical AI status under its toggle on the options screen.
    pub tactics: Option<TacticsStatus>,
}

impl ScreenPlan {
    pub fn info(&self) -> ScreenInfo<'_> {
        ScreenInfo {
            summary: self.summary.as_ref().map(|(name, rows)| SummaryInfo { name, rows }),
            death_text_visible: self.death_cam.map(|c| c.text_visible),
            tactics: self.tactics,
        }
    }
}

/// What to draw this frame. The world is the session's (`GameApp::session`); with `world` None the frame has none
/// (title, intro, options from the title): only the screen over black.
#[derive(Clone, Debug, PartialEq)]
pub struct FramePlan {
    pub world: Option<WorldView>,
    /// Draw the current screen (`GameApp::ui`) with these extras.
    pub screen: Option<ScreenPlan>,
    /// F3: the smoothed frame time.
    pub frame_time_ms: Option<f64>,
    /// F4: the tactical decision log.
    pub tactics_log: bool,
    pub iris: f32,
    pub gamma: f32,
}

/// The game. `P` is the page, `I` the tactics server's network calls.
pub struct GameApp<P: Platform, I: IoQueue> {
    pub platform: P,
    pub cfg: Config,
    /// Options live in the real store, always.
    store: Box<dyn Store>,
    /// A `?give=all`, `?level=boss` or `?dev` session saves to (and Continue reads from) this page-long store, so
    /// neither a dev loadout nor a dev level reaches the player's autosave.
    session_mem: Option<MemoryStore>,
    pub input: Input,
    pub sink: Box<dyn AudioSink>,
    footsteps: Footsteps,
    flashes: FlashTracker,
    hits: HitConfirm,
    messages: MessageTracker,
    wince: WinceTracker,
    /// Render time of the last frame: the clock messages and the wince run on.
    render_time: f64,
    /// The play-through; created by New Game or Continue, dropped by Quit to title.
    pub session: Option<Session>,
    /// Set when a screen over a frozen frame opens: the next frame renders the world once more under it.
    freeze_next: bool,
    /// The last world frame drawn: what a screen over a frozen frame shows.
    frozen: Option<WorldView>,
    /// Render-clock time Dąb's death was seen; drives the death camera. None while alive.
    death_at: Option<f64>,
    /// Iris: what last opened or closed it, and when.
    iris_cue: Option<(IrisCue, f64)>,
    /// A level change is pending: the next start of play opens the iris.
    fresh_level: bool,
    show_frame_time: bool,
    frame_ms: f64,
    last_frame_sec: f64,
    show_tactics_log: bool,
    pub ui: UiState,
    pub tactics_log: TacticsLog,
    pub tactics: TacticsHost<TacticsAdvisor<I>>,
    gamma: f64,
    clock: FrameClock,
    /// What the sink was last told about the menu music (only changes are sent).
    music_sent: Option<bool>,
}

impl<P: Platform, I: IoQueue> GameApp<P, I> {
    /// The game on page load: the title. `store` is the browser store (with its memory fallback), `now_ms` the
    /// animation clock (`performance.now()`).
    pub fn new(platform: P, cfg: Config, store: Box<dyn Store>, sink: Box<dyn AudioSink>, io: I, now_ms: f64) -> Self {
        let session_mem =
            session_uses_memory_store(cfg.dev_loadout.is_some(), cfg.dev_levels, cfg.dev).then(MemoryStore::new);
        let options = load_options(store.as_ref());
        let now = platform.now();
        let mut app = GameApp {
            platform,
            cfg,
            store,
            session_mem,
            input: Input::new(),
            sink,
            footsteps: Footsteps::new(),
            flashes: FlashTracker::new(),
            hits: HitConfirm::new(),
            messages: MessageTracker::new(),
            wince: WinceTracker::new(),
            render_time: 0.0,
            session: None,
            freeze_next: false,
            frozen: None,
            death_at: None,
            iris_cue: None,
            fresh_level: false,
            show_frame_time: false,
            frame_ms: 0.0,
            last_frame_sec: 0.0,
            show_tactics_log: false,
            ui: initial_ui(options, false, now),
            tactics_log: TacticsLog::new(),
            tactics: TacticsHost::new(TacticsAdvisor::new(io)),
            gamma: options.gamma,
            clock: FrameClock::new(now_ms),
            music_sent: None,
        };
        app.ui.has_save = app.has_save();
        app.apply_options(options);
        app
    }

    fn session_store(&mut self) -> &mut dyn Store {
        match &mut self.session_mem {
            Some(m) => m,
            None => self.store.as_mut(),
        }
    }

    fn has_save(&mut self) -> bool {
        let n = self.cfg.levels.len();
        load_save(self.session_store(), n).is_some()
    }

    fn locked(&self) -> bool {
        self.platform.locked()
    }

    fn apply_options(&mut self, o: Options) {
        self.gamma = o.gamma;
        self.sink.set_volume(o.volume);
        self.tactics.set_enabled(o.tactical_ai);
    }

    fn request_lock(&mut self) {
        if !self.locked() {
            self.platform.request_lock();
        }
    }

    /// Fresh per-level render and audio state, on every level change (restart, next level, new game, continue, quit).
    fn reset_level_state(&mut self) {
        self.flashes = FlashTracker::new();
        self.hits = HitConfirm::new();
        self.messages = MessageTracker::new();
        self.wince = WinceTracker::new();
        self.sink.siren(false);
        self.footsteps.reset();
        self.death_at = None;
        self.tactics.level_changed();
        self.frozen = None;
        self.fresh_level = true;
    }

    /// Runs effects from `screen_change` or `lock_granted`, in order.
    fn run(&mut self, effects: &[Effect]) {
        for &e in effects {
            match e {
                Effect::NewSession | Effect::ContinueSession => {
                    let n = self.cfg.levels.len();
                    let from = if e == Effect::ContinueSession { load_save(self.session_store(), n) } else { None };
                    let levels = self.cfg.levels.clone();
                    let dev = self.cfg.dev_loadout.clone();
                    let store: &mut dyn Store = match &mut self.session_mem {
                        Some(m) => m,
                        None => self.store.as_mut(),
                    };
                    self.session = Session::new(levels, store, from.as_ref(), 1, dev).ok();
                }
                Effect::DropSession => self.session = None,
                Effect::RestartLevel => {
                    if let Some(s) = self.session.as_mut() {
                        s.restart_level();
                    }
                }
                Effect::NextLevel => {
                    let store: &mut dyn Store = match &mut self.session_mem {
                        Some(m) => m,
                        None => self.store.as_mut(),
                    };
                    if let Some(s) = self.session.as_mut() {
                        s.next_level(store);
                    }
                }
                Effect::ResetLevel => self.reset_level_state(),
                Effect::ApplyOptions => {
                    let o = self.ui.options;
                    self.apply_options(o);
                    save_options(self.store.as_mut(), o);
                }
                Effect::RefreshSave => self.ui.has_save = self.has_save(),
                Effect::Blur => self.input.on_blur(),
                Effect::Freeze => self.freeze_next = true,
                Effect::RequestLock => self.request_lock(),
                Effect::ExitLock => {
                    if self.locked() {
                        self.platform.exit_lock();
                    }
                }
                Effect::MuteLoops => self.sink.siren(false),
                Effect::ResumeLoops => {
                    let on = self.session.as_ref().is_some_and(|s| s.world.alarm.active);
                    self.sink.siren(on);
                }
            }
        }
    }

    /// Applies an input's result: the new state, then the effects `screen_change` and `loop_change` decide for it.
    fn apply(&mut self, r: UiResult) {
        let prev = self.ui.screen;
        self.ui = r.ui;
        let mut effects = screen_change(prev, self.ui.screen, r.action);
        effects.extend(loop_change(prev, self.ui.screen));
        self.run(&effects);
        if prev != Screen::Playing && self.ui.screen == Screen::Playing && self.fresh_level {
            self.fresh_level = false;
            self.iris_cue = Some((IrisCue::LevelStart, self.platform.now()));
        }
    }

    /// The screen `ev` leads to from playing, at once (lock lost, blur, death, the elevator). Death starts the death
    /// camera; its screen counts as appeared only when the camera is done (`enter_from_play`).
    fn leave_playing(&mut self, ev: ScreenEvent) {
        if self.ui.screen != Screen::Playing {
            return;
        }
        let t = self.platform.now();
        let next = next_screen(Screen::Playing, ev, Some(self.ui.options_from));
        if next == Screen::Dead {
            self.death_at = Some(t);
            self.iris_cue = Some((IrisCue::Death, t));
        } else if next == Screen::Summary {
            self.iris_cue = Some((IrisCue::LevelEnd, t));
        }
        let ui = enter_from_play(self.ui, next, t);
        self.apply(UiResult { ui, action: None });
    }

    /// Dev cheats (F1-F4, only with `?dev`): F1 every weapon and full ammo, F2 god mode on/off (both confirmed by a
    /// message, both need a session), F3 the frame-time readout, F4 the tactical decision log. True for a cheat key,
    /// which then reaches neither the screens nor the browser.
    fn dev_key(&mut self, code: &str, repeat: bool) -> bool {
        let Some(cheat) = dev_cheat(code, self.cfg.dev) else { return false };
        if repeat {
            return true;
        }
        match cheat {
            DevCheat::FrameTime => self.show_frame_time = !self.show_frame_time,
            DevCheat::TacticsLog => self.show_tactics_log = !self.show_tactics_log,
            DevCheat::GiveAll => {
                if let Some(s) = self.session.as_mut() {
                    give_all(&mut s.world.player);
                    self.messages.show(text::DEV_ALL_WEAPONS, self.render_time);
                }
            }
            DevCheat::God => {
                if let Some(s) = self.session.as_mut() {
                    let on = toggle_god(&mut s.world.player);
                    self.messages.show(if on { text::DEV_GOD_ON } else { text::DEV_GOD_OFF }, self.render_time);
                }
            }
        }
        true
    }

    // ---- Events. Each handler runs the game input's listener first, then the game's own, as the TypeScript
    // ---- listeners were registered (createInput before game.ts's own).

    /// keydown on the window; true when the page must `preventDefault` it.
    pub fn on_key_down(&mut self, code: &str, repeat: bool) -> bool {
        let prevent = self.input.key_down(code, repeat, self.locked()).prevent_default;
        self.sink.unlock();
        if self.dev_key(code, repeat) {
            return true;
        }
        if self.ui.screen == Screen::Playing && self.locked() {
            return prevent;
        }
        let r = ui_key(self.ui, code, repeat, self.platform.now());
        self.apply(r);
        prevent
    }

    pub fn on_key_up(&mut self, code: &str) {
        self.input.key_up(code);
    }

    /// mousemove on the window; `fb` is the pointer in framebuffer pixels.
    pub fn on_mouse_move(&mut self, movement_x: f64, fb: (f64, f64)) {
        let locked = self.locked();
        self.input.mouse_move(movement_x, locked);
        if !locked {
            let r = ui_pointer(self.ui, fb.0, fb.1, false, self.platform.now());
            self.apply(r);
        }
    }

    /// mousedown on the canvas (the game input's listener; it runs before the window's).
    pub fn on_canvas_mouse_down(&mut self, button: i16) {
        let locked = self.locked();
        self.input.mouse_down(button, locked);
    }

    /// mousedown on the window.
    pub fn on_mouse_down(&mut self, button: i16, fb: (f64, f64)) {
        if button != 0 {
            return;
        }
        self.sink.unlock();
        if self.ui.screen == Screen::Playing && self.locked() {
            return;
        }
        let r = ui_pointer(self.ui, fb.0, fb.1, true, self.platform.now());
        self.apply(r);
    }

    pub fn on_mouse_up(&mut self, button: i16) {
        self.input.mouse_up(button);
    }

    /// wheel on the canvas; `time_stamp` is `Event.timeStamp` (ms).
    pub fn on_wheel(&mut self, delta_y: f64, time_stamp: f64) {
        let locked = self.locked();
        self.input.wheel(delta_y, time_stamp, locked);
    }

    pub fn on_pointer_lock_change(&mut self) {
        if !self.locked() {
            self.leave_playing(ScreenEvent::Esc);
        } else {
            let effects = lock_granted(self.ui.screen);
            self.run(&effects);
        }
    }

    /// The window lost focus (or the page was hidden): drop held input, pause.
    pub fn on_blur(&mut self) {
        self.input.on_blur();
        self.leave_playing(ScreenEvent::Esc);
    }

    // ---- Frame ------------------------------------------------------------------------------------------------

    /// Hands the finished network calls to the advisor and runs its timeouts.
    fn pump_tactics(&mut self) {
        let results = self.tactics.advisor.io.drain();
        for r in results {
            match r {
                IoResult::Permission(probe, perm) => self.tactics.advisor.on_permission(probe, perm),
                IoResult::Health(probe, ok) => self.tactics.advisor.on_health(probe, ok),
                IoResult::Decide(flight, outcome) => self.tactics.advisor.on_decide(flight, outcome),
            }
        }
        self.tactics.advisor.poll();
    }

    /// Decisions the advisor handed out, into the log (and the console in a dev session).
    fn log_decisions(&mut self) {
        record_decisions(&mut self.tactics.advisor, &mut self.tactics_log, &self.platform, self.cfg.dev);
    }

    /// One sim step with the frame's command (`first`: the frame's first step, which carries squad advice).
    fn step(&mut self, cmd: Command, first: bool) {
        let Some(session) = self.session.as_mut() else { return };
        if session.world.status == Status::Playing {
            let world = &mut session.world;
            let cmd = if first { self.tactics.with_advice(cmd, world) } else { cmd };
            // Advice handed out is logged before the step whose `OrderChosen` events the log matches it with.
            record_decisions(&mut self.tactics.advisor, &mut self.tactics_log, &self.platform, self.cfg.dev);
            step(world, &cmd);
            let events = take_events(world);
            self.flashes.track_flashes(&events, world.tick);
            self.hits.track(&events);
            self.messages.track(&events, self.render_time);
            self.wince.track(&events, self.render_time);
            let platform = &mut self.platform;
            route_events(&events, world, self.sink.as_mut(), &mut || platform.random());
            self.tactics_log.track(&events);
            self.footsteps.update(world, self.sink.as_mut());
            self.tactics.after_step(world);
        }
        match session.world.status {
            Status::Playing => {}
            Status::Dead => self.leave_playing(ScreenEvent::Died),
            Status::Complete => self.leave_playing(ScreenEvent::LevelComplete),
        }
    }

    /// Screen extras: the summary's level name and rows, the Tactical AI status on the options screen.
    fn screen_info(&self) -> ScreenPlan {
        if self.ui.screen == Screen::Options {
            return ScreenPlan { tactics: Some(self.tactics.status()), ..ScreenPlan::default() };
        }
        let (Screen::Summary, Some(s)) = (self.ui.screen, self.session.as_ref()) else { return ScreenPlan::default() };
        let w = &s.world;
        ScreenPlan {
            summary: Some((w.level.source.name.clone(), summary_rows(&w.stats, s.level_time_sec()))),
            ..ScreenPlan::default()
        }
    }

    /// Fighting squads, for the F4 log header.
    /// Title-menu music on the title, its options and the intro, off elsewhere. The sink remembers a request made
    /// before the first key or click and starts the music on unlock.
    fn sync_menu_music(&mut self) {
        let want = menu_music_on(self.ui.screen, self.ui.options_from);
        if self.music_sent != Some(want) {
            self.sink.menu_music(want);
            self.music_sent = Some(want);
        }
    }

    pub fn fighting_squads(&self) -> usize {
        self.session.as_ref().map_or(0, |s| squads(&s.world).len())
    }

    /// One animation frame at `now_ms` (`performance.now()`): the sim steps due (only while playing with the pointer
    /// locked), then what to draw.
    pub fn frame(&mut self, now_ms: f64) -> FramePlan {
        self.sync_menu_music();
        self.pump_tactics();
        self.log_decisions();
        let paused = !(self.session.is_some() && self.ui.screen == Screen::Playing && self.locked());
        // The steps run after the clock: the command is still read lazily on the frame's first step, and nothing a
        // step does (leaving play) reaches the input before this frame's command was taken, as in the original.
        let mut cmds = Vec::new();
        let sensitivity = self.ui.options.sensitivity;
        let input = &mut self.input;
        self.clock.frame(now_ms, paused, || input.consume_command(sensitivity), |c| cmds.push(c));
        for (i, c) in cmds.into_iter().enumerate() {
            self.step(c, i == 0);
        }
        self.render(now_ms / 1000.0)
    }

    fn dev_plan(&self, plan: &mut FramePlan) {
        if self.show_frame_time {
            plan.frame_time_ms = Some(self.frame_ms);
        }
        plan.tactics_log = self.cfg.dev && self.show_tactics_log;
    }

    fn render(&mut self, t: f64) -> FramePlan {
        self.render_time = t;
        if self.last_frame_sec > 0.0 {
            self.frame_ms = smooth_frame_ms(self.frame_ms, (t - self.last_frame_sec) * 1000.0);
        }
        self.last_frame_sec = t;
        let s = self.ui.screen;
        let over_frame = FROZEN_SCREENS.contains(&s) || (s == Screen::Options && self.ui.options_from == OptionsFrom::Paused);
        let mut plan = FramePlan {
            world: None,
            screen: None,
            frame_time_ms: None,
            tactics_log: false,
            iris: self.iris_cue.map_or(0.0, |(cue, at)| iris(cue, t - at)),
            gamma: self.gamma as f32,
        };
        self.dev_plan(&mut plan);
        let tick = self.session.as_ref().map(|s| s.world.tick);
        match (tick, self.death_at) {
            (Some(tick), Some(dead)) if s == Screen::Dead => {
                // Death camera: the world as it was at death (the sim no longer steps), drawn every frame from the
                // falling eye; no hit marks or messages. The death screen draws its text once the camera is done.
                let cam = death_cam(t - dead);
                plan.world = Some(WorldView {
                    time: t,
                    dyn_lights: self.flashes.active_dyn_lights(tick),
                    hit: None,
                    message: None,
                    wince: false,
                    death: Some(cam),
                    crosshair: false,
                });
                plan.screen = Some(ScreenPlan { death_cam: Some(cam), ..ScreenPlan::default() });
                self.frozen = plan.world.clone();
                self.freeze_next = false;
            }
            (Some(tick), _) if s == Screen::Playing || (self.freeze_next && over_frame) => {
                // Live play; without the lock the same frame with its click-to-play line. Right after play stops, one
                // last world frame (the death, the elevator) becomes the frozen frame under the screen.
                let view = WorldView {
                    time: t,
                    dyn_lights: self.flashes.active_dyn_lights(tick),
                    hit: self.hits.sample(t),
                    message: self.messages.sample(t),
                    wince: self.wince.active(t),
                    death: None,
                    crosshair: true,
                };
                if !(s == Screen::Playing && self.locked()) {
                    plan.screen = Some(self.screen_info());
                }
                self.frozen = Some(view.clone());
                plan.world = Some(view);
                self.freeze_next = false;
            }
            _ => {
                // A screen alone, or over the frozen frame.
                if over_frame && self.session.is_some() {
                    plan.world = self.frozen.clone();
                }
                plan.screen = Some(self.screen_info());
            }
        }
        plan
    }

    /// The tactics status, for the F4 header.
    pub fn tactics_status(&self) -> TacticsStatus {
        self.tactics.status()
    }
}

/// Moves the decisions the advisor handed out into the log, and to the console in a dev session (`logDecision`).
fn record_decisions<I: TacticsIo>(advisor: &mut TacticsAdvisor<I>, log: &mut TacticsLog, platform: &impl Platform, dev: bool) {
    for e in advisor.drain_log() {
        if dev {
            platform.debug(&format!("[tactics] {e:?}"));
        }
        log.record(e);
    }
}

#[cfg(test)]
mod tests;
