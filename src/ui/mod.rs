//! Pencere. Seçili ses sahnededir; adına tıklayınca bütün sesler bir menüde açılır.
#![forbid(unsafe_code)]

mod app;
mod board;
mod ear;
mod faces;
mod help;
mod microphone;
mod settings;
mod speaker;
mod theme;

use crate::audio::devices::{self, Device, Problem, Setup};
use crate::audio::live::State;
use crate::audio::route::{SpeakerSetup, SpeakerState};
use crate::audio::shared::Meters;
use crate::config::{Config, Sound, Tune};
use crate::dsp::effects::Effect;
use crate::dsp::engine::Params;
use crate::dsp::microphone::{self as mic, MicTune};
use crate::dsp::psola::Pitch;
use crate::dsp::speaker::{self as spk, SpeakerTune};
use crate::lang::{say, t};
use crate::presets::{PRESETS, Preset};
use crate::win::TITLE;
pub use app::{Start, run};
use eframe::egui::{
    self, Align, Align2, Button, CentralPanel, Color32, ComboBox, CursorIcon, FontId, Frame,
    Layout, Popup, Rect, Response, RichText, Role, ScrollArea, Sense, Slider, Stroke, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use faces::Mood;
use settings::Ask;
use std::ops::RangeInclusive;
use theme::Tone;

/// Bu genişlikten sonra yazılar yüzün yanına geçer.
const WIDE: f32 = 860.0;
const SWITCH: egui::Vec2 = vec2(128.0, 46.0);
/// Motorun kabul ettiği aralıklar, yarım ses. Robotun sabit perdesi 70 Hz'in altına inmez.
const PITCH: RangeInclusive<f32> = -12.0..=12.0;
const ROBOT: RangeInclusive<f32> = -7.0..=12.0;
/// Kız ve çocuk seslerinde hedef perdeden uzaklık.
const AROUND: RangeInclusive<f32> = -7.0..=7.0;
const FORMANT: RangeInclusive<f32> = -5.0..=6.0;

/// Hazır sesin kendi sürgüleri.
fn preset_tune(p: &Preset) -> Tune {
    let pitch = if let Pitch::Shift(v) = p.pitch { v } else { 0.0 };
    Tune { pitch, formant: p.formant, own: Some(p.own()) }
}

fn pitch_range(p: &Preset) -> RangeInclusive<f32> {
    match p.pitch {
        Pitch::Shift(_) => PITCH,
        Pitch::Fixed(_) => ROBOT,
        Pitch::Around(_) => AROUND,
    }
}

/// Menüde adın altında yazan tarif.
fn says(id: &str) -> &'static str {
    match id {
        "kiz" => t("Sesine göre ayarlanır", "Adapts to your voice"),
        "cocuk" => t("Küçük ve neşeli", "Small and cheerful"),
        "kalin" => t("Tok ve derin", "Full and deep"),
        "ince" => t("Tiz ve hafif", "Light and high"),
        "dev" => t("Çok kalın, kocaman", "Very deep and huge"),
        "sincap" => t("Çok ince, çizgi film gibi", "Very high, like a cartoon"),
        "robot" => t("Tek perdede, makine gibi", "One flat note, like a machine"),
        "telsiz" => t("Telsizden gelir gibi", "Like a walkie-talkie"),
        "magara" => t("Derinden ve yankılı", "Distant, with an echo"),
        "canavar" => t("Kalın ve hırıltılı", "Deep and growling"),
        "uzayli" => t("Madeni ve dalgalı", "Metallic and wavy"),
        "hayalet" => t("Titrek, uzaktan gelir", "Shaky, from far away"),
        "koro" => t("Birkaç kişi bir ağızdan", "Several people at once"),
        "sualti" => t("Boğuk ve kabarcıklı", "Muffled, with bubbles"),
        "megafon" => t("Cızırtılı ve keskin", "Harsh and sharp"),
        "dag" => t("Sözlerin geri döner", "Your words come back"),
        "dede" => t("Titreyen, yaşlı bir ses", "An old, trembling voice"),
        _ => t("Değişmeden gider", "Sent as it is"),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tab {
    #[default]
    Effects,
    Microphone,
    Speaker,
}

/// Pencerenin gösterdiği ve değiştirdiği her şey. Sese yalnızca `App` dokunur.
pub struct Screen {
    pub tab: Tab,
    pub voice: usize,
    tunes: [Tune; PRESETS.len()],
    pub on: bool,
    pub denoise: bool,
    pub mic: MicTune,
    pub speaker: SpeakerTune,
    pub speaker_setup: SpeakerSetup,
    pub speaker_state: SpeakerState,
    /// Hoparlör karakterinin ağzı, 0..1, ve hoparlör yolunun gecikmesi.
    speaker_mouth: f32,
    speaker_ms: f32,
    pub setup: Setup,
    pub devices: Vec<Device>,
    pub state: State,
    pub meters: Meters,
    pub program: settings::Program,
    ear: ear::Ear,
    /// Ağzı açan seviye, 0..1; hemen çıkar, yavaş iner.
    pub level: f32,
    /// Ekrandaki renk; seçili sesin rengine doğru akar.
    shade: Tone,
    /// Yeni yüzün sahneye çıkışı: 1 aşağıda, 0 yerinde.
    rise: f32,
    /// Önceki karede ölçülen yükseklikler: üstteki ayarlar ve sesin yazıları.
    bar: f32,
    about: f32,
    sheet: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            tab: Tab::default(),
            voice: 0,
            tunes: PRESETS.each_ref().map(preset_tune),
            on: true,
            denoise: true,
            mic: mic::START,
            speaker: spk::START,
            speaker_setup: SpeakerSetup::default(),
            speaker_state: SpeakerState::Off,
            speaker_mouth: 0.0,
            speaker_ms: 0.0,
            setup: Setup::default(),
            devices: Vec::new(),
            state: State::Starting,
            meters: Meters::default(),
            program: settings::Program::default(),
            ear: ear::Ear::default(),
            level: 0.0,
            shade: theme::tone(PRESETS[0].id),
            rise: 0.0,
            bar: 60.0,
            about: 330.0,
            sheet: 900.0,
        }
    }
}

impl Screen {
    /// Dosyadan gelen değerlere güvenilmez: bilinmeyen ses atlanır, sürgüler aralığında kalır.
    pub fn from_config(c: &Config) -> Screen {
        let mut screen = Screen {
            voice: PRESETS.iter().position(|p| p.id == c.voice).unwrap_or(0),
            on: c.effect,
            denoise: c.denoise,
            mic: MicTune::read(&mic::KNOBS, &c.microphone_sound.bands, &c.microphone_sound.knobs),
            speaker: SpeakerTune::read(&spk::KNOBS, &c.speaker_sound.bands, &c.speaker_sound.knobs),
            speaker_setup: SpeakerSetup {
                on: c.speaker,
                idle: c.speaker_idle.clone(),
                output: c.speaker_output.clone(),
            },
            setup: Setup {
                microphone: c.microphone.clone(),
                output: c.output.clone(),
                muted: c.muted,
                ..Setup::default()
            },
            ..Screen::default()
        };
        for (preset, mine) in PRESETS.iter().zip(&mut screen.tunes) {
            if let Some(t) = c.tunes.get(preset.id)
                && t.pitch.is_finite()
                && t.formant.is_finite()
            {
                let range = pitch_range(preset);
                mine.pitch = t.pitch.clamp(*range.start(), *range.end());
                mine.formant = t.formant.clamp(*FORMANT.start(), *FORMANT.end());
                mine.own = t.own.map(|own| own.map(|v| v.min(100))).or(mine.own);
            }
        }
        screen.shade = screen.goal();
        screen.program.close_to_tray = c.close_to_tray;
        screen.program.check_updates = c.check_updates;
        screen.program.warn_close = c.warn_close;
        screen.program.language = c.language;
        screen.program.keys = [c.mute_key, c.effect_key];
        screen.program.key_sound = c.key_sound;
        screen.program.welcome = c.welcome;
        screen.program.help = !c.helped;
        screen
    }

