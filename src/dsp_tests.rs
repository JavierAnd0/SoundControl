//! Runtime measurements of the DSP against app/mechanics.json.
//! Run: cargo test --release -- --nocapture
use super::*;

const SR: f64 = DEFAULT_SAMPLE_RATE;

fn sheet() -> serde_json::Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/mechanics.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(name: &str) -> f64 {
    sheet()["values"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == name)
        .unwrap_or_else(|| panic!("missing in mechanics.json: {name}"))["value"]
        .as_f64()
        .unwrap()
}

fn sine(freq: f64, amp: f64, n: usize) -> impl Iterator<Item = f32> {
    (0..n).map(move |i| (amp * (2.0 * PI * freq * i as f64 / SR).sin()) as f32)
}

/// Peak of the output after skipping `settle` samples.
fn peak_after(out: &[f32], settle: usize) -> f32 {
    out[settle..].iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn code_constants_match_sheet() {
    let freqs: Vec<f64> = sheet()["values"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "eq band frequencies")
        .unwrap()["value"]
        .as_str()
        .unwrap()
        .split(',')
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(freqs, EQ_BAND_FREQS);
    assert_eq!(num("eq band count") as usize, EQ_BAND_FREQS.len());
    assert_eq!(num("eq factory preset count") as usize, FACTORY_EQ_PRESETS.len());
    for p in &FACTORY_EQ_PRESETS {
        assert!(p.bands_db.iter().all(|b| b.abs() <= EQ_MAX_DB), "{} leaves the EQ's range", p.name);
    }
    for name in ["Flat", "Laptop Speakers"] {
        assert!(FACTORY_EQ_PRESETS.iter().any(|p| p.name == name), "the UI starts from {name}");
    }
    let pairs: [(&str, f64); 18] = [
        ("eq bandpass q divisor", EQ_Q_DIVISOR),
        ("eq min gain", EQ_MIN_DB as f64),
        ("eq max gain", EQ_MAX_DB as f64),
        ("overdrive limiter attack", OVERDRIVE_LIMITER_ATTACK_S as f64),
        ("overdrive limiter release", OVERDRIVE_LIMITER_RELEASE_S as f64),
        ("overdrive safety ceiling", OVERDRIVE_SAFETY_CEILING as f64),
        ("compressor lookahead frames", COMPRESSOR_LOOKAHEAD_FRAMES as f64),
        ("compressor attack rate", COMPRESSOR_ATTACK_RATE as f64),
        ("compressor release rate", COMPRESSOR_RELEASE_RATE as f64),
        ("compressor max gain", COMPRESSOR_MAX_GAIN as f64),
        ("compressor threshold floor", COMPRESSOR_THRESHOLD_FLOOR as f64),
        ("compressor output mix offset", COMPRESSOR_OUTPUT_OFFSET as f64),
        ("compressor release accel max", COMPRESSOR_ACCEL_MAX as f64),
        ("meter falloff rate", METER_FALLOFF_DB_PER_SEC as f64),
        ("meter exp slope", METER_EXP_SLOPE),
        ("meter exp scale", METER_EXP_SCALE),
        ("meter exp offset", METER_EXP_OFFSET),
        ("default sample rate", DEFAULT_SAMPLE_RATE),
    ];
    for (name, code) in pairs {
        let s = num(name);
        assert!((s - code).abs() <= s.abs() * 1e-6, "{name}: sheet {s} vs code {code}");
    }
}

/// Measured gain (dB) of the 10-band EQ for a sine at `freq`.
fn eq_gain_db(bands: [f32; 10], freq: f64) -> f64 {
    let mut eq = TenBandEqDsp::new(SR);
    eq.bands_db = bands;
    let out: Vec<f32> = sine(freq, 0.1, SR as usize).map(|x| eq.process_stereo(x, x).0).collect();
    20.0 * (peak_after(&out, SR as usize / 2) as f64 / 0.1).log10()
}

#[test]
fn eq_flat_is_transparent() {
    for f in EQ_BAND_FREQS {
        let g = eq_gain_db([0.0; 10], f);
        assert!(g.abs() < 0.05, "flat EQ at {f} Hz: {g:.2} dB");
    }
}

#[test]
fn eq_band_at_max_reaches_sheet_gain_at_its_center() {
    let max = num("eq max gain");
    let mut worst = 0.0_f64;
    for (i, f) in EQ_BAND_FREQS.iter().enumerate() {
        let mut bands = [0.0; 10];
        bands[i] = max as f32;
        let g = eq_gain_db(bands, *f);
        println!("band {f:>6} Hz set to +{max} dB -> measured {g:+.2} dB");
        worst = worst.max((g - max).abs());
    }
    println!("all bands +{max} dB, 1 kHz -> {:+.2} dB (bands overlap)", eq_gain_db([max as f32; 10], 1000.0));
    assert!(worst < 1.0, "a band set to +{max} dB misses it by up to {worst:.2} dB");
}

#[test]
fn overdrive_gains_quiet_signal_and_respects_ceiling() {
    let mult = num("overdrive max multiplier") as f32;
    let ceiling = num("overdrive safety ceiling") as f32;
    let n = SR as usize * 2;

    // Quiet: full multiplier, scaled by the ceiling.
    let mut lim = OverdriveLimiterDsp::new(SR as f32);
    let out: Vec<f32> = sine(1000.0, 0.05, n).map(|x| lim.process_stereo(x, x, mult).0).collect();
    let g = peak_after(&out, n / 2) / 0.05;
    println!("overdrive {mult}x on -26 dBFS sine: measured {g:.3}x");
    assert!((g - mult * ceiling).abs() < 0.02, "quiet gain {g}");

    // Loud: never above the ceiling, at any point.
    let mut lim = OverdriveLimiterDsp::new(SR as f32);
    let input: Vec<f32> = sine(1000.0, 0.8, n).collect();
    let out: Vec<f32> = input.iter().map(|&x| lim.process_stereo(x, x, mult).0).collect();
    assert!(peak_after(&out, 0) <= ceiling + 1e-6);
    // A limiter should lower the gain, not flatten the peaks: in steady state y/x stays the same across the cycle.
    let ratios: Vec<f32> = input[n / 4..].iter().zip(&out[n / 4..]).filter(|(x, _)| x.abs() > 0.1).map(|(x, y)| y / x).collect();
    let spread = ratios.iter().cloned().fold(f32::MIN, f32::max) / ratios.iter().cloned().fold(f32::MAX, f32::min);
    println!("overdrive {mult}x on -2 dBFS sine: peak {:.4}, gain spread over a cycle {:.2}%", peak_after(&out, 0), (spread - 1.0) * 100.0);
    assert!(spread < 1.02, "waveform distorted: gain varies {:.1}% within a cycle", (spread - 1.0) * 100.0);
}

#[test]
fn overdrive_limiter_release_matches_sheet() {
    let release = num("overdrive limiter release");
    let mut lim = OverdriveLimiterDsp::new(SR as f32);
    for x in sine(1000.0, 0.8, SR as usize) {
        lim.process_stereo(x, x, 4.0);
    }
    // After the loud burst, time until a quiet signal is back within 1 dB of full gain.
    let target = 0.05 * 4.0 * OVERDRIVE_SAFETY_CEILING * 10f32.powf(-1.0 / 20.0);
    let mut recovered = None;
    for (i, x) in sine(1000.0, 0.05, SR as usize * 2).enumerate() {
        let y = lim.process_stereo(x, x, 4.0).0.abs();
        if y >= target {
            recovered = Some(i as f64 / SR);
            break;
        }
    }
    let t = recovered.expect("never recovered");
    println!("limiter recovery to -1 dB: {:.0} ms (release constant {:.0} ms)", t * 1e3, release * 1e3);
    // Gain is back once the envelope falls from 0.8 to threshold/0.891 = 0.28: ln(0.8/0.28) ≈ 1.05 time constants.
    let expected = release * (0.8f64 / (0.25 / 0.891)).ln();
    assert!((t - expected).abs() < expected * 0.5, "recovery {t:.3} s, expected ~{expected:.3} s");
}

#[test]
fn magic_boost_latency_is_lookahead() {
    let mut mb = MagicBoostDsp::new(SR as f32);
    let mut first = None;
    for i in 0..2048 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        if mb.process_stereo(x, x, false).0 != 0.0 && first.is_none() {
            first = Some(i);
        }
    }
    assert_eq!(first, Some(num("compressor lookahead frames") as usize));
}

