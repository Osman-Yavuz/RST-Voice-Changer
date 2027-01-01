# Plan 1: Ses motoru

**Amaç:** 48 kHz tek kanallı sesi canlı kullanıma uygun biçimde, 10 ms'lik bloklarla değiştiren, dosyayla dinlenip denenebilen bir Rust kütüphanesi.

**Yapı:** Her parça `process(&mut [f32; BLOCK])` ile yerinde çalışır. `Engine` bunları sırayla bağlar: gürültü azaltma, perde ve karakter, efekt, sınırlayıcı. Mikrofon, pencere ve kurulum sonraki planlardadır.

**Araçlar:** Rust 1.97, `nnnoiseless` 0.5.2, yalnızca geliştirmede `hound` 3.5.1.

**Tasarım:** [tasarim.md](../tasarim.md)

## Her görev için geçerli kurallar

- Paket `rst-voice-changer`, kütüphane `rst_voice_changer`, `edition = "2024"`, `rust-version = "1.97"`, `license = "MIT"`, `publish = false`, sürüm `0.1.0`.
- Çalışma zamanındaki tek bağımlılık: `nnnoiseless = { version = "0.5.2", default-features = false }`. `default-features` kapalı olmazsa gereksiz komut satırı paketleri gelir.
- Bu aşamada `unsafe` yok: `lib.rs` başında `#![forbid(unsafe_code)]`. Tek istisna, `tests/ayirma.rs` içindeki sayan bellek ayırıcı.
- `process` bellek ayırmaz, kilitlemez, dosya ya da kayıt yazmaz, panik etmez.
- Sabitler: `SAMPLE_RATE: u32 = 48_000`, `BLOCK: usize = 480`.
- Toplam motor gecikmesi sabittir: 480 (gürültü) + 1920 (perde) = 2400 örnek = 50 ms. Özellik açıp kapatmak bunu değiştirmez.
- `rustfmt.toml`: `use_small_heuristics = "Max"`. Belge ve yorumlar Türkçe, adlar İngilizce.
- Her görev `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` ve `cargo test --locked` geçince kaydedilir. Kayıtlarda yalnızca depo sahibinin adı bulunur.

## Gözden kaçabilecek durumlar

| Durum | Beklenen | Testi |
| --- | --- | --- |
| Mikrofon sessiz | Çıkış da tam sessiz, cızırtı yok | Görev 5, `silence_stays_silent` |
| Aygıttan bozuk değer (NaN, sonsuz) | Çıkış hep sonlu, sonraki sağlam ses düzgün | Görev 5, `broken_samples_do_not_poison_the_engine` |
| Konuşurken ses değiştirmek | Çıtlama yok | Görev 5, `switching_voices_does_not_click` |
| "s", "f" gibi perdesiz sesler | Kaybolmaz ve ıslığa dönmez | Görev 3, `hiss_stays_hiss` |
| Çok kalın ya da çok ince konuşan biri | Ses kesilmez | Görev 3, `voices_outside_the_range_do_not_drop_out` |

---

## Görev 1: İskelet, sınırlayıcı ve otomatik denetimler

**Dosyalar:** `Cargo.toml`, `Cargo.lock`, `rustfmt.toml`, `deny.toml`, `src/lib.rs`, `src/dsp/mod.rs`, `src/dsp/limiter.rs`, `.github/workflows/ci.yml`; değişir: `.github/workflows/codeql.yml`

**Sunduğu:** `dsp::{SAMPLE_RATE, BLOCK}`, `type Block = [f32; BLOCK]`, `Limiter::new()`, `Limiter::process(&mut self, &mut Block)`, `limiter::CEILING: f32 = 0.89`

- [ ] Başarısız testleri yaz (`src/dsp/limiter.rs`):
  - `never_exceeds_the_ceiling`: genliği 0,1'den 8'e sıçrayan sinüste her örnek için `assert!(y.abs() <= CEILING + 1e-6)`
  - `quiet_sound_is_untouched`: genliği 0,5 olan sinüs bit bit aynı çıkar
  - `recovers_after_a_peak`: tek bir 8,0 örneğinden 500 ms sonra kazanç `> 0.99`
