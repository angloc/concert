//! Audio-rate rendering from resolved, control-rate vocal frames.

mod acoustics;
mod curves;
mod edit;
mod gestures;
pub use gestures::{
    EARLY_TURN, GLIDE_WINDOW, LATE_TURN, VOWEL_WINDOW, WORD_ONSET, diphthong, is_diphthong,
    shortfalls,
};
mod output;
pub mod score;
mod source;
mod stem;
#[cfg(all(target_arch = "wasm32", feature = "worker"))]
mod wasm;
mod waveguide;

pub use edit::render as render_edit;
pub use source::Random;
use std::mem::size_of;
pub use stem::{StemEdit, is_stem, render_stem, render_stem_edited};

pub const SAMPLE_RATE: u32 = 44_100;
const FRAME: usize = 96;
const COEFFICIENTS: usize = 58;
const CONSTANTS: usize = 51;
const KERNEL_TAPS: usize = 52;
const KERNEL_PHASES: usize = 257;
const GLOTTIS_ROWS: usize = 286;

pub struct Phrase {
    pub first: i32,
    pub samples: Vec<f64>,
}

#[derive(Clone, Copy)]
struct Frame {
    time: f64,
    period: f64,
    pitch: f64,
    level: f64,
    tension: f64,
    breath: f64,
    lung_pressure: f64,
    mouth_pressure: f64,
    glottis: f64,
    voicing: f64,
    inhale: f64,
    phonation: f64,
    frication_modulation: f64,
    frication_cutoff: f64,
    frication_highpass: f64,
    arc: f64,
}

impl From<[f64; 16]> for Frame {
    fn from(row: [f64; 16]) -> Self {
        let [
            time,
            period,
            pitch,
            level,
            tension,
            breath,
            lung_pressure,
            mouth_pressure,
            glottis,
            voicing,
            inhale,
            phonation,
            frication_modulation,
            frication_cutoff,
            frication_highpass,
            arc,
        ] = row;
        Self {
            time,
            period,
            pitch,
            level,
            tension,
            breath,
            lung_pressure,
            mouth_pressure,
            glottis,
            voicing,
            inhale,
            phonation,
            frication_modulation,
            frication_cutoff,
            frication_highpass,
            arc,
        }
    }
}

struct Settings {
    jitter: f64,
    high_jitter: f64,
    shimmer: f64,
    rd: f64,
    source_gain: f64,
    aspiration_gain: f64,
    breath_noise: f64,
    abduction_noise: f64,
    noise_floor: f64,
    glottal_load: f64,
    effort: f64,
    effort_highpass: f64,
    loudness_reference: f64,
    fry_bias: f64,
    onset: f64,
    end: f64,
    stop: f64,
    register: Option<[f64; 3]>,
    release: bool,
}

pub struct Request {
    frames: Vec<Frame>,
    articulation: Option<acoustics::Articulation>,
    settings: Settings,
    random: Random,
    coefficients: Vec<[f64; COEFFICIENTS]>,
    constants: Vec<[f64; CONSTANTS]>,
    nose: [f64; 47],
    glottis: Vec<[f64; 10]>,
    kernel: Vec<[f64; KERNEL_TAPS]>,
    nuclei: Vec<[f64; 3]>,
}

