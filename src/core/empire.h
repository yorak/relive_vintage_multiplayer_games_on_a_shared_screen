// Empire II (PLATO, autumn 1973), reconstructed: Empire II itself is lost, so
// this follows written accounts of it and the surviving Empire III, which calls
// itself an "optimized" II. Units are dots of the PLATO panel. What is known and
// what is guessed: docs/FIDELITY.md.
#ifndef EMPIRE_INCLUDED
#define EMPIRE_INCLUDED
#include "core.h"

enum {
    EMPIRE_HZ = 60,
    EMPIRE_SECTORS = 8,                            // the universe is 8 x 8 screens
    EMPIRE_SECTOR_W = 438, EMPIRE_SECTOR_H = 448,  // window of the Empire III terminal
    EMPIRE_W = EMPIRE_SECTORS * EMPIRE_SECTOR_W, EMPIRE_H = EMPIRE_SECTORS * EMPIRE_SECTOR_H,
    EMPIRE_TORPS = 64, EMPIRE_BLASTS = 32, EMPIRE_RACE_COUNT = 5,
    // No source gives any of these numbers.
    EMPIRE_TORP_SPEED = 230, EMPIRE_TORP_TICKS = 96, EMPIRE_SPLASH = 40, EMPIRE_YIELD = 36,
    EMPIRE_RELOAD_TICKS = 30, EMPIRE_RESPAWN_TICKS = 120, EMPIRE_BLAST_TICKS = 30,
};

typedef struct {
    const char *name;
    int aft, fwd, rotation;     // AftTH, FwdTH and MaxROT of an Empire III ship type
    float speed;                // dots/s; ours
    float hull;                 // damage divisor: above 1 is tougher; ours
} EmpireRace;

typedef struct { float x, y; } Vec;

typedef struct {
    Vec pos, vel;
    float heading;              // degrees, PLATO style: 0 right, 90 up
    float course;               // the heading that was set
    float damage;               // 0..100 %
    int reload, respawn;
    int last_foe;               // enemy seat that hurt us last, or -1
    int kills, deaths;
    int thrust;                 // 1 aft thruster, -1 bow thruster, 0 coasting
    bool sensors;               // looking at the map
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
    int fallen, slayer;         // the last kill, for the message line; -1: none yet
} EmpireState;

extern const EmpireRace EMPIRE_RACES[EMPIRE_RACE_COUNT];

EmpireState empire_init(uint32_t seed, int seats);
EmpireState empire_step(EmpireState s, const Pads *in);
Summary empire_summary(const EmpireState *s);
Pad empire_bot(const EmpireState *s, int seat, float skill);

Vec empire_tube(const EmpireShip *v);                 // unit vector along which a torpedo leaves
int empire_team(const EmpireState *s, int seat);
Vec empire_delta(Vec from, Vec to); // shortest way on the wrapping map
#endif
