//! 把 DrawingML 的 `pathLst` 和公式求成可填充的折线层。
//!
//! 用于常见预设的官方路径定义（含圆环箭头、动作按钮、齿轮、印章、选项卡形、漏斗、图表标记及同批接入的常见形状）和幻灯片里较简单的 `custGeom`。
//! 不能求值或不能识别的命令仍让整页失败。接近 Office，残差不自动标通过。

use std::collections::HashMap;

use crate::error::{Error, ErrorKind};
use crate::xml::{Document, Element};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FillShade {
    None,
    Norm,
    Lighten,
    LightenLess,
    Darken,
    DarkenLess,
}

#[derive(Clone, Debug)]
pub(crate) struct GeomLayer {
    pub rings: Vec<Vec<(f64, f64)>>,
    pub strokes: Vec<Vec<(f64, f64)>>,
    pub fill: FillShade,
}

fn unsupported() -> Error {
    Error::new(ErrorKind::SlideImageUnsupported)
}

pub(crate) fn shade_rgb(color: [u8; 3], shade: FillShade) -> [u8; 3] {
    let t = match shade {
        FillShade::None | FillShade::Norm => return color,
        FillShade::Lighten => 0.4,
        FillShade::LightenLess => 0.2,
        FillShade::Darken => 0.4,
        FillShade::DarkenLess => 0.2,
    };
    let toward = match shade {
        FillShade::Darken | FillShade::DarkenLess => 0.0,
        _ => 255.0,
    };
    let mix = |c: u8| {
        (f64::from(c) * (1.0 - t) + toward * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [mix(color[0]), mix(color[1]), mix(color[2])]
}

/// 按官方路径定义画未列出的常见预设。文档里的 adj 会覆盖默认值。
pub(crate) fn official_preset_layers(
    prst: &str,
    w: f64,
    h: f64,
    geom: Option<&Element>,
) -> Option<Result<Vec<GeomLayer>, Error>> {
    let def = official_def(prst)?;
    Some(eval_geom(def, w, h, geom))
}

/// 漏斗原生填充用的一段路径。坐标是量化后的局部设备像素。
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum FunnelSeg {
    Line {
        from: (f64, f64),
        to: (f64, f64),
    },
    Cubic {
        p0: (f64, f64),
        p1: (f64, f64),
        p2: (f64, f64),
        p3: (f64, f64),
    },
}

/// 按官方漏斗导引，在量化后的宽高上生成内外轮廓的三次曲线。
/// 不改 `append_arc` 的折线路径，也不改其它预设。
#[cfg(any(windows, test))]
pub(crate) fn funnel_curve_figures(
    w: f64,
    h: f64,
    geom: Option<&Element>,
) -> Option<Vec<Vec<FunnelSeg>>> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let def = official_def("funnel")?;
    let mut guides = builtin_guides(w, h);
    apply_gd_list(&mut guides, def.child_by_local("avLst")).ok()?;
    if let Some(file) = geom {
        apply_gd_list(&mut guides, file.child_by_local("avLst")).ok()?;
    }
    apply_gd_list(&mut guides, def.child_by_local("gdLst")).ok()?;
    let list = def.child_by_local("pathLst")?;
    let path = list.child_by_local("path")?;
    eval_funnel_curve_path(path, &guides).ok()
}

/// 把 DrawingML 极角换成椭圆参数角。`rx`、`ry` 是当前弧的半径。
#[cfg(any(windows, test))]
fn polar_to_param(rx: f64, ry: f64, polar: f64) -> f64 {
    (rx * polar.sin()).atan2(ry * polar.cos())
}

/// 从参数角起点沿扫掠方向每 90° 切一段三次贝塞尔，末段保留剩余角度。
#[cfg(any(windows, test))]
fn arc_cubics(cx: f64, cy: f64, rx: f64, ry: f64, st: f64, sw: f64) -> Option<Vec<FunnelSeg>> {
    if rx.abs() < 1e-9 || ry.abs() < 1e-9 {
        return None;
    }
    let start = emu_rad(st);
    let sweep = emu_rad(sw);
    if !start.is_finite() || !sweep.is_finite() || sweep.abs() < 1e-12 {
        return None;
    }
    let a = polar_to_param(rx, ry, start);
    let mut b = polar_to_param(rx, ry, start + sweep);
    if sweep > 0.0 && b <= a {
        b += std::f64::consts::TAU;
    } else if sweep < 0.0 && b >= a {
        b -= std::f64::consts::TAU;
    }
    if sweep.abs() > std::f64::consts::TAU - 1e-8 {
        b = a + sweep.signum() * std::f64::consts::TAU;
    }
    let span = b - a;
    let step = (std::f64::consts::FRAC_PI_2).copysign(span);
    let n = ((span.abs() / std::f64::consts::FRAC_PI_2) - 1e-9)
        .ceil()
        .max(1.0) as usize;
    let mut cuts = Vec::with_capacity(n + 1);
    cuts.push(a);
    for i in 1..n {
        cuts.push(a + step * (i as f64));
    }
    cuts.push(b);
    let mut out = Vec::with_capacity(cuts.len().saturating_sub(1));
    for pair in cuts.windows(2) {
        let l = pair[0];
        let r = pair[1];
        let k = 4.0 / 3.0 * ((r - l) / 4.0).tan();
        let v = (cx + rx * l.cos(), cy + ry * l.sin());
        let w = (cx + rx * r.cos(), cy + ry * r.sin());
        let c = (v.0 - k * rx * l.sin(), v.1 + k * ry * l.cos());
        let d = (w.0 + k * rx * r.sin(), w.1 - k * ry * r.cos());
        if ![v.0, v.1, c.0, c.1, d.0, d.1, w.0, w.1]
            .into_iter()
            .all(f64::is_finite)
        {
            return None;
        }
        out.push(FunnelSeg::Cubic {
            p0: v,
            p1: c,
            p2: d,
            p3: w,
        });
    }
    Some(out)
}

#[cfg(any(windows, test))]
fn eval_funnel_curve_path(
    path: &Element,
    guides: &HashMap<String, f64>,
) -> Result<Vec<Vec<FunnelSeg>>, Error> {
    let mut figures = Vec::new();
    let mut cur: Vec<FunnelSeg> = Vec::new();
    let mut pen: Option<(f64, f64)> = None;
    for child in path.element_children() {
        match child.local_name() {
            "moveTo" => {
                if !cur.is_empty() {
                    figures.push(std::mem::take(&mut cur));
                }
                let p = pt(child, guides, 1.0, 1.0, false, false)?;
                pen = Some(p);
            }
            "lnTo" => {
                let to = pt(child, guides, 1.0, 1.0, false, false)?;
                let from = pen.ok_or_else(unsupported)?;
                cur.push(FunnelSeg::Line { from, to });
                pen = Some(to);
            }
            "arcTo" => {
                let wr = coord_scaled(child.attr("wR"), guides, 1.0, false)?;
                let hr = coord_scaled(child.attr("hR"), guides, 1.0, false)?;
                let st = coord_scaled(child.attr("stAng"), guides, 1.0, false)?;
                let sw = coord_scaled(child.attr("swAng"), guides, 1.0, false)?;
                let (sx, sy) = pen.ok_or_else(unsupported)?;
                let (dx, dy) = ellipse_offset(wr, hr, st);
                let cubics =
                    arc_cubics(sx - dx, sy - dy, wr, hr, st, sw).ok_or_else(unsupported)?;
                if let Some(FunnelSeg::Cubic { p3, .. }) = cubics.last() {
                    pen = Some(*p3);
                }
                cur.extend(cubics);
            }
            "close" => {
                if !cur.is_empty() {
                    figures.push(std::mem::take(&mut cur));
                }
                pen = None;
            }
            _ => return Err(unsupported()),
        }
    }
    if !cur.is_empty() {
        figures.push(cur);
    }
    if figures.len() < 2 {
        return Err(unsupported());
    }
    Ok(figures)
}

/// 解析 `spPr` 上的 `custGeom`。没有自定义路径时返回 `Ok(None)`。
pub(crate) fn cust_geom_layers(
    sp_pr: &Element,
    w: f64,
    h: f64,
) -> Result<Option<Vec<GeomLayer>>, Error> {
    let Some(cust) = sp_pr.child_by_local("custGeom") else {
        return Ok(None);
    };
    Ok(Some(eval_geom(cust, w, h, Some(cust))?))
}

fn official_def(prst: &str) -> Option<&'static Element> {
    static DEFS: std::sync::OnceLock<Document> = std::sync::OnceLock::new();
    let doc = DEFS.get_or_init(|| {
        crate::xml::parse(include_bytes!("preset_path_defs.xml"))
            .expect("preset_path_defs.xml must parse")
    });
    doc.root.child_by_local(prst)
}

