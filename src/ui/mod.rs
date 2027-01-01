//! Pencere. Bir karakter seçme ekranı: üstte seçili ses sahnede, altta bütün sesler.
#![forbid(unsafe_code)]

mod faces;
mod theme;

use crate::audio::devices::{self, Device, Setup};
use crate::audio::live::{Live, State};
use crate::audio::shared::Meters;
use crate::dsp::effects::Effect;
use crate::dsp::engine::Params;
use crate::dsp::psola::Pitch;
use crate::presets::{PRESETS, Preset};
use eframe::egui::{
    self, Align, Align2, Button, CentralPanel, Checkbox, Color32, ComboBox, CursorIcon, FontId,
    Frame, Layout, Rect, RichText, Role, ScrollArea, Sense, Slider, Ui, UiBuilder, ViewportBuilder,
    WidgetInfo, pos2, vec2,
};
use faces::Mood;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use theme::Tone;

const TITLE: &str = "RST Voice Changer";
/// Bu genişlikten sonra yazılar yüzün yanına geçer.
const WIDE: f32 = 860.0;
/// Bu genişliğin altında sesler iki sıraya bölünür.
const ONE_ROW: f32 = 640.0;
const SWITCH: egui::Vec2 = vec2(128.0, 46.0);
/// Motorun kabul ettiği aralıklar, yarım ses. Robotun sabit perdesi 70 Hz'in altına inmez.
const PITCH: RangeInclusive<f32> = -12.0..=12.0;
const ROBOT: RangeInclusive<f32> = -7.0..=12.0;
const FORMANT: RangeInclusive<f32> = -5.0..=6.0;

/// Bir sesin sürgüleri, yarım ses. Robotta perde, kendi sabit perdesine göredir.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tune {
    pitch: f32,
    formant: f32,
}

impl Tune {
    fn of(p: &Preset) -> Tune {
        let pitch = if let Pitch::Shift(v) = p.pitch { v } else { 0.0 };
        Tune { pitch, formant: p.formant }
    }
}

/// Pencerenin gösterdiği ve değiştirdiği her şey. Sese yalnızca `App` dokunur.
pub struct Screen {
    pub voice: usize,
    tunes: [Tune; 8],
    pub on: bool,
    pub denoise: bool,
    pub setup: Setup,
    pub devices: Vec<Device>,
    pub state: State,
    pub meters: Meters,
    /// Ağzı açan seviye, 0..1; hemen çıkar, yavaş iner.
    pub level: f32,
    /// Ekrandaki renk; seçili sesin rengine doğru akar.
    shade: Tone,
    /// Yeni yüzün sahneye çıkışı: 1 aşağıda, 0 yerinde.
    rise: f32,
    /// Önceki karede ölçülen yükseklikler: üstteki ayarlar ve sesin yazıları.
    bar: f32,
    about: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            voice: 0,
            tunes: PRESETS.each_ref().map(Tune::of),
            on: true,
            denoise: true,
            setup: Setup::default(),
            devices: Vec::new(),
            state: State::Starting,
            meters: Meters::default(),
            level: 0.0,
            shade: theme::tone(PRESETS[0].id),
            rise: 0.0,
            bar: 60.0,
            about: 330.0,
        }
    }
}

impl Screen {
    pub fn params(&self) -> Params {
        let (preset, tune) = (&PRESETS[self.voice], self.tunes[self.voice]);
        Params {
            enabled: self.on,
            denoise: self.denoise,
            pitch: match preset.pitch {
                Pitch::Shift(_) => Pitch::Shift(tune.pitch),
                Pitch::Fixed(hz) => Pitch::Fixed(hz * (tune.pitch / 12.0).exp2()),
            },
            formant: tune.formant,
            effect: preset.effect,
        }
    }

    fn hear(&mut self, meters: Meters, seconds: f32) {
        self.meters = meters;
        // -40 dB ve altı sessizlik sayılır.
        let now = (1.0 + 20.0 * meters.output_peak.max(1e-6).log10() / 40.0).clamp(0.0, 1.0);
        self.level = now.max(self.level - 2.5 * seconds);
    }

