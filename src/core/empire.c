#include "empire.h"
#include <math.h>

static const float DT = 1.0f / EMPIRE_HZ, DEG = 0.017453293f;
static const float FUSE_RADIUS = 9;
enum { VULCAN = 2 };

// The accounts give the ranking: Federation and Klingon average, Vulcan fast and
// fragile, Romulan slow and strong. Orion, fast with weak weapons, is from Empire IV.
const EmpireRace EMPIRE_RACES[EMPIRE_RACE_COUNT] = {
    //  name          speed accel turn bow    hull   yield  reload
    { "Federation",   100,   85,  240, 0.55f, 1.00f, 1.00f, 1.00f },
    { "Klingon",      100,   85,  240, 0.55f, 1.00f, 1.00f, 1.00f },
    { "Vulcan",       122,  110,  300, 0.55f, 0.78f, 1.00f, 1.00f }, // hull: see EmpireRules
    { "Romulan",       84,   70,  205, 0.50f, 1.22f, 1.05f, 1.05f },
    { "Orion",        122,  110,  300, 0.55f, 1.00f, 0.94f, 1.00f },
};

EmpireRules empire_rules(int seats) {
    static const int TARGET[MAX_SEATS + 1] = { 0, 0, 5, 8, 14, 10, 18 }, TEAMS[MAX_SEATS + 1] = { 0, 0, 2, 3, 2, 5, 3 };
    const int n = clampi(seats, 2, MAX_SEATS);
    return (EmpireRules){ .target = TARGET[n], .teams = TEAMS[n], .pace = 1, .torp_speed = 280, .torp_ticks = 79,
                          .splash = 40, .yield = 36, .reload = 30, .respawn = 120, .repair = 3, .repair_delay = 240,
                          .vulcan_hull = 0.78f, .bounty = TEAMS[n] == 2 ? 2 : 0 };
}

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

int empire_team(const EmpireState *s, int seat) { return seat % s->rules.teams; }

// The candidate point farthest from living enemies.
static Vec spawn_point(const EmpireState *s, int seat, uint32_t *rng) {
    Vec best = { 0 };
    float best_gap = -1;
    for (int c = 0; c < 8; c++) {
        const Vec at = { unit(rng_next(rng)) * EMPIRE_W, unit(rng_next(rng)) * EMPIRE_H };
        float gap = 1e9f;
        for (int i = 0; i < s->seats; i++)
            if (empire_team(s, i) != empire_team(s, seat) && !s->ship[i].respawn)
                gap = fminf(gap, length(empire_delta(at, s->ship[i].pos)));
        if (gap > best_gap) { best = at; best_gap = gap; }
    }
    return best;
}

static EmpireShip fresh_ship(EmpireShip old, Vec at, float heading) {
    return (EmpireShip){ .pos = at, .heading = heading, .course = heading, .grace = EMPIRE_GRACE_TICKS, .last_foe = -1,
                         .kills = old.kills, .deaths = old.deaths };
}

EmpireState empire_init(uint32_t seed, int seats, EmpireRules rules) {
    EmpireState s = { .seed = seed, .rng = hash_u32(seed), .rules = rules,
                      .seats = clampi(seats, 2, MAX_SEATS), .fallen = -1, .slayer = -1 };
    const float phase = unit(rng_next(&s.rng)) * 360;
    for (int i = 0; i < s.seats; i++) { // a ring, so that nobody starts at an advantage
        const float a = phase + 360.0f * (float)i / (float)s.seats;
        const Vec p = polar(a);
        const Vec at = { EMPIRE_W * (0.5f + 0.36f * p.x), EMPIRE_H * (0.5f + 0.36f * p.y) };
        s.ship[i] = fresh_ship((EmpireShip){ 0 }, at, a + 180);
    }
    return s;
}

static EmpireState add_blast(EmpireState s, Vec at, bool big) {
    int slot = 0;
    for (int i = 1; i < EMPIRE_BLASTS; i++)
        if (s.blast[i].ticks < s.blast[slot].ticks) slot = i;
    s.blast[slot] = (EmpireBlast){ at, EMPIRE_BLAST_TICKS * (big ? 2 : 1), big };
    return s;
}

static float hull_of(const EmpireState *s, int seat) {
    const int race = empire_team(s, seat);
    return race == VULCAN ? s->rules.vulcan_hull : EMPIRE_RACES[race].hull;
}

