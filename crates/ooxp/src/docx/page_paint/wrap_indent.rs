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

pub(super) fn math_seg_top(
    line: &MixedLine,
    layout: &super::super::math_paint::MathLayout,
    top_twip: i64,
) -> i64 {
    let text_like = line.segs.iter().any(|s| matches!(s, MixedSeg::Text { .. }));
    if text_like {
        // 与同行文字基线对齐：行顶 + (行高 - 公式高) 会把分母压到行底，改为按 ascent。
        let line_ascent = mixed_line_ascent(line);
        return top_twip.saturating_add(line_ascent.saturating_sub(layout.ascent_twip).max(0));
    }
    top_twip.saturating_add(line.height_twip.saturating_sub(layout.height_twip).max(0))
}

pub(super) fn line_has_stacking(line: &MixedLine) -> bool {
    line.segs
        .iter()
        .any(|s| matches!(s, MixedSeg::Math { .. } | MixedSeg::Ruby { .. }))
}

pub(super) fn ruby_seg_top(
    line: &MixedLine,
    layout: &super::super::ruby_paint::RubyLayout,
    top_twip: i64,
) -> i64 {
    if line.segs.iter().any(|s| matches!(s, MixedSeg::Text { .. })) {
        let line_ascent = mixed_line_ascent(line);
        return top_twip.saturating_add(line_ascent.saturating_sub(layout.ascent_twip).max(0));
    }
    top_twip.saturating_add(line.height_twip.saturating_sub(layout.height_twip).max(0))
}

pub(super) fn mixed_line_ascent(line: &MixedLine) -> i64 {
    mixed_segs_ascent(&line.segs)
}

pub(super) fn mixed_segs_ascent(segs: &[MixedSeg]) -> i64 {
    let mut ascent = 0i64;
    for seg in segs {
        match seg {
            MixedSeg::Math { layout, .. } => ascent = ascent.max(layout.ascent_twip),
            MixedSeg::Ruby { layout, .. } => ascent = ascent.max(layout.ascent_twip),
            MixedSeg::Text {
                sz,
                super_script,
                line_sz,
                vert_align,
                ..
            } => {
                let metric_sz = if *vert_align != VertAlign::Baseline {
                    *line_sz
                } else {
                    *sz
                };
                if let Ok(adv) = line_advance_twip(metric_sz) {
                    let a = if *super_script {
                        line_advance_twip(*sz).unwrap_or(adv)
                    } else {
                        (adv * 4) / 5
                    };
                    ascent = ascent.max(a);
                }
            }
            MixedSeg::Image { height_twip, .. } => ascent = ascent.max(*height_twip),
            MixedSeg::CommentStart { .. } | MixedSeg::CommentEnd { .. } => {}
            MixedSeg::CommentRef { .. } => {
                if let Ok(adv) = line_advance_twip(DEFAULT_SZ) {
                    ascent = ascent.max((adv * 4) / 5);
                }
            }
            MixedSeg::Control { height_twip, .. } => ascent = ascent.max(*height_twip),
            // Official (t584): separator-only lines keep default Calibri line box.
            MixedSeg::SepRule { .. } => {
                if let Ok(adv) = line_advance_twip(DEFAULT_SZ) {
                    ascent = ascent.max((adv * 4) / 5);
                }
            }
        }
    }
    ascent
}

pub(super) fn mixed_segs_below(segs: &[MixedSeg]) -> i64 {
    let mut below = 0i64;
    for seg in segs {
        match seg {
            MixedSeg::Math { layout, .. } => {
                below = below.max(layout.height_twip.saturating_sub(layout.ascent_twip))
            }
            MixedSeg::Ruby { layout, .. } => {
                below = below.max(layout.height_twip.saturating_sub(layout.ascent_twip))
            }
            MixedSeg::Text {
                sz,
                super_script,
                line_sz,
                vert_align,
                ..
            } => {
                let metric_sz = if *vert_align != VertAlign::Baseline {
                    *line_sz
                } else {
                    *sz
                };
                if let Ok(adv) = line_advance_twip(metric_sz) {
                    let a = if *super_script {
                        line_advance_twip(*sz).unwrap_or(adv)
                    } else {
                        (adv * 4) / 5
                    };
                    below = below.max(adv.saturating_sub(a));
                }
            }
            MixedSeg::Image { .. } => {}
            MixedSeg::CommentStart { .. } | MixedSeg::CommentEnd { .. } => {}
            MixedSeg::CommentRef { .. } => {
                if let Ok(adv) = line_advance_twip(DEFAULT_SZ) {
                    let a = (adv * 4) / 5;
                    below = below.max(adv.saturating_sub(a));
                }
            }
            MixedSeg::Control { .. } => {}
            MixedSeg::SepRule { .. } => {
                if let Ok(adv) = line_advance_twip(DEFAULT_SZ) {
                    let a = (adv * 4) / 5;
                    below = below.max(adv.saturating_sub(a));
                }
            }
        }
    }
    below
}

pub(super) fn recompute_mixed_height(segs: &[MixedSeg], fallback: i64) -> i64 {
    if !segs
        .iter()
        .any(|s| matches!(s, MixedSeg::Math { .. } | MixedSeg::Ruby { .. }))
    {
        return fallback.max(1);
    }
    mixed_segs_ascent(segs)
        .saturating_add(mixed_segs_below(segs))
        .max(1)
}

