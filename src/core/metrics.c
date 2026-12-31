#include "metrics.h"
#include <math.h>

enum { MAX_TRACE = 720 }; // half-second samples

static int leader(const Summary *s) {
    int best = 0;
    bool tie = false;
    for (int t = 1; t < s->teams; t++) {
        if (s->score[t] > s->score[best]) { best = t; tie = false; }
        else if (s->score[t] == s->score[best]) tie = true;
    }
    return tie ? -1 : best;
}

static float lead_of(const float eval[MAX_SEATS], int teams, int team) {
    float rival = 0;
    for (int t = 0; t < teams; t++)
        if (t != team) rival = fmaxf(rival, eval[t]);
    return eval[team] - rival;
}

MatchTrace play_match(GameId id, uint32_t seed, int seats, const GameRules *rules, const float skill[MAX_SEATS]) {
    static _Thread_local float eval[MAX_TRACE][MAX_SEATS];
    GameState g = game_init(id, seed, seats, rules);
    const int every = GAMES[id].hz / 2;
    int samples = 0, last_leader = -1;
    long idle = 0, ticks = 0;
    MatchTrace m = { 0 };
    Summary s = game_summary(&g);
    while (!s.over) {
        Pads in = { 0 };
        for (int i = 0; i < game_seats(&g); i++) in.seat[i] = game_bot(&g, i, skill[i]);
        if (ticks % every == 0 && samples < MAX_TRACE) {
            for (int t = 0; t < s.teams; t++) eval[samples][t] = s.eval[t];
            samples++;
        }
        g = game_step(&g, &in);
        s = game_summary(&g);
        ticks++;
        for (int i = 0; i < game_seats(&g); i++) idle += s.idle >> i & 1;
        const int now = leader(&s);
        if (now >= 0 && now != last_leader) {
            if (last_leader >= 0) m.leader_changes++;
            last_leader = now;
        }
    }
    int total = 0;
    for (int t = 0; t < s.teams; t++) total += s.score[t];
    m.decided = !s.timed_out;
    m.winner = s.winner;
    m.teams = s.teams;
    m.seconds = (float)ticks / GAMES[id].hz;
    m.idle = (float)idle / (float)(ticks * game_seats(&g));
    if (m.winner >= 0) {
        m.winner_share = total ? (float)s.score[m.winner] / total : 0;
        for (int i = 0; i < LEAD_SAMPLES; i++)
            m.lead[i] = lead_of(eval[i * samples / LEAD_SAMPLES], s.teams, m.winner);
        m.lead[LEAD_SAMPLES] = lead_of(s.eval, s.teams, m.winner);
    }
    return m;
}

static float drama_of(const MatchTrace *m) {
    float sum = 0;
    int behind = 0;
    for (int i = 0; i < LEAD_SAMPLES; i++)
        if (m->lead[i] < 0) { sum += sqrtf(-m->lead[i]); behind++; }
    return behind ? sum / behind : 0;
}

static float killer_of(const MatchTrace *m) {
    float best = 0;
    for (int i = 1; i <= LEAD_SAMPLES; i++) best = fmaxf(best, m->lead[i] - m->lead[i - 1]);
    return best;
}

static float permanence_of(const MatchTrace *m) {
    float kept = 0;
    int gains = 0;
    for (int i = 1; i + 5 <= LEAD_SAMPLES; i++) {
        const float gain = m->lead[i] - m->lead[i - 1];
        if (gain < 0.05f) continue;
        kept += clampf((m->lead[i + 5] - m->lead[i - 1]) / gain, 0, 1);
        gains++;
    }
    return gains ? kept / gains : 1;
}

Quality quality_of(const MatchTrace *m, int count, float preferred) {
    Quality q = { .matches = count };
    const float n = (float)count;
    float mean[LEAD_SAMPLES] = { 0 };
    int won = 0;
    for (int g = 0; g < count; g++) {
        q.completion += m[g].decided / n;
        q.duration += (1 - fabsf(preferred - m[g].seconds) / preferred) / n;
        q.seconds += m[g].seconds / n;
        q.idle += m[g].idle / n;
        q.lead_changes += m[g].leader_changes / n;
        if (m[g].winner < 0) continue;
        won++;
        q.win_rate[m[g].winner] += 1;
        q.drama += drama_of(&m[g]);
        q.killer_moves += killer_of(&m[g]);
        q.permanence += permanence_of(&m[g]);
        for (int i = 0; i < LEAD_SAMPLES; i++) mean[i] += m[g].lead[i];
    }
    if (!won) return q;
    const float w = (float)won, fair = 1.0f / (float)m[0].teams;
    q.drama /= w; q.killer_moves /= w; q.permanence /= w;
    for (int i = 0; i < LEAD_SAMPLES; i++) {
        const float u = fminf(1, (float)i / LEAD_SAMPLES - mean[i] / w);
        q.uncertainty += u / LEAD_SAMPLES;
        if (i >= LEAD_SAMPLES / 2) q.uncertainty_late += u / (LEAD_SAMPLES / 2);
    }
    q.balance = 1;
    for (int t = 0; t < m[0].teams; t++) {
        q.win_rate[t] /= w;
        q.balance = fminf(q.balance, 1 - (q.win_rate[t] - fair) / (1 - fair));
        q.seat_bias = fmaxf(q.seat_bias, fabsf(q.win_rate[t] - fair) / sqrtf(fair * (1 - fair) / w));
    }
    return q;
}

float quality_index(const Quality *q) {
    const float steady = 1 - fminf(1, q->lead_changes / 10);
    return (q->completion + q->duration + q->uncertainty_late + q->permanence + q->balance + steady) / 6;
}
