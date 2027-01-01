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

static void blast(Tube t, float size, uint32_t seed) {
    for (uint32_t i = 0; i < 14; i++)
        beam(t, 0, 0, (unit(hash3(seed, i, 1)) * 2 - 1) * size, (unit(hash3(seed, i, 2)) * 2 - 1) * size);
}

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

enum { ADVANCE = 11 }; // character pitch: the strokes of every Imlac letter add up to this

static void writing(Tube t, float x, float y, float scale, const char *s) {
    for (; *s; s++, x += ADVANCE * scale) strokes(t, x, y, scale, *s & 127);
}

// Text at pixel position (x, y) of its top left corner, `size` pixels per character.
static void label(float x, float y, float size, Color c, const char *s) {
    writing((Tube){ x, y + size * 1.4f, 1, c, fmaxf(1, size / 9) }, 0, 0, size / 8, s);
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

static void top_view(Tube t, Rectangle r, MazePose me, Color mine) {
    const float cell = r.height / MAZE_H, x0 = r.x + (r.width - cell * MAZE_W) / 2;
    for (int y = 0; y < MAZE_H; y++)
        for (int x = 0; x < MAZE_W; x++) {
            if (!maze_wall(x, y)) continue;
            const Rectangle b = { x0 + (float)x * cell, r.y + (float)y * cell, cell, cell };
            const Vector2 nw = { b.x, b.y }, ne = { b.x + cell, b.y }, sw = { b.x, b.y + cell }, se = { b.x + cell, b.y + cell };
            const float w = fmaxf(1, t.w * 0.6f);
            DrawLineEx(nw, se, w, t.c); // hatched blocks with an outline where they meet a corridor
            DrawLineEx(ne, sw, w, t.c);
            if (!maze_wall(x, y - 1)) DrawLineEx(nw, ne, w, t.c);
            if (!maze_wall(x, y + 1)) DrawLineEx(sw, se, w, t.c);
            if (!maze_wall(x - 1, y)) DrawLineEx(nw, sw, w, t.c);
            if (!maze_wall(x + 1, y)) DrawLineEx(ne, se, w, t.c);
        }
    static const int ARROW[4] = { GLYPH_UP, GLYPH_RIGHT, GLYPH_DOWN, GLYPH_LEFT };
    const float u = cell / 11;
    const Tube a = { x0 + (float)me.x * cell, r.y + (float)(me.y + 1) * cell, 1, mine, t.w * 1.5f };
    strokes(a, 0, 0, u, ARROW[me.dir]);
}

static void viewport(const MazeState *s, const Cast *c, int seat, Rectangle r) {
    static const char *const COMPASS[4] = { "N", "E", "S", "W" };
    const MazePlayer *me = &s->p[seat];
    const Color mine = tinted(c, seat, PHOSPHOR);
    const float side = fminf(r.height * 0.96f, r.width * 0.8f), size = fmaxf(8, fminf(r.height / 34, r.width / 40));
    const Rectangle view = { r.x + fmaxf((r.width - side) / 2, r.width * 0.17f), r.y + (r.height - side) / 2, side, side };
    const Tube t = { view.x + side / 2, view.y + side / 2, side / 2 / 511, PHOSPHOR, fmaxf(1, side / 450) };
    DrawRectangleLinesEx(r, 1, Fade(PHOSPHOR, 0.35f));

    // As on the Imlac's status lines: name, opponents shot, times shot.
    const float x = r.x + size * 0.7f, y = r.y + size * 0.6f;
    label(x, y, size * 1.5f, mine, seat_name(c, seat));
    label(x, y + size * 2.6f, size * 1.5f, mine, TextFormat("%d", me->score));
    label(x, y + size * 5.4f, size * 0.62f, mine, TextFormat("SHOT %d", me->deaths));

    if (me->dying) {
        BeginScissorMode((int)view.x, (int)view.y, (int)side, (int)side);
        blast(t, 500.0f * (float)(MAZE_DEATH_TICKS - me->dying) / MAZE_DEATH_TICKS + 60, s->tick / 3 + (uint32_t)seat);
        EndScissorMode();
        if (me->killer >= 0) {
            const char *by = TextFormat("SHOT BY %s", seat_name(c, me->killer));
            const float w = size * 1.4f * ADVANCE / 8 * (float)strlen(by);
            DrawRectangleRec((Rectangle){ t.cx - w / 2 - size, t.cy - size * 1.6f, w + 2 * size, size * 3 }, BLACK);
            label(t.cx - w / 2, t.cy - size * 0.9f, size * 1.4f, tinted(c, me->killer, PHOSPHOR), by);
        }
        return;
    }
    if (me->top_view) { top_view(t, view, me->pose, mine); return; }

    const MazePose eye = maze_view(me);
    const float boost = fmaxf(1, 900 / side); // at 900 pixels the original sizes read well
    corridor(t, eye);
    writing(t, -4 * 3 * boost, 511 - 10 * 3 * boost, 3 * boost, COMPASS[eye.dir]); // scale 3, top centre
    for (int d = MAZE_H - 1; d > 0; d--) // far to near
        for (int v = 0; v < s->seats; v++) {
            if (v == seat || maze_distance(eye, s->p[v].pose) != d) continue;
            Tube o = t;
            o.c = tinted(c, v, PHOSPHOR);
            if (!s->p[v].dying) opponent(o, seat_name(c, v), d, (eye.dir - s->p[v].pose.dir) & 3, boost);
            else if (s->p[v].dying > MAZE_DEATH_TICKS - MAZE_BLAST_TICKS) blast(o, (float)WALLS[d] * 0.8f, s->tick / 3 + (uint32_t)v);
        }
    // Shared-screen aid: a running shot is visible, so a rival who glances here can dodge.
    int row = 0;
    for (int v = 0; v < s->seats; v++) {
        if (!me->shot[v].ticks) continue;
        const float w = size * 4, sx = x, sy = y + size * (8 + 2.8f * (float)row++);
        const Color ink = tinted(c, v, PHOSPHOR);
        label(sx, sy, size, ink, TextFormat(">%s", seat_name(c, v)));
        DrawRectangleRec((Rectangle){ sx, sy + size * 1.9f, w * 0.9f * (float)me->shot[v].ticks / (float)s->rules.shot_ticks, fmaxf(2, size / 5) }, ink);
    }
}

static void standings(const MazeState *s, const Cast *c, Rectangle r) {
    const float wide = 17 * ADVANCE / 8.0f; // 17 characters, in units of size
    const float size = fminf(r.height / 26, r.width / (wide + 2)), x = r.x + (r.width - wide * size) / 2, y = r.y + r.height / 8;
    label(x, y, size, PHOSPHOR, TextFormat("FIRST TO %d", s->rules.target));
    label(x, y + size * 3, size, PHOSPHOR, "NAME  SCORE  SHOT");
    for (int i = 0; i < s->seats; i++)
        label(x, y + size * (5.5f + 2.2f * (float)i), size, tinted(c, i, PHOSPHOR),
              TextFormat("%-6s %4d  %4d", seat_name(c, i), s->p[i].score, s->p[i].deaths));
}

void draw_maze(const MazeState *s, const Cast *c, Rectangle screen) {
    const int cols = s->seats > 4 ? 3 : 2, rows = s->seats > 2 ? 2 : 1;
    const float w = floorf(screen.width / (float)cols), h = floorf(screen.height / (float)rows);
    for (int i = 0; i < cols * rows; i++) {
        const Rectangle r = { screen.x + (float)(i % cols) * w, screen.y + (float)(i / cols) * h, w, h };
        if (i < s->seats) viewport(s, c, i, r);
        else standings(s, c, r);
    }
}
