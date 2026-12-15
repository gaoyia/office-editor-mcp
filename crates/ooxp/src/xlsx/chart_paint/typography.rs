use fontdue::Font;

use crate::error::{Error, ErrorKind};
use crate::xml::Element;

use super::*;

pub(super) fn title_text(chart: &Element) -> Option<String> {
    if flag(chart, "autoTitleDeleted").unwrap_or(false) {
        return None;
    }
    titled_text(chart.child_by_local("title")?)
}

/// Axis `c:title` text. Empty or missing titles stay omitted.
pub(super) fn axis_title_text(axis: &Element) -> Option<String> {
    titled_text(axis.child_by_local("title")?)
}

fn titled_text(title: &Element) -> Option<String> {
    let tx = title.child_by_local("tx")?;
    if let Some(text) = tx.child_by_local("v").map(|el| el.text_content()) {
        if !text.is_empty() {
            return Some(text);
        }
    }
    if let Some(rich) = find_deep(tx, "rich") {
        let text = join_title_rich(rich);
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

pub(super) fn title_typography(chart: &Element) -> Result<Option<TitleTypo>, Error> {
    if title_text(chart).is_none() {
        return Ok(None);
    }
    let Some(title) = chart.child_by_local("title") else {
        return Ok(None);
    };
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut props: Vec<&Element> = Vec::new();
    if let Some(txpr) = title.child_by_local("txPr") {
        collect_title_props(txpr, &mut props)?;
    }
    if let Some(tx) = title.child_by_local("tx") {
        if let Some(rich) = find_deep(tx, "rich") {
            collect_title_props(rich, &mut props)?;
        }
    }
    let mut typo: Option<TitleTypo> = None;
    for prop in props {
        if let Some(parsed) = parse_title_rpr(prop)? {
            if let Some(existing) = typo.as_ref() {
                if existing != &parsed {
                    return Err(unsupported());
                }
            } else {
                typo = Some(parsed);
            }
        }
    }
    Ok(typo)
}

pub(super) fn collect_title_props<'a>(
    root: &'a Element,
    out: &mut Vec<&'a Element>,
) -> Result<(), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if root
        .child_by_local("lstStyle")
        .is_some_and(|n| n.element_children().next().is_some())
    {
        return Err(unsupported());
    }
    let paragraphs: Vec<&Element> = if root.local_name() == "p" {
        vec![root]
    } else {
        root.children_by_local("p")
    };
    // Multiple paragraphs are hard line breaks, not a typography rewrite.
    for p in paragraphs {
        if let Some(def) = p
            .child_by_local("pPr")
            .and_then(|n| n.child_by_local("defRPr"))
        {
            out.push(def);
        }
        for r in p.children_by_local("r") {
            if let Some(rpr) = r.child_by_local("rPr") {
                out.push(rpr);
            }
        }
    }
    Ok(())
}

