//! Parser for the simplified Harmony Compiler DSL used by the Bach
//! BWV 578 transcription.
//!
//! Tokens are separated by whitespace.  A *valid* token has the shape
//! `{note}t{duration}`, where:
//!
//! * `{note}` is `[a-gA-GrR][#b]?\d*` — a letter, optional sharp/flat,
//!   optional octave digit.  `r`/`R` denotes a rest (silence).
//! * `{duration}` is a positive integer denoting the denominator of a
//!   whole-note fraction (`1` = whole note, `4` = quarter, `8` = eighth …).
//!
//! Tokens that don't match both fields are **silently ignored** —
//! header lines (`"bach bwv578 fugue gm 2025/"`) and measure-number
//! annotations (`"1"`, `"2"`, …) in the source files are simply
//! skipped without error.

use alloc::vec::Vec;

/// One musical event: either a pitched note or a rest.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Note {
    Rest,
    /// Pitched note.  `class` is the chromatic class
    /// (0 = C, 1 = C#, 2 = D, …, 11 = B).  `octave` is the scientific
    /// pitch-notation octave (C4 is middle C).
    Pitch {
        class: u8,
        octave: u8,
    },
}

/// A single parsed score event: a note and its duration denominator.
#[derive(Copy, Clone, Debug)]
pub struct ScoreEvent {
    pub note: Note,
    /// Whole-note-fraction denominator: 1, 2, 4, 8, 16, 32, 64…
    pub duration: u16,
}

/// A complete parsed score for one voice.
#[derive(Clone, Debug)]
pub struct Score {
    pub events: Vec<ScoreEvent>,
}

impl Score {
    /// Parse the raw text of a voice file.  Never fails: unknown
    /// tokens are dropped.
    pub fn parse(src: &str) -> Self {
        let mut events = Vec::new();
        for token in src.split_ascii_whitespace() {
            if let Some(ev) = parse_token(token) {
                events.push(ev);
            }
        }
        Self { events }
    }
}

// These f64 helper methods are only used by tests.
#[cfg(test)]
impl Score {
    pub(crate) fn measures(&self) -> f64 {
        self.events.iter().map(|e| 1.0 / f64::from(e.duration)).sum()
    }

    pub(crate) fn duration_secs(&self, bpm: f64, beats_per_measure: u32) -> f64 {
        self.measures() * f64::from(beats_per_measure) * 60.0 / bpm
    }

    pub(crate) fn note_at(&self, t: f64, bpm: f64, beats_per_measure: u32) -> Option<Note> {
        if t < 0.0 || !t.is_finite() { return None; }
        let seconds_per_beat = 60.0 / bpm;
        let whole_note_secs = seconds_per_beat * f64::from(beats_per_measure);
        let mut time_so_far = 0.0_f64;
        for ev in &self.events {
            let note_dur = whole_note_secs / f64::from(ev.duration);
            if t >= time_so_far && t < time_so_far + note_dur {
                return Some(ev.note);
            }
            time_so_far += note_dur;
        }
        None
    }
}

// ─────────────────────────────────────────────────────────────────────
// Token parsing — internal
// ─────────────────────────────────────────────────────────────────────

fn parse_token(token: &str) -> Option<ScoreEvent> {
    // The token must end with `t<digits>`.
    let t_pos = token.rfind('t')?;
    let duration_str = &token[t_pos + 1..];
    if duration_str.is_empty() || !duration_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let duration: u16 = duration_str.parse().ok()?;
    if duration == 0 {
        return None;
    }

    let note_str = &token[..t_pos];
    let note = parse_note(note_str)?;
    Some(ScoreEvent { note, duration })
}

fn parse_note(s: &str) -> Option<Note> {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let first = bytes[0].to_ascii_uppercase();

    // Rest: `r` / `R`, with the rest of the token discarded (JS regex
    // accepts e.g. `r1` and just treats it as a rest).
    if first == b'R' {
        return Some(Note::Rest);
    }

    // Pitched note: letter A..G, optional #/b, then octave digit.
    let class_base = match first {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };

    let mut idx = 1;
    let mut class: u8 = class_base;

    if idx < bytes.len() {
        match bytes[idx] {
            b'#' => {
                class = (class + 1) % 12;
                idx += 1;
            }
            b'b' => {
                class = (class + 11) % 12;
                idx += 1;
            }
            _ => {}
        }
    }

    let octave_str = &s[idx..];
    if octave_str.is_empty() || !octave_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let octave: u8 = octave_str.parse().ok()?;
    Some(Note::Pitch { class, octave })
}

