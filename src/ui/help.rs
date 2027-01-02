//! İlk açılış yardımı: üç adım, hepsi bir arada. Biten adımı program kendisi işaretler.

use super::settings::{Ask, note, panel};
use super::theme::{self, Tone};
use super::{Screen, choose, level_bar};
use crate::audio::devices;
use crate::audio::live::State;
use crate::lang::{say, t};
use eframe::egui::{
    Align, Align2, Button, FontId, Layout, RichText, Role, ScrollArea, Sense, Shape, Stroke, Ui,
    Vec2, WidgetInfo, vec2,
};

impl Screen {
    pub(super) fn help(&mut self, ui: &mut Ui, view: Vec2) {
        if !self.program.help {
            return;
        }
        let (done, closed) = panel(ui, view, "yardim", |ui, wide, high| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t("Hoş geldin", "Welcome")).font(theme::display(30.0)));
                let right = Layout::right_to_left(Align::Center);
                ui.with_layout(right, |ui| self.program.languages(ui));
            });
            note(
                ui,
                t(
                    "Sesin hazır olsun diye üç adım. Program sesini kaydetmez, \
                     internete göndermez.",
                    "Three steps to get your voice ready. The program never \
                     records your voice or sends it to the internet.",
                ),
            );
            ui.scope(|ui| {
                let low = (high - 170.0).clamp(110.0, 600.0);
                ui.set_max_height(low);
                ScrollArea::vertical().min_scrolled_height(low).show(ui, |ui| {
                    // Kaydırma çubuğu kutuların üstüne binmesin.
                    ui.set_width(wide - 14.0);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    self.steps(ui);
                });
            });
            ui.add_space(6.0);
            let tone = Tone { back: ui.visuals().window_fill, ink: theme::tone("").ink };
            let text = RichText::new(t("Başla", "Start")).size(18.0).color(tone.back);
            let button = Button::new(text).fill(tone.ink).min_size(super::SWITCH);
            // Yazıyı ortalayan, yatay dizilimdir.
            ui.horizontal(|ui| ui.add(button).clicked()).inner
        });
        if done || closed {
            self.program.help = false;
        }
    }

    /// Kapanmadan önceki soru.
    pub(super) fn leave(&mut self, ui: &mut Ui, view: Vec2) {
        let (chosen, outside) = panel(ui, view, "kapanis", |ui, _, _| {
            let title = t("Program kapansın mı?", "Close the program?");
            ui.label(RichText::new(title).font(theme::display(26.0)));
            ui.label(t(
                "Karşı taraf artık seni duymaz. Discord'da ve oyunlarda kendi mikrofonunu \
                 yeniden seç.",
                "The others will no longer hear you. Choose your own microphone again in Discord \
                 and in games.",
            ));
            let mut never = !self.program.warn_close;
            ui.checkbox(&mut never, t("Bir daha sorma", "Don't ask again"));
            self.program.warn_close = !never;
            ui.add_space(6.0);
            let back = ui.visuals().window_fill;
            let text = RichText::new(t("Programı kapat", "Close program")).color(back);
            let close = Button::new(text).fill(theme::tone("").ink).min_size(super::SWITCH);
            let stay = Button::new(t("Vazgeç", "Cancel")).min_size(super::SWITCH);
            ui.horizontal_wrapped(|ui| {
                let close = ui.add(close).clicked();
                let stay = ui.add(stay).clicked();
                close.then_some(true).or(stay.then_some(false))
            })
            .inner
        });
        if chosen == Some(true) {
            self.program.asks.push(Ask::Quit);
        }
        if chosen.is_some() || outside {
            self.program.leaving = false;
        }
    }

    fn steps(&mut self, ui: &mut Ui) {
        let tone = Tone { back: ui.visuals().window_fill, ink: theme::tone("").ink };
        let cable = devices::cable(&self.devices).is_some();
        step(ui, tone, 1, self.ear.heard, t("Mikrofonunu seç", "Choose your microphone"), |ui| {
            let wide = ui.available_width();
            let pick = &mut self.setup.microphone;
            let rect = choose(ui, t("Mikrofon", "Microphone"), &self.devices, true, pick, wide);
            level_bar(ui, rect, tone, self.ear.level);
            ui.add_space(8.0);
            note(
                ui,
                match &self.state {
                    State::Running { .. } if self.ear.heard => {
                        t("Sesin geliyor.", "I can hear you.")
                    }
                    State::Running { .. } => t(
                        "Konuş, kutunun içindeki çubuk oynasın.",
                        "Say something and watch the bar under the box.",
                    ),
                    State::Muted => t(
                        "Mikrofonu susturmuşsun. Açınca buradaki çubuk oynar.",
                        "You are muted. The bar moves once you unmute.",
                    ),
                    _ if !cable => t(
                        "Çubuk, ikinci adım tamamlanınca oynar.",
                        "The bar moves once step two is done.",
                    ),
                    _ => t("Mikrofon açılıyor.", "Opening the microphone."),
                },
            );
        });
        step(ui, tone, 2, cable, t("Ses kablosu hazır olsun", "Get the audio cable ready"), |ui| {
            if cable {
                note(
                    ui,
                    t(
                        "VB-CABLE kurulu. Değişen sesini öteki programlara o taşır.",
                        "VB-CABLE is installed. It carries your changed voice to \
                         other programs.",
                    ),
                );
            } else {
                note(
                    ui,
                    t(
                        "Değişen sesini öteki programlara VB-CABLE taşır, \
                         bilgisayarında bulunamadı. Yeni kurduysan bilgisayarı \
                         yeniden başlat.",
                        "VB-CABLE carries your changed voice to other programs, \
                         and it was not found on this computer. If you just \
                         installed it, restart the computer.",
                    ),
                );
                if ui.button(t("VB-CABLE'ın sitesini aç", "Open the VB-CABLE site")).clicked() {
                    self.program.asks.push(Ask::OpenCableSite);
                }
            }
        });
        step(
            ui,
            tone,
            3,
            false,
            t("Discord'da CABLE Output'u seç", "Choose CABLE Output in Discord"),
            |ui| {
                note(
                    ui,
                    t(
                        "Discord'un ayarlarında Ses bölümünü aç, giriş aygıtı \
                         olarak CABLE Output'u seç. Oyunlarda da mikrofon olarak \
                         onu seçersin.",
                        "Open the Voice page in Discord's settings and choose CABLE \
                         Output as the input device. In games, choose it as your \
                         microphone too.",
                    ),
                );
            },
        );
    }
}

