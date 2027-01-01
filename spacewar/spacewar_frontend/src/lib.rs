//! Spacewar! 4.8 — shared frontend logic.
//!
//! `no_std` + `alloc`.  Provides [`GameRunner`] which drives the game
//! state machine one frame at a time via [`step()`], and a convenience
//! [`run()`] wrapper that loops until quit.
//!
//! Two usage patterns:
//!
//! * **Polling backends** (minifb): call [`run()`] which loops internally.
//! * **Event-loop backends** (winit): create a [`GameRunner`] and call
//!   [`step()`] from the event loop's `about_to_wait()` callback.

#![no_std]
#![deny(unsafe_code)]

#[macro_use]
extern crate alloc;
// `std` is available when `music` is enabled (via `spacewar_music` → `cpal`).
// Only used for `eprintln!` diagnostics.
#[cfg(feature = "music")]
extern crate std;

use alloc::string::String;
use alloc::vec::Vec;

use spacewar_core::{
    Controls, Display, Framebuffer, Game, Tint, MAX_PLAYERS, NUM_SLOTS,
};
#[cfg(feature = "music")]
use spacewar_core::{Entity, EntityTable, FP_ONE, SW5_STAR_WARP};
#[cfg(feature = "phosphor")]
use spacewar_phosphor::Phosphor;
#[cfg(not(feature = "phosphor"))]
use spacewar_raw::RawDisplay;
#[cfg(feature = "music")]
use spacewar_music::MusicPlayer;
#[cfg(feature = "music")]
use spacewar_music::fx::{AudioEvent, FxSender};

use ibm437::framebuffer::FbFont;

// ─────────────────────────────────────────────────────────────────────
// Public constants
// ─────────────────────────────────────────────────────────────────────

/// Historic frame period in microseconds (~26 Hz).
pub const FRAME_PERIOD_US: u64 = 38_400;

// ─────────────────────────────────────────────────────────────────────
// WindowBackend trait
// ─────────────────────────────────────────────────────────────────────

/// Abstraction over the windowing system.
pub trait WindowBackend {
    fn size(&self) -> (usize, usize);
    fn present(&mut self, buf: &[u32]);
    fn is_open(&self) -> bool;
    /// Rounds in a match, 1 to 31; 0 plays on without end.
    fn rounds(&self) -> u8 { 0 }
    fn read_controls(&mut self) -> Controls;
    fn read_sense(&self) -> u8;
    fn update_sense_switches(&mut self);
    fn esc_pressed(&mut self) -> bool;
    fn any_key_pressed(&self) -> bool;
    fn f8_toggled(&mut self) -> bool;
    fn wait_next_frame(&mut self) -> u32;
    /// Lines for the title screen about controls only this backend has.
    fn title_notes(&self) -> &[&str] { &[] }
}

// ─────────────────────────────────────────────────────────────────────
// Colour palette
// ─────────────────────────────────────────────────────────────────────

const COL_TITLE: u32     = 0x0066_FFAA;
const COL_HEADING: u32   = 0x0044_DD77;
const COL_TEXT: u32      = 0x0033_AA55;
const COL_KEY: u32       = 0x0066_FFCC;
const COL_DIM: u32       = 0x0018_6633;
const COL_SEPARATOR: u32 = 0x0011_4422;
const COL_BLINK: u32     = 0x0055_FF88;
const COL_P1: u32        = 0x00B4_D2FF;
const COL_P2: u32        = 0x00FF_66CC;
const COL_P1_DIM: u32    = 0x0045_5366;
const COL_P2_DIM: u32    = 0x0066_2244;
const COL_GOLD: u32      = 0x00FF_DD44;
const TITLE_BG: u32      = 0x0002_0504;

// ─────────────────────────────────────────────────────────────────────
// Max plots hint
// ─────────────────────────────────────────────────────────────────────

