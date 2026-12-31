#include "draw.h"
#include <math.h>
#include <string.h>

const Color SEAT_COLOR[MAX_SEATS] = { // distinct also with common colour blindness
    { 255, 140, 40, 255 }, { 90, 190, 255, 255 }, { 250, 230, 80, 255 },
    { 230, 120, 200, 255 }, { 60, 200, 150, 255 }, { 235, 235, 235, 255 },
};
const Color PLASMA = { 255, 144, 0, 255 };      // PLATO plasma panel, as shown by Cyber1's terminal
const Color PHOSPHOR = { 170, 235, 200, 255 };  // Imlac vector tube

const char *seat_name(const Cast *c, int seat) { return c->human[seat] ? TextFormat("P%d", seat + 1) : "BOT"; }

Color tinted(const Cast *c, int seat, Color original) { return c->colour ? SEAT_COLOR[seat] : original; }

Rectangle fitted(Rectangle s, float aspect) {
    const float w = floorf(fminf(s.width, s.height * aspect)), h = floorf(fminf(s.height, s.width / aspect));
    return (Rectangle){ s.x + floorf((s.width - w) / 2), s.y + floorf((s.height - h) / 2), w, h };
}

void plato_text(Pen p, const char *s, Color c) {
    for (; *s; s++, p.x += 8 * p.dot)
        for (int row = 0; row < 16; row++)
            for (int bits = PLATO_FONT[*s & 127][row], col = 0; bits >> col; col++) {
                if (!(bits >> col & 1)) continue;
                int run = 1;
                while (bits >> (col + run) & 1) run++;
                DrawRectangleRec((Rectangle){ p.x + (float)col * p.dot, p.y + (float)row * p.dot, (float)run * p.dot, p.dot }, c);
                col += run - 1;
            }
}

void plato_centred(Pen p, const char *s, Color c) {
    p.x = floorf(p.x - (float)strlen(s) * 4 * p.dot);
    plato_text(p, s, c);
}

Panel panel_open(void) {
    Panel p = { .dots = LoadRenderTexture(DOTS_W, DOTS_H) };
    return p;
}

void panel_close(Panel p) {
    UnloadRenderTexture(p.dots);
    if (p.enlarged.id) UnloadRenderTexture(p.enlarged);
}

// Whole dots when they nearly fill the screen; otherwise enlarge to the next whole size and
// let the filter shrink it a little, so that all dots look equally wide.
static float zoom(Rectangle screen) {
    const float k = fminf(screen.width / DOTS_W, screen.height / DOTS_H), whole = floorf(k);
    return whole >= 0.9f * k ? whole : k;
}

Panel panel_enlarge(Panel p, Rectangle screen) {
    const int times = (int)ceilf(zoom(screen));
    if (p.enlarged.texture.width != DOTS_W * times) {
        if (p.enlarged.id) UnloadRenderTexture(p.enlarged);
        p.enlarged = LoadRenderTexture(DOTS_W * times, DOTS_H * times);
        SetTextureFilter(p.enlarged.texture, TEXTURE_FILTER_BILINEAR);
    }
    BeginTextureMode(p.enlarged);
    ClearBackground(BLANK);
    BeginBlendMode(BLEND_ALPHA_PREMULTIPLY);
    DrawTexturePro(p.dots.texture, (Rectangle){ 0, 0, DOTS_W, -DOTS_H },
                   (Rectangle){ 0, 0, (float)(DOTS_W * times), (float)(DOTS_H * times) }, (Vector2){ 0 }, 0, WHITE);
    EndBlendMode();
    EndTextureMode();
    return p;
}

void panel_show(const Panel *p, Rectangle screen) {
    const float k = zoom(screen), w = DOTS_W * k, h = DOTS_H * k;
    const Texture2D t = p->enlarged.texture;
    BeginBlendMode(BLEND_ALPHA_PREMULTIPLY);
    DrawTexturePro(t, (Rectangle){ 0, 0, (float)t.width, (float)-t.height },
                   (Rectangle){ screen.x + floorf((screen.width - w) / 2), screen.y + floorf((screen.height - h) / 2), w, h }, (Vector2){ 0 }, 0, WHITE);
    EndBlendMode();
}