fn eval_geom(
    root: &Element,
    w: f64,
    h: f64,
    file_geom: Option<&Element>,
) -> Result<Vec<GeomLayer>, Error> {
    if w <= 0.0 || h <= 0.0 {
        return Ok(Vec::new());
    }
    let mut guides = builtin_guides(w, h);
    apply_gd_list(&mut guides, root.child_by_local("avLst"))?;
    if let Some(file) = file_geom {
        apply_gd_list(&mut guides, file.child_by_local("avLst"))?;
    }
    apply_gd_list(&mut guides, root.child_by_local("gdLst"))?;
    let Some(list) = root.child_by_local("pathLst") else {
        return Err(unsupported());
    };
    let mut layers = Vec::new();
    for path in list.children_by_local("path") {
        layers.push(eval_path(path, w, h, &guides)?);
    }
    if layers.is_empty() {
        return Err(unsupported());
    }
    Ok(layers)
}

fn builtin_guides(w: f64, h: f64) -> HashMap<String, f64> {
    let ss = w.min(h);
    let ls = w.max(h);
    let mut g = HashMap::new();
    let put = |g: &mut HashMap<String, f64>, k: &str, v: f64| {
        g.insert(k.to_string(), v);
    };
    put(&mut g, "w", w);
    put(&mut g, "h", h);
    put(&mut g, "l", 0.0);
    put(&mut g, "t", 0.0);
    put(&mut g, "r", w);
    put(&mut g, "b", h);
    put(&mut g, "wd2", w / 2.0);
    put(&mut g, "wd3", w / 3.0);
    put(&mut g, "wd4", w / 4.0);
    put(&mut g, "wd5", w / 5.0);
    put(&mut g, "wd6", w / 6.0);
    put(&mut g, "wd8", w / 8.0);
    put(&mut g, "wd10", w / 10.0);
    put(&mut g, "wd32", w / 32.0);
    put(&mut g, "hd2", h / 2.0);
    put(&mut g, "hd3", h / 3.0);
    put(&mut g, "hd4", h / 4.0);
    put(&mut g, "hd5", h / 5.0);
    put(&mut g, "hd6", h / 6.0);
    put(&mut g, "hd8", h / 8.0);
    put(&mut g, "hd10", h / 10.0);
    put(&mut g, "hd32", h / 32.0);
    put(&mut g, "hc", w / 2.0);
    put(&mut g, "vc", h / 2.0);
    put(&mut g, "ls", ls);
    put(&mut g, "ss", ss);
    put(&mut g, "ssd2", ss / 2.0);
    put(&mut g, "ssd4", ss / 4.0);
    put(&mut g, "ssd6", ss / 6.0);
    put(&mut g, "ssd8", ss / 8.0);
    put(&mut g, "ssd16", ss / 16.0);
    put(&mut g, "ssd32", ss / 32.0);
    put(&mut g, "cd2", 10_800_000.0);
    put(&mut g, "cd4", 5_400_000.0);
    put(&mut g, "cd8", 2_700_000.0);
    put(&mut g, "3cd4", 16_200_000.0);
    put(&mut g, "3cd8", 8_100_000.0);
    put(&mut g, "5cd8", 13_500_000.0);
    put(&mut g, "7cd8", 18_900_000.0);
    g
}

