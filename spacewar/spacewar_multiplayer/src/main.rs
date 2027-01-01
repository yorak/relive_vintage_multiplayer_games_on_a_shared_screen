//! Local 2–8 player frontend for the fixed-point Spacewar! 4.8 core.
//! The classic two-player binary remains available as `spacewar`.

#![deny(unsafe_code)]

mod roster;

use std::time::{Duration, Instant};

use ibm437::framebuffer::FbFont;
use minifb::{Key, KeyRepeat, Window};
use roster::{Binding, Roster};
use spacewar_core::{
    Controls, Game, Tint, CW_CCW, CW_CW, CW_FIRE, CW_THRUST, MAX_PLAYERS,
    SW1_NO_INERTIA, SW2_LIGHT_STAR, SW3_AUTO_FIRE, SW4_NO_STARFIELD, SW5_STAR_WARP,
    SW6_NO_GRAVITY, SW7_NO_TORP_WARP,
};
use spacewar_desktop::{open_window, Arrow, Button, InputGate, Letterbox, PadEvent, Pads};
use spacewar_phosphor::Phosphor;

const WIDTH: usize = 960;
const HEIGHT: usize = 960;
const FRAME_PERIOD: Duration = Duration::from_micros(38_400);
const BACKGROUND: u32 = 0x0002_0504;
const TITLE: u32 = 0x0066_FFAA;
const TEXT: u32 = 0x0033_AA55;
const BRIGHT: u32 = 0x0066_FFCC;
const DIM: u32 = 0x0018_6633;
const GOLD: u32 = 0x00FF_DD44;

#[derive(Clone, Copy)]
enum Mode {
    Lobby,
    Playing,
    GameOver {
        winner: u8,
        scores: [u16; MAX_PLAYERS],
        frame: u32,
    },
}

struct App {
    window: Window,
    letterbox: Letterbox,
    pads: Pads,
    display: Phosphor,
    roster: Roster,
    game: Option<Game>,
    mode: Mode,
    next_frame: Instant,
    sense_sw: u8,
    rounds: u8,
    gates: [InputGate; MAX_PLAYERS],
}

impl App {
    fn new(windowed: bool, rounds: u8) -> Self {
        let window = open_window("Spacewar! Multiplayer", WIDTH, HEIGHT, windowed)
            .expect("failed to open Spacewar window");
        Self {
            window,
            letterbox: Letterbox::new(WIDTH, HEIGHT),
            pads: Pads::new(),
            display: Phosphor::with_active_hint(WIDTH, HEIGHT, 4096),
            roster: Roster::default(),
            game: None,
            mode: Mode::Lobby,
            next_frame: Instant::now(),
            sense_sw: SW7_NO_TORP_WARP,
            rounds,
            gates: Default::default(),
        }
    }

    fn run(&mut self) {
        while self.window.is_open() {
            let keys = self.window.get_keys_pressed(KeyRepeat::No);
            self.pads.poll();
            let events = self.pads.events().to_vec();

            match self.mode {
                Mode::Lobby => {
                    if keys.contains(&Key::Escape) || self.pads.back_pressed(|_| true) {
                        break;
                    }
                    self.lobby_input(&keys, &events);
                    // Starting a match clears the playfield; do not draw the
                    // lobby once more on that same frame and leave CRT trails.
                    if matches!(self.mode, Mode::Lobby) {
                        self.draw_lobby();
                    }
                }
                Mode::Playing => {
                    let back = self.pads.back_pressed(|pad| {
                        self.roster.contains(Binding::Gamepad(pad))
                    });
                    if back || keys.contains(&Key::Escape)
                        || self.joined_pad_disconnected(&events)
                    {
                        self.enter_lobby();
                    } else {
                        self.update_sense_switches(&keys);
                        self.play_frame();
                    }
                }
                Mode::GameOver { winner, scores, frame } => {
                    self.draw_game_over(winner, &scores, frame);
                    let keyboard_advance = !keys.is_empty();
                    let gamepad_advance = events.iter().any(|event| {
                        matches!(event, PadEvent::Pressed { .. })
                    });
                    if keys.contains(&Key::Escape)
                        || (frame >= 26 && (keyboard_advance || gamepad_advance))
                    {
                        self.enter_lobby();
                    } else {
                        self.mode = Mode::GameOver {
                            winner,
                            scores,
                            frame: frame.saturating_add(1),
                        };
                    }
                }
            }

            self.letterbox
                .present(&mut self.window, self.display.buffer())
                .expect("framebuffer update failed");
            self.wait_next_frame();
        }
    }

