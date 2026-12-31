#include "games.h"

const GameInfo GAMES[GAME_COUNT] = {
    [GAME_PONG] = { "PONG", "1972", "Avoid missing ball for high score",
        "Stick or d-pad: move paddle", PONG_HZ, 120 },
    [GAME_EMPIRE] = { "EMPIRE II", "1973", "Newtonian starships, splash torpedoes",
        "Stick: set course   X: aft thruster   O: bow thruster   R1 / Square: torpedo", EMPIRE_HZ, 120 },
    [GAME_MAZE] = { "MAZE WAR", "1974", "Hunt them down before they do the same to you",
        "D-pad: move, turn   O: about-face   L1 / R1: peek   X: fire   Triangle: map", MAZE_HZ, 120 },
};

// Dispatch once, here, and nowhere else.
#define DISPATCH(s, PONG, EMPIRE, MAZE) \
    switch ((s)->id) { \
    case GAME_EMPIRE: EMPIRE; break; \
    case GAME_MAZE: MAZE; break; \
    default: PONG; break; }

GameRules game_rules(GameId id, int seats) {
    GameRules r = { 0 };
    const struct { GameId id; } g = { id };
    DISPATCH(&g, r.pong = pong_rules(seats), r.empire = empire_rules(seats), r.maze = maze_rules(seats))
    return r;
}

GameState game_init(GameId id, uint32_t seed, int seats, const GameRules *rules) {
    GameState s = { .id = id };
    const GameRules r = rules ? *rules : game_rules(id, seats);
    DISPATCH(&s, s.as.pong = pong_init(seed, seats, r.pong), s.as.empire = empire_init(seed, seats, r.empire),
             s.as.maze = maze_init(seed, seats, r.maze))
    return s;
}

GameState game_step(const GameState *s, const Pads *in) {
    GameState n = { .id = s->id };
    DISPATCH(s, n.as.pong = pong_step(s->as.pong, in), n.as.empire = empire_step(s->as.empire, in),
             n.as.maze = maze_step(s->as.maze, in))
    return n;
}

Summary game_summary(const GameState *s) {
    DISPATCH(s, return pong_summary(&s->as.pong), return empire_summary(&s->as.empire),
             return maze_summary(&s->as.maze))
    return (Summary){ 0 };
}

Pad game_bot(const GameState *s, int seat, float skill) {
    DISPATCH(s, return pong_bot(&s->as.pong, seat, skill), return empire_bot(&s->as.empire, seat, skill),
             return maze_bot(&s->as.maze, seat, skill))
    return (Pad){ 0 };
}

uint32_t game_events(const GameState *s) {
    DISPATCH(s, return s->as.pong.events, return s->as.empire.events, return s->as.maze.events)
    return 0;
}

uint32_t game_tick(const GameState *s) {
    DISPATCH(s, return s->as.pong.tick, return s->as.empire.tick, return s->as.maze.tick)
    return 0;
}

int game_seats(const GameState *s) {
    DISPATCH(s, return s->as.pong.seats, return s->as.empire.seats, return s->as.maze.seats)
    return 0;
}

float flow_next_skill(float skill, bool humans_won, float margin) {
    const float step = 0.04f + 0.12f * clampf(margin, 0, 1);
    return clampf(skill + (humans_won ? step : -step), 0.15f, 0.95f);
}
