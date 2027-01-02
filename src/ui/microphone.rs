//! Mikrofon sekmesi: aygıt seçimi, susturma, ekolayzır ve sesin bütün ayarları.

use super::board::{Dial, Form, Group, bar, chips, decibels, dials, equalizer};
use super::{SWITCH, Screen, choose, level_bar, theme};
use crate::audio::live::State;
use crate::dsp::microphone::*;
use crate::lang::t;
use eframe::egui::{Button, Checkbox, RichText, Ui, Vec2, vec2};

fn groups() -> [Group; 3] {
    let hertz = |v: i16| if v == 0 { t("kapalı", "off").into() } else { format!("{v} Hz") };
    let level = |at, name, tip| Dial { at, name, tip, form: Form::Bar(decibels, 1) };
    [
        Group {
            name: t("Temizlik", "Clean-up"),
            dials: vec![
                bar(
                    DENOISE,
                    t("Gürültüyü azalt", "Reduce noise"),
                    t("Fan, klavye ve oda uğultusunu siler.", "Removes fans, keyboards and hum."),
                ),
                bar(
                    GATE,
                    t("Sessizken kapat", "Close when quiet"),
                    t(
                        "Konuşmadığın anlarda mikrofonu kısar. Sözün başı yutuluyorsa azalt.",
                        "Turns the microphone down while you are not talking. Lower it if the \
                         start of your words gets cut.",
                    ),
                ),
                bar(
                    ROOM,
                    t("Oda yankısını azalt", "Reduce room echo"),
                    t(
                        "Boş ya da büyük odada sesin uzaktan gelir gibi duyulmasını azaltır.",
                        "Makes you sound closer in an empty or large room.",
                    ),
                ),
                bar(
                    POP,
                    t("Patlamaları yumuşat", "Soften pops"),
                    t(
                        "\"P\" ve \"B\" derken mikrofona üflenen havayı bastırır.",
                        "Softens the puff of air from \"P\" and \"B\".",
                    ),
                ),
                Dial {
                    at: LOW_CUT,
                    name: t("Alçak sesleri kes", "Cut low rumble"),
                    tip: t(
                        "Masa darbesi ve trafik uğultusu bu frekansın altında kalır. 80 Hz çoğu \
                         ses için uygundur.",
                        "Desk bumps and traffic sit below this frequency. 80 Hz suits most voices.",
                    ),
                    form: Form::Bar(hertz, 10),
                },
                Dial {
                    at: HUM,
                    name: t("Elektrik vızıltısı", "Electric hum"),
                    tip: t(
                        "Kablodan gelen sürekli vızıltıyı siler. Türkiye ve Avrupa 50 Hz, \
                         Amerika 60 Hz.",
                        "Removes a steady buzz from the wiring. 50 Hz in Europe, 60 Hz in America.",
                    ),
                    form: Form::List(vec![(0, t("Kapalı", "Off")), (50, "50 Hz"), (60, "60 Hz")]),
                },
            ],
        },
        Group {
            name: t("Ses düzeyi", "Loudness"),
            dials: vec![
                level(
                    GAIN,
                    t("Mikrofonu yükselt", "Boost microphone"),
                    t(
                        "Kısık mikrofonu 30 dB'e kadar yükseltir.",
                        "Raises a quiet microphone by up to 30 dB.",
                    ),
                ),
                bar(
                    AUTO_LEVEL,
                    t("Düzeyi kendi ayarla", "Automatic level"),
                    t(
                        "Yaklaşıp uzaklaşsan da sesin aynı yükseklikte kalır.",
                        "Keeps your voice equally loud when you move closer or away.",
                    ),
                ),
                bar(
                    EVEN,
                    t("Fısıltı ile bağırmayı denkleştir", "Even out whispers and shouts"),
                    t(
                        "Yüksek anları kısar, kısık sözleri öne çıkarır.",
                        "Lowers the loud moments and brings up quiet words.",
                    ),
                ),
                level(
                    OUTPUT,
                    t("Giden sesin düzeyi", "Outgoing level"),
                    t(
                        "Ses efektinden sonra uygulanır; karşı tarafın duyduğu yüksekliktir.",
                        "Applied after the voice effect; this is how loud the others hear you.",
                    ),
                ),
            ],
        },
        Group {
            name: t("Ton", "Tone"),
            dials: vec![
                bar(
                    WARM,
                    t("Sıcaklık", "Warmth"),
                    t("Radyo sunucusu gibi dolgunluk katar.", "Adds the fullness of a radio host."),
                ),
                bar(
                    PRESENCE,
                    t("Anlaşılırlık", "Clarity"),
                    t(
                        "Sözleri oyunun ve müziğin önüne çıkarır.",
                        "Lifts words above games and music.",
                    ),
                ),
                bar(
                    AIR,
                    t("Ferahlık", "Air"),
                    t("En tiz bölümü açar.", "Opens up the very top of your voice."),
                ),
                bar(
                    SOFT_S,
                    t("\"S\" seslerini yumuşat", "Soften \"S\" sounds"),
                    t(
                        "Islıklı \"S\" ve \"Ş\" seslerini bastırır.",
                        "Tames hissing \"S\" and \"Sh\".",
                    ),
                ),
            ],
        },
    ]
}

impl Screen {
    pub(super) fn microphone(&mut self, ui: &mut Ui, view: Vec2) {
        let mouth = ((self.ear.level - 0.25) / 0.75).max(0.0);
        self.board(
            ui,
            view,
            ("mikrofon", mouth),
            |s, ui| s.microphone_choices(ui),
            |s, ui, size| equalizer(ui, s.shade, size, &mut s.mic.bands),
            |s, ui| {
                // Gürültü azaltmanın anahtarı ayrı durur; sürgünün sıfırı onu kapatır.
                let strength = s.mic.knobs[DENOISE];
                let shown = if s.denoise { strength } else { 0 };
                s.mic.knobs[DENOISE] = shown;
                dials(ui, s.shade, &KNOBS, &mut s.mic.knobs, &groups());
                let now = s.mic.knobs[DENOISE];
                s.denoise = now > 0;
                if now == 0 {
                    s.mic.knobs[DENOISE] = strength;
                }
            },
        );
    }

