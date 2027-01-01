//! Turns a noisy, possibly off-centre analogue stick into left/neutral/right.

/// Offset from the learned centre at which a turn starts, and at which it ends.
const ENGAGE: f32 = 0.6;
const RELEASE: f32 = 0.4;

/// The learned centre never leaves this range, so both directions stay usable.
const MAX_CENTRE: f32 = 0.6;
/// Fraction of the remaining distance the centre moves per learning frame.
const LEARN_RATE: f32 = 0.05;

/// Weight of a new sample in the running mean used to judge steadiness.
const SMOOTHING: f32 = 0.1;
/// After a movement, plain averaging over this many samples finds the new mean.
const AVERAGE_FRAMES: u32 = 8;
/// A sample this far from the mean is a movement of the stick, not noise.
const JUMP: f32 = 0.25;
/// The mean may wander this far and still count as steady.
const STEADY: f32 = 0.06;

/// Frames at ~26 Hz: about 0.5 s and 2.5 s.
const REST_FRAMES: u32 = 13;
const DRIFT_FRAMES: u32 = 65;
/// A steady stick closer to centre than this is at rest.
const REST_LIMIT: f32 = 0.5;
/// A stick held steady beyond this is a player at full deflection, never drift.
const FULL_DEFLECTION: f32 = 0.9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    Left,
    #[default]
    Neutral,
    Right,
}

/// Schmitt trigger with resting-centre learning. Feed it one sample per frame.
#[derive(Clone, Debug, Default)]
pub struct StickFilter {
    centre: f32,
    turn: Turn,
    mean: f32,
    /// Mean found at the start of the current steady period.
    anchor: f32,
    steady_frames: u32,
}

impl StickFilter {
    pub fn update(&mut self, raw: f32) -> Turn {
        if !raw.is_finite() {
            // No usable reading: let go, but keep what is known of the centre.
            *self = Self { centre: self.centre, ..Self::default() };
            return Turn::Neutral;
        }
        let raw = raw.clamp(-1.0, 1.0);
        self.track_steadiness(raw);
        self.learn_centre();

        let offset = self.offset(raw);
        self.turn = if offset > ENGAGE {
            Turn::Right
        } else if offset < -ENGAGE {
            Turn::Left
        } else {
            match self.turn {
                Turn::Right if offset >= RELEASE => Turn::Right,
                Turn::Left if offset <= -RELEASE => Turn::Left,
                _ => Turn::Neutral,
            }
        };
        self.turn
    }

    /// Offset from the centre, rescaled so each side still reaches ±1.
    fn offset(&self, raw: f32) -> f32 {
        let delta = raw - self.centre;
        if delta >= 0.0 {
            delta / (1.0 - self.centre)
        } else {
            delta / (1.0 + self.centre)
        }
    }

    fn track_steadiness(&mut self, raw: f32) {
        if (raw - self.mean).abs() > JUMP {
            self.mean = raw;
            self.anchor = raw;
            self.steady_frames = 0;
            return;
        }
        let weight = SMOOTHING.max(1.0 / (self.steady_frames + 2) as f32);
        self.mean += weight * (raw - self.mean);
        if self.steady_frames < AVERAGE_FRAMES {
            self.anchor = self.mean;
        }
        if (self.mean - self.anchor).abs() > STEADY {
            self.anchor = self.mean;
            self.steady_frames = 0;
        } else {
            self.steady_frames = self.steady_frames.saturating_add(1);
        }
    }

