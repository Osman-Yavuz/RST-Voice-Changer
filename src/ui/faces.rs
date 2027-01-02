//! Karakterler. Her sesin bir yüzü vardır; yalnızca düz şekillerle, her boyda çizilir.
//! Ölçüler başın yarı yüksekliğine göredir: (0, 0) yüzün ortası, (0, 1) çenedir.

use eframe::egui::epaint::{PathShape, PathStroke, QuadraticBezierShape};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use std::f32::consts::{PI, TAU};

const WHITE: Color32 = Color32::from_rgb(0xFF, 0xFB, 0xF4);
const DARK: Color32 = Color32::from_rgb(0x1E, 0x16, 0x2C);
const TONGUE: Color32 = Color32::from_rgb(0xE8, 0x5D, 0x6C);

/// Yüzün o anki hâli.
#[derive(Clone, Copy)]
pub struct Mood {
    /// Ağzın açıklığı, 0..1.
    pub mouth: f32,
    /// Göz kapağı: 1 açık, 0 kapalı.
    pub eyes: f32,
    /// Bakılan yön, en çok 1 uzunlukta.
    pub look: Vec2,
    /// Perde ve karakter sürgüleri başı uzatır ya da büyütür.
    pub stretch: Vec2,
}

impl Default for Mood {
    fn default() -> Self {
        Mood { mouth: 0.0, eyes: 1.0, look: Vec2::ZERO, stretch: Vec2::splat(1.0) }
    }
}

struct Pen<'a> {
    p: &'a Painter,
    center: Pos2,
    r: f32,
    mood: Mood,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.center + vec2(x, y) * self.mood.stretch * self.r
    }

    fn shape(&self, points: Vec<Pos2>, fill: Color32) {
        self.p.add(PathShape::convex_polygon(points, fill, PathStroke::NONE));
    }

    /// Daireden kareye giden yumuşak şekil; `n` büyüdükçe köşelenir.
    fn blob(&self, (x, y): (f32, f32), (w, h): (f32, f32), n: f32, fill: Color32) {
        let soft = |v: f32| v.signum() * v.abs().powf(2.0 / n);
        let points = (0..72).map(|i| {
            let a = i as f32 / 72.0 * TAU;
            self.at(x + w * soft(a.cos()), y + h * soft(a.sin()))
        });
        self.shape(points.collect(), fill);
    }

    fn oval(&self, at: (f32, f32), size: (f32, f32), fill: Color32) {
        self.blob(at, size, 2.0, fill);
    }

    fn poly(&self, points: &[(f32, f32)], fill: Color32) {
        self.shape(points.iter().map(|&(x, y)| self.at(x, y)).collect(), fill);
    }

    fn block(&self, (x, y): (f32, f32), (w, h): (f32, f32), round: f32, fill: Color32) {
        let rect = Rect::from_two_pos(self.at(x - w, y - h), self.at(x + w, y + h));
        self.p.rect_filled(rect, round * self.r, fill);
    }

    /// Uçları yuvarlak eğri.
    fn curve(&self, a: (f32, f32), mid: (f32, f32), b: (f32, f32), width: f32, color: Color32) {
        let (a, mid, b) = (self.at(a.0, a.1), self.at(mid.0, mid.1), self.at(b.0, b.1));
        let width = width * self.r;
        let line = QuadraticBezierShape::from_points_stroke(
            [a, mid, b],
            false,
            Color32::TRANSPARENT,
            Stroke::new(width, color),
        );
        self.p.add(Shape::line(line.flatten(Some(0.1)), Stroke::new(width, color)));
        self.p.circle_filled(a, width / 2.0, color);
        self.p.circle_filled(b, width / 2.0, color);
    }

    fn arch(&self, (x, y): (f32, f32), (w, h): (f32, f32), width: f32, color: Color32) {
        let points: Vec<_> = (0..=40)
            .map(|i| PI + i as f32 / 40.0 * PI)
            .map(|a| self.at(x + w * a.cos(), y + h * a.sin()))
            .collect();
        self.p.add(Shape::line(points, Stroke::new(width * self.r, color)));
    }

    fn eyes(&self, apart: f32, y: f32, size: f32, skin: Color32) {
        for x in [-apart, apart] {
            self.eye((x, y), size, skin);
        }
    }

    fn eye(&self, (x, y): (f32, f32), size: f32, skin: Color32) {
        if self.mood.eyes < 0.15 {
            let lid = if skin == DARK { WHITE } else { DARK };
            let drop = size * 0.5;
            self.curve((x - size, y), (x, y + drop * 1.6), (x + size, y), size * 0.34, lid);
            return;
        }
        self.oval((x, y), (size, size * self.mood.eyes), WHITE);
        let look = self.mood.look * size * 0.38;
        let pupil = size * 0.56;
        let at = (x + look.x, y + look.y * self.mood.eyes);
        self.oval(at, (pupil, pupil * self.mood.eyes), DARK);
        self.oval(
            (at.0 - pupil * 0.3, at.1 - pupil * 0.35 * self.mood.eyes),
            (pupil * 0.28, pupil * 0.28 * self.mood.eyes),
            WHITE,
        );
    }

    /// Susunca gülümseme, konuşunca açılan ağız.
    fn mouth(&self, y: f32, w: f32, tall: f32, line: Color32) {
        let open = self.mood.mouth;
        if open < 0.06 {
            return self.curve((-w, y), (0.0, y + w * 0.7), (w, y), w * 0.2, line);
        }
        let h = tall * (0.25 + 0.75 * open);
        let half = |w: f32, h: f32, top: f32| {
            (0..=32).map(move |i| {
                let a = i as f32 / 32.0 * PI;
                (w * a.cos(), top + h * a.sin())
            })
        };
        self.poly(&half(w, h, y).collect::<Vec<_>>(), DARK);
        // Dil, ağzın dip çizgisini izler.
        let tongue: Vec<_> = (6..=26)
            .map(|i| i as f32 / 32.0 * PI)
            .map(|a| (w * 0.86 * a.cos(), y + h * 0.94 * a.sin()))
            .collect();
        let low = tongue[0].1.max(y + h * 0.55);
        let tongue: Vec<_> = tongue.into_iter().filter(|t| t.1 >= low).collect();
        if tongue.len() > 2 {
            self.poly(&tongue, TONGUE);
        }
        let teeth = (h * 0.24).min(w * 0.2);
        let edge = w * (1.0 - (teeth / h).powi(2)).sqrt() * 0.94;
        self.poly(&[(-w * 0.94, y), (w * 0.94, y), (edge, y + teeth), (-edge, y + teeth)], WHITE);
    }
}

