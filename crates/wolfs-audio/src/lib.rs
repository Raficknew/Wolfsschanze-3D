//! STAND-IN for the audio worker's crate, with the API wolfs-web uses; dropped at merge.

use wolfs_game::audio_route::{AudioSink, SampleId, SfxId};

/// Web Audio output; the recorded samples are fetched from `samples_base_url` after `unlock`.
pub struct WebAudioSink;

impl WebAudioSink {
    pub fn new(_samples_base_url: &str) -> Self {
        WebAudioSink
    }
}

impl AudioSink for WebAudioSink {
    fn play(&mut self, _id: SfxId, _gain: f64, _pan: f64) {}
    fn play_sample(&mut self, _id: SampleId, _gain: f64, _pan: f64, _rate: f64, _fallback: SfxId) {}
    fn siren(&mut self, _on: bool) {}
    fn set_volume(&mut self, _v: f64) {}
    fn unlock(&mut self) {}
}
