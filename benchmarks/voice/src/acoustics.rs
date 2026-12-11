//! Acoustic preparation from the sampled articulator and performance tracks.

use std::f64::consts::PI;

use crate::{COEFFICIENTS, CONSTANTS, FRAME, Frame, Packet, Request};

pub(super) const SECTIONS: usize = 44;
const GRID: usize = 802;
pub(super) const RHO: f64 = 0.00114;
pub(super) const SOUND: f64 = 35_200.0;
pub(super) const IMPEDANCE: f64 = RHO * SOUND;
const AREA: f64 = PI * 0.25;
const WALLS: [usize; 10] = [3, 8, 12, 16, 19, 24, 28, 32, 36, 39];
const FRICTION: [f64; 11] = [26., 29., 31., 35., 37., 38., 39., 40., 41., 42., 43.];

pub(super) struct Articulation {
    pub(super) rows: Vec<[f64; 21]>,
    pub(super) settings: [f64; 9],
    pub(super) nasal_area: [f64; 7],
    pub(super) tables: Box<[[f64; GRID]]>,
}

impl Articulation {
    pub(super) fn decode(
        input: &mut Packet<'_>,
        count: usize,
    ) -> Result<(Vec<Frame>, Self), &'static str> {
        let settings = input.f64s()?;
        if settings[0] <= 0.0 {
            return Err("invalid tract scale");
        }
        let nasal_area = input.f64s()?;
        let tables = input.rows(6)?.into_boxed_slice();
        let tracks = input.tracks::<11>(count)?;
        let rows = input.tracks(count)?;
        let frames = tracks
            .into_iter()
            .map(
                |[
                    time,
                    period,
                    pitch,
                    level,
                    tension,
                    breath,
                    glottis,
                    voicing,
                    inhale,
                    phonation,
                    arc,
                ]| {
                    Frame::from([
                        time, period, pitch, level, tension, breath, 0., 0., glottis, voicing,
                        inhale, phonation, 0., 0., 0., arc,
                    ])
                },
            )
            .collect();
        Ok((
            frames,
            Self {
                rows,
                settings,
                nasal_area,
                tables,
            },
        ))
    }
}

