//! The part of Web Audio the recipes and the sink use, as a trait. The browser implementation drives a real
//! `AudioContext` (`web.rs`); tests drive a recording mock, the way the TypeScript tests mocked the context.

/// Oscillator waveform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wave {
    Sine,
    Square,
    Sawtooth,
    Triangle,
}

/// Biquad filter type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    Lowpass,
    Highpass,
    Bandpass,
}

/// An `AudioParam` of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Param {
    /// GainNode.gain
    Gain,
    /// OscillatorNode.frequency, BiquadFilterNode.frequency
    Frequency,
    /// BiquadFilterNode.Q
    Q,
    /// AudioBufferSourceNode.playbackRate
    PlaybackRate,
    /// StereoPannerNode.pan
    Pan,
    /// DynamicsCompressorNode.threshold
    Threshold,
    /// DynamicsCompressorNode.ratio
    Ratio,
}

/// One audio context. Node handles are cheap clones.
pub trait Graph {
    type Node: Clone;
    /// A decoded sample buffer.
    type Buffer: Clone;

    fn current_time(&self) -> f64;
    fn destination(&mut self) -> Self::Node;
    fn is_suspended(&self) -> bool;
    fn resume(&mut self);

    fn create_gain(&mut self) -> Self::Node;
    fn create_filter(&mut self, kind: Filter) -> Self::Node;
    fn create_oscillator(&mut self, wave: Wave) -> Self::Node;
    fn create_stereo_panner(&mut self) -> Self::Node;
    fn create_compressor(&mut self) -> Self::Node;
    /// A buffer source playing the context's shared 2 s white-noise buffer (created once per context), and that
    /// buffer's duration in seconds.
    fn create_noise_source(&mut self) -> (Self::Node, f64);
    /// A buffer source playing `buffer`.
    fn create_sample_source(&mut self, buffer: &Self::Buffer) -> Self::Node;
    /// A mono buffer holding `pcm` at `sample_rate` (the menu music).
    fn create_pcm_buffer(&mut self, pcm: &[f32], sample_rate: u32) -> Self::Buffer;
    /// `AudioBufferSourceNode.loop = on`.
    fn set_loop(&mut self, node: &Self::Node, on: bool);

    /// `param.value = v`
    fn set_value(&mut self, node: &Self::Node, param: Param, v: f64);
    /// `param.value`
    fn value(&self, node: &Self::Node, param: Param) -> f64;
    fn set_value_at(&mut self, node: &Self::Node, param: Param, v: f64, t: f64);
    fn linear_ramp(&mut self, node: &Self::Node, param: Param, v: f64, t: f64);
    fn exponential_ramp(&mut self, node: &Self::Node, param: Param, v: f64, t: f64);
    fn cancel_scheduled(&mut self, node: &Self::Node, param: Param, t: f64);

    /// `from.connect(to)`
    fn connect(&mut self, from: &Self::Node, to: &Self::Node);
    /// `from.connect(to[param])`: modulation of a parameter.
    fn connect_param(&mut self, from: &Self::Node, to: &Self::Node, param: Param);

    /// `start(when)` or, with an offset, `start(when, offset)`.
    fn start(&mut self, node: &Self::Node, when: f64, offset: Option<f64>);
    fn stop(&mut self, node: &Self::Node, when: f64);
}
