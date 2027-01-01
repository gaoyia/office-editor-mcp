fn paint_chartex(
    pkg: &Package,
    slide_part: &str,
    chart: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) {
    let Some(rid) = chart.attr_local("id").filter(|s| !s.is_empty()) else {
        return;
    };
    let Ok(part) = opc::resolve_id(pkg, slide_part, rid) else {
        return;
    };
    let Ok(bytes) = pkg.get(&part) else {
        return;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return;
    };
    let theme = pkg.get("/ppt/theme/theme1.xml").ok();
    // Official-like insertChart funnel is painted close enough. Any other
    // ChartEx layout is skipped and does not fail the slide.
    let Ok(png) = crate::xlsx::render_chartex_at(&doc.root, w as u32, h as u32, theme, dpi) else {
        return;
    };
    let Ok(image) = decode_png(&png) else {
        return;
    };
    let _ = paint_image(rgb, width, height, x, y, w as u32, h as u32, &image, None);
}


fn load_slide_chart_blips(
    pkg: &Package,
    chart_part: &str,
) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut blips = std::collections::BTreeMap::new();
    let Ok(rels) = opc::Relationships::from_package(pkg, chart_part) else {
        return blips;
    };
    for rel in &rels.rels {
        if rel.is_external() || !rel.rel_type.ends_with("/image") {
            continue;
        }
        let Ok(media) = opc::resolve_id(pkg, chart_part, &rel.id) else {
            continue;
        };
        let Ok(bytes) = pkg.get(&media) else {
            continue;
        };
        blips.insert(rel.id.clone(), bytes.to_vec());
    }
    blips
}

fn paint_chart(
    pkg: &Package,
    slide_part: &str,
    chart: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(rid) = chart.attr_local("id").filter(|s| !s.is_empty()) else {
        return Err(unsupported());
    };
    let part = opc::resolve_id(pkg, slide_part, rid).map_err(|_| unsupported())?;
    let bytes = pkg.get(&part).map_err(|_| unsupported())?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    let theme = pkg.get("/ppt/theme/theme1.xml").ok();
    let blips = load_slide_chart_blips(pkg, &part);
    // 59.7 只把主网格线取色上下文交给图表读取器。其它图表元素仍读 theme1.xml。
    let grid_theme = resolve_slide_chart_grid_theme(pkg, slide_part, &part, &doc.root);
    // 跳过仍不能画的图表，继续画其余页面。
    let png = match crate::xlsx::render_slide_chart_with_grid_theme(
        &doc.root,
        w as u32,
        h as u32,
        theme,
        dpi,
        &blips,
        crate::xlsx::ChartHost::Slide,
        grid_theme.as_ref(),
    ) {
        Ok(png) => png,
        Err(_) => return Ok(()),
    };
    let image = decode_png(&png)?;
    paint_image(rgb, width, height, x, y, w as u32, h as u32, &image, None)?;
    Ok(())
}

enum TableCanvas {
    Output { x: i32, y: i32 },
    #[cfg(windows)]
    Ms1Intermediate(CoverGeom),
    #[cfg(windows)]
    TableGridIntermediate(CoverGeom),
}

#[allow(clippy::too_many_arguments)]
fn paint_table(
    pkg: &Package,
    part: &str,
    tbl: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    canvas: TableCanvas,
    dpi: RenderDpi,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
) -> Result<(), Error> {
    let col_emus: Vec<i64> = tbl
        .child_by_local("tblGrid")
        .map(|grid| {
            grid.element_children()
                .filter(|el| el.local_name() == "gridCol")
                .map(|col| col.attr("w").and_then(|raw| raw.parse().ok()).unwrap_or(0))
                .collect()
        })
        .unwrap_or_default();
    let fonts = minor_fonts(pkg);
    let style = medium_style2_look(tbl);
    let accent1 = style.and_then(|_| medium_style2_accent_color(pkg, tbl));
    let style1 = medium_style1_look(tbl);
    let accent_s1 = style1.and_then(|_| medium_style1_accent_color(pkg, tbl));
    let style4 = medium_style4_look(tbl);
    let accent_s4 = style4.and_then(|_| medium_style4_accent_color(pkg, tbl));
    let style_dk2 = dark_style2_look(tbl);
    let colors_dk2 = style_dk2.and_then(|_| dark_style2_colors(pkg, tbl));
    let style_ls1 = light_style1_look(tbl);
    let accent_ls1 = style_ls1.and_then(|_| light_style1_accent_color(pkg, tbl));
    let style_ls2 = light_style2_look(tbl);
    let accent_ls2 = style_ls2.and_then(|_| light_style2_accent_color(pkg, tbl));
    let style_ls3 = light_style3_look(tbl);
    let accent_ls3 = style_ls3.and_then(|_| light_style3_accent_color(pkg, tbl));
    let style_ms3 = medium_style3_look(tbl);
    let accent_ms3 = style_ms3.and_then(|_| medium_style3_accent_color(pkg, tbl));
    let dk1_ms3 = style_ms3.and_then(|_| theme_scheme_color(pkg, "dk1"));
    let style_dk1 = dark_style1_look(tbl);
    let accent_dk1 = style_dk1.and_then(|_| dark_style1_accent_color(pkg, tbl));
    let dk1_dk1 = style_dk1.and_then(|_| theme_scheme_color(pkg, "dk1"));
    let rows: Vec<&Element> = tbl
        .element_children()
        .filter(|el| el.local_name() == "tr")
        .collect();
    let row_emus: Vec<i64> = rows
        .iter()
        .map(|tr| tr.attr("h").and_then(|raw| raw.parse().ok()).unwrap_or(0))
        .collect();
    let (xs, ys) = match canvas {
        TableCanvas::Output { x, y } => (
            table_grid_edges(x, &col_emus, dpi),
            table_grid_edges(y, &row_emus, dpi),
        ),
        #[cfg(windows)]
        TableCanvas::Ms1Intermediate(geom) | TableCanvas::TableGridIntermediate(geom) => {
            ms1_intermediate_table_edges(xfrm, &col_emus, &row_emus, geom)
                .ok_or_else(unsupported)?
        }
    };
    // 横向合并：锚格 `gridSpan`，后续格 `hMerge`。纵向合并：锚格 `rowSpan`，后续格 `vMerge`。
    // 填色和文字铺满合并框；默认灰边在合并内部不画内线。同时有两种合并的矩形块也可以画。
    // 缺锚格、缺继续标记、或合并重叠时仍尽量画，不再因此整页失败。
    if xs.len() < 2 {
        return Err(unsupported());
    }
    let grid = read_table_grid(&rows, xs.len() - 1)?;
    for span in &grid.spans {
        let px = xs[span.col];
        let py = ys[span.row];
        let cw = xs[span.col + span.col_span].saturating_sub(px);
        let ch = ys[span.row + span.row_span].saturating_sub(py);
        let tc = grid.cells[span.row][span.col];
        let pr = tc.child_by_local("tcPr");
        if let Some(fill) = pr.and_then(|pr| pr.child_by_local("pattFill")) {
            let patt = parse_patt_fill(pkg, part, fill)?;
            paint_patt_box(rgb, width, height, px, py, cw, ch, patt, dpi);
        } else if let Some(el) = pr.and_then(|pr| pr.child_by_local("gradFill")) {
            let Some(grad) = shape_gradient_el(pkg, part, el) else {
                return Err(unsupported());
            };
            fill_gradient(rgb, width, height, px, py, cw, ch, grad);
        } else if let Some((color, alpha)) = pr
            .and_then(|pr| pr.child_by_local("solidFill"))
            .and_then(|fill| solid_fill_rgba(pkg, part, fill))
        {
            if alpha == 255 {
                fill_rect(rgb, width, height, px, py, cw, ch, color);
            } else {
                blend_rect(rgb, width, height, px, py, cw, ch, color, alpha);
            }
        } else if let Some(color) = medium_style2_cell_fill(
            style,
            accent1,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = medium_style1_cell_fill(
            style1,
            accent_s1,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = medium_style4_cell_fill(
            style4,
            accent_s4,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = dark_style2_cell_fill(
            style_dk2,
            colors_dk2,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if light_style2_header_cell(style_ls2, span.row) {
            if let Some(color) = accent_ls2 {
                fill_rect(rgb, width, height, px, py, cw, ch, color);
            }
        } else if light_style1_band_cell(style_ls1, span.row, span.col) {
            if let Some(color) = accent_ls1 {
                blend_rect(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    cw,
                    ch,
                    color,
                    LIGHT_STYLE_1_BAND_ALPHA,
                );
            }
        } else if light_style1_band_cell(style_ls3, span.row, span.col) {
            if let Some(color) = accent_ls3 {
                blend_rect(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    cw,
                    ch,
                    color,
                    LIGHT_STYLE_1_BAND_ALPHA,
                );
            }
        } else if let Some(color) = medium_style3_cell_fill(
            style_ms3,
            accent_ms3,
            dk1_ms3,
            span.row,
            span.col,
            xs.len().saturating_sub(1),
            grid.cells.len(),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = dark_style1_cell_fill(
            style_dk1,
            accent_dk1,
            dk1_dk1,
            span.row,
            span.col,
            xs.len().saturating_sub(1),
            grid.cells.len(),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        }
    }
    #[cfg(windows)]
    if let TableCanvas::Ms1Intermediate(geom) = canvas {
        let (Some(look), Some(color)) = (style1, accent_s1) else {
            return Err(unsupported());
        };
        // 中间画布只提交完整的原生结果；失败时由调用方重走输出画布。
        return paint_medium_style1_native_grid_windows(
            tbl, rgb, width, height, dpi, xfrm, chain, &col_emus, &row_emus, &grid, color,
            look.last_row, geom,
        )
        .then_some(())
        .ok_or_else(unsupported);
    }
    #[cfg(windows)]
    if let TableCanvas::TableGridIntermediate(geom) = canvas {
        let Some(color) = default_table_grid_native_color(pkg, part, tbl) else {
            return Err(unsupported());
        };
        // 中间画布只提交完整的原生结果；失败时由调用方重走输出画布。
        return paint_table_grid_native_windows(
            tbl, rgb, width, height, dpi, xfrm, chain, &col_emus, &row_emus, &grid, color, geom,
        )
        .then_some(())
        .ok_or_else(unsupported);
    }
    if let Some(look) = style {
        if look.first_row {
            paint_medium_style2_header_bottom_bar(rgb, width, height, &xs, &ys, dpi, &grid);
        }
        if look.last_row {
            paint_medium_style2_last_row_top_bar(rgb, width, height, &xs, &ys, dpi, &grid);
        }
    }
    if style_ms3.is_some_and(|look| look.first_row && look.band_row) {
        if let Some(color) = dk1_ms3 {
            paint_medium_style3_dk1_bars(rgb, width, height, &xs, &ys, dpi, &grid, color);
            if style_ms3.is_some_and(|look| look.last_row) {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
        }
    }
    if let Some(look) = style_dk1 {
        if look.first_row && look.band_row {
            paint_dark_style1_header_bottom_bar(rgb, width, height, &xs, &ys, dpi, &grid);
            if look.last_row {
                paint_dark_style1_white_h_bar(
                    rgb,
                    width,
                    height,
                    &xs,
                    &ys,
                    dpi,
                    &grid,
                    ys.len().saturating_sub(2),
                );
            }
            if look.first_col {
                paint_dark_style1_inner_col_bar(
                    rgb,
                    width,
                    height,
                    &xs,
                    &ys,
                    dpi,
                    &grid,
                    1,
                    look.last_row,
                );
            }
            if look.last_col && xs.len() >= 3 {
                paint_dark_style1_inner_col_bar(
                    rgb,
                    width,
                    height,
                    &xs,
                    &ys,
                    dpi,
                    &grid,
                    xs.len() - 2,
                    look.last_row,
                );
            }
        }
    }
    if style_dk2.is_some_and(|look| look.last_row) {
        if let Some(colors) = colors_dk2 {
            paint_medium_style1_last_row_top_bar(
                rgb, width, height, &xs, &ys, dpi, &grid, colors.bar,
            );
        }
    }
    if should_paint_default_table_grid(tbl) {
        // Windows 上已覆盖的无字 Table Grid 先走原生 1 磅网格；失败再回退。
        let native = default_table_grid_native_color(pkg, part, tbl).is_some_and(|color| {
            try_paint_table_grid_native(
                pkg, part, tbl, rgb, width, height, dpi, xfrm, chain, &col_emus, &row_emus, &grid,
                color,
            )
        });
        if !native {
            let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
            let horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
            paint_default_table_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &vertical_runs,
                &horizontal_runs,
                [0, 0, 0],
                true,
            );
        }
    } else if let Some((color, inner_verticals)) =
        medium_style_grid_stroke(pkg, tbl, style, accent_s1, accent_s4)
    {
        let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
        let mut horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
        // Medium Style 1 lastRow 顶边在回退路径上是主题槽双线，不是普通 2px 50% 内横线。
        let ms1_last_row_top = style1.is_some_and(|look| look.last_row) && ys.len() >= 3;
        if ms1_last_row_top {
            let edge_index = ys.len() - 2;
            if edge_index < horizontal_runs.len() {
                horizontal_runs[edge_index] = Vec::new();
            }
        }
        // Windows 上未组合、未旋转或翻转的 Medium Style 4 先走原生 1 磅网格；失败再回退。
        let native_ms4 = accent_s4.is_some()
            && try_paint_medium_style4_native_grid(
                pkg,
                rgb,
                width,
                height,
                dpi,
                xfrm,
                chain,
                &col_emus,
                &row_emus,
                &grid,
                color,
            );
        // Windows 上未组合、未旋转、未翻转且无合并的 Medium Style 1 走原生网格；失败再回退。
        let native_ms1 = accent_s1.is_some()
            && try_paint_medium_style1_native_grid(
                pkg,
                tbl,
                rgb,
                width,
                height,
                dpi,
                xfrm,
                chain,
                &col_emus,
                &row_emus,
                &grid,
                color,
                style1.is_some_and(|look| look.last_row),
            );
        if !native_ms4 && !native_ms1 {
            paint_default_table_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &vertical_runs,
                &horizontal_runs,
                color,
                inner_verticals,
            );
        }
        if ms1_last_row_top && !native_ms1 {
            if let Some(accent) = accent_s1 {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, accent,
                );
            }
        }
    } else if let Some(color) = accent_ls2 {
        if !table_has_explicit_cell_line(tbl) {
            let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
            let mut horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
            // Official lastRow top is the Medium Style 1 double bar in the
            // header-slot color, not the 50% insideH grid and not a fixed dk1 bar.
            let ls2_last_row_top = style_ls2
                .is_some_and(|look| look.first_row && look.band_row && look.last_row)
                && ys.len() >= 3;
            if ls2_last_row_top {
                let edge_index = ys.len() - 2;
                if edge_index < horizontal_runs.len() {
                    horizontal_runs[edge_index] = Vec::new();
                }
            }
            paint_default_table_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &vertical_runs,
                &horizontal_runs,
                color,
                false,
            );
            if ls2_last_row_top {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
        }
    } else if let Some(color) = accent_ls3 {
        if !table_has_explicit_cell_line(tbl) {
            let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
            let mut horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
            // Official lastRow top replaces the 50% insideH line with the
            // Medium Style 1 double bar in the header-slot color, not a fixed dk1 bar.
            let ls3_last_row_top = style_ls3
                .is_some_and(|look| look.first_row && look.band_row && look.last_row)
                && ys.len() >= 3;
            if ls3_last_row_top {
                let edge_index = ys.len() - 2;
                if edge_index < horizontal_runs.len() {
                    horizontal_runs[edge_index] = Vec::new();
                }
            }
            paint_default_table_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &vertical_runs,
                &horizontal_runs,
                color,
                true,
            );
            if style_ls3.is_some_and(|look| look.first_row) {
                paint_light_style3_header_bottom_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
            if ls3_last_row_top {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
        }
    } else if let Some(color) = accent_ls1 {
        if !table_has_explicit_cell_line(tbl) {
            paint_light_style1_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &grid,
                color,
                style_ls1.is_some_and(|look| look.first_row),
                style_ls1.is_some_and(|look| look.last_row),
            );
        }
    }
    paint_explicit_table_borders(pkg, part, &grid, &xs, &ys, dpi, rgb, width, height);
    for span in &grid.spans {
        let px = xs[span.col];
        let py = ys[span.row];
        let cw = xs[span.col + span.col_span] - px;
        let ch = ys[span.row + span.row_span] - py;
        paint_cell_text(
            pkg,
            part,
            grid.cells[span.row][span.col],
            &fonts,
            medium_style2_accent_text(
                style,
                span.row,
                span.col,
                grid.cells.len(),
                xs.len().saturating_sub(1),
            ) || medium_style1_header_text(style1, span.row)
                || dark_style2_header_text(style_dk2, span.row)
                || light_style2_header_text(style_ls2, span.row)
                || medium_style3_header_text(style_ms3, span.row)
                || medium_style3_side_text(
                    style_ms3,
                    span.row,
                    span.col,
                    grid.cells.len(),
                    xs.len().saturating_sub(1),
                )
                || dark_style1_header_text(style_dk1, span.row),
            medium_style1_emphasis_bold(
                style1,
                span.row,
                span.col,
                grid.cells.len(),
                xs.len().saturating_sub(1),
            ) || dark_style2_emphasis_bold(
                style_dk2,
                span.row,
                span.col,
                grid.cells.len(),
                xs.len().saturating_sub(1),
            ) || dark_style1_emphasis_bold(style_dk1, span.row, grid.cells.len())
                || medium_style3_emphasis_bold(
                    style_ms3,
                    span.row,
                    span.col,
                    grid.cells.len(),
                    xs.len().saturating_sub(1),
                )
                || light_style_last_row_bold(style_ls1, span.row, grid.cells.len())
                || light_style_last_row_bold(style_ls2, span.row, grid.cells.len())
                || light_style_last_row_bold(style_ls3, span.row, grid.cells.len()),
            dark_style1_light_text(style_dk1, span.row),
            px,
            py,
            cw,
            ch,
            rgb,
            width,
            height,
            dpi,
        );
    }
    Ok(())
}

fn attr_on_true(el: &Element, local: &str) -> bool {
    matches!(
        el.attr_local(local).map(str::trim),
        Some("1") | Some("true") | Some("True")
    )
}

fn cell_grid_span(tc: &Element) -> Result<usize, Error> {
    cell_span_attr(tc, "gridSpan")
}

fn cell_row_span(tc: &Element) -> Result<usize, Error> {
    cell_span_attr(tc, "rowSpan")
}

fn cell_span_attr(tc: &Element, local: &str) -> Result<usize, Error> {
    match tc.attr_local(local).map(str::trim) {
        None | Some("") => Ok(1),
        Some(raw) => {
            let n: usize = raw.parse().map_err(|_| unsupported())?;
            if !(1..=64).contains(&n) {
                return Err(unsupported());
            }
            Ok(n)
        }
    }
}

#[derive(Clone, Copy)]
struct MergeSpan {
    row: usize,
    col: usize,
    row_span: usize,
    col_span: usize,
}

struct TableGrid<'a> {
    cells: Vec<Vec<&'a Element>>,
    spans: Vec<MergeSpan>,
}

fn read_table_grid<'a>(rows: &[&'a Element], cols: usize) -> Result<TableGrid<'a>, Error> {
    if cols == 0 || rows.is_empty() {
        return Err(unsupported());
    }
    let mut cells = Vec::with_capacity(rows.len());
    for tr in rows {
        let tcs: Vec<&Element> = tr
            .element_children()
            .filter(|el| el.local_name() == "tc")
            .collect();
        if tcs.len() != cols {
            return Err(unsupported());
        }
        cells.push(tcs);
    }
    let nrows = cells.len();
    let mut owner: Vec<Vec<Option<usize>>> = vec![vec![None; cols]; nrows];
    let mut spans = Vec::new();
    for r in 0..nrows {
        let mut c = 0usize;
        while c < cols {
            if owner[r][c].is_some() {
                c += 1;
                continue;
            }
            let tc = cells[r][c];
            // 只有继续标记、还没有锚格认领的格子稍后按独立 1x1 画。
            if attr_on_true(tc, "hMerge") || attr_on_true(tc, "vMerge") {
                c += 1;
                continue;
            }
            let want_col = cell_grid_span(tc)?;
            let want_row = cell_row_span(tc)?;
            let (row_span, col_span) = free_span_size(&owner, r, c, want_row, want_col);
            if row_span == 0 || col_span == 0 {
                c += 1;
                continue;
            }
            let idx = spans.len();
            spans.push(MergeSpan {
                row: r,
                col: c,
                row_span,
                col_span,
            });
            for dr in 0..row_span {
                for dc in 0..col_span {
                    owner[r + dr][c + dc] = Some(idx);
                }
            }
            c += col_span;
        }
    }
    // 缺锚格的继续格按自己的填色画成 1x1，不整页失败。
    for r in 0..nrows {
        for c in 0..cols {
            if owner[r][c].is_none() {
                let idx = spans.len();
                spans.push(MergeSpan {
                    row: r,
                    col: c,
                    row_span: 1,
                    col_span: 1,
                });
                owner[r][c] = Some(idx);
            }
        }
    }
    Ok(TableGrid { cells, spans })
}

