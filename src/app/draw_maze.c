#include "draw.h"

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

// Opponents show as their name with eyes that tell which way they look.
static void opponent(Tube t, const char *name, int distance, int relative, Color c) {
    const float w = (float)WALLS[distance] * t.k;
    const int size = (int)clampf(w * 0.42f, 12, 90);
    const float eye = clampf(w * 0.11f, 3, 26), y = t.cy + w * 0.05f;
    text_centred(name, (int)t.cx, (int)(t.cy + w * 0.3f), size, c);
    for (int side = -1; side <= 1; side += 2) {
        // relative: 0 same heading (back turned), 1 looks left, 2 faces us, 3 looks right
        if (relative == 0 || (relative == 1 && side > 0) || (relative == 3 && side < 0)) continue;
        const Vector2 at = { t.cx + (float)side * eye * 1.6f, y };
        DrawCircleLinesV(at, eye, c);
        DrawCircleV(at, eye * 0.4f, c);
    }
}

static void top_view(Rectangle r, MazePose me, Color line, Color mine) {
    const float cell = r.height / MAZE_H, x0 = r.x + (r.width - cell * MAZE_W) / 2;
    for (int y = 0; y < MAZE_H; y++)
        for (int x = 0; x < MAZE_W; x++)
            if (maze_wall(x, y))
                DrawRectangleRec((Rectangle){ x0 + (float)x * cell, r.y + (float)y * cell, cell - 1, cell - 1 }, Fade(line, 0.45f));
    const Vector2 c = { x0 + ((float)me.x + 0.5f) * cell, r.y + ((float)me.y + 0.5f) * cell };
    DrawPoly(c, 3, cell * 0.7f, (float)me.dir * 90 - 90, mine); // points the way we look
}

static void viewport(const MazeState *s, const Cast *c, int seat, Rectangle r) {
    static const char *const COMPASS[4] = { "N", "E", "S", "W" };
    const MazePlayer *me = &s->p[seat];
    const Color mine = SEAT_COLOR[seat];
    const float side = r.height - 24 < r.width - 200 ? r.height - 24 : r.width - 200;
    const float margin = (r.width - side) / 2 > 110 ? (r.width - side) / 2 : 110;
    const Rectangle view = { r.x + margin, r.y + (r.height - side) / 2, side, side };
    const Tube t = { view.x + side / 2, view.y + side / 2, side / 2 / 511, PHOSPHOR, 2 };
    DrawRectangleLinesEx((Rectangle){ r.x + 4, r.y + 4, r.width - 8, r.height - 8 }, 3, Fade(mine, 0.8f));

    DrawText(seat_name(c, seat), (int)r.x + 16, (int)r.y + 16, 30, mine);
    DrawText(TextFormat("%d", me->score), (int)r.x + 16, (int)r.y + 52, 60, mine);
    DrawText(TextFormat("shot %d", me->deaths), (int)r.x + 16, (int)r.y + 114, 20, Fade(mine, 0.7f));
    DrawText(COMPASS[maze_view(me).dir], (int)r.x + 16, (int)(r.y + r.height) - 60, 40, PHOSPHOR);

    if (me->dying) {
        BeginScissorMode((int)view.x, (int)view.y, (int)side, (int)side);
        blast(t, 500.0f * (float)(MAZE_DEATH_TICKS - me->dying) / MAZE_DEATH_TICKS + 60, s->tick / 3 + (uint32_t)seat);
        EndScissorMode();
        if (me->killer >= 0) {
            DrawRectangle((int)t.cx - 150, (int)t.cy - 26, 300, 52, BLACK);
            text_centred(TextFormat("SHOT BY %s", seat_name(c, me->killer)), (int)t.cx, (int)t.cy - 16, 32, SEAT_COLOR[me->killer]);
        }
        return;
    }
    if (me->top_view) { top_view(view, me->pose, PHOSPHOR, mine); return; }

    const MazePose eye = maze_view(me);
    corridor(t, eye);
    for (int d = MAZE_H; d > 0; d--) // far to near
        for (int v = 0; v < s->seats; v++) {
            if (v == seat || maze_distance(eye, s->p[v].pose) != d) continue;
            if (!s->p[v].dying) opponent(t, seat_name(c, v), d, (eye.dir - s->p[v].pose.dir) & 3, SEAT_COLOR[v]);
            else if (s->p[v].dying > MAZE_DEATH_TICKS - MAZE_BLAST_TICKS)
                blast((Tube){ t.cx, t.cy, t.k, SEAT_COLOR[v], 2 }, (float)WALLS[d] * 0.8f, s->tick / 3 + (uint32_t)v);
        }
    // Shared-screen aid: a running shot is visible, so a rival who glances here can dodge.
    int row = 0;
    for (int v = 0; v < s->seats; v++) {
        if (!me->shot[v].ticks) continue;
        const int x = (int)(r.x + r.width) - 84, y = (int)r.y + 16 + 44 * row++;
        DrawText(TextFormat(">%s", seat_name(c, v)), x, y, 20, SEAT_COLOR[v]);
        DrawRectangle(x, y + 24, 70 * me->shot[v].ticks / MAZE_SHOT_TICKS, 6, SEAT_COLOR[v]);
    }
}

static void standings(const MazeState *s, const Cast *c, Rectangle r) {
    text_centred(TextFormat("FIRST TO %d", maze_target(s->seats)), (int)(r.x + r.width / 2), (int)r.y + 40, 30, PHOSPHOR);
    for (int i = 0; i < s->seats; i++)
        DrawText(TextFormat("%-6s %3d   shot %d", seat_name(c, i), s->p[i].score, s->p[i].deaths),
                 (int)(r.x + r.width / 2) - 150, (int)r.y + 110 + 50 * i, 30, SEAT_COLOR[i]);
}

void draw_maze(const MazeState *s, const Cast *c) {
    const int cols = s->seats > 4 ? 3 : 2, rows = s->seats > 2 ? 2 : 1;
    const float w = (float)CANVAS_W / (float)cols, h = (float)CANVAS_H / (float)rows;
    for (int i = 0; i < cols * rows; i++) {
        const Rectangle r = { (float)(i % cols) * w, (float)(i / cols) * h, w, h };
        if (i < s->seats) viewport(s, c, i, r);
        else standings(s, c, r);
    }
}
