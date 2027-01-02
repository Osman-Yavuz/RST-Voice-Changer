//! Perdeyi ve ses karakterini birbirinden bağımsız değiştirir (TD-PSOLA).
//!
//! Ses, perdenin periyoduna göre tanelere bölünür. Taneleri sıklaştırmak perdeyi
//! yükseltir; her tanenin kendisini sıkıştırmak ağız boşluğunu küçültür.

use super::parts::Noise;
use super::tracker::{Estimate, PitchTracker, UNVOICED};
use super::{BLOCK, Block, SAMPLE_RATE};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pitch {
    /// Yarım ses cinsinden, -12..=12.
    Shift(f32),
    /// Konuşmadan bağımsız sabit perde, 70..=400 Hz.
    Fixed(f32),
    /// Konuşanın olağan perdesi buraya taşınır, 70..=400 Hz. İniş çıkışlar kalır.
    /// Karakter de ona göre ayarlanır: sesi zaten ince olanınki az değişir.
    Around(f32),
}

/// Ses tellerinin davranışı.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    /// Konuşmadaki iniş çıkışların katı; 1 olduğu gibi.
    pub life: f32,
    /// Perdenin titremesi, yarım ses.
    pub shake: f32,
    /// Titremenin hızı, Hz.
    pub speed: f32,
    /// Hırıltı, 0..1: ses telleri her ikinci turda zayıf kapanır.
    pub rough: f32,
    /// Turların boyundaki düzensizlik, 0..1.
    pub jitter: f32,
}

impl Default for Manner {
    fn default() -> Self {
        Manner { life: 1.0, shake: 0.0, speed: 5.0, rough: 0.0, jitter: 0.0 }
    }
}

/// Halkaların boyu. Motorun baktığı en eski ve en yeni yer arasından çok uzundur.
const RING: usize = 8192;
/// Bir tanenin çıkıştaki en büyük yarı boyu.
const MAX_HALF: f64 = 880.0;
/// Perde tahminlerinin kaç blok geriye saklandığı.
const HISTORY: usize = 8;
/// Konuşanın perdesi bilinene kadar varsayılan (log2 Hz) ve kaç blokluk ölçüme denk olduğu.
const USUAL: (f64, f64) = (7.1, 12.0);
/// Olağan perde en çok bu kadar bloğun ortalamasıdır; sonra yavaşça günceli izler.
const MEMORY: f64 = 1000.0;
/// Enerjinin ortalandığı pencerenin yarısı, örnek.
const NEAR: usize = 24;

/// Zamanlar, `start` ile başlayan örnek sayacıdır; giriş ve çıkış aynı sayacı kullanır.
pub(crate) struct Psola {
    tracker: PitchTracker,
    /// En yenisi sonda.
    estimates: [Estimate; HISTORY],
    input: Box<[f32]>,
    output: Box<[f32]>,
    weight: Box<[f32]>,
    /// Ses tellerinden geçen havanın fısıltısı; ağzın biçimini taşır, perdesi yoktur.
    air: Box<[f32]>,
    /// Girişin her yerdeki enerjisi; ses tellerinin kapandığı anda en yüksektir.
    power: Box<[f32]>,
    near: f64,
    /// Girişte yazılacak sıradaki yer.
    end: usize,
    /// Çıkışta sıradaki tanenin ortası.
    next: f64,
    /// Girişte en son tanenin kesildiği yer.
    mark: f64,
    /// O tanenin periyodu.
    period: f64,
    /// Önceki tane perdeli miydi?
    voiced: bool,
    /// Konuşanın olağan perdesi (log2 Hz) ve kaç blokta ölçüldüğü.
    usual: (f64, f64),
    /// Titremenin yeri, 0..1.
    turn: f64,
    odd: bool,
    dice: Noise,
    pitch: Pitch,
    /// Yarım ses.
    formant: f64,
    manner: Manner,
}

