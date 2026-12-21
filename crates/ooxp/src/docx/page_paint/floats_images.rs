use super::super::export::ExportedMedia;
use super::super::numbering;
use super::super::styles;
use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{self, Package};
use crate::render_dpi::RenderDpi;
use crate::xlsx::Face;
use crate::xml::{self, Element, Node};
use std::collections::HashMap;
use std::io::Cursor;

use super::*;

pub(super) fn twip_px_unclamped(twip: i64, dpi: RenderDpi) -> Result<u32, Error> {
    let px = dpi.twip_to_px_round(twip);
    u32::try_from(px).map_err(|_| unsupported())
}

pub(super) fn blend(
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

pub(super) fn encode_png(w: u32, h: u32, rgb: &[u8], dpi: RenderDpi) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    // 仅非默认 DPI 写入 pHYs，使省略 dpi / dpi=96 的既有 PNG 字节保持不变。
    if !dpi.is_default() {
        let ppm = (dpi.get() / 0.0254).round() as u32;
        encoder.set_pixel_dims(Some(png::PixelDimensions {
            xppu: ppm,
            yppu: ppm,
            unit: png::Unit::Meter,
        }));
    }
    let mut writer = encoder.write_header().map_err(|_| unsupported())?;
    writer.write_image_data(rgb).map_err(|_| unsupported())?;
    drop(writer);
    Ok(out)
}

pub(super) fn parse_page_id(id: &str) -> Result<u32, Error> {
    let Some(rest) = id.strip_prefix("page:") else {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        ));
    };
    if rest.contains('/') || rest.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        ));
    }
    let n: u32 = rest.parse().map_err(|_| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        )
    })?;
    if n == 0 {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        ));
    }
    Ok(n)
}

pub(super) fn emu_twip(emu: i64) -> Result<i64, Error> {
    if emu < 0 {
        return Err(unsupported());
    }
    // 914400 EMU = 1440 twip ? /635?
    Ok(emu / 635)
}

pub(super) fn emu_px(emu: i64, dpi: RenderDpi) -> Result<u32, Error> {
    if emu <= 0 {
        return Err(unsupported());
    }
    // Word 嵌入图 extent：按请求 DPI 整数截断，不是四舍五入。96 dpi 时与历史 `emu*96/914400` 一致。
    let px = (emu as i128) * (dpi.get() as i128) / 914_400;
    if px < 1 || px > MAX_PX as i128 {
        return Err(unsupported());
    }
    Ok(px as u32)
}

/// ?? `wp:inline` + ??? PNG?? extent ?????????????????
pub(super) fn ac_choice_drawing(ac: &Element) -> Option<&Element> {
    for child in ac.element_children() {
        if child.local_name() == "Choice" {
            if let Some(drawing) = find_local_desc(child, "drawing") {
                return Some(drawing);
            }
        }
    }
    None
}

pub(super) fn xfrm_flip_rot(root: &Element) -> Result<(bool, bool, f64), Error> {
    let Some(xfrm) = find_local_desc(root, "xfrm") else {
        return Ok((false, false, 0.0));
    };
    let flip_h = parse_bool_attr(xfrm.attr_local("flipH"), false)?;
    let flip_v = parse_bool_attr(xfrm.attr_local("flipV"), false)?;
    let rot = match xfrm.attr_local("rot") {
        None | Some("0") => 0.0,
        Some(raw) => {
            let units: i64 = raw.parse().map_err(|_| unsupported())?;
            units as f64 / 60_000.0
        }
    };
    Ok((flip_h, flip_v, rot))
}

pub(super) fn xfrm_rot_deg(root: &Element) -> Result<f64, Error> {
    let (flip_h, flip_v, rot) = xfrm_flip_rot(root)?;
    if flip_h || flip_v {
        return Err(unsupported());
    }
    Ok(rot)
}

pub(super) fn rot_is_on(deg: f64) -> bool {
    let mut deg = deg % 360.0;
    if deg < 0.0 {
        deg += 360.0;
    }
    deg >= 1e-9 && (deg - 360.0).abs() >= 1e-9
}

/// DrawingML pic xfrm: flip around centre, then clockwise rot (same order as PPT).
pub(super) fn flip_rgba(rgba: &mut [u8], width: u32, height: u32, flip_h: bool, flip_v: bool) {
    if !flip_h && !flip_v {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    let mut out = vec![0u8; rgba.len()];
    for y in 0..h {
        for x in 0..w {
            let sx = if flip_h { w - 1 - x } else { x };
            let sy = if flip_v { h - 1 - y } else { y };
            let si = (sy * w + sx) * 4;
            let di = (y * w + x) * 4;
            out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    rgba.copy_from_slice(&out);
}

pub(super) fn apply_pic_xfrm(
    mut rgba: Vec<u8>,
    mut width_px: u32,
    mut height_px: u32,
    root: &Element,
) -> Result<(u32, u32, Vec<u8>), Error> {
    let (flip_h, flip_v, rot) = xfrm_flip_rot(root)?;
    if flip_h || flip_v {
        flip_rgba(&mut rgba, width_px, height_px, flip_h, flip_v);
    }
    if rot_is_on(rot) {
        let (rw, rh, rotated) = rotate_rgba(&rgba, width_px, height_px, rot)?;
        width_px = rw;
        height_px = rh;
        rgba = rotated;
    }
    Ok((width_px, height_px, rgba))
}

pub(super) fn px_to_twip(px: i64, dpi: RenderDpi) -> i64 {
    (px as f64 * 1440.0 / dpi.get()).round() as i64
}

pub(super) fn blend_rgba(
    dst: &mut [u8],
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
    let i = (y as usize * width as usize + x as usize) * 4;
    if cov == 255 {
        dst[i..i + 3].copy_from_slice(&color);
        dst[i + 3] = 255;
        return;
    }
    let src_a = u16::from(cov);
    let dst_a = u16::from(dst[i + 3]);
    let out_a = src_a + (dst_a * (255 - src_a) + 127) / 255;
    if out_a == 0 {
        dst[i..i + 4].fill(0);
        return;
    }
    for k in 0..3 {
        let src = u32::from(color[k]) * u32::from(src_a);
        let keep = u32::from(dst[i + k]) * u32::from(dst_a) * u32::from(255 - src_a) / 255;
        dst[i + k] = ((src + keep + u32::from(out_a) / 2) / u32::from(out_a)) as u8;
    }
    dst[i + 3] = out_a as u8;
}

pub(super) fn rotate_rgba(
    src: &[u8],
    width: u32,
    height: u32,
    deg: f64,
) -> Result<(u32, u32, Vec<u8>), Error> {
    let expect = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    if src.len() != expect {
        return Err(unsupported());
    }
    let mut deg = deg % 360.0;
    if deg < 0.0 {
        deg += 360.0;
    }
    if deg < 1e-9 || (deg - 360.0).abs() < 1e-9 {
        return Ok((width, height, src.to_vec()));
    }
    let rad = deg.to_radians();
    let (cos, sin) = (rad.cos(), rad.sin());
    let cx = f64::from(width) / 2.0;
    let cy = f64::from(height) / 2.0;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in [
        (0.0, 0.0),
        (f64::from(width), 0.0),
        (0.0, f64::from(height)),
        (f64::from(width), f64::from(height)),
    ] {
        let dx = x - cx;
        let dy = y - cy;
        let rx = cx + dx * cos - dy * sin;
        let ry = cy + dx * sin + dy * cos;
        min_x = min_x.min(rx);
        min_y = min_y.min(ry);
        max_x = max_x.max(rx);
        max_y = max_y.max(ry);
    }
    let out_w = (max_x.ceil() - min_x.floor()).max(1.0) as u32;
    let out_h = (max_y.ceil() - min_y.floor()).max(1.0) as u32;
    if u64::from(out_w).saturating_mul(u64::from(out_h)) > MAX_PX.saturating_mul(MAX_PX) {
        return Err(unsupported());
    }
    let mut out = vec![0u8; out_w as usize * out_h as usize * 4];
    // 逆旋转：目标像素映射回源（顺时针 θ 的逆是 -θ）。
    let (icos, isin) = (cos, -sin);
    let ocx = f64::from(out_w) / 2.0;
    let ocy = f64::from(out_h) / 2.0;
    for y in 0..out_h {
        for x in 0..out_w {
            let dx = f64::from(x) + 0.5 - ocx;
            let dy = f64::from(y) + 0.5 - ocy;
            let sx = cx + dx * icos - dy * isin - 0.5;
            let sy = cy + dx * isin + dy * icos - 0.5;
            let pix = sample_rgba_at(src, width, height, sx, sy);
            if pix[3] == 0 {
                continue;
            }
            let i = (y as usize * out_w as usize + x as usize) * 4;
            out[i..i + 4].copy_from_slice(&pix);
        }
    }
    Ok((out_w, out_h, out))
}

pub(super) fn sample_rgba_at(src: &[u8], width: u32, height: u32, x: f64, y: f64) -> [u8; 4] {
    if width == 0 || height == 0 {
        return [0, 0, 0, 0];
    }
    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;
    let p00 = sample_rgba_clamp(src, width, height, x0, y0);
    let p10 = sample_rgba_clamp(src, width, height, x1, y0);
    let p01 = sample_rgba_clamp(src, width, height, x0, y1);
    let p11 = sample_rgba_clamp(src, width, height, x1, y1);
    let mut out = [0u8; 4];
    for k in 0..4 {
        let v = (1.0 - fx) * (1.0 - fy) * f64::from(p00[k])
            + fx * (1.0 - fy) * f64::from(p10[k])
            + (1.0 - fx) * fy * f64::from(p01[k])
            + fx * fy * f64::from(p11[k]);
        out[k] = v.round().clamp(0.0, 255.0) as u8;
    }
    out
}

pub(super) fn sample_rgba_clamp(src: &[u8], width: u32, height: u32, x: i64, y: i64) -> [u8; 4] {
    if x < 0 || y < 0 || x >= i64::from(width) || y >= i64::from(height) {
        return [0, 0, 0, 0];
    }
    let i = (y as usize * width as usize + x as usize) * 4;
    [src[i], src[i + 1], src[i + 2], src[i + 3]]
}

pub(super) fn is_word_header_part(part: &str) -> bool {
    let name = part
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(part)
        .to_ascii_lowercase();
    name.starts_with("header") && name.ends_with(".xml")
}

pub(super) fn vml_style_value(style: &str, key: &str) -> Option<String> {
    for part in style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once(':') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case(key) {
            return Some(v.trim().to_string());
        }
    }
    None
}

pub(super) fn vml_style_keys_supported(style: &str) -> Result<(), Error> {
    for part in style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, _)) = part.split_once(':') else {
            return Err(unsupported());
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "position" | "width" | "height" | "left" | "top" | "z-index" => {}
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

pub(super) fn parse_vml_pt(raw: &str, allow_zero: bool) -> Result<f64, Error> {
    let raw = raw.trim();
    let Some(num) = raw
        .strip_suffix("pt")
        .or_else(|| raw.strip_suffix("PT"))
        .or_else(|| raw.strip_suffix("Pt"))
    else {
        return Err(unsupported());
    };
    let n: f64 = num.trim().parse().map_err(|_| unsupported())?;
    if !n.is_finite() || n < 0.0 || (!allow_zero && n == 0.0) {
        return Err(unsupported());
    }
    Ok(n)
}

pub(super) fn pt_to_emu_round(pt: f64) -> Result<i64, Error> {
    let emu = (pt * 12_700.0).round();
    if !emu.is_finite() || emu < 0.0 || emu > 1_000_000_000.0 {
        return Err(unsupported());
    }
    Ok(emu as i64)
}

pub(super) fn first_font_family(raw: &str) -> Result<String, Error> {
    let first = raw.split(',').next().ok_or_else(unsupported)?.trim();
    let name = first.trim_matches(|c| c == '"' || c == '\'').trim();
    if name.is_empty() {
        return Err(unsupported());
    }
    Ok(name.to_string())
}

/// 页眉 `w:pict` 里带 `v:textpath` 的绝对定位文字水印。官方 ExportAsFixedFormat
/// 把无 left/top 的 100pt×50pt 形状放在页左边距与页眉顶距，勾边画出字符串，
/// 不页心居中、不旋转、不冲蚀填色。其它 VML pict 仍 NI。缺 `xmlns:v` 的包
/// 官方打不开，不强制 Export；解析器对未绑定前缀仍可读时按同一排法画。
pub(super) fn parse_header_vml_textpath_watermark(
    doc_part: &str,
    pict: &Element,
    dpi: RenderDpi,
) -> Result<PendingFloat, Error> {
    if !is_word_header_part(doc_part) {
        return Err(unsupported());
    }
    let mut shape: Option<&Element> = None;
    for child in pict.element_children() {
        match child.local_name() {
            "shape" => {
                if shape.is_some() {
                    return Err(unsupported());
                }
                shape = Some(child);
            }
            "shapetype" | "group" | "rect" | "oval" | "line" | "imagedata" => {
                return Err(unsupported());
            }
            _ => return Err(unsupported()),
        }
    }
    let shape = shape.ok_or_else(unsupported)?;
    for (name, value) in shape.attrs.iter() {
        match local_of(name) {
            "id" | "style" | "type" => {}
            "filled" | "stroked" | "fillcolor" | "strokecolor" | "strokeweight" => {
                return Err(unsupported());
            }
            _ => {
                if !value.is_empty() {
                    return Err(unsupported());
                }
            }
        }
    }
    if let Some(typ) = shape.attr_local("type") {
        let typ = typ.trim();
        if !typ.is_empty() && typ != "#_x0000_t136" {
            return Err(unsupported());
        }
    }
    let style = shape.attr_local("style").ok_or_else(unsupported)?;
    vml_style_keys_supported(style)?;
    let pos = vml_style_value(style, "position").ok_or_else(unsupported)?;
    if !pos.eq_ignore_ascii_case("absolute") {
        return Err(unsupported());
    }
    let width_pt = parse_vml_pt(
        &vml_style_value(style, "width").ok_or_else(unsupported)?,
        false,
    )?;
    let height_pt = parse_vml_pt(
        &vml_style_value(style, "height").ok_or_else(unsupported)?,
        false,
    )?;
    let left_pt = match vml_style_value(style, "left") {
        None => 0.0,
        Some(raw) => parse_vml_pt(&raw, true)?,
    };
    let top_pt = match vml_style_value(style, "top") {
        None => 0.0,
        Some(raw) => parse_vml_pt(&raw, true)?,
    };
    let mut textpath: Option<&Element> = None;
    for child in shape.element_children() {
        match child.local_name() {
            "textpath" => {
                if textpath.is_some() {
                    return Err(unsupported());
                }
                textpath = Some(child);
            }
            _ => return Err(unsupported()),
        }
    }
    let textpath = textpath.ok_or_else(unsupported)?;
    if textpath.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, _) in textpath.attrs.iter() {
        match local_of(name) {
            "style" | "string" => {}
            _ => return Err(unsupported()),
        }
    }
    let text = textpath.attr_local("string").ok_or_else(unsupported)?;
    if text.is_empty() {
        return Err(unsupported());
    }
    let tp_style = textpath.attr_local("style").unwrap_or("");
    for part in tp_style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, _)) = part.split_once(':') else {
            return Err(unsupported());
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "font-family" | "font-size" => {}
            _ => return Err(unsupported()),
        }
    }
    let font =
        first_font_family(&vml_style_value(tp_style, "font-family").ok_or_else(unsupported)?)?;
    let size_pt = parse_vml_pt(
        &vml_style_value(tp_style, "font-size").ok_or_else(unsupported)?,
        false,
    )?;
    let cx_emu = pt_to_emu_round(width_pt)?;
    let cy_emu = pt_to_emu_round(height_pt)?;
    let left_emu = pt_to_emu_round(left_pt)?;
    let top_emu = pt_to_emu_round(top_pt)?;
    if cx_emu <= 0 || cy_emu <= 0 {
        return Err(unsupported());
    }
    let width_px = emu_px(cx_emu, dpi)?;
    let height_px = emu_px(cy_emu, dpi)?;
    let rgba = render_vml_outlined_textpath(text, &font, size_pt, width_px, height_px, dpi)?;
    Ok(PendingFloat {
        cx_emu,
        cy_emu,
        width_px,
        height_px,
        rgba,
        wrap: FloatWrap::None,
        side: WrapSide::Both,
        dist_t: 0,
        dist_b: 0,
        dist_l: 0,
        dist_r: 0,
        behind: true,
        watermark: true,
        layout_in_cell: false,
        pos_h: FloatPosH::Offset {
            from: HFrom::Margin,
            emu: left_emu,
        },
        pos_v: FloatPosV::Offset {
            from: VFrom::Margin,
            emu: top_emu,
        },
        precede: FloatPrecede::Simple {
            full_twip: 0,
            origin_twip: 0,
            line_sz: DEFAULT_SZ,
        },
        precede_wrap: None,
        breaks_before: 0,
        polygon: None,
    })
}

