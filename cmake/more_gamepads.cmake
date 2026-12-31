# Run in the raylib source directory: raise MAX_GAMEPADS from 4 to 16.
file(READ src/config.h text)
string(REGEX REPLACE "(#define MAX_GAMEPADS +)[0-9]+" "\\116" patched "${text}")
if(NOT patched MATCHES "#define MAX_GAMEPADS +16")
  message(FATAL_ERROR "MAX_GAMEPADS not found in raylib's config.h")
endif()
file(WRITE src/config.h "${patched}")