fn geometry(
    input: &Articulation,
    frame: &Frame,
    dx: f64,
    row: &[f64; 21],
) -> ([f64; SECTIONS], [(f64, f64); 3]) {
    let tables = &input.tables;
    let lh = row[20];
    let level = frame.level;
    let inhale = frame.inhale;
    let epi_offset = input.settings[1];
    let lip_only = input.settings[6] != 0.0;
    let &[
        _,
        jaw,
        x,
        y,
        root,
        tip,
        blade,
        lips,
        epi,
        tip_d,
        tip_at,
        tip_width,
        dorsum_d,
        dorsum_at,
        dorsum_width,
        lip_close,
        lip_teeth,
        _,
        _,
        _,
        _,
    ] = row;
    let loud = ((level + 12.0) / 12.0).max(0.0);
    let jaw = jaw * (1.0 + 0.10 * loud) + 0.03 * loud + 0.12 * inhale;
    let lips = lips * (1.0 + 0.05 * loud) + 0.15 * inhale;
    let mut diameters = [0.0; SECTIONS];
    let mut s = 0.5 * dx - lh;
    for d in &mut diameters {
        let q = (((s + 1.5) * 40.0 + 0.5) as usize).min(GRID - 1);
        *d = tables[0][q] + 1.15 * jaw * tables[1][q] - x * tables[2][q] - y * tables[3][q]
            + root * tables[4][q]
            + (epi + epi_offset) * tables[5][q];
        if s > 9.0 {
            if tip > 0.01 {
                let u = (s - blade) / 1.15;
                *d -= tip * (-u * u).exp();
            }
            if s > 15.45 - 0.3 {
                let u = ((s - (15.45 - 0.3)) / 0.6).min(1.0);
                *d += (lips - *d) * u * u * (3.0 - 2.0 * u);
            }
        }
        if *d < 0.24 {
            *d = 0.12 + 0.12 * ((*d - 0.24) / 0.12).exp();
        }
        s += dx;
    }

    let mut constrictions: [(f64, f64); 3] = [
        (9.0, tip_at + lh),
        (9.0, dorsum_at + lh),
        (9.0, SECTIONS as f64 * dx - 0.3),
    ];
    let shift = lh / dx - 0.5;
    for (i, (size, place, width, front, back)) in [
        (tip_d, tip_at, tip_width, 1.5, 0.55),
        (dorsum_d, dorsum_at, dorsum_width, 0.62, 0.62),
    ]
    .into_iter()
    .enumerate()
    {
        if size >= 2.4 {
            continue;
        }
        let from = (((place - 2.6) / dx + shift) as usize).max(8);
        let through =
            ((((place + 1.6) / dx + shift) as isize + 1).max(0) as usize).min(SECTIONS - 1);
        if let Some(window) = diameters.get_mut(from..=through) {
            for (offset, d) in window.iter_mut().enumerate() {
                let e = (from as f64 + offset as f64 + 0.5) * dx - lh - place;
                let a = e.abs() - width;
                let limit = size + a.max(0.0) * if e > 0.0 { front } else { back };
                *d = narrow(*d, limit);
                if a < 0.35 {
                    constrictions[i].0 = constrictions[i].0.min(*d);
                }
            }
        }
        constrictions[i].0 = constrictions[i].0.max(0.0);
    }
    let closed = lip_close.min(lip_teeth);
    if closed < 2.4 {
        let lip_at = SECTIONS as f64 * dx - lh - 0.45;
        for (i, d) in diameters.iter_mut().enumerate().skip(SECTIONS - 4) {
            let e = (i as f64 + 0.5) * dx - lh - lip_at;
            let limit = closed + (e.abs() - 0.32).max(0.0) * 2.2;
            let previous = *d;
            *d = narrow(*d, limit);
            if !lip_only || limit < previous {
                constrictions[2].0 = constrictions[2].0.min(*d);
            }
        }
        constrictions[2].0 = constrictions[2].0.max(0.0);
    }
    (diameters, constrictions)
}

fn narrow(diameter: f64, limiting: f64) -> f64 {
    let difference = diameter - limiting;
    0.5 * (diameter + limiting - (difference * difference + 0.012).sqrt())
}

fn coefficients(
    areas: &[f64; SECTIONS],
    period: f64,
    velum: f64,
    lateral: f64,
    nose: &[f64; 7],
) -> [f64; COEFFICIENTS] {
    let mut out = [0.0; COEFFICIENTS];
    let mut i = 0;
    for section in 1..SECTIONS {
        if [5, 21, 34].contains(&section) {
            continue;
        }
        let (a, b) = (areas[section - 1], areas[section]);
        out[i] = (a - b) / (a + b);
        i += 1;
    }
    let velum = velum.max(1e-5);
    for (section, branch) in [(21, velum), (5, 0.85), (34, lateral.max(1e-6))] {
        let (a, b) = (areas[section - 1], areas[section]);
        let s = 2.0 / (a + b + branch);
        out[i..i + 3].copy_from_slice(&[a * s, b * s, branch * s]);
        i += 3;
    }
    let mut last = velum;
    for (j, &rest) in nose.iter().enumerate().skip(1) {
        let u = j as f64 / 6.0;
        let next = rest.min(velum * (1.0 - u) + rest * u + 0.05);
        out[i] = (last - next) / (last + next);
        last = next;
        i += 1;
    }
    let lip = areas[SECTIONS - 1];
    out[i..].copy_from_slice(&[
        period * 3.0 * PI * (PI * lip).sqrt() / (8.0 * RHO),
        lip / IMPEDANCE,
        IMPEDANCE / areas[0],
    ]);
    out
}

