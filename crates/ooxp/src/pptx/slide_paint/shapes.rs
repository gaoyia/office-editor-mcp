fn paint_rect(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if let Some(three) = super::shape3d::Shape3D::parse(sp_pr, dpi) {
        if three.projects_mesh() || three.has_visible_extrusion() {
            if let Some(xfrm) = sp_pr.child_by_local("xfrm") {
                let (x, y, cx, cy) = map_box(xfrm, chain);
                let (x, y, w, h) = (
                    emu_px(x, dpi),
                    emu_px(y, dpi),
                    emu_px(cx, dpi),
                    emu_px(cy, dpi),
                );
                if w > 0 && h > 0 {
                    let face = sp_pr.child_by_local("solidFill").and_then(opaque_rgb);
                    if three.projects_mesh() {
                        super::shape3d::paint_projected_mesh(
                            rgb,
                            width,
                            height,
                            &three,
                            x,
                            y,
                            x + w,
                            y + h,
                            |px, py| super::shape3d::rect_cover(px, py, x, y, w, h),
                            face,
                        );
                        let effects = parse_shape_effects(pkg, part, sp_pr)?;
                        paint_rect_inner_and_tx(
                            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y,
                            w, h,
                        );
                        return Ok(());
                    }
                    super::shape3d::paint_extrusion(
                        rgb,
                        width,
                        height,
                        &three,
                        x,
                        y,
                        x + w,
                        y + h,
                        |px, py| super::shape3d::rect_cover(px, py, x, y, w, h),
                        face,
                    );
                }
            }
        }
    }
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    if !effects.is_empty()
        && paint_rect_effects(pkg, part, sp_pr, chain, dpi, rgb, width, height, &effects)?
    {
        if let Some(xfrm) = sp_pr.child_by_local("xfrm") {
            let (x, y, cx, cy) = map_box(xfrm, chain);
            let (x, y, w, h) = (
                emu_px(x, dpi),
                emu_px(y, dpi),
                emu_px(cx, dpi),
                emu_px(cy, dpi),
            );
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
        }
        return Ok(());
    }
    if let Some(stroked) = stroked_rect(pkg, part, sp_pr, chain, dpi)? {
        if !paint_stroked_rect(
            rgb,
            width,
            height,
            stroked.x,
            stroked.y,
            stroked.w,
            stroked.h,
            stroked.fill,
            stroked.stroke,
            stroked.sw,
        ) {
            return Err(unsupported());
        }
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, stroked.x, stroked.y,
            stroked.w, stroked.h,
        );
        return Ok(());
    }
    if let Some((color, x, y, w, h)) = plain_rect(sp, chain, dpi) {
        fill_rect(rgb, width, height, x, y, w, h, color);
        overlay_resolved_rect_stroke(pkg, part, sp, sp_pr, rgb, width, height, x, y, w, h, dpi);
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some((color, alpha, x, y, w, h)) = translucent_rect(sp, chain, dpi) {
        blend_rect(rgb, width, height, x, y, w, h, color, alpha);
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some((x, y, w, h)) = plain_box(sp, chain, dpi) {
        if uses_bg_fill(sp) {
            paint_bg_fill(rgb, bg, width, height, x, y, x + w, y + h, |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            });
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
            return Ok(());
        }
        if let Some((color, alpha, sx, sy, sw, sh)) =
            scheme_translucent_rect(pkg, part, sp, chain, dpi)
        {
            blend_rect(rgb, width, height, sx, sy, sw, sh, color, alpha);
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, sx, sy, sw, sh,
            );
            return Ok(());
        }
        if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
            fill_rect(rgb, width, height, x, y, w, h, color);
            overlay_resolved_rect_stroke(pkg, part, sp, sp_pr, rgb, width, height, x, y, w, h, dpi);
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
            return Ok(());
        }
        if let Some(color) = style_plain_fill(pkg, part, sp) {
            fill_rect(rgb, width, height, x, y, w, h, color);
            overlay_resolved_rect_stroke(pkg, part, sp, sp_pr, rgb, width, height, x, y, w, h, dpi);
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
            return Ok(());
        }
    }
    if paint_rotated_opaque_rect(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)? {
        paint_rect_inner_shadow(sp_pr, chain, dpi, rgb, width, height, &effects);
        return Ok(());
    }
    if paint_turned_rect_grad_or_blip(
        pkg, part, sp, sp_pr, chain, rgb, width, height, dpi, &effects,
    )? {
        return Ok(());
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(());
    };
    if non_right_angle(sp_pr) {
        // 先画出填充和能稳定的描边，不再因非直角旋转加任何描边就整页失败。
        paint_turned_rect_remainder(
            pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi, &effects,
        )?;
        return Ok(());
    }
    if rotated(sp_pr) {
        if let Some(fill) = sp_pr.child_by_local("pattFill") {
            let patt = parse_patt_fill(pkg, part, fill)?;
            let (x, y, cx, cy) = map_box(xfrm, chain);
            let xf = emu_f(x, dpi);
            let yf = emu_f(y, dpi);
            let wf = emu_f(cx, dpi);
            let hf = emu_f(cy, dpi);
            let ang = rot_radians(xfrm.attr("rot"))?;
            let cxp = xf + wf / 2.0;
            let cyp = yf + hf / 2.0;
            let ring = [
                rotate_about(xf, yf, cxp, cyp, ang),
                rotate_about(xf + wf, yf, cxp, cyp, ang),
                rotate_about(xf + wf, yf + hf, cxp, cyp, ang),
                rotate_about(xf, yf + hf, cxp, cyp, ang),
            ];
            fill_rings_pattern(rgb, width, height, &[ring.to_vec()], patt, dpi, xf, yf);
            overlay_turned_rect_line(
                pkg, part, sp_pr, rgb, width, height, dpi, &ring, xf, yf, wf, hf,
            )?;
            let (tx, ty, tw, th) = (
                emu_px(x, dpi),
                emu_px(y, dpi),
                emu_px(cx, dpi),
                emu_px(cy, dpi),
            );
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, tx, ty, tw, th,
            );
        }
        return Ok(());
    }
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (x, y, w, h) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    if sp_pr.child_by_local("noFill").is_some() && line_is_clear(sp_pr) {
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if sp_pr.child_by_local("gradFill").is_some() {
        if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
            fill_gradient(rgb, width, height, x, y, w, h, grad);
        }
        overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_blip_fill(
            pkg,
            part,
            fill,
            x,
            y,
            w as u32,
            h as u32,
            rgb,
            width,
            height,
            dpi,
            |_, _| 255,
        )?;
        overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_patt_box(rgb, width, height, x, y, w, h, patt, dpi);
        overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    // 直角矩形：简单 1/2 像素实线已在前面画过。这里补画被那些路径跳过的填充，
    // 以及已知虚线、非 1/2 像素实线、或无 a:ln 时的 lnRef 描边，以及已知复合线或线端。
    // 未知线型仍省略，不整页失败。
    let leftover_fill = leftover_axis_rect_fill(pkg, part, sp_pr)?;
    let fancy_line = parse_shape_line_fill(pkg, part, sp_pr)?.is_some();
    let resolved = resolved_shape_stroke(pkg, part, sp, sp_pr, dpi);
    let styled = sp_pr
        .child_by_local("ln")
        .is_some_and(ln_needs_styled_polyline);
    if leftover_fill.is_some() || fancy_line || resolved.is_some() || styled {
        if let Some((color, alpha)) = leftover_fill {
            if alpha == 255 {
                fill_rect(rgb, width, height, x, y, w, h, color);
            } else {
                blend_rect(rgb, width, height, x, y, w, h, color, alpha);
            }
        }
        let outline = rect_outline_pts(x, y, w, h);
        if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[outline.as_slice()]) {
        } else if let Some(stroke) = resolved {
            paint_rect_outline_stroke(rgb, width, height, x, y, w, h, &stroke);
        } else if fancy_line {
            overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        }
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
    }
    Ok(())
}

