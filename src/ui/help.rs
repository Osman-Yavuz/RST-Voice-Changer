//! İlk açılış yardımı: üç adım, hepsi bir arada. Biten adımı program kendisi işaretler.

use super::settings::{Ask, note, panel};
use super::theme::{self, Tone};
use super::{Screen, choose, level_bar};
use crate::audio::devices;
use crate::audio::live::State;
use eframe::egui::{
    Align2, Button, FontId, RichText, Role, ScrollArea, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo,
    vec2,
};

impl Screen {
    pub(super) fn help(&mut self, ui: &mut Ui, view: Vec2) {
        if !self.program.help {
            return;
        }
        let (done, closed) = panel(ui, view, "yardim", |ui, wide, high| {
            ui.label(RichText::new("Hoş geldin").font(theme::display(30.0)));
            note(
                ui,
                "Sesin hazır olsun diye üç adım. Program sesini kaydetmez, internete göndermez.",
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
            let text = RichText::new("Başla").size(18.0).color(tone.back);
            let button = Button::new(text).fill(tone.ink).min_size(super::SWITCH);
            // Yazıyı ortalayan, yatay dizilimdir.
            ui.horizontal(|ui| ui.add(button).clicked()).inner
        });
        if done || closed {
            self.program.help = false;
        }
    }

    fn steps(&mut self, ui: &mut Ui) {
        let tone = Tone { back: ui.visuals().window_fill, ink: theme::tone("").ink };
        let cable = devices::cable(&self.devices).is_some();
        step(ui, tone, 1, self.ear.heard, "Mikrofonunu seç", |ui| {
            let wide = ui.available_width();
            let pick = &mut self.setup.microphone;
            let rect = choose(ui, "Mikrofon", &self.devices, true, pick, wide);
            level_bar(ui, rect, tone, self.ear.level);
            ui.add_space(8.0);
            note(
                ui,
                match &self.state {
                    State::Running { .. } if self.ear.heard => "Sesin geliyor.",
                    State::Running { .. } => "Konuş, kutunun içindeki çubuk oynasın.",
                    State::Muted => "Mikrofonu susturmuşsun. Açınca buradaki çubuk oynar.",
                    _ if !cable => "Çubuk, ikinci adım tamamlanınca oynar.",
                    _ => "Mikrofon açılıyor.",
                },
            );
        });
        step(ui, tone, 2, cable, "Ses kablosu hazır olsun", |ui| {
            if cable {
                note(ui, "VB-CABLE kurulu. Değişen sesini öteki programlara o taşır.");
            } else {
                note(
                    ui,
                    "Değişen sesini öteki programlara VB-CABLE taşır, bilgisayarında bulunamadı. \
                     Yeni kurduysan bilgisayarı yeniden başlat.",
                );
                if ui.button("VB-CABLE'ın sitesini aç").clicked() {
                    self.program.asks.push(Ask::OpenCableSite);
                }
            }
        });
        step(ui, tone, 3, false, "Discord'da CABLE Output'u seç", |ui| {
            note(
                ui,
                "Discord'un ayarlarında Ses bölümünü aç, giriş aygıtı olarak CABLE Output'u seç. \
                 Oyunlarda da mikrofon olarak onu seçersin.",
            );
        });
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
            let state = if done { "tamam" } else { "bekliyor" };
            WidgetInfo::labeled(Role::Label, true, format!("{number}. adım {state}"))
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
    use eframe::egui::Key;
    use egui_kittest::kittest::Queryable;

    fn device(name: &str, input: bool, cable: bool) -> Device {
        Device { id: name.into(), name: name.into(), input, default: true, cable }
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

    /// Kapatma düğmesi en küçük pencerede de kaydırmadan görünür.
    #[test]
    fn help_fits_in_small_windows() {
        for (w, height) in [(380.0, 420.0), (400.0, 780.0), (860.0, 560.0)] {
            let h = window_of(vec2(w, height), first(State::Waiting(Problem::NoCable), false));
            for name in ["Hoş geldin", "Başla"] {
                let r = h.get_by_label(name).rect();
                let fits = r.left() >= 0.0 && r.right() <= w && r.top() >= 0.0;
                assert!(fits && r.bottom() <= height, "{w}x{height} {name}: {r:?}");
            }
        }
    }
}