/// `r`, başın yarı yüksekliğidir; `back` arkadaki renktir.
pub fn draw(p: &Painter, id: &str, center: Pos2, r: f32, mood: Mood, back: Color32) {
    let pen = &Pen { p, center, r, mood };
    match id {
        "kiz" => girl(pen),
        "cocuk" => child(pen),
        "kalin" => deep(pen),
        "ince" => thin(pen),
        "dev" => giant(pen),
        "sincap" => squirrel(pen),
        "robot" => robot(pen),
        "telsiz" => radio(pen),
        "magara" => cave(pen, back),
        "canavar" => monster(pen),
        "uzayli" => alien(pen),
        "hayalet" => ghost(pen),
        "koro" => choir(pen),
        "sualti" => diver(pen),
        "megafon" => megaphone(pen, back),
        "dag" => mountain(pen, back),
        "dede" => grandpa(pen),
        "mikrofon" => microphone(pen),
        "hoparlor" => speaker(pen),
        _ => own(pen),
    }
}

/// Kulaklıklı oyuncu.
fn own(d: &Pen) {
    let (skin, phones) = (Color32::from_rgb(0xFF, 0x7A, 0x5C), DARK);
    d.blob((0.0, 0.0), (0.86, 1.0), 2.5, skin);
    // Saç
    d.blob((-0.2, -0.86), (0.5, 0.24), 2.2, Color32::from_rgb(0x5A, 0x2A, 0x4E));
    d.blob((0.34, -0.8), (0.4, 0.2), 2.2, Color32::from_rgb(0x5A, 0x2A, 0x4E));
    d.arch((0.0, -0.05), (0.96, 1.12), 0.13, phones);
    for x in [-0.95, 0.95] {
        d.block((x, 0.05), (0.15, 0.32), 0.14, phones);
        d.block((x, 0.05), (0.05, 0.16), 0.05, Color32::from_rgb(0xFF, 0xD2, 0x4A));
    }
    d.eyes(0.34, -0.14, 0.19, skin);
    d.mouth(0.34, 0.34, 0.42, DARK);
    d.curve((-0.95, 0.32), (-0.9, 0.84), (-0.42, 0.8), 0.07, phones);
    d.oval((-0.4, 0.8), (0.11, 0.08), phones);
}

/// Uzun saçlı, kâküllü, fiyonklu kız.
fn girl(d: &Pen) {
    let (skin, hair) = (Color32::from_rgb(0xFF, 0xCB, 0xA4), Color32::from_rgb(0x3B, 0x14, 0x3C));
    let (shine, bow) = (Color32::from_rgb(0x5E, 0x28, 0x5C), Color32::from_rgb(0xFF, 0xD2, 0x4A));
    d.blob((0.0, -0.2), (1.0, 1.0), 2.3, hair);
    for s in [-1.0, 1.0] {
        // Omza inen saç, ucu dışa kıvrık
        d.blob((s * 0.84, 0.42), (0.3, 0.86), 2.4, hair);
        d.oval((s * 0.98, 1.06), (0.3, 0.24), hair);
        d.curve((s * 0.94, 0.0), (s * 1.0, 0.5), (s * 0.9, 0.96), 0.05, shine);
    }
    d.blob((0.0, 0.1), (0.74, 0.84), 2.2, skin);
    // Kâkül
    d.blob((-0.3, -0.56), (0.52, 0.24), 2.2, hair);
    d.blob((0.38, -0.58), (0.44, 0.22), 2.2, hair);
    d.curve((-0.5, -0.86), (-0.1, -1.04), (0.3, -0.9), 0.07, shine);
    d.eyes(0.32, -0.02, 0.2, skin);
    for s in [-1.0, 1.0] {
        // Kirpikler göz kapağıyla iner.
        let lid = -0.02 - 0.19 * d.mood.eyes;
        d.curve((s * 0.15, lid + 0.07), (s * 0.34, lid - 0.1), (s * 0.53, lid + 0.07), 0.05, hair);
        d.curve((s * 0.47, lid), (s * 0.53, lid - 0.02), (s * 0.57, lid - 0.08), 0.045, hair);
        d.curve(
            (s * 0.53, lid + 0.07),
            (s * 0.59, lid + 0.06),
            (s * 0.64, lid + 0.01),
            0.045,
            hair,
        );
        d.oval((s * 0.48, 0.3), (0.13, 0.08), Color32::from_rgb(0xFF, 0x9E, 0x93));
    }
    d.mouth(0.44, 0.22, 0.34, DARK);
    for s in [-1.0, 1.0] {
        let wing = [(0.0, -0.06), (s * 0.3, -0.24), (s * 0.34, 0.16), (0.0, 0.08)];
        d.poly(&wing.map(|(x, y)| (0.58 + x, -0.96 + y)), bow);
    }
    d.oval((0.58, -0.95), (0.09, 0.1), Color32::from_rgb(0xE8, 0xA8, 0x1E));
}

