#include "input.h"
#include "raylib.h"

typedef struct { int code; uint32_t bit; } Binding;

static const Binding PAD_BINDINGS[] = {
    { GAMEPAD_BUTTON_LEFT_FACE_UP, BTN_UP }, { GAMEPAD_BUTTON_LEFT_FACE_DOWN, BTN_DOWN },
    { GAMEPAD_BUTTON_LEFT_FACE_LEFT, BTN_LEFT }, { GAMEPAD_BUTTON_LEFT_FACE_RIGHT, BTN_RIGHT },
    { GAMEPAD_BUTTON_RIGHT_FACE_DOWN, BTN_CROSS }, { GAMEPAD_BUTTON_RIGHT_FACE_RIGHT, BTN_CIRCLE },
    { GAMEPAD_BUTTON_RIGHT_FACE_LEFT, BTN_SQUARE }, { GAMEPAD_BUTTON_RIGHT_FACE_UP, BTN_TRIANGLE },
    { GAMEPAD_BUTTON_LEFT_TRIGGER_1, BTN_L1 }, { GAMEPAD_BUTTON_RIGHT_TRIGGER_1, BTN_R1 },
    { GAMEPAD_BUTTON_MIDDLE_RIGHT, BTN_START }, { GAMEPAD_BUTTON_MIDDLE_LEFT, BTN_SELECT }, { 0, 0 },
};
static const Binding KEY_BINDINGS[2][13] = {
    { { KEY_W, BTN_UP }, { KEY_S, BTN_DOWN }, { KEY_A, BTN_LEFT }, { KEY_D, BTN_RIGHT }, { KEY_SPACE, BTN_CROSS },
      { KEY_X, BTN_CIRCLE }, { KEY_F, BTN_SQUARE }, { KEY_R, BTN_TRIANGLE }, { KEY_Q, BTN_L1 }, { KEY_E, BTN_R1 },
      { KEY_ONE, BTN_START }, { KEY_TWO, BTN_SELECT }, { 0, 0 } },
    { { KEY_UP, BTN_UP }, { KEY_DOWN, BTN_DOWN }, { KEY_LEFT, BTN_LEFT }, { KEY_RIGHT, BTN_RIGHT }, { KEY_RIGHT_SHIFT, BTN_CROSS },
      { KEY_PERIOD, BTN_CIRCLE }, { KEY_SLASH, BTN_SQUARE }, { KEY_M, BTN_TRIANGLE }, { KEY_COMMA, BTN_L1 }, { KEY_RIGHT_CONTROL, BTN_R1 },
      { KEY_ENTER, BTN_START }, { KEY_BACKSPACE, BTN_SELECT }, { 0, 0 } },
};

bool device_present(int device) { return device >= GAMEPADS || (device >= 0 && IsGamepadAvailable(device)); }

Pad device_read(int device) {
    Pad p = { 0 };
    if (!device_present(device)) return p;
    const bool pad = device < GAMEPADS;
    for (const Binding *b = pad ? PAD_BINDINGS : KEY_BINDINGS[device - GAMEPADS]; b->bit; b++)
        if (pad ? IsGamepadButtonDown(device, b->code) : IsKeyDown(b->code)) p.held |= b->bit;
    if (!pad) return p;
    p.lx = GetGamepadAxisMovement(device, GAMEPAD_AXIS_LEFT_X);
    p.ly = GetGamepadAxisMovement(device, GAMEPAD_AXIS_LEFT_Y);
    p.rx = GetGamepadAxisMovement(device, GAMEPAD_AXIS_RIGHT_X);
    p.ry = GetGamepadAxisMovement(device, GAMEPAD_AXIS_RIGHT_Y);
    return p;
}

const char *device_name(int device) {
    if (device >= GAMEPADS) return device == GAMEPADS ? "keyboard WASD" : "keyboard arrows";
    return TextFormat("pad %d", device + 1);
}
