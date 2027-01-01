//! Mikrofonun seviyesi ve ondan çıkan öğüt. Sessiz duran kullanıcı uyarılmaz: "duyulmuyor"
//! sözü yalnızca mikrofon açıldığından beri hiç konuşma gelmediyse söylenir.

use crate::lang::t;

/// Tepe bu değere varınca mikrofon sesi kırpıyor demektir.
const CLIPPED: f32 = 0.985;
/// Konuşma sayılan en düşük tepe, yaklaşık -30 dB. Oda gürültüsü altında kalır.
const SPEECH: f32 = 0.03;
/// Hiç konuşma gelmezse öğütten önce beklenen süre, saniye.
const PATIENCE: f32 = 12.0;
/// Tek bir alkış uyarı çıkarmasın diye art arda gereken kırpılmış okuma.
const BURST: f32 = 6.0;
/// Uyarının ekranda kaldığı süre, saniye.
const HOLD: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Advice {
    TooLoud,
    Unheard,
}

impl Advice {
    pub fn text(self) -> &'static str {
        match self {
            Advice::TooLoud => t(
                "Sesin patlıyor. Mikrofonun sesini Windows'tan kıs ya da \
                 uzaklaş.",
                "You are too loud and the sound is breaking up. Lower the \
                 microphone in Windows or move away from it.",
            ),
            Advice::Unheard => t(
                "Sesin duyulmuyor ya da çok kısık. Konuşunca çubuk \
                 oynamıyorsa başka bir mikrofon seç.",
                "You can't be heard, or you are very quiet. If the bar \
                 doesn't move when you talk, choose another microphone.",
            ),
        }
    }
}

#[derive(Default)]
pub struct Ear {
    /// Çubuğun boyu, 0..1; hemen çıkar, yavaş iner.
    pub level: f32,
    /// Bu mikrofondan konuşma geldi.
    pub heard: bool,
    microphone: Option<String>,
    waited: f32,
    burst: f32,
    loud: f32,
}

impl Ear {
    /// `microphone`, ses gerçekten akıyorsa açık mikrofonun adıdır.
    pub fn hear(&mut self, microphone: Option<&str>, peak: f32, seconds: f32) {
        if self.microphone.as_deref() != microphone {
            *self = Ear { microphone: microphone.map(str::to_owned), ..Ear::default() };
        }
        if microphone.is_none() {
            return;
        }
        // -50 dB ve altı boş çubuktur.
        let now = (1.0 + 20.0 * peak.max(1e-6).log10() / 50.0).clamp(0.0, 1.0);
        self.level = now.max(self.level - 1.5 * seconds);
        self.heard |= peak >= SPEECH;
        self.waited += seconds;
        self.burst = (self.burst - 2.0 * seconds).max(0.0);
        self.loud = (self.loud - seconds).max(0.0);
        if peak >= CLIPPED {
            self.burst = (self.burst + 1.0).min(2.0 * BURST);
        }
        if self.burst >= BURST {
            self.loud = HOLD;
        }
    }

    pub fn advice(&self) -> Option<Advice> {
        if self.loud > 0.0 {
            Some(Advice::TooLoud)
        } else if !self.heard && self.waited > PATIENCE {
            Some(Advice::Unheard)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pencere saniyede 30 kez okur.
    fn listen(ear: &mut Ear, peak: f32, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            ear.hear(Some("Mikrofon"), peak, 1.0 / 30.0);
        }
    }

    #[test]
    fn a_quiet_moment_is_no_problem_once_you_were_heard() {
        let mut ear = Ear::default();
        listen(&mut ear, 0.2, 1.0);
        listen(&mut ear, 0.001, 60.0);
        assert_eq!((ear.advice(), ear.level), (None, 0.0));
    }

    #[test]
    fn a_microphone_that_never_hears_you_is_told_and_forgiven() {
        let mut ear = Ear::default();
        listen(&mut ear, 0.004, 10.0);
        assert_eq!(ear.advice(), None);
        listen(&mut ear, 0.004, 4.0);
        assert_eq!(ear.advice(), Some(Advice::Unheard));
        listen(&mut ear, 0.1, 0.1);
        assert_eq!(ear.advice(), None);
    }

    #[test]
    fn a_single_clap_is_not_a_problem_but_shouting_is() {
        let mut ear = Ear::default();
        listen(&mut ear, 1.0, 0.1);
        listen(&mut ear, 0.2, 1.0);
        assert_eq!(ear.advice(), None);
        listen(&mut ear, 1.0, 0.5);
        assert_eq!(ear.advice(), Some(Advice::TooLoud));
        listen(&mut ear, 0.2, 12.0);
        assert_eq!(ear.advice(), None);
    }

    #[test]
    fn a_new_or_closed_microphone_starts_over() {
        let mut ear = Ear::default();
        listen(&mut ear, 1.0, 1.0);
        ear.hear(Some("Başka"), 0.0, 0.03);
        assert!(!ear.heard && ear.advice().is_none() && ear.level == 0.0);
        listen(&mut ear, 1.0, 1.0);
        ear.hear(None, 1.0, 0.03);
        assert!(!ear.heard && ear.advice().is_none() && ear.level == 0.0);
    }
}
