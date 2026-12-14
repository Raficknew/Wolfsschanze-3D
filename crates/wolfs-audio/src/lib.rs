//! Wolfsschanze sound (port of `src/audio`): synthesized effects, the recorded enemy death cries, and the Web Audio
//! sink. The recipes and the sink logic are written against the [`graph::Graph`] trait, so they run against a mock in
//! native tests; [`WebAudioSink`] drives a real `AudioContext` in the browser.
//!
//! The four recordings in `assets/` must be served unchanged under the URL given to [`WebAudioSink::new`].

pub mod graph;
pub mod music;
pub mod samples;
pub mod sfx;
pub mod sink;
pub mod synth;
pub mod web;

pub use web::WebAudioSink;