    /// Giden ses, gerçekten değişmiş ses mi?
    fn changing(&self) -> bool {
        let same = Params { pitch: Pitch::Shift(0.0), formant: 0.0, ..self.params() };
        self.on && (self.params() != same || same.effect != Effect::None)
    }

    fn headline(&self) -> &'static str {
        match self.state {
            State::Starting => "Ses açılıyor",
            State::Waiting(_) => "Ses gitmiyor",
            State::Muted => "Mikrofon kapalı",
            State::Running { .. } if self.changing() => "Sesin değişiyor",
            State::Running { .. } => "Kendi sesin gidiyor",
        }
    }

    fn live(&self) -> bool {
        self.on && !matches!(self.state, State::Waiting(_) | State::Muted)
    }

    /// Renk ve yüz hedefe akar; yarıda ses değişirse bulunduğu yerden sürer.
    fn settle(&mut self, ui: &Ui) {
        let goal = if self.live() { theme::tone(PRESETS[self.voice].id) } else { theme::ASLEEP };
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
        let (columns, tile) = if w >= ONE_ROW {
            (8, (view.y * 0.235).clamp(92.0, 210.0).min(w / 8.0 * 1.25))
        } else {
            (4, (w / 4.0).clamp(88.0, 128.0))
        };
        let roster = tile * (8 / columns) as f32;
        let gap = 18.0;
        let least = if wide { self.about } else { self.about + 130.0 };
        let height = view.y.max(edge.min(28.0) + self.bar + least + roster + 2.0 * gap);
        let (page, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
        let stage = page.with_max_y(page.bottom() - roster);

        let inner = stage.shrink2(vec2(edge, edge.min(28.0)));
        let bar = self.part(ui, inner, "bar", |s, ui| s.devices(ui, w));
        let rest = inner.with_min_y(inner.top() + bar + gap).with_max_y(stage.bottom());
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
        for voice in 0..PRESETS.len() {
            let size = vec2(w / columns as f32, tile);
            let at = vec2((voice % columns) as f32 * size.x, (voice / columns) as f32 * size.y);
            self.tile(ui, Rect::from_min_size(stage.left_bottom() + at, size), voice);
        }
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

    fn devices(&mut self, ui: &mut Ui, w: f32) {
        let all = &self.devices;
        let (microphone, output) = (&mut self.setup.microphone, &mut self.setup.output);
        let switches = |ui: &mut Ui, denoise: &mut bool, monitor: &mut bool| {
            ui.add(Checkbox::new(denoise, "Gürültüyü azalt"));
            ui.add(Checkbox::new(monitor, "Kendimi duy"))
                .on_hover_text("Kulaklık tak; hoparlörde ses çınlar.");
        };
        if w >= WIDE {
            ui.horizontal(|ui| {
                let each = ((ui.available_width() - 318.0) / 2.0 - 12.0).min(460.0);
                choose(ui, "Mikrofon", all, true, microphone, each);
                choose(ui, "Çıkış", all, false, output, each);
                switches(ui, &mut self.denoise, &mut self.setup.monitor);
            });
        } else {
            let each = ui.available_width();
            choose(ui, "Mikrofon", all, true, microphone, each);
            choose(ui, "Çıkış", all, false, output, each);
            ui.horizontal(|ui| switches(ui, &mut self.denoise, &mut self.setup.monitor));
        }
    }

    /// Sahnedeki büyük yüz. Konuştukça ağzı oynar, gözleri fareyi izler.
    fn star(&mut self, ui: &Ui, room: Rect, wide: bool) {
        let preset = &PRESETS[self.voice];
        let (start, tune) = (Tune::of(preset), self.tunes[self.voice]);
        let (pitch, formant) = (tune.pitch - start.pitch, tune.formant - start.formant);
        // İri ses iri baş, ince perde uzun yüz demektir.
        let size = 1.0 - formant * 0.022;
        let stretch = vec2(size * (1.0 - pitch * 0.011), size * (1.0 + pitch * 0.008));

        let fit = match preset.id {
            "telsiz" => 3.2,
            "ince" => 2.95,
            _ => 2.75,
        };
        let r = (room.height() / fit).min(room.width() / 3.3).max(40.0);
        let floor = room.bottom() + if wide { 0.0 } else { 18.0 };
        let (sit, body) = match preset.id {
            "magara" => (1.0, false),
            "telsiz" => (1.06, false),
            "dev" => (1.0, true),
            _ => (1.16, true),
        };
        let middle = pos2(room.center().x, floor - r * sit * stretch.y.max(1.0));
        let p = ui.painter().with_clip_rect(room.expand2(vec2(0.0, 18.0)).with_max_y(floor));
        let down = vec2(0.0, self.rise * r * 1.2);
        if body {
            let wide = vec2(if preset.id == "dev" { 1.75 } else { 1.25 }, 0.62) * r;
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
        let preset = &PRESETS[self.voice];
        let full = ui.available_width();
        let room = if wide { full } else { full - SWITCH.x - 12.0 };
        // Uzun adlar da tek satırda kalır.
        let size = (view.x * 0.075)
            .clamp(44.0, 96.0)
            .min((view.y * 0.115).max(44.0))
            .min(room / preset.name.chars().count() as f32 * 1.75);
        ui.horizontal(|ui| {
            let name = RichText::new(preset.name).font(theme::display(size));
            ui.label(name.line_height(Some(size * 1.14)));
            if !wide {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.mute(ui));
            }
        });
        ui.heading(self.headline());
        if let State::Waiting(problem) = &self.state {
            ui.label(problem.text());
        }
        if self.state == State::Muted {
            ui.label("Karşı taraf seni duymuyor.");
        }
        ui.add_space(8.0);
        self.sliders(ui, wide, view.y < 620.0);
        if wide {
            ui.add_space(8.0);
        }
        // Sığmayan düğme alt satıra geçer.
        ui.horizontal_wrapped(|ui| {
            if wide {
                self.mute(ui);
            }
            self.bypass(ui);
            self.reset(ui);
        });
        let hint = self.hint();
        if !hint.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(hint).small());
        }
    }

    /// Mikrofonu kapatır ve açar.
    fn mute(&mut self, ui: &mut Ui) {
        let muted = &mut self.setup.muted;
        let text = if *muted { "Sesi aç" } else { "Sustur" };
        let button = Button::new(RichText::new(text).size(18.0).color(self.shade.back))
            .fill(self.shade.ink)
            .stroke(egui::Stroke::NONE)
            .min_size(SWITCH);
        if ui.add(button).clicked() {
            *muted = !*muted;
        }
    }

    /// Efekt kapalıyken ses değişmeden gitmeye devam eder.
    fn bypass(&mut self, ui: &mut Ui) {
        let text = if self.on { "Efekti kapat" } else { "Efekti aç" };
        if ui.add(Button::new(text).min_size(vec2(0.0, SWITCH.y))).clicked() {
            self.on = !self.on;
        }
    }

    /// Yalnızca sürgülere dokunulduysa görünür.
    fn reset(&mut self, ui: &mut Ui) {
        let start = Tune::of(&PRESETS[self.voice]);
        let changed = self.tunes[self.voice] != start;
        if changed
            && ui.add(Button::new("İlk hâline döndür").min_size(vec2(0.0, SWITCH.y))).clicked()
        {
            self.tunes[self.voice] = start;
        }
    }

    fn hint(&self) -> String {
        let cable = match &self.setup.output {
            None => true,
            Some(id) => self.devices.iter().any(|d| d.cable && d.id == *id),
        };
        let State::Running { monitor, .. } = &self.state else { return String::new() };
        let text = if self.setup.monitor && monitor.is_none() {
            "Seni dinletecek bir kulaklık bulunamadı."
        } else if cable {
            "Discord'da mikrofon olarak CABLE Output'u seç."
        } else {
            "Ses yalnızca bu aygıttan duyulur, Discord'a gitmez."
        };
        format!("{text} Gecikme {:.0} ms.", self.meters.latency_ms)
    }

    fn sliders(&mut self, ui: &mut Ui, wide: bool, low: bool) {
        let tone = self.shade;
        let tune = &mut self.tunes[self.voice];
        let pitch = match PRESETS[self.voice].pitch {
            Pitch::Shift(_) => PITCH,
            Pitch::Fixed(_) => ROBOT,
        };
        // Dar ya da alçak pencerede yan yana durup yüze yer açarlar.
        let (gap, full) = (24.0, ui.available_width());
        let side = full > 340.0 && (if wide { low } else { full > 440.0 });
        let each = if side { (full - gap) / 2.0 } else { full.min(440.0) };
        let mut add = |ui: &mut Ui| {
            slider(ui, tone, each, "Perde", &mut tune.pitch, pitch.clone(), ("kalın", "ince"));
            slider(ui, tone, each, "Karakter", &mut tune.formant, FORMANT, ("iri", "ufak"));
        };
        if side {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                add(ui);
            });
        } else {
            add(ui);
        }
    }

    /// Alttaki ses kutusu. Seçili olanın rengi sahneyle birleşir.
    fn tile(&mut self, ui: &mut Ui, rect: Rect, voice: usize) {
        let preset = &PRESETS[voice];
        let chosen = self.voice == voice;
        let r = ui.interact(rect, ui.scope_id().with(preset.id), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, preset.name));
        let tone = if chosen { self.shade } else { theme::tone(preset.id) };
        // Komşu kutuların arasında kenar yumuşatmasından çizgi kalmasın.
        let whole = Rect::from_min_max(rect.min.round(), rect.max.round());
        let p = ui.painter().with_clip_rect(whole.intersect(ui.clip_rect()));
        p.rect_filled(whole, 0.0, tone.back);

        let near = ui.ctx().animate_bool_responsive(r.id.with("near"), r.hovered() || chosen);
        let text = (rect.width() * 0.125).clamp(13.0, 19.0);
        let foot = text * 2.3;
        let size = ((rect.height() - foot) / 2.9).min(rect.width() / 3.1);
        let low = if matches!(preset.id, "telsiz" | "robot" | "ince") { 1.02 } else { 1.14 };
        let size = if matches!(preset.id, "telsiz" | "ince") { size * 0.9 } else { size };
        let middle = pos2(rect.center().x, rect.bottom() - foot - size * (low + 0.14 * near));
        let mood =
            Mood { mouth: if r.hovered() && !chosen { 0.5 } else { 0.0 }, ..Mood::default() };
        faces::draw(&p, preset.id, middle, size, mood, tone.back);
        let name = p.text(
            pos2(rect.center().x, rect.bottom() - foot * 0.52),
            Align2::CENTER_CENTER,
            preset.name,
            FontId::proportional(text),
            tone.ink,
        );
        if chosen {
            let line = Rect::from_center_size(
                pos2(name.center().x, whole.bottom() - 4.0),
                vec2(name.width(), 4.0),
            );
            p.rect_filled(line, 2.0, tone.ink);
        }
        if r.has_focus() {
            faces::ring(&p, whole, tone.ink);
        }
        if r.clicked() && !chosen {
            self.voice = voice;
            self.rise = 1.0;
        }
        r.on_hover_cursor(CursorIcon::PointingHand);
    }
}

