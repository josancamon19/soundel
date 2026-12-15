//! Psychedelic line art behind Claudia and the panel, after Endel's animations: thin glowing
//! geometry on black that moves with the music you hear. Each kind of section has a scene: a
//! grid of mirrored glyphs blinking on the drum hits (like Endel's Focus visual), braided waves
//! where the beat drops out, and rings of sound rolling out of her on the groove. Colors drift through
//! holographic neon like her dress, every kick sends a ripple out from where she dances,
//! Fluid ↔ Structured bends the grid and Easy ↔ Intense dims or brightens it all.

use std::f32::consts::TAU;

use crate::engine::Status;
use crate::pixels::Pixels;

/// Seconds for a scene to cross-fade into the next.
const CROSSFADE: f64 = 1.5;
/// Let the pattern emerge while the soundscape opens.
const FADE_IN: f64 = 1.4;
const G: i32 = 8;
/// A front travels just over two pixels per frame at 120 BPM and 30 Hz.
const RIPPLE: f32 = 34.0;
const RING: f32 = 11.0;
/// Leave the terminal's own background showing between the lines.
const BLACK: f32 = 0.065;

type Light = [f32; 3];

const WHITE: Light = [1.0, 1.0, 1.0];
/// Pink through violet, cyan, mint and amber.
const NEON: [Light; 5] =
    [[1.0, 0.27, 0.65], [0.55, 0.32, 1.0], [0.14, 0.82, 1.0], [0.24, 1.0, 0.72], [1.0, 0.68, 0.28]];

#[derive(Clone, Copy)]
enum Shape {
    Square,
    Diamond,
    Bars,
    Star,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scene {
    Grid,
    Waves,
    Rings,
}

fn scene(st: &Status) -> Scene {
    match (st.arrangement(), st.section) {
        ("focus", "pulse" | "arpeggios") | ("study", "beat") => Scene::Grid,
        ("focus", "groove") | ("deep", _) => Scene::Rings,
        _ => Scene::Waves,
    }
}

/// Where each soundscape sits on the hue circle (0 pink, 0.2 violet, 0.4 cyan, 0.6 mint,
/// 0.8 gold); noise takes the color of its name.
fn hue(st: &Status) -> f32 {
    match (st.mode, st.section) {
        ("relax", _) => 0.45,
        ("study", _) => 0.85,
        ("deep", _) => 0.25,
        ("tones", _) => 0.7,
        ("binaural", _) => 0.3,
        ("noise", "deep" | "brown") => 0.8,
        ("noise", "pink") => 0.0,
        ("noise", "blue") => 0.4,
        ("noise", "violet") => 0.2,
        ("noise", "green") => 0.6,
        ("noise", _) => 0.35,
        _ => 0.05,
    }
}

/// The panel in pixels: its size, where Claudia dances, and where the text sits (the visuals
/// fade out around it so it stays readable).
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub w: usize,
    pub h: usize,
    pub stage: (f32, f32),
    pub text: Rect,
}

/// A box of pixels, edges included.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}

pub struct Visuals {
    /// Preserve the old drum pattern and tempo while its last ripples travel off screen.
    last: Option<(Status, f64)>,
    leaving: Option<(Status, f64, f64)>,
    /// Animation seconds, excluding time spent paused.
    clock: f64,
    last_t: Option<f64>,
    /// Pause fade progress, from playing (0) to fully dimmed (1).
    hush: f32,
    hue: f32,
}

impl Visuals {
    pub fn new() -> Self {
        Visuals { last: None, leaving: None, clock: 0.0, last_t: None, hush: 0.0, hue: 0.0 }
    }

    pub fn frozen(&self) -> bool {
        self.hush == 1.0
    }

