/// 矩形、椭圆、圆角矩形、常见多边形预设和里面的文字。描边、半透明或转角对不上的矩形整块留空，页继续画。不能求值的自定义路径或未打包官方定义的预设让整页失败。
fn paint_sp(
    pkg: &Package,
    part: &str,
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    hatch_scale: Option<u32>,
) -> Result<(), Error> {
    if shape_ph(sp).is_some() && slide_part_is_slide(part) && !PH_RESOLVED.with(|c| c.get()) {
        if let Some(resolved) = resolve_slide_placeholder(pkg, part, sp)? {
            PH_RESOLVED.with(|c| c.set(true));
            let painted = paint_sp(pkg, part, &resolved, chain, rgb, bg, width, height, dpi, None);
            PH_RESOLVED.with(|c| c.set(false));
            return painted;
        }
    }
    let Some(sp_pr) = sp.child_by_local("spPr") else {
        return Ok(());
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    match prst {
        "rect" => paint_rect(pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi, hatch_scale),
        "ellipse" => paint_ellipse(pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi),
        "roundRect" => paint_round(pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi),
        "line" | "lineInv" | "straightConnector1" => {
            paint_line(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)
        }
        "bentConnector2" | "bentConnector3" | "bentConnector4" | "bentConnector5" => {
            paint_elbow(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)
        }
        "curvedConnector2" | "curvedConnector3" | "curvedConnector4" | "curvedConnector5" => {
            paint_curve(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)
        }
        _ => paint_preset_geom(
            pkg, part, sp, sp_pr, prst, chain, rgb, bg, width, height, dpi,
        ),
    }
}

/// 常见多边形、圆角或切口圆角矩形、弧形、饼形、环形、块弧和常见标注预设：
/// 不透明纯色或没有颜色变换的主题色填充。
/// 顶点按默认或仅含 `val N` 的 adj 计算，可按 flip 与任意旋转绕框中心变换。
/// 环形按偶奇规则留出内孔。弧形的填充按扇形来画，有简单实线时另描弧线。
/// 带引出线的边框标注在有简单实线时画出引出线。
/// 两停点线性渐变（含非直角）和两停点 `circle`/`rect`/`shape` 路径渐变（`a:path`）以及 blipFill（简单拉伸、平铺或非负 fillRect 内缩）会画（含旋转或翻转，按局部框取样，残差不自动标通过）。正交正面相机下的顶棱台和常见挤出侧壁会画，残差不自动标通过；`scene3d` / `sp3d` 不再仅因此整页失败。不能求值的自定义路径或未打包官方定义的预设，整页失败。可解析的外阴影、常见发光和常见垂直映像会画在填充下面，残差不自动标通过。不透明的两种纯色预设图案会画，残差不自动标通过。常见柔化边缘会按半径模糊形状边缘。常见内阴影会按模糊、偏移和颜色叠在填充上。预设阴影会把 shdw1–shdw20 映射为已落地的外阴影并画在填充下面（含缩放或倾斜的预设）。带缩放或倾斜的外阴影和带缩放或倾斜的映像也会画。连接符上已覆盖的效果同样会画。
/// 简单描边可省略不画。
fn paint_preset_geom(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    prst: &str,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(());
    }
    let geom = sp_pr.child_by_local("prstGeom");
    if try_paint_native_funnel(
        pkg, part, sp, sp_pr, prst, chain, rgb, width, height, dpi, &effects, geom, x, y, cx, cy,
    ) || try_paint_native_snip_stroke(
        pkg, part, sp, sp_pr, prst, chain, rgb, width, height, dpi, &effects, geom, x, y, cx, cy,
    ) {
        let (tx, ty, tw, th) = (
            emu_px(x, dpi),
            emu_px(y, dpi),
            emu_px(cx, dpi),
            emu_px(cy, dpi),
        );
        if tw > 0 && th > 0 {
            paint_tx(pkg, part, sp, tx, ty, tw, th, rgb, width, height, dpi);
        }
        return Ok(());
    }
    let layers = if prst.is_empty() {
        super::geom_path::cust_geom_layers(sp_pr, wf, hf)?.ok_or_else(unsupported)?
    } else if let Some(shape) = preset_shape(prst, wf, hf, geom) {
        vec![super::geom_path::GeomLayer {
            rings: shape.rings,
            strokes: shape.strokes,
            fill: super::geom_path::FillShade::Norm,
        }]
    } else if let Some(result) = super::geom_path::official_preset_layers(prst, wf, hf, geom) {
        result?
    } else {
        return Err(unsupported());
    };
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let ang = rot_radians(xfrm.attr("rot"))?;
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let map_pts = |local: Vec<(f64, f64)>| -> Vec<(f64, f64)> {
        let mut pts = Vec::with_capacity(local.len());
        for (px, py) in local {
            let mut qx = xf + px;
            let mut qy = yf + py;
            if flip_h {
                qx = 2.0 * cxp - qx;
            }
            if flip_v {
                qy = 2.0 * cyp - qy;
            }
            pts.push(rotate_about(qx, qy, cxp, cyp, ang));
        }
        pts
    };
    let layers: Vec<super::geom_path::GeomLayer> = layers
        .into_iter()
        .map(|layer| super::geom_path::GeomLayer {
            rings: layer.rings.into_iter().map(&map_pts).collect(),
            strokes: layer.strokes.into_iter().map(&map_pts).collect(),
            fill: layer.fill,
        })
        .collect();
    paint_geom_layers(
        pkg, part, sp, sp_pr, rgb, bg, width, height, dpi, &effects, &layers, ang, xf, yf, wf, hf,
        flip_h, flip_v,
    )?;
    let (tx, ty, tw, th) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    if tw > 0 && th > 0 {
        paint_tx(pkg, part, sp, tx, ty, tw, th, rgb, width, height, dpi);
    }
    Ok(())
}

