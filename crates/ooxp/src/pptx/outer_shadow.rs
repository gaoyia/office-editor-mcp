//! 幻灯片形状和图片上可稳定落地的 `a:outerShdw`。
//!
//! 只画偏移、模糊、颜色和不透明度。缩放或倾斜、内阴影、预设阴影、发光、映像和柔化边缘
//! 仍让整页失败。接近 Office，不是官方核或像素的唯一锁定；残差留待审页，不自动标通过。

use crate::error::{Error, ErrorKind};
use crate::render_dpi::RenderDpi;
use crate::xml::Element;

/// 解析后的外阴影。距离和模糊保持 EMU；`dir` 是 DrawingML 的 1/60000 度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OuterShadow {
    pub color: [u8; 3],
    pub alpha: u8,
    pub blur_emu: f64,
    pub dist_emu: f64,
    pub dir: i64,
    pub rot_with_shape: bool,
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::SlideImageUnsupported, "id")
}

/// `spPr` 上没有效果、空的 `effectLst`，或只有一条结构上可画的 `outerShdw` 时返回 true。
/// 颜色要在出图时再解析；解不出则整页失败。连接符不要用这个放行。
pub(crate) fn effect_lst_is_supported_or_empty(sp_pr: &Element) -> bool {
    match outer_shadow_element(sp_pr.child_by_local("effectLst")) {
        Ok(_) => true,
        Err(_) => false,
    }
}

/// 解析 `spPr` / `pic` 上的 `a:effectLst`。没有或空列表返回 `None`。
/// 只有一条可画的 `outerShdw` 时返回它。其它效果或未覆盖的属性返回错误。
pub(crate) fn parse_outer_shadow(
    props: &Element,
    resolve_color: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<Option<OuterShadow>, Error> {
    let Some(node) = outer_shadow_element(props.child_by_local("effectLst"))? else {
        return Ok(None);
    };
    Ok(Some(read_outer_shadow(node, resolve_color)?))
}

fn outer_shadow_element(list: Option<&Element>) -> Result<Option<&Element>, Error> {
    let Some(list) = list else {
        return Ok(None);
    };
    let mut kids = list.element_children();
    let Some(first) = kids.next() else {
        return Ok(None);
    };
    if kids.next().is_some() || first.local_name() != "outerShdw" {
        return Err(unsupported());
    }
    if !scale_is_identity(first) || has_skew(first) {
        return Err(unsupported());
    }
    Ok(Some(first))
}

fn scale_is_identity(shadow: &Element) -> bool {
    percent_is_100_or_absent(shadow.attr("sx")) && percent_is_100_or_absent(shadow.attr("sy"))
}

fn percent_is_100_or_absent(raw: Option<&str>) -> bool {
    let Some(raw) = raw else {
        return true;
    };
    if raw == "100000" || raw == "100%" {
        return true;
    }
    raw.parse::<i64>().ok().is_some_and(|n| n == 100_000)
}

fn has_skew(shadow: &Element) -> bool {
    !angle_is_zero_or_absent(shadow.attr("kx")) || !angle_is_zero_or_absent(shadow.attr("ky"))
}

fn angle_is_zero_or_absent(raw: Option<&str>) -> bool {
    let Some(raw) = raw else {
        return true;
    };
    if raw == "0" || raw == "0%" {
        return true;
    }
    raw.parse::<i64>().ok().is_some_and(|n| n == 0)
}

fn read_outer_shadow(
    shadow: &Element,
    resolve_color: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<OuterShadow, Error> {
    let mut color = [0_u8, 0, 0];
    let mut alpha = 255_u8;
    for child in shadow.element_children() {
        let Some((rgb, a)) = resolve_color(child) else {
            return Err(unsupported());
        };
        color = rgb;
        alpha = a;
    }
    let dir = shadow
        .attr("dir")
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    Ok(OuterShadow {
        color,
        alpha,
        blur_emu: emu_attr(shadow, "blurRad"),
        dist_emu: emu_attr(shadow, "dist"),
        dir,
        rot_with_shape: on_off(shadow.attr("rotWithShape"), true),
    })
}

fn emu_attr(node: &Element, name: &str) -> f64 {
    node.attr(name)
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(0.0)
}

fn on_off(raw: Option<&str>, default: bool) -> bool {
    match raw {
        None => default,
        Some(value) => value == "1" || value.eq_ignore_ascii_case("true"),
    }
}

/// 先把外阴影画在形状或图片下面。画布尺寸不变，超出的部分裁掉。
/// `shape_rot` 是形状已绕框中心转过的弧度；仅当 `rotWithShape` 为真时加到偏移方向上。
pub(crate) fn paint_outer_shadow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    shadow: &OuterShadow,
    shape_rot: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let blur_px = dpi.emu_to_px_f(shadow.blur_emu).max(0.0).min(64.0);
    let dist_px = dpi.emu_to_px_f(shadow.dist_emu).max(0.0);
    if blur_px <= 0.5 && dist_px <= 0.0 {
        return;
    }
    let mut theta = (shadow.dir as f64) / 60_000.0 * std::f64::consts::PI / 180.0;
    if shadow.rot_with_shape {
        theta += shape_rot;
    }
    let dx = dist_px * theta.cos();
    let dy = dist_px * theta.sin();
    let ox = dx.round() as i32;
    let oy = dy.round() as i32;
    let radius = if blur_px > 0.5 {
        blur_px.round().max(1.0) as i32
    } else {
        0
    };
    let bx0 = x0 + ox - radius;
    let by0 = y0 + oy - radius;
    let bx1 = x1 + ox + radius;
    let by1 = y1 + oy + radius;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    // 限制临时缓冲，避免异常大的模糊把导出拖死。
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut shadow_a = vec![0.0_f32; (bw as usize) * (bh as usize)];
    let scale = f32::from(shadow.alpha) / 255.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let a = f32::from(cov) / 255.0 * scale;
            let dx_ = x + ox - bx0;
            let dy_ = y + oy - by0;
            if dx_ >= 0 && dy_ >= 0 && dx_ < bw && dy_ < bh {
                let i = (dy_ * bw + dx_) as usize;
                shadow_a[i] = (shadow_a[i] + a).min(1.0);
            }
        }
    }
    if radius > 0 {
        shadow_a = box_blur_approx(bw as u32, bh as u32, &shadow_a, radius);
    }
    let color = [
        f64::from(shadow.color[0]),
        f64::from(shadow.color[1]),
        f64::from(shadow.color[2]),
    ];
    for y in 0..bh {
        for x in 0..bw {
            let cover_a = shadow_a[(y * bw + x) as usize] as f64;
            if cover_a <= 0.0 {
                continue;
            }
            blend_over(rgb, width, height, bx0 + x, by0 + y, color, cover_a);
        }
    }
}

