//! Hoparlör sekmesi: bilgisayarın çaldığı bütün sesler. Mikrofona dokunmaz.

use super::board::{Dial, Form, Group, bar, chips, decibels, dials, equalizer};
use super::settings::Ask;
use super::{SWITCH, Screen, pick_from, slider, theme};
use crate::audio::route::{SpeakerProblem, SpeakerState, pick_idle, pick_output};
use crate::dsp::speaker::*;
use crate::lang::{say, t};
use eframe::egui::{Button, RichText, Stroke, Ui, Vec2, vec2};

fn groups() -> Vec<Group> {
    let named = |names: &mut dyn Iterator<Item = [&'static str; 2]>| {
        let all = names.enumerate().map(|(i, [tr, en])| (i as i16 + 1, t(tr, en)));
        std::iter::once((0, t("Kapalı", "Off"))).chain(all).collect::<Vec<_>>()
    };
    let word =
        |at, name, tip, words: fn(i16) -> String| Dial { at, name, tip, form: Form::Bar(words, 1) };
    vec![
        Group {
            name: t("Bas ve tiz", "Bass and treble"),
            dials: vec![
                bar(
                    BASS,
                    t("Bas", "Bass"),
                    t(
                        "Davul ve patlamaları güçlendirir.",
                        "Gives drums and explosions more weight.",
                    ),
                ),
                bar(
                    DEEP,
                    t("Küçük hoparlörde bas", "Bass on small speakers"),
                    t(
                        "Dizüstü hoparlörünün veremediği bası duyurur.",
                        "Makes bass audible on laptop speakers that can't play it.",
                    ),
                ),
                bar(
                    CLEAR,
                    t("Netlik", "Clarity"),
                    t("Sesin üstündeki perdeyi kaldırır.", "Lifts the veil off the sound."),
                ),
                bar(
                    REPAIR,
                    t("Tizleri onar", "Restore treble"),
                    t(
                        "Sıkıştırılmış müziğin yitirdiği en tiz bölümü tamamlar.",
                        "Fills in the top end that compressed music has lost.",
                    ),
                ),
            ],
        },
        Group {
            name: t("Duyulurluk", "Listening"),
            dials: vec![
                bar(
                    SPEECH,
                    t("Konuşmayı öne çıkar", "Bring out speech"),
                    t(
                        "Filmde ve yayında sözler netleşir.",
                        "Makes dialogue clearer in films and streams.",
                    ),
                ),
                bar(
                    NIGHT,
                    t("Gece modu", "Night mode"),
                    t(
                        "Patlamaları kısar, fısıltıları duyurur. Oyunda ayak sesleri de öne çıkar.",
                        "Softens explosions and lifts whispers. Also brings out footsteps in games.",
                    ),
                ),
                bar(
                    FULL,
                    t("Kısık dinlerken dolgunluk", "Fuller at low volume"),
                    t(
                        "Ses kısıkken kulağın yitirdiği bas ve tizi geri getirir.",
                        "Brings back the bass and treble your ears lose at low volume.",
                    ),
                ),
            ],
        },
        Group {
            name: t("Genişlik", "Width"),
            dials: vec![
                word(
                    WIDTH,
                    t("Sahne genişliği", "Stage width"),
                    t(
                        "En solda iki kulak aynı sesi duyar.",
                        "At the far left both ears hear the same.",
                    ),
                    |v| match v {
                        -100 => t("tek kanal", "mono").into(),
                        0 => t("olduğu gibi", "as it is").into(),
                        v if v < 0 => {
                            let v = -v;
                            say!("%{v} dar", "{v}% narrower")
                        }
                        _ => say!("%{v} geniş", "{v}% wider"),
                    },
                ),
                bar(
                    SURROUND,
                    t("Çevresel ses", "Surround"),
                    t("Ses iki hoparlörün dışına taşar.", "Sound reaches beyond the two speakers."),
                ),
                bar(
                    CROSSFEED,
                    t("Kulaklık rahatlığı", "Headphone comfort"),
                    t(
                        "Hoparlör dinler gibi, her kulağa öteki yandan da biraz ses verir. Uzun \
                         dinlemede yormaz.",
                        "Lets each ear hear a little of the other side, like speakers do. Less \
                         tiring over long sessions.",
                    ),
                ),
            ],
        },
        Group {
            name: t("Ortam ve özel efekt", "Environment and special effect"),
            dials: vec![
                Dial {
                    at: PLACE,
                    name: t("Ortam", "Environment"),
                    tip: t(
                        "Ses seçtiğin yerde çalıyormuş gibi duyulur.",
                        "Sounds as if it plays in the place you choose.",
                    ),
                    form: Form::List(named(&mut PLACES.iter().map(|p| p.names))),
                },
                bar(
                    PLACE_AMOUNT,
                    t("Ortamın gücü", "Environment strength"),
                    t("Yankının payı.", "How much echo you hear."),
                ),
                Dial {
                    at: SPECIAL,
                    name: t("Özel efekt", "Special effect"),
                    tip: t("Müziği eğlence için değiştirir.", "Changes music just for fun."),
                    form: Form::List(named(&mut SPECIALS.iter().copied())),
                },
                bar(
                    SPECIAL_AMOUNT,
                    t("Özel efektin gücü", "Special effect strength"),
                    t("Efektin payı.", "How much of the effect you hear."),
                ),
            ],
        },
        Group {
            name: t("Karaoke", "Karaoke"),
            dials: vec![
                bar(
                    VOCALS,
                    t("Şarkıcıyı kıs", "Lower the singer"),
                    t(
                        "Ortadaki sesi siler. Çoğu şarkıda işe yarar, hepsinde değil.",
                        "Removes the sound in the middle. Works on most songs, not all.",
                    ),
                ),
                word(
                    KEY,
                    t("Şarkının tonu", "Song key"),
                    t(
                        "Hızı değişmeden inceltir ya da kalınlaştırır; yarım ses.",
                        "Raises or lowers the song without changing its speed; in half tones.",
                    ),
                    |v| {
                        if v == 0 {
                            t("değişmiyor", "no change").into()
                        } else {
                            format!("{v:+}")
                        }
                    },
                ),
            ],
        },
        Group {
            name: t("Düzey", "Level"),
            dials: vec![
                word(
                    VOLUME,
                    t("Yükselt ya da kıs", "Boost or lower"),
                    t(
                        "Windows'un en yükseğinin üstüne çıkar; çatırdamasın diye sınırlanır.",
                        "Goes above the Windows maximum; a limiter keeps it from crackling.",
                    ),
                    decibels,
                ),
                word(
                    BALANCE,
                    t("Sol ve sağ", "Left and right"),
                    t("Bir kulağın az duyuyorsa kaydır.", "Move it if one ear hears less."),
                    |v| match v {
                        0 => t("ortada", "centred").into(),
                        v if v < 0 => {
                            let v = -v;
                            say!("sol %{v}", "left {v}%")
                        }
                        _ => say!("sağ %{v}", "right {v}%"),
                    },
                ),
            ],
        },
    ]
}

