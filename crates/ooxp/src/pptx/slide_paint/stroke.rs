fn connector_box(
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    stroke_f: f64,
    dpi: RenderDpi,
) -> (f64, f64, f64, f64) {
    let x0 = emu_f(x, dpi);
    let y0 = emu_f(y, dpi);
    let x1 = emu_f(x + cx, dpi);
    let y1 = emu_f(y + cy, dpi);
    let min_d = stroke_f.max(1.0);
    (
        x0.min(x1),
        y0.min(y1),
        (x1 - x0).abs().max(min_d),
        (y1 - y0).abs().max(min_d),
    )
}

fn paint_stroke_with_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
    stroke_color: [u8; 3],
    mut paint_stroke: impl FnMut(&mut [u8], [u8; 3]) -> Result<(), Error>,
) -> Result<(), Error> {
    if effects.is_empty() {
        return paint_stroke(rgb, stroke_color);
    }
    let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
    paint_stroke(&mut mask, [255, 255, 255])?;
    let bounds = rgb_mask_bounds(&mask, width, height);
    if let Some((x0, y0, x1, y1)) = bounds {
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            shape_rot,
            box_x,
            box_y,
            box_w,
            box_h,
            flip_h,
            flip_v,
            x0,
            y0,
            x1,
            y1,
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
            |px, py| (stroke_color, rgb_mask_cover(&mask, width, height, px, py)),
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
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
            |px, py| (stroke_color, rgb_mask_cover(&mask, width, height, px, py)),
        )? {
            if let Some(inner) = effects.inner_shadow.as_ref() {
                super::outer_shadow::paint_inner_shadow(
                    rgb,
                    width,
                    height,
                    dpi,
                    inner,
                    shape_rot,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                );
            }
            return Ok(());
        }
    }
    paint_stroke(rgb, stroke_color)?;
    if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
        super::outer_shadow::paint_inner_shadow(
            rgb,
            width,
            height,
            dpi,
            inner,
            shape_rot,
            x0,
            y0,
            x1,
            y1,
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
        );
    }
    Ok(())
}

fn paint_connector_stroke(
    pkg: &Package,
    part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
    stroke: ConnectorStroke,
    sp_pr: &Element,
    mut paint_stroke: impl FnMut(&mut [u8], [u8; 3]) -> Result<(), Error>,
) -> Result<(), Error> {
    let three = super::shape3d::Shape3D::parse(sp_pr, dpi);
    let need_3d = three
        .as_ref()
        .is_some_and(|t| t.has_visible_extrusion() || t.has_bevel() || t.has_bevel_b());
    let mut three_mask = None;
    if need_3d {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        if let (Some(three), Some((x0, y0, x1, y1))) =
            (three.as_ref(), rgb_mask_bounds(&mask, width, height))
        {
            if three.projects_mesh() {
                super::shape3d::paint_projected_mesh(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    Some(stroke.color),
                );
                return Ok(());
            }
            if three.has_visible_extrusion() {
                super::shape3d::paint_extrusion(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    Some(stroke.color),
                );
            }
        }
        three_mask = Some(mask);
    }
    let ln = sp_pr.child_by_local("ln");
    let patt = ln
        .and_then(|ln| ln.child_by_local("pattFill"))
        .map(|fill| parse_patt_fill(pkg, part, fill))
        .transpose()?;
    let blip = ln.and_then(|ln| ln.child_by_local("blipFill"));
    if let Some(grad) = stroke.grad {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        let bounds = rgb_mask_bounds(&mask, width, height);
        if !effects.is_empty() {
            if let Some((x0, y0, x1, y1)) = bounds {
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    flip_h,
                    flip_v,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    |px, py| (stroke.color, rgb_mask_cover(&mask, width, height, px, py)),
                );
            }
        }
        apply_gradient_stroke_mask(rgb, width, height, &mask, &grad, box_x, box_y, box_w, box_h);
        if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
            super::outer_shadow::paint_inner_shadow(
                rgb,
                width,
                height,
                dpi,
                inner,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| rgb_mask_cover(&mask, width, height, px, py),
            );
        }
    } else if let Some(patt) = patt {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        let bounds = rgb_mask_bounds(&mask, width, height);
        if !effects.is_empty() {
            if let Some((x0, y0, x1, y1)) = bounds {
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    flip_h,
                    flip_v,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    |px, py| (stroke.color, rgb_mask_cover(&mask, width, height, px, py)),
                );
            }
        }
        apply_patt_stroke_mask(rgb, width, height, &mask, patt, dpi, box_x, box_y);
        if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
            super::outer_shadow::paint_inner_shadow(
                rgb,
                width,
                height,
                dpi,
                inner,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| rgb_mask_cover(&mask, width, height, px, py),
            );
        }
    } else if let Some(fill) = blip {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        let bounds = rgb_mask_bounds(&mask, width, height);
        if !effects.is_empty() {
            if let Some((x0, y0, x1, y1)) = bounds {
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    flip_h,
                    flip_v,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    |px, py| (stroke.color, rgb_mask_cover(&mask, width, height, px, py)),
                );
            }
        }
        let dx = box_x.round() as i32;
        let dy = box_y.round() as i32;
        let dw = box_w.round().max(1.0) as u32;
        let dh = box_h.round().max(1.0) as u32;
        paint_blip_fill(
            pkg,
            part,
            fill,
            dx,
            dy,
            dw,
            dh,
            rgb,
            width,
            height,
            dpi,
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
        )?;
        if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
            super::outer_shadow::paint_inner_shadow(
                rgb,
                width,
                height,
                dpi,
                inner,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| rgb_mask_cover(&mask, width, height, px, py),
            );
        }
    } else {
        paint_stroke_with_effects(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            shape_rot,
            box_x,
            box_y,
            box_w,
            box_h,
            flip_h,
            flip_v,
            stroke.color,
            paint_stroke,
        )?;
    }
    if let (Some(three), Some(mask)) = (three.as_ref(), three_mask.as_ref()) {
        if let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) {
            let cover = |px, py| rgb_mask_cover(mask, width, height, px, py);
            super::shape3d::paint_material_face(rgb, width, height, three, x0, y0, x1, y1, cover);
            if three.has_bevel() {
                super::shape3d::paint_bevel(rgb, width, height, three, x0, y0, x1, y1, cover);
            }
            if three.has_bevel_b() && three.has_visible_extrusion() {
                super::shape3d::paint_bevel_back(rgb, width, height, three, x0, y0, x1, y1, cover);
            }
        }
    }
    Ok(())
}

fn apply_gradient_stroke_mask(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    grad: &LinearGrad,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) {
    let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) else {
        return;
    };
    let bx = box_x.round() as i32;
    let by = box_y.round() as i32;
    let bw = box_w.round().max(1.0) as i32;
    let bh = box_h.round().max(1.0) as i32;
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = rgb_mask_cover(mask, width, height, x, y);
            if cov == 0 {
                continue;
            }
            let (color, alpha) = grad_at_px(grad, x, y, bx, by, bw, bh);
            if alpha == 0 {
                continue;
            }
            let cov = ((u16::from(cov) * u16::from(alpha)) / 255) as u8;
            blend(rgb, width, height, x, y, color, cov);
        }
    }
}

fn apply_patt_stroke_mask(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
    box_x: f64,
    box_y: f64,
) {
    let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) else {
        return;
    };
    let bx = box_x.round() as i32;
    let by = box_y.round() as i32;
    let dpi_f = dpi.get();
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = rgb_mask_cover(mask, width, height, x, y);
            if cov == 0 {
                continue;
            }
            let (color, alpha) = patt.color_alpha_at(x - bx, y - by, dpi_f);
            blend_pattern(rgb, width, height, x, y, color, alpha, cov);
        }
    }
}

