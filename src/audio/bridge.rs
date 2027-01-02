//! Mikrofon ile çıkış ayrı iş parçacıklarında ve ayrı saatlerle çalışır. Köprü aradaki
//! sesi bekletir, saat farkını kapatır ve motoru çıkışın iş parçacığında çalıştırır.

use super::resample::Resampler;
use super::shared::{Shared, SpeakerShared};
use crate::dsp::engine::Engine;
use crate::dsp::speaker::{Frame, Speaker};
use crate::dsp::{BLOCK, Block, SAMPLE_RATE};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;

/// Çıkış sesini aldıktan sonra kuyrukta kalması istenen süre, saniye. 5 ms'de ses sık
/// kopuyordu, 15 ms saat farkını ve gecikmeleri karşıladı (benzetimle ölçüldü).
const TARGET: f64 = 0.015;
/// Mikrofon sesi büyük paketlerle veriyorsa süre buraya kadar uzatılır.
const LONGEST_TARGET: f64 = 0.045;
/// Bundan kısa arayla kopan ses tesadüf değildir, saniye.
const AGAIN: f64 = 10.0;
/// Konuşma aralarının seviyesi; burada atılan parça duyulmaz.
const QUIET: f32 = 0.003;
/// İstenenden bu kadar fazla birikirse eskisi atılır: geç kalan ses, eksik sesten kötüdür.
const TOO_MUCH: f64 = 0.085;
const BLOCK_SECS: f64 = BLOCK as f64 / SAMPLE_RATE as f64;

/// `C` kanallı bir blok.
type Frames<const C: usize> = [[f32; C]; BLOCK];

/// Bir kuyruğun okuyan ucu: saat farkını kapatıp 48 kHz bloklar verir.
struct Feed<const C: usize> {
    ring: Consumer<[f32; C]>,
    rate: f64,
    /// Kanal başına bir tane; hepsi aynı hızda yürür.
    resamplers: [Resampler; C],
    input: Box<[[f32; C]]>,
    lane: Box<[f32]>,
    /// Kuyrukta bekleyen sürenin yaklaşık bir saniyelik ortalaması.
    average: f64,
    /// Kuyrukta kalması istenen süre: `TARGET`, kopma tekrarlanırsa daha uzun.
    target: f64,
    running: bool,
    /// Son başlamadan beri kesintisiz verilen süre, saniye.
    ran: f64,
    /// Art arda kısa süren kaç çalışma oldu.
    strikes: u32,
    lost: u32,
    /// Kuyruktan bugüne dek çıkan örnek.
    used: u64,
}

impl<const C: usize> Feed<C> {
    fn new(rate: u32, ring: Consumer<[f32; C]>) -> Option<Self> {
        let resampler = Resampler::new(rate)?;
        Some(Feed {
            ring,
            rate: rate as f64,
            resamplers: std::array::from_fn(|_| resampler.clone()),
            input: vec![[0.0; C]; Resampler::MAX_INPUT].into_boxed_slice(),
            lane: vec![0.0; Resampler::MAX_INPUT].into_boxed_slice(),
            average: TARGET,
            target: TARGET,
            running: false,
            ran: 0.0,
            strikes: 0,
            lost: 0,
            used: 0,
        })
    }

    /// Kuyrukta bekleyen ses, saniye.
    fn waiting(&self) -> f64 {
        self.ring.slots() as f64 / self.rate
    }

    /// Aygıtın her çağrısının başında. `blocks` bu çağrıda istenecek blok sayısıdır.
    fn prepare(&mut self, blocks: usize, may_start: bool) {
        let want = self.target + blocks as f64 * BLOCK_SECS;
        let waiting = self.waiting();
        if self.running && waiting > want + TOO_MUCH {
            self.lost += 1;
        } else if self.running || !may_start || waiting < want {
            return;
        }
        self.skip(((waiting - want) * self.rate) as usize);
        self.average = self.target;
        self.running = true;
    }

    fn skip(&mut self, samples: usize) {
        if let Ok(old) = self.ring.read_chunk(samples) {
            old.commit_all();
            self.used += samples as u64;
        }
    }

