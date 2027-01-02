//! Canlı sesin yöneticisi: aygıtları ayrı bir iş parçacığında açar, izler ve kopunca
//! yeniden kurar. Pencere hiçbir zaman aygıt beklemez.

use super::devices::{Device, Problem, Setup, pick, pick_monitor};
use super::shared::{Delays, Meters, Shared};
use super::stream::System;
use crate::dsp::engine::Params;
use crate::dsp::microphone::MicTune;
use crate::lang::t;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_secs(1);
const TICK: Duration = Duration::from_millis(250);
/// Bazı kablosuz mikrofonlar ilk sesi geç verir.
const FIRST_SOUND: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Starting,
    /// Ses gerçekten akıyor. `monitor`, "kendimi duy" açık ve çalışıyorsa çıkışının adıdır.
    Running {
        microphone: String,
        output: String,
        monitor: Option<String>,
    },
    /// Kullanıcı susturdu; mikrofon kapalıdır.
    Muted,
    Waiting(Problem),
}

pub enum Event {
    Setup(Setup),
    /// Kopan açılışın numarası ve sistemin verdiği neden.
    Broken(u32, String),
    Quit,
}

/// Aygıt koptuğunda çalınır.
#[derive(Clone)]
pub struct Alarm {
    events: Sender<Event>,
    /// Her açılışın numarası ayrıdır: kapanmış bir çıkışın geç kalan haberi yenisini
    /// kapatmasın.
    number: u32,
}

impl Alarm {
    pub(super) fn new(events: Sender<Event>, number: u32) -> Self {
        Alarm { events, number }
    }

    /// Kimsenin duymadığı alarm.
    pub(super) fn unheard() -> Self {
        Alarm { events: channel().0, number: 0 }
    }

    pub fn ring(&self, why: String) {
        let _ = self.events.send(Event::Broken(self.number, why));
    }
}

/// Aygıtları açan parça. Testlerde sahtesi kullanılır.
pub trait Backend {
    /// Bırakılınca aygıtlar kapanır.
    type Session;
    fn list(&mut self) -> Result<Vec<Device>, Problem>;
    fn open(
        &mut self,
        microphone: &Device,
        output: &Device,
        shared: &Arc<Shared>,
        alarm: Alarm,
    ) -> Result<Self::Session, Problem>;
    /// "Kendimi duy" çıkışını açar, `None` ise kapatır. Asıl sese dokunmaz.
    fn monitor(
        &mut self,
        session: &mut Self::Session,
        output: Option<&Device>,
        alarm: Alarm,
    ) -> Result<(), Problem>;
}

struct Manager<B: Backend> {
    backend: B,
    setup: Setup,
    shared: Arc<Shared>,
    state: Arc<Mutex<State>>,
    events: Sender<Event>,
    open: Option<Open<B::Session>>,
    /// Son açılışın numarası.
    number: u32,
    /// `None`: hemen dene.
    retry_at: Option<Duration>,
    /// Açılıp ses vermediği için kapatılan aygıtın adı; ses gelene kadar söylenir.
    silent: Option<String>,
}

struct Open<S> {
    session: S,
    number: u32,
    microphone: Device,
    output: Device,
    monitor: Option<Listening>,
    captures: Pulse,
    plays: Pulse,
    /// Aygıt listesine yeniden bakılacak an.
    check_at: Duration,
}

/// Açık dinleme çıkışı.
struct Listening {
    number: u32,
    device: Device,
    plays: Pulse,
}

/// Bir aygıtın hâlâ çalışıp çalışmadığı.
pub(super) struct Pulse {
    calls: u32,
    at: Duration,
    /// Açıldığından beri hiç çağırdı mı.
    pub(super) started: bool,
}

impl Pulse {
    pub(super) fn new(calls: u32, now: Duration) -> Self {
        Pulse { calls, at: now, started: false }
    }

    /// Ses durduysa `true`.
    pub(super) fn stopped(&mut self, calls: u32, now: Duration) -> bool {
        if calls != self.calls {
            *self = Pulse { calls, at: now, started: true };
        }
        now - self.at >= if self.started { SECOND } else { FIRST_SOUND }
    }
}

