//! The audio graph on a real Web Audio `AudioContext`, and `WebAudioSink`, the sink the browser build uses.
//! Nothing here touches `window` or `AudioContext` until `unlock()`.

use std::rc::Rc;

use js_sys::{ArrayBuffer, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextState, AudioDestinationNode, AudioNode, AudioParam,
    AudioScheduledSourceNode, BiquadFilterNode, BiquadFilterType, DynamicsCompressorNode, GainNode, OscillatorNode,
    OscillatorType, Response, StereoPannerNode,
};
use wolfs_game::audio_route::{AudioSink, SampleId, SfxId};

use crate::graph::{Filter, Graph, Param, Wave};
use crate::samples::{TrimOpts, all_samples, dying_sample_peak, sample_file, trim_and_normalize};
use crate::sink::{SampleMap, SinkCore};

/// A node of a Web Audio graph, by type, so its parameters can be reached.
#[derive(Clone)]
pub enum WebNode {
    Gain(GainNode),
    Filter(BiquadFilterNode),
    Osc(OscillatorNode),
    Source(AudioBufferSourceNode),
    Panner(StereoPannerNode),
    Compressor(DynamicsCompressorNode),
    Destination(AudioDestinationNode),
}

impl WebNode {
    fn node(&self) -> &AudioNode {
        match self {
            WebNode::Gain(n) => n,
            WebNode::Filter(n) => n,
            WebNode::Osc(n) => n,
            WebNode::Source(n) => n,
            WebNode::Panner(n) => n,
            WebNode::Compressor(n) => n,
            WebNode::Destination(n) => n,
        }
    }

    fn param(&self, p: Param) -> Option<AudioParam> {
        Some(match (self, p) {
            (WebNode::Gain(n), Param::Gain) => n.gain(),
            (WebNode::Filter(n), Param::Frequency) => n.frequency(),
            (WebNode::Filter(n), Param::Q) => n.q(),
            (WebNode::Osc(n), Param::Frequency) => n.frequency(),
            (WebNode::Source(n), Param::PlaybackRate) => n.playback_rate(),
            (WebNode::Panner(n), Param::Pan) => n.pan(),
            (WebNode::Compressor(n), Param::Threshold) => n.threshold(),
            (WebNode::Compressor(n), Param::Ratio) => n.ratio(),
            _ => return None,
        })
    }
}

/// One `AudioContext` and its shared noise buffer.
pub struct WebGraph {
    ctx: AudioContext,
    noise: Option<AudioBuffer>,
}

impl WebGraph {
    pub fn context(&self) -> &AudioContext {
        &self.ctx
    }

    /// One shared 2 s white-noise buffer per context.
    fn noise_buffer(&mut self) -> AudioBuffer {
        if let Some(b) = &self.noise {
            return b.clone();
        }
        let rate = self.ctx.sample_rate();
        let len = (f64::from(rate) * 2.0).floor() as u32;
        let buf = self.ctx.create_buffer(1, len, rate).expect("createBuffer");
        let data: Vec<f32> = (0..len).map(|_| (js_sys::Math::random() * 2.0 - 1.0) as f32).collect();
        let _ = buf.copy_to_channel(&data, 0);
        self.noise = Some(buf.clone());
        buf
    }
}

fn osc_type(w: Wave) -> OscillatorType {
    match w {
        Wave::Sine => OscillatorType::Sine,
        Wave::Square => OscillatorType::Square,
        Wave::Sawtooth => OscillatorType::Sawtooth,
        Wave::Triangle => OscillatorType::Triangle,
    }
}

fn filter_type(f: Filter) -> BiquadFilterType {
    match f {
        Filter::Lowpass => BiquadFilterType::Lowpass,
        Filter::Highpass => BiquadFilterType::Highpass,
        Filter::Bandpass => BiquadFilterType::Bandpass,
    }
}

impl Graph for WebGraph {
    type Node = WebNode;
    type Buffer = AudioBuffer;

    fn current_time(&self) -> f64 {
        self.ctx.current_time()
    }

    fn destination(&mut self) -> WebNode {
        WebNode::Destination(self.ctx.destination())
    }