/// Windows 上，本页未编组、未变换的不透明纯色漏斗走原生曲线填充。
/// 条件不满足或 GDI+ 失败时返回 false，调用方继续走原来的折线路径。
#[allow(clippy::too_many_arguments)]
fn try_paint_native_funnel(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    prst: &str,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    geom: Option<&Element>,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (
            pkg, part, sp, sp_pr, prst, chain, rgb, width, height, dpi, effects, geom, x, y, cx, cy,
        );
        false
    }
    #[cfg(windows)]
    {
        if prst != "funnel"
            || !slide_part_is_slide(part)
            || !chain.is_empty()
            || shape_ph(sp).is_some()
            || uses_bg_fill(sp)
            || sp_pr.child_by_local("custGeom").is_some()
            || !effects.is_empty()
            || sp_pr.child_by_local("scene3d").is_some()
            || sp_pr.child_by_local("sp3d").is_some()
        {
            return false;
        }
        let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
            return false;
        };
        if crate::xml::attr_is_true(xfrm, "flipH") || crate::xml::attr_is_true(xfrm, "flipV") {
            return false;
        }
        if rot_radians(xfrm.attr("rot")).ok() != Some(0.0) {
            return false;
        }
        if x < 0 || y < 0 || cx <= 0 || cy <= 0 {
            return false;
        }
        let style = sp.child_by_local("style");
        let no_ref = |name| {
            style.and_then(|s| s.child_by_local(name)).is_none_or(|r| r.attr("idx") == Some("0"))
        };
        if !line_is_clear(sp_pr)
            || (sp_pr.child_by_local("ln").is_none() && !no_ref("lnRef"))
            || !no_ref("effectRef")
        {
            return false;
        }
        let Some(fill) = sp_pr.child_by_local("solidFill") else {
            return false;
        };
        if sp_pr.element_children().any(|el| {
            matches!(
                el.local_name(),
                "noFill" | "gradFill" | "blipFill" | "pattFill" | "grpFill"
            )
        }) {
            return false;
        }
        let Some(color) = opaque_rgb(fill) else {
            return false;
        };
        let Some((page_cx, page_cy)) = slide_page_emu(pkg) else {
            return false;
        };
        if !emu_axis_exact_px(page_cx, dpi, width) || !emu_axis_exact_px(page_cy, dpi, height) {
            return false;
        }
        let Some(left) = emu_edge_floor_half(x, dpi) else {
            return false;
        };
        let Some(top) = emu_edge_floor_half(y, dpi) else {
            return false;
        };
        let Some(right) = x.checked_add(cx).and_then(|v| emu_edge_floor_half(v, dpi)) else {
            return false;
        };
        let Some(bottom) = y.checked_add(cy).and_then(|v| emu_edge_floor_half(v, dpi)) else {
            return false;
        };
        let box_w = right - left;
        let box_h = bottom - top;
        if box_w <= 0 || box_h <= 0 {
            return false;
        }
        let Some(figures) =
            super::geom_path::funnel_curve_figures(f64::from(box_w), f64::from(box_h), geom)
        else {
            return false;
        };
        let ox = f64::from(left);
        let oy = f64::from(top);
        let device: Vec<Vec<DeviceFillSeg>> = figures
            .into_iter()
            .map(|figure| {
                figure
                    .into_iter()
                    .map(|seg| match seg {
                        super::geom_path::FunnelSeg::Line { from, to } => DeviceFillSeg::Line {
                            x1: (from.0 + ox) as f32,
                            y1: (from.1 + oy) as f32,
                            x2: (to.0 + ox) as f32,
                            y2: (to.1 + oy) as f32,
                        },
                        super::geom_path::FunnelSeg::Cubic { p0, p1, p2, p3 } => {
                            DeviceFillSeg::Cubic {
                                x1: (p0.0 + ox) as f32,
                                y1: (p0.1 + oy) as f32,
                                x2: (p1.0 + ox) as f32,
                                y2: (p1.1 + oy) as f32,
                                x3: (p2.0 + ox) as f32,
                                y3: (p2.1 + oy) as f32,
                                x4: (p3.0 + ox) as f32,
                                y4: (p3.1 + oy) as f32,
                            }
                        }
                    })
                    .collect()
            })
            .collect();
        fill_device_alternate_figures(rgb, width, height, &device, color)
    }
}

#[cfg(windows)]
fn slide_page_emu(pkg: &Package) -> Option<(i64, i64)> {
    let pres_part = opc::office_document_part(pkg).ok()?;
    let pres = super::list_pin::parse_part(pkg, &pres_part).ok()?;
    Some(super::picture::canvas_size(&pres.root))
}

fn preset_fill_color(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
) -> Result<Option<[u8; 3]>, Error> {
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(color) = opaque_rgb(fill) {
            return Ok(Some(color));
        }
        if let Some(clr) = only_child(fill) {
            if let Some((color, _alpha)) = color_rgba(pkg, part, clr) {
                // 半透明由 paint_geom_layers 的 fill_rings_rgba 处理；
                // 这里仍返回底色，供 3D 面/轮廓取样，不再整页 NI。
                return Ok(Some(color));
            }
        }
        return Err(unsupported());
    }
    if sp_pr.child_by_local("gradFill").is_some()
        || sp_pr.child_by_local("blipFill").is_some()
        || sp_pr.child_by_local("pattFill").is_some()
    {
        return Err(unsupported());
    }
    Ok(style_plain_fill(pkg, part, sp))
}

fn av_val(geom: Option<&Element>, name: &str, default: i64) -> i64 {
    let Some(geom) = geom else {
        return default;
    };
    let Some(av) = geom.child_by_local("avLst") else {
        return default;
    };
    for gd in av.element_children() {
        if gd.local_name() != "gd" {
            continue;
        }
        if gd.attr("name") != Some(name) {
            continue;
        }
        let Some(fmla) = gd.attr("fmla") else {
            continue;
        };
        let Some(rest) = fmla.strip_prefix("val ") else {
            continue;
        };
        if let Ok(v) = rest.trim().parse::<i64>() {
            return v;
        }
    }
    default
}

fn pin(v: i64, lo: i64, hi: i64) -> i64 {
    v.max(lo).min(hi)
}

struct PresetShape {
    rings: Vec<Vec<(f64, f64)>>,
    strokes: Vec<Vec<(f64, f64)>>,
}

fn preset_shape(prst: &str, w: f64, h: f64, geom: Option<&Element>) -> Option<PresetShape> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    if let Some(shape) = rounded_arc_or_callout(prst, w, h, geom) {
        return Some(shape);
    }
    let pts = preset_polygon(prst, w, h, geom)?;
    Some(PresetShape {
        rings: vec![pts],
        strokes: Vec::new(),
    })
}

fn filled_ring(pts: Vec<(f64, f64)>) -> PresetShape {
    PresetShape {
        rings: vec![pts],
        strokes: Vec::new(),
    }
}

