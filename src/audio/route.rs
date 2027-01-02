//! Hoparlör sekmesinin yolu. Windows'un varsayılan çıkışı geçici olarak boşta duran bir çıkış
//! olur; programlar sesi oraya verir, biz oradan alıp işler ve gerçek hoparlöre çalarız.
//!
//! Tek tehlikesi bilgisayarı sessiz bırakmaktır. Bu yüzden eski çıkış, değiştirilmeden önce
//! diske yazılır (`Undo`); program nasıl biterse bitsin biri onu geri alır.

use super::devices::{Device, Problem, list};
use super::live::{Alarm, Event, Pulse, guard};
use super::shared::SpeakerShared;
use super::stream::{Crossing, cross};
use crate::config::{read_small, write_safely};
use crate::dsp::speaker::SpeakerTune;
use crate::endpoint::{Endpoints, Loudness};
use crate::lang::{say, t};
use crate::win;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_secs(1);
/// Ses tuşlarına bu kadar geç uyulur.
const TICK: Duration = Duration::from_millis(60);
/// Çıkış bundan kısa arayla iki kez elimizden alınırsa başka bir program da yönetiyordur.
const QUARREL: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeakerSetup {
    pub on: bool,
    /// Boştaki çıkış. `None`: program kendisi bulur.
    pub idle: Option<String>,
    /// Sesin duyulacağı çıkış. `None`: Windows'un kullandığı.
    pub output: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpeakerProblem {
    /// Kendiliğinden seçilebilecek boş bir çıkış yok.
    NoIdle,
    IdleMissing,
    OutputMissing,
    /// İki seçim aynı aygıt.
    Same,
    /// Windows çıkışı değiştirmedi.
    NotSwitched,
    /// Geri alma kaydı yazılamadı; kayıtsız değiştirilmez.
    NoUndo,
    /// Çıkışı kullanıcı ya da başka bir program değiştirdi.
    Taken,
    Device(Problem),
}

impl SpeakerProblem {
    /// Ne olduğu ve ne yapılacağı.
    pub fn text(&self) -> String {
        match self {
            SpeakerProblem::NoIdle => t(
                "Boşta bir ses çıkışı bulunamadı. Bu özellik için kullanmadığın ikinci bir \
                 çıkış gerekir; monitörün ya da televizyonun ses çıkışı olur. Varsa aşağıdan seç.",
                "No idle sound output was found. This feature needs a second output that you \
                 don't use, such as your monitor's or TV's. If you have one, choose it below.",
            )
            .into(),
            SpeakerProblem::IdleMissing => t(
                "Seçtiğin boş çıkış takılı değil. Tak ya da başka birini seç.",
                "The idle output you chose is not connected. Connect it or choose another one.",
            )
            .into(),
            SpeakerProblem::OutputMissing => t(
                "Seçtiğin hoparlör takılı değil. Tak ya da başka birini seç.",
                "The speaker you chose is not connected. Connect it or choose another one.",
            )
            .into(),
            SpeakerProblem::Same => t(
                "Boş çıkış ile hoparlör aynı olamaz. Birini değiştir.",
                "The idle output and the speaker can't be the same. Change one of them.",
            )
            .into(),
            SpeakerProblem::NotSwitched => t(
                "Windows ses çıkışını değiştirmedi. Hiçbir ayarın değişmedi.",
                "Windows did not change the sound output. None of your settings changed.",
            )
            .into(),
            SpeakerProblem::NoUndo => t(
                "Eski ses çıkışın diske yazılamadı. Geri alamayacağımız bir değişikliği \
                 yapmıyoruz; ayar klasörünün yazılabildiğini denetle.",
                "Your current sound output could not be saved to disk. We don't make a change \
                 we can't undo. Check that the settings folder is writable.",
            )
            .into(),
            SpeakerProblem::Taken => t(
                "Windows'un ses çıkışı değişti, hoparlör ayarları durdu. Yeniden kullanmak için \
                 kapatıp aç.",
                "The Windows sound output changed, so the speaker settings stopped. Turn them \
                 off and on to use them again.",
            )
            .into(),
            SpeakerProblem::Device(Problem::Silent(name)) => say!(
                "\"{name}\" açıldı ama çalışmıyor, yeniden deneniyor.",
                "\"{name}\" opened but is not working, trying again."
            ),
            SpeakerProblem::Device(p) => p.text(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpeakerState {
    Off,
    Starting,
    Running { idle: Device, output: Device, level: Option<f32> },
    Waiting(SpeakerProblem),
}

/// Değiştirilen çıkışın kaydı: ilk satır boş çıkış, ikincisi eskisi. Üçüncüsü boş çıkışın eski
/// ses düzeyi ve sessiz olup olmadığıdır; okunamadıysa yoktur.
#[derive(Clone)]
pub struct Undo(PathBuf);

impl Undo {
    const FILE: &str = "ses-cikisi-geri-al.txt";

    /// Ayar dosyasının yanında durur.
    pub fn beside(config: &Path) -> Self {
        Undo(config.with_file_name(Self::FILE))
    }

    fn write(&self, idle: &str, home: &str, loud: Option<Loudness>) -> bool {
        let loud = loud.map_or(String::new(), |l| format!("{} {}\n", l.level, l.muted));
        write_safely(&self.0, &format!("{idle}\n{home}\n{loud}")).is_ok()
    }

    fn read(&self) -> Option<Saved> {
        let text = read_small(&self.0).ok()?;
        let mut lines = text.lines();
        let (idle, home) = (lines.next()?.into(), lines.next()?.into());
        let loud = lines.next().and_then(|l| l.split_once(' ')).and_then(|(level, muted)| {
            let level: f32 = level.parse().ok()?;
            let muted = muted.parse().ok()?;
            (0.0..=1.0).contains(&level).then_some(Loudness { level, muted })
        });
        Some(Saved { idle, home, loud })
    }

    fn clear(&self) {
        let _ = std::fs::remove_file(&self.0);
    }

    /// Yarıda kalmış bir değişikliği geri alır. Kullanıcı o arada başka bir çıkış seçtiyse
    /// ona dokunmaz.
    pub fn repair(&self) {
        let Some(Saved { idle, home, loud }) = self.read() else { return };
        let Some(all) = Endpoints::new() else { return };
        if all.default_output().as_deref() != Some(&idle) || all.set_default_output(&home) {
            if let Some(loud) = loud {
                all.set_loudness(&idle, loud);
            }
            self.clear();
            win::undo_at_next_login(false);
        }
    }
}

#[derive(Debug, PartialEq)]
struct Saved {
    idle: String,
    home: String,
    loud: Option<Loudness>,
}

/// Aygıtlara ve Windows'a dokunan parça. Testlerde sahtesi kullanılır.
trait Desk {
    /// Bırakılınca aygıtlar kapanır.
    type Session;
    fn list(&mut self) -> Result<Vec<Device>, Problem>;
    fn open(
        &mut self,
        idle: &Device,
        output: &Device,
        shared: &Arc<SpeakerShared>,
        alarm: Alarm,
    ) -> Result<Self::Session, Problem>;
    fn default_output(&mut self) -> Option<String>;
    fn set_default_output(&mut self, id: &str) -> bool;
    /// Geri alma kaydını diske yazar.
    fn remember(&mut self, idle: &str, home: &str, loud: Option<Loudness>) -> bool;
    fn forget(&mut self);
    fn loudness(&mut self, id: &str) -> Option<Loudness>;
    fn set_loudness(&mut self, id: &str, to: Loudness);
    fn missing_gain(&mut self, id: &str) -> Option<f32>;
}

struct Windows {
    endpoints: Option<Endpoints>,
    undo: Undo,
    /// Program zorla kapatılırsa çıkışı geri alacak kopya başlatıldı.
    guarded: bool,
}

impl Desk for Windows {
    type Session = Crossing;

    fn list(&mut self) -> Result<Vec<Device>, Problem> {
        list()
    }

    fn open(
        &mut self,
        idle: &Device,
        output: &Device,
        shared: &Arc<SpeakerShared>,
        alarm: Alarm,
    ) -> Result<Crossing, Problem> {
        cross(idle, output, shared, alarm)
    }

    fn default_output(&mut self) -> Option<String> {
        self.endpoints.as_ref()?.default_output()
    }

    fn set_default_output(&mut self, id: &str) -> bool {
        self.endpoints.as_ref().is_some_and(|e| e.set_default_output(id))
    }

    fn remember(&mut self, idle: &str, home: &str, loud: Option<Loudness>) -> bool {
        // Elektrik kesilirse bir sonraki oturum açılışı, program öldürülürse bekçi geri alır.
        let ready = self.undo.write(idle, home, loud) && win::undo_at_next_login(true);
        if ready && !self.guarded {
            self.guarded = win::start_undo_guard();
        }
        if !(ready && self.guarded) {
            self.forget();
            return false;
        }
        true
    }

    fn forget(&mut self) {
        self.undo.clear();
        win::undo_at_next_login(false);
    }

    fn loudness(&mut self, id: &str) -> Option<Loudness> {
        self.endpoints.as_ref()?.loudness(id)
    }

    fn set_loudness(&mut self, id: &str, to: Loudness) {
        if let Some(e) = &self.endpoints {
            e.set_loudness(id, to);
        }
    }

    fn missing_gain(&mut self, id: &str) -> Option<f32> {
        self.endpoints.as_ref()?.missing_gain(id)
    }
}

/// Kablo mikrofonun yoludur: oraya verilen müzik karşı tarafa giderdi.
fn real(all: &[Device]) -> impl Iterator<Item = &Device> {
    all.iter().filter(|d| !d.input && !d.cable)
}

/// Sesin duyulacağı çıkış. `home`, Windows'un asıl çıkışıdır.
pub fn pick_output<'a>(
    all: &'a [Device],
    wanted: Option<&str>,
    home: Option<&str>,
) -> Result<&'a Device, SpeakerProblem> {
    let found = match wanted {
        Some(id) => real(all).find(|d| d.id == id),
        None => {
            let usual = real(all).find(|d| Some(d.id.as_str()) == home);
            usual.or_else(|| real(all).find(|d| !d.digital))
        }
    };
    found.ok_or(SpeakerProblem::OutputMissing)
}

/// Boşta duran çıkış. Yalnızca monitör ve dijital çıkışlar kendiliğinden seçilir: başka bir
/// hoparlör seçilseydi ses iki yerden birden duyulurdu.
pub fn pick_idle<'a>(
    all: &'a [Device],
    wanted: Option<&str>,
    output: &Device,
) -> Result<&'a Device, SpeakerProblem> {
    let idle = match wanted {
        Some(id) => real(all).find(|d| d.id == id).ok_or(SpeakerProblem::IdleMissing)?,
        None => real(all).find(|d| d.digital && d.id != output.id).ok_or(SpeakerProblem::NoIdle)?,
    };
    if idle.id == output.id { Err(SpeakerProblem::Same) } else { Ok(idle) }
}

fn choose<'a>(
    all: &'a [Device],
    setup: &SpeakerSetup,
    home: Option<&str>,
) -> Result<(&'a Device, &'a Device), SpeakerProblem> {
    let output = pick_output(all, setup.output.as_deref(), home)?;
    Ok((pick_idle(all, setup.idle.as_deref(), output)?, output))
}

