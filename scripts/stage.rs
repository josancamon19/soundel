//! Import the terminal's drawing code directly, without
//! linking the CLI, playback engine, platform integrations or sound generators.
#![allow(dead_code)]
#[path = "../src/dancer.rs"]
mod dancer;
#[path = "../src/engine.rs"]
mod engine;
#[path = "../src/pixels.rs"]
mod pixels;
#[path = "../src/visuals.rs"]
mod visuals;

use engine::Status;
use pixels::Pixels;
use std::cell::RefCell;
use visuals::{Layout, Rect, Visuals};

struct Stage {
    backdrop: Visuals,
    rgba: Vec<u8>,
}

thread_local! {
    static STAGE: RefCell<Stage> = RefCell::new(Stage {
        backdrop: Visuals::new(),
        rgba: Vec::new(),
    });
}

// Use the same sample positions and cues as the CLI's visual tests.
// The preview clock only controls the sprite and background.
fn snapshot(scene: u32, pulse: bool, structure: f32, intensity: f32) -> Status {
    let mut st = Status {
        mode: "focus",
        section: match scene {
            0 => "groove",
            2 => "float",
            _ => "pulse",
        },
        x: structure,
        y: intensity,
        ..Status::default()
    };
    if pulse {
        st.bpm = 120.0;
        st.kick = 0x1111;
        st.snap = 1 << 4 | 1 << 12;
        st.groove = 1.0;
    }
    st
}

// Keep the CLI's one-pixel gap around the silhouette. Its renderer positions
// Claudia at the left edge, so translate her to the web layout's stage.
fn place(px: &mut Pixels, sprite: &dancer::Sprite, x0: usize, y0: usize) {
    let mut tile = Pixels::new(dancer::W, sprite.len());
    for y in 0..tile.h {
        for x in 0..tile.w {
            tile.set(x, y, px.get(x + x0, y + y0));
        }
    }
    tile.overlay(sprite);
    for y in 0..tile.h {
        for x in 0..tile.w {
            px.set(x + x0, y + y0, tile.get(x, y));
        }
    }
}

/// Returns an RGBA buffer in WebAssembly memory, valid until the next draw.
#[no_mangle]
pub extern "C" fn draw(
    w: usize,
    h: usize,
    col: usize,
    row: usize,
    scene: u32,
    seconds: f64,
    playback: f64,
    pulse: bool,
    structure: f32,
    intensity: f32,
    reset: bool,
) -> *const u8 {
    if !(dancer::W..=512).contains(&w) || !(dancer::ROWS * 2..=256).contains(&h) {
        return std::ptr::null();
    }
    STAGE.with(|cell| {
        let mut stage = cell.borrow_mut();
        if reset {
            stage.backdrop = Visuals::new();
        }
        let left = col.min(w - dancer::W);
        let top = row.min(h - dancer::ROWS * 2);
        let layout = Layout {
            w,
            h,
            stage: (
                (left + dancer::W / 2) as f32,
                top as f32 + dancer::ROWS as f32 - 0.5,
            ),
            // The browser shades the area behind the controls.
            text: Rect {
                x0: -10.0,
                x1: -10.0,
                y0: -10.0,
                y1: -10.0,
            },
        };
        let status = snapshot(scene, pulse, structure, intensity);
        let position = playback * status.bpm as f64 / 60.0;
        // Start with a fully lit backdrop while preserving Claudia's greeting.
        let mut pixels = stage
            .backdrop
            .render(&status, position, seconds + 1.5, &layout);
        place(
            &mut pixels,
            &dancer::frame(&status, position, seconds),
            left,
            top,
        );
        stage.rgba.resize(w * h * 4, 0);
        for (index, rgba) in stage.rgba.chunks_exact_mut(4).enumerate() {
            let color = match pixels.get(index % w, index / w) {
                Some((r, g, b)) => [r, g, b, 255],
                None => [0; 4],
            };
            rgba.copy_from_slice(&color);
        }
        stage.rgba.as_ptr()
    })
}