fn simple_preset_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Option<([u8; 3], f64)> {
    if line_is_clear(sp_pr) {
        return None;
    }
    line_stroke(pkg, part, sp, sp_pr, dpi)
        .ok()
        .filter(|(_, width)| *width > 0.0)
}

const OOXML_CIRCLE: f64 = 21_600_000.0;

fn emu_rad(ang: f64) -> f64 {
    ang * std::f64::consts::PI / 10_800_000.0
}

fn choose(cond: f64, yes: f64, no: f64) -> f64 {
    if cond > 0.0 {
        yes
    } else {
        no
    }
}

/// Intersection of a ray at an OOXML angle (clockwise from 3 o'clock, y down)
/// with an axis-aligned ellipse of radii `rx`, `ry`.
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

fn sweep_between(st: f64, en: f64) -> f64 {
    let st = pin_ang(st);
    let en = pin_ang(en);
    let sw = en - st;
    if sw > 0.0 {
        sw
    } else {
        sw + OOXML_CIRCLE
    }
}

fn pin_ang(v: f64) -> f64 {
    v.clamp(0.0, 21_599_999.0)
}

fn ellipse_ring(cx: f64, cy: f64, rx: f64, ry: f64, clockwise: bool) -> Vec<(f64, f64)> {
    let n = arc_steps(rx, ry, OOXML_CIRCLE);
    let sign = if clockwise { 1.0 } else { -1.0 };
    (0..n)
        .map(|i| {
            let ang = sign * OOXML_CIRCLE * (i as f64) / (n as f64);
            ellipse_point(cx, cy, rx, ry, ang)
        })
        .collect()
}

fn pie_ring(w: f64, h: f64, st: f64, sw: f64) -> Vec<(f64, f64)> {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let mut pts = vec![ellipse_point(cx, cy, rx, ry, st)];
    append_arc(&mut pts, rx, ry, st, sw);
    pts.push((cx, cy));
    pts
}

fn rounded_arc_or_callout(
    prst: &str,
    w: f64,
    h: f64,
    geom: Option<&Element>,
) -> Option<PresetShape> {
    let ss = w.min(h);
    Some(match prst {
        "round1Rect" => filled_ring(round1_rect_poly(w, h, ss, geom)),
        "round2SameRect" => filled_ring(round2_same_rect_poly(w, h, ss, geom)),
        "round2DiagRect" => filled_ring(round2_diag_rect_poly(w, h, ss, geom)),
        "snipRoundRect" => filled_ring(snip_round_rect_poly(w, h, ss, geom)),
        "pie" => {
            let st = pin_ang(av_val(geom, "adj1", 0) as f64);
            let en = pin_ang(av_val(geom, "adj2", 16_200_000) as f64);
            filled_ring(pie_ring(w, h, st, sweep_between(st, en)))
        }
        "arc" => {
            let st = pin_ang(av_val(geom, "adj1", 16_200_000) as f64);
            let en = pin_ang(av_val(geom, "adj2", 0) as f64);
            let sw = sweep_between(st, en);
            let cx = w * 0.5;
            let cy = h * 0.5;
            let rx = w * 0.5;
            let ry = h * 0.5;
            let mut stroke = vec![ellipse_point(cx, cy, rx, ry, st)];
            append_arc(&mut stroke, rx, ry, st, sw);
            PresetShape {
                rings: vec![pie_ring(w, h, st, sw)],
                strokes: vec![stroke],
            }
        }
        "donut" => donut_shape(w, h, ss, geom),
        "blockArc" => filled_ring(block_arc_poly(w, h, ss, geom)),
        "wedgeRectCallout" => filled_ring(wedge_rect_callout_poly(w, h, ss, geom, false)),
        "wedgeRoundRectCallout" => filled_ring(wedge_rect_callout_poly(w, h, ss, geom, true)),
        "wedgeEllipseCallout" => filled_ring(wedge_ellipse_callout_poly(w, h, geom)),
        "borderCallout1" | "borderCallout2" | "borderCallout3" => {
            border_callout_shape(prst, w, h, geom)
        }
        _ => return None,
    })
}

fn corner_radius(ss: f64, adj: i64) -> f64 {
    let a = pin(adj, 0, 50_000) as f64 / 100_000.0;
    (ss * a).min(ss * 0.5)
}

fn round1_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let dx1 = corner_radius(ss, av_val(geom, "adj", 16_667));
    let x1 = (w - dx1).max(0.0);
    let mut pts = vec![(0.0, 0.0), (x1, 0.0)];
    append_arc(&mut pts, dx1, dx1, 16_200_000.0, 5_400_000.0);
    pts.push((w, h));
    pts.push((0.0, h));
    pts
}

fn round2_same_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let tx1 = corner_radius(ss, av_val(geom, "adj1", 16_667));
    let bx1 = corner_radius(ss, av_val(geom, "adj2", 0));
    let tx2 = (w - tx1).max(0.0);
    let by1 = (h - bx1).max(0.0);
    let mut pts = vec![(tx1, 0.0), (tx2, 0.0)];
    append_arc(&mut pts, tx1, tx1, 16_200_000.0, 5_400_000.0);
    pts.push((w, by1));
    append_arc(&mut pts, bx1, bx1, 0.0, 5_400_000.0);
    pts.push((bx1, h));
    append_arc(&mut pts, bx1, bx1, 5_400_000.0, 5_400_000.0);
    pts.push((0.0, tx1));
    append_arc(&mut pts, tx1, tx1, 10_800_000.0, 5_400_000.0);
    pts
}

fn round2_diag_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let x1 = corner_radius(ss, av_val(geom, "adj1", 16_667));
    let a = corner_radius(ss, av_val(geom, "adj2", 0));
    let x2 = (w - a).max(0.0);
    let y1 = (h - x1).max(0.0);
    let mut pts = vec![(x1, 0.0), (x2, 0.0)];
    append_arc(&mut pts, a, a, 16_200_000.0, 5_400_000.0);
    pts.push((w, y1));
    append_arc(&mut pts, x1, x1, 0.0, 5_400_000.0);
    pts.push((a, h));
    append_arc(&mut pts, a, a, 5_400_000.0, 5_400_000.0);
    pts.push((0.0, x1));
    append_arc(&mut pts, x1, x1, 10_800_000.0, 5_400_000.0);
    pts
}