fn paint_cxn(
    pkg: &Package,
    part: &str,
    cxn: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(sp_pr) = cxn.child_by_local("spPr") else {
        return Ok(());
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    match prst {
        "line" | "lineInv" | "straightConnector1" => {
            paint_line(pkg, part, cxn, sp_pr, chain, rgb, width, height, dpi)
        }
        "bentConnector2" | "bentConnector3" | "bentConnector4" | "bentConnector5" => {
            paint_elbow(pkg, part, cxn, sp_pr, chain, rgb, width, height, dpi)
        }
        "curvedConnector2" | "curvedConnector3" | "curvedConnector4" | "curvedConnector5" => {
            paint_curve(pkg, part, cxn, sp_pr, chain, rgb, width, height, dpi)
        }
        _ => Err(unsupported()),
    }
}

/// 水平、垂直或角到角的直线 / 直连接线。直角折线见 `paint_elbow`。弯曲连接符见 `paint_curve`。
/// 1 / 2 像素不透明平头实线仍走原来的对齐路径；虚线、箭头、圆头或方头、复合线和其它宽度走近似路径。
fn paint_line(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    // lineInv 是 line 沿竖直方向对调端点：从左下到右上。
    let inv = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        == Some("lineInv");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV") ^ inv;
    let (lx, ly, lcx, lcy) = xfrm_box(xfrm);
    let ang = rot_radians(xfrm.attr("rot"))?;
    let mapped = if let Some((x, y, cx, cy)) = turned_box(lx, ly, lcx, lcy, xfrm.attr("rot")) {
        Some(super::layout_check::map_emu(x, y, cx, cy, chain))
    } else {
        None
    };
    let (x, y, cx, cy) =
        mapped.unwrap_or_else(|| super::layout_check::map_emu(lx, ly, lcx, lcy, chain));
    if cx == 0 && cy == 0 {
        return Err(unsupported());
    }
    let stroke = connector_stroke(pkg, part, sp, sp_pr, dpi)?;
    let stroke_f = stroke.width;
    if stroke_f <= 0.0 {
        return Err(unsupported());
    }
    let style = parse_line_style(sp_pr, stroke_f)?;
    let sw = stroke_f.round().max(0.0) as i32;
    let ang = if mapped.is_some() { 0.0 } else { ang };
    if style.exact_solid() && (sw == 1 || sw == 2) && mapped.is_some() {
        if cx != 0 && cy != 0 {
            let x0 = emu_px(if flip_h { x + cx } else { x }, dpi);
            let y0 = emu_px(if flip_v { y + cy } else { y }, dpi);
            let x1 = emu_px(if flip_h { x } else { x + cx }, dpi);
            let y1 = emu_px(if flip_v { y } else { y + cy }, dpi);
            if x0 == x1 && y0 == y1 {
                return Err(unsupported());
            }
        } else if cy != 0 {
            let y0 = emu_px(y, dpi);
            let y1 = emu_px(y + cy, dpi);
            if sw == 1 && y0 == y1 {
                return Err(unsupported());
            }
        }
    } else {
        let p0 = (
            emu_f(if flip_h { x + cx } else { x }, dpi),
            emu_f(if flip_v { y + cy } else { y }, dpi),
        );
        let p1 = (
            emu_f(if flip_h { x } else { x + cx }, dpi),
            emu_f(if flip_v { y } else { y + cy }, dpi),
        );
        let mid = (
            (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
            (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
        );
        let p0 = rotate_about(p0.0, p0.1, mid.0, mid.1, ang);
        let p1 = rotate_about(p1.0, p1.1, mid.0, mid.1, ang);
        if (p0.0 - p1.0).hypot(p0.1 - p1.1) <= 1e-9 {
            return Err(unsupported());
        }
    }
    let (box_x, box_y, box_w, box_h) = connector_box(x, y, cx, cy, stroke_f, dpi);
    paint_connector_stroke(
        pkg,
        part,
        rgb,
        width,
        height,
        dpi,
        &effects,
        ang,
        box_x,
        box_y,
        box_w,
        box_h,
        flip_h,
        flip_v,
        stroke,
        sp_pr,
        |rgb, color| {
            if style.exact_solid() && (sw == 1 || sw == 2) && mapped.is_some() {
                if cx == 0 || cy == 0 {
                    if cy == 0 {
                        paint_h_line(
                            rgb,
                            width,
                            height,
                            emu_px(x, dpi),
                            emu_px(x + cx, dpi),
                            emu_px(y, dpi),
                            sw,
                            color,
                        );
                        return Ok(());
                    }
                    let y0 = emu_px(y, dpi);
                    let y1 = emu_px(y + cy, dpi);
                    paint_v_line(rgb, width, height, emu_px(x, dpi), y0, y1, sw, color);
                    return Ok(());
                }
                let x0 = emu_px(if flip_h { x + cx } else { x }, dpi);
                let y0 = emu_px(if flip_v { y + cy } else { y }, dpi);
                let x1 = emu_px(if flip_h { x } else { x + cx }, dpi);
                let y1 = emu_px(if flip_v { y } else { y + cy }, dpi);
                if !paint_diag_line(rgb, width, height, x0, y0, x1, y1, sw, color) {
                    return Err(unsupported());
                }
                return Ok(());
            }
            let p0 = (
                emu_f(if flip_h { x + cx } else { x }, dpi),
                emu_f(if flip_v { y + cy } else { y }, dpi),
            );
            let p1 = (
                emu_f(if flip_h { x } else { x + cx }, dpi),
                emu_f(if flip_v { y } else { y + cy }, dpi),
            );
            let mid = (
                (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
                (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
            );
            let p0 = rotate_about(p0.0, p0.1, mid.0, mid.1, ang);
            let p1 = rotate_about(p1.0, p1.1, mid.0, mid.1, ang);
            paint_styled_polyline(rgb, width, height, &[p0, p1], stroke_f, &style, color);
            Ok(())
        },
    )
}

/// 直线上的复合线：缺省或 `sng` 当单线；其它常见复合线画平行细线。
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineCompound {
    Sng,
    Dbl,
    ThickThin,
    ThinThick,
    Tri,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineCapKind {
    Flat,
    Round,
    Square,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineEndKind {
    Triangle,
    Arrow,
    Stealth,
    Diamond,
    Oval,
}

#[derive(Clone, Copy)]
struct LineEndStyle {
    kind: LineEndKind,
    width_mul: f64,
    len_mul: f64,
}

#[derive(Clone)]
struct LineStyle {
    cap: LineCapKind,
    compound: LineCompound,
    dash: Option<Vec<f64>>,
    head: Option<LineEndStyle>,
    tail: Option<LineEndStyle>,
}

impl LineStyle {
    fn exact_solid(&self) -> bool {
        self.cap == LineCapKind::Flat
            && self.compound == LineCompound::Sng
            && self.dash.is_none()
            && self.head.is_none()
            && self.tail.is_none()
    }
}

/// 非单线复合、箭头、非平头线帽或非实线虚线走 styled 折线；未知 token 仍失败。`cmpd="sng"` 实线按单线画。
fn reject_fancy_line(sp_pr: &Element) -> Result<(), Error> {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return Ok(());
    };
    if ln.attr("cap").is_some_and(|cap| cap != "flat") {
        return Err(unsupported());
    }
    if ln.attr("cmpd").is_some_and(|cmpd| cmpd != "sng") {
        return Err(unsupported());
    }
    if let Some(dash) = ln.child_by_local("prstDash") {
        if dash.attr("val").is_some_and(|val| val != "solid") {
            return Err(unsupported());
        }
    }
    if ln.child_by_local("custDash").is_some()
        || ln.child_by_local("headEnd").is_some()
        || ln.child_by_local("tailEnd").is_some()
    {
        return Err(unsupported());
    }
    Ok(())
}

fn parse_line_style(sp_pr: &Element, stroke_f: f64) -> Result<LineStyle, Error> {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return Ok(LineStyle {
            cap: LineCapKind::Flat,
            compound: LineCompound::Sng,
            dash: None,
            head: None,
            tail: None,
        });
    };
    parse_line_style_from_ln(ln, stroke_f)
}

fn parse_line_style_from_ln(ln: &Element, stroke_f: f64) -> Result<LineStyle, Error> {
    let cap = match ln.attr("cap").unwrap_or("flat") {
        "flat" => LineCapKind::Flat,
        "rnd" => LineCapKind::Round,
        "sq" => LineCapKind::Square,
        _ => return Err(unsupported()),
    };
    let compound = match ln.attr("cmpd").unwrap_or("sng") {
        "sng" => LineCompound::Sng,
        "dbl" => LineCompound::Dbl,
        "thickThin" => LineCompound::ThickThin,
        "thinThick" => LineCompound::ThinThick,
        "tri" => LineCompound::Tri,
        _ => return Err(unsupported()),
    };
    if ln.child_by_local("prstDash").is_some() && ln.child_by_local("custDash").is_some() {
        return Err(unsupported());
    }
    let dash = if let Some(cust) = ln.child_by_local("custDash") {
        Some(cust_dash_pattern(cust, stroke_f)?)
    } else if let Some(dash) = ln.child_by_local("prstDash") {
        preset_dash_pattern(dash.attr("val").unwrap_or("solid"), stroke_f)?
    } else {
        None
    };
    Ok(LineStyle {
        cap,
        compound,
        dash,
        head: parse_line_end(ln.child_by_local("headEnd"))?,
        tail: parse_line_end(ln.child_by_local("tailEnd"))?,
    })
}

/// Compound lines, arrow ends, non-flat caps, and non-solid dashes need the
/// styled polyline path. Solid flat single strokes keep the existing simple path.
fn ln_needs_styled_polyline(ln: &Element) -> bool {
    ln.attr("cmpd").is_some_and(|cmpd| cmpd != "sng")
        || ln.child_by_local("headEnd").is_some()
        || ln.child_by_local("tailEnd").is_some()
        || ln.attr("cap").is_some_and(|cap| cap != "flat")
        || ln.child_by_local("custDash").is_some()
        || ln
            .child_by_local("prstDash")
            .and_then(|d| d.attr("val"))
            .is_some_and(|val| val != "solid")
}

fn rect_outline_pts(x: i32, y: i32, w: i32, h: i32) -> Vec<(f64, f64)> {
    let x0 = f64::from(x);
    let y0 = f64::from(y);
    let x1 = f64::from(x + w);
    let y1 = f64::from(y + h);
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]
}

/// Official `a:ln algn="in"` puts the outer stroke edge on the path (centerline
/// inset by half the stroke). `algn="ctr"` (default) keeps the stroke centered.
fn ln_align_inset_px(ln: Option<&Element>, stroke_f: f64) -> f64 {
    if stroke_f <= 0.0 {
        return 0.0;
    }
    match ln.and_then(|el| el.attr("algn")) {
        Some("in") => stroke_f * 0.5,
        _ => 0.0,
    }
}

fn inset_rect_xywh(x: i32, y: i32, w: i32, h: i32, inset: f64) -> Option<(i32, i32, i32, i32)> {
    if inset <= 0.0 {
        return Some((x, y, w, h));
    }
    let d = inset.round().max(0.0) as i32;
    if w <= 2 * d || h <= 2 * d {
        return None;
    }
    Some((x + d, y + d, w - 2 * d, h - 2 * d))
}

/// Inset a closed convex polyline by `inset` px (positive = inward). First point
/// must equal last. Non-convex or degenerate rings fall back to the input.
fn inset_closed_polyline(pts: &[(f64, f64)], inset: f64) -> Vec<(f64, f64)> {
    if inset <= 0.0 || pts.len() < 4 {
        return pts.to_vec();
    }
    let n = pts.len() - 1;
    if pts[0] != pts[n] {
        return pts.to_vec();
    }
    // Edge directions and inward normals (assuming CCW; flip if CW).
    let mut area = 0.0;
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[i + 1];
        area += x0 * y1 - x1 * y0;
    }
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut edges = Vec::with_capacity(n);
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[i + 1];
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 1e-9 {
            return pts.to_vec();
        }
        // inward normal
        let nx = sign * (-dy) / len;
        let ny = sign * dx / len;
        edges.push((x0 + nx * inset, y0 + ny * inset, x1 + nx * inset, y1 + ny * inset));
    }
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let (ax0, ay0, ax1, ay1) = edges[i];
        let (bx0, by0, bx1, by1) = edges[(i + 1) % n];
        let det = (ax1 - ax0) * (by1 - by0) - (ay1 - ay0) * (bx1 - bx0);
        if det.abs() <= 1e-9 {
            return pts.to_vec();
        }
        let t = ((bx0 - ax0) * (by1 - by0) - (by0 - ay0) * (bx1 - bx0)) / det;
        out.push((ax0 + t * (ax1 - ax0), ay0 + t * (ay1 - ay0)));
    }
    if let Some(first) = out.first().copied() {
        out.push(first);
    }
    out
}

/// 已知复合线或线端走已有折线栅格路径。未知 token 省略描边，不整页失败。
/// 闭合路径上官方不画 headEnd/tailEnd，这里也不发明。
fn paint_styled_ln_polylines(
    ln: &Element,
    color: [u8; 3],
    stroke_f: f64,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    lines: &[&[(f64, f64)]],
) -> bool {
    if stroke_f <= 0.0 || !ln_needs_styled_polyline(ln) {
        return false;
    }
    let Ok(style) = parse_line_style_from_ln(ln, stroke_f) else {
        return false;
    };
    let mut any = false;
    for line in lines {
        if line.len() < 2 {
            continue;
        }
        let closed = line.first() == line.last();
        let mut run = style.clone();
        if closed {
            run.head = None;
            run.tail = None;
        }
        paint_styled_polyline(rgb, width, height, line, stroke_f, &run, color);
        any = true;
    }
    any
}

fn paint_styled_shape_polylines(
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    lines: &[&[(f64, f64)]],
) -> bool {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return false;
    };
    let Ok(Some(color)) = stroke_color(sp_pr) else {
        return false;
    };
    let stroke_f = stroke_width_f(sp_pr, dpi);
    let inset = ln_align_inset_px(Some(ln), stroke_f);
    if inset > 0.0 {
        let adjusted: Vec<Vec<(f64, f64)>> = lines
            .iter()
            .map(|line| {
                if line.len() >= 4 && line.first() == line.last() {
                    inset_closed_polyline(line, inset)
                } else {
                    line.to_vec()
                }
            })
            .collect();
        let refs: Vec<&[(f64, f64)]> = adjusted.iter().map(|v| v.as_slice()).collect();
        return paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, &refs);
    }
    paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, lines)
}