fn max_plots_per_frame() -> usize {
    let base = MAX_PLAYERS * spacewar_core::outline::SHAPE_VERTICES_MAX
        + MAX_PLAYERS * 16 + 20
        + (NUM_SLOTS - 2) + (NUM_SLOTS - 2) * 10 + 2;
    #[cfg(feature = "stars")]
    { base + spacewar_core::stars::STARS.len() }
    #[cfg(not(feature = "stars"))]
    { base }
}

// ─────────────────────────────────────────────────────────────────────
// Drawing helpers
// ─────────────────────────────────────────────────────────────────────

fn draw_rule(buf: &mut [u32], w: usize, font: &FbFont, y: usize, x0: usize, x1: usize, col: u32) {
    let n = (x1 - x0) / 8;
    let s: String = "-".repeat(n);
    font.draw_str(buf, w, x0, y, &s, col, None);
}

fn draw_centered(buf: &mut [u32], w: usize, font: &FbFont, y: usize, text: &str, col: u32) -> usize {
    let x = (w.saturating_sub(text.len() * 8)) / 2;
    font.draw_str(buf, w, x, y, text, col, None);
    x
}

fn draw_title_screen_static(buf: &mut [u32], w: usize, h: usize, notes: &[&str]) {
    buf.iter_mut().for_each(|p| *p = TITLE_BG);
    let bold = FbFont::bold_8x8();
    let font = FbFont::regular_8x8();
    let y0 = 120;
    draw_rule(buf, w, &font, y0, 200, 760, COL_SEPARATOR);
    draw_centered(buf, w, &bold, y0 + 24, "S P A C E W A R !", COL_TITLE);
    draw_centered(buf, w, &font, y0 + 48, "Version 4.8  --  July 1963", COL_HEADING);
    draw_centered(buf, w, &font, y0 + 64, "Re-created in Rust from the original PDP-1 source", COL_DIM);
    draw_rule(buf, w, &font, y0 + 88, 200, 760, COL_SEPARATOR);
    let y1 = y0 + 112;
    draw_centered(buf, w, &font, y1, "Original PDP-1 program by the MIT Tech Model Railroad Club", COL_DIM);
    draw_centered(buf, w, &font, y1 + 16, "S.Russell  M.Graetz  W.Wiitanen  P.Samson", COL_DIM);
    draw_centered(buf, w, &font, y1 + 28, "D.Edwards  B.Saunders  A.Kotok  S.Piner", COL_DIM);
    draw_centered(buf, w, &font, y1 + 52, "Rust port by Sebastien Bechet", COL_DIM);
    let y2 = y1 + 80;
    let (xl, xr) = (200, 520);
    draw_centered(buf, w, &bold, y2, "CONTROLS", COL_HEADING);
    let y3 = y2 + 28;
    bold.draw_str(buf, w, xl, y3, "Player 1", COL_KEY, None);
    bold.draw_str(buf, w, xr, y3, "Player 2", COL_KEY, None);
    for (i, (k1, a1, k2, a2)) in [
        ("X","rotate CCW","J / Left","rotate CCW"),("C","rotate CW","L / Right","rotate CW"),
        ("V","thrust","I / Up","thrust"),("B","fire","K / Down","fire"),
        ("X+C","hyperspace","J+L / L+R","hyperspace"),
    ].iter().enumerate() {
        let y = y3 + 20 + i * 16;
        font.draw_str(buf, w, xl, y, k1, COL_KEY, None);
        font.draw_str(buf, w, xl+96, y, a1, COL_TEXT, None);
        font.draw_str(buf, w, xr, y, k2, COL_KEY, None);
        font.draw_str(buf, w, xr+96, y, a2, COL_TEXT, None);
    }
    let y4 = y3 + 116;
    draw_centered(buf, w, &bold, y4, "SENSE SWITCHES", COL_HEADING);
    for (i, (k, d)) in [("F1","no angular inertia"),("F2","light central star"),
        ("F3","auto-fire"),("F4","hide starfield")].iter().enumerate() {
        font.draw_str(buf, w, xl, y4+24+i*16, k, COL_KEY, None);
        font.draw_str(buf, w, xl+40, y4+24+i*16, d, COL_TEXT, None);
    }
    let sw_right: &[(&str,&str)] = &[
        ("F5","star teleports (no kill)"),("F6","no gravity"),
        ("F7","no torpedo warp (default ON)"),
        #[cfg(feature = "music")] ("F8","mute/unmute music"),
    ];
    for (i, (k, d)) in sw_right.iter().enumerate() {
        font.draw_str(buf, w, xr, y4+24+i*16, k, COL_KEY, None);
        font.draw_str(buf, w, xr+40, y4+24+i*16, d, COL_TEXT, None);
    }
    for (i, note) in notes.iter().enumerate() {
        let (font, colour) = if i == 0 { (&bold, COL_HEADING) } else { (&font, COL_TEXT) };
        draw_centered(buf, w, font, y4 + 128 + i * 20, note, colour);
    }
    draw_rule(buf, w, &font, h-140, 200, 760, COL_SEPARATOR);
    draw_centered(buf, w, &font, h-80, "ESC to quit", COL_DIM);
}

