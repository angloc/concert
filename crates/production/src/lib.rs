//! Full stereo rendering of the prepared voice and instrument production.

mod dynamics;
#[cfg(all(target_arch = "wasm32", feature = "worker"))]
mod wasm;

use concert_instruments::Family;
pub use concert_instruments::MAX_SECONDS;
use concert_room::{Early, Late, early, late_owned};
use concert_voice::{Random, StemEdit, render_stem_edited};
use dynamics::{Filter, apply, f32_round, filter, gains, master};

const B: usize = 64;
const RATE: usize = 44_100;
// Match the reference mixer's control-block alignment.
const SEGMENT: usize = 256 * 2756;
const WAV_HEADER: usize = 44;

pub type Stereo = [Vec<f64>; 2];

// The reference mixer rounds the centre pan coefficient to four decimals.
#[allow(clippy::approx_constant)]
const CENTRE_GAIN: f64 = 0.7071;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn read(&mut self, n: usize) -> Result<&'a [u8], &'static str> {
        let (head, tail) = self
            .0
            .split_at_checked(n)
            .ok_or("truncated production packet")?;
        self.0 = tail;
        Ok(head)
    }
    fn word(&mut self) -> Result<u32, &'static str> {
        Ok(u32::from_le_bytes(self.read(4)?.try_into().unwrap()))
    }
    fn values<const N: usize>(&mut self) -> Result<[f64; N], &'static str> {
        let mut values = [0.0; N];
        for x in &mut values {
            *x = f64::from_le_bytes(self.read(8)?.try_into().unwrap());
            if !x.is_finite() {
                return Err("non-finite production setting");
            }
        }
        Ok(values)
    }
    fn filters<const N: usize>(&mut self) -> Result<[Filter; N], &'static str> {
        let mut bank = [[0.0; 5]; N];
        for row in &mut bank {
            *row = self.values()?;
        }
        Ok(bank)
    }
}

/// PCM16 files from one pass through the same sources as the live mix.
pub struct Recording {
    pub sample_rate: usize,
    pub frames: usize,
    pub voice: Vec<u8>,
    pub stems: Vec<Track>,
    pub room: bool,
    pub target_lufs: f64,
    pub voice_angle: f64,
    pub voice_position: [f64; 3],
    pub voice_send: [f64; 2],
    pub voice_target_lufs: f64,
    pub mix: Vec<u8>,
}

fn header(frames: usize, channels: usize) -> Vec<u8> {
    let stride = (channels * 2) as u16;
    let bytes = frames as u32 * u32::from(stride);
    let mut out = Vec::with_capacity(WAV_HEADER);
    out.extend(b"RIFF");
    out.extend((bytes + 36).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((channels as u16).to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * u32::from(stride)).to_le_bytes());
    out.extend(stride.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out
}

/// Borrow the interleaved samples from a native recording after checking its clock and format.
pub fn wav_pcm(bytes: &[u8], frames: usize, channels: usize) -> Result<&[u8], &'static str> {
    Request::check_frames(frames)?;
    if !(1..=2).contains(&channels)
        || bytes.len() != WAV_HEADER + frames * channels * 2
        || !bytes.starts_with(&header(frames, channels))
    {
        return Err("invalid WAV format or duration");
    }
    Ok(&bytes[WAV_HEADER..])
}

/// Encode a normalised mono take or dry audition at the production sample rate.
pub fn mono_wav(samples: &[f64]) -> Vec<u8> {
    wav([samples], 32768.)
}

impl Track {
    /// Align a recorded stereo stem to a dry audition, padding outside the take.
    pub fn excerpt(
        &mut self,
        frames: usize,
        origin: f64,
        length: usize,
    ) -> Result<(), &'static str> {
        let pcm = wav_pcm(&self.audio, frames, 2)?;
        let start = (origin * RATE as f64).round() as isize;
        let source = start.max(0) as usize;
        let dest = start.saturating_neg().max(0) as usize;
        let count = frames
            .saturating_sub(source)
            .min(length.saturating_sub(dest));
        let mut out = header(length, 2);
        out.resize(WAV_HEADER + length * 4, 0);
        if count > 0 {
            let at = WAV_HEADER + dest * 4;
            out[at..at + count * 4].copy_from_slice(&pcm[source * 4..(source + count) * 4]);
        }
        self.audio = out;
        Ok(())
    }
}

