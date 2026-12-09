mod request;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use request::Request;

const SAMPLE_RATE: f64 = 44_100.0;

pub type Stereo = [Vec<f64>; 2];

pub struct Early {
    pub source: [f64; 3],
    pub listener: [f64; 3],
    pub absorb: f64,
    pub order: i32,
    pub max_delay: f64,
    pub pre_delay: f64,
}

pub struct Late {
    pub t60: f64,
    pub t60_high: f64,
    pub cutoff: f64,
    pub pre_delay: f64,
    pub tail: f64,
    pub low_cut: f64,
    pub size: f64,
}

use std::f64::consts::TAU;

const DIMENSIONS: [f64; 3] = [8.2, 13.5, 6.8];

fn filter(samples: &mut [f64], cutoff: f64, high_pass: bool) {
    let angle = TAU * cutoff / SAMPLE_RATE;
    let cos = angle.cos();
    let alpha = angle.sin() / (2.0 * 0.6);
    let a0 = 1.0 + alpha;
    let edge = if high_pass { 1.0 + cos } else { 1.0 - cos };
    let b0 = (edge / 2.0) / a0;
    let b1 = (if high_pass { -edge } else { edge }) / a0;
    let a1 = (-2.0 * cos) / a0;
    let a2 = (1.0 - alpha) / a0;
    let (mut z1, mut z2) = (0.0, 0.0);
    for sample in samples {
        let y = b0 * *sample + z1;
        z1 = b1 * *sample - a1 * y + z2;
        z2 = b0 * *sample - a2 * y;
        *sample = y;
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let delta = std::array::from_fn::<_, 3, _>(|i| a[i] - b[i]);
    delta.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// Render the wall reflections of one mono source, excluding the direct path.
pub fn early(input: &[f64], settings: &Early) -> Stereo {
    let Early {
        source,
        listener,
        absorb,
        order,
        max_delay,
        pre_delay,
    } = *settings;
    let direct = distance(source, listener);
    let mut taps = Vec::new();
    for x in -order..=order {
        for y in -order..=order {
            for z in -order..=order {
                let bounce = x.abs() + y.abs() + z.abs();
                if bounce == 0 || bounce > order {
                    continue;
                }
                let offset = [x, y, z];
                let image = std::array::from_fn(|i| {
                    let wall = DIMENSIONS[i];
                    let side = if offset[i] % 2 == 0 {
                        source[i]
                    } else {
                        wall - source[i]
                    };
                    f64::from(offset[i]) * wall + side
                });
                let path = distance(image, listener);
                let delay = (path - direct) / 343.0;
                if delay <= max_delay {
                    let azimuth = (image[0] - listener[0]).atan2(image[1] - listener[1]);
                    let gain = direct / path * (1.0 - absorb).powi(bounce);
                    taps.push((delay, gain, azimuth, bounce));
                }
            }
        }
    }
    taps.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    let filtered: Vec<_> = (1..=order)
        .map(|bounce| {
            let mut samples = input.to_vec();
            filter(
                &mut samples,
                5200.0 / (1.0 + 0.55 * f64::from(bounce - 1)),
                false,
            );
            filter(&mut samples, 140.0, true);
            samples
        })
        .collect();

    let mut output = [vec![0.0; input.len()], vec![0.0; input.len()]];
    for (delay, gain, azimuth, bounce) in taps {
        let sin = azimuth.sin();
        let shift = 0.00026 * sin;
        let polarity = if (delay * 7919.0) as i64 % 2 != 0 {
            1.0
        } else {
            -1.0
        };
        let reflected = &filtered[(bounce - 1) as usize];
        for (channel, side) in output.iter_mut().zip([1.0, -1.0]) {
            let frames = (((delay + side * shift).max(0.0) + pre_delay) * SAMPLE_RATE) as usize;
            let gain = gain * (1.0 - 0.45 * (sin * side).max(0.0)) * polarity;
            for (sample, reflection) in channel.iter_mut().skip(frames).zip(reflected) {
                *sample += reflection * gain;
            }
        }
    }
    output
}

const DELAYS: [usize; 12] = [
    1423, 1567, 1721, 1901, 2069, 2237, 2423, 2617, 2833, 3041, 3271, 3511,
];
const CHANNEL_SIGN: [f64; 12] = [1., -1., 1., 1., -1., 1., -1., -1., 1., -1., 1., 1.];

fn diffuse(
    input: &[f64],
    frames: usize,
    pre_delay: usize,
    low_cut: f64,
    delays: [usize; 4],
) -> Vec<f64> {
    let mut filtered = input.to_vec();
    filter(&mut filtered, low_cut, true);
    filter(&mut filtered, 6200.0, false);
    // Diffusion is causal, so samples past the predelayed output need not be evaluated.
    filtered.resize(frames - pre_delay, 0.0);
    for delay in delays {
        let mut buffer = vec![0.0; delay];
        for (index, sample) in filtered.iter_mut().enumerate() {
            let slot = &mut buffer[index % delay];
            let y = *slot - 0.62 * *sample;
            *slot = *sample + 0.62 * y;
            *sample = y;
        }
    }
    filtered
}

struct DelayLine {
    buffer: Vec<f64>,
    cursor: usize,
    state: f64,
    input_gain: f64,
    pole: f64,
}

impl DelayLine {
    fn new(delay: usize, settings: &Late) -> Self {
        let low_gain = 10.0_f64.powf(-3.0 * delay as f64 / SAMPLE_RATE / settings.t60);
        let high_gain = 10.0_f64.powf(-3.0 * delay as f64 / SAMPLE_RATE / settings.t60_high);
        let cosine = (TAU * settings.cutoff / SAMPLE_RATE).cos();
        let (mut lo, mut hi) = (0.0, 0.98);
        for _ in 0..40 {
            let pole = (lo + hi) / 2.0;
            let denominator = (1.0_f64 - 2.0 * pole * cosine + pole * pole).sqrt();
            if (1.0 - pole) / denominator > high_gain / low_gain {
                lo = pole;
            } else {
                hi = pole;
            }
        }
        let pole = (lo + hi) / 2.0;
        // The reference emits the feedback coefficients as nine-place decimals.
        let coefficient = |value: f64| format!("{value:.9}").parse::<f64>().unwrap();
        Self {
            buffer: vec![0.0; delay],
            cursor: 0,
            state: 0.0,
            input_gain: coefficient((1.0 - pole) * low_gain),
            pole: coefficient(pole),
        }
    }

    fn read(&mut self) -> f64 {
        self.state = self.input_gain * self.buffer[self.cursor] + self.pole * self.state;
        self.state
    }

    fn write(&mut self, value: f64) {
        self.buffer[self.cursor] = value;
        self.cursor += 1;
        if self.cursor == self.buffer.len() {
            self.cursor = 0;
        }
    }
}

/// Render the predelayed stereo reverb using a twelve-line feedback network.
pub fn late(left: &[f64], right: &[f64], settings: &Late) -> Stereo {
    let frames = left.len() + (settings.tail * SAMPLE_RATE) as usize;
    let pre_delay = (settings.pre_delay * SAMPLE_RATE) as usize;
    let a = diffuse(
        left,
        frames,
        pre_delay,
        settings.low_cut,
        [211, 337, 523, 733],
    );
    let b = diffuse(
        right,
        frames,
        pre_delay,
        settings.low_cut,
        [229, 353, 499, 761],
    );

    let mut lines =
        DELAYS.map(|delay| DelayLine::new((delay as f64 * settings.size) as usize | 1, settings));
    let mut output = [Vec::with_capacity(frames), Vec::with_capacity(frames)];
    let mut state = [0.0; DELAYS.len()];
    for frame in 0..frames {
        let inputs = if frame >= pre_delay {
            [a[frame - pre_delay], b[frame - pre_delay]]
        } else {
            [0.0, 0.0]
        };
        for (sample, line) in state.iter_mut().zip(&mut lines) {
            *sample = line.read();
        }
        let feedback = state.iter().sum::<f64>() * 0.166_666_667;
        for (index, line) in lines.iter_mut().enumerate() {
            let injection = 0.35 * inputs[index % 2];
            let base = state[index] - feedback;
            line.write(if (index / 2) % 2 == 0 {
                base + injection
            } else {
                base - injection
            });
        }
        for (side, channel) in output.iter_mut().enumerate() {
            let mut value = 0.0;
            for index in (side..state.len()).step_by(2) {
                value += CHANNEL_SIGN[index] * state[index];
            }
            let (stride, offset) = if side == 0 { (5, 1) } else { (7, 3) };
            for index in ((1 - side)..state.len()).step_by(2) {
                value +=
                    CHANNEL_SIGN[(index * stride + offset) % state.len()] * 0.35 * state[index];
            }
            channel.push(value);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_reflections_have_a_delayed_onset() {
        let settings = Early {
            source: [4.0, 6.0, 1.6],
            listener: [4.0, 4.4, 1.5],
            absorb: 0.22,
            order: 2,
            max_delay: 0.085,
            pre_delay: 0.014,
        };
        let mut impulse = vec![0.0; 4800];
        impulse[0] = 1.0;
        let [left, right] = early(&impulse, &settings);
        for channel in [&left, &right] {
            assert_eq!(channel.len(), impulse.len());
            assert_eq!(channel.iter().position(|&sample| sample != 0.0), Some(859));
        }
    }

    #[test]
    fn chapel_tail_has_the_reference_length_and_onset() {
        let settings = Late {
            t60: 1.95,
            t60_high: 0.80,
            cutoff: 2600.0,
            pre_delay: 0.025,
            tail: 0.1,
            low_cut: 170.0,
            size: 1.0,
        };
        let [left, right] = late(&[1.0], &[0.0], &settings);
        for channel in [&left, &right] {
            assert_eq!(channel.len(), 4411);
            assert_eq!(channel.iter().position(|&sample| sample != 0.0), Some(2525));
        }
    }
}
