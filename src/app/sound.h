#ifndef SOUND_INCLUDED
#define SOUND_INCLUDED
#include "games.h"
void sound_open(void);
void sound_play(GameId game, uint32_t events);
void sound_close(void);
#endif
