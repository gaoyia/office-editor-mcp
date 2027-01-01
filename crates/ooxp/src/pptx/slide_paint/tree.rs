fn paint_tree(
    pkg: &Package,
    slide_part: &str,
    root: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    hatch_scale: Option<u32>,
) -> Result<(), Error> {
    let Some(tree) = root
        .child_by_local("cSld")
        .and_then(|c| c.child_by_local("spTree"))
    else {
        return Ok(());
    };
    visit(pkg, slide_part, tree, &[], rgb, bg, width, height, dpi, hatch_scale)
}

/// 母版、版式上已经会画的对象先画。页底已经铺好，本页内容还没画。
fn paint_inherited(
    pkg: &Package,
    slide_part: &str,
    slide_root: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if !shows_master_shapes(slide_root) {
        return Ok(());
    }
    let Some(layout_part) = linked_part(pkg, slide_part, "/slideLayout")? else {
        return Ok(());
    };
    let layout = super::list_pin::parse_part(pkg, &layout_part)?;
    if shows_master_shapes(&layout.root) {
        if let Some(master_part) = linked_part(pkg, &layout_part, "/slideMaster")? {
            let mut master = super::list_pin::parse_part(pkg, &master_part)?;
            drop_inherited_placeholders(&mut master.root);
            paint_tree(pkg, &master_part, &master.root, rgb, bg, width, height, dpi, None)?;
        }
    }
    let mut layout = layout;
    drop_inherited_placeholders(&mut layout.root);
    paint_tree(pkg, &layout_part, &layout.root, rgb, bg, width, height, dpi, None)
}

fn shows_master_shapes(root: &Element) -> bool {
    !matches!(
        root.attr("showMasterSp"),
        Some("0") | Some("false") | Some("FALSE")
    )
}

fn linked_part(pkg: &Package, source: &str, type_suffix: &str) -> Result<Option<String>, Error> {
    let rels = opc::Relationships::from_package(pkg, source)?;
    let Some(rel) = rels
        .rels
        .iter()
        .find(|rel| !rel.is_external() && rel.rel_type.ends_with(type_suffix))
    else {
        return Ok(None);
    };
    Ok(Some(opc::resolve_rel_target(source, &rel.target)?))
}

fn object_is_hidden(el: &Element) -> bool {
    const NV: &[&str] = &[
        "nvSpPr",
        "nvPicPr",
        "nvCxnSpPr",
        "nvGraphicFramePr",
        "nvGrpSpPr",
    ];
    NV.iter()
        .find_map(|name| {
            el.child_by_local(name)
                .and_then(|nv| nv.child_by_local("cNvPr"))
        })
        .and_then(|pr| pr.attr("hidden"))
        .is_some_and(|val| matches!(val, "1" | "true" | "True"))
}

