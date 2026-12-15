use super::{Canvas, Rect, View3D};

pub(super) type Point = [f64; 3];

#[derive(Clone, Copy)]
struct Vertex {
    x: f64,
    y: f64,
    near: f64,
}

pub(super) struct Camera {
    center: Point,
    right: Point,
    up: Point,
    away: Point,
    inverse_distance: f64,
    scale: f64,
    ox: f64,
    oy: f64,
}

impl Camera {
    pub(super) fn fit(view: &View3D, size: Point, screen: &Rect) -> Self {
        let (sx, cx) = view.rot_x.clamp(-90.0, 90.0).to_radians().sin_cos();
        let (sy, cy) = view.rot_y.rem_euclid(360.0).to_radians().sin_cos();
        let center = size.map(|v| v * 0.5);
        let radius = center[0].hypot(center[1]).hypot(center[2]);
        let (right, up, away, inverse_distance) = if view.right_angle_axes {
            let rise = sx * cy.abs();
            // 直角轴是斜投影，正面两轴始终与屏幕边平行。
            ([1.0, 0.0, sy], [0.0, 1.0, rise], [-sy, -rise, 1.0], 0.0)
        } else {
            // 用包围球确定视距，避免最近的角越过相机。视场映射仍待原生逐项对照。
            let half_fov = (view.perspective.clamp(0.0, 240.0) * 0.25).to_radians();
            (
                [cy, 0.0, sy],
                [-sx * sy, cx, sx * cy],
                [-cx * sy, -sx, cx * cy],
                half_fov.sin() / radius,
            )
        };
        let mut camera = Self {
            center,
            right,
            up,
            away,
            inverse_distance,
            scale: 1.0,
            ox: 0.0,
            oy: 0.0,
        };
        let [w, h, d] = size;
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for x in [0.0, w] {
            for y in [0.0, h] {
                for z in [0.0, d] {
                    let v = camera.vertex([x, y, z]);
                    l = l.min(v.x);
                    t = t.min(v.y);
                    r = r.max(v.x);
                    b = b.max(v.y);
                }
            }
        }
        camera.scale =
            (screen.w / (r - l).max(f64::EPSILON)).min(screen.h / (b - t).max(f64::EPSILON));
        camera.ox = screen.x + (screen.w - (l + r) * camera.scale) * 0.5;
        camera.oy = screen.y + (screen.h - (t + b) * camera.scale) * 0.5;
        camera
    }

    fn vertex(&self, p: Point) -> Vertex {
        let q = std::array::from_fn(|i| p[i] - self.center[i]);
        let d = dot(self.away, q);
        let f = (1.0 + d * self.inverse_distance).recip();
        Vertex {
            x: self.ox + dot(self.right, q) * f * self.scale,
            y: self.oy - dot(self.up, q) * f * self.scale,
            // 透视下在屏幕空间插值的是相机距离的倒数，不是模型的 Z 值。
            near: if self.inverse_distance > 0.0 { f } else { -d },
        }
    }

    pub(super) fn project(&self, p: Point) -> (f64, f64) {
        let v = self.vertex(p);
        (v.x, v.y)
    }

    pub(super) fn far_side(&self, dimension: usize, length: f64) -> f64 {
        if self.away[dimension] > 1e-12 {
            length
        } else {
            0.0
        }
    }
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) struct Mesh<'a> {
    pub(super) camera: &'a Camera,
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    near: Vec<f32>,
}

impl<'a> Mesh<'a> {
    pub(super) fn new(camera: &'a Camera, rect: &Rect, canvas: &Canvas) -> Self {
        let left = (rect.x.floor() as usize).min(canvas.w as usize);
        let top = (rect.y.floor() as usize).min(canvas.h as usize);
        let right = ((rect.x + rect.w).ceil() as usize).clamp(left, canvas.w as usize);
        let bottom = ((rect.y + rect.h).ceil() as usize).clamp(top, canvas.h as usize);
        Self {
            camera,
            left,
            top,
            right,
            bottom,
            near: vec![f32::NEG_INFINITY; (right - left) * (bottom - top)],
        }
    }

