#include "draw.h"
#include <math.h>

typedef struct { Rectangle tube; float sx, sy; } Raster; // board clocks and lines to pixels

static void box(Raster r, float x, float y, float w, float h, Color c) { // edges on whole pixels
    const float x0 = roundf(r.tube.x + (x - PONG_LEFT) * r.sx), x1 = roundf(r.tube.x + (x + w - PONG_LEFT) * r.sx);
    const float y0 = roundf(r.tube.y + y * r.sy), y1 = roundf(r.tube.y + (y + h) * r.sy);
    DrawRectangleRec((Rectangle){ x0, y0, x1 - x0, y1 - y0 }, c);
}

// Seven segments, blocky as the original: a..g in bits 0..6.
static void digit(Raster r, int value, float x, float y) {
    static const uint8_t SEGMENTS[10] = { 0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7c, 0x07, 0x7f, 0x67 }; // 7448 shapes
    static const Rectangle AT[7] = { { 0, 0, 16, 4 }, { 12, 0, 4, 16 }, { 12, 16, 4, 16 }, { 0, 28, 16, 4 },
                                     { 0, 16, 4, 16 }, { 0, 0, 4, 16 }, { 0, 14, 16, 4 } };
    const Color grey = { 187, 187, 187, 255 };
    for (int i = 0; i < 7; i++)
        if (SEGMENTS[value] >> i & 1) box(r, x + AT[i].x, y + AT[i].y, AT[i].width, AT[i].height, grey);
}

static void score(Raster r, int value, float x) {
    if (value >= 10) digit(r, value / 10, x, 16);
    digit(r, value % 10, x + 24, 16);
}

void draw_pong(const PongState *s, const Cast *c, Rectangle screen) {
    const Rectangle tube = fitted(screen, 4.0f / 3);
    const Raster r = { tube, tube.width / (float)(PONG_RIGHT - PONG_LEFT), tube.height / PONG_LINES };
    for (int y = 0; y < PONG_LINES; y += 8) box(r, PONG_NET_X + 1, (float)y, 1, 4, WHITE);
    score(r, s->score[0], PONG_NET_X - 72);
    score(r, s->score[1], PONG_NET_X + 32);
    for (int i = 0; i < s->seats && !pong_summary(s).over; i++) { // the attract mode has no paddles
        const float x = (float)pong_pad_x(i);
        box(r, x, (float)(int)s->pad_y[i], PONG_PAD_W, PONG_PAD_H, tinted(c, i, WHITE));
        if (s->serve_wait && s->seats > 2) // who is who, only while the ball is away
            plato_centred((Pen){ roundf(tube.x + (x + 2 - PONG_LEFT) * r.sx), tube.y + tube.height - roundf(tube.height / 16), fmaxf(1, floorf(tube.height / 512)) },
                          seat_name(c, i), tinted(c, i, GRAY));
    }
    if (!s->serve_wait) box(r, (float)s->ball_x, (float)s->ball_y, PONG_BALL, PONG_BALL, WHITE);
}
