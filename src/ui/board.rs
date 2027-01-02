//! Mikrofon ve Hoparlör sekmelerinin ortak parçaları: ekolayzır, düğmeler ve hazır ayarlar.

use super::theme::{self, Tone};
use super::{Screen, WIDE, faces, slider};
use crate::dsp::tune::{BANDS, Knob, REACH, curve};
use crate::lang::{say, t};
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use eframe::egui::{
    Align, Align2, Button, ComboBox, FontId, Label, Layout, Rangef, Rect, Response, RichText, Role,
    Sense, Shape, Slider, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, remap, vec2,
};

/// Bir düğmenin ekrandaki hâli.
pub(super) struct Dial {
    /// `KNOBS` içindeki yeri.
    pub at: usize,
    pub name: &'static str,
    /// Üstüne gelince açıklaması.
    pub tip: &'static str,
    pub form: Form,
}

pub(super) enum Form {
    /// Değeri sözle yazan sürgü ve adımı.
    Bar(fn(i16) -> String, i16),
    List(Vec<(i16, &'static str)>),
}

pub(super) struct Group {
    pub name: &'static str,
    pub dials: Vec<Dial>,
}

pub(super) fn percent(v: i16) -> String {
    if v == 0 { t("kapalı", "off").into() } else { say!("%{v}", "{v}%") }
}

pub(super) fn decibels(v: i16) -> String {
    if v == 0 { "0 dB".into() } else { format!("{v:+} dB") }
}

/// Yüzde sürgüsü.
pub(super) fn bar(at: usize, name: &'static str, tip: &'static str) -> Dial {
    Dial { at, name, tip, form: Form::Bar(percent, 1) }
}

/// Öbekleri sığdığı kadar sütuna, boyları denk olacak biçimde dağıtır.
pub(super) fn dials<const K: usize>(
    ui: &mut Ui,
    tone: Tone,
    about: &[Knob; K],
    knobs: &mut [i16; K],
    groups: &[Group],
) {
    const GAP: f32 = 40.0;
    const TALL: f32 = 58.0;
    let full = ui.available_width();
    let columns = ((full + GAP) / (250.0 + GAP)).floor().clamp(1.0, 3.0);
    let wide = ((full - GAP * (columns - 1.0)) / columns).floor() - 1.0;
    let mut piles: Vec<(usize, Vec<&Group>)> = vec![(0, Vec::new()); columns as usize];
    for group in groups {
        // Başlık yaklaşık bir düğme kadar yer tutar.
        let pile = piles.iter_mut().min_by_key(|(tall, _)| *tall).expect("en az bir sütun var");
        pile.0 += group.dials.len() + 1;
        pile.1.push(group);
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (_, groups) in piles {
            ui.vertical(|ui| {
                ui.set_width(wide);
                ui.spacing_mut().item_spacing = vec2(12.0, 2.0);
                for group in groups {
                    ui.heading(group.name);
                    ui.add_space(4.0);
                    for dial in &group.dials {
                        let (k, v) = (&about[dial.at], &mut knobs[dial.at]);
                        let size = vec2(wide, TALL);
                        match &dial.form {
                            Form::Bar(words, step) => {
                                let mut now = *v as f32;
                                let range = (k.low as f32..=k.high as f32, *step as f64);
                                let words = |v: f32| words(v.round() as i16);
                                slider(ui, tone, size, dial.name, &mut now, range, words)
                                    .on_hover_text(dial.tip);
                                *v = now.round() as i16;
                            }
                            Form::List(all) => list(ui, size, dial, all, v),
                        }
                    }
                    ui.add_space(18.0);
                }
            });
        }
    });
}

fn list(ui: &mut Ui, size: Vec2, dial: &Dial, all: &[(i16, &'static str)], v: &mut i16) {
    let text = all.iter().find(|(x, _)| x == v).map_or("", |(_, name)| name);
    ui.allocate_ui(size, |ui| {
        ui.vertical(|ui| {
            ui.set_width(size.x);
            let label = ui.label(dial.name);
            ComboBox::from_id_salt(dial.name)
                .selected_text(text)
                .width(size.x)
                .height(420.0)
                .show_ui(ui, |ui| {
                    theme::on(
                        ui,
                        Tone { back: ui.visuals().window_fill, ink: theme::tone("").ink },
                    );
                    for (x, name) in all {
                        ui.selectable_value(v, *x, *name);
                    }
                })
                .response
                .labelled_by(label.id)
                .on_hover_text(dial.tip);
        });
    });
    ui.add_space(6.0);
}

/// Hazır ayarlar. Tıklananın sırasını verir.
pub(super) fn chips(
    ui: &mut Ui,
    tone: Tone,
    names: impl Iterator<Item = [&'static str; 2]>,
    chosen: Option<usize>,
) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        ui.spacing_mut().button_padding = vec2(12.0, 5.0);
        ui.spacing_mut().interact_size.y = 32.0;
        for (i, [turkish, english]) in names.enumerate() {
            let (name, on) = (t(turkish, english), chosen == Some(i));
            let mut text = RichText::new(name).size(15.0);
            if on {
                text = text.color(tone.back);
            }
            let mut button = Button::new(text).corner_radius(16);
            if on {
                button = button.fill(tone.ink);
            }
            let r = ui.add(button);
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
            if r.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// On bantlı ekolayzır. Her bant egui'nin dikey sürgüsüdür (fare, ok tuşları, ekran okuyucu);
/// çift tıklama sıfırlar. Eğri, sesin gerçekten nasıl değişeceğini gösterir.
pub(super) fn equalizer(ui: &mut Ui, tone: Tone, size: Vec2, bands: &mut [i16; 10]) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, 18.0, tone.mix(0.1));
    let scale = rect.width() > 460.0;
    let plot = Rect::from_min_max(
        rect.min + vec2(if scale { 48.0 } else { 8.0 }, 12.0),
        rect.max - vec2(if scale { 18.0 } else { 8.0 }, 34.0),
    );
    let each = plot.width() / bands.len() as f32;
    let middle = |i: f32| plot.left() + each * (i + 0.5);
    let reach = REACH as f32;
    let small = FontId::proportional(13.0);

    let mut grips: Vec<Response> = Vec::with_capacity(bands.len());
    for (i, v) in bands.iter_mut().enumerate() {
        let column = Rect::from_x_y_ranges(
            Rangef::point(middle(i as f32)).expand(each / 2.0),
            plot.y_range(),
        );
        let hz = BANDS[i];
        let name = if hz < 1000 { hz.to_string() } else { format!("{}k", hz / 1000) };
        let under = Rect::from_min_size(column.left_bottom() + vec2(0.0, 6.0), vec2(each, 20.0));
        let label = ui.put(under, Label::new(RichText::new(name).size(13.0)).extend());
        let place = UiBuilder::new()
            .max_rect(column)
            .id_salt(("bant", i))
            .layout(Layout::top_down(Align::Center));
        let mut ui = ui.new_child(place);
        ui.spacing_mut().slider_width = plot.height();
        ui.spacing_mut().interact_size.y = each.min(34.0);
        hide(&mut ui);
        let r = ui.add(Slider::new(v, -REACH..=REACH).vertical().show_value(false));
        if r.contains_pointer()
            && ui.input(|i| i.pointer.button_double_clicked(eframe::egui::PointerButton::Primary))
        {
            *v = 0;
        }
        grips.push(r.labelled_by(label.id));
    }

    let Some(first) = grips.first().map(|r| r.rect) else { return };
    let rail = first.y_range().shrink(first.width() / 2.5);
    let y = |db: f32| remap(db, -reach..=reach, rail.max..=rail.min);
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    for db in [-reach, 0.0, reach] {
        let line = Stroke::new(if db == 0.0 { 2.0 } else { 1.0 }, tone.mix(0.26));
        p.hline(plot.x_range(), y(db), line);
        if scale {
            let text = if db == 0.0 { "0 dB".into() } else { format!("{db:+.0}") };
            let at = pos2(plot.left() - 6.0, y(db));
            p.text(at, Align2::RIGHT_CENTER, text, small.clone(), tone.ink);
        }
    }
    for i in 0..bands.len() {
        p.vline(middle(i as f32), rail, Stroke::new(1.0, tone.mix(0.2)));
    }

    // Bantlar birer oktav arayla durur.
    let dots: Vec<_> = (0..=(plot.width() / 3.0) as usize)
        .map(|i| plot.left() + i as f32 * 3.0)
        .map(|x| {
            let octave = (x - middle(0.0)) / each;
            let db = curve(bands, (31.25 * octave.exp2()).clamp(20.0, 20_000.0));
            pos2(x, y(db.clamp(-reach - 2.0, reach + 2.0)))
        })
        .collect();
    let mut fill = Mesh::default();
    for dot in &dots {
        for pos in [*dot, pos2(dot.x, y(0.0))] {
            fill.vertices.push(Vertex { pos, uv: WHITE_UV, color: tone.ink.gamma_multiply(0.16) });
        }
    }
    for i in 0..(dots.len() as u32).saturating_sub(1) * 2 {
        fill.add_triangle(i, i + 1, i + 2);
    }
    p.add(Shape::mesh(fill));
    p.add(Shape::line(dots, Stroke::new(3.0, tone.ink)));

    for (i, (v, r)) in bands.iter().zip(&grips).enumerate() {
        let near = r.hovered() || r.dragged() || r.has_focus();
        let at = pos2(middle(i as f32), y(*v as f32));
        p.circle_filled(at, if near { 12.0 } else { 10.0 }, tone.back);
        p.circle_filled(at, if near { 9.0 } else { 7.0 }, tone.ink);
        if r.has_focus() {
            p.circle_filled(at, 3.0, tone.back);
        }
        if near || *v != 0 {
            // Tutamak üst kenardayken sayı altına geçer.
            let (away, side) = if *v > REACH - 4 {
                (13.0, Align2::CENTER_TOP)
            } else {
                (-13.0, Align2::CENTER_BOTTOM)
            };
            let text = if *v == 0 { "0".into() } else { format!("{v:+}") };
            p.text(at + vec2(0.0, away), side, text, small.clone(), tone.ink);
        }
    }
}

/// egui'nin kendi çizimi görünmez; yerine bizimki çizilir.
pub(super) fn hide(ui: &mut Ui) {
    let w = &mut ui.visuals_mut().widgets;
    for x in [&mut w.inactive, &mut w.hovered, &mut w.active] {
        x.bg_fill = eframe::egui::Color32::TRANSPARENT;
        x.fg_stroke = Stroke::NONE;
        x.bg_stroke = Stroke::NONE;
    }
}

impl Screen {
    /// İki sekmenin yerleşimi: solda durum ve seçimler, sağda ekolayzır, altta düğmeler.
    /// Ekolayzırın üstünden sekmenin karakteri bakar.
    pub(super) fn board(
        &mut self,
        ui: &mut Ui,
        view: Vec2,
        (face, mouth): (&str, f32),
        choices: impl FnOnce(&mut Self, &mut Ui),
        bands: impl FnOnce(&mut Self, &mut Ui, Vec2),
        rest: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let (wide, full) = (view.x >= WIDE, ui.available_width());
        let graph = (view.y * 0.36).clamp(190.0, 320.0);
        let head = if wide { 128.0 } else { 92.0 };
        let right = |s: &mut Self, ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (room, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), head), Sense::hover());
            s.peek(ui, room, face, mouth);
            bands(s, ui, vec2(ui.available_width(), graph));
        };
        if wide {
            let words = (full * 0.42).clamp(340.0, 560.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui(vec2(words, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(words);
                        ui.spacing_mut().item_spacing = vec2(12.0, 8.0);
                        choices(self, ui);
                    });
                });
                ui.add_space((full * 0.04).clamp(18.0, 52.0));
                ui.vertical(|ui| right(self, ui));
            });
        } else {
            ui.spacing_mut().item_spacing.y = 8.0;
            choices(self, ui);
            ui.vertical(|ui| right(self, ui));
        }
        ui.add_space(22.0);
        rest(self, ui);
    }

    /// Ekolayzırın arkasından bakan karakter; ağzı sesle açılır, gözleri fareyi izler.
    fn peek(&self, ui: &Ui, room: Rect, face: &str, mouth: f32) {
        let r = room.height() * 0.6;
        let middle = pos2(room.right() - r * 1.7, room.top() + r * 1.02);
        let p = ui.painter().with_clip_rect(room.intersect(ui.clip_rect()));
        let (time, mouse) = ui.input(|i| (i.time, i.pointer.latest_pos()));
        let (awake, blink) = (self.awake(), time.rem_euclid(5.2) > 5.06);
        let mood = faces::Mood {
            mouth: if awake { mouth } else { 0.0 },
            eyes: if awake && !blink { 1.0 } else { 0.0 },
            look: faces::look_at(middle, mouse, r),
            ..Default::default()
        };
        faces::draw(&p, face, middle, r, mood, self.shade.back);
    }
}