    /// Ses yoksa `false` döner ve bloğu sessiz bırakır.
    fn next(&mut self, out: &mut Frames<C>) -> bool {
        if self.running {
            let speed = 1.0 + 0.1 * (self.average - self.target);
            self.resamplers.iter_mut().for_each(|r| r.set_speed(speed));
            let needed = self.resamplers[0].needed();
            let input = &mut self.input[..needed];
            if self.ring.pop_entire_slice(input).is_ok() {
                for (c, resampler) in self.resamplers.iter_mut().enumerate() {
                    let lane = &mut self.lane[..needed];
                    lane.iter_mut().zip(&*input).for_each(|(x, frame)| *x = frame[c]);
                    let mut block = [0.0; BLOCK];
                    resampler.process(lane, &mut block);
                    out.iter_mut().zip(block).for_each(|(frame, y)| frame[c] = y);
                }
                self.used += needed as u64;
                self.ran += BLOCK_SECS;
                return true;
            }
            self.running = false;
            self.lost += 1;
            self.strikes = if self.ran < AGAIN { self.strikes + 1 } else { 0 };
            self.ran = 0.0;
            if self.strikes > 1 {
                self.target = (self.target + 0.01).min(LONGEST_TARGET);
            }
        }
        out.fill([0.0; C]);
        false
    }

    /// Çağrının sonunda. `secs`, çağrının verdiği sesin süresidir.
    fn settle(&mut self, secs: f64) {
        self.average += (self.waiting() - self.average) * secs.min(1.0);
    }
}

/// Mikrofon ucu.
pub struct Capture {
    ring: Producer<[f32; 1]>,
    /// Paketin ilk örneğinin sırası ve alındığı an.
    stamps: Producer<(u64, u64)>,
    pushed: u64,
    shared: Arc<Shared>,
}

impl Capture {
    /// Tek kanallı örnekler. Kuyruk doluysa yenisi atılır, beklenmez.
    pub fn push(&mut self, samples: impl Iterator<Item = f32>, captured_ns: u64) {
        let _ = self.stamps.push((self.pushed, captured_ns));
        let mut peak = 0.0f32;
        for x in samples {
            peak = peak.max(x.abs());
            if self.ring.push([x]).is_ok() {
                self.pushed += 1;
            }
        }
        self.shared.saw_input(peak);
    }
}

/// Blokları aygıtın istediği boyda parçalara böler.
struct Outlet<const C: usize> {
    feed: Feed<C>,
    block: Frames<C>,
    /// Bloğun henüz verilmemiş örnekleri.
    ready: usize,
    /// Başlamak için kaç çağrıdır uygun boy bekleniyor.
    misfits: u32,
}

impl<const C: usize> Outlet<C> {
    fn new(feed: Feed<C>) -> Self {
        Outlet { feed, block: [[0.0; C]; BLOCK], ready: 0, misfits: 0 }
    }

    /// `make` sıradaki bloğu hazırlar; ikinci değer bloğun bu çağrıdaki yeridir, örnek
    /// cinsinden. En yüksek değeri döner.
    fn pull(
        &mut self,
        out: &mut [f32],
        channels: usize,
        mut make: impl FnMut(&mut Feed<C>, usize, &mut Frames<C>),
    ) -> f32 {
        let channels = channels.max(1);
        let frames = out.len() / channels;
        let fits = frames.is_multiple_of(BLOCK);
        if !self.feed.running {
            // Artan parça kalıcı gecikme olur; aygıt tam blok istiyorsa onu bekleyerek başla.
            if fits {
                self.ready = 0;
            } else {
                self.misfits += 1;
            }
        }
        // Takılan bir aygıttan kalan yarım blok da öyle; konuşmanın arasında atılır.
        if fits && self.block[BLOCK - self.ready..].iter().flatten().all(|x| x.abs() < QUIET) {
            self.ready = 0;
        }
        let blocks = frames.saturating_sub(self.ready).div_ceil(BLOCK);
        self.feed.prepare(blocks, fits || self.misfits > 10);

        let mut peak = 0.0f32;
        for (i, frame) in out.chunks_exact_mut(channels).enumerate() {
            if self.ready == 0 {
                make(&mut self.feed, i, &mut self.block);
                self.ready = BLOCK;
            }
            let y = self.block[BLOCK - self.ready];
            self.ready -= 1;
            peak = y.iter().fold(peak, |m, v| m.max(v.abs()));
            frame.iter_mut().zip(y.iter().cycle()).for_each(|(to, v)| *to = *v);
        }
        self.feed.settle(frames as f64 / SAMPLE_RATE as f64);
        peak
    }
}

