#include "draw.h"
#include <math.h>

static const float OX = (CANVAS_W - EMPIRE_W) / 2.0f, OY = (CANVAS_H - EMPIRE_H) / 2.0f;

// Ship outlines as polylines, nose to the right; { 99, 99 } lifts the pen.
#define PEN_UP { 99, 99 }
static const Vector2 HULLS[EMPIRE_RACE_COUNT][16] = {
    { { 16, 0 }, { 11, -7 }, { 3, -7 }, { -1, 0 }, { 3, 7 }, { 11, 7 }, { 16, 0 }, PEN_UP, { -1, 0 }, { -9, 0 }, { -9, -7 }, { -17, -7 }, PEN_UP, { -9, 0 }, { -9, 7 }, { -17, 7 } },
    { { 15, 0 }, { 4, -5 }, { -10, -17 }, { -7, -5 }, { -14, 0 }, { -7, 5 }, { -10, 17 }, { 4, 5 }, { 15, 0 } },
    { { 17, 0 }, { -12, -8 }, { -6, 0 }, { -12, 8 }, { 17, 0 } },
    { { 14, 0 }, { 0, -11 }, { -14, 0 }, { 0, 11 }, { 14, 0 }, PEN_UP, { 5, 0 }, { -5, 0 } },
    { { 17, 0 }, { 12, -4 }, { 8, 0 }, { 12, 4 }, { 17, 0 }, PEN_UP, { 8, 0 }, { -8, 0 }, PEN_UP, { -14, -14 }, { -6, -9 }, { -8, 0 }, { -6, 9 }, { -14, 14 } },
};

static Vector2 on_screen(Vec p) { return (Vector2){ OX + p.x, OY + p.y }; }

static void hull(int race, Vector2 at, float heading, float scale, Color c) {
    const float a = -heading * DEG2RAD, co = cosf(a) * scale, si = sinf(a) * scale;
    bool pen = false;
    Vector2 last = { 0 };
    for (int i = 0; i < 16; i++) {
        const Vector2 h = HULLS[race][i];
        if (i && h.x == 0 && h.y == 0) break; // unused tail
        if (h.x == 99) { pen = false; continue; }
        const Vector2 p = { at.x + h.x * co - h.y * si, at.y + h.x * si + h.y * co };
        if (pen) DrawLineEx(last, p, 2, c);
        last = p;
        pen = true;
    }
}

static void ship(const EmpireState *s, const Cast *c, int seat) {
    const EmpireShip *v = &s->ship[seat];
    const int team = empire_team(s, seat);
    if (v->respawn) return;
    const Color tint = v->grace && s->tick / 6 % 2 ? Fade(SEAT_COLOR[team], 0.35f) : SEAT_COLOR[team];
    for (int ix = -1; ix <= 1; ix++) // ghosts, so that crossing an edge looks continuous
        for (int iy = -1; iy <= 1; iy++) {
            const Vector2 at = on_screen((Vec){ v->pos.x + (float)ix * EMPIRE_W, v->pos.y + (float)iy * EMPIRE_H });
            if (at.x < OX - 40 || at.y < OY - 40 || at.x > OX + EMPIRE_W + 40 || at.y > OY + EMPIRE_H + 40) continue;
            if (v->thrusting) {
                const float a = -v->heading * DEG2RAD, f = 24 + (float)(s->tick % 4) * 3;
                DrawLineEx((Vector2){ at.x - 17 * cosf(a), at.y - 17 * sinf(a) },
                           (Vector2){ at.x - f * cosf(a), at.y - f * sinf(a) }, 3, PLASMA);
            }
            hull(team, at, v->heading, 1.15f, tint);
            text_centred(seat_name(c, seat), (int)at.x, (int)at.y + 24, 20, tint);
            if (v->damage >= 1) text_centred(TextFormat("%d%%", (int)v->damage), (int)at.x, (int)at.y - 42, 20,
                                             v->damage > 60 ? RED : Fade(PLASMA, 0.9f));
        }
}