pub(super) fn render_vml_outlined_textpath(
    text: &str,
    font: &str,
    size_pt: f64,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let sz = (size_pt * 2.0).round();
    if !sz.is_finite() || sz < 1.0 || sz > 512.0 {
        return Err(unsupported());
    }
    let face = open_run_face(sz as u32, dpi, font, false, false)?;
    let natural = face.typo_width(text);
    if !natural.is_finite() || natural <= 0.0 {
        return Err(unsupported());
    }
    let src_w = natural.ceil() as u32;
    if src_w == 0 || src_w > MAX_PX as u32 || height_px == 0 {
        return Err(unsupported());
    }
    let mut src = vec![0u8; src_w as usize * height_px as usize * 4];
    // Face.draw 的 top 是 typo 行框顶（Calibri 为 2500/2048 em）。官方 textpath
    // 把 1em 字身顶对齐到形状顶，不把 typo 行距空档算进页眉。
    let typo_cell = face.cell_height().unwrap_or_else(|| face.em_box());
    let em_px = dpi.pt_to_px_font(size_pt);
    let text_top = -(typo_cell - em_px).max(0.0);
    // VML 缺省 stroke weight 0.75pt、黑色勾边、白色填充；不发明冲蚀灰或旋转。
    let stroke_px = dpi.pt_to_px_font(0.75).max(0.75);
    const DIRS: [(f64, f64); 16] = [
        (1.0, 0.0),
        (0.92387953251, 0.38268343236),
        (0.70710678118, 0.70710678118),
        (0.38268343236, 0.92387953251),
        (0.0, 1.0),
        (-0.38268343236, 0.92387953251),
        (-0.70710678118, 0.70710678118),
        (-0.92387953251, 0.38268343236),
        (-1.0, 0.0),
        (-0.92387953251, -0.38268343236),
        (-0.70710678118, -0.70710678118),
        (-0.38268343236, -0.92387953251),
        (0.0, -1.0),
        (0.38268343236, -0.92387953251),
        (0.70710678118, -0.70710678118),
        (0.92387953251, -0.38268343236),
    ];
    for (cx, cy) in DIRS {
        let dx = cx * stroke_px;
        let dy = cy * stroke_px;
        face.draw(text, dx, text_top + dy, [0, 0, 0], |px, py, color, cov| {
            blend_rgba(&mut src, src_w, height_px, px, py, color, cov);
        });
    }
    face.draw(
        text,
        0.0,
        text_top,
        [255, 255, 255],
        |px, py, color, cov| {
            blend_rgba(&mut src, src_w, height_px, px, py, color, cov);
        },
    );
    // 白色填充打成透明，只留黑色勾边（含抗锯齿）。
    for px in src.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a == 0 {
            continue;
        }
        let lum = u16::from(px[0]).min(u16::from(px[1])).min(u16::from(px[2]));
        let stroke_a = u16::from(a) * (255 - lum) / 255;
        if stroke_a == 0 {
            px.fill(0);
        } else {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = stroke_a as u8;
        }
    }
    if src_w == width_px {
        return Ok(src);
    }
    // 自然宽度超出形状时压进形状宽度（官方 100pt 盒刚好装满 DRAFT）；不拉高。
    if (src_w as f64) <= f64::from(width_px) {
        let mut out = vec![0u8; width_px as usize * height_px as usize * 4];
        for y in 0..height_px as usize {
            let s = y * src_w as usize * 4;
            let d = y * width_px as usize * 4;
            out[d..d + src_w as usize * 4].copy_from_slice(&src[s..s + src_w as usize * 4]);
        }
        return Ok(out);
    }
    Ok(scale_rgba_x(&src, src_w, height_px, width_px))
}