/// `cpal`, tarama sırasında bir aygıt kaybolursa hata dönmek yerine çökebiliyor. Çökme
/// yöneticiyi bitirmesin, sıradan bir hata gibi yeniden denensin.
pub(super) fn guard<T>(f: impl FnOnce() -> Result<T, Problem>) -> Result<T, Problem> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        Err(Problem::Failed(
            t("ses sürücüsü yanıt vermedi", "the audio driver did not respond").into(),
        ))
    })
}

impl<B: Backend> Manager<B> {
    fn new(
        backend: B,
        setup: Setup,
        shared: Arc<Shared>,
        state: Arc<Mutex<State>>,
        events: Sender<Event>,
    ) -> Self {
        Manager {
            backend,
            setup,
            shared,
            state,
            events,
            open: None,
            number: 0,
            retry_at: None,
            silent: None,
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Setup(setup) => {
                let old = std::mem::replace(&mut self.setup, setup);
                let same = (&old.microphone, &old.output, old.muted)
                    == (&self.setup.microphone, &self.setup.output, self.setup.muted);
                match &mut self.open {
                    // Yalnızca "kendimi duy" değiştiyse asıl ses kesilmez.
                    Some(open) if same => open.check_at = Duration::ZERO,
                    _ if same => {}
                    _ => {
                        self.open = None;
                        self.retry_at = None;
                        self.silent = None;
                        // Mikrofon yukarıda kapandı; "kapalı" ancak şimdi doğrudur.
                        self.say(if self.setup.muted { State::Muted } else { State::Starting });
                    }
                }
            }
            Event::Broken(number, why) => match &mut self.open {
                Some(open) if open.number == number => {
                    self.open = None;
                    self.silent = None;
                    self.say(State::Waiting(Problem::Failed(why)));
                }
                Some(open) if open.monitor.as_ref().is_some_and(|m| m.number == number) => {
                    self.listen(None, Duration::ZERO);
                    self.tell();
                }
                _ => {}
            },
            Event::Quit => {}
        }
    }

    /// `now` başlangıçtan beri geçen süredir. Saniyede birkaç kez çağrılır.
    fn tick(&mut self, now: Duration) {
        if self.setup.muted {
            return self.say(State::Muted);
        }
        if let Some(open) = &mut self.open {
            let (captures, plays) = self.shared.activity();
            // İkisine de bakılır; biri ötekinin saatini geciktirmesin.
            let no_input = open.captures.stopped(captures, now);
            let no_output = open.plays.stopped(plays, now);
            if no_input || no_output {
                let device = if no_input { &open.microphone } else { &open.output };
                self.silent = Some(device.name.clone());
            } else {
                // Donan dinleme çıkışı kapanır, bir sonraki bakışta yeniden açılır.
                let heard = self.shared.listens();
                if open.monitor.as_mut().is_some_and(|m| m.plays.stopped(heard, now)) {
                    self.listen(None, now);
                    return self.tell();
                }
                if now < open.check_at || self.still_right(now) {
                    return self.tell();
                }
            }
            self.open = None;
        } else if self.retry_at.is_some_and(|at| now < at) {
            return;
        }
        self.retry_at = Some(now + SECOND);
        match self.connect(now) {
            Ok(()) => self.tell(),
            Err(problem) => {
                self.silent = None;
                self.say(State::Waiting(problem));
            }
        }
    }

    /// Açık aygıtlar hâlâ seçilecek aygıtlar mı. Öyleyse dinleme çıkışını da günceller.
    fn still_right(&mut self, now: Duration) -> bool {
        let Some(open) = &mut self.open else { return false };
        open.check_at = now + SECOND;
        // Okunamayan liste çalışan sesi kesmez.
        let Ok(all) = guard(|| self.backend.list()) else { return true };
        if let Ok((microphone, output)) = pick(&all, &self.setup)
            && (&microphone.id, &output.id) != (&open.microphone.id, &open.output.id)
        {
            return false;
        }
        self.listen(Some(&all), now);
        true
    }

