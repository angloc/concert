//! Bidirectional pressure waves in the mouth, nose and side cavities.

use crate::{FRAME, Request, source::Sources};

const MOUTH: usize = 44;
const NOSE: usize = 30;
const VELUM: usize = 21;
const PIRIFORM: usize = 5;
const LATERAL: usize = 34;
const SUBSTEPS: usize = 4;
const BLOCKS: usize = FRAME / SUBSTEPS;

const WALL_SITES: [usize; 10] = [3, 8, 12, 16, 19, 24, 28, 32, 36, 39];
const FRICATION_SITES: [usize; 11] = [26, 29, 31, 35, 37, 38, 39, 40, 41, 42, 43];
const ASPIRATION_SITES: [usize; 2] = [2, 9];

const fn indices<const N: usize>(sites: &[usize], start: usize) -> [Option<usize>; N] {
    let mut table = [None; N];
    let mut i = 0;
    while i < sites.len() {
        table[sites[i]] = Some(start + i);
        i += 1;
    }
    table
}

const WALL: [Option<usize>; MOUTH] = indices(&WALL_SITES, 22);
const FRICATION: [Option<usize>; MOUTH] = indices(&FRICATION_SITES, 36);
const ASPIRATION: [Option<usize>; MOUTH] = indices(&ASPIRATION_SITES, 47);

struct Waves<const N: usize> {
    forward: [f64; N],
    backward: [f64; N],
    forward_low: [f64; N],
    backward_low: [f64; N],
}

impl<const N: usize> Waves<N> {
    fn new() -> Self {
        Self {
            forward: [0.0; N],
            backward: [0.0; N],
            forward_low: [0.0; N],
            backward_low: [0.0; N],
        }
    }

    fn damp(&mut self, i: usize, forward: f64, backward: f64, pole: f64, loss: f64) {
        self.forward_low[i] += pole * (forward - self.forward_low[i]);
        self.backward_low[i] += pole * (backward - self.backward_low[i]);
        self.forward[i] = forward - loss * (forward - self.forward_low[i]);
        self.backward[i - 1] = backward - loss * (backward - self.backward_low[i]);
    }
}

fn pocket(delay: &mut [f64], loss: f64, coefficients: &[f64], f: f64, b: f64) -> (f64, f64) {
    let reflected = delay[delay.len() - 1] * loss;
    let p = coefficients[0] * f + coefficients[1] * b + coefficients[2] * reflected;
    delay.rotate_right(1);
    delay[0] = p - reflected;
    (p - b, p - f)
}

