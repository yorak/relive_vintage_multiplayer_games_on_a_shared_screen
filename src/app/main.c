#include "draw.h"
#include "input.h"
#include "sound.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef enum { LOBBY, COUNTDOWN, PLAY, PAUSED, RESULT } Screen;

typedef struct {
    Screen screen;
    GameId game;
    int crew;                   // seats in play, bots included
    int device[MAX_SEATS];      // -1: a bot sits here
    float skill;                // of the bots
    GameState state;            // in the lobby: a bot demo of the selected game
    float clock;                // seconds spent on this screen
    double debt;                // simulation time owed
    uint32_t matches;
    uint32_t held[DEVICES];     // buttons last frame, for edges
    Pads latch;                 // buttons seen since the last simulation step
} App;

static const float COUNTDOWN_SECONDS = 2.5f, REMATCH_SECONDS = 8;

static int seat_of(const App *a, int device) {
    for (int i = 0; i < MAX_SEATS; i++)
        if (a->device[i] == device) return i;
    return -1;
}

static int humans(const App *a) {
    int n = 0;
    for (int i = 0; i < MAX_SEATS; i++) n += a->device[i] >= 0;
    return n;
}

static App enter(App a, Screen screen) {
    a.screen = screen;
    a.clock = 0;
    a.debt = 0;
    memset(&a.latch, 0, sizeof a.latch);
    return a;
}

static App deal(App a, Screen screen) {
    a.state = game_init(a.game, hash3((uint32_t)time(NULL), a.matches++, 0), a.crew);
    return enter(a, screen);
}

// Everyone seated must be inside the crew, and team games need an even one.
static App resize(App a, int crew) {
    int least = 2;
    for (int i = 0; i < MAX_SEATS; i++)
        if (a.device[i] >= 0 && i + 1 > least) least = i + 1;
    a.crew = clampi(crew, least, MAX_SEATS);
    if (GAMES[a.game].even_seats) a.crew += a.crew % 2;
    return a;
}

static App join(App a, int device) {
    for (int i = 0; i < MAX_SEATS; i++)
        if (a.device[i] < 0) { a.device[i] = device; return resize(a, a.crew); }
    return a;
}

static App swap_seat(App a, int seat, int step) {
    const int other = (seat + step + a.crew) % a.crew;
    const int d = a.device[seat];
    a.device[seat] = a.device[other];
    a.device[other] = d;
    return a;
}

static App lobby(App a, int device, uint32_t pressed) {
    const int seat = seat_of(&a, device), crew = a.crew;
    const GameId game = a.game;
    if (seat < 0 && pressed & BTN_CROSS) a = join(a, device);
    else if (seat >= 0 && pressed & BTN_CIRCLE) a.device[seat] = -1;
    else if (seat >= 0 && pressed & BTN_L1) a = swap_seat(a, seat, -1);
    else if (seat >= 0 && pressed & BTN_R1) a = swap_seat(a, seat, 1);
    else if (pressed & BTN_RIGHT) a.game = (GameId)((a.game + 1) % GAME_COUNT);
    else if (pressed & BTN_LEFT) a.game = (GameId)((a.game + GAME_COUNT - 1) % GAME_COUNT);
    else if (pressed & BTN_UP) a = resize(a, a.crew + 1);
    else if (pressed & BTN_DOWN) a = resize(a, a.crew - (GAMES[a.game].even_seats ? 2 : 1));
    else if (pressed & BTN_START && humans(&a)) return deal(a, COUNTDOWN);
    if (a.game != game) a = resize(a, a.crew);
    return a.game != game || a.crew != crew ? deal(a, LOBBY) : a;
}

static App on_press(App a, int device, uint32_t pressed) {
    if (a.screen == LOBBY) return lobby(a, device, pressed);
    if (seat_of(&a, device) < 0) return a;
    const bool start = pressed & BTN_START, back = pressed & BTN_SELECT;
    switch (a.screen) {
    case PLAY: return start ? enter(a, PAUSED) : a;
    case PAUSED: return back ? deal(a, LOBBY) : start ? enter(a, PLAY) : a;
    case RESULT: return back ? deal(a, LOBBY) : start ? deal(a, COUNTDOWN) : a;
    default: return a;
    }
}

static Cast cast_of(const App *a) {
    Cast c = { 0 };
    for (int i = 0; i < MAX_SEATS; i++) c.human[i] = a->screen != LOBBY && a->device[i] >= 0;
    return c;
}

