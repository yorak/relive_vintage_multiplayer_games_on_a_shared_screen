//! Centres the picture on the window, as large as fits, on black.
//!
//! minifb 0.28's `AspectRatioStretch` scales correctly but computes its
//! centring offset in unsigned arithmetic, which always yields 0 on Unix: the
//! picture ends up at the left edge. So minifb gets a frame that already has
//! the size of the window, and only copies it.

use minifb::Window;

pub struct Letterbox {
    width: usize,
    height: usize,
    frame: Vec<u32>,
    /// Window size `frame` was made for; its bars stay black.
    frame_size: (usize, usize),
    /// Source column of every playfield column.
    columns: Vec<usize>,
}

impl Letterbox {
    /// For pictures of `width` × `height` pixels.
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, frame: Vec::new(), frame_size: (0, 0), columns: Vec::new() }
    }

    pub fn present(&mut self, window: &mut Window, picture: &[u32]) -> minifb::Result<()> {
        let (width, height) = window.get_size();
        if (width, height) == (self.width, self.height) || width == 0 || height == 0 {
            return window.update_with_buffer(picture, self.width, self.height);
        }
        self.compose(picture, width, height);
        window.update_with_buffer(&self.frame, width, height)
    }

    fn compose(&mut self, picture: &[u32], width: usize, height: usize) {
        // Largest size with the picture's proportions that fits.
        let (fit_width, fit_height) = if width * self.height >= height * self.width {
            (height * self.width / self.height, height)
        } else {
            (width, width * self.height / self.width)
        };
        let (left, top) = ((width - fit_width) / 2, (height - fit_height) / 2);

        if self.frame_size != (width, height) {
            self.frame.clear();
            self.frame.resize(width * height, 0);
            self.frame_size = (width, height);
            self.columns = (0..fit_width).map(|x| x * self.width / fit_width).collect();
        }
        let mut previous = None;
        for y in 0..fit_height {
            let source_y = y * self.height / fit_height;
            let start = (top + y) * width + left;
            if previous == Some(source_y) {
                self.frame.copy_within(start - width..start - width + fit_width, start);
                continue;
            }
            previous = Some(source_y);
            let source = &picture[source_y * self.width..][..self.width];
            let row = &mut self.frame[start..start + fit_width];
            for (pixel, &x) in row.iter_mut().zip(&self.columns) {
                *pixel = source[x];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// First and last lit column and row of a white picture on the window.
    fn lit_area(width: usize, height: usize) -> (usize, usize, usize, usize) {
        let mut letterbox = Letterbox::new(960, 960);
        letterbox.compose(&vec![0xFF_FFFF; 960 * 960], width, height);
        assert_eq!(letterbox.frame.len(), width * height);
        let lit = |x: usize, y: usize| letterbox.frame[y * width + x] != 0;
        let columns: Vec<_> = (0..width).filter(|x| lit(*x, height / 2)).collect();
        let rows: Vec<_> = (0..height).filter(|y| lit(width / 2, *y)).collect();
        (columns[0], *columns.last().unwrap(), rows[0], *rows.last().unwrap())
    }

    #[test]
    fn picture_is_square_and_centred() {
        assert_eq!(lit_area(1920, 1080), (420, 1499, 0, 1079));
        assert_eq!(lit_area(1280, 1024), (128, 1151, 0, 1023));
        assert_eq!(lit_area(1080, 1920), (0, 1079, 420, 1499));
        assert_eq!(lit_area(640, 480), (80, 559, 0, 479));
    }

    #[test]
    fn corners_of_the_picture_stay_in_the_corners() {
        let mut letterbox = Letterbox::new(2, 2);
        letterbox.compose(&[1, 2, 3, 4], 6, 4);
        assert_eq!(letterbox.frame, [
            0, 1, 1, 2, 2, 0,
            0, 1, 1, 2, 2, 0,
            0, 3, 3, 4, 4, 0,
            0, 3, 3, 4, 4, 0,
        ]);
    }
}
