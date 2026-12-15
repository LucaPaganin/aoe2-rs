//! Sound effects, synthesised in code at startup (no audio files). Everything
//! is mono 16-bit PCM wrapped in a WAV header and handed to macroquad.

use std::collections::HashMap;
use std::f32::consts::TAU;

use macroquad::audio::{load_sound_from_bytes, play_sound, stop_sound, PlaySoundParams, Sound};
use realms_sim::math::Vec2 as WPos;

const RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Click,
    Hit,
    Shoot,
    Chop,
    Mine,
    Hammer,
    Death,
    Crash,
    Trained,
    Built,
    Fanfare,
    Horn,
    Victory,
    Defeat,
}

impl Sfx {
    const ALL: [Sfx; 14] = [
        Sfx::Click,
        Sfx::Hit,
        Sfx::Shoot,
        Sfx::Chop,
        Sfx::Mine,
        Sfx::Hammer,
        Sfx::Death,
        Sfx::Crash,
        Sfx::Trained,
        Sfx::Built,
        Sfx::Fanfare,
        Sfx::Horn,
        Sfx::Victory,
        Sfx::Defeat,
    ];

    /// (base volume, minimum seconds between two plays)
    fn mix(self) -> (f32, f64) {
        match self {
            Sfx::Click => (0.5, 0.05),
            Sfx::Hit => (0.45, 0.07),
            Sfx::Shoot => (0.35, 0.08),
            Sfx::Chop => (0.3, 0.12),
            Sfx::Mine => (0.25, 0.15),
            Sfx::Hammer => (0.3, 0.15),
            Sfx::Death => (0.5, 0.1),
            Sfx::Crash => (0.8, 0.3),
            Sfx::Trained => (0.5, 0.2),
            Sfx::Built => (0.5, 0.2),
            Sfx::Fanfare => (0.7, 1.0),
            Sfx::Horn => (0.7, 8.0),
            Sfx::Victory | Sfx::Defeat => (0.8, 5.0),
        }
    }
}

/// Deterministic white noise, so sounds are identical on every run.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

/// Exponentially decaying sine sweeping from `f0` to `f1` Hz.
fn sweep(f0: f32, f1: f32, secs: f32, decay: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let mut phase = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            phase += TAU * (f0 + (f1 - f0) * t) / RATE as f32;
            phase.sin() * (-decay * t).exp()
        })
        .collect()
}

/// Decaying noise through a one-pole low-pass (`smooth` near 1 = darker).
fn noise_burst(secs: f32, decay: f32, smooth: f32, seed: u32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let mut rng = Noise(seed);
    let mut y = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            y = smooth * y + (1.0 - smooth) * rng.next();
            y * (-decay * t).exp() * (1.0 + 3.0 * smooth)
        })
        .collect()
}

fn mix_into(a: &mut Vec<f32>, b: &[f32], offset: usize, gain: f32) {
    if a.len() < offset + b.len() {
        a.resize(offset + b.len(), 0.0);
    }
    for (i, s) in b.iter().enumerate() {
        a[offset + i] += s * gain;
    }
}

/// A sequence of notes (frequency, seconds) with a soft attack and release.
fn melody(notes: &[(f32, f32)], decay: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut at = 0;
    for &(f, secs) in notes {
        let mut tone = sweep(f, f, secs * 1.6, decay);
        // A little 2nd harmonic for a brighter, bell-like tone.
        let overtone = sweep(f * 2.0, f * 2.0, secs * 1.6, decay * 1.5);
        mix_into(&mut tone, &overtone, 0, 0.35);
        mix_into(&mut out, &tone, at, 0.6);
        at += (secs * RATE as f32) as usize;
    }
    out
}

