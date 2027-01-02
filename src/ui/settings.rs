//! Ayarlar penceresi ve üstteki bildirimler. Yalnızca gösterir; işi `app.rs` yapar.

use super::Screen;
use super::theme::{self, Tone};
use crate::config::Config;
use crate::hotkey::Hotkey;
use crate::lang::{self, Lang, say, t};
use crate::update::Answer;
use eframe::egui::{
    self, Align, Button, Checkbox, Event, Frame, Id, Key, Layout, Margin, Modal, Modifiers,
    Response, RichText, Role, ScrollArea, Stroke, Ui, Vec2, WidgetInfo, vec2,
};

/// Pencerenin, programdan yapmasını istediği iş.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Autostart(bool),
    CheckUpdate,
    OpenReleases,
    OpenMicrophonePrivacy,
    OpenSoundSettings,
    OpenSettingsFolder,
    OpenSource,
    ReportProblem,
    OpenCableSite,
    OpenLicences,
    /// Gerçek hoparlörün Windows düzeyi, yüzde.
    SpeakerLevel(u8),
    RestartSpeaker,
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Tab {
    #[default]
    Program,
    Keys,
    Update,
    Windows,
    About,
}

/// Programın kendisiyle ilgili olan, sese dokunmayan her şey.
pub struct Program {
    pub shown: bool,
    /// İlk açılış yardımı ekranda.
    pub help: bool,
    /// Kapanmadan önceki soru ekranda.
    pub leaving: bool,
    pub warn_close: bool,
    /// Seçilmediyse Windows'un dili.
    pub language: Option<Lang>,
    tab: Tab,
    pub close_to_tray: bool,
    pub check_updates: bool,
    /// Windows'taki kaydın şu anki hâli; dosyada tutulmaz.
    pub autostart: bool,
    /// Genel kısayollar: susturma ve efekt.
    pub keys: [Option<Hotkey>; 2],
    /// Başka bir programda olduğu için alınamayanlar.
    pub taken: [bool; 2],
    /// Yeni tuşu beklenen kısayol. Bu sırada eski kısayollar çalışmaz, yoksa basılan tuş
    /// pencereye hiç gelmezdi.
    pub capture: Option<usize>,
    refused: Option<String>,
    pub key_sound: bool,
    pub welcome: bool,
    /// Saatin yanındaki simge kurulabildi mi?
    pub tray: bool,
    /// Yönetici olarak açıldıysa hiçbir şey kaydedilmez.
    pub read_only: bool,
    pub checking: bool,
    pub answer: Option<Answer>,
    /// Kullanıcı yeni sürüm bildirimini kapattı.
    pub later: bool,
    pub notice: Option<String>,
    pub asks: Vec<Ask>,
}

impl Default for Program {
    fn default() -> Self {
        let c = Config::default();
        Program {
            shown: false,
            help: false,
            leaving: false,
            warn_close: c.warn_close,
            language: c.language,
            tab: Tab::default(),
            close_to_tray: c.close_to_tray,
            check_updates: c.check_updates,
            autostart: false,
            keys: [c.mute_key, c.effect_key],
            taken: [false; 2],
            capture: None,
            refused: None,
            key_sound: c.key_sound,
            welcome: c.welcome,
            tray: true,
            read_only: false,
            checking: false,
            answer: None,
            later: false,
            notice: None,
            asks: Vec::new(),
        }
    }
}

