/// Office 16.0 两档渐变里，第二档在线性光下的份额。
/// 黑到白、高 720 的导出在四分之一、一半、四分之三处是 105、186、238。
/// 份额由这些字节按伽马 2.2 反推，并收成 `w(1 - t) = 1 - w(t)`。
const GRAD_WEIGHT: [f64; 17] = [
    0.0, 0.0180, 0.0444, 0.0856, 0.1414, 0.2132, 0.2982, 0.3969, 0.5, 0.6031, 0.7018, 0.7868,
    0.8586, 0.9144, 0.9556, 0.9820, 1.0,
];

fn fill_gradient(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    grad: LinearGrad,
) {
    for row in 0..h {
        let py = y + row;
        if py < 0 || py >= height as i32 {
            continue;
        }
        for col in 0..w {
            let px = x + col;
            if px < 0 || px >= width as i32 {
                continue;
            }
            if grad_is_translucent(&grad) {
                let (color, alpha) = grad_at_f(&grad, col, row, w, h);
                blend_f(rgb, width, height, px, py, color, alpha);
            } else {
                let (color, alpha) = grad_at(&grad, col, row, w, h);
                blend(rgb, width, height, px, py, color, alpha);
            }
        }
    }
}

fn grad_along_ex(
    grad: &LinearGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> f64 {
    if w <= 0 || h <= 0 {
        return 0.0;
    }
    if let Some(path) = grad.path {
        return path_grad_along_ex(path, col, row, w, h, outline);
    }
    let turn = grad.ang.rem_euclid(FULL_TURN);
    if turn % RIGHT_ANGLE == 0 {
        let quarter = turn / RIGHT_ANGLE;
        return match quarter {
            1 => (f64::from(row) + 0.5) / f64::from(h),
            2 => (f64::from(w - 1 - col) + 0.5) / f64::from(w),
            3 => (f64::from(h - 1 - row) + 0.5) / f64::from(h),
            _ => (f64::from(col) + 0.5) / f64::from(w),
        };
    }
    let theta = (turn as f64) * std::f64::consts::PI / (FULL_TURN as f64 / 2.0);
    let (cos, sin) = (theta.cos(), theta.sin());
    let x = f64::from(col) + 0.5;
    let y = f64::from(row) + 0.5;
    let wf = f64::from(w);
    let hf = f64::from(h);
    let proj = x * cos + y * sin;
    let min = wf * cos.min(0.0) + hf * sin.min(0.0);
    let max = wf * cos.max(0.0) + hf * sin.max(0.0);
    let span = max - min;
    if span.abs() < f64::EPSILON {
        0.0
    } else {
        ((proj - min) / span).clamp(0.0, 1.0)
    }
}

fn path_grad_along_ex(
    path: PathGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> f64 {
    let x = f64::from(col) + 0.5;
    let y = f64::from(row) + 0.5;
    let wf = f64::from(w);
    let hf = f64::from(h);
    let l0 = wf * path.l as f64 / 100_000.0;
    let t0 = hf * path.t as f64 / 100_000.0;
    let r0 = wf * (1.0 - path.r as f64 / 100_000.0);
    let b0 = hf * (1.0 - path.b as f64 / 100_000.0);
    let (fl, fr) = if l0 <= r0 { (l0, r0) } else { (r0, l0) };
    let (ft, fb) = if t0 <= b0 { (t0, b0) } else { (b0, t0) };
    match path.kind {
        PathKind::Circle => circle_path_t(x, y, wf, hf, fl, ft, fr, fb),
        PathKind::Rect => rect_path_t(x, y, wf, hf, fl, ft, fr, fb),
        PathKind::Shape => {
            if let Some(rings) = outline {
                if !rings.is_empty() {
                    return shape_path_t(x, y, fl, ft, fr, fb, rings);
                }
            }
            rect_path_t(x, y, wf, hf, fl, ft, fr, fb)
        }
    }
}

/// `path=circle`：从焦点（`fillToRect` 上最近的点）沿射线量到形状框外接圆。
/// 对中心焦点等于到最远角的距离归一化，与 PowerPoint 16 的 From Center 一致。
fn circle_path_t(x: f64, y: f64, w: f64, h: f64, fl: f64, ft: f64, fr: f64, fb: f64) -> f64 {
    if x >= fl && x <= fr && y >= ft && y <= fb {
        return 0.0;
    }
    let fx = x.clamp(fl, fr);
    let fy = y.clamp(ft, fb);
    let dx = x - fx;
    let dy = y - fy;
    let dist = dx.hypot(dy);
    if dist < 1e-12 {
        return 0.0;
    }
    let cx = w / 2.0;
    let cy = h / 2.0;
    let radius = (w / 2.0).hypot(h / 2.0);
    if radius < 1e-12 {
        return 0.0;
    }
    let vx = dx / dist;
    let vy = dy / dist;
    let ox = fx - cx;
    let oy = fy - cy;
    let b = 2.0 * (ox * vx + oy * vy);
    let c = ox * ox + oy * oy - radius * radius;
    let disc = b * b - 4.0 * c;
    if disc < 0.0 {
        return 1.0;
    }
    let root = disc.sqrt();
    let s1 = (-b - root) / 2.0;
    let s2 = (-b + root) / 2.0;
    let s = if s2 > 1e-12 {
        s2
    } else if s1 > 1e-12 {
        s1
    } else {
        return 1.0;
    };
    (dist / s).clamp(0.0, 1.0)
}

/// `path=rect`：焦点矩形线性扩展到形状框，取四个方向里最大的 t。
fn rect_path_t(x: f64, y: f64, w: f64, h: f64, fl: f64, ft: f64, fr: f64, fb: f64) -> f64 {
    if x >= fl && x <= fr && y >= ft && y <= fb {
        return 0.0;
    }
    let t = edge_path_t(x, fl, 0.0)
        .max(edge_path_t(x, fr, w))
        .max(edge_path_t(y, ft, 0.0))
        .max(edge_path_t(y, fb, h));
    t.clamp(0.0, 1.0)
}

fn edge_path_t(point: f64, focus: f64, outer: f64) -> f64 {
    let denom = outer - focus;
    if denom.abs() < 1e-12 {
        0.0
    } else {
        ((point - focus) / denom).max(0.0)
    }
}

fn path_is_shape(grad: Option<&LinearGrad>) -> bool {
    matches!(
        grad.and_then(|grad| grad.path).map(|path| path.kind),
        Some(PathKind::Shape)
    )
}

fn shape_path_local_rings(
    grad: &LinearGrad,
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Option<Vec<Vec<(f64, f64)>>> {
    if !matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
        return None;
    }
    Some(world_rings_to_local(
        rings, box_x, box_y, box_w, box_h, ang, flip_h, flip_v,
    ))
}

fn world_rings_to_local(
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Vec<Vec<(f64, f64)>> {
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|&(wx, wy)| {
                    let (lx, ly) = world_to_local(wx, wy, cx, cy, ang, flip_h, flip_v);
                    (lx - box_x, ly - box_y)
                })
                .collect()
        })
        .collect()
}

fn rect_local_ring(w: f64, h: f64) -> Vec<(f64, f64)> {
    vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
}

