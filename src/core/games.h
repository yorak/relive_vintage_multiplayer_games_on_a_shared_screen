// The three games behind one table, so that tools and the app are data-driven.
#ifndef GAMES_INCLUDED
#define GAMES_INCLUDED
#include "empire.h"
#include "maze.h"
#include "pong.h"

typedef enum { GAME_PONG, GAME_EMPIRE, GAME_MAZE, GAME_COUNT } GameId;

typedef struct {
    GameId id;
    union { PongState pong; EmpireState empire; MazeState maze; } as;
} GameState;

typedef union { PongRules pong; EmpireRules empire; MazeRules maze; } GameRules;

typedef struct {
    const char *name, *year, *pitch, *controls;
    int hz;
    float preferred_seconds;    // M_pref of the Browne & Maire duration criterion
} GameInfo;

extern const GameInfo GAMES[GAME_COUNT];

GameRules game_rules(GameId id, int seats);
GameState game_init(GameId id, uint32_t seed, int seats, const GameRules *rules); // NULL: tuned rules
GameState game_step(const GameState *s, const Pads *in);
Summary game_summary(const GameState *s);
Pad game_bot(const GameState *s, int seat, float skill);
uint32_t game_events(const GameState *s);
uint32_t game_tick(const GameState *s);
int game_seats(const GameState *s);

// Skill of the lone player's opponent in the next match: between boredom and frustration.
float flow_next_skill(float skill, bool humans_won, float margin);
#endif