fn synth(sfx: Sfx) -> Vec<f32> {
    match sfx {
        Sfx::Click => sweep(1800.0, 1400.0, 0.03, 6.0),
        Sfx::Hit => {
            let mut s = noise_burst(0.09, 6.0, 0.55, 1);
            mix_into(&mut s, &sweep(180.0, 90.0, 0.09, 5.0), 0, 0.9);
            s
        }
        Sfx::Shoot => {
            let mut s = noise_burst(0.14, 4.0, 0.2, 2);
            mix_into(&mut s, &sweep(900.0, 250.0, 0.14, 4.0), 0, 0.3);
            s
        }
        Sfx::Chop => {
            let mut s = noise_burst(0.05, 8.0, 0.4, 3);
            mix_into(&mut s, &sweep(240.0, 140.0, 0.07, 7.0), 0, 0.9);
            s
        }
        Sfx::Mine => {
            let mut s = sweep(2300.0, 2300.0, 0.16, 7.0);
            mix_into(&mut s, &sweep(3400.0, 3400.0, 0.12, 9.0), 0, 0.5);
            s
        }
        Sfx::Hammer => {
            let mut s = sweep(650.0, 420.0, 0.06, 6.0);
            mix_into(&mut s, &noise_burst(0.03, 8.0, 0.3, 4), 0, 0.6);
            s
        }
        Sfx::Death => {
            let mut s = sweep(260.0, 70.0, 0.3, 3.5);
            mix_into(&mut s, &noise_burst(0.12, 5.0, 0.7, 5), 0, 0.6);
            s
        }
        Sfx::Crash => {
            let mut s = noise_burst(0.7, 3.0, 0.8, 6);
            mix_into(&mut s, &sweep(70.0, 40.0, 0.6, 3.0), 0, 1.2);
            s
        }
        Sfx::Trained => melody(&[(880.0, 0.09), (1175.0, 0.12)], 5.0),
        Sfx::Built => melody(&[(523.0, 0.09), (659.0, 0.09), (784.0, 0.14)], 4.5),
        Sfx::Fanfare => melody(
            &[(523.0, 0.14), (659.0, 0.14), (784.0, 0.14), (1047.0, 0.4)],
            3.0,
        ),
        Sfx::Horn => {
            let mut s = sweep(196.0, 196.0, 0.6, 1.2);
            mix_into(&mut s, &sweep(199.0, 199.0, 0.6, 1.2), 0, 1.0);
            mix_into(&mut s, &sweep(392.0, 392.0, 0.6, 1.8), 0, 0.4);
            s
        }
        Sfx::Victory => melody(
            &[
                (392.0, 0.18),
                (523.0, 0.18),
                (659.0, 0.18),
                (784.0, 0.18),
                (1047.0, 0.6),
            ],
            2.5,
        ),
        Sfx::Defeat => melody(
            &[(392.0, 0.3), (370.0, 0.3), (330.0, 0.3), (262.0, 0.7)],
            2.0,
        ),
    }
}

fn midi_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

/// A calm, slowly moving loop in A minor: pad chords, a plucked arpeggio and
/// a soft bass. Tails that run past the end wrap round to the start, so the
/// loop has no seam.
fn music() -> Vec<f32> {
    // (root, minor?) per chord, four seconds each.
    const PROGRESSION: [(f32, bool); 8] = [
        (57.0, true),
        (53.0, false),
        (60.0, false),
        (55.0, false),
        (57.0, true),
        (53.0, false),
        (55.0, false),
        (52.0, false),
    ];
    let chord_secs = 4.0;
    let total = (PROGRESSION.len() as f32 * chord_secs * RATE as f32) as usize;
    let mut out = vec![0.0f32; total];
    for (i, &(root, minor)) in PROGRESSION.iter().enumerate() {
        let start = (i as f32 * chord_secs * RATE as f32) as usize;
        let third = if minor { 3.0 } else { 4.0 };
        let tones = [root + 12.0, root + 12.0 + third, root + 12.0 + 7.0];
        // Pad: slow attack and release, slightly detuned pairs.
        for &n in &tones {
            for detune in [-0.12f32, 0.12] {
                let f = midi_hz(n) * 2f32.powf(detune / 12.0);
                let len = (chord_secs * 1.5 * RATE as f32) as usize;
                let mut phase = 0.0;
                let note: Vec<f32> = (0..len)
                    .map(|k| {
                        let t = k as f32 / len as f32;
                        phase += TAU * f / RATE as f32;
                        let env = (t * 9.0).min(1.0) * (1.0 - t).powf(1.6);
                        (phase.sin() + 0.25 * (2.0 * phase).sin()) * env
                    })
                    .collect();
                mix_into(&mut out, &note, start, 0.07);
            }
        }
        // Bass.
        let bass = sweep(
            midi_hz(root - 12.0),
            midi_hz(root - 12.0),
            chord_secs * 1.2,
            1.3,
        );
        mix_into(&mut out, &bass, start, 0.16);
        // Arpeggio: eight plucks per chord.
        let pattern = [0usize, 1, 2, 1, 2, 1, 0, 1];
        for (k, &p) in pattern.iter().enumerate() {
            let at = start + (k as f32 * 0.5 * RATE as f32) as usize;
            let pluck = sweep(midi_hz(tones[p] + 12.0), midi_hz(tones[p] + 12.0), 1.1, 5.5);
            mix_into(&mut out, &pluck, at, 0.06);
        }
    }
    // Wrap the overflowing tail onto the start.
    if out.len() > total {
        let tail: Vec<f32> = out.split_off(total);
        for (i, v) in tail.iter().enumerate() {
            out[i % total] += v;
        }
    }
    out
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|s| ((s / peak * 0.9 * i16::MAX as f32) as i16).to_le_bytes())
        .collect();
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

