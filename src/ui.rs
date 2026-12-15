//! Terminal front end: a live panel with keyboard control, Claudia dancing beside it and
//! psychedelic visuals behind them both, or a headless mode.

use std::collections::VecDeque;
use std::io::{self, Stdout, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MediaKeyCode};
use crossterm::style::Print;
use crossterm::{cursor, execute, queue, terminal};

use crate::dancer;
use crate::engine::{Direction, Status};
use crate::pixels::{self, Cell, Pixels, Row, Weight};
use crate::session::Command;
use crate::timefmt::clock;
use crate::visuals::{Layout, Rect, Visuals};

const TEXT_LINES: usize = 4;
const QUIT_GRACE: Duration = Duration::from_secs(4);
/// The small sprite gets two samples for every full-width redraw.
const VISUAL_FPS: u32 = 30;
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / (2 * VISUAL_FPS as u64));
/// Columns between the dancer and the text.
const GAP: usize = 2;

pub struct UiOpts {
    /// Show Claudia dancing next to the panel.
    pub dancer: bool,
    /// Show the visuals behind her and the panel.
    pub visuals: bool,
    /// Seconds to delay both (negative: advance) if they look off the beat.
    pub dancer_delay: f64,
}

struct RawGuard;

impl Drop for RawGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(io::stdout(), cursor::Show);
    }
}

pub fn interactive(
    tx: &Sender<Command>,
    status: &Arc<Mutex<Status>>,
    finished: &Arc<AtomicBool>,
    opts: &UiOpts,
) -> Result<()> {
    let mut out = io::stdout();
    let (cols, rows) = terminal::size().unwrap_or((80, 24));
    let room = rows as usize > dancer::ROWS + 2 && cols as usize >= dancer::W + GAP + 40;
    // Neon on black: a light terminal keeps only Claudia.
    let visuals = opts.visuals && !pixels::light_background();
    let stage = (room && (opts.dancer || visuals)).then(|| Stage {
        dancer: opts.dancer,
        visuals: visuals.then(Visuals::new),
        backdrop: None,
    });
    let lines = if stage.is_some() { dancer::ROWS } else { TEXT_LINES };
    terminal::enable_raw_mode()?;
    let _guard = RawGuard;
    execute!(out, cursor::Hide)?;
    for _ in 0..lines {
        write!(out, "\r\n")?;
    }
    execute!(out, cursor::MoveUp(lines as u16), cursor::SavePosition)?;

    let mut screen = Screen {
        drawn: vec![vec![]; lines],
        text_top: (lines - TEXT_LINES) / 2,
        truecolor: pixels::truecolor(),
        stage,
    };
    let mut beat_clock = BeatClock::default();
    let start = Instant::now();
    let mut next_frame = start;
    let mut quit_at: Option<Instant> = None;
    loop {
        if finished.load(Ordering::Relaxed) || quit_at.is_some_and(|t| t.elapsed() > QUIT_GRACE) {
            break;
        }
        // Include painting time in the frame budget. A slow terminal skips old frames
        // instead of building up lag or sending a burst of catch-up frames.
        if event::poll(next_frame.saturating_duration_since(Instant::now()))? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Release {
                    continue;
                }
                let cmd = match k.code {
                    KeyCode::Left | KeyCode::Char('h') => Some(Command::Tune(-0.1, 0.0)),
                    KeyCode::Right | KeyCode::Char('l') => Some(Command::Tune(0.1, 0.0)),
                    KeyCode::Up | KeyCode::Char('k') => Some(Command::Tune(0.0, 0.1)),
                    KeyCode::Down | KeyCode::Char('j') => Some(Command::Tune(0.0, -0.1)),
                    KeyCode::Char('+') | KeyCode::Char('=') => Some(Command::Volume(0.05)),
                    KeyCode::Char('-') | KeyCode::Char('_') => Some(Command::Volume(-0.05)),
                    KeyCode::Char(' ') | KeyCode::Char('p') | KeyCode::Media(MediaKeyCode::PlayPause) => {
                        Some(Command::TogglePause)
                    }
                    KeyCode::Media(MediaKeyCode::Play) => Some(Command::Play),
                    KeyCode::Media(MediaKeyCode::Pause | MediaKeyCode::Stop) => Some(Command::Pause),
                    KeyCode::Char('r') if k.kind == KeyEventKind::Press => Some(Command::ToggleReading),
                    KeyCode::Char('n') | KeyCode::Media(MediaKeyCode::TrackNext) => {
                        Some(Command::Skip(Direction::Next))
                    }
                    KeyCode::Char('b') | KeyCode::Media(MediaKeyCode::TrackPrevious) => {
                        Some(Command::Skip(Direction::Previous))
                    }
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => Some(Command::Quit),
                    KeyCode::Char('q') | KeyCode::Esc => Some(Command::Quit),
                    _ => None,
                };
                if let Some(c) = cmd {
                    if matches!(c, Command::Quit) && quit_at.is_none() {
                        quit_at = Some(Instant::now());
                    }
                    let _ = tx.send(c);
                }
            }
        }
        let now = Instant::now();
        if now < next_frame {
            continue;
        }
        next_frame += FRAME;
        if next_frame <= now {
            next_frame = now + FRAME;
        }
        let st = *status.lock().unwrap();
        beat_clock.push(&st);
        let heard = heard(&mut beat_clock, &st, opts.dancer_delay);
        screen.draw(&mut out, &st, &heard, start.elapsed().as_secs_f64())?;
    }
    // Playback can finish before its last status snapshot has reached the delay queue.
    let st = Status { finished: true, ..*status.lock().unwrap() };
    screen.draw(&mut out, &st, &(st, st.beats), start.elapsed().as_secs_f64())?;
    execute!(out, cursor::RestorePosition, cursor::MoveDown(lines as u16 - 1))?;
    write!(out, "\r\n")?;
    out.flush()?;
    Ok(())
}

