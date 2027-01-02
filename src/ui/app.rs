//! Ses, pencere, simge ve ayar dosyasını birbirine bağlar. Pencere kapanınca grafik belleği de
//! bırakılır; ses ve simge burada yaşamaya devam eder.

use super::settings::Ask;
use super::theme::Tone;
use super::{Screen, TITLE, page, theme};
use crate::audio::devices::{self, Device, Setup};
use crate::audio::live::Live;
use crate::audio::live::State;
use crate::audio::route::{Route, SpeakerSetup, SpeakerState, Undo};
use crate::config::Config;
use crate::dsp::engine::Params;
use crate::dsp::microphone::MicTune;
use crate::dsp::speaker::SpeakerTune;
use crate::hotkey::Hotkey;
use crate::lang::{say, t};
use crate::update::{self, Answer};
use crate::win::Hotkeys;
use crate::{icon, signal, win};
use eframe::egui::{Color32, Context, IconData, Ui, ViewportBuilder, ViewportCommand};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// Sürgü sürüklenirken dosya her karede yazılmasın.
const SETTLE: Duration = Duration::from_secs(1);
/// Pencere yokken simgenin sesin durumuna bakma aralığı.
const LOOK_MS: u32 = 1000;
/// Kısayoldan sonra, sonucu hemen duyurmak için.
const SOON_MS: u32 = 30;

pub struct Start {
    pub config: Config,
    pub path: PathBuf,
    /// Ayar dosyası okunamadı.
    pub error: bool,
    pub hidden: bool,
    /// Yönetici olarak açıldıysa diske ve kayıt defterine hiçbir şey yazılmaz.
    pub read_only: bool,
}

enum Msg {
    Answer(Answer),
    Mute,
    /// Genel kısayola basıldı: 0 susturma, 1 efekt.
    Key(usize),
    Show,
    Quit,
}

/// Simgeden ve öteki iş parçacıklarından gelenler. Pencere açıksa onu, kapalıysa bekleyen ana
/// iş parçacığını uyandırır.
#[derive(Clone)]
struct Inbox {
    tx: Sender<Msg>,
    window: Arc<Mutex<Option<Context>>>,
    main: u32,
}

impl Inbox {
    fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.stir();
    }

    fn stir(&self) {
        match &*self.window.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(ctx) => ctx.request_repaint(),
            None => win::wake(self.main),
        }
    }

    fn show(&self) {
        if !win::show_window() {
            self.send(Msg::Show);
        }
    }

    fn set_window(&self, ctx: Option<Context>) {
        *self.window.lock().unwrap_or_else(PoisonError::into_inner) = ctx;
    }
}

struct Tray {
    icon: TrayIcon,
    show: MenuItem,
    quit: MenuItem,
    mute: MenuItem,
    /// Simgenin şu an gösterdiği; değişmedikçe Windows'a gidilmez.
    shown: Option<(&'static str, bool, usize)>,
}

impl Tray {
    fn new(inbox: &Inbox, screen: &Screen) -> Option<Tray> {
        let menu = Menu::new();
        let show = MenuItem::new(t("Pencereyi göster", "Show window"), true, None);
        let mute = MenuItem::new(t("Sustur", "Mute"), true, None);
        let quit = MenuItem::new(t("Çık", "Quit"), true, None);
        menu.append_items(&[&show, &mute, &quit]).ok()?;
        let ids = [show.id().clone(), mute.id().clone(), quit.id().clone()];
        let to = inbox.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            if e.id == ids[0] {
                to.show();
            } else if e.id == ids[1] {
                to.send(Msg::Mute);
            } else if e.id == ids[2] {
                to.send(Msg::Quit);
            }
        })));
        let to = inbox.clone();
        TrayIconEvent::set_event_handler(Some(move |e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                to.show();
            }
        }));
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(TITLE)
            .with_icon(Icon::from_rgba(face(screen, 32), 32, 32).ok()?)
            .build()
            .ok()?;
        Some(Tray { icon, show, quit, mute, shown: None })
    }

    fn sync(&mut self, screen: &Screen) {
        let now = (screen.headline(), screen.setup.muted, screen.voice);
        if self.shown == Some(now) {
            return;
        }
        self.shown = Some(now);
        let _ = self.icon.set_icon(Icon::from_rgba(face(screen, 32), 32, 32).ok());
        let _ = self.icon.set_tooltip(Some(format!("{TITLE}: {}", now.0)));
        self.show.set_text(t("Pencereyi göster", "Show window"));
        self.quit.set_text(t("Çık", "Quit"));
        self.mute.set_text(if now.1 { t("Sesi aç", "Unmute") } else { t("Sustur", "Mute") });
    }
}

