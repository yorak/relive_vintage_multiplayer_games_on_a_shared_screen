#include "draw.h"
#include <math.h>
#include <string.h>

// "distances to walls": half-width of the corridor at each depth, from the listing.
static const int WALLS[MAZE_DEPTHS + 1] = {
    511, 450, 358, 281, 225, 184, 155, 133, 116, 103, 92, 83, 75, 70, 64, 60, 56, 53, 50,
    47, 45, 43, 41, 39, 37, 35, 33, 31, 29, 27, 25, 23,
};

typedef struct { float cx, cy, k; Color c; float w; } Tube; // centre, units to pixels, beam

static void beam(Tube t, float x1, float y1, float x2, float y2) {
    DrawLineEx((Vector2){ t.cx + x1 * t.k, t.cy + y1 * t.k }, (Vector2){ t.cx + x2 * t.k, t.cy + y2 * t.k }, t.w, t.c);
}

static bool wall_beside(MazePose p, int side) {
    p.dir = (p.dir + side) & 3;
    const MazePose q = maze_ahead(p, 1);
    return maze_wall(q.x, q.y);
}

// Same line-by-line construction as LBIT, RBIT and CLOSEOUT in the listing.
static void corridor(Tube t, MazePose eye) {
    for (int d = 0; d < MAZE_DEPTHS; d++) {
        const MazePose at = maze_ahead(eye, d), next = maze_ahead(eye, d + 1);
        const float a = (float)WALLS[d], b = (float)WALLS[d + 1];
        const bool closed = maze_wall(next.x, next.y);
        for (int side = -1; side <= 1; side += 2) {
            const float s = (float)side;
            if (wall_beside(at, side)) {
                beam(t, s * a, -a, s * b, -b);
                beam(t, s * a, a, s * b, b);
                if (closed) beam(t, s * b, -b, s * b, b);
            } else { // a side passage: its far wall is parallel to the screen
                if (d) beam(t, s * a, -a, s * a, a);
                beam(t, s * a, -b, s * b, -b);
                beam(t, s * a, b, s * b, b);
                if (!closed) beam(t, s * b, -b, s * b, b);
            }
        }
        if (closed) {
            beam(t, -b, -b, b, -b);
            beam(t, -b, b, b, b);
            return;
        }
    }
}

enum { ADVANCE = 11, LINE = 21 }; // character pitch and line feed of the console program

// Runs one display subroutine of the Imlac at (x, y), y up; returns where the beam ends.
static Vector2 strokes(Tube t, float x, float y, float scale, int glyph) {
    for (const ImlacStroke *s = IMLAC_FONT[glyph]; s->pen; s++) {
        const float nx = x + (float)s->dx * scale, ny = y + (float)s->dy * scale;
        if (s->pen == 2 && !s->dx && !s->dy) DrawCircleV((Vector2){ t.cx + x * t.k, t.cy - y * t.k }, fmaxf(t.w * 1.2f, 0.9f * scale * t.k), t.c); // a lit point
        else if (s->pen == 2) beam(t, x, -y, nx, -ny);
        x = nx;
        y = ny;
    }
    return (Vector2){ x, y };
}

static void writing(Tube t, float x, float y, float scale, const char *s) {
    for (; *s; s++, x += ADVANCE * scale) strokes(t, x, y, scale, *s & 127);
}

// EXPLOSIN: three small figures of four random strokes at scale 3, new ones at every sync.
static void explosion(Tube t, float x, float y, float scale, uint32_t seed) {
    for (uint32_t i = 0; i < 12; i++) {
        const uint32_t h = hash3(seed, i, 1);
        const float nx = x + (float)((int)(h & 7) - 3) * scale, ny = y + (float)((int)(h >> 3 & 7) - 3) * scale;
        beam(t, x, -y, nx, -ny);
        x = nx;
        y = ny;
    }
}

// FIGX, HEVIS and FIGEYES: the name stands on the floor of the corridor, drawn at one of four
// scales. Above it are eyes if they face us, or else an arrow telling which way they go.
// `boost` keeps figures readable in small windows.
static void opponent(Tube t, const char *name, int distance, int relative, float boost) {
    static const int EYTAB[4] = { GLYPH_AWAY, GLYPH_TOLEFT, GLYPH_EYES, GLYPH_TORIGHT };
    static const float DSTS[4] = { 0.5f, 1, 2, 3 };
    const float scale = DSTS[3 - distance / 8] * boost, floor_y = -(float)WALLS[distance];
    writing(t, -ADVANCE / 2.0f * scale * (float)strlen(name), floor_y, scale, name);
    const bool eyes = relative == 2;
    strokes(t, 0, floor_y + (eyes ? 3 * scale : 0), eyes ? scale : scale / 2, EYTAB[relative]);
}

