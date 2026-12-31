// Replays the tuning history as CSV: tuning [matches] [game 0-2]
#include "trial.h"
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    const int matches = argc > 1 ? clampi(atoi(argv[1]), 4, 100000) : 400;
    const int only = argc > 2 ? atoi(argv[2]) : -1;
    printf("game,step,label,kept,players,seconds,index,completion,duration,drama,uncertainty,late_uncertainty,"
           "lead_changes,killer_moves,permanence,balance,strong_wins\n");
    for (int i = 0, n = 0; i < STEP_COUNT; i++) {
        const Step *s = &STEPS[i];
        n = i && STEPS[i - 1].id == s->id ? n + 1 : 0;
        if (only >= 0 && (int)s->id != only) continue;
        for (int seats = 2; seats <= MAX_SEATS; seats++) {
            const GameRules r = rules_after(s->id, seats, i);
            const Quality q = trial_even(s->id, seats, matches, &r);
            printf("%s,%d,\"%s\",%d,%d,%.1f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.3f,%.4f,%.4f,%.4f,%.4f\n", GAMES[s->id].name, n, s->label,
                   s->kept, seats, q.seconds, quality_index(&q), q.completion, q.duration, q.drama, q.uncertainty,
                   q.uncertainty_late, q.lead_changes, q.killer_moves, q.permanence, q.balance,
                   trial_strong(s->id, seats, matches, &r));
            fflush(stdout);
        }
    }
    return 0;
}
