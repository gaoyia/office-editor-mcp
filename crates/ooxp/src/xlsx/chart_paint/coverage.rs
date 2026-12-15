use super::{Canvas, Rect};

pub(super) const OFFSETS: [(f64, f64); 4] =
    [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];

pub(super) fn bounds(canvas: &Canvas, rect: &Rect) -> [usize; 4] {
    let left = (rect.x.floor() as usize).min(canvas.w as usize);
    let top = (rect.y.floor() as usize).min(canvas.h as usize);
    let right = ((rect.x + rect.w).ceil() as usize).clamp(left, canvas.w as usize);
    let bottom = ((rect.y + rect.h).ceil() as usize).clamp(top, canvas.h as usize);
    [left, top, right, bottom]
}

pub(super) fn pixel(canvas: &mut Canvas, x: usize, y: usize, samples: [Option<[u8; 3]>; 4]) {
    let mut count = 0;
    let mut sum = [0u16; 3];
    for rgb in samples.into_iter().flatten() {
        count += 1;
        for (sum, c) in sum.iter_mut().zip(rgb) {
            *sum += u16::from(c);
        }
    }
    if count > 0 {
        let rgb = sum.map(|c| ((c + count / 2) / count) as u8);
        canvas.blend(x as i32, y as i32, rgb, ((count * 255 + 2) / 4) as u8);
    }
}

pub(super) fn paint(
    canvas: &mut Canvas,
    rect: &Rect,
    mut sample: impl FnMut(f64, f64) -> Option<[u8; 3]>,
) {
    let [left, top, right, bottom] = bounds(canvas, rect);
    for y in top..bottom {
        for x in left..right {
            pixel(
                canvas,
                x,
                y,
                OFFSETS.map(|(dx, dy)| sample(x as f64 + dx, y as f64 + dy)),
            );
        }
    }
}
