//! Canlı sesin yöneticisi: aygıtları ayrı bir iş parçacığında açar, izler ve kopunca
//! yeniden kurar. Pencere hiçbir zaman aygıt beklemez.

use super::devices::{Device, Problem, Setup, pick};
use super::shared::{Meters, Shared};
use super::stream::System;
use crate::dsp::engine::Params;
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
    Running { microphone: String, output: String },
    Waiting(Problem),
}

pub enum Event {
    Setup(Setup),
    /// Oturumun numarası ve sistemin verdiği neden.
    Broken(u32, String),
    Quit,
}

/// Aygıt koptuğunda çalınır.
#[derive(Clone)]
pub struct Alarm {
    events: Sender<Event>,
    session: u32,
}

impl Alarm {
    pub fn ring(&self, why: String) {
        let _ = self.events.send(Event::Broken(self.session, why));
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
}

struct Manager<B: Backend> {
    backend: B,
    setup: Setup,
    shared: Arc<Shared>,
    state: Arc<Mutex<State>>,
    events: Sender<Event>,
    open: Option<Open<B::Session>>,
    /// Son açılan oturumun numarası; eski oturumun geç kalan haberi yenisini kapatmasın.
    number: u32,
    /// `None`: hemen dene.
    retry_at: Option<Duration>,
}

struct Open<S> {
    _session: S,
    /// Mikrofonun ve çıkışın kimlikleri.
    devices: (String, String),
    /// Aygıtların son görülen çağrı sayıları ve değiştikleri an.
    microphone: Pulse,
    output: Pulse,
    check_at: Duration,
}

/// Bir aygıtın hâlâ çalışıp çalışmadığı.
struct Pulse {
    calls: u32,
    at: Duration,
    /// Açıldığından beri hiç çağırdı mı.
    started: bool,
}

impl Pulse {
    fn new(calls: u32, now: Duration) -> Self {
        Pulse { calls, at: now, started: false }
    }

    /// Ses durduysa `true`.
    fn stopped(&mut self, calls: u32, now: Duration) -> bool {
        if calls != self.calls {
            *self = Pulse { calls, at: now, started: true };
        }
        now - self.at >= if self.started { SECOND } else { FIRST_SOUND }
    }
}

impl<B: Backend> Manager<B> {
    fn new(
        backend: B,
        setup: Setup,
        shared: Arc<Shared>,
        state: Arc<Mutex<State>>,
        events: Sender<Event>,
    ) -> Self {
        Manager { backend, setup, shared, state, events, open: None, number: 0, retry_at: None }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Setup(setup) if setup != self.setup => {
                self.setup = setup;
                self.open = None;
                self.retry_at = None;
                self.say(State::Starting);
            }
            Event::Broken(number, why) if number == self.number && self.open.is_some() => {
                self.open = None;
                self.say(State::Waiting(Problem::Failed(why)));
            }
            _ => {}
        }
    }

    /// `now` başlangıçtan beri geçen süredir. Saniyede birkaç kez çağrılır.
    fn tick(&mut self, now: Duration) {
        if let Some(open) = &mut self.open {
            let (captures, plays) = self.shared.activity();
            // İkisine de bakılır; biri ötekinin saatini geciktirmesin.
            let silent = open.microphone.stopped(captures, now) | open.output.stopped(plays, now);
            if !silent && (now < open.check_at || !self.moved(now)) {
                return;
            }
            self.open = None;
        } else if self.retry_at.is_some_and(|at| now < at) {
            return;
        }
        self.retry_at = Some(now + SECOND);
        let state = self.connect(now).unwrap_or_else(State::Waiting);
        self.say(state);
    }

    /// Kendiliğinden seçilen aygıt değişti mi. Okunamayan liste çalışan sesi kesmez.
    fn moved(&mut self, now: Duration) -> bool {
        let Some(open) = &mut self.open else { return false };
        open.check_at = now + SECOND;
        let Ok(all) = self.backend.list() else { return false };
        pick(&all, &self.setup)
            .is_ok_and(|(m, o)| (&m.id, &o.id) != (&open.devices.0, &open.devices.1))
    }

    fn connect(&mut self, now: Duration) -> Result<State, Problem> {
        let all = self.backend.list()?;
        let (microphone, output) = pick(&all, &self.setup)?;
        self.number += 1;
        let alarm = Alarm { events: self.events.clone(), session: self.number };
        let (captures, plays) = self.shared.activity();
        let session = self.backend.open(microphone, output, &self.shared, alarm)?;
        self.open = Some(Open {
            _session: session,
            devices: (microphone.id.clone(), output.id.clone()),
            microphone: Pulse::new(captures, now),
            output: Pulse::new(plays, now),
            check_at: now + SECOND,
        });
        Ok(State::Running { microphone: microphone.name.clone(), output: output.name.clone() })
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
    pub fn start(setup: Setup, params: Params) -> Live {
        Self::with(System, setup, params)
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

    pub fn set_setup(&self, s: Setup) {
        let _ = self.events.send(Event::Setup(s));
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn meters(&self) -> Meters {
        self.shared.meters()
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
    }

    fn device(name: &str, input: bool, default: bool) -> Device {
        let cable = name.starts_with("CABLE");
        Device { id: name.into(), name: name.into(), input, default, cable }
    }

    fn devices() -> Vec<Device> {
        vec![
            device("CABLE Input", false, false),
            device("Masa", true, true),
            device("Kulaklık", true, false),
        ]
    }

    struct Test {
        world: Arc<Mutex<World>>,
        manager: Manager<Fake>,
        inbox: Receiver<Event>,
        now: Duration,
        /// Aygıtlar ses alıp veriyor mu.
        sound: bool,
    }

    impl Test {
        fn new(setup: Setup) -> Self {
            let world = Arc::new(Mutex::new(World { devices: devices(), ..World::default() }));
            let (events, inbox) = channel();
            let shared = Arc::new(Shared::new(Params::from_preset(&PRESETS[0], false)));
            let state = Arc::new(Mutex::new(State::Starting));
            let manager = Manager::new(Fake(world.clone()), setup, shared, state, events);
            Test { world, manager, inbox, now: Duration::ZERO, sound: true }
        }

        fn run(&mut self, time: Duration) {
            let end = self.now + time;
            while self.now < end {
                if self.sound {
                    self.manager.shared.saw_input(0.1);
                    self.manager.shared.saw_output(0.1);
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

    fn only(name: &str) -> Setup {
        Setup { microphone: Some(name.into()), ..Setup::default() }
    }

    #[test]
    fn comes_back_after_unplugging() {
        let mut t = Test::new(only("Masa"));
        t.run(SECOND);
        let running = State::Running { microphone: "Masa".into(), output: "CABLE Input".into() };
        assert_eq!(t.state(), running);
        t.unplug("Masa");
        t.run(5 * SECOND);
        assert_eq!(t.state(), State::Waiting(Problem::MicrophoneMissing));
        assert_eq!(t.world.lock().unwrap().sessions(), 0, "kopan aygıt açık kaldı");
        t.world.lock().unwrap().devices = devices();
        t.run(SECOND + TICK);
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
        t.run(TICK);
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

    #[test]
    fn closing_releases_the_devices() {
        let world = Arc::new(Mutex::new(World { devices: devices(), ..World::default() }));
        let params = Params::from_preset(&PRESETS[0], false);
        let live = Live::with(Fake(world.clone()), Setup::default(), params);
        let start = Instant::now();
        while !matches!(live.state(), State::Running { .. }) {
            assert!(start.elapsed() < 5 * SECOND, "hiç açılmadı");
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
