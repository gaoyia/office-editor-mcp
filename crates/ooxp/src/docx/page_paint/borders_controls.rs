use super::super::export::ExportedMedia;
use super::super::numbering;
use super::super::styles;
use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{self, Package};
use crate::render_dpi::RenderDpi;
use crate::xlsx::Face;
use crate::xml::{self, Element, Node};
use std::collections::HashMap;
use std::io::Cursor;

use super::*;

/// 官方 Export：hMerge continue 不单独占列；若某列在每一行都是 continue，则去掉该列宽。
/// restart 后的 continue 在仍保留的列上并入锚格的 gridSpan。继续格的填色与文字丢弃。
pub(super) fn apply_hmerge_layout(
    rows: &mut Vec<PendingRowBuild>,
    col_widths: &mut Vec<i64>,
) -> Result<(), Error> {
    let n_cols = col_widths.len();
    if n_cols == 0 || rows.is_empty() {
        return Err(unsupported());
    }
    let mut occupy: Vec<Vec<(usize, usize, Option<VMerge>)>> = Vec::with_capacity(rows.len());
    for row in rows.iter() {
        let mut ci = 0usize;
        let mut rec = Vec::with_capacity(row.cells.len());
        for cell in &row.cells {
            if cell.grid_span == 0 {
                return Err(unsupported());
            }
            if cell.h_merge.is_some() && cell.grid_span != 1 {
                return Err(unsupported());
            }
            let c0 = ci;
            let c1 = ci + cell.grid_span as usize;
            if c1 > n_cols {
                return Err(unsupported());
            }
            rec.push((c0, c1, cell.h_merge));
            ci = c1;
        }
        if ci != n_cols {
            return Err(unsupported());
        }
        occupy.push(rec);
    }
    let mut phantom = vec![true; n_cols];
    for rec in &occupy {
        for &(c0, c1, h) in rec {
            for c in c0..c1 {
                if h != Some(VMerge::Continue) {
                    phantom[c] = false;
                }
            }
        }
    }
    for (ri, row) in rows.iter_mut().enumerate() {
        let rec = &occupy[ri];
        let mut new_cells = Vec::new();
        let mut i = 0usize;
        while i < row.cells.len() {
            let (c0, c1, h) = rec[i];
            if h == Some(VMerge::Continue) {
                if (c0..c1).any(|c| !phantom[c]) {
                    return Err(unsupported());
                }
                i += 1;
                continue;
            }
            let mut end = c1;
            let mut j = i + 1;
            while j < row.cells.len() {
                let (_, jc1, jh) = rec[j];
                if jh != Some(VMerge::Continue) {
                    break;
                }
                end = jc1;
                j += 1;
            }
            let kept = (c0..end).filter(|&c| !phantom[c]).count();
            if kept == 0 {
                return Err(unsupported());
            }
            let mut cell = row.cells[i].clone();
            cell.grid_span = kept as u32;
            cell.h_merge = None;
            new_cells.push(cell);
            i = j;
        }
        if new_cells.is_empty() {
            return Err(unsupported());
        }
        row.cells = new_cells;
    }
    let new_widths: Vec<i64> = col_widths
        .iter()
        .copied()
        .enumerate()
        .filter(|(c, _)| !phantom[*c])
        .map(|(_, w)| w)
        .collect();
    if new_widths.is_empty() {
        return Err(unsupported());
    }
    *col_widths = new_widths;
    Ok(())
}

pub(super) fn merge_covering(merges: &[MergeRect], r: usize, c: usize) -> Option<MergeRect> {
    merges
        .iter()
        .copied()
        .find(|m| m.r0 <= r && r < m.r1 && m.c0 <= c && c < m.c1)
}

pub(super) fn inherit_or(explicit: Option<BorderEdge>, inherited: BorderEdge) -> BorderEdge {
    explicit.unwrap_or(inherited)
}

pub(super) fn or_on(a: BorderEdge, b: BorderEdge) -> BorderEdge {
    if a.on {
        a
    } else {
        b
    }
}

/// 没有邻格的那一侧不贡献（不要把表边再 OR 进空侧，否则格上 nil 打不掉外边）。
pub(super) fn contrib(
    explicit: Option<BorderEdge>,
    has_cell: bool,
    inherited: BorderEdge,
) -> BorderEdge {
    if has_cell {
        inherit_or(explicit, inherited)
    } else {
        BorderEdge::off()
    }
}

pub(super) fn resolved_h_edge(tbl: &TableBlit, y_index: usize, col: usize) -> BorderEdge {
    let n_rows = tbl.row_heights.len();
    let inherited = if y_index == 0 {
        tbl.borders.top
    } else if y_index == n_rows {
        tbl.borders.bottom
    } else {
        tbl.borders.inside_h
    };
    let above = if y_index > 0 {
        merge_covering(&tbl.merges, y_index - 1, col).and_then(|m| {
            if m.r1 == y_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|row| row.get(m.c0).copied().flatten())
                    .and_then(|s| s.bottom)
            } else {
                None
            }
        })
    } else {
        None
    };
    let below = if y_index < n_rows {
        merge_covering(&tbl.merges, y_index, col).and_then(|m| {
            if m.r0 == y_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|row| row.get(m.c0).copied().flatten())
                    .and_then(|s| s.top)
            } else {
                None
            }
        })
    } else {
        None
    };
    or_on(
        contrib(above, y_index > 0, inherited),
        contrib(below, y_index < n_rows, inherited),
    )
}

pub(super) fn resolved_v_edge(tbl: &TableBlit, x_index: usize, row: usize) -> BorderEdge {
    let n_cols = tbl.col_widths.len();
    let inherited = if x_index == 0 {
        tbl.borders.left
    } else if x_index == n_cols {
        tbl.borders.right
    } else {
        tbl.borders.inside_v
    };
    let left = if x_index > 0 {
        merge_covering(&tbl.merges, row, x_index - 1).and_then(|m| {
            if m.c1 == x_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|r| r.get(m.c0).copied().flatten())
                    .and_then(|s| s.right)
            } else {
                None
            }
        })
    } else {
        None
    };
    let right = if x_index < n_cols {
        merge_covering(&tbl.merges, row, x_index).and_then(|m| {
            if m.c0 == x_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|r| r.get(m.c0).copied().flatten())
                    .and_then(|s| s.left)
            } else {
                None
            }
        })
    } else {
        None
    };
    or_on(
        contrib(left, x_index > 0, inherited),
        contrib(right, x_index < n_cols, inherited),
    )
}

/// Official packing: tblW type=pct is fiftieths of a percent of the
/// section content width (5000 = 100%). Columns keep their relative
/// widths; the last column absorbs the remainder. jc=center|right shift
/// by (body_w-table_w)/2 or body_w-table_w (t552). tblInd plus center/right
/// was not measured.
pub(super) fn table_cols_and_left(
    table: &PendingTable,
    margin_left: i64,
    body_w: i64,
) -> Result<(i64, Vec<i64>), Error> {
    let mut cols = table.col_widths.clone();
    let sum: i64 = cols.iter().copied().sum();
    if sum <= 0 {
        return Err(unsupported());
    }
    if let Some(pct) = table.width_pct {
        if pct <= 0 || body_w <= 0 {
            return Err(unsupported());
        }
        let target = body_w.saturating_mul(pct) / 5000;
        if target <= 0 {
            return Err(unsupported());
        }
        if target != sum {
            let mut acc = 0i64;
            let last = cols.len().saturating_sub(1);
            for (i, col) in cols.iter_mut().enumerate() {
                if i == last {
                    *col = target.saturating_sub(acc);
                } else {
                    *col = col.saturating_mul(target) / sum;
                    acc = acc.saturating_add(*col);
                }
            }
            if cols.iter().any(|&w| w <= 0) {
                return Err(unsupported());
            }
        }
    }
    let table_w: i64 = cols.iter().copied().sum();
    if table_w <= 0 {
        return Err(unsupported());
    }
    // Official (t552): tblPr/trPr jc=center|right|end shift the short auto
    // Hello table by (body_w-table_w)/2 or body_w-table_w. tblInd+center/right
    // unmeasured → NI.
    // Official ExportAsFixedFormat @96 (t563u matrix): tblJc/trPr both|distribute
    // ≡ left on short Hello across Letter/A4 × tblW auto|dxa (zero-px vs left).
    let indent = match table.jc {
        Some(AlignPara::Center) | Some(AlignPara::Right) => {
            if table.indent_twip != 0 {
                return Err(unsupported());
            }
            let rest = body_w.saturating_sub(table_w);
            if rest < 0 {
                return Err(unsupported());
            }
            if matches!(table.jc, Some(AlignPara::Right)) {
                rest
            } else {
                rest / 2
            }
        }
        None | Some(AlignPara::Left) | Some(AlignPara::Both) | Some(AlignPara::Distribute) => {
            table.indent_twip
        }
    };
    if table_w > body_w.saturating_sub(indent.max(0)) {
        return Err(unsupported());
    }
    Ok((margin_left.saturating_add(indent.max(0)), cols))
}

pub(super) fn laid_out_table(
    table: &PendingTable,
    margin_left: i64,
    body_w: i64,
) -> Result<(i64, PendingTable), Error> {
    let (left, mut cols) = table_cols_and_left(table, margin_left, body_w)?;
    // Official (t576): right outer compound extends past gridCol by extra so
    // content width stays invent-free after left inset.
    // Official (t577): solid shadow also grows the last column by sz for the
    // right L strip (outer right beyond the main stroke).
    // Official (t613): leftcell/rightcell per-cell shadow grows that cell's
    // column by sz when tblBorders are off.
    let right_ex = border_edge_extra(table.borders.right)
        .saturating_add(border_shadow_inset(table.borders.right));
    // Official (t613 XPS@96): leftcell/rightcell — tbl right off → per-cell
    // right_extra on shadowed columns. Official (t617): mixed-tblon (tbl solid
    // no-shadow + subset tc shadow) also needs those grows; last column still
    // takes at least tbl right_ex for the plain outer. All-cells shadow (c12)
    // keeps tbl-only last-column grow (no per-cell).
    let mut col_grow = vec![0i64; cols.len()];
    let mut any_shadow_box = false;
    let mut any_empty = false;
    for row in &table.cell_borders {
        for (ci, cell) in row.iter().enumerate() {
            match cell {
                None => any_empty = true,
                Some(sides) => {
                    if tc_plain_box(sides).is_some() {
                        any_empty = true;
                    }
                    if let Some(edges) = tc_solid_shadow_box(sides, false) {
                        any_shadow_box = true;
                        let grow = tc_shadow_box_right_extra(edges);
                        if let Some(g) = col_grow.get_mut(ci) {
                            *g = (*g).max(grow);
                        }
                    }
                }
            }
        }
    }
    // Official (t616): tbl full outer solid|dashed shadow ignores redundant
    // tc shadow — tbl-only last-column grow, never per-cell (mixed-tbl-tc).
    let tbl_full_shadow = {
        let outer = [
            table.borders.top,
            table.borders.left,
            table.borders.bottom,
            table.borders.right,
        ];
        let t0 = table.borders.top;
        outer.iter().all(|e| {
            e.on && e.shadow
                && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                && e.kind == t0.kind
                && e.sz_twip == t0.sz_twip
                && e.color == t0.color
        })
    };
    if any_shadow_box && any_empty && !tbl_full_shadow {
        if right_ex > 0 {
            if let Some(g) = col_grow.last_mut() {
                *g = (*g).max(right_ex);
            }
        }
        for (col, grow) in cols.iter_mut().zip(col_grow.into_iter()) {
            if grow > 0 {
                *col = col.saturating_add(grow);
            }
        }
    } else if right_ex > 0 {
        if let Some(last) = cols.last_mut() {
            *last = last.saturating_add(right_ex);
        }
    }
    let mut laid = table.clone();
    laid.col_widths = cols;
    Ok((left, laid))
}