fn ellipse_local_ring(w: f64, h: f64) -> Vec<(f64, f64)> {
    const N: usize = 96;
    let rx = w / 2.0;
    let ry = h / 2.0;
    (0..N)
        .map(|i| {
            let ang = std::f64::consts::TAU * i as f64 / N as f64;
            (rx + rx * ang.cos(), ry + ry * ang.sin())
        })
        .collect()
}

fn round_local_ring(w: f64, h: f64, radius: f64) -> Vec<(f64, f64)> {
    let r = radius.clamp(0.0, w.min(h) / 2.0);
    if r <= 0.0 {
        return rect_local_ring(w, h);
    }
    const Q: usize = 8;
    let mut pts = Vec::with_capacity(Q * 4);
    let corners = [
        (w - r, r, -std::f64::consts::FRAC_PI_2, 0.0),
        (w - r, h - r, 0.0, std::f64::consts::FRAC_PI_2),
        (r, h - r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI),
        (r, r, std::f64::consts::PI, 1.5 * std::f64::consts::PI),
    ];
    for (cx, cy, start, end) in corners {
        for i in 0..=Q {
            let t = start + (end - start) * i as f64 / Q as f64;
            pts.push((cx + r * t.cos(), cy + r * t.sin()));
        }
    }
    pts
}

fn shape_ellipse_outline(grad: &LinearGrad, w: i32, h: i32) -> Option<Vec<Vec<(f64, f64)>>> {
    if !matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
        return None;
    }
    Some(vec![ellipse_local_ring(f64::from(w), f64::from(h))])
}

fn shape_round_outline(
    grad: &LinearGrad,
    w: i32,
    h: i32,
    radius: f64,
) -> Option<Vec<Vec<(f64, f64)>>> {
    if !matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
        return None;
    }
    Some(vec![round_local_ring(f64::from(w), f64::from(h), radius)])
}

/// `path=shape`：从焦点（`fillToRect` 上最近的点）沿射线量到形状轮廓。
/// 焦点矩形内部为 0；沿该射线取不小于样本点的最近交点做归一化。
fn shape_path_t(
    x: f64,
    y: f64,
    fl: f64,
    ft: f64,
    fr: f64,
    fb: f64,
    rings: &[Vec<(f64, f64)>],
) -> f64 {
    if x >= fl && x <= fr && y >= ft && y <= fb {
        return 0.0;
    }
    let fx = x.clamp(fl, fr);
    let fy = y.clamp(ft, fb);
    let dx = x - fx;
    let dy = y - fy;
    if dx.hypot(dy) < 1e-12 {
        return 0.0;
    }
    let mut hit: Option<f64> = None;
    for ring in rings {
        let n = ring.len();
        if n < 2 {
            continue;
        }
        for i in 0..n {
            let (ax, ay) = ring[i];
            let (bx, by) = ring[(i + 1) % n];
            if let Some(s) = ray_segment_s(fx, fy, dx, dy, ax, ay, bx, by) {
                if s >= 1.0 - 1e-6 {
                    hit = Some(hit.map_or(s, |cur| cur.min(s)));
                }
            }
        }
    }
    match hit {
        Some(s) if s > 1e-12 => (1.0 / s).clamp(0.0, 1.0),
        _ => 1.0,
    }
}

fn ray_segment_s(
    fx: f64,
    fy: f64,
    dx: f64,
    dy: f64,
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
) -> Option<f64> {
    let ex = bx - ax;
    let ey = by - ay;
    let det = dx * ey - dy * ex;
    if det.abs() < 1e-12 {
        return None;
    }
    let sx = ax - fx;
    let sy = ay - fy;
    let s = (sx * ey - sy * ex) / det;
    let u = (sx * dy - sy * dx) / det;
    if s > 1e-12 && (0.0..=1.0).contains(&u) {
        Some(s)
    } else {
        None
    }
}

fn grad_is_translucent(grad: &LinearGrad) -> bool {
    if grad.stops.len() >= 2 {
        return grad.stops.iter().any(|(_, stop)| stop.alpha < 255);
    }
    grad.start.alpha < 255 || grad.end.alpha < 255
}

fn stop_along(grad: &LinearGrad, along: f64) -> (GradStop, GradStop, f64) {
    if grad.stops.len() < 2 {
        return (grad.start, grad.end, along.clamp(0.0, 1.0));
    }
    let pos = along * 100_000.0;
    let n = grad.stops.len();
    if pos <= grad.stops[0].0 as f64 {
        return (grad.stops[0].1, grad.stops[0].1, 0.0);
    }
    if pos >= grad.stops[n - 1].0 as f64 {
        return (grad.stops[n - 1].1, grad.stops[n - 1].1, 0.0);
    }
    for i in 0..n - 1 {
        let a = grad.stops[i].0 as f64;
        let b = grad.stops[i + 1].0 as f64;
        if pos <= b {
            let span = b - a;
            let t = if span <= 0.0 {
                0.0
            } else {
                ((pos - a) / span).clamp(0.0, 1.0)
            };
            return (grad.stops[i].1, grad.stops[i + 1].1, t);
        }
    }
    (grad.stops[n - 1].1, grad.stops[n - 1].1, 0.0)
}

fn grad_at(grad: &LinearGrad, col: i32, row: i32, w: i32, h: i32) -> ([u8; 3], u8) {
    grad_at_ex(grad, col, row, w, h, None)
}