    /// The picture for the audible snapshot at beat position `beats`, `t` seconds after opening.
    pub fn render(&mut self, st: &Status, mut beats: f64, t: f64, layout: &Layout) -> Pixels {
        if st.mode.is_empty() || st.finished {
            return Pixels::new(layout.w, layout.h);
        }
        // While fully dimmed the UI reuses the last picture. Discard the elapsed
        // pause on the first frame back so neither the scene nor its fade jumps.
        let resuming = !st.paused && self.last.is_some_and(|(s, _)| s.paused);
        let dt = if resuming { 0.0 } else { (t - self.last_t.unwrap_or(0.0)).max(0.0) };
        self.last_t = Some(t);
        let run = if st.paused { 0.0 } else { dt };
        self.clock += run;
        let mut st = *st;
        if let Some((prev, pos)) = self.last {
            if st.paused {
                beats = pos;
            }
            // Deep's groove and breakdown share a scene but have different pulse trains.
            if prev.arrangement() != st.arrangement() || (prev.section != st.section && st.mode != "noise") {
                self.leaving = Some((prev, pos + run * prev.bpm as f64 / 60.0, self.clock));
            }
            // Ease the tunepad, including color changes across the pink/red seam.
            let a = 1.0 - (-6.0 * run as f32).exp();
            st.x = prev.x + a * (st.x - prev.x);
            st.y = prev.y + a * (st.y - prev.y);
            self.hue += a * ((hue(&st) - self.hue + 0.5).rem_euclid(1.0) - 0.5);
        } else {
            self.hue = hue(&st);
        }
        self.last = Some((st, beats));

        self.hush = (self.hush + dt as f32 * if st.paused { 2.5 } else { -1.25 }).clamp(0.0, 1.0);
        let fade = smooth((self.clock / FADE_IN) as f32) * st.fade_out;
        let level = (0.78 + 0.44 * st.y) * (1.0 - 0.6 * smooth(self.hush)) * fade;
        if level < 0.001 {
            return Pixels::new(layout.w, layout.h);
        }

        let mut f = Frame {
            w: layout.w,
            h: layout.h,
            light: vec![[0.0; 3]; layout.w * layout.h],
            hue: self.hue + 0.065 * (self.clock as f32 * TAU / 90.0).sin(),
            fluid: (1.0 - 2.0 * st.x).clamp(0.0, 1.0),
            stage: layout.stage,
            clock: self.clock as f32,
        };
        let mut a = 1.0;
        if let Some((prev, pos, at)) = self.leaving {
            let age = self.clock - at;
            a = smooth((age / CROSSFADE) as f32);
            if age >= CROSSFADE {
                self.leaving = None;
            } else {
                f.draw(&prev, pos + age * prev.bpm as f64 / 60.0, level * (1.0 - a));
            }
        }
        f.draw(&st, beats, level * a);
        f.pixels(layout.text)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Kick,
    Snap,
    Hat,
}

/// Events are evaluated at playback time so skipped frames never slow down the music.
struct Music {
    pos: f64,
    groove: f32,
    /// Age in beats, newest first. Keep enough history for a wide terminal.
    kicks: [f32; 4],
    snap: f32,
    /// Shorter-lived glyphs, identified by the 16th note that spawned them.
    hits: Vec<(f32, i64, Hit)>,
}

impl Music {
    fn new(st: &Status, beats: f64) -> Self {
        let groove = if st.bpm > 0.0 { st.groove.clamp(0.0, 1.0) } else { 0.0 };
        let mut m = Music { pos: beats, groove, kicks: [f32::INFINITY; 4], snap: f32::INFINITY, hits: vec![] };
        if groove == 0.0 {
            return m;
        }

        let hats: u16 = if st.section == "arpeggios" { 0xffff } else { 0x4444 };
        let step = beats * 4.0;
        let now = step.floor() as i64;
        let mut kicks = 0;
        for j in (now - 15..=now).rev() {
            let bit = 1u16 << j.rem_euclid(16);
            let age = ((step - j as f64) / 4.0) as f32;
            if st.kick & bit != 0 && kicks < m.kicks.len() {
                m.kicks[kicks] = age;
                kicks += 1;
            }
            // A snap often lands on top of a kick, especially in Focus.
            if st.snap & bit != 0 {
                m.snap = m.snap.min(age);
            }
            if age < 1.5 {
                for (mask, hit) in [(st.kick, Hit::Kick), (st.snap, Hit::Snap), (hats, Hit::Hat)] {
                    if mask & bit != 0 {
                        m.hits.push((age, j, hit));
                    }
                }
            }
        }
        m
    }