/// Davranışı egui'nin sürgüsüdür (fare, ok tuşları, ekran okuyucu); görünüşü burada çizilir.
fn slider(
    ui: &mut Ui,
    tone: Tone,
    wide: f32,
    name: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    (low, high): (&str, &str),
) {
    ui.allocate_ui(vec2(wide, 64.0), |ui| {
        ui.vertical(|ui| {
            ui.set_width(wide);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = 30.0;
            let label = ui
                .horizontal(|ui| {
                    let label = ui.label(name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(amount(*value, low, high));
                    });
                    label
                })
                .inner;
            ui.spacing_mut().slider_width = wide;
            let r = ui
                .scope(|ui| {
                    let w = &mut ui.visuals_mut().widgets;
                    for x in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                        x.bg_fill = Color32::TRANSPARENT;
                        x.fg_stroke = egui::Stroke::NONE;
                        x.bg_stroke = egui::Stroke::NONE;
                    }
                    let slider = Slider::new(value, range.clone()).step_by(0.5).show_value(false);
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
    });
}

fn amount(value: f32, low: &str, high: &str) -> String {
    let size = value.abs();
    if size < 0.25 {
        return "değişmiyor".into();
    }
    let size = if size.fract() == 0.0 {
        format!("{size:.0}")
    } else {
        format!("{size:.1}").replace('.', ",")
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
) {
    let usable = || all.iter().filter(|d| d.input == input && !(input && d.cable));
    let auto = match devices::pick(all, &Setup::default()) {
        Ok((microphone, output)) => if input { &microphone.name } else { &output.name }.clone(),
        Err(_) if input => usable().find(|d| d.default).map_or("Yok", |d| &d.name).into(),
        Err(_) => "VB-CABLE yok".into(),
    };
    let text = match pick {
        None => auto.clone(),
        Some(id) => all.iter().find(|d| d.id == *id).map_or("Takılı değil", |d| &d.name).into(),
    };
    ui.allocate_ui_with_layout(vec2(wide, 38.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(wide);
        let label = ui.label(name);
        let combo = ui.available_width();
        ComboBox::from_id_salt(name)
            .selected_text(&text)
            .width(combo)
            .truncate()
            .show_ui(ui, |ui| {
                theme::on(ui, Tone { back: ui.visuals().window_fill, ink: theme::tone("").ink });
                ui.selectable_value(pick, None, format!("Kendiliğinden ({auto})"));
                for d in usable() {
                    ui.selectable_value(pick, Some(d.id.clone()), &d.name);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(text);
    });
}

/// Ses ile pencereyi bağlar.
struct App {
    screen: Screen,
    live: Live,
    sent: (Setup, Params),
    devices: Arc<Mutex<Vec<Device>>>,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let screen = Screen::default();
        let sent = (screen.setup.clone(), screen.params());
        let devices = Arc::new(Mutex::new(Vec::new()));
        let (to, ctx) = (Arc::downgrade(&devices), ctx.clone());
        // Aygıt listesi sürücüyü bekletebilir; pencere beklemez.
        std::thread::spawn(move || {
            while let Some(to) = to.upgrade() {
                if let Ok(Ok(new)) = std::panic::catch_unwind(devices::list) {
                    let mut old = to.lock().unwrap_or_else(PoisonError::into_inner);
                    if *old != new {
                        *old = new;
                        ctx.request_repaint();
                    }
                }
                drop(to);
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        App { live: Live::start(sent.0.clone(), sent.1), screen, sent, devices }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let seconds = ui.input(|i| i.stable_dt).min(0.1);
        self.screen.state = self.live.state();
        self.screen.hear(self.live.meters(), seconds);
        self.screen
            .devices
            .clone_from(&self.devices.lock().unwrap_or_else(PoisonError::into_inner));
        page(ui, &mut self.screen);
        let now = (self.screen.setup.clone(), self.screen.params());
        if now.1 != self.sent.1 {
            self.live.set_params(now.1);
        }
        if now.0 != self.sent.0 {
            self.live.set_setup(now.0.clone());
        }
        self.sent = now;
        // Ağız saniyede 30 kez yenilenir; uyuyan ya da küçültülmüş pencere boşuna çalışmaz.
        let busy = self.screen.live() && !ui.input(|i| i.viewport().minimized == Some(true));
        ui.ctx().request_repaint_after(Duration::from_millis(if busy { 33 } else { 300 }));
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
    });
}

pub fn run() -> eframe::Result {
    let viewport = ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([380.0, 420.0]);
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native(TITLE, options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))))
}

/// Pencereyi ses ve ekran açmadan çizmek için.
#[doc(hidden)]
pub mod preview {
    pub use super::{Screen, page, theme::apply};
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::devices::Problem;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn running() -> State {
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

    /// Seçili sesin adı sahnede de yazar; burada alttaki kutusu aranır.
    fn tile_of(h: &Harness<'static, Screen>, name: &str) -> Rect {
        h.get_by_role_and_label(egui::accesskit::Role::RadioButton, name).rect()
    }

    fn window(screen: Screen) -> Harness<'static, Screen> {
        window_of(vec2(1180.0, 760.0), screen)
    }

    fn window_of(size: egui::Vec2, screen: Screen) -> Harness<'static, Screen> {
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

    fn click(h: &mut Harness<'static, Screen>, label: &str) {
        h.get_by_label(label).click();
        h.run_steps(20);
    }

    #[test]
    fn a_click_on_a_name_changes_the_voice_and_its_sliders() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        h.get_by_label("Kendi sesin gidiyor");
        click(&mut h, "Dev");
        assert_eq!(h.state().params().pitch, Pitch::Shift(-9.0));
        assert_eq!(h.state().params().formant, -5.0);
        h.get_by_label("Sesin değişiyor");
        h.get_by_label("9 kalın");
        h.get_by_label("5 iri");
    }

    #[test]
    fn switching_the_effect_off_says_your_own_voice_goes_out() {
        let mut h = window(Screen { voice: 3, state: running(), ..Default::default() });
        click(&mut h, "Efekti kapat");
        assert!(!h.state().params().enabled);
        h.get_by_label("Kendi sesin gidiyor");
        click(&mut h, "Efekti aç");
        assert!(h.state().params().enabled);
        assert_eq!(h.state().voice, 3);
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
        for (w, height) in SIZES {
            for (voice, state) in [(0, running()), (3, running()), (7, problem.clone())] {
                let mut h =
                    window_of(vec2(w, height), Screen { voice, state, ..Default::default() });
                h.state_mut().tunes[voice].pitch += 1.0;
                h.run_steps(20);
                let mut seen: Vec<(String, Rect)> =
                    PRESETS.iter().map(|p| (p.name.to_owned(), tile_of(&h, p.name))).collect();
                for name in [
                    "Sustur",
                    "Efekti kapat",
                    "İlk hâline döndür",
                    "Gürültüyü azalt",
                    "Kendimi duy",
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

    /// Olağan boylarda hiçbir şey kaydırmadan görünür.
    #[test]
    fn nothing_scrolls_at_usual_sizes() {
        for (w, height) in [(1180.0, 760.0), (1000.0, 540.0), (700.0, 860.0), (1900.0, 1000.0)] {
            let h = window_of(vec2(w, height), Screen { state: running(), ..Default::default() });
            let low = tile_of(&h, "Mağara").bottom();
            // Deneme penceresinin 8 noktalık kendi kenarı vardır.
            assert!(
                (low - (height - 8.0)).abs() < 1.0,
                "{w}x{height}: sesler {low} noktasında bitiyor"
            );
        }
    }

    #[test]
    fn the_window_takes_the_colour_of_the_voice_only_while_it_sounds() {
        let mut h = window(Screen { state: running(), ..Default::default() });
        click(&mut h, "Sincap");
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
            let screen = Screen { voice, ..Default::default() };
            assert_eq!(screen.params(), Params::from_preset(preset, true));
        }
    }

    #[test]
    fn the_robot_slider_moves_its_fixed_pitch() {
        let mut screen = Screen { voice: 5, ..Default::default() };
        screen.tunes[5].pitch = 12.0;
        assert_eq!(screen.params().pitch, Pitch::Fixed(220.0));
        screen.tunes[5].pitch = *ROBOT.start();
        assert!(matches!(screen.params().pitch, Pitch::Fixed(hz) if hz >= 70.0));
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
        assert_eq!(amount(-9.0, "kalın", "ince"), "9 kalın");
        assert_eq!(amount(2.5, "iri", "ufak"), "2,5 ufak");
        assert_eq!(amount(0.0, "iri", "ufak"), "değişmiyor");
    }
}