pub(crate) fn propagate(request: &Request, audio: Sources) -> Vec<f64> {
    let mut oral = Waves::<MOUTH>::new();
    let mut nasal = Waves::<NOSE>::new();
    let mut wall = [0.0; MOUTH];
    let mut piriform = [0.0; 10];
    let mut lateral = [0.0; 12];
    let mut sinus_flow = [0.0; 2];
    let mut sinus_pressure = [0.0; 2];
    let (mut glottal_flow, mut lip_flow, mut nose_flow, mut previous) = (0.0, 0.0, 0.0, 0.0);
    let (mut nose_low_1, mut nose_low_2) = (0.0, 0.0);
    let ns = &request.nose;
    let [rn1, rn2, qn, yn] = ns[30..34].try_into().unwrap();
    let [gn, hn, hc, hb, ha] = ns[42..47].try_into().unwrap();
    let mut output = Vec::with_capacity(audio.flow.len());
    for frame in 0..request.frames.len() - 1 {
        let mut k = request.coefficients[frame];
        let next = &request.coefficients[frame + 1];
        let step: [_; crate::COEFFICIENTS] =
            std::array::from_fn(|i| (next[i] - k[i]) * (1.0 / BLOCKS as f64));
        let c = &request.constants[frame];
        let [wall_decay, inertance, load, inverse_period] = c[32..36].try_into().unwrap();
        for block in 0..BLOCKS {
            let [lip_inertance, lip_admittance, glottal_impedance] = k[55..58].try_into().unwrap();
            let rl2 = 1.0 / (1.694 * lip_admittance + lip_inertance);
            let rl1 = (0.306 * lip_admittance - lip_inertance) * rl2;
            let rl3 = rl2 * lip_inertance;
            let start = frame * FRAME + block * SUBSTEPS;
            for sample in start..start + SUBSTEPS {
                let flow = audio.flow[sample];
                let area = f64::from(audio.opening[sample]);
                let aspiration = f64::from(audio.aspiration[sample]);
                let frication = f64::from(audio.frication[sample]);
                glottal_flow =
                    (2.0 * oral.backward[0] + flow * glottal_impedance + inertance * glottal_flow)
                        / (load + area * glottal_impedance);
                let mut current = oral.forward[0];
                oral.forward[0] =
                    oral.backward[0] + (flow - area * glottal_flow) * glottal_impedance;
                let mut nasal_input = 0.0;
                let mut junction = 0;
                for i in 1..MOUTH {
                    let next = oral.forward[i];
                    let incoming = oral.backward[i];
                    match i {
                        VELUM => {
                            let p = k[40] * current + k[41] * incoming + k[42] * nasal.backward[0];
                            oral.forward[i] = p - incoming;
                            oral.backward[i - 1] = p - current;
                            nasal_input = p - nasal.backward[0];
                        }
                        PIRIFORM => {
                            (oral.forward[i], oral.backward[i - 1]) =
                                pocket(&mut piriform, 0.97, &k[43..46], current, incoming);
                        }
                        LATERAL => {
                            (oral.forward[i], oral.backward[i - 1]) =
                                pocket(&mut lateral, 0.95, &k[46..49], current, incoming);
                        }
                        _ => {
                            let mut reflected = k[junction] * (current - incoming);
                            junction += 1;
                            if let Some(site) = WALL[i] {
                                wall[i] = wall_decay * wall[i] + current + reflected + incoming;
                                reflected -= wall[i] * c[site];
                            }
                            let mut forward = current + reflected;
                            let mut backward = incoming + reflected;
                            if let Some(site) = ASPIRATION[i] {
                                let excitation = aspiration * c[site];
                                forward += excitation;
                                backward -= excitation;
                            }
                            if let Some(site) = FRICATION[i] {
                                let excitation = frication * c[site];
                                forward += excitation;
                                backward -= excitation;
                            }
                            if matches!(i, 7 | 15 | 27 | 36 | 41) {
                                oral.damp(i, forward, backward, ha, c[50]);
                            } else {
                                if i % 2 != 0 {
                                    forward *= c[i / 2];
                                    backward *= c[i / 2];
                                }
                                oral.forward[i] = forward;
                                oral.backward[i - 1] = backward;
                            }
                        }
                    }
                    current = next;
                }

                let reflected = rl1 * current - rl3 * lip_flow;
                oral.backward[MOUTH - 1] = reflected;
                lip_flow += current + reflected;
                let mut radiated = lip_admittance * (current - reflected);

                current = nasal.forward[0];
                nasal.forward[0] = nasal_input;
                for i in 1..NOSE {
                    let next = nasal.forward[i];
                    let incoming = nasal.backward[i];
                    let reflection = if i <= 6 { k[48 + i] } else { ns[i] };
                    let mut wave = reflection * (current - incoming);
                    if let Some(index) = match i {
                        12 => Some(0),
                        18 => Some(1),
                        _ => None,
                    } {
                        let start = 34 + 4 * index;
                        let [inertance, resistance, compliance, impedance] =
                            ns[start..start + 4].try_into().unwrap();
                        sinus_flow[index] += inertance
                            * (current + wave + incoming
                                - sinus_pressure[index]
                                - resistance * sinus_flow[index]);
                        sinus_pressure[index] += compliance * sinus_flow[index];
                        wave -= sinus_flow[index] * impedance;
                    }
                    let mut forward = current + wave;
                    let mut backward = incoming + wave;
                    if matches!(i, 4 | 9 | 15 | 21 | 26) {
                        nasal.damp(i, forward, backward, hb, hn);
                    } else {
                        if i % 2 == 0 {
                            forward *= gn;
                            backward *= gn;
                        }
                        nasal.forward[i] = forward;
                        nasal.backward[i - 1] = backward;
                    }
                    current = next;
                }
                let reflected = rn1 * current - rn2 * nose_flow;
                nasal.backward[NOSE - 1] = reflected * 0.985;
                nose_flow += qn * (current + reflected);
                nose_low_1 += hc * (yn * (current - reflected) - nose_low_1);
                nose_low_2 += hc * (nose_low_1 - nose_low_2);
                radiated += nose_low_2;
                radiated += c[49] * (wall[8] + wall[12] + wall[36]);
                output.push((radiated - previous) * inverse_period);
                previous = radiated;
            }
            for (coefficient, delta) in k.iter_mut().zip(step) {
                *coefficient += delta;
            }
        }
    }
    output
}
