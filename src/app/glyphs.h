// Character sets of the original machines. See docs/FIDELITY.md.
#ifndef GLYPHS_INCLUDED
#define GLYPHS_INCLUDED
#include <stdint.h>

enum { IMLAC_STROKES = 48 };
enum { GLYPH_AWAY = 1, GLYPH_TOLEFT, GLYPH_EYES, GLYPH_TORIGHT, GLYPH_UP, GLYPH_RIGHT, GLYPH_DOWN, GLYPH_LEFT, GLYPH_WALL };
typedef struct { int8_t pen, dx, dy; } ImlacStroke;    // pen 0: end, 1: dark, 2: bright
typedef struct { int w, h; const char *rows[24]; } ShipSprite;

extern const uint8_t PLATO_FONT[128][16];
extern const ImlacStroke IMLAC_FONT[128][IMLAC_STROKES];
extern const ShipSprite PLATO_SHIPS[5];
#endif