enum ShapeLineFill {
    Patt(super::pattern_fill::PatternFill),
    Grad(LinearGrad),
    Solid { color: [u8; 3], alpha: u8 },
    Blip,
}

fn parse_shape_line_fill(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
) -> Result<Option<ShapeLineFill>, Error> {
    if line_is_clear(sp_pr) {
        return Ok(None);
    }
    if reject_fancy_line(sp_pr).is_err() {
        return Ok(None);
    }
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return Ok(None);
    };
    if let Some(el) = ln.child_by_local("pattFill") {
        return Ok(Some(ShapeLineFill::Patt(parse_patt_fill(pkg, part, el)?)));
    }
    if let Some(el) = ln.child_by_local("gradFill") {
        return Ok(shape_gradient_el(pkg, part, el).map(ShapeLineFill::Grad));
    }
    if ln.child_by_local("blipFill").is_some() {
        return Ok(Some(ShapeLineFill::Blip));
    }
    if ln.child_by_local("grpFill").is_some() {
        return Ok(None);
    }
    if let Some(fill) = ln.child_by_local("solidFill") {
        if stroke_color(sp_pr)?.is_some() {
            return Ok(None);
        }
        if let Some(clr) = only_child(fill) {
            if let Some((color, alpha)) = color_rgba(pkg, part, clr) {
                if alpha == 0 {
                    return Ok(None);
                }
                return Ok(Some(ShapeLineFill::Solid { color, alpha }));
            }
        }
    }
    Ok(None)
}

fn apply_shape_line_fill(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    fill: &ShapeLineFill,
    dpi: RenderDpi,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) -> Result<(), Error> {
    match fill {
        ShapeLineFill::Patt(patt) => {
            apply_patt_stroke_mask(rgb, width, height, mask, *patt, dpi, box_x, box_y);
        }
        ShapeLineFill::Grad(grad) => {
            apply_gradient_stroke_mask(rgb, width, height, mask, grad, box_x, box_y, box_w, box_h);
        }
        ShapeLineFill::Solid { color, alpha } => {
            apply_solid_stroke_mask(rgb, width, height, mask, *color, *alpha);
        }
        ShapeLineFill::Blip => {
            if let Some(el) = sp_pr
                .child_by_local("ln")
                .and_then(|ln| ln.child_by_local("blipFill"))
            {
                let dx = box_x.round() as i32;
                let dy = box_y.round() as i32;
                let dw = box_w.round().max(1.0) as u32;
                let dh = box_h.round().max(1.0) as u32;
                paint_blip_fill(
                    pkg,
                    part,
                    el,
                    dx,
                    dy,
                    dw,
                    dh,
                    rgb,
                    width,
                    height,
                    dpi,
                    |px, py| rgb_mask_cover(mask, width, height, px, py),
                )?;
            }
        }
    }
    Ok(())
}

fn apply_solid_stroke_mask(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    color: [u8; 3],
    alpha: u8,
) {
    let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) else {
        return;
    };
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = rgb_mask_cover(mask, width, height, x, y);
            if cov == 0 {
                continue;
            }
            if alpha == 255 {
                blend(rgb, width, height, x, y, color, cov);
            } else {
                let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
                blend_src_over(rgb, width, height, x, y, color, cov);
            }
        }
    }
}

fn write_mask_cover(mask: &mut [u8], width: u32, height: u32, x: i32, y: i32, cov: u8) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    mask[i] = mask[i].max(cov);
    mask[i + 1] = mask[i + 1].max(cov);
    mask[i + 2] = mask[i + 2].max(cov);
}

fn blank_rgb_mask(width: u32, height: u32) -> Vec<u8> {
    vec![0u8; width as usize * height as usize * 3]
}

fn paint_rect_outline_mask(
    mask: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    stroke_f: f64,
    align_in: bool,
) {
    if w <= 0 || h <= 0 || stroke_f <= 0.0 {
        return;
    }
    let x0 = f64::from(x);
    let y0 = f64::from(y);
    let x1 = f64::from(x + w);
    let y1 = f64::from(y + h);
    let mut pts = vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    if align_in {
        pts = inset_closed_polyline(&pts, stroke_f * 0.5);
    }
    stroke_open_polyline(
        mask,
        width,
        height,
        &pts,
        stroke_f,
        LineCapKind::Flat,
        [255, 255, 255],
    );
}