    fn connect(&mut self, now: Duration) -> Result<(), Problem> {
        let all = guard(|| self.backend.list())?;
        let (microphone, output) = pick(&all, &self.setup)?;
        let alarm = self.alarm();
        let number = alarm.number;
        let (captures, plays) = self.shared.activity();
        let session = guard(|| self.backend.open(microphone, output, &self.shared, alarm))?;
        self.open = Some(Open {
            session,
            number,
            microphone: microphone.clone(),
            output: output.clone(),
            monitor: None,
            captures: Pulse::new(captures, now),
            plays: Pulse::new(plays, now),
            check_at: now + SECOND,
        });
        self.listen(Some(&all), now);
        Ok(())
    }

    /// Dinleme çıkışını ayara ve takılı aygıtlara uydurur. Açılamazsa bir sonraki bakışta
    /// yeniden denenir. `None` kapatır.
    fn listen(&mut self, all: Option<&[Device]>, now: Duration) {
        let alarm = self.alarm();
        let Some(open) = &mut self.open else { return };
        let wanted = all
            .filter(|_| self.setup.monitor)
            .and_then(|all| pick_monitor(all, &self.setup))
            // Aynı aygıtta ses iki kez duyulurdu.
            .filter(|d| d.id != open.output.id);
        if wanted.map(|d| &d.id) != open.monitor.as_ref().map(|m| &m.device.id) {
            let (number, heard) = (alarm.number, self.shared.listens());
            let done = guard(|| self.backend.monitor(&mut open.session, wanted, alarm));
            open.monitor = wanted.filter(|_| done.is_ok()).map(|d| Listening {
                number,
                device: d.clone(),
                plays: Pulse::new(heard, now),
            });
        }
    }

    /// Açık oturumun durumunu yazar. Açılmış olmak yetmez, iki uçtan da ses geçmelidir.
    fn tell(&mut self) {
        let Some(open) = &self.open else { return };
        let state = if open.captures.started && open.plays.started {
            self.silent = None;
            State::Running {
                microphone: open.microphone.name.clone(),
                output: open.output.name.clone(),
                monitor: open.monitor.as_ref().map(|m| m.device.name.clone()),
            }
        } else if let Some(name) = &self.silent {
            State::Waiting(Problem::Silent(name.clone()))
        } else {
            State::Starting
        };
        self.say(state);
    }

    fn alarm(&mut self) -> Alarm {
        self.number += 1;
        Alarm { events: self.events.clone(), number: self.number }
    }

