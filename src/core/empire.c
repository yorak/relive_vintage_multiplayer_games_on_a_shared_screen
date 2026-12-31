#include "empire.h"
#include <math.h>

static const float DT = 1.0f / EMPIRE_HZ, DEG = 0.017453293f;
static const float TORP_SPEED = 400, BLAST_RADIUS = 70, FUSE_RADIUS = 15, REPAIR = 3;

// Average, slow and strong, fast with weak weapons, fast and fragile, average.
const EmpireRace EMPIRE_RACES[EMPIRE_RACE_COUNT] = {
    //  name          speed accel turn hull  yield reload
    { "FEDERATION",   170,  150,  240, 1.00f, 36, 30 },
    { "ROMULAN",      135,  115,  200, 1.10f, 38, 32 },
    { "ORION",        215,  200,  290, 1.00f, 33, 28 },
    { "VULCAN",       215,  200,  290, 0.88f, 36, 30 },
    { "KLINGON",      170,  150,  240, 1.00f, 36, 30 },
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

// Tuned by self-play so that every crew size plays for about two minutes.
int empire_target(int seats) {
    static const int KILLS[MAX_SEATS + 1] = { 0, 0, 4, 7, 12, 11, 17 };
    return KILLS[clampi(seats, 0, MAX_SEATS)];
}

// Pairs for an even crew, everyone for themselves otherwise.
int empire_team(const EmpireState *s, int seat) { return seat % s->teams; }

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
    return (EmpireShip){ .pos = at, .heading = heading, .grace = EMPIRE_GRACE_TICKS, .last_foe = -1,
                         .kills = old.kills, .deaths = old.deaths };
}

