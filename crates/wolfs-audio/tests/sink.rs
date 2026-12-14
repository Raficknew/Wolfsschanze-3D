//! Ports of the sink lifecycle and sample tests of tests/audio/{audioSystem,sfx}.test.ts against the mock graph.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use support::{Kind, MockGraph, Recorder, Shared, rng};
use wolfs_audio::samples::{all_samples, sample_file};
use wolfs_audio::sink::{SampleMap, SinkCore};
use wolfs_game::audio_route::{AudioSink, SampleId, SfxId};

type Fetches = Rc<RefCell<Vec<&'static str>>>;
type Pending = Rc<RefCell<Option<SampleMap<u32>>>>;

/// A sink over the mock. `suspended`: the context starts suspended. `decode`: the context can decode, so unlock
/// "fetches" every sample; the test decides when they are decoded through the returned map handle.
fn sink(suspended: bool, decode: bool) -> (SinkCore<MockGraph>, Shared, Fetches, Pending) {
    let rec: Shared = Rc::new(RefCell::new(Recorder::default()));
    let fetches: Fetches = Rc::new(RefCell::new(Vec::new()));
    let pending: Pending = Rc::new(RefCell::new(None));
    let r = Rc::clone(&rec);
    let f = Rc::clone(&fetches);
    let p = Rc::clone(&pending);
    let core = SinkCore::new(
        Box::new(move || {
            let mut g = MockGraph::new(Rc::clone(&r));
            g.suspended = suspended;
            Some(g)
        }),
        Box::new(move |_g: &mut MockGraph, into| {
            if !decode {
                return;
            }
            for id in all_samples() {
                f.borrow_mut().push(sample_file(id));
            }
            *p.borrow_mut() = Some(into);
        }),
        Box::new(rng(9)),
    );
    (core, rec, fetches, pending)
}

fn decode_all(pending: &Pending) {
    let map = pending.borrow().clone().expect("loader ran");
    for (i, id) in all_samples().into_iter().enumerate() {
        map.borrow_mut().insert(id, i as u32 + 1);
    }
}

#[test]
fn creates_no_context_before_unlock_and_plays_only_after() {
    let (mut s, rec, _, _) = sink(true, false);
    s.play(SfxId::Step, 1.0, 0.0);
    s.siren(true);
    assert_eq!(rec.borrow().contexts, 0);
    assert_eq!(rec.borrow().count(Kind::Osc), 0);
    assert_eq!(rec.borrow().count(Kind::Src), 0);
    s.unlock();
    s.unlock();
    assert_eq!(rec.borrow().contexts, 1);
    assert_eq!(rec.borrow().resumes, 1);
    assert_eq!(rec.borrow().count(Kind::Osc), 2, "the pending siren starts on unlock: osc + lfo");
    s.siren(true);
    s.siren(true);
    assert_eq!(rec.borrow().count(Kind::Osc), 2);
    s.play(SfxId::Step, 1.0, 0.0);
    assert!(rec.borrow().count(Kind::Src) > 0);
}

#[test]
fn a_silent_voice_plays_nothing() {
    let (mut s, rec, _, _) = sink(false, false);
    s.unlock();
    let before = rec.borrow().nodes.len();
    s.play(SfxId::Pistol, 0.0, 0.0);
    assert_eq!(rec.borrow().nodes.len(), before);
}

#[test]
fn fetches_nothing_before_unlock_and_nothing_when_the_context_cannot_decode() {
    let (mut s, rec, fetches, _) = sink(false, false);
    s.play_sample(SampleId::Dying1, 1.0, 0.0, 1.0, SfxId::Death);
    assert_eq!(rec.borrow().count(Kind::Osc), 0);
    assert!(fetches.borrow().is_empty());
    s.unlock();
    assert!(fetches.borrow().is_empty());
}

#[test]
fn falls_back_to_the_synthesized_cry_until_decoded_then_plays_the_recording() {
    let (mut s, rec, fetches, pending) = sink(false, true);
    s.unlock();
    assert_eq!(*fetches.borrow(), vec!["dying-1.mp3", "dying-2.mp3", "dog-dying-1.mp3", "dog-dying-2.mp3"]);
    s.play_sample(SampleId::Dying1, 1.0, 0.0, 1.03, SfxId::Death);
    assert!(rec.borrow().count(Kind::Osc) > 0, "fallback recipe");
    assert!(rec.borrow().nodes.iter().all(|n| n.playback_rate.is_empty()));
    decode_all(&pending);
    let osc = rec.borrow().count(Kind::Osc);
    let src = rec.borrow().count(Kind::Src);
    s.play_sample(SampleId::Dying2, 0.5, -0.2, 1.03, SfxId::Death);
    assert_eq!(rec.borrow().count(Kind::Osc), osc, "no synthesis this time");
    assert_eq!(rec.borrow().count(Kind::Src), src + 1);
    let rates: Vec<f64> = rec.borrow().nodes.iter().flat_map(|n| n.playback_rate.clone()).collect();
    assert_eq!(rates, vec![1.03]);
    let played = rec.borrow().nodes.iter().filter_map(|n| n.sample).collect::<Vec<_>>();
    assert_eq!(played, vec![2], "dying2 is the second buffer");
    s.unlock();
    assert_eq!(fetches.borrow().len(), 4, "a second unlock does not fetch again");
}

