/// Windows 上符合范围的连接符，按设备相位走原生 GDI＋描边。
/// 渐变、纯色与 `ltHorz` 图案分别检查启用条件；不满足或原生失败时返回 false，调用方继续走原来的路径。
#[allow(clippy::too_many_arguments)]
fn try_paint_native_connector(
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
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (
            pkg, part, sp, sp_pr, prst, chain, rgb, width, height, dpi, effects,
        );
        false
    }
    #[cfg(windows)]
    {
        paint_native_connector_windows(
            pkg, part, sp, sp_pr, prst, chain, rgb, width, height, dpi, effects,
        )
    }
}

#[cfg(windows)]
fn paint_native_connector_windows(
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
) -> bool {
    if (prst != "straightConnector1" && prst != "bentConnector2")
        || !slide_part_is_slide(part)
        || !chain.is_empty()
        || !effects.is_empty()
        || sp_pr.child_by_local("scene3d").is_some()
        || sp_pr.child_by_local("sp3d").is_some()
        || sp_pr.child_by_local("custGeom").is_some()
    {
        return false;
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return false;
    };
    if crate::xml::attr_is_true(xfrm, "flipH") {
        return false;
    }
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    if rot_radians(xfrm.attr("rot")).ok() != Some(0.0) {
        return false;
    }
    let (x, y, cx, cy) = xfrm_box(xfrm);
    if x < 0 || y < 0 || cx < 0 || cy < 0 {
        return false;
    }
    let bent = prst == "bentConnector2";
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return false;
    };
    if !native_connector_line_is_plain(ln) {
        return false;
    }
    let Some(pen_emu) = ln.attr("w").and_then(|raw| raw.parse::<i64>().ok()) else {
        return false;
    };
    if pen_emu <= 0 {
        return false;
    }
    let Some((page_cx, page_cy)) = slide_page_emu(pkg) else {
        return false;
    };
    if !emu_axis_exact_px(page_cx, dpi, width) || !emu_axis_exact_px(page_cy, dpi, height) {
        return false;
    }
    let Some(origin_x) = emu_edge_floor_half(x, dpi) else {
        return false;
    };
    let Some(origin_y) = emu_edge_floor_half(y, dpi) else {
        return false;
    };
    let span_x = emu_f(cx, dpi);
    let span_y = emu_f(cy, dpi);
    if !span_x.is_finite() || !span_y.is_finite() {
        return false;
    }
    let mut fills = ln.element_children().filter(|el| {
        matches!(
            el.local_name(),
            "solidFill" | "gradFill" | "noFill" | "pattFill" | "blipFill"
        )
    });
    let Some(fill) = fills.next() else {
        return false;
    };
    if fills.next().is_some() {
        return false;
    }
    if fill.local_name() == "pattFill" {
        if sp.local_name() != "cxnSp" || ln.child_by_local("grpFill").is_some() {
            return false;
        }
        return paint_native_connector_pattern(
            rgb, width, height, dpi, prst, flip_v, cx, cy, pen_emu, origin_x, origin_y, span_x,
            span_y, fill,
        );
    }
    // 渐变与纯色仍不处理垂直翻转，也不处理等宽高对角线。
    if flip_v {
        return false;
    }
    if bent {
        if cx == 0 || cy == 0 {
            return false;
        }
    } else if (cx == 0) == (cy == 0) {
        return false;
    }
    if fill.local_name() == "gradFill" {
        let Some((start, end, ang)) = native_connector_gradient_stops(fill, bent, cx) else {
            return false;
        };
        // 整像素线宽仍走原来的取整笔宽；精确半整数只接管水平直线和单折。
        let (pen, phase) = if let Some(pen_px) = native_connector_exact_width(pen_emu, dpi) {
            let phase = if pen_px % 2 == 1 { 0.5 } else { 0.0 };
            (f64::from(pen_px), phase)
        } else if native_connector_width_is_half(pen_emu, dpi) && (bent || cx != 0) {
            let raw = native_connector_raw_px(pen_emu, dpi);
            // 此处已用整数识别出半整数。以 2 为下界，不会因双精度换算略小于 2.5 而漏画。
            if !(2.0..=100_000.0).contains(&raw) {
                return false;
            }
            let Some(nominal) = native_connector_half_nominal(pen_emu, dpi) else {
                return false;
            };
            let phase = if nominal % 2 == 1 { 0.5 } else { 0.0 };
            (raw, phase)
        } else {
            return false;
        };
        let left = f64::from(origin_x) + phase;
        let top = f64::from(origin_y) + phase;
        let Some(brush) =
            native_connector_grad_brush(start, end, ang, left, top, span_x, span_y, pen, bent)
        else {
            return false;
        };
        let points = native_connector_points(left, top, span_x, span_y, bent);
        return stroke_device_connector(
            rgb,
            width,
            height,
            &points,
            pen as f32,
            DeviceConnectorBrush::Gradient(&brush),
        );
    }
    if fill.local_name() != "solidFill" {
        return false;
    }
    let Some(color) = only_child(fill).and_then(native_connector_srgb) else {
        return false;
    };
    // 非半整数仍按整数乘积就近取整；精确半整数的相位看双精度名义宽度，笔宽另按单精度比例。
    let (pen_px, phase_src) = if native_connector_width_is_half(pen_emu, dpi) {
        let Some(nominal) = native_connector_half_nominal(pen_emu, dpi) else {
            return false;
        };
        let Some(pen_px) = native_connector_half_solid_pen(pen_emu, dpi) else {
            return false;
        };
        (pen_px, nominal)
    } else {
        let Some(pen_px) = native_connector_round_width(pen_emu, dpi) else {
            return false;
        };
        (pen_px, pen_px)
    };
    let phase = if phase_src % 2 == 1 { 0.5 } else { 0.0 };
    let left = f64::from(origin_x) + phase;
    let top = f64::from(origin_y) + phase;
    let points = native_connector_points(left, top, span_x, span_y, bent);
    stroke_device_connector(
        rgb,
        width,
        height,
        &points,
        pen_px as f32,
        DeviceConnectorBrush::Solid(color),
    )
}