/// Pervaneli şapkalı, çilli, ön dişi eksik çocuk.
fn child(d: &Pen) {
    let (skin, hair) = (Color32::from_rgb(0xFF, 0xC4, 0x94), Color32::from_rgb(0x8A, 0x3E, 0x18));
    let (cap, band) = (Color32::from_rgb(0xFF, 0x5B, 0x4A), Color32::from_rgb(0xFF, 0xD2, 0x4A));
    for s in [-1.0, 1.0] {
        d.oval((s * 0.96, 0.14), (0.18, 0.22), skin);
        d.oval((s * 0.72, -0.28), (0.26, 0.24), hair);
    }
    d.blob((0.0, 0.14), (0.94, 0.84), 2.3, skin);
    // Şapka ve sesle dönen pervane
    d.blob((0.0, -0.6), (0.82, 0.4), 2.6, cap);
    d.blob((0.0, -0.62), (0.26, 0.37), 2.2, band);
    d.curve((-0.8, -0.38), (0.0, -0.14), (0.8, -0.38), 0.14, band);
    d.block((0.0, -1.06), (0.03, 0.12), 0.0, DARK);
    let turn = 0.34 * (1.0 - 0.75 * d.mood.mouth);
    for s in [-1.0, 1.0] {
        d.oval((s * turn, -1.2), (turn, 0.08), if s < 0.0 { WHITE } else { band });
    }
    d.oval((0.0, -1.2), (0.07, 0.07), DARK);
    d.eyes(0.36, 0.06, 0.24, skin);
    for s in [-1.0, 1.0] {
        for (x, y) in [(0.52, 0.4), (0.64, 0.34), (0.62, 0.47)] {
            d.oval((s * x, y), (0.032, 0.032), Color32::from_rgb(0xD9, 0x7E, 0x4C));
        }
    }
    d.oval((0.0, 0.32), (0.09, 0.07), Color32::from_rgb(0xF0, 0x9A, 0x66));
    d.mouth(0.5, 0.3, 0.38, DARK);
    if d.mood.mouth > 0.25 {
        d.block((0.06, 0.53), (0.05, 0.045), 0.0, DARK);
    }
}

/// Kalın ses: geniş çene, kalın kaşlar, bıyık.
fn deep(d: &Pen) {
    let (skin, hair) = (Color32::from_rgb(0xFF, 0xB3, 0x7D), Color32::from_rgb(0x3A, 0x14, 0x1E));
    d.blob((0.0, -0.1), (1.0, 1.02), 3.0, hair);
    d.blob((0.0, 0.1), (1.04, 0.9), 3.6, skin);
    d.oval((0.0, 0.12), (0.17, 0.13), Color32::from_rgb(0xF0, 0x8C, 0x5A));
    d.eyes(0.42, -0.16, 0.16, skin);
    for s in [-1.0, 1.0] {
        d.curve((s * 0.2, -0.4), (s * 0.42, -0.5), (s * 0.68, -0.36), 0.15, hair);
    }
    d.mouth(0.5, 0.34, 0.36, DARK);
    for s in [-1.0, 1.0] {
        let lobe = [
            (0.0, 0.2),
            (s * 0.3, 0.24),
            (s * 0.58, 0.4),
            (s * 0.72, 0.6),
            (s * 0.4, 0.56),
            (0.0, 0.46),
        ];
        d.poly(&lobe, hair);
        d.oval((s * 0.26, 0.38), (0.3, 0.15), hair);
    }
    d.oval((0.0, 0.35), (0.14, 0.12), hair);
}