fn draw_title_blink(buf: &mut [u32], w: usize, h: usize, frame: u32) {
    let by = h - 116;
    let (start, end) = (by * w, by * w + 8 * w);
    for p in &mut buf[start..end] { *p = TITLE_BG; }
    if frame % 39 < 26 {
        draw_centered(buf, w, &FbFont::bold_8x8(), by, "PRESS ANY KEY TO START", COL_BLINK);
    }
}

fn draw_game_over(buf: &mut [u32], w: usize, h: usize, frame: u32, winner: u8, scores: [u16; 2]) {
    let bold = FbFont::bold_8x8();
    let font = FbFont::regular_8x8();
    draw_centered(buf, w, &bold, 100, "G A M E   O V E R", COL_TITLE);
    draw_rule(buf, w, &font, 130, 280, 680, COL_SEPARATOR);
    let (cx1, cx2) = (280usize, 680usize);
    let (c1, c2) = if winner == 0 { (COL_P1, COL_P2_DIM) } else { (COL_P1_DIM, COL_P2) };
    bold.draw_str(buf, w, cx1-36, 180, "PLAYER 1", c1, None);
    bold.draw_str(buf, w, cx2-36, 180, "PLAYER 2", c2, None);
    for (cx, s, c) in [(cx1, scores[0], c1), (cx2, scores[1], c2)] {
        let t = format!("{}", s);
        bold.draw_str(buf, w, cx.saturating_sub(t.len()*4), 520, &t, c, None);
    }
    let pulse = if frame % 26 < 18 { COL_GOLD } else { COL_TITLE };
    let wcx = if winner == 0 { cx1 } else { cx2 };
    bold.draw_str(buf, w, wcx-36, 580, "* WINNER *", pulse, None);
    draw_rule(buf, w, &font, h-140, 280, 680, COL_SEPARATOR);
    if frame >= 52 {
        let c = if frame % 39 < 26 { COL_BLINK } else { 0 };
        draw_centered(buf, w, &font, h-116, "Press any key", c);
    }
}

fn plot_ship<F: Framebuffer>(
    d: &mut F, shape: &spacewar_core::outline::ShapePoints,
    cx: i32, cy: i32, angle: u16, scale: i32, tint: Tint,
) {
    use spacewar_core::trig::{sin_q15, cos_q15};
    d.set_tint(tint);
    let (s, c) = (sin_q15(angle) as i32, cos_q15(angle) as i32);
    let n = shape.count as usize;
    if n == 0 { return; }
    let (mut mnx, mut mxx) = (i32::MAX, i32::MIN);
    let (mut mny, mut mxy) = (i32::MAX, i32::MIN);
    for &(vx, vy) in &shape.vertices[..n] {
        mnx = mnx.min(vx as i32); mxx = mxx.max(vx as i32);
        mny = mny.min(vy as i32); mxy = mxy.max(vy as i32);
    }
    let (mx, my) = ((mnx+mxx)/2, (mny+mxy)/2);
    for &(vx, vy) in &shape.vertices[..n] {
        let (bx, by) = (vx as i32 - mx, vy as i32 - my);
        let rx = (bx*c - by*s) >> 15;
        let ry = (bx*s + by*c) >> 15;
        d.plot(cx + rx*scale, cy + ry*scale, 220);
    }
}

