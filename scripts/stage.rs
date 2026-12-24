//! A silent preview. Import the terminal's drawing code directly, without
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
fn snapshot(scene: u32) -> Status {
    let (mode, section, bpm) = match scene {
        1 => ("focus", "pulse", 120.0),
        2 => ("focus", "float", 0.0),
        3 => ("study", "beat", 80.0),
        4 => ("deep", "groove", 122.0),
        5 => ("noise", "brown", 0.0),
        6 => ("relax", "float", 0.0),
        7 => ("reading", "arpeggios", 120.0),
        8 => ("tones", "", 0.0),
        9 => ("binaural", "", 0.0),
        _ => ("focus", "groove", 120.0),
    };
    let mut st = Status {
        mode,
        section,
        bpm,
        ..Status::default()
    };
    if bpm > 0.0 {
        st.kick = 0x1111;
        st.snap = 1 << 4 | 1 << 12;
        st.groove = 1.0;
    }
    st
}

// Keep the CLI's one-pixel gap around the silhouette. Its renderer positions
// Claudia at the left edge of the panel, so center that part on the web stage.
fn center(px: &mut Pixels, sprite: &dancer::Sprite) {
    let (x0, y0) = ((px.w - dancer::W) / 2, (px.h - sprite.len()) / 2);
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
pub extern "C" fn draw(w: usize, h: usize, scene: u32, seconds: f64, reset: bool) -> *const u8 {
    if !(dancer::W..=512).contains(&w) || !(dancer::ROWS * 2..=128).contains(&h) {
        return std::ptr::null();
    }
    STAGE.with(|cell| {
        let mut stage = cell.borrow_mut();
        if reset {
            stage.backdrop = Visuals::new();
        }
        let layout = Layout {
            w,
            h,
            stage: ((w - 1) as f32 / 2.0, (h - 1) as f32 / 2.0),
            // The browser draws the text below the picture.
            text: Rect {
                x0: -10.0,
                x1: -10.0,
                y0: -10.0,
                y1: -10.0,
            },
        };
        let status = snapshot(scene);
        let position = seconds * status.bpm as f64 / 60.0;
        // Start with a fully lit backdrop while preserving Claudia's greeting.
        let mut pixels = stage
            .backdrop
            .render(&status, position, seconds + 1.5, &layout);
        center(&mut pixels, &dancer::frame(&status, position, seconds));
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