pub(super) fn parse_plain_table(
    pkg: &Package,
    doc_part: &str,
    tbl: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    nest: u32,
) -> Result<PendingTable, Error> {
    if nest > MAX_TABLE_NEST {
        return Err(unsupported());
    }
    let mut indent = 0i64;
    // Official Export of a no-style, no-tblCellMar, no-tcMar 1-cell Hello
    // table is typo-flush with the left table/page-margin edge (typo H about
    // 96.992 at 96 dpi). Do not invent the Word COM 5.4pt (108 twip)
    // left/right pad as the implicit default. Explicit tblCellMar that
    // official applies is still honored below.
    let mut margin_top = 0i64;
    let mut margin_left = 0i64;
    let mut margin_bottom = 0i64;
    let mut margin_right = 0i64;
    let mut tbl_w_auto = true;
    let mut width_pct: Option<i64> = None;
    let mut tbl_jc: Option<AlignPara> = None;
    let mut bidi_visual = false;
    let mut col_widths: Vec<i64> = Vec::new();
    let mut borders = BorderSet::all_off();
    let mut saw_borders = false;
    let mut style_id: Option<String> = None;
    let mut look = TableLook::word_default();
    let mut saw_look = false;
    let mut cell_spacing_dxa: Option<i64> = None;
    let mut rows: Vec<PendingRowBuild> = Vec::new();

    for child in tbl.element_children() {
        match child.local_name() {
            "tblPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "jc" => {
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen {
                                    return Err(unsupported());
                                }
                                seen = true;
                                let jc = parse_jc_val(value)?;
                                // Official (t552/t563u): center|right|end pack;
                                // both|distribute ≡ left (no shift).
                                let jc = match jc {
                                    AlignPara::Both | AlignPara::Distribute => AlignPara::Left,
                                    other => other,
                                };
                                tbl_jc = Some(jc);
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "tblLook" => {
                            look = parse_tbl_look(p)?;
                            saw_look = true;
                        }
                        "tblW" => {
                            // 缺省或 type=auto：列宽认各列一致的 dxa tcW（Word 会忽略过期 tblGrid）。
                            // type=pct 的 w 是百分之五十为单位：5000 = 内容宽的 100%。
                            // 列比例在 layout 时按内容宽缩放，这里仍可先走 auto/dxa 的列宽来源。
                            let ty = p.attr_local("type").unwrap_or("auto");
                            match ty {
                                "auto" => tbl_w_auto = true,
                                "dxa" => tbl_w_auto = false,
                                "pct" => {
                                    let w = p.attr_local("w").ok_or_else(unsupported)?;
                                    let n: i64 = w.parse().map_err(|_| unsupported())?;
                                    if n <= 0 {
                                        return Err(unsupported());
                                    }
                                    width_pct = Some(n);
                                }
                                _ => return Err(unsupported()),
                            }
                        }
                        "tblInd" => {
                            let w = p.attr_local("w").ok_or_else(unsupported)?;
                            indent = parse_twip(w)?;
                            let ty = p.attr_local("type").unwrap_or("dxa");
                            if ty != "dxa" {
                                return Err(unsupported());
                            }
                        }
                        "tblBorders" => {
                            saw_borders = true;
                            borders = parse_border_set(p, Some((pkg, doc_part)))?;
                        }
                        "tblCellMar" => parse_tbl_cell_mar(
                            p,
                            &mut margin_top,
                            &mut margin_left,
                            &mut margin_bottom,
                            &mut margin_right,
                        )?,
                        "tblLayout" => {
                            let ty = p.attr_local("type").unwrap_or("autofit");
                            if ty != "autofit" && ty != "fixed" {
                                return Err(unsupported());
                            }
                        }
                        "tblStyle" => {
                            // Official (t512/t513): empty, TableGrid, or TableNormal
                            // ≡ omitted on a short one-cell Hello table (zero-px).
                            let val = p.attr_local("val").ok_or_else(unsupported)?;
                            // Official (t514): TableSimple1 / LightShading also ≡ omitted
                            // on a short one-cell Hello (zero-px vs plain).
                            // Official (t512..t516): on a short one-cell Hello these
                            // built-in tblStyle ids are zero-px vs plain. Unlisted ids
                            // that paint stay on the style-apply path / NI.
                            if val.is_empty() || tbl_style_is_plain_noop(val) {
                                // invent-free no-op aliases
                            } else {
                                style_id = Some(val.to_string());
                            }
                        }
                        "shd" => {
                            // 表级填充在样式之后按缺省铺到还没有直接填色的单元格。
                            // Official (t459u CLEAN PDF@96): direct tblPr/w:shd
                            // themeFill (+ themeFillTint/themeFillShade) paints
                            // no table fill; pixel-identical to tblPr shd
                            // fill=auto and to hex tblPr shd official exports.
                            if attr_has_theme(p) && !tbl_pr_theme_fill_noop(p) {
                                return Err(unsupported());
                            }
                            // 记下：解析完再应用。此处暂存到 look 之外的局部。
                            // 用 style_id 之后的 direct_fill。
                        }
                        "tblCaption" | "tblDescription" => {}
                        // Official (t517/t520/t546/t578/t579): tblCellSpacing w=0
                        // type=nil|auto ≡ omitted. type=dxa w>=0: width
                        // +2w*(n_cols+1) (first col +4w, other cols +2w);
                        // height +(n_rows+1)*(2w+sz) via per-cell top on every
                        // row and bottom on last; content left +2w+sz/2.
                        "tblCellSpacing" => {
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut saw_w = false;
                            let mut saw_ty = false;
                            let mut w_val = 0i64;
                            let mut ty = String::new();
                            for (name, value) in p.attrs.iter() {
                                match local_of(name) {
                                    "w" => {
                                        if saw_w {
                                            return Err(unsupported());
                                        }
                                        w_val = value.parse().map_err(|_| unsupported())?;
                                        if w_val < 0 {
                                            return Err(unsupported());
                                        }
                                        saw_w = true;
                                    }
                                    "type" => {
                                        if saw_ty {
                                            return Err(unsupported());
                                        }
                                        ty = value.to_string();
                                        saw_ty = true;
                                    }
                                    _ => return Err(unsupported()),
                                }
                            }
                            if !(saw_w && saw_ty) {
                                return Err(unsupported());
                            }
                            match ty.as_str() {
                                "nil" | "auto" => {
                                    if w_val != 0 {
                                        return Err(unsupported());
                                    }
                                }
                                "dxa" => cell_spacing_dxa = Some(w_val),
                                _ => return Err(unsupported()),
                            }
                        }
                        "tblOverlap" => {
                            // Official (t486): val=never|overlap ≡ omitted on a
                            // short first/only-page one-cell Hello table (zero-px).
                            // Floating overlap packing is not invented.
                            let val = p.attr_local("val").unwrap_or("never");
                            if val != "never" && val != "overlap" {
                                return Err(unsupported());
                            }
                        }
                        "tblStyleRowBandSize" | "tblStyleColBandSize" => {}
                        "tblPrChange" => ignore_pr_change(p, "tblPr")?,
                        "bidiVisual" => {
                            // Official (t486u): bidiVisual val=0 == omitted on a short
                            // one-cell Hello table. On packs the table like jc=right
                            // (indent = body_w - table_w) in document twips; multi-column
                            // reverse order stays NI until measured.
                            if parse_on_off(p, true)? {
                                bidi_visual = true;
                            }
                        }
                        "tblpPr" => accept_tblp_pr_noop(p)?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "tblGrid" => {
                for g in child.element_children() {
                    match g.local_name() {
                        "gridCol" => {
                            let w = g.attr_local("w").ok_or_else(unsupported)?;
                            col_widths.push(parse_twip(w)?);
                        }
                        "tblGridChange" => ignore_pr_change(g, "tblGrid")?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "tr" => rows.push(parse_plain_row(
                pkg,
                doc_part,
                child,
                col_widths.len(),
                dpi,
                defaults,
                nest,
            )?),
            "bookmarkStart" | "bookmarkEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    if col_widths.is_empty() || rows.is_empty() {
        return Err(unsupported());
    }

    // 再扫一遍表级 shd（上面分支占位）。
    let mut table_fill: FillSpec = FillSpec::Unset;
    if let Some(pr) = tbl.child_by_local("tblPr") {
        if let Some(shd) = pr.child_by_local("shd") {
            if tbl_pr_theme_fill_noop(shd) {
                // Official leaves direct tblPr themeFill unpainted.
            } else {
                table_fill = parse_style_fill(pkg, doc_part, shd)?;
            }
        }
        if let Some(sz) = pr.child_by_local("tblStyleRowBandSize") {
            let _ = sz;
        }
    }

    let mut style_def = TableStyleDef::default();
    if let Some(sid) = style_id.as_deref() {
        style_def = load_table_style(pkg, doc_part, sid)?;
        if !saw_look {
            look = TableLook::word_default();
        }
        if !saw_borders {
            if let Some(style_borders) = style_def.borders {
                borders = style_borders;
                saw_borders = true;
            }
        }
    }
    if !saw_borders {
        borders = BorderSet::all_off();
    }

    apply_hmerge_layout(&mut rows, &mut col_widths)?;

    if tbl_w_auto {
        if let Some(preferred) = preferred_auto_col_widths(&rows, col_widths.len()) {
            col_widths = preferred;
        } else if col_widths.len() == 1 && nest == 0 {
            // Official autofit + omitted/dxa=0 tcW: body one-cell Hello is
            // content-sized (text + L/R border sz), not stale tblGrid.
            // Nested tables keep explicit tblGrid (review nest 720-twip
            // fixtures); autofit would shrink the grid below a glyph and
            // trip wrap on the first character.
            if let Some(w) = autofit_one_cell_content_col_width(&rows, &borders, dpi)? {
                col_widths[0] = w;
            }
        }
    }

    let merges = normalize_merges(&rows, col_widths.len())?;
    let n_rows = rows.len();
    let n_cols = col_widths.len();
    if style_id.is_some() || !matches!(table_fill, FillSpec::Unset) {
        for m in &merges {
            let bits = if style_id.is_some() {
                resolve_cell_style(&style_def, look, m.r0, m.c0, n_rows, n_cols)
            } else {
                CellStyleBits::default()
            };
            let cell = origin_cell_at_mut(&mut rows, m.r0, m.c0)?;
            if cell.fill.is_none() {
                match table_fill {
                    FillSpec::Solid(rgb) => cell.fill = Some(rgb),
                    FillSpec::Auto | FillSpec::Unset => {}
                }
            }
            apply_style_to_cell(cell, &bits);
        }
    }

    let mut fills = Vec::new();
    let mut pattern_fills = Vec::new();
    let mut cell_borders = vec![vec![None; n_cols]; n_rows];
    for m in &merges {
        let cell = origin_cell_at(&rows, m.r0, m.c0)?;
        if let Some(rgb) = cell.fill {
            fills.push((m.r0, m.c0, m.r1, m.c1, rgb));
        }
        if let Some((mask, fg, bg)) = cell.pattern_fill {
            // Direct cell fill wins over a pattern only when both are set;
            // a direct stripe is the cell's own shading.
            if cell.fill.is_none() {
                pattern_fills.push((m.r0, m.c0, m.r1, m.c1, mask, fg, bg));
            }
        }
        cell_borders[m.r0][m.c0] = cell.borders;
    }
    let mut jc = resolve_table_jc(tbl_jc, &rows)?;
    // Official (t486u CLEAN PDF @96/192/300): one-cell Hello with bidiVisual on
    // mirrors to the right content edge — same shift as tblPr jc=right
    // (indent = body_w - table_w). Multi-column column-order reverse is not
    // measured here → NI. Center + bidiVisual stack unmeasured → NI.
    if bidi_visual {
        if n_cols != 1 {
            return Err(unsupported());
        }
        match jc {
            None | Some(AlignPara::Left) | Some(AlignPara::Both) | Some(AlignPara::Distribute) => {
                jc = Some(AlignPara::Right);
            }
            Some(AlignPara::Right) => {}
            Some(AlignPara::Center) => return Err(unsupported()),
        }
    }
    // Official (t579/t604): tcBorders solid|dashed shadow promotes to tblBorders
    // paint. Full four-side shadow ≡ t577 L+left strip. Partial outer shadows
    // (left-only / top-only / …) also export on 1-cell (t580).
    // Official (t605 XPS/PDF@96): multi-cell when EVERY cell has the same full
    // four-side solid|dashed shadow (matching sz/color/kind) paints ≡ 1-cell
    // outer shadow on the table rect (c12-all vs c1 d>16≈0). tbl+tc mixed,
    // per-cell-only / partial multi, diagonal shadow stay NI.
    {
        let mut any_tc_shadow = false;
        for row in &cell_borders {
            for cell in row {
                if let Some(sides) = cell {
                    for edge in [sides.top, sides.left, sides.bottom, sides.right] {
                        if edge.map(|e| e.shadow).unwrap_or(false) {
                            any_tc_shadow = true;
                        }
                    }
                }
            }
        }
        if any_tc_shadow {
            let tbl_outer_on =
                borders.top.on || borders.left.on || borders.bottom.on || borders.right.on;
            if tbl_outer_on {
                let outer = [borders.top, borders.left, borders.bottom, borders.right];
                let t = borders.top;
                let tbl_full_shadow = outer.iter().all(|e| {
                    e.on && e.shadow
                        && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                        && e.kind == t.kind
                        && e.sz_twip == t.sz_twip
                        && e.color == t.color
                });
                let tbl_solid_noshadow = outer.iter().all(|e| {
                    e.on && !e.shadow
                        && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                        && e.kind == t.kind
                        && e.sz_twip == t.sz_twip
                        && e.color == t.color
                }) && !borders.inside_h.on
                    && !borders.inside_v.on;
                if tbl_full_shadow {
                    // Official (t616 XPS@96): redundant tc shadow ignored;
                    // tbl paints outer shadow only. Clear cell_borders so
                    // layout skips per-cell grows and resolved_*_edge does
                    // not paint a middle divider from the leftover tc side.
                    cell_borders = vec![vec![None; n_cols]; n_rows];
                } else if tbl_solid_noshadow && (n_rows > 1 || n_cols > 1) {
                    // Official (t617 XPS@96): tbl solid no-shadow + subset of
                    // cells with tc solid|dashed shadow (siblings omit
                    // tcBorders) → keep both; paint_table draws per-cell
                    // shadow boxes plus plain sz-thick sides on empty cells.
                    let mut shadowed = 0usize;
                    let mut empty = 0usize;
                    let mut first: Option<[BorderEdge; 4]> = None;
                    for row in &cell_borders {
                        if row.len() != n_cols {
                            return Err(unsupported());
                        }
                        for cell in row {
                            let Some(sides) = cell else {
                                empty = empty.saturating_add(1);
                                continue;
                            };
                            let Some(edges) = tc_solid_shadow_box(sides, false) else {
                                return Err(unsupported());
                            };
                            shadowed = shadowed.saturating_add(1);
                            match first {
                                None => first = Some(edges),
                                Some(ref f)
                                    if f.iter().zip(edges.iter()).all(|(a, b)| {
                                        a.kind == b.kind
                                            && a.sz_twip == b.sz_twip
                                            && a.color == b.color
                                            && a.shadow == b.shadow
                                            && a.on == b.on
                                    }) => {}
                                _ => return Err(unsupported()),
                            }
                        }
                    }
                    if shadowed == 0 || empty == 0 {
                        return Err(unsupported());
                    }
                    // keep tblBorders + cell_borders for paint_table mixed path
                } else {
                    return Err(unsupported());
                }
            } else {
                // Multi-cell:
                // - every cell identical full four-side shadow → promote once to
                //   tblBorders (c12-all ≡ 1-cell outer; t605).
                // - Official (t613 XPS@96): subset of cells with that full shadow
                //   and others omitting tcBorders → leave cell_borders; paint_table
                //   draws one independent shadow box per shadowed cell
                //   (leftcell/rightcell). Mixed/partial/diagonal stay NI.
                let multi = n_rows > 1 || n_cols > 1;
                if multi {
                    let mut first: Option<[BorderEdge; 4]> = None;
                    let mut shadowed = 0usize;
                    let mut empty = 0usize;
                    let mut plain = 0usize;
                    for row in &cell_borders {
                        if row.len() != n_cols {
                            return Err(unsupported());
                        }
                        for cell in row {
                            let Some(sides) = cell else {
                                empty = empty.saturating_add(1);
                                continue;
                            };
                            let (Some(t), Some(l), Some(b), Some(r)) =
                                (sides.top, sides.left, sides.bottom, sides.right)
                            else {
                                return Err(unsupported());
                            };
                            let outer = [t, l, b, r];
                            if !outer.iter().all(|e| {
                                e.on && matches!(
                                    e.kind,
                                    RunBorderKind::Solid | RunBorderKind::Dashed
                                ) && e.kind == t.kind
                                    && e.sz_twip == t.sz_twip
                                    && e.color == t.color
                            }) {
                                return Err(unsupported());
                            }
                            if !outer.iter().any(|e| e.shadow) {
                                // Explicit plain four-side sibling (c12-leftcell /
                                // c12-rightcell): counted below, not a shadow box.
                                if tc_plain_box(sides).is_some() {
                                    plain = plain.saturating_add(1);
                                    continue;
                                }
                                return Err(unsupported());
                            }
                            shadowed = shadowed.saturating_add(1);
                            match first {
                                None => first = Some(outer),
                                Some(ref f)
                                    if f.iter().zip(outer.iter()).all(|(a, b)| {
                                        a.kind == b.kind
                                            && a.sz_twip == b.sz_twip
                                            && a.color == b.color
                                            && a.shadow == b.shadow
                                            && a.on == b.on
                                    }) => {}
                                _ => return Err(unsupported()),
                            }
                        }
                    }
                    if shadowed == 0 {
                        return Err(unsupported());
                    }
                    if empty == 0 && plain == 0 {
                        // All cells identical → table-outer promote only when every
                        // side carries shadow (c12-all). Partial stays per-cell path.
                        let Some([t, l, b, r]) = first else {
                            return Err(unsupported());
                        };
                        if [t, l, b, r].iter().all(|e| e.shadow) {
                            borders.top = t;
                            borders.left = l;
                            borders.bottom = b;
                            borders.right = r;
                        }
                    }
                    // else: subset leftcell/rightcell — keep cell_borders, no promote.
                    let partial_shadow =
                        first.map(|f| !f.iter().all(|e| e.shadow)).unwrap_or(false);
                    if plain > 0 && (shadowed == 0 || empty > 0 || partial_shadow) {
                        // Plain siblings mixed with omitted siblings, or plain only:
                        // not measured; stay NI.
                        return Err(unsupported());
                    }
                } else {
                    let Some(Some(sides)) = cell_borders.first().and_then(|r| r.first()).copied()
                    else {
                        return Err(unsupported());
                    };
                    let (Some(t), Some(l), Some(b), Some(r)) =
                        (sides.top, sides.left, sides.bottom, sides.right)
                    else {
                        return Err(unsupported());
                    };
                    let outer = [t, l, b, r];
                    // All four sides on + solid|dashed + matching sz/color/kind;
                    // shadow may be partial. Official (t604): dash-shadow paints dashed
                    // main + solid L (same geometry as solid shadow).
                    if !outer.iter().all(|e| {
                        e.on && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                            && e.kind == t.kind
                            && e.sz_twip == t.sz_twip
                            && e.color == t.color
                    }) {
                        return Err(unsupported());
                    }
                    if !outer.iter().any(|e| e.shadow) {
                        return Err(unsupported());
                    }
                    borders.top = t;
                    borders.left = l;
                    borders.bottom = b;
                    borders.right = r;
                }
            } // end else !tbl_outer_on
        }
    }
    // Official (t578/t579): dxa cell spacing on uniform-sz outer borders.
    // 1..3 col × 1..3 row Hello matrices: width +2w*(n_cols+1); height
    // +(n_rows+1)*(2w+sz) with per-cell top gap on every row and bottom on last.
    if cell_spacing_dxa.is_some() {
        let outer = [borders.top, borders.left, borders.bottom, borders.right];
        if !outer.iter().all(|e| e.on) {
            return Err(unsupported());
        }
        let sz = borders.top.sz_twip.max(1);
        if !outer.iter().all(|e| e.sz_twip == borders.top.sz_twip) {
            return Err(unsupported());
        }
        let w = cell_spacing_dxa.unwrap_or(0);
        if let Some(c0) = col_widths.get_mut(0) {
            *c0 = c0.saturating_add(w.saturating_mul(4));
        }
        for c in col_widths.iter_mut().skip(1) {
            *c = c.saturating_add(w.saturating_mul(2));
        }
        margin_left = margin_left
            .saturating_add(w.saturating_mul(2))
            .saturating_add(sz / 2);
        margin_right = margin_right.saturating_add(w.saturating_mul(2));
        let gap = w.saturating_mul(2).saturating_add(sz);
        for (ri, row) in rows.iter_mut().enumerate() {
            for cell in row.cells.iter_mut() {
                let top = cell.margin_top.unwrap_or(margin_top).saturating_add(gap);
                cell.margin_top = Some(top);
                if ri + 1 == n_rows {
                    let bot = cell
                        .margin_bottom
                        .unwrap_or(margin_bottom)
                        .saturating_add(gap);
                    cell.margin_bottom = Some(bot);
                }
            }
        }
    }
    Ok(PendingTable {
        indent_twip: indent,
        width_pct,
        jc,
        col_widths,
        margin_top,
        margin_left,
        margin_bottom,
        margin_right,
        cell_spacing_dxa,
        rows,
        fills,
        pattern_fills,
        borders,
        merges,
        cell_borders,
    })
}

/// Official (t552/t563u/t579): first-row trPr jc packs the whole table.
/// center|right|left|end apply; both|distribute map to left at parse.
/// First-row trPr overrides tblPr on conflict (incl. explicit left).
/// Later-row jc alone does not move the table (t579 row2-only center ≡ left).
pub(super) fn resolve_table_jc(
    tbl_jc: Option<AlignPara>,
    rows: &[PendingRowBuild],
) -> Result<Option<AlignPara>, Error> {
    let first_row_jc = rows.first().and_then(|r| r.jc);
    match (tbl_jc, first_row_jc) {
        (_, Some(r)) => Ok(Some(r)),
        (t, None) => Ok(t),
    }
}

#[derive(Clone)]
pub(super) struct PendingRowBuild {
    pub(super) height: RowHeight,
    /// Official first-row trPr jc (t552/t563u/t579). left|center|right pack;
    /// both|distribute ≡ left. Overrides tblPr when present on row 0.
    pub(super) jc: Option<AlignPara>,
    pub(super) cells: Vec<PendingCellBuild>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CellTextDir {
    /// Default / lrTb / lrTbV (horizontal).
    LrTb,
    /// btLr: Latin rotated +90° (bottom→top).
    BtLr,
    /// tbRl: Latin rotated -90° (top→bottom).
    TbRl,
    /// tbLrV: measured Latin "Hi" matches BtLr placement family (t600).
    TbLrV,
    /// tbRlV: measured Latin "Hi" matches TbRl placement family (t600).
    TbRlV,
}

#[derive(Clone)]
pub(super) struct PendingCellBuild {
    pub(super) fill: Option<[u8; 3]>,
    /// Official tc shd stripe/cross 8x8 pattern (mask, fg, bg). None otherwise.
    pub(super) pattern_fill: Option<([u8; 8], [u8; 3], [u8; 3])>,
    pub(super) tc_w: Option<i64>,
    pub(super) grid_span: u32,
    pub(super) v_merge: Option<VMerge>,
    pub(super) h_merge: Option<VMerge>,
    pub(super) v_align: VAlign,
    pub(super) borders: Option<CellBorderSides>,
    /// Official tcFitText on/bare: equal inter-char gaps fill tcW−L−R borders.
    pub(super) fit_text: bool,
    /// Official tcPr textDirection (t600): vertical dirs rotate short Latin.
    pub(super) text_dir: CellTextDir,
    /// Per-side override of tblCellMar. None inherits table margin (default 0).
    /// Official (t550): tcMar left=108 ≡ tblCellMar left=108 Hello ink x;
    /// left=0 / empty / top|bottom|right-only 0 ≡ omitted.
    pub(super) margin_top: Option<i64>,
    pub(super) margin_left: Option<i64>,
    pub(super) margin_bottom: Option<i64>,
    pub(super) margin_right: Option<i64>,
    pub(super) paras: Vec<CellPara>,
}

pub(super) fn parse_plain_row(
    pkg: &Package,
    doc_part: &str,
    tr: &Element,
    _expect_cols: usize,
    dpi: RenderDpi,
    defaults: &RunFonts,
    nest: u32,
) -> Result<PendingRowBuild, Error> {
    let mut height = RowHeight::Auto;
    let mut row_jc: Option<AlignPara> = None;
    let mut cells: Vec<PendingCellBuild> = Vec::new();
    for child in tr.element_children() {
        match child.local_name() {
            "trPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "trHeight" => {
                            // Official (t512/t513 CLEAN_PUBLIC): <w:trHeight w:hRule="auto"/>
                            // with no val is pixel-identical to the same table without
                            // trHeight (tbl-plain, 0-px). Auto row height is the default.
                            if p.attr_local("val").is_none()
                                && p.attr_local("h").is_none()
                                && p.attr_local("hRule") == Some("auto")
                                && p.element_children().next().is_none()
                                && p.attrs.iter().all(|(name, _)| {
                                    local_of(name) == "hRule"
                                        || local_of(name) == "xmlns"
                                        || name.starts_with("xmlns:")
                                })
                            {
                                height = RowHeight::Auto;
                                continue;
                            }
                            let h = p
                                .attr_local("val")
                                .or_else(|| p.attr_local("h"))
                                .ok_or_else(unsupported)?;
                            let n = parse_twip(h)?;
                            let rule = p.attr_local("hRule").unwrap_or("atLeast");
                            match rule {
                                "exact" => height = RowHeight::Exact(n),
                                "atLeast" => height = RowHeight::AtLeast(n),
                                "auto" => {
                                    if n != 0 {
                                        return Err(unsupported());
                                    }
                                    height = RowHeight::Auto;
                                }
                                _ => return Err(unsupported()),
                            }
                        }
                        "gridAfter" | "gridBefore" | "wAfter" | "wBefore" => {
                            return Err(unsupported())
                        }
                        "tblHeader" | "cantSplit" => {
                            // Official on or off is a no-op on a short first/only-page
                            // one-cell Hello table. Header-row repeating and split
                            // packing are not invented.
                            let _ = parse_on_off(p, true)?;
                        }
                        "hidden" => {
                            // Official hidden on or off still paints this short
                            // one-cell Hello row. Hidden-row packing is not invented.
                            let _ = parse_on_off(p, true)?;
                        }
                        "jc" => {
                            // Official (t552): left|start ≡ omitted; center|right|end
                            // ≡ tblPr jc on a short auto Hello table (zero-px).
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen {
                                    return Err(unsupported());
                                }
                                seen = true;
                                let jc = parse_jc_val(value)?;
                                // Official (t563u): trPr both|distribute ≡ left.
                                let jc = match jc {
                                    AlignPara::Both | AlignPara::Distribute => AlignPara::Left,
                                    other => other,
                                };
                                // Official (t579): explicit left overrides tblPr right.
                                row_jc = Some(jc);
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "cnfStyle" => {}
                        // Official (t504): trPr divId=0 ≡ omitted on short Hello row.
                        "divId" => {
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen {
                                    return Err(unsupported());
                                }
                                seen = true;
                                let n: i64 = value.parse().map_err(|_| unsupported())?;
                                if n < 0 {
                                    return Err(unsupported());
                                }
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "ins" => {
                            // Official row ins still paints this short one-cell
                            // Hello row and shows no revision chrome.
                            // Official row del omits the row and is not invented.
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            accept_track_change(p)?;
                        }
                        "trPrChange" => ignore_pr_change(p, "trPr")?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "tc" => cells.push(parse_plain_cell(pkg, doc_part, child, dpi, defaults, nest)?),
            "tblPrEx" => accept_tbl_pr_ex_noop(child)?,
            _ => return Err(unsupported()),
        }
    }
    if cells.is_empty() {
        return Err(unsupported());
    }
    Ok(PendingRowBuild {
        height,
        jc: row_jc,
        cells,
    })
}

pub(super) fn in_cell_layout_float_image(floats: &[PendingFloat]) -> Result<PendingImage, Error> {
    if floats.len() != 1 {
        return Err(unsupported());
    }
    let f = &floats[0];
    if !f.layout_in_cell || f.watermark {
        return Err(unsupported());
    }
    if !matches!(f.wrap, FloatWrap::Square) {
        return Err(unsupported());
    }
    if !matches!(
        f.pos_h,
        FloatPosH::Align {
            from: HFrom::Margin,
            align: AlignH::Left
        }
    ) {
        return Err(unsupported());
    }
    if !matches!(
        f.pos_v,
        FloatPosV::Align {
            from: VFrom::Margin,
            align: AlignV::Top
        }
    ) {
        return Err(unsupported());
    }
    Ok(PendingImage {
        indent_twip: 0,
        before_twip: 0,
        after_twip: 0,
        page_break_before: false,
        keep_next: false,
        contextual_spacing: false,
        cx_emu: f.cx_emu,
        cy_emu: f.cy_emu,
        width_px: f.width_px,
        height_px: f.height_px,
        rgba: f.rgba.clone(),
    })
}

pub(super) fn parse_plain_cell(
    pkg: &Package,
    doc_part: &str,
    tc: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    nest: u32,
) -> Result<PendingCellBuild, Error> {
    let mut fill = None;
    let mut pattern_fill = None;
    let mut tc_w = None;
    let mut grid_span: u32 = 1;
    let mut v_merge = None;
    let mut h_merge = None;
    let mut v_align = VAlign::Top;
    let mut borders = None;
    let mut fit_text = false;
    let mut text_dir = CellTextDir::LrTb;
    let mut cell_margin_top: Option<i64> = None;
    let mut cell_margin_left: Option<i64> = None;
    let mut cell_margin_bottom: Option<i64> = None;
    let mut cell_margin_right: Option<i64> = None;
    let mut paras: Vec<CellPara> = Vec::new();
    for child in tc.element_children() {
        match child.local_name() {
            "tcPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "tcW" => {
                            let w = p.attr_local("w").ok_or_else(unsupported)?;
                            let ty = p.attr_local("type").unwrap_or("dxa");
                            match ty {
                                // Official ExportAsFixedFormat (t545): dxa=0 ≡
                                // omitted tcW on a one-cell Hello — both paint a
                                // content-sized cell (~text+L/R border), not tblGrid.
                                // Positive dxa still sets width.
                                "dxa" => {
                                    let n = parse_twip(w)?;
                                    if n < 0 {
                                        return Err(unsupported());
                                    }
                                    if n > 0 {
                                        tc_w = Some(n);
                                    }
                                }
                                "auto" | "nil" => {}
                                _ => return Err(unsupported()),
                            }
                        }
                        "shd" => {
                            if let Some(pat) = parse_tc_stripe_shd(p)? {
                                pattern_fill = Some(pat);
                            } else {
                                match parse_style_fill(pkg, doc_part, p)? {
                                    FillSpec::Solid(rgb) => fill = Some(rgb),
                                    FillSpec::Auto | FillSpec::Unset => {}
                                }
                            }
                        }
                        "gridSpan" => {
                            let raw = p.attr_local("val").ok_or_else(unsupported)?;
                            let n: u32 = raw.parse().map_err(|_| unsupported())?;
                            if n < 1 {
                                return Err(unsupported());
                            }
                            grid_span = n;
                        }
                        "vMerge" => {
                            let val = p.attr_local("val").unwrap_or("restart");
                            v_merge = Some(match val {
                                "restart" => VMerge::Restart,
                                "continue" => VMerge::Continue,
                                _ => return Err(unsupported()),
                            });
                        }
                        "vAlign" => {
                            let val = p.attr_local("val").unwrap_or("top");
                            v_align = match val {
                                "top" => VAlign::Top,
                                "center" => VAlign::Center,
                                "bottom" => VAlign::Bottom,
                                _ => return Err(unsupported()),
                            };
                        }
                        "hMerge" => {
                            let val = p.attr_local("val").unwrap_or("continue");
                            h_merge = Some(match val {
                                "restart" => VMerge::Restart,
                                "continue" => VMerge::Continue,
                                _ => return Err(unsupported()),
                            });
                        }
                        "tcBorders" => {
                            borders = Some(parse_cell_borders(p, Some((pkg, doc_part)))?)
                        }
                        // Official (t550): tcMar dxa sides override tblCellMar for
                        // that cell. left=108 ≡ tblCellMar left=108; left=0 ≡ plain.
                        "tcMar" => parse_tc_mar(
                            p,
                            &mut cell_margin_top,
                            &mut cell_margin_left,
                            &mut cell_margin_bottom,
                            &mut cell_margin_right,
                        )?,
                        "noWrap" => {
                            // Official on or off is a no-op on a short unwrapped
                            // one-cell Hello. Wrap packing when a line would wrap
                            // is not invented.
                            let _ = parse_on_off(p, true)?;
                        }
                        "tcFitText" => {
                            // Official val=0 ≡ omitted. On/bare expands equal
                            // inter-char gaps to fill tcW − L/R border sz (measured).
                            fit_text = parse_on_off(p, true)?;
                        }
                        "textDirection" => {
                            // Official (t580): lrTb/lrTbV ≡ horizontal no-op.
                            // Official (t600): btLr/tbRl/tbLrV/tbRlV rotate short
                            // Latin in a one-cell table (GDI ±90 escapement).
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen {
                                    return Err(unsupported());
                                }
                                text_dir = match value.as_str() {
                                    "lrTb" | "lrTbV" => CellTextDir::LrTb,
                                    "btLr" => CellTextDir::BtLr,
                                    "tbRl" => CellTextDir::TbRl,
                                    "tbLrV" => CellTextDir::TbLrV,
                                    "tbRlV" => CellTextDir::TbRlV,
                                    _ => return Err(unsupported()),
                                };
                                seen = true;
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "hideMark" => {
                            let _ = parse_on_off(p, true)?;
                        }
                        // Official (t505): tcPr divId >=0 ≡ omitted on short Hello cell.
                        "divId" => {
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen {
                                    return Err(unsupported());
                                }
                                seen = true;
                                let n: i64 = value.parse().map_err(|_| unsupported())?;
                                if n < 0 {
                                    return Err(unsupported());
                                }
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "cnfStyle" => {}
                        "tcPrChange" => ignore_pr_change(p, "tcPr")?,
                        "cellIns" | "cellDel" => ignore_cell_track(p)?,
                        "cellMerge" => ignore_cell_merge(p)?,
                        "headers" => accept_headers_noop(p)?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "p" => {
                let item = paragraph_kind(pkg, doc_part, child, dpi, defaults, None, None)?;
                reject_mirror_indents_outside_body(&item)?;
                if !item.floats.is_empty() {
                    match item.para {
                        StoryPara::Empty(flow) => {
                            let img = in_cell_layout_float_image(&item.floats)?;
                            paras.push(CellPara::InCellFloat { flow, img });
                        }
                        _ => return Err(unsupported()),
                    }
                } else {
                    match item.para {
                        StoryPara::Table(_) => return Err(unsupported()),
                        StoryPara::Empty(flow) => {
                            if flow.pbdr.is_some() {
                                return Err(unsupported());
                            }
                            paras.push(CellPara::Empty(flow));
                        }
                        StoryPara::Text(text) => {
                            if text.pbdr.is_some() {
                                return Err(unsupported());
                            }
                            paras.push(CellPara::Text(text));
                        }
                        StoryPara::Image(img) => paras.push(CellPara::Image(img)),
                        StoryPara::Mixed(mixed) => paras.push(CellPara::Mixed(mixed)),
                    }
                }
            }
            "tbl" => {
                paras.push(CellPara::Table(Box::new(parse_plain_table(
                    pkg,
                    doc_part,
                    child,
                    dpi,
                    defaults,
                    nest.saturating_add(1),
                )?)));
            }
            _ => return Err(unsupported()),
        }
    }
    if paras.is_empty() {
        return Err(unsupported());
    }
    let flagged = paras.iter().any(cell_contextual_spacing);
    reject_multi_item_contextual(flagged, paras.len())?;
    Ok(PendingCellBuild {
        fill,
        pattern_fill,
        tc_w,
        grid_span,
        v_merge,
        h_merge,
        v_align,
        borders,
        fit_text,
        text_dir,
        margin_top: cell_margin_top,
        margin_left: cell_margin_left,
        margin_bottom: cell_margin_bottom,
        margin_right: cell_margin_right,
        paras,
    })
}

/// Official tblW=auto with omitted or dxa=0 tcW on a short one-cell Hello:
/// outer cell width ≈ typo(Hello) + L/R logical border sz (measured 35px @96
/// vs tblGrid 2880). Positive tcW stays on preferred_auto_col_widths.
pub(super) fn autofit_one_cell_content_col_width(
    rows: &[PendingRowBuild],
    borders: &BorderSet,
    dpi: RenderDpi,
) -> Result<Option<i64>, Error> {
    if rows.len() != 1 || rows[0].cells.len() != 1 {
        return Ok(None);
    }
    let cell = &rows[0].cells[0];
    if cell.tc_w.is_some() || cell.grid_span != 1 {
        return Ok(None);
    }
    if cell.paras.len() != 1 {
        return Ok(None);
    }
    let CellPara::Text(line) = &cell.paras[0] else {
        return Ok(None);
    };
    if line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.list_marker.is_some()
        || line.bidi
        || line.text.contains('\n')
        || line.text.contains('\t')
    {
        // Unmeasured autofit stacks stay on tblGrid / NI.
        return Ok(None);
    }
    let measured = line.text.trim_end_matches(' ');
    if measured.is_empty() {
        return Ok(None);
    }
    let typo = typo_width_twip(measured, line.sz, &line.fonts, dpi, line.bold, line.italic)?;
    let left = cell.borders.and_then(|b| b.left).unwrap_or(borders.left);
    let right = cell.borders.and_then(|b| b.right).unwrap_or(borders.right);
    let bl = if left.on { left.sz_twip.max(0) } else { 0 };
    let br = if right.on { right.sz_twip.max(0) } else { 0 };
    let w = typo.saturating_add(bl).saturating_add(br);
    if w <= 0 {
        return Err(unsupported());
    }
    Ok(Some(w))
}

pub(super) fn preferred_auto_col_widths(rows: &[PendingRowBuild], n: usize) -> Option<Vec<i64>> {
    if n == 0 || rows.is_empty() {
        return None;
    }
    if rows
        .iter()
        .any(|row| row.cells.len() != n || row.cells.iter().any(|c| c.grid_span != 1))
    {
        return None;
    }
    let mut widths = Vec::with_capacity(n);
    for ci in 0..n {
        let w = rows[0].cells[ci].tc_w?;
        if w <= 0 || !rows.iter().all(|row| row.cells[ci].tc_w == Some(w)) {
            return None;
        }
        widths.push(w);
    }
    Some(widths)
}

#[allow(dead_code)]
/// Direct tblPr/w:shd carrying themeFill. Official ExportAsFixedFormat
/// (t459u) does not paint it, so it is accepted as a no-op. Only the
/// measured shape is accepted: val omitted or clear, themeFill present,
/// optional themeFillTint / themeFillShade, no other attributes, no children.
fn tbl_pr_theme_fill_noop(shd: &Element) -> bool {
    if shd.element_children().next().is_some() {
        return false;
    }
    let mut saw_theme_fill = false;
    for (name, value) in shd.attrs.iter() {
        match local_of(name) {
            "val" => {
                if value != "clear" {
                    return false;
                }
            }
            "themeFill" => saw_theme_fill = true,
            "themeFillTint" | "themeFillShade" => {}
            _ => return false,
        }
    }
    saw_theme_fill
}

pub(super) fn parse_shd_fill(shd: &Element) -> Result<[u8; 3], Error> {
    let fill = shd.attr_local("fill").ok_or_else(unsupported)?;
    if fill.eq_ignore_ascii_case("auto") {
        return Err(unsupported());
    }
    parse_rgb_hex(fill)
}

pub(super) fn parse_rgb_hex(raw: &str) -> Result<[u8; 3], Error> {
    let s = raw.trim();
    if s.len() != 6 {
        return Err(unsupported());
    }
    let n = u32::from_str_radix(s, 16).map_err(|_| unsupported())?;
    Ok([
        ((n >> 16) & 0xff) as u8,
        ((n >> 8) & 0xff) as u8,
        (n & 0xff) as u8,
    ])
}

/// 本切片只画 `single` + `auto`/`000000`；`nil`/`none` 为无边；其它 NI。
#[allow(dead_code)]
pub(super) fn border_is_single_black(el: &Element) -> Result<bool, Error> {
    let val = el.attr_local("val").unwrap_or("nil");
    match val {
        "nil" | "none" => Ok(false),
        "single" => {
            let color = el.attr_local("color").unwrap_or("auto");
            if !(color.eq_ignore_ascii_case("auto") || color.eq_ignore_ascii_case("000000")) {
                return Err(unsupported());
            }
            // sz 缺省或正的八分之一磅；96dpi 下 4 与 6 官方都是约 1 像素。
            let sz = el.attr_local("sz").unwrap_or("4");
            let sz_eighths: i64 = sz.parse().map_err(|_| unsupported())?;
            if sz_eighths <= 0 {
                // 允许常见细线 2/4/8（¼/½/1 pt）；都画成 1px 黑（oracle 半磅=1px）。
                return Err(unsupported());
            }
            Ok(true)
        }
        _ => Err(unsupported()),
    }
}

/// Official (t605): tblBorders wave family — same diagonal stamps as
/// `paint_wave_art_bdr_box`, written into the page RGB buffer (table paint
/// path has no Page RuleBlit list).
fn paint_wave_art_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    left: i64,
    top: i64,
    outer_w: i64,
    outer_h: i64,
    kind: RunBorderKind,
    color: [u8; 3],
    dpi: RenderDpi,
) -> Result<(), Error> {
    paint_wave_art_rgb_sides(
        rgb,
        page_w,
        page_h,
        left,
        top,
        outer_w,
        outer_h,
        Some((kind, color)),
        Some((kind, color)),
        Some((kind, color)),
        Some((kind, color)),
        dpi,
    )
}

/// Official (t605 XPS@96): per-side wave family stamps on the table outer rect.
/// `None` skips that side (partial borders). Mixed kind/color use each side's pair.
fn paint_wave_art_rgb_sides(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    left: i64,
    top: i64,
    outer_w: i64,
    outer_h: i64,
    top_e: Option<(RunBorderKind, [u8; 3])>,
    left_e: Option<(RunBorderKind, [u8; 3])>,
    bottom_e: Option<(RunBorderKind, [u8; 3])>,
    right_e: Option<(RunBorderKind, [u8; 3])>,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if outer_w <= 0 || outer_h <= 0 {
        return Ok(());
    }
    let px_twip = 15i64;
    let period = 120i64;
    let seg = 60i64;
    let right = left.saturating_add(outer_w);
    let bottom = top.saturating_add(outer_h);
    let stamp = |rgb: &mut [u8], x_twip: i64, y_twip: i64, color: [u8; 3]| -> Result<(), Error> {
        let x = twip_px_unclamped(x_twip, dpi)? as i32;
        let y = twip_px_unclamped(y_twip, dpi)? as i32;
        let w = twip_px_unclamped(px_twip, dpi)?.max(1) as i32;
        fill_rect_rgb(
            rgb,
            page_w,
            page_h,
            x,
            y,
            x.saturating_add(w),
            y.saturating_add(w),
            color,
        )?;
        Ok(())
    };
    if let Some((kind, color)) = top_e {
        let rows = match kind {
            RunBorderKind::DoubleWave => 2i64,
            _ => 1i64,
        };
        let dense = matches!(kind, RunBorderKind::DashDotStroked);
        for row in 0..rows {
            let y0 = top.saturating_add(row.saturating_mul(px_twip.saturating_mul(3)));
            let mut x = left;
            while x + seg <= right {
                for i in 0i64..4 {
                    let dx = i.saturating_mul(px_twip);
                    stamp(rgb, x.saturating_add(dx), y0.saturating_add(dx), color)?;
                    if dense {
                        stamp(
                            rgb,
                            x.saturating_add(dx).saturating_add(px_twip),
                            y0.saturating_add(dx),
                            color,
                        )?;
                    }
                }
                x = x.saturating_add(period);
            }
        }
    }
    if let Some((kind, color)) = bottom_e {
        let rows = match kind {
            RunBorderKind::DoubleWave => 2i64,
            _ => 1i64,
        };
        // dashDotStroked dense offset is top/left-only (t605 pre-split).
        for row in 0..rows {
            let y0 = bottom
                .saturating_sub(px_twip)
                .saturating_sub(row.saturating_mul(px_twip.saturating_mul(3)));
            let mut x = left;
            while x + seg <= right {
                for i in 0i64..4 {
                    let dx = i.saturating_mul(px_twip);
                    stamp(rgb, x.saturating_add(dx), y0.saturating_sub(dx), color)?;
                }
                x = x.saturating_add(period);
            }
        }
    }
    if let Some((kind, color)) = left_e {
        let rows = match kind {
            RunBorderKind::DoubleWave => 2i64,
            _ => 1i64,
        };
        let dense = matches!(kind, RunBorderKind::DashDotStroked);
        for row in 0..rows {
            let x0 = left.saturating_add(row.saturating_mul(px_twip.saturating_mul(3)));
            let mut y = top;
            while y + seg <= bottom {
                for i in 0i64..4 {
                    let dy = i.saturating_mul(px_twip);
                    stamp(rgb, x0.saturating_add(dy), y.saturating_add(dy), color)?;
                    if dense {
                        stamp(
                            rgb,
                            x0.saturating_add(dy),
                            y.saturating_add(dy).saturating_add(px_twip),
                            color,
                        )?;
                    }
                }
                y = y.saturating_add(period);
            }
        }
    }
    if let Some((kind, color)) = right_e {
        let rows = match kind {
            RunBorderKind::DoubleWave => 2i64,
            _ => 1i64,
        };
        // dashDotStroked dense offset is top/left-only (t605 pre-split).
        for row in 0..rows {
            let x0 = right
                .saturating_sub(px_twip)
                .saturating_sub(row.saturating_mul(px_twip.saturating_mul(3)));
            let mut y = top;
            while y + seg <= bottom {
                for i in 0i64..4 {
                    let dy = i.saturating_mul(px_twip);
                    stamp(rgb, x0.saturating_sub(dy), y.saturating_add(dy), color)?;
                }
                y = y.saturating_add(period);
            }
        }
    }
    Ok(())
}

/// Official (t613/t615 XPS@96): one cell with solid|dashed tcBorders shadow in a
/// multi-cell table (siblings omit tcBorders) paints an independent shadow box on
/// that cell's outer grid rect. XPS fills sz-thick Path rects for both main strokes
/// and shadow strips (sz=12 → ~2px@96); not the 1px table-stroke contract.
/// Full four-side: top inset by sz then sz-thick main; left main+strip; right/bottom L
/// (main + shadow). Partial (leftonly): sz-thick top/bottom span the outer width
/// including the left shadow x-range; left strip runs between them.
fn paint_cell_solid_shadow_box(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    edges: [BorderEdge; 4],
    dpi: RenderDpi,
) -> Result<(), Error> {
    let [t, l, b, r] = edges;
    let sz = t
        .sz_twip
        .max(l.sz_twip)
        .max(b.sz_twip)
        .max(r.sz_twip)
        .max(1);
    let sz_px = i64::from(twip_px_unclamped(sz, dpi)?).max(1) as i32;
    let color = t.color;
    // Outer bands occupied by top/bottom (main [+ shadow L on bottom]).
    let top_band = if t.shadow {
        sz_px.saturating_mul(2)
    } else if t.on {
        sz_px
    } else {
        0
    };
    let bot_band = if b.shadow {
        sz_px.saturating_mul(2)
    } else if b.on {
        sz_px
    } else {
        0
    };
    let y_inner0 = top.saturating_add(top_band);
    let y_inner1 = bottom.saturating_sub(bot_band);
    // Horizontal mains.
    if t.on {
        let y0 = if t.shadow {
            top.saturating_add(sz_px)
        } else {
            top
        };
        let y1 = y0.saturating_add(sz_px);
        let mut x0 = left;
        let mut x1 = right;
        if t.shadow {
            // XPS full: top mid + TL/TR corner caps cover left_main..right_main
            // (skip only the outer shadow strips).
            if l.shadow {
                x0 = x0.saturating_add(sz_px);
            } else if l.on {
                x0 = x0.saturating_add(sz_px);
            }
            if r.shadow {
                x1 = x1.saturating_sub(sz_px);
            } else if r.on {
                x1 = x1.saturating_sub(sz_px);
            }
        } else {
            // Partial: top spans through left shadow column (XPS leftonly).
            // Keep full outer width; left/right verticals meet below.
        }
        fill_rect_rgb(rgb, page_w, page_h, x0, y0, x1, y1, color)?;
    }
    if b.on {
        let y1 = if b.shadow {
            bottom.saturating_sub(sz_px)
        } else {
            bottom
        };
        let y0 = y1.saturating_sub(sz_px);
        let mut x0 = left;
        let mut x1 = right;
        if b.shadow {
            // XPS full: bot main (+ left/right main corner caps) covers
            // left_main..right_main_end; skip only outer shadow strips.
            if l.shadow || l.on {
                x0 = x0.saturating_add(sz_px);
            }
            if r.shadow || r.on {
                x1 = x1.saturating_sub(sz_px);
            }
        } else {
            // Partial (leftonly): bottom mid + BR span full outer width
            // including left shadow x (XPS leftonly).
        }
        fill_rect_rgb(rgb, page_w, page_h, x0, y0, x1, y1, color)?;
        if b.shadow {
            // XPS: bot sh mid starts after left main (2sz) and a second path
            // extends under right main through right outer; right L also fills
            // the right-sh column for the whole bottom band.
            let mut sx0 = left;
            let sx1 = right;
            if l.shadow {
                sx0 = sx0.saturating_add(sz_px.saturating_mul(2));
            } else if l.on {
                sx0 = sx0.saturating_add(sz_px);
            }
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                sx0,
                bottom.saturating_sub(sz_px),
                sx1,
                bottom,
                color,
            )?;
        }
    }
    // Vertical mains + left/right shadow strips between horizontal bands.
    if l.on {
        let mut x0 = left;
        if l.shadow {
            // Shadow strip on outer left.
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                left,
                y_inner0,
                left.saturating_add(sz_px),
                y_inner1,
                color,
            )?;
            x0 = left.saturating_add(sz_px);
        }
        fill_rect_rgb(
            rgb,
            page_w,
            page_h,
            x0,
            y_inner0,
            x0.saturating_add(sz_px),
            y_inner1,
            color,
        )?;
    }
    if r.on {
        let mut x1 = right;
        if r.shadow {
            // Right shadow strip extends through bottom L corner (XPS full).
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                right.saturating_sub(sz_px),
                y_inner0,
                right,
                bottom,
                color,
            )?;
            x1 = right.saturating_sub(sz_px);
        }
        fill_rect_rgb(
            rgb,
            page_w,
            page_h,
            x1.saturating_sub(sz_px),
            y_inner0,
            x1,
            y_inner1,
            color,
        )?;
        if r.shadow {
            // Bottom-right corner under bottom main (rest of L).
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                right.saturating_sub(sz_px),
                y_inner1,
                right,
                bottom,
                color,
            )?;
        }
    }
    Ok(())
}

/// Official (t615 XPS@96): outer-rect growth beyond content for a tc shadow box.
/// Unshadowed ON side: +sz (sz-thick main). Shadowed top: +2sz (inset gap + main).
/// Shadowed bottom: +2sz (main + bottom L).
pub(super) fn tc_shadow_box_top_extra(edges: [BorderEdge; 4]) -> i64 {
    let t = edges[0];
    if !t.on {
        return 0;
    }
    let sz = t.sz_twip.max(1);
    if t.shadow {
        sz.saturating_mul(2)
    } else {
        sz
    }
}

/// See [`tc_shadow_box_top_extra`].
pub(super) fn tc_shadow_box_bot_extra(edges: [BorderEdge; 4]) -> i64 {
    let b = edges[2];
    if !b.on {
        return 0;
    }
    let sz = b.sz_twip.max(1);
    if b.shadow {
        sz.saturating_mul(2)
    } else {
        sz
    }
}

/// Official (t615 XPS@96): left content inset (not column growth — gridCol
/// already includes the left band). Shadowed left: +2sz (strip + main). ON
/// unshadowed: +sz (main only).
pub(super) fn tc_shadow_box_left_extra(edges: [BorderEdge; 4]) -> i64 {
    let l = edges[1];
    if !l.on {
        return 0;
    }
    let sz = l.sz_twip.max(1);
    if l.shadow {
        sz.saturating_mul(2)
    } else {
        sz
    }
}

/// Official (t615 XPS@96): right outer growth. Shadowed right: +2sz (main + strip).
/// ON unshadowed: +sz (main only) — leftonly right edge.
pub(super) fn tc_shadow_box_right_extra(edges: [BorderEdge; 4]) -> i64 {
    let r = edges[3];
    if !r.on {
        return 0;
    }
    let sz = r.sz_twip.max(1);
    if r.shadow {
        sz.saturating_mul(2)
    } else {
        sz
    }
}

pub(super) fn full_tc_solid_shadow(sides: &CellBorderSides) -> Option<[BorderEdge; 4]> {
    // All four sides shadowed (uniform full shadow box).
    tc_solid_shadow_box(sides, true)
}

/// Four-side solid|dashed box; require_all_shadow selects full vs partial
/// (1-cell t604: any side may carry shadow).
pub(super) fn tc_solid_shadow_box(
    sides: &CellBorderSides,
    require_all_shadow: bool,
) -> Option<[BorderEdge; 4]> {
    // Official (t616 PDF@96): orthogonal shadow box coexists with tc diagonals.
    let (Some(t), Some(l), Some(b), Some(r)) = (sides.top, sides.left, sides.bottom, sides.right)
    else {
        return None;
    };
    let outer = [t, l, b, r];
    if !outer.iter().all(|e| {
        e.on && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
            && e.kind == t.kind
            && e.sz_twip == t.sz_twip
            && e.color == t.color
    }) {
        return None;
    }
    if require_all_shadow {
        if !outer.iter().all(|e| e.shadow) {
            return None;
        }
    } else if !outer.iter().any(|e| e.shadow) {
        return None;
    }
    Some(outer)
}


/// Official ExportAsFixedFormat (hmerge-tcborders noborder-* / conflict):
/// tblBorders off; one or more cells carry partial solid|dashed tcBorders
/// with no shadow (single left/bottom/shared edge, or right=nil vs left=single
/// on the shared grid). Generic resolved_*_edge paints them; full four-side
/// plain boxes remain tc_plain_box.
fn tc_partial_plain_noshadow(sides: &CellBorderSides) -> bool {
    let ortho = [sides.top, sides.left, sides.bottom, sides.right];
    let mut any = false;
    for edge in ortho {
        let Some(e) = edge else {
            continue;
        };
        any = true;
        if e.shadow {
            return false;
        }
        if e.on && !matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed) {
            return false;
        }
    }
    let diag_on = sides.tl2br.map(|e| e.on).unwrap_or(false)
        || sides.tr2bl.map(|e| e.on).unwrap_or(false);
    any && !diag_on
}

/// Four-side solid|dashed tcBorders with no shadow on any side.
/// Official (t580 c12-leftcell/rightcell PDF@96): such an explicit plain
/// sibling beside a full tc shadow box paints like the plain cell of
/// mixed-tblon (tbl solid no-shadow + subset tc shadow).
pub(super) fn tc_plain_box(sides: &CellBorderSides) -> Option<[BorderEdge; 4]> {
    let (Some(t), Some(l), Some(b), Some(r)) = (sides.top, sides.left, sides.bottom, sides.right)
    else {
        return None;
    };
    let outer = [t, l, b, r];
    if !outer.iter().all(|e| {
        e.on && !e.shadow
            && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
            && e.kind == t.kind
            && e.sz_twip == t.sz_twip
            && e.color == t.color
    }) {
        return None;
    }
    Some(outer)
}

pub(super) fn paint_table(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    tbl: &TableBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let x0 = twip_px_unclamped(tbl.left_twip, dpi)? as i32;
    let y0 = twip_px_unclamped(tbl.top_twip, dpi)? as i32;
    if x0 < 0 || y0 < 0 {
        return Err(unsupported());
    }
    // 累计网格线像素（与 Word PDF 累计取整一致）。
    let mut xs = vec![x0];
    let mut acc = tbl.left_twip;
    for w in &tbl.col_widths {
        acc = acc.saturating_add(*w);
        xs.push(twip_px_unclamped(acc, dpi)? as i32);
    }
    let mut ys = vec![y0];
    acc = tbl.top_twip;
    for h in &tbl.row_heights {
        acc = acc.saturating_add(*h);
        ys.push(twip_px_unclamped(acc, dpi)? as i32);
    }
    let right = *xs.last().unwrap();
    let bottom = *ys.last().unwrap();
    if right > page_w as i32 || bottom > page_h as i32 {
        return Err(unsupported());
    }

    // 官方 Export 把单元格 shd / themeFill 填到网格线（有边时也不内缩）；边框后画，叠在填色上。
    // 不把官方 PDF 的 1 通道色差或表线抗锯齿拟合成填色。
    for &(r0, c0, r1, c1, color) in &tbl.fills {
        if r1 >= ys.len() || c1 >= xs.len() || r1 <= r0 || c1 <= c0 {
            return Err(unsupported());
        }
        fill_rect_rgb(rgb, page_w, page_h, xs[c0], ys[r0], xs[c1], ys[r1], color)?;
    }
    // Official tc shd stripe/cross uses the same page-absolute 8x8 Pattern as
    // paragraph/run shd, painted to the cell grid lines before borders.
    for &(r0, c0, r1, c1, mask, fg, bg) in &tbl.pattern_fills {
        if r1 >= ys.len() || c1 >= xs.len() || r1 <= r0 || c1 <= c0 {
            return Err(unsupported());
        }
        let mut left = tbl.left_twip;
        for w in &tbl.col_widths[..c0] {
            left = left.saturating_add(*w);
        }
        let mut right = left;
        for w in &tbl.col_widths[c0..c1] {
            right = right.saturating_add(*w);
        }
        let mut top = tbl.top_twip;
        for h in &tbl.row_heights[..r0] {
            top = top.saturating_add(*h);
        }
        let mut bottom = top;
        for h in &tbl.row_heights[r0..r1] {
            bottom = bottom.saturating_add(*h);
        }
        let blit = PatternFillBlit {
            left_twip: left,
            top_twip: top,
            width_twip: right.saturating_sub(left),
            thickness_twip: bottom.saturating_sub(top),
            mask,
            fg,
            bg,
        };
        paint_pattern_fill(rgb, page_w, page_h, &blit, dpi)?;
    }

    let n_rows = tbl.row_heights.len();
    let n_cols = tbl.col_widths.len();
    // Official (t613 XPS@96): multi-cell leftcell/rightcell — subset of cells
    // carry solid|dashed shadow; siblings omit tcBorders; table outer borders
    // off. Paint one independent shadow box per shadowed cell, then diagonals.
    // Official (t617 XPS@96): same subset with tblBorders solid no-shadow (no
    // insideH/V) paints shadow boxes plus sz-thick plain sides on empty cells.
    {
        let tbl_outer_on = tbl.borders.top.on
            || tbl.borders.left.on
            || tbl.borders.bottom.on
            || tbl.borders.right.on
            || tbl.borders.inside_h.on
            || tbl.borders.inside_v.on;
        let tbl_solid_noshadow = {
            let outer = [
                tbl.borders.top,
                tbl.borders.left,
                tbl.borders.bottom,
                tbl.borders.right,
            ];
            let t = tbl.borders.top;
            tbl_outer_on
                && !tbl.borders.inside_h.on
                && !tbl.borders.inside_v.on
                && outer.iter().all(|e| {
                    e.on && !e.shadow
                        && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                        && e.kind == t.kind
                        && e.sz_twip == t.sz_twip
                        && e.color == t.color
                })
        };
        if (n_rows > 1 || n_cols > 1) && (!tbl_outer_on || tbl_solid_noshadow) {
            let mut boxes: Vec<(usize, usize, [BorderEdge; 4])> = Vec::new();
            let mut empty_cells: Vec<(usize, usize)> = Vec::new();
            let mut plain_cells: Vec<(usize, usize, [BorderEdge; 4])> = Vec::new();
            let mut other = false;
            for (ri, row) in tbl.cell_borders.iter().enumerate() {
                for (ci, cell) in row.iter().enumerate() {
                    match cell {
                        None => empty_cells.push((ri, ci)),
                        Some(sides) => {
                            if let Some(edges) = tc_solid_shadow_box(sides, false) {
                                boxes.push((ri, ci, edges));
                            } else if !tbl_outer_on && tc_plain_box(sides).is_some() {
                                // Explicit plain sibling (c12-leftcell/rightcell).
                                plain_cells.push((ri, ci, tc_plain_box(sides).unwrap()));
                            } else if tc_diagonal_only(sides) {
                                // Regression from 351f2fec: a cell whose tcBorders
                                // carry only tl2br|tr2bl (merge-h/merge-v diagonal,
                                // diagonal without tblBorders) is not a shadow box.
                                // Leave it to the generic grid paint; diagonals are
                                // drawn by paint_table_cell_diagonals afterwards.
                            } else if tc_partial_plain_noshadow(sides) {
                                // Official noborder-left/bottom/shared + conflict
                                // (tblBorders off, partial solid|dashed tcBorders):
                                // fall through to resolved_*_edge grid paint.
                            } else {
                                other = true;
                            }
                        }
                    }
                }
            }
            if other {
                return Err(unsupported());
            }
            if !boxes.is_empty() {
                if tbl_solid_noshadow && empty_cells.is_empty() {
                    return Err(unsupported());
                }
                if !tbl_outer_on && !empty_cells.is_empty() {
                    // leftcell/rightcell path; empty siblings OK
                }
                for &(ri, ci, edges) in &boxes {
                    if ri + 1 >= ys.len() || ci + 1 >= xs.len() {
                        return Err(unsupported());
                    }
                    paint_cell_solid_shadow_box(
                        rgb,
                        page_w,
                        page_h,
                        xs[ci],
                        ys[ri],
                        xs[ci + 1],
                        ys[ri + 1],
                        edges,
                        dpi,
                    )?;
                }
                if tbl_solid_noshadow {
                    paint_mixed_tblon_plain_cells(
                        rgb,
                        page_w,
                        page_h,
                        tbl,
                        &xs,
                        &ys,
                        &boxes,
                        &empty_cells,
                        dpi,
                    )?;
                } else if !plain_cells.is_empty() {
                    if !empty_cells.is_empty() {
                        return Err(unsupported());
                    }
                    paint_explicit_plain_cells(
                        rgb,
                        page_w,
                        page_h,
                        tbl,
                        &xs,
                        &ys,
                        &boxes,
                        &plain_cells,
                        dpi,
                    )?;
                }
                paint_table_cell_diagonals(rgb, page_w, page_h, tbl, &xs, &ys, dpi)?;
                return Ok(());
            }
        }
    }
    // Twip grid anchors for compound bands (same cumulative row/col widths).
    // Official (t576): right outer compound extends past gridCol by extra; that
    // extra is already folded into tbl.col_widths[last] at layout.
    let mut x_twips = vec![tbl.left_twip];
    let mut acc_tw = tbl.left_twip;
    for w in &tbl.col_widths {
        acc_tw = acc_tw.saturating_add(*w);
        x_twips.push(acc_tw);
    }
    let mut y_twips = vec![tbl.top_twip];
    acc_tw = tbl.top_twip;
    for h in &tbl.row_heights {
        acc_tw = acc_tw.saturating_add(*h);
        y_twips.push(acc_tw);
    }
    // Official (t577/t604): tblBorders solid shadow: main strokes inset on
    // shadowed left/top; bottom/right mains pull in. sh = max outer inset so
    // partial shadows (left-only) still shift/strip.
    let sh = border_shadow_inset(tbl.borders.top)
        .max(border_shadow_inset(tbl.borders.left))
        .max(border_shadow_inset(tbl.borders.bottom))
        .max(border_shadow_inset(tbl.borders.right));
    let sh_px = if sh > 0 {
        i64::from(twip_px_unclamped(sh, dpi)?) as i32
    } else {
        0
    };
    // Official (t605 XPS@96): tblBorders wave|doubleWave|dashDotStroked on any
    // subset of outer sides paint per-side border-art stamps on the full table
    // outer rect (1-cell or multi-cell). Off/nil sides skipped. Mixed kind/color
    // per side measured. insideH/V wave stamps interior grid lines.
    // wave+shadow (all four outer wave + shadow) paints shifted frame + black L.
    let waveish = |k: RunBorderKind| {
        matches!(
            k,
            RunBorderKind::Wave | RunBorderKind::DoubleWave | RunBorderKind::DashDotStroked
        )
    };
    let sides = [
        tbl.borders.top,
        tbl.borders.left,
        tbl.borders.bottom,
        tbl.borders.right,
    ];
    if sides.iter().any(|e| e.on && waveish(e.kind))
        || (tbl.borders.inside_h.on && waveish(tbl.borders.inside_h.kind))
        || (tbl.borders.inside_v.on && waveish(tbl.borders.inside_v.kind))
    {
        let wave_shadow = sides
            .iter()
            .all(|e| e.on && e.shadow && e.kind == RunBorderKind::Wave)
            && !tbl.borders.inside_h.shadow
            && !tbl.borders.inside_v.shadow;
        if !wave_shadow
            && (sides.iter().any(|e| e.shadow)
                || tbl.borders.inside_h.shadow
                || tbl.borders.inside_v.shadow)
        {
            return Err(unsupported());
        }
        // Non-wave sides that are on (solid/dash/…) stay NI in this path.
        for e in &sides {
            if e.on && !waveish(e.kind) {
                return Err(unsupported());
            }
        }
        if tbl.borders.inside_h.on && !waveish(tbl.borders.inside_h.kind) {
            return Err(unsupported());
        }
        if tbl.borders.inside_v.on && !waveish(tbl.borders.inside_v.kind) {
            return Err(unsupported());
        }
        let edge_of = |e: BorderEdge| -> Option<(RunBorderKind, [u8; 3])> {
            if e.on && waveish(e.kind) {
                Some((e.kind, e.color))
            } else {
                None
            }
        };
        let left = x_twips[0];
        let mut top = y_twips[0];
        let mut outer_w = x_twips[n_cols].saturating_sub(left);
        let mut outer_h = y_twips[n_rows].saturating_sub(top);
        if wave_shadow {
            // Official (t605 XPS@96): wave frame sits one art band lower; the
            // right band and the bottom shadow strip are inside the grown
            // outer rect. Left wave stays on the outer left.
            let band = WAVE_ART_BAND_TWIP;
            top = top.saturating_add(band);
            outer_w = outer_w.saturating_sub(band);
            outer_h = outer_h.saturating_sub(band.saturating_mul(2));
        }
        paint_wave_art_rgb_sides(
            rgb,
            page_w,
            page_h,
            left,
            top,
            outer_w,
            outer_h,
            edge_of(tbl.borders.top),
            edge_of(tbl.borders.left),
            edge_of(tbl.borders.bottom),
            edge_of(tbl.borders.right),
            dpi,
        )?;
        // Official (t605 XPS@96): insideH/V wave stamps on interior grid lines.
        if let Some((kind, color)) = edge_of(tbl.borders.inside_h) {
            for i in 1..n_rows {
                paint_wave_art_rgb_sides(
                    rgb,
                    page_w,
                    page_h,
                    left,
                    y_twips[i],
                    outer_w,
                    60,
                    Some((kind, color)),
                    None,
                    None,
                    None,
                    dpi,
                )?;
            }
        }
        if let Some((kind, color)) = edge_of(tbl.borders.inside_v) {
            for i in 1..n_cols {
                paint_wave_art_rgb_sides(
                    rgb,
                    page_w,
                    page_h,
                    x_twips[i],
                    top,
                    60,
                    outer_h,
                    None,
                    Some((kind, color)),
                    None,
                    None,
                    dpi,
                )?;
            }
        }
        if wave_shadow {
            paint_tbl_wave_shadow_strips(rgb, page_w, page_h, &xs, &ys, dpi)?;
        }
        return Ok(());
    }
    // 横线：按列分段，穿过纵向合并内部的段不画。格级 tcBorders 覆盖或继承表边，共享边任一侧为开则画。
    for i in 0..ys.len() {
        for c in 0..n_cols {
            if merge_covers_h(&tbl.merges, i, c) {
                continue;
            }
            let edge = resolved_h_edge(tbl, i, c);
            if !edge.on {
                continue;
            }
            if matches!(
                edge.kind,
                RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
            ) {
                let emboss = matches!(edge.kind, RunBorderKind::ThreeDEmboss);
                // Top/inside grow +y; bottom outer grows inward (-y) with
                // swapped highlight order (t576).
                let dir: i32 = if i == n_rows { -1 } else { 1 };
                paint_table_h_threed(
                    rgb,
                    page_w,
                    page_h,
                    x_twips[c],
                    x_twips[c + 1],
                    y_twips[i],
                    edge.sz_twip,
                    emboss,
                    dir,
                    dpi,
                )?;
            } else if table_band_strokes(edge.kind, edge.sz_twip).is_some() {
                // Official (t576): top/insideH bands grow +y from the grid line;
                // bottom outer grows -y (inward from the outer edge).
                let dir: i32 = if i == n_rows { -1 } else { 1 };
                paint_table_h_compound(
                    rgb,
                    page_w,
                    page_h,
                    x_twips[c],
                    x_twips[c + 1],
                    y_twips[i],
                    edge,
                    dir,
                    dpi,
                )?;
            } else {
                // Official (t574): dash cycles reuse run-bdr units × sz_twip on
                // the same 1px table stroke path as solid (no thickness invent).
                // Official (t577/t604): outer top/bottom with shadow shift by ±sh_px.
                // Horizontal ends inset only when the adjoining vertical side
                // also carries shadow (partial left-only keeps full span).
                let mut y = ys[i];
                let mut x_a = xs[c];
                let mut x_b = xs[c + 1];
                if sh_px > 0 && edge.shadow {
                    if i == 0 {
                        y = y.saturating_add(sh_px);
                        if tbl.borders.left.shadow {
                            x_a = x_a.saturating_add(sh_px);
                        }
                        if tbl.borders.right.shadow {
                            x_b = x_b.saturating_sub(sh_px);
                        }
                    } else if i == n_rows {
                        y = y.saturating_sub(sh_px);
                        if tbl.borders.left.shadow {
                            x_a = x_a.saturating_add(sh_px);
                        }
                        if tbl.borders.right.shadow {
                            x_b = x_b.saturating_sub(sh_px);
                        }
                    }
                }
                paint_table_hline(rgb, page_w, page_h, x_a, x_b, y, edge, dpi)?;
            }
        }
    }
    // 竖线：按行分段，穿过横向合并内部的段不画。
    for i in 0..xs.len() {
        for r in 0..n_rows {
            if merge_covers_v(&tbl.merges, i, r) {
                continue;
            }
            let edge = resolved_v_edge(tbl, i, r);
            if !edge.on {
                continue;
            }
            if matches!(
                edge.kind,
                RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
            ) {
                let emboss = matches!(edge.kind, RunBorderKind::ThreeDEmboss);
                let dir: i32 = if i == n_cols { -1 } else { 1 };
                paint_table_v_threed(
                    rgb,
                    page_w,
                    page_h,
                    y_twips[r],
                    y_twips[r + 1],
                    x_twips[i],
                    edge.sz_twip,
                    emboss,
                    dir,
                    dpi,
                )?;
            } else if table_band_strokes(edge.kind, edge.sz_twip).is_some() {
                // Official (t576): left/insideV bands grow +x; right outer -x
                // from the (possibly expanded) last grid line.
                let dir: i32 = if i == n_cols { -1 } else { 1 };
                paint_table_v_compound(
                    rgb,
                    page_w,
                    page_h,
                    y_twips[r],
                    y_twips[r + 1],
                    x_twips[i],
                    edge,
                    dir,
                    dpi,
                )?;
            } else {
                // Official (t577/t604): outer left/right with shadow shift by ±sh_px.
                // Vertical ends inset only when adjoining horizontal side shadows.
                let mut x = xs[i];
                let mut y_a = ys[r];
                let mut y_b = ys[r + 1];
                if sh_px > 0 && edge.shadow {
                    if i == 0 {
                        x = x.saturating_add(sh_px);
                        if tbl.borders.top.shadow {
                            y_a = y_a.saturating_add(sh_px);
                        }
                        if tbl.borders.bottom.shadow {
                            y_b = y_b.saturating_sub(sh_px);
                        }
                    } else if i == n_cols {
                        x = x.saturating_sub(sh_px);
                        if tbl.borders.top.shadow {
                            y_a = y_a.saturating_add(sh_px);
                        }
                        if tbl.borders.bottom.shadow {
                            y_b = y_b.saturating_sub(sh_px);
                        }
                    }
                }
                paint_table_vline(rgb, page_w, page_h, y_a, y_b, x, edge, dpi)?;
            }
        }
    }
    // Official (t577/t604): solid shadow strips. Full four-side: left strip +
    // right/bottom L. Partial: paint only strips for sides that carry shadow
    // (measured left-only / top-only / bottom-left on 1-cell Hello).
    if sh_px > 0
        && (tbl.borders.top.shadow
            || tbl.borders.left.shadow
            || tbl.borders.bottom.shadow
            || tbl.borders.right.shadow)
    {
        let color = tbl.borders.top.color;
        let left = xs[0];
        let top = ys[0];
        let right = *xs.last().unwrap();
        let bottom = *ys.last().unwrap();
        if tbl.borders.left.shadow {
            // Extra left strip: x in [left, left+sh), y in [top+sh, bottom-sh).
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                left,
                top.saturating_add(sh_px),
                left.saturating_add(sh_px),
                bottom.saturating_sub(sh_px),
                color,
            )?;
        }
        if tbl.borders.right.shadow {
            // Right L: x in [right-sh, right), y in [top+sh, bottom).
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                right.saturating_sub(sh_px),
                top.saturating_add(sh_px),
                right,
                bottom,
                color,
            )?;
        }
        if tbl.borders.bottom.shadow {
            // Bottom L: y in [bottom-sh, bottom), x in [left+sh, right-sh).
            let x0 = if tbl.borders.left.shadow {
                left.saturating_add(sh_px)
            } else {
                left
            };
            let x1 = if tbl.borders.right.shadow {
                right.saturating_sub(sh_px)
            } else {
                right
            };
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                x0,
                bottom.saturating_sub(sh_px),
                x1,
                bottom,
                color,
            )?;
        }
    }

    paint_table_cell_diagonals(rgb, page_w, page_h, tbl, &xs, &ys, dpi)?;
    Ok(())
}

