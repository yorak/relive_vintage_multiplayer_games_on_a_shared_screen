//! Who may steer which ship, and from when. Independent of real devices.

/// Holds a player's input back until their own controls have been released
/// once, so the press that joined or started the game does nothing in it.
#[derive(Clone, Copy, Debug, Default)]
pub struct InputGate {
    armed: bool,
}

impl InputGate {
    pub fn pass(&mut self, word: u8) -> u8 {
        if self.armed {
            return word;
        }
        self.armed = word == 0;
        0
    }

    pub fn disarm(&mut self) {
        self.armed = false;
    }
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    pad: usize,
    gate: InputGate,
}

/// The two controllers of the classic game, in the order they first pressed
/// a button. A disconnected controller frees its place for the next one.
#[derive(Debug, Default)]
pub struct PadSlots {
    slots: [Option<Slot>; 2],
}

impl PadSlots {
    pub fn press(&mut self, pad: usize) {
        if self.slots.iter().flatten().any(|slot| slot.pad == pad) {
            return;
        }
        if let Some(free) = self.slots.iter_mut().find(|slot| slot.is_none()) {
            *free = Some(Slot { pad, gate: InputGate::default() });
        }
    }

    pub fn disconnect(&mut self, pad: usize) {
        for slot in &mut self.slots {
            if slot.is_some_and(|slot| slot.pad == pad) {
                *slot = None;
            }
        }
    }

    /// Require every controller to be released again before it steers.
    pub fn disarm(&mut self) {
        for slot in self.slots.iter_mut().flatten() {
            slot.gate.disarm();
        }
    }

    /// Control words for players 1 and 2, given the raw word of each pad.
    pub fn words(&mut self, raw: impl Fn(usize) -> u8) -> [u8; 2] {
        self.slots.each_mut().map(|slot| match slot {
            Some(slot) => slot.gate.pass(raw(slot.pad)),
            None => 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_opens_only_after_release() {
        let mut gate = InputGate::default();
        assert_eq!(gate.pass(4), 0);
        assert_eq!(gate.pass(4), 0);
        assert_eq!(gate.pass(0), 0);
        assert_eq!(gate.pass(4), 4);
        gate.disarm();
        assert_eq!(gate.pass(4), 0);
    }

    #[test]
    fn one_stuck_pad_does_not_hold_back_the_other() {
        let mut slots = PadSlots::default();
        slots.press(3);
        slots.press(5);
        assert_eq!(slots.words(|pad| if pad == 3 { 8 } else { 0 }), [0, 0]);
        assert_eq!(slots.words(|pad| if pad == 3 { 8 } else { 1 }), [0, 1]);
    }

    #[test]
    fn first_two_pads_to_press_get_the_slots() {
        let mut slots = PadSlots::default();
        for pad in [7, 7, 2, 9] {
            slots.press(pad);
        }
        slots.words(|_| 0);
        assert_eq!(slots.words(|pad| pad as u8), [7, 2]);
    }

    #[test]
    fn disconnect_frees_only_that_slot_and_the_newcomer_starts_held() {
        let mut slots = PadSlots::default();
        slots.press(1);
        slots.press(2);
        slots.words(|_| 0);
        slots.disconnect(1);
        assert_eq!(slots.words(|pad| pad as u8), [0, 2]);
        slots.press(9);
        assert_eq!(slots.words(|pad| pad as u8), [0, 2]);
        slots.words(|_| 0);
        assert_eq!(slots.words(|pad| pad as u8), [9, 2]);
    }
}
