#include "sound.h"
#include "raylib.h"

// Pong's tones are taps of the sync chain: 15734 Hz divided by 32 and 64 lines.
// The Imlac had a bell; PLATO was silent, so its row is ours.
typedef struct { GameId game; uint32_t event; float hz, seconds; bool noise; } Voice;
static const Voice VOICES[] = {
    { GAME_PONG, EV_HIT, 491.7f, 0.03f, false },  { GAME_PONG, EV_WALL, 245.8f, 0.017f, false },
    { GAME_PONG, EV_SCORE, 245.8f, 0.24f, false },
    { GAME_MAZE, EV_FIRE, 880, 0.04f, false },    { GAME_MAZE, EV_KILL, 1000, 0.25f, false },
    { GAME_EMPIRE, EV_FIRE, 300, 0.05f, false },  { GAME_EMPIRE, EV_HIT, 0, 0.12f, true },
    { GAME_EMPIRE, EV_KILL, 0, 0.6f, true },
};
enum { VOICE_COUNT = sizeof VOICES / sizeof *VOICES, RATE = 44100 };
static Sound sounds[VOICE_COUNT];

void sound_open(void) {
    InitAudioDevice();
    if (!IsAudioDeviceReady()) return;
    for (int v = 0; v < VOICE_COUNT; v++) {
        static int16_t pcm[RATE];
        const int n = (int)(VOICES[v].seconds * RATE);
        for (int i = 0; i < n; i++) {
            const bool high = VOICES[v].noise ? hash3((uint32_t)i / 40, 1, 1) & 1 : (int)((float)i * VOICES[v].hz * 2 / RATE) & 1;
            const float fade = VOICES[v].noise ? 1 - (float)i / (float)n : 1;
            pcm[i] = (int16_t)((high ? 5000 : -5000) * fade);
        }
        sounds[v] = LoadSoundFromWave((Wave){ (unsigned)n, RATE, 16, 1, pcm });
    }
}

void sound_play(GameId game, uint32_t events) {
    if (!IsAudioDeviceReady()) return;
    for (int v = 0; v < VOICE_COUNT; v++)
        if (VOICES[v].game == game && events & VOICES[v].event) PlaySound(sounds[v]);
}

void sound_close(void) {
    if (!IsAudioDeviceReady()) return;
    for (int v = 0; v < VOICE_COUNT; v++) UnloadSound(sounds[v]);
    CloseAudioDevice();
}