fn draw_hud(buf: &mut [u32], w: usize, h: usize, game: &Game, sense_sw: u8, music_muted: bool) {
    let put = |buf: &mut [u32], x: usize, y: usize, col: u32| {
        if x < w && y < h { buf[y*w+x] = col; }
    };
    for i in 0..game.scores[0].min(70) as usize {
        for dy in 0..3 { for dx in 0..3 { put(buf, 10+i*6+dx, 10+dy, 0x00B4D2FF); } }
    }
    for i in 0..game.scores[1].min(70) as usize {
        for dy in 0..3 { for dx in 0..3 { put(buf, w-14-i*6+dx, 10+dy, 0x00FF66CC); } }
    }
    for bit in 0..7 {
        let col = if sense_sw & (1<<bit) != 0 { 0x0000FF66 } else { 0x00333333 };
        for dy in 0..6 { for dx in 0..6 { put(buf, 10+bit*12+dx, h-20+dy, col); } }
    }
    let mc = if music_muted { 0x00FF66CC } else { 0x00333333 };
    for dy in 0..6 { for dx in 0..6 { put(buf, 10+7*12+dx, h-20+dy, mc); } }
}

#[cfg(feature = "music")]
fn detect_audio_events(
    sender: &FxSender, before: &EntityTable, after: &EntityTable,
    prev_s: &[u16; MAX_PLAYERS], new_s: &[u16; MAX_PLAYERS], sw: u8,
) {
    for i in 0..NUM_SLOTS {
        match (&before[i], &after[i]) {
            (Entity::None, Entity::Torpedo{..}) => sender.push(AudioEvent::TorpedoFire),
            (Entity::Torpedo{..}, Entity::Explosion{duration,..}) if *duration<=4 => sender.push(AudioEvent::TorpedoPuff),
            (Entity::Ship{..}, Entity::Explosion{..}) => sender.push(AudioEvent::ShipExplode),
            (Entity::Ship{..}, Entity::HyperspaceHidden{..}) => sender.push(AudioEvent::HyperIn),
            (Entity::HyperspaceReentry{..}, Entity::Ship{..}) => sender.push(AudioEvent::HyperOutOk),
            (Entity::HyperspaceReentry{..}, Entity::Explosion{..}) => sender.push(AudioEvent::HyperOutFail),
            (Entity::Torpedo{..}, Entity::Explosion{duration,..}) if *duration>4 => sender.push(AudioEvent::ShipExplode),
            (Entity::Ship{x:ox,y:oy,..}, Entity::Ship{x:nx,y:ny,..}) if sw & SW5_STAR_WARP != 0 => {
                let tw = (FP_ONE as u64)*2;
                let dxr = (*nx as i64 - *ox as i64).unsigned_abs();
                let dx = dxr.min(tw.saturating_sub(dxr));
                let dyr = (*ny as i64 - *oy as i64).unsigned_abs();
                let dy = dyr.min(tw.saturating_sub(dyr));
                if dx > (FP_ONE/4) as u64 || dy > (FP_ONE/4) as u64 { sender.push(AudioEvent::StarWarp); }
            }
            _ => {}
        }
    }
    if (0..MAX_PLAYERS).any(|i| new_s[i] > prev_s[i]) { sender.push(AudioEvent::ScorePoint); }
}

// ─────────────────────────────────────────────────────────────────────
// Game state machine phases
// ─────────────────────────────────────────────────────────────────────