/// 从锚格起取不被已有合并占用的最大前缀矩形；越出网格的跨度直接截断。
fn free_span_size(
    owner: &[Vec<Option<usize>>],
    row: usize,
    col: usize,
    mut row_span: usize,
    mut col_span: usize,
) -> (usize, usize) {
    let nrows = owner.len();
    let ncols = owner.first().map(|r| r.len()).unwrap_or(0);
    row_span = row_span.min(nrows.saturating_sub(row));
    col_span = col_span.min(ncols.saturating_sub(col));
    if row_span == 0 || col_span == 0 {
        return (0, 0);
    }
    let rect_free = |rs: usize, cs: usize| {
        (0..rs).all(|dr| (0..cs).all(|dc| owner[row + dr][col + dc].is_none()))
    };
    if rect_free(row_span, col_span) {
        return (row_span, col_span);
    }
    let mut best_rs = 0usize;
    let mut best_cs = 0usize;
    for rs in 1..=row_span {
        let mut cs = col_span;
        while cs > 0 && !rect_free(rs, cs) {
            cs -= 1;
        }
        if cs > 0 && rs * cs >= best_rs * best_cs {
            best_rs = rs;
            best_cs = cs;
        }
    }
    (best_rs, best_cs)
}

fn merge_covers_vertical_edge(grid: &TableGrid<'_>, row: usize, edge: usize) -> bool {
    grid.spans.iter().any(|span| {
        span.row <= row
            && row < span.row + span.row_span
            && span.col < edge
            && edge < span.col + span.col_span
    })
}

fn merge_covers_horizontal_edge(grid: &TableGrid<'_>, col: usize, edge: usize) -> bool {
    grid.spans.iter().any(|span| {
        span.col <= col
            && col < span.col + span.col_span
            && span.row < edge
            && edge < span.row + span.row_span
    })
}

const TABLE_GRID_LN: &[&str] = &["lnL", "lnR", "lnT", "lnB", "lnTlToBr", "lnBlToTr"];
const TABLE_ORTHO_LN: &[&str] = &["lnL", "lnR", "lnT", "lnB"];
/// 去掉表样式且单元格没有显式边线时，PowerPoint 16.0 用 2 像素、50% 黑叠在已有像素上画网格。
const DEFAULT_TABLE_GRID_PX: i32 = 2;
/// MS-OE376「No Style, Table Grid」。回退路径仍与去掉 tableStyleId 的默认 2px 50% 黑网格相同。
const TABLE_GRID_STYLE_ID: &str = "{5940675A-B579-460E-94D1-54222C63F5DA}";

fn is_builtin_table_grid_style(id: &str) -> bool {
    id.trim().eq_ignore_ascii_case(TABLE_GRID_STYLE_ID)
}

struct ResolvedStroke {
    color: [u8; 3],
    width: f64,
    dash: Option<Vec<f64>>,
    /// 主题 lnRef 实线按官方 3px 整数格出图；显式 a:ln 仍走已有折线抗锯齿。
    pixel_aligned: bool,
    /// `a:ln algn="in"`: stroke sits inside the path (official Slide.Export).
    align_in: bool,
}

fn line_style_width(pkg: &Package, part: &str, idx: u32, dpi: RenderDpi) -> Option<f64> {
    let theme = part_theme(pkg, part)?;
    let ln = line_style_el(&theme.root, idx)?;
    let w_emu: i64 = ln.attr("w")?.parse().ok()?;
    Some(emu_f(w_emu, dpi).max(0.0))
}

fn style_ln_ref_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    let reference = sp.child_by_local("style")?.child_by_local("lnRef")?;
    let idx: u32 = reference.attr("idx")?.parse().ok()?;
    if idx == 0 {
        return None;
    }
    let (color, alpha) = color_rgba(pkg, part, only_child(reference)?)?;
    if alpha != 255 {
        return None;
    }
    // Official paints idx=2 (25400 EMU) as 3 opaque device pixels; keep rounded width
    // for this solid lnRef outline. Dash period still uses unrounded emu_f elsewhere.
    let width = line_style_width(pkg, part, idx, dpi).unwrap_or(1.0).round();
    if width <= 0.0 {
        return None;
    }
    Some(ResolvedStroke {
        color,
        width,
        dash: None,
        pixel_aligned: true,
        align_in: false,
    })
}

fn table_line_stroke(
    pkg: &Package,
    part: &str,
    ln: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    if ln.child_by_local("noFill").is_some() {
        return None;
    }
    let color = solid_fill_rgb(pkg, part, ln.child_by_local("solidFill")?)?;
    let w_emu: i64 = ln
        .attr("w")
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(9525);
    let width = emu_f(w_emu, dpi).max(0.0);
    if width <= 0.0 {
        return None;
    }
    let dash = if let Some(name) = ln.child_by_local("prstDash").and_then(|el| el.attr("val")) {
        match preset_dash_pattern(name, width) {
            Ok(pattern) => pattern,
            Err(_) => return None,
        }
    } else {
        None
    };
    Some(ResolvedStroke {
        color,
        width,
        dash,
        pixel_aligned: false,
        align_in: ln.attr("algn") == Some("in"),
    })
}

fn explicit_ln_stroke(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    let ln = sp_pr.child_by_local("ln")?;
    if ln.child_by_local("noFill").is_some() {
        return None;
    }
    if ln.attr("cap").is_some_and(|cap| cap != "flat") {
        return None;
    }
    if ln.attr("cmpd").is_some_and(|cmpd| cmpd != "sng") {
        return None;
    }
    if ln.child_by_local("custDash").is_some() {
        return None;
    }
    table_line_stroke(pkg, part, ln, dpi)
}

fn resolved_shape_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.child_by_local("noFill").is_some() {
            return None;
        }
        if let Some(stroke) = explicit_ln_stroke(pkg, part, sp_pr, dpi) {
            return Some(stroke);
        }
        let has_fill = ln.child_by_local("solidFill").is_some()
            || ln.child_by_local("gradFill").is_some()
            || ln.child_by_local("pattFill").is_some()
            || ln.child_by_local("blipFill").is_some();
        if !has_fill {
            return style_ln_ref_stroke(pkg, part, sp, dpi);
        }
        return None;
    }
    style_ln_ref_stroke(pkg, part, sp, dpi)
}

