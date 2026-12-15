//! Colored noise. Endel's version is fully decorrelated between ears (L/R correlation ≈ 0),
//! steady (~1.3 dB short-term variation) and, at the center of its pad, darker than brown noise.

use clap::ValueEnum;

use crate::dsp::*;
use crate::engine::{Generator, Status};
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum NoiseColor {
    Deep,
    Brown,
    Pink,
    Grey,
    White,
    Blue,
    Violet,
    Green,
}

impl NoiseColor {
    /// Position on the dark→bright continuum the arrow keys move along (None = off-continuum color).
    pub fn position(self) -> Option<f32> {
        match self {
            NoiseColor::Deep => Some(0.0),
            NoiseColor::Brown => Some(0.2),
            NoiseColor::Pink => Some(0.4),
            NoiseColor::Grey => Some(0.6),
            NoiseColor::White => Some(0.8),
            NoiseColor::Blue => Some(1.0),
            NoiseColor::Violet | NoiseColor::Green => None,
        }
    }
}

const CONTINUUM: [&str; 6] = ["deep", "brown", "pink", "grey", "white", "blue"];
const CTRL: u32 = 64;
const TARGET_RMS: f32 = 0.068;

struct Chan {
    w: Noise,
    pink: Pink,
    brown: Brown,
    deep: Svf,
    grey_lo: Biquad,
    grey_hi: Biquad,
    green: Svf,
    prev_p: f32,
    prev_w: f32,
}

impl Chan {
    fn new(sr: f32, seed: u32) -> Self {
        let mut grey_lo = Biquad::default();
        grey_lo.set_low_shelf(250.0, 6.0, sr);
        let mut grey_hi = Biquad::default();
        grey_hi.set_high_shelf((sr * 0.45).min(6000.0), 4.0, sr);
        Chan {
            w: Noise::new(seed),
            pink: Pink::default(),
            brown: Brown::default(),
            deep: Svf::new(1000.0, 0.7, sr),
            grey_lo,
            grey_hi,
            green: Svf::new(500.0, 0.5, sr),
            prev_p: 0.0,
            prev_w: 0.0,
        }
    }

    #[inline]
    fn tick(&mut self) -> [f32; 8] {
        let w = self.w.white();
        self.filter(w)
    }

    /// Deep, brown, pink, grey, white, blue, violet, green from one common input.
    #[inline]
    fn filter(&mut self, w: f32) -> [f32; 8] {
        let p = self.pink.tick(w);
        let b = self.brown.tick(w);
        let d = self.deep.lp(b);
        let g = self.grey_hi.tick(self.grey_lo.tick(p));
        let blue = p - self.prev_p;
        self.prev_p = p;
        let violet = w - self.prev_w;
        self.prev_w = w;
        let green = self.green.bp(p);
        [d, b, p, g, w, blue, violet, green]
    }
}

/// The colors share a white-noise source. Match both their K-weighted power
/// and the power of blends between adjacent colors before playback starts.
struct Calibration {
    gains: [f32; 8],
    correlation: [f32; 5],
}