fn wav<const N: usize>(channels: [&[f64]; N], scale: f64) -> Vec<u8> {
    let frames = channels[0].len();
    let mut out = header(frames, N);
    out.reserve_exact(frames * N * 2);
    for i in 0..frames {
        for channel in &channels {
            out.extend(((channel[i] * scale) as i16).to_le_bytes());
        }
    }
    out
}

#[derive(Clone, Copy)]
pub struct Stage {
    pub position: [f64; 3],
    pub send: [f64; 2],
    pub width: f64,
    pub gain: f64,
    pub recording_gain: f64,
}

#[derive(Default)]
pub struct Direction {
    offset: i32,
    level: Option<f64>,
    windows: Option<Vec<[f64; 2]>>,
}
impl Direction {
    pub fn new(offset: i32, level: Option<f64>, windows: Option<&[[f64; 2]]>) -> Self {
        // Membership uses the score clock. Meter the corresponding audio
        // after shifting, including a delayed entry beyond the written end.
        let shift = offset as f64 / RATE as f64;
        let windows = if level.is_some() {
            windows.map(|spans| spans.iter().map(|[a, b]| [a + shift, b + shift]).collect())
        } else {
            None
        };
        Self {
            offset,
            level,
            windows,
        }
    }

    fn shift(&self, stem: &mut Stereo) {
        if self.offset == 0 {
            return;
        }
        for samples in stem {
            let n = (self.offset.unsigned_abs() as usize).min(samples.len());
            let end = samples.len() - n;
            if self.offset > 0 {
                samples.copy_within(..end, n);
                samples[..n].fill(0.);
            } else {
                samples.copy_within(n.., 0);
                samples[end..].fill(0.);
            }
        }
    }
}

pub fn backing_position(degrees: f64) -> [f64; 3] {
    let angle = degrees.to_radians();
    [4. + 2.8 * angle.sin(), 4.4 + 2.8 * angle.cos(), 1.6]
}

struct Player {
    direction: Direction,
    parts: Vec<(usize, concert_instruments::Request)>,
    stage: Stage,
    angle: f64,
}

struct Backing {
    packet: Vec<u8>,
    angle: f64,
    level: f64,
    windows: Option<Vec<[f64; 2]>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Instrument,
    Distant,
    Backing,
}

pub struct Track {
    pub audio: Vec<u8>,
    pub stage: Stage,
    pub angle: f64,
    pub kind: TrackKind,
}

pub struct Request {
    frames: usize,
    voice: Vec<u8>,
    pub lead: Direction,
    players: Vec<Player>,
    backing: Vec<Backing>,
    harp: Stage,
    random: Random,
    voice_filters: [Filter; 5],
    ess_filter: [Filter; 1],
    presence: [Filter; 2],
    band_filter: [Filter; 1],
    weighting: [Filter; 2],
    master_tone: [Filter; 2],
    oversample: [[f64; 24]; 3],
    voice_position: [f64; 3],
    voice_send: [f64; 2],
    target: f64,
    band_gain: f64,
    wet_gain: f64,
    pub room_change: Option<f64>,
    pub fade: Option<[usize; 2]>,
    edits: Vec<(usize, Vec<u8>, Vec<u8>)>,
    edit_step: u32,
}

