// Rendering: reads game states, never changes them.
#ifndef DRAW_INCLUDED
#define DRAW_INCLUDED
#include "games.h"
#include "glyphs.h"
#include "raylib.h"

enum { DOTS_W = 928, DOTS_H = 512, TERMINAL_GAP = 8 }; // menus: a PLATO panel widened to 16:9

typedef struct {
    bool human[MAX_SEATS];
    bool colour;                     // off: monochrome like the originals
} Cast;

extern const Color SEAT_COLOR[MAX_SEATS];
extern const Color PLASMA, PHOSPHOR;

const char *seat_name(const Cast *c, int seat);
Color tinted(const Cast *c, int seat, Color original);
Rectangle fitted(Rectangle screen, float aspect);    // the largest centred box, on whole pixels

// Text in the PLATO character set; one dot is `dot` pixels.
typedef struct { float x, y, dot; } Pen;
void plato_text(Pen p, const char *s, Color c);
void plato_centred(Pen middle, const char *s, Color c);

// A canvas of PLATO dots that stays sharp at any window size.
typedef struct { int w, h; RenderTexture2D dots, enlarged; } Panel;
Panel panel_open(int w, int h);
void panel_close(Panel p);
Panel panel_enlarge(Panel p, Rectangle screen);      // call outside of any drawing mode
void panel_show(const Panel *p, Rectangle screen);

void draw_pong(const PongState *s, const Cast *c, Rectangle screen);
void draw_maze(const MazeState *s, const Cast *c, Rectangle screen);
int empire_columns(int seats);                         // terminals side by side
void draw_empire(const EmpireState *s, const Cast *c); // in dots, onto a Panel
#endif