fn leftover_axis_rect_fill(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
) -> Result<Option<([u8; 3], u8)>, Error> {
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(clr) = only_child(fill) {
            if let Some(pair) = color_rgba(pkg, part, clr) {
                return Ok(Some(pair));
            }
        }
        if let Some(color) = opaque_rgb(fill) {
            return Ok(Some((color, 255)));
        }
    }
    if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
        return Ok(Some((color, 255)));
    }
    Ok(None)
}

fn overlay_rect_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line_is_clear(sp_pr) {
        return Ok(());
    }
    if w > 0 && h > 0 {
        let outline = rect_outline_pts(x, y, w, h);
        if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[outline.as_slice()]) {
            return Ok(());
        }
    }
    if let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? {
        let stroke_f = stroke_width_f(sp_pr, dpi);
        if stroke_f > 0.0 && w > 0 && h > 0 {
            let mut mask = blank_rgb_mask(width, height);
            let align_in = sp_pr.child_by_local("ln").and_then(|ln| ln.attr("algn")) == Some("in");
            paint_rect_outline_mask(&mut mask, width, height, x, y, w, h, stroke_f, align_in);
            apply_shape_line_fill(
                pkg,
                part,
                sp_pr,
                rgb,
                width,
                height,
                &mask,
                &fill,
                dpi,
                f64::from(x),
                f64::from(y),
                f64::from(w),
                f64::from(h),
            )?;
        }
        return Ok(());
    }
    if let Ok(Some(stroke)) = stroke_color(sp_pr) {
        let sw = stroke_px(sp_pr, dpi);
        if sw == 1 || sw == 2 {
            let _ = paint_stroked_rect(rgb, width, height, x, y, w, h, None, stroke, sw);
        }
    }
    Ok(())
}

fn ellipse_outline_polyline(oval: &Oval, turned: bool) -> Vec<(f64, f64)> {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = (oval.w / 2.0).max(0.0);
    let ry = (oval.h / 2.0).max(0.0);
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    // Dense enough for dash gaps on typical slide export sizes; closed ring.
    let steps = ((rx + ry) * 0.75).clamp(48.0, 256.0) as usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..steps {
        let t = std::f64::consts::TAU * (i as f64) / (steps as f64);
        let mut x = cx + rx * t.cos();
        let mut y = cy + ry * t.sin();
        if oval.flip_h {
            x = 2.0 * cx - x;
        }
        if oval.flip_v {
            y = 2.0 * cy - y;
        }
        if turned && oval.ang.abs() > 1e-12 {
            let (x2, y2) = rotate_about(x, y, cx, cy, oval.ang);
            x = x2;
            y = y2;
        }
        pts.push((x, y));
    }
    if let Some(first) = pts.first().copied() {
        pts.push(first);
    }
    pts
}

fn paint_styled_ellipse_outline(
    ln: &Element,
    color: [u8; 3],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    oval: &Oval,
    turned: bool,
) {
    let Ok(style) = parse_line_style_from_ln(ln, oval.stroke_f) else {
        return;
    };
    let mut pts = ellipse_outline_polyline(oval, turned);
    if pts.len() < 2 {
        return;
    }
    let inset = ln_align_inset_px(Some(ln), oval.stroke_f);
    if inset > 0.0 {
        pts = inset_closed_polyline(&pts, inset);
    }
    // Closed dash/compound/cap outlines reuse the polyline path (same as diamond/triangle).
    paint_styled_polyline(rgb, width, height, &pts, oval.stroke_f, &style, color);
}

fn overlay_ellipse_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    oval: &Oval,
    turned: bool,
) -> Result<(), Error> {
    if oval.stroke_f <= 0.0 || oval.w <= 0.0 || oval.h <= 0.0 {
        return Ok(());
    }
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln_needs_styled_polyline(ln) {
            if let Ok(Some(color)) = stroke_color(sp_pr) {
                paint_styled_ellipse_outline(ln, color, rgb, width, height, oval, turned);
            }
            return Ok(());
        }
    }
    let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? else {
        return Ok(());
    };
    let mut mask = blank_rgb_mask(width, height);
    if turned {
        paint_ellipse_turned_outline_mask(&mut mask, width, height, oval);
    } else {
        paint_ellipse_outline_mask(&mut mask, width, height, oval);
    }
    apply_shape_line_fill(
        pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, oval.x, oval.y, oval.w, oval.h,
    )?;
    Ok(())
}

fn paint_ellipse_outline_mask(mask: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let half = oval.stroke_f / 2.0;
    let (outer_rx, outer_ry, inner_rx, inner_ry) = if oval.align_in {
        (rx, ry, (rx - oval.stroke_f).max(0.0), (ry - oval.stroke_f).max(0.0))
    } else {
        (rx + half, ry + half, (rx - half).max(0.0), (ry - half).max(0.0))
    };
    let x0 = (oval.x - half).floor() as i32 - 1;
    let y0 = (oval.y - half).floor() as i32 - 1;
    let x1 = (oval.x + oval.w + half).ceil() as i32 + 1;
    let y1 = (oval.y + oval.h + half).ceil() as i32 + 1;
    for py in y0..y1 {
        for px in x0..x1 {
            let outer = ellipse_cover(px, py, cx, cy, outer_rx, outer_ry);
            let inner = if inner_rx > 0.0 && inner_ry > 0.0 {
                ellipse_cover(px, py, cx, cy, inner_rx, inner_ry)
            } else {
                0.0
            };
            let cov = cover_byte((outer - inner).clamp(0.0, 1.0), 255);
            write_mask_cover(mask, width, height, px, py, cov);
        }
    }
}

