// Windows 上不透明纯色页底与简单无描边矩形的覆盖取样。
// 页宽高先换成每英寸 576 单位；矩形坐标保留原始 EMU。
// 中间画布按两轴像素密度的较大值取整，再按分段权重取样到请求画布。
// 混合页只重画页底，不重采样已经画好的前景，也不改成品末行。

const MASTER_UNITS: i64 = 576;
const EMU_PER_INCH: i64 = 914_400;

/// 中间画布几何。页宽高是 576 单位，画布是像素。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CoverGeom {
    mw: i64,
    mh: i64,
    dpi: i64,
    iw: u32,
    ih: u32,
}

#[derive(Clone, Copy, Debug)]
struct CoverRect {
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    color: [u8; 3],
}

/// 与探针一致的四舍五入：半单位向上，符号按向下取整的除法处理。
fn round_div(num: i128, den: i128) -> i128 {
    debug_assert!(den > 0);
    floor_div(2 * num + den, 2 * den)
}

fn floor_div(num: i128, den: i128) -> i128 {
    debug_assert!(den > 0);
    if num >= 0 {
        num / den
    } else {
        -((-num + den - 1) / den)
    }
}

fn master_units(emu: i64) -> i64 {
    round_div(
        i128::from(emu) * i128::from(MASTER_UNITS),
        i128::from(EMU_PER_INCH),
    ) as i64
}

/// 用归一化页尺寸和请求画布计算中间 DPI 与中间画布。
fn cover_geom(cx: i64, cy: i64, out_w: u32, out_h: u32) -> Option<CoverGeom> {
    if cx <= 0 || cy <= 0 || out_w == 0 || out_h == 0 {
        return None;
    }
    let mw = master_units(cx);
    let mh = master_units(cy);
    if mw <= 0 || mh <= 0 {
        return None;
    }
    let dpi_x = round_div(i128::from(out_w) * i128::from(MASTER_UNITS), i128::from(mw));
    let dpi_y = round_div(i128::from(out_h) * i128::from(MASTER_UNITS), i128::from(mh));
    let dpi = dpi_x.max(dpi_y);
    if dpi <= 0 {
        return None;
    }
    let iw = round_div(i128::from(mw) * dpi, i128::from(MASTER_UNITS));
    let ih = round_div(i128::from(mh) * dpi, i128::from(MASTER_UNITS));
    if iw < 1 || ih < 1 || iw > i128::from(MAX_PX) || ih > i128::from(MAX_PX) {
        return None;
    }
    Some(CoverGeom {
        mw,
        mh,
        dpi: dpi as i64,
        iw: iw as u32,
        ih: ih as u32,
    })
}

/// 把原始 EMU 横坐标吸附到中间画布的整像素，结果以四分之一像素计。
fn device_x(geom: CoverGeom, x: i128) -> i64 {
    let num = i128::from(geom.iw) * x * i128::from(MASTER_UNITS);
    let den = i128::from(geom.mw) * i128::from(EMU_PER_INCH);
    (4 * round_div(num, den)).clamp(0, 4 * i128::from(geom.iw)) as i64
}

/// 纵坐标先按归一化页宽对应的比例吸附到整像素，再按比例高度与中间画布高度的差做四分之一像素补偿。
fn device_y(geom: CoverGeom, y: i128) -> i64 {
    let mw = i128::from(geom.mw);
    let mh = i128::from(geom.mh);
    let iw = i128::from(geom.iw);
    let ih = i128::from(geom.ih);
    let y_units = y * i128::from(MASTER_UNITS);
    let emu = i128::from(EMU_PER_INCH);
    let span = y_units * iw;
    let den = mw * emu;
    let phase = y_units * (ih * mw - mh * iw);
    let snapped = 4 * round_div(span, den);
    let compensate = floor_div(-4 * phase, mh * mw * emu);
    (snapped - compensate).clamp(0, 4 * ih) as i64
}

fn quarter_coverage(row: i64, y0: i64, y1: i64) -> i64 {
    let top = 4 * row;
    let bottom = 4 * (row + 1);
    (bottom.min(y1) - top.max(y0)).clamp(0, 4)
}

fn mix_over_white(fill: [u8; 3], coverage: i64) -> [u8; 3] {
    let mut out = [0u8; 3];
    for i in 0..3 {
        let src = (i64::from(fill[i]) * coverage + 2) / 4;
        let dst = 255 - (255 * coverage + 2) / 4;
        out[i] = (src + dst).clamp(0, 255) as u8;
    }
    out
}