struct Air<'a> {
    onset: f64,
    settings: &'a [f64; 9],
    pressure: f64,
    transient: f64,
    previous_opening: f64,
}

impl Air<'_> {
    fn frication(
        &mut self,
        frame: &mut Frame,
        constrictions: [(f64, f64); 3],
        lip: f64,
        dx: f64,
        row: &[f64; 21],
    ) -> [f64; 11] {
        let settings = self.settings;
        let onset = self.onset;
        let ga = frame.glottis.max(0.0);
        let velum = row[17].max(0.0);
        let areas = constrictions.map(|(d, _)| if d < 8.0 { AREA * d * d } else { 9.0 });
        let conductance = |a: f64| 1.0 / (a * a + 1e-7);
        let inv = areas.into_iter().map(conductance).sum::<f64>() + conductance(lip.min(3.0));
        let opening = 1.0 / inv.sqrt() + velum * 0.9;
        let glottis = 0.030 + 0.03 * row[0] + ga;
        let lung = 6000.0 + 3800.0 * ((frame.level + 26.0) / 26.0).clamp(0.0, 1.0);
        let mut stationary = lung * glottis * glottis / (glottis * glottis + opening * opening);
        let du_g = glottis * 1324.5 / (2.0 * (lung - self.pressure).max(60.0).sqrt());
        let du_c = opening * 1324.5 / (2.0 * self.pressure.max(60.0).sqrt());
        let compliance = if ga < 0.03 { 6e-3 } else { 3.5e-4 };
        let dt = FRAME as f64 * frame.period;
        let stop = row[19];
        let mut tau = (compliance / (du_g + du_c + 1e-6)).clamp(0.0012, 0.16);
        if stop > 0.0 && opening < 0.02 {
            stationary *= 1.0 - 0.42 * stop;
            tau = tau.max(0.030 * stop);
        }
        self.pressure += (stationary - self.pressure) * (1.0 - (-dt / tau).exp());
        if self.previous_opening < 0.006 && opening >= 0.006 && self.pressure > 600.0 {
            let p = self.pressure / 8000.0;
            self.transient = if settings[7] != 0.0 {
                p.powf(1.5)
            } else {
                p.sqrt()
            } * settings[5];
        }
        self.previous_opening = opening;
        self.transient *= (-dt / 0.0030).exp();

        let lh = row[20];
        let mut gains = [0.0; 11];
        let mut strongest = 0.0;
        let mut cutoff = 6000.0;
        for (i, (area, (_, place))) in areas.into_iter().zip(constrictions).enumerate() {
            if area >= 1.2 {
                continue;
            }
            let drop = self.pressure * (conductance(area) / inv);
            let mut amplitude = ((drop / (1.0 + 8.0 * velum) - 350.0).max(0.0) / 8000.0).powf(1.5)
                * (area.min(0.35) / 0.1).sqrt();
            if area < 0.0012 {
                amplitude *= area / 0.0012;
            }
            let (boost, filter, burst, target) = match i {
                0 => {
                    let p = place - lh;
                    let (boost, filter, burst) = if p > 14.8 && p < 15.12 {
                        (2.1, 4400.0, 0.6)
                    } else if p < 14.2 {
                        (1.25, 2700.0, 0.6)
                    } else if p < 14.8 {
                        (0.9, 4800.0, 1.5)
                    } else {
                        (0.4, 6000.0, 0.3)
                    };
                    (
                        boost,
                        filter,
                        burst,
                        if p > 14.2 { 15.50 + lh } else { 15.1 + lh },
                    )
                }
                1 => (1.3, 2600.0, 1.5, place + 0.9),
                _ if row[16] < row[15] => (14.0, 6000.0, 0.5, place + 0.15),
                _ => (1.2, 2000.0, 1.6, place + 0.15),
            };
            let colour = if ga < 0.08 {
                if 4300.0 < filter && filter < 4500.0 {
                    2.2
                } else {
                    0.7
                }
            } else {
                1.0
            };
            let mut gain = amplitude * boost * colour + self.transient * burst;
            if settings[8] != 0.0 && i == 2 && frame.time < onset + 0.032 {
                let u = ((frame.time - onset + 0.012) / 0.044).max(0.0);
                gain *= u * u * (3.0 - 2.0 * u);
            }
            if gain > strongest {
                strongest = gain;
                cutoff = filter;
            }
            let position = target / dx;
            let mut best = 0;
            for (j, site) in FRICTION.iter().enumerate().skip(1) {
                if (site - position).abs() < (FRICTION[best] - position).abs() {
                    best = j;
                }
            }
            gains[best] += 0.65 * gain;
            if best > 0 {
                gains[best - 1] += 0.22 * gain;
            }
            if best + 1 < gains.len() {
                gains[best + 1] += 0.22 * gain;
            }
        }
        frame.lung_pressure = lung;
        frame.mouth_pressure = self.pressure;
        frame.frication_modulation = if ga > 0.08 { 0.0 } else { 1.0 };
        frame.frication_cutoff = cutoff;
        frame.frication_highpass = if 4300.0 < cutoff && cutoff < 4500.0 {
            5000.0
        } else if 2650.0 < cutoff && cutoff < 2750.0 {
            1500.0
        } else {
            500.0
        };
        gains
    }
}

