#include "core.h"

Summary summary_finish(Summary s, uint32_t tick, uint32_t cap) {
    int best = 0, ties = 0;
    for (int t = 1; t < s.teams; t++) {
        if (s.score[t] > s.score[best]) { best = t; ties = 0; }
        else if (s.score[t] == s.score[best]) ties++;
    }
    const bool reached = s.score[best] >= s.target;
    s.over = reached || tick >= cap;
    s.timed_out = s.over && !reached;
    s.winner = s.over && !ties ? best : -1;
    return s;
}

int clear_leader(const int *score, int count, int margin) {
    int best = 0;
    for (int i = 1; i < count; i++)
        if (score[i] > score[best]) best = i;
    for (int i = 0; i < count; i++)
        if (i != best && score[best] - score[i] < margin) return -1;
    return best;
}