    /// Soft trailing edge and a sharper leading edge.
    fn ripple(&self, r: f32) -> f32 {
        let mut light = 0.0;
        for &age in &self.kicks {
            let d = r - age * RIPPLE;
            if (-12.0..6.0).contains(&d) {
                let width = if d < 0.0 { 4.5 } else { 2.4 };
                light += (-((d / width).powi(2)) - 0.58 * age).exp();
            }
        }
        light * self.groove
    }

    /// A short attack keeps the halo and the wave peaks from jumping on the first
    /// frame of each kick. The front itself still starts travelling on the beat.
    fn pulse(&self) -> f32 {
        let age = self.kicks[0];
        self.groove * 1.3 * smooth((age + 0.02) / 0.12) * (-3.0 * age).exp()
    }
}

/// Light being added up for one picture.
struct Frame {
    w: usize,
    h: usize,
    light: Vec<Light>,
    hue: f32,
    /// How much the grid bends: 0 from the middle of the tunepad to Structured, 1 at Fluid.
    fluid: f32,
    stage: (f32, f32),
    clock: f32,
}

impl Frame {
    fn draw(&mut self, st: &Status, beats: f64, k: f32) {
        if k <= 0.001 {
            return;
        }
        let m = Music::new(st, beats);
        match scene(st) {
            Scene::Grid => self.grid(&m, k),
            Scene::Waves => self.waves(&m, k),
            Scene::Rings => self.rings(&m, k),
        }
    }

    /// A current travels along the lattice even during Focus's long, drumless opening.
    /// Use the same displacement for the lines and the shapes floating in their cells.
    fn displacement(&self, m: &Music, x: f32, y: f32) -> (f32, f32, f32) {
        let (dx, dy) = (x - self.stage.0, y - self.stage.1);
        let r = (dx * dx + dy * dy).sqrt().max(1.0);
        let ripple = m.ripple(r);
        let push = 1.15 * ripple / r;
        let bend = 1.45 * self.fluid;
        (
            push * dx + bend * (0.18 * y + 0.75 * self.clock).sin(),
            push * dy + bend * (0.13 * x - 0.65 * self.clock).sin(),
            ripple,
        )
    }

