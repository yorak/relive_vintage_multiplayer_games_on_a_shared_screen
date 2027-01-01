//! Decode the historic PDP-1 outlines (`ot1` = Needle, `ot2` = Wedge) into
//! a list of body-space vertices.
//!
//! See Annexe F of the spec. Two passes (main + mirror) are run, and
//! opcode 6 implements the save/restore "detour" mechanism.

pub const SHAPE_VERTICES_MAX: usize = 200;

/// A body-space polyline for a ship silhouette, at θ = 0 (nose pointing up).
/// Coordinates are i16 in body units; the renderer rotates and translates
/// them each frame.
#[derive(Clone, Copy)]
pub struct ShapePoints {
    pub vertices: [(i16, i16); SHAPE_VERTICES_MAX],
    pub count: u16,
}

impl Default for ShapePoints {
    fn default() -> Self {
        Self {
            vertices: [(0, 0); SHAPE_VERTICES_MAX],
            count: 0,
        }
    }
}

impl ShapePoints {
    pub const fn empty() -> Self {
        Self {
            vertices: [(0, 0); SHAPE_VERTICES_MAX],
            count: 0,
        }
    }
}

/// Historic OT1 — the Needle.
pub const OT1: &[u32] = &[
    0o111131, 0o111111, 0o111111, 0o111163, 0o311111, 0o146111, 0o111114, 0o700000,
];

/// Historic OT2 — the Wedge.
pub const OT2: &[u32] = &[
    0o013113, 0o113111, 0o116313, 0o131111, 0o161151, 0o111633, 0o365114, 0o700000,
];

/// Decode a raw outline word list into an opcode stream.
/// Returns the number of opcodes written into `out` (before the `7` terminator).
fn decode_opcodes(words: &[u32], out: &mut [u8; 256]) -> usize {
    let mut n = 0;
    'outer: for &w in words {
        // 6 opcodes per word, MSB-first (shifts 15, 12, 9, 6, 3, 0).
        for &shift in &[15, 12, 9, 6, 3, 0] {
            let code = ((w >> shift) & 0b111) as u8;
            if code == 7 {
                break 'outer;
            }
            if n >= out.len() {
                break 'outer;
            }
            out[n] = code;
            n += 1;
        }
    }
    n
}

/// Decode an outline into a body-space vertex list at θ = 0 (nose up, +y).
pub fn decode_outline(words: &[u32]) -> ShapePoints {
    let mut opcodes = [0u8; 256];
    let n = decode_opcodes(words, &mut opcodes);
    let ops = &opcodes[..n];
    let mut shape = ShapePoints::default();
    run_pass(ops, 1, &mut shape); // main pass
    run_pass(ops, -1, &mut shape); // mirror pass
    shape
}

/// One pass over the opcode stream.
/// `sign_x` = +1 for the main pass, -1 for the mirror pass.
fn run_pass(ops: &[u8], sign_x: i32, shape: &mut ShapePoints) {
    // Step size in Q1.15 body units.  Matches 4.8 `scale .sn, 9s, ssn`
    // (sin >> 9), i.e. 1/512 of the sine amplitude.  Rendered size =
    // 64 Q1.15 × 2 = 128 Fp = 0.195 % of half-screen per step (PDP-1
    // produces 256/131072 = 0.195 %, same ratio).
    const STEP: i32 = 64;
    // Initial offset forward along +y (nose direction at θ=0).  Matches
    // 4.8 `.sy1 = my1 + cos/32` — ONE `.scn` step ahead of ship centre.
    // Rendered: 1024 × 2 = 2048 Fp = 3.125 % of half-screen, same as
    // the PDP-1 `.sy1` (4096/131072).  Torpedoes spawn at 2 × this
    // offset via `NOSE_OFFSET_Q15 = 2048`, preserving the PDP-1 `.sty`
    // "two-step ahead of nose" launch position.
    const START_Y: i32 = 1024;

    let mut x: i32 = 0;
    let mut y: i32 = START_Y;
    let mut saved: Option<(i32, i32)> = None;

    push_vertex(shape, x, y); // first dot

    for &op in ops {
        let (dx, dy) = match op {
            // At θ=0: ssn=0, scn=STEP. sign_x toggles the x-direction for
            // the mirror pass (all x-carrying vectors flip).
            1 => (0, -STEP),
            2 => (STEP * sign_x, 0),
            3 => (STEP * sign_x, -STEP),
            4 => (-STEP * sign_x, 0),
            5 => (-STEP * sign_x, -STEP),
            6 => {
                match saved {
                    None => {
                        saved = Some((x, y));
                    }
                    Some(p) => {
                        x = p.0;
                        y = p.1;
                        saved = None;
                    }
                }
                continue;
            }
            _ => continue, // 0 = padding, 7 = terminator (already filtered)
        };
        x += dx;
        y += dy;
        push_vertex(shape, x, y);
    }
}

fn push_vertex(shape: &mut ShapePoints, x: i32, y: i32) {
    if (shape.count as usize) >= SHAPE_VERTICES_MAX {
        return;
    }
    let i = shape.count as usize;
    let cx = x.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let cy = y.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    shape.vertices[i] = (cx, cy);
    shape.count += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ot1_decodes_enough_vertices() {
        let s = decode_outline(OT1);
        assert!(s.count > 30, "got {}", s.count);
        assert!((s.count as usize) <= SHAPE_VERTICES_MAX);
    }

    #[test]
    fn ot2_decodes_enough_vertices() {
        let s = decode_outline(OT2);
        assert!(s.count > 20, "got {}", s.count);
        assert!((s.count as usize) <= SHAPE_VERTICES_MAX);
    }

    #[test]
    fn mirror_produces_x_symmetry() {
        let s = decode_outline(OT1);
        let n = s.count as usize;
        let pts = &s.vertices[..n];
        let min_x = pts.iter().map(|p| p.0).min().unwrap();
        let max_x = pts.iter().map(|p| p.0).max().unwrap();
        assert!((min_x + max_x).abs() <= 4, "min={}, max={}", min_x, max_x);
    }

    #[test]
    fn all_decoded_opcodes_are_valid() {
        let mut buf = [0u8; 256];
        let n = decode_opcodes(OT1, &mut buf);
        for &op in &buf[..n] {
            assert!(op <= 6, "invalid opcode {}", op);
        }
    }
}