#[test]
fn plays_a_dog_sample_once_decoded_and_barks_before() {
    let (mut s, rec, _, pending) = sink(false, true);
    s.unlock();
    s.play_sample(SampleId::DogDying1, 1.0, 0.0, 1.0, SfxId::Bark);
    assert!(rec.borrow().nodes.iter().all(|n| n.playback_rate.is_empty()));
    assert!(rec.borrow().count(Kind::Osc) > 0, "bark recipe");
    decode_all(&pending);
    s.play_sample(SampleId::DogDying2, 1.0, 0.0, 1.01, SfxId::Bark);
    let rates: Vec<f64> = rec.borrow().nodes.iter().flat_map(|n| n.playback_rate.clone()).collect();
    assert_eq!(rates, vec![1.01]);
}

#[test]
fn siren_off_stops_the_loop_and_on_restarts_it() {
    let (mut s, rec, _, _) = sink(false, false);
    s.unlock();
    s.siren(true);
    assert_eq!(rec.borrow().count(Kind::Osc), 2);
    s.siren(false);
    let stopped = rec.borrow().nodes.iter().filter(|n| n.kind == Kind::Osc && !n.stop_at.is_empty()).count();
    assert_eq!(stopped, 2);
    s.siren(true);
    assert_eq!(rec.borrow().count(Kind::Osc), 4);
}

#[test]
fn menu_music_waits_for_unlock_then_loops_one_buffer_fading_in_and_out() {
    let (mut s, rec, _, _) = sink(false, true);
    let renders = Rc::new(RefCell::new(0));
    let r2 = Rc::clone(&renders);
    s.set_music_source(Box::new(move || {
        *r2.borrow_mut() += 1;
        vec![0.1; 64]
    }));
    s.menu_music(true);
    assert_eq!(*renders.borrow(), 0, "no context yet: nothing rendered or played");
    s.unlock();
    let music_src = |rec: &Shared| {
        rec.borrow().nodes.iter().enumerate().filter(|(_, n)| n.kind == Kind::Src && n.looping).map(|(i, _)| i).collect::<Vec<_>>()
    };
    let srcs = music_src(&rec);
    assert_eq!(srcs.len(), 1, "the remembered request starts on unlock");
    assert_eq!(rec.borrow().pcm_buffers, vec![64]);
    let gain = match rec.borrow().nodes[srcs[0]].to[0] {
        support::Target::Node(g) => g,
        _ => panic!("the source feeds a gain"),
    };
    {
        let r = rec.borrow();
        assert_eq!(r.nodes[srcs[0]].start_at.len(), 1);
        assert_eq!(r.nodes[gain].gains.first().copied(), Some(0.0001), "fades in from silence");
        assert_eq!(r.nodes[gain].gains.last().copied(), Some(wolfs_audio::sink::MUSIC_LEVEL));
    }
    // Asking again while it plays changes nothing.
    s.menu_music(true);
    assert_eq!(music_src(&rec).len(), 1);
    s.menu_music(false);
    {
        let r = rec.borrow();
        assert_eq!(r.nodes[srcs[0]].stop_at.len(), 1, "stopped after the fade");
        assert_eq!(r.nodes[gain].gains.last().copied(), Some(0.0001), "faded out");
    }
    // Back on: a new source from the same buffer; the loop is rendered once.
    s.menu_music(true);
    assert_eq!(music_src(&rec).len(), 2);
    assert_eq!(rec.borrow().pcm_buffers.len(), 1);
    assert_eq!(*renders.borrow(), 1);
}

#[test]
fn menu_music_off_before_unlock_never_plays() {
    let (mut s, rec, _, _) = sink(false, true);
    s.set_music_source(Box::new(|| vec![0.1; 8]));
    s.menu_music(true);
    s.menu_music(false);
    s.unlock();
    assert!(rec.borrow().pcm_buffers.is_empty());
    assert!(!rec.borrow().nodes.iter().any(|n| n.looping));
}