    fn say(&self, state: State) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }

    fn run(mut self, inbox: Receiver<Event>) {
        let start = Instant::now();
        loop {
            self.tick(start.elapsed());
            match inbox.recv_timeout(TICK) {
                Ok(Event::Quit) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(event) => self.handle(event),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

/// Bırakılınca ses durur ve mikrofon serbest kalır.
pub struct Live {
    events: Sender<Event>,
    shared: Arc<Shared>,
    state: Arc<Mutex<State>>,
    thread: Option<JoinHandle<()>>,
}

impl Live {
    /// Hemen döner; aygıtlar arka planda açılır.
    pub fn start(setup: Setup, params: Params, microphone: &MicTune) -> Live {
        let live = Self::with(System, setup, params);
        live.set_microphone(microphone);
        live
    }

    fn with(backend: impl Backend + Send + 'static, setup: Setup, params: Params) -> Live {
        let (events, inbox) = channel();
        let shared = Arc::new(Shared::new(params));
        let state = Arc::new(Mutex::new(State::Starting));
        let thread = std::thread::spawn({
            let (shared, state, events) = (shared.clone(), state.clone(), events.clone());
            move || Manager::new(backend, setup, shared, state, events).run(inbox)
        });
        Live { events, shared, state, thread: Some(thread) }
    }

    pub fn set_params(&self, p: Params) {
        self.shared.set(p);
    }

    pub fn set_microphone(&self, t: &MicTune) {
        self.shared.set_microphone(t);
    }

    pub fn set_setup(&self, s: Setup) {
        let _ = self.events.send(Event::Setup(s));
    }

    pub fn state(&self) -> State {
        if self.thread.as_ref().is_none_or(|t| t.is_finished()) {
            return State::Waiting(Problem::Failed(
                t("ses yöneticisi durdu", "the audio manager stopped").into(),
            ));
        }
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn meters(&self) -> Meters {
        self.shared.meters()
    }

    pub fn delays(&self) -> Option<Delays> {
        self.shared.delays()
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.events.send(Event::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::PRESETS;

    /// Sahte bilgisayar: takılı aygıtlar ve yapılanların kaydı.
    #[derive(Default)]
    struct World {
        devices: Vec<Device>,
        tries: usize,
        opened: Vec<(String, String)>,
        alarm: Option<Alarm>,
        /// Aygıtlara her bakışta çöker.
        broken: bool,
        /// Dinleme çıkışında yapılan her değişiklik.
        monitors: Vec<Option<String>>,
        monitor_alarm: Option<Alarm>,
        /// Açık oturumlar bunun birer kopyasını tutar.
        alive: Arc<()>,
    }

    impl World {
        fn sessions(&self) -> usize {
            Arc::strong_count(&self.alive) - 1
        }
    }

    #[derive(Clone)]
    struct Fake(Arc<Mutex<World>>);

    impl Backend for Fake {
        type Session = Arc<()>;

        fn list(&mut self) -> Result<Vec<Device>, Problem> {
            let mut w = self.0.lock().unwrap();
            w.tries += 1;
            if w.broken {
                drop(w);
                panic!("sürücü tarama sırasında kayboldu");
            }
            Ok(w.devices.clone())
        }

        fn open(
            &mut self,
            microphone: &Device,
            output: &Device,
            _shared: &Arc<Shared>,
            alarm: Alarm,
        ) -> Result<Arc<()>, Problem> {
            let mut w = self.0.lock().unwrap();
            assert_eq!(w.sessions(), 0, "eski oturum kapanmadan yenisi açıldı");
            w.opened.push((microphone.name.clone(), output.name.clone()));
            w.alarm = Some(alarm);
            Ok(w.alive.clone())
        }

        fn monitor(
            &mut self,
            _session: &mut Arc<()>,
            output: Option<&Device>,
            alarm: Alarm,
        ) -> Result<(), Problem> {
            let mut w = self.0.lock().unwrap();
            w.monitors.push(output.map(|d| d.name.clone()));
            w.monitor_alarm = Some(alarm);
            Ok(())
        }
    }

    fn device(name: &str, input: bool, default: bool) -> Device {
        let cable = name.starts_with("CABLE");
        Device { id: name.into(), name: name.into(), input, default, cable, digital: false }
    }

    fn devices() -> Vec<Device> {
        vec![
            device("CABLE Input", false, false),
            device("Masa", true, true),
            device("Kulaklık", true, false),
            device("Hoparlör", false, true),
            device("Ekran", false, false),
        ]
    }

    struct Test {
        world: Arc<Mutex<World>>,
        manager: Manager<Fake>,
        inbox: Receiver<Event>,
        now: Duration,
        /// Aygıtlar ses alıp veriyor mu.
        sound: bool,
        /// Dinleme çıkışı ses istiyor mu.
        listens: bool,
    }

    impl Test {
        fn new(setup: Setup) -> Self {
            let world = Arc::new(Mutex::new(World { devices: devices(), ..World::default() }));
            let (events, inbox) = channel();
            let shared = Arc::new(Shared::new(Params::from_preset(&PRESETS[0], false)));
            let state = Arc::new(Mutex::new(State::Starting));
            let manager = Manager::new(Fake(world.clone()), setup, shared, state, events);
            Test { world, manager, inbox, now: Duration::ZERO, sound: true, listens: true }
        }

        fn run(&mut self, time: Duration) {
            let end = self.now + time;
            while self.now < end {
                if self.sound {
                    self.manager.shared.saw_input(0.1);
                    self.manager.shared.saw_output(0.1);
                }
                if self.listens {
                    self.manager.shared.saw_monitor();
                }
                while let Ok(e) = self.inbox.try_recv() {
                    self.manager.handle(e);
                }
                self.manager.tick(self.now);
                self.now += TICK;
            }
        }

        fn state(&self) -> State {
            self.manager.state.lock().unwrap().clone()
        }

        fn microphone(&self) -> Option<String> {
            match self.state() {
                State::Running { microphone, .. } => Some(microphone),
                _ => None,
            }
        }

        fn unplug(&mut self, name: &str) {
            self.world.lock().unwrap().devices.retain(|d| d.name != name);
            self.ring();
        }

        fn ring(&self) {
            if let Some(alarm) = &self.world.lock().unwrap().alarm {
                alarm.ring("çekildi".into());
            }
        }
    }

    #[test]
    fn a_silent_device_is_never_called_running() {
        let mut t = Test::new(Setup::default());
        t.sound = false;
        t.run(4 * SECOND);
        assert_eq!(t.state(), State::Starting);
        t.run(2 * SECOND);
        for _ in 0..100 {
            assert_eq!(t.state(), State::Waiting(Problem::Silent("Masa".into())));
            t.run(TICK);
        }
        t.sound = true;
        t.run(2 * SECOND);
        assert_eq!(t.microphone().as_deref(), Some("Masa"));
        // Yalnızca çıkış susarsa onun adı söylenir.
        t.sound = false;
        for _ in 0..8 {
            t.manager.shared.saw_input(0.1);
            t.run(TICK);
        }
        assert_eq!(t.state(), State::Waiting(Problem::Silent("CABLE Input".into())));
    }

    #[test]
    fn a_crashing_driver_does_not_end_the_program() {
        let mut t = Test::new(Setup::default());
        t.world.lock().unwrap().broken = true;
        t.run(3 * SECOND);
        assert!(matches!(t.state(), State::Waiting(Problem::Failed(_))), "{:?}", t.state());
        t.world.lock().unwrap().broken = false;
        t.run(2 * SECOND);
        assert!(t.microphone().is_some());
        // Çalışırken listenin okunamaması sesi kesmez.
        t.world.lock().unwrap().broken = true;
        t.run(3 * SECOND);
        assert!(t.microphone().is_some());
        assert_eq!(t.world.lock().unwrap().opened.len(), 1);
    }

    #[test]
    fn a_dead_manager_is_not_called_running() {
        let (events, _inbox) = channel();
        let running = State::Running { microphone: "a".into(), output: "b".into(), monitor: None };
        let thread = std::thread::spawn(|| {});
        while !thread.is_finished() {
            std::thread::yield_now();
        }
        let live = Live {
            events,
            shared: Arc::default(),
            state: Arc::new(Mutex::new(running)),
            thread: Some(thread),
        };
        assert!(matches!(live.state(), State::Waiting(Problem::Failed(_))));
    }

    fn only(name: &str) -> Setup {
        Setup { microphone: Some(name.into()), ..Setup::default() }
    }

    #[test]
    fn comes_back_after_unplugging() {
        let mut t = Test::new(only("Masa"));
        t.run(SECOND);
        let running = State::Running {
            microphone: "Masa".into(),
            output: "CABLE Input".into(),
            monitor: None,
        };
        assert_eq!(t.state(), running);
        t.unplug("Masa");
        t.run(5 * SECOND);
        assert_eq!(t.state(), State::Waiting(Problem::MicrophoneMissing));
        assert_eq!(t.world.lock().unwrap().sessions(), 0, "kopan aygıt açık kaldı");
        t.world.lock().unwrap().devices = devices();
        t.run(2 * SECOND);
        assert_eq!(t.state(), running);
    }

    #[test]
    fn retries_once_a_second() {
        let mut t = Test::new(only("yok"));
        t.run(10 * SECOND);
        let tries = t.world.lock().unwrap().tries;
        assert!((9..=11).contains(&tries), "{tries}");
    }

    #[test]
    fn a_broken_device_is_not_hammered() {
        let mut t = Test::new(Setup::default());
        for _ in 0..40 {
            t.run(TICK);
            t.ring();
        }
        let opened = t.world.lock().unwrap().opened.len();
        assert!((5..=11).contains(&opened), "{opened}");
    }

    #[test]
    fn an_old_alarm_is_ignored() {
        let mut t = Test::new(Setup::default());
        t.run(SECOND);
        t.ring();
        t.ring();
        t.run(5 * SECOND);
        assert_eq!(t.world.lock().unwrap().opened.len(), 2);
        assert!(t.microphone().is_some());
    }

    #[test]
    fn a_frozen_stream_is_reopened() {
        let mut t = Test::new(Setup::default());
        t.run(10 * SECOND);
        assert_eq!(t.world.lock().unwrap().opened.len(), 1);
        t.sound = false;
        t.run(SECOND + 3 * TICK);
        assert_eq!(t.world.lock().unwrap().opened.len(), 2);
        t.sound = true;
        t.run(10 * SECOND);
        assert_eq!(t.world.lock().unwrap().opened.len(), 2);
        assert!(t.microphone().is_some());
    }

    #[test]
    fn one_frozen_side_is_enough() {
        for input in [true, false] {
            let mut t = Test::new(Setup::default());
            t.run(3 * SECOND);
            t.sound = false;
            for _ in 0..8 {
                match input {
                    true => t.manager.shared.saw_input(0.1),
                    false => t.manager.shared.saw_output(0.1),
                }
                t.run(TICK);
            }
            assert_eq!(t.world.lock().unwrap().opened.len(), 2);
        }
    }

    #[test]
    fn a_slow_start_is_not_a_freeze() {
        let mut t = Test::new(Setup::default());
        t.sound = false;
        t.run(4 * SECOND);
        assert_eq!(t.world.lock().unwrap().opened.len(), 1);
    }

    #[test]
    fn a_new_default_is_followed() {
        let change = |setup: Setup| {
            let mut t = Test::new(setup);
            t.run(SECOND);
            assert_eq!(t.microphone().as_deref(), Some("Masa"));
            for d in &mut t.world.lock().unwrap().devices {
                d.default = d.name == "Kulaklık";
            }
            t.run(3 * SECOND);
            t.microphone()
        };
        assert_eq!(change(Setup::default()).as_deref(), Some("Kulaklık"));
        assert_eq!(change(only("Masa")).as_deref(), Some("Masa"));
    }

    #[test]
    fn a_new_choice_is_opened_at_once() {
        let mut t = Test::new(Setup::default());
        t.run(SECOND);
        t.manager.handle(Event::Setup(only("Kulaklık")));
        t.run(2 * TICK);
        assert_eq!(t.microphone().as_deref(), Some("Kulaklık"));
        t.manager.handle(Event::Setup(only("Kulaklık")));
        t.run(SECOND);
        assert_eq!(t.world.lock().unwrap().opened.len(), 2, "aynı seçim yeniden açıldı");
    }

    #[test]
    fn settings_survive_reconnecting() {
        let mut t = Test::new(Setup::default());
        t.run(SECOND);
        t.ring();
        let chosen = Params::from_preset(&PRESETS[5], true);
        t.manager.shared.set(chosen);
        t.run(3 * SECOND);
        assert_eq!(t.world.lock().unwrap().opened.len(), 2);
        assert_eq!(t.manager.shared.params(), chosen);
    }

    fn listening() -> Setup {
        Setup { monitor: true, ..Setup::default() }
    }

    impl Test {
        fn monitor(&self) -> Option<String> {
            match self.state() {
                State::Running { monitor, .. } => monitor,
                _ => None,
            }
        }
    }

    #[test]
    fn listening_does_not_interrupt_the_voice() {
        let mut t = Test::new(Setup::default());
        t.run(3 * SECOND);
        assert_eq!(t.monitor(), None);
        t.manager.handle(Event::Setup(listening()));
        t.run(TICK);
        assert_eq!(t.monitor().as_deref(), Some("Hoparlör"));
        t.run(5 * SECOND);
        t.manager.handle(Event::Setup(Setup::default()));
        t.run(TICK);
        assert_eq!(t.monitor(), None);
        let w = t.world.lock().unwrap();
        assert_eq!(w.opened.len(), 1);
        assert_eq!(w.monitors, [Some("Hoparlör".into()), None]);
    }

    #[test]
    fn only_the_broken_monitor_closes() {
        let mut t = Test::new(listening());
        t.run(2 * SECOND);
        t.world.lock().unwrap().devices.retain(|d| d.name != "Hoparlör");
        t.world.lock().unwrap().monitor_alarm.take().unwrap().ring("çekildi".into());
        t.run(2 * SECOND);
        assert_eq!(t.monitor().as_deref(), Some("Ekran"));
        assert_eq!(t.world.lock().unwrap().opened.len(), 1);
        t.world.lock().unwrap().devices = devices();
        t.run(2 * SECOND);
        assert_eq!(t.monitor().as_deref(), Some("Hoparlör"));
        assert_eq!(t.world.lock().unwrap().opened.len(), 1);
    }

    #[test]
    fn a_frozen_monitor_is_reopened() {
        let mut t = Test::new(listening());
        t.run(10 * SECOND);
        t.listens = false;
        t.run(2 * SECOND);
        t.listens = true;
        t.run(10 * SECOND);
        assert_eq!(t.monitor().as_deref(), Some("Hoparlör"));
        let name = || Some("Hoparlör".into());
        let w = t.world.lock().unwrap();
        assert_eq!(w.monitors, [name(), None, name()]);
        assert_eq!(w.opened.len(), 1, "asıl ses kesildi");
    }

    #[test]
    fn the_device_list_is_read_once_a_second() {
        let mut t = Test::new(Setup::default());
        t.run(SECOND);
        assert_eq!(t.world.lock().unwrap().tries, 1);
        t.run(9 * SECOND);
        assert!((9..=10).contains(&t.world.lock().unwrap().tries));
    }

    #[test]
    fn a_broken_monitor_is_not_hammered() {
        let mut t = Test::new(listening());
        for _ in 0..40 {
            t.run(TICK);
            let alarm = t.world.lock().unwrap().monitor_alarm.take();
            alarm.iter().for_each(|a| a.ring("bozuk".into()));
        }
        let w = t.world.lock().unwrap();
        let opened = w.monitors.iter().flatten().count();
        assert!((5..=11).contains(&opened), "{opened}");
        assert_eq!(w.opened.len(), 1);
    }

    #[test]
    fn the_voice_is_not_played_twice_on_one_device() {
        let mut t = Test::new(Setup { output: Some("Hoparlör".into()), ..listening() });
        t.run(2 * SECOND);
        assert_eq!(t.monitor(), None);
        assert_eq!(t.world.lock().unwrap().monitors.iter().flatten().count(), 0);
    }

    fn muted() -> Setup {
        Setup { muted: true, ..Setup::default() }
    }

    #[test]
    fn muting_closes_the_microphone_until_asked() {
        let mut t = Test::new(Setup::default());
        t.run(2 * SECOND);
        assert!(t.microphone().is_some());
        t.manager.handle(Event::Setup(muted()));
        assert_eq!(t.world.lock().unwrap().sessions(), 0, "mikrofon açık kaldı");
        assert_eq!(t.state(), State::Muted);
        // Ne zamanın geçmesi, ne geç kalan bir kopma haberi, ne başka bir seçim açar.
        t.ring();
        t.run(5 * SECOND);
        t.manager.handle(Event::Setup(Setup { monitor: true, ..muted() }));
        t.run(2 * SECOND);
        t.manager.handle(Event::Setup(Setup { muted: true, ..only("Kulaklık") }));
        t.run(2 * SECOND);
        assert_eq!(t.state(), State::Muted);
        assert_eq!(t.world.lock().unwrap().opened.len(), 1);
        t.manager.handle(Event::Setup(only("Kulaklık")));
        t.run(2 * TICK);
        assert_eq!(t.microphone().as_deref(), Some("Kulaklık"));
    }

    #[test]
    fn starting_muted_never_opens_the_microphone() {
        let mut t = Test::new(muted());
        t.run(5 * SECOND);
        assert_eq!(t.state(), State::Muted);
        assert!(t.world.lock().unwrap().opened.is_empty());
    }

    #[test]
    fn closing_releases_the_devices() {
        let world = Arc::new(Mutex::new(World { devices: devices(), ..World::default() }));
        let params = Params::from_preset(&PRESETS[0], false);
        let live = Live::with(Fake(world.clone()), Setup::default(), params);
        let start = Instant::now();
        while !matches!(live.state(), State::Running { .. }) {
            assert!(start.elapsed() < 5 * SECOND, "hiç açılmadı");
            live.shared.saw_input(0.1);
            live.shared.saw_output(0.1);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(world.lock().unwrap().sessions(), 1);
        let start = Instant::now();
        drop(live);
        assert!(start.elapsed() < SECOND);
        assert_eq!(world.lock().unwrap().sessions(), 0);
        // İş parçacığı bitti: sahte aygıtı ondan başka tutan yok.
        assert_eq!(Arc::strong_count(&world), 1);
    }
}