#[test]
fn magic_boost_raises_quiet_audio_without_clipping() {
    let max_gain = num("compressor max gain") as f32;
    let secs = 10;
    let mut mb = MagicBoostDsp::new(SR as f32);
    let out: Vec<f32> = sine(1000.0, 0.05, SR as usize * secs).map(|x| mb.process_stereo(x, x, true).0).collect();
    let s = SR as usize;
    for t in [0, 1, 3, 9] {
        let p = out[t * s..(t + 1) * s].iter().fold(0f32, |m, x| m.max(x.abs()));
        println!("magic boost, -26 dBFS sine, second {t}: output gain {:+.1} dB", 20.0 * (p / 0.05).log10());
    }
    let p = peak_after(&out, 0);
    assert!(p < 1.0, "clipped: {p}");
    assert!(p / 0.05 <= max_gain);
    assert!(peak_after(&out, out.len() - s) > 0.05 * 1.5, "quiet audio was not boosted");

    // Loud audio after the boost has built up must not overshoot.
    let out: Vec<f32> = sine(1000.0, 0.9, s).map(|x| mb.process_stereo(x, x, true).0).collect();
    println!("magic boost, sudden -1 dBFS sine: peak {:.4}", peak_after(&out, 0));
    assert!(peak_after(&out, 0) <= COMPRESSOR_BRICKWALL);
}

