// Empire II (PLATO, autumn 1973), reconstructed: Empire II itself is lost, so
// this follows written accounts of it and the surviving Empire III, which calls
// itself an "optimized" II. All constants are our own tuning. Units are dots of
// the 512 line PLATO panel. See docs/SOURCES.md.
#ifndef EMPIRE_INCLUDED
#define EMPIRE_INCLUDED
#include "core.h"

enum {
    EMPIRE_HZ = 60,
    EMPIRE_W = 764, EMPIRE_H = 480,        // one sector, widened to a shared screen; it wraps
    EMPIRE_TORPS = 64, EMPIRE_BLASTS = 32, EMPIRE_RACE_COUNT = 5,
    EMPIRE_BLAST_TICKS = 30, EMPIRE_GRACE_TICKS = 90,
    EMPIRE_CAP = 360 * EMPIRE_HZ,
};

typedef struct {
    const char *name;
    float speed, accel, turn;   // dots/s, dots/s^2, degrees/s
    float bow;                  // bow thruster relative to the aft one
    float hull;                 // damage divisor: above 1 is tougher
    float yield;                // relative to the rules
    float reload;               // relative to the rules
} EmpireRace;

typedef struct {                // what tuning may touch
    int target;                 // team kills to win; the original had no end
    int teams;
    float pace;                 // of ships
    float torp_speed;
    int torp_ticks;
    float splash;               // blast radius
    float yield;                // % damage at the centre of a blast
    int reload, respawn;        // ticks
    float repair;               // % per second, after repair_delay ticks without a hit
    int repair_delay;
    int bounty;                 // a kill counts double against a team this far in the lead; 0: never
    float vulcan_hull;
} EmpireRules;

typedef struct { float x, y; } Vec;

typedef struct {
    Vec pos, vel;
    float heading;              // degrees, PLATO style: 0 right, 90 up
    float course;               // the heading that was set
    float damage;               // 0..100 %
    int reload, respawn, grace, since_hit;
    int last_foe;               // enemy seat that hurt us last, or -1
    int kills, deaths;
    int thrust;                 // 1 aft thruster, -1 bow thruster, 0 coasting
} EmpireShip;

typedef struct { Vec pos, vel; int ticks, owner; } EmpireTorp;
typedef struct { Vec pos; int ticks; bool big; } EmpireBlast;

typedef struct {
    uint32_t seed, tick, events, rng;
    EmpireRules rules;
    int seats;
    EmpireShip ship[MAX_SEATS];
    EmpireTorp torp[EMPIRE_TORPS];
    EmpireBlast blast[EMPIRE_BLASTS];
    int score[MAX_SEATS];
    int fallen, slayer;         // the last kill, for the message line; -1: none yet
} EmpireState;

extern const EmpireRace EMPIRE_RACES[EMPIRE_RACE_COUNT];

EmpireRules empire_rules(int seats);        // tuned by self-play, see docs/PLAYTEST.md
EmpireState empire_init(uint32_t seed, int seats, EmpireRules rules);
EmpireState empire_step(EmpireState s, const Pads *in);
Summary empire_summary(const EmpireState *s);
Pad empire_bot(const EmpireState *s, int seat, float skill);

int empire_team(const EmpireState *s, int seat);
Vec empire_delta(Vec from, Vec to); // shortest way on the wrapping map
#endif