/// Official (t575u/t578/t616): tcBorders diagonals as 1px strokes; also after
/// per-cell shadow boxes. tblBorders diagonals are zero-px / never stored.

/// Official (t617 XPS@96): empty cells beside a tc shadow box get sz-thick
/// plain sides from tblBorders (no shadow). Top sits on the row outer top;
/// bottom aligns with the shadowed cells' bottom main (above their L strip);
/// the shared vertical with a shadowed neighbor is omitted (shadow owns it).
/// Official (t580 c12-leftcell/rightcell PDF@96): tblBorders off; one cell has
/// a full tc shadow box and the sibling has explicit four-side plain
/// tcBorders. The plain sibling paints sz-thick top/bottom like mixed-tblon.
/// Plain cell right of the shadow box: no left (shadow owns the shared edge),
/// right outer drawn. Plain cell left of the shadow box: left outer drawn,
/// shared edge is the shadow box left strip+main.
fn paint_explicit_plain_cells(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    tbl: &TableBlit,
    xs: &[i32],
    ys: &[i32],
    boxes: &[(usize, usize, [BorderEdge; 4])],
    plain_cells: &[(usize, usize, [BorderEdge; 4])],
    dpi: RenderDpi,
) -> Result<(), Error> {
    let shadowed: std::collections::HashSet<(usize, usize)> =
        boxes.iter().map(|&(r, c, _)| (r, c)).collect();
    for &(ri, ci, edges) in plain_cells {
        if ri + 1 >= ys.len() || ci + 1 >= xs.len() {
            return Err(unsupported());
        }
        let [pt, pl, pb, pr] = edges;
        let color = pt.color;
        let sz = pt.sz_twip.max(1);
        let sz_px = i64::from(twip_px_unclamped(sz, dpi)?).max(1) as i32;
        let left = xs[ci];
        let right = xs[ci + 1];
        let top = ys[ri];
        let bottom = ys[ri + 1];
        let mut bot_l = 0i32;
        for &(br, _bc, bedges) in boxes {
            if br == ri && bedges[2].shadow {
                bot_l = bot_l.max(sz_px);
            }
        }
        let plain_bottom = bottom.saturating_sub(bot_l);
        let left_shadowed = ci > 0 && shadowed.contains(&(ri, ci - 1));
        let right_shadowed = shadowed.contains(&(ri, ci + 1));
        let right_on = pr.on && ci + 1 == tbl.col_widths.len() && !right_shadowed;
        let left_on = pl.on && ci == 0 && !left_shadowed;
        if pt.on && ri == 0 {
            let x1 = if right_on {
                right.saturating_sub(sz_px)
            } else {
                right
            };
            let x0 = if left_on {
                left.saturating_add(sz_px)
            } else {
                left
            };
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                x0,
                top,
                x1,
                top.saturating_add(sz_px),
                color,
            )?;
        }
        if pb.on && ri + 1 == tbl.row_heights.len() {
            let x1 = if right_on {
                right.saturating_sub(sz_px)
            } else {
                right
            };
            let x0 = if left_on {
                left.saturating_add(sz_px)
            } else {
                left
            };
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                x0,
                plain_bottom.saturating_sub(sz_px),
                x1,
                plain_bottom,
                color,
            )?;
        }
        if left_on {
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                left,
                top.saturating_add(sz_px),
                left.saturating_add(sz_px),
                plain_bottom.saturating_sub(sz_px),
                color,
            )?;
        }
        if right_on {
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                right.saturating_sub(sz_px),
                top,
                right,
                plain_bottom,
                color,
            )?;
        }
    }
    Ok(())
}