fn grad_at_ex(
    grad: &LinearGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> ([u8; 3], u8) {
    if w <= 0 || h <= 0 {
        return (grad.start.color, grad.start.alpha);
    }
    let along = grad_along_ex(grad, col, row, w, h, outline);
    let (a, b, t) = stop_along(grad, along);
    if grad_is_translucent(grad) {
        let color = [
            srgb_mix(a.color[0], b.color[0], t),
            srgb_mix(a.color[1], b.color[1], t),
            srgb_mix(a.color[2], b.color[2], t),
        ];
        let alpha = mix_alpha(a.alpha, b.alpha, t);
        return (color, alpha);
    }
    let share = grad_weight(t);
    let color = [
        gamma_mix(a.color[0], b.color[0], share),
        gamma_mix(a.color[1], b.color[1], share),
        gamma_mix(a.color[2], b.color[2], share),
    ];
    let alpha = mix_alpha(a.alpha, b.alpha, share);
    (color, alpha)
}

/// 半透明两色渐变在 sRGB 里按像素中心线性插值，alpha 也按同一 t，不走不透明的伽马权重。
fn grad_at_f(grad: &LinearGrad, col: i32, row: i32, w: i32, h: i32) -> ([f64; 3], f64) {
    grad_at_f_ex(grad, col, row, w, h, None)
}

fn grad_at_f_ex(
    grad: &LinearGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> ([f64; 3], f64) {
    if w <= 0 || h <= 0 {
        return (
            [
                f64::from(grad.start.color[0]),
                f64::from(grad.start.color[1]),
                f64::from(grad.start.color[2]),
            ],
            f64::from(grad.start.alpha) / 255.0,
        );
    }
    let along = grad_along_ex(grad, col, row, w, h, outline);
    let (a, b, t) = stop_along(grad, along);
    let color = [
        srgb_mix_f(a.color[0], b.color[0], t),
        srgb_mix_f(a.color[1], b.color[1], t),
        srgb_mix_f(a.color[2], b.color[2], t),
    ];
    let alpha = (f64::from(a.alpha) + (f64::from(b.alpha) - f64::from(a.alpha)) * t) / 255.0;
    (color, alpha)
}

fn grad_at_px(
    grad: &LinearGrad,
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> ([u8; 3], u8) {
    grad_at_px_ex(grad, px, py, x, y, w, h, None)
}

fn grad_at_px_ex(
    grad: &LinearGrad,
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> ([u8; 3], u8) {
    grad_at_ex(grad, px - x, py - y, w, h, outline)
}

fn mix_alpha(start: u8, end: u8, share: f64) -> u8 {
    let value = f64::from(start) + (f64::from(end) - f64::from(start)) * share;
    value.round().clamp(0.0, 255.0) as u8
}

fn paint_color(oval: &Oval, px: i32, py: i32) -> ([u8; 3], u8) {
    if let Some(grad) = oval.grad.as_ref() {
        let (x, y, w, h) = (
            oval.x.round() as i32,
            oval.y.round() as i32,
            oval.w.round() as i32,
            oval.h.round() as i32,
        );
        grad_at_px(grad, px, py, x, y, w, h)
    } else {
        (oval.fill.color, oval.fill.alpha)
    }
}

fn grad_weight(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0) * 16.0;
    let i = (x.floor() as usize).min(GRAD_WEIGHT.len() - 2);
    let f = x - i as f64;
    GRAD_WEIGHT[i] * (1.0 - f) + GRAD_WEIGHT[i + 1] * f
}

fn gamma_mix(start: u8, end: u8, share: f64) -> u8 {
    let from = (f64::from(start) / 255.0).powf(2.2);
    let to = (f64::from(end) / 255.0).powf(2.2);
    let mixed = (from + (to - from) * share).clamp(0.0, 1.0);
    (mixed.powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8
}

fn srgb_mix_f(start: u8, end: u8, share: f64) -> f64 {
    f64::from(start) + (f64::from(end) - f64::from(start)) * share
}

fn srgb_mix(start: u8, end: u8, share: f64) -> u8 {
    srgb_mix_f(start, end, share).round().clamp(0.0, 255.0) as u8
}

/// 画椭圆。有描边时外接矩形右和下各加 1 像素，和 PowerPoint 16.0 序号圆一致。
/// 边缘交给 GDI+ 的抗锯齿。GDI+ 不可用时退回半像素覆盖。
fn fill_ellipse(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) {
    if oval.ang != 0.0 || ((oval.flip_h || oval.flip_v) && oval.grad.is_some()) {
        fill_ellipse_turned(rgb, width, height, oval);
        return;
    }
    if oval.grad.is_some()
        && !path_is_shape(oval.grad.as_ref())
        && oval.stroke.is_none()
        && fill_ellipse_device_grad(rgb, width, height, oval)
    {
        return;
    }
    if oval.grad.is_none() && fill_ellipse_device(rgb, width, height, oval) {
        return;
    }
    fill_ellipse_ramp(rgb, width, height, oval);
}

fn oval_is_turned(oval: &Oval) -> bool {
    oval.ang != 0.0 || oval.flip_h || oval.flip_v
}

fn oval_paint_color(oval: &Oval, lx: f64, ly: f64) -> ([u8; 3], u8) {
    if let Some(grad) = oval.grad.as_ref() {
        let w = oval.w.round().clamp(1.0, 100_000.0) as i32;
        let h = oval.h.round().clamp(1.0, 100_000.0) as i32;
        let outline = shape_ellipse_outline(grad, w, h);
        grad_at_ex(
            grad,
            (lx - oval.x).floor() as i32,
            (ly - oval.y).floor() as i32,
            w,
            h,
            outline.as_deref(),
        )
    } else {
        (oval.fill.color, oval.fill.alpha)
    }
}

/// 绕框中心旋转或翻转后的椭圆：在局部框里取覆盖率和渐变。接近 Office，残差不自动标通过。
fn fill_ellipse_turned(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let path_rx = oval.w / 2.0;
    let path_ry = oval.h / 2.0;
    if path_rx <= 0.0 || path_ry <= 0.0 {
        return;
    }
    let same = oval
        .stroke
        .is_some_and(|color| oval.fill.on && color == oval.fill.color);
    let (outer_rx, outer_ry, fill_rx, fill_ry) = if oval.stroke.is_none() {
        (path_rx, path_ry, path_rx, path_ry)
    } else if oval.align_in {
        // Outer edge on the path; fill pulled in by the full stroke width.
        (
            path_rx,
            path_ry,
            (path_rx - oval.stroke_f).max(0.0),
            (path_ry - oval.stroke_f).max(0.0),
        )
    } else {
        let half = oval.stroke_f / 2.0;
        let fill_rx = (path_rx - half).max(0.0);
        let fill_ry = (path_ry - half).max(0.0);
        if same {
            (fill_rx, fill_ry, fill_rx, fill_ry)
        } else {
            (path_rx + half, path_ry + half, fill_rx, fill_ry)
        }
    };
    let cx = oval.x + path_rx;
    let cy = oval.y + path_ry;
    let pad = outer_rx.max(outer_ry) - path_rx.min(path_ry) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(oval.x, oval.y, oval.w, oval.h, oval.ang, pad.max(2.0));
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                oval.ang,
                oval.flip_h,
                oval.flip_v,
            );
            let fill_cov = if oval.fill.on && fill_rx > 0.0 && fill_ry > 0.0 {
                ellipse_cover_at(lx, ly, cx, cy, fill_rx, fill_ry)
            } else {
                0.0
            };
            if let Some(color) = oval.stroke {
                if !same && outer_rx > 0.0 && outer_ry > 0.0 {
                    let outer = ellipse_cover_at(lx, ly, cx, cy, outer_rx, outer_ry);
                    let stroke_cov = (outer - fill_cov).clamp(0.0, 1.0);
                    if oval.fill.on && fill_cov > 0.0 {
                        let (fill_color, alpha) = oval_paint_color(oval, lx, ly);
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            fill_color,
                            cover_byte(fill_cov, alpha),
                        );
                    }
                    if stroke_cov > 0.0 {
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            color,
                            cover_byte(stroke_cov, 255),
                        );
                    }
                    continue;
                }
            }
            if fill_cov > 0.0 {
                let (color, alpha) = oval_paint_color(oval, lx, ly);
                blend(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    color,
                    cover_byte(fill_cov, alpha),
                );
            }
        }
    }
}

fn round_is_turned(round: &Round) -> bool {
    round.ang != 0.0 || round.flip_h || round.flip_v
}

fn round_paint_color(round: &Round, lx: f64, ly: f64) -> ([u8; 3], u8) {
    if let Some(grad) = round.grad.as_ref() {
        let w = round.wf.round().clamp(1.0, 100_000.0) as i32;
        let h = round.hf.round().clamp(1.0, 100_000.0) as i32;
        let outline = shape_round_outline(grad, w, h, round.radius_f);
        grad_at_ex(
            grad,
            (lx - round.xf).floor() as i32,
            (ly - round.yf).floor() as i32,
            w,
            h,
            outline.as_deref(),
        )
    } else {
        (round.fill.color, round.fill.alpha)
    }
}