EmpireState empire_init(uint32_t seed, int seats) {
    EmpireState s = { .seed = seed, .rng = hash_u32(seed), .seats = clampi(seats, 2, MAX_SEATS) };
    s.teams = s.seats >= 4 && s.seats % 2 == 0 ? s.seats / 2 : s.seats;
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

// Splash hurts every ship in range, the firing side included.
static EmpireState detonate(EmpireState s, const EmpireTorp *t) {
    const int team = empire_team(&s, t->owner);
    const float yield = EMPIRE_RACES[team].yield;
    s = add_blast(s, t->pos, false);
    s.events |= EV_HIT;
    for (int i = 0; i < s.seats; i++) {
        EmpireShip *v = &s.ship[i];
        const float d = length(empire_delta(t->pos, v->pos));
        if (v->respawn || v->grace || d >= BLAST_RADIUS) continue;
        v->damage += yield * (1 - d / BLAST_RADIUS) / EMPIRE_RACES[empire_team(&s, i)].hull;
        v->since_hit = 0;
        if (empire_team(&s, i) != team) v->last_foe = t->owner;
        if (v->damage < 100) continue;
        v->deaths++;
        v->respawn = EMPIRE_RESPAWN_TICKS;
        s = add_blast(s, v->pos, true);
        s.events |= EV_KILL;
        if (v->last_foe >= 0) {
            s.ship[v->last_foe].kills++;
            s.score[empire_team(&s, v->last_foe)]++;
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

    if (stick(steer.x, steer.y)) { // set course: the ship swings round to it
        const float turn = race->turn * DT;
        me->heading = wrap(me->heading + clampf(angle_diff(course(steer), me->heading), -turn, turn), 360);
    }
    me->thrusting = in->held & (BTN_CROSS | BTN_L1);
    if (me->thrusting) me->vel = add(me->vel, polar(me->heading), race->accel * DT);
    const float v = length(me->vel); // "modified" Newton: momentum is kept, speed is capped
    if (v > race->speed) me->vel = (Vec){ me->vel.x * race->speed / v, me->vel.y * race->speed / v };
    me->pos = wrapped(add(me->pos, me->vel, DT));

    me->since_hit++;
    if (me->since_hit > EMPIRE_REPAIR_DELAY) me->damage = fmaxf(0, me->damage - REPAIR * DT);
    if (me->grace) me->grace--;
    if (me->reload) me->reload--;
    if (!me->reload && in->held & (BTN_R1 | BTN_SQUARE)) { // torpedo course is independent
        const float aim = stick(in->rx, in->ry) ? course((Vec){ in->rx, in->ry }) : me->heading;
        for (int i = 0; i < EMPIRE_TORPS; i++) {
            if (s.torp[i].ticks) continue;
            const Vec d = polar(aim);
            s.torp[i] = (EmpireTorp){ wrapped(add(me->pos, d, 12)),
                                      add(me->vel, d, TORP_SPEED), EMPIRE_TORP_TICKS, seat };
            me->reload = race->reload;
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
    Summary r = { .teams = s->teams, .target = empire_target(s->seats) };
    float threat[MAX_SEATS] = { 0 };
    for (int i = 0; i < s->seats; i++) {
        const EmpireShip *v = &s->ship[i];
        r.team_of[i] = empire_team(s, i);
        if (v->respawn) r.idle |= 1u << i;
        else if (v->last_foe >= 0) threat[empire_team(s, v->last_foe)] += v->damage / 100;
    }
    for (int t = 0; t < s->teams; t++) { // damage done counts as half a kill in progress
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
    Pad out = { 0 };
    if (foe >= 0) {
        const EmpireShip *o = &s->ship[foe];
        const Vec d = empire_delta(me->pos, o->pos);
        const float range = length(d) + 1;
        const Vec ahead = { d.x / range, d.y / range };
        const float side = hash3(s->seed, act / 9, (uint32_t)seat) & 1 ? 1.0f : -1.0f;
        const bool hurt = me->damage > 45 + 30 * (1 - skill);
        const float close = hurt ? -1.0f : clampf((range - 260) / 150, -1, 1);
        want = add(want, ahead, close);
        want = add(want, (Vec){ -ahead.y * side, ahead.x * side }, 0.7f);
        want = add(want, to_mate, length(to_mate) < 90 ? -0.008f : 0); // avoid sharing a blast

        // Lead the target, imperfectly.
        const Vec rel = { o->vel.x - me->vel.x, o->vel.y - me->vel.y };
        const float flight = range / TORP_SPEED;
        const Vec at = add(d, rel, flight * (0.3f + 0.7f * skill));
        const float noise = unit(hash3(s->seed, act, (uint32_t)seat + 20)) +
                            unit(hash3(s->seed, act, (uint32_t)seat + 40)) - 1.0f;
        const Vec aim = polar(course(at) + noise * (24 - 14 * skill));
        out.rx = aim.x;
        out.ry = aim.y;
        const float limit = TORP_SPEED * EMPIRE_TORP_TICKS * DT;
        if (length(at) < limit * 0.9f && length(at) > 60 && !o->grace &&
            unit(hash3(s->seed, act, (uint32_t)seat + 60)) < 0.35f + 0.55f * skill)
            out.held |= BTN_R1;
    }
    for (int i = 0; i < EMPIRE_TORPS; i++) { // side-step torpedoes that are closing in
        const EmpireTorp *t = &s->torp[i];
        if (!t->ticks || empire_team(s, t->owner) == empire_team(s, seat)) continue;
        const Vec d = empire_delta(t->pos, me->pos);
        const Vec v = { t->vel.x - me->vel.x, t->vel.y - me->vel.y };
        const float speed = length(v) + 1, along = (d.x * v.x + d.y * v.y) / speed;
        const float miss = (d.x * -v.y + d.y * v.x) / speed;
        if (along < 0 || along > 240 || fabsf(miss) > 60) continue;
        if (unit(hash3(s->seed, (uint32_t)i + act / 3, (uint32_t)seat + 80)) > 0.2f + 0.7f * skill) continue;
        const float sign = miss < 0 ? -1.0f : 1.0f;
        want = add(want, (Vec){ -v.y / speed * sign, v.x / speed * sign }, 2);
    }

    const float w = length(want);
    if (w > 0.01f) { // Newtonian control: burn towards the velocity error
        const Vec target = { want.x / w * race->speed * 0.9f, want.y / w * race->speed * 0.9f };
        const Vec burn = { target.x - me->vel.x, target.y - me->vel.y };
        const float size = length(burn) + 0.01f;
        out.lx = burn.x / size;
        out.ly = burn.y / size;
        if (size > race->speed * 0.25f && fabsf(angle_diff(course(burn), me->heading)) < 35)
            out.held |= BTN_CROSS;
    }
    return out;
}