    fn enter_lobby(&mut self) {
        self.roster.clear();
        self.game = None;
        self.mode = Mode::Lobby;
        self.display.clear();
    }

    fn lobby_input(&mut self, keys: &[Key], events: &[PadEvent]) {
        if keys.contains(&Key::X) {
            self.roster.join(Binding::Keyboard(0), "Keyboard 1 (X/C/V/B)".into());
        }
        if keys.contains(&Key::J) {
            self.roster.join(Binding::Keyboard(1), "Keyboard 2 (J/L/I/K)".into());
        }
        let mut start = keys.contains(&Key::Enter) && self.roster.players.len() >= 2;

        for event in events {
            match *event {
                PadEvent::Disconnected { pad } => self.roster.disconnect(pad),
                PadEvent::Pressed { pad, button } => {
                    let binding = Binding::Gamepad(pad);
                    if self.roster.contains(binding) {
                        if button == Button::Start && self.roster.players.len() >= 2 {
                            start = true;
                        }
                    } else {
                        let label = self.pads.name(pad).unwrap_or_else(|| "Gamepad".into());
                        self.roster.join(binding, label);
                    }
                }
            }
        }

        if start {
            self.start_match();
        }
    }

    fn start_match(&mut self) {
        let count = self.roster.players.len();
        if count < 2 {
            return;
        }
        let mut game = Game::with_player_count(count);
        game.rounds = self.rounds;
        self.game = Some(game);
        self.gates = Default::default();
        self.display.clear();
        self.mode = Mode::Playing;
    }

    fn joined_pad_disconnected(&self, events: &[PadEvent]) -> bool {
        events.iter().any(|event| {
            matches!(*event, PadEvent::Disconnected { pad }
                if self.roster.contains(Binding::Gamepad(pad)))
        })
    }

    fn update_sense_switches(&mut self, keys: &[Key]) {
        for (key, mask) in [
            (Key::F1, SW1_NO_INERTIA),
            (Key::F2, SW2_LIGHT_STAR),
            (Key::F3, SW3_AUTO_FIRE),
            (Key::F4, SW4_NO_STARFIELD),
            (Key::F5, SW5_STAR_WARP),
            (Key::F6, SW6_NO_GRAVITY),
            (Key::F7, SW7_NO_TORP_WARP),
        ] {
            if keys.contains(&key) {
                self.sense_sw ^= mask;
            }
        }
    }

    fn read_controls(&self) -> Controls {
        let mut controls = Controls::default();
        for (index, player) in self.roster.players.iter().enumerate() {
            let mut word = 0u8;
            match player.binding {
                Binding::Keyboard(0) => {
                    if self.window.is_key_down(Key::X) { word |= CW_CCW; }
                    if self.window.is_key_down(Key::C) { word |= CW_CW; }
                    if self.window.is_key_down(Key::V) { word |= CW_THRUST; }
                    if self.window.is_key_down(Key::B) { word |= CW_FIRE; }
                }
                Binding::Keyboard(1) => {
                    let arrow = |key, arrow| {
                        self.window.is_key_down(key) && !self.pads.owns_arrow(arrow)
                    };
                    if self.window.is_key_down(Key::J) || arrow(Key::Left, Arrow::Left) {
                        word |= CW_CCW;
                    }
                    if self.window.is_key_down(Key::L) || arrow(Key::Right, Arrow::Right) {
                        word |= CW_CW;
                    }
                    if self.window.is_key_down(Key::I) || arrow(Key::Up, Arrow::Up) {
                        word |= CW_THRUST;
                    }
                    if self.window.is_key_down(Key::K) || arrow(Key::Down, Arrow::Down) {
                        word |= CW_FIRE;
                    }
                }
                Binding::Gamepad(pad) => word = self.pads.word(pad),
                Binding::Keyboard(_) => {}
            }
            controls.words[index] = word;
        }
        controls
    }