fn paint_dash_segment(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    p0: (f64, f64),
    p1: (f64, f64),
    stroke: &ResolvedStroke,
) {
    let pts = [p0, p1];
    let runs = if let Some(pattern) = stroke.dash.as_deref() {
        dash_polylines(&pts, pattern)
    } else {
        vec![pts.to_vec()]
    };
    for run in runs {
        stroke_open_polyline(
            rgb,
            width,
            height,
            &run,
            stroke.width,
            LineCapKind::Flat,
            stroke.color,
        );
    }
}

fn paint_rect_outline_stroke(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    stroke: &ResolvedStroke,
) {
    if w <= 0 || h <= 0 || stroke.width <= 0.0 {
        return;
    }
    // 主题 lnRef 实线走与单元格正交边框相同的整数 fill_rect：idx=2（25400 EMU）官方为 3px 实心。
    // 显式 a:ln 实线仍走折线抗锯齿，避免改已锁定的 1px 描边。
    if stroke.dash.is_none() && stroke.pixel_aligned {
        let sw = stroke.width.round().clamp(1.0, 100_000.0) as i32;
        if stroke.align_in {
            // Official algn=in: stroke fills inward from the path edge.
            if w >= sw && h >= sw {
                fill_rect(rgb, width, height, x, y, w, sw, stroke.color);
                fill_rect(rgb, width, height, x, y + h - sw, w, sw, stroke.color);
                fill_rect(rgb, width, height, x, y, sw, h, stroke.color);
                fill_rect(rgb, width, height, x + w - sw, y, sw, h, stroke.color);
            }
        } else {
            let half = sw / 2;
            fill_rect(rgb, width, height, x - half, y - half, w + sw, sw, stroke.color);
            fill_rect(rgb, width, height, x - half, y + h - half, w + sw, sw, stroke.color);
            fill_rect(rgb, width, height, x - half, y - half, sw, h + sw, stroke.color);
            fill_rect(rgb, width, height, x + w - half, y - half, sw, h + sw, stroke.color);
        }
        return;
    }
    let x0 = f64::from(x);
    let y0 = f64::from(y);
    let x1 = f64::from(x + w);
    let y1 = f64::from(y + h);
    let mut pts = vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    if stroke.align_in {
        pts = inset_closed_polyline(&pts, stroke.width * 0.5);
    }
    let runs = if let Some(pattern) = stroke.dash.as_deref() {
        dash_polylines(&pts, pattern)
    } else {
        vec![pts]
    };
    for run in runs {
        stroke_open_polyline(
            rgb,
            width,
            height,
            &run,
            stroke.width,
            LineCapKind::Flat,
            stroke.color,
        );
    }
}

fn overlay_resolved_rect_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) {
    let outline = rect_outline_pts(x, y, w, h);
    if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[outline.as_slice()]) {
        return;
    }
    if let Some(stroke) = resolved_shape_stroke(pkg, part, sp, sp_pr, dpi) {
        paint_rect_outline_stroke(rgb, width, height, x, y, w, h, &stroke);
    }
}

fn paint_explicit_cell_diagonal(
    pkg: &Package,
    part: &str,
    pr: &Element,
    name: &str,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    let Some(ln) = pr.child_by_local(name) else {
        return;
    };
    if ln_needs_styled_polyline(ln) {
        if let Some(color) = ln
            .child_by_local("solidFill")
            .and_then(|fill| solid_fill_rgb(pkg, part, fill))
        {
            let w_emu: i64 = ln
                .attr("w")
                .and_then(|raw| raw.parse().ok())
                .unwrap_or(9525);
            let stroke_f = emu_f(w_emu, dpi).max(0.0);
            let pts = [
                (f64::from(x0), f64::from(y0)),
                (f64::from(x1), f64::from(y1)),
            ];
            if paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, &[&pts]) {
                return;
            }
        }
        return;
    }
    let Some(stroke) = table_line_stroke(pkg, part, ln, dpi) else {
        return;
    };
    paint_dash_segment(
        rgb,
        width,
        height,
        (f64::from(x0), f64::from(y0)),
        (f64::from(x1), f64::from(y1)),
        &stroke,
    );
}

fn ln_same_compound_stroke(
    pkg: &Package,
    part: &str,
    a: &Element,
    b: &Element,
    dpi: RenderDpi,
) -> bool {
    if a.child_by_local("noFill").is_some() || b.child_by_local("noFill").is_some() {
        return false;
    }
    if !ln_needs_styled_polyline(a) || !ln_needs_styled_polyline(b) {
        return false;
    }
    let Some(ca) = a
        .child_by_local("solidFill")
        .and_then(|fill| solid_fill_rgb(pkg, part, fill))
    else {
        return false;
    };
    let Some(cb) = b
        .child_by_local("solidFill")
        .and_then(|fill| solid_fill_rgb(pkg, part, fill))
    else {
        return false;
    };
    if ca != cb {
        return false;
    }
    let wa: i64 = a.attr("w").and_then(|raw| raw.parse().ok()).unwrap_or(9525);
    let wb: i64 = b.attr("w").and_then(|raw| raw.parse().ok()).unwrap_or(9525);
    if wa != wb {
        return false;
    }
    let fa = emu_f(wa, dpi).max(0.0);
    let fb = emu_f(wb, dpi).max(0.0);
    let Ok(sa) = parse_line_style_from_ln(a, fa) else {
        return false;
    };
    let Ok(sb) = parse_line_style_from_ln(b, fb) else {
        return false;
    };
    sa.cap == sb.cap && sa.compound == sb.compound && sa.dash == sb.dash
}

/// 四边同款复合线按四条独立边交叉出图：内轨穿过垂直方向的空隙，
/// 顶到对外轨的内沿，转角留出方形空隙。形状闭合描边仍走尖角路径。
fn paint_matching_cell_compound_rect(
    pkg: &Package,
    part: &str,
    pr: &Element,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) -> bool {
    let Some(ln_l) = pr.child_by_local("lnL") else {
        return false;
    };
    let Some(ln_r) = pr.child_by_local("lnR") else {
        return false;
    };
    let Some(ln_t) = pr.child_by_local("lnT") else {
        return false;
    };
    let Some(ln_b) = pr.child_by_local("lnB") else {
        return false;
    };
    if !ln_needs_styled_polyline(ln_l) {
        return false;
    }
    if !ln_same_compound_stroke(pkg, part, ln_l, ln_r, dpi)
        || !ln_same_compound_stroke(pkg, part, ln_l, ln_t, dpi)
        || !ln_same_compound_stroke(pkg, part, ln_l, ln_b, dpi)
    {
        return false;
    }
    let Some(color) = ln_l
        .child_by_local("solidFill")
        .and_then(|fill| solid_fill_rgb(pkg, part, fill))
    else {
        return false;
    };
    let w_emu: i64 = ln_l
        .attr("w")
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(9525);
    let stroke_f = emu_f(w_emu, dpi).max(0.0);
    let Ok(mut style) = parse_line_style_from_ln(ln_l, stroke_f) else {
        return false;
    };
    // Official table frames do not invent headEnd/tailEnd at the crossings.
    style.head = None;
    style.tail = None;
    let x0f = f64::from(x0);
    let y0f = f64::from(y0);
    let x1f = f64::from(x1);
    let y1f = f64::from(y1);
    // Extend each side by half the stroke so inner rails run through the
    // perpendicular gutter and over the outer rail, matching official
    // full-width rails and the square gutter window.
    let pad = stroke_f * 0.5;
    let top = [(x0f - pad, y0f), (x1f + pad, y0f)];
    let right = [(x1f, y0f - pad), (x1f, y1f + pad)];
    let bottom = [(x1f + pad, y1f), (x0f - pad, y1f)];
    let left = [(x0f, y1f + pad), (x0f, y0f - pad)];
    for line in [&top, &right, &bottom, &left] {
        paint_styled_polyline(rgb, width, height, line, stroke_f, &style, color);
    }
    true
}

/// 单元格显式边框：正交实线按已有描边色和 EMU 线宽出图；已知 prstDash 复用已有虚线折线路；
/// 对角线 lnTlToBr / lnBlToTr 同样出图。未知虚线省略，不整页失败。
fn paint_explicit_table_borders(
    pkg: &Package,
    part: &str,
    grid: &TableGrid<'_>,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    for span in &grid.spans {
        let Some(pr) = grid.cells[span.row][span.col].child_by_local("tcPr") else {
            continue;
        };
        let x0 = xs[span.col];
        let y0 = ys[span.row];
        let x1 = xs[span.col + span.col_span];
        let y1 = ys[span.row + span.row_span];
        if !paint_matching_cell_compound_rect(
            pkg, part, pr, x0, y0, x1, y1, dpi, rgb, width, height,
        ) {
            paint_explicit_cell_edge(
                pkg, part, pr, "lnL", true, x0, y0, y1, dpi, rgb, width, height,
            );
            paint_explicit_cell_edge(
                pkg, part, pr, "lnR", true, x1, y0, y1, dpi, rgb, width, height,
            );
            paint_explicit_cell_edge(
                pkg, part, pr, "lnT", false, y0, x0, x1, dpi, rgb, width, height,
            );
            paint_explicit_cell_edge(
                pkg, part, pr, "lnB", false, y1, x0, x1, dpi, rgb, width, height,
            );
        }
        paint_explicit_cell_diagonal(
            pkg, part, pr, "lnTlToBr", x0, y0, x1, y1, dpi, rgb, width, height,
        );
        paint_explicit_cell_diagonal(
            pkg, part, pr, "lnBlToTr", x0, y1, x1, y0, dpi, rgb, width, height,
        );
    }
}

fn paint_explicit_cell_edge(
    pkg: &Package,
    part: &str,
    pr: &Element,
    name: &str,
    vertical: bool,
    pos: i32,
    a0: i32,
    a1: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    let Some(ln) = pr.child_by_local(name) else {
        return;
    };
    if ln.child_by_local("noFill").is_some() {
        return;
    }
    if ln_needs_styled_polyline(ln) {
        if let Some(color) = ln
            .child_by_local("solidFill")
            .and_then(|fill| solid_fill_rgb(pkg, part, fill))
        {
            let w_emu: i64 = ln
                .attr("w")
                .and_then(|raw| raw.parse().ok())
                .unwrap_or(9525);
            let stroke_f = emu_f(w_emu, dpi).max(0.0);
            let (p0, p1) = if vertical {
                (
                    (f64::from(pos), f64::from(a0)),
                    (f64::from(pos), f64::from(a1)),
                )
            } else {
                (
                    (f64::from(a0), f64::from(pos)),
                    (f64::from(a1), f64::from(pos)),
                )
            };
            let pts = [p0, p1];
            if paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, &[&pts]) {
                return;
            }
        }
        return;
    }
    let Some(stroke) = table_line_stroke(pkg, part, ln, dpi) else {
        return;
    };
    if stroke.dash.is_none() {
        let sw = stroke.width.round().clamp(1.0, 100_000.0) as i32;
        let half = sw / 2;
        let lo = a0.min(a1);
        let span = (a0 - a1).abs();
        if vertical {
            fill_rect(
                rgb,
                width,
                height,
                pos - half,
                lo - half,
                sw,
                span + sw,
                stroke.color,
            );
        } else {
            fill_rect(
                rgb,
                width,
                height,
                lo - half,
                pos - half,
                span + sw,
                sw,
                stroke.color,
            );
        }
        return;
    }
    let (p0, p1) = if vertical {
        (
            (f64::from(pos), f64::from(a0)),
            (f64::from(pos), f64::from(a1)),
        )
    } else {
        (
            (f64::from(a0), f64::from(pos)),
            (f64::from(a1), f64::from(pos)),
        )
    };
    paint_dash_segment(rgb, width, height, p0, p1, &stroke);
}

fn table_has_explicit_cell_line(tbl: &Element) -> bool {
    table_has_named_cell_line(tbl, TABLE_ORTHO_LN)
}

fn table_has_named_cell_line(tbl: &Element, names: &[&str]) -> bool {
    tbl.element_children()
        .filter(|el| el.local_name() == "tr")
        .flat_map(|tr| tr.element_children())
        .filter(|el| el.local_name() == "tc")
        .any(|tc| {
            tc.child_by_local("tcPr")
                .is_some_and(|pr| names.iter().any(|name| pr.child_by_local(name).is_some()))
        })
}

fn should_paint_default_table_grid(tbl: &Element) -> bool {
    if let Some(pr) = tbl.child_by_local("tblPr") {
        if pr.child_by_local("tableStyle").is_some() {
            return false;
        }
        if let Some(id) = pr.child_by_local("tableStyleId") {
            // 内置 No Style, Table Grid 走默认网格分流；其它 tableStyleId 不加这套网格。
            if !is_builtin_table_grid_style(&id.text_content()) {
                return false;
            }
        }
    }
    !table_has_explicit_cell_line(tbl)
}

/// Medium Style 1 / 2 与 Table Grid 在回退时走同一套 2px、50% source-over 路径。
/// Style 1 只画外框和横向内线；Style 2 用 lt1/白且画完整横竖网格。
/// Style 1 与 Style 4 优先走原生网格，失败时回退到对应的主题槽网格。
fn medium_style_grid_stroke(
    pkg: &Package,
    tbl: &Element,
    style2: Option<MediumStyle2Look>,
    accent_s1: Option<[u8; 3]>,
    accent_s4: Option<[u8; 3]>,
) -> Option<([u8; 3], bool)> {
    if table_has_explicit_cell_line(tbl) {
        return None;
    }
    if let Some(color) = accent_s1 {
        return Some((color, false));
    }
    if let Some(color) = accent_s4 {
        return Some((color, true));
    }
    if style2.is_some() {
        return Some((
            theme_scheme_color(pkg, "lt1").unwrap_or([255, 255, 255]),
            true,
        ));
    }
    None
}