    pub fn config(&self) -> Config {
        let changed = PRESETS.iter().zip(self.tunes).filter(|(p, t)| preset_tune(p) != *t);
        Config {
            voice: PRESETS[self.voice].id.into(),
            effect: self.on,
            denoise: self.denoise,
            microphone: self.setup.microphone.clone(),
            output: self.setup.output.clone(),
            muted: self.setup.muted,
            close_to_tray: self.program.close_to_tray,
            check_updates: self.program.check_updates,
            warn_close: self.program.warn_close,
            language: self.program.language,
            mute_key: self.program.keys[0],
            effect_key: self.program.keys[1],
            key_sound: self.program.key_sound,
            welcome: self.program.welcome,
            helped: !self.program.help,
            speaker: self.speaker_setup.on,
            speaker_output: self.speaker_setup.output.clone(),
            speaker_idle: self.speaker_setup.idle.clone(),
            microphone_sound: Sound {
                bands: written(&self.mic.bands),
                knobs: self.mic.changed(&mic::KNOBS),
            },
            speaker_sound: Sound {
                bands: written(&self.speaker.bands),
                knobs: self.speaker.changed(&spk::KNOBS),
            },
            tunes: changed.map(|(p, t)| (p.id.to_owned(), t)).collect(),
        }
    }

    pub fn params(&self) -> Params {
        let (preset, tune) = (&PRESETS[self.voice], self.tunes[self.voice]);
        Params {
            enabled: self.on,
            denoise: self.denoise,
            pitch: match preset.pitch {
                Pitch::Shift(_) => Pitch::Shift(tune.pitch),
                Pitch::Fixed(hz) => Pitch::Fixed(hz * (tune.pitch / 12.0).exp2()),
                Pitch::Around(hz) => Pitch::Around(hz * (tune.pitch / 12.0).exp2()),
            },
            formant: tune.formant,
            effect: preset.effect,
            own: tune.own.unwrap_or(preset.own()),
        }
    }

    /// Hoparlörden çıkan sesin tepesi ve gecikmesi.
    pub fn hear_speaker(&mut self, (peak, ms): (f32, f32), seconds: f32) {
        self.speaker_mouth = loudness(peak).max(self.speaker_mouth - 3.5 * seconds);
        self.speaker_ms = ms;
    }

    pub fn hear(&mut self, meters: Meters, seconds: f32) {
        self.meters = meters;
        self.level = loudness(meters.output_peak).max(self.level - 2.5 * seconds);
        let microphone = match &self.state {
            State::Running { microphone, .. } => Some(microphone.as_str()),
            _ => None,
        };
        self.ear.hear(microphone, meters.input_peak, seconds);
    }

    /// Giden ses, gerçekten değişmiş ses mi?
    fn changing(&self) -> bool {
        let (pitch, effect) = (Pitch::Shift(0.0), Effect::Own);
        let same = Params { pitch, formant: 0.0, effect, own: [0; 3], ..self.params() };
        self.on && self.params() != same
    }