/// İnce ses: upuzun, narin bir yüz.
fn thin(d: &Pen) {
    let skin = Color32::from_rgb(0x7A, 0x3F, 0xC4);
    let light = Color32::from_rgb(0xFF, 0xE0, 0x6B);
    d.curve((0.0, -1.1), (0.05, -1.45), (0.3, -1.42), 0.07, skin);
    d.oval((0.34, -1.42), (0.11, 0.11), light);
    d.blob((0.0, 0.0), (0.56, 1.18), 2.3, skin);
    d.eyes(0.22, -0.34, 0.18, skin);
    for s in [-1.0, 1.0] {
        d.oval((s * 0.34, 0.12), (0.11, 0.07), Color32::from_rgb(0xA9, 0x6B, 0xE8));
    }
    d.mouth(0.34, 0.16, 0.34, WHITE);
}

/// Dev: sahneye zor sığar. Küçük gözler, koca ağız, alttan çıkan dişler.
fn giant(d: &Pen) {
    let (skin, shade) = (Color32::from_rgb(0xA8, 0xDB, 0x5E), Color32::from_rgb(0x7F, 0xB8, 0x3C));
    for s in [-1.0, 1.0] {
        d.poly(&[(s * 0.46, -0.84), (s * 0.98, -1.3), (s * 0.94, -0.56)], WHITE);
        d.oval((s * 1.24, -0.1), (0.2, 0.28), shade);
    }
    d.blob((0.0, 0.0), (1.22, 1.08), 3.2, skin);
    for (x, y, r) in [(-0.9, -0.45, 0.07), (-0.76, -0.62, 0.045), (0.9, 0.5, 0.07)] {
        d.oval((x, y), (r, r), shade);
    }
    d.eyes(0.3, -0.42, 0.17, skin);
    d.curve((-0.52, -0.66), (0.0, -0.5), (0.52, -0.66), 0.13, Color32::from_rgb(0x2D, 0x5A, 0x2A));
    let open = d.mood.mouth;
    let h = 0.1 + 0.42 * open;
    d.blob((0.0, 0.3), (0.78, h), 2.8, DARK);
    if open > 0.25 {
        d.oval((0.0, 0.3 + h * 0.62), (0.42, h * 0.28), TONGUE);
    }
    for s in [-1.0, 1.0] {
        let base = 0.3 + h * 0.86;
        d.poly(&[(s * 0.6, base), (s * 0.34, base), (s * 0.48, base - 0.4)], WHITE);
    }
}

fn squirrel(d: &Pen) {
    let (fur, light) = (Color32::from_rgb(0x9A, 0x4A, 0x1F), Color32::from_rgb(0xFF, 0xDF, 0xB0));
    // Kuyruk
    d.oval((1.02, 0.1), (0.42, 0.9), fur);
    d.oval((1.2, -0.72), (0.42, 0.36), fur);
    d.oval((1.06, 0.2), (0.17, 0.6), Color32::from_rgb(0xC6, 0x6A, 0x30));
    for s in [-1.0, 1.0] {
        d.poly(&[(s * 0.28, -0.66), (s * 0.74, -1.22), (s * 0.8, -0.4)], fur);
        d.poly(&[(s * 0.44, -0.66), (s * 0.68, -0.98), (s * 0.71, -0.5)], light);
    }
    d.blob((0.0, 0.0), (0.9, 0.84), 2.3, fur);
    for s in [-1.0, 1.0] {
        d.oval((s * 0.36, 0.34), (0.44, 0.34), light);
    }
    d.eyes(0.38, -0.16, 0.25, fur);
    d.oval((0.0, 0.12), (0.12, 0.085), DARK);
    let h = 0.05 + 0.26 * d.mood.mouth;
    d.oval((0.0, 0.34 + h), (0.18, h + 0.02), DARK);
    for s in [-1.0, 1.0] {
        d.block((s * 0.066, 0.41), (0.058, 0.11), 0.03, WHITE);
    }
}

fn robot(d: &Pen) {
    let (shell, edge) = (Color32::from_rgb(0x4B, 0x4A, 0x9C), Color32::from_rgb(0x34, 0x32, 0x75));
    let lamp = Color32::from_rgb(0xFF, 0xD2, 0x4A);
    d.block((0.0, -1.05), (0.04, 0.22), 0.0, edge);
    d.oval((0.0, -1.3), (0.12, 0.12), shell.lerp_to_gamma(lamp, 0.35 + 0.65 * d.mood.mouth));
    for s in [-1.0, 1.0] {
        d.block((s * 1.02, -0.05), (0.12, 0.26), 0.05, edge);
    }
    d.block((0.0, 0.0), (0.96, 0.88), 0.2, shell);
    d.block((0.0, -0.26), (0.74, 0.32), 0.14, DARK);
    for s in [-1.0, 1.0] {
        let look = d.mood.look * 0.07;
        let high = 0.15 * d.mood.eyes.max(0.14);
        d.block((s * 0.34 + look.x, -0.26 + look.y), (0.15, high), 0.04, lamp);
    }
    // Ağız: sesle yükselen çubuklar.
    for i in -3..=3i32 {
        let wave = [1.0, 0.72, 0.9, 0.5][i.unsigned_abs() as usize];
        let h = 0.035 + 0.2 * d.mood.mouth * wave;
        d.block((i as f32 * 0.17, 0.46), (0.052, h), 0.04, WHITE);
    }
}