impl Calibration {
    fn new(sr: f32, seed: u32) -> Self {
        // Keep Deep at its original level for this seed and sample rate.
        let mut reference = Chan::new(sr, seed);
        let n = sr as usize;
        for _ in 0..n / 2 {
            reference.tick();
        }
        let mut sum = 0.0;
        for _ in 0..n {
            let sample = reference.tick()[0] as f64;
            sum += sample * sample;
        }
        let deep_gain = TARGET_RMS / (sum / n as f64).sqrt() as f32;

        // For white input, the dot product of two impulse responses gives
        // their covariance up to a common scale. No random measurement error.
        let mut channel = Chan::new(sr, seed);
        const SHELF_Q: f32 = 0.707_175_25;
        let mut shelf = [Svf::new(1_681.974_5, SHELF_Q, sr); 8];
        let mut high_pass = [Svf::new(38.135_47, 0.500_327, sr); 8];
        let mut power = [0.0_f64; 8];
        let mut cross = [0.0_f64; 5];
        // Allow the slowest pink noise pole and the 38 Hz filter to decay.
        for t in 0..8192.max(n / 16) {
            let samples = channel.filter(if t == 0 { 1.0 } else { 0.0 });
            let mut previous = 0.0;
            for (i, sample) in samples.into_iter().enumerate() {
                // BS.1770 K-weighting, used for measurement only. The relative
                // gains don't depend on the high-pass stage's overall scale.
                let s = shelf[i].tick(sample);
                let boosted = s.lp + 1.258_721 * s.bp / SHELF_Q + 1.584_864_7 * s.hp;
                let weighted = high_pass[i].tick(boosted).hp as f64;
                power[i] += weighted * weighted;
                if (1..CONTINUUM.len()).contains(&i) {
                    cross[i - 1] += previous * weighted;
                }
                previous = weighted;
            }
        }
        let gains = std::array::from_fn(|i| deep_gain * (power[0] / power[i]).sqrt() as f32);
        let correlation = std::array::from_fn(|i| (cross[i] / (power[i] * power[i + 1]).sqrt()) as f32);
        Self { gains, correlation }
    }

    fn blend(&self, color: NoiseColor, x: f32) -> (usize, f32, f32) {
        match color {
            NoiseColor::Violet => return (6, self.gains[6], 0.0),
            NoiseColor::Green => return (6, 0.0, self.gains[7]),
            _ => {}
        }
        let pos = x.clamp(0.0, 1.0) * 5.0;
        let i = (pos.floor() as usize).min(4);
        let b = pos - i as f32;
        let a = 1.0 - b;
        let norm = (a * a + b * b + 2.0 * self.correlation[i] * a * b).sqrt();
        (i, a * self.gains[i] / norm, b * self.gains[i + 1] / norm)
    }
}

pub struct NoiseGen {
    color: NoiseColor,
    pos: Smooth,
    y: Smooth,
    x_target: f32,
    ch: [Chan; 2],
    calibration: Calibration,
    blend: (usize, f32, f32),
    lfo: [f32; 3],
    lfo_inc: [f32; 3],
    mod_gain: [f32; 2],
    master: Ramp,
    ctrl: u32,
}

impl NoiseGen {
    pub fn new(sr: f32, seed: u64, color: NoiseColor, x: f32, y: f32) -> Self {
        let mut rng = Rng::new(seed);
        let s = rng.next_u64();
        let calibration = Calibration::new(sr, s as u32 | 1);
        let pos = color.position().map(|_| x).unwrap_or(0.0);
        let ctrl_rate = sr / CTRL as f32;
        let mut n = NoiseGen {
            color,
            pos: Smooth::new(pos, 0.8, ctrl_rate),
            y: Smooth::new(y, 1.0, ctrl_rate),
            x_target: x,
            ch: [Chan::new(sr, s as u32 | 1), Chan::new(sr, (s >> 32) as u32 | 1)],
            blend: calibration.blend(color, pos),
            calibration,
            lfo: [rng.f32(), rng.f32(), rng.f32()],
            lfo_inc: [
                CTRL as f32 / (sr * rng.range(14.0, 22.0)),
                CTRL as f32 / (sr * rng.range(17.0, 27.0)),
                CTRL as f32 / (sr * rng.range(40.0, 70.0)),
            ],
            mod_gain: [1.0, 1.0],
            master: Ramp::new(0.0),
            ctrl: 0,
        };
        n.master.go(1.0, 4.0, sr);
        n
    }

    fn control(&mut self) {
        self.blend = self.calibration.blend(self.color, self.pos.next());
        let y = self.y.next();
        let depth = 0.4 + 2.6 * y;
        for i in 0..3 {
            self.lfo[i] = wrap(self.lfo[i] + self.lfo_inc[i]);
        }
        let swell = sine(self.lfo[2]) * depth * 0.5;
        self.mod_gain[0] = db(sine(self.lfo[0]) * depth + swell);
        self.mod_gain[1] = db(sine(self.lfo[1]) * depth + swell);
    }