fn face(screen: &Screen, size: u32) -> Vec<u8> {
    let tone = screen.voice_tone();
    icon::rgba(size, rgb(tone.back), rgb(tone.ink), screen.live())
}

fn rgb(c: Color32) -> [u8; 3] {
    [c.r(), c.g(), c.b()]
}

struct App {
    screen: Screen,
    live: Live,
    /// Yönetici olarak açıldıysa yoktur: geri alma kaydı yazılamaz.
    route: Option<Route>,
    sent: (Setup, Params),
    sent_sound: (MicTune, SpeakerTune, SpeakerSetup),
    devices: Arc<Mutex<Vec<Device>>>,
    path: PathBuf,
    /// Dosyaya yazılacak son ayarlar ve ne zaman değiştikleri.
    config: Config,
    changed: Option<Instant>,
    inbox: Inbox,
    rx: Receiver<Msg>,
    tray: Option<Tray>,
    /// Windows'a kayıtlı kısayollar ve hangi tuşlarla kaydedildikleri.
    hotkeys: Option<(Hotkeys, [Option<Hotkey>; 2])>,
    /// Susturma kısayoluna basıldı, sesi mikrofon gerçekten kapanınca ya da açılınca çalar.
    due: bool,
    show: bool,
    quit: bool,
}

impl App {
    fn new(s: Start) -> App {
        let (tx, rx) = channel();
        let inbox = Inbox { tx, window: Arc::default(), main: win::current_thread() };
        let to = inbox.clone();
        win::on_show_request(move || to.show());

        let mut screen = Screen::from_config(&s.config);
        screen.program.read_only = s.read_only;
        screen.program.notice = s.error.then(|| {
            let kept = if s.read_only {
                ""
            } else {
                t(
                    " Eskisi yanında, adında \"bozuk\" yazıyor.",
                    " The old file is next to it, with \"bozuk\" in its name.",
                )
            };
            say!(
                "Ayar dosyası okunamadı, varsayılan ayarlar yüklendi.{kept}",
                "The settings file could not be read, so the defaults were \
                 loaded.{kept}"
            )
        });
        if !s.read_only {
            win::refresh_autostart();
        }
        screen.program.autostart = win::autostart();
        let tray = Tray::new(&inbox, &screen);
        screen.program.tray = tray.is_some();

        let sent = (screen.setup.clone(), screen.params());
        let sent_sound = (screen.mic, screen.speaker, screen.speaker_setup.clone());
        let mut app = App {
            live: Live::start(sent.0.clone(), sent.1, &screen.mic),
            route: (!s.read_only).then(|| {
                let undo = Undo::beside(&s.path);
                Route::start(screen.speaker_setup.clone(), &screen.speaker, undo)
            }),
            sent,
            sent_sound,
            devices: watch_devices(&inbox),
            path: s.path,
            config: s.config,
            changed: None,
            inbox,
            rx,
            // Simge kurulamadıysa gizli başlamak programı ulaşılmaz yapardı.
            show: !s.hidden || tray.is_none(),
            tray,
            hotkeys: None,
            due: false,
            quit: false,
            screen,
        };
        // Yönetici olarak açıldıysa sorulmaz: sayfa düğmesi tarayıcıyı da yönetici açardı.
        if app.screen.program.check_updates && !s.read_only {
            app.check_update();
        }
        app.sync_hotkeys();
        let p = &mut app.screen.program;
        let lost = p.keys.iter().zip(p.taken).find_map(|(k, taken)| k.filter(|_| taken));
        if let (Some(key), None) = (lost, &p.notice) {
            p.notice = Some(say!(
                "{key} başka bir programda, burada çalışmıyor. Ayarlar'daki \
                 Kısayollar'dan değiştir.",
                "Another program is using {key}, so it does not work here. \
                 Change it in Settings, under Shortcuts."
            ));
        }
        app
    }

    fn check_update(&mut self) {
        self.screen.program.checking = true;
        let to = self.inbox.clone();
        std::thread::spawn(move || to.send(Msg::Answer(update::check())));
    }