enum Phase {
    TitleInit,
    Title,
    PlayInit,
    Playing,
    GameOverInit { winner: u8, scores: [u16; 2] },
    GameOver { winner: u8, scores: [u16; 2], angle: u16, frame: u32 },
    Quit,
}

// ─────────────────────────────────────────────────────────────────────
// GameRunner — step-based API
// ─────────────────────────────────────────────────────────────────────

/// Holds all game state.  Call [`step()`] once per frame.
///
/// Created via [`GameRunner::new()`]; the display backend (phosphor or
/// raw) is chosen at compile time by the `phosphor` feature.
pub struct GameRunner {
    #[cfg(feature = "phosphor")]
    display: Phosphor,
    #[cfg(not(feature = "phosphor"))]
    display: RawDisplay,
    title_buf: Vec<u32>,
    w: usize,
    h: usize,
    phase: Phase,
    title_frame: u32,
    game: Game,
    skip_first: bool,
    #[cfg(feature = "music")]
    music: Option<MusicPlayer>,
    #[cfg(feature = "music")]
    fx_sender: Option<FxSender>,
    #[cfg(feature = "music")]
    music_muted: bool,
    #[cfg(feature = "music")]
    prev_entities: EntityTable,
    #[cfg(feature = "music")]
    prev_scores: [u16; MAX_PLAYERS],
}

impl GameRunner {
    /// Create a new runner for a window of `w × h` pixels.
    pub fn new(w: usize, h: usize) -> Self {
        let hint = max_plots_per_frame();

        #[cfg(feature = "music")]
        let (music, fx_sender) = match MusicPlayer::new() {
            Ok((mp, fxs)) => (Some(mp), Some(fxs)),
            Err(e) => { std::eprintln!("spacewar_music: audio disabled ({e})"); (None, None) }
        };

        let game = Game::new();
        #[cfg(feature = "music")]
        let init_entities = game.entities;

        Self {
            #[cfg(feature = "phosphor")]
            display: Phosphor::with_active_hint(w, h, hint),
            #[cfg(not(feature = "phosphor"))]
            display: RawDisplay::with_active_hint(w, h, hint),
            title_buf: vec![0u32; w * h],
            w, h,
            phase: Phase::TitleInit,
            title_frame: 0,
            game,
            skip_first: true,
            #[cfg(feature = "music")]
            music, 
            #[cfg(feature = "music")]
            fx_sender,
            #[cfg(feature = "music")]
            music_muted: false,
            #[cfg(feature = "music")]
            prev_entities: init_entities,
            #[cfg(feature = "music")]
            prev_scores: [0; MAX_PLAYERS],
        }
    }

