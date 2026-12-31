// Devices to Pad. Gamepads come first, then two keyboard halves for testing.
#ifndef INPUT_INCLUDED
#define INPUT_INCLUDED
#include "core.h"

enum { GAMEPADS = 16, DEVICES = GAMEPADS + 2 }; // see cmake/more_gamepads.cmake

bool device_present(int device);
Pad device_read(int device);
const char *device_name(int device);
#endif