fn apply_gd_list(guides: &mut HashMap<String, f64>, list: Option<&Element>) -> Result<(), Error> {
    let Some(list) = list else {
        return Ok(());
    };
    for gd in list.element_children() {
        if gd.local_name() != "gd" {
            continue;
        }
        let Some(name) = gd.attr("name") else {
            return Err(unsupported());
        };
        let Some(fmla) = gd.attr("fmla") else {
            return Err(unsupported());
        };
        let value = eval_fmla(fmla, guides)?;
        guides.insert(name.to_string(), value);
    }
    Ok(())
}

fn eval_fmla(fmla: &str, guides: &HashMap<String, f64>) -> Result<f64, Error> {
    let mut parts = fmla.split_whitespace();
    let Some(op) = parts.next() else {
        return Err(unsupported());
    };
    let args: Vec<f64> = parts
        .map(|tok| eval_token(tok, guides))
        .collect::<Result<Vec<_>, _>>()?;
    let get = |i: usize| args.get(i).copied().ok_or_else(unsupported);
    let out = match op {
        "val" => get(0)?,
        "*/" => div(get(0)? * get(1)?, get(2)?),
        "+-" => get(0)? + get(1)? - get(2)?,
        "+/" => div(get(0)? + get(1)?, get(2)?),
        "?:" => {
            if get(0)? > 0.0 {
                get(1)?
            } else {
                get(2)?
            }
        }
        "pin" => get(1)?.max(get(0)?).min(get(2)?),
        "abs" => get(0)?.abs(),
        "sqrt" => {
            let v = get(0)?;
            if v < 0.0 {
                0.0
            } else {
                v.sqrt()
            }
        }
        "max" => get(0)?.max(get(1)?),
        "min" => get(0)?.min(get(1)?),
        "mod" => {
            let (x, y, z) = (get(0)?, get(1)?, get(2)?);
            (x * x + y * y + z * z).sqrt()
        }
        "cos" => get(0)? * emu_rad(get(1)?).cos(),
        "sin" => get(0)? * emu_rad(get(1)?).sin(),
        "tan" => get(0)? * emu_rad(get(1)?).tan(),
        "at2" => atan2_emu(get(0)?, get(1)?),
        "cat2" => get(0)? * atan2_emu(get(1)?, get(2)?).to_radians_like().cos(),
        "sat2" => get(0)? * atan2_emu(get(1)?, get(2)?).to_radians_like().sin(),
        _ => return Err(unsupported()),
    };
    if !out.is_finite() {
        return Err(unsupported());
    }
    Ok(out)
}

