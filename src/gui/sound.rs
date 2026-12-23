//! Звуки синтезируются при запуске — никаких аудиофайлов.

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

const RATE: u32 = 44_100;

#[derive(Clone, Copy)]
pub enum Sfx {
    Slide,
    /// Слияние: чем крупнее плитка, тем выше нота.
    Merge(u32),
    Click,
    Win,
    Lose,
}

pub struct Sounds {
    slide: Option<Sound>,
    merges: Vec<Option<Sound>>,
    click: Option<Sound>,
    win: Option<Sound>,
    lose: Option<Sound>,
}

/// Нота: (начальная частота, конечная, начало, длительность, громкость).
type Note = (f32, f32, f32, f32, f32);

fn wav(notes: &[Note]) -> Vec<u8> {
    let length = notes.iter().map(|n| n.2 + n.3).fold(0.0, f32::max);
    let mut samples = vec![0.0f32; (length * RATE as f32) as usize];

    for &(from, to, start, duration, volume) in notes {
        let first = (start * RATE as f32) as usize;
        let count = (duration * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for (i, sample) in samples.iter_mut().skip(first).take(count).enumerate() {
            let k = i as f32 / count as f32;
            phase += (from + (to - from) * k) / RATE as f32 * std::f32::consts::TAU;
            // Быстрая атака и плавное затухание, чтобы не щёлкало.
            let envelope = (i as f32 / 200.0).min(1.0) * (1.0 - k).powi(2);
            *sample += (phase.sin() + 0.25 * (phase * 2.0).sin()) * envelope * volume;
        }
    }

    let data_len = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend(b"RIFF");
    out.extend((36 + data_len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(1u16.to_le_bytes()); // моно
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data_len.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

async fn load(notes: &[Note]) -> Option<Sound> {
    load_sound_from_bytes(&wav(notes)).await.ok()
}

impl Sounds {
    pub async fn load() -> Self {
        // Пентатоника: любые ноты подряд звучат согласно.
        const SCALE: [f32; 12] = [
            262.0, 294.0, 330.0, 392.0, 440.0, 523.0, 587.0, 659.0, 784.0, 880.0, 1047.0, 1175.0,
        ];
        let mut merges = Vec::new();
        for f in SCALE {
            merges.push(load(&[(f, f, 0.0, 0.18, 0.35), (f * 1.5, f * 1.5, 0.03, 0.15, 0.15)]).await);
        }
        let arpeggio = [523.0, 659.0, 784.0, 1047.0]
            .iter()
            .enumerate()
            .map(|(i, &f)| (f, f, i as f32 * 0.11, 0.35, 0.3))
            .collect::<Vec<_>>();

        Sounds {
            slide: load(&[(190.0, 120.0, 0.0, 0.07, 0.25)]).await,
            merges,
            click: load(&[(700.0, 500.0, 0.0, 0.05, 0.25)]).await,
            win: load(&arpeggio).await,
            lose: load(&[(330.0, 300.0, 0.0, 0.3, 0.3), (220.0, 150.0, 0.22, 0.55, 0.3)]).await,
        }
    }

    pub fn play(&self, sfx: Sfx) {
        let sound = match sfx {
            Sfx::Slide => &self.slide,
            Sfx::Merge(value) => {
                let level = value.max(4).trailing_zeros() as usize - 2;
                &self.merges[level.min(self.merges.len() - 1)]
            }
            Sfx::Click => &self.click,
            Sfx::Win => &self.win,
            Sfx::Lose => &self.lose,
        };
        if let Some(sound) = sound {
            play_sound(sound, PlaySoundParams { looped: false, volume: 0.6 });
        }
    }
}
