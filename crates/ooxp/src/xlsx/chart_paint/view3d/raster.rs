use super::{coverage, Canvas, Rect};

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) near: f64,
}

pub(super) fn edge(a: Vertex, b: Vertex, x: f64, y: f64) -> f64 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

enum Shape {
    Triangle([Vertex; 3], f64),
    Line(Vertex, Vertex, f64),
}

struct Primitive {
    shape: Shape,
    bounds: [usize; 4],
    color: [u8; 3],
}

impl Primitive {
    fn depth_at(&self, x: f64, y: f64) -> Option<f64> {
        match self.shape {
            Shape::Triangle([a, b, c], inverse_area) => {
                let u = edge(b, c, x, y) * inverse_area;
                let v = edge(c, a, x, y) * inverse_area;
                let w = 1.0 - u - v;
                (u >= -1e-10 && v >= -1e-10 && w >= -1e-10)
                    .then_some(a.near + v * (b.near - a.near) + w * (c.near - a.near))
            }
            Shape::Line(a, b, radius) => {
                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    (((x - a.x) * dx + (y - a.y) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (u, v) = (x - a.x - t * dx, y - a.y - t * dy);
                (u * u + v * v <= radius * radius).then_some(a.near + t * (b.near - a.near))
            }
        }
    }
}

pub(super) struct Raster {
    rect: [usize; 4],
    primitives: Vec<Primitive>,
}

impl Raster {
    pub(super) fn new(rect: &Rect, canvas: &Canvas) -> Self {
        Self {
            rect: coverage::bounds(canvas, rect),
            primitives: Vec::new(),
        }
    }

    fn push(&mut self, shape: Shape, points: &[Vertex], pad: f64, color: [u8; 3]) {
        let [l, t, r, b] = self.rect;
        let (mut x0, mut y0, mut x1, mut y1) = (points[0].x, points[0].y, points[0].x, points[0].y);
        for p in points {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let bounds = [
            ((x0 - pad).floor() as usize).clamp(l, r),
            ((y0 - pad).floor() as usize).clamp(t, b),
            ((x1 + pad).ceil() as usize).clamp(l, r),
            ((y1 + pad).ceil() as usize).clamp(t, b),
        ];
        if bounds[0] < bounds[2] && bounds[1] < bounds[3] {
            self.primitives.push(Primitive {
                shape,
                bounds,
                color,
            });
        }
    }

    pub(super) fn triangle(&mut self, points: [Vertex; 3], color: [u8; 3], two_sided: bool) {
        let [a, b, c] = points;
        let area = edge(a, b, c.x, c.y);
        if area.abs() >= 1e-9 && (two_sided || area < 0.0) {
            self.push(Shape::Triangle(points, area.recip()), &points, 0.0, color);
        }
    }

    pub(super) fn line(&mut self, a: Vertex, b: Vertex, width: f64, color: [u8; 3]) {
        self.push(Shape::Line(a, b, width * 0.5), &[a, b], width * 0.5, color);
    }

    pub(super) fn resolve(mut self, canvas: &mut Canvas) {
        const ROWS: usize = 16;
        let [left, top, right, bottom] = self.rect;
        let width = right - left;
        if self.primitives.is_empty() {
            return;
        }
        // 每个子采样独立比较深度；共边的两个面合起来覆盖像素，不让底色从接缝漏出。
        // 仅保留一条绘图区带的颜色和深度，不放大整张图，也不重绘文字。
        self.primitives.sort_by_key(|p| p.bounds[1]);
        let mut active: Vec<&Primitive> = Vec::new();
        let mut pending = self.primitives.iter().peekable();
        let mut depth = vec![[f64::NEG_INFINITY; 4]; width * ROWS];
        let mut colors = vec![[None; 4]; width * ROWS];
        for y in (top..bottom).step_by(ROWS) {
            let end = (y + ROWS).min(bottom);
            active.retain(|p| p.bounds[3] > y);
            while let Some(p) = pending.next_if(|p| p.bounds[1] < end) {
                active.push(p);
            }
            if active.is_empty() {
                continue;
            }
            depth.fill([f64::NEG_INFINITY; 4]);
            colors.fill([None; 4]);
            for p in &active {
                let [x0, y0, x1, y1] = p.bounds;
                for py in y.max(y0)..end.min(y1) {
                    for px in x0..x1 {
                        let i = (py - y) * width + px - left;
                        for (s, (dx, dy)) in coverage::OFFSETS.into_iter().enumerate() {
                            let Some(z) = p.depth_at(px as f64 + dx, py as f64 + dy) else {
                                continue;
                            };
                            if z > depth[i][s] {
                                depth[i][s] = z;
                                colors[i][s] = Some(p.color);
                            }
                        }
                    }
                }
            }
            for py in y..end {
                for px in left..right {
                    coverage::pixel(canvas, px, py, colors[(py - y) * width + px - left]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_diagonal_keeps_full_coverage_but_silhouette_is_smoothed() {
        let mut canvas = Canvas::new(9, 9);
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 9.0,
            h: 9.0,
        };
        let mut raster = Raster::new(&rect, &canvas);
        let p = |x, y| Vertex { x, y, near: 1.0 };
        let [a, b, c, d] = [p(0.5, 0.5), p(7.5, 0.5), p(7.5, 7.5), p(0.5, 7.5)];
        raster.triangle([a, b, c], [0, 0, 0], true);
        raster.triangle([a, c, d], [0, 0, 0], true);
        raster.resolve(&mut canvas);
        let channel = |x: usize, y: usize| canvas.px[(y * 9 + x) * 3];
        for i in 1..7 {
            assert_eq!(channel(i, i), 0);
        }
        assert_eq!(channel(4, 0), 127);
        assert_eq!(channel(8, 8), 255);
    }
}