    fn headline(&self) -> &'static str {
        match self.state {
            State::Starting => t("Ses açılıyor", "Starting the sound"),
            State::Waiting(_) => t("Ses gitmiyor", "No sound is going out"),
            State::Muted => t("Mikrofon kapalı", "Microphone is off"),
            State::Running { .. } if self.changing() => {
                t("Sesin değişiyor", "Your voice is changing")
            }
            State::Running { .. } => t("Kendi sesin gidiyor", "Your own voice is going out"),
        }
    }

    fn live(&self) -> bool {
        self.on && !matches!(self.state, State::Waiting(_) | State::Muted)
    }

    /// Seçili sesin rengi; simgenin rengi hep budur.
    fn voice_tone(&self) -> Tone {
        if self.live() { theme::tone(PRESETS[self.voice].id) } else { theme::ASLEEP }
    }

    /// Bu sekmedeki ses gerçekten çalışıyor mu?
    fn awake(&self) -> bool {
        match self.tab {
            Tab::Effects => self.live(),
            Tab::Microphone => !matches!(self.state, State::Waiting(_) | State::Muted),
            Tab::Speaker => {
                matches!(self.speaker_state, SpeakerState::Starting | SpeakerState::Running { .. })
            }
        }
    }

    fn goal(&self) -> Tone {
        match self.tab {
            Tab::Effects => self.voice_tone(),
            _ if !self.awake() => theme::ASLEEP,
            Tab::Microphone => theme::tone("mikrofon"),
            Tab::Speaker => theme::tone("hoparlor"),
        }
    }

    /// Renk ve yüz hedefe akar; yarıda ses değişirse bulunduğu yerden sürer.
    fn settle(&mut self, ui: &Ui) {
        let goal = self.goal();
        let step = 1.0 - (-14.0 * ui.input(|i| i.stable_dt).min(0.1)).exp();
        let near = |a: Color32, b: Color32| {
            a.to_array().iter().zip(b.to_array()).all(|(a, b)| a.abs_diff(b) < 8)
        };
        let now = self.shade;
        self.shade = if near(now.back, goal.back) && near(now.ink, goal.ink) {
            goal
        } else {
            Tone {
                back: now.back.lerp_to_gamma(goal.back, step),
                ink: now.ink.lerp_to_gamma(goal.ink, step),
            }
        };
        self.rise = if self.rise < 0.01 { 0.0 } else { self.rise * (1.0 - step) };
        if self.shade != goal || self.rise > 0.0 {
            ui.ctx().request_repaint();
        }
    }

    /// `view`, pencerenin görünen boyudur; sığmazsa sayfa kayar.
    fn show(&mut self, ui: &mut Ui, view: egui::Vec2) {
        let w = view.x;
        let wide = w >= WIDE;
        let edge = (w * 0.036).clamp(18.0, 52.0);
        let gap = 18.0;
        let least = match self.tab {
            Tab::Effects if wide => self.about,
            Tab::Effects => self.about + 130.0,
            _ => self.sheet,
        };
        let height = view.y.max(edge.min(28.0) + self.bar + least + 2.0 * gap);
        let (page, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());

        let inner = page.shrink2(vec2(edge, edge.min(28.0)));
        let bar = self.part(ui, inner, "bar", |s, ui| {
            s.news(ui);
            s.top(ui, wide);
        });
        let rest = inner.with_min_y(inner.top() + bar + gap).with_max_y(page.bottom());
        if self.tab != Tab::Effects {
            let sheet = self.part(ui, rest, "sheet", |s, ui| match s.tab {
                Tab::Microphone => s.microphone(ui, view),
                _ => s.speakers(ui, view),
            });
            if (bar - self.bar).abs() > 0.5 || (sheet - self.sheet).abs() > 0.5 {
                (self.bar, self.sheet) = (bar, sheet);
                ui.ctx().request_repaint();
            }
            return;
        }
        let (face, about) = if wide {
            let words = (rest.width() * 0.42).clamp(340.0, 560.0);
            let top = rest.top() + ((rest.height() - gap - self.about) * 0.42).max(0.0);
            (
                rest.with_min_x(rest.left() + words + edge).with_max_x(page.right()),
                rest.with_min_y(top).with_max_x(rest.left() + words),
            )
        } else {
            let top = rest.bottom() - gap - self.about;
            (rest.with_max_y(top - gap), rest.with_min_y(top))
        };
        self.star(ui, face.intersect(page), wide);
        let about = self.part(ui, about, "about", |s, ui| s.about(ui, view));
        if (bar - self.bar).abs() > 0.5 || (about - self.about).abs() > 0.5 {
            (self.bar, self.about) = (bar, about);
            ui.ctx().request_repaint();
        }
    }

    /// Bir bölümü verilen yere çizer, yüksekliğini döndürür.
    fn part(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        name: &str,
        add: impl FnOnce(&mut Self, &mut Ui),
    ) -> f32 {
        let mut ui = ui.new_child(
            UiBuilder::new().max_rect(rect).id_salt(name).layout(Layout::top_down(Align::Min)),
        );
        theme::on(&mut ui, self.shade);
        add(self, &mut ui);
        ui.min_rect().height()
    }

    /// Sekmeler ve çark; geniş pencerede "Kendimi duy" da buradadır.
    fn top(&mut self, ui: &mut Ui, wide: bool) {
        let narrow = ui.available_width() < 460.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if narrow { 2.0 } else { 6.0 };
            ui.spacing_mut().button_padding.x = if narrow { 9.0 } else { 18.0 };
            let size = if narrow { 15.0 } else { 18.0 };
            for (tab, name) in [
                (Tab::Effects, t("Efektler", "Effects")),
                (Tab::Microphone, t("Mikrofon", "Microphone")),
                (Tab::Speaker, t("Hoparlör", "Speakers")),
            ] {
                let (tone, on) = (self.shade, self.tab == tab);
                let text =
                    RichText::new(name).size(size).color(if on { tone.back } else { tone.ink });
                let button = Button::new(text)
                    .fill(if on { tone.ink } else { Color32::TRANSPARENT })
                    .stroke(Stroke::NONE)
                    .corner_radius(19)
                    .min_size(vec2(0.0, 40.0));
                let r = ui.add(button).on_hover_cursor(CursorIcon::PointingHand);
                r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, name));
                if r.has_focus() {
                    let ring = Stroke::new(3.0, tone.mix(0.62));
                    ui.painter().rect_stroke(
                        r.rect.expand(2.0),
                        21.0,
                        ring,
                        egui::StrokeKind::Outside,
                    );
                }
                if r.clicked() && !on {
                    (self.tab, self.rise) = (tab, 1.0);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                self.gear(ui);
                if wide && self.tab == Tab::Effects {
                    self.hear_myself(ui);
                }
            });
        });
    }

    /// Sahnedeki büyük yüz. Konuştukça ağzı oynar, gözleri fareyi izler.
    fn star(&mut self, ui: &Ui, room: Rect, wide: bool) {
        let preset = &PRESETS[self.voice];
        let (start, tune) = (preset_tune(preset), self.tunes[self.voice]);
        let (pitch, formant) = (tune.pitch - start.pitch, tune.formant - start.formant);
        // İri ses iri baş, ince perde uzun yüz demektir.
        let size = 1.0 - formant * 0.022;
        let stretch = vec2(size * (1.0 - pitch * 0.011), size * (1.0 + pitch * 0.008));

        let fit = match preset.id {
            "telsiz" => 3.2,
            "ince" | "dag" => 2.95,
            _ => 2.75,
        };
        let r = (room.height() / fit).min(room.width() / 3.3).max(40.0);
        let floor = room.bottom() + if wide { 0.0 } else { 18.0 };
        let (sit, body) = match preset.id {
            "magara" | "dag" => (1.0, false),
            "hayalet" => (1.2, false),
            "megafon" => (1.3, false),
            "koro" => (1.0, true),
            "telsiz" => (1.06, false),
            "dev" => (1.0, true),
            _ => (1.16, true),
        };
        let middle = pos2(room.center().x, floor - r * sit * stretch.y.max(1.0));
        let p = ui.painter().with_clip_rect(room.expand2(vec2(0.0, 18.0)).with_max_y(floor));
        let down = vec2(0.0, self.rise * r * 1.2);
        if body {
            let wide =
                vec2(if matches!(preset.id, "dev" | "koro") { 1.75 } else { 1.25 }, 0.62) * r;
            p.add(egui::Shape::ellipse_filled(
                pos2(middle.x, floor + r * 0.22) + down,
                wide,
                self.shade.back.lerp_to_gamma(theme::tone("").ink, 0.24),
            ));
        }
        let (time, mouse) = ui.input(|i| (i.time, i.pointer.latest_pos()));
        let awake = self.live();
        let blink = time.rem_euclid(4.6) > 4.46;
        let mood = Mood {
            mouth: if awake { ((self.level - 0.25) / 0.75).max(0.0) } else { 0.0 },
            eyes: if awake && !blink { 1.0 } else { 0.0 },
            look: faces::look_at(middle, mouse, r),
            stretch,
        };
        faces::draw(&p, preset.id, middle + down, r, mood, self.shade.back);
    }

    fn about(&mut self, ui: &mut Ui, view: egui::Vec2) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let wide = view.x >= WIDE;
        // Orta boyda Sustur menünün yanına geçer, yoksa kaydırmadan görünmezdi.
        let beside = !wide && ui.available_width() >= 440.0;
        ui.horizontal(|ui| {
            let room = ui.available_width() - if beside { SWITCH.x + 12.0 } else { 0.0 };
            self.picker(ui, if wide { room.min(440.0) } else { room }, view);
            if beside {
                self.mute(ui);
            }
        });
        ui.add_space(6.0);
        ui.heading(self.headline());
        self.trouble(ui);
        ui.add_space(8.0);
        self.sliders(ui, view.y < 700.0);
        ui.add_space(8.0);
        // Sığmayan düğme alt satıra geçer.
        ui.horizontal_wrapped(|ui| {
            if !beside {
                self.mute(ui);
            }
            self.bypass(ui);
            self.reset(ui);
            if !wide {
                self.hear_myself(ui);
            }
        });
        self.advice(ui);
    }

    /// Ses gitmiyorsa nedeni ve çaresi.
    fn trouble(&mut self, ui: &mut Ui) {
        if let State::Waiting(problem) = &self.state {
            ui.label(problem.text());
            let fix = match problem {
                Problem::MicrophoneBlocked(_) => Some((
                    t("Mikrofon iznini aç", "Allow the microphone"),
                    Ask::OpenMicrophonePrivacy,
                )),
                Problem::NoCable => Some((
                    t("VB-CABLE'ın sitesini aç", "Open the VB-CABLE site"),
                    Ask::OpenCableSite,
                )),
                _ => None,
            };
            if let Some((name, ask)) = fix
                && ui.button(name).clicked()
            {
                self.program.asks.push(ask);
            }
        }
        if self.state == State::Muted {
            ui.label(t("Karşı taraf seni duymuyor.", "The others can't hear you."));
        }
    }

    /// Mikrofonun seviyesinden çıkan öğüt, yoksa Discord'da ne seçileceği.
    fn advice(&mut self, ui: &mut Ui) {
        let hint = self.hint();
        if let Some(advice) = self.ear.advice() {
            // İpucunun yerini alır; yukarıda çıksaydı düğmeler farenin altından kayardı.
            ui.add_space(4.0);
            ui.label(advice.text());
            if ui.button(t("Windows ses ayarını aç", "Open Windows sound settings")).clicked() {
                self.program.asks.push(Ask::OpenSoundSettings);
            }
        } else if !hint.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(hint).small());
        }
    }

    /// Mikrofonu kapatır ve açar.
    fn mute(&mut self, ui: &mut Ui) {
        let muted = &mut self.setup.muted;
        let text = if *muted { t("Sesi aç", "Unmute") } else { t("Sustur", "Mute") };
        let button = Button::new(RichText::new(text).size(18.0).color(self.shade.back))
            .fill(self.shade.ink)
            .stroke(egui::Stroke::NONE)
            .min_size(SWITCH);
        if self.program.hint(ui.add(button), 0).clicked() {
            *muted = !*muted;
        }
    }

    /// Efekt kapalıyken ses değişmeden gitmeye devam eder.
    fn bypass(&mut self, ui: &mut Ui) {
        let text = if self.on {
            t("Efekti kapat", "Turn effect off")
        } else {
            t("Efekti aç", "Turn effect on")
        };
        let button = ui.add(Button::new(text).min_size(vec2(0.0, SWITCH.y)));
        if self.program.hint(button, 1).clicked() {
            self.on = !self.on;
        }
    }

    /// Yalnızca sürgülere dokunulduysa görünür.
    fn reset(&mut self, ui: &mut Ui) {
        let start = preset_tune(&PRESETS[self.voice]);
        let changed = self.tunes[self.voice] != start;
        if changed
            && ui
                .add(Button::new(t("İlk hâline döndür", "Reset")).min_size(vec2(0.0, SWITCH.y)))
                .clicked()
        {
            self.tunes[self.voice] = start;
        }
    }

    fn to_cable(&self) -> bool {
        match &self.setup.output {
            None => true,
            Some(id) => self.devices.iter().any(|d| d.cable && d.id == *id),
        }
    }

    /// Program kapanınca karşıda bunu fark edecek biri var mı?
    fn leaving_matters(&self) -> bool {
        let open = match self.state {
            State::Running { .. } => true,
            // Susturulmuşken aygıt aranmaz; kablo hiç kurulu olmayabilir.
            State::Muted => devices::cable(&self.devices).is_some(),
            _ => false,
        };
        self.program.warn_close && self.to_cable() && open
    }

    fn hint(&self) -> String {
        let State::Running { monitor, .. } = &self.state else { return String::new() };
        let text = if self.setup.monitor && monitor.is_none() {
            t("Seni dinletecek bir kulaklık bulunamadı.", "No headphones found to play your voice.")
        } else if self.to_cable() {
            let name = devices::cable_microphone(&self.devices);
            &say!(
                "Discord'da \"{name}\" mikrofonunu seç.",
                "In Discord, choose \"{name}\" as your microphone."
            )
        } else {
            t(
                "Ses yalnızca bu aygıttan duyulur, Discord'a gitmez.",
                "The sound only plays on this device, it does not reach \
                 Discord.",
            )
        };
        let ms = self.meters.latency_ms;
        let late = say!("Gecikme {ms:.0} ms.", "Delay {ms:.0} ms.");
        format!("{text} {late}")
    }

    /// Önce her seste ortak olanlar, altında yalnızca bu sesin ayarları.
    fn sliders(&mut self, ui: &mut Ui, low: bool) {
        let tone = self.shade;
        let preset = &PRESETS[self.voice];
        let tune = &mut self.tunes[self.voice];
        let usual = if let Pitch::Shift(_) = preset.pitch {
            t("değişmiyor", "no change")
        } else {
            t("olağan", "normal")
        };
        let same = t("değişmiyor", "no change");
        let (gap, full) = (22.0, ui.available_width());
        let fit = |least: f32| ((full + gap) / (least + gap)).floor().max(1.0);
        // Yuvarlama payı; yoksa satırın sonuncusu aşağı düşer.
        let each = |columns: f32| ((full - gap * (columns - 1.0)) / columns).floor() - 1.0;
        // Alçak pencerede başlıklar kalkar, sürgüler sıklaşır.
        let tall = if low { 52.0 } else { 62.0 };
        let title = |ui: &mut Ui, text: &str| {
            if !low {
                ui.label(RichText::new(text).small());
            }
        };
        let side = fit(150.0).min(2.0);
        let size = vec2(each(side), tall);
        title(ui, t("Genel", "General"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, 0.0);
            let words = |v| amount(v, t("kalın", "lower"), t("ince", "higher"), usual);
            slider(
                ui,
                tone,
                size,
                t("Perde", "Pitch"),
                &mut tune.pitch,
                (pitch_range(preset), 0.5),
                words,
            );
            let words = |v| amount(v, t("iri", "bigger"), t("ufak", "smaller"), same);
            let name = t("Karakter", "Character");
            slider(ui, tone, size, name, &mut tune.formant, (FORMANT, 0.5), words);
        });
        title(ui, t("Bu sese özel", "This voice only"));
        let own = tune.own.get_or_insert(preset.own());
        let columns = if fit(128.0) >= 3.0 { 3.0 } else { side };
        let size = vec2(each(columns), tall);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, 0.0);
            for (knob, value) in preset.knobs.iter().zip(own) {
                let mut now = *value as f32;
                slider(ui, tone, size, knob.name(), &mut now, (0.0..=100.0, 1.0), |v| {
                    say!("%{v:.0}", "{v:.0}%")
                });
                *value = now as u8;
            }
        });
    }

    /// Seçili sesin adı. Tıklayınca bütün sesler altında açılır.
    fn picker(&mut self, ui: &mut Ui, wide: f32, view: egui::Vec2) {
        let preset = &PRESETS[self.voice];
        // Uzun adlar da tek satırda kalır.
        let text = (view.y * 0.085)
            .clamp(32.0, 56.0)
            .min((wide - 92.0) / preset.name().chars().count() as f32 * 1.75);
        let tall = (view.y * 0.125).clamp(60.0, 88.0);
        let (rect, r) = ui.allocate_exact_size(vec2(wide, tall), Sense::click());
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo {
            current_text_value: Some(preset.name().into()),
            ..WidgetInfo::labeled(Role::ComboBox, true, t("Ses", "Voice"))
        });
        let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&r));
        let (p, tone) = (ui.painter(), self.shade);
        let lit = open || r.hovered() || r.has_focus();
        let (fill, line) = if lit { (0.16, 1.0) } else { (0.08, 0.62) };
        let stroke = Stroke::new(if r.has_focus() { 3.0 } else { 1.5 }, tone.mix(line));
        p.rect(rect, 16.0, tone.mix(fill), stroke, egui::StrokeKind::Inside);
        let at = pos2(rect.left() + 20.0, rect.center().y - text * 0.05);
        p.text(at, Align2::LEFT_CENTER, preset.name(), theme::display(text), tone.ink);
        // Açıkken yukarı, kapalıyken aşağı bakan ok.
        let (at, up) = (pos2(rect.right() - 36.0, rect.center().y), if open { -5.0 } else { 5.0 });
        let arrow = [at + vec2(-11.0, -up), at + vec2(0.0, up), at + vec2(11.0, -up)];
        p.add(egui::Shape::line(arrow.to_vec(), Stroke::new(4.0, tone.ink)));

        let window = ui.ctx().content_rect();
        let room = (window.bottom() - rect.bottom()).max(rect.top() - window.top()) - 34.0;
        // Geniş pencerede iki sütun: bütün sesler kaydırmadan görünür.
        let columns = if window.width() >= WIDE { 2 } else { 1 };
        let menu = if columns == 2 { wide.max(620.0) } else { wide } - 6.0;
        let long = PRESETS.len().div_ceil(columns);
        let row = (room / long as f32).clamp(46.0, 58.0);
        let fresh = r.clicked() && !open;
        let frame = Frame::new()
            .fill(theme::tone("").ink)
            .corner_radius(16)
            .inner_margin(3)
            .shadow(ui.visuals().popup_shadow);
        Popup::menu(&r).frame(frame).gap(6.0).width(menu).show(|ui| {
            ui.set_width(menu);
            // Açılır pencere kendiliğinden 400 noktada keserdi.
            ui.set_max_height(room.max(row * 2.5));
            ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.horizontal_top(|ui| {
                    for column in 0..columns {
                        ui.vertical(|ui| {
                            for voice in (0..PRESETS.len()).skip(column * long).take(long) {
                                let first = voice % long == 0;
                                let last = voice % long == long - 1;
                                // Yalnızca menünün dört köşesi yuvarlaktır.
                                let round = |on: bool| if on { 13 } else { 0 };
                                let corners = egui::CornerRadius {
                                    nw: round(first && column == 0),
                                    ne: round(first && column == columns - 1),
                                    sw: round(last && column == 0),
                                    se: round(last && column == columns - 1),
                                };
                                let size = vec2(menu / columns as f32, row);
                                self.row(ui, size, voice, corners, fresh);
                            }
                        });
                    }
                });
            });
        });
    }

    /// Menüdeki bir ses: kendi renginde bir satır, yüzü, adı ve tarifi.
    fn row(
        &mut self,
        ui: &mut Ui,
        size: egui::Vec2,
        voice: usize,
        corners: egui::CornerRadius,
        fresh: bool,
    ) {
        let (preset, chosen) = (&PRESETS[voice], self.voice == voice);
        let tone = theme::tone(preset.id);
        let (rect, r) = ui.allocate_exact_size(size, Sense::click());
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, preset.name()));
        if chosen && fresh {
            // Ok tuşları seçili sesten başlar.
            r.request_focus();
            r.scroll_to_me(Some(Align::Center));
        }
        let near = r.hovered() || r.has_focus();
        // Komşu satırların arasında kenar yumuşatmasından çizgi kalmasın.
        let whole = Rect::from_min_max(rect.min.round(), rect.max.round());
        let p = ui.painter().with_clip_rect(whole.intersect(ui.clip_rect()));
        p.rect_filled(whole, corners, if near { tone.mix(0.12) } else { tone.back });

        let small = matches!(preset.id, "telsiz" | "ince" | "dag" | "cocuk");
        let face = size.y * if small { 0.34 } else { 0.38 };
        let lift = ui.ctx().animate_bool_responsive(r.id.with("near"), near) * 3.0;
        let middle = pos2(rect.left() + 44.0, rect.center().y + size.y * 0.08 - lift);
        let mood = Mood { mouth: if near { 0.5 } else { 0.0 }, ..Mood::default() };
        faces::draw(&p, preset.id, middle, face, mood, tone.back);

        let x = rect.left() + 88.0;
        let write = |y: f32, side: Align2, text: &str, size: f32| {
            p.text(pos2(x, rect.center().y + y), side, text, FontId::proportional(size), tone.ink);
        };
        write(3.0, Align2::LEFT_BOTTOM, preset.name(), 18.0);
        write(2.0, Align2::LEFT_TOP, says(preset.id), 14.0);
        if chosen {
            let at = pos2(rect.right() - 32.0, rect.center().y);
            let tick = vec![at + vec2(-9.0, 0.0), at + vec2(-2.0, 7.0), at + vec2(10.0, -8.0)];
            p.add(egui::Shape::line(tick, Stroke::new(4.0, tone.ink)));
        }
        if r.clicked() {
            // Fareyle tıklayınca menü kendiliğinden kapanır, Enter ile kapanmaz.
            ui.close();
            if !chosen {
                self.voice = voice;
                self.rise = 1.0;
            }
        }
    }
}