fn preset_dash_pattern(name: &str, width: f64) -> Result<Option<Vec<f64>>, Error> {
    let pairs: &[(f64, f64)] = match name {
        "solid" => return Ok(None),
        "dash" => &[(4.0, 3.0)],
        "dashDot" => &[(4.0, 3.0), (1.0, 3.0)],
        "dot" => &[(1.0, 3.0)],
        "lgDash" => &[(8.0, 3.0)],
        "lgDashDot" => &[(8.0, 3.0), (1.0, 3.0)],
        "lgDashDotDot" => &[(8.0, 3.0), (1.0, 3.0), (1.0, 3.0)],
        "sysDash" => &[(3.0, 1.0)],
        "sysDot" => &[(1.0, 1.0)],
        "sysDashDot" => &[(3.0, 1.0), (1.0, 1.0)],
        "sysDashDotDot" => &[(3.0, 1.0), (1.0, 1.0), (1.0, 1.0)],
        _ => return Err(unsupported()),
    };
    if width <= 0.0 {
        return Err(unsupported());
    }
    Ok(Some(
        pairs
            .iter()
            .flat_map(|(on, off)| [*on * width, *off * width])
            .collect(),
    ))
}

fn cust_dash_pattern(cust: &Element, width: f64) -> Result<Vec<f64>, Error> {
    if width <= 0.0 {
        return Err(unsupported());
    }
    let mut out = Vec::new();
    for ds in cust.element_children() {
        if ds.local_name() != "ds" {
            return Err(unsupported());
        }
        let d = percent_emu(ds.attr("d").ok_or_else(unsupported)?)?;
        let sp = percent_emu(ds.attr("sp").ok_or_else(unsupported)?)?;
        out.push(d * width);
        out.push(sp * width);
    }
    if out.is_empty() || out.len() > 64 {
        return Err(unsupported());
    }
    Ok(out)
}

fn percent_emu(raw: &str) -> Result<f64, Error> {
    let n: f64 = raw.parse().map_err(|_| unsupported())?;
    if !n.is_finite() || n < 0.0 || n > 10_000_000.0 {
        return Err(unsupported());
    }
    Ok(n / 100_000.0)
}

fn parse_line_end(el: Option<&Element>) -> Result<Option<LineEndStyle>, Error> {
    let Some(el) = el else {
        return Ok(None);
    };
    let kind = match el.attr("type").unwrap_or("none") {
        "none" => return Ok(None),
        "triangle" => LineEndKind::Triangle,
        "arrow" => LineEndKind::Arrow,
        "stealth" => LineEndKind::Stealth,
        "diamond" => LineEndKind::Diamond,
        "oval" => LineEndKind::Oval,
        _ => return Err(unsupported()),
    };
    Ok(Some(LineEndStyle {
        kind,
        width_mul: end_mul(el.attr("w").unwrap_or("med"))?,
        len_mul: end_mul(el.attr("len").unwrap_or("med"))?,
    }))
}

fn end_mul(raw: &str) -> Result<f64, Error> {
    match raw {
        "sm" => Ok(2.0),
        "med" => Ok(3.0),
        "lg" => Ok(5.0),
        _ => Err(unsupported()),
    }
}

fn rot_radians(rot: Option<&str>) -> Result<f64, Error> {
    let Some(raw) = rot else {
        return Ok(0.0);
    };
    let n: i64 = raw.parse().map_err(|_| unsupported())?;
    let wrapped = n.rem_euclid(FULL_TURN);
    if wrapped == 0 {
        return Ok(0.0);
    }
    Ok(wrapped as f64 * std::f64::consts::PI / 10_800_000.0)
}