pub(super) fn parse_title_rpr(p: &Element) -> Result<Option<TitleTypo>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let allowed = [
        "sz",
        "b",
        "i",
        "u",
        "strike",
        "baseline",
        "spc",
        "cap",
        "normalizeH",
        "kumimoji",
        "lang",
        "altLang",
        "dirty",
        "err",
        "smtClean",
        "smtId",
        "noProof",
        "bmk",
    ];
    for (name, _) in p.attrs.iter() {
        if name.starts_with("xmlns") {
            continue;
        }
        let local = name.rsplit(':').next().unwrap_or(name.as_str());
        if !allowed.contains(&local) {
            return Err(unsupported());
        }
    }
    if p.attr_local("cap").is_some_and(|v| v != "none")
        || p.attr_local("spc")
            .and_then(|v| v.parse::<i32>().ok())
            .is_some_and(|v| v != 0)
        || matches!(p.attr_local("normalizeH"), Some("1" | "true" | "on"))
        || matches!(p.attr_local("kumimoji"), Some("1" | "true" | "on"))
        || p.attr_local("u").is_some_and(|v| v != "none")
        || p.attr_local("strike").is_some_and(|v| v != "noStrike")
        || p.attr_local("baseline")
            .and_then(|v| v.parse::<i32>().ok())
            .is_some_and(|v| v != 0)
    {
        return Err(unsupported());
    }
    let Some(sz_raw) = p.attr_local("sz") else {
        // lang-only / empty defRPr: not an explicit typography contract.
        if p.attr_local("b").is_some() || p.attr_local("i").is_some() {
            // Bold/italic without sz is not uniquely sized; do not invent 10pt.
            // Also do not silently drop the explicit attribute.
            return Err(unsupported());
        }
        if p.child_by_local("latin").is_some() || p.child_by_local("ea").is_some() {
            return Err(unsupported());
        }
        return Ok(None);
    };
    let sz = sz_raw.parse::<f64>().map_err(|_| unsupported())?;
    if !sz.is_finite() || !(100.0..=400000.0).contains(&sz) || sz > 40900.0 {
        return Err(unsupported());
    }
    let bold = match p.attr_local("b") {
        None => false,
        Some("1" | "true" | "on") => true,
        Some("0" | "false" | "off") => false,
        Some(_) => return Err(unsupported()),
    };
    let italic = match p.attr_local("i") {
        None => false,
        Some("1" | "true" | "on") => true,
        Some("0" | "false" | "off") => false,
        Some(_) => return Err(unsupported()),
    };
    let latin = p
        .child_by_local("latin")
        .and_then(|n| n.attr_local("typeface"))
        .filter(|n| !n.trim().is_empty());
    let ea = p
        .child_by_local("ea")
        .and_then(|n| n.attr_local("typeface"))
        .filter(|n| !n.trim().is_empty());
    if matches!((latin, ea), (Some(a), Some(b)) if a != b) {
        return Err(unsupported());
    }
    if let Some(name) = latin.or(ea) {
        if name.starts_with('+') {
            return Err(unsupported());
        }
    }
    for child in p.element_children() {
        match child.local_name() {
            "latin" | "ea" | "extLst" => {}
            "cs" => {
                let cs = child
                    .attr_local("typeface")
                    .filter(|n| !n.trim().is_empty());
                if cs.is_some() && cs != latin.or(ea) {
                    return Err(unsupported());
                }
            }
            "effectLst" | "effectDag" if child.element_children().next().is_none() => {}
            _ => return Err(unsupported()),
        }
    }
    Ok(Some(TitleTypo {
        pt: sz / 100.0,
        bold,
        italic,
        name: latin.or(ea).map(|s| s.to_string()),
    }))
}

pub(super) fn title_face_px(typo: Option<&TitleTypo>, dpi: RenderDpi, label_px: f32) -> f32 {
    typo.map(|t| dpi.pt_to_px_font(t.pt) as f32)
        .unwrap_or(label_px)
}

pub(super) fn open_title_face(
    typo: Option<&TitleTypo>,
    px: f32,
    dpi: RenderDpi,
) -> Option<super::super::chart_gdi::Face> {
    let Some(typo) = typo else {
        return super::super::chart_gdi::Face::open(px, true);
    };
    if let Some(name) = typo.name.as_deref() {
        return super::super::chart_gdi::Face::open_cell_dpi(
            px,
            typo.bold,
            typo.italic,
            name,
            dpi.get(),
        );
    }
    let face = super::super::chart_gdi::Face::open_dpi(px, typo.bold, dpi.get());
    if typo.italic {
        face.and_then(|f| {
            super::super::chart_gdi::Face::open_cell_dpi(
                px,
                typo.bold,
                true,
                f.family_name(),
                dpi.get(),
            )
        })
    } else {
        face
    }
}

/// 刻度标签的显式字号。只在调用方已经确认要脱离 10 磅时打开。
pub(super) struct TickFace {
    pub px: f32,
    pub face: Option<super::super::chart_gdi::Face>,
}

pub(super) fn open_tick_face(dpi: RenderDpi, pt: f64) -> TickFace {
    let px = dpi.pt_to_px_font(pt) as f32;
    let face = super::super::chart_gdi::Face::open_dpi(px, false, dpi.get());
    TickFace { px, face }
}

