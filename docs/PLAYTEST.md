# Play-testing by self-play

Measures follow Cameron Browne and Frederic Maire, "Evolutionary Game Design", IEEE TCIAIG 2010. Their study covers two-player,
turn-based games. Here the "loser" becomes the strongest rival of the eventual winner, a "move" becomes a sample in
time, and positions are valued by score (plus damage dealt in Empire). The paper does not print its fitted weights, so
the combined index used here is our own: the plain mean of completion, duration, late uncertainty, permanence, balance, and steadiness
(1 minus a tenth of the lead changes). **The measures find broken games; they do not prove that a game is fun.** People still have to play.

| Measure | Meaning | Good |
|---|---|---|
| Completion (eq. 2) | matches decided before the time cap | near 1 |
| Duration (eq. 3) | closeness to the preferred length, 120 s | near 1 |
| Drama (eq. 4) | how far behind the winner was while behind | above 0 |
| Uncertainty (eq. 5) | how long the outcome stays open | higher; the strongest predictor in the paper, when measured late |
| Lead changes | changes of leader per match | moderate; correlated *negatively* with preference |
| Killer move | largest single jump of the lead | present. Our own formula, the paper gives none |
| Permanence | share of a gain that survives | high. Our own formula, the paper gives none |

Added for several players: balance (1 when equal bots win equally often in every seat or team) and whether skill pays (wins of a team of
skill 0.7 against teams of 0.5).

All numbers come from bots playing each other, 1000 matches per point. In the app, bots only play against a lone player.

## How tuning moved the measures

Every step is a row of data in `src/tools/steps.c`. `build/tuning 1000 > docs/tuning.csv` replays them all in several minutes, and
`python3 src/tools/plot_tuning.py docs/tuning.csv docs/img` draws the plots (needs matplotlib). A unit test checks that the steps end at the rules the game ships with.

![Pong](img/tuning_pong.png)
![Empire II](img/tuning_empire.png)
![Maze War](img/tuning_maze.png)

First step → shipped rules:

| Game | Players | Seconds | Index | Duration | Late uncertainty | Drama | Permanence | Lead changes | Killer move | Balance | Better bots win |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Pong | 2 | 158 → 124 | 0.81 → 0.84 | 0.65 → 0.82 | 0.53 → 0.54 | 0.22 → 0.24 | 0.82 | 1.2 → 1.3 | 0.09 | 0.97 → 0.99 | 85% → 81% |
| Pong | 3 | 155 → 132 | 0.75 → 0.83 | 0.67 → 0.81 | 0.54 | 0.22 → 0.23 | 0.82 → 0.79 | 1.3 | 0.09 | 0.62 → 1.00 | 79% → 85% |
| Pong | 4 | 160 → 129 | 0.80 → 0.83 | 0.64 → 0.83 | 0.56 → 0.55 | 0.24 | 0.80 → 0.79 | 1.4 | 0.09 | 0.97 | 83% → 84% |
| Pong | 5 | 143 → 118 | 0.77 → 0.83 | 0.76 → 0.85 | 0.54 → 0.55 | 0.23 → 0.22 | 0.81 → 0.78 | 1.3 | 0.09 | 0.65 → 0.93 | 80% → 84% |
| Pong | 6 | 130 → 116 | 0.83 | 0.83 → 0.85 | 0.54 → 0.55 | 0.23 | 0.79 | 1.3 → 1.4 | 0.09 | 0.97 → 0.96 | 82% → 83% |
| Empire II | 2 | 149 → 124 | 0.83 → 0.86 | 0.69 → 0.80 | 0.56 → 0.64 | 0.19 → 0.23 | 0.84 → 0.86 | 0.7 → 0.9 | 0.14 → 0.18 | 0.97 → 0.98 | 93% → 89% |
| Empire II | 3 | 115 | 0.83 → 0.84 | 0.84 → 0.85 | 0.65 | 0.29 → 0.28 | 0.73 → 0.72 | 1.5 → 1.6 | 0.20 → 0.18 | 0.91 → 0.99 | 62% → 64% |
| Empire II | 4 | 124 → 119 | 0.85 → 0.84 | 0.88 → 0.91 | 0.61 → 0.73 | 0.16 → 0.20 | 0.76 → 0.77 | 1.6 → 3.5 | 0.07 → 0.10 | 0.99 | 97% → 90% |
| Empire II | 5 | 147 → 115 | 0.80 → 0.82 | 0.75 → 0.86 | 0.69 → 0.68 | 0.28 → 0.29 | 0.69 | 2.8 → 2.6 | 0.14 → 0.15 | 0.95 → 0.96 | 52% → 50% |
| Empire II | 6 | 110 → 118 | 0.82 → 0.83 | 0.88 → 0.91 | 0.65 → 0.66 | 0.23 → 0.22 | 0.72 → 0.71 | 2.7 → 2.9 | 0.11 → 0.10 | 0.93 → 0.97 | 78% → 80% |
| Maze War | 2 | 70 → 126 | 0.82 → 0.86 | 0.58 → 0.84 | 0.53 → 0.67 | 0.24 → 0.30 | 0.94 → 0.83 | 0.7 → 1.8 | 0.20 → 0.17 | 0.96 → 1.00 | 59% → 63% |
| Maze War | 3 | 45 → 107 | 0.79 → 0.84 | 0.38 → 0.84 | 0.60 → 0.70 | 0.32 → 0.33 | 0.90 → 0.79 | 1.1 → 2.6 | 0.24 → 0.16 | 0.98 → 0.97 | 42% → 47% |
| Maze War | 4 | 37 → 112 | 0.78 → 0.84 | 0.31 → 0.86 | 0.66 → 0.67 | 0.37 → 0.32 | 0.88 → 0.80 | 1.3 → 2.4 | 0.26 → 0.15 | 0.97 → 0.98 | 35% → 44% |
| Maze War | 5 | 33 → 120 | 0.78 → 0.83 | 0.27 → 0.86 | 0.69 | 0.39 → 0.33 | 0.87 → 0.78 | 1.5 → 2.9 | 0.27 → 0.15 | 0.97 | 28% → 37% |
| Maze War | 6 | 30 → 111 | 0.78 → 0.83 | 0.25 → 0.86 | 0.71 → 0.69 | 0.42 → 0.33 | 0.88 → 0.77 | 1.6 → 3.1 | 0.29 → 0.15 | 0.99 | 23% → 31% |