fn snip_round_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let x1 = corner_radius(ss, av_val(geom, "adj1", 16_667));
    let dx2 = corner_radius(ss, av_val(geom, "adj2", 16_667));
    let x2 = (w - dx2).max(0.0);
    let mut pts = vec![(x1, 0.0), (x2, 0.0), (w, dx2), (w, h), (0.0, h), (0.0, x1)];
    append_arc(&mut pts, x1, x1, 10_800_000.0, 5_400_000.0);
    pts
}

fn donut_shape(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> PresetShape {
    let a = pin(av_val(geom, "adj", 25_000), 0, 50_000) as f64 / 100_000.0;
    let dr = ss * a;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let irx = (rx - dr).max(0.0);
    let iry = (ry - dr).max(0.0);
    let mut rings = vec![ellipse_ring(cx, cy, rx, ry, true)];
    if irx > 1e-6 && iry > 1e-6 {
        rings.push(ellipse_ring(cx, cy, irx, iry, false));
    }
    PresetShape {
        rings,
        strokes: Vec::new(),
    }
}

fn block_arc_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let st = pin_ang(av_val(geom, "adj1", 10_800_000) as f64);
    let en = pin_ang(av_val(geom, "adj2", 0) as f64);
    let sw = sweep_between(st, en);
    let a3 = pin(av_val(geom, "adj3", 25_000), 0, 50_000) as f64 / 100_000.0;
    let dr = ss * a3;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let irx = (rx - dr).max(0.0);
    let iry = (ry - dr).max(0.0);
    let mut pts = vec![ellipse_point(cx, cy, rx, ry, st)];
    append_arc(&mut pts, rx, ry, st, sw);
    pts.push(ellipse_point(cx, cy, irx, iry, en));
    append_arc(&mut pts, irx, iry, en, -sw);
    pts
}

fn wedge_rect_callout_poly(
    w: f64,
    h: f64,
    ss: f64,
    geom: Option<&Element>,
    rounded: bool,
) -> Vec<(f64, f64)> {
    let g = wedge_guides(w, h, geom);
    let u1 = if rounded {
        corner_radius(ss, av_val(geom, "adj3", 16_667))
    } else {
        0.0
    };
    if !rounded || u1 <= 1e-9 {
        return vec![
            (0.0, 0.0),
            (g.x1, 0.0),
            (g.xt, g.yt),
            (g.x2, 0.0),
            (w, 0.0),
            (w, g.y1),
            (g.xr, g.yr),
            (w, g.y2),
            (w, h),
            (g.x2, h),
            (g.xb, g.yb),
            (g.x1, h),
            (0.0, h),
            (0.0, g.y2),
            (g.xl, g.yl),
            (0.0, g.y1),
        ];
    }
    let u2 = (w - u1).max(0.0);
    let v2 = (h - u1).max(0.0);
    let mut pts = vec![(0.0, u1)];
    append_arc(&mut pts, u1, u1, 10_800_000.0, 5_400_000.0);
    pts.push((g.x1, 0.0));
    pts.push((g.xt, g.yt));
    pts.push((g.x2, 0.0));
    pts.push((u2, 0.0));
    append_arc(&mut pts, u1, u1, 16_200_000.0, 5_400_000.0);
    pts.push((w, g.y1));
    pts.push((g.xr, g.yr));
    pts.push((w, g.y2));
    pts.push((w, v2));
    append_arc(&mut pts, u1, u1, 0.0, 5_400_000.0);
    pts.push((g.x2, h));
    pts.push((g.xb, g.yb));
    pts.push((g.x1, h));
    pts.push((u1, h));
    append_arc(&mut pts, u1, u1, 5_400_000.0, 5_400_000.0);
    pts.push((0.0, g.y2));
    pts.push((g.xl, g.yl));
    pts.push((0.0, g.y1));
    pts
}

struct WedgeGuides {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
    xt: f64,
    yt: f64,
    xb: f64,
    yb: f64,
    xl: f64,
    yl: f64,
    xr: f64,
    yr: f64,
}

fn wedge_guides(w: f64, h: f64, geom: Option<&Element>) -> WedgeGuides {
    let dx_pos = w * av_val(geom, "adj1", -20_833) as f64 / 100_000.0;
    let dy_pos = h * av_val(geom, "adj2", 62_500) as f64 / 100_000.0;
    let hc = w * 0.5;
    let vc = h * 0.5;
    let x_pos = hc + dx_pos;
    let y_pos = vc + dy_pos;
    let dq = dx_pos * h / w.max(1e-12);
    let dz = dy_pos.abs() - dq.abs();
    let x1 = w * choose(dx_pos, 7.0, 2.0) / 12.0;
    let x2 = w * choose(dx_pos, 10.0, 5.0) / 12.0;
    let y1 = h * choose(dy_pos, 7.0, 2.0) / 12.0;
    let y2 = h * choose(dy_pos, 10.0, 5.0) / 12.0;
    let t1 = choose(dx_pos, 0.0, x_pos);
    let xl = choose(dz, 0.0, t1);
    let t2 = choose(dy_pos, x1, x_pos);
    let xt = choose(dz, t2, x1);
    let t3 = choose(dx_pos, x_pos, w);
    let xr = choose(dz, w, t3);
    let t4 = choose(dy_pos, x_pos, x1);
    let xb = choose(dz, t4, x1);
    let t5 = choose(dx_pos, y1, y_pos);
    let yl = choose(dz, y1, t5);
    let t6 = choose(dy_pos, 0.0, y_pos);
    let yt = choose(dz, t6, 0.0);
    let t7 = choose(dx_pos, y_pos, y1);
    let yr = choose(dz, y1, t7);
    let t8 = choose(dy_pos, y_pos, h);
    let yb = choose(dz, t8, h);
    WedgeGuides {
        x1,
        x2,
        y1,
        y2,
        xt,
        yt,
        xb,
        yb,
        xl,
        yl,
        xr,
        yr,
    }
}

fn wedge_ellipse_callout_poly(w: f64, h: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let dx_pos = w * av_val(geom, "adj1", -20_833) as f64 / 100_000.0;
    let dy_pos = h * av_val(geom, "adj2", 62_500) as f64 / 100_000.0;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let x_pos = cx + dx_pos;
    let y_pos = cy + dy_pos;
    // Official: pang = at2(dxPos*h, dyPos*w); start/end points use cos/sin (parametric).
    let pang_emu = (dy_pos * w).atan2(dx_pos * h) * 10_800_000.0 / std::f64::consts::PI;
    let st = pang_emu + 660_000.0;
    let en = pang_emu - 660_000.0;
    let (s1, c1) = emu_rad(st).sin_cos();
    let (s2, c2) = emu_rad(en).sin_cos();
    let (dx1, dy1) = (rx * c1, ry * s1);
    let (dx2, dy2) = (rx * c2, ry * s2);
    let st1 = dy1.atan2(dx1) * 10_800_000.0 / std::f64::consts::PI;
    let en1 = dy2.atan2(dx2) * 10_800_000.0 / std::f64::consts::PI;
    let sw1 = en1 - st1;
    let sw = if sw1 > 0.0 { sw1 } else { sw1 + OOXML_CIRCLE };
    let mut pts = vec![(x_pos, y_pos), (cx + dx1, cy + dy1)];
    append_arc(&mut pts, rx, ry, st1, sw);
    pts
}

