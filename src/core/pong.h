// Pong (Atari, 1972). Units are the board's own: horizontal pixel clocks and
// scan lines, one step per 60 Hz field. See docs/SOURCES.md.
#ifndef PONG_INCLUDED
#define PONG_INCLUDED
#include "core.h"

enum {
    PONG_HZ = 60,
    PONG_LEFT = 80, PONG_RIGHT = 455, PONG_LINES = 246, // visible area
    PONG_RIGHT_CENTRED = 436,             // team play: same run-off as the left side
    PONG_NET_X = 256, PONG_PAD1_X = 128, PONG_PAD2_X = 384,
    PONG_PAD_W = 4, PONG_PAD_H = 15, PONG_BALL = 4,
    PONG_PAD_MIN = 16,                    // the famous unreachable gap at the top
    PONG_PAD_MAX = PONG_LINES - PONG_PAD_H,
    PONG_COLUMN = 40,                     // spacing of teammates' columns
    PONG_SERVE_TICKS = 102,               // 1.7 s 555 timer
    PONG_TARGET = 11,
    PONG_CAP = 240 * PONG_HZ,
};

typedef struct {
    uint32_t seed, tick, events;
    int seats;                // even; seat i plays for side i % 2
    float pad_y[MAX_SEATS];
    int ball_x, ball_y, dir, vy;
    int hits;                 // rally length; drives the 3 horizontal speeds
    int serve_wait;           // > 0 while the ball is hidden
    uint32_t touching;        // seats overlapping the ball on the last field
    int last_hitter;
    int score[2];
} PongState;

PongState pong_init(uint32_t seed, int seats);
PongState pong_step(PongState s, const Pads *in);
Summary pong_summary(const PongState *s);
Pad pong_bot(const PongState *s, int seat, float skill);

int pong_pad_x(int seat);
int pong_right_edge(int seats);
int pong_speed(int hits);                                   // clocks per field
int pong_deflect(int line_in_pad, int line_in_other_pad);   // lines per field
#endif