impl Screen {
    pub(super) fn gear(&mut self, ui: &mut Ui) {
        let size = vec2(42.0, ui.spacing().interact_size.y);
        let r = ui.add(Button::new("").min_size(size));
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, t("Ayarlar", "Settings")));
        let (p, at, ink) = (ui.painter(), r.rect.center(), self.shade.ink);
        for i in 0..8 {
            let way = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
            p.line_segment([at + way * 5.0, at + way * 9.5], Stroke::new(3.5, ink));
        }
        p.circle_stroke(at, 5.5, Stroke::new(3.0, ink));
        if r.on_hover_text(t("Ayarlar", "Settings")).clicked() {
            self.program.shown = true;
        }
    }

    /// Yeni sürüm ve bir kez söylenmesi gereken sorunlar.
    pub(super) fn news(&mut self, ui: &mut Ui) {
        let p = &mut self.program;
        if let Some(text) = p.notice.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(text);
                if ui.button(t("Tamam", "OK")).clicked() {
                    p.notice = None;
                }
            });
        }
        if let (Some(Answer::Newer([a, b, c])), false) = (p.answer, p.later) {
            ui.horizontal_wrapped(|ui| {
                ui.label(say!(
                    "Yeni sürüm çıktı: {a}.{b}.{c}",
                    "New version available: {a}.{b}.{c}"
                ));
                if ui.button(t("İndirme sayfasını aç", "Open download page")).clicked() {
                    p.asks.push(Ask::OpenReleases);
                }
                if ui.button(t("Sonra", "Later")).clicked() {
                    p.later = true;
                }
            });
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui, view: egui::Vec2) {
        // Başka bölüme ya da pencereye geçen, tuş seçmekten vazgeçmiştir.
        let p = &mut self.program;
        if !p.shown || p.tab != Tab::Keys || !ui.input(|i| i.focused) {
            p.capture = None;
        }
        if !p.shown {
            return;
        }
        let (close, outside) = panel(ui, view, "ayarlar", |ui, wide, high| {
            let close = ui
                .horizontal(|ui| {
                    ui.label(RichText::new(t("Ayarlar", "Settings")).font(theme::display(30.0)));
                    let right = Layout::right_to_left(Align::Center);
                    ui.with_layout(right, |ui| ui.button(t("Kapat", "Close")).clicked()).inner
                })
                .inner;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (tab, name) in [
                    (Tab::Program, "Program"),
                    (Tab::Keys, t("Kısayollar", "Shortcuts")),
                    (Tab::Update, t("Güncelleme", "Updates")),
                    (Tab::Windows, "Windows"),
                    (Tab::About, t("Hakkında", "About")),
                ] {
                    ui.selectable_value(&mut self.program.tab, tab, name);
                }
            });
            ui.add_space(6.0);
            // Bölüm değişince pencere zıplamasın.
            let low = (high - if wide < 400.0 { 150.0 } else { 110.0 }).clamp(120.0, 250.0);
            ScrollArea::vertical()
                .max_height(low)
                .min_scrolled_height(low)
                .auto_shrink(false)
                .show(ui, |ui| {
                    // Kaydırma çubuğu düğmelerin üstüne binmesin.
                    ui.set_width(wide - 14.0);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    self.program.rows(ui);
                });
            close
        });
        if close || outside {
            self.program.shown = false;
        }
    }
}

/// Ortada duran açık renkli pencere. `add` eni ve kullanılabilir yüksekliği alır; ikinci
/// değer, Esc ya da dışarı tıklamayla kapatıldığını söyler.
pub(super) fn panel<R>(
    ui: &mut Ui,
    view: Vec2,
    name: &str,
    add: impl FnOnce(&mut Ui, f32, f32) -> R,
) -> (R, bool) {
    let paper = Tone { back: ui.visuals().window_fill, ink: theme::tone("").ink };
    let edge = if view.x < 500.0 { 16 } else { 26 };
    let frame = Frame::new().fill(paper.back).corner_radius(18).inner_margin(Margin::same(edge));
    let wide = (view.x - 2.0 * edge as f32 - 24.0).min(580.0);
    let high = view.y - 2.0 * edge as f32 - 24.0;
    let r = Modal::new(Id::unique(name)).frame(frame).show(ui.ctx(), |ui| {
        theme::on(ui, paper);
        ui.set_width(wide);
        add(ui, wide, high)
    });
    let closed = r.should_close();
    (r.inner, closed)
}