- [ ] `cargo test` ile başarısız olduklarını gör.
- [ ] Sınırlayıcıyı yaz. Atak anlıktır: `|x| * g > CEILING` ise `g = CEILING / |x|`. Bırakma süre sabiti 80 ms. Kazanç 1'in üstüne çıkmaz.
- [ ] Testlerin geçtiğini gör.
- [ ] `deny.toml`: EasyPeek'teki dosyanın aynısı, lisans listesi yalnızca `MIT`, `Apache-2.0`, `BSD-3-Clause`, `Unicode-3.0`. Yeni bir lisans gerekirse liste gerekçesiyle genişletilir.
- [ ] `ci.yml`: EasyPeek'teki `test` ve `bagimliliklar` işleri, aynı sabit SHA'larla. `kurulum` işi 4. aşamada gelir.
- [ ] `codeql.yml`: `languages: "actions, rust"`; artık geçersiz olan yorum satırı silinir.
- [ ] Kaydet: `Ses motorunun iskeletini ve sınırlayıcıyı ekle`

## Görev 2: Perde bulucu

**Dosyalar:** `src/dsp/pitch.rs`, `src/dsp/testsig.rs` (`#[cfg(test)]`), `src/dsp/mod.rs`

**Sunduğu:**

```rust
pub struct Estimate { pub period: f32, pub voiced: bool } // period: 48 kHz örneği
impl PitchTracker {
    pub const CENTER_DELAY: usize = 684; // tahminin ortası, en yeni örnekten bu kadar geride
    pub fn new() -> Self;
    pub fn push(&mut self, block: &Block) -> Estimate;
}
// testsig: sonraki görevlerin testleri de kullanır
pub fn voice(f0: f32, formant: f32, secs: f32) -> Vec<f32>; // darbe dizisi + tek rezonans, tepe 0,5
pub fn noise(secs: f32) -> Vec<f32>;                         // sabit tohumlu beyaz gürültü, tepe 0,3
pub fn f0_of(x: &[f32]) -> Option<f32>;                      // özilinti; perde yoksa None
pub fn formant_of(x: &[f32]) -> f32;                         // 300-4000 Hz zarfının tepe frekansı
```

- [ ] Başarısız testleri yaz:
  - `finds_the_pitch`: 75, 110, 220, 330 ve 480 Hz için yarım saniye sonra `voiced` ve hata `< %2`
  - `no_octave_jumps`: 110 Hz'de ilk 100 ms'den sonra hiçbir tahmin 105-115 Hz dışına çıkmaz
  - `noise_and_silence_are_unvoiced`: gürültüde tahminlerin en az %90'ı, sessizlikte hepsi perdesiz
- [ ] Başarısız olduklarını gör.
- [ ] YIN yöntemiyle yaz: alçak geçiren süzgeçten sonra 4 kat seyreltme (12 kHz), pencere 171, aralık 24-171 (500-70 Hz), eşik 0,15, parabolik ara değer. En düşük fark `> 0.35` ya da pencere RMS'i `< 1e-4` ise perdesiz. Perdesizde `period = 240`.
- [ ] Testlerin geçtiğini gör, kaydet: `Perde bulucuyu ekle`

## Görev 3: Perde ve karakter değiştirici

**Dosyalar:** `src/dsp/psola.rs`, `src/dsp/mod.rs`

**Kullandığı:** `PitchTracker`, `testsig`