fn visit(
    pkg: &Package,
    slide_part: &str,
    el: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    hatch_scale: Option<u32>,
) -> Result<(), Error> {
    for child in el.element_children() {
        if object_is_hidden(child) {
            continue;
        }
        match child.local_name() {
            "nvGrpSpPr" | "grpSpPr" | "extLst" => {}
            "pic" => {
                // A picture placeholder often omits its own xfrm and inherits
                // the layout picture placeholder box.
                if shape_ph(child).is_some()
                    && slide_part_is_slide(slide_part)
                    && !PH_RESOLVED.with(|c| c.get())
                {
                    if let Some(resolved) = resolve_slide_placeholder(pkg, slide_part, child)? {
                        PH_RESOLVED.with(|c| c.set(true));
                        let painted = blit_pic(
                            pkg, slide_part, &resolved, chain, rgb, width, height, dpi, false,
                        );
                        PH_RESOLVED.with(|c| c.set(false));
                        painted?;
                        continue;
                    }
                }
                blit_pic(
                    pkg, slide_part, child, chain, rgb, width, height, dpi,
                    slide_part_is_slide(slide_part) && shape_ph(child).is_none(),
                )?;
            }
            "cxnSp" => paint_cxn(pkg, slide_part, child, chain, rgb, width, height, dpi)?,
            "sp" => paint_sp(pkg, slide_part, child, chain, rgb, bg, width, height, dpi, hatch_scale)?,
            "graphicFrame" => paint_frame(pkg, slide_part, child, chain, rgb, width, height, dpi)?,
            "grpSp" => {
                if group_turns(child) {
                    paint_rotated_group(
                        pkg, slide_part, child, chain, rgb, bg, width, height, dpi,
                    )?;
                } else {
                    let mut next = chain.to_vec();
                    next.push(super::layout_check::group_xfrm(child));
                    visit(pkg, slide_part, child, &next, rgb, bg, width, height, dpi, None)?;
                }
            }
            "contentPart" => {
                paint_content_part(pkg, slide_part, child, chain, rgb, width, height, dpi)?;
            }
            "AlternateContent" => {
                if let Some(choice) = child.child_by_local("Choice") {
                    visit(pkg, slide_part, choice, chain, rgb, bg, width, height, dpi, hatch_scale)?;
                }
            }
            // 未知 spTree 子节点：跳过该对象，继续画其余页面。
            _ => {}
        }
    }
    Ok(())
}

fn paint_content_part(
    pkg: &Package,
    slide_part: &str,
    part: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(rid) = part.attr_local("id").filter(|s| !s.is_empty()) else {
        return Err(unsupported());
    };
    let ink_part = crate::opc::resolve_id(pkg, slide_part, rid)?;
    let bytes = pkg.get(&ink_part)?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    if !crate::ink::is_inkml_root(&doc.root) {
        // 非 InkML 的 contentPart：跳过该对象，继续画其余页面。
        return Ok(());
    }
    let Some(xfrm) = part.child_by_local("xfrm") else {
        return Ok(());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    if cx <= 0 || cy <= 0 {
        return Ok(());
    }
    paint_inkml(
        pkg, &doc.root, xfrm, chain, rgb, width, height, dpi, x, y, cx, cy,
    );
    Ok(())
}

#[derive(Clone, Copy)]
struct InkBrush {
    color: [u8; 3],
    width_px: f64,
}

fn paint_inkml(
    pkg: &Package,
    root: &Element,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    box_x: i64,
    box_y: i64,
    box_cx: i64,
    box_cy: i64,
) {
    if try_paint_native_ink(
        pkg, root, xfrm, chain, rgb, width, height, box_x, box_y, box_cx, box_cy,
    ) {
        return;
    }
    let (chan_max_x, chan_max_y, unit) = ink_context_space(root, box_cx, box_cy);
    let (min_x, max_x, min_y, max_y) = ink_fit_space(root, chan_max_x, chan_max_y);
    let default_brush = ink_brush(root, None, unit, chan_max_x, box_cx, dpi);
    for trace in ink_descendants(root)
        .into_iter()
        .filter(|el| el.local_name() == "trace")
    {
        let pts = ink_trace_points(
            trace, box_x, box_y, box_cx, box_cy, min_x, max_x, min_y, max_y, dpi,
        );
        if pts.len() < 2 {
            continue;
        }
        let brush = ink_brush(
            root,
            trace.attr_local("brushRef"),
            unit,
            chan_max_x,
            box_cx,
            dpi,
        )
        .or(default_brush);
        let Some(brush) = brush else {
            continue;
        };
        if brush.width_px <= 0.0 {
            continue;
        }
        stroke_open_polyline_union(
            rgb,
            width,
            height,
            &pts,
            brush.width_px,
            LineCapKind::Round,
            brush.color,
        );
    }
}

fn ink_descendants(el: &Element) -> Vec<&Element> {
    let mut out = Vec::new();
    fn walk<'a>(el: &'a Element, out: &mut Vec<&'a Element>) {
        for child in el.element_children() {
            out.push(child);
            walk(child, out);
        }
    }
    walk(el, &mut out);
    out
}