    /// Advance one frame.  Returns `true` to continue, `false` to quit.
    pub fn step(&mut self, backend: &mut impl WindowBackend) -> bool {
        if !backend.is_open() { return false; }

        // F8 mute toggle — active in every phase.
        #[cfg(feature = "music")]
        if backend.f8_toggled() {
            if let Some(ref mp) = self.music {
                mp.set_muted(!mp.is_muted());
                self.music_muted = mp.is_muted();
            }
        }

        match self.phase {
            Phase::TitleInit => {
                #[cfg(feature = "music")]
                if let Some(ref mp) = self.music { mp.set_music_muted(false); }
                draw_title_screen_static(&mut self.title_buf, self.w, self.h, backend.title_notes());
                self.phase = Phase::Title;
            }
            Phase::Title => {
                draw_title_blink(&mut self.title_buf, self.w, self.h, self.title_frame);
                backend.present(&self.title_buf);
                backend.wait_next_frame();
                self.title_frame += 1;
                if backend.esc_pressed() { self.phase = Phase::Quit; }
                else if backend.any_key_pressed() { self.phase = Phase::PlayInit; }
            }
            Phase::PlayInit => {
                #[cfg(feature = "music")]
                if let Some(ref mp) = self.music { mp.set_music_muted(true); }
                self.game = Game::new();
                self.game.rounds = backend.rounds();
                self.display.clear();
                self.skip_first = true;
                #[cfg(feature = "music")]
                { self.prev_entities = self.game.entities; }
                #[cfg(feature = "music")]
                { self.prev_scores = self.game.scores; }
                self.phase = Phase::Playing;
            }
            Phase::Playing => {
                if backend.esc_pressed() { self.phase = Phase::TitleInit; return true; }
                backend.update_sense_switches();
                self.game.sense_sw = backend.read_sense();

                let controls = if self.skip_first {
                    self.skip_first = false;
                    Controls::default()
                } else {
                    backend.read_controls()
                };
                self.game.tick(controls, &mut self.display);

                #[cfg(feature = "music")]
                if let Some(ref fxs) = self.fx_sender {
                    detect_audio_events(fxs, &self.prev_entities, &self.game.entities,
                        &self.prev_scores, &self.game.scores, self.game.sense_sw);
                }
                #[cfg(feature = "music")]
                { self.prev_entities = self.game.entities; }

                let mm = { #[cfg(feature = "music")] { self.music_muted } #[cfg(not(feature = "music"))] { false } };
                draw_hud(self.display.buffer_mut(), self.w, self.h, &self.game, backend.read_sense(), mm);
                backend.present(self.display.buffer());
                backend.wait_next_frame();

                if let Some(winner) = self.game.match_winner {
                    let fs = self.game.scores;
                    self.phase = Phase::GameOverInit { winner, scores: [fs[0], fs[1]] };
                }
                #[cfg(feature = "music")]
                { self.prev_scores = self.game.scores; }
            }
            Phase::GameOverInit { winner, scores } => {
                #[cfg(feature = "music")]
                if let Some(ref mp) = self.music { mp.set_music_muted(false); }
                self.display.clear();
                self.phase = Phase::GameOver { winner, scores, angle: 0, frame: 0 };
            }
            Phase::GameOver { winner, scores, ref mut angle, ref mut frame } => {
                let (winner, scores, go_angle, go_frame) = (winner, scores, *angle, *frame);
                self.display.begin_frame();

                let cx1: i32 = -27_300;  let cx2: i32 = 27_300;  let cy: i32 = 15_000;
                const SC: i32 = 20;  const AS: u16 = 420;

                let (ws, wt, wc) = if winner==0 { (&self.game.shape_needle, Tint::Default, cx1) }
                    else { (&self.game.shape_wedge, Tint::Pink, cx2) };
                let (ls, lt, lc) = if winner==0 { (&self.game.shape_wedge, Tint::Pink, cx2) }
                    else { (&self.game.shape_needle, Tint::Default, cx1) };

                plot_ship(&mut self.display, ws, wc, cy, go_angle, SC, wt);
                plot_ship(&mut self.display, ls, lc, cy, go_angle.wrapping_neg(), SC, lt);

                // Compose the picture first; it would erase text drawn earlier.
                self.display.end_frame();
                draw_game_over(self.display.buffer_mut(), self.w, self.h, go_frame, winner, scores);
                backend.present(self.display.buffer());
                backend.wait_next_frame();

                if let Phase::GameOver { angle: ref mut a, frame: ref mut f, .. } = self.phase {
                    *a = a.wrapping_add(AS);
                    *f += 1;
                    if *f >= 52 && (backend.esc_pressed() || backend.any_key_pressed()) {
                        self.phase = Phase::TitleInit;
                    }
                }
            }
            Phase::Quit => { return false; }
        }
        true
    }
}

// ─────────────────────────────────────────────────────────────────────
// Convenience loop wrapper
// ─────────────────────────────────────────────────────────────────────

/// Run the full game loop.  Blocks until the player quits.
///
/// For event-loop backends (winit), use [`GameRunner`] directly
/// and call [`GameRunner::step()`] from the event loop callback.
pub fn run(backend: &mut impl WindowBackend) {
    let (w, h) = backend.size();
    let mut runner = GameRunner::new(w, h);
    while runner.step(backend) {}
}