fn constants(
    frame: &Frame,
    diameters: &[f64; SECTIONS],
    areas: &[f64; SECTIONS],
    dx_physical: f64,
    gains: [f64; 11],
    settings: &[f64; 9],
) -> [f64; CONSTANTS] {
    let q = 1.5 / frame.period;
    let hw = q / (1500.0 + q);
    let gw = 1.0 / (1500.0 + q);
    let mut out = [0.0; CONSTANTS];
    for (i, &d) in diameters.iter().skip(1).step_by(2).enumerate() {
        out[i] = 1.0 - (0.0021 / d.max(0.05)).min(0.06);
    }
    for (i, w) in WALLS.into_iter().enumerate() {
        let (a, b) = (areas[w - 1].max(0.25), areas[w].max(0.25));
        out[22 + i] = gw * 2.0 * (PI * b).sqrt() * 6.0 * dx_physical * IMPEDANCE / (a + b);
    }
    let lq = RHO * 0.30 / frame.period;
    let resistance =
        (2.0 * RHO * (frame.lung_pressure - frame.mouth_pressure).max(1500.0)).sqrt() * 1.15;
    out[32..36].copy_from_slice(&[hw, lq, resistance + lq, 1.0 / frame.period]);
    for (i, gain) in gains.into_iter().enumerate() {
        out[36 + i] = 480.0 * settings[2] * gain;
    }
    out[47..].copy_from_slice(&[1.0, 0.5, settings[3] * gw * 90.0, settings[4]]);
    out
}

pub(super) fn prepare(request: &mut Request) {
    let Some(input) = request.articulation.take() else {
        return;
    };
    let mut air = Air {
        onset: request.settings.onset,
        settings: &input.settings,
        pressure: 0.0,
        transient: 0.0,
        previous_opening: 9.0,
    };
    for (frame, row) in request.frames.iter_mut().zip(&input.rows) {
        let physical = frame.period * SOUND;
        let dx = physical / input.settings[0];
        let (diameters, constrictions) = geometry(&input, frame, dx, row);
        let areas = diameters.map(|d| if d > 0.012 { AREA * d * d } else { 1.1e-4 });
        request.coefficients.push(coefficients(
            &areas,
            frame.period,
            row[17].max(0.0) + 0.004,
            row[18].max(0.0),
            &input.nasal_area,
        ));
        let gains = air.frication(frame, constrictions, areas[SECTIONS - 1], dx, row);
        request.constants.push(constants(
            frame,
            &diameters,
            &areas,
            physical,
            gains,
            &input.settings,
        ));
    }
}