enum Order {
    Setup(SpeakerSetup),
    /// Gerçek hoparlörün düzeyi, 0..1.
    Level(f32),
    /// Çıkışı bırakmış yol yeniden denesin.
    Again,
    Quit,
}

struct Router<D: Desk> {
    desk: D,
    setup: SpeakerSetup,
    shared: Arc<SpeakerShared>,
    state: Arc<Mutex<SpeakerState>>,
    alarms: Sender<Event>,
    open: Option<Open<D::Session>>,
    number: u32,
    retry_at: Option<Duration>,
    /// Ayar değişene kadar yeniden denenmez.
    gave_up: bool,
    taken_at: Option<Duration>,
}

struct Open<S> {
    session: S,
    number: u32,
    idle: Device,
    output: Device,
    /// Windows'un asıl çıkışı. Değiştirildiyse boş çıkışın eski düzeyi de tutulur.
    home: Option<String>,
    switched: Option<Option<Loudness>>,
    captures: Pulse,
    plays: Pulse,
    check_at: Duration,
}

impl<D: Desk> Router<D> {
    fn obey(&mut self, order: Order) {
        match order {
            Order::Setup(setup) if setup != self.setup => {
                self.close(true);
                self.setup = setup;
                (self.retry_at, self.gave_up, self.taken_at) = (None, false, None);
                self.say(if self.setup.on { SpeakerState::Starting } else { SpeakerState::Off });
            }
            Order::Level(level) => {
                if let Some(open) = &self.open {
                    self.desk.set_loudness(&open.output.id, Loudness::open(level));
                }
            }
            Order::Again => (self.retry_at, self.gave_up, self.taken_at) = (None, false, None),
            Order::Setup(_) | Order::Quit => {}
        }
    }