static void panel(const EmpireState *s, const Cast *c, int team) {
    const int x = team % 2 ? (int)(OX + EMPIRE_W) + 14 : 14, y = 40 + team / 2 * 340;
    const Color tint = SEAT_COLOR[team];
    DrawText(EMPIRE_RACES[team].name, x, y, 24, tint);
    DrawText(TextFormat("%d", s->score[team]), x, y + 28, 80, tint);
    int row = 0;
    for (int i = 0; i < s->seats; i++) {
        if (empire_team(s, i) != team) continue;
        const EmpireShip *v = &s->ship[i];
        const int top = y + 116 + 62 * row++;
        DrawText(TextFormat("%s  %d kills", seat_name(c, i), v->kills), x, top, 20, tint);
        DrawRectangleLines(x, top + 26, 160, 14, Fade(tint, 0.6f));
        DrawRectangle(x + 2, top + 28, (int)(156 * (v->respawn ? 0 : 1 - v->damage / 100)), 10, tint);
    }
}

void draw_empire(const EmpireState *s, const Cast *c) {
    BeginScissorMode((int)OX, (int)OY, EMPIRE_W, EMPIRE_H);
    for (uint32_t i = 0; i < 220; i++)
        DrawPixelV(on_screen((Vec){ unit(hash3(s->seed, i, 1)) * EMPIRE_W, unit(hash3(s->seed, i, 2)) * EMPIRE_H }), Fade(PLASMA, 0.8f));
    for (int k = 0; k < EMPIRE_W; k += 16) DrawPixelV(on_screen((Vec){ (float)k, EMPIRE_SECTOR }), PLASMA);
    for (int col = 1; col < EMPIRE_COLS; col++)
        for (int k = 0; k < EMPIRE_H; k += 16) DrawPixelV(on_screen((Vec){ (float)(col * EMPIRE_SECTOR), (float)k }), PLASMA);
    for (int i = 0; i < EMPIRE_COLS * EMPIRE_ROWS; i++)
        DrawText(TextFormat("sector %d,%d", i % EMPIRE_COLS + 1, i / EMPIRE_COLS + 1), (int)OX + i % EMPIRE_COLS * EMPIRE_SECTOR + 8,
                 (int)OY + i / EMPIRE_COLS * EMPIRE_SECTOR + 8, 20, Fade(PLASMA, 0.5f));
    for (int i = 0; i < EMPIRE_BLASTS; i++) {
        const EmpireBlast *b = &s->blast[i];
        if (!b->ticks) continue;
        const float life = (float)b->ticks / (EMPIRE_BLAST_TICKS * (b->big ? 2.0f : 1.0f));
        const Vector2 at = on_screen(b->pos);
        DrawCircleLinesV(at, (1 - life) * 70, Fade(PLASMA, life)); // the splash radius
        for (uint32_t k = 0; k < (b->big ? 40u : 16u); k++) {
            const float a = unit(hash3((uint32_t)i, k, 3)) * 2 * PI, r = unit(hash3((uint32_t)i, k, 4)) * (1 - life) * (b->big ? 110 : 60);
            DrawRectangle((int)(at.x + cosf(a) * r), (int)(at.y + sinf(a) * r), 3, 3, Fade(PLASMA, life));
        }
    }
    for (int i = 0; i < EMPIRE_TORPS; i++)
        if (s->torp[i].ticks) {
            const Vector2 at = on_screen(s->torp[i].pos);
            const Color tint = SEAT_COLOR[empire_team(s, s->torp[i].owner)];
            DrawLineEx((Vector2){ at.x - 5, at.y }, (Vector2){ at.x + 5, at.y }, 2, tint);
            DrawLineEx((Vector2){ at.x, at.y - 5 }, (Vector2){ at.x, at.y + 5 }, 2, tint);
        }
    for (int i = 0; i < s->seats; i++) ship(s, c, i);
    EndScissorMode();
    DrawRectangleLinesEx((Rectangle){ OX - 2, OY - 2, EMPIRE_W + 4, EMPIRE_H + 4 }, 2, Fade(PLASMA, 0.7f));
    for (int t = 0; t < s->teams; t++) panel(s, c, t);
    DrawText(TextFormat("FIRST TO %d", empire_target(s->seats)), 14, 8, 22, PLASMA);
}
