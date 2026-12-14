/// 纯色、两色直线渐变，或两停点 `circle`/`rect`/`shape` 路径渐变。图片填充由调用方另画。解析不了的渐变让整页失败。
fn shape_paint(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    sp: Option<&Element>,
) -> Result<(RgbaFill, Option<LinearGrad>), Error> {
    if sp_pr.child_by_local("noFill").is_some() {
        return Ok((empty_fill(), None));
    }
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        let clr = only_child(fill).ok_or_else(unsupported)?;
        let (color, alpha) = color_rgba(pkg, part, clr).ok_or_else(unsupported)?;
        return Ok((
            RgbaFill {
                color,
                alpha,
                on: true,
            },
            None,
        ));
    }
    if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
        return Ok((
            RgbaFill {
                color: grad.start.color,
                alpha: grad.start.alpha,
                on: true,
            },
            Some(grad),
        ));
    }
    if sp_pr.child_by_local("gradFill").is_some() {
        // 无法解析时跳过填充，不再整页失败。页底仍走原来的铺白路径。
        return Ok((empty_fill(), None));
    }
    if let Some(color) = sp.and_then(|sp| style_plain_fill(pkg, part, sp)) {
        return Ok((
            RgbaFill {
                color,
                alpha: 255,
                on: true,
            },
            None,
        ));
    }
    // blipFill 由 paint_* 另画；这里不当成纯色，避免盖住图片。
    Ok((empty_fill(), None))
}

fn stroke_px(sp_pr: &Element, dpi: RenderDpi) -> i32 {
    stroke_width_f(sp_pr, dpi).round().max(0.0) as i32
}

fn stroke_width_f(sp_pr: &Element, dpi: RenderDpi) -> f64 {
    let raw = sp_pr
        .child_by_local("ln")
        .and_then(|ln| ln.attr("w"))
        .unwrap_or("9525");
    raw.parse::<i64>()
        .map(|emu| emu_f(emu, dpi))
        .unwrap_or(0.0)
        .max(0.0)
}

/// 直线描边色：显式 `a:ln/a:solidFill`，或 `p:style` 的 `lnRef` 主题色。宽度缺省按 1 像素。

#[derive(Clone)]
struct ConnectorStroke {
    color: [u8; 3],
    width: f64,
    grad: Option<LinearGrad>,
}

fn connector_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Result<ConnectorStroke, Error> {
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.child_by_local("pattFill").is_some() || ln.child_by_local("blipFill").is_some() {
            return Ok(ConnectorStroke {
                color: [0, 0, 0],
                width: stroke_width_f(sp_pr, dpi),
                grad: None,
            });
        }
        if ln.child_by_local("gradFill").is_some() {
            if let Some(grad) = line_linear_gradient(pkg, part, sp_pr) {
                return Ok(ConnectorStroke {
                    color: grad.start.color,
                    width: stroke_width_f(sp_pr, dpi),
                    grad: Some(grad),
                });
            }
        }
    }
    let (color, width) = line_stroke(pkg, part, sp, sp_pr, dpi)?;
    Ok(ConnectorStroke {
        color,
        width,
        grad: None,
    })
}

fn line_linear_gradient(pkg: &Package, part: &str, sp_pr: &Element) -> Option<LinearGrad> {
    let mut grad = shape_gradient_el(
        pkg,
        part,
        sp_pr.child_by_local("ln")?.child_by_local("gradFill")?,
    )?;
    if grad.path.is_some() {
        grad.path = None;
        grad.ang = 0;
    }
    Some(grad)
}

fn line_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Result<([u8; 3], f64), Error> {
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.child_by_local("noFill").is_some() {
            return Err(unsupported());
        }
        if let Some(fill) = ln.child_by_local("solidFill") {
            let color = solid_line_color(pkg, part, fill)?;
            return Ok((color, stroke_width_f(sp_pr, dpi)));
        }
        // An a:ln that only sets arrow ends still takes its color from style lnRef.
        if let Some(stroke) = style_ln_ref_stroke(pkg, part, sp, dpi) {
            let width = if ln.attr("w").is_some() {
                stroke_width_f(sp_pr, dpi)
            } else {
                stroke.width
            };
            return Ok((stroke.color, width));
        }
        return Err(unsupported());
    }
    if let Some(stroke) = style_ln_ref_stroke(pkg, part, sp, dpi) {
        return Ok((stroke.color, stroke.width));
    }
    Err(unsupported())
}