fn mix_over_dest(ink: [u8; 3], dest: [u8; 3], coverage: i64) -> [u8; 3] {
    let alpha = (255 * coverage + 2) / 4;
    let mut out = [0u8; 3];
    for i in 0..3 {
        let src = (coverage * i64::from(ink[i]) + 2) / 4;
        let remain = ((255 - alpha) * i64::from(dest[i]) + 127) / 255;
        out[i] = (src + remain).clamp(0, 255) as u8;
    }
    out
}

fn paint_cover_rect(rgb: &mut [u8], geom: CoverGeom, rect: CoverRect) {
    if rect.cx <= 0 || rect.cy <= 0 {
        return;
    }
    let x = i128::from(rect.x);
    let y = i128::from(rect.y);
    let x0 = device_x(geom, x);
    let x1 = device_x(geom, x + i128::from(rect.cx));
    let y0 = device_y(geom, y);
    let y1 = device_y(geom, y + i128::from(rect.cy));
    let lo = (x0 / 4) as u32;
    let hi = (x1 / 4) as u32;
    if lo >= hi {
        return;
    }
    let width = geom.iw as usize;
    for row in 0..geom.ih {
        let cov = quarter_coverage(i64::from(row), y0, y1);
        if cov == 0 {
            continue;
        }
        for col in lo..hi {
            let i = (row as usize * width + col as usize) * 3;
            let dest = [rgb[i], rgb[i + 1], rgb[i + 2]];
            let out = mix_over_dest(rect.color, dest, cov);
            rgb[i..i + 3].copy_from_slice(&out);
        }
    }
}

/// 页底右、下边用归一化后的页宽高，不把原始 EMU 再量化一次。
fn page_bottom_q(geom: CoverGeom) -> i64 {
    let span = i128::from(geom.mh) * i128::from(geom.iw);
    let mw = i128::from(geom.mw);
    let end = 4 * round_div(span, mw) - floor_div(4 * (span - i128::from(geom.ih) * mw), mw);
    end.min(4 * i128::from(geom.ih)) as i64
}

/// 先铺白，再按归一化页框覆盖整页。
fn paint_cover_background(geom: CoverGeom, color: [u8; 3]) -> Vec<u8> {
    let mut rgb = vec![0u8; geom.iw as usize * geom.ih as usize * 3];
    fill(&mut rgb, WHITE);
    let y1 = page_bottom_q(geom);
    let width = geom.iw as usize;
    for row in 0..geom.ih {
        let cov = quarter_coverage(i64::from(row), 0, y1);
        if cov == 0 {
            continue;
        }
        let pixel = if cov == 4 {
            color
        } else {
            mix_over_white(color, cov)
        };
        for col in 0..geom.iw {
            let i = (row as usize * width + col as usize) * 3;
            rgb[i..i + 3].copy_from_slice(&pixel);
        }
    }
    rgb
}

fn u8_channel(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// 沿一轴做分段取样。源长度与目标相同时保持原值。
fn cover_sample_span(src_len: usize, dst_len: usize, dst: usize) -> (usize, usize) {
    (dst * src_len / dst_len, ((dst + 1) * src_len - 1) / dst_len)
}

fn cover_sample_weight(src_len: usize, dst_len: usize, dst: usize, src: usize) -> f64 {
    let c = src * dst_len - dst * src_len;
    if c < dst_len {
        1.0 - (c as f64 * c as f64) / (dst_len as f64 * src_len as f64)
    } else {
        1.0 - c as f64 / src_len as f64
    }
}

fn resample_cover_row(src: &[u8], dst: &mut [f64]) {
    let sw = src.len() / 3;
    let dw = dst.len() / 3;
    for (x, pixel) in dst.chunks_exact_mut(3).enumerate() {
        let (first, last) = cover_sample_span(sw, dw, x);
        for (sum, &channel) in pixel.iter_mut().zip(&src[first * 3..][..3]) {
            *sum = f64::from(channel);
        }
        for col in (first + 1)..=last {
            let weight = cover_sample_weight(sw, dw, x, col);
            for channel in 0..3 {
                let prev = f64::from(src[(col - 1) * 3 + channel]);
                let next = f64::from(src[col * 3 + channel]);
                pixel[channel] += (next - prev) * weight;
            }
        }
    }
}

/// 先横后纵取样，两轴都完成后再写入 8 位通道。
fn resample_cover(src: Vec<u8>, sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src;
    }
    let src_stride = sw as usize * 3;
    let dst_stride = dw as usize * 3;
    let mut out = vec![0u8; dst_stride * dh as usize];
    // 纵向权重只访问连续源行。保留相邻两行和累加行，不分配整页浮点矩阵。
    let mut prev = vec![0.0; dst_stride];
    let mut next = vec![0.0; dst_stride];
    let mut sum = vec![0.0; dst_stride];
    let mut cached = None;
    for (y, dest) in out.chunks_exact_mut(dst_stride).enumerate() {
        let (first, last) = cover_sample_span(sh as usize, dh as usize, y);
        if cached != Some(first) {
            resample_cover_row(&src[first * src_stride..][..src_stride], &mut prev);
        }
        sum.copy_from_slice(&prev);
        for row in (first + 1)..=last {
            resample_cover_row(&src[row * src_stride..][..src_stride], &mut next);
            let weight = cover_sample_weight(sh as usize, dh as usize, y, row);
            for ((total, &a), &b) in sum.iter_mut().zip(&prev).zip(&next) {
                *total += (b - a) * weight;
            }
            std::mem::swap(&mut prev, &mut next);
        }
        cached = Some(last);
        for (to, &from) in dest.iter_mut().zip(&sum) {
            *to = u8_channel(from);
        }
    }
    out
}