fn border_callout_shape(prst: &str, w: f64, h: f64, geom: Option<&Element>) -> PresetShape {
    let point = |adj_y: &str, def_y: i64, adj_x: &str, def_x: i64| -> (f64, f64) {
        (
            w * av_val(geom, adj_x, def_x) as f64 / 100_000.0,
            h * av_val(geom, adj_y, def_y) as f64 / 100_000.0,
        )
    };
    let mut leader = vec![
        point("adj1", 18_750, "adj2", -8_333),
        point("adj3", 112_500, "adj4", -38_333),
    ];
    if prst != "borderCallout1" {
        leader = vec![
            point("adj1", 18_750, "adj2", -8_333),
            point("adj3", 18_750, "adj4", -16_667),
        ];
        if prst == "borderCallout2" {
            leader.push(point("adj5", 112_500, "adj6", -46_667));
        } else {
            leader.push(point("adj5", 100_000, "adj6", -16_667));
            leader.push(point("adj7", 112_963, "adj8", -8_333));
        }
    }
    PresetShape {
        rings: vec![vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]],
        strokes: vec![leader],
    }
}

fn fill_rings(rgb: &mut [u8], width: u32, height: u32, rings: &[Vec<(f64, f64)>], color: [u8; 3]) {
    fill_rings_rgba(rgb, width, height, rings, color, 255);
}

fn fill_rings_rgba(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[Vec<(f64, f64)>],
    color: [u8; 3],
    alpha: u8,
) {
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return;
    }
    if alpha == 255 {
        fill_poly_parts(rgb, width, height, &parts, color);
        return;
    }
    let Some((min_x, min_y, max_x, max_y)) = rings_pixel_bounds(&parts) else {
        return;
    };
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts);
            if cov == 0 {
                continue;
            }
            let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
            blend_src_over(rgb, width, height, px, py, color, cov);
        }
    }
}

fn fill_rings_pattern(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[Vec<(f64, f64)>],
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
    origin_x: f64,
    origin_y: f64,
) {
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pts in &parts {
        for p in *pts {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
    }
    if !min_x.is_finite() {
        return;
    }
    let min_x = min_x.floor() as i32 - 1;
    let max_x = max_x.ceil() as i32 + 1;
    let min_y = min_y.floor() as i32 - 1;
    let max_y = max_y.ceil() as i32 + 1;
    let dpi_f = dpi.get();
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(px as f64 + 0.5, py as f64 + 0.5, &parts);
            if cov > 0 {
                let lx = ((px as f64 + 0.5) - origin_x).floor() as i32;
                let ly = ((py as f64 + 0.5) - origin_y).floor() as i32;
                let (color, alpha) = patt.color_alpha_at(lx, ly, dpi_f);
                blend_pattern(rgb, width, height, px, py, color, alpha, cov);
            }
        }
    }
}

fn fill_rings_gradient(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[Vec<(f64, f64)>],
    grad: &LinearGrad,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) {
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return;
    }
    let Some((min_x, min_y, max_x, max_y)) = rings_pixel_bounds(&parts) else {
        return;
    };
    let gw = box_w.round().clamp(1.0, 100_000.0) as i32;
    let gh = box_h.round().clamp(1.0, 100_000.0) as i32;
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    let outline =
        shape_path_local_rings(grad, rings, box_x, box_y, box_w, box_h, ang, flip_h, flip_v);
    let translucent = grad_is_translucent(grad);
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts);
            if cov == 0 {
                continue;
            }
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let col = (lx - box_x).floor() as i32;
            let row = (ly - box_y).floor() as i32;
            if translucent {
                let (color, alpha) = grad_at_f_ex(grad, col, row, gw, gh, outline.as_deref());
                let a = alpha * (f64::from(cov) / 255.0);
                blend_f(rgb, width, height, px, py, color, a);
            } else {
                let (color, alpha) = grad_at_ex(grad, col, row, gw, gh, outline.as_deref());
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
    }
}

fn paint_rings_blip(
    pkg: &Package,
    part: &str,
    fill: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Result<(), Error> {
    if box_w <= 0.0 || box_h <= 0.0 {
        return Ok(());
    }
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return Ok(());
    }
    let Some((min_x, min_y, max_x, max_y)) = rings_pixel_bounds(&parts) else {
        return Ok(());
    };
    let Some(prepared) = prepare_blip_fill(pkg, part, fill, box_x, box_y, box_w, box_h, dpi)?
    else {
        return Ok(());
    };
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts);
            if cov == 0 {
                continue;
            }
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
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

fn rings_pixel_bounds(parts: &[&[(f64, f64)]]) -> Option<(i32, i32, i32, i32)> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pts in parts {
        for p in *pts {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
    }
    if !min_x.is_finite() {
        return None;
    }
    Some((
        min_x.floor() as i32 - 1,
        min_y.floor() as i32 - 1,
        max_x.ceil() as i32 + 1,
        max_y.ceil() as i32 + 1,
    ))
}

fn page_hatch_scale(emu: [i64; 2], pixels: [u32; 2], dpi: RenderDpi) -> Option<u32> {
    let d = dpi.get() as u32;
    (cfg!(windows)
        && matches!(d, 96 | 192 | 288 | 384 | 480 | 576)
        && pixels.into_iter().all(|px| (1..=4096).contains(&px))
        && emu.into_iter().zip(pixels).all(|(size, px)| {
            i128::from(size) * i128::from(d) == i128::from(px) * 914_400
        }))
    .then_some(d / 96)
}