fn radio(d: &Pen) {
    let (shell, edge) = (Color32::from_rgb(0x2F, 0x6B, 0x5E), Color32::from_rgb(0x1E, 0x48, 0x40));
    d.block((-0.44, -1.32), (0.1, 0.5), 0.1, edge);
    d.block((0.3, -1.06), (0.16, 0.14), 0.05, edge);
    d.block((-0.76, 0.0), (0.08, 0.28), 0.05, Color32::from_rgb(0xF0, 0x5A, 0x3C));
    d.block((0.0, 0.05), (0.72, 1.08), 0.16, shell);
    d.block((0.0, -0.42), (0.54, 0.36), 0.1, Color32::from_rgb(0xBF, 0xEE, 0xC0));
    d.eyes(0.22, -0.42, 0.17, Color32::from_rgb(0xBF, 0xEE, 0xC0));
    // Ağız: sesle yanan hoparlör yarıkları.
    for i in 0..5 {
        let near = 1.0 - (i as f32 - 2.0).abs() * 0.2;
        let lit = (d.mood.mouth * 1.5 * near).min(1.0);
        let color = edge.lerp_to_gamma(Color32::from_rgb(0xFF, 0xE2, 0x6A), lit);
        d.block((0.0, 0.2 + i as f32 * 0.16), (0.5 * (0.86 + 0.14 * lit), 0.045), 0.04, color);
    }
}

/// Mağara: gözler karanlığın içinden bakar, ses dalga dalga dışarı yayılır.
fn cave(d: &Pen, back: Color32) {
    let (rock, shade) = (Color32::from_rgb(0x8C, 0x86, 0xE0), Color32::from_rgb(0x6A, 0x63, 0xC2));
    for i in (1..=3).rev() {
        let far = i as f32;
        let w = 1.1 + far * (0.13 + 0.09 * d.mood.mouth);
        let color = back.lerp_to_gamma(rock, 0.55 / far);
        d.arch((0.0, 1.0), (w, w * 1.72), 0.045, color);
    }
    let mound = |w: f32, h: f32| -> Vec<(f32, f32)> {
        (0..=48)
            .map(|i| PI + i as f32 / 48.0 * PI)
            .map(|a| (w * a.cos(), 1.0 + h * a.sin().signum() * a.sin().abs().powf(0.8)))
            .collect()
    };
    d.poly(&mound(1.1, 1.9), rock);
    for (x, y, w, h) in
        [(-0.72, -0.05, 0.14, 0.07), (0.6, -0.42, 0.18, 0.08), (0.86, 0.34, 0.1, 0.06)]
    {
        d.oval((x, y), (w, h), shade);
    }
    let (w, h) = (0.66 + 0.08 * d.mood.mouth, 1.26 + 0.14 * d.mood.mouth);
    d.poly(&mound(w, h), DARK);
    let top = 1.0 - h;
    for (x, long) in [(-0.34, 0.3), (-0.1, 0.22), (0.14, 0.34), (0.36, 0.24)] {
        let y = top + 0.1 + 0.55 * f32::powi(x, 2);
        d.poly(&[(x - 0.1, y), (x + 0.1, y), (x, y + long)], rock);
    }
    for s in [-1.0, 1.0] {
        let glow = Color32::from_rgb(0xFF, 0xD2, 0x4A);
        let (x, y) = (s * 0.24, 0.42);
        if d.mood.eyes < 0.15 {
            d.curve((x - 0.13, y), (x, y + 0.1), (x + 0.13, y), 0.05, glow);
            continue;
        }
        d.oval((x, y), (0.15, 0.18 * d.mood.eyes), glow);
        let look = d.mood.look * 0.05;
        d.oval((x + look.x, y + look.y), (0.06, 0.12 * d.mood.eyes), DARK);
    }
}

/// Canavar: tek göz, dikenli post, testere dişler.
fn monster(d: &Pen) {
    let (fur, light) = (Color32::from_rgb(0xF0, 0x5A, 0x8C), Color32::from_rgb(0xFF, 0x8F, 0xB0));
    for i in 0..18 {
        let a = i as f32 / 18.0 * TAU;
        let side = |turn: f32, far: f32| (far * (a + turn).cos(), far * (a + turn).sin());
        let long = if i % 2 == 0 { 1.26 } else { 1.14 };
        d.poly(&[side(-0.2, 0.9), side(0.0, long), side(0.2, 0.9)], fur);
    }
    d.oval((0.0, 0.0), (1.02, 1.0), fur);
    for (x, y, size) in [(-0.68, 0.16, 0.08), (0.7, 0.06, 0.1), (0.56, -0.62, 0.06)] {
        d.oval((x, y), (size, size), light);
    }
    d.eye((0.0, -0.32), 0.38, fur);
    let h = 0.1 + 0.34 * d.mood.mouth;
    d.blob((0.0, 0.48), (0.62, h), 3.0, DARK);
    for i in -2..=2i32 {
        let x = i as f32 * 0.22;
        let top = 0.48 - h * 0.96;
        d.poly(&[(x - 0.1, top), (x + 0.1, top), (x, top + 0.2)], WHITE);
    }
}

