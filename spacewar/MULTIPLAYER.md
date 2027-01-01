# Local multiplayer extension

## Scope and version

Upstream is Sébastien Béchet's CC0 fixed-point recreation of **Spacewar! 4.8
(24 July 1963)**, the last classic MIT version. It is not the exact 1962 3.1
program. The extension preserves the upstream `spacewar` classic binary as a
reference and adds a separate `spacewar-multiplayer` frontend.

Upstream source: <https://codeberg.org/sbechet/spacewar>
Base revision: `81139e45a7b7bef0d4c6c0bcb0e85a5f35d6c5d1`

## Build

On Debian 13 (Rust 1.85), from the top of this repository:

```bash
apt-get install --no-install-recommends \
  cargo libxkbcommon-dev libwayland-dev libudev-dev libasound2-dev
cd spacewar
cargo test --workspace
cargo build --release
```

`gilrs` 0.11.2 supports this compiler. `uuid` is pinned to 1.18.1 in
`Cargo.lock` because newer releases require a newer Rust compiler.

Outputs:

- `target/release/spacewar` — unchanged-flow classic two-player game, now also
  playable with two gamepads.
- `target/release/spacewar-multiplayer` — new 2–8 player lobby frontend.
- `--windowed` (either program) — non-fullscreen development/testing mode.
- `--rounds N` (either program) — a match of 1–31 rounds instead of an endless one.

## Lobby and controls

- Press any button on a controller to join that physical device. Axis motion
  alone never joins.
- Press **X** for keyboard player 1 or **J** for keyboard player 2.
- One player per input source; duplicate joins are ignored.
- With at least two joined players, press **Enter** or **Start** on an already
  joined controller. The first Start press joins; a subsequent Start launches.
- Roster order fixes player index, spawn, silhouette, score, and colour for the
  whole match.
- Each player's input starts once that player's own controls have been released,
  so a stuck controller holds back nobody else.
- A joined controller disconnecting during play returns everyone to a fresh
  lobby rather than compacting player indices.
- After a match, every participant must activate again. Round resets within a
  match retain the roster.
- **Escape**, or **Select** on a pad, leaves a match/lobby; closing the window also exits.

### Gameplay

Wii Remote held sideways: D-pad turns, 1 or D-pad up thrusts, 2 fires, A or B is
hyperspace, + is Start and - is Select. PS/Home is left to the system. Remotes
are read from their event device (`spacewar_desktop/src/wiimote.rs`), because
gilrs ignores devices without axes.

| Action | Gamepad | Keyboard 1 | Keyboard 2 |
|---|---|---|---|
| Rotate CCW/CW | D-pad or left stick left/right | X / C | J / L or arrows |
| Thrust | R2 or D-pad up | V | I or Up |
| Fire | South (Cross on PlayStation) | B | K or Down |
| Hyperspace | North (Triangle on PlayStation) | X+C | J+L or Left+Right |

F1–F7 retain the upstream sense switches. The multiplayer frontend does not
start the upstream music player; the classic frontend retains its audio.

In the classic game the first two gamepads to press a button become players 1
and 2, with the same mapping, and work alongside the keyboard. Any gamepad
button counts as "any key" on its title and game-over screens.

### Worn sticks

The left stick is sampled once per frame on every screen and filtered:

- A turn starts beyond 60 % of the travel and ends below 40 %, so jitter near
  either threshold does not make the ship twitch.
- The resting position is learned: slowly after about 0.5 s of steady rest
  within half the travel, and after about 2.5 s for any steady position up to
  90 %. A pad that rests at 65 % therefore stops turning the ship after 3–4 s.
- The learned centre is limited to 60 % of the travel and each side is rescaled,
  so both directions stay reachable. Full deflection always keeps turning, but
  a *partial* deflection held still for a few seconds may be taken for drift.

## Fullscreen

minifb's own `Scale::FitScreen` only gives power-of-two sizes. `spacewar_desktop`
instead asks the X11 window manager for fullscreen, or resizes the window itself
if there is none. It also scales the square playfield to the screen height and
centres it on black, because minifb 0.28 leaves it at the left edge. If this fails, a warning is printed and the game runs
in a 960×960 window. Under Wayland the window stays 960×960.

## Rules and architecture

- `MAX_PLAYERS = 8`; controls and scores are fixed arrays, so the core remains
  `no_std` and allocation-free.
- `Game::new()` still constructs the classic two-player game.
  `Game::with_player_count(n)` constructs a lobby-selected roster.
- Player 0/1 spawn values, shapes, controls, colours, scoring, and classic
  torpedo allocation are the original's.
- Additional players use deterministic corner/edge spawns, alternate
  Needle/Wedge outlines, and distinct tints.
- Player `p` permanently owns entity slot `p` during a round. Torpedoes allocate
  only from `player_count..24`, never another player's reserved slot.
- The table has the original's 24 entries (`nob=30` in octal). Two players have
  22 shared slots, four have 20, and eight have 16. Heavy synchronized firing can
  exhaust the shared pool; failed allocation does not consume ammunition or
  overwrite ships.
- A round is decided when fewer than two ships are left, or when all that are
  left are out of torpedoes. Play goes on for 192 frames, and then every ship
  still there scores a point. With two players this is the original's rule.
- There is no balancing of any kind. What is original and what is ours is graded
  in [docs/FIDELITY.md](../docs/FIDELITY.md).
- A match is endless, or 1 to 31 rounds with `--rounds N`. While two or more
  share the lead, another round is played.
- Hyperspace hidden/re-entry states count as present, but do not score; re-entry is collidable and
  preserves the upstream uncertainty/failure behavior.

## Verification

- Full workspace unit tests and doctests cover classic behavior, 4/8-player
  spawning, independent controls, torpedo allocation, survivor scoring,
  duplicate joins, disconnects, roster cap/reset, and palette preservation.
- Windowed X11 tests covered keyboard P1/P2 joining, match launch, thrust, fire,
  and screenshot inspection.
- The stick filter, player slots, and input release logic have unit tests that
  need no devices. Fullscreen was checked on hidden X servers at 1920×1080 and
  1280×1024, with OpenBox and without a window manager.
- Wii Remote input has unit tests, and both games were played with two
  simulated remotes.
- Not covered by automated tests: Sixaxis mappings, real stick drift, multiple
  identical pads, hotplug, and real multiplayer.
