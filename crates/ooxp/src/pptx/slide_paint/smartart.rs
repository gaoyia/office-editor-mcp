fn paint_frame(
    pkg: &Package,
    slide_part: &str,
    frame: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(xfrm) = frame.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (x, y, w, h) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    if w <= 0 || h <= 0 {
        return Err(unsupported());
    }
    let Some(data) = frame
        .child_by_local("graphic")
        .and_then(|graphic| graphic.child_by_local("graphicData"))
    else {
        return Err(unsupported());
    };
    let uri = data.attr("uri").or_else(|| data.attr_local("uri"));
    if uri.is_some_and(|u| u.trim_end_matches('/') == crate::chart::CHARTEX_NS) {
        if let Some(chart) = data.child_by_local("chart") {
            paint_chartex(pkg, slide_part, chart, rgb, width, height, x, y, w, h, dpi);
        }
        return Ok(());
    }
    if let Some(chart) = data.child_by_local("chart") {
        return paint_chart(pkg, slide_part, chart, rgb, width, height, x, y, w, h, dpi);
    }
    if let Some(tbl) = data.child_by_local("tbl") {
        paint_table(
            pkg, slide_part, tbl, rgb, width, height, TableCanvas::Output { x, y }, dpi,
            xfrm, chain,
        )?;
        return Ok(());
    }
    let uri = data.attr("uri").or_else(|| data.attr_local("uri"));
    if uri.is_some_and(super::ole::is_ole_uri) {
        if let Some(pic) = super::ole::preview_pic(frame) {
            return blit_pic(pkg, slide_part, pic, chain, rgb, width, height, dpi, false);
        }
        return Err(unsupported());
    }
    if uri.is_some_and(crate::smartart::is_diagram_uri) {
        paint_smartart(pkg, slide_part, frame, rgb, width, height, dpi, x, y, w, h);
        return Ok(());
    }
    Err(unsupported())
}

fn paint_smartart(
    pkg: &Package,
    slide_part: &str,
    frame: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let ids = crate::smartart::rel_ids(frame);
    let Some(dm) = ids.dm.filter(|s| !s.is_empty()) else {
        return;
    };
    let Ok(data_part) = crate::opc::resolve_id(pkg, slide_part, &dm) else {
        return;
    };
    if paint_smartart_cache(
        pkg, slide_part, &data_part, rgb, width, height, dpi, x, y, w, h,
    ) {
        return;
    }
    if paint_smartart_dedicated(
        pkg,
        slide_part,
        &data_part,
        ids.lo.as_deref(),
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return;
    }
    paint_smartart_family(
        pkg,
        slide_part,
        &data_part,
        ids.lo.as_deref(),
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    );
}

/// 对不上专用回退时，按出图算法族画通用方块。
#[allow(clippy::too_many_arguments)]
fn paint_smartart_family(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    };
    let fill = theme_accent1(pkg).unwrap_or([0x4F, 0x81, 0xBD]);
    let stroke = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let uid = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo));
    let family = uid
        .as_deref()
        .map(crate::smartart::paint_family_of)
        .unwrap_or(crate::smartart::PaintFamily::ListSnake);
    let boxes = match family {
        crate::smartart::PaintFamily::Hierarchy => smartart_org_boxes(&nodes, x, y, w, h),
        crate::smartart::PaintFamily::Cycle => smartart_cycle_boxes(nodes.len(), x, y, w, h),
        crate::smartart::PaintFamily::Radial => smartart_radial_boxes(nodes.len(), x, y, w, h),
        crate::smartart::PaintFamily::ProcessLinear => {
            smartart_process_boxes(nodes.len(), x, y, w, h)
        }
        crate::smartart::PaintFamily::ProcessBend => smartart_bend_boxes(nodes.len(), x, y, w, h),
        crate::smartart::PaintFamily::Pyramid => smartart_pyramid_boxes(nodes.len(), x, y, w, h),
        crate::smartart::PaintFamily::Matrix => smartart_matrix_boxes(nodes.len(), x, y, w, h),
        crate::smartart::PaintFamily::ListSnake => smartart_snake_boxes(nodes.len(), x, y, w, h),
    };
    if matches!(family, crate::smartart::PaintFamily::Hierarchy) {
        paint_smartart_org_links(rgb, width, height, &nodes, &boxes, fill);
    }
    if matches!(family, crate::smartart::PaintFamily::Cycle) {
        paint_smartart_cycle_arrows(rgb, width, height, &boxes, fill);
    }
    if matches!(family, crate::smartart::PaintFamily::Radial) {
        paint_smartart_radial_links(rgb, width, height, &boxes, fill);
    }
    if matches!(
        family,
        crate::smartart::PaintFamily::ProcessLinear | crate::smartart::PaintFamily::ProcessBend
    ) {
        paint_smartart_process_links(rgb, width, height, &boxes, fill);
    }
    let ellipse = matches!(
        family,
        crate::smartart::PaintFamily::Cycle | crate::smartart::PaintFamily::Radial
    );
    let square = matches!(
        family,
        crate::smartart::PaintFamily::ListSnake
            | crate::smartart::PaintFamily::ProcessLinear
            | crate::smartart::PaintFamily::ProcessBend
            | crate::smartart::PaintFamily::Matrix
            | crate::smartart::PaintFamily::Pyramid
            | crate::smartart::PaintFamily::Hierarchy
    );
    for (node, (bx, by, bw, bh)) in nodes.iter().zip(boxes) {
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, stroke, 3, ellipse, square,
            &node.text, &fonts, None,
        );
    }
    true
}


#[allow(clippy::too_many_arguments)]
fn paint_sa_round_text(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    stroke: [u8; 3],
    stroke_px: i32,
    text: &str,
    fonts: &MinorFonts,
    label: [u8; 3],
    align: &str,
) {
    paint_smartart_node_ex(
        rgb, width, height, dpi, bx, by, bw, bh, fill, 255, stroke, stroke_px, false, false, "",
        fonts, None,
    );
    if text.is_empty() {
        return;
    }
    let pt = linear_process_font_pt(text, dpi, fonts, bw, bh, label, 0.15);
    paint_smartart_label(
        rgb, width, height, dpi, bx, by, bw, bh, text, fonts, label, "ctr", align, None, true,
        Some([0, 0, 0, 0]), Some(pt),
    );
}

fn sa_down_arrow_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let shaft = w * 0.35;
    let cx = x + w * 0.5;
    let head = (h * 0.45).min(h);
    let hy = y + h - head;
    vec![
        (cx - shaft, y),
        (cx + shaft, y),
        (cx + shaft, hy),
        (x + w, hy),
        (cx, y + h),
        (x, hy),
        (cx - shaft, hy),
    ]
}

fn paint_sa_rect_text(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    text: &str,
    fonts: &MinorFonts,
    label: [u8; 3],
) {
    fill_rect(rgb, width, height, bx, by, bw, bh, fill);
    if text.is_empty() {
        return;
    }
    let pt = linear_process_font_pt(text, dpi, fonts, bw, bh, label, 0.15);
    paint_smartart_label(
        rgb, width, height, dpi, bx, by, bw, bh, text, fonts, label, "ctr", "ctr", None, true,
        Some([0, 0, 0, 0]), Some(pt),
    );
}

fn sa_parallelogram_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let slant = (h * 0.9).min(w * 0.35);
    vec![
        (x + slant, y),
        (x + w, y),
        (x + w - slant, y + h),
        (x, y + h),
    ]
}

fn sa_left_right_arrow_poly(cx: f64, cy: f64, w: f64, h: f64, deg: f64) -> Vec<(f64, f64)> {
    let local = [
        (0.0, h * 0.5),
        (w * 0.22, 0.0),
        (w * 0.22, h * 0.28),
        (w * 0.78, h * 0.28),
        (w * 0.78, 0.0),
        (w, h * 0.5),
        (w * 0.78, h),
        (w * 0.78, h * 0.72),
        (w * 0.22, h * 0.72),
        (w * 0.22, h),
    ];
    let rad = deg.to_radians();
    let (s, c) = (rad.sin(), rad.cos());
    local
        .iter()
        .map(|(px, py)| {
            let dx = px - w * 0.5;
            let dy = py - h * 0.5;
            (cx + dx * c - dy * s, cy + dx * s + dy * c)
        })
        .collect()
}

fn stroke_sa_circle(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    color: [u8; 3],
) {
    if radius <= 1.0 {
        return;
    }
    let steps = 72;
    let mut prev = (cx + radius, cy);
    for i in 1..=steps {
        let ang = std::f64::consts::TAU * (i as f64) / (steps as f64);
        let next = (cx + radius * ang.cos(), cy + radius * ang.sin());
        paint_smartart_line(
            rgb,
            width,
            height,
            prev.0.round() as i32,
            prev.1.round() as i32,
            next.0.round() as i32,
            next.1.round() as i32,
            color,
        );
        prev = next;
    }
}

/// 无缓存 vList5：多个顶层节点纵向圆角矩形；单父节点带下级时左父右板。
#[allow(clippy::too_many_arguments)]
fn paint_vlist5_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "vList5") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let fw = f64::from(w);
    let fh = f64::from(h);
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            let pw = (fw * 0.36).round() as i32;
            let px = x;
            let py = y;
            paint_sa_round_text(
                rgb, width, height, dpi, px, py, pw, h, fill, white, thick,
                nodes[tops[0]].text.trim(), &fonts, label, "ctr",
            );
            let panel_x = x + (fw * 0.38).round() as i32;
            let panel_w = (fw * 0.60).round() as i32;
            let panel_h = (fh * 0.80).round() as i32;
            let panel_y = y + ((h - panel_h) / 2).max(0);
            let r = (panel_w.min(panel_h) as f64) / 6.0;
            let pts = right_round_rect_poly(
                f64::from(panel_x),
                f64::from(panel_y),
                f64::from(panel_w),
                f64::from(panel_h),
                r,
            );
            fill_poly(rgb, width, height, &pts, dml_tint(fill, 0.35));
            let mut lines = Vec::new();
            for &kid in &kids {
                let t = nodes[kid].text.trim();
                if !t.is_empty() {
                    lines.push(format!("\u{2022} {t}"));
                }
            }
            if !lines.is_empty() {
                let text = lines.join("\n");
                let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
                let pt = linear_process_font_pt(&text, dpi, &fonts, panel_w, panel_h, dark, 0.15);
                paint_smartart_label(
                    rgb, width, height, dpi, panel_x, panel_y, panel_w, panel_h, &text, &fonts,
                    dark, "ctr", "l", None, true, Some([0, 0, 0, 0]), Some(pt),
                );
            }
            return true;
        }
    }
    let n = tops.len() as f64;
    let node_w = fw * 0.36;
    let node_h = fh / (n + 0.05 * (n - 1.0).max(0.0));
    let gap = 0.05 * node_h;
    let ox = f64::from(x) + (fw - node_w) * 0.5;
    for (i, &ti) in tops.iter().enumerate() {
        let by = f64::from(y) + i as f64 * (node_h + gap);
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            ox.round() as i32,
            by.round() as i32,
            node_w.round() as i32,
            node_h.round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 hList9：顶层节点是圆加右侧矩形；单父节点时下级矩形纵向堆叠。
#[allow(clippy::too_many_arguments)]
fn paint_hlist9_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hList9") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let panel = dml_tint(fill, 0.35);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fw = f64::from(w);
    let fh = f64::from(h);
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            let diam = (fw * 0.31).min(fh * 0.42);
            let cx = f64::from(x) + fw * 0.14 + diam * 0.5;
            let cy = f64::from(y) + fh * 0.5;
            let bx = (cx - diam * 0.5).round() as i32;
            let by = (cy - diam * 0.5).round() as i32;
            let d = diam.round() as i32;
            paint_smartart_node_ex(
                rgb, width, height, dpi, bx, by, d, d, fill, 255, white, thick, true, false, "",
                &fonts, None,
            );
            let text = nodes[tops[0]].text.trim();
            if !text.is_empty() {
                let pt = linear_process_font_pt(text, dpi, &fonts, d, d, label, 0.15);
                paint_smartart_label(
                    rgb, width, height, dpi, bx, by, d, d, text, &fonts, label, "ctr", "ctr", None,
                    true, Some([0, 0, 0, 0]), Some(pt),
                );
            }
            let rx = (f64::from(x) + fw * 0.39).round() as i32;
            let rw = (fw * 0.47).round() as i32;
            let n = kids.len() as f64;
            let rh = fh / (n + 0.08 * (n - 1.0).max(0.0));
            let gap = 0.08 * rh;
            for (i, &kid) in kids.iter().enumerate() {
                let ry = f64::from(y) + i as f64 * (rh + gap);
                paint_smartart_node_ex(
                    rgb,
                    width,
                    height,
                    dpi,
                    rx,
                    ry.round() as i32,
                    rw,
                    rh.round() as i32,
                    panel,
                    255,
                    panel,
                    0,
                    false,
                    true,
                    "",
                    &fonts,
                    None,
                );
                let t = nodes[kid].text.trim();
                if t.is_empty() {
                    continue;
                }
                let pt = linear_process_font_pt(t, dpi, &fonts, rw, rh.round() as i32, dark, 0.15);
                paint_smartart_label(
                    rgb,
                    width,
                    height,
                    dpi,
                    rx,
                    ry.round() as i32,
                    rw,
                    rh.round() as i32,
                    t,
                    &fonts,
                    dark,
                    "ctr",
                    "l",
                    None,
                    true,
                    Some([0, 0, 0, 0]),
                    Some(pt),
                );
            }
            return true;
        }
    }
    let n = tops.len() as f64;
    let slot_w = fw / n;
    let diam = (slot_w * 0.40).min(fh * 0.28);
    let rect_w = slot_w * 0.60;
    let rect_h = diam;
    let oy = f64::from(y) + (fh - diam) * 0.5;
    for (i, &ti) in tops.iter().enumerate() {
        let sx = f64::from(x) + i as f64 * slot_w;
        let bx = sx.round() as i32;
        let by = oy.round() as i32;
        let d = diam.round() as i32;
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, d, d, fill, 255, white, thick, true, false, "",
            &fonts, None,
        );
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(text, dpi, &fonts, d, d, label, 0.1);
            paint_smartart_label(
                rgb, width, height, dpi, bx, by, d, d, text, &fonts, label, "ctr", "ctr", None,
                true, Some([0, 0, 0, 0]), Some(pt),
            );
        }
        let rx = (sx + diam * 0.80).round() as i32;
        let ry = (oy + diam * 0.40).round() as i32;
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            rx,
            ry,
            rect_w.round() as i32,
            rect_h.round() as i32,
            panel,
            255,
            panel,
            0,
            false,
            true,
            "",
            &fonts,
            None,
        );
    }
    true
}

/// 无缓存 vList2：顶层通栏圆角矩形，下级写成项目符号行。
#[allow(clippy::too_many_arguments)]
fn paint_vlist2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "vList2") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let mut rows: Vec<(bool, String)> = Vec::new();
    for &ti in &tops {
        rows.push((true, nodes[ti].text.trim().to_string()));
        for kid in smartart_children_ordered(&doc.root, &nodes, Some(nodes[ti].model_id.as_str())) {
            let t = nodes[kid].text.trim();
            if !t.is_empty() {
                rows.push((false, format!("\u{2022}{t}")));
            }
        }
    }
    if rows.is_empty() {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let units: f64 = rows.iter().map(|(bar, _)| if *bar { 1.0 } else { 0.64 }).sum();
    let gaps = 0.12 * (rows.len() as f64 - 1.0).max(0.0);
    let unit_h = f64::from(h) / (units + gaps);
    let mut oy = f64::from(y);
    for (bar, text) in rows {
        let rh = unit_h * if bar { 1.0 } else { 0.64 };
        if bar {
            paint_sa_round_text(
                rgb,
                width,
                height,
                dpi,
                x,
                oy.round() as i32,
                w,
                rh.round() as i32,
                fill,
                white,
                thick,
                &text,
                &fonts,
                label,
                "l",
            );
        } else if !text.is_empty() {
            let pt = linear_process_font_pt(&text, dpi, &fonts, w, rh.round() as i32, dark, 0.1);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                x,
                oy.round() as i32,
                w,
                rh.round() as i32,
                &text,
                &fonts,
                dark,
                "ctr",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
        oy += rh + unit_h * 0.12;
    }
    true
}

/// 无缓存 LinedList：横线加文字；单父节点时父文字在左、下级在右。
#[allow(clippy::too_many_arguments)]
fn paint_lined_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "LinedList") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let line = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            paint_smartart_line(rgb, width, height, x, y, x + w, y, line);
            let left_w = (f64::from(w) * 0.20).round() as i32;
            let parent = nodes[tops[0]].text.trim();
            if !parent.is_empty() {
                let pt = linear_process_font_pt(parent, dpi, &fonts, left_w, h, dark, 0.15);
                paint_smartart_label(
                    rgb, width, height, dpi, x, y, left_w, h, parent, &fonts, dark, "ctr", "l",
                    None, true, Some([0, 0, 0, 0]), Some(pt),
                );
            }
            let rx = x + (f64::from(w) * 0.215).round() as i32;
            let rw = w - (rx - x);
            let n = kids.len() as f64;
            let rh = f64::from(h) / n;
            for (i, &kid) in kids.iter().enumerate() {
                let ry = f64::from(y) + i as f64 * rh;
                if i > 0 {
                    paint_smartart_line(
                        rgb,
                        width,
                        height,
                        x + left_w,
                        ry.round() as i32,
                        x + w,
                        ry.round() as i32,
                        line,
                    );
                }
                let t = nodes[kid].text.trim();
                if t.is_empty() {
                    continue;
                }
                let pt = linear_process_font_pt(t, dpi, &fonts, rw, rh.round() as i32, dark, 0.15);
                paint_smartart_label(
                    rgb,
                    width,
                    height,
                    dpi,
                    rx,
                    ry.round() as i32,
                    rw,
                    rh.round() as i32,
                    t,
                    &fonts,
                    dark,
                    "ctr",
                    "l",
                    None,
                    true,
                    Some([0, 0, 0, 0]),
                    Some(pt),
                );
            }
            paint_smartart_line(rgb, width, height, x + left_w, y + h, x + w, y + h, line);
            return true;
        }
    }
    let n = tops.len() as f64;
    let rh = f64::from(h) / n;
    for (i, &ti) in tops.iter().enumerate() {
        let ry = f64::from(y) + i as f64 * rh;
        paint_smartart_line(
            rgb,
            width,
            height,
            x,
            ry.round() as i32,
            x + w,
            ry.round() as i32,
            line,
        );
        let t = nodes[ti].text.trim();
        if t.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(t, dpi, &fonts, w, rh.round() as i32, dark, 0.15);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            x,
            ry.round() as i32,
            w,
            rh.round() as i32,
            t,
            &fonts,
            dark,
            "ctr",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 lProcess1：多顶层横排；单父节点带下级时改纵向并画向下箭头。
#[allow(clippy::too_many_arguments)]
fn paint_lprocess1_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "lProcess1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let mut seq = tops.clone();
    let vertical = tops.len() == 1
        && !smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()))
            .is_empty();
    if vertical {
        seq.extend(smartart_children_ordered(
            &doc.root,
            &nodes,
            Some(nodes[tops[0]].model_id.as_str()),
        ));
    }
    let n = seq.len() as f64;
    if vertical {
        let node_w = f64::from(w) * 0.81;
        let node_h = f64::from(h) / (n + 0.35 * (n - 1.0).max(0.0));
        let gap = 0.35 * node_h;
        let ox = f64::from(x) + (f64::from(w) - node_w) * 0.5;
        for (i, &ti) in seq.iter().enumerate() {
            let by = f64::from(y) + i as f64 * (node_h + gap);
            let node_fill = if i == 0 { fill } else { dml_tint(fill, 0.45) };
            let node_label = if i == 0 {
                label
            } else {
                theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0])
            };
            paint_sa_round_text(
                rgb,
                width,
                height,
                dpi,
                ox.round() as i32,
                by.round() as i32,
                node_w.round() as i32,
                node_h.round() as i32,
                node_fill,
                white,
                thick,
                nodes[ti].text.trim(),
                &fonts,
                node_label,
                "ctr",
            );
            if i + 1 < seq.len() {
                let aw = node_h * 0.18;
                let ah = gap * 0.70;
                let ax = f64::from(x) + f64::from(w) * 0.5 - aw * 0.5;
                let ay = by + node_h + gap * 0.15;
                fill_poly(
                    rgb,
                    width,
                    height,
                    &sa_down_arrow_poly(ax, ay, aw, ah),
                    dml_tint(fill, 0.45),
                );
            }
        }
        return true;
    }
    let node_w = f64::from(w) / (n + 0.14 * (n - 1.0).max(0.0));
    let node_h = (node_w / 4.0).min(f64::from(h));
    let gap = 0.14 * node_w;
    let oy = f64::from(y) + (f64::from(h) - node_h) * 0.5;
    for (i, &ti) in seq.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (node_w + gap);
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            oy.round() as i32,
            node_w.round() as i32,
            node_h.round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 cycle6：圆角矩形沿圆周排列，背后画圆环，不画箭头。
#[allow(clippy::too_many_arguments)]
fn paint_cycle6_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "cycle6") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len();
    let node_h_ratio = 0.65;
    let span = std::f64::consts::TAU / n.max(1) as f64;
    let ratio = if n >= 2 {
        n as f64 * 1.35 / std::f64::consts::TAU
    } else {
        0.0
    };
    let mut min_cx = f64::INFINITY;
    let mut max_cx = f64::NEG_INFINITY;
    let mut min_cy = f64::INFINITY;
    let mut max_cy = f64::NEG_INFINITY;
    for i in 0..n {
        let ang = -std::f64::consts::FRAC_PI_2 + span * i as f64;
        min_cx = min_cx.min(ratio * ang.cos());
        max_cx = max_cx.max(ratio * ang.cos());
        min_cy = min_cy.min(ratio * ang.sin());
        max_cy = max_cy.max(ratio * ang.sin());
    }
    let unit_w = (max_cx - min_cx) + 1.0;
    let unit_h = (max_cy - min_cy) + node_h_ratio;
    let mut node_w = (f64::from(w) / unit_w).min(f64::from(h) / unit_h);
    if !node_w.is_finite() || node_w <= 0.0 {
        node_w = 12.0;
    }
    let node_h = node_w * node_h_ratio;
    let radius = ratio * node_w;
    let cx = f64::from(x) + f64::from(w) * 0.5 - (min_cx + max_cx) * 0.5 * node_w;
    let cy = f64::from(y) + f64::from(h) * 0.5 - (min_cy + max_cy) * 0.5 * node_w;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    if n >= 2 {
        stroke_sa_circle(rgb, width, height, cx, cy, radius, dml_tint(fill, 0.55));
    }
    for (i, &ti) in tops.iter().enumerate() {
        let ang = -std::f64::consts::FRAC_PI_2 + span * i as f64;
        let bx = (cx + radius * ang.cos() - node_w * 0.5).round() as i32;
        let by = (cy + radius * ang.sin() - node_h * 0.5).round() as i32;
        let text = smartart_default_label(&doc.root, &nodes, ti);
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            node_w.round() as i32,
            node_h.round() as i32,
            fill,
            white,
            thick,
            &text,
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 hierarchy3：多根横排；单根带下级时根在上、下级纵向浅底描边。
#[allow(clippy::too_many_arguments)]
fn paint_hierarchy3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hierarchy3") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            let root_w = f64::from(w) * 0.43;
            let root_h = root_w * 0.50;
            let rx = f64::from(x) + (f64::from(w) - root_w) * 0.5;
            paint_sa_round_text(
                rgb,
                width,
                height,
                dpi,
                rx.round() as i32,
                y,
                root_w.round() as i32,
                root_h.round() as i32,
                fill,
                white,
                thick,
                nodes[tops[0]].text.trim(),
                &fonts,
                label,
                "ctr",
            );
            let child_w = root_w * 0.80;
            let child_h = root_h;
            let gap = child_h * 0.25;
            let cx = f64::from(x) + f64::from(w) * 0.37;
            let spine_x = (rx + root_w * 0.20).round() as i32;
            let root_bottom = y + root_h.round() as i32;
            let mut last_mid = root_bottom;
            for (i, &kid) in kids.iter().enumerate() {
                let by = f64::from(root_bottom) + gap + i as f64 * (child_h + gap);
                let mid = (by + child_h * 0.5).round() as i32;
                paint_smartart_line(rgb, width, height, spine_x, last_mid, spine_x, mid, fill);
                paint_smartart_line(
                    rgb,
                    width,
                    height,
                    spine_x,
                    mid,
                    cx.round() as i32,
                    mid,
                    fill,
                );
                last_mid = mid;
                paint_smartart_node_ex(
                    rgb,
                    width,
                    height,
                    dpi,
                    cx.round() as i32,
                    by.round() as i32,
                    child_w.round() as i32,
                    child_h.round() as i32,
                    white,
                    255,
                    fill,
                    thick,
                    false,
                    false,
                    "",
                    &fonts,
                    None,
                );
                let t = nodes[kid].text.trim();
                if t.is_empty() {
                    continue;
                }
                let pt = linear_process_font_pt(
                    t,
                    dpi,
                    &fonts,
                    child_w.round() as i32,
                    child_h.round() as i32,
                    dark,
                    0.15,
                );
                paint_smartart_label(
                    rgb,
                    width,
                    height,
                    dpi,
                    cx.round() as i32,
                    by.round() as i32,
                    child_w.round() as i32,
                    child_h.round() as i32,
                    t,
                    &fonts,
                    dark,
                    "ctr",
                    "ctr",
                    None,
                    true,
                    Some([0, 0, 0, 0]),
                    Some(pt),
                );
            }
            return true;
        }
    }
    let n = tops.len() as f64;
    let node_w = f64::from(w) / (n + 0.25 * (n - 1.0).max(0.0));
    let node_h = (node_w * 0.67).min(f64::from(h));
    let gap = 0.25 * node_w;
    let oy = f64::from(y) + (f64::from(h) - node_h) * 0.5;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (node_w + gap);
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            oy.round() as i32,
            node_w.round() as i32,
            node_h.round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

fn smartart_fallback_nodes(
    pkg: &Package,
    data_part: &str,
) -> Option<(crate::xml::Document, Vec<SmartArtNode>, Vec<usize>)> {
    let bytes = pkg.get(data_part).ok()?;
    let doc = crate::xml::parse(bytes).ok()?;
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() {
        return None;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return None;
    }
    Some((doc, nodes, tops))
}

/// 无缓存 hList3：多顶层通栏表行；单父带下级时第一行是表头。
#[allow(clippy::too_many_arguments)]
fn paint_hlist3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hList3") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let gap = 2;
    let mut rows: Vec<usize> = tops.clone();
    let mut header_h = 0;
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            header_h = ((f64::from(h) * 0.30).round() as i32).max(8);
            rows = kids;
        }
    }
    if header_h > 0 {
        paint_sa_rect_text(
            rgb,
            width,
            height,
            dpi,
            x,
            y,
            w,
            header_h,
            fill,
            nodes[tops[0]].text.trim(),
            &fonts,
            label,
        );
    }
    let body_y = y + header_h;
    let body_h = h - header_h;
    let n = rows.len() as i32;
    let row_h = ((body_h - gap * (n - 1).max(0)) / n.max(1)).max(4);
    for (i, &ti) in rows.iter().enumerate() {
        let by = body_y + i as i32 * (row_h + gap);
        paint_sa_rect_text(
            rgb,
            width,
            height,
            dpi,
            x,
            by,
            w,
            row_h,
            fill,
            nodes[ti].text.trim(),
            &fonts,
            label,
        );
    }
    true
}

/// 无缓存 VerticalCircleList：左侧圆，右侧文字。
#[allow(clippy::too_many_arguments)]
fn paint_vertical_circle_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "VerticalCircleList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as f64;
    let row_h = f64::from(h) / n;
    let diam = (row_h * 0.85).min(f64::from(w) * 0.164).max(8.0);
    for (i, &ti) in tops.iter().enumerate() {
        let cy = f64::from(y) + (i as f64 + 0.5) * row_h;
        let cx = f64::from(x) + f64::from(w) * 0.043 + diam * 0.5;
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (cx - diam * 0.5).round() as i32,
            (cy - diam * 0.5).round() as i32,
            diam.round() as i32,
            diam.round() as i32,
            fill,
            fill,
            0,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tx = (cx + diam * 0.15).round() as i32;
        let tw = (f64::from(x + w) - f64::from(tx)).max(8.0).round() as i32;
        let th = diam.round() as i32;
        let ty = (cy - f64::from(th) * 0.5).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.1);
        paint_smartart_label(
            rgb, width, height, dpi, tx, ty, tw, th, text, &fonts, dark, "ctr", "l", None, true,
            Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

/// 无缓存 VerticalAccentList：每行文字下方一排平行四边形。
#[allow(clippy::too_many_arguments)]
fn paint_vertical_accent_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "VerticalAccentList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as f64;
    let text_h = f64::from(h) * 0.109;
    let bar_h = f64::from(h) * 0.027;
    let group_h = text_h + bar_h;
    let gap = f64::from(h) * 0.020;
    let total = n * group_h + (n - 1.0).max(0.0) * gap;
    let mut gy = f64::from(y) + (f64::from(h) - total) * 0.5;
    let left = f64::from(x) + f64::from(w) * 0.05;
    let row_w = f64::from(w) * 0.90;
    let bar_w = f64::from(w) * 0.120;
    let bar_step = f64::from(w) * 0.127;
    for &ti in &tops {
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(
                text,
                dpi,
                &fonts,
                row_w.round() as i32,
                text_h.round() as i32,
                dark,
                0.05,
            );
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                left.round() as i32,
                gy.round() as i32,
                row_w.round() as i32,
                text_h.round() as i32,
                text,
                &fonts,
                dark,
                "b",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
        let by = gy + text_h;
        for k in 0..7 {
            let pts = sa_parallelogram_poly(left + k as f64 * bar_step, by, bar_w, bar_h);
            fill_poly(rgb, width, height, &pts, fill);
        }
        gy += group_h + gap;
    }
    true
}

/// 无缓存 cycle7：三个节点时上、右下、左下，节点间双向箭头。
#[allow(clippy::too_many_arguments)]
fn paint_cycle7_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "cycle7") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let mut boxes = Vec::new();
    if tops.len() == 3 {
        boxes.push((0.312, 0.015, 0.377, 0.251));
        boxes.push((0.623, 0.734, 0.377, 0.251));
        boxes.push((0.000, 0.734, 0.377, 0.251));
    } else {
        let n = tops.len() as f64;
        let nw = 0.28;
        let nh = 0.20;
        for i in 0..tops.len() {
            let ang = -std::f64::consts::FRAC_PI_2
                + std::f64::consts::TAU * (i as f64) / n;
            boxes.push((
                0.50 + 0.32 * ang.cos() - nw * 0.5,
                0.50 + 0.32 * ang.sin() - nh * 0.5,
                nw,
                nh,
            ));
        }
    }
    let arrow_fill = dml_tint(fill, 0.45);
    for i in 0..boxes.len() {
        let (ax, ay, aw, ah) = boxes[i];
        let (bx, by, bw, bh) = boxes[(i + 1) % boxes.len()];
        let c1x = f64::from(x) + (ax + aw * 0.5) * f64::from(w);
        let c1y = f64::from(y) + (ay + ah * 0.5) * f64::from(h);
        let c2x = f64::from(x) + (bx + bw * 0.5) * f64::from(w);
        let c2y = f64::from(y) + (by + bh * 0.5) * f64::from(h);
        let mx = (c1x + c2x) * 0.5;
        let my = (c1y + c2y) * 0.5;
        let deg = (c2y - c1y).atan2(c2x - c1x).to_degrees();
        let aw_px = f64::from(w) * 0.197;
        let ah_px = f64::from(h) * 0.088;
        let pts = sa_left_right_arrow_poly(mx, my, aw_px, ah_px, deg);
        fill_poly(rgb, width, height, &pts, arrow_fill);
    }
    for (i, &ti) in tops.iter().enumerate() {
        let (rx, ry, rw, rh) = boxes[i];
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + rx * f64::from(w)).round() as i32,
            (f64::from(y) + ry * f64::from(h)).round() as i32,
            (rw * f64::from(w)).round() as i32,
            (rh * f64::from(h)).round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 SquareAccentList：横排文字加下方色条。
#[allow(clippy::too_many_arguments)]
fn paint_square_accent_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "SquareAccentList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as f64;
    let gap = f64::from(w) * 0.016;
    let col_w = (f64::from(w) - gap * (n - 1.0).max(0.0)) / n;
    let text_h = f64::from(h) * 0.091;
    let bar_h = f64::from(h) * 0.051;
    let oy = f64::from(y);
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (col_w + gap);
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(
                text,
                dpi,
                &fonts,
                col_w.round() as i32,
                text_h.round() as i32,
                dark,
                0.05,
            );
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                bx.round() as i32,
                oy.round() as i32,
                col_w.round() as i32,
                text_h.round() as i32,
                text,
                &fonts,
                dark,
                "b",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
        let bar_y = oy + text_h;
        fill_rect(
            rgb,
            width,
            height,
            bx.round() as i32,
            bar_y.round() as i32,
            col_w.round() as i32,
            bar_h.round() as i32,
            fill,
        );
        let sq = (bar_h * 0.62).max(3.0);
        fill_rect(
            rgb,
            width,
            height,
            bx.round() as i32,
            (bar_y + (bar_h - sq) * 0.5).round() as i32,
            sq.round() as i32,
            sq.round() as i32,
            white,
        );
    }
    true
}

/// 无缓存 lProcess2：通高圆角矩形横排。
#[allow(clippy::too_many_arguments)]
fn paint_lprocess2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "lProcess2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let node_w = f64::from(w) / (n + 0.08 * (n - 1.0).max(0.0));
    let gap = 0.08 * node_w;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (node_w + gap);
        let ix = bx.round() as i32;
        let iw = node_w.round() as i32;
        paint_smartart_node_ex(
            rgb, width, height, dpi, ix, y, iw, h, fill, 255, white, thick, false, false, "",
            &fonts, None,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, iw, h, label, 0.12);
        paint_smartart_label(
            rgb, width, height, dpi, ix, y, iw, h, text, &fonts, label, "t", "ctr", None, true,
            Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

/// 无缓存 BlockDescendingList：等宽块底边对齐，高度向右递减。
#[allow(clippy::too_many_arguments)]
fn paint_block_descending_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "BlockDescendingList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let node_w = f64::from(w) * 0.280;
    let gap = f64::from(w) * 0.026;
    let total = n * node_w + (n - 1.0).max(0.0) * gap;
    let ox = f64::from(x) + (f64::from(w) - total) * 0.5;
    let bottom = f64::from(y) + f64::from(h) * 0.968;
    for (i, &ti) in tops.iter().enumerate() {
        let t = if n <= 1.0 {
            0.0
        } else {
            i as f64 / (n - 1.0)
        };
        let nh = f64::from(h) * (0.941 - 0.232 * t);
        let bx = ox + i as f64 * (node_w + gap);
        let by = bottom - nh;
        let ix = bx.round() as i32;
        let iy = by.round() as i32;
        let iw = node_w.round() as i32;
        let ih = nh.round() as i32;
        fill_rect(rgb, width, height, ix, iy, iw, ih, fill);
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, iw, ih, label, 0.12);
        paint_smartart_label(
            rgb, width, height, dpi, ix, iy, iw, ih, text, &fonts, label, "t", "r", None, true,
            Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

/// 无缓存 radial2：左侧空心圆，右侧节点沿弧排列。
#[allow(clippy::too_many_arguments)]
fn paint_radial2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "radial2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let hub_d = (f64::from(w) * 0.360).min(f64::from(h) * 0.480);
    let hub_x = f64::from(x) + f64::from(w) * 0.003;
    let hub_y = f64::from(y) + (f64::from(h) - hub_d) * 0.5;
    fill_smartart_ellipse(
        rgb,
        width,
        height,
        hub_x.round() as i32,
        hub_y.round() as i32,
        hub_d.round() as i32,
        hub_d.round() as i32,
        fill,
        fill,
        0,
    );
    let node_d = (f64::from(w) * 0.216).min(f64::from(h) * 0.288);
    let n = tops.len();
    let mut centers = Vec::new();
    if n == 3 {
        centers.push((0.364 + 0.108, 0.000 + 0.144));
        centers.push((0.435 + 0.108, 0.356 + 0.144));
        centers.push((0.364 + 0.108, 0.712 + 0.144));
    } else {
        for i in 0..n {
            let t = if n <= 1 {
                0.5
            } else {
                i as f64 / (n as f64 - 1.0)
            };
            centers.push((0.72, 0.16 + 0.68 * t));
        }
    }
    let hcx = hub_x + hub_d * 0.5;
    let hcy = hub_y + hub_d * 0.5;
    for &(rx, ry) in &centers {
        let cx = f64::from(x) + rx * f64::from(w);
        let cy = f64::from(y) + ry * f64::from(h);
        paint_smartart_line(
            rgb,
            width,
            height,
            hcx.round() as i32,
            hcy.round() as i32,
            cx.round() as i32,
            cy.round() as i32,
            fill,
        );
    }
    for (i, &ti) in tops.iter().enumerate() {
        let (rx, ry) = centers[i];
        let cx = f64::from(x) + rx * f64::from(w);
        let cy = f64::from(y) + ry * f64::from(h);
        let bx = (cx - node_d * 0.5).round() as i32;
        let by = (cy - node_d * 0.5).round() as i32;
        let d = node_d.round() as i32;
        fill_smartart_ellipse(rgb, width, height, bx, by, d, d, fill, fill, 0);
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, d, d, label, 0.12);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, d, d, text, &fonts, label, "ctr", "ctr", None, true,
            Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

/// 无缓存 ReverseList：左右两块，上下环形箭头。只画前两个节点。
#[allow(clippy::too_many_arguments)]
fn paint_reverse_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "ReverseList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    // Office 把这两块转了 90 度。对象是 4:3，转完后宽高要按像素对调再除回相对值。
    let panel_w = f64::from(h) * 0.393;
    let panel_h = f64::from(w) * 0.482;
    let panel_y = f64::from(y) + f64::from(h) * 0.179;
    let left_x = f64::from(x) + f64::from(w) * 0.346 - panel_w * 0.5;
    let right_x = f64::from(x) + f64::from(w) * 0.654 - panel_w * 0.5;
    let arrow_w = (f64::from(w) * 0.308).round() as i32;
    let arrow_h = (f64::from(h) * 0.411).round() as i32;
    let arrow_x = (f64::from(x) + f64::from(w) * 0.346).round() as i32;
    smartart_paint_preset_fill(
        rgb,
        width,
        height,
        arrow_x,
        y,
        arrow_w,
        arrow_h,
        "circularArrow",
        None,
        fill,
        255,
        None,
        fill,
        0,
    );
    smartart_paint_preset_fill(
        rgb,
        width,
        height,
        arrow_x,
        (f64::from(y) + f64::from(h) * 0.589).round() as i32,
        arrow_w,
        arrow_h,
        "circularArrow",
        None,
        fill,
        255,
        Some("10800000"),
        fill,
        0,
    );
    let panels = [(left_x, tops.first().copied()), (right_x, tops.get(1).copied())];
    for (px, idx) in panels {
        let Some(ti) = idx else {
            continue;
        };
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            px.round() as i32,
            panel_y.round() as i32,
            panel_w.round() as i32,
            panel_h.round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 cycle4：四块扇形，前三个节点占左上、右上、右下。
#[allow(clippy::too_many_arguments)]
fn paint_cycle4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "cycle4") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let diam = f64::from(w.min(h)) * 0.86;
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let radius = diam * 0.5;
    let gap = 0.04;
    let wedges = [
        (std::f64::consts::PI + gap, std::f64::consts::PI * 1.5 - gap),
        (-std::f64::consts::FRAC_PI_2 + gap, -gap),
        (gap, std::f64::consts::FRAC_PI_2 - gap),
        (std::f64::consts::FRAC_PI_2 + gap, std::f64::consts::PI - gap),
    ];
    for (a0, a1) in wedges {
        fill_smartart_pie_wedge(rgb, width, height, cx, cy, radius, a0, a1, fill);
    }
    let arrow = (diam * 0.16).round() as i32;
    smartart_paint_preset_fill(
        rgb,
        width,
        height,
        (cx - f64::from(arrow) * 0.5).round() as i32,
        (cy - f64::from(arrow) * 0.7).round() as i32,
        arrow,
        arrow,
        "circularArrow",
        None,
        fill,
        255,
        None,
        fill,
        0,
    );
    let slots = [
        (cx - radius * 0.45, cy - radius * 0.45),
        (cx + radius * 0.45, cy - radius * 0.45),
        (cx + radius * 0.45, cy + radius * 0.45),
        (cx - radius * 0.45, cy + radius * 0.45),
    ];
    let tw = (radius * 0.55).round() as i32;
    for (i, &ti) in tops.iter().take(4).enumerate() {
        let (tx, ty) = slots[i];
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, tw, label, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (tx - f64::from(tw) * 0.5).round() as i32,
            (ty - f64::from(tw) * 0.5).round() as i32,
            tw,
            tw,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 VerticalCurvedList：左侧弧线与白圆，右侧横条。
#[allow(clippy::too_many_arguments)]
fn paint_vertical_curved_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "VerticalCurvedList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let row_h = f64::from(h) / n;
    let bar_h = row_h * 0.55;
    let circ = (row_h * 0.62).min(f64::from(w) * 0.188);
    let spine_x = f64::from(x) + f64::from(w) * 0.104;
    stroke_sa_circle(
        rgb,
        width,
        height,
        f64::from(x) - f64::from(w) * 0.35,
        f64::from(y) + f64::from(h) * 0.5,
        f64::from(h) * 0.67,
        fill,
    );
    for (i, &ti) in tops.iter().enumerate() {
        let cy = f64::from(y) + (i as f64 + 0.5) * row_h;
        let inset = if tops.len() >= 3 && i == 1 { 0.055 } else { 0.0 };
        let bx = spine_x + inset * f64::from(w);
        let bw = f64::from(w) * (0.886 - inset);
        fill_rect(
            rgb,
            width,
            height,
            bx.round() as i32,
            (cy - bar_h * 0.5).round() as i32,
            bw.round() as i32,
            bar_h.round() as i32,
            fill,
        );
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (spine_x - circ * 0.5).round() as i32,
            (cy - circ * 0.5).round() as i32,
            circ.round() as i32,
            circ.round() as i32,
            white,
            fill,
            2,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tx = (bx + circ * 0.55).round() as i32;
        let tw = (bw - circ * 0.6).max(8.0).round() as i32;
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            tw,
            bar_h.round() as i32,
            label,
            0.08,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            (cy - bar_h * 0.5).round() as i32,
            tw,
            bar_h.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 VerticalActionList：左侧色块，右侧白底描边。
#[allow(clippy::too_many_arguments)]
fn paint_vertical_action_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "VerticalActionList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.25).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let gap = f64::from(h) * 0.04;
    let row_h = (f64::from(h) - gap * (n - 1.0).max(0.0)) / n;
    let tab_w = f64::from(w) * 0.22;
    for (i, &ti) in tops.iter().enumerate() {
        let by = f64::from(y) + i as f64 * (row_h + gap);
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            x,
            by.round() as i32,
            w,
            row_h.round() as i32,
            white,
            255,
            fill,
            thick,
            false,
            false,
            "",
            &fonts,
            None,
        );
        fill_rect(
            rgb,
            width,
            height,
            x,
            by.round() as i32,
            tab_w.round() as i32,
            row_h.round() as i32,
            fill,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            tab_w.round() as i32,
            row_h.round() as i32,
            label,
            0.1,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            x,
            by.round() as i32,
            tab_w.round() as i32,
            row_h.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 hierarchy4：多顶层通高横排；单根带下级时根在上、下级分列。
#[allow(clippy::too_many_arguments)]
fn paint_hierarchy4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hierarchy4") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let mut cols = tops.clone();
    let mut top_h = 0;
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            top_h = ((f64::from(h) * 0.28).round() as i32).max(8);
            paint_sa_round_text(
                rgb,
                width,
                height,
                dpi,
                x,
                y,
                w,
                top_h,
                fill,
                white,
                thick,
                nodes[tops[0]].text.trim(),
                &fonts,
                label,
                "ctr",
            );
            cols = kids;
        }
    }
    let n = cols.len() as f64;
    let gap = f64::from(w) * 0.05;
    let col_w = (f64::from(w) - gap * (n - 1.0).max(0.0)) / n;
    let body_y = y + top_h + if top_h > 0 { 6 } else { 0 };
    let body_h = h - (body_y - y);
    for (i, &ti) in cols.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (col_w + gap);
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            body_y,
            col_w.round() as i32,
            body_h,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 process4：通栏分段，前几项底部带向下箭头。
#[allow(clippy::too_many_arguments)]
fn paint_process4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "process4") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let gap = f64::from(h) * 0.04;
    let row_h = (f64::from(h) - gap * (n - 1.0).max(0.0)) / n;
    for (i, &ti) in tops.iter().enumerate() {
        let by = f64::from(y) + i as f64 * (row_h + gap);
        fill_rect(
            rgb,
            width,
            height,
            x,
            by.round() as i32,
            w,
            row_h.round() as i32,
            fill,
        );
        if i + 1 < tops.len() {
            let aw = f64::from(w) * 0.16;
            let ah = (row_h * 0.55).max(12.0);
            let pts = sa_down_arrow_poly(
                f64::from(x) + f64::from(w) * 0.5 - aw * 0.5,
                by + row_h - ah * 0.35,
                aw,
                ah,
            );
            fill_poly(rgb, width, height, &pts, fill);
        }
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, w, row_h.round() as i32, label, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            x,
            by.round() as i32,
            w,
            row_h.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 hProcess9：背后右箭头，前面横排圆角矩形。
#[allow(clippy::too_many_arguments)]
fn paint_hprocess9_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hProcess9") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let arrow_fill = dml_tint(fill, 0.55);
    smartart_paint_preset_fill(
        rgb,
        width,
        height,
        (f64::from(x) + f64::from(w) * 0.075).round() as i32,
        y,
        (f64::from(w) * 0.850).round() as i32,
        h,
        "rightArrow",
        None,
        arrow_fill,
        255,
        None,
        arrow_fill,
        0,
    );
    let n = tops.len() as f64;
    let node_w = f64::from(w) * 0.300;
    let gap = f64::from(w) * 0.050;
    let total = n * node_w + (n - 1.0).max(0.0) * gap;
    let ox = f64::from(x) + (f64::from(w) - total) * 0.5;
    let node_h = f64::from(h) * 0.400;
    let oy = f64::from(y) + (f64::from(h) - node_h) * 0.5;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = ox + i as f64 * (node_w + gap);
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            oy.round() as i32,
            node_w.round() as i32,
            node_h.round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 DescendingProcess：向下弯曲的箭头，文字沿箭头排列。
#[allow(clippy::too_many_arguments)]
fn paint_descending_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "DescendingProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let thick = ((f64::from(w.min(h)) * 0.045).round() as i32).max(4);
    let x0 = f64::from(x) + f64::from(w) * 0.16;
    let y0 = f64::from(y) + f64::from(h) * 0.18;
    let x1 = f64::from(x) + f64::from(w) * 0.72;
    let y1 = f64::from(y) + f64::from(h) * 0.78;
    let steps = 28;
    let mut prev = (x0, y0);
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let px = x0 + (x1 - x0) * t;
        let py = y0 + (y1 - y0) * (t * t);
        for k in -thick / 2..=thick / 2 {
            paint_smartart_line(
                rgb,
                width,
                height,
                prev.0.round() as i32,
                (prev.1 + f64::from(k)).round() as i32,
                px.round() as i32,
                (py + f64::from(k)).round() as i32,
                fill,
            );
        }
        prev = (px, py);
    }
    let head = [
        (x1 - f64::from(w) * 0.08, y1 - f64::from(h) * 0.02),
        (x1 + f64::from(w) * 0.06, y1 + f64::from(h) * 0.10),
        (x1 - f64::from(w) * 0.02, y1 - f64::from(h) * 0.12),
    ];
    fill_poly(rgb, width, height, &head, fill);
    let spots = [
        (0.10, 0.02),
        (0.52, 0.30),
        (0.50, 0.82),
    ];
    for (i, &ti) in tops.iter().enumerate() {
        let (rx, ry) = if i < spots.len() {
            spots[i]
        } else {
            (0.20 + 0.25 * i as f64, 0.10 + 0.28 * i as f64)
        };
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (f64::from(w) * 0.30).round() as i32;
        let th = (f64::from(h) * 0.16).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.05);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + rx * f64::from(w)).round() as i32,
            (f64::from(y) + ry * f64::from(h)).round() as i32,
            tw,
            th,
            text,
            &fonts,
            dark,
            "ctr",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

fn sa_home_plate_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let tip = 0.5 * w.min(h);
    vec![
        (x, y),
        (x + w - tip, y),
        (x + w, y + h * 0.5),
        (x + w - tip, y + h),
        (x, y + h),
    ]
}

fn sa_up_triangle_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    vec![(x + w * 0.5, y), (x + w, y + h), (x, y + h)]
}

#[allow(clippy::too_many_arguments)]
fn stroke_sa_arc(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    start: f64,
    sweep: f64,
    color: [u8; 3],
) {
    if radius <= 1.0 {
        return;
    }
    let steps = 48;
    let mut prev = (cx + radius * start.cos(), cy + radius * start.sin());
    for i in 1..=steps {
        let ang = start + sweep * (i as f64) / (steps as f64);
        let next = (cx + radius * ang.cos(), cy + radius * ang.sin());
        paint_smartart_line(
            rgb,
            width,
            height,
            prev.0.round() as i32,
            prev.1.round() as i32,
            next.0.round() as i32,
            next.1.round() as i32,
            color,
        );
        prev = next;
    }
}

fn sa_plus_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let tx = w * 0.32;
    let ty = h * 0.32;
    vec![
        (x + tx, y),
        (x + w - tx, y),
        (x + w - tx, y + ty),
        (x + w, y + ty),
        (x + w, y + h - ty),
        (x + w - tx, y + h - ty),
        (x + w - tx, y + h),
        (x + tx, y + h),
        (x + tx, y + h - ty),
        (x, y + h - ty),
        (x, y + ty),
        (x + tx, y + ty),
    ]
}

fn sa_up_arrow_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let shaft = w * 0.35;
    let cx = x + w * 0.5;
    let head = (h * 0.35).min(h);
    let hy = y + head;
    vec![
        (cx, y),
        (x + w, hy),
        (cx + shaft, hy),
        (cx + shaft, y + h),
        (cx - shaft, y + h),
        (cx - shaft, hy),
        (x, hy),
    ]
}

fn sa_notched_right_arrow_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let head = (h * 0.7).min(w * 0.22);
    let notch = (h * 0.35).min(w * 0.08);
    let cy = y + h * 0.5;
    vec![
        (x, y),
        (x + w - head, y),
        (x + w, cy),
        (x + w - head, y + h),
        (x, y + h),
        (x + notch, cy),
    ]
}

fn sa_step_corner_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let thick = (w.min(h) * 0.32).max(3.0);
    vec![
        (x, y),
        (x + w, y),
        (x + w, y + thick),
        (x + thick, y + thick),
        (x + thick, y + h),
        (x, y + h),
    ]
}

fn sa_gear_poly(cx: f64, cy: f64, outer: f64, inner: f64, teeth: usize) -> Vec<(f64, f64)> {
    let teeth = teeth.max(6);
    let mut pts = Vec::with_capacity(teeth * 4);
    for i in 0..teeth {
        let a0 = std::f64::consts::TAU * (i as f64) / (teeth as f64);
        let a1 = std::f64::consts::TAU * (i as f64 + 0.28) / (teeth as f64);
        let a2 = std::f64::consts::TAU * (i as f64 + 0.50) / (teeth as f64);
        let a3 = std::f64::consts::TAU * (i as f64 + 0.78) / (teeth as f64);
        pts.push((cx + inner * a0.cos(), cy + inner * a0.sin()));
        pts.push((cx + outer * a1.cos(), cy + outer * a1.sin()));
        pts.push((cx + outer * a2.cos(), cy + outer * a2.sin()));
        pts.push((cx + inner * a3.cos(), cy + inner * a3.sin()));
    }
    pts
}

fn fill_sa_ellipse_alpha(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: [u8; 3],
    alpha: u8,
) {
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let rx = f64::from(w) * 0.5;
    let ry = f64::from(h) * 0.5;
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    for py in y..y + h {
        for px in x..x + w {
            let dx = (f64::from(px) + 0.5 - cx) / rx;
            let dy = (f64::from(py) + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                blend(rgb, width, height, px, py, fill, alpha);
            }
        }
    }
}

/// 无缓存 hChevron3：横排闭合 V 形。
#[allow(clippy::too_many_arguments)]
fn paint_hchevron3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hChevron3") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let node_w = f64::from(w) * 0.384;
    let node_h = f64::from(h) * 0.205;
    let step = if n <= 1.0 {
        0.0
    } else {
        (f64::from(w) - node_w) / (n - 1.0)
    };
    let oy = f64::from(y) + (f64::from(h) - node_h) * 0.5;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * step;
        let pts = if i == 0 {
            sa_home_plate_poly(bx, oy, node_w, node_h)
        } else {
            chevron_poly(bx, oy, node_w, node_h)
        };
        fill_poly(rgb, width, height, &pts, fill);
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            node_w.round() as i32,
            node_h.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            oy.round() as i32,
            (node_w * 0.78).round() as i32,
            node_h.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 StepDownProcess：节点从左上到右下阶梯排列。
#[allow(clippy::too_many_arguments)]
fn paint_step_down_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "StepDownProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let node_w = f64::from(w) * 0.326;
    let node_h = f64::from(h) * 0.304;
    let dx = if n <= 1.0 {
        0.0
    } else {
        (f64::from(w) - node_w) / (n - 1.0)
    };
    let dy = if n <= 1.0 {
        0.0
    } else {
        (f64::from(h) - node_h) / (n - 1.0)
    };
    let arrow = dml_tint(fill, 0.45);
    for i in 0..tops.len().saturating_sub(1) {
        let x0 = f64::from(x) + i as f64 * dx + node_w * 0.35;
        let y0 = f64::from(y) + i as f64 * dy + node_h;
        let x1 = f64::from(x) + (i + 1) as f64 * dx;
        let y1 = f64::from(y) + (i + 1) as f64 * dy + node_h * 0.55;
        paint_smartart_line(
            rgb,
            width,
            height,
            x0.round() as i32,
            y0.round() as i32,
            x0.round() as i32,
            y1.round() as i32,
            arrow,
        );
        paint_smartart_line(
            rgb,
            width,
            height,
            x0.round() as i32,
            y1.round() as i32,
            x1.round() as i32,
            y1.round() as i32,
            arrow,
        );
    }
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * dx;
        let by = f64::from(y) + i as f64 * dy;
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            by.round() as i32,
            node_w.round() as i32,
            node_h.round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 bProcess4：左侧上下两项，第三项在右下。
#[allow(clippy::too_many_arguments)]
fn paint_bprocess4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "bProcess4") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let node_w = f64::from(w) * 0.429;
    let node_h = f64::from(h) * 0.343;
    let slots = [
        (0.001, 0.114),
        (0.001, 0.543),
        (0.571, 0.543),
        (0.571, 0.114),
    ];
    let bar = dml_tint(fill, 0.45);
    if tops.len() >= 2 {
        fill_rect(
            rgb,
            width,
            height,
            (f64::from(x) + f64::from(w) * 0.18).round() as i32,
            (f64::from(y) + f64::from(h) * 0.457).round() as i32,
            (f64::from(w) * 0.05).round() as i32,
            (f64::from(h) * 0.086).round() as i32,
            bar,
        );
    }
    if tops.len() >= 3 {
        fill_rect(
            rgb,
            width,
            height,
            (f64::from(x) + f64::from(w) * 0.430).round() as i32,
            (f64::from(y) + f64::from(h) * 0.690).round() as i32,
            (f64::from(w) * 0.141).round() as i32,
            (f64::from(h) * 0.051).round() as i32,
            bar,
        );
    }
    for (i, &ti) in tops.iter().enumerate() {
        let (rx, ry) = slots[i % slots.len()];
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + rx * f64::from(w)).round() as i32,
            (f64::from(y) + ry * f64::from(h)).round() as i32,
            node_w.round() as i32,
            node_h.round() as i32,
            fill,
            white,
            thick,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 funnel1：漏斗轮廓，节点圆在漏斗内，末项在下方。
#[allow(clippy::too_many_arguments)]
fn paint_funnel_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "funnel1") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let body = [
        (f64::from(x) + f64::from(w) * 0.172, f64::from(y) + f64::from(h) * 0.146),
        (f64::from(x) + f64::from(w) * 0.828, f64::from(y) + f64::from(h) * 0.146),
        (f64::from(x) + f64::from(w) * 0.560, f64::from(y) + f64::from(h) * 0.706),
        (f64::from(x) + f64::from(w) * 0.440, f64::from(y) + f64::from(h) * 0.706),
    ];
    fill_poly(rgb, width, height, &body, white);
    fill_sa_ellipse_alpha(
        rgb,
        width,
        height,
        (f64::from(x) + f64::from(w) * 0.197).round() as i32,
        (f64::from(y) + f64::from(h) * 0.041).round() as i32,
        (f64::from(w) * 0.605).round() as i32,
        (f64::from(h) * 0.280).round() as i32,
        dml_tint(fill, 0.75),
        180,
    );
    let last = tops.len().saturating_sub(1);
    for (i, &ti) in tops.iter().enumerate() {
        let text = nodes[ti].text.trim();
        if i == last && tops.len() > 1 {
            let pts = sa_down_arrow_poly(
                f64::from(x) + f64::from(w) * 0.441,
                f64::from(y) + f64::from(h) * 0.726,
                f64::from(w) * 0.117,
                f64::from(h) * 0.100,
            );
            fill_poly(rgb, width, height, &pts, fill);
            if text.is_empty() {
                continue;
            }
            let pt = linear_process_font_pt(
                text,
                dpi,
                &fonts,
                (f64::from(w) * 0.56).round() as i32,
                (f64::from(h) * 0.16).round() as i32,
                dark,
                0.05,
            );
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                (f64::from(x) + f64::from(w) * 0.22).round() as i32,
                (f64::from(y) + f64::from(h) * 0.82).round() as i32,
                (f64::from(w) * 0.56).round() as i32,
                (f64::from(h) * 0.16).round() as i32,
                text,
                &fonts,
                dark,
                "ctr",
                "ctr",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
            continue;
        }
        let d = (f64::from(w) * 0.211).min(f64::from(h) * 0.281);
        let cx = f64::from(x) + f64::from(w) * (0.37 + 0.12 * i as f64);
        let cy = f64::from(y) + f64::from(h) * (0.27 + 0.16 * i as f64);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (cx - d * 0.5).round() as i32,
            (cy - d * 0.5).round() as i32,
            d.round() as i32,
            d.round() as i32,
            fill,
            fill,
            0,
        );
        if text.is_empty() {
            continue;
        }
        let label = label_contrast_color_alpha(fill, 255);
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            d.round() as i32,
            d.round() as i32,
            label,
            0.1,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx - d * 0.5).round() as i32,
            (cy - d * 0.5).round() as i32,
            d.round() as i32,
            d.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 target1：左侧同心圆，右侧文字列出各项。
#[allow(clippy::too_many_arguments)]
fn paint_target1_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "target1") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let diam = f64::from(w) * 0.562;
    let cx = f64::from(x) + f64::from(w) * 0.312;
    let cy = f64::from(y) + f64::from(h) * 0.625;
    let rings = tops.len().max(1);
    for i in 0..rings {
        let t = 1.0 - i as f64 / rings as f64;
        let d = diam * t.max(0.18);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (cx - d * 0.5).round() as i32,
            (cy - d * 0.5).round() as i32,
            d.round() as i32,
            d.round() as i32,
            fill,
            white,
            2,
        );
    }
    let n = tops.len() as f64;
    let row_h = f64::from(h) * 0.219;
    for (i, &ti) in tops.iter().enumerate() {
        let ty = f64::from(y) + i as f64 * row_h;
        let tx = f64::from(x) + f64::from(w) * 0.687;
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(
                text,
                dpi,
                &fonts,
                (f64::from(w) * 0.28).round() as i32,
                row_h.round() as i32,
                dark,
                0.05,
            );
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                tx.round() as i32,
                ty.round() as i32,
                (f64::from(w) * 0.28).round() as i32,
                row_h.round() as i32,
                text,
                &fonts,
                dark,
                "ctr",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
        let ring_t = 1.0 - i as f64 / n.max(1.0);
        let reach = diam * 0.5 * ring_t.max(0.18);
        paint_smartart_line(
            rgb,
            width,
            height,
            (cx + reach * 0.6).round() as i32,
            (cy - reach * 0.4).round() as i32,
            tx.round() as i32,
            (ty + row_h * 0.5).round() as i32,
            fill,
        );
    }
    true
}

/// 无缓存 venn1：三个半透明圆交叠。
#[allow(clippy::too_many_arguments)]
fn paint_venn1_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "venn1") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let diam_w = f64::from(w) * 0.450;
    let diam_h = f64::from(h) * 0.600;
    let slots = [(0.275, 0.012), (0.437, 0.388), (0.113, 0.388)];
    for (i, &ti) in tops.iter().enumerate() {
        let (rx, ry) = slots[i % slots.len()];
        let bx = (f64::from(x) + rx * f64::from(w)).round() as i32;
        let by = (f64::from(y) + ry * f64::from(h)).round() as i32;
        fill_sa_ellipse_alpha(
            rgb,
            width,
            height,
            bx,
            by,
            diam_w.round() as i32,
            diam_h.round() as i32,
            fill,
            150,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            diam_w.round() as i32,
            diam_h.round() as i32,
            dark,
            0.2,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            diam_w.round() as i32,
            diam_h.round() as i32,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 hierarchy5：第一项作前景横幅，其余项在后方分列。
#[allow(clippy::too_many_arguments)]
fn paint_hierarchy5_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hierarchy5") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let back = dml_tint(fill, 0.55);
    let mut cols = if tops.len() == 1 {
        smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()))
    } else {
        tops[1..].to_vec()
    };
    if cols.is_empty() {
        cols = tops.clone();
    }
    let n = cols.len() as f64;
    let col_w = f64::from(w) * 0.387;
    let gap = if n <= 1.0 {
        0.0
    } else {
        (f64::from(w) - col_w * n) / (n - 1.0)
    };
    for (i, &ti) in cols.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (col_w + gap.max(0.0));
        let ix = bx.round() as i32;
        let iw = col_w.round() as i32;
        paint_smartart_node_ex(
            rgb, width, height, dpi, ix, y, iw, h, back, 255, white, thick, false, false, "",
            &fonts, None,
        );
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(text, dpi, &fonts, iw, h, label, 0.1);
            paint_smartart_label(
                rgb, width, height, dpi, ix, y, iw, h, text, &fonts, label, "t", "ctr", None,
                true, Some([0, 0, 0, 0]), Some(pt),
            );
        }
    }
    if tops.len() > 1 || !smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str())).is_empty()
    {
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + f64::from(w) * 0.113).round() as i32,
            (f64::from(y) + f64::from(h) * 0.359).round() as i32,
            (f64::from(w) * 0.812).round() as i32,
            (f64::from(h) * 0.542).round() as i32,
            fill,
            white,
            thick,
            nodes[tops[0]].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 HorizontalActionList：上方色条标题，下方白底描边。
#[allow(clippy::too_many_arguments)]
fn paint_horizontal_action_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "HorizontalActionList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.25).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as f64;
    let col_w = f64::from(w) * 0.323;
    let gap = if n <= 1.0 {
        0.0
    } else {
        (f64::from(w) - col_w * n) / (n - 1.0)
    };
    let head_h = f64::from(h) * 0.129;
    let body_y = f64::from(y) + f64::from(h) * 0.255;
    let body_h = f64::from(h) * 0.615;
    let oy = f64::from(y) + f64::from(h) * 0.130;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (col_w + gap.max(0.0));
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            body_y.round() as i32,
            col_w.round() as i32,
            body_h.round() as i32,
            white,
            255,
            fill,
            thick,
            false,
            false,
            "",
            &fonts,
            None,
        );
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            oy.round() as i32,
            col_w.round() as i32,
            head_h.round() as i32,
            fill,
            fill,
            0,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    true
}

/// 无缓存 StepUpProcess：折角从左下排到右上。
#[allow(clippy::too_many_arguments)]
fn paint_step_up_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "StepUpProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as f64;
    let corner_w = f64::from(w) * 0.187;
    let corner_h = f64::from(h) * 0.415;
    let dx = if n <= 1.0 {
        0.0
    } else {
        f64::from(w) * 0.688 / (n - 1.0)
    };
    let dy = if n <= 1.0 {
        0.0
    } else {
        f64::from(h) * 0.227 / (n - 1.0)
    };
    for i in 0..tops.len().saturating_sub(1) {
        let tx = f64::from(x) + f64::from(w) * 0.259 + i as f64 * dx;
        let ty = f64::from(y) + f64::from(h) * 0.315 - i as f64 * dy;
        let pts = sa_up_triangle_poly(tx, ty, f64::from(w) * 0.053, f64::from(h) * 0.071);
        fill_poly(rgb, width, height, &pts, fill);
    }
    for (i, &ti) in tops.iter().enumerate() {
        let cx = f64::from(x) + f64::from(w) * 0.062 + i as f64 * dx;
        let cy = f64::from(y) + f64::from(h) * 0.346 - i as f64 * dy;
        let pts = sa_step_corner_poly(cx, cy, corner_w, corner_h);
        fill_poly(rgb, width, height, &pts, fill);
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (f64::from(w) * 0.22).round() as i32;
        let th = (f64::from(h) * 0.22).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.08);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx + corner_w * 0.28).round() as i32,
            (cy + corner_h * 0.38).round() as i32,
            tw,
            th,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 IncreasingArrowsProcess：右箭头逐条变短并下移。
#[allow(clippy::too_many_arguments)]
fn paint_increasing_arrows_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "IncreasingArrowsProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len().max(1) as f64;
    let arrow_h = f64::from(h) * 0.194;
    let step = 0.924 / n;
    let ystep = 0.195 / n;
    for i in (0..tops.len()).rev() {
        let left = i as f64 * step;
        let bx = f64::from(x) + left * f64::from(w);
        let by = f64::from(y) + f64::from(h) * (0.338 + ystep * i as f64);
        let bw = f64::from(w) * (1.0 - left);
        let outline = sa_right_arrow_poly(bx - 2.0, by - 2.0, bw + 4.0, arrow_h + 4.0, 0.55, 0.28);
        fill_poly(rgb, width, height, &outline, white);
        let pts = sa_right_arrow_poly(bx, by, bw, arrow_h, 0.55, 0.28);
        fill_poly(rgb, width, height, &pts, fill);
    }
    for (i, &ti) in tops.iter().enumerate() {
        let left = i as f64 * step;
        let bx = f64::from(x) + left * f64::from(w);
        let by = f64::from(y) + f64::from(h) * (0.338 + ystep * i as f64);
        let bw = f64::from(w) * (1.0 - left);
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (bw * 0.28).max(f64::from(w) * 0.12).round() as i32;
        let th = arrow_h.round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, label, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (bx + bw * 0.04).round() as i32,
            by.round() as i32,
            tw,
            th,
            text,
            &fonts,
            label,
            "ctr",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 hProcess3：通栏右箭头上横排文字。
#[allow(clippy::too_many_arguments)]
fn paint_hprocess3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hProcess3") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let ay = f64::from(y) + f64::from(h) * 0.236;
    let ah = f64::from(h) * 0.528;
    let pts = sa_right_arrow_poly(f64::from(x), ay, f64::from(w), ah, 0.55, 0.22);
    fill_poly(rgb, width, height, &pts, fill);
    let n = tops.len().max(1) as f64;
    let slot_w = f64::from(w) * 0.72 / n;
    let ty = f64::from(y) + f64::from(h) * 0.368;
    let th = f64::from(h) * 0.264;
    for (i, &ti) in tops.iter().enumerate() {
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tx = f64::from(x) + f64::from(w) * 0.08 + i as f64 * slot_w;
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            slot_w.round() as i32,
            th.round() as i32,
            label,
            0.1,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            tx.round() as i32,
            ty.round() as i32,
            slot_w.round() as i32,
            th.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 gear1：大小齿轮加环形箭头。
#[allow(clippy::too_many_arguments)]
fn paint_gear_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "gear1") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    // 环形箭头按 Office drawing 的 accent1 tint 60000。
    let gray = dml_tint(fill, 0.6);
    // Office 金样对象框 7315200×5486400 EMU，下面按该框换成相对比例。
    let gears = [
        ("gear9", 0.4625, 0.4500, 0.4125, 0.5500, None),
        ("gear6", 0.2225, 0.3200, 0.3000, 0.4000, None),
        ("gear6", 0.3905, 0.0440, 0.2940, 0.3920, Some("20700000")),
        ("gear6", 0.1600, 0.1000, 0.2400, 0.3200, None),
    ];
    let arrows = [
        (
            "circularArrow",
            0.4328,
            0.3655,
            0.5280,
            0.7040,
            [4687, 299029, 2540301, 15810231, 5469],
        ),
        (
            "leftCircularArrow",
            0.1694,
            0.2305,
            0.3836,
            0.5115,
            [6452, 429999, 10489124, 14837806, 7527],
        ),
        (
            "circularArrow",
            0.3225,
            -0.0428,
            0.4136,
            0.5515,
            [5984, 394124, 13313824, 10508221, 6981],
        ),
    ];
    for (i, &ti) in tops.iter().enumerate() {
        let (prst, rx, ry, rw, rh, rot) = gears[i % gears.len()];
        let (bx, by, bw, bh) = sa_rel_box(x, y, w, h, rx, ry, rw, rh);
        let geom = sa_prst_geom(prst, &[]);
        if !smartart_paint_preset_fill(
            rgb,
            width,
            height,
            bx,
            by,
            bw,
            bh,
            prst,
            Some(&geom),
            fill,
            255,
            rot,
            fill,
            0,
        ) {
            let cx = f64::from(bx) + f64::from(bw) * 0.5;
            let cy = f64::from(by) + f64::from(bh) * 0.5;
            let outer = f64::from(bw.min(bh)) * 0.5;
            let teeth = if prst == "gear9" { 9 } else { 6 };
            let pts = sa_gear_poly(cx, cy, outer, outer * 0.72, teeth);
            fill_poly(rgb, width, height, &pts, fill);
        }
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        // 文字落在齿轮内孔，宽高约为齿轮框的 0.36，避免单字按整框放到 65 磅。
        let tw = ((f64::from(bw) * 0.36).round() as i32).max(8);
        let th = ((f64::from(bh) * 0.36).round() as i32).max(8);
        let tx = bx + (bw - tw) / 2;
        let ty = by + (bh - th) / 2;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, label, 0.08);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    for (i, &(prst, rx, ry, rw, rh, adj)) in arrows.iter().enumerate() {
        if tops.len() <= i + 1 {
            break;
        }
        let (bx, by, bw, bh) = sa_rel_box(x, y, w, h, rx, ry, rw, rh);
        let geom = sa_prst_geom(
            prst,
            &[
                ("adj1", adj[0]),
                ("adj2", adj[1]),
                ("adj3", adj[2]),
                ("adj4", adj[3]),
                ("adj5", adj[4]),
            ],
        );
        smartart_paint_preset_fill(
            rgb,
            width,
            height,
            bx,
            by,
            bw,
            bh,
            prst,
            Some(&geom),
            gray,
            255,
            None,
            gray,
            0,
        );
    }
    true
}

/// 无缓存 target2：圆角矩形由外向内叠。
#[allow(clippy::too_many_arguments)]
fn paint_target2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "target2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let thick = (dpi.pt_to_px_font(1.25).round() as i32).max(1);
    let n = tops.len().max(1) as f64;
    for (i, &ti) in tops.iter().enumerate() {
        let t = i as f64 / n.max(1.0);
        let bx = f64::from(x) + t * 0.05 * f64::from(w);
        let by = f64::from(y) + t * 0.50 * f64::from(h);
        let bw = f64::from(w) * (1.0 - t * 0.10);
        let bh = f64::from(h) * (1.0 - t * 0.50);
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            by.round() as i32,
            bw.round() as i32,
            bh.round() as i32,
            fill,
            255,
            white,
            thick,
            false,
            false,
            "",
            &fonts,
            None,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (bw * 0.28).round() as i32;
        let th = (f64::from(h) * 0.16).min(bh * 0.35).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, label, 0.08);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (bx + bw * 0.04).round() as i32,
            (by + bh * 0.04).round() as i32,
            tw,
            th,
            text,
            &fonts,
            label,
            "t",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 venn2：椭圆层层内收且底边对齐。
#[allow(clippy::too_many_arguments)]
fn paint_venn2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "venn2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len().max(1) as f64;
    let mut bands = Vec::new();
    for (i, &ti) in tops.iter().enumerate() {
        let t = i as f64 / n.max(1.0);
        let ew = f64::from(w) * (0.750 - t * 0.375);
        let eh = f64::from(h) * (1.000 - t * 0.500);
        let bx = f64::from(x) + (f64::from(w) - ew) * 0.5;
        let by = f64::from(y) + f64::from(h) - eh;
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            bx.round() as i32,
            by.round() as i32,
            ew.round() as i32,
            eh.round() as i32,
            fill,
            white,
            2,
        );
        bands.push((ti, bx, by, ew, eh));
    }
    for (i, &(ti, bx, by, ew, eh)) in bands.iter().enumerate() {
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let th = (eh * 0.16).max(18.0).round() as i32;
        let ty = if i + 1 < bands.len() {
            by + 6.0
        } else {
            by + eh * 0.38
        };
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            ew.round() as i32,
            th,
            label,
            0.1,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            ty.round() as i32,
            ew.round() as i32,
            th,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 radial6：圆心加圆环上的其余项。
#[allow(clippy::too_many_arguments)]
fn paint_radial6_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "radial6") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let gray = dml_tint(fill, 0.55);
    let kids = if tops.len() == 1 {
        smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()))
    } else {
        tops[1..].to_vec()
    };
    let cx = f64::from(x) + f64::from(w) * 0.500;
    let cy = f64::from(y) + f64::from(h) * 0.500;
    for ring in [0.370, 0.385, 0.400] {
        stroke_sa_circle(rgb, width, height, cx, cy, f64::from(h) * ring, gray);
    }
    let hub = f64::from(h) * 0.354;
    fill_smartart_ellipse(
        rgb,
        width,
        height,
        (cx - hub * 0.5).round() as i32,
        (cy - hub * 0.5).round() as i32,
        hub.round() as i32,
        hub.round() as i32,
        fill,
        fill,
        0,
    );
    let hub_text = nodes[tops[0]].text.trim();
    if !hub_text.is_empty() {
        let pt = linear_process_font_pt(
            hub_text,
            dpi,
            &fonts,
            hub.round() as i32,
            hub.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx - hub * 0.5).round() as i32,
            (cy - hub * 0.5).round() as i32,
            hub.round() as i32,
            hub.round() as i32,
            hub_text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    let orbit = f64::from(h) * 0.248;
    let ring_r = f64::from(h) * 0.385;
    let k = kids.len().max(1) as f64;
    for (i, &ti) in kids.iter().enumerate() {
        let ang = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / k;
        let nx = cx + ring_r * ang.cos();
        let ny = cy + ring_r * ang.sin();
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (nx - orbit * 0.5).round() as i32,
            (ny - orbit * 0.5).round() as i32,
            orbit.round() as i32,
            orbit.round() as i32,
            fill,
            fill,
            0,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            orbit.round() as i32,
            orbit.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (nx - orbit * 0.5).round() as i32,
            (ny - orbit * 0.5).round() as i32,
            orbit.round() as i32,
            orbit.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 CircleRelationship：中间大圆，其余项作卫星。
#[allow(clippy::too_many_arguments)]
fn paint_circle_relationship_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "CircleRelationship") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let sats = if tops.len() == 1 {
        smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()))
    } else {
        tops[1..].to_vec()
    };
    let hx = f64::from(x) + f64::from(w) * 0.189;
    let hy = f64::from(y) + f64::from(h) * 0.114;
    let hw = f64::from(w) * 0.538;
    let hh = f64::from(h) * 0.717;
    fill_smartart_ellipse(
        rgb,
        width,
        height,
        hx.round() as i32,
        hy.round() as i32,
        hw.round() as i32,
        hh.round() as i32,
        fill,
        fill,
        0,
    );
    let dots = [
        (0.495, 0.081, 0.060, 0.080, false),
        (0.354, 0.778, 0.043, 0.058, true),
        (0.761, 0.405, 0.043, 0.058, false),
        (0.554, 0.839, 0.060, 0.080, false),
        (0.366, 0.195, 0.043, 0.058, true),
        (0.230, 0.525, 0.043, 0.058, true),
    ];
    for &(dx, dy, dw, dh, hollow) in &dots {
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (f64::from(x) + dx * f64::from(w)).round() as i32,
            (f64::from(y) + dy * f64::from(h)).round() as i32,
            (dw * f64::from(w)).round() as i32,
            (dh * f64::from(h)).round() as i32,
            if hollow { white } else { fill },
            fill,
            if hollow { 2 } else { 0 },
        );
    }
    let hub_text = nodes[tops[0]].text.trim();
    if !hub_text.is_empty() {
        let pt = linear_process_font_pt(
            hub_text,
            dpi,
            &fonts,
            hw.round() as i32,
            hh.round() as i32,
            label,
            0.2,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            hx.round() as i32,
            hy.round() as i32,
            hw.round() as i32,
            hh.round() as i32,
            hub_text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    let sat_slots = [(0.021, 0.243), (0.781, 0.106), (0.400, 0.780), (0.020, 0.620)];
    let sw = f64::from(w) * 0.219;
    let sh = f64::from(h) * 0.291;
    for (i, &ti) in sats.iter().enumerate() {
        let (sx, sy) = sat_slots[i % sat_slots.len()];
        let bx = f64::from(x) + sx * f64::from(w);
        let by = f64::from(y) + sy * f64::from(h);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            bx.round() as i32,
            by.round() as i32,
            sw.round() as i32,
            sh.round() as i32,
            fill,
            white,
            2,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            sw.round() as i32,
            sh.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            by.round() as i32,
            sw.round() as i32,
            sh.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 hProcess6：圆节点压在浅色右箭头上。
#[allow(clippy::too_many_arguments)]
fn paint_hprocess6_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hProcess6") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let gray = dml_tint(fill, 0.55);
    let n = tops.len().max(1) as f64;
    let slot = f64::from(w) / n;
    let arrow_w = slot * 0.78;
    let arrow_h = f64::from(h) * 0.300;
    let ay = f64::from(y) + f64::from(h) * 0.350;
    let diam = (slot * 0.40).min(f64::from(h) * 0.172);
    for (i, &ti) in tops.iter().enumerate() {
        let sx = f64::from(x) + i as f64 * slot;
        let pts = sa_right_arrow_poly(sx + slot * 0.20, ay, arrow_w, arrow_h, 0.55, 0.38);
        fill_poly(rgb, width, height, &pts, gray);
        let cx = sx + slot * 0.20;
        let cy = f64::from(y) + f64::from(h) * 0.500;
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (cx - diam * 0.5).round() as i32,
            (cy - diam * 0.5).round() as i32,
            diam.round() as i32,
            diam.round() as i32,
            fill,
            fill,
            0,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            diam.round() as i32,
            diam.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx - diam * 0.5).round() as i32,
            (cy - diam * 0.5).round() as i32,
            diam.round() as i32,
            diam.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 CircleArrowProcess：纵向环形箭头，文字在环心。
#[allow(clippy::too_many_arguments)]
fn paint_circle_arrow_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "CircleArrowProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len().max(1) as f64;
    let slot_h = f64::from(h) / n;
    let radius = (f64::from(w) * 0.18).min(slot_h * 0.42);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = f64::from(x) + f64::from(w) * (if i % 2 == 0 { 0.55 } else { 0.45 });
        let cy = f64::from(y) + (i as f64 + 0.5) * slot_h;
        let start = if i % 2 == 0 { 0.4 } else { 3.5 };
        let sweep = 5.2;
        for ring in -6..=6 {
            stroke_sa_arc(
                rgb,
                width,
                height,
                cx,
                cy,
                radius + f64::from(ring),
                start,
                sweep,
                fill,
            );
        }
        let end = start + sweep;
        let hx = cx + radius * end.cos();
        let hy = cy + radius * end.sin();
        let tx = -end.sin();
        let ty = end.cos();
        let head = [
            (hx + tx * 10.0, hy + ty * 10.0),
            (hx - tx * 10.0, hy - ty * 10.0),
            (hx + end.cos() * 14.0, hy + end.sin() * 14.0),
        ];
        fill_poly(rgb, width, height, &head, fill);
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let d = (radius * 1.2).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, d, d, dark, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx - f64::from(d) * 0.5).round() as i32,
            (cy - f64::from(d) * 0.5).round() as i32,
            d,
            d,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 venn3：横排交叠半透明圆。
#[allow(clippy::too_many_arguments)]
fn paint_venn3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "venn3") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len().max(1) as f64;
    let diam_w = f64::from(w) * 0.384;
    let diam_h = f64::from(h) * 0.512;
    let span = if n <= 1.0 {
        0.0
    } else {
        (f64::from(w) - diam_w) / (n - 1.0)
    };
    let by = f64::from(y) + f64::from(h) * 0.244;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * span;
        fill_sa_ellipse_alpha(
            rgb,
            width,
            height,
            bx.round() as i32,
            by.round() as i32,
            diam_w.round() as i32,
            diam_h.round() as i32,
            fill,
            150,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            diam_w.round() as i32,
            diam_h.round() as i32,
            dark,
            0.2,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            by.round() as i32,
            diam_w.round() as i32,
            diam_h.round() as i32,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 chart3：等分饼图，第一项略向外移。
#[allow(clippy::too_many_arguments)]
fn paint_chart3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "chart3") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let cx = f64::from(x) + f64::from(w) * 0.484;
    let cy = f64::from(y) + f64::from(h) * 0.512;
    let radius = (f64::from(w) * 0.315).min(f64::from(h) * 0.420);
    let n = tops.len().max(1) as f64;
    let sweep = std::f64::consts::TAU / n;
    let start0 = -std::f64::consts::FRAC_PI_2;
    for (i, &ti) in tops.iter().enumerate() {
        let a0 = start0 + i as f64 * sweep;
        let a1 = a0 + sweep;
        let mid = (a0 + a1) * 0.5;
        let explode = if i == 0 { radius * 0.06 } else { 0.0 };
        let ox = cx + explode * mid.cos();
        let oy = cy + explode * mid.sin();
        fill_smartart_pie_wedge(rgb, width, height, ox, oy, radius, a0, a1, fill);
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tx = ox + radius * 0.45 * mid.cos();
        let ty = oy + radius * 0.45 * mid.sin();
        let d = (radius * 0.45).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, d, d, label, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (tx - f64::from(d) * 0.5).round() as i32,
            (ty - f64::from(d) * 0.5).round() as i32,
            d,
            d,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 balance1：左右两块，下方横梁和三角支点。
#[allow(clippy::too_many_arguments)]
fn paint_balance1_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "balance1") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let gray = dml_tint(fill, 0.55);
    let label = label_contrast_color_alpha(gray, 255);
    let thick = (dpi.pt_to_px_font(1.25).round() as i32).max(1);
    let shown = tops.len().min(2);
    let slots = [(0.170, 0.000), (0.560, 0.000)];
    let bw = f64::from(w) * 0.270;
    let bh = f64::from(h) * 0.200;
    for i in 0..shown {
        let (rx, ry) = slots[i];
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + rx * f64::from(w)).round() as i32,
            (f64::from(y) + ry * f64::from(h)).round() as i32,
            bw.round() as i32,
            bh.round() as i32,
            gray,
            white,
            thick,
            nodes[tops[i]].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    fill_rect(
        rgb,
        width,
        height,
        (f64::from(x) + f64::from(w) * 0.162).round() as i32,
        (f64::from(y) + f64::from(h) * 0.787).round() as i32,
        (f64::from(w) * 0.675).round() as i32,
        (f64::from(h) * 0.061).round() as i32,
        gray,
    );
    let tri = sa_up_triangle_poly(
        f64::from(x) + f64::from(w) * 0.444,
        f64::from(y) + f64::from(h) * 0.850,
        f64::from(w) * 0.113,
        f64::from(h) * 0.150,
    );
    fill_poly(rgb, width, height, &tri, gray);
    true
}

/// 无缓存 PlusandMinus：左右两栏，加号与减号。
#[allow(clippy::too_many_arguments)]
fn paint_plus_and_minus_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PlusandMinus") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let gray = dml_tint(fill, 0.55);
    fill_rect(
        rgb,
        width,
        height,
        (f64::from(x) + f64::from(w) * 0.090).round() as i32,
        (f64::from(y) + f64::from(h) * 0.260).round() as i32,
        (f64::from(w) * 0.870).round() as i32,
        (f64::from(h) * 0.599).round() as i32,
        gray,
    );
    let plus = sa_plus_poly(
        f64::from(x),
        f64::from(y) + f64::from(h) * 0.140,
        f64::from(w) * 0.170,
        f64::from(h) * 0.227,
    );
    fill_poly(rgb, width, height, &plus, fill);
    fill_rect(
        rgb,
        width,
        height,
        (f64::from(x) + f64::from(w) * 0.840).round() as i32,
        (f64::from(y) + f64::from(h) * 0.222).round() as i32,
        (f64::from(w) * 0.160).round() as i32,
        (f64::from(h) * 0.073).round() as i32,
        fill,
    );
    paint_smartart_line(
        rgb,
        width,
        height,
        (f64::from(x) + f64::from(w) * 0.525).round() as i32,
        (f64::from(y) + f64::from(h) * 0.331).round() as i32,
        (f64::from(x) + f64::from(w) * 0.525).round() as i32,
        (f64::from(y) + f64::from(h) * 0.821).round() as i32,
        fill,
    );
    let shown = tops.len().min(2);
    let slots = [(0.116, 0.330), (0.529, 0.330)];
    let tw = f64::from(w) * 0.404;
    let th = f64::from(h) * 0.513;
    for i in 0..shown {
        let text = nodes[tops[i]].text.trim();
        if text.is_empty() {
            continue;
        }
        let (rx, ry) = slots[i];
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            tw.round() as i32,
            th.round() as i32,
            dark,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + rx * f64::from(w)).round() as i32,
            (f64::from(y) + ry * f64::from(h)).round() as i32,
            tw.round() as i32,
            th.round() as i32,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 OpposingIdeas：中间面板，左右反向箭头。
#[allow(clippy::too_many_arguments)]
fn paint_opposing_ideas_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "OpposingIdeas") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let gray = dml_tint(fill, 0.55);
    paint_smartart_node_ex(
        rgb,
        width,
        height,
        dpi,
        (f64::from(x) + f64::from(w) * 0.125).round() as i32,
        (f64::from(y) + f64::from(h) * 0.231).round() as i32,
        (f64::from(w) * 0.750).round() as i32,
        (f64::from(h) * 0.538).round() as i32,
        fill,
        255,
        fill,
        0,
        false,
        false,
        "",
        &fonts,
        None,
    );
    paint_smartart_line(
        rgb,
        width,
        height,
        (f64::from(x) + f64::from(w) * 0.500).round() as i32,
        (f64::from(y) + f64::from(h) * 0.288).round() as i32,
        (f64::from(x) + f64::from(w) * 0.500).round() as i32,
        (f64::from(y) + f64::from(h) * 0.712).round() as i32,
        white,
    );
    let shown = tops.len().min(2);
    if shown >= 1 {
        let pts = sa_up_arrow_poly(
            f64::from(x),
            f64::from(y) + f64::from(h) * 0.100,
            f64::from(w) * 0.120,
            f64::from(h) * 0.640,
        );
        fill_poly(rgb, width, height, &pts, gray);
        let text = nodes[tops[0]].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(
                text,
                dpi,
                &fonts,
                (f64::from(w) * 0.11).round() as i32,
                (f64::from(h) * 0.16).round() as i32,
                dark,
                0.08,
            );
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                f64::from(x).round() as i32,
                (f64::from(y) + f64::from(h) * 0.120).round() as i32,
                (f64::from(w) * 0.120).round() as i32,
                (f64::from(h) * 0.160).round() as i32,
                text,
                &fonts,
                dark,
                "ctr",
                "ctr",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
    }
    if shown >= 2 {
        let pts = sa_down_arrow_poly(
            f64::from(x) + f64::from(w) * 0.880,
            f64::from(y) + f64::from(h) * 0.260,
            f64::from(w) * 0.120,
            f64::from(h) * 0.640,
        );
        fill_poly(rgb, width, height, &pts, gray);
        let text = nodes[tops[1]].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(
                text,
                dpi,
                &fonts,
                (f64::from(w) * 0.11).round() as i32,
                (f64::from(h) * 0.16).round() as i32,
                dark,
                0.08,
            );
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                (f64::from(x) + f64::from(w) * 0.880).round() as i32,
                (f64::from(y) + f64::from(h) * 0.720).round() as i32,
                (f64::from(w) * 0.120).round() as i32,
                (f64::from(h) * 0.160).round() as i32,
                text,
                &fonts,
                dark,
                "ctr",
                "ctr",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
    }
    true
}

/// 无缓存 hProcess11：带缺口右箭头，文字上下交错。
#[allow(clippy::too_many_arguments)]
fn paint_hprocess11_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hProcess11") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let gray = dml_tint(fill, 0.55);
    let ay = f64::from(y) + f64::from(h) * 0.300;
    let ah = f64::from(h) * 0.400;
    let pts = sa_notched_right_arrow_poly(f64::from(x), ay, f64::from(w), ah);
    fill_poly(rgb, width, height, &pts, gray);
    let n = tops.len().max(1) as f64;
    let slot = f64::from(w) / n;
    let dot = (f64::from(h) * 0.100).min(slot * 0.26);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = f64::from(x) + (i as f64 + 0.5) * slot;
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (cx - dot * 0.5).round() as i32,
            (ay + ah * 0.5 - dot * 0.5).round() as i32,
            dot.round() as i32,
            dot.round() as i32,
            fill,
            fill,
            0,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let above = i % 2 == 0;
        let ty = if above {
            f64::from(y)
        } else {
            f64::from(y) + f64::from(h) * 0.600
        };
        let th = f64::from(h) * 0.280;
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            slot.round() as i32,
            th.round() as i32,
            dark,
            0.08,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx - slot * 0.45).round() as i32,
            ty.round() as i32,
            (slot * 0.90).round() as i32,
            th.round() as i32,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 把多边形绕中心旋转。
fn sa_rotate_poly(pts: &[(f64, f64)], cx: f64, cy: f64, deg: f64) -> Vec<(f64, f64)> {
    let rad = deg.to_radians();
    let (s, c) = (rad.sin(), rad.cos());
    pts.iter()
        .map(|&(px, py)| {
            let dx = px - cx;
            let dy = py - cy;
            (cx + dx * c - dy * s, cy + dx * s + dy * c)
        })
        .collect()
}

/// 取射线类布局的卫星节点：单顶层带下级时用下级，否则用其余顶层。
fn smartart_radial_sats(
    doc: &crate::xml::Document,
    nodes: &[SmartArtNode],
    tops: &[usize],
) -> Vec<usize> {
    if tops.len() == 1 {
        smartart_children_ordered(&doc.root, nodes, Some(nodes[tops[0]].model_id.as_str()))
    } else {
        tops[1..].to_vec()
    }
}

/// 无缓存 hProcess4：描边圆角矩形，色块上下交替，相邻项之间画环形箭头。
#[allow(clippy::too_many_arguments)]
fn paint_hprocess4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hProcess4") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len().max(1) as f64;
    let slot = f64::from(w) / n;
    let box_w = slot * 0.86;
    let box_h = f64::from(h) * 0.309;
    let box_y = f64::from(y) + f64::from(h) * 0.346;
    let tag_w = slot * 0.78;
    let tag_h = f64::from(h) * 0.132;
    for (i, &ti) in tops.iter().enumerate() {
        let sx = f64::from(x) + i as f64 * slot + (slot - box_w) * 0.5;
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            sx.round() as i32,
            box_y.round() as i32,
            box_w.round() as i32,
            box_h.round() as i32,
            white,
            255,
            fill,
            2,
            false,
            false,
            "",
            &fonts,
            None,
        );
        let tag_x = sx + (box_w - tag_w) * 0.5;
        let tag_y = if i % 2 == 0 {
            f64::from(y) + f64::from(h) * 0.588
        } else {
            f64::from(y) + f64::from(h) * 0.280
        };
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            tag_x.round() as i32,
            tag_y.round() as i32,
            tag_w.round() as i32,
            tag_h.round() as i32,
            fill,
            fill,
            0,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
        if i + 1 >= tops.len() {
            continue;
        }
        let cx = f64::from(x) + (i as f64 + 1.0) * slot;
        let (cy, start, sweep) = if i % 2 == 0 {
            (
                f64::from(y) + f64::from(h) * 0.700,
                0.35,
                2.4,
            )
        } else {
            (
                f64::from(y) + f64::from(h) * 0.300,
                3.50,
                2.4,
            )
        };
        let radius = slot * 0.42;
        for ring in -3..=3 {
            stroke_sa_arc(
                rgb,
                width,
                height,
                cx,
                cy,
                radius + f64::from(ring),
                start,
                sweep,
                fill,
            );
        }
        let end = start + sweep;
        let hx = cx + radius * end.cos();
        let hy = cy + radius * end.sin();
        let tx = -end.sin();
        let ty = end.cos();
        let head = [
            (hx + tx * 8.0, hy + ty * 8.0),
            (hx - tx * 8.0, hy - ty * 8.0),
            (hx + end.cos() * 12.0, hy + end.sin() * 12.0),
        ];
        fill_poly(rgb, width, height, &head, fill);
    }
    true
}

/// 无缓存 hProcess7：横排通高圆角矩形，相邻项下方画白色右三角。
#[allow(clippy::too_many_arguments)]
fn paint_hprocess7_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hProcess7") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len().max(1) as f64;
    let gap = f64::from(w) * 0.011;
    let box_w = (f64::from(w) - gap * (n - 1.0)) / n;
    let box_h = f64::from(h) * 0.521;
    let box_y = f64::from(y) + f64::from(h) * 0.239;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * (box_w + gap);
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            box_y.round() as i32,
            box_w.round() as i32,
            box_h.round() as i32,
            fill,
            255,
            fill,
            0,
            false,
            false,
            "",
            &fonts,
            None,
        );
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let tw = (box_w * 0.70).round() as i32;
            let th = (box_h * 0.28).round() as i32;
            let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, label, 0.12);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                (bx + box_w * 0.06).round() as i32,
                (box_y + box_h * 0.04).round() as i32,
                tw,
                th,
                text,
                &fonts,
                label,
                "t",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
        if i + 1 >= tops.len() {
            continue;
        }
        let tw = (f64::from(w) * 0.070).max(10.0);
        let th = (f64::from(h) * 0.080).max(10.0);
        let tx = bx + box_w - tw * 0.25;
        let ty = box_y + box_h - th * 1.15;
        let tri = [(tx, ty), (tx + tw, ty + th * 0.5), (tx, ty + th)];
        fill_poly(rgb, width, height, &tri, white);
    }
    true
}

/// 无缓存 PhasedProcess：文字横排，相邻项之间画一对相对弧线。
#[allow(clippy::too_many_arguments)]
fn paint_phased_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PhasedProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len().max(1);
    let pair_w = f64::from(w) * 0.16;
    let label_w = if n <= 1 {
        f64::from(w)
    } else {
        (f64::from(w) - pair_w * (n as f64 - 1.0)) / n as f64
    };
    let cy = f64::from(y) + f64::from(h) * 0.420;
    let radius = f64::from(h) * 0.150;
    for (i, &ti) in tops.iter().enumerate() {
        let lx = f64::from(x) + i as f64 * (label_w + pair_w);
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let tw = (label_w * 0.90).round() as i32;
            let th = (f64::from(h) * 0.120).round() as i32;
            let tx = (lx + label_w * 0.05).round() as i32;
            let ty = (f64::from(y) + f64::from(h) * 0.647).round() as i32;
            let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.1);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                tx,
                ty,
                tw,
                th,
                text,
                &fonts,
                dark,
                "ctr",
                "ctr",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
        if i + 1 >= tops.len() {
            continue;
        }
        let mid = lx + label_w + pair_w * 0.5;
        for ring in -3..=3 {
            stroke_sa_arc(
                rgb,
                width,
                height,
                mid - pair_w * 0.18,
                cy,
                radius + f64::from(ring),
                2.15,
                1.95,
                fill,
            );
            stroke_sa_arc(
                rgb,
                width,
                height,
                mid + pair_w * 0.18,
                cy,
                radius + f64::from(ring),
                -0.95,
                1.95,
                fill,
            );
        }
    }
    true
}

/// 无缓存 PieProcess：左半圆，蓝色扇形随项序增大。
#[allow(clippy::too_many_arguments)]
fn paint_pie_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PieProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let gray = dml_tint(fill, 0.70);
    let fonts = minor_fonts(pkg);
    let n = tops.len().max(1) as f64;
    let slot = f64::from(w) / n;
    let diam = (slot * 0.55).min(f64::from(h) * 0.250);
    let py = f64::from(y) + f64::from(h) * 0.020;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = f64::from(x) + (i as f64 + 0.5) * slot;
        let cy = py + diam * 0.5;
        fill_smartart_pie_wedge(
            rgb,
            width,
            height,
            cx,
            cy,
            diam * 0.5,
            std::f64::consts::FRAC_PI_2,
            std::f64::consts::FRAC_PI_2 + std::f64::consts::PI,
            gray,
        );
        let sweep = std::f64::consts::PI * ((i as f64 + 1.0) / n).min(1.0);
        fill_smartart_pie_wedge(
            rgb,
            width,
            height,
            cx,
            cy,
            diam * 0.40,
            std::f64::consts::FRAC_PI_2,
            std::f64::consts::FRAC_PI_2 + sweep,
            fill,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (slot * 0.80).round() as i32;
        let th = (f64::from(h) * 0.160).round() as i32;
        let tx = (cx - f64::from(tw) * 0.5).round() as i32;
        let ty = (f64::from(y) + f64::from(h) * 0.320).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 IncreasingCircleProcess：圆内蓝色从下往上增加，文字在右侧。
#[allow(clippy::too_many_arguments)]
fn paint_increasing_circle_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "IncreasingCircleProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let gray = dml_tint(fill, 0.70);
    let fonts = minor_fonts(pkg);
    let n = tops.len().max(1) as f64;
    let slot = f64::from(w) / n;
    let diam = (slot * 0.28).min(f64::from(h) * 0.140);
    let cy = f64::from(y) + diam * 0.55;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = f64::from(x) + i as f64 * slot + diam * 0.55;
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (cx - diam * 0.5).round() as i32,
            (cy - diam * 0.5).round() as i32,
            diam.round() as i32,
            diam.round() as i32,
            gray,
            gray,
            0,
        );
        let frac = ((i as f64 + 1.0) / n).min(1.0);
        if frac >= 0.999 {
            fill_smartart_ellipse(
                rgb,
                width,
                height,
                (cx - diam * 0.42).round() as i32,
                (cy - diam * 0.42).round() as i32,
                (diam * 0.84).round() as i32,
                (diam * 0.84).round() as i32,
                fill,
                fill,
                0,
            );
        } else {
            let sweep = std::f64::consts::TAU * frac;
            let start = std::f64::consts::FRAC_PI_2 - sweep * 0.5;
            fill_smartart_pie_wedge(
                rgb,
                width,
                height,
                cx,
                cy,
                diam * 0.42,
                start,
                start + sweep,
                fill,
            );
        }
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (slot - diam * 1.3).max(12.0).round() as i32;
        let th = diam.round() as i32;
        let tx = (cx + diam * 0.70).round() as i32;
        let ty = (cy - diam * 0.5).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            text,
            &fonts,
            dark,
            "ctr",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 radial3：中间大圆，其余项作为小圆叠在上下。
#[allow(clippy::too_many_arguments)]
fn paint_radial3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "radial3") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let sats = smartart_radial_sats(&doc, &nodes, &tops);
    let hx = f64::from(x) + f64::from(w) * 0.292;
    let hy = f64::from(y) + f64::from(h) * 0.223;
    let hw = f64::from(w) * 0.416;
    let hh = f64::from(h) * 0.555;
    fill_sa_ellipse_alpha(
        rgb,
        width,
        height,
        hx.round() as i32,
        hy.round() as i32,
        hw.round() as i32,
        hh.round() as i32,
        fill,
        170,
    );
    let hub_text = nodes[tops[0]].text.trim();
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    if !hub_text.is_empty() {
        let pt = linear_process_font_pt(
            hub_text,
            dpi,
            &fonts,
            hw.round() as i32,
            hh.round() as i32,
            dark,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            hx.round() as i32,
            hy.round() as i32,
            hw.round() as i32,
            hh.round() as i32,
            hub_text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    let sw = f64::from(w) * 0.208;
    let sh = f64::from(h) * 0.277;
    let sx = f64::from(x) + f64::from(w) * 0.396;
    for (i, &ti) in sats.iter().enumerate() {
        let sy = if i % 2 == 0 {
            f64::from(y)
        } else {
            f64::from(y) + f64::from(h) * 0.723
        };
        let ox = if i >= 2 {
            (i as f64 - 1.0) * sw * 0.35 * if i % 2 == 0 { -1.0 } else { 1.0 }
        } else {
            0.0
        };
        fill_sa_ellipse_alpha(
            rgb,
            width,
            height,
            (sx + ox).round() as i32,
            sy.round() as i32,
            sw.round() as i32,
            sh.round() as i32,
            fill,
            170,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            sw.round() as i32,
            sh.round() as i32,
            dark,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (sx + ox).round() as i32,
            sy.round() as i32,
            sw.round() as i32,
            sh.round() as i32,
            text,
            &fonts,
            dark,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 radial4：中间圆，其余项在两侧并用箭头指向中间。
#[allow(clippy::too_many_arguments)]
fn paint_radial4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "radial4") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let gray = dml_tint(fill, 0.55);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let sats = smartart_radial_sats(&doc, &nodes, &tops);
    let hx = f64::from(x) + f64::from(w) * 0.342;
    let hy = f64::from(y) + f64::from(h) * 0.428;
    let hw = f64::from(w) * 0.316;
    let hh = f64::from(h) * 0.421;
    fill_smartart_ellipse(
        rgb,
        width,
        height,
        hx.round() as i32,
        hy.round() as i32,
        hw.round() as i32,
        hh.round() as i32,
        fill,
        fill,
        0,
    );
    let hub_text = nodes[tops[0]].text.trim();
    if !hub_text.is_empty() {
        let pt = linear_process_font_pt(
            hub_text,
            dpi,
            &fonts,
            hw.round() as i32,
            hh.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            hx.round() as i32,
            hy.round() as i32,
            hw.round() as i32,
            hh.round() as i32,
            hub_text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    let bw = f64::from(w) * 0.300;
    let bh = f64::from(h) * 0.320;
    let by = f64::from(y) + f64::from(h) * 0.151;
    for (i, &ti) in sats.iter().enumerate() {
        let left = i % 2 == 0;
        let bx = if left {
            f64::from(x)
        } else {
            f64::from(x) + f64::from(w) * 0.700
        };
        let oy = (i / 2) as f64 * bh * 0.35;
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            (by + oy).round() as i32,
            bw.round() as i32,
            bh.round() as i32,
            fill,
            fill,
            0,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
        );
        let aw = f64::from(w) * 0.180;
        let ah = f64::from(h) * 0.090;
        let ax = if left {
            bx + bw * 0.55
        } else {
            bx - aw * 0.15
        };
        let ay = by + oy + bh * 0.70;
        let pts = sa_right_arrow_poly(ax, ay, aw, ah, 0.45, 0.40);
        let cx = ax + aw * 0.5;
        let cy = ay + ah * 0.5;
        let deg = if left { 55.0 } else { 125.0 };
        fill_poly(
            rgb,
            width,
            height,
            &sa_rotate_poly(&pts, cx, cy, deg),
            gray,
        );
    }
    true
}

/// 无缓存 radial5：中间圆，其余项分列上下，箭头从中间指出。
#[allow(clippy::too_many_arguments)]
fn paint_radial5_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "radial5") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let gray = dml_tint(fill, 0.55);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let sats = smartart_radial_sats(&doc, &nodes, &tops);
    let diam_w = f64::from(w) * 0.197;
    let diam_h = f64::from(h) * 0.263;
    let cx = f64::from(x) + f64::from(w) * 0.500;
    let hy = f64::from(y) + f64::from(h) * 0.368;
    fill_smartart_ellipse(
        rgb,
        width,
        height,
        (cx - diam_w * 0.5).round() as i32,
        hy.round() as i32,
        diam_w.round() as i32,
        diam_h.round() as i32,
        fill,
        fill,
        0,
    );
    let hub_text = nodes[tops[0]].text.trim();
    if !hub_text.is_empty() {
        let pt = linear_process_font_pt(
            hub_text,
            dpi,
            &fonts,
            diam_w.round() as i32,
            diam_h.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx - diam_w * 0.5).round() as i32,
            hy.round() as i32,
            diam_w.round() as i32,
            diam_h.round() as i32,
            hub_text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    for (i, &ti) in sats.iter().enumerate() {
        let up = i % 2 == 0;
        let sy = if up {
            f64::from(y) + f64::from(h) * 0.001
        } else {
            f64::from(y) + f64::from(h) * 0.736
        };
        let ox = if i >= 2 {
            diam_w * 1.15 * if i % 4 < 2 { -1.0 } else { 1.0 }
        } else {
            0.0
        };
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (cx + ox - diam_w * 0.5).round() as i32,
            sy.round() as i32,
            diam_w.round() as i32,
            diam_h.round() as i32,
            fill,
            fill,
            0,
        );
        let aw = f64::from(w) * 0.042;
        let ah = f64::from(h) * 0.089;
        if up {
            let pts = sa_up_arrow_poly(cx + ox - aw * 0.5, hy - ah * 0.95, aw, ah);
            fill_poly(rgb, width, height, &pts, gray);
        } else {
            let pts = sa_down_arrow_poly(cx + ox - aw * 0.5, hy + diam_h, aw, ah);
            fill_poly(rgb, width, height, &pts, gray);
        }
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            diam_w.round() as i32,
            diam_h.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            (cx + ox - diam_w * 0.5).round() as i32,
            sy.round() as i32,
            diam_w.round() as i32,
            diam_h.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 平顶六边形轮廓。
fn sa_flat_hex_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let inset = w * 0.25;
    vec![
        (x + inset, y),
        (x + w - inset, y),
        (x + w, y + h * 0.5),
        (x + w - inset, y + h),
        (x + inset, y + h),
        (x, y + h * 0.5),
    ]
}

/// 尖顶六边形轮廓。
fn sa_pointy_hex_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let inset = h * 0.25;
    vec![
        (x + w * 0.5, y),
        (x + w, y + inset),
        (x + w, y + h - inset),
        (x + w * 0.5, y + h),
        (x, y + h - inset),
        (x, y + inset),
    ]
}

/// 无缓存 bProcess2：左上大圆、左下小圆、右下大圆，中间画三角箭头。
#[allow(clippy::too_many_arguments)]
fn paint_bprocess2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "bProcess2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let gray = dml_tint(fill, 0.55);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let boxes = [
        (0.101, 0.000, 0.319, 0.425),
        (0.155, 0.645, 0.213, 0.284),
        (0.580, 0.574, 0.319, 0.425),
    ];
    let n = tops.len().min(3);
    for i in 0..n {
        let (rx, ry, rw, rh) = boxes[i];
        let bx = (f64::from(x) + rx * f64::from(w)).round() as i32;
        let by = (f64::from(y) + ry * f64::from(h)).round() as i32;
        let bw = (rw * f64::from(w)).round() as i32;
        let bh = (rh * f64::from(h)).round() as i32;
        fill_smartart_ellipse(rgb, width, height, bx, by, bw, bh, fill, fill, 0);
        let text = nodes[tops[i]].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, bw, bh, label, 0.12);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    if n >= 2 {
        let pts = [
            (
                f64::from(x) + 0.205 * f64::from(w),
                f64::from(y) + 0.596 * f64::from(h),
            ),
            (
                f64::from(x) + 0.317 * f64::from(w),
                f64::from(y) + 0.596 * f64::from(h),
            ),
            (
                f64::from(x) + 0.261 * f64::from(w),
                f64::from(y) + 0.480 * f64::from(h),
            ),
        ];
        fill_poly(rgb, width, height, &pts, gray);
    }
    if n >= 3 {
        let pts = [
            (
                f64::from(x) + 0.420 * f64::from(w),
                f64::from(y) + 0.729 * f64::from(h),
            ),
            (
                f64::from(x) + 0.420 * f64::from(w),
                f64::from(y) + 0.845 * f64::from(h),
            ),
            (
                f64::from(x) + 0.532 * f64::from(w),
                f64::from(y) + 0.787 * f64::from(h),
            ),
        ];
        fill_poly(rgb, width, height, &pts, gray);
    }
    true
}

/// 无缓存 bProcess3：上方左右两块，第三项在左下，折线箭头相连。
#[allow(clippy::too_many_arguments)]
fn paint_bprocess3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "bProcess3") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let gray = dml_tint(fill, 0.55);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let boxes = [
        (0.000, 0.073, 0.448, 0.359),
        (0.552, 0.073, 0.448, 0.359),
        (0.000, 0.569, 0.448, 0.359),
    ];
    let n = tops.len().min(3);
    for i in 0..n {
        let (rx, ry, rw, rh) = boxes[i];
        paint_sa_rect_text(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + rx * f64::from(w)).round() as i32,
            (f64::from(y) + ry * f64::from(h)).round() as i32,
            (rw * f64::from(w)).round() as i32,
            (rh * f64::from(h)).round() as i32,
            fill,
            nodes[tops[i]].text.trim(),
            &fonts,
            label,
        );
    }
    if n >= 2 {
        let x0 = (f64::from(x) + 0.448 * f64::from(w)).round() as i32;
        let x1 = (f64::from(x) + 0.552 * f64::from(w)).round() as i32;
        let ym = (f64::from(y) + 0.252 * f64::from(h)).round() as i32;
        paint_smartart_line(rgb, width, height, x0, ym, x1, ym, gray);
        let head = [
            (f64::from(x1) - 8.0, f64::from(ym) - 5.0),
            (f64::from(x1) - 8.0, f64::from(ym) + 5.0),
            (f64::from(x1), f64::from(ym)),
        ];
        fill_poly(rgb, width, height, &head, gray);
    }
    if n >= 3 {
        let x_r = (f64::from(x) + 0.776 * f64::from(w)).round() as i32;
        let y0 = (f64::from(y) + 0.432 * f64::from(h)).round() as i32;
        let y1 = (f64::from(y) + 0.500 * f64::from(h)).round() as i32;
        let x_l = (f64::from(x) + 0.224 * f64::from(w)).round() as i32;
        let y2 = (f64::from(y) + 0.569 * f64::from(h)).round() as i32;
        paint_smartart_line(rgb, width, height, x_r, y0, x_r, y1, gray);
        paint_smartart_line(rgb, width, height, x_r, y1, x_l, y1, gray);
        paint_smartart_line(rgb, width, height, x_l, y1, x_l, y2, gray);
        let head = [
            (f64::from(x_l) - 5.0, f64::from(y2) - 8.0),
            (f64::from(x_l) + 5.0, f64::from(y2) - 8.0),
            (f64::from(x_l), f64::from(y2)),
        ];
        fill_poly(rgb, width, height, &head, gray);
    }
    true
}

/// 无缓存 vProcess5：圆角矩形逐项右移，右侧画向下箭头。
#[allow(clippy::too_many_arguments)]
fn paint_vprocess5_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "vProcess5") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let gray = dml_tint(fill, 0.55);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len().max(1) as f64;
    let box_w = f64::from(w) * 0.850;
    let box_h = f64::from(h) * 0.300;
    let shift = if n <= 1.0 {
        0.0
    } else {
        (f64::from(w) * 0.150) / (n - 1.0)
    };
    let step = if n <= 1.0 {
        0.0
    } else {
        (f64::from(h) - box_h) / (n - 1.0)
    };
    for (i, &ti) in tops.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * shift;
        let by = f64::from(y) + i as f64 * step;
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            by.round() as i32,
            box_w.round() as i32,
            box_h.round() as i32,
            fill,
            fill,
            0,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "l",
        );
    }
    for i in 0..tops.len().saturating_sub(1) {
        let bx = f64::from(x) + i as f64 * shift;
        let by = f64::from(y) + i as f64 * step;
        let aw = f64::from(w) * 0.146;
        let ah = f64::from(h) * 0.195;
        let ax = bx + box_w - aw * 0.95;
        let ay = by + box_h * 0.76;
        fill_poly(
            rgb,
            width,
            height,
            &sa_down_arrow_poly(ax, ay, aw, ah),
            gray,
        );
    }
    true
}

/// 无缓存 SubStepProcess：各项横排成圆。
#[allow(clippy::too_many_arguments)]
fn paint_substep_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "SubStepProcess") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let mut seq = tops.clone();
    if tops.len() == 1 {
        let kids =
            smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            seq.extend(kids);
        }
    }
    let n = seq.len().max(1) as f64;
    let diam_w = f64::from(w) / n;
    let diam = diam_w.min(f64::from(h) * 0.444);
    let by = f64::from(y) + (f64::from(h) - diam) * 0.5;
    for (i, &ti) in seq.iter().enumerate() {
        let bx = f64::from(x) + i as f64 * diam_w + (diam_w - diam) * 0.5;
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            bx.round() as i32,
            by.round() as i32,
            diam.round() as i32,
            diam.round() as i32,
            fill,
            fill,
            0,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            diam.round() as i32,
            diam.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx.round() as i32,
            by.round() as i32,
            diam.round() as i32,
            diam.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 arrow1：第一项向上，其后各项向外分开。
#[allow(clippy::too_many_arguments)]
fn paint_arrow1_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "arrow1") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let aw = f64::from(w) * 0.375;
    let ah = f64::from(h) * 0.499;
    let placements = [
        (0.313, 0.000, 0.0),
        (0.529, 0.501, 120.0),
        (0.096, 0.501, 240.0),
    ];
    let n = tops.len().min(3);
    for i in 0..n {
        let (rx, ry, deg) = placements[i];
        let ax = f64::from(x) + rx * f64::from(w);
        let ay = f64::from(y) + ry * f64::from(h);
        let pts = sa_up_arrow_poly(ax, ay, aw, ah);
        let cx = ax + aw * 0.5;
        let cy = ay + ah * 0.5;
        fill_poly(
            rgb,
            width,
            height,
            &sa_rotate_poly(&pts, cx, cy, deg),
            fill,
        );
        let text = nodes[tops[i]].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (aw * 0.45).round() as i32;
        let th = (ah * 0.28).round() as i32;
        let tx = (cx - f64::from(tw) * 0.5).round() as i32;
        let ty = (cy - f64::from(th) * 0.15).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, label, 0.1);
        paint_smartart_label(
            rgb, width, height, dpi, tx, ty, tw, th, text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

/// 无缓存 arrow2：左下弯向右上的箭头，圆点随项序增大。
#[allow(clippy::too_many_arguments)]
fn paint_arrow2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "arrow2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let gray = dml_tint(fill, 0.70);
    let fonts = minor_fonts(pkg);
    // Office 金样：swooshArrow 铺满对象宽，上沿约 0.083，高度约 0.833。
    let (ax, ay, aw, ah) = sa_rel_box(x, y, w, h, 0.0, 0.083, 1.0, 0.833);
    let geom = sa_prst_geom("swooshArrow", &[("adj1", 25000), ("adj2", 25000)]);
    smartart_paint_preset_fill(
        rgb,
        width,
        height,
        ax,
        ay,
        aw,
        ah,
        "swooshArrow",
        Some(&geom),
        gray,
        255,
        None,
        gray,
        0,
    );
    let dots = [
        (0.140, 0.676, 0.035),
        (0.380, 0.463, 0.063),
        (0.665, 0.338, 0.087),
    ];
    let labels = [
        (0.140, 0.676, 0.233, 0.241),
        (0.380, 0.463, 0.240, 0.453),
        (0.665, 0.338, 0.240, 0.579),
    ];
    let n = tops.len();
    for (i, &ti) in tops.iter().enumerate() {
        let (cx, cy, diam) = if i < dots.len() {
            dots[i]
        } else {
            let t = (i as f64 + 1.0) / (n as f64 + 1.0);
            (0.12 + 0.62 * t, 0.72 - 0.42 * t, 0.035 + 0.052 * t)
        };
        let px = f64::from(x) + cx * f64::from(w);
        let py = f64::from(y) + cy * f64::from(h);
        let d = (diam * f64::from(h)).max(6.0);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            (px - d * 0.5).round() as i32,
            (py - d * 0.5).round() as i32,
            d.round() as i32,
            d.round() as i32,
            fill,
            fill,
            0,
        );
        let text = nodes[ti].text.trim();
        if text.is_empty() {
            continue;
        }
        let (lx, ly, lw, lh): (f64, f64, f64, f64) = if i < labels.len() {
            labels[i]
        } else {
            (cx, cy, 0.22, 0.16)
        };
        let (tx, ty, tw, th) = sa_rel_box(x, y, w, h, lx, ly, lw, lh.min(0.12));
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            text,
            &fonts,
            dark,
            "t",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 AlternatingHexagons：六边形交错堆叠，文字写在交错项上。
#[allow(clippy::too_many_arguments)]
fn paint_alternating_hexagons_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "AlternatingHexagons") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let hw = f64::from(w) * 0.278;
    let hh = f64::from(h) * 0.322;
    let slots = [
        (0.423, 0.025, true),
        (0.162, 0.025, false),
        (0.292, 0.339, true),
        (0.553, 0.339, false),
        (0.423, 0.653, true),
        (0.162, 0.653, false),
    ];
    let mut text_i = 0usize;
    for &(rx, ry, labeled) in &slots {
        let hx = f64::from(x) + rx * f64::from(w);
        let hy = f64::from(y) + ry * f64::from(h);
        fill_poly(
            rgb,
            width,
            height,
            &sa_pointy_hex_poly(hx, hy, hw, hh),
            fill,
        );
        if !labeled || text_i >= tops.len() {
            continue;
        }
        let text = nodes[tops[text_i]].text.trim();
        text_i += 1;
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            hw.round() as i32,
            hh.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            hx.round() as i32,
            hy.round() as i32,
            hw.round() as i32,
            hh.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 HexagonCluster：填色六边形周围点缀空心六边形。
#[allow(clippy::too_many_arguments)]
fn paint_hexagon_cluster_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "HexagonCluster") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let hw = f64::from(w) * 0.281;
    let hh = f64::from(h) * 0.323;
    let filled = [(0.240, 0.604), (0.480, 0.426), (0.240, 0.250)];
    let hollow = [(0.000, 0.430), (0.719, 0.604), (0.480, 0.073)];
    for &(rx, ry) in &hollow {
        let hx = f64::from(x) + rx * f64::from(w);
        let hy = f64::from(y) + ry * f64::from(h);
        let outer = sa_flat_hex_poly(hx, hy, hw, hh);
        fill_poly(rgb, width, height, &outer, fill);
        let inner = sa_flat_hex_poly(hx + 3.0, hy + 3.0, hw - 6.0, hh - 6.0);
        fill_poly(rgb, width, height, &inner, white);
    }
    for (i, &(rx, ry)) in filled.iter().enumerate() {
        if i >= tops.len() {
            break;
        }
        let hx = f64::from(x) + rx * f64::from(w);
        let hy = f64::from(y) + ry * f64::from(h);
        fill_poly(
            rgb,
            width,
            height,
            &sa_flat_hex_poly(hx, hy, hw, hh),
            fill,
        );
        let text = nodes[tops[i]].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            hw.round() as i32,
            hh.round() as i32,
            label,
            0.12,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            hx.round() as i32,
            hy.round() as i32,
            hw.round() as i32,
            hh.round() as i32,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 绕文字框中心旋转后画出标签。
#[allow(clippy::too_many_arguments)]
fn paint_sa_turned_label(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &MinorFonts,
    color: [u8; 3],
    deg: f64,
    font_pt: Option<f64>,
) {
    let cx = f64::from(bx) + f64::from(bw) * 0.5;
    let cy = f64::from(by) + f64::from(bh) * 0.5;
    paint_sa_turned_label_about(
        rgb, width, height, dpi, bx, by, bw, bh, text, fonts, color, deg, cx, cy, font_pt,
    );
}

/// 绕指定中心旋转后画出标签。
#[allow(clippy::too_many_arguments)]
fn paint_sa_turned_label_about(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &MinorFonts,
    color: [u8; 3],
    deg: f64,
    shape_cx: f64,
    shape_cy: f64,
    font_pt: Option<f64>,
) {
    if text.is_empty() || bw <= 0 || bh <= 0 {
        return;
    }
    if deg.abs() < 0.5 {
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, text, fonts, color, "ctr", "ctr", None, true,
            Some([0, 0, 0, 0]), font_pt,
        );
        return;
    }
    let turn = SmartArtLabelTurn {
        shape_deg: deg,
        net_deg: deg,
        shape_cx,
        shape_cy,
    };
    paint_smartart_label(
        rgb,
        width,
        height,
        dpi,
        bx,
        by,
        bw,
        bh,
        text,
        fonts,
        color,
        "ctr",
        "ctr",
        Some(turn),
        true,
        Some([0, 0, 0, 0]),
        font_pt,
    );
}

/// 无填色文字框。
#[allow(clippy::too_many_arguments)]
fn paint_sa_plain_label(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &MinorFonts,
    color: [u8; 3],
) {
    if text.is_empty() || bw <= 0 || bh <= 0 {
        return;
    }
    let pt = linear_process_font_pt(text, dpi, fonts, bw, bh, color, 0.12);
    paint_smartart_label(
        rgb, width, height, dpi, bx, by, bw, bh, text, fonts, color, "ctr", "ctr", None, true,
        Some([0, 0, 0, 0]), Some(pt),
    );
}

/// 组织结构图折线：从父节点底边中点连到各下级顶边中点。
fn paint_sa_org_elbow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    px: i32,
    py: i32,
    kids: &[(i32, i32)],
    color: [u8; 3],
) {
    if kids.is_empty() {
        return;
    }
    let mid_y = py + ((kids.iter().map(|k| k.1).min().unwrap_or(py) - py) / 2).max(4);
    paint_smartart_line(rgb, width, height, px, py, px, mid_y, color);
    let min_x = kids.iter().map(|k| k.0).min().unwrap_or(px);
    let max_x = kids.iter().map(|k| k.0).max().unwrap_or(px);
    paint_smartart_line(rgb, width, height, min_x, mid_y, max_x, mid_y, color);
    for &(kx, ky) in kids {
        paint_smartart_line(rgb, width, height, kx, mid_y, kx, ky, color);
    }
}

/// 无缓存 arrow3：左上向下箭头、右下向上箭头，中间斜向浅色横梁。只画前两个节点。
#[allow(clippy::too_many_arguments)]
fn paint_arrow3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "arrow3") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let bar = [
        (f64::from(x) + 0.04 * f64::from(w), f64::from(y) + 0.52 * f64::from(h)),
        (f64::from(x) + 0.96 * f64::from(w), f64::from(y) + 0.40 * f64::from(h)),
        (f64::from(x) + 0.96 * f64::from(w), f64::from(y) + 0.50 * f64::from(h)),
        (f64::from(x) + 0.04 * f64::from(w), f64::from(y) + 0.62 * f64::from(h)),
    ];
    fill_poly(rgb, width, height, &bar, dml_tint(fill, 0.55));
    let n = tops.len().min(2);
    if n >= 1 {
        let ax = f64::from(x) + 0.12 * f64::from(w);
        let ay = f64::from(y) + 0.05 * f64::from(h);
        let aw = 0.30 * f64::from(w);
        let ah = 0.40 * f64::from(h);
        fill_poly(rgb, width, height, &sa_down_arrow_poly(ax, ay, aw, ah), fill);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + 0.53 * f64::from(w)).round() as i32,
            y,
            (0.32 * f64::from(w)).round() as i32,
            (0.42 * f64::from(h)).round() as i32,
            nodes[tops[0]].text.trim(),
            &fonts,
            dark,
        );
    }
    if n >= 2 {
        let ax = f64::from(x) + 0.58 * f64::from(w);
        let ay = f64::from(y) + 0.55 * f64::from(h);
        let aw = 0.30 * f64::from(w);
        let ah = 0.40 * f64::from(h);
        fill_poly(rgb, width, height, &sa_up_arrow_poly(ax, ay, aw, ah), fill);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + 0.15 * f64::from(w)).round() as i32,
            (f64::from(y) + 0.58 * f64::from(h)).round() as i32,
            (0.32 * f64::from(w)).round() as i32,
            (0.42 * f64::from(h)).round() as i32,
            nodes[tops[1]].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 arrow4：左上向上箭头、左下向下箭头，文字写在箭头右侧。只画前两个节点。
#[allow(clippy::too_many_arguments)]
fn paint_arrow4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "arrow4") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len().min(2);
    if n >= 1 {
        let ax = f64::from(x);
        let ay = f64::from(y);
        let aw = 0.33 * f64::from(w);
        let ah = 0.48 * f64::from(h);
        fill_poly(rgb, width, height, &sa_up_arrow_poly(ax, ay, aw, ah), fill);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + 0.34 * f64::from(w)).round() as i32,
            y,
            (0.56 * f64::from(w)).round() as i32,
            (0.48 * f64::from(h)).round() as i32,
            nodes[tops[0]].text.trim(),
            &fonts,
            dark,
        );
    }
    if n >= 2 {
        let ax = f64::from(x) + 0.10 * f64::from(w);
        let ay = f64::from(y) + 0.52 * f64::from(h);
        let aw = 0.33 * f64::from(w);
        let ah = 0.48 * f64::from(h);
        fill_poly(rgb, width, height, &sa_down_arrow_poly(ax, ay, aw, ah), fill);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + 0.44 * f64::from(w)).round() as i32,
            (f64::from(y) + 0.52 * f64::from(h)).round() as i32,
            (0.56 * f64::from(w)).round() as i32,
            (0.48 * f64::from(h)).round() as i32,
            nodes[tops[1]].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 arrow5：第一项向下，其后各项向内汇聚。
#[allow(clippy::too_many_arguments)]
fn paint_arrow5_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "arrow5") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let aw = f64::from(w) * 0.375;
    let ah = f64::from(h) * 0.499;
    let placements = [
        (0.313, 0.000, 0.0),
        (0.529, 0.501, 120.0),
        (0.096, 0.501, 240.0),
    ];
    let n = tops.len().min(3);
    for i in 0..n {
        let (rx, ry, deg) = placements[i];
        let ax = f64::from(x) + rx * f64::from(w);
        let ay = f64::from(y) + ry * f64::from(h);
        let pts = sa_down_arrow_poly(ax, ay, aw, ah);
        let cx = ax + aw * 0.5;
        let cy = ay + ah * 0.5;
        fill_poly(
            rgb,
            width,
            height,
            &sa_rotate_poly(&pts, cx, cy, deg),
            fill,
        );
        let text = nodes[tops[i]].text.trim();
        if text.is_empty() {
            continue;
        }
        let tw = (aw * 0.45).round() as i32;
        let th = (ah * 0.28).round() as i32;
        let tx = (cx - f64::from(tw) * 0.5).round() as i32;
        let ty = (cy - f64::from(th) * 0.55).round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, label, 0.1);
        paint_sa_turned_label_about(
            rgb, width, height, dpi, tx, ty, tw, th, text, &fonts, label, deg, cx, cy, Some(pt),
        );
    }
    true
}

/// 无缓存 arrow6：左上向左、右下向右的折带。只画前两个节点。
#[allow(clippy::too_many_arguments)]
fn paint_arrow6_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "arrow6") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let ay = (f64::from(y) + 0.233 * f64::from(h)).round() as i32;
    let ah = (0.533 * f64::from(h)).round() as i32;
    smartart_paint_preset_fill(
        rgb,
        width,
        height,
        x,
        ay,
        w,
        ah,
        "leftRightRibbon",
        None,
        fill,
        255,
        None,
        fill,
        0,
    );
    let n = tops.len().min(2);
    if n >= 1 {
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + 0.12 * f64::from(w)).round() as i32,
            (f64::from(y) + 0.33 * f64::from(h)).round() as i32,
            (0.30 * f64::from(w)).round() as i32,
            (0.28 * f64::from(h)).round() as i32,
            nodes[tops[0]].text.trim(),
            &fonts,
            label,
        );
    }
    if n >= 2 {
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            (f64::from(x) + 0.52 * f64::from(w)).round() as i32,
            (f64::from(y) + 0.40 * f64::from(h)).round() as i32,
            (0.32 * f64::from(w)).round() as i32,
            (0.28 * f64::from(h)).round() as i32,
            nodes[tops[1]].text.trim(),
            &fonts,
            label,
        );
    }
    true
}

/// 半圆节点：上下各一段弧，文字居中。
#[allow(clippy::too_many_arguments)]
fn paint_halfcircle_node(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    cx: f64,
    cy: f64,
    radius: f64,
    text: &str,
    fonts: &MinorFonts,
    ink: [u8; 3],
    text_color: [u8; 3],
) {
    // 上下两段弧，左右留缺口，避免连成整圆。
    stroke_sa_arc(
        rgb,
        width,
        height,
        cx,
        cy,
        radius,
        std::f64::consts::PI * 1.20,
        std::f64::consts::PI * 0.60,
        ink,
    );
    stroke_sa_arc(
        rgb,
        width,
        height,
        cx,
        cy,
        radius,
        std::f64::consts::PI * 0.20,
        std::f64::consts::PI * 0.60,
        ink,
    );
    let tw = (radius * 1.6).round() as i32;
    let th = (radius * 0.8).round() as i32;
    paint_sa_plain_label(
        rgb,
        width,
        height,
        dpi,
        (cx - f64::from(tw) * 0.5).round() as i32,
        (cy - f64::from(th) * 0.5).round() as i32,
        tw,
        th,
        text,
        fonts,
        text_color,
    );
}

/// 无缓存 HalfCircleOrganizationChart：半圆弧节点。单父带下级时上父下子。
#[allow(clippy::too_many_arguments)]
fn paint_halfcircle_org_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "HalfCircleOrganizationChart") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let ink = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            let radius = (f64::from(w) * 0.12).min(f64::from(h) * 0.16);
            let pcx = f64::from(x) + f64::from(w) * 0.50;
            let pcy = f64::from(y) + f64::from(h) * 0.28;
            paint_halfcircle_node(
                rgb,
                width,
                height,
                dpi,
                pcx,
                pcy,
                radius,
                nodes[tops[0]].text.trim(),
                &fonts,
                ink,
                dark,
            );
            let n = kids.len() as f64;
            let mut kid_pts = Vec::new();
            for (i, &ki) in kids.iter().enumerate() {
                let kcx = f64::from(x) + f64::from(w) * ((i as f64) + 0.5) / n;
                let kcy = f64::from(y) + f64::from(h) * 0.72;
                paint_halfcircle_node(
                    rgb,
                    width,
                    height,
                    dpi,
                    kcx,
                    kcy,
                    radius,
                    nodes[ki].text.trim(),
                    &fonts,
                    ink,
                    dark,
                );
                kid_pts.push((kcx.round() as i32, (kcy - radius).round() as i32));
            }
            paint_sa_org_elbow(
                rgb,
                width,
                height,
                pcx.round() as i32,
                (pcy + radius).round() as i32,
                &kid_pts,
                ink,
            );
            return true;
        }
    }
    let n = tops.len().max(1) as f64;
    let radius = (f64::from(w) / n * 0.34).min(f64::from(h) * 0.22);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = f64::from(x) + f64::from(w) * ((i as f64) + 0.5) / n;
        let cy = f64::from(y) + f64::from(h) * 0.50;
        paint_halfcircle_node(
            rgb,
            width,
            height,
            dpi,
            cx,
            cy,
            radius,
            nodes[ti].text.trim(),
            &fonts,
            ink,
            dark,
        );
    }
    true
}

/// 竖条节点，文字写在竖条上。
#[allow(clippy::too_many_arguments)]
fn paint_hmultilevel_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    text: &str,
    fonts: &MinorFonts,
    label: [u8; 3],
) {
    fill_rect(rgb, width, height, bx, by, bw, bh, fill);
    if text.is_empty() {
        return;
    }
    // 未旋转文字框按竖条中心对调宽高，再绕中心转 270 度。
    let cx = bx + bw / 2;
    let cy = by + bh / 2;
    let tw = bh.max(12);
    let th = bw.max(12);
    let tx = cx - tw / 2;
    let ty = cy - th / 2;
    let pt = linear_process_font_pt(text, dpi, fonts, tw, th, label, 0.12);
    paint_sa_turned_label(
        rgb, width, height, dpi, tx, ty, tw, th, text, fonts, label, 270.0, Some(pt),
    );
}

/// 无缓存 HorizontalMultiLevelHierarchy：同级竖条；单父带下级时左父右子。
#[allow(clippy::too_many_arguments)]
fn paint_hmultilevel_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "HorizontalMultiLevelHierarchy") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            let bar_w = ((f64::from(w) * 0.16).round() as i32).max(12);
            let bar_h = ((f64::from(h) * 0.78).round() as i32).max(24);
            let bx = x + ((f64::from(w) * 0.08).round() as i32);
            let by = y + (h - bar_h) / 2;
            paint_hmultilevel_bar(
                rgb,
                width,
                height,
                dpi,
                bx,
                by,
                bar_w,
                bar_h,
                fill,
                nodes[tops[0]].text.trim(),
                &fonts,
                label,
            );
            let n = kids.len() as i32;
            let kid_h = ((f64::from(h) * 0.22).round() as i32).max(10);
            let kid_w = ((f64::from(w) * 0.48).round() as i32).max(24);
            let gap = ((h - kid_h * n) / (n + 1)).max(4);
            let kx = x + w - kid_w - ((f64::from(w) * 0.06).round() as i32);
            let mut kid_pts = Vec::new();
            for (i, &ki) in kids.iter().enumerate() {
                let ky = y + gap + i as i32 * (kid_h + gap);
                fill_rect(rgb, width, height, kx, ky, kid_w, kid_h, fill);
                paint_sa_rect_text(
                    rgb,
                    width,
                    height,
                    dpi,
                    kx,
                    ky,
                    kid_w,
                    kid_h,
                    fill,
                    nodes[ki].text.trim(),
                    &fonts,
                    label,
                );
                kid_pts.push((kx, ky + kid_h / 2));
            }
            let mid_x = bx + bar_w + (kx - bx - bar_w) / 2;
            paint_smartart_line(
                rgb,
                width,
                height,
                bx + bar_w,
                by + bar_h / 2,
                mid_x,
                by + bar_h / 2,
                fill,
            );
            if let (Some(first), Some(last)) = (kid_pts.first(), kid_pts.last()) {
                paint_smartart_line(rgb, width, height, mid_x, first.1, mid_x, last.1, fill);
            }
            for &(px, py) in &kid_pts {
                paint_smartart_line(rgb, width, height, mid_x, py, px, py, fill);
            }
            return true;
        }
    }
    let n = tops.len() as i32;
    let bar_w = ((f64::from(w) * 0.10).round() as i32).max(10);
    let gap = 6;
    let bar_h = ((h - gap * (n + 1)) / n.max(1)).max(12);
    let bx = x + (w - bar_w) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let by = y + gap + i as i32 * (bar_h + gap);
        paint_hmultilevel_bar(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            bar_w,
            bar_h,
            fill,
            nodes[ti].text.trim(),
            &fonts,
            label,
        );
    }
    true
}

/// 姓名色块加下方白底职务条。
#[allow(clippy::too_many_arguments)]
fn paint_nameandtitle_card(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    white: [u8; 3],
    text: &str,
    fonts: &MinorFonts,
    label: [u8; 3],
) {
    let name_h = ((f64::from(bh) * 0.72).round() as i32).max(8);
    paint_sa_rect_text(
        rgb, width, height, dpi, bx, by, bw, name_h, fill, text, fonts, label,
    );
    let strip_w = ((f64::from(bw) * 0.90).round() as i32).max(8);
    let strip_h = ((f64::from(bh) * 0.28).round() as i32).max(4);
    let sx = bx + ((f64::from(bw) * 0.12).round() as i32);
    let sy = by + name_h - strip_h / 3;
    fill_rect(rgb, width, height, sx, sy, strip_w, strip_h, white);
    paint_smartart_line(rgb, width, height, sx, sy, sx + strip_w, sy, fill);
    paint_smartart_line(
        rgb,
        width,
        height,
        sx,
        sy + strip_h,
        sx + strip_w,
        sy + strip_h,
        fill,
    );
    paint_smartart_line(rgb, width, height, sx, sy, sx, sy + strip_h, fill);
    paint_smartart_line(
        rgb,
        width,
        height,
        sx + strip_w,
        sy,
        sx + strip_w,
        sy + strip_h,
        fill,
    );
}

/// 无缓存 NameandTitleOrganizationalChart：姓名块加职务条。单父带下级时上父下子。
#[allow(clippy::too_many_arguments)]
fn paint_nameandtitle_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "NameandTitleOrganizationalChart") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    if tops.len() == 1 {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[tops[0]].model_id.as_str()));
        if !kids.is_empty() {
            let cw = ((f64::from(w) * 0.36).round() as i32).max(24);
            let ch = ((f64::from(h) * 0.32).round() as i32).max(16);
            let px = x + (w - cw) / 2;
            let py = y + ((f64::from(h) * 0.06).round() as i32);
            paint_nameandtitle_card(
                rgb,
                width,
                height,
                dpi,
                px,
                py,
                cw,
                ch,
                fill,
                white,
                nodes[tops[0]].text.trim(),
                &fonts,
                label,
            );
            let n = kids.len() as i32;
            let kw = ((f64::from(w) * 0.40).round() as i32).max(20);
            let kh = ch;
            let gap = ((w - kw * n) / (n + 1)).max(4);
            let ky = y + h - kh - ((f64::from(h) * 0.06).round() as i32);
            let mut kid_pts = Vec::new();
            for (i, &ki) in kids.iter().enumerate() {
                let kx = x + gap + i as i32 * (kw + gap);
                paint_nameandtitle_card(
                    rgb,
                    width,
                    height,
                    dpi,
                    kx,
                    ky,
                    kw,
                    kh,
                    fill,
                    white,
                    nodes[ki].text.trim(),
                    &fonts,
                    label,
                );
                kid_pts.push((kx + kw / 2, ky));
            }
            paint_sa_org_elbow(
                rgb,
                width,
                height,
                px + cw / 2,
                py + ch,
                &kid_pts,
                fill,
            );
            return true;
        }
    }
    let n = tops.len() as i32;
    let cw = ((f64::from(w) * 0.26).round() as i32).max(20);
    let ch = ((f64::from(h) * 0.28).round() as i32).max(16);
    let gap = ((w - cw * n) / (n + 1)).max(4);
    let cy = y + (h - ch) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + gap + i as i32 * (cw + gap);
        paint_nameandtitle_card(
            rgb,
            width,
            height,
            dpi,
            cx,
            cy,
            cw,
            ch,
            fill,
            white,
            nodes[ti].text.trim(),
            &fonts,
            label,
        );
    }
    true
}

/// 无缓存 RadialCluster：中间大圆角矩形，其余项分列上下。
#[allow(clippy::too_many_arguments)]
fn paint_radial_cluster_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "RadialCluster") {
        return false;
    }
    let Some((doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let sats = smartart_radial_sats(&doc, &nodes, &tops);
    let hub_w = ((f64::from(w) * 0.28).round() as i32).max(20);
    let hub_h = ((f64::from(h) * 0.30).round() as i32).max(20);
    let hx = x + (w - hub_w) / 2;
    let hy = y + (h - hub_h) / 2;
    let sat_w = ((f64::from(w) * 0.18).round() as i32).max(16);
    let sat_h = ((f64::from(h) * 0.20).round() as i32).max(16);
    let n = sats.len();
    for (i, &si) in sats.iter().enumerate() {
        let (sx, sy) = if i % 2 == 0 {
            (x + (w - sat_w) / 2, y)
        } else {
            (x + (w - sat_w) / 2, y + h - sat_h)
        };
        let (sx, sy) = if n > 2 && i >= 2 {
            if i % 2 == 0 {
                (x, y + (h - sat_h) / 2)
            } else {
                (x + w - sat_w, y + (h - sat_h) / 2)
            }
        } else {
            (sx, sy)
        };
        paint_smartart_line(
            rgb,
            width,
            height,
            hx + hub_w / 2,
            hy + hub_h / 2,
            sx + sat_w / 2,
            sy + sat_h / 2,
            fill,
        );
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            sx,
            sy,
            sat_w,
            sat_h,
            fill,
            fill,
            0,
            nodes[si].text.trim(),
            &fonts,
            label,
            "ctr",
        );
    }
    paint_sa_round_text(
        rgb,
        width,
        height,
        dpi,
        hx,
        hy,
        hub_w,
        hub_h,
        fill,
        fill,
        0,
        nodes[tops[0]].text.trim(),
        &fonts,
        label,
        "ctr",
    );
    true
}

/// 带序号的色圆。
#[allow(clippy::too_many_arguments)]
fn paint_sa_numbered_dot(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    diam: i32,
    fill: [u8; 3],
    n: usize,
    fonts: &MinorFonts,
    label: [u8; 3],
) {
    fill_smartart_ellipse(rgb, width, height, bx, by, diam, diam, fill, fill, 0);
    let text = n.to_string();
    let pt = linear_process_font_pt(&text, dpi, fonts, diam, diam, label, 0.18);
    paint_smartart_label(
        rgb, width, height, dpi, bx, by, diam, diam, &text, fonts, label, "ctr", "ctr", None,
        true, Some([0, 0, 0, 0]), Some(pt),
    );
}

/// 无缓存 NumberedTitleList：白底描边卡片，上方编号圆。
#[allow(clippy::too_many_arguments)]
fn paint_numbered_title_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "NumberedTitleList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as i32;
    let cw = ((f64::from(w) * 0.31).round() as i32).max(20);
    let ch = ((f64::from(h) * 0.58).round() as i32).max(24);
    let gap = ((w - cw * n) / (n + 1)).max(4);
    let cy = y + (h - ch) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + gap + i as i32 * (cw + gap);
        paint_sa_round_text(
            rgb, width, height, dpi, cx, cy, cw, ch, white, fill, 2, "", &fonts, dark, "ctr",
        );
        let diam = ((f64::from(cw) * 0.56).round() as i32).max(12);
        let dx = cx + (cw - diam) / 2;
        let dy = cy + ((f64::from(ch) * 0.08).round() as i32);
        paint_sa_numbered_dot(
            rgb, width, height, dpi, dx, dy, diam, fill, i + 1, &fonts, label,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            dy + diam + 4,
            cw,
            (ch - diam - 12).max(8),
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 NumberedTitleCardList：白底描边卡片，左上两位序号。
#[allow(clippy::too_many_arguments)]
fn paint_numbered_title_card_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "NumberedTitleCardList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let cw = ((f64::from(w) * 0.32).round() as i32).max(20);
    let ch = ((f64::from(h) * 0.51).round() as i32).max(24);
    let gap = ((w - cw * n) / (n + 1)).max(4);
    let cy = y + (h - ch) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + gap + i as i32 * (cw + gap);
        paint_sa_round_text(
            rgb, width, height, dpi, cx, cy, cw, ch, white, fill, 2, "", &fonts, dark, "ctr",
        );
        let num = format!("{:02}", i + 1);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx + 6,
            cy + 6,
            cw - 12,
            ((f64::from(ch) * 0.28).round() as i32).max(10),
            &num,
            &fonts,
            dark,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx + 6,
            cy + ((f64::from(ch) * 0.32).round() as i32),
            cw - 12,
            ((f64::from(ch) * 0.28).round() as i32).max(10),
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 NumberedLinearArrowProcess：上方编号圆和箭头，下方白底卡片。
#[allow(clippy::too_many_arguments)]
fn paint_numbered_linear_arrow_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "NumberedLinearArrowProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as i32;
    let cw = ((f64::from(w) * 0.30).round() as i32).max(20);
    let ch = ((f64::from(h) * 0.32).round() as i32).max(16);
    let gap = ((w - cw * n) / (n + 1)).max(4);
    let card_y = y + h - ch - ((f64::from(h) * 0.08).round() as i32);
    let diam = ((f64::from(h) * 0.16).round() as i32).max(12);
    let dot_y = y + ((f64::from(h) * 0.18).round() as i32);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + gap + i as i32 * (cw + gap);
        let dx = cx + (cw - diam) / 2;
        if i + 1 < tops.len() {
            let nx = x + gap + (i as i32 + 1) * (cw + gap) + (cw - diam) / 2;
            paint_smartart_line(
                rgb,
                width,
                height,
                dx + diam,
                dot_y + diam / 2,
                nx,
                dot_y + diam / 2,
                fill,
            );
            fill_poly(
                rgb,
                width,
                height,
                &chevron_poly(
                    f64::from(nx - 10),
                    f64::from(dot_y + diam / 2 - 6),
                    12.0,
                    12.0,
                ),
                fill,
            );
        }
        paint_sa_numbered_dot(
            rgb, width, height, dpi, dx, dot_y, diam, fill, i + 1, &fonts, label,
        );
        paint_smartart_line(
            rgb,
            width,
            height,
            dx + diam / 2,
            dot_y + diam,
            dx + diam / 2,
            card_y,
            fill,
        );
        paint_sa_round_text(
            rgb,
            width,
            height,
            dpi,
            cx,
            card_y,
            cw,
            ch,
            white,
            fill,
            2,
            nodes[ti].text.trim(),
            &fonts,
            dark,
            "ctr",
        );
    }
    true
}

/// 无缓存 AlternatingCircleProcess：交叠圆，奇白偶填，文字上下交错。
#[allow(clippy::too_many_arguments)]
fn paint_alternating_circle_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "AlternatingCircleProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len().max(1);
    let diam = ((f64::from(h) * 0.50).round() as i32).max(16);
    let step = ((f64::from(diam) * 0.72).round() as i32).max(8);
    let total = diam + step * (n as i32 - 1).max(0);
    let origin = x + (w - total) / 2;
    let cy = y + (h - diam) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = origin + i as i32 * step;
        let odd = i % 2 == 0;
        let node_fill = if odd { white } else { fill };
        let node_label = if odd { dark } else { label_contrast_color_alpha(fill, 255) };
        fill_smartart_ellipse(
            rgb, width, height, cx, cy, diam, diam, node_fill, fill, 2,
        );
        let num = (i + 1).to_string();
        let pt = linear_process_font_pt(&num, dpi, &fonts, diam, diam, node_label, 0.18);
        paint_smartart_label(
            rgb, width, height, dpi, cx, cy, diam, diam, &num, &fonts, node_label, "ctr",
            "ctr", None, true, Some([0, 0, 0, 0]), Some(pt),
        );
        let text = nodes[ti].text.trim();
        let tw = diam;
        let th = ((f64::from(h) * 0.12).round() as i32).max(10);
        let tx = cx;
        let (ty, ly0, ly1) = if odd {
            (cy + diam + 10, cy + diam, cy + diam + 10)
        } else {
            (cy - th - 10, cy - 10, cy)
        };
        paint_smartart_line(
            rgb,
            width,
            height,
            cx + diam / 2,
            ly0,
            cx + diam / 2,
            ly1,
            fill,
        );
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx + diam / 2 - 3,
            if odd { ly1 - 3 } else { ly0 - 3 },
            6,
            6,
            fill,
            fill,
            0,
        );
        paint_sa_plain_label(
            rgb, width, height, dpi, tx, ty, tw, th, text, &fonts, dark,
        );
    }
    true
}

/// 无缓存 RandomtoResultProcess：起点圆点簇，中间 V 形箭头，终点填色圆。
#[allow(clippy::too_many_arguments)]
fn paint_random_to_result_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "RandomtoResultProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let gray = dml_tint(fill, 0.45);
    let n = tops.len();
    let slot = w / n.max(1) as i32;
    for (i, &ti) in tops.iter().enumerate() {
        let sx = x + i as i32 * slot;
        let text = nodes[ti].text.trim();
        if i == 0 {
            let cx = f64::from(sx) + f64::from(slot) * 0.45;
            let cy = f64::from(y) + f64::from(h) * 0.50;
            let radius = f64::from(h) * 0.22;
            for k in 0..16 {
                let ang = std::f64::consts::TAU * (k as f64) / 16.0;
                let rr = if k % 2 == 0 { 5.0 } else { 3.0 };
                fill_smartart_ellipse(
                    rgb,
                    width,
                    height,
                    (cx + radius * ang.cos() - rr).round() as i32,
                    (cy + radius * ang.sin() - rr).round() as i32,
                    (rr * 2.0).round() as i32,
                    (rr * 2.0).round() as i32,
                    fill,
                    fill,
                    0,
                );
            }
            paint_sa_plain_label(
                rgb,
                width,
                height,
                dpi,
                (cx - radius * 0.6).round() as i32,
                (cy - 10.0).round() as i32,
                (radius * 1.2).round() as i32,
                20,
                text,
                &fonts,
                dark,
            );
        } else if i + 1 == n {
            let diam = ((f64::from(h) * 0.30).round() as i32).max(16);
            let dx = sx + (slot - diam) / 2;
            let dy = y + (h - diam) / 2;
            fill_smartart_ellipse(rgb, width, height, dx, dy, diam, diam, fill, fill, 0);
            paint_sa_plain_label(
                rgb, width, height, dpi, dx, dy, diam, diam, text, &fonts, label,
            );
        } else {
            paint_sa_plain_label(
                rgb,
                width,
                height,
                dpi,
                sx,
                y + h / 2 - 12,
                slot,
                24,
                text,
                &fonts,
                dark,
            );
        }
        if i + 1 < n {
            fill_poly(
                rgb,
                width,
                height,
                &chevron_poly(
                    f64::from(sx + slot - 18),
                    f64::from(y) + f64::from(h) * 0.38,
                    22.0,
                    f64::from(h) * 0.24,
                ),
                gray,
            );
        }
    }
    true
}

/// 无缓存 CircleAccentTimeline：空心圆环，文字写在上方。
#[allow(clippy::too_many_arguments)]
fn paint_circle_accent_timeline_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "CircleAccentTimeline") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let diam = ((f64::from(h) * 0.33).round() as i32).max(16);
    let gap = ((w - diam * n) / (n + 1)).max(4);
    let dy = y + ((f64::from(h) * 0.48).round() as i32);
    for (i, &ti) in tops.iter().enumerate() {
        let dx = x + gap + i as i32 * (diam + gap);
        fill_smartart_ellipse(rgb, width, height, dx, dy, diam, diam, fill, fill, 0);
        let inner = ((f64::from(diam) * 0.62).round() as i32).max(8);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            dx + (diam - inner) / 2,
            dy + (diam - inner) / 2,
            inner,
            inner,
            white,
            white,
            0,
        );
        let tw = diam + 16;
        let th = ((f64::from(h) * 0.18).round() as i32).max(12);
        let tx = dx - 8;
        let ty = dy - ((f64::from(h) * 0.22).round() as i32);
        let text = nodes[ti].text.trim();
        let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.12);
        // Office 把圆环上方文字顺时针转 295 度。
        paint_sa_turned_label(
            rgb, width, height, dpi, tx, ty, tw, th, text, &fonts, dark, 295.0, Some(pt),
        );
    }
    true
}

/// 无缓存 NumberedDotsVertical：左侧编号圆，右侧文字。
#[allow(clippy::too_many_arguments)]
fn paint_numbered_dots_vertical_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "NumberedDotsVertical") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as i32;
    let diam = ((f64::from(h) * 0.18).round() as i32).max(12);
    let gap = ((h - diam * n) / (n + 1)).max(4);
    let dx = x + ((f64::from(w) * 0.08).round() as i32);
    for (i, &ti) in tops.iter().enumerate() {
        let dy = y + gap + i as i32 * (diam + gap);
        if i + 1 < tops.len() {
            paint_smartart_line(
                rgb,
                width,
                height,
                dx + diam / 2,
                dy + diam,
                dx + diam / 2,
                dy + diam + gap,
                fill,
            );
        }
        paint_sa_numbered_dot(
            rgb, width, height, dpi, dx, dy, diam, fill, i + 1, &fonts, label,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            dx + diam + 10,
            dy,
            w - diam - 20,
            diam,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 NumberedDotsHorizontal：上方文字，下方编号圆。
#[allow(clippy::too_many_arguments)]
fn paint_numbered_dots_horizontal_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "NumberedDotsHorizontal") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let n = tops.len() as i32;
    let diam = ((f64::from(h) * 0.24).round() as i32).max(12);
    let gap = ((w - diam * n) / (n + 1)).max(4);
    let dy = y + (h - diam) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let dx = x + gap + i as i32 * (diam + gap);
        if i + 1 < tops.len() {
            paint_smartart_line(
                rgb,
                width,
                height,
                dx + diam,
                dy + diam / 2,
                dx + diam + gap,
                dy + diam / 2,
                fill,
            );
        }
        paint_sa_numbered_dot(
            rgb, width, height, dpi, dx, dy, diam, fill, i + 1, &fonts, label,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            dx - 8,
            dy - ((f64::from(h) * 0.18).round() as i32),
            diam + 16,
            ((f64::from(h) * 0.14).round() as i32).max(10),
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 SmallDotsVertical：竖线、小圆点，文字在左侧。
#[allow(clippy::too_many_arguments)]
fn paint_small_dots_vertical_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "SmallDotsVertical") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let line_x = x + ((f64::from(w) * 0.34).round() as i32);
    paint_smartart_line(rgb, width, height, line_x, y + 4, line_x, y + h - 4, fill);
    let n = tops.len() as i32;
    let diam = ((f64::from(h) * 0.04).round() as i32).max(6);
    for (i, &ti) in tops.iter().enumerate() {
        let cy = y + ((f64::from(h) * ((i as f64) + 0.5) / f64::from(n)).round() as i32);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            line_x - diam / 2,
            cy - diam / 2,
            diam,
            diam,
            fill,
            fill,
            0,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            x,
            cy - 12,
            (line_x - x - 8).max(8),
            24,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 SmallDotsHorizontal：横线、小圆点，文字在上方。
#[allow(clippy::too_many_arguments)]
fn paint_small_dots_horizontal_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "SmallDotsHorizontal") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let line_y = y + h / 2;
    paint_smartart_line(rgb, width, height, x + 4, line_y, x + w - 4, line_y, fill);
    let n = tops.len() as i32;
    let diam = ((f64::from(h) * 0.04).round() as i32).max(6);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + ((f64::from(w) * ((i as f64) + 0.5) / f64::from(n)).round() as i32);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx - diam / 2,
            line_y - diam / 2,
            diam,
            diam,
            fill,
            fill,
            0,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx - 30,
            line_y - 36,
            60,
            24,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 时间线共用：横箭头、圆点和上下交错文字。`inverted` 为真时圆点落在竖线远端。
#[allow(clippy::too_many_arguments)]
fn paint_bullet_timeline_common(
    pkg: &Package,
    data_part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    inverted: bool,
) -> bool {
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let axis_y = y + h / 2;
    paint_smartart_line(rgb, width, height, x + 4, axis_y, x + w - 16, axis_y, fill);
    fill_poly(
        rgb,
        width,
        height,
        &sa_right_arrow_poly(
            f64::from(x + w - 22),
            f64::from(axis_y - 8),
            20.0,
            16.0,
            0.45,
            0.45,
        ),
        fill,
    );
    let n = tops.len() as i32;
    let diam = ((f64::from(h) * 0.04).round() as i32).max(8);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + ((f64::from(w) * (0.08 + 0.72 * ((i as f64) + 0.5) / f64::from(n))).round() as i32);
        let above = i % 2 == 0;
        let stem = ((f64::from(h) * 0.32).round() as i32).max(16);
        let (dot_y, text_y) = if inverted {
            if above {
                (axis_y - stem, axis_y - stem + 10)
            } else {
                (axis_y + stem, axis_y + 12)
            }
        } else if above {
            (axis_y, axis_y - stem)
        } else {
            (axis_y, axis_y + stem + 4)
        };
        let stem_y0 = if inverted {
            if above { dot_y } else { axis_y }
        } else if above {
            axis_y - stem
        } else {
            axis_y
        };
        let stem_y1 = if inverted {
            if above { axis_y } else { dot_y }
        } else if above {
            axis_y
        } else {
            axis_y + stem
        };
        paint_smartart_line(rgb, width, height, cx, stem_y0, cx, stem_y1, fill);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx - diam / 2,
            dot_y - diam / 2,
            diam,
            diam,
            fill,
            fill,
            0,
        );
        let (tx, tw) = if inverted || above {
            (cx + 8, ((f64::from(w) * 0.22).round() as i32).max(20))
        } else {
            (cx - 20, 40)
        };
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            text_y,
            tw,
            24,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 BulletTimeline：圆点在轴上，文字上下交错。
#[allow(clippy::too_many_arguments)]
fn paint_bullet_timeline_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "BulletTimeline") {
        return false;
    }
    paint_bullet_timeline_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, false,
    )
}

/// 无缓存 BulletTimelineInverted：圆点在竖线远端。
#[allow(clippy::too_many_arguments)]
fn paint_bullet_timeline_inverted_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "BulletTimelineInverted") {
        return false;
    }
    paint_bullet_timeline_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, true,
    )
}

/// 文本卡短线共用：`wide` 纵向，`numbered` 写序号，`quote` 短线靠下。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_short_common(
    pkg: &Package,
    data_part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    wide: bool,
    numbered: bool,
    quote: bool,
) -> bool {
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let bar_w = ((f64::from(w) * if wide { 0.11 } else { 0.07 }).round() as i32).max(8);
    let bar_h = ((f64::from(h) * 0.012).round() as i32).max(3);
    for (i, &ti) in tops.iter().enumerate() {
        let (cx, cy, cw, ch) = if wide {
            let ch = h / n.max(1);
            (x + 8, y + i as i32 * ch, w - 16, ch)
        } else {
            let cw = w / n.max(1);
            (x + i as i32 * cw, y, cw, h)
        };
        let bar_y = if quote {
            cy + ((f64::from(ch) * 0.72).round() as i32)
        } else {
            cy + ((f64::from(ch) * 0.16).round() as i32)
        };
        fill_rect(rgb, width, height, cx + 8, bar_y, bar_w, bar_h, fill);
        let mut text_y = bar_y + bar_h + 6;
        if numbered {
            let num = format!("{:02}", i + 1);
            let num_h = ((f64::from(ch) * 0.16).round() as i32).max(28);
            let pt = linear_process_font_pt(&num, dpi, &fonts, cw - 16, num_h, dark, 0.08);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                cx + 8,
                text_y,
                cw - 16,
                num_h,
                &num,
                &fonts,
                dark,
                "t",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
            text_y += num_h + 2;
        }
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let body_h = if numbered {
                ((f64::from(ch) * 0.10).round() as i32).max(18)
            } else {
                28
            };
            let pt = linear_process_font_pt(text, dpi, &fonts, cw - 16, body_h, dark, 0.12);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                cx + 8,
                text_y,
                cw - 16,
                body_h,
                text,
                &fonts,
                dark,
                "t",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
    }
    true
}

/// 无缓存 TextCardShortLine。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_short_line_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardShortLine") {
        return false;
    }
    paint_text_card_short_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, false, false, false,
    )
}

/// 无缓存 TextCardShortLineNumber。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_short_line_number_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardShortLineNumber") {
        return false;
    }
    paint_text_card_short_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, false, true, false,
    )
}

/// 无缓存 TextCardShortLineQuote。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_short_line_quote_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardShortLineQuote") {
        return false;
    }
    paint_text_card_short_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, false, false, true,
    )
}

/// 无缓存 TextCardShortLineWide。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_short_line_wide_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardShortLineWide") {
        return false;
    }
    paint_text_card_short_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, true, false, false,
    )
}

/// 把对象框内的相对坐标换成像素框。
fn sa_rel_box(x: i32, y: i32, w: i32, h: i32, rx: f64, ry: f64, rw: f64, rh: f64) -> (i32, i32, i32, i32) {
    (
        x + (f64::from(w) * rx).round() as i32,
        y + (f64::from(h) * ry).round() as i32,
        ((f64::from(w) * rw).round() as i32).max(1),
        ((f64::from(h) * rh).round() as i32).max(1),
    )
}

/// 无缓存 IconCircleLabelList：空心圆环，文字在下方。
#[allow(clippy::too_many_arguments)]
fn paint_icon_circle_label_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "IconCircleLabelList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    for (i, &ti) in tops.iter().enumerate() {
        let slot_x = 0.011 + i as f64 * (0.343);
        let (ox, oy, ow, oh) = sa_rel_box(x, y, w, h, slot_x + 0.057, 0.279, 0.178, 0.238);
        let diam = ow.min(oh).max(8);
        let cx = ox + (ow - diam) / 2;
        let cy = oy + (oh - diam) / 2;
        fill_smartart_ellipse(rgb, width, height, cx, cy, diam, diam, fill, fill, 0);
        let inner = ((f64::from(diam) * 0.70).round() as i32).max(4);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx + (diam - inner) / 2,
            cy + (diam - inner) / 2,
            inner,
            inner,
            white,
            white,
            0,
        );
        let (tx, ty, tw, th) = sa_rel_box(x, y, w, h, slot_x, 0.590, 0.292, 0.131);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 MeetTheTeam：浅色圆，姓名在下方。
#[allow(clippy::too_many_arguments)]
fn paint_meet_the_team_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "MeetTheTeam") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = apply_tint(
        theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]),
        50_000,
    );
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    for (i, &ti) in tops.iter().enumerate() {
        let slot_x = 0.011 + i as f64 * 0.335;
        let (cx, cy, cw, ch) = sa_rel_box(x, y, w, h, slot_x + 0.012, 0.245, 0.284, 0.379);
        let diam = cw.min(ch).max(8);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx + (cw - diam) / 2,
            cy + (ch - diam) / 2,
            diam,
            diam,
            fill,
            fill,
            0,
        );
        let (tx, ty, tw, th) = sa_rel_box(x, y, w, h, slot_x, 0.646, 0.307, 0.059);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 MeetTheTeamCard：纵向白底卡片，左圆右姓名。
#[allow(clippy::too_many_arguments)]
fn paint_meet_the_team_card_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "MeetTheTeamCard") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(fill, 50_000);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    for (i, &ti) in tops.iter().enumerate() {
        let slot_y = 0.120 + i as f64 * 0.260;
        let (cx, cy, cw, ch) = sa_rel_box(x, y, w, h, 0.254, slot_y, 0.492, 0.240);
        paint_smartart_node_ex(
            rgb, width, height, dpi, cx, cy, cw, ch, white, 255, fill, 2, false, false, "",
            &fonts, Some(50_000),
        );
        let (ex, ey, ew, eh) = sa_rel_box(x, y, w, h, 0.269, slot_y + 0.021, 0.149, 0.199);
        let diam = ew.min(eh).max(8);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            ex + (ew - diam) / 2,
            ey + (eh - diam) / 2,
            diam,
            diam,
            pale,
            pale,
            0,
        );
        let (tx, ty, tw, th) = sa_rel_box(x, y, w, h, 0.448, slot_y, 0.271, 0.120);
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.12);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                tx,
                ty,
                tw,
                th,
                text,
                &fonts,
                dark,
                "ctr",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
    }
    true
}

/// 无缓存 MeetTheTeamOval：浅色竖向胶囊，姓名在下方。
#[allow(clippy::too_many_arguments)]
fn paint_meet_the_team_oval_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "MeetTheTeamOval") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = apply_tint(
        theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]),
        50_000,
    );
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    for (i, &ti) in tops.iter().enumerate() {
        let slot_x = 0.011 + i as f64 * 0.336;
        let (cx, cy, cw, ch) = sa_rel_box(x, y, w, h, slot_x + 0.013, 0.154, 0.281, 0.562);
        fill_round(
            rgb,
            width,
            height,
            cx,
            cy,
            cw,
            ch,
            cw.min(ch) / 2,
            RgbaFill {
                color: fill,
                alpha: 255,
                on: true,
            },
            None,
        );
        let (tx, ty, tw, th) = sa_rel_box(x, y, w, h, slot_x, 0.738, 0.307, 0.059);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 MeetTheTeamCardVertical：竖向胶囊，姓名在上，圆在下。
#[allow(clippy::too_many_arguments)]
fn paint_meet_the_team_card_vertical_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "MeetTheTeamCardVertical") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let card = apply_tint(accent, 40_000);
    let disc = apply_tint(accent, 60_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    for (i, &ti) in tops.iter().enumerate() {
        let slot_x = 0.005 + i as f64 * 0.345;
        let (cx, cy, cw, ch) = sa_rel_box(x, y, w, h, slot_x, 0.140, 0.300, 0.720);
        fill_round(
            rgb,
            width,
            height,
            cx,
            cy,
            cw,
            ch,
            cw.min(ch) / 2,
            RgbaFill {
                color: card,
                alpha: 255,
                on: true,
            },
            None,
        );
        let (ex, ey, ew, eh) = sa_rel_box(x, y, w, h, slot_x, 0.460, 0.300, 0.400);
        let diam = ew.min(eh).max(8);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            ex + (ew - diam) / 2,
            ey + (eh - diam) / 2,
            diam,
            diam,
            disc,
            disc,
            0,
        );
        let (tx, ty, tw, th) = sa_rel_box(x, y, w, h, slot_x + 0.007, 0.255, 0.285, 0.066);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 文本卡侧边线共用：竖线、可选图标块，文字位置由 `quote` 决定。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_side_common(
    pkg: &Package,
    data_part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    icon: bool,
    quote: bool,
) -> bool {
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let fill = apply_shade(
        theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]),
        80_000,
    );
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    for (i, &ti) in tops.iter().enumerate() {
        let slot_x = 0.027 + i as f64 * 0.323;
        let line_y = if quote { 0.225 } else { 0.195 };
        let line_h = if quote { 0.549 } else { 0.610 };
        let (lx, ly, lw, lh) = sa_rel_box(x, y, w, h, slot_x, line_y, 0.004, line_h);
        fill_rect(rgb, width, height, lx, ly, lw.max(2), lh, fill);
        if icon {
            let (ix, iy, iw, ih) = sa_rel_box(x, y, w, h, slot_x + 0.021, 0.207, 0.091, 0.122);
            fill_rect(rgb, width, height, ix, iy, iw, ih, fill);
        }
        let (tx, ty, tw, th) = if quote {
            sa_rel_box(x, y, w, h, slot_x + 0.021, 0.689, 0.279, 0.085)
        } else {
            sa_rel_box(x, y, w, h, slot_x + 0.021, 0.354, 0.279, 0.134)
        };
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(text, dpi, &fonts, tw, th, dark, 0.12);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                tx,
                ty,
                tw,
                th,
                text,
                &fonts,
                dark,
                "ctr",
                "l",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
    }
    true
}

/// 无缓存 TextCardSideLineIcon。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_side_line_icon_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardSideLineIcon") {
        return false;
    }
    paint_text_card_side_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, true, false,
    )
}

/// 无缓存 TextCardSideLineQuote。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_side_line_quote_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardSideLineQuote") {
        return false;
    }
    paint_text_card_side_common(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, false, true,
    )
}

fn sa_left_home_plate_poly(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let tip = 0.35 * w.min(h);
    vec![
        (x + tip, y),
        (x + w, y),
        (x + w, y + h),
        (x + tip, y + h),
        (x, y + h * 0.5),
    ]
}

fn paint_sa_contrast_label(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &MinorFonts,
    fill: [u8; 3],
) {
    if text.is_empty() {
        return;
    }
    let label = label_contrast_color_alpha(fill, 255);
    let pt = linear_process_font_pt(text, dpi, fonts, bw, bh, label, 0.12);
    paint_smartart_label(
        rgb, width, height, dpi, bx, by, bw, bh, text, fonts, label, "ctr", "ctr", None, true,
        Some([0, 0, 0, 0]), Some(pt),
    );
}

fn paint_sa_corner_bracket(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: [u8; 3],
    top: bool,
    left: bool,
) {
    let t = (w.min(h) / 4).max(2);
    let vx = if left { x } else { x + w - t };
    let hy = if top { y } else { y + h - t };
    fill_rect(rgb, width, height, vx, y, t, h, color);
    fill_rect(rgb, width, height, x, hy, w, t, color);
}

/// 无缓存 TitledPictureBlocks：色条标题加浅色占位块，两列，末行居中。
#[allow(clippy::too_many_arguments)]
fn paint_titled_picture_blocks_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TitledPictureBlocks") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    let cols = if n <= 1 { 1 } else { 2 };
    let nrows = n.div_ceil(cols);
    let card_w = ((f64::from(w) * 0.348).round() as i32).max(20);
    let gap = ((f64::from(w) * 0.166).round() as i32).max(4);
    let row_h = h / nrows as i32;
    for (i, &ti) in tops.iter().enumerate() {
        let r = i / cols;
        let c = i % cols;
        let in_row = (n - r * cols).min(cols) as i32;
        let row_w = card_w * in_row + gap * (in_row - 1);
        let cx = x + (w - row_w) / 2 + c as i32 * (card_w + gap);
        let cy = y + r as i32 * row_h;
        let title_h = ((f64::from(row_h) * 0.13).round() as i32).max(12);
        let pic_y = cy + title_h + 2;
        let pic_h = (row_h - title_h - 8).max(8);
        fill_rect(rgb, width, height, cx, cy, card_w, title_h, accent);
        fill_rect(rgb, width, height, cx, pic_y, card_w, pic_h, pale);
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            cy,
            card_w,
            title_h,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
    }
    true
}

/// 无缓存 TitlePictureLineup：色条、色块和向下的竖线。
#[allow(clippy::too_many_arguments)]
fn paint_title_picture_lineup_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TitlePictureLineup") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let slot = w / n.max(1);
    for (i, &ti) in tops.iter().enumerate() {
        let sx = x + i as i32 * slot;
        let line_y = y + ((f64::from(h) * 0.174).round() as i32);
        let line_h = ((f64::from(h) * 0.734).round() as i32).max(8);
        fill_rect(rgb, width, height, sx + 2, line_y, 2, line_h, accent);
        let (tx, ty, tw, th) = sa_rel_box(sx, y, slot, h, 0.0, 0.092, 0.92, 0.082);
        fill_rect(rgb, width, height, tx, ty, tw, th, accent);
        let (px, py, pw, ph) = sa_rel_box(sx, y, slot, h, 0.05, 0.198, 0.86, 0.330);
        fill_rect(rgb, width, height, px, py, pw, ph, accent);
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
    }
    true
}

/// 无缓存 vList4：通栏圆角色条，左侧浅色占位块。
#[allow(clippy::too_many_arguments)]
fn paint_vlist4_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "vList4") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let row = h / n.max(1);
    let bar_h = ((f64::from(row) * 0.86).round() as i32).max(16);
    for (i, &ti) in tops.iter().enumerate() {
        let cy = y + i as i32 * row + (row - bar_h) / 2;
        paint_smartart_node_ex(
            rgb, width, height, dpi, x, cy, w, bar_h, accent, 255, accent, 0, false, false, "",
            &fonts, Some(16_667),
        );
        let pic_w = ((f64::from(w) * 0.20).round() as i32).max(12);
        let pic_h = ((f64::from(bar_h) * 0.80).round() as i32).max(10);
        let px = x + ((f64::from(w) * 0.023).round() as i32);
        let py = cy + (bar_h - pic_h) / 2;
        paint_smartart_node_ex(
            rgb, width, height, dpi, px, py, pic_w, pic_h, pale, 255, pale, 0, false, false, "",
            &fonts, Some(16_667),
        );
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            px + pic_w + 6,
            cy,
            w - pic_w - 16,
            bar_h,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
    }
    true
}

/// 无缓存 vList3：左圆加向左五边形色条。
#[allow(clippy::too_many_arguments)]
fn paint_vlist3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "vList3") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let row = h / n.max(1);
    let bar_h = ((f64::from(row) * 0.78).round() as i32).max(16);
    for (i, &ti) in tops.iter().enumerate() {
        let cy = y + i as i32 * row + (row - bar_h) / 2;
        let diam = bar_h.max(12);
        let ex = x + ((f64::from(w) * 0.08).round() as i32);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            ex,
            cy,
            diam,
            diam,
            pale,
            pale,
            0,
        );
        let bx = x + ((f64::from(w) * 0.220).round() as i32);
        let bw = ((f64::from(w) * 0.665).round() as i32).max(20);
        fill_poly(
            rgb,
            width,
            height,
            &sa_left_home_plate_poly(f64::from(bx), f64::from(cy), f64::from(bw), f64::from(bar_h)),
            accent,
        );
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            bx + bar_h / 4,
            cy,
            bw - bar_h / 2,
            bar_h,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
    }
    true
}

/// 无缓存 FramedTextPicture：浅色占位块加四角括号。
#[allow(clippy::too_many_arguments)]
fn paint_framed_text_picture_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "FramedTextPicture") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    let cols = if n <= 1 { 1 } else { 2 };
    let nrows = n.div_ceil(cols);
    let cell_w = w / cols as i32;
    let cell_h = h / nrows as i32;
    for (i, &ti) in tops.iter().enumerate() {
        let r = i / cols;
        let c = i % cols;
        let in_row = (n - r * cols).min(cols) as i32;
        let row_w = cell_w * in_row;
        let cx = x + (w - row_w) / 2 + c as i32 * cell_w;
        let cy = y + r as i32 * cell_h;
        let (px, py, pw, ph) = sa_rel_box(cx, cy, cell_w, cell_h, 0.02, 0.10, 0.36, 0.34);
        fill_rect(rgb, width, height, px, py, pw, ph, pale);
        let (tx, ty, tw, th) = sa_rel_box(cx, cy, cell_w, cell_h, 0.38, 0.42, 0.52, 0.42);
        let corner = ((tw.min(th) as f64) * 0.28).round() as i32;
        for (top, left, ox, oy) in [
            (true, true, tx, ty),
            (true, false, tx + tw - corner, ty),
            (false, true, tx, ty + th - corner),
            (false, false, tx + tw - corner, ty + th - corner),
        ] {
            paint_sa_corner_bracket(rgb, width, height, ox, oy, corner, corner, accent, top, left);
        }
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            ty,
            tw,
            th,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 AlternatingPictureBlocks：图片占位与文字左右交替。
#[allow(clippy::too_many_arguments)]
fn paint_alternating_picture_blocks_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "AlternatingPictureBlocks") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let row = h / n.max(1);
    let bar_h = ((f64::from(row) * 0.86).round() as i32).max(16);
    let pic_w = ((f64::from(w) * 0.30).round() as i32).max(16);
    let text_w = ((f64::from(w) * 0.66).round() as i32).max(20);
    let gap = ((w - pic_w - text_w) / 3).max(2);
    for (i, &ti) in tops.iter().enumerate() {
        let cy = y + i as i32 * row + (row - bar_h) / 2;
        let pic_left = i % 2 == 0;
        let px = if pic_left { x + gap } else { x + w - gap - pic_w };
        let tx = if pic_left {
            x + w - gap - text_w
        } else {
            x + gap
        };
        fill_rect(rgb, width, height, px, cy, pic_w, bar_h, accent);
        fill_rect(rgb, width, height, tx, cy, text_w, bar_h, accent);
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            tx,
            cy,
            text_w,
            bar_h,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
    }
    true
}

/// 无缓存 AlternatingPictureCircles：圆环、浅色圆和左右交替的占位矩形。
#[allow(clippy::too_many_arguments)]
fn paint_alternating_picture_circles_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "AlternatingPictureCircles") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let inner = apply_tint(accent, 40_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let row = h / n.max(1);
    let diam = ((f64::from(row) * 0.72).round() as i32).min((f64::from(w) * 0.22).round() as i32).max(16);
    let cx = x + w / 2 - diam / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cy = y + i as i32 * row + (row - diam) / 2;
        let bar_w = ((f64::from(w) * 0.28).round() as i32).max(16);
        let bar_h = ((f64::from(diam) * 0.72).round() as i32).max(10);
        let by = cy + (diam - bar_h) / 2;
        let bx = if i % 2 == 0 {
            cx - bar_w + diam / 5
        } else {
            cx + diam - diam / 5
        };
        fill_rect(rgb, width, height, bx, by, bar_w, bar_h, pale);
        fill_smartart_ellipse(rgb, width, height, cx, cy, diam, diam, accent, accent, 0);
        let hole = ((f64::from(diam) * 0.72).round() as i32).max(8);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx + (diam - hole) / 2,
            cy + (diam - hole) / 2,
            hole,
            hole,
            inner,
            inner,
            0,
        );
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let inner_box = ((f64::from(hole) * 0.62).round() as i32).max(10);
            let pt = linear_process_font_pt(text, dpi, &fonts, inner_box, inner_box, dark, 0.08);
            paint_smartart_label(
                rgb,
                width,
                height,
                dpi,
                cx + (diam - inner_box) / 2,
                cy + (diam - inner_box) / 2,
                inner_box,
                inner_box,
                text,
                &fonts,
                dark,
                "ctr",
                "ctr",
                None,
                true,
                Some([0, 0, 0, 0]),
                Some(pt),
            );
        }
        if (i as i32) + 1 < n {
            let dot = ((f64::from(diam) * 0.18).round() as i32).max(4);
            fill_smartart_ellipse(
                rgb,
                width,
                height,
                cx + (diam - dot) / 2,
                cy + diam + 2,
                dot,
                dot,
                accent,
                accent,
                0,
            );
        }
    }
    true
}

/// 无缓存 SnapshotPictureList：占位矩形压在框上，标题在下沿。先填左列。
#[allow(clippy::too_many_arguments)]
fn paint_snapshot_picture_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "SnapshotPictureList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let frame = apply_tint(accent, 20_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    let cols = if n <= 1 { 1 } else { 2 };
    let nrows = n.div_ceil(cols);
    let cell_w = w / cols as i32;
    let cell_h = h / nrows as i32;
    for (i, &ti) in tops.iter().enumerate() {
        let c = i / nrows;
        let r = i % nrows;
        let cx = x + c as i32 * cell_w;
        let cy = y + r as i32 * cell_h;
        let (fx, fy, fw, fh) = sa_rel_box(cx, cy, cell_w, cell_h, 0.08, 0.22, 0.62, 0.48);
        fill_rect(rgb, width, height, fx + 8, fy + 8, fw, fh, frame);
        fill_rect(rgb, width, height, fx, fy, fw, fh, pale);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            fx,
            fy + fh - 16,
            fw,
            16,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 两项以上时按两列排，末行居中。返回该项格子。
fn sa_two_col_cell(i: usize, n: usize, x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
    let cols = if n <= 1 { 1 } else { 2 };
    let nrows = n.div_ceil(cols);
    let r = i / cols;
    let c = i % cols;
    let in_row = (n - r * cols).min(cols);
    let cell_w = w / cols as i32;
    let cell_h = h / nrows as i32;
    let row_w = cell_w * in_row as i32;
    (
        x + (w - row_w) / 2 + c as i32 * cell_w,
        y + r as i32 * cell_h,
        cell_w,
        cell_h,
    )
}

/// 无缓存 hList7：竖向卡片、浅色圆和底部左右箭头。
#[allow(clippy::too_many_arguments)]
fn paint_hlist7_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hList7") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let gap = 4;
    let card_w = ((w - gap * (n - 1)) / n.max(1)).max(16);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + i as i32 * (card_w + gap);
        paint_smartart_node_ex(
            rgb, width, height, dpi, cx, y, card_w, h, accent, 255, accent, 0, false, false, "",
            &fonts, Some(16_667),
        );
        let diam = ((f64::from(card_w) * 0.76).round() as i32)
            .min((f64::from(h) * 0.33).round() as i32)
            .max(12);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx + (card_w - diam) / 2,
            y + ((f64::from(h) * 0.06).round() as i32),
            diam,
            diam,
            pale,
            pale,
            0,
        );
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            y + ((f64::from(h) * 0.42).round() as i32),
            card_w,
            ((f64::from(h) * 0.28).round() as i32).max(16),
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
    }
    let aw = ((f64::from(w) * 0.92).round() as i32).max(20);
    let ah = ((f64::from(h) * 0.15).round() as i32).max(8);
    let ax = x + (w - aw) / 2;
    let ay = y + h - ah - 4;
    fill_poly(
        rgb,
        width,
        height,
        &sa_left_right_arrow_poly(
            f64::from(ax) + f64::from(aw) * 0.5,
            f64::from(ay) + f64::from(ah) * 0.5,
            f64::from(aw),
            f64::from(ah),
            0.0,
        ),
        pale,
    );
    true
}

/// 无缓存 SpiralPicture：左侧大块，右侧递减占位块。
#[allow(clippy::too_many_arguments)]
fn paint_spiral_picture_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "SpiralPicture") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    if n == 1 {
        let (px, py, pw, ph) = sa_rel_box(x, y, w, h, 0.08, 0.06, 0.84, 0.78);
        fill_rect(rgb, width, height, px, py, pw, ph, accent);
        paint_sa_plain_label(
            rgb, width, height, dpi, px, py + ph, pw, 20, nodes[tops[0]].text.trim(), &fonts, dark,
        );
        return true;
    }
    let (px, py, pw, ph) = sa_rel_box(x, y, w, h, 0.0, 0.0, 0.614, 0.90);
    fill_rect(rgb, width, height, px, py, pw, ph, accent);
    let pics = [
        (0.627, 0.000, 0.373, 0.565),
        (0.772, 0.585, 0.228, 0.345),
        (0.627, 0.729, 0.133, 0.201),
        (0.627, 0.585, 0.133, 0.124),
    ];
    for (i, _) in tops.iter().enumerate().skip(1) {
        let slot = pics[(i - 1).min(pics.len() - 1)];
        let (rx, ry, rw, rh) = sa_rel_box(x, y, w, h, slot.0, slot.1, slot.2, slot.3);
        fill_rect(rgb, width, height, rx, ry, rw, rh, accent);
    }
    if n >= 3 {
        let (rx, ry, rw, rh) = sa_rel_box(x, y, w, h, 0.627, 0.729, 0.133, 0.201);
        fill_rect(rgb, width, height, rx, ry, rw, rh, accent);
        let (rx, ry, rw, rh) = sa_rel_box(x, y, w, h, 0.627, 0.585, 0.133, 0.124);
        fill_rect(rgb, width, height, rx, ry, rw, rh, accent);
    }
    let label_w = ((f64::from(w) * 0.08).round() as i32).max(16);
    let label_h = ((f64::from(h) * 0.07).round() as i32).max(14);
    for (i, &ti) in tops.iter().enumerate() {
        let lx = x + ((f64::from(w) * (0.72 + 0.09 * i as f64)).round() as i32);
        let ly = y + h - label_h;
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            lx - 8,
            ly + label_h / 3,
            6,
            6,
            accent,
            accent,
            0,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            lx,
            ly,
            label_w,
            label_h,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 BubblePictureList：由大到小的圆，文字在旁。
#[allow(clippy::too_many_arguments)]
fn paint_bubble_picture_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "BubblePictureList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    // 三项时按 Office 金样：甲最大在左下，乙最小在中右，丙居中偏上。
    let slots = [
        (0.237, 0.424, 0.239, 0.576, 0.000, 0.128, 0.22, 0.22),
        (0.494, 0.533, 0.125, 0.301, 0.645, 0.551, 0.22, 0.22),
        (0.445, 0.108, 0.161, 0.386, 0.632, 0.128, 0.22, 0.22),
    ];
    for (i, &ti) in tops.iter().enumerate() {
        let (bx, by, bw, bh, tx, ty, tw, th) = if i < slots.len() {
            slots[i]
        } else {
            let t = i as f64;
            (
                0.20 + 0.12 * (t % 3.0),
                0.20 + 0.18 * ((t / 3.0).floor()),
                0.12,
                0.22,
                0.70,
                0.20 + 0.18 * ((t / 3.0).floor()),
                0.22,
                0.18,
            )
        };
        let (cx, cy, cw, ch) = sa_rel_box(x, y, w, h, bx, by, bw, bh);
        let diam = cw.min(ch).max(12);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx + (cw - diam) / 2,
            cy + (ch - diam) / 2,
            diam,
            diam,
            pale,
            accent,
            2,
        );
        let (lx, ly, lw, lh) = sa_rel_box(x, y, w, h, tx, ty, tw, th);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            lx,
            ly,
            lw,
            lh,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    for (rx, ry, rw) in [(0.389, 0.000, 0.071), (0.579, 0.013, 0.053), (0.632, 0.836, 0.039)] {
        let (cx, cy, cw, ch) = sa_rel_box(x, y, w, h, rx, ry, rw, rw * f64::from(w) / f64::from(h.max(1)));
        let diam = cw.min(ch).max(6);
        stroke_sa_circle(
            rgb,
            width,
            height,
            f64::from(cx) + f64::from(diam) * 0.5,
            f64::from(cy) + f64::from(diam) * 0.5,
            f64::from(diam) * 0.5,
            accent,
        );
    }
    true
}

/// 蛇形图片共用：两列末行居中。`kind` 决定题注位置。
#[allow(clippy::too_many_arguments)]
fn paint_bending_picture_common(
    pkg: &Package,
    data_part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    kind: u8,
) -> bool {
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    for (i, &ti) in tops.iter().enumerate() {
        let (cx, cy, cw, ch) = sa_two_col_cell(i, n, x, y, w, h);
        let pic_w = ((f64::from(cw) * 0.78).round() as i32).max(16);
        let pic_h = ((f64::from(ch) * 0.62).round() as i32).max(16);
        let px = cx + (cw - pic_w) / 2;
        let py = cy + 4;
        if kind == 4 {
            paint_smartart_node_ex(
                rgb, width, height, dpi, px, py, pic_w, pic_h, white, 255, accent, 2, false, false,
                "", &fonts, Some(16_667),
            );
            let bar_h = ((f64::from(ch) * 0.22).round() as i32).max(12);
            fill_rect(rgb, width, height, px, py + pic_h, pic_w, bar_h, accent);
            paint_sa_contrast_label(
                rgb,
                width,
                height,
                dpi,
                px,
                py + pic_h,
                pic_w - bar_h,
                bar_h,
                nodes[ti].text.trim(),
                &fonts,
                accent,
            );
            let diam = bar_h + 4;
            fill_smartart_ellipse(
                rgb,
                width,
                height,
                px + pic_w - diam,
                py + pic_h - 2,
                diam,
                diam,
                pale,
                pale,
                0,
            );
        } else {
            fill_rect(rgb, width, height, px, py, pic_w, pic_h, pale);
            match kind {
                0 => {
                    let bar_h = ((f64::from(pic_h) * 0.24).round() as i32).max(12);
                    fill_round(
                        rgb,
                        width,
                        height,
                        px,
                        py + pic_h - bar_h,
                        pic_w,
                        bar_h,
                        0,
                        RgbaFill {
                            color: accent,
                            alpha: 160,
                            on: true,
                        },
                        None,
                    );
                    paint_sa_contrast_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        px,
                        py + pic_h - bar_h,
                        pic_w,
                        bar_h,
                        nodes[ti].text.trim(),
                        &fonts,
                        accent,
                    );
                }
                1 => {
                    let bw = ((f64::from(pic_w) * 0.54).round() as i32).max(16);
                    let bh = ((f64::from(pic_h) * 0.64).round() as i32).max(16);
                    fill_rect(rgb, width, height, px - 8, py + pic_h - bh + 4, bw, bh, accent);
                    paint_sa_contrast_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        px - 8,
                        py + pic_h - bh + 4,
                        bw,
                        bh,
                        nodes[ti].text.trim(),
                        &fonts,
                        accent,
                    );
                }
                2 => {
                    let bar_h = ((f64::from(ch) * 0.20).round() as i32).max(12);
                    let bar_w = ((f64::from(pic_w) * 0.86).round() as i32).max(16);
                    let bx = px + pic_w - bar_w + 6;
                    let by = py + pic_h - bar_h / 2;
                    fill_rect(rgb, width, height, bx, by, bar_w, bar_h, accent);
                    paint_sa_contrast_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        bx,
                        by,
                        bar_w,
                        bar_h,
                        nodes[ti].text.trim(),
                        &fonts,
                        accent,
                    );
                }
                3 => {
                    let bar_h = ((f64::from(ch) * 0.24).round() as i32).max(14);
                    let bar_w = ((f64::from(pic_w) * 0.90).round() as i32).max(16);
                    let bx = px + pic_w - bar_w + 4;
                    let by = py + pic_h - bar_h / 2;
                    // Office 金样把标注尖角放到色条上方，看起来像波浪上沿。
                    let geom = sa_prst_geom("wedgeRectCallout", &[("adj1", 20250), ("adj2", -60700)]);
                    smartart_paint_preset_fill(
                        rgb,
                        width,
                        height,
                        bx,
                        by,
                        bar_w,
                        bar_h,
                        "wedgeRectCallout",
                        Some(&geom),
                        accent,
                        255,
                        None,
                        accent,
                        0,
                    );
                    paint_sa_contrast_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        bx,
                        by + 4,
                        bar_w,
                        bar_h - 4,
                        nodes[ti].text.trim(),
                        &fonts,
                        accent,
                    );
                }
                _ => {}
            }
        }
    }
    true
}

macro_rules! bending_picture_fallback {
    ($name:ident, $tail:expr, $kind:expr) => {
        #[allow(clippy::too_many_arguments)]
        fn $name(
            pkg: &Package,
            host_part: &str,
            data_part: &str,
            layout_rid: Option<&str>,
            rgb: &mut [u8],
            width: u32,
            height: u32,
            dpi: RenderDpi,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
        ) -> bool {
            if !smartart_layout_tail_is(pkg, host_part, layout_rid, $tail) {
                return false;
            }
            paint_bending_picture_common(
                pkg, data_part, rgb, width, height, dpi, x, y, w, h, $kind,
            )
        }
    };
}

bending_picture_fallback!(
    paint_bending_picture_semi_fallback,
    "BendingPictureSemiTransparentText",
    0
);
bending_picture_fallback!(paint_bending_picture_blocks_fallback, "BendingPictureBlocks", 1);
bending_picture_fallback!(
    paint_bending_picture_caption_fallback,
    "BendingPictureCaption",
    2
);
bending_picture_fallback!(
    paint_bending_picture_caption_list_fallback,
    "BendingPictureCaptionList",
    3
);
bending_picture_fallback!(paint_blist2_fallback, "bList2", 4);

/// 无缓存 AscendingPictureAccentProcess：左下到右上的色条和浅色圆。
#[allow(clippy::too_many_arguments)]
fn paint_ascending_picture_accent_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "AscendingPictureAccentProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let fonts = minor_fonts(pkg);
    let n = tops.len().max(1) as i32;
    for (i, &ti) in tops.iter().enumerate() {
        let t = i as f64 / f64::from((n - 1).max(1));
        let bar_w = ((f64::from(w) * 0.45).round() as i32).max(24);
        let bar_h = ((f64::from(h) * 0.16).round() as i32).max(14);
        let diam = ((f64::from(h) * 0.28).round() as i32).max(16);
        let bx = x + ((f64::from(w) * (0.12 + 0.42 * t)).round() as i32);
        let by = y + h - bar_h - ((f64::from(h) * (0.08 + 0.52 * t)).round() as i32);
        let cx = bx - diam / 2;
        let cy = by - diam / 3;
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bar_w, bar_h, accent, 255, accent, 0, false, false, "",
            &fonts, Some(16_667),
        );
        fill_smartart_ellipse(rgb, width, height, cx, cy, diam, diam, pale, pale, 0);
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            bx + diam / 3,
            by,
            bar_w - diam / 3,
            bar_h,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
        if i + 1 < tops.len() {
            for k in 0..3 {
                let dx = bx + bar_w / 2 + k * 8;
                let dy = by - 10 - k * 8;
                fill_smartart_ellipse(rgb, width, height, dx, dy, 6, 6, accent, accent, 0);
            }
        }
    }
    let top_x = x + w / 2;
    let top_y = y + 8;
    for (dx, dy) in [(0, 10), (-10, 4), (10, 4), (-16, 14), (16, 14), (0, 20)] {
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            top_x + dx,
            top_y + dy,
            6,
            6,
            accent,
            accent,
            0,
        );
    }
    true
}

/// 无缓存 pList2：浅色底板、上方占位块和下方色条。
#[allow(clippy::too_many_arguments)]
fn paint_plist2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "pList2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let fonts = minor_fonts(pkg);
    let plate_h = ((f64::from(h) * 0.45).round() as i32).max(20);
    paint_smartart_node_ex(
        rgb, width, height, dpi, x, y, w, plate_h, pale, 255, pale, 0, false, false, "", &fonts,
        Some(16_667),
    );
    let n = tops.len() as i32;
    let gap = 6;
    let card_w = ((w - gap * (n + 1)) / n.max(1)).max(16);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + gap + i as i32 * (card_w + gap);
        let pic_h = ((f64::from(plate_h) * 0.72).round() as i32).max(12);
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            cx,
            y + (plate_h - pic_h) / 2,
            card_w,
            pic_h,
            apply_tint(accent, 35_000),
            255,
            pale,
            1,
            false,
            false,
            "",
            &fonts,
            Some(12_000),
        );
        let bar_y = y + plate_h;
        let bar_h = h - plate_h;
        paint_smartart_node_ex(
            rgb, width, height, dpi, cx, bar_y, card_w, bar_h, accent, 255, accent, 0, false, false,
            "", &fonts, Some(12_000),
        );
        let text_h = ((f64::from(bar_h) * 0.42).round() as i32).max(16);
        let label = label_contrast_color_alpha(accent, 255);
        let text = nodes[ti].text.trim();
        let pt = linear_process_font_pt(text, dpi, &fonts, card_w, text_h, label, 0.12);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            bar_y + 4,
            card_w,
            text_h,
            text,
            &fonts,
            label,
            "t",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 CaptionedPictures：白底描边框，上图下字。
#[allow(clippy::too_many_arguments)]
fn paint_captioned_pictures_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "CaptionedPictures") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let gap = 8;
    let card_w = ((w - gap * (n - 1)) / n.max(1)).max(16);
    let card_h = ((f64::from(h) * 0.72).round() as i32).max(24);
    let card_y = y + (h - card_h) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + i as i32 * (card_w + gap);
        paint_smartart_node_ex(
            rgb, width, height, dpi, cx, card_y, card_w, card_h, white, 255, accent, 1, false, true,
            "", &fonts, None,
        );
        let pic = ((f64::from(card_w) * 0.86).round() as i32).max(12);
        fill_rect(
            rgb,
            width,
            height,
            cx + (card_w - pic) / 2,
            card_y + 6,
            pic,
            ((f64::from(card_h) * 0.62).round() as i32).max(12),
            pale,
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            card_y + ((f64::from(card_h) * 0.68).round() as i32),
            card_w,
            ((f64::from(card_h) * 0.28).round() as i32).max(14),
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 PictureLineup：上色块下白底，左侧竖线。
#[allow(clippy::too_many_arguments)]
fn paint_picture_lineup_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PictureLineup") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let col_w = (w / n.max(1)).max(16);
    let pic_h = h / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + i as i32 * col_w;
        fill_rect(rgb, width, height, cx, y, col_w, pic_h, accent);
        fill_rect(rgb, width, height, cx, y + pic_h, 2, h - pic_h, accent);
        fill_rect(rgb, width, height, cx + 2, y + pic_h, col_w - 2, h - pic_h, white);
        let text = nodes[ti].text.trim();
        let text_h = ((f64::from(h - pic_h) * 0.38).round() as i32).max(16);
        let pt = linear_process_font_pt(text, dpi, &fonts, col_w - 10, text_h, dark, 0.12);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            cx + 6,
            y + pic_h + 4,
            col_w - 10,
            text_h,
            text,
            &fonts,
            dark,
            "t",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 pList1：圆角色块，文字在下方。两项以上两列，末行居中。
#[allow(clippy::too_many_arguments)]
fn paint_plist1_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "pList1") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    for (i, &ti) in tops.iter().enumerate() {
        let (cx, cy, cw, ch) = sa_two_col_cell(i, n, x, y, w, h);
        let pic_w = ((f64::from(cw) * 0.78).round() as i32).max(16);
        let pic_h = ((f64::from(ch) * 0.58).round() as i32).max(16);
        let px = cx + (cw - pic_w) / 2;
        paint_smartart_node_ex(
            rgb, width, height, dpi, px, cy + 4, pic_w, pic_h, accent, 255, accent, 0, false, false,
            "", &fonts, Some(16_667),
        );
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            cy + pic_h + 8,
            cw,
            ((f64::from(ch) * 0.28).round() as i32).max(14),
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 PictureStrips：浅色竖条压在白底横条上。
#[allow(clippy::too_many_arguments)]
fn paint_picture_strips_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PictureStrips") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let row_h = (h / n.max(1)).max(16);
    for (i, &ti) in tops.iter().enumerate() {
        let ry = y + i as i32 * row_h;
        let bar_h = ((f64::from(row_h) * 0.72).round() as i32).max(12);
        let bar_y = ry + (row_h - bar_h) / 2;
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            x + ((f64::from(w) * 0.04).round() as i32),
            bar_y,
            ((f64::from(w) * 0.96).round() as i32).max(16),
            bar_h,
            white,
            255,
            accent,
            1,
            false,
            true,
            "",
            &fonts,
            None,
        );
        let pic_w = ((f64::from(w) * 0.21).round() as i32).max(12);
        let pic_h = ((f64::from(row_h) * 0.86).round() as i32).max(12);
        fill_rect(rgb, width, height, x, ry, pic_w, pic_h, pale);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            x + pic_w + 6,
            bar_y,
            w - pic_w - 10,
            bar_h,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 PictureGrid：文字在浅色块上方。两项以上两列，末行居中。
#[allow(clippy::too_many_arguments)]
fn paint_picture_grid_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PictureGrid") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    for (i, &ti) in tops.iter().enumerate() {
        let (cx, cy, cw, ch) = sa_two_col_cell(i, n, x, y, w, h);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            cy,
            cw,
            ((f64::from(ch) * 0.16).round() as i32).max(12),
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
        let pic = ((f64::from(cw.min(ch)) * 0.72).round() as i32).max(16);
        fill_rect(
            rgb,
            width,
            height,
            cx + (cw - pic) / 2,
            cy + ((f64::from(ch) * 0.18).round() as i32),
            pic,
            pic,
            pale,
        );
    }
    true
}

/// 无缓存 PictureAccentBlocks：色块，文字在左侧。
#[allow(clippy::too_many_arguments)]
fn paint_picture_accent_blocks_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PictureAccentBlocks") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len();
    let slots = if n == 1 {
        vec![(0.30, 0.26, 0.40, 0.48)]
    } else if n == 2 {
        vec![(0.21, 0.40, 0.36, 0.47), (0.64, 0.40, 0.36, 0.47)]
    } else {
        vec![
            (0.21, 0.53, 0.36, 0.47),
            (0.64, 0.53, 0.36, 0.47),
            (0.64, 0.00, 0.36, 0.47),
        ]
    };
    for (i, &ti) in tops.iter().enumerate() {
        let slot = if i < slots.len() {
            slots[i]
        } else {
            (0.21 + 0.43 * ((i % 2) as f64), 0.10 + 0.28 * ((i / 2) as f64), 0.36, 0.26)
        };
        let (bx, by, bw, bh) = sa_rel_box(x, y, w, h, slot.0, slot.1, slot.2, slot.3);
        fill_rect(rgb, width, height, bx, by, bw, bh, accent);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            (bx - 28).max(x),
            by + bh - 22,
            28,
            20,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 PictureAccentList：横排圆角色条。没有图片时不另画占位块。
#[allow(clippy::too_many_arguments)]
fn paint_picture_accent_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "PictureAccentList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let gap = 8;
    let bar_w = ((w - gap * (n - 1)) / n.max(1)).max(16);
    let bar_h = ((f64::from(h) * 0.16).round() as i32).max(14);
    let by = y + (h - bar_h) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let bx = x + i as i32 * (bar_w + gap);
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bar_w, bar_h, accent, 255, accent, 0, false, false, "",
            &fonts, Some(12_000),
        );
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            bar_w,
            bar_h,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
    }
    true
}

/// 无缓存 hProcess10：浅色块在后，色块叠在右下，项间向右箭头。
#[allow(clippy::too_many_arguments)]
fn paint_hprocess10_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hProcess10") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let slot = (w / n.max(1)).max(20);
    let side = ((f64::from(slot) * 0.62).round() as i32).max(16);
    let mid_y = y + h / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let sx = x + i as i32 * slot + 4;
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            sx,
            mid_y - side / 2,
            side,
            side,
            pale,
            255,
            pale,
            0,
            false,
            false,
            "",
            &fonts,
            Some(12_000),
        );
        let bx = sx + side / 6;
        let by = mid_y - side / 6;
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, side, side, accent, 255, accent, 0, false, false, "",
            &fonts, Some(12_000),
        );
        paint_sa_contrast_label(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            side,
            side,
            nodes[ti].text.trim(),
            &fonts,
            accent,
        );
        if (i as i32) + 1 < n {
            let ax = sx + side + 4;
            let ay = mid_y - 6;
            fill_poly(
                rgb,
                width,
                height,
                &sa_right_arrow_poly(f64::from(ax), f64::from(ay), f64::from(slot - side - 8).max(10.0), 12.0, 0.5, 0.45),
                pale,
            );
        }
    }
    true
}

/// 无缓存 CircularPictureCallout：大圆在左，小圆和文字在右。
#[allow(clippy::too_many_arguments)]
fn paint_circular_picture_callout_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "CircularPictureCallout") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 || tops.is_empty() {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let big = ((f64::from(h) * 0.86).round() as i32).min((f64::from(w) * 0.48).round() as i32).max(24);
    let bx = x;
    let by = y + (h - big) / 2;
    fill_smartart_ellipse(rgb, width, height, bx, by, big, big, pale, pale, 0);
    paint_sa_plain_label(
        rgb,
        width,
        height,
        dpi,
        bx,
        by,
        big,
        big,
        nodes[tops[0]].text.trim(),
        &fonts,
        white,
    );
    let rest = tops.len().saturating_sub(1).max(1) as i32;
    let small = ((f64::from(h) * 0.28).round() as i32).max(14);
    for (i, &ti) in tops.iter().enumerate().skip(1) {
        let row = (i - 1) as i32;
        let cy = y + ((f64::from(h) * (row as f64 + 0.5) / f64::from(rest)).round() as i32) - small / 2;
        let cx = x + ((f64::from(w) * 0.58).round() as i32);
        fill_rect(rgb, width, height, bx + big - 4, cy + small / 2, cx - (bx + big) + 8, 2, accent);
        fill_smartart_ellipse(rgb, width, height, cx, cy, small, small, pale, pale, 0);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx + small + 4,
            cy,
            ((f64::from(w) * 0.22).round() as i32).max(16),
            small,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 CirclePictureHierarchy：圆在左，文字在右。按数据顺序横排。
#[allow(clippy::too_many_arguments)]
fn paint_circle_picture_hierarchy_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "CirclePictureHierarchy") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let slot = (w / n.max(1)).max(20);
    let diam = ((f64::from(h) * 0.22).round() as i32).min(slot / 2).max(14);
    let cy = y + (h - diam) / 2;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + i as i32 * slot;
        fill_smartart_ellipse(rgb, width, height, cx, cy, diam, diam, accent, accent, 0);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            cx + diam + 4,
            cy,
            slot - diam - 6,
            diam,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 AccentedPicture：第一项是大圆角块，其余项是右侧浅色圆。
#[allow(clippy::too_many_arguments)]
fn paint_accented_picture_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "AccentedPicture") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 || tops.is_empty() {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let card_w = ((f64::from(w) * 0.62).round() as i32).max(24);
    let card_h = ((f64::from(h) * 0.86).round() as i32).max(24);
    let cy = y + (h - card_h) / 2;
    paint_smartart_node_ex(
        rgb, width, height, dpi, x, cy, card_w, card_h, pale, 255, pale, 0, false, false, "",
        &fonts, Some(16_667),
    );
    paint_sa_plain_label(
        rgb,
        width,
        height,
        dpi,
        x + 8,
        cy + card_h - 28,
        card_w / 2,
        24,
        nodes[tops[0]].text.trim(),
        &fonts,
        theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]),
    );
    let rest = tops.len().saturating_sub(1).max(1) as i32;
    let diam = ((f64::from(h) * 0.24).round() as i32).max(16);
    for (i, &ti) in tops.iter().enumerate().skip(1) {
        let row = (i - 1) as i32;
        let ey = cy + ((f64::from(card_h) * row as f64 / f64::from(rest)).round() as i32);
        let ex = x + card_w - diam / 3;
        fill_smartart_ellipse(rgb, width, height, ex, ey, diam, diam, pale, [255, 255, 255], 2);
        paint_sa_plain_label(
            rgb,
            width,
            height,
            dpi,
            ex + diam + 4,
            ey,
            ((f64::from(w) * 0.18).round() as i32).max(16),
            diam,
            nodes[ti].text.trim(),
            &fonts,
            dark,
        );
    }
    true
}

/// 无缓存 TextCardSideLineWideImage：左侧竖线，文字在中，浅色占位在右。
#[allow(clippy::too_many_arguments)]
fn paint_text_card_side_line_wide_image_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardSideLineWideImage") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let pale = apply_tint(accent, 50_000);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let n = tops.len() as i32;
    let row_h = (h / n.max(1)).max(16);
    for (i, &ti) in tops.iter().enumerate() {
        let ry = y + i as i32 * row_h;
        fill_rect(rgb, width, height, x, ry + 4, 3, row_h - 8, accent);
        let text = nodes[ti].text.trim();
        let text_w = ((f64::from(w) * 0.42).round() as i32).max(16);
        let text_h = ((f64::from(row_h) * 0.36).round() as i32).max(14);
        let pt = linear_process_font_pt(text, dpi, &fonts, text_w, text_h, dark, 0.12);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            x + 10,
            ry + (row_h - text_h) / 2,
            text_w,
            text_h,
            text,
            &fonts,
            dark,
            "ctr",
            "l",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
        let pic_w = ((f64::from(w) * 0.40).round() as i32).max(16);
        let pic_h = ((f64::from(row_h) * 0.72).round() as i32).max(12);
        fill_rect(
            rgb,
            width,
            height,
            x + w - pic_w,
            ry + (row_h - pic_h) / 2,
            pic_w,
            pic_h,
            pale,
        );
    }
    true
}

/// 无绘图缓存时按 uniqueId 走专用回退。对得上返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_smartart_dedicated(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if paint_org_chart_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_hierarchy2_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_hierarchy_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_default_list_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_list_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_vlist6_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_chevron_list_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_text_card_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_target_list_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_trapezoid_list_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_cycle1_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_cycle8_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_cycle3_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_cycle2_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_cycle_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_process5_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_matrix_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_accent_process_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_hbullet_list_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_pyramid_list_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_segmented_pyramid_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_pyramid_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_radial_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_horg_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_vertical_chevron_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_grid_matrix_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_vertical_equation_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_chevron_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_equation_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_titled_matrix_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_linear_process_fallback(
        pkg,
        host_part,
        data_part,
        layout_rid,
        rgb,
        width,
        height,
        dpi,
        x,
        y,
        w,
        h,
    ) {
        return true;
    }
    if paint_vlist5_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hlist9_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vlist2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_lined_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_lprocess1_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_cycle6_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hierarchy3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hlist3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vertical_circle_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vertical_accent_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_cycle7_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_square_accent_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_lprocess2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_block_descending_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_radial2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_reverse_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_cycle4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vertical_curved_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vertical_action_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hierarchy4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_process4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hprocess9_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_descending_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hchevron3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_step_down_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bprocess4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_funnel_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_target1_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_venn1_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hierarchy5_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_horizontal_action_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_step_up_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_increasing_arrows_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hprocess3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_gear_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_target2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_venn2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_radial6_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_circle_relationship_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hprocess6_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_circle_arrow_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_venn3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_chart3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_balance1_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_plus_and_minus_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_opposing_ideas_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hprocess11_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hprocess4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hprocess7_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_phased_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_pie_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_increasing_circle_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_radial3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_radial4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_radial5_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bprocess2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bprocess3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vprocess5_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_substep_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_arrow1_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_arrow2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_alternating_hexagons_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hexagon_cluster_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_arrow3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_arrow4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_arrow5_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_arrow6_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_halfcircle_org_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hmultilevel_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_nameandtitle_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_radial_cluster_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_numbered_title_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_numbered_title_card_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_numbered_linear_arrow_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_alternating_circle_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_random_to_result_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_circle_accent_timeline_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_numbered_dots_vertical_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_numbered_dots_horizontal_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_small_dots_vertical_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_small_dots_horizontal_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bullet_timeline_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bullet_timeline_inverted_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_text_card_short_line_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_text_card_short_line_number_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_text_card_short_line_quote_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_text_card_short_line_wide_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_icon_circle_label_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_meet_the_team_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_meet_the_team_card_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_meet_the_team_oval_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_meet_the_team_card_vertical_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_text_card_side_line_icon_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_text_card_side_line_quote_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_titled_picture_blocks_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_title_picture_lineup_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vlist4_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vlist3_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_framed_text_picture_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_alternating_picture_blocks_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_alternating_picture_circles_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_snapshot_picture_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hlist7_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_spiral_picture_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bubble_picture_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bending_picture_semi_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bending_picture_blocks_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bending_picture_caption_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_bending_picture_caption_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_blist2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_ascending_picture_accent_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_plist2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_captioned_pictures_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_picture_lineup_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_plist1_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_picture_strips_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_picture_grid_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_picture_accent_blocks_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_picture_accent_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hprocess10_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_circular_picture_callout_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_circle_picture_hierarchy_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_accented_picture_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_text_card_side_line_wide_image_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_hlist2_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_cloud_grid_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_alternating_wave_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_numbered_drop_pin_timeline_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_org_chart_circle_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_org_chart_oval_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_connected_circle_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    if paint_vertical_bubbles_timeline_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, x, y, w, h,
    ) {
        return true;
    }
    false
}

/// 无绘图缓存时，基本流程（process1，横向）与垂直流程（process2，纵向）按布局定义里的
/// 线性约束排版：
/// process1：节点 h = 0.6 w，相邻过渡宽 = 0.4 节点宽；process2：节点 w = 1.8 h，相邻过渡高 = 0.5 节点高。
/// 沿排列方向铺满对象，另一方向居中；放不下时整体等比缩小。节点为圆角矩形（adj 0.1），无描边。
#[derive(Clone, Copy, PartialEq, Eq)]
enum LinearProcessDir {
    Horizontal,
    Vertical,
}

fn linear_process_dir(uid: &str) -> Option<LinearProcessDir> {
    match crate::smartart::layout_tail(uid)
        .to_ascii_lowercase()
        .as_str()
    {
        "process1" => Some(LinearProcessDir::Horizontal),
        "process2" => Some(LinearProcessDir::Vertical),
        _ => None,
    }
}

fn linear_process_boxes(
    dir: LinearProcessDir,
    n: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let nf = n as f64;
    let gaps = (n - 1) as f64;
    let (wf, hf) = (f64::from(w), f64::from(h));
    let (mut nw, mut nh, gap_f) = match dir {
        LinearProcessDir::Horizontal => {
            let mut nw = wf / (nf + 0.4 * gaps);
            let mut nh = 0.6 * nw;
            if nh > hf {
                nh = hf;
                nw = nh / 0.6;
            }
            (nw, nh, 0.4)
        }
        LinearProcessDir::Vertical => {
            let mut nh = hf / (nf + 0.5 * gaps);
            let mut nw = 1.8 * nh;
            if nw > wf {
                nw = wf;
                nh = nw / 1.8;
            }
            (nw, nh, 0.5)
        }
    };
    nw = nw.max(1.0);
    nh = nh.max(1.0);
    let mut out = Vec::with_capacity(n);
    match dir {
        LinearProcessDir::Horizontal => {
            let gap = gap_f * nw;
            let total = nf * nw + gaps * gap;
            let x0 = f64::from(x) + (wf - total) / 2.0;
            let by = (f64::from(y) + (hf - nh) / 2.0).round() as i32;
            for i in 0..n {
                let bx = (x0 + i as f64 * (nw + gap)).round() as i32;
                let bx2 = (x0 + i as f64 * (nw + gap) + nw).round() as i32;
                out.push((bx, by, (bx2 - bx).max(1), nh.round() as i32));
            }
        }
        LinearProcessDir::Vertical => {
            let gap = gap_f * nh;
            let total = nf * nh + gaps * gap;
            let y0 = f64::from(y) + (hf - total) / 2.0;
            let bx = (f64::from(x) + (wf - nw) / 2.0).round() as i32;
            for i in 0..n {
                let by = (y0 + i as f64 * (nh + gap)).round() as i32;
                let by2 = (y0 + i as f64 * (nh + gap) + nh).round() as i32;
                out.push((bx, by, nw.round() as i32, (by2 - by).max(1)));
            }
        }
    }
    out
}

/// 流程过渡箭头颜色：颜色定义里有过渡样式（sibTrans…）时用其中的填充色，通常是 accent1 tint 60%；
/// 颜色定义没有过渡样式时，过渡按默认黑色绘制。
fn smartart_style_label_fill(
    pkg: &Package,
    host_part: &str,
    layout_rid: Option<&str>,
    label: &str,
    fallback: [u8; 3],
) -> [u8; 3] {
    let Some(lo) = layout_rid else { return fallback; };
    let Ok(bytes) = pkg.get(host_part) else { return fallback; };
    let Ok(doc) = crate::xml::parse(bytes) else { return fallback; };
    let mut cs_rid = None;
    for el in ink_descendants(&doc.root) {
        if el.local_name() == "relIds" && el.attr_local("lo") == Some(lo) {
            cs_rid = el.attr_local("cs").map(str::to_string);
            break;
        }
    }
    let Some(cs) = cs_rid.filter(|s| !s.is_empty()) else { return fallback; };
    let Ok(cs_part) = crate::opc::resolve_id(pkg, host_part, &cs) else { return fallback; };
    let Ok(cs_bytes) = pkg.get(&cs_part) else { return fallback; };
    let Ok(cs_doc) = crate::xml::parse(cs_bytes) else { return fallback; };
    for el in ink_descendants(&cs_doc.root) {
        if el.local_name() != "styleLbl" || el.attr_local("name") != Some(label) {
            continue;
        }
        let Some(list) = el.child_by_local("fillClrLst") else { continue; };
        let Some(clr) = list.child_by_local("schemeClr") else { continue; };
        let mut base = match clr.attr_local("val") {
            Some(v) => theme_scheme(pkg, v).unwrap_or(fallback),
            None => fallback,
        };
        if let Some(t) = clr.child_by_local("tint").and_then(|t| t.attr_local("val")).and_then(|v| v.parse::<f64>().ok()) {
            base = dml_tint(base, t / 100000.0);
        }
        if let Some(a) = clr.child_by_local("alpha").and_then(|t| t.attr_local("val")).and_then(|v| v.parse::<f64>().ok()) {
            let a = (a / 100000.0).clamp(0.0, 1.0);
            base = base.map(|c| (f64::from(c) * a + 255.0 * (1.0 - a)).round() as u8);
        }
        return base;
    }
    fallback
}

fn linear_process_arrow_color(
    pkg: &Package,
    host_part: &str,
    layout_rid: Option<&str>,
    fill: [u8; 3],
) -> [u8; 3] {
    let tinted = dml_tint(fill, 0.6);
    let Some(lo) = layout_rid else {
        return tinted;
    };
    let Ok(bytes) = pkg.get(host_part) else {
        return tinted;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return tinted;
    };
    let mut cs_rid = None;
    for el in ink_descendants(&doc.root) {
        if el.local_name() == "relIds" && el.attr_local("lo") == Some(lo) {
            cs_rid = el.attr_local("cs").map(str::to_string);
            break;
        }
    }
    let Some(cs) = cs_rid.filter(|s| !s.is_empty()) else {
        return tinted;
    };
    let Ok(cs_part) = crate::opc::resolve_id(pkg, host_part, &cs) else {
        return tinted;
    };
    let Ok(cs_bytes) = pkg.get(&cs_part) else {
        return tinted;
    };
    let Ok(cs_doc) = crate::xml::parse(cs_bytes) else {
        return tinted;
    };
    for el in ink_descendants(&cs_doc.root) {
        if el.local_name() != "styleLbl" {
            continue;
        }
        let name = el.attr_local("name").unwrap_or("");
        if !name.contains("sibTrans") {
            continue;
        }
        let Some(list) = el.child_by_local("fillClrLst") else {
            continue;
        };
        let Some(clr) = list.child_by_local("schemeClr") else {
            continue;
        };
        let base = match clr.attr_local("val") {
            Some("accent1") | None => fill,
            Some(v) => theme_scheme(pkg, v).unwrap_or(fill),
        };
        let tint = clr
            .child_by_local("tint")
            .and_then(|t| t.attr_local("val"))
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v / 100000.0);
        return match tint {
            Some(t) => dml_tint(base, t),
            None => base,
        };
    }
    [0, 0, 0]
}

fn paint_linear_process_arrow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dir: LinearProcessDir,
    a: (i32, i32, i32, i32),
    b: (i32, i32, i32, i32),
    color: [u8; 3],
) {
    match dir {
        LinearProcessDir::Horizontal => {
            let g0 = f64::from(a.0 + a.2);
            let g1 = f64::from(b.0);
            let gap = g1 - g0;
            if gap <= 1.0 {
                return;
            }
            // 过渡两端留白 0.25 与 0.22 间距，箭头长 0.53 间距；箭头厚 = 过渡高 = 0.62 间距；
            // 块箭头杆厚 0.6 倍箭头厚，头部 0.5 倍箭头长。
            let len = 0.53 * gap;
            let x0 = g0 + (gap - len) / 2.0;
            let x1 = x0 + len;
            let cy = f64::from(a.1) + f64::from(a.3) / 2.0;
            let thick = 0.62 * gap;
            let shaft = 0.6 * thick / 2.0;
            let head = thick / 2.0;
            let hx = x1 - 0.5 * len;
            let pts = [
                (x0, cy - shaft),
                (hx, cy - shaft),
                (hx, cy - head),
                (x1, cy),
                (hx, cy + head),
                (hx, cy + shaft),
                (x0, cy + shaft),
            ];
            fill_poly(rgb, width, height, &pts, color);
        }
        LinearProcessDir::Vertical => {
            let g0 = f64::from(a.1 + a.3);
            let g1 = f64::from(b.1);
            let gap = g1 - g0;
            if gap <= 1.0 {
                return;
            }
            let len = 0.75 * gap;
            let y0 = g0 + (gap - len) / 2.0;
            let y1 = y0 + len;
            let cx = f64::from(a.0) + f64::from(a.2) / 2.0;
            let shaft = 0.54 * gap / 2.0;
            let head = 0.875 * gap / 2.0;
            let hy = y0 + len / 2.0;
            let pts = [
                (cx - shaft, y0),
                (cx + shaft, y0),
                (cx + shaft, hy),
                (cx + head, hy),
                (cx, y1),
                (cx - head, hy),
                (cx - shaft, hy),
            ];
            fill_poly(rgb, width, height, &pts, color);
        }
    }
}

/// 布局定义里节点文字的边距约束：四边 *Marg 以 primFontSz 为参照、fact 相同时取该比例；
/// 布局没有这类约束或各边比例不一致时返回 None。
fn layout_text_margin_factor(pkg: &Package, host_part: &str, layout_rid: Option<&str>) -> Option<f64> {
    let part = crate::opc::resolve_id(pkg, host_part, layout_rid?).ok()?;
    let doc = crate::xml::parse(pkg.get(&part).ok()?).ok()?;
    let mut found: Vec<f64> = Vec::new();
    let mut stack = vec![&doc.root];
    while let Some(el) = stack.pop() {
        if el.local_name() == "constr"
            && matches!(el.attr_local("type"), Some("lMarg" | "rMarg" | "tMarg" | "bMarg"))
            && el.attr_local("refType") == Some("primFontSz")
        {
            if let Some(f) = el.attr_local("fact").and_then(|v| v.parse::<f64>().ok()) {
                if f.is_finite() && f >= 0.0 && !found.iter().any(|g| (g - f).abs() < 1e-9) {
                    found.push(f);
                }
            }
        }
        stack.extend(el.element_children());
    }
    if found.len() == 1 {
        Some(found[0])
    } else {
        None
    }
}

/// 流程节点文字：从布局给定的 65pt 起逐磅缩小，直到文字放进扣除 0.3 倍字号边距后的节点框。
fn linear_process_font_pt(
    text: &str,
    dpi: RenderDpi,
    fonts: &MinorFonts,
    bw: i32,
    bh: i32,
    color: [u8; 3],
    marg_f: f64,
) -> f64 {
    let paras = split_smartart_label_paras(text);
    let mut pt = 65.0_f64;
    if paras.is_empty() {
        return pt;
    }
    loop {
        let built = build_smartart_text_lines(&paras, pt, dpi, fonts, color, "ctr");
        let max_w = built
            .iter()
            .map(|line| piece_width(line, &line.text, None))
            .fold(0.0_f64, f64::max);
        let total_h = built.iter().map(line_em).sum::<f64>();
        let marg = dpi.pt_to_px_font(pt) * marg_f;
        if (max_w <= f64::from(bw) - 2.0 * marg && total_h <= f64::from(bh) - 2.0 * marg)
            || pt <= 5.0
        {
            return pt;
        }
        pt -= 1.0;
    }
}

/// 无缓存的 process1/process2：成功绘制返回 true，其它布局返回 false 交给原回退。
#[allow(clippy::too_many_arguments)]
fn paint_linear_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    let Some(dir) = linear_process_dir(&uid) else {
        return false;
    };
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let arrow = linear_process_arrow_color(pkg, host_part, layout_rid, fill);
    let fonts = minor_fonts(pkg);
    let boxes = linear_process_boxes(dir, nodes.len(), x, y, w, h);
    for pair in boxes.windows(2) {
        paint_linear_process_arrow(rgb, width, height, dir, pair[0], pair[1], arrow);
    }
    let label = label_contrast_color_alpha(fill, 255);
    for (node, (bx, by, bw, bh)) in nodes.iter().zip(boxes) {
        paint_smartart_node_ex(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            bw,
            bh,
            fill,
            255,
            fill,
            0,
            false,
            false,
            "",
            &fonts,
            Some(10_000),
        );
        if node.text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            &node.text,
            dpi,
            &fonts,
            bw,
            bh,
            label,
            layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.3),
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            bw,
            bh,
            &node.text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}


// ---- 无绘图缓存的组织结构图（orgChart1）----
// 布局约束：节点复合框 h = 0.5 w（节点 2:1），层间距 sp 与同级间距 sibSp = 0.21 节点宽。
// 助理挂在父节点下方一层、竖线左侧，助理右边距竖线半个间距；普通下级排在助理层之下一行，
// 以父节点中心为中线左右均分。整体等比缩放后在对象内居中。
const ORG_GAP: f64 = 0.21;

struct OrgSlot {
    node: usize,
    cx: f64,
    level: usize,
    parent: Option<usize>,
    asst: bool,
}

struct OrgLayout {
    slots: Vec<OrgSlot>,
    left: f64,
    right: f64,
    levels: usize,
}

fn org_children(nodes: &[SmartArtNode], id: &str) -> Vec<usize> {
    nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref() == Some(id))
        .map(|(i, _)| i)
        .collect()
}

fn org_place(
    nodes: &[SmartArtNode],
    idx: usize,
    cx: f64,
    level: usize,
    parent: Option<usize>,
    depth: usize,
    out: &mut OrgLayout,
) {
    if depth > 32 {
        return;
    }
    out.slots.push(OrgSlot {
        node: idx,
        cx,
        level,
        parent,
        asst: false,
    });
    out.left = out.left.min(cx - 0.5);
    out.right = out.right.max(cx + 0.5);
    out.levels = out.levels.max(level + 1);
    let kids = org_children(nodes, &nodes[idx].model_id);
    let (assts, regs): (Vec<usize>, Vec<usize>) = kids.into_iter().partition(|&k| nodes[k].asst);
    let mut child_level = level + 1;
    if !assts.is_empty() {
        for (j, &a) in assts.iter().enumerate() {
            let lv = child_level + j;
            let acx = cx - ORG_GAP / 2.0 - 0.5;
            out.slots.push(OrgSlot {
                node: a,
                cx: acx,
                level: lv,
                parent: Some(idx),
                asst: true,
            });
            out.left = out.left.min(acx - 0.5);
            out.levels = out.levels.max(lv + 1);
        }
        child_level += assts.len();
    }
    if regs.is_empty() {
        return;
    }
    // 先量每个下级子树宽度，再并排。
    let mut subs = Vec::new();
    for &r in &regs {
        let mut sub = OrgLayout {
            slots: Vec::new(),
            left: f64::INFINITY,
            right: f64::NEG_INFINITY,
            levels: 0,
        };
        org_place(nodes, r, 0.0, 0, None, depth + 1, &mut sub);
        subs.push(sub);
    }
    let total: f64 =
        subs.iter().map(|s| s.right - s.left).sum::<f64>() + ORG_GAP * (regs.len() - 1) as f64;
    let mut cursor = cx - total / 2.0;
    for sub in subs {
        let shift = cursor - sub.left;
        let base = out.slots.len();
        let _ = base;
        for sl in sub.slots {
            out.slots.push(OrgSlot {
                node: sl.node,
                cx: sl.cx + shift,
                level: sl.level + child_level,
                parent: if sl.parent.is_none() { Some(idx) } else { sl.parent },
                asst: sl.asst,
            });
        }
        out.left = out.left.min(cursor);
        out.right = out.right.max(cursor + (sub.right - sub.left));
        out.levels = out.levels.max(sub.levels + child_level);
        cursor += (sub.right - sub.left) + ORG_GAP;
    }
}

fn paint_org_seg(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    thick: i32,
    color: [u8; 3],
) {
    let t = thick.max(1);
    let (ax, ay, bx, by) = (
        x0.round() as i32,
        y0.round() as i32,
        x1.round() as i32,
        y1.round() as i32,
    );
    let (l, r) = (ax.min(bx) - t / 2, ax.max(bx) + (t - t / 2));
    let (tp, bt) = (ay.min(by) - t / 2, ay.max(by) + (t - t / 2));
    for y in tp..bt.max(tp + 1) {
        for x in l..r.max(l + 1) {
            if x >= 0 && y >= 0 && (x as u32) < width && (y as u32) < height {
                let i = (y as usize * width as usize + x as usize) * 3;
                rgb[i] = color[0];
                rgb[i + 1] = color[1];
                rgb[i + 2] = color[2];
            }
        }
    }
}

/// 无缓存 orgChart1：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_org_chart_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("orgchart1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let roots: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
        .map(|(i, _)| i)
        .collect();
    if roots.len() != 1 {
        return false;
    }
    let mut lay = OrgLayout {
        slots: Vec::new(),
        left: f64::INFINITY,
        right: f64::NEG_INFINITY,
        levels: 0,
    };
    org_place(&nodes, roots[0], 0.0, 0, None, 0, &mut lay);
    if lay.slots.len() != nodes.len() || lay.levels == 0 {
        return false;
    }
    let unit_w = lay.right - lay.left;
    let unit_h = lay.levels as f64 * 0.5 + (lay.levels - 1) as f64 * ORG_GAP;
    if unit_w <= 0.0 || unit_h <= 0.0 {
        return false;
    }
    let scale = (f64::from(w) / unit_w).min(f64::from(h) / unit_h);
    let nw = scale;
    let nh = scale * 0.5;
    let gap = scale * ORG_GAP;
    let ox = f64::from(x) + (f64::from(w) - unit_w * scale) / 2.0 - lay.left * scale;
    let oy = f64::from(y) + (f64::from(h) - unit_h * scale) / 2.0;
    let rect_of = |sl: &OrgSlot| -> (f64, f64, f64, f64) {
        let cx = ox + sl.cx * scale;
        let top = oy + sl.level as f64 * (nh + gap);
        (cx - nw / 2.0, top, nw, nh)
    };
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let line = dml_shade(fill, 0.6);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = dpi.pt_to_px_font(1.5).round() as i32;
    // 连接线先画，节点盖在上面。
    for (pi, p) in lay.slots.iter().enumerate() {
        let kids: Vec<&OrgSlot> = lay
            .slots
            .iter()
            .filter(|s| s.parent == Some(p.node))
            .collect();
        if kids.is_empty() {
            continue;
        }
        let (px, py, pw, ph) = rect_of(p);
        let pcx = px + pw / 2.0;
        let pbot = py + ph;
        let _ = pi;
        let regs: Vec<&&OrgSlot> = kids.iter().filter(|s| !s.asst).collect();
        let mut stem_end = pbot;
        for a in kids.iter().filter(|s| s.asst) {
            let (ax, ay, aw, ah) = rect_of(a);
            let acy = ay + ah / 2.0;
            paint_org_seg(rgb, width, height, pcx, pbot, pcx, acy, thick, line);
            paint_org_seg(rgb, width, height, ax + aw, acy, pcx, acy, thick, line);
            stem_end = acy;
        }
        if !regs.is_empty() {
            let child_top = regs
                .iter()
                .map(|s| rect_of(s).1)
                .fold(f64::INFINITY, f64::min);
            let bar_y = (stem_end + child_top) / 2.0;
            paint_org_seg(rgb, width, height, pcx, pbot, pcx, bar_y, thick, line);
            let centers: Vec<f64> = regs.iter().map(|s| {
                let (rx, _, rw, _) = rect_of(s);
                rx + rw / 2.0
            }).collect();
            let lo = centers.iter().cloned().fold(pcx, f64::min);
            let hi = centers.iter().cloned().fold(pcx, f64::max);
            if hi - lo > 0.5 {
                paint_org_seg(rgb, width, height, lo, bar_y, hi, bar_y, thick, line);
            }
            for (s, ccx) in regs.iter().zip(centers) {
                let ctop = rect_of(s).1;
                paint_org_seg(rgb, width, height, ccx, bar_y, ccx, ctop, thick, line);
            }
        }
    }
    let label = label_contrast_color_alpha(fill, 255);
    for sl in &lay.slots {
        let (bx, by, bw, bh) = rect_of(sl);
        let (bx, by, bw, bh) = (
            bx.round() as i32,
            by.round() as i32,
            bw.round() as i32,
            bh.round() as i32,
        );
        let text = nodes[sl.node].text.as_str();
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, white, thick, false, true, "",
            &fonts, None,
        );
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(
            text,
            dpi,
            &fonts,
            bw,
            bh,
            label,
            layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.3),
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            bw,
            bh,
            text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}


// ---- 无绘图缓存的层次结构（hierarchy6 水平层次结构、hierarchy1 层次结构）----
// 两种布局都按子树宽度自下而上排：父节点位于其下级子树合并宽度的中线上，相邻子树之间留同级间距。
// hierarchy6：节点 h = 0.66667 w，同级间距 0.3 节点宽，层间距 0.4 节点高；每一层后面有一条
// 通栏底纹（高 1.2 节点高，节点在底纹内上下居中）；有两个以上顶层节点时节点区从宽度 30% 起到 98%，
// 否则占满宽度。底纹为 accent1 的 40% 淡色，节点 accent1 填充、lt1 描边。
// hierarchy1：节点由后面的 accent1 圆角卡片与前面偏移的浅色圆角卡片叠成，复合框 h = 0.667 w，
// 同级间距 0.1 复合框宽，层间距 0.25 复合框高；后卡片 0.9 复合框宽、高为其宽的 0.635，位于左上，
// 前卡片同尺寸，右移 0.1、下移 0.095 复合框宽，前卡片为 lt1 90% 不透明度叠在后卡片上。

#[derive(Clone, Copy, PartialEq)]
enum HierKind {
    Banded,
    Stacked,
}

struct HierSlot {
    node: usize,
    cx: f64,
    level: usize,
    parent: Option<usize>,
}

struct HierTree {
    slots: Vec<HierSlot>,
    left: f64,
    right: f64,
    levels: usize,
}

fn hier_children(nodes: &[SmartArtNode], id: &str) -> Vec<usize> {
    nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref() == Some(id))
        .map(|(i, _)| i)
        .collect()
}

fn hier_place(
    nodes: &[SmartArtNode],
    idx: usize,
    level: usize,
    parent: Option<usize>,
    gap: f64,
    depth: usize,
    out: &mut HierTree,
) {
    if depth > 32 {
        return;
    }
    out.levels = out.levels.max(level + 1);
    let kids = hier_children(nodes, &nodes[idx].model_id);
    let slot_at = out.slots.len();
    out.slots.push(HierSlot {
        node: idx,
        cx: 0.0,
        level,
        parent,
    });
    if kids.is_empty() {
        out.slots[slot_at].cx = 0.5;
        out.left = out.left.min(0.0);
        out.right = out.right.max(1.0);
        return;
    }
    let mut spans = Vec::new();
    let mut cursor = 0.0;
    for (j, &k) in kids.iter().enumerate() {
        let before = out.slots.len();
        let mut sub = HierTree {
            slots: Vec::new(),
            left: f64::INFINITY,
            right: f64::NEG_INFINITY,
            levels: 0,
        };
        hier_place(nodes, k, level + 1, Some(idx), gap, depth + 1, &mut sub);
        let _ = before;
        if j > 0 {
            cursor += gap;
        }
        let shift = cursor - sub.left;
        for sl in sub.slots {
            out.slots.push(HierSlot {
                node: sl.node,
                cx: sl.cx + shift,
                level: sl.level,
                parent: sl.parent,
            });
        }
        out.levels = out.levels.max(sub.levels);
        spans.push((cursor, cursor + (sub.right - sub.left)));
        cursor += sub.right - sub.left;
    }
    let lo = spans.first().map(|s| s.0).unwrap_or(0.0);
    let hi = spans.last().map(|s| s.1).unwrap_or(1.0);
    let first_cx = out
        .slots
        .iter()
        .find(|s| s.node == kids[0])
        .map(|s| s.cx)
        .unwrap_or(0.5);
    let last_cx = out
        .slots
        .iter()
        .find(|s| s.node == kids[kids.len() - 1])
        .map(|s| s.cx)
        .unwrap_or(0.5);
    let cx = (first_cx + last_cx) / 2.0;
    out.slots[slot_at].cx = cx;
    out.left = lo.min(cx - 0.5);
    out.right = hi.max(cx + 0.5);
}

/// 无缓存 hierarchy6 / hierarchy1：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_hierarchy_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    let kind_name = crate::smartart::layout_tail(&uid).to_ascii_lowercase();
    let kind = match kind_name.as_str()
    {
        "hierarchy6" => HierKind::Banded,
        "hierarchy1" => HierKind::Stacked,
        _ => return false,
    };
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    // 文档节点下可能还有不在显示树里的空节点；只把有文字或有下级的顶层节点当作根。
    let has_kids = |i: usize| nodes.iter().any(|n| n.parent.as_deref() == Some(nodes[i].model_id.as_str()));
    let mut roots: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
        .map(|(i, _)| i)
        .collect();
    if roots.len() > 1 {
        roots.retain(|&i| !nodes[i].text.trim().is_empty() || has_kids(i));
    }
    if roots.len() != 1 {
        return false;
    }
    let (aspect, sib_gap, level_gap) = match kind {
        HierKind::Banded => (2.0 / 3.0, 0.3, 0.4 * 2.0 / 3.0),
        HierKind::Stacked => (0.667, 0.1, 0.25 * 0.667),
    };
    let mut tree = HierTree {
        slots: Vec::new(),
        left: f64::INFINITY,
        right: f64::NEG_INFINITY,
        levels: 0,
    };
    hier_place(&nodes, roots[0], 0, None, sib_gap, 0, &mut tree);
    let mut in_tree = vec![false; nodes.len()];
    for sl in &tree.slots {
        in_tree[sl.node] = true;
    }
    let outside_ok = nodes
        .iter()
        .enumerate()
        .all(|(i, n)| in_tree[i] || (n.text.trim().is_empty() && !has_kids(i)));
    if !outside_ok || tree.levels == 0 {
        return false;
    }
    let unit_w = tree.right - tree.left;
    let levels = tree.levels as f64;
    let band = kind == HierKind::Banded;
    let unit_h = if band {
        levels * 1.2 * aspect + (levels - 1.0) * 0.2 * aspect
    } else {
        levels * aspect + (levels - 1.0) * level_gap
    };
    if unit_w <= 0.0 || unit_h <= 0.0 {
        return false;
    }
    // 布局：顶层节点数 >= 2 时 hierFlow 左右边距取宽度的 0.3 / 0.98，否则占满。
    let top_n = hier_children(&nodes, &nodes[roots[0]].model_id).len();
    let (fx0, fx1) = if band && top_n >= 2 {
        (0.30, 0.98)
    } else {
        (0.0, 1.0)
    };
    let area_w = f64::from(w) * (fx1 - fx0);
    let scale = (area_w / unit_w).min(f64::from(h) / unit_h);
    let nw = scale;
    let nh = scale * aspect;
    let ox = f64::from(x) + f64::from(w) * fx0 + (area_w - unit_w * scale) / 2.0 - tree.left * scale;
    let oy = f64::from(y) + (f64::from(h) - unit_h * scale) / 2.0;
    let row_pitch = if band {
        nh * 1.4
    } else {
        nh + scale * level_gap
    };
    let row_top = |level: usize| -> f64 {
        let base = oy + level as f64 * row_pitch;
        if band {
            base + nh * 0.1
        } else {
            base
        }
    };
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let line = dml_shade(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    if band {
        let band_fill = dml_tint(fill, 0.4);
        for lv in 0..tree.levels {
            let by = oy + lv as f64 * row_pitch;
            paint_smartart_node_ex(
                rgb,
                width,
                height,
                dpi,
                x,
                by.round() as i32,
                w,
                (nh * 1.2).round() as i32,
                band_fill,
                255,
                band_fill,
                0,
                false,
                false,
                "",
                &fonts,
                None,
            );
        }
    }
    let rect_of = |sl: &HierSlot| -> (f64, f64, f64, f64) {
        (ox + sl.cx * scale - nw / 2.0, row_top(sl.level), nw, nh)
    };
    // 连接线：父节点底部中心向下，横线位于层间正中，再向下接到各下级顶部中心。
    for p in &tree.slots {
        let kids: Vec<&HierSlot> = tree.slots.iter().filter(|s| s.parent == Some(p.node)).collect();
        if kids.is_empty() {
            continue;
        }
        let (px, py, pw, ph) = rect_of(p);
        let (pcx, pbot) = if band {
            (px + pw / 2.0, py + ph)
        } else {
            // 叠放卡片以前面浅色卡片的中心和底边为准。
            (px + nw * 0.1 + nw * 0.45, py + nh * 0.095 / 0.667 + nh * 0.9 * 0.635 / 0.667)
        };
        let child_top = kids
            .iter()
            .map(|s| rect_of(s).1)
            .fold(f64::INFINITY, f64::min);
        let bar_y = (pbot + child_top) / 2.0;
        paint_org_seg(rgb, width, height, pcx, pbot, pcx, bar_y, thick, line);
        let centers: Vec<f64> = kids
            .iter()
            .map(|s| {
                let (rx, _, rw, _) = rect_of(s);
                if band {
                    rx + rw / 2.0
                } else {
                    rx + nw * 0.1 + nw * 0.45
                }
            })
            .collect();
        let lo = centers.iter().cloned().fold(pcx, f64::min);
        let hi = centers.iter().cloned().fold(pcx, f64::max);
        if hi - lo > 0.5 {
            paint_org_seg(rgb, width, height, lo, bar_y, hi, bar_y, thick, line);
        }
        for (s, ccx) in kids.iter().zip(centers) {
            let ctop = rect_of(s).1;
            paint_org_seg(rgb, width, height, ccx, bar_y, ccx, ctop, thick, line);
        }
    }
    let marg = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.3);
    for sl in &tree.slots {
        let (bx, by, bw, bh) = rect_of(sl);
        let text = nodes[sl.node].text.as_str();
        if band {
            let (bx, by, bw, bh) = (
                bx.round() as i32,
                by.round() as i32,
                bw.round() as i32,
                bh.round() as i32,
            );
            paint_smartart_node_ex(
                rgb, width, height, dpi, bx, by, bw, bh, fill, 255, white, thick, false, false, "",
                &fonts, None,
            );
            if text.is_empty() {
                continue;
            }
            let label = label_contrast_color_alpha(fill, 255);
            let pt = linear_process_font_pt(text, dpi, &fonts, bw, bh, label, marg);
            paint_smartart_label(
                rgb, width, height, dpi, bx, by, bw, bh, text, &fonts, label, "ctr", "ctr", None,
                true, Some([0, 0, 0, 0]), Some(pt),
            );
        } else {
            let cw = bw * 0.9;
            let ch = cw * 0.635;
            let back = (
                bx.round() as i32,
                by.round() as i32,
                cw.round() as i32,
                ch.round() as i32,
            );
            let front = (
                (bx + bw * 0.1).round() as i32,
                (by + bw * 0.095).round() as i32,
                cw.round() as i32,
                ch.round() as i32,
            );
            paint_smartart_node_ex(
                rgb, width, height, dpi, back.0, back.1, back.2, back.3, fill, 255, white, thick,
                false, false, "", &fonts, None,
            );
            let light = [
                ((f64::from(white[0]) * 0.9) + f64::from(fill[0]) * 0.1).round() as u8,
                ((f64::from(white[1]) * 0.9) + f64::from(fill[1]) * 0.1).round() as u8,
                ((f64::from(white[2]) * 0.9) + f64::from(fill[2]) * 0.1).round() as u8,
            ];
            paint_smartart_node_ex(
                rgb, width, height, dpi, front.0, front.1, front.2, front.3, light, 255, fill,
                thick, false, false, "", &fonts, None,
            );
            if text.is_empty() {
                continue;
            }
            let label = [0, 0, 0];
            let pt = linear_process_font_pt(text, dpi, &fonts, front.2, front.3, label, marg);
            paint_smartart_label(
                rgb, width, height, dpi, front.0, front.1, front.2, front.3, text, &fonts, label,
                "ctr", "ctr", None, true, Some([0, 0, 0, 0]), Some(pt),
            );
        }
    }
    true
}


// ---- 无绘图缓存的基本列表（default）----
// 蛇形按行从左到右排。列数取节点数的平方根向上取整。节点高 = 0.6×节点宽，间距 = 0.1×节点宽。
// 末行不足一列时居中。节点是矩形，accent1 填充，lt1 描边。有子节点时，子文字以项目符号写在父文字下面。

/// 顶层节点的可见文字：父文字在上，子文字各占一行并带项目符号。
fn smartart_default_label(root: &Element, nodes: &[SmartArtNode], top: usize) -> String {
    let mut lines = Vec::new();
    let parent = nodes[top].text.trim();
    if !parent.is_empty() {
        lines.push(parent.to_string());
    }
    for kid in smartart_children_ordered(root, nodes, Some(nodes[top].model_id.as_str())) {
        let text = nodes[kid].text.trim();
        if !text.is_empty() {
            lines.push(format!("\u{2022} {text}"));
        }
    }
    lines.join("\n")
}

/// 无缓存 default：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_default_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "default") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len();
    let cols = ((n as f64).sqrt().ceil() as usize).max(1);
    let rows = n.div_ceil(cols);
    let fw = f64::from(w);
    let fh = f64::from(h);
    let width_factor = cols as f64 + 0.1 * (cols as f64 - 1.0).max(0.0);
    let height_factor = 0.6 * rows as f64 + 0.1 * (rows as f64 - 1.0).max(0.0);
    let mut node_w = (fw / width_factor).min(fh / height_factor);
    if !node_w.is_finite() || node_w <= 0.0 {
        node_w = 12.0;
    }
    let node_h = node_w * 0.6;
    let gap = node_w * 0.1;
    let total_h = rows as f64 * node_h + (rows as f64 - 1.0).max(0.0) * gap;
    let oy = f64::from(y) + (fh - total_h) * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(2.0).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    for (i, &ti) in tops.iter().enumerate() {
        let r = i / cols;
        let c = i % cols;
        let row_count = if r + 1 == rows { n - r * cols } else { cols };
        let row_w = row_count as f64 * node_w + (row_count as f64 - 1.0).max(0.0) * gap;
        let ox = f64::from(x) + (fw - row_w) * 0.5;
        let bx = (ox + c as f64 * (node_w + gap)).round() as i32;
        let by = (oy + r as f64 * (node_h + gap)).round() as i32;
        let bw = node_w.round() as i32;
        let bh = node_h.round() as i32;
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, white, thick, false, true, "",
            &fonts, None,
        );
        let text = smartart_default_label(&doc.root, &nodes, ti);
        if text.is_empty() {
            continue;
        }
        let font_pt = linear_process_font_pt(&text, dpi, &fonts, bw, bh, label, 0.3);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, &text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(font_pt),
        );
    }
    true
}

// ---- 无绘图缓存的基本块列表（list1）----
// 布局约束：parentText 宽 = 0.7×可用宽，左边距 = 0.05×可用宽；节点高 = 0.82×字号，
// 块间距 = 0.15×字号。每个条目下方有 childText 线框（高 0.7 字号，负间距 -0.41 字号叠在横条下部，
// accent1 描边），子节点文字写在线框内横条右侧。整体按高度铺满。节点为圆角矩形，accent1 填充。

/// 无缓存 list1：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("list1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    // 只排顶层条目；其子节点的文字落在条目下方的线框里。
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let tops: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
        .map(|(i, _)| i)
        .collect();
    if tops.is_empty() {
        return false;
    }
    let n = tops.len() as f64;
    // 每条占 1.11 字号：横条高 0.82 字号，线框高 0.7 字号，负间距 -0.41 字号使线框上移叠在横条下部；
    // 相邻两条之间 spaceBetweenRectangles = 0.15 字号。整体等比放大或缩小以铺满对象高度，宽度方向
    // 横条宽 0.7 对象宽、左边距 0.05 对象宽，线框占满对象宽。
    let unit_total = n * 1.11 + (n - 1.0).max(0.0) * 0.15;
    let unit = f64::from(h) / unit_total;
    let pt = unit * 72.0 / dpi.pt_to_px_font(72.0);
    let nh = unit * 0.82;
    let bw = f64::from(w) * 0.7;
    let ox = f64::from(x) + f64::from(w) * 0.05;
    let oy = f64::from(y);
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.0).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let child_label = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    // 下一条横条顶 = 本条线框底 + 0.15 字号 = 本条横条顶 + 1.26 字号。
    let pitch = unit * 1.26;
    // 线框先画，横条盖在上面。
    for (i, &ti) in tops.iter().enumerate() {
        let by = oy + i as f64 * pitch;
        let fy = by + unit * 0.41;
        let fh = unit * 0.7;
        stroke_smartart_round(
            rgb,
            width,
            height,
            x,
            fy.round() as i32,
            w,
            fh.round() as i32,
            0,
            thick,
            fill,
        );
        let kids: Vec<&SmartArtNode> = nodes
            .iter()
            .filter(|c| c.parent.as_deref() == Some(nodes[ti].model_id.as_str()))
            .collect();
        let lines: Vec<&str> = kids
            .iter()
            .map(|c| c.text.as_str())
            .filter(|s| !s.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        // 子文字区从横条右边开始，到线框右边；左边距 0.22×子文字区宽。
        let tx0 = ox + bw;
        let tw = (f64::from(x + w) - tx0).max(1.0);
        let text = lines.join("\n");
        let inset = (tw * 0.22).round() as i32;
        let cpt = pt * 0.7;
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            tx0.round() as i32,
            fy.round() as i32,
            tw.round() as i32,
            fh.round() as i32,
            &text,
            &fonts,
            child_label,
            "ctr",
            "l",
            None,
            true,
            Some([inset, 0, 0, 0]),
            Some(cpt),
        );
    }
    for (i, &ti) in tops.iter().enumerate() {
        let node = &nodes[ti];
        let bx = ox.round() as i32;
        let by = (oy + i as f64 * pitch).round() as i32;
        let bw_i = bw.round() as i32;
        let bh_i = nh.round() as i32;
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw_i, bh_i, fill, 255, white, thick, false, false, "",
            &fonts, None,
        );
        if node.text.is_empty() {
            continue;
        }
        // 布局 parentText 左右边距 = 0.075×节点宽。
        let side = (bw * 0.075).round() as i32;
        // 变体测量：条数 2/3/4/6、长文字、不同框尺寸下，字号约为横条高度（磅）的 0.44 倍，
        // 并受布局给定的 65pt 上限约束；文字放不进横条时再缩小。
        let bar_pt = nh / dpi.pt_to_px_font(1.0);
        let font_pt = linear_process_font_pt(&node.text, dpi, &fonts, bw_i, bh_i, label, 0.0)
            .min(pt)
            .min(bar_pt * 0.44);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw_i, bh_i, &node.text, &fonts, label, "ctr", "l",
            None, true, Some([side, 0, side, 0]), Some(font_pt),
        );
    }
    true
}

// ---- 无绘图缓存的基本循环（cycle5）----
// 布局约束：节点 h = 0.65 w，同级间距 sibSp = 0.15×节点宽；cycle 算法绕圆心均分，
// 第一节点在顶部。节点为圆角矩形；节点间曲线箭头，颜色取 accent1 淡色。

/// cycle5 的同级过渡：connRout=curve 的细弧线箭头，沿节点中心所在圆，颜色 accent1 tint 60%，
/// 两端各留 0.2×连接距离的空隙，末端小箭头。
#[allow(clippy::too_many_arguments)]
fn paint_cycle5_thin_arrows(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    boxes: &[(i32, i32, i32, i32)],
    cx: f64,
    cy: f64,
    radius: f64,
    color: [u8; 3],
    thick: i32,
) {
    let n = boxes.len();
    if n < 2 || radius <= 1.0 {
        return;
    }
    let half = (thick / 2).max(0);
    let inside_node = |px: f64, py: f64| -> bool {
        boxes.iter().any(|&(bx, by, bw, bh)| {
            px >= f64::from(bx) - 1.0
                && px <= f64::from(bx + bw) + 1.0
                && py >= f64::from(by) - 1.0
                && py <= f64::from(by + bh) + 1.0
        })
    };
    let put = |rgb: &mut [u8], px: f64, py: f64| {
        let x0 = px.round() as i32 - half;
        let y0 = py.round() as i32 - half;
        for yy in y0..=y0 + 2 * half {
            for xx in x0..=x0 + 2 * half {
                if xx >= 0 && yy >= 0 && (xx as u32) < width && (yy as u32) < height {
                    let i = (yy as usize * width as usize + xx as usize) * 3;
                    rgb[i] = color[0];
                    rgb[i + 1] = color[1];
                    rgb[i + 2] = color[2];
                }
            }
        }
    };
    let span = std::f64::consts::TAU / n as f64;
    for i in 0..n {
        let (x0, y0, w0, h0) = boxes[i];
        let a0 = (f64::from(y0) + f64::from(h0) * 0.5 - cy)
            .atan2(f64::from(x0) + f64::from(w0) * 0.5 - cx);
        let a1 = a0 + span;
        // 沿弧采样，去掉落在节点框内的部分，再在两端各留 0.2×空隙。
        let steps = ((span * radius).ceil() as i32).clamp(8, 720);
        let mut vis: Vec<f64> = Vec::new();
        for s in 0..=steps {
            let a = a0 + span * f64::from(s) / f64::from(steps);
            if !inside_node(cx + radius * a.cos(), cy + radius * a.sin()) {
                vis.push(a);
            }
        }
        if vis.len() < 3 {
            continue;
        }
        let lo = vis[0];
        let hi = *vis.last().unwrap_or(&lo);
        let pad = (hi - lo) * 0.2;
        let start = lo + pad;
        let end = hi - pad;
        if end <= start {
            continue;
        }
        let _ = a1;
        let arc_steps = (((end - start) * radius).ceil() as i32).clamp(2, 720);
        for s in 0..=arc_steps {
            let a = start + (end - start) * f64::from(s) / f64::from(arc_steps);
            put(rgb, cx + radius * a.cos(), cy + radius * a.sin());
        }
        let tip = (cx + radius * end.cos(), cy + radius * end.sin());
        let tang = (-end.sin(), end.cos());
        let norm = (end.cos(), end.sin());
        let hl = (f64::from(boxes[i].2) * 0.08).clamp(5.0, 14.0);
        let hw = hl * 0.5;
        let base = (tip.0 - tang.0 * hl, tip.1 - tang.1 * hl);
        let tri = [
            tip,
            (base.0 + norm.0 * hw, base.1 + norm.1 * hw),
            (base.0 - norm.0 * hw, base.1 - norm.1 * hw),
        ];
        fill_poly(rgb, width, height, &tri, color);
    }
}


/// cycle5：求半径 / 节点宽，使节点中心所在圆落在节点框内的弧长约占一半。
fn cycle5_radius_ratio(n: usize) -> f64 {
    if n < 2 {
        return 1.0;
    }
    let span = std::f64::consts::TAU / n as f64;
    let inside_fraction = |r: f64| -> f64 {
        let steps = 1440usize;
        let mut inside = 0usize;
        for s in 0..steps {
            let a = std::f64::consts::TAU * s as f64 / steps as f64;
            let px = r * a.cos();
            let py = r * a.sin();
            let mut hit = false;
            for k in 0..n {
                let ang = -std::f64::consts::FRAC_PI_2 + span * k as f64;
                let dx = (px - r * ang.cos()).abs();
                let dy = (py - r * ang.sin()).abs();
                if dx <= 0.5 && dy <= 0.325 {
                    hit = true;
                    break;
                }
            }
            if hit {
                inside += 1;
            }
        }
        inside as f64 / steps as f64
    };
    let mut lo = 0.2_f64;
    let mut hi = 8.0_f64;
    for _ in 0..48 {
        let mid = (lo + hi) * 0.5;
        if inside_fraction(mid) > 0.5 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

// ---- 无绘图缓存的垂直箭头列表（vList6）----
// 纵向排列各行。每行左侧是父节点圆角矩形，宽 0.4×对象宽；右侧是右箭头，宽 0.6×对象宽，高度与父节点相同。
// 行间距为行高的 0.1 倍。父节点填 accent1，箭头用 accent1 淡色。子文字带项目符号。

#[allow(clippy::too_many_arguments)]
fn paint_vlist6_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "vList6") { return false; }
    let Ok(bytes) = pkg.get(data_part) else { return false; };
    let Ok(doc) = crate::xml::parse(bytes) else { return false; };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 { return false; }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() { return false; }
    let n = tops.len() as f64;
    let fw = f64::from(w);
    let fh = f64::from(h);
    let row_h = fh / (n + 0.1 * (n - 1.0).max(0.0));
    let gap = 0.1 * row_h;
    let parent_w = 0.4 * fw;
    let child_w = 0.6 * fw;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let arrow_fill = smartart_style_label_fill(pkg, host_part, layout_rid, "bgAccFollowNode1", dml_tint(fill, 0.4));
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let title_label = label_contrast_color_alpha(fill, 255);
    let ox = f64::from(x);
    let oy = f64::from(y);
    let bullet = "\u{2022} ";
    for (i, &ti) in tops.iter().enumerate() {
        let ry = oy + i as f64 * (row_h + gap);
        let (px, py, pw, ph) = (ox.round() as i32, ry.round() as i32, parent_w.round() as i32, row_h.round() as i32);
        let (ax0, ay0, aw, ah) = ((ox + parent_w).round() as i32, ry.round() as i32, child_w.round() as i32, row_h.round() as i32);
        // 布局箭头 adj1 = 0.75：箭杆高 = 0.75 倍箭头高；箭头 adj2 默认 0.5，头部长度 = 0.5 倍短边。
        let awf = f64::from(aw);
        let ahf = f64::from(ah);
        let shaft_half = ahf * 0.75 / 2.0;
        let head = (awf.min(ahf) * 0.5).min(awf);
        let acy = f64::from(ay0) + ahf / 2.0;
        let hx = f64::from(ax0) + awf - head;
        let pts = vec![
            (f64::from(ax0), acy - shaft_half),
            (hx, acy - shaft_half),
            (hx, f64::from(ay0)),
            (f64::from(ax0) + awf, acy),
            (hx, f64::from(ay0) + ahf),
            (hx, acy + shaft_half),
            (f64::from(ax0), acy + shaft_half),
        ];
        fill_poly(rgb, width, height, &pts, arrow_fill);
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[ti].model_id.as_str()));
        let mut lines: Vec<String> = Vec::new();
        for &c in &kids {
            let t = nodes[c].text.trim();
            if !t.is_empty() {
                lines.push(format!("\u{2063}285750,-285750\u{2063}{}{}", bullet, t));
            }
        }
        if !lines.is_empty() {
            let text = lines.join("\n");
            // 子文字框 = 箭杆矩形：高 0.75 倍箭头高并垂直居中，宽 = 箭头宽 − 头部长度。
            let tbx = ax0;
            let tbh = (ahf * 0.75).round() as i32;
            let tby = (f64::from(ay0) + (ahf - ahf * 0.75) / 2.0).round() as i32;
            let tbw = ((awf - head).round() as i32).max(1);
            let pt = linear_process_font_pt(&text, dpi, &fonts, tbw, tbh, dark, 0.05);
            let pad = (dpi.pt_to_px_font(pt) * 0.05).round() as i32;
            paint_smartart_label(
                rgb, width, height, dpi, tbx, tby, tbw, tbh, &text, &fonts, dark, "t", "l", None, true,
                Some([pad, pad, pad, pad]), Some(pt),
            );
        }
        paint_smartart_node_ex(rgb, width, height, dpi, px, py, pw, ph, fill, 255, fill, 0, false, false, "", &fonts, Some(8_000));
        let text = nodes[ti].text.trim();
        if !text.is_empty() {
            let pt = linear_process_font_pt(text, dpi, &fonts, pw, ph, title_label, 0.15);
            paint_smartart_label(
                rgb, width, height, dpi, px, py, pw, ph, text, &fonts, title_label, "ctr", "ctr",
                None, true, Some([0, 0, 0, 0]), Some(pt),
            );
        }
    }
    true
}


// ---- 无绘图缓存的 V 形列表（lProcess3）----
// 每个顶层节点是一行：左侧父节点 V 形，右侧依次排子节点 V 形；子节点之间的 sibTrans 宽 = -0.14 子宽，
// 父子之间的 parTrans 宽 = -0.13 父宽，所以相邻 V 形前后重叠，缺口与箭头之间留出白缝。
// 父 V 形 h = 0.4 w；子 V 形 w = 0.83 父宽，h = 0.4 子宽，并在行内垂直居中；行间距 = 0.14 父高。
// 行宽按子节点最多的一行计算，各行左对齐；整体放不进对象框时等比缩小并居中。
// 父 V 形填 node1（accent1），子 V 形填 alignAccFollowNode1（accent1 淡色）。

fn chevron_row_units(k: usize) -> f64 {
    let mut u = 1.0;
    if k > 0 {
        u += -0.13 + k as f64 * 0.83;
        u -= (k - 1) as f64 * 0.14 * 0.83;
    }
    u
}

fn chevron_poly(bx: f64, by: f64, bw: f64, bh: f64) -> Vec<(f64, f64)> {
    let tip = 0.5 * bw.min(bh);
    vec![
        (bx, by),
        (bx + bw - tip, by),
        (bx + bw, by + bh * 0.5),
        (bx + bw - tip, by + bh),
        (bx, by + bh),
        (bx + tip, by + bh * 0.5),
    ]
}

#[allow(clippy::too_many_arguments)]
fn paint_chevron_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "lProcess3") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let rows: Vec<Vec<usize>> = tops
        .iter()
        .map(|&t| smartart_children_ordered(&doc.root, &nodes, Some(nodes[t].model_id.as_str())))
        .collect();
    let kmax = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let nr = tops.len() as f64;
    let fw = f64::from(w);
    let fh = f64::from(h);
    let units_w = chevron_row_units(kmax);
    let units_h = 0.4 * (nr + 0.14 * (nr - 1.0));
    let big = (fw / units_w).min(fh / units_h);
    let bh = 0.4 * big;
    let total_w = big * units_w;
    let total_h = big * units_h;
    let ox = f64::from(x) + (fw - total_w) * 0.5;
    let oy = f64::from(y) + (fh - total_h) * 0.5;
    let cw = 0.83 * big;
    let ch = 0.4 * cw;
    let fill = smartart_style_label_fill(
        pkg, host_part, layout_rid, "node1",
        theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]),
    );
    let child_fill = smartart_style_label_fill(
        pkg, host_part, layout_rid, "alignAccFollowNode1",
        dml_tint(theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]), 0.4),
    );
    let fonts = minor_fonts(pkg);
    let parent_label = label_contrast_color_alpha(fill, 255);
    let child_label = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let draw_text = |rgb: &mut [u8], text: &str, bx: f64, by: f64, bw: f64, bhh: f64, color: [u8; 3]| {
        if text.trim().is_empty() {
            return;
        }
        let ibw = bw.round() as i32;
        let ibh = bhh.round() as i32;
        let pt = linear_process_font_pt(text, dpi, &fonts, ibw, ibh, color, 0.1);
        paint_smartart_label(
            rgb, width, height, dpi, bx.round() as i32, by.round() as i32, ibw, ibh, text.trim(),
            &fonts, color, "ctr", "ctr", None, true, Some([0, 0, 0, 0]), Some(pt),
        );
    };
    for (i, &ti) in tops.iter().enumerate() {
        let ry = oy + i as f64 * bh * 1.14;
        fill_poly(rgb, width, height, &chevron_poly(ox, ry, big, bh), fill);
        draw_text(rgb, &nodes[ti].text, ox, ry, big, bh, parent_label);
        let cy = ry + (bh - ch) * 0.5;
        for (j, &ci) in rows[i].iter().enumerate() {
            let cx = ox + big * 0.87 + j as f64 * cw * 0.86;
            fill_poly(rgb, width, height, &chevron_poly(cx, cy, cw, ch), child_fill);
            draw_text(rgb, &nodes[ci].text, cx, cy, cw, ch, child_label);
        }
    }
    true
}


// ---- 无绘图缓存的文本卡片（TextCardSideLineNumbered）----
// 顶层节点是卡片，按行排列（snake，从左到右）。卡片数不超过 4 时一行排完；超过 4 时按平衡断点分行。
// 卡片宽：一行 4 张时为对象宽的 0.22，其余为 0.3；卡片之间的间距为卡片宽的 0.076。
// 卡片高为所在行高的 0.61，行内垂直居中。
// 卡片内：左侧竖线宽 0.008 卡片宽、高同卡片，填 dkBgShp（accent1 阴影 80%）；
// 编号框 l=0.07w t=0.02h w=0.93w h=0.3h，左对齐、底端锚定，48pt 加粗；
// 标题框 t=0.34h h=0.22h，左对齐、垂直居中，18pt；正文框 t=0.58h h=0.42h，左对齐、顶端锚定，14pt。
// 卡片高度不够时三档字号按同一比例缩小。

#[allow(clippy::too_many_arguments)]
fn paint_text_card_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "TextCardSideLineNumbered") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len();
    let cols = if n <= 4 { n } else { n.div_ceil(2) };
    let nrows = n.div_ceil(cols);
    let fw = f64::from(w);
    let fh = f64::from(h);
    let wf = if n == 4 { 0.22 } else { 0.3 };
    let mut cw = fw * wf;
    let row_h = fh / nrows as f64;
    let chh = 0.61 * row_h;
    // 多行时卡片高度随行高变小，宽度按同样比例收窄，保持卡片比例。
    if nrows > 1 {
        cw /= nrows as f64;
    }
    let gap = 0.076 * cw;
    let accent = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let line_fill = apply_shade(accent, 80_000);
    let dark = theme_scheme(pkg, "tx1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let scale = (chh / (0.61 * fh)).min(1.0);
    let num_pt = 48.0 * scale;
    let title_pt = 18.0 * scale;
    let body_pt = 14.0 * scale;
    for (i, &ti) in tops.iter().enumerate() {
        let r = i / cols;
        let c = i % cols;
        let in_row = (n - r * cols).min(cols) as f64;
        let row_w = in_row * cw + (in_row - 1.0) * gap;
        let cx = f64::from(x) + (fw - row_w) * 0.5 + c as f64 * (cw + gap);
        let cy = f64::from(y) + r as f64 * row_h + (row_h - chh) * 0.5;
        let lw = (0.008 * cw).ceil().max(1.0) as i32;
        fill_round(
            rgb, width, height, cx.round() as i32, cy.round() as i32, lw, chh.round() as i32, 0,
            RgbaFill { color: line_fill, alpha: 255, on: true }, None,
        );
        let tx = cx + 0.07 * cw;
        let tw = 0.93 * cw;
        let num = format!("\u{2062}{}", i + 1);
        paint_smartart_label(
            rgb, width, height, dpi, tx.round() as i32, (cy + 0.02 * chh).round() as i32,
            tw.round() as i32, (0.3 * chh).round() as i32, &num, &fonts, dark, "b", "l", None, true,
            Some([0, 0, 0, 0]), Some(num_pt),
        );
        let title = nodes[ti].text.trim();
        if !title.is_empty() {
            paint_smartart_label(
                rgb, width, height, dpi, tx.round() as i32, (cy + 0.34 * chh).round() as i32,
                tw.round() as i32, (0.22 * chh).round() as i32, title, &fonts, dark, "ctr", "l", None,
                true, Some([0, 0, 0, 0]), Some(title_pt),
            );
        }
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[ti].model_id.as_str()));
        let body: Vec<String> = kids
            .iter()
            .map(|&k| nodes[k].text.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !body.is_empty() {
            let text = body.join("\n");
            paint_smartart_label(
                rgb, width, height, dpi, tx.round() as i32, (cy + 0.58 * chh).round() as i32,
                tw.round() as i32, (0.42 * chh).round() as i32, &text, &fonts, dark, "t", "l", None,
                true, Some([0, 0, 0, 0]), Some(body_pt),
            );
        }
    }
    true
}


// ---- 无绘图缓存的目标图列表（target3）----
// 左侧是一组同心的左半圆（pie，角度 90° 到 270°），右侧是从圆心竖线到对象右边缘的矩形列表。
// 外圆直径 = min(0.6 对象宽, 对象高)，左对齐，垂直居中。
// 第 k 个半圆（k 从 1 起）直径 = 外圆直径 × (n − k + 1) / n，圆心横坐标 = 外圆圆心；
// 底边 = 外圆底边 − (k − 1) × 0.05 外圆直径，即相邻半圆底边之间留 0.05 外圆直径的间隔。
// 第 k 行矩形：左边 = 外圆圆心，右边 = 对象右边，底边 = 第 k 个半圆底边，高度 = 第 k 个半圆直径；
// 行内文字区从本行矩形顶边到下一行矩形顶边。有子节点时父文字占左半、子文字（项目符号）占右半；
// 没有子节点时父文字占整行。半圆填 node1（accent1），内侧半圆描 lt1；矩形填 lt1、描 accent1，文字 dk1。

fn target_half_disc(cx: f64, cy: f64, r: f64) -> Vec<(f64, f64)> {
    let steps = 64;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / steps as f64;
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    pts
}

fn target_stroke_rect(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    color: [u8; 3],
    lw: f64,
) {
    paint_smartart_thick_line(rgb, width, height, x0, y0, x1, y0, lw, color);
    paint_smartart_thick_line(rgb, width, height, x1, y0, x1, y1, lw, color);
    paint_smartart_thick_line(rgb, width, height, x1, y1, x0, y1, lw, color);
    paint_smartart_thick_line(rgb, width, height, x0, y1, x0, y0, lw, color);
}

#[allow(clippy::too_many_arguments)]
fn paint_target_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "target3") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len();
    let fw = f64::from(w);
    let fh = f64::from(h);
    let d = (0.6 * fw).min(fh);
    let left = f64::from(x);
    let top = f64::from(y) + (fh - d) * 0.5;
    let cx = left + d * 0.5;
    let bottom = top + d;
    let right = f64::from(x) + fw;
    let vs = 0.05 * d;
    let accent = smartart_style_label_fill(
        pkg, host_part, layout_rid, "node1",
        theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]),
    );
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let lw = dpi.pt_to_px_font(1.0).max(1.0);
    let mut rects: Vec<(f64, f64)> = Vec::new();
    for k in 1..=n {
        // 垂直偏移 hOff = -(k − 1)/n × 间距；宽度偏移与之相同，直径按同一量缩小。
        let dk = d * (n - k + 1) as f64 / n as f64 - (k - 1) as f64 / n as f64 * vs;
        let bk = bottom - (k - 1) as f64 * vs;
        let cyk = bk - dk * 0.5;
        let pts = target_half_disc(cx, cyk, dk * 0.5);
        fill_poly(rgb, width, height, &pts, accent);
        if k > 1 {
            for seg in pts.windows(2) {
                paint_smartart_thick_line(
                    rgb, width, height, seg[0].0, seg[0].1, seg[1].0, seg[1].1, lw * 1.5, white,
                );
            }
        }
        rects.push((bk - dk, bk));
    }
    for &(rt, rb) in &rects {
        // 矩形先铺 lt1，再描 accent1，避免页底色透出来。
        fill_rect(
            rgb,
            width,
            height,
            cx.round() as i32,
            rt.round() as i32,
            (right - cx).round() as i32,
            (rb - rt).round() as i32,
            white,
        );
        target_stroke_rect(rgb, width, height, cx, rt, right, rb, accent, lw);
    }
    let rect_w = right - cx;
    // 子文字是一级项目符号段：悬挂缩进 marL=285750、indent=-285750，边距为字号的 0.3 倍，
    // 行距 90%，段后 15%。布局给出的起始字号是 secFontSz 65。各子文字框共用一个字号。
    let cw = rect_w * 0.5;
    let mut child_groups: Vec<(String, f64)> = Vec::new();
    for (i, &ti) in tops.iter().enumerate() {
        let rt = rects[i].0;
        let rb = if i + 1 < n { rects[i + 1].0 } else { rects[i].1 };
        let rh = (rb - rt).max(1.0);
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[ti].model_id.as_str()));
        let lines: Vec<String> = kids
            .iter()
            .map(|&c| nodes[c].text.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("\u{2063}285750,-285750\u{2063}\u{2022} {}", s))
            .collect();
        if !lines.is_empty() {
            child_groups.push((lines.join("\n"), rh));
        }
    }
    // 从布局 secFontSz 65 起，任一子框装不下换行后的段落时按 1 磅递减。
    // 适配高度按每行 1.2 倍字号计（绘制时再套 90% 行距），每段再加 15% 段后，并扣掉 0.3 倍字号的边距。
    let mut child_pt = 65.0_f64;
    let hang = emu_f(285_750, dpi);
    loop {
        let mut fits = true;
        for (text, rh) in &child_groups {
            let m = dpi.pt_to_px_font(child_pt) * 0.3;
            let avail = (cw - 2.0 * m - hang).max(1.0);
            let paras = split_smartart_label_paras(text);
            let built = build_smartart_text_lines(&paras, child_pt, dpi, &fonts, dark, "l");
            let fpx = dpi.pt_to_px_font(child_pt);
            let mut total_h = 0.0;
            for line in &built {
                let cnt = smartart_wrapped_count(line, &line.text, avail);
                total_h += cnt as f64 * line_em(line);
                total_h += 0.15 * fpx;
            }
            if total_h > rh - 2.0 * m {
                fits = false;
                break;
            }
        }
        if fits || child_pt <= 5.0 {
            break;
        }
        child_pt -= 1.0;
    }
    for (i, &ti) in tops.iter().enumerate() {
        let rt = rects[i].0;
        let rb = if i + 1 < n { rects[i + 1].0 } else { rects[i].1 };
        let rh = (rb - rt).max(1.0);
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[ti].model_id.as_str()));
        let lines: Vec<String> = kids
            .iter()
            .map(|&c| nodes[c].text.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("\u{2063}285750,-285750\u{2063}\u{2022} {}", s))
            .collect();
        let parent = nodes[ti].text.trim().to_string();
        let pw = if lines.is_empty() { rect_w } else { rect_w * 0.5 };
        if !parent.is_empty() {
            // 父文字边距为字号的 0.3 倍（布局 lMarg/rMarg/tMarg/bMarg 引用 primFontSz，fact 0.3）。
            let pt = linear_process_font_pt(&parent, dpi, &fonts, pw.round() as i32, rh.round() as i32, dark, 0.3);
            paint_smartart_label(
                rgb, width, height, dpi, cx.round() as i32, rt.round() as i32, pw.round() as i32,
                rh.round() as i32, &parent, &fonts, dark, "ctr", "ctr", None, true,
                Some([0, 0, 0, 0]), Some(pt),
            );
        }
        if !lines.is_empty() {
            let text = lines.join("\n");
            let pt = child_pt;
            let ins = (dpi.pt_to_px_font(pt) * 0.3).round() as i32;
            paint_smartart_label_sized(
                rgb, width, height, dpi, (cx + cw).round() as i32, rt.round() as i32, cw.round() as i32,
                rh.round() as i32, &text, &fonts, dark, "ctr", "l", None, true,
                Some([ins, ins, ins, ins]), Some(pt), false,
            );
        }
    }
    true
}


/// 一段文字换行后的行数：有空格时按词贪心折行，单词本身超宽再按字拆；没有空格时按字折行。
fn smartart_wrapped_count(line: &TextLine, text: &str, avail: f64) -> usize {
    if text.is_empty() || piece_width(line, text, None) <= avail {
        return 1;
    }
    let mut count = 1usize;
    let mut cur = String::new();
    let words: Vec<&str> = text.split(' ').collect();
    let by_word = words.len() > 1;
    let units: Vec<String> = if by_word {
        words.iter().map(|w| w.to_string()).collect()
    } else {
        text.chars().map(|c| c.to_string()).collect()
    };
    for u in units {
        let trial = if cur.is_empty() {
            u.clone()
        } else if by_word {
            format!("{cur} {u}")
        } else {
            format!("{cur}{u}")
        };
        if piece_width(line, &trial, None) > avail && !cur.is_empty() {
            count += 1;
            cur = u.clone();
            if by_word && piece_width(line, &cur, None) > avail {
                // 单词本身超宽时改按字拆。
                let chars: Vec<char> = cur.chars().collect();
                cur.clear();
                for c in chars {
                    let t2 = format!("{cur}{c}");
                    if piece_width(line, &t2, None) > avail && !cur.is_empty() {
                        count += 1;
                        cur = c.to_string();
                    } else {
                        cur = t2;
                    }
                }
            }
        } else {
            cur = trial;
        }
    }
    count
}

// ---- 无绘图缓存的梯形列表（hList6）----
// 每个顶层节点是旋转 -90 度的手动操作流程图：左边竖边较长，顶边向右下斜，右边竖边较短，底边向右上斜。
// 节点横排，间距为节点宽的 0.075 倍。节点高等于图示高。
// 节点宽 = 图示宽 / (n + 0.075 × (n − 1))，并限制在图示宽以内。
// 右边上下斜切量为节点高的 0.2 倍（预设缺省）。
// 文字框与节点同左同宽，垂直居中，高度等于右边长度（节点高减去上下斜切）。锚点靠上、左对齐。
// 行距 90%；父段段后 35%，子段段后 15%。文字为白色。

#[allow(clippy::too_many_arguments)]
fn paint_trapezoid_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hList6") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len() as f64;
    let fw = f64::from(w);
    let fh = f64::from(h);
    let nh = fh;
    let nw = (fw / (n + 0.075 * (n - 1.0))).min(fw);
    let gap = 0.075 * nw;
    let total = n * nw + (n - 1.0) * gap;
    let ox = f64::from(x) + (fw - total) * 0.5;
    let oy = f64::from(y);
    let fill = smartart_style_label_fill(
        pkg, host_part, layout_rid, "node1",
        theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]),
    );
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let inset = 0.2 * nh;
    let tb_h = nh - 2.0 * inset;
    let tb_y = oy + inset;
    // 文字框宽等于节点宽，高等于右边长度。左右内边距为解析后主字号的 0.5 倍。
    // 父文字从布局 primFontSz 65 起；子项目符号为父字号的 7/9，四舍五入到整磅。
    // 最满的节点换行后仍装不进文字框高度时，共用字号按 1 磅递减。
    // 适配高度按每行 1.2 倍字号计，并加上每段段后（父 35%，子 15%）。
    let hang = emu_f(285_750, dpi);
    let pt_px = dpi.pt_to_px_font(1.0);
    let mut node_texts: Vec<(String, Vec<String>)> = Vec::new();
    for &ti in &tops {
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(nodes[ti].model_id.as_str()));
        let child_lines: Vec<String> = kids
            .iter()
            .map(|&c| nodes[c].text.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        node_texts.push((nodes[ti].text.trim().to_string(), child_lines));
    }
    let mut parent_pt = 65.0_f64;
    loop {
        let child_pt = (parent_pt * 7.0 / 9.0).round();
        let ins = pt_px * parent_pt * 0.5;
        let mut fits = true;
        for (parent, kids) in &node_texts {
            if parent.is_empty() && kids.is_empty() {
                continue;
            }
            let mut total = 0.0;
            let mut paras: Vec<(bool, String)> = Vec::new();
            if !parent.is_empty() {
                paras.push((true, parent.clone()));
            }
            for k in kids {
                paras.push((false, k.clone()));
            }
            for (is_parent, text) in &paras {
                let pt = if *is_parent { parent_pt } else { child_pt };
                let avail = (nw - 2.0 * ins - if *is_parent { 0.0 } else { hang }).max(1.0);
                let line = smartart_text_line(text, pt, dpi, &fonts);
                let cnt = smartart_wrapped_count(&line, text, avail);
                total += cnt as f64 * line_em(&line);
                total += pt_px * pt * if *is_parent { 0.35 } else { 0.15 };
            }
            if total > tb_h {
                fits = false;
                break;
            }
        }
        if fits || parent_pt <= 5.0 {
            break;
        }
        parent_pt -= 1.0;
    }
    let child_pt = (parent_pt * 7.0 / 9.0).round();
    let pad = (pt_px * parent_pt * 0.5).round() as i32;
    for (i, &_ti) in tops.iter().enumerate() {
        let bx = ox + i as f64 * (nw + gap);
        let pts = [
            (bx, oy),
            (bx + nw, oy + inset),
            (bx + nw, oy + nh - inset),
            (bx, oy + nh),
        ];
        fill_poly(rgb, width, height, &pts, fill);
        let parent = node_texts[i].0.clone();
        let child_lines: Vec<String> = node_texts[i]
            .1
            .iter()
            .map(|t| format!("\u{2063}285750,-285750\u{2063}\u{2022} {}", t))
            .collect();
        // 行距为缺省 1.2 em 的 90%；父段另有 35% 段后。
        let parent_adv = dpi.pt_to_px_font(parent_pt) * (1.2 * 0.9 + 0.35);
        let mut cy = tb_y;
        if !parent.is_empty() {
            let ph = dpi.pt_to_px_font(parent_pt) * 1.2 * 0.9;
            paint_smartart_label_sized(
                rgb, width, height, dpi, bx.round() as i32, cy.round() as i32, nw.round() as i32,
                ph.ceil() as i32 + 2, &parent, &fonts, white, "t", "l", None, true,
                Some([pad, 0, pad, 0]), Some(parent_pt), false,
            );
            cy += parent_adv;
        }
        if !child_lines.is_empty() {
            let text = child_lines.join("\n");
            let rest_h = (tb_y + tb_h - cy).max(1.0);
            paint_smartart_label_sized(
                rgb, width, height, dpi, bx.round() as i32, cy.round() as i32, nw.round() as i32,
                rest_h.round() as i32, &text, &fonts, white, "t", "l", None, true,
                Some([pad, 0, pad, 0]), Some(child_pt), false,
            );
        }
    }
    true
}

// ---- no-cache text cycle (cycle1) ----
// cycle alg: square text nodes (no fill, revTx); sibTrans circularArrow arcs (accent1);
// sibSp = 0.15 node w; text on inner ring, arcs between nodes clockwise with heads.

#[allow(clippy::too_many_arguments)]
fn cycle1_inside_node(radius: f64, ang: f64, node_ang: f64, half: f64) -> bool {
    let dx = (radius * ang.cos() - radius * node_ang.cos()).abs();
    let dy = (radius * ang.sin() - radius * node_ang.sin()).abs();
    dx <= half && dy <= half
}

fn cycle1_boundary(radius: f64, node_ang: f64, half: f64, clockwise: bool) -> f64 {
    let dir = if clockwise { 1.0 } else { -1.0 };
    let mut a = node_ang;
    let step = 0.0005;
    for _ in 0..8000 {
        let next = a + dir * step;
        if !cycle1_inside_node(radius, next, node_ang, half) {
            return next;
        }
        a = next;
    }
    a
}

fn sa_prst_geom(prst: &str, adjs: &[(&str, i64)]) -> Element {
    let mut geom = Element::new("a:prstGeom").with_attr("prst", prst);
    let mut av = Element::new("a:avLst");
    for (name, val) in adjs {
        av.children.push(crate::xml::Node::Element(
            Element::new("a:gd")
                .with_attr("name", *name)
                .with_attr("fmla", format!("val {val}")),
        ));
    }
    geom.children.push(crate::xml::Node::Element(av));
    geom
}

fn cycle1_arrow_geom(adj1: i64, adj2: i64, adj3: i64, adj4: i64, adj5: i64) -> Element {
    let mut geom = Element::new("a:prstGeom").with_attr("prst", "circularArrow");
    let mut av = Element::new("a:avLst");
    for (name, val) in [("adj1", adj1), ("adj2", adj2), ("adj3", adj3), ("adj4", adj4), ("adj5", adj5)] {
        av.children.push(crate::xml::Node::Element(
            Element::new("a:gd")
                .with_attr("name", name)
                .with_attr("fmla", format!("val {val}")),
        ));
    }
    geom.children.push(crate::xml::Node::Element(av));
    geom
}

#[allow(clippy::too_many_arguments)]
fn paint_cycle1_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "cycle1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else { return false; };
    let Ok(doc) = crate::xml::parse(bytes) else { return false; };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 { return false; }
    let n = nodes.len();
    let fw = f64::from(w);
    let fh = f64::from(h);
    let span = std::f64::consts::TAU / n as f64;
    // 每个节点在圆周上占：节点宽 + 连接宽(0.5) + 间隔块宽(2.8*0.15) + 节点间距(0.15)，单位为节点宽。
    // 半径 / 节点宽 = 节点数 * 该占比 / (2π)。
    let arc_ratio = 1.0 + 0.5 + 2.8 * 0.15 + 0.15;
    let rho = if n >= 2 { n as f64 * arc_ratio / std::f64::consts::TAU } else { 0.0 };
    let mut angles = Vec::with_capacity(n);
    for i in 0..n {
        angles.push(-std::f64::consts::FRAC_PI_2 + span * (i as f64 + 0.5));
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &ang in &angles {
        let px = rho * ang.cos();
        let py = rho * ang.sin();
        min_x = min_x.min(px - 0.5);
        max_x = max_x.max(px + 0.5);
        min_y = min_y.min(py - 0.5);
        max_y = max_y.max(py + 0.5);
    }
    // 弧箭头外缘可能超出节点方框外接范围，适配时把箭头外圆一起算进去。
    let arrow_outer = if n >= 2 { rho + 0.195 } else { 0.0 };
    min_x = min_x.min(-arrow_outer);
    max_x = max_x.max(arrow_outer);
    min_y = min_y.min(-arrow_outer);
    max_y = max_y.max(arrow_outer);
    let unit_w = (max_x - min_x).max(1.0);
    let unit_h = (max_y - min_y).max(1.0);
    let node = (fw / unit_w).min(fh / unit_h);
    let radius = rho * node;
    let cx = f64::from(x) + fw * 0.5 - (min_x + max_x) * 0.5 * node;
    let cy = f64::from(y) + fh * 0.5 - (min_y + max_y) * 0.5 * node;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    if n >= 2 {
        let thickness = 0.195 * node;
        let diam = 2.0 * (radius + thickness);
        let adj1 = ((thickness / diam) * 100000.0).round() as i64;
        let adj5 = ((adj1 as f64) * 6060.0 / 5195.0).round() as i64;
        let adj2 = 335506;
        let half = node * 0.5;
        let bx = (cx - diam * 0.5).round() as i32;
        let by = (cy - diam * 0.5).round() as i32;
        let bd = diam.round() as i32;
        for i in 0..n {
            let exit = cycle1_boundary(radius, angles[i], half, true);
            let entry = cycle1_boundary(radius, angles[(i + 1) % n], half, false);
            let start = exit;
            let mut tip = entry;
            while tip <= start { tip += std::f64::consts::TAU; }
            let deg = 180.0 / std::f64::consts::PI;
            let norm = |a: f64| {
                let mut d = a * deg;
                while d < 0.0 { d += 360.0; }
                while d >= 360.0 { d -= 360.0; }
                d
            };
            let start_deg = norm(start);
            let tip_deg = start_deg + (tip - start) * deg;
            let head_deg = adj2 as f64 / 60000.0;
            let end_deg = (tip_deg - head_deg).max(start_deg + 0.5);
            let adj4 = (start_deg * 60000.0).round() as i64;
            let mut end_norm = end_deg;
            if end_norm >= 360.0 { end_norm -= 360.0; }
            let adj3 = (end_norm * 60000.0).round() as i64;
            let geom = cycle1_arrow_geom(adj1, adj2, adj3, adj4, adj5);
            smartart_paint_preset_fill(
                rgb, width, height, bx, by, bd, bd, "circularArrow", Some(&geom), fill, 255, None, fill, 0,
            );
        }
    }
    let bw = node.round() as i32;
    let bh = bw;
    for (i, node_i) in nodes.iter().enumerate() {
        if node_i.text.trim().is_empty() { continue; }
        let ang = angles[i];
        let tx = (cx + radius * ang.cos() - node * 0.5).round() as i32;
        let ty = (cy + radius * ang.sin() - node * 0.5).round() as i32;
        let pt = linear_process_font_pt(&node_i.text, dpi, &fonts, bw, bh, dark, 0.1).min(65.0);
        paint_smartart_label(
            rgb, width, height, dpi, tx, ty, bw, bh, &node_i.text, &fonts, dark, "ctr", "ctr",
            None, true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- no-cache segmented cycle (cycle8) ----
// pie wedges share one circle; diam = 0.84 short side; equal angles; white radial seams;
// outer circularArrow ring approximated as tinted annulus arcs with arrow heads at gaps.

fn fill_smartart_pie_wedge(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    a0: f64,
    a1: f64,
    color: [u8; 3],
) {
    if radius <= 0.5 {
        return;
    }
    let ang0 = a0;
    let mut ang1 = a1;
    while ang1 < ang0 {
        ang1 += std::f64::consts::TAU;
    }
    let x0 = (cx - radius).floor() as i32;
    let y0 = (cy - radius).floor() as i32;
    let x1 = (cx + radius).ceil() as i32;
    let y1 = (cy + radius).ceil() as i32;
    for py in y0..y1 {
        for px in x0..x1 {
            let dx = f64::from(px) + 0.5 - cx;
            let dy = f64::from(py) + 0.5 - cy;
            let r = (dx * dx + dy * dy).sqrt();
            if r > radius {
                continue;
            }
            let mut ang = dy.atan2(dx);
            if ang < ang0 {
                ang += std::f64::consts::TAU;
            }
            if ang >= ang0 && ang < ang1 {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
    }
}

fn paint_smartart_thick_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    thick: f64,
    color: [u8; 3],
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 || thick <= 0.0 {
        return;
    }
    let half = thick * 0.5;
    let minx = x0.min(x1) - half;
    let maxx = x0.max(x1) + half;
    let miny = y0.min(y1) - half;
    let maxy = y0.max(y1) + half;
    let inv = 1.0 / len;
    for py in (miny.floor() as i32)..(maxy.ceil() as i32) {
        for px in (minx.floor() as i32)..(maxx.ceil() as i32) {
            let x = f64::from(px) + 0.5;
            let y = f64::from(py) + 0.5;
            let t = ((x - x0) * dx + (y - y0) * dy) * inv * inv;
            let t = t.clamp(0.0, 1.0);
            let lx = x0 + t * dx;
            let ly = y0 + t * dy;
            let d = (x - lx).hypot(y - ly);
            if d <= half {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
    }
}

fn paint_smartart_arc_arrow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    a0: f64,
    a1: f64,
    thick: f64,
    color: [u8; 3],
) {
    // arc band + triangular head near a1 (clockwise end)
    let ang0 = a0;
    let mut ang1 = a1;
    while ang1 < ang0 {
        ang1 += std::f64::consts::TAU;
    }
    let steps = ((ang1 - ang0) * radius).ceil().max(8.0) as i32;
    let half = thick * 0.5;
    for i in 0..steps {
        let t0 = i as f64 / steps as f64;
        let t1 = (i + 1) as f64 / steps as f64;
        let a = ang0 + (ang1 - ang0) * t0;
        let b = ang0 + (ang1 - ang0) * t1;
        // skip last portion reserved for arrow head
        if t1 > 0.88 {
            break;
        }
        paint_smartart_thick_line(
            rgb,
            width,
            height,
            cx + radius * a.cos(),
            cy + radius * a.sin(),
            cx + radius * b.cos(),
            cy + radius * b.sin(),
            thick,
            color,
        );
    }
    let head_ang = ang0 + (ang1 - ang0) * 0.92;
    let tip_ang = ang1;
    let tip_x = cx + radius * tip_ang.cos();
    let tip_y = cy + radius * tip_ang.sin();
    let tx = -radius * tip_ang.sin();
    let ty = radius * tip_ang.cos();
    let tlen = (tx * tx + ty * ty).sqrt().max(1e-3);
    let ux = tx / tlen;
    let uy = ty / tlen;
    let nx = -uy;
    let ny = ux;
    let back = thick * 2.2;
    let half_w = thick * 1.3;
    let bx = tip_x - ux * back;
    let by = tip_y - uy * back;
    let pts = [
        (tip_x, tip_y),
        (bx + nx * half_w, by + ny * half_w),
        (bx - nx * half_w, by - ny * half_w),
    ];
    fill_poly(rgb, width, height, &pts, color);
    let _ = (head_ang, half);
}

#[allow(clippy::too_many_arguments)]
fn paint_cycle8_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "cycle8") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let n = nodes.len();
    let fw = f64::from(w);
    let fh = f64::from(h);
    let diam = 0.84 * fw.min(fh);
    let radius = diam * 0.5;
    let cx = f64::from(x) + fw * 0.5;
    let cy = f64::from(y) + fh * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let ring = dml_tint(fill, 0.4);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let span = std::f64::consts::TAU / n.max(1) as f64;
    let start = -std::f64::consts::FRAC_PI_2;
    let seam = (0.02 * diam).max(3.0);
    let ring_r = radius + seam * 0.5 + (0.055 * diam);
    let stem = (0.055 * diam).max(3.0);
    let gap = span * 0.06;
    // outer arcs with arrow heads (clockwise)
    for i in 0..n {
        let a0 = start + span * i as f64 + gap;
        let a1 = start + span * (i as f64 + 1.0) - gap;
        paint_smartart_arc_arrow(rgb, width, height, cx, cy, ring_r, a0, a1, stem, ring);
    }
    // 先画扇形，标签稍后写在扇形重心上。
    for i in 0..n {
        let a0 = start + span * i as f64;
        let a1 = a0 + span;
        fill_smartart_pie_wedge(rgb, width, height, cx, cy, radius, a0, a1, fill);
    }
    // white seams on top
    for i in 0..n {
        let a0 = start + span * i as f64;
        let x1 = cx + radius * a0.cos();
        let y1 = cy + radius * a0.sin();
        paint_smartart_thick_line(rgb, width, height, cx, cy, x1, y1, seam, white);
    }
    // labels in wedge centroids
    for (i, node) in nodes.iter().enumerate() {
        if node.text.is_empty() {
            continue;
        }
        let mid = start + span * (i as f64 + 0.5);
        let tr = radius * 0.52;
        let box_s = (radius * 0.35).round().max(24.0);
        let tx = (cx + tr * mid.cos() - box_s * 0.5).round() as i32;
        let ty = (cy + tr * mid.sin() - box_s * 0.5).round() as i32;
        let bw = box_s.round() as i32;
        let bh = box_s.round() as i32;
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, bw, bh, label, 0.15);
        paint_smartart_label(
            rgb, width, height, dpi, tx, ty, bw, bh, &node.text, &fonts, label, "ctr", "ctr",
            None, true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- no-cache continuous cycle (cycle3) ----
// cycle alg: diameter = object short side; nodes roundRect h = 0.5 w; placed on circle;
// sibTrans is circularArrow ring (stemThick 0.065 diam); approximate as accent1 annulus behind nodes.

#[allow(clippy::too_many_arguments)]
fn paint_cycle3_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "cycle3") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let n = nodes.len();
    let fw = f64::from(w);
    let fh = f64::from(h);
    let diam = fw.min(fh);
    // node width from native ratio ~0.47 diam for 5 nodes; keep general: fit with circle packing
    let span = std::f64::consts::TAU / n.max(1) as f64;
    // leave arc gap ~sibSp feel; node chord fraction
    let mut node_w = diam * 0.47;
    let node_h = 0.5 * node_w;
    // radius to node centers: so nodes sit on ring
    let stem = 0.065 * diam;
    let mut radius = diam * 0.5 - node_h * 0.35;
    // scale down if needed to fit object
    let need = 2.0 * (radius + node_h * 0.5);
    if need > diam {
        let k = diam / need;
        radius *= k;
        node_w *= k;
    }
    let node_h = 0.5 * node_w;
    let cx = f64::from(x) + fw * 0.5;
    let cy = f64::from(y) + fh * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let ring = dml_tint(fill, 0.35);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    // circularArrow ring: arcs between nodes with arrow heads (clockwise)
    let ring_r = radius;
    let gap = span * 0.12;
    for i in 0..n {
        let a0 = -std::f64::consts::FRAC_PI_2 + span * i as f64 + gap;
        let a1 = -std::f64::consts::FRAC_PI_2 + span * (i as f64 + 1.0) - gap;
        paint_smartart_arc_arrow(rgb, width, height, cx, cy, ring_r, a0, a1, stem.max(3.0), ring);
    }
    let mut boxes = Vec::with_capacity(n);
    for i in 0..n {
        let ang = -std::f64::consts::FRAC_PI_2 + span * i as f64;
        let px = cx + radius * ang.cos();
        let py = cy + radius * ang.sin();
        let bx = (px - node_w * 0.5).round() as i32;
        let by = (py - node_h * 0.5).round() as i32;
        let bw = node_w.round() as i32;
        let bh = node_h.round() as i32;
        boxes.push((bx, by, bw, bh));
    }
    for (i, node) in nodes.iter().enumerate() {
        let (bx, by, bw, bh) = boxes[i];
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, fill, 0, false, false, "",
            &fonts, Some(10_000),
        );
        if node.text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, bw, bh, label, 0.3);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, &node.text, &fonts, label, "ctr", "ctr",
            None, true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- 无绘图缓存的基本循环（cycle2）----
// 椭圆节点排在圆环上，第一项在顶部，其后顺时针。同级间距为直径的一半。
// 相邻节点之间画右箭头，颜色为 accent1 的 60% 淡色。有子节点时，子文字以项目符号写在父文字下面。

struct Cycle2Ring {
    center_x: f64,
    center_y: f64,
    radius: f64,
    node_diameter: f64,
}

fn cycle2_angle(index: usize, n: usize) -> f64 {
    -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * index as f64 / n as f64
}

fn cycle2_ring(n: usize, w: i32, h: i32) -> Cycle2Ring {
    let (w, h) = (f64::from(w), f64::from(h));
    if n <= 1 {
        return Cycle2Ring {
            center_x: w * 0.5,
            center_y: h * 0.5,
            radius: 0.0,
            node_diameter: (w.min(h) * 0.42).max(8.0),
        };
    }
    // 圆心距取 1.5×直径，对应布局 sibSp = 0.5×节点宽。
    let radius_per_diameter = 0.75 / (std::f64::consts::PI / n as f64).sin().max(0.15);
    if n == 2 {
        let node_diameter = (w.min(h) / (1.0 + 2.0 * radius_per_diameter)).max(8.0);
        return Cycle2Ring {
            center_x: w * 0.5,
            center_y: h * 0.5,
            radius: node_diameter * radius_per_diameter,
            node_diameter,
        };
    }

    // PowerPoint 16.0 居中的是椭圆节点的实际外包络。奇数节点的上下极值
    // 不对称，不能用完整圆环的直径限制短边，也不能把环心直接放在对象中心。
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for i in 0..n {
        let (y, x) = cycle2_angle(i, n).sin_cos();
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let span_w = 1.0 + (max_x - min_x) * radius_per_diameter;
    let span_h = 1.0 + (max_y - min_y) * radius_per_diameter;
    let node_diameter = (w / span_w).min(h / span_h).max(8.0);
    let radius = node_diameter * radius_per_diameter;
    Cycle2Ring {
        center_x: (w - (min_x + max_x) * radius) * 0.5,
        center_y: (h - (min_y + max_y) * radius) * 0.5,
        radius,
        node_diameter,
    }
}

#[cfg(test)]
#[test]
fn cycle2_node_size_matches_office_envelope_for_wide_and_tall_frames() {
    // PowerPoint 16.0 原生缓存的椭圆直径和环心，单位为 96 dpi 像素。
    // 缓存以 EMU 表示，本地对象尺寸换算为像素时会取整。
    for (count, w, h, diameter, center_x, center_y) in [
        (3, 800, 467, 202.734, 400.0, 277.291),
        (4, 800, 467, 149.414, 400.0, 233.333),
        (5, 800, 467, 141.016, 400.0, 250.517),
        (6, 800, 467, 116.406, 400.0, 233.333),
        (5, 467, 467, 136.035, 233.333, 249.926),
        (5, 333, 573, 97.168, 166.667, 298.519),
    ] {
        let ring = cycle2_ring(count, w, h);
        for (actual, expected) in [
            (ring.node_diameter, diameter),
            (ring.center_x, center_x),
            (ring.center_y, center_y),
        ] {
            assert!((actual - expected).abs() < 0.5, "{count}: {actual} ≠ {expected}");
        }
    }
}

fn paint_cycle2_arrow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    ang: f64,
    node_d: f64,
    color: [u8; 3],
) {
    let len = (node_d * 0.34).max(8.0);
    let thick = (node_d * 0.25).max(6.0);
    let shaft = thick * 0.55;
    let head = len * 0.45;
    let tx = -ang.sin();
    let ty = ang.cos();
    let nx = ang.cos();
    let ny = ang.sin();
    let mx = cx + radius * nx;
    let my = cy + radius * ny;
    let tail = -len * 0.5;
    let tip = len * 0.5;
    let neck = tip - head;
    let place = |s: f64, q: f64| (mx + tx * s + nx * q, my + ty * s + ny * q);
    let pts = [
        place(tail, -shaft * 0.5),
        place(neck, -shaft * 0.5),
        place(neck, -thick * 0.5),
        place(tip, 0.0),
        place(neck, thick * 0.5),
        place(neck, shaft * 0.5),
        place(tail, shaft * 0.5),
    ];
    fill_poly(rgb, width, height, &pts, color);
}

/// 无缓存 cycle2：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_cycle2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "cycle2") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len();
    let ring = cycle2_ring(n, w, h);
    let node_d = ring.node_diameter;
    let radius = ring.radius;
    let cx = f64::from(x) + ring.center_x;
    let cy = f64::from(y) + ring.center_y;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let arrow = dml_tint(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    let mut boxes = Vec::with_capacity(n);
    for i in 0..n {
        let ang = cycle2_angle(i, n);
        let bx = (cx + radius * ang.cos() - node_d * 0.5).round() as i32;
        let by = (cy + radius * ang.sin() - node_d * 0.5).round() as i32;
        boxes.push((bx, by, node_d.round() as i32, node_d.round() as i32, ang));
    }
    if n >= 2 {
        for i in 0..n {
            let ang0 = boxes[i].4;
            let span = std::f64::consts::TAU / n as f64;
            paint_cycle2_arrow(
                rgb,
                width,
                height,
                cx,
                cy,
                radius,
                ang0 + span * 0.5,
                node_d,
                arrow,
            );
        }
    }
    for (i, &ti) in tops.iter().enumerate() {
        let (bx, by, bw, bh, _) = boxes[i];
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, white, thick, true, false, "",
            &fonts, None,
        );
        let text = smartart_default_label(&doc.root, &nodes, ti);
        if text.is_empty() {
            continue;
        }
        let font_pt = linear_process_font_pt(&text, dpi, &fonts, bw, bh, label, 0.1);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, &text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(font_pt),
        );
    }
    true
}

fn paint_cycle_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("cycle5") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let n = nodes.len();
    let span = std::f64::consts::TAU / n.max(1) as f64;
    // 半径与节点宽之比：3 到 8 个节点的变体里，节点中心所在圆约有一半弧长落在节点框内。
    // 在单位节点宽上二分求这个比值。
    let ratio = cycle5_radius_ratio(n);
    let node_h_ratio = 0.65;
    let mut min_cx = f64::INFINITY;
    let mut max_cx = f64::NEG_INFINITY;
    let mut min_cy = f64::INFINITY;
    let mut max_cy = f64::NEG_INFINITY;
    for i in 0..n {
        let ang = -std::f64::consts::FRAC_PI_2 + span * i as f64;
        let px = ratio * ang.cos();
        let py = ratio * ang.sin();
        min_cx = min_cx.min(px);
        max_cx = max_cx.max(px);
        min_cy = min_cy.min(py);
        max_cy = max_cy.max(py);
    }
    let unit_w = (max_cx - min_cx) + 1.0;
    let unit_h = (max_cy - min_cy) + node_h_ratio;
    let mut node_w = (f64::from(w) / unit_w).min(f64::from(h) / unit_h);
    if !node_w.is_finite() || node_w <= 0.0 {
        node_w = 12.0;
    }
    let node_h = node_w * node_h_ratio;
    let radius = ratio * node_w;
    // 水平居中；垂直方向节点外框贴对象顶部。
    let cx = f64::from(x) + f64::from(w) * 0.5 - (min_cx + max_cx) * 0.5 * node_w;
    let cy = f64::from(y) + node_h * 0.5 - min_cy * node_w;
    let mut boxes = Vec::with_capacity(n);
    for i in 0..n {
        let ang = -std::f64::consts::FRAC_PI_2 + span * i as f64;
        let bx = (cx + radius * ang.cos() - node_w * 0.5).round() as i32;
        let by = (cy + radius * ang.sin() - node_h * 0.5).round() as i32;
        boxes.push((bx, by, node_w.round() as i32, node_h.round() as i32));
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let arrow = dml_tint(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    paint_cycle5_thin_arrows(rgb, width, height, &boxes, cx, cy, radius, arrow, thick);
    let label = label_contrast_color_alpha(fill, 255);
    let marg = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.3);
    for (node, (bx, by, bw, bh)) in nodes.iter().zip(&boxes) {
        paint_smartart_node_ex(
            rgb, width, height, dpi, *bx, *by, *bw, *bh, fill, 255, white, thick, false, false, "",
            &fonts, None,
        );
        if node.text.is_empty() {
            continue;
        }
        let font_pt = linear_process_font_pt(&node.text, dpi, &fonts, *bw, *bh, label, marg);
        paint_smartart_label(
            rgb, width, height, dpi, *bx, *by, *bw, *bh, &node.text, &fonts, label, "ctr", "ctr",
            None, true, Some([0, 0, 0, 0]), Some(font_pt),
        );
    }
    true
}



// ---- 无绘图缓存的蛇形流程（process5，样本里的 bend / snake）----
// 布局：snake 算法，按行从左上起排，满行后换行并反向；节点 h = 0.6 w，
// 同级箭头宽 = 0.4×节点宽。节点圆角矩形，箭头为 accent1 淡色。

fn process5_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    // 令节点宽为 u、箭头宽 0.4u：一行 k 个占宽 u*(1.4k-0.4)，r 行占高 u*(0.6r+0.4*(r-1))。
    // 在放得下的分行里取使 u 最大的方案（满画布断行）。
    let mut best_k = 1usize;
    let mut best_u = 0.0_f64;
    for k in 1..=n {
        let need_w = 1.4 * k as f64 - 0.4;
        let rows = n.div_ceil(k);
        let need_h = 0.6 * rows as f64 + 0.4 * (rows as f64 - 1.0).max(0.0);
        if need_w <= 0.0 || need_h <= 0.0 {
            continue;
        }
        let u = (f64::from(w) / need_w).min(f64::from(h) / need_h);
        if u > best_u {
            best_u = u;
            best_k = k;
        }
    }
    let per_row = best_k;
    let rows = n.div_ceil(per_row);
    let u = best_u;
    let nh = u * 0.6;
    let gap = u * 0.4;
    let row_pitch = nh + gap;
    let mut out = Vec::with_capacity(n);
    // 各行共用完整每行格数的列网格；反向行从右侧列往左填，末行不足时右对齐。
    let row_w = per_row as f64 * u + (per_row as f64 - 1.0).max(0.0) * gap;
    let ox = f64::from(x) + (f64::from(w) - row_w) / 2.0;
    let oy = f64::from(y)
        + (f64::from(h) - (rows as f64 * nh + (rows as f64 - 1.0).max(0.0) * gap)) / 2.0;
    for i in 0..n {
        let r = i / per_row;
        let c = i % per_row;
        let col = if r.is_multiple_of(2) {
            c
        } else {
            per_row - 1 - c
        };
        let bx = (ox + col as f64 * (u + gap)).round() as i32;
        let by = (oy + r as f64 * row_pitch).round() as i32;
        out.push((bx, by, u.round() as i32, nh.round() as i32));
    }
    out
}

fn paint_process5_arrow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    a: (i32, i32, i32, i32),
    b: (i32, i32, i32, i32),
    color: [u8; 3],
) {
    let (ax, ay, aw, ah) = a;
    let (bx, by, bw, bh) = b;
    let acx = f64::from(ax) + f64::from(aw) * 0.5;
    let acy = f64::from(ay) + f64::from(ah) * 0.5;
    let bcx = f64::from(bx) + f64::from(bw) * 0.5;
    let bcy = f64::from(by) + f64::from(bh) * 0.5;
    let dx = bcx - acx;
    let dy = bcy - acy;
    // 过渡为块箭头（rightArrow，杆厚 0.6×箭头高，头部 0.5×箭头长）。
    // 过渡框沿流向的长度为间距，垂直流向的高度 = 0.62×过渡宽，即箭头厚度。
    // 两端留白取 0.22 与 0.25 间距，箭头长 0.53×间距，在间距内居中。
    let (g0, g1, horiz, sign) = if dx.abs() >= dy.abs() {
        let (g0, g1) = if dx >= 0.0 {
            (f64::from(ax + aw), f64::from(bx))
        } else {
            (f64::from(bx + bw), f64::from(ax))
        };
        (g0, g1, true, if dx >= 0.0 { 1.0 } else { -1.0 })
    } else {
        let (g0, g1) = if dy >= 0.0 {
            (f64::from(ay + ah), f64::from(by))
        } else {
            (f64::from(by + bh), f64::from(ay))
        };
        (g0, g1, false, if dy >= 0.0 { 1.0 } else { -1.0 })
    };
    let gap = g1 - g0;
    if gap <= 1.0 {
        return;
    }
    let len = 0.53 * gap;
    let thick = 0.62 * gap;
    let shaft = 0.6 * thick;
    let head = 0.5 * len.min(thick);
    let tail = g0 + (gap - len) * 0.5;
    let tip = tail + len;
    let neck = tip - head;
    // 沿流向坐标 s（从起点向终点），横向偏移 q。
    let place = |s: f64, q: f64| -> (f64, f64) {
        if horiz {
            let px = if sign > 0.0 { s } else { g0 + g1 - s };
            (px, (acy + bcy) * 0.5 + q)
        } else {
            let py = if sign > 0.0 { s } else { g0 + g1 - s };
            ((acx + bcx) * 0.5 + q, py)
        }
    };
    let pts = [
        place(tail, -shaft * 0.5),
        place(neck, -shaft * 0.5),
        place(neck, -thick * 0.5),
        place(tip, 0.0),
        place(neck, thick * 0.5),
        place(neck, shaft * 0.5),
        place(tail, shaft * 0.5),
    ];
    fill_poly(rgb, width, height, &pts, color);
}

// ---- 无绘图缓存的公式（equation1）----
// 布局约束：节点为圆，高 = 宽；相邻过渡宽 = 0.58 节点宽，过渡两侧各有 0.14 过渡宽的空白，
// 因此相邻圆心距 = 节点宽 + 0.7424 节点宽。整行沿宽度铺满对象，纵向居中；高度放不下时整体等比缩小。
// 最后一个过渡为等号，其余过渡为加号；符号按形状定义绘制（外形只占符号框宽的 0.7349）。
// 节点填充主题 accent1，1.5pt 白色描边；符号填充 accent1 tint 60%。
#[allow(clippy::too_many_arguments)]
fn paint_equation_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("equation1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let tops: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
        .map(|(i, _)| i)
        .collect();
    if tops.is_empty() {
        return false;
    }
    let n = tops.len() as f64;
    let gap_ratio = 0.58 * 1.28;
    let span = n + (n - 1.0) * gap_ratio;
    let mut d = f64::from(w) / span;
    if d > f64::from(h) {
        d = f64::from(h);
    }
    let total = d * span;
    let ox = f64::from(x) + (f64::from(w) - total) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let op = dml_tint(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let stroke_px = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let pitch = d * (1.0 + gap_ratio);
    let count = tops.len();
    for k in 0..count.saturating_sub(1) {
        let left = ox + k as f64 * pitch + d;
        let gap = pitch - d;
        let s = 0.58 * d;
        let bx = left + (gap - s) * 0.5;
        let by = cy - s * 0.5;
        let hc = bx + s * 0.5;
        let vc = by + s * 0.5;
        let dx1 = s * 73490.0 / 200000.0;
        if k + 2 == count {
            let dy1 = s * 23520.0 / 100000.0;
            let dy2 = s * 11760.0 / 200000.0;
            let y2 = vc - dy2;
            let y3 = vc + dy2;
            let y1 = y2 - dy1;
            let y4 = y3 + dy1;
            fill_poly(
                rgb,
                width,
                height,
                &[(hc - dx1, y1), (hc + dx1, y1), (hc + dx1, y2), (hc - dx1, y2)],
                op,
            );
            fill_poly(
                rgb,
                width,
                height,
                &[(hc - dx1, y3), (hc + dx1, y3), (hc + dx1, y4), (hc - dx1, y4)],
                op,
            );
        } else {
            let dx2 = s * 23520.0 / 200000.0;
            let dy1 = s * 73490.0 / 200000.0;
            let (x1, x2, x3, x4) = (hc - dx1, hc - dx2, hc + dx2, hc + dx1);
            let (y1, y2, y3, y4) = (vc - dy1, vc - dx2, vc + dx2, vc + dy1);
            let pts = [
                (x1, y2),
                (x2, y2),
                (x2, y1),
                (x3, y1),
                (x3, y2),
                (x4, y2),
                (x4, y3),
                (x3, y3),
                (x3, y4),
                (x2, y4),
                (x2, y3),
                (x1, y3),
            ];
            fill_poly(rgb, width, height, &pts, op);
        }
    }
    for (k, &idx) in tops.iter().enumerate() {
        let bx = (ox + k as f64 * pitch).round() as i32;
        let by = (cy - d * 0.5).round() as i32;
        let bd = d.round() as i32;
        fill_smartart_ellipse(rgb, width, height, bx, by, bd, bd, fill, white, stroke_px);
        let node = &nodes[idx];
        if node.text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, bd, bd, label, 0.1);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bd, bd, &node.text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- 无绘图缓存的带标题矩阵（matrix1）----
// 布局约束：矩阵铺满对象，四个象限各占一半宽、一半高，外角为圆角；中心标题块宽 0.3 对象宽、
// 高 0.25 对象高，居中。象限文字框高为象限高的 0.75，靠外侧对齐，避开中心标题块。
// 第一个顶层节点是标题，放在中心块；它的下级依次放在左上、右上、左下、右下象限。
// 象限填充主题 accent1，中心块 accent1 tint 60%，分隔与描边为 1.5pt 白色。
#[allow(clippy::too_many_arguments)]
fn paint_titled_matrix_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("matrix1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let Some(title) = nodes
        .iter()
        .position(|n| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
    else {
        return false;
    };
    let quads: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref() == Some(nodes[title].model_id.as_str()))
        .map(|(i, _)| i)
        .collect();
    let fx = f64::from(x);
    let fy = f64::from(y);
    let fw = f64::from(w);
    let fh = f64::from(h);
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let center_fill = dml_tint(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let stroke_px = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let radius = ((fw.min(fh)) * 0.08).round() as i32;
    fill_round(
        rgb,
        width,
        height,
        x,
        y,
        w,
        h,
        radius,
        RgbaFill {
            color: fill,
            alpha: 255,
            on: true,
        },
        None,
    );
    // 白色分隔线
    let mx = (fx + fw * 0.5).round() as i32;
    let my = (fy + fh * 0.5).round() as i32;
    let half = stroke_px / 2;
    for yy in (y + radius / 2)..(y + h - radius / 2) {
        for xx in (mx - half)..(mx - half + stroke_px) {
            if xx >= 0 && yy >= 0 && (xx as u32) < width && (yy as u32) < height {
                let i = (yy as usize * width as usize + xx as usize) * 3;
                rgb[i] = white[0];
                rgb[i + 1] = white[1];
                rgb[i + 2] = white[2];
            }
        }
    }
    for xx in (x + radius / 2)..(x + w - radius / 2) {
        for yy in (my - half)..(my - half + stroke_px) {
            if xx >= 0 && yy >= 0 && (xx as u32) < width && (yy as u32) < height {
                let i = (yy as usize * width as usize + xx as usize) * 3;
                rgb[i] = white[0];
                rgb[i + 1] = white[1];
                rgb[i + 2] = white[2];
            }
        }
    }
    let label = label_contrast_color_alpha(fill, 255);
    let hw = fw * 0.5;
    let hh = fh * 0.5;
    for (k, &qi) in quads.iter().enumerate().take(4) {
        let col = (k % 2) as f64;
        let row = (k / 2) as f64;
        let qx = fx + col * hw;
        let qy = fy + row * hh;
        let (ty, th) = if row < 0.5 {
            (qy, hh * 0.75)
        } else {
            (qy + hh * 0.25, hh * 0.75)
        };
        let mut text = nodes[qi].text.clone();
        for c in nodes
            .iter()
            .filter(|n| n.parent.as_deref() == Some(nodes[qi].model_id.as_str()))
        {
            if !c.text.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&c.text);
            }
        }
        if text.is_empty() {
            continue;
        }
        let (bx, by, bw, bh) = (
            qx.round() as i32,
            ty.round() as i32,
            hw.round() as i32,
            th.round() as i32,
        );
        let pt = linear_process_font_pt(&text, dpi, &fonts, bw, bh, label, 0.3);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, &text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    let cw = fw * 0.3;
    let ch = fh * 0.25;
    let cx = (fx + (fw - cw) * 0.5).round() as i32;
    let cyy = (fy + (fh - ch) * 0.5).round() as i32;
    let cwi = cw.round() as i32;
    let chi = ch.round() as i32;
    paint_smartart_node_ex(
        rgb,
        width,
        height,
        dpi,
        cx,
        cyy,
        cwi,
        chi,
        center_fill,
        255,
        white,
        stroke_px,
        false,
        false,
        "",
        &fonts,
        None,
    );
    let tnode = &nodes[title];
    if !tnode.text.is_empty() {
        let clabel = label_contrast_color_alpha(center_fill, 255);
        let pt = linear_process_font_pt(&tnode.text, dpi, &fonts, cwi, chi, clabel, 0.3);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            cx,
            cyy,
            cwi,
            chi,
            &tnode.text,
            &fonts,
            clabel,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}


// ---- 无绘图缓存的垂直 V 形列表、网格矩阵、垂直公式 ----

/// 按连接的 srcOrd 排出某父节点的直接子节点下标。
fn smartart_children_ordered(root: &Element, nodes: &[SmartArtNode], parent: Option<&str>) -> Vec<usize> {
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let mut kids: Vec<(i64, usize)> = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let is_top = n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true);
        let belongs = match parent {
            None => is_top,
            Some(p) => n.parent.as_deref() == Some(p),
        };
        if !belongs {
            continue;
        }
        let mut ord = i as i64;
        for cxn in ink_descendants(root) {
            if cxn.local_name() == "cxn"
                && cxn.attr("destId") == Some(n.model_id.as_str())
                && matches!(cxn.attr("type"), None | Some("parOf"))
            {
                if let Some(o) = cxn.attr("srcOrd").and_then(|v| v.parse::<i64>().ok()) {
                    ord = o;
                }
                break;
            }
        }
        kids.push((ord, i));
    }
    kids.sort_by_key(|k| k.0);
    kids.into_iter().map(|k| k.1).collect()
}

fn smartart_layout_tail_is(
    pkg: &Package,
    host_part: &str,
    layout_rid: Option<&str>,
    tail: &str,
) -> bool {
    layout_rid
        .and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
        .map(|uid| crate::smartart::layout_tail(&uid).eq_ignore_ascii_case(tail))
        .unwrap_or(false)
}

/// 右侧两角圆角的矩形轮廓（round2SameRect 旋转 90° 后的样子），半径为短边的 1/6。
fn right_round_rect_poly(x: f64, y: f64, w: f64, h: f64, r: f64) -> Vec<(f64, f64)> {
    let r = r.max(0.0).min(w / 2.0).min(h / 2.0);
    let mut pts = vec![(x, y), (x + w - r, y)];
    let steps = 8;
    for k in 1..=steps {
        let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
        pts.push((x + w - r + r * a.cos(), y + r + r * a.sin()));
    }
    pts.push((x + w, y + h - r));
    for k in 1..=steps {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
        pts.push((x + w - r + r * a.cos(), y + h - r + r * a.sin()));
    }
    pts.push((x, y + h));
    pts
}

/// 右箭头（指向右）轮廓：adj1 杆厚占箭头高的比例，adj2 头部占箭头长的比例。
fn sa_right_arrow_poly(x: f64, y: f64, w: f64, h: f64, adj1: f64, adj2: f64) -> Vec<(f64, f64)> {
    let shaft = h * adj1 / 2.0;
    let head = (w * adj2).min(w);
    let cy = y + h / 2.0;
    let hx = x + w - head;
    vec![
        (x, cy - shaft),
        (hx, cy - shaft),
        (hx, y),
        (x + w, cy),
        (hx, y + h),
        (hx, cy + shaft),
        (x, cy + shaft),
    ]
}

// 垂直 V 形列表（chevron2）布局约束：
// 每个顶层节点是一行：左侧（反向时右侧）为向下的 chevron，宽 = 0.4 行组宽，且不超过行组宽的一半、
// 不超过 0.7 倍 chevron 高，chevron 高不超过 3 倍其宽；右侧为下级文字框，左边从 chevron 右边开始，
// 宽 = 行组宽 − chevron 宽，底部比 chevron 底高 0.5 倍 chevron 宽，右侧两角圆角，accent1 描边。
// 行组宽、高都等于对象；相邻行之间的间距 = -14.88pt，且不小于 -0.3 倍 chevron 宽。
// 文字从 65pt 起缩小到放进扣除 0.05 字号边距的框。
#[allow(clippy::too_many_arguments)]
fn paint_vertical_chevron_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "chevron2") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let fw = f64::from(w);
    let fh = f64::from(h);
    let n = tops.len() as f64;
    let sp_abs = -14.88 * dpi.pt_to_px_font(1.0);
    // 先假设间距取 -14.88pt，由 行高 = chevron 宽 / 0.7 反推 chevron 宽；若间距下限更紧则改用下限。
    let mut ch = (fh - (n - 1.0) * sp_abs) / n;
    let mut cw = 0.7 * ch;
    if sp_abs < -0.3 * cw {
        // n*ch + (n-1)*(-0.3*0.7*ch) = fh
        ch = fh / (n - (n - 1.0) * 0.21);
        cw = 0.7 * ch;
    }
    let cw_cap = (0.4 * fw).min(0.5 * fw);
    let mut scale = 1.0_f64;
    if cw > cw_cap {
        scale = cw_cap / cw;
        cw = cw_cap;
        ch *= scale;
    }
    if ch > 3.0 * cw {
        ch = 3.0 * cw;
    }
    // 间距 = -14.88pt，但不小于 -0.3 倍 chevron 宽；宽度受限整体缩小时绝对间距随之缩小。
    let sp = sp_abs * scale;
    let sp = if sp < -0.3 * cw { -0.3 * cw } else { sp };
    let pitch = ch + sp;
    let total_h = n * ch + (n - 1.0) * (pitch - ch);
    let ox = f64::from(x);
    let oy = f64::from(y) + (fh - total_h) * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let stroke = dpi.pt_to_px_font(1.5).max(1.0);
    for (k, &ti) in tops.iter().enumerate() {
        let top = oy + k as f64 * pitch;
        let tip = 0.5 * cw.min(ch);
        let pts = [
            (ox, top),
            (ox + cw / 2.0, top + tip),
            (ox + cw, top),
            (ox + cw, top + ch - tip),
            (ox + cw / 2.0, top + ch),
            (ox, top + ch - tip),
        ];
        fill_poly(rgb, width, height, &pts, fill);
        let node = &nodes[ti];
        if !node.text.is_empty() {
            let bx = ox.round() as i32;
            let by = top.round() as i32;
            let bw = cw.round() as i32;
            let bh = ch.round() as i32;
            let pt = linear_process_font_pt(&node.text, dpi, &fonts, bw, bh, label, 0.05);
            paint_smartart_label(
                rgb, width, height, dpi, bx, by, bw, bh, &node.text, &fonts, label, "ctr", "ctr",
                None, true, Some([0, 0, 0, 0]), Some(pt),
            );
        }
        // 下级文字框
        let bx0 = ox + cw;
        let bw0 = fw - cw;
        let bh0 = ch - 0.5 * cw;
        let r = bw0.min(bh0) / 6.0;
        let outer = right_round_rect_poly(bx0, top, bw0, bh0, r);
        fill_poly(rgb, width, height, &outer, fill);
        let inner = right_round_rect_poly(
            bx0,
            top + stroke,
            (bw0 - stroke).max(1.0),
            (bh0 - 2.0 * stroke).max(1.0),
            (r - stroke).max(0.0),
        );
        fill_poly(rgb, width, height, &inner, white);
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(node.model_id.as_str()));
        let lines: Vec<String> = kids
            .iter()
            .map(|&c| nodes[c].text.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("\u{2022} {s}"))
            .collect();
        if lines.is_empty() {
            continue;
        }
        let text = lines.join("\n");
        let ibx = bx0.round() as i32;
        let iby = top.round() as i32;
        let ibw = bw0.round() as i32;
        let ibh = bh0.round() as i32;
        let pt = linear_process_font_pt(&text, dpi, &fonts, ibw, ibh, dark, 0.05);
        let ins = dpi.pt_to_px_font(pt);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            ibx,
            iby,
            ibw,
            ibh,
            &text,
            &fonts,
            dark,
            "ctr",
            "l",
            None,
            true,
            Some([(ins * 0.6).round() as i32, 0, (ins * 0.05).round() as i32, 0]),
            Some(pt),
        );
    }
    true
}

// 网格矩阵（matrix2）布局约束：矩阵保持 1:1 比例，取对象短边为边长并居中。四块圆角矩形各宽、高
// 0.4 边长，分别距左/右 0.065、距上/下 0.065 边长；底衬四向箭头铺满正方形，杆厚 0.02、箭头宽 0.04、
// 箭头长 0.05 边长，填充 accent1 tint 40%。文字从 65pt 起缩小到放进扣除 0.3 字号边距的块。
#[allow(clippy::too_many_arguments)]
fn paint_grid_matrix_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "matrix2") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let side = f64::from(w.min(h));
    let sx = f64::from(x) + (f64::from(w) - side) * 0.5;
    let sy = f64::from(y) + (f64::from(h) - side) * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let arrow = dml_tint(fill, 0.4);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let cx = sx + side / 2.0;
    let cy = sy + side / 2.0;
    let hl = side * 0.05;
    let hw = side * 0.04;
    let sh = side * 0.02 / 2.0;
    let (l, t, rr, b) = (sx, sy, sx + side, sy + side);
    let quad = [
        (cx, t),
        (cx + hw, t + hl),
        (cx + sh, t + hl),
        (cx + sh, cy - sh),
        (rr - hl, cy - sh),
        (rr - hl, cy - hw),
        (rr, cy),
        (rr - hl, cy + hw),
        (rr - hl, cy + sh),
        (cx + sh, cy + sh),
        (cx + sh, b - hl),
        (cx + hw, b - hl),
        (cx, b),
        (cx - hw, b - hl),
        (cx - sh, b - hl),
        (cx - sh, cy + sh),
        (l + hl, cy + sh),
        (l + hl, cy + hw),
        (l, cy),
        (l + hl, cy - hw),
        (l + hl, cy - sh),
        (cx - sh, cy - sh),
        (cx - sh, t + hl),
        (cx - hw, t + hl),
    ];
    fill_poly(rgb, width, height, &quad, arrow);
    let ts = side * 0.4;
    let radius = (ts / 6.0).round() as i32;
    for (k, &ti) in tops.iter().enumerate().take(4) {
        let col = (k % 2) as f64;
        let row = (k / 2) as f64;
        let tx = if col < 0.5 { sx + side * 0.065 } else { sx + side * 0.935 - ts };
        let ty = if row < 0.5 { sy + side * 0.065 } else { sy + side * 0.935 - ts };
        fill_round(
            rgb,
            width,
            height,
            tx.round() as i32,
            ty.round() as i32,
            ts.round() as i32,
            ts.round() as i32,
            radius,
            RgbaFill {
                color: fill,
                alpha: 255,
                on: true,
            },
            None,
        );
        let node = &nodes[ti];
        if node.text.is_empty() {
            continue;
        }
        let (bx, by, bs) = (tx.round() as i32, ty.round() as i32, ts.round() as i32);
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, bs, bs, label, 0.3);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bs, bs, &node.text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// 垂直公式（equation2）布局约束：顶层节点不少于 3 个时，前面各节点排成左列圆形，直径取
// 0.5 对象宽；节点之间放加号，加号框为 0.58 直径的正方形，上下各留 0.14 倍加号框的空隙。
// 最后一个节点是右侧大圆，直径取对象宽；两者之间是右箭头，所在过渡宽 0.6 直径，箭头两端留白
// 0.25 与 0.22 过渡宽，箭头高 = 0.62 过渡宽。整体按宽、高同时放得下的比例等比缩小并居中。
// 加号与箭头填充 accent1 tint 60%。
#[allow(clippy::too_many_arguments)]
fn paint_vertical_equation_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "equation2") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.len() < 3 {
        return false;
    }
    let fw = f64::from(w);
    let fh = f64::from(h);
    let m = (tops.len() - 1) as f64; // 左列节点数
    let d0 = 0.5 * fw;
    let plus_ratio = 0.58;
    let col_ratio = m + (m - 1.0) * plus_ratio * 1.28;
    let total_w0 = d0 + 0.6 * d0 + fw;
    let total_h0 = col_ratio * d0;
    let scale = (fw / total_w0).min(fh / total_h0).min(1.0);
    let d = d0 * scale;
    let big = fw * scale;
    let conn = 0.6 * d;
    let total_w = d + conn + big;
    let col_h = col_ratio * d;
    let ox = f64::from(x) + (fw - total_w) * 0.5;
    let oy = f64::from(y) + (fh - col_h) * 0.5;
    let cy = f64::from(y) + fh * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let op = dml_tint(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let stroke_px = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let s = plus_ratio * d;
    let pitch = d + s * 1.28;
    let left_count = tops.len() - 1;
    for k in 0..left_count.saturating_sub(1) {
        let ptop = oy + k as f64 * pitch + d + s * 0.14;
        let bx = ox + (d - s) * 0.5;
        let hc = bx + s * 0.5;
        let vc = ptop + s * 0.5;
        let dx1 = s * 73490.0 / 200000.0;
        let dx2 = s * 23520.0 / 200000.0;
        let dy1 = s * 73490.0 / 200000.0;
        let (x1, x2, x3, x4) = (hc - dx1, hc - dx2, hc + dx2, hc + dx1);
        let (y1, y2, y3, y4) = (vc - dy1, vc - dx2, vc + dx2, vc + dy1);
        let pts = [
            (x1, y2),
            (x2, y2),
            (x2, y1),
            (x3, y1),
            (x3, y2),
            (x4, y2),
            (x4, y3),
            (x3, y3),
            (x3, y4),
            (x2, y4),
            (x2, y3),
            (x1, y3),
        ];
        fill_poly(rgb, width, height, &pts, op);
    }
    // 右箭头
    let gap = conn;
    let alen = gap * 0.53;
    let ath = gap * 0.62;
    let ax = ox + d + gap * 0.25;
    let ay = cy - ath / 2.0;
    let arrow = sa_right_arrow_poly(ax, ay, alen, ath, 0.6, 0.5);
    fill_poly(rgb, width, height, &arrow, op);
    let draw_circle = |rgb: &mut [u8], bx: f64, by: f64, dd: f64, text: &str| {
        let (ix, iy, id) = (bx.round() as i32, by.round() as i32, dd.round() as i32);
        fill_smartart_ellipse(rgb, width, height, ix, iy, id, id, fill, white, stroke_px);
        if text.is_empty() {
            return;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, id, id, label, 0.1);
        paint_smartart_label(
            rgb, width, height, dpi, ix, iy, id, id, text, &fonts, label, "ctr", "ctr", None, true,
            Some([0, 0, 0, 0]), Some(pt),
        );
    };
    for (k, &ti) in tops.iter().take(left_count).enumerate() {
        draw_circle(rgb, ox, oy + k as f64 * pitch, d, &nodes[ti].text);
    }
    let last = tops[tops.len() - 1];
    draw_circle(rgb, ox + d + conn, cy - big / 2.0, big, &nodes[last].text);
    true
}

// ---- 无绘图缓存的基本 V 形流程（chevron1）----
// 布局约束：节点为 chevron 形状，高 = 0.4 宽；相邻节点之间的间距 = -0.1 节点宽，即后一个叠在前一个
// 尖角区域。整行沿宽度铺满对象，纵向居中；高度放不下时整体等比缩小。文字从 65pt 起缩小到放进
// 扣除边距（左右 0.315 / 0.105 字号，上下 0.105 字号）的节点框。只处理没有下级文字的情形。
#[allow(clippy::too_many_arguments)]
fn paint_chevron_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("chevron1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let tops: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
        .map(|(i, _)| i)
        .collect();
    if tops.is_empty() || tops.len() != nodes.len() {
        return false;
    }
    let n = tops.len() as f64;
    let span = n - 0.1 * (n - 1.0);
    let mut nw = f64::from(w) / span;
    let mut nh = 0.4 * nw;
    if nh > f64::from(h) {
        let k = f64::from(h) / nh;
        nw *= k;
        nh *= k;
    }
    let total = nw * span;
    let ox = f64::from(x) + (f64::from(w) - total) * 0.5;
    let oy = f64::from(y) + (f64::from(h) - nh) * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let tip = 0.5 * nw.min(nh);
    for (k, &idx) in tops.iter().enumerate() {
        let bx = ox + k as f64 * 0.9 * nw;
        let pts = [
            (bx, oy),
            (bx + nw - tip, oy),
            (bx + nw, oy + nh * 0.5),
            (bx + nw - tip, oy + nh),
            (bx, oy + nh),
            (bx + tip, oy + nh * 0.5),
        ];
        fill_poly(rgb, width, height, &pts, fill);
        let node = &nodes[idx];
        if node.text.is_empty() {
            continue;
        }
        let iby = oy.round() as i32;
        let ibw = nw.round() as i32;
        let ibh = nh.round() as i32;
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, ibw, ibh, label, 0.3);
        let fp = dpi.pt_to_px_font(pt);
        let lx = bx + 0.315 * fp;
        let lw = nw - 0.315 * fp - 0.105 * fp;
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            lx.round() as i32,
            iby,
            lw.round() as i32,
            ibh,
            &node.text,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            Some(pt),
        );
    }
    true
}

/// 无缓存 process5：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_process5_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("process5") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let boxes = process5_boxes(nodes.len(), x, y, w, h);
    if boxes.len() != nodes.len() {
        return false;
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let arrow = dml_tint(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    for pair in boxes.windows(2) {
        paint_process5_arrow(rgb, width, height, pair[0], pair[1], arrow);
    }
    let label = label_contrast_color_alpha(fill, 255);
    let marg = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.3);
    for (node, (bx, by, bw, bh)) in nodes.iter().zip(&boxes) {
        paint_smartart_node_ex(
            rgb, width, height, dpi, *bx, *by, *bw, *bh, fill, 255, white, thick, false, false, "",
            &fonts, None,
        );
        if node.text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, *bw, *bh, label, marg);
        paint_smartart_label(
            rgb, width, height, dpi, *bx, *by, *bw, *bh, &node.text, &fonts, label, "ctr", "ctr",
            None, true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- 无绘图缓存的矩阵（matrix3）----
// 布局：整体正方形；四象限各占 0.39 宽高；背后有菱形底纹。节点圆角矩形。

/// 无缓存 matrix3：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_matrix_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("matrix3") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let side = f64::from(w.min(h));
    let ox = f64::from(x) + (f64::from(w) - side) / 2.0;
    let oy = f64::from(y) + (f64::from(h) - side) / 2.0;
    let qw = side * 0.39;
    // 象限中心位于 0.29 与 0.71 边长处，外缘留 0.095 边长，相邻象限间距 0.03 边长。
    let c0 = side * 0.29 - qw * 0.5;
    let c1 = side * 0.71 - qw * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let band = dml_tint(fill, 0.4);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    // 菱形底纹：正方形旋转 45°，外接于 side。
    let cx = ox + side * 0.5;
    let cy = oy + side * 0.5;
    let r = side * 0.5;
    let diamond = [
        (cx, cy - r),
        (cx + r, cy),
        (cx, cy + r),
        (cx - r, cy),
    ];
    fill_poly(rgb, width, height, &diamond, band);
    let slots = [
        (ox + c0, oy + c0),
        (ox + c1, oy + c0),
        (ox + c0, oy + c1),
        (ox + c1, oy + c1),
    ];
    let label = label_contrast_color_alpha(fill, 255);
    let marg = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.3);
    for (i, node) in nodes.iter().enumerate() {
        if i >= 4 {
            break;
        }
        let (bx, by) = slots[i];
        let (bx, by, bw, bh) = (
            bx.round() as i32,
            by.round() as i32,
            qw.round() as i32,
            qw.round() as i32,
        );
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, white, thick, false, false, "",
            &fonts, None,
        );
        if node.text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, bw, bh, label, marg);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, &node.text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}




// ---- no-cache accent process (process3) ----
// composites share width; sibTrans width = 0.3333 composite width.
// title shape width 0.83 composite, child card same width starting at 0.17 composite;
// title shape height 1.5 x text-band, child height 2 x text-band; child top = text-band.
// title accent1, child lt1 with accent1 stroke, arrows accent1 tint 60%.

#[allow(clippy::too_many_arguments)]
fn paint_accent_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "process3") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len() as f64;
    let fw = f64::from(w);
    let fh = f64::from(h);
    let cw = fw / (n + 0.3333 * (n - 1.0).max(0.0));
    let gap = 0.3333 * cw;
    let title_w = 0.83 * cw;
    // layout: parTx h grows up to 0.4 * title width
    let mut band = 0.4 * title_w;
    let mut title_h = 1.5 * band;
    let mut body_h = 2.0 * band;
    let mut total_h = band + body_h;
    if total_h > fh {
        let k = fh / total_h;
        band *= k;
        title_h *= k;
        body_h *= k;
        total_h = band + body_h;
    }
    let oy = f64::from(y) + (fh - total_h) * 0.5;
    let ox = f64::from(x);
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let arrow = dml_tint(fill, 0.6);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let title_label = label_contrast_color_alpha(fill, 255);
    let stroke = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let radius = (title_w.min(title_h) * 0.08).round() as i32;
    let marg_f = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.3);
    // margins from layout factor * preferred 65pt (not circular with final font)
    let pref_px = dpi.pt_to_px_font(65.0);
    let inset = marg_f * pref_px;
    let font_px = (band - 2.0 * inset).max(dpi.pt_to_px_font(5.0));
    let base_pt = (65.0 * font_px / pref_px).min(65.0).max(5.0);
    // arrows first; sibTrans h = 0.62 w, pads 0.25/0.22
    for i in 0..tops.len().saturating_sub(1) {
        let x0 = ox + (i as f64 + 1.0) * cw + i as f64 * gap;
        let gap_span = gap;
        let alen = gap_span * (1.0 - 0.25 - 0.22);
        let ath = gap_span * 0.62;
        let ax = x0 + (gap_span - alen) * 0.5;
        let ay = oy + title_h * 0.5 - ath * 0.5;
        let pts = sa_right_arrow_poly(ax, ay, alen, ath, 0.6, 0.5);
        fill_poly(rgb, width, height, &pts, arrow);
    }
    for (i, &ti) in tops.iter().enumerate() {
        let cx0 = ox + i as f64 * (cw + gap);
        let title_x = cx0;
        let body_x = cx0 + 0.17 * cw;
        // body card under title
        let (bx, by, bw, bh) = (
            body_x.round() as i32,
            (oy + band).round() as i32,
            title_w.round() as i32,
            body_h.round() as i32,
        );
        fill_round(
            rgb,
            width,
            height,
            bx,
            by,
            bw,
            bh,
            radius,
            RgbaFill {
                color: white,
                alpha: 255,
                on: true,
            },
            None,
        );
        stroke_smartart_round(rgb, width, height, bx, by, bw, bh, radius, stroke, fill);
        let node = &nodes[ti];
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(node.model_id.as_str()));
        let lines: Vec<String> = kids
            .iter()
            .map(|&c| nodes[c].text.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("\u{2022} {}", s))
            .collect();
        if !lines.is_empty() {
            let text = lines.join("\n");
            let mut pt = base_pt;
            loop {
                let paras = split_smartart_label_paras(&text);
                let built = build_smartart_text_lines(&paras, pt, dpi, &fonts, dark, "l");
                let max_w = built
                    .iter()
                    .map(|line| piece_width(line, &line.text, None))
                    .fold(0.0_f64, f64::max);
                let th = built.iter().map(line_em).sum::<f64>();
                let marg = dpi.pt_to_px_font(pt) * marg_f;
                if (max_w <= f64::from(bw) - 2.0 * marg && th <= f64::from(bh) - 2.0 * marg)
                    || pt <= 5.0
                {
                    break;
                }
                pt -= 1.0;
            }
            let pad = inset.round() as i32;
            let top_pad = ((title_h - band) + inset).round() as i32;
            paint_smartart_label(
                rgb, width, height, dpi, bx, by, bw, bh, &text, &fonts, dark, "t", "l", None, true,
                Some([pad, top_pad, pad, pad]),
                Some(pt),
            );
        }
        // title on top
        let (tx, ty, tw, th) = (
            title_x.round() as i32,
            oy.round() as i32,
            title_w.round() as i32,
            title_h.round() as i32,
        );
        fill_round(
            rgb,
            width,
            height,
            tx,
            ty,
            tw,
            th,
            radius,
            RgbaFill {
                color: fill,
                alpha: 255,
                on: true,
            },
            None,
        );
        if !node.text.is_empty() {
            let pad = inset.round() as i32;
            paint_smartart_label(
                rgb, width, height, dpi, tx, ty, tw, title_h.round() as i32, &node.text, &fonts,
                title_label, "ctr", "l", None, true, Some([pad, pad, pad, pad]), Some(base_pt),
            );
        }
    }
    true
}
// ---- no-cache horizontal bullet list (hList1) ----
// columns share width; gap = 0.14 column width; title/body height from font factors 0.8/1.22 plus margins;
// title accent1, body accent1 tint 40%; child text uses bullets.
#[allow(clippy::too_many_arguments)]
fn paint_hbullet_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hList1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let n = tops.len() as f64;
    let fw = f64::from(w);
    let fh = f64::from(h);
    let col = fw / (n + 0.14 * (n - 1.0).max(0.0));
    let gap = 0.14 * col;
    let font_px = dpi.pt_to_px_font(65.0);
    let mut title_h = (0.8 + 0.64) * font_px;
    let mut body_h = (1.22 + 1.05) * font_px;
    if title_h + body_h > fh {
        let k = fh / (title_h + body_h);
        title_h *= k;
        body_h *= k;
    }
    let total_h = title_h + body_h;
    let oy = f64::from(y) + (fh - total_h) * 0.5;
    let ox = f64::from(x);
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let body_fill = dml_tint(fill, 0.4);
    let fonts = minor_fonts(pkg);
    let title_label = label_contrast_color_alpha(fill, 255);
    let body_label = label_contrast_color_alpha(body_fill, 255);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = ox + i as f64 * (col + gap);
        let (tbx, tby, tbw, tbh) = (
            cx.round() as i32,
            oy.round() as i32,
            col.round() as i32,
            title_h.round() as i32,
        );
        fill_round(
            rgb, width, height, tbx, tby, tbw, tbh, 0,
            RgbaFill { color: fill, alpha: 255, on: true }, None,
        );
        let node = &nodes[ti];
        if !node.text.is_empty() {
            let pt = linear_process_font_pt(&node.text, dpi, &fonts, tbw, tbh, title_label, 0.32);
            paint_smartart_label(
                rgb, width, height, dpi, tbx, tby, tbw, tbh, &node.text, &fonts, title_label,
                "ctr", "ctr", None, true, Some([0, 0, 0, 0]), Some(pt),
            );
        }
        let kids = smartart_children_ordered(&doc.root, &nodes, Some(node.model_id.as_str()));
        let lines: Vec<String> = kids
            .iter()
            .map(|&c| nodes[c].text.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("\u{2022} {}", s))
            .collect();
        let (bbx, bby, bbw, bbh) = (
            cx.round() as i32,
            (oy + title_h).round() as i32,
            col.round() as i32,
            body_h.round() as i32,
        );
        fill_round(
            rgb, width, height, bbx, bby, bbw, bbh, 0,
            RgbaFill { color: body_fill, alpha: 255, on: true }, None,
        );
        if lines.is_empty() {
            continue;
        }
        let text = lines.join("\n");
        let pt = linear_process_font_pt(&text, dpi, &fonts, bbw, bbh, body_label, 0.42);
        let ins = (0.42 * dpi.pt_to_px_font(pt)).round() as i32;
        paint_smartart_label(
            rgb, width, height, dpi, bbx, bby, bbw, bbh, &text, &fonts, body_label,
            "t", "l", None, true,
            Some([ins, ins, ins, (0.63 * dpi.pt_to_px_font(pt)).round() as i32]), Some(pt),
        );
    }
    true
}
// ---- 无绘图缓存的棱锥图（pyramid1）与倒棱锥（pyramid3）----
// pyra 算法把节点排成等高的梯形条带，左右边共线成三角形；条带之间留细白缝。
// pyramid1 顶窄底宽，pyramid3 顶宽底窄；levelTx 边距为 0.1×primFontSz；文字为深色字。

/// 无缓存 pyramid1：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_pyramid_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    let tail = crate::smartart::layout_tail(&uid).to_ascii_lowercase();
    let inverted = match tail.as_str() {
        "pyramid1" => false,
        "pyramid3" => true,
        _ => return false,
    };
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let n = nodes.len();
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let marg = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.1);
    let fx = f64::from(x);
    let fy = f64::from(y);
    let fw = f64::from(w);
    let fh = f64::from(h);
    let gap = (fh * 0.006).max(1.0).min(4.0);
    let usable = (fh - gap * (n.saturating_sub(1) as f64)).max(1.0);
    let band_h = usable / n as f64;
    let cx = fx + fw * 0.5;
    for (i, node) in nodes.iter().enumerate() {
        let t0 = i as f64 / n as f64;
        let t1 = (i + 1) as f64 / n as f64;
        let y0 = fy + t0 * fh;
        let y1 = fy + t1 * fh - if i + 1 < n { gap } else { 0.0 };
        // pyramid1：顶窄底宽；pyramid3：顶宽底窄（倒棱锥）。
        let (w0, w1) = if inverted {
            (fw * (1.0 - t0), fw * (1.0 - t1))
        } else {
            (fw * t0, fw * t1)
        };
        let pts = [
            (cx - w0 * 0.5, y0),
            (cx + w0 * 0.5, y0),
            (cx + w1 * 0.5, y1),
            (cx - w1 * 0.5, y1),
        ];
        fill_poly(rgb, width, height, &pts, fill);
        if node.text.is_empty() {
            continue;
        }
        let mid_t = (t0 + t1) * 0.5;
        let band_w = (fw * mid_t).max(8.0);
        let bx = (cx - band_w * 0.5).round() as i32;
        let by = y0.round() as i32;
        let bw = band_w.round() as i32;
        let bh = (y1 - y0).max(1.0).round() as i32;
        let _ = band_h;
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, bw, bh, label, marg);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, &node.text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}


// ---- 无绘图缓存的棱锥列表（pyramid2）----
// 布局约束：棱锥为正方形三角形，边长 = 对象高；列表高 0.8 对象高、宽 0.65 对象高，左边落在棱锥
// 中线、纵向与棱锥居中对齐；整体按“棱锥左到列表右”居中。列表内节点为圆角矩形，白底、accent1
// 描边；相邻间距取节点高的 0.1。文字从 65pt 起缩小到放进扣除 0.3 字号边距的框。

#[allow(clippy::too_many_arguments)]
fn paint_pyramid_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "pyramid2") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let s = f64::from(h);
    let list_w = 0.65 * s;
    let list_h = 0.8 * s;
    let total_w = 0.5 * s + list_w;
    let ox = f64::from(x) + (f64::from(w) - total_w) * 0.5;
    let oy = f64::from(y) + (f64::from(h) - s) * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let dark = theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]);
    let fonts = minor_fonts(pkg);
    let stroke = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    // 棱锥三角形
    let tri = [
        (ox + s * 0.5, oy),
        (ox + s, oy + s),
        (ox, oy + s),
    ];
    fill_poly(rgb, width, height, &tri, fill);
    // 列表
    let n = tops.len() as f64;
    let node_h = list_h / (n + 0.1 * (n - 1.0).max(0.0));
    let gap = 0.1 * node_h;
    let lx = ox + s * 0.5;
    let ly = oy + (s - list_h) * 0.5;
    let radius = (node_h.min(list_w) * 0.12).round() as i32;
    for (k, &ti) in tops.iter().enumerate() {
        let ty = ly + k as f64 * (node_h + gap);
        let (bx, by, bw, bh) = (
            lx.round() as i32,
            ty.round() as i32,
            list_w.round() as i32,
            node_h.round() as i32,
        );
        fill_round(
            rgb,
            width,
            height,
            bx,
            by,
            bw,
            bh,
            radius,
            RgbaFill {
                color: white,
                alpha: 230,
                on: true,
            },
            None,
        );
        stroke_smartart_round(rgb, width, height, bx, by, bw, bh, radius, stroke, fill);
        let node = &nodes[ti];
        if node.text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, bw, bh, dark, 0.3);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, &node.text, &fonts, dark, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- 无绘图缓存的分段棱锥（pyramid4）----
// 布局约束：大正方形边长 = 对象高，居中；均分成上、下两半。上半一个朝上的三角形；下半左、右各一个
// 朝上三角形，中间一个朝下三角形。节点按顺序填入上、左、中；右块无节点时留空。文字居中。

#[allow(clippy::too_many_arguments)]
fn paint_segmented_pyramid_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "pyramid4") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let tops = smartart_children_ordered(&doc.root, &nodes, None);
    if tops.is_empty() {
        return false;
    }
    let s = f64::from(h.min(w));
    let ox = f64::from(x) + (f64::from(w) - s) * 0.5;
    let oy = f64::from(y) + (f64::from(h) - s) * 0.5;
    let half = s * 0.5;
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let fonts = minor_fonts(pkg);
    let label = label_contrast_color_alpha(fill, 255);
    let gap = (s * 0.006).max(1.0).min(3.0);
    // four bounding boxes: top, left, center(inverted), right
    let boxes = [
        (ox + half * 0.5, oy, half, half, false),
        (ox, oy + half, half, half, false),
        (ox + half * 0.5, oy + half, half, half, true),
        (ox + half, oy + half, half, half, false),
    ];
    for (i, (bx, by, bw, bh, inv)) in boxes.iter().enumerate() {
        let (bx, by, bw, bh) = (*bx, *by, *bw, *bh);
        let pts = if *inv {
            [
                (bx + gap, by + gap),
                (bx + bw - gap, by + gap),
                (bx + bw * 0.5, by + bh - gap),
            ]
        } else {
            [
                (bx + bw * 0.5, by + gap),
                (bx + bw - gap, by + bh - gap),
                (bx + gap, by + bh - gap),
            ]
        };
        fill_poly(rgb, width, height, &pts, fill);
        let Some(&ti) = tops.get(i) else {
            continue;
        };
        let node = &nodes[ti];
        if node.text.is_empty() {
            continue;
        }
        let ibx = (bx + bw * 0.15).round() as i32;
        let iby = (by + bh * 0.2).round() as i32;
        let ibw = (bw * 0.7).round() as i32;
        let ibh = (bh * 0.55).round() as i32;
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, ibw, ibh, label, 0.1);
        paint_smartart_label(
            rgb, width, height, dpi, ibx, iby, ibw, ibh, &node.text, &fonts, label, "ctr", "ctr",
            None, true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- 无绘图缓存的射线图（radial1）----
// 首节点为中心圆，其余节点等直径环列；中心与节点宽相等（layout equ），间距 sp = 0.3×节点宽；
// 连接线为细直线（conn 高约 5emu 量级），颜色取 accent1。

/// 无缓存 radial1：成功绘制返回 true。
#[allow(clippy::too_many_arguments)]
fn paint_radial_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    if !crate::smartart::layout_tail(&uid).eq_ignore_ascii_case("radial1") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let n = nodes.len();
    let pad = 0.0;
    let side = f64::from(w.min(h)) - pad * 2.0;
    // 总跨度 = 2*(R + d/2) = 2*(1.3d + 0.5d) = 3.6d，其中 R = 1.3d（圆心距）。
    let d = if n <= 1 {
        side * 0.5
    } else {
        (side / 3.6).max(12.0)
    };
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let mut boxes = Vec::with_capacity(n);
    boxes.push((
        (cx - d * 0.5).round() as i32,
        (cy - d * 0.5).round() as i32,
        d.round() as i32,
        d.round() as i32,
    ));
    let leaf_n = n.saturating_sub(1);
    if leaf_n > 0 {
        let radius = d * 1.3;
        for i in 0..leaf_n {
            let ang =
                -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / (leaf_n as f64);
            let bx = (cx + radius * ang.cos() - d * 0.5).round() as i32;
            let by = (cy + radius * ang.sin() - d * 0.5).round() as i32;
            boxes.push((bx, by, d.round() as i32, d.round() as i32));
        }
    }
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.0).round() as i32).max(1);
    // 连接线先画，节点盖住端点。
    if boxes.len() >= 2 {
        let (hx, hy, hw, hh) = boxes[0];
        let hcx = hx + hw / 2;
        let hcy = hy + hh / 2;
        for &(bx, by, bw, bh) in &boxes[1..] {
            let lx = bx + bw / 2;
            let ly = by + bh / 2;
            paint_smartart_line(rgb, width, height, hcx, hcy, lx, ly, fill);
        }
    }
    let label = label_contrast_color_alpha(fill, 255);
    let marg = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.05);
    for (node, (bx, by, bw, bh)) in nodes.iter().zip(&boxes) {
        paint_smartart_node_ex(
            rgb, width, height, dpi, *bx, *by, *bw, *bh, fill, 255, white, thick, true, false, "",
            &fonts, None,
        );
        if node.text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(&node.text, dpi, &fonts, *bw, *bh, label, marg);
        paint_smartart_label(
            rgb, width, height, dpi, *bx, *by, *bw, *bh, &node.text, &fonts, label, "ctr", "ctr",
            None, true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

// ---- 无绘图缓存的水平组织结构图（HorizontalOrganizationChart）----
// 节点复合框 h = 0.305 w；层（列）间距 sp = 0.2×节点宽；同级间距 sibSp = 0.125×节点宽。
// 根在左，下级向右成列；助理占父与普通下级之间的一列，垂直上移半个（节点高+同级距）。
// 连接为折线：父右边中点水平伸出，经竖总线接到各下级左边中点。

const HORG_ASPECT: f64 = 0.305;
const HORG_SP: f64 = 0.2;
const HORG_SIB: f64 = 0.125;

struct HorgSlot {
    node: usize,
    col: usize,
    cy: f64,
    parent: Option<usize>,
    asst: bool,
}

struct HorgLayout {
    slots: Vec<HorgSlot>,
    /// 以节点宽为单位的垂直范围。
    top: f64,
    bot: f64,
    cols: usize,
}

fn horg_subtree_span(nodes: &[SmartArtNode], idx: usize, depth: usize) -> f64 {
    if depth > 32 {
        return HORG_ASPECT;
    }
    let kids = org_children(nodes, &nodes[idx].model_id);
    let (_assts, regs): (Vec<usize>, Vec<usize>) = kids.into_iter().partition(|&k| nodes[k].asst);
    if regs.is_empty() {
        return HORG_ASPECT;
    }
    let mut span = 0.0;
    for (i, &r) in regs.iter().enumerate() {
        if i > 0 {
            span += HORG_SIB;
        }
        span += horg_subtree_span(nodes, r, depth + 1);
    }
    span.max(HORG_ASPECT)
}

fn horg_place(
    nodes: &[SmartArtNode],
    idx: usize,
    col: usize,
    cy: f64,
    parent: Option<usize>,
    depth: usize,
    out: &mut HorgLayout,
) {
    if depth > 32 {
        return;
    }
    out.slots.push(HorgSlot {
        node: idx,
        col,
        cy,
        parent,
        asst: false,
    });
    out.top = out.top.min(cy - HORG_ASPECT * 0.5);
    out.bot = out.bot.max(cy + HORG_ASPECT * 0.5);
    out.cols = out.cols.max(col + 1);
    let kids = org_children(nodes, &nodes[idx].model_id);
    let (assts, regs): (Vec<usize>, Vec<usize>) = kids.into_iter().partition(|&k| nodes[k].asst);
    let child_col = col + 1 + usize::from(!assts.is_empty());
    // 助理：父与普通下级之间的列；垂直上移半档（半个节点高 + 半个同级距）。
    if !assts.is_empty() {
        let asst_col = col + 1;
        for (j, &a) in assts.iter().enumerate() {
            let step = HORG_ASPECT + HORG_SIB;
            let acy = cy - 0.5 * step - j as f64 * step;
            out.slots.push(HorgSlot {
                node: a,
                col: asst_col,
                cy: acy,
                parent: Some(idx),
                asst: true,
            });
            out.top = out.top.min(acy - HORG_ASPECT * 0.5);
            out.bot = out.bot.max(acy + HORG_ASPECT * 0.5);
            out.cols = out.cols.max(asst_col + 1);
        }
    }
    if regs.is_empty() {
        return;
    }
    let spans: Vec<f64> = regs
        .iter()
        .map(|&r| horg_subtree_span(nodes, r, depth + 1))
        .collect();
    let total: f64 = spans.iter().sum::<f64>() + HORG_SIB * (regs.len().saturating_sub(1) as f64);
    let mut cursor = cy - total / 2.0;
    for (r, span) in regs.into_iter().zip(spans) {
        let rcy = cursor + span / 2.0;
        horg_place(nodes, r, child_col, rcy, Some(idx), depth + 1, out);
        cursor += span + HORG_SIB;
    }
}

// ---- 无绘图缓存的水平层次（hierarchy2）----
// 节点宽 = 2×节点高。同级边缘间距 = 0.15×节点高。父子列间距 = 0.4×节点宽。
// 深度从左向右增加。同级按子树跨度纵向堆叠。连接线从父节点右侧连到子节点左侧。

const HIER2_ASPECT: f64 = 0.5;
const HIER2_SP: f64 = 0.4;
const HIER2_SIB: f64 = 0.15 * HIER2_ASPECT;

fn hier2_subtree_span(nodes: &[SmartArtNode], idx: usize, depth: usize) -> f64 {
    if depth > 32 {
        return HIER2_ASPECT;
    }
    let kids = org_children(nodes, &nodes[idx].model_id);
    if kids.is_empty() {
        return HIER2_ASPECT;
    }
    let mut span = 0.0;
    for (i, &k) in kids.iter().enumerate() {
        if i > 0 {
            span += HIER2_SIB;
        }
        span += hier2_subtree_span(nodes, k, depth + 1);
    }
    span.max(HIER2_ASPECT)
}

fn hier2_place(
    nodes: &[SmartArtNode],
    idx: usize,
    col: usize,
    cy: f64,
    parent: Option<usize>,
    depth: usize,
    out: &mut HorgLayout,
) {
    if depth > 32 {
        return;
    }
    out.slots.push(HorgSlot {
        node: idx,
        col,
        cy,
        parent,
        asst: false,
    });
    out.top = out.top.min(cy - HIER2_ASPECT * 0.5);
    out.bot = out.bot.max(cy + HIER2_ASPECT * 0.5);
    out.cols = out.cols.max(col + 1);
    let kids = org_children(nodes, &nodes[idx].model_id);
    if kids.is_empty() {
        return;
    }
    let spans: Vec<f64> = kids
        .iter()
        .map(|&k| hier2_subtree_span(nodes, k, depth + 1))
        .collect();
    let total: f64 =
        spans.iter().sum::<f64>() + HIER2_SIB * (kids.len().saturating_sub(1) as f64);
    let mut cursor = cy - total / 2.0;
    for (&k, span) in kids.iter().zip(spans) {
        let kcy = cursor + span / 2.0;
        hier2_place(nodes, k, col + 1, kcy, Some(idx), depth + 1, out);
        cursor += span + HIER2_SIB;
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_hierarchy2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hierarchy2") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let roots: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
        .map(|(i, _)| i)
        .collect();
    if roots.len() != 1 {
        return false;
    }
    let mut lay = HorgLayout {
        slots: Vec::new(),
        top: f64::INFINITY,
        bot: f64::NEG_INFINITY,
        cols: 0,
    };
    hier2_place(&nodes, roots[0], 0, 0.0, None, 0, &mut lay);
    if lay.slots.is_empty() || lay.cols == 0 {
        return false;
    }
    let unit_w = lay.cols as f64 + HIER2_SP * (lay.cols.saturating_sub(1) as f64);
    let unit_h = (lay.bot - lay.top).max(HIER2_ASPECT);
    let scale = (f64::from(w) / unit_w).min(f64::from(h) / unit_h);
    let nw = scale;
    let nh = scale * HIER2_ASPECT;
    let gap_x = scale * HIER2_SP;
    let ox = f64::from(x) + (f64::from(w) - unit_w * scale) / 2.0;
    let oy = f64::from(y) + (f64::from(h) - unit_h * scale) / 2.0 - lay.top * scale;
    let rect_of = |sl: &HorgSlot| -> (f64, f64, f64, f64) {
        let left = ox + sl.col as f64 * (nw + gap_x);
        let top = oy + sl.cy * scale - nh / 2.0;
        (left, top, nw, nh)
    };
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let line = dml_shade(fill, 0.6);
    let fonts = minor_fonts(pkg);
    let thick = (dpi.pt_to_px_font(1.5).round() as i32).max(1);
    let label = label_contrast_color_alpha(fill, 255);
    // connectors first
    for sl in &lay.slots {
        let Some(pi) = sl.parent else {
            continue;
        };
        let Some(ps) = lay.slots.iter().find(|s| s.node == pi) else {
            continue;
        };
        let (px, py, pw, ph) = rect_of(ps);
        let (cx, cy, _cw, ch) = rect_of(sl);
        let x0 = px + pw;
        let y0 = py + ph * 0.5;
        let x1 = cx;
        let y1 = cy + ch * 0.5;
        paint_smartart_line(
            rgb,
            width,
            height,
            x0.round() as i32,
            y0.round() as i32,
            x1.round() as i32,
            y1.round() as i32,
            line,
        );
    }
    for sl in &lay.slots {
        let (bx, by, bw, bh) = rect_of(sl);
        let (bx, by, bw, bh) = (
            bx.round() as i32,
            by.round() as i32,
            bw.round() as i32,
            bh.round() as i32,
        );
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, white, thick, false, false, "",
            &fonts, None,
        );
        let text = nodes[sl.node].text.trim();
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, bw, bh, label, 0.05);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, text, &fonts, label, "ctr", "ctr", None,
            true, Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}

fn paint_horg_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    let Some(uid) = layout_rid.and_then(|lo| crate::smartart::unique_id_of(pkg, host_part, lo))
    else {
        return false;
    };
    let name = crate::smartart::layout_tail(&uid);
    if !name.eq_ignore_ascii_case("HorizontalOrganizationChart") {
        return false;
    }
    let Ok(bytes) = pkg.get(data_part) else {
        return false;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return false;
    }
    let ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.model_id.as_str()).collect();
    let roots: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent.as_deref().map(|p| !ids.contains(p)).unwrap_or(true))
        .map(|(i, _)| i)
        .collect();
    if roots.len() != 1 {
        return false;
    }
    let mut lay = HorgLayout {
        slots: Vec::new(),
        top: f64::INFINITY,
        bot: f64::NEG_INFINITY,
        cols: 0,
    };
    horg_place(&nodes, roots[0], 0, 0.0, None, 0, &mut lay);
    if lay.slots.len() != nodes.len() || lay.cols == 0 {
        return false;
    }
    let unit_w = lay.cols as f64 + HORG_SP * (lay.cols.saturating_sub(1) as f64);
    // top/bot 已是节点宽为单位；节点高 = HORG_ASPECT×节点宽。
    let unit_h = (lay.bot - lay.top).max(HORG_ASPECT);
    let scale = (f64::from(w) / unit_w).min(f64::from(h) / unit_h);
    let nw = scale;
    let nh = scale * HORG_ASPECT;
    let gap_x = scale * HORG_SP;
    let ox = f64::from(x) + (f64::from(w) - unit_w * scale) / 2.0;
    let oy = f64::from(y) + (f64::from(h) - unit_h * scale) / 2.0 - lay.top * scale;
    let rect_of = |sl: &HorgSlot| -> (f64, f64, f64, f64) {
        let left = ox + sl.col as f64 * (nw + gap_x);
        let top = oy + sl.cy * scale - nh / 2.0;
        (left, top, nw, nh)
    };
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let line = dml_shade(fill, 0.6);
    let white = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let thick = dpi.pt_to_px_font(1.5).round() as i32;
    // 连接线：父右边中点水平伸出，穿过助理所在列后接到普通下级列前的竖总线；
    // 竖总线上下连到各普通下级左边中点。助理悬在横线上方，由其底边中点向下垂线接到横线。
    // 没有普通下级时，竖总线放在助理列前，横线接到各助理左边中点。
    for p in &lay.slots {
        let kids: Vec<&HorgSlot> = lay
            .slots
            .iter()
            .filter(|s| s.parent == Some(p.node))
            .collect();
        if kids.is_empty() {
            continue;
        }
        let (px, py, pw, ph) = rect_of(p);
        let pright = px + pw;
        let pcy = py + ph / 2.0;
        let regs: Vec<&HorgSlot> = kids.iter().copied().filter(|s| !s.asst).collect();
        let assts: Vec<&HorgSlot> = kids.iter().copied().filter(|s| s.asst).collect();
        let left_of = |set: &[&HorgSlot]| -> f64 {
            set.iter().map(|s| rect_of(s).0).fold(f64::INFINITY, f64::min)
        };
        let target_left = if regs.is_empty() { left_of(&assts) } else { left_of(&regs) };
        let bus_x = if target_left.is_finite() {
            (target_left - gap_x * 0.5).max(pright)
        } else {
            pright + gap_x * 0.5
        };
        paint_org_seg(rgb, width, height, pright, pcy, bus_x, pcy, thick, line);
        let joined: &[&HorgSlot] = if regs.is_empty() { &assts } else { &regs };
        let mut ys: Vec<f64> = vec![pcy];
        for s in joined {
            let (sx, sy, _sw, sh) = rect_of(s);
            let scy = sy + sh / 2.0;
            ys.push(scy);
            paint_org_seg(rgb, width, height, bus_x, scy, sx, scy, thick, line);
        }
        let lo = ys.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        if hi - lo > 0.5 {
            paint_org_seg(rgb, width, height, bus_x, lo, bus_x, hi, thick, line);
        }
        if !regs.is_empty() {
            for s in &assts {
                let (ax, ay, aw, ah) = rect_of(s);
                let acx = ax + aw / 2.0;
                let abot = ay + ah;
                if acx > pright && acx < bus_x {
                    let (from, to) = if abot <= pcy { (abot, pcy) } else { (pcy, ay) };
                    paint_org_seg(rgb, width, height, acx, from, acx, to, thick, line);
                }
            }
        }
    }
    let label = label_contrast_color_alpha(fill, 255);
    let marg = layout_text_margin_factor(pkg, host_part, layout_rid).unwrap_or(0.05);
    for sl in &lay.slots {
        let (bx, by, bw, bh) = rect_of(sl);
        let (bx, by, bw, bh) = (
            bx.round() as i32,
            by.round() as i32,
            bw.round() as i32,
            bh.round() as i32,
        );
        let text = nodes[sl.node].text.as_str();
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, 255, white, thick, false, true, "",
            &fonts, None,
        );
        if text.is_empty() {
            continue;
        }
        let pt = linear_process_font_pt(text, dpi, &fonts, bw, bh, label, marg);
        paint_smartart_label(
            rgb, width, height, dpi, bx, by, bw, bh, text, &fonts, label, "ctr", "ctr", None, true,
            Some([0, 0, 0, 0]), Some(pt),
        );
    }
    true
}


fn theme_scheme(pkg: &Package, name: &str) -> Option<[u8; 3]> {
    let bytes = pkg
        .get("/ppt/theme/theme1.xml")
        .or_else(|_| pkg.get("/word/theme/theme1.xml"))
        .ok()?;
    let doc = crate::xml::parse(bytes).ok()?;
    theme_color(&doc.root, name)
}

pub(super) fn paint_smartart_cache(
    pkg: &Package,
    slide_part: &str,
    data_part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    let Ok(caches) = crate::smartart::collect_drawing_caches(pkg, slide_part, data_part) else {
        return false;
    };
    let mut painted = false;
    for part in caches {
        let Ok(bytes) = pkg.get(&part) else {
            continue;
        };
        let Ok(doc) = crate::xml::parse(bytes) else {
            continue;
        };
        if paint_smartart_sp_tree(
            pkg, &doc.root, rgb, width, height, dpi, frame_x, frame_y, frame_w, frame_h,
        ) {
            painted = true;
        }
    }
    painted
}

fn paint_smartart_sp_tree(
    pkg: &Package,
    root: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    let Some(tree) = find_local_named(root, "spTree") else {
        return false;
    };
    let group = tree
        .child_by_local("grpSpPr")
        .and_then(|el| el.child_by_local("xfrm"));
    let (ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy) =
        group.map(xfrm_child_space).unwrap_or((0, 0, 0, 0));
    let fonts = minor_fonts(pkg);
    let mut painted = false;
    // Text-only shapes (no fill, no line) can sit before the filled shape they
    // label, e.g. a picture placeholder drawn after its caption. Their labels are
    // painted after every shape fill so later fills do not cover them.
    let mut deferred_labels: Vec<SmartArtDeferredLabel> = Vec::new();
    for el in tree.element_children() {
        let name = el.local_name();
        if name != "sp" && name != "cxnSp" {
            continue;
        }
        let Some(sp_pr) = el.child_by_local("spPr") else {
            continue;
        };
        let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
            continue;
        };
        let (bx, by, bw, bh) = map_dsp_box(
            xfrm, ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy, frame_x, frame_y, frame_w, frame_h, dpi,
        );
        if bw <= 0 || bh <= 0 {
            continue;
        }
        if name == "cxnSp" {
            let color = sp_pr
                .child_by_local("ln")
                .and_then(|ln| solid_or_scheme(pkg, ln))
                .unwrap_or([0x59, 0x59, 0x59]);
            paint_smartart_line(
                rgb,
                width,
                height,
                bx + bw / 2,
                by,
                bx + bw / 2,
                by + bh,
                color,
            );
            painted = true;
            continue;
        }
        let (stroke, stroke_px) = match sp_pr.child_by_local("ln") {
            Some(ln) if ln.child_by_local("noFill").is_some() => ([0x59, 0x59, 0x59], 0),
            Some(ln) => {
                let color = solid_or_scheme(pkg, ln).unwrap_or([0x59, 0x59, 0x59]);
                let w = ln
                    .attr("w")
                    .and_then(|s| s.parse::<i64>().ok())
                    .map(|emu| emu_px(emu, dpi).max(1))
                    .unwrap_or(2);
                (color, w)
            }
            None => ([0x59, 0x59, 0x59], 0),
        };
        let no_fill = sp_pr.child_by_local("noFill").is_some();
        let geom = sp_pr.child_by_local("prstGeom");
        let prst = geom.and_then(|el| el.attr("prst"));
        // Straight connectors use prst=line; stroke the box diagonal/axis even when noFill.
        if prst == Some("line") {
            // A line preset runs corner to corner of its box (top-left to
            // bottom-right, mirrored by flipH/flipV), then turns by the box
            // rotation about the box centre. Axis-aligned lines keep the
            // previous mid-axis stroke.
            let flip_h = matches!(xfrm.attr("flipH"), Some("1") | Some("true"));
            let flip_v = matches!(xfrm.attr("flipV"), Some("1") | Some("true"));
            let ang = rot_radians(xfrm.attr("rot")).unwrap_or(0.0);
            let (mut x0, mut y0, mut x1, mut y1) = if bw > 1 && bh > 1 {
                let (lx, rx) = (f64::from(bx), f64::from(bx + bw));
                let (ty, byy) = (f64::from(by), f64::from(by + bh));
                let (sx, ex) = if flip_h { (rx, lx) } else { (lx, rx) };
                let (sy, ey) = if flip_v { (byy, ty) } else { (ty, byy) };
                (sx, sy, ex, ey)
            } else if bw >= bh {
                let y = f64::from(by + bh / 2);
                (f64::from(bx), y, f64::from(bx + bw), y)
            } else {
                let x = f64::from(bx + bw / 2);
                (x, f64::from(by), x, f64::from(by + bh))
            };
            if ang.abs() > 1e-12 {
                let ccx = f64::from(bx) + f64::from(bw) * 0.5;
                let ccy = f64::from(by) + f64::from(bh) * 0.5;
                (x0, y0) = rotate_about(x0, y0, ccx, ccy, ang);
                (x1, y1) = rotate_about(x1, y1, ccx, ccy, ang);
            }
            paint_smartart_line(
                rgb,
                width,
                height,
                x0.round() as i32,
                y0.round() as i32,
                x1.round() as i32,
                y1.round() as i32,
                stroke,
            );
            painted = true;
            continue;
        }
        // custGeom: filled closed paths (clouds, wave bands, connector bands) and
        // stroked open connectors both come from the drawing cache path list.
        if sp_pr.child_by_local("custGeom").is_some() || prst.is_none() {
            let (cust_fill, cust_alpha) = if no_fill {
                (None, 255u8)
            } else {
                smartart_solid_fill(pkg, sp_pr)
            };
            if paint_smartart_cust_geom(
                sp_pr, xfrm, ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy, frame_x, frame_y, frame_w,
                frame_h, dpi, rgb, width, height, cust_fill, cust_alpha, stroke, stroke_px,
            ) {
                painted = true;
                continue;
            }
            if prst.is_none() {
                continue;
            }
        }
        let prst = prst.unwrap_or("roundRect");
        // roundRect corner radius follows its adj (fraction of the shorter side, capped at
        // half); a roundRect without adj keeps the default 16667.
        let round_adj = if prst == "roundRect" {
            Some(smartart_round_rect_adj(geom))
        } else {
            None
        };
        let (text, text_anchor, text_align) = dsp_shape_text_layout(el);
        let font_pt = dsp_run_font_pt(el);
        let font_color = dsp_font_ref_color(pkg, el);
        // Some presets (pie wedges, etc.) place labels in dsp:txXfrm instead of spPr/xfrm.
        let (tbx, tby, tbw, tbh) = el
            .child_by_local("txXfrm")
            .map(|tx| {
                map_dsp_box(
                    tx, ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy, frame_x, frame_y, frame_w,
                    frame_h, dpi,
                )
            })
            .filter(|(_, _, w, h)| *w > 0 && *h > 0)
            .unwrap_or((bx, by, bw, bh));
        let rot = xfrm.attr("rot");
        let label_turn = smartart_label_turn(el, xfrm, bx, by, bw, bh);
        let (fill, alpha) = if no_fill {
            (None, 255u8)
        } else {
            smartart_solid_fill(pkg, sp_pr)
        };
        if let Some(fill) = fill {
            if smartart_paint_preset_fill(
                rgb, width, height, bx, by, bw, bh, prst, geom, fill, alpha, rot, stroke, stroke_px,
            ) {
                if !text.is_empty() {
                    let (lbx, lby, lbw, lbh, pads) =
                        dsp_label_box_and_pads(el, tbx, tby, tbw, tbh, dpi);
                    paint_smartart_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        lbx,
                        lby,
                        lbw,
                        lbh,
                        &text,
                        &fonts,
                        font_color.unwrap_or_else(|| label_contrast_color_alpha(fill, alpha)),
                        &text_anchor,
                        &text_align,
                        label_turn,
                        false,
                        Some(pads),
                        font_pt,
                    );
                }
                painted = true;
                continue;
            }
            let ellipse = prst == "ellipse" || prst == "oval";
            if ellipse && alpha < 255 {
                paint_smartart_ellipse_alpha(
                    rgb, width, height, bx, by, bw, bh, fill, alpha, stroke, stroke_px,
                );
                if !text.is_empty() {
                    let (lbx, lby, lbw, lbh, pads) =
                        dsp_label_box_and_pads(el, tbx, tby, tbw, tbh, dpi);
                    paint_smartart_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        lbx,
                        lby,
                        lbw,
                        lbh,
                        &text,
                        &fonts,
                        font_color.unwrap_or([0x20, 0x20, 0x20]),
                        &text_anchor,
                        &text_align,
                        label_turn,
                        false,
                        Some(pads),
                        font_pt,
                    );
                }
                painted = true;
                continue;
            }
            let square = prst == "rect";
            // Nested Target outer labels use top/left + large bodyPr insets; node_ex always
            // centers text in the shape box and gets covered by later nested shapes.
            let needs_text_layout = text_anchor != "ctr" || text_align != "ctr";
            if needs_text_layout {
                paint_smartart_node_ex(
                    rgb, width, height, dpi, bx, by, bw, bh, fill, alpha, stroke, stroke_px,
                    ellipse, square, "", &fonts, round_adj,
                );
                if !text.is_empty() {
                    let (lbx, lby, lbw, lbh, pads) =
                        dsp_label_box_and_pads(el, tbx, tby, tbw, tbh, dpi);
                    paint_smartart_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        lbx,
                        lby,
                        lbw,
                        lbh,
                        &text,
                        &fonts,
                        font_color.unwrap_or_else(|| label_contrast_color_alpha(fill, alpha)),
                        &text_anchor,
                        &text_align,
                        label_turn,
                        false,
                        Some(pads),
                        font_pt,
                    );
                }
            } else {
                // An off-centre dsp:txXfrm text box (e.g. stacked circles) places the label
                // away from the shape centre; centring it in the shape lets later shapes cover it.
                // Only an off-centre text box moves the label; a concentric inset box keeps
                // the node-centred sizing that already matches.
                let tx_box_off_centre = el.child_by_local("txXfrm").is_some()
                    && (((2 * tbx + tbw) - (2 * bx + bw)).abs() > 4
                        || ((2 * tby + tbh) - (2 * by + bh)).abs() > 4);
                if tx_box_off_centre && !text.is_empty() {
                    paint_smartart_node_ex(
                        rgb, width, height, dpi, bx, by, bw, bh, fill, alpha, stroke, stroke_px,
                        ellipse, square, "", &fonts, round_adj,
                    );
                    let (lbx, lby, lbw, lbh, pads) =
                        dsp_label_box_and_pads(el, tbx, tby, tbw, tbh, dpi);
                    paint_smartart_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        lbx,
                        lby,
                        lbw,
                        lbh,
                        &text,
                        &fonts,
                        font_color.unwrap_or_else(|| label_contrast_color_alpha(fill, alpha)),
                        &text_anchor,
                        &text_align,
                        label_turn,
                        false,
                        Some(pads),
                        font_pt,
                    );
                } else if label_turn.is_some() && !text.is_empty() {
                    // Rotated node label: draw the node, then the label turned with it.
                    paint_smartart_node_ex(
                        rgb, width, height, dpi, bx, by, bw, bh, fill, alpha, stroke, stroke_px,
                        ellipse, square, "", &fonts, round_adj,
                    );
                    paint_smartart_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        tbx,
                        tby,
                        tbw,
                        tbh,
                        &text,
                        &fonts,
                        font_color.unwrap_or_else(|| label_contrast_color_alpha(fill, alpha)),
                        &text_anchor,
                        &text_align,
                        label_turn,
                        true,
                        None,
                        font_pt,
                    );
                } else if font_pt.is_some() && !text.is_empty() {
                    // The drawing cache writes the displayed run size (a:rPr sz). A centred
                    // label on a rect/roundRect/ellipse uses that size instead of the
                    // node-box auto size, which comes out smaller than the cached size.
                    paint_smartart_node_ex(
                        rgb, width, height, dpi, bx, by, bw, bh, fill, alpha, stroke, stroke_px,
                        ellipse, square, "", &fonts, round_adj,
                    );
                    let (lbx, lby, lbw, lbh, pads) =
                        dsp_label_box_and_pads(el, tbx, tby, tbw, tbh, dpi);
                    paint_smartart_label(
                        rgb,
                        width,
                        height,
                        dpi,
                        lbx,
                        lby,
                        lbw,
                        lbh,
                        &text,
                        &fonts,
                        font_color.unwrap_or_else(|| label_contrast_color_alpha(fill, alpha)),
                        &text_anchor,
                        &text_align,
                        None,
                        false,
                        Some(pads),
                        font_pt,
                    );
                } else {
                    paint_smartart_node_ex(
                        rgb, width, height, dpi, bx, by, bw, bh, fill, alpha, stroke, stroke_px,
                        ellipse, square, &text, &fonts, round_adj,
                    );
                }
            }
            painted = true;
        } else if stroke_px > 0
            && smartart_paint_preset_fill(
                rgb, width, height, bx, by, bw, bh, prst, geom, stroke, 0, rot, stroke, stroke_px,
            )
        {
            // alpha=0 fill: outline only for stroked presets without solid fill
            if !text.is_empty() {
                let (lbx, lby, lbw, lbh, pads) =
                    dsp_label_box_and_pads(el, tbx, tby, tbw, tbh, dpi);
                paint_smartart_label(
                    rgb,
                    width,
                    height,
                    dpi,
                    lbx,
                    lby,
                    lbw,
                    lbh,
                    &text,
                    &fonts,
                    font_color.unwrap_or([0x20, 0x20, 0x20]),
                    &text_anchor,
                    &text_align,
                    label_turn,
                    false,
                    Some(pads),
                    font_pt,
                );
            }
            painted = true;
        } else if !text.is_empty() {
            deferred_labels.push(SmartArtDeferredLabel {
                bx: tbx,
                by: tby,
                bw: tbw,
                bh: tbh,
                text,
                anchor: text_anchor,
                align: text_align,
                turn: label_turn,
                insets: dsp_body_insets(el, dpi),
                color: dsp_font_ref_color(pkg, el).unwrap_or([0x20, 0x20, 0x20]),
                font_pt: dsp_run_font_pt(el),
            });
            painted = true;
        }
    }
    for label in &deferred_labels {
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            label.bx,
            label.by,
            label.bw,
            label.bh,
            &label.text,
            &fonts,
            label.color,
            &label.anchor,
            &label.align,
            label.turn,
            false,
            Some(label.insets),
            label.font_pt,
        );
    }
    painted
}

struct SmartArtDeferredLabel {
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: String,
    anchor: String,
    align: String,
    turn: Option<SmartArtLabelTurn>,
    insets: [i32; 4],
    color: [u8; 3],
    font_pt: Option<f64>,
}

fn paint_smartart_cust_geom(
    sp_pr: &Element,
    xfrm: &Element,
    ch_off_x: i64,
    ch_off_y: i64,
    ch_ext_cx: i64,
    ch_ext_cy: i64,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    fill: Option<[u8; 3]>,
    alpha: u8,
    stroke: [u8; 3],
    stroke_px: i32,
) -> bool {
    let (bx, by, bw, bh) = map_dsp_box(
        xfrm, ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy, frame_x, frame_y, frame_w, frame_h, dpi,
    );
    if bw <= 0 || bh <= 0 {
        return false;
    }

    // Filled custGeom (clouds, wave bands, connector bands): path@w/h space via
    // cust_geom_layers, then fill the closed rings.
    if fill.is_some() && alpha > 0 {
        if let Ok(Some(layers)) =
            super::geom_path::cust_geom_layers(sp_pr, f64::from(bw), f64::from(bh))
        {
            let ang = rot_radians(xfrm.attr("rot")).unwrap_or(0.0);
            let rcx = f64::from(bx) + f64::from(bw) * 0.5;
            let rcy = f64::from(by) + f64::from(bh) * 0.5;
            let map_pts = |local: Vec<(f64, f64)>| -> Vec<(f64, f64)> {
                local
                    .into_iter()
                    .map(|(x, y)| {
                        let wx = f64::from(bx) + x;
                        let wy = f64::from(by) + y;
                        if ang.abs() < 1e-12 {
                            (wx, wy)
                        } else {
                            rotate_about(wx, wy, rcx, rcy, ang)
                        }
                    })
                    .collect()
            };
            let mut rings: Vec<Vec<(f64, f64)>> = Vec::new();
            for layer in &layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                for ring in &layer.rings {
                    let mapped = map_pts(ring.clone());
                    if mapped.len() >= 3 {
                        rings.push(mapped);
                    }
                }
            }
            if rings.iter().any(|r| r.len() >= 3) {
                if let Some(color) = fill {
                    fill_rings_rgba(rgb, width, height, &rings, color, alpha);
                }
                if stroke_px > 0 {
                    stroke_smartart_rings(rgb, width, height, &rings, stroke);
                }
                return true;
            }
        }
    }

    // Open connectors (org chart lines, etc.): path points are in shape-ext EMU
    // space and often omit path@w/h. Keep the prior stroke mapping so right-angle
    // connectors stay on the shape box.
    if stroke_px <= 0 {
        return false;
    }
    paint_smartart_cust_strokes(
        sp_pr, xfrm, ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy, frame_x, frame_y, frame_w, frame_h,
        dpi, rgb, width, height, stroke,
    )
}

fn paint_smartart_cust_strokes(
    sp_pr: &Element,
    xfrm: &Element,
    ch_off_x: i64,
    ch_off_y: i64,
    ch_ext_cx: i64,
    ch_ext_cy: i64,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    color: [u8; 3],
) -> bool {
    let Some(cust) = sp_pr.child_by_local("custGeom") else {
        return false;
    };
    let Some(path_lst) = cust.child_by_local("pathLst") else {
        return false;
    };
    let ext = xfrm.child_by_local("ext");
    let cx = attr_i64(ext, "cx").unwrap_or(0).max(1);
    let cy = attr_i64(ext, "cy").unwrap_or(0).max(1);
    let (bx, by, bw, bh) = map_dsp_box(
        xfrm, ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy, frame_x, frame_y, frame_w, frame_h, dpi,
    );
    if bw <= 0 || bh <= 0 {
        return false;
    }
    let sx = f64::from(bw) / cx as f64;
    let sy = f64::from(bh) / cy as f64;
    let ang = rot_radians(xfrm.attr("rot")).unwrap_or(0.0);
    let rcx = f64::from(bx) + f64::from(bw) * 0.5;
    let rcy = f64::from(by) + f64::from(bh) * 0.5;
    let map_xy = |x: f64, y: f64| -> (i32, i32) {
        let wx = f64::from(bx) + x * sx;
        let wy = f64::from(by) + y * sy;
        let (wx, wy) = if ang.abs() < 1e-12 {
            (wx, wy)
        } else {
            rotate_about(wx, wy, rcx, rcy, ang)
        };
        (wx.round() as i32, wy.round() as i32)
    };
    let mut painted = false;
    let mut last_seg: Option<((i32, i32), (i32, i32))> = None;
    for path in path_lst.element_children() {
        if path.local_name() != "path" {
            continue;
        }
        let mut cur_local: Option<(f64, f64)> = None;
        let mut cur_px: Option<(i32, i32)> = None;
        for cmd in path.element_children() {
            match cmd.local_name() {
                "moveTo" => {
                    let Some(pt) = cmd.child_by_local("pt") else {
                        continue;
                    };
                    let x = attr_f64(Some(pt), "x").unwrap_or(0.0);
                    let y = attr_f64(Some(pt), "y").unwrap_or(0.0);
                    cur_local = Some((x, y));
                    cur_px = Some(map_xy(x, y));
                }
                "lnTo" => {
                    let Some(pt) = cmd.child_by_local("pt") else {
                        continue;
                    };
                    let x = attr_f64(Some(pt), "x").unwrap_or(0.0);
                    let y = attr_f64(Some(pt), "y").unwrap_or(0.0);
                    let (x1, y1) = map_xy(x, y);
                    if let Some((x0, y0)) = cur_px {
                        paint_smartart_line(rgb, width, height, x0, y0, x1, y1, color);
                        last_seg = Some(((x0, y0), (x1, y1)));
                        painted = true;
                    }
                    cur_local = Some((x, y));
                    cur_px = Some((x1, y1));
                }
                "arcTo" => {
                    let wr = cmd
                        .attr("wR")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0);
                    let hr = cmd
                        .attr("hR")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0);
                    let st = cmd
                        .attr("stAng")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0);
                    let sw = cmd
                        .attr("swAng")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0);
                    let Some((sx0, sy0)) = cur_local else {
                        continue;
                    };
                    let mut local_pts = vec![(sx0, sy0)];
                    smartart_append_arc(&mut local_pts, wr, hr, st, sw);
                    let mut prev = cur_px;
                    for &(lx, ly) in local_pts.iter().skip(1) {
                        let (x1, y1) = map_xy(lx, ly);
                        if let Some((x0, y0)) = prev {
                            paint_smartart_line(rgb, width, height, x0, y0, x1, y1, color);
                            last_seg = Some(((x0, y0), (x1, y1)));
                            painted = true;
                        }
                        prev = Some((x1, y1));
                    }
                    if let Some(&(lx, ly)) = local_pts.last() {
                        cur_local = Some((lx, ly));
                        cur_px = prev;
                    }
                }
                "cubicBezTo" | "quadBezTo" => {
                    let pts: Vec<(f64, f64)> = cmd
                        .element_children()
                        .filter(|el| el.local_name() == "pt")
                        .filter_map(|pt| Some((attr_f64(Some(pt), "x")?, attr_f64(Some(pt), "y")?)))
                        .collect();
                    if let Some((mut x0, mut y0)) = cur_px {
                        for &(x, y) in &pts {
                            let (x1, y1) = map_xy(x, y);
                            paint_smartart_line(rgb, width, height, x0, y0, x1, y1, color);
                            last_seg = Some(((x0, y0), (x1, y1)));
                            x0 = x1;
                            y0 = y1;
                            painted = true;
                            cur_local = Some((x, y));
                        }
                        cur_px = Some((x0, y0));
                    }
                }
                "close" => {}
                _ => {}
            }
        }
    }
    if painted {
        if let Some(ln) = sp_pr.child_by_local("ln") {
            let arrow = ln.child_by_local("tailEnd").and_then(|e| e.attr("type")) == Some("arrow")
                || ln.child_by_local("headEnd").and_then(|e| e.attr("type")) == Some("arrow");
            if arrow {
                if let Some(((x0, y0), (x1, y1))) = last_seg {
                    paint_smartart_line_arrow_head(rgb, width, height, x0, y0, x1, y1, color);
                }
            }
        }
    }
    painted
}

fn attr_f64(el: Option<&Element>, name: &str) -> Option<f64> {
    el.and_then(|e| e.attr(name))?.parse().ok()
}

fn smartart_emu_rad(ang: f64) -> f64 {
    ang * std::f64::consts::PI / 10_800_000.0
}

fn smartart_ellipse_offset(rx: f64, ry: f64, ang: f64) -> (f64, f64) {
    if rx.abs() < 1e-12 && ry.abs() < 1e-12 {
        return (0.0, 0.0);
    }
    let (s, c) = smartart_emu_rad(ang).sin_cos();
    let wt = rx * s;
    let ht = ry * c;
    let hyp = (ht * ht + wt * wt).sqrt();
    if hyp < 1e-12 {
        (0.0, 0.0)
    } else {
        (rx * ht / hyp, ry * wt / hyp)
    }
}

fn smartart_append_arc(pts: &mut Vec<(f64, f64)>, rx: f64, ry: f64, st: f64, sw: f64) {
    let Some(&(sx, sy)) = pts.last() else {
        return;
    };
    if rx.abs() < 1e-9 && ry.abs() < 1e-9 {
        return;
    }
    let (dx, dy) = smartart_ellipse_offset(rx, ry, st);
    let cx = sx - dx;
    let cy = sy - dy;
    let r = rx.abs().max(ry.abs()).max(1.0);
    let len = r * smartart_emu_rad(sw).abs();
    let n = (len / 1.25).ceil().clamp(8.0, 128.0) as usize;
    for i in 1..=n {
        let a = st + sw * (i as f64) / (n as f64);
        let (ox, oy) = smartart_ellipse_offset(rx, ry, a);
        pts.push((cx + ox, cy + oy));
    }
}

fn paint_smartart_line_arrow_head(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
) {
    let dx = f64::from(x1 - x0);
    let dy = f64::from(y1 - y0);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let tip = (x1, y1);
    let back = 10.0_f64;
    let half = 5.0_f64;
    let bx = f64::from(x1) - ux * back;
    let by = f64::from(y1) - uy * back;
    let l = (
        (bx + px * half).round() as i32,
        (by + py * half).round() as i32,
    );
    let r = (
        (bx - px * half).round() as i32,
        (by - py * half).round() as i32,
    );
    paint_smartart_line(rgb, width, height, tip.0, tip.1, l.0, l.1, color);
    paint_smartart_line(rgb, width, height, tip.0, tip.1, r.0, r.1, color);
    paint_smartart_line(rgb, width, height, l.0, l.1, r.0, r.1, color);
}


fn gradient_stop_key(gs: &Element) -> String {
    let mut key = String::new();
    for c in gs.element_children() {
        key.push_str(c.local_name());
        key.push('=');
        key.push_str(c.attr("val").unwrap_or(""));
        for m in c.element_children() {
            key.push(';');
            key.push_str(m.local_name());
            key.push('=');
            key.push_str(m.attr("val").unwrap_or(""));
        }
        key.push('|');
    }
    key
}

/// First gradient stop when every stop has the same color and modifiers.
fn flat_gradient_stop(sp_pr: &Element) -> Option<&Element> {
    let lst = sp_pr
        .child_by_local("gradFill")?
        .child_by_local("gsLst")?;
    let stops: Vec<&Element> = lst
        .element_children()
        .filter(|c| c.local_name() == "gs")
        .collect();
    let first = *stops.first()?;
    let key = gradient_stop_key(first);
    if key.is_empty() {
        return None;
    }
    if stops.iter().all(|s| gradient_stop_key(s) == key) {
        Some(first)
    } else {
        None
    }
}

fn smartart_solid_fill(pkg: &Package, sp_pr: &Element) -> (Option<[u8; 3]>, u8) {
    let Some(solid) = sp_pr.child_by_local("solidFill") else {
        // Only a gradient whose stops are all the same color (same modifiers,
        // including alpha) is a flat fill of that stop. Stops that differ stay
        // on the existing fallback instead of picking the first stop.
        if let Some(stop) = flat_gradient_stop(sp_pr) {
            if let Some(color) = solid_or_scheme(pkg, stop) {
                let alpha = stop
                    .element_children()
                    .find(|c| matches!(c.local_name(), "schemeClr" | "srgbClr"))
                    .and_then(|c| c.element_children().find(|m| m.local_name() == "alpha"))
                    .and_then(|m| m.attr("val"))
                    .and_then(|v| v.parse::<i64>().ok())
                    .map(|v| ((v.clamp(0, 100_000) as f64) * 255.0 / 100_000.0).round() as u8)
                    .unwrap_or(255);
                return (Some(color), alpha);
            }
        }
        return (theme_accent1(pkg).or(Some([0x4F, 0x81, 0xBD])), 255);
    };
    // solid_or_scheme already applies tint/shade on the scheme or sRGB color.
    let alpha = scheme_alpha(solid).unwrap_or(255);
    let color = solid_or_scheme(pkg, solid)
        .or_else(|| theme_accent1(pkg))
        .unwrap_or([0x4F, 0x81, 0xBD]);
    (Some(color), alpha)
}

fn scheme_alpha(solid: &Element) -> Option<u8> {
    let clr = solid
        .child_by_local("schemeClr")
        .or_else(|| solid.child_by_local("srgbClr"))?;
    let raw = clr
        .element_children()
        .find(|c| c.local_name() == "alpha")?
        .attr("val")?;
    let v: i64 = raw.parse().ok()?;
    Some(((v.clamp(0, 100_000) as f64) * 255.0 / 100_000.0).round() as u8)
}

fn scheme_tint(solid: &Element) -> Option<i64> {
    let clr = solid.child_by_local("schemeClr")?;
    let raw = clr
        .element_children()
        .find(|c| c.local_name() == "tint")?
        .attr("val")?;
    raw.parse().ok()
}

fn apply_tint(color: [u8; 3], tint: i64) -> [u8; 3] {
    // Same IEC 61966-2-1 linear sRGB tint used by ordinary shape fills.
    let t = (tint.clamp(0, 100_000) as f64) / 100_000.0;
    dml_tint(color, t)
}

fn scheme_shade(solid: &Element) -> Option<i64> {
    let clr = solid
        .child_by_local("schemeClr")
        .or_else(|| solid.child_by_local("srgbClr"))?;
    let raw = clr
        .element_children()
        .find(|c| c.local_name() == "shade")?
        .attr("val")?;
    raw.parse().ok()
}

fn apply_shade(color: [u8; 3], shade: i64) -> [u8; 3] {
    let s = (shade.clamp(0, 100_000) as f64) / 100_000.0;
    dml_shade(color, s)
}

fn label_contrast_color(fill: [u8; 3]) -> [u8; 3] {
    label_contrast_color_alpha(fill, 255)
}

/// Pick dark or white label ink for a fill. When the fill is translucent,
/// composite it over black first so accent overlays on picture content
/// (cache often omits fontRef schemeClr) still choose white ink.
fn label_contrast_color_alpha(fill: [u8; 3], alpha: u8) -> [u8; 3] {
    let bg = if alpha == 255 {
        fill
    } else {
        let a = f64::from(alpha) / 255.0;
        [
            (f64::from(fill[0]) * a).round() as u8,
            (f64::from(fill[1]) * a).round() as u8,
            (f64::from(fill[2]) * a).round() as u8,
        ]
    };
    let lum =
        (u32::from(bg[0]) * 299 + u32::from(bg[1]) * 587 + u32::from(bg[2]) * 114) / 1000;
    if lum >= 160 {
        [0x20, 0x20, 0x20]
    } else {
        [255, 255, 255]
    }
}

/// Net rotation of a cached SmartArt label: shape rotation plus the text
/// box rotation. Layouts that keep labels upright store a text box rotation
/// that cancels the shape rotation, so only a non-zero sum turns the label.
#[derive(Clone, Copy)]
struct SmartArtLabelTurn {
    shape_deg: f64,
    net_deg: f64,
    shape_cx: f64,
    shape_cy: f64,
}

fn dsp_xfrm_rot_deg(xfrm: &Element) -> f64 {
    xfrm.attr("rot")
        .and_then(|s| s.parse::<f64>().ok())
        .map(|v| v / 60_000.0)
        .unwrap_or(0.0)
}

fn smartart_label_turn(
    el: &Element,
    xfrm: &Element,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
) -> Option<SmartArtLabelTurn> {
    let shape_deg = dsp_xfrm_rot_deg(xfrm);
    let tx_deg = el
        .child_by_local("txXfrm")
        .map(dsp_xfrm_rot_deg)
        .unwrap_or(0.0);
    let mut net = (shape_deg + tx_deg).rem_euclid(360.0);
    if net > 180.0 {
        net -= 360.0;
    }
    if net.abs() < 0.5 {
        return None;
    }
    Some(SmartArtLabelTurn {
        shape_deg,
        net_deg: net,
        shape_cx: f64::from(bx) + f64::from(bw) * 0.5,
        shape_cy: f64::from(by) + f64::from(bh) * 0.5,
    })
}

fn smartart_rotate_cw(x: f64, y: f64, cx: f64, cy: f64, deg: f64) -> (f64, f64) {
    let (sn, cs) = deg.to_radians().sin_cos();
    let dx = x - cx;
    let dy = y - cy;
    (cx + dx * cs - dy * sn, cy + dx * sn + dy * cs)
}

/// Draws the label upright into a scratch buffer, then turns it by the net
/// angle. The text box itself turns with the shape around the shape centre.
#[allow(clippy::too_many_arguments)]
fn paint_smartart_label_turned(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &MinorFonts,
    color: [u8; 3],
    anchor: &str,
    align: &str,
    turn: SmartArtLabelTurn,
    node_sizing: bool,
    insets: Option<[i32; 4]>,
    font_pt: Option<f64>,
) {
    if text.is_empty() || bw <= 0 || bh <= 0 {
        return;
    }
    let paras = split_smartart_label_paras(text);
    if paras.is_empty() {
        return;
    }
    let lum = u16::from(color[0]) + u16::from(color[1]) + u16::from(color[2]);
    let key: [u8; 3] = if lum > 500 {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    };
    let tw = bw as usize;
    let th = bh as usize;
    let mut tmp = vec![0u8; tw * th * 3];
    for px in tmp.chunks_exact_mut(3) {
        px.copy_from_slice(&key);
    }
    let (pad, mut pt, label_align) = if node_sizing {
        let pad = ((bh.min(bw) as f64) * 0.28).round() as i32;
        let align = if paras.iter().any(|(b, _, _, _)| !b.is_empty()) {
            "l"
        } else {
            "ctr"
        };
        (pad.max(2), font_pt.unwrap_or(65.0_f64), align.to_string())
    } else {
        let pad = ((bh.min(bw) as f64) * 0.12).round() as i32;
        (pad.max(2), font_pt.unwrap_or(28.0_f64), align.to_string())
    };
    let inner_w = (bw - pad * 2).max(1);
    let inner_h = (bh - pad * 2).max(1);
    let lines = loop {
        let built = build_smartart_text_lines(&paras, pt, dpi, fonts, color, &label_align);
        let max_w = built
            .iter()
            .map(|line| piece_width(line, &line.text, None))
            .fold(0.0_f64, f64::max);
        let total_h = built.iter().map(line_em).sum::<f64>();
        if (max_w <= f64::from(inner_w) && total_h <= f64::from(inner_h)) || pt <= 8.0 {
            break built;
        }
        pt -= 1.0;
    };
    let v_anchor = if node_sizing {
        "ctr"
    } else {
        match anchor {
            "ctr" | "just" | "dist" => "ctr",
            "b" => "b",
            _ => "t",
        }
    };
    let (pl, pt_, pr, pb) = match insets {
        // Text-only labels: bodyPr insets bound the text rectangle.
        Some([l, t, r, b]) => (l, t, r, b),
        None => (pad, pad, pad, pad),
    };
    paint_text_block(
        &lines,
        pl,
        pt_,
        bw - pr,
        bh - pb,
        v_anchor,
        false,
        &mut tmp,
        bw as u32,
        bh as u32,
        false,
    );
    let coverage = |x: i32, y: i32| -> f64 {
        if x < 0 || y < 0 || x >= bw || y >= bh {
            return 0.0;
        }
        let i = (y as usize * tw + x as usize) * 3;
        let mut num = 0.0;
        let mut den = 0.0;
        for k in 0..3 {
            num += (f64::from(tmp[i + k]) - f64::from(key[k])).abs();
            den += (f64::from(color[k]) - f64::from(key[k])).abs();
        }
        if den <= 0.0 {
            0.0
        } else {
            (num / den).min(1.0)
        }
    };
    let tcx = f64::from(bx) + f64::from(bw) * 0.5;
    let tcy = f64::from(by) + f64::from(bh) * 0.5;
    let (dcx, dcy) = smartart_rotate_cw(tcx, tcy, turn.shape_cx, turn.shape_cy, turn.shape_deg);
    let hw = f64::from(bw) * 0.5;
    let hh = f64::from(bh) * 0.5;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (sx, sy) in [(-hw, -hh), (hw, -hh), (-hw, hh), (hw, hh)] {
        let (rx, ry) = smartart_rotate_cw(dcx + sx, dcy + sy, dcx, dcy, turn.net_deg);
        min_x = min_x.min(rx);
        min_y = min_y.min(ry);
        max_x = max_x.max(rx);
        max_y = max_y.max(ry);
    }
    let x0 = (min_x.floor() as i32 - 1).max(0);
    let y0 = (min_y.floor() as i32 - 1).max(0);
    let x1 = (max_x.ceil() as i32 + 1).min(width as i32 - 1);
    let y1 = (max_y.ceil() as i32 + 1).min(height as i32 - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (ux, uy) = smartart_rotate_cw(
                f64::from(x) + 0.5,
                f64::from(y) + 0.5,
                dcx,
                dcy,
                -turn.net_deg,
            );
            let fx = ux - tcx + hw - 0.5;
            let fy = uy - tcy + hh - 0.5;
            let ix = fx.floor();
            let iy = fy.floor();
            let ax = fx - ix;
            let ay = fy - iy;
            let (ix, iy) = (ix as i32, iy as i32);
            let cov = coverage(ix, iy) * (1.0 - ax) * (1.0 - ay)
                + coverage(ix + 1, iy) * ax * (1.0 - ay)
                + coverage(ix, iy + 1) * (1.0 - ax) * ay
                + coverage(ix + 1, iy + 1) * ax * ay;
            if cov > 0.004 {
                blend(rgb, width, height, x, y, color, (cov * 255.0).round() as u8);
            }
        }
    }
}

fn paint_smartart_label(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &MinorFonts,
    color: [u8; 3],
    anchor: &str,
    align: &str,
    turn: Option<SmartArtLabelTurn>,
    node_sizing: bool,
    insets: Option<[i32; 4]>,
    font_pt: Option<f64>,
) {
    paint_smartart_label_sized(
        rgb, width, height, dpi, bx, by, bw, bh, text, fonts, color, anchor, align, turn,
        node_sizing, insets, font_pt, true,
    );
}

/// `shrink_unwrapped` 为真时，段落宽于文字框就继续缩小字号。
/// 为假时保持给定字号，长段按可用宽度换行。
#[allow(clippy::too_many_arguments)]
fn paint_smartart_label_sized(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &MinorFonts,
    color: [u8; 3],
    anchor: &str,
    align: &str,
    turn: Option<SmartArtLabelTurn>,
    node_sizing: bool,
    insets: Option<[i32; 4]>,
    font_pt: Option<f64>,
    shrink_unwrapped: bool,
) {
    if text.is_empty() || bw <= 0 || bh <= 0 {
        return;
    }
    if let Some(turn) = turn {
        paint_smartart_label_turned(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            bw,
            bh,
            text,
            fonts,
            color,
            anchor,
            align,
            turn,
            node_sizing,
            insets,
            font_pt,
        );
        return;
    }
    let paras = split_smartart_label_paras(text);
    if paras.is_empty() {
        return;
    }
    let pad = ((bh.min(bw) as f64) * 0.12).round() as i32;
    let pad = pad.max(2);
    let (pl, pt_ins, pr, pb) = match insets {
        Some([l, t, r, b]) => (l, t, r, b),
        None => (pad, pad, pad, pad),
    };
    let inner_w = (bw - pl - pr).max(1);
    let inner_h = (bh - pt_ins - pb).max(1);
    let mut pt = font_pt.unwrap_or(28.0_f64);
    let lines = loop {
        let built = build_smartart_text_lines(&paras, pt, dpi, fonts, color, align);
        let max_w = built
            .iter()
            .map(|line| piece_width(line, &line.text, None))
            .fold(0.0_f64, f64::max);
        let total_h = built.iter().map(line_em).sum::<f64>();
        let width_ok = !shrink_unwrapped || max_w <= f64::from(inner_w);
        if (width_ok && total_h <= f64::from(inner_h)) || pt <= 8.0 {
            break built;
        }
        pt -= 1.0;
    };
    let v_anchor = match anchor {
        "ctr" | "just" | "dist" => "ctr",
        "b" => "b",
        _ => "t",
    };
    paint_text_block(
        &lines,
        bx + pl,
        by + pt_ins,
        bx + bw - pr,
        by + bh - pb,
        v_anchor,
        false,
        rgb,
        width,
        height,
        false,
    );
}

/// Marks a paragraph marL,indent (EMU) at the start of its extracted text.
const PARA_INDENT_MARK: char = '\u{2063}';

/// Explicit paragraph marL and indent in EMU; None when neither is written.
fn paragraph_indent_emu(p: &Element) -> Option<(i64, i64)> {
    let p_pr = p.child_by_local("pPr")?;
    let mar = attr_i64(Some(p_pr), "marL");
    let ind = attr_i64(Some(p_pr), "indent");
    if mar.is_none() && ind.is_none() {
        return None;
    }
    Some((mar.unwrap_or(0), ind.unwrap_or(0)))
}

fn split_para_indent_mark(raw: &str) -> (Option<(i64, i64)>, &str) {
    let Some(rest) = raw.strip_prefix(PARA_INDENT_MARK) else {
        return (None, raw);
    };
    let Some(end) = rest.find(PARA_INDENT_MARK) else {
        return (None, raw);
    };
    let (spec, tail) = rest.split_at(end);
    let tail = &tail[PARA_INDENT_MARK.len_utf8()..];
    let parsed = spec.split_once(',').and_then(|(a, b)| {
        Some((a.trim().parse::<i64>().ok()?, b.trim().parse::<i64>().ok()?))
    });
    (parsed, tail)
}

fn split_smartart_label_paras(text: &str) -> Vec<(String, String, Option<(i64, i64)>, bool)> {
    text.split('\n')
        .filter_map(|raw| {
            let raw = raw.trim_end_matches('\r');
            if raw.is_empty() {
                return None;
            }
            let (indent, raw) = split_para_indent_mark(raw);
            let bold = raw.starts_with(PARA_BOLD_MARK);
            let raw = if bold {
                &raw[PARA_BOLD_MARK.len_utf8()..]
            } else {
                raw
            };
            let mut chars = raw.chars();
            let first = chars.next();
            if first == Some('\u{2022}') {
                let rest = chars.as_str().trim_start();
                if rest.is_empty() {
                    return None;
                }
                Some(("\u{2022}".to_string(), rest.to_string(), indent, bold))
            } else {
                Some((String::new(), raw.to_string(), indent, bold))
            }
        })
        .collect()
}

fn build_smartart_text_lines(
    paras: &[(String, String, Option<(i64, i64)>, bool)],
    pt: f64,
    dpi: RenderDpi,
    fonts: &MinorFonts,
    color: [u8; 3],
    align: &str,
) -> Vec<TextLine> {
    let bullet_indent = dpi.pt_to_px_font(pt) * 1.15;
    paras
        .iter()
        .map(|(bullet, body, indent, bold)| {
            let has_bullet = !bullet.is_empty();
            let mut line = smartart_text_line(body, pt, dpi, fonts);
            line.bold = *bold;
            line.color = color;
            if let Some((mar, ind)) = indent {
                // Paragraph marL/indent are absolute lengths, independent of font size.
                let margin_left = emu_f(*mar, dpi).max(0.0);
                let mut first_indent = emu_f(*ind, dpi);
                if first_indent < -margin_left {
                    first_indent = -margin_left;
                }
                line.margin_left = margin_left;
                if has_bullet {
                    line.align = "l".to_string();
                    if first_indent < 0.0 {
                        line.hang_bullet = bullet.clone();
                        line.first_indent = first_indent;
                    } else {
                        line.text = format!("{bullet} {body}");
                        line.first_indent = first_indent;
                    }
                } else {
                    line.align = align.to_string();
                    line.first_indent = first_indent;
                }
            } else if has_bullet {
                line.align = "l".to_string();
                line.hang_bullet = bullet.clone();
                line.margin_left = bullet_indent;
                line.first_indent = -bullet_indent;
            } else {
                line.align = align.to_string();
            }
            line
        })
        .collect()
}

/// First run sz in the shape text body, in points (DrawingML stores hundredths of a point).
fn dsp_run_font_pt(sp: &Element) -> Option<f64> {
    let tx = sp.child_by_local("txBody")?;
    for p in tx.element_children() {
        if p.local_name() != "p" {
            continue;
        }
        for child in p.element_children() {
            let r_pr = match child.local_name() {
                "rPr" => Some(child),
                "r" => child.child_by_local("rPr"),
                _ => None,
            };
            if let Some(sz) = r_pr.and_then(|el| attr_i64(Some(el), "sz")) {
                if sz > 0 {
                    return Some((sz as f64) / 100.0);
                }
            }
        }
    }
    None
}

/// Label color from dsp:style / a:fontRef scheme or sRGB; absent when the ref has no color.
fn dsp_font_ref_color(pkg: &Package, sp: &Element) -> Option<[u8; 3]> {
    let font_ref = sp.child_by_local("style")?.child_by_local("fontRef")?;
    if let Some(scheme) = font_ref.child_by_local("schemeClr") {
        let name = scheme.attr("val")?;
        return theme_scheme(pkg, name).or(match name {
            "lt1" | "bg1" => Some([255, 255, 255]),
            "dk1" | "tx1" => Some([0x20, 0x20, 0x20]),
            _ => None,
        });
    }
    if let Some(srgb) = font_ref.child_by_local("srgbClr") {
        let hex = srgb.attr("val")?;
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some([r, g, b]);
        }
    }
    None
}

/// bodyPr insets (left, top, right, bottom) in pixels; absent attributes are 0.
fn dsp_body_insets(sp: &Element, dpi: RenderDpi) -> [i32; 4] {
    let bp = sp
        .child_by_local("txBody")
        .and_then(|tx| tx.child_by_local("bodyPr"));
    let get = |name: &str| {
        bp.and_then(|bp| attr_i64(Some(bp), name))
            .map(|emu| emu_px(emu, dpi))
            .unwrap_or(0)
            .max(0)
    };
    [get("lIns"), get("tIns"), get("rIns"), get("bIns")]
}


/// Label box + pad for dsp-cached SmartArt text.
/// A distinct txXfrm already places the text frame — do not apply bodyPr again
/// and do not add the proportional fallback pad. When the text box matches the
/// shape box, shrink by bodyPr and still suppress the proportional pad so
/// anchor/bodyPr control placement.
fn dsp_label_box_and_pads(
    el: &Element,
    tbx: i32,
    tby: i32,
    tbw: i32,
    tbh: i32,
    dpi: RenderDpi,
) -> (i32, i32, i32, i32, [i32; 4]) {
    // Text frame is txXfrm when present, else the shape box. Apply bodyPr once
    // inside that frame and return zero paint-pads so the proportional 12%
    // fallback does not push labels down a second time.
    let (x, y, w, h) = dsp_text_box_with_insets(el, tbx, tby, tbw, tbh, dpi);
    (x, y, w, h, [0, 0, 0, 0])
}

fn dsp_text_box_with_insets(
    sp: &Element,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    dpi: RenderDpi,
) -> (i32, i32, i32, i32) {
    let Some(tx) = sp.child_by_local("txBody") else {
        return (bx, by, bw, bh);
    };
    let Some(bp) = tx.child_by_local("bodyPr") else {
        return (bx, by, bw, bh);
    };
    let l = attr_i64(Some(bp), "lIns")
        .map(|emu| emu_px(emu, dpi))
        .unwrap_or(0)
        .max(0);
    let t = attr_i64(Some(bp), "tIns")
        .map(|emu| emu_px(emu, dpi))
        .unwrap_or(0)
        .max(0);
    let r = attr_i64(Some(bp), "rIns")
        .map(|emu| emu_px(emu, dpi))
        .unwrap_or(0)
        .max(0);
    let b = attr_i64(Some(bp), "bIns")
        .map(|emu| emu_px(emu, dpi))
        .unwrap_or(0)
        .max(0);
    let nw = (bw - l - r).max(1);
    let nh = (bh - t - b).max(1);
    (bx + l, by + t, nw, nh)
}

fn dsp_shape_text_layout(sp: &Element) -> (String, String, String) {
    let text = dsp_shape_text(sp);
    let Some(tx) = sp.child_by_local("txBody") else {
        return (text, "ctr".to_string(), "ctr".to_string());
    };
    let anchor = tx
        .child_by_local("bodyPr")
        .and_then(|el| el.attr("anchor"))
        .unwrap_or("ctr")
        .to_string();
    let align = tx
        .element_children()
        .find(|el| el.local_name() == "p")
        .and_then(|p| p.child_by_local("pPr"))
        .and_then(|el| el.attr("algn"))
        .unwrap_or("ctr")
        .to_string();
    (text, anchor, align)
}

fn paint_smartart_ellipse_alpha(
    rgb: &mut [u8],
    width: u32,
    _height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: [u8; 3],
    alpha: u8,
    stroke: [u8; 3],
    stroke_px: i32,
) {
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let rx = f64::from(w) * 0.5;
    let ry = f64::from(h) * 0.5;
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let inner_rx = (rx - f64::from(stroke_px.max(0))).max(0.0);
    let inner_ry = (ry - f64::from(stroke_px.max(0))).max(0.0);
    for py in y..y + h {
        for px in x..x + w {
            let dx = (f64::from(px) + 0.5 - cx) / rx;
            let dy = (f64::from(py) + 0.5 - cy) / ry;
            if dx * dx + dy * dy > 1.0 {
                continue;
            }
            let idx = ((py as u32 * width + px as u32) * 3) as usize;
            if idx + 2 >= rgb.len() {
                continue;
            }
            let inside = if inner_rx > 0.0 && inner_ry > 0.0 {
                let idx2 = (f64::from(px) + 0.5 - cx) / inner_rx;
                let idy2 = (f64::from(py) + 0.5 - cy) / inner_ry;
                idx2 * idx2 + idy2 * idy2 <= 1.0
            } else {
                false
            };
            let color = if inside { fill } else { stroke };
            let a = if inside { alpha } else { 255u8 };
            let inv = 255u16.saturating_sub(a as u16);
            rgb[idx] = ((rgb[idx] as u16 * inv + color[0] as u16 * a as u16) / 255) as u8;
            rgb[idx + 1] = ((rgb[idx + 1] as u16 * inv + color[1] as u16 * a as u16) / 255) as u8;
            rgb[idx + 2] = ((rgb[idx + 2] as u16 * inv + color[2] as u16 * a as u16) / 255) as u8;
        }
    }
}

fn smartart_paint_preset_fill(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    prst: &str,
    geom: Option<&Element>,
    fill: [u8; 3],
    alpha: u8,
    rot: Option<&str>,
    stroke: [u8; 3],
    stroke_px: i32,
) -> bool {
    if bw <= 0 || bh <= 0 {
        return false;
    }
    let ang = rot_radians(rot).unwrap_or(0.0);
    let cx = f64::from(bx) + f64::from(bw) * 0.5;
    let cy = f64::from(by) + f64::from(bh) * 0.5;
    let map_ring = |ring: Vec<(f64, f64)>| -> Vec<(f64, f64)> {
        ring.into_iter()
            .map(|(x, y)| {
                let wx = x + f64::from(bx);
                let wy = y + f64::from(by);
                if ang.abs() < 1e-12 {
                    (wx, wy)
                } else {
                    rotate_about(wx, wy, cx, cy, ang)
                }
            })
            .collect()
    };
    // Axis-aligned rect/ellipse/roundRect keep the fast fill path unless rotated.
    if matches!(prst, "rect" | "ellipse" | "oval" | "roundRect") && ang.abs() < 1e-12 {
        return false;
    }
    let w = f64::from(bw);
    let h = f64::from(bh);
    let rings: Vec<Vec<(f64, f64)>> = if matches!(prst, "rect") && ang.abs() >= 1e-12 {
        vec![map_ring(vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])]
    } else if matches!(prst, "roundRect") && ang.abs() >= 1e-12 {
        if let Some(Ok(layers)) = super::geom_path::official_preset_layers(prst, w, h, geom) {
            let filled: Vec<_> = layers
                .iter()
                .filter(|layer| layer.fill != super::geom_path::FillShade::None)
                .cloned()
                .collect();
            let use_layers = if filled.is_empty() { layers } else { filled };
            use_layers
                .into_iter()
                .flat_map(|layer| layer.rings.into_iter().map(map_ring))
                .collect()
        } else {
            vec![map_ring(vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])]
        }
    } else if matches!(prst, "ellipse" | "oval") && ang.abs() >= 1e-12 {
        let mut ring = Vec::with_capacity(48);
        for i in 0..48 {
            let t = std::f64::consts::TAU * (i as f64) / 48.0;
            ring.push((w * 0.5 * (1.0 + t.cos()), h * 0.5 * (1.0 + t.sin())));
        }
        vec![map_ring(ring)]
    } else if let Some(shape) = preset_shape(prst, w, h, geom) {
        // Arc and similar presets keep fill rings separate from open stroke paths.
        let rings: Vec<Vec<(f64, f64)>> = shape.rings.into_iter().map(&map_ring).collect();
        let strokes: Vec<Vec<(f64, f64)>> = shape.strokes.into_iter().map(&map_ring).collect();
        let can_fill = alpha > 0 && rings.iter().any(|r| r.len() >= 3);
        let can_stroke = stroke_px > 0
            && (strokes.iter().any(|s| s.len() >= 2) || rings.iter().any(|r| r.len() >= 2));
        if !can_fill && !can_stroke {
            return false;
        }
        if can_fill {
            fill_rings_rgba(rgb, width, height, &rings, fill, alpha);
        }
        if stroke_px > 0 {
            if strokes.iter().any(|s| s.len() >= 2) {
                stroke_smartart_open_polylines(rgb, width, height, &strokes, stroke);
            } else {
                stroke_smartart_rings(rgb, width, height, &rings, stroke);
            }
        }
        return true;
    } else if let Some(Ok(layers)) = super::geom_path::official_preset_layers(prst, w, h, geom) {
        let filled: Vec<_> = layers
            .iter()
            .filter(|layer| layer.fill != super::geom_path::FillShade::None)
            .cloned()
            .collect();
        let use_layers = if filled.is_empty() { layers } else { filled };
        use_layers
            .into_iter()
            .flat_map(|layer| layer.rings.into_iter().map(map_ring))
            .collect()
    } else {
        return false;
    };
    if rings.iter().all(|r| r.len() < 3) {
        return false;
    }
    if alpha > 0 {
        fill_rings_rgba(rgb, width, height, &rings, fill, alpha);
    }
    if stroke_px > 0 {
        stroke_smartart_rings(rgb, width, height, &rings, stroke);
    }
    true
}

fn stroke_smartart_open_polylines(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    paths: &[Vec<(f64, f64)>],
    color: [u8; 3],
) {
    for path in paths {
        if path.len() < 2 {
            continue;
        }
        for i in 0..path.len() - 1 {
            let (x0, y0) = path[i];
            let (x1, y1) = path[i + 1];
            paint_smartart_line(
                rgb,
                width,
                height,
                x0.round() as i32,
                y0.round() as i32,
                x1.round() as i32,
                y1.round() as i32,
                color,
            );
        }
    }
}

fn stroke_smartart_rings(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[Vec<(f64, f64)>],
    color: [u8; 3],
) {
    for ring in rings {
        if ring.len() < 2 {
            continue;
        }
        for i in 0..ring.len() {
            let (x0, y0) = ring[i];
            let (x1, y1) = ring[(i + 1) % ring.len()];
            paint_smartart_line(
                rgb,
                width,
                height,
                x0.round() as i32,
                y0.round() as i32,
                x1.round() as i32,
                y1.round() as i32,
                color,
            );
        }
    }
}

fn find_local_named<'a>(root: &'a Element, local: &str) -> Option<&'a Element> {
    if root.local_name() == local {
        return Some(root);
    }
    ink_descendants(root)
        .into_iter()
        .find(|el| el.local_name() == local)
}

fn xfrm_child_space(xfrm: &Element) -> (i64, i64, i64, i64) {
    let ch_off = xfrm.child_by_local("chOff");
    let ch_ext = xfrm.child_by_local("chExt");
    (
        attr_i64(ch_off, "x").unwrap_or(0),
        attr_i64(ch_off, "y").unwrap_or(0),
        attr_i64(ch_ext, "cx").unwrap_or(0),
        attr_i64(ch_ext, "cy").unwrap_or(0),
    )
}

fn attr_i64(el: Option<&Element>, name: &str) -> Option<i64> {
    el.and_then(|e| e.attr(name))?.parse().ok()
}

fn map_dsp_box(
    xfrm: &Element,
    ch_off_x: i64,
    ch_off_y: i64,
    ch_ext_cx: i64,
    ch_ext_cy: i64,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
    dpi: RenderDpi,
) -> (i32, i32, i32, i32) {
    let off = xfrm.child_by_local("off");
    let ext = xfrm.child_by_local("ext");
    let ox = attr_i64(off, "x").unwrap_or(0);
    let oy = attr_i64(off, "y").unwrap_or(0);
    let cx = attr_i64(ext, "cx").unwrap_or(0);
    let cy = attr_i64(ext, "cy").unwrap_or(0);
    if ch_ext_cx > 0 && ch_ext_cy > 0 {
        let x = frame_x
            + ((ox - ch_off_x) as f64 * f64::from(frame_w) / ch_ext_cx as f64).round() as i32;
        let y = frame_y
            + ((oy - ch_off_y) as f64 * f64::from(frame_h) / ch_ext_cy as f64).round() as i32;
        let w = (cx as f64 * f64::from(frame_w) / ch_ext_cx as f64).round() as i32;
        let h = (cy as f64 * f64::from(frame_h) / ch_ext_cy as f64).round() as i32;
        (x, y, w.max(1), h.max(1))
    } else {
        (
            frame_x + emu_px(ox, dpi),
            frame_y + emu_px(oy, dpi),
            emu_px(cx, dpi).max(1),
            emu_px(cy, dpi).max(1),
        )
    }
}

fn solid_or_scheme(pkg: &Package, el: &Element) -> Option<[u8; 3]> {
    if let Some(color) = opaque_rgb(el) {
        return Some(color);
    }
    let solid = if el.local_name() == "solidFill" {
        Some(el)
    } else {
        el.child_by_local("solidFill")
    };
    let fill = solid.or(Some(el))?;
    if let Some(mut color) = opaque_rgb(fill) {
        if let Some(tint) = scheme_tint(fill) {
            color = apply_tint(color, tint);
        }
        if let Some(shade) = scheme_shade(fill) {
            color = apply_shade(color, shade);
        }
        return Some(color);
    }
    let scheme = fill
        .child_by_local("schemeClr")
        .and_then(|c| c.attr("val"))?;
    let mut color = theme_scheme(pkg, scheme)?;
    if let Some(tint) = scheme_tint(fill) {
        color = apply_tint(color, tint);
    }
    if let Some(shade) = scheme_shade(fill) {
        color = apply_shade(color, shade);
    }
    Some(color)
}

fn dsp_shape_text(sp: &Element) -> String {
    let Some(tx) = sp.child_by_local("txBody") else {
        return String::new();
    };
    let mut text = String::new();
    for p in tx.element_children() {
        if p.local_name() != "p" {
            continue;
        }
        let bullet = paragraph_bullet_char(p);
        let mut body = String::new();
        for el in ink_descendants(p) {
            match el.local_name() {
                "t" => body.push_str(&el.text_content()),
                "br" => body.push('\n'),
                _ => {}
            }
        }
        // Empty paragraphs may still carry buChar; do not paint orphan bullets.
        if body.trim().is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        if let Some((mar, ind)) = paragraph_indent_emu(p) {
            text.push(PARA_INDENT_MARK);
            text.push_str(&mar.to_string());
            text.push(',');
            text.push_str(&ind.to_string());
            text.push(PARA_INDENT_MARK);
        }
        if paragraph_bold(p) {
            text.push(PARA_BOLD_MARK);
        }
        if let Some(bu) = bullet {
            text.push_str(&bu);
            text.push(' ');
        }
        text.push_str(&body);
    }
    text
}


/// Marks a paragraph whose resolved run weight is bold.
const PARA_BOLD_MARK: char = '\u{2062}';

fn smartart_on_off_attr(el: &Element, name: &str) -> Option<bool> {
    match el.attr(name) {
        Some("1") | Some("true") | Some("on") => Some(true),
        Some("0") | Some("false") | Some("off") => Some(false),
        _ => None,
    }
}

/// Bold from the first run rPr/@b, otherwise paragraph pPr/defRPr/@b.
fn paragraph_bold(p: &Element) -> bool {
    for child in p.element_children() {
        if child.local_name() != "r" {
            continue;
        }
        if let Some(r_pr) = child.child_by_local("rPr") {
            if let Some(b) = smartart_on_off_attr(r_pr, "b") {
                return b;
            }
        }
        break;
    }
    p.child_by_local("pPr")
        .and_then(|p_pr| p_pr.child_by_local("defRPr"))
        .and_then(|def| smartart_on_off_attr(def, "b"))
        .unwrap_or(false)
}

fn paragraph_bullet_char(p: &Element) -> Option<String> {
    let p_pr = p.child_by_local("pPr")?;
    if p_pr.child_by_local("buNone").is_some() {
        return None;
    }
    if let Some(ch) = p_pr.child_by_local("buChar").and_then(|el| el.attr("char")) {
        return Some(ch.to_string());
    }
    if p_pr.child_by_local("buAutoNum").is_some() {
        return Some("\u{2022}".to_string());
    }
    None
}

/// roundRect adj from prstGeom/avLst (val N), default 16667 when absent.
fn smartart_round_rect_adj(geom: Option<&Element>) -> i64 {
    let Some(av) = geom.and_then(|g| g.child_by_local("avLst")) else {
        return 16_667;
    };
    for gd in av.element_children() {
        if gd.local_name() != "gd" || gd.attr("name") != Some("adj") {
            continue;
        }
        if let Some(v) = gd
            .attr("fmla")
            .and_then(|f| f.strip_prefix("val "))
            .and_then(|v| v.trim().parse::<i64>().ok())
        {
            return v;
        }
    }
    16_667
}

fn paint_smartart_node(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    stroke: [u8; 3],
    stroke_px: i32,
    ellipse: bool,
    text: &str,
    fonts: &MinorFonts,
) {
    paint_smartart_node_ex(
        rgb, width, height, dpi, bx, by, bw, bh, fill, 255, stroke, stroke_px, ellipse, false,
        text, fonts, None,
    );
}

fn paint_smartart_node_ex(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    alpha: u8,
    stroke: [u8; 3],
    stroke_px: i32,
    ellipse: bool,
    square: bool,
    text: &str,
    fonts: &MinorFonts,
    round_adj: Option<i64>,
) {
    if bw <= 0 || bh <= 0 {
        return;
    }
    if ellipse {
        fill_smartart_ellipse(rgb, width, height, bx, by, bw, bh, fill, stroke, stroke_px);
    } else {
        let radius = if square {
            0
        } else {
            let adj = round_adj.unwrap_or(16_667).clamp(0, 50_000);
            ((bw.min(bh) as f64) * adj as f64 / 100_000.0).round() as i32
        };
        fill_round(
            rgb,
            width,
            height,
            bx,
            by,
            bw,
            bh,
            radius.max(0),
            RgbaFill {
                color: fill,
                alpha,
                on: true,
            },
            None,
        );
        if stroke_px > 0 {
            stroke_smartart_round(
                rgb,
                width,
                height,
                bx,
                by,
                bw,
                bh,
                radius.max(0),
                stroke_px,
                stroke,
            );
        }
    }
    if text.is_empty() {
        return;
    }
    // Official body text occupies about 40% of the node height, not the full inner box.
    let pad = ((bh.min(bw) as f64) * 0.28).round() as i32;
    let pad = pad.max(stroke_px.max(2) + 2);
    let inner_w = (bw - pad * 2).max(1);
    let inner_h = (bh - pad * 2).max(1);
    let label = label_contrast_color_alpha(fill, alpha);
    let paras = split_smartart_label_paras(text);
    if paras.is_empty() {
        return;
    }
    let align = if paras.iter().any(|(b, _, _, _)| !b.is_empty()) {
        "l"
    } else {
        "ctr"
    };
    let mut pt = 65.0_f64;
    let lines = loop {
        let built = build_smartart_text_lines(&paras, pt, dpi, fonts, label, align);
        let max_w = built
            .iter()
            .map(|line| piece_width(line, &line.text, None))
            .fold(0.0_f64, f64::max);
        let total_h = built.iter().map(line_em).sum::<f64>();
        if (max_w <= f64::from(inner_w) && total_h <= f64::from(inner_h)) || pt <= 8.0 {
            break built;
        }
        pt -= 1.0;
    };
    paint_text_block(
        &lines,
        bx + pad,
        by + pad,
        bx + bw - pad,
        by + bh - pad,
        "ctr",
        false,
        rgb,
        width,
        height,
        false,
    );
}
fn smartart_text_line(text: &str, pt: f64, dpi: RenderDpi, fonts: &MinorFonts) -> TextLine {
    TextLine {
        text: text.to_string(),
        px: dpi.pt_to_px_font(pt) as f32,
        bold: false,
        italic: false,
        color: [255, 255, 255],
        latin: fonts.latin.clone(),
        ea: fonts.ea.clone(),
        cs: String::new(),
        sym: String::new(),
        lang: "zh-CN".to_string(),
        align: "ctr".to_string(),
        space_before: 0.0,
        space_after: 0.0,
        margin_left: 0.0,
        first_indent: 0.0,
        hang_bullet: String::new(),
        alpha: 255,
        spc_px: 0.0,
        small_cap_px: 0.0,
        small_cap: Vec::new(),
        baseline_dy: 0.0,
        highlight: None,
    }
}

fn stroke_smartart_round(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    stroke_px: i32,
    color: [u8; 3],
) {
    let inset = stroke_px.max(1);
    if w <= inset * 2 || h <= inset * 2 {
        return;
    }
    let inner_r = (radius - inset).max(0);
    for py in y..y + h {
        for px in x..x + w {
            if !inside_round(px, py, x, y, w, h, radius) {
                continue;
            }
            if inside_round(
                px,
                py,
                x + inset,
                y + inset,
                w - inset * 2,
                h - inset * 2,
                inner_r,
            ) {
                continue;
            }
            blend(rgb, width, height, px, py, color, 255);
        }
    }
}

fn fill_smartart_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: [u8; 3],
    stroke: [u8; 3],
    stroke_px: i32,
) {
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let rx = f64::from(w) * 0.5;
    let ry = f64::from(h) * 0.5;
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let inner_rx = (rx - f64::from(stroke_px.max(0))).max(0.0);
    let inner_ry = (ry - f64::from(stroke_px.max(0))).max(0.0);
    for py in y..y + h {
        for px in x..x + w {
            let dx = (f64::from(px) + 0.5 - cx) / rx;
            let dy = (f64::from(py) + 0.5 - cy) / ry;
            if dx * dx + dy * dy > 1.0 {
                continue;
            }
            let color = if stroke_px > 0 && inner_rx > 0.0 && inner_ry > 0.0 {
                let ix = (f64::from(px) + 0.5 - cx) / inner_rx;
                let iy = (f64::from(py) + 0.5 - cy) / inner_ry;
                if ix * ix + iy * iy > 1.0 {
                    stroke
                } else {
                    fill
                }
            } else {
                fill
            };
            blend(rgb, width, height, px, py, color, 255);
        }
    }
}

fn paint_smartart_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
) {
    if x0 == x1 {
        let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for y in ya..=yb {
            for dx in -1..=1 {
                blend(rgb, width, height, x0 + dx, y, color, 255);
            }
        }
        return;
    }
    if y0 == y1 {
        let (xa, xb) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for x in xa..=xb {
            for dy in -1..=1 {
                blend(rgb, width, height, x, y0 + dy, color, 255);
            }
        }
        return;
    }
    // Diagonal / general segment (Bresenham) with a 3px brush.
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        for ox in -1..=1 {
            for oy in -1..=1 {
                if ox * ox + oy * oy <= 2 {
                    blend(rgb, width, height, x + ox, y + oy, color, 255);
                }
            }
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = err * 2;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

struct SmartArtNode {
    model_id: String,
    parent: Option<String>,
    text: String,
    asst: bool,
}

fn smartart_dgm_text(t: &Element) -> String {
    let mut out = String::new();
    for n in &t.children {
        if let crate::xml::Node::Element(e) = n {
            smartart_collect_t_br(e, &mut out);
        }
    }
    out
}

fn smartart_collect_t_br(el: &Element, out: &mut String) {
    match el.local_name() {
        "t" => {
            out.push_str(&el.text_content());
            return;
        }
        "br" => out.push('\n'),
        _ => {}
    }
    for n in &el.children {
        if let crate::xml::Node::Element(e) = n {
            smartart_collect_t_br(e, out);
        }
    }
}

fn smartart_nodes(root: &Element) -> Vec<SmartArtNode> {
    let mut out = Vec::new();
    for pt in ink_descendants(root) {
        if pt.local_name() != "pt" {
            continue;
        }
        let typ = pt.attr("type").unwrap_or("");
        if typ == "doc" || typ == "pres" || typ == "parTrans" || typ == "sibTrans" {
            continue;
        }
        let Some(model_id) = pt.attr("modelId") else {
            continue;
        };
        // dgm:t 的 local name 也是 t，不能和 a:t 一起收，否则每个字会重复一遍。
        let text = pt
            .child_by_local("t")
            .map(smartart_dgm_text)
            .unwrap_or_default();
        out.push(SmartArtNode {
            model_id: model_id.to_string(),
            parent: None,
            text,
            asst: typ == "asst",
        });
    }
    let mut parent_of = std::collections::HashMap::<String, String>::new();
    for cxn in ink_descendants(root) {
        if cxn.local_name() != "cxn" {
            continue;
        }
        let Some(src) = cxn.attr("srcId") else {
            continue;
        };
        let Some(dest) = cxn.attr("destId") else {
            continue;
        };
        if out.iter().any(|n| n.model_id == src) {
            parent_of.insert(dest.to_string(), src.to_string());
        }
    }
    for node in &mut out {
        node.parent = parent_of.get(&node.model_id).cloned();
    }
    out
}

fn smartart_radial_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let pad = ((w.min(h) as f64) * 0.08).round() as i32;
    let hub = (((w.min(h) as f64) * 0.30).round() as i32).max(10);
    let leaf = (((w.min(h) as f64) * 0.22).round() as i32).max(8);
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let mut out = Vec::with_capacity(n);
    // first node as hub in the center; remaining nodes around it
    out.push((
        (cx - f64::from(hub) * 0.5).round() as i32,
        (cy - f64::from(hub) * 0.5).round() as i32,
        hub,
        hub,
    ));
    let leaf_n = n.saturating_sub(1);
    if leaf_n == 0 {
        return out;
    }
    let radius = (f64::from(w.min(h)) * 0.5 - f64::from(leaf) * 0.5 - f64::from(pad)).max(0.0);
    for i in 0..leaf_n {
        let ang =
            -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / (leaf_n as f64);
        let bx = (cx + radius * ang.cos() - f64::from(leaf) * 0.5).round() as i32;
        let by = (cy + radius * ang.sin() - f64::from(leaf) * 0.5).round() as i32;
        out.push((bx, by, leaf, leaf));
    }
    out
}

fn paint_smartart_radial_links(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    boxes: &[(i32, i32, i32, i32)],
    color: [u8; 3],
) {
    if boxes.len() < 2 {
        return;
    }
    let (hx, hy, hw, hh) = boxes[0];
    let hx = hx + hw / 2;
    let hy = hy + hh / 2;
    for &(bx, by, bw, bh) in &boxes[1..] {
        let lx = bx + bw / 2;
        let ly = by + bh / 2;
        paint_smartart_line(rgb, width, height, hx, hy, lx, ly, color);
    }
}

fn smartart_bend_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    // S-curve / bending process: alternate top and bottom rows while advancing left-to-right.
    let pad = ((w.min(h) as f64) * 0.06).round() as i32;
    let gap = ((w as f64) * 0.04).round() as i32;
    let box_w =
        ((((w - pad * 2 - gap * (n as i32 - 1).max(0)) as f64) / n as f64).round() as i32).max(8);
    let box_h = (((h as f64) * 0.34).round() as i32).max(8);
    let top_y = y + pad;
    let bot_y = y + h - pad - box_h;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let bx = x + pad + i as i32 * (box_w + gap);
        let by = if i % 2 == 0 { top_y } else { bot_y };
        out.push((bx, by, box_w, box_h));
    }
    out
}

fn smartart_process_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let gap = ((w as f64) * 0.04).round() as i32;
    let arrow = ((w as f64) * 0.03).round() as i32;
    let pad_y = ((h as f64) * 0.18).round() as i32;
    let box_h = (h - pad_y * 2).max(8);
    let total_gap = (gap + arrow) * (n as i32 - 1).max(0);
    let box_w = (((w - total_gap) as f64) / n as f64).round() as i32;
    let box_w = box_w.max(8);
    let mut out = Vec::with_capacity(n);
    let mut cx = x;
    for _ in 0..n {
        let by = y + pad_y;
        out.push((cx, by, box_w, box_h));
        cx += box_w + gap + arrow;
    }
    out
}

fn paint_smartart_process_links(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    boxes: &[(i32, i32, i32, i32)],
    color: [u8; 3],
) {
    if boxes.len() < 2 {
        return;
    }
    for i in 0..boxes.len() - 1 {
        let (ax, ay, aw, ah) = boxes[i];
        let (bx, by, _bw, bh) = boxes[i + 1];
        let y = ay + ah / 2;
        let x0 = ax + aw;
        let x1 = bx;
        if x1 <= x0 {
            continue;
        }
        paint_smartart_line(rgb, width, height, x0, y, x1, y, color);
        // simple arrow head
        let head = ((x1 - x0).min(14)).max(6);
        paint_smartart_line(rgb, width, height, x1, y, x1 - head, y - head / 2, color);
        paint_smartart_line(rgb, width, height, x1, y, x1 - head, y + head / 2, color);
        let _ = (by, bh);
    }
}

fn smartart_pyramid_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let gap = ((h as f64) * 0.04).round() as i32;
    let row_h = (((h - gap * (n as i32 - 1).max(0)) as f64) / n as f64).round() as i32;
    let row_h = row_h.max(8);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f64 + 1.0) / n as f64;
        let bw = ((w as f64) * (0.35 + 0.65 * t)).round() as i32;
        let bw = bw.min(w).max(8);
        let bx = x + (w - bw) / 2;
        let by = y + i as i32 * (row_h + gap);
        out.push((bx, by, bw, row_h));
    }
    out
}

fn smartart_matrix_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let cols = if n <= 4 {
        2
    } else {
        (n as f64).sqrt().ceil() as usize
    }
    .max(1);
    let rows = n.div_ceil(cols);
    let gap = ((w.min(h) as f64) * 0.05).round() as i32;
    let box_w = (((w - gap * (cols as i32 - 1).max(0)) as f64) / cols as f64).round() as i32;
    let box_h = (((h - gap * (rows as i32 - 1).max(0)) as f64) / rows as f64).round() as i32;
    let box_w = box_w.max(8);
    let box_h = box_h.max(8);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let r = i / cols;
        let c = i % cols;
        let bx = x + c as i32 * (box_w + gap);
        let by = y + r as i32 * (box_h + gap);
        out.push((bx, by, box_w, box_h));
    }
    out
}

fn smartart_snake_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let cols = (n as f64).sqrt().ceil() as usize;
    let cols = cols.max(1);
    let rows = n.div_ceil(cols);
    let pad_y = ((h as f64) * 25.0 / 300.0).round() as i32;
    let gap = ((w.min(h) as f64) * 17.0 / 300.0).round() as i32;
    let inner_h = (h - pad_y * 2).max(1);
    let box_h = (((inner_h - gap * (rows as i32 - 1).max(0)) as f64) / rows as f64).round() as i32;
    let box_w = (((w - gap * (cols as i32 - 1).max(0)) as f64) / cols as f64).round() as i32;
    let box_h = box_h.max(1);
    let box_w = box_w.max(1);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let r = i / cols;
        let c = i % cols;
        let row_count = if r + 1 == rows { n - r * cols } else { cols };
        let row_w = row_count as i32 * box_w + (row_count as i32 - 1) * gap;
        let ox = if row_count < cols {
            x + (w - row_w) / 2
        } else {
            x
        };
        out.push((
            ox + c as i32 * (box_w + gap),
            y + pad_y + r as i32 * (box_h + gap),
            box_w,
            box_h,
        ));
    }
    out
}

fn smartart_has_child(nodes: &[SmartArtNode], i: usize) -> bool {
    nodes
        .iter()
        .any(|c| c.parent.as_deref() == Some(nodes[i].model_id.as_str()))
}

fn smartart_asst_leaf(nodes: &[SmartArtNode], i: usize) -> bool {
    nodes[i].asst && !smartart_has_child(nodes, i)
}

fn smartart_org_boxes(
    nodes: &[SmartArtNode],
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Vec<(i32, i32, i32, i32)> {
    let n = nodes.len();
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let id_at: std::collections::HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.model_id.as_str(), i))
        .collect();
    let mut depth = vec![0usize; n];
    for i in 0..n {
        if smartart_asst_leaf(nodes, i) {
            continue;
        }
        let mut d = 0;
        let mut cur = nodes[i].parent.as_deref();
        let mut guard = 0;
        while let Some(p) = cur {
            if let Some(&pi) = id_at.get(p) {
                if !smartart_asst_leaf(nodes, pi) {
                    d += 1;
                }
                cur = nodes[pi].parent.as_deref();
            } else {
                break;
            }
            guard += 1;
            if guard > n {
                break;
            }
        }
        depth[i] = d;
    }
    let regular: Vec<usize> = (0..n).filter(|&i| !smartart_asst_leaf(nodes, i)).collect();
    let max_depth = regular.iter().map(|&i| depth[i]).max().unwrap_or(0);
    let mut band_after = vec![false; max_depth + 1];
    for i in 0..n {
        if !smartart_asst_leaf(nodes, i) {
            continue;
        }
        let pd = nodes[i]
            .parent
            .as_deref()
            .and_then(|p| id_at.get(p).copied())
            .map(|pi| depth[pi])
            .unwrap_or(0);
        if pd < band_after.len() {
            band_after[pd] = true;
        }
    }
    let mut row_of_depth = vec![0usize; max_depth + 1];
    let mut row = 0usize;
    for d in 0..=max_depth {
        row_of_depth[d] = row;
        row += 1;
        if band_after[d] {
            row += 1;
        }
    }
    let rows = row.max(1);
    let mut row_counts = vec![0i32; rows];
    for &i in &regular {
        row_counts[row_of_depth[depth[i]]] += 1;
    }
    let max_cols = row_counts.iter().copied().max().unwrap_or(1).max(1);
    let pad_y = ((h as f64) * 25.0 / 300.0).round() as i32;
    let gap = ((w.min(h) as f64) * 17.0 / 300.0).round() as i32;
    let inner_h = (h - pad_y * 2).max(1);
    let box_h = (((inner_h - gap * (rows as i32 - 1).max(0)) as f64) / rows as f64).round() as i32;
    let box_w = (((w - gap * (max_cols - 1).max(0)) as f64) / max_cols as f64).round() as i32;
    let box_h = box_h.max(1);
    let box_w = box_w.max(1);
    let mut row_index = vec![0i32; rows];
    let mut out = vec![(0, 0, 0, 0); n];
    for &i in &regular {
        let r = row_of_depth[depth[i]];
        let c = row_index[r];
        row_index[r] += 1;
        let row_count = row_counts[r];
        let row_w = row_count * box_w + (row_count - 1) * gap;
        let ox = x + (w - row_w) / 2;
        out[i] = (
            ox + c * (box_w + gap),
            y + pad_y + r as i32 * (box_h + gap),
            box_w,
            box_h,
        );
    }
    let mut asst_counts: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    let mut asst_index: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    for i in 0..n {
        if !smartart_asst_leaf(nodes, i) {
            continue;
        }
        let pi = nodes[i]
            .parent
            .as_deref()
            .and_then(|p| id_at.get(p).copied())
            .unwrap_or(0);
        *asst_counts.entry(pi).or_insert(0) += 1;
    }
    for i in 0..n {
        if !smartart_asst_leaf(nodes, i) {
            continue;
        }
        let pi = nodes[i]
            .parent
            .as_deref()
            .and_then(|p| id_at.get(p).copied())
            .unwrap_or(0);
        let k = *asst_counts.get(&pi).unwrap_or(&1);
        let j = asst_index.entry(pi).or_insert(0);
        let idx = *j;
        *j += 1;
        let (px, _py, pw, _ph) = out[pi];
        let parent_cx = px + pw / 2;
        let pd = depth.get(pi).copied().unwrap_or(0);
        let band_row = row_of_depth.get(pd).copied().unwrap_or(0) + 1;
        let band_y = y + pad_y + band_row as i32 * (box_h + gap);
        let total_w = k * box_w + (k - 1) * gap;
        let mut start_x = parent_cx - gap - total_w;
        if start_x < x {
            start_x = x;
        }
        out[i] = (start_x + idx * (box_w + gap), band_y, box_w, box_h);
    }
    out
}

fn smartart_cycle_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let pad = ((w.min(h) as f64) * 12.0 / 300.0).round() as i32;
    let size = (((w.min(h) as f64) * 0.28).round() as i32).max(8);
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let radius = (f64::from(w.min(h)) * 0.5 - f64::from(size) * 0.5 - f64::from(pad)).max(0.0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        // stAng=0 in DrawingML starts at 3 o'clock; first official cycle node is at the top.
        let ang = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / (n as f64);
        let bx = (cx + radius * ang.cos() - f64::from(size) * 0.5).round() as i32;
        let by = (cy + radius * ang.sin() - f64::from(size) * 0.5).round() as i32;
        out.push((bx, by, size, size));
    }
    out
}

fn paint_smartart_cycle_arrows(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    boxes: &[(i32, i32, i32, i32)],
    color: [u8; 3],
) {
    let n = boxes.len();
    if n < 2 {
        return;
    }
    let mut cx = 0.0;
    let mut cy = 0.0;
    for &(x, y, w, h) in boxes {
        cx += f64::from(x) + f64::from(w) * 0.5;
        cy += f64::from(y) + f64::from(h) * 0.5;
    }
    cx /= n as f64;
    cy /= n as f64;
    for i in 0..n {
        let (x0, y0, w0, h0) = boxes[i];
        let (x1, y1, w1, h1) = boxes[(i + 1) % n];
        let ax = f64::from(x0) + f64::from(w0) * 0.5;
        let ay = f64::from(y0) + f64::from(h0) * 0.5;
        let bx = f64::from(x1) + f64::from(w1) * 0.5;
        let by = f64::from(y1) + f64::from(h1) * 0.5;
        let r0 = f64::from(w0.min(h0)) * 0.5;
        let r1 = f64::from(w1.min(h1)) * 0.5;
        let a0 = (ay - cy).atan2(ax - cx);
        let a1 = (by - cy).atan2(bx - cx);
        let radius = (((ax - cx).hypot(ay - cy) + (bx - cx).hypot(by - cy)) * 0.5).max(1.0);
        let half0 = (r0 / radius).clamp(0.0, 0.95).asin();
        let half1 = (r1 / radius).clamp(0.0, 0.95).asin();
        let pad = 0.12;
        let start = a0 + half0 + pad;
        let mut end = a1 - half1 - pad;
        while end <= start {
            end += std::f64::consts::TAU;
        }
        if end - start < 0.15 {
            continue;
        }
        let shaft = (radius * 0.16).clamp(5.0, 16.0);
        let outer = radius + shaft * 0.5;
        let inner = (radius - shaft * 0.5).max(1.0);
        let head_len = (end - start) * 0.35;
        let head_len = head_len.clamp(0.18, 0.45);
        let head_ang = end - head_len;
        if head_ang <= start {
            continue;
        }
        let flare = shaft * 1.25;
        let steps = (((head_ang - start) * 10.0).ceil() as i32).clamp(6, 24);
        let mut pts = Vec::with_capacity((steps as usize + 1) * 2 + 4);
        for s in 0..=steps {
            let t = start + (head_ang - start) * (f64::from(s) / f64::from(steps));
            pts.push((cx + outer * t.cos(), cy + outer * t.sin()));
        }
        pts.push((
            cx + (radius + flare) * head_ang.cos(),
            cy + (radius + flare) * head_ang.sin(),
        ));
        pts.push((cx + radius * end.cos(), cy + radius * end.sin()));
        pts.push((
            cx + (radius - flare) * head_ang.cos(),
            cy + (radius - flare) * head_ang.sin(),
        ));
        for s in 0..=steps {
            let t = head_ang - (head_ang - start) * (f64::from(s) / f64::from(steps));
            pts.push((cx + inner * t.cos(), cy + inner * t.sin()));
        }
        fill_poly(rgb, width, height, &pts, color);
    }
}

fn paint_smartart_org_links(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    nodes: &[SmartArtNode],
    boxes: &[(i32, i32, i32, i32)],
    color: [u8; 3],
) {
    let id_at: std::collections::HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.model_id.as_str(), i))
        .collect();
    for (i, node) in nodes.iter().enumerate() {
        let Some(parent) = node.parent.as_deref() else {
            continue;
        };
        let Some(&pi) = id_at.get(parent) else {
            continue;
        };
        let (cx, cy, cw, _ch) = boxes[i];
        let (px, py, pw, ph) = boxes[pi];
        let child_x = cx + cw / 2;
        let child_y = cy;
        let parent_x = px + pw / 2;
        let parent_y = py + ph;
        let mid_y = (parent_y + child_y) / 2;
        paint_smartart_line(
            rgb, width, height, parent_x, parent_y, parent_x, mid_y, color,
        );
        paint_smartart_line(rgb, width, height, parent_x, mid_y, child_x, mid_y, color);
        paint_smartart_line(rgb, width, height, child_x, mid_y, child_x, child_y, color);
    }
}

fn gallery_fallback_fill(pkg: &Package) -> ([u8; 3], [u8; 3], MinorFonts) {
    let fill = theme_scheme(pkg, "accent1").unwrap_or([0x4F, 0x81, 0xBD]);
    let label = label_contrast_color_alpha(fill, 255);
    (fill, label, minor_fonts(pkg))
}

/// 无缓存 hList2：每行左侧色块、右侧正文条。
#[allow(clippy::too_many_arguments)]
fn paint_hlist2_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "hList2") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let (fill, label, fonts) = gallery_fallback_fill(pkg);
    let n = tops.len() as i32;
    let gap = (h / (n * 8).max(1)).max(2);
    let row_h = ((h - gap * (n + 1)) / n.max(1)).max(8);
    let mark = (row_h * 3 / 4).min(w / 5).max(8);
    for (i, &ti) in tops.iter().enumerate() {
        let by = y + gap + i as i32 * (row_h + gap);
        fill_rect(rgb, width, height, x + gap, by, mark, row_h, fill);
        paint_sa_rect_text(
            rgb,
            width,
            height,
            dpi,
            x + gap + mark + gap,
            by,
            (w - mark - gap * 3).max(8),
            row_h,
            fill,
            nodes[ti].text.trim(),
            &fonts,
            label,
        );
    }
    true
}

/// 无缓存 CloudGridList：圆角云块按网格排。
#[allow(clippy::too_many_arguments)]
fn paint_cloud_grid_list_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "CloudGridList") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let (fill, label, fonts) = gallery_fallback_fill(pkg);
    let n = tops.len();
    let cols = ((n as f64).sqrt().ceil() as usize).max(1);
    let rows = n.div_ceil(cols);
    let gap = 6;
    let cw = ((w - gap * (cols as i32 + 1)) / cols as i32).max(8);
    let ch = ((h - gap * (rows as i32 + 1)) / rows as i32).max(8);
    for (i, &ti) in tops.iter().enumerate() {
        let r = i / cols;
        let c = i % cols;
        let bx = x + gap + c as i32 * (cw + gap);
        let by = y + gap + r as i32 * (ch + gap);
        fill_smartart_ellipse(rgb, width, height, bx, by, cw, ch, fill, fill, 0);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx,
            by,
            cw,
            ch,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            None,
        );
    }
    true
}

/// 无缓存 AlternatingWaveProcess：节点沿横轴上下交替。
#[allow(clippy::too_many_arguments)]
fn paint_alternating_wave_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "AlternatingWaveProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let (fill, label, fonts) = gallery_fallback_fill(pkg);
    let n = tops.len() as i32;
    let nw = (w / (n * 2).max(1)).max(12);
    let nh = (h / 3).max(12);
    let mid = y + h / 2;
    paint_smartart_line(rgb, width, height, x, mid, x + w, mid, fill);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + (i as i32 * 2 + 1) * w / (n * 2).max(1);
        let by = if i % 2 == 0 { y + 4 } else { y + h - nh - 4 };
        paint_sa_rect_text(
            rgb,
            width,
            height,
            dpi,
            cx - nw / 2,
            by,
            nw,
            nh,
            fill,
            nodes[ti].text.trim(),
            &fonts,
            label,
        );
        paint_smartart_line(
            rgb,
            width,
            height,
            cx,
            if i % 2 == 0 { by + nh } else { by },
            cx,
            mid,
            fill,
        );
    }
    true
}

/// 无缓存 NumberedDropPinTimeline：横轴上的编号圆点，文字在点下方。
#[allow(clippy::too_many_arguments)]
fn paint_numbered_drop_pin_timeline_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "NumberedDropPinTimeline") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let (fill, label, fonts) = gallery_fallback_fill(pkg);
    let n = tops.len() as i32;
    let mid = y + h / 3;
    let d = (h / 5).max(12);
    paint_smartart_line(rgb, width, height, x + 4, mid, x + w - 4, mid, fill);
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + (i as i32 * 2 + 1) * w / (n * 2).max(1);
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx - d / 2,
            mid - d / 2,
            d,
            d,
            fill,
            fill,
            0,
        );
        let num = format!("{}", i + 1);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            cx - d / 2,
            mid - d / 2,
            d,
            d,
            &num,
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            None,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            cx - w / (n * 2).max(1),
            mid + d,
            (w / n.max(1)).max(8),
            (h / 2).max(8),
            nodes[ti].text.trim(),
            &fonts,
            theme_scheme(pkg, "dk1").unwrap_or([0, 0, 0]),
            "ctr",
            "t",
            None,
            true,
            Some([0, 0, 0, 0]),
            None,
        );
    }
    true
}

fn paint_org_round_nodes(
    pkg: &Package,
    data_part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    oval: bool,
) -> bool {
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 || tops.is_empty() {
        return false;
    }
    let (fill, label, fonts) = gallery_fallback_fill(pkg);
    let boxes = smartart_org_boxes(&nodes, x, y, w, h);
    paint_smartart_org_links(rgb, width, height, &nodes, &boxes, fill);
    for (i, node) in nodes.iter().enumerate() {
        let (bx, by, bw, bh) = boxes[i];
        let (nw, nh) = if oval {
            (bw, (bh * 3 / 4).max(8))
        } else {
            let d = bw.min(bh);
            (d, d)
        };
        let nx = bx + (bw - nw) / 2;
        let ny = by + (bh - nh) / 2;
        fill_smartart_ellipse(rgb, width, height, nx, ny, nw, nh, fill, fill, 0);
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            nx,
            ny,
            nw,
            nh,
            node.text.trim(),
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            None,
        );
    }
    true
}

/// 无缓存 OrgChartCircle：组织图节点改成圆。
#[allow(clippy::too_many_arguments)]
fn paint_org_chart_circle_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "OrgChartCircle") {
        return false;
    }
    paint_org_round_nodes(
        pkg, data_part, rgb, width, height, dpi, x, y, w, h, false,
    )
}

/// 无缓存 OrgChartOval：组织图节点改成椭圆。
#[allow(clippy::too_many_arguments)]
fn paint_org_chart_oval_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "OrgChartOval") {
        return false;
    }
    paint_org_round_nodes(pkg, data_part, rgb, width, height, dpi, x, y, w, h, true)
}

/// 无缓存 ConnectedCircleProcess：圆节点横排，中间连线。
#[allow(clippy::too_many_arguments)]
fn paint_connected_circle_process_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "ConnectedCircleProcess") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let (fill, label, fonts) = gallery_fallback_fill(pkg);
    let n = tops.len() as i32;
    let d = (w / (n * 2).max(1)).min(h * 2 / 3).max(12);
    let cy = y + h / 2;
    let mut prev: Option<i32> = None;
    for (i, &ti) in tops.iter().enumerate() {
        let cx = x + (i as i32 * 2 + 1) * w / (n * 2).max(1);
        if let Some(px) = prev {
            paint_smartart_line(rgb, width, height, px + d / 2, cy, cx - d / 2, cy, fill);
        }
        fill_smartart_ellipse(
            rgb,
            width,
            height,
            cx - d / 2,
            cy - d / 2,
            d,
            d,
            fill,
            fill,
            0,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            cx - d / 2,
            cy - d / 2,
            d,
            d,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            None,
        );
        prev = Some(cx);
    }
    true
}

/// 无缓存 VerticalBubblesTimeline：竖轴两侧交替气泡。
#[allow(clippy::too_many_arguments)]
fn paint_vertical_bubbles_timeline_fallback(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if !smartart_layout_tail_is(pkg, host_part, layout_rid, "VerticalBubblesTimeline") {
        return false;
    }
    let Some((_doc, nodes, tops)) = smartart_fallback_nodes(pkg, data_part) else {
        return false;
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let (fill, label, fonts) = gallery_fallback_fill(pkg);
    let n = tops.len() as i32;
    let mid = x + w / 2;
    let d = (h / (n * 2).max(1)).min(w / 3).max(12);
    paint_smartart_line(rgb, width, height, mid, y + 4, mid, y + h - 4, fill);
    for (i, &ti) in tops.iter().enumerate() {
        let cy = y + (i as i32 * 2 + 1) * h / (n * 2).max(1);
        let left = i % 2 == 0;
        let bx = if left { mid - d - w / 8 } else { mid + w / 8 };
        fill_smartart_ellipse(rgb, width, height, bx, cy - d / 2, d, d, fill, fill, 0);
        paint_smartart_line(
            rgb,
            width,
            height,
            if left { bx + d } else { bx },
            cy,
            mid,
            cy,
            fill,
        );
        paint_smartart_label(
            rgb,
            width,
            height,
            dpi,
            bx,
            cy - d / 2,
            d,
            d,
            nodes[ti].text.trim(),
            &fonts,
            label,
            "ctr",
            "ctr",
            None,
            true,
            Some([0, 0, 0, 0]),
            None,
        );
    }
    true
}