    fn grid(&mut self, m: &Music, k: f32) {
        let t = self.clock;
        for x in 0..self.w {
            let xf = x as f32;
            let c = holo(self.hue + 0.21 + 0.12 * (0.054 * xf - 0.3 * t).sin());
            for y in 0..self.h {
                let yf = y as f32;
                let (dx, dy, ring) = self.displacement(m, xf, yf);
                let u = off_grid(xf - dx - 1.0);
                let v = off_grid((yf - dy - self.stage.1).abs() - 4.5);
                let line = 1.0 - smooth(u.min(v) / 1.25);
                if line <= 0.0 {
                    continue;
                }
                let drift = (0.5 + 0.5 * (0.105 * xf + 0.16 * yf - 1.15 * t).cos()).powi(4);
                let joint = 1.0 - smooth(u.max(v) / 1.6);
                let a = line * (0.15 + 0.12 * drift + 0.68 * ring) + joint * (0.1 + 0.38 * drift);
                self.add(x as i32, y as i32, neon(c, a), k * a);
            }
        }

        let cols = self.w as i32 / G;
        for i in 0..cols {
            // Mirror the choreography across both axes, whatever the terminal width.
            let col = i.min(cols - 1 - i);
            let x = (1 + G / 2 + G * i) as f32;
            for (row, y) in [4.0, self.stage.1, self.h as f32 - 5.0].into_iter().enumerate() {
                let (dx, dy, _) = self.displacement(m, x, y);
                let center = (x + dx, y + dy);
                let mid = (row == 1) as i64;
                let h = self.hue + 0.13 + 0.22 * (0.83 * col as f32 + 0.32 * t).sin();
                let breath = (0.5 + 0.5 * (1.05 * t - 1.5 * col as f32 + 2.0 * mid as f32).cos()).powi(3);
                let light = (0.19 + 0.53 * breath) * (1.0 - 0.55 * m.groove);
                self.glyph(center, Shape::Diamond, 1.8 * breath, holo(h), k * light);

                for &(age, step, hit) in &m.hits {
                    // Cycle through trios so even a narrow panel gets an accent on every
                    // kick. Coincident instruments each have their own cell in the trio.
                    let lane = (col as i64 + step.div_euclid(4) + mid).rem_euclid(3);
                    let dice = unit(hash(step, col as i64, mid));
                    let (shape, size, life, strength) = match hit {
                        Hit::Kick if lane == 0 => {
                            let form = if dice < 0.5 { Shape::Square } else { Shape::Diamond };
                            (form, 1.95, 1.33, 0.94)
                        }
                        Hit::Snap if lane == 1 => (Shape::Bars, 1.65, 0.84, 0.85),
                        Hit::Hat if (lane + step.rem_euclid(4)).rem_euclid(3) == 2 => (Shape::Star, 1.15, 0.48, 0.62),
                        _ => continue,
                    };
                    let p = age / life;
                    if p < 1.0 {
                        let a = strength * m.groove * smooth(0.55 + p * 6.0) * (1.0 - smooth(p));
                        let radius = size * (0.3 + 0.7 * smooth(p * 2.7));
                        let color = holo(h + 0.075 * dice + 0.04 * p);
                        self.glyph(center, shape, radius, neon(color, a), k * a);
                    }
                }
            }
        }
    }

    /// Distance to the outline gives fractional coverage as a motif grows or moves.
    fn glyph(&mut self, (x, y): (f32, f32), shape: Shape, radius: f32, c: Light, k: f32) {
        let (cx, cy) = (x.round() as i32, y.round() as i32);
        for j in cy - 3..=cy + 3 {
            for i in cx - 3..=cx + 3 {
                let (u, v) = ((i as f32 - x).abs(), (j as f32 - y).abs());
                let d = match shape {
                    Shape::Square => (u.max(v) - radius).abs(),
                    Shape::Diamond => (u + v - 1.24 * radius).abs() * 0.8,
                    Shape::Bars => (u - 0.67 * radius).abs().max(v - radius),
                    Shape::Star => u.min(v).max(u.max(v) - radius),
                };
                let a = 1.0 - smooth(d / 1.12) + 0.14 * (1.0 - smooth(d / 2.25));
                if a > 0.0 {
                    self.add(i, j, c, k * a);
                }
            }
        }
    }

    /// Two counter-moving ribbons. Each has a bright edge and a pair of fine strands
    /// that fan apart, then meet at the next twist.
    fn waves(&mut self, m: &Music, k: f32) {
        let t = self.clock;
        let sy = self.stage.1;
        let amp = (sy - 2.0).max(1.0);
        let swell = m.pulse();
        for (dir, length, hue) in [(1.0, 68.0, 0.0), (-1.0, 92.0, 0.24)] {
            for x in 0..self.w {
                let xf = x as f32;
                let flow = xf / length - dir * 0.052 * t;
                let bend = 0.48 * (xf * 0.046 + dir * t * 0.34).sin();
                let phase = TAU * flow + bend + dir * 0.8;
                let fan = (0.042 * xf - dir * 0.42 * t).sin();
                let crest = (0.5 + 0.5 * (0.16 * xf - dir * 1.9 * t).cos()).powi(5);
                let color = holo(self.hue + hue + 0.105 * fan);
                for strand in [0.0, 1.0, 2.0] {
                    let ph = phase + 0.23 * strand * fan;
                    let a = amp * (0.94 + 0.13 * swell - 0.105 * strand);
                    let yc = sy + a * ph.sin();
                    let slope = a * TAU / length * ph.cos();
                    let norm = (1.0 + slope * slope).sqrt();
                    let strength = [0.79, 0.36, 0.21][strand as usize] * (0.85 + 0.45 * crest);
                    let c = neon(color, strength * (crest + 0.4 * swell));
                    for y in yc.floor() as i32 - 3..=yc.ceil() as i32 + 3 {
                        let d = (y as f32 - yc).abs() / norm;
                        let core = 1.0 - smooth(d / 1.04);
                        let glow = 0.18 * (1.0 - smooth(d / 2.6));
                        self.add(x as i32, y, c, k * strength * (core + glow));
                    }
                }
            }
        }
        self.sparkles(m, k);
    }