    fn play_frame(&mut self) {
        let mut controls = self.read_controls();
        for (word, gate) in controls.words.iter_mut().zip(&mut self.gates) {
            *word = gate.pass(*word);
        }

        let (winner, scores) = {
            let game = self.game.as_mut().expect("active game");
            game.sense_sw = self.sense_sw;
            game.tick(controls, &mut self.display);
            (game.match_winner, game.scores)
        };
        self.draw_hud();

        if let Some(winner) = winner {
            self.mode = Mode::GameOver { winner, scores, frame: 0 };
        }
    }

    fn draw_lobby(&mut self) {
        self.display.buffer_mut().fill(BACKGROUND);
        let bold = FbFont::bold_8x8();
        let font = FbFont::regular_8x8();
        centered(self.display.buffer_mut(), WIDTH, &bold, 90, "S P A C E W A R !", TITLE);
        centered(self.display.buffer_mut(), WIDTH, &font, 116,
            "PDP-1 4.8 PHYSICS - LOCAL MULTIPLAYER", TEXT);
        centered(self.display.buffer_mut(), WIDTH, &bold, 170,
            "PRESS ANY CONTROLLER BUTTON TO JOIN", BRIGHT);
        centered(self.display.buffer_mut(), WIDTH, &font, 196,
            "X = KEYBOARD 1     J = KEYBOARD 2", TEXT);

        let connected = self.pads.count();
        let status = format!("{} CONTROLLER(S) CONNECTED   {} / {} JOINED",
            connected, self.roster.players.len(), MAX_PLAYERS);
        centered(self.display.buffer_mut(), WIDTH, &font, 238, &status, DIM);

        if self.roster.players.is_empty() {
            centered(self.display.buffer_mut(), WIDTH, &font, 290,
                "NO PLAYERS JOINED YET", DIM);
        }
        for (index, player) in self.roster.players.iter().enumerate() {
            let label: String = player.label.chars().take(42).collect();
            let line = format!("P{}  {}", index + 1, label);
            bold.draw_str(self.display.buffer_mut(), WIDTH, 250, 290 + index * 30,
                &line, player_colour(index), None);
        }

        if self.roster.players.len() >= 2 {
            centered(self.display.buffer_mut(), WIDTH, &bold, 590,
                "PRESS START / PLUS (OR ENTER) TO LAUNCH", GOLD);
        } else {
            centered(self.display.buffer_mut(), WIDTH, &font, 590,
                "AT LEAST TWO PLAYERS REQUIRED", DIM);
        }
        centered(self.display.buffer_mut(), WIDTH, &font, 680,
            "PS3:  D-PAD/STICK TURN   R2/UP THRUST   CROSS FIRE   TRIANGLE HYPERSPACE", TEXT);
        centered(self.display.buffer_mut(), WIDTH, &font, 704,
            "WIIMOTE SIDEWAYS:  D-PAD TURN   1/UP THRUST   2 FIRE   A/B HYPERSPACE", TEXT);
        centered(self.display.buffer_mut(), WIDTH, &font, 728,
            "KEYBOARD:  LEFT + RIGHT TOGETHER FOR HYPERSPACE", TEXT);
        centered(self.display.buffer_mut(), WIDTH, &font, 776,
            "SELECT / MINUS / ESC: LEAVE MATCH OR QUIT     F1-F7: SENSE SWITCHES", DIM);
        centered(self.display.buffer_mut(), WIDTH, &font, 824,
            "ROSTER RESETS AFTER EVERY MATCH", DIM);
        if !self.pads.available() {
            centered(self.display.buffer_mut(), WIDTH, &font, 856,
                "GAMEPAD SUBSYSTEM UNAVAILABLE - KEYBOARD ONLY", GOLD);
        }
    }