fn paint_mixed_tblon_plain_cells(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    tbl: &TableBlit,
    xs: &[i32],
    ys: &[i32],
    boxes: &[(usize, usize, [BorderEdge; 4])],
    empty_cells: &[(usize, usize)],
    dpi: RenderDpi,
) -> Result<(), Error> {
    let color = tbl.borders.top.color;
    let sz = tbl.borders.top.sz_twip.max(1);
    let sz_px = i64::from(twip_px_unclamped(sz, dpi)?).max(1) as i32;
    let shadowed: std::collections::HashSet<(usize, usize)> =
        boxes.iter().map(|&(r, c, _)| (r, c)).collect();
    for &(ri, ci) in empty_cells {
        if ri + 1 >= ys.len() || ci + 1 >= xs.len() {
            return Err(unsupported());
        }
        let left = xs[ci];
        let right = xs[ci + 1];
        let top = ys[ri];
        let bottom = ys[ri + 1];
        // Bottom of plain cell matches sibling shadow bot-main (exclude L).
        let mut bot_l = 0i32;
        for &(br, _bc, edges) in boxes {
            if br == ri && edges[2].shadow {
                bot_l = bot_l.max(sz_px);
            }
        }
        let plain_bottom = bottom.saturating_sub(bot_l);
        let left_shadowed = ci > 0 && shadowed.contains(&(ri, ci - 1));
        let right_shadowed = shadowed.contains(&(ri, ci + 1));
        let top_on = tbl.borders.top.on && ri == 0;
        let bot_on = tbl.borders.bottom.on && ri + 1 == tbl.row_heights.len();
        let left_on = tbl.borders.left.on && ci == 0 && !left_shadowed;
        let right_on = tbl.borders.right.on && ci + 1 == tbl.col_widths.len() && !right_shadowed;
        // No insideV: shared edge with shadowed neighbor omitted.
        if top_on {
            let mut x0 = left;
            let mut x1 = right;
            if left_on {
                x0 = x0.saturating_add(sz_px);
            }
            if right_on {
                x1 = x1.saturating_sub(sz_px);
            }
            // XPS: top spans from abutting shadow outer (left) through before right main.
            if left_shadowed {
                x0 = left; // starts at shared boundary (= shadow right outer)
            }
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                x0,
                top,
                x1,
                top.saturating_add(sz_px),
                color,
            )?;
        }
        if bot_on {
            let mut x0 = left;
            let mut x1 = right;
            if left_on {
                x0 = x0.saturating_add(sz_px);
            }
            if right_on {
                x1 = x1.saturating_sub(sz_px);
            }
            if left_shadowed {
                x0 = left;
            }
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                x0,
                plain_bottom.saturating_sub(sz_px),
                x1,
                plain_bottom,
                color,
            )?;
        }
        if left_on {
            let y0 = if top_on {
                top.saturating_add(sz_px)
            } else {
                top
            };
            let y1 = if bot_on {
                plain_bottom.saturating_sub(sz_px)
            } else {
                plain_bottom
            };
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                left,
                y0,
                left.saturating_add(sz_px),
                y1,
                color,
            )?;
        }
        if right_on {
            // XPS TR corner extends through top band; right strip from after top
            // through bottom main (inclusive of bottom corner pieces).
            let y0 = top;
            let y1 = plain_bottom;
            fill_rect_rgb(
                rgb,
                page_w,
                page_h,
                right.saturating_sub(sz_px),
                y0,
                right,
                y1,
                color,
            )?;
        }
    }
    Ok(())
}

/// tcBorders with an on tl2br|tr2bl and no orthogonal side on.
fn tc_diagonal_only(sides: &CellBorderSides) -> bool {
    let diag_on =
        sides.tl2br.map(|e| e.on).unwrap_or(false) || sides.tr2bl.map(|e| e.on).unwrap_or(false);
    let ortho_on = [sides.top, sides.left, sides.bottom, sides.right]
        .iter()
        .any(|e| e.map(|e| e.on).unwrap_or(false));
    diag_on && !ortho_on
}

/// Official (t605 XPS@96): tblBorders wave + shadow, black strips.
/// Outer rect already grew +band top/right and +2*band bottom.
/// left: x [L+band, L+2*band), y [T+2*band, B-2*band)  (inside left wave)
/// right: x [R-band, R), y [T+2*band, B)               (outside right wave)
/// bottom: y [B-band, B), x [L+2*band, R)               (below bottom wave)
fn paint_tbl_wave_shadow_strips(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
) -> Result<(), Error> {
    let band = twip_px_unclamped(WAVE_ART_BAND_TWIP, dpi)? as i32;
    let left = xs[0];
    let top = ys[0];
    let right = *xs.last().unwrap();
    let bottom = *ys.last().unwrap();
    let black = [0, 0, 0];
    fill_rect_rgb(
        rgb,
        page_w,
        page_h,
        left.saturating_add(band),
        top.saturating_add(band.saturating_mul(2)),
        left.saturating_add(band.saturating_mul(2)),
        bottom.saturating_sub(band.saturating_mul(2)),
        black,
    )?;
    fill_rect_rgb(
        rgb,
        page_w,
        page_h,
        right.saturating_sub(band),
        top.saturating_add(band.saturating_mul(2)),
        right,
        bottom,
        black,
    )?;
    fill_rect_rgb(
        rgb,
        page_w,
        page_h,
        left.saturating_add(band.saturating_mul(2)),
        bottom.saturating_sub(band),
        right,
        bottom,
        black,
    )?;
    Ok(())
}

fn paint_table_cell_diagonals(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    tbl: &TableBlit,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
) -> Result<(), Error> {
    let n_rows = tbl.row_heights.len();
    let n_cols = tbl.col_widths.len();
    for r in 0..n_rows {
        for c in 0..n_cols {
            let Some(Some(sides)) = tbl.cell_borders.get(r).and_then(|row| row.get(c)) else {
                continue;
            };
            let tl = sides.tl2br.filter(|e| e.on);
            let tr = sides.tr2bl.filter(|e| e.on);
            if tl.is_none() && tr.is_none() {
                continue;
            }
            let (r0, c0, r1, c1) = cell_diag_span(&tbl.merges, r, c);
            if r0 != r || c0 != c {
                continue;
            }
            if c1 >= xs.len() || r1 >= ys.len() || r1 <= r0 || c1 <= c0 {
                return Err(unsupported());
            }
            let x0 = xs[c0].saturating_add(1);
            let x1 = xs[c1].saturating_sub(1);
            let y0 = ys[r0].saturating_add(1);
            let y1 = ys[r1].saturating_sub(1);
            if x1 <= x0 || y1 <= y0 {
                return Err(unsupported());
            }
            if let Some(edge) = tl {
                paint_table_diag(rgb, page_w, page_h, x0, y0, x1, y1, edge, dpi)?;
            }
            if let Some(edge) = tr {
                paint_table_diag(rgb, page_w, page_h, x1, y0, x0, y1, edge, dpi)?;
            }
        }
    }
    Ok(())
}

fn paint_table_diag(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    edge: BorderEdge,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(cycle) = page_bdr_dash_cycle(edge.kind) else {
        return dline_rgb(rgb, page_w, page_h, x0, y0, x1, y1, edge.color);
    };
    // Official (t578): dashed/dotted diagonals share solid endpoints. Keep the
    // 1px table-stroke contract; walk Bresenham with run-bdr dash × sz_twip.
    let th = edge.sz_twip.max(1);
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 {
        1
    } else if x0 > x1 {
        -1
    } else {
        0
    };
    let sy = if y0 < y1 {
        1
    } else if y0 > y1 {
        -1
    } else {
        0
    };
    let mut x = x0;
    let mut y = y0;
    let mut err = dx - dy;
    let mut phase = 0usize;
    let mut remain = 0i32;
    let mut on = true;
    let mut first = true;
    loop {
        if remain <= 0 {
            let (on_u, off_u) = cycle[phase % cycle.len()];
            if first || !on {
                // start or resume with an ON segment
                let on_twip = on_u.saturating_mul(th).max(1);
                remain = i64::from(twip_px_unclamped(on_twip, dpi)?).max(1) as i32;
                on = true;
                first = false;
            } else {
                // finished ON → OFF, then advance phase
                let off_twip = off_u.saturating_mul(th);
                remain = i64::from(twip_px_unclamped(off_twip, dpi)?) as i32;
                on = false;
                phase = phase.saturating_add(1);
                if remain <= 0 {
                    continue;
                }
            }
        }
        if on {
            dline_rgb(rgb, page_w, page_h, x, y, x, y, edge.color)?;
        }
        remain -= 1;
        if x == x1 && y == y1 {
            break;
        }
        let e2 = err * 2;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
    }
    Ok(())
}

fn cell_diag_span(merges: &[MergeRect], r: usize, c: usize) -> (usize, usize, usize, usize) {
    for m in merges {
        if m.r0 == r && m.c0 == c {
            return (m.r0, m.c0, m.r1, m.c1);
        }
    }
    (r, c, r + 1, c + 1)
}

fn paint_table_hline(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x1: i32,
    x2: i32,
    y: i32,
    edge: BorderEdge,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(cycle) = page_bdr_dash_cycle(edge.kind) else {
        return hline_rgb(rgb, page_w, page_h, x1, x2, y, edge.color);
    };
    let th = edge.sz_twip.max(1);
    let (a, b) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
    let mut x = a;
    let mut i = 0usize;
    while x <= b {
        let (on_u, off_u) = cycle[i % cycle.len()];
        let on_twip = on_u.saturating_mul(th).max(1);
        let off_twip = off_u.saturating_mul(th);
        let on_px = i64::from(twip_px_unclamped(on_twip, dpi)?).max(1) as i32;
        let off_px = i64::from(twip_px_unclamped(off_twip, dpi)?) as i32;
        let seg_end = (x.saturating_add(on_px).saturating_sub(1)).min(b);
        if seg_end >= x {
            hline_rgb(rgb, page_w, page_h, x, seg_end, y, edge.color)?;
        }
        let step = on_px.saturating_add(off_px);
        if step <= 0 {
            break;
        }
        x = x.saturating_add(step);
        i = i.saturating_add(1);
    }
    Ok(())
}

fn threed_band_plan(sz: i64, emboss: bool, outward_is_highlight: bool) -> ([i64; 3], [[u8; 3]; 3]) {
    let outer = (sz / 2).max(15);
    let mid_th = sz.max(1);
    let light = [192u8, 192, 192];
    let mid_c = [96u8, 96, 96];
    let dark = [0u8, 0, 0];
    let thicknesses = [outer, mid_th, outer];
    // outward_is_highlight: top/left for emboss, bottom/right for engrave.
    let cols = if outward_is_highlight {
        [light, mid_c, dark]
    } else {
        [dark, mid_c, light]
    };
    let _ = emboss;
    (thicknesses, cols)
}

fn paint_table_h_threed(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x1_twip: i64,
    x2_twip: i64,
    y_twip: i64,
    sz: i64,
    emboss: bool,
    dir: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    // dir>+0 top/inside: emboss highlight outward; dir<0 bottom: emboss shadow outward.
    let outward_hi = if dir >= 0 { emboss } else { !emboss };
    let (thicknesses, cols) = threed_band_plan(sz, emboss, outward_hi);
    let (xa, xb) = if x1_twip <= x2_twip {
        (x1_twip, x2_twip)
    } else {
        (x2_twip, x1_twip)
    };
    let mut inset = 0i64;
    for i in 0..3 {
        let stroke = thicknesses[i];
        let top = if dir >= 0 {
            y_twip.saturating_add(inset)
        } else {
            y_twip.saturating_sub(inset).saturating_sub(stroke)
        };
        let x0 = twip_px_unclamped(xa, dpi)? as i32;
        let x1 = twip_px_unclamped(xb, dpi)? as i32;
        let y0 = twip_px_unclamped(top, dpi)? as i32;
        let y1 = twip_px_unclamped(top.saturating_add(stroke.max(1)), dpi)? as i32;
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (y0, y1) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        fill_rect_rgb(
            rgb,
            page_w,
            page_h,
            x0,
            y0,
            x1.max(x0 + 1),
            y1.max(y0 + 1),
            cols[i],
        )?;
        inset = inset.saturating_add(stroke);
    }
    Ok(())
}

fn paint_table_v_threed(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    y1_twip: i64,
    y2_twip: i64,
    x_twip: i64,
    sz: i64,
    emboss: bool,
    dir: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let outward_hi = if dir >= 0 { emboss } else { !emboss };
    let (thicknesses, cols) = threed_band_plan(sz, emboss, outward_hi);
    let (ya, yb) = if y1_twip <= y2_twip {
        (y1_twip, y2_twip)
    } else {
        (y2_twip, y1_twip)
    };
    let mut inset = 0i64;
    for i in 0..3 {
        let stroke = thicknesses[i];
        let left = if dir >= 0 {
            x_twip.saturating_add(inset)
        } else {
            x_twip.saturating_sub(inset).saturating_sub(stroke)
        };
        let x0 = twip_px_unclamped(left, dpi)? as i32;
        let x1 = twip_px_unclamped(left.saturating_add(stroke.max(1)), dpi)? as i32;
        let y0 = twip_px_unclamped(ya, dpi)? as i32;
        let y1 = twip_px_unclamped(yb, dpi)? as i32;
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (y0, y1) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        fill_rect_rgb(
            rgb,
            page_w,
            page_h,
            x0,
            y0,
            x1.max(x0 + 1),
            y1.max(y0 + 1),
            cols[i],
        )?;
        inset = inset.saturating_add(stroke);
    }
    Ok(())
}

