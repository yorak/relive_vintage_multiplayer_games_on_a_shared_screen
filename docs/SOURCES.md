# Sources and accuracy

## Pong (Atari, 1972)

There is no source code: the game is about 66 TTL chips. Mechanics were read from the gate-level
[MiSTer port](https://github.com/MiSTer-devel/Arcade-Pong_MiSTer) and Hugo Holden's
[Pong E circuit analysis](https://pong-story.com/LAWN_TENNIS.pdf), and reimplemented as logic, not copied.

Original: raster geometry in pixel clocks and lines, 15-line paddles, seven vertical speeds, horizontal speeds of 2, 3 and 4
clocks per field after 0, 4 and 12 hits, the 1.7 s serve delay, the loser receiving, 11 points, and the gap at the top.
Also original is the wiring fault of IC A6: the lowest bit of the deflection comes from the *opponent's* paddle.

Adapted: team columns, stick control instead of a potentiometer, a centred court in team play, a slightly taller paddle for a side
that is a player short, a serve after 1.0 s, and earlier ball speed-ups for up to five players (see PLAYTEST.md). The ball deflects off
a teammate's paddle because the circuit would do so. Player names show only while the ball is away.

## Empire II (PLATO, autumn 1973)

**A reconstruction.** [Empire I and II are lost](https://datadrivengamer.blogspot.com/2019/07/games-79-80-empire-and-road-to-wizardry.html),
although Empire I lives on in Silas Warner's Conquest. But the next version, Empire III (early 1974), still runs on the
[Cyber1](https://www.cyber1.org/) PLATO system. Its help file calls it an "optimized" version of II, so it is the closest witness
of how II looked and played. We worked from screen captures and a play report in that article, not from playing it.

No academic study of Empire II itself turned up. The game is covered in Brian Dear's PLATO history *The Friendly Orange Glow* (2017), which was
not consulted here, and on its author John Daleske's own pages, which are now offline. We could not open the archived copies and
only saw excerpts of them in search results.

| | Evidence |
|---|---|
| Orange dots on 512 x 512, one bit per dot, exact colour | Empire III captures |
| Character set | cut from the captures; `J Q X Y Z x 2 4 7 8` and some punctuation redrawn to match |
| Federation ship | the ship seen in flight in Empire III |
| Other ships | Empire III's ship type icons; which race flew which is our choice |
| Panel with VX, VY, THR, DIR and DMG, message line `ALL:`, object number beside a ship | Empire III captures |
| Setting a course only turns the ship; momentum stays; aft and bow thrusters | Empire III play report, and accounts of II |
| Splash damage, damage in percent, 0 right and 90 up | accounts of II and of later versions |
| Average, slow and strong, fast and fragile ships | accounts of II |
| Torpedoes leave through the bow | our reading of "fired in the direction of movement", which one account says of II |

Ours: every number (speeds, torpedoes, damage, repair, respawning), torpedo and explosion pictures, turning in 16 steps, winning by a number
of kills, and the bounty on a team that is two kills ahead. Left out: Empire III's phasers, energy and zoom, and typed commands.

The largest departure is information. Each player had a terminal, and could not see other sectors, so ships and torpedoes arrived unannounced. On a
shared screen everyone sees everything, so there is one sector, widened to 764 x 480 dots, that wraps at the edges. The original also
redrew only every few seconds; here motion is smooth.

## Maze War (Imlac PDS-1, 1974)

Read from Greg Thompson's `MAZE.3` (11 April 1974), kept in the
[ITS repository](https://github.com/PDP-10/its/blob/master/src/imsrc/maze.3).

Original: the default 16x32 maze, perspective table and line construction, 40 Hz timing, key repeat of 8 then 3 ticks, shots
judged two seconds later from where they were fired, hitting everyone in view, peeking that others cannot see, random
re-entry after two seconds, and the top view that shows only yourself. The picture follows the display lists: a rival is a name standing on the
floor of the corridor at one of four sizes, with two eyes if they face you or an arrow pointing where they are headed, and the compass
letter is at the top. Letters are the Imlac's strokes from `SSVCHR` in the same repository.

Adapted: a kill target (the original never ended), split screen, figures enlarged in small windows, and a bar for running shots. The original gave the
victim no warning; here you can notice it by glancing at a rival's view. With two or three players, shooting someone who leads by two counts
double. With four or more, a shot takes 2.5 to 2.75 s.

## Spacewar! (PDP-1, 1962)

Not rebuilt by us: [Sébastien Béchet's Rust recreation](https://codeberg.org/sbechet/spacewar) (CC0) of version 4.8 of 24 July 1963, the last
classic MIT version, which we extended. The PDP-1 source it follows is in [`spacewar/doc`](../spacewar/doc). It is not the 3.1 release of 1962.

Original: fixed-point physics, the star's gravity, torpedoes, hyperspace with its risk, the starfield and the sense switches. Upstream's own:
music, sound effects and the simulated phosphor.

Ours: 2-8 players, with last-ship-standing rounds that reduce to the classic scoring for two, extra starting places and tints, gamepads,
fullscreen and a reworked phosphor. The table of 30 objects is kept, so many ships share fewer torpedoes. Details:
[spacewar/MULTIPLAYER.md](../spacewar/MULTIPLAYER.md#rules-and-architecture).