fn paint_default_table_grid(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    vertical_runs: &[Vec<(i32, i32)>],
    horizontal_runs: &[Vec<(i32, i32)>],
    color: [u8; 3],
    inner_verticals: bool,
) {
    if xs.len() < 2 || ys.len() < 2 {
        return;
    }
    let sw = dpi.px96_to_px_native(DEFAULT_TABLE_GRID_PX);
    if !paint_default_table_grid_gdi(
        rgb,
        width,
        height,
        xs,
        ys,
        sw,
        vertical_runs,
        horizontal_runs,
        color,
        inner_verticals,
    ) {
        paint_default_table_grid_sharp(
            rgb,
            width,
            height,
            xs,
            ys,
            sw,
            vertical_runs,
            horizontal_runs,
            color,
            inner_verticals,
        );
    }
}

fn default_grid_vertical_runs<T: Copy + PartialEq>(
    grid: &TableGrid<'_>,
    ys: &[T],
    edges: usize,
) -> Vec<Vec<(T, T)>> {
    if edges == 0 || ys.len() < 2 {
        return Vec::new();
    }
    (0..edges)
        .map(|edge| {
            runs_for_blocked_steps(ys, grid.cells.len(), |row| {
                merge_covers_vertical_edge(grid, row, edge)
            })
        })
        .collect()
}

fn default_grid_horizontal_runs<T: Copy + PartialEq>(
    grid: &TableGrid<'_>,
    xs: &[T],
    edges: usize,
) -> Vec<Vec<(T, T)>> {
    if edges == 0 || xs.len() < 2 {
        return Vec::new();
    }
    let cols = xs.len() - 1;
    (0..edges)
        .map(|edge| {
            runs_for_blocked_steps(xs, cols, |col| {
                merge_covers_horizontal_edge(grid, col, edge)
            })
        })
        .collect()
}

fn runs_for_blocked_steps<T: Copy + PartialEq>(
    edges: &[T],
    steps: usize,
    blocked: impl Fn(usize) -> bool,
) -> Vec<(T, T)> {
    let Some(&first) = edges.first() else {
        return Vec::new();
    };
    let mut runs = Vec::new();
    let mut start = None;
    for i in 0..steps {
        let p0 = edges.get(i).copied().unwrap_or(first);
        if blocked(i) {
            if let Some(s) = start.take() {
                if s != p0 {
                    runs.push((s, p0));
                }
            }
        } else if start.is_none() {
            start = Some(p0);
        }
    }
    if let Some(s) = start {
        let p1 = *edges.get(steps).or_else(|| edges.last()).unwrap_or(&s);
        if s != p1 {
            runs.push((s, p1));
        }
    }
    runs
}

fn table_grid_edges(origin: i32, spans: &[i64], dpi: RenderDpi) -> Vec<i32> {
    let mut edges = Vec::with_capacity(spans.len() + 1);
    edges.push(origin);
    let mut acc = 0i64;
    for &span in spans {
        acc = acc.saturating_add(span);
        edges.push(origin.saturating_add(emu_px(acc, dpi)));
    }
    edges
}

/// 行列尺寸先在 EMU 里累计，供 Medium Style 4 原生网格按实际画布分轴换算。
#[cfg(windows)]
fn table_grid_edges_emu(spans: &[i64]) -> Option<Vec<i64>> {
    let mut edges = Vec::with_capacity(spans.len() + 1);
    edges.push(0);
    let mut acc = 0i64;
    for &span in spans {
        if span < 0 {
            return None;
        }
        acc = acc.checked_add(span)?;
        edges.push(acc);
    }
    Some(edges)
}

/// 0.5 磅对应的 EMU。默认网格每条可见线段两端都沿线伸出这么长。
#[cfg(windows)]
const MEDIUM_STYLE4_GRID_EXT_EMU: i64 = 6350;
/// 1 磅对应的 EMU。
#[cfg(windows)]
const MEDIUM_STYLE4_GRID_PEN_EMU: f64 = 12700.0;