// TOPV: lines of characters from (352, 896). A square is 22 units wide: CHARMZE is two hatched
// boxes, and the arrow in our own square is as wide.
static void top_view(Tube t, MazePose me, Color mine) {
    static const int ARROW[4] = { GLYPH_UP, GLYPH_RIGHT, GLYPH_DOWN, GLYPH_LEFT };
    Tube own = t;
    own.c = mine;
    for (int y = 0; y < MAZE_H; y++)
        for (int x = 0; x < MAZE_W; x++) {
            const float px = (float)(352 - 512 + x * 2 * ADVANCE), py = (float)(896 - 512 - (y + 1) * LINE);
            if (x == me.x && y == me.y) strokes(own, px, py, 1, ARROW[me.dir]);
            else if (maze_wall(x, y)) strokes(t, strokes(t, px, py, 1, GLYPH_WALL).x, py, 1, GLYPH_WALL);
        }
}

// Names and counts of everyone down the sides, at the coordinates of display list AD1. The
// last hit is marked with ! at the shooter's score and * at the victim's times shot.
static void scores(const MazeState *s, const Cast *c, Tube t, float boost) {
    static const int ROW[4] = { 192, 64, -64, -192 };
    for (int i = 0; i < s->seats; i++) {
        const float side = i < 4 ? -472 : 468, x = i < 4 ? -504 : 456, y = (float)ROW[i % 4];
        const char *name = seat_name(c, i);
        t.c = tinted(c, i, PHOSPHOR);
        writing(t, side - ADVANCE / 2.0f * boost * (float)strlen(name) + (boost - 1) * 16, y, boost, name);
        writing(t, x, y - LINE * boost, boost, TextFormat("%3d%s", s->p[i].score, i == s->shooter ? "!" : ""));
        writing(t, x, y - 2 * LINE * boost, boost, TextFormat("%3d%s", s->p[i].deaths, i == s->victim ? "*" : ""));
    }
}

// Display list AD2: who did it, and eight pieces flying apart in opposite pairs.
static void blown_up(const MazeState *s, const Cast *c, Tube t, int seat, float boost) {
    const MazePlayer *me = &s->p[seat];
    const int ticks = MAZE_DEATH_TICKS - me->dying;
    writing(t, -192, 128, 2 * boost, "YOU WERE SHOT BY:");
    Tube by = t;
    by.c = tinted(c, me->killer, PHOSPHOR);
    writing(by, -ADVANCE * boost * 2, 0, 2 * boost, seat_name(c, me->killer));
    for (uint32_t i = 0; i < 8; i++) {
        const uint32_t h = hash3(s->seed + (uint32_t)me->deaths, i / 2, (uint32_t)seat);
        int dx = (int)(h & 7) - 4, dy = (int)(h >> 3 & 7) - 4; // units per sync
        if (!dx) dx = 1;
        if (!dy) dy = 1;
        const float way = i % 2 ? -1.0f : 1.0f;
        explosion(t, way * (float)(dx * ticks), way * (float)(dy * ticks), 3 * boost, hash3(s->tick, i, (uint32_t)seat));
    }
}

static void terminal(const MazeState *s, const Cast *c, int seat, Rectangle r) {
    static const char *const COMPASS[4] = { "N", "E", "S", "W" };
    const MazePlayer *me = &s->p[seat];
    const float side = fminf(r.height * 0.96f, r.width * 0.84f);
    const Rectangle view = { r.x + (r.width - side) / 2, r.y + (r.height - side) / 2, side, side };
    const Tube t = { view.x + side / 2, view.y + side / 2, side / 2 / 512, PHOSPHOR, fmaxf(1, side / 450) };
    const float boost = fmaxf(1, 900 / side); // at 900 pixels the original sizes read well
    DrawRectangleLinesEx(r, 1, Fade(PHOSPHOR, 0.35f));
    Tube tag = { r.x + side / 90, r.y + side / 20, 1, Fade(tinted(c, seat, PHOSPHOR), 0.7f), t.w };
    if (s->seats > 1) writing(tag, 0, 0, fmaxf(1, side / 420), seat_name(c, seat)); // whose screen this is

    if (me->dying) { blown_up(s, c, t, seat, boost); return; }
    const MazePose eye = maze_view(me);
    writing(t, 0, 464, 3 * boost * 0.8f, COMPASS[eye.dir]);
    scores(s, c, t, boost);
    if (me->top_view) { top_view(t, eye, tinted(c, seat, PHOSPHOR)); return; }

    corridor(t, eye);
    for (int d = MAZE_H - 1; d > 0; d--) // far to near
        for (int v = 0; v < s->seats; v++) {
            if (v == seat || maze_distance(eye, s->p[v].pose) != d) continue;
            Tube o = t;
            o.c = tinted(c, v, PHOSPHOR);
            if (!s->p[v].dying) opponent(o, seat_name(c, v), d, (eye.dir - s->p[v].pose.dir) & 3, boost);
            else if (s->p[v].dying > MAZE_DEATH_TICKS - MAZE_BLAST_TICKS) explosion(o, 0, -(float)WALLS[d], 3 * boost, hash3(s->tick, (uint32_t)v, 0));
        }
}

void draw_maze(const MazeState *s, const Cast *c, Rectangle screen) {
    const int cols = s->seats > 4 ? 3 : 2, rows = s->seats > 2 ? 2 : 1;
    const float w = floorf(screen.width / (float)cols), h = floorf(screen.height / (float)rows);
    for (int i = 0; i < s->seats; i++)
        terminal(s, c, i, (Rectangle){ screen.x + (float)(i % cols) * w, screen.y + (float)(i / cols) * h, w, h });
}