pub(super) fn scale_rgba_x(src: &[u8], src_w: u32, height: u32, dst_w: u32) -> Vec<u8> {
    let mut out = vec![0u8; dst_w as usize * height as usize * 4];
    let sw = f64::from(src_w);
    let dw = f64::from(dst_w);
    for y in 0..height as usize {
        for x in 0..dst_w as usize {
            let sx = (x as f64 + 0.5) * sw / dw - 0.5;
            let x0 = sx.floor();
            let t = sx - x0;
            let i0 = x0.clamp(0.0, sw - 1.0) as usize;
            let i1 = (i0 + 1).min(src_w as usize - 1);
            let s0 = (y * src_w as usize + i0) * 4;
            let s1 = (y * src_w as usize + i1) * 4;
            let d = (y * dst_w as usize + x) * 4;
            for k in 0..4 {
                let v = (1.0 - t) * f64::from(src[s0 + k]) + t * f64::from(src[s1 + k]);
                out[d + k] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

pub(super) fn render_text_watermark(
    drawing: &Element,
    frame: &Element,
    dpi: RenderDpi,
) -> Result<(i64, i64, u32, u32, Vec<u8>), Error> {
    if !super::super::watermark::is_watermark_drawing(drawing) {
        return Err(unsupported());
    }
    let wsp = find_local_desc(frame, "wsp").ok_or_else(unsupported)?;
    let content = find_local_desc(wsp, "txbxContent").ok_or_else(unsupported)?;
    let mut paras = 0u32;
    let mut text = String::new();
    let mut sz = DEFAULT_SZ;
    let mut fonts = RunFonts::default();
    let mut color = [0xc0u8, 0xc0, 0xc0];
    let mut color_set = false;
    let mut bold = false;
    let mut bold_set = false;
    let mut italic = false;
    let mut italic_set = false;
    let mut sz_set = false;
    let mut fonts_set = false;
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut underline_color = None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    let mut outline_width_pt = 0.14_f64;
    let mut outline_color = [0u8, 0, 0];
    let mut outline_fill_under = false;
    let mut outline_algn_inset = false;
    let mut outline_cmpd_dbl = false;
    let mut emboss = false;
    let mut imprint = false;
    let mut shadow = false;
    let mut run_bdr = None;
    let mut pair_kern = false;
    let mut fit_text_twip = None;
    let mut ea_layout = EaLayout::default();
    let mut saw_rpr = false;
    for child in content.element_children() {
        match child.local_name() {
            "p" => {
                paras = paras.saturating_add(1);
                if paras > 1 {
                    return Err(unsupported());
                }
                for pchild in child.element_children() {
                    match pchild.local_name() {
                        "pPr" => {
                            for pp in pchild.element_children() {
                                match pp.local_name() {
                                    "rPr" => {
                                        parse_plain_rpr(
                                            pp,
                                            &mut sz,
                                            &mut fonts,
                                            &mut color,
                                            &mut color_set,
                                            &mut bold,
                                            &mut bold_set,
                                            &mut italic,
                                            &mut italic_set,
                                            &mut sz_set,
                                            &mut fonts_set,
                                            &mut caps,
                                            &mut spacing_twip,
                                            &mut vert_align,
                                            &mut vanish,
                                            &mut small_caps,
                                            &mut w_scale_pct,
                                            &mut highlight,
                                            &mut underline,
                                            &mut underline_color,
                                            &mut strike,
                                            &mut em,
                                            &mut outline,
                                            &mut outline_width_pt,
                                            &mut outline_color,
                                            &mut outline_fill_under,
                                            &mut outline_algn_inset,
                                            &mut outline_cmpd_dbl,
                                            &mut emboss,
                                            &mut imprint,
                                            &mut shadow,
                                            &mut run_bdr,
                                            &mut pair_kern,
                                            &mut fit_text_twip,
                                            &mut ea_layout,
                                            None,
                                        )?;
                                        if em != EmKind::None || fonts.cs_on {
                                            return Err(unsupported());
                                        }
                                        saw_rpr = true;
                                    }
                                    "jc" | "spacing" | "ind" => {}
                                    _ => return Err(unsupported()),
                                }
                            }
                        }
                        "r" => {
                            for rchild in pchild.element_children() {
                                match rchild.local_name() {
                                    "rPr" => {
                                        parse_plain_rpr(
                                            rchild,
                                            &mut sz,
                                            &mut fonts,
                                            &mut color,
                                            &mut color_set,
                                            &mut bold,
                                            &mut bold_set,
                                            &mut italic,
                                            &mut italic_set,
                                            &mut sz_set,
                                            &mut fonts_set,
                                            &mut caps,
                                            &mut spacing_twip,
                                            &mut vert_align,
                                            &mut vanish,
                                            &mut small_caps,
                                            &mut w_scale_pct,
                                            &mut highlight,
                                            &mut underline,
                                            &mut underline_color,
                                            &mut strike,
                                            &mut em,
                                            &mut outline,
                                            &mut outline_width_pt,
                                            &mut outline_color,
                                            &mut outline_fill_under,
                                            &mut outline_algn_inset,
                                            &mut outline_cmpd_dbl,
                                            &mut emboss,
                                            &mut imprint,
                                            &mut shadow,
                                            &mut run_bdr,
                                            &mut pair_kern,
                                            &mut fit_text_twip,
                                            &mut ea_layout,
                                            None,
                                        )?;
                                        if em != EmKind::None || fonts.cs_on {
                                            return Err(unsupported());
                                        }
                                        saw_rpr = true;
                                    }
                                    "t" => text.push_str(&element_text(rchild)),
                                    "br" | "cr" | "tab" => return Err(unsupported()),
                                    _ => return Err(unsupported()),
                                }
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
            _ => return Err(unsupported()),
        }
    }
    let _ = saw_rpr;
    if vert_align != VertAlign::Baseline
        || vanish
        || small_caps
        || w_scale_pct != 100
        || highlight.is_some()
        || underline != UnderlineKind::None
        || strike != StrikeKind::None
        || em != EmKind::None
        || fonts.cs_on
    {
        return Err(unsupported());
    }
    if text.is_empty() {
        return Err(unsupported());
    }
    let extent = frame.child_by_local("extent").ok_or_else(unsupported)?;
    let cx: i64 = extent
        .attr_local("cx")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let cy: i64 = extent
        .attr_local("cy")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let width_px = emu_px(cx, dpi)?;
    let height_px = emu_px(cy, dpi)?;
    if width_px == 0 || height_px == 0 {
        return Err(unsupported());
    }
    if u64::from(width_px).saturating_mul(u64::from(height_px)) > MAX_PX.saturating_mul(MAX_PX) {
        return Err(unsupported());
    }
    let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if text.chars().any(is_east_asia_char) {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    } else {
        None
    };
    let typo_w = typo_width_mixed(&text, &ascii, east.as_ref());
    let line_h = f64::from(twip_px_unclamped(line_advance_twip(sz)?, dpi)?);
    let mut x = ((f64::from(width_px) - typo_w) / 2.0).max(0.0);
    // bodyPr/@anchor defaults to top. The sample watermark omits anchor.
    let anchor = find_local_desc(wsp, "bodyPr")
        .and_then(|body| body.attr_local("anchor"))
        .unwrap_or("t");
    let y = match anchor {
        "ctr" => ((f64::from(height_px) - line_h) / 2.0).max(0.0),
        "b" => (f64::from(height_px) - line_h).max(0.0),
        _ => 0.0,
    };
    let mut buf = String::new();
    let mut current_is_ea: Option<bool> = None;
    let mut flush = |buf: &mut String, is_ea: bool, x: &mut f64| {
        if buf.is_empty() {
            return;
        }
        let face = if is_ea {
            east.as_ref().unwrap_or(&ascii)
        } else {
            &ascii
        };
        let adv = face.typo_width(buf);
        face.draw(buf, *x, y, color, |px, py, color, cov| {
            blend_rgba(&mut rgba, width_px, height_px, px, py, color, cov);
        });
        *x += adv;
        buf.clear();
    };
    for ch in text.chars() {
        let is_ea = is_east_asia_char(ch);
        if current_is_ea != Some(is_ea) && !buf.is_empty() {
            flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
        }
        current_is_ea = Some(is_ea);
        buf.push(ch);
    }
    if !buf.is_empty() {
        flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
    }
    let rot = xfrm_rot_deg(wsp)?;
    if rot != 0.0 {
        let (rw, rh, rotated) = rotate_rgba(&rgba, width_px, height_px, rot)?;
        return Ok((cx, cy, rw, rh, rotated));
    }
    Ok((cx, cy, width_px, height_px, rgba))
}

pub(super) fn parse_drawing(
    pkg: &Package,
    doc_part: &str,
    drawing: &Element,
    dpi: RenderDpi,
) -> Result<DrawnPic, Error> {
    let children: Vec<&Element> = drawing.element_children().collect();
    if children.len() != 1 {
        return Err(unsupported());
    }
    match children[0].local_name() {
        "inline" => {
            let frame = decode_pic_frame(pkg, doc_part, drawing, children[0], dpi, false)?;
            Ok(DrawnPic::Inline {
                cx_emu: frame.0,
                cy_emu: frame.1,
                width_px: frame.2,
                height_px: frame.3,
                rgba: frame.4,
            })
        }
        "anchor" => Ok(DrawnPic::Float(parse_anchor(
            pkg,
            doc_part,
            drawing,
            children[0],
            dpi,
        )?)),
        _ => Err(unsupported()),
    }
}

/// Word-hosted c:chart in wp:inline/anchor. Painted via
/// `render_clustered_chart_at` → ChartHost::Excel so chartSpace without
/// `c:spPr`/`a:ln` gets official Word Export defaults: roundedCorners
/// true and the 1px gray outer border (`read_frame_with`). Do not invent
/// plotArea manualLayout; font-face residuals are not overfitted.
pub(super) fn try_decode_hosted_chart(
    pkg: &Package,
    doc_part: &str,
    frame: &Element,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(data) = find_local_desc(frame, "graphicData") else {
        return Ok(None);
    };
    let uri = data
        .attr("uri")
        .or_else(|| data.attr_local("uri"))
        .unwrap_or("")
        .trim_end_matches('/');
    let chart = data.child_by_local("chart");
    if uri == crate::chart::CHARTEX_NS {
        let chart = chart.ok_or_else(unsupported)?;
        let rid = chart
            .attr_local("id")
            .filter(|s| !s.is_empty())
            .ok_or_else(unsupported)?;
        let part = opc::resolve_id(pkg, doc_part, rid).map_err(|_| unsupported())?;
        let bytes = pkg.get(&part).map_err(|_| unsupported())?;
        let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
        let theme = pkg.get("/word/theme/theme1.xml").ok();
        let png = crate::xlsx::render_chartex_at(&doc.root, width_px, height_px, theme, dpi)
            .map_err(|_| unsupported())?;
        let (w, h, rgba) = decode_png(&png)?;
        if w != width_px || h != height_px {
            return Err(unsupported());
        }
        return Ok(Some(rgba));
    }
    if uri != crate::chart::CHART_NS && chart.is_none() {
        return Ok(None);
    }
    let chart = chart.ok_or_else(unsupported)?;
    let rid = chart
        .attr_local("id")
        .filter(|s| !s.is_empty())
        .ok_or_else(unsupported)?;
    let part = opc::resolve_id(pkg, doc_part, rid).map_err(|_| unsupported())?;
    let bytes = pkg.get(&part).map_err(|_| unsupported())?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    let theme = pkg.get("/word/theme/theme1.xml").ok();
    let blips = load_word_chart_blips(pkg, &part);
    let png = crate::xlsx::render_chart_with_blips_at(
        &doc.root,
        width_px,
        height_px,
        theme,
        dpi,
        &blips,
        crate::xlsx::ChartHost::Excel,
    )
    .map_err(|_| unsupported())?;
    let (w, h, rgba) = decode_png(&png)?;
    if w != width_px || h != height_px {
        return Err(unsupported());
    }
    Ok(Some(rgba))
}

/// Word-hosted dgm diagram in wp:inline/anchor. Official Word 16 Export of
/// cache-less cycle and list SmartArt (1..=8 visible nodes) is usable: 5:3
/// rectangles in a measured grid (last row centered), theme accent1 fill,
/// lt1/white text, no arrows, no ellipses, and no visible outer frame (the
/// 0.14 pt PDF hairline is not painted at 96 dpi). Do not reuse the PPT
/// circular-ellipse+arrow fallback, and do not invent an SVG rasterizer or
/// official-blank output. Official org typo was blank, so org stays NI; more
/// than 8 nodes stay NI. A present-but-unpaintable diagram fails the page
/// (do not silently skip). 4-node packing stays on the originally measured
/// word_cycle4_boxes path.

fn load_word_chart_blips(
    pkg: &Package,
    chart_part: &str,
) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut blips = std::collections::BTreeMap::new();
    let Ok(rels) = opc::Relationships::from_package(pkg, chart_part) else {
        return blips;
    };
    for rel in &rels.rels {
        if rel.is_external() || !rel.rel_type.ends_with("/image") {
            continue;
        }
        let Ok(media) = opc::resolve_id(pkg, chart_part, &rel.id) else {
            continue;
        };
        let Ok(bytes) = pkg.get(&media) else {
            continue;
        };
        blips.insert(rel.id.clone(), bytes.to_vec());
    }
    blips
}

pub(super) fn try_decode_hosted_smartart(
    pkg: &Package,
    doc_part: &str,
    frame: &Element,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(data) = find_local_desc(frame, "graphicData") else {
        return Ok(None);
    };
    let uri = data
        .attr("uri")
        .or_else(|| data.attr_local("uri"))
        .unwrap_or("");
    if !crate::smartart::is_diagram_uri(uri) {
        return Ok(None);
    }
    let ids = crate::smartart::rel_ids(frame);
    let dm = ids.dm.filter(|s| !s.is_empty()).ok_or_else(unsupported)?;
    let data_part = opc::resolve_id(pkg, doc_part, &dm).map_err(|_| unsupported())?;
    // Word stores a drawing cache for SmartArt. Paint that cache with the same
    // cache renderer used for slides, instead of the no-cache grid.
    if width_px > 0 && height_px > 0 {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_cache(
            pkg,
            doc_part,
            &data_part,
            &mut rgb,
            width_px,
            height_px,
            dpi,
            0,
            0,
            width_px as i32,
            height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
                dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    let bytes = pkg.get(&data_part).map_err(|_| unsupported())?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    let texts = diagram_visible_texts(&doc.root);
    if texts.is_empty() {
        return Err(unsupported());
    }
    // Prefer paint families used by PPTX fallback so Word no-cache SmartArt is
    // not limited to CRUD List/Cycle. Packing still uses the measured grid helper.
    let _family = ids
        .lo
        .as_deref()
        .and_then(|lo| crate::smartart::unique_id_of(pkg, doc_part, lo))
        .as_deref()
        .map(crate::smartart::paint_family_of)
        .unwrap_or(crate::smartart::PaintFamily::ListSnake);
    if !(1..=8).contains(&texts.len()) {
        return Err(unsupported());
    }
    if width_px == 0 || height_px == 0 {
        return Err(unsupported());
    }
    if u64::from(width_px).saturating_mul(u64::from(height_px)) > MAX_PX.saturating_mul(MAX_PX) {
        return Err(unsupported());
    }
    // No drawing cache: basic and vertical process use the layout's linear
    // constraints, the same placement the cached drawing shows.
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_linear_process(
            pkg,
            doc_part,
            &data_part,
            ids.lo.as_deref(),
            &mut rgb,
            width_px,
            height_px,
            dpi,
            width_px as i32,
            height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
                dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_org_chart(
            pkg,
            doc_part,
            &data_part,
            ids.lo.as_deref(),
            &mut rgb,
            width_px,
            height_px,
            dpi,
            width_px as i32,
            height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
                dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_hierarchy(
            pkg,
            doc_part,
            &data_part,
            ids.lo.as_deref(),
            &mut rgb,
            width_px,
            height_px,
            dpi,
            width_px as i32,
            height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
                dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_list(
            pkg,
            doc_part,
            &data_part,
            ids.lo.as_deref(),
            &mut rgb,
            width_px,
            height_px,
            dpi,
            width_px as i32,
            height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
                dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_cycle(
            pkg,
            doc_part,
            &data_part,
            ids.lo.as_deref(),
            &mut rgb,
            width_px,
            height_px,
            dpi,
            width_px as i32,
            height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
                dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_process5(
            pkg, doc_part, &data_part, ids.lo.as_deref(), &mut rgb, width_px, height_px, dpi,
            width_px as i32, height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0]; dst[1] = src[1]; dst[2] = src[2]; dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_matrix(
            pkg, doc_part, &data_part, ids.lo.as_deref(), &mut rgb, width_px, height_px, dpi,
            width_px as i32, height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0]; dst[1] = src[1]; dst[2] = src[2]; dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_pyramid(
            pkg, doc_part, &data_part, ids.lo.as_deref(), &mut rgb, width_px, height_px, dpi,
            width_px as i32, height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0]; dst[1] = src[1]; dst[2] = src[2]; dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_radial(
            pkg, doc_part, &data_part, ids.lo.as_deref(), &mut rgb, width_px, height_px, dpi,
            width_px as i32, height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0]; dst[1] = src[1]; dst[2] = src[2]; dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    {
        let mut rgb = vec![255u8; width_px as usize * height_px as usize * 3];
        if crate::pptx::paint_host_smartart_horg(
            pkg, doc_part, &data_part, ids.lo.as_deref(), &mut rgb, width_px, height_px, dpi,
            width_px as i32, height_px as i32,
        ) {
            let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
            for (src, dst) in rgb.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
                dst[0] = src[0]; dst[1] = src[1]; dst[2] = src[2]; dst[3] = 255;
            }
            return Ok(Some(rgba));
        }
    }
    let boxes =
        word_cycle_boxes(texts.len(), width_px as i32, height_px as i32).ok_or_else(unsupported)?;
    if boxes.len() != texts.len() {
        return Err(unsupported());
    }
    let fill =
        crate::theme::ops::scheme_slot_rgb(pkg, doc_part, "accent1").unwrap_or([0x15, 0x60, 0x82]);
    let text_color =
        crate::theme::ops::scheme_slot_rgb(pkg, doc_part, "lt1").unwrap_or([255, 255, 255]);
    let fonts = word_diagram_fonts(pkg);
    let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
    for (text, (bx, by, bw, bh)) in texts.iter().zip(boxes) {
        fill_rect_rgba(
            &mut rgba,
            width_px,
            height_px,
            bx,
            by,
            bx + bw,
            by + bh,
            fill,
        );
        if !text.is_empty() {
            paint_word_cycle_node_text(
                &mut rgba, width_px, height_px, dpi, bx, by, bw, bh, text, &fonts, text_color,
            )?;
        }
    }
    Ok(Some(rgba))
}

pub(super) fn diagram_visible_texts(root: &Element) -> Vec<String> {
    let Some(lst) = crate::xml::find_by_local(root, "ptLst") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for pt in lst.element_children() {
        if pt.local_name() != "pt" {
            continue;
        }
        let typ = pt.attr_local("type").unwrap_or("node");
        if typ != "node" && typ != "asst" {
            continue;
        }
        let text = pt
            .child_by_local("t")
            .map(collect_diagram_t)
            .unwrap_or_default();
        out.push(text);
    }
    out
}

pub(super) fn collect_diagram_t(t: &Element) -> String {
    let mut out = String::new();
    for n in &t.children {
        if let Node::Element(e) = n {
            collect_diagram_t_br(e, &mut out);
        }
    }
    out
}

pub(super) fn collect_diagram_t_br(el: &Element, out: &mut String) {
    match el.local_name() {
        "t" => {
            out.push_str(&el.text_content());
            return;
        }
        "br" => out.push('\n'),
        _ => {}
    }
    for n in &el.children {
        if let Node::Element(e) = n {
            collect_diagram_t_br(e, out);
        }
    }
}

pub(super) fn word_diagram_fonts(pkg: &Package) -> RunFonts {
    let mut fonts = RunFonts::default();
    let Ok(bytes) = pkg.get("/word/theme/theme1.xml") else {
        return fonts;
    };
    let Ok(doc) = xml::parse(bytes) else {
        return fonts;
    };
    let Some(minor) = find_local_desc(&doc.root, "minorFont") else {
        return fonts;
    };
    if let Some(latin) = minor
        .child_by_local("latin")
        .and_then(|e| e.attr_local("typeface"))
    {
        if reject_theme_font(latin).is_ok() {
            fonts.ascii = latin.to_string();
        }
    }
    if let Some(ea) = minor
        .child_by_local("ea")
        .and_then(|e| e.attr_local("typeface"))
    {
        if reject_theme_font(ea).is_ok() {
            fonts.east_asia = ea.to_string();
        }
    }
    fonts
}

/// Official typo of Word-hosted cycle and list diagrams (1..=8 nodes, no
/// drawing cache): 5:3 rectangles, gap = node_h/6 on both axes, choose the
/// (cols, rows=ceil(n/cols)) grid that fits and has the largest node area,
/// filling height or width, and center a short last row in the object width.
/// 4-node packing stays on the originally measured word_cycle4_boxes path
/// (including its 4x1 fill-width candidate).
pub(super) fn word_cycle_boxes(n: usize, w: i32, h: i32) -> Option<Vec<(i32, i32, i32, i32)>> {
    if n == 4 {
        return word_cycle4_boxes(w, h);
    }
    if n == 0 || n > 8 || w <= 0 || h <= 0 {
        return None;
    }
    let n_i = i32::try_from(n).ok()?;
    let w = w as f64;
    let h = h as f64;
    let mut best: Option<(f64, f64, f64, f64, f64, i32, i32)> = None;
    let consider = |nw: f64,
                    nh: f64,
                    gap: f64,
                    pad_x: f64,
                    pad_y: f64,
                    cols: i32,
                    rows: i32,
                    best: &mut Option<(f64, f64, f64, f64, f64, i32, i32)>| {
        if nw <= 1.0 || nh <= 1.0 || gap < 0.0 {
            return;
        }
        if pad_x < -0.51 || pad_y < -0.51 {
            return;
        }
        let area = nw * nh;
        if best
            .as_ref()
            .map(|(bnw, bnh, _, _, _, _, _)| area > bnw * bnh + 0.5)
            .unwrap_or(true)
        {
            *best = Some((nw, nh, gap, pad_x.max(0.0), pad_y.max(0.0), cols, rows));
        }
    };
    for cols in 1..=n_i {
        let rows = (n_i + cols - 1) / cols;
        // Fill height: nh = 6h/(7R-1), gap = nh/6.
        {
            let nh = 6.0 * h / f64::from(7 * rows - 1);
            let gap = nh / 6.0;
            let nw = nh * 5.0 / 3.0;
            let total_w = f64::from(cols) * nw + f64::from(cols - 1) * gap;
            consider(nw, nh, gap, (w - total_w) / 2.0, 0.0, cols, rows, &mut best);
        }
        // Fill width: nw = 10w/(11C-1), gap = nh/6.
        {
            let nw = 10.0 * w / f64::from(11 * cols - 1);
            let nh = nw * 3.0 / 5.0;
            let gap = nh / 6.0;
            let total_h = f64::from(rows) * nh + f64::from(rows - 1) * gap;
            consider(nw, nh, gap, 0.0, (h - total_h) / 2.0, cols, rows, &mut best);
        }
    }
    let (nw, nh, gap, pad_x, pad_y, cols, rows) = best?;
    let mut out = Vec::with_capacity(n);
    let mut placed = 0usize;
    for r in 0..rows {
        let remaining = n - placed;
        let count = remaining.min(cols as usize);
        let count_i = i32::try_from(count).ok()?;
        let row_w = f64::from(count_i) * nw + f64::from((count_i - 1).max(0)) * gap;
        let xorg = if count_i < cols {
            (w - row_w) / 2.0
        } else {
            pad_x
        };
        let y0 = pad_y + f64::from(r) * (nh + gap);
        for c in 0..count_i {
            let x0 = xorg + f64::from(c) * (nw + gap);
            let x = x0.round() as i32;
            let y = y0.round() as i32;
            let rw = ((x0 + nw).round() as i32 - x).max(1);
            let rh = ((y0 + nh).round() as i32 - y).max(1);
            out.push((x, y, rw, rh));
            placed += 1;
        }
    }
    Some(out)
}

/// Official-measured packing for a 4-node Word cycle with no drawing cache:
/// each node is a 5:3 rectangle, gap = node_h/6, and the grid (2x2 fill-height,
/// 2x2 fill-width, 1x4 fill-height, or 4x1 fill-width) that fits and yields
/// the largest node area is used. Measured on official Export of 576x259,
/// 576x576, 259x576, and 480x288 fixtures.
pub(super) fn word_cycle4_boxes(w: i32, h: i32) -> Option<Vec<(i32, i32, i32, i32)>> {
    let w = w as f64;
    let h = h as f64;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let mut best: Option<(f64, f64, f64, f64, f64, i32, i32)> = None;
    let consider = |nw: f64,
                    nh: f64,
                    gap: f64,
                    pad_x: f64,
                    pad_y: f64,
                    cols: i32,
                    rows: i32,
                    best: &mut Option<(f64, f64, f64, f64, f64, i32, i32)>| {
        if nw <= 1.0 || nh <= 1.0 || gap < 0.0 {
            return;
        }
        if pad_x < -0.51 || pad_y < -0.51 {
            return;
        }
        let area = nw * nh;
        if best
            .as_ref()
            .map(|(bnw, bnh, _, _, _, _, _)| area > bnw * bnh + 0.5)
            .unwrap_or(true)
        {
            *best = Some((nw, nh, gap, pad_x.max(0.0), pad_y.max(0.0), cols, rows));
        }
    };
    // 2x2, fill height: node_h = 6h/13, gap = h/13.
    {
        let gap = h / 13.0;
        let nh = 6.0 * h / 13.0;
        let nw = nh * 5.0 / 3.0;
        let pad_x = (w - (2.0 * nw + gap)) / 2.0;
        consider(nw, nh, gap, pad_x, 0.0, 2, 2, &mut best);
    }
    // 2x2, fill width: node_w = 10w/21, gap = w/21.
    {
        let gap = w / 21.0;
        let nw = 10.0 * w / 21.0;
        let nh = nw * 3.0 / 5.0;
        let pad_y = (h - (2.0 * nh + gap)) / 2.0;
        consider(nw, nh, gap, 0.0, pad_y, 2, 2, &mut best);
    }
    // 1x4, fill height: node_h = 2h/9, gap = h/27.
    {
        let gap = h / 27.0;
        let nh = 2.0 * h / 9.0;
        let nw = nh * 5.0 / 3.0;
        let pad_x = (w - nw) / 2.0;
        consider(nw, nh, gap, pad_x, 0.0, 1, 4, &mut best);
    }
    // 4x1, fill width: node_w = 2w/9, gap = w/27.
    {
        let gap = w / 27.0;
        let nw = 2.0 * w / 9.0;
        let nh = nw * 3.0 / 5.0;
        let pad_y = (h - nh) / 2.0;
        consider(nw, nh, gap, 0.0, pad_y, 4, 1, &mut best);
    }
    let (nw, nh, gap, pad_x, pad_y, cols, rows) = best?;
    let mut out = Vec::with_capacity(4);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = pad_x + f64::from(c) * (nw + gap);
            let y0 = pad_y + f64::from(r) * (nh + gap);
            let x = x0.round() as i32;
            let y = y0.round() as i32;
            let rw = ((x0 + nw).round() as i32 - x).max(1);
            let rh = ((y0 + nh).round() as i32 - y).max(1);
            out.push((x, y, rw, rh));
        }
    }
    Some(out)
}

pub(super) fn fill_rect_rgba(
    dst: &mut [u8],
    width: u32,
    height: u32,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: [u8; 3],
) {
    let x1 = x1.max(0);
    let y1 = y1.max(0);
    let x2 = x2.min(width as i32);
    let y2 = y2.min(height as i32);
    if x2 <= x1 || y2 <= y1 {
        return;
    }
    for y in y1..y2 {
        for x in x1..x2 {
            let i = (y as usize * width as usize + x as usize) * 4;
            dst[i..i + 3].copy_from_slice(&color);
            dst[i + 3] = 255;
        }
    }
}

pub(super) fn paint_word_cycle_node_text(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &RunFonts,
    color: [u8; 3],
) -> Result<(), Error> {
    if bw <= 0 || bh <= 0 || text.is_empty() {
        return Ok(());
    }
    // Official Latin 48 pt in a 119 px node is 0.4 * node_h points. Shrink
    // to stay inside the rectangle; face/size residuals (DengXian vs library
    // default, official 40 pt 微软雅黑 on two-character nodes) are not overfitted.
    let mut sz = ((0.8 * f64::from(bh)).round() as u32).max(2);
    if sz % 2 == 1 {
        sz += 1;
    }
    let pad = ((0.08 * f64::from(bw.min(bh))).round() as i32).max(2);
    let inner_w = f64::from((bw - pad * 2).max(1));
    let inner_h = f64::from((bh - pad * 2).max(1));
    let mut ascii = open_run_face(sz, dpi, &fonts.ascii, false, false)?;
    let mut east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, false, false)?)
    };
    let metrics = |ascii: &Face, east: Option<&Face>| -> (f64, f64) {
        let tw = typo_width_mixed(text, ascii, east);
        let face = text
            .chars()
            .next()
            .map(|ch| face_for_char(ch, ascii, east))
            .unwrap_or(ascii);
        let body = face.typo_ascent_px() + face.descent();
        (tw, body)
    };
    let (mut tw, mut body) = metrics(&ascii, east.as_ref());
    while sz > 4 && (tw > inner_w || body > inner_h) {
        sz -= 2;
        ascii = open_run_face(sz, dpi, &fonts.ascii, false, false)?;
        east = if fonts.east_asia == fonts.ascii {
            None
        } else {
            Some(open_run_face(sz, dpi, &fonts.east_asia, false, false)?)
        };
        let m = metrics(&ascii, east.as_ref());
        tw = m.0;
        body = m.1;
    }
    let face0 = text
        .chars()
        .next()
        .map(|ch| face_for_char(ch, &ascii, east.as_ref()))
        .unwrap_or(&ascii);
    let ascent = face0.typo_ascent_px();
    let descent = face0.descent();
    let mut x = f64::from(bx) + (f64::from(bw) - tw) / 2.0;
    // Face::draw takes typo top (baseline = top + ascent). Official text is
    // vertically centered in the node; the previous y used the baseline
    // formula, which shifted CJK glyphs down by one ascent and the next
    // node's fill clipped them. Measured on official 4-node cycle typo.
    let y = f64::from(by) + (f64::from(bh) - (ascent + descent)) / 2.0;
    let mut buf = String::new();
    let mut current_is_ea: Option<bool> = None;
    let mut flush = |buf: &mut String, is_ea: bool, x: &mut f64| {
        let face = if is_ea {
            east.as_ref().unwrap_or(&ascii)
        } else {
            &ascii
        };
        let adv = face.typo_width(buf);
        face.draw(buf, *x, y, color, |px, py, color, cov| {
            blend_rgba(rgba, width, height, px, py, color, cov);
        });
        *x += adv;
        buf.clear();
    };
    for ch in text.chars() {
        let is_ea = is_east_asia_char(ch);
        if current_is_ea != Some(is_ea) && !buf.is_empty() {
            flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
        }
        current_is_ea = Some(is_ea);
        buf.push(ch);
    }
    if !buf.is_empty() {
        flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
    }
    Ok(())
}

pub(super) fn decode_pic_frame(
    pkg: &Package,
    doc_part: &str,
    drawing: &Element,
    frame: &Element,
    dpi: RenderDpi,
    allow_dist: bool,
) -> Result<(i64, i64, u32, u32, Vec<u8>), Error> {
    let extent = frame.child_by_local("extent").ok_or_else(unsupported)?;
    let cx: i64 = extent
        .attr_local("cx")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let cy: i64 = extent
        .attr_local("cy")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let width_px = emu_px(cx, dpi)?;
    let height_px = emu_px(cy, dpi)?;
    if !allow_dist {
        for key in ["distT", "distB", "distL", "distR"] {
            if let Some(v) = frame.attr_local(key) {
                if v != "0" {
                    return Err(unsupported());
                }
            }
        }
    }
    if let Some(rgba) = try_decode_hosted_chart(pkg, doc_part, frame, width_px, height_px, dpi)? {
        return Ok((cx, cy, width_px, height_px, rgba));
    }
    if let Some(rgba) = try_decode_hosted_smartart(pkg, doc_part, frame, width_px, height_px, dpi)?
    {
        return Ok((cx, cy, width_px, height_px, rgba));
    }
    let pic = find_local_desc(frame, "pic").ok_or_else(unsupported)?;
    let blip_fill = pic.child_by_local("blipFill").ok_or_else(unsupported)?;
    if blip_fill.child_by_local("tile").is_some() || fill_rect_moves(blip_fill) {
        return Err(unsupported());
    }
    let blip = blip_fill.child_by_local("blip").ok_or_else(unsupported)?;
    let alpha_mod = blip_alpha_mod(blip)?;
    let rid = super::super::picture::blip_embed(drawing).ok_or_else(unsupported)?;
    if super::super::picture::blip_link(drawing).is_some()
        && super::super::picture::blip_embed(drawing).is_none()
    {
        return Err(unsupported());
    }
    let media = super::super::picture::resolve_embed(pkg, doc_part, &rid)?;
    let bytes = pkg.get(&media)?;
    let (mut sw, mut sh, mut rgba) =
        crate::raster::decode_portable_rgba(bytes).ok_or_else(unsupported)?;
    if let Some((sx, sy, cw, ch)) = src_rect_window(blip_fill, sw, sh)? {
        rgba = crop_rgba(&rgba, sw, sh, sx, sy, cw, ch)?;
        sw = cw;
        sh = ch;
    }
    let mut rgba = if sw == width_px && sh == height_px {
        rgba
    } else {
        scale_rgba(&rgba, sw, sh, width_px, height_px)?
    };
    if let Some(amt) = alpha_mod {
        apply_alpha_mod(&mut rgba, amt);
    }
    // Inline/anchor pic: apply pic/spPr/xfrm flip then rot (PPT order).
    let (width_px, height_px, rgba) = apply_pic_xfrm(rgba, width_px, height_px, pic)?;
    Ok((cx, cy, width_px, height_px, rgba))
}

pub(super) fn parse_bool_attr(raw: Option<&str>, default: bool) -> Result<bool, Error> {
    match raw {
        None => Ok(default),
        Some("1") | Some("true") | Some("on") => Ok(true),
        Some("0") | Some("false") | Some("off") => Ok(false),
        Some(_) => Err(unsupported()),
    }
}

pub(super) fn parse_dist_attr(frame: &Element, name: &str, default_emu: i64) -> Result<i64, Error> {
    let emu: i64 = match frame.attr_local(name) {
        None => default_emu,
        Some(raw) => raw.parse().map_err(|_| unsupported())?,
    };
    if emu < 0 {
        return Err(unsupported());
    }
    emu_twip(emu)
}

pub(super) fn parse_anchor(
    pkg: &Package,
    doc_part: &str,
    drawing: &Element,
    anchor: &Element,
    dpi: RenderDpi,
) -> Result<PendingFloat, Error> {
    if parse_bool_attr(anchor.attr_local("simplePos"), false)? {
        return Err(unsupported());
    }
    // 图表和 SmartArt 的锚点有 graphicData、没有 pic，仍走 decode_pic_frame。
    // 文字水印同样有 graphicData、没有 pic，但是 wps 文本框。
    // 把它送进 decode_pic_frame 会在找不到 pic 时整页未实现。
    let text_watermark = super::super::watermark::is_watermark_drawing(drawing)
        && find_local_desc(anchor, "pic").is_none()
        && find_local_desc(anchor, "txbxContent").is_some();
    let (mut cx_emu, mut cy_emu, width_px, height_px, rgba, watermark) = if !text_watermark
        && (find_local_desc(anchor, "pic").is_some()
            || find_local_desc(anchor, "graphicData").is_some())
    {
        let frame = decode_pic_frame(pkg, doc_part, drawing, anchor, dpi, true)?;
        (
            frame.0,
            frame.1,
            frame.2,
            frame.3,
            frame.4,
            super::super::watermark::is_watermark_drawing(drawing),
        )
    } else {
        let frame = render_text_watermark(drawing, anchor, dpi)?;
        (frame.0, frame.1, frame.2, frame.3, frame.4, true)
    };
    // pic flip/rot already applied in decode_pic_frame.
    let _ = (&mut cx_emu, &mut cy_emu);
    let mut wrap = None;
    let mut side = WrapSide::Both;
    let mut polygon = None;
    for child in anchor.element_children() {
        match child.local_name() {
            "simplePos" | "positionH" | "positionV" | "extent" | "effectExtent" | "docPr"
            | "cNvGraphicFramePr" | "graphic" => {}
            "sizeRelH" | "sizeRelV" => return Err(unsupported()),
            "wrapPolygon" => return Err(unsupported()),
            name => {
                if let Some(kind) = wrap_kind_from_local(name) {
                    if wrap.is_some() {
                        return Err(unsupported());
                    }
                    if matches!(name, "wrapTight" | "wrapThrough") {
                        polygon = parse_wrap_polygon(child)?;
                    } else if child.child_by_local("wrapPolygon").is_some() {
                        return Err(unsupported());
                    }
                    wrap = Some(kind);
                    if matches!(kind, FloatWrap::Square) {
                        side = parse_wrap_side(child)?;
                    }
                } else {
                    return Err(unsupported());
                }
            }
        }
    }
    let wrap = wrap.ok_or_else(unsupported)?;
    let behind = parse_bool_attr(anchor.attr_local("behindDoc"), false)?;
    Ok(PendingFloat {
        cx_emu,
        cy_emu,
        width_px,
        height_px,
        rgba,
        wrap,
        side,
        watermark,
        dist_t: parse_dist_attr(anchor, "distT", 0)?,
        dist_b: parse_dist_attr(anchor, "distB", 0)?,
        dist_l: parse_dist_attr(anchor, "distL", 0)?,
        dist_r: parse_dist_attr(anchor, "distR", 0)?,
        behind,
        layout_in_cell: parse_bool_attr(anchor.attr_local("layoutInCell"), true)?,
        pos_h: parse_pos_h(anchor)?,
        pos_v: parse_pos_v(anchor)?,
        precede: FloatPrecede::Simple {
            full_twip: 0,
            origin_twip: 0,
            line_sz: DEFAULT_SZ,
        },
        precede_wrap: None,
        breaks_before: 0,
        polygon,
    })
}

pub(super) fn parse_wrap_polygon_pt(el: &Element) -> Result<(i64, i64), Error> {
    let x: i64 = el
        .attr_local("x")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let y: i64 = el
        .attr_local("y")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    Ok((x, y))
}

/// Official Word (MS-OI29500 2.1.1349): wrapPolygon x/y are in a fixed
/// 21600×21600 space scaled to the picture box — not EMUs. Values may exceed
/// 21600 and then extend outside the picture (do not rescale raw-EMU-looking
/// vertices into 0..=21600). Extent-sized vertices (e.g. tight-rectemu
/// 0..cx×0..cy) therefore map to a wrap region many picture-widths/heights
/// across; ExportAsFixedFormat is multi-page with the blip on a later page.
pub(super) fn parse_wrap_polygon(wrap_el: &Element) -> Result<Option<Vec<(i64, i64)>>, Error> {
    let Some(poly) = wrap_el.child_by_local("wrapPolygon") else {
        return Ok(None);
    };
    let mut pts = Vec::new();
    let mut seen_start = false;
    for child in poly.element_children() {
        match child.local_name() {
            "start" => {
                if seen_start || !pts.is_empty() {
                    return Err(unsupported());
                }
                seen_start = true;
                pts.push(parse_wrap_polygon_pt(child)?);
            }
            "lineTo" => {
                if !seen_start {
                    return Err(unsupported());
                }
                pts.push(parse_wrap_polygon_pt(child)?);
            }
            _ => return Err(unsupported()),
        }
    }
    if pts.len() < 3 {
        return Err(unsupported());
    }
    // Negative coordinates were not official-exported; keep NI.
    for &(x, y) in &pts {
        if x < 0 || y < 0 {
            return Err(unsupported());
        }
    }
    if pts.last() == pts.first() {
        pts.pop();
        if pts.len() < 3 {
            return Err(unsupported());
        }
    }
    Ok(Some(pts))
}

pub(super) fn wrap_kind_from_local(name: &str) -> Option<FloatWrap> {
    match name {
        "wrapSquare" => Some(FloatWrap::Square),
        "wrapTopAndBottom" => Some(FloatWrap::TopAndBottom),
        "wrapTight" | "wrapThrough" => Some(FloatWrap::Square),
        "wrapNone" => Some(FloatWrap::None),
        _ => None,
    }
}

pub(super) fn parse_wrap_side(el: &Element) -> Result<WrapSide, Error> {
    match el.attr_local("wrapText") {
        None | Some("bothSides") => Ok(WrapSide::Both),
        Some("left") => Ok(WrapSide::Left),
        Some("right") => Ok(WrapSide::Right),
        Some("largest") => Ok(WrapSide::Largest),
        Some(_) => Err(unsupported()),
    }
}

pub(super) fn uses_line_from(pos: &FloatPosV) -> bool {
    matches!(
        pos,
        FloatPosV::Offset {
            from: VFrom::Line,
            ..
        } | FloatPosV::Align {
            from: VFrom::Line,
            ..
        }
    )
}

pub(super) fn uses_character_from(pos: &FloatPosH) -> bool {
    matches!(
        pos,
        FloatPosH::Offset {
            from: HFrom::Character,
            ..
        } | FloatPosH::Align {
            from: HFrom::Character,
            ..
        }
    )
}

pub(super) fn precede_needs_body_wrap(precede: FloatPrecede, body_w: i64) -> bool {
    matches!(precede, FloatPrecede::Simple { full_twip, .. } if full_twip > body_w)
}

/// Official typo of a wrapped character origin: default unindented left Latin,
/// plus left-only indent (first/rest boxes equal; width = body − left inset).
/// firstLine/hanging, right indent, non-left jc, and wordWrap=off stay NI.
pub(super) fn reject_unmeasured_wrapped_character(
    floats: &[PendingFloat],
    line: &PendingText,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    margin_left: i64,
    body_w: i64,
) -> Result<(), Error> {
    let needs_wrap = floats
        .iter()
        .any(|img| uses_character_from(&img.pos_h) && precede_needs_body_wrap(img.precede, body_w));
    if !needs_wrap {
        return Ok(());
    }
    let inset = first_left.saturating_sub(margin_left);
    if first_left != rest_left
        || first_w != rest_w
        || first_w != body_w.saturating_sub(inset)
        || line.indent_first_delta != 0
        || line.word_wrap_off
        || matches!(
            line.jc,
            Some(AlignPara::Center)
                | Some(AlignPara::Right)
                | Some(AlignPara::Both)
                | Some(AlignPara::Distribute)
        )
    {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn attach_precede(
    mut img: PendingFloat,
    parts: &[InlinePart],
    dpi: RenderDpi,
) -> Result<PendingFloat, Error> {
    let (precede, precede_wrap) = precede_of_parts(parts, dpi)?;
    img.precede = precede;
    img.precede_wrap = precede_wrap;
    img.breaks_before = 0;
    for part in parts {
        if let InlinePart::Text { text, .. } = part {
            img.breaks_before = img.breaks_before.saturating_add(
                text.chars()
                    .filter(|ch| *ch == '\u{0c}' || *ch == '\u{0e}')
                    .count() as u32,
            );
        }
    }
    Ok(img)
}

pub(super) fn precede_of_parts(
    parts: &[InlinePart],
    dpi: RenderDpi,
) -> Result<(FloatPrecede, Option<FloatPrecedeWrap>), Error> {
    let mut texts: Vec<(String, u32, &RunFonts, bool, bool)> = Vec::new();
    let mut had_tab = false;
    for part in parts {
        match part {
            InlinePart::Text {
                text,
                sz,
                fonts,
                bold,
                italic,
                ..
            } => {
                if text.contains('\t') {
                    had_tab = true;
                }
                let visible = typo_last_line_for_precede(text);
                if !visible.is_empty() {
                    texts.push((visible, *sz, fonts, *bold, *italic));
                }
            }
            InlinePart::CommentStart { .. }
            | InlinePart::CommentEnd { .. }
            | InlinePart::CommentRef { .. } => {}
            InlinePart::Image { .. }
            | InlinePart::Math { .. }
            | InlinePart::Ruby { .. }
            | InlinePart::NoteRef { .. }
            | InlinePart::Field { .. }
            | InlinePart::Control { .. }
            | InlinePart::SepRule { .. } => return Ok((FloatPrecede::Complex, None)),
        }
    }
    if texts.is_empty() {
        return Ok((
            FloatPrecede::Simple {
                full_twip: 0,
                origin_twip: 0,
                line_sz: DEFAULT_SZ,
            },
            None,
        ));
    }
    let mut full_twip = 0i64;
    for (text, sz, fonts, bold, italic) in &texts {
        full_twip =
            full_twip.saturating_add(typo_width_twip(text, *sz, fonts, dpi, *bold, *italic)?);
    }
    let (last_text, last_sz, last_fonts, last_bold, last_italic) = &texts[texts.len() - 1];
    let mut last_chars = last_text.chars();
    let last = last_chars.next_back();
    let prefix: String = last_chars.collect();
    let origin_twip = if last.is_none() {
        0
    } else if prefix.is_empty() {
        let mut before = 0i64;
        for (text, sz, fonts, bold, italic) in &texts[..texts.len() - 1] {
            before = before.saturating_add(typo_width_twip(text, *sz, fonts, dpi, *bold, *italic)?);
        }
        before
    } else {
        let mut before = 0i64;
        for (text, sz, fonts, bold, italic) in &texts[..texts.len() - 1] {
            before = before.saturating_add(typo_width_twip(text, *sz, fonts, dpi, *bold, *italic)?);
        }
        before.saturating_add(typo_width_twip(
            &prefix,
            *last_sz,
            last_fonts,
            dpi,
            *last_bold,
            *last_italic,
        )?)
    };
    let wrap = if had_tab {
        None
    } else {
        precede_wrap_of(&texts)
    };
    Ok((
        FloatPrecede::Simple {
            full_twip,
            origin_twip,
            line_sz: *last_sz,
        },
        wrap,
    ))
}

pub(super) fn precede_wrap_of(
    texts: &[(String, u32, &RunFonts, bool, bool)],
) -> Option<FloatPrecedeWrap> {
    let (_first_text, first_sz, first_fonts, first_bold, first_italic) = texts.first()?;
    if first_fonts.cs_on {
        return None;
    }
    for (text, sz, fonts, bold, italic) in texts {
        if *sz != *first_sz
            || fonts.ascii != first_fonts.ascii
            || fonts.east_asia != first_fonts.east_asia
            || fonts.cs != first_fonts.cs
            || fonts.cs_on
            || *bold != *first_bold
            || *italic != *first_italic
        {
            return None;
        }
        let _ = text;
    }
    let mut joined = String::new();
    for (text, _, _, _, _) in texts {
        joined.push_str(text);
    }
    if joined.is_empty() {
        return None;
    }
    Some(FloatPrecedeWrap {
        text: joined,
        sz: *first_sz,
        fonts: (*first_fonts).clone(),
        bold: *first_bold,
        italic: *first_italic,
    })
}

pub(super) fn parse_pos_h(anchor: &Element) -> Result<FloatPosH, Error> {
    let el = anchor.child_by_local("positionH").ok_or_else(unsupported)?;
    let from = match el.attr_local("relativeFrom") {
        Some("page") => HFrom::Page,
        Some("margin") | Some("column") => HFrom::Margin,
        Some("character") => HFrom::Character,
        _ => return Err(unsupported()),
    };
    parse_h_mode(el, from)
}

pub(super) fn parse_pos_v(anchor: &Element) -> Result<FloatPosV, Error> {
    let el = anchor.child_by_local("positionV").ok_or_else(unsupported)?;
    let from = match el.attr_local("relativeFrom") {
        Some("page") => VFrom::Page,
        Some("margin") => VFrom::Margin,
        Some("paragraph") => VFrom::Paragraph,
        Some("line") => VFrom::Line,
        _ => return Err(unsupported()),
    };
    parse_v_mode(el, from)
}

pub(super) fn parse_h_mode(el: &Element, from: HFrom) -> Result<FloatPosH, Error> {
    let mut offset = None;
    let mut align = None;
    for child in el.element_children() {
        match child.local_name() {
            "posOffset" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                let raw = element_text(child);
                offset = Some(raw.parse::<i64>().map_err(|_| unsupported())?);
            }
            "align" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                align = Some(match element_text(child).as_str() {
                    "left" => AlignH::Left,
                    "center" => AlignH::Center,
                    "right" => AlignH::Right,
                    _ => return Err(unsupported()),
                });
            }
            _ => return Err(unsupported()),
        }
    }
    match (offset, align) {
        (Some(emu), None) => Ok(FloatPosH::Offset { from, emu }),
        (None, Some(align)) => Ok(FloatPosH::Align { from, align }),
        _ => Err(unsupported()),
    }
}

pub(super) fn parse_v_mode(el: &Element, from: VFrom) -> Result<FloatPosV, Error> {
    let mut offset = None;
    let mut align = None;
    for child in el.element_children() {
        match child.local_name() {
            "posOffset" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                let raw = element_text(child);
                offset = Some(raw.parse::<i64>().map_err(|_| unsupported())?);
            }
            "align" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                align = Some(match element_text(child).as_str() {
                    "top" => AlignV::Top,
                    "center" => AlignV::Center,
                    "bottom" => AlignV::Bottom,
                    _ => return Err(unsupported()),
                });
            }
            _ => return Err(unsupported()),
        }
    }
    match (offset, align) {
        (Some(emu), None) => Ok(FloatPosV::Offset { from, emu }),
        (None, Some(align)) => Ok(FloatPosV::Align { from, align }),
        _ => Err(unsupported()),
    }
}

pub(super) fn resolve_pos_h(
    pos: &FloatPosH,
    width_twip: i64,
    page_w: i64,
    margin_left: i64,
    body_w: i64,
    content_left: i64,
    content_w: i64,
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let (origin, span) = match pos {
        FloatPosH::Offset { from, .. } | FloatPosH::Align { from, .. } => match from {
            HFrom::Page => (0, page_w),
            HFrom::Margin => (margin_left, body_w),
            // Official Export: character is a point. Origin is the typo x of the
            // last character before the anchor, or the line start when there is
            // no preceding text. When precede typo wraps in the content width
            // (body minus measured left indent), the origin is the last-character
            // typo origin of that first-pass wrap (without this float). Text wrap
            // around the placed float does not move the origin; do not iterate it.
            // Official left=720 shifts content_left and keeps the same relative
            // origin_off inside that content box.
            HFrom::Character => {
                let origin_off = character_origin_twip(precede, precede_wrap, content_w, dpi)?;
                (content_left.saturating_add(origin_off), 0)
            }
        },
    };
    match pos {
        FloatPosH::Offset { emu, .. } => Ok(origin.saturating_add(emu_twip(*emu)?)),
        FloatPosH::Align { align, .. } => Ok(match align {
            AlignH::Left => origin,
            AlignH::Center => origin.saturating_add((span.saturating_sub(width_twip)) / 2),
            AlignH::Right => origin.saturating_add(span.saturating_sub(width_twip)),
        }),
    }
}

/// Official ExportAsFixedFormat: `positionV=line` uses the typo line box that
/// contains the character origin. When precede wraps in the same content width
/// as the character H origin, that is the last wrap row (the character sits after
/// the precede text). First-line (no wrap) stays at `para_top`. Mixed-style
/// precede without `precede_wrap` stays NI — do not invent a later-line origin.
pub(super) fn line_from_box(
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    content_w: i64,
    para_top: i64,
    dpi: RenderDpi,
) -> Result<(i64, i64), Error> {
    match precede {
        FloatPrecede::Complex => Err(unsupported()),
        FloatPrecede::Simple {
            full_twip, line_sz, ..
        } => {
            let span = line_advance_twip(line_sz)?;
            if full_twip <= content_w {
                return Ok((para_top, span));
            }
            let wrap = precede_wrap.ok_or_else(unsupported)?;
            let rows = wrap_text_lines(
                &wrap.text,
                wrap.sz,
                content_w,
                dpi,
                &wrap.fonts,
                wrap.bold,
                wrap.italic,
                false,
            )?;
            if rows.is_empty() {
                return Err(unsupported());
            }
            let line_index =
                u64::try_from(rows.len().saturating_sub(1)).map_err(|_| unsupported())?;
            let origin = para_top.saturating_add(line_offset_twip(line_index, line_sz)?);
            Ok((origin, span))
        }
    }
}

pub(super) fn character_origin_twip(
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    body_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    match precede {
        FloatPrecede::Complex => Err(unsupported()),
        FloatPrecede::Simple {
            full_twip,
            origin_twip,
            ..
        } => {
            if full_twip <= body_w {
                return Ok(origin_twip);
            }
            let wrap = precede_wrap.ok_or_else(unsupported)?;
            let rows = wrap_text_lines(
                &wrap.text,
                wrap.sz,
                body_w,
                dpi,
                &wrap.fonts,
                wrap.bold,
                wrap.italic,
                false,
            )?;
            let last = rows.last().ok_or_else(unsupported)?;
            let mut chars = last.chars();
            let Some(_) = chars.next_back() else {
                return Err(unsupported());
            };
            let prefix: String = chars.collect();
            typo_width_twip(&prefix, wrap.sz, &wrap.fonts, dpi, wrap.bold, wrap.italic)
        }
    }
}

pub(super) fn resolve_pos_v(
    pos: &FloatPosV,
    height_twip: i64,
    page_h: i64,
    margin_top: i64,
    body_h: i64,
    para_top: i64,
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    content_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    match pos {
        FloatPosV::Offset { from, emu } => {
            let origin = match from {
                VFrom::Page => 0,
                VFrom::Margin => margin_top,
                VFrom::Paragraph => para_top,
                VFrom::Line => line_from_box(precede, precede_wrap, content_w, para_top, dpi)?.0,
            };
            Ok(origin.saturating_add(emu_twip(*emu)?))
        }
        FloatPosV::Align { from, align } => {
            let (origin, span) = match from {
                VFrom::Page => (0, page_h),
                VFrom::Margin => (margin_top, body_h),
                // Official ExportAsFixedFormat paints paragraph center/bottom
                // at the same origin as top. Do not invent a paragraph-height shift.
                VFrom::Paragraph => (para_top, 0),
                // Official typo line box of the wrap row that holds the character
                // origin (same content-width first-pass wrap as character H).
                VFrom::Line => line_from_box(precede, precede_wrap, content_w, para_top, dpi)?,
            };
            Ok(match from {
                VFrom::Paragraph => origin,
                _ => match align {
                    AlignV::Top => origin,
                    AlignV::Center => origin.saturating_add((span.saturating_sub(height_twip)) / 2),
                    AlignV::Bottom => origin.saturating_add(span.saturating_sub(height_twip)),
                },
            })
        }
    }
}

pub(super) fn place_floats(
    floats: &[PendingFloat],
    para_top: i64,
    page: &mut Page,
    page_index: usize,
    wrap_boxes: &mut Vec<WrapBox>,
    page_w: i64,
    page_h: i64,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    content_left: i64,
    content_w: i64,
    dpi: RenderDpi,
    want_breaks: u32,
) -> Result<(), Error> {
    for img in floats {
        if img.breaks_before != want_breaks {
            continue;
        }
        let w_twip = emu_twip(img.cx_emu)?;
        let h_twip = emu_twip(img.cy_emu)?;
        if w_twip <= 0 || h_twip <= 0 {
            return Err(unsupported());
        }
        let left = resolve_pos_h(
            &img.pos_h,
            w_twip,
            page_w,
            margin_left,
            body_w,
            content_left,
            content_w,
            img.precede,
            img.precede_wrap.as_ref(),
            dpi,
        )?;
        let mut top = resolve_pos_v(
            &img.pos_v,
            h_twip,
            page_h,
            margin_top,
            body_h,
            para_top,
            img.precede,
            img.precede_wrap.as_ref(),
            content_w,
            dpi,
        )?;
        // Official square (and other wrapping) first-line line-center/bottom stay
        // at the paragraph origin; wrapNone may go above it. Do not invent a
        // later-line clamp.
        if uses_line_from(&img.pos_v) && !matches!(img.wrap, FloatWrap::None) && top < para_top {
            top = para_top;
        }
        if left < 0 || top < 0 {
            return Err(unsupported());
        }
        let ext_w_px = i64::from(emu_px(img.cx_emu, dpi)?);
        let ext_h_px = i64::from(emu_px(img.cy_emu, dpi)?);
        let mut left = left;
        let mut top = top;
        let dw = i64::from(img.width_px) - ext_w_px;
        let dh = i64::from(img.height_px) - ext_h_px;
        if dw != 0 || dh != 0 {
            left = left.saturating_sub(px_to_twip(dw / 2, dpi));
            top = top.saturating_sub(px_to_twip(dh / 2, dpi));
        }
        let right = left.saturating_add(px_to_twip(i64::from(img.width_px), dpi));
        let bottom = top.saturating_add(px_to_twip(i64::from(img.height_px), dpi));
        if (left < 0 || top < 0 || right > page_w || bottom > page_h) && !img.watermark {
            return Err(unsupported());
        }
        page.images.push(ImageBlit {
            left_twip: left,
            top_twip: top,
            width_px: img.width_px,
            height_px: img.height_px,
            rgba: img.rgba.clone(),
            front: !img.behind,
            watermark: img.watermark,
        });
        if img.wrap != FloatWrap::None {
            wrap_boxes.push(WrapBox {
                page: page_index,
                left,
                top,
                right,
                bottom,
                dist_t: img.dist_t,
                dist_b: img.dist_b,
                dist_l: img.dist_l,
                dist_r: img.dist_r,
                mode: img.wrap,
                side: img.side,
                polygon: img.polygon.clone(),
            });
        }
    }
    Ok(())
}

pub(super) fn current_page(pages: &[Page]) -> usize {
    pages.len().saturating_sub(1)
}

pub(super) fn top_and_bottom_bump(
    boxes: &[WrapBox],
    page: usize,
    line_y: i64,
    line_h: i64,
) -> Option<i64> {
    let mut bump = None;
    for b in boxes
        .iter()
        .filter(|b| b.page == page && b.mode == FloatWrap::TopAndBottom)
    {
        let (top, bot) = wrap_vertical_extent(b);
        if line_y < bot && line_y.saturating_add(line_h) > top {
            bump = Some(bump.map_or(bot, |n: i64| n.max(bot)));
        }
    }
    bump
}

pub(super) fn square_bottom_bump(
    boxes: &[WrapBox],
    page: usize,
    line_y: i64,
    line_h: i64,
) -> Option<i64> {
    let mut bump = None;
    for b in boxes
        .iter()
        .filter(|b| b.page == page && b.mode == FloatWrap::Square)
    {
        let (top, bot) = wrap_vertical_extent(b);
        if line_y < bot && line_y.saturating_add(line_h) > top {
            bump = Some(bump.map_or(bot, |n: i64| n.max(bot)));
        }
    }
    bump
}

pub(super) fn poly_x_range(pts: &[(i64, i64)], y0: f64, y1: f64) -> Option<(f64, f64)> {
    if y1 < y0 || pts.len() < 3 {
        return None;
    }
    let mut xs: Vec<f64> = Vec::new();
    let n = pts.len();
    for i in 0..n {
        let (x1, y1p) = (pts[i].0 as f64, pts[i].1 as f64);
        let (x2, y2p) = (pts[(i + 1) % n].0 as f64, pts[(i + 1) % n].1 as f64);
        let ymin = y1p.min(y2p);
        let ymax = y1p.max(y2p);
        if ymax < y0 || ymin > y1 {
            continue;
        }
        if y1p == y2p {
            xs.push(x1);
            xs.push(x2);
            continue;
        }
        if y1p >= y0 && y1p <= y1 {
            xs.push(x1);
        }
        if y2p >= y0 && y2p <= y1 {
            xs.push(x2);
        }
        let x_at = |y: f64| x1 + (x2 - x1) * (y - y1p) / (y2p - y1p);
        if y0 > ymin && y0 < ymax {
            xs.push(x_at(y0));
        }
        if y1 > ymin && y1 < ymax {
            xs.push(x_at(y1));
        }
    }
    if xs.is_empty() {
        return None;
    }
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !min_x.is_finite() || !max_x.is_finite() {
        return None;
    }
    Some((min_x, max_x))
}

/// Official packing: the typo-line exclusion is the union of the picture box
/// and the polygon silhouette expanded by distL/R. The polygon cannot shrink
/// the exclusion inside the picture box.
pub(super) fn polygon_blocked(b: &WrapBox, line_y: i64, line_h: i64) -> (i64, i64) {
    let img_l = b.left;
    let img_r = b.right;
    let img_t = b.top;
    let img_b = b.bottom;
    let Some(pts) = b.polygon.as_deref() else {
        return (
            img_l.saturating_sub(b.dist_l),
            img_r.saturating_add(b.dist_r),
        );
    };
    let h = (img_b - img_t) as f64;
    let w = (img_r - img_l) as f64;
    if h <= 0.0 || w <= 0.0 {
        return (img_l, img_r);
    }
    let y0 = ((line_y - img_t) as f64 / h) * (WRAP_POLYGON_SPACE as f64);
    let y1 = ((line_y.saturating_add(line_h) - img_t) as f64 / h) * (WRAP_POLYGON_SPACE as f64);
    // Exterior vertices (>21600) stay in range for poly_x_range — do not clip to
    // the picture-local 0..=21600 window (MS-OI29500 outside-picture extent).
    let Some((px0, px1)) = poly_x_range(pts, y0.min(y1), y0.max(y1)) else {
        return (img_l, img_r);
    };
    let to_twip = |px: f64| img_l + ((px / (WRAP_POLYGON_SPACE as f64)) * w).round() as i64;
    let l = to_twip(px0).saturating_sub(b.dist_l).min(img_l);
    let r = to_twip(px1).saturating_add(b.dist_r).max(img_r);
    (l, r)
}

/// Vertical wrap extent in twip: picture box union polygon silhouette mapped
/// through the fixed 21600 space (MS-OI29500). Vertices beyond 21600 extend
/// outside the picture and can push the exclusion past the page.

/// True when a 21600-space polygon maps to an exclusion at least as wide as
/// content_w and at least as tall as body_remain from the picture origin —
/// i.e. it leaves no typo band on the float's page (tight-rectemu EMU vertices).
pub(super) fn polygon_page_blocks(
    pts: &[(i64, i64)],
    img_w_twip: i64,
    img_h_twip: i64,
    content_w: i64,
    body_remain: i64,
) -> bool {
    if pts.is_empty() || img_w_twip <= 0 || img_h_twip <= 0 {
        return false;
    }
    let max_x = pts.iter().map(|p| p.0).max().unwrap_or(0) as f64;
    let max_y = pts.iter().map(|p| p.1).max().unwrap_or(0) as f64;
    let excl_w = (max_x / (WRAP_POLYGON_SPACE as f64)) * (img_w_twip as f64);
    let excl_h = (max_y / (WRAP_POLYGON_SPACE as f64)) * (img_h_twip as f64);
    excl_w >= content_w as f64 && excl_h >= body_remain as f64
}

pub(super) fn wrap_vertical_extent(b: &WrapBox) -> (i64, i64) {
    let mut top = b.top.saturating_sub(b.dist_t);
    let mut bot = b.bottom.saturating_add(b.dist_b);
    let Some(pts) = b.polygon.as_deref() else {
        return (top, bot);
    };
    let h = (b.bottom - b.top) as f64;
    if h <= 0.0 || pts.is_empty() {
        return (top, bot);
    }
    let min_py = pts.iter().map(|p| p.1).min().unwrap_or(0) as f64;
    let max_py = pts.iter().map(|p| p.1).max().unwrap_or(WRAP_POLYGON_SPACE) as f64;
    let ext_top = b.top + ((min_py / (WRAP_POLYGON_SPACE as f64)) * h).round() as i64;
    let ext_bot = b.top + ((max_py / (WRAP_POLYGON_SPACE as f64)) * h).round() as i64;
    top = top.min(ext_top.saturating_sub(b.dist_t));
    bot = bot.max(ext_bot.saturating_add(b.dist_b));
    (top, bot)
}

pub(super) fn square_gaps(
    boxes: &[WrapBox],
    page: usize,
    line_y: i64,
    line_h: i64,
    content_left: i64,
    content_right: i64,
) -> Vec<(i64, i64)> {
    let mut blocked: Vec<(i64, i64)> = Vec::new();
    let mut sides: Vec<(WrapSide, i64, i64)> = Vec::new();
    for b in boxes
        .iter()
        .filter(|b| b.page == page && b.mode == FloatWrap::Square)
    {
        let (top, bot) = wrap_vertical_extent(b);
        if line_y >= bot || line_y.saturating_add(line_h) <= top {
            continue;
        }
        let (l, r) = if b.polygon.is_some() && line_y < bot && line_y.saturating_add(line_h) > top {
            polygon_blocked(b, line_y, line_h)
        } else {
            (
                b.left.saturating_sub(b.dist_l),
                b.right.saturating_add(b.dist_r),
            )
        };
        blocked.push((l, r));
        sides.push((b.side, l, r));
    }
    if blocked.is_empty() {
        let w = content_right.saturating_sub(content_left);
        return if w > 0 {
            vec![(content_left, w)]
        } else {
            Vec::new()
        };
    }
    blocked.sort_by_key(|p| p.0);
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (l, r) in blocked {
        if let Some(last) = merged.last_mut() {
            if l <= last.1 {
                last.1 = last.1.max(r);
                continue;
            }
        }
        merged.push((l, r));
    }
    let mut gaps: Vec<(i64, i64)> = Vec::new();
    let mut cursor = content_left;
    for (l, r) in merged {
        if l > cursor {
            let w = l - cursor;
            if w > 0 {
                gaps.push((cursor, w));
            }
        }
        cursor = cursor.max(r);
    }
    if content_right > cursor {
        gaps.push((cursor, content_right - cursor));
    }
    for (side, l, r) in &sides {
        match side {
            WrapSide::Both => {}
            WrapSide::Left => gaps.retain(|(x, w)| x.saturating_add(*w) <= *l),
            WrapSide::Right => gaps.retain(|(x, _)| *x >= *r),
            WrapSide::Largest => {}
        }
    }
    if sides.iter().any(|(s, _, _)| *s == WrapSide::Largest) && gaps.len() > 1 {
        if let Some(best) = gaps.iter().copied().max_by_key(|(_, w)| *w) {
            gaps = vec![best];
        }
    }
    gaps
}

pub(super) fn typo_last_line_for_precede(text: &str) -> String {
    let last = text
        .rsplit(['\n', '\u{0c}', '\u{0e}'])
        .next()
        .unwrap_or(text);
    last.replace('\t', "")
}

pub(super) enum FloatSegBreak {
    Hard,
    Page,
}

pub(super) fn float_text_sections(
    text: &str,
) -> Result<Vec<(String, Option<FloatSegBreak>)>, Error> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        let br = match ch {
            '\n' => Some(FloatSegBreak::Hard),
            '\u{0c}' | '\u{0e}' => Some(FloatSegBreak::Page),
            _ => None,
        };
        if let Some(kind) = br {
            if cur.is_empty() {
                return Err(unsupported());
            }
            out.push((std::mem::take(&mut cur), Some(kind)));
        } else {
            cur.push(ch);
        }
    }
    if cur.is_empty() {
        return Err(unsupported());
    }
    out.push((cur, None));
    Ok(out)
}

pub(super) fn typo_special(line: &PendingText) -> bool {
    line.char_spacing_twip != 0
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.vert_align != VertAlign::Baseline
        || line.w_scale_pct != 100
}

pub(super) fn pending_typo_width(
    line: &PendingText,
    text: &str,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    if line.w_scale_pct != 100 {
        typo_width_twip_scaled(
            text,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.w_scale_pct,
        )
    } else if line.char_spacing_twip != 0 {
        typo_width_spaced(
            text,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.char_spacing_twip,
        )
    } else if line.pair_kern {
        typo_width_kerned_twip(text, line.sz, &line.fonts, dpi, line.bold, line.italic)
    } else {
        typo_width_twip(text, line.sz, &line.fonts, dpi, line.bold, line.italic)
    }
}

pub(super) fn push_pending_float_text(
    page: &mut Page,
    line: &PendingText,
    text: &str,
    gx: i64,
    gw: i64,
    y: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute)) {
        return Err(unsupported());
    }
    let measured = text.trim_end_matches(' ');
    if line.bidi {
        // Official bidi plus float wrap was not measured.
        return Err(unsupported());
    }
    let left_twip = align_text_left(
        gx,
        gw,
        if measured.is_empty() { text } else { measured },
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        line.jc,
    )?;
    let (paint_sz, top_twip) = if line.vert_align == VertAlign::Baseline {
        (line.sz, y)
    } else {
        let paint_sz = super_sz(line.sz);
        (
            paint_sz,
            vert_align_top_twip(
                y,
                line.sz,
                paint_sz,
                line.vert_align,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
            )?,
        )
    };
    page.texts.push(TextLine {
        text: text.to_string(),
        sz: paint_sz,
        left_twip,
        paint_origin_x: -1.0,
        top_twip,
        body_w_twip: gw,
        fonts: line.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        super_script: false,
        vert_align: line.vert_align,
        body_sz: line.sz,
        char_spacing_twip: line.char_spacing_twip,
        pair_kern: line.pair_kern,
        w_scale_pct: line.w_scale_pct,
        underline: UnderlineKind::None,
        underline_color: None,
        strike: StrikeKind::None,

        outline: false,
        outline_width_pt: 0.14,
        outline_color: [0, 0, 0],
        outline_fill_under: false,
        outline_algn_inset: false,
        outline_cmpd_dbl: false,

        emboss: false,

        imprint: false,
        shadow: false,
        justify: JustifyPaint::None,
        justify_gap_twip: 0,
        justify_rem: 0,
        auto_space: line.auto_space,
    });
    Ok(())
}