// Splash hurts every ship in range, the firing side included.
static EmpireState detonate(EmpireState s, const EmpireTorp *t) {
    const int team = empire_team(&s, t->owner);
    const float yield = s.rules.yield * EMPIRE_RACES[team].yield, splash = s.rules.splash;
    s = add_blast(s, t->pos, false);
    s.events |= EV_HIT;
    for (int i = 0; i < s.seats; i++) {
        EmpireShip *v = &s.ship[i];
        const float d = length(empire_delta(t->pos, v->pos));
        if (v->respawn || v->grace || d >= splash) continue;
        v->damage += yield * (1 - d / splash) / hull_of(&s, i);
        v->since_hit = 0;
        if (empire_team(&s, i) != team) v->last_foe = t->owner;
        if (v->damage < 100) continue;
        v->deaths++;
        v->respawn = s.rules.respawn;
        s.fallen = i;
        s.slayer = v->last_foe;
        s = add_blast(s, v->pos, true);
        s.events |= EV_KILL;
        if (v->last_foe >= 0) {
            const int marked = s.rules.bounty ? clear_leader(s.score, s.rules.teams, s.rules.bounty) : -1;
            s.ship[v->last_foe].kills++;
            s.score[empire_team(&s, v->last_foe)] += empire_team(&s, i) == marked ? 2 : 1;
        }
    }
    return s;
}

static bool stick(float x, float y) { return x * x + y * y > 0.16f; }

static EmpireState fly(EmpireState s, int seat, const Pad *in) {
    EmpireShip *me = &s.ship[seat];
    const EmpireRace *race = &EMPIRE_RACES[empire_team(&s, seat)];
    const Vec dpad = { (in->held & BTN_RIGHT ? 1.0f : 0) - (in->held & BTN_LEFT ? 1.0f : 0),
                       (in->held & BTN_DOWN ? 1.0f : 0) - (in->held & BTN_UP ? 1.0f : 0) };
    const Vec steer = stick(in->lx, in->ly) ? (Vec){ in->lx, in->ly } : dpad;

    // Setting a course only turns the ship; momentum stays until a burn changes it.
    if (stick(steer.x, steer.y)) me->course = course(steer);
    const float turn = race->turn * DT;
    me->heading = wrap(me->heading + clampf(angle_diff(me->course, me->heading), -turn, turn), 360);
    me->thrust = in->held & (BTN_CROSS | BTN_L1) ? 1 : in->held & BTN_CIRCLE ? -1 : 0;
    const float push = me->thrust > 0 ? 1 : me->thrust < 0 ? -race->bow : 0;
    me->vel = add(me->vel, polar(me->heading), push * race->accel * s.rules.pace * DT);
    const float v = length(me->vel), top = race->speed * s.rules.pace;
    if (v > top) me->vel = (Vec){ me->vel.x * top / v, me->vel.y * top / v };
    me->pos = wrapped(add(me->pos, me->vel, DT));

    me->since_hit++;
    if (me->since_hit > s.rules.repair_delay) me->damage = fmaxf(0, me->damage - s.rules.repair * DT);
    if (me->grace) me->grace--;
    if (me->reload) me->reload--;
    if (!me->reload && in->held & (BTN_R1 | BTN_SQUARE)) { // the tube is in the bow
        for (int i = 0; i < EMPIRE_TORPS; i++) {
            if (s.torp[i].ticks) continue;
            const Vec d = polar(me->heading);
            s.torp[i] = (EmpireTorp){ wrapped(add(me->pos, d, 12)),
                                      add(me->vel, d, s.rules.torp_speed), s.rules.torp_ticks, seat };
            me->reload = (int)((float)s.rules.reload * race->reload);
            me->grace = 0;
            s.events |= EV_FIRE;
            break;
        }
    }
    return s;
}

static bool fused(const EmpireState *s, const EmpireTorp *t) {
    for (int i = 0; i < s->seats; i++)
        if (!s->ship[i].respawn && !s->ship[i].grace &&
            empire_team(s, i) != empire_team(s, t->owner) &&
            length(empire_delta(t->pos, s->ship[i].pos)) < FUSE_RADIUS)
            return true;
    return false;
}