/// Uzaylı: aşağı doğru daralan baş, yatık kara gözler.
fn alien(d: &Pen) {
    let (skin, shade) = (Color32::from_rgb(0x2F, 0x8F, 0x83), Color32::from_rgb(0x1F, 0x6B, 0x66));
    let lamp = Color32::from_rgb(0xFF, 0x7A, 0x5C);
    for s in [-1.0, 1.0] {
        d.curve((s * 0.36, -0.8), (s * 0.42, -1.1), (s * 0.66, -1.2), 0.06, shade);
        d.oval(
            (s * 0.68, -1.22),
            (0.11, 0.11),
            shade.lerp_to_gamma(lamp, 0.5 + 0.5 * d.mood.mouth),
        );
    }
    let head: Vec<_> = (0..72)
        .map(|i| i as f32 / 72.0 * TAU)
        .map(|a| ((0.98 - 0.24 * a.sin()) * a.cos(), a.sin() - 0.02))
        .collect();
    d.poly(&head, skin);
    for s in [-1.0, 1.0] {
        let (x, y, open) = (s * 0.42, -0.1, d.mood.eyes);
        if open < 0.15 {
            d.curve((x - 0.24, y - s * 0.1), (x, y + 0.14), (x + 0.24, y + s * 0.1), 0.06, DARK);
            continue;
        }
        // Dış köşesi yukarıda, yatık yumurta.
        let lean = -s * 0.45f32;
        let eye: Vec<_> = (0..48)
            .map(|i| i as f32 / 48.0 * TAU)
            .map(|a| (0.34 * a.cos(), 0.23 * open * a.sin()))
            .map(|(u, v)| {
                (x + u * lean.cos() - v * lean.sin(), y + u * lean.sin() + v * lean.cos())
            })
            .collect();
        d.poly(&eye, DARK);
        let look = d.mood.look * 0.09;
        d.oval((x + look.x - 0.05, y + look.y - 0.06 * open), (0.07, 0.07 * open), WHITE);
    }
    d.mouth(0.5, 0.18, 0.24, DARK);
}

/// Hayalet: dalgalı etekli çarşaf, konuşunca yuvarlanan ağız.
fn ghost(d: &Pen) {
    let (sheet, shade) = (WHITE, Color32::from_rgb(0xD9, 0xD6, 0xEA));
    for s in [-1.0, 1.0] {
        d.oval((s * 0.86, 0.26), (0.24, 0.17), sheet);
    }
    d.block((0.0, 0.36), (0.797, 0.48), 0.0, sheet);
    d.blob((0.0, -0.12), (0.8, 0.96), 2.3, sheet);
    for i in 0..4 {
        d.oval((-0.6 + i as f32 * 0.4, 0.86), (0.2, 0.24), sheet);
    }
    for s in [-1.0, 1.0] {
        d.oval((s * 0.5, 0.2), (0.13, 0.08), shade);
        let (x, y) = (s * 0.3, -0.18);
        if d.mood.eyes < 0.15 {
            d.curve((x - 0.14, y), (x, y + 0.12), (x + 0.14, y), 0.06, DARK);
            continue;
        }
        let look = d.mood.look * 0.07;
        d.oval((x + look.x, y + look.y), (0.13, 0.21 * d.mood.eyes), DARK);
        d.oval((x + look.x - 0.04, y + look.y - 0.08), (0.04, 0.05 * d.mood.eyes), WHITE);
    }
    let open = d.mood.mouth;
    d.oval((0.0, 0.32 + 0.1 * open), (0.1 + 0.08 * open, 0.06 + 0.22 * open), DARK);
}

/// Koro: ağızlarını sırayla açan üç kişi.
fn choir(d: &Pen) {
    let singer = |x: f32, y: f32, size: f32, skin: Color32, hair: Color32, mouth: f32| {
        let p = Pen { p: d.p, center: d.at(x, y), r: d.r * size, mood: Mood { mouth, ..d.mood } };
        p.oval((0.0, -0.1), (0.98, 1.06), hair);
        p.blob((0.0, 0.1), (0.86, 0.94), 2.4, skin);
        p.eyes(0.34, -0.1, 0.19, skin);
        let open = p.mood.mouth;
        if open < 0.06 {
            p.mouth(0.42, 0.26, 0.3, DARK);
        } else {
            p.oval((0.0, 0.52), (0.16 + 0.08 * open, 0.08 + 0.26 * open), DARK);
        }
    };
    let open = d.mood.mouth;
    let rgb = Color32::from_rgb;
    singer(-0.86, 0.26, 0.66, rgb(0x8A, 0x4F, 0x34), DARK, (open * 1.3 - 0.1).clamp(0.0, 1.0));
    singer(0.86, 0.26, 0.66, rgb(0xFF, 0xDF, 0xB8), rgb(0xC2, 0x3B, 0x2E), open * 0.7);
    singer(0.0, 0.08, 0.86, rgb(0xFF, 0xC8, 0x5A), rgb(0x3C, 0x3A, 0x8C), open);
}