fn rotate_about(px: f64, py: f64, cx: f64, cy: f64, ang: f64) -> (f64, f64) {
    if ang == 0.0 {
        return (px, py);
    }
    let (sin, cos) = ang.sin_cos();
    let dx = px - cx;
    let dy = py - cy;
    (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
}

/// 画布坐标回到未旋转、未翻转的局部框。先逆旋转再取消翻转。
fn world_to_local(
    x: f64,
    y: f64,
    cx: f64,
    cy: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> (f64, f64) {
    let (mut x, mut y) = rotate_about(x, y, cx, cy, -ang);
    if flip_h {
        x = 2.0 * cx - x;
    }
    if flip_v {
        y = 2.0 * cy - y;
    }
    (x, y)
}

/// 旋转后外接框，含 `pad` 像素边距。翻转不改变外接框。
fn turned_aabb(x: f64, y: f64, w: f64, h: f64, ang: f64, pad: f64) -> (i32, i32, i32, i32) {
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let pts = [
        rotate_about(x, y, cx, cy, ang),
        rotate_about(x + w, y, cx, cy, ang),
        rotate_about(x + w, y + h, cx, cy, ang),
        rotate_about(x, y + h, cx, cy, ang),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (px, py) in pts {
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    (
        (min_x - pad).floor() as i32,
        (min_y - pad).floor() as i32,
        (max_x + pad).ceil() as i32,
        (max_y + pad).ceil() as i32,
    )
}

fn ellipse_cover_at(lx: f64, ly: f64, cx: f64, cy: f64, rx: f64, ry: f64) -> f64 {
    if rx <= 0.0 || ry <= 0.0 {
        return 0.0;
    }
    let nx = (lx - cx) / rx;
    let ny = (ly - cy) / ry;
    let unit = (nx * nx + ny * ny).sqrt();
    (0.5 - (unit - 1.0) * rx.min(ry)).clamp(0.0, 1.0)
}

fn inside_round_at(lx: f64, ly: f64, x: f64, y: f64, w: f64, h: f64, radius: f64) -> bool {
    if lx < x || ly < y || lx >= x + w || ly >= y + h {
        return false;
    }
    let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        return true;
    }
    let (cx, cy) = if lx < x + r && ly < y + r {
        (x + r, y + r)
    } else if lx >= x + w - r && ly < y + r {
        (x + w - r, y + r)
    } else if lx < x + r && ly >= y + h - r {
        (x + r, y + h - r)
    } else if lx >= x + w - r && ly >= y + h - r {
        (x + w - r, y + h - r)
    } else {
        return true;
    };
    let dx = lx - cx;
    let dy = ly - cy;
    dx * dx + dy * dy <= r * r
}

fn rotate_pts(pts: &[(f32, f32)], cx: f64, cy: f64, ang: f64) -> Vec<(f32, f32)> {
    if ang == 0.0 {
        return pts.to_vec();
    }
    pts.iter()
        .map(|(x, y)| {
            let (nx, ny) = rotate_about(*x as f64, *y as f64, cx, cy, ang);
            (nx as f32, ny as f32)
        })
        .collect()
}

fn compound_stripes(kind: LineCompound, width: f64) -> Vec<(f64, f64)> {
    match kind {
        LineCompound::Sng => vec![(0.0, width)],
        LineCompound::Dbl => {
            let s = width / 3.0;
            vec![(-width / 3.0, s), (width / 3.0, s)]
        }
        LineCompound::ThickThin => {
            vec![(-0.375 * width, 0.25 * width), (0.25 * width, 0.5 * width)]
        }
        LineCompound::ThinThick => {
            vec![(-0.25 * width, 0.5 * width), (0.375 * width, 0.25 * width)]
        }
        LineCompound::Tri => {
            let s = width / 5.0;
            vec![(-0.4 * width, s), (0.0, s), (0.4 * width, s)]
        }
    }
}

const LINE_MITER_LIMIT: f64 = 8.0;

fn polyline_closed(pts: &[(f64, f64)]) -> bool {
    pts.len() >= 3
        && (pts[0].0 - pts[pts.len() - 1].0).hypot(pts[0].1 - pts[pts.len() - 1].1) <= 1e-9
}

fn dir_unit(from: (f64, f64), to: (f64, f64)) -> Option<(f64, f64)> {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        None
    } else {
        Some((dx / len, dy / len))
    }
}

fn cw_normal(dir: (f64, f64)) -> (f64, f64) {
    (dir.1, -dir.0)
}

fn offset_vertex(
    prev: Option<(f64, f64)>,
    curr: (f64, f64),
    next: Option<(f64, f64)>,
    offset: f64,
) -> (f64, f64) {
    let n_in = prev.and_then(|p| dir_unit(p, curr)).map(cw_normal);
    let n_out = next.and_then(|p| dir_unit(curr, p)).map(cw_normal);
    match (n_in, n_out) {
        (None, None) => curr,
        (Some(n), None) | (None, Some(n)) => (curr.0 + n.0 * offset, curr.1 + n.1 * offset),
        (Some(n_in), Some(n_out)) => {
            let den = 1.0 + n_in.0 * n_out.0 + n_in.1 * n_out.1;
            if den.abs() <= 1e-6 {
                return (curr.0 + n_out.0 * offset, curr.1 + n_out.1 * offset);
            }
            let mut mx = (n_in.0 + n_out.0) / den;
            let mut my = (n_in.1 + n_out.1) / den;
            let mlen = (mx * mx + my * my).sqrt();
            if mlen > LINE_MITER_LIMIT {
                let s = LINE_MITER_LIMIT / mlen;
                mx *= s;
                my *= s;
            }
            (curr.0 + mx * offset, curr.1 + my * offset)
        }
    }
}

/// 按相邻边法线求交得到尖角偏移。只用法线推每个顶点会让矩形复合线变成斜轨。
fn offset_polyline(pts: &[(f64, f64)], offset: f64) -> Vec<(f64, f64)> {
    if offset == 0.0 || pts.len() < 2 {
        return pts.to_vec();
    }
    let closed = polyline_closed(pts);
    let end = if closed { pts.len() - 1 } else { pts.len() };
    let work = &pts[..end];
    if work.len() < 2 {
        return pts.to_vec();
    }
    let n = work.len();
    let mut out = Vec::with_capacity(pts.len());
    for i in 0..n {
        let curr = work[i];
        let prev = if i > 0 {
            Some(work[i - 1])
        } else if closed {
            Some(work[n - 1])
        } else {
            None
        };
        let next = if i + 1 < n {
            Some(work[i + 1])
        } else if closed {
            Some(work[0])
        } else {
            None
        };
        out.push(offset_vertex(prev, curr, next, offset));
    }
    if closed {
        out.push(out[0]);
    }
    out
}

fn fill_stroke_miter(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    prev: (f64, f64),
    curr: (f64, f64),
    next: (f64, f64),
    half: f64,
    color: [u8; 3],
) {
    if half <= 0.0 {
        return;
    }
    let Some(d_in) = dir_unit(prev, curr) else {
        return;
    };
    let Some(d_out) = dir_unit(curr, next) else {
        return;
    };
    let n_in = cw_normal(d_in);
    let n_out = cw_normal(d_out);
    let den = 1.0 + n_in.0 * n_out.0 + n_in.1 * n_out.1;
    if den.abs() <= 1e-6 {
        return;
    }
    let mx = (n_in.0 + n_out.0) / den;
    let my = (n_in.1 + n_out.1) / den;
    if (mx * mx + my * my).sqrt() > LINE_MITER_LIMIT {
        return;
    }
    let a = (curr.0 + n_in.0 * half, curr.1 + n_in.1 * half);
    let b = (curr.0 + mx * half, curr.1 + my * half);
    let c = (curr.0 + n_out.0 * half, curr.1 + n_out.1 * half);
    fill_poly(rgb, width, height, &[a, b, c], color);
}

fn stroke_miter_joins(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    half: f64,
    color: [u8; 3],
) {
    let closed = polyline_closed(pts);
    let n = if closed { pts.len() - 1 } else { pts.len() };
    if n < 3 || half <= 0.0 {
        return;
    }
    let start = if closed { 0 } else { 1 };
    let end = if closed { n } else { n - 1 };
    for i in start..end {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        fill_stroke_miter(rgb, width, height, prev, curr, next, half, color);
    }
}

fn flatten_beziers(pts: &[(f32, f32)]) -> Vec<(f64, f64)> {
    if pts.len() < 4 {
        return pts.iter().map(|(x, y)| (*x as f64, *y as f64)).collect();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i + 3 < pts.len() {
        let p0 = (pts[i].0 as f64, pts[i].1 as f64);
        let p1 = (pts[i + 1].0 as f64, pts[i + 1].1 as f64);
        let p2 = (pts[i + 2].0 as f64, pts[i + 2].1 as f64);
        let p3 = (pts[i + 3].0 as f64, pts[i + 3].1 as f64);
        if out.is_empty() {
            out.push(p0);
        }
        let steps = 16;
        for s in 1..=steps {
            let t = s as f64 / steps as f64;
            out.push(cubic_at(p0, p1, p2, p3, t));
        }
        i += 3;
    }
    out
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

fn polyline_len(pts: &[(f64, f64)]) -> f64 {
    pts.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

fn point_along(pts: &[(f64, f64)], dist: f64) -> Option<((f64, f64), (f64, f64))> {
    if pts.len() < 2 {
        return None;
    }
    let mut left = dist;
    for w in pts.windows(2) {
        let dx = w[1].0 - w[0].0;
        let dy = w[1].1 - w[0].1;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 1e-9 {
            continue;
        }
        if left <= len {
            let t = left / len;
            return Some(((w[0].0 + dx * t, w[0].1 + dy * t), (dx / len, dy / len)));
        }
        left -= len;
    }
    let last = pts[pts.len() - 1];
    let prev = pts[pts.len() - 2];
    let dx = last.0 - prev.0;
    let dy = last.1 - prev.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        return Some((last, (1.0, 0.0)));
    }
    Some((last, (dx / len, dy / len)))
}

fn trim_polyline(pts: &[(f64, f64)], head: f64, tail: f64) -> Vec<(f64, f64)> {
    let total = polyline_len(pts);
    if pts.len() < 2 || total <= head + tail + 1e-6 {
        return Vec::new();
    }
    let start = head.max(0.0);
    let end = (total - tail.max(0.0)).max(start);
    let Some((p0, _)) = point_along(pts, start) else {
        return Vec::new();
    };
    let Some((p1, _)) = point_along(pts, end) else {
        return Vec::new();
    };
    let mut out = vec![p0];
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let len = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        let next = acc + len;
        if next > start + 1e-9 && acc < end - 1e-9 && next < end - 1e-9 && acc >= start {
            // fall through, add w[1] below if inside
        }
        if next > start + 1e-9 && next < end - 1e-9 {
            out.push(w[1]);
        }
        acc = next;
    }
    out.push(p1);
    out
}

fn dash_polylines(pts: &[(f64, f64)], pattern: &[f64]) -> Vec<Vec<(f64, f64)>> {
    if pattern.is_empty() {
        return vec![pts.to_vec()];
    }
    let period: f64 = pattern.iter().sum();
    if period <= 1e-9 {
        return vec![pts.to_vec()];
    }
    let mut out = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut on = true;
    let mut slot = 0usize;
    let mut remain = pattern[0];
    for w in pts.windows(2) {
        let dx = w[1].0 - w[0].0;
        let dy = w[1].1 - w[0].1;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 1e-9 {
            continue;
        }
        let mut t0 = 0.0;
        let mut left = len;
        if current.is_empty() && on {
            current.push(w[0]);
        }
        while left > 1e-9 {
            if remain <= 1e-9 {
                if on && current.len() >= 2 {
                    out.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                slot = (slot + 1) % pattern.len();
                on = slot.is_multiple_of(2);
                remain = pattern[slot];
                if on {
                    let t = t0;
                    current.push((w[0].0 + dx * t / len, w[0].1 + dy * t / len));
                }
                continue;
            }
            let step = remain.min(left);
            t0 += step;
            left -= step;
            remain -= step;
            let p = (w[0].0 + dx * t0 / len, w[0].1 + dy * t0 / len);
            if on {
                if current.is_empty() {
                    current.push((
                        w[0].0 + dx * (t0 - step) / len,
                        w[0].1 + dy * (t0 - step) / len,
                    ));
                }
                current.push(p);
            }
        }
    }
    if on && current.len() >= 2 {
        out.push(current);
    }
    out
}

fn line_end_shaft_inset(end: LineEndStyle, stroke_f: f64) -> f64 {
    let hl = end.len_mul * stroke_f;
    match end.kind {
        // Official arrow keeps the shaft through the open chevron. Oval and
        // diamond are centered on the endpoint, so the shaft end sits under
        // the marker; trimming at the inner rim left a visible gap.
        LineEndKind::Arrow | LineEndKind::Oval | LineEndKind::Diamond => 0.0,
        // Triangle and stealth keep the tip on the endpoint; the shaft meets under the fill.
        LineEndKind::Triangle | LineEndKind::Stealth => hl * 0.75,
    }
}

fn paint_styled_polyline(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    stroke_f: f64,
    style: &LineStyle,
    color: [u8; 3],
) {
    if pts.len() < 2 || stroke_f <= 0.0 {
        return;
    }
    let total = polyline_len(pts);
    if total <= 1e-9 {
        return;
    }
    let head_in = style
        .head
        .map(|e| line_end_shaft_inset(e, stroke_f))
        .unwrap_or(0.0);
    let tail_in = style
        .tail
        .map(|e| line_end_shaft_inset(e, stroke_f))
        .unwrap_or(0.0);
    let trimmed = trim_polyline(pts, head_in, tail_in);
    let runs = if let Some(pattern) = style.dash.as_deref() {
        if trimmed.len() >= 2 {
            dash_polylines(&trimmed, pattern)
        } else {
            Vec::new()
        }
    } else if trimmed.len() >= 2 {
        vec![trimmed]
    } else {
        Vec::new()
    };
    for (offset, stripe) in compound_stripes(style.compound, stroke_f) {
        for run in &runs {
            let shifted = offset_polyline(run, offset);
            stroke_open_polyline(rgb, width, height, &shifted, stripe, style.cap, color);
        }
    }
    if let Some(end) = style.head {
        if let Some((p, dir)) = point_along(pts, 0.0) {
            paint_line_end(
                rgb,
                width,
                height,
                p,
                (-dir.0, -dir.1),
                stroke_f,
                end,
                color,
            );
        }
    }
    if let Some(end) = style.tail {
        if let Some((p, dir)) = point_along(pts, total) {
            paint_line_end(rgb, width, height, p, dir, stroke_f, end, color);
        }
    }
}

/// Official Slide.Export @96 (t556u/t557u/t558u): closed hollow 1|2px strokes on
/// preset polylines (round1Rect / snipRoundRect). Straight edges: solid device
/// columns/rows that include the path pixel and extend toward -inf by (sw-1).
/// Arc corners: circular annulus (no ellipse edge_pad). Non-arc diagonals
/// (snip): Flat + same outer clip — Round caps painted above the top path.

fn stroke_closed_polyline_device_neg(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    sw: i32,
    color: [u8; 3],
) {
    if pts.len() < 2 || sw <= 0 {
        return;
    }
    let put = |rgb: &mut [u8], px: i32, py: i32| {
        blend(rgb, width, height, px, py, color, 255);
    };
    let mut i = 0;
    while i + 1 < pts.len() {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[i + 1];
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        if dx <= 1e-6 && dy > 1e-6 {
            let x = x0.round() as i32;
            let mut ya = y0.round() as i32;
            let mut yb = y1.round() as i32;
            if ya > yb {
                std::mem::swap(&mut ya, &mut yb);
            }
            for py in ya..=yb {
                for k in 0..sw {
                    put(rgb, x - (sw - 1) + k, py);
                }
            }
            i += 1;
        } else if dy <= 1e-6 && dx > 1e-6 {
            let y = y0.round() as i32;
            let mut xa = x0.round() as i32;
            let mut xb = x1.round() as i32;
            if xa > xb {
                std::mem::swap(&mut xa, &mut xb);
            }
            for px in xa..=xb {
                for k in 0..sw {
                    put(rgb, px, y - (sw - 1) + k);
                }
            }
            i += 1;
        } else {
            // Collect a run of diagonal / arc samples. Stop at H/V edges and at
            // sharp corners (hexagon tip): two long diagonals must not merge into
            // one false arc. Dense append_arc steps turn gently.
            let run_start = i;
            i += 1;
            while i + 1 < pts.len() {
                let (ax, ay) = pts[i];
                let (bx, by) = pts[i + 1];
                let adx = (bx - ax).abs();
                let ady = (by - ay).abs();
                if (adx <= 1e-6 && ady > 1e-6) || (ady <= 1e-6 && adx > 1e-6) {
                    break;
                }
                let (px, py) = pts[i - 1];
                let ux = ax - px;
                let uy = ay - py;
                let vx = bx - ax;
                let vy = by - ay;
                let ul = (ux * ux + uy * uy).sqrt();
                let vl = (vx * vx + vy * vy).sqrt();
                if ul > 1e-9 && vl > 1e-9 {
                    let cos = (ux * vx + uy * vy) / (ul * vl);
                    // ~25deg turn: polygon vertices, not append_arc steps.
                    if cos < 0.9 {
                        break;
                    }
                }
                i += 1;
            }
            let run = &pts[run_start..=i];
            if !stroke_arc_run_annulus(rgb, width, height, run, sw, color) {
                // Official snipRoundRect diagonal (t558u): Round caps put gray
                // above the top path (y=95 @1px). Flat + device-neg outer clip
                // keeps the stroke on/below the axis-aligned path mins.
                for w in run.windows(2) {
                    stroke_diagonal_device_neg(
                        rgb,
                        width,
                        height,
                        w[0],
                        w[1],
                        sw,
                        color,
                    );
                }
            }
        }
    }
    // Official diamond/hexagon 1px (t558u): Flat diagonals leave the +x/+y tip
    // short (xmax 479 vs 480) because t>1 rejects the path vertex pixel.
    // Round caps would refill snip y=95. Paint small vertex discs clipped to
    // the closed path's device-neg outer box instead.
    stroke_closed_vertex_discs(rgb, width, height, pts, sw, color);
}



/// Official Slide.Export @96 filled roundRect solid 2|3|4px (OOX-9 / t561u):
/// H/V edges are a centered device band on the rounded path pixel
/// (path.round() - sw/2 .. path.round() + sw/2 - 1), not AA-centered fringe
/// and not hollow device-neg (path-(sw-1)..path) which undershoots 3|4px.
/// Arc corners reuse the same annulus as hollow (floor/ceil half).
/// Official 3|4px mid-edge: AA cov≈191 on the min side of each H/V band
/// (left/top outer, right/bottom inner). Outward-only max-side AA (t566u)
/// missed bottom/right inner fringe.
/// Whole-band or max-side AA worsens joins — mid-span k==0 only when outward.
fn stroke_closed_polyline_device_center(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    sw: i32,
    color: [u8; 3],
) {
    if pts.len() < 2 || sw <= 0 {
        return;
    }
    // Official 3|4px mid-edge fringe: H≈0.75 (191), V≈0.87 (222) on white→theme blue.
    const OUTER_AA_COV_H: u8 = 191;
    const OUTER_AA_COV_V: u8 = 222;
    // Official 3|4px fringe runs into the arc join; (sw+2).max(4) left a gap (t567u).
    let end_inset = 0;
    let put = |rgb: &mut [u8], px: i32, py: i32, cov: u8| {
        blend(rgb, width, height, px, py, color, cov);
    };
    let half = sw / 2;
    let mut i = 0;
    while i + 1 < pts.len() {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[i + 1];
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        if dx <= 1e-6 && dy > 1e-6 {
            let x = x0.round() as i32;
            let mut ya = y0.round() as i32;
            let mut yb = y1.round() as i32;
            if ya > yb {
                std::mem::swap(&mut ya, &mut yb);
            }
            for py in ya..=yb {
                let mid = sw >= 3 && (py - ya) >= end_inset && (yb - py) >= end_inset;
                for k in 0..sw {
                    let px = x - half + k;
                    // Official: min-x side of band (left outer / right inner).
                    let cov = if mid && k == 0 {
                        OUTER_AA_COV_V
                    } else {
                        255
                    };
                    put(rgb, px, py, cov);
                }
            }
            i += 1;
        } else if dy <= 1e-6 && dx > 1e-6 {
            let y = y0.round() as i32;
            let mut xa = x0.round() as i32;
            let mut xb = x1.round() as i32;
            if xa > xb {
                std::mem::swap(&mut xa, &mut xb);
            }
            for px in xa..=xb {
                let mid = sw >= 3 && (px - xa) >= end_inset && (xb - px) >= end_inset;
                for k in 0..sw {
                    let py = y - half + k;
                    // Official: min-y side of band (top outer / bottom inner).
                    let cov = if mid && k == 0 {
                        OUTER_AA_COV_H
                    } else {
                        255
                    };
                    put(rgb, px, py, cov);
                }
            }
            i += 1;
        } else {
            let run_start = i;
            i += 1;
            while i + 1 < pts.len() {
                let (ax, ay) = pts[i];
                let (bx, by) = pts[i + 1];
                let adx = (bx - ax).abs();
                let ady = (by - ay).abs();
                if (adx <= 1e-6 && ady > 1e-6) || (ady <= 1e-6 && adx > 1e-6) {
                    break;
                }
                let (px, py) = pts[i - 1];
                let ux = ax - px;
                let uy = ay - py;
                let vx = bx - ax;
                let vy = by - ay;
                let ul = (ux * ux + uy * uy).sqrt();
                let vl = (vx * vx + vy * vy).sqrt();
                if ul > 1e-9 && vl > 1e-9 {
                    let cos = (ux * vx + uy * vy) / (ul * vl);
                    if cos < 0.9 {
                        break;
                    }
                }
                i += 1;
            }
            let run = &pts[run_start..=i];
            if !stroke_arc_run_annulus(rgb, width, height, run, sw, color) {
                for w in run.windows(2) {
                    // Fall back: keep diagonal AA; filled roundRect corners are arcs.
                    stroke_diagonal_device_neg(
                        rgb,
                        width,
                        height,
                        w[0],
                        w[1],
                        sw,
                        color,
                    );
                }
            }
        }
    }
}

/// Vertex discs for closed hollow strokes: cover the path tip pixel that Flat
/// diagonals miss on +x/+y, without painting above/left of device-neg outer.
/// Only diagonal–diagonal joints (diamond/hexagon tips). H/V or arc joints stay
/// on their own paths — discs there thickened round1Rect corner AA (t558u).
fn stroke_closed_vertex_discs(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    sw: i32,
    color: [u8; 3],
) {
    if pts.len() < 3 || sw <= 0 {
        return;
    }
    let half = f64::from(sw) * 0.5;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(x, y) in pts {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let outer_min_x = min_x.round() as i32 - (sw - 1);
    let outer_min_y = min_y.round() as i32 - (sw - 1);
    let outer_max_x = max_x.round() as i32;
    let outer_max_y = max_y.round() as i32;
    let pad = half + 1.0;
    let n = if pts.first() == pts.last() {
        pts.len() - 1
    } else {
        pts.len()
    };
    if n < 3 {
        return;
    }
    let is_diag = |a: (f64, f64), b: (f64, f64)| {
        let dx = (b.0 - a.0).abs();
        let dy = (b.1 - a.1).abs();
        dx > 1e-6 && dy > 1e-6
    };
    let mut seen: Vec<(i32, i32)> = Vec::new();
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        if !is_diag(prev, cur) || !is_diag(cur, next) {
            continue;
        }
        // Skip arc samples / edge joins; only path AABB tips (diamond right, etc.).
        let on_extreme = (cur.0 - max_x).abs() <= 1e-6
            || (cur.0 - min_x).abs() <= 1e-6
            || (cur.1 - max_y).abs() <= 1e-6
            || (cur.1 - min_y).abs() <= 1e-6;
        if !on_extreme {
            continue;
        }
        let (x, y) = cur;
        let key = (x.round() as i32, y.round() as i32);
        if seen.iter().any(|k| *k == key) {
            continue;
        }
        seen.push(key);
        let min_px = (x - pad).floor() as i32;
        let min_py = (y - pad).floor() as i32;
        let max_px = (x + pad).ceil() as i32;
        let max_py = (y + pad).ceil() as i32;
        for py in min_py..=max_py {
            if py < outer_min_y || py > outer_max_y {
                continue;
            }
            for px in min_px..=max_px {
                if px < outer_min_x || px > outer_max_x {
                    continue;
                }
                let dist = (px as f64 + 0.5 - x).hypot(py as f64 + 0.5 - y);
                let cov = aa_cover(half, dist);
                if cov > 0 {
                    blend(rgb, width, height, px, py, color, cov);
                }
            }
        }
    }
}

/// Straight diagonal for closed hollow strokes: Flat caps, outer extent matches
/// H/V device-neg (not above/left of path_min-(sw-1)). Official snipRoundRect
/// 1px has no ink at y=95; Round-cap AA did.
fn stroke_diagonal_device_neg(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    p0: (f64, f64),
    p1: (f64, f64),
    sw: i32,
    color: [u8; 3],
) {
    if sw <= 0 {
        return;
    }
    let stroke_f = f64::from(sw);
    let half = stroke_f * 0.5;
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let len = (dx * dx + dy * dy).sqrt();
    let pad = half + 1.0;
    let min_x = (p0.0.min(p1.0) - pad).floor() as i32;
    let min_y = (p0.1.min(p1.1) - pad).floor() as i32;
    let max_x = (p0.0.max(p1.0) + pad).ceil() as i32;
    let max_y = (p0.1.max(p1.1) + pad).ceil() as i32;
    let outer_x = p0.0.min(p1.0).round() as i32 - (sw - 1);
    let outer_y = p0.1.min(p1.1).round() as i32 - (sw - 1);
    // Official 96dpi polygon diagonals (t560u): centroid of the official 1px
    // diagonal sits +0.5px in x and y from the path (parallelogram/trapezoid
    // sim of a 1px stroke shifted (+0.5,+0.5) matches official; diamond edges
    // follow sx - m*sy with sx~0.54, sy~0.63). H/V device rows are unchanged.
    let (q0, q1) = if sw == 1 {
        (
            (p0.0 + DIAG_SHIFT_X_1PX, p0.1 + DIAG_SHIFT_Y_1PX),
            (p1.0 + DIAG_SHIFT_X_1PX, p1.1 + DIAG_SHIFT_Y_1PX),
        )
    } else {
        (p0, p1)
    };
    let steep = dy.abs() >= dx.abs();
    for py in min_y..=max_y {
        if py < outer_y {
            continue;
        }
        for px in min_x..=max_x {
            if px < outer_x {
                continue;
            }
            let cov = if sw == 1 {
                // Axis-minor band: unit thickness measured along the minor axis
                // (x for steep edges, y for shallow edges), clipped to the
                // segment extent along the major axis. Coverage = exact pixel
                // area inside the band.
                let c = axis_minor_band_cover(px, py, q0, q1, steep);
                (c * 255.0).round().clamp(0.0, 255.0) as u8
            } else {
                segment_cover(px, py, q0, q1, len, half, LineCapKind::Flat)
            };
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

/// Official 96dpi polygon diagonals (t560u): each scanline crossing a 1px
/// diagonal carries ~1.00px of ink when summed along the minor axis (x for
/// steep, y for shallow), on parallelogram / trapezoid / hexagon / diamond /
/// triangle / octagon / chevron and the snipRoundRect TR snip. Centroid fits
/// offset_x = sx - (dx/dy)*sy give sx~0.53..0.55, sy~0.62..0.63.
const DIAG_SHIFT_X_1PX: f64 = 0.53;
const DIAG_SHIFT_Y_1PX: f64 = 0.625;

fn ovl_1d(a: f64, b: f64, c: f64, d: f64) -> f64 {
    (b.min(d) - a.max(c)).max(0.0)
}

fn axis_minor_band_cover(px: i32, py: i32, a: (f64, f64), b: (f64, f64), steep: bool) -> f64 {
    let (maj_a, min_a, maj_b, min_b, pix_maj, pix_min) = if steep {
        (a.1, a.0, b.1, b.0, py as f64, px as f64)
    } else {
        (a.0, a.1, b.0, b.1, px as f64, py as f64)
    };
    let dmaj = maj_b - maj_a;
    if dmaj.abs() < 1e-12 {
        return 0.0;
    }
    let m = (min_b - min_a) / dmaj;
    let s0 = maj_a.min(maj_b);
    let s1 = maj_a.max(maj_b);
    let lo = pix_maj.max(s0);
    let hi = (pix_maj + 1.0).min(s1);
    if hi <= lo {
        return 0.0;
    }
    let c_at = |s: f64| min_a + m * (s - maj_a);
    let plo = pix_min;
    let phi = pix_min + 1.0;
    let mut bps = [0.0f64; 6];
    let mut n = 0usize;
    bps[n] = lo;
    n += 1;
    bps[n] = hi;
    n += 1;
    if m.abs() > 1e-12 {
        for edge in [plo, phi] {
            for off in [-0.5f64, 0.5f64] {
                let s = (edge - off - (min_a - m * maj_a)) / m;
                if s > lo && s < hi {
                    bps[n] = s;
                    n += 1;
                }
            }
        }
    }
    let bps = &mut bps[..n];
    bps.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let mut tot = 0.0;
    for w in bps.windows(2) {
        let c = c_at(0.5 * (w[0] + w[1]));
        tot += ovl_1d(plo, phi, c - 0.5, c + 0.5) * (w[1] - w[0]);
    }
    tot.min(1.0)
}

/// Paint a polyline arc run as a circular annulus (outer-inner coverage).
/// Returns false if the run is not a sampled circular arc (fallback to segment
/// AA). Three non-collinear points always define a circle — hexagon's two
/// straight diagonals were wrongly annuli'd into a capsule (t559u). Require
/// append_arc-dense samples (len>=5) and every point on the fitted circle.
///
/// Official hollow round1Rect / snipRoundRect 1px (t560u/t561u): analytic
/// disk_aa with r_outer=R missed the +x/+y path pixel (lib at 479, official
/// at 480). Reuse the same GDI FillEllipse device-box + edge_pad as
/// ellipse_device_box, then clip to the arc span — not a fitted radius constant.
fn stroke_arc_run_annulus(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    run: &[(f64, f64)],
    sw: i32,
    color: [u8; 3],
) -> bool {
    // append_arc uses >=8 steps per quarter; two polygon edges are only 3 pts.
    if run.len() < 5 || sw <= 0 {
        return false;
    }
    let p0 = run[0];
    let p1 = run[run.len() / 2];
    let p2 = run[run.len() - 1];
    let Some((cx, cy)) = circle_center(p0, p1, p2) else {
        return false;
    };
    let radius = (p0.0 - cx).hypot(p0.1 - cy);
    if !(radius.is_finite() && radius > 0.5) {
        return false;
    }
    // Reject polygon chords / elliptical polylines: every sample must sit on
    // the fitted circle (first/mid/last do by construction when len==3).
    const ON_CIRCLE_TOL: f64 = 0.75;
    for &(x, y) in run {
        let d = (x - cx).hypot(y - cy);
        if (d - radius).abs() > ON_CIRCLE_TOL {
            return false;
        }
    }
    // Same ctr device-box as ellipse_device_box (t556u): outer=floor(s/2),
    // inner=ceil(s/2). Do not add pad to the continuous radius (that pushed TR
    // ymin to 95).
    // Official filled roundRect 3px (t569u): H/V mid-span is a centered sw band
    // (path +/- floor(sw/2)), but floor/ceil on the bare path radius centers the arc
    // ring at R-0.5 for odd sw. Keep floor/ceil (1px/2px/hollow locks); bump the
    // fitted radius by +0.5 only for odd sw>=3 so outer/inner land at R +/- sw/2.
    // Distinct from rejected floor/floor, outset=2/inset=1, and sw==3 soften.
    // Official 3px TR (t570u): outer ink xmax=919 while GDI box without pad
    // stopped at 918. When floor(sw/2) < ceil(sw/2), pad width only so +x reaches
    // path+outset. Do not pad height for odd sw>=3: official BR/BL ymax stays 557,
    // and +1 oh overshot to 558 (worse bottom corners). sw==1 keeps w/h pad via
    // outset==0 (same as ellipse_device_box).
    let s = f64::from(sw);
    let outset = (s * 0.5).floor() as i32;
    let inset = (s * 0.5).ceil() as i32;
    let radius_box = if sw >= 3 && (sw & 1) == 1 {
        radius + 0.5
    } else {
        radius
    };
    let left = (cx - radius_box).round() as i32;
    let top = (cy - radius_box).round() as i32;
    let right = (cx + radius_box).round() as i32;
    let bottom = (cy + radius_box).round() as i32;
    let pad_w = if outset < inset { 1 } else { 0 };
    let pad_h = if outset == 0 && inset > 0 { 1 } else { 0 };
    let ox = left - outset;
    let oy = top - outset;
    let ow = right + outset - ox + pad_w;
    let oh = bottom + outset - oy + pad_h;
    if ow <= 0 || oh <= 0 {
        return false;
    }
    let Some(outer) = ellipse_coverage(ox, oy, ow, oh) else {
        return false;
    };
    let ix = left + inset;
    let iy = top + inset;
    let iw = right - inset - ix + pad_w;
    let ih = bottom - inset - iy + pad_h;
    let inner = if iw > 0 && ih > 0 {
        ellipse_coverage(ix, iy, iw, ih)
    } else {
        None
    };
    // Angular span from first to last, via midpoint (short arc).
    let a0 = (p0.1 - cy).atan2(p0.0 - cx);
    let a2 = (p2.1 - cy).atan2(p2.0 - cx);
    let a1 = (p1.1 - cy).atan2(p1.0 - cx);
    let (lo, hi) = arc_span(a0, a1, a2);
    for ly in 0..outer.h {
        for lx in 0..outer.w {
            let px = outer.x + lx;
            let py = outer.y + ly;
            let fx = f64::from(px) + 0.5;
            let fy = f64::from(py) + 0.5;
            let ang = (fy - cy).atan2(fx - cx);
            if !angle_in_span(ang, lo, hi) {
                continue;
            }
            let grown = outer.cov[ly as usize * outer.w as usize + lx as usize];
            let hole = match &inner {
                Some(map) => cover_at(map, px, py),
                None => 0,
            };
            let mut cov = grown.saturating_sub(hole);
            // Official 96dpi hollow 1px arcs (t562u): same diagonal soften as
            // hollow ellipse rings — GDI FillEllipse is dark on diagonal normals.
            if sw == 1 && cov > 0 {
                cov = soften_ellipse_diag_cov(cov, px, py, cx, cy, radius, radius);
            }
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
    true
}

fn circle_center(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64)) -> Option<(f64, f64)> {
    let (x1, y1) = (p0.0, p0.1);
    let (x2, y2) = (p1.0, p1.1);
    let (x3, y3) = (p2.0, p2.1);
    let d = 2.0 * (x1 * (y2 - y3) + x2 * (y3 - y1) + x3 * (y1 - y2));
    if d.abs() < 1e-6 {
        return None;
    }
    let ux = ((x1 * x1 + y1 * y1) * (y2 - y3)
        + (x2 * x2 + y2 * y2) * (y3 - y1)
        + (x3 * x3 + y3 * y3) * (y1 - y2))
        / d;
    let uy = ((x1 * x1 + y1 * y1) * (x3 - x2)
        + (x2 * x2 + y2 * y2) * (x1 - x3)
        + (x3 * x3 + y3 * y3) * (x2 - x1))
        / d;
    Some((ux, uy))
}

fn arc_span(a0: f64, a_mid: f64, a2: f64) -> (f64, f64) {
    // Build the short arc from a0 to a2 that contains a_mid.
    let mut hi = a2;
    if (a2 - a0).abs() > std::f64::consts::PI {
        if hi < a0 {
            hi += std::f64::consts::TAU;
        } else {
            hi = a2;
        }
    }
    let mut lo = a0;
    if hi < lo {
        std::mem::swap(&mut lo, &mut hi);
    }
    let mut mid = a_mid;
    while mid < lo {
        mid += std::f64::consts::TAU;
    }
    while mid > hi {
        mid -= std::f64::consts::TAU;
    }
    if mid >= lo && mid <= hi {
        (lo, hi)
    } else {
        // Opposite short-arc direction.
        let mut h2 = a2;
        if h2 > a0 {
            h2 -= std::f64::consts::TAU;
        }
        (h2.min(a0), h2.max(a0))
    }
}

fn angle_in_span(ang: f64, lo: f64, hi: f64) -> bool {
    let mut a = ang;
    let mut l = lo;
    let mut h = hi;
    if h < l {
        std::mem::swap(&mut l, &mut h);
    }
    // Test a, a±TAU against [l,h] and [l+TAU,h+TAU] etc.
    for _ in 0..3 {
        if a >= l - 1e-9 && a <= h + 1e-9 {
            return true;
        }
        a += std::f64::consts::TAU;
    }
    a = ang;
    for _ in 0..3 {
        if a >= l - 1e-9 && a <= h + 1e-9 {
            return true;
        }
        a -= std::f64::consts::TAU;
    }
    false
}

fn stroke_open_polyline(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    stroke_f: f64,
    cap: LineCapKind,
    color: [u8; 3],
) {
    if pts.len() < 2 || stroke_f <= 0.0 {
        return;
    }
    for w in pts.windows(2) {
        stroke_segment(rgb, width, height, w[0], w[1], stroke_f, cap, color);
    }
    if cap == LineCapKind::Round && pts.len() > 2 {
        let half = stroke_f * 0.5;
        let closed = polyline_closed(pts);
        let last = if closed { pts.len() - 1 } else { pts.len() - 1 };
        let start = if closed { 0 } else { 1 };
        for p in &pts[start..last] {
            fill_disc(rgb, width, height, p.0, p.1, half, color);
        }
        if closed {
            fill_disc(rgb, width, height, pts[0].0, pts[0].1, half, color);
        }
    } else {
        stroke_miter_joins(rgb, width, height, pts, stroke_f * 0.5, color);
    }
}

fn stroke_open_polyline_union(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    stroke_f: f64,
    cap: LineCapKind,
    color: [u8; 3],
) {
    if pts.len() < 2 || stroke_f <= 0.0 {
        return;
    }
    let half = stroke_f * 0.5;
    let pad =
        half + if cap == LineCapKind::Square {
            half
        } else {
            0.0
        } + 1.0;
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    for w in pts.windows(2) {
        min_x = min_x.min((w[0].0.min(w[1].0) - pad).floor() as i32);
        min_y = min_y.min((w[0].1.min(w[1].1) - pad).floor() as i32);
        max_x = max_x.max((w[0].0.max(w[1].0) + pad).ceil() as i32);
        max_y = max_y.max((w[0].1.max(w[1].1) + pad).ceil() as i32);
    }
    min_x = min_x.max(0);
    min_y = min_y.max(0);
    max_x = max_x.min(width as i32 - 1);
    max_y = max_y.min(height as i32 - 1);
    if min_x > max_x || min_y > max_y {
        return;
    }
    let cov_w = (max_x - min_x + 1) as usize;
    let mut cov = vec![0u8; cov_w * (max_y - min_y + 1) as usize];
    for w in pts.windows(2) {
        let p0 = w[0];
        let p1 = w[1];
        let len = (p1.0 - p0.0).hypot(p1.1 - p0.1);
        let smin_x = ((p0.0.min(p1.0) - pad).floor() as i32).max(min_x);
        let smin_y = ((p0.1.min(p1.1) - pad).floor() as i32).max(min_y);
        let smax_x = ((p0.0.max(p1.0) + pad).ceil() as i32).min(max_x);
        let smax_y = ((p0.1.max(p1.1) + pad).ceil() as i32).min(max_y);
        for py in smin_y..=smax_y {
            for px in smin_x..=smax_x {
                let c = segment_cover(px, py, p0, p1, len, half, cap);
                if c == 0 {
                    continue;
                }
                let i = (py - min_y) as usize * cov_w + (px - min_x) as usize;
                if c > cov[i] {
                    cov[i] = c;
                }
            }
        }
    }
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let c = cov[(py - min_y) as usize * cov_w + (px - min_x) as usize];
            if c > 0 {
                blend(rgb, width, height, px, py, color, c);
            }
        }
    }
}

fn stroke_segment(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    p0: (f64, f64),
    p1: (f64, f64),
    stroke_f: f64,
    cap: LineCapKind,
    color: [u8; 3],
) {
    let half = stroke_f * 0.5;
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let len = (dx * dx + dy * dy).sqrt();
    let pad =
        half + if cap == LineCapKind::Square {
            half
        } else {
            0.0
        } + 1.0;
    let min_x = (p0.0.min(p1.0) - pad).floor() as i32;
    let min_y = (p0.1.min(p1.1) - pad).floor() as i32;
    let max_x = (p0.0.max(p1.0) + pad).ceil() as i32;
    let max_y = (p0.1.max(p1.1) + pad).ceil() as i32;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = segment_cover(px, py, p0, p1, len, half, cap);
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

fn segment_cover(
    px: i32,
    py: i32,
    p0: (f64, f64),
    p1: (f64, f64),
    len: f64,
    half: f64,
    cap: LineCapKind,
) -> u8 {
    let cx = px as f64 + 0.5;
    let cy = py as f64 + 0.5;
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let ax = cx - p0.0;
    let ay = cy - p0.1;
    let (t, dist) = if len <= 1e-9 {
        (0.0, (ax * ax + ay * ay).sqrt())
    } else {
        let t = (ax * dx + ay * dy) / (len * len);
        match cap {
            LineCapKind::Flat => {
                if t < 0.0 || t > 1.0 {
                    return 0;
                }
                let sx = p0.0 + t * dx;
                let sy = p0.1 + t * dy;
                (t, (cx - sx).hypot(cy - sy))
            }
            LineCapKind::Round => {
                let tc = t.clamp(0.0, 1.0);
                let sx = p0.0 + tc * dx;
                let sy = p0.1 + tc * dy;
                (t, (cx - sx).hypot(cy - sy))
            }
            LineCapKind::Square => {
                let e = if len > 0.0 { half / len } else { 0.0 };
                if t < -e || t > 1.0 + e {
                    return 0;
                }
                let tc = t.clamp(-e, 1.0 + e);
                let sx = p0.0 + tc * dx;
                let sy = p0.1 + tc * dy;
                (t, (cx - sx).hypot(cy - sy))
            }
        }
    };
    let _ = t;
    aa_cover(half, dist)
}

fn aa_cover(half: f64, dist: f64) -> u8 {
    let lo = half - 0.5;
    let hi = half + 0.5;
    if dist <= lo {
        255
    } else if dist >= hi {
        0
    } else {
        ((hi - dist) * 255.0).round().clamp(0.0, 255.0) as u8
    }
}

fn fill_disc(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    color: [u8; 3],
) {
    if radius <= 0.0 {
        return;
    }
    let pad = radius + 1.0;
    let min_x = (cx - pad).floor() as i32;
    let min_y = (cy - pad).floor() as i32;
    let max_x = (cx + pad).ceil() as i32;
    let max_y = (cy + pad).ceil() as i32;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let dist = (px as f64 + 0.5 - cx).hypot(py as f64 + 0.5 - cy);
            let cov = aa_cover(radius, dist);
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

fn fill_poly(rgb: &mut [u8], width: u32, height: u32, pts: &[(f64, f64)], color: [u8; 3]) {
    fill_poly_parts(rgb, width, height, &[pts], color);
}

fn dist_to_seg(x: f64, y: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-18 {
        return (x - a.0).hypot(y - a.1);
    }
    let t = ((x - a.0) * dx + (y - a.1) * dy) / len2;
    let t = t.clamp(0.0, 1.0);
    (x - (a.0 + t * dx)).hypot(y - (a.1 + t * dy))
}

fn paint_line_end(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    tip: (f64, f64),
    dir: (f64, f64),
    stroke_f: f64,
    end: LineEndStyle,
    color: [u8; 3],
) {
    let mut dx = dir.0;
    let mut dy = dir.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        dx = 1.0;
        dy = 0.0;
    } else {
        dx /= len;
        dy /= len;
    }
    let px = -dy;
    let py = dx;
    let hw = end.width_mul * stroke_f * 0.5;
    let hl = end.len_mul * stroke_f;
    let back = (tip.0 - dx * hl, tip.1 - dy * hl);
    match end.kind {
        LineEndKind::Triangle => {
            fill_poly(
                rgb,
                width,
                height,
                &[
                    tip,
                    (back.0 + px * hw, back.1 + py * hw),
                    (back.0 - px * hw, back.1 - py * hw),
                ],
                color,
            );
        }
        LineEndKind::Arrow => {
            // Official arrow is an open chevron: two barbs stroked at the line
            // width with round caps, tip on the endpoint, interior not filled.
            // Round caps centered on the tip spill past the endpoint by half
            // stroke (measured: lib ink 4px past official tip on an 8px line).
            // Anchor the tip cap so its outer edge lands on the endpoint.
            // `dx/dy` points from tip toward the barb base (into the shaft for
            // headEnd after the caller negates path dir). Move the round-cap
            // center toward the base so the tip-side outer edge sits on `tip`.
            let tip_paint = (
                tip.0 - dx * (stroke_f * 0.5),
                tip.1 - dy * (stroke_f * 0.5),
            );
            // Official open-chevron vertical span on an 8px stroke: sm 28, med 36
            // vs triangle's 16/24 from the shared sm=2/med=3 mul. Bump arrow-only
            // half-width for those slots; lg already lands near official.
            let arrow_hw = if (end.width_mul - 2.0).abs() < 1e-6 {
                2.5 * stroke_f * 0.5
            } else if (end.width_mul - 3.0).abs() < 1e-6 {
                3.5 * stroke_f * 0.5
            } else {
                hw
            };
            let left = (back.0 + px * arrow_hw, back.1 + py * arrow_hw);
            let right = (back.0 - px * arrow_hw, back.1 - py * arrow_hw);
            stroke_segment(
                rgb,
                width,
                height,
                tip_paint,
                left,
                stroke_f,
                LineCapKind::Round,
                color,
            );
            stroke_segment(
                rgb,
                width,
                height,
                tip_paint,
                right,
                stroke_f,
                LineCapKind::Round,
                color,
            );
        }
        LineEndKind::Stealth => {
            let notch = (tip.0 - dx * hl * 0.65, tip.1 - dy * hl * 0.65);
            fill_poly(
                rgb,
                width,
                height,
                &[
                    tip,
                    (back.0 + px * hw, back.1 + py * hw),
                    notch,
                    (back.0 - px * hw, back.1 - py * hw),
                ],
                color,
            );
        }
        LineEndKind::Diamond => {
            // Official diamond is centered on the endpoint and extends past it.
            let outer = (tip.0 + dx * hl * 0.5, tip.1 + dy * hl * 0.5);
            let inner = (tip.0 - dx * hl * 0.5, tip.1 - dy * hl * 0.5);
            fill_poly(
                rgb,
                width,
                height,
                &[
                    outer,
                    (tip.0 + px * hw, tip.1 + py * hw),
                    inner,
                    (tip.0 - px * hw, tip.1 - py * hw),
                ],
                color,
            );
        }
        LineEndKind::Oval => {
            // Official oval is centered on the endpoint and extends past it.
            let outer = (tip.0 + dx * hl * 0.5, tip.1 + dy * hl * 0.5);
            let inner = (tip.0 - dx * hl * 0.5, tip.1 - dy * hl * 0.5);
            fill_rotated_ellipse(rgb, width, height, outer, inner, hw, color);
        }
    }
}

fn fill_rotated_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    tip: (f64, f64),
    back: (f64, f64),
    hw: f64,
    color: [u8; 3],
) {
    let cx = (tip.0 + back.0) * 0.5;
    let cy = (tip.1 + back.1) * 0.5;
    let ax = (tip.0 - back.0) * 0.5;
    let ay = (tip.1 - back.1) * 0.5;
    let alen = (ax * ax + ay * ay).sqrt().max(1e-9);
    let ux = ax / alen;
    let uy = ay / alen;
    let vx = -uy;
    let vy = ux;
    let rx = alen;
    let ry = hw;
    let pad = rx.max(ry) + 1.0;
    let min_x = (cx - pad).floor() as i32;
    let min_y = (cy - pad).floor() as i32;
    let max_x = (cx + pad).ceil() as i32;
    let max_y = (cy + pad).ceil() as i32;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let dx = px as f64 + 0.5 - cx;
            let dy = py as f64 + 0.5 - cy;
            let u = (dx * ux + dy * uy) / rx;
            let v = (dx * vx + dy * vy) / ry;
            let f = u * u + v * v;
            // Coverage uses pixel-space distance to the ellipse edge. Feeding
            // the normalized radius to aa_cover(1.0, .) soft-blurs the disc.
            let cov = if f <= 1e-18 {
                255
            } else {
                let g = f.sqrt();
                let gx = u * (ux / rx) + v * (vx / ry);
                let gy = u * (uy / rx) + v * (vy / ry);
                let grad_g = (gx * gx + gy * gy).sqrt() / g;
                let dist = if grad_g > 1e-12 {
                    (g - 1.0) / grad_g
                } else {
                    g - 1.0
                };
                aa_cover(0.0, dist)
            };
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

/// 1 像素和 2 像素不透明实线斜线走 GDI+ 抗锯齿，覆盖率与 PowerPoint 16.0 对齐。
fn paint_diag_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    sw: i32,
    color: [u8; 3],
) -> bool {
    fill_device_line(x0, y0, x1, y1, sw, |px, py, cov| {
        blend(rgb, width, height, px, py, color, cov);
    })
}

/// 1 像素横线两端是约 75% 覆盖；2 像素横线是实心，不含终点像素，并向上加一像素。
fn paint_h_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    x1: i32,
    y: i32,
    sw: i32,
    color: [u8; 3],
) {
    let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    if sw == 2 {
        for py in (y - 1)..y + 1 {
            for px in lo..hi {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
        return;
    }
    for px in lo..=hi {
        let cov = if px == lo || px == hi { 191 } else { 255 };
        blend(rgb, width, height, px, y, color, cov);
    }
}

/// 2 像素竖线与横线同一套取整。1 像素竖线只涂一列，起点约 5/8 覆盖、终点约 7/8 覆盖。
fn paint_v_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y0: i32,
    y1: i32,
    sw: i32,
    color: [u8; 3],
) {
    let (lo, hi) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    if sw == 2 {
        for px in (x - 1)..x + 1 {
            for py in lo..hi {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
        return;
    }
    for py in lo..=hi {
        let cov = if py == lo {
            159
        } else if py == hi {
            223
        } else {
            255
        };
        blend(rgb, width, height, x, py, color, cov);
    }
}

/// 直角折线连接符。`bentConnector2` 是 L，`bentConnector3` 是带 `adj1` 的 Z。
/// `bentConnector4` 带 `adj1` / `adj2`，`bentConnector5` 再带 `adj3`，转折按 ECMA-376 预设几何。
/// 不透明实线 1 或 2 像素仍走原来的对齐路径，可带翻转。虚线、箭头、圆头或方头、复合线、其它宽度或非直角旋转走近似路径。1 像素无像素偏移，2 像素半像素偏移，圆角接缝，平头线帽。
fn paint_elbow(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let ang = rot_radians(xfrm.attr("rot"))?;
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx == 0 && cy == 0 {
        return Err(unsupported());
    }
    let stroke = connector_stroke(pkg, part, sp, sp_pr, dpi)?;
    let stroke_f = stroke.width;
    if stroke_f <= 0.0 {
        return Err(unsupported());
    }
    let style = parse_line_style(sp_pr, stroke_f)?;
    let sw = stroke_f.round().max(0.0) as i32;
    let pts = elbow_points(
        prst,
        x,
        y,
        cx,
        cy,
        flip_h,
        flip_v,
        elbow_adj(sp_pr, "adj1"),
        elbow_adj(sp_pr, "adj2"),
        elbow_adj(sp_pr, "adj3"),
        dpi,
    );
    if pts.is_empty() {
        return Err(unsupported());
    }
    let mid = (
        (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
        (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
    );
    let pts = rotate_pts(&pts, mid.0, mid.1, ang);
    let (box_x, box_y, box_w, box_h) = connector_box(x, y, cx, cy, stroke_f, dpi);
    paint_connector_stroke(
        pkg,
        part,
        rgb,
        width,
        height,
        dpi,
        &effects,
        ang,
        box_x,
        box_y,
        box_w,
        box_h,
        flip_h,
        flip_v,
        stroke,
        sp_pr,
        |rgb, color| {
            if style.exact_solid() && (sw == 1 || sw == 2) {
                if !paint_elbow_line(rgb, width, height, &pts, sw, color) {
                    return Err(unsupported());
                }
                return Ok(());
            }
            let pts: Vec<(f64, f64)> = pts
                .iter()
                .map(|(px, py)| (*px as f64, *py as f64))
                .collect();
            paint_styled_polyline(rgb, width, height, &pts, stroke_f, &style, color);
            Ok(())
        },
    )
}

fn elbow_adj(sp_pr: &Element, name: &str) -> i64 {
    sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.child_by_local("avLst"))
        .and_then(|list| {
            list.element_children()
                .find(|el| el.attr("name") == Some(name))
        })
        .and_then(|gd| gd.attr("fmla"))
        .and_then(|fmla| fmla.strip_prefix("val "))
        .and_then(|raw| raw.parse::<i64>().ok())
        .unwrap_or(50_000)
}

fn elbow_points(
    prst: &str,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    flip_h: bool,
    flip_v: bool,
    adj1: i64,
    adj2: i64,
    adj3: i64,
    dpi: RenderDpi,
) -> Vec<(f32, f32)> {
    let along = |len: i64, adj: i64| (len as i128 * adj as i128 / 100_000) as i64;
    let raw = match prst {
        "bentConnector2" => vec![(x, y), (x + cx, y), (x + cx, y + cy)],
        "bentConnector3" => {
            let mid = x + along(cx, adj1);
            vec![(x, y), (mid, y), (mid, y + cy), (x + cx, y + cy)]
        }
        "bentConnector4" => {
            let x1 = x + along(cx, adj1);
            let y2 = y + along(cy, adj2);
            vec![(x, y), (x1, y), (x1, y2), (x + cx, y2), (x + cx, y + cy)]
        }
        "bentConnector5" => {
            let x1 = x + along(cx, adj1);
            let y2 = y + along(cy, adj2);
            let x3 = x + along(cx, adj3);
            vec![
                (x, y),
                (x1, y),
                (x1, y2),
                (x3, y2),
                (x3, y + cy),
                (x + cx, y + cy),
            ]
        }
        _ => return Vec::new(),
    };
    raw.into_iter()
        .map(|(px, py)| {
            let px = if flip_h { x + cx - (px - x) } else { px };
            let py = if flip_v { y + cy - (py - y) } else { py };
            (emu_f(px, dpi) as f32, emu_f(py, dpi) as f32)
        })
        .collect()
}

fn paint_elbow_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f32, f32)],
    sw: i32,
    color: [u8; 3],
) -> bool {
    fill_device_polyline(pts, sw, |px, py, cov| {
        blend(rgb, width, height, px, py, color, cov);
    })
}

/// 弯曲连接符。`curvedConnector2` 是一段三次贝塞尔，`curvedConnector3` 是带 `adj1` 的两段三次贝塞尔。
/// `curvedConnector4` / `curvedConnector5` 按同一套 ECMA-376 预设再加 `adj2` / `adj3` 的多段三次贝塞尔。
/// 不透明实线 1 或 2 像素仍走原来的对齐路径，可带翻转。虚线、箭头、圆头或方头、复合线、其它宽度或非直角旋转走近似路径。1 像素无像素偏移，2 像素半像素偏移，圆角接缝，平头线帽。
/// 控制点按 ECMA-376 预设几何做 EMU 整数运算后再换成分数像素。
fn paint_curve(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let ang = rot_radians(xfrm.attr("rot"))?;
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx == 0 && cy == 0 {
        return Err(unsupported());
    }
    let stroke = connector_stroke(pkg, part, sp, sp_pr, dpi)?;
    let stroke_f = stroke.width;
    if stroke_f <= 0.0 {
        return Err(unsupported());
    }
    let style = parse_line_style(sp_pr, stroke_f)?;
    let sw = stroke_f.round().max(0.0) as i32;
    let pts = curve_points(
        prst,
        x,
        y,
        cx,
        cy,
        flip_h,
        flip_v,
        elbow_adj(sp_pr, "adj1"),
        elbow_adj(sp_pr, "adj2"),
        elbow_adj(sp_pr, "adj3"),
        dpi,
    );
    if pts.is_empty() {
        return Err(unsupported());
    }
    let mid = (
        (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
        (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
    );
    let pts = rotate_pts(&pts, mid.0, mid.1, ang);
    let (box_x, box_y, box_w, box_h) = connector_box(x, y, cx, cy, stroke_f, dpi);
    paint_connector_stroke(
        pkg,
        part,
        rgb,
        width,
        height,
        dpi,
        &effects,
        ang,
        box_x,
        box_y,
        box_w,
        box_h,
        flip_h,
        flip_v,
        stroke,
        sp_pr,
        |rgb, color| {
            if style.exact_solid() && (sw == 1 || sw == 2) {
                if !paint_curve_line(rgb, width, height, &pts, sw, color) {
                    return Err(unsupported());
                }
                return Ok(());
            }
            let flat = flatten_beziers(&pts);
            paint_styled_polyline(rgb, width, height, &flat, stroke_f, &style, color);
            Ok(())
        },
    )
}

fn curve_points(
    prst: &str,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    flip_h: bool,
    flip_v: bool,
    adj1: i64,
    adj2: i64,
    adj3: i64,
    dpi: RenderDpi,
) -> Vec<(f32, f32)> {
    let w = cx;
    let h = cy;
    let raw = match prst {
        "curvedConnector2" => {
            let wd2 = w / 2;
            let hd2 = h / 2;
            vec![(0, 0), (wd2, 0), (w, hd2), (w, h)]
        }
        "curvedConnector3" => {
            let x2 = (w as i128 * adj1 as i128 / 100_000) as i64;
            let x1 = x2 / 2;
            let x3 = (w + x2) / 2;
            let hd4 = h / 4;
            let vc = h / 2;
            let y3 = (h as i128 * 3 / 4) as i64;
            vec![
                (0, 0),
                (x1, 0),
                (x2, hd4),
                (x2, vc),
                (x2, y3),
                (x3, h),
                (w, h),
            ]
        }
        "curvedConnector4" => {
            let x2 = (w as i128 * adj1 as i128 / 100_000) as i64;
            let x1 = x2 / 2;
            let x3 = (w + x2) / 2;
            let x4 = (x2 + x3) / 2;
            let x5 = (x3 + w) / 2;
            let y4 = (h as i128 * adj2 as i128 / 100_000) as i64;
            let y1 = y4 / 2;
            let y2 = y1 / 2;
            let y3 = (y1 + y4) / 2;
            let y5 = (h + y4) / 2;
            vec![
                (0, 0),
                (x1, 0),
                (x2, y2),
                (x2, y1),
                (x2, y3),
                (x4, y4),
                (x3, y4),
                (x5, y4),
                (w, y5),
                (w, h),
            ]
        }
        "curvedConnector5" => {
            let x3 = (w as i128 * adj1 as i128 / 100_000) as i64;
            let x6 = (w as i128 * adj3 as i128 / 100_000) as i64;
            let x1 = (x3 + x6) / 2;
            let x2 = x3 / 2;
            let x4 = (x3 + x1) / 2;
            let x5 = (x6 + x1) / 2;
            let x7 = (x6 + w) / 2;
            let y4 = (h as i128 * adj2 as i128 / 100_000) as i64;
            let y1 = y4 / 2;
            let y2 = y1 / 2;
            let y3 = (y1 + y4) / 2;
            let y5 = (h + y4) / 2;
            let y6 = (y5 + y4) / 2;
            let y7 = (y5 + h) / 2;
            vec![
                (0, 0),
                (x2, 0),
                (x3, y2),
                (x3, y1),
                (x3, y3),
                (x4, y4),
                (x1, y4),
                (x5, y4),
                (x6, y6),
                (x6, y5),
                (x6, y7),
                (x7, h),
                (w, h),
            ]
        }
        _ => return Vec::new(),
    };
    raw.into_iter()
        .map(|(px, py)| {
            let px = x + px;
            let py = y + py;
            let px = if flip_h { x + cx - (px - x) } else { px };
            let py = if flip_v { y + cy - (py - y) } else { py };
            (emu_f(px, dpi) as f32, emu_f(py, dpi) as f32)
        })
        .collect()
}

fn paint_curve_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f32, f32)],
    sw: i32,
    color: [u8; 3],
) -> bool {
    fill_device_beziers(pts, sw, |px, py, cov| {
        blend(rgb, width, height, px, py, color, cov);
    })
}

