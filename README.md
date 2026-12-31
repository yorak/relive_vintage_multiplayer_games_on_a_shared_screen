# Relive: vintage multiplayer games on a shared screen

Old multiplayer classics rebuilt in C and raylib for one screen and 1-6 gamepads. Bots fill the empty seats.

| Game | Original | Here |
|---|---|---|
| **Pong** (Atari, 1972) | 2 paddles, no CPU | 1v1 as on the board; 2v2 and 3v3 with paddles in staggered columns |
| **Empire II** (PLATO, 1973) | up to 50 ships on an 8x8 sector map | up to 6 ships on 3x2 sectors, each one PLATO screen in size |
| **Maze War** (Imlac, 1974) | one display per player | split screen, original maze and rules |

![Maze War](docs/img/maze.png)
![Empire II](docs/img/empire.png)
![Pong](docs/img/pong.png)

## Build and run

Needs CMake 3.20+, a C11 compiler and, on Linux, the X11 and OpenGL development headers. raylib 5.5 is downloaded and built.

```bash
cmake -S . -B build && cmake --build build -j
```

```bash
build/relive
```

`--window` starts in a window. `ctest --test-dir build` runs the tests. `build/selfplay 1000` prints the play-test table;
configure with `-DRELIVE_APP=OFF` if you only want the tests and self-play, which need no raylib.

## Controls

Named after the PS3 pad. In the lobby: X joins, O leaves, L1/R1 change seat, left/right pick the game, up/down the number of players, START plays.

| | Pong | Empire II | Maze War |
|---|---|---|---|
| Left stick / d-pad | paddle | course | step, turn |
| X | | thrust (or L1) | fire |
| O | | | turn around |
| R1 | | torpedo (or Square) | peek right |
| L1 | | thrust | peek left |
| Right stick | | aim torpedoes | |
| Triangle | | | map |

Keyboard, for testing: WASD, Space = X, X = O, F = Square, R = Triangle, Q/E = L1/R1, 1/2 = START/SELECT; and arrows,
right Shift = X, `.` = O, `/` = Square, M = Triangle, `,`/right Ctrl = L1/R1, Enter/Backspace = START/SELECT.

### More than four gamepads

raylib sizes its gamepad arrays with `MAX_GAMEPADS`, which defaults to 4. That is a compile-time default and not a limit:
GLFW underneath handles 16. `cmake/more_gamepads.cmake` raises it to 16 when raylib is built. Do not link a stock
system raylib instead, or pads 5 and 6 will be ignored without any error.

If a pad is not recognised, put SDL's `gamecontrollerdb.txt` in the working directory.

## Layout

- `src/core`: pure game logic. `state = step(state, inputs)`, bots, scoring and quality measures. No raylib, globals or I/O.
- `src/app`: input, drawing, sound and menus. Reads states and never changes the rules.
- `src/tools/selfplay.c`, `tests`: headless play-testing and unit tests.
- [docs/SOURCES.md](docs/SOURCES.md): what is original, what is reconstructed, what was adapted.
- [docs/PLAYTEST.md](docs/PLAYTEST.md): the Browne & Maire measures and what tuning changed.
