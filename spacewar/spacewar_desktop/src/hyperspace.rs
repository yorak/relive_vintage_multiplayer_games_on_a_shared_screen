//! Hyperspace on a button of its own.

use spacewar_core::{CW_CCW, CW_CW};

const BOTH: u8 = CW_CCW | CW_CW;

/// The game enters hyperspace when both rotations start on the same frame.
/// This turns a button press into exactly that. If the ship is already
/// turning, the turn is interrupted for one frame first.
#[derive(Clone, Copy, Debug, Default)]
pub struct HyperspaceButton {
    held: bool,
    pending: bool,
    last: u8,
}

impl HyperspaceButton {
    /// Call once per frame with the pad's other controls.
    pub fn apply(&mut self, pressed: bool, word: u8) -> u8 {
        self.pending |= pressed && !self.held;
        self.held = pressed;
        self.last = if !self.pending {
            word
        } else if self.last & BOTH == 0 {
            self.pending = false;
            word | BOTH
        } else {
            word & !BOTH
        };
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spacewar_core::CW_THRUST;

    /// How often the game would see both rotations start together.
    fn jumps(words: &[u8]) -> usize {
        let mut previous = 0;
        words.iter().filter(|&&word| {
            let edge = word & !previous;
            previous = word;
            edge & BOTH == BOTH
        }).count()
    }

    #[test]
    fn one_press_is_one_jump_whatever_else_is_held() {
        for word in [0, CW_CCW, CW_CW, CW_THRUST, CW_CCW | CW_THRUST] {
            let mut button = HyperspaceButton::default();
            let mut words = Vec::new();
            for frame in 0..60 {
                words.push(button.apply((10..40).contains(&frame), word));
            }
            assert_eq!(jumps(&words), 1, "{word}");
            assert_eq!(words[9], word);
            assert_eq!(words[59], word);
            assert!(words.iter().all(|w| w & CW_THRUST == word & CW_THRUST));
        }
    }

    #[test]
    fn a_one_frame_tap_while_turning_still_counts() {
        let mut button = HyperspaceButton::default();
        let words: Vec<u8> = (0..10).map(|f| button.apply(f == 5, CW_CW)).collect();
        assert_eq!(jumps(&words), 1);
    }
}