    fn receive(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Answer(a) => {
                    self.screen.program.checking = false;
                    self.screen.program.answer = Some(a);
                }
                Msg::Mute => self.screen.setup.muted = !self.screen.setup.muted,
                Msg::Key(0) => {
                    self.screen.setup.muted = !self.screen.setup.muted;
                    self.due = true;
                }
                Msg::Key(_) => {
                    self.screen.on = !self.screen.on;
                    if self.screen.program.key_sound {
                        signal::play(self.screen.on);
                    }
                }
                Msg::Show => self.show = true,
                Msg::Quit => self.leave(),
            }
        }
        self.screen.state = self.live.state();
        self.screen.speaker_state =
            self.route.as_ref().map_or(SpeakerState::Off, |route| route.state());
    }

    /// Çıkmak isteyene, sesinin kesileceği bir kez söylenir; ikinci istek çıkarır.
    fn leave(&mut self) {
        if self.screen.program.leaving || !self.screen.leaving_matters() {
            self.quit = true;
        } else {
            self.screen.program.leaving = true;
            self.show = !win::show_window();
        }
    }

    /// Pencere kapanınca program da kapanır mı?
    fn ends_with_window(&self) -> bool {
        !self.screen.program.close_to_tray || self.tray.is_none()
    }

    /// Susturma sesi, isteneni değil olanı söyler: mikrofon kapanmadan "kapandı" demez.
    fn announce(&mut self) {
        let muted = self.screen.setup.muted;
        let arrived = match self.live.state() {
            State::Muted => muted,
            State::Running { .. } => !muted,
            // Mikrofon açılamadı; "açıldı" sesi yanlış olurdu.
            State::Waiting(_) if !muted => {
                self.due = false;
                false
            }
            _ => false,
        };
        if self.due && arrived {
            self.due = false;
            if self.screen.program.key_sound {
                signal::play(!muted);
            }
        }
    }

    fn sync_hotkeys(&mut self) {
        let p = &mut self.screen.program;
        let wanted = if p.capture.is_some() { [None; 2] } else { p.keys };
        if self.hotkeys.as_ref().is_some_and(|(_, now)| *now == wanted) {
            return;
        }
        // Önce eskiler bırakılır, yoksa kendi kısayolumuz bize "dolu" görünürdü.
        self.hotkeys = None;
        let to = self.inbox.clone();
        let new = Hotkeys::new(wanted, move |i| to.send(Msg::Key(i)));
        p.taken = new.taken;
        self.hotkeys = Some((new, wanted));
    }

    /// Ekrandaki değişiklikleri sese, simgeye ve dosyaya götürür.
    fn sync(&mut self) {
        for ask in std::mem::take(&mut self.screen.program.asks) {
            self.answer(ask);
        }
        let mut now = (self.screen.setup.clone(), self.screen.params());
        if let (SpeakerState::Running { output, .. }, true) =
            (&self.screen.speaker_state, now.0.monitor)
        {
            now.0.ears = Some(output.id.clone());
        }
        self.sync_sound();
        if now.1 != self.sent.1 {
            self.live.set_params(now.1);
        }
        if now.0 != self.sent.0 {
            self.live.set_setup(now.0.clone());
        }
        self.sent = now;
        self.announce();
        self.sync_hotkeys();
        if let Some(tray) = &mut self.tray {
            tray.sync(&self.screen);
        }
        let config = self.screen.config();
        if config != self.config {
            (self.config, self.changed) = (config, Some(Instant::now()));
        }
        if self.changed.is_some_and(|t| t.elapsed() >= SETTLE) {
            self.save();
        }
    }

    fn sync_sound(&mut self) {
        let (mic, speaker, setup) = &mut self.sent_sound;
        if *mic != self.screen.mic {
            *mic = self.screen.mic;
            self.live.set_microphone(mic);
        }
        let Some(route) = &self.route else { return };
        if *speaker != self.screen.speaker {
            *speaker = self.screen.speaker;
            route.set_tune(speaker);
        }
        if *setup != self.screen.speaker_setup {
            setup.clone_from(&self.screen.speaker_setup);
            route.set_setup(setup.clone());
        }
    }

    fn save(&mut self) {
        if self.changed.take().is_none() || self.screen.program.read_only {
            return;
        }
        if let Err(e) = self.config.save(&self.path) {
            let path = self.path.display();
            self.screen.program.notice = Some(say!(
                "Ayarlar kaydedilemedi: {e} Dosya: {path}",
                "The settings could not be saved: {e} File: {path}"
            ));
        }
    }

    fn answer(&mut self, ask: Ask) {
        let done = match ask {
            Ask::Autostart(on) => {
                let done = win::set_autostart(on);
                self.screen.program.autostart = win::autostart();
                done
            }
            Ask::CheckUpdate => {
                self.screen.program.later = false;
                self.check_update();
                true
            }
            Ask::OpenReleases => win::open(update::PAGE),
            Ask::Quit => {
                self.quit = true;
                true
            }
            Ask::SpeakerLevel(percent) => {
                if let Some(route) = &self.route {
                    route.set_level(percent as f32 / 100.0);
                }
                true
            }
            Ask::RestartSpeaker => {
                if let Some(route) = &self.route {
                    route.again();
                }
                true
            }
            Ask::OpenLicences => win::open(concat!(
                env!("CARGO_PKG_REPOSITORY"),
                "/blob/main/THIRD-PARTY-LICENSES.md"
            )),
            Ask::OpenSource => win::open(env!("CARGO_PKG_REPOSITORY")),
            Ask::ReportProblem => win::open(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues")),
            Ask::OpenCableSite => win::open("https://www.vb-cable.com"),
            Ask::OpenMicrophonePrivacy => win::open("ms-settings:privacy-microphone"),
            Ask::OpenSoundSettings => win::open("ms-settings:sound"),
            Ask::OpenSettingsFolder => {
                // İlk açılışta klasör henüz yoktur.
                if !self.path.exists() {
                    self.changed = Some(Instant::now());
                    self.save();
                }
                self.path.parent().and_then(|p| p.to_str()).is_some_and(win::open)
            }
        };
        if !done {
            self.screen.program.notice = Some(
                match ask {
                    Ask::Autostart(_) => t(
                        "Windows başlangıç ayarı değiştirilemedi.",
                        "The Windows startup setting could not be changed.",
                    ),
                    _ => t("Windows bu sayfayı açamadı.", "Windows could not open this page."),
                }
                .into(),
            );
        }
    }

    fn window_closed(&mut self) {
        self.screen.program.shown = false;
        self.screen.program.leaving = false;
        self.screen.program.capture = None;
        self.sync();
        self.save();
        self.quit |= self.ends_with_window();
    }
}

