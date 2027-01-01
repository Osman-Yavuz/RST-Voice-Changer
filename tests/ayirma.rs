//! Ses iş parçacığında bellek ayrılmaz: ayırma bazen bekletir, bekleyen ses kesilir.

use rst_voice_changer::dsp::BLOCK;
use rst_voice_changer::dsp::engine::{Engine, Params};
use rst_voice_changer::presets::PRESETS;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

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