EmpireState empire_step(EmpireState s, const Pads *in) {
    s.events = 0;
    if (empire_summary(&s).over) return s;
    s.tick++;
    for (int i = 0; i < EMPIRE_BLASTS; i++)
        if (s.blast[i].ticks) s.blast[i].ticks--;
    for (int i = 0; i < s.seats; i++) {
        if (!s.ship[i].respawn) s = fly(s, i, &in->seat[i]);
        else if (--s.ship[i].respawn == 0)
            s.ship[i] = fresh_ship(s.ship[i], spawn_point(&s, i, &s.rng), unit(rng_next(&s.rng)) * 360);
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
    Summary r = { .teams = s->rules.teams, .target = s->rules.target };
    float threat[MAX_SEATS] = { 0 };
    for (int i = 0; i < s->seats; i++) {
        const EmpireShip *v = &s->ship[i];
        r.team_of[i] = empire_team(s, i);
        if (v->respawn) r.idle |= 1u << i;
        else if (v->last_foe >= 0) threat[empire_team(s, v->last_foe)] += v->damage / 100;
    }
    for (int t = 0; t < s->rules.teams; t++) { // damage done counts as half a kill in progress
        r.score[t] = s->score[t];
        r.eval[t] = clampf(((float)s->score[t] + 0.5f * threat[t]) / (float)r.target, 0, 1);
    }
    return summary_finish(r, s->tick, EMPIRE_CAP);
}

Pad empire_bot(const EmpireState *s, int seat, float skill) {
    const EmpireShip *me = &s->ship[seat];
    const EmpireRace *race = &EMPIRE_RACES[empire_team(s, seat)];
    if (me->respawn) return (Pad){ 0 };
    const uint32_t act = (s->tick + (uint32_t)seat * 7) / 20;

    int foe = -1;
    float best = 1e9f;
    Vec to_mate = { 0 };
    for (int i = 0; i < s->seats; i++) {
        const EmpireShip *o = &s->ship[i];
        if (i == seat || o->respawn) continue;
        const Vec d = empire_delta(me->pos, o->pos);
        if (empire_team(s, i) == empire_team(s, seat)) { to_mate = d; continue; }
        const float cost = length(d) - 2 * o->damage + (o->grace ? 300 : 0);
        if (cost < best) { best = cost; foe = i; }
    }

    Vec want = { 0 }; // desired velocity, unnormalised
    Vec aim = { 0 };
    bool shoot = false, dodge = false;
    if (foe >= 0) {
        const EmpireShip *o = &s->ship[foe];
        const Vec d = empire_delta(me->pos, o->pos);
        const float range = length(d) + 1;
        const Vec ahead = { d.x / range, d.y / range };
        const float side = hash3(s->seed, act / 9, (uint32_t)seat) & 1 ? 1.0f : -1.0f;
        const bool hurt = me->damage > 45 + 30 * (1 - skill);
        const float close = hurt ? -1.0f : clampf((range - 150) / 80, -1, 1);
        want = add(want, ahead, close);
        want = add(want, (Vec){ -ahead.y * side, ahead.x * side }, 0.7f);
        want = add(want, to_mate, length(to_mate) < 50 ? -0.014f : 0); // avoid sharing a blast

        // Lead the target, imperfectly.
        const Vec rel = { o->vel.x - me->vel.x, o->vel.y - me->vel.y };
        const Vec at = add(d, rel, range / s->rules.torp_speed * (0.3f + 0.7f * skill));
        const float noise = unit(hash3(s->seed, act, (uint32_t)seat + 20)) +
                            unit(hash3(s->seed, act, (uint32_t)seat + 40)) - 1.0f;
        aim = polar(course(at) + noise * (24 - 14 * skill));
        const float reach = s->rules.torp_speed * (float)s->rules.torp_ticks * DT;
        shoot = length(at) < reach * 0.85f && length(at) > s->rules.splash * 0.8f && !o->grace;
    }
    for (int i = 0; i < EMPIRE_TORPS; i++) { // side-step torpedoes that are closing in
        const EmpireTorp *t = &s->torp[i];
        if (!t->ticks || empire_team(s, t->owner) == empire_team(s, seat)) continue;
        const Vec d = empire_delta(t->pos, me->pos);
        const Vec v = { t->vel.x - me->vel.x, t->vel.y - me->vel.y };
        const float speed = length(v) + 1, along = (d.x * v.x + d.y * v.y) / speed;
        const float miss = (d.x * -v.y + d.y * v.x) / speed;
        if (along < 0 || along > 150 || fabsf(miss) > s->rules.splash * 0.8f) continue;
        if (unit(hash3(s->seed, (uint32_t)i + act / 3, (uint32_t)seat + 80)) > 0.1f + 0.7f * skill) continue;
        const float sign = miss < 0 ? -1.0f : 1.0f;
        want = add(want, (Vec){ -v.y / speed * sign, v.x / speed * sign }, 2);
        dodge = true;
    }

    // One nose serves both the tube and the engine: aim when loaded, burn otherwise.
    Pad out = { 0 };
    const float w = length(want) + 0.001f, cruise = race->speed * s->rules.pace * 0.8f;
    const Vec burn = { want.x / w * cruise - me->vel.x, want.y / w * cruise - me->vel.y };
    const bool attack = shoot && !dodge && me->reload < 14 &&
                        unit(hash3(s->seed, act / 2, (uint32_t)seat + 60)) < 0.35f + 0.6f * skill;
    const float size = length(burn) + 0.01f;
    const Vec face = attack ? aim : (Vec){ burn.x / size, burn.y / size };
    out.lx = face.x;
    out.ly = face.y;
    if (attack && fabsf(angle_diff(course(aim), me->heading)) < 5) out.held |= BTN_R1;
    const float off = fabsf(angle_diff(course(burn), me->heading));
    if (size > cruise * 0.3f && off < 40) out.held |= BTN_CROSS;
    else if (size > cruise * 0.3f && off > 140) out.held |= BTN_CIRCLE;
    return out;
}
