/// Windows 上已验证的单条 InkML 笔迹：正定位框、无旋转或翻转、等比画布、
/// 显式 himetric 或英寸不透明圆头笔。不满足时返回 false，调用方继续走原来的路径。
#[allow(clippy::too_many_arguments)]
fn try_paint_native_ink(
    pkg: &Package,
    root: &Element,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    box_x: i64,
    box_y: i64,
    box_cx: i64,
    box_cy: i64,
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (
            pkg, root, xfrm, chain, rgb, width, height, box_x, box_y, box_cx, box_cy,
        );
        false
    }
    #[cfg(windows)]
    {
        paint_native_ink_windows(
            pkg, root, xfrm, chain, rgb, width, height, box_x, box_y, box_cx, box_cy,
        )
    }
}

/// 非负 EMU 按 himetric 向上取整。负数不进入本切片。
#[cfg(any(windows, test))]
fn ink_ceil_himetric(emu: i64) -> Option<f64> {
    if emu < 0 {
        return None;
    }
    Some((emu / 360 + i64::from(emu % 360 != 0)) as f64)
}

/// 只收由两个绝对坐标组成的采样点，避免把其它通道或差分记号当作坐标。
#[cfg(any(windows, test))]
fn ink_trace_trunc(trace: &Element) -> Option<Vec<(i64, i64)>> {
    fn coord(raw: &str) -> Option<i64> {
        let value = raw.parse::<f64>().ok()?.trunc();
        let range = i64::MIN as f64..-(i64::MIN as f64);
        range.contains(&value).then_some(value as i64)
    }
    let mut pts = Vec::new();
    for pair in trace.text_content().split(',') {
        let mut fields = pair.split_whitespace();
        let x = coord(fields.next()?)?;
        let y = coord(fields.next()?)?;
        if fields.next().is_some() {
            return None;
        }
        pts.push((x, y));
    }
    (pts.len() >= 2).then_some(pts)
}

#[cfg(windows)]
fn ink_axis_span(pts: &[(i64, i64)], axis: usize) -> (i64, i64) {
    let mut lo = i64::MAX;
    let mut hi = i64::MIN;
    for pt in pts {
        let v = if axis == 0 { pt.0 } else { pt.1 };
        lo = lo.min(v);
        hi = hi.max(v);
    }
    (lo, hi)
}

/// 逻辑顶点保留该轴最小值：`lo + (v − lo) × 框长 / (hi − lo + 1)`。
#[cfg(any(windows, test))]
fn ink_logical_axis(v: i64, lo: i64, hi: i64, box_len: f64) -> f64 {
    let offset = i128::from(v) - i128::from(lo);
    let span = i128::from(hi) - i128::from(lo) + 1;
    lo as f64 + offset as f64 * box_len / span as f64
}

#[cfg(any(windows, test))]
fn ink_points_coincide(pts: &[(i64, i64)]) -> bool {
    pts.windows(2).all(|pair| pair[0] == pair[1])
}

#[cfg(any(windows, test))]
fn ink_width_himetric(val: f64, unit: &str) -> Option<f64> {
    if !val.is_finite() || val <= 0.0 {
        return None;
    }
    let width = match unit.trim().to_ascii_lowercase().as_str() {
        "himetric" => val,
        "in" | "inch" | "inches" => val * 2540.0,
        _ => return None,
    };
    width.is_finite().then_some(width)
}

