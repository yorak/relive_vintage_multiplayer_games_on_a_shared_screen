#include "draw.h"
#include "input.h"
#include "sound.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef enum { LOBBY, COUNTDOWN, PLAY, PAUSED, RESULT } Screen;

// One person plays against one bot. Two or more play each other, without bots.
typedef struct {
    Screen screen;
    GameId game;
    int people;
    int device[MAX_SEATS];      // seats 0..crew-1 are in play; -1: the lone player's bot
    bool colour;
    float skill;                // of the bot
    GameState state;            // in the lobby: a bot demo of the selected game
    float clock;                // seconds spent on this screen
    double debt;                // simulation time owed
    uint32_t matches;
    uint32_t held[DEVICES];     // buttons last frame, for edges
    Pads latch;                 // buttons seen since the last simulation step
} App;

static const float COUNTDOWN_SECONDS = 2.5f, REMATCH_SECONDS = 8;

static int crew_of(const App *a) { return a->people < 2 ? 2 : a->people; }

static int seat_of(const App *a, int device) {
    for (int i = 0; i < MAX_SEATS; i++)
        if (a->device[i] == device) return i;
    return -1;
}

static int missing_seat(const App *a) { // someone whose gamepad went away
    for (int i = 0; i < crew_of(a); i++)
        if (a->device[i] >= 0 && !device_present(a->device[i])) return i;
    return -1;
}

static App enter(App a, Screen screen) {
    a.screen = screen;
    a.clock = 0;
    a.debt = 0;
    memset(&a.latch, 0, sizeof a.latch);
    return a;
}

static App deal(App a, Screen screen) {
    a.state = game_init(a.game, hash3((uint32_t)time(NULL), a.matches++, 0), crew_of(&a), NULL);
    return enter(a, screen);
}

// Keeps people on the first seats, in order.
static App seated(App a, int skip, int added) {
    int n = 0, device[MAX_SEATS];
    for (int i = 0; i < MAX_SEATS; i++)
        if (a.device[i] >= 0 && a.device[i] != skip) device[n++] = a.device[i];
    if (added >= 0 && n < MAX_SEATS) device[n++] = added;
    for (int i = 0; i < MAX_SEATS; i++) a.device[i] = i < n ? device[i] : -1;
    a.people = n;
    return a;
}

static App swap_seat(App a, int seat, int step) {
    const int crew = crew_of(&a), other = (seat + step + crew) % crew, d = a.device[seat];
    a.device[seat] = a.device[other];
    a.device[other] = d;
    return a;
}

static App lobby(App a, int device, uint32_t pressed) {
    const int seat = seat_of(&a, device), people = a.people;
    const GameId game = a.game;
    if (seat < 0 && pressed & BTN_CROSS) a = seated(a, -1, device);
    else if (seat >= 0 && pressed & BTN_CIRCLE) a = seated(a, device, -1);
    else if (seat >= 0 && pressed & BTN_L1) a = swap_seat(a, seat, -1);
    else if (seat >= 0 && pressed & BTN_R1) a = swap_seat(a, seat, 1);
    else if (pressed & BTN_RIGHT) a.game = (GameId)((a.game + 1) % GAME_COUNT);
    else if (pressed & BTN_LEFT) a.game = (GameId)((a.game + GAME_COUNT - 1) % GAME_COUNT);
    else if (pressed & BTN_TRIANGLE) a.colour = !a.colour;
    else if (pressed & BTN_START && a.people) return deal(a, COUNTDOWN);
    return a.game != game || a.people != people ? deal(a, LOBBY) : a;
}

static App on_press(App a, int device, uint32_t pressed) {
    if (a.screen == LOBBY) return lobby(a, device, pressed);
    if (seat_of(&a, device) < 0) return a;
    const bool start = pressed & BTN_START, back = pressed & BTN_SELECT;
    switch (a.screen) {
    case PLAY: return start ? enter(a, PAUSED) : a;
    case PAUSED: return back ? deal(a, LOBBY) : start && missing_seat(&a) < 0 ? enter(a, PLAY) : a;
    case RESULT: return back ? deal(a, LOBBY) : start ? deal(a, COUNTDOWN) : a;
    default: return a;
    }
}

static Cast cast_of(const App *a) {
    Cast c = { .colour = a->colour };
    for (int i = 0; i < MAX_SEATS; i++) c.human[i] = a->people == 0 || a->device[i] >= 0;
    return c;
}

// The bot gets harder when the lone player wins and easier when they lose.
static float adapted_skill(const App *a) {
    const Summary s = game_summary(&a->state);
    if (a->people != 1 || s.winner < 0) return a->skill;
    return flow_next_skill(a->skill, a->device[s.winner] >= 0, fabsf(s.eval[0] - s.eval[1]));
}

