// Rendering: reads game states, never changes them.
#ifndef DRAW_INCLUDED
#define DRAW_INCLUDED
#include "games.h"
#include "raylib.h"

enum { CANVAS_W = 1920, CANVAS_H = 1080 };

typedef struct { bool human[MAX_SEATS]; } Cast; // who sits where

extern const Color SEAT_COLOR[MAX_SEATS];
extern const Color PLASMA, PHOSPHOR;

const char *seat_name(const Cast *c, int seat);
void text_centred(const char *s, int x, int y, int size, Color c);
void draw_game(const GameState *g, const Cast *c);
void draw_pong(const PongState *s, const Cast *c);
void draw_maze(const MazeState *s, const Cast *c);
void draw_empire(const EmpireState *s, const Cast *c);
#endif