/// 绕框中心旋转或翻转后的圆角矩形。拐角按局部框判断。接近 Office，残差不自动标通过。
fn fill_round_turned(rgb: &mut [u8], width: u32, height: u32, round: &Round) {
    let pad = round.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(round.xf, round.yf, round.wf, round.hf, round.ang, pad);
    let cx = round.xf + round.wf / 2.0;
    let cy = round.yf + round.hf / 2.0;
    let inset = if round.stroke.is_some() {
        (round.stroke_f / 2.0)
            .min(round.wf / 2.0)
            .min(round.hf / 2.0)
    } else {
        0.0
    };
    let fill_x = round.xf + inset;
    let fill_y = round.yf + inset;
    let fill_w = (round.wf - 2.0 * inset).max(0.0);
    let fill_h = (round.hf - 2.0 * inset).max(0.0);
    let fill_r = (round.radius_f - inset).max(0.0);
    let outer_x = round.xf - inset;
    let outer_y = round.yf - inset;
    let outer_w = round.wf + 2.0 * inset;
    let outer_h = round.hf + 2.0 * inset;
    let outer_r = round.radius_f + inset;
    let same = round
        .stroke
        .is_some_and(|color| round.fill.on && color == round.fill.color);
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                round.ang,
                round.flip_h,
                round.flip_v,
            );
            let in_fill = round.fill.on
                && fill_w > 0.0
                && fill_h > 0.0
                && inside_round_at(lx, ly, fill_x, fill_y, fill_w, fill_h, fill_r);
            if let Some(color) = round.stroke {
                if !same && inset > 0.0 {
                    let in_outer =
                        inside_round_at(lx, ly, outer_x, outer_y, outer_w, outer_h, outer_r);
                    if in_fill {
                        let (fill_color, alpha) = round_paint_color(round, lx, ly);
                        blend(rgb, width, height, px, py, fill_color, alpha);
                    }
                    if in_outer && !in_fill {
                        blend(rgb, width, height, px, py, color, 255);
                    }
                    continue;
                }
            }
            if in_fill {
                let (color, alpha) = round_paint_color(round, lx, ly);
                blend(rgb, width, height, px, py, color, alpha);
            }
        }
    }
}

fn sample_rgba(image: &Rgba, u: f64, v: f64, crop: Option<CropBox>) -> Option<([u8; 3], u8)> {
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return None;
    }
    let win = crop_window(crop, image);
    if let Some((sx, sy, sw, sh)) = win.whole() {
        if sw == 0 || sh == 0 {
            return None;
        }
        let x = sx.saturating_add(((u * f64::from(sw)).floor() as u32).min(sw.saturating_sub(1)));
        let y = sy.saturating_add(((v * f64::from(sh)).floor() as u32).min(sh.saturating_sub(1)));
        if x >= image.w || y >= image.h {
            return None;
        }
        let i = ((y * image.w + x) * 4) as usize;
        if i + 3 >= image.px.len() {
            return None;
        }
        return Some((
            [image.px[i], image.px[i + 1], image.px[i + 2]],
            image.px[i + 3],
        ));
    }
    if win.w <= 0.0 || win.h <= 0.0 {
        return None;
    }
    let sx = win.x + u * win.w - 0.5;
    let sy = win.y + v * win.h - 0.5;
    let pix = sample_rgba_at(&image.px, image.w, image.h, sx, sy);
    Some(([pix[0], pix[1], pix[2]], pix[3]))
}

/// 渐变椭圆用 GDI+ 覆盖率，再按像素取渐变色。软件斜坡对不上 Office 16.0 的抗锯齿边。
fn fill_ellipse_device_grad(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) -> bool {
    if !oval.fill.on {
        return true;
    }
    let Some((x, y, w, h)) = ellipse_device_box(oval, false) else {
        return true;
    };
    let Some(map) = ellipse_coverage(x, y, w, h) else {
        return false;
    };
    for ly in 0..map.h {
        for lx in 0..map.w {
            let cov = map.cov[ly as usize * map.w as usize + lx as usize];
            if cov == 0 {
                continue;
            }
            let px = map.x + lx;
            let py = map.y + ly;
            paint_grad_cover(
                rgb,
                width,
                height,
                px,
                py,
                oval.grad.as_ref(),
                oval.fill,
                x,
                y,
                w,
                h,
                cov,
            );
        }
    }
    true
}

/// 左上角和右下角四舍五入。有描边时宽高再加 1 像素。
fn ellipse_device_box(oval: &Oval, grow: bool) -> Option<(i32, i32, i32, i32)> {
    // Official a:ln algn=ctr centers the stroke on the path (±half width).
    // algn=in keeps the outer edge on the path (grow 0) and shrinks fill by the
    // full stroke width so the ring stays inside. Measured vs Slide.Export.
    // Official Slide.Export @96 (t556u): ctr 1px ring sits on the path pixel
    // (xmin=path), 2px ring is path-1..path. That is outer=floor(s/2) and
    // inner=ceil(s/2). ceil/floor swapped made 1px land one device px outside.
    // round(s/2) for both still collapses 1px and 2px to the same 2px ring.
    let (outset, inset) = if oval.stroke.is_none() {
        (0, 0)
    } else if oval.align_in {
        if grow {
            (0, 0)
        } else {
            let s = oval.stroke_f.round().max(0.0) as i32;
            (0, s)
        }
    } else {
        let s = oval.stroke_f.max(0.0);
        ((s * 0.5).floor() as i32, (s * 0.5).ceil() as i32)
    };
    let half = if grow { outset } else { inset };
    let left = oval.x.round() as i32;
    let top = oval.y.round() as i32;
    let right = (oval.x + oval.w).round() as i32;
    let bottom = (oval.y + oval.h).round() as i32;
    let (left, top, right, bottom) = if half <= 0 {
        (left, top, right, bottom)
    } else if grow {
        (left - half, top - half, right + half, bottom + half)
    } else {
        (left + half, top + half, right - half, bottom - half)
    };
    // Official 96dpi hollow 1px (t556u/t557u): outer ink reaches path right/bottom
    // (480/336 when path is 96+384). Coverage FillEllipse with w=right-left paints
    // only to right-1. For ctr 1px outset=0 that undershoots by 1 on +x/+y while
    // left/top already match. 2px outset>=1 already lands xmax=path via right+outset
    // exclusive math — do not add another +1 there. Inner hole needs the same +1
    // so the ring stays 1px (outer 480 / inner 479), not 2px.
    let edge_pad = if oval.stroke.is_some() && !oval.align_in && outset == 0 && inset > 0 {
        1
    } else {
        0
    };
    let w = right - left + edge_pad;
    let h = bottom - top + edge_pad;
    (w > 0 && h > 0).then_some((left, top, w, h))
}

fn paint_device_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: [u8; 3],
    alpha: u8,
) -> bool {
    fill_device_ellipse(x, y, w, h, |px, py, cov| {
        let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
        blend(rgb, width, height, px, py, color, cov);
    })
}