impl Psola {
    /// 100 Hz ve üstündeki seste bir tanenin iki yarısına yeter. Daha kalın seste tane, girişin
    /// bir önceki turundan alınır. Dört konuşmacıda 40 ms'lik beklemeyle aynı sonucu verdi.
    pub const LATENCY: usize = 960;

    pub fn new() -> Self {
        let ring = || vec![0.0; RING].into_boxed_slice();
        let start = (RING - Self::LATENCY) as f64 + MAX_HALF;
        Psola {
            tracker: PitchTracker::new(),
            estimates: [Estimate { period: UNVOICED, voiced: false }; HISTORY],
            input: ring(),
            output: ring(),
            weight: ring(),
            air: ring(),
            power: ring(),
            near: 0.0,
            end: RING,
            next: start,
            mark: start,
            period: UNVOICED as f64,
            voiced: false,
            usual: USUAL,
            turn: 0.0,
            odd: false,
            dice: Noise::new(),
            pitch: Pitch::Shift(0.0),
            formant: 0.0,
            manner: Manner::default(),
        }
    }

    /// `formant` yarım ses cinsindendir, -5..=6. Aralık dışındaki değerler kırpılır.
    pub fn set(&mut self, pitch: Pitch, formant: f32, manner: Manner) {
        // Sayı olmayan bir değer tane aralığını bozup döngüyü kilitleyebilirdi.
        let safe = |v: f32, low, high| if v.is_finite() { v.clamp(low, high) } else { 0.0 };
        let hz = |v: f32| safe(v, 70.0, 400.0).max(70.0);
        self.pitch = match pitch {
            Pitch::Shift(st) => Pitch::Shift(safe(st, -12.0, 12.0)),
            Pitch::Fixed(v) => Pitch::Fixed(hz(v)),
            Pitch::Around(v) => Pitch::Around(hz(v)),
        };
        self.formant = safe(formant, -5.0, 6.0) as f64;
        self.manner = Manner {
            life: safe(manner.life, 0.0, 2.0),
            shake: safe(manner.shake, 0.0, 2.0),
            speed: safe(manner.speed, 0.0, 12.0),
            rough: safe(manner.rough, 0.0, 1.0),
            jitter: safe(manner.jitter, 0.0, 1.0),
        };
    }

    /// Sesi `block` içinde değiştirir, aynı anın fısıltısını `air` içine yazar.
    pub fn process(&mut self, block: &mut Block, air: &mut Block) {
        for (i, x) in block.iter().enumerate() {
            let at = self.end + i;
            self.input[at % RING] = *x;
            let old = self.input[(at - 2 * NEAR) % RING];
            self.near = (self.near + (x * x - old * old) as f64).max(0.0);
            self.power[(at - NEAR) % RING] = self.near as f32;
        }
        self.end += BLOCK;
        self.estimates.rotate_left(1);
        let now = self.tracker.push(block);
        self.estimates[HISTORY - 1] = now;
        if now.voiced {
            self.learn(SAMPLE_RATE as f64 / now.period as f64);
        }

        let ready = self.end - Self::LATENCY;
        // Tane, başlangıcı verilecek bloğa girince yerleşir: kısa periyotlu ses, perdesi daha iyi
        // bilinene kadar bekler; uzun periyotlu sese gereken pay ise erkenden ayrılmaz.
        while self.next - self.half(self.estimate_at(self.next)) < ready as f64 {
            self.place_grain((ready - BLOCK) as f64);
        }
        for (i, (y, air)) in block.iter_mut().zip(air).enumerate() {
            let at = (ready - BLOCK + i) % RING;
            let weight = self.weight[at].max(0.5);
            (*y, *air) = (self.output[at] / weight, self.air[at] / weight);
            (self.output[at], self.air[at], self.weight[at]) = (0.0, 0.0, 0.0);
        }
    }

    fn learn(&mut self, hz: f64) {
        let (mean, count) = self.usual;
        // Tek bir yanlış ölçüm ortalamayı bir oktavdan çok çekemez.
        let off = (hz.log2() - mean).clamp(-1.0, 1.0);
        self.usual = (mean + off / (count + 1.0), (count + 1.0).min(MEMORY));
    }