trait AngCos {
    fn to_radians_like(self) -> f64;
}
impl AngCos for f64 {
    fn to_radians_like(self) -> f64 {
        emu_rad(self)
    }
}

fn atan2_emu(x: f64, y: f64) -> f64 {
    y.atan2(x) * 10_800_000.0 / std::f64::consts::PI
}

fn div(num: f64, den: f64) -> f64 {
    if den.abs() < 1e-18 {
        0.0
    } else {
        num / den
    }
}

fn eval_token(tok: &str, guides: &HashMap<String, f64>) -> Result<f64, Error> {
    if let Some(v) = guides.get(tok) {
        return Ok(*v);
    }
    tok.parse::<f64>().map_err(|_| unsupported())
}

fn eval_path(
    path: &Element,
    shape_w: f64,
    shape_h: f64,
    guides: &HashMap<String, f64>,
) -> Result<GeomLayer, Error> {
    let path_w = path
        .attr("w")
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| *v > 0.0);
    let path_h = path
        .attr("h")
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| *v > 0.0);
    let sx = match path_w {
        Some(pw) => shape_w / pw,
        None => 1.0,
    };
    let sy = match path_h {
        Some(ph) => shape_h / ph,
        None => 1.0,
    };
    let fill = parse_fill(path.attr("fill"));
    let stroke = path.attr("stroke") != Some("false") && path.attr("stroke") != Some("0");
    let mut rings = Vec::new();
    let mut strokes = Vec::new();
    let mut cur: Vec<(f64, f64)> = Vec::new();
    let mut start: Option<(f64, f64)> = None;

    for child in path.element_children() {
        match child.local_name() {
            "moveTo" => {
                finish_subpath(&mut rings, &mut strokes, &mut cur, fill, stroke, false);
                let p = pt(child, guides, sx, sy, path_w.is_some(), path_h.is_some())?;
                cur = vec![p];
                start = Some(p);
            }
            "lnTo" => {
                let p = pt(child, guides, sx, sy, path_w.is_some(), path_h.is_some())?;
                if cur.is_empty() {
                    cur.push((0.0, 0.0));
                    start = Some((0.0, 0.0));
                }
                cur.push(p);
            }
            "cubicBezTo" => {
                let pts = pts(child, guides, sx, sy, path_w.is_some(), path_h.is_some())?;
                if pts.len() != 3 {
                    return Err(unsupported());
                }
                let p0 = *cur.last().ok_or_else(unsupported)?;
                append_cubic(&mut cur, p0, pts[0], pts[1], pts[2]);
            }
            "quadBezTo" => {
                let pts = pts(child, guides, sx, sy, path_w.is_some(), path_h.is_some())?;
                if pts.len() != 2 {
                    return Err(unsupported());
                }
                let p0 = *cur.last().ok_or_else(unsupported)?;
                let c1 = ((p0.0 + 2.0 * pts[0].0) / 3.0, (p0.1 + 2.0 * pts[0].1) / 3.0);
                let c2 = (
                    (pts[1].0 + 2.0 * pts[0].0) / 3.0,
                    (pts[1].1 + 2.0 * pts[0].1) / 3.0,
                );
                append_cubic(&mut cur, p0, c1, c2, pts[1]);
            }
            "arcTo" => {
                let wr = coord_scaled(child.attr("wR"), guides, sx, path_w.is_some())?;
                let hr = coord_scaled(child.attr("hR"), guides, sy, path_h.is_some())?;
                let st = coord_scaled(child.attr("stAng"), guides, 1.0, false)?;
                let sw = coord_scaled(child.attr("swAng"), guides, 1.0, false)?;
                if cur.is_empty() {
                    return Err(unsupported());
                }
                append_arc(&mut cur, wr, hr, st, sw);
            }
            "close" => {
                if let (Some(s), Some(&last)) = (start, cur.last()) {
                    if (s.0 - last.0).hypot(s.1 - last.1) > 1e-6 {
                        cur.push(s);
                    }
                }
                finish_subpath(&mut rings, &mut strokes, &mut cur, fill, stroke, true);
                start = None;
            }
            _ => return Err(unsupported()),
        }
    }
    finish_subpath(&mut rings, &mut strokes, &mut cur, fill, stroke, false);
    Ok(GeomLayer {
        rings,
        strokes,
        fill,
    })
}

