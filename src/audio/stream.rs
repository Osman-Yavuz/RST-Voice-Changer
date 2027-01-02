//! `cpal` ile aygıtları açar. Karar vermez; kararlar `live` ve `devices` içindedir.

use super::bridge::{Capture, Monitor, Tap, bridge, recorder, speaker_bridge};
use super::devices::{Device, Problem, list};
use super::live::{Alarm, Backend};
use super::measure::Recording;
use super::shared::{Shared, SpeakerShared};
use crate::dsp::SAMPLE_RATE;
use crate::dsp::speaker::Frame;
use crate::lang::t;
use crate::win::raise_audio_priority;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig,
    SupportedStreamConfig,
};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub struct System;

/// Bırakılınca aygıtlar kapanır, mikrofon serbest kalır.
pub struct Session {
    _microphone: cpal::Stream,
    _output: cpal::Stream,
    listening: Option<cpal::Stream>,
    /// Dinleme ucu kullanılmadığında burada bekler.
    home: Receiver<Monitor>,
    way_home: Sender<Monitor>,
}

/// Dinleme çıkışı nasıl kapanırsa kapansın dinleme ucu geri döner. Aygıt kapanırken
/// bırakılır, ses çağrısının içinde değil.
struct Loan {
    monitor: Option<Monitor>,
    way_home: Sender<Monitor>,
}

impl Drop for Loan {
    fn drop(&mut self) {
        if let Some(monitor) = self.monitor.take() {
            let _ = self.way_home.send(monitor);
        }
    }
}

impl Backend for System {
    type Session = Session;

    fn list(&mut self) -> Result<Vec<Device>, Problem> {
        list()
    }

    fn open(
        &mut self,
        microphone: &Device,
        output: &Device,
        shared: &Arc<Shared>,
        alarm: Alarm,
    ) -> Result<Session, Problem> {
        let mut ends = None;
        let microphone = hear(microphone, alarm.clone(), |rate| {
            let (capture, playback, monitor) = bridge(rate, shared.clone())?;
            ends = Some((playback, monitor));
            Some(capture)
        })?;
        let (mut playback, monitor) = ends.ok_or(Problem::UnsupportedFormat)?;
        let output = speak(output, &alarm, move |out, played_ns| playback.pull(out, 2, played_ns))?;
        microphone.play().map_err(microphone_problem)?;
        output.play().map_err(failed)?;

        let (way_home, home) = channel();
        let _ = way_home.send(monitor);
        Ok(Session { _microphone: microphone, _output: output, listening: None, home, way_home })
    }

    fn monitor(
        &mut self,
        session: &mut Session,
        output: Option<&Device>,
        alarm: Alarm,
    ) -> Result<(), Problem> {
        session.listening = None;
        let Some(output) = output else { return Ok(()) };
        // Eski çıkış henüz kapanmadıysa yönetici az sonra yeniden dener.
        let mut monitor = session.home.try_recv().map_err(|_| {
            Problem::Failed(
                t("dinleme çıkışı henüz kapanmadı", "the listening output is still closing").into(),
            )
        })?;
        monitor.restart();
        let mut loan = Loan { monitor: Some(monitor), way_home: session.way_home.clone() };
        let stream = speak(output, &alarm, move |out, _| {
            if let Some(monitor) = &mut loan.monitor {
                monitor.pull(out, 2);
            }
        })?;
        stream.play().map_err(failed)?;
        session.listening = Some(stream);
        Ok(())
    }
}

fn failed(e: cpal::Error) -> Problem {
    Problem::Failed(e.to_string())
}

/// 48 kHz, iki kanallı bir çıkış açar; aygıt başka hız istiyorsa Windows çevirir.
/// `pull` doldurulacak yeri ve ilk örneğinin duyulacağı anı alır.
fn speak(
    device: &Device,
    alarm: &Alarm,
    mut pull: impl FnMut(&mut [f32], u64) + Send + 'static,
) -> Result<cpal::Stream, Problem> {
    let config =
        StreamConfig { channels: 2, sample_rate: SAMPLE_RATE, buffer_size: BufferSize::Default };
    let alarm = alarm.clone();
    let mut raised = false;
    find(device)
        .ok_or(Problem::OutputMissing)?
        .build_output_stream(
            config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                first_time(&mut raised);
                pull(out, info.timestamp().playback.as_nanos() as u64);
            },
            move |e| report(&alarm, e),
            None,
        )
        .map_err(failed)
}