fn paint_ellipse_turned_outline_mask(mask: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let half = oval.stroke_f / 2.0;
    let (outer_rx, outer_ry, inner_rx, inner_ry) = if oval.align_in {
        (rx, ry, (rx - oval.stroke_f).max(0.0), (ry - oval.stroke_f).max(0.0))
    } else {
        (rx + half, ry + half, (rx - half).max(0.0), (ry - half).max(0.0))
    };
    let pad = oval.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(oval.x, oval.y, oval.w, oval.h, oval.ang, pad);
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
            let outer = ellipse_cover_at(lx, ly, cx, cy, outer_rx, outer_ry);
            let inner = if inner_rx > 0.0 && inner_ry > 0.0 {
                ellipse_cover_at(lx, ly, cx, cy, inner_rx, inner_ry)
            } else {
                0.0
            };
            let cov = cover_byte((outer - inner).clamp(0.0, 1.0), 255);
            write_mask_cover(mask, width, height, px, py, cov);
        }
    }
}

fn overlay_round_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    round: &Round,
    turned: bool,
) -> Result<(), Error> {
    if round.stroke_f <= 0.0 || round.wf <= 0.0 || round.hf <= 0.0 {
        return Ok(());
    }
    if let Some(ln) = sp_pr.child_by_local("ln") {
        // Known dash/compound/cap/ends and thick solid algn reuse the polyline
        // path (same invent-free patterns as ellipse/diamond). Unknown tokens
        // still fail via parse_line_style_from_ln on connectors; here a parse
        // miss falls through without inventing.
        // Exact solid integer 1px joins the same polyline/GDI-arc path as 2+px
        // (hollow roundRect-1px / filled 1px corners). Keep >=2.0 for non-integer
        // thick strokes that still use paint_styled_polyline.
        let sw_i = round.stroke_f.round() as i32;
        let exact_int = (round.stroke_f - f64::from(sw_i)).abs() < 1e-6 && sw_i >= 1;
        if ln_needs_styled_polyline(ln) || round.stroke_f >= 2.0 || exact_int
        {
            if let Ok(Some(color)) = stroke_color(sp_pr) {
                if let Ok(style) = parse_line_style_from_ln(ln, round.stroke_f) {
                    let mut pts = round_outline_polyline(round, turned);
                    if pts.len() >= 2 {
                        let inset = ln_align_inset_px(Some(ln), round.stroke_f);
                        if inset > 0.0 {
                            pts = inset_closed_polyline(&pts, inset);
                        }
                        // Official solid integer 1|2|3|4px (OOX-9 / t562u): H/V
                        // device band on path.round(); arcs use GDI device-box
                        // annulus. sw=1 device_neg ≡ device_center (half=0).
                        if style.exact_solid() && exact_int {
                            if sw_i >= 2 {
                                stroke_closed_polyline_device_center(
                                    rgb, width, height, &pts, sw_i, color,
                                );
                            } else {
                                stroke_closed_polyline_device_neg(
                                    rgb, width, height, &pts, sw_i, color,
                                );
                            }
                            return Ok(());
                        }
                        paint_styled_polyline(
                            rgb,
                            width,
                            height,
                            &pts,
                            round.stroke_f,
                            &style,
                            color,
                        );
                        return Ok(());
                    }
                }
            }
            if ln_needs_styled_polyline(ln) {
                return Ok(());
            }
        }
    }
    let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? else {
        return Ok(());
    };
    let mut mask = blank_rgb_mask(width, height);
    paint_round_outline_mask(&mut mask, width, height, round, turned);
    apply_shape_line_fill(
        pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, round.xf, round.yf, round.wf,
        round.hf,
    )?;
    Ok(())
}

fn round_outline_polyline(round: &Round, turned: bool) -> Vec<(f64, f64)> {
    let x = round.xf;
    let y = round.yf;
    let w = round.wf;
    let h = round.hf;
    let r = round.radius_f.min(w * 0.5).min(h * 0.5).max(0.0);
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let corner_steps = ((r * 0.9).clamp(8.0, 48.0) as usize).max(4);
    let mut pts = Vec::with_capacity(corner_steps * 4 + 8);
    let mut push = |px: f64, py: f64| {
        let mut px = px;
        let mut py = py;
        if round.flip_h {
            px = 2.0 * cx - px;
        }
        if round.flip_v {
            py = 2.0 * cy - py;
        }
        if turned && round.ang.abs() > 1e-12 {
            let (x2, y2) = rotate_about(px, py, cx, cy, round.ang);
            px = x2;
            py = y2;
        }
        pts.push((px, py));
    };
    // Clockwise from top-left arc start (left side of top edge).
    if r <= 1e-9 {
        push(x, y);
        push(x + w, y);
        push(x + w, y + h);
        push(x, y + h);
    } else {
        let corners = [
            (x + r, y + r, std::f64::consts::PI, std::f64::consts::PI * 1.5), // TL
            (x + w - r, y + r, std::f64::consts::PI * 1.5, std::f64::consts::TAU), // TR
            (x + w - r, y + h - r, 0.0, std::f64::consts::FRAC_PI_2), // BR
            (x + r, y + h - r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI), // BL
        ];
        for (i, (ox, oy, a0, a1)) in corners.into_iter().enumerate() {
            for s in 0..=corner_steps {
                let t = a0 + (a1 - a0) * (s as f64) / (corner_steps as f64);
                push(ox + r * t.cos(), oy + r * t.sin());
            }
            let _ = i;
        }
    }
    if let Some(first) = pts.first().copied() {
        pts.push(first);
    }
    pts
}

fn paint_round_outline_mask(mask: &mut [u8], width: u32, height: u32, round: &Round, turned: bool) {
    let half = round.stroke_f / 2.0;
    let x = round.xf;
    let y = round.yf;
    let w = round.wf;
    let h = round.hf;
    let r = round.radius_f;
    let pad = round.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = if turned {
        turned_aabb(x, y, w, h, round.ang, pad)
    } else {
        (
            (x - half).floor() as i32 - 1,
            (y - half).floor() as i32 - 1,
            (x + w + half).ceil() as i32 + 1,
            (y + h + half).ceil() as i32 + 1,
        )
    };
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let iw = (w - round.stroke_f).max(0.0);
    let ih = (h - round.stroke_f).max(0.0);
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = if turned {
                world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    cx,
                    cy,
                    round.ang,
                    round.flip_h,
                    round.flip_v,
                )
            } else {
                (f64::from(px) + 0.5, f64::from(py) + 0.5)
            };
            let outer = inside_round_at(
                lx,
                ly,
                x - half,
                y - half,
                w + round.stroke_f,
                h + round.stroke_f,
                r + half,
            );
            let inner = iw > 0.0
                && ih > 0.0
                && inside_round_at(lx, ly, x + half, y + half, iw, ih, (r - half).max(0.0));
            if outer && !inner {
                write_mask_cover(mask, width, height, px, py, 255);
            }
        }
    }
}