fn solid_line_color(pkg: &Package, part: &str, fill: &Element) -> Result<[u8; 3], Error> {
    if let Some(clr) = fill.child_by_local("srgbClr") {
        let (color, alpha) = rgba_of(fill).ok_or_else(unsupported)?;
        if alpha != 255 {
            return Err(unsupported());
        }
        let _ = clr;
        return Ok(color);
    }
    if let Some(clr) = fill.child_by_local("schemeClr") {
        return scheme_rgb(pkg, part, clr).ok_or_else(unsupported);
    }
    Err(unsupported())
}

fn rgba_of_color(clr: &Element) -> Option<([u8; 3], u8)> {
    if clr.local_name() != "srgbClr" {
        return None;
    }
    for child in clr.element_children() {
        if child.local_name() != "alpha" {
            return None;
        }
        if child.attr("val").unwrap_or("") != "100000" {
            return None;
        }
    }
    Some((parse_rgb(clr.attr("val")?)?, 255))
}

fn stroke_color(sp_pr: &Element) -> Result<Option<[u8; 3]>, Error> {
    if line_is_clear(sp_pr) {
        return Ok(None);
    }
    let Some(fill) = sp_pr
        .child_by_local("ln")
        .and_then(|ln| ln.child_by_local("solidFill"))
    else {
        return Ok(None);
    };
    let Some((color, alpha)) = rgba_of(fill) else {
        return Ok(None);
    };
    if alpha != 255 {
        return Ok(None);
    }
    Ok(Some(color))
}

fn rgba_of(fill: &Element) -> Option<([u8; 3], u8)> {
    let clr = fill.child_by_local("srgbClr")?;
    let mut alpha = 255u8;
    for child in clr.element_children() {
        if child.local_name() != "alpha" {
            return None;
        }
        let val: u32 = child.attr("val")?.parse().ok()?;
        alpha = ((u64::from(val.min(100_000)) * 255 + 50_000) / 100_000) as u8;
    }
    Some((parse_rgb(clr.attr("val")?)?, alpha))
}

#[derive(Clone, Copy)]
struct GradStop {
    color: [u8; 3],
    alpha: u8,
}

#[derive(Clone, Copy)]
enum PathKind {
    Circle,
    Rect,
    Shape,
}

#[derive(Clone, Copy)]
struct PathGrad {
    kind: PathKind,
    l: i64,
    t: i64,
    r: i64,
    b: i64,
}

#[derive(Clone)]
struct LinearGrad {
    start: GradStop,
    end: GradStop,
    ang: i64,
    path: Option<PathGrad>,
    stops: Vec<(i64, GradStop)>,
}

impl LinearGrad {
    fn ends(start: GradStop, end: GradStop, ang: i64, path: Option<PathGrad>) -> Self {
        Self {
            start,
            end,
            ang,
            path,
            stops: vec![(0, start), (100_000, end)],
        }
    }
}

fn linear_gradient(pkg: &Package, part: &str, sp_pr: &Element) -> Option<LinearGrad> {
    linear_gradient_el(pkg, part, sp_pr.child_by_local("gradFill")?)
}

fn linear_gradient_el(pkg: &Package, part: &str, grad: &Element) -> Option<LinearGrad> {
    let raw: Vec<&Element> = grad
        .child_by_local("gsLst")?
        .element_children()
        .filter(|el| el.local_name() == "gs")
        .collect();
    if raw.len() < 2 {
        return None;
    }
    let mut parsed: Vec<(i64, GradStop)> = Vec::with_capacity(raw.len());
    for el in raw {
        let pos = el.attr("pos").unwrap_or("0").parse::<i64>().ok()?;
        let (color, alpha) = gs_rgba(pkg, part, el)?;
        parsed.push((pos, GradStop { color, alpha }));
    }
    parsed.sort_by_key(|item| item.0);
    let start = parsed[0].1;
    let end = parsed[parsed.len() - 1].1;
    let built = LinearGrad {
        start,
        end,
        ang: 0,
        path: None,
        stops: parsed,
    };
    if let Some(lin) = grad.child_by_local("lin") {
        if grad.child_by_local("path").is_some() {
            return None;
        }
        let ang: i64 = lin.attr("ang").unwrap_or("0").parse().ok()?;
        return Some(LinearGrad { ang, ..built });
    }
    let path = grad.child_by_local("path")?;
    let kind = match path.attr("path")? {
        "circle" => PathKind::Circle,
        "rect" => PathKind::Rect,
        "shape" => PathKind::Shape,
        _ => return None,
    };
    let fill_to = path.child_by_local("fillToRect")?;
    let coord = |name: &str| match fill_to.attr(name) {
        None => Some(0),
        Some(raw) => raw.parse().ok(),
    };
    Some(LinearGrad {
        path: Some(PathGrad {
            kind,
            l: coord("l")?,
            t: coord("t")?,
            r: coord("r")?,
            b: coord("b")?,
        }),
        ..built
    })
}