fn ink_context_space(root: &Element, box_cx: i64, box_cy: i64) -> (f64, f64, &'static str) {
    let mut unit = "himetric";
    let mut max_x = None;
    let mut max_y = None;
    for el in ink_descendants(root) {
        if el.local_name() == "channel" {
            let name = el.attr("name").unwrap_or("").to_ascii_uppercase();
            if let Some(u) = el.attr("units") {
                if name == "X" || name == "Y" {
                    unit = ink_unit_name(u);
                }
            }
            if let Some(max) = el.attr("max").and_then(|s| s.parse::<f64>().ok()) {
                if max > 0.0 {
                    if name == "X" {
                        max_x = Some(max);
                    } else if name == "Y" {
                        max_y = Some(max);
                    }
                }
            }
        }
    }
    let fallback_x = ink_extent_in_unit(box_cx, unit);
    let fallback_y = ink_extent_in_unit(box_cy, unit);
    (
        max_x.unwrap_or(fallback_x),
        max_y.unwrap_or(fallback_y),
        unit,
    )
}

fn ink_unit_name(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "in" | "inch" | "inches" => "in",
        "cm" | "centimeter" | "centimeters" => "cm",
        "mm" | "millimeter" | "millimeters" => "mm",
        "dev" | "device" => "dev",
        _ => "himetric",
    }
}

fn ink_extent_in_unit(ext_emu: i64, unit: &str) -> f64 {
    let ext = ext_emu as f64;
    match unit {
        "in" => ext / 914400.0,
        "cm" => ext / 360000.0,
        "mm" => ext / 36000.0,
        "dev" => 10000.0,
        _ => ext / 360.0,
    }
}

fn ink_brush(
    root: &Element,
    brush_ref: Option<&str>,
    unit: &str,
    max_x: f64,
    box_cx: i64,
    dpi: RenderDpi,
) -> Option<InkBrush> {
    let want = brush_ref.map(ink_ref_id);
    let mut found = None;
    for el in ink_descendants(root) {
        if el.local_name() != "brush" {
            continue;
        }
        let id = el.attr_local("id").map(ink_ref_id);
        if let Some(want) = want {
            if id != Some(want) {
                continue;
            }
        }
        let mut color = [0u8, 0, 0];
        let mut width_unit = unit;
        let mut width_val = None;
        for prop in ink_descendants(el) {
            if prop.local_name() != "brushProperty" {
                continue;
            }
            let name = prop.attr("name").unwrap_or("").to_ascii_lowercase();
            if name == "color" {
                if let Some(c) = ink_color(prop.attr("value").unwrap_or("")) {
                    color = c;
                }
            } else if name == "width" {
                width_val = prop.attr("value").and_then(|s| s.parse::<f64>().ok());
                if let Some(u) = prop.attr("units") {
                    width_unit = ink_unit_name(u);
                }
            }
        }
        let width_emu = ink_len_to_emu(width_val.unwrap_or(0.0), width_unit, max_x, box_cx);
        found = Some(InkBrush {
            color,
            width_px: emu_f(width_emu, dpi).max(0.0),
        });
        if want.is_some() {
            break;
        }
    }
    found.or(Some(InkBrush {
        color: [0, 0, 0],
        width_px: emu_f(ink_len_to_emu(100.0, "himetric", max_x, box_cx), dpi).max(0.0),
    }))
}

fn ink_ref_id(raw: &str) -> &str {
    raw.trim().trim_start_matches('#')
}

fn ink_color(raw: &str) -> Option<[u8; 3]> {
    let s = raw.trim().trim_start_matches('#');
    parse_rgb(s)
}