fn parse_fill(raw: Option<&str>) -> FillShade {
    match raw.unwrap_or("norm") {
        "none" => FillShade::None,
        "lighten" => FillShade::Lighten,
        "lightenLess" => FillShade::LightenLess,
        "darken" => FillShade::Darken,
        "darkenLess" => FillShade::DarkenLess,
        _ => FillShade::Norm,
    }
}

fn finish_subpath(
    rings: &mut Vec<Vec<(f64, f64)>>,
    strokes: &mut Vec<Vec<(f64, f64)>>,
    cur: &mut Vec<(f64, f64)>,
    fill: FillShade,
    stroke: bool,
    closed: bool,
) {
    if cur.len() < 2 {
        cur.clear();
        return;
    }
    if fill != FillShade::None && (closed || cur.len() >= 3) {
        rings.push(cur.clone());
    } else if stroke {
        strokes.push(cur.clone());
    }
    if fill != FillShade::None && stroke && closed {
        // 有填充又描边时，轮廓留给形状自己的 ln；官方定义里这类 path 通常 stroke="false"。
    }
    cur.clear();
}

fn pt(
    el: &Element,
    guides: &HashMap<String, f64>,
    sx: f64,
    sy: f64,
    scale_x: bool,
    scale_y: bool,
) -> Result<(f64, f64), Error> {
    let Some(pt) = el.child_by_local("pt") else {
        return Err(unsupported());
    };
    let x = coord_scaled(pt.attr("x"), guides, sx, scale_x)?;
    let y = coord_scaled(pt.attr("y"), guides, sy, scale_y)?;
    Ok((x, y))
}

fn pts(
    el: &Element,
    guides: &HashMap<String, f64>,
    sx: f64,
    sy: f64,
    scale_x: bool,
    scale_y: bool,
) -> Result<Vec<(f64, f64)>, Error> {
    let mut out = Vec::new();
    for child in el.children_by_local("pt") {
        let x = coord_scaled(child.attr("x"), guides, sx, scale_x)?;
        let y = coord_scaled(child.attr("y"), guides, sy, scale_y)?;
        out.push((x, y));
    }
    Ok(out)
}

fn coord_scaled(
    raw: Option<&str>,
    guides: &HashMap<String, f64>,
    scale: f64,
    scale_numeric: bool,
) -> Result<f64, Error> {
    let Some(raw) = raw else {
        return Err(unsupported());
    };
    if let Some(v) = guides.get(raw) {
        return Ok(*v);
    }
    let n: f64 = raw.parse().map_err(|_| unsupported())?;
    Ok(if scale_numeric { n * scale } else { n })
}

fn emu_rad(ang: f64) -> f64 {
    ang * std::f64::consts::PI / 10_800_000.0
}