fn fill_ellipse_device(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) -> bool {
    let same = oval
        .stroke
        .is_some_and(|color| oval.fill.on && oval.fill.alpha == 255 && color == oval.fill.color);
    if same || oval.stroke.is_none() {
        if !oval.fill.on {
            return true;
        }
        let Some((x, y, w, h)) = ellipse_device_box(oval, oval.stroke.is_some()) else {
            return true;
        };
        return paint_device_ellipse(
            rgb,
            width,
            height,
            x,
            y,
            w,
            h,
            oval.fill.color,
            oval.fill.alpha,
        );
    }
    let Some(stroke) = oval.stroke else {
        return true;
    };
    // 半透明填充若先铺整圆描边，圆心会变成叠在描边色上的平色。
    if oval.fill.on && oval.fill.alpha < 255 {
        return paint_translucent_stroked_ellipse(rgb, width, height, oval, stroke);
    }
    // Hollow (noFill) ellipses must paint the stroke ring only. Painting the
    // grown disk and returning left a solid blue oval vs official rings.
    if !oval.fill.on {
        return paint_translucent_stroked_ellipse(rgb, width, height, oval, stroke);
    }
    let Some((x, y, w, h)) = ellipse_device_box(oval, true) else {
        return true;
    };
    if !paint_device_ellipse(rgb, width, height, x, y, w, h, stroke, 255) {
        return false;
    }
    let Some((x, y, w, h)) = ellipse_device_box(oval, false) else {
        return true;
    };
    paint_device_ellipse(
        rgb,
        width,
        height,
        x,
        y,
        w,
        h,
        oval.fill.color,
        oval.fill.alpha,
    )
}

/// 半透明填充叠在已画像素上，描边只取外接矩形外侧那一圈的覆盖差。
fn paint_translucent_stroked_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    oval: &Oval,
    stroke: [u8; 3],
) -> bool {
    let Some((ox, oy, ow, oh)) = ellipse_device_box(oval, true) else {
        return true;
    };
    let Some((ix, iy, iw, ih)) = ellipse_device_box(oval, false) else {
        return true;
    };
    let Some(outer) = ellipse_coverage(ox, oy, ow, oh) else {
        return false;
    };
    let Some(inner) = ellipse_coverage(ix, iy, iw, ih) else {
        return false;
    };
    // Official 96dpi hollow 1px (t560u): GDI FillEllipse AA matches cardinals
    // but is too dark on diagonal normals. Soften by diag^2 of the ellipse
    // gradient; 2px+ and algn=in unchanged.
    let soften_diag = !oval.align_in
        && oval.stroke.is_some()
        && oval.stroke_f > 0.5
        && oval.stroke_f < 1.5;
    let (ecx, ecy, erx, ery) = (
        oval.x + oval.w * 0.5,
        oval.y + oval.h * 0.5,
        oval.w * 0.5,
        oval.h * 0.5,
    );
    for ly in 0..outer.h {
        for lx in 0..outer.w {
            let px = outer.x + lx;
            let py = outer.y + ly;
            let grown = outer.cov[ly as usize * outer.w as usize + lx as usize];
            let fill_cov = cover_at(&inner, px, py);
            if fill_cov > 0 {
                let cov = ((u16::from(fill_cov) * u16::from(oval.fill.alpha) + 127) / 255) as u8;
                blend(rgb, width, height, px, py, oval.fill.color, cov);
            }
            let mut stroke_cov = grown.saturating_sub(fill_cov);
            if soften_diag && stroke_cov > 0 && erx > 0.0 && ery > 0.0 {
                stroke_cov = soften_ellipse_diag_cov(stroke_cov, px, py, ecx, ecy, erx, ery);
            }
            if stroke_cov > 0 {
                blend(rgb, width, height, px, py, stroke, stroke_cov);
            }
        }
    }
    true
}

/// Scale 1px ellipse stroke coverage down on diagonal normals (t560u).
/// diag=0 at cardinals (unchanged), 1 at 45°; factor K=0.8 with diag^2.
fn soften_ellipse_diag_cov(
    cov: u8,
    px: i32,
    py: i32,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
) -> u8 {
    const K: f64 = 0.8;
    let dx = f64::from(px) + 0.5 - cx;
    let dy = f64::from(py) + 0.5 - cy;
    let gx = dx / (rx * rx);
    let gy = dy / (ry * ry);
    let mut a = gy.atan2(gx).abs() % std::f64::consts::PI;
    if a > std::f64::consts::FRAC_PI_2 {
        a = std::f64::consts::PI - a;
    }
    let diag = (1.0 - (a - std::f64::consts::FRAC_PI_4).abs() / std::f64::consts::FRAC_PI_4)
        .clamp(0.0, 1.0);
    let diag2 = diag * diag;
    let scale = (1.0 - diag2) + diag2 * K;
    (f64::from(cov) * scale).round().clamp(0.0, 255.0) as u8
}

struct EllipseCover {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cov: Vec<u8>,
}

/// 记下 GDI+ 椭圆的页面覆盖。外扩 2 像素，把抗锯齿边收进来。
fn ellipse_coverage(x: i32, y: i32, w: i32, h: i32) -> Option<EllipseCover> {
    const PAD: i32 = 2;
    let origin_x = x - PAD;
    let origin_y = y - PAD;
    let bw = w + PAD * 2;
    let bh = h + PAD * 2;
    if bw <= 0 || bh <= 0 {
        return None;
    }
    let mut cov = vec![0u8; bw as usize * bh as usize];
    let ok = fill_device_ellipse(x, y, w, h, |px, py, sample| {
        let lx = px - origin_x;
        let ly = py - origin_y;
        if lx < 0 || ly < 0 || lx >= bw || ly >= bh {
            return;
        }
        let i = ly as usize * bw as usize + lx as usize;
        if sample > cov[i] {
            cov[i] = sample;
        }
    });
    ok.then_some(EllipseCover {
        x: origin_x,
        y: origin_y,
        w: bw,
        h: bh,
        cov,
    })
}

fn cover_at(map: &EllipseCover, px: i32, py: i32) -> u8 {
    let lx = px - map.x;
    let ly = py - map.y;
    if lx < 0 || ly < 0 || lx >= map.w || ly >= map.h {
        return 0;
    }
    map.cov[ly as usize * map.w as usize + lx as usize]
}

fn fill_ellipse_ramp(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let path_rx = oval.w / 2.0;
    let path_ry = oval.h / 2.0;
    if path_rx <= 0.0 || path_ry <= 0.0 {
        return;
    }
    let same = oval
        .stroke
        .is_some_and(|color| oval.fill.on && color == oval.fill.color);
    let (outer_rx, outer_ry, fill_rx, fill_ry) = if oval.stroke.is_none() {
        (path_rx, path_ry, path_rx, path_ry)
    } else if oval.align_in {
        // Outer edge on the path; fill pulled in by the full stroke width.
        (
            path_rx,
            path_ry,
            (path_rx - oval.stroke_f).max(0.0),
            (path_ry - oval.stroke_f).max(0.0),
        )
    } else {
        let half = oval.stroke_f / 2.0;
        let fill_rx = (path_rx - half).max(0.0);
        let fill_ry = (path_ry - half).max(0.0);
        if same {
            (fill_rx, fill_ry, fill_rx, fill_ry)
        } else {
            (path_rx + half, path_ry + half, fill_rx, fill_ry)
        }
    };
    let cx = oval.x + path_rx;
    let cy = oval.y + path_ry;
    let x0 = (cx - outer_rx - 1.0).floor() as i32;
    let x1 = (cx + outer_rx + 1.0).ceil() as i32;
    let y0 = (cy - outer_ry - 1.0).floor() as i32;
    let y1 = (cy + outer_ry + 1.0).ceil() as i32;
    for py in y0..y1 {
        for px in x0..x1 {
            let fill_cov = if oval.fill.on && fill_rx > 0.0 && fill_ry > 0.0 {
                ellipse_cover(px, py, cx, cy, fill_rx, fill_ry)
            } else {
                0.0
            };
            if let Some(color) = oval.stroke {
                if !same && outer_rx > 0.0 && outer_ry > 0.0 {
                    let outer = ellipse_cover(px, py, cx, cy, outer_rx, outer_ry);
                    let stroke_cov = (outer - fill_cov).clamp(0.0, 1.0);
                    if oval.fill.on && fill_cov > 0.0 {
                        let (color, alpha) = paint_color(oval, px, py);
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            color,
                            cover_byte(fill_cov, alpha),
                        );
                    }
                    if stroke_cov > 0.0 {
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            color,
                            cover_byte(stroke_cov, 255),
                        );
                    }
                    continue;
                }
            }
            if fill_cov > 0.0 {
                let (color, alpha) = paint_color(oval, px, py);
                blend(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    color,
                    cover_byte(fill_cov, alpha),
                );
            }
        }
    }
}

