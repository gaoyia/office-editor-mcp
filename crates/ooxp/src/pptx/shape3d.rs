//! 形状上的 `a:scene3d` / `a:sp3d` 的稳定子集。
//!
//! 正交正面相机下的顶棱台（`bevelT`）按覆盖距离场和灯光方向着色。
//! 非正面相机或带 `rot` 的挤出，先画错位的侧壁再画正面。
//! 残差不自动标通过。出现这些元素不再让整页失败；未覆盖的材质、底棱台和完整透视网格先近似或省略。

use crate::render_dpi::RenderDpi;
use crate::xml::Element;

/// 已解析、可以画的三维属性。没有 `scene3d` / `sp3d` 时为 `None`。
#[derive(Clone, Debug)]
pub(crate) struct Shape3D {
    pub light: (f64, f64),
    pub extrusion_px: f64,
    pub extrusion_offset: Option<(f64, f64)>,
    pub extrusion_color: Option<[u8; 3]>,
    pub contour_px: f64,
    pub contour_color: Option<[u8; 3]>,
    pub bevel_t: Option<Bevel>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bevel {
    pub w_px: f64,
    pub h_px: f64,
    pub circle: bool,
}

impl Shape3D {
    pub(crate) fn parse(sp_pr: &Element, dpi: RenderDpi) -> Option<Self> {
        let scene = sp_pr.child_by_local("scene3d");
        let sp3d = sp_pr.child_by_local("sp3d");
        if scene.is_none() && sp3d.is_none() {
            return None;
        }
        let mut light = (0.0, -1.0);
        let mut cam_prst = "";
        let mut cam_rot = None;
        if let Some(scene) = scene {
            if let Some(cam) = scene.child_by_local("camera") {
                cam_prst = cam.attr("prst").unwrap_or("");
                if let Some(rot) = cam.child_by_local("rot") {
                    cam_rot = Some((
                        fixed_angle_rad(rot.attr("lat")),
                        fixed_angle_rad(rot.attr("lon")),
                        fixed_angle_rad(rot.attr("rev")),
                    ));
                }
            }
            if let Some(rig) = scene.child_by_local("lightRig") {
                light = light_dir(rig.attr("dir").unwrap_or("t"));
                if let Some(rot) = rig.child_by_local("rot") {
                    let rev = fixed_angle_rad(rot.attr("rev"));
                    if rev.abs() > 1e-9 {
                        let (lx, ly) = light;
                        let c = rev.cos();
                        let s = rev.sin();
                        // 屏幕坐标 y 向下，rev 按顺时针转灯光。
                        light = (lx * c + ly * s, -lx * s + ly * c);
                    }
                }
            }
        }
        let mut extrusion_px = 0.0;
        let mut contour_px = 0.0;
        let mut extrusion_color = None;
        let mut contour_color = None;
        let mut bevel_t = None;
        if let Some(sp3d) = sp3d {
            extrusion_px = emu_px_f(sp3d.attr("extrusionH"), dpi);
            contour_px = emu_px_f(sp3d.attr("contourW"), dpi);
            if let Some(clr) = sp3d.child_by_local("extrusionClr") {
                extrusion_color = resolve_color(clr);
            }
            if let Some(clr) = sp3d.child_by_local("contourClr") {
                contour_color = resolve_color(clr);
            }
            if let Some(b) = sp3d.child_by_local("bevelT") {
                let w = emu_px_f(b.attr("w"), dpi).max(0.0);
                let h = emu_px_f(b.attr("h"), dpi).max(0.0);
                if w > 0.0 || h > 0.0 {
                    let prst = b.attr("prst").unwrap_or("circle");
                    bevel_t = Some(Bevel {
                        w_px: if w > 0.0 { w } else { h },
                        h_px: if h > 0.0 { h } else { w },
                        circle: prst != "angle",
                    });
                }
            }
        }
        let extrusion_offset = extrusion_offset(cam_prst, cam_rot, extrusion_px);
        Some(Self {
            light,
            extrusion_px,
            extrusion_offset,
            extrusion_color,
            contour_px,
            contour_color,
            bevel_t,
        })
    }

    pub(crate) fn has_visible_extrusion(&self) -> bool {
        self.extrusion_px > 0.5 && self.extrusion_offset.is_some()
    }

    pub(crate) fn has_bevel(&self) -> bool {
        self.bevel_t.is_some()
    }