impl Screen {
    pub(super) fn speakers(&mut self, ui: &mut Ui, view: Vec2) {
        let mouth = self.speaker_mouth;
        self.board(
            ui,
            view,
            ("hoparlor", mouth),
            |s, ui| s.speaker_choices(ui),
            |s, ui, size| equalizer(ui, s.shade, size, &mut s.speaker.bands),
            |s, ui| dials(ui, s.shade, &KNOBS, &mut s.speaker.knobs, &groups()),
        );
    }

    fn speaker_choices(&mut self, ui: &mut Ui) {
        let title = match &self.speaker_state {
            SpeakerState::Off => t("Hoparlör ayarları kapalı", "Speaker settings are off"),
            SpeakerState::Starting => t("Ses açılıyor", "Starting the sound"),
            SpeakerState::Running { .. } => t("Hoparlör ayarları açık", "Speaker settings are on"),
            SpeakerState::Waiting(_) => {
                t("Hoparlör ayarları çalışmıyor", "Speaker settings are not working")
            }
        };
        ui.label(RichText::new(title).font(theme::display(30.0)));
        if let SpeakerState::Waiting(problem) = &self.speaker_state {
            ui.label(problem.text());
        }
        if self.program.read_only {
            ui.label(t(
                "Programı yönetici olarak açtın. Ses çıkışını değiştirmek için olağan biçimde aç.",
                "You opened the program as administrator. Open it normally to change the sound \
                 output.",
            ));
        }
        ui.horizontal(|ui| self.speaker_switch(ui));
        self.speaker_note(ui);

        let full = ui.available_width();
        let running = match &self.speaker_state {
            SpeakerState::Running { idle, output, level } => Some((idle, output, *level)),
            _ => None,
        };
        // Çalışırken Windows'un varsayılanı boş çıkıştır; asıl hoparlör durumdan okunur.
        let home = running.map(|(_, output, _)| output.id.clone());
        let home = home
            .or_else(|| self.devices.iter().find(|d| !d.input && d.default).map(|d| d.id.clone()));
        let none = || String::from(t("Yok", "None"));
        let usable: Vec<_> = self.devices.iter().filter(|d| !d.input && !d.cable).collect();
        let usual = pick_output(&self.devices, None, home.as_deref()).ok();
        let real =
            pick_output(&self.devices, self.speaker_setup.output.as_deref(), home.as_deref());
        let spare = real.ok().and_then(|real| pick_idle(&self.devices, None, real).ok());
        let usual = usual.map_or_else(none, |d| d.name.clone());
        let spare = spare.map_or_else(none, |d| d.name.clone());
        let level = running.and_then(|(_, _, level)| level);
        let setup = &mut self.speaker_setup;
        pick_from(ui, t("Hoparlörün", "Your speakers"), &usable, usual, &mut setup.output, full);
        pick_from(ui, t("Boş çıkış", "Idle output"), &usable, spare, &mut setup.idle, full);
        if let Some(level) = level {
            let mut now = (level * 100.0).round();
            let before = now;
            slider(
                ui,
                self.shade,
                vec2(full, 58.0),
                t("Hoparlörün Windows düzeyi", "Windows level of your speakers"),
                &mut now,
                (0.0..=100.0, 1.0),
                |v| say!("%{v:.0}", "{v:.0}%"),
            );
            if now != before {
                self.program.asks.push(Ask::SpeakerLevel(now as u8));
            }
        }

        ui.add_space(6.0);
        ui.heading(t("Hazır ayarlar", "Ready-made settings"));
        let chosen = READY.iter().position(|r| r.over(&self.speaker) == self.speaker);
        if let Some(i) = chips(ui, self.shade, READY.iter().map(|r| r.names), chosen) {
            self.speaker = READY[i].over(&self.speaker);
        }
        if self.speaker != START
            && ui
                .add(Button::new(t("İlk hâline döndür", "Reset")).min_size(vec2(0.0, SWITCH.y)))
                .clicked()
        {
            self.speaker = START;
        }
    }