/// 像素中心到椭圆边界的距离，向外为正。正圆时就是半径差。
fn ellipse_signed(px: i32, py: i32, cx: f64, cy: f64, rx: f64, ry: f64) -> f64 {
    let nx = (f64::from(px) + 0.5 - cx) / rx;
    let ny = (f64::from(py) + 0.5 - cy) / ry;
    let unit = (nx * nx + ny * ny).sqrt();
    (unit - 1.0) * rx.min(ry)
}

fn ellipse_cover(px: i32, py: i32, cx: f64, cy: f64, rx: f64, ry: f64) -> f64 {
    (0.5 - ellipse_signed(px, py, cx, cy, rx, ry)).clamp(0.0, 1.0)
}

fn cover_byte(cover: f64, alpha: u8) -> u8 {
    (cover * f64::from(alpha)).round().clamp(0.0, 255.0) as u8
}

fn paint_grad_cover(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    px: i32,
    py: i32,
    grad: Option<&LinearGrad>,
    fill: RgbaFill,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cov: u8,
) {
    if cov == 0 {
        return;
    }
    if let Some(grad) = grad {
        if grad_is_translucent(grad) {
            let (color, alpha) = grad_at_f(grad, px - x, py - y, w, h);
            blend_f(
                rgb,
                width,
                height,
                px,
                py,
                color,
                alpha * f64::from(cov) / 255.0,
            );
        } else {
            let (color, alpha) = grad_at_px(grad, px, py, x, y, w, h);
            let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
            blend(rgb, width, height, px, py, color, cov);
        }
        return;
    }
    let cov = ((u16::from(cov) * u16::from(fill.alpha) + 127) / 255) as u8;
    blend(rgb, width, height, px, py, fill.color, cov);
}

fn fill_round_device(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius_f: f64,
    fill: RgbaFill,
    grad: Option<&LinearGrad>,
) -> bool {
    if !fill.on {
        return true;
    }
    if path_is_shape(grad) {
        return false;
    }
    if grad.is_none() && fill.alpha == 255 {
        return fill_device_opaque_round_rect(rgb, width, height, x, y, w, h, radius_f, fill.color);
    }
    fill_device_round_rect(x, y, w, h, radius_f, |px, py, cov| {
        paint_grad_cover(rgb, width, height, px, py, grad, fill, x, y, w, h, cov);
    })
}

fn fill_round(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    edge_r: i32,
    edge_b: i32,
    radius: i32,
    inset: i32,
    fill: RgbaFill,
    grad: Option<&LinearGrad>,
) {
    if !fill.on {
        return;
    }
    for row in 0..h {
        let py = y + row;
        for col in 0..w {
            let px = x + col;
            if inset > 0 && in_corner_window(px, py, x, y, edge_r, edge_b, inset) {
                continue;
            }
            if inside_round(px, py, x, y, w, h, radius) {
                let (color, alpha) = match grad {
                    Some(grad) => {
                        let outline = shape_round_outline(grad, w, h, f64::from(radius));
                        grad_at_px_ex(grad, px, py, x, y, w, h, outline.as_deref())
                    }
                    None => (fill.color, fill.alpha),
                };
                blend(rgb, width, height, px, py, color, alpha);
            }
        }
    }
}

fn in_corner_window(
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    edge_r: i32,
    edge_b: i32,
    inset: i32,
) -> bool {
    let on_x = (px >= x - 2 && px < x + inset) || (px >= edge_r - inset && px < edge_r + 3);
    let on_y = (py >= y - 2 && py < y + inset) || (py >= edge_b - inset && py < edge_b + 3);
    on_x && on_y
}

/// 四个拐角的圆弧。圆心落在直边描边像素的中心上，半径是 EMU 圆角。
/// 覆盖见 `corner_cover`。直边实色不在这里画。
fn paint_round_corners(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    edge_r: i32,
    edge_b: i32,
    inset: i32,
    radius_f: f64,
    stroke_f: f64,
    fill: RgbaFill,
    grad: Option<&LinearGrad>,
    stroke: [u8; 3],
) {
    if radius_f <= 0.0 || stroke_f <= 0.0 || inset <= 0 {
        return;
    }
    let centers = [
        (f64::from(x) + 0.5 + radius_f, f64::from(y) + 0.5 + radius_f),
        (
            f64::from(edge_r) + 0.5 - radius_f,
            f64::from(y) + 0.5 + radius_f,
        ),
        (
            f64::from(x) + 0.5 + radius_f,
            f64::from(edge_b) + 0.5 - radius_f,
        ),
        (
            f64::from(edge_r) + 0.5 - radius_f,
            f64::from(edge_b) + 0.5 - radius_f,
        ),
    ];
    let windows = [
        (x - 2, y - 2, x + inset, y + inset),
        (edge_r - inset, y - 2, edge_r + 3, y + inset),
        (x - 2, edge_b - inset, x + inset, edge_b + 3),
        (edge_r - inset, edge_b - inset, edge_r + 3, edge_b + 3),
    ];
    for (center, window) in centers.into_iter().zip(windows) {
        for py in window.1..window.3 {
            for px in window.0..window.2 {
                let (fill_cov, stroke_cov) = corner_cover(px, py, center.0, center.1, radius_f);
                if fill_cov <= 0.0 && stroke_cov <= 0.0 {
                    continue;
                }
                let (color, alpha) = match grad {
                    Some(grad) if fill.on => {
                        let outline = shape_round_outline(grad, w, h, radius_f);
                        grad_at_px_ex(grad, px, py, x, y, w, h, outline.as_deref())
                    }
                    _ => (fill.color, fill.alpha),
                };
                let fill_cov = if fill.on {
                    fill_cov * f64::from(alpha) / 255.0
                } else {
                    0.0
                };
                cover_pixel(
                    rgb, width, height, px, py, color, fill_cov, stroke, stroke_cov,
                );
            }
        }
    }
}

