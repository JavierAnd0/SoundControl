use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Band center frequencies (Hz).
pub const EQ_BAND_FREQS: [f64; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_BAND_LABELS: [&str; 10] = [
    "32Hz", "64Hz", "125Hz", "250Hz", "500Hz", "1kHz", "2kHz", "4kHz", "8kHz", "16kHz",
];

/// Q divisor of the constant-Q bandpasses: alpha = sin(w0) / 2.8
pub const EQ_Q_DIVISOR: f64 = 2.8;

/// EQ gain limits (dB).
pub const EQ_MIN_DB: f32 = -12.0;
pub const EQ_MAX_DB: f32 = 12.0;

/// Volume Overdrive limiter constants.
#[allow(dead_code)] // only checked against mechanics.json; the limiter uses instant attack
pub const OVERDRIVE_LIMITER_ATTACK_S: f32 = 0.025;
pub const OVERDRIVE_LIMITER_RELEASE_S: f32 = 0.100;
pub const OVERDRIVE_SAFETY_CEILING: f32 = 0.995;

/// Level meter constants.
pub const METER_FALLOFF_DB_PER_SEC: f32 = 20.0;
pub const METER_EXP_SLOPE: f64 = 0.044775648578359813;
pub const METER_EXP_SCALE: f64 = 1.007570579766528;
pub const METER_EXP_OFFSET: f64 = -0.014587645157888678;
pub const DEFAULT_SAMPLE_RATE: f64 = 44100.0;

/// Magic Boost (lookahead compressor) constants.
pub const COMPRESSOR_LOOKAHEAD_FRAMES: usize = 512;
pub const COMPRESSOR_ATTACK_RATE: f32 = 0.015;
pub const COMPRESSOR_RELEASE_RATE: f32 = 5e-7;
pub const COMPRESSOR_MAX_GAIN: f32 = 100.0;
pub const COMPRESSOR_THRESHOLD_FLOOR: f32 = 0.9;
pub const COMPRESSOR_SPEED_MIN: f32 = 0.005;
pub const COMPRESSOR_ACCEL_MAX: f32 = 200.0;
pub const COMPRESSOR_ACCEL_STEP: f32 = 0.1;
pub const COMPRESSOR_ACCEL_DROP: f32 = 5.0;
pub const COMPRESSOR_OUTPUT_OFFSET: f32 = -0.15;
pub const COMPRESSOR_BRICKWALL: f32 = 0.9999999;

#[derive(Clone, Debug)]
pub struct EqPreset {
    pub name: &'static str,
    pub bands_db: [f32; 10],
}

/// The 23 factory 10-Band EQ presets.
pub const FACTORY_EQ_PRESETS: [EqPreset; 23] = [
    EqPreset { name: "Flat (Off)", bands_db: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] },
    EqPreset { name: "Acoustic", bands_db: [5.0, 4.9, 3.95, 1.05, 2.15, 1.75, 3.5, 4.09, 3.55, 2.15] },
    EqPreset { name: "Wireless Buds", bands_db: [1.98, 2.46, 1.43, 0.0, 0.0, 0.0, 1.18, 1.99, 3.0, 3.04] },
    EqPreset { name: "Bass Booster", bands_db: [5.5, 4.25, 3.5, 2.5, 1.25, 0.0, 0.0, 0.0, 0.0, 0.0] },
    EqPreset { name: "Bass Reducer", bands_db: [-5.5, -4.25, -3.5, -2.5, -1.25, 0.0, 0.0, 0.0, 0.0, 0.0] },
    EqPreset { name: "Classical", bands_db: [4.75, 3.75, 3.0, 2.5, -1.5, -1.5, 0.0, 2.25, 3.25, 3.75] },
    EqPreset { name: "Dance", bands_db: [3.57, 6.55, 4.99, 0.0, 1.92, 3.65, 5.15, 4.54, 3.59, 0.0] },
    EqPreset { name: "Deep", bands_db: [4.95, 3.55, 1.75, 1.0, 2.85, 2.5, 1.45, -2.15, -3.55, -4.6] },
    EqPreset { name: "Electronic", bands_db: [4.25, 3.8, 1.2, 0.0, -2.15, 2.25, 0.85, 1.25, 3.95, 4.8] },
    EqPreset { name: "Hip-Hop", bands_db: [5.0, 4.25, 1.5, 3.0, -1.0, -1.0, 1.5, -0.5, 2.0, 3.0] },
    EqPreset { name: "Jazz", bands_db: [4.0, 3.0, 1.5, 2.25, -1.5, -1.5, 0.0, 1.5, 3.0, 3.75] },
    EqPreset { name: "Latin", bands_db: [4.5, 3.0, 0.0, 0.0, -1.5, -1.5, -1.5, 0.0, 3.0, 4.5] },
    EqPreset { name: "Loudness", bands_db: [6.0, 4.0, 0.0, 0.0, -2.0, 0.0, -1.0, -5.0, 5.0, 1.0] },
    EqPreset { name: "Lounge", bands_db: [-3.0, -1.5, -0.5, 1.5, 4.0, 2.5, 0.0, -1.5, 2.0, 1.0] },
    EqPreset { name: "Piano", bands_db: [3.0, 2.0, 0.0, 2.5, 3.0, 1.5, 3.5, 4.5, 3.0, 3.5] },
    EqPreset { name: "Pop", bands_db: [-1.5, -1.0, 0.0, 2.0, 4.0, 4.0, 2.0, 0.0, -1.0, -1.5] },
    EqPreset { name: "R&B", bands_db: [2.62, 6.92, 5.65, 1.33, -2.19, -1.5, 2.32, 2.65, 3.0, 3.75] },
    EqPreset { name: "Rock", bands_db: [5.0, 4.0, 3.0, 1.5, -0.5, -1.0, 0.5, 2.5, 3.5, 4.5] },
    EqPreset { name: "Small Speakers", bands_db: [5.5, 4.25, 3.5, 2.5, 1.25, 0.0, -1.25, -2.5, -3.5, -4.25] },
    EqPreset { name: "Spoken Word", bands_db: [-3.46, -0.47, 0.0, 0.69, 3.46, 4.61, 4.84, 4.28, 2.54, 0.0] },
    EqPreset { name: "Treble Booster", bands_db: [0.0, 0.0, 0.0, 0.0, 0.0, 1.25, 2.5, 3.5, 4.25, 5.5] },
    EqPreset { name: "Treble Reducer", bands_db: [0.0, 0.0, 0.0, 0.0, 0.0, -1.25, -2.5, -3.5, -4.25, -5.5] },
    EqPreset { name: "Vocal Booster", bands_db: [-1.5, -3.0, -3.0, 1.5, 3.75, 3.75, 3.0, 1.5, 0.0, -1.5] },
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum FilterKind {
    LowShelf,
    Peaking,
    HighShelf,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ParametricBand {
    pub enabled: bool,
    pub kind: FilterKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HeadphoneProfile {
    pub name: String,
    pub category: String,
    pub preamp_db: f32,
    pub bands: Vec<ParametricBand>,
}

/// AutoEq's headphone corrections, converted by `scripts/fetch_autoeq.py` (empty until it is run).
const AUTOEQ_TSV: &str = include_str!("../data/headphones.tsv");

/// One line of data/headphones.tsv: `name<TAB>category<TAB>preamp<TAB>PK 1928 3.5 1.28|LSC 105 6.4 0.7`.
pub fn parse_autoeq_line(line: &str) -> Option<HeadphoneProfile> {
    let mut cols = line.split('\t');
    let (name, category, preamp, filters) = (cols.next()?, cols.next()?, cols.next()?, cols.next()?);
    let mut bands = Vec::new();
    for f in filters.split('|').filter(|f| !f.trim().is_empty()) {
        let p: Vec<&str> = f.split_whitespace().collect();
        let [kind, hz, db, q] = p[..] else { return None };
        let kind = match kind {
            "PK" => FilterKind::Peaking,
            "LSC" | "LS" => FilterKind::LowShelf,
            "HSC" | "HS" => FilterKind::HighShelf,
            _ => return None,
        };
        bands.push(ParametricBand { enabled: true, kind, freq_hz: hz.parse().ok()?, gain_db: db.parse().ok()?, q: q.parse().ok()? });
    }
    Some(HeadphoneProfile { name: name.to_string(), category: category.to_string(), preamp_db: preamp.parse().ok()?, bands })
}

/// The built-in profiles, then every AutoEq profile.
pub fn all_headphone_profiles() -> Vec<HeadphoneProfile> {
    let mut v = builtin_headphone_profiles();
    v.extend(AUTOEQ_TSV.lines().filter(|l| !l.starts_with('#')).filter_map(parse_autoeq_line));
    v
}

pub fn builtin_headphone_profiles() -> Vec<HeadphoneProfile> {
    vec![
        HeadphoneProfile {
            name: "Flat Studio Reference".into(),
            category: "Reference".into(),
            preamp_db: 0.0,
            bands: vec![],
        },
        HeadphoneProfile {
            name: "Open-Back Reference Over-Ear".into(),
            category: "Over-Ear".into(),
            preamp_db: -4.2,
            bands: vec![
                ParametricBand { enabled: true, kind: FilterKind::LowShelf, freq_hz: 105.0, gain_db: 4.5, q: 0.71 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 220.0, gain_db: -1.8, q: 1.2 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 3100.0, gain_db: -1.5, q: 2.0 },
                ParametricBand { enabled: true, kind: FilterKind::HighShelf, freq_hz: 8500.0, gain_db: 1.8, q: 0.71 },
            ],
        },
        HeadphoneProfile {
            name: "Closed-Back Studio Monitor".into(),
            category: "Over-Ear".into(),
            preamp_db: -3.5,
            bands: vec![
                ParametricBand { enabled: true, kind: FilterKind::LowShelf, freq_hz: 90.0, gain_db: -2.2, q: 0.70 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 400.0, gain_db: 1.6, q: 1.4 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 5800.0, gain_db: -3.4, q: 3.1 },
                ParametricBand { enabled: true, kind: FilterKind::HighShelf, freq_hz: 10000.0, gain_db: 1.2, q: 0.71 },
            ],
        },
        HeadphoneProfile {
            name: "Compact Wireless In-Ear".into(),
            category: "In-Ear".into(),
            preamp_db: -2.5,
            bands: vec![
                ParametricBand { enabled: true, kind: FilterKind::LowShelf, freq_hz: 105.0, gain_db: 1.8, q: 0.70 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 185.0, gain_db: -1.4, q: 1.35 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 1680.0, gain_db: -1.1, q: 1.8 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 7150.0, gain_db: 2.2, q: 1.4 },
                ParametricBand { enabled: true, kind: FilterKind::HighShelf, freq_hz: 10000.0, gain_db: -1.2, q: 0.70 },
            ],
        },
        HeadphoneProfile {
            name: "Noise-Canceling Travel Over-Ear".into(),
            category: "Over-Ear".into(),
            preamp_db: -3.0,
            bands: vec![
                ParametricBand { enabled: true, kind: FilterKind::LowShelf, freq_hz: 110.0, gain_db: -3.6, q: 0.70 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 310.0, gain_db: -2.0, q: 1.1 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 2400.0, gain_db: 2.8, q: 1.5 },
                ParametricBand { enabled: true, kind: FilterKind::HighShelf, freq_hz: 9000.0, gain_db: 2.1, q: 0.71 },
            ],
        },
        HeadphoneProfile {
            name: "Warm Consumer Earbuds".into(),
            category: "In-Ear".into(),
            preamp_db: -2.0,
            bands: vec![
                ParametricBand { enabled: true, kind: FilterKind::LowShelf, freq_hz: 120.0, gain_db: -2.5, q: 0.71 },
                ParametricBand { enabled: true, kind: FilterKind::Peaking, freq_hz: 2800.0, gain_db: 2.0, q: 1.6 },
                ParametricBand { enabled: true, kind: FilterKind::HighShelf, freq_hz: 8000.0, gain_db: 1.5, q: 0.71 },
            ],
        },
    ]
}

/// Convert a dB peak value to a normalized 0..1 meter position (perceptual curve).
pub fn db_to_meter(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    let val = (db as f64 * METER_EXP_SLOPE).exp() * METER_EXP_SCALE + METER_EXP_OFFSET;
    (val as f32).clamp(0.0, 1.0)
}

pub fn linear_to_db(amp: f32) -> f32 {
    if amp <= 1e-6 {
        -120.0
    } else {
        20.0 * amp.log10()
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Direct Form II Transposed biquad filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            ..Default::default()
        }
    }

    /// Constant-Q bandpass filter: alpha = sin(2*pi*fc/fs) / 2.8.
    pub fn constant_q_bandpass(fc: f64, sample_rate: f64) -> Self {
        if fc >= sample_rate * 0.5 {
            return Self::default();
        }
        let w0 = 2.0 * PI * fc / sample_rate;
        let alpha = w0.sin() / EQ_Q_DIVISOR;
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Standard RBJ Audio EQ Cookbook parametric filters for AutoEq Headphone EQ.
    pub fn from_parametric(band: &ParametricBand, sample_rate: f64) -> Self {
        if !band.enabled || band.gain_db.abs() < 0.01 || band.freq_hz as f64 >= sample_rate * 0.49 {
            return Self::bypass();
        }
        let a = 10.0_f64.powf(band.gain_db as f64 / 40.0);
        let w0 = 2.0 * PI * band.freq_hz as f64 / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let q = (band.q as f64).max(0.1);
        let alpha = sin_w0 / (2.0 * q);

        let (b0, b1, b2, a0, a1, a2) = match band.kind {
            FilterKind::Peaking => (
                1.0 + alpha * a,
                -2.0 * cos_w0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w0,
                1.0 - alpha / a,
            ),
            FilterKind::LowShelf => {
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
            FilterKind::HighShelf => {
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
        };

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Real-time stereo 10-band equalizer: a bank of parallel constant-Q bandpasses.
pub struct TenBandEqDsp {
    left: [Biquad; 10],
    right: [Biquad; 10],
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

impl TenBandEqDsp {
    pub fn new(sample_rate: f64) -> Self {
        let mut left = [Biquad::default(); 10];
        let mut right = [Biquad::default(); 10];
        for i in 0..10 {
            let bp = Biquad::constant_q_bandpass(EQ_BAND_FREQS[i], sample_rate);
            left[i] = bp;
            right[i] = bp;
        }
        Self {
            left,
            right,
            preamp_db: 0.0,
            bands_db: [0.0; 10],
        }
    }

    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        let preamp = db_to_linear(self.preamp_db) as f64;
        let xl = l as f64 * preamp;
        let xr = r as f64 * preamp;
        let mut yl = xl;
        let mut yr = xr;
        for i in 0..10 {
            let db = self.bands_db[i].clamp(EQ_MIN_DB, EQ_MAX_DB);
            // Scale 1.0 so a band at +N dB measures +N dB at its center (0.75 gave +10.2 dB for +12).
            let delta = 10.0_f64.powf(db as f64 / 20.0) - 1.0;
            yl += self.left[i].process(xl) * delta;
            yr += self.right[i].process(xr) * delta;
        }
        (yl as f32, yr as f32)
    }
}

/// Real-time peak limiter + Volume Overdrive.
pub struct OverdriveLimiterDsp {
    sample_rate: f32,
    envelope: f32,
    smoothed_gain: f32,
}

impl OverdriveLimiterDsp {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            envelope: 0.0,
            smoothed_gain: 1.0,
        }
    }

    pub fn process_stereo(&mut self, l: f32, r: f32, target_gain: f32) -> (f32, f32) {
        let smooth_coeff = 1.0 - (-1.0 / (0.015 * self.sample_rate)).exp();
        self.smoothed_gain += (target_gain - self.smoothed_gain) * smooth_coeff;

        let gain = self.smoothed_gain.max(0.0);
        if gain <= 1.0 {
            return (l * gain, r * gain);
        }

        // Limiter threshold = 1.0 / overdrive_gain, attack = 25ms, release = 100ms, ceiling = 0.995
        let threshold = 1.0 / gain;
        let peak = l.abs().max(r.abs());
        let release_coeff = 1.0 - (-1.0 / (OVERDRIVE_LIMITER_RELEASE_S * self.sample_rate)).exp();
        // Instant attack: the envelope never sits below the peak, so the gain cut always lands before the ceiling clamp.
        // shortcut: no 25 ms lookahead (OVERDRIVE_LIMITER_ATTACK_S), so transients get a hard gain step; add a delay line if that is audible.
        if peak > self.envelope {
            self.envelope = peak;
        } else {
            self.envelope += (peak - self.envelope) * release_coeff;
        }

        let reduction = if self.envelope > threshold {
            threshold / self.envelope
        } else {
            1.0
        };
        let effective = gain * reduction * OVERDRIVE_SAFETY_CEILING;
        (
            (l * effective).clamp(-OVERDRIVE_SAFETY_CEILING, OVERDRIVE_SAFETY_CEILING),
            (r * effective).clamp(-OVERDRIVE_SAFETY_CEILING, OVERDRIVE_SAFETY_CEILING),
        )
    }
}

/// 512-frame lookahead dynamic compressor (Magic Boost).
pub struct MagicBoostDsp {
    sr_scale: f32,
    gain: f32,
    release_accel: f32,
    push_current: f32,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    write_idx: usize,
}

impl MagicBoostDsp {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr_scale: (DEFAULT_SAMPLE_RATE as f32) / sample_rate.max(8000.0),
            gain: 1.0,
            release_accel: 1.0,
            push_current: 0.0,
            delay_l: vec![0.0; COMPRESSOR_LOOKAHEAD_FRAMES],
            delay_r: vec![0.0; COMPRESSOR_LOOKAHEAD_FRAMES],
            write_idx: 0,
        }
    }

    pub fn process_stereo(&mut self, l: f32, r: f32, enabled: bool) -> (f32, f32) {
        let target_push = if enabled { 1.0_f32 } else { 0.0_f32 };
        // Smooth push transition per sample
        let push_step = 0.01_f32 * self.sr_scale * 0.02;
        if (target_push - self.push_current).abs() <= push_step {
            self.push_current = target_push;
        } else if target_push > self.push_current {
            self.push_current += push_step;
        } else {
            self.push_current -= push_step;
        }

        // Write incoming lookahead sample and read 512-frame delayed sample
        let dl = self.delay_l[self.write_idx];
        let dr = self.delay_r[self.write_idx];
        self.delay_l[self.write_idx] = l;
        self.delay_r[self.write_idx] = r;
        self.write_idx = (self.write_idx + 1) % COMPRESSOR_LOOKAHEAD_FRAMES;

        if self.push_current <= 0.0001 {
            self.gain = 1.0;
            self.release_accel = 1.0;
            return (dl, dr);
        }

        // threshold = max(0.9, 1.0 - push_current); speed = 0.5 -> divisor 0.5
        let threshold = (1.0 - self.push_current).max(COMPRESSOR_THRESHOLD_FLOOR);
        let speed_divisor = (1.0_f32 - 0.5_f32).clamp(COMPRESSOR_SPEED_MIN, 1.0);
        let ahead_peak = l.abs().max(r.abs()) * self.gain;

        if ahead_peak > threshold {
            let att = self.sr_scale * COMPRESSOR_ATTACK_RATE * self.gain.max(1.0);
            self.gain = (self.gain - att).max(0.05);
            if self.release_accel > 1.0 {
                self.release_accel = (self.release_accel - COMPRESSOR_ACCEL_DROP).max(1.0);
            }
        } else {
            let silence_scale = if l.abs().max(r.abs()) < 1e-6 {
                0.01_f32
            } else {
                1.0_f32
            };
            let rel = (self.sr_scale * COMPRESSOR_RELEASE_RATE / speed_divisor)
                * self.release_accel
                * silence_scale;
            self.gain = (self.gain + rel).min(COMPRESSOR_MAX_GAIN);
            if self.release_accel < COMPRESSOR_ACCEL_MAX {
                self.release_accel = (self.release_accel + COMPRESSOR_ACCEL_STEP).min(COMPRESSOR_ACCEL_MAX);
            }
        }

        // Output mix: y = (x_delayed + x_delayed * (gain - 0.15)) * 0.5 * makeup
        let mix_gain = (1.0 + (self.gain + COMPRESSOR_OUTPUT_OFFSET)) * 0.5;
        let out_l = (dl * mix_gain).clamp(-COMPRESSOR_BRICKWALL, COMPRESSOR_BRICKWALL);
        let out_r = (dr * mix_gain).clamp(-COMPRESSOR_BRICKWALL, COMPRESSOR_BRICKWALL);
        (out_l, out_r)
    }
}

/// Apply stereo balance in range [-1.0, +1.0].
/// The Output effect chain: EQ → Headphone EQ → Magic Boost → overdrive limiter → balance.
/// Shared by the test-tone Monitor and the system audio tap, so both sound the same.
pub struct EffectChain {
    sample_rate: f64,
    eq: TenBandEqDsp,
    limiter: OverdriveLimiterDsp,
    boost: MagicBoostDsp,
    hpeq_l: Vec<Biquad>,
    hpeq_r: Vec<Biquad>,
    last_hpeq_name: String,
}

impl EffectChain {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            eq: TenBandEqDsp::new(sample_rate),
            limiter: OverdriveLimiterDsp::new(sample_rate as f32),
            boost: MagicBoostDsp::new(sample_rate as f32),
            hpeq_l: vec![],
            hpeq_r: vec![],
            last_hpeq_name: String::new(),
        }
    }

    /// Once per buffer: take the EQ gains and rebuild the Headphone EQ filters if the profile changed.
    pub fn prepare(&mut self, p: &crate::audio_mac::MonitorDspParams) {
        self.eq.preamp_db = p.eq_preamp_db;
        self.eq.bands_db = p.eq_bands_db;
        let desired = p.hpeq_profile.as_ref().map(|p| p.name.as_str()).unwrap_or("");
        if desired != self.last_hpeq_name {
            self.last_hpeq_name = desired.to_string();
            self.hpeq_l.clear();
            self.hpeq_r.clear();
            if let Some(prof) = &p.hpeq_profile {
                for b in &prof.bands {
                    let bq = Biquad::from_parametric(b, self.sample_rate);
                    self.hpeq_l.push(bq);
                    self.hpeq_r.push(bq);
                }
            }
        }
    }

    pub fn process(&mut self, mut l: f32, mut r: f32, p: &crate::audio_mac::MonitorDspParams) -> (f32, f32) {
        if p.eq_enabled {
            (l, r) = self.eq.process_stereo(l, r);
        }
        if p.hpeq_enabled {
            if let Some(prof) = &p.hpeq_profile {
                let pre = db_to_linear(prof.preamp_db) as f64;
                let (mut dl, mut dr) = (l as f64 * pre, r as f64 * pre);
                for (bl, br) in self.hpeq_l.iter_mut().zip(self.hpeq_r.iter_mut()) {
                    dl = bl.process(dl);
                    dr = br.process(dr);
                }
                (l, r) = (dl as f32, dr as f32);
            }
        }
        (l, r) = self.boost.process_stereo(l, r, p.magic_boost);
        (l, r) = self.limiter.process_stereo(l, r, p.volume);
        apply_balance(l, r, p.balance)
    }
}

pub fn apply_balance(l: f32, r: f32, balance: f32) -> (f32, f32) {
    let b = balance.clamp(-1.0, 1.0);
    let lg = if b > 0.0 { 1.0 - b } else { 1.0 };
    let rg = if b < 0.0 { 1.0 + b } else { 1.0 };
    (l * lg, r * rg)
}

/// Live perceptual level meter with a 20 dB/s falloff and peak hold.
#[derive(Clone, Debug)]
pub struct MeterState {
    pub db_left: f32,
    pub db_right: f32,
    pub peak_db: f32,
    pub peak_hold_secs: f32,
    pub clipped: bool,
}

impl Default for MeterState {
    fn default() -> Self {
        Self {
            db_left: -120.0,
            db_right: -120.0,
            peak_db: -120.0,
            peak_hold_secs: 0.0,
            clipped: false,
        }
    }
}

impl MeterState {
    pub fn update(&mut self, inst_l: f32, inst_r: f32, dt: f32) {
        let in_db_l = linear_to_db(inst_l.abs());
        let in_db_r = linear_to_db(inst_r.abs());
        let fall = METER_FALLOFF_DB_PER_SEC * dt;

        self.db_left = if in_db_l > self.db_left {
            in_db_l
        } else {
            (self.db_left - fall).max(-120.0)
        };
        self.db_right = if in_db_r > self.db_right {
            in_db_r
        } else {
            (self.db_right - fall).max(-120.0)
        };

        let stereo_max = self.db_left.max(self.db_right);
        if stereo_max >= self.peak_db {
            self.peak_db = stereo_max;
            self.peak_hold_secs = 0.75;
        } else if self.peak_hold_secs > 0.0 {
            self.peak_hold_secs = (self.peak_hold_secs - dt).max(0.0);
        } else {
            self.peak_db = (self.peak_db - fall * 0.85).max(-120.0);
        }

        self.clipped = inst_l.abs() >= 0.99 || inst_r.abs() >= 0.99;
    }

    pub fn normalized_level(&self) -> f32 {
        db_to_meter(self.db_left.max(self.db_right))
    }

    pub fn normalized_peak(&self) -> f32 {
        db_to_meter(self.peak_db)
    }
}

#[cfg(test)]
#[path = "dsp_tests.rs"]
mod tests;