    /// Perdenin ve karakterin değişimi, yarım ses.
    fn shift(&self) -> (f64, f64) {
        match self.pitch {
            Pitch::Shift(st) => (st as f64, self.formant),
            Pitch::Fixed(_) => (0.0, self.formant),
            Pitch::Around(hz) => {
                // Kişiden kişiye ağız boşluğu, perdenin dörtte biri kadar değişir. Karakter 115 Hz
                // ile konuşana göredir; sesi hedefe yakın olanın payı düşülür.
                let steps = |from: f64| 12.0 * ((hz as f64).log2() - from);
                let (mine, full) = (steps(self.usual.0), steps(115f64.log2()));
                let missing = ((full - mine) * 0.26).clamp(-0.5, full.max(0.0) * 0.26);
                (mine.clamp(-12.0, 20.0), self.formant - missing)
            }
        }
    }

    /// Ağız boşluğunun katı. "s", "ş" gibi sesler ağzın önünde oluşur; boğazla birlikte o kadar
    /// değişmez.
    fn mouth(&self, voiced: bool) -> f64 {
        let formant = self.shift().1;
        (if voiced { formant } else { formant / 2.0 } / 12.0).exp2()
    }

    /// Tanenin yarı boyu.
    fn half(&self, e: Estimate) -> f64 {
        (e.period as f64 / self.mouth(e.voiced)).min(MAX_HALF)
    }

    /// `sent` öncesi çoktan verildi, oraya yazılmaz.
    fn place_grain(&mut self, sent: f64) {
        let center = self.next;
        let estimate = self.estimate_at(center);
        let Estimate { period, voiced } = estimate;
        let period = period as f64;
        let (pitch, formant) = self.shift();
        let plain = pitch == 0.0 && formant == 0.0 && self.manner == Manner::default();
        if voiced {
            // Kesme yerleri periyot periyot ilerler: taneler dalganın hep aynı yerinden başlar.
            // Adım önceki tanenin periyodudur; ayar değişmemişse `mark` ile `center` çakışır.
            self.mark += ((center - self.mark) / self.period).round() * self.period;
            if !plain || matches!(self.pitch, Pitch::Fixed(_)) {
                self.align(period);
            }
        } else {
            self.mark = center;
        }
        (self.period, self.voiced) = (period, voiced);

        let formant = self.mouth(voiced);
        let half = self.half(estimate);
        // Ses kalınlaşınca tane, verilmiş bloğa taşabilir; o zaman sol yanı daralır.
        let left = half.min(center - sent).max(1.0);
        // Girişin henüz gelmemiş yerinden okunmaz; gerekirse bir önceki turdan alınır.
        let limit = self.end as f64 - half * formant - 3.0;
        while self.mark > limit {
            self.mark -= period;
        }
        let mut gain = 1.0;
        let mut drift = 0.0;
        if voiced {
            self.odd = !self.odd;
            let luck = self.dice.next() * 0.5 + 0.5;
            if self.odd {
                gain -= self.manner.rough * (0.55 + 0.4 * luck);
            }
            drift = self.dice.next() as f64 * period * 0.5;
        }
        let flip = if !voiced {
            0.0
        } else if self.dice.next() < 0.0 {
            -1.0
        } else {
            1.0
        };
        let breath = (self.mark + drift).min(limit);
        let first = (center - left).ceil() as usize;
        let last = (center + half).floor() as usize;
        for at in first..=last {
            let d = at as f64 - center;
            let window = (0.5 + 0.5 * (PI * d / if d < 0.0 { left } else { half }).cos()) as f32;
            self.output[at % RING] += gain * window * self.read(self.mark + d * formant);
            self.weight[at % RING] += window;
            if voiced {
                self.air[at % RING] += flip * window * self.read(breath + d * formant);
            }
        }
        self.next += if voiced { self.step(period, pitch) } else { period };
    }