/// 形状上的渐变：缺 fillToRect、缺 lin/path、或同时写了 lin 与 path 时尽量画出来，不再因此整页失败。
/// 页底仍走 linear_gradient，未覆盖的路径渐变继续铺白。
fn shape_gradient(pkg: &Package, part: &str, sp_pr: &Element) -> Option<LinearGrad> {
    shape_gradient_el(pkg, part, sp_pr.child_by_local("gradFill")?)
}

fn shape_gradient_el(pkg: &Package, part: &str, grad: &Element) -> Option<LinearGrad> {
    let raw: Vec<&Element> = grad
        .child_by_local("gsLst")?
        .element_children()
        .filter(|el| el.local_name() == "gs")
        .collect();
    let mut parsed: Vec<(i64, GradStop)> = Vec::new();
    for el in raw {
        let Some(pos) = el.attr("pos").unwrap_or("0").parse::<i64>().ok() else {
            continue;
        };
        let Some((color, alpha)) = gs_rgba(pkg, part, el) else {
            continue;
        };
        parsed.push((pos, GradStop { color, alpha }));
    }
    if parsed.is_empty() {
        return None;
    }
    parsed.sort_by_key(|item| item.0);
    if parsed.len() == 1 {
        let stop = parsed[0].1;
        parsed = vec![(0, stop), (100_000, stop)];
    }
    let start = parsed[0].1;
    let end = parsed[parsed.len() - 1].1;
    let built = LinearGrad {
        start,
        end,
        ang: 0,
        path: None,
        stops: parsed,
    };
    let lin = grad.child_by_local("lin");
    let path_el = grad.child_by_local("path");
    if let Some(path_el) = path_el {
        if let Some(path) = parse_shape_path_grad(path_el) {
            return Some(LinearGrad {
                path: Some(path),
                ..built
            });
        }
        if lin.is_none() {
            return Some(built);
        }
    }
    if let Some(lin) = lin {
        let ang: i64 = lin.attr("ang").unwrap_or("0").parse().unwrap_or(0);
        return Some(LinearGrad { ang, ..built });
    }
    Some(built)
}

fn parse_shape_path_grad(path: &Element) -> Option<PathGrad> {
    let kind = match path.attr("path")? {
        "circle" => PathKind::Circle,
        "rect" => PathKind::Rect,
        "shape" => PathKind::Shape,
        _ => return None,
    };
    let Some(fill_to) = path.child_by_local("fillToRect") else {
        // Office 省略 fillToRect 时按中心焦点画，不是全 0。
        return Some(PathGrad {
            kind,
            l: 50_000,
            t: 50_000,
            r: 50_000,
            b: 50_000,
        });
    };
    let coord = |name: &str| match fill_to.attr(name) {
        None => Some(0),
        Some(raw) => raw.parse().ok().or(Some(0)),
    };
    Some(PathGrad {
        kind,
        l: coord("l")?,
        t: coord("t")?,
        r: coord("r")?,
        b: coord("b")?,
    })
}

fn gs_rgba(pkg: &Package, part: &str, gs: &Element) -> Option<([u8; 3], u8)> {
    for child in gs.element_children() {
        if let Some(rgba) = color_rgba(pkg, part, child) {
            return Some(rgba);
        }
    }
    None
}

fn color_rgba(pkg: &Package, part: &str, clr: &Element) -> Option<([u8; 3], u8)> {
    let mut rgb = match clr.local_name() {
        "srgbClr" => parse_rgb(clr.attr("val")?)?,
        "schemeClr" => scheme_rgb_val(pkg, part, clr.attr("val")?)?,
        "prstClr" => super::outer_shadow::preset_rgb(clr.attr("val")?)?,
        "sysClr" => parse_rgb(clr.attr("lastClr")?)?,
        "scrgbClr" => scrgb_rgb(clr)?,
        "hslClr" => hsl_clr_rgb(clr)?,
        _ => return None,
    };
    let mut alpha = 255u8;
    apply_color_transforms(&mut rgb, &mut alpha, clr)?;
    Some((rgb, alpha))
}

