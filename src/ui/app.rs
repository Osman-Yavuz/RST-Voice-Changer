//! Ses, pencere, simge ve ayar dosyasını birbirine bağlar. Pencere kapanınca grafik belleği de
//! bırakılır; ses ve simge burada yaşamaya devam eder.

use super::settings::Ask;
use super::theme::Tone;
use super::{Screen, TITLE, page, theme};
use crate::audio::devices::{self, Device, Setup};
use crate::audio::live::Live;
use crate::config::Config;
use crate::dsp::engine::Params;
use crate::update::{self, Answer};
use crate::{icon, win};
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
    mute: MenuItem,
    /// Simgenin şu an gösterdiği; değişmedikçe Windows'a gidilmez.
    shown: Option<(&'static str, bool, usize)>,
}

impl Tray {
    fn new(inbox: &Inbox, screen: &Screen) -> Option<Tray> {
        let menu = Menu::new();
        let show = MenuItem::new("Pencereyi göster", true, None);
        let mute = MenuItem::new("Sustur", true, None);
        let quit = MenuItem::new("Çık", true, None);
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
        Some(Tray { icon, mute, shown: None })
    }

    fn sync(&mut self, screen: &Screen) {
        let now = (screen.headline(), screen.setup.muted, screen.voice);
        if self.shown == Some(now) {
            return;
        }
        self.shown = Some(now);
        let _ = self.icon.set_icon(Icon::from_rgba(face(screen, 32), 32, 32).ok());
        let _ = self.icon.set_tooltip(Some(format!("{TITLE}: {}", now.0)));
        self.mute.set_text(if now.1 { "Sesi aç" } else { "Sustur" });
    }
}

fn face(screen: &Screen, size: u32) -> Vec<u8> {
    let tone = screen.goal();
    icon::rgba(size, rgb(tone.back), rgb(tone.ink), screen.live())
}

fn rgb(c: Color32) -> [u8; 3] {
    [c.r(), c.g(), c.b()]
}

struct App {
    screen: Screen,
    live: Live,
    sent: (Setup, Params),
    devices: Arc<Mutex<Vec<Device>>>,
    path: PathBuf,
    /// Dosyaya yazılacak son ayarlar ve ne zaman değiştikleri.
    config: Config,
    changed: Option<Instant>,
    inbox: Inbox,
    rx: Receiver<Msg>,
    tray: Option<Tray>,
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
            let kept =
                if s.read_only { "" } else { " Eskisi yanında, adında \"bozuk\" yazıyor." };
            format!("Ayar dosyası okunamadı, varsayılan ayarlar yüklendi.{kept}")
        });
        if !s.read_only {
            win::refresh_autostart();
        }
        screen.program.autostart = win::autostart();
        let tray = Tray::new(&inbox, &screen);
        screen.program.tray = tray.is_some();

        let sent = (screen.setup.clone(), screen.params());
        let mut app = App {
            live: Live::start(sent.0.clone(), sent.1),
            sent,
            devices: watch_devices(&inbox),
            path: s.path,
            config: s.config,
            changed: None,
            inbox,
            rx,
            // Simge kurulamadıysa gizli başlamak programı ulaşılmaz yapardı.
            show: !s.hidden || tray.is_none(),
            tray,
            quit: false,
            screen,
        };
        // Yönetici olarak açıldıysa sorulmaz: sayfa düğmesi tarayıcıyı da yönetici açardı.
        if app.screen.program.check_updates && !s.read_only {
            app.check_update();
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
                Msg::Show => self.show = true,
                Msg::Quit => self.quit = true,
            }
        }
        self.screen.state = self.live.state();
    }

    /// Ekrandaki değişiklikleri sese, simgeye ve dosyaya götürür.
    fn sync(&mut self) {
        for ask in std::mem::take(&mut self.screen.program.asks) {
            self.answer(ask);
        }
        let now = (self.screen.setup.clone(), self.screen.params());
        if now.1 != self.sent.1 {
            self.live.set_params(now.1);
        }
        if now.0 != self.sent.0 {
            self.live.set_setup(now.0.clone());
        }
        self.sent = now;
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

    fn save(&mut self) {
        if self.changed.take().is_none() || self.screen.program.read_only {
            return;
        }
        if let Err(e) = self.config.save(&self.path) {
            self.screen.program.notice =
                Some(format!("Ayarlar kaydedilemedi: {e} Dosya: {}", self.path.display()));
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
                    Ask::Autostart(_) => "Windows başlangıç ayarı değiştirilemedi.",
                    _ => "Windows bu sayfayı açamadı.",
                }
                .into(),
            );
        }
    }

    fn window_closed(&mut self) {
        self.screen.program.shown = false;
        self.sync();
        self.save();
        self.quit |= !self.screen.program.close_to_tray || self.tray.is_none();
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
        if app.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        // Ağız saniyede 30 kez yenilenir; uyuyan ya da küçültülmüş pencere boşuna çalışmaz.
        let busy = app.screen.live() && !ctx.input(|i| i.viewport().minimized == Some(true));
        ctx.request_repaint_after(Duration::from_millis(if busy { 33 } else { 300 }));
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let app = &mut *self.app;
        let seconds = ui.input(|i| i.stable_dt).min(0.1);
        app.screen.hear(app.live.meters(), seconds);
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
    loop {
        app.receive();
        app.sync();
        if app.quit {
            app.save();
            return Ok(());
        }
        if !std::mem::take(&mut app.show) {
            win::wait(LOOK_MS);
            continue;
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