fn blend_over(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [f64; 3],
    alpha: f64,
) {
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

fn box_blur_approx(w: u32, h: u32, src: &[f32], radius: i32) -> Vec<f32> {
    // 两次方框模糊近似高斯。接近即可，不是官方核的唯一锁定。
    let once = box_blur_pass(w, h, src, radius);
    box_blur_pass(w, h, &once, radius)
}

fn box_blur_pass(w: u32, h: u32, src: &[f32], radius: i32) -> Vec<f32> {
    let (wi, hi) = (w as i32, h as i32);
    if wi <= 0 || hi <= 0 || radius <= 0 {
        return src.to_vec();
    }
    let clamp = |buf: &[f32], x: i32, y: i32| {
        let x = x.clamp(0, wi - 1) as u32;
        let y = y.clamp(0, hi - 1) as u32;
        buf[(y * w + x) as usize]
    };
    let denom = (2 * radius + 1) as f32;
    let mut tmp = vec![0.0_f32; src.len()];
    for y in 0..hi {
        for x in 0..wi {
            let mut s = 0.0;
            for k in -radius..=radius {
                s += clamp(src, x + k, y);
            }
            tmp[(y as u32 * w + x as u32) as usize] = s / denom;
        }
    }
    let mut out = vec![0.0_f32; src.len()];
    for y in 0..hi {
        for x in 0..wi {
            let mut s = 0.0;
            for k in -radius..=radius {
                s += clamp(&tmp, x, y + k);
            }
            out[(y as u32 * w + x as u32) as usize] = s / denom;
        }
    }
    out
}

/// 常见预设色。阴影里最常见的是 black；认不出的 `prstClr` 仍失败。
pub(crate) fn preset_rgb(name: &str) -> Option<[u8; 3]> {
    Some(match name {
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "red" => [255, 0, 0],
        "green" => [0, 128, 0],
        "blue" => [0, 0, 255],
        "yellow" => [255, 255, 0],
        "cyan" => [0, 255, 255],
        "magenta" => [255, 0, 255],
        "gray" | "grey" => [128, 128, 128],
        "darkGray" | "darkGrey" | "dkGray" | "dkGrey" => [64, 64, 64],
        "lightGray" | "lightGrey" | "ltGray" | "ltGrey" => [192, 192, 192],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_xml(xml: &str) -> crate::xml::Document {
        crate::xml::parse(xml.as_bytes()).unwrap()
    }

    fn resolve_srgb(clr: &Element) -> Option<([u8; 3], u8)> {
        if clr.local_name() != "srgbClr" && clr.local_name() != "prstClr" {
            return None;
        }
        let mut alpha = 255u8;
        for child in clr.element_children() {
            if child.local_name() != "alpha" {
                return None;
            }
            let val: u32 = child.attr("val")?.parse().ok()?;
            alpha = ((u64::from(val.min(100_000)) * 255 + 50_000) / 100_000) as u8;
        }
        let rgb = if clr.local_name() == "prstClr" {
            preset_rgb(clr.attr("val")?)?
        } else {
            let raw = clr.attr("val")?;
            if raw.len() != 6 {
                return None;
            }
            let n = u32::from_str_radix(raw, 16).ok()?;
            [
                ((n >> 16) & 0xff) as u8,
                ((n >> 8) & 0xff) as u8,
                (n & 0xff) as u8,
            ]
        };
        Some((rgb, alpha))
    }

    #[test]
    fn parses_offset_blur_color_and_opacity() {
        let xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw blurRad="50800" dist="95250" dir="2700000" rotWithShape="0" algn="tl"><a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:outerShdw></a:effectLst></p:spPr>"#;
        let doc = parse_xml(xml);
        let shadow = parse_outer_shadow(&doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 102);
        assert_eq!(shadow.blur_emu, 50800.0);
        assert_eq!(shadow.dist_emu, 95250.0);
        assert_eq!(shadow.dir, 2_700_000);
        assert!(!shadow.rot_with_shape);
    }

    #[test]
    fn bare_outer_shadow_is_opaque_black_and_a_no_op() {
        let xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw/></a:effectLst></p:spPr>"#;
        let doc = parse_xml(xml);
        let shadow = parse_outer_shadow(&doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 255);
        assert_eq!(shadow.blur_emu, 0.0);
        assert_eq!(shadow.dist_emu, 0.0);
    }

    #[test]
    fn identity_scale_is_accepted() {
        let xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw sx="100000" sy="100000" dist="9525" dir="0"><a:prstClr val="black"><a:alpha val="50000"/></a:prstClr></a:outerShdw></a:effectLst></p:spPr>"#;
        let doc = parse_xml(xml);
        let shadow = parse_outer_shadow(&doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 128);
        assert_eq!(shadow.dist_emu, 9525.0);
    }

    #[test]
    fn inner_shadow_and_scaled_shadow_still_fail() {
        let inner = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:innerShdw blurRad="50800"><a:srgbClr val="000000"/></a:innerShdw></a:effectLst></p:spPr>"#;
        let scaled = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw sx="102000" sy="102000" dist="9525"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst></p:spPr>"#;
        let inner_doc = parse_xml(inner);
        let scaled_doc = parse_xml(scaled);
        assert!(parse_outer_shadow(&inner_doc.root, resolve_srgb).is_err());
        assert!(parse_outer_shadow(&scaled_doc.root, resolve_srgb).is_err());
        assert!(!effect_lst_is_supported_or_empty(&inner_doc.root));
        assert!(!effect_lst_is_supported_or_empty(&scaled_doc.root));
    }
}