// ─────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_pitch() {
        let ev = parse_token("E3t1").unwrap();
        assert_eq!(
            ev.note,
            Note::Pitch {
                class: 4,
                octave: 3
            }
        );
        assert_eq!(ev.duration, 1);
    }

    #[test]
    fn parses_sharp() {
        let ev = parse_token("C#3t2").unwrap();
        assert_eq!(
            ev.note,
            Note::Pitch {
                class: 1,
                octave: 3
            }
        );
        assert_eq!(ev.duration, 2);
    }

    #[test]
    fn parses_flat_to_previous_semitone() {
        let ev = parse_token("Db3t4").unwrap();
        // Db == C# == class 1
        assert_eq!(
            ev.note,
            Note::Pitch {
                class: 1,
                octave: 3
            }
        );
    }

    #[test]
    fn parses_rest() {
        let ev = parse_token("rt1").unwrap();
        assert_eq!(ev.note, Note::Rest);
        assert_eq!(ev.duration, 1);
    }

    #[test]
    fn ignores_header_lines() {
        assert!(parse_token("bach").is_none());
        assert!(parse_token("bwv578").is_none());
        assert!(parse_token("fugue").is_none());
        assert!(parse_token("2025/").is_none());
    }

    #[test]
    fn ignores_measure_numbers() {
        assert!(parse_token("1").is_none());
        assert!(parse_token("42").is_none());
    }

    #[test]
    fn ignores_token_without_duration() {
        assert!(parse_token("E3").is_none());
        assert!(parse_token("C#3").is_none());
    }

    #[test]
    fn ignores_token_without_octave() {
        assert!(parse_token("Ct1").is_none());
        assert!(parse_token("C#t1").is_none());
    }

    #[test]
    fn score_parses_bass() {
        let src = include_str!("scores/bass.txt");
        let score = Score::parse(src);
        // 16 measures: 12 whole-note rests + 4 measures with multiple events.
        assert_eq!(score.events.len(), 29);
        let m = score.measures();
        assert!((m - 16.0).abs() < 1e-9, "expected 16 measures, got {m}");
    }

    #[test]
    fn score_parses_all_voices() {
        let bass = Score::parse(include_str!("scores/bass.txt"));
        let tenor = Score::parse(include_str!("scores/tenor.txt"));
        let alto = Score::parse(include_str!("scores/alto.txt"));
        let treble = Score::parse(include_str!("scores/treble.txt"));

        // All four voices must sum to the same number of measures.
        let mb = bass.measures();
        let mt = tenor.measures();
        let ma = alto.measures();
        let mr = treble.measures();
        assert!((mb - mt).abs() < 1e-9, "bass {mb} vs tenor {mt}");
        assert!((mb - ma).abs() < 1e-9, "bass {mb} vs alto {ma}");
        assert!((mb - mr).abs() < 1e-9, "bass {mb} vs treble {mr}");
    }

    #[test]
    fn duration_matches_spec() {
        let bass = Score::parse(include_str!("scores/bass.txt"));
        let d = bass.duration_secs(80.0, 4);
        // 16 measures × 4 beats / (80 beats/min) × 60 s/min = 48.0 s
        assert!((d - 48.0).abs() < 1e-3, "got {d}");
    }

    #[test]
    fn note_at_start_is_rest() {
        let bass = Score::parse(include_str!("scores/bass.txt"));
        // BWV 578: bass enters late — the first 12 measures are rests.
        assert_eq!(bass.note_at(0.0, 80.0, 4), Some(Note::Rest));
    }

    #[test]
    fn note_at_negative_time_is_none() {
        let bass = Score::parse(include_str!("scores/bass.txt"));
        assert_eq!(bass.note_at(-1.0, 80.0, 4), None);
    }

    #[test]
    fn note_at_past_end_is_none() {
        let bass = Score::parse(include_str!("scores/bass.txt"));
        let d = bass.duration_secs(80.0, 4);
        assert_eq!(bass.note_at(d + 0.001, 80.0, 4), None);
    }
}
