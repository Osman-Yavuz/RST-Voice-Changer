//! Ses iş parçacığında bellek ayrılmaz: ayırma bazen bekletir, bekleyen ses kesilir.

use rst_voice_changer::audio::bridge::{bridge, speaker_bridge};
use rst_voice_changer::audio::shared::{Shared, SpeakerShared};
use rst_voice_changer::dsp::BLOCK;
use rst_voice_changer::dsp::engine::{Engine, Params};
use rst_voice_changer::dsp::{microphone, speaker};
use rst_voice_changer::presets::PRESETS;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

thread_local!(static COUNT: Cell<usize> = const { Cell::new(0) });

struct Counting;

// Güvenlik: bütün istekler olduğu gibi System'e geçer; yalnızca sayılır.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        COUNT.set(COUNT.get() + 1);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        COUNT.set(COUNT.get() + 1);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Bütün ayarları dolaşarak 1000 blok işler; ayırma ve bırakma sayısını verir.
fn process(engine: &mut Engine, from: usize, to: usize) -> usize {
    let before = COUNT.get();
    for i in from..to {
        let preset = &PRESETS[i / 10 % PRESETS.len()];
        let mut p = Params::from_preset(preset, i / 30 % 2 == 0);
        p.enabled = i / 90 % 4 != 3;
        if i / 50 % 3 == 2 {
            engine.set_microphone(&microphone::START);
        } else {
            let ready = &microphone::READY[i / 50 % microphone::READY.len()];
            let mut t = ready.over(&microphone::START);
            t.knobs[microphone::HUM] = 50;
            engine.set_microphone(&t);
        }
        engine.set(p);
        let mut block = std::array::from_fn(|k| {
            0.3 * ((i * BLOCK + k) as f32 * std::f32::consts::TAU / 400.0).sin()
        });
        engine.process(&mut block);
    }
    COUNT.get() - before
}

#[test]
fn processing_never_allocates() {
    let mut e = Engine::new();
    assert!(COUNT.get() > 0, "sayaç çalışmıyor");
    assert_eq!(process(&mut e, 0, 1000), 0);
}

/// `Engine::new` belgesindeki uyarının nedeni: gürültü kütüphanesinin hazırlığı iş
/// parçacığına özeldir. Motor taşınırsa yalnızca ilk blok bellek ayırır.
#[test]
fn a_moved_engine_allocates_only_in_its_first_block() {
    let mut e = Engine::new();
    std::thread::spawn(move || {
        process(&mut e, 0, 1);
        assert_eq!(process(&mut e, 1, 1000), 0);
    })
    .join()
    .unwrap();
}

/// Mikrofon ve çıkış uçları ilk çağrıdan sonra hiç bellek ayırmaz; ses kopup döndüğünde de.
#[test]
fn the_bridge_never_allocates() {
    let p = Params::from_preset(&PRESETS[1], true);
    let shared = Arc::new(Shared::new(p));
    let (mut capture, mut playback, mut monitor) = bridge(192_000, shared.clone()).unwrap();
    let mut out = [0.0; BLOCK * 2];
    let mut turn = |i: u64| {
        shared.set(Params::from_preset(&PRESETS[i as usize / 10 % 8], i / 30 % 2 != 1));
        if i % 200 < 180 {
            capture.push((0..1920).map(|k| (k as f32 * 0.01).sin() * 0.3), i * 10_000_000);
        }
        playback.pull(&mut out, 2, i * 10_000_000 + 20_000_000);
        if i % 300 < 250 {
            monitor.pull(&mut out, 2);
        }
    };
    turn(0);
    let before = COUNT.get();
    (1..1001).for_each(&mut turn);
    assert_eq!(COUNT.get() - before, 0);
    assert!(shared.meters().dropouts > 0);
}

/// Hoparlör yolu da bellek ayırmaz; ortam, ton ve özel efektler değişirken de.
#[test]
fn the_speaker_way_never_allocates() {
    let shared = Arc::new(SpeakerShared::new(&speaker::START));
    let (mut tap, mut front) = speaker_bridge(44_100, shared.clone()).unwrap();
    let mut out = [0.0; BLOCK * 2];
    let mut turn = |i: u64| {
        let n = i as usize / 10;
        let mut t = speaker::READY[n % speaker::READY.len()].over(&speaker::START);
        t.knobs[speaker::PLACE] = (n % (speaker::PLACES.len() + 1)) as i16;
        t.knobs[speaker::SPECIAL] = (n % (speaker::SPECIALS.len() + 1)) as i16;
        t.knobs[speaker::KEY] = (n % 13) as i16 - 6;
        t.knobs[speaker::VOCALS] = (n % 2 * 100) as i16;
        shared.set(&t);
        if i % 200 < 180 {
            let sound = (0..441).map(|k| (k as f32 * 0.05).sin() * 0.3);
            tap.push(sound.map(|x| [x, -x]), i * 10_000_000);
        }
        front.pull(&mut out, 2, i * 10_000_000 + 20_000_000);
    };
    turn(0);
    let before = COUNT.get();
    (1..1001).for_each(&mut turn);
    assert_eq!(COUNT.get() - before, 0);
}
