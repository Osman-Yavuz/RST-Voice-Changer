//! Bir kaydı bütün hazır seslerle işler, sonuçlar kulakla karşılaştırılır:
//!   cargo run --release --example dinle -- kayit.wav

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use rst_voice_changer::dsp::engine::{Engine, Params};
use rst_voice_changer::dsp::{BLOCK, SAMPLE_RATE};
use rst_voice_changer::presets::PRESETS;
use std::error::Error;
use std::time::{Duration, Instant};

const OUT: &str = "dinle-cikti";

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("Kullanım: dinle <kayit.wav>")?;
    let mut voice = read(&path)?;
    // Motorun gecikmesi kaydın sonunu kesmesin; yankının sönmesine de yer kalsın.
    voice.resize((voice.len() + SAMPLE_RATE as usize).next_multiple_of(BLOCK), 0.0);
    std::fs::create_dir_all(OUT)?;
    if std::fs::canonicalize(&path)?.starts_with(std::fs::canonicalize(OUT)?) {
        return Err(format!("Kayıt {OUT} klasöründe olmasın, üstüne yazılır").into());
    }

    for preset in &PRESETS {
        let mut out = vec![];
        // Windows işi arada böler. Her bloğun üç denemedeki en iyisi motorun kendi süresidir.
        let mut times = vec![Duration::MAX; voice.len() / BLOCK];
        for _ in 0..3 {
            let mut engine = Engine::new();
            engine.set(Params::from_preset(preset, true));
            out = voice.clone();
            for (block, time) in out.as_chunks_mut::<BLOCK>().0.iter_mut().zip(&mut times) {
                let start = Instant::now();
                engine.process(block);
                *time = start.elapsed().min(*time);
            }
        }
        write(&format!("{OUT}/{}.wav", preset.id), &out)?;
        let average = times.iter().sum::<Duration>() / times.len() as u32;
        let worst = times.iter().max().unwrap();
        println!("{:12} blok başına {average:>8.1?}, en çok {worst:>8.1?}", preset.name());
    }
    println!("Süreler üç denemenin en iyisidir, sınır 10 ms. Dosyalar: {OUT}");
    Ok(())
}

/// 48 kHz kaydı tek kanala indirir.
fn read(path: &str) -> Result<Vec<f32>, Box<dyn Error>> {
    let mut wav = WavReader::open(path)?;
    let spec = wav.spec();
    if spec.sample_rate != SAMPLE_RATE {
        return Err(format!("Kayıt 48 kHz olmalı, bu {} Hz", spec.sample_rate).into());
    }
    let samples: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 16) => {
            wav.samples::<i16>().map(|s| s.map(|v| v as f32 / 32768.0)).collect::<Result<_, _>>()?
        }
        (SampleFormat::Float, 32) => wav.samples::<f32>().collect::<Result<_, _>>()?,
        _ => return Err("Kayıt 16 bit ya da 32 bit float olmalı".into()),
    };
    let channels = spec.channels as usize;
    Ok(samples.chunks_exact(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect())
}

fn write(path: &str, samples: &[f32]) -> Result<(), hound::Error> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut wav = WavWriter::create(path, spec)?;
    for s in samples {
        wav.write_sample((s * 32767.0) as i16)?;
    }
    wav.finalize()
}