#[cfg(windows)]
fn paint_page_hatch(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    [x0, y0, x1, y1]: [i64; 4],
    fill: &Element,
    patt: super::pattern_fill::PatternFill,
    scale: Option<u32>,
) -> bool {
    let Some(scale) = scale else { return false };
    if !["fgClr", "bgClr"].into_iter().all(|slot| {
        fill.child_by_local(slot).and_then(only_child).is_some_and(|clr| {
            clr.local_name() == "srgbClr" && clr.element_children().next().is_none()
        })
    }) {
        return false;
    }
    let Some(tile) = patt.prst.hatch_style().and_then(|style| {
        crate::xlsx::device_hatch_tile(style, patt.fg, patt.bg)
    }) else {
        return false;
    };
    let range = |a: i64, b: i64, limit: u32| {
        a.clamp(0, i64::from(limit)) as usize..b.clamp(0, i64::from(limit)) as usize
    };
    let xs = range(x0, x1, width);
    let scale = scale as usize;
    for y in range(y0, y1, height) {
        let row = &tile[y / scale % 8 * 8..][..8];
        for x in xs.clone() {
            let i = (y * width as usize + x) * 3;
            rgb[i..i + 3].copy_from_slice(&row[x / scale % 8]);
        }
    }
    true
}

#[cfg(not(windows))]
fn paint_page_hatch(
    _: &mut [u8],
    _: u32,
    _: u32,
    _: [i64; 4],
    _: &Element,
    _: super::pattern_fill::PatternFill,
    _: Option<u32>,
) -> bool {
    false
}

fn parse_patt_fill(
    pkg: &Package,
    part: &str,
    fill: &Element,
) -> Result<super::pattern_fill::PatternFill, Error> {
    let prst = fill.attr("prst").ok_or_else(unsupported)?;
    let prst = super::pattern_fill::PatternPreset::parse(prst).ok_or_else(unsupported)?;
    let (fg, fg_a) =
        patt_slot_color(pkg, part, fill.child_by_local("fgClr"))?.unwrap_or(([0, 0, 0], 255));
    let (bg, bg_a) =
        patt_slot_color(pkg, part, fill.child_by_local("bgClr"))?.unwrap_or(([255, 255, 255], 255));
    Ok(super::pattern_fill::PatternFill {
        prst,
        fg,
        bg,
        fg_a,
        bg_a,
    })
}

fn patt_slot_color(
    pkg: &Package,
    part: &str,
    slot: Option<&Element>,
) -> Result<Option<([u8; 3], u8)>, Error> {
    let Some(slot) = slot else {
        return Ok(None);
    };
    let Some(clr) = only_child(slot) else {
        return Err(unsupported());
    };
    color_rgba(pkg, part, clr).ok_or_else(unsupported).map(Some)
}

fn blend_pattern(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [u8; 3],
    alpha: u8,
    cov: u8,
) {
    let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
    if alpha == 255 {
        blend(rgb, width, height, x, y, color, cov);
    } else {
        blend_src_over(rgb, width, height, x, y, color, cov);
    }
}

fn paint_patt_box(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
) {
    paint_patt_covered(rgb, width, height, x, y, w, h, patt, dpi, |_, _| 255);
}

fn paint_patt_covered(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
    cover: impl Fn(i32, i32) -> u8,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let dpi_f = dpi.get();
    let x1 = x.saturating_add(w);
    let y1 = y.saturating_add(h);
    for py in y..y1 {
        for px in x..x1 {
            let cov = cover(px, py);
            if cov > 0 {
                let (color, alpha) = patt.color_alpha_at(px - x, py - y, dpi_f);
                blend_pattern(rgb, width, height, px, py, color, alpha, cov);
            }
        }
    }
}

