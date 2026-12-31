# Sources and accuracy

## Pong (Atari, 1972)

There is no source code: the game is about 66 TTL chips. Mechanics were read from the gate-level
[MiSTer port](https://github.com/MiSTer-devel/Arcade-Pong_MiSTer) and Hugo Holden's
[Pong E circuit analysis](https://pong-story.com/LAWN_TENNIS.pdf), and reimplemented as logic, not copied.

Original: raster geometry in pixel clocks and lines, 15-line paddles, seven vertical speeds, horizontal speeds of 2, 3 and 4
clocks per field after 0, 4 and 12 hits, the 1.7 s serve delay, the loser receiving, 11 points, and the gap at the top.
Also original is the wiring fault of IC A6: the lowest bit of the deflection comes from the *opponent's* paddle.

Adapted: team columns, stick control instead of a potentiometer, and a centred court in team play (see PLAYTEST.md).
The ball deflects off a teammate's paddle because the circuit would do so.

## Empire II (PLATO, autumn 1973)

**A reconstruction.** No TUTOR source was found and John Daleske's site no longer serves his pages, so secondary
accounts were used, mainly as summarised by web search.

Documented: one ship per player, real-time tactical combat, an 8x8 map whose sectors are one screen each, up to eight teams,
modified Newtonian momentum where you must turn and burn to slow down, headings with 0 to the right and 90 up,
torpedoes with splash damage, and damage from 0 to 100%. Race characters (average, slow and strong, fast with weak weapons,
fast and fragile) are described for Empire, but not certainly for this version.

Ours: every number in `EMPIRE_RACES`, torpedo speed and range, repair, respawning, the wrapping 3x2 map, independent aim
on the right stick, ship outlines, teams of two, and winning by a number of kills.

## Maze War (Imlac PDS-1, 1974)

Read from Greg Thompson's `MAZE.3` (11 April 1974), kept in the
[ITS repository](https://github.com/PDP-10/its/blob/master/src/imsrc/maze.3).

Original: the default 16x32 maze, perspective table and line construction, 40 Hz timing, key repeat of 8 then 3 ticks, shots
judged two seconds later from where they were fired, hitting everyone in view, peeking that others cannot see, random
re-entry after two seconds, names with eyes, and the top view that shows only yourself.

Adapted: a kill target (the original never ended), split screen, colours, and a bar for running shots. The original gave the
victim no warning; here you can notice it by glancing at a rival's view.