/// Sesin aygıttan aygıta ne kadar geciktiği.
struct Clock {
    stamps: Consumer<(u64, u64)>,
    /// Sıradaki örneği içeren paket.
    stamp: (u64, u64),
    /// Ortalama, ms.
    latency: f64,
}

impl Clock {
    fn new(stamps: Consumer<(u64, u64)>) -> Self {
        Clock { stamps, stamp: (0, 0), latency: 0.0 }
    }

    /// Kuyruktan sıradaki örneğin duyulana dek bekleyeceği süre, ms.
    fn delay<const C: usize>(&mut self, feed: &Feed<C>, played_ns: f64) -> f64 {
        while let Ok(stamp) = self.stamps.peek()
            && stamp.0 <= feed.used
        {
            self.stamp = *stamp;
            let _ = self.stamps.pop();
        }
        let sample = feed.used as f64 - feed.resamplers[0].delay() - self.stamp.0 as f64;
        let captured_ns = self.stamp.1 as f64 + sample * 1e9 / feed.rate;
        ((played_ns - captured_ns) / 1e6).max(0.0)
    }

    fn average(&mut self, ms: f64) -> f32 {
        let weight = if self.latency == 0.0 { 1.0 } else { BLOCK_SECS };
        self.latency += (ms - self.latency) * weight;
        self.latency as f32
    }
}

fn played(first_ns: u64, at: usize) -> f64 {
    first_ns as f64 + at as f64 * 1e9 / SAMPLE_RATE as f64
}

/// Çıkış ucu. Motor burada çalışır.
pub struct Playback {
    outlet: Outlet<1>,
    voice: Voice,
}

/// Gelen sesi değiştiren ve gecikmesini ölçen parça.
struct Voice {
    clock: Clock,
    /// İlk çağrıda, sesi işleyecek iş parçacığında kurulur.
    engine: Option<Engine>,
    shared: Arc<Shared>,
    /// "Kendimi duy" için değişmiş sesin kopyası.
    copy: Producer<[f32; 1]>,
}

impl Playback {
    /// `out` bütün kanalları iç içe taşır; `played_ns` ilk örneğinin duyulacağı andır.
    pub fn pull(&mut self, out: &mut [f32], channels: usize, played_ns: u64) {
        let lost = self.outlet.feed.lost;
        let peak = self.outlet.pull(out, channels, |feed, at, block| {
            self.voice.fill(feed, played(played_ns, at), block);
        });
        self.voice.shared.saw_output(peak);
        self.voice.shared.lost(self.outlet.feed.lost - lost);
    }
}

impl Voice {
    /// Sıradaki bloğu hazırlar. `played_ns` ilk örneğinin duyulacağı andır.
    fn fill(&mut self, feed: &mut Feed<1>, played_ns: f64, frames: &mut Frames<1>) {
        let delay = self.clock.delay(feed, played_ns);
        // Ses koptuğunda da çalışır: yankı yarıda kesilmez.
        if feed.next(frames) {
            let now = delay + Engine::LATENCY as f64 * 1e3 / SAMPLE_RATE as f64;
            self.shared.delayed(now);
            self.shared.measured(self.clock.average(now));
        }
        let mut block: Block = frames.map(|[x]| x);
        let engine = self.engine.get_or_insert_with(Engine::new);
        engine.set_microphone(&self.shared.microphone());
        engine.set(self.shared.params());
        engine.process(&mut block);
        *frames = block.map(|x| [x]);
        // Dinleyen yoksa kuyruk dolu kalır ve kopya atılır.
        let _ = self.copy.push_entire_slice(frames);
    }
}