pub struct Sounds {
    sounds: HashMap<Sfx, Sound>,
    music: Option<Sound>,
    music_on: bool,
    last_played: HashMap<Sfx, f64>,
    pub volume: f32,
}

impl Sounds {
    /// Builds every effect. Returns `None` if the audio backend is unavailable.
    pub async fn load() -> Option<Self> {
        let mut sounds = HashMap::new();
        for sfx in Sfx::ALL {
            let bytes = wav(&synth(sfx));
            sounds.insert(sfx, load_sound_from_bytes(&bytes).await.ok()?);
        }
        let music = load_sound_from_bytes(&wav(&music())).await.ok();
        let mut me = Self {
            sounds,
            music,
            music_on: false,
            last_played: HashMap::new(),
            volume: 1.0,
        };
        me.toggle_music();
        Some(me)
    }

    /// Starts or stops the background music.
    pub fn toggle_music(&mut self) {
        let Some(m) = &self.music else { return };
        self.music_on = !self.music_on;
        if self.music_on {
            play_sound(
                m,
                PlaySoundParams {
                    looped: true,
                    volume: 0.55 * self.volume,
                },
            );
        } else {
            stop_sound(m);
        }
    }

    /// Plays `sfx`; positional sounds fade with distance from `listener`.
    pub fn play(&mut self, sfx: Sfx, at: Option<WPos>, listener: WPos, now: f64) {
        let (base, min_gap) = sfx.mix();
        if self
            .last_played
            .get(&sfx)
            .is_some_and(|t| now - t < min_gap)
        {
            return;
        }
        let falloff = at.map_or(1.0, |p| {
            (1.0 - p.distance(listener) / 28.0)
                .clamp(0.0, 1.0)
                .powf(1.5)
        });
        let volume = base * falloff * self.volume;
        if volume < 0.03 {
            return;
        }
        self.last_played.insert(sfx, now);
        if let Some(s) = self.sounds.get(&sfx) {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_is_audible_finite_and_short() {
        for sfx in Sfx::ALL {
            let s = synth(sfx);
            assert!(s.len() > 200, "{sfx:?} too short");
            assert!(s.len() < RATE as usize * 3, "{sfx:?} too long");
            assert!(s.iter().all(|v| v.is_finite()), "{sfx:?} has NaN");
            assert!(s.iter().any(|v| v.abs() > 0.05), "{sfx:?} is silent");
        }
    }

    #[test]
    fn music_loops_and_stays_quiet_and_finite() {
        let m = music();
        assert_eq!(m.len(), (8.0 * 4.0 * RATE as f32) as usize);
        assert!(m.iter().all(|v| v.is_finite()));
        let peak = m.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!(peak > 0.05 && peak < 2.0, "peak {peak}");
    }

    #[test]
    fn wav_has_a_valid_header() {
        let bytes = wav(&synth(Sfx::Click));
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        let data_len = u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize;
        assert_eq!(bytes.len(), 44 + data_len);
        let riff = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(riff, bytes.len() - 8);
    }
}
