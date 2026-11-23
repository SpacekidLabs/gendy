//! Render the exact plugin engine to a stereo 16-bit WAV, without an audio device.
use gendy_dsp::{AcousticSettings, Distribution, Engine, Settings};
use std::{
    fs::File,
    io::{BufWriter, Write},
    time::Instant,
};
fn main() -> std::io::Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "artifacts/gendy-demo.wav".into());
    let sr = 48000u32;
    let frames = sr * 24;
    let bytes = frames * 4;
    let mut file = BufWriter::new(File::create(&path)?);
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&sr.to_le_bytes())?;
    file.write_all(&(sr * 4).to_le_bytes())?;
    file.write_all(&4u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&bytes.to_le_bytes())?;
    let mut engine = Engine::new(sr as f32);
    let mut s = Settings::default();
    if std::env::args().any(|arg| arg == "--acoustic") {
        s.acoustic = AcousticSettings {
            enabled: true,
            envelope: true,
            decay: 0.5,
            sustain: 0.18,
            strike: 0.3,
            body: 0.45,
            damping: 0.25,
            key_tone: 0.3,
            key_decay: 0.2,
            velocity_tone: 0.35,
            velocity_strike: 0.2,
            velocity_mutation: 0.2,
            noise: 0.12,
            drift_pitch: 3.,
            drift_tone: 0.12,
            drift_curve: 0.1,
            key_timbre: 0.15,
            articulation: 0.15,
            color: 0.3,
            drive: 0.2,
            ..AcousticSettings::default()
        };
    }
    let start = Instant::now();
    let mut peak = 0f32;
    let mut energy = 0f64;
    for i in 0..frames {
        if i == 0 {
            for n in [48, 55, 62, 67] {
                engine.note_on(0, n, 0.8);
            }
        }
        if i == sr * 5 {
            for n in [48, 55, 62, 67] {
                engine.note_off(0, n);
            }
        }
        if i == sr * 7 {
            s.amplitude = 0.14;
            s.time = 0.12;
            s.rate = 0.22;
            s.curve = 0.85;
            s.points = 16;
            s.tone = 10500.;
            s.space = 0.48;
            s.distribution = Distribution::Gaussian;
            s.release = 1.8;
        }
        if (sr * 7..sr * 13).contains(&i) && (i - sr * 7).is_multiple_of(sr / 2) {
            let n = [60, 67, 72, 74, 79, 74, 72, 67, 62, 69, 74, 81]
                [((i - sr * 7) / (sr / 2)) as usize];
            engine.cc(0, 123, 0.);
            engine.note_on(0, n, 0.85);
        }
        if i == sr * 13 {
            engine.cc(0, 123, 0.);
        }
        if i == sr * 16 {
            s.amplitude = 0.88;
            s.time = 0.76;
            s.rate = 0.82;
            s.points = 7;
            s.curve = 0.08;
            s.tone = 4200.;
            s.space = 0.18;
            s.release = 0.35;
            s.distribution = Distribution::Cauchy;
            engine.note_on(0, 36, 0.9);
        }
        if i == sr * 21 {
            engine.note_off(0, 36);
        }
        let fade = ((frames - i) as f32 / sr as f32).min(1.);
        for x in engine.sample(&s) {
            let x = x * fade;
            peak = peak.max(x.abs());
            energy += (x * x) as f64;
            file.write_all(&((x.clamp(-1., 1.) * 32767.) as i16).to_le_bytes())?;
        }
    }
    file.flush()?;
    println!(
        "{path}: 24s stereo / 48 kHz; peak {:.2} dBFS; RMS {:.2} dBFS; rendered in {:.2}s",
        20. * peak.log10(),
        10. * (energy / (frames as f64 * 2.)).log10(),
        start.elapsed().as_secs_f32()
    );
    Ok(())
}