impl Request {
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        Self::decode_seated(bytes, 0.)
    }

    pub fn decode_seated(bytes: &[u8], angle: f64) -> Result<Self, &'static str> {
        let mut input = Reader(
            bytes
                .strip_prefix(b"CP01")
                .ok_or("invalid production packet")?,
        );
        let frames = input.word()? as usize;
        Self::check_frames(frames)?;
        let voice_length = input.word()? as usize;
        let band_length = input.word()? as usize;
        let mut state = [0; 624];
        for word in &mut state {
            *word = input.word()?;
        }
        let mut request = Self::mixer(frames, state, &mut input)?;
        request.voice = input.read(voice_length)?.to_vec();
        let band = input.read(band_length)?;
        if !input.0.is_empty() {
            if input.read(4)? != b"EDIT" {
                return Err("unexpected data after production");
            }
            request.edit_step = input.word()?;
            let count = input.word()?;
            for _ in 0..count {
                let line = input.word()? as usize;
                let saved = input.word()? as usize;
                let controls = input.word()? as usize;
                request.edits.push((
                    line,
                    input.read(saved)?.to_vec(),
                    input.read(controls)?.to_vec(),
                ));
            }
            if !input.0.is_empty() {
                return Err("unexpected data after production edits");
            }
        }
        request.add_player(band, angle)?;
        Ok(request)
    }

    fn check_frames(frames: usize) -> Result<(), &'static str> {
        if !(RATE / 10..=concert_instruments::MAX_FRAMES).contains(&frames) {
            return Err("invalid production duration");
        }
        Ok(())
    }

    fn mixer(
        frames: usize,
        state: [u32; 624],
        input: &mut Reader<'_>,
    ) -> Result<Self, &'static str> {
        let voice_filters = input.filters()?;
        let ess_filter = input.filters()?;
        let presence = input.filters()?;
        let band_filter = input.filters()?;
        let weighting = input.filters()?;
        let master_tone = input.filters()?;
        let oversample = [input.values()?, input.values()?, input.values()?];
        let voice_position = input.values()?;
        let band_position = input.values()?;
        let voice_send = input.values()?;
        let band_send = input.values()?;
        let [band_gain, recording_gain, target] = input.values()?;
        Ok(Self {
            frames,
            voice: Vec::new(),
            lead: Direction::default(),
            players: Vec::new(),
            backing: Vec::new(),
            random: Random::new(state, 624, None),
            voice_filters,
            ess_filter,
            presence,
            band_filter,
            weighting,
            master_tone,
            oversample,
            voice_position,
            voice_send,
            harp: Stage {
                position: band_position,
                send: band_send,
                width: 1.15,
                gain: band_gain,
                recording_gain,
            },
            target,
            band_gain: 1.,
            wet_gain: 1.,
            room_change: None,
            fade: None,
            edits: Vec::new(),
            edit_step: 2,
        })
    }

    pub fn set_trims(&mut self, band_db: f64, wet_db: f64) -> Result<(), &'static str> {
        let band = dynamics::db(band_db);
        let wet = dynamics::db(wet_db);
        // Mixing uses f64, but the master rounds its input to f32.
        if [band, wet, band * wet]
            .iter()
            .any(|&gain| !(gain as f32).is_finite())
        {
            return Err("mix.band_db or mix.wet_db exceeds the gain range");
        }
        self.band_gain = band;
        self.wet_gain = wet;
        Ok(())
    }

    // Use the same playback gain for ducking and mixing. Keep the recorded
    // stage intact so a subsequent remix always starts from the dry take.
    fn playback_gain(&self, track: &Track) -> f64 {
        track.stage.gain
            * if track.kind == TrackKind::Backing {
                1.
            } else {
                self.band_gain
            }
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    pub fn add_backing(
        &mut self,
        packet: Vec<u8>,
        angle: f64,
        level: f64,
        windows: Option<Vec<[f64; 2]>>,
    ) -> Result<(), &'static str> {
        if !(-90.0..=90.).contains(&angle) {
            return Err("invalid stage angle");
        }
        self.backing.push(Backing {
            packet,
            angle,
            level,
            windows,
        });
        Ok(())
    }

    pub fn direct_player(
        &mut self,
        index: usize,
        direction: Direction,
    ) -> Result<(), &'static str> {
        self.players
            .get_mut(index)
            .ok_or("missing instrumentalist")?
            .direction = direction;
        Ok(())
    }

    pub fn add_player(&mut self, bytes: &[u8], angle: f64) -> Result<(), &'static str> {
        if !(-90.0..=90.).contains(&angle) {
            return Err("invalid stage angle");
        }
        let parts = if let Some(section) = bytes.strip_prefix(b"SEC1") {
            let mut reader = Reader(section);
            let mut parts = Vec::new();
            while !reader.0.is_empty() {
                let start = reader.word()? as usize;
                let len = reader.word()? as usize;
                let part = concert_instruments::Request::decode(reader.read(len)?)?;
                if part.family() != Family::Bowed || start >= self.frames {
                    return Err("invalid string section");
                }
                parts.push((start, part));
            }
            parts
        } else {
            vec![(0, concert_instruments::Request::decode(bytes)?)]
        };
        let (_, instrument) = parts.first().ok_or("empty string section")?;
        // The planner adds global effects last. A lone pipe player shares
        // the other stem with them before recording gain and dither.
        if instrument.is_footfalls()
            && let [player] = self.players.as_mut_slice()
            && player.parts[0].1.family() == Family::Other
            && player.direction.offset == 0
            && player.direction.level.is_none()
        {
            player.parts.extend(parts);
            return Ok(());
        }
        let stage = match instrument.family() {
            Family::Other => Stage {
                position: [6.6, 12., 1.5],
                send: [0.30, 0.80],
                gain: 0.55,
                recording_gain: 0.10,
                width: 1.1,
            },
            Family::Whistle => Stage {
                position: [5.6, 9., 1.6],
                send: [0.80, 0.85],
                gain: 0.86,
                recording_gain: 0.11,
                width: 1.,
            },
            Family::Bodhran => Stage {
                position: [5.1, 7., 1.],
                send: [0.30, 0.32],
                gain: 0.62,
                recording_gain: 0.19,
                width: 1.,
            },
            Family::Bowed => Stage {
                position: [5., 9.6, 1.2],
                send: [0.90, 0.78],
                gain: 0.46,
                recording_gain: 0.30,
                width: 1.,
            },
            Family::Guitar => Stage {
                position: [2.9, 7.2, 1.2],
                send: [0.35, 0.35],
                gain: 0.75,
                recording_gain: 0.34,
                width: 1.,
            },
            Family::Harp => self.harp,
        };
        self.players.push(Player {
            direction: Direction::default(),
            parts,
            stage,
            angle,
        });
        Ok(())
    }

    pub fn render(&self) -> Stereo {
        self.try_render()
            .expect("invalid voice in production packet")
    }

    pub fn write_wav(
        &self,
        mut output: impl std::io::Write,
    ) -> Result<(), Box<dyn std::error::Error>> {
        output.write_all(&self.master_wav(self.try_render()?))?;
        output.flush()?;
        Ok(())
    }

    fn master_wav(&self, mut channels: Stereo) -> Vec<u8> {
        dither(&mut channels, 1.0, &mut self.random.clone());
        wav([&channels[0], &channels[1]], 1.)
    }

    fn voice_target_lufs(&self) -> f64 {
        self.lead.level.unwrap_or(-18.)
    }

    pub fn record(&self, voice_angle: f64, room: bool) -> Result<Recording, &'static str> {
        let (lead, tracks) = self.stems()?;
        let voice = mono_wav(&lead);
        self.finish(lead, voice, tracks, voice_angle, room)
    }

    /// The dry files are already quantised and levelled. Never dither them twice.
    pub fn for_remix(
        model: &[u8],
        seed: u32,
        frames: usize,
        level: Option<f64>,
    ) -> Result<Self, &'static str> {
        Self::check_frames(frames)?;
        let mut mixer = Self::mixer(frames, Random::seed_state(seed), &mut Reader(model))?;
        mixer.lead.level = level;
        Ok(mixer)
    }

    pub fn remix(
        &self,
        voice: Vec<u8>,
        tracks: Vec<Track>,
        voice_angle: f64,
        room: bool,
    ) -> Result<Recording, &'static str> {
        let frames = self.frames;
        for track in &tracks {
            wav_pcm(&track.audio, frames, 2)?;
        }
        let lead = wav_pcm(&voice, frames, 1)?
            .chunks_exact(2)
            .map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])) / 32768.)
            .collect();
        self.finish(lead, voice, tracks, voice_angle, room)
    }

    fn finish(
        &self,
        lead: Vec<f64>,
        voice: Vec<u8>,
        tracks: Vec<Track>,
        voice_angle: f64,
        room: bool,
    ) -> Result<Recording, &'static str> {
        let mix = self.master_wav(self.mix(lead, &tracks, voice_angle, room)?);
        Ok(Recording {
            sample_rate: RATE,
            frames: self.frames,
            voice,
            stems: tracks,
            room,
            target_lufs: self.target,
            voice_angle,
            voice_position: self.voice_position,
            voice_send: self.voice_send,
            voice_target_lufs: self.voice_target_lufs(),
            mix,
        })
    }

    pub fn try_render(&self) -> Result<Stereo, &'static str> {
        self.render_seated(0., true)
    }

    /// Voice angle in degrees. Room returns retain their original positions.
    pub fn render_seated(&self, voice_angle: f64, room: bool) -> Result<Stereo, &'static str> {
        let (lead, band) = self.stems()?;
        self.mix(lead, &band, voice_angle, room)
    }

    fn vocal(&self, packet: &[u8], edits: &[StemEdit<'_>]) -> Result<Vec<f64>, &'static str> {
        let mut voice = render_stem_edited(packet, edits, self.edit_step)?;
        if voice.first != 0 || voice.samples.len() < self.frames {
            return Err("stem does not match the production clock");
        }
        voice.samples.truncate(self.frames);
        Ok(voice.samples)
    }

    fn track(
        &self,
        mut stem: Stereo,
        stage: Stage,
        angle: f64,
        kind: TrackKind,
    ) -> Result<Track, &'static str> {
        if stem.iter().any(|c| c.len() != self.frames) {
            return Err("stem does not match the production clock");
        }
        dither(&mut stem, stage.recording_gain, &mut self.random.clone());
        Ok(Track {
            audio: wav([&stem[0], &stem[1]], 1.),
            stage,
            angle,
            kind,
        })
    }

    fn stems(&self) -> Result<(Vec<f64>, Vec<Track>), &'static str> {
        let edits: Vec<_> = self
            .edits
            .iter()
            .map(|(line, saved, controls)| StemEdit {
                line: *line,
                saved,
                controls,
            })
            .collect();
        let voice = self.vocal(&self.voice, &edits)?;
        let gain = if let Some(level) = self.lead.level {
            let (gain, headroom) = dynamics::recording_gain(
                std::slice::from_ref(&voice),
                &self.weighting,
                level,
                self.lead.windows.as_deref(),
                false,
            )?;
            gain * headroom
        } else {
            let peak = voice.iter().map(|x| x.abs()).fold(0.0, f64::max);
            dynamics::db(-3.) / if peak == 0.0 { 1.0 } else { peak }
        };
        let lead: Vec<_> = voice
            .iter()
            .map(|&x| ((x * gain).clamp(-1.0, 1.0) * 32767.0).trunc() / 32768.0)
            .collect();
        let mut band = Vec::with_capacity(self.players.len() + self.backing.len());
        for player in &self.players {
            let mut stem = if let [(0, part)] = player.parts.as_slice() {
                part.render()
            } else {
                let mut sum: Stereo = std::array::from_fn(|_| vec![0.; self.frames]);
                for (start, part) in &player.parts {
                    for (channel, samples) in sum.iter_mut().zip(part.render()) {
                        add(&mut channel[*start..], &samples, 1.);
                    }
                }
                sum
            };
            let mut stage = player.stage;
            let direction = &player.direction;
            direction.shift(&mut stem);
            if let Some(level) = direction.level {
                let (gain, headroom) = dynamics::recording_gain(
                    &stem,
                    &self.weighting,
                    level,
                    direction.windows.as_deref(),
                    false,
                )?;
                stage.recording_gain = gain * headroom;
                stage.gain /= headroom;
            }
            band.push(self.track(
                stem,
                stage,
                player.angle,
                if player.parts[0].1.family() == Family::Other {
                    TrackKind::Distant
                } else {
                    TrackKind::Instrument
                },
            )?);
        }
        for singer in &self.backing {
            let mut mono = self.vocal(&singer.packet, &[])?;
            let (gain, headroom) = dynamics::recording_gain(
                std::slice::from_ref(&mono),
                &self.weighting,
                singer.level,
                singer.windows.as_deref(),
                true,
            )?;
            for sample in &mut mono {
                *sample *= gain;
            }
            let stage = Stage {
                position: backing_position(singer.angle),
                send: [0.42; 2],
                width: 1.,
                gain: 1. / headroom,
                recording_gain: headroom,
            };
            band.push(self.track(
                [mono.clone(), mono],
                stage,
                singer.angle,
                TrackKind::Backing,
            )?);
        }
        Ok((lead, band))
    }

    // Plan on the whole take so look-ahead, levels and the gain followers
    // never restart at a block boundary. Only the ducking curve survives.
    fn balance(&self, lead: &mut [f64], stems: &[Track]) -> Vec<f64> {
        // One detector for the combined accompaniment, before seating.
        let mut band_presence = vec![0.; self.frames];
        for player in stems {
            let gain = self.playback_gain(player) * CENTRE_GAIN / 32768.;
            for (out, [l, r]) in band_presence
                .iter_mut()
                .zip(pcm(&player.audio[WAV_HEADER..]))
            {
                *out += gain * (l + r);
            }
        }
        filter(&mut band_presence, &self.presence);

        filter(
            lead,
            <&[Filter; 2]>::try_from(&self.voice_filters[..2]).unwrap(),
        );
        let mut weighted = lead.to_vec();
        filter(&mut weighted, &self.weighting);
        filter(
            lead,
            <&[Filter; 3]>::try_from(&self.voice_filters[2..]).unwrap(),
        );
        let mut sibilant = lead.to_vec();
        filter(&mut sibilant, &self.ess_filter);
        let mut voice_presence = lead.to_vec();
        filter(&mut voice_presence, &self.presence);
        let [voice, deess, duck] = gains(
            lead,
            &sibilant,
            &weighted,
            &voice_presence,
            &band_presence,
            self.voice_target_lufs(),
        );

        let removed: Vec<_> = deess.iter().map(|v| 1.0 - v).collect();
        apply(&mut sibilant, &removed, removed[0]);
        for (v, s) in lead.iter_mut().zip(sibilant) {
            *v -= s;
        }
        apply(lead, &voice, voice[0]);
        duck
    }

    fn mix(
        &self,
        mut lead: Vec<f64>,
        stems: &[Track],
        voice_angle: f64,
        room: bool,
    ) -> Result<Stereo, &'static str> {
        if !(-90.0..=90.).contains(&voice_angle) {
            return Err("invalid stage angle");
        }
        let pan = |angle: f64| {
            let pan = angle.to_radians().sin();
            [(1. - pan).sqrt(), (1. + pan).sqrt()]
        };
        let vocal = pan(voice_angle);
        let duck = self.balance(&mut lead, stems);
        let silence = || std::array::from_fn(|_| vec![0.; self.frames]);
        let mut mix = silence();
        if room && let Some(onset) = self.room_change {
            change_room(&mut mix, &lead, onset);
        }
        let mut sends = room.then(silence);
        for (i, channel) in mix.iter_mut().enumerate() {
            add(channel, &lead, CENTRE_GAIN * vocal[i]);
        }
        if let Some(sends) = &mut sends {
            let [early, late] = self
                .voice_send
                .map(|gain| gain * self.wet_gain * CENTRE_GAIN);
            for channel in sends {
                add(channel, &lead, late);
            }
            for (index, block) in lead.chunks(SEGMENT).enumerate() {
                let reflections = reflect(block.to_vec(), reflection(self.voice_position, 0.014));
                for (channel, samples) in mix.iter_mut().zip(reflections) {
                    add(&mut channel[index * SEGMENT..], &samples, early);
                }
            }
        }
        drop(lead);
        for player in stems {
            let stage = player.stage;
            let [early, late] = stage.send.map(|gain| gain * self.wet_gain);
            let gain = self.playback_gain(player) / 32768.0;
            let mut history = [[[0.; 2]; 1]; 2];
            for (index, block) in player.audio[WAV_HEADER..].chunks(SEGMENT * 4).enumerate() {
                let start = index * SEGMENT;
                let control = start / B;
                let mut band: Stereo = std::array::from_fn(|_| Vec::with_capacity(block.len() / 4));
                for [l, r] in pcm(block) {
                    let (p, q) = (l * gain, r * gain);
                    band[0].push(0.5 * ((p + q) + stage.width * (p - q)));
                    band[1].push(0.5 * ((p + q) - stage.width * (p - q)));
                }
                for (channel, state) in band.iter_mut().zip(&mut history) {
                    dynamics::filter_from(channel, &self.band_filter, state);
                    apply(channel, &duck[control..], duck[control.saturating_sub(1)]);
                }
                let distant = player.kind == TrackKind::Distant;
                let band_reflections = room.then(|| {
                    let mono: Vec<_> = band[0]
                        .iter()
                        .zip(&band[1])
                        .map(|(p, q)| 0.5 * (p + q))
                        .collect();
                    let mut settings = reflection(stage.position, 0.);
                    if distant {
                        settings.order = 1;
                    }
                    reflect(mono, settings)
                });
                if player.angle != 0. {
                    let [gl, gr] = pan(player.angle);
                    let side = gl.min(gr);
                    let [l, r] = &mut band;
                    for (p, q) in l.iter_mut().zip(r) {
                        let mid = *p + *q;
                        let difference = side * (*p - *q);
                        *p = 0.5 * (gl * mid + difference);
                        *q = 0.5 * (gr * mid - difference);
                    }
                }

                for (i, channel) in mix.iter_mut().enumerate() {
                    add(
                        &mut channel[start..],
                        &band[i],
                        if distant { 0.30 } else { 1. },
                    );
                    if let (Some(reflections), Some(sends)) = (&band_reflections, &mut sends) {
                        add(&mut channel[start..], &reflections[i], early);
                        add(&mut sends[i][start..], &band[i], late);
                    }
                }
            }
        }
        if let Some(sends) = sends {
            let tail = late_owned(
                sends,
                &Late {
                    t60: 1.95,
                    t60_high: 0.80,
                    cutoff: 2600.0,
                    pre_delay: 0.025,
                    tail: 0., // The performance clock already includes the outro.
                    low_cut: 170.0,
                    size: 1.0,
                },
            );
            for (channel, tail) in mix.iter_mut().zip(tail) {
                add(channel, &tail, 1.0);
            }
        }
        for channel in &mut mix {
            f32_round(channel);
        }
        master(
            &mut mix,
            &self.master_tone,
            &self.weighting,
            &self.oversample,
            self.target,
            self.fade,
        );
        Ok(mix)
    }
}

