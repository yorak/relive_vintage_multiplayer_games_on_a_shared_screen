#include "pong.h"
#include <math.h>

static const float PAD_SPEED = 4.0f; // lines per field at full stick

int pong_pad_x(int seat) {
    const int rank = seat / 2;
    return seat % 2 ? PONG_PAD2_X - rank * PONG_COLUMN : PONG_PAD1_X + rank * PONG_COLUMN;
}

int pong_speed(int hits) { return hits < 4 ? 2 : hits < 12 ? 3 : 4; }

static int pad_counter(int line) { return clampi(line, 0, 15); } // 7493 stops when full

// The vertical velocity encoder. Bits C and D come from the paddle that was hit.
// Bit B comes from the *opposite* paddle: IC A6 was mislabelled on the schematic
// and the production board was wired that way.
int pong_deflect(int line_in_pad, int line_in_other_pad) {
    const int own = pad_counter(line_in_pad), other = pad_counter(line_in_other_pad);
    const int d = own >> 3 & 1, c = own >> 2 & 1, b = other >> 1 & 1;
    const int load = (7 - (d << 2 | c << 1 | b)) + 6 + d; // 7483 adder: 7..13
    return 10 - load;                                     // 10 holds the ball level
}

PongState pong_init(uint32_t seed, int seats) {
    PongState s = { .seed = seed, .seats = clampi(seats, 2, MAX_SEATS),
                    .ball_x = PONG_NET_X, .serve_wait = PONG_SERVE_TICKS, .last_hitter = -1 };
    s.ball_y = (int)(hash3(seed, 1, 0) % (PONG_LINES - PONG_BALL));
    s.dir = hash3(seed, 2, 0) & 1 ? 1 : -1;
    s.vy = hash3(seed, 3, 0) & 1 ? 1 : -1;
    for (int i = 0; i < s.seats; i++) s.pad_y[i] = (float)(PONG_LINES - PONG_PAD_H) / 2;
    return s;
}

static float pad_axis(const Pad *p) {
    const float dpad = (p->held & BTN_DOWN ? 1.0f : 0) - (p->held & BTN_UP ? 1.0f : 0);
    return dpad != 0 ? dpad : fabsf(p->ly) < 0.15f ? 0 : clampf(p->ly, -1, 1);
}

static bool overlaps(const PongState *s, int seat) {
    const int px = pong_pad_x(seat), py = (int)s->pad_y[seat];
    return s->ball_x < px + PONG_PAD_W && px < s->ball_x + PONG_BALL &&
           s->ball_y < py + PONG_PAD_H && py < s->ball_y + PONG_BALL;
}

static PongState hit(PongState s, int seat) {
    // The latch is re-clocked on every coincident line, so the last one counts.
    const int py = (int)s.pad_y[seat];
    const int across = (seat ^ 1) < s.seats ? seat ^ 1 : s.seats - 2; // nobody may stand opposite
    const int ball_end = s.ball_y + PONG_BALL - 1, pad_end = py + PONG_PAD_H - 1;
    const int line = ball_end < pad_end ? ball_end : pad_end;
    s.vy = pong_deflect(line - py, line - (int)s.pad_y[across]);
    s.dir = seat % 2 ? -1 : 1;
    s.hits++;
    s.last_hitter = seat;
    s.events |= EV_HIT;
    return s;
}

// After the last point the board returns to its attract mode: no paddles and no sound, and
// the ball bounces off all four sides with the three deflection latches cleared.
static PongState attract(PongState s) {
    s.serve_wait = 0;
    s.vy = s.vy < 0 ? -3 : 3;
    s.ball_y += s.vy;
    if (s.ball_y < 0 || s.ball_y > PONG_LINES - PONG_BALL) s.vy = -s.vy;
    s.ball_x += s.dir * pong_speed(0);
    if (s.ball_x < PONG_LEFT) s.dir = 1;
    if (s.ball_x + PONG_BALL > PONG_RIGHT) s.dir = -1;
    return s;
}

