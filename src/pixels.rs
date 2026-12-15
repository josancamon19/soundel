//! Pictures in the terminal: two pixels per cell, drawn with half blocks (the top pixel is the
//! foreground of `▀`, the bottom one its background), with text laid over them.

use std::fmt::Write;

pub type Rgb = (u8, u8, u8);

/// A `w × h` picture. `None` leaves the terminal's own background showing.
#[derive(Clone, PartialEq, Debug)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    px: Vec<Option<Rgb>>,
}

impl Pixels {
    pub fn new(w: usize, h: usize) -> Self {
        Pixels { w, h, px: vec![None; w * h] }
    }

    pub fn get(&self, x: usize, y: usize) -> Option<Rgb> {
        if x < self.w && y < self.h {
            self.px[y * self.w + x]
        } else {
            None
        }
    }

    pub fn set(&mut self, x: usize, y: usize, c: Option<Rgb>) {
        if x < self.w && y < self.h {
            self.px[y * self.w + x] = c;
        }
    }

    /// Leave one pixel of negative space around the silhouette so even a white
    /// wave crest can pass behind a moving sleeve without swallowing it.
    pub fn overlay<const W: usize>(&mut self, sprite: &[[Option<Rgb>; W]]) {
        for (y, row) in sprite.iter().enumerate() {
            for (x, &c) in row.iter().enumerate() {
                if c.is_some()
                    || (x > 0 && row[x - 1].is_some())
                    || (x + 1 < W && row[x + 1].is_some())
                    || (y > 0 && sprite[y - 1][x].is_some())
                    || (y + 1 < sprite.len() && sprite[y + 1][x].is_some())
                {
                    self.set(x, y, c);
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Normal,
    Bold,
    Dim,
}

/// Compare the colors the terminal will actually display. Small changes in an RGB
/// fade can leave many cells unchanged in the 256-color palette.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Color {
    Rgb(Rgb),
    Indexed(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    ch: char,
    fg: Option<Color>,
    bg: Option<Color>,
    weight: Weight,
}

impl Cell {
    pub fn pixels(top: Option<Rgb>, bottom: Option<Rgb>, truecolor: bool) -> Self {
        let color = |rgb| if truecolor { Color::Rgb(rgb) } else { Color::Indexed(xterm256(rgb)) };
        let (ch, fg, bg) = match (top.map(color), bottom.map(color)) {
            (None, None) => (' ', None, None),
            (Some(t), None) => ('▀', Some(t), None),
            (None, Some(b)) => ('▄', Some(b), None),
            (Some(t), Some(b)) if t == b => ('█', Some(t), None),
            (Some(t), Some(b)) => ('▀', Some(t), Some(b)),
        };
        Self { ch, fg, bg, weight: Weight::Normal }
    }

    pub fn text(ch: char, weight: Weight) -> Self {
        Self { ch, fg: None, bg: None, weight }
    }
}

/// Only changed runs of cells need to cross the terminal connection. Each row starts
/// and ends with the default colors, even when an update begins halfway along it.
pub struct Row {
    s: String,
    fg: Option<Color>,
    bg: Option<Color>,
    weight: Weight,
}

impl Row {
    fn new() -> Self {
        Row { s: String::new(), fg: None, bg: None, weight: Weight::Normal }
    }

    pub fn diff(previous: &[Cell], next: &[Cell]) -> String {
        let resized = previous.len() != next.len();
        let mut r = Self::new();
        let mut reposition = true;
        for (x, &cell) in next.iter().enumerate() {
            if !resized && previous[x] == cell {
                reposition = true;
                continue;
            }
            if reposition {
                write!(r.s, "\x1b[{}G", x + 1).unwrap();
                reposition = false;
            }
            r.push(cell);
        }
        r.finish()
    }

    fn push(&mut self, cell: Cell) {
        if cell.bg != self.bg {
            self.color(48, cell.bg);
            self.bg = cell.bg;
        }
        // A blank looks the same in any foreground color and weight.
        if cell.ch != ' ' {
            if cell.fg.is_some() {
                self.weight(Weight::Normal);
            }
            if cell.fg != self.fg {
                self.color(38, cell.fg);
                self.fg = cell.fg;
            }
            if cell.fg.is_none() {
                self.weight(cell.weight);
            }
        }
        self.s.push(cell.ch);
    }

    fn finish(mut self) -> String {
        if !self.s.is_empty() {
            self.s += "\x1b[0m";
        }
        self.s
    }

    fn weight(&mut self, w: Weight) {
        if w != self.weight {
            if self.weight != Weight::Normal {
                self.s += "\x1b[22m";
            }
            match w {
                Weight::Bold => self.s += "\x1b[1m",
                Weight::Dim => self.s += "\x1b[2m",
                Weight::Normal => {}
            }
            self.weight = w;
        }
    }

    fn color(&mut self, layer: u8, color: Option<Color>) {
        match color {
            None => write!(self.s, "\x1b[{}m", layer + 1),
            Some(Color::Rgb((r, g, b))) => write!(self.s, "\x1b[{layer};2;{r};{g};{b}m"),
            Some(Color::Indexed(index)) => write!(self.s, "\x1b[{layer};5;{index}m"),
        }
        .unwrap();
    }
}

/// Nearest color in the xterm 256-color palette (6×6×6 cube or gray ramp).
fn xterm256((r, g, b): Rgb) -> u8 {
    const LEVELS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let level = |v: u8| (0..6).min_by_key(|&i| (LEVELS[i] - v as i32).abs()).unwrap();
    let (ri, gi, bi) = (level(r), level(g), level(b));
    let dist = |c: (i32, i32, i32)| (c.0 - r as i32).pow(2) + (c.1 - g as i32).pow(2) + (c.2 - b as i32).pow(2);
    let cube = dist((LEVELS[ri], LEVELS[gi], LEVELS[bi]));
    let avg = (r as i32 + g as i32 + b as i32) / 3;
    let gray = ((avg - 8 + 5) / 10).clamp(0, 23);
    let gv = 8 + 10 * gray;
    if dist((gv, gv, gv)) < cube {
        232 + gray as u8
    } else {
        16 + 36 * ri as u8 + 6 * gi as u8 + bi as u8
    }
}

/// Whether the terminal takes 24-bit color.
pub fn truecolor() -> bool {
    let colorterm = std::env::var("COLORTERM").unwrap_or_default();
    colorterm.contains("truecolor") || colorterm.contains("24bit")
}

/// Whether the terminal says it has a light background (`COLORFGBG`, set by iTerm2, Konsole,
/// rxvt and others). Unknown counts as dark.
pub fn light_background() -> bool {
    let v = std::env::var("COLORFGBG").unwrap_or_default();
    let bg = v.rsplit(';').next().and_then(|b| b.parse::<u8>().ok());
    matches!(bg, Some(7) | Some(9..=15))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visible(s: &str) -> usize {
        let mut n = 0;
        let mut esc = false;
        for ch in s.chars() {
            match (esc, ch) {
                (false, '\x1b') => esc = true,
                (true, 'm') => esc = false,
                (true, _) => {}
                (false, _) => n += 1,
            }
        }
        n
    }

    #[test]
    fn rows_are_one_cell_per_column() {
        let red = Some((255, 0, 0));
        let blue = Some((0, 0, 255));
        for truecolor in [true, false] {
            let mut r = Row::new();
            for (t, b) in [(None, None), (red, None), (None, blue), (red, red), (red, blue)] {
                r.push(Cell::pixels(t, b, truecolor));
            }
            for ch in "hi".chars() {
                r.push(Cell::text(ch, Weight::Bold));
            }
            r.push(Cell::pixels(blue, None, truecolor));
            assert_eq!(visible(&r.finish()), 8);
        }
    }

    #[test]
    fn colors_are_sent_only_when_they_change() {
        let red = Some((255, 0, 0));
        let mut r = Row::new();
        for _ in 0..4 {
            r.push(Cell::pixels(red, red, true));
        }
        assert_eq!(r.finish(), "\x1b[38;2;255;0;0m████\x1b[0m");
        let mut r = Row::new();
        r.push(Cell::text('a', Weight::Dim));
        r.push(Cell::pixels(red, None, true));
        r.push(Cell::text('b', Weight::Dim));
        assert_eq!(r.finish(), "\x1b[2ma\x1b[22m\x1b[38;2;255;0;0m▀\x1b[39m\x1b[2mb\x1b[0m");
    }

    #[test]
    fn changed_runs_reposition_and_erase_old_pixels() {
        let blank = Cell::pixels(None, None, true);
        let pixel = Cell::pixels(Some((8, 16, 32)), None, true);
        let text = Cell::text('x', Weight::Bold);
        let before = [pixel, blank, text, pixel];
        let after = [blank, pixel, text, blank];
        assert_eq!(Row::diff(&before, &before), "");
        assert_eq!(Row::diff(&before, &after), "\x1b[1G \x1b[38;2;8;16;32m▀\x1b[4G \x1b[0m");
        assert_eq!(Row::diff(&after, &[text]), "\x1b[1G\x1b[1mx\x1b[0m");
    }

    #[test]
    fn invisible_palette_changes_are_not_sent() {
        let make = |r, tc| Cell::pixels(Some((r, 0, 0)), None, tc);
        assert_eq!(Row::diff(&[make(254, false)], &[make(255, false)]), "");
        assert_ne!(make(254, true), make(255, true));
    }

    #[test]
    fn the_figure_has_a_clear_silhouette_over_bright_lines() {
        let mut px = Pixels::new(3, 3);
        let line = Some((180, 255, 255));
        let hand = Some((244, 215, 199));
        px.px.fill(line);
        let mut sprite = [[None; 3]; 3];
        sprite[1][1] = hand;
        px.overlay(&sprite);
        assert_eq!(px.get(1, 1), hand);
        for (x, y) in [(1, 0), (0, 1), (2, 1), (1, 2)] {
            assert_eq!(px.get(x, y), None);
        }
        assert_eq!(px.get(2, 2), line);
    }

    #[test]
    fn xterm256_maps_known_colors() {
        assert_eq!(xterm256((0, 0, 0)), 16);
        assert_eq!(xterm256((255, 255, 255)), 231);
        assert_eq!(xterm256((217, 119, 87)), 173);
        assert_eq!(xterm256((128, 128, 128)), 244);
    }
}