fn overlay_geom_lines(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    lines: &[&[(f64, f64)]],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) -> Result<(), Error> {
    let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? else {
        return Ok(());
    };
    let stroke_f = stroke_width_f(sp_pr, dpi);
    if stroke_f <= 0.0 || lines.is_empty() {
        return Ok(());
    }
    let mut mask = blank_rgb_mask(width, height);
    for line in lines {
        stroke_open_polyline(
            &mut mask,
            width,
            height,
            line,
            stroke_f,
            LineCapKind::Round,
            [255, 255, 255],
        );
    }
    apply_shape_line_fill(
        pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, box_x, box_y, box_w, box_h,
    )?;
    Ok(())
}

fn turned_rect_ring(
    xf: f64,
    yf: f64,
    wf: f64,
    hf: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Vec<(f64, f64)> {
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let map = |px: f64, py: f64| {
        let mut qx = px;
        let mut qy = py;
        if flip_h {
            qx = 2.0 * cxp - qx;
        }
        if flip_v {
            qy = 2.0 * cyp - qy;
        }
        rotate_about(qx, qy, cxp, cyp, ang)
    };
    vec![
        map(xf, yf),
        map(xf + wf, yf),
        map(xf + wf, yf + hf),
        map(xf, yf + hf),
    ]
}

fn overlay_turned_rect_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    ring: &[(f64, f64)],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) -> Result<(), Error> {
    if line_is_clear(sp_pr) || ring.len() < 4 {
        return Ok(());
    }
    let mut closed = ring.to_vec();
    if closed.first() != closed.last() {
        closed.push(ring[0]);
    }
    if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[closed.as_slice()]) {
        return Ok(());
    }
    if reject_fancy_line(sp_pr).is_err() {
        return Ok(());
    }
    let stroke_f = stroke_width_f(sp_pr, dpi);
    if stroke_f <= 0.0 {
        return Ok(());
    }
    let mut pts = ring.to_vec();
    pts.push(ring[0]);
    let mut mask = blank_rgb_mask(width, height);
    stroke_open_polyline(
        &mut mask,
        width,
        height,
        &pts,
        stroke_f,
        LineCapKind::Flat,
        [255, 255, 255],
    );
    if let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? {
        apply_shape_line_fill(
            pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, box_x, box_y, box_w, box_h,
        )?;
        return Ok(());
    }
    if let Ok(Some(color)) = stroke_color(sp_pr) {
        apply_solid_stroke_mask(rgb, width, height, &mask, color, 255);
    }
    Ok(())
}

fn paint_turned_rect_remainder(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<(), Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(());
    }
    let ang = rot_radians(xfrm.attr("rot"))?;
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let ring = turned_rect_ring(xf, yf, wf, hf, ang, flip_h, flip_v);
    let rings = [ring.clone()];
    if uses_bg_fill(sp) {
        let parts: [&[(f64, f64)]; 1] = [ring.as_slice()];
        if let Some((x0, y0, x1, y1)) = rings_pixel_bounds(&parts) {
            paint_bg_fill(rgb, bg, width, height, x0, y0, x1 + 1, y1 + 1, |px, py| {
                poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts)
            });
        }
    } else if let Some((color, alpha)) = leftover_axis_rect_fill(pkg, part, sp_pr)? {
        fill_rings_rgba(rgb, width, height, &rings, color, alpha);
    } else if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        fill_rings_pattern(rgb, width, height, &rings, patt, dpi, xf, yf);
    } else if sp_pr.child_by_local("gradFill").is_some() {
        if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
            fill_rings_gradient(
                rgb, width, height, &rings, &grad, xf, yf, wf, hf, ang, flip_h, flip_v,
            );
        }
    } else if let Some(fill) = sp_pr.child_by_local("blipFill") {
        let _ = paint_rings_blip(
            pkg, part, fill, rgb, width, height, dpi, &rings, xf, yf, wf, hf, ang, flip_h, flip_v,
        );
    }
    overlay_turned_rect_line(
        pkg, part, sp_pr, rgb, width, height, dpi, &ring, xf, yf, wf, hf,
    )?;
    let (tx, ty, tw, th) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    paint_rect_inner_and_tx(
        pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, effects, tx, ty, tw, th,
    );
    Ok(())
}

