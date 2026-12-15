//! Claudia dancing on the beat next to the panel.
//!
//! Claudia is the pop singer from claudia.gallery: a glossy black bob with heavy bangs, one
//! clay-orange streak on her right (the viewer's left), a clay star clip above her left ear and
//! a headset mic. Her clothes change with every world; here she wears her BLISS desktop-dancer
//! look, a holographic silver mini dress and white platform boots. She is pixel art, two pixels
//! per terminal cell using half blocks.
//!
//! Timing comes from the audio engine (see `ui::BeatClock`): she dips on every kick you hear,
//! answers the snaps with her arms, changes moves every 8 bars with a pose on the last beat,
//! sways when there is no beat and stands still when paused.

use std::f64::consts::{PI, TAU};

use crate::engine::Status;
use crate::pixels::Rgb;

/// Canvas size: one pixel per terminal column, two per row.
pub const W: usize = 23;
const H: usize = 26;
pub const ROWS: usize = H / 2;
pub const CX: i32 = 11;
const FLOOR: i32 = H as i32 - 1;
/// Pixels from hip to sole when standing straight.
const LEG: i32 = 11;
/// Beats per move: she changes moves on 8-bar phrases, like the music's loops.
const PHRASE: f64 = 32.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ink {
    Clear,
    Hair,
    Rim,
    Sheen,
    Clay,
    Star,
    Skin,
    Shade,
    Eye,
    Lid,
    Lip,
    Mouth,
    Dress,
    Fold,
    Holo(u8),
    Boot,
    Seam,
    Sole,
}

const HOLO: [Rgb; 3] = [(246, 186, 230), (166, 232, 246), (204, 190, 252)];

/// Front view of her head, 11 × 8. K hair, R rim, k sheen, O streak, * star clip, S skin, s shade,
/// E eye, M lips. (Her headset mic doesn't survive at this size.)
const HEAD: [&str; 8] = [
    "..RRRRRRR..",
    ".RKOkkKKKK.",
    "RKKOKKKKK*R",
    "RKKOKKKKKKR",
    "RKSESSSESKR",
    "RKSSSSSSSKR",
    "KKsSSMSSsKK",
    ".K.sSSSs.K.",
];
/// Bodice from the shoulders down, centered on the upper body. D dress, F fold, 0-2 holographic.
const BODICE: [&str; 4] = ["DDD0D", "FD01F", ".D1D.", ".2DF."];
/// Flared mini skirt, centered on the hips.
const SKIRT: [&str; 2] = [".D2D0D.", "F2DD01F"];
/// Shoulder joints, either side of the upper body's center.
const SHOULDER: i32 = 3;

fn ink(ch: char) -> Ink {
    match ch {
        'K' => Ink::Hair,
        'R' => Ink::Rim,
        'k' => Ink::Sheen,
        'O' => Ink::Clay,
        '*' => Ink::Star,
        'S' => Ink::Skin,
        's' => Ink::Shade,
        'E' => Ink::Eye,
        'M' => Ink::Lip,
        'D' => Ink::Dress,
        'F' => Ink::Fold,
        '0' => Ink::Holo(0),
        '1' => Ink::Holo(1),
        '2' => Ink::Holo(2),
        _ => Ink::Clear,
    }
}

/// Colors for a frame: the holographic dress cycles on the beat, the star clip glints on kicks.
struct Look {
    shimmer: [Rgb; 3],
    clip: Rgb,
}