/// "Kendimi duy" ucu: değişmiş sesin kopyasını kendi saatiyle çalan ikinci bir çıkışa verir.
pub struct Monitor {
    outlet: Outlet<1>,
    shared: Arc<Shared>,
}

impl Monitor {
    fn new(ring: Consumer<[f32; 1]>, shared: Arc<Shared>) -> Option<Self> {
        Some(Monitor { outlet: Outlet::new(Feed::new(SAMPLE_RATE, ring)?), shared })
    }

    /// Bekleyen eski sesi atar. Çıkış açılmadan hemen önce çağrılır.
    pub fn restart(&mut self) {
        let feed = &mut self.outlet.feed;
        feed.running = false;
        feed.target = TARGET;
        feed.strikes = 0;
        feed.ran = 0.0;
        feed.skip(feed.ring.slots());
        self.outlet.ready = 0;
        self.outlet.misfits = 0;
    }

    pub fn pull(&mut self, out: &mut [f32], channels: usize) {
        self.outlet.pull(out, channels, |feed, _, block| {
            feed.next(block);
        });
        self.shared.saw_monitor();
    }
}

/// Ses ve paketlerinin damgaları.
pub(super) type Recorded = (Consumer<[f32; 1]>, Consumer<(u64, u64)>);

/// Motora bağlı olmayan, `secs` saniyeyi belleğe alan bir mikrofon ucu.
pub(super) fn recorder(rate: u32, secs: usize) -> (Capture, Recorded) {
    let (ring, samples) = RingBuffer::new(rate as usize * secs);
    // Paketler 10 ms'dir; kısa gelirlerse de yer kalsın.
    let (stamps, times) = RingBuffer::new(1000 * secs);
    (Capture { ring, stamps, pushed: 0, shared: Arc::default() }, (samples, times))
}

/// `rate` mikrofonun hızıdır; desteklenmiyorsa `None`.
pub fn bridge(rate: u32, shared: Arc<Shared>) -> Option<(Capture, Playback, Monitor)> {
    let (ring, samples) = RingBuffer::new(rate as usize / 2);
    let (stamps, times) = RingBuffer::new(64);
    let (copy, copies) = RingBuffer::new(SAMPLE_RATE as usize / 2);
    let capture = Capture { ring, stamps, pushed: 0, shared: shared.clone() };
    let monitor = Monitor::new(copies, shared.clone())?;
    let voice = Voice { clock: Clock::new(times), engine: None, shared, copy };
    let playback = Playback { outlet: Outlet::new(Feed::new(rate, samples)?), voice };
    Some((capture, playback, monitor))
}

/// Bilgisayarın çaldığı sesi alan uç.
pub struct Tap {
    ring: Producer<Frame>,
    stamps: Producer<(u64, u64)>,
    pushed: u64,
    shared: Arc<SpeakerShared>,
}

impl Tap {
    /// Kuyruk doluysa yenisi atılır, beklenmez.
    pub fn push(&mut self, frames: impl Iterator<Item = Frame>, captured_ns: u64) {
        let _ = self.stamps.push((self.pushed, captured_ns));
        for frame in frames {
            if self.ring.push(frame).is_ok() {
                self.pushed += 1;
            }
        }
        self.shared.captured();
    }
}

/// İşlenmiş sesi hoparlöre veren uç.
pub struct Front {
    outlet: Outlet<2>,
    clock: Clock,
    speaker: Box<Speaker>,
    /// Önceki bloğun sonundaki kazanç; ses tuşları çıtırdamasın.
    level: f32,
    shared: Arc<SpeakerShared>,
}

impl Front {
    pub fn pull(&mut self, out: &mut [f32], channels: usize, played_ns: u64) {
        let Front { outlet, clock, speaker, level, shared } = self;
        let peak = outlet.pull(out, channels, |feed, at, frames| {
            let delay = clock.delay(feed, played(played_ns, at));
            if feed.next(frames) {
                let own = Speaker::LATENCY as f64 * 1e3 / SAMPLE_RATE as f64;
                shared.measured(clock.average(delay + own));
            }
            let (from, to) = (*level, shared.level());
            speaker.set(&shared.tune());
            speaker.process(frames);
            for (i, frame) in frames.iter_mut().enumerate() {
                let gain = from + (to - from) * (i + 1) as f32 / BLOCK as f32;
                *frame = frame.map(|x| x * gain);
            }
            *level = to;
        });
        shared.played(peak);
    }
}

