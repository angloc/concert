//! Liljencrants–Fant glottal flow pulse, from voice/glottis.py.
use std::sync::OnceLock;
pub(super) fn table() -> &'static [[f64; 10]] {
    static TABLE: OnceLock<Vec<[f64; 10]>> = OnceLock::new();
    TABLE.get_or_init(|| (0..286).map(|i| row(0.35 + f64::from(i) * 0.01)).collect())
}
fn row(rd: f64) -> [f64; 10] {
    let ra = ((-1. + 4.8 * rd) / 100.).max(0.004);
    let rk = (22.4 + 11.8 * rd) / 100.;
    let rg = 1. / (4. * (0.11 * rd / (0.5 + 1.2 * rk) - ra) / rk);
    let mut tp = 1. / (2. * rg);
    let mut te = tp * (1. + rk);
    if te > 0.96 {
        tp *= 0.96 / te;
        te = 0.96;
    }
    let ta = ra.min((1. - te) * 0.85);
    let w = std::f64::consts::PI / tp;
    let mut e = 1. / ta;
    for _ in 0..60 {
        let q = (-e * (1. - te)).exp();
        let next = e - (1. - q - e * ta) / ((1. - te) * q - ta);
        let done = (next - e).abs() < 1e-9;
        e = next;
        if done {
            break;
        }
    }
    let q = (-e * (1. - te)).exp();
    let ret = -(1. / (e * ta)) * ((1. - q) / e - (1. - te) * q);
    let open = |a: f64| {
        let amp = -1. / ((a * te).exp() * (w * te).sin());
        (
            amp / (a * a + w * w)
                * ((a * te).exp() * (a * (w * te).sin() - w * (w * te).cos()) + w),
            amp,
        )
    };
    let (mut lo, mut hi) = (-40., 60.);
    let sign = open(lo).0 + ret > 0.;
    for _ in 0..80 {
        let mid = (lo + hi) * 0.5;
        if (open(mid).0 + ret > 0.) == sign {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let a = (lo + hi) * 0.5;
    let (fte, amp) = open(a);
    let c = amp / (a * a + w * w);
    let fm = c * ((a * tp).exp() * (a * (w * tp).sin() - w * (w * tp).cos()) + w);
    [a, w, c, te, fte, 1. / (e * ta), e, q, fm, tp]
}