/// Davranışı egui'nin sürgüsüdür (fare, ok tuşları, ekran okuyucu); görünüşü burada çizilir.
fn slider(
    ui: &mut Ui,
    tone: Tone,
    size: egui::Vec2,
    name: &str,
    value: &mut f32,
    (range, step): (RangeInclusive<f32>, f64),
    words: impl Fn(f32) -> String,
) -> Response {
    let wide = size.x;
    ui.allocate_ui(size, |ui| {
        ui.vertical(|ui| {
            ui.set_width(wide);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = size.y - 32.0;
            let label = ui
                .horizontal(|ui| {
                    let label = ui.label(name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(words(*value));
                    });
                    label
                })
                .inner;
            ui.spacing_mut().slider_width = wide;
            let r = ui
                .scope(|ui| {
                    board::hide(ui);
                    let slider = Slider::new(value, range.clone()).step_by(step).show_value(false);
                    ui.add(slider).labelled_by(label.id)
                })
                .inner;
            let (rail, y) = (r.rect.x_range().shrink(r.rect.height() / 2.5), r.rect.center().y);
            let x = |v: f32| egui::remap(v, range.clone(), rail);
            let bar = |from: f32, to: f32, color: Color32| {
                let (a, b) = (from.min(to) - 4.0, from.max(to) + 4.0);
                let rect = Rect::from_min_max(pos2(a, y - 4.0), pos2(b, y + 4.0));
                ui.painter().rect_filled(rect, 4.0, color);
            };
            // Dolu bölüm sıfırdan başlar: ne kadar değiştiği görülür.
            bar(r.rect.left() + 4.0, r.rect.right() - 4.0, tone.mix(0.28));
            bar(x(0.0), x(*value), tone.ink);
            let grip = if r.dragged() || r.hovered() || r.has_focus() { 13.0 } else { 11.0 };
            ui.painter().circle_filled(pos2(x(*value), y), grip, tone.ink);
            if r.has_focus() {
                ui.painter().circle_filled(pos2(x(*value), y), 5.0, tone.back);
            }
        });
    })
    .response
}

