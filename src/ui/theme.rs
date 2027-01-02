//! Renkler ve yazılar. Pencerenin rengi seçili sesin rengidir; ayrı bir zemin yoktur.

use eframe::egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, Theme, Ui, vec2,
};
use std::sync::Arc;

const LIGHT: Color32 = Color32::from_rgb(0xFF, 0xFB, 0xF4);
const DARK: Color32 = Color32::from_rgb(0x1E, 0x16, 0x2C);

/// Zemin ve üstüne yazılan renk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub back: Color32,
    pub ink: Color32,
}

impl Tone {
    /// Zeminin yazı rengine yaklaşmış hâli; kutular ve gölgeler için.
    pub fn mix(&self, t: f32) -> Color32 {
        self.back.lerp_to_gamma(self.ink, t)
    }
}

pub fn tone(id: &str) -> Tone {
    let t = |r, g, b, ink| Tone { back: Color32::from_rgb(r, g, b), ink };
    match id {
        "kiz" => t(0xB0, 0x19, 0x68, LIGHT),
        "cocuk" => t(0x1F, 0x56, 0xC4, LIGHT),
        "kalin" => t(0xA8, 0x29, 0x34, LIGHT),
        "ince" => t(0xFF, 0xAE, 0xCB, DARK),
        "dev" => t(0x17, 0x5F, 0x45, LIGHT),
        "sincap" => t(0xFF, 0xA0, 0x3A, DARK),
        "robot" => t(0xB9, 0xB2, 0xF2, DARK),
        "telsiz" => t(0xFF, 0xD0, 0x3E, DARK),
        "magara" => t(0x2E, 0x28, 0x66, LIGHT),
        "canavar" => t(0x5B, 0x1F, 0x5E, LIGHT),
        "uzayli" => t(0xC8, 0xEE, 0x4E, DARK),
        "hayalet" => t(0x50, 0x4E, 0x70, LIGHT),
        "koro" => t(0xFF, 0xB0, 0x8F, DARK),
        "sualti" => t(0x0B, 0x5A, 0x78, LIGHT),
        "megafon" => t(0xF2, 0xE2, 0xBE, DARK),
        "dag" => t(0x9C, 0xDF, 0xC2, DARK),
        // Sekmeler.
        "mikrofon" => t(0xFF, 0x86, 0x72, DARK),
        "hoparlor" => t(0x0E, 0x63, 0x60, LIGHT),
        "dede" => t(0x6A, 0x40, 0x28, LIGHT),
        _ => t(0x7F, 0xD0, 0xE4, DARK),
    }
}

/// Ses değişmiyorken pencerenin rengi çekilir.
pub const ASLEEP: Tone = Tone { back: Color32::from_rgb(0xC9, 0xC5, 0xD0), ink: DARK };

/// Kalın başlık yazısı.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// Windows'un yazı tipi; yoksa egui'nin kendi yazısı kalır.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let spare = fonts.families[&FontFamily::Proportional].clone();
    for (name, file, family) in [
        ("text", "seguisb.ttf", FontFamily::Proportional),
        ("black", "seguibl.ttf", FontFamily::Name("display".into())),
    ] {
        let list = fonts.families.entry(family).or_insert_with(|| spare.clone());
        if let Ok(data) = std::fs::read(format!(r"C:\Windows\Fonts\{file}")) {
            list.insert(0, name.into());
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(data)));
        }
    }
    fonts
}

pub fn apply(ctx: &Context) {
    ctx.set_fonts(fonts());
    // Renk sesten geldiği için koyu ve açık görünüm ayrımı yoktur.
    ctx.set_theme(Theme::Light);
    ctx.style_mut_of(Theme::Light, |s| {
        for (style, size) in [
            (TextStyle::Body, 16.0),
            (TextStyle::Button, 16.0),
            (TextStyle::Heading, 20.0),
            (TextStyle::Small, 14.0),
        ] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
        s.animation_time = 0.14;
        s.spacing.item_spacing = vec2(12.0, 10.0);
        s.spacing.button_padding = vec2(14.0, 7.0);
        s.spacing.interact_size.y = 38.0;
        s.spacing.icon_width = 22.0;
        s.spacing.icon_width_inner = 13.0;
        s.visuals.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: shadow() };
        s.visuals.window_fill = LIGHT;
        s.visuals.menu_corner_radius = CornerRadius::same(12);
        paint(&mut s.visuals, Tone { back: LIGHT, ink: DARK });
    });
}

fn shadow() -> Color32 {
    DARK.gamma_multiply(0.3)
}

fn paint(v: &mut eframe::egui::Visuals, t: Tone) {
    v.override_text_color = Some(t.ink);
    v.selection.bg_fill = t.mix(0.2);
    v.selection.stroke = Stroke::new(3.0, t.ink);
    let w = &mut v.widgets;
    for (x, fill, line) in [
        (&mut w.inactive, 0.08, 0.62),
        (&mut w.hovered, 0.16, 1.0),
        (&mut w.active, 0.26, 1.0),
        (&mut w.open, 0.16, 1.0),
    ] {
        x.weak_bg_fill = t.mix(fill);
        x.bg_fill = t.mix(fill);
        x.bg_stroke = Stroke::new(1.5, t.mix(line));
        x.fg_stroke = Stroke::new(2.5, t.ink);
        x.corner_radius = CornerRadius::same(10);
        x.expansion = 0.0;
    }
}

/// Bu alandaki denetimler zeminin renklerini kullanır.
pub fn on(ui: &mut Ui, t: Tone) {
    paint(ui.visuals_mut(), t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::PRESETS;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let part = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b()) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn every_text_and_box_is_readable_on_its_ground() {
        for t in
            PRESETS.iter().map(|p| tone(p.id)).chain([ASLEEP, tone("mikrofon"), tone("hoparlor")])
        {
            // Kutuların içi zeminden biraz koyudur; yazı orada da okunur.
            for back in [t.back, t.mix(0.08), t.mix(0.16)] {
                assert!(contrast(back, t.ink) >= 4.5, "{t:?}: {}", contrast(back, t.ink));
            }
            let line = contrast(t.back, t.mix(0.62));
            assert!(line >= 3.0, "{t:?} kutu çizgisi: {line}");
        }
    }
}
