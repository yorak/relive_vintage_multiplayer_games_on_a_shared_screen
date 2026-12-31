#include "maze.h"

// The default maze, verbatim octal from the listing. Bit 15 is column 0 (west).
static const uint16_t MAZE_ROWS[MAZE_H] = {
    0177777, 0106401, 0124675, 0121205, 0132055, 0122741, 0106415, 0124161,
    0121405, 0135775, 0101005, 0135365, 0121205, 0127261, 0120205, 0106765,
    0124405, 0166575, 0122005, 0107735, 0120001, 0135575, 0105005, 0125365,
    0125225, 0121265, 0105005, 0135375, 0100201, 0135675, 0110041, 0177777,
};
static const int DX[4] = { 0, 1, 0, -1 }, DY[4] = { -1, 0, 1, 0 };

// Tuned by self-play so that every crew size plays for about two minutes.
MazeRules maze_rules(int seats) {
    static const MazeRules RULES[MAX_SEATS + 1] = { // target, shot, bounty, spawn
        [2] = { 9, 80, 2, 1 }, [3] = { 11, 80, 2, 1 }, [4] = { 11, 100, 0, 1 }, [5] = { 12, 110, 0, 1 }, [6] = { 12, 110, 0, 1 },
    };
    return RULES[clampi(seats, 2, MAX_SEATS)];
}

bool maze_wall(int x, int y) {
    return x < 0 || y < 0 || x >= MAZE_W || y >= MAZE_H || (MAZE_ROWS[y] >> (15 - x) & 1);
}

MazePose maze_ahead(MazePose p, int n) {
    return (MazePose){ p.x + n * DX[p.dir], p.y + n * DY[p.dir], p.dir };
}

static MazePose turned(MazePose p, int quarters) { p.dir = (p.dir + quarters) & 3; return p; }

MazePose maze_view(const MazePlayer *p) {
    return p->peek ? turned(maze_ahead(p->pose, 1), p->peek) : p->pose;
}

int maze_distance(MazePose from, MazePose to) {
    for (int d = 1; d < MAZE_H; d++) {
        const MazePose q = maze_ahead(from, d);
        if (maze_wall(q.x, q.y)) return 0;
        if (q.x == to.x && q.y == to.y) return d;
    }
    return 0;
}

static MazePose random_pose(uint32_t *rng) {
    for (;;) {
        const MazePose p = { (int)(rng_next(rng) & 15), (int)(rng_next(rng) & 31), 0 };
        if (!maze_wall(p.x, p.y)) return turned(p, (int)(rng_next(rng) & 3));
    }
}

// Of a few random places, the first that nobody can see, or else the last one.
static MazePose spawn_pose(const MazeState *s, int seat, uint32_t *rng) {
    MazePose p = random_pose(rng);
    for (int c = 1; c < s->rules.spawn_tries; c++) {
        bool seen = false;
        for (int i = 0; i < s->seats; i++) {
            if (i == seat || s->p[i].dying) continue;
            for (int d = 0; d < 4; d++) seen |= maze_distance((MazePose){ p.x, p.y, d }, s->p[i].pose) > 0;
        }
        if (!seen) break;
        p = random_pose(rng);
    }
    return p;
}

static int marked_player(const MazeState *s) {
    int score[MAX_SEATS] = { 0 };
    for (int i = 0; i < s->seats; i++) score[i] = s->p[i].score;
    return s->rules.bounty ? clear_leader(score, s->seats, s->rules.bounty) : -1;
}

MazeState maze_init(uint32_t seed, int seats, MazeRules rules) {
    MazeState s = { .seed = seed, .rules = rules, .rng = hash_u32(seed), .seats = clampi(seats, 2, MAX_SEATS) };
    for (int i = 0; i < s.seats; i++) {
        s.p[i].killer = -1;
        s.p[i].pose = random_pose(&s.rng);
    }
    return s;
}

static uint32_t keys(const Pad *p) {
    const float ax = p->lx < 0 ? -p->lx : p->lx, ay = p->ly < 0 ? -p->ly : p->ly;
    uint32_t k = p->held;
    if (ax > 0.6f && ax > ay) k |= p->lx < 0 ? BTN_LEFT : BTN_RIGHT;
    if (ay > 0.6f && ay > ax) k |= p->ly < 0 ? BTN_UP : BTN_DOWN;
    return k;
}