pub fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// Layer two moving doubles and a longer room over the lead. Read the original
// take so the delays and modulation stay continuous across segment boundaries.
fn change_room(mix: &mut Stereo, lead: &[f64], onset: f64) {
    let sr = RATE as f64;
    let start = ((onset * sr) as usize / B) * B;
    if start >= lead.len() {
        return;
    }
    let mut send = Vec::with_capacity(lead.len() - start);
    for (block, samples) in lead[start..].chunks(B).enumerate() {
        let frame = start + block * B;
        let ramp = smooth((frame as f64 / sr - onset) / 1.5);
        send.extend(samples.iter().map(|v| v * ramp * 0.55));
        for (base, depth, rate, phase, pan) in [
            (0.0125, 0.0011, 0.31, 0., [0.85, 0.35]),
            (0.0178, 0.0014, 0.23, 2.1, [0.35, 0.85]),
        ] {
            let omega = std::f64::consts::TAU * rate / sr;
            for i in frame..frame + samples.len() {
                let pos = i as f64 - sr * (base + depth * (omega * i as f64 + phase).sin());
                if pos < 0. {
                    continue;
                }
                let j = pos as usize;
                let v = lead[j] + (lead[j + 1] - lead[j]) * pos.fract();
                for (channel, gain) in mix.iter_mut().zip(pan) {
                    channel[i] += v * ramp * 0.50 * gain;
                }
            }
        }
    }
    let tail = late_owned(
        [send.clone(), send],
        &Late {
            t60: 4.6,
            t60_high: 2.,
            cutoff: 2900.,
            pre_delay: 0.045,
            tail: 0.,
            low_cut: 170.,
            size: 1.15,
        },
    );
    for (channel, reverb) in mix.iter_mut().zip(tail) {
        add(&mut channel[start..], &reverb, CENTRE_GAIN);
    }
}

