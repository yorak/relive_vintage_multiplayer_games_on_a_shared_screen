#include "trial.h"

const Step STEPS[] = {
    { GAME_PONG, "1972 rules", true, { { "serve_ticks", { 102, 102, 102, 102, 102 } }, { "faster_1", { 4, 4, 4, 4, 4 } }, { "faster_2", { 12, 12, 12, 12, 12 } } } },
    { GAME_PONG, "Taller paddle, short side", true, { { "short_pad", { 15, 17, 15, 16, 15 } } } },
    { GAME_PONG, "Serve after 1.0 s", true, { { "serve_ticks", { 60, 60, 60, 60, 60 } } } },
    { GAME_PONG, "Ball speeds up sooner", true, { { "faster_1", { 2, 2, 2, 2, 4 } }, { "faster_2", { 6, 6, 6, 6, 12 } } } },
    { GAME_PONG, "First to 9", false, { { "target", { 9, 9, 9, 9, 9 } } } },
    { GAME_PONG, "First to 15", false, { { "target", { 15, 15, 15, 15, 15 } } } },

    { GAME_EMPIRE, "First rebuild", true, { { "torp_speed", { 230, 230, 230, 230, 230 } }, { "torp_ticks", { 96, 96, 96, 96, 96 } }, { "target", { 5, 7, 12, 11, 15 } } } },
    { GAME_EMPIRE, "Faster torpedoes", true, { { "torp_speed", { 280, 280, 280, 280, 280 } }, { "torp_ticks", { 79, 79, 79, 79, 79 } } } },
    { GAME_EMPIRE, "Weaker Vulcan hull", true, { { "vulcan_hull", { .78f, .78f, .78f, .78f, .78f } } } },
    { GAME_EMPIRE, "New kill targets", true, { { "target", { 5, 8, 14, 10, 18 } } } },
    { GAME_EMPIRE, "Bounty at a 2-kill lead", true, { { "bounty", { 2, 0, 2, 0, 0 } } } },
    { GAME_EMPIRE, "Bounty at any lead", false, { { "bounty", { 1, 1, 1, 1, 1 } } } },
    { GAME_EMPIRE, "Ships 30% faster", false, { { "pace", { 1.3f, 1.3f, 1.3f, 1.3f, 1.3f } } } },

    { GAME_MAZE, "1974 rules, first to 5", true, { { "target", { 5, 5, 5, 5, 5 } }, { "shot_ticks", { 80, 80, 80, 80, 80 } }, { "bounty", { 0, 0, 0, 0, 0 } } } },
    { GAME_MAZE, "Targets by crew size", true, { { "target", { 8, 11, 13, 14, 15 } } } },
    { GAME_MAZE, "Bounty for 2-3 players", true, { { "bounty", { 2, 2, 0, 0, 0 } }, { "target", { 9, 11, 13, 14, 15 } } } },
    { GAME_MAZE, "Slower shot for 4-6", true, { { "shot_ticks", { 80, 80, 100, 110, 110 } }, { "target", { 9, 11, 11, 12, 12 } } } },
    { GAME_MAZE, "Shot after 1.5 s", false, { { "shot_ticks", { 60, 60, 60, 60, 60 } } } },
    { GAME_MAZE, "Hidden respawns", false, { { "spawn_tries", { 8, 8, 8, 8, 8 } } } },
};
const int STEP_COUNT = sizeof STEPS / sizeof *STEPS;

static GameRules apply(GameRules r, const Step *s, int seats) {
    for (int c = 0; c < 3 && s->change[c].field; c++) rule_set(&r, s->id, s->change[c].field, s->change[c].value[seats - 2]);
    return r;
}

GameRules rules_after(GameId id, int seats, int step) {
    GameRules r = game_rules(id, seats);
    if (!STEPS[step].kept) return apply(r, &STEPS[step], seats); // a branch off the shipped rules
    if (id == GAME_PONG) r.pong = PONG_ORIGINAL;
    if (id == GAME_EMPIRE) { r.empire.vulcan_hull = 0.85f; r.empire.bounty = 0; }
    for (int i = 0; i <= step; i++)
        if (STEPS[i].id == id && STEPS[i].kept) r = apply(r, &STEPS[i], seats);
    return r;
}