/// 本页直连接符的原生 `ltHorz` 描边。范围外返回 false，由旧路径继续画。
#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn paint_native_connector_pattern(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    prst: &str,
    flip_v: bool,
    cx: i64,
    cy: i64,
    pen_emu: i64,
    origin_x: i32,
    origin_y: i32,
    span_x: f64,
    span_y: f64,
    fill: &Element,
) -> bool {
    if prst != "straightConnector1" {
        return false;
    }
    let axis = (cx == 0) != (cy == 0);
    let diagonal = cx > 0 && cx == cy;
    if !axis && !diagonal {
        return false;
    }
    let Some(dpi_i) = native_connector_pattern_dpi(dpi) else {
        return false;
    };
    let Some((fg, bg)) = native_connector_lthorz(fill) else {
        return false;
    };
    let Some(pen_px) = native_connector_exact_width(pen_emu, dpi) else {
        return false;
    };
    let Some(rows) = native_connector_lthorz_rows(dpi_i, fg, bg) else {
        return false;
    };
    let phase = if pen_px % 2 == 1 { 0.5 } else { 0.0 };
    let left = f64::from(origin_x) + phase;
    let top = f64::from(origin_y) + phase;
    let points = native_connector_pattern_points(left, top, span_x, span_y, flip_v);
    stroke_device_connector(
        rgb,
        width,
        height,
        &points,
        pen_px as f32,
        DeviceConnectorBrush::TextureRows(&rows),
    )
}

#[cfg(windows)]
fn native_connector_line_is_plain(ln: &Element) -> bool {
    if ln.attr("cap").is_some_and(|cap| cap != "flat") {
        return false;
    }
    if ln.attr("cmpd").is_some_and(|cmpd| cmpd != "sng") {
        return false;
    }
    if ln.attr("algn").is_some_and(|algn| algn != "ctr") {
        return false;
    }
    if let Some(join) = ["round", "bevel", "miter"]
        .into_iter()
        .find(|name| ln.child_by_local(name).is_some())
    {
        if join != "round" {
            return false;
        }
    }
    if ln.child_by_local("prstDash")
        .is_some_and(|dash| dash.attr("val").is_some_and(|val| val != "solid"))
    {
        return false;
    }
    ln.child_by_local("custDash").is_none()
        && ln.child_by_local("headEnd").is_none()
        && ln.child_by_local("tailEnd").is_none()
}

#[cfg(windows)]
fn native_connector_width_is_half(emu: i64, dpi: RenderDpi) -> bool {
    if emu <= 0 {
        return false;
    }
    (i128::from(emu) * i128::from(dpi.get() as u32)) % 914_400 == 457_200
}

#[cfg(windows)]
fn native_connector_round_width(emu: i64, dpi: RenderDpi) -> Option<i32> {
    if emu <= 0 {
        return None;
    }
    let px = (i128::from(emu) * i128::from(dpi.get() as u32) + 457_200) / 914_400;
    i32::try_from(px.max(1)).ok().filter(|&px| px <= 100_000)
}

#[cfg(windows)]
fn native_connector_exact_width(emu: i64, dpi: RenderDpi) -> Option<i32> {
    if emu <= 0 {
        return None;
    }
    let prod = i128::from(emu) * i128::from(dpi.get() as u32);
    if prod % 914_400 != 0 {
        return None;
    }
    i32::try_from(prod / 914_400)
        .ok()
        .filter(|&px| (2..=100_000).contains(&px))
}