fn key_names() -> [&'static str; 2] {
    [
        t("Mikrofonu sustur ya da aç", "Mute or unmute"),
        t("Efekti kapat ya da aç", "Turn effect on or off"),
    ]
}

impl Program {
    fn rows(&mut self, ui: &mut Ui) {
        if self.read_only {
            note(
                ui,
                t(
                    "Programı yönetici olarak açtın. Güvenlik için hiçbir ayar \
                     kaydedilmiyor.",
                    "You opened the program as administrator. For safety, no \
                     settings are saved.",
                ),
            );
        }
        match self.tab {
            Tab::Program => self.program_tab(ui),
            Tab::Keys => self.keys_tab(ui),
            Tab::Update => self.update_tab(ui),
            Tab::Windows => self.windows_tab(ui),
            Tab::About => self.about_tab(ui),
        }
    }

    /// Her dil kendi adıyla yazar; yanlış dilde kalan da bulur.
    pub(super) fn languages(&mut self, ui: &mut Ui) {
        for (lang, name) in [(Lang::English, "English"), (Lang::Turkish, "Türkçe")] {
            if ui.selectable_label(lang::get() == lang, name).clicked() {
                self.language = Some(lang);
                lang::set(lang);
            }
        }
    }

    fn program_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Dil / Language");
            self.languages(ui);
        });
        ui.add_space(4.0);
        ui.add_enabled(
            self.tray,
            Checkbox::new(
                &mut self.close_to_tray,
                t("Pencereyi kapatınca çalışmaya devam et", "Keep running when I close the window"),
            ),
        )
        .on_disabled_hover_text(t(
            "Saatin yanındaki simge kurulamadı.",
            "The icon next to the clock could not be added.",
        ));
        note(
            ui,
            t(
                "Sesin değişmeye, mikrofonun açık kalmaya devam eder. Saatin \
                 yanındaki simgeye sağ tıklayıp susturabilir ya da \
                 çıkabilirsin.",
                "Your voice keeps changing and your microphone stays on. Right- \
                 click the icon next to the clock to mute or quit.",
            ),
        );
        let mut auto = self.autostart;
        let start = Checkbox::new(&mut auto, t("Windows açılınca başlat", "Start with Windows"));
        if ui.add_enabled(!self.read_only && self.tray, start).changed() {
            self.asks.push(Ask::Autostart(auto));
        }
        note(
            ui,
            t(
                "Pencere açılmaz, simge saatin yanında durur ve mikrofonun \
                 açılır. Susturup bıraktıysan kapalı kalır.",
                "No window opens. The icon sits next to the clock and your \
                 microphone turns on, unless you left it muted.",
            ),
        );
        ui.checkbox(
            &mut self.warn_close,
            t("Sesim kesilecekse kapatırken sor", "Ask before closing if my voice will stop"),
        );
        ui.checkbox(&mut self.welcome, t("Açılışta melodi çal", "Play a melody at start"));
    }

    /// Üstüne gelince düğmenin kısayolunu söyler.
    pub(super) fn hint(&self, button: Response, which: usize) -> Response {
        match self.keys[which] {
            Some(k) if !self.taken[which] => button.on_hover_text(k.to_string()),
            _ => button,
        }
    }

    fn keys_tab(&mut self, ui: &mut Ui) {
        self.listen(ui);
        note(
            ui,
            t(
                "Oyunda ya da başka bir programdayken de çalışır.",
                "They also work while you are in a game or another program.",
            ),
        );
        for (i, name) in key_names().into_iter().enumerate() {
            let waiting = self.capture == Some(i);
            // Düğmeler alt alta hizalansın; dar pencerede ad kendi satırına geçer.
            let narrow = ui.available_width() < 430.0;
            if narrow {
                ui.label(name);
            }
            ui.horizontal(|ui| {
                if !narrow {
                    let left = ui.cursor().left();
                    ui.label(name);
                    ui.add_space((left + 210.0 - ui.cursor().left()).max(0.0));
                }
                let text = match self.keys[i] {
                    _ if waiting => t("Tuşlara bas", "Press the keys").into(),
                    Some(k) => k.to_string(),
                    None => t("Seç", "Choose").into(),
                };
                let r = ui.add(Button::new(&text).selected(waiting).min_size(vec2(130.0, 38.0)));
                r.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("{name}: {text}"))
                });
                if r.clicked() {
                    self.capture = if waiting { None } else { Some(i) };
                    self.refused = None;
                }
                if self.keys[i].is_some() && !waiting {
                    let remove = t("Kaldır", "Remove");
                    let r = ui.button(remove);
                    r.widget_info(|| {
                        WidgetInfo::labeled(Role::Button, true, format!("{name}: {remove}"))
                    });
                    if r.clicked() {
                        self.keys[i] = None;
                        self.refused = None;
                    }
                }
            });
            if self.taken[i] && self.keys[i].is_some() && !waiting {
                note(
                    ui,
                    t(
                        "Bu kısayol başka bir programda, burada çalışmıyor. Başka \
                         bir tane seç.",
                        "Another program is using this shortcut, so it does not \
                         work here. Choose another one.",
                    ),
                );
            }
        }
        if let Some(text) = &self.refused {
            ui.label(text);
        } else if self.capture.is_some() {
            ui.label(t(
                "F tuşu tek başına da olur. Harf ve rakamda Ctrl+Shift ya da \
                 Alt+Shift kullan. Vazgeçmek için Esc.",
                "An F key can be used on its own. With letters and digits, add \
                 Ctrl+Shift or Alt+Shift. Press Esc to cancel.",
            ));
        }
        ui.add_space(4.0);
        ui.checkbox(
            &mut self.key_sound,
            t("Kısayola basınca kısa bir ses duy", "Play a short sound when I press a shortcut"),
        );
        note(
            ui,
            t(
                "Açılınca yükselen, kapanınca alçalan bir ses. Yalnızca sen \
                 duyarsın.",
                "It rises when something turns on and falls when it turns off. Only \
                 you hear it.",
            ),
        );
    }

    /// Yeni kısayol için basılan tuşu alır.
    fn listen(&mut self, ui: &Ui) {
        let Some(which) = self.capture else { return };
        // Tüketilmezse Esc bütün ayarları kapatırdı.
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            (self.capture, self.refused) = (None, None);
            return;
        }
        let pressed = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key { key, pressed: true, repeat: false, modifiers: m, .. } => {
                    Hotkey::new(m.ctrl, m.alt, m.shift, key.name())
                }
                _ => None,
            })
        });
        match pressed {
            Some(Ok(key)) if self.keys[1 - which] == Some(key) => {
                self.refused = Some(say!(
                    "{key} öteki kısayolda kullanılıyor. Başka bir tane seç.",
                    "{key} is already your other shortcut. Choose another one."
                ));
            }
            Some(Ok(key)) => {
                self.keys[which] = Some(key);
                (self.capture, self.refused) = (None, None);
            }
            Some(Err(why)) => self.refused = Some(why.into()),
            None => {}
        }
    }

    fn update_tab(&mut self, ui: &mut Ui) {
        ui.checkbox(
            &mut self.check_updates,
            t(
                "Açılışta yeni sürüm var mı diye GitHub'a bak",
                "Check GitHub for a new version at start",
            ),
        );
        note(
            ui,
            t(
                "Programın internete tek bağlantısı budur. Hiçbir şey \
                 kendiliğinden inmez ve kurulmaz.",
                "This is the program's only internet connection. Nothing is \
                 downloaded or installed on its own.",
            ),
        );
        ui.label(self.version());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let busy = self.checking || self.read_only;
            self.ask(ui, !busy, t("Şimdi bak", "Check now"), Ask::CheckUpdate);
            if matches!(self.answer, Some(Answer::Newer(_))) {
                self.ask(
                    ui,
                    !self.read_only,
                    t("İndirme sayfasını aç", "Open download page"),
                    Ask::OpenReleases,
                );
            }
        });
    }

    fn windows_tab(&mut self, ui: &mut Ui) {
        ui.label(t(
            "Programın çalışması için Windows'ta gerekenler",
            "What the program needs from Windows",
        ));
        note(
            ui,
            t(
                "Program bunları değiştirmez, yalnızca sayfalarını açar.",
                "The program does not change these, it only opens their pages.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            self.ask(ui, true, t("Mikrofon izni", "Microphone access"), Ask::OpenMicrophonePrivacy);
            self.ask(ui, true, t("Ses aygıtları", "Sound devices"), Ask::OpenSoundSettings);
        });
        ui.add_space(14.0);
        ui.label(t("Bilgisayarında tutulanlar", "What is kept on your computer"));
        note(
            ui,
            t(
                "Bir ayar dosyası ve yalnızca sen istersen Windows başlangıç \
                 kaydı. Hoparlör ayarları açıkken, ses çıkışını geri almak \
                 için bir kayıt daha. Sesin hiçbir yere yazılmaz.",
                "One settings file and, only if you ask for it, a Windows \
                 startup entry. While speaker settings are on, one more record \
                 used to restore your sound output. Your voice is never written \
                 anywhere.",
            ),
        );
        self.ask(
            ui,
            !self.read_only,
            t("Ayar klasörünü aç", "Open settings folder"),
            Ask::OpenSettingsFolder,
        );
    }

    fn about_tab(&mut self, ui: &mut Ui) {
        ui.label(format!("RST Voice Changer {}", env!("CARGO_PKG_VERSION")));
        note(
            ui,
            t(
                "Ücretsiz ve açık kaynaklı, MIT lisanslı. Sesin bilgisayarından \
                 çıkmaz; yapay zekâyla kimsenin sesi taklit edilmez.",
                "Free and open source under the MIT licence. Your voice never \
                 leaves your computer, and no one's voice is imitated with AI.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            self.ask(ui, !self.read_only, t("Kaynak kodu", "Source code"), Ask::OpenSource);
            self.ask(
                ui,
                !self.read_only,
                t("Sorun bildir", "Report a problem"),
                Ask::ReportProblem,
            );
            self.ask(ui, !self.read_only, t("Lisanslar", "Licences"), Ask::OpenLicences);
            if ui.button(t("Yardımı göster", "Show help")).clicked() {
                (self.help, self.shown) = (true, false);
            }
        });
        ui.add_space(14.0);
        ui.label("VB-CABLE");
        note(
            ui,
            t(
                "Değişen sesi Discord'a ve oyunlara taşıyan sanal ses kablosu. \
                 VB-Audio'nundur; bağışla desteklenir ve kaynak kodu kapalıdır.",
                "The virtual audio cable that carries your changed voice to \
                 Discord and games. It belongs to VB-Audio, runs on donations, \
                 and its source code is closed.",
            ),
        );
        self.ask(ui, !self.read_only, "www.vb-cable.com", Ask::OpenCableSite);
    }

    fn ask(&mut self, ui: &mut Ui, enabled: bool, text: &str, ask: Ask) {
        if ui.add_enabled(enabled, Button::new(text)).clicked() {
            self.asks.push(ask);
        }
    }

    fn version(&self) -> String {
        let mine = env!("CARGO_PKG_VERSION");
        match self.answer {
            _ if self.checking => t("GitHub'a bakılıyor…", "Checking GitHub…").into(),
            None => say!("Kullandığın sürüm {mine}", "You have version {mine}"),
            Some(Answer::Newer([a, b, c])) => {
                say!("{a}.{b}.{c} çıktı, sende {mine} var", "{a}.{b}.{c} is out, you have {mine}")
            }
            Some(Answer::Current) => {
                say!("En yeni sürümü kullanıyorsun: {mine}", "You have the latest version: {mine}")
            }
            Some(Answer::NoRelease) => {
                say!(
                    "GitHub'da henüz yayımlanmış sürüm yok, sende {mine} var",
                    "There is no release on GitHub yet, you have {mine}"
                )
            }
            Some(Answer::Failed) => t(
                "GitHub'a ulaşılamadı. Bağlantını denetleyip yeniden bak.",
                "GitHub could not be reached. Check your connection and try \
                 again.",
            )
            .into(),
        }
    }
}

