#include "draw.h"
#include <math.h>
#include <stdio.h>
#include <string.h>

// Everything here is in PLATO dots, on or off. Title and message lines above, readouts at
// the sides in the wording of Empire III.
enum { SIDE = (DOTS_W - EMPIRE_W) / 2, TOP = DOTS_H - EMPIRE_H, HEADINGS = 16 };

static void dot(int x, int y, Color c) {
    if (x > SIDE && x < SIDE + EMPIRE_W && y > TOP && y < DOTS_H) DrawRectangle(x, y, 1, 1, c);
}

static bool inked(const ShipSprite *s, float x, float y) {
    const int col = (int)floorf(x + (float)s->w / 2), row = (int)floorf(y + (float)s->h / 2);
    return col >= 0 && row >= 0 && col < s->w && row < s->h && s->rows[row][col] == '#';
}

// The terminal could only show loaded characters, so ships turn in steps.
static void ship_at(const ShipSprite *s, int x, int y, float heading, Color c) {
    const float a = roundf(heading * HEADINGS / 360) * 2 * PI / HEADINGS, co = cosf(a), si = sinf(a);
    for (int dy = -15; dy < 15; dy++)
        for (int dx = -15; dx < 15; dx++) {
            int hits = 0;
            for (int k = 0; k < 4; k++) {
                const float px = (float)dx + 0.25f + 0.5f * (float)(k & 1), py = (float)dy + 0.25f + 0.5f * (float)(k >> 1);
                hits += inked(s, px * co - py * si, px * si + py * co);
            }
            if (hits >= 2) dot(x + dx, y + dy, c);
        }
}

static void ship(const EmpireState *s, const Cast *c, int seat) {
    const EmpireShip *v = &s->ship[seat];
    const int team = empire_team(s, seat);
    if (v->respawn || (v->grace && s->tick / 8 % 2)) return;
    const Color ink = tinted(c, team, PLASMA);
    for (int ix = -1; ix <= 1; ix++) // ghosts, so that crossing an edge looks continuous
        for (int iy = -1; iy <= 1; iy++) {
            const int x = SIDE + (int)v->pos.x + ix * EMPIRE_W, y = TOP + (int)v->pos.y + iy * EMPIRE_H;
            if (x < SIDE - 40 || y < TOP - 30 || x > SIDE + EMPIRE_W + 40 || y > DOTS_H + 30) continue;
            ship_at(&PLATO_SHIPS[team], x, y, v->heading, ink);
            if (v->thrust) {
                const float a = v->heading * DEG2RAD, back = v->thrust > 0 ? -1 : 1, r = 14 + (float)(s->tick / 3 % 4);
                for (int k = 0; k < 3; k++) dot(x + (int)(back * (r + 2 * (float)k) * cosf(a)), y - (int)(back * (r + 2 * (float)k) * sinf(a)), ink);
            }
            if (ix || iy) continue;
            const int gap = PLATO_SHIPS[team].w / 2 + 4;
            const int lx = x + gap > SIDE + EMPIRE_W - 9 ? x - gap - 8 : x + gap, ly = clampi(y - 8, TOP + 1, DOTS_H - 14);
            plato_text((Pen){ (float)lx, (float)ly, 1 }, TextFormat("%d", seat + 1), ink); // its object number
            if (c->colour && v->damage >= 1)
                plato_centred((Pen){ (float)x, (float)clampi(y - 28, TOP + 1, DOTS_H - 16), 1 }, TextFormat("%d%%", (int)v->damage), ink);
        }
}

