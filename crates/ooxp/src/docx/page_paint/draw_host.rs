//! Word 页图上的文本框、形状、连接线、组合、3D 海报和墨迹。
//! 能认出的对象尽量画进 extent 对应的 RGBA；解不开时铺浅灰框，不整页失败。

use super::*;

/// 尝试把非图片 drawing 画成 RGBA。不是这类对象时返回 `Ok(None)`。
pub(super) fn try_decode_host_drawing(
    pkg: &Package,
    doc_part: &str,
    frame: &Element,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Option<Vec<u8>>, Error> {
    if width_px == 0 || height_px == 0 {
        return Ok(None);
    }
    if let Some(rgba) = try_model3d_poster(pkg, doc_part, frame, width_px, height_px)? {
        return Ok(Some(rgba));
    }
    if find_local_desc(frame, "wpc").is_some() || find_local_desc(frame, "contentPart").is_some() {
        return Ok(Some(paint_ink_canvas(
            pkg, doc_part, frame, width_px, height_px,
        )));
    }
    if let Some(group) = find_local_desc(frame, "wgp") {
        return Ok(Some(paint_group(group, width_px, height_px, dpi)?));
    }
    if let Some(wsp) = find_local_desc(frame, "wsp") {
        return Ok(Some(paint_wsp(wsp, width_px, height_px, dpi)?));
    }
    Ok(None)
}

/// 把带内容的 OLE 或 VML 预览推进混排部件。空对象仍按省略处理。
pub(super) fn push_ole_preview(
    pkg: &Package,
    doc_part: &str,
    object: &Element,
    dpi: RenderDpi,
    parts: &mut Vec<InlinePart>,
) -> Result<(), Error> {
    if object.element_children().next().is_none() && object.text_content().is_empty() {
        return accept_empty_ole_like(object);
    }
    let (cx_emu, cy_emu, width_px, height_px, rgba) =
        decode_ole_preview(pkg, doc_part, object, dpi)?;
    parts.push(InlinePart::Image {
        cx_emu,
        cy_emu,
        width_px,
        height_px,
        rgba,
    });
    Ok(())
}

/// 画出 OLE 预览图。没有预览时铺浅灰框。
pub(super) fn decode_ole_preview(
    pkg: &Package,
    doc_part: &str,
    object: &Element,
    dpi: RenderDpi,
) -> Result<(i64, i64, u32, u32, Vec<u8>), Error> {
    let (cx, cy) = ole_extent_emu(object);
    let width_px = emu_px(cx, dpi).unwrap_or(96);
    let height_px = emu_px(cy, dpi).unwrap_or(96);
    if let Some(rid) = ole_preview_rid(object) {
        if let Ok(media) = super::super::picture::resolve_embed(pkg, doc_part, &rid) {
            if let Ok(bytes) = pkg.get(&media) {
                if let Some((sw, sh, rgba)) = crate::raster::decode_portable_rgba(bytes) {
                    let rgba = if sw == width_px && sh == height_px {
                        rgba
                    } else {
                        scale_rgba(&rgba, sw, sh, width_px, height_px)?
                    };
                    return Ok((cx, cy, width_px, height_px, rgba));
                }
            }
        }
    }
    Ok((
        cx,
        cy,
        width_px,
        height_px,
        solid_rgba(width_px, height_px, [0xd9, 0xd9, 0xd9], 255),
    ))
}

fn try_model3d_poster(
    pkg: &Package,
    doc_part: &str,
    frame: &Element,
    width_px: u32,
    height_px: u32,
) -> Result<Option<Vec<u8>>, Error> {
    if find_local_desc(frame, "model3d").is_none() {
        return Ok(None);
    }
    if let Some(rid) = super::super::picture::blip_embed(frame) {
        if let Ok(media) = super::super::picture::resolve_embed(pkg, doc_part, &rid) {
            if let Ok(bytes) = pkg.get(&media) {
                if let Some((sw, sh, rgba)) = crate::raster::decode_portable_rgba(bytes) {
                    let rgba = if sw == width_px && sh == height_px {
                        rgba
                    } else {
                        scale_rgba(&rgba, sw, sh, width_px, height_px)?
                    };
                    return Ok(Some(rgba));
                }
            }
        }
    }
    Ok(Some(solid_rgba(
        width_px,
        height_px,
        [0xd9, 0xd9, 0xd9],
        255,
    )))
}

fn paint_ink_canvas(
    pkg: &Package,
    doc_part: &str,
    frame: &Element,
    width_px: u32,
    height_px: u32,
) -> Vec<u8> {
    let mut rgba = solid_rgba(width_px, height_px, [0xff, 0xff, 0xff], 0);
    let Some(part) = find_local_desc(frame, "contentPart") else {
        stroke_rect(&mut rgba, width_px, height_px, [0x80, 0x80, 0x80]);
        return rgba;
    };
    let Some(rid) = part.attr_local("id").filter(|s| !s.is_empty()) else {
        stroke_rect(&mut rgba, width_px, height_px, [0x80, 0x80, 0x80]);
        return rgba;
    };
    let Ok(ink_part) = opc::resolve_id(pkg, doc_part, rid) else {
        stroke_rect(&mut rgba, width_px, height_px, [0x80, 0x80, 0x80]);
        return rgba;
    };
    let Ok(bytes) = pkg.get(&ink_part) else {
        stroke_rect(&mut rgba, width_px, height_px, [0x80, 0x80, 0x80]);
        return rgba;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        stroke_rect(&mut rgba, width_px, height_px, [0x80, 0x80, 0x80]);
        return rgba;
    };
    let traces = collect_ink_traces(&doc.root);
    if traces.is_empty() {
        stroke_rect(&mut rgba, width_px, height_px, [0x80, 0x80, 0x80]);
        return rgba;
    }
    let (min_x, max_x, min_y, max_y) = ink_bounds(&traces);
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    for trace in traces {
        for pair in trace.windows(2) {
            let x0 = ((pair[0].0 - min_x) / span_x * f64::from(width_px.saturating_sub(1))) as i32;
            let y0 = ((pair[0].1 - min_y) / span_y * f64::from(height_px.saturating_sub(1))) as i32;
            let x1 = ((pair[1].0 - min_x) / span_x * f64::from(width_px.saturating_sub(1))) as i32;
            let y1 = ((pair[1].1 - min_y) / span_y * f64::from(height_px.saturating_sub(1))) as i32;
            draw_line(&mut rgba, width_px, height_px, x0, y0, x1, y1, [0, 0, 0]);
        }
    }
    rgba
}

fn paint_group(
    group: &Element,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let mut rgba = solid_rgba(width_px, height_px, [0xff, 0xff, 0xff], 0);
    let (ch_off_x, ch_off_y, ch_ext_x, ch_ext_y) = group_child_box(group);
    for child in group.element_children() {
        if child.local_name() != "wsp" {
            continue;
        }
        let (off_x, off_y, ext_x, ext_y) = shape_box(child);
        let x = map_group_coord(off_x, ch_off_x, ch_ext_x, width_px);
        let y = map_group_coord(off_y, ch_off_y, ch_ext_y, height_px);
        let w = map_group_coord(ext_x, 0, ch_ext_x, width_px).max(1);
        let h = map_group_coord(ext_y, 0, ch_ext_y, height_px).max(1);
        let tile = paint_wsp(child, w, h, dpi)?;
        blit_rgba(
            &mut rgba, width_px, height_px, &tile, w, h, x as i32, y as i32,
        );
    }
    Ok(rgba)
}

fn paint_wsp(
    wsp: &Element,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let prst = find_local_desc(wsp, "prstGeom")
        .and_then(|el| el.attr_local("prst"))
        .unwrap_or("rect");
    let fill = shape_fill(wsp);
    let (line_color, line_w) = shape_line(wsp);
    let mut rgba = solid_rgba(width_px, height_px, [0xff, 0xff, 0xff], 0);
    if prst.contains("Connector") || prst.contains("connector") {
        let color = line_color.unwrap_or([0, 0, 0]);
        draw_line(
            &mut rgba,
            width_px,
            height_px,
            0,
            0,
            width_px.saturating_sub(1) as i32,
            height_px.saturating_sub(1) as i32,
            color,
        );
        return Ok(rgba);
    }
    if let Some(color) = fill {
        if prst == "ellipse" {
            fill_ellipse(&mut rgba, width_px, height_px, color);
        } else {
            fill_rect(&mut rgba, width_px, height_px, color);
        }
    }
    if let Some(color) = line_color {
        if prst == "ellipse" {
            stroke_ellipse(&mut rgba, width_px, height_px, color);
        } else {
            stroke_rect(&mut rgba, width_px, height_px, color);
        }
        let _ = line_w;
    }
    if let Some(content) = find_local_desc(wsp, "txbxContent") {
        paint_textbox_text(&mut rgba, width_px, height_px, content, dpi)?;
    }
    Ok(rgba)
}

fn paint_textbox_text(
    rgba: &mut [u8],
    width_px: u32,
    height_px: u32,
    content: &Element,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let mut y = 2.0f64;
    for para in content.element_children() {
        if para.local_name() != "p" {
            continue;
        }
        let mut text = String::new();
        let mut sz = DEFAULT_SZ;
        let mut fonts = RunFonts::default();
        let mut color = [0u8, 0, 0];
        let mut bold = false;
        let mut italic = false;
        for child in para.element_children() {
            if child.local_name() != "r" {
                continue;
            }
            if let Some(rpr) = child.child_by_local("rPr") {
                if let Some(sz_el) = rpr.child_by_local("sz") {
                    if let Ok(n) = parse_sz(sz_el) {
                        sz = n;
                    }
                }
                if let Some(c) = rpr
                    .child_by_local("color")
                    .and_then(|el| el.attr_local("val"))
                {
                    if let Ok(rgb) = parse_rgb_hex(c) {
                        color = rgb;
                    }
                }
                if rpr.child_by_local("b").is_some() {
                    bold = true;
                }
                if rpr.child_by_local("i").is_some() {
                    italic = true;
                }
                if let Some(rfonts) = rpr.child_by_local("rFonts") {
                    let _ = parse_plain_rpr_fonts_only(rfonts, &mut fonts);
                }
            }
            for rchild in child.element_children() {
                if rchild.local_name() == "t" {
                    text.push_str(&element_text(rchild));
                }
            }
        }
        if text.is_empty() {
            y += f64::from(sz) * dpi.get() / 144.0;
            continue;
        }
        let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
        let mut x = 4.0f64;
        ascii.draw(&text, x, y, color, |px, py, color, cov| {
            blend_rgba(rgba, width_px, height_px, px, py, color, cov);
        });
        x += ascii.typo_width(&text);
        let _ = x;
        y += f64::from(sz) * dpi.get() / 96.0;
        if y >= f64::from(height_px) {
            break;
        }
    }
    Ok(())
}

fn ole_preview_rid(object: &Element) -> Option<String> {
    let mut found = None;
    walk_rid(object, &mut found);
    found
}

fn walk_rid(el: &Element, found: &mut Option<String>) {
    if el.local_name() == "imagedata" {
        if let Some(id) = el.attr_local("id").filter(|s| !s.is_empty()) {
            *found = Some(id.to_string());
            return;
        }
    }
    for child in el.element_children() {
        walk_rid(child, found);
        if found.is_some() {
            return;
        }
    }
}

fn ole_extent_emu(object: &Element) -> (i64, i64) {
    let dxa = object
        .attr_local("dxaOrig")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(1440);
    let dya = object
        .attr_local("dyaOrig")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(1440);
    (
        dxa.saturating_mul(635).max(1),
        dya.saturating_mul(635).max(1),
    )
}

fn collect_ink_traces(root: &Element) -> Vec<Vec<(f64, f64)>> {
    let mut out = Vec::new();
    collect_ink_traces_into(root, &mut out);
    out
}

fn collect_ink_traces_into(el: &Element, out: &mut Vec<Vec<(f64, f64)>>) {
    if el.local_name() == "trace" {
        let raw = element_text(el);
        let mut pts = Vec::new();
        for pair in raw.split(',') {
            let mut nums = pair.split_whitespace();
            let Some(x) = nums.next().and_then(|s| s.parse::<f64>().ok()) else {
                continue;
            };
            let Some(y) = nums.next().and_then(|s| s.parse::<f64>().ok()) else {
                continue;
            };
            pts.push((x, y));
        }
        if pts.len() >= 2 {
            out.push(pts);
        }
    }
    for child in el.element_children() {
        collect_ink_traces_into(child, out);
    }
}

fn ink_bounds(traces: &[Vec<(f64, f64)>]) -> (f64, f64, f64, f64) {
    let mut min_x = f64::MAX;
    let mut max_x = f64::MIN;
    let mut min_y = f64::MAX;
    let mut max_y = f64::MIN;
    for trace in traces {
        for (x, y) in trace {
            min_x = min_x.min(*x);
            max_x = max_x.max(*x);
            min_y = min_y.min(*y);
            max_y = max_y.max(*y);
        }
    }
    (min_x, max_x, min_y, max_y)
}

fn group_child_box(group: &Element) -> (i64, i64, i64, i64) {
    let xfrm = find_local_desc(group, "xfrm");
    let ch_off = xfrm.and_then(|el| el.child_by_local("chOff"));
    let ch_ext = xfrm.and_then(|el| el.child_by_local("chExt"));
    let x = ch_off
        .and_then(|el| el.attr_local("x"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let y = ch_off
        .and_then(|el| el.attr_local("y"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let cx = ch_ext
        .and_then(|el| el.attr_local("cx"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let cy = ch_ext
        .and_then(|el| el.attr_local("cy"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    (x, y, cx.max(1), cy.max(1))
}

fn shape_box(wsp: &Element) -> (i64, i64, i64, i64) {
    let xfrm = find_local_desc(wsp, "xfrm");
    let off = xfrm.and_then(|el| el.child_by_local("off"));
    let ext = xfrm.and_then(|el| el.child_by_local("ext"));
    let x = off
        .and_then(|el| el.attr_local("x"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let y = off
        .and_then(|el| el.attr_local("y"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let cx = ext
        .and_then(|el| el.attr_local("cx"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let cy = ext
        .and_then(|el| el.attr_local("cy"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    (x, y, cx.max(1), cy.max(1))
}

fn map_group_coord(v: i64, origin: i64, span: i64, px: u32) -> u32 {
    let num = (v - origin).max(0) as i128 * i128::from(px);
    (num / i128::from(span.max(1))) as u32
}

fn shape_fill(wsp: &Element) -> Option<[u8; 3]> {
    let sppr = wsp.child_by_local("spPr")?;
    if sppr.child_by_local("noFill").is_some() {
        return None;
    }
    if let Some(solid) = sppr.child_by_local("solidFill") {
        return solid_color(solid);
    }
    Some([0xff, 0xff, 0xff])
}

fn shape_line(wsp: &Element) -> (Option<[u8; 3]>, i64) {
    let Some(sppr) = wsp.child_by_local("spPr") else {
        return (Some([0, 0, 0]), 6350);
    };
    let Some(ln) = sppr.child_by_local("ln") else {
        return (Some([0, 0, 0]), 6350);
    };
    if ln.child_by_local("noFill").is_some() {
        return (None, 0);
    }
    let w = ln
        .attr_local("w")
        .and_then(|s| s.parse().ok())
        .unwrap_or(6350);
    let color = ln
        .child_by_local("solidFill")
        .and_then(solid_color)
        .unwrap_or([0, 0, 0]);
    (Some(color), w)
}

fn solid_color(fill: &Element) -> Option<[u8; 3]> {
    let srgb = fill.child_by_local("srgbClr")?;
    parse_rgb_hex(srgb.attr_local("val")?).ok()
}

pub(super) fn solid_rgba(width: u32, height: u32, color: [u8; 3], alpha: u8) -> Vec<u8> {
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    for px in rgba.chunks_exact_mut(4) {
        px[0] = color[0];
        px[1] = color[1];
        px[2] = color[2];
        px[3] = alpha;
    }
    rgba
}

fn fill_rect(rgba: &mut [u8], width: u32, height: u32, color: [u8; 3]) {
    for px in rgba.chunks_exact_mut(4) {
        px[0] = color[0];
        px[1] = color[1];
        px[2] = color[2];
        px[3] = 255;
    }
    let _ = (width, height);
}

fn stroke_rect(rgba: &mut [u8], width: u32, height: u32, color: [u8; 3]) {
    if width == 0 || height == 0 {
        return;
    }
    for x in 0..width {
        put_px(rgba, width, height, x as i32, 0, color);
        put_px(rgba, width, height, x as i32, height as i32 - 1, color);
    }
    for y in 0..height {
        put_px(rgba, width, height, 0, y as i32, color);
        put_px(rgba, width, height, width as i32 - 1, y as i32, color);
    }
}

fn fill_ellipse(rgba: &mut [u8], width: u32, height: u32, color: [u8; 3]) {
    let cx = (width as f64 - 1.0) / 2.0;
    let cy = (height as f64 - 1.0) / 2.0;
    let rx = (width as f64 / 2.0).max(0.5);
    let ry = (height as f64 / 2.0).max(0.5);
    for y in 0..height {
        for x in 0..width {
            let dx = (x as f64 - cx) / rx;
            let dy = (y as f64 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                put_px(rgba, width, height, x as i32, y as i32, color);
            }
        }
    }
}

fn stroke_ellipse(rgba: &mut [u8], width: u32, height: u32, color: [u8; 3]) {
    let cx = (width as f64 - 1.0) / 2.0;
    let cy = (height as f64 - 1.0) / 2.0;
    let rx = (width as f64 / 2.0).max(0.5);
    let ry = (height as f64 / 2.0).max(0.5);
    for y in 0..height {
        for x in 0..width {
            let dx = (x as f64 - cx) / rx;
            let dy = (y as f64 - cy) / ry;
            let d = dx * dx + dy * dy;
            if (0.82..=1.08).contains(&d) {
                put_px(rgba, width, height, x as i32, y as i32, color);
            }
        }
    }
}

fn draw_line(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    mut x0: i32,
    mut y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put_px(rgba, width, height, x0, y0, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn blit_rgba(
    dst: &mut [u8],
    dst_w: u32,
    dst_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    x0: i32,
    y0: i32,
) {
    for y in 0..src_h {
        for x in 0..src_w {
            let si = ((y * src_w + x) * 4) as usize;
            if si + 3 >= src.len() {
                continue;
            }
            if src[si + 3] == 0 {
                continue;
            }
            put_px(
                dst,
                dst_w,
                dst_h,
                x0 + x as i32,
                y0 + y as i32,
                [src[si], src[si + 1], src[si + 2]],
            );
        }
    }
}

fn put_px(rgba: &mut [u8], width: u32, height: u32, x: i32, y: i32, color: [u8; 3]) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 4;
    rgba[i] = color[0];
    rgba[i + 1] = color[1];
    rgba[i + 2] = color[2];
    rgba[i + 3] = 255;
}