/// Sesin tepesinden 0..1 seviye; -40 dB ve altı sessizlik sayılır.
fn loudness(peak: f32) -> f32 {
    (1.0 + 20.0 * peak.max(1e-6).log10() / 40.0).clamp(0.0, 1.0)
}

/// Düz ekolayzır dosyada yer tutmaz.
fn written(bands: &[i16; 10]) -> Vec<i16> {
    if *bands == [0; 10] { Vec::new() } else { bands.to_vec() }
}

fn amount(value: f32, low: &str, high: &str, same: &str) -> String {
    let size = value.abs();
    if size < 0.25 {
        return same.into();
    }
    let size = if size.fract() == 0.0 {
        format!("{size:.0}")
    } else {
        format!("{size:.1}").replace('.', t(",", "."))
    };
    format!("{size} {}", if value < 0.0 { low } else { high })
}

/// Aygıt seçimi. Birinci seçenek kararı programa bırakır ve neyi seçtiğini yazar.
fn choose(
    ui: &mut Ui,
    name: &str,
    all: &[Device],
    input: bool,
    pick: &mut Option<String>,
    wide: f32,
) -> Rect {
    let usable = || all.iter().filter(|d| d.input == input && !(input && d.cable));
    let auto = match devices::pick(all, &Setup::default()) {
        Ok((microphone, output)) => if input { &microphone.name } else { &output.name }.clone(),
        Err(_) if input => {
            usable().find(|d| d.default).map_or(t("Yok", "None"), |d| &d.name).into()
        }
        Err(_) => t("VB-CABLE yok", "No VB-CABLE").into(),
    };
    let usable: Vec<_> = usable().collect();
    pick_from(ui, name, &usable, auto, pick, wide)
}