fn scrgb_rgb(clr: &Element) -> Option<[u8; 3]> {
    let ch = |name: &str| -> Option<u8> {
        let v: i64 = clr.attr(name)?.parse().ok()?;
        let v = v.clamp(0, 100_000);
        Some(((v * 255 + 50_000) / 100_000) as u8)
    };
    Some([ch("r")?, ch("g")?, ch("b")?])
}

fn hsl_clr_rgb(clr: &Element) -> Option<[u8; 3]> {
    let hue: i64 = clr.attr("hue").unwrap_or("0").parse().ok()?;
    let sat: i64 = clr.attr("sat").unwrap_or("0").parse().ok()?;
    let lum: i64 = clr.attr("lum").unwrap_or("0").parse().ok()?;
    let h = (hue as f64 / 21_600_000.0).rem_euclid(1.0);
    let s = (sat as f64 / 100_000.0).clamp(0.0, 1.0);
    let l = (lum as f64 / 100_000.0).clamp(0.0, 1.0);
    Some(dml_hsl_rgb(h, s, l))
}

fn percent_val(el: &Element) -> Option<i64> {
    el.attr("val")?.parse().ok()
}

fn apply_color_transforms(rgb: &mut [u8; 3], alpha: &mut u8, clr: &Element) -> Option<()> {
    for child in clr.element_children() {
        match child.local_name() {
            "alpha" => {
                let val = percent_val(child)?.clamp(0, 100_000);
                *alpha = ((val * 255 + 50_000) / 100_000) as u8;
            }
            "alphaMod" => {
                let val = percent_val(child)?.max(0);
                let next = i64::from(*alpha) * val / 100_000;
                *alpha = next.clamp(0, 255) as u8;
            }
            "alphaOff" => {
                let val = percent_val(child)?;
                let next = i64::from(*alpha)
                    + (val * 255 + if val >= 0 { 50_000 } else { -50_000 }) / 100_000;
                *alpha = next.clamp(0, 255) as u8;
            }
            "lumMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_lum_mod(*rgb, f);
            }
            "lumOff" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_lum_off(*rgb, f);
            }
            "satMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_sat_mod(*rgb, f);
            }
            "satOff" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_sat_off(*rgb, f);
            }
            "hueMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_hue_mod(*rgb, f);
            }
            "hueOff" => {
                let val = percent_val(child)?;
                *rgb = dml_hue_off(*rgb, val);
            }
            "tint" => {
                let f = (percent_val(child)? as f64 / 100_000.0).clamp(0.0, 1.0);
                *rgb = dml_tint(*rgb, f);
            }
            "shade" => {
                let f = (percent_val(child)? as f64 / 100_000.0).clamp(0.0, 1.0);
                *rgb = dml_shade(*rgb, f);
            }
            "lum" => {
                let f = (percent_val(child)?.clamp(0, 100_000) as f64) / 100_000.0;
                let (h, s, _) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb(h, s, f);
            }
            "sat" => {
                let f = (percent_val(child)?.clamp(0, 100_000) as f64) / 100_000.0;
                let (h, _, l) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb(h, f, l);
            }
            "hue" => {
                let val = percent_val(child)?;
                let h = (val as f64 / 21_600_000.0).rem_euclid(1.0);
                let (_, s, l) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb(h, s, l);
            }
            "redMod" | "greenMod" | "blueMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                let i = match child.local_name() {
                    "redMod" => 0,
                    "greenMod" => 1,
                    _ => 2,
                };
                let v = (f64::from(rgb[i]) * f).round().clamp(0.0, 255.0) as u8;
                rgb[i] = v;
            }
            "redOff" | "greenOff" | "blueOff" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                let i = match child.local_name() {
                    "redOff" => 0,
                    "greenOff" => 1,
                    _ => 2,
                };
                let v = (f64::from(rgb[i]) + 255.0 * f).round().clamp(0.0, 255.0) as u8;
                rgb[i] = v;
            }
            "gray" => {
                let (_, _, l) = dml_rgb_hsl(*rgb);
                let y = (l * 255.0).round().clamp(0.0, 255.0) as u8;
                *rgb = [y, y, y];
            }
            "comp" => {
                let (h, s, l) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb((h + 0.5).rem_euclid(1.0), s, l);
            }
            "inv" => {
                *rgb = [255 - rgb[0], 255 - rgb[1], 255 - rgb[2]];
            }
            // 其余少见变换先忽略，不把整页卡死。
            _ => {}
        }
    }
    Some(())
}