/// 仅 Windows、未组合、未旋转且未翻转的 Medium Style 4 走原生网格。
#[allow(clippy::too_many_arguments)]
fn try_paint_medium_style4_native_grid(
    pkg: &Package,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    col_emus: &[i64],
    row_emus: &[i64],
    grid: &TableGrid<'_>,
    color: [u8; 3],
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (
            pkg, rgb, width, height, dpi, xfrm, chain, col_emus, row_emus, grid, color,
        );
        false
    }
    #[cfg(windows)]
    {
        paint_medium_style4_native_grid_windows(
            pkg, rgb, width, height, dpi, xfrm, chain, col_emus, row_emus, grid, color,
        )
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn paint_medium_style4_native_grid_windows(
    pkg: &Package,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    col_emus: &[i64],
    row_emus: &[i64],
    grid: &TableGrid<'_>,
    color: [u8; 3],
) -> bool {
    if !chain.is_empty()
        || crate::xml::attr_is_true(xfrm, "flipH")
        || crate::xml::attr_is_true(xfrm, "flipV")
        || rot_radians(xfrm.attr("rot")).ok() != Some(0.0)
    {
        return false;
    }
    let Some((page_cx, page_cy)) = slide_page_emu(pkg) else {
        return false;
    };
    if page_cx <= 0 || page_cy <= 0 || width == 0 || height == 0 {
        return false;
    }
    let Some(xs) = table_grid_edges_emu(col_emus) else {
        return false;
    };
    let Some(ys) = table_grid_edges_emu(row_emus) else {
        return false;
    };
    if xs.len() < 2 || ys.len() < 2 || xs.len() != grid.cells.first().map(|r| r.len() + 1).unwrap_or(0)
    {
        return false;
    }
    let (origin_x, origin_y, _, _) = map_box(xfrm, chain);
    let scale_x = f64::from(width) / page_cx as f64;
    let scale_y = f64::from(height) / page_cy as f64;
    if !scale_x.is_finite() || !scale_y.is_finite() || scale_x <= 0.0 || scale_y <= 0.0 {
        return false;
    }
    let vertical_runs = default_grid_vertical_runs(grid, &ys, xs.len());
    let horizontal_runs = default_grid_horizontal_runs(grid, &xs, ys.len());
    let mut inner = Vec::new();
    let mut outer = Vec::new();
    // 先收集内线，再收集外框；每组都是先竖后横。
    if collect_medium_style4_grid_segs(
        &mut inner,
        &mut outer,
        origin_x,
        origin_y,
        &xs,
        &ys,
        &vertical_runs,
        &horizontal_runs,
        scale_x,
        scale_y,
    )
    .is_none()
    {
        return false;
    }
    inner.extend(outer);
    if inner.is_empty() {
        return false;
    }
    stroke_ms4_default_grid(rgb, width, height, dpi.get() as f32, color, &inner)
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn collect_medium_style4_grid_segs(
    inner: &mut Vec<(f32, f32, f32, f32, f32)>,
    outer: &mut Vec<(f32, f32, f32, f32, f32)>,
    origin_x: i64,
    origin_y: i64,
    xs: &[i64],
    ys: &[i64],
    vertical_runs: &[Vec<(i64, i64)>],
    horizontal_runs: &[Vec<(i64, i64)>],
    scale_x: f64,
    scale_y: f64,
) -> Option<()> {
    let v_width = (MEDIUM_STYLE4_GRID_PEN_EMU * scale_x) as f32;
    let h_width = (MEDIUM_STYLE4_GRID_PEN_EMU * scale_y) as f32;
    for (i, &x) in xs.iter().enumerate() {
        let dest = if i == 0 || i + 1 == xs.len() {
            &mut *outer
        } else {
            &mut *inner
        };
        let Some(runs) = vertical_runs.get(i) else {
            continue;
        };
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            let x = (origin_x.checked_add(x)? as f64 * scale_x) as f32;
            let y0 = origin_y.checked_add(a.checked_sub(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            let y1 = origin_y.checked_add(b.checked_add(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            dest.push((x, (y0 as f64 * scale_y) as f32, x, (y1 as f64 * scale_y) as f32, v_width));
        }
    }
    for (i, &y) in ys.iter().enumerate() {
        let dest = if i == 0 || i + 1 == ys.len() {
            &mut *outer
        } else {
            &mut *inner
        };
        let Some(runs) = horizontal_runs.get(i) else {
            continue;
        };
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            let y = (origin_y.checked_add(y)? as f64 * scale_y) as f32;
            let x0 = origin_x.checked_add(a.checked_sub(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            let x1 = origin_x.checked_add(b.checked_add(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            dest.push(((x0 as f64 * scale_x) as f32, y, (x1 as f64 * scale_x) as f32, y, h_width));
        }
    }
    Some(())
}

/// 4／3 磅对应的 EMU。Medium Style 1 的 lastRow 实条厚度。
#[cfg(windows)]
const MEDIUM_STYLE1_LAST_ROW_BAR_EMU: f64 = 12700.0 * 4.0 / 3.0;
/// lastRow 两条实条中心相对格线的偏移，单位 EMU。
#[cfg(windows)]
const MEDIUM_STYLE1_LAST_ROW_BAR_OFF_EMU: f64 = 12700.0 * 4.0 / 3.0;

/// 把 EMU 按 59.8 归一化页尺寸换到当前画布的整像素，供中间画布上的表格填色使用。
#[cfg(windows)]
fn ms1_canvas_px(emu: i64, canvas: u32, master: i64) -> Option<i32> {
    if master <= 0 {
        return None;
    }
    let px = round_div(
        i128::from(emu) * i128::from(canvas) * i128::from(MASTER_UNITS),
        i128::from(master) * i128::from(EMU_PER_INCH),
    );
    i32::try_from(px).ok()
}

#[cfg(windows)]
fn ms1_intermediate_table_edges(
    xfrm: &Element,
    col_emus: &[i64],
    row_emus: &[i64],
    geom: CoverGeom,
) -> Option<(Vec<i32>, Vec<i32>)> {
    let (origin_x, origin_y, _, _) = map_box(xfrm, &[]);
    let edges = |spans, origin: i64, size, master| {
        table_grid_edges_emu(spans)?
            .into_iter()
            .map(|edge| ms1_canvas_px(origin.checked_add(edge)?, size, master))
            .collect::<Option<Vec<_>>>()
    };
    Some((
        edges(col_emus, origin_x, geom.iw, geom.mw)?,
        edges(row_emus, origin_y, geom.ih, geom.mh)?,
    ))
}

#[cfg(windows)]
fn table_grid_has_merge(grid: &TableGrid<'_>) -> bool {
    grid.spans
        .iter()
        .any(|span| span.row_span > 1 || span.col_span > 1)
}

#[cfg(windows)]
fn table_has_diagonal_line(tbl: &Element) -> bool {
    table_has_named_cell_line(tbl, &["lnTlToBr", "lnBlToTr"])
}

/// 仅 Windows、未组合、未旋转、未翻转、无合并且中间画布与输出同大，或正在中间画布上绘制时，Medium Style 1 走原生网格。
#[allow(clippy::too_many_arguments)]
fn try_paint_medium_style1_native_grid(
    pkg: &Package,
    tbl: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    col_emus: &[i64],
    row_emus: &[i64],
    grid: &TableGrid<'_>,
    color: [u8; 3],
    last_row: bool,
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (
            pkg, tbl, rgb, width, height, dpi, xfrm, chain, col_emus, row_emus, grid, color,
            last_row,
        );
        false
    }
    #[cfg(windows)]
    {
        let Some(geom) = slide_page_emu(pkg).and_then(|(cx, cy)| cover_geom(cx, cy, width, height))
        else {
            return false;
        };
        if (geom.iw, geom.ih) != (width, height) {
            return false;
        }
        paint_medium_style1_native_grid_windows(
            tbl, rgb, width, height, dpi, xfrm, chain, col_emus, row_emus, grid, color,
            last_row, geom,
        )
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn paint_medium_style1_native_grid_windows(
    tbl: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    col_emus: &[i64],
    row_emus: &[i64],
    grid: &TableGrid<'_>,
    color: [u8; 3],
    last_row: bool,
    geom: CoverGeom,
) -> bool {
    if !chain.is_empty()
        || crate::xml::attr_is_true(xfrm, "flipH")
        || crate::xml::attr_is_true(xfrm, "flipV")
        || rot_radians(xfrm.attr("rot")).ok() != Some(0.0)
        || table_grid_has_merge(grid)
        || table_has_diagonal_line(tbl)
    {
        return false;
    }
    if geom.mw <= 0 || geom.mh <= 0 || width == 0 || height == 0 {
        return false;
    }
    let Some(xs) = table_grid_edges_emu(col_emus) else {
        return false;
    };
    let Some(ys) = table_grid_edges_emu(row_emus) else {
        return false;
    };
    if xs.len() < 2 || ys.len() < 2 || xs.len() != grid.cells.first().map(|r| r.len() + 1).unwrap_or(0)
    {
        return false;
    }
    let (origin_x, origin_y, _, _) = map_box(xfrm, chain);
    let scale_x =
        f64::from(width) * MASTER_UNITS as f64 / (geom.mw as f64 * EMU_PER_INCH as f64);
    let scale_y =
        f64::from(height) * MASTER_UNITS as f64 / (geom.mh as f64 * EMU_PER_INCH as f64);
    if !scale_x.is_finite() || !scale_y.is_finite() || scale_x <= 0.0 || scale_y <= 0.0 {
        return false;
    }
    let horizontal_runs = default_grid_horizontal_runs(grid, &xs, ys.len());
    let vertical_runs = default_grid_vertical_runs(grid, &ys, xs.len());
    let mut segs = Vec::new();
    if collect_medium_style1_grid_segs(
        &mut segs,
        origin_x,
        origin_y,
        &xs,
        &ys,
        &vertical_runs,
        &horizontal_runs,
        scale_x,
        scale_y,
        last_row,
    )
    .is_none()
    {
        return false;
    }
    if segs.is_empty() {
        return false;
    }
    stroke_ms4_default_grid(rgb, width, height, dpi.get() as f32, color, &segs)
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn collect_medium_style1_grid_segs(
    segs: &mut Vec<(f32, f32, f32, f32, f32)>,
    origin_x: i64,
    origin_y: i64,
    xs: &[i64],
    ys: &[i64],
    vertical_runs: &[Vec<(i64, i64)>],
    horizontal_runs: &[Vec<(i64, i64)>],
    scale_x: f64,
    scale_y: f64,
    last_row: bool,
) -> Option<()> {
    let v_width = (MEDIUM_STYLE4_GRID_PEN_EMU * scale_x) as f32;
    let h_width = (MEDIUM_STYLE4_GRID_PEN_EMU * scale_y) as f32;
    let bar_width = (MEDIUM_STYLE1_LAST_ROW_BAR_EMU * scale_y) as f32;
    let last_inner = ys.len().saturating_sub(2);
    // 先画内横线。lastRow 打开时，末行顶边改画两条 4／3 磅实条。
    for (i, &y) in ys.iter().enumerate() {
        if i == 0 || i + 1 == ys.len() {
            continue;
        }
        let Some(runs) = horizontal_runs.get(i) else {
            continue;
        };
        if last_row && i == last_inner && ys.len() >= 3 {
            for &off in &[
                -MEDIUM_STYLE1_LAST_ROW_BAR_OFF_EMU,
                MEDIUM_STYLE1_LAST_ROW_BAR_OFF_EMU,
            ] {
                let y_bar = origin_y as f64 + y as f64 + off;
                let y_dev = (y_bar * scale_y) as f32;
                for &(a, b) in runs {
                    if a == b {
                        continue;
                    }
                    let x0 = origin_x.checked_add(a.checked_sub(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
                    let x1 = origin_x.checked_add(b.checked_add(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
                    segs.push((
                        (x0 as f64 * scale_x) as f32,
                        y_dev,
                        (x1 as f64 * scale_x) as f32,
                        y_dev,
                        bar_width,
                    ));
                }
            }
            continue;
        }
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            let y = (origin_y.checked_add(y)? as f64 * scale_y) as f32;
            let x0 = origin_x.checked_add(a.checked_sub(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            let x1 = origin_x.checked_add(b.checked_add(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            segs.push((
                (x0 as f64 * scale_x) as f32,
                y,
                (x1 as f64 * scale_x) as f32,
                y,
                h_width,
            ));
        }
    }
    // 再画外框竖边，最后画外框横边。不画内竖线。
    for &i in &[0usize, xs.len() - 1] {
        let Some(runs) = vertical_runs.get(i) else {
            continue;
        };
        let x = (origin_x.checked_add(xs[i])? as f64 * scale_x) as f32;
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            let y0 = origin_y.checked_add(a.checked_sub(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            let y1 = origin_y.checked_add(b.checked_add(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            segs.push((
                x,
                (y0 as f64 * scale_y) as f32,
                x,
                (y1 as f64 * scale_y) as f32,
                v_width,
            ));
        }
    }
    for &i in &[0usize, ys.len() - 1] {
        let Some(runs) = horizontal_runs.get(i) else {
            continue;
        };
        let y = (origin_y.checked_add(ys[i])? as f64 * scale_y) as f32;
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            let x0 = origin_x.checked_add(a.checked_sub(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            let x1 = origin_x.checked_add(b.checked_add(MEDIUM_STYLE4_GRID_EXT_EMU)?)?;
            segs.push((
                (x0 as f64 * scale_x) as f32,
                y,
                (x1 as f64 * scale_x) as f32,
                y,
                h_width,
            ));
        }
    }
    Some(())
}

#[cfg(windows)]
fn table_cell_has_text(tc: &Element) -> bool {
    tc.child_by_local("txBody").is_some_and(|tx| {
        tx.element_children().any(|p| {
            p.local_name() == "p" && p.text_content().chars().any(|ch| !ch.is_whitespace())
        })
    })
}

/// 无填充、无描边、无可见文字的空文本框不构成中间前景。
#[cfg(windows)]
fn invisible_empty_textbox(sp: &Element) -> bool {
    let Some(sp_pr) = sp.child_by_local("spPr") else {
        return false;
    };
    if sp_pr.child_by_local("noFill").is_none()
        || sp_pr.child_by_local("ln").is_none()
        || uses_bg_fill(sp)
        || sp.child_by_local("style").is_some()
        || sp_pr.element_children().any(|el| {
            !matches!(el.local_name(), "xfrm" | "prstGeom" | "noFill" | "ln")
        })
    {
        return false;
    }
    if !line_is_clear(sp_pr) {
        return false;
    }
    if let Some(xfrm) = sp_pr.child_by_local("xfrm") {
        if !xfrm_untransformed(xfrm) {
            return false;
        }
    }
    !sp.child_by_local("txBody").is_some_and(|tx| {
        tx.element_children().any(|p| {
            p.local_name() == "p" && p.text_content().chars().any(|ch| !ch.is_whitespace())
        })
    })
}

/// 纯色底、无字、单张 Medium Style 1 表，且没有其它前景时，返回该表所在的 graphicFrame。
#[cfg(windows)]
fn ms1_textless_single_table_frame(slide: &Element) -> Option<&Element> {
    let tree = slide
        .child_by_local("cSld")
        .and_then(|c| c.child_by_local("spTree"))?;
    let mut found = None;
    for child in tree.element_children() {
        if object_is_hidden(child) {
            continue;
        }
        match child.local_name() {
            "nvGrpSpPr" | "grpSpPr" | "extLst" => {}
            "sp" => {
                if !invisible_empty_textbox(child) {
                    return None;
                }
            }
            "graphicFrame" => {
                if found.is_some() {
                    return None;
                }
                let tbl = child
                    .child_by_local("graphic")
                    .and_then(|g| g.child_by_local("graphicData"))
                    .and_then(|d| d.child_by_local("tbl"))?;
                if medium_style1_look(tbl).is_none()
                    || table_has_explicit_cell_line(tbl)
                    || table_has_diagonal_line(tbl)
                {
                    return None;
                }
                if tbl
                    .element_children()
                    .filter(|el| el.local_name() == "tr")
                    .flat_map(|tr| tr.element_children())
                    .filter(|el| el.local_name() == "tc")
                    .any(|tc| {
                        table_cell_has_text(tc)
                            || tc.child_by_local("tcPr").is_some_and(|pr| {
                                pr.element_children().any(|el| {
                                    matches!(
                                        el.local_name(),
                                        "solidFill" | "gradFill" | "pattFill" | "blipFill" | "grpFill"
                                    )
                                })
                            })
                    })
                {
                    return None;
                }
                let xfrm = child.child_by_local("xfrm")?;
                if !xfrm_untransformed(xfrm) {
                    return None;
                }
                found = Some(child);
            }
            _ => return None,
        }
    }
    found
}

/// 显式 Table Grid 用幻灯片映射后的 tx1；没有样式引用时用黑色。
fn default_table_grid_native_color(pkg: &Package, part: &str, tbl: &Element) -> Option<[u8; 3]> {
    if !should_paint_default_table_grid(tbl) {
        return None;
    }
    let styled = tbl
        .child_by_local("tblPr")
        .and_then(|pr| pr.child_by_local("tableStyleId"))
        .is_some();
    if styled {
        scheme_rgb_val(pkg, part, "tx1")
    } else {
        Some([0, 0, 0])
    }
}

#[cfg(windows)]
fn table_grid_has_text_or_cell_fill(tbl: &Element) -> bool {
    tbl.element_children()
        .filter(|el| el.local_name() == "tr")
        .flat_map(|tr| tr.element_children())
        .filter(|el| el.local_name() == "tc")
        .any(|tc| {
            table_cell_has_text(tc)
                || tc.child_by_local("tcPr").is_some_and(|pr| {
                    pr.element_children().any(|el| {
                        matches!(
                            el.local_name(),
                            "solidFill" | "gradFill" | "pattFill" | "blipFill" | "grpFill"
                        )
                    })
                })
        })
}

#[cfg(windows)]
fn table_grid_has_merge_attr(tbl: &Element) -> bool {
    tbl.element_children()
        .filter(|el| el.local_name() == "tr")
        .flat_map(|tr| tr.element_children())
        .filter(|el| el.local_name() == "tc")
        .any(|tc| {
            tc.attr_local("gridSpan")
                .and_then(|raw| raw.parse::<usize>().ok())
                .is_some_and(|n| n > 1)
                || tc
                    .attr_local("rowSpan")
                    .and_then(|raw| raw.parse::<usize>().ok())
                    .is_some_and(|n| n > 1)
                || matches!(tc.attr_local("hMerge"), Some("1" | "true" | "TRUE"))
                || matches!(tc.attr_local("vMerge"), Some("1" | "true" | "TRUE"))
        })
}

/// 纯色底、无字、单张默认 Table Grid 表，且没有其它前景时，返回该表所在的 graphicFrame。
#[cfg(windows)]
fn table_grid_textless_single_table_frame(slide: &Element) -> Option<&Element> {
    let tree = slide
        .child_by_local("cSld")
        .and_then(|c| c.child_by_local("spTree"))?;
    let mut found = None;
    for child in tree.element_children() {
        if object_is_hidden(child) {
            continue;
        }
        match child.local_name() {
            "nvGrpSpPr" | "grpSpPr" | "extLst" => {}
            "sp" => {
                if !invisible_empty_textbox(child) {
                    return None;
                }
            }
            "graphicFrame" => {
                if found.is_some() {
                    return None;
                }
                let tbl = child
                    .child_by_local("graphic")
                    .and_then(|g| g.child_by_local("graphicData"))
                    .and_then(|d| d.child_by_local("tbl"))?;
                if !should_paint_default_table_grid(tbl)
                    || table_grid_has_text_or_cell_fill(tbl)
                    || table_grid_has_merge_attr(tbl)
                {
                    return None;
                }
                let xfrm = child.child_by_local("xfrm")?;
                if !xfrm_untransformed(xfrm) {
                    return None;
                }
                found = Some(child);
            }
            _ => return None,
        }
    }
    found
}

/// 仅 Windows、未组合、未旋转、未翻转、无合并且中间画布与输出同大，或正在中间画布上绘制时，默认 Table Grid 走原生网格。
#[allow(clippy::too_many_arguments)]
fn try_paint_table_grid_native(
    pkg: &Package,
    part: &str,
    tbl: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    col_emus: &[i64],
    row_emus: &[i64],
    grid: &TableGrid<'_>,
    color: [u8; 3],
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (
            pkg, part, tbl, rgb, width, height, dpi, xfrm, chain, col_emus, row_emus, grid, color,
        );
        false
    }
    #[cfg(windows)]
    {
        let Ok(slide) = super::list_pin::parse_part(pkg, part) else {
            return false;
        };
        if table_grid_textless_single_table_frame(&slide.root).is_none() {
            return false;
        }
        if resolve_opaque_solid_background(pkg, part, &slide.root)
            .ok()
            .flatten()
            .is_none()
        {
            return false;
        }
        if inherited_trees_are_empty(pkg, part, &slide.root).ok() != Some(true) {
            return false;
        }
        let Some(geom) = slide_page_emu(pkg).and_then(|(cx, cy)| cover_geom(cx, cy, width, height))
        else {
            return false;
        };
        if (geom.iw, geom.ih) != (width, height) {
            return false;
        }
        paint_table_grid_native_windows(
            tbl, rgb, width, height, dpi, xfrm, chain, col_emus, row_emus, grid, color, geom,
        )
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn paint_table_grid_native_windows(
    tbl: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    xfrm: &Element,
    chain: &[super::layout_check::GroupXfrm],
    col_emus: &[i64],
    row_emus: &[i64],
    grid: &TableGrid<'_>,
    color: [u8; 3],
    geom: CoverGeom,
) -> bool {
    if !chain.is_empty()
        || crate::xml::attr_is_true(xfrm, "flipH")
        || crate::xml::attr_is_true(xfrm, "flipV")
        || rot_radians(xfrm.attr("rot")).ok() != Some(0.0)
        || table_grid_has_merge(grid)
        || table_has_diagonal_line(tbl)
        || table_grid_has_text_or_cell_fill(tbl)
    {
        return false;
    }
    if geom.mw <= 0 || geom.mh <= 0 || width == 0 || height == 0 {
        return false;
    }
    let Some(xs) = table_grid_edges_emu(col_emus) else {
        return false;
    };
    let Some(ys) = table_grid_edges_emu(row_emus) else {
        return false;
    };
    if xs.len() < 2 || ys.len() < 2 || xs.len() != grid.cells.first().map(|r| r.len() + 1).unwrap_or(0)
    {
        return false;
    }
    let (origin_x, origin_y, _, _) = map_box(xfrm, chain);
    let scale_x = f64::from(width) * MASTER_UNITS as f64 / (geom.mw as f64 * EMU_PER_INCH as f64);
    let scale_y = f64::from(height) * MASTER_UNITS as f64 / (geom.mh as f64 * EMU_PER_INCH as f64);
    if !scale_x.is_finite() || !scale_y.is_finite() || scale_x <= 0.0 || scale_y <= 0.0 {
        return false;
    }
    let vertical_runs = default_grid_vertical_runs(grid, &ys, xs.len());
    let horizontal_runs = default_grid_horizontal_runs(grid, &xs, ys.len());
    let mut inner = Vec::new();
    let mut outer = Vec::new();
    if collect_medium_style4_grid_segs(
        &mut inner,
        &mut outer,
        origin_x,
        origin_y,
        &xs,
        &ys,
        &vertical_runs,
        &horizontal_runs,
        scale_x,
        scale_y,
    )
    .is_none()
    {
        return false;
    }
    inner.extend(outer);
    if inner.is_empty() {
        return false;
    }
    stroke_ms4_default_grid(rgb, width, height, dpi.get() as f32, color, &inner)
}

fn paint_default_table_grid_gdi(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    sw: i32,
    vertical_runs: &[Vec<(i32, i32)>],
    horizontal_runs: &[Vec<(i32, i32)>],
    color: [u8; 3],
    inner_verticals: bool,
) -> bool {
    let x0 = xs[0];
    let x1 = xs[xs.len() - 1];
    let y0 = ys[0];
    let y1 = ys[ys.len() - 1];
    let mut ok = true;
    // 每条网格线单独描一次：交点是两次 50% 叠色，不能用闭合折线一次覆盖。
    // 横向合并内部的竖向内线按行断开，不穿过合并区。
    // Medium Style 1 官方不画竖向内线，只留下外框和横向内线。
    for (i, &x) in xs.iter().enumerate() {
        if !inner_verticals && i > 0 && i + 1 < xs.len() {
            continue;
        }
        // vertical_runs 为空切片：没有合并信息，整条竖线（无合并灰边不变）。
        // 某条边对应空段列表：该竖线在表内全部被横向合并挡住，不画。
        let full = [(y0, y1)];
        let runs: &[(i32, i32)] = if vertical_runs.is_empty() {
            &full
        } else if i < vertical_runs.len() {
            vertical_runs[i].as_slice()
        } else {
            &full
        };
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            ok &= fill_device_line(x, a, x, b, sw, |px, py, cov| {
                blend_half_color(rgb, width, height, px, py, color, cov)
            });
        }
    }
    for (i, &y) in ys.iter().enumerate() {
        let full = [(x0, x1)];
        let runs: &[(i32, i32)] = if horizontal_runs.is_empty() {
            &full
        } else if i < horizontal_runs.len() {
            horizontal_runs[i].as_slice()
        } else {
            &full
        };
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            ok &= fill_device_line(a, y, b, y, sw, |px, py, cov| {
                blend_half_color(rgb, width, height, px, py, color, cov)
            });
        }
    }
    ok
}

fn paint_default_table_grid_sharp(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    sw: i32,
    vertical_runs: &[Vec<(i32, i32)>],
    horizontal_runs: &[Vec<(i32, i32)>],
    color: [u8; 3],
    inner_verticals: bool,
) {
    let y0 = ys[0];
    let y1 = ys[ys.len() - 1];
    let x0 = xs[0];
    let x1 = xs[xs.len() - 1];
    let inset = (sw - 1).max(0);
    for (i, &x) in xs.iter().enumerate() {
        if !inner_verticals && i > 0 && i + 1 < xs.len() {
            continue;
        }
        let full = vec![(y0, y1)];
        let runs = if vertical_runs.is_empty() {
            &full
        } else if i < vertical_runs.len() {
            &vertical_runs[i]
        } else {
            &full
        };
        for &(a, b) in runs.iter() {
            if a == b {
                continue;
            }
            // 表顶仍向上加粗；合并断开处不伸进合并区。
            let top = if a == y0 { a - inset } else { a };
            for py in top..=b {
                for px in (x - inset)..=x {
                    blend_half_color(rgb, width, height, px, py, color, 255);
                }
            }
        }
    }
    for (i, &y) in ys.iter().enumerate() {
        let full = vec![(x0, x1)];
        let runs = if horizontal_runs.is_empty() {
            &full
        } else if i < horizontal_runs.len() {
            &horizontal_runs[i]
        } else {
            &full
        };
        for &(a, b) in runs.iter() {
            if a == b {
                continue;
            }
            let left = if a == x0 { a - inset } else { a };
            for px in left..=b {
                for py in (y - inset)..=y {
                    blend_half_color(rgb, width, height, px, py, color, 255);
                }
            }
        }
    }
}

fn blend_half_color(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [u8; 3],
    cov: u8,
) {
    let alpha = ((u16::from(cov) * 128 + 127) / 255) as u8;
    blend_src_over(rgb, width, height, x, y, color, alpha);
}

/// PowerPoint 中等样式 2 - 强调 1。包里通常只有这个 GUID，样式正文不在部件里。
/// MS-OE376 内置 Medium Style 2 家族：底样式用 dk1，Accent 1–6 把 dk1 换成对应 accent。
const MEDIUM_STYLE_2_SCHEMES: &[(&str, &str)] = &[
    ("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}", "accent1"),
    ("{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}", "accent2"),
    ("{F5AB1C69-6EDB-4FF4-983F-18BD219EF322}", "accent3"),
    ("{00A15C55-8517-42AA-B614-E9B94910E393}", "accent4"),
    ("{7DF18680-E054-41AD-8BC1-D1AEF772440D}", "accent5"),
    ("{93296810-A885-4BE3-A3E7-6D5BEEA58F35}", "accent6"),
    ("{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}", "dk1"),
];

fn medium_style2_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_2_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

/// MS-OE376 Medium Style 1：底样式用 dk1，Accent 1–6 把 dk1 换成对应 accent。
/// 官方锁定：表头等于主题槽本色；正文带是 80% 线性 sRGB tint 与白；无表头/末行白条。
/// firstCol / lastRow / lastCol 不改填色。
/// 无单元格显式边线时，Windows 原生路径画 1 磅主题槽网格；未覆盖时回退 2px、50% 路径。
const MEDIUM_STYLE_1_SCHEMES: &[(&str, &str)] = &[
    ("{B301B821-A1FF-4177-AEE7-76D212191A09}", "accent1"),
    ("{9DCAF9ED-07DC-4A11-8D7F-57B35C25682E}", "accent2"),
    ("{1FECB4D8-DB02-4DC6-A0A2-4F2EBAE1DC90}", "accent3"),
    ("{1E171933-4619-4E11-9A3F-F7608DF75F80}", "accent4"),
    ("{FABFCF23-3B69-468F-B69F-88F6DE6A72F2}", "accent5"),
    ("{10A1B5D5-9B99-4C35-A422-299274C87663}", "accent6"),
    ("{793D81CF-94F2-401A-BA57-92F5A7B2D0C5}", "dk1"),
];

fn medium_style1_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_1_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

/// MS-OE376 Medium Style 4：底样式用 dk1，Accent 1–6 把 dk1 换成对应 accent。
/// 官方锁定（firstRow+bandRow）：表头是 80% tint，正文带是 60% / 80%；无白条。
/// firstCol / lastRow / lastCol 不改填色。未导出的 firstRow=0 或 bandRow=0 不发明。
/// 无单元格显式边线时，Windows 未组合且未旋转翻转走原生 1 磅网格；否则回退 2px、50% 路径。
const MEDIUM_STYLE_4_SCHEMES: &[(&str, &str)] = &[
    ("{69CF1AB2-1976-4502-BF36-3FF5EA218861}", "accent1"),
    ("{8A107856-5554-42FB-B03E-39F5DBC370BA}", "accent2"),
    ("{0505E3EF-67EA-436B-97B2-0124C06EBD24}", "accent3"),
    ("{C4B1156A-380E-4F78-BDF5-A606A8083BF9}", "accent4"),
    ("{22838BEF-8BB2-4498-84A7-C5851F593DF1}", "accent5"),
    ("{16D9F66E-5EB9-4882-86FB-DCBF35E3C3E4}", "accent6"),
    ("{D7AC3CCA-C797-4891-BE02-D94E43425B78}", "dk1"),
];

fn medium_style4_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_4_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

/// MS-OE376 Dark Style 2 底样式。官方锁定：表头等于 dk1 本色，正文带是已有 60%/80% 线性 sRGB tint，无白条。
/// firstCol / lastRow / lastCol 不改填色。双槽 Accent 变体不发明。
const DARK_STYLE_2_SCHEMES: &[(&str, &str, &str)] = &[
    // MS-OE376: 底样式两槽都是 dk1；Accent 变体表头/正文用一对 accent，末行顶边仍是 dk1。
    ("{5202B0CA-FC54-4496-8BCA-5EF66A818D29}", "dk1", "dk1"),
    (
        "{0660B408-B3CF-4A94-85FC-2B1E0A45F4A2}",
        "accent2",
        "accent1",
    ),
    (
        "{91EBBBCC-DAD2-459C-BE2E-F6DE35CF9A28}",
        "accent4",
        "accent3",
    ),
    (
        "{46F890A9-2807-4EBB-B81D-B2AA78EC7F39}",
        "accent6",
        "accent5",
    ),
];

fn dark_style2_scheme(id: &str) -> Option<(&'static str, &'static str)> {
    let id = id.trim();
    DARK_STYLE_2_SCHEMES
        .iter()
        .find(|(guid, _, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, header, body)| (*header, *body))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DarkStyle2Colors {
    header: [u8; 3],
    body: [u8; 3],
    bar: [u8; 3],
}

/// MS-OE376 Light Style 1：底样式用 tx1/dk1，Accent 1–6 把 tx1 换成对应 accent。
/// 官方锁定（firstRow+bandRow）：表头和奇数正文行不填色（露出页底）；
/// 偶数正文行把主题槽以 20%（alpha=20000）sRGB source-over 叠在已有页底上。
/// 无单元格显式边线时，复用已有 2px、50% source-over 网格，颜色为主题槽，
/// 只画上下外框横线和表头底边横线，不画竖线，也不画其它横向内线。
/// firstRow=0 / bandRow=0、firstCol / lastRow / lastCol 以及 Themed 家族不发明。
/// Dark Style 1 见各自方案，不走这条横线网格。
/// Medium Style 3 见各自方案，不走这条横线网格。
/// Light Style 2 / 3 见各自方案，不走这条横线网格。
const LIGHT_STYLE_1_SCHEMES: &[(&str, &str)] = &[
    ("{3B4B98B0-60AC-42C2-AFA5-B58CD77FA1E5}", "accent1"),
    ("{0E3FDE45-AF77-4B5C-9715-49D594BDF05E}", "accent2"),
    ("{C083E6E3-FA7D-4D7B-A595-EF9225AFEA82}", "accent3"),
    ("{D27102A9-8310-4765-A935-A1911B00CA55}", "accent4"),
    ("{5FD0F851-EC5A-4D38-B0AD-8093EC10F338}", "accent5"),
    ("{68D230F3-CF80-4859-8CE7-A43EE81993B5}", "accent6"),
    ("{9D7B26C5-4107-4FEC-AEDC-1716B250A1EF}", "dk1"),
];

const LIGHT_STYLE_1_BAND_ALPHA: u8 = 51; // 20% = OOXML alpha 20000

fn light_style1_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    LIGHT_STYLE_1_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

struct MinorFonts {
    latin: String,
    ea: String,
}

fn minor_fonts(pkg: &Package) -> MinorFonts {
    let mut fonts = MinorFonts {
        latin: "Calibri".to_string(),
        ea: "微软雅黑".to_string(),
    };
    let Ok(bytes) = pkg
        .get("/ppt/theme/theme1.xml")
        .or_else(|_| pkg.get("/word/theme/theme1.xml"))
    else {
        return fonts;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return fonts;
    };
    let Some(minor) = doc
        .root
        .child_by_local("themeElements")
        .and_then(|el| el.child_by_local("fontScheme"))
        .and_then(|el| el.child_by_local("minorFont"))
    else {
        return fonts;
    };
    if let Some(name) = named_typeface(minor, "latin") {
        fonts.latin = name;
    }
    if let Some(name) = named_typeface(minor, "ea") {
        fonts.ea = name;
    }
    fonts
}

fn named_typeface(parent: &Element, slot: &str) -> Option<String> {
    let name = parent
        .child_by_local(slot)?
        .attr("typeface")?
        .trim()
        .to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[derive(Clone, Copy)]
struct MediumStyle2Look {
    first_row: bool,
    band_row: bool,
    first_col: bool,
    last_row: bool,
    last_col: bool,
    band_col: bool,
}

fn medium_style2_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style2_scheme)
}

fn medium_style1_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style1_scheme)
}

fn medium_style4_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style4_scheme)
}

fn dark_style2_known_id(id: &str) -> Option<&'static str> {
    dark_style2_scheme(id).map(|_| "dk2")
}

fn dark_style2_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, dark_style2_known_id)
}

fn light_style1_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, light_style1_scheme)
}

fn light_style2_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, light_style2_scheme)
}

fn light_style3_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, light_style3_scheme)
}

fn medium_style3_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style3_scheme)
}

fn dark_style1_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, dark_style1_scheme)
}

fn table_style_look(
    tbl: &Element,
    scheme: fn(&str) -> Option<&'static str>,
) -> Option<MediumStyle2Look> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    let _ = scheme(&id)?;
    Some(MediumStyle2Look {
        first_row: matches!(pr.attr("firstRow"), Some("1" | "true")),
        band_row: matches!(pr.attr("bandRow"), Some("1" | "true")),
        first_col: matches!(pr.attr("firstCol"), Some("1" | "true")),
        last_row: matches!(pr.attr("lastRow"), Some("1" | "true")),
        last_col: matches!(pr.attr("lastCol"), Some("1" | "true")),
        band_col: matches!(pr.attr("bandCol"), Some("1" | "true")),
    })
}

fn theme_scheme_color(pkg: &Package, name: &str) -> Option<[u8; 3]> {
    let bytes = pkg.get("/ppt/theme/theme1.xml").ok()?;
    let doc = crate::xml::parse(bytes).ok()?;
    theme_color(&doc.root, name)
}

fn theme_accent1(pkg: &Package) -> Option<[u8; 3]> {
    theme_scheme_color(pkg, "accent1")
}

fn medium_style2_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    theme_scheme_color(pkg, medium_style2_scheme(&id)?)
}
fn medium_style1_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    theme_scheme_color(pkg, medium_style1_scheme(&id)?)
}