    pub(super) fn quad(
        &mut self,
        canvas: &mut Canvas,
        points: [Point; 4],
        color: [u8; 3],
        two_sided: bool,
    ) {
        let [a, b, c, d] = points.map(|p| self.camera.vertex(p));
        if two_sided && edge(a, b, c.x, c.y).abs() + edge(a, c, d.x, d.y).abs() < 1e-8 {
            // 色带侧对相机时仍保留细线，并参与同一深度测试。
            self.segment(canvas, a, b, color);
            self.segment(canvas, d, c, color);
            return;
        }
        self.triangle(canvas, [a, b, c], color, two_sided);
        self.triangle(canvas, [a, c, d], color, two_sided);
    }

    fn segment(&mut self, canvas: &mut Canvas, a: Vertex, b: Vertex, color: [u8; 3]) {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let x = (a.x + t * dx).floor() as isize;
            let y = (a.y + t * dy).floor() as isize;
            if x >= self.left as isize
                && x < self.right as isize
                && y >= self.top as isize
                && y < self.bottom as isize
            {
                self.pixel(
                    canvas,
                    x as usize,
                    y as usize,
                    (a.near + t * (b.near - a.near)) as f32,
                    color,
                );
            }
        }
    }

    fn triangle(
        &mut self,
        canvas: &mut Canvas,
        [a, b, c]: [Vertex; 3],
        color: [u8; 3],
        two_sided: bool,
    ) {
        let area = edge(a, b, c.x, c.y);
        if area.abs() < 1e-9 || (!two_sided && area > 0.0) {
            return;
        }
        let x0 = (a.x.min(b.x).min(c.x).floor() as usize).clamp(self.left, self.right);
        let x1 = (a.x.max(b.x).max(c.x).ceil() as usize).clamp(self.left, self.right);
        let y0 = (a.y.min(b.y).min(c.y).floor() as usize).clamp(self.top, self.bottom);
        let y1 = (a.y.max(b.y).max(c.y).ceil() as usize).clamp(self.top, self.bottom);
        for y in y0..y1 {
            for x in x0..x1 {
                let px = x as f64 + 0.5;
                let py = y as f64 + 0.5;
                let u = edge(b, c, px, py) / area;
                let v = edge(c, a, px, py) / area;
                let w = 1.0 - u - v;
                if u >= -1e-9 && v >= -1e-9 && w >= -1e-9 {
                    let near = (u * a.near + v * b.near + w * c.near) as f32;
                    self.pixel(canvas, x, y, near, color);
                }
            }
        }
    }

    fn pixel(&mut self, canvas: &mut Canvas, x: usize, y: usize, near: f32, color: [u8; 3]) {
        let i = (y - self.top) * (self.right - self.left) + x - self.left;
        if near > self.near[i] {
            self.near[i] = near;
            canvas.blend(x as i32, y as i32, color, 255);
        }
    }
}