pub(super) fn wrap_text_lines(
    text: &str,
    sz: u32,
    body_w_twip: i64,
    dpi: RenderDpi,
    fonts: &RunFonts,
    bold: bool,
    italic: bool,
    word_wrap_off: bool,
) -> Result<Vec<String>, Error> {
    if text.contains('\n') {
        let mut out = Vec::new();
        for seg in text.split('\n') {
            out.extend(wrap_text_lines(
                seg,
                sz,
                body_w_twip,
                dpi,
                fonts,
                bold,
                italic,
                word_wrap_off,
            )?);
        }
        return Ok(out);
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let max_w = f64::from(twip_px_unclamped(body_w_twip, dpi)?);
    if typo_width_mixed(text, &ascii, east.as_ref())
        + autospace_extra_px(text, sz, dpi, AutoSpace::default())
        <= max_w
    {
        return Ok(vec![text.to_string()]);
    }
    // ASCII 空格贪心：断在最后一个仍放得下的空格；断点空格留在上行（与 Word 16.0 一致）。
    // 东亚文字在没有空格时按字断开。不 collapse 多空格。
    let mut lines: Vec<String> = Vec::new();
    let mut start = 0usize;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut last_space: Option<usize> = None;
    while i < chars.len() {
        if chars[i] == ' ' {
            last_space = Some(i);
        }
        let end = i + 1;
        let candidate: String = chars[start..end].iter().collect();
        if typo_width_mixed(&candidate, &ascii, east.as_ref())
            + autospace_extra_px(&candidate, sz, dpi, AutoSpace::default())
            <= max_w
        {
            i += 1;
            continue;
        }
        // Official mixed CJK/Latin (web-sample tip / §7): when the overflow sits
        // on an East-Asian boundary, break there. Preferring a much earlier
        // ASCII last_space (e.g. the space before 「90°」) pulls the wrap point
        // back across the whole CJK run and mismatches Word. Same rule as
        // fit_text_chunk (feaa76dc).
        if i > start && (is_east_asia_char(chars[i]) || is_east_asia_char(chars[i - 1])) {
            let line: String = chars[start..i].iter().collect();
            lines.push(line);
            start = i;
            last_space = None;
            continue;
        }
        // Official typo: wordWrap=off breaks at the line extent, mid-word, and
        // does not hyphenate. A single Latin word wider than the line also
        // breaks at the last fitting character whether wordWrap is on or off
        // (official 150 X's default/on/off are pixel-identical).
        if word_wrap_off || last_space.filter(|&sp| sp >= start).is_none() {
            if i > start {
                let line: String = chars[start..i].iter().collect();
                lines.push(line);
                start = i;
                last_space = None;
                continue;
            }
            return Err(unsupported());
        }
        if let Some(sp) = last_space.filter(|&sp| sp >= start) {
            let line: String = chars[start..=sp].iter().collect();
            if line.trim().is_empty() {
                return Err(unsupported());
            }
            lines.push(line);
            start = sp + 1;
            last_space = None;
            i = start;
            continue;
        }
        return Err(unsupported());
    }
    if start < chars.len() {
        lines.push(chars[start..].iter().collect());
    }
    if lines.is_empty() {
        return Err(unsupported());
    }
    Ok(lines)
}

pub(super) fn wrap_text_lines_var(
    text: &str,
    sz: u32,
    first_w: i64,
    rest_w: i64,
    dpi: RenderDpi,
    fonts: &RunFonts,
    bold: bool,
    italic: bool,
    word_wrap_off: bool,
) -> Result<Vec<String>, Error> {
    if text.contains('\n') {
        let mut out = Vec::new();
        let mut use_first = true;
        for seg in text.split('\n') {
            if use_first {
                out.extend(wrap_text_lines_var(
                    seg,
                    sz,
                    first_w,
                    rest_w,
                    dpi,
                    fonts,
                    bold,
                    italic,
                    word_wrap_off,
                )?);
                use_first = false;
            } else {
                // Official: typo lines after w:br use the rest box (same as wrap).
                out.extend(wrap_text_lines(
                    seg,
                    sz,
                    rest_w,
                    dpi,
                    fonts,
                    bold,
                    italic,
                    word_wrap_off,
                )?);
            }
        }
        return Ok(out);
    }
    if first_w == rest_w {
        return wrap_text_lines(text, sz, first_w, dpi, fonts, bold, italic, word_wrap_off);
    }
    let first_rows = wrap_text_lines(text, sz, first_w, dpi, fonts, bold, italic, word_wrap_off)?;
    let first_line = first_rows[0].clone();
    if first_rows.len() == 1 {
        return Ok(first_rows);
    }
    let rest = &text[first_line.len()..];
    if rest.is_empty() {
        return Ok(vec![first_line]);
    }
    let mut rest_rows = wrap_text_lines(rest, sz, rest_w, dpi, fonts, bold, italic, word_wrap_off)?;
    let mut out = vec![first_line];
    out.append(&mut rest_rows);
    Ok(out)
}

/// Official packing: first typo line starts at origin+left+first_delta
/// (firstLine positive, hanging negative; may enter the left page margin
/// but must stay non-negative). Later lines start at origin+left. The
/// content right edge is origin+width-right.
pub(super) fn indent_boxes(
    origin_left: i64,
    origin_width: i64,
    left: i64,
    first_delta: i64,
    right: i64,
) -> Result<(i64, i64, i64, i64), Error> {
    if right < 0 {
        return Err(unsupported());
    }
    let rest_left = origin_left.saturating_add(left);
    let first_left = rest_left.saturating_add(first_delta);
    if first_left < 0 || rest_left < 0 {
        return Err(unsupported());
    }
    let content_right = origin_left
        .saturating_add(origin_width)
        .saturating_sub(right);
    let first_w = content_right.saturating_sub(first_left);
    let rest_w = content_right.saturating_sub(rest_left);
    if first_w <= 0 || rest_w <= 0 {
        return Err(unsupported());
    }
    Ok((first_left, rest_left, first_w, rest_w))
}

pub(super) fn indent_boxes_of(
    line: &PendingText,
    origin_left: i64,
    origin_width: i64,
) -> Result<(i64, i64, i64, i64), Error> {
    indent_boxes_of_on_page(line, origin_left, origin_width, 0)
}

pub(super) fn indent_boxes_of_on_page(
    line: &PendingText,
    origin_left: i64,
    origin_width: i64,
    page_index: usize,
) -> Result<(i64, i64, i64, i64), Error> {
    // Official ExportAsFixedFormat: mirrorIndents on even pages swaps left and
    // right only; firstLine/hanging stay. Odd pages keep the written indents.
    let (indent_left, indent_right) = if line.mirror_indents && page_index % 2 == 1 {
        (line.indent_right, line.indent_twip)
    } else {
        (line.indent_twip, line.indent_right)
    };
    if line.bidi {
        // Official typo: w:ind left/start on a bidi paragraph is start indent
        // (physical right). firstLine/hanging/right indent were not measured.
        if line.indent_first_delta != 0 || indent_right != 0 {
            return Err(unsupported());
        }
        indent_boxes(origin_left, origin_width, 0, 0, indent_left.max(0))
    } else {
        indent_boxes(
            origin_left,
            origin_width,
            indent_left,
            line.indent_first_delta,
            indent_right,
        )
    }
}

pub(super) fn resolve_bidi_jc(jc: Option<AlignPara>, bidi: bool) -> Option<AlignPara> {
    if !bidi {
        return jc;
    }
    match jc {
        None | Some(AlignPara::Left) => Some(AlignPara::Right),
        Some(AlignPara::Right) => Some(AlignPara::Left),
        other => other,
    }
}

pub(super) fn bidi_text_allowed(text: &str) -> bool {
    // Official typo was measured on a short unwrapped Latin Hello.
    !text.is_empty() && text.chars().all(|ch| ch.is_ascii_alphabetic())
}

pub(super) fn reject_unmeasured_bidi(line: &PendingText) -> Result<(), Error> {
    if !line.bidi {
        return Ok(());
    }
    if !bidi_text_allowed(&line.text)
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.frame.is_some()
        || line.pbdr.is_some()
        || line.list_marker.is_some()
        // Official (t580): bidi + rtl (cs_on Times) on short Latin Hello packs
        // to the RTL start edge in the cs face — same as bidi alone but Times.
        // || line.fonts.cs_on  // unlocked when driven by rPr rtl
        || line.word_wrap_off
        || line.shd_fill.is_some()
        || line.highlight.is_some()
        || line.em != EmKind::None
        || line.outline
        || line.text.contains('\t')
        || line.text.contains('\n')
        || line.text.contains('\u{0c}')
        || line.text.contains('\u{0e}')
        || matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute))
    {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn reject_bidi_wrap(line: &PendingText, rows: &[String]) -> Result<(), Error> {
    if line.bidi && rows.len() != 1 {
        return Err(unsupported());
    }
    Ok(())
}

#[derive(Clone)]
pub(super) struct ListMarker {
    pub(super) text: String,
    pub(super) fonts: RunFonts,
    pub(super) hanging_twip: i64,
}

pub(super) struct NumberingState {
    pub(super) doc: Option<xml::Document>,
    pub(super) next: HashMap<u32, u32>,
}

impl NumberingState {
    pub(super) fn load(pkg: &Package, doc_part: &str) -> Result<Self, Error> {
        Ok(Self {
            doc: numbering::load_part(pkg, doc_part)?,
            next: HashMap::new(),
        })
    }

    pub(super) fn take_level(
        &mut self,
        num_id: u32,
        ilvl: u32,
    ) -> Result<numbering::PaintLevel, Error> {
        let root = self.doc.as_ref().map(|d| &d.root).ok_or_else(unsupported)?;
        let level = numbering::paint_level(root, num_id, ilvl).ok_or_else(unsupported)?;
        if level.has_lvl_override || level.has_extra {
            return Err(unsupported());
        }
        if ilvl != 0 {
            // Outline / deeper levels were not official-exported in this batch.
            return Err(unsupported());
        }
        match level.num_fmt.as_str() {
            "bullet" | "decimal" => {}
            _ => return Err(unsupported()),
        }
        match level.lvl_jc.as_str() {
            "" | "left" => {}
            _ => return Err(unsupported()),
        }
        if level.left_twip < 0 || level.hanging_twip < 0 {
            return Err(unsupported());
        }
        Ok(level)
    }
}

pub(super) fn format_list_marker(num_fmt: &str, lvl_text: &str, n: u32) -> Result<String, Error> {
    match num_fmt {
        "bullet" => {
            // Official Export of the library's ilvl=0 bullet (lvlText U+F0B7,
            // Symbol) paints U+2022; soft fonts resolve Segoe UI Symbol for that glyph.
            if lvl_text == "\u{F0B7}" {
                Ok("\u{2022}".to_string())
            } else {
                Err(unsupported())
            }
        }
        "decimal" => {
            if lvl_text.contains("%2") || !lvl_text.contains("%1") {
                return Err(unsupported());
            }
            Ok(lvl_text.replace("%1", &n.to_string()))
        }
        _ => Err(unsupported()),
    }
}

pub(super) fn apply_list_pack(
    numbering: &mut NumberingState,
    num_id: u32,
    ilvl: u32,
    indent: &mut i64,
    flow: &ParaFlow,
    body_fonts: &RunFonts,
) -> Result<ListMarker, Error> {
    if *indent != 0 || flow.indent_first_delta != 0 || flow.indent_right != 0 {
        // Merging a para w:ind with the numbering level indent was not measured.
        return Err(unsupported());
    }
    let level = numbering.take_level(num_id, ilvl)?;
    let n = *numbering.next.entry(num_id).or_insert(level.start);
    numbering.next.insert(num_id, n.saturating_add(1));
    let text = format_list_marker(&level.num_fmt, &level.lvl_text, n)?;
    // Official Export of ilvl=0 bullet (lvlText U+F0B7, Symbol) paints U+2022
    // with Segoe UI Symbol (SymbolMT face name does not resolve to symbol.ttf here). Keeping Symbol+U+2022 yields
    // .notdef hollow squares; Segoe UI Symbol has U+2022 round bullets.
    let fonts = if level.num_fmt == "bullet" && level.lvl_text == "\u{F0B7}" {
        RunFonts {
            ascii: "Segoe UI Symbol".into(),
            east_asia: body_fonts.east_asia.clone(),
            cs: String::new(),
            cs_on: false,
            sz: body_fonts.sz,
        }
    } else if let Some(name) = level.marker_ascii_font {
        RunFonts {
            ascii: name,
            east_asia: body_fonts.east_asia.clone(),
            cs: String::new(),
            cs_on: false,
            sz: body_fonts.sz,
        }
    } else {
        body_fonts.clone()
    };
    *indent = level.left_twip;
    Ok(ListMarker {
        text,
        fonts,
        hanging_twip: level.hanging_twip,
    })
}

pub(super) fn place_list_marker(
    page: &mut Page,
    line: &PendingText,
    typo_left: i64,
    y: i64,
    content_w: i64,
) -> Result<(), Error> {
    let Some(marker) = line.list_marker.as_ref() else {
        return Ok(());
    };
    let left_twip = typo_left.saturating_sub(marker.hanging_twip);
    if left_twip < 0 {
        return Err(unsupported());
    }
    page.texts.push(TextLine {
        text: marker.text.clone(),
        sz: line.sz,
        left_twip,
        paint_origin_x: -1.0,
        top_twip: y,
        body_w_twip: content_w,
        fonts: marker.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        super_script: false,
        vert_align: VertAlign::Baseline,
        body_sz: line.sz,
        char_spacing_twip: 0,
        pair_kern: false,
        w_scale_pct: 100,
        underline: UnderlineKind::None,
        underline_color: None,
        strike: StrikeKind::None,

        outline: false,
        outline_width_pt: 0.14,
        outline_color: [0, 0, 0],
        outline_fill_under: false,
        outline_algn_inset: false,
        outline_cmpd_dbl: false,

        emboss: false,

        imprint: false,
        shadow: false,
        justify: JustifyPaint::None,
        justify_gap_twip: 0,
        justify_rem: 0,
        auto_space: AutoSpace::default(),
    });
    Ok(())
}

/// Official body/cell packing: each typo line is left/center/right
/// aligned independently inside its content box.
pub(super) fn align_text_left(
    base_left: i64,
    content_w: i64,
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    jc: Option<AlignPara>,
) -> Result<i64, Error> {
    match jc.unwrap_or(AlignPara::Left) {
        AlignPara::Left | AlignPara::Both | AlignPara::Distribute => Ok(base_left),
        AlignPara::Center | AlignPara::Right => {
            let text_w = typo_width_twip(text, sz, fonts, dpi, bold, italic)?;
            let extra = content_w.saturating_sub(text_w).max(0);
            Ok(match jc.unwrap_or(AlignPara::Left) {
                AlignPara::Center => base_left.saturating_add(extra / 2),
                AlignPara::Right => base_left.saturating_add(extra),
                AlignPara::Left | AlignPara::Both | AlignPara::Distribute => base_left,
            })
        }
    }
}

pub(super) fn typo_width_mixed(text: &str, ascii: &Face, east: Option<&Face>) -> f64 {
    text.chars()
        .map(|ch| face_for_char(ch, ascii, east).typo_width(&ch.to_string()))
        .sum()
}

pub(super) fn face_for_char<'a>(ch: char, ascii: &'a Face, east: Option<&'a Face>) -> &'a Face {
    if is_east_asia_char(ch) {
        east.unwrap_or(ascii)
    } else {
        ascii
    }
}

pub(super) fn open_run_face(
    sz: u32,
    dpi: RenderDpi,
    name: &str,
    bold: bool,
    italic: bool,
) -> Result<Face, Error> {
    reject_theme_font(name)?;
    let pt = (sz as f32) / 2.0;
    let px = dpi.pt_to_px_font(f64::from(pt)) as f32;
    if italic {
        Face::open_cell_dpi(px, bold, true, name, dpi.get()).ok_or_else(unsupported)
    } else {
        Face::open_named(px, bold, name).ok_or_else(unsupported)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum TextAlign {
    #[default]
    None,
    Center,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RunBorderKind {
    /// Official w:bdr val=single|thick (solid RuleBlit).
    Solid,
    /// Official val=dashed: on=3*sz_twip, off=sz_twip (measured vs line width).
    Dashed,
    /// Official val=dotted: on=sz_twip, off=sz_twip (measured vs line width).
    Dotted,
    /// Official val=dotDash: (3th/th), (th/th) measured vs line width.
    DotDash,
    /// Official val=dotDotDash: (3th/th), (th/th), (th/th) measured vs line width.
    DotDotDash,
    /// Official val=dashSmallGap: on=4*sz_twip, off=sz_twip (measured vs line width).
    DashSmallGap,
    /// Official val=double: outer pad=space+3*sz; two concentric solid strokes
    /// of thickness sz with gap=sz (measured vs single outer and 288dpi dual-band).
    Double,
    /// Official val=triple: outer pad=space+5*sz; three concentric solid strokes
    /// of thickness sz with gap=sz (measured vs single outer dW≈8*sz and 288dpi
    /// triple-band).
    Triple,
    /// Official val=thinThickSmallGap: pad=space+sz+30; outer thick=sz, gap=15,
    /// inner thin=15 (twip; measured vs single extra_pad=30 and 288dpi bands).
    ThinThickSmallGap,
    /// Official val=thickThinSmallGap: pad=space+sz+30; outer thin=15, gap=15,
    /// inner thick=sz (twip; measured).
    ThickThinSmallGap,
    /// Official val=thinThickThinSmallGap: pad=space+sz+60; thin=15, gap=15,
    /// thick=sz, gap=15, thin=15 (twip; measured extra_pad=60).
    ThinThickThinSmallGap,
    /// Official val=thinThickMediumGap: pad=space+2*sz; outer thick=sz, gap=sz/2,
    /// inner thin=sz/2 (twip; measured extra_pad=sz vs single @96dpi A4 / 288dpi bands).
    ThinThickMediumGap,
    /// Official val=thickThinMediumGap: pad=space+2*sz; outer thin=sz/2, gap=sz/2,
    /// inner thick=sz (twip; measured).
    ThickThinMediumGap,
    /// Official val=thinThickThinMediumGap: pad=space+3*sz; thin=sz/2, gap=sz/2,
    /// thick=sz, gap=sz/2, thin=sz/2 (twip; measured extra_pad=2*sz).
    ThinThickThinMediumGap,
    /// Official val=thinThickLargeGap: pad=space+sz+45; outer thick=30, gap=sz,
    /// inner thin=15 (twip; measured vs single extra_pad=45 and 288dpi bands).
    /// Unlike Small/Medium, w:sz sets the gap, not the thick stroke.
    ThinThickLargeGap,
    /// Official val=thickThinLargeGap: pad=space+sz+45; outer thin=15, gap=sz,
    /// inner thick=30 (twip; measured).
    ThickThinLargeGap,
    /// Official val=thinThickThinLargeGap: pad=space+2*sz+60; thin=15, gap=sz,
    /// thick=30, gap=sz, thin=15 (twip; measured extra_pad=60+sz).
    ThinThickThinLargeGap,
    /// Official val=threeDEmboss (t576): pad=space+sz+2*max(15,sz/2); three
    /// bands outer/mid/inner with mid=sz, outer=max(15,sz/2). Black/auto shades
    /// 192/96/0; highlight on top+left outer, shadow on bottom+right outer.
    ThreeDEmboss,
    /// Official val=threeDEngrave (t576): same pad/bands as emboss with highlight
    /// and shadow swapped.
    ThreeDEngrave,
    /// Official (t594): run bdr val=none with space>0 — no stroke; typo origin
    /// shifts +(space,space) twip (plain Hello shifted by space_pt*4/3 px @96
    /// is 0-px for space 3/6/12/15). sz/color ignored.
    NonePad,
    /// Official ExportAsFixedFormat (t599): val=wave — border-art diagonal
    /// stamps (PDF soft-mask tiles). Pad/period locked for measured slots.
    Wave,
    /// Official val=doubleWave — dual-row border-art diagonals (t599).
    DoubleWave,
    /// Official val=dashDotStroked — border-art dash-dot stamps (t599).
    DashDotStroked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RunBorder {
    /// Official w:bdr color; auto is black.
    pub(super) color: [u8; 3],
    /// Official w:bdr space in twip (points * 20).
    pub(super) space_twip: i64,
    /// Official w:bdr sz in twip (eighths-of-a-point * 20 / 8).
    pub(super) sz_twip: i64,
    /// Official w:bdr val family (solid / dashed / dotted).
    pub(super) kind: RunBorderKind,
    /// Official w:bdr shadow=1|true|on (t577): solid family only. Main box and
    /// typo shift +(sz,sz); black L-strip of thickness sz on right+bottom.
    pub(super) shadow: bool,
}

/// Official mid-run ptab (t554): splits prefix|suffix inside PendingText.text.
/// Private-use mark so push_resolved_text control checks stay clean.
pub(super) const PTAB_MID_MARK: char = '\u{E000}';

#[derive(Clone)]
pub(super) struct PendingText {
    pub(super) text: String,
    pub(super) sz: u32,
    pub(super) super_script: bool,
    pub(super) indent_twip: i64,
    pub(super) before_twip: i64,
    pub(super) after_twip: i64,
    pub(super) fonts: RunFonts,
    pub(super) line: LineSpacing,
    pub(super) page_break_before: bool,
    pub(super) keep_next: bool,
    pub(super) keep_lines: bool,
    pub(super) widow_control: bool,
    pub(super) color: [u8; 3],
    pub(super) color_set: bool,
    pub(super) bold: bool,
    pub(super) bold_set: bool,
    pub(super) italic: bool,
    pub(super) italic_set: bool,
    pub(super) sz_set: bool,
    pub(super) fonts_set: bool,
    pub(super) jc: Option<AlignPara>,
    /// Official typo: w:bidi on packs a short unwrapped Latin run to the RTL start edge.
    pub(super) bidi: bool,
    pub(super) mirror_indents: bool,
    pub(super) indent_first_delta: i64,
    pub(super) indent_right: i64,
    pub(super) shd_fill: Option<ShdPaint>,
    pub(super) pbdr: Option<ParaBorders>,
    pub(super) tab_stop_twip: i64,
    /// Official mid-run ptab center|right (t554). Leader fill uses ptab_leader.
    pub(super) mid_ptab_jc: Option<AlignPara>,
    /// Official ptab leader (t573): none skips fill; else natural-advance glyphs.
    pub(super) ptab_leader: super::story_build::PtabLeader,
    pub(super) char_spacing_twip: i64,
    /// Official w:kern in 1..=sz: GetKerningPairs pair advances.
    pub(super) pair_kern: bool,
    /// Official w:fitText val>0 twips: equal inter-char gaps fill this width.
    /// None / Some(0) ≡ omitted. Compress (natural > val) stays NI at place.
    pub(super) fit_text_twip: Option<i64>,
    pub(super) has_no_break_hyphen: bool,
    pub(super) has_soft_hyphen: bool,
    pub(super) vert_align: VertAlign,
    pub(super) w_scale_pct: u32,
    pub(super) highlight: Option<ShdPaint>,
    pub(super) underline: UnderlineKind,
    pub(super) underline_color: Option<[u8; 3]>,
    pub(super) strike: StrikeKind,
    pub(super) em: EmKind,
    pub(super) outline: bool,
    pub(super) outline_width_pt: f64,
    pub(super) outline_color: [u8; 3],
    pub(super) outline_fill_under: bool,
    pub(super) outline_algn_inset: bool,
    pub(super) outline_cmpd_dbl: bool,
    pub(super) emboss: bool,
    pub(super) imprint: bool,
    pub(super) shadow: bool,
    /// Official w:tabs val=bar positions (twips from left margin).
    pub(super) bar_tabs_twip: Vec<i64>,
    /// Official w:tabs left|center|right|decimal|num @pos (t580).
    pub(super) custom_tabs: Vec<CustomTab>,
    /// Official w:bdr (non-nil). Outer box = typo box inflated by 2*(space+sz),
    /// top-left anchored at the typo origin (measured).
    pub(super) run_bdr: Option<RunBorder>,
    pub(super) frame: Option<ParaFrame>,
    pub(super) word_wrap_off: bool,
    pub(super) auto_space: AutoSpace,
    pub(super) contextual_spacing: bool,
    /// Official typo of textAlignment on this line. None is omitted or a no-op.
    pub(super) text_align: TextAlign,
    pub(super) para_style: Option<String>,
    pub(super) list_marker: Option<ListMarker>,
    /// Official: a trailing type=column in a later run may use that
    /// break run's typo size (default 11 pt when the run has no rPr),
    /// not the preceding run's size, for the reserved typo line.
    pub(super) trailing_column_empty_adv: Option<i64>,
    /// Official eastAsianLayout vert=1: +90 escapement (t601).
    pub(super) ea_vert: bool,
    /// Official eastAsianLayout combine=1: paint at sz/2 (t601).
    pub(super) ea_combine: bool,
    /// 合字括号：0 无，1 round，2 square，3 angle，4 curly。
    pub(super) ea_combine_brackets: u8,
    /// Official in-run permStart/permEnd: light gray brackets (t496).
    pub(super) perm_brackets: bool,
}

/// OOXML `w:spacing/@w:line` + `@w:lineRule`。缺省 `auto/240` 与历史单倍行距相同。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LineSpacing {
    Auto { two_hundred_fortieths: u32 },
    Exact(i64),
    AtLeast(i64),
}

impl Default for LineSpacing {
    fn default() -> Self {
        Self::Auto {
            two_hundred_fortieths: 240,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ParaFlow {
    pub(super) before: i64,
    pub(super) after: i64,
    pub(super) line: LineSpacing,
    pub(super) empty_line_units: Option<i64>,
    pub(super) page_break_before: bool,
    pub(super) keep_next: bool,
    pub(super) keep_lines: bool,
    pub(super) widow_control: bool,
    pub(super) jc: Option<AlignPara>,
    /// Official typo: w:bidi on a short unwrapped Latin body para packs to the RTL start edge.
    pub(super) bidi: bool,
    /// Official typo: short unwrapped left Hello — odd pages are typo-identical
    /// to the same left/right/firstLine without mirrorIndents; even pages swap
    /// left <-> right and keep firstLine.
    pub(super) mirror_indents: bool,
    /// firstLine (positive) or -hanging. First typo line starts at left + this delta.
    pub(super) indent_first_delta: i64,
    pub(super) indent_right: i64,
    /// Official short unwrapped 11 pt Latin Hello is pixel-identical with these on or off.
    pub(super) word_wrap_off: bool,
    pub(super) auto_space: AutoSpace,
    pub(super) ea_punct_present: bool,
    pub(super) contextual_spacing: bool,
    pub(super) adjust_right_ind: bool,
    /// Official typo: textAlignment auto/baseline are no-ops.
    /// center/top/bottom are no-ops on auto/240, auto/480, and atLeast/480;
    /// on exact line spacing they shift the typo baseline (default 11 pt).
    pub(super) text_align: TextAlign,
    /// textDirection tbRl. Official short unwrapped Latin Hello was a no-op.
    pub(super) text_dir_tbrl: bool,
    /// Paragraph shd val=clear with an RGB fill, painted on typo line boxes.
    pub(super) shd_fill: Option<ShdPaint>,
    /// Non-nil val=single pBdr on top/left/bottom/right. None is omitted or all-nil.
    pub(super) pbdr: Option<ParaBorders>,
    /// Positioned `w:framePr` wrap. None is omitted or dropCap=none only (a no-op).
    pub(super) frame: Option<ParaFrame>,
    /// numId from numPr; 0 means unbind. None means no numbering.
    pub(super) num_id: Option<u32>,
    pub(super) ilvl: u32,
    /// Official w:tabs val=bar @pos (twips). Drawn as 0.14pt black vertical rules.
    pub(super) bar_tabs_twip: Vec<i64>,
    /// Official w:tabs left|center|right|decimal|num @pos (t580).
    pub(super) custom_tabs: Vec<CustomTab>,
}

impl Default for ParaFlow {
    fn default() -> Self {
        Self {
            before: 0,
            after: 0,
            line: LineSpacing::default(),
            empty_line_units: None,
            page_break_before: false,
            keep_next: false,
            keep_lines: false,
            widow_control: true,
            jc: None,
            bidi: false,
            mirror_indents: false,
            indent_first_delta: 0,
            indent_right: 0,
            word_wrap_off: false,
            auto_space: AutoSpace::default(),
            ea_punct_present: false,
            contextual_spacing: false,
            adjust_right_ind: false,
            text_align: TextAlign::None,
            text_dir_tbrl: false,
            shd_fill: None,
            pbdr: None,
            frame: None,
            num_id: None,
            ilvl: 0,
            bar_tabs_twip: Vec::new(),
            custom_tabs: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub(super) enum StoryPara {
    Empty(ParaFlow),
    Text(PendingText),
    Image(PendingImage),
    Mixed(PendingMixed),
    Table(PendingTable),
}

pub(super) struct StoryItem {
    pub(super) para: StoryPara,
    pub(super) floats: Vec<PendingFloat>,
    pub(super) bookmark_names: Vec<String>,
    pub(super) bookmark_texts: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FloatWrap {
    Square,
    TopAndBottom,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WrapSide {
    Both,
    Left,
    Right,
    Largest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HFrom {
    Page,
    Margin,
    Character,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum VFrom {
    Page,
    Margin,
    Paragraph,
    Line,
}

#[derive(Clone, Copy)]
pub(super) enum FloatPrecede {
    Simple {
        full_twip: i64,
        origin_twip: i64,
        line_sz: u32,
    },
    Complex,
}

/// Official typo: when precede typo wraps in the body width, the character
/// origin is the last-character typo origin of that first-pass wrap. The
/// float is then placed at that point; text wrap around the float does not
/// move the origin. Mixed fonts/sizes are unmeasured.
pub(super) struct FloatPrecedeWrap {
    pub(super) text: String,
    pub(super) sz: u32,
    pub(super) fonts: RunFonts,
    pub(super) bold: bool,
    pub(super) italic: bool,
}

pub(super) enum FloatPosH {
    Offset { from: HFrom, emu: i64 },
    Align { from: HFrom, align: AlignH },
}

pub(super) enum FloatPosV {
    Offset { from: VFrom, emu: i64 },
    Align { from: VFrom, align: AlignV },
}

pub(super) enum AlignH {
    Left,
    Center,
    Right,
}

pub(super) enum AlignV {
    Top,
    Center,
    Bottom,
}

pub(super) struct PendingFloat {
    pub(super) cx_emu: i64,
    pub(super) cy_emu: i64,
    pub(super) width_px: u32,
    pub(super) height_px: u32,
    pub(super) rgba: Vec<u8>,
    pub(super) wrap: FloatWrap,
    pub(super) side: WrapSide,
    pub(super) dist_t: i64,
    pub(super) dist_b: i64,
    pub(super) dist_l: i64,
    pub(super) dist_r: i64,
    pub(super) behind: bool,
    pub(super) watermark: bool,
    pub(super) layout_in_cell: bool,
    pub(super) pos_h: FloatPosH,
    pub(super) pos_v: FloatPosV,
    pub(super) precede: FloatPrecede,
    /// Same-style precede typo used to wrap the character origin when it
    /// does not fit on one line. Mixed-style precede stays None and NI.
    pub(super) precede_wrap: Option<FloatPrecedeWrap>,
    /// Page or column breaks in the same paragraph that precede this anchor.
    pub(super) breaks_before: u32,
    /// 0..=21600 wrapPolygon vertices, or None for a rectangular square wrap.
    pub(super) polygon: Option<Vec<(i64, i64)>>,
}

pub(super) struct WrapBox {
    pub(super) page: usize,
    pub(super) left: i64,
    pub(super) top: i64,
    pub(super) right: i64,
    pub(super) bottom: i64,
    pub(super) dist_t: i64,
    pub(super) dist_b: i64,
    pub(super) dist_l: i64,
    pub(super) dist_r: i64,
    pub(super) mode: FloatWrap,
    pub(super) side: WrapSide,
    pub(super) polygon: Option<Vec<(i64, i64)>>,
}

pub(super) enum DrawnPic {
    Inline {
        cx_emu: i64,
        cy_emu: i64,
        width_px: u32,
        height_px: u32,
        rgba: Vec<u8>,
    },
    Float(PendingFloat),
}

#[derive(Clone)]
pub(super) enum InlinePart {
    Text {
        text: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        color_set: bool,
        bold: bool,
        bold_set: bool,
        italic: bool,
        italic_set: bool,
        sz_set: bool,
        fonts_set: bool,
        super_script: bool,
        line_sz: u32,
        char_spacing_twip: i64,
        /// Official w:kern in 1..=sz: GetKerningPairs pair advances.
        pair_kern: bool,
        /// Official w:fitText val>0 twips; None ≡ omitted.
        fit_text_twip: Option<i64>,
        has_no_break_hyphen: bool,
        has_soft_hyphen: bool,
        vert_align: VertAlign,
        w_scale_pct: u32,
        highlight: Option<ShdPaint>,
        underline: UnderlineKind,
        underline_color: Option<[u8; 3]>,
        strike: StrikeKind,
        em: EmKind,
        outline: bool,
        outline_width_pt: f64,
        outline_color: [u8; 3],
        outline_fill_under: bool,
        outline_algn_inset: bool,
        outline_cmpd_dbl: bool,
        emboss: bool,
        imprint: bool,
        shadow: bool,
        run_bdr: Option<RunBorder>,
        ea_vert: bool,
        ea_combine: bool,
        ea_combine_brackets: u8,
        /// Official in-run permStart/permEnd: light gray brackets (t496).
        perm_brackets: bool,
    },
    NoteRef {
        kind: super::super::para::NoteKind,
        id: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        color_set: bool,
        bold: bool,
        bold_set: bool,
        italic: bool,
        italic_set: bool,
        sz_set: bool,
        fonts_set: bool,
    },
    Field {
        instr: String,
        cached: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        color_set: bool,
        bold: bool,
        bold_set: bool,
        italic: bool,
        italic_set: bool,
        sz_set: bool,
        fonts_set: bool,
    },
    Image {
        cx_emu: i64,
        cy_emu: i64,
        width_px: u32,
        height_px: u32,
        rgba: Vec<u8>,
    },
    Math {
        nodes: Vec<super::super::math_expr::MathNode>,
        display: bool,
        jc: Option<AlignPara>,
        sz: u32,
    },
    Ruby {
        spec: super::super::ruby_paint::RubySpec,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
    CommentStart {
        id: String,
    },
    CommentEnd {
        id: String,
    },
    CommentRef {
        id: String,
    },
    Control {
        text: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
    /// Official body `w:separator` / `w:continuationSeparator` (t584):
    /// inline black rule. separator width = SEP_WIDTH_TWIP (2880);
    /// continuationSeparator width = remaining content width on the line.
    SepRule {
        continuation: bool,
    },
}

#[derive(Clone)]
pub(super) struct PendingMixed {
    pub(super) parts: Vec<InlinePart>,
    pub(super) indent_twip: i64,
    pub(super) before_twip: i64,
    pub(super) after_twip: i64,
    pub(super) line: LineSpacing,
    pub(super) page_break_before: bool,
    pub(super) keep_next: bool,
    pub(super) keep_lines: bool,
    pub(super) widow_control: bool,
    pub(super) word_wrap_off: bool,
    pub(super) auto_space: AutoSpace,
    pub(super) contextual_spacing: bool,
    pub(super) shd_fill: Option<ShdPaint>,
    /// 省略或 Normal 都按 Normal。同页段距取大只认 Normal。
    pub(super) para_style: Option<String>,
}

#[derive(Clone)]
pub(super) struct PendingTable {
    pub(super) indent_twip: i64,
    /// tblW type=pct in fiftieths of a percent (5000 = 100% of content width).
    pub(super) width_pct: Option<i64>,
    pub(super) jc: Option<AlignPara>,
    pub(super) col_widths: Vec<i64>,
    pub(super) margin_top: i64,
    pub(super) margin_left: i64,
    pub(super) margin_bottom: i64,
    pub(super) margin_right: i64,
    /// Official (t578/t579) tblCellSpacing type=dxa w (twip). None = omitted/nil/auto.
    /// width +2w*(n_cols+1); height +(n_rows+1)*(2w+sz); content left +2w+sz/2.
    pub(super) cell_spacing_dxa: Option<i64>,
    pub(super) rows: Vec<PendingRowBuild>,
    pub(super) fills: Vec<(usize, usize, usize, usize, [u8; 3])>,
    /// (r0, c0, r1, c1, mask, fg, bg) for tc shd stripe/cross. Right-open.
    pub(super) pattern_fills: Vec<(usize, usize, usize, usize, [u8; 8], [u8; 3], [u8; 3])>,
    pub(super) borders: BorderSet,
    pub(super) merges: Vec<MergeRect>,
    pub(super) cell_borders: Vec<Vec<Option<CellBorderSides>>>,
}

#[derive(Clone, Copy)]
pub(super) enum RowHeight {
    Auto,
    AtLeast(i64),
    Exact(i64),
}

#[derive(Clone)]
pub(super) enum CellPara {
    Empty(ParaFlow),
    Text(PendingText),
    Image(PendingImage),
    InCellFloat { flow: ParaFlow, img: PendingImage },
    Mixed(PendingMixed),
    Table(Box<PendingTable>),
}

#[derive(Clone)]
pub(super) struct PendingImage {
    pub(super) indent_twip: i64,
    pub(super) before_twip: i64,
    pub(super) after_twip: i64,
    pub(super) page_break_before: bool,
    pub(super) keep_next: bool,
    pub(super) contextual_spacing: bool,
    pub(super) cx_emu: i64,
    pub(super) cy_emu: i64,
    pub(super) width_px: u32,
    pub(super) height_px: u32,
    pub(super) rgba: Vec<u8>,
}

pub(super) fn body_sections<'a>(
    pkg: &Package,
    doc_part: &str,
    body: &'a Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
) -> Result<Vec<(Vec<StoryItem>, &'a Element)>, Error> {
    let mut numbering = NumberingState::load(pkg, doc_part)?;
    let mut sections: Vec<(Vec<StoryItem>, &'a Element)> = Vec::new();
    let mut current: Vec<StoryItem> = Vec::new();
    let mut final_sect: Option<&'a Element> = None;
    let mut work: Vec<&'a Element> = body.element_children().collect();
    let mut i = 0;
    while i < work.len() {
        if let Some(flat) = unwrap_block_markup(work[i])? {
            work.splice(i..=i, flat);
            continue;
        }
        i += 1;
    }
    let children = work;
    for (index, child) in children.iter().copied().enumerate() {
        match child.local_name() {
            "p" => {
                if final_sect.is_some() {
                    return Err(unsupported());
                }
                current.push(paragraph_kind(
                    pkg,
                    doc_part,
                    child,
                    dpi,
                    defaults,
                    None,
                    Some(&mut numbering),
                )?);
                if let Some(sect) = para_sect_pr(child) {
                    sections.push((std::mem::take(&mut current), sect));
                }
            }
            "tbl" => {
                if final_sect.is_some() {
                    return Err(unsupported());
                }
                current.push(StoryItem {
                    para: StoryPara::Table(parse_plain_table(
                        pkg, doc_part, child, dpi, defaults, 0,
                    )?),
                    floats: Vec::new(),
                    bookmark_names: Vec::new(),
                    bookmark_texts: Vec::new(),
                });
            }
            "sdt" => {
                if final_sect.is_some() {
                    return Err(unsupported());
                }
                if sdt_contains_sect_pr(child) {
                    return Err(unsupported());
                }
                push_block_sdt(
                    pkg,
                    doc_part,
                    child,
                    dpi,
                    defaults,
                    &mut current,
                    &mut numbering,
                )?;
            }
            "sectPr" => {
                if final_sect.is_some() || index + 1 != children.len() {
                    return Err(unsupported());
                }
                final_sect = Some(child);
            }
            _ => return Err(unsupported()),
        }
    }
    let last = final_sect.ok_or_else(unsupported)?;
    sections.push((current, last));
    if sections.is_empty() {
        return Err(unsupported());
    }
    reject_unmeasured_body_contextual(&sections)?;
    Ok(sections)
}

pub(super) fn para_sect_pr(p: &Element) -> Option<&Element> {
    p.child_by_local("pPr")?.child_by_local("sectPr")
}

pub(super) fn sdt_contains_sect_pr(el: &Element) -> bool {
    if el.local_name() == "sectPr" {
        return true;
    }
    el.element_children().any(sdt_contains_sect_pr)
}

/// Official Export of a trailing type=column in a later run reserves
/// one typo line using that break run's size (default 11 pt when the
/// run has no rPr), not the preceding run's size. Only a final part
/// whose text is exactly a column break, after plain text with no
/// other breaks or tabs, was official-exported.
pub(super) fn trailing_column_break_run_adv(
    parts: &[InlinePart],
    line: LineSpacing,
) -> Result<Option<i64>, Error> {
    if parts.len() < 2 {
        return Ok(None);
    }
    let Some(InlinePart::Text {
        text, line_sz, em, ..
    }) = parts.last()
    else {
        return Ok(None);
    };
    if text.as_str() != "\u{0e}" || *em != EmKind::None {
        return Ok(None);
    }
    for part in &parts[..parts.len() - 1] {
        match part {
            InlinePart::Text { text, .. } => {
                if text.contains('\n')
                    || text.contains('\t')
                    || text.contains('\u{0c}')
                    || text.contains('\u{0e}')
                {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        }
    }
    Ok(Some(
        line_advance_spaced(*line_sz, line)?.saturating_add(em_dot_extra_twip(*line_sz, *em)),
    ))
}

pub(super) fn apply_trailing_column_pending(
    line: &PendingText,
    n_cols: i64,
    pending_column_break: &mut bool,
    pending_column_empty_adv: &mut i64,
) -> Result<(), Error> {
    let Some(adv) = line.trailing_column_empty_adv else {
        return Ok(());
    };
    if n_cols > 1 {
        // Trailing type=column in a multi-column section was not official-exported.
        return Err(unsupported());
    }
    *pending_column_break = true;
    *pending_column_empty_adv = adv;
    Ok(())
}

fn empty_body_line_units(
    para: &Element,
    defaults: &RunFonts,
    style: &StyleRunDefaults,
) -> Option<i64> {
    let mut fonts = style.fonts.as_ref().unwrap_or(defaults).clone();
    let mut sz = style.sz.unwrap_or(defaults.sz);
    if let Some(mark) = para
        .child_by_local("pPr")
        .and_then(|ppr| ppr.child_by_local("rPr"))
    {
        for child in mark.element_children() {
            match child.local_name() {
                "sz" => sz = parse_sz(child).ok()?,
                "rFonts" => parse_plain_rpr_fonts_only(child, &mut fonts).ok()?,
                _ => return None,
            }
        }
    }
    body_single_line_units(
        sz,
        &fonts.ascii,
        style.bold.unwrap_or(false),
        style.italic.unwrap_or(false),
    )
}

pub(super) fn paragraph_kind(
    pkg: &Package,
    doc_part: &str,
    p: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    field_ctx: Option<&FieldCtx>,
    numbering: Option<&mut NumberingState>,
) -> Result<StoryItem, Error> {
    let mut local_numbering;
    let numbering = if let Some(state) = numbering {
        state
    } else {
        local_numbering = NumberingState::load(pkg, doc_part)?;
        &mut local_numbering
    };
    let mut indent = 0i64;
    let mut flow = ParaFlow::default();
    let mut style_run = StyleRunDefaults::default();
    let mut para_style = None;
    if let Some(ppr) = p.child_by_local("pPr") {
        if let Some(style_id) = ppr_style_id(ppr) {
            para_style = Some(style_id.clone());
            if style_id != "Normal" {
                apply_para_style(
                    pkg,
                    doc_part,
                    &style_id,
                    &mut indent,
                    &mut flow,
                    &mut style_run,
                )?;
            }
        }
    }
    let mut runs: Vec<&Element> = Vec::new();
    let mut simples: Vec<&Element> = Vec::new();
    let mut has_math = false;
    let mut has_ruby = false;
    let mut has_comment = false;
    let mut has_sdt = false;
    let mut pending: Vec<&Element> = p.element_children().collect();
    let mut i = 0;
    while i < pending.len() {
        let child = pending[i];
        if let Some(inners) = unwrap_inline_markup(child)? {
            pending.splice(i..=i, inners);
            continue;
        }
        i += 1;
        match child.local_name() {
            "pPr" => {
                parse_plain_ppr(child, &mut indent, &mut flow, Some((pkg, doc_part)))?;
            }
            "r" => runs.push(child),
            "fldSimple" => simples.push(child),
            // Official (t492): empty oMath ≡ omitted; only element children pack.
            "oMath" => {
                if child.element_children().next().is_some() {
                    has_math = true;
                }
            }
            // Official (t491): empty oMathPara ≡ omitted; only real oMath packs.
            "oMathPara" => {
                if child.child_by_local("oMath").is_some() {
                    has_math = true;
                }
            }
            "ruby" => {
                // Official (t499): empty rt + empty rubyPr → unwrap rubyBase runs.
                // i was already advanced past this child; splice at i-1 then rewind.
                if super::super::ruby_paint::ruby_empty_rt_unwrap(child)? {
                    let base = child.child_by_local("rubyBase").ok_or_else(unsupported)?;
                    let kids: Vec<&Element> = base.element_children().collect();
                    pending.splice(i - 1..=i - 1, kids);
                    i -= 1;
                    continue;
                }
                has_ruby = true;
            }
            "commentRangeStart" | "commentRangeEnd" => has_comment = true,
            "sdt" => has_sdt = true,
            // Official (t502): empty altChunk beside Hello ≡ omitted.
            "altChunk" => accept_empty_mark(child)?,
            "bookmarkStart" | "bookmarkEnd" => ignore_bookmark(child)?,
            "moveFromRangeStart" | "moveFromRangeEnd" | "moveToRangeStart" | "moveToRangeEnd" => {
                ignore_move_range(child)?;
            }
            "customXmlInsRangeStart"
            | "customXmlInsRangeEnd"
            | "customXmlDelRangeStart"
            | "customXmlDelRangeEnd"
            | "customXmlMoveFromRangeStart"
            | "customXmlMoveFromRangeEnd"
            | "customXmlMoveToRangeStart"
            | "customXmlMoveToRangeEnd" => {
                ignore_custom_xml_range(child)?;
            }
            "proofErr" => ignore_proof_err(child)?,
            // Official (t509): permStart id + edGrp="" ≡ omitted on Hello.
            "permStart" => accept_perm_start_empty_edgrp(child)?,
            // Official (t585): permEnd id ≡ omitted on Hello.
            "permEnd" => accept_perm_end(child)?,
            _ => return Err(unsupported()),
        }
    }
    if runs.is_empty() && simples.is_empty() && !has_math && !has_ruby && !has_comment && !has_sdt {
        if p.children.iter().any(|node| match node {
            Node::Element(_) => false,
            Node::Text(text) => !text.trim().is_empty(),
            Node::Raw(_) => false,
        }) {
            return Err(unsupported());
        }
        reject_unmeasured_ppr_noops(&flow, &[], indent)?;
        if flow.frame.is_some() {
            // Official empty framed paragraphs were not measured.
            return Err(unsupported());
        }
        flow.empty_line_units = empty_body_line_units(p, defaults, &style_run);
        return attach_para_bookmarks(
            StoryItem {
                para: StoryPara::Empty(flow),
                floats: Vec::new(),
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            },
            p,
        );
    }
    let mut parts: Vec<InlinePart> = Vec::new();
    let mut floats: Vec<PendingFloat> = Vec::new();
    let mut leading_ptab_jc: Option<AlignPara> = None;
    let mut leading_ptab_leader = super::story_build::PtabLeader::None;
    let mut mid_ptab_jc: Option<AlignPara> = None;
    let mut mid_ptab_leader = super::story_build::PtabLeader::None;
    let mut omath_jc: Option<AlignPara> = None;
    push_para_parts_with_fields(
        pkg,
        doc_part,
        p,
        dpi,
        defaults,
        &style_run,
        field_ctx,
        &mut parts,
        &mut floats,
        &mut leading_ptab_jc,
        &mut leading_ptab_leader,
        &mut mid_ptab_jc,
        &mut mid_ptab_leader,
        &mut omath_jc,
    )?;
    if let Some(jc) = leading_ptab_jc {
        // Official (t552): leading ptab center|right ≡ paragraph jc on Hello.
        match flow.jc {
            None | Some(AlignPara::Left) => flow.jc = Some(jc),
            Some(prev) if prev == jc => {}
            _ => return Err(unsupported()),
        }
    }
    if let Some(jc) = omath_jc {
        // Official (t471u): rPr oMath=on centers in the content box (== jc=center).
        match flow.jc {
            None | Some(AlignPara::Left) => flow.jc = Some(jc),
            Some(prev) if prev == jc => {}
            _ => return Err(unsupported()),
        }
    }
    if mid_ptab_jc.is_some() {
        // Official (t554): mid-run ptab measured on left/default jc only.
        match flow.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
    }
    merge_adjacent_plain_text(&mut parts);
    if mid_ptab_jc.is_some() {
        // Official mid-run: single plain Text with exactly one mark.
        match parts.as_slice() {
            [InlinePart::Text { text, .. }]
                if text.matches(PTAB_MID_MARK).count() == 1
                    && !text.starts_with(PTAB_MID_MARK)
                    && !text.ends_with(PTAB_MID_MARK)
                    && !text.contains('\t')
                    && !text.contains('\n')
                    && !text.contains('\u{0c}')
                    && !text.contains('\u{0e}') => {}
            _ => return Err(unsupported()),
        }
    }
    let mut trailing_column_empty_adv = None;
    if let Some(adv) = trailing_column_break_run_adv(&parts, flow.line)? {
        // Official mixed-sz evidence is a single preceding Text run
        // plus a later column-break run. Leave other pre-break mixes NI.
        if parts.len() != 2 || !matches!(&parts[0], InlinePart::Text { .. }) {
            return Err(unsupported());
        }
        parts.pop();
        trailing_column_empty_adv = Some(adv);
    }
    if parts.len() != 1
        && parts.iter().any(|part| {
            matches!(
                part,
                InlinePart::Text { text, .. }
                    if text.contains('\t')
            )
        })
    {
        // 混排里的制表位仍不排。显式换行交给 wrap_mixed_lines 切开。
        return Err(unsupported());
    }
    parts.retain(|part| match part {
        InlinePart::Text { text, .. } => !text.is_empty(),
        InlinePart::Field { .. }
        | InlinePart::NoteRef { .. }
        | InlinePart::Image { .. }
        | InlinePart::Math { .. }
        | InlinePart::Ruby { .. }
        | InlinePart::CommentStart { .. }
        | InlinePart::CommentEnd { .. }
        | InlinePart::CommentRef { .. }
        | InlinePart::Control { .. }
        | InlinePart::SepRule { .. } => true,
    });
    reject_unmeasured_ppr_noops(&flow, &parts, indent)?;
    if parts.is_empty() {
        if flow.num_id.filter(|&id| id > 0).is_some() {
            return Err(unsupported());
        }
        if flow.frame.is_some() {
            return Err(unsupported());
        }
        flow.empty_line_units = empty_body_line_units(p, defaults, &style_run);
        return attach_para_bookmarks(
            StoryItem {
                para: StoryPara::Empty(flow),
                floats,
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            },
            p,
        );
    }
    if parts.len() == 1
        && !parts.iter().any(|p| {
            matches!(
                p,
                InlinePart::Field { .. }
                    | InlinePart::NoteRef { .. }
                    | InlinePart::Math { .. }
                    | InlinePart::Ruby { .. }
                    | InlinePart::CommentStart { .. }
                    | InlinePart::CommentEnd { .. }
                    | InlinePart::CommentRef { .. }
                    | InlinePart::Control { .. }
                    | InlinePart::SepRule { .. }
            )
        })
        && !matches!(
            parts.first(),
            Some(InlinePart::Text { vert_align, .. }) if *vert_align == VertAlign::SameBaseline
        )
    {
        if (flow.indent_first_delta != 0 || flow.indent_right != 0)
            && !matches!(
                parts.first(),
                Some(InlinePart::Text { .. }) if parts.len() == 1
            )
        {
            // Official first/hanging/right packing is measured for plain text
            // paragraphs. Do not invent it on mixed/image/table-like runs.
            return Err(unsupported());
        }
        if let Some(InlinePart::Text { text, .. }) = parts.first() {
            let has_tab = text.contains('\t');
            let has_page = text.contains('\u{0c}') || text.contains('\u{0e}');
            let has_br = text.contains('\n');
            if has_tab && (has_page || has_br || flow.indent_right != 0) {
                return Err(unsupported());
            }
            if has_tab {
                match flow.jc {
                    None | Some(AlignPara::Left) => {}
                    _ => return Err(unsupported()),
                }
            }
            if has_page {
                match flow.jc {
                    None | Some(AlignPara::Left) => {}
                    _ => return Err(unsupported()),
                }
            }
        }
        if let Some(InlinePart::Text {
            char_spacing_twip,
            pair_kern,
            fit_text_twip,
            has_no_break_hyphen,
            has_soft_hyphen,
            vert_align,
            w_scale_pct,
            text,
            ..
        }) = parts.first()
        {
            if *char_spacing_twip != 0
                || *pair_kern
                || fit_text_twip.is_some()
                || *has_no_break_hyphen
                || *has_soft_hyphen
                || *vert_align != VertAlign::Baseline
                || *w_scale_pct != 100
            {
                match flow.jc {
                    None | Some(AlignPara::Left) => {}
                    _ => return Err(unsupported()),
                }
                if flow.indent_right != 0
                    || text.contains('\t')
                    || text.contains('\n')
                    || text.contains('\u{0c}')
                    || text.contains('\u{0e}')
                {
                    return Err(unsupported());
                }
            }
        }
        let mut list_marker = None;
        if flow.num_id.filter(|&id| id > 0).is_some() {
            if !floats.is_empty() {
                // Numbering plus float wrap was not official-exported.
                return Err(unsupported());
            }
            match flow.jc {
                None | Some(AlignPara::Left) => {}
                _ => return Err(unsupported()),
            }
            if !matches!(parts.first(), Some(InlinePart::Text { .. })) {
                return Err(unsupported());
            }
        }
        let para = match parts.pop().ok_or_else(unsupported)? {
            InlinePart::Text {
                text,
                fonts,
                color,
                color_set,
                bold,
                bold_set,
                italic,
                italic_set,
                sz_set,
                fonts_set,
                char_spacing_twip,
                pair_kern,
                fit_text_twip,
                has_no_break_hyphen,
                has_soft_hyphen,
                line_sz,
                vert_align,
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
                ea_vert,
                ea_combine,
                ea_combine_brackets,
                perm_brackets,
                ..
            } => {
                if (em != EmKind::None || outline || emboss || imprint || shadow || fonts.cs_on)
                    && !floats.is_empty()
                {
                    // Official em=dot, outline, emboss/imprint, or w:cs plus float wrap was not measured.
                    return Err(unsupported());
                }
                if fonts.cs_on && flow.frame.is_some() {
                    // Official w:cs plus a paragraph frame was not measured.
                    return Err(unsupported());
                }
                if flow.frame.is_some()
                    && (em != EmKind::None
                        || outline
                        || emboss
                        || imprint
                        || shadow
                        || !floats.is_empty()
                        || highlight.is_some()
                        || underline != UnderlineKind::None
                        || strike != StrikeKind::None
                        || w_scale_pct != 100
                        || char_spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
                        || flow.shd_fill.is_some()
                        || flow.pbdr.is_some()
                        || flow.indent_first_delta != 0
                        || flow.indent_right != 0
                        || indent != 0)
                {
                    // Official framePr wrap was measured on a plain left-aligned run only.
                    return Err(unsupported());
                }
                if let Some(num_id) = flow.num_id.filter(|&id| id > 0) {
                    list_marker = Some(apply_list_pack(
                        numbering,
                        num_id,
                        flow.ilvl,
                        &mut indent,
                        &flow,
                        &fonts,
                    )?);
                    if em != EmKind::None || outline || emboss || imprint || shadow || fonts.cs_on {
                        // Official em=dot, outline, emboss/imprint, or w:cs plus numbering was not measured.
                        return Err(unsupported());
                    }
                }
                StoryPara::Text(PendingText {
                    text,
                    sz: line_sz,
                    indent_twip: indent,
                    before_twip: flow.before,
                    after_twip: flow.after,
                    fonts,
                    line: flow.line,
                    page_break_before: flow.page_break_before,
                    keep_next: flow.keep_next,
                    keep_lines: flow.keep_lines,
                    widow_control: flow.widow_control,
                    color,
                    color_set,
                    bold,
                    bold_set,
                    italic,
                    italic_set,
                    sz_set,
                    fonts_set,
                    jc: flow.jc,
                    bidi: flow.bidi,
                    mirror_indents: flow.mirror_indents,
                    indent_first_delta: flow.indent_first_delta,
                    indent_right: flow.indent_right,
                    shd_fill: flow.shd_fill,
                    pbdr: flow.pbdr,
                    frame: flow.frame,
                    tab_stop_twip: parse_default_tab_stop(pkg, doc_part)?,
                    mid_ptab_jc,
                    ptab_leader: if mid_ptab_jc.is_some() {
                        mid_ptab_leader
                    } else {
                        leading_ptab_leader
                    },
                    super_script: false,
                    char_spacing_twip,
                    pair_kern,
                    fit_text_twip,
                    has_no_break_hyphen,
                    has_soft_hyphen,
                    vert_align,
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
                    bar_tabs_twip: flow.bar_tabs_twip.clone(),
                    custom_tabs: flow.custom_tabs.clone(),
                    run_bdr,
                    word_wrap_off: flow.word_wrap_off,
                    auto_space: flow.auto_space,
                    contextual_spacing: flow.contextual_spacing,
                    text_align: flow.text_align,
                    para_style,
                    list_marker,
                    trailing_column_empty_adv,
                    ea_vert,
                    ea_combine,
                    ea_combine_brackets,
                    perm_brackets,
                })
            }
            InlinePart::Image {
                cx_emu,
                cy_emu,
                width_px,
                height_px,
                rgba,
            } => {
                if flow.frame.is_some() {
                    return Err(unsupported());
                }
                StoryPara::Image(PendingImage {
                    indent_twip: indent,
                    before_twip: flow.before,
                    after_twip: flow.after,
                    page_break_before: flow.page_break_before,
                    keep_next: flow.keep_next,
                    contextual_spacing: flow.contextual_spacing,
                    cx_emu,
                    cy_emu,
                    width_px,
                    height_px,
                    rgba,
                })
            }
            InlinePart::Field { .. }
            | InlinePart::NoteRef { .. }
            | InlinePart::Math { .. }
            | InlinePart::Ruby { .. }
            | InlinePart::CommentStart { .. }
            | InlinePart::CommentEnd { .. }
            | InlinePart::CommentRef { .. }
            | InlinePart::Control { .. }
            | InlinePart::SepRule { .. } => return Err(unsupported()),
        };
        return attach_para_bookmarks(
            StoryItem {
                para,
                floats,
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            },
            p,
        );
    }
    if parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                run_bdr: Some(_),
                ..
            }
        )
    }) {
        // Official: per-run bdr on short mixed text (Hi + bdr Hello) paints one
        // box around the bordered seg. Reject non-text mixed hosts and unlisted
        // body sizes / stacks already gated in parse_plain_rpr.
        if parts
            .iter()
            .any(|part| !matches!(part, InlinePart::Text { .. }))
        {
            return Err(unsupported());
        }
    }
    if flow.num_id.filter(|&id| id > 0).is_some() {
        // Mixed-run numbering was not official-exported.
        return Err(unsupported());
    }
    if flow.indent_first_delta != 0 || flow.indent_right != 0 {
        return Err(unsupported());
    }
    if parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                has_no_break_hyphen,
                has_soft_hyphen,
                ..
            } if *has_no_break_hyphen || *has_soft_hyphen
        )
    }) {
        // Mixed-run packing around hyphen marks was not official-exported.
        return Err(unsupported());
    }
    if parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                char_spacing_twip,
                pair_kern,
                fit_text_twip: None,
                w_scale_pct,
                highlight,
                underline,
                underline_color,
                strike,
                ..
            } if *char_spacing_twip != 0
                || *w_scale_pct != 100
                || highlight.is_some()
                || *underline != UnderlineKind::None
                || *strike != StrikeKind::None
        )
    }) {
        // Official Export paints a short non-wrapping left mixed line of
        // w:w, spacing (including negative), wave/single underline, strike, and highlight.
        match flow.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
        if !floats.is_empty() {
            return Err(unsupported());
        }
        if parts.iter().any(|part| {
            !matches!(part, InlinePart::Text { .. })
                || matches!(
                    part,
                    InlinePart::Text { text, .. }
                        if text.contains('\t')
                            || text.contains('\n')
                            || text.contains('\u{0c}')
                            || text.contains('\u{0e}')
                )
        }) {
            return Err(unsupported());
        }
    }
    let has_vert = parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                vert_align,
                ..
            } if *vert_align != VertAlign::Baseline
        )
    });
    if parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                w_scale_pct,
                char_spacing_twip,
                pair_kern,
                fit_text_twip: None,
                ..
            } if *w_scale_pct != 100 && *char_spacing_twip != 0
        )
    }) {
        // Same-run w:w plus spacing was not official-exported.
        return Err(unsupported());
    }
    if has_vert {
        match flow.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
        if parts
            .iter()
            .any(|part| !matches!(part, InlinePart::Text { .. }))
            || parts.iter().any(|part| {
                matches!(
                    part,
                    InlinePart::Text { text, .. }
                        if text.contains('\t')
                            || text.contains('\n')
                            || text.contains('\u{0c}')
                            || text.contains('\u{0e}')
                )
            })
        {
            return Err(unsupported());
        }
    }
    if matches!(flow.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute)) {
        // Official both/distribute packing was measured on a single plain run.
        return Err(unsupported());
    }
    if flow.pbdr.is_some() {
        // Official pBdr packing was measured on a single plain run.
        return Err(unsupported());
    }
    if flow.frame.is_some() {
        // Official framePr wrap was measured on a single plain run.
        return Err(unsupported());
    }
    attach_para_bookmarks(
        StoryItem {
            para: StoryPara::Mixed(PendingMixed {
                parts,
                indent_twip: indent,
                before_twip: flow.before,
                after_twip: flow.after,
                line: flow.line,
                page_break_before: flow.page_break_before,
                keep_next: flow.keep_next,
                keep_lines: flow.keep_lines,
                widow_control: flow.widow_control,
                word_wrap_off: flow.word_wrap_off,
                auto_space: flow.auto_space,
                contextual_spacing: flow.contextual_spacing,
                shd_fill: flow.shd_fill,
                para_style,
            }),
            floats,
            bookmark_names: Vec::new(),
            bookmark_texts: Vec::new(),
        },
        p,
    )
}