impl Request {
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        Self::decode_with_plan(bytes, None)
    }

    pub(crate) fn decode_with_plan(
        bytes: &[u8],
        replan: Option<(&[u8], &edit::EditClock)>,
    ) -> Result<Self, &'static str> {
        let mut input = Packet(bytes);
        let [
            version,
            count,
            nuclei_count,
            index,
            has_gaussian,
            has_register,
            release,
        ] = input.u32s()?;
        if !(1..=5).contains(&version)
            || (version <= 2 && count < 2)
            || nuclei_count == 0
            || index > 624
            || [has_gaussian, has_register, release]
                .iter()
                .any(|flag| *flag > 1)
        {
            return Err("invalid voice packet header");
        }
        let state = input.u32s()?;
        let [
            jitter,
            high_jitter,
            shimmer,
            rd,
            source_gain,
            aspiration_gain,
            breath_noise,
            abduction_noise,
            noise_floor,
            glottal_load,
            effort,
            effort_highpass,
            loudness_reference,
            fry_bias,
            onset,
            end,
            stop,
            low,
            high,
            delta,
            gaussian,
        ] = input.f64s()?;
        let mut settings = Settings {
            jitter,
            high_jitter,
            shimmer,
            rd,
            source_gain,
            aspiration_gain,
            breath_noise,
            abduction_noise,
            noise_floor,
            glottal_load,
            effort,
            effort_highpass,
            loudness_reference,
            fry_bias,
            onset,
            end,
            stop,
            register: (has_register != 0).then_some([low, high, delta]),
            release: release != 0,
        };
        let count = count as usize;
        let (mut frames, coefficients, constants) = if version == 1 {
            (
                input.rows(count)?.into_iter().map(Frame::from).collect(),
                input.rows(count)?,
                input.rows(count)?,
            )
        } else {
            (
                Vec::new(),
                Vec::with_capacity(count.min(bytes.len() / 8)),
                Vec::with_capacity(count.min(bytes.len() / 8)),
            )
        };
        let mut random = Random::new(
            state,
            index as usize,
            (has_gaussian != 0).then_some(gaussian),
        )
        .independent_blocks(version == 5);
        let (nose, glottis, kernel, nuclei, articulation) = if version >= 3 {
            let saved_glottis = if version == 3 {
                Some(input.rows(GLOTTIS_ROWS)?)
            } else {
                None
            };
            let prepared = curves::Prepared::decode(
                &mut input,
                &mut settings,
                nuclei_count as usize,
                &mut random,
                version >= 4,
                replan,
            )?;
            let glottis = match saved_glottis {
                Some(table) => table,
                None => input.rows(GLOTTIS_ROWS)?,
            };
            frames = prepared.frames;
            (
                prepared.nose,
                glottis,
                prepared.kernel,
                prepared.nuclei,
                Some(prepared.articulation),
            )
        } else {
            let nose = input.f64s()?;
            let glottis = input.rows(GLOTTIS_ROWS)?;
            let kernel = input.rows(KERNEL_PHASES)?;
            let nuclei = input.rows(nuclei_count as usize)?;
            let articulation = if version == 2 {
                let (decoded, articulation) = acoustics::Articulation::decode(&mut input, count)?;
                frames = decoded;
                Some(articulation)
            } else {
                None
            };
            (nose, glottis, kernel, nuclei, articulation)
        };
        if !input.0.is_empty()
            || frames
                .iter()
                .any(|frame| frame.period <= 0.0 || frame.pitch <= 0.0)
            || frames.windows(2).any(|pair| pair[0].time >= pair[1].time)
        {
            return Err("invalid voice packet controls");
        }
        Ok(Self {
            frames,
            articulation,
            settings,
            random,
            coefficients,
            constants,
            nose,
            glottis,
            kernel,
            nuclei,
        })
    }

    pub fn prepare(&mut self) {
        acoustics::prepare(self);
    }

    pub fn render(&self) -> Phrase {
        let sources = source::excitation(self);
        let pressure = waveguide::propagate(self, sources);
        output::finish(self, &pressure)
    }
}

struct Packet<'a>(&'a [u8]);

impl Packet<'_> {
    fn u32s<const N: usize>(&mut self) -> Result<[u32; N], &'static str> {
        decode(&mut self.0, u32::from_le_bytes)
    }

    fn f64s<const N: usize>(&mut self) -> Result<[f64; N], &'static str> {
        let row = decode(&mut self.0, f64::from_le_bytes)?;
        if row.iter().any(|value| !value.is_finite()) {
            return Err("non-finite voice packet value");
        }
        Ok(row)
    }

    fn tracks<const N: usize>(&mut self, count: usize) -> Result<Vec<[f64; N]>, &'static str> {
        if count > self.0.len() / (N * size_of::<f64>()) {
            return Err("truncated voice tracks");
        }
        let mut rows = vec![[0.0; N]; count];
        for i in 0..N {
            for row in &mut rows {
                [row[i]] = self.f64s()?;
            }
        }
        Ok(rows)
    }

    fn rows<const N: usize>(&mut self, count: usize) -> Result<Vec<[f64; N]>, &'static str> {
        if count > self.0.len() / (N * size_of::<f64>()) {
            return Err("truncated voice packet table");
        }
        (0..count).map(|_| self.f64s()).collect()
    }
}

fn decode<T, const N: usize, const WIDTH: usize>(
    input: &mut &[u8],
    convert: impl Fn([u8; WIDTH]) -> T,
) -> Result<[T; N], &'static str> {
    let (prefix, tail) = input
        .split_at_checked(N * WIDTH)
        .ok_or("truncated voice packet")?;
    *input = tail;
    Ok(std::array::from_fn(|i| {
        convert(prefix[i * WIDTH..(i + 1) * WIDTH].try_into().unwrap())
    }))
}
