# How close is each choice to the original?

This branch (`original-rules`) drops the balancing of `main` and keeps to the originals as far as the evidence goes. This is the list of
gameplay and presentation choices, where each comes from, and how well it matches.

| Grade | Meaning |
|---|---|
| **A** | Same as the original, checked against its source code or circuit, or cut from a capture of it |
| **B** | Same in effect, with a small known difference |
| **C** | Right kind of thing, but an approximation, or taken from the next version of the game |
| **D** | Weak: a guess guided by little evidence, or a clear departure that keeps the idea |
| **E** | No evidence exists or was found; the choice is ours |
| **F** | Known to differ from the original, or the original had no such thing |

A grade says how well a choice matches, not whether it is a good one. Most Fs come from fitting 1-6 people with gamepads on one screen.

**In short:** Maze War is close to its source, two-player Pong is close to its circuit, and Empire II is a reconstruction in which
no number is known to be right.

## Sources

| Key | Source | Kind |
|---|---|---|
| **V** | [Gate-level Pong in Verilog](https://github.com/MiSTer-devel/Arcade-Pong_MiSTer), a port of the 1972 board | the circuit, second generation |
| **H** | Hugo Holden, [Pong E circuit analysis](https://pong-story.com/LAWN_TENNIS.pdf) | analysis of the circuit |
| **M** | Greg Thompson, [`MAZE.3`](https://github.com/PDP-10/its/blob/master/src/imsrc/maze.3), 11 April 1974 | original source code |
| **S** | `SSVCHR` in the same repository, the Imlac character set | original source code |
| **E3** | Captures of Empire III and a play report in [Data Driven Gamer](https://datadrivengamer.blogspot.com/2019/07/games-79-80-empire-and-road-to-wizardry.html) | the **next** version, early 1974, which calls itself an "optimized" II |
| **T** | Descriptions of Empire II in [TV Tropes](https://tvtropes.org/pmwiki/pmwiki.php/VideoGame/PLATOEmpire), [Arcade History](https://www.arcade-history.com/?n=empire-ii&page=detail&id=276526) and [Wikipedia](https://en.wikipedia.org/wiki/Empire_(1973_video_game)) | second-hand. TV Tropes and Arcade History could only be read as search result summaries |
| **-** | none: ours | |

## Pong (Atari, 1972)

There was never any source code. The game is a board of TTL chips, so the circuit is the reference.

| Choice | Source | Grade | Remark |
|---|---|---|---|
| Court, net, paddle and ball sizes and places, in clocks and lines | V, H | A | The off-centre right edge is kept: the left and right run-offs differ |
| Ball speed 2, 3, 4 clocks per field after 0, 4, 12 hits | V, H | A | |
| Seven vertical speeds by where the ball meets the paddle | V, H | A | |
| Wiring fault of IC A6: the *other* player's paddle gives the lowest bit | V, H | A | |
| Loser receives; serve after 1.7 s | V, H | A | |
| Vertical motion goes on while the ball is hidden | V, H | A | |
| First to 11 | V, H | B | The board had a switch for 11 or 15; only 11 here |
| After the game: no paddles, silent, ball bounces on | V | B | START begins a new game, where the original took a coin |
| Paddles cannot reach the top | V, H | B | Within a line of the circuit |
| Lower paddle limit | V | B | The circuit lets a paddle slide partly off the bottom; here it stops at the edge |
| Paddle control | - | D | Stick sets the speed of the paddle. The original knob set its position, which allowed faster and finer moves |
| Hit, wall and score tones | V | B | Right frequency and length, as plain square waves and without the cabinet's speaker. Not checked by ear |
| Score digits, dashed net, greyer digits | V | A | |
| Picture on a modern screen | - | B | Right geometry; no blur, glow or curvature of a TV set |
| 2v1 to 3v3 teams in staggered columns | - | F | The board has two paddles. Atari's Pong Doubles (1973) was not consulted |
| The ball deflects off a teammate's paddle; who counts as "other" in the A6 fault | - | E | What the circuit would plausibly do with more paddles |
| Bot for a lone player | - | F | The original needed two people |
| Names under paddles during the serve, only with 3+ players | - | F | Shared-screen aid |

## Maze War (Imlac PDS-1, 1974)

| Choice | Source | Grade | Remark |
|---|---|---|---|
| The 16 x 32 maze | M | A | The program's built-in maze. Loading other mazes is left out |
| Timing in 40 Hz display syncs | M | A | |
| Move one square, turn 90 or 180 degrees | M | A | |
| Key repeat: 8 syncs, then every 3 | M | A | |
| Peek: look one square round a corner, others see you where you were, other keys wait | M | A | |
| A shot lands after 80 syncs (2 s), judged from where and how it was fired | M | A | |
| A shot hits everyone in view; no second shot at the same rival while one is running | M | A | |
| A dying player's running shots still count | M | A | |
| One point per kill, and a count of times shot | M | A | |
| Dead for 80 syncs, then a random open square and direction | M | A | |
| No end and no winner | M | A | START, then SELECT stops the game |
| You join in the top view, which stays until your first move | M | A | |
| Top view shows only yourself and blocks other keys while held | M | A | |
| Players on the same square do not see each other | M | A | |
| Perspective table and how walls are drawn | M | A | |
| Rival as a name on the floor, with two eyes or an arrow | M | B | Right strokes and rule; enlarged in small windows |
| Compass letter, score lists, `!` and `*` marks | M | B | Original places; letters enlarged in small windows |
| "YOU WERE SHOT BY:" and the flying pieces | M | B | Same construction; the random strokes are not the same ones |
| Letters | S | A | Original strokes and spacing |
| No sound but a bell at a kill | M | C | Our tone: pitch and length of the Imlac's bell are not known to us |
| No warning that a shot is on its way | M | A | In the rules; but see split screen |
| Split screen | - | F | Everyone had a display of their own. Here you can look at your rivals' views, and see shots coming |
| Up to 6 players | M | C | The original took 8 |
| Gamepad | - | C | The original used the keyboard, a mouse or a keyset; the commands are the same |
| Names P1 to P6 | - | C | The original showed user names |
| Bot for a lone player | M | C | Dave Lebling's message switcher on the PDP-10 had robots, which are credited in the listing. Ours are not based on them |
| Messages between players, status line, loading mazes | M | F | Left out |

## Empire II (PLATO, autumn 1973)

**Empire II is lost.** No source code, screen capture or study of it was found, so nothing here can earn an A as a match for II. Evidence
is either the next version or second-hand.

| Choice | Source | Grade | Remark |
|---|---|---|---|
| 8 x 8 sectors; you see only the one you are in, and the picture flips at its edge | T | B | |
| Each player has a terminal of their own | T | C | Shown side by side, so rivals can look |
| Ships and torpedoes keep their momentum; you brake by turning round and thrusting | T, E3 | B | |
| Setting a course only turns the ship | E3, T | B | |
| Torpedoes leave along the line of travel, not through the bow | T | C | Our reading of "fired in the direction of movement" in one account. At rest they leave through the bow, which is a guess |
| Splash damage, also to yourself and your team | T | C | Splash is attested; that it spares nobody is a guess |
| Federation and Klingon average, Vulcan fast and fragile, Romulan slow and strong | T | B | |
| Thrust and turning rate of each race | E3 | D | Ratios are from Empire III's table of ship types. Which race gets which type, and the scale, are ours |
| Bow thruster | E3 | C | In III; not attested for II |
| No phasers, energy or zoom | T, E3 | B | Accounts say that phasers came with III |
| Size of a sector, 438 x 448 dots | E3 | C | The window of III |
| The universe wraps around | - | E | |
| Top speed, hull strength, torpedo speed, range, damage and reload | - | E | Values from before the balancing |
| Unlimited torpedoes | E3 | D | III's ships carry limited loads. How they were refilled in II is unknown |
| No repair of damage | - | E | |
| Back in a random place 2 s after being destroyed | - | E | |
| No end and no winner; kills are counted per team | - | E | No account says how a game of II ended |
| Map of all sectors on Triangle | E3 | D | A sensor map is in III; that it shows every ship is a guess |
| Layout of the screen | E3 | C | |
| Orange dots, 512 x 512, characters | E3 | B | The same PLATO terminals. Letters are cut from the captures; `J Q X Y Z x 2 4 7 8` and some punctuation are redrawn |
| Ship pictures | E3 | C | Federation as seen in flight; the others are III's ship type icons. 16 headings |
| Torpedo and explosion pictures | - | E | |
| Smooth motion at 60 steps a second | T | F | The original redrew only every few seconds, so aiming meant reckoning ahead |
| Stick and buttons | T | F | Courses were typed as numbers |
| Up to 6 ships in 2, 3 or 5 teams | T | D | The original took up to 50 players in 8 teams |
| Umbrans as the fifth team | E3 | D | A team in III |
| Sound | - | F | The terminals were silent |
| Bot for a lone player | - | E | |

## What `main` has and this branch does not

- **Pong:** faster serve, earlier speed-ups, a centred court in team play, a taller paddle for a side that is a player short.
- **Empire:** one shared sector where everyone sees everything, torpedoes through the bow, a kill target, double points against the leader,
  damage repair, protection after respawning, respawning away from enemies.
- **Maze War:** a kill target, double points against the leader, slower shots with 4-6 players, a bar for running shots, a sound when firing.
- **All:** a bot that adapts to your level, match time limits, the self-play tools and the Browne & Maire measurements.
