#include "draw.h"

const Color SEAT_COLOR[MAX_SEATS] = { // distinct also with common colour blindness
    { 255, 140, 40, 255 }, { 90, 190, 255, 255 }, { 250, 230, 80, 255 },
    { 230, 120, 200, 255 }, { 60, 200, 150, 255 }, { 235, 235, 235, 255 },
};
const Color PLASMA = { 255, 110, 30, 255 };     // PLATO IV gas-plasma panel
const Color PHOSPHOR = { 170, 235, 200, 255 };  // Imlac vector tube

const char *seat_name(const Cast *c, int seat) {
    return TextFormat(c->human[seat] ? "P%d" : "BOT%d", seat + 1);
}

void text_centred(const char *s, int x, int y, int size, Color c) {
    DrawText(s, x - MeasureText(s, size) / 2, y, size, c);
}

void draw_game(const GameState *g, const Cast *c) {
    switch (g->id) {
    case GAME_EMPIRE: draw_empire(&g->as.empire, c); break;
    case GAME_MAZE: draw_maze(&g->as.maze, c); break;
    default: draw_pong(&g->as.pong, c); break;
    }
}
