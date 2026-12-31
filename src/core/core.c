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