fn find(device: &Device) -> Option<cpal::Device> {
    cpal::default_host().device_by_id(&device.id.parse().ok()?)
}

/// Gelen sesi alan uç.
trait Take: Send + 'static {
    fn take<T: Copy>(&mut self, data: &[T], channels: usize, captured_ns: u64)
    where
        f32: FromSample<T>;
}

impl Take for Capture {
    fn take<T: Copy>(&mut self, data: &[T], channels: usize, captured_ns: u64)
    where
        f32: FromSample<T>,
    {
        self.push(data.chunks_exact(channels).map(mono), captured_ns);
    }
}

impl Take for Tap {
    fn take<T: Copy>(&mut self, data: &[T], channels: usize, captured_ns: u64)
    where
        f32: FromSample<T>,
    {
        self.push(data.chunks_exact(channels).map(pair), captured_ns);
    }
}

/// Mikrofonu kendi hızında açar. `make` o hıza göre sesin gideceği ucu kurar.
fn hear<E: Take>(
    device: &Device,
    alarm: Alarm,
    make: impl FnOnce(u32) -> Option<E>,
) -> Result<cpal::Stream, Problem> {
    let input = find(device).ok_or(Problem::MicrophoneMissing)?;
    let found = input.default_input_config().map_err(microphone_problem)?;
    take(&input, found, alarm, make)
}

fn take<E: Take>(
    device: &cpal::Device,
    found: SupportedStreamConfig,
    alarm: Alarm,
    make: impl FnOnce(u32) -> Option<E>,
) -> Result<cpal::Stream, Problem> {
    let listen = match found.sample_format() {
        SampleFormat::F32 => listen::<f32, E>,
        SampleFormat::I16 => listen::<i16, E>,
        SampleFormat::I32 => listen::<i32, E>,
        _ => return Err(Problem::UnsupportedFormat),
    };
    let end = make(found.sample_rate()).ok_or(Problem::UnsupportedFormat)?;
    let config = StreamConfig { buffer_size: BufferSize::Default, ..found.config() };
    listen(device, config, end, alarm).map_err(microphone_problem)
}

/// Açık hoparlör yolu. Bırakılınca aygıtlar kapanır.
pub(super) struct Crossing {
    _tap: cpal::Stream,
    _silence: cpal::Stream,
    _output: cpal::Stream,
}

/// `idle` çıkışına verilen sesi alır, işler ve `output` çıkışına çalar.
pub(super) fn cross(
    idle: &Device,
    output: &Device,
    shared: &Arc<SpeakerShared>,
    alarm: Alarm,
) -> Result<Crossing, Problem> {
    let source = find(idle).ok_or(Problem::OutputMissing)?;
    let found = source.default_output_config().map_err(failed)?;
    let mut front = None;
    // `cpal`, bir çıkışı giriş gibi açınca oraya çalınan sesi verir.
    let tap = take(&source, found, alarm.clone(), |rate| {
        let (tap, end) = speaker_bridge(rate, shared.clone())?;
        front = Some(end);
        Some(tap)
    })?;
    let mut front = front.ok_or(Problem::UnsupportedFormat)?;
    // Kimse ses çalmazken Windows hiç paket vermez; duyulmayan bir akış saati yürütür.
    let silence = speak(idle, &alarm, |out, _| out.fill(0.0))?;
    let output = speak(output, &alarm, move |out, played_ns| front.pull(out, 2, played_ns))?;
    silence.play().map_err(failed)?;
    tap.play().map_err(failed)?;
    output.play().map_err(failed)?;
    Ok(Crossing { _tap: tap, _silence: silence, _output: output })
}

/// İki aygıtı aynı anda `time` boyunca belleğe kaydeder.
pub(super) fn record(devices: [&Device; 2], time: Duration) -> Result<[Recording; 2], Problem> {
    let open = |device| {
        let mut end = None;
        let stream = hear(device, Alarm::unheard(), |rate| {
            let (capture, recorded) = recorder(rate, time.as_secs() as usize + 1);
            end = Some((rate, recorded));
            Some(capture)
        })?;
        stream.play().map_err(microphone_problem)?;
        Ok((stream, end.ok_or(Problem::UnsupportedFormat)?))
    };
    let (first, second) = (open(devices[0])?, open(devices[1])?);
    std::thread::sleep(time);
    Ok([first, second].map(|(stream, (rate, (mut samples, mut stamps)))| {
        drop(stream);
        Recording {
            rate: rate as f64,
            samples: std::iter::from_fn(|| samples.pop().ok()).flatten().collect(),
            stamps: std::iter::from_fn(|| stamps.pop().ok()).collect(),
        }
    }))
}