    fn broken(&mut self, number: u32, why: String, now: Duration) {
        if self.open.as_ref().is_some_and(|o| o.number == number) {
            self.fail(SpeakerProblem::Device(Problem::Failed(why)), now);
        }
    }

    /// Önce çıkış geri alınır, sonra aygıtlar kapanır: arada ses boşluğu kalmasın.
    fn close(&mut self, give_back: bool) {
        let Some(open) = self.open.take() else { return };
        if let Some(loud) = open.switched {
            if give_back {
                let home = open.home.as_deref().unwrap_or(&open.output.id);
                if !self.desk.set_default_output(home) {
                    // Eski çıkış çekilmişse ses, duyulduğu yere döner.
                    self.desk.set_default_output(&open.output.id);
                }
            }
            if let Some(loud) = loud {
                self.desk.set_loudness(&open.idle.id, loud);
            }
            // Geri alınamadıysa kayıt kalır; bekçi ya da sonraki açılış yeniden dener.
            if self.desk.default_output().as_deref() != Some(&open.idle.id) {
                self.desk.forget();
            }
        }
        self.shared.set_level(1.0);
        drop(open.session);
    }

    fn fail(&mut self, problem: SpeakerProblem, now: Duration) {
        self.close(true);
        self.retry_at = Some(now + SECOND);
        self.say(SpeakerState::Waiting(problem));
    }