fn paint_ellipse(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(mut oval) = oval_box(pkg, part, sp, sp_pr, chain, dpi)? else {
        return Ok(());
    };
    // Fancy/dash outlines are painted by overlay_ellipse_line via styled polyline.
    // Clear oval.stroke so fill_ellipse_device does not also lay a solid ring underneath.
    if sp_pr
        .child_by_local("ln")
        .is_some_and(ln_needs_styled_polyline)
    {
        oval.stroke = None;
    }
    if oval_is_turned(&oval) {
        return paint_ellipse_turned(
            pkg, part, sp, sp_pr, rgb, bg, width, height, dpi, &oval, &effects,
        );
    }
    if !effects.is_empty() {
        let cx = oval.x + oval.w / 2.0;
        let cy = oval.y + oval.h / 2.0;
        let rx = oval.w / 2.0;
        let ry = oval.h / 2.0;
        let x0 = oval.x.floor() as i32 - 1;
        let y0 = oval.y.floor() as i32 - 1;
        let x1 = (oval.x + oval.w).ceil() as i32 + 1;
        let y1 = (oval.y + oval.h).ceil() as i32 + 1;
        let sampler = shape_fill_sampler(
            pkg, part, sp_pr, oval.x, oval.y, oval.w, oval.h, 0.0, false, false, dpi,
        )
        .with_ellipse_outline(oval.w, oval.h);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            &effects,
            0.0,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            false,
            false,
            x0,
            y0,
            x1,
            y1,
            |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            &effects,
            x0,
            y0,
            x1,
            y1,
            |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb,
                width,
                height,
                dpi,
                &effects,
                0.0,
                x0,
                y0,
                x1,
                y1,
                |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            );
            paint_tx(
                pkg,
                part,
                sp,
                oval.x.round() as i32,
                oval.y.round() as i32,
                oval.w.round() as i32,
                oval.h.round() as i32,
                rgb,
                width,
                height,
                dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        let (x, y, w, h) = (
            oval.x.round() as i32,
            oval.y.round() as i32,
            oval.w.round() as i32,
            oval.h.round() as i32,
        );
        if w > 0 && h > 0 {
            let cx = oval.x + oval.w / 2.0;
            let cy = oval.y + oval.h / 2.0;
            let rx = oval.w / 2.0;
            let ry = oval.h / 2.0;
            paint_blip_fill(
                pkg,
                part,
                fill,
                x,
                y,
                w as u32,
                h as u32,
                rgb,
                width,
                height,
                dpi,
                |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            )?;
        }
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        let (x, y, w, h) = (
            oval.x.round() as i32,
            oval.y.round() as i32,
            oval.w.round() as i32,
            oval.h.round() as i32,
        );
        if w > 0 && h > 0 {
            let cx = oval.x + oval.w / 2.0;
            let cy = oval.y + oval.h / 2.0;
            let rx = oval.w / 2.0;
            let ry = oval.h / 2.0;
            paint_patt_covered(rgb, width, height, x, y, w, h, patt, dpi, |px, py| {
                cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255)
            });
        }
    }
    if uses_bg_fill(sp) {
        let cx = oval.x + oval.w / 2.0;
        let cy = oval.y + oval.h / 2.0;
        let rx = oval.w / 2.0;
        let ry = oval.h / 2.0;
        let x0 = oval.x.floor() as i32 - 1;
        let y0 = oval.y.floor() as i32 - 1;
        let x1 = (oval.x + oval.w).ceil() as i32 + 1;
        let y1 = (oval.y + oval.h).ceil() as i32 + 1;
        paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, |px, py| {
            cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255)
        });
    } else {
        fill_ellipse(rgb, width, height, &oval);
    }
    overlay_ellipse_line(pkg, part, sp_pr, rgb, width, height, dpi, &oval, false)?;
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let x0 = oval.x.floor() as i32 - 1;
    let y0 = oval.y.floor() as i32 - 1;
    let x1 = (oval.x + oval.w).ceil() as i32 + 1;
    let y1 = (oval.y + oval.h).ceil() as i32 + 1;
    paint_inner_shadow_if_any(
        rgb,
        width,
        height,
        dpi,
        &effects,
        0.0,
        x0,
        y0,
        x1,
        y1,
        |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
    );
    paint_tx(
        pkg,
        part,
        sp,
        oval.x.round() as i32,
        oval.y.round() as i32,
        oval.w.round() as i32,
        oval.h.round() as i32,
        rgb,
        width,
        height,
        dpi,
    );
    Ok(())
}

fn paint_round(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(mut round) = round_box(pkg, part, sp, sp_pr, chain, dpi)? else {
        return Ok(());
    };
    // PowerPoint 16.0 把圆角矩形的简单不透明亚像素线宽提到一个设备像素。
    if round.stroke.is_some()
        && (0.0..1.0).contains(&round.stroke_f)
        && round.stroke_f > 0.0
        && sp_pr
            .child_by_local("ln")
            .is_some_and(|ln| !ln_needs_styled_polyline(ln))
    {
        round.stroke_f = 1.0;
    }
    // Fancy/dash/compound and thick solid outlines paint via overlay_round_line
    // polyline (official algn=ctr expands outside the path). Clear round.stroke
    // so stroke_round / paint_round_corners do not lay a solid inward ring under it.
    // Clear inward corner_cover/stroke_round when the outline will paint via
    // overlay_round_line polyline (styled, thick, or exact solid integer 1px).
    if sp_pr.child_by_local("ln").is_some_and(|ln| {
        let sw_i = round.stroke_f.round() as i32;
        let exact_int = (round.stroke_f - f64::from(sw_i)).abs() < 1e-6 && sw_i >= 1;
        ln_needs_styled_polyline(ln) || round.stroke_f >= 2.0 || exact_int
    }) {
        round.stroke = None;
        round.stroke_px = 0;
    }
    if round_is_turned(&round) {
        return paint_round_turned(
            pkg, part, sp, sp_pr, rgb, bg, width, height, dpi, &round, &effects,
        );
    }
    if !effects.is_empty() {
        let sampler = shape_fill_sampler(
            pkg,
            part,
            sp_pr,
            f64::from(round.x),
            f64::from(round.y),
            f64::from(round.w),
            f64::from(round.h),
            0.0,
            false,
            false,
            dpi,
        )
        .with_round_outline(f64::from(round.w), f64::from(round.h), round.radius_f);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            &effects,
            0.0,
            f64::from(round.x),
            f64::from(round.y),
            f64::from(round.w),
            f64::from(round.h),
            false,
            false,
            round.x,
            round.y,
            round.x + round.w,
            round.y + round.h,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            &effects,
            round.x,
            round.y,
            round.x + round.w,
            round.y + round.h,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb,
                width,
                height,
                dpi,
                &effects,
                0.0,
                round.x,
                round.y,
                round.x + round.w,
                round.y + round.h,
                |px, py| {
                    if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                        255
                    } else {
                        0
                    }
                },
            );
            paint_tx(
                pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_blip_fill(
            pkg,
            part,
            fill,
            round.x,
            round.y,
            round.w as u32,
            round.h as u32,
            rgb,
            width,
            height,
            dpi,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
        )?;
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_patt_covered(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            patt,
            dpi,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
        );
    }
    let inset = round
        .stroke
        .map(|_| {
            stroke_inset(round.radius_f, round.stroke_f)
                .min(round.w / 2)
                .min(round.h / 2)
        })
        .unwrap_or(0);
    if let Some(color) = round.stroke {
        if inset > 0 {
            paint_round_corners(
                rgb,
                width,
                height,
                round.x,
                round.y,
                round.w,
                round.h,
                round.edge_r,
                round.edge_b,
                inset,
                round.radius_f,
                round.stroke_f,
                round.fill,
                round.grad.as_ref(),
                color,
            );
        }
    }
    if uses_bg_fill(sp) {
        paint_bg_fill(
            rgb,
            bg,
            width,
            height,
            round.x,
            round.y,
            round.x + round.w,
            round.y + round.h,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
        );
    } else if inset == 0
        && fill_round_device(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            round.radius_f,
            round.fill,
            round.grad.as_ref(),
        )
    {
        // 无描边时用 GDI+ 圆角覆盖率铺渐变或纯色。
    } else {
        fill_round(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            round.edge_r,
            round.edge_b,
            round.radius,
            inset,
            round.fill,
            round.grad.as_ref(),
        );
    }
    if let Some(color) = round.stroke {
        stroke_round(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            inset,
            round.stroke_px,
            round.edge_r,
            round.edge_b,
            color,
        );
    }
    overlay_round_line(pkg, part, sp_pr, rgb, width, height, dpi, &round, false)?;
    paint_inner_shadow_if_any(
        rgb,
        width,
        height,
        dpi,
        &effects,
        0.0,
        round.x,
        round.y,
        round.x + round.w,
        round.y + round.h,
        |px, py| {
            if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                255
            } else {
                0
            }
        },
    );
    paint_tx(
        pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
    );
    Ok(())
}