fn listen<T: SizedSample, E: Take>(
    device: &cpal::Device,
    config: StreamConfig,
    mut end: E,
    alarm: Alarm,
) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = config.channels.max(1) as usize;
    let mut raised = false;
    device.build_input_stream(
        config,
        move |data: &[T], info: &cpal::InputCallbackInfo| {
            first_time(&mut raised);
            let captured_ns = info.timestamp().capture.as_nanos() as u64;
            end.take(data, channels, captured_ns);
        },
        move |e| report(&alarm, e),
        None,
    )
}

/// İlk iki kanalın ortalaması: çok kanallı kartlarda boş kanallar sesi kısmasın.
fn mono<T: Copy>(frame: &[T]) -> f32
where
    f32: FromSample<T>,
{
    match *frame {
        [] => 0.0,
        [x] => f32::from_sample_(x),
        [l, r, ..] => 0.5 * (f32::from_sample_(l) + f32::from_sample_(r)),
    }
}

/// Sol ve sağ. Çok kanallı çıkışta konuşmalar orta kanaldadır; o ve arkadakiler de katılır.
fn pair<T: Copy>(frame: &[T]) -> Frame
where
    f32: FromSample<T>,
{
    const SIDE: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let at = |i: usize| frame.get(i).map_or(0.0, |x| f32::from_sample_(*x));
    match frame.len() {
        1 => [at(0); 2],
        // Ön sol, ön sağ, orta, bas, sonra ikişer ikişer arka ve yan.
        6.. => {
            let back = |i: usize| SIDE * (at(i) + at(i + 2));
            [0, 1].map(|i| at(i) + SIDE * at(2) + back(4 + i))
        }
        _ => [at(0), at(1)],
    }
}

/// Öncelik alınamazsa ses yine sürer, yalnızca işlemci doluyken daha kolay kopar.
fn first_time(raised: &mut bool) {
    if !*raised {
        *raised = true;
        raise_audio_priority();
    }
}

/// Akışı bitirmeyen uyarılar dışında her hata oturumu yeniden açtırır.
fn report(alarm: &Alarm, e: cpal::Error) {
    if !harmless(e.kind()) {
        alarm.ring(e.to_string());
    }
}

fn harmless(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged)
}

/// `cpal`, Windows'un "erişim reddedildi" yanıtını (0x80070005) genel bir hata sayar; kodu
/// metinde onluk sayı olarak durur.
fn microphone_problem(e: cpal::Error) -> Problem {
    let text = e.to_string();
    match e.kind() {
        ErrorKind::PermissionDenied => Problem::MicrophoneBlocked(text),
        _ if text.contains("-2147024891") => Problem::MicrophoneBlocked(text),
        ErrorKind::UnsupportedConfig => Problem::UnsupportedFormat,
        _ => Problem::Failed(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blocked_microphone_is_recognised() {
        let problem = |kind, text: &str| {
            microphone_problem(cpal::Error::with_message(kind, text.to_string()))
        };
        // `cpal`'ın metni kurduğu yol: Windows'un kodu onluk sayıyla yazılır.
        let denied = &std::io::Error::from_raw_os_error(0x8007_0005_u32 as i32).to_string();
        let blocked = Problem::MicrophoneBlocked(denied.clone());
        assert_eq!(problem(ErrorKind::BackendError, denied), blocked);
        assert_eq!(problem(ErrorKind::PermissionDenied, denied), blocked);
        let busy = Problem::Failed("meşgul".into());
        assert_eq!(problem(ErrorKind::DeviceBusy, "meşgul"), busy);
        assert_eq!(problem(ErrorKind::UnsupportedConfig, ""), Problem::UnsupportedFormat);
    }

    #[test]
    fn warnings_do_not_stop_the_sound() {
        for kind in [ErrorKind::Xrun, ErrorKind::RealtimeDenied, ErrorKind::DeviceChanged] {
            assert!(harmless(kind));
        }
        for kind in [ErrorKind::DeviceNotAvailable, ErrorKind::StreamInvalidated] {
            assert!(!harmless(kind));
        }
    }

    #[test]
    fn empty_channels_do_not_dim_the_voice() {
        assert_eq!(mono(&[0.5f32]), 0.5);
        assert_eq!(mono(&[0.5f32, 0.5, 0.0, 0.0, 0.0, 0.0]), 0.5);
        assert_eq!(mono(&[i16::MIN, 0]), -0.5);
    }
}