    fn is_suspended(&self) -> bool {
        self.ctx.state() == AudioContextState::Suspended
    }

    fn resume(&mut self) {
        // A rejected resume is ignored, as in the TypeScript (`.catch(() => undefined)`).
        if let Ok(p) = self.ctx.resume() {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = JsFuture::from(p).await;
            });
        }
    }

    fn create_gain(&mut self) -> WebNode {
        WebNode::Gain(self.ctx.create_gain().expect("createGain"))
    }

    fn create_filter(&mut self, kind: Filter) -> WebNode {
        let f = self.ctx.create_biquad_filter().expect("createBiquadFilter");
        f.set_type(filter_type(kind));
        WebNode::Filter(f)
    }

    fn create_oscillator(&mut self, wave: Wave) -> WebNode {
        let o = self.ctx.create_oscillator().expect("createOscillator");
        o.set_type(osc_type(wave));
        WebNode::Osc(o)
    }

    fn create_stereo_panner(&mut self) -> WebNode {
        WebNode::Panner(self.ctx.create_stereo_panner().expect("createStereoPanner"))
    }

    fn create_compressor(&mut self) -> WebNode {
        WebNode::Compressor(self.ctx.create_dynamics_compressor().expect("createDynamicsCompressor"))
    }

    fn create_noise_source(&mut self) -> (WebNode, f64) {
        let buf = self.noise_buffer();
        let src = self.ctx.create_buffer_source().expect("createBufferSource");
        src.set_buffer(Some(&buf));
        (WebNode::Source(src), buf.duration())
    }

    fn create_sample_source(&mut self, buffer: &AudioBuffer) -> WebNode {
        let src = self.ctx.create_buffer_source().expect("createBufferSource");
        src.set_buffer(Some(buffer));
        WebNode::Source(src)
    }

    fn create_pcm_buffer(&mut self, pcm: &[f32], sample_rate: u32) -> AudioBuffer {
        let len = pcm.len().max(1) as u32;
        let buf = self.ctx.create_buffer(1, len, sample_rate as f32).expect("createBuffer");
        let _ = buf.copy_to_channel(pcm, 0);
        buf
    }

    fn set_loop(&mut self, node: &WebNode, on: bool) {
        if let WebNode::Source(src) = node {
            src.set_loop(on);
        }
    }

    fn set_value(&mut self, node: &WebNode, param: Param, v: f64) {
        if let Some(p) = node.param(param) {
            p.set_value(v as f32);
        }
    }

    fn value(&self, node: &WebNode, param: Param) -> f64 {
        node.param(param).map_or(0.0, |p| f64::from(p.value()))
    }

    fn set_value_at(&mut self, node: &WebNode, param: Param, v: f64, t: f64) {
        if let Some(p) = node.param(param) {
            let _ = p.set_value_at_time(v as f32, t);
        }
    }

    fn linear_ramp(&mut self, node: &WebNode, param: Param, v: f64, t: f64) {
        if let Some(p) = node.param(param) {
            let _ = p.linear_ramp_to_value_at_time(v as f32, t);
        }
    }

    fn exponential_ramp(&mut self, node: &WebNode, param: Param, v: f64, t: f64) {
        if let Some(p) = node.param(param) {
            let _ = p.exponential_ramp_to_value_at_time(v as f32, t);
        }
    }

    fn cancel_scheduled(&mut self, node: &WebNode, param: Param, t: f64) {
        if let Some(p) = node.param(param) {
            let _ = p.cancel_scheduled_values(t);
        }
    }

    fn connect(&mut self, from: &WebNode, to: &WebNode) {
        let _ = from.node().connect_with_audio_node(to.node());
    }

    fn connect_param(&mut self, from: &WebNode, to: &WebNode, param: Param) {
        if let Some(p) = to.param(param) {
            let _ = from.node().connect_with_audio_param(&p);
        }
    }

    fn start(&mut self, node: &WebNode, when: f64, offset: Option<f64>) {
        match (node, offset) {
            (WebNode::Source(s), Some(off)) => {
                let _ = s.start_with_when_and_grain_offset(when, off);
            }
            (WebNode::Source(s), None) => {
                let _ = AsRef::<AudioScheduledSourceNode>::as_ref(s).start_with_when(when);
            }
            (WebNode::Osc(o), _) => {
                let _ = AsRef::<AudioScheduledSourceNode>::as_ref(o).start_with_when(when);
            }
            _ => {}
        }
    }

    fn stop(&mut self, node: &WebNode, when: f64) {
        let s: Option<&AudioScheduledSourceNode> = match node {
            WebNode::Source(s) => Some(s.as_ref()),
            WebNode::Osc(o) => Some(o.as_ref()),
            _ => None,
        };
        if let Some(s) = s {
            let _ = s.stop_with_when(when);
        }
    }
}