**Sunduğu:**

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pitch { Shift(f32), Fixed(f32) } // yarım ses, -12..=12 | Hz, 70..=400
impl Psola {
    pub const LATENCY: usize = 1920;
    pub fn new() -> Self;
    pub fn set(&mut self, pitch: Pitch, formant: f32); // formant: yarım ses, -5..=6; aralık dışı kırpılır
    pub fn process(&mut self, block: &mut Block);
}
```

- [ ] Başarısız testleri yaz:
  - `pitch_moves_by_the_requested_amount`: 110 ve 220 Hz ses; -9, -4, +5, +11 yarım ses; ölçülen perde hatası `< %3`
  - `pitch_change_keeps_the_formant`: 120 Hz ses, rezonans 1000 Hz, +7 yarım ses, karakter 0; tepe 850-1150 Hz
  - `formant_moves_alone`: karakter +5; perde hatası `< %3`, tepe 1000'in 1,335 katından en çok %12 sapar
  - `fixed_pitch_is_monotone`: 100'den 200 Hz'e kayan ses, `Fixed(110.0)`; çıkış boyunca perde 107-113 Hz
  - `unchanged_settings_are_transparent`: 0 ve 0 iken çıkış, 1920 örnek gecikmiş girişle `> 0.95` ilintili
  - `hiss_stays_hiss`: gürültü, +11; RMS girişin 0,5-2 katı ve `f0_of` sonucu `None`
  - `voices_outside_the_range_do_not_drop_out`: 55 ve 700 Hz; hiçbir 50 ms'lik dilimin RMS'i genel RMS'in `%25`'inin altına düşmez
- [ ] Başarısız olduklarını gör.
- [ ] TD-PSOLA'yı kendimiz yazarız:

```
giriş halkasına bloğu ekle; tahmini (en_yeni - CENTER_DELAY) zamanına kaydet
çıkış_sonu = giriş_sonu - 1920
sonraki_işaret - 880 < çıkış_sonu olduğu sürece:
    s = sonraki_işaret;  T, perdeli = s zamanındaki tahmin
    a = çözümleme işaretleri (T adımıyla ilerler) içinden s'ye en yakını
    f = 2^(karakter/12);  L = min(T / f, 880)
    n = -L..L için: çıkış[s+n] += hann(n/L) * giriş(a + n*f)   // kübik ara değer
                    ağırlık[s+n] += hann(n/L)
    sonraki_işaret += perdesizse T; Shift ise T / 2^(perde/12); Fixed ise 48000/Hz
hazır 480 örneği ver: çıkış / max(ağırlık, 0.5); verilen yerleri sıfırla
```

  Perdesizden perdeliye geçerken çözümleme işaretleri `s`'ye yeniden oturtulur. 1920 yeterlidir: 880 (tane başı) + 343 (en yakın işaret) + 686 (70 Hz'in periyodu) = 1909.
- [ ] Testlerin geçtiğini gör, kaydet: `Perde ve karakter değiştiriciyi ekle`

## Görev 4: Telsiz ve mağara

**Dosyalar:** `src/dsp/effects.rs`, `src/dsp/mod.rs`

**Sunduğu:** `#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum Effect { None, Radio, Cave }`, `Effects::new()`, `Effects::set(&mut self, Effect)`, `Effects::process(&mut self, &mut Block)`

- [ ] Başarısız testleri yaz:
  - `radio_keeps_only_the_middle`: 1 kHz sinüse göre 100 Hz ve 8 kHz en az 15 dB zayıf
  - `cave_rings_and_dies_out`: tek darbeden 300 ms sonra ses var (`> -60 dB`), 4 sn sonra yok (`< -80 dB`)
  - `none_is_bit_exact`: `None` girişi değiştirmez
  - `effect_changes_fade`: 200 Hz sinüste her geçişte ardışık örnek farkı, geçiş olmayan halin en büyük farkının 2 katını aşmaz
- [ ] Başarısız olduklarını gör.
- [ ] Yaz. Telsiz: 300 Hz yüksek geçiren ve 3 kHz alçak geçiren, ikişer biquad; sonra `tanh(3x) / 3`. Mağara: 4 tarak ve 2 tüm geçiren süzgeçli Schroeder yankısı, sönme 1,8 sn, yankı oranı 0,35. Geçişler bir blokta doğrusal karışır.
- [ ] Testlerin geçtiğini gör, kaydet: `Telsiz ve mağara efektlerini ekle`

## Görev 5: Motor ve hazır sesler

**Dosyalar:** `src/dsp/denoise.rs`, `src/dsp/engine.rs`, `src/presets.rs`, `src/dsp/mod.rs`, `src/lib.rs`, `tests/ayirma.rs`