fn paint_cover_scene(geom: CoverGeom, bg: [u8; 3], rects: &[CoverRect]) -> Vec<u8> {
    let mut rgb = paint_cover_background(geom, bg);
    for rect in rects {
        paint_cover_rect(&mut rgb, geom, *rect);
    }
    rgb
}

fn cover_background_on_canvas(geom: CoverGeom, color: [u8; 3], width: u32, height: u32) -> Vec<u8> {
    // 纯色页底的每一行横向同色，只需在一列内完成覆盖和纵向取样。
    let y1 = page_bottom_q(geom);
    let column = (0..geom.ih)
        .flat_map(|row| mix_over_white(color, quarter_coverage(i64::from(row), 0, y1)))
        .collect();
    let column = resample_cover(column, 1, geom.ih, 1, height);
    let mut rgb = vec![0u8; width as usize * height as usize * 3];
    for (row, pixel) in rgb
        .chunks_exact_mut(width as usize * 3)
        .zip(column.as_chunks::<3>().0)
    {
        fill(row, *pixel);
    }
    rgb
}

/// 本页、版式、母版按既有继承选出不透明纯色。这一层写了页底但不是这种纯色时返回 `None`，由调用方走原路径。
fn resolve_opaque_solid_background(
    pkg: &Package,
    slide_part: &str,
    slide: &Element,
) -> Result<Option<[u8; 3]>, Error> {
    let layout_part = linked_part(pkg, slide_part, "/slideLayout")?;
    let layout_doc = match &layout_part {
        Some(part) => Some(super::list_pin::parse_part(pkg, part)?),
        None => None,
    };
    let master_part = match &layout_part {
        Some(part) => linked_part(pkg, part, "/slideMaster")?,
        None => None,
    };
    let master_doc = match &master_part {
        Some(part) => Some(super::list_pin::parse_part(pkg, part)?),
        None => None,
    };
    let theme_part = match &master_part {
        Some(part) => linked_part(pkg, part, "/theme")?,
        None => None,
    };
    let theme_doc = match &theme_part {
        Some(part) => Some(super::list_pin::parse_part(pkg, part)?),
        None => None,
    };
    let map = color_map(
        slide,
        layout_doc.as_ref().map(|doc| &doc.root),
        master_doc.as_ref().map(|doc| &doc.root),
    );
    let theme = theme_doc.as_ref().map(|doc| &doc.root);
    let layers: [(&str, &Element); 3] = [
        (slide_part, slide),
        (
            layout_part.as_deref().unwrap_or(""),
            layout_doc.as_ref().map(|doc| &doc.root).unwrap_or(slide),
        ),
        (
            master_part.as_deref().unwrap_or(""),
            master_doc.as_ref().map(|doc| &doc.root).unwrap_or(slide),
        ),
    ];
    for (idx, (_part, root)) in layers.iter().enumerate() {
        let has_doc = matches!(idx, 0)
            || (idx == 1 && layout_doc.is_some())
            || (idx == 2 && master_doc.is_some());
        if !has_doc {
            continue;
        }
        let Some(bg) = page_bg(root) else {
            continue;
        };
        if let Some(color) = resolve_bg(bg, map, theme) {
            return Ok(Some(color));
        }
        return Ok(None);
    }
    Ok(Some(WHITE))
}

