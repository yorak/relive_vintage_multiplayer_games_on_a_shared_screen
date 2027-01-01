#include "empire.h"
#include <math.h>

static const float DT = 1.0f / EMPIRE_HZ, DEG = 0.017453293f;
static const float FUSE_RADIUS = 9;
// Empire III's table gives ratios between ships. These turn them into a playable speed.
static const float THRUST = 17, ROTATION = 13.3f; // dots/s^2 and degrees/s per unit

// Accounts of II rank four races: Federation and Klingon average, Vulcan fast and fragile,
// Romulan slow and strong. Each flies the Empire III ship type that fits best. The Umbrans
// are from Empire III and only appear when five people need five teams.
const EmpireRace EMPIRE_RACES[EMPIRE_RACE_COUNT] = {
    //  name         aft fwd rot  speed hull
    { "Federation",   5,  2,  18,  100, 1.00f }, // type 3
    { "Klingon",      7,  4,  18,  100, 1.00f }, // type 2
    { "Vulcan",       9,  5,  22,  122, 0.85f }, // type 1
    { "Romulan",      2,  1,  10,   84, 1.22f }, // type 5
    { "Umbran",       4,  1,  12,  100, 1.00f }, // type 4
};

static float wrap(float v, float size) { v = fmodf(v, size); return v < 0 ? v + size : v; }
static float nearest(float d, float size) { return d - size * roundf(d / size); }
static float angle_diff(float to, float from) { return nearest(to - from, 360); }
static float length(Vec v) { return sqrtf(v.x * v.x + v.y * v.y); }
static Vec add(Vec a, Vec b, float k) { return (Vec){ a.x + k * b.x, a.y + k * b.y }; }
static Vec polar(float degrees) { return (Vec){ cosf(degrees * DEG), -sinf(degrees * DEG) }; }
static float course(Vec v) { return atan2f(-v.y, v.x) / DEG; }
static Vec wrapped(Vec v) { return (Vec){ wrap(v.x, EMPIRE_W), wrap(v.y, EMPIRE_H) }; }

Vec empire_delta(Vec from, Vec to) {
    return (Vec){ nearest(to.x - from.x, EMPIRE_W), nearest(to.y - from.y, EMPIRE_H) };
}

int empire_team(const EmpireState *s, int seat) { return seat % s->teams; }

// Nothing is known of how ships entered, so they appear anywhere, at rest.
static EmpireShip fresh_ship(EmpireShip old, uint32_t *rng) {
    const Vec at = { unit(rng_next(rng)) * EMPIRE_W, unit(rng_next(rng)) * EMPIRE_H };
    const float heading = unit(rng_next(rng)) * 360;
    return (EmpireShip){ .pos = at, .heading = heading, .course = heading, .last_foe = -1,
                         .kills = old.kills, .deaths = old.deaths };
}

EmpireState empire_init(uint32_t seed, int seats) {
    static const int TEAMS[MAX_SEATS + 1] = { 0, 0, 2, 3, 2, 5, 3 };
    const int n = clampi(seats, 2, MAX_SEATS);
    EmpireState s = { .seed = seed, .rng = hash_u32(seed), .seats = n, .teams = TEAMS[n], .fallen = -1, .slayer = -1 };
    for (int i = 0; i < n; i++) s.ship[i] = fresh_ship((EmpireShip){ 0 }, &s.rng);
    return s;
}

static EmpireState add_blast(EmpireState s, Vec at, bool big) {
    int slot = 0;
    for (int i = 1; i < EMPIRE_BLASTS; i++)
        if (s.blast[i].ticks < s.blast[slot].ticks) slot = i;
    s.blast[slot] = (EmpireBlast){ at, EMPIRE_BLAST_TICKS * (big ? 2 : 1), big };
    return s;
}