    fn sparkles(&mut self, m: &Music, k: f32) {
        let t = self.clock;
        let (w, h) = (self.w as f32, self.h as f32);
        for p in 0..(self.w * self.h / 76).max(6) as i64 {
            let r = |salt: i64| unit(hash(p, salt, 99));
            let x = (r(1) * w + (1.0 + 3.0 * r(2)) * t).rem_euclid(w);
            let y = 1.0 + r(3) * (h - 3.0) + 1.2 * (0.5 * t + p as f32).sin();
            let twinkle = (0.5 + 0.5 * (TAU * (t * (0.1 + 0.17 * r(4)) + r(5))).sin()).powi(4);
            let snap = if r(6) < 0.3 { (-6.0 * m.snap).exp() * m.groove } else { 0.0 };
            let a = (twinkle + snap).min(1.0);
            if a > 0.07 {
                let c = neon(holo(self.hue + 0.48 * r(7)), a);
                self.glyph((x, y), Shape::Star, 0.9 * a.powi(5) * r(8), c, k * a);
            }
        }
    }

    /// An orbit around the stage and widening rings of sound. Keep curvature visible
    /// at the far end of the short, wide strip of pixels above and below the text.
    fn rings(&mut self, m: &Music, k: f32) {
        let (sx, sy) = self.stage;
        let t = self.clock;
        let turn = 0.83 * t;
        let kick = m.pulse();
        let mut waves = m.kicks;
        let mut gain = m.groove;
        if m.kicks[0].is_infinite() {
            // Slowly expand through a breakdown even when there's no kick.
            let phase = m.pos.rem_euclid(2.0) as f32 * 0.5;
            waves = [phase, phase + 1.0, phase + 2.0, phase + 3.0];
            gain = 0.58;
        }
        for y in 0..self.h {
            for x in 0..self.w {
                let (dx, dy) = (x as f32 - sx, y as f32 - sy);
                let r = (dx * dx + dy * dy).sqrt();
                if r < 6.0 {
                    continue;
                }
                let curve = smooth((r - 13.0) / 25.0) * 0.031 * dy * dy;
                let d = r + curve;
                let hue = self.hue + 0.13 + 0.15 * (0.055 * d - 0.37 * t).sin();
                let base = holo(hue);
                let orbit = (d / RING).round();
                let angle = dy.atan2(dx) - turn + 1.3 * orbit;
                let arc = (0.5 + 0.5 * (2.0 * angle).cos()).powi(3);
                let line = (d - RING * orbit - 0.7 * (1.2 * t - orbit).sin()).abs();
                let rim = 1.0 - smooth(line / 1.35);
                let glimmer = (0.5 + 0.5 * (0.27 * d + 0.52 * dy - turn).cos()).powi(4);
                let light = if orbit == 1.0 {
                    (0.24 + 0.51 * arc + 0.13 * kick) * (rim + 0.18 * (1.0 - smooth(line / 3.0)))
                } else {
                    (0.22 + 0.23 * glimmer) * rim
                };
                self.add(x as i32, y as i32, neon(base, light), k * light);

                for age in waves {
                    let behind = 8.0 + age * RIPPLE - d;
                    if !(-3.0..11.0).contains(&behind) {
                        continue;
                    }
                    // Bring the front through the halo gradually. Both layers would
                    // otherwise add up to a white flash right beside the dancer.
                    let fade = gain * smooth((age + 0.025) / 0.22) * (1.0 - smooth(age / 4.0));
                    let core = 1.0 - smooth(behind.abs() / 1.85);
                    let trail = 0.48 * (1.0 - smooth(behind.abs() / if behind > 0.0 { 8.0 } else { 2.8 }));
                    let a = fade * (0.76 * core + 0.8 * trail);
                    self.add(x as i32, y as i32, neon(holo(hue + 0.08), a), k * a);
                }
            }
        }
        // Two tiny points of light move continuously around opposite sides of the halo.
        let radius = RING + 0.7 * (1.2 * t - 1.0).sin();
        for side in [-1.0, 1.0] {
            let (sin, cos) = (turn - 1.3).sin_cos();
            let point = (sx + side * radius * cos, sy + side * radius * sin);
            self.glyph(point, Shape::Star, 0.65 + 0.5 * kick, WHITE, k * 0.85);
        }
    }