    pub(crate) fn has_contour(&self) -> bool {
        self.contour_px > 0.5
    }
}

fn emu_px_f(raw: Option<&str>, dpi: RenderDpi) -> f64 {
    let Some(raw) = raw else {
        return 0.0;
    };
    let Ok(emu) = raw.parse::<i64>() else {
        return 0.0;
    };
    dpi.emu_to_px_f(emu as f64)
}

fn fixed_angle_rad(raw: Option<&str>) -> f64 {
    let Some(raw) = raw else {
        return 0.0;
    };
    let Ok(v) = raw.parse::<i64>() else {
        return 0.0;
    };
    (v as f64 / 60_000.0) * std::f64::consts::PI / 180.0
}

fn light_dir(dir: &str) -> (f64, f64) {
    let s = 0.707_106_781_186_547_6;
    match dir {
        "tr" => (s, -s),
        "r" => (1.0, 0.0),
        "br" => (s, s),
        "b" => (0.0, 1.0),
        "bl" => (-s, s),
        "l" => (-1.0, 0.0),
        "tl" => (-s, -s),
        _ => (0.0, -1.0),
    }
}

fn extrusion_offset(prst: &str, rot: Option<(f64, f64, f64)>, depth: f64) -> Option<(f64, f64)> {
    if depth <= 0.5 {
        return None;
    }
    if let Some((lat, lon, _rev)) = rot {
        // 正交投影：深度沿相机转出屏幕平面。y 向下。
        let dx = depth * lon.sin() * lat.cos();
        let dy = depth * lat.sin();
        if dx.hypot(dy) > 0.5 {
            return Some((dx, dy));
        }
        if is_front_camera(prst, rot) {
            return None;
        }
    }
    match prst {
        "" | "orthographicFront" | "perspectiveFront" => None,
        "isometricOffAxis1Right" | "isometricRightUp" | "isometricRightDown" => {
            Some((depth * 0.65, depth * 0.35))
        }
        "isometricOffAxis1Left" | "isometricLeftUp" | "isometricLeftDown" => {
            Some((-depth * 0.65, depth * 0.35))
        }
        "isometricOffAxis1Top" | "isometricOffAxis2Top" | "isometricTopUp" => {
            Some((depth * 0.25, -depth * 0.65))
        }
        "isometricOffAxis1Bottom" | "isometricBottomUp" | "isometricBottomDown" => {
            Some((depth * 0.25, depth * 0.65))
        }
        "isometricOffAxis2Right" | "isometricOffAxis3Right" => Some((depth * 0.65, -depth * 0.35)),
        "isometricOffAxis2Left" | "isometricOffAxis3Left" => Some((-depth * 0.65, -depth * 0.35)),
        "obliqueRight" => Some((depth * 0.5, 0.0)),
        "obliqueLeft" => Some((-depth * 0.5, 0.0)),
        "obliqueTop" => Some((0.0, -depth * 0.5)),
        "obliqueBottom" => Some((0.0, depth * 0.5)),
        "obliqueTopRight" => Some((depth * 0.4, -depth * 0.4)),
        "obliqueTopLeft" => Some((-depth * 0.4, -depth * 0.4)),
        "obliqueBottomRight" => Some((depth * 0.4, depth * 0.4)),
        "obliqueBottomLeft" => Some((-depth * 0.4, depth * 0.4)),
        _ if prst.starts_with("isometric")
            || prst.starts_with("oblique")
            || prst.starts_with("perspective") =>
        {
            Some((depth * 0.5, depth * 0.25))
        }
        _ => None,
    }
}

fn is_front_camera(prst: &str, rot: Option<(f64, f64, f64)>) -> bool {
    if !matches!(prst, "" | "orthographicFront" | "perspectiveFront") {
        return false;
    }
    match rot {
        None => true,
        Some((lat, lon, _)) => lat.abs() < 0.05 && lon.abs() < 0.05,
    }
}

fn resolve_color(parent: &Element) -> Option<[u8; 3]> {
    for child in parent.element_children() {
        match child.local_name() {
            "srgbClr" => {
                let val = child.attr("val")?;
                if val.len() != 6 {
                    continue;
                }
                let r = u8::from_str_radix(&val[0..2], 16).ok()?;
                let g = u8::from_str_radix(&val[2..4], 16).ok()?;
                let b = u8::from_str_radix(&val[4..6], 16).ok()?;
                return Some([r, g, b]);
            }
            "prstClr" => {
                if let Some(name) = child.attr("val") {
                    if let Some(rgb) = super::outer_shadow::preset_rgb(name) {
                        return Some(rgb);
                    }
                }
            }
            "schemeClr" => {}
            _ => {}
        }
    }
    None
}

/// 在已画好的正面填充上叠顶棱台光照。
pub(crate) fn paint_bevel(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    three: &Shape3D,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    let Some(bevel) = three.bevel_t else {
        return;
    };
    let radius = ((bevel.w_px + bevel.h_px) * 0.5).max(1.0);
    let x0 = x0.max(0);
    let y0 = y0.max(0);
    let x1 = x1.min(width as i32);
    let y1 = y1.min(height as i32);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let bw = (x1 - x0) as usize;
    let bh = (y1 - y0) as usize;
    let mut dist = vec![0.0f32; bw * bh];
    // 八邻域近似距离场：内部像素到最近外部（cover=0）的距离。
    const INF: f32 = 1.0e6;
    for y in 0..bh {
        for x in 0..bw {
            let cov = cover(x0 + x as i32, y0 + y as i32);
            dist[y * bw + x] = if cov == 0 { 0.0 } else { INF };
        }
    }
    let offs = [
        (-1, 0, 1.0f32),
        (1, 0, 1.0),
        (0, -1, 1.0),
        (0, 1, 1.0),
        (-1, -1, std::f32::consts::SQRT_2),
        (1, -1, std::f32::consts::SQRT_2),
        (-1, 1, std::f32::consts::SQRT_2),
        (1, 1, std::f32::consts::SQRT_2),
    ];
    for _ in 0..((radius.ceil() as usize) + 2).min(64) {
        let mut changed = false;
        for y in 0..bh {
            for x in 0..bw {
                let i = y * bw + x;
                if dist[i] == 0.0 {
                    continue;
                }
                let mut best = dist[i];
                for (dx, dy, cost) in offs {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= bw as i32 || ny >= bh as i32 {
                        best = best.min(cost);
                        continue;
                    }
                    best = best.min(dist[ny as usize * bw + nx as usize] + cost);
                }
                if best + 1e-4 < dist[i] {
                    dist[i] = best;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let (lx, ly) = three.light;
    let lz = 0.6_f64;
    let inv = 1.0 / (lx * lx + ly * ly + lz * lz).sqrt();
    let (lx, ly, lz) = (lx * inv, ly * inv, lz * inv);
    for y in 0..bh {
        for x in 0..bw {
            let cov = cover(x0 + x as i32, y0 + y as i32);
            if cov == 0 {
                continue;
            }
            let i = y * bw + x;
            let d = dist[i] as f64;
            if d >= radius + 0.75 {
                continue;
            }
            let gx = sample_dist(&dist, bw, bh, x as i32 + 1, y as i32)
                - sample_dist(&dist, bw, bh, x as i32 - 1, y as i32);
            let gy = sample_dist(&dist, bw, bh, x as i32, y as i32 + 1)
                - sample_dist(&dist, bw, bh, x as i32, y as i32 - 1);
            let glen = (gx * gx + gy * gy).sqrt().max(1e-6);
            // 向内距离的梯度指向形内，外法线取反。
            let nx = -gx / glen;
            let ny = -gy / glen;
            let t = (d / radius).clamp(0.0, 1.0);
            let (n_in, n_z) = if bevel.circle {
                let theta = t * std::f64::consts::FRAC_PI_2;
                (theta.cos(), theta.sin())
            } else {
                (1.0 - t, t)
            };
            let ndot = (n_in * (nx * lx + ny * ly) + n_z * lz).clamp(-1.0, 1.0);
            let shade = (0.52 + 0.48 * ndot).clamp(0.35, 1.35);
            let px = x0 + x as i32;
            let py = y0 + y as i32;
            let idx = (py as usize * width as usize + px as usize) * 3;
            let base = [rgb[idx], rgb[idx + 1], rgb[idx + 2]];
            let mut out = [
                (f64::from(base[0]) * shade).round().clamp(0.0, 255.0) as u8,
                (f64::from(base[1]) * shade).round().clamp(0.0, 255.0) as u8,
                (f64::from(base[2]) * shade).round().clamp(0.0, 255.0) as u8,
            ];
            if ndot > 0.92 {
                let hi = ((ndot - 0.92) / 0.08).clamp(0.0, 1.0) * 0.25;
                for c in 0..3 {
                    out[c] = (f64::from(out[c]) * (1.0 - hi) + 255.0 * hi).round() as u8;
                }
            }
            if cov == 255 {
                rgb[idx..idx + 3].copy_from_slice(&out);
            } else {
                blend(rgb, width, height, px, py, out, cov);
            }
        }
    }
}

fn sample_dist(dist: &[f32], bw: usize, bh: usize, x: i32, y: i32) -> f64 {
    if x < 0 || y < 0 || x >= bw as i32 || y >= bh as i32 {
        return 0.0;
    }
    dist[y as usize * bw + x as usize] as f64
}

/// 把覆盖错位后先画成侧壁，正面填充之后再盖住重叠部分。
pub(crate) fn paint_extrusion(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    three: &Shape3D,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    face_color: Option<[u8; 3]>,
) {
    let Some((dx, dy)) = three.extrusion_offset else {
        return;
    };
    let color = three.extrusion_color.unwrap_or_else(|| {
        let base = face_color.unwrap_or([48, 48, 48]);
        [
            (u16::from(base[0]) * 2 / 5) as u8,
            (u16::from(base[1]) * 2 / 5) as u8,
            (u16::from(base[2]) * 2 / 5) as u8,
        ]
    });
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    let x0e = (x0 + dx.min(0.0).floor() as i32 - 1).max(0);
    let y0e = (y0 + dy.min(0.0).floor() as i32 - 1).max(0);
    let x1e = (x1 + dx.max(0.0).ceil() as i32 + 1).min(width as i32);
    let y1e = (y1 + dy.max(0.0).ceil() as i32 + 1).min(height as i32);
    for s in 1..=steps {
        let t = f64::from(s) / f64::from(steps);
        let ox = (dx * t).round() as i32;
        let oy = (dy * t).round() as i32;
        for py in y0e..y1e {
            for px in x0e..x1e {
                let cov = cover(px - ox, py - oy);
                if cov == 0 {
                    continue;
                }
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

/// 正面轮廓的近似描边。
pub(crate) fn paint_contour(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    three: &Shape3D,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    face_color: Option<[u8; 3]>,
) {
    if three.contour_px <= 0.5 {
        return;
    }
    let color = three.contour_color.or(face_color).unwrap_or([32, 32, 32]);
    let r = three.contour_px.round().max(1.0) as i32;
    let x0 = (x0 - r).max(0);
    let y0 = (y0 - r).max(0);
    let x1 = (x1 + r).min(width as i32);
    let y1 = (y1 + r).min(height as i32);
    for py in y0..y1 {
        for px in x0..x1 {
            if cover(px, py) != 0 {
                continue;
            }
            let mut hit = 0u8;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy > r * r {
                        continue;
                    }
                    hit = hit.max(cover(px + dx, py + dy));
                    if hit == 255 {
                        break;
                    }
                }
                if hit == 255 {
                    break;
                }
            }
            if hit > 0 {
                blend(rgb, width, height, px, py, color, hit);
            }
        }
    }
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
    let inv = 255 - c;
    for (k, src) in color.into_iter().enumerate() {
        let dst = u16::from(rgb[i + k]);
        rgb[i + k] = ((u16::from(src) * c + 127) / 255 + (dst * inv + 127) / 255) as u8;
    }
}

/// 轴对齐矩形的覆盖。
pub(crate) fn rect_cover(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32) -> u8 {
    if px >= x && py >= y && px < x + w && py < y + h {
        255
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_dir_top_points_up_in_pixel_space() {
        assert_eq!(light_dir("t"), (0.0, -1.0));
        assert_eq!(light_dir("b"), (0.0, 1.0));
        assert_eq!(light_dir("r"), (1.0, 0.0));
    }

    #[test]
    fn front_camera_has_no_extrusion_offset() {
        assert!(extrusion_offset("orthographicFront", None, 20.0).is_none());
        assert!(extrusion_offset("orthographicFront", Some((0.0, 0.0, 0.0)), 20.0).is_none());
        assert!(extrusion_offset("isometricOffAxis1Right", None, 20.0).is_some());
    }

    #[test]
    fn fixed_angle_degrees() {
        let q = fixed_angle_rad(Some("5400000"));
        assert!((q - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }
}