pub(super) struct FieldCtx {
    pub(super) page_no: i64,
    pub(super) num_pages: i64,
    pub(super) section_pages: i64,
    /// Official sectPr pgNumType/@fmt for PAGE / w:pgNum only.
    /// NUMPAGES / SECTIONPAGES / PAGEREF stay decimal (t581).
    pub(super) page_num_fmt: String,
    pub(super) bookmark_pages: std::collections::HashMap<String, i64>,
    pub(super) bookmark_texts: std::collections::HashMap<String, String>,
    pub(super) bookmarks_ready: bool,
}

pub(super) fn field_ctx_at(
    pages: &[Page],
    page_start: i64,
    num_pages: i64,
    section_pages: i64,
    page_num_fmt: &str,
    bookmark_pages: &std::collections::HashMap<String, i64>,
    bookmark_texts: &std::collections::HashMap<String, String>,
    bookmarks_ready: bool,
) -> Result<FieldCtx, Error> {
    let index = i64::try_from(current_page(pages)).map_err(|_| unsupported())?;
    Ok(FieldCtx {
        page_no: page_start.saturating_add(index),
        num_pages,
        section_pages,
        page_num_fmt: page_num_fmt.to_string(),
        bookmark_pages: bookmark_pages.clone(),
        bookmark_texts: bookmark_texts.clone(),
        bookmarks_ready,
    })
}

