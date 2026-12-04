//! 形状上的 `a:scene3d` / `a:sp3d` 的稳定子集。
//!
//! 正交正面相机下的顶棱台（`bevelT`）按覆盖距离场和灯光方向着色。
//! 非正面相机或带 `rot` 的挤出，先画错位的侧壁再画正面。
//! 残差不自动标通过。出现这些元素不再让整页失败。
//! 底棱台（`bevelB`）在挤出后可见的背面着色；透视相机用略微缩小的背面做锥体挤出。
//! 非正面相机会按 lat/lon/rev 把正面和挤出侧壁投影成网格，不再只平移剪影。
//! 常见材质和高光随 `prstMaterial` / `lightRig` 的 rig 变化。未覆盖的环境贴图和其余预设仍近似。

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
    pub bevel_b: Option<Bevel>,
    pub material: Material,
    pub front_camera: bool,
    pub perspective_scale: f64,
    pub cam_lat: f64,
    pub cam_lon: f64,
    pub cam_rev: f64,
    pub fov: f64,
    pub light_spec: f64,
    pub light_z: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bevel {
    pub w_px: f64,
    pub h_px: f64,
    pub circle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Material {
    Matte,
    WarmMatte,
    Plastic,
    Metal,
    SoftMetal,
    Flat,
    SoftEdge,
    DarkEdge,
    Clear,
    Powder,
}

impl Material {
    fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("").trim() {
            "metal" | "legacyMetal" => Self::Metal,
            "softmetal" => Self::SoftMetal,
            "plastic" | "legacyPlastic" => Self::Plastic,
            "clear" => Self::Clear,
            "flat" => Self::Flat,
            "warmMatte" => Self::WarmMatte,
            "softEdge" => Self::SoftEdge,
            "dkEdge" => Self::DarkEdge,
            "powder" | "translucentPowder" => Self::Powder,
            _ => Self::Matte,
        }
    }

    fn face_shade(self) -> f64 {
        match self {
            Self::Metal => 1.28,
            Self::SoftMetal => 1.18,
            Self::Plastic => 1.10,
            Self::Clear => 1.06,
            Self::Flat => 0.97,
            Self::Matte => 1.24,
            Self::WarmMatte => 1.20,
            Self::SoftEdge => 1.12,
            Self::DarkEdge => 0.88,
            Self::Powder => 1.08,
        }
    }

    fn specular(self) -> f64 {
        match self {
            Self::Metal => 0.85,
            Self::SoftMetal => 0.62,
            Self::Plastic => 0.50,
            Self::Clear => 0.72,
            Self::Flat => 0.12,
            Self::Matte => 0.28,
            Self::WarmMatte => 0.34,
            Self::SoftEdge => 0.22,
            Self::DarkEdge => 0.40,
            Self::Powder => 0.18,
        }
    }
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
        let mut scene_rig = "";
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
                scene_rig = rig.attr("rig").unwrap_or("");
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
        let mut bevel_b = None;
        let mut material = Material::Matte;
        if let Some(sp3d) = sp3d {
            extrusion_px = emu_px_f(sp3d.attr("extrusionH"), dpi);
            contour_px = emu_px_f(sp3d.attr("contourW"), dpi);
            material = Material::parse(sp3d.attr("prstMaterial"));
            if let Some(clr) = sp3d.child_by_local("extrusionClr") {
                extrusion_color = resolve_color(clr);
            }
            if let Some(clr) = sp3d.child_by_local("contourClr") {
                contour_color = resolve_color(clr);
            }
            bevel_t = parse_bevel(sp3d.child_by_local("bevelT"), dpi);
            bevel_b = parse_bevel(sp3d.child_by_local("bevelB"), dpi);
        }
        let front_camera = is_front_camera(cam_prst, cam_rot);
        let (pre_lat, pre_lon, pre_rev, persp_cam, fov) = preset_camera_angles(cam_prst);
        let (cam_lat, cam_lon, cam_rev) = match cam_rot {
            Some((lat, lon, rev)) => (lat, lon, rev),
            None => (pre_lat, pre_lon, pre_rev),
        };
        let perspective = (persp_cam || cam_prst.starts_with("perspective")) && !front_camera;
        let extrusion_offset = extrusion_offset(cam_prst, cam_rot, extrusion_px);
        let (light_spec, light_z) = rig_params(cam_prst, scene_rig);
        Some(Self {
            light,
            extrusion_px,
            extrusion_offset,
            extrusion_color,
            contour_px,
            contour_color,
            bevel_t,
            bevel_b,
            material,
            front_camera,
            perspective_scale: if perspective { 0.92 } else { 1.0 },
            cam_lat,
            cam_lon,
            cam_rev,
            fov: if perspective { fov } else { 0.0 },
            light_spec,
            light_z,
        })
    }

    pub(crate) fn has_visible_extrusion(&self) -> bool {
        self.extrusion_px > 0.5 && (!self.front_camera || self.extrusion_offset.is_some())
    }

    pub(crate) fn projects_mesh(&self) -> bool {
        !self.front_camera
            && (self.cam_lat.abs() + self.cam_lon.abs() + self.cam_rev.abs() > 0.02
                || self.fov > 1e-6)
    }

    pub(crate) fn has_bevel(&self) -> bool {
        self.bevel_t.is_some()
    }

    pub(crate) fn has_bevel_b(&self) -> bool {
        self.bevel_b.is_some()
    }

    pub(crate) fn has_contour(&self) -> bool {
        self.contour_px > 0.5
    }
}