fn ink_len_to_emu(val: f64, unit: &str, max_x: f64, box_cx: i64) -> i64 {
    if !val.is_finite() || val <= 0.0 {
        return 0;
    }
    let emu = match unit {
        "in" => val * 914400.0,
        "cm" => val * 360000.0,
        "mm" => val * 36000.0,
        "dev" if max_x > 0.0 => val / max_x * box_cx as f64,
        _ => val * 360.0,
    };
    emu.round().clamp(0.0, 100_000_000.0) as i64
}

fn ink_trace_nums(trace: &Element) -> Vec<f64> {
    let mut nums = Vec::new();
    for tok in trace
        .text_content()
        .split(|c: char| c == ',' || c.is_whitespace())
    {
        if tok.is_empty() {
            continue;
        }
        if let Ok(n) = tok.parse::<f64>() {
            nums.push(n);
        }
    }
    nums
}

fn ink_fit_space(root: &Element, chan_max_x: f64, chan_max_y: f64) -> (f64, f64, f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut any = false;
    for trace in ink_descendants(root)
        .into_iter()
        .filter(|el| el.local_name() == "trace")
    {
        let nums = ink_trace_nums(trace);
        for pair in nums.chunks(2) {
            if pair.len() < 2 {
                break;
            }
            any = true;
            min_x = min_x.min(pair[0]);
            max_x = max_x.max(pair[0]);
            min_y = min_y.min(pair[1]);
            max_y = max_y.max(pair[1]);
        }
    }
    let (x0, x1) = if any && max_x > min_x {
        (min_x, max_x)
    } else {
        (0.0, chan_max_x)
    };
    let (y0, y1) = if any && max_y > min_y {
        (min_y, max_y)
    } else {
        (0.0, chan_max_y)
    };
    (x0, x1, y0, y1)
}

fn ink_trace_points(
    trace: &Element,
    box_x: i64,
    box_y: i64,
    box_cx: i64,
    box_cy: i64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    dpi: RenderDpi,
) -> Vec<(f64, f64)> {
    let nums = ink_trace_nums(trace);
    let mut pts = Vec::new();
    for pair in nums.chunks(2) {
        if pair.len() < 2 {
            break;
        }
        let x = ink_map(pair[0], box_x, box_cx, min_x, max_x, dpi);
        let y = ink_map(pair[1], box_y, box_cy, min_y, max_y, dpi);
        pts.push((x, y));
    }
    pts
}

fn ink_map(value: f64, origin: i64, ext: i64, min: f64, max: f64, dpi: RenderDpi) -> f64 {
    let span = max - min;
    let t = if span.abs() > f64::EPSILON {
        (value - min) / span
    } else {
        0.5
    };
    emu_f(origin, dpi) + t * emu_f(ext, dpi)
}

/// 不是 90 度倍数的组合旋转走 `paint_rotated_group`。翻转和直角倍数仍走整数换算。
fn group_turns(grp: &Element) -> bool {
    let Some(xfrm) = grp
        .child_by_local("grpSpPr")
        .and_then(|pr| pr.child_by_local("xfrm"))
    else {
        return false;
    };
    let Some(raw) = xfrm.attr("rot") else {
        return false;
    };
    raw.parse::<i64>()
        .ok()
        .is_none_or(|n| n.rem_euclid(5_400_000) != 0)
}