    fn microphone_choices(&mut self, ui: &mut Ui) {
        let title = match self.state {
            State::Running { .. } => t("Mikrofonun açık", "Your microphone is on"),
            _ => self.headline(),
        };
        ui.label(RichText::new(title).font(theme::display(30.0)));
        self.trouble(ui);
        let full = ui.available_width();
        let (name, pick) = (t("Mikrofon", "Microphone"), &mut self.setup.microphone);
        let rect = choose(ui, name, &self.devices, true, pick, full);
        if matches!(self.state, State::Running { .. }) {
            level_bar(ui, rect, self.shade, self.ear.level);
        }
        ui.add_space(4.0);
        choose(ui, t("Gittiği yer", "Goes to"), &self.devices, false, &mut self.setup.output, full);
        ui.horizontal_wrapped(|ui| {
            self.mute(ui);
            self.hear_myself(ui);
        });
        self.advice(ui);
        ui.add_space(6.0);
        ui.heading(t("Hazır ayarlar", "Ready-made settings"));
        let chosen = READY.iter().position(|r| self.denoise && r.over(&self.mic) == self.mic);
        if let Some(i) = chips(ui, self.shade, READY.iter().map(|r| r.names), chosen) {
            (self.mic, self.denoise) = (READY[i].over(&self.mic), true);
        }
        if (self.mic, self.denoise) != (START, true)
            && ui
                .add(Button::new(t("İlk hâline döndür", "Reset")).min_size(vec2(0.0, SWITCH.y)))
                .clicked()
        {
            (self.mic, self.denoise) = (START, true);
        }
    }

    pub(super) fn hear_myself(&mut self, ui: &mut Ui) {
        ui.add(Checkbox::new(&mut self.setup.monitor, t("Kendimi duy", "Hear myself")))
            .on_hover_text(t(
                "Kulaklık tak; hoparlörde ses çınlar.",
                "Use headphones; speakers will cause feedback.",
            ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, running, window};
    use super::super::{Tab, settings};
    use super::*;
    use eframe::egui::Key;
    use eframe::egui::accesskit::{Role, Toggled};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    fn open() -> Harness<'static, Screen> {
        window(Screen { tab: Tab::Microphone, state: running(), ..Default::default() })
    }

    #[test]
    fn every_setting_is_on_the_page() {
        let h = open();
        let bars = h.query_all_by_role(Role::Slider).count();
        // Vızıltı bir listedir, ötekiler sürgü; on tanesi ekolayzırındır.
        assert_eq!(bars, KNOBS.len() - 1 + 10);
        h.get_by_label("Elektrik vızıltısı");
        let mut seen: Vec<usize> =
            groups().iter().flat_map(|g| g.dials.iter().map(|d| d.at)).collect();
        seen.sort();
        assert_eq!(seen, (0..KNOBS.len()).collect::<Vec<_>>());
    }

    #[test]
    fn a_ready_setting_keeps_your_own_level() {
        let mut h = open();
        h.state_mut().mic.knobs[GAIN] = 9;
        click(&mut h, "Yayıncı");
        let mic = h.state().mic;
        assert_eq!((mic.knobs[GAIN], mic.knobs[EVEN]), (9, 70));
        let chip = h.get_by_role_and_label(Role::Button, "Yayıncı");
        assert_eq!(chip.accesskit_node().toggled(), Some(Toggled::True));
        click(&mut h, "İlk hâline döndür");
        assert_eq!(h.state().mic, START);
        assert!(h.query_by_label("İlk hâline döndür").is_none());
    }

    #[test]
    fn the_noise_slider_at_zero_switches_it_off_and_remembers_the_strength() {
        let mut h = open();
        h.state_mut().mic.knobs[DENOISE] = 60;
        h.state_mut().denoise = false;
        h.run_steps(5);
        assert!(!h.state().denoise);
        assert_eq!(h.state().mic.knobs[DENOISE], 60);
        h.get_by_role_and_label(Role::Slider, "Gürültüyü azalt").focus();
        h.run_steps(2);
        h.key_press(Key::ArrowRight);
        h.run_steps(5);
        assert!(h.state().denoise && h.state().mic.knobs[DENOISE] < 10);
    }

    #[test]
    fn the_equalizer_works_from_the_keyboard() {
        let mut h = open();
        h.get_by_role_and_label(Role::Slider, "1k").focus();
        h.run_steps(2);
        for _ in 0..3 {
            h.key_press(Key::ArrowUp);
            h.run_steps(2);
        }
        assert_eq!(h.state().mic.bands, [0, 0, 0, 0, 0, 3, 0, 0, 0, 0]);
    }

    #[test]
    fn a_loud_microphone_is_told_here_too() {
        let mut h = open();
        for _ in 0..20 {
            let meters = crate::audio::shared::Meters { input_peak: 1.0, ..Default::default() };
            h.state_mut().hear(meters, 0.03);
        }
        h.run_steps(5);
        click(&mut h, "Windows ses ayarını aç");
        assert_eq!(h.state().program.asks, [settings::Ask::OpenSoundSettings]);
    }

    #[test]
    fn names_are_said_in_words() {
        assert_eq!(super::super::board::percent(0), "kapalı");
        assert_eq!(decibels(6), "+6 dB");
    }
}