/// Official ExportAsFixedFormat (t581/t583): PAGE / w:pgNum follow pgNumType/@fmt
/// for decimal|bullet|hex|lowerRoman|upperRoman|lowerLetter|upperLetter|chicago
/// plus ordinal|cardinalText|ordinalText|numberInDash|russianLower|russianUpper.
/// bullet|hex ≡ decimal. NUMPAGES ignores fmt (always decimal). Without PAGE/pgNum
/// every measured fmt is a zero-px parse no-op.
pub(super) fn page_num_fmt_canonical(fmt: &str) -> Option<&'static str> {
    Some(match fmt {
        "decimal" | "bullet" | "hex" => "decimal",
        "lowerRoman" => "lowerRoman",
        "upperRoman" => "upperRoman",
        "lowerLetter" => "lowerLetter",
        "upperLetter" => "upperLetter",
        "chicago" => "chicago",
        "ordinal" => "ordinal",
        "cardinalText" => "cardinalText",
        "ordinalText" => "ordinalText",
        "numberInDash" => "numberInDash",
        "russianLower" => "russianLower",
        "russianUpper" => "russianUpper",
        _ => return None,
    })
}

pub(super) fn format_page_number(n: i64, fmt: &str) -> Result<String, Error> {
    if n < 1 {
        return Err(unsupported());
    }
    let n = u32::try_from(n).map_err(|_| unsupported())?;
    let fmt = page_num_fmt_canonical(fmt).ok_or_else(unsupported)?;
    match fmt {
        "ordinal" => Ok(format_english_ordinal_suffix(n)),
        "cardinalText" => to_english_cardinal(n).ok_or_else(unsupported),
        "ordinalText" => to_english_ordinal_text(n).ok_or_else(unsupported),
        "numberInDash" => Ok(format!("- {n} -")),
        "russianLower" => to_russian_letters(n, false).ok_or_else(unsupported),
        "russianUpper" => to_russian_letters(n, true).ok_or_else(unsupported),
        other => format_note_number(n, other),
    }
}