    fn draw_hud(&mut self) {
        let game = self.game.as_ref().expect("active game");
        let bold = FbFont::bold_8x8();
        for (index, score) in game.scores[..game.player_count].iter().enumerate() {
            let x = 12 + (index % 4) * 150;
            let y = 12 + (index / 4) * 24;
            let text = format!("P{} {:2}", index + 1, score);
            bold.draw_str(self.display.buffer_mut(), WIDTH, x, y, &text,
                player_colour(index), None);
        }
    }

    fn draw_game_over(&mut self, winner: u8, scores: &[u16; MAX_PLAYERS], frame: u32) {
        self.display.buffer_mut().fill(BACKGROUND);
        let bold = FbFont::bold_8x8();
        let font = FbFont::regular_8x8();
        centered(self.display.buffer_mut(), WIDTH, &bold, 100, "M A T C H   O V E R", TITLE);
        let winner_text = format!("PLAYER {} WINS", winner + 1);
        centered(self.display.buffer_mut(), WIDTH, &bold, 170, &winner_text,
            player_colour(winner as usize));
        for (index, score) in scores[..self.roster.players.len()].iter().enumerate() {
            let line = format!("P{}   {}", index + 1, score);
            bold.draw_str(self.display.buffer_mut(), WIDTH, 360, 260 + index * 32,
                &line, player_colour(index), None);
        }
        if frame >= 26 && frame % 39 < 26 {
            centered(self.display.buffer_mut(), WIDTH, &bold, 650,
                "PRESS ANY KEY / BUTTON FOR A FRESH LOBBY", GOLD);
        }
        centered(self.display.buffer_mut(), WIDTH, &font, 740,
            "EVERY PLAYER MUST JOIN AGAIN BEFORE THE NEXT MATCH", DIM);
    }

    fn wait_next_frame(&mut self) {
        let now = Instant::now();
        if now < self.next_frame {
            std::thread::sleep(self.next_frame - now);
        }
        let now = Instant::now();
        self.next_frame += FRAME_PERIOD;
        if self.next_frame < now {
            self.next_frame = now + FRAME_PERIOD;
        }
    }
}

fn centered(buf: &mut [u32], width: usize, font: &FbFont, y: usize, text: &str, colour: u32) {
    let x = (width.saturating_sub(text.len() * 8)) / 2;
    font.draw_str(buf, width, x, y, text, colour, None);
}

fn player_colour(player: usize) -> u32 {
    let (red, green, blue) = Tint::for_player(player as u8).rgb(255);
    (red << 16) | (green << 8) | blue
}

fn print_help() {
    println!("Spacewar! multiplayer (2-8 local players)\n");
    println!("Usage: spacewar-multiplayer [--windowed] [--rounds N]\n");
    println!("--rounds N: a match of 1-31 rounds, plus one while the lead is tied; default: endless.");
    println!("Join with any gamepad button, X for keyboard 1, or J for keyboard 2.");
    println!("Press Enter or a joined controller's Start button to begin.");
    println!("Gamepad: D-pad/left stick rotates, R2/D-pad up thrusts, South fires.");
    println!("Triangle/North is hyperspace, Select leaves the match or quits.");
    println!("Keyboard: both rotation keys together for hyperspace, Escape leaves or quits.");
}

fn main() {
    let mut windowed = false;
    let mut rounds = 0;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--windowed" => windowed = true,
            "--rounds" => match arguments.next().and_then(|n| n.parse().ok()) {
                Some(n @ 1..=31) => rounds = n,
                _ => {
                    eprintln!("--rounds needs a number from 1 to 31");
                    std::process::exit(2);
                }
            },
            "-h" | "--help" => {
                print_help();
                return;
            }
            _ => {
                eprintln!("unknown argument: {argument}");
                print_help();
                std::process::exit(2);
            }
        }
    }
    App::new(windowed, rounds).run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn additional_player_colours_are_distinct() {
        for player in 0..MAX_PLAYERS - 1 {
            assert_ne!(player_colour(player), player_colour(player + 1));
        }
    }

    #[test]
    fn every_classic_tint_is_preserved() {
        assert_eq!(Tint::Default.rgb(255), (180, 210, 255));
        assert_eq!(Tint::Pink.rgb(255), (255, 80, 220));
    }
}