pub fn headless(tx: Sender<Command>, finished: &Arc<AtomicBool>) -> Result<()> {
    let quit = Arc::new(AtomicBool::new(false));
    let q = quit.clone();
    ctrlc::set_handler(move || {
        let _ = tx.send(Command::Quit);
        q.store(true, Ordering::Relaxed);
    })?;
    let mut quit_since: Option<Instant> = None;
    while !finished.load(Ordering::Relaxed) {
        if quit.load(Ordering::Relaxed) && quit_since.get_or_insert_with(Instant::now).elapsed() > QUIT_GRACE {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// The snapshot being heard right now (shifted by the user's delay) and the beat position.
fn heard(beat_clock: &mut BeatClock, latest: &Status, delay: f64) -> (Status, f64) {
    let now = Instant::now();
    let at = if delay >= 0.0 {
        now.checked_sub(Duration::from_secs_f64(delay)).unwrap_or(now)
    } else {
        now + Duration::from_secs_f64(-delay)
    };
    beat_clock.at(at).unwrap_or((*latest, latest.beats))
}

/// Status snapshots replayed when their audio reaches the listener, so the dancer follows what
/// you hear rather than what the engine is rendering 20–200 ms ahead of it.
#[derive(Default)]
struct BeatClock {
    queue: VecDeque<Status>,
}

impl BeatClock {
    fn push(&mut self, st: &Status) {
        let Some(heard) = st.heard_at else { return };
        if self.queue.back().and_then(|b| b.heard_at).is_some_and(|last| last >= heard) {
            return;
        }
        self.queue.push_back(*st);
        if self.queue.len() > 256 {
            self.queue.pop_front();
        }
    }

    /// The snapshot being heard at `t`, and the beat position at `t`.
    fn at(&mut self, t: Instant) -> Option<(Status, f64)> {
        while self.queue.len() > 1 && self.queue[1].heard_at.is_some_and(|h| h <= t) {
            self.queue.pop_front();
        }
        let s = *self.queue.front()?;
        let heard = s.heard_at?;
        let dt = if t >= heard { (t - heard).as_secs_f64() } else { -(heard - t).as_secs_f64() };
        let beats = if s.paused { s.beats } else { s.beats + dt * s.bpm as f64 / 60.0 };
        Some((s, beats))
    }
}

/// Claudia and the visuals behind her, left of the text.
struct Stage {
    dancer: bool,
    visuals: Option<Visuals>,
    /// Last backdrop and its frame number on the playback timeline.
    backdrop: Option<(Pixels, u64)>,
}

impl Stage {
    fn paint(&mut self, (st, beats): &(Status, f64), t: f64, layout: &Layout) -> Pixels {
        if let Some(v) = self.visuals.as_mut() {
            let tick = (t * VISUAL_FPS as f64) as u64;
            let moving = !st.paused || !v.frozen() || st.ending;
            let stale = self
                .backdrop
                .as_ref()
                .is_none_or(|(b, last)| (b.w, b.h) != (layout.w, layout.h) || st.finished || (tick != *last && moving));
            if stale {
                self.backdrop = Some((v.render(st, *beats, t, layout), tick));
            }
        }
        let mut px = self.backdrop.as_ref().map_or_else(|| Pixels::new(layout.w, layout.h), |(b, _)| b.clone());
        if self.dancer {
            px.overlay(&dancer::frame(st, *beats, t));
        }
        px
    }
}

/// Remember the displayed cells to avoid redrawing still parts of the panel.
struct Screen {
    drawn: Vec<Vec<Cell>>,
    text_top: usize,
    truecolor: bool,
    /// Claudia and the visuals, when there's room for them.
    stage: Option<Stage>,
}

impl Screen {
    fn draw(&mut self, out: &mut Stdout, st: &Status, heard: &(Status, f64), t: f64) -> Result<()> {
        let width = match terminal::size() {
            Ok((w, _)) if w > 0 => w as usize,
            _ => 80,
        };
        // A terminal narrowed since we started keeps the text and drops the stage.
        let stage = self.stage.as_mut().filter(|_| width >= dancer::W + GAP + 40);
        let left = if stage.is_some() { dancer::W + GAP } else { 0 };
        let room = width.saturating_sub(left + 1);
        let text: Vec<(Vec<char>, Weight)> =
            panel(st, room.min(76)).into_iter().map(|(s, w)| (s.chars().take(room).collect(), w)).collect();
        let lines = self.drawn.len();
        // The last column stays empty: printing there would leave the cursor waiting to wrap.
        let (w, h) = (width - 1, 2 * lines);
        let px = if let Some(stage) = stage {
            let text_w = text.iter().map(|(s, _)| s.len()).max().unwrap_or(0);
            let text = Rect {
                x0: left as f32,
                x1: (left + text_w) as f32 - 1.0,
                y0: (2 * self.text_top) as f32,
                y1: (2 * (self.text_top + TEXT_LINES)) as f32 - 1.0,
            };
            let layout = Layout { w, h, stage: (dancer::CX as f32, h as f32 / 2.0 - 0.5), text };
            stage.paint(heard, t, &layout)
        } else {
            Pixels::new(w, h)
        };
        let mut changed = false;
        let mut row = Vec::with_capacity(px.w);
        for (i, previous) in self.drawn.iter_mut().enumerate() {
            let line = i.checked_sub(self.text_top).and_then(|j| text.get(j));
            let text_at = |x: usize| {
                let (s, w) = line?;
                let ch = *s.get(x.checked_sub(left)?)?;
                (ch != ' ').then_some((ch, *w))
            };
            row.clear();
            for x in 0..px.w {
                row.push(match text_at(x) {
                    Some((ch, w)) => Cell::text(ch, w),
                    None => Cell::pixels(px.get(x, 2 * i), px.get(x, 2 * i + 1), self.truecolor),
                });
            }
            if row == *previous {
                continue;
            }
            if !changed {
                queue!(out, terminal::BeginSynchronizedUpdate)?;
                changed = true;
            }
            queue!(out, cursor::RestorePosition)?;
            if i > 0 {
                queue!(out, cursor::MoveDown(i as u16))?;
            }
            queue!(out, Print(Row::diff(previous, &row)))?;
            if previous.len() != row.len() {
                queue!(out, terminal::Clear(terminal::ClearType::UntilNewLine))?;
            }
            std::mem::swap(previous, &mut row);
        }
        if changed {
            queue!(out, terminal::EndSynchronizedUpdate)?;
            out.flush()?;
        }
        Ok(())
    }
}

/// The text lines; `cols` is where the clock is right-aligned.
fn panel(st: &Status, cols: usize) -> Vec<(String, Weight)> {
    let mut head = format!(" ◉ {}", st.mode.to_uppercase());
    if st.bpm > 0.0 {
        head += &format!(" · {:.0} BPM", st.bpm);
    }
    if st.value > 0.0 {
        head += &format!(" · {:.0} {}", st.value, st.value_unit);
    }
    // Reserve the clock and the section name before adding longer descriptions.
    let time = clock(st.elapsed);
    let room = cols.saturating_sub(head.chars().count() + time.len() + 1);
    let section_width = if st.section.is_empty() { 0 } else { 3 + st.section.chars().count() };
    let root_width = if st.root.is_empty() { 0 } else { 8 + st.root.chars().count() };
    let show_key = !st.key.is_empty() && 3 + st.key.chars().count() + root_width + section_width <= room;
    if show_key {
        head += &format!(" · {}", st.key);
    }
    if !st.root.is_empty() && root_width + section_width <= room {
        head += if show_key { ", root " } else { " · root " };
        head += st.root;
    }
    if !st.section.is_empty() && section_width <= room {
        head += &format!(" · {}", st.section);
    }
    if !st.beat.is_empty() && head.chars().count() + 3 + st.beat.chars().count() + time.len() < cols {
        head += &format!(" · {}", st.beat);
    }
    let pad = cols.saturating_sub(head.chars().count() + time.len()).max(1);
    head += &" ".repeat(pad);
    head += &time;

    let (x, y) = (slider(st.x), slider(st.y));
    let tune = if cols < 52 {
        format!("   ←→ {x}  ↑↓ {y}  {:>3.0}%", st.volume * 100.0)
    } else if cols < 76 {
        format!("   ←→ {x}  ↑↓ {y}  vol {}", volume(st.volume))
    } else {
        format!(
            "   {} {x} {}  {} {y} {}  vol {}",
            st.x_labels.0,
            st.x_labels.1,
            st.y_labels.0,
            st.y_labels.1,
            volume(st.volume)
        )
    };

    let mut info = vec![];
    let compact = st.timer.is_some() && (cols < 75 || (st.paused && st.ends_in.is_some()));
    if st.paused {
        info.push("paused".into());
    }
    if !compact && !st.phase.is_empty() {
        info.push(st.phase.to_string());
    }
    if let Some((phase, left, round, rounds)) = st.timer {
        info.push(if compact {
            format!("{phase} {}", clock(left))
        } else {
            format!("timer: {phase}, {} left (round {round}/{rounds})", clock(left))
        });
    }
    if let Some(e) = st.ends_in {
        let label = if compact { "end" } else { "ends in" };
        info.push(format!("{label} {}", clock(e)));
    }
    if st.ending {
        info.push("fading out".into());
    }
    let info = format!("   {}", info.join(" · "));
    let play = match (cols, st.paused) {
        (0..=45, _) => "space",
        (_, true) => "space resume",
        _ => "space pause",
    };
    let reading = match st.mode {
        "focus" => " r reading",
        "reading" => " r focus",
        _ => "",
    };
    let help = if cols >= 75 {
        let skip = if st.has_sections() { "   b/n prev/next" } else { "" };
        let gap = if reading.is_empty() { "" } else { "  " };
        format!("   ←→ ↑↓ tune   +/- vol   {play}{skip}{gap}{reading}   q quit")
    } else {
        let skip = if st.has_sections() { " b/n" } else { "" };
        format!("   ←→ ↑↓ +/- {play}{skip}{reading} q quit")
    };
    vec![(head, Weight::Bold), (tune, Weight::Normal), (info, Weight::Normal), (help, Weight::Dim)]
}

fn slider(v: f32) -> String {
    let n = 11;
    let pos = (v.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize;
    (0..n).map(|i| if i == pos { '●' } else { '─' }).collect()
}

fn volume(v: f32) -> String {
    let n = 8;
    let k = ((v / 1.5).clamp(0.0, 1.0) * n as f32).round() as usize;
    format!("{}{} {:>3.0}%", "█".repeat(k), "░".repeat(n - k), v * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_shows_the_essentials() {
        let st = Status {
            mode: "focus",
            bpm: 120.0,
            key: "C pentatonic",
            root: "G",
            section: "pulse",
            beat: "four on the floor",
            phase: "in flow",
            elapsed: 125.0,
            timer: Some(("focus", 600.0, 2, 4)),
            ..Status::default()
        };
        let p = panel(&st, 76);
        assert!(p[0].0.contains("FOCUS · 120 BPM · C pentatonic, root G · pulse · four on the floor"));
        assert!(p[0].0.ends_with("02:05"));
        assert!(p[1].0.contains("Fluid ─────●───── Structured"));
        assert!(p[2].0.contains("timer: focus, 10:00 left (round 2/4)"));
    }

    #[test]
    fn panel_offers_resume_when_paused_and_navigation_only_in_section_modes() {
        let mut st = Status { mode: "focus", ..Status::default() };
        assert!(panel(&st, 76)[3].0.contains("space pause   b/n prev/next"));
        st.paused = true;
        assert!(panel(&st, 76)[3].0.contains("space resume"));
        for mode in ["noise", "tones", "binaural"] {
            st.mode = mode;
            assert!(!panel(&st, 76)[3].0.contains("b/n"));
        }
    }

    #[test]
    fn reading_fits_beside_the_dancer_without_losing_the_clock_or_volume() {
        let st = Status {
            mode: "reading",
            bpm: 120.0,
            key: "C pentatonic",
            root: "G",
            section: "arpeggios",
            beat: "four on the floor",
            phase: "in flow",
            elapsed: 325.0,
            timer: Some(("focus", 600.0, 2, 4)),
            ends_in: Some(1200.0),
            paused: true,
            ..Status::default()
        };
        for cols in [39, 54, 76] {
            let p = panel(&st, cols);
            for (line, _) in &p {
                assert!(line.chars().count() <= cols, "{cols} columns: {line}");
            }
            assert!(p[0].0.contains("READING") && p[0].0.ends_with("05:25"));
            assert!(p[1].0.ends_with("80%"));
            assert!(p[2].0.contains("paused") && p[2].0.contains("10:00") && p[2].0.contains("20:00"));
        }
    }

    #[test]
    fn reading_shortcut_is_only_offered_for_focus_and_reading() {
        for (mode, key) in [("focus", "r reading"), ("reading", "r focus")] {
            let st = Status { mode, ..Status::default() };
            for cols in [39, 54, 76] {
                let help = &panel(&st, cols)[3].0;
                assert!(help.contains(key));
                assert!(help.contains("q quit"));
                assert!(help.chars().count() <= cols, "{cols} columns: {help}");
            }
        }
        let st = Status { mode: "relax", ..Status::default() };
        assert!(!panel(&st, 76)[3].0.contains("r reading"));
    }

    #[test]
    fn beat_clock_plays_snapshots_when_they_are_heard() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let snap = |beats: f64, section: &'static str, at: u64| Status {
            bpm: 120.0,
            beats,
            section,
            heard_at: Some(ms(at)),
            ..Status::default()
        };
        let mut c = BeatClock::default();
        c.push(&snap(10.0, "pulse", 200));
        c.push(&snap(10.1, "groove", 250));
        c.push(&snap(10.1, "groove", 250)); // the same snapshot read twice
        assert_eq!(c.queue.len(), 2);
        // Before anything is heard, extrapolate backwards from the first snapshot.
        let (s, beats) = c.at(ms(100)).unwrap();
        assert_eq!(s.section, "pulse");
        assert!((beats - 9.8).abs() < 1e-9);
        // Between snapshots, the earlier one plays on; 120 BPM is 2 beats a second.
        let (s, beats) = c.at(ms(240)).unwrap();
        assert_eq!(s.section, "pulse");
        assert!((beats - 10.08).abs() < 1e-9);
        let (s, beats) = c.at(ms(300)).unwrap();
        assert_eq!(s.section, "groove");
        assert!((beats - 10.2).abs() < 1e-9);
        assert_eq!(c.queue.len(), 1);
    }

    #[test]
    fn a_paused_clock_stands_still() {
        let t0 = Instant::now();
        let mut c = BeatClock::default();
        c.push(&Status { bpm: 120.0, beats: 4.0, paused: true, heard_at: Some(t0), ..Status::default() });
        let (_, beats) = c.at(t0 + Duration::from_secs(3)).unwrap();
        assert_eq!(beats, 4.0);
    }

    #[test]
    fn a_cached_backdrop_resizes_and_clears_on_the_last_frame() {
        let mut stage = Stage { dancer: false, visuals: Some(Visuals::new()), backdrop: None };
        let st = Status { mode: "relax", section: "float", ..Status::default() };
        let mut layout =
            Layout { w: 90, h: 26, stage: (11.0, 12.5), text: Rect { x0: 25.0, x1: 85.0, y0: 8.0, y1: 15.0 } };
        let first = stage.paint(&(st, 0.0), 3.0, &layout);
        assert_ne!(first, Pixels::new(layout.w, layout.h));
        assert_eq!(first, stage.paint(&(st, 0.0), 3.01, &layout));
        layout.w = 110;
        let resized = stage.paint(&(st, 0.0), 3.02, &layout);
        assert_eq!(resized.w, 110);
        assert_ne!(resized, Pixels::new(layout.w, layout.h));
        let finished = Status { finished: true, ..st };
        assert_eq!(stage.paint(&(finished, 0.0), 3.02, &layout), Pixels::new(layout.w, layout.h));
    }
}