/// `rate`, sesin alındığı çıkışın hızıdır; desteklenmiyorsa `None`.
pub fn speaker_bridge(rate: u32, shared: Arc<SpeakerShared>) -> Option<(Tap, Front)> {
    let (ring, frames) = RingBuffer::new(rate as usize / 2);
    let (stamps, times) = RingBuffer::new(64);
    let tap = Tap { ring, stamps, pushed: 0, shared: shared.clone() };
    let front = Front {
        outlet: Outlet::new(Feed::new(rate, frames)?),
        clock: Clock::new(times),
        speaker: Box::new(Speaker::new()),
        level: shared.level(),
        shared,
    };
    Some((tap, front))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::effects::Effect;
    use crate::dsp::engine::Params;
    use crate::dsp::psola::Pitch;

    const OFF: Params = Params {
        enabled: false,
        denoise: false,
        pitch: Pitch::Shift(0.0),
        formant: 0.0,
        effect: Effect::Own,
        own: [0; 3],
    };

    /// İki saati de testin yürüttüğü sahte bir bilgisayar. Zaman nanosaniyedir.
    struct World {
        rate: u32,
        /// Mikrofon saatinin hatası, milyonda.
        ppm: f64,
        mic_from: f64,
        packet: u64,
        out_at: f64,
        seed: u32,
    }

    impl World {
        fn new(rate: u32, ppm: f64) -> Self {
            World { rate, ppm, mic_from: 3.3e6, packet: 0, out_at: 0.0, seed: 7 }
        }

        /// 0-2 ms arası gecikme.
        fn late(&mut self) -> f64 {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            self.seed as f64 / u32::MAX as f64 * 2e6
        }

        /// Bir sonraki çıkış çağrısına kadar gelen mikrofon paketlerini `push` ile verir
        /// (paketin sırası, alındığı an) ve çağrının anını döner.
        fn step(&mut self, frames: usize, mut push: impl FnMut(u64, u64)) -> u64 {
            let now = self.out_at + self.late();
            self.out_at += frames as f64 * 1e9 / SAMPLE_RATE as f64;
            let length = 1e7 / (1.0 + self.ppm * 1e-6);
            while self.mic_from + length + (self.packet * 7919 % 2000) as f64 * 1e3 <= now {
                push(self.packet, self.mic_from as u64);
                self.mic_from += length;
                self.packet += 1;
            }
            now as u64
        }

        fn packet_len(&self) -> usize {
            self.rate as usize / 100
        }
    }

    fn tone(rate: u32, packet: u64) -> impl Iterator<Item = f32> {
        let n = rate as u64 / 100;
        (packet * n..(packet + 1) * n).map(move |i| {
            0.5 * (i as f64 * 1000.0 * std::f64::consts::TAU / rate as f64).sin() as f32
        })
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn hours(ppm: f64) {
        let (mut ring, samples) = RingBuffer::new(24_000);
        let mut feed = Feed::new(48_000, samples).unwrap();
        let mut world = World::new(48_000, ppm);
        let packet = vec![[0.1f32]; world.packet_len()];
        let (mut low, mut high, mut early) = (f64::MAX, 0.0f64, 0);
        // 30 dakika: paketler çıkışa göre 33 saniyede bir tam tur kayar, 50 tur eder.
        for call in 0..180_000 {
            world.step(BLOCK, |_, _| ring.push_entire_slice(&packet).unwrap());
            let mut block = [[0.0]; BLOCK];
            feed.prepare(1, true);
            feed.next(&mut block);
            feed.settle(BLOCK_SECS);
            if call < 1000 {
                early = feed.lost;
            } else {
                low = low.min(feed.waiting());
                high = high.max(feed.waiting());
            }
        }
        assert!(feed.running);
        assert_eq!(feed.lost, early, "{ppm} ppm");
        assert!(low > 0.002 && high < 0.032, "{ppm} ppm: {low}..{high}");
    }

    #[test]
    fn hours_of_drift_change_nothing_slow_microphone() {
        hours(-300.0);
    }

    #[test]
    fn hours_of_drift_change_nothing_same_clock() {
        hours(0.0);
    }

    #[test]
    fn hours_of_drift_change_nothing_fast_microphone() {
        hours(300.0);
    }

    #[test]
    fn a_late_microphone_recovers() {
        let shared = Arc::new(Shared::new(OFF));
        let (mut cap, mut play, _) = bridge(48_000, shared.clone()).unwrap();
        let mut world = World::new(48_000, 0.0);
        let (mut out, mut waiting) = (vec![], vec![]);
        for _ in 0..500 {
            // 2,0. ile 2,2. saniye arasında mikrofondan hiçbir şey gelmez.
            let now = world.step(BLOCK, |n, t| {
                if !(200..220).contains(&n) {
                    cap.push(tone(48_000, n), t);
                }
            });
            let mut block = [0.0; BLOCK];
            play.pull(&mut block, 1, now);
            out.push(rms(&block));
            waiting.push(play.outlet.feed.waiting());
        }
        assert_eq!(shared.meters().dropouts, 1);
        assert!(out[20..195].iter().all(|v| *v > 0.3), "ses baştan yok");
        assert!(out[205..222].iter().any(|v| *v < 0.01), "kopma hiç duyulmadı");
        assert!(out[232..].iter().all(|v| *v > 0.3), "ses geç döndü: {:?}", &out[218..240]);
        assert!((waiting[421] - TARGET).abs() < 0.006, "{}", waiting[421]);
    }

    #[test]
    fn a_late_output_drops_old_sound() {
        for stall in [5e8, 1.5e8] {
            let (mut cap, mut play, _) = bridge(44_100, Arc::new(Shared::new(OFF))).unwrap();
            let mut world = World::new(44_100, 0.0);
            for call in 0..300 {
                if call == 150 {
                    world.out_at += stall;
                }
                let now = world.step(BLOCK, |n, t| cap.push(tone(44_100, n), t));
                play.pull(&mut [0.0; BLOCK], 1, now);
                let waiting = play.outlet.feed.waiting();
                assert!(waiting < 0.04, "{stall} ns, {call}: {waiting}");
            }
            assert!(play.outlet.feed.running);
        }
    }

    #[test]
    fn starting_waits_for_a_whole_block() {
        let (mut cap, mut play, _) = bridge(48_000, Arc::new(Shared::new(OFF))).unwrap();
        for n in 0..6 {
            cap.push(tone(48_000, n), n * 10_000_000);
        }
        // Yeterince ses var ama çağrının boyu bloklara tam bölünmüyor.
        play.pull(&mut [0.0; 1122], 1, 0);
        assert!(!play.outlet.feed.running);
        play.pull(&mut [0.0; BLOCK], 1, 0);
        assert!(play.outlet.feed.running);
        assert_eq!(play.outlet.ready, 0);
    }

    /// Çalışırken gelen tek bir garip boy, yarım blokluk gecikmeyi sonsuza dek bırakmaz.
    #[test]
    fn a_leftover_is_dropped_in_silence() {
        let (mut cap, mut play, _) = bridge(48_000, Arc::new(Shared::new(OFF))).unwrap();
        let mut world = World::new(48_000, 0.0);
        for call in 0..300 {
            let frames = if call == 100 { 1122 } else { BLOCK };
            if call == 100 {
                // Çıkış takılır, biriken sesi tek seferde ister.
                world.out_at += 3e7;
            }
            // 2. saniyeden sonra konuşan susar.
            let now = world.step(frames, |n, t| {
                let loud = if n < 200 { 1.0 } else { 0.0 };
                cap.push(tone(48_000, n).map(|x| x * loud), t);
            });
            play.pull(&mut vec![0.0; frames], 1, now);
            if call == 150 {
                assert!(play.outlet.ready > 0, "konuşurken atılırsa çıt sesi duyulur");
            }
        }
        assert_eq!(play.outlet.ready, 0);
    }

    /// İki kanal karışmadan, ayarlanan düzeyle ve az gecikerek hoparlöre ulaşır.
    #[test]
    fn the_speaker_way_keeps_both_channels_and_follows_the_volume() {
        for rate in [44_100, 48_000] {
            let shared = Arc::new(SpeakerShared::new(&crate::dsp::speaker::START));
            let (mut tap, mut front) = speaker_bridge(rate, shared.clone()).unwrap();
            let mut world = World::new(rate, 100.0);
            let (mut sides, mut late) = ([0.0; 2], 0.0);
            for call in 0..600 {
                if call == 400 {
                    shared.set_level(0.5);
                }
                let now = world.step(BLOCK, |n, t| {
                    tap.push(tone(rate, n).map(|x| [x, x * 0.25]), t);
                });
                // Çok kanallı çıkışta iki kanal sırayla yinelenir.
                let mut out = [0.0; BLOCK * 4];
                front.pull(&mut out, 4, now);
                let side = |c: usize| rms(&out.chunks(4).map(|f| f[c]).collect::<Vec<_>>());
                if call == 399 {
                    (sides, late) = ([side(0), side(1)], shared.meters().1);
                }
                if call == 599 {
                    assert_eq!((side(0), side(1)), (side(2), side(3)));
                    assert!((side(0) / sides[0] - 0.5).abs() < 0.02, "{} {sides:?}", side(0));
                }
            }
            assert!((0.34..0.37).contains(&sides[0]), "{rate}: {sides:?}");
            assert!((sides[0] / sides[1] - 4.0).abs() < 0.05, "{rate}: {sides:?}");
            assert!((5.0..40.0).contains(&late), "{rate}: {late} ms");
        }
    }

    /// Bazı kablosuz mikrofonlar sesi 30 ms'lik paketlerle verir.
    #[test]
    fn large_packets_stop_breaking_the_sound() {
        let shared = Arc::new(Shared::new(OFF));
        let (mut cap, mut play, _) = bridge(48_000, shared.clone()).unwrap();
        let mut world = World::new(48_000, 100.0);
        let (mut held, mut early) = (vec![], 0);
        for call in 0..12_000 {
            let now = world.step(BLOCK, |n, t| {
                held.push((n, t));
                if held.len() == 3 {
                    let at = held[0].1;
                    cap.push(held.iter().flat_map(|(n, _)| tone(48_000, *n)), at);
                    held.clear();
                }
            });
            play.pull(&mut [0.0; BLOCK], 1, now);
            if call == 3000 {
                early = shared.meters().dropouts;
            }
        }
        assert!(early < 20, "{early} kopma");
        assert_eq!(shared.meters().dropouts, early, "hâlâ kopuyor");
        assert!(play.outlet.feed.waiting() < 0.08);
    }

    #[test]
    fn odd_buffer_sizes_work() {
        for (usual, channels) in [(480, 2), (441, 2), (1024, 8)] {
            let shared = Arc::new(Shared::new(OFF));
            let (mut cap, mut play, _) = bridge(48_000, shared.clone()).unwrap();
            let mut world = World::new(48_000, 200.0);
            let mut mono = vec![];
            for call in 0..1500 {
                let frames = if call == 0 { 1122 } else { usual };
                let now = world.step(frames, |n, t| cap.push(tone(48_000, n), t));
                let mut out = vec![9.0; frames * channels];
                play.pull(&mut out, channels, now);
                for frame in out.chunks_exact(channels) {
                    assert!(frame.iter().all(|v| *v == frame[0]));
                    mono.push(frame[0]);
                }
            }
            assert_eq!(shared.meters().dropouts, 0, "{usual}");
            for part in mono[24_000..].as_chunks::<240>().0 {
                assert!(rms(part) > 0.3, "{usual}: ses koptu");
            }
            if usual == 480 {
                assert_eq!(play.outlet.ready, 0, "artan parça kalıcı gecikme olur");
            }
        }
    }

    #[test]
    fn latency_is_what_it_says() {
        for (rate, usual) in [(48_000, 480), (192_000, 480), (16_000, 441)] {
            let shared = Arc::new(Shared::new(OFF));
            let (mut cap, mut play, _) = bridge(rate, shared.clone()).unwrap();
            let mut world = World::new(rate, 0.0);
            let (mut sent, mut heard) = (0, (0.0f32, 0.0));
            for _ in 0..600 {
                let now = world.step(usual, |n, t| {
                    let len = rate as usize / 100;
                    // 400. paketin ilk 1 ms'i ses, gerisi sessizlik.
                    let loud = if n == 400 { len / 10 } else { 0 };
                    cap.push((0..len).map(|i| if i < loud { 0.8 } else { 0.0 }), t);
                    if n == 400 {
                        sent = t;
                    }
                });
                // Çıkış, verilen sesi 20 ms sonra duyurur.
                let played = now + 20_000_000;
                let mut out = vec![0.0; usual];
                play.pull(&mut out, 1, played);
                for (i, v) in out.iter().enumerate() {
                    if *v > heard.0 + 0.1 {
                        heard = (*v, played as f64 + i as f64 * 1e9 / 48_000.0);
                    }
                }
            }
            let real = (heard.1 - sent as f64) / 1e6;
            let told = shared.meters().latency_ms as f64;
            assert!(real > 50.0 && (told - real).abs() < 2.0, "{rate}: {told} denildi, {real}");
        }
    }

    #[test]
    fn monitor_cannot_disturb_the_cable() {
        let run = |listen: bool| {
            let params = Params::from_preset(&crate::presets::PRESETS[1], true);
            let (mut cap, mut play, mut monitor) =
                bridge(48_000, Arc::new(Shared::new(params))).unwrap();
            let mut world = World::new(48_000, 100.0);
            let (mut cable, mut heard) = (vec![], vec![]);
            for _ in 0..200 {
                let now = world.step(BLOCK, |n, t| cap.push(tone(48_000, n), t));
                let mut out = [0.0; BLOCK];
                play.pull(&mut out, 1, now);
                cable.extend(out);
                if listen {
                    monitor.pull(&mut out, 1);
                    heard.extend(out);
                }
            }
            (cable, heard)
        };
        let (alone, _) = run(false);
        let (cable, heard) = run(true);
        assert!(alone.iter().zip(&cable).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(rms(&cable[48_000..]) > 0.05);
        let (sent, got) = (rms(&cable[48_000..]), rms(&heard[48_000..]));
        assert!((got / sent - 1.0).abs() < 0.1, "{got} duyuldu, {sent} gitti");
    }

    #[test]
    fn monitor_follows_its_own_clock() {
        for ppm in [-300.0, 300.0] {
            let (mut copy, copies) = RingBuffer::new(24_000);
            let mut monitor = Monitor::new(copies, Arc::default()).unwrap();
            let mut world = World::new(48_000, ppm);
            let mut early = 0;
            for call in 0..60_000 {
                world.step(BLOCK, |_, _| copy.push_entire_slice(&[[0.1]; BLOCK]).unwrap());
                let mut out = [0.0; BLOCK * 2];
                monitor.pull(&mut out, 2);
                if call < 1000 {
                    early = monitor.outlet.feed.lost;
                } else {
                    assert!(out.iter().all(|v| (v - 0.1).abs() < 0.01), "{ppm} ppm, {call}");
                }
            }
            assert_eq!(monitor.outlet.feed.lost, early, "{ppm} ppm");
        }
    }

    #[test]
    fn monitor_starts_with_fresh_sound() {
        let (mut copy, copies) = RingBuffer::new(24_000);
        let mut monitor = Monitor::new(copies, Arc::default()).unwrap();
        while copy.push([0.9]).is_ok() {}
        monitor.restart();
        let mut heard = vec![];
        for _ in 0..20 {
            copy.push_entire_slice(&[[0.1]; BLOCK]).unwrap();
            let mut out = [0.0; BLOCK];
            monitor.pull(&mut out, 1);
            heard.extend(out);
        }
        assert!(heard.iter().all(|v| *v < 0.2), "eski ses duyuldu");
        assert!(heard[BLOCK * 10..].iter().all(|v| (v - 0.1).abs() < 0.01));
    }
}