// Splash hurts every ship in range, the firing side included.
static EmpireState detonate(EmpireState s, const EmpireTorp *t) {
    const int team = empire_team(&s, t->owner);
    s = add_blast(s, t->pos, false);
    s.events |= EV_HIT;
    for (int i = 0; i < s.seats; i++) {
        EmpireShip *v = &s.ship[i];
        const float d = length(empire_delta(t->pos, v->pos));
        if (v->respawn || d >= EMPIRE_SPLASH) continue;
        v->damage += EMPIRE_YIELD * (1 - d / EMPIRE_SPLASH) / EMPIRE_RACES[empire_team(&s, i)].hull;
        if (empire_team(&s, i) != team) v->last_foe = t->owner;
        if (v->damage < 100) continue;
        v->deaths++;
        v->respawn = EMPIRE_RESPAWN_TICKS;
        s.fallen = i;
        s.slayer = v->last_foe;
        s = add_blast(s, v->pos, true);
        s.events |= EV_KILL;
        if (v->last_foe >= 0) {
            s.ship[v->last_foe].kills++;
            s.score[empire_team(&s, v->last_foe)] += 1;
        }
    }
    return s;
}

static bool stick(float x, float y) { return x * x + y * y > 0.16f; }

// Accounts of II say that torpedoes went in the direction of movement, not of the bow.
Vec empire_tube(const EmpireShip *v) { return polar(length(v->vel) > 1 ? course(v->vel) : v->heading); }

static EmpireState fly(EmpireState s, int seat, const Pad *in) {
    EmpireShip *me = &s.ship[seat];
    const EmpireRace *race = &EMPIRE_RACES[empire_team(&s, seat)];
    const Vec dpad = { (in->held & BTN_RIGHT ? 1.0f : 0) - (in->held & BTN_LEFT ? 1.0f : 0),
                       (in->held & BTN_DOWN ? 1.0f : 0) - (in->held & BTN_UP ? 1.0f : 0) };
    const Vec steer = stick(in->lx, in->ly) ? (Vec){ in->lx, in->ly } : dpad;

    // Setting a course only turns the ship; momentum stays until a burn changes it.
    if (stick(steer.x, steer.y)) me->course = course(steer);
    const float turn = ROTATION * (float)race->rotation * DT;
    me->heading = wrap(me->heading + clampf(angle_diff(me->course, me->heading), -turn, turn), 360);
    me->thrust = in->held & (BTN_CROSS | BTN_L1) ? 1 : in->held & BTN_CIRCLE ? -1 : 0;
    me->sensors = in->held & BTN_TRIANGLE;
    const int push = me->thrust > 0 ? race->aft : me->thrust < 0 ? -race->fwd : 0;
    me->vel = add(me->vel, polar(me->heading), THRUST * (float)push * DT);
    const float v = length(me->vel), top = race->speed;
    if (v > top) me->vel = (Vec){ me->vel.x * top / v, me->vel.y * top / v };
    me->pos = wrapped(add(me->pos, me->vel, DT));

    if (me->reload) me->reload--;
    if (!me->reload && in->held & (BTN_R1 | BTN_SQUARE)) {
        for (int i = 0; i < EMPIRE_TORPS; i++) {
            if (s.torp[i].ticks) continue;
            const Vec d = empire_tube(me);
            s.torp[i] = (EmpireTorp){ wrapped(add(me->pos, d, 12)),
                                      add(me->vel, d, EMPIRE_TORP_SPEED), EMPIRE_TORP_TICKS, seat };
            me->reload = EMPIRE_RELOAD_TICKS;
            s.events |= EV_FIRE;
            break;
        }
    }
    return s;
}

static bool fused(const EmpireState *s, const EmpireTorp *t) {
    for (int i = 0; i < s->seats; i++)
        if (!s->ship[i].respawn &&
            empire_team(s, i) != empire_team(s, t->owner) &&
            length(empire_delta(t->pos, s->ship[i].pos)) < FUSE_RADIUS)
            return true;
    return false;
}

EmpireState empire_step(EmpireState s, const Pads *in) {
    s.events = 0;
    s.tick++;
    for (int i = 0; i < EMPIRE_BLASTS; i++)
        if (s.blast[i].ticks) s.blast[i].ticks--;
    for (int i = 0; i < s.seats; i++) {
        if (!s.ship[i].respawn) s = fly(s, i, &in->seat[i]);
        else if (--s.ship[i].respawn == 0)
            s.ship[i] = fresh_ship(s.ship[i], &s.rng);
    }
    for (int i = 0; i < EMPIRE_TORPS; i++) {
        EmpireTorp *t = &s.torp[i];
        if (!t->ticks) continue;
        t->pos = wrapped(add(t->pos, t->vel, DT));
        t->ticks--;
        if (t->ticks && !fused(&s, t)) continue;
        const EmpireTorp spent = *t;
        t->ticks = 0;
        s = detonate(s, &spent);
    }
    return s;
}

