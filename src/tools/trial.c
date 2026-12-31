#include "trial.h"
#include <pthread.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

enum { WORKERS = 4 };
typedef struct { GameId id; int seats, from, to; const GameRules *rules; const float *skill; MatchTrace *out; } Job;

static void *work(void *arg) {
    const Job *j = arg;
    for (int i = j->from; i < j->to; i++) // hashed seeds: consecutive ones would share bot noise
        j->out[i] = play_match(j->id, hash3((uint32_t)i, 0, 1), j->seats, j->rules, j->skill);
    return NULL;
}

Quality trial(GameId id, int seats, int matches, const GameRules *rules, const float skill[MAX_SEATS]) {
    MatchTrace *m = calloc((size_t)matches, sizeof *m);
    pthread_t thread[WORKERS];
    Job job[WORKERS];
    for (int w = 0; w < WORKERS; w++) {
        job[w] = (Job){ id, seats, matches * w / WORKERS, matches * (w + 1) / WORKERS, rules, skill, m };
        pthread_create(&thread[w], NULL, work, &job[w]);
    }
    for (int w = 0; w < WORKERS; w++) pthread_join(thread[w], NULL);
    const Quality q = quality_of(m, matches, GAMES[id].preferred_seconds);
    free(m);
    return q;
}

Quality trial_even(GameId id, int seats, int matches, const GameRules *rules) {
    static const float EVEN[MAX_SEATS] = { .6f, .6f, .6f, .6f, .6f, .6f };
    return trial(id, seats, matches, rules, EVEN);
}

float trial_strong(GameId id, int seats, int matches, const GameRules *rules) {
    const GameState g = game_init(id, 1, seats, rules);
    const Summary s = game_summary(&g);
    float strong = 0;
    for (int t = 0; t < s.teams; t++) {
        float skill[MAX_SEATS] = { 0 };
        for (int i = 0; i < seats; i++) skill[i] = s.team_of[i] == t ? .70f : .50f;
        strong += trial(id, seats, matches / s.teams + 1, rules, skill).win_rate[t] / (float)s.teams;
    }
    return strong;
}

typedef struct { GameId id; const char *name; bool whole; size_t at; } Field;
#define AT(g, m) offsetof(GameRules, g) + offsetof(__typeof__(((GameRules *)0)->g), m)
static const Field FIELDS[] = {
    { GAME_PONG, "target", true, AT(pong, target) },
    { GAME_PONG, "serve_ticks", true, AT(pong, serve_ticks) },
    { GAME_PONG, "faster_1", true, AT(pong, faster[0]) },
    { GAME_PONG, "faster_2", true, AT(pong, faster[1]) },
    { GAME_PONG, "short_pad", true, AT(pong, short_pad) },
    { GAME_EMPIRE, "target", true, AT(empire, target) },
    { GAME_EMPIRE, "teams", true, AT(empire, teams) },
    { GAME_EMPIRE, "pace", false, AT(empire, pace) },
    { GAME_EMPIRE, "torp_speed", false, AT(empire, torp_speed) },
    { GAME_EMPIRE, "torp_ticks", true, AT(empire, torp_ticks) },
    { GAME_EMPIRE, "splash", false, AT(empire, splash) },
    { GAME_EMPIRE, "yield", false, AT(empire, yield) },
    { GAME_EMPIRE, "reload", true, AT(empire, reload) },
    { GAME_EMPIRE, "respawn", true, AT(empire, respawn) },
    { GAME_EMPIRE, "repair", false, AT(empire, repair) },
    { GAME_EMPIRE, "repair_delay", true, AT(empire, repair_delay) },
    { GAME_EMPIRE, "bounty", true, AT(empire, bounty) },
    { GAME_EMPIRE, "vulcan_hull", false, AT(empire, vulcan_hull) },
    { GAME_MAZE, "target", true, AT(maze, target) },
    { GAME_MAZE, "shot_ticks", true, AT(maze, shot_ticks) },
    { GAME_MAZE, "bounty", true, AT(maze, bounty) },
    { GAME_MAZE, "spawn_tries", true, AT(maze, spawn_tries) },
};

bool rule_set(GameRules *r, GameId id, const char *name, float value) {
    for (size_t i = 0; i < sizeof FIELDS / sizeof *FIELDS; i++) {
        const Field *f = &FIELDS[i];
        if (f->id != id || strcmp(f->name, name)) continue;
        if (f->whole) *(int *)((char *)r + f->at) = (int)value;
        else *(float *)((char *)r + f->at) = value;
        return true;
    }
    return false;
}
