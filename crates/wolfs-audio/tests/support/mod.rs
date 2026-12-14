//! A recording mock of the audio graph, like the mocked BaseAudioContext of the TypeScript tests.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use wolfs_audio::graph::{Filter, Graph, Param, Wave};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Osc,
    Filter,
    Gain,
    Src,
    Panner,
    Comp,
    Dest,
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Node(usize),
    Param(usize, Param),
}

#[derive(Clone, Debug)]
pub struct Rec {
    pub kind: Kind,
    pub wave: Option<Wave>,
    pub filter: Option<Filter>,
    /// Every value scheduled or set on the frequency param, in order.
    pub freq: Vec<f64>,
    /// Values given by setValueAtTime only.
    pub freq_set_at: Vec<f64>,
    /// Linear and exponential ramps on the frequency param.
    pub freq_ramps: u32,
    pub playback_rate: Vec<f64>,
    pub to: Vec<Target>,
    pub start_at: Vec<f64>,
    pub stop_at: Vec<f64>,
    pub sample: Option<u32>,
    pub looping: bool,
    /// Gain values set or scheduled, in order.
    pub gains: Vec<f64>,
}

impl Rec {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            wave: None,
            filter: None,
            freq: Vec::new(),
            freq_set_at: Vec::new(),
            freq_ramps: 0,
            playback_rate: Vec::new(),
            to: Vec::new(),
            start_at: Vec::new(),
            stop_at: Vec::new(),
            sample: None,
            looping: false,
            gains: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct Recorder {
    pub nodes: Vec<Rec>,
    pub contexts: u32,
    pub resumes: u32,
    pub noise_buffers: u32,
    /// Lengths of the PCM buffers created (the menu music).
    pub pcm_buffers: Vec<usize>,
}

impl Recorder {
    pub fn count(&self, kind: Kind) -> usize {
        self.nodes.iter().filter(|n| n.kind == kind).count()
    }
}

pub type Shared = Rc<RefCell<Recorder>>;

/// A mock context. Node handles are indices into the shared recorder.
pub struct MockGraph {
    pub rec: Shared,
    pub suspended: bool,
    pub time: f64,
}

impl MockGraph {
    pub fn new(rec: Shared) -> Self {
        rec.borrow_mut().contexts += 1;
        Self { rec, suspended: false, time: 0.0 }
    }

    /// A context plus an `out` node to schedule recipes into.
    pub fn with_out() -> (Self, usize) {
        let rec: Shared = Rc::new(RefCell::new(Recorder::default()));
        let mut g = Self::new(rec);
        let out = g.add(Kind::Out);
        (g, out)
    }

    fn add(&mut self, kind: Kind) -> usize {
        let mut r = self.rec.borrow_mut();
        r.nodes.push(Rec::new(kind));
        r.nodes.len() - 1
    }

    fn log_freq(&mut self, n: usize, p: Param, v: f64, set_at: bool, ramp: bool) {
        let mut r = self.rec.borrow_mut();
        let rec = &mut r.nodes[n];
        match p {
            Param::Frequency => {
                rec.freq.push(v);
                if set_at {
                    rec.freq_set_at.push(v);
                }
                if ramp {
                    rec.freq_ramps += 1;
                }
            }
            Param::PlaybackRate => rec.playback_rate.push(v),
            Param::Gain => rec.gains.push(v),
            _ => {}
        }
    }
}

impl Graph for MockGraph {
    type Node = usize;
    type Buffer = u32;

    fn current_time(&self) -> f64 {
        self.time
    }
    fn destination(&mut self) -> usize {
        self.add(Kind::Dest)
    }
    fn is_suspended(&self) -> bool {
        self.suspended
    }
    fn resume(&mut self) {
        self.rec.borrow_mut().resumes += 1;
        self.suspended = false;
    }
    fn create_gain(&mut self) -> usize {
        self.add(Kind::Gain)
    }
    fn create_filter(&mut self, kind: Filter) -> usize {
        let n = self.add(Kind::Filter);
        self.rec.borrow_mut().nodes[n].filter = Some(kind);
        n
    }
    fn create_oscillator(&mut self, wave: Wave) -> usize {
        let n = self.add(Kind::Osc);
        self.rec.borrow_mut().nodes[n].wave = Some(wave);
        n
    }
    fn create_stereo_panner(&mut self) -> usize {
        self.add(Kind::Panner)
    }
    fn create_compressor(&mut self) -> usize {
        self.add(Kind::Comp)
    }
    fn create_noise_source(&mut self) -> (usize, f64) {
        (self.add(Kind::Src), 2.0)
    }
    fn create_sample_source(&mut self, buffer: &u32) -> usize {
        let n = self.add(Kind::Src);
        self.rec.borrow_mut().nodes[n].sample = Some(*buffer);
        n
    }
    fn create_pcm_buffer(&mut self, pcm: &[f32], _sample_rate: u32) -> u32 {
        let mut r = self.rec.borrow_mut();
        r.pcm_buffers.push(pcm.len());
        1000 + r.pcm_buffers.len() as u32
    }
    fn set_loop(&mut self, node: &usize, on: bool) {
        self.rec.borrow_mut().nodes[*node].looping = on;
    }
    fn set_value(&mut self, node: &usize, param: Param, v: f64) {
        self.log_freq(*node, param, v, false, false);
    }
    fn value(&self, _node: &usize, _param: Param) -> f64 {
        0.0
    }
    fn set_value_at(&mut self, node: &usize, param: Param, v: f64, _t: f64) {
        self.log_freq(*node, param, v, true, false);
    }
    fn linear_ramp(&mut self, node: &usize, param: Param, v: f64, _t: f64) {
        self.log_freq(*node, param, v, false, true);
    }
    fn exponential_ramp(&mut self, node: &usize, param: Param, v: f64, _t: f64) {
        self.log_freq(*node, param, v, false, true);
    }
    fn cancel_scheduled(&mut self, _node: &usize, _param: Param, _t: f64) {}
    fn connect(&mut self, from: &usize, to: &usize) {
        self.rec.borrow_mut().nodes[*from].to.push(Target::Node(*to));
    }
    fn connect_param(&mut self, from: &usize, to: &usize, param: Param) {
        self.rec.borrow_mut().nodes[*from].to.push(Target::Param(*to, param));
    }
    fn start(&mut self, node: &usize, when: f64, _offset: Option<f64>) {
        self.rec.borrow_mut().nodes[*node].start_at.push(when);
    }
    fn stop(&mut self, node: &usize, when: f64) {
        self.rec.borrow_mut().nodes[*node].stop_at.push(when);
    }
}

/// A small deterministic stand-in for Math.random.
pub fn rng(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1u64 << 53) as f64
    }
}