    /// Sonraki tanenin uzaklığı.
    fn step(&mut self, period: f64, shift: f64) -> f64 {
        let rate = SAMPLE_RATE as f64;
        let m = self.manner;
        let hz = match self.pitch {
            Pitch::Fixed(hz) => hz as f64,
            _ => {
                let hz = rate / period;
                let off = hz.log2() - self.usual.0;
                hz * (shift / 12.0 + (m.life as f64 - 1.0) * off).exp2()
            }
        };
        let hz = hz * (m.shake as f64 * (self.turn * TAU).sin() / 12.0).exp2();
        let step = rate / hz.clamp(40.0, 1500.0);
        let step = step * (1.0 + 0.08 * (m.jitter * self.dice.next()) as f64);
        self.turn = (self.turn + m.speed as f64 * step / rate).fract();
        step
    }

    /// Kesme yerini ses tellerinin kapandığı ana yaklaştırır: tanenin ortası orada olunca sesin
    /// gücü pencerede kaybolmaz, perde çok yükselse de ses çatallanmaz.
    fn align(&mut self, period: f64) {
        let reach = if self.voiced { 0.15 } else { 0.5 } * period;
        let (from, to) = (self.mark - reach, (self.mark + reach).min((self.end - NEAR - 1) as f64));
        let (from, to) = (from.ceil() as usize, to.floor() as usize);
        let best = (from..=to).max_by(|a, b| self.power[a % RING].total_cmp(&self.power[b % RING]));
        if let Some(best) = best {
            let pull = if self.voiced { 0.2 } else { 1.0 };
            self.mark += pull * (best as f64 - self.mark);
        }
    }

    /// Ölçümler 10 ms arayladır; aradaki anlar iki komşudan bulunur.
    fn estimate_at(&self, time: f64) -> Estimate {
        let newest = (self.end - PitchTracker::CENTER_DELAY) as f64;
        let back = ((newest - time) / BLOCK as f64).clamp(0.0, (HISTORY - 2) as f64);
        let (i, t) = (HISTORY - 1 - back as usize, back.fract() as f32);
        let (late, early) = (self.steady(i), self.steady(i - 1));
        let ratio = late.period / early.period;
        if late.voiced && early.voiced && (0.8..1.25).contains(&ratio) {
            return Estimate {
                period: late.period + (early.period - late.period) * t,
                voiced: true,
            };
        }
        if t < 0.5 { late } else { early }
    }

    /// Komşuları birbirini tutarken tek başına ayrı düşen ölçüm yanlıştır.
    fn steady(&self, i: usize) -> Estimate {
        let now = self.estimates[i];
        if i == 0 || i == HISTORY - 1 {
            return now;
        }
        let (a, b) = (self.estimates[i - 1], self.estimates[i + 1]);
        let same = |x: f32, y: f32| (0.8..1.25).contains(&(x / y));
        let middle = (a.period + b.period) / 2.0;
        if a.voiced
            && b.voiced
            && same(a.period, b.period)
            && !(now.voiced && same(now.period, middle))
        {
            return Estimate { period: middle, voiced: true };
        }
        now
    }

    /// Girişin iki örnek arasındaki değeri (kübik).
    fn read(&self, time: f64) -> f32 {
        let i = time.floor() as usize;
        let t = (time - time.floor()) as f32;
        let at = |k: usize| self.input[(i + k - 1) % RING];
        let (a, b, c, d) = (at(0), at(1), at(2), at(3));
        let c1 = 0.5 * (c - a);
        let c2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
        let c3 = 0.5 * (d - a) + 1.5 * (b - c);
        ((c3 * t + c2) * t + c1) * t + b
    }
}

impl Default for Psola {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::BLOCK;
    use crate::dsp::testsig::*;

    fn run(pitch: Pitch, formant: f32, x: &[f32]) -> Vec<f32> {
        with(pitch, formant, Manner::default(), x).0
    }

