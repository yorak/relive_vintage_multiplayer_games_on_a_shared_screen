#include "draw.h"
#include <math.h>
#include <string.h>

// One PLATO terminal for each player, laid out like Empire III's and in dots that are on or
// off. As in Empire II a terminal shows the sector its ship is in, and nothing beyond.
enum { PANEL = 512, TOP = PANEL - EMPIRE_SECTOR_H, COLUMN = EMPIRE_SECTOR_W, HEADINGS = 16 };

typedef struct { int x, y; } Port; // top left corner of a sector window on the canvas

static void dot(Port p, int x, int y, Color c) {
    if (x >= 0 && x < EMPIRE_SECTOR_W && y > 0 && y < EMPIRE_SECTOR_H) DrawRectangle(p.x + x, p.y + y, 1, 1, c);
}

static bool inked(const ShipSprite *s, float x, float y) {
    const int col = (int)floorf(x + (float)s->w / 2), row = (int)floorf(y + (float)s->h / 2);
    return col >= 0 && row >= 0 && col < s->w && row < s->h && s->rows[row][col] == '#';
}

// The terminal could only show loaded characters, so ships turn in steps.
static void ship_at(Port p, const ShipSprite *s, int x, int y, float heading, Color c) {
    const float a = roundf(heading * HEADINGS / 360) * 2 * PI / HEADINGS, co = cosf(a), si = sinf(a);
    for (int dy = -15; dy < 15; dy++)
        for (int dx = -15; dx < 15; dx++) {
            int hits = 0;
            for (int k = 0; k < 4; k++) {
                const float px = (float)dx + 0.25f + 0.5f * (float)(k & 1), py = (float)dy + 0.25f + 0.5f * (float)(k >> 1);
                hits += inked(s, px * co - py * si, px * si + py * co);
            }
            if (hits >= 2) dot(p, x + dx, y + dy, c);
        }
}

static Port sector_of(Vec v) { return (Port){ (int)v.x / EMPIRE_SECTOR_W, (int)v.y / EMPIRE_SECTOR_H }; }

// Where something is in the window that shows `sector`, across the edges of the universe too.
static Port seen(Port sector, Vec at) {
    const Vec middle = { ((float)sector.x + 0.5f) * EMPIRE_SECTOR_W, ((float)sector.y + 0.5f) * EMPIRE_SECTOR_H }, d = empire_delta(middle, at);
    return (Port){ (int)floorf(d.x) + EMPIRE_SECTOR_W / 2, (int)floorf(d.y) + EMPIRE_SECTOR_H / 2 };
}

static bool near_window(Port at, int margin) {
    return at.x > -margin && at.y > -margin && at.x < EMPIRE_SECTOR_W + margin && at.y < EMPIRE_SECTOR_H + margin;
}

static void ship(Port p, Port sector, const EmpireState *s, const Cast *c, int seat) {
    const EmpireShip *v = &s->ship[seat];
    const int team = empire_team(s, seat);
    const Port at = seen(sector, v->pos);
    if (v->respawn || !near_window(at, 0)) return;
    const Color ink = tinted(c, team, PLASMA);
    ship_at(p, &PLATO_SHIPS[team], at.x, at.y, v->heading, ink);
    const int gap = PLATO_SHIPS[team].w / 2 + 4; // its object number
    plato_text((Pen){ (float)(p.x + (at.x + gap > EMPIRE_SECTOR_W - 9 ? at.x - gap - 8 : at.x + gap)), (float)(p.y + clampi(at.y - 8, 1, EMPIRE_SECTOR_H - 14)), 1 },
               TextFormat("%d", seat + 1), ink);
}

static void blast(Port p, Port sector, const EmpireBlast *b, uint32_t seed) {
    const Port at = seen(sector, b->pos);
    if (!b->ticks || !near_window(at, EMPIRE_SPLASH)) return;
    const float life = (float)b->ticks / (EMPIRE_BLAST_TICKS * (b->big ? 2.0f : 1.0f)), grown = 1 - life;
    for (uint32_t k = 0; k < (b->big ? 160u : 48u); k++) {
        const float a = unit(hash3(seed, k, 3)) * 2 * PI, r = sqrtf(unit(hash3(seed, k, 4))) * grown * EMPIRE_SPLASH;
        if (unit(hash3(seed, k, 5)) < life * 1.5f) dot(p, at.x + (int)(cosf(a) * r), at.y + (int)(sinf(a) * r), PLASMA);
    }
}

static void window(Port p, const EmpireState *s, const Cast *c, int seat) {
    const Port sector = sector_of(s->ship[seat].pos);
    for (int i = 0; i < EMPIRE_BLASTS; i++) blast(p, sector, &s->blast[i], (uint32_t)i);
    for (int i = 0; i < EMPIRE_TORPS; i++) {
        const Port at = seen(sector, s->torp[i].pos);
        if (!s->torp[i].ticks || !near_window(at, 2)) continue;
        for (int k = -1; k <= 1; k++) { dot(p, at.x + k, at.y, PLASMA); dot(p, at.x, at.y + k, PLASMA); }
    }
    for (int i = 0; i < s->seats; i++) ship(p, sector, s, c, i);
}