#[cfg(any(windows, test))]
fn ink_canvas_scale(page_emu: i64, page_px: u32) -> Option<f64> {
    if page_emu <= 0 || page_px == 0 {
        return None;
    }
    let scale = f64::from(page_px) * 360.0 / page_emu as f64;
    scale.is_finite().then_some(scale).filter(|s| *s > 0.0)
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn paint_native_ink_windows(
    pkg: &Package,
    root: &Element,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    box_x: i64,
    box_y: i64,
    box_cx: i64,
    box_cy: i64,
) -> bool {
    if !chain.is_empty()
        || crate::xml::attr_is_true(xfrm, "flipH")
        || crate::xml::attr_is_true(xfrm, "flipV")
        || rot_radians(xfrm.attr("rot")).ok() != Some(0.0)
        || box_x < 0
        || box_y < 0
        || box_cx <= 0
        || box_cy <= 0
    {
        return false;
    }
    let traces: Vec<&Element> = ink_descendants(root)
        .into_iter()
        .filter(|el| el.local_name() == "trace")
        .collect();
    if traces.len() != 1 {
        return false;
    }
    let Some(pts) = ink_trace_trunc(traces[0]) else {
        return false;
    };
    let Some((width_h, color)) = ink_native_brush(root, traces[0].attr_local("brushRef")) else {
        return false;
    };
    let Some((page_cx, page_cy)) = slide_page_emu(pkg) else {
        return false;
    };
    let Some(scale_x) = ink_canvas_scale(page_cx, width) else {
        return false;
    };
    if page_cy <= 0
        || height == 0
        || i128::from(width) * i128::from(page_cy) != i128::from(height) * i128::from(page_cx)
    {
        return false;
    }
    // 取整后全部重合的已测笔迹不产生可见绘制，也不回退到旧路径再画一遍。
    if ink_points_coincide(&pts) {
        return true;
    }
    let Some(len_x) = ink_ceil_himetric(box_cx) else {
        return false;
    };
    let Some(len_y) = ink_ceil_himetric(box_cy) else {
        return false;
    };
    let Some(origin_x) = ink_ceil_himetric(box_x) else {
        return false;
    };
    let Some(origin_y) = ink_ceil_himetric(box_y).map(|y| y + 0.5) else {
        return false;
    };
    let (lo_x, hi_x) = ink_axis_span(&pts, 0);
    let (lo_y, hi_y) = ink_axis_span(&pts, 1);
    let logical: Vec<(f32, f32)> = pts
        .iter()
        .map(|&(x, y)| {
            (
                ink_logical_axis(x, lo_x, hi_x, len_x) as f32,
                ink_logical_axis(y, lo_y, hi_y, len_y) as f32,
            )
        })
        .collect();
    stroke_logical_ink(
        rgb,
        width,
        height,
        &logical,
        width_h as f32,
        color,
        scale_x as f32,
        (origin_x - lo_x as f64) as f32,
        (origin_y - lo_y as f64) as f32,
    )
}

/// 只接受显式 himetric 或英寸笔宽，以及不透明、圆头可画的笔刷属性。
#[cfg(windows)]
fn ink_native_brush(root: &Element, brush_ref: Option<&str>) -> Option<(f64, [u8; 3])> {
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
        let mut color = None;
        let mut width_h = None;
        for prop in ink_descendants(el) {
            if prop.local_name() != "brushProperty" {
                continue;
            }
            let name = prop.attr("name").unwrap_or("").to_ascii_lowercase();
            let value = prop.attr("value").unwrap_or("");
            match name.as_str() {
                "color" => {
                    color = Some(ink_color(value)?);
                }
                "width" => {
                    let raw_unit = prop.attr("units")?;
                    let parsed = value.parse::<f64>().ok()?;
                    width_h = Some(ink_width_himetric(parsed, raw_unit)?);
                }
                "transparency" => {
                    let t = value.parse::<f64>().ok()?;
                    if t != 0.0 {
                        return None;
                    }
                }
                "tip" => {
                    let tip = value.trim().to_ascii_lowercase();
                    if tip != "ellipse" && tip != "round" {
                        return None;
                    }
                }
                "rasterop" => {
                    if !value.trim().eq_ignore_ascii_case("copypen") {
                        return None;
                    }
                }
                "ignorepressure" | "antialiased" | "fittocurve" => {}
                _ => return None,
            }
        }
        found = Some((width_h?, color.unwrap_or([0, 0, 0])));
        if want.is_some() {
            break;
        }
    }
    found
}
