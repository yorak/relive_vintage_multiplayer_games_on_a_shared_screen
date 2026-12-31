#include "draw.h"

static const float SX = 1440.0f / (PONG_RIGHT - PONG_LEFT), SY = (float)CANVAS_H / PONG_LINES; // 4:3 tube

static void box(float x, float y, float w, float h, float left, Color c) {
    DrawRectangleRec((Rectangle){ left + (x - PONG_LEFT) * SX, y * SY, w * SX, h * SY }, c);
}

// Seven segments, blocky as the original: a..g in bits 0..6.
static void digit(int value, float x, float y, float left) {
    static const uint8_t SEGMENTS[10] = { 0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7c, 0x07, 0x7f, 0x67 }; // 7448 shapes
    static const Rectangle AT[7] = { { 0, 0, 16, 4 }, { 12, 0, 4, 16 }, { 12, 16, 4, 16 }, { 0, 28, 16, 4 },
                                     { 0, 16, 4, 16 }, { 0, 0, 4, 16 }, { 0, 14, 16, 4 } };
    const Color grey = { 187, 187, 187, 255 };
    for (int i = 0; i < 7; i++)
        if (SEGMENTS[value] >> i & 1) box(x + AT[i].x, y + AT[i].y, AT[i].width, AT[i].height, left, grey);
}

static void score(int value, float x, float left) {
    if (value >= 10) digit(value / 10, x, 16, left);
    digit(value % 10, x + 24, 16, left);
}

void draw_pong(const PongState *s, const Cast *c) {
    const int right = pong_right_edge(s->seats);
    const float left = (CANVAS_W - (right - PONG_LEFT) * SX) / 2;
    for (int y = 0; y < PONG_LINES; y += 8) box(PONG_NET_X + 1, y, 1, 4, left, WHITE);
    score(s->score[0], PONG_NET_X - 72, left);
    score(s->score[1], PONG_NET_X + 32, left);
    for (int i = 0; i < s->seats; i++) { // 1 v 1 stays monochrome, teams need to find their paddle
        const Color tint = s->seats == 2 ? WHITE : SEAT_COLOR[i];
        box((float)pong_pad_x(i), (float)(int)s->pad_y[i], PONG_PAD_W, PONG_PAD_H, left, tint);
        const int x = (int)(left + (pong_pad_x(i) + 2 - PONG_LEFT) * SX);
        text_centred(seat_name(c, i), x, 6, 20, Fade(SEAT_COLOR[i], 0.8f));
    }
    if (!s->serve_wait) box((float)s->ball_x, (float)s->ball_y, PONG_BALL, PONG_BALL, left, WHITE);
}