/// Aygıt listesi sürücüyü bekletebilir; pencere beklemez.
fn watch_devices(inbox: &Inbox) -> Arc<Mutex<Vec<Device>>> {
    let devices = Arc::new(Mutex::new(Vec::new()));
    let (to, inbox) = (Arc::downgrade(&devices), inbox.clone());
    std::thread::spawn(move || {
        while let Some(to) = to.upgrade() {
            if let Ok(Ok(new)) = std::panic::catch_unwind(devices::list) {
                let mut old = to.lock().unwrap_or_else(PoisonError::into_inner);
                if *old != new {
                    *old = new;
                    inbox.stir();
                }
            }
            drop(to);
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    devices
}

/// Açık pencere. Durum `App` içinde kalır, pencere kapansa da kaybolmaz.
struct View<'a> {
    app: &'a mut App,
    /// Başlık çubuğunun rengi; değişmedikçe Windows'a gidilmez.
    title: Option<Tone>,
}

impl eframe::App for View<'_> {
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let app = &mut *self.app;
        app.receive();
        app.show = false;
        app.sync();
        if !app.quit && app.ends_with_window() && ctx.input(|i| i.viewport().close_requested()) {
            app.leave();
            if !app.quit {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        if app.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        // Ağız ve seviye saniyede 30 kez yenilenir; uyuyan ya da küçültülmüş pencere boşuna çalışmaz.
        let running = app.screen.awake() || matches!(app.screen.state, State::Running { .. });
        let busy = running && !ctx.input(|i| i.viewport().minimized == Some(true));
        let pause = if app.due {
            SOON_MS.into()
        } else if busy {
            33
        } else {
            300
        };
        ctx.request_repaint_after(Duration::from_millis(pause));
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let app = &mut *self.app;
        let seconds = ui.input(|i| i.stable_dt).min(0.1);
        app.screen.hear(app.live.meters(), seconds);
        app.screen.hear_speaker(app.route.as_ref().map_or((0.0, 0.0), |r| r.meters()), seconds);
        app.screen.devices.clone_from(&app.devices.lock().unwrap_or_else(PoisonError::into_inner));
        page(ui, &mut app.screen);
        let tone = app.screen.shade;
        if self.title != Some(tone) {
            self.title = Some(tone);
            win::paint_title(rgb(tone.back), rgb(tone.ink));
        }
        app.sync();
    }
}

pub fn run(s: Start) -> eframe::Result {
    let mut app = App::new(s);
    let mut greeted = false;
    loop {
        app.receive();
        app.sync();
        if app.quit {
            app.save();
            return Ok(());
        }
        if !std::mem::take(&mut app.show) {
            win::wait(if app.due { SOON_MS } else { LOOK_MS });
            continue;
        }
        // Program her çalıştığında bir kez; saatin yanından geri açılınca yinelenmez.
        if !std::mem::replace(&mut greeted, true) && app.screen.program.welcome {
            signal::welcome();
        }
        let viewport = ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([380.0, 420.0])
            .with_icon(IconData { rgba: face(&app.screen, 64), width: 64, height: 64 });
        let options = eframe::NativeOptions {
            viewport,
            centered: true,
            run_and_return: true,
            ..Default::default()
        };
        let inbox = app.inbox.clone();
        let view = View { app: &mut app, title: None };
        let result = eframe::run_native(
            TITLE,
            options,
            Box::new(|cc| {
                theme::apply(&cc.egui_ctx);
                view.app.inbox.set_window(Some(cc.egui_ctx.clone()));
                Ok(Box::new(view))
            }),
        );
        inbox.set_window(None);
        result?;
        app.window_closed();
    }
}