The rules were tuned and measured on the same match seeds. 500 matches per row on other seeds gave the same index within 0.013 for the shipped rules, and
balance between 0.93 and 1.00.

Step 1 of Maze War repeats the first tuning round. Empire II was rebuilt for the second round after better evidence on the original turned up, so its history starts
anew at step 0 and cannot be compared with the numbers published before.

## What was changed and why

**Pong.** The short side of 2v1 and 3v2 gets a paddle 17 or 16 lines high instead of 15; without it the larger team wins about 7 of 10. A serve after 1.0 s instead
of 1.7 s and earlier speed-ups bring matches from about 160 s to 120-130 s. Six players keep the original speed-ups.

**Empire II.** Faster torpedoes end the long misses. A thinner Vulcan hull and new targets even out the races and the length. With two
teams, a kill counts double against a team that is two kills ahead. That raised late uncertainty the most (0.57 → 0.64 with two players, 0.63 → 0.73 with four).

**Maze War.** The same bounty for two and three players (late uncertainty 0.55 → 0.67 and 0.63 → 0.70). With four or more, where a player
is shot from all sides, shots take 2.5-2.75 s instead of 2 s, which gives more time to dodge and brings back some permanence.

## Tried and dropped

| Idea | Why not |
|---|---|
| Pong to 9 | index 0.00-0.01 better, but 11 is the original score |
| Pong to 15 | index 0.04-0.09 worse: too long |
| Bounty at any lead (Empire) | more uncertainty, but 1-3 more lead changes per match and matches of about 95 s; index 0.02-0.06 worse |
| Ships 30% faster (Empire) | no gain |
| Shots after 1.5 s (Maze) | index 0.01-0.03 worse |
| Respawning out of sight (Maze) | no effect, so the original random re-entry stays |

## What it cost, and what is still open

- By the paper lead changes count against a game, and the bounty adds them: 1.9 → 3.5 per match in four-player Empire. There the index is no better than before
  tuning (0.85 → 0.84). The bounty was kept for the uncertainty and because blowouts fell from 97% to 90%.
- In Maze War the untuned rules had more permanence and, with four or more players, more drama. But those matches were over in about half a minute.
- Better bots still win about 90% of two-team Empire matches. A mismatched pair of friends will feel that.
- The measures say nothing about how the controls feel, whether people can follow the screen, or whether anyone laughs. That needs people.