static void readout(const EmpireState *s, const Cast *c, int seat) {
    const EmpireShip *v = &s->ship[seat];
    const int team = empire_team(s, seat), thrust = v->thrust > 0 ? 9 : v->thrust < 0 ? -5 : 0; // Empire III's 9 : 5
    const Color ink = tinted(c, team, PLASMA);
    Pen p = { seat % 2 ? SIDE + EMPIRE_W + 1 : 0, (float)(TOP + 4 + seat / 2 * 158), 1 };
    const int x = (int)p.x, y = (int)p.y;
#define ROW(...) (plato_text(p, TextFormat(__VA_ARGS__), ink), p.y += 16)
    ROW("%-5s%5s", seat_name(c, seat), v->respawn ? "lost" : "");
    ROW("%s", EMPIRE_RACES[team].name);
    ROW("KILLS %4d", v->kills);
    ROW("VX  %6d", (int)v->vel.x);
    ROW("VY  %6d", (int)-v->vel.y);
    ROW("THR %6d", thrust);
    ROW("DIR %6d", (int)v->heading);
    ROW("DMG %5d%%", v->respawn ? 100 : (int)v->damage);
#undef ROW
    DrawRectangle(x, y + 132, 80, 1, ink);
    DrawRectangle(x, y + 133, (int)(80 * (v->respawn ? 0 : 1 - v->damage / 100)), 6, ink);
}

static void blast(const EmpireState *s, int i) {
    const EmpireBlast *b = &s->blast[i];
    const float life = (float)b->ticks / (EMPIRE_BLAST_TICKS * (b->big ? 2.0f : 1.0f)), grown = 1 - life;
    const int x = SIDE + (int)b->pos.x, y = TOP + (int)b->pos.y;
    for (uint32_t k = 0; k < (b->big ? 160u : 48u); k++) {
        const float a = unit(hash3((uint32_t)i, k, 3)) * 2 * PI, r = sqrtf(unit(hash3((uint32_t)i, k, 4))) * grown * s->rules.splash * (b->big ? 1.3f : 0.9f);
        if (unit(hash3((uint32_t)i, k, 5)) < life * 1.5f) dot(x + (int)(cosf(a) * r), y + (int)(sinf(a) * r), PLASMA);
    }
    for (int k = 0; k < 40; k++) // the reach of the splash
        dot(x + (int)(cosf((float)k * PI / 20) * grown * s->rules.splash), y + (int)(sinf((float)k * PI / 20) * grown * s->rules.splash), PLASMA);
}

void draw_empire(const EmpireState *s, const Cast *c) {
    char line[128] = "";
    for (int t = 0; t < s->rules.teams; t++)
        snprintf(line + strlen(line), sizeof line - strlen(line), "%s%s %d", t ? "    " : "", EMPIRE_RACES[t].name, s->score[t]);
    plato_centred((Pen){ DOTS_W / 2, 0, 1 }, line, PLASMA);
    plato_text((Pen){ SIDE + 1, 0, 1 }, TextFormat("first to %d", s->rules.target), PLASMA);
    if (s->fallen >= 0) {
        const char *who = TextFormat("%s of the %s", seat_name(c, s->fallen), EMPIRE_RACES[empire_team(s, s->fallen)].name);
        plato_text((Pen){ SIDE + 1, 16, 1 }, s->slayer < 0 ? TextFormat("ALL: %s destroyed", who) :
                   TextFormat("ALL: %s destroyed %s", seat_name(c, s->slayer), who), PLASMA);
    }
    DrawRectangle(SIDE, 16, EMPIRE_W, 1, PLASMA);
    DrawRectangle(0, TOP, DOTS_W, 1, PLASMA);
    DrawRectangle(SIDE, TOP, 1, EMPIRE_H, PLASMA);
    DrawRectangle(SIDE + EMPIRE_W, TOP, 1, EMPIRE_H, PLASMA);
    for (int i = 0; i < EMPIRE_BLASTS; i++)
        if (s->blast[i].ticks) blast(s, i);
    for (int i = 0; i < EMPIRE_TORPS; i++) {
        if (!s->torp[i].ticks) continue;
        const int x = SIDE + (int)s->torp[i].pos.x, y = TOP + (int)s->torp[i].pos.y;
        const Color ink = tinted(c, empire_team(s, s->torp[i].owner), PLASMA);
        for (int k = -2; k <= 2; k++) { dot(x + k, y, ink); dot(x, y + k, ink); }
    }
    for (int i = 0; i < s->seats; i++) { ship(s, c, i); readout(s, c, i); }
}