fn parse_bevel(el: Option<&Element>, dpi: RenderDpi) -> Option<Bevel> {
    let b = el?;
    let w = emu_px_f(b.attr("w"), dpi).max(0.0);
    let h = emu_px_f(b.attr("h"), dpi).max(0.0);
    if w <= 0.0 && h <= 0.0 {
        return None;
    }
    let prst = b.attr("prst").unwrap_or("circle");
    Some(Bevel {
        w_px: if w > 0.0 { w } else { h },
        h_px: if h > 0.0 { h } else { w },
        circle: prst != "angle",
    })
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
        "perspectiveRight" => Some((-depth * 0.30, 0.0)),
        "perspectiveLeft" => Some((depth * 0.30, 0.0)),
        "perspectiveAbove" | "perspectiveRelaxed" | "perspectiveRelaxedModerately" => {
            Some((0.0, depth * 0.35))
        }
        "perspectiveBelow" => Some((0.0, -depth * 0.35)),
        "perspectiveAboveLeftFacing" => Some((-depth * 0.25, depth * 0.25)),
        "perspectiveAboveRightFacing" => Some((depth * 0.25, depth * 0.25)),
        "perspectiveBelowLeftFacing" => Some((-depth * 0.25, -depth * 0.25)),
        "perspectiveBelowRightFacing" => Some((depth * 0.25, -depth * 0.25)),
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

/// 正面相机下按材质给已填充的面做整体着色。
pub(crate) fn paint_material_face(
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
    let shade = three.material.face_shade();
    if (shade - 1.0).abs() < 0.01 {
        return;
    }
    let x0 = x0.max(0);
    let y0 = y0.max(0);
    let x1 = x1.min(width as i32);
    let y1 = y1.min(height as i32);
    for py in y0..y1 {
        for px in x0..x1 {
            if cover(px, py) == 0 {
                continue;
            }
            let idx = (py as usize * width as usize + px as usize) * 3;
            for c in 0..3 {
                rgb[idx + c] = (f64::from(rgb[idx + c]) * shade).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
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
    paint_bevel_at(
        rgb, width, height, three, bevel, 0.0, 0.0, x0, y0, x1, y1, cover,
    );
}

/// 在挤出后的背面叠底棱台。
pub(crate) fn paint_bevel_back(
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
    let Some(bevel) = three.bevel_b else {
        return;
    };
    let Some((ox, oy)) = three.extrusion_offset else {
        return;
    };
    paint_bevel_at(
        rgb, width, height, three, bevel, ox, oy, x0, y0, x1, y1, cover,
    );
}

fn paint_bevel_at(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    three: &Shape3D,
    bevel: Bevel,
    ox: f64,
    oy: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    let oxi = ox.round() as i32;
    let oyi = oy.round() as i32;
    let cover = |px: i32, py: i32| cover(px - oxi, py - oyi);
    let x0 = x0 + oxi;
    let y0 = y0 + oyi;
    let x1 = x1 + oxi;
    let y1 = y1 + oyi;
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
    let lz = three.light_z;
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
            let spec = three.material.specular() * three.light_spec;
            let shade = (0.52 + 0.48 * ndot).clamp(0.35, 1.15 + 0.4 * spec);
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
                let hi = ((ndot - 0.92) / 0.08).clamp(0.0, 1.0) * (0.25 + 0.65 * spec);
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
    let scale_back = three.perspective_scale.clamp(0.5, 1.0);
    let cx = (x0 + x1) as f64 * 0.5;
    let cy = (y0 + y1) as f64 * 0.5;
    let taper = (1.0 - scale_back).abs() > 1e-6;
    let x0e = (x0 + dx.min(0.0).floor() as i32 - 2).max(0);
    let y0e = (y0 + dy.min(0.0).floor() as i32 - 2).max(0);
    let x1e = (x1 + dx.max(0.0).ceil() as i32 + 2).min(width as i32);
    let y1e = (y1 + dy.max(0.0).ceil() as i32 + 2).min(height as i32);
    for s in 1..=steps {
        let t = f64::from(s) / f64::from(steps);
        let ox = (dx * t).round() as i32;
        let oy = (dy * t).round() as i32;
        let scale = 1.0 - (1.0 - scale_back) * t;
        for py in y0e..y1e {
            for px in x0e..x1e {
                let cov = if !taper {
                    cover(px - ox, py - oy)
                } else {
                    let lx = (px as f64 - f64::from(ox) - cx) / scale + cx;
                    let ly = (py as f64 - f64::from(oy) - cy) / scale + cy;
                    cover(lx.round() as i32, ly.round() as i32)
                };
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

fn preset_camera_angles(prst: &str) -> (f64, f64, f64, bool, f64) {
    let deg = std::f64::consts::PI / 180.0;
    let (lat, lon, rev, persp) = match prst {
        "" | "orthographicFront" => (0.0, 0.0, 0.0, false),
        "perspectiveFront" => (0.0, 0.0, 0.0, true),
        "isometricOffAxis1Right" => (-17.0, 29.0, 0.0, false),
        "isometricOffAxis1Left" => (-17.0, -29.0, 0.0, false),
        "isometricOffAxis1Top" => (29.0, 0.0, 0.0, false),
        "isometricOffAxis2Right" => (17.0, 29.0, 0.0, false),
        "isometricOffAxis2Left" => (17.0, -29.0, 0.0, false),
        "isometricOffAxis2Top" => (-29.0, 0.0, 0.0, false),
        "isometricOffAxis3Right" => (-17.0, 29.0, 0.0, false),
        "isometricOffAxis3Left" => (-17.0, -29.0, 0.0, false),
        "isometricOffAxis3Bottom" => (-29.0, 0.0, 0.0, false),
        "isometricOffAxis4Right" => (17.0, 29.0, 0.0, false),
        "isometricOffAxis4Left" => (17.0, -29.0, 0.0, false),
        "isometricOffAxis4Bottom" => (29.0, 0.0, 0.0, false),
        "isometricRightUp" | "isometricRightDown" => (-20.0, 35.0, 0.0, false),
        "isometricLeftUp" | "isometricLeftDown" => (-20.0, -35.0, 0.0, false),
        "isometricTopUp" | "isometricTopDown" => (35.0, 20.0, 0.0, false),
        "isometricBottomUp" | "isometricBottomDown" => (-35.0, 20.0, 0.0, false),
        "obliqueRight" => (0.0, 30.0, 0.0, false),
        "obliqueLeft" => (0.0, -30.0, 0.0, false),
        "obliqueTop" => (30.0, 0.0, 0.0, false),
        "obliqueBottom" => (-30.0, 0.0, 0.0, false),
        "obliqueTopRight" => (25.0, 25.0, 0.0, false),
        "obliqueTopLeft" => (25.0, -25.0, 0.0, false),
        "obliqueBottomRight" => (-25.0, 25.0, 0.0, false),
        "obliqueBottomLeft" => (-25.0, -25.0, 0.0, false),
        "perspectiveRight" => (0.0, 17.0, 0.0, true),
        "perspectiveLeft" => (0.0, -17.0, 0.0, true),
        "perspectiveAbove" | "perspectiveRelaxed" | "perspectiveRelaxedModerately" => {
            (20.0, 0.0, 0.0, true)
        }
        "perspectiveBelow" => (-20.0, 0.0, 0.0, true),
        "perspectiveAboveLeftFacing" => (18.0, -15.0, 0.0, true),
        "perspectiveAboveRightFacing" => (18.0, 15.0, 0.0, true),
        "perspectiveBelowLeftFacing" => (-18.0, -15.0, 0.0, true),
        "perspectiveBelowRightFacing" => (-18.0, 15.0, 0.0, true),
        _ if prst.starts_with("isometric") => (-17.0, 29.0, 0.0, false),
        _ if prst.starts_with("oblique") => (0.0, 25.0, 0.0, false),
        _ if prst.starts_with("perspective") => (12.0, 12.0, 0.0, true),
        _ => (0.0, 0.0, 0.0, false),
    };
    // perspectiveRight/Left 官方几乎无近大远小，只用经度偏移。
    let fov_out = match prst {
        "perspectiveRight" | "perspectiveLeft" => 0.0,
        _ if persp => 12.0 * deg,
        _ => 0.0,
    };
    (lat * deg, lon * deg, rev * deg, persp, fov_out)
}

fn rig_params(_cam_prst: &str, rig: &str) -> (f64, f64) {
    match rig {
        "harsh" | "legacyHarsh1" | "legacyHarsh2" | "legacyHarsh3" | "legacyHarsh4" => (1.35, 0.42),
        "soft" | "flood" | "glow" | "legacyFlat1" | "legacyFlat2" | "legacyFlat3"
        | "legacyFlat4" => (0.70, 0.85),
        "bright" | "sunrise" | "sunset" => (1.15, 0.70),
        "candle" | "morning" => (0.90, 0.55),
        "balanced" | "threePt" | "legacyNormal1" | "legacyNormal2" | "legacyNormal3"
        | "legacyNormal4" | "" => (1.0, 0.6),
        _ => (1.0, 0.6),
    }
}

fn rotate_cam(x: f64, y: f64, z: f64, three: &Shape3D) -> (f64, f64, f64) {
    let (lat, lon, rev) = (three.cam_lat, three.cam_lon, three.cam_rev);
    let (cl, sl) = (lon.cos(), lon.sin());
    let (x, z) = (x * cl + z * sl, -x * sl + z * cl);
    let (ca, sa) = (lat.cos(), lat.sin());
    let (y, z) = (y * ca - z * sa, y * sa + z * ca);
    let (cr, sr) = (rev.cos(), rev.sin());
    let (x, y) = (x * cr - y * sr, x * sr + y * cr);
    (x, y, z)
}

fn project_cam(x: f64, y: f64, z: f64, three: &Shape3D, cx: f64, cy: f64) -> (f64, f64) {
    let (x, y, z) = rotate_cam(x, y, z, three);
    if three.fov > 1e-6 {
        let half = (three.fov * 0.5).tan().max(1e-6);
        // 把 z=0 的正面保持约 1:1，远处（z<0）缩小。
        let d = 80.0 / half;
        let w = d / (d - z).max(d * 0.15);
        (cx + x * w, cy + y * w)
    } else {
        (cx + x, cy + y)
    }
}

fn unproject_plane(
    sx: f64,
    sy: f64,
    plane_z: f64,
    three: &Shape3D,
    cx: f64,
    cy: f64,
) -> Option<(f64, f64)> {
    if three.fov > 1e-6 {
        let mut x = sx - cx;
        let mut y = sy - cy;
        for _ in 0..6 {
            let (px, py) = project_cam(x, y, plane_z, three, cx, cy);
            let (qx, qy) = project_cam(x + 1.0, y, plane_z, three, cx, cy);
            let (rx, ry) = project_cam(x, y + 1.0, plane_z, three, cx, cy);
            let a = qx - px;
            let b = rx - px;
            let c = qy - py;
            let d = ry - py;
            let det = a * d - b * c;
            if det.abs() < 1e-9 {
                return None;
            }
            let ex = sx - px;
            let ey = sy - py;
            x += (ex * d - b * ey) / det;
            y += (a * ey - ex * c) / det;
        }
        return Some((cx + x, cy + y));
    }
    // 正交：把屏幕位移通过旋转在 z=plane_z 平面上的 2×2 线性部分求逆。
    let (e1x, e1y, _) = rotate_cam(1.0, 0.0, 0.0, three);
    let (e2x, e2y, _) = rotate_cam(0.0, 1.0, 0.0, three);
    let (ozx, ozy, _) = rotate_cam(0.0, 0.0, plane_z, three);
    let a = e1x;
    let b = e2x;
    let c = e1y;
    let d = e2y;
    let det = a * d - b * c;
    if det.abs() < 1e-9 {
        return None;
    }
    let px = sx - cx - ozx;
    let py = sy - cy - ozy;
    let lx = (px * d - b * py) / det;
    let ly = (a * py - px * c) / det;
    Some((cx + lx, cy + ly))
}

/// 非正面相机：把二维覆盖沿相机转成正面/侧壁/背面网格。
pub(crate) fn paint_projected_mesh(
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
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let cx = (x0 + x1) as f64 * 0.5;
    let cy = (y0 + y1) as f64 * 0.5;
    let depth = if three.extrusion_px > 0.5 {
        three.extrusion_px
    } else {
        0.0
    };
    let face = face_color.unwrap_or([48, 48, 48]);
    let side_base = three.extrusion_color.unwrap_or([
        (u16::from(face[0]) * 2 / 5) as u8,
        (u16::from(face[1]) * 2 / 5) as u8,
        (u16::from(face[2]) * 2 / 5) as u8,
    ]);
    let mut corners = Vec::new();
    for &(x, y) in &[
        (x0 as f64, y0 as f64),
        (x1 as f64, y0 as f64),
        (x1 as f64, y1 as f64),
        (x0 as f64, y1 as f64),
    ] {
        corners.push(project_cam(x - cx, y - cy, 0.0, three, cx, cy));
        if depth > 0.5 {
            corners.push(project_cam(x - cx, y - cy, -depth, three, cx, cy));
        }
    }
    let pad = 3.0;
    let sx0 = corners
        .iter()
        .map(|p| p.0)
        .fold(f64::INFINITY, f64::min)
        .floor() as i32
        - 2;
    let sy0 = corners
        .iter()
        .map(|p| p.1)
        .fold(f64::INFINITY, f64::min)
        .floor() as i32
        - 2;
    let sx1 = corners
        .iter()
        .map(|p| p.0)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil() as i32
        + 2;
    let sy1 = corners
        .iter()
        .map(|p| p.1)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil() as i32
        + 2;
    let _ = pad;
    if depth > 0.5 {
        let steps = (depth.ceil() as i32 + 2).max(2);
        let (lx, ly) = three.light;
        let lz = three.light_z;
        let lin = 1.0 / (lx * lx + ly * ly + lz * lz).sqrt().max(1e-9);
        let (lx, ly, lz) = (lx * lin, ly * lin, lz * lin);
        for py in y0..y1 {
            for px in x0..x1 {
                let cov = cover(px, py);
                if cov == 0 {
                    continue;
                }
                let ux = px as f64 + 0.5 - cx;
                let uy = py as f64 + 0.5 - cy;
                let (fx, fy) = project_cam(ux, uy, 0.0, three, cx, cy);
                let (bx, by) = project_cam(ux, uy, -depth, three, cx, cy);
                // 用覆盖梯度估平面外法线，再与挤出轴叉乘得到侧壁法线。
                let gx = i16::from(cover(px + 1, py)) - i16::from(cover(px - 1, py));
                let gy = i16::from(cover(px, py + 1)) - i16::from(cover(px, py - 1));
                let (nx, ny, nz) = if gx == 0 && gy == 0 {
                    (0.0, 0.0, 1.0)
                } else {
                    let (wx, wy, wz) = rotate_cam(gx as f64, gy as f64, 0.0, three);
                    let (ex, ey, ez) = rotate_cam(0.0, 0.0, -1.0, three);
                    let (sx, sy, sz) = (wy * ez - wz * ey, wz * ex - wx * ez, wx * ey - wy * ex);
                    let sl = (sx * sx + sy * sy + sz * sz).sqrt().max(1e-9);
                    (sx / sl, sy / sl, sz / sl)
                };
                let ndot = (nx * lx + ny * ly + nz * lz).clamp(-1.0, 1.0);
                let shade = (0.35 + 0.75 * ndot.max(0.0)).clamp(0.2, 1.15);
                let color = [
                    (f64::from(side_base[0]) * shade).round().clamp(0.0, 255.0) as u8,
                    (f64::from(side_base[1]) * shade).round().clamp(0.0, 255.0) as u8,
                    (f64::from(side_base[2]) * shade).round().clamp(0.0, 255.0) as u8,
                ];
                for s in 0..=steps {
                    let t = f64::from(s) / f64::from(steps);
                    let x = fx + (bx - fx) * t;
                    let y = fy + (by - fy) * t;
                    blend(
                        rgb,
                        width,
                        height,
                        x.round() as i32,
                        y.round() as i32,
                        color,
                        cov,
                    );
                }
            }
        }
        if three.has_bevel_b() {
            let back_cover = |px: i32, py: i32| -> u8 {
                let Some((ux, uy)) =
                    unproject_plane(px as f64 + 0.5, py as f64 + 0.5, -depth, three, cx, cy)
                else {
                    return 0;
                };
                cover(ux.floor() as i32, uy.floor() as i32)
            };
            paint_bevel_at(
                rgb,
                width,
                height,
                three,
                three.bevel_b.unwrap(),
                0.0,
                0.0,
                sx0,
                sy0,
                sx1,
                sy1,
                back_cover,
            );
        }
    }
    let front_cover = |px: i32, py: i32| -> u8 {
        let Some((ux, uy)) = unproject_plane(px as f64 + 0.5, py as f64 + 0.5, 0.0, three, cx, cy)
        else {
            return 0;
        };
        cover(ux.floor() as i32, uy.floor() as i32)
    };
    for py in sy0.max(0)..sy1.min(height as i32) {
        for px in sx0.max(0)..sx1.min(width as i32) {
            let cov = front_cover(px, py);
            if cov == 0 {
                continue;
            }
            if cov == 255 {
                let i = (py as usize * width as usize + px as usize) * 3;
                rgb[i..i + 3].copy_from_slice(&face);
            } else {
                blend(rgb, width, height, px, py, face, cov);
            }
        }
    }
    paint_material_face(rgb, width, height, three, sx0, sy0, sx1, sy1, front_cover);
    if three.has_bevel() {
        paint_bevel(rgb, width, height, three, sx0, sy0, sx1, sy1, front_cover);
    }
    if three.has_contour() {
        paint_contour(
            rgb,
            width,
            height,
            three,
            sx0,
            sy0,
            sx1,
            sy1,
            front_cover,
            face_color,
        );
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
    fn perspective_right_offsets_left() {
        let (dx, dy) = extrusion_offset("perspectiveRight", None, 20.0).unwrap();
        assert!(dx < -4.0, "{dx}");
        assert!(dy.abs() < 1e-9, "{dy}");
    }

    #[test]
    fn material_parse_and_highlights() {
        assert_eq!(Material::parse(Some("metal")), Material::Metal);
        assert_eq!(Material::parse(Some("warmMatte")), Material::WarmMatte);
        assert_eq!(Material::parse(Some("dkEdge")), Material::DarkEdge);
        assert_eq!(Material::parse(Some("softmetal")), Material::SoftMetal);
        assert!(Material::Metal.specular() > Material::Matte.specular());
        assert!(Material::Flat.specular() < Material::Plastic.specular());
        assert!(Material::DarkEdge.face_shade() < Material::Matte.face_shade());
    }

    #[test]
    fn fixed_angle_degrees() {
        let q = fixed_angle_rad(Some("5400000"));
        assert!((q - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    fn sample_iso() -> Shape3D {
        Shape3D {
            light: (0.0, -1.0),
            extrusion_px: 48.0,
            extrusion_offset: Some((31.0, 17.0)),
            extrusion_color: Some([0, 0, 0]),
            contour_px: 0.0,
            contour_color: None,
            bevel_t: None,
            bevel_b: None,
            material: Material::Matte,
            front_camera: false,
            perspective_scale: 1.0,
            cam_lat: -17.0 * std::f64::consts::PI / 180.0,
            cam_lon: 29.0 * std::f64::consts::PI / 180.0,
            cam_rev: 0.0,
            fov: 0.0,
            light_spec: 1.0,
            light_z: 0.6,
        }
    }

    #[test]
    fn isometric_offaxis1_right_projects_front_and_back() {
        let three = sample_iso();
        let cx = 192.0 + 40.0;
        let cy = 96.0 + 40.0;
        // 框 (192,96)-(272,176)，正面右上接近官方 (267,93)，左下接近 (196,179)。
        let tr = project_cam(40.0, -40.0, 0.0, &three, cx, cy);
        let bl = project_cam(-40.0, 40.0, 0.0, &three, cx, cy);
        let back_tl = project_cam(-40.0, -40.0, -48.0, &three, cx, cy);
        assert!(
            (tr.0 - 267.0).abs() < 2.0 && (tr.1 - 92.0).abs() < 3.0,
            "{tr:?}"
        );
        assert!(
            (bl.0 - 197.0).abs() < 2.0 && (bl.1 - 180.0).abs() < 3.0,
            "{bl:?}"
        );
        assert!(back_tl.0 < 178.0 && back_tl.1 < 94.0, "{back_tl:?}");
        assert!(three.projects_mesh());
    }
}