fn edge(a: Vertex, b: Vertex, x: f64, y: f64) -> f64 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect {
            x: 10.0,
            y: 20.0,
            w: 400.0,
            h: 230.0,
        }
    }

    #[test]
    fn perspective_zero_keeps_both_rotations_and_front_axis_angles() {
        let mut view = View3D {
            right_angle_axes: false,
            perspective: 0.0,
            ..View3D::default()
        };
        for (rx, ry, expected_x, expected_z) in [
            (0.0, 0.0, 0.0, None),
            (15.0, 20.0, 5.38, Some(35.42)),
            (30.0, 20.0, 10.31, Some(53.95)),
            (15.0, 45.0, 14.51, Some(14.51)),
        ] {
            view.rot_x = rx;
            view.rot_y = ry;
            let cam = Camera::fit(&view, [4.0, 2.0, 1.0], &rect());
            let o = cam.project([0.0; 3]);
            let x = cam.project([4.0, 0.0, 0.0]);
            let y = cam.project([0.0, 2.0, 0.0]);
            let z = cam.project([0.0, 0.0, 1.0]);
            assert!((y.0 - o.0).abs() < 1e-9 && y.1 < o.1);
            assert!(((x.1 - o.1).atan2(x.0 - o.0).to_degrees() - expected_x).abs() < 0.02);
            if let Some(expected_z) = expected_z {
                assert!(((o.1 - z.1).atan2(z.0 - o.0).to_degrees() - expected_z).abs() < 0.02);
            } else {
                assert_eq!(z, o);
            }
        }
    }

    #[test]
    fn right_angle_axes_ignore_perspective_and_mirror_the_depth_direction() {
        let mut view = View3D {
            rot_x: 15.0,
            rot_y: 35.0,
            perspective: 0.0,
            ..View3D::default()
        };
        let size = [4.0, 2.0, 1.0];
        let cam = Camera::fit(&view, size, &rect());
        view.perspective = 60.0;
        let other = Camera::fit(&view, size, &rect());
        let o = cam.project([0.0; 3]);
        assert_eq!(o, other.project([0.0; 3]));
        assert_eq!(cam.project([4.0, 0.0, 0.0]).1, o.1);
        assert_eq!(cam.project([0.0, 2.0, 0.0]).0, o.0);
        assert!(cam.project([0.0, 0.0, 1.0]).0 > o.0);
        view.rot_y = 325.0;
        let mirrored = Camera::fit(&view, size, &rect());
        assert!(mirrored.project([0.0, 0.0, 1.0]).0 < mirrored.project([0.0; 3]).0);
        assert_ne!(cam.far_side(0, 4.0), mirrored.far_side(0, 4.0));
    }

    #[test]
    fn fitted_perspective_keeps_all_corners_and_front_edges_are_larger() {
        let view = View3D {
            rot_x: 20.0,
            rot_y: 30.0,
            right_angle_axes: false,
            perspective: 60.0,
            ..View3D::default()
        };
        let rect = rect();
        let size = [4.0, 3.0, 2.0];
        let cam = Camera::fit(&view, size, &rect);
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        for x in [0.0, size[0]] {
            for y in [0.0, size[1]] {
                for z in [0.0, size[2]] {
                    let (x, y) = cam.project([x, y, z]);
                    assert!(x >= rect.x - 1e-9 && x <= rect.x + rect.w + 1e-9);
                    assert!(y >= rect.y - 1e-9 && y <= rect.y + rect.h + 1e-9);
                    xmin = xmin.min(x);
                    xmax = xmax.max(x);
                    ymin = ymin.min(y);
                    ymax = ymax.max(y);
                }
            }
        }
        let span = |z| {
            let a = cam.project([0.0, 0.0, z]);
            let b = cam.project([size[0], 0.0, z]);
            (b.0 - a.0).hypot(b.1 - a.1)
        };
        assert!(span(0.0) > span(size[2]));
        assert!(((xmax - xmin) - rect.w).abs() < 1e-9 || ((ymax - ymin) - rect.h).abs() < 1e-9);
    }

    #[test]
    fn overlapping_faces_are_independent_of_draw_order() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 64.0,
            h: 64.0,
        };
        let view = View3D {
            right_angle_axes: false,
            perspective: 40.0,
            ..View3D::default()
        };
        let camera = Camera::fit(&view, [10.0, 10.0, 10.0], &rect);
        let frame = |reverse| {
            let mut canvas = Canvas::new(64, 64);
            let mut mesh = Mesh::new(&camera, &rect, &canvas);
            let draw = |mesh: &mut Mesh<'_>, canvas: &mut Canvas, z, color| {
                mesh.quad(
                    canvas,
                    [[1.0, 1.0, z], [9.0, 1.0, z], [9.0, 9.0, z], [1.0, 9.0, z]],
                    color,
                    false,
                );
            };
            if reverse {
                draw(&mut mesh, &mut canvas, 1.0, [255, 0, 0]);
                draw(&mut mesh, &mut canvas, 8.0, [0, 0, 255]);
            } else {
                draw(&mut mesh, &mut canvas, 8.0, [0, 0, 255]);
                draw(&mut mesh, &mut canvas, 1.0, [255, 0, 0]);
            }
            canvas.px
        };
        let a = frame(false);
        assert_eq!(a, frame(true));
        assert_eq!(&a[(32 * 64 + 32) * 3..][..3], &[255, 0, 0]);
    }

    #[test]
    fn edge_on_ribbon_still_draws_a_thin_line() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 64.0,
            h: 64.0,
        };
        let camera = Camera::fit(&View3D::default(), [10.0, 10.0, 10.0], &rect);
        let mut canvas = Canvas::new(64, 64);
        let mut mesh = Mesh::new(&camera, &rect, &canvas);
        let red = [255, 0, 0];
        mesh.quad(
            &mut canvas,
            [
                [1.0, 5.0, 1.0],
                [9.0, 5.0, 1.0],
                [9.0, 5.0, 6.0],
                [1.0, 5.0, 6.0],
            ],
            red,
            true,
        );
        let colored = canvas
            .px
            .chunks_exact(3)
            .filter(|pixel| *pixel == red)
            .count();
        assert!((45..=55).contains(&colored));
    }
}