    fn give_up(&mut self, problem: SpeakerProblem) {
        self.gave_up = true;
        self.say(SpeakerState::Waiting(problem));
    }

    fn tick(&mut self, now: Duration) {
        if !self.setup.on || self.gave_up {
            return;
        }
        if self.open.is_some() {
            return self.watch(now);
        }
        if self.retry_at.is_some_and(|at| now < at) {
            return;
        }
        if let Err(problem) = self.connect(now) {
            self.fail(problem, now);
        }
    }

    fn connect(&mut self, now: Duration) -> Result<(), SpeakerProblem> {
        let all = guard(|| self.desk.list()).map_err(SpeakerProblem::Device)?;
        let home = self.desk.default_output();
        let (idle, output) = choose(&all, &self.setup, home.as_deref())?;
        self.number += 1;
        let alarm = Alarm::new(self.alarms.clone(), self.number);
        let (captures, plays) = self.shared.activity();
        let session = guard(|| self.desk.open(idle, output, &self.shared, alarm))
            .map_err(SpeakerProblem::Device)?;
        self.open = Some(Open {
            session,
            number: self.number,
            idle: idle.clone(),
            output: output.clone(),
            home,
            switched: None,
            captures: Pulse::new(captures, now),
            plays: Pulse::new(plays, now),
            check_at: now + SECOND,
        });
        Ok(())
    }