PongState pong_step(PongState s, const Pads *in) {
    s.events = 0;
    s.tick++;
    if (pong_summary(&s).over) return attract(s);
    for (int i = 0; i < s.seats; i++)
        s.pad_y[i] = clampf(s.pad_y[i] + PAD_SPEED * pad_axis(&in->seat[i]), PONG_PAD_MIN,
                            (float)(PONG_LINES - PONG_PAD_H));

    // The vertical counter never stops, not even while the ball is hidden.
    s.ball_y += s.vy;
    if (s.ball_y < 0 || s.ball_y > PONG_LINES - PONG_BALL) {
        s.vy = -s.vy;
        if (!s.serve_wait) s.events |= EV_WALL;
    }
    if (s.serve_wait) {
        if (--s.serve_wait == 0) s.ball_x = PONG_NET_X;
        return s;
    }

    s.ball_x += s.dir * pong_speed(s.hits);
    uint32_t touching = 0;
    for (int i = 0; i < s.seats; i++) {
        if (!overlaps(&s, i)) continue;
        touching |= 1u << i;
        if (!(s.touching >> i & 1)) s = hit(s, i);
    }
    s.touching = touching;

    const bool out_left = s.ball_x < PONG_LEFT, out_right = s.ball_x + PONG_BALL > PONG_RIGHT;
    if (out_left || out_right) { // direction is kept, so the loser receives
        s.score[out_left ? 1 : 0]++;
        s.hits = 0;
        s.touching = 0;
        s.serve_wait = PONG_SERVE_TICKS;
        s.events |= EV_SCORE;
    }
    return s;
}

Summary pong_summary(const PongState *s) {
    Summary r = { .teams = 2 };
    for (int i = 0; i < s->seats; i++) r.team_of[i] = i % 2;
    for (int t = 0; t < 2; t++) r.score[t] = s->score[t];
    r.winner = s->score[0] >= PONG_TARGET ? 0 : s->score[1] >= PONG_TARGET ? 1 : -1;
    r.over = r.winner >= 0;
    return r;
}

// Where will the ball be when it reaches column x?
static float predict(const PongState *s, int x) {
    int y = s->ball_y, vy = s->vy;
    const int n = (x - s->ball_x) * s->dir / pong_speed(s->hits);
    for (int i = 0; i < n; i++) {
        y += vy;
        if (y < 0 || y > PONG_LINES - PONG_BALL) vy = -vy;
    }
    return (float)y;
}

Pad pong_bot(const PongState *s, int seat, float skill) {
    const int team = seat % 2, rank = seat / 2, size = (s->seats + 1 - team) / 2, x = pong_pad_x(seat);
    const bool incoming = !s->serve_wait && s->dir == (team ? 1 : -1) && (x - s->ball_x) * s->dir > 0;
    const uint32_t rally = (uint32_t)(s->hits + 64 * (s->score[0] + s->score[1]));
    const float lane = (float)PONG_LINES / size;
    const float home = lane * (rank + 0.5f);
    float target = home;
    if (incoming && (x - s->ball_x) * s->dir < 90 + 200 * skill) { // reaction distance
        const float at = predict(s, x) + PONG_BALL / 2.0f;
        const float noise = unit(hash3(s->seed + rally, (uint32_t)seat, 7)) +
                            unit(hash3(s->seed + rally, (uint32_t)seat, 8)) - 1.0f;
        const float slice = (unit(hash3(s->seed + rally, (uint32_t)seat, 9)) - 0.5f) * 12 * skill;
        const float reach = size == 1 ? PONG_LINES : lane * 0.75f; // teammates share the court
        if (fabsf(at - home) < reach) target = at + slice + noise * (34 - 24 * skill);
    }
    const float error = target - (s->pad_y[seat] + (float)PONG_PAD_H / 2);
    return (Pad){ .ly = fabsf(error) < 1.5f ? 0 : clampf(error / 8, -1, 1) * (0.55f + 0.45f * skill) };
}