/// 显式 10 磅与省略共用缺省字体。其它显式磅值才另开字体。
pub(super) fn open_explicit_tick(dpi: RenderDpi, pt: Option<f64>) -> Option<TickFace> {
    let pt = pt.filter(|value| (*value - LABEL_PT).abs() > 1e-9)?;
    Some(open_tick_face(dpi, pt))
}

/// 有显式字号时用新字体，否则用原来的 10 磅字体，避免缺省路径多开一次字体。
pub(super) fn resolve_tick_face<'a>(
    tick: &'a Option<TickFace>,
    legacy_px: f32,
    legacy: Option<&'a super::super::chart_gdi::Face>,
) -> (f32, Option<&'a super::super::chart_gdi::Face>) {
    match tick {
        Some(face) => (face.px, face.face.as_ref()),
        None => (legacy_px, legacy),
    }
}

/// 行盒取 fontdue 行高和字体 em 的较大值，测量和绘字共用这一高度。
pub(super) fn tick_ink_height(
    font: Option<&Font>,
    face: Option<&super::super::chart_gdi::Face>,
    px: f32,
) -> f64 {
    text_height(font, px).max(face.map_or(0.0, |item| item.em_box()))
}

/// 显式字号的槽不小于原来的边距。缺省时原样返回，已有图的槽不变。
pub(super) fn grown_band(legacy: i32, explicit: bool, gap: f64, ink: f64) -> i32 {
    if !explicit {
        return legacy;
    }
    legacy.max((gap + ink).ceil() as i32)
}

/// 主轴 `c:txPr` 里唯一一段的 `a:pPr/a:defRPr/@sz`，单位磅。
/// 只有端段、没有 `defRPr` 时不读。两者都在时只用 `defRPr`。
/// `sz` 必须是整数字面量。缺省、冲突或带未证实属性时返回 None。
pub(super) fn axis_tick_label_pt(axis: &Element) -> Option<f64> {
    let txpr = axis.child_by_local("txPr")?;
    if txpr
        .child_by_local("lstStyle")
        .is_some_and(|node| node.element_children().next().is_some())
    {
        return None;
    }
    if let Some(body) = txpr.child_by_local("bodyPr") {
        let has_attr = body
            .attrs
            .iter()
            .any(|(name, _)| !name.starts_with("xmlns"));
        if has_attr || body.element_children().next().is_some() {
            return None;
        }
    }
    let paragraphs = txpr.children_by_local("p");
    if paragraphs.len() != 1 {
        return None;
    }
    let paragraph = paragraphs[0];
    if !paragraph.children_by_local("r").is_empty() {
        return None;
    }
    let def = paragraph.child_by_local("pPr")?.child_by_local("defRPr")?;
    let inert = [
        "sz", "lang", "altLang", "dirty", "err", "smtClean", "smtId", "noProof", "bmk",
    ];
    for (name, _) in def.attrs.iter() {
        if name.starts_with("xmlns") {
            continue;
        }
        let local = name.rsplit(':').next().unwrap_or(name.as_str());
        if !inert.contains(&local) {
            return None;
        }
    }
    if def.element_children().next().is_some() {
        return None;
    }
    let raw = def.attr_local("sz")?;
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let sz: u32 = raw.parse().ok()?;
    if !(100..=400_000).contains(&sz) || sz > 40_900 {
        return None;
    }
    Some(f64::from(sz) / 100.0)
}

pub(super) fn text_width(
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    text: &str,
    px: f32,
) -> f64 {
    if let Some(face) = gdi {
        return face.width(text);
    }
    let Some(font) = font else {
        return text.chars().count() as f64 * f64::from(px) * 0.5;
    };
    text.chars()
        .map(|ch| f64::from(font.metrics(ch, px).advance_width))
        .sum()
}

/// Line box of the Calibri face that Excel chart export measures with.
/// Slide and Word chart painting pass no font bytes, so their label em falls
/// back to the GDI box (about 14px at 10pt) while Excel measures about
/// 16.3px; the vertical interval budget then differs for the same chart
/// size. Use the larger of the two so every host budgets like Excel.
pub(super) fn calibri_line_height(px: f32) -> Option<f64> {
    static CALIBRI: std::sync::OnceLock<Option<Font>> = std::sync::OnceLock::new();
    let font = CALIBRI.get_or_init(|| {
        let windir = std::env::var_os("WINDIR")?;
        let path = std::path::Path::new(&windir)
            .join("Fonts")
            .join("calibri.ttf");
        let bytes = std::fs::read(path).ok()?;
        Font::from_bytes(bytes, FontSettings::default()).ok()
    });
    font.as_ref()
        .and_then(|font| font.horizontal_line_metrics(px))
        .map(|metrics| f64::from(metrics.new_line_size))
}