    fn watch(&mut self, now: Duration) {
        let Some(open) = &mut self.open else { return };
        let (captures, plays) = self.shared.activity();
        let no_input = open.captures.stopped(captures, now);
        let no_output = open.plays.stopped(plays, now);
        if no_input || no_output {
            let name = if no_input { &open.idle.name } else { &open.output.name };
            let problem = SpeakerProblem::Device(Problem::Silent(name.clone()));
            return self.fail(problem, now);
        }
        // Yol çalışmadan Windows'a dokunulmaz.
        if !(open.captures.started && open.plays.started) {
            return;
        }
        let default = self.desk.default_output();
        if open.switched.is_none() {
            let home = open.home.as_deref().unwrap_or(&open.output.id);
            if default.as_deref() != Some(&open.idle.id) {
                let loud = self.desk.loudness(&open.idle.id);
                if !self.desk.remember(&open.idle.id, home, loud) {
                    self.close(true);
                    return self.give_up(SpeakerProblem::NoUndo);
                }
                // Ses, değişmeden önceki kadar yüksek çıksın diye boş çıkış tam açılır.
                open.switched = Some(loud);
                self.desk.set_loudness(&open.idle.id, Loudness::open(1.0));
                if !self.desk.set_default_output(&open.idle.id) {
                    self.close(true);
                    return self.give_up(SpeakerProblem::NotSwitched);
                }
            } else {
                // Kullanıcı bu çıkışı zaten kendisi seçmiş; geri alınacak bir şey yok.
                open.home = None;
                open.switched = Some(None);
            }
        } else if default.as_deref() != Some(&open.idle.id) {
            return self.taken(now);
        }
        let Some(open) = &mut self.open else { return };
        if let Some(gain) = self.desk.missing_gain(&open.idle.id) {
            self.shared.set_level(gain);
        }
        let level = self.desk.loudness(&open.output.id).map(|l| l.level);
        let state =
            SpeakerState::Running { idle: open.idle.clone(), output: open.output.clone(), level };
        if now >= open.check_at {
            open.check_at = now + SECOND;
            let (home, ids) = (open.home.clone(), [open.idle.id.clone(), open.output.id.clone()]);
            // Seçilen aygıt sonradan takıldıysa ona geçilir.
            if let Ok(all) = guard(|| self.desk.list())
                && let Ok((idle, output)) = choose(&all, &self.setup, home.as_deref())
                && ids != [idle.id.clone(), output.id.clone()]
            {
                self.close(true);
                return self.say(SpeakerState::Starting);
            }
        }
        self.say(state);
    }

    /// Windows'un çıkışı artık bizim seçtiğimiz değil. Kulaklık takılınca da böyle olur; o
    /// zaman yeni çıkışa taşınılır. Hoparlörü kullanıcı seçtiyse ya da biri çıkışı durmadan
    /// geri alıyorsa bırakılır.
    fn taken(&mut self, now: Duration) {
        self.close(false);
        let again = self.taken_at.is_some_and(|at| now - at < QUARREL);
        self.taken_at = Some(now);
        if self.setup.output.is_some() || again {
            return self.give_up(SpeakerProblem::Taken);
        }
        self.retry_at = None;
        self.say(SpeakerState::Starting);
    }