/// 拐角描边的覆盖。峰在半径内侧 0.15 像素，向内 0.9 像素、向外 0.65 像素收到 0。
/// 这是 PowerPoint 16.0 在目录页和经营分析页卡片上的读数，不是实心环。
/// 填充只占描边没盖住的内侧，避免把页底混进卡片里面。
fn corner_cover(px: i32, py: i32, cx: f64, cy: f64, radius: f64) -> (f64, f64) {
    let dx = f64::from(px) + 0.5 - cx;
    let dy = f64::from(py) + 0.5 - cy;
    let signed = (dx * dx + dy * dy).sqrt() - radius;
    let off = signed - CORNER_SHIFT;
    let half = if off < 0.0 {
        CORNER_HALF_IN
    } else {
        CORNER_HALF_OUT
    };
    let stroke = (1.0 - off.abs() / half).clamp(0.0, 1.0);
    let shape = ((CORNER_FILL_EDGE - signed) / CORNER_FILL_WIDTH).clamp(0.0, 1.0);
    ((1.0 - stroke) * shape, stroke)
}

/// 覆盖峰相对圆弧半径的偏移。负值表示峰在半径内侧。
const CORNER_SHIFT: f64 = -0.15;
const CORNER_HALF_IN: f64 = 0.90;
const CORNER_HALF_OUT: f64 = 0.65;
/// 填充从这里往里铺满。再往外只剩描边和页底。
const CORNER_FILL_EDGE: f64 = -0.05;
const CORNER_FILL_WIDTH: f64 = 0.8;

fn cover_pixel(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    fill: [u8; 3],
    fill_cov: f64,
    stroke: [u8; 3],
    stroke_cov: f64,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let stroke_cov = stroke_cov.clamp(0.0, 1.0);
    let fill_cov = fill_cov.clamp(0.0, 1.0 - stroke_cov);
    let rest = 1.0 - fill_cov - stroke_cov;
    if fill_cov + stroke_cov <= 0.0 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    for k in 0..3 {
        let v = f64::from(stroke[k]) * stroke_cov
            + f64::from(fill[k]) * fill_cov
            + f64::from(rgb[i + k]) * rest;
        rgb[i + k] = v.round().clamp(0.0, 255.0) as u8;
    }
}

fn stroke_round(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    inset: i32,
    stroke_px: i32,
    edge_r: i32,
    edge_b: i32,
    color: [u8; 3],
) {
    if stroke_px <= 0 || w <= 0 || h <= 0 {
        return;
    }
    let sw = stroke_px;
    let x1 = (x + w).max(edge_r + sw);
    let y1 = (y + h).max(edge_b + sw);
    for py in y..y1 {
        for px in x..x1 {
            if straight_edge(px, py, x, y, w, h, inset, sw, edge_r, edge_b) {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
    }
}

/// 直边落在 EMU 边线四舍五入的那一像素。右和下用起点加长度之后再取整，
/// 不能把已经取整的宽高再加回去。`inset` 以内是拐角圆弧，这里不画。
fn straight_edge(
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    inset: i32,
    sw: i32,
    edge_r: i32,
    edge_b: i32,
) -> bool {
    let on_side = py >= y + inset
        && py < y + h - inset
        && ((px >= x && px < x + sw) || (px >= edge_r && px < edge_r + sw));
    let on_bar = px >= x + inset
        && px < x + w - inset
        && ((py >= y && py < y + sw) || (py >= edge_b && py < edge_b + sw));
    on_side || on_bar
}

fn inside_round(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, radius: i32) -> bool {
    if px < x || py < y || px >= x + w || py >= y + h {
        return false;
    }
    let r = radius.max(0).min(w / 2).min(h / 2);
    if r == 0 {
        return true;
    }
    let (cx, cy) = if px < x + r && py < y + r {
        (x + r, y + r)
    } else if px >= x + w - r && py < y + r {
        (x + w - r, y + r)
    } else if px < x + r && py >= y + h - r {
        (x + r, y + h - r)
    } else if px >= x + w - r && py >= y + h - r {
        (x + w - r, y + h - r)
    } else {
        return true;
    };
    let dx = f64::from(px) + 0.5 - f64::from(cx);
    let dy = f64::from(py) + 0.5 - f64::from(cy);
    dx * dx + dy * dy <= f64::from(r) * f64::from(r)
}

fn blend(rgb: &mut [u8], width: u32, height: u32, x: i32, y: i32, color: [u8; 3], cov: u8) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    if cov == 255 {
        rgb[i..i + 3].copy_from_slice(&color);
        return;
    }
    let c = u16::from(cov);
    for (k, src) in color.into_iter().enumerate() {
        let dst = u16::from(rgb[i + k]);
        rgb[i + k] = ((u16::from(src) * c + dst * (255 - c) + 127) / 255) as u8;
    }
}

/// Office 16.0 / GDI+ 默认 SourceOver：源和目标各自按覆盖率四舍五入后再相加。
/// 一次除法的 `blend` 在 50% 实心矩形上会差 1（`EE4455` 叠 `AABBCC` 得到 `CC7F90` 而不是 `CC7F91`），不能用在这里。
fn blend_src_over(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [u8; 3],
    cov: u8,
) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    if cov == 255 {
        rgb[i..i + 3].copy_from_slice(&color);
        return;
    }
    let c = u16::from(cov);
    let inv = 255 - c;
    for (k, src) in color.into_iter().enumerate() {
        let dst = u16::from(rgb[i + k]);
        rgb[i + k] = ((u16::from(src) * c + 127) / 255 + (dst * inv + 127) / 255) as u8;
    }
}