Summary empire_summary(const EmpireState *s) {
    Summary r = { .teams = s->teams, .winner = -1 };
    for (int i = 0; i < s->seats; i++) r.team_of[i] = empire_team(s, i);
    for (int t = 0; t < s->teams; t++) r.score[t] = s->score[t];
    return r;
}

// Torpedoes leave along the line of travel, so the bot flies at a point ahead of its target,
// fires, passes, and comes around again.
Pad empire_bot(const EmpireState *s, int seat, float skill) {
    const EmpireShip *me = &s->ship[seat];
    const float cruise = EMPIRE_RACES[empire_team(s, seat)].speed * 0.8f;
    if (me->respawn) return (Pad){ 0 };
    const uint32_t act = (s->tick + (uint32_t)seat * 7) / 20;

    int foe = -1;
    float best = 1e9f;
    for (int i = 0; i < s->seats; i++) {
        if (s->ship[i].respawn || empire_team(s, i) == empire_team(s, seat)) continue;
        const float gap = length(empire_delta(me->pos, s->ship[i].pos));
        if (gap < best) { best = gap; foe = i; }
    }
    if (foe < 0) return (Pad){ 0 };

    const EmpireShip *o = &s->ship[foe];
    const Vec d = empire_delta(me->pos, o->pos);
    const float reach = EMPIRE_TORP_SPEED * EMPIRE_TORP_TICKS * DT, flight = best / (EMPIRE_TORP_SPEED + length(me->vel));
    const Vec lead = add(d, o->vel, best < reach ? flight * (0.3f + 0.7f * skill) : best / cruise / 2);
    const float noise = unit(hash3(s->seed, act / 2, (uint32_t)seat + 20)) + unit(hash3(s->seed, act / 2, (uint32_t)seat + 40)) - 1.0f;
    const float aim = course(lead) + noise * (16 - 10 * skill);
    const bool passing = best < 110; // too close to turn: carry on and come around
    Vec want = passing ? me->vel : polar(aim);

    for (int i = 0; i < EMPIRE_TORPS; i++) { // side-step torpedoes that are closing in
        const EmpireTorp *t = &s->torp[i];
        if (!t->ticks || empire_team(s, t->owner) == empire_team(s, seat)) continue;
        const Vec gap = empire_delta(t->pos, me->pos), v = { t->vel.x - me->vel.x, t->vel.y - me->vel.y };
        const float speed = length(v) + 1, along = (gap.x * v.x + gap.y * v.y) / speed, miss = (gap.x * -v.y + gap.y * v.x) / speed;
        if (along < 0 || along > 150 || fabsf(miss) > EMPIRE_SPLASH * 0.8f) continue;
        if (unit(hash3(s->seed, (uint32_t)i + act / 3, (uint32_t)seat + 80)) > 0.1f + 0.5f * skill) continue;
        want = (Vec){ miss < 0 ? v.y : -v.y, miss < 0 ? -v.x : v.x };
        break;
    }

    const float w = length(want) + 0.001f;
    const Vec burn = { want.x / w * cruise - me->vel.x, want.y / w * cruise - me->vel.y };
    const float size = length(burn) + 0.01f, off = fabsf(angle_diff(course(burn), me->heading));
    Pad out = { .lx = burn.x / size, .ly = burn.y / size };
    if (size > cruise * 0.1f && off < 25) out.held |= BTN_CROSS;
    const float miss = fabsf(angle_diff(course(empire_tube(me)), aim));
    if (best < reach && best > EMPIRE_SPLASH && miss < 3 + 900 / best &&
        unit(hash3(s->seed, act, (uint32_t)seat + 60)) < 0.35f + 0.6f * skill) out.held |= BTN_R1;
    return out;
}
