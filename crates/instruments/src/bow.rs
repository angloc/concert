//! Two travelling waves meet at the bow. The bridge velocity and pluck
//! forces are summed before either reaches the resonant body.
use super::Packet;
use concert_voice::Random;

const BLOCK: usize = 100;
const SIZE: usize = 2048;
const MASK: usize = SIZE - 1;

pub(super) struct Bow {
    seed: u32,
    pub delay: i32,
    friction: f64,
    hiss: f64,
    pub eq: [[f64; 5]; 3],
    controls: Vec<[f64; 8]>,
}

impl Bow {
    pub fn decode(input: &mut Packet<'_>, frames: usize) -> Result<Self, &'static str> {
        let seed = u32::from_le_bytes(input.take()?);
        let delay = i32::from_le_bytes(input.take()?);
        if frames == 0 || !(-13..=13).contains(&delay) {
            return Err("invalid bowed stem");
        }
        let [friction, hiss] = input.numbers()?;
        let eq = [input.numbers()?, input.numbers()?, input.numbers()?];
        let mut controls = Vec::new();
        for _ in 0..frames.div_ceil(BLOCK) {
            let block: [f64; 8] = input.numbers()?;
            if !(2.0..2046.).contains(&block[0]) || !(1.0..2046.).contains(&block[1]) {
                return Err("invalid bow delay");
            }
            controls.push(block);
        }
        Ok(Self {
            seed,
            delay,
            friction,
            hiss,
            eq,
            controls,
        })
    }

    pub fn drive(&self, force: &mut [f64]) {
        let mut friction = Random::seeded(self.seed.wrapping_add(9));
        let mut air = Random::seeded(self.seed.wrapping_add(5));
        let (mut nut, mut bridge) = ([0.; SIZE], [0.; SIZE]);
        let (mut pos, mut lp, mut stuck) = (0usize, 0., true);
        let (mut jitter, mut scratch, mut fast, mut slow, mut light) = (0., 0., 0., 0., 0.);
        let mut state = self.controls[0];
        state[5] = 0.;
        for (out, target) in force.chunks_mut(BLOCK).zip(&self.controls) {
            let [dn, db, _, _, _, _, stroke, effort] = *target;
            if stroke != 0. {
                // Initialise a Helmholtz corner only at a new stroke.
                let period = dn + db;
                let ramp =
                    |t: f64| stroke * period / db * ((t / period + 0.5).rem_euclid(1.) - 0.5);
                for j in 0..SIZE {
                    let k = (pos + SIZE - j) & MASK;
                    bridge[k] = ramp(-(j as f64));
                    nut[k] = -ramp(-(j as f64) - db);
                }
                lp = 0.;
                stuck = true;
                scratch = 0.1 * (0.25 + 3.2 * stroke.abs());
            }
            let step: [f64; 6] = std::array::from_fn(|i| (target[i] - state[i]) / BLOCK as f64);
            for sample in out {
                for (v, delta) in state.iter_mut().zip(step) {
                    *v += delta;
                }
                let [dn, db, speed, pressure, cut, gain, _, _] = state;
                // Four-point Lagrange at the nut, linear at the short bridge delay.
                let k = pos + SIZE - dn as usize;
                let x = dn.fract();
                let (m, n, p) = (x - 1., x - 2., x + 1.);
                let reflected = -(-x * m * n * nut[(k + 1) & MASK] * 0.16666667
                    + p * m * n * nut[k & MASK] * 0.5
                    - p * x * n * nut[(k - 1) & MASK] * 0.5
                    + p * x * m * nut[(k - 2) & MASK] * 0.16666667);
                let k = pos + SIZE - db as usize;
                let incident = bridge[k & MASK];
                let velocity = incident + db.fract() * (bridge[(k - 1) & MASK] - incident);
                lp = 0.45 * velocity + 0.55 * lp;
                let back = -0.955 * lp;
                let delta = speed - reflected - back;
                jitter += 0.35 * (friction.uniform() - 0.5 - jitter);
                let noise = self.friction * jitter;
                let normal = pressure * (1. + 8. * noise);
                // Solve the sliding friction curve. Re-stick when no positive root remains.
                let mut change = delta;
                if !stuck || delta.abs() > 0.8 * normal {
                    let c = delta.abs() - 0.3 * normal - 0.08;
                    let disc = c * c + 0.32 * (c + 0.08 - 0.5 * normal);
                    let slip = 0.5 * (c + disc.max(0.).sqrt());
                    stuck = disc <= 0. || slip <= 0.;
                    if !stuck {
                        change = delta.signum() * (delta.abs() - slip) * (1. + 10. * noise);
                    }
                }
                pos = (pos + 1) & MASK;
                nut[pos] = back + change;
                bridge[pos] = reflected + change;
                scratch *= 0.99955;
                let w = air.uniform() - 0.5;
                fast += 0.22 * (w - fast);
                slow += 0.03 * (w - slow);
                let hiss = (fast - slow) * (scratch * (0.15 + gain) + self.hiss * effort);
                light += cut * (velocity * gain + hiss - light);
                *sample += light;
            }
            state = *target;
        }
    }
}