    fn add(&mut self, x: i32, y: i32, c: Light, k: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let p = &mut self.light[y as usize * self.w + x as usize];
            for i in 0..3 {
                p[i] += c[i] * k;
            }
        }
    }

    /// The light as terminal colors, dimmed around the text.
    fn pixels(&self, q: Rect) -> Pixels {
        let mut px = Pixels::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let (xf, yf) = (x as f32, y as f32);
                let out = (q.x0 - xf).max(xf - q.x1).max(q.y0 - yf).max(yf - q.y1).max(0.0);
                let quiet = smooth(out / 3.0);
                // Roll off bright overlaps together to preserve their hue.
                let rgb = self.light[y * self.w + x];
                let peak = rgb[0].max(rgb[1]).max(rgb[2]);
                let scale = if peak > 0.75 { (1.0 - 0.0625 / (peak - 0.5)) / peak } else { 1.0 };
                let l = rgb.map(|v| v * scale * quiet);
                if l.iter().any(|&v| v >= BLACK) {
                    let [r, g, b] = l.map(|v| (v * 255.0).round() as u8);
                    px.set(x, y, Some((r, g, b)));
                }
            }
        }
        px
    }
}

/// Cubic easing with level endpoints.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Pixels from `u` to the nearest grid line.
fn off_grid(u: f32) -> f32 {
    let q = u / G as f32;
    (q - q.round()).abs() * G as f32
}

/// A color on the holographic hue circle.
fn holo(h: f32) -> Light {
    let x = h.rem_euclid(1.0) * NEON.len() as f32;
    let i = x.floor() as usize % NEON.len();
    let f = x - x.floor();
    mix(NEON[i], NEON[(i + 1) % NEON.len()], f * f * (3.0 - 2.0 * f))
}

/// Bright light burns toward white at the core, like a neon tube.
fn neon(c: Light, a: f32) -> Light {
    mix(c, WHITE, (1.4 * (a - 0.5)).clamp(0.0, 0.7))
}