    fn color_name(&self) -> &'static str {
        match self.color.position() {
            Some(_) => CONTINUUM[(self.pos.value * 5.0).round().clamp(0.0, 5.0) as usize],
            None => match self.color {
                NoiseColor::Violet => "violet",
                _ => "green",
            },
        }
    }
}

impl Generator for NoiseGen {
    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            if self.ctrl == 0 {
                self.control();
            }
            self.ctrl = (self.ctrl + 1) % CTRL;
            let g = self.master.next();
            let (i, gain_a, gain_b) = self.blend;
            for (c, out) in [a, b].into_iter().enumerate() {
                let s = self.ch[c].tick();
                let v = s[i] * gain_a + s[i + 1] * gain_b;
                *out = v * self.mod_gain[c] * g;
            }
        }
    }

    fn tune(&mut self, x: f32, y: f32) {
        self.x_target = x.clamp(0.0, 1.0);
        if self.color.position().is_some() {
            self.pos.set(self.x_target);
        }
        self.y.set(y.clamp(0.0, 1.0));
    }

    fn status(&self, st: &mut Status) {
        st.mode = "noise";
        st.key = "";
        st.root = "";
        st.section = self.color_name();
        st.beat = "";
        st.phase = "";
        st.bpm = 0.0;
        st.x = self.x_target;
        st.y = self.y.target;
        st.x_labels = ("Dark", "Bright");
        st.y_labels = ("Still", "Moving");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent 48 kHz reference filters from ITU-R BS.1770, Annex 1.
    // All excerpts are stationary, so relative K-weighted energy is sufficient.
    fn weighted_level(color: NoiseColor, x: f32) -> f64 {
        let mut noise = NoiseGen::new(48_000.0, 11, color, x, 0.0);
        let (mut l, mut r) = (vec![0.0; 480_000], vec![0.0; 480_000]);
        noise.render(&mut l, &mut r);
        let mut energy = 0.0;
        for channel in [l, r] {
            let (mut x1, mut x2, mut y1, mut y2, mut z1, mut z2) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            for sample in &channel[240_000..] {
                let x = *sample as f64;
                let y = 1.535124860 * x - 2.691696189 * x1 + 1.198392811 * x2 + 1.690659293 * y1 - 0.732480774 * y2;
                let z = y - 2.0 * y1 + y2 + 1.990047455 * z1 - 0.990072250 * z2;
                energy += z * z;
                (x2, x1, y2, y1, z2, z1) = (x1, x, y1, y, z1, z);
            }
        }
        10.0 * (energy / 240_000.0).log10() - 0.691
    }

    #[test]
    fn bright_colors_stay_close_to_deep_noise_in_loudness() {
        let deep = weighted_level(NoiseColor::Deep, 0.0);
        // The existing deep preset measures -29.8 LUFS at the default session gain of 0.8.
        let at_default_volume = deep + 20.0 * 0.8_f64.log10();
        assert!((at_default_volume + 29.8).abs() < 0.2, "deep {at_default_volume} LUFS");
        for &color in NoiseColor::value_variants() {
            let level = weighted_level(color, color.position().unwrap_or(0.5));
            assert!((level - deep).abs() < 0.8, "{color:?} {level} vs deep {deep} LUFS");
        }
    }

    #[test]
    fn crossfades_do_not_dip_between_adjacent_colors() {
        for i in 0..5 {
            let level = |offset| weighted_level(NoiseColor::Deep, (i as f32 + offset) / 5.0);
            let dip = (level(0.0) + level(1.0)) / 2.0 - level(0.5);
            assert!(dip.abs() < 0.25, "color pair {i} dipped by {dip} LU");
        }
    }

    #[test]
    fn grey_noise_is_audible_at_low_sample_rates() {
        let mut noise = NoiseGen::new(8_000.0, 2, NoiseColor::Grey, 0.6, 0.5);
        let (mut l, mut r) = (vec![0.0; 48_000], vec![0.0; 48_000]);
        noise.render(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|s| s.is_finite() && s.abs() < 1.0));
        assert!(l[32_000..].iter().any(|s| s.abs() > 0.01));
    }
}