**Sunduğu:**

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params { pub enabled: bool, pub denoise: bool, pub pitch: Pitch, pub formant: f32, pub effect: Effect }
impl Engine {
    pub const LATENCY: usize = 2400;
    pub fn new() -> Self;
    pub fn set(&mut self, p: Params);
    pub fn process(&mut self, block: &mut Block);
}
pub struct Preset { pub id: &'static str, pub name: &'static str, pub pitch: Pitch, pub formant: f32, pub effect: Effect }
pub const PRESETS: [Preset; 8];
```

Başlangıç değerleri (Görev 6'da kulakla kesinleşir):

| id | Ad | Perde | Karakter | Efekt |
| --- | --- | --- | --- | --- |
| `kendi` | Kendi sesim | `Shift(0.0)` | 0 | None |
| `kalin` | Kalın | `Shift(-4.0)` | -2 | None |
| `ince` | İnce | `Shift(5.0)` | 2.5 | None |
| `dev` | Dev | `Shift(-9.0)` | -5 | None |
| `sincap` | Sincap | `Shift(11.0)` | 6 | None |
| `robot` | Robot | `Fixed(110.0)` | 0 | None |
| `telsiz` | Telsiz | `Shift(0.0)` | 0 | Radio |
| `magara` | Mağara | `Shift(-1.0)` | 0 | Cave |

- [ ] Başarısız testleri yaz:
  - `switched_off_is_your_own_voice`: `enabled: false` iken çıkış, 2400 örnek gecikmiş girişe `1e-6` içinde eşit
  - `latency_never_changes`: gürültü azaltma açık ve kapalıyken ses aynı 2400 örnek gecikmeyle çıkar (ilinti tepesi, ±48)
  - `noise_reduction_reduces_noise`: 1 sn sonra gürültünün RMS'i en az 10 dB düşer; `voice(120, 1000)` en çok 6 dB düşer
  - `silence_stays_silent`: sesten sonra gelen sessizlikte, yankı kuyruğu (5 sn) bitince bütün hazır seslerde her örnek `< 1e-5`
  - `broken_samples_do_not_poison_the_engine`: NaN, ±sonsuz ve 1e30 içeren bloklarda çıkış sonlu ve `<= CEILING + 1e-6`; 1 sn sonra `pitch_moves` ölçümü yeniden tutar
  - `switching_voices_does_not_click`: 10 bloğa bir sıradaki hazır sese geçerken en büyük örnek farkı, hazır seslerin tek başına en büyük farkının 1,5 katını aşmaz
  - `tests/ayirma.rs`, `processing_never_allocates`: `Engine::new()` sonrasında 8 hazır ses, açma-kapama ve gürültü azaltma geçişleriyle 1000 blokta bellek ayırma ve bırakma sayısı 0
- [ ] Başarısız olduklarını gör.
- [ ] Yaz.
  - Girişte sonlu olmayan örnek 0 olur, diğerleri ±1'e kırpılır.
  - Gürültü: `nnnoiseless` ±32768 ölçeğinde çalışır, kendisi 480 örnek geciktirir. Kapalıyken 480 örneklik gecikme hattı kullanılır. İlk kare bellek ayırdığı için `new()` bir boş kare işler, sonra durumu hazırdır.
  - `enabled: false` yolu, 2400 örneklik ayrı gecikme hattıdır. Açma, kapama ve gürültü geçişleri bir blokta doğrusal karışır.
- [ ] Testlerin geçtiğini gör, kaydet: `Ses motorunu ve hazır sesleri ekle`

## Görev 6: Dinleme aracı ve seslerin seçimi

**Dosyalar:** `examples/dinle.rs`, `Cargo.toml` (`[dev-dependencies] hound = "3.5.1"`); değişebilir: `src/presets.rs`

- [ ] Aracı yaz: `cargo run --release --example dinle -- kayit.wav`. Her hazır ses için `dinle-cikti/<id>.wav` yazar. 48 kHz, 16 bit ya da 32 bit float, tek ya da çift kanal kabul eder; başka hızda "Kayıt 48 kHz olmalı" der. En yavaş ve ortalama blok süresini yazdırır. `dinle-cikti/` `.gitignore`'a eklenir, `.wav` kayıtları depoya girmez.
- [ ] Kendi ürettiğimiz deneme sesiyle çalıştır: 8 dosya oluşur, en yavaş blok `< 5 ms` (blok 10 ms'dir).
- [ ] Depo sahibi kendi kaydıyla dinler. Beğenilmeyen seslerin değerleri `PRESETS` içinde değişir, testler yeniden geçer.
- [ ] Kaydet: `Dinleme aracını ekle`

## Bittiğinde

Dosyadan dosyaya çalışan, sekiz sesi kulakla onaylanmış, testleri GitHub'da geçen bir ses motoru olur. Sonraki plan: mikrofondan VB-CABLE'a canlı ses ve gerçek gecikme ölçümü.