impl Look {
    fn new(b: &Beat, m: Move, groove: f32) -> Self {
        let mix = |a: Rgb, b: Rgb, t: f64| {
            let blend = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
            (blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
        };
        let cycle = if m == Move::Idle { 0.0 } else { b.pos.rem_euclid(6.0) / 2.0 };
        let shimmer = std::array::from_fn(|i| {
            let j = (cycle as usize + i) % HOLO.len();
            mix(HOLO[j], HOLO[(j + 1) % HOLO.len()], ease(cycle.fract()))
        });
        let glint = if m == Move::Idle { 0.0 } else { groove as f64 * (1.0 - ease(b.kick / 0.32)) };
        let clip = mix((234, 143, 95), (255, 255, 255), glint);
        Look { shimmer, clip }
    }

    fn rgb(&self, ink: Ink) -> Option<Rgb> {
        Some(match ink {
            Ink::Clear => return None,
            Ink::Hair => (40, 44, 57),
            Ink::Rim => (74, 75, 106),
            Ink::Sheen => (96, 110, 140),
            Ink::Clay => (217, 119, 87),
            Ink::Star => self.clip,
            Ink::Skin => (244, 215, 199),
            Ink::Shade => (222, 180, 162),
            Ink::Eye => (36, 32, 44),
            Ink::Lid => (196, 150, 134),
            Ink::Lip => (200, 112, 116),
            Ink::Mouth => (120, 48, 60),
            Ink::Dress => (206, 212, 226),
            Ink::Fold => (142, 151, 172),
            Ink::Holo(k) => self.shimmer[k as usize],
            Ink::Boot => (247, 247, 250),
            Ink::Seam => (204, 212, 236),
            Ink::Sole => (176, 180, 194),
        })
    }
}

/// Elbow and hand relative to the shoulder on the viewer's right. Mirror for the left.
/// Keep the endpoints on the pixel grid, but let the beat interpolate between key poses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Arm((i32, i32), (i32, i32));

impl Arm {
    const DOWN: Self = Arm((1, 3), (1, 6));
    const LOOSE: Self = Arm((2, 2), (3, 5));
    const HIP: Self = Arm((2, 2), (-1, 4));
    const OUT: Self = Arm((3, 1), (6, 0));
    const UP: Self = Arm((2, -3), (3, -6));
    const ROOF: Self = Arm((3, 0), (3, -3));
    const POINT: Self = Arm((2, -2), (5, -5));
    const CROSS: Self = Arm((0, 3), (-4, 5));
    const CLAP: Self = Arm((0, 3), (-3, 3));
    const MIC: Self = Arm((2, 1), (-1, -3));

    fn toward(self, target: Self, amount: f64) -> Self {
        let blend = |a: i32, b: i32| a + ((b - a) as f64 * amount).round() as i32;
        let joint = |(x, y), (u, v)| (blend(x, u), blend(y, v));
        Arm(joint(self.0, target.0), joint(self.1, target.1))
    }