fn medium_style4_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    theme_scheme_color(pkg, medium_style4_scheme(&id)?)
}

fn dark_style2_colors(pkg: &Package, tbl: &Element) -> Option<DarkStyle2Colors> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    let (header_slot, body_slot) = dark_style2_scheme(&id)?;
    Some(DarkStyle2Colors {
        header: theme_scheme_color(pkg, header_slot)?,
        body: theme_scheme_color(pkg, body_slot)?,
        bar: theme_scheme_color(pkg, "dk1")?,
    })
}

fn light_style1_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, light_style1_scheme(&id)?)
}

/// Light Style 2：官方 firstRow+bandRow 表头填主题槽本色，正文即使打开 bandRow 也不填色。
/// 无单元格显式边线时，网格复用已有 2px、50% 主题槽路径，拓扑与 Medium Style 1 相同：
/// 外框和全部横线，不画竖向内线。表头在 run 没写字色时用白色。
/// firstRow=0 / bandRow=0、firstCol / lastRow / lastCol / bandCol 不发明。
const LIGHT_STYLE_2_SCHEMES: &[(&str, &str)] = &[
    ("{69012ECD-51FC-41F1-AA8D-1B2483CD663E}", "accent1"),
    ("{72833802-FEF1-4C79-8D5D-14CF1EAF98D9}", "accent2"),
    ("{F2DE63D5-997A-4646-A377-4702673A728D}", "accent3"),
    ("{17292A2E-F333-43FB-9621-5CBBE7FDCDCB}", "accent4"),
    ("{5A111915-BE36-4E01-A7E5-04B1672EAD32}", "accent5"),
    ("{912C8C85-51F0-491E-9774-3900AFEF0FD7}", "accent6"),
    ("{7E9639D4-E3E2-4D34-9284-5A2195B3D0D7}", "dk1"),
];