fn dml_lum_mod(rgb: [u8; 3], factor: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, s, (l * factor).clamp(0.0, 1.0))
}

fn dml_lum_off(rgb: [u8; 3], offset: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, s, (l + offset).clamp(0.0, 1.0))
}

fn dml_sat_mod(rgb: [u8; 3], factor: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, (s * factor).clamp(0.0, 1.0), l)
}

fn dml_sat_off(rgb: [u8; 3], offset: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, (s + offset).clamp(0.0, 1.0), l)
}

fn dml_hue_mod(rgb: [u8; 3], factor: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb((h * factor).rem_euclid(1.0), s, l)
}

fn dml_hue_off(rgb: [u8; 3], offset: i64) -> [u8; 3] {
    // DrawingML hueOff 用 ST_Angle：60_000 = 1 度。
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb((h + offset as f64 / 21_600_000.0).rem_euclid(1.0), s, l)
}

fn dml_tint(rgb: [u8; 3], t: f64) -> [u8; 3] {
    // Official PowerPoint tint matches IEC 61966-2-1 linear sRGB, the same
    // rule already measured for Word: black with tint 75000 exports as 137,
    // not the HSL lightness result 191.
    rgb.map(|c| linear_to_srgb8(srgb8_to_linear(c) * t + (1.0 - t)))
}


fn dml_shade(rgb: [u8; 3], t: f64) -> [u8; 3] {
    // Official PowerPoint shade multiplies IEC 61966-2-1 linear sRGB, the same
    // rule already measured for Word. Austin bgRef stops match that result:
    // lt2 shaded 94000 then satMod/lumMod exports as (194, 243, 95), not the
    // HSL lightness result (192, 250, 77).
    rgb.map(|c| linear_to_srgb8(srgb8_to_linear(c) * t))
}

fn dml_rgb_hsl(rgb: [u8; 3]) -> (f64, f64, f64) {
    let r = f64::from(rgb[0]) / 255.0;
    let g = f64::from(rgb[1]) / 255.0;
    let b = f64::from(rgb[2]) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-8 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-8 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-8 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn dml_hsl_rgb(h: f64, s: f64, l: f64) -> [u8; 3] {
    if s <= 1e-8 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return [v, v, v];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    [
        dml_hue_channel(p, q, h + 1.0 / 3.0),
        dml_hue_channel(p, q, h),
        dml_hue_channel(p, q, h - 1.0 / 3.0),
    ]
}

fn dml_hue_channel(p: f64, q: f64, mut t: f64) -> u8 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    let v = if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

fn round_adj(sp_pr: &Element) -> i64 {
    sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.child_by_local("avLst"))
        .and_then(|list| {
            list.element_children()
                .find(|el| el.attr("name") == Some("adj"))
        })
        .and_then(|gd| gd.attr("fmla"))
        .and_then(|fmla| fmla.strip_prefix("val "))
        .and_then(|raw| raw.parse::<i64>().ok())
        .unwrap_or(16_667)
}

fn round_radius(sp_pr: &Element, w: i32, h: i32) -> i32 {
    let adj = round_adj(sp_pr);
    let ss = i64::from(w.min(h).max(0));
    ((ss * adj) / 100_000).clamp(0, ss / 2) as i32
}

fn round_radius_f(sp_pr: &Element, w: f64, h: f64) -> f64 {
    let ss = w.min(h).max(0.0);
    (ss * round_adj(sp_pr) as f64 / 100_000.0).clamp(0.0, ss / 2.0)
}

/// 直边实色从这里开始。半径加上线宽后再四舍五入，拐角的过渡留在这一段外面。
fn stroke_inset(radius_f: f64, stroke_f: f64) -> i32 {
    if radius_f <= 0.0 || stroke_f <= 0.0 {
        return 0;
    }
    (radius_f + stroke_f).round() as i32
}

