//! Gamepad polling on top of gilrs, plus Wii Remotes.

use std::collections::HashMap;

use gilrs::{Axis, Button, EventType, Gamepad, Gilrs};
use spacewar_core::{CW_CCW, CW_CW, CW_FIRE, CW_THRUST};

use crate::hyperspace::HyperspaceButton;
use crate::stick::{StickFilter, Turn};
use crate::wiimote::{Arrow, Wiimotes};

/// What happened since the previous poll, in order. Pads are identified by
/// their gilrs index; Wii Remotes have numbers of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadEvent {
    Pressed { pad: usize, button: Button },
    Disconnected { pad: usize },
}

#[derive(Default)]
struct PadState {
    stick: StickFilter,
    hyperspace: HyperspaceButton,
    word: u8,
}

/// All connected gamepads. Call [`Pads::poll`] exactly once per frame, on
/// every screen, so that stick centres are known before play begins.
pub struct Pads {
    gilrs: Option<Gilrs>,
    states: HashMap<usize, PadState>,
    wiimotes: Wiimotes,
    events: Vec<PadEvent>,
}

impl Pads {
    /// Without a working gamepad subsystem this reports no pads at all.
    pub fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(gilrs) => Some(gilrs),
            Err(error) => {
                eprintln!("gamepads unavailable ({error}); continuing with keyboards only");
                None
            }
        };
        Self {
            gilrs,
            states: HashMap::new(),
            wiimotes: Wiimotes::default(),
            events: Vec::new(),
        }
    }

    pub fn poll(&mut self) {
        self.events.clear();
        self.wiimotes.poll(&mut self.events);
        let Some(gilrs) = self.gilrs.as_mut() else { return };

        while let Some(event) = gilrs.next_event() {
            let pad = usize::from(event.id);
            match event.event {
                EventType::ButtonPressed(button, _) => {
                    // A PS3 trigger is both a button and an axis. The button
                    // half has no name in the mapping; reporting it as well
                    // would make one squeeze count as two presses.
                    let mapped = gilrs.gamepad(event.id).button_code(Button::South).is_some();
                    if button != Button::Unknown || !mapped {
                        self.events.push(PadEvent::Pressed { pad, button });
                    }
                }
                EventType::Disconnected => {
                    self.states.remove(&pad);
                    self.events.push(PadEvent::Disconnected { pad });
                }
                _ => {}
            }
        }

        // PS/Home belongs to the system: it opens the close-game menu.
        self.events.retain(|event| {
            !matches!(event, PadEvent::Pressed { button: Button::Mode, .. })
        });

        // gilrs only updates a value when it changes, so a stick held still
        // sends no events: sample the current state every frame instead.
        for (id, gamepad) in gilrs.gamepads() {
            let state = self.states.entry(id.into()).or_default();
            let turn = state.stick.update(gamepad.value(Axis::LeftStickX));
            let word = control_word(&gamepad, turn);
            state.word = state.hyperspace.apply(gamepad.is_pressed(Button::North), word);
        }
    }

    pub fn events(&self) -> &[PadEvent] {
        &self.events
    }

    /// Whether Select, the pads' Escape, was pressed on a pad accepted by
    /// `whose`.
    pub fn back_pressed(&self, whose: impl Fn(usize) -> bool) -> bool {
        self.events.iter().any(|event| {
            matches!(*event, PadEvent::Pressed { pad, button: Button::Select } if whose(pad))
        })
    }

    /// Current control word of a pad; zero if it is not connected.
    pub fn word(&self, pad: usize) -> u8 {
        self.wiimotes
            .word(pad)
            .or_else(|| self.states.get(&pad).map(|state| state.word))
            .unwrap_or(0)
    }

    pub fn name(&self, pad: usize) -> Option<String> {
        if self.wiimotes.word(pad).is_some() {
            return Some("Wii Remote".into());
        }
        self.gilrs
            .as_ref()?
            .gamepads()
            .find(|(id, _)| usize::from(*id) == pad)
            .map(|(_, gamepad)| gamepad.name().to_owned())
    }

    pub fn count(&self) -> usize {
        self.states.len() + self.wiimotes.count()
    }

    /// Whether a pressed arrow key is really the D-pad of a Wii Remote, which
    /// the desktop may report as a keyboard as well.
    pub fn owns_arrow(&self, arrow: Arrow) -> bool {
        self.wiimotes.holds_arrow(arrow)
    }

    pub fn available(&self) -> bool {
        self.gilrs.is_some()
    }
}

impl Default for Pads {
    fn default() -> Self {
        Self::new()
    }
}

fn control_word(gamepad: &Gamepad<'_>, turn: Turn) -> u8 {
    let mut word = 0;
    if gamepad.is_pressed(Button::DPadLeft) || turn == Turn::Left {
        word |= CW_CCW;
    }
    if gamepad.is_pressed(Button::DPadRight) || turn == Turn::Right {
        word |= CW_CW;
    }
    if gamepad.is_pressed(Button::RightTrigger2) || gamepad.is_pressed(Button::DPadUp) {
        word |= CW_THRUST;
    }
    if gamepad.is_pressed(Button::South) {
        word |= CW_FIRE;
    }
    word
}