/// `auto`, seçim programa bırakılınca kullanılacak aygıtın adıdır.
fn pick_from(
    ui: &mut Ui,
    name: &str,
    usable: &[&Device],
    auto: String,
    pick: &mut Option<String>,
    wide: f32,
) -> Rect {
    let text = match pick {
        None => auto.clone(),
        Some(id) => usable
            .iter()
            .find(|d| d.id == *id)
            .map_or(t("Takılı değil", "Not connected"), |d| &d.name)
            .into(),
    };
    ui.allocate_ui_with_layout(vec2(wide, 38.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(wide);
        let label = ui.label(name);
        // Alt alta kutular aynı yerden başlar.
        ui.add_space((96.0 - label.rect.width()).max(0.0));
        let combo = ui.available_width();
        ComboBox::from_id_salt(name)
            .selected_text(&text)
            .width(combo)
            .truncate()
            .show_ui(ui, |ui| {
                theme::on(ui, Tone { back: ui.visuals().window_fill, ink: theme::tone("").ink });
                ui.selectable_value(
                    pick,
                    None,
                    say!("Kendiliğinden ({auto})", "Automatic ({auto})"),
                );
                for d in usable {
                    ui.selectable_value(pick, Some(d.id.clone()), &d.name);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(text)
            .rect
    })
    .inner
}

/// Mikrofon kutusunun hemen altındaki seviye çubuğu.
fn level_bar(ui: &Ui, combo: Rect, tone: Tone, level: f32) {
    let (x, y) = (combo.x_range().shrink(8.0), combo.bottom() + 5.0);
    let bar = |to: f32, color: Color32| {
        let rect = Rect::from_min_max(pos2(x.min, y - 2.0), pos2(to, y + 2.0));
        ui.painter().rect_filled(rect, 2.0, color);
    };
    bar(x.max, tone.mix(0.28));
    if level > 0.0 {
        bar(x.min + x.span() * level, tone.ink);
    }
}

pub fn page(ui: &mut Ui, screen: &mut Screen) {
    screen.settle(ui);
    CentralPanel::default().frame(Frame::NONE.fill(screen.shade.back)).show(ui, |ui| {
        let view = ui.available_size();
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            screen.show(ui, view);
        });
        if screen.program.leaving {
            screen.leave(ui, view);
        } else if screen.program.help {
            screen.help(ui, view);
        } else {
            screen.settings(ui, view);
        }
    });
}

/// Pencereyi ses ve ekran açmadan çizmek için.
#[doc(hidden)]
pub mod preview {
    pub use super::{Screen, Tab, page, theme::apply};
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::Hotkey;
    use crate::lang::{self, Lang};
    use eframe::egui::Key;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    pub(super) fn running() -> State {
        State::Running {
            microphone: "Mikrofon".into(),
            output: "CABLE Input".into(),
            monitor: None,
        }
    }

    const SIZES: [(f32, f32); 7] = [
        (380.0, 420.0),
        (400.0, 780.0),
        (640.0, 480.0),
        (700.0, 860.0),
        (860.0, 560.0),
        (1180.0, 760.0),
        (1900.0, 1000.0),
    ];

    fn at(id: &str) -> usize {
        PRESETS.iter().position(|p| p.id == id).unwrap()
    }

    const ROW: egui::accesskit::Role = egui::accesskit::Role::RadioButton;

    fn rows(h: &Harness<'static, Screen>) -> Vec<Rect> {
        h.query_all_by_role(ROW).map(|n| n.rect()).collect()
    }

    /// Menüyü açıp sesi seçer.
    fn pick(h: &mut Harness<'static, Screen>, name: &str) {
        click(h, "Ses");
        h.get_by_role_and_label(ROW, name).click();
        h.run_steps(20);
    }

    pub(super) fn window(screen: Screen) -> Harness<'static, Screen> {
        window_of(vec2(1180.0, 760.0), screen)
    }

    pub(super) fn window_of(size: egui::Vec2, screen: Screen) -> Harness<'static, Screen> {
        let mut ready = false;
        let mut h = Harness::builder().with_size(size).build_ui_state(
            move |ui, s: &mut Screen| {
                if ready {
                    return page(ui, s);
                }
                theme::apply(ui.ctx());
                ready = true;
            },
            screen,
        );
        h.run_steps(20);
        h
    }

    pub(super) fn click(h: &mut Harness<'static, Screen>, label: &str) {
        h.get_by_label(label).click();
        h.run_steps(20);
    }

    #[test]
    fn a_click_on_a_name_changes_the_voice_and_its_sliders() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        h.get_by_label("Kendi sesin gidiyor");
        pick(&mut h, "Dev");
        assert_eq!(h.state().params().pitch, Pitch::Shift(-9.0));
        assert_eq!(h.state().params().formant, -5.0);
        h.get_by_label("Sesin değişiyor");
        h.get_by_label("9 kalın");
        h.get_by_label("5 iri");
    }

    #[test]
    fn switching_the_effect_off_says_your_own_voice_goes_out() {
        let mut h = window(Screen { voice: at("dev"), state: running(), ..Default::default() });
        click(&mut h, "Efekti kapat");
        assert!(!h.state().params().enabled);
        h.get_by_label("Kendi sesin gidiyor");
        click(&mut h, "Efekti aç");
        assert!(h.state().params().enabled);
        assert_eq!(h.state().voice, at("dev"));
    }

    /// Pencere, yönetici mikrofonu kapatmadan kapalı demez.
    #[test]
    fn muted_is_said_only_after_the_microphone_closed() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        click(&mut h, "Sustur");
        assert!(h.state().setup.muted);
        h.get_by_label("Kendi sesin gidiyor");
        h.state_mut().state = State::Muted;
        h.run_steps(20);
        h.get_by_label("Mikrofon kapalı");
        h.get_by_label("Karşı taraf seni duymuyor.");
        assert_eq!(h.state().shade, theme::ASLEEP);
        click(&mut h, "Sesi aç");
        assert!(!h.state().setup.muted);
    }

    #[test]
    fn a_problem_says_what_to_do() {
        let h = window(Screen { state: State::Waiting(Problem::NoCable), ..Default::default() });
        h.get_by_label("Ses gitmiyor");
        h.get_by_label_contains("VB-CABLE bulunamadı");
        assert!(h.query_by_label_contains("Gecikme").is_none());
    }

    /// Pencere hangi boyda olursa olsun hiçbir denetim dışarı taşmaz, ötekinin üstüne binmez.
    #[test]
    fn everything_fits_at_every_size() {
        let problem = State::Waiting(Problem::MicrophoneBlocked("os error 5".into()));
        for (lang, (w, height)) in
            [Lang::Turkish, Lang::English].into_iter().flat_map(|l| SIZES.map(|s| (l, s)))
        {
            lang::set(lang);
            for (voice, state) in
                [(at("kiz"), running()), (at("dev"), running()), (at("magara"), problem.clone())]
            {
                let mut h =
                    window_of(vec2(w, height), Screen { voice, state, ..Default::default() });
                h.state_mut().tunes[voice].pitch += 1.0;
                h.run_steps(20);
                let mut seen: Vec<(String, Rect)> = Vec::new();
                for name in [
                    t("Ses", "Voice"),
                    t("Sustur", "Mute"),
                    t("Efekti kapat", "Turn effect off"),
                    t("İlk hâline döndür", "Reset"),
                    t("Efektler", "Effects"),
                    t("Mikrofon", "Microphone"),
                    t("Hoparlör", "Speakers"),
                    t("Kendimi duy", "Hear myself"),
                    t("Ayarlar", "Settings"),
                ] {
                    seen.push((name.into(), h.get_by_label(name).rect()));
                }
                for (i, (name, a)) in seen.iter().enumerate() {
                    assert!(a.left() >= -0.5 && a.right() <= w + 0.5, "{w}x{height} {name}: {a:?}");
                    for (other, b) in &seen[i + 1..] {
                        let over = a.shrink(0.5).intersects(b.shrink(0.5));
                        assert!(!over, "{w}x{height}: {name} ve {other} üst üste");
                    }
                }
            }
        }
    }

    /// Yeni sekmelerde de hiçbir denetim pencereden taşmaz ve ötekinin üstüne binmez.
    #[test]
    fn both_boards_fit_at_every_size() {
        use egui::accesskit::Role::{Button, CheckBox, ComboBox, Slider, Tab as TabRole};
        for (lang, (w, height)) in
            [Lang::Turkish, Lang::English].into_iter().flat_map(|l| SIZES.map(|s| (l, s)))
        {
            lang::set(lang);
            for tab in [Tab::Microphone, Tab::Speaker] {
                let screen = Screen { tab, state: running(), ..Default::default() };
                let mut h = window_of(vec2(w, height), screen);
                h.state_mut().mic.bands[3] = 5;
                h.state_mut().speaker.bands[3] = 5;
                h.run_steps(20);
                let mut seen: Vec<(String, Rect)> = Vec::new();
                for role in [Button, CheckBox, ComboBox, Slider, TabRole] {
                    let all = h.query_all_by_role(role);
                    seen.extend(all.map(|n| (format!("{role:?} {:?}", n.value()), n.rect())));
                }
                assert!(seen.len() > 30, "{}", seen.len());
                for (i, (name, a)) in seen.iter().enumerate() {
                    let place = format!("{lang:?} {tab:?} {w}x{height} {name}: {a:?}");
                    assert!(a.left() >= -0.5 && a.right() <= w + 0.5, "{place}");
                    for (other, b) in &seen[i + 1..] {
                        let over = a.shrink(1.0).intersects(b.shrink(1.0));
                        assert!(!over, "{place} ile {other} {b:?} üst üste");
                    }
                }
            }
        }
    }

    /// Simge, hangi sekme açık olursa olsun seçili sesin rengindedir.
    #[test]
    fn each_tab_has_its_own_colour_and_sleeps_when_it_is_off() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        click(&mut h, "Mikrofon");
        assert_eq!(h.state().shade, theme::tone("mikrofon"));
        click(&mut h, "Hoparlör");
        assert_eq!(h.state().shade, theme::ASLEEP);
        assert_eq!(h.state().voice_tone(), theme::tone(PRESETS[0].id));
        h.state_mut().speaker_state = SpeakerState::Starting;
        h.run_steps(20);
        assert_eq!(h.state().shade, theme::tone("hoparlor"));
        click(&mut h, "Efektler");
        h.get_by_label("Kendi sesin gidiyor");
    }

    /// İngilizce pencerenin hiçbir köşesinde Türkçe yazı kalmaz.
    #[test]
    fn no_turkish_is_left_in_english() {
        fn check(h: &Harness<'static, Screen>, place: &str) {
            let nodes = h.query_all_by(|n| n.label().is_some() || n.value().is_some());
            let words = nodes.flat_map(|n| {
                let n = n.accesskit_node();
                [n.label(), n.value()].into_iter().flatten().collect::<Vec<_>>()
            });
            let mut count = 0;
            for text in words.filter(|t| t != "Türkçe" && t != "Dil / Language") {
                count += 1;
                let turkish = text.chars().any(|c| "çğıöşüÇĞİÖŞÜâ".contains(c));
                assert!(!turkish, "{place}: {text}");
            }
            assert!(count > 5, "{place}: yalnızca {count} yazı okundu");
        }
        lang::set(Lang::English);
        for problem in [
            Problem::NoMicrophone,
            Problem::NoCable,
            Problem::MicrophoneMissing,
            Problem::OutputMissing,
            Problem::MicrophoneBlocked("x".into()),
            Problem::UnsupportedFormat,
            Problem::Silent("x".into()),
            Problem::Failed("x".into()),
        ] {
            check(
                &window(Screen { state: State::Waiting(problem), ..Default::default() }),
                "sorun",
            );
        }
        for state in [State::Starting, State::Muted, running()] {
            let mut s = Screen { voice: at("dev"), state, ..Default::default() };
            s.tunes[at("dev")].pitch = 2.5;
            s.program.answer = Some(crate::update::Answer::Newer([9, 0, 0]));
            let mut h = window(s);
            check(&h, "pencere");
            for tab in ["Microphone", "Speakers"] {
                click(&mut h, tab);
                check(&h, tab);
            }
            click(&mut h, "Effects");
            click(&mut h, "Voice");
            check(&h, "menü");
            h.key_press(Key::Escape);
            h.run_steps(20);
            h.state_mut().program.help = true;
            h.run_steps(20);
            check(&h, "yardım");
            h.state_mut().program.leaving = true;
            h.run_steps(20);
            check(&h, "kapanış");
            (h.state_mut().program.leaving, h.state_mut().program.help) = (false, false);
            h.run_steps(20);
            click(&mut h, "Settings");
            for tab in ["Program", "Shortcuts", "Updates", "Windows", "About"] {
                click(&mut h, tab);
                check(&h, tab);
            }
        }
    }

    /// Olağan boylarda hiçbir şey kaydırmadan görünür.
    #[test]
    fn nothing_scrolls_at_usual_sizes() {
        for (w, height) in [(1180.0, 760.0), (1000.0, 540.0), (700.0, 860.0), (1900.0, 1000.0)] {
            for lang in [Lang::Turkish, Lang::English] {
                lang::set(lang);
                let screen = Screen { state: running(), ..Default::default() };
                let h = window_of(vec2(w, height), screen);
                let low = h.get_by_label_contains(t("Gecikme", "Delay")).rect().bottom();
                // Deneme penceresinin 8 noktalık kendi kenarı vardır.
                assert!(low <= height - 8.0, "{w}x{height}: yazılar {low} noktasında bitiyor");
            }
        }
    }

    #[test]
    fn the_menu_lists_every_voice_and_closes_when_one_is_chosen() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        assert!(rows(&h).is_empty());
        click(&mut h, "Ses");
        // Olağan boyda hepsi kaydırmadan görünür.
        let seen = rows(&h);
        assert_eq!(seen.len(), PRESETS.len());
        assert!(seen.iter().all(|r| r.bottom() < 752.0), "{seen:?}");
        h.get_by_role_and_label(ROW, "Mağara").click();
        h.run_steps(20);
        assert_eq!(h.state().voice, at("magara"));
        assert!(rows(&h).is_empty());
    }

    /// Ok tuşları seçili sesten başlar, Enter seçer, Esc değiştirmeden kapatır.
    #[test]
    fn the_menu_works_from_the_keyboard() {
        let mut h = window(Screen { voice: at("dev"), state: running(), ..Default::default() });
        h.get_by_label("Ses").focus();
        for key in [Key::Enter, Key::ArrowDown, Key::Enter] {
            h.key_press(key);
            h.run_steps(20);
        }
        assert_eq!(h.state().voice, at("dev") + 1);
        assert!(rows(&h).is_empty());
        click(&mut h, "Ses");
        h.key_press(Key::Escape);
        h.run_steps(20);
        assert_eq!((h.state().voice, rows(&h).len()), (at("dev") + 1, 0));
    }

    /// Sığmayan menü kayar; ilk açılışta seçili ses görünür ve satırlar yana taşmaz.
    #[test]
    fn the_menu_shows_the_chosen_voice_at_every_size() {
        for (w, height) in SIZES {
            for voice in [0, 9, PRESETS.len() - 1] {
                let screen = Screen { voice, state: running(), ..Default::default() };
                let mut h = window_of(vec2(w, height), screen);
                h.get_by_label("Ses").scroll_to_me();
                h.run_steps(20);
                click(&mut h, "Ses");
                let r = h.get_by_role_and_label(ROW, PRESETS[voice].name()).rect();
                let inside = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, height));
                assert!(inside.contains_rect(r), "{w}x{height} {voice}: {r:?}");
            }
        }
    }

    #[test]
    fn the_window_takes_the_colour_of_the_voice_only_while_it_sounds() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        pick(&mut h, "Sincap");
        assert_eq!(h.state().shade, theme::tone("sincap"));
        click(&mut h, "Efekti kapat");
        assert_eq!(h.state().shade, theme::ASLEEP);
    }

    #[test]
    fn hearing_yourself_starts_off_and_warns_without_headphones() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        assert!(!h.state().setup.monitor);
        click(&mut h, "Kendimi duy");
        assert!(h.state().setup.monitor);
        h.get_by_label_contains("Seni dinletecek bir kulaklık bulunamadı.");
    }

    #[test]
    fn every_voice_starts_exactly_as_its_preset() {
        for (voice, preset) in PRESETS.iter().enumerate() {
            let screen = Screen { voice, state: running(), ..Default::default() };
            assert_eq!(screen.params(), Params::from_preset(preset, true));
            // Sürgünün adımına uymayan bir başlangıç, çizilince kendiliğinden kayardı.
            let h = window(screen);
            assert_eq!(h.state().params(), Params::from_preset(preset, true), "{}", preset.id);
            assert!(h.query_by_label("İlk hâline döndür").is_none());
            for knob in preset.knobs {
                h.get_by_role_and_label(egui::accesskit::Role::Slider, knob.name());
            }
        }
    }

    #[test]
    fn a_restart_finds_everything_as_it_was() {
        let mut s = Screen { voice: at("dev"), on: false, denoise: false, ..Default::default() };
        s.tunes[at("dev")].pitch = -6.0;
        s.setup = Setup {
            microphone: Some("m".into()),
            output: Some("c".into()),
            monitor: true,
            muted: true,
            ears: None,
        };
        s.mic.bands[2] = -5;
        s.mic.knobs[mic::GAIN] = 12;
        s.speaker.knobs[spk::PLACE] = 23;
        s.speaker_setup =
            SpeakerSetup { on: true, idle: Some("b".into()), output: Some("h".into()) };
        s.program.close_to_tray = true;
        s.program.keys = [None, Some(Hotkey::ctrl_alt_f(3))];
        s.program.key_sound = false;
        s.program.welcome = false;
        let again = Screen::from_config(&s.config());
        assert_eq!(again.config(), s.config());
        // Hoparlörde çınlamasın diye "Kendimi duy" yeniden açılmaz.
        assert_eq!(again.setup, Setup { monitor: false, ..s.setup.clone() });
        assert_eq!(again.params(), s.params());
        assert_eq!((again.mic, again.speaker), (s.mic, s.speaker));
        assert_eq!(again.speaker_setup, s.speaker_setup);
        assert_eq!(s.config().tunes.len(), 1);
    }

    /// 0.1 sürümlerinin dosyasında sese özel ayar yoktur; kayıtlı perde kalır, ötekiler olağan olur.
    #[test]
    fn settings_from_the_first_versions_still_open() {
        let old = "voice = \"megafon\"\n[tunes.megafon]\npitch = -3.5\nformant = 1.0\n";
        let s = Screen::from_config(&toml::from_str(old).unwrap());
        let megaphone = &PRESETS[at("megafon")];
        assert_eq!(s.voice, at("megafon"));
        assert_eq!(s.params().pitch, Pitch::Shift(-3.5));
        assert_eq!((s.params().formant, s.params().own), (1.0, megaphone.own()));
    }

    #[test]
    fn a_hand_edited_file_cannot_push_the_sound_out_of_range() {
        let mut c = Config { voice: "yok".into(), ..Default::default() };
        c.tunes
            .insert("dev".into(), Tune { pitch: -900.0, formant: 900.0, own: Some([255, 0, 7]) });
        c.tunes.insert("ince".into(), Tune { pitch: f32::NAN, ..Default::default() });
        c.tunes.insert("robot".into(), Tune { pitch: -12.0, ..Default::default() });
        let s = Screen::from_config(&c);
        assert_eq!(s.voice, 0);
        assert_eq!(s.tunes[at("dev")], Tune { pitch: -12.0, formant: 6.0, own: Some([100, 0, 7]) });
        assert_eq!(s.tunes[at("ince")], preset_tune(&PRESETS[at("ince")]));
        assert_eq!(s.tunes[at("robot")].pitch, *ROBOT.start());
    }

    #[test]
    fn the_robot_slider_moves_its_fixed_pitch() {
        let mut screen = Screen { voice: at("robot"), ..Default::default() };
        screen.tunes[at("robot")].pitch = 12.0;
        assert_eq!(screen.params().pitch, Pitch::Fixed(220.0));
        screen.tunes[at("robot")].pitch = *ROBOT.start();
        assert!(matches!(screen.params().pitch, Pitch::Fixed(hz) if hz >= 70.0));
    }

    #[test]
    fn a_microphone_that_is_too_loud_is_told_with_a_way_to_fix_it() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        for _ in 0..20 {
            h.state_mut().hear(Meters { input_peak: 1.0, ..Default::default() }, 0.03);
        }
        h.run_steps(5);
        h.get_by_label_contains("Sesin patlıyor");
        click(&mut h, "Windows ses ayarını aç");
        assert_eq!(h.state().program.asks, [Ask::OpenSoundSettings]);
    }

    #[test]
    fn the_level_rises_at_once_and_falls_slowly() {
        let mut s = Screen::default();
        s.hear(Meters { output_peak: 1.0, ..Default::default() }, 0.03);
        assert_eq!(s.level, 1.0);
        s.hear(Meters::default(), 0.03);
        assert!(s.level > 0.9 && s.level < 1.0);
        (0..40).for_each(|_| s.hear(Meters::default(), 0.03));
        assert_eq!(s.level, 0.0);
    }

    #[test]
    fn amounts_are_words() {
        assert_eq!(amount(-9.0, "kalın", "ince", "aynı"), "9 kalın");
        assert_eq!(amount(2.5, "iri", "ufak", "aynı"), "2,5 ufak");
        assert_eq!(amount(0.0, "iri", "ufak", "aynı"), "aynı");
    }
}
