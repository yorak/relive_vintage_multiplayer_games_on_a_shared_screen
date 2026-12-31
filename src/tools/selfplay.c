// Headless bot-versus-bot trials: selfplay [matches] [game 0-2] [players] [rule=value ...]
#include "trial.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    const int matches = argc > 1 ? clampi(atoi(argv[1]), 4, 100000) : 400;
    const int only = argc > 2 ? atoi(argv[2]) : -1, crew = argc > 3 ? atoi(argv[3]) : 0;
    printf("| game | players | sec | index | completion | duration | drama | uncertainty | late unc. | lead changes "
           "| killer | permanence | balance | bias (SE) | idle | strong wins | fair | win rate per team |\n"
           "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for (int id = 0; id < GAME_COUNT; id++)
        for (int seats = 2; seats <= MAX_SEATS; seats++) {
            if ((only >= 0 && id != only) || (crew && seats != crew)) continue;
            GameRules r = game_rules((GameId)id, seats);
            for (int i = 4; i < argc; i++) {
                char *eq = strchr(argv[i], '=');
                if (eq) *eq = 0;
                if (!eq || !rule_set(&r, (GameId)id, argv[i], (float)atof(eq + 1))) {
                    fprintf(stderr, "no such rule: %s\n", argv[i]);
                    return 1;
                }
                *eq = '=';
            }
            const Quality q = trial_even((GameId)id, seats, matches, &r);
            const GameState g = game_init((GameId)id, 1, seats, &r);
            const int teams = game_summary(&g).teams;
            printf("| %s | %d | %.0f | %.3f | %.2f | %.2f | %.2f | %.2f | %.2f | %.1f | %.2f | %.2f | %.2f | %.1f | %.0f%% | %.0f%% | %.0f%% |",
                   GAMES[id].name, seats, q.seconds, quality_index(&q), q.completion, q.duration, q.drama, q.uncertainty,
                   q.uncertainty_late, q.lead_changes, q.killer_moves, q.permanence, q.balance, q.seat_bias,
                   100 * q.idle, 100 * trial_strong((GameId)id, seats, matches, &r), 100.0f / (float)teams);
            for (int t = 0; t < teams; t++) printf(" %.0f%%", 100 * q.win_rate[t]);
            printf(" |\n");
            fflush(stdout);
        }
    return 0;
}
