//! Tract geometry and frequency-domain acoustic response.
use num_complex::Complex64 as Complex;
use std::f64::consts::{PI, TAU};
const LENGTH: f64 = 16.3;
const DENSITY: f64 = 0.00114;
const SOUND_SPEED: f64 = 35200.;
const IMPEDANCE: f64 = DENSITY * SOUND_SPEED;
const COMPRESSIBILITY: f64 = DENSITY * SOUND_SPEED * SOUND_SPEED;
const SECTIONS: usize = 44;
const NEUTRAL: [(f64, f64); 18] = [
    (-2.0, 0.8),
    (0.0, 0.8),
    (0.7, 0.76),
    (1.5, 0.8),
    (2.0, 0.98),
    (2.5, 1.34),
    (3.2, 1.58),
    (4.5, 1.64),
    (6.2, 1.6),
    (7.6, 1.56),
    (9.0, 1.58),
    (10.5, 1.66),
    (12.0, 1.7),
    (13.4, 1.66),
    (14.4, 1.54),
    (15.1, 1.34),
    (15.5, 1.24),
    (19.0, 1.24),
];
const TONGUE: [(f64, f64); 10] = [
    (-2.0, 0.0),
    (1.8, 0.0),
    (2.6, 0.55),
    (3.8, 1.0),
    (12.6, 1.0),
    (14.0, 0.78),
    (14.9, 0.45),
    (15.5, 0.12),
    (16.0, 0.0),
    (19.0, 0.0),
];
const JAW: [(f64, f64); 7] = [
    (-2.0, 0.0),
    (7.5, 0.0),
    (9.5, 0.22),
    (12.0, 0.62),
    (14.0, 0.92),
    (15.4, 1.0),
    (19.0, 1.0),
];
const ROOT: [(f64, f64); 8] = [
    (-2.0, 0.0),
    (2.0, 0.0),
    (3.2, 0.8),
    (4.4, 1.0),
    (6.0, 0.7),
    (7.8, 0.1),
    (8.5, 0.0),
    (19.0, 0.0),
];
const EPILARYNX: [(f64, f64); 5] = [(-2.0, 1.0), (1.2, 1.0), (2.0, 0.7), (2.8, 0.0), (19.0, 0.0)];
fn interpolate(points: &[(f64, f64)], x: f64) -> f64 {
    if x <= points[0].0 {
        return points[0].1;
    }
    for pair in points.windows(2) {
        let (a, b) = pair[0];
        let (c, d) = pair[1];
        if x <= c {
            let u = (x - a) / (c - a);
            let smooth = u * u * (3. - 2. * u) * 0.5 + u * 0.5;
            return b + (d - b) * smooth;
        }
    }
    points.last().unwrap().1
}

