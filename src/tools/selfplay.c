// Headless bot-versus-bot trials: selfplay [matches] [game]
#include "metrics.h"
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>

enum { WORKERS = 4 };
typedef struct { GameId id; int seats, from, to; const float *skill; MatchTrace *out; } Job;

static void *work(void *arg) {
    const Job *j = arg;
    for (int i = j->from; i < j->to; i++) j->out[i] = play_match(j->id, hash3((uint32_t)i, 0, 1), /* independent */ j->seats, j->skill);
    return NULL;
}

static Quality trial(GameId id, int seats, int matches, const float skill[MAX_SEATS]) {
    MatchTrace *m = calloc((size_t)matches, sizeof *m);
    pthread_t thread[WORKERS];
    Job job[WORKERS];
    for (int w = 0; w < WORKERS; w++) {
        job[w] = (Job){ id, seats, matches * w / WORKERS, matches * (w + 1) / WORKERS, skill, m };
        pthread_create(&thread[w], NULL, work, &job[w]);
    }
    for (int w = 0; w < WORKERS; w++) pthread_join(thread[w], NULL);
    const Quality q = quality_of(m, matches, GAMES[id].preferred_seconds);
    free(m);
    return q;
}

int main(int argc, char **argv) {
    const int matches = argc > 1 ? clampi(atoi(argv[1]), 4, 100000) : 400;
    const int only = argc > 2 ? atoi(argv[2]) : -1;
    printf("| game | players | sec | completion | duration | drama | uncertainty | late unc. | lead changes "
           "| killer | permanence | idle | seat bias (SE) | strong wins | fair | win rate per team |\n"
           "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for (int id = 0; id < GAME_COUNT; id++) {
        if (only >= 0 && id != only) continue;
        for (int seats = 2; seats <= MAX_SEATS; seats++) {
            if (GAMES[id].even_seats && seats % 2) continue;
            const float even[MAX_SEATS] = { .6f, .6f, .6f, .6f, .6f, .6f };
            const Quality q = trial((GameId)id, seats, matches, even);
            // Does skill pay? One clearly better player or team among equals, rotated over teams.
            const GameState g = game_init((GameId)id, 1, seats);
            const Summary s = game_summary(&g);
            float strong = 0;
            for (int t = 0; t < s.teams; t++) {
                float skill[MAX_SEATS];
                for (int i = 0; i < MAX_SEATS; i++) skill[i] = i < seats && s.team_of[i] == t ? .70f : .50f;
                strong += trial((GameId)id, seats, matches / s.teams + 1, skill).win_rate[t] / s.teams;
            }
            printf("| %s | %d | %.0f | %.2f | %.2f | %.2f | %.2f | %.2f | %.1f | %.2f | %.2f | %.0f%% | %.1f | %.0f%% | %.0f%% |",
                   GAMES[id].name, seats, q.seconds, q.completion, q.duration, q.drama, q.uncertainty,
                   q.uncertainty_late, q.lead_changes, q.killer_moves, q.permanence, 100 * q.idle,
                   q.seat_bias, 100 * strong, 100.0f / s.teams);
            for (int t = 0; t < s.teams; t++) printf(" %.0f%%", 100 * q.win_rate[t]);
            printf(" |\n");
            fflush(stdout);
        }
    }
    return 0;
}
