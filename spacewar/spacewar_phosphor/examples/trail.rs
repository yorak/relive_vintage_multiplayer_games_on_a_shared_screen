//! Render a scripted flight without a window and save frames as PPM.
//! Usage: cargo run --release -p spacewar_phosphor --features spacewar_core/stars \
//!     --example trail -- OUT_DIR PLAYERS FRAME...
//! Prints the time spent per frame, simulation included.
use spacewar_core::{Controls, Game, CW_CCW, CW_CW, CW_FIRE, CW_THRUST, MAX_PLAYERS};
use spacewar_phosphor::Phosphor;
use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("output directory");
    let players: usize = args.next().expect("player count").parse().expect("player count");
    let wanted: Vec<u32> = args.map(|a| a.parse().expect("frame number")).collect();
    let mut display = Phosphor::new(960, 960);
    let mut game = Game::with_player_count(players);
    let mut times: Vec<Duration> = Vec::new();
    let last = wanted.iter().copied().max().unwrap_or(0);
    for frame in 1..=last {
        let mut words = [0; MAX_PLAYERS];
        for (i, word) in words.iter_mut().enumerate().take(players) {
            let t = frame + (i as u32 / 2) * 17;
            *word = CW_THRUST;
            if i % 2 == 0 {
                if t % 40 < 9 { *word |= CW_CW; }
                if (20..27).contains(&(t % 40)) { *word |= CW_CCW; }
                if t % 45 == 30 { *word |= CW_FIRE; }
            } else {
                if t % 50 < 10 { *word |= CW_CCW; }
                if t % 60 == 40 { *word |= CW_FIRE; }
            }
        }
        let start = Instant::now();
        game.tick(Controls { words }, &mut display);
        times.push(start.elapsed());
        if wanted.contains(&frame) {
            let mut out = b"P6 960 960 255\n".to_vec();
            for p in display.buffer() { out.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]); }
            std::fs::File::create(format!("{dir}/p{players}_f{frame:03}.ppm")).unwrap().write_all(&out).unwrap();
        }
    }
    times.sort();
    if let Some(worst) = times.last() {
        println!("{players} players: median {:?}, worst {worst:?} per frame", times[times.len() / 2]);
    }
}