pub struct Geometry([[f64; 6]; 802]);
impl Geometry {
    pub fn new(contour: &[(f64, f64)]) -> Self {
        let points: Vec<_> = contour
            .iter()
            .map(|&(x, a)| (x * LENGTH, (4. * a / PI).sqrt()))
            .collect();
        let neutral = if points.is_empty() {
            NEUTRAL.as_slice()
        } else {
            &points
        };
        Self(std::array::from_fn(|i| {
            let s = -1.5 + i as f64 / 40.;
            let w = interpolate(&TONGUE, s);
            [
                interpolate(neutral, s),
                interpolate(&JAW, s),
                w * (TAU * (s - 11.75) / 13.7).cos(),
                w * (TAU * (s - (11.75 - 13.7 / 4.)) / 13.7).cos(),
                interpolate(&ROOT, s),
                interpolate(&EPILARYNX, s),
            ]
        }))
    }
    pub fn tables(&self) -> [Vec<f64>; 6] {
        std::array::from_fn(|j| self.0.iter().map(|row| row[j]).collect())
    }
    fn areas(&self, a: &[f64; 10]) -> ([f64; 44], f64) {
        let [
            jaw,
            front,
            height,
            root,
            tip,
            place,
            lip,
            protrusion,
            larynx,
            epi,
        ] = *a;
        let dx = (LENGTH + protrusion + larynx) / 44.;
        (
            std::array::from_fn(|i| {
                let s = (i as f64 + 0.5) * dx - larynx;
                let [base, j, x, y, tr, ep] = self.0[((s + 1.5) * 40. + 0.5) as usize];
                let mut d = base + 1.15 * jaw * j - front * x - height * y + root * tr + epi * ep;
                if tip > 0.001 {
                    let u = (s - place) / 1.15;
                    d -= tip * (-u * u).exp();
                }
                if s > 15.45 - 0.3 {
                    let u = ((s - 15.45 + 0.3) / 0.6).min(1.);
                    d += (lip - d) * (u * u * (3. - 2. * u));
                }
                if d < 0.24 {
                    d = if d > -1. {
                        0.24 + 0.12 * (((d - 0.24) / 0.12).exp() - 1.)
                    } else {
                        0.12
                    };
                }
                PI * 0.25 * d * d
            }),
            dx,
        )
    }
    pub fn peaks(&self, posture: &[f64; 10], step: f64, maximum: f64) -> Vec<[f64; 3]> {
        let (areas, dx) = self.areas(posture);
        let sections = areas.map(|area| {
            let perimeter = 2. * (PI * area).sqrt() * 1.35;
            (
                area,
                perimeter / (area * area),
                perimeter * 0.4 / (DENSITY * SOUND_SPEED * SOUND_SPEED),
                perimeter,
            )
        });
        let levels: Vec<_> = (4..=(maximum / step) as usize)
            .map(|i| transfer(&sections, dx, TAU * (step * i as f64)).ln())
            .collect();
        let mut peaks = Vec::new();
        for i in 1..levels.len() - 1 {
            let (left, peak, right) = (levels[i - 1], levels[i], levels[i + 1]);
            if peak <= left || peak < right {
                continue;
            }
            let den = left - 2. * peak + right;
            let offset = if den == 0. {
                0.
            } else {
                0.5 * (left - right) / den
            };
            let inter = peak - 0.25 * (left - right) * offset;
            let cutoff = inter - 0.3466;
            let (mut lo, mut hi) = (i, i);
            while lo > 0 && levels[lo] > cutoff {
                lo -= 1;
            }
            while hi < levels.len() - 1 && levels[hi] > cutoff {
                hi += 1;
            }
            peaks.push([
                (i + 4) as f64 * step + offset * step,
                (hi - lo) as f64 * step,
                inter * 8.686,
            ]);
            if peaks.len() == 5 {
                break;
            }
        }
        peaks
    }
}
fn transfer(sections: &[(f64, f64, f64, f64); SECTIONS], dx: f64, omega: f64) -> f64 {
    let lip = sections[43].0;
    let rad = 128. / (9. * PI * PI) * IMPEDANCE / lip;
    let inert = 8. * DENSITY / (3. * PI * (PI * lip).sqrt());
    let inert = Complex::new(0., omega * inert);
    let mut p = inert * rad / (rad + inert);
    let mut u = Complex::new(1., 0.);
    let visc = (omega * DENSITY * 1.86e-4 / 2.).sqrt();
    let wall = (5.5e-5 * omega / (2. * 0.24 * DENSITY)).sqrt();
    let response = Complex::new(1500., omega * 1.5);
    for (i, &(a, loss, scale, per)) in sections.iter().enumerate().rev() {
        let z = Complex::new(loss * visc, omega * DENSITY / a);
        let y = Complex::new(scale * wall, omega * a / COMPRESSIBILITY) + per / response;
        let prop = (z * y).sqrt() * dx;
        let imp = (z / y).sqrt();
        let c = prop.cosh();
        let s = prop.sinh();
        let np = c * p + imp * s * u;
        u = s / imp * p + c * u;
        p = np;
        if i == 5 {
            let pocket = Complex::new(omega / SOUND_SPEED * 5. * dx, -0.02).tan();
            u += p * Complex::new(0., 1.) * 0.9 / IMPEDANCE * pocket;
        }
    }
    1. / u.norm()
}