fn paint_table_h_compound(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x1_twip: i64,
    x2_twip: i64,
    y_twip: i64,
    edge: BorderEdge,
    dir: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let th = edge.sz_twip.max(1);
    let Some((strokes, gap)) = table_band_strokes(edge.kind, th) else {
        return Ok(());
    };
    let (xa, xb) = if x1_twip <= x2_twip {
        (x1_twip, x2_twip)
    } else {
        (x2_twip, x1_twip)
    };
    let mut inset = 0i64;
    for (i, &stroke) in strokes.iter().enumerate() {
        let top = if dir >= 0 {
            y_twip.saturating_add(inset)
        } else {
            y_twip.saturating_sub(inset).saturating_sub(stroke)
        };
        let x0 = twip_px_unclamped(xa, dpi)? as i32;
        let x1 = twip_px_unclamped(xb, dpi)? as i32;
        let y0 = twip_px_unclamped(top, dpi)? as i32;
        let y1 = twip_px_unclamped(top.saturating_add(stroke.max(1)), dpi)? as i32;
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (y0, y1) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        fill_rect_rgb(
            rgb,
            page_w,
            page_h,
            x0,
            y0,
            x1.max(x0 + 1),
            y1.max(y0 + 1),
            edge.color,
        )?;
        if i + 1 < strokes.len() {
            inset = inset.saturating_add(stroke).saturating_add(gap);
        }
    }
    Ok(())
}

fn paint_table_v_compound(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    y1_twip: i64,
    y2_twip: i64,
    x_twip: i64,
    edge: BorderEdge,
    dir: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let th = edge.sz_twip.max(1);
    let Some((strokes, gap)) = table_band_strokes(edge.kind, th) else {
        return Ok(());
    };
    let (ya, yb) = if y1_twip <= y2_twip {
        (y1_twip, y2_twip)
    } else {
        (y2_twip, y1_twip)
    };
    let mut inset = 0i64;
    for (i, &stroke) in strokes.iter().enumerate() {
        let left = if dir >= 0 {
            x_twip.saturating_add(inset)
        } else {
            x_twip.saturating_sub(inset).saturating_sub(stroke)
        };
        let x0 = twip_px_unclamped(left, dpi)? as i32;
        let x1 = twip_px_unclamped(left.saturating_add(stroke.max(1)), dpi)? as i32;
        let y0 = twip_px_unclamped(ya, dpi)? as i32;
        let y1 = twip_px_unclamped(yb, dpi)? as i32;
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (y0, y1) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        fill_rect_rgb(
            rgb,
            page_w,
            page_h,
            x0,
            y0,
            x1.max(x0 + 1),
            y1.max(y0 + 1),
            edge.color,
        )?;
        if i + 1 < strokes.len() {
            inset = inset.saturating_add(stroke).saturating_add(gap);
        }
    }
    Ok(())
}

fn paint_table_vline(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    y1: i32,
    y2: i32,
    x: i32,
    edge: BorderEdge,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(cycle) = page_bdr_dash_cycle(edge.kind) else {
        return vline_rgb(rgb, page_w, page_h, y1, y2, x, edge.color);
    };
    let th = edge.sz_twip.max(1);
    let (a, b) = if y1 <= y2 { (y1, y2) } else { (y2, y1) };
    let mut y = a;
    let mut i = 0usize;
    while y <= b {
        let (on_u, off_u) = cycle[i % cycle.len()];
        let on_twip = on_u.saturating_mul(th).max(1);
        let off_twip = off_u.saturating_mul(th);
        let on_px = i64::from(twip_px_unclamped(on_twip, dpi)?).max(1) as i32;
        let off_px = i64::from(twip_px_unclamped(off_twip, dpi)?) as i32;
        let seg_end = (y.saturating_add(on_px).saturating_sub(1)).min(b);
        if seg_end >= y {
            vline_rgb(rgb, page_w, page_h, y, seg_end, x, edge.color)?;
        }
        let step = on_px.saturating_add(off_px);
        if step <= 0 {
            break;
        }
        y = y.saturating_add(step);
        i = i.saturating_add(1);
    }
    Ok(())
}

pub(super) fn fill_rect_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: [u8; 3],
) -> Result<(), Error> {
    if x2 <= x1 || y2 <= y1 {
        return Ok(());
    }
    for y in y1..y2 {
        if y < 0 || y >= page_h as i32 {
            continue;
        }
        for x in x1..x2 {
            if x < 0 || x >= page_w as i32 {
                continue;
            }
            let i = (y as usize * page_w as usize + x as usize) * 3;
            rgb[i] = color[0];
            rgb[i + 1] = color[1];
            rgb[i + 2] = color[2];
        }
    }
    Ok(())
}

pub(super) fn hline_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x1: i32,
    x2: i32,
    y: i32,
    color: [u8; 3],
) -> Result<(), Error> {
    if y < 0 || y >= page_h as i32 {
        return Ok(());
    }
    let (a, b) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
    for x in a..=b {
        if x < 0 || x >= page_w as i32 {
            continue;
        }
        let i = (y as usize * page_w as usize + x as usize) * 3;
        rgb[i] = color[0];
        rgb[i + 1] = color[1];
        rgb[i + 2] = color[2];
    }
    Ok(())
}

pub(super) fn vline_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    y1: i32,
    y2: i32,
    x: i32,
    color: [u8; 3],
) -> Result<(), Error> {
    if x < 0 || x >= page_w as i32 {
        return Ok(());
    }
    let (a, b) = if y1 <= y2 { (y1, y2) } else { (y2, y1) };
    for y in a..=b {
        if y < 0 || y >= page_h as i32 {
            continue;
        }
        let i = (y as usize * page_w as usize + x as usize) * 3;
        rgb[i] = color[0];
        rgb[i + 1] = color[1];
        rgb[i + 2] = color[2];
    }
    Ok(())
}

/// Official tcBorders diagonal: 1px solid stroke (Bresenham), same contract as
/// orthogonal table strokes that stay 1px regardless of w:sz.
fn dline_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    mut x0: i32,
    mut y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
) -> Result<(), Error> {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x0 >= 0 && y0 >= 0 && x0 < page_w as i32 && y0 < page_h as i32 {
            let i = (y0 as usize * page_w as usize + x0 as usize) * 3;
            rgb[i] = color[0];
            rgb[i + 1] = color[1];
            rgb[i + 2] = color[2];
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = err * 2;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
    Ok(())
}

pub(super) fn push_shd_fill(
    page: &mut Page,
    left: i64,
    top: i64,
    width: i64,
    height: i64,
    color: [u8; 3],
) {
    if width <= 0 || height <= 0 {
        return;
    }
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: height,
        color,
    });
}

pub(super) fn push_shd_paint(
    page: &mut Page,
    left: i64,
    top: i64,
    width: i64,
    height: i64,
    paint: ShdPaint,
) {
    if width <= 0 || height <= 0 {
        return;
    }
    match paint {
        ShdPaint::Solid(color) => push_shd_fill(page, left, top, width, height, color),
        ShdPaint::Pattern { mask, fg, bg } => page.pattern_fills.push(PatternFillBlit {
            left_twip: left,
            top_twip: top,
            width_twip: width,
            thickness_twip: height,
            mask,
            fg,
            bg,
        }),
    }
}

pub(super) fn side_space(side: Option<PageBorderSide>, fallback: i64) -> i64 {
    side.map(|s| s.space_twip).unwrap_or(fallback)
}

/// Official ExportAsFixedFormat (t575u): pgBorders space keeps the low 5 bits
/// of the point value (32≡0, 36≡4, 48≡16, 60≡28). Same mask for page and text.
pub(super) fn page_border_space_eff_twip(space_twip: i64) -> i64 {
    let pt = space_twip / 20;
    (pt & 31) * 20
}

fn side_sz(side: Option<PageBorderSide>, fallback: i64) -> i64 {
    side.map(|s| s.sz_twip).unwrap_or(fallback)
}

pub(super) fn push_border_rule(
    page: &mut Page,
    left: i64,
    top: i64,
    width: i64,
    thickness: i64,
    color: [u8; 3],
) {
    if width <= 0 || thickness <= 0 {
        return;
    }
    page.rules.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: thickness,
        color,
    });
}

/// Official run-bdr dash cycles vs line width `th` (= sz_twip), reused for pBdr/pgBorders.
pub(super) fn page_bdr_dash_cycle(kind: RunBorderKind) -> Option<&'static [(i64, i64)]> {
    match kind {
        RunBorderKind::Solid => None,
        RunBorderKind::Dashed => Some(&[(3, 1)]),
        RunBorderKind::Dotted => Some(&[(1, 1)]),
        RunBorderKind::DotDash => Some(&[(3, 1), (1, 1)]),
        RunBorderKind::DotDotDash => Some(&[(3, 1), (1, 1), (1, 1)]),
        RunBorderKind::DashSmallGap => Some(&[(4, 1)]),
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave => None,
        _ => None,
    }
}

fn page_bdr_band_strokes(side: PageBorderSide) -> Option<(Vec<i64>, i64)> {
    let sz = side.sz_twip.max(1);
    let th = sz;
    let thin_med = (sz / 2).max(1);
    match side.kind {
        RunBorderKind::Double => Some((vec![th, th], th)),
        RunBorderKind::Triple => Some((vec![th, th, th], th)),
        RunBorderKind::ThinThickSmallGap => Some((vec![th, 15], 15)),
        RunBorderKind::ThickThinSmallGap => Some((vec![15, th], 15)),
        RunBorderKind::ThinThickThinSmallGap => Some((vec![15, th, 15], 15)),
        RunBorderKind::ThinThickMediumGap => Some((vec![th, thin_med], thin_med)),
        RunBorderKind::ThickThinMediumGap => Some((vec![thin_med, th], thin_med)),
        RunBorderKind::ThinThickThinMediumGap => Some((vec![thin_med, th, thin_med], thin_med)),
        RunBorderKind::ThinThickLargeGap => Some((vec![30, 15], sz)),
        RunBorderKind::ThickThinLargeGap => Some((vec![15, 30], sz)),
        RunBorderKind::ThinThickThinLargeGap => Some((vec![15, 30, 15], sz)),
        _ => None,
    }
}

/// Official (t576) tblBorders/tcBorders compound strokes: same invent-free
/// run-bdr band list as page_bdr_band_strokes / w:bdr.
pub(super) fn table_band_strokes(kind: RunBorderKind, sz_twip: i64) -> Option<(Vec<i64>, i64)> {
    let sz = sz_twip.max(1);
    let th = sz;
    let thin_med = (sz / 2).max(1);
    match kind {
        RunBorderKind::Double => Some((vec![th, th], th)),
        RunBorderKind::Triple => Some((vec![th, th, th], th)),
        RunBorderKind::ThinThickSmallGap => Some((vec![th, 15], 15)),
        RunBorderKind::ThickThinSmallGap => Some((vec![15, th], 15)),
        RunBorderKind::ThinThickThinSmallGap => Some((vec![15, th, 15], 15)),
        RunBorderKind::ThinThickMediumGap => Some((vec![th, thin_med], thin_med)),
        RunBorderKind::ThickThinMediumGap => Some((vec![thin_med, th], thin_med)),
        RunBorderKind::ThinThickThinMediumGap => Some((vec![thin_med, th, thin_med], thin_med)),
        RunBorderKind::ThinThickLargeGap => Some((vec![30, 15], sz)),
        RunBorderKind::ThickThinLargeGap => Some((vec![15, 30], sz)),
        RunBorderKind::ThinThickThinLargeGap => Some((vec![15, 30, 15], sz)),
        _ => None,
    }
}

/// Official (t576) compound pad (space=0 on tblBorders): same as run-bdr /
/// page_border_side_pad without space.
pub(super) fn border_edge_pad(edge: BorderEdge) -> i64 {
    if !edge.on {
        return 0;
    }
    let sz = edge.sz_twip.max(1);
    match edge.kind {
        RunBorderKind::Double => sz.saturating_mul(3),
        RunBorderKind::Triple => sz.saturating_mul(5),
        RunBorderKind::ThinThickSmallGap | RunBorderKind::ThickThinSmallGap => {
            sz.saturating_add(30)
        }
        RunBorderKind::ThinThickThinSmallGap => sz.saturating_add(60),
        RunBorderKind::ThinThickMediumGap | RunBorderKind::ThickThinMediumGap => {
            sz.saturating_mul(2)
        }
        RunBorderKind::ThinThickThinMediumGap => sz.saturating_mul(3),
        RunBorderKind::ThinThickLargeGap | RunBorderKind::ThickThinLargeGap => {
            sz.saturating_add(45)
        }
        RunBorderKind::ThinThickThinLargeGap => sz.saturating_mul(2).saturating_add(60),
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave => {
            let outer = (sz / 2).max(15);
            sz.saturating_add(outer.saturating_mul(2))
        }
        _ => sz,
    }
}

/// Official (t576): layout growth beyond solid = pad - sz (0 for solid/dash).
pub(super) fn border_edge_extra(edge: BorderEdge) -> i64 {
    if !edge.on {
        return 0;
    }
    border_edge_pad(edge).saturating_sub(edge.sz_twip.max(1))
}

/// Official (t577) tblBorders solid shadow inset/L thickness (= sz_twip).
pub(super) fn border_shadow_inset(edge: BorderEdge) -> i64 {
    if edge.on && edge.shadow {
        if edge.kind == RunBorderKind::Wave {
            // Official (t605 XPS@96): wave shadow offset/strip equals the wave
            // art band (4 diagonal 1px steps + 1px stamp = 75 twip), not sz.
            WAVE_ART_BAND_TWIP
        } else {
            edge.sz_twip.max(1)
        }
    } else {
        0
    }
}

/// Official (t605 XPS@96): bottom outer growth for tblBorders shadow.
/// Wave shadow grows by two art bands (shifted wave + black strip below).
/// Solid|dashed keep one sz inset/L.
pub(super) fn border_shadow_bottom_extra(edge: BorderEdge) -> i64 {
    if edge.on && edge.shadow && edge.kind == RunBorderKind::Wave {
        WAVE_ART_BAND_TWIP.saturating_mul(2)
    } else {
        border_shadow_inset(edge)
    }
}

/// Wave-family art band thickness at the measured sz=12 table borders.
const WAVE_ART_BAND_TWIP: i64 = 75;

fn push_border_h(
    page: &mut Page,
    left: i64,
    top: i64,
    length: i64,
    th: i64,
    color: [u8; 3],
    cycle: Option<&[(i64, i64)]>,
) {
    if length <= 0 || th <= 0 {
        return;
    }
    let Some(cycle) = cycle else {
        push_border_rule(page, left, top, length, th, color);
        return;
    };
    let mut x = left;
    let end = left.saturating_add(length);
    let mut i = 0usize;
    while x < end {
        let (on_u, off_u) = cycle[i % cycle.len()];
        let on = on_u.saturating_mul(th).max(1);
        let off = off_u.saturating_mul(th);
        let seg = on.min(end.saturating_sub(x));
        if seg > 0 {
            push_border_rule(page, x, top, seg, th, color);
        }
        x = x.saturating_add(on.saturating_add(off));
        i = i.saturating_add(1);
        if on.saturating_add(off) <= 0 {
            break;
        }
    }
}

fn push_border_v(
    page: &mut Page,
    left: i64,
    top: i64,
    th: i64,
    length: i64,
    color: [u8; 3],
    cycle: Option<&[(i64, i64)]>,
) {
    if length <= 0 || th <= 0 {
        return;
    }
    let Some(cycle) = cycle else {
        push_border_rule(page, left, top, th, length, color);
        return;
    };
    let mut y = top;
    let end = top.saturating_add(length);
    let mut i = 0usize;
    while y < end {
        let (on_u, off_u) = cycle[i % cycle.len()];
        let on = on_u.saturating_mul(th).max(1);
        let off = off_u.saturating_mul(th);
        let seg = on.min(end.saturating_sub(y));
        if seg > 0 {
            push_border_rule(page, left, y, th, seg, color);
        }
        y = y.saturating_add(on.saturating_add(off));
        i = i.saturating_add(1);
        if on.saturating_add(off) <= 0 {
            break;
        }
    }
}

/// Official (t576/t604) threeD page/para border box: same shade table as run bdr.
fn paint_threed_page_box(
    page: &mut Page,
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
    sz: i64,
    emboss: bool,
    color: [u8; 3],
) {
    let outer_w = right.saturating_sub(left);
    let outer_h = bottom.saturating_sub(top);
    if outer_w <= 0 || outer_h <= 0 {
        return;
    }
    let outer = (sz / 2).max(15);
    let mid_th = sz.max(1);
    let (light, mid_c, dark) = super::frames_text::threed_run_shade_triplet(color);
    let (top_cols, bot_cols) = if emboss {
        ([light, mid_c, dark], [dark, mid_c, light])
    } else {
        ([dark, mid_c, light], [light, mid_c, dark])
    };
    let thicknesses = [outer, mid_th, outer];
    let mut y = top;
    for i in 0..3 {
        push_border_h(page, left, y, outer_w, thicknesses[i], top_cols[i], None);
        y = y.saturating_add(thicknesses[i]);
    }
    let mut yb = bottom;
    for i in 0..3 {
        yb = yb.saturating_sub(thicknesses[i]);
        push_border_h(page, left, yb, outer_w, thicknesses[i], bot_cols[i], None);
    }
    let mut x = left;
    for i in 0..3 {
        push_border_v(page, x, top, thicknesses[i], outer_h, top_cols[i], None);
        x = x.saturating_add(thicknesses[i]);
    }
    let mut xr = right;
    for i in 0..3 {
        xr = xr.saturating_sub(thicknesses[i]);
        push_border_v(page, xr, top, thicknesses[i], outer_h, bot_cols[i], None);
    }
}

/// Official (t577) pgBorders shadow L: thickness=th along the *original* outer
/// right and bottom edges (main was inset by th). Right strip covers top+th..bottom;
/// bottom strip covers left+th..right (corner shared with right strip end).

/// Official (t577) pBdr/run-style shadow L on a page/para box: thickness th
/// outside main right and bottom (main already shifted).
fn paint_run_bdr_shadow_l_page(
    page: &mut Page,
    left: i64,
    top: i64,
    outer_w: i64,
    outer_h: i64,
    th: i64,
    color: [u8; 3],
) {
    if th <= 0 || outer_w <= 0 || outer_h <= 0 {
        return;
    }
    let right = left.saturating_add(outer_w);
    let bottom = top.saturating_add(outer_h);
    push_border_v(
        page,
        right,
        top,
        th,
        outer_h.saturating_add(th),
        color,
        None,
    );
    push_border_h(page, left, bottom, outer_w, th, color, None);
}

fn paint_page_shadow_l(
    page: &mut Page,
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
    th: i64,
    color: [u8; 3],
) {
    if th <= 0 {
        return;
    }
    let outer_w = right.saturating_sub(left);
    let outer_h = bottom.saturating_sub(top);
    if outer_w <= 0 || outer_h <= 0 {
        return;
    }
    // Right: x in [right-th, right], y from top+th to bottom.
    push_border_v(
        page,
        right.saturating_sub(th),
        top.saturating_add(th),
        th,
        outer_h.saturating_sub(th),
        color,
        None,
    );
    // Bottom: y in [bottom-th, bottom], x from left+th to right.
    push_border_h(
        page,
        left.saturating_add(th),
        bottom.saturating_sub(th),
        outer_w.saturating_sub(th),
        th,
        color,
        None,
    );
}

/// Paint one axis-aligned border rectangle with invent-free dash/concentric styles.
fn push_styled_border_box(
    page: &mut Page,
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
    side: PageBorderSide,
) {
    let outer_w = right.saturating_sub(left);
    let outer_h = bottom.saturating_sub(top);
    if outer_w <= 0 || outer_h <= 0 {
        return;
    }
    let color = side.color;
    let th = side.sz_twip.max(1);
    if matches!(
        side.kind,
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
    ) {
        let emboss = matches!(side.kind, RunBorderKind::ThreeDEmboss);
        paint_threed_page_box(page, left, top, right, bottom, th, emboss, color);
        return;
    }
    if matches!(
        side.kind,
        RunBorderKind::Wave | RunBorderKind::DoubleWave | RunBorderKind::DashDotStroked
    ) {
        // Official (t604): pBdr/pgBorders wave family reuse run border-art stamps.
        super::frames_text::paint_wave_art_bdr_box(
            page, left, top, outer_w, outer_h, side.kind, color,
        );
        return;
    }
    if let Some((strokes, gap)) = page_bdr_band_strokes(side) {
        let mut inset = 0i64;
        for (i, &stroke) in strokes.iter().enumerate() {
            let iw = outer_w.saturating_sub(inset.saturating_mul(2));
            let ih = outer_h.saturating_sub(inset.saturating_mul(2));
            if iw > 0 && ih > 0 && stroke > 0 {
                push_border_h(
                    page,
                    left.saturating_add(inset),
                    top.saturating_add(inset),
                    iw,
                    stroke,
                    color,
                    None,
                );
                push_border_h(
                    page,
                    left.saturating_add(inset),
                    top.saturating_add(inset)
                        .saturating_add(ih.saturating_sub(stroke)),
                    iw,
                    stroke,
                    color,
                    None,
                );
                push_border_v(
                    page,
                    left.saturating_add(inset),
                    top.saturating_add(inset),
                    stroke,
                    ih,
                    color,
                    None,
                );
                push_border_v(
                    page,
                    left.saturating_add(inset)
                        .saturating_add(iw.saturating_sub(stroke)),
                    top.saturating_add(inset),
                    stroke,
                    ih,
                    color,
                    None,
                );
            }
            if i + 1 < strokes.len() {
                inset = inset.saturating_add(stroke).saturating_add(gap);
            }
        }
        return;
    }
    let cycle = page_bdr_dash_cycle(side.kind);
    push_border_h(page, left, top, outer_w, th, color, cycle);
    push_border_h(
        page,
        left,
        bottom.saturating_sub(th),
        outer_w,
        th,
        color,
        cycle,
    );
    push_border_v(page, left, top, th, outer_h, color, cycle);
    push_border_v(
        page,
        right.saturating_sub(th),
        top,
        th,
        outer_h,
        color,
        cycle,
    );
}

pub(super) fn push_page_border_rules(
    page: &mut Page,
    page_w: i64,
    page_h: i64,
    margin_top: i64,
    margin_left: i64,
    body_w: i64,
    body_h: i64,
    borders: PageBorders,
) -> Result<(), Error> {
    let left_space =
        page_border_space_eff_twip(side_space(borders.left, side_space(borders.top, 0)));
    let right_space =
        page_border_space_eff_twip(side_space(borders.right, side_space(borders.top, 0)));
    let top_space =
        page_border_space_eff_twip(side_space(borders.top, side_space(borders.left, 0)));
    let bottom_space =
        page_border_space_eff_twip(side_space(borders.bottom, side_space(borders.left, 0)));
    let left_sz = side_sz(borders.left, side_sz(borders.top, 0));
    let right_sz = side_sz(borders.right, side_sz(borders.top, 0));
    let top_sz = side_sz(borders.top, side_sz(borders.left, 0));
    let bottom_sz = side_sz(borders.bottom, side_sz(borders.left, 0));
    // Official (t575u/t604): offsetFrom=page outer = space_eff from page edge;
    // offsetFrom=text outer = margin - space_eff - sz (inner faces text at
    // space_eff). When an *inner* edge would leave the page (margin-space_eff
    // <0 or past the opposite page edge), Export omits the border paint
    // (mar360+sp24). When only the *outer* is past the page but the inner
    // stays on-page (mar360+sp48), clamp outer to [0, page].
    let (left, top, right, bottom) = if borders.offset_from_text {
        let inner_left = margin_left.saturating_sub(left_space);
        let inner_top = margin_top.saturating_sub(top_space);
        let inner_right = margin_left
            .saturating_add(body_w)
            .saturating_add(right_space);
        let inner_bottom = margin_top
            .saturating_add(body_h)
            .saturating_add(bottom_space);
        if inner_left < 0 || inner_top < 0 || inner_right > page_w || inner_bottom > page_h {
            return Ok(());
        }
        let left = inner_left.saturating_sub(left_sz).max(0);
        let top = inner_top.saturating_sub(top_sz).max(0);
        let right = (inner_right.saturating_add(right_sz)).min(page_w);
        let bottom = (inner_bottom.saturating_add(bottom_sz)).min(page_h);
        (left, top, right, bottom)
    } else {
        (
            left_space,
            top_space,
            page_w.saturating_sub(right_space),
            page_h.saturating_sub(bottom_space),
        )
    };
    if borders.top.is_some()
        && borders.left.is_some()
        && borders.bottom.is_some()
        && borders.right.is_some()
    {
        let sides = [
            borders.top.unwrap(),
            borders.left.unwrap(),
            borders.bottom.unwrap(),
            borders.right.unwrap(),
        ];
        if sides.windows(2).all(|w| {
            w[0].kind == w[1].kind
                && w[0].sz_twip == w[1].sz_twip
                && w[0].color == w[1].color
                && w[0].space_twip == w[1].space_twip
                && w[0].shadow == w[1].shadow
        }) {
            // Official (t577) pgBorders shadow: outer R/B fixed; main inset by sz
            // on all sides; black L fills the vacated right+bottom bands.
            if sides[0].shadow {
                let th = sides[0].sz_twip.max(1);
                let mut main = sides[0];
                main.shadow = false;
                push_styled_border_box(
                    page,
                    left.saturating_add(th),
                    top.saturating_add(th),
                    right.saturating_sub(th),
                    bottom.saturating_sub(th),
                    main,
                );
                paint_page_shadow_l(page, left, top, right, bottom, th, sides[0].color);
            } else {
                push_styled_border_box(page, left, top, right, bottom, sides[0]);
            }
            return Ok(());
        }
    }
    if let Some(side) = borders.top {
        let cycle = page_bdr_dash_cycle(side.kind);
        push_border_h(
            page,
            left,
            top,
            right.saturating_sub(left),
            side.sz_twip,
            side.color,
            cycle,
        );
    }
    if let Some(side) = borders.bottom {
        let cycle = page_bdr_dash_cycle(side.kind);
        push_border_h(
            page,
            left,
            bottom.saturating_sub(side.sz_twip),
            right.saturating_sub(left),
            side.sz_twip,
            side.color,
            cycle,
        );
    }
    if let Some(side) = borders.left {
        let cycle = page_bdr_dash_cycle(side.kind);
        push_border_v(
            page,
            left,
            top,
            side.sz_twip,
            bottom.saturating_sub(top),
            side.color,
            cycle,
        );
    }
    if let Some(side) = borders.right {
        let cycle = page_bdr_dash_cycle(side.kind);
        push_border_v(
            page,
            right.saturating_sub(side.sz_twip),
            top,
            side.sz_twip,
            bottom.saturating_sub(top),
            side.color,
            cycle,
        );
    }
    Ok(())
}

