use crate::{Early, Late, SAMPLE_RATE, Stereo, early, late};

/// Decoded input held outside the timed part of the experiment.
pub enum Request {
    Early(Early, Vec<f64>),
    Late(Late, [Vec<f64>; 2]),
}

impl Request {
    /// Read the experiment's little-endian header, settings and planar input.
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let (header, body) = bytes.split_at_checked(8).ok_or("missing room header")?;
        let kind = u32::from_le_bytes(header[..4].try_into().unwrap());
        let frames = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        let (params, channels) = match kind {
            0 => (10, 1),
            1 => (7, 2),
            _ => return Err("unknown room processor"),
        };
        let count = frames
            .checked_mul(channels)
            .and_then(|values| values.checked_add(params))
            .and_then(|values| values.checked_mul(8));
        if frames == 0 || count != Some(body.len()) {
            return Err("wrong room input length");
        }
        let values = |bytes: &[u8]| -> Vec<f64> {
            bytes
                .chunks_exact(8)
                .map(|v| f64::from_le_bytes(v.try_into().unwrap()))
                .collect()
        };
        let data_start = params * 8;
        let settings = values(&body[..data_start]);
        if settings.iter().any(|v| !v.is_finite()) {
            return Err("non-finite room setting");
        }
        let audio = &body[data_start..];
        if kind == 0 {
            let [x, y, z, lx, ly, lz, absorb, order, max_delay, pre_delay] = settings[..] else {
                unreachable!()
            };
            if !matches!(order, 1.0 | 2.0)
                || !(0.0..=1.0).contains(&absorb)
                || max_delay < 0.0
                || pre_delay < 0.0
            {
                return Err("invalid reflection settings");
            }
            Ok(Self::Early(
                Early {
                    source: [x, y, z],
                    listener: [lx, ly, lz],
                    absorb,
                    order: order as i32,
                    max_delay,
                    pre_delay,
                },
                values(audio),
            ))
        } else {
            let [t60, t60_high, cutoff, pre_delay, tail, low_cut, size] = settings[..] else {
                unreachable!()
            };
            let output_frames = frames.checked_add((tail * SAMPLE_RATE) as usize);
            let pre_frames = (pre_delay * SAMPLE_RATE) as usize;
            if t60 <= 0.0
                || t60_high <= 0.0
                || cutoff <= 0.0
                || low_cut <= 0.0
                || pre_delay < 0.0
                || tail < 0.0
                || size <= 0.0
                || output_frames.is_none_or(|n| n < pre_frames)
            {
                return Err("invalid reverberation settings");
            }
            let split = frames * 8;
            Ok(Self::Late(
                Late {
                    t60,
                    t60_high,
                    cutoff,
                    pre_delay,
                    tail,
                    low_cut,
                    size,
                },
                [values(&audio[..split]), values(&audio[split..])],
            ))
        }
    }

    /// Process the prepared input through the selected part of the room.
    pub fn render(&self) -> Stereo {
        match self {
            Self::Early(settings, channel) => early(channel, settings),
            Self::Late(settings, [left, right]) => late(left, right, settings),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/request.rs"]
mod tests;