fn xfrm_untransformed(xfrm: &Element) -> bool {
    xfrm.attr("rot").is_none_or(|raw| raw == "0")
        && !matches!(xfrm.attr("flipH"), Some("1" | "true" | "TRUE"))
        && !matches!(xfrm.attr("flipV"), Some("1" | "true" | "TRUE"))
}

fn shape_fill_plain(pkg: &Package, part: &str, sp: &Element, sp_pr: &Element) -> Option<[u8; 3]> {
    if uses_bg_fill(sp) {
        return None;
    }
    let fill = sp_pr.child_by_local("solidFill")?;
    if let Some(color) = opaque_rgb(fill) {
        return Some(color);
    }
    let clr = only_child(fill)?;
    if clr.local_name() != "schemeClr" || !color_is_plain(clr) {
        return None;
    }
    scheme_rgb(pkg, part, clr)
}

fn cover_rect_from_sp(pkg: &Package, part: &str, sp: &Element) -> Option<CoverRect> {
    if shape_ph(sp).is_some() || shape_has_text(sp) {
        return None;
    }
    let sp_pr = sp.child_by_local("spPr")?;
    if sp_pr.child_by_local("scene3d").is_some() || sp_pr.child_by_local("sp3d").is_some() {
        return None;
    }
    if !super::outer_shadow::effect_lst_is_supported_or_empty(sp_pr) {
        return None;
    }
    if !parse_shape_effects(pkg, part, sp_pr).ok()?.is_empty() {
        return None;
    }
    let geom = sp_pr.child_by_local("prstGeom")?;
    if geom.attr("prst") != Some("rect") {
        return None;
    }
    if !line_is_clear(sp_pr) {
        return None;
    }
    // 没有显式 `a:ln/a:noFill` 时，主题 `lnRef` 仍可能画出描边，不能当成简单无描边矩形。
    if sp_pr.child_by_local("ln").is_none()
        && sp.child_by_local("style").is_some_and(|style| {
            style
                .child_by_local("lnRef")
                .is_some_and(|r| r.attr("idx") != Some("0"))
        })
    {
        return None;
    }
    if sp.child_by_local("style").is_some_and(|style| {
        style
            .child_by_local("effectRef")
            .is_some_and(|r| r.attr("idx") != Some("0"))
    }) {
        return None;
    }
    let xfrm = sp_pr.child_by_local("xfrm")?;
    if !xfrm_untransformed(xfrm) {
        return None;
    }
    let (x, y, cx, cy) = xfrm_box(xfrm);
    if cx <= 0 || cy <= 0 {
        return None;
    }
    let color = shape_fill_plain(pkg, part, sp, sp_pr)?;
    Some(CoverRect {
        x,
        y,
        cx,
        cy,
        color,
    })
}

fn tree_is_cover_simple(
    pkg: &Package,
    part: &str,
    root: &Element,
    rects: &mut Vec<CoverRect>,
) -> bool {
    let Some(tree) = root
        .child_by_local("cSld")
        .and_then(|c| c.child_by_local("spTree"))
    else {
        return true;
    };
    collect_cover_shapes(pkg, part, tree, rects)
}

fn collect_cover_shapes(
    pkg: &Package,
    part: &str,
    el: &Element,
    rects: &mut Vec<CoverRect>,
) -> bool {
    for child in el.element_children() {
        if object_is_hidden(child) {
            continue;
        }
        match child.local_name() {
            "nvGrpSpPr" | "grpSpPr" | "extLst" => {}
            "sp" => {
                let Some(rect) = cover_rect_from_sp(pkg, part, child) else {
                    return false;
                };
                rects.push(rect);
            }
            _ => return false,
        }
    }
    true
}

fn inherited_trees_are_empty(
    pkg: &Package,
    slide_part: &str,
    slide: &Element,
) -> Result<bool, Error> {
    if !shows_master_shapes(slide) {
        return Ok(true);
    }
    let Some(layout_part) = linked_part(pkg, slide_part, "/slideLayout")? else {
        return Ok(true);
    };
    let layout = super::list_pin::parse_part(pkg, &layout_part)?;
    if shows_master_shapes(&layout.root) {
        if let Some(master_part) = linked_part(pkg, &layout_part, "/slideMaster")? {
            let mut master = super::list_pin::parse_part(pkg, &master_part)?;
            drop_inherited_placeholders(&mut master.root);
            let mut unused = Vec::new();
            if !tree_is_cover_simple(pkg, &master_part, &master.root, &mut unused)
                || !unused.is_empty()
            {
                return Ok(false);
            }
        }
    }
    let mut layout = layout;
    drop_inherited_placeholders(&mut layout.root);
    let mut unused = Vec::new();
    Ok(tree_is_cover_simple(pkg, &layout_part, &layout.root, &mut unused) && unused.is_empty())
}