static App simulate(App a, float dt) {
    const double step = 1.0 / GAMES[a.state.id].hz;
    const bool demo = a.screen == LOBBY;
    const int crew = game_seats(&a.state);
    for (int i = 0; i < crew; i++) { // keep taps that are shorter than a step
        const Pad now = device_read(demo ? -1 : a.device[i]);
        const uint32_t seen = a.latch.seat[i].held;
        a.latch.seat[i] = now;
        a.latch.seat[i].held |= seen;
    }
    a.debt = fmin(a.debt + dt, 0.1);
    while (a.debt >= step) {
        a.debt -= step;
        Pads in = a.latch;
        for (int i = 0; i < crew; i++) {
            if (demo || a.device[i] < 0) in.seat[i] = game_bot(&a.state, i, demo ? 0.6f : a.skill);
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
    if (a.screen == PLAY && missing_seat(&a) >= 0) a = enter(a, PAUSED); // nobody plays for them
    if (a.screen == COUNTDOWN && a.clock > COUNTDOWN_SECONDS) a = enter(a, PLAY);
    if (a.screen == RESULT && a.clock > REMATCH_SECONDS) a = deal(a, COUNTDOWN);
    if (a.screen == LOBBY || a.screen == PLAY) a = simulate(a, dt);
    return a;
}

// ---- Menus: PLATO text on the 512 line panel --------------------------------

static void say(float y, float dot, const char *s) { plato_centred((Pen){ DOTS_W / 2, y, dot }, s, PLASMA); }

static const char *side_name(const App *a, const Summary *s, int seat) {
    if (a->game == GAME_EMPIRE) return EMPIRE_RACES[s->team_of[seat]].name;
    return a->game == GAME_PONG ? s->team_of[seat] ? "right" : "left" : "";
}

static void draw_lobby(const App *a) {
    const GameInfo *g = &GAMES[a->game];
    const Summary s = game_summary(&a->state);
    const int crew = crew_of(a);
    say(28, 4, TextFormat("< %s >", g->name));
    say(100, 1, TextFormat("%s - %s", g->year, g->pitch));
    say(120, 1, g->controls);
    for (int i = 0; i < crew; i++) {
        const bool human = a->device[i] >= 0;
        const float x = DOTS_W / 2 + ((float)i - (float)(crew - 1) / 2) * 148;
        const Color ink = a->colour ? SEAT_COLOR[a->game == GAME_EMPIRE ? s.team_of[i] : i] : PLASMA;
        DrawRectangleLinesEx((Rectangle){ x - 70, 170, 140, 116 }, human ? 2 : 1, ink);
        plato_centred((Pen){ x, 180, 3 }, human ? TextFormat("P%d", i + 1) : a->people ? "BOT" : "-", ink);
        plato_centred((Pen){ x, 236, 1 }, human ? device_name(a->device[i]) : a->people ? "until P2 joins" : "press X", ink);
        plato_centred((Pen){ x, 260, 1 }, side_name(a, &s, i), ink);
    }
    say(322, 1, "X join     O leave     L1 / R1 change seat     left / right change game");
    say(342, 1, TextFormat("Triangle: %s", a->colour ? "player colours on" : "original colours"));
    say(376, 1, a->people == 0 ? "1 to 6 players. Alone you meet a bot, together you meet each other." :
                a->people == 1 ? "1 player against a bot" : TextFormat("%d players", a->people));
    say(410, 2, a->people ? "START to play" : "Press X to join");
    if (!a->people) say(448, 1, "or Space / right Shift on a keyboard");
}

static void draw_result(const App *a) {
    const Summary s = game_summary(&a->state);
    const Cast c = cast_of(a);
    char names[96] = "";
    for (int i = 0; i < crew_of(a); i++)
        if (s.winner >= 0 && s.team_of[i] == s.winner)
            snprintf(names + strlen(names), sizeof names - strlen(names), "%s%s", *names ? " + " : "", seat_name(&c, i));
    say(170, 4, s.winner < 0 ? "Draw" : TextFormat("%s win%s", names, strchr(names, '+') ? "" : "s"));
    say(260, 1, TextFormat("rematch in %d     START now     SELECT lobby", (int)ceilf(REMATCH_SECONDS - a->clock)));
}

static float draw_menu(const App *a) { // returns how much to darken the game behind it
    switch (a->screen) {
    case LOBBY: draw_lobby(a); return 0.88f;
    case RESULT: draw_result(a); return 0.7f;
    case PAUSED: {
        const int gone = missing_seat(a);
        say(170, 4, "Paused");
        say(260, 1, gone < 0 ? "START resume     SELECT lobby" : TextFormat("P%d's gamepad is gone: reconnect it, then START.   SELECT lobby", gone + 1));
        return 0.7f;
    }
    case COUNTDOWN:
        say(150, 6, TextFormat("%d", (int)ceilf(COUNTDOWN_SECONDS - a->clock)));
        say(290, 1, GAMES[a->game].controls);
        say(320, 1, TextFormat("first to %d", game_summary(&a->state).target));
        return 0.6f;
    default: return 0;
    }
}

typedef struct { Panel game, menu; } Panels;

static void present(const App *a, Panels *p, Rectangle screen, const RenderTexture2D *into) {
    const Cast c = cast_of(a);
    const bool plato = a->state.id == GAME_EMPIRE;
    if (plato) {
        BeginTextureMode(p->game.dots);
        ClearBackground(BLANK);
        draw_empire(&a->state.as.empire, &c);
        EndTextureMode();
        p->game = panel_enlarge(p->game, screen);
    }
    BeginTextureMode(p->menu.dots);
    ClearBackground(BLANK);
    const float shade = draw_menu(a);
    EndTextureMode();
    p->menu = panel_enlarge(p->menu, screen);

    if (into) BeginTextureMode(*into); else BeginDrawing();
    ClearBackground(BLACK);
    if (plato) panel_show(&p->game, screen);
    else if (a->state.id == GAME_MAZE) draw_maze(&a->state.as.maze, &c, screen);
    else draw_pong(&a->state.as.pong, &c, screen);
    if (shade > 0) {
        DrawRectangleRec(screen, Fade(BLACK, shade));
        panel_show(&p->menu, screen);
    }
    if (into) EndTextureMode(); else EndDrawing();
}

// relive --shot <game 0-2> <people, 0: lobby> <seconds> <file.png> [width height] [colour]
static int shot(int n, char **v, Panels *p) {
    App a = { .screen = PLAY, .game = (GameId)clampi(atoi(v[0]), 0, GAME_COUNT - 1), .people = clampi(atoi(v[1]), 0, MAX_SEATS), .colour = n > 6 };
    for (int i = 0; i < MAX_SEATS; i++) a.device[i] = i < a.people ? i : -1;
    if (!a.people) a.screen = LOBBY;
    a.state = game_init(a.game, 7, crew_of(&a), NULL);
    for (int t = 0; t < atoi(v[2]) * GAMES[a.game].hz && !game_summary(&a.state).over; t++) {
        Pads in = { 0 };
        for (int i = 0; i < crew_of(&a); i++) in.seat[i] = game_bot(&a.state, i, 0.6f);
        a.state = game_step(&a.state, &in);
    }
    const int w = n > 5 ? atoi(v[4]) : 1920, h = n > 5 ? atoi(v[5]) : 1080;
    const RenderTexture2D into = LoadRenderTexture(w, h);
    present(&a, p, (Rectangle){ 0, 0, (float)w, (float)h }, &into);
    Image img = LoadImageFromTexture(into.texture);
    ImageFlipVertical(&img);
    ImageFormat(&img, PIXELFORMAT_UNCOMPRESSED_R8G8B8);
    const bool ok = ExportImage(img, v[3]);
    UnloadImage(img);
    UnloadRenderTexture(into);
    return ok ? 0 : 1;
}

int main(int argc, char **argv) {
    const bool picture = argc >= 6 && !strcmp(argv[1], "--shot");
    const bool windowed = argc > 1 && !strcmp(argv[1], "--window");
    SetTraceLogLevel(LOG_WARNING);
    SetConfigFlags(FLAG_VSYNC_HINT | FLAG_WINDOW_RESIZABLE);
    InitWindow(1280, 720, "Relive: vintage multiplayer on a shared screen");
    SetExitKey(KEY_ESCAPE);
    if (!picture && !windowed) ToggleBorderlessWindowed(); // at whatever resolution the screen has
    if (FileExists("gamecontrollerdb.txt")) { // optional, for pads GLFW does not know
        char *db = LoadFileText("gamecontrollerdb.txt");
        SetGamepadMappings(db);
        UnloadFileText(db);
    }
    Panels panels = { panel_open(), panel_open() };
    int status = 0;
    if (picture) status = shot(argc - 2, argv + 2, &panels);
    else {
        sound_open();
        App a = { .skill = 0.45f, .device = { -1, -1, -1, -1, -1, -1 } };
        a = deal(a, LOBBY);
        while (!WindowShouldClose()) {
            a = update(a, GetFrameTime());
            present(&a, &panels, (Rectangle){ 0, 0, (float)GetScreenWidth(), (float)GetScreenHeight() }, NULL);
        }
        sound_close();
    }
    panel_close(panels.game);
    panel_close(panels.menu);
    CloseWindow();
    return status;
}