pub(super) fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small());
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, window, window_of};
    use super::*;
    use crate::audio::live::State;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn open() -> Screen {
        let mut s = Screen { state: State::Muted, ..Default::default() };
        s.program.shown = true;
        s
    }

    #[test]
    fn the_gear_opens_settings_and_escape_closes_them() {
        let mut h = window(Screen::default());
        assert!(h.query_by_label("Güncelleme").is_none());
        h.get_by_role_and_label(Role::Button, "Ayarlar").click();
        h.run_steps(20);
        h.get_by_label("Güncelleme");
        h.key_press(Key::Escape);
        h.run_steps(20);
        assert!(!h.state().program.shown);
        assert!(h.query_by_label("Güncelleme").is_none());
    }

    #[test]
    fn every_button_asks_for_its_own_work() {
        let mut h = window(open());
        for (tab, label, ask) in [
            ("Program", "Windows açılınca başlat", Ask::Autostart(true)),
            ("Güncelleme", "Şimdi bak", Ask::CheckUpdate),
            ("Windows", "Mikrofon izni", Ask::OpenMicrophonePrivacy),
            ("Windows", "Ses aygıtları", Ask::OpenSoundSettings),
            ("Windows", "Ayar klasörünü aç", Ask::OpenSettingsFolder),
            ("Hakkında", "Kaynak kodu", Ask::OpenSource),
            ("Hakkında", "Sorun bildir", Ask::ReportProblem),
            ("Hakkında", "Lisanslar", Ask::OpenLicences),
            ("Hakkında", "www.vb-cable.com", Ask::OpenCableSite),
        ] {
            click(&mut h, tab);
            click(&mut h, label);
            assert_eq!(std::mem::take(&mut h.state_mut().program.asks), [ask], "{label}");
        }
        // Kutu, Windows kaydı gerçekten yazılana kadar işaretlenmez.
        assert!(!h.state().program.autostart);
        click(&mut h, "Program");
        click(&mut h, "Pencereyi kapatınca çalışmaya devam et");
        click(&mut h, "Güncelleme");
        click(&mut h, "Açılışta yeni sürüm var mı diye GitHub'a bak");
        let c = h.state().config();
        assert!(c.close_to_tray && !c.check_updates);
    }

    fn press(h: &mut Harness<'static, Screen>, with: Modifiers, key: Key) {
        h.key_press_modifiers(with, key);
        h.run_steps(5);
    }

    #[test]
    fn a_shortcut_is_chosen_by_pressing_it() {
        let (ctrl_alt, ctrl_shift) =
            (Modifiers::CTRL | Modifiers::ALT, Modifiers::CTRL | Modifiers::SHIFT);
        let mut h = window(open());
        click(&mut h, "Kısayollar");
        let mute = "Mikrofonu sustur ya da aç: Ctrl+Alt+F9";
        click(&mut h, mute);
        assert_eq!(h.state().program.capture, Some(0));

        // Kabul edilmeyen tuş nedenini yazar ve beklemeyi sürdürür.
        press(&mut h, ctrl_alt, Key::Q);
        h.get_by_label_contains("AltGr");
        press(&mut h, ctrl_alt, Key::F10);
        h.get_by_label_contains("öteki kısayolda kullanılıyor");
        press(&mut h, ctrl_shift, Key::M);
        h.get_by_label("Mikrofonu sustur ya da aç: Ctrl+Shift+M");
        assert_eq!(h.state().program.capture, None);
        assert_eq!(h.state().config().mute_key.unwrap().to_string(), "Ctrl+Shift+M");

        // Esc yalnızca tuş seçmeyi bırakır, ayarları kapatmaz.
        click(&mut h, "Efekti kapat ya da aç: Ctrl+Alt+F10");
        press(&mut h, Modifiers::NONE, Key::Escape);
        assert!(h.state().program.shown && h.state().program.capture.is_none());
        click(&mut h, "Efekti kapat ya da aç: Kaldır");
        h.get_by_label("Efekti kapat ya da aç: Seç");
        assert_eq!(h.state().config().effect_key, None);

        // Bölümden çıkmak da vazgeçmektir.
        click(&mut h, "Efekti kapat ya da aç: Seç");
        click(&mut h, "Program");
        assert_eq!(h.state().program.capture, None);
    }

    #[test]
    fn a_shortcut_held_by_another_program_is_told() {
        let mut s = open();
        s.program.taken = [true, false];
        let mut h = window(s);
        click(&mut h, "Kısayollar");
        h.get_by_label_contains("burada çalışmıyor");
    }

    #[test]
    fn a_new_version_is_told_in_the_window_and_can_be_put_off() {
        let mut s = Screen::default();
        s.program.answer = Some(Answer::Newer([0, 2, 0]));
        let mut h = window(s);
        h.get_by_label("Yeni sürüm çıktı: 0.2.0");
        click(&mut h, "İndirme sayfasını aç");
        assert_eq!(h.state().program.asks, [Ask::OpenReleases]);
        click(&mut h, "Sonra");
        assert!(h.query_by_label_contains("Yeni sürüm çıktı").is_none());
    }

    #[test]
    fn nothing_is_written_when_run_as_admin() {
        let mut s = open();
        s.program.read_only = true;
        let mut h = window(s);
        h.get_by_label_contains("yönetici olarak açtın");
        for (tab, label) in [
            ("Program", "Windows açılınca başlat"),
            ("Güncelleme", "Şimdi bak"),
            ("Windows", "Ayar klasörünü aç"),
            ("Hakkında", "Kaynak kodu"),
        ] {
            click(&mut h, tab);
            click(&mut h, label);
        }
        assert!(h.state().program.asks.is_empty());
    }

    #[test]
    fn settings_fit_in_narrow_windows() {
        for (w, height) in [(380.0, 420.0), (400.0, 780.0), (860.0, 560.0)] {
            for lang in [Lang::Turkish, Lang::English] {
                lang::set(lang);
                let mut h = window_of(vec2(w, height), open());
                for (tab, label) in [
                    ("Program", t("Windows açılınca başlat", "Start with Windows")),
                    (
                        t("Kısayollar", "Shortcuts"),
                        t("Mikrofonu sustur ya da aç: Kaldır", "Mute or unmute: Remove"),
                    ),
                    (
                        t("Güncelleme", "Updates"),
                        t(
                            "Açılışta yeni sürüm var mı diye GitHub'a bak",
                            "Check GitHub for a new version at start",
                        ),
                    ),
                    ("Windows", t("Ses aygıtları", "Sound devices")),
                    (t("Hakkında", "About"), t("Sorun bildir", "Report a problem")),
                ] {
                    click(&mut h, tab);
                    for name in [t("Kapat", "Close"), tab, label] {
                        let r = h.get_by_label(name).rect();
                        let inside = r.left() >= 0.0 && r.right() <= w && r.top() >= 0.0;
                        assert!(inside, "{w}x{height} {name}: {r:?}");
                    }
                }
            }
        }
    }
}