fn ellipse_offset(rx: f64, ry: f64, ang: f64) -> (f64, f64) {
    if rx.abs() < 1e-12 && ry.abs() < 1e-12 {
        return (0.0, 0.0);
    }
    let (s, c) = emu_rad(ang).sin_cos();
    let wt = rx * s;
    let ht = ry * c;
    let hyp = (ht * ht + wt * wt).sqrt();
    if hyp < 1e-12 {
        (0.0, 0.0)
    } else {
        (rx * ht / hyp, ry * wt / hyp)
    }
}

fn ellipse_point(cx: f64, cy: f64, rx: f64, ry: f64, ang: f64) -> (f64, f64) {
    let (dx, dy) = ellipse_offset(rx, ry, ang);
    (cx + dx, cy + dy)
}

fn arc_steps(rx: f64, ry: f64, sw: f64) -> usize {
    let r = rx.abs().max(ry.abs()).max(1.0);
    let len = r * emu_rad(sw).abs();
    (len / 1.25).ceil().clamp(8.0, 128.0) as usize
}

fn append_arc(pts: &mut Vec<(f64, f64)>, rx: f64, ry: f64, st: f64, sw: f64) {
    let Some(&(sx, sy)) = pts.last() else {
        return;
    };
    if rx.abs() < 1e-9 && ry.abs() < 1e-9 {
        return;
    }
    let (dx, dy) = ellipse_offset(rx, ry, st);
    let cx = sx - dx;
    let cy = sy - dy;
    let n = arc_steps(rx, ry, sw);
    for i in 1..=n {
        let ang = st + sw * (i as f64) / (n as f64);
        pts.push(ellipse_point(cx, cy, rx, ry, ang));
    }
}

fn append_cubic(
    out: &mut Vec<(f64, f64)>,
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
) {
    let steps = 16;
    for s in 1..=steps {
        let t = s as f64 / steps as f64;
        out.push(cubic_at(p0, p1, p2, p3, t));
    }
}