// Bots get harder when people win and easier when they lose.
static float adapted_skill(const App *a) {
    const Summary s = game_summary(&a->state);
    bool with[MAX_SEATS] = { 0 };
    int mixed = 0;
    for (int i = 0; i < a->crew; i++) with[s.team_of[i]] |= a->device[i] >= 0;
    for (int t = 0; t < s.teams; t++) mixed += !with[t];
    if (!mixed || s.winner < 0) return a->skill; // no all-bot team to compare with
    float bot = 0, human = 0;
    for (int t = 0; t < s.teams; t++) {
        if (with[t]) human = fmaxf(human, s.eval[t]);
        else bot = fmaxf(bot, s.eval[t]);
    }
    return flow_next_skill(a->skill, with[s.winner], fabsf(human - bot));
}

static App simulate(App a, float dt) {
    const double step = 1.0 / GAMES[a.state.id].hz;
    const bool demo = a.screen == LOBBY;
    for (int i = 0; i < a.crew; i++) { // keep taps that are shorter than a step
        const Pad now = device_read(demo ? -1 : a.device[i]);
        const uint32_t seen = a.latch.seat[i].held;
        a.latch.seat[i] = now;
        a.latch.seat[i].held |= seen;
    }
    a.debt = fmin(a.debt + dt, 0.1);
    while (a.debt >= step) {
        a.debt -= step;
        Pads in = a.latch;
        for (int i = 0; i < a.crew; i++) {
            if (demo || !device_present(a.device[i])) in.seat[i] = game_bot(&a.state, i, demo ? 0.6f : a.skill);
            else a.latch.seat[i].held = device_read(a.device[i]).held;
        }
        a.state = game_step(&a.state, &in);
        if (!demo) sound_play(a.state.id, game_events(&a.state));
        if (!game_summary(&a.state).over) continue;
        if (demo) return deal(a, LOBBY);
        a.skill = adapted_skill(&a);
        return enter(a, RESULT);
    }
    return a;
}

static App update(App a, float dt) {
    for (int d = 0; d < DEVICES; d++) {
        const uint32_t now = device_read(d).held, pressed = now & ~a.held[d];
        a.held[d] = now;
        if (pressed) a = on_press(a, d, pressed);
    }
    a.clock += dt;
    if (a.screen == COUNTDOWN && a.clock > COUNTDOWN_SECONDS) a = enter(a, PLAY);
    if (a.screen == RESULT && a.clock > REMATCH_SECONDS) a = deal(a, COUNTDOWN);
    if (a.screen == LOBBY || a.screen == PLAY) a = simulate(a, dt);
    return a;
}

// ---- Overlays ---------------------------------------------------------------

static void shade(float alpha) { DrawRectangle(0, 0, CANVAS_W, CANVAS_H, Fade(BLACK, alpha)); }

static void draw_lobby(const App *a) {
    const GameInfo *g = &GAMES[a->game];
    const Summary s = game_summary(&a->state);
    const int mid = CANVAS_W / 2;
    shade(0.82f);
    text_centred(TextFormat("<   %s   >", g->name), mid, 110, 110, WHITE);
    text_centred(TextFormat("%s  -  %s", g->year, g->pitch), mid, 235, 32, LIGHTGRAY);
    text_centred(g->controls, mid, 290, 28, PLASMA);
    for (int i = 0; i < a->crew; i++) {
        const int w = 280, x = mid - a->crew * w / 2 + i * w, y = 420;
        const bool human = a->device[i] >= 0;
        const Color tint = SEAT_COLOR[a->game == GAME_EMPIRE ? s.team_of[i] : i]; // as in the match
        DrawRectangleLinesEx((Rectangle){ (float)x + 10, (float)y, (float)w - 20, 240 }, human ? 6 : 2, Fade(tint, human ? 1 : 0.4f));
        text_centred(human ? TextFormat("P%d", i + 1) : "BOT", x + w / 2, y + 40, 64, Fade(tint, human ? 1 : 0.5f));
        text_centred(human ? device_name(a->device[i]) : "press X to take over", x + w / 2, y + 125, 22, LIGHTGRAY);
        if (s.teams < a->crew)
            text_centred(TextFormat("team %s", a->game == GAME_EMPIRE ? EMPIRE_RACES[s.team_of[i]].name : s.team_of[i] ? "RIGHT" : "LEFT"),
                         x + w / 2, y + 175, 22, WHITE);
    }
    text_centred("X join    O leave    L1 / R1 change seat    left / right game    up / down players", mid, 740, 30, LIGHTGRAY);
    text_centred(humans(a) ? "START to play" : "Press X on a gamepad (Space or right Shift on a keyboard) to join", mid, 820, 44, WHITE);
}

