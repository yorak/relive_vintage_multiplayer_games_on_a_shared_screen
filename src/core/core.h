// Shared vocabulary of the pure game cores. No raylib, no globals, no I/O.
#ifndef CORE_INCLUDED
#define CORE_INCLUDED
#include <stdbool.h>
#include <stdint.h>

enum { MAX_SEATS = 6 };

enum { // Held-button bits, named by PS3 pad position.
    BTN_UP = 1 << 0, BTN_DOWN = 1 << 1, BTN_LEFT = 1 << 2, BTN_RIGHT = 1 << 3,
    BTN_CROSS = 1 << 4, BTN_CIRCLE = 1 << 5, BTN_SQUARE = 1 << 6, BTN_TRIANGLE = 1 << 7,
    BTN_L1 = 1 << 8, BTN_R1 = 1 << 9, BTN_START = 1 << 10, BTN_SELECT = 1 << 11,
};

enum { // Things that happened during the last step; the app maps them to sound.
    EV_HIT = 1 << 0, EV_WALL = 1 << 1, EV_SCORE = 1 << 2, EV_FIRE = 1 << 3, EV_KILL = 1 << 4,
};

typedef struct { float lx, ly, rx, ry; uint32_t held; } Pad; // sticks in -1..1, y down
typedef struct { Pad seat[MAX_SEATS]; } Pads;

// Game-independent view of a match, used by the metrics, HUD and menus.
typedef struct {
    int teams;
    int team_of[MAX_SEATS];
    int score[MAX_SEATS];   // per team
    float eval[MAX_SEATS];  // per team, 0..1 progress towards winning
    int target;
    bool over;
    bool timed_out;         // ended by the clock and not by reaching the target
    int winner;             // team, or -1
    uint32_t idle;          // bit per seat: player currently cannot act
} Summary;

static inline uint32_t hash_u32(uint32_t x) {
    x ^= x >> 16; x *= 0x7feb352dU; x ^= x >> 15; x *= 0x846ca68bU; return x ^ (x >> 16);
}
static inline uint32_t hash3(uint32_t a, uint32_t b, uint32_t c) {
    return hash_u32(a + 0x9e3779b9U * hash_u32(b + 0x9e3779b9U * hash_u32(c + 1)));
}
static inline float unit(uint32_t h) { return (float)(h >> 8) / 16777216.0f; } // 0..1
static inline uint32_t rng_next(uint32_t *s) { *s += 0x9e3779b9U; return hash_u32(*s); }
static inline float clampf(float v, float lo, float hi) { return v < lo ? lo : v > hi ? hi : v; }
static inline int clampi(int v, int lo, int hi) { return v < lo ? lo : v > hi ? hi : v; }

// The index leading all others by at least `margin` (1 or more), or -1.
int clear_leader(const int *score, int count, int margin);

// Marks the match as ended: by target if someone reached it, else by the clock.
Summary summary_finish(Summary s, uint32_t tick, uint32_t cap);
#endif