/// Su altı: maskeli ve şnorkelli dalgıç; konuştukça kabarcık çıkar.
fn diver(d: &Pen) {
    let (skin, mask) = (Color32::from_rgb(0xFF, 0xB0, 0x86), Color32::from_rgb(0xFF, 0xC9, 0x3C));
    let (cap, water) = (Color32::from_rgb(0xF0, 0x5A, 0x3C), Color32::from_rgb(0xA9, 0xE6, 0xF2));
    d.curve((1.02, -1.3), (1.1, -0.2), (0.98, 0.52), 0.15, mask);
    d.curve((0.98, 0.52), (0.84, 0.74), (0.5, 0.62), 0.13, mask);
    d.blob((0.0, -0.06), (0.9, 1.0), 2.5, cap);
    d.blob((0.0, 0.14), (0.86, 0.84), 2.6, skin);
    d.block((0.0, -0.2), (0.92, 0.09), 0.0, DARK);
    d.blob((0.0, -0.18), (0.74, 0.42), 3.4, mask);
    d.blob((0.0, -0.18), (0.62, 0.31), 3.2, water);
    d.eyes(0.28, -0.16, 0.19, water);
    d.mouth(0.5, 0.26, 0.3, DARK);
    // Ses yükseldikçe kabarcıklar yukarı kaçar.
    let rise = d.mood.mouth;
    for (x, y, size) in [(-1.0, 0.36, 0.12), (-1.16, -0.06, 0.08), (-0.98, -0.4, 0.15)] {
        let size = size * (0.55 + 0.45 * rise);
        d.oval((x, y - 0.3 * rise), (size, size), water);
        d.oval((x - size * 0.3, y - 0.3 * rise - size * 0.3), (size * 0.3, size * 0.3), WHITE);
    }
}

/// Megafon: gözleri gövdesinde, ağzı borunun ucunda.
fn megaphone(d: &Pen, back: Color32) {
    let (shell, edge) = (Color32::from_rgb(0xE2, 0x45, 0x2B), Color32::from_rgb(0xA8, 0x2A, 0x1C));
    let steel = Color32::from_rgb(0x4A, 0x40, 0x5C);
    for i in (1..=3).rev() {
        let far = i as f32;
        let w = 0.2 + far * (0.1 + 0.09 * d.mood.mouth);
        let color = back.lerp_to_gamma(shell, (0.25 + 0.6 * d.mood.mouth) / far.sqrt());
        let points = (0..=24)
            .map(|k| (k as f32 / 24.0 - 0.5) * 2.0)
            .map(|a| d.at(0.74 + w * a.cos(), -0.1 + (0.5 + 0.17 * far) * a.sin()));
        d.p.add(Shape::line(points.collect(), Stroke::new(0.07 * d.r, color)));
    }
    d.block((-0.42, 0.66), (0.13, 0.42), 0.1, steel);
    d.block((-1.02, -0.1), (0.18, 0.3), 0.1, steel);
    d.poly(&[(-0.96, -0.42), (0.62, -1.0), (0.62, 0.8), (-0.96, 0.22)], shell);
    d.poly(&[(-0.96, 0.06), (0.62, 0.42), (0.62, 0.8), (-0.96, 0.22)], edge);
    d.oval((0.62, -0.1), (0.3, 0.92), edge);
    d.oval((0.64, -0.1), (0.23, 0.78), DARK);
    let open = 0.25 + 0.75 * d.mood.mouth;
    d.oval((0.66, -0.1), (0.13 * open, 0.5 * open), TONGUE);
    d.eye((-0.42, -0.28), 0.18, shell);
    d.eye((0.02, -0.32), 0.2, shell);
}

/// Mikrofon sekmesinin karakteri: kafesi başı, ağzı kafesin altında.
fn microphone(d: &Pen) {
    let (mesh, dark) = (Color32::from_rgb(0x4A, 0x40, 0x5C), Color32::from_rgb(0x33, 0x2B, 0x44));
    let band = Color32::from_rgb(0xFF, 0xD2, 0x4A);
    d.poly(&[(-0.5, 0.8), (0.5, 0.8), (0.34, 2.2), (-0.34, 2.2)], dark);
    d.oval((0.0, 0.0), (1.0, 1.0), mesh);
    // Kafesin telleri; yüzün olduğu yere girmez.
    for i in -2..=2i32 {
        let x = i as f32 * 0.3;
        let high = (0.93 - x * x).max(0.0).sqrt();
        d.curve((x, -high), (x * 1.05, -high * 0.8), (x * 1.08, -high * 0.58), 0.035, dark);
    }
    d.arch((0.0, -0.42), (0.86, 0.14), 0.035, dark);
    d.eyes(0.36, -0.12, 0.25, mesh);
    d.mouth(0.3, 0.34, 0.5, WHITE);
    d.block((0.0, 0.94), (0.72, 0.13), 0.1, band);
}

/// Hoparlör sekmesinin karakteri: ağzı, sesle öne çıkan büyük koni.
fn speaker(d: &Pen) {
    let (shell, edge) = (Color32::from_rgb(0xE8, 0x8A, 0x3C), Color32::from_rgb(0xB9, 0x62, 0x20));
    d.block((0.0, 0.5), (0.98, 1.5), 0.2, edge);
    d.block((0.0, 0.46), (0.9, 1.4), 0.16, shell);
    d.eyes(0.4, -0.5, 0.26, shell);
    let push = 1.0 + 0.12 * d.mood.mouth;
    d.oval((0.0, 0.42), (0.66, 0.66), edge);
    d.oval((0.0, 0.42), (0.58 * push, 0.58 * push), DARK);
    d.oval((0.0, 0.42), (0.38 * push, 0.38 * push), Color32::from_rgb(0x4A, 0x40, 0x5C));
    let open = 0.16 + 0.16 * d.mood.mouth;
    d.oval((0.0, 0.42), (open, open), if d.mood.mouth > 0.06 { TONGUE } else { DARK });
}