static void draw_result(const App *a) {
    const Summary s = game_summary(&a->state);
    const Cast c = cast_of(a);
    char names[96] = "";
    for (int i = 0; i < a->crew; i++)
        if (s.winner >= 0 && s.team_of[i] == s.winner)
            snprintf(names + strlen(names), sizeof names - strlen(names), "%s%s", *names ? " + " : "", seat_name(&c, i));
    shade(0.6f);
    text_centred(s.winner < 0 ? "DRAW" : TextFormat("%s WIN%s", names, strchr(names, '+') ? "" : "S"), CANVAS_W / 2, 400, 110, WHITE);
    text_centred(TextFormat("rematch in %d     START now     SELECT lobby", (int)ceilf(REMATCH_SECONDS - a->clock)), CANVAS_W / 2, 560, 36, LIGHTGRAY);
}

static void draw_app(const App *a) {
    const Cast c = cast_of(a);
    draw_game(&a->state, &c);
    if (a->screen == LOBBY) draw_lobby(a);
    if (a->screen == RESULT) draw_result(a);
    if (a->screen == PAUSED) {
        shade(0.6f);
        text_centred("PAUSED", CANVAS_W / 2, 400, 110, WHITE);
        text_centred("START resume     SELECT lobby", CANVAS_W / 2, 560, 36, LIGHTGRAY);
    }
    if (a->screen == COUNTDOWN) {
        shade(0.45f);
        text_centred(TextFormat("%d", (int)ceilf(COUNTDOWN_SECONDS - a->clock)), CANVAS_W / 2, 360, 200, WHITE);
        text_centred(GAMES[a->game].controls, CANVAS_W / 2, 600, 32, WHITE);
        text_centred(TextFormat("first to %d", game_summary(&a->state).target), CANVAS_W / 2, 660, 32, LIGHTGRAY);
    }
}

static void present(const App *a, RenderTexture2D canvas) {
    BeginTextureMode(canvas);
    ClearBackground(BLACK);
    draw_app(a);
    EndTextureMode();
    const float k = fminf((float)GetScreenWidth() / CANVAS_W, (float)GetScreenHeight() / CANVAS_H);
    const Rectangle to = { ((float)GetScreenWidth() - CANVAS_W * k) / 2, ((float)GetScreenHeight() - CANVAS_H * k) / 2, CANVAS_W * k, CANVAS_H * k };
    BeginDrawing();
    ClearBackground(BLACK);
    DrawTexturePro(canvas.texture, (Rectangle){ 0, 0, CANVAS_W, -CANVAS_H }, to, (Vector2){ 0 }, 0, WHITE);
    EndDrawing();
}

// relive --shot <game 0-2> <players> <seconds> <file.png>: bots play, then a picture is saved.
static int shot(char **v, RenderTexture2D canvas) {
    App a = { .screen = PLAY, .game = (GameId)clampi(atoi(v[0]), 0, GAME_COUNT - 1), .skill = 0.6f, .device = { -1, -1, -1, -1, -1, -1 } };
    a = resize(a, atoi(v[1]));
    a.state = game_init(a.game, 7, a.crew);
    for (int t = 0; t < atoi(v[2]) * GAMES[a.game].hz && !game_summary(&a.state).over; t++) {
        Pads in = { 0 };
        for (int i = 0; i < a.crew; i++) in.seat[i] = game_bot(&a.state, i, a.skill);
        a.state = game_step(&a.state, &in);
    }
    present(&a, canvas);
    Image img = LoadImageFromTexture(canvas.texture);
    ImageFlipVertical(&img);
    const bool ok = ExportImage(img, v[3]);
    UnloadImage(img);
    return ok ? 0 : 1;
}

int main(int argc, char **argv) {
    const bool picture = argc == 6 && !strcmp(argv[1], "--shot");
    const bool windowed = argc > 1 && !strcmp(argv[1], "--window");
    SetTraceLogLevel(LOG_WARNING);
    SetConfigFlags(FLAG_VSYNC_HINT | FLAG_WINDOW_RESIZABLE);
    InitWindow(1280, 720, "Relive: vintage multiplayer on a shared screen");
    SetExitKey(KEY_ESCAPE);
    if (!picture && !windowed) ToggleBorderlessWindowed();
    if (FileExists("gamecontrollerdb.txt")) { // optional, for pads GLFW does not know
        char *db = LoadFileText("gamecontrollerdb.txt");
        SetGamepadMappings(db);
        UnloadFileText(db);
    }
    const RenderTexture2D canvas = LoadRenderTexture(CANVAS_W, CANVAS_H);
    SetTextureFilter(canvas.texture, TEXTURE_FILTER_BILINEAR);
    int status = 0;
    if (picture) status = shot(argv + 2, canvas);
    else {
        sound_open();
        App a = { .crew = 4, .skill = 0.45f, .device = { -1, -1, -1, -1, -1, -1 } };
        a = deal(a, LOBBY);
        while (!WindowShouldClose()) {
            a = update(a, GetFrameTime());
            present(&a, canvas);
        }
        sound_close();
    }
    UnloadRenderTexture(canvas);
    CloseWindow();
    return status;
}