fn cubic_at(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

pub(crate) fn official_preset_names() -> &'static [&'static str] {
    &[
        "heart",
        "can",
        "cube",
        "smileyFace",
        "cloud",
        "wave",
        "foldedCorner",
        "stripedRightArrow",
        "bentUpArrow",
        "cloudCallout",
        "plaque",
        "teardrop",
        "noSmoking",
        "sun",
        "moon",
        "bevel",
        "frame",
        "ribbon",
        "doubleWave",
        "accentBorderCallout1",
        "accentBorderCallout2",
        "accentBorderCallout3",
        "accentCallout1",
        "accentCallout2",
        "accentCallout3",
        "bentArrow",
        "bracePair",
        "bracketPair",
        "callout1",
        "callout2",
        "callout3",
        "chord",
        "circularArrow",
        "corner",
        "curvedDownArrow",
        "curvedLeftArrow",
        "curvedRightArrow",
        "curvedUpArrow",
        "diagStripe",
        "downArrowCallout",
        "ellipseRibbon",
        "ellipseRibbon2",
        "flowChartAlternateProcess",
        "flowChartCollate",
        "flowChartConnector",
        "flowChartDelay",
        "flowChartDisplay",
        "flowChartDocument",
        "flowChartInternalStorage",
        "flowChartMagneticDisk",
        "flowChartMagneticDrum",
        "flowChartMagneticTape",
        "flowChartManualInput",
        "flowChartManualOperation",
        "flowChartMultidocument",
        "flowChartOfflineStorage",
        "flowChartOffpageConnector",
        "flowChartOnlineStorage",
        "flowChartOr",
        "flowChartPredefinedProcess",
        "flowChartPreparation",
        "flowChartPunchedCard",
        "flowChartPunchedTape",
        "flowChartSort",
        "flowChartSummingJunction",
        "flowChartTerminator",
        "halfFrame",
        "horizontalScroll",
        "leftArrowCallout",
        "leftBrace",
        "leftBracket",
        "leftCircularArrow",
        "leftRightArrowCallout",
        "leftRightCircularArrow",
        "leftRightRibbon",
        "leftRightUpArrow",
        "leftUpArrow",
        "mathDivide",
        "mathEqual",
        "mathMinus",
        "mathMultiply",
        "mathNotEqual",
        "mathPlus",
        "nonIsoscelesTrapezoid",
        "pieWedge",
        "quadArrowCallout",
        "ribbon2",
        "rightArrowCallout",
        "rightBrace",
        "rightBracket",
        "star10",
        "star12",
        "star7",
        "swooshArrow",
        "upArrowCallout",
        "upDownArrowCallout",
        "uturnArrow",
        "verticalScroll",
        "actionButtonBackPrevious",
        "actionButtonBeginning",
        "actionButtonBlank",
        "actionButtonDocument",
        "actionButtonEnd",
        "actionButtonForwardNext",
        "actionButtonHelp",
        "actionButtonHome",
        "actionButtonInformation",
        "actionButtonMovie",
        "actionButtonReturn",
        "actionButtonSound",
        "gear6",
        "gear9",
        "irregularSeal1",
        "irregularSeal2",
        "cornerTabs",
        "plaqueTabs",
        "squareTabs",
        "funnel",
        "chartPlus",
        "chartStar",
        "chartX",
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heart_and_cube_produce_fillable_rings() {
        let heart = official_preset_layers("heart", 96.0, 96.0, None)
            .unwrap()
            .unwrap();
        assert!(!heart[0].rings.is_empty());
        let cube = official_preset_layers("cube", 120.0, 120.0, None)
            .unwrap()
            .unwrap();
        assert!(cube.iter().filter(|l| l.fill != FillShade::None).count() >= 3);
    }

    #[test]
    fn formula_pin_and_sum() {
        let mut g = builtin_guides(100.0, 80.0);
        g.insert("adj".into(), 25_000.0);
        assert!((eval_fmla("*/ w 1 2", &g).unwrap() - 50.0).abs() < 1e-9);
        assert!((eval_fmla("+- hc 0 10", &g).unwrap() - 40.0).abs() < 1e-9);
        assert!((eval_fmla("pin 0 adj 20000", &g).unwrap() - 20_000.0).abs() < 1e-9);
    }

    #[test]
    fn unknown_preset_is_none() {
        assert!(official_preset_layers("notAShape", 10.0, 10.0, None).is_none());
        assert!(official_preset_names().contains(&"heart"));
        assert!(official_preset_names().contains(&"leftCircularArrow"));
        assert!(official_preset_names().contains(&"actionButtonHome"));
        assert!(official_preset_names().contains(&"gear6"));
        assert!(official_preset_names().contains(&"irregularSeal1"));
        assert!(official_preset_names().contains(&"squareTabs"));
        assert!(official_preset_names().contains(&"funnel"));
        assert!(official_preset_names().contains(&"chartPlus"));
    }

    #[test]
    fn funnel_quarter_cuts_keep_remainder() {
        // 扫角 180°+16° 应从起点切两段整 90°，再留一段余角，不能按绝对象限切开。
        let cubics = arc_cubics(
            40.0,
            20.0,
            40.0,
            20.0,
            10_800_000.0,
            10_800_000.0 + 960_000.0,
        )
        .expect("弧应能切成三次曲线");
        assert_eq!(cubics.len(), 3, "两段整四分之一圈加一段余角");
        let FunnelSeg::Cubic { p0, .. } = cubics[0] else {
            panic!("首段应是三次曲线");
        };
        let FunnelSeg::Cubic { p3, .. } = cubics[2] else {
            panic!("末段应是三次曲线");
        };
        assert!((p0.0 - 0.0).abs() < 1e-6);
        assert!(p3.0 > 40.0);
    }

    #[test]
    fn funnel_curve_figures_keep_outer_and_inner() {
        let figures = funnel_curve_figures(80.0, 80.0, None).expect("官方漏斗应能生成曲线");
        assert_eq!(figures.len(), 2);
        assert!(figures[0]
            .iter()
            .any(|seg| matches!(seg, FunnelSeg::Cubic { .. })));
        assert!(figures[0]
            .iter()
            .any(|seg| matches!(seg, FunnelSeg::Line { .. })));
        assert!(figures[1]
            .iter()
            .all(|seg| matches!(seg, FunnelSeg::Cubic { .. })));
        assert_eq!(figures[1].len(), 4, "内环整圈应从起点切成四段 90°");
    }

    #[test]
    fn official_presets_evaluate_fillable_rings() {
        for name in official_preset_names() {
            let layers = official_preset_layers(name, 96.0, 96.0, None)
                .unwrap_or_else(|| panic!("{name} missing from packed defs"))
                .unwrap_or_else(|err| panic!("{name} failed: {err}"));
            let has_ring = layers
                .iter()
                .any(|layer| layer.rings.iter().any(|ring| ring.len() >= 3));
            assert!(
                has_ring,
                "{name} produced no fillable ring: {} layers",
                layers.len()
            );
        }
    }
}