/// 半透明渐变用浮点 sRGB 源色和 0..1 的 alpha 叠在已有像素上。
/// Office 16.0 对 96 宽、alpha 50000 的红到蓝，端点和中点与四舍五入后的结果一致。
fn blend_f(rgb: &mut [u8], width: u32, height: u32, x: i32, y: i32, color: [f64; 3], alpha: f64) {
    if alpha <= 0.0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    let a = alpha.clamp(0.0, 1.0);
    for (k, src) in color.into_iter().enumerate() {
        if a >= 1.0 {
            rgb[i + k] = src.round().clamp(0.0, 255.0) as u8;
        } else {
            let dst = f64::from(rgb[i + k]);
            rgb[i + k] = (src * a + dst * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// 不透明实线直角矩形描边。线宽恰好是 1 或 2 像素（9525 / 19050 EMU）时，外角与 PowerPoint 16.0 对齐。
/// 未编组、显式正宽度换算后不足 1 像素时，仍走这条 1 像素设备路径；XML 里的 `a:ln/@w` 不改。
/// 可带不透明实心填充或 `noFill`。缺省接缝用圆角，平头。带旋转、虚线、箭头或显式接缝的仍不画。
struct StrokedRect {
    fill: Option<[u8; 3]>,
    stroke: [u8; 3],
    sw: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn stroked_rect(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Result<Option<StrokedRect>, Error> {
    if !super::outer_shadow::effect_lst_is_supported_or_empty(sp_pr) {
        return Ok(None);
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(None);
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    if prst != "rect" {
        return Ok(None);
    }
    if xfrm.attr("rot").is_some_and(|raw| {
        raw.parse::<i64>()
            .ok()
            .is_some_and(|n| n.rem_euclid(FULL_TURN) != 0)
    }) {
        return Ok(None);
    }
    if line_is_clear(sp_pr) {
        return Ok(None);
    }
    if reject_fancy_line(sp_pr).is_err() {
        return Ok(None);
    }
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.attr("algn").is_some_and(|algn| algn != "ctr") {
            return Ok(None);
        }
        if ln.child_by_local("miter").is_some()
            || ln.child_by_local("bevel").is_some()
            || ln.child_by_local("round").is_some()
        {
            return Ok(None);
        }
    }
    let Some(stroke) = stroke_color(sp_pr)? else {
        return Ok(None);
    };
    let stroke_f = stroke_width_f(sp_pr, dpi);
    // 只认写了正的 `a:ln/@w` 且换算后仍不到 1 像素的线。缺省 9525 已是恰好 1 像素。
    let explicit_emu = sp_pr
        .child_by_local("ln")
        .and_then(|ln| ln.attr("w"))
        .and_then(|raw| raw.parse::<i64>().ok());
    let thin = chain.is_empty()
        && explicit_emu.is_some_and(|emu| emu > 0)
        && stroke_f > 0.0
        && stroke_f < 1.0;
    if stroke_f != 1.0 && stroke_f != 2.0 && !thin {
        return Ok(None);
    }
    let sw = if thin { 1 } else { stroke_f as i32 };
    let fill = if sp_pr.child_by_local("noFill").is_some() {
        None
    } else if let Some(solid) = sp_pr.child_by_local("solidFill") {
        if let Some(color) = opaque_rgb(solid) {
            Some(color)
        } else if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
            Some(color)
        } else {
            return Ok(None);
        }
    } else {
        return Ok(None);
    };
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    // 恰好 1 或 2 像素仍分别取整原点和边长。远边取整只给不足 1 像素的这一档。
    let (x, y, w, h) = if thin {
        emu_box_px(x, y, cx, cy, dpi)
    } else {
        (emu_px(x, dpi), emu_px(y, dpi), emu_px(cx, dpi), emu_px(cy, dpi))
    };
    if w <= 0 || h <= 0 {
        return Ok(None);
    }
    Ok(Some(StrokedRect {
        fill,
        stroke,
        sw,
        x,
        y,
        w,
        h,
    }))
}

fn paint_stroked_rect(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: Option<[u8; 3]>,
    stroke: [u8; 3],
    sw: i32,
) -> bool {
    fill_device_stroked_rect(x, y, w, h, fill, stroke, sw, rgb, width, height)
}

fn plain_rect(
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Option<([u8; 3], i32, i32, i32, i32)> {
    let sp_pr = sp.child_by_local("spPr")?;
    let color = opaque_rgb(sp_pr.child_by_local("solidFill")?)?;
    let (x, y, w, h) = plain_box(sp, chain, dpi)?;
    Some((color, x, y, w, h))
}

/// 有 `a:alpha` 且不是不透明的 `srgbClr` 纯色矩形。几何与 `plain_rect` 相同。
fn translucent_rect(
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Option<([u8; 3], u8, i32, i32, i32, i32)> {
    let sp_pr = sp.child_by_local("spPr")?;
    let (color, alpha) = rgba_of(sp_pr.child_by_local("solidFill")?)?;
    if alpha == 255 {
        return None;
    }
    let (x, y, w, h) = plain_box(sp, chain, dpi)?;
    Some((color, alpha, x, y, w, h))
}

/// 没有效果、没有描边的矩形像素框。填充另判。
fn plain_box(
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Option<(i32, i32, i32, i32)> {
    let sp_pr = sp.child_by_local("spPr")?;
    if !super::outer_shadow::effect_lst_is_supported_or_empty(sp_pr) {
        return None;
    }
    let xfrm = sp_pr.child_by_local("xfrm")?;
    let prst = sp_pr.child_by_local("prstGeom")?.attr("prst")?;
    if prst != "rect" {
        return None;
    }
    if !line_is_clear(sp_pr) {
        return None;
    }
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = turned_box(x, y, cx, cy, xfrm.attr("rot"))?;
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    let w = emu_px(cx, dpi);
    let h = emu_px(cy, dpi);
    if w <= 0 || h <= 0 {
        return None;
    }
    Some((emu_px(x, dpi), emu_px(y, dpi), w, h))
}

/// 实心矩形上的 `schemeClr`（可带 lumMod / tint / shade 等常见变换）。不是这种填充时返回 `None`，解析不了则整页失败。
fn scheme_translucent_rect(
    pkg: &Package,
    part: &str,
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Option<([u8; 3], u8, i32, i32, i32, i32)> {
    let sp_pr = sp.child_by_local("spPr")?;
    let fill = sp_pr.child_by_local("solidFill")?;
    let clr = only_child(fill)?;
    if clr.local_name() != "schemeClr" {
        return None;
    }
    let (color, alpha) = color_rgba(pkg, part, clr)?;
    if alpha == 255 {
        return None;
    }
    let (x, y, w, h) = plain_box(sp, chain, dpi)?;
    Some((color, alpha, x, y, w, h))
}

fn scheme_rect_color(pkg: &Package, part: &str, sp_pr: &Element) -> Result<Option<[u8; 3]>, Error> {
    let Some(fill) = sp_pr.child_by_local("solidFill") else {
        return Ok(None);
    };
    let Some(clr) = only_child(fill) else {
        return Ok(None);
    };
    if clr.local_name() != "schemeClr" {
        return Ok(None);
    }
    scheme_rgb(pkg, part, clr).ok_or_else(unsupported).map(Some)
}

/// 按这块所在部件的配色表和母版主题取色。规则与页底的 `plain_color` 相同。
fn scheme_rgb(pkg: &Package, part: &str, clr: &Element) -> Option<[u8; 3]> {
    let (rgb, alpha) = color_rgba(pkg, part, clr)?;
    (alpha == 255).then_some(rgb)
}

fn scheme_rgb_val(pkg: &Package, part: &str, name: &str) -> Option<[u8; 3]> {
    if part.contains("/slideMasters/") {
        let master = super::list_pin::parse_part(pkg, part).ok()?;
        let theme = theme_doc(pkg, part)?;
        return theme_color(
            &theme.root,
            &mapped_name(master.root.child_by_local("clrMap"), name),
        );
    }
    if part.contains("/slideLayouts/") {
        let layout = super::list_pin::parse_part(pkg, part).ok()?;
        let master_part = linked_part(pkg, part, "/slideMaster").ok().flatten()?;
        let master = super::list_pin::parse_part(pkg, &master_part).ok()?;
        let theme = theme_doc(pkg, &master_part)?;
        let map = override_map(&layout.root).or_else(|| master.root.child_by_local("clrMap"));
        return theme_color(&theme.root, &mapped_name(map, name));
    }
    let slide = super::list_pin::parse_part(pkg, part).ok()?;
    let layout_part = linked_part(pkg, part, "/slideLayout").ok().flatten();
    let layout = match &layout_part {
        Some(path) => super::list_pin::parse_part(pkg, path).ok(),
        None => None,
    };
    let master_part = match &layout_part {
        Some(path) => linked_part(pkg, path, "/slideMaster").ok().flatten(),
        None => None,
    };
    let master = match &master_part {
        Some(path) => super::list_pin::parse_part(pkg, path).ok(),
        None => None,
    };
    let theme = match &master_part {
        Some(path) => theme_doc(pkg, path),
        None => None,
    };
    let map = color_map(
        &slide.root,
        layout.as_ref().map(|doc| &doc.root),
        master.as_ref().map(|doc| &doc.root),
    );
    theme_color(
        theme.as_ref().map(|doc| &doc.root)?,
        &mapped_name(map, name),
    )
}