    fn say(&self, state: SpeakerState) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }

    fn run(mut self, orders: Receiver<Order>, alarms: Receiver<Event>) {
        let start = Instant::now();
        loop {
            while let Ok(event) = alarms.try_recv() {
                if let Event::Broken(number, why) = event {
                    self.broken(number, why, start.elapsed());
                }
            }
            self.tick(start.elapsed());
            let pause = if self.setup.on && !self.gave_up { TICK } else { SECOND };
            match orders.recv_timeout(pause) {
                Ok(Order::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(order) => self.obey(order),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        self.close(true);
    }
}

/// Bırakılınca Windows'un ses çıkışı eski hâline döner.
pub struct Route {
    orders: Sender<Order>,
    shared: Arc<SpeakerShared>,
    state: Arc<Mutex<SpeakerState>>,
    thread: Option<JoinHandle<()>>,
}

impl Route {
    pub fn start(setup: SpeakerSetup, tune: &SpeakerTune, undo: Undo) -> Route {
        let (orders, inbox) = channel();
        let (alarms, rings) = channel();
        let shared = Arc::new(SpeakerShared::new(tune));
        let state = Arc::new(Mutex::new(SpeakerState::Off));
        let thread = std::thread::spawn({
            let (shared, state) = (shared.clone(), state.clone());
            move || {
                // Yarıda kalmış bir değişiklik varsa önce o geri alınır.
                undo.repair();
                let desk = Windows { endpoints: Endpoints::new(), undo, guarded: false };
                router(desk, shared, state, alarms, setup).run(inbox, rings);
            }
        });
        Route { orders, shared, state, thread: Some(thread) }
    }

    pub fn set_tune(&self, t: &SpeakerTune) {
        self.shared.set(t);
    }

    pub fn set_setup(&self, s: SpeakerSetup) {
        let _ = self.orders.send(Order::Setup(s));
    }

    /// Gerçek hoparlörün düzeyi, 0..1.
    pub fn set_level(&self, level: f32) {
        let _ = self.orders.send(Order::Level(level));
    }

    pub fn again(&self) {
        let _ = self.orders.send(Order::Again);
    }

    pub fn state(&self) -> SpeakerState {
        if self.thread.as_ref().is_none_or(|t| t.is_finished()) {
            return SpeakerState::Waiting(SpeakerProblem::Device(Problem::Failed(
                t("ses yöneticisi durdu", "the audio manager stopped").into(),
            )));
        }
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Çıkan sesin en yüksek değeri ve eklenen gecikme, ms.
    pub fn meters(&self) -> (f32, f32) {
        self.shared.meters()
    }
}

fn router<D: Desk>(
    desk: D,
    shared: Arc<SpeakerShared>,
    state: Arc<Mutex<SpeakerState>>,
    alarms: Sender<Event>,
    setup: SpeakerSetup,
) -> Router<D> {
    Router {
        desk,
        setup,
        shared,
        state,
        alarms,
        open: None,
        number: 0,
        retry_at: None,
        gave_up: false,
        taken_at: None,
    }
}

impl Drop for Route {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::speaker::START;

    /// Boş çıkışın eski hâli: kısık ve sessiz.
    const QUIET: Loudness = Loudness { level: 0.4, muted: true };

    fn device(id: &str, digital: bool, cable: bool) -> Device {
        Device { id: id.into(), name: id.into(), input: false, default: false, cable, digital }
    }

    fn outputs() -> Vec<Device> {
        vec![
            device("monitör", true, false),
            device("kablo", false, true),
            device("hoparlör", false, false),
        ]
    }

    #[derive(Default)]
    struct Fake {
        all: Vec<Device>,
        default: String,
        undo: Option<Saved>,
        /// Windows'un her değişikliği ve o an kaydın diskte olup olmadığı.
        changes: Vec<(String, bool)>,
        stuck: bool,
        no_disk: bool,
        broken: bool,
        levels: std::collections::BTreeMap<String, Loudness>,
    }

    impl Desk for Fake {
        type Session = ();
        fn list(&mut self) -> Result<Vec<Device>, Problem> {
            Ok(self.all.clone())
        }
        fn open(
            &mut self,
            _: &Device,
            _: &Device,
            _: &Arc<SpeakerShared>,
            _: Alarm,
        ) -> Result<(), Problem> {
            if self.broken { Err(Problem::UnsupportedFormat) } else { Ok(()) }
        }
        fn default_output(&mut self) -> Option<String> {
            Some(self.default.clone())
        }
        fn set_default_output(&mut self, id: &str) -> bool {
            if self.stuck || !self.all.iter().any(|d| d.id == id) {
                return false;
            }
            self.changes.push((id.into(), self.undo.is_some()));
            self.default = id.into();
            true
        }
        fn remember(&mut self, idle: &str, home: &str, loud: Option<Loudness>) -> bool {
            if !self.no_disk {
                self.undo = Some(Saved { idle: idle.into(), home: home.into(), loud });
            }
            !self.no_disk
        }
        fn forget(&mut self) {
            self.undo = None;
        }
        fn loudness(&mut self, id: &str) -> Option<Loudness> {
            Some(*self.levels.get(id).unwrap_or(&QUIET))
        }
        fn set_loudness(&mut self, id: &str, to: Loudness) {
            self.levels.insert(id.into(), to);
        }
        fn missing_gain(&mut self, _: &str) -> Option<f32> {
            Some(0.5)
        }
    }

    struct Bench {
        router: Router<Fake>,
        now: Duration,
        _alarms: Receiver<Event>,
    }

    impl Bench {
        fn new(fake: Fake, setup: SpeakerSetup) -> Self {
            let (alarms, rings) = channel();
            let shared = Arc::new(SpeakerShared::new(&START));
            let state = Arc::new(Mutex::new(SpeakerState::Off));
            let router = router(fake, shared, state, alarms, setup);
            Bench { router, now: Duration::ZERO, _alarms: rings }
        }

        fn usual() -> Self {
            let fake = Fake { all: outputs(), default: "hoparlör".into(), ..Fake::default() };
            Self::new(fake, SpeakerSetup { on: true, ..SpeakerSetup::default() })
        }

        /// Ses akarken `n` bakış.
        fn run(&mut self, n: usize) {
            for _ in 0..n {
                self.router.shared.captured();
                self.router.shared.played(0.1);
                self.router.tick(self.now);
                self.now += TICK;
            }
        }

        fn state(&self) -> SpeakerState {
            self.router.state.lock().unwrap().clone()
        }

        fn running_on(&self) -> Option<String> {
            match self.state() {
                SpeakerState::Running { output, .. } => Some(output.id),
                _ => None,
            }
        }
    }

    #[test]
    fn the_output_is_changed_only_after_the_way_works_and_is_given_back() {
        let mut b = Bench::usual();
        // Açıldı ama henüz ses akmıyor.
        for _ in 0..10 {
            b.router.tick(b.now);
            b.now += TICK;
        }
        assert!(b.router.desk.changes.is_empty());
        b.run(5);
        assert_eq!(b.running_on().as_deref(), Some("hoparlör"));
        assert_eq!(b.router.desk.default, "monitör");
        let saved = Saved { idle: "monitör".into(), home: "hoparlör".into(), loud: Some(QUIET) };
        assert_eq!(b.router.desk.undo, Some(saved));
        assert_eq!(b.router.shared.level(), 0.5);
        assert_eq!(b.router.desk.levels["monitör"], Loudness::open(1.0));

        b.router.obey(Order::Setup(SpeakerSetup::default()));
        assert_eq!(b.state(), SpeakerState::Off);
        assert_eq!(b.router.desk.default, "hoparlör");
        assert_eq!(b.router.desk.undo, None);
        assert_eq!(b.router.desk.levels["monitör"], QUIET);
        // Geri alma kaydı, her değişiklik sırasında diskteydi.
        assert!(b.router.desk.changes.iter().all(|(_, saved)| *saved));
    }

    #[test]
    fn without_a_record_nothing_is_changed() {
        let mut b = Bench::usual();
        b.router.desk.no_disk = true;
        b.run(50);
        assert_eq!(b.state(), SpeakerState::Waiting(SpeakerProblem::NoUndo));
        assert!(b.router.desk.changes.is_empty());
    }

    #[test]
    fn a_refusing_windows_is_left_alone() {
        let mut b = Bench::usual();
        b.router.desk.stuck = true;
        b.run(50);
        assert_eq!(b.state(), SpeakerState::Waiting(SpeakerProblem::NotSwitched));
        assert_eq!(b.router.desk.default, "hoparlör");
        assert_eq!(b.router.desk.undo, None);
    }

    #[test]
    fn a_stopped_sound_gives_the_output_back() {
        let mut b = Bench::usual();
        b.run(5);
        b.now += SECOND * 2;
        b.router.tick(b.now);
        assert!(matches!(
            b.state(),
            SpeakerState::Waiting(SpeakerProblem::Device(Problem::Silent(_)))
        ));
        assert_eq!(b.router.desk.default, "hoparlör");
        // Kendiliğinden toparlanır.
        b.now += SECOND;
        b.run(5);
        assert!(b.running_on().is_some());
    }

    #[test]
    fn plugging_headphones_in_moves_the_sound_there() {
        let mut b = Bench::usual();
        b.run(5);
        b.router.desk.all.push(device("kulaklık", false, false));
        b.router.desk.default = "kulaklık".into();
        b.run(5);
        assert_eq!(b.running_on().as_deref(), Some("kulaklık"));
        b.router.close(true);
        assert_eq!(b.router.desk.default, "kulaklık");
    }

    #[test]
    fn another_program_wins_the_quarrel() {
        let mut b = Bench::usual();
        for _ in 0..2 {
            b.run(5);
            b.router.desk.default = "hoparlör".into();
        }
        b.run(20);
        assert_eq!(b.state(), SpeakerState::Waiting(SpeakerProblem::Taken));
        assert_eq!(b.router.desk.default, "hoparlör");
        assert_eq!(b.router.desk.undo, None);
    }

    #[test]
    fn a_lost_speaker_does_not_leave_the_computer_silent() {
        let mut b = Bench::usual();
        b.router.desk.all.push(device("kulaklık", false, false));
        b.router.setup.output = Some("kulaklık".into());
        b.run(5);
        // Asıl çıkış çekildi: ses, duyulduğu yere döner.
        b.router.desk.all.retain(|d| d.id != "hoparlör");
        b.router.close(true);
        assert_eq!(b.router.desk.default, "kulaklık");
    }

    #[test]
    fn a_broken_output_is_tried_again() {
        let mut b = Bench::usual();
        b.router.desk.broken = true;
        b.run(5);
        let problem = SpeakerProblem::Device(Problem::UnsupportedFormat);
        assert_eq!(b.state(), SpeakerState::Waiting(problem));
        b.router.desk.broken = false;
        b.run(30);
        assert!(b.running_on().is_some());
    }

    #[test]
    fn the_cable_is_never_used_and_speakers_are_not_picked_by_themselves() {
        let setup = SpeakerSetup::default();
        let all = outputs();
        let (idle, output) = choose(&all, &setup, Some("hoparlör")).unwrap();
        assert_eq!((&*idle.id, &*output.id), ("monitör", "hoparlör"));
        let (_, output) = choose(&all, &setup, Some("kablo")).unwrap();
        assert_eq!(output.id, "hoparlör");

        let two = [device("a", false, false), device("b", false, false), all[1].clone()];
        assert_eq!(choose(&two, &setup, Some("a")), Err(SpeakerProblem::NoIdle));
        let pick = |idle: &str| SpeakerSetup { idle: Some(idle.into()), ..setup.clone() };
        assert!(choose(&two, &pick("b"), Some("a")).is_ok());
        assert_eq!(choose(&two, &pick("a"), Some("a")), Err(SpeakerProblem::Same));
        assert_eq!(choose(&two, &pick("kablo"), Some("a")), Err(SpeakerProblem::IdleMissing));
    }

    #[test]
    fn the_record_survives_on_disk() {
        let dir = std::env::temp_dir().join(format!("rst-geri-al-{}", std::process::id()));
        let undo = Undo::beside(&dir.join("ayar.toml"));
        assert_eq!(undo.read(), None);
        for loud in [Some(Loudness { level: 0.37, muted: true }), None] {
            assert!(undo.write("wasapi:{a}", "wasapi:{b}", loud));
            let saved = Saved { idle: "wasapi:{a}".into(), home: "wasapi:{b}".into(), loud };
            assert_eq!(undo.read(), Some(saved));
        }
        // Bozuk düzey yok sayılır, çıkış yine geri alınır.
        for bad in ["NaN false", "7 false", "0.5", "x y"] {
            std::fs::write(&undo.0, format!("a\nb\n{bad}\n")).unwrap();
            assert_eq!(undo.read().unwrap().loud, None, "{bad}");
        }
        undo.clear();
        assert_eq!(undo.read(), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