/// 每 EMU 的像素比例。先除后乘，不走 `RenderDpi::emu_to_px_f`。
#[cfg(windows)]
fn native_connector_px_scale(dpi: RenderDpi) -> f64 {
    dpi.get() / 914_400.0
}

/// 未取整的设备线宽：`emu * (dpi / 914400)`。
#[cfg(windows)]
fn native_connector_raw_px(emu: i64, dpi: RenderDpi) -> f64 {
    (emu as f64) * native_connector_px_scale(dpi)
}

/// 精确半整数的名义宽度，只用于相位：双精度比例乘源线宽后就近取整，至少 1。
#[cfg(windows)]
fn native_connector_half_nominal(emu: i64, dpi: RenderDpi) -> Option<i32> {
    if emu <= 0 {
        return None;
    }
    let px = (native_connector_raw_px(emu, dpi) + 0.5).floor();
    if !px.is_finite() {
        return None;
    }
    i32::try_from(px.max(1.0) as i64)
        .ok()
        .filter(|&px| px <= 100_000)
}

/// 精确半整数的纯色笔宽：先把比例收成单精度，再乘源线宽并就近取整，至少 1。
#[cfg(windows)]
fn native_connector_half_solid_pen(emu: i64, dpi: RenderDpi) -> Option<i32> {
    if emu <= 0 {
        return None;
    }
    let scale = native_connector_px_scale(dpi) as f32;
    let px = ((emu as f64) * f64::from(scale) + 0.5).floor();
    if !px.is_finite() {
        return None;
    }
    i32::try_from(px.max(1.0) as i64)
        .ok()
        .filter(|&px| px <= 100_000)
}

#[cfg(windows)]
fn native_connector_srgb(clr: &Element) -> Option<[u8; 3]> {
    if clr.local_name() != "srgbClr" || clr.element_children().next().is_some() {
        return None;
    }
    parse_rgb(clr.attr("val")?)
}

/// 解析原生渐变的两端色和轴向。线宽是否可画由调用方按整像素或精确半整数分别判断。
#[cfg(windows)]
fn native_connector_gradient_stops(
    grad: &Element,
    bent: bool,
    cx: i64,
) -> Option<([u8; 3], [u8; 3], i64)> {
    if grad.child_by_local("path").is_some() || grad.child_by_local("tileRect").is_some() {
        return None;
    }
    let lin = grad.child_by_local("lin")?;
    if !matches!(lin.attr("scaled"), Some("0" | "false")) {
        return None;
    }
    let ang: i64 = lin.attr("ang").unwrap_or("0").parse().ok()?;
    let deg = ang.rem_euclid(21_600_000);
    if !matches!(deg, 0 | 5_400_000 | 10_800_000 | 16_200_000) {
        return None;
    }
    let horizontal = deg == 0 || deg == 10_800_000;
    if !bent && ((cx == 0 && horizontal) || (cx != 0 && !horizontal)) {
        return None;
    }
    let stops: Vec<&Element> = grad
        .child_by_local("gsLst")?
        .element_children()
        .filter(|el| el.local_name() == "gs")
        .collect();
    if stops.len() != 2 {
        return None;
    }
    let mut parsed = [(0_i64, [0_u8; 3]); 2];
    for (i, stop) in stops.iter().enumerate() {
        let pos = stop.attr("pos").unwrap_or("0").parse::<i64>().ok()?;
        let clr = stop.element_children().next()?;
        if stop.element_children().nth(1).is_some() {
            return None;
        }
        parsed[i] = (pos, native_connector_srgb(clr)?);
    }
    parsed.sort_by_key(|item| item.0);
    if parsed[0].0 != 0 || parsed[1].0 != 100_000 {
        return None;
    }
    Some((parsed[0].1, parsed[1].1, deg))
}