pub(super) fn text_height(font: Option<&Font>, px: f32) -> f64 {
    font.and_then(|font| font.horizontal_line_metrics(px))
        .map(|metrics| f64::from(metrics.new_line_size))
        .unwrap_or(f64::from(px))
}

pub(super) fn draw_text(
    canvas: &mut Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    text: &str,
    x: f64,
    top: f64,
    px: f32,
    color: [u8; 3],
) {
    if let Some(face) = gdi {
        face.draw(text, x, top, color, |px, py, rgb, cov| {
            canvas.blend(px, py, rgb, cov);
        });
        return;
    }
    let Some(font) = font else {
        return;
    };
    let metrics = font.horizontal_line_metrics(px);
    let ascent = metrics
        .map(|item| f64::from(item.ascent))
        .unwrap_or(f64::from(px));
    let baseline = top + ascent;
    let mut cursor = x;
    for ch in text.chars() {
        let (glyph, bitmap) = font.rasterize(ch, px);
        let left = cursor + f64::from(glyph.xmin);
        let glyph_top = baseline - f64::from(glyph.height as i32 + glyph.ymin);
        for row in 0..glyph.height {
            for col in 0..glyph.width {
                let cov = bitmap[row * glyph.width + col];
                canvas.blend(
                    left.round() as i32 + col as i32,
                    glyph_top.round() as i32 + row as i32,
                    color,
                    cov,
                );
            }
        }
        cursor += f64::from(glyph.advance_width);
    }
}

pub(super) fn join_title_rich(rich: &Element) -> String {
    let paras: Vec<&Element> = rich.children_by_local("p");
    if paras.is_empty() {
        return join_text(rich);
    }
    paras
        .into_iter()
        .map(join_title_paragraph)
        .collect::<Vec<_>>()
        .join("\n")
}

fn join_title_paragraph(p: &Element) -> String {
    let mut text = String::new();
    walk_title_text(p, &mut text);
    text
}

fn walk_title_text(el: &Element, text: &mut String) {
    if el.local_name() == "t" {
        text.push_str(&el.text_content());
        return;
    }
    if el.local_name() == "br" {
        text.push('\n');
        return;
    }
    for child in el.element_children() {
        walk_title_text(child, text);
    }
}

pub(super) fn title_max_width(canvas: &Canvas) -> f64 {
    let inset = 2 * canvas.plot_leading(INSET_TOP);
    f64::from((canvas.w as i32 - inset).max(1))
}