fn fill_poly_parts(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[&[(f64, f64)]],
    color: [u8; 3],
) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pts in rings {
        for p in *pts {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
    }
    if !min_x.is_finite() {
        return;
    }
    let min_x = min_x.floor() as i32 - 1;
    let min_y = min_y.floor() as i32 - 1;
    let max_x = max_x.ceil() as i32 + 1;
    let max_y = max_y.ceil() as i32 + 1;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(px as f64 + 0.5, py as f64 + 0.5, rings);
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

fn poly_cover_rings(x: f64, y: f64, rings: &[&[(f64, f64)]]) -> u8 {
    let mut inside = false;
    let mut min_d = f64::INFINITY;
    for pts in rings {
        let mut j = pts.len() - 1;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[j];
            if ((a.1 > y) != (b.1 > y)) && (x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1 + 1e-15) + a.0)
            {
                inside = !inside;
            }
            min_d = min_d.min(dist_to_seg(x, y, a, b));
            j = i;
        }
    }
    if inside {
        if min_d >= 0.5 {
            255
        } else {
            ((min_d + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8
        }
    } else if min_d >= 0.5 {
        0
    } else {
        ((0.5 - min_d) * 255.0).round().clamp(0.0, 255.0) as u8
    }
}

fn preset_polygon(prst: &str, w: f64, h: f64, geom: Option<&Element>) -> Option<Vec<(f64, f64)>> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let ss = w.min(h);
    Some(match prst {
        "triangle" => {
            let adj = pin(av_val(geom, "adj", 50_000), 0, 100_000) as f64 / 100_000.0;
            vec![(w * adj, 0.0), (w, h), (0.0, h)]
        }
        "rtTriangle" => vec![(0.0, 0.0), (w, h), (0.0, h)],
        "diamond" | "flowChartDecision" => {
            vec![(w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h), (0.0, h / 2.0)]
        }
        "parallelogram" | "flowChartInputOutput" => {
            // Official @96 (t559u): adj fraction of ss, not w (top xmin 156 not 191).
            let adj = pin(av_val(geom, "adj", 25_000), 0, 100_000) as f64 / 100_000.0;
            let x = (ss * adj).min(w);
            vec![(x, 0.0), (w, 0.0), (w - x, h), (0.0, h)]
        }
        "trapezoid" => {
            // adj is fraction of ss; keep raw guide up to 100000 and cap by w/2.
            // Some diagram drawings store adj above the preset guide max 50000.
            let adj = pin(av_val(geom, "adj", 25_000), 0, 100_000) as f64 / 100_000.0;
            let x = (ss * adj).min(w / 2.0);
            vec![(x, 0.0), (w - x, 0.0), (w, h), (0.0, h)]
        }
        "flowChartProcess" => vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
        "flowChartExtract" => vec![(w / 2.0, 0.0), (w, h), (0.0, h)],
        "flowChartMerge" => vec![(0.0, 0.0), (w, 0.0), (w / 2.0, h)],
        "pentagon" => regular_poly(5, w, h),
        "hexagon" => {
            // Official Slide.Export @96 (t559u): adj is a fraction of ss (min
            // side), not w. w*adj made the top edge 191..384 vs official
            // 156..420 on a 384x240 box (ss*0.25=60).
            let adj = pin(av_val(geom, "adj", 25_000), 0, 50_000) as f64 / 100_000.0;
            let x = (ss * adj).min(w / 2.0);
            vec![
                (x, 0.0),
                (w - x, 0.0),
                (w, h / 2.0),
                (w - x, h),
                (x, h),
                (0.0, h / 2.0),
            ]
        }
        "heptagon" => regular_poly(7, w, h),
        "octagon" => {
            let adj = pin(av_val(geom, "adj", 29_289), 0, 50_000) as f64 / 100_000.0;
            let a = (ss * adj).min(w / 2.0).min(h / 2.0);
            vec![
                (a, 0.0),
                (w - a, 0.0),
                (w, a),
                (w, h - a),
                (w - a, h),
                (a, h),
                (0.0, h - a),
                (0.0, a),
            ]
        }
        "decagon" => regular_poly(10, w, h),
        "dodecagon" => regular_poly(12, w, h),
        "star4" => star_poly(4, w, h, av_val(geom, "adj", 12_500)),
        "star5" => star_poly(5, w, h, av_val(geom, "adj", 19_047)),
        "star6" => star_poly(6, w, h, av_val(geom, "adj", 28_868)),
        "star8" => star_poly(8, w, h, av_val(geom, "adj", 37_500)),
        "star16" => star_poly(16, w, h, av_val(geom, "adj", 37_500)),
        "star24" => star_poly(24, w, h, av_val(geom, "adj", 37_500)),
        "star32" => star_poly(32, w, h, av_val(geom, "adj", 37_500)),
        "plus" => plus_poly(w, h, ss, av_val(geom, "adj", 25_000)),
        "homePlate" => {
            let adj = pin(av_val(geom, "adj", 50_000), 0, 100_000) as f64 / 100_000.0;
            let tip = (ss * adj).min(w);
            let x = w - tip;
            vec![(0.0, 0.0), (x, 0.0), (w, h / 2.0), (x, h), (0.0, h)]
        }
        "chevron" => {
            // Official @96 (t559u): top runs to w-ss*adj (xmax~360), not w*adj (~288).
            // Same tip length as homePlate on ss.
            let adj = pin(av_val(geom, "adj", 50_000), 0, 100_000) as f64 / 100_000.0;
            let tip = (ss * adj).min(w);
            let x = w - tip;
            vec![
                (0.0, 0.0),
                (x, 0.0),
                (w, h / 2.0),
                (x, h),
                (0.0, h),
                (w - x, h / 2.0),
            ]
        }
        "rightArrow" => right_arrow_poly(w, h, ss, geom, false),
        "leftArrow" => mirror_h(right_arrow_poly(w, h, ss, geom, false), w),
        "upArrow" => mirror_v(swap_xy(right_arrow_poly(h, w, ss, geom, false)), h),
        "downArrow" => swap_xy(right_arrow_poly(h, w, ss, geom, false)),
        "leftRightArrow" => left_right_arrow_poly(w, h, ss, geom),
        "upDownArrow" => swap_xy(left_right_arrow_poly(h, w, ss, geom)),
        "quadArrow" => quad_arrow_poly(w, h, ss, geom),
        "notchedRightArrow" => right_arrow_poly(w, h, ss, geom, true),
        "lightningBolt" => lightning_poly(w, h),
        "snip1Rect" => {
            let a = snip_len(ss, av_val(geom, "adj", 16_667), w, h);
            vec![(0.0, 0.0), (w - a, 0.0), (w, a), (w, h), (0.0, h)]
        }
        // ECMA-376 Annex D presetShapeDefinitions: adj1 default 16667 (top),
        // adj2 default 0 (bottom). Empty avLst ≡ top snips only.
        "snip2SameRect" => {
            let a1 = snip_len(ss, av_val(geom, "adj1", 16_667), w, h);
            let a2 = snip_len(ss, av_val(geom, "adj2", 0), w, h);
            vec![
                (a1, 0.0),
                (w - a1, 0.0),
                (w, a1),
                (w, h - a2),
                (w - a2, h),
                (a2, h),
                (0.0, h - a2),
                (0.0, a1),
            ]
        }
        // Annex D: adj1 default 0 (TL/BR size), adj2 default 16667 (TR/BL).
        // Path snips top-right + bottom-left (not TL+BR).
        "snip2DiagRect" => {
            let a1 = snip_len(ss, av_val(geom, "adj1", 0), w, h);
            let a2 = snip_len(ss, av_val(geom, "adj2", 16_667), w, h);
            vec![
                (a1, 0.0),
                (w - a2, 0.0),
                (w, a2),
                (w, h - a1),
                (w - a1, h),
                (a2, h),
                (0.0, h - a2),
                (0.0, a1),
            ]
        }
        _ => return None,
    })
}

fn snip_len(ss: f64, adj: i64, w: f64, h: f64) -> f64 {
    let a = pin(adj, 0, 50_000) as f64 / 100_000.0;
    (ss * a).min(w).min(h)
}

fn regular_poly(n: u32, w: f64, h: f64) -> Vec<(f64, f64)> {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;
    (0..n)
        .map(|i| {
            let ang =
                -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / (n as f64);
            (cx + rx * ang.cos(), cy + ry * ang.sin())
        })
        .collect()
}

fn star_poly(n: u32, w: f64, h: f64, adj: i64) -> Vec<(f64, f64)> {
    let inner = pin(adj, 0, 50_000) as f64 / 50_000.0;
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;
    let count = n * 2;
    (0..count)
        .map(|i| {
            let ang = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (i as f64) / (n as f64);
            let r = if i % 2 == 0 { 1.0 } else { inner };
            (cx + rx * r * ang.cos(), cy + ry * r * ang.sin())
        })
        .collect()
}

fn plus_poly(w: f64, h: f64, ss: f64, adj: i64) -> Vec<(f64, f64)> {
    // adj 是从边到臂缘的内缩距离，相对 ss 的十万分之一；臂宽 = 边长 - 2 × 内缩。
    // 缺省 25000 时内缩为 ss/4，方形的臂宽为 ss/2。
    let a = pin(adj, 0, 50_000) as f64 / 100_000.0;
    let inset = (ss * a).min(w / 2.0).min(h / 2.0);
    let x1 = inset;
    let x2 = w - inset;
    let y1 = inset;
    let y2 = h - inset;
    vec![
        (x1, 0.0),
        (x2, 0.0),
        (x2, y1),
        (w, y1),
        (w, y2),
        (x2, y2),
        (x2, h),
        (x1, h),
        (x1, y2),
        (0.0, y2),
        (0.0, y1),
        (x1, y1),
    ]
}

