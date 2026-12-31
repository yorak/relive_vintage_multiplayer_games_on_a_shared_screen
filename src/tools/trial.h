// Parallel self-play trials and rule fields addressable by name.
#ifndef TRIAL_INCLUDED
#define TRIAL_INCLUDED
#include "metrics.h"

Quality trial(GameId id, int seats, int matches, const GameRules *rules, const float skill[MAX_SEATS]);
Quality trial_even(GameId id, int seats, int matches, const GameRules *rules); // equally good bots
float trial_strong(GameId id, int seats, int matches, const GameRules *rules); // win rate of a better team

// The tuning history: rules as data. A step changes up to three fields, with one value for
// each crew of 2..6 players. Kept steps add up to the shipped rules; dropped ones are
// measured on top of those.
typedef struct { const char *field; float value[5]; } Change;
typedef struct { GameId id; const char *label; bool kept; Change change[3]; } Step;
extern const Step STEPS[];
extern const int STEP_COUNT;
GameRules rules_after(GameId id, int seats, int step); // of all kept steps up to and including `step`

bool rule_set(GameRules *r, GameId id, const char *name, float value);         // false: no such rule
#endif