/// Numaralı bir adım; bitince numaranın yerine işaret gelir.
fn step(
    ui: &mut Ui,
    tone: Tone,
    number: usize,
    done: bool,
    title: &str,
    add: impl FnOnce(&mut Ui),
) {
    ui.horizontal_top(|ui| {
        let (rect, r) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        let (p, at) = (ui.painter(), rect.center());
        if done {
            p.circle_filled(at, 14.0, tone.ink);
            let tick = vec![at + vec2(-6.0, 0.0), at + vec2(-1.5, 4.5), at + vec2(6.5, -5.0)];
            p.add(Shape::line(tick, Stroke::new(3.0, tone.back)));
        } else {
            p.circle_stroke(at, 13.0, Stroke::new(2.0, tone.ink));
            let font = FontId::proportional(15.0);
            p.text(at, Align2::CENTER_CENTER, number, font, tone.ink);
        }
        r.widget_info(|| {
            let state = if done { t("tamam", "done") } else { t("bekliyor", "to do") };
            WidgetInfo::labeled(
                Role::Label,
                true,
                say!("{number}. adım {state}", "Step {number} {state}"),
            )
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.heading(title);
            add(ui);
        });
    });
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, running, window, window_of};
    use super::*;
    use crate::audio::devices::{Device, Problem};
    use crate::config::Config;
    use crate::lang::{self, Lang};
    use eframe::egui::Key;
    use egui_kittest::kittest::Queryable;

    fn device(name: &str, input: bool, cable: bool) -> Device {
        Device { id: name.into(), name: name.into(), input, default: true, cable, digital: false }
    }

    fn first(state: State, cable: bool) -> Screen {
        let mut s = Screen { state, ..Screen::from_config(&Config::default()) };
        s.devices.push(device("Masa mikrofonu", true, false));
        if cable {
            s.devices.push(device("CABLE Input (VB-Audio Virtual Cable)", false, true));
        }
        s
    }

    #[test]
    fn help_comes_once_and_ticks_what_is_ready() {
        let mut h = window(first(running(), true));
        h.get_by_label("1. adım bekliyor");
        h.get_by_label("2. adım tamam");
        h.state_mut().ear.hear(Some("Mikrofon"), 0.3, 0.03);
        h.run_steps(5);
        h.get_by_label("1. adım tamam");
        h.get_by_label("Sesin geliyor.");
        assert!(!h.state().config().helped);
        click(&mut h, "Başla");
        assert!(h.query_by_label("Hoş geldin").is_none());
        // Dosyaya yazılır ve bir daha çıkmaz.
        let saved = h.state().config();
        assert!(saved.helped && !Screen::from_config(&saved).program.help);
    }

    #[test]
    fn a_missing_cable_is_told_with_a_way_to_get_it() {
        let mut h = window(first(State::Waiting(Problem::NoCable), false));
        h.get_by_label("2. adım bekliyor");
        h.get_by_label_contains("ikinci adım tamamlanınca");
        // Aynı düğme arkadaki pencerede de vardır; öndeki sonra çizilir.
        h.query_all_by_label("VB-CABLE'ın sitesini aç").last().unwrap().click();
        h.run_steps(5);
        assert_eq!(h.state().program.asks, [Ask::OpenCableSite]);
    }

    #[test]
    fn help_closes_with_escape_and_opens_again_from_settings() {
        let mut h = window(first(running(), true));
        h.key_press(Key::Escape);
        h.run_steps(5);
        assert!(!h.state().program.help);
        click(&mut h, "Ayarlar");
        click(&mut h, "Hakkında");
        click(&mut h, "Yardımı göster");
        h.get_by_label("Hoş geldin");
        assert!(!h.state().program.shown);
    }

    #[test]
    fn the_language_changes_at_once_and_is_remembered() {
        let mut h = window(first(running(), true));
        click(&mut h, "English");
        h.get_by_label("Welcome");
        h.get_by_label("Step 2 done");
        assert_eq!(h.state().config().language, Some(Lang::English));
        click(&mut h, "Türkçe");
        h.get_by_label("Hoş geldin");
    }

    fn leaving() -> Screen {
        let mut s = Screen { state: running(), ..Default::default() };
        s.program.leaving = true;
        s
    }

    #[test]
    fn closing_is_asked_once_and_can_be_left_out() {
        let mut h = window(leaving());
        h.get_by_label_contains("Karşı taraf artık seni duymaz");
        click(&mut h, "Vazgeç");
        assert!(!h.state().program.leaving && h.state().program.asks.is_empty());
        assert!(h.state().leaving_matters());

        h.state_mut().program.leaving = true;
        h.run_steps(5);
        click(&mut h, "Bir daha sorma");
        click(&mut h, "Programı kapat");
        assert_eq!(h.state().program.asks, [Ask::Quit]);
        assert!(!h.state().config().warn_close && !h.state().leaving_matters());
    }

    #[test]
    fn closing_is_not_asked_when_no_one_would_notice() {
        let mut s = Screen { state: State::Waiting(Problem::NoCable), ..Default::default() };
        assert!(!s.leaving_matters());
        s.state = running();
        assert!(s.leaving_matters());
        s.state = State::Muted;
        assert!(!s.leaving_matters(), "kablo kurulu değil");
        s.devices.push(device("CABLE Input (VB-Audio Virtual Cable)", false, true));
        assert!(s.leaving_matters());
        // Ses yalnızca hoparlörden çıkıyorsa karşıda kimse yoktur.
        s.devices.push(device("Hoparlör", false, false));
        s.setup.output = Some("Hoparlör".into());
        assert!(!s.leaving_matters());
    }

    #[test]
    fn the_question_fits_in_the_smallest_window() {
        for lang in [Lang::Turkish, Lang::English] {
            lang::set(lang);
            let h = window_of(vec2(380.0, 420.0), leaving());
            for name in [t("Programı kapat", "Close program"), t("Vazgeç", "Cancel")] {
                let r = h.get_by_label(name).rect();
                assert!(
                    r.left() >= 0.0 && r.right() <= 380.0 && r.bottom() <= 420.0,
                    "{name}: {r:?}"
                );
            }
        }
    }

    /// Kapatma düğmesi en küçük pencerede de kaydırmadan görünür.
    #[test]
    fn help_fits_in_small_windows() {
        for (w, height) in [(380.0, 420.0), (400.0, 780.0), (860.0, 560.0)] {
            for lang in [Lang::Turkish, Lang::English] {
                lang::set(lang);
                let h = window_of(vec2(w, height), first(State::Waiting(Problem::NoCable), false));
                for name in [t("Hoş geldin", "Welcome"), t("Başla", "Start"), "English", "Türkçe"]
                {
                    let r = h.get_by_label(name).rect();
                    let fits = r.left() >= 0.0 && r.right() <= w && r.top() >= 0.0;
                    assert!(fits && r.bottom() <= height, "{w}x{height} {name}: {r:?}");
                }
            }
        }
    }
}