    /// Swing around the outside of the body when going from a low hand to an overhead one.
    fn sweep(self, target: Self, amount: f64) -> Self {
        let Arm(_, (_, height)) = self;
        if height < 0 {
            self.toward(target, amount)
        } else if amount < 0.5 {
            self.toward(Self::OUT, 2.0 * amount)
        } else {
            Self::OUT.toward(target, 2.0 * amount - 1.0)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Pose {
    /// Whole body down (dip) or up (hop), in pixels.
    y: i32,
    /// Whole body sideways (steps).
    x: i32,
    /// Upper body sideways, relative to the hips.
    lean: i32,
    /// Head down (nod).
    nod: i32,
    /// Arms on the viewer's left and right.
    arms: (Arm, Arm),
    /// Feet moved outward, and lifted off the floor.
    feet: (i32, i32),
    lift: (i32, i32),
    eyes_closed: bool,
    mouth_open: bool,
    /// Hair trailing a sideways move: 1 when she moves right, -1 left.
    swing: i32,
}

impl Pose {
    const REST: Pose = Pose {
        y: 0,
        x: 0,
        lean: 0,
        nod: 0,
        arms: (Arm::DOWN, Arm::DOWN),
        feet: (0, 0),
        lift: (0, 0),
        eyes_closed: false,
        mouth_open: false,
        swing: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Move {
    Idle,
    Sway,
    Bounce,
    Pump,
    Step,
    Roof,
    Disco,
    Nod,
    Wave,
}

/// Where the music is, from her point of view.
#[derive(Clone, Copy, Debug)]
struct Beat {
    /// Position in beats.
    pos: f64,
    /// Beats since the kick, for the dip and the glint.
    kick: f64,
    /// Arm gestures start a sixteenth before a hit, so the reach peaks on the sound.
    push: f64,
    snap: f64,
    snap_n: i64,
}

impl Beat {
    fn new(st: &Status, pos: f64) -> Self {
        let step = pos * 4.0;
        let (kick, _) = last_hit(st.kick, step).unwrap_or((f64::INFINITY, 0));
        // Without a backbeat (minimal techno), she answers beats 2 and 4.
        let snaps = if st.snap != 0 || st.kick == 0 { st.snap } else { 1 << 4 | 1 << 12 };
        let (push, _) = last_hit(st.kick, step + 1.0).unwrap_or((f64::INFINITY, 0));
        let (snap, snap_n) = last_hit(snaps, step + 1.0).unwrap_or((f64::INFINITY, 0));
        Beat { pos, kick, push: push - 0.25, snap: snap - 0.25, snap_n }
    }
}

/// Beats since the most recent hit at or before 16th note `step` of a repeating one-bar `mask`,
/// and that hit's running index (so alternate hits can alternate arms).
fn last_hit(mask: u16, step: f64) -> Option<(f64, i64)> {
    if mask == 0 {
        return None;
    }
    let i = step.floor() as i64;
    (0..16).map(|back| i - back).find(|j| mask & 1u16 << j.rem_euclid(16) != 0).map(|j| {
        let pos = j.rem_euclid(16) as u32;
        let n = j.div_euclid(16) * mask.count_ones() as i64 + (mask & ((1u16 << pos) - 1)).count_ones() as i64;
        ((step - j as f64) / 4.0, n)
    })
}

/// Pick a move for what's playing. The kind of section sets her repertoire; she moves through
/// it one 8-bar phrase at a time.
fn choose(st: &Status, b: &Beat) -> Move {
    if st.ending && !st.finished {
        return Move::Wave;
    }
    if st.paused || st.finished {
        return Move::Idle;
    }
    if st.bpm <= 0.0 || st.groove < 0.15 {
        return Move::Sway;
    }
    let set: &[Move] = match (st.arrangement(), st.section) {
        ("focus", "pulse") => &[Move::Bounce, Move::Pump, Move::Step],
        ("focus", "arpeggios") => &[Move::Roof, Move::Step, Move::Pump],
        ("focus", "groove") => &[Move::Disco, Move::Step, Move::Pump],
        ("deep", "groove") => &[Move::Pump, Move::Roof, Move::Disco, Move::Bounce],
        ("study", "beat") => &[Move::Nod, Move::Step, Move::Bounce],
        _ => return Move::Sway,
    };
    if st.groove < 0.6 {
        // The drums are still fading in: keep it small.
        return set[0].min_energy();
    }
    let phrase = (b.pos / PHRASE).floor() as i64;
    set[phrase.rem_euclid(set.len() as i64) as usize]
}

impl Move {
    fn min_energy(self) -> Move {
        if self == Move::Nod {
            Move::Nod
        } else {
            Move::Bounce
        }
    }

    fn dances(self) -> bool {
        !matches!(self, Move::Idle | Move::Sway | Move::Wave)
    }
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Short anticipation, hold the accent, then take twice as long to settle.
fn accent(age: f64) -> f64 {
    ease((age + 0.25) / 0.25) * (1.0 - ease((age - 0.13) / 0.52))
}

fn pose(m: Move, b: &Beat, t: f64) -> Pose {
    let mut p = Pose::REST;
    let phase = b.pos.rem_euclid(1.0);
    let weight = (PI * (b.pos + 0.12)).sin();
    if m.dances() {
        p.y = (b.kick < 0.28) as i32;
        // Move the hips across planted feet, releasing the opposite heel on the upbeat.
        p.x = weight.round() as i32;
        p.feet = (p.x, -p.x);
        let heel = (0.34..0.68).contains(&phase) as i32;
        p.lift = if weight > 0.0 { (heel, 0) } else { (0, heel) };
    }
    match m {
        Move::Idle => {}
        Move::Wave => {
            let wave = 0.5 + 0.5 * (TAU * 1.7 * t).sin();
            p.arms = (Arm::HIP, Arm((3, -2), (3, -5)).toward(Arm((3, -2), (6, -4)), wave));
            p.lean = -1;
        }
        Move::Sway => {
            let sway = (TAU * b.pos / 8.0).sin();
            p.x = sway.round() as i32;
            p.feet = (p.x, -p.x);
            p.nod = (b.kick < 0.25 || (TAU * b.pos / 4.0).cos() < -0.86) as i32;
            p.eyes_closed = true;
            p.arms = (Arm::DOWN.toward(Arm::LOOSE, sway.max(0.0)), Arm::DOWN.toward(Arm::LOOSE, (-sway).max(0.0)));
        }
        Move::Bounce => {
            p.arms = (Arm::HIP.toward(Arm::LOOSE, weight.max(0.0)), Arm::HIP.toward(Arm::LOOSE, (-weight).max(0.0)));
        }
        Move::Pump => {
            let raised = Arm::HIP.sweep(Arm::UP, accent(b.snap));
            p.arms = if b.snap_n % 2 == 0 { (Arm::HIP, raised) } else { (raised, Arm::HIP) };
        }
        Move::Step => {
            // Step, touch, then mirror. Start the moving boot before the beat and
            // keep the other one in the same world position until the transfer.
            let beat = (b.pos + 0.35).floor();
            let age = b.pos - beat;
            let travel = ease((age + 0.35) / 0.42);
            let lift = (2.0 * (PI * travel).sin()).round() as i32;
            let step = beat.rem_euclid(2.0) == 0.0;
            let side = if beat.rem_euclid(4.0) < 2.0 { 1 } else { -1 };
            let span = (2.0 * travel).round() as i32;
            p.x = side * if step { span - 1 } else { 1 };
            let spread = if step { span } else { 2 - span };
            p.feet = if side > 0 { (spread, 0) } else { (0, spread) };
            p.lift = if step == (side > 0) { (0, lift) } else { (lift, 0) };
            let arm = Arm::DOWN.toward(if step { Arm::LOOSE } else { Arm::CLAP }, accent(age));
            p.arms = (arm, arm);
        }
        Move::Roof => {
            let arm = Arm::ROOF.toward(Arm::UP, accent(b.push));
            p.arms = (arm, arm);
        }
        Move::Disco => {
            let u = (b.pos + 0.4).rem_euclid(4.0);
            let point = ease(u / 0.5) * (1.0 - ease((u - 2.0) / 0.5));
            p.x = 0;
            p.lean = (2.0 * point - 1.0).round() as i32;
            p.feet = (1, 1);
            p.arms = (Arm::HIP, Arm::CROSS.sweep(Arm::POINT, point));
        }
        Move::Nod => {
            // The head follows the knees a little late.
            p.nod = (0.14..0.46).contains(&phase) as i32;
            p.arms = (Arm::HIP, Arm::MIC.toward(Arm((2, 2), (-1, -2)), p.nod as f64));
        }
    }
    if m.dances() {
        // A two-handed reach and a small hop at the end of the eight-bar phrase.
        let end = b.pos.rem_euclid(PHRASE) - (PHRASE - 1.0);
        if end > -0.25 {
            let reach = ease((end + 0.25) / 0.25) * (1.0 - ease((end - 0.58) / 0.42));
            p.arms = (p.arms.0.sweep(Arm::UP, reach), p.arms.1.sweep(Arm::UP, reach));
            p.eyes_closed = reach > 0.55;
            p.mouth_open = reach > 0.75;
            if (0.28..0.62).contains(&end) {
                p.y = -1;
                p.lift = (2, 2);
            }
        }
    }
    p
}

struct Canvas {
    px: [[Ink; W]; H],
    /// Pixels that fell outside; tests check no pose loses any.
    clipped: usize,
}

impl Canvas {
    fn new() -> Self {
        Canvas { px: [[Ink::Clear; W]; H], clipped: 0 }
    }

    fn get(&self, x: i32, y: i32) -> Ink {
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            self.px[y as usize][x as usize]
        } else {
            Ink::Clear
        }
    }

    fn put(&mut self, x: i32, y: i32, ink: Ink) {
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            self.px[y as usize][x as usize] = ink;
        } else {
            self.clipped += 1;
        }
    }

    fn sprite(&mut self, x: i32, y: i32, rows: &[&str]) {
        for (dy, row) in rows.iter().enumerate() {
            for (dx, ch) in row.chars().enumerate() {
                if ch != '.' {
                    self.put(x + dx as i32, y + dy as i32, ink(ch));
                }
            }
        }
    }

    fn leg(&mut self, hip: (i32, i32), foot: (i32, i32), side: i32) {
        // Feet stay planted, so a lower body bends the knees outward.
        let bend = (LEG - (foot.1 - hip.1)).clamp(0, 2);
        let knee = ((hip.0 + foot.0 + (side > 0) as i32) / 2 + side * bend, (hip.1 + foot.1) / 2);
        for (a, b) in [(hip, knee), (knee, foot)] {
            for (x, y) in line(a, b) {
                let ink = if y == foot.1 {
                    Ink::Sole
                } else if y >= foot.1 - 3 {
                    Ink::Boot
                } else {
                    Ink::Skin
                };
                let edge = if ink == Ink::Boot { Ink::Seam } else { ink };
                self.put(x, y, if side < 0 { edge } else { ink });
                self.put(x + 1, y, if side > 0 { edge } else { ink });
            }
        }
        // Platform soles stick out a pixel.
        self.put(if side < 0 { foot.0 - 1 } else { foot.0 + 2 }, foot.1, Ink::Sole);
    }

    fn arm(&mut self, shoulder: (i32, i32), arm: Arm, side: i32) {
        let Arm((ex, ey), (hx, hy)) = arm;
        let elbow = (shoulder.0 + side * ex, shoulder.1 + ey);
        let hand = (shoulder.0 + side * hx, shoulder.1 + hy);
        for (x, y) in line(shoulder, elbow).chain(line(elbow, hand).skip(1)) {
            // A darker sleeve where it crosses the dress, so the arm still reads.
            let over = matches!(self.get(x, y), Ink::Dress | Ink::Fold | Ink::Holo(_));
            self.put(x, y, if over { Ink::Fold } else { Ink::Dress });
        }
        self.put(hand.0, hand.1, Ink::Skin);
    }
}

/// Pixels on the segment from `a` to `b` (Bresenham).
fn line(a: (i32, i32), b: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    let (mut x, mut y) = a;
    let dx = (b.0 - x).abs();
    let dy = -(b.1 - y).abs();
    let sx = if x < b.0 { 1 } else { -1 };
    let sy = if y < b.1 { 1 } else { -1 };
    let mut err = dx + dy;
    std::iter::successors(Some(a), move |&point| {
        if point == b {
            return None;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        Some((x, y))
    })
}

fn draw(p: &Pose) -> Canvas {
    let mut c = Canvas::new();
    let bx = CX + p.x;
    let ux = bx + p.lean;
    let top = 1 + p.y;
    let neck = top + 8;
    let chest = neck + 1;
    let hips = chest + 4;

    c.leg((bx - 2, hips), (bx - 2 - p.feet.0, FLOOR - p.lift.0), -1);
    c.leg((bx + 1, hips), (bx + 1 + p.feet.1, FLOOR - p.lift.1), 1);
    c.sprite(bx - 3, hips, &SKIRT);
    c.sprite(ux - 2, chest, &BODICE);
    c.sprite(ux - 1, neck, &["sSs"]);

    let hx = ux - 5;
    let hy = top + p.nod;
    c.sprite(hx, hy, &HEAD);
    if p.swing != 0 {
        // The bob's ends trail behind a sideways move.
        let x = if p.swing > 0 { hx - 1 } else { hx + HEAD[0].len() as i32 };
        c.put(x, hy + 5, Ink::Rim);
        c.put(x, hy + 6, Ink::Hair);
        c.put(bx - 4 * p.swing, hips + 1, Ink::Fold);
    }
    for row in c.px.iter_mut() {
        for px in row.iter_mut() {
            *px = match *px {
                Ink::Eye if p.eyes_closed => Ink::Lid,
                Ink::Lip if p.mouth_open => Ink::Mouth,
                other => other,
            };
        }
    }

    c.arm((ux - SHOULDER, chest), p.arms.0, -1);
    c.arm((ux + SHOULDER, chest), p.arms.1, 1);
    c
}

/// Wave hello once as the panel opens. Keep stepping in time underneath the gesture.
fn panel_pose(m: Move, b: &Beat, t: f64) -> Pose {
    let mut p = pose(m, b, t);
    if (0.0..1.6).contains(&t) && !matches!(m, Move::Idle | Move::Wave) {
        let hello = pose(Move::Wave, b, t);
        let reach = ease(t / 0.32) * ease((1.6 - t) / 0.4);
        p.arms = (p.arms.0.toward(hello.arms.0, reach), p.arms.1.sweep(hello.arms.1, reach));
        if reach >= 0.5 {
            p.lean = hello.lean;
        }
        if t < 1.4 {
            p.eyes_closed = false;
        }
    }
    p
}

/// Her pose and colors for what's being heard: `beats` is the beat position now, `t` seconds
/// since the panel opened (the clock for blinking and for swaying without a beat).
fn figure(st: &Status, beats: f64, t: f64) -> (Canvas, Look) {
    let pos = if st.bpm > 0.0 { beats } else { t };
    let b = Beat::new(st, pos);
    let m = choose(st, &b);
    let mut p = panel_pose(m, &b, t);
    // Hair trails behind sideways moves for a moment.
    let earlier = Beat::new(st, pos - 0.15);
    let q = panel_pose(choose(st, &earlier), &earlier, t - 0.1);
    p.swing = (p.x + p.lean - q.x - q.lean).signum();
    if m != Move::Idle && blinking(t) {
        p.eyes_closed = true;
    }
    let look = Look::new(&b, m, st.groove);
    (draw(&p), look)
}

/// A blink of about 140 ms at a random moment in every 4 seconds.
fn blinking(t: f64) -> bool {
    let k = (t / 4.0).floor();
    let mut h = (k as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 29;
    let at = k * 4.0 + 0.5 + 3.0 * (h % 1000) as f64 / 1000.0;
    (at..at + 0.14).contains(&t)
}

/// Her figure: `H` rows of `W` pixels, `None` where she isn't.
pub type Sprite = [[Option<Rgb>; W]; H];

/// Claudia for what's being heard: `st` is the snapshot being heard, `beats` the beat position
/// now and `t` seconds since the panel opened.
pub fn frame(st: &Status, beats: f64, t: f64) -> Sprite {
    let (c, look) = figure(st, beats, t);
    c.px.map(|row| row.map(|ink| look.rgb(ink)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Move; 9] =
        [Move::Idle, Move::Sway, Move::Bounce, Move::Pump, Move::Step, Move::Roof, Move::Disco, Move::Nod, Move::Wave];

    fn focus() -> Status {
        Status {
            mode: "focus",
            section: "pulse",
            bpm: 120.0,
            kick: 0x1111,
            snap: 1 << 4 | 1 << 12,
            groove: 1.0,
            ..Status::default()
        }
    }

    #[test]
    fn last_hit_counts_back_through_the_bar() {
        let two_four = 1 << 4 | 1 << 12;
        assert_eq!(last_hit(two_four, 13.0), Some((0.25, 1)));
        assert_eq!(last_hit(two_four, 17.0), Some((1.25, 1)));
        assert_eq!(last_hit(two_four, 20.0), Some((0.0, 2)));
        assert_eq!(last_hit(0, 3.0), None);
        // Before the first bar, the pattern repeats backwards.
        assert_eq!(last_hit(1, -1.0), Some((3.75, -1)));
    }

    #[test]
    fn she_dips_on_the_kick() {
        let st = focus();
        let on = Beat::new(&st, 4.05);
        let between = Beat::new(&st, 4.5);
        assert_eq!(pose(Move::Bounce, &on, 0.0).y, 1);
        assert_eq!(pose(Move::Bounce, &between, 0.0).y, 0);
    }

    #[test]
    fn snaps_alternate_arms() {
        let st = focus();
        let first = pose(Move::Pump, &Beat::new(&st, 1.1), 0.0);
        let second = pose(Move::Pump, &Beat::new(&st, 3.1), 0.0);
        assert_eq!(first.arms, (Arm::HIP, Arm::UP));
        assert_eq!(second.arms, (Arm::UP, Arm::HIP));
    }

    #[test]
    fn the_hand_sweeps_out_then_reaches_on_the_snap() {
        let st = focus();
        let arm = |pos| pose(Move::Pump, &Beat::new(&st, pos), 0.0).arms.1;
        assert_eq!(arm(0.75), Arm::HIP);
        assert_eq!(arm(0.875), Arm::OUT);
        assert_eq!(arm(1.0), Arm::UP);
        assert_ne!(arm(1.4), Arm::HIP);
        assert_eq!(arm(1.7), Arm::HIP);
    }

    #[test]
    fn step_touch_keeps_the_supporting_boot_planted() {
        let st = focus();
        for beat in 4..8 {
            let mut lifted = false;
            for i in 0..24 {
                let pos = beat as f64 - 0.34 + i as f64 / 48.0;
                let p = pose(Move::Step, &Beat::new(&st, pos), 0.0);
                let left = (p.x - p.feet.0, p.lift.0);
                let right = (p.x + p.feet.1, p.lift.1);
                let (support, moving, offset) = match beat {
                    4 => (left, right, -1),
                    5 => (right, left, 1),
                    6 => (right, left, 1),
                    _ => (left, right, -1),
                };
                assert_eq!(support, (offset, 0), "beat {pos}");
                lifted |= moving.1 > 0;
            }
            assert!(lifted);
        }
    }

    #[test]
    fn a_short_hello_returns_to_the_music() {
        for st in [Status::default(), focus()] {
            let opening = |t: f64| figure(&st, t * 2.0, t).0;
            let hand = |t| {
                let c = opening(t);
                (0..9).find_map(|y| (CX + 5..W as i32).rev().find(|&x| c.get(x, y) == Ink::Skin))
            };
            assert_eq!(hand(0.0), None);
            assert!(matches!((hand(0.45), hand(0.75)), (Some(a), Some(b)) if b > a));
            assert_eq!(hand(1.7), None);
            for i in 0..=120 {
                assert_eq!(opening(i as f64 / 60.0).clipped, 0);
            }
        }
    }

    #[test]
    fn pausing_stops_blinks_and_shimmer_even_without_a_beat() {
        for st in [focus(), Status::default()] {
            let paused = Status { paused: true, ..st };
            assert_eq!(frame(&paused, 4.0, 0.5), frame(&paused, 4.2, 2.0));
            let ending = Status { ending: true, ..paused };
            assert_ne!(frame(&ending, 4.0, 0.15), frame(&ending, 4.0, 0.45));
        }
    }

    #[test]
    fn moves_follow_the_music() {
        let st = focus();
        let b = Beat::new(&st, 10.0);
        assert!(choose(&st, &b).dances());
        assert_eq!(choose(&Status { paused: true, ..st }, &b), Move::Idle);
        assert_eq!(choose(&Status { ending: true, ..st }, &b), Move::Wave);
        assert_eq!(choose(&Status { ending: true, paused: true, ..st }, &b), Move::Wave);
        assert_eq!(choose(&Status { ending: true, finished: true, ..st }, &b), Move::Idle);
        assert_eq!(choose(&Status { groove: 0.0, ..st }, &b), Move::Sway);
        assert_eq!(choose(&Status { section: "float", ..st }, &b), Move::Sway);
        assert_eq!(choose(&Status { groove: 0.4, ..st }, &b), Move::Bounce);
        // A new move every 8 bars.
        let moves: Vec<Move> = (0..3).map(|p| choose(&st, &Beat::new(&st, 32.0 * p as f64 + 1.0))).collect();
        assert_eq!(moves, [Move::Bounce, Move::Pump, Move::Step]);
    }

    #[test]
    fn every_pose_stays_on_the_canvas() {
        let st = focus();
        for m in ALL {
            // Include the short arm sweeps and the hop at the end of the phrase.
            for i in 0..(PHRASE as usize * 32) {
                let b = Beat::new(&st, i as f64 / 32.0);
                let mut p = pose(m, &b, i as f64 * 0.1);
                for swing in [-1, 0, 1] {
                    p.swing = swing;
                    assert_eq!(draw(&p).clipped, 0, "{m:?} at beat {}", b.pos);
                }
            }
        }
    }

    /// `DANCER_SHEET=out.ppm cargo test sheet -- --ignored` draws every move through two bars,
    /// one row per move, for eyeballing the pixel art.
    #[test]
    #[ignore]
    fn sheet() {
        let path = std::env::var("DANCER_SHEET").expect("set DANCER_SHEET to an output .ppm path");
        let bg: Rgb = std::env::var("DANCER_BG").ok().map_or((24, 24, 28), |v| {
            let n = u32::from_str_radix(v.trim_start_matches('#'), 16).unwrap();
            ((n >> 16) as u8, (n >> 8) as u8, n as u8)
        });
        let st = focus();
        let (scale, gap, cols) = (6usize, 4usize, 17usize);
        let (fw, fh) = (W * scale + gap, H * scale + gap);
        let (iw, ih) = (fw * cols, fh * ALL.len());
        let mut img = vec![bg; iw * ih];
        for (r, &m) in ALL.iter().enumerate() {
            for col in 0..cols {
                // Two bars in eighths, then the phrase's last beat.
                let pos = if col == cols - 1 { PHRASE - 0.9 } else { col as f64 * 0.5 + 0.02 };
                let b = Beat::new(&st, pos);
                let p = pose(m, &b, col as f64 * 0.13);
                let c = draw(&p);
                let look = Look::new(&b, m, st.groove);
                for y in 0..H {
                    for x in 0..W {
                        if let Some(rgb) = look.rgb(c.px[y][x]) {
                            for sy in 0..scale {
                                for sx in 0..scale {
                                    img[(r * fh + y * scale + sy) * iw + col * fw + x * scale + sx] = rgb;
                                }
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
