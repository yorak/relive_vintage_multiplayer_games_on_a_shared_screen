# Play-testing by self-play

Measures follow Cameron Browne and Frederic Maire, "Evolutionary Game Design", IEEE TCIAIG 2010. Their study covers two-player,
turn-based games. Here the "loser" becomes the strongest rival of the eventual winner, a "move" becomes a sample in
time, and positions are valued by score (plus damage dealt in Empire). The paper does not print its fitted weights, so
there is no combined score. **The measures find broken games; they do not prove that a game is fun.** People still have to play.

| Measure | Meaning | Good |
|---|---|---|
| Completion (eq. 2) | matches decided before the time cap | near 1 |
| Duration (eq. 3) | closeness to the preferred length, 120 s | near 1 |
| Drama (eq. 4) | how far behind the winner was while behind | above 0 |
| Uncertainty (eq. 5) | how long the outcome stays open | higher; the strongest predictor in the paper, when measured late |
| Lead changes | changes of leader per match | moderate; correlated *negatively* with preference |
| Killer move | largest single jump of the lead | present. Our own formula, the paper gives none |
| Permanence | share of a gain that survives | high. Our own formula, the paper gives none |

Added for several players: win rate per team with equal bots, whether skill pays, and time spent waiting to respawn.

## Before and after tuning

1000 matches per row with equal bots of skill 0.6. "Before" is the first playable rule set, rerun with the final bots and
seeds, so that only the rules differ. Unchanged values are shown once. Completion was 0.98 or better throughout.

| Game | Players | Seconds | Duration | Drama | Uncertainty | Late uncertainty | Lead changes | Killer move | Permanence | Win rate per team |
|---|---|---|---|---|---|---|---|---|---|---|
| Pong | 2 | 158 | 0.65 | 0.22 | 0.36 | 0.53 | 1.2 | 0.09 | 0.82 | 49% 51% |
| Pong | 4 | 162 → 160 | 0.62 → 0.64 | 0.24 | 0.37 | 0.55 → 0.56 | 1.4 | 0.09 | 0.79 → 0.80 | 49% 51% → 48% 52% |
| Pong | 6 | 127 → 130 | 0.84 → 0.83 | 0.23 | 0.36 → 0.37 | 0.54 | 1.3 | 0.09 | 0.81 → 0.79 | 56% 44% → 48% 52% |
| Empire II | 2 | 204 → 129 | 0.29 → 0.72 | 0.15 → 0.19 | 0.33 → 0.38 | 0.50 → 0.56 | 0.6 | 0.13 → 0.17 | 0.86 → 0.88 | 14% 86% → 54% 46% |
| Empire II | 3 | 106 → 119 | 0.80 → 0.82 | 0.29 → 0.28 | 0.43 → 0.44 | 0.63 | 1.3 → 1.4 | 0.22 → 0.20 | 0.74 → 0.73 | 27% 56% 17% → 35% 30% 35% |
| Empire II | 4 | 58 → 123 | 0.48 → 0.88 | 0.15 | 0.35 → 0.42 | 0.54 → 0.63 | 0.8 → 1.8 | 0.12 → 0.07 | 0.84 → 0.77 | 16% 84% → 54% 46% |
| Empire II | 5 | 60 → 124 | 0.50 → 0.86 | 0.32 → 0.28 | 0.49 | 0.69 | 1.7 → 2.7 | 0.22 → 0.14 | 0.71 → 0.69 | 20% 32% 12% 15% 21% → 22% 21% 17% 20% 19% |
| Empire II | 6 | 37 → 115 | 0.31 → 0.90 | 0.28 → 0.22 | 0.43 → 0.45 | 0.62 → 0.66 | 1.3 → 3.0 | 0.23 → 0.10 | 0.75 → 0.72 | 28% 56% 16% → 34% 30% 36% |
| Maze War | 2 | 70 → 120 | 0.58 → 0.84 | 0.24 → 0.22 | 0.36 → 0.37 | 0.53 → 0.55 | 0.7 → 1.1 | 0.20 → 0.12 | 0.94 → 0.86 | 48% 52% |
| Maze War | 3 | 45 → 115 | 0.38 → 0.85 | 0.32 → 0.28 | 0.42 → 0.43 | 0.60 → 0.63 | 1.1 → 2.0 | 0.24 → 0.13 | 0.90 → 0.81 | 32% 34% 34% → 32% 35% 33% |
| Maze War | 4 | 37 → 120 | 0.31 → 0.86 | 0.37 → 0.31 | 0.46 | 0.66 | 1.3 → 2.8 | 0.26 → 0.13 | 0.88 → 0.77 | 25% 24% 27% 24% → 24% 24% 27% 25% |
| Maze War | 5 | 33 → 118 | 0.27 → 0.87 | 0.39 → 0.32 | 0.49 → 0.48 | 0.69 | 1.5 → 3.2 | 0.27 → 0.13 | 0.87 → 0.75 | 17% 20% 20% 22% 21% → 20% 18% 21% 21% 19% |
| Maze War | 6 | 30 → 122 | 0.25 → 0.87 | 0.42 → 0.32 | 0.51 → 0.49 | 0.71 → 0.70 | 1.6 → 3.7 | 0.29 → 0.13 | 0.88 → 0.74 | 16% 16% 18% 17% 17% 17% → 18% 17% 18% 17% 14% 16% |

## What was changed and why

1. **Kill targets depend on the crew.** A fixed target ended six-player Maze in 30 s and Empire in 37 s.
2. **Empire races rebalanced.** Romulans beat the Federation 86:14. Now it is 54:46, and in every crew size each race is
   within 4 points of a fair share.
3. **Pong's court is centred in team play.** The original raster is off-centre, so a miss takes longer on the right. That shifts the next
   serve, and combined with the A6 fault it gave the left side 56-57% in 3v3. One on one it is harmless and stays.

Gains are mainly in duration and balance; uncertainty rose clearly only in two-team Empire. The longer matches cost something:
in the larger crews drama, permanence and killer moves fell and lead changes rose, which by the paper's correlations is
slightly worse. We accept that, since the untuned matches were over in about half a minute.

## Does skill pay?

One team of skill 0.7 against teams of 0.5, after tuning:

| Game | Stronger team wins (fair share) |
|---|---|
| Pong | 2p 85% (50%), 4p 83% (50%), 6p 82% (50%) |
| Empire II | 2p 93% (50%), 3p 65% (33%), 4p 98% (50%), 5p 51% (20%), 6p 75% (33%) |
| Maze War | 2p 64% (50%), 3p 48% (33%), 4p 39% (25%), 5p 39% (20%), 6p 34% (17%) |

Open issue: in Empire with two teams the better bots win over 90% of the time, so a mismatched pair will feel one-sided.
Between matches the app raises or lowers the skill of its bots after each result, which helps only when bots are playing.