#[test]
fn meter_falls_at_sheet_rate() {
    let rate = num("meter falloff rate") as f32;
    let mut m = MeterState::default();
    m.update(1.0, 1.0, 1.0 / 60.0);
    for _ in 0..60 {
        m.update(0.0, 0.0, 1.0 / 60.0);
    }
    assert!((m.db_left + rate).abs() < 0.01, "after 1 s: {} dB", m.db_left);
    assert!((db_to_meter(0.0) - 0.993).abs() < 0.001);
    assert_eq!(db_to_meter(-200.0), 0.0);
}

#[test]
fn balance_extremes_silence_one_side() {
    let (lo, hi) = (num("balance min") as f32, num("balance max") as f32);
    assert_eq!(apply_balance(1.0, 1.0, lo), (1.0, 0.0));
    assert_eq!(apply_balance(1.0, 1.0, hi), (0.0, 1.0));
    assert_eq!(apply_balance(1.0, 1.0, 0.0), (1.0, 1.0));
}

#[test]
fn effect_chain_with_nothing_on_is_transparent() {
    // The system tap runs real audio through this chain: with every effect off it must not color it.
    let p = crate::audio_mac::MonitorDspParams { volume: 1.0, ..Default::default() };
    let mut chain = EffectChain::new(48_000.0);
    chain.prepare(&p);
    // Magic Boost's lookahead delays the signal by a fixed 512 frames even when it is off.
    let x = |i: usize| 0.3 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin();
    let mut worst: f32 = 0.0;
    for i in 0..48_000 {
        let (l, r) = chain.process(x(i), -x(i), &p);
        if i > 4_800 {
            let d = x(i - COMPRESSOR_LOOKAHEAD_FRAMES);
            worst = worst.max((l - d).abs()).max((r + d).abs());
        }
    }
    assert!(worst < 1e-3, "chain changed the signal by {worst}");
}

#[test]
fn autoeq_line_becomes_a_profile() {
    // Sennheiser HD 800 (oratory1990), first three filters of AutoEq's ParametricEQ.txt.
    let p = parse_autoeq_line("Sennheiser HD 800\toratory1990 over-ear\t-6.1\tLSC 105 6.4 0.70|PK 1928 3.5 1.28|HSC 10000 -4.2 0.70").unwrap();
    assert_eq!((p.name.as_str(), p.preamp_db, p.bands.len()), ("Sennheiser HD 800", -6.1, 3));
    assert_eq!(p.bands[0].kind, FilterKind::LowShelf);
    assert_eq!((p.bands[1].freq_hz, p.bands[1].gain_db, p.bands[1].q), (1928.0, 3.5, 1.28));
    assert_eq!(p.bands[2].kind, FilterKind::HighShelf);
    assert!(parse_autoeq_line("broken\tline").is_none());
}

#[test]
fn every_autoeq_line_parses() {
    let lines: Vec<&str> = AUTOEQ_TSV.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).collect();
    let bad: Vec<&&str> = lines.iter().filter(|l| parse_autoeq_line(l).is_none()).take(3).collect();
    assert!(bad.is_empty(), "unreadable lines: {bad:?}");
    let t = std::time::Instant::now();
    let all = all_headphone_profiles();
    assert_eq!(all.len(), builtin_headphone_profiles().len() + lines.len());
    // Loaded when the app starts: keep it well under a frame.
    assert!(t.elapsed().as_millis() < 50, "loading took {:?}", t.elapsed());
}