#[cfg(windows)]
fn native_connector_grad_brush(
    start: [u8; 3],
    end: [u8; 3],
    ang: i64,
    mut left: f64,
    mut top: f64,
    span_x: f64,
    span_y: f64,
    pen: f64,
    bent: bool,
) -> Option<DeviceConnectorGrad> {
    let mut m11 = 0.0_f64;
    let mut m12 = 0.0_f64;
    let mut m21 = 0.0_f64;
    let mut m22 = 0.0_f64;
    match ang {
        0 => {
            m11 = (span_x + pen / 2.0) / 1024.0;
            m22 = m11;
        }
        5_400_000 => {
            m12 = (span_y + pen / 2.0) / 1024.0;
            m21 = -m12;
            if bent {
                top -= pen / 2.0;
            }
        }
        10_800_000 => {
            m11 = -(span_x + pen / 2.0) / 1024.0;
            m22 = m11;
            left += span_x + pen / 2.0;
        }
        16_200_000 => {
            m12 = -(span_y + pen / 2.0) / 1024.0;
            m21 = -m12;
            // 反向从同一渐变域的另一端出发。竖直直线域延伸到末端加半线宽；
            // 竖直折线域从原点上方半线宽延伸到末端，因此反向起点落在末端。
            top += span_y;
            if !bent {
                top += pen / 2.0;
            }
        }
        _ => return None,
    }
    if ![m11, m12, m21, m22, left, top]
        .into_iter()
        .all(f64::is_finite)
    {
        return None;
    }
    Some(DeviceConnectorGrad {
        start,
        end,
        m11: m11 as f32,
        m12: m12 as f32,
        m21: m21 as f32,
        m22: m22 as f32,
        dx: left as f32,
        dy: top as f32,
    })
}

#[cfg(windows)]
fn native_connector_points(
    left: f64,
    top: f64,
    span_x: f64,
    span_y: f64,
    bent: bool,
) -> Vec<(f32, f32)> {
    let mut points = vec![(left as f32, top as f32)];
    if bent {
        points.push(((left + span_x) as f32, top as f32));
    }
    points.push(((left + span_x) as f32, (top + span_y) as f32));
    points
}

#[cfg(windows)]
fn native_connector_pattern_dpi(dpi: RenderDpi) -> Option<u32> {
    let value = dpi.get();
    if value == 96.0 {
        Some(96)
    } else if value == 144.0 {
        Some(144)
    } else if value == 192.0 {
        Some(192)
    } else {
        None
    }
}

/// 只接受单独的 `ltHorz`，以及无变换的不透明 sRGB 前景和背景。
#[cfg(windows)]
fn native_connector_lthorz(fill: &Element) -> Option<([u8; 3], [u8; 3])> {
    if fill.attr("prst") != Some("ltHorz") {
        return None;
    }
    let mut fg = None;
    let mut bg = None;
    for child in fill.element_children() {
        match child.local_name() {
            "fgClr" if fg.is_none() => fg = only_child(child).and_then(native_connector_srgb),
            "bgClr" if bg.is_none() => bg = only_child(child).and_then(native_connector_srgb),
            _ => return None,
        }
        if (child.local_name() == "fgClr" && fg.is_none())
            || (child.local_name() == "bgClr" && bg.is_none())
        {
            return None;
        }
    }
    Some((fg?, bg?))
}

/// 以 96 DPI 页原点为相位，把 `ltHorz` 条带按输出行面积平均成设备纹理。
#[cfg(windows)]
fn native_connector_lthorz_rows(dpi: u32, fg: [u8; 3], bg: [u8; 3]) -> Option<Vec<[u8; 3]>> {
    if dpi == 0 || !(4 * dpi).is_multiple_of(96) {
        return None;
    }
    let period = 4 * dpi / 96;
    let mut rows = Vec::with_capacity(period as usize);
    for y in 0..period {
        rows.push(native_connector_lthorz_row(y, dpi, fg, bg)?);
    }
    Some(rows)
}

#[cfg(windows)]
fn native_connector_lthorz_row(y: u32, dpi: u32, fg: [u8; 3], bg: [u8; 3]) -> Option<[u8; 3]> {
    let dpi = i128::from(dpi);
    let y0 = i128::from(y) * 96;
    let y1 = i128::from(y + 1) * 96;
    let mut acc = [0_i128; 3];
    let mut t = y0;
    while t < y1 {
        let row = t / dpi;
        let next = y1.min((row + 1) * dpi);
        let weight = next - t;
        let color = if row % 4 == 0 { fg } else { bg };
        for (slot, channel) in acc.iter_mut().zip(color) {
            *slot += i128::from(channel) * weight;
        }
        t = next;
    }
    let span = y1 - y0;
    if span <= 0 {
        return None;
    }
    let mut out = [0_u8; 3];
    for (slot, sum) in out.iter_mut().zip(acc) {
        // 恰逢一半时进一，与 144 DPI 的 128 行一致。
        let rounded = (2 * sum + span) / (2 * span);
        *slot = u8::try_from(rounded).ok()?;
    }
    Some(out)
}

#[cfg(windows)]
fn native_connector_pattern_points(
    left: f64,
    top: f64,
    span_x: f64,
    span_y: f64,
    flip_v: bool,
) -> Vec<(f32, f32)> {
    let (y0, y1) = if flip_v {
        (top + span_y, top)
    } else {
        (top, top + span_y)
    };
    vec![(left as f32, y0 as f32), ((left + span_x) as f32, y1 as f32)]
}