    /// Ses ve fısıltısı.
    fn with(pitch: Pitch, formant: f32, manner: Manner, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let mut p = Psola::new();
        p.set(pitch, formant, manner);
        let (mut out, mut air) = (x.to_vec(), x.to_vec());
        let blocks = out.as_chunks_mut::<BLOCK>().0.iter_mut();
        blocks.zip(air.as_chunks_mut::<BLOCK>().0).for_each(|(b, a)| p.process(b, a));
        (out, air)
    }

    fn close(found: f32, wanted: f32, margin: f32, what: &str) {
        assert!((found / wanted - 1.0).abs() < margin, "{what}: {wanted} yerine {found}");
    }

    #[test]
    fn pitch_moves_by_the_requested_amount() {
        // 600 Hz: bağıran ya da gülen biri.
        for f0 in [110.0, 220.0, 600.0] {
            let x = voice(f0, 1000.0, 1.0);
            for st in [-9.0, -4.0, 5.0, 11.0] {
                let found = f0_of(&run(Pitch::Shift(st), 0.0, &x)).expect("perde kayboldu");
                close(found, f0 * 2f32.powf(st / 12.0), 0.03, &format!("{f0} Hz {st}"));
            }
        }
    }

    #[test]
    fn pitch_change_keeps_the_formant() {
        let y = run(Pitch::Shift(7.0), 0.0, &voice(120.0, 1000.0, 1.0));
        close(formant_of(&y), 1000.0, 0.15, "rezonans");
    }

    #[test]
    fn formant_moves_alone() {
        let y = run(Pitch::Shift(0.0), 5.0, &voice(120.0, 1000.0, 1.0));
        close(f0_of(&y).expect("perde kayboldu"), 120.0, 0.03, "perde");
        close(formant_of(&y), 1335.0, 0.12, "rezonans");
    }

    #[test]
    fn fixed_pitch_is_monotone() {
        let y = run(Pitch::Fixed(110.0), 0.0, &glide(100.0, 200.0, 1000.0, 2.0));
        for part in y[9600..].as_chunks::<9600>().0 {
            let found = f0_of(part).expect("perde kayboldu");
            assert!((107.0..113.0).contains(&found), "{found}");
        }
    }

    /// Kim konuşursa konuşsun sonuç aynı perdeye gelir; sesi zaten ince olanın ağzı küçülmez.
    #[test]
    fn a_target_pitch_suits_every_speaker() {
        for (f0, formant) in [(90.0, 1000.0), (130.0, 1000.0), (215.0, 1000.0)] {
            let y = run(Pitch::Around(215.0), 2.8, &voice(f0, formant, 3.0));
            close(f0_of(&y[96_000..]).expect("perde kayboldu"), 215.0, 0.05, "perde");
        }
        let wanted = |f0: f32| {
            let mut p = Psola::new();
            p.set(Pitch::Around(215.0), 2.8, Manner::default());
            (0..2000).for_each(|_| p.learn(f0 as f64));
            p.shift().1
        };
        assert!(wanted(110.0) > 2.4 && wanted(215.0).abs() < 1.0, "{}", wanted(215.0));
    }

    #[test]
    fn life_widens_the_melody_and_shake_moves_a_flat_voice() {
        let melody = |life: f32, shake: f32, x: &[f32]| {
            let manner = Manner { life, shake, speed: 3.0, ..Default::default() };
            let y = with(Pitch::Shift(0.0), 0.0, manner, x).0;
            let parts = y[24_000..].as_chunks::<4800>().0.iter().filter_map(|p| f0_of(p));
            let all: Vec<f32> = parts.collect();
            12.0 * (all.iter().fold(0.0, |m: f32, v| m.max(*v))
                / all.iter().fold(f32::MAX, |m, v| m.min(*v)))
            .log2()
        };
        let x = glide(100.0, 150.0, 1000.0, 2.0);
        assert!(melody(1.6, 0.0, &x) > 1.3 * melody(1.0, 0.0, &x));
        let flat = voice(120.0, 1000.0, 2.0);
        assert!(melody(1.0, 1.0, &flat) > 0.5, "{}", melody(1.0, 1.0, &flat));
        assert!(melody(1.0, 0.0, &flat) < 0.2);
    }

