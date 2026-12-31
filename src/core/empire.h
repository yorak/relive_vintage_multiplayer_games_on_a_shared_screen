// Empire II (PLATO, autumn 1973), reconstructed. No source survives in reach, so
// the documented mechanics are kept and every constant in EMPIRE_RACES and the
// enum below is our own tuning. See docs/SOURCES.md.
#ifndef EMPIRE_INCLUDED
#define EMPIRE_INCLUDED
#include "core.h"

enum {
    EMPIRE_HZ = 60,
    EMPIRE_SECTOR = 512,                   // one PLATO screen
    EMPIRE_COLS = 3, EMPIRE_ROWS = 2,      // 8 x 8 in the original
    EMPIRE_W = EMPIRE_COLS * EMPIRE_SECTOR, EMPIRE_H = EMPIRE_ROWS * EMPIRE_SECTOR,
    EMPIRE_TORPS = 64, EMPIRE_BLASTS = 32, EMPIRE_RACE_COUNT = 5,
    EMPIRE_TORP_TICKS = 84, EMPIRE_BLAST_TICKS = 30,
    EMPIRE_RESPAWN_TICKS = 120, EMPIRE_GRACE_TICKS = 90,
    EMPIRE_REPAIR_DELAY = 240,
    EMPIRE_CAP = 360 * EMPIRE_HZ,
};

typedef struct {
    const char *name;
    float speed, accel, turn;   // units/s, units/s^2, degrees/s
    float hull;                 // damage divisor: above 1 is tougher
    float yield;                // % damage at the centre of a blast
    int reload;                 // ticks between torpedoes
} EmpireRace;

typedef struct { float x, y; } Vec;

typedef struct {
    Vec pos, vel;
    float heading;              // degrees, PLATO style: 0 right, 90 up
    float damage;               // 0..100 %
    int reload, respawn, grace, since_hit;
    int last_foe;               // enemy seat that hurt us last, or -1
    int kills, deaths;
    bool thrusting;
} EmpireShip;

typedef struct { Vec pos, vel; int ticks, owner; } EmpireTorp;
typedef struct { Vec pos; int ticks; bool big; } EmpireBlast;

typedef struct {
    uint32_t seed, tick, events, rng;
    int seats, teams;
    EmpireShip ship[MAX_SEATS];
    EmpireTorp torp[EMPIRE_TORPS];
    EmpireBlast blast[EMPIRE_BLASTS];
    int score[MAX_SEATS];
} EmpireState;

extern const EmpireRace EMPIRE_RACES[EMPIRE_RACE_COUNT];

EmpireState empire_init(uint32_t seed, int seats);
EmpireState empire_step(EmpireState s, const Pads *in);
Summary empire_summary(const EmpireState *s);
Pad empire_bot(const EmpireState *s, int seat, float skill);

int empire_target(int seats);        // team kills to win
int empire_team(const EmpireState *s, int seat);
Vec empire_delta(Vec from, Vec to); // shortest way on the wrapping map
#endif