/// Dağ: sesi, arkasında büyüyen dağlar olarak geri döner.
fn mountain(d: &Pen, back: Color32) {
    let (rock, shade) = (Color32::from_rgb(0x3F, 0x6F, 0x86), Color32::from_rgb(0x2D, 0x54, 0x6B));
    let peak =
        |w: f32, top: f32| [(-w, 1.0), (-0.16, top + 0.1), (0.0, top), (0.16, top + 0.1), (w, 1.0)];
    for i in (1..=3).rev() {
        let far = i as f32 * (0.1 + 0.12 * d.mood.mouth);
        let color = back.lerp_to_gamma(rock, 0.5 / i as f32);
        d.poly(&peak(1.2 + far, -1.1 - far), color);
    }
    d.poly(&peak(1.2, -1.1), rock);
    d.poly(&[(0.16, -1.0), (1.2, 1.0), (0.5, 1.0), (0.3, 0.0)], shade);
    // Kar: tepe ve aşağı sarkan üç diş.
    d.poly(&[(-0.38, -0.58), (-0.16, -1.0), (0.0, -1.1), (0.16, -1.0), (0.38, -0.58)], WHITE);
    for (x, long) in [(-0.25, 0.16), (0.0, 0.22), (0.25, 0.16)] {
        d.poly(&[(x - 0.13, -0.59), (x + 0.13, -0.59), (x, -0.59 + long)], WHITE);
    }
    d.eyes(0.27, -0.06, 0.17, rock);
    d.mouth(0.34, 0.3, 0.42, DARK);
}

/// Dede: kel baş, yuvarlak gözlük, gür ak sakal.
fn grandpa(d: &Pen) {
    let (skin, pink) = (Color32::from_rgb(0xFF, 0xC4, 0x9A), Color32::from_rgb(0xF2, 0x9C, 0x78));
    let (hair, steel) = (Color32::from_rgb(0xF1, 0xEE, 0xF4), Color32::from_rgb(0xFF, 0xD2, 0x4A));
    for s in [-1.0, 1.0] {
        d.oval((s * 0.92, -0.06), (0.17, 0.24), pink);
        d.oval((s * 0.84, -0.3), (0.2, 0.26), hair);
    }
    d.blob((0.0, 0.0), (0.86, 1.0), 2.4, skin);
    // Alın çizgileri
    for (y, w) in [(-0.74, 0.26), (-0.62, 0.34)] {
        d.curve((-w, y), (0.0, y - 0.05), (w, y), 0.035, pink);
    }
    let drop = 0.12 * d.mood.mouth;
    for (x, y, size) in
        [(-0.62, 0.42, 0.28), (0.62, 0.42, 0.28), (-0.38, 0.76, 0.34), (0.38, 0.76, 0.34)]
    {
        d.oval((x, y + drop * 0.5), (size, size), hair);
    }
    d.oval((0.0, 0.86 + drop), (0.42, 0.4), hair);
    let open = d.mood.mouth;
    if open >= 0.06 {
        d.oval((0.0, 0.54 + 0.06 * open), (0.2, 0.05 + 0.16 * open), DARK);
    }
    for s in [-1.0, 1.0] {
        d.oval((s * 0.2, 0.4), (0.27, 0.12), hair);
    }
    d.oval((0.0, 0.2), (0.17, 0.15), pink);
    d.eyes(0.36, -0.1, 0.17, skin);
    for s in [-1.0, 1.0] {
        let ring = (0..=40).map(|i| i as f32 / 40.0 * TAU);
        let ring = ring.map(|a| d.at(s * 0.36 + 0.27 * a.cos(), -0.1 + 0.27 * a.sin()));
        d.p.add(Shape::line(ring.collect(), Stroke::new(0.05 * d.r, steel)));
        d.curve((s * 0.18, -0.46), (s * 0.36, -0.54), (s * 0.6, -0.42), 0.13, hair);
    }
    d.curve((-0.09, -0.12), (0.0, -0.18), (0.09, -0.12), 0.05, steel);
}

/// Gözlerin, verilen noktaya bakış yönü.
pub fn look_at(from: Pos2, to: Option<Pos2>, r: f32) -> Vec2 {
    let Some(to) = to else { return Vec2::ZERO };
    let way = (to - from) / (r * 3.0).max(1.0);
    if way.length() > 1.0 { way.normalized() } else { way }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn eyes_follow_but_never_leave_the_socket() {
        let from = pos2(100.0, 100.0);
        assert_eq!(look_at(from, None, 50.0), Vec2::ZERO);
        assert!(look_at(from, Some(pos2(9000.0, 100.0)), 50.0).length() <= 1.0001);
        assert!(look_at(from, Some(pos2(110.0, 100.0)), 50.0).x > 0.0);
    }
}