    /// Hırıltı perdenin yarısında yeni bir katman doğurur.
    #[test]
    fn rough_voice_has_a_subharmonic() {
        let manner = Manner { rough: 0.8, ..Default::default() };
        let y = with(Pitch::Shift(0.0), 0.0, manner, &voice(200.0, 1000.0, 1.0)).0;
        let at = |lag: usize| similarity(&y[9600..19_200], &y[9600 + lag..][..9600]);
        assert!(at(480) > at(240) + 0.1, "{} {}", at(480), at(240));
    }

    /// Fısıltının perdesi yoktur, yüksekliği sesi izler.
    #[test]
    fn the_air_has_no_pitch() {
        let (y, air) = with(Pitch::Shift(7.0), 0.0, Manner::default(), &voice(120.0, 1000.0, 1.0));
        // 180 Hz'in bir turu 267 örnektir.
        let again = |x: &[f32]| similarity(&x[9600..28_800], &x[9867..29_067]);
        assert!(again(&y) > 0.8 && again(&air) < 0.3, "{} {}", again(&y), again(&air));
        let level = rms(&air[9600..]) / rms(&y[9600..]);
        assert!((0.3..2.0).contains(&level), "{level}");
    }

    #[test]
    fn unchanged_settings_are_transparent() {
        let x = voice(140.0, 800.0, 1.0);
        let y = run(Pitch::Shift(0.0), 0.0, &x);
        let same = similarity(&x[9600..40_000], &y[9600 + Psola::LATENCY..][..30_400]);
        assert!(same > 0.95, "benzerlik {same}");
    }

    /// Beklemeye sığmayan uzun taneler ne boşluk bırakır ne de dalgayı bozar.
    #[test]
    fn the_deepest_voices_stay_whole() {
        for f0 in [72.0, 80.0, 93.0, 105.0] {
            let x = voice(f0, 800.0, 1.0);
            let y = run(Pitch::Shift(0.0), 0.0, &x);
            let same = similarity(&x[9600..40_000], &y[9600 + Psola::LATENCY..][..30_400]);
            assert!(same > 0.95, "{f0} Hz: benzerlik {same}");
            for (st, formant) in [(-4.0, -5.0), (-4.0, 0.0), (5.0, -5.0), (7.0, 3.0)] {
                let y = run(Pitch::Shift(st), formant, &x);
                let parts = y[9600..].as_chunks::<1920>().0;
                let (low, high) = parts
                    .iter()
                    .map(|p| rms(p))
                    .fold((1f32, 0f32), |(l, h), v| (l.min(v), h.max(v)));
                assert!(low > 0.5 * high, "{f0} Hz {st} {formant}: {low} {high}");
            }
        }
    }

    #[test]
    fn hiss_stays_hiss() {
        let x = noise(1.0);
        for (pitch, formant) in [(11.0, 0.0), (11.0, 6.0), (-9.0, -5.0)] {
            let y = run(Pitch::Shift(pitch), formant, &x);
            let level = rms(&y[9600..]) / rms(&x);
            assert!((0.5..2.0).contains(&level), "{pitch} {formant}: {level}");
            assert_eq!(f0_of(&y), None, "{pitch} {formant}");
        }
    }

    #[test]
    fn voices_outside_the_range_do_not_drop_out() {
        for f0 in [55.0, 700.0] {
            for st in [-9.0, 0.0, 11.0] {
                let y = &run(Pitch::Shift(st), 0.0, &voice(f0, 1000.0, 1.0))[9600..];
                for part in y.as_chunks::<2400>().0 {
                    assert!(rms(part) > 0.25 * rms(y), "{f0} Hz {st}: {}", rms(part) / rms(y));
                }
            }
        }
    }
}