fn right_arrow_poly(
    w: f64,
    h: f64,
    ss: f64,
    geom: Option<&Element>,
    notched: bool,
) -> Vec<(f64, f64)> {
    let a1 = pin(av_val(geom, "adj1", 50_000), 0, 100_000) as f64 / 100_000.0;
    let max2 = if ss > 0.0 {
        (100_000.0 * w / ss).min(100_000.0)
    } else {
        100_000.0
    };
    let a2 = pin(av_val(geom, "adj2", 50_000), 0, max2 as i64) as f64 / 100_000.0;
    let head = (ss * a2).min(w);
    let x1 = w - head;
    let shaft = (h * a1).min(h);
    let y1 = ((h - shaft) / 2.0).max(0.0);
    let y2 = h - y1;
    if notched && head < x1 {
        vec![
            (head, y1),
            (x1, y1),
            (x1, 0.0),
            (w, h / 2.0),
            (x1, h),
            (x1, y2),
            (head, y2),
            (0.0, h / 2.0),
        ]
    } else {
        vec![
            (0.0, y1),
            (x1, y1),
            (x1, 0.0),
            (w, h / 2.0),
            (x1, h),
            (x1, y2),
            (0.0, y2),
        ]
    }
}

fn left_right_arrow_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let a1 = pin(av_val(geom, "adj1", 50_000), 0, 100_000) as f64 / 100_000.0;
    let max2 = if ss > 0.0 {
        (50_000.0 * w / ss).min(50_000.0)
    } else {
        50_000.0
    };
    let a2 = pin(av_val(geom, "adj2", 50_000), 0, max2 as i64) as f64 / 100_000.0;
    let head = (ss * a2).min(w / 2.0);
    let x1 = head;
    let x2 = w - head;
    let shaft = (h * a1).min(h);
    let y1 = ((h - shaft) / 2.0).max(0.0);
    let y2 = h - y1;
    vec![
        (0.0, h / 2.0),
        (x1, 0.0),
        (x1, y1),
        (x2, y1),
        (x2, 0.0),
        (w, h / 2.0),
        (x2, h),
        (x2, y2),
        (x1, y2),
        (x1, h),
    ]
}

fn quad_arrow_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    // Preset guides: adj1 shaft thickness, adj2 arrowhead width, adj3 arrowhead
    // length (each as a fraction of ss). Pins follow the preset maxAdj chain.
    // Path must include the four inner corners; skipping them draws diagonal
    // chords across the empty quadrants and fills a blunt thick cross.
    let raw2 = av_val(geom, "adj2", 22_500);
    let a2 = pin(raw2, 0, 50_000) as f64 / 100_000.0;
    let max_adj1 = (raw2 * 2).clamp(0, 100_000);
    let raw1 = av_val(geom, "adj1", 22_500);
    let a1 = pin(raw1, 0, max_adj1) as f64 / 100_000.0;
    let max_adj3 = ((100_000 - max_adj1) / 2).max(0);
    let raw3 = av_val(geom, "adj3", 22_500);
    let a3 = pin(raw3, 0, max_adj3) as f64 / 100_000.0;
    // x1=ss*a3/100000, dx2=ss*a2/100000, dx3=ss*a1/200000
    let hl = (ss * a3).min(w / 2.0).min(h / 2.0);
    let hw = (ss * a2).min(w / 2.0).min(h / 2.0);
    let sh = (ss * a1 / 2.0).min(hw).min(w / 2.0).min(h / 2.0);
    let cx = w / 2.0;
    let cy = h / 2.0;
    vec![
        (cx, 0.0),
        (cx + hw, hl),
        (cx + sh, hl),
        (cx + sh, cy - sh),
        (w - hl, cy - sh),
        (w - hl, cy - hw),
        (w, cy),
        (w - hl, cy + hw),
        (w - hl, cy + sh),
        (cx + sh, cy + sh),
        (cx + sh, h - hl),
        (cx + hw, h - hl),
        (cx, h),
        (cx - hw, h - hl),
        (cx - sh, h - hl),
        (cx - sh, cy + sh),
        (hl, cy + sh),
        (hl, cy + hw),
        (0.0, cy),
        (hl, cy - hw),
        (hl, cy - sh),
        (cx - sh, cy - sh),
        (cx - sh, hl),
        (cx - hw, hl),
    ]
}



fn lightning_poly(w: f64, h: f64) -> Vec<(f64, f64)> {
    const UNIT: [(f64, f64); 11] = [
        (0.60, 0.00),
        (0.40, 0.36),
        (0.53, 0.36),
        (0.20, 0.76),
        (0.35, 0.76),
        (0.10, 1.00),
        (0.48, 0.62),
        (0.32, 0.62),
        (0.72, 0.28),
        (0.58, 0.28),
        (0.90, 0.00),
    ];
    UNIT.iter().map(|(x, y)| (w * x, h * y)).collect()
}

fn mirror_h(pts: Vec<(f64, f64)>, w: f64) -> Vec<(f64, f64)> {
    pts.into_iter().map(|(x, y)| (w - x, y)).collect()
}

fn mirror_v(pts: Vec<(f64, f64)>, h: f64) -> Vec<(f64, f64)> {
    pts.into_iter().map(|(x, y)| (x, h - y)).collect()
}

fn swap_xy(pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    pts.into_iter().map(|(x, y)| (y, x)).collect()
}

fn rgb_mask_cover(mask: &[u8], width: u32, height: u32, x: i32, y: i32) -> u8 {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return 0;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    mask[i].max(mask[i + 1]).max(mask[i + 2])
}

fn rgb_mask_bounds(mask: &[u8], width: u32, height: u32) -> Option<(i32, i32, i32, i32)> {
    let mut x0 = i32::MAX;
    let mut y0 = i32::MAX;
    let mut x1 = i32::MIN;
    let mut y1 = i32::MIN;
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            if rgb_mask_cover(mask, width, height, x, y) == 0 {
                continue;
            }
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some((x0, y0, x1, y1))
    }
}