    fn speaker_switch(&mut self, ui: &mut Ui) {
        let taken = self.speaker_state == SpeakerState::Waiting(SpeakerProblem::Taken);
        let text = if taken {
            t("Yeniden başlat", "Start again")
        } else if self.speaker_setup.on {
            t("Kapat", "Turn off")
        } else {
            t("Aç", "Turn on")
        };
        let button = Button::new(RichText::new(text).size(18.0).color(self.shade.back))
            .fill(self.shade.ink)
            .stroke(Stroke::NONE)
            .min_size(SWITCH);
        if ui.add_enabled(!self.program.read_only, button).clicked() {
            if taken {
                self.program.asks.push(Ask::RestartSpeaker);
            } else {
                self.speaker_setup.on = !self.speaker_setup.on;
            }
        }
        if taken && ui.add(Button::new(t("Kapat", "Turn off")).min_size(SWITCH)).clicked() {
            self.speaker_setup.on = false;
        }
    }

    /// Kapalıyken ne olacağını, açıkken ne olduğunu söyler.
    fn speaker_note(&self, ui: &mut Ui) {
        let small = |ui: &mut Ui, text: String| ui.label(RichText::new(text).small());
        match &self.speaker_state {
            SpeakerState::Off => {
                small(
                    ui,
                    t(
                        "Açınca Windows'un ses çıkışı geçici olarak boşta duran bir çıkış olur. \
                         Program sesi oradan alır, işler ve hoparlörüne verir. Kapatınca ya da \
                         program kapanınca eski hâline döner. Bilgisayarın sesi yaklaşık 50 ms \
                         gecikir.",
                        "While this is on, Windows sends sound to an output you don't use. The \
                         program takes it from there, changes it and plays it on your speakers. \
                         Everything goes back when you turn it off or close the program. All PC \
                         sound is delayed by about 50 ms.",
                    )
                    .into(),
                );
            }
            SpeakerState::Running { idle, .. } => {
                let ms = self.speaker_ms;
                let name = &idle.name;
                small(
                    ui,
                    say!(
                        "Gecikme {ms:.0} ms. Windows'ta seçili çıkış şimdi \"{name}\"; onun kendi \
                         hoparlörü varsa sesini kıs, yoksa ses iki yerden duyulur.",
                        "Delay {ms:.0} ms. Windows now shows \"{name}\" as the output. If that \
                         device has its own speakers, turn them down or you will hear everything \
                         twice."
                    ),
                );
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Tab;
    use super::super::tests::{click, window};
    use super::*;
    use crate::audio::devices::Device;
    use eframe::egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn device(name: &str, default: bool, digital: bool) -> Device {
        Device {
            id: name.into(),
            name: name.into(),
            input: false,
            default,
            cable: name == "CABLE",
            digital,
        }
    }

    fn open(state: SpeakerState) -> Harness<'static, Screen> {
        let mut s = Screen { tab: Tab::Speaker, speaker_state: state, ..Default::default() };
        s.speaker_setup.on = s.speaker_state != SpeakerState::Off;
        s.devices = vec![
            device("CABLE", false, false),
            device("Monitör", false, true),
            device("Kasa", true, false),
        ];
        window(s)
    }

    fn running() -> SpeakerState {
        SpeakerState::Running {
            idle: device("Monitör", true, true),
            output: device("Kasa", false, false),
            level: Some(0.4),
        }
    }

    #[test]
    fn every_setting_is_on_the_page() {
        let h = open(SpeakerState::Off);
        // Ortam ve özel efekt listedir; on sürgü ekolayzırındır.
        assert_eq!(h.query_all_by_role(Role::Slider).count(), KNOBS.len() - 2 + 10);
        let mut seen: Vec<usize> =
            groups().iter().flat_map(|g| g.dials.iter().map(|d| d.at)).collect();
        seen.sort();
        assert_eq!(seen, (0..KNOBS.len()).collect::<Vec<_>>());
    }

    #[test]
    fn it_says_what_will_change_before_it_is_turned_on() {
        let mut h = open(SpeakerState::Off);
        h.get_by_label_contains("50 ms gecikir");
        click(&mut h, "Aç");
        assert!(h.state().speaker_setup.on);
    }

    #[test]
    fn the_windows_level_can_be_changed_while_it_runs() {
        let mut h = open(running());
        h.get_by_label_contains("Windows'ta seçili çıkış şimdi \"Monitör\"");
        h.get_by_role_and_label(Role::Slider, "Hoparlörün Windows düzeyi").focus();
        h.run_steps(2);
        h.key_press(eframe::egui::Key::ArrowRight);
        h.run_steps(2);
        assert!(!h.state().program.asks.is_empty());
        click(&mut h, "Kapat");
        assert!(!h.state().speaker_setup.on);
    }

    #[test]
    fn a_lost_output_can_be_taken_again() {
        let mut h = open(SpeakerState::Waiting(SpeakerProblem::Taken));
        h.get_by_label("Hoparlör ayarları çalışmıyor");
        click(&mut h, "Yeniden başlat");
        assert_eq!(h.state().program.asks, [Ask::RestartSpeaker]);
        assert!(h.state().speaker_setup.on);
    }

    #[test]
    fn a_ready_setting_keeps_the_environment() {
        let mut h = open(running());
        h.state_mut().speaker.knobs[PLACE] = 7;
        click(&mut h, "Rock");
        assert_eq!(h.state().speaker.knobs[PLACE], 7);
        assert_eq!(h.state().speaker.bands, READY[5].bands);
    }

    #[test]
    fn nothing_is_changed_as_administrator() {
        let mut h = open(SpeakerState::Off);
        h.state_mut().program.read_only = true;
        h.run_steps(5);
        click(&mut h, "Aç");
        assert!(!h.state().speaker_setup.on);
        h.get_by_label_contains("yönetici olarak açtın");
    }
}