/// Windows 覆盖路径。成功时写出目标画布；范围外返回 `Ok(None)`，由原路径继续。
fn try_paint_cover_page(
    pkg: &Package,
    slide_part: &str,
    slide: &Element,
    cx: i64,
    cy: i64,
    width: u32,
    height: u32,
    dpi: RenderDpi,
    hatch_scale: Option<u32>,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(bg) = resolve_opaque_solid_background(pkg, slide_part, slide)? else {
        return Ok(None);
    };
    let Some(geom) = cover_geom(cx, cy, width, height) else {
        return Ok(None);
    };
    let mut rects = Vec::new();
    let inherited_empty = inherited_trees_are_empty(pkg, slide_part, slide)?;
    let simple = inherited_empty && tree_is_cover_simple(pkg, slide_part, slide, &mut rects);
    if simple && !rects.is_empty() {
        let mid = paint_cover_scene(geom, bg, &rects);
        return Ok(Some(resample_cover(mid, geom.iw, geom.ih, width, height)));
    }
    if simple {
        return Ok(Some(cover_background_on_canvas(geom, bg, width, height)));
    }
    if (geom.iw != width || geom.ih != height) && inherited_empty {
        if let Some(frame) = ms1_textless_single_table_frame(slide) {
            if let Some(mid) =
                try_paint_ms1_intermediate_table(pkg, slide_part, frame, geom, bg, dpi)
            {
                return Ok(Some(resample_cover(mid, geom.iw, geom.ih, width, height)));
            }
        }
        if let Some(frame) = table_grid_textless_single_table_frame(slide) {
            if let Some(mid) =
                try_paint_table_grid_intermediate_table(pkg, slide_part, frame, geom, bg, dpi)
            {
                return Ok(Some(resample_cover(mid, geom.iw, geom.ih, width, height)));
            }
        }
    }
    let mut rgb = cover_background_on_canvas(geom, bg, width, height);
    let snapshot = rgb.clone();
    paint_inherited(
        pkg, slide_part, slide, &mut rgb, &snapshot, width, height, dpi,
    )?;
    paint_tree(
        pkg,
        slide_part,
        slide,
        &mut rgb,
        &snapshot,
        width,
        height,
        dpi,
        hatch_scale,
    )?;
    Ok(Some(rgb))
}

/// 在 59.8 中间画布上绘制纯色底和无字 Medium Style 1 表。失败时返回 `None`，由调用方走原路径。
fn try_paint_ms1_intermediate_table(
    pkg: &Package,
    slide_part: &str,
    frame: &Element,
    geom: CoverGeom,
    bg: [u8; 3],
    dpi: RenderDpi,
) -> Option<Vec<u8>> {
    let tbl = frame
        .child_by_local("graphic")
        .and_then(|g| g.child_by_local("graphicData"))
        .and_then(|d| d.child_by_local("tbl"))?;
    let xfrm = frame.child_by_local("xfrm")?;
    let mut mid = paint_cover_background(geom, bg);
    paint_table(
        pkg,
        slide_part,
        tbl,
        &mut mid,
        geom.iw,
        geom.ih,
        TableCanvas::Ms1Intermediate(geom),
        dpi,
        xfrm,
        &[],
    )
    .ok()?;
    Some(mid)
}

/// 在 59.8 中间画布上绘制纯色底和无字默认 Table Grid 表。失败时返回 `None`，由调用方走原路径。
fn try_paint_table_grid_intermediate_table(
    pkg: &Package,
    slide_part: &str,
    frame: &Element,
    geom: CoverGeom,
    bg: [u8; 3],
    dpi: RenderDpi,
) -> Option<Vec<u8>> {
    let tbl = frame
        .child_by_local("graphic")
        .and_then(|g| g.child_by_local("graphicData"))
        .and_then(|d| d.child_by_local("tbl"))?;
    let xfrm = frame.child_by_local("xfrm")?;
    let mut mid = paint_cover_background(geom, bg);
    paint_table(
        pkg,
        slide_part,
        tbl,
        &mut mid,
        geom.iw,
        geom.ih,
        TableCanvas::TableGridIntermediate(geom),
        dpi,
        xfrm,
        &[],
    )
    .ok()?;
    Some(mid)
}