fn paint_ellipse_turned(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    oval: &Oval,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<(), Error> {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let pad = oval.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(oval.x, oval.y, oval.w, oval.h, oval.ang, pad);
    let cover = |px: i32, py: i32| -> u8 {
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cx,
            cy,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
        );
        cover_byte(ellipse_cover_at(lx, ly, cx, cy, rx, ry), 255)
    };
    if !effects.is_empty() {
        let sampler = shape_fill_sampler(
            pkg,
            part,
            sp_pr,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
            dpi,
        )
        .with_ellipse_outline(oval.w, oval.h);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            oval.ang,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            oval.flip_h,
            oval.flip_v,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb, width, height, dpi, effects, oval.ang, x0, y0, x1, y1, cover,
            );
            paint_tx(
                pkg,
                part,
                sp,
                oval.x.round() as i32,
                oval.y.round() as i32,
                oval.w.round() as i32,
                oval.h.round() as i32,
                rgb,
                width,
                height,
                dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_turned_blip(
            pkg,
            part,
            fill,
            rgb,
            width,
            height,
            dpi,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
            x0,
            y0,
            x1,
            y1,
            |lx, ly| cover_byte(ellipse_cover_at(lx, ly, cx, cy, rx, ry), 255),
        )?;
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_turned_patt(
            rgb,
            width,
            height,
            dpi,
            patt,
            oval.x,
            oval.y,
            x0,
            y0,
            x1,
            y1,
            cx,
            cy,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
            |lx, ly| cover_byte(ellipse_cover_at(lx, ly, cx, cy, rx, ry), 255),
        );
    }
    if uses_bg_fill(sp) {
        paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, cover);
    } else {
        fill_ellipse_turned(rgb, width, height, oval);
    }
    overlay_ellipse_line(pkg, part, sp_pr, rgb, width, height, dpi, oval, true)?;
    paint_inner_shadow_if_any(
        rgb, width, height, dpi, effects, oval.ang, x0, y0, x1, y1, cover,
    );
    paint_tx(
        pkg,
        part,
        sp,
        oval.x.round() as i32,
        oval.y.round() as i32,
        oval.w.round() as i32,
        oval.h.round() as i32,
        rgb,
        width,
        height,
        dpi,
    );
    Ok(())
}

fn paint_round_turned(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    round: &Round,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<(), Error> {
    let cx = round.xf + round.wf / 2.0;
    let cy = round.yf + round.hf / 2.0;
    let pad = round.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(round.xf, round.yf, round.wf, round.hf, round.ang, pad);
    let cover = |px: i32, py: i32| -> u8 {
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cx,
            cy,
            round.ang,
            round.flip_h,
            round.flip_v,
        );
        if inside_round_at(
            lx,
            ly,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.radius_f,
        ) {
            255
        } else {
            0
        }
    };
    if !effects.is_empty() {
        let sampler = shape_fill_sampler(
            pkg,
            part,
            sp_pr,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.ang,
            round.flip_h,
            round.flip_v,
            dpi,
        )
        .with_round_outline(round.wf, round.hf, round.radius_f);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            round.ang,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.flip_h,
            round.flip_v,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb, width, height, dpi, effects, round.ang, x0, y0, x1, y1, cover,
            );
            paint_tx(
                pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_turned_blip(
            pkg,
            part,
            fill,
            rgb,
            width,
            height,
            dpi,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.ang,
            round.flip_h,
            round.flip_v,
            x0,
            y0,
            x1,
            y1,
            |lx, ly| {
                if inside_round_at(
                    lx,
                    ly,
                    round.xf,
                    round.yf,
                    round.wf,
                    round.hf,
                    round.radius_f,
                ) {
                    255
                } else {
                    0
                }
            },
        )?;
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_turned_patt(
            rgb,
            width,
            height,
            dpi,
            patt,
            round.xf,
            round.yf,
            x0,
            y0,
            x1,
            y1,
            cx,
            cy,
            round.ang,
            round.flip_h,
            round.flip_v,
            |lx, ly| {
                if inside_round_at(
                    lx,
                    ly,
                    round.xf,
                    round.yf,
                    round.wf,
                    round.hf,
                    round.radius_f,
                ) {
                    255
                } else {
                    0
                }
            },
        );
    }
    if uses_bg_fill(sp) {
        paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, cover);
    } else {
        fill_round_turned(rgb, width, height, round);
    }
    overlay_round_line(pkg, part, sp_pr, rgb, width, height, dpi, round, true)?;
    paint_inner_shadow_if_any(
        rgb, width, height, dpi, effects, round.ang, x0, y0, x1, y1, cover,
    );
    paint_tx(
        pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
    );
    Ok(())
}