fn global_has(name: &str) -> bool {
    Reflect::get(&js_sys::global(), &JsValue::from_str(name)).is_ok_and(|v| !v.is_undefined())
}

/// `new AudioContext()`, or `None` without Web Audio or when construction throws.
fn create_context() -> Option<WebGraph> {
    if !global_has("AudioContext") {
        return None;
    }
    AudioContext::new().ok().map(|ctx| WebGraph { ctx, noise: None })
}

async fn load_one(ctx: AudioContext, url: String) -> Result<AudioBuffer, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let res: Response = JsFuture::from(window.fetch_with_str(&url)).await?.dyn_into()?;
    if !res.ok() {
        return Err(JsValue::from_str(&format!("sample {url}: HTTP {}", res.status())));
    }
    let bytes: ArrayBuffer = JsFuture::from(res.array_buffer()?).await?.dyn_into()?;
    let decoded: AudioBuffer = JsFuture::from(ctx.decode_audio_data(&bytes)?).await?.dyn_into()?;
    let data = decoded.get_channel_data(0)?;
    let rate = decoded.sample_rate();
    let opts = TrimOpts { peak: dying_sample_peak(), ..TrimOpts::default() };
    let mono = trim_and_normalize(&data, f64::from(rate), opts);
    let buf = ctx.create_buffer(1, mono.len() as u32, rate)?;
    buf.copy_to_channel(&mono, 0)?;
    Ok(buf)
}

/// Fetches and decodes every sample into `into` (trimmed and normalised in memory; the files are not modified). A
/// sample that fails to load is left out, and the sink plays the synthesized fallback instead.
fn load_samples(base_url: &str, g: &mut WebGraph, into: SampleMap<AudioBuffer>) {
    if !global_has("fetch") || !Reflect::has(g.context(), &JsValue::from_str("decodeAudioData")).unwrap_or(false) {
        return;
    }
    for id in all_samples() {
        let url = format!("{base_url}{}", sample_file(id));
        let ctx = g.context().clone();
        let into = Rc::clone(&into);
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(buf) = load_one(ctx, url).await {
                into.borrow_mut().insert(id, buf);
            }
        });
    }
}

/// The Web Audio sink. No `AudioContext` exists until `unlock()`, which must run in a user gesture.
pub struct WebAudioSink {
    core: SinkCore<WebGraph>,
}

impl WebAudioSink {
    /// No AudioContext yet; `samples_base_url` is where the four mp3 files are served (e.g. "assets/audio/").
    pub fn new(samples_base_url: &str) -> Self {
        let base = samples_base_url.to_owned();
        let core = SinkCore::new(
            Box::new(create_context),
            Box::new(move |g: &mut WebGraph, into| load_samples(&base, g, into)),
            Box::new(js_sys::Math::random),
        );
        Self { core }
    }
}

impl AudioSink for WebAudioSink {
    fn play(&mut self, id: SfxId, gain: f64, pan: f64) {
        self.core.play(id, gain, pan);
    }

    fn play_sample(&mut self, id: SampleId, gain: f64, pan: f64, rate: f64, fallback: SfxId) {
        self.core.play_sample(id, gain, pan, rate, fallback);
    }

    fn siren(&mut self, on: bool) {
        self.core.siren(on);
    }

    fn menu_music(&mut self, on: bool) {
        self.core.menu_music(on);
    }

    fn set_volume(&mut self, v: f64) {
        self.core.set_volume(v);
    }

    fn unlock(&mut self) {
        self.core.unlock();
    }
}
