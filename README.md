> **This branch keeps as close to the original games as possible. [docs/FIDELITY.md](docs/FIDELITY.md) lists every gameplay choice, its source,
> and a grade from A (perfect match) to F.** The versions tuned for shared-screen play are on `main`.

# Relive: vintage multiplayer games on a shared screen

Old multiplayer classics rebuilt for one screen and a gamepad each. There are two programs:

- **Relive**, in C and raylib: Pong, Empire II and Maze War for 1-6 players. Alone you play against a bot; two or more
  people play each other, without bots.
- **[Spacewar!](spacewar/README.md)**, in Rust: for 2-8 players, without bots. It has its own folder, build and controls, and is not in Relive's lobby.

| Game | Original | Here |
|---|---|---|
| **Pong** (Atari, 1972) | 2 paddles, no CPU | 1v1 as on the board; teams of 2v1 up to 3v3 with paddles in staggered columns |
| **Empire II** (PLATO, 1973) | up to 50 ships, one terminal each | duel, free-for-all (3, 5) or teams (4, 6) in 8 x 8 sectors, with a terminal for each player |
| **Maze War** (Imlac, 1974) | one display per player | split screen, original maze and rules |
| **Spacewar!** (PDP-1, 1962; version 4.8, 1963) | 2 ships around a star | the original for two, or 2-8 ships by the same rules |

![Empire II](docs/img/empire.png)
![Maze War](docs/img/maze.png)
![Pong](docs/img/pong.png)
![Spacewar!](docs/img/spacewar.png)

Relive's pictures are made the way the original displays made them: PLATO's 512 lines of orange dots with its own character set, the Imlac's vector strokes,
and Pong's raster of clocks and lines. They are drawn for the resolution the screen is set to. Everything is monochrome like the originals;
Triangle in the lobby turns on player colours if that is hard to follow.

## Build and run

### Relive: Pong, Empire II, Maze War

Needs CMake 3.20+, a C11 compiler and, on Linux, the X11 and OpenGL development headers. raylib 5.5 is downloaded and built.

```bash
cmake -S . -B build && cmake --build build -j
```

```bash
build/relive
```

`--window` starts in a window. `ctest --test-dir build` runs the tests. Configure with `-DRELIVE_APP=OFF` if you only want
the tests, which need no raylib.

### Spacewar!

Needs Rust 1.85+ with Cargo and, on Linux, `libxkbcommon-dev libwayland-dev libudev-dev libasound2-dev`. CMake does not build it.

```bash
cd spacewar
cargo run --release -p spacewar_multiplayer   # 2-8 players
cargo run --release -p spacewar               # the original for two
```

`-- --windowed` at the end starts in a window, `-- --rounds 10` plays a match of 10 rounds; otherwise it never ends. `cargo test --workspace` runs the tests.

## Controls

These are Relive's. In Spacewar! any button joins and Start begins; left stick or d-pad turns, R2 or d-pad up thrusts, X fires,
Triangle is hyperspace, Select leaves. A match has no end unless you set one. The rest, with the keyboard, is in [spacewar/MULTIPLAYER.md](spacewar/MULTIPLAYER.md#lobby-and-controls).

Named after the PS3 pad. In the lobby: X joins, O leaves, L1/R1 change seat (and so team), left/right pick the game, Triangle toggles player colours, START plays.
Pong is played to 11. Empire II and Maze War never end: press START to pause, then SELECT for the lobby.
If a gamepad disappears during a match, the game pauses until it is back.

| | Pong | Empire II | Maze War |
|---|---|---|---|
| Left stick / d-pad | paddle | set course | step, turn |
| X | | aft thruster (or L1) | fire |
| O | | bow thruster | turn around |
| R1 | | torpedo (or Square) | peek right |
| L1 | | aft thruster | peek left |
| Triangle | | map | map |

Keyboard, for testing: WASD, Space = X, X = O, F = Square, R = Triangle, Q/E = L1/R1, 1/2 = START/SELECT; and arrows,
right Shift = X, `.` = O, `/` = Square, M = Triangle, `,`/right Ctrl = L1/R1, Enter/Backspace = START/SELECT.

### More than four gamepads

raylib sizes its gamepad arrays with `MAX_GAMEPADS`, which defaults to 4. That is a compile-time default and not a limit:
GLFW underneath handles 16. `cmake/more_gamepads.cmake` raises it to 16 when raylib is built. Do not link a stock
system raylib instead, or pads 5 and 6 will be ignored without any error.

If a pad is not recognised, put SDL's `gamecontrollerdb.txt` in the working directory.

## Layout

- `spacewar`: Spacewar!, a Cargo workspace of its own. Everything below is Relive.
- `src/core`: pure game logic. `state = step(state, inputs)`, bots and scoring. No raylib, globals or I/O.
- `src/app`: input, drawing, sound and menus. Reads states and never changes the rules.
- `tests`: unit tests of the core.
- [docs/FIDELITY.md](docs/FIDELITY.md): what is original, what is reconstructed and what is ours.
