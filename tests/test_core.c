// Dependency-free unit tests of the pure cores.
#include "trial.h"
#include <math.h>
#include <stdio.h>
#include <string.h>

static int failures, checks;
#define CHECK(c) (checks++, (c) ? (void)0 : (failures++, (void)printf("FAIL %s:%d %s\n", __FILE__, __LINE__, #c)))

static const Pads IDLE;

// ---- Pong ----
static void pong_encoder_matches_the_board(void) {
    static const int EXPECT[8] = { -3, -2, -1, 0, 0, 1, 2, 3 }; // loads 13,12,11,10,10,9,8,7
    for (int line = 0; line < PONG_PAD_H; line++) CHECK(pong_deflect(line, line) == EXPECT[line >> 1]);
    CHECK(pong_deflect(0, -40) == -3 && pong_deflect(0, 40) == -2); // the A6 wiring quirk
    const PongRules *r = &PONG_ORIGINAL;
    CHECK(pong_speed(r, 3) == 2 && pong_speed(r, 4) == 3 && pong_speed(r, 11) == 3 && pong_speed(r, 12) == 4);
}
static void pong_miss_scores_and_loser_receives(void) {
    PongState s = pong_init(1, 2, PONG_ORIGINAL);
    s.serve_wait = 0; s.dir = -1; s.vy = 0; s.ball_y = 200; s.pad_y[0] = 16;
    while (!s.score[1]) s = pong_step(s, &IDLE);
    CHECK(s.score[0] == 0 && s.dir == -1 && s.hits == 0 && s.serve_wait == PONG_ORIGINAL.serve_ticks);
}
static void pong_paddle_cannot_reach_the_top(void) {
    PongState s = pong_init(1, 2, PONG_ORIGINAL);
    Pads up = { 0 };
    up.seat[0].ly = -1;
    for (int i = 0; i < 200; i++) s = pong_step(s, &up);
    CHECK((int)s.pad_y[0] == PONG_PAD_MIN);
}
static void pong_teams_are_mirror_symmetric(void) {
    for (uint32_t g = 0; g < 40; g++) {
        PongState a = pong_init(g, 6, pong_rules(6)), b = a;
        b.dir = -a.dir;
        while (!pong_summary(&a).over) {
            Pads p = { 0 }, q = { 0 };
            for (int i = 0; i < 6; i++) q.seat[i ^ 1] = p.seat[i] = pong_bot(&a, i, 0.6f);
            a = pong_step(a, &p);
            b = pong_step(b, &q);
            if (a.ball_x != 2 * PONG_NET_X - b.ball_x || a.ball_y != b.ball_y || a.score[0] != b.score[1]) break;
        }
        CHECK(pong_summary(&a).over && a.score[0] == b.score[1] && a.score[1] == b.score[0]);
    }
}

static void pong_seats_odd_crews(void) {
    for (int seats = 3; seats <= 5; seats += 2) {
        const PongState s = pong_init(1, seats, pong_rules(seats));
        const Summary m = pong_summary(&s);
        int left = 0;
        for (int i = 0; i < seats; i++) left += m.team_of[i] == 0;
        CHECK(s.seats == seats && left == seats / 2 + 1);
        CHECK(pong_pad_height(&s, 0) == PONG_PAD_H && pong_pad_height(&s, 1) > PONG_PAD_H);
    }
}