    fn learn_centre(&mut self) {
        let distance = self.mean.abs();
        let at_rest = self.turn == Turn::Neutral
            && self.steady_frames >= REST_FRAMES
            && distance < REST_LIMIT;
        let drifted = self.steady_frames >= DRIFT_FRAMES && distance < FULL_DEFLECTION;
        if at_rest || drifted {
            self.centre += LEARN_RATE * (self.mean - self.centre);
            self.centre = self.centre.clamp(-MAX_CENTRE, MAX_CENTRE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = 26;

    /// Deterministic noise in ±`amplitude`.
    struct Noise(u32);

    impl Noise {
        fn next(&mut self, amplitude: f32) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            (self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0) * amplitude
        }
    }

    fn feed(
        filter: &mut StickFilter, noise: &mut Noise, value: f32, amplitude: f32, frames: usize,
    ) -> Vec<Turn> {
        (0..frames).map(|_| filter.update(value + noise.next(amplitude))).collect()
    }

    fn all(turns: &[Turn], expected: Turn) -> bool {
        turns.iter().all(|turn| *turn == expected)
    }

    fn changes(turns: &[Turn]) -> usize {
        turns.windows(2).filter(|pair| pair[0] != pair[1]).count()
    }

    #[test]
    fn noise_round_rest_never_turns() {
        let (mut filter, mut noise) = (StickFilter::default(), Noise(1));
        assert!(all(&feed(&mut filter, &mut noise, 0.0, 0.15, 120 * SECOND), Turn::Neutral));
    }

    #[test]
    fn noise_round_either_threshold_does_not_chatter() {
        for seed in 1..50 {
            for threshold in [ENGAGE, RELEASE, -ENGAGE, -RELEASE] {
                let (mut filter, mut noise) = (StickFilter::default(), Noise(seed));
                filter.update(threshold.signum());
                let turns = feed(&mut filter, &mut noise, threshold, 0.15, 2 * SECOND);
                assert!(changes(&turns) <= 1, "{threshold}: {turns:?}");
            }
            let (mut filter, mut noise) = (StickFilter::default(), Noise(seed));
            let turns = feed(&mut filter, &mut noise, ENGAGE, 0.15, 2 * SECOND);
            assert!(changes(&turns) <= 1, "from rest: {turns:?}");
        }
    }

    #[test]
    fn drifted_rest_becomes_neutral_and_both_directions_still_work() {
        for (rest, amplitude) in [(0.3, 0.05), (0.65, 0.05), (0.3, 0.15), (0.65, 0.15)] {
            for sign in [1.0, -1.0] {
                for seed in 1..50 {
                    let rest = rest * sign;
                    let (mut filter, mut noise) = (StickFilter::default(), Noise(seed));
                    let settle = if amplitude > 0.1 { 15 } else { 4 };
                    feed(&mut filter, &mut noise, rest, amplitude, settle * SECOND);
                    let turns = feed(&mut filter, &mut noise, rest, amplitude, 60 * SECOND);
                    assert!(all(&turns, Turn::Neutral), "rest {rest} ±{amplitude} seed {seed}");

                    assert_eq!(filter.update(1.0), Turn::Right);
                    assert_eq!(filter.update(rest), Turn::Neutral);
                    assert_eq!(filter.update(-1.0), Turn::Left);
                    assert_eq!(filter.update(rest), Turn::Neutral);
                }
            }
        }
    }

    #[test]
    fn full_deflection_keeps_turning() {
        for rest in [0.0, 0.3, -0.5] {
            for (full, turn) in [(1.0, Turn::Right), (-1.0, Turn::Left)] {
                let (mut filter, mut noise) = (StickFilter::default(), Noise(7));
                feed(&mut filter, &mut noise, rest, 0.02, 5 * SECOND);
                assert!(all(&feed(&mut filter, &mut noise, full, 0.05, 30 * SECOND), turn));
            }
        }
    }

    #[test]
    fn quick_taps_and_direct_reversal_work() {
        let mut filter = StickFilter::default();
        for _ in 0..100 {
            assert_eq!(filter.update(0.0), Turn::Neutral);
            assert_eq!(filter.update(1.0), Turn::Right);
            assert_eq!(filter.update(-1.0), Turn::Left);
            assert_eq!(filter.update(0.0), Turn::Neutral);
        }
    }

    #[test]
    fn release_does_not_reverse_and_the_centre_is_relearned() {
        // Full deflection, and partial holds long enough to be taken for drift.
        for held in [1.0, 0.85, 0.7, 0.45] {
            for sign in [1.0, -1.0] {
                let (mut filter, mut noise) = (StickFilter::default(), Noise(3));
                feed(&mut filter, &mut noise, held * sign, 0.02, 20 * SECOND);
                let released = feed(&mut filter, &mut noise, 0.0, 0.05, 10 * SECOND);
                assert!(all(&released, Turn::Neutral), "held {held}");
                assert!(filter.centre.abs() < 0.05, "centre {}", filter.centre);
            }
        }
    }

    #[test]
    fn slow_creep_of_the_rest_position_never_turns() {
        let (mut filter, mut noise) = (StickFilter::default(), Noise(5));
        let frames = 60 * SECOND;
        for frame in 0..frames {
            let rest = 0.4 * frame as f32 / frames as f32;
            assert_eq!(filter.update(rest + noise.next(0.05)), Turn::Neutral);
        }
        assert!(filter.centre > 0.25, "centre {}", filter.centre);
    }

    #[test]
    fn invalid_samples_are_neutral_and_do_not_poison_the_filter() {
        let mut filter = StickFilter::default();
        assert_eq!(filter.update(1.0), Turn::Right);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(filter.update(bad), Turn::Neutral);
        }
        assert_eq!(filter.update(7.0), Turn::Right);
        assert_eq!(filter.update(-7.0), Turn::Left);
        assert_eq!(filter.update(0.0), Turn::Neutral);
    }
}