/// Official (t583): 1st/2nd/3rd/4th; 11/12/13 → th; 21st/22nd/23rd.
pub(super) fn format_english_ordinal_suffix(n: u32) -> String {
    let mod100 = n % 100;
    let suffix = if matches!(mod100, 11..=13) {
        "th"
    } else {
        match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{suffix}")
}

/// Official PAGE russian* alphabet: 29 letters, no ё/й/ъ/ь. Same width stacking
/// as Latin letters (а..я, then аа..яя, …).
const RUSSIAN_LETTERS: &str = "абвгдежзиклмнопрстуфхцчшщыэюя";

pub(super) fn to_russian_letters(n: u32, upper: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    let alphabet: Vec<char> = RUSSIAN_LETTERS.chars().collect();
    let base = alphabet.len() as u64;
    let remaining = u64::from(n);
    let mut width = 1u32;
    let mut first = 1u64;
    loop {
        let last = first + base - 1;
        if remaining <= last {
            let idx = (remaining - first) as usize;
            let ch = alphabet[idx];
            let out: String = std::iter::repeat_n(ch, width as usize).collect();
            return Some(if upper { out.to_uppercase() } else { out });
        }
        first = last + 1;
        width = width.saturating_add(1);
    }
}

const EN_ONES: [&str; 10] = [
    "", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
const EN_TEENS: [&str; 10] = [
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const EN_TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const EN_ORD_ONES: [&str; 10] = [
    "", "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
];
const EN_ORD_TEENS: [&str; 10] = [
    "tenth",
    "eleventh",
    "twelfth",
    "thirteenth",
    "fourteenth",
    "fifteenth",
    "sixteenth",
    "seventeenth",
    "eighteenth",
    "nineteenth",
];
const EN_ORD_TENS: [&str; 10] = [
    "",
    "",
    "twentieth",
    "thirtieth",
    "fortieth",
    "fiftieth",
    "sixtieth",
    "seventieth",
    "eightieth",
    "ninetieth",
];

fn english_under_100(n: u32, ordinal: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    if n < 10 {
        return Some(if ordinal {
            EN_ORD_ONES[n as usize].to_string()
        } else {
            EN_ONES[n as usize].to_string()
        });
    }
    if n < 20 {
        return Some(if ordinal {
            EN_ORD_TEENS[(n - 10) as usize].to_string()
        } else {
            EN_TEENS[(n - 10) as usize].to_string()
        });
    }
    let tens = (n / 10) as usize;
    let ones = (n % 10) as usize;
    if ones == 0 {
        return Some(if ordinal {
            EN_ORD_TENS[tens].to_string()
        } else {
            EN_TENS[tens].to_string()
        });
    }
    let head = EN_TENS[tens];
    let tail = if ordinal {
        EN_ORD_ONES[ones]
    } else {
        EN_ONES[ones]
    };
    Some(format!("{head}-{tail}"))
}

fn english_under_1000(n: u32, ordinal: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    if n < 100 {
        return english_under_100(n, ordinal);
    }
    let hundreds = n / 100;
    let rem = n % 100;
    let head = format!("{} hundred", EN_ONES[hundreds as usize]);
    if rem == 0 {
        return Some(if ordinal { format!("{head}th") } else { head });
    }
    let tail = english_under_100(rem, ordinal)?;
    // Official (t583): no "and" between hundred and remainder.
    Some(format!("{head} {tail}"))
}

/// Official (t583) cardinalText: American words, no "and" (101 → one hundred one).
pub(super) fn to_english_cardinal(n: u32) -> Option<String> {
    english_cardinal_or_ordinal(n, false)
}

/// Official (t583) ordinalText: last unit ordinalized; exact hundred/thousand → …th.
pub(super) fn to_english_ordinal_text(n: u32) -> Option<String> {
    english_cardinal_or_ordinal(n, true)
}

fn english_cardinal_or_ordinal(n: u32, ordinal: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    if n < 1000 {
        return english_under_1000(n, ordinal);
    }
    // Measured through 10000; keep the same thousand grouping beyond that.
    let thousands = n / 1000;
    let rem = n % 1000;
    let head = english_under_1000(thousands, false)?;
    if rem == 0 {
        return Some(if ordinal {
            format!("{head} thousandth")
        } else {
            format!("{head} thousand")
        });
    }
    let tail = english_under_1000(rem, ordinal)?;
    Some(format!("{head} thousand {tail}"))
}

pub(super) fn parts_have_fields(parts: &[InlinePart]) -> bool {
    parts
        .iter()
        .any(|part| matches!(part, InlinePart::Field { .. }))
}

pub(super) fn parts_have_toc(parts: &[InlinePart]) -> bool {
    parts.iter().any(|part| match part {
        InlinePart::Field { instr, .. } => field_instr_name(instr)
            .map(|name| name == "TOC")
            .unwrap_or(false),
        _ => false,
    })
}

pub(super) fn cell_para_has_fields(para: &CellPara) -> bool {
    match para {
        CellPara::Mixed(mixed) => parts_have_fields(&mixed.parts),
        CellPara::Table(table) => table.rows.iter().any(|row| {
            row.cells
                .iter()
                .any(|cell| cell.paras.iter().any(cell_para_has_fields))
        }),
        CellPara::Empty(_)
        | CellPara::Text(_)
        | CellPara::Image(_)
        | CellPara::InCellFloat { .. } => false,
    }
}

pub(super) fn para_has_fields(para: &StoryPara) -> bool {
    match para {
        StoryPara::Mixed(mixed) => parts_have_fields(&mixed.parts),
        StoryPara::Table(table) => table.rows.iter().any(|row| {
            row.cells
                .iter()
                .any(|cell| cell.paras.iter().any(cell_para_has_fields))
        }),
        StoryPara::Empty(_) | StoryPara::Text(_) | StoryPara::Image(_) => false,
    }
}

pub(super) fn story_has_fields(story: &[StoryItem]) -> bool {
    story.iter().any(|item| para_has_fields(&item.para))
}

pub(super) const NOTE_BODY_SZ: u32 = 20;
pub(super) const SEP_WIDTH_TWIP: i64 = 2880;
pub(super) const SEP_THICKNESS_TWIP: i64 = 15;
pub(super) const SEP_GAP_BEFORE_TWIP: i64 = 120;
pub(super) const SEP_GAP_AFTER_TWIP: i64 = 60;
/// Official body `w:separator` / `w:continuationSeparator` (t584): rule top
/// offset below the line box top on a default Calibri 11 pt body line.
/// Locked @96 ExportAsFixedFormat: sep-alone rule at y=106 with margin-top
/// y=96 → 10 px = 150 twip. Footnote `place_separator` keeps SEP_GAP_BEFORE.
pub(super) const BODY_SEP_TOP_TWIP: i64 = 150;

pub(super) fn super_sz(sz: u32) -> u32 {
    // Official typo: script size is floor(body_sz * 66 / 100) half-points, not
    // floor(2/3). Measured vs plain glyphs: 18 pt scripts match 11.5 pt (23 hp),
    // not 12 pt (floor(36*2/3)=24); 28 pt scripts match 18 pt (36 hp), not 18.5
    // (floor(56*2/3)=37). At 11 pt both formulas yield 14 hp (7 pt).
    (sz * 66 / 100).max(8)
}

/// Official default 11 pt: superscript baseline is raised 4 pt, subscript lowered 1 pt.
pub(super) const VERT_ALIGN_SUPER_RAISE_TWIP: i64 = 80;
pub(super) const VERT_ALIGN_SUB_LOWER_TWIP: i64 = 20;
/// Official default 11 pt: small-caps lowercase is 9 pt (18 half-points).
pub(super) const SMALL_CAPS_SZ: u32 = 18;

/// Official ExportAsFixedFormat: lowercase small-caps paints as uppercase at
/// round(run_sz * 4/5) half-points on the run typo baseline. Uppercase ASCII
/// and spaces stay run_sz. Measured at 11/14/15/16/18/20 pt (22→18, 28→22,
/// 30→24, 32→26, 36→29, 40→32). 4*run_sz is never a halfway tie.
pub(super) fn small_caps_reduced_sz(run_sz: u32) -> Result<u32, Error> {
    if run_sz == 0 {
        return Err(unsupported());
    }
    if run_sz == DEFAULT_SZ {
        return Ok(SMALL_CAPS_SZ);
    }
    let reduced = ((4u64 * u64::from(run_sz) + 2) / 5) as u32;
    if reduced == 0 {
        return Err(unsupported());
    }
    Ok(reduced)
}

/// Official w:eastAsianLayout vert/combine on a short run (t601).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct EaLayout {
    pub(super) vert: bool,
    pub(super) combine: bool,
    /// 0 无括号，1 round，2 square，3 angle，4 curly。
    pub(super) combine_brackets: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VertAlign {
    Baseline,
    Super,
    Sub,
    /// Shrunk small-caps glyphs keep the body typo baseline (no 80/20 twip shift).
    SameBaseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UnderlineKind {
    None,
    Wave,
    Single,
    Double,
    /// Official `w:u w:val="words"`: same single slot, gaps under ASCII spaces.
    Words,
    Thick,
    Dotted,
    Dash,
    DashLong,
    DotDash,
    DotDotDash,
    DottedHeavy,
    DashedHeavy,
    DashLongHeavy,
    DashDotHeavy,
    DashDotDotHeavy,
    WavyHeavy,
    WavyDouble,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StrikeKind {
    None,
    Single,
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EmKind {
    None,
    Dot,
    Comma,
    Circle,
    UnderDot,
}

/// Official ExportAsFixedFormat typo baseline shift for superscript/subscript,
/// in twips (raise, lower). Measured at 11/14/15/16/18/20/22/28 pt. The y-offset
/// is not a single linear rule, so unmeasured body sizes stay NI. Values are
/// 10-twip steps matching the already-landed 11 pt 80/20 packing; official PDF
/// origins sit within 1 twip of these (sub-pixel at 96 dpi).
pub(super) fn vert_align_script_shift_twip(body_sz: u32, align: VertAlign) -> Result<i64, Error> {
    let (raise, lower) = match body_sz {
        22 => (VERT_ALIGN_SUPER_RAISE_TWIP, VERT_ALIGN_SUB_LOWER_TWIP),
        28 => (100, 20),
        30 => (110, 30),
        32 => (100, 30),
        36 => (120, 40),
        40 => (130, 40),
        44 => (140, 40),
        48 => (161, 50),
        56 => (190, 50),
        _ => return Err(unsupported()),
    };
    match align {
        VertAlign::Super => Ok(-raise),
        VertAlign::Sub => Ok(lower),
        VertAlign::Baseline | VertAlign::SameBaseline => Ok(0),
    }
}

pub(super) fn vert_align_top_twip(
    body_top_twip: i64,
    body_sz: u32,
    paint_sz: u32,
    align: VertAlign,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    let shift = match align {
        VertAlign::Baseline => return Ok(body_top_twip),
        VertAlign::Super | VertAlign::Sub => vert_align_script_shift_twip(body_sz, align)?,
        VertAlign::SameBaseline => 0,
    };
    if align == VertAlign::SameBaseline {
        // Official typo ascent match at the run baseline; measured with the
        // reduced small-caps size, not only the 11 pt → 9 pt pair.
        if paint_sz != small_caps_reduced_sz(body_sz)? {
            return Err(unsupported());
        }
    }
    let body = open_run_face(body_sz, dpi, &fonts.ascii, bold, italic)?;
    let script = open_run_face(paint_sz, dpi, &fonts.ascii, bold, italic)?;
    let dpi_f = dpi.get();
    let body_top_px = body_top_twip as f64 * dpi_f / 1440.0;
    let top_px = body_top_px + body.typo_ascent_px() - script.typo_ascent_px()
        + (shift as f64) * dpi_f / 1440.0;
    Ok((top_px * 1440.0 / dpi_f).round() as i64)
}

pub(super) fn para_note_refs(para: &StoryPara) -> Vec<(super::super::para::NoteKind, String)> {
    match para {
        StoryPara::Mixed(mixed) => parts_note_refs(&mixed.parts),
        StoryPara::Table(table) => table_note_refs(table),
        StoryPara::Empty(_) | StoryPara::Text(_) | StoryPara::Image(_) => Vec::new(),
    }
}

pub(super) fn parts_note_refs(parts: &[InlinePart]) -> Vec<(super::super::para::NoteKind, String)> {
    parts
        .iter()
        .filter_map(|part| match part {
            // Official (t583): empty-id footnoteRef/endnoteRef orphans are body
            // marks (paint as "1"), not footnote/endnote hosts to place.
            InlinePart::NoteRef { kind, id, .. } if !id.is_empty() => Some((*kind, id.clone())),
            _ => None,
        })
        .collect()
}

pub(super) fn cell_para_note_refs(para: &CellPara) -> Vec<(super::super::para::NoteKind, String)> {
    match para {
        CellPara::Mixed(mixed) => parts_note_refs(&mixed.parts),
        CellPara::Table(table) => table_note_refs(table),
        CellPara::Empty(_)
        | CellPara::Text(_)
        | CellPara::Image(_)
        | CellPara::InCellFloat { .. } => Vec::new(),
    }
}

pub(super) fn table_note_refs(table: &PendingTable) -> Vec<(super::super::para::NoteKind, String)> {
    table
        .rows
        .iter()
        .flat_map(|row| {
            row.cells
                .iter()
                .flat_map(|cell| cell.paras.iter().flat_map(cell_para_note_refs))
        })
        .collect()
}

pub(super) fn story_note_refs(story: &[StoryItem]) -> Vec<(super::super::para::NoteKind, String)> {
    story
        .iter()
        .flat_map(|item| para_note_refs(&item.para))
        .collect()
}

#[derive(Default)]
pub(super) struct NoteDef {
    pub(super) paras: Vec<StoryItem>,
}

#[derive(Default)]
pub(super) struct NotePlan {
    pub(super) footnotes: std::collections::BTreeMap<String, NoteDef>,
    pub(super) endnotes: std::collections::BTreeMap<String, NoteDef>,
    pub(super) fn_numbers: std::collections::BTreeMap<String, u32>,
    pub(super) en_numbers: std::collections::BTreeMap<String, u32>,
    pub(super) fn_fmt: String,
    pub(super) en_fmt: String,
}

pub(super) fn note_number(
    plan: &NotePlan,
    kind: super::super::para::NoteKind,
    id: &str,
) -> Option<u32> {
    match kind {
        super::super::para::NoteKind::Footnote => plan.fn_numbers.get(id).copied(),
        super::super::para::NoteKind::Endnote => plan.en_numbers.get(id).copied(),
    }
}

pub(super) fn note_fmt(plan: &NotePlan, kind: super::super::para::NoteKind) -> &str {
    let fmt = match kind {
        super::super::para::NoteKind::Footnote => plan.fn_fmt.as_str(),
        super::super::para::NoteKind::Endnote => plan.en_fmt.as_str(),
    };
    if fmt.is_empty() {
        "decimal"
    } else {
        fmt
    }
}

/// Official ExportAsFixedFormat (t469/t470): bullet|hex paint as decimal;
/// russianLower|russianUpper paint as lowerLetter|upperLetter. Other ST_NumberFormat
/// values differ on the page when note refs paint and stay NI in the settings loader.
pub(super) fn note_fmt_canonical(fmt: &str) -> Option<&'static str> {
    Some(match fmt {
        "decimal" | "bullet" | "hex" => "decimal",
        "lowerRoman" => "lowerRoman",
        "upperRoman" => "upperRoman",
        "lowerLetter" | "russianLower" => "lowerLetter",
        "upperLetter" | "russianUpper" => "upperLetter",
        "chicago" => "chicago",
        _ => return None,
    })
}

/// Official (t489): many ST_NumberFormat vals on footnotePr/endnotePr are zero-px vs
/// omitted on a short Hello with no note refs. Accept those for the empty-refs
/// sectPr gate. Paint aliases stay in `note_fmt_canonical`; non-canonical vals with
/// refs remain NI in `load_note_settings`.
pub(super) fn note_fmt_is_supported(fmt: &str) -> bool {
    if note_fmt_canonical(fmt).is_some() {
        return true;
    }
    matches!(
        fmt,
        "none"
            | "ordinal"
            | "cardinalText"
            | "ordinalText"
            | "numberInDash"
            | "custom"
            | "decimalFullWidth"
            | "decimalHalfWidth"
            | "decimalFullWidth2"
            | "decimalEnclosedCircle"
            | "decimalEnclosedFullstop"
            | "decimalEnclosedParen"
            | "decimalEnclosedCircleChinese"
            | "ideographDigital"
            | "ideographEnclosedCircle"
            | "ideographTraditional"
            | "ideographZodiac"
            | "ideographZodiacTraditional"
            | "ideographLegalTraditional"
            | "japaneseCounting"
            | "japaneseDigitalTenThousand"
            | "japaneseLegal"
            | "taiwaneseCounting"
            | "taiwaneseCountingThousand"
            | "taiwaneseDigital"
            | "chineseCounting"
            | "chineseLegalSimplified"
            | "chineseCountingThousand"
            | "koreanDigital"
            | "koreanCounting"
            | "koreanLegal"
            | "koreanDigital2"
            | "vietnameseCounting"
            | "aiueo"
            | "iroha"
            | "aiueoFullWidth"
            | "irohaFullWidth"
            | "hebrew1"
            | "hebrew2"
            | "arabicAlpha"
            | "arabicAbjad"
            | "hindiVowels"
            | "hindiConsonants"
            | "hindiNumbers"
            | "hindiCounting"
            | "thaiLetters"
            | "thaiNumbers"
            | "thaiCounting"
            | "bahtText"
            | "dollarText"
    )
}

pub(super) fn format_note_number(n: u32, fmt: &str) -> Result<String, Error> {
    let fmt = note_fmt_canonical(fmt).ok_or_else(unsupported)?;
    match fmt {
        "decimal" => Ok(n.to_string()),
        "lowerRoman" => to_roman(n, false).ok_or_else(unsupported),
        "upperRoman" => to_roman(n, true).ok_or_else(unsupported),
        "lowerLetter" => to_letters(n, false).ok_or_else(unsupported),
        "upperLetter" => to_letters(n, true).ok_or_else(unsupported),
        "chicago" => chicago_mark(n).ok_or_else(unsupported),
        _ => Err(unsupported()),
    }
}

/// Classic subtractive Roman (i, iv, ix, xl). `n == 0` is unsupported.
pub(super) fn to_roman(mut n: u32, upper: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    const PAIRS: &[(u32, &str)] = &[
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut s = String::new();
    for &(v, r) in PAIRS {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    if upper {
        Some(s.to_ascii_uppercase())
    } else {
        Some(s)
    }
}

/// Official Word footnote letters: a-z, then aa-zz, then aaa-zzz.
pub(super) fn to_letters(n: u32, upper: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    let remaining = u64::from(n);
    let mut width = 1u32;
    let mut first = 1u64;
    loop {
        let count = 26u64;
        let last = first + count - 1;
        if remaining <= last {
            let idx = (remaining - first) as u8;
            let ch = if upper { b'A' + idx } else { b'a' + idx };
            return Some(std::iter::repeat_n(char::from(ch), width as usize).collect());
        }
        first = last + 1;
        width = width.saturating_add(1);
    }
}

/// Official Word chicago marks: asterisk, dagger, double dagger, section, then doubles, then triples.
pub(super) fn chicago_mark(n: u32) -> Option<String> {
    if n == 0 {
        return None;
    }
    const MARKS: [&str; 4] = ["*", "†", "‡", "§"];
    let idx = ((n - 1) % 4) as usize;
    let reps = ((n - 1) / 4) + 1;
    Some(MARKS[idx].repeat(reps as usize))
}

pub(super) fn note_def<'a>(
    plan: &'a NotePlan,
    kind: super::super::para::NoteKind,
    id: &str,
) -> Option<&'a NoteDef> {
    match kind {
        super::super::para::NoteKind::Footnote => plan.footnotes.get(id),
        super::super::para::NoteKind::Endnote => plan.endnotes.get(id),
    }
}

pub(super) fn sect_note_pr_is_plain(pr: &Element) -> bool {
    pr.element_children().all(|child| match child.local_name() {
        "numFmt" => note_fmt_is_supported(child.attr_local("val").unwrap_or("decimal")),
        "numStart" => child
            .attr_local("val")
            .and_then(|s| s.parse::<u32>().ok())
            .is_some(),
        // Official (t486): numRestart continuous|eachSect|eachPage ≡ omitted on
        // a short Hello with no note refs (zero-px). Restart packing when notes
        // exist stays NI in load_note_settings.
        "numRestart" => matches!(
            child.attr_local("val").unwrap_or("continuous"),
            "continuous" | "eachSect" | "eachPage"
        ),
        // Official (t477): endnote pos=sectEnd ≡ docEnd on a single-section
        // Hello with an endnote (ExportAsFixedFormat zero-px). Accept.
        // Official (t486): footnote pos=beneathText ≡ pageBottom/omitted on a
        // short Hello with no footnote refs. Beneath packing with refs stays NI.
        "pos" => matches!(
            child.attr_local("val"),
            None | Some("pageBottom") | Some("docEnd") | Some("sectEnd") | Some("beneathText")
        ),
        "footnote" | "endnote" => true,
        _ => false,
    })
}

pub(super) fn pr_u32(pr: Option<&Element>, local: &str, default: u32) -> Result<u32, Error> {
    let Some(pr) = pr else {
        return Ok(default);
    };
    let Some(el) = pr.child_by_local(local) else {
        return Ok(default);
    };
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    raw.parse().map_err(|_| unsupported())
}

pub(super) fn pr_val<'a>(pr: Option<&'a Element>, local: &str) -> Option<&'a str> {
    pr.and_then(|p| p.child_by_local(local))
        .and_then(|el| el.attr_local("val"))
}

pub(super) fn load_note_settings(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    kind: super::super::para::NoteKind,
) -> Result<(u32, Option<String>, String), Error> {
    // Word 16 paints numFmt from the section footnotePr/endnotePr. A settings-only
    // numFmt still exports as decimal; do not invent settings-driven marks.
    let mut start = 1u32;
    let mut pos = None;
    let mut fmt = "decimal".to_string();
    if let Some(settings_part) = super::super::notes::settings_part_name(pkg, doc_part)? {
        if let Ok(bytes) = pkg.get(&settings_part) {
            let doc = xml::parse(bytes)?;
            if let Some(pr) = doc.root.child_by_local(kind.pr_local()) {
                if !sect_note_pr_is_plain(pr) {
                    return Err(unsupported());
                }
                if let Some(r) = pr_val(Some(pr), "numRestart") {
                    if r != "continuous" {
                        return Err(unsupported());
                    }
                }
                start = pr_u32(Some(pr), "numStart", 1)?;
                pos = pr_val(Some(pr), "pos").map(str::to_string);
            }
        }
    }
    if let Some(pr) = sect.child_by_local(kind.pr_local()) {
        if !sect_note_pr_is_plain(pr) {
            return Err(unsupported());
        }
        // Official (t486): eachSect|eachPage are no-ops only with no note refs
        // (empty-refs path skips this loader). With refs, restart packing stays NI.
        if let Some(r) = pr_val(Some(pr), "numRestart") {
            if r != "continuous" {
                return Err(unsupported());
            }
        }
        if let Some(v) = pr_val(Some(pr), "numFmt") {
            fmt = v.to_string();
        }
        start = pr_u32(Some(pr), "numStart", start)?;
        if let Some(v) = pr_val(Some(pr), "pos") {
            pos = Some(v.to_string());
        }
    }
    let Some(canon) = note_fmt_canonical(&fmt) else {
        return Err(unsupported());
    };
    fmt = canon.to_string();
    if let Some(restart) = pos.as_deref() {
        let _ = restart;
    }
    if let Some(pos) = pos.as_deref() {
        match (kind, pos) {
            (super::super::para::NoteKind::Footnote, "pageBottom") => {}
            // Official (t477): sectEnd ≡ docEnd for endnotes on Export PDF.
            (super::super::para::NoteKind::Endnote, "docEnd" | "sectEnd") => {}
            (super::super::para::NoteKind::Footnote, "beneathText") => {
                return Err(unsupported());
            }
            (_, "pageBottom" | "docEnd") => {}
            _ => return Err(unsupported()),
        }
    }
    Ok((start, pos, fmt))
}

pub(super) fn load_note_defs(
    pkg: &Package,
    doc_part: &str,
    dpi: RenderDpi,
    defaults: &RunFonts,
    kind: super::super::para::NoteKind,
) -> Result<std::collections::BTreeMap<String, NoteDef>, Error> {
    let mut out = std::collections::BTreeMap::new();
    let Some(part) = super::super::notes::part_name(pkg, doc_part, kind)? else {
        return Ok(out);
    };
    let doc = xml::parse(pkg.get(&part)?)?;
    for el in super::super::notes::user_notes(&doc.root, kind) {
        let id = el.attr_local("id").ok_or_else(unsupported)?.to_string();
        let mut paras = Vec::new();
        for child in el.element_children() {
            match child.local_name() {
                "p" => {
                    let mut item =
                        paragraph_kind(pkg, part.as_str(), child, dpi, defaults, None, None)?;
                    bind_self_note_refs(&mut item.para, kind, &id);
                    paras.push(item);
                }
                "tbl" => {
                    paras.push(StoryItem {
                        para: StoryPara::Table(parse_plain_table(
                            pkg,
                            part.as_str(),
                            child,
                            dpi,
                            defaults,
                            0,
                        )?),
                        floats: Vec::new(),
                        bookmark_names: Vec::new(),
                        bookmark_texts: Vec::new(),
                    });
                }
                _ => return Err(unsupported()),
            }
        }
        if paras.is_empty() {
            return Err(unsupported());
        }
        out.insert(id, NoteDef { paras });
    }
    Ok(out)
}

pub(super) fn bind_self_note_refs(
    para: &mut StoryPara,
    kind: super::super::para::NoteKind,
    id: &str,
) {
    match para {
        StoryPara::Mixed(mixed) => bind_self_in_parts(&mut mixed.parts, kind, id),
        StoryPara::Table(table) => {
            for row in &mut table.rows {
                for cell in &mut row.cells {
                    for p in &mut cell.paras {
                        match p {
                            CellPara::Mixed(mixed) => {
                                bind_self_in_parts(&mut mixed.parts, kind, id)
                            }
                            CellPara::Table(inner) => {
                                let mut wrap = StoryPara::Table((**inner).clone());
                                bind_self_note_refs(&mut wrap, kind, id);
                                if let StoryPara::Table(t) = wrap {
                                    **inner = t;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

pub(super) fn bind_self_in_parts(
    parts: &mut [InlinePart],
    kind: super::super::para::NoteKind,
    id: &str,
) {
    for part in parts {
        if let InlinePart::NoteRef {
            kind: k,
            id: ref_id,
            ..
        } = part
        {
            if *k == kind && ref_id.is_empty() {
                *ref_id = id.to_string();
            }
        }
    }
}

pub(super) fn build_note_plan_many(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    stories: &[&[StoryItem]],
    dpi: RenderDpi,
    defaults: &RunFonts,
) -> Result<NotePlan, Error> {
    let mut refs = Vec::new();
    for story in stories {
        refs.extend(story_note_refs(story));
    }
    build_note_plan_for(pkg, doc_part, sect, refs, dpi, defaults)
}

pub(super) fn build_note_plan_for(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    refs: Vec<(super::super::para::NoteKind, String)>,
    dpi: RenderDpi,
    defaults: &RunFonts,
) -> Result<NotePlan, Error> {
    let mut plan = NotePlan {
        footnotes: std::collections::BTreeMap::new(),
        endnotes: std::collections::BTreeMap::new(),
        fn_numbers: std::collections::BTreeMap::new(),
        en_numbers: std::collections::BTreeMap::new(),
        fn_fmt: String::new(),
        en_fmt: String::new(),
    };
    if refs.is_empty() {
        return Ok(plan);
    }
    let (fn_start, _, fn_fmt) =
        load_note_settings(pkg, doc_part, sect, super::super::para::NoteKind::Footnote)?;
    let (en_start, _, en_fmt) =
        load_note_settings(pkg, doc_part, sect, super::super::para::NoteKind::Endnote)?;
    plan.fn_fmt = fn_fmt;
    plan.en_fmt = en_fmt;
    if refs
        .iter()
        .any(|(k, _)| *k == super::super::para::NoteKind::Footnote)
    {
        plan.footnotes = load_note_defs(
            pkg,
            doc_part,
            dpi,
            defaults,
            super::super::para::NoteKind::Footnote,
        )?;
    }
    if refs
        .iter()
        .any(|(k, _)| *k == super::super::para::NoteKind::Endnote)
    {
        plan.endnotes = load_note_defs(
            pkg,
            doc_part,
            dpi,
            defaults,
            super::super::para::NoteKind::Endnote,
        )?;
    }
    let mut fn_n = fn_start;
    let mut en_n = en_start;
    for (kind, id) in refs {
        match kind {
            super::super::para::NoteKind::Footnote => {
                if !plan.footnotes.contains_key(&id) {
                    return Err(unsupported());
                }
                if let std::collections::btree_map::Entry::Vacant(e) = plan.fn_numbers.entry(id) {
                    e.insert(fn_n);
                    fn_n = fn_n.saturating_add(1);
                }
            }
            super::super::para::NoteKind::Endnote => {
                if !plan.endnotes.contains_key(&id) {
                    return Err(unsupported());
                }
                if let std::collections::btree_map::Entry::Vacant(e) = plan.en_numbers.entry(id) {
                    e.insert(en_n);
                    en_n = en_n.saturating_add(1);
                }
            }
        }
    }
    Ok(plan)
}

pub(super) fn note_block_height(
    def: &NoteDef,
    plan: &NotePlan,
    body_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let mut h = 0i64;
    for item in &def.paras {
        let para = resolve_notes_para(&item.para, plan)?;
        h = h.saturating_add(para_block_height(&para, body_w, dpi)?);
        for img in &item.floats {
            h = h.saturating_add(emu_twip(img.cy_emu)?);
        }
    }
    if h <= 0 {
        return Err(unsupported());
    }
    Ok(h)
}

pub(super) fn footnote_area_height(
    ids: &[(super::super::para::NoteKind, String)],
    plan: &NotePlan,
    body_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let mut h = 0i64;
    let mut any = false;
    for (kind, id) in ids {
        if *kind != super::super::para::NoteKind::Footnote {
            continue;
        }
        let def = note_def(plan, *kind, id).ok_or_else(unsupported)?;
        h = h.saturating_add(note_block_height(def, plan, body_w, dpi)?);
        any = true;
    }
    if !any {
        return Ok(0);
    }
    Ok(h.saturating_add(SEP_GAP_BEFORE_TWIP)
        .saturating_add(SEP_THICKNESS_TWIP)
        .saturating_add(SEP_GAP_AFTER_TWIP))
}

pub(super) fn place_note_def(
    page: &mut Page,
    def: &NoteDef,
    plan: &NotePlan,
    margin_left: i64,
    body_w: i64,
    y: &mut i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    for item in &def.paras {
        let para = resolve_notes_para(&item.para, plan)?;
        for img in &item.floats {
            let h = emu_twip(img.cy_emu)?;
            page.images.push(ImageBlit {
                left_twip: margin_left,
                top_twip: *y,
                width_px: img.width_px,
                height_px: img.height_px,
                rgba: img.rgba.clone(),
                front: false,
                watermark: false,
            });
            *y = y.saturating_add(h);
        }
        match &para {
            StoryPara::Empty(flow) => {
                let adv = line_advance_spaced(NOTE_BODY_SZ, flow.line)?;
                *y = y.saturating_add(flow.before.max(0)).saturating_add(adv);
            }
            StoryPara::Text(text) => {
                if text.em != EmKind::None
                    || text.outline
                    || text.emboss
                    || text.imprint
                    || text.shadow
                    || !text.bar_tabs_twip.is_empty()
                    || text.fonts.cs_on
                    || text.bidi
                {
                    // Official em=dot, outline, emboss/imprint/shadow/bar, w:cs, or bidi in a footnote/endnote body was not measured.
                    return Err(unsupported());
                }
                *y = y.saturating_add(text.before_twip.max(0));
                let sz = if text.sz_set { text.sz } else { NOTE_BODY_SZ };
                let adv = line_advance_spaced(sz, text.line)?;
                let left = margin_left.saturating_add(text.indent_twip.max(0));
                page.texts.push(TextLine {
                    text: text.text.clone(),
                    sz,
                    left_twip: left,
                    paint_origin_x: -1.0,
                    top_twip: *y,
                    body_w_twip: body_w.saturating_sub(text.indent_twip.max(0)),
                    fonts: text.fonts.clone(),
                    color: text.color,
                    bold: text.bold,
                    italic: text.italic,
                    super_script: text.super_script,
                    vert_align: VertAlign::Baseline,
                    body_sz: sz,
                    char_spacing_twip: 0,
                    pair_kern: false,
                    w_scale_pct: text.w_scale_pct,
                    underline: UnderlineKind::None,
                    underline_color: None,
                    strike: StrikeKind::None,

                    outline: false,
                    outline_width_pt: 0.14,
                    outline_color: [0, 0, 0],
                    outline_fill_under: false,
                    outline_algn_inset: false,
                    outline_cmpd_dbl: false,

                    emboss: false,

                    imprint: false,
                    shadow: false,
                    justify: JustifyPaint::None,
                    justify_gap_twip: 0,
                    justify_rem: 0,
                    auto_space: AutoSpace::default(),
                });
                *y = y.saturating_add(adv).saturating_add(text.after_twip.max(0));
            }
            StoryPara::Mixed(mixed) => {
                *y = y.saturating_add(mixed.before_twip.max(0));
                let content_w = body_w.saturating_sub(mixed.indent_twip.max(0));
                let left_base = margin_left.saturating_add(mixed.indent_twip.max(0));
                let lines = wrap_mixed_lines(mixed, left_base, content_w, dpi)?;
                for line in &lines {
                    place_mixed_line(page, line, *y, dpi)?;
                    *y = y.saturating_add(line.height_twip);
                }
                *y = y.saturating_add(mixed.after_twip.max(0));
            }
            StoryPara::Table(table) => {
                let (left, laid) = laid_out_table(table, margin_left, body_w)?;
                let row_heights = table_row_heights(&laid, dpi)?;
                let table_h: i64 = row_heights.iter().copied().sum();
                page.tables.push(TableBlit {
                    left_twip: left,
                    top_twip: *y,
                    col_widths: laid.col_widths.clone(),
                    row_heights: row_heights.clone(),
                    fills: laid.fills.clone(),
                    pattern_fills: laid.pattern_fills.clone(),
                    borders: laid.borders,
                    merges: laid.merges.clone(),
                    cell_borders: laid.cell_borders.clone(),
                });
                place_table_cells(&laid, left, *y, &row_heights, dpi, page)?;
                *y = y.saturating_add(table_h);
            }
            StoryPara::Image(img) => {
                *y = y.saturating_add(img.before_twip.max(0));
                let h = emu_twip(img.cy_emu)?;
                page.images.push(ImageBlit {
                    left_twip: margin_left.saturating_add(img.indent_twip.max(0)),
                    top_twip: *y,
                    width_px: img.width_px,
                    height_px: img.height_px,
                    rgba: img.rgba.clone(),
                    front: false,
                    watermark: false,
                });
                *y = y.saturating_add(h).saturating_add(img.after_twip.max(0));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod page_num_fmt_tests {
    use super::*;

    #[test]
    fn english_ordinal_suffix_matches_official() {
        assert_eq!(format_english_ordinal_suffix(1), "1st");
        assert_eq!(format_english_ordinal_suffix(2), "2nd");
        assert_eq!(format_english_ordinal_suffix(3), "3rd");
        assert_eq!(format_english_ordinal_suffix(4), "4th");
        assert_eq!(format_english_ordinal_suffix(11), "11th");
        assert_eq!(format_english_ordinal_suffix(12), "12th");
        assert_eq!(format_english_ordinal_suffix(13), "13th");
        assert_eq!(format_english_ordinal_suffix(21), "21st");
        assert_eq!(format_english_ordinal_suffix(22), "22nd");
        assert_eq!(format_english_ordinal_suffix(23), "23rd");
        assert_eq!(format_english_ordinal_suffix(111), "111th");
        assert_eq!(format_english_ordinal_suffix(112), "112th");
        assert_eq!(format_english_ordinal_suffix(113), "113th");
    }

    #[test]
    fn english_cardinal_and_ordinal_text_match_official() {
        assert_eq!(to_english_cardinal(1).unwrap(), "one");
        assert_eq!(to_english_cardinal(21).unwrap(), "twenty-one");
        assert_eq!(to_english_cardinal(40).unwrap(), "forty");
        assert_eq!(to_english_cardinal(101).unwrap(), "one hundred one");
        assert_eq!(
            to_english_cardinal(1100).unwrap(),
            "one thousand one hundred"
        );
        assert_eq!(to_english_cardinal(10000).unwrap(), "ten thousand");
        assert_eq!(to_english_ordinal_text(1).unwrap(), "first");
        assert_eq!(to_english_ordinal_text(21).unwrap(), "twenty-first");
        assert_eq!(to_english_ordinal_text(30).unwrap(), "thirtieth");
        assert_eq!(to_english_ordinal_text(100).unwrap(), "one hundredth");
        assert_eq!(to_english_ordinal_text(101).unwrap(), "one hundred first");
        assert_eq!(to_english_ordinal_text(200).unwrap(), "two hundredth");
        assert_eq!(
            to_english_ordinal_text(1100).unwrap(),
            "one thousand one hundredth"
        );
        assert_eq!(to_english_ordinal_text(1000).unwrap(), "one thousandth");
    }

    #[test]
    fn russian_page_letters_skip_yo_short_i_hard_soft() {
        assert_eq!(to_russian_letters(1, false).unwrap(), "а");
        assert_eq!(to_russian_letters(10, false).unwrap(), "к");
        assert_eq!(to_russian_letters(29, false).unwrap(), "я");
        assert_eq!(to_russian_letters(30, false).unwrap(), "аа");
        assert_eq!(to_russian_letters(100, false).unwrap(), "нннн");
        assert_eq!(to_russian_letters(1, true).unwrap(), "А");
        assert_eq!(to_russian_letters(26, true).unwrap(), "Ы");
        assert_eq!(format_page_number(1, "numberInDash").unwrap(), "- 1 -");
        assert_eq!(format_page_number(21, "numberInDash").unwrap(), "- 21 -");
        assert_eq!(format_page_number(1, "ordinal").unwrap(), "1st");
        assert_eq!(format_page_number(1, "russianLower").unwrap(), "а");
    }
}