pub(super) fn wrap_title_lines(
    text: &str,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    max_width: f64,
) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        lines.extend(wrap_title_paragraph(para, font, gdi, px, max_width));
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn wrap_title_paragraph(
    para: &str,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    max_width: f64,
) -> Vec<String> {
    if text_width(font, gdi, para, px) <= max_width + 1e-6 {
        return vec![para.to_string()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for ch in para.chars() {
        let mut trial = current.clone();
        trial.push(ch);
        if !current.is_empty() && text_width(font, gdi, &trial, px) > max_width {
            if let Some(idx) = last_soft_break(&current) {
                let (left, right) = current.split_at(idx);
                if !left.is_empty() {
                    lines.push(left.to_string());
                }
                current = right.trim_start().to_string();
                current.push(ch);
            } else {
                lines.push(std::mem::take(&mut current));
                current.push(ch);
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

fn last_soft_break(s: &str) -> Option<usize> {
    let mut at = None;
    for (idx, ch) in s.char_indices() {
        if ch == ' ' {
            at = Some(idx);
        } else if ch == '-' && idx + ch.len_utf8() < s.len() {
            at = Some(idx + ch.len_utf8());
        }
    }
    at.filter(|&idx| idx > 0 && idx < s.len())
}

pub(super) fn title_lines_for(
    title: Option<&str>,
    font: Option<&Font>,
    face: Option<&super::super::chart_gdi::Face>,
    gdi: Option<&super::super::chart_gdi::Face>,
    title_px: f32,
    canvas: &Canvas,
) -> Vec<String> {
    let Some(text) = title else {
        return Vec::new();
    };
    wrap_title_lines(text, font, face.or(gdi), title_px, title_max_width(canvas))
}

fn title_em_and_advance(
    title_face: Option<&super::super::chart_gdi::Face>,
    font: Option<&Font>,
    label_px: f32,
) -> (i32, i32) {
    let band = title_face
        .map(|face| face.em_box().ceil() as i32)
        .unwrap_or_else(|| text_height(font, label_px).ceil() as i32);
    let advance = title_face
        .map(|face| face.line_height().ceil() as i32)
        .unwrap_or(band);
    (band, advance)
}

/// Single-line result is identical to the previous `title_top + 2 * (band + half)` rule.
pub(super) fn titled_plot_y(
    dpi: RenderDpi,
    host: ChartHost,
    title_face: Option<&super::super::chart_gdi::Face>,
    gdi: Option<&super::super::chart_gdi::Face>,
    font: Option<&Font>,
    label_px: f32,
    n_lines: usize,
) -> i32 {
    let title_top = dpi.scale_f(4.0);
    let (band, advance) = title_em_and_advance(title_face, font, label_px);
    let half = gdi
        .map(|face| face.line_height().ceil() as i32 / 2)
        .unwrap_or(0);
    let n = n_lines.max(1) as i32;
    let mut y = title_top as i32 + 2 * (band + half) + (n - 1) * advance;
    if matches!(host, ChartHost::Slide) {
        y += dpi.px96_to_px_native(TITLE_DROP as i32);
    }
    y
}

pub(super) fn pie_title_band(
    dpi: RenderDpi,
    title_face: Option<&super::super::chart_gdi::Face>,
    font: Option<&Font>,
    label_px: f32,
    n_lines: usize,
) -> f64 {
    if n_lines == 0 {
        return 0.0;
    }
    let em = title_face.map_or_else(|| text_height(font, label_px), |face| face.em_box());
    let advance = title_face.map_or(em, |face| face.line_height());
    em + dpi.pt_to_px_font(3.6 * 2.0 + 6.0) + (n_lines.saturating_sub(1) as f64) * advance
}

/// Slide-only close-enough axis titles. The value title is rotated 90°
/// (bottom to top) to the left of the tick labels; the category title sits
/// below the category labels. Placement is close-enough, not a unique
/// official inset or typography lock. Empty typography uses the same
/// label face as the ticks.
pub(super) fn draw_axis_titles(
    canvas: &mut Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    plot: &Rect,
    axis_x: i32,
    widest_tick: i32,
    category_y: i32,
    cat_title: Option<&str>,
    val_title: Option<&str>,
    labels_above: bool,
) {
    let em = text_height(font, label_px).max(gdi.map_or(0.0, |f| f.em_box()));
    let gap = f64::from(canvas.dpi.scale_px(TICK_GAP));
    if let Some(text) = val_title.filter(|s| !s.is_empty()) {
        if let Some(face) = gdi {
            let typo_w = face.width(text);
            let typo_h = face.em_box().max(1.0);
            // 90° escapement: AABB is em wide and typo_w tall, extending
            // right and up from the typographic origin (sheet_paint test).
            let aabb_w = typo_h;
            let aabb_h = typo_w;
            let tick_left = f64::from(axis_x)
                - f64::from(widest_tick)
                - f64::from(canvas.dpi.scale_px(TICK_GAP));
            let aabb_x = (tick_left - gap - aabb_w).max(0.0);
            let aabb_y = plot.y + (plot.h - aabb_h) / 2.0;
            let origin_x = aabb_x;
            let origin_y = aabb_y + aabb_h;
            face.draw_cells_rotated(text, origin_x, origin_y, 90.0, INK, |px, py, rgb, cov| {
                canvas.blend(px, py, rgb, cov);
            });
        } else {
            let w = text_width(font, gdi, text, label_px);
            let tick_left = f64::from(axis_x)
                - f64::from(widest_tick)
                - f64::from(canvas.dpi.scale_px(TICK_GAP));
            draw_text(
                canvas,
                font,
                gdi,
                text,
                (tick_left - gap - w).max(0.0),
                plot.y + (plot.h - em) / 2.0,
                label_px,
                INK,
            );
        }
    }
    if let Some(text) = cat_title.filter(|s| !s.is_empty()) {
        let h = text_height(font, label_px);
        let w = text_width(font, gdi, text, label_px);
        let label_gap = canvas.dpi.scale_f(10.0);
        let top = if labels_above {
            f64::from(category_y) - label_gap - h - gap - h
        } else {
            f64::from(category_y) + label_gap + h + gap
        };
        let x = plot.x + (plot.w - w) / 2.0;
        draw_text(canvas, font, gdi, text, x, top, label_px, INK);
    }
}

/// Slide-only close-enough axis titles on a clustered bar chart. The category
/// title is rotated 90° (bottom to top) to the left of the category labels.
/// The value title sits horizontally above a top value axis, or below a
/// bottom value axis. Not a unique official inset or typography lock.
pub(super) fn draw_bar_axis_titles(
    canvas: &mut Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    plot: &Rect,
    axis_x: i32,
    widest_cat: i32,
    axis_y: i32,
    val_axis_at_top: bool,
    cat_title: Option<&str>,
    val_title: Option<&str>,
) {
    let em = text_height(font, label_px).max(gdi.map_or(0.0, |f| f.em_box()));
    let gap = f64::from(canvas.dpi.scale_px(TICK_GAP));
    if let Some(text) = cat_title.filter(|s| !s.is_empty()) {
        if let Some(face) = gdi {
            let typo_w = face.width(text);
            let typo_h = face.em_box().max(1.0);
            let aabb_w = typo_h;
            let aabb_h = typo_w;
            let tick_left = f64::from(axis_x)
                - f64::from(widest_cat)
                - f64::from(canvas.dpi.scale_px(TICK_GAP));
            let aabb_x = (tick_left - gap - aabb_w).max(0.0);
            let aabb_y = plot.y + (plot.h - aabb_h) / 2.0;
            face.draw_cells_rotated(
                text,
                aabb_x,
                aabb_y + aabb_h,
                90.0,
                INK,
                |px, py, rgb, cov| {
                    canvas.blend(px, py, rgb, cov);
                },
            );
        } else {
            let w = text_width(font, gdi, text, label_px);
            let tick_left = f64::from(axis_x)
                - f64::from(widest_cat)
                - f64::from(canvas.dpi.scale_px(TICK_GAP));
            draw_text(
                canvas,
                font,
                gdi,
                text,
                (tick_left - gap - w).max(0.0),
                plot.y + (plot.h - em) / 2.0,
                label_px,
                INK,
            );
        }
    }
    if let Some(text) = val_title.filter(|s| !s.is_empty()) {
        let h = text_height(font, label_px);
        let w = text_width(font, gdi, text, label_px);
        let x = plot.x + (plot.w - w) / 2.0;
        let top = if val_axis_at_top {
            f64::from(axis_y) - canvas.dpi.scale_f(10.0) - h - gap - h
        } else {
            f64::from(axis_y) + canvas.dpi.scale_f(10.0) + h + gap
        };
        draw_text(canvas, font, gdi, text, x, top, label_px, INK);
    }
}

pub(super) fn draw_chart_title(
    canvas: &mut Canvas,
    font: Option<&Font>,
    face: Option<&super::super::chart_gdi::Face>,
    lines: &[String],
    title_px: f32,
    title_top: f64,
) {
    let drop = title_top + canvas.dpi.scale_f(TITLE_DROP);
    let advance = face.map_or_else(|| text_height(font, title_px), |f| f.line_height());
    for (i, line) in lines.iter().enumerate() {
        let width = text_width(font, face, line, title_px);
        let x = (f64::from(canvas.w) - width) / 2.0;
        draw_text(
            canvas,
            font,
            face,
            line,
            x,
            drop + i as f64 * advance,
            title_px,
            INK,
        );
    }
}
