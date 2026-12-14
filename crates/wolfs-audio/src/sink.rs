//! The sink's logic (port of `createWebAudioSink` in `src/audio/audioSystem.ts`), generic over the audio graph so it
//! runs against a mock in tests and against Web Audio in the browser (`web.rs`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wolfs_game::audio_route::{AudioSink, SampleId, SfxId};

use crate::graph::{Filter, Graph, Param, Wave};
use crate::sfx::play_recipe;

const SIREN_LEVEL: f64 = 0.18;
/// Gain of the menu music under the master volume (the loop itself is about -20 dBFS RMS).
pub const MUSIC_LEVEL: f64 = 0.8;
/// Seconds the menu music takes to come in and to go.
pub const MUSIC_FADE_IN: f64 = 1.5;
pub const MUSIC_FADE_OUT: f64 = 0.8;

/// Decoded samples by id; filled asynchronously after unlock.
pub type SampleMap<B> = Rc<RefCell<HashMap<SampleId, B>>>;

/// Creates the audio context; `None` when there is no audio support or construction fails (then a later unlock
/// tries again).
pub type Factory<G> = Box<dyn FnMut() -> Option<G>>;
/// Starts loading every sample into the map; called once, right after the context is created.
pub type Loader<G> = Box<dyn FnMut(&mut G, SampleMap<<G as Graph>::Buffer>)>;

/// Renders the menu music's PCM (mono, `crate::music::SAMPLE_RATE`); called once, when the music first plays.
pub type MusicSource = Box<dyn FnMut() -> Vec<f32>>;

struct Music<N> {
    gain: N,
    src: N,
}

struct Siren<N> {
    gain: N,
    osc: N,
    lfo: N,
}

/// Sink state. No context exists until `unlock()` (a user gesture).
pub struct SinkCore<G: Graph> {
    factory: Factory<G>,
    loader: Loader<G>,
    rand: Box<dyn FnMut() -> f64>,
    ctx: Option<G>,
    sfx_bus: Option<G::Node>,
    master: Option<G::Node>,
    volume: f64,
    want_siren: bool,
    siren: Option<Siren<G::Node>>,
    samples: SampleMap<G::Buffer>,
    music_source: MusicSource,
    music_pcm: Option<Vec<f32>>,
    /// The music's buffer in the current context.
    music_buffer: Option<G::Buffer>,
    want_music: bool,
    music: Option<Music<G::Node>>,
}

impl<G: Graph> SinkCore<G> {
    pub fn new(factory: Factory<G>, loader: Loader<G>, rand: Box<dyn FnMut() -> f64>) -> Self {
        Self {
            factory,
            loader,
            rand,
            ctx: None,
            sfx_bus: None,
            master: None,
            volume: 0.8,
            want_siren: false,
            siren: None,
            samples: Rc::new(RefCell::new(HashMap::new())),
            music_source: Box::new(crate::music::render_menu_theme),
            music_pcm: None,
            music_buffer: None,
            want_music: false,
            music: None,
        }
    }

    /// Replaces what renders the menu music (tests use a short stand-in; rendering the real loop takes a while in a
    /// debug build).
    pub fn set_music_source(&mut self, source: MusicSource) {
        self.music_source = source;
        self.music_pcm = None;
    }

    fn start_music(&mut self) {
        if self.ctx.is_none() || self.master.is_none() {
            return;
        }
        if self.music_buffer.is_none() {
            let pcm = self.music_pcm.get_or_insert_with(|| (self.music_source)());
            let (Some(c), true) = (self.ctx.as_mut(), !pcm.is_empty()) else { return };
            self.music_buffer = Some(c.create_pcm_buffer(pcm, crate::music::SAMPLE_RATE));
        }
        let (Some(c), Some(master), Some(buf)) = (self.ctx.as_mut(), self.master.as_ref(), self.music_buffer.as_ref())
        else {
            return;
        };
        let src = c.create_sample_source(buf);
        c.set_loop(&src, true);
        let gain = c.create_gain();
        let now = c.current_time();
        c.set_value_at(&gain, Param::Gain, 0.0001, now);
        c.linear_ramp(&gain, Param::Gain, MUSIC_LEVEL, now + MUSIC_FADE_IN);
        c.connect(&src, &gain);
        c.connect(&gain, master);
        c.start(&src, 0.0, None);
        self.music = Some(Music { gain, src });
    }

    fn stop_music(&mut self) {
        let (Some(c), Some(m)) = (self.ctx.as_mut(), self.music.take()) else { return };
        let t = c.current_time();
        c.cancel_scheduled(&m.gain, Param::Gain, t);
        let v = c.value(&m.gain, Param::Gain);
        c.set_value_at(&m.gain, Param::Gain, v, t);
        c.linear_ramp(&m.gain, Param::Gain, 0.0001, t + MUSIC_FADE_OUT);
        c.stop(&m.src, t + MUSIC_FADE_OUT + 0.05);
    }

    fn sync_music(&mut self) {
        if self.ctx.is_none() {
            return;
        }
        if self.want_music && self.music.is_none() {
            self.start_music();
        } else if !self.want_music && self.music.is_some() {
            self.stop_music();
        }
    }

    /// The context, once unlocked.
    pub fn context(&self) -> Option<&G> {
        self.ctx.as_ref()
    }