static MazePlayer moved(MazePlayer p, int n) {
    const MazePose q = maze_ahead(p.pose, n);
    if (!maze_wall(q.x, q.y)) p.pose = q;
    return p;
}

// The original reads one key at a time; peeking holds everything else.
static MazePlayer steer(MazePlayer p, uint32_t k) {
    const uint32_t pressed = k & ~p.held;
    const uint32_t move = k & (BTN_UP | BTN_DOWN);
    p.held = k;
    p.top_view = k & BTN_TRIANGLE;
    if (p.peek) {
        if (!(k & (p.peek < 0 ? BTN_L1 : BTN_R1))) p.peek = 0;
        return p;
    }
    if (pressed & (BTN_L1 | BTN_R1)) {
        const MazePose q = maze_ahead(p.pose, 1);
        if (!maze_wall(q.x, q.y)) p.peek = pressed & BTN_L1 ? -1 : 1;
        return p;
    }
    if (pressed & BTN_LEFT) p.pose = turned(p.pose, -1);
    else if (pressed & BTN_RIGHT) p.pose = turned(p.pose, 1);
    else if (pressed & BTN_CIRCLE) p.pose = turned(p.pose, 2);
    else if (pressed & (BTN_UP | BTN_DOWN)) {
        p.repeat = MAZE_REPEAT_FIRST;
        p = moved(p, pressed & BTN_UP ? 1 : -1);
    } else if (move && --p.repeat <= 0) {
        p.repeat = MAZE_REPEAT_NEXT;
        p = moved(p, move & BTN_UP ? 1 : -1);
    }
    return p;
}

MazeState maze_step(MazeState s, const Pads *in) {
    s.events = 0;
    if (maze_summary(&s).over) return s;
    s.tick++;

    uint32_t fired = 0;
    for (int i = 0; i < s.seats; i++) {
        MazePlayer *p = &s.p[i];
        const uint32_t k = keys(&in->seat[i]);
        if (p->dying) {
            p->held = k;
            if (--p->dying == 0) p->pose = spawn_pose(&s, i, &s.rng);
            continue;
        }
        if (k & ~p->held & BTN_CROSS && !p->peek) fired |= 1u << i;
        *p = steer(*p, k);
    }

    // A shot targets everyone in view and is judged two seconds later from the
    // place and direction it was fired from.
    const int marked = marked_player(&s);
    for (int i = 0; i < s.seats; i++) {
        MazePlayer *p = &s.p[i];
        for (int v = 0; v < s.seats; v++) {
            MazeShot *shot = &p->shot[v];
            if (v == i || s.p[v].dying) { shot->ticks = 0; continue; }
            if (shot->ticks && --shot->ticks == 0 && maze_distance(shot->from, s.p[v].pose)) {
                p->score += v == marked ? 2 : 1;
                p->kills++;
                s.p[v].deaths++;
                s.p[v].killer = i;
                s.p[v].dying = MAZE_DEATH_TICKS;
                s.p[v].peek = 0;
                s.events |= EV_KILL;
            } else if (!shot->ticks && fired >> i & 1 && maze_distance(p->pose, s.p[v].pose)) {
                *shot = (MazeShot){ s.rules.shot_ticks, p->pose };
                s.events |= EV_FIRE;
            }
        }
    }
    return s;
}

Summary maze_summary(const MazeState *s) {
    Summary r = { .teams = s->seats, .target = s->rules.target };
    for (int i = 0; i < s->seats; i++) {
        r.team_of[i] = i;
        r.score[i] = s->p[i].score;
        r.eval[i] = clampf((float)s->p[i].score / (float)r.target, 0, 1);
        if (s->p[i].dying) r.idle |= 1u << i;
    }
    return summary_finish(r, s->tick, MAZE_CAP);
}

// ---- Bot -------------------------------------------------------------------