pub(super) fn reject_unmeasured_pbdr_stacks(line: &PendingText) -> Result<(), Error> {
    if line.pbdr.is_none() {
        return Ok(());
    }
    if line.list_marker.is_some()
        || line.shd_fill.is_some()
        || line.highlight.is_some()
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.vert_align != VertAlign::Baseline
        || line.word_wrap_off
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.contextual_spacing
        || line.text.contains('\t')
        || line.text.contains('\n')
        || line.text.contains('\u{0c}')
        || line.text.contains('\u{0e}')
        || !matches!(
            line.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        )
    {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn push_para_border_rules(
    page: &mut Page,
    box_left: i64,
    box_right: i64,
    y0: i64,
    typo_box_bottom: i64,
    borders: ParaBorders,
    draw_top: bool,
    draw_bottom: bool,
    v_extend_after_typo: i64,
) {
    let y1 = typo_box_bottom.saturating_add(borders.bottom_pad());
    let left_outer = borders.left.map(|side| {
        box_left
            .saturating_sub(PBDR_LR_INSET_TWIP)
            .saturating_sub(page_border_side_pad(side))
    });
    let right_outer = borders.right.map(|side| {
        box_right
            .saturating_add(PBDR_LR_INSET_TWIP)
            .saturating_add(page_border_side_pad(side))
    });
    // Prefer a shared outer box when any side is present so dash/double
    // strokes stay invent-free with the same run-bdr cycles.
    let has_box = borders.top.is_some()
        || borders.left.is_some()
        || borders.bottom.is_some()
        || borders.right.is_some();
    if has_box {
        let sample = borders
            .top
            .or(borders.left)
            .or(borders.bottom)
            .or(borders.right)
            .expect("has_box");
        let left =
            left_outer.unwrap_or_else(|| box_left.saturating_sub(page_border_side_pad(sample)));
        let right =
            right_outer.unwrap_or_else(|| box_right.saturating_add(page_border_side_pad(sample)));
        let top = if draw_top { y0 } else { y0 };
        let bot = if draw_bottom && borders.bottom.is_some() {
            y1
        } else {
            typo_box_bottom.saturating_add(v_extend_after_typo)
        };
        // Paint only requested sides by masking via temporary sides.
        // Top/bottom/left/right may differ in kind; fall back to per-side.
        let kinds_equal = [
            borders.top.map(|s| s.kind),
            borders.left.map(|s| s.kind),
            borders.bottom.map(|s| s.kind),
            borders.right.map(|s| s.kind),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        let same_kind = kinds_equal.windows(2).all(|w| w[0] == w[1]);
        let same_sz_color = {
            let sides = [borders.top, borders.left, borders.bottom, borders.right];
            let present: Vec<_> = sides.into_iter().flatten().collect();
            present.windows(2).all(|w| {
                w[0].sz_twip == w[1].sz_twip
                    && w[0].color == w[1].color
                    && w[0].space_twip == w[1].space_twip
                    && w[0].shadow == w[1].shadow
            })
        };
        if same_kind
            && same_sz_color
            && draw_top
            && draw_bottom
            && borders.top.is_some()
            && borders.left.is_some()
            && borders.bottom.is_some()
            && borders.right.is_some()
        {
            // Official (t577) pBdr shadow: left fixed; top+sz; right+sz; bottom+2*sz.
            // top_pad/bottom_pad already +sz, so y0 stays and bot(=y1) is the
            // outer bottom including the L. Main = (left, y0+sz, right, bot-sz).
            if sample.shadow {
                let th = sample.sz_twip.max(1);
                let mut main = sample;
                main.shadow = false;
                let main_top = top.saturating_add(th);
                let main_bot = bot.saturating_sub(th);
                push_styled_border_box(page, left, main_top, right, main_bot, main);
                paint_run_bdr_shadow_l_page(
                    page,
                    left,
                    main_top,
                    right.saturating_sub(left),
                    main_bot.saturating_sub(main_top),
                    th,
                    sample.color,
                );
            } else {
                push_styled_border_box(page, left, top, right, bot, sample);
            }
            return;
        }
    }
    if draw_top {
        if let Some(side) = borders.top {
            let left =
                left_outer.unwrap_or_else(|| box_left.saturating_sub(page_border_side_pad(side)));
            let right =
                right_outer.unwrap_or_else(|| box_right.saturating_add(page_border_side_pad(side)));
            let cycle = page_bdr_dash_cycle(side.kind);
            if page_bdr_band_strokes(side).is_some() {
                // Concentric top segment: paint full box slice via styled box clipped to top band.
                push_styled_border_box(
                    page,
                    left,
                    y0,
                    right,
                    y0.saturating_add(page_border_side_pad(side)),
                    side,
                );
            } else {
                push_border_h(
                    page,
                    left,
                    y0,
                    right.saturating_sub(left),
                    side.sz_twip,
                    side.color,
                    cycle,
                );
            }
        }
    }
    if draw_bottom {
        if let Some(side) = borders.bottom {
            let left =
                left_outer.unwrap_or_else(|| box_left.saturating_sub(page_border_side_pad(side)));
            let right =
                right_outer.unwrap_or_else(|| box_right.saturating_add(page_border_side_pad(side)));
            let cycle = page_bdr_dash_cycle(side.kind);
            if page_bdr_band_strokes(side).is_some() {
                push_styled_border_box(
                    page,
                    left,
                    y1.saturating_sub(page_border_side_pad(side)),
                    right,
                    y1,
                    side,
                );
            } else {
                push_border_h(
                    page,
                    left,
                    y1.saturating_sub(side.sz_twip),
                    right.saturating_sub(left),
                    side.sz_twip,
                    side.color,
                    cycle,
                );
            }
        }
    }
    let v_bot = if draw_bottom && borders.bottom.is_some() {
        y1
    } else {
        typo_box_bottom.saturating_add(v_extend_after_typo)
    };
    if let Some(side) = borders.left {
        let outer = left_outer.unwrap_or(box_left);
        let cycle = page_bdr_dash_cycle(side.kind);
        if page_bdr_band_strokes(side).is_some() {
            push_styled_border_box(
                page,
                outer,
                y0,
                outer.saturating_add(page_border_side_pad(side)),
                v_bot,
                side,
            );
        } else {
            push_border_v(
                page,
                outer,
                y0,
                side.sz_twip,
                v_bot.saturating_sub(y0),
                side.color,
                cycle,
            );
        }
    }
    if let Some(side) = borders.right {
        let outer_right = right_outer.unwrap_or(box_right);
        let cycle = page_bdr_dash_cycle(side.kind);
        if page_bdr_band_strokes(side).is_some() {
            push_styled_border_box(
                page,
                outer_right.saturating_sub(page_border_side_pad(side)),
                y0,
                outer_right,
                v_bot,
                side,
            );
        } else {
            push_border_v(
                page,
                outer_right.saturating_sub(side.sz_twip),
                y0,
                side.sz_twip,
                v_bot.saturating_sub(y0),
                side.color,
                cycle,
            );
        }
    }
}

pub(super) fn parse_para_borders(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<Option<ParaBorders>, Error> {
    if el
        .attrs
        .iter()
        .any(|(name, _)| !local_of(name).is_empty() && local_of(name) != "val")
    {
        // pBdr itself has no measured attrs; unexpected attrs stay NI.
        if !el.attrs.is_empty() {
            return Err(unsupported());
        }
    }
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    let mut out = ParaBorders {
        top: None,
        left: None,
        bottom: None,
        right: None,
        between: None,
    };
    let mut seen = [false; 4];
    let mut seen_between = false;
    let mut seen_bar = false;
    for side in el.element_children() {
        match side.local_name() {
            "top" | "left" | "bottom" | "right" => {
                let idx = match side.local_name() {
                    "top" => 0,
                    "left" => 1,
                    "bottom" => 2,
                    "right" => 3,
                    _ => return Err(unsupported()),
                };
                if seen[idx] {
                    return Err(unsupported());
                }
                seen[idx] = true;
                let parsed = parse_para_border_side(side, theme)?;
                match idx {
                    0 => out.top = parsed,
                    1 => out.left = parsed,
                    2 => out.bottom = parsed,
                    3 => out.right = parsed,
                    _ => return Err(unsupported()),
                }
            }
            "between" => {
                if seen_between {
                    return Err(unsupported());
                }
                seen_between = true;
                // Official val=nil/none between, even with sz/space/color,
                // is typo-identical to omitted.
                out.between = if para_border_side_is_nil(side)? {
                    None
                } else {
                    parse_para_border_side(side, theme)?
                };
            }
            "bar" => {
                // Official w:bar on a short unwrapped LTR Latin paragraph,
                // including stacked with left, is typo-identical to omitted.
                // Do not invent a bar geometry official typo does not show.
                if seen_bar {
                    return Err(unsupported());
                }
                seen_bar = true;
                let _ = parse_para_border_side(side, theme)?;
            }
            _ => return Err(unsupported()),
        }
    }
    if out.top.is_none()
        && out.left.is_none()
        && out.bottom.is_none()
        && out.right.is_none()
        && out.between.is_none()
    {
        return Ok(None);
    }
    Ok(Some(out))
}

pub(super) fn para_border_side_is_nil(el: &Element) -> Result<bool, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "sz" | "space" | "color" => {}
            _ => return Err(unsupported()),
        }
    }
    let val = val.ok_or_else(unsupported)?;
    Ok(val == "nil" || val == "none")
}

pub(super) fn pbdr_box_sides_eq(a: &ParaBorders, b: &ParaBorders) -> bool {
    a.top == b.top && a.left == b.left && a.bottom == b.bottom && a.right == b.right
}

pub(super) fn official_pbdr_can_merge(
    a: &PendingText,
    b: &PendingText,
    typo_lines: usize,
) -> Result<bool, Error> {
    let Some(ba) = a.pbdr else {
        return Ok(false);
    };
    let Some(bb) = b.pbdr else {
        return Ok(false);
    };
    // Official typo: consecutive matching short left Latin paras merge
    // into one outer box (first top, last bottom, continuous left/right)
    // and, when between matches, keep the already-landed between gap/rule
    // inside that box. Matching left indent shifts the box/between left
    // edge by that twip; right stays on the content edge. Do not invent
    // wrap, firstLine/hanging/right, mismatched indent, or mismatched sides.
    if typo_lines != 1
        || a.after_twip != 0
        || b.before_twip != 0
        || a.indent_twip < 0
        || b.indent_twip < 0
        || a.indent_first_delta != 0
        || a.indent_right != 0
        || b.indent_first_delta != 0
        || b.indent_right != 0
        || !matches!(a.jc, None | Some(AlignPara::Left))
        || !matches!(b.jc, None | Some(AlignPara::Left))
    {
        return Err(unsupported());
    }
    if !pbdr_box_sides_eq(&ba, &bb) || ba.between != bb.between {
        return Err(unsupported());
    }
    if a.indent_twip != b.indent_twip {
        // Official (t376 between-box-ind-mismatch): consecutive matching
        // box+between paras whose left indents differ do not merge. Each
        // paragraph keeps its own box, shifted by its own left indent, and
        // the between rule is not drawn. Measured: first left=720, second
        // omitted.
        let full_box = |b: &ParaBorders| {
            b.top.is_some() && b.left.is_some() && b.bottom.is_some() && b.right.is_some()
        };
        if full_box(&ba) && full_box(&bb) && ba.between.is_some() {
            return Ok(false);
        }
        return Err(unsupported());
    }
    Ok(true)
}

pub(super) fn official_pbdr_merged_with_next(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    typo_lines: usize,
) -> Result<bool, Error> {
    let next = match story.get(idx + 1).map(|item| &item.para) {
        Some(StoryPara::Text(next)) => next,
        Some(StoryPara::Empty(flow)) if flow.pbdr.is_some() => return Err(unsupported()),
        _ => return Ok(false),
    };
    official_pbdr_can_merge(line, next, typo_lines)
}

pub(super) fn official_pbdr_merged_with_prev(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    typo_lines: usize,
) -> Result<bool, Error> {
    if idx == 0 {
        return Ok(false);
    }
    let prev = match story.get(idx - 1).map(|item| &item.para) {
        Some(StoryPara::Text(prev)) => prev,
        Some(StoryPara::Empty(flow)) if flow.pbdr.is_some() => return Err(unsupported()),
        _ => return Ok(false),
    };
    official_pbdr_can_merge(prev, line, typo_lines)
}

pub(super) fn official_between_rule(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    typo_lines: usize,
) -> Result<Option<PageBorderSide>, Error> {
    let Some(borders) = line.pbdr else {
        return Ok(None);
    };
    let Some(side) = borders.between else {
        return Ok(None);
    };
    let next = match story.get(idx + 1).map(|item| &item.para) {
        None => return Ok(None),
        Some(StoryPara::Text(next)) => next,
        Some(StoryPara::Empty(flow)) if flow.pbdr.is_some() => return Err(unsupported()),
        Some(_) => return Ok(None),
    };
    let Some(next_borders) = next.pbdr else {
        return Ok(None);
    };
    let Some(next_side) = next_borders.between else {
        return Ok(None);
    };
    if side != next_side {
        return Err(unsupported());
    }
    // Indent / jc / short-line gates live in official_pbdr_can_merge.
    // A mismatched left indent does not merge, and official draws no between rule.
    if !official_pbdr_can_merge(line, next, typo_lines)? {
        return Ok(None);
    }
    Ok(Some(side))
}

pub(super) fn parse_para_border_side(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<Option<PageBorderSide>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    let mut sz = None;
    let mut space = None;
    let mut color = None;
    let mut theme_color = None;
    let mut theme_tint = None;
    let mut theme_shade = None;
    let mut shadow = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "sz" => sz = Some(value.as_str()),
            "space" => space = Some(value.as_str()),
            "color" => color = Some(value.as_str()),
            // Official pBdr: same themeColor contract as run bdr (accent1..6 +
            // tint/shade; hlink/dk2/lt* == auto black; thick/outset/inset == single).
            "themeColor" => theme_color = Some(value.as_str()),
            "themeTint" => theme_tint = Some(value.as_str()),
            "themeShade" => theme_shade = Some(value.as_str()),
            // Official (t461u/t577): shadow=0|false|off ≡ omitted. shadow=1|true|on
            // on solid family: pgBorders inset-main+L (outer R/B fixed); pBdr
            // top+sz/right+sz/bottom+2sz (left fixed). dash/compound/threeD stay NI.
            "shadow" => match value.as_str() {
                "0" | "false" | "off" => {}
                "1" | "true" | "on" => shadow = true,
                _ => return Err(unsupported()),
            },
            "frame" => match value.as_str() {
                "0" | "1" | "false" | "true" | "off" | "on" => {}
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        }
    }
    let val = val.ok_or_else(unsupported)?;
    if val == "nil" || val == "none" {
        if sz.is_some()
            || space.is_some()
            || color.is_some()
            || theme_color.is_some()
            || theme_tint.is_some()
            || theme_shade.is_some()
        {
            return Err(unsupported());
        }
        return Ok(None);
    }
    // Official ExportAsFixedFormat (t463): thick/outset/inset == single;
    // dashed/dotted/dotDash/dotDotDash/dashSmallGap and double/triple/
    // thinThick* reuse the invent-free run w:bdr cycles and pads.
    // Official (t604): wave/doubleWave/dashDotStroked reuse run border-art.
    // Official (t604): threeD* uses run shade table (threed_run_color_supported).
    let kind = match val {
        "single" | "thick" | "outset" | "inset" => RunBorderKind::Solid,
        "dashed" => RunBorderKind::Dashed,
        "dotted" => RunBorderKind::Dotted,
        "dotDash" => RunBorderKind::DotDash,
        "dotDotDash" => RunBorderKind::DotDotDash,
        "dashSmallGap" => RunBorderKind::DashSmallGap,
        "double" => RunBorderKind::Double,
        "triple" => RunBorderKind::Triple,
        "thinThickSmallGap" => RunBorderKind::ThinThickSmallGap,
        "thickThinSmallGap" => RunBorderKind::ThickThinSmallGap,
        "thinThickThinSmallGap" => RunBorderKind::ThinThickThinSmallGap,
        "thinThickMediumGap" => RunBorderKind::ThinThickMediumGap,
        "thickThinMediumGap" => RunBorderKind::ThickThinMediumGap,
        "thinThickThinMediumGap" => RunBorderKind::ThinThickThinMediumGap,
        "thinThickLargeGap" => RunBorderKind::ThinThickLargeGap,
        "thickThinLargeGap" => RunBorderKind::ThickThinLargeGap,
        "thinThickThinLargeGap" => RunBorderKind::ThinThickThinLargeGap,
        "threeDEmboss" => RunBorderKind::ThreeDEmboss,
        "threeDEngrave" => RunBorderKind::ThreeDEngrave,
        "wave" => RunBorderKind::Wave,
        "doubleWave" => RunBorderKind::DoubleWave,
        "dashDotStroked" => RunBorderKind::DashDotStroked,
        _ => return Err(unsupported()),
    };
    let sz_raw = sz.ok_or_else(unsupported)?;
    let sz_eighths: i64 = sz_raw.parse().map_err(|_| unsupported())?;
    if sz_eighths <= 0 {
        return Err(unsupported());
    }
    let sz_twip = sz_eighths.saturating_mul(20) / 8;
    if sz_twip <= 0 {
        return Err(unsupported());
    }
    let space_pt: i64 = match space {
        Some(raw) => raw.parse().map_err(|_| unsupported())?,
        None => 0,
    };
    if space_pt < 0 {
        return Err(unsupported());
    }
    let color = resolve_border_color(color, theme_color, theme_tint, theme_shade, theme)?;
    if matches!(
        kind,
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
    ) && !threed_run_color_supported(color)
    {
        return Err(unsupported());
    }
    if shadow && !matches!(kind, RunBorderKind::Solid) {
        return Err(unsupported());
    }
    Ok(Some(PageBorderSide {
        color,
        space_twip: space_pt.saturating_mul(20),
        sz_twip,
        kind,
        shadow,
    }))
}

pub(super) fn parse_pg_borders(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<Option<PageBorders>, Error> {
    if pg_borders_all_nil(el) {
        return Ok(None);
    }
    let mut offset_from_text = false;
    // Official (t462u, single-page Hello): display=firstPage with painted sides
    // ≡ omitted display (borders drawn on page 1); display=notFirstPage
    // suppresses the page-1 borders. Later pages of the section follow the
    // display rule per section page index.
    let mut display = PageBorderDisplay::All;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "offsetFrom" => match value.as_str() {
                // Official ExportAsFixedFormat (t575u): page|text both paint.
                // Omitted offsetFrom ≡ page on measured Hello fixtures.
                "page" => offset_from_text = false,
                "text" => offset_from_text = true,
                _ => return Err(unsupported()),
            },
            // Official ExportAsFixedFormat (t462u, single-page Hello): display=all
            // ≡ omitted (zero-px). zOrder=front|back ≡ omitted (zero-px); accept as no-op.
            // Official (t522): display=allPages ≡ all ≡ omitted on single-page Hello
            // with all-nil sides.
            "display" => match value.as_str() {
                "all" | "allPages" => {}
                "firstPage" => display = PageBorderDisplay::FirstPage,
                "notFirstPage" => display = PageBorderDisplay::NotFirstPage,
                _ => return Err(unsupported()),
            },
            "zOrder" => match value.as_str() {
                "front" | "back" => {}
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        }
    }
    let mut out = PageBorders {
        top: None,
        left: None,
        bottom: None,
        right: None,
        offset_from_text,
        display,
    };
    let mut seen = [false; 4];
    for side in el.element_children() {
        let idx = match side.local_name() {
            "top" => 0,
            "left" => 1,
            "bottom" => 2,
            "right" => 3,
            _ => return Err(unsupported()),
        };
        if seen[idx] {
            return Err(unsupported());
        }
        seen[idx] = true;
        let parsed = parse_page_border_side(side, theme)?;
        match idx {
            0 => out.top = parsed,
            1 => out.left = parsed,
            2 => out.bottom = parsed,
            3 => out.right = parsed,
            _ => return Err(unsupported()),
        }
    }
    if out.top.is_none() && out.left.is_none() && out.bottom.is_none() && out.right.is_none() {
        // nil sides: firstPage (or all) ≡ omitted
        return Ok(None);
    }
    Ok(Some(out))
}

pub(super) fn parse_page_border_side(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<Option<PageBorderSide>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    let mut sz = None;
    let mut space = None;
    let mut color = None;
    let mut theme_color = None;
    let mut theme_tint = None;
    let mut theme_shade = None;
    let mut shadow = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "sz" => sz = Some(value.as_str()),
            "space" => space = Some(value.as_str()),
            "color" => color = Some(value.as_str()),
            // Official pgBorders: same themeColor contract as run bdr / pBdr;
            // color=auto paints black (measured vs theme-hlink / auto).
            "themeColor" => theme_color = Some(value.as_str()),
            "themeTint" => theme_tint = Some(value.as_str()),
            "themeShade" => theme_shade = Some(value.as_str()),
            // Official (t461u/t577): shadow=0|false|off ≡ omitted. shadow=1|true|on
            // on solid family: pgBorders inset-main+L (outer R/B fixed); pBdr
            // top+sz/right+sz/bottom+2sz (left fixed). dash/compound/threeD stay NI.
            "shadow" => match value.as_str() {
                "0" | "false" | "off" => {}
                "1" | "true" | "on" => shadow = true,
                _ => return Err(unsupported()),
            },
            "frame" => match value.as_str() {
                "0" | "1" | "false" | "true" | "off" | "on" => {}
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        }
    }
    let val = val.ok_or_else(unsupported)?;
    if val == "nil" || val == "none" {
        if sz.is_some()
            || space.is_some()
            || color.is_some()
            || theme_color.is_some()
            || theme_tint.is_some()
            || theme_shade.is_some()
        {
            return Err(unsupported());
        }
        return Ok(None);
    }
    // Official ExportAsFixedFormat: thick/outset/inset == single on pgBorders.
    // dashed/dotted/dotDash/dotDotDash/dashSmallGap and double/triple/thinThick*
    // reuse the invent-free run w:bdr / pBdr cycles and pads (t572/t573).
    // Official (t604): wave/doubleWave/dashDotStroked reuse run border-art.
    // Official (t604): threeD* uses run shade table (threed_run_color_supported).
    let kind = match val {
        "single" | "thick" | "outset" | "inset" => RunBorderKind::Solid,
        "dashed" => RunBorderKind::Dashed,
        "dotted" => RunBorderKind::Dotted,
        "dotDash" => RunBorderKind::DotDash,
        "dotDotDash" => RunBorderKind::DotDotDash,
        "dashSmallGap" => RunBorderKind::DashSmallGap,
        "double" => RunBorderKind::Double,
        "triple" => RunBorderKind::Triple,
        "thinThickSmallGap" => RunBorderKind::ThinThickSmallGap,
        "thickThinSmallGap" => RunBorderKind::ThickThinSmallGap,
        "thinThickThinSmallGap" => RunBorderKind::ThinThickThinSmallGap,
        "thinThickMediumGap" => RunBorderKind::ThinThickMediumGap,
        "thickThinMediumGap" => RunBorderKind::ThickThinMediumGap,
        "thinThickThinMediumGap" => RunBorderKind::ThinThickThinMediumGap,
        "thinThickLargeGap" => RunBorderKind::ThinThickLargeGap,
        "thickThinLargeGap" => RunBorderKind::ThickThinLargeGap,
        "thinThickThinLargeGap" => RunBorderKind::ThinThickThinLargeGap,
        "threeDEmboss" => RunBorderKind::ThreeDEmboss,
        "threeDEngrave" => RunBorderKind::ThreeDEngrave,
        "wave" => RunBorderKind::Wave,
        "doubleWave" => RunBorderKind::DoubleWave,
        "dashDotStroked" => RunBorderKind::DashDotStroked,
        _ => return Err(unsupported()),
    };
    let sz_raw = sz.ok_or_else(unsupported)?;
    let sz_eighths: i64 = sz_raw.parse().map_err(|_| unsupported())?;
    if sz_eighths <= 0 {
        return Err(unsupported());
    }
    let sz_twip = sz_eighths.saturating_mul(20) / 8;
    if sz_twip <= 0 {
        return Err(unsupported());
    }
    let space_pt: i64 = match space {
        Some(raw) => raw.parse().map_err(|_| unsupported())?,
        None => 0,
    };
    if space_pt < 0 {
        return Err(unsupported());
    }
    let color = resolve_border_color(color, theme_color, theme_tint, theme_shade, theme)?;
    if matches!(
        kind,
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
    ) && !threed_run_color_supported(color)
    {
        return Err(unsupported());
    }
    if shadow && !matches!(kind, RunBorderKind::Solid) {
        return Err(unsupported());
    }
    Ok(Some(PageBorderSide {
        color,
        space_twip: space_pt.saturating_mul(20),
        sz_twip,
        kind,
        shadow,
    }))
}