fn pcm(bytes: &[u8]) -> impl Iterator<Item = [f64; 2]> + '_ {
    bytes.chunks_exact(4).map(|frame| {
        std::array::from_fn(|i| f64::from(i16::from_le_bytes([frame[2 * i], frame[2 * i + 1]])))
    })
}

// Carry the delayed paths and their filter decay into the next block.
// The longest wall path including pre-delay is under 4,400 frames.
fn reflect(mut mono: Vec<f64>, settings: Early) -> Stereo {
    mono.resize(mono.len() + 8192, 0.);
    early(&mono, &settings)
}

fn reflection(source: [f64; 3], pre_delay: f64) -> Early {
    Early {
        source,
        listener: [4.0, 4.4, 1.5],
        absorb: 0.22,
        order: 2,
        max_delay: 0.085,
        pre_delay,
    }
}

fn add(target: &mut [f64], samples: &[f64], gain: f64) {
    for (out, x) in target.iter_mut().zip(samples) {
        *out += x * gain;
    }
}

/// Round and dither in the same block and channel order as Concert's PCM writer.
pub fn dither(channels: &mut Stereo, gain: f64, random: &mut Random) {
    let scale = gain * 32767.0;
    for start in (0..channels[0].len()).step_by(1 << 18) {
        for channel in channels.iter_mut() {
            let end = (start + (1 << 18)).min(channel.len());
            for x in &mut channel[start..end] {
                if *x != 0.0 {
                    *x = (*x * scale + (random.uniform() - random.uniform()) * 0.5 + 0.5)
                        .floor()
                        .clamp(-32768.0, 32767.0);
                }
            }
        }
    }
}