fn light_style2_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    LIGHT_STYLE_2_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn light_style2_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, light_style2_scheme(&id)?)
}

/// Light Style 3：官方 firstRow+bandRow 填色与 Light Style 1 相同（表头不填，偶数正文行 20% 叠色）。
/// 网格复用已有 2px、50% 主题槽完整横竖路径；另在表头底边以格线为中线画 2 像素主题槽本色实条，
/// 覆盖该处原 50% 网格。表头字色仍黑。firstRow=0 / bandRow=0 以及其它旗标不发明。
const LIGHT_STYLE_3_SCHEMES: &[(&str, &str)] = &[
    ("{BC89EF96-8CEA-46FF-86C4-4CE0E7609802}", "accent1"),
    ("{5DA37D80-6434-44D0-A028-1B22A696006F}", "accent2"),
    ("{8799B23B-EC83-4686-B30A-512413B5E67A}", "accent3"),
    ("{ED083AE6-46FA-4A59-8FB0-9F97EB10719F}", "accent4"),
    ("{BDBED569-4797-4DF1-A0F4-6AAB3CD982D8}", "accent5"),
    ("{E8B1032C-EA38-4F05-BA0D-38AFFFC7BED3}", "accent6"),
    ("{616DA210-FB5B-4158-B5E0-FEB733F419BA}", "dk1"),
];

fn light_style3_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    LIGHT_STYLE_3_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn light_style3_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, light_style3_scheme(&id)?)
}

fn srgb8_to_linear(c: u8) -> f64 {
    let u = f64::from(c) / 255.0;
    if u <= 0.04045 {
        u / 12.92
    } else {
        ((u + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb8(u: f64) -> u8 {
    let u = u.clamp(0.0, 1.0);
    let v = if u <= 0.0031308 {
        12.92 * u
    } else {
        1.055 * u.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// 把颜色在线性 sRGB（IEC 61966-2-1）里向白做 tint。
/// 官方多样本把本样式 band 锁成 60% / 80%，不是通道线性 tint_rgb。
fn tint_toward_white_linear_srgb(rgb: [u8; 3], t: f64) -> [u8; 3] {
    rgb.map(|c| linear_to_srgb8(srgb8_to_linear(c) * (1.0 - t) + t))
}

fn shade_toward_black_linear_srgb(rgb: [u8; 3], t: f64) -> [u8; 3] {
    rgb.map(|c| linear_to_srgb8(srgb8_to_linear(c) * (1.0 - t)))
}

const MEDIUM_STYLE2_BAND1_TINT: f64 = 0.60;
const MEDIUM_STYLE2_BAND2_TINT: f64 = 0.80;
const MEDIUM_STYLE2_HEADER_BAR_PX: i32 = 2;

fn style_body_band1(look: MediumStyle2Look, row_index: usize, col_index: usize) -> Option<bool> {
    // Official PowerPoint 16: band1 is the even body row and/or even column.
    // When both bandRow and bandCol are on, a cell is band1 if either strip
    // says so (OR). Official does not paint a third blended intersection color.
    let row_band1 = if look.band_row {
        let body = if look.first_row {
            row_index.checked_sub(1)?
        } else {
            row_index
        };
        Some(body % 2 == 0)
    } else {
        None
    };
    let col_band1 = if look.band_col {
        Some(col_index.is_multiple_of(2))
    } else {
        None
    };
    match (row_band1, col_band1) {
        (Some(row), Some(col)) => Some(row || col),
        (Some(row), None) => Some(row),
        (None, Some(col)) => Some(col),
        (None, None) => None,
    }
}

fn medium_style2_cell_fill(
    style: Option<MediumStyle2Look>,
    accent1: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let accent = accent1?;
    if look.first_row && row_index == 0 {
        return Some(accent);
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return Some(accent);
    }
    if look.first_col && col_index == 0 {
        return Some(accent);
    }
    if look.last_col && col_count > 0 && col_index + 1 == col_count {
        return Some(accent);
    }
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        let t = if even {
            MEDIUM_STYLE2_BAND1_TINT
        } else {
            MEDIUM_STYLE2_BAND2_TINT
        };
        return Some(tint_toward_white_linear_srgb(accent, t));
    }
    None
}

const MEDIUM_STYLE1_BAND_TINT: f64 = 0.80;

fn medium_style1_band_color(accent: [u8; 3], even: bool) -> [u8; 3] {
    if even {
        tint_toward_white_linear_srgb(accent, MEDIUM_STYLE1_BAND_TINT)
    } else {
        [255, 255, 255]
    }
}

fn medium_style1_cell_fill(
    style: Option<MediumStyle2Look>,
    accent: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    _row_count: usize,
    _col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let accent = accent?;
    if look.first_row && row_index == 0 {
        return Some(accent);
    }
    // 官方 firstCol / lastRow / lastCol 不把格子改成主题色。
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        return Some(medium_style1_band_color(accent, even));
    }
    if look.first_row {
        // firstRow 开、带色关：正文为白。
        return Some([255, 255, 255]);
    }
    None
}

fn medium_style1_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && row_index == 0)
}

fn medium_style1_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    let Some(look) = style else {
        return false;
    };
    // 表头已经走浅色加粗，这里只给 firstCol / lastCol / lastRow 的非表头格子加粗、不改字色。
    if look.first_row && row_index == 0 {
        return false;
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return true;
    }
    if look.first_col && col_index == 0 {
        return true;
    }
    if look.last_col && col_count > 0 && col_index + 1 == col_count {
        return true;
    }
    false
}

fn medium_style4_cell_fill(
    style: Option<MediumStyle2Look>,
    accent: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    _row_count: usize,
    _col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let accent = accent?;
    // Official PowerPoint 16: wholeTbl / firstRow are the 80% linear-sRGB tint;
    // band1H / band1V are the 60% tint. firstRow covers row 0; bandRow starts
    // after the header, or at row 0 when firstRow is off. bandCol without
    // bandRow uses the same 60%/80% on even/odd columns. Both band flags on
    // use OR of the two band1 strips, not a third blended color.
    if look.first_row && row_index == 0 {
        return Some(tint_toward_white_linear_srgb(
            accent,
            MEDIUM_STYLE2_BAND2_TINT,
        ));
    }
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        let t = if even {
            MEDIUM_STYLE2_BAND1_TINT
        } else {
            MEDIUM_STYLE2_BAND2_TINT
        };
        return Some(tint_toward_white_linear_srgb(accent, t));
    }
    Some(tint_toward_white_linear_srgb(
        accent,
        MEDIUM_STYLE2_BAND2_TINT,
    ))
}

fn dark_style2_band_color(accent: [u8; 3], even: bool) -> [u8; 3] {
    let t = if even {
        MEDIUM_STYLE2_BAND1_TINT
    } else {
        MEDIUM_STYLE2_BAND2_TINT
    };
    tint_toward_white_linear_srgb(accent, t)
}

fn dark_style2_cell_fill(
    style: Option<MediumStyle2Look>,
    colors: Option<DarkStyle2Colors>,
    row_index: usize,
    col_index: usize,
    _row_count: usize,
    _col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let colors = colors?;
    if look.first_row && row_index == 0 {
        return Some(colors.header);
    }
    // firstCol / lastRow / lastCol 不改填色。末行顶边黑条另画，且 Accent 变体仍用 dk1。
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        return Some(dark_style2_band_color(colors.body, even));
    }
    if look.first_row {
        // firstRow 开、带色关：正文为 80% tint。
        return Some(tint_toward_white_linear_srgb(
            colors.body,
            MEDIUM_STYLE2_BAND2_TINT,
        ));
    }
    None
}

fn dark_style2_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && row_index == 0)
}

fn dark_style2_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    medium_style1_emphasis_bold(style, row_index, col_index, row_count, col_count)
}

fn light_style1_band_cell(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
) -> bool {
    let Some(look) = style else {
        return false;
    };
    // 只锁定 firstRow+bandRow：表头不填，正文从首行之后起算，偶数行 20% 叠色。
    // 同时打开 bandCol 时，偶数列同样叠色（与 band1 行做 OR），不发明第三种混色。
    if !(look.first_row && look.band_row) {
        return false;
    }
    style_body_band1(look, row_index, col_index).unwrap_or(false)
}

fn light_style_last_row_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    row_count: usize,
) -> bool {
    // Official lastRow letters stay black and are bold. firstCol bold-only
    // was not official-exported with letters; do not invent a side fill or
    // a firstCol text path here.
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && look.last_row
            && row_count > 0
            && row_index + 1 == row_count
    })
}

fn light_style2_header_cell(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    // 只锁定 firstRow+bandRow：表头填主题槽本色，不发明其它旗标下的填色。
    style.is_some_and(|look| look.first_row && look.band_row && row_index == 0)
}

fn light_style2_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    light_style2_header_cell(style, row_index)
}

/// Medium Style 3：官方 firstRow+bandRow 表头填主题槽本色；正文偶数行固定为 dk1 的
/// 80% 线性 sRGB tint，奇数行为白，不随 Accent 变体改成主题槽带。没有竖线和正文内横线。
/// 上下外框和表头底边各画 2 像素实心 dk1 条（以格线为中线）。表头用白色字。
/// 不发明条带外侧那一像素抗锯齿或 50% 边。打开 lastRow 时末行仍白并加固定 dk1 双线；
/// 打开 firstCol 或 lastCol 时正文侧列改为主题槽本色。同时打开侧列与 lastRow 时，
/// 官方末行交格仍走 lastRow 白底，不改成侧列主题槽填色。firstRow=0 / bandRow=0 不发明。
const MEDIUM_STYLE_3_SCHEMES: &[(&str, &str)] = &[
    ("{6E25E649-3F16-4E02-A733-19D2CDBF48F0}", "accent1"),
    ("{85BE263C-DBD7-4A20-BB59-AAB30ACAA65A}", "accent2"),
    ("{EB344D84-9AFB-497E-A393-DC336BA19D2E}", "accent3"),
    ("{EB9631B5-78F2-41C9-869B-9F39066F8104}", "accent4"),
    ("{74C1A8A3-306A-4EB7-A6B1-4F7E0EB9C5D6}", "accent5"),
    ("{2A488322-F2BA-4B5B-9748-0D474271808F}", "accent6"),
    ("{8EC20E35-A176-4012-BC5E-935CFFF8708E}", "dk1"),
];

fn medium_style3_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_3_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn medium_style3_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, medium_style3_scheme(&id)?)
}

fn medium_style3_cell_fill(
    style: Option<MediumStyle2Look>,
    header: Option<[u8; 3]>,
    dk1: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    col_count: usize,
    row_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let header = header?;
    let dk1 = dk1?;
    if !(look.first_row && look.band_row) {
        return None;
    }
    if row_index == 0 {
        return Some(header);
    }
    // Official lastRow fill is lt1 (already the odd-body color). When firstCol
    // or lastCol is also on, official lastRow fill still wins the corner; do not
    // paint the header-slot side fill on the last row.
    let last = look.last_row && row_count > 0 && row_index + 1 == row_count;
    if !last {
        let side = (look.first_col && col_index == 0)
            || (look.last_col && col_count > 0 && col_index + 1 == col_count);
        if side {
            return Some(header);
        }
    }
    match style_body_band1(look, row_index, col_index) {
        Some(true) => Some(tint_toward_white_linear_srgb(dk1, MEDIUM_STYLE2_BAND2_TINT)),
        Some(false) => Some([255, 255, 255]),
        None => None,
    }
}

fn medium_style3_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && look.band_row && row_index == 0)
}

fn medium_style3_side_text(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && row_index > 0
            && !(look.last_row && row_count > 0 && row_index + 1 == row_count)
            && ((look.first_col && col_index == 0)
                || (look.last_col && col_count > 0 && col_index + 1 == col_count))
    })
}

fn medium_style3_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && ((look.last_row && row_count > 0 && row_index + 1 == row_count)
                || (row_index > 0
                    && !(look.last_row && row_count > 0 && row_index + 1 == row_count)
                    && ((look.first_col && col_index == 0)
                        || (look.last_col && col_count > 0 && col_index + 1 == col_count))))
    })
}