pub(super) fn rpr_style_id(rpr: &Element) -> Option<String> {
    rpr.child_by_local("rStyle")
        .and_then(|el| el.attr_local("val"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Official ExportAsFixedFormat (t512..t516): these tblStyle @val ids are
/// pixel-identical to omitted on a short one-cell Latin Hello table.
pub(super) fn tbl_style_is_plain_noop(val: &str) -> bool {
    matches!(
        val,
        "TableGrid"
            | "TableNormal"
            | "TableSimple1"
            | "LightShading"
            | "TableClassic1"
            | "TableClassic2"
            | "TableClassic3"
            | "TableClassic4"
            | "TableColorful1"
            | "TableColorful2"
            | "TableColorful3"
            | "TableColumns1"
            | "TableColumns2"
            | "TableColumns3"
            | "TableColumns4"
            | "TableColumns5"
            | "TableContemporary"
            | "TableElegant"
            | "TableList1"
            | "TableList2"
            | "TableList3"
            | "TableList4"
            | "TableList5"
            | "TableList6"
            | "TableList7"
            | "TableList8"
            | "TableProfessional"
            | "TableSubtle1"
            | "NormalTable"
            | "TableGridLight"
            | "TableGrid1"
            | "TableGrid2"
            | "TableGrid3"
            | "TableGrid4"
            | "TableGrid5"
            | "TableGrid6"
            | "TableGrid7"
            | "TableGrid8"
            | "TableWeb2"
            | "TableWeb3"
            | "LightList"
            | "LightGrid"
            | "MediumShading1"
            | "MediumShading2"
            | "MediumList1"
            | "MediumList2"
            | "MediumGrid1"
            | "MediumGrid2"
            | "MediumGrid3"
            | "DarkList"
            | "DarkListAccent1"
            | "ColorfulGrid"
            | "ColorfulList"
            | "ColorfulShading"
            | "LightGridAccent1"
            | "LightListAccent1"
            | "LightShadingAccent1"
            | "MediumGrid1Accent1"
            | "MediumList1Accent1"
            | "MediumShading1Accent1"
            | "TableGridAccent1"
            | "PlainTable1"
            | "PlainTable2"
            | "PlainTable3"
            | "PlainTable4"
            | "PlainTable5"
            | "GridTable1Light"
            | "GridTable2"
            | "ListTable1Light"
            | "ListTable2"
            | "ListTable3"
            | "ListTable4"
            | "ListTable5"
            | "ListTable6"
            | "ListTable7"
            | "GridTable3"
            | "GridTable4"
            | "GridTable5"
            | "GridTable6"
            | "GridTable7"
            | "GridTable1LightAccent1"
            | "ListTable1LightAccent1"
            | "PlainTable1Accent1"
            | "TableGridAccent2"
            | "DarkListAccent2"
            | "ColorfulGridAccent1"
            | "LightShadingAccent2"
            | "MediumShading1Accent2"
            | "GridTable1Accent1"
            | "GridTable1Accent2"
            | "GridTable1Accent3"
            | "GridTable2Accent1"
            | "GridTable2Accent2"
            | "GridTable2Accent3"
            | "GridTable3Accent1"
            | "GridTable3Accent2"
            | "GridTable3Accent3"
            | "GridTable4Accent1"
            | "GridTable5Accent1"
            | "ListTable1Accent1"
            | "ListTable1Accent2"
            | "ListTable1Accent3"
            | "ListTable2Accent1"
            | "ListTable2Accent2"
            | "ListTable2Accent3"
            | "ListTable3Accent1"
            | "PlainTable1Accent2"
            | "PlainTable1Accent3"
            | "PlainTable2Accent1"
            | "PlainTable2Accent2"
            | "PlainTable2Accent3"
            | "ColorfulShadingAccent1"
            | "ColorfulListAccent1"
            | "LightGridAccent2"
            | "LightListAccent2"
            | "MediumList1Accent2"
            | "MediumGrid1Accent2"
            | "DarkListAccent3"
            | "GridTable1Accent4"
            | "GridTable1Accent5"
            | "GridTable1Accent6"
            | "GridTable2Accent4"
            | "GridTable2Accent5"
            | "GridTable2Accent6"
            | "GridTable3Accent4"
            | "GridTable3Accent5"
            | "GridTable3Accent6"
            | "GridTable4Accent4"
            | "GridTable4Accent5"
            | "GridTable4Accent6"
            | "GridTable5Accent4"
            | "GridTable5Accent5"
            | "GridTable5Accent6"
            | "GridTable6Accent4"
            | "GridTable6Accent5"
            | "GridTable6Accent6"
            | "GridTable7Accent4"
            | "GridTable7Accent5"
            | "GridTable7Accent6"
            | "ListTable1Accent4"
            | "ListTable1Accent5"
            | "ListTable1Accent6"
            | "ListTable2Accent4"
            | "ListTable2Accent5"
            | "ListTable2Accent6"
            | "ListTable3Accent4"
            | "ListTable3Accent5"
            | "ListTable3Accent6"
            | "ListTable4Accent4"
            | "ListTable4Accent5"
            | "ListTable4Accent6"
            | "ListTable5Accent4"
            | "ListTable5Accent5"
            | "ListTable5Accent6"
            | "ListTable6Accent4"
            | "ListTable6Accent5"
            | "ListTable6Accent6"
            | "ListTable7Accent4"
            | "ListTable7Accent5"
            | "ListTable7Accent6"
            | "PlainTable1Accent4"
            | "PlainTable1Accent5"
            | "PlainTable1Accent6"
            | "PlainTable2Accent4"
            | "PlainTable2Accent5"
            | "PlainTable2Accent6"
            | "PlainTable3Accent4"
            | "PlainTable3Accent5"
            | "PlainTable3Accent6"
            | "PlainTable4Accent4"
            | "PlainTable4Accent5"
            | "PlainTable4Accent6"
            | "PlainTable5Accent4"
            | "PlainTable5Accent5"
            | "PlainTable5Accent6"
            | "ColorfulShadingAccent2"
            | "ColorfulShadingAccent3"
            | "ColorfulShadingAccent4"
            | "ColorfulShadingAccent5"
            | "ColorfulShadingAccent6"
            | "ColorfulListAccent2"
            | "ColorfulListAccent3"
            | "ColorfulListAccent4"
            | "ColorfulListAccent5"
            | "ColorfulListAccent6"
            | "ColorfulGridAccent2"
            | "ColorfulGridAccent3"
            | "ColorfulGridAccent4"
            | "ColorfulGridAccent5"
            | "ColorfulGridAccent6"
            | "LightShadingAccent3"
            | "LightShadingAccent4"
            | "LightShadingAccent5"
            | "LightShadingAccent6"
            | "LightListAccent3"
            | "LightListAccent4"
            | "LightListAccent5"
            | "LightListAccent6"
            | "LightGridAccent3"
            | "LightGridAccent4"
            | "LightGridAccent5"
            | "LightGridAccent6"
            | "MediumShading1Accent3"
            | "MediumShading1Accent4"
            | "MediumShading1Accent5"
            | "MediumShading1Accent6"
            | "MediumShading2Accent2"
            | "MediumShading2Accent3"
            | "MediumShading2Accent4"
            | "MediumShading2Accent5"
            | "MediumShading2Accent6"
            | "MediumList1Accent3"
            | "MediumList1Accent4"
            | "MediumList1Accent5"
            | "MediumList1Accent6"
            | "MediumList2Accent2"
            | "MediumList2Accent3"
            | "MediumList2Accent4"
            | "MediumList2Accent5"
            | "MediumList2Accent6"
            | "MediumGrid1Accent3"
            | "MediumGrid1Accent4"
            | "MediumGrid1Accent5"
            | "MediumGrid1Accent6"
            | "MediumGrid2Accent2"
            | "MediumGrid2Accent3"
            | "MediumGrid2Accent4"
            | "MediumGrid2Accent5"
            | "MediumGrid2Accent6"
            | "MediumGrid3Accent2"
            | "MediumGrid3Accent3"
            | "MediumGrid3Accent4"
            | "MediumGrid3Accent5"
            | "MediumGrid3Accent6"
            | "DarkListAccent4"
            | "DarkListAccent5"
            | "DarkListAccent6"
            | "TableGridAccent3"
            | "TableGridAccent4"
            | "TableGridAccent5"
            | "TableGridAccent6"
            | "GridTable4Accent2"
            | "GridTable4Accent3"
            | "GridTable5Accent2"
            | "GridTable5Accent3"
            | "GridTable6Accent1"
            | "GridTable6Accent2"
            | "GridTable6Accent3"
            | "GridTable7Accent1"
            | "GridTable7Accent2"
            | "GridTable7Accent3"
            | "ListTable3Accent2"
            | "ListTable3Accent3"
            | "ListTable4Accent1"
            | "ListTable4Accent2"
            | "ListTable4Accent3"
            | "ListTable5Accent1"
            | "ListTable5Accent2"
            | "ListTable5Accent3"
            | "ListTable6Accent1"
            | "ListTable6Accent2"
            | "ListTable6Accent3"
            | "ListTable7Accent1"
            | "ListTable7Accent2"
            | "ListTable7Accent3"
            | "PlainTable3Accent1"
            | "PlainTable3Accent2"
            | "PlainTable3Accent3"
            | "PlainTable4Accent1"
            | "PlainTable4Accent2"
            | "PlainTable4Accent3"
            | "PlainTable5Accent1"
            | "PlainTable5Accent2"
            | "PlainTable5Accent3"
            | "TableClassic1Accent1"
            | "TableClassic1Accent2"
            | "TableClassic1Accent3"
            | "TableClassic1Accent4"
            | "TableClassic1Accent5"
            | "TableClassic1Accent6"
            | "TableClassic2Accent1"
            | "TableClassic2Accent2"
            | "TableClassic2Accent3"
            | "TableClassic2Accent4"
            | "TableClassic2Accent5"
            | "TableClassic2Accent6"
            | "TableColorful1Accent1"
            | "TableColorful1Accent2"
            | "TableColorful1Accent3"
            | "TableColorful1Accent4"
            | "TableColorful1Accent5"
            | "TableColorful1Accent6"
            | "TableColumns1Accent1"
            | "TableColumns1Accent2"
            | "TableColumns1Accent3"
            | "TableColumns1Accent4"
            | "TableColumns1Accent5"
            | "TableColumns1Accent6"
            | "TableList1Accent1"
            | "TableList1Accent2"
            | "TableList1Accent3"
            | "TableList1Accent4"
            | "TableList1Accent5"
            | "TableList1Accent6"
            | "TableWeb1Accent1"
            | "TableWeb1Accent2"
            | "TableWeb1Accent3"
            | "TableWeb1Accent4"
            | "TableWeb1Accent5"
            | "TableWeb1Accent6"
            | "TableElegantAccent1"
            | "TableElegantAccent2"
            | "TableElegantAccent3"
            | "TableElegantAccent4"
            | "TableElegantAccent5"
            | "TableElegantAccent6"
            | "TableProfessionalAccent1"
            | "TableProfessionalAccent2"
            | "TableProfessionalAccent3"
            | "TableProfessionalAccent4"
            | "TableProfessionalAccent5"
            | "TableProfessionalAccent6"
            | "TableSubtle1Accent1"
            | "TableSubtle1Accent2"
            | "TableSubtle1Accent3"
            | "TableSubtle1Accent4"
            | "TableSubtle1Accent5"
            | "TableSubtle1Accent6"
            | "TableSubtle2Accent1"
            | "TableSubtle2Accent2"
            | "TableSubtle2Accent3"
            | "TableSubtle2Accent4"
            | "TableSubtle2Accent5"
            | "TableSubtle2Accent6"
            | "TableContemporaryAccent1"
            | "TableContemporaryAccent2"
            | "TableContemporaryAccent3"
            | "TableContemporaryAccent4"
            | "TableContemporaryAccent5"
            | "TableContemporaryAccent6"
            | "TableGrid1Accent1"
            | "TableGrid1Accent2"
            | "TableGrid1Accent3"
            | "TableGrid1Accent4"
            | "TableGrid1Accent5"
            | "TableGrid1Accent6"
            | "TableGrid2Accent1"
            | "TableGrid2Accent2"
            | "TableGrid2Accent3"
            | "TableGrid2Accent4"
            | "TableGrid2Accent5"
            | "TableGrid2Accent6"
            | "TableGrid3Accent1"
            | "TableGrid3Accent2"
            | "TableGrid3Accent3"
            | "TableGrid3Accent4"
            | "TableGrid3Accent5"
            | "TableGrid3Accent6"
            | "TableGrid4Accent1"
            | "TableGrid4Accent2"
            | "TableGrid4Accent3"
            | "TableGrid4Accent4"
            | "TableGrid4Accent5"
            | "TableGrid4Accent6"
            | "TableGrid5Accent1"
            | "TableGrid5Accent2"
            | "TableGrid5Accent3"
            | "TableGrid5Accent4"
            | "TableGrid5Accent5"
            | "TableGrid5Accent6"
            | "TableGrid6Accent1"
            | "TableGrid6Accent2"
            | "TableGrid6Accent3"
            | "TableGrid6Accent4"
            | "TableGrid6Accent5"
            | "TableGrid6Accent6"
            | "TableGrid7Accent1"
            | "TableGrid7Accent2"
            | "TableGrid7Accent3"
            | "TableGrid7Accent4"
            | "TableGrid7Accent5"
            | "TableGrid7Accent6"
            | "TableGrid8Accent1"
            | "TableGrid8Accent2"
            | "TableGrid8Accent3"
            | "TableGrid8Accent4"
            | "TableGrid8Accent5"
            | "TableGrid8Accent6"
            | "TableList2Accent1"
            | "TableList2Accent2"
            | "TableList2Accent3"
            | "TableList2Accent4"
            | "TableList2Accent5"
            | "TableList2Accent6"
            | "TableList3Accent1"
            | "TableList3Accent2"
            | "TableList3Accent3"
            | "TableList3Accent4"
            | "TableList3Accent5"
            | "TableList3Accent6"
            | "TableList4Accent1"
            | "TableList4Accent2"
            | "TableList4Accent3"
            | "TableList4Accent4"
            | "TableList4Accent5"
            | "TableList4Accent6"
            | "TableList5Accent1"
            | "TableList5Accent2"
            | "TableList5Accent3"
            | "TableList5Accent4"
            | "TableList5Accent5"
            | "TableList5Accent6"
            | "TableList6Accent1"
            | "TableList6Accent2"
            | "TableList6Accent3"
            | "TableList6Accent4"
            | "TableList6Accent5"
            | "TableList6Accent6"
            | "TableList7Accent1"
            | "TableList7Accent2"
            | "TableList7Accent3"
            | "TableList7Accent4"
            | "TableList7Accent5"
            | "TableList7Accent6"
            | "TableList8Accent1"
            | "TableList8Accent2"
            | "TableList8Accent3"
            | "TableList8Accent4"
            | "TableList8Accent5"
            | "TableList8Accent6"
            | "TableColumns2Accent1"
            | "TableColumns2Accent2"
            | "TableColumns2Accent3"
            | "TableColumns2Accent4"
            | "TableColumns2Accent5"
            | "TableColumns2Accent6"
            | "TableColumns3Accent1"
            | "TableColumns3Accent2"
            | "TableColumns3Accent3"
            | "TableColumns3Accent4"
            | "TableColumns3Accent5"
            | "TableColumns3Accent6"
            | "TableColumns4Accent1"
            | "TableColumns4Accent2"
            | "TableColumns4Accent3"
            | "TableColumns4Accent4"
            | "TableColumns4Accent5"
            | "TableColumns4Accent6"
            | "TableColumns5Accent1"
            | "TableColumns5Accent2"
            | "TableColumns5Accent3"
            | "TableColumns5Accent4"
            | "TableColumns5Accent5"
            | "TableColumns5Accent6"
            | "TableColorful2Accent1"
            | "TableColorful2Accent2"
            | "TableColorful2Accent3"
            | "TableColorful2Accent4"
            | "TableColorful2Accent5"
            | "TableColorful2Accent6"
            | "TableColorful3Accent1"
            | "TableColorful3Accent2"
            | "TableColorful3Accent3"
            | "TableColorful3Accent4"
            | "TableColorful3Accent5"
            | "TableColorful3Accent6"
            | "TableClassic3Accent1"
            | "TableClassic3Accent2"
            | "TableClassic3Accent3"
            | "TableClassic3Accent4"
            | "TableClassic3Accent5"
            | "TableClassic3Accent6"
            | "TableClassic4Accent1"
            | "TableClassic4Accent2"
            | "TableClassic4Accent3"
            | "TableClassic4Accent4"
            | "TableClassic4Accent5"
            | "TableClassic4Accent6"
            | "TableWeb2Accent1"
            | "TableWeb2Accent2"
            | "TableWeb2Accent3"
            | "TableWeb2Accent4"
            | "TableWeb2Accent5"
            | "TableWeb2Accent6"
            | "TableWeb3Accent1"
            | "TableWeb3Accent2"
            | "TableWeb3Accent3"
            | "TableWeb3Accent4"
            | "TableWeb3Accent5"
            | "TableWeb3Accent6"
            | "GridTable1LightAccent2"
            | "GridTable1LightAccent3"
            | "GridTable1LightAccent4"
            | "GridTable1LightAccent5"
            | "GridTable1LightAccent6"
            | "ListTable1LightAccent2"
            | "ListTable1LightAccent3"
            | "ListTable1LightAccent4"
            | "ListTable1LightAccent5"
            | "ListTable1LightAccent6"
            | "TableNormalAccent1"
            | "TableNormalAccent2"
            | "TableNormalAccent3"
            | "TableNormalAccent4"
            | "TableNormalAccent5"
            | "TableNormalAccent6"
            | "NormalTableAccent1"
            | "NormalTableAccent2"
            | "NormalTableAccent3"
            | "NormalTableAccent4"
            | "NormalTableAccent5"
            | "NormalTableAccent6"
            | "TableSimple1Accent1"
            | "TableSimple1Accent2"
            | "TableSimple1Accent3"
            | "TableSimple1Accent4"
            | "TableSimple1Accent5"
            | "TableSimple1Accent6"
            | "MediumShading2Accent1"
            | "MediumGrid2Accent1"
            | "MediumGrid3Accent1"
            | "MediumList2Accent1"
    )
}

pub(super) fn paint_owned_rstyle(id: &str) -> bool {
    matches!(
        id,
        "FootnoteReference"
            | "EndnoteReference"
            | "FootnoteText"
            | "EndnoteText"
            | "CommentReference"
            | "CommentText"
            | "DefaultParagraphFont"
    )
}

/// Official ExportAsFixedFormat typo of character styles:
/// a missing style is pixel-identical to omitted; a present character style's
/// rPr is typo-identical to the same rPr written on the run; run rPr overlays
/// the style (color override keeps the style underline). basedOn
/// DefaultParagraphFont is a no-op when empty. Unmeasured style rPr stays NI.
pub(super) fn apply_char_style(
    pkg: &Package,
    doc_part: &str,
    style_id: &str,
    sz: &mut u32,
    fonts: &mut RunFonts,
    color: &mut [u8; 3],
    color_set: &mut bool,
    bold: &mut bool,
    bold_set: &mut bool,
    italic: &mut bool,
    italic_set: &mut bool,
    sz_set: &mut bool,
    fonts_set: &mut bool,
    caps: &mut bool,
    spacing_twip: &mut i64,
    vert_align: &mut VertAlign,
    vanish: &mut bool,
    small_caps: &mut bool,
    w_scale_pct: &mut u32,
    highlight: &mut Option<ShdPaint>,
    underline: &mut UnderlineKind,
    underline_color: &mut Option<[u8; 3]>,
    strike: &mut StrikeKind,
    em: &mut EmKind,
    outline: &mut bool,
    outline_width_pt: &mut f64,
    outline_color: &mut [u8; 3],
    outline_fill_under: &mut bool,
    outline_algn_inset: &mut bool,
    outline_cmpd_dbl: &mut bool,
    emboss: &mut bool,
    imprint: &mut bool,
    shadow: &mut bool,
    run_bdr: &mut Option<RunBorder>,
    pair_kern: &mut bool,
    fit_text_twip: &mut Option<i64>,
    ea_layout: &mut EaLayout,
) -> Result<(), Error> {
    if paint_owned_rstyle(style_id) {
        return Ok(());
    }
    let Some(part) = styles::styles_part(pkg, doc_part)? else {
        return Ok(());
    };
    let styles_doc = xml::parse(pkg.get(&part)?)?;
    if styles::find_style(&styles_doc.root, style_id).is_none() {
        return Ok(());
    }
    let mut chain = Vec::new();
    let mut cur = Some(style_id.to_string());
    let mut guard = 0usize;
    while let Some(id) = cur {
        guard += 1;
        if guard > 16 || chain.iter().any(|s: &String| s == &id) {
            return Err(unsupported());
        }
        let Some(el) = styles::find_style(&styles_doc.root, &id) else {
            break;
        };
        if let Some(ty) = el.attr_local("type") {
            if ty != "character" {
                return Err(unsupported());
            }
        }
        chain.push(id);
        cur = el
            .child_by_local("basedOn")
            .and_then(|e| e.attr_local("val"))
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if cur.as_deref() == Some("DefaultParagraphFont") {
            if let Some(el) = styles::find_style(&styles_doc.root, "DefaultParagraphFont") {
                apply_char_style_definition(
                    el,
                    pkg,
                    doc_part,
                    sz,
                    fonts,
                    color,
                    color_set,
                    bold,
                    bold_set,
                    italic,
                    italic_set,
                    sz_set,
                    fonts_set,
                    caps,
                    spacing_twip,
                    vert_align,
                    vanish,
                    small_caps,
                    w_scale_pct,
                    highlight,
                    underline,
                    underline_color,
                    strike,
                    em,
                    outline,
                    outline_width_pt,
                    outline_color,
                    outline_fill_under,
                    outline_algn_inset,
                    outline_cmpd_dbl,
                    emboss,
                    imprint,
                    shadow,
                    run_bdr,
                    pair_kern,
                    fit_text_twip,
                    ea_layout,
                )?;
            }
            cur = None;
        }
    }
    for id in chain.iter().rev() {
        let el = styles::find_style(&styles_doc.root, id).ok_or_else(unsupported)?;
        apply_char_style_definition(
            el,
            pkg,
            doc_part,
            sz,
            fonts,
            color,
            color_set,
            bold,
            bold_set,
            italic,
            italic_set,
            sz_set,
            fonts_set,
            caps,
            spacing_twip,
            vert_align,
            vanish,
            small_caps,
            w_scale_pct,
            highlight,
            underline,
            underline_color,
            strike,
            em,
            outline,
            outline_width_pt,
            outline_color,
            outline_fill_under,
            outline_algn_inset,
            outline_cmpd_dbl,
            emboss,
            imprint,
            shadow,
            run_bdr,
            pair_kern,
            fit_text_twip,
            ea_layout,
        )?;
    }
    Ok(())
}

pub(super) fn apply_char_style_definition(
    el: &Element,
    pkg: &Package,
    doc_part: &str,
    sz: &mut u32,
    fonts: &mut RunFonts,
    color: &mut [u8; 3],
    color_set: &mut bool,
    bold: &mut bool,
    bold_set: &mut bool,
    italic: &mut bool,
    italic_set: &mut bool,
    sz_set: &mut bool,
    fonts_set: &mut bool,
    caps: &mut bool,
    spacing_twip: &mut i64,
    vert_align: &mut VertAlign,
    vanish: &mut bool,
    small_caps: &mut bool,
    w_scale_pct: &mut u32,
    highlight: &mut Option<ShdPaint>,
    underline: &mut UnderlineKind,
    underline_color: &mut Option<[u8; 3]>,
    strike: &mut StrikeKind,
    em: &mut EmKind,
    outline: &mut bool,
    outline_width_pt: &mut f64,
    outline_color: &mut [u8; 3],
    outline_fill_under: &mut bool,
    outline_algn_inset: &mut bool,
    outline_cmpd_dbl: &mut bool,
    emboss: &mut bool,
    imprint: &mut bool,
    shadow: &mut bool,
    run_bdr: &mut Option<RunBorder>,
    pair_kern: &mut bool,
    fit_text_twip: &mut Option<i64>,
    ea_layout: &mut EaLayout,
) -> Result<(), Error> {
    for child in el.element_children() {
        match child.local_name() {
            "name" | "basedOn" | "next" | "link" | "autoRedefine" | "hidden" | "uiPriority"
            | "semiHidden" | "unhideWhenUsed" | "qFormat" | "locked" | "personal"
            | "personalCompose" | "personalReply" | "aliases" | "rsid" => {
                accept_style_meta(child)?;
            }
            "rPr" => {
                let saved_highlight = *highlight;
                parse_plain_rpr(
                    child,
                    sz,
                    fonts,
                    color,
                    color_set,
                    bold,
                    bold_set,
                    italic,
                    italic_set,
                    sz_set,
                    fonts_set,
                    caps,
                    spacing_twip,
                    vert_align,
                    vanish,
                    small_caps,
                    w_scale_pct,
                    highlight,
                    underline,
                    underline_color,
                    strike,
                    em,
                    outline,
                    outline_width_pt,
                    outline_color,
                    outline_fill_under,
                    outline_algn_inset,
                    outline_cmpd_dbl,
                    emboss,
                    imprint,
                    shadow,
                    run_bdr,
                    pair_kern,
                    fit_text_twip,
                    ea_layout,
                    Some((pkg, doc_part)),
                )?;
                // Official typo: character style highlight is a no-op
                // (typo-identical to omitted). Do not invent a fill official
                // Export did not paint. Character style shd is still applied.
                // Highlight plus shd on the same character style rPr is unmeasured.
                if child.child_by_local("highlight").is_some() {
                    if child.child_by_local("shd").is_some() {
                        return Err(unsupported());
                    }
                    *highlight = saved_highlight;
                }
                if *caps
                    || *spacing_twip != 0
                    || *vert_align != VertAlign::Baseline
                    || *vanish
                    || *small_caps
                    || *w_scale_pct != 100
                    || *strike != StrikeKind::None
                    || *em != EmKind::None
                    || *outline
                    || *emboss
                    || *imprint
                    || *shadow
                    || fonts.cs_on
                {
                    return Err(unsupported());
                }
            }
            "pPr" => return Err(unsupported()),
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

pub(super) fn ppr_style_id(ppr: &Element) -> Option<String> {
    ppr.child_by_local("pStyle")
        .and_then(|el| el.attr_local("val"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub(super) fn apply_para_style(
    pkg: &Package,
    doc_part: &str,
    style_id: &str,
    indent: &mut i64,
    flow: &mut ParaFlow,
    run: &mut StyleRunDefaults,
) -> Result<(), Error> {
    let Some(part) = styles::styles_part(pkg, doc_part)? else {
        return Err(unsupported());
    };
    let styles_doc = xml::parse(pkg.get(&part)?)?;
    let mut chain = Vec::new();
    let mut cur = Some(style_id.to_string());
    let mut guard = 0usize;
    while let Some(id) = cur {
        guard += 1;
        if guard > 16 {
            return Err(unsupported());
        }
        if chain.iter().any(|s: &String| s == &id) {
            return Err(unsupported());
        }
        let Some(el) = styles::find_style(&styles_doc.root, &id) else {
            return Err(unsupported());
        };
        if let Some(ty) = el.attr_local("type") {
            if ty != "paragraph" {
                return Err(unsupported());
            }
        }
        chain.push(id);
        cur = el
            .child_by_local("basedOn")
            .and_then(|e| e.attr_local("val"))
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if cur.as_deref() == Some("Normal") {
            // Normal in this package is an empty based style; still apply if it has pPr/rPr.
            if let Some(el) = styles::find_style(&styles_doc.root, "Normal") {
                apply_style_definition(el, indent, flow, run, Some((pkg, doc_part)))?;
            }
            cur = None;
        }
    }
    for id in chain.iter().rev() {
        let el = styles::find_style(&styles_doc.root, id).ok_or_else(unsupported)?;
        apply_style_definition(el, indent, flow, run, Some((pkg, doc_part)))?;
    }
    Ok(())
}

pub(super) fn apply_style_definition(
    el: &Element,
    indent: &mut i64,
    flow: &mut ParaFlow,
    run: &mut StyleRunDefaults,
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    for child in el.element_children() {
        match child.local_name() {
            "name" | "basedOn" | "next" | "link" | "autoRedefine" | "hidden" | "uiPriority"
            | "semiHidden" | "unhideWhenUsed" | "qFormat" | "locked" | "personal"
            | "personalCompose" | "personalReply" | "aliases" | "rsid" => {
                accept_style_meta(child)?;
            }
            "pPr" => parse_plain_ppr(child, indent, flow, theme)?,
            "rPr" => apply_style_rpr(child, run, theme)?,
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t550): each `tcMar` side with type=dxa and
/// w>=0 overrides that side of tblCellMar for the cell. Omitted sides inherit.
/// Measured on a short one-cell Hello: left=108 ≡ tblCellMar left=108 (ink x);
/// left=0 / empty / top|bottom|right-only 0 ≡ omitted.
pub(super) fn parse_tc_mar(
    el: &Element,
    top: &mut Option<i64>,
    left: &mut Option<i64>,
    bottom: &mut Option<i64>,
    right: &mut Option<i64>,
) -> Result<(), Error> {
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    for child in el.element_children() {
        if child.element_children().next().is_some() {
            return Err(unsupported());
        }
        let mut w = None;
        let mut ty = None;
        for (name, value) in child.attrs.iter() {
            match local_of(name) {
                "w" => w = Some(value.as_str()),
                "type" => ty = Some(value.as_str()),
                _ => return Err(unsupported()),
            }
        }
        if ty != Some("dxa") {
            return Err(unsupported());
        }
        let n: i64 = w
            .ok_or_else(unsupported)?
            .parse()
            .map_err(|_| unsupported())?;
        if n < 0 {
            return Err(unsupported());
        }
        match child.local_name() {
            "top" => *top = Some(n),
            "left" | "start" => *left = Some(n),
            "bottom" => *bottom = Some(n),
            "right" | "end" => *right = Some(n),
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}
pub(super) fn accept_style_meta(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, _) in el.attrs.iter() {
        if local_of(name) != "val" {
            return Err(unsupported());
        }
    }
    Ok(())
}

pub(super) fn apply_style_rpr(
    rpr: &Element,
    run: &mut StyleRunDefaults,
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    let mut sz = run.sz.unwrap_or(DEFAULT_SZ);
    let mut fonts = run.fonts.clone().unwrap_or_default();
    let mut color = run.color.unwrap_or([0, 0, 0]);
    let mut color_set = run.color.is_some();
    let mut bold = run.bold.unwrap_or(false);
    let mut bold_set = run.bold.is_some();
    let mut italic = run.italic.unwrap_or(false);
    let mut italic_set = run.italic.is_some();
    let mut sz_set = run.sz.is_some();
    let mut fonts_set = run.fonts.is_some();
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut underline_color = None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    let mut outline_width_pt = 0.14_f64;
    let mut outline_color = [0u8, 0, 0];
    let mut outline_fill_under = false;
    let mut outline_algn_inset = false;
    let mut outline_cmpd_dbl = false;
    let mut emboss = false;
    let mut imprint = false;
    let mut shadow = false;
    let mut run_bdr = None;
    let mut pair_kern = false;
    let mut fit_text_twip = None;
    let mut ea_layout = EaLayout::default();
    parse_plain_rpr(
        rpr,
        &mut sz,
        &mut fonts,
        &mut color,
        &mut color_set,
        &mut bold,
        &mut bold_set,
        &mut italic,
        &mut italic_set,
        &mut sz_set,
        &mut fonts_set,
        &mut caps,
        &mut spacing_twip,
        &mut vert_align,
        &mut vanish,
        &mut small_caps,
        &mut w_scale_pct,
        &mut highlight,
        &mut underline,
        &mut underline_color,
        &mut strike,
        &mut em,
        &mut outline,
        &mut outline_width_pt,
        &mut outline_color,
        &mut outline_fill_under,
        &mut outline_algn_inset,
        &mut outline_cmpd_dbl,
        &mut emboss,
        &mut imprint,
        &mut shadow,
        &mut run_bdr,
        &mut pair_kern,
        &mut fit_text_twip,
        &mut ea_layout,
        theme,
    )?;
    // Official typo: paragraph style rPr highlight typo-identical to a body
    // run highlight (same typo line box). Stored on shd_fill like style shd.
    if caps
        || spacing_twip != 0
        || vert_align != VertAlign::Baseline
        || vanish
        || small_caps
        || w_scale_pct != 100
        || underline != UnderlineKind::None
        || strike != StrikeKind::None
        || em != EmKind::None
        || outline
        || emboss
        || imprint
        || shadow
        || run_bdr.is_some()
        || pair_kern
        || fonts.cs_on
    {
        return Err(unsupported());
    }
    if highlight.is_some() {
        run.shd_fill = highlight;
    }
    if sz_set {
        run.sz = Some(sz);
    }
    if bold_set {
        run.bold = Some(bold);
    }
    if italic_set {
        run.italic = Some(italic);
    }
    if color_set {
        run.color = Some(color);
    }
    if fonts_set {
        run.fonts = Some(fonts);
    }
    Ok(())
}

/// Official ExportAsFixedFormat ST_Shd stripe/cross: 8x8 DeviceGray tile
/// from Word PDF Pattern (BBox/XStep/YStep=0.96pt). Bit 0=fg(color), 1=bg(fill);
/// row byte bit7=col0. Page-absolute phase: bit = floor(twip*5/12) rem 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShdPaint {
    Solid([u8; 3]),
    Pattern {
        mask: [u8; 8],
        fg: [u8; 3],
        bg: [u8; 3],
    },
}

impl ShdPaint {
    pub(super) fn as_solid(self) -> Option<[u8; 3]> {
        match self {
            ShdPaint::Solid(c) => Some(c),
            ShdPaint::Pattern { .. } => None,
        }
    }
}

pub(super) fn shd_stripe_mask(val: &str) -> Option<[u8; 8]> {
    Some(match val {
        "horzStripe" => [0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF],
        "vertStripe" => [0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F],
        "diagStripe" => [0xF0, 0xE1, 0xC3, 0x87, 0x0F, 0x1E, 0x3C, 0x78],
        "reverseDiagStripe" => [0x0F, 0x87, 0xC3, 0xE1, 0xF0, 0x78, 0x3C, 0x1E],
        "horzCross" => [0x0F, 0x0F, 0x0F, 0x0F, 0xF0, 0xF0, 0xF0, 0xF0],
        "diagCross" => [0x00, 0x81, 0xC3, 0x81, 0x00, 0x18, 0x3C, 0x18],
        "thinHorzStripe" => [0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
        "thinVertStripe" => [0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F],
        "thinDiagStripe" => [0xFC, 0xF9, 0xF3, 0xE7, 0xCF, 0x9F, 0x3F, 0x7E],
        "thinReverseDiagStripe" => [0x3F, 0x9F, 0xCF, 0xE7, 0xF3, 0xF9, 0xFC, 0x7E],
        "thinHorzCross" => [0x00, 0x00, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F],
        "thinDiagCross" => [0x27, 0x8F, 0x8F, 0x27, 0x72, 0xF8, 0xF8, 0x72],
        _ => return None,
    })
}

/// Official ExportAsFixedFormat @96 (t580): ST_Shd pct*/solid flatten to a
/// solid blend. Ink weights locked from official black-on-white PDF fills
/// (255 - gray). Stripe/cross use ShdPaint::Pattern (8x8 @0.96pt), not ink.
pub(super) fn shd_pattern_ink(val: &str) -> Option<u8> {
    Some(match val {
        "solid" => 255,
        "pct5" => 13,
        "pct10" => 26,
        "pct12" => 32,
        "pct15" => 38,
        "pct20" => 51,
        "pct25" => 64,
        "pct30" => 77,
        "pct35" => 89,
        "pct37" => 96,
        "pct40" => 102,
        "pct45" => 115,
        "pct50" => 128,
        "pct55" => 140,
        "pct60" => 153,
        "pct62" => 159,
        "pct65" => 166,
        "pct70" => 179,
        "pct75" => 191,
        "pct80" => 204,
        "pct85" => 217,
        "pct87" => 223,
        "pct90" => 230,
        "pct95" => 242,
        _ => return None,
    })
}

pub(super) fn shd_blend_channel(fill: u8, color: u8, ink: u8) -> u8 {
    // Official colored pct20 cases match (fill*(255-ink) + color*ink + 127)/255.
    let v = u32::from(fill) * u32::from(255 - ink) + u32::from(color) * u32::from(ink) + 127;
    (v / 255) as u8
}

pub(super) fn shd_blend_rgb(fill: [u8; 3], color: [u8; 3], ink: u8) -> [u8; 3] {
    [
        shd_blend_channel(fill[0], color[0], ink),
        shd_blend_channel(fill[1], color[1], ink),
        shd_blend_channel(fill[2], color[2], ink),
    ]
}

pub(super) fn shd_resolve_color_attr(raw: Option<&str>) -> Result<[u8; 3], Error> {
    // Official: omitted or auto ⇒ black for solid/pct pattern color.
    match raw {
        None => Ok([0, 0, 0]),
        Some(s) if s.eq_ignore_ascii_case("auto") => Ok([0, 0, 0]),
        Some(s) => parse_rgb_hex(s),
    }
}

pub(super) fn shd_resolve_fill_attr(raw: Option<&str>) -> Result<Option<[u8; 3]>, Error> {
    // Official clear: omitted/auto ⇒ no paint. pct: omitted/auto ⇒ white.
    match raw {
        None => Ok(None),
        Some(s) if s.eq_ignore_ascii_case("auto") => Ok(None),
        Some(s) => Ok(Some(parse_rgb_hex(s)?)),
    }
}

pub(super) fn parse_para_shd(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<Option<ShdPaint>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen_val = false;
    let mut val = None;
    let mut color = None;
    let mut fill = None;
    let mut has_theme = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => {
                if seen_val {
                    return Err(unsupported());
                }
                val = Some(value.as_str());
                seen_val = true;
            }
            // Official clear ignores color. solid/pct use color (auto/omit=black).
            "color" => color = Some(value.as_str()),
            "fill" => fill = Some(value.as_str()),
            "themeFill" | "themeFillTint" | "themeFillShade" => has_theme = true,
            _ => return Err(unsupported()),
        }
    }
    let val = val.ok_or_else(unsupported)?;
    if has_theme {
        // Official typo: themeFill (+ shade/tint) wins over a stale fill,
        // typo-identical to the same color written as an explicit fill.
        // themeFillTint/themeFillShade without themeFill stay NI.
        // Pattern vals with themeFill were not measured → NI.
        if val != "clear" && val != "nil" {
            return Err(unsupported());
        }
        if el.attr_local("themeFill").is_none() {
            return Err(unsupported());
        }
        let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
        return Ok(parse_theme_fill(pkg, doc_part, el)?.map(ShdPaint::Solid));
    }
    match val {
        "nil" => Ok(None),
        "clear" => {
            // Official: fill only; color ignored. auto/omit ⇒ no paint.
            match shd_resolve_fill_attr(fill)? {
                None => Ok(None),
                Some(rgb) => Ok(Some(ShdPaint::Solid(rgb))),
            }
        }
        _ => {
            if let Some(mask) = shd_stripe_mask(val) {
                // Official (t597): stripe/cross 8x8 @0.96pt page-absolute Pattern.
                let fg = shd_resolve_color_attr(color)?;
                let bg = shd_resolve_fill_attr(fill)?.unwrap_or([255, 255, 255]);
                return Ok(Some(ShdPaint::Pattern { mask, fg, bg }));
            }
            let Some(ink) = shd_pattern_ink(val) else {
                return Err(unsupported());
            };
            let fg = shd_resolve_color_attr(color)?;
            // Official pct: fill auto/omit ⇒ white. solid ignores fill.
            let bg = if val == "solid" {
                [255, 255, 255]
            } else {
                shd_resolve_fill_attr(fill)?.unwrap_or([255, 255, 255])
            };
            Ok(Some(ShdPaint::Solid(shd_blend_rgb(bg, fg, ink))))
        }
    }
}

pub(super) fn unsupported() -> Error {
    Error::with_path(ErrorKind::PageImageUnsupported, "id")
}

pub(super) fn typo_width_control(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<(i64, RunFonts), Error> {
    if let Ok(w) = typo_width_twip(text, sz, fonts, dpi, bold, italic) {
        return Ok((w, fonts.clone()));
    }
    for name in ["Segoe UI Symbol", "Segoe UI", "Calibri"] {
        let fallback = RunFonts {
            ascii: name.into(),
            east_asia: name.into(),
            cs: String::new(),
            cs_on: false,
        };
        if let Ok(w) = typo_width_twip(text, sz, &fallback, dpi, bold, italic) {
            return Ok((w, fallback));
        }
    }
    Err(unsupported())
}

pub(super) fn sdt_kind_supported(kind: super::super::sdt::SdtKind) -> bool {
    !matches!(
        kind,
        super::super::sdt::SdtKind::Picture
            | super::super::sdt::SdtKind::RepeatingSection
            | super::super::sdt::SdtKind::Group
            | super::super::sdt::SdtKind::Equation
    )
}

pub(super) fn sdt_content_ok(content: &Element) -> bool {
    fn walk(el: &Element) -> bool {
        match el.local_name() {
            "drawing" | "object" | "pict" | "oleObject" | "ink" | "ruby" | "oMath"
            | "oMathPara" | "fldChar" | "footnoteReference" | "endnoteReference"
            | "commentReference" | "hyperlink" | "tbl" | "p" => false,
            _ => el.element_children().all(walk),
        }
    }
    content.element_children().all(walk)
}

pub(super) fn first_sdt_run_style(
    content: &Element,
    defaults: &RunFonts,
) -> Result<(u32, RunFonts, [u8; 3], bool), Error> {
    let mut sz = DEFAULT_SZ;
    let mut fonts = defaults.clone();
    let mut color = [0u8, 0, 0];
    let mut color_set = false;
    let mut bold = false;
    let mut bold_set = false;
    let mut italic = false;
    let mut italic_set = false;
    let mut sz_set = false;
    let mut fonts_set = false;
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut underline_color = None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    let mut outline_width_pt = 0.14_f64;
    let mut outline_color = [0u8, 0, 0];
    let mut outline_fill_under = false;
    let mut outline_algn_inset = false;
    let mut outline_cmpd_dbl = false;
    let mut emboss = false;
    let mut imprint = false;
    let mut shadow = false;
    let mut run_bdr = None;
    let mut pair_kern = false;
    let mut fit_text_twip = None;
    let mut ea_layout = EaLayout::default();
    for child in content.element_children() {
        if child.local_name() != "r" {
            continue;
        }
        for g in child.element_children() {
            if g.local_name() == "rPr" {
                parse_plain_rpr(
                    g,
                    &mut sz,
                    &mut fonts,
                    &mut color,
                    &mut color_set,
                    &mut bold,
                    &mut bold_set,
                    &mut italic,
                    &mut italic_set,
                    &mut sz_set,
                    &mut fonts_set,
                    &mut caps,
                    &mut spacing_twip,
                    &mut vert_align,
                    &mut vanish,
                    &mut small_caps,
                    &mut w_scale_pct,
                    &mut highlight,
                    &mut underline,
                    &mut underline_color,
                    &mut strike,
                    &mut em,
                    &mut outline,
                    &mut outline_width_pt,
                    &mut outline_color,
                    &mut outline_fill_under,
                    &mut outline_algn_inset,
                    &mut outline_cmpd_dbl,
                    &mut emboss,
                    &mut imprint,
                    &mut shadow,
                    &mut run_bdr,
                    &mut pair_kern,
                    &mut fit_text_twip,
                    &mut ea_layout,
                    None,
                )?;
                if vert_align != VertAlign::Baseline
                    || vanish
                    || small_caps
                    || w_scale_pct != 100
                    || highlight.is_some()
                    || underline != UnderlineKind::None
                    || strike != StrikeKind::None
                    || em != EmKind::None
                    || outline
                    || emboss
                    || imprint
                    || shadow
                    || fonts.cs_on
                {
                    return Err(unsupported());
                }
            }
        }
        break;
    }
    Ok((sz, fonts, color, bold))
}

pub(super) fn control_display_text(sdt: &Element, kind: super::super::sdt::SdtKind) -> String {
    let mut text = super::super::sdt::sdt_text(sdt);
    if kind == super::super::sdt::SdtKind::Checkbox && text.trim().is_empty() {
        let checked = super::super::sdt::checkbox_checked(sdt.child_by_local("sdtPr"));
        text = if checked {
            super::super::sdt::CHECKED_MARK
        } else {
            super::super::sdt::UNCHECKED_MARK
        }
        .to_string();
    }
    text
}

pub(super) fn push_inline_picture_sdt(
    pkg: &Package,
    doc_part: &str,
    sdt: &Element,
    dpi: RenderDpi,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
) -> Result<(), Error> {
    let content = sdt.child_by_local("sdtContent").ok_or_else(unsupported)?;
    let mut saw_pic = false;
    for child in content.element_children() {
        match child.local_name() {
            "r" => {
                for g in child.element_children() {
                    match g.local_name() {
                        "rPr" => {
                            let mut sz = DEFAULT_SZ;
                            let mut fonts = RunFonts {
                                ascii: String::new(),
                                east_asia: String::new(),
                                cs: String::new(),
                                cs_on: false,
                            };
                            let mut color = [0u8, 0, 0];
                            let mut color_set = false;
                            let mut bold = false;
                            let mut bold_set = false;
                            let mut italic = false;
                            let mut italic_set = false;
                            let mut sz_set = false;
                            let mut fonts_set = false;
                            let mut caps = false;
                            let mut spacing_twip = 0i64;
                            let mut vert_align = VertAlign::Baseline;
                            let mut vanish = false;
                            let mut small_caps = false;
                            let mut w_scale_pct = 100u32;
                            let mut highlight = None;
                            let mut underline = UnderlineKind::None;
                            let mut underline_color = None;
                            let mut strike = StrikeKind::None;
                            let mut em = EmKind::None;
                            let mut outline = false;
                            let mut outline_width_pt = 0.14_f64;
                            let mut outline_color = [0u8, 0, 0];
                            let mut outline_fill_under = false;
                            let mut outline_algn_inset = false;
                            let mut outline_cmpd_dbl = false;
                            let mut emboss = false;
                            let mut imprint = false;
                            let mut shadow = false;
                            let mut run_bdr = None;
                            let mut pair_kern = false;
                            let mut fit_text_twip = None;
                            let mut ea_layout = EaLayout::default();
                            parse_plain_rpr(
                                g,
                                &mut sz,
                                &mut fonts,
                                &mut color,
                                &mut color_set,
                                &mut bold,
                                &mut bold_set,
                                &mut italic,
                                &mut italic_set,
                                &mut sz_set,
                                &mut fonts_set,
                                &mut caps,
                                &mut spacing_twip,
                                &mut vert_align,
                                &mut vanish,
                                &mut small_caps,
                                &mut w_scale_pct,
                                &mut highlight,
                                &mut underline,
                                &mut underline_color,
                                &mut strike,
                                &mut em,
                                &mut outline,
                                &mut outline_width_pt,
                                &mut outline_color,
                                &mut outline_fill_under,
                                &mut outline_algn_inset,
                                &mut outline_cmpd_dbl,
                                &mut emboss,
                                &mut imprint,
                                &mut shadow,
                                &mut run_bdr,
                                &mut pair_kern,
                                &mut fit_text_twip,
                                &mut ea_layout,
                                None,
                            )?;
                            if vert_align != VertAlign::Baseline
                                || vanish
                                || small_caps
                                || w_scale_pct != 100
                                || highlight.is_some()
                                || underline != UnderlineKind::None
                                || strike != StrikeKind::None
                                || em != EmKind::None
                                || outline
                                || emboss
                                || imprint
                                || shadow
                                || fonts.cs_on
                            {
                                return Err(unsupported());
                            }
                        }
                        "drawing" => {
                            match parse_drawing(pkg, doc_part, g, dpi)? {
                                DrawnPic::Inline {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                } => parts.push(InlinePart::Image {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                }),
                                DrawnPic::Float(img) => {
                                    floats.push(attach_precede(img, parts, dpi)?)
                                }
                            }
                            saw_pic = true;
                        }
                        "lastRenderedPageBreak" => {}
                        _ => return Err(unsupported()),
                    }
                }
            }
            "bookmarkStart" | "bookmarkEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    if !saw_pic {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn push_inline_sdt(
    pkg: &Package,
    doc_part: &str,
    sdt: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
) -> Result<(), Error> {
    let kind = super::super::sdt::classify(sdt).ok_or_else(unsupported)?;
    if kind == super::super::sdt::SdtKind::Picture {
        return push_inline_picture_sdt(pkg, doc_part, sdt, dpi, parts, floats);
    }
    if !sdt_kind_supported(kind) {
        return Err(unsupported());
    }
    let content = sdt.child_by_local("sdtContent").ok_or_else(unsupported)?;
    if !sdt_content_ok(content) {
        return Err(unsupported());
    }
    let (sz, fonts, color, bold) = first_sdt_run_style(content, defaults)?;
    let text = control_display_text(sdt, kind);
    parts.push(InlinePart::Control {
        text,
        sz,
        fonts,
        color,
        bold,
        italic: false,
    });
    Ok(())
}

pub(super) fn push_block_sdt(
    pkg: &Package,
    doc_part: &str,
    sdt: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    story: &mut Vec<StoryItem>,
    numbering: &mut NumberingState,
) -> Result<(), Error> {
    let kind = super::super::sdt::classify(sdt).ok_or_else(unsupported)?;
    if !sdt_kind_supported(kind) {
        return Err(unsupported());
    }
    let content = sdt.child_by_local("sdtContent").ok_or_else(unsupported)?;
    for child in content.element_children() {
        match child.local_name() {
            "p" => story.push(paragraph_kind(
                pkg,
                doc_part,
                child,
                dpi,
                defaults,
                None,
                Some(numbering),
            )?),
            "tbl" => story.push(StoryItem {
                para: StoryPara::Table(parse_plain_table(pkg, doc_part, child, dpi, defaults, 0)?),
                floats: Vec::new(),
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            }),
            "sdt" => push_block_sdt(pkg, doc_part, child, dpi, defaults, story, numbering)?,
            "bookmarkStart" | "bookmarkEnd" | "commentRangeStart" | "commentRangeEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

pub(super) fn push_control_chrome(page: &mut Page, left: i64, top: i64, width: i64, height: i64) {
    let b = CONTROL_BORDER_TWIP;
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: height,
        color: [248, 248, 248],
    });
    let border = [160u8, 160, 160];
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: b,
        color: border,
    });
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top.saturating_add(height.saturating_sub(b)),
        width_twip: width,
        thickness_twip: b,
        color: border,
    });
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: b,
        thickness_twip: height,
        color: border,
    });
    page.fills.push(RuleBlit {
        left_twip: left.saturating_add(width.saturating_sub(b)),
        top_twip: top,
        width_twip: b,
        thickness_twip: height,
        color: border,
    });
}
