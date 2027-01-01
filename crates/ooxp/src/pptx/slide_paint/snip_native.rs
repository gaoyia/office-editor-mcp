#[cfg(windows)]
struct NativeSnipStroke {
    points: [(f32, f32); 8],
    pen: i32,
    color: [u8; 3],
}

/// 空心切角矩形的细描边。只接管已验证的两种默认预设，其余仍走原来的几何描边。
#[allow(clippy::too_many_arguments)]
fn try_paint_native_snip_stroke(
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
        let draw = || -> Option<NativeSnipStroke> {
            let geom = geom?;
            if !native_snip_has_default_adjustments(prst, geom)
                || !slide_part_is_slide(part)
                || !chain.is_empty()
                || shape_ph(sp).is_some()
                || uses_bg_fill(sp)
                || !effects.is_empty()
                || sp_pr.child_by_local("scene3d").is_some()
                || sp_pr.child_by_local("sp3d").is_some()
                || sp_pr.child_by_local("custGeom").is_some()
                || sp
                    .child_by_local("style")
                    .and_then(|style| style.child_by_local("effectRef"))
                    .is_some_and(|reference| reference.attr("idx") != Some("0"))
            {
                return None;
            }
            let mut fills = sp_pr.element_children().filter(|el| {
                matches!(
                    el.local_name(),
                    "noFill" | "solidFill" | "gradFill" | "pattFill" | "blipFill" | "grpFill"
                )
            });
            if fills.next()?.local_name() != "noFill" || fills.next().is_some() {
                return None;
            }
            let xf = sp_pr.child_by_local("xfrm")?;
            if crate::xml::attr_is_true(xf, "flipH")
                || crate::xml::attr_is_true(xf, "flipV")
                || rot_radians(xf.attr("rot")).ok()? != 0.0
            {
                return None;
            }
            let (page_cx, page_cy) = slide_page_emu(pkg)?;
            if !emu_axis_exact_px(page_cx, dpi, width) || !emu_axis_exact_px(page_cy, dpi, height) {
                return None;
            }
            let left = emu_edge_floor_half(x, dpi)?;
            let top = emu_edge_floor_half(y, dpi)?;
            let right = emu_edge_floor_half(x.checked_add(cx)?, dpi)?;
            let bottom = emu_edge_floor_half(y.checked_add(cy)?, dpi)?;
            if left < 2
                || top < 2
                || right > (width as i32) - 2
                || bottom > (height as i32) - 2
                || left >= right
                || top >= bottom
            {
                return None;
            }
            let ln = sp_pr.child_by_local("ln")?;
            let color = native_snip_color(ln)?;
            let pen = ln.attr("w")?.parse::<i64>().ok()?;
            let (pen_px, phase) = native_snip_pen(pen, dpi)?;
            let poly = preset_polygon(
                prst,
                f64::from(right - left),
                f64::from(bottom - top),
                Some(geom),
            )?;
            let poly: [(f64, f64); 8] = poly.try_into().ok()?;
            let points = poly.map(|(dx, dy)| {
                (
                    (f64::from(left) + phase + dx) as f32,
                    (f64::from(top) + phase + dy) as f32,
                )
            });
            Some(NativeSnipStroke {
                points,
                pen: pen_px,
                color,
            })
        };
        draw().is_some_and(|NativeSnipStroke { points, pen, color }| {
            stroke_device_closed_polygon(rgb, width, height, &points, pen, color)
        })
    }
}

#[cfg(windows)]
fn native_snip_has_default_adjustments(prst: &str, geom: &Element) -> bool {
    let defaults = match prst {
        "snip2DiagRect" => [0, 16_667],
        "snip2SameRect" => [16_667, 0],
        _ => return false,
    };
    let Some(list) = geom.child_by_local("avLst") else {
        return geom.element_children().next().is_none();
    };
    let mut seen = [false; 2];
    for guide in list.element_children() {
        let idx = match guide.attr("name") {
            Some("adj1") => 0,
            Some("adj2") => 1,
            _ => return false,
        };
        if guide.local_name() != "gd" || seen[idx] {
            return false;
        }
        seen[idx] = true;
        let Some(formula) = guide.attr("fmla") else {
            return false;
        };
        if formula
            .strip_prefix("val ")
            .and_then(|n| n.trim().parse::<i64>().ok())
            != Some(defaults[idx])
        {
            return false;
        }
    }
    true
}

#[cfg(windows)]
fn native_snip_color(ln: &Element) -> Option<[u8; 3]> {
    if !native_connector_line_is_plain(ln) {
        return None;
    }
    let mut fill = None;
    let mut dash = false;
    for child in ln.element_children() {
        match child.local_name() {
            "solidFill" if fill.is_none() => fill = Some(child),
            "prstDash" if !dash && child.attr("val") == Some("solid") => dash = true,
            _ => return None,
        }
    }
    let srgb = only_child(fill?)?;
    if srgb.local_name() != "srgbClr" {
        return None;
    }
    native_connector_srgb(srgb)
}

#[cfg(windows)]
fn native_snip_pen(emu: i64, dpi: RenderDpi) -> Option<(i32, f64)> {
    let prod = i128::from(emu) * i128::from(dpi.get() as u32);
    if !(1..(2 * 914_400 + 457_200)).contains(&prod) {
        return None;
    }
    let (pen, phase_width) = if native_connector_width_is_half(emu, dpi) {
        // 精确半值下，先收窄比例再量化笔宽；相位仍按双精度名义宽度。
        (
            native_connector_half_solid_pen(emu, dpi)?,
            native_connector_half_nominal(emu, dpi)?,
        )
    } else {
        let px = native_connector_round_width(emu, dpi)?;
        (px, px)
    };
    Some((pen, if phase_width % 2 == 0 { 0.0 } else { 0.5 }))
}