// ---- Maze ----
static const MazeRules RULES = { .target = 9, .shot_ticks = MAZE_SHOT_TICKS, .bounty = 2, .spawn_tries = 1 };
static MazeState corridor(void) { // column 1 runs open from row 1 to row 16
    MazeState s = maze_init(3, 2, RULES);
    s.p[0].pose = (MazePose){ 1, 1, SOUTH };
    s.p[1].pose = (MazePose){ 1, 6, NORTH };
    return s;
}
static MazeState hold(MazeState s, uint32_t a, uint32_t b, int ticks) {
    const Pads in = { .seat = { { .held = a }, { .held = b } } };
    while (ticks--) s = maze_step(s, &in);
    return s;
}
static void maze_obeys_the_listing(void) {
    int open = 0;
    for (int y = 0; y < MAZE_H; y++) {
        CHECK(maze_wall(0, y) && maze_wall(MAZE_W - 1, y));
        for (int x = 0; x < MAZE_W; x++) {
            open += !maze_wall(x, y);
            CHECK(maze_wall(x, y) || maze_wall(x + 1, y) || maze_wall(x, y + 1) || maze_wall(x + 1, y + 1));
        }
    }
    CHECK(open > 150);
}
static void maze_shot_takes_two_seconds(void) {
    MazeState s = hold(corridor(), BTN_CROSS, 0, 1);
    CHECK(s.p[0].shot[1].ticks == MAZE_SHOT_TICKS);
    s = hold(s, 0, 0, MAZE_SHOT_TICKS - 1);
    CHECK(s.p[0].score == 0);
    s = hold(s, 0, 0, 1);
    CHECK(s.p[0].score == 1 && s.p[1].deaths == 1 && s.p[1].dying == MAZE_DEATH_TICKS && s.p[1].killer == 0);
    s = hold(s, 0, 0, MAZE_DEATH_TICKS);
    CHECK(!s.p[1].dying && !maze_wall(s.p[1].pose.x, s.p[1].pose.y));
}
static void maze_shot_can_be_dodged(void) {
    MazeState s = hold(corridor(), BTN_CROSS, 0, 1);
    s.p[1].pose = (MazePose){ 14, 30, NORTH };
    s = hold(s, 0, 0, MAZE_SHOT_TICKS + 1);
    CHECK(s.p[0].score == 0 && s.p[1].deaths == 0);
}
static void maze_peeking_is_not_seen_by_others(void) {
    MazeState s = corridor();
    const MazePose before = s.p[0].pose;
    s = hold(s, BTN_L1, 0, 5);
    const MazePose view = maze_view(&s.p[0]);
    CHECK(s.p[0].peek == -1 && s.p[0].pose.y == before.y && view.y == before.y + 1 && view.dir == EAST);
    s = hold(s, 0, 0, 1);
    CHECK(s.p[0].peek == 0 && maze_view(&s.p[0]).dir == SOUTH);
}
static void maze_forward_repeats(void) {
    const MazeState s = hold(corridor(), BTN_UP, 0, 1 + MAZE_REPEAT_FIRST + MAZE_REPEAT_NEXT);
    CHECK(s.p[0].pose.y == 1 + 3);
}

static void bounty_needs_a_clear_lead(void) {
    CHECK(clear_leader((int[]){ 3, 1 }, 2, 2) == 0 && clear_leader((int[]){ 2, 1 }, 2, 2) == -1);
    CHECK(clear_leader((int[]){ 1, 4, 4 }, 3, 1) == -1 && clear_leader((int[]){ 1, 2, 5 }, 3, 3) == 2);
    MazeState s = corridor();
    s.p[1].score = 2;
    s = hold(s, BTN_CROSS, 0, 1);
    s = hold(s, 0, 0, MAZE_SHOT_TICKS);
    CHECK(s.p[0].score == 2 && s.p[0].kills == 1);
}