fn paint_rotated_group(
    pkg: &Package,
    slide_part: &str,
    grp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let deg = group_rot_deg(grp)?;
    let mut next = chain.to_vec();
    next.push(super::layout_check::group_xfrm(grp));
    if !rot_is_on(deg) {
        return visit(pkg, slide_part, grp, &next, rgb, bg, width, height, dpi, None);
    }
    let pix = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(3))
        .ok_or_else(unsupported)?;
    let mut black = vec![0u8; pix];
    let mut white = vec![255u8; pix];
    visit(
        pkg, slide_part, grp, &next, &mut black, bg, width, height, dpi, None,
    )?;
    visit(
        pkg, slide_part, grp, &next, &mut white, bg, width, height, dpi, None,
    )?;
    let Some(xfrm) = grp
        .child_by_local("grpSpPr")
        .and_then(|pr| pr.child_by_local("xfrm"))
    else {
        return Err(unsupported());
    };
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx <= 0 || cy <= 0 {
        return Err(unsupported());
    }
    let dest_x = emu_px(x, dpi);
    let dest_y = emu_px(y, dpi);
    let dest_w = emu_px(cx, dpi);
    let dest_h = emu_px(cy, dpi);
    if dest_w <= 0 || dest_h <= 0 {
        return Err(unsupported());
    }
    let dest_w = dest_w as u32;
    let dest_h = dest_h as u32;
    let frame = recover_group_rgba(
        &black, &white, width, height, dest_x, dest_y, dest_w, dest_h,
    )?;
    let (rw, rh, px) = rotate_rgba(&frame.px, frame.w, frame.h, deg)?;
    let cxp = dest_x as f64 + f64::from(dest_w) / 2.0;
    let cyp = dest_y as f64 + f64::from(dest_h) / 2.0;
    let ox = (cxp - f64::from(rw) / 2.0).round() as i32;
    let oy = (cyp - f64::from(rh) / 2.0).round() as i32;
    blit_image_window(
        rgb,
        width,
        height,
        ox,
        oy,
        rw,
        rh,
        &Rgba { w: rw, h: rh, px },
        0,
        0,
        |_, _| 255,
    );
    Ok(())
}

fn group_rot_deg(grp: &Element) -> Result<f64, Error> {
    let Some(xfrm) = grp
        .child_by_local("grpSpPr")
        .and_then(|pr| pr.child_by_local("xfrm"))
    else {
        return Ok(0.0);
    };
    match xfrm.attr("rot") {
        None => Ok(0.0),
        Some(raw) => {
            let n: i64 = raw.parse().map_err(|_| unsupported())?;
            Ok(n as f64 / 60_000.0)
        }
    }
}

fn recover_group_rgba(
    black: &[u8],
    white: &[u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
) -> Result<Rgba, Error> {
    let expect = (dest_w as usize)
        .checked_mul(dest_h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    let mut px = vec![0u8; expect];
    for row in 0..dest_h {
        let y = dest_y + row as i32;
        for col in 0..dest_w {
            let x = dest_x + col as i32;
            if y < 0 || x < 0 || y >= height as i32 || x >= width as i32 {
                continue;
            }
            let si = ((y as usize) * (width as usize) + x as usize) * 3;
            let br = black[si];
            let bg = black[si + 1];
            let bb = black[si + 2];
            let wr = white[si];
            let wg = white[si + 1];
            let wb = white[si + 2];
            let da = (i32::from(wr) - i32::from(br) + i32::from(wg) - i32::from(bg)
                + i32::from(wb)
                - i32::from(bb))
                / 3;
            let alpha = (255 - da.clamp(0, 255)) as u8;
            if alpha == 0 {
                continue;
            }
            let (r, g, b) = if alpha == 255 {
                (br, bg, bb)
            } else {
                (
                    unpremultiply(br, alpha),
                    unpremultiply(bg, alpha),
                    unpremultiply(bb, alpha),
                )
            };
            let i = ((row as usize) * (dest_w as usize) + col as usize) * 4;
            px[i] = r;
            px[i + 1] = g;
            px[i + 2] = b;
            px[i + 3] = alpha;
        }
    }
    Ok(Rgba {
        w: dest_w,
        h: dest_h,
        px,
    })
}

fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    if alpha == 0 {
        return 0;
    }
    ((u16::from(channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha)) as u8
}

fn map_box(xfrm: &Element, chain: &[super::layout_check::GroupXfrm]) -> (i64, i64, i64, i64) {
    let (x, y, cx, cy) = xfrm_box(xfrm);
    super::layout_check::map_emu(x, y, cx, cy, chain)
}