static void sensors(Port p, const EmpireState *s, const Cast *c) { // the map: all 8 x 8 sectors
    for (int k = 1; k < EMPIRE_SECTORS; k++)
        for (int i = 0; i < EMPIRE_SECTOR_H; i += 8) {
            dot(p, k * EMPIRE_SECTOR_W / EMPIRE_SECTORS, i, PLASMA);
            dot(p, i, k * EMPIRE_SECTOR_H / EMPIRE_SECTORS, PLASMA);
        }
    for (int i = 0; i < s->seats; i++)
        if (!s->ship[i].respawn)
            plato_text((Pen){ (float)(p.x + clampi((int)s->ship[i].pos.x / EMPIRE_SECTORS - 4, 1, EMPIRE_SECTOR_W - 9)), (float)(p.y + clampi((int)s->ship[i].pos.y / EMPIRE_SECTORS - 8, 1, EMPIRE_SECTOR_H - 16)), 1 },
                       TextFormat("%d", i + 1), tinted(c, empire_team(s, i), PLASMA));
}

static void terminal(Port o, const EmpireState *s, const Cast *c, int seat) {
    const EmpireShip *v = &s->ship[seat];
    const EmpireRace *race = &EMPIRE_RACES[empire_team(s, seat)];
    const Port p = { o.x, o.y + TOP };
    Pen line = { (float)o.x, (float)o.y, 1 };
#define WRITE(...) (plato_text(line, TextFormat(__VA_ARGS__), PLASMA), line.y += 16)
    line.x += 232;
    plato_text(line, TextFormat("%s of the %s", seat_name(c, seat), race->name), tinted(c, empire_team(s, seat), PLASMA));
    line = (Pen){ (float)o.x, (float)o.y + 17, 1 };
    if (s->fallen >= 0) {
        if (s->slayer < 0) WRITE("ALL:%s was lost", seat_name(c, s->fallen));
        else WRITE("ALL:%s destroyed %s", seat_name(c, s->slayer), seat_name(c, s->fallen));
    }
    line = (Pen){ (float)o.x, (float)o.y + 33, 1 };
    for (int t = 0; t < s->teams; t++) { // three teams fit on a line
        if (t == 3) { line.x = (float)o.x; line.y += 15; }
        plato_text(line, TextFormat("%s %d", EMPIRE_RACES[t].name, s->score[t]), PLASMA);
        line.x += 136;
    }
    DrawRectangle(o.x, o.y + 16, PANEL, 1, PLASMA);
    DrawRectangle(o.x, p.y, PANEL, 1, PLASMA);
    DrawRectangle(o.x + COLUMN, p.y, 1, EMPIRE_SECTOR_H, PLASMA);

    const int x = o.x + COLUMN + 1, cx = x + 35, cy = o.y + 117;
    line = (Pen){ (float)x, (float)o.y + 65, 1 };
    WRITE("  Id%d", seat + 1);
    DrawRectangle(cx, cy - 36, 1, 73, PLASMA); // a cross through the middle of the universe, and our place
    DrawRectangle(x, cy, 72, 1, PLASMA);
    const int mx = x + (int)(v->pos.x * 66 / EMPIRE_W), my = cy - 36 + (int)(v->pos.y * 67 / EMPIRE_H);
    DrawRectangle(mx, my, 6, 1, PLASMA); DrawRectangle(mx, my + 5, 6, 1, PLASMA);
    DrawRectangle(mx, my, 1, 6, PLASMA); DrawRectangle(mx + 5, my, 1, 6, PLASMA);
    line.y = (float)o.y + 161;
    WRITE("%4d,%4d", (int)v->pos.x, EMPIRE_H - (int)v->pos.y);
    WRITE("VX %4d", (int)v->vel.x);
    WRITE("VY %4d", (int)-v->vel.y);
    DrawRectangle(x - 1, o.y + 222, 74, 2, PLASMA);
    line.y = (float)o.y + 225;
    WRITE("KILLS%4d", v->kills);
    WRITE("THR %3d", v->thrust > 0 ? race->aft : v->thrust < 0 ? -race->fwd : 0);
    WRITE("DIR %3d", (int)v->heading);
    WRITE("SET %3d", ((int)roundf(v->course) + 360) % 360);
    WRITE("DMG %3d%%", v->respawn ? 100 : (int)v->damage);
#undef WRITE
    if (v->sensors) sensors(p, s, c);
    else window(p, s, c, seat);
}

int empire_columns(int seats) { return seats < 4 ? seats : seats == 4 ? 2 : 3; }

void draw_empire(const EmpireState *s, const Cast *c) {
    const int cols = empire_columns(s->seats);
    for (int i = 0; i < s->seats; i++) terminal((Port){ i % cols * (PANEL + TERMINAL_GAP), i / cols * (PANEL + TERMINAL_GAP) }, s, c, i);
}