// ---- Empire ----
static EmpireState duel(void) {
    EmpireState s = empire_init(5, 2, empire_rules(2));
    s.ship[0].pos = (Vec){ 300, 200 }; s.ship[1].pos = (Vec){ 420, 200 };
    for (int i = 0; i < 2; i++) s.ship[i].grace = 0;
    s.ship[0].heading = s.ship[0].course = 0;
    return s;
}
static void empire_keeps_momentum_and_caps_speed(void) {
    EmpireState s = duel();
    const Pads burn = { .seat = { { .held = BTN_CROSS } } };
    for (int i = 0; i < 180; i++) s = empire_step(s, &burn);
    CHECK(fabsf(s.ship[0].vel.x - EMPIRE_RACES[0].speed) < 0.1f);
    s = empire_step(s, &IDLE);
    CHECK(fabsf(s.ship[0].vel.x - EMPIRE_RACES[0].speed) < 0.1f); // no drag
}
static void empire_course_turns_the_ship_not_its_momentum(void) {
    EmpireState s = duel();
    s.ship[0].vel = (Vec){ 50, 0 };
    const Pads north = { .seat = { { .ly = -1 } } };
    s = empire_step(s, &north);
    CHECK(s.ship[0].heading > 0 && s.ship[0].heading < 10);  // turns at a limited rate
    for (int i = 0; i < 60; i++) s = empire_step(s, &IDLE);  // and finishes the turn by itself
    CHECK(fabsf(s.ship[0].heading - 90) < 0.01f && fabsf(s.ship[0].vel.x - 50) < 0.01f && fabsf(s.ship[0].vel.y) < 0.01f);
    const Pads bow = { .seat = { { .held = BTN_CIRCLE } } };
    s = empire_step(s, &bow);
    CHECK(s.ship[0].vel.y > 0); // the bow thruster pushes backwards
}
static void empire_torpedo_hits_and_splashes(void) {
    EmpireState s = duel();
    const Pads fire = { .seat = { { .held = BTN_R1 } } };
    s = empire_step(s, &fire);
    for (int i = 0; i < s.rules.torp_ticks; i++) s = empire_step(s, &IDLE);
    CHECK(s.ship[1].damage > 20 && s.ship[1].last_foe == 0 && s.ship[0].damage == 0);
    s = duel();
    s.ship[1].damage = 90;
    s = empire_step(s, &fire);
    for (int i = 0; i < s.rules.torp_ticks; i++) s = empire_step(s, &IDLE);
    CHECK(s.score[0] == 1 && s.ship[1].deaths == 1 && s.ship[1].respawn > 0);
}
static void empire_own_goals_score_nothing(void) {
    EmpireState s = duel();
    s.ship[0].damage = 99;
    s.torp[0] = (EmpireTorp){ s.ship[0].pos, { 0, 0 }, 1, 0 };
    s = empire_step(s, &IDLE);
    CHECK(s.ship[0].respawn && s.score[0] == 0 && s.score[1] == 0);
}
static void empire_map_wraps(void) {
    const Vec d = empire_delta((Vec){ 5, 5 }, (Vec){ EMPIRE_W - 5, EMPIRE_H - 5 });
    CHECK(fabsf(d.x + 10) < 0.01f && fabsf(d.y + 10) < 0.01f);
}

// ---- Every game ----
static void games_are_pure_finite_and_playable(void) {
    const float skill[MAX_SEATS] = { .3f, .9f, .5f, .7f, .1f, .6f };
    for (int id = 0; id < GAME_COUNT; id++)
        for (int seats = 2; seats <= MAX_SEATS; seats++) {
            const GameState a = game_init((GameId)id, 9, seats, NULL);
            CHECK(game_seats(&a) == seats);
            GameState copy;
            memcpy(&copy, &a, sizeof a);
            Pads in = { 0 };
            for (int i = 0; i < seats; i++) in.seat[i] = game_bot(&a, i, 0.5f);
            const GameState n1 = game_step(&a, &in), n2 = game_step(&a, &in);
            CHECK(!memcmp(&copy, &a, sizeof a));
            CHECK(game_tick(&n1) == 1 && game_tick(&n2) == 1);
            const MatchTrace m1 = play_match((GameId)id, 77, seats, NULL, skill), m2 = play_match((GameId)id, 77, seats, NULL, skill);
            CHECK(m1.seconds == m2.seconds && m1.winner == m2.winner && m1.seconds > 5);
        }
}
static void random_input_never_breaks_a_game(void) {
    for (int id = 0; id < GAME_COUNT; id++) {
        uint32_t rng = 42;
        GameState s = game_init((GameId)id, 4, MAX_SEATS, NULL);
        for (int t = 0; t < 20000 && !game_summary(&s).over; t++) {
            Pads in = { 0 };
            for (int i = 0; i < MAX_SEATS; i++)
                in.seat[i] = (Pad){ unit(rng_next(&rng)) * 2 - 1, unit(rng_next(&rng)) * 2 - 1,
                                    unit(rng_next(&rng)) * 2 - 1, unit(rng_next(&rng)) * 2 - 1, rng_next(&rng) & 0xfff };
            s = game_step(&s, &in);
            if (id == GAME_MAZE)
                for (int i = 0; i < MAX_SEATS; i++) {
                    const MazePose v = maze_view(&s.as.maze.p[i]);
                    if (maze_wall(v.x, v.y)) { CHECK(!"player inside a wall"); return; }
                }
            if (id == GAME_EMPIRE)
                for (int i = 0; i < MAX_SEATS; i++) {
                    const Vec p = s.as.empire.ship[i].pos;
                    if (!(p.x >= 0 && p.x <= EMPIRE_W && p.y >= 0 && p.y <= EMPIRE_H)) { CHECK(!"ship off the map"); return; }
                }
        }
    }
    CHECK(true);
}