fn paint_turned_patt(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    patt: super::pattern_fill::PatternFill,
    origin_x: f64,
    origin_y: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cx: f64,
    cy: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
    cover_at: impl Fn(f64, f64) -> u8,
) {
    let dpi_f = dpi.get();
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let cov = cover_at(lx, ly);
            if cov == 0 {
                continue;
            }
            let dx = (lx - origin_x).floor() as i32;
            let dy = (ly - origin_y).floor() as i32;
            let (color, alpha) = patt.color_alpha_at(dx, dy, dpi_f);
            blend_pattern(rgb, width, height, px, py, color, alpha, cov);
        }
    }
}

fn paint_turned_blip(
    pkg: &Package,
    part: &str,
    fill: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover_at: impl Fn(f64, f64) -> u8,
) -> Result<(), Error> {
    if box_w <= 0.0 || box_h <= 0.0 {
        return Ok(());
    }
    let Some(prepared) = prepare_blip_fill(pkg, part, fill, box_x, box_y, box_w, box_h, dpi)?
    else {
        return Ok(());
    };
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let cov = cover_at(lx, ly);
            if cov == 0 {
                continue;
            }
            let Some((color, alpha)) = sample_prepared_blip(&prepared, lx, ly) else {
                continue;
            };
            blend(
                rgb,
                width,
                height,
                px,
                py,
                color,
                cover_byte(1.0, alpha).min(cov),
            );
        }
    }
    Ok(())
}

struct Oval {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fill: RgbaFill,
    grad: Option<LinearGrad>,
    stroke: Option<[u8; 3]>,
    /// 描边宽度，单位是像素。12700 EMU 是 1.333。
    stroke_f: f64,
    /// `a:ln algn="in"` keeps the stroke inside the ellipse path.
    align_in: bool,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
}

struct Round {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: RgbaFill,
    grad: Option<LinearGrad>,
    radius: i32,
    /// 圆角半径，单位是像素，保留 EMU 的小数。
    radius_f: f64,
    stroke: Option<[u8; 3]>,
    stroke_px: i32,
    /// 描边宽度，单位是像素，不四舍五入。12700 EMU 是 1.333。
    stroke_f: f64,
    /// Official `a:ln algn="in"` keeps the outer stroke edge on the path.
    align_in: bool,
    edge_r: i32,
    edge_b: i32,
    xf: f64,
    yf: f64,
    wf: f64,
    hf: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
}

fn oval_box(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Result<Option<Oval>, Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(None);
    };
    let (ex, ey, ecx, ecy) = map_box(xfrm, chain);
    let (w, h) = (emu_f(ecx, dpi), emu_f(ecy, dpi));
    if w <= 0.0 || h <= 0.0 || emu_px(ecx, dpi) <= 0 || emu_px(ecy, dpi) <= 0 {
        return Ok(None);
    }
    let (fill, grad) = shape_paint(pkg, part, sp_pr, Some(sp))?;
    Ok(Some(Oval {
        x: emu_f(ex, dpi),
        y: emu_f(ey, dpi),
        w,
        h,
        fill,
        grad,
        stroke: stroke_color(sp_pr)?,
        stroke_f: stroke_width_f(sp_pr, dpi),
        align_in: sp_pr
            .child_by_local("ln")
            .and_then(|ln| ln.attr("algn"))
            == Some("in"),
        ang: rot_radians(xfrm.attr("rot"))?,
        flip_h: crate::xml::attr_is_true(xfrm, "flipH"),
        flip_v: crate::xml::attr_is_true(xfrm, "flipV"),
    }))
}

fn round_box(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Result<Option<Round>, Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(None);
    };
    let (ex, ey, ecx, ecy) = map_box(xfrm, chain);
    let (x, y, w, h) = (
        emu_px(ex, dpi),
        emu_px(ey, dpi),
        emu_px(ecx, dpi),
        emu_px(ecy, dpi),
    );
    if w <= 0 || h <= 0 {
        return Ok(None);
    }
    let (fill, grad) = shape_paint(pkg, part, sp_pr, Some(sp))?;
    Ok(Some(Round {
        x,
        y,
        w,
        h,
        fill,
        grad,
        radius: round_radius(sp_pr, w, h),
        radius_f: round_radius_f(sp_pr, emu_f(ecx, dpi), emu_f(ecy, dpi)),
        stroke: stroke_color(sp_pr)?,
        stroke_px: stroke_px(sp_pr, dpi),
        stroke_f: stroke_width_f(sp_pr, dpi),
        align_in: sp_pr
            .child_by_local("ln")
            .and_then(|ln| ln.attr("algn"))
            == Some("in"),
        edge_r: emu_px(ex.saturating_add(ecx), dpi),
        edge_b: emu_px(ey.saturating_add(ecy), dpi),
        xf: emu_f(ex, dpi),
        yf: emu_f(ey, dpi),
        wf: emu_f(ecx, dpi),
        hf: emu_f(ecy, dpi),
        ang: rot_radians(xfrm.attr("rot"))?,
        flip_h: crate::xml::attr_is_true(xfrm, "flipH"),
        flip_v: crate::xml::attr_is_true(xfrm, "flipV"),
    }))
}

fn rotated(sp_pr: &Element) -> bool {
    sp_pr
        .child_by_local("xfrm")
        .and_then(|xfrm| xfrm.attr("rot"))
        .is_some_and(|raw| raw.parse::<i64>().ok().unwrap_or(1) != 0)
}

#[derive(Clone, Copy)]
struct RgbaFill {
    color: [u8; 3],
    alpha: u8,
    on: bool,
}

fn empty_fill() -> RgbaFill {
    RgbaFill {
        color: [0, 0, 0],
        alpha: 0,
        on: false,
    }
}