    fn start_siren(&mut self) {
        let (Some(c), Some(bus)) = (self.ctx.as_mut(), self.sfx_bus.as_ref()) else { return };
        let osc = c.create_oscillator(Wave::Sawtooth);
        c.set_value(&osc, Param::Frequency, 650.0);
        let lfo = c.create_oscillator(Wave::Triangle);
        c.set_value(&lfo, Param::Frequency, 0.6);
        let depth = c.create_gain();
        c.set_value(&depth, Param::Gain, 200.0);
        c.connect(&lfo, &depth);
        c.connect_param(&depth, &osc, Param::Frequency);
        let lp = c.create_filter(Filter::Lowpass);
        c.set_value(&lp, Param::Frequency, 1800.0);
        let gain = c.create_gain();
        let now = c.current_time();
        c.set_value_at(&gain, Param::Gain, 0.0001, now);
        c.linear_ramp(&gain, Param::Gain, SIREN_LEVEL, now + 0.2);
        c.connect(&osc, &lp);
        c.connect(&lp, &gain);
        c.connect(&gain, bus);
        // start() with no time: now.
        c.start(&osc, 0.0, None);
        c.start(&lfo, 0.0, None);
        self.siren = Some(Siren { gain, osc, lfo });
    }

    fn stop_siren(&mut self) {
        let (Some(c), Some(s)) = (self.ctx.as_mut(), self.siren.take()) else { return };
        let t = c.current_time();
        c.cancel_scheduled(&s.gain, Param::Gain, t);
        let v = c.value(&s.gain, Param::Gain);
        c.set_value_at(&s.gain, Param::Gain, v, t);
        c.linear_ramp(&s.gain, Param::Gain, 0.0001, t + 0.15);
        c.stop(&s.osc, t + 0.2);
        c.stop(&s.lfo, t + 0.2);
    }

    fn sync_siren(&mut self) {
        if self.ctx.is_none() || self.sfx_bus.is_none() {
            return;
        }
        if self.want_siren && self.siren.is_none() {
            self.start_siren();
        } else if !self.want_siren && self.siren.is_some() {
            self.stop_siren();
        }
    }

    /// Per-voice gain and pan in front of the SFX bus; `None` while locked or for a silent voice.
    fn open_voice(&mut self, gain: f64, pan: f64) -> Option<G::Node> {
        let (Some(c), Some(bus)) = (self.ctx.as_mut(), self.sfx_bus.as_ref()) else { return None };
        if gain <= 0.0 {
            return None;
        }
        let voice = c.create_gain();
        c.set_value(&voice, Param::Gain, gain.clamp(0.0, 1.0));
        let panner = c.create_stereo_panner();
        c.set_value(&panner, Param::Pan, pan.clamp(-1.0, 1.0));
        c.connect(&voice, &panner);
        c.connect(&panner, bus);
        Some(voice)
    }

    fn recipe(&mut self, id: SfxId, voice: &G::Node) {
        let Some(c) = self.ctx.as_mut() else { return };
        let t = c.current_time();
        play_recipe(c, id, voice, t, &mut *self.rand);
    }
}

impl<G: Graph> AudioSink for SinkCore<G> {
    fn unlock(&mut self) {
        if self.ctx.is_none() {
            let Some(mut c) = (self.factory)() else { return };
            let master = c.create_gain();
            c.set_value(&master, Param::Gain, self.volume);
            let comp = c.create_compressor();
            c.set_value(&comp, Param::Threshold, -10.0);
            c.set_value(&comp, Param::Ratio, 6.0);
            let bus = c.create_gain();
            let dest = c.destination();
            c.connect(&bus, &master);
            c.connect(&master, &comp);
            c.connect(&comp, &dest);
            self.ctx = Some(c);
            self.master = Some(master);
            self.sfx_bus = Some(bus);
            self.sync_siren();
            self.sync_music();
            let samples = Rc::clone(&self.samples);
            if let Some(c) = self.ctx.as_mut() {
                (self.loader)(c, samples);
            }
        }
        if let Some(c) = self.ctx.as_mut()
            && c.is_suspended()
        {
            c.resume();
        }
    }

    fn play(&mut self, id: SfxId, gain: f64, pan: f64) {
        if let Some(voice) = self.open_voice(gain, pan) {
            self.recipe(id, &voice);
        }
    }

    fn play_sample(&mut self, id: SampleId, gain: f64, pan: f64, rate: f64, fallback: SfxId) {
        let Some(voice) = self.open_voice(gain, pan) else { return };
        let buf = self.samples.borrow().get(&id).cloned();
        let Some(buf) = buf else {
            self.recipe(fallback, &voice);
            return;
        };
        let Some(c) = self.ctx.as_mut() else { return };
        let src = c.create_sample_source(&buf);
        c.set_value(&src, Param::PlaybackRate, rate);
        c.connect(&src, &voice);
        c.start(&src, 0.0, None);
    }

    fn siren(&mut self, on: bool) {
        self.want_siren = on;
        self.sync_siren();
    }

    fn menu_music(&mut self, on: bool) {
        self.want_music = on;
        self.sync_music();
    }

    fn set_volume(&mut self, v: f64) {
        self.volume = v.clamp(0.0, 1.0);
        let volume = self.volume;
        if let (Some(c), Some(m)) = (self.ctx.as_mut(), self.master.as_ref()) {
            c.set_value(m, Param::Gain, volume);
        }
    }
}