// ---- Metrics ----
static void metrics_follow_the_paper(void) {
    MatchTrace m[2] = { { .decided = true, .winner = 0, .teams = 2, .seconds = 60 },
                        { .decided = false, .winner = -1, .teams = 2, .seconds = 240 } };
    for (int i = 0; i <= LEAD_SAMPLES; i++) m[0].lead[i] = i < 50 ? -0.25f : 0.5f;
    const Quality q = quality_of(m, 2, 120);
    CHECK(fabsf(q.completion - 0.5f) < 1e-5f);        // eq. 2: one win in two games
    CHECK(fabsf(q.duration - 0.25f) < 1e-5f);         // eq. 3: 1 - (0.5 + 1) / 2
    CHECK(fabsf(q.drama - 0.5f) < 1e-5f);             // eq. 4: sqrt(0.25)
    CHECK(fabsf(q.uncertainty - 0.37f) < 1e-3f);      // eq. 5: 0.495 - 0.125
}
static void bot_skill_pays(void) {
    for (int id = 0; id < GAME_COUNT; id++) {
        int wins = 0;
        const float skill[MAX_SEATS] = { .8f, .4f };
        for (uint32_t g = 0; g < 40; g++) wins += play_match((GameId)id, hash_u32(g), 2, NULL, skill).winner == 0;
        CHECK(wins > 24);
    }
}
static void tuning_history_ends_at_the_shipped_rules(void) {
    for (int id = 0; id < GAME_COUNT; id++)
        for (int seats = 2; seats <= MAX_SEATS; seats++) {
            int last = 0;
            for (int i = 0; i < STEP_COUNT; i++)
                if (STEPS[i].id == (GameId)id && STEPS[i].kept) last = i;
            const GameRules replayed = rules_after((GameId)id, seats, last), shipped = game_rules((GameId)id, seats);
            CHECK(!memcmp(&replayed, &shipped, sizeof shipped));
        }
}
static void flow_adapts(void) {
    CHECK(flow_next_skill(0.5f, true, 1) > 0.5f && flow_next_skill(0.5f, false, 1) < 0.5f);
    CHECK(flow_next_skill(0.95f, true, 1) <= 0.95f);
}

int main(void) {
    pong_encoder_matches_the_board();
    pong_miss_scores_and_loser_receives();
    pong_paddle_cannot_reach_the_top();
    pong_teams_are_mirror_symmetric();
    pong_seats_odd_crews();
    maze_obeys_the_listing();
    maze_shot_takes_two_seconds();
    maze_shot_can_be_dodged();
    maze_peeking_is_not_seen_by_others();
    maze_forward_repeats();
    bounty_needs_a_clear_lead();
    empire_keeps_momentum_and_caps_speed();
    empire_course_turns_the_ship_not_its_momentum();
    empire_torpedo_hits_and_splashes();
    empire_own_goals_score_nothing();
    empire_map_wraps();
    games_are_pure_finite_and_playable();
    random_input_never_breaks_a_game();
    metrics_follow_the_paper();
    bot_skill_pays();
    tuning_history_ends_at_the_shipped_rules();
    flow_adapts();
    printf("%d checks, %d failures\n", checks, failures);
    return failures != 0;
}