fn paint_medium_style3_dk1_bars(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    color: [u8; 3],
) {
    // 官方上下外框和表头底边都以格线为中线画 2 像素实心 dk1 条。不发明外侧抗锯齿。
    if ys.len() < 2 || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    let last = ys.len() - 1;
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[0] - unit,
        0,
        unit * 2,
        grid,
        color,
    );
    if ys.len() >= 3 {
        paint_medium_style1_h_line(
            rgb,
            width,
            height,
            xs,
            ys[1] - unit,
            1,
            unit * 2,
            grid,
            color,
        );
    }
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[last] - unit,
        last,
        unit * 2,
        grid,
        color,
    );
}

/// Dark Style 1：官方 firstRow+bandRow 表头始终填 dk1。底样式正文带是 dk1 的 60%/80%
/// 线性 sRGB tint；Accent 变体正文偶数行把对应 accent 向黑做 40% 线性 sRGB shade，
/// 奇数行填 accent 本色。没有竖线和正文内横线。表头底边以格线为中线画 2 像素实心白条，
/// 不是 Medium Style 2 的 4 像素白条。不发明条带外侧那一像素抗锯齿或 50% 边。
/// 表头加粗并用白色；正文未写 run 填色时也用白色，不加粗。
/// 同时打开 bandCol 时按已有带1 行或列的 OR 填色，不发明第三种混色。
/// 打开 lastRow 时末行填 dk1 的 40% 线性 sRGB tint（底样式）或 accent 的 60%
/// 线性 sRGB shade（Accent，对应 dml shade 40000），字仍白并加粗；末行顶边
/// 以格线为中线画 2 像素实心白条，不发明外侧抗锯齿。
/// firstRow=0 / bandRow=0 不发明。同时打开 firstCol/lastCol 与 lastRow 时，
/// 末行填色仍走 lastRow，内侧白条只画到末行顶边白条，不穿过末行格子。
const DARK_STYLE_1_SCHEMES: &[(&str, &str)] = &[
    ("{125E5076-3810-47DD-B79F-674D7AD40C01}", "accent1"),
    ("{37CE84F3-28C3-443E-9E96-99CF82512B78}", "accent2"),
    ("{D03447BB-5D67-496B-8E87-E561075AD55C}", "accent3"),
    ("{E929F9F4-4A8F-4326-A1B4-22849713DDAB}", "accent4"),
    ("{8FD4443E-F989-4FC4-A0C8-D5A2AF1F390B}", "accent5"),
    ("{AF606853-7671-496A-8E4F-DF71F8EC918B}", "accent6"),
    ("{E8034E78-7F5D-4C2E-B375-FC64B27BC917}", "dk1"),
];

const DARK_STYLE_1_BAND_SHADE: f64 = 0.40;
/// Official lastRow accent fill is dml shade 40000, mapped like tint:
/// physical = 1.0 - (dml / 100000) = 0.60.
const DARK_STYLE_1_LAST_ROW_SHADE: f64 = 0.60;

fn dark_style1_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    DARK_STYLE_1_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn dark_style1_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, dark_style1_scheme(&id)?)
}

fn dark_style1_cell_fill(
    style: Option<MediumStyle2Look>,
    slot: Option<[u8; 3]>,
    dk1: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    col_count: usize,
    row_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let slot = slot?;
    let dk1 = dk1?;
    if !(look.first_row && look.band_row) {
        return None;
    }
    if row_index == 0 {
        return Some(dk1);
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return if slot != dk1 {
            Some(shade_toward_black_linear_srgb(
                slot,
                DARK_STYLE_1_LAST_ROW_SHADE,
            ))
        } else {
            Some(tint_toward_white_linear_srgb(dk1, DARK_STYLE_1_BAND_SHADE))
        };
    }
    let side = (look.first_col && col_index == 0)
        || (look.last_col && col_count > 0 && col_index + 1 == col_count);
    if side {
        return if slot != dk1 {
            Some(shade_toward_black_linear_srgb(
                slot,
                DARK_STYLE_1_BAND_SHADE,
            ))
        } else {
            Some(tint_toward_white_linear_srgb(dk1, DARK_STYLE_1_BAND_SHADE))
        };
    }
    match style_body_band1(look, row_index, col_index) {
        Some(true) if slot != dk1 => Some(shade_toward_black_linear_srgb(
            slot,
            DARK_STYLE_1_BAND_SHADE,
        )),
        Some(false) if slot != dk1 => Some(slot),
        Some(true) => Some(tint_toward_white_linear_srgb(dk1, MEDIUM_STYLE2_BAND1_TINT)),
        Some(false) => Some(tint_toward_white_linear_srgb(dk1, MEDIUM_STYLE2_BAND2_TINT)),
        None => None,
    }
}

fn dark_style1_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && look.band_row && row_index == 0)
}

fn dark_style1_light_text(style: Option<MediumStyle2Look>, _row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && look.band_row)
}

fn dark_style1_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    row_count: usize,
) -> bool {
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && look.last_row
            && row_count > 0
            && row_index + 1 == row_count
    })
}

fn paint_dark_style1_white_h_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    edge_index: usize,
) {
    // 官方沿表头底边或末行顶边以格线为中线画 2 像素实心白条。不发明外侧抗锯齿或 50% 边。
    if edge_index == 0 || edge_index + 1 >= ys.len() || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[edge_index] - unit,
        edge_index,
        unit * 2,
        grid,
        WHITE,
    );
}

fn paint_dark_style1_header_bottom_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    paint_dark_style1_white_h_bar(rgb, width, height, xs, ys, dpi, grid, 1);
}

fn paint_dark_style1_inner_col_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    edge_index: usize,
    last_row: bool,
) {
    // 官方沿首列右侧或末列左侧格线，以格线为中线画 2 像素实心白条。
    // 从表头底边白条画到表底，不穿过表头格子。打开 lastRow 时只画到末行顶边白条，
    // 不穿过末行格子。不发明外侧抗锯齿。
    if ys.len() < 3 || edge_index == 0 || edge_index + 1 >= xs.len() {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    let x = xs[edge_index] - unit;
    let rows = if last_row {
        ys.len().saturating_sub(2)
    } else {
        ys.len() - 1
    };
    let mut i = 1usize;
    while i < rows {
        if merge_covers_vertical_edge(grid, i, edge_index) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < rows && !merge_covers_vertical_edge(grid, i, edge_index) {
            i += 1;
        }
        let y0 = if start == 1 { ys[1] - unit } else { ys[start] };
        let y1 = ys[i];
        fill_rect(rgb, width, height, x, y0, unit * 2, y1 - y0, WHITE);
    }
}

fn paint_light_style3_header_bottom_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    color: [u8; 3],
) {
    // 官方沿表头底边以格线为中线画 2 像素主题槽本色实条，覆盖该处 50% 网格。
    // 不发明格线外侧那一像素抗锯齿。
    if ys.len() < 3 || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[1] - unit,
        1,
        unit * 2,
        grid,
        color,
    );
}

fn paint_light_style1_grid(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    color: [u8; 3],
    first_row: bool,
    last_row: bool,
) {
    // 官方只画上下外框横线和（firstRow 打开时）表头底边横线，竖线及其它内横线都不画。
    // 打开 lastRow 时，末行顶边也走同一条 2 像素 50% 横线（以格线为中线）。
    let vertical_runs = vec![Vec::new(); xs.len()];
    let mut horizontal_runs = default_grid_horizontal_runs(grid, xs, ys.len());
    let last = horizontal_runs.len().saturating_sub(1);
    for (i, runs) in horizontal_runs.iter_mut().enumerate() {
        let keep_outer = i == 0 || i == last;
        let keep_header_bottom = first_row && i == 1;
        let keep_last_row_top = first_row && last_row && last >= 2 && i == last - 1;
        if !keep_outer && !keep_header_bottom && !keep_last_row_top {
            *runs = Vec::new();
        }
    }
    paint_default_table_grid(
        rgb,
        width,
        height,
        xs,
        ys,
        dpi,
        &vertical_runs,
        &horizontal_runs,
        color,
        false,
    );
}

fn paint_medium_style2_header_bottom_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    if ys.len() < 2 {
        return;
    }
    paint_medium_style2_h_bar(rgb, width, height, xs, ys[1], 1, dpi, grid);
}

fn paint_medium_style2_last_row_top_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    // 至少两行才有“末行顶边”（与表头顶边不是同一条线）。
    if ys.len() < 3 {
        return;
    }
    let edge_index = ys.len() - 2;
    paint_medium_style2_h_bar(
        rgb,
        width,
        height,
        xs,
        ys[edge_index],
        edge_index,
        dpi,
        grid,
    );
}

fn paint_medium_style2_h_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    edge: i32,
    edge_index: usize,
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    if xs.len() < 2 {
        return;
    }
    let bar = dpi.px96_to_px_native(MEDIUM_STYLE2_HEADER_BAR_PX);
    let cols = xs.len() - 1;
    let mut i = 0usize;
    while i < cols {
        if merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < cols && !merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
        }
        let x0 = xs[start];
        let x1 = xs[i];
        fill_rect(rgb, width, height, x0, edge - bar, x1 - x0, bar * 2, WHITE);
    }
}

fn paint_medium_style1_last_row_top_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    accent: [u8; 3],
) {
    // 官方 Medium Style 1 打开 lastRow 时，末行顶边以格线为中线画两条 1 像素主题槽本色实线，
    // 中间 2 像素空隙露出已有填色。不是 Medium Style 2 白条，也不是表格显式复合线的交叉转角。
    // Dark Style 2 末行顶边复用这条路径，颜色固定为 dk1。
    if ys.len() < 3 || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    let edge_index = ys.len() - 2;
    let edge = ys[edge_index];
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        edge - unit * 2,
        edge_index,
        unit,
        grid,
        accent,
    );
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        edge + unit,
        edge_index,
        unit,
        grid,
        accent,
    );
}

fn paint_medium_style1_h_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    y: i32,
    edge_index: usize,
    thickness: i32,
    grid: &TableGrid<'_>,
    color: [u8; 3],
) {
    if xs.len() < 2 || thickness <= 0 {
        return;
    }
    let cols = xs.len() - 1;
    let mut i = 0usize;
    while i < cols {
        if merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < cols && !merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
        }
        let x0 = xs[start];
        let x1 = xs[i];
        fill_rect(rgb, width, height, x0, y, x1 - x0, thickness, color);
    }
}

fn medium_style2_accent_text(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    let Some(look) = style else {
        return false;
    };
    if look.first_row && row_index == 0 {
        return true;
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return true;
    }
    if look.first_col && col_index == 0 {
        return true;
    }
    if look.last_col && col_count > 0 && col_index + 1 == col_count {
        return true;
    }
    false
}

#[cfg(test)]
fn header_is_bold_light(tbl: &Element) -> bool {
    let Some(pr) = tbl.child_by_local("tblPr") else {
        return false;
    };
    let first = matches!(pr.attr("firstRow"), Some("1" | "true"));
    if !first {
        return false;
    }
    pr.child_by_local("tableStyleId")
        .map(|el| el.text_content())
        .is_some_and(|id| medium_style2_scheme(&id) == Some("accent1"))
}

fn paint_cell_text(
    pkg: &Package,
    part: &str,
    tc: &Element,
    fonts: &MinorFonts,
    header: bool,
    emphasis_bold: bool,
    light_text: bool,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) {
    let Some(tx) = tc.child_by_local("txBody") else {
        return;
    };
    let pr = tc.child_by_local("tcPr");
    let inset = |name: &str, default: i64| {
        pr.and_then(|el| el.attr(name))
            .and_then(|raw| raw.parse().ok())
            .map(|v| emu_px(v, dpi))
            .unwrap_or_else(|| emu_px(default, dpi))
    };
    let left = x + inset("marL", 91_440);
    let top = y + inset("marT", 45_720);
    let right = x + w - inset("marR", 91_440);
    let bottom = y + h - inset("marB", 45_720);
    let anchor = pr.and_then(|el| el.attr("anchor")).unwrap_or("t");
    let mut lines = Vec::new();
    for para in tx.element_children().filter(|el| el.local_name() == "p") {
        lines.extend(cell_lines(
            pkg,
            part,
            para,
            fonts,
            header,
            emphasis_bold,
            light_text,
            dpi,
        ));
    }
    paint_text_block(
        &lines, left, top, right, bottom, anchor, false, rgb, width, height, false,
    );
}

fn cell_lines(
    pkg: &Package,
    part: &str,
    para: &Element,
    fonts: &MinorFonts,
    header: bool,
    emphasis_bold: bool,
    light_text: bool,
    dpi: RenderDpi,
) -> Vec<TextLine> {
    let rpr = run_rpr(para);
    para_lines(pkg, part, para, dpi, None, None, false)
        .into_iter()
        .map(|mut line| {
            if line.latin.is_empty() {
                line.latin.clone_from(&fonts.latin);
            }
            if line.ea.is_empty() {
                line.ea.clone_from(&fonts.ea);
            }
            if (header || emphasis_bold) && rpr.and_then(|el| el.attr("b")).is_none() {
                line.bold = true;
            }
            if (header || light_text) && rpr.and_then(|el| el.child_by_local("solidFill")).is_none()
            {
                line.color = [255, 255, 255];
            }
            line
        })
        .collect()
}

#[cfg(test)]
fn cell_line(
    pkg: &Package,
    part: &str,
    para: &Element,
    fonts: &MinorFonts,
    header: bool,
    dpi: RenderDpi,
) -> Option<TextLine> {
    cell_lines(pkg, part, para, fonts, header, false, false, dpi)
        .into_iter()
        .next()
}