static bool threatened(const MazeState *s, int seat, MazePose at) {
    for (int i = 0; i < s->seats; i++)
        if (s->p[i].shot[seat].ticks && maze_distance(s->p[i].shot[seat].from, at)) return true;
    return false;
}

// Breadth-first search; returns the direction of the first step towards the
// nearest square accepted by the goal, or -1.
typedef struct { const MazeState *s; int seat; bool dodge; MazePose target; } Goal;

static bool reached(const Goal *g, MazePose at) {
    return g->dodge ? !threatened(g->s, g->seat, at) : at.x == g->target.x && at.y == g->target.y;
}

static int route(const Goal *g, MazePose from, int *length) {
    int16_t queue[MAZE_W * MAZE_H], dist[MAZE_W * MAZE_H] = { 0 };
    int8_t first[MAZE_W * MAZE_H];
    int head = 0, tail = 0;
    queue[tail++] = (int16_t)(from.y * MAZE_W + from.x);
    dist[queue[0]] = 1;
    first[queue[0]] = -1;
    while (head < tail) {
        const int c = queue[head++];
        const MazePose at = { c % MAZE_W, c / MAZE_W, 0 };
        if (c != queue[0] && reached(g, at)) { *length = dist[c] - 1; return first[c]; }
        for (int d = 0; d < 4; d++) {
            const MazePose q = maze_ahead((MazePose){ at.x, at.y, d }, 1);
            const int n = q.y * MAZE_W + q.x;
            if (maze_wall(q.x, q.y) || dist[n]) continue;
            dist[n] = (int16_t)(dist[c] + 1);
            first[n] = (int8_t)(first[c] < 0 ? d : first[c]);
            queue[tail++] = (int16_t)n;
        }
    }
    *length = 0;
    return -1;
}

static uint32_t towards(MazePose p, int dir, bool may_reverse) {
    switch ((dir - p.dir) & 3) {
    case 0: return BTN_UP;
    case 1: return BTN_RIGHT;
    case 3: return BTN_LEFT;
    default: return may_reverse ? BTN_DOWN : BTN_CIRCLE;
    }
}

Pad maze_bot(const MazeState *s, int seat, float skill) {
    const MazePlayer *me = &s->p[seat];
    const uint32_t cadence = (uint32_t)(13 - 7 * skill); // ticks between key taps
    const uint32_t beat = s->tick + (uint32_t)seat * 3;
    if (me->dying || beat % cadence) return (Pad){ 0 };
    const uint32_t act = beat / cadence;

    int length = 0;
    // Escape a pending shot, if it is noticed.
    if (threatened(s, seat, me->pose)) {
        const bool noticed = unit(hash3(s->seed, act / 6, (uint32_t)seat)) < 0.15f + 0.6f * skill;
        const Goal safety = { .s = s, .seat = seat, .dodge = true };
        const int dir = noticed ? route(&safety, me->pose, &length) : -1;
        if (dir >= 0) return (Pad){ .held = towards(me->pose, dir, true) };
    }
    // Shoot whoever is in view and not already shot at.
    for (int v = 0; v < s->seats; v++)
        if (v != seat && !s->p[v].dying && !me->shot[v].ticks && maze_distance(me->pose, s->p[v].pose) &&
            unit(hash3(s->seed, act, (uint32_t)seat + 50)) < 0.25f + 0.6f * skill)
            return (Pad){ .held = BTN_CROSS };
    // Hunt the closest opponent, with lapses of attention.
    int best = -1, best_length = 1 << 20;
    for (int v = 0; v < s->seats; v++) {
        if (v == seat || s->p[v].dying || me->shot[v].ticks) continue;
        const Goal hunt = { .s = s, .seat = seat, .target = s->p[v].pose };
        const int dir = route(&hunt, me->pose, &length);
        if (dir >= 0 && length < best_length) { best = dir; best_length = length; }
    }
    if (best < 0 || unit(hash3(s->seed, act / 3, (uint32_t)seat + 90)) > 0.55f + 0.45f * skill)
        best = (int)(hash3(s->seed, act / 4, (uint32_t)seat + 130) & 3);
    return (Pad){ .held = towards(me->pose, best, false) };
}
