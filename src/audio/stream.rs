//! `cpal` ile aygıtları açar. Karar vermez; kararlar `live` ve `devices` içindedir.

use super::bridge::{Capture, bridge};
use super::devices::{Device, Problem, list};
use super::live::{Alarm, Backend};
use super::shared::Shared;
use crate::dsp::SAMPLE_RATE;
use crate::win::raise_audio_priority;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};
use std::sync::Arc;

pub struct System;

/// Bırakılınca aygıtlar kapanır, mikrofon serbest kalır.
pub struct Session {
    _microphone: cpal::Stream,
    _output: cpal::Stream,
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
        let input = find(microphone).ok_or(Problem::MicrophoneMissing)?;
        let found = input.default_input_config().map_err(microphone_problem)?;
        let (capture, mut playback) =
            bridge(found.sample_rate(), shared.clone()).ok_or(Problem::UnsupportedFormat)?;
        let format = found.sample_format();
        let config = StreamConfig { buffer_size: BufferSize::Default, ..found.config() };
        let listen = match format {
            SampleFormat::F32 => listen::<f32>,
            SampleFormat::I16 => listen::<i16>,
            SampleFormat::I32 => listen::<i32>,
            _ => return Err(Problem::UnsupportedFormat),
        };
        let microphone =
            listen(&input, config, capture, alarm.clone()).map_err(microphone_problem)?;

        let failed = |e: cpal::Error| Problem::Failed(e.to_string());
        let config = StreamConfig {
            channels: 2,
            sample_rate: SAMPLE_RATE,
            buffer_size: BufferSize::Default,
        };
        let mut raised = false;
        let output = find(output)
            .ok_or(Problem::OutputMissing)?
            .build_output_stream(
                config,
                move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    first_time(&mut raised);
                    playback.pull(out, 2, info.timestamp().playback.as_nanos() as u64);
                },
                move |e| report(&alarm, e),
                None,
            )
            .map_err(failed)?;

        microphone.play().map_err(microphone_problem)?;
        output.play().map_err(failed)?;
        Ok(Session { _microphone: microphone, _output: output })
    }
}

fn find(device: &Device) -> Option<cpal::Device> {
    cpal::default_host().device_by_id(&device.id.parse().ok()?)
}

fn listen<T: SizedSample>(
    device: &cpal::Device,
    config: StreamConfig,
    mut capture: Capture,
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
            capture.push(data.chunks_exact(channels).map(mono), captured_ns);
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

/// `cpal`, Windows'un "erişim reddedildi" yanıtını genel bir hata sayar; kodu metinde durur.
fn microphone_problem(e: cpal::Error) -> Problem {
    let text = e.to_string();
    match e.kind() {
        ErrorKind::PermissionDenied => Problem::MicrophoneBlocked(text),
        _ if text.to_uppercase().contains("0X80070005") => Problem::MicrophoneBlocked(text),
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
        let denied = "Erişim engellendi. (0x80070005)";
        let blocked = Problem::MicrophoneBlocked(denied.into());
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