fn mix(a: Light, b: Light, t: f32) -> Light {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn hash(a: i64, b: i64, c: i64) -> u64 {
    let mut h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (c as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 29)
}

/// The top 24 bits of a hash as a number in [0, 1).
fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 100;
    const H: usize = 26;
    const STAGE: (f32, f32) = (11.0, 12.5);
    const LAYOUT: Layout = Layout { w: W, h: H, stage: STAGE, text: Rect { x0: 25.0, x1: 94.0, y0: 8.0, y1: 15.0 } };

    fn focus(section: &'static str) -> Status {
        Status {
            mode: "focus",
            section,
            bpm: 120.0,
            kick: 0x1111,
            snap: 1 << 4 | 1 << 12,
            groove: 1.0,
            ..Status::default()
        }
    }

    /// A frame `t` seconds into a session that's been running a while.
    fn frame(st: &Status, beats: f64, t: f64) -> Pixels {
        Visuals::new().render(st, beats, t, &LAYOUT)
    }

    fn lit(px: &Pixels) -> usize {
        (0..H).flat_map(|y| (0..W).map(move |x| (x, y))).filter(|&(x, y)| px.get(x, y).is_some()).count()
    }

    #[test]
    fn scenes_follow_the_music() {
        assert_eq!(scene(&focus("pulse")), Scene::Grid);
        assert_eq!(scene(&focus("arpeggios")), Scene::Grid);
        assert_eq!(scene(&focus("float")), Scene::Waves);
        assert_eq!(scene(&focus("groove")), Scene::Rings);
        assert_eq!(scene(&Status { mode: "deep", section: "breakdown", ..focus("") }), Scene::Rings);
        assert_eq!(scene(&Status { mode: "study", section: "beat", ..focus("") }), Scene::Grid);
        assert_eq!(scene(&Status { mode: "noise", section: "brown", ..Status::default() }), Scene::Waves);
    }

    #[test]
    fn kicks_ripple_outward() {
        let st = focus("pulse");
        let m = Music::new(&st, 16.25);
        assert_eq!(m.kicks, [0.25, 1.25, 2.25, 3.25]);
        let front = 0.25 * RIPPLE;
        assert!(m.ripple(front) > 0.5);
        assert!(m.ripple(front) > 4.0 * m.ripple(front - 8.0));
        assert!(m.ripple(front) > 4.0 * m.ripple(front + 8.0));
    }

    #[test]
    fn a_backbeat_can_light_more_than_one_instrument() {
        let m = Music::new(&focus("pulse"), 5.125);
        assert_eq!(m.kicks[0], 0.125);
        assert_eq!(m.snap, 0.125);
        assert!(m.hits.contains(&(0.125, 20, Hit::Kick)));
        assert!(m.hits.contains(&(0.125, 20, Hit::Snap)));
        assert!(Music::new(&focus("arpeggios"), 5.125).hits.contains(&(0.125, 20, Hit::Hat)));
    }

    #[test]
    fn the_halo_swells_after_a_kick_without_a_flash() {
        let st = focus("groove");
        let pulse = |beat| Music::new(&st, beat).pulse();
        assert!(pulse(4.0) < 0.12);
        assert!(pulse(4.1) > 0.8);
        assert!(pulse(4.6) < pulse(4.2));
        assert_eq!(Music::new(&Status::default(), 4.0).pulse(), 0.0);
    }

    #[test]
    fn the_grid_moves_before_the_first_drum() {
        let st = Status { groove: 0.0, kick: 0, snap: 0, ..focus("pulse") };
        let a = frame(&st, 4.0, 2.0);
        let b = frame(&st, 6.0, 3.0);
        let changed = (25..W).filter(|&x| (0..8).any(|y| a.get(x, y) != b.get(x, y))).count();
        assert!(lit(&a) > 100 && changed > 25);
    }

    #[test]
    fn a_crossfade_starts_on_the_outgoing_pattern_and_finishes_on_the_new_one() {
        let mut v = Visuals::new();
        let grid = focus("pulse");
        let waves = Status { groove: 0.0, kick: 0, snap: 0, ..focus("float") };
        v.render(&grid, 7.5, 3.75, &LAYOUT);
        let start = v.render(&waves, 8.0, 4.0, &LAYOUT);
        assert_eq!(start, frame(&grid, 8.0, 4.0));
        let end = v.render(&waves, 11.0, 4.0 + CROSSFADE, &LAYOUT);
        assert_eq!(end, frame(&waves, 11.0, 4.0 + CROSSFADE));
    }

    #[test]
    fn the_text_stays_readable() {
        for st in [focus("pulse"), focus("float"), focus("groove")] {
            for i in 0..16 {
                let px = frame(&st, 16.0 + i as f64 / 16.0, 20.0);
                assert!(lit(&px) > 100, "{} is nearly empty", st.section);
                for y in 8..16 {
                    for x in 25..95 {
                        assert_eq!(px.get(x, y), None, "{} lit at {x},{y} behind the text", st.section);
                    }
                }
            }
        }
    }

    #[test]
    fn paused_visuals_stand_still() {
        for playing in [focus("pulse"), focus("float"), focus("groove")] {
            let paused = Status { paused: true, ..playing };
            let mut v = Visuals::new();
            v.render(&playing, 16.3, 10.0, &LAYOUT);
            let dim = v.render(&paused, 16.4, 10.5, &LAYOUT);
            assert!(lit(&dim) > 0 && v.frozen());
            assert_eq!(dim, v.render(&paused, 16.8, 11.0, &LAYOUT));
            assert_eq!(dim, v.render(&playing, 16.3, 110.0, &LAYOUT));
            assert_eq!(v.render(&playing, 18.3, 111.0, &LAYOUT), frame(&playing, 18.3, 11.0));
        }
    }

    #[test]
    fn the_outro_fades_to_black() {
        let st = Status { ending: true, ..focus("pulse") };
        let mut v = Visuals::new();
        assert!(lit(&v.render(&st, 16.0, 10.0, &LAYOUT)) > 0);
        let end = Status { fade_out: 0.0, ..st };
        assert_eq!(lit(&v.render(&end, 17.0, 11.5, &LAYOUT)), 0);
    }

    /// `VISUALS_SHEET=out.ppm cargo test visuals::tests::sheet -- --ignored` draws each scene
    /// through a beat with Claudia in front and the text marked, for eyeballing.
    #[test]
    #[ignore]
    fn sheet() {
        let path = std::env::var("VISUALS_SHEET").expect("set VISUALS_SHEET to an output .ppm path");
        let relax = Status { mode: "relax", section: "float", ..Status::default() };
        let breakdown = Status { mode: "deep", section: "breakdown", bpm: 124.0, ..Status::default() };
        let rows = [focus("pulse"), focus("arpeggios"), focus("float"), focus("groove"), relax, breakdown];
        let phases = [0.04, 0.3, 0.62];
        let (scale, gap) = (5usize, 6usize);
        let (fw, fh) = (W * scale + gap, H * scale + gap);
        let (iw, ih) = (fw * phases.len(), fh * rows.len());
        let mut img = vec![(0u8, 0u8, 0u8); iw * ih];
        for (r, st) in rows.iter().enumerate() {
            for (c, &ph) in phases.iter().enumerate() {
                let beats = 16.0 + ph;
                let t = 20.0 + ph * 0.5;
                let mut px = frame(st, beats, t);
                px.overlay(&crate::dancer::frame(st, beats, t));
                for y in 0..H {
                    for x in 0..W {
                        // Text cells: a gray glyph-sized block on the terminal's background.
                        let text = (8..16).contains(&y) && (25..95).contains(&x) && (x * 7 + y / 2) % 9 != 0;
                        for sy in 0..scale {
                            for sx in 0..scale {
                                let glyph =
                                    (1..scale - 1).contains(&sx) && (if y % 2 == 0 { sy >= 2 } else { sy + 2 < scale });
                                let rgb = if text {
                                    if glyph {
                                        (150, 150, 150)
                                    } else {
                                        (0, 0, 0)
                                    }
                                } else {
                                    px.get(x, y).unwrap_or((0, 0, 0))
                                };
                                img[(r * fh + y * scale + sy) * iw + c * fw + x * scale + sx] = rgb;
                            }
                        }
                    }
                }
            }
        }
        let mut out = format!("P6 {iw} {ih} 255\n").into_bytes();
        for (r, g, b) in img {
            out.extend([r, g, b]);
        }
        std::fs::write(path, out).unwrap();
    }
}
