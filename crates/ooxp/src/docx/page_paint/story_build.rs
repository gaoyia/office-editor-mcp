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

pub(super) fn place_separator(page: &mut Page, margin_left: i64, y: &mut i64) {
    *y = y.saturating_add(SEP_GAP_BEFORE_TWIP);
    page.rules.push(RuleBlit {
        left_twip: margin_left,
        top_twip: *y,
        width_twip: SEP_WIDTH_TWIP,
        thickness_twip: SEP_THICKNESS_TWIP,
        color: [0, 0, 0],
    });
    *y = y
        .saturating_add(SEP_THICKNESS_TWIP)
        .saturating_add(SEP_GAP_AFTER_TWIP);
}

pub(super) fn resolve_notes_parts(
    parts: &[InlinePart],
    plan: &NotePlan,
) -> Result<Vec<InlinePart>, Error> {
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            InlinePart::NoteRef {
                kind,
                id,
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
            } => {
                // Official (t583): orphan body footnoteRef/endnoteRef (empty id,
                // never bound) paint as baseline decimal "1" — pixel-identical to
                // plain text "1" / "1Hello". Bound ids (footnoteReference or
                // note-body footnoteRef after bind_self_note_refs) keep superscript.
                let orphan = id.is_empty();
                let n = if orphan {
                    1
                } else {
                    note_number(plan, *kind, id).ok_or_else(unsupported)?
                };
                let text = format_note_number(
                    n,
                    if orphan {
                        "decimal"
                    } else {
                        note_fmt(plan, *kind)
                    },
                )?;
                out.push(InlinePart::Text {
                    text,
                    sz: if orphan { *sz } else { super_sz(*sz) },
                    fonts: fonts.clone(),
                    color: *color,
                    color_set: *color_set,
                    bold: *bold,
                    bold_set: *bold_set,
                    italic: *italic,
                    italic_set: *italic_set,
                    sz_set: *sz_set,
                    fonts_set: *fonts_set,
                    super_script: !orphan,
                    line_sz: *sz,
                    char_spacing_twip: 0,
                    pair_kern: false,
                    fit_text_twip: None,
                    has_no_break_hyphen: false,
                    has_soft_hyphen: false,
                    vert_align: VertAlign::Baseline,
                    w_scale_pct: 100,
                    highlight: None,
                    underline: UnderlineKind::None,
                    underline_color: None,
                    strike: StrikeKind::None,
                    em: EmKind::None,
                    outline: false,
                    outline_width_pt: 0.14,
                    outline_color: [0, 0, 0],
                    outline_fill_under: false,
                    outline_algn_inset: false,
                    outline_cmpd_dbl: false,
                    emboss: false,
                    imprint: false,
                    shadow: false,

                    run_bdr: None,
                    ea_vert: false,
                    ea_combine: false,
                    ea_combine_brackets: 0,
                    perm_brackets: false,
                });
            }
            other => out.push(other.clone()),
        }
    }
    Ok(out)
}

pub(super) fn resolve_notes_para(para: &StoryPara, plan: &NotePlan) -> Result<StoryPara, Error> {
    match para {
        StoryPara::Mixed(mixed) => {
            let parts = resolve_notes_parts(&mixed.parts, plan)?;
            Ok(StoryPara::Mixed(clone_mixed_with_parts(mixed, parts)))
        }
        StoryPara::Table(table) => Ok(StoryPara::Table(resolve_notes_table(table, plan)?)),
        other => Ok(other.clone()),
    }
}

pub(super) fn resolve_notes_cell(para: &CellPara, plan: &NotePlan) -> Result<CellPara, Error> {
    match para {
        CellPara::Mixed(mixed) => {
            let parts = resolve_notes_parts(&mixed.parts, plan)?;
            Ok(CellPara::Mixed(clone_mixed_with_parts(mixed, parts)))
        }
        CellPara::Table(table) => Ok(CellPara::Table(Box::new(resolve_notes_table(table, plan)?))),
        other => Ok(other.clone()),
    }
}

pub(super) fn resolve_notes_table(
    table: &PendingTable,
    plan: &NotePlan,
) -> Result<PendingTable, Error> {
    let mut out = table.clone();
    for row in &mut out.rows {
        for cell in &mut row.cells {
            let mut paras = Vec::with_capacity(cell.paras.len());
            for p in &cell.paras {
                paras.push(resolve_notes_cell(p, plan)?);
            }
            cell.paras = paras;
        }
    }
    Ok(out)
}

pub(super) fn paint_rule(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rule: &RuleBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let x0 = twip_px_unclamped(rule.left_twip, dpi)? as i32;
    let y0 = twip_px_unclamped(rule.top_twip, dpi)? as i32;
    let rw = twip_px_unclamped(rule.width_twip, dpi)?.max(1) as i32;
    let rh = twip_px_unclamped(rule.thickness_twip, dpi)?.max(1) as i32;
    // Official ExportAsFixedFormat @96dpi of w:separator (t677b): a 15-twip
    // rule lands as one dark row plus a light AA row above (e.g. 33 + 239 on
    // white). Hard 1px black alone often disappears when the page PNG is
    // scaled in a viewer; match the PDF AA footprint for thin horizontal rules.
    let thin_h_rule = rh == 1 && rw > rh * 4;
    for y in y0..(y0 + rh) {
        if y < 0 || y >= height as i32 {
            continue;
        }
        for x in x0..(x0 + rw) {
            if x < 0 || x >= width as i32 {
                continue;
            }
            let i = (y as usize * width as usize + x as usize) * 3;
            rgb[i..i + 3].copy_from_slice(&rule.color);
        }
    }
    if thin_h_rule {
        let y_aa = y0 - 1;
        if y_aa >= 0 && y_aa < height as i32 {
            // Coverage ~1/16 of the stroke onto the row above (255 - (255-c)/16).
            let aa = [
                255 - (255 - rule.color[0]) / 16,
                255 - (255 - rule.color[1]) / 16,
                255 - (255 - rule.color[2]) / 16,
            ];
            for x in x0..(x0 + rw) {
                if x < 0 || x >= width as i32 {
                    continue;
                }
                let i = (y_aa as usize * width as usize + x as usize) * 3;
                // Only lighten blank/near-white; do not erase existing ink.
                if rgb[i] > 240 && rgb[i + 1] > 240 && rgb[i + 2] > 240 {
                    rgb[i..i + 3].copy_from_slice(&aa);
                }
            }
        }
    }
    Ok(())
}

/// Official ST_Shd stripe/cross (t597): 8x8 DeviceGray mask tiled every 0.96pt
/// (bit = 0.12pt = 2.4twip), page-absolute phase (i+1)%8 into the PDF mask
/// (official @600dpi: ink on bits 7,0,1,2). Render an integer supersample grid
/// where one sample = one bit, then box-filter into each destination pixel —
/// same path as comparing official PDF @600dpi BOX-down to 96.
pub(super) fn paint_pattern_fill(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    blit: &PatternFillBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let x0 = twip_px_unclamped(blit.left_twip, dpi)? as i32;
    let y0 = twip_px_unclamped(blit.top_twip, dpi)? as i32;
    let rw = twip_px_unclamped(blit.width_twip, dpi)?.max(1) as i32;
    let rh = twip_px_unclamped(blit.thickness_twip, dpi)?.max(1) as i32;
    let dpi_f = dpi.get();
    // Samples per destination pixel: bit is 0.12pt; px is 72/dpi pt.
    // spp ≈ (72/dpi) / 0.12 = 600/dpi. Use round for integer box filter.
    let spp = ((600.0 / dpi_f) + 0.5).floor().max(1.0) as i32;
    let twip_per_bit = 2.4_f64; // 0.12pt
    for y in y0..(y0 + rh) {
        if y < 0 || y >= height as i32 {
            continue;
        }
        for x in x0..(x0 + rw) {
            if x < 0 || x >= width as i32 {
                continue;
            }
            // Destination pixel covers twips [x, x+1) * 1440/dpi in continuous space.
            let left_twip = (x as f64) * 1440.0 / dpi_f;
            let top_twip = (y as f64) * 1440.0 / dpi_f;
            let mut fg_n = 0i32;
            let mut tot = 0i32;
            for sy in 0..spp {
                for sx in 0..spp {
                    let xt = (left_twip + ((sx as f64) + 0.5) * (1440.0 / dpi_f) / (spp as f64))
                        .floor() as i64;
                    let yt = (top_twip + ((sy as f64) + 0.5) * (1440.0 / dpi_f) / (spp as f64))
                        .floor() as i64;
                    let col =
                        ((xt as f64 / twip_per_bit).floor() as i64 + 1).rem_euclid(8) as usize;
                    let row =
                        ((yt as f64 / twip_per_bit).floor() as i64 + 1).rem_euclid(8) as usize;
                    let bit = (blit.mask[row] >> (7 - col)) & 1;
                    if bit == 0 {
                        fg_n += 1;
                    }
                    tot += 1;
                }
            }
            let color = if fg_n == 0 {
                blit.bg
            } else if fg_n == tot {
                blit.fg
            } else {
                let f = fg_n as u32;
                let b = (tot - fg_n) as u32;
                let t = tot as u32;
                [
                    ((u32::from(blit.fg[0]) * f + u32::from(blit.bg[0]) * b + t / 2) / t) as u8,
                    ((u32::from(blit.fg[1]) * f + u32::from(blit.bg[1]) * b + t / 2) / t) as u8,
                    ((u32::from(blit.fg[2]) * f + u32::from(blit.bg[2]) * b + t / 2) / t) as u8,
                ]
            };
            let i = (y as usize * width as usize + x as usize) * 3;
            rgb[i..i + 3].copy_from_slice(&color);
        }
    }
    Ok(())
}

pub(super) fn quantized_page_bottom(margin_top: i64, body_h: i64) -> Result<i64, Error> {
    let adv11 = line_advance_twip(DEFAULT_SZ)?;
    let lines_fit = (body_h as u64).saturating_mul(LINE_DEN) / LINE_NUM;
    let usable = (lines_fit as i64).saturating_mul(adv11).min(body_h);
    Ok(margin_top.saturating_add(usable))
}

pub(super) fn apply_footnote_areas(
    pages: &mut [Page],
    plan: &NotePlan,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let page_bottom = quantized_page_bottom(margin_top, body_h)?;
    for page in pages.iter_mut() {
        let mut seen = std::collections::BTreeSet::new();
        let mut ids = Vec::new();
        for (kind, id) in &page.note_refs {
            if *kind != super::super::para::NoteKind::Footnote {
                continue;
            }
            if seen.insert(id.clone()) {
                ids.push(id.clone());
            }
        }
        if ids.is_empty() {
            continue;
        }
        let reserve = footnote_area_height(&page.note_refs.to_vec(), plan, body_w, dpi)?;
        if reserve <= 0 {
            continue;
        }
        let mut y = page_bottom.saturating_sub(reserve);
        place_separator(page, margin_left, &mut y);
        for id in ids {
            let def = note_def(plan, super::super::para::NoteKind::Footnote, &id)
                .ok_or_else(unsupported)?;
            place_note_def(page, def, plan, margin_left, body_w, &mut y, dpi)?;
        }
    }
    Ok(())
}

pub(super) fn apply_endnotes(
    pages: &mut Vec<Page>,
    stories: &[&[StoryItem]],
    plan: &NotePlan,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let mut seen = std::collections::BTreeSet::new();
    let mut ids = Vec::new();
    for story in stories {
        for (kind, id) in story_note_refs(story) {
            if kind != super::super::para::NoteKind::Endnote {
                continue;
            }
            if seen.insert(id.clone()) {
                ids.push(id);
            }
        }
    }
    if ids.is_empty() {
        return Ok(());
    }
    let page_bottom = quantized_page_bottom(margin_top, body_h)?;
    let last = pages.last().ok_or_else(unsupported)?;
    let has_fn = last
        .note_refs
        .iter()
        .any(|(k, _)| *k == super::super::para::NoteKind::Footnote);
    let content_bottom = page_content_bottom(last, dpi)?;
    let mut y;
    if has_fn || content_bottom.saturating_add(SEP_GAP_BEFORE_TWIP) >= page_bottom {
        pages.push(Page::default());
        y = margin_top;
    } else {
        y = content_bottom;
    }
    let page = pages.last_mut().ok_or_else(unsupported)?;
    place_separator(page, margin_left, &mut y);
    for id in ids {
        let def =
            note_def(plan, super::super::para::NoteKind::Endnote, &id).ok_or_else(unsupported)?;
        let h = note_block_height(def, plan, body_w, dpi)?;
        if y.saturating_add(h) > page_bottom && y > margin_top {
            pages.push(Page::default());
            y = margin_top;
        }
        let page = pages.last_mut().ok_or_else(unsupported)?;
        if y.saturating_add(h) > page_bottom {
            return Err(unsupported());
        }
        place_note_def(page, def, plan, margin_left, body_w, &mut y, dpi)?;
    }
    Ok(())
}

pub(super) fn resolve_parts(
    parts: &[InlinePart],
    ctx: &FieldCtx,
) -> Result<Vec<InlinePart>, Error> {
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            InlinePart::Field {
                instr,
                cached,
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
            } => {
                let text = resolve_field_instr(instr, cached, ctx)?;
                if !text.is_empty() {
                    out.push(InlinePart::Text {
                        text,
                        sz: *sz,
                        fonts: fonts.clone(),
                        color: *color,
                        color_set: *color_set,
                        bold: *bold,
                        bold_set: *bold_set,
                        italic: *italic,
                        italic_set: *italic_set,
                        sz_set: *sz_set,
                        fonts_set: *fonts_set,
                        super_script: false,
                        line_sz: *sz,
                        char_spacing_twip: 0,
                        pair_kern: false,
                        fit_text_twip: None,
                        has_no_break_hyphen: false,
                        has_soft_hyphen: false,
                        vert_align: VertAlign::Baseline,
                        w_scale_pct: 100,
                        highlight: None,
                        underline: UnderlineKind::None,
                        underline_color: None,
                        strike: StrikeKind::None,
                        em: EmKind::None,
                        outline: false,
                        outline_width_pt: 0.14,
                        outline_color: [0, 0, 0],
                        outline_fill_under: false,
                        outline_algn_inset: false,
                        outline_cmpd_dbl: false,
                        emboss: false,
                        imprint: false,
                        shadow: false,

                        run_bdr: None,
                        ea_vert: false,
                        ea_combine: false,
                        ea_combine_brackets: 0,
                        perm_brackets: false,
                    });
                }
            }
            other => out.push(other.clone()),
        }
    }
    Ok(out)
}

pub(super) fn clone_mixed_with_parts(mixed: &PendingMixed, parts: Vec<InlinePart>) -> PendingMixed {
    PendingMixed {
        parts,
        indent_twip: mixed.indent_twip,
        before_twip: mixed.before_twip,
        after_twip: mixed.after_twip,
        line: mixed.line,
        page_break_before: mixed.page_break_before,
        keep_next: mixed.keep_next,
        keep_lines: mixed.keep_lines,
        widow_control: mixed.widow_control,
        word_wrap_off: mixed.word_wrap_off,
        auto_space: mixed.auto_space,
        contextual_spacing: mixed.contextual_spacing,
        shd_fill: mixed.shd_fill,
        para_style: mixed.para_style.clone(),
    }
}

pub(super) fn resolve_cell_para(para: &CellPara, ctx: &FieldCtx) -> Result<CellPara, Error> {
    match para {
        CellPara::Mixed(mixed) if parts_have_fields(&mixed.parts) => {
            // Official ExportAsFixedFormat: cell TOC cached "x" is pixel-identical
            // to a plain cell "x". Paint the resolved cached result. Any 1px lib
            // letter shift vs locked cell typo is a residual, not overfitted.
            Ok(CellPara::Mixed(clone_mixed_with_parts(
                mixed,
                resolve_parts(&mixed.parts, ctx)?,
            )))
        }
        CellPara::Table(table) if cell_para_has_fields(para) => {
            Ok(CellPara::Table(Box::new(resolve_table(table, ctx)?)))
        }
        other => Ok(other.clone()),
    }
}

pub(super) fn resolve_table(table: &PendingTable, ctx: &FieldCtx) -> Result<PendingTable, Error> {
    let mut rows = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        let mut cells = Vec::with_capacity(row.cells.len());
        for cell in &row.cells {
            let mut paras = Vec::with_capacity(cell.paras.len());
            for para in &cell.paras {
                paras.push(resolve_cell_para(para, ctx)?);
            }
            cells.push(PendingCellBuild {
                fill: cell.fill,
                pattern_fill: cell.pattern_fill,
                tc_w: cell.tc_w,
                grid_span: cell.grid_span,
                v_merge: cell.v_merge,
                h_merge: cell.h_merge,
                v_align: cell.v_align,
                borders: cell.borders,
                fit_text: cell.fit_text,
                text_dir: cell.text_dir,
                margin_top: cell.margin_top,
                margin_left: cell.margin_left,
                margin_bottom: cell.margin_bottom,
                margin_right: cell.margin_right,
                paras,
            });
        }
        rows.push(PendingRowBuild {
            height: row.height,
            jc: row.jc,
            cells,
        });
    }
    Ok(PendingTable {
        indent_twip: table.indent_twip,
        width_pct: table.width_pct,
        jc: table.jc,
        col_widths: table.col_widths.clone(),
        margin_top: table.margin_top,
        margin_left: table.margin_left,
        margin_bottom: table.margin_bottom,
        margin_right: table.margin_right,
        cell_spacing_dxa: table.cell_spacing_dxa,
        rows,
        fills: table.fills.clone(),
        pattern_fills: table.pattern_fills.clone(),
        borders: table.borders,
        merges: table.merges.clone(),
        cell_borders: table.cell_borders.clone(),
    })
}

/// None：无需改写，可继续借用原段。
pub(super) fn resolve_para(para: &StoryPara, ctx: &FieldCtx) -> Result<Option<StoryPara>, Error> {
    if !para_has_fields(para) {
        return Ok(None);
    }
    match para {
        StoryPara::Mixed(mixed) => Ok(Some(StoryPara::Mixed(clone_mixed_with_parts(
            mixed,
            resolve_parts(&mixed.parts, ctx)?,
        )))),
        StoryPara::Table(table) => Ok(Some(StoryPara::Table(resolve_table(table, ctx)?))),
        StoryPara::Empty(_) | StoryPara::Text(_) | StoryPara::Image(_) => Ok(None),
    }
}

/// 构建故事时决定 DATE 的排版字符串。分页里的 `resolve_field_instr` 只复用它。
fn date_layout_cache<'a>(
    instr: &str,
    cached: &'a str,
    fld_lock: Option<&str>,
) -> Result<std::borrow::Cow<'a, str>, Error> {
    if !instr_is_date(instr) {
        return Ok(cached.into());
    }
    let paint = date_paint(instr)?;
    let locked = match fld_lock {
        Some(raw) => on_off_token(raw)?,
        None => false,
    };
    if locked || paint == DatePaint::Cache {
        return Ok(cached.into());
    }
    #[cfg(windows)]
    {
        let (year, month, day, _) = local_ymd_wday()?;
        format_date_mdyyyy(year, month, day).map(Into::into)
    }
    #[cfg(not(windows))]
    {
        Ok(cached.into())
    }
}

fn instr_is_date(instr: &str) -> bool {
    field_instr_parts(instr).0.eq_ignore_ascii_case("DATE")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DatePaint {
    /// 未锁定时在 Windows 上画本地 `M/d/yyyy`。
    Local,
    /// 显式格式或其他原先就接受的写法，沿用包内结果。
    Cache,
}

/// 裸 `DATE`，或只带 `\* MERGEFORMAT`（空格可有可无）时画本地默认日期。
/// `\@` 与粘连的 `\*ARABIC` 保留缓存。其余不支持的开关仍报未实现。
fn date_paint(instr: &str) -> Result<DatePaint, Error> {
    field_instr_name(instr)?;
    if date_instr_is_live_default(instr) {
        return Ok(DatePaint::Local);
    }
    Ok(DatePaint::Cache)
}

fn date_instr_is_live_default(instr: &str) -> bool {
    let (_, rest) = field_instr_parts(instr);
    let rest = rest.trim();
    rest.is_empty()
        || rest
            .strip_prefix('\\')
            .and_then(|tail| tail.trim_start().strip_prefix('*'))
            .is_some_and(|arg| arg.trim().eq_ignore_ascii_case("MERGEFORMAT"))
}

/// 月、日不补零。预设日期和 Windows 本地日期都走这里。
#[cfg(any(windows, test))]
fn format_date_mdyyyy(year: i32, month: u32, day: u32) -> Result<String, Error> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(unsupported());
    }
    Ok(format!("{month}/{day}/{year:04}"))
}

fn on_off_token(raw: &str) -> Result<bool, Error> {
    match raw {
        "1" | "true" | "on" => Ok(true),
        "0" | "false" | "off" => Ok(false),
        _ => Err(unsupported()),
    }
}

pub(super) fn resolve_field_instr(
    instr: &str,
    cached: &str,
    ctx: &FieldCtx,
) -> Result<String, Error> {
    let name = field_instr_name(instr)?;
    match name.as_str() {
        // Official (t581): PAGE / bare w:pgNum follow sectPr pgNumType/@fmt.
        "PAGE" => format_page_number(ctx.page_no, &ctx.page_num_fmt),
        // Official (t581): NUMPAGES / SECTIONPAGES ignore pgNumType fmt (decimal).
        "NUMPAGES" => Ok(ctx.num_pages.to_string()),
        "SECTIONPAGES" => Ok(ctx.section_pages.to_string()),
        // Official t654 fldSimple TIME: ExportAsFixedFormat paints the export-time
        // local clock, not the cached result (sample cache was "Hello"; PDF text was
        // "7:18 PM" with creationDate D:20261213191828+08'00'). Format measured from
        // that PDF / Content.Text: h:mm AM/PM, no leading zero on hour, zero-padded
        // minutes, single space before uppercase AM/PM. Bare TIME only; \@ stays NI.
        "TIME" => {
            let upper = instr.to_ascii_uppercase();
            if upper.contains("\\@") {
                return Err(unsupported());
            }
            time_field_text()
        }
        // DATE 的本地日期已在构建故事时写入排版字符串，分页不再读系统时间。
        "DATE" | "CREATEDATE" | "SAVEDATE" | "PRINTDATE" | "TITLE" | "AUTHOR" | "LASTSAVEDBY"
        | "FILENAME" | "SUBJECT" | "KEYWORDS" | "COMMENTS" | "COMPANY" | "MANAGER"
        | "DOCPROPERTY" => Ok(cached.to_string()),
        // Official typo of a short unwrapped TOC field paints the cached
        // result only. Word ExportAsFixedFormat did not rebuild the TOC
        // from headings, even when the field was dirty. Do not invent
        // tab leaders, hyperlinks, or outline collection.
        "TOC" => {
            // Official t382 toc-tab: a literal tab in the cached TOC result
            // paints as a space-width gap, not as the next tab stop.
            // Line breaks and page/column breaks in the cache stay NI.
            if cached.contains('\n') || cached.contains('\u{0c}') || cached.contains('\u{0e}') {
                return Err(unsupported());
            }
            Ok(cached.replace('\t', " "))
        }
        "PAGEREF" => {
            let bookmark = field_bookmark_name(instr)?;
            match ctx.bookmark_pages.get(&bookmark) {
                Some(page) => Ok(page.to_string()),
                // Forward references are filled on a later layout pass; a
                // provisional digit keeps the first pass from failing.
                None => Ok("0".into()),
            }
        }
        "REF" => {
            let bookmark = field_bookmark_name(instr)?;
            match ctx.bookmark_texts.get(&bookmark) {
                Some(text) => Ok(text.clone()),
                None if !ctx.bookmarks_ready => Ok(String::new()),
                None => Err(unsupported()),
            }
        }
        _ => Err(unsupported()),
    }
}

fn field_instr_parts(instr: &str) -> (&str, &str) {
    let s = instr.trim();
    let split = s
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(s.len());
    s.split_at(split)
}

pub(super) fn field_instr_name(instr: &str) -> Result<String, Error> {
    let (name, rest) = field_instr_parts(instr);
    if name.is_empty() {
        return Err(unsupported());
    }
    let name = name.to_ascii_uppercase();
    let mut pending = rest;
    while let Some(idx) = pending.find('\\') {
        let after = pending[idx + 1..].trim_start();
        let (switch, mut leftover) = after.split_at(
            after
                .find(|c: char| c.is_whitespace())
                .unwrap_or(after.len()),
        );
        let switch = switch.trim();
        if switch.is_empty() {
            return Err(unsupported());
        }
        let flag = switch.as_bytes()[0].to_ascii_uppercase() as char;
        let arg = switch[1..].trim();
        match flag {
            '*' => {
                if name == "DATE" && arg.is_empty() {
                    // DATE 也接受开关和 MERGEFORMAT 分写，不改其他域的解析。
                    let tail = leftover.trim_start();
                    let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
                    let (kind, next) = tail.split_at(end);
                    if !kind.eq_ignore_ascii_case("MERGEFORMAT") {
                        return Err(unsupported());
                    }
                    leftover = next;
                } else if !arg.trim_matches('"').eq_ignore_ascii_case("MERGEFORMAT")
                    && !arg.trim_matches('"').eq_ignore_ascii_case("ARABIC")
                {
                    return Err(unsupported());
                }
            }
            '@' => {
                // 日期格式开关：本切片只用包内已保存的域结果，不按开关现场计算。
            }
            'P' if name == "FILENAME" => {}
            'H' if name == "REF" || name == "PAGEREF" || name == "NOTEREF" => {}
            // Official typo of TOC \o "N-M" / \c "Caption" / \h \z \u with
            // a short single-line cached result (no tab) is typo-identical to a
            // bare TOC that paints the same cache. Do not invent tab leaders
            // or live TOC rebuild.
            'O' | 'C' if name == "TOC" => {
                let range = if !arg.is_empty() {
                    arg.trim_matches('"').to_string()
                } else {
                    let trimmed = leftover.trim_start();
                    if trimmed.starts_with('"') {
                        if let Some(end) = trimmed[1..].find('"') {
                            trimmed[1..=end].to_string()
                        } else {
                            return Err(unsupported());
                        }
                    } else {
                        return Err(unsupported());
                    }
                };
                if flag == 'O' {
                    // Measured: "1-2" / "1-3" / "1-9" are 0-px vs bare cache.
                    let ok = range.contains('-')
                        && range.split_once('-').is_some_and(|(a, b)| {
                            !a.is_empty()
                                && !b.is_empty()
                                && a.chars().all(|c| c.is_ascii_digit())
                                && b.chars().all(|c| c.is_ascii_digit())
                        });
                    if !ok {
                        return Err(unsupported());
                    }
                } else if range.is_empty() || range.chars().any(|c| c == '"' || c.is_control()) {
                    return Err(unsupported());
                }
            }
            'H' | 'Z' | 'U' if name == "TOC" => {
                if !arg.is_empty() {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
        pending = leftover;
        // skip quoted argument after \@ "..." if the quote was separate
        let trimmed = pending.trim_start();
        if trimmed.starts_with('"') {
            if let Some(end) = trimmed[1..].find('"') {
                pending = &trimmed[end + 2..];
            }
        }
    }
    Ok(name)
}

pub(super) fn fld_simple_cached(el: &Element) -> String {
    element_text(el)
}

/// 简单 DATE 的已存结果写在内部 `w:t`。其他域仍用 `fld_simple_cached` 的直接文本。
fn simple_date_result(el: &Element) -> String {
    let mut out = String::new();
    append_result_t(el, &mut out);
    out
}

fn append_result_t(el: &Element, out: &mut String) {
    for child in el.element_children() {
        match child.local_name() {
            "t" => out.push_str(&element_text(child)),
            "instrText" => {}
            _ => append_result_t(child, out),
        }
    }
}

pub(super) fn field_bookmark_name(instr: &str) -> Result<String, Error> {
    let s = instr.trim();
    let rest = s
        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
        .trim_start();
    let name = if rest.starts_with('"') {
        let end = rest[1..].find('"').ok_or_else(unsupported)?;
        rest[1..=end].to_string()
    } else {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '\\')
            .unwrap_or(rest.len());
        rest[..end].to_string()
    };
    if name.is_empty() {
        return Err(unsupported());
    }
    Ok(name)
}

pub(super) fn attach_para_bookmarks(mut item: StoryItem, p: &Element) -> Result<StoryItem, Error> {
    let (names, texts) = para_bookmarks(p)?;
    item.bookmark_names = names;
    item.bookmark_texts = texts;
    Ok(item)
}

pub(super) fn para_bookmarks(p: &Element) -> Result<(Vec<String>, Vec<(String, String)>), Error> {
    let mut names = Vec::new();
    let mut open: Vec<(String, String, String)> = Vec::new();
    let mut texts = Vec::new();
    for child in p.element_children() {
        match child.local_name() {
            "bookmarkStart" => {
                ignore_bookmark(child)?;
                let id = child.attr_local("id").ok_or_else(unsupported)?.to_string();
                let name = child
                    .attr_local("name")
                    .ok_or_else(unsupported)?
                    .to_string();
                // Official (t517): empty bookmark name ≡ omitted (no REF target).
                if name.is_empty() {
                    continue;
                }
                names.push(name.clone());
                open.push((id, name, String::new()));
            }
            "bookmarkEnd" => {
                ignore_bookmark(child)?;
                let id = child.attr_local("id").ok_or_else(unsupported)?;
                if let Some(i) = open.iter().position(|(open_id, _, _)| open_id == id) {
                    let (_, name, text) = open.remove(i);
                    texts.push((name, text));
                }
            }
            "r" => {
                let piece = run_bookmark_text(child);
                for (_, _, text) in open.iter_mut() {
                    text.push_str(&piece);
                }
            }
            _ => {}
        }
    }
    Ok((names, texts))
}

pub(super) fn run_bookmark_text(run: &Element) -> String {
    let mut out = String::new();
    for child in run.element_children() {
        match child.local_name() {
            "t" => out.push_str(&child.text_content()),
            "tab" => out.push('\t'),
            "br" => out.push(' '),
            "instrText" | "fldChar" | "drawing" | "object" | "pict" => {}
            _ => {}
        }
    }
    out
}

pub(super) fn collect_story_bookmark_texts(
    sections: &[(Vec<StoryItem>, &Element)],
) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for (story, _) in sections {
        for item in story {
            for (name, text) in &item.bookmark_texts {
                out.insert(name.clone(), text.clone());
            }
        }
    }
    out
}

pub(super) fn same_plain_text_format(a: &InlinePart, b: &InlinePart) -> bool {
    match (a, b) {
        (
            InlinePart::Text {
                text: _,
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
                super_script,
                line_sz,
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
                outline_color: _,
                outline_fill_under: _,
                outline_algn_inset,
                outline_cmpd_dbl,
                emboss,
                imprint,
                shadow,
                run_bdr,
                ea_vert: false,
                ea_combine: false,
                ea_combine_brackets: 0,
                perm_brackets: false,
            },
            InlinePart::Text {
                text: _,
                sz: sz2,
                fonts: fonts2,
                color: color2,
                color_set: color_set2,
                bold: bold2,
                bold_set: bold_set2,
                italic: italic2,
                italic_set: italic_set2,
                sz_set: sz_set2,
                fonts_set: fonts_set2,
                super_script: super_script2,
                line_sz: line_sz2,
                char_spacing_twip: spacing2,
                pair_kern: pair_kern2,
                fit_text_twip: fit_text_twip2,
                has_no_break_hyphen: nobr2,
                has_soft_hyphen: soft2,
                vert_align: vert_align2,
                w_scale_pct: w_scale_pct2,
                highlight: highlight2,
                underline: underline2,
                underline_color: underline_color2,
                strike: strike2,
                em: em2,
                outline: outline2,
                outline_width_pt: outline_width_pt2,
                outline_color: [0, 0, 0],
                outline_fill_under: false,
                outline_algn_inset: outline_algn_inset2,
                outline_cmpd_dbl: outline_cmpd_dbl2,
                emboss: emboss2,
                imprint: imprint2,
                shadow: shadow2,
                run_bdr: run_bdr2,
                ea_vert: false,
                ea_combine: false,
                ea_combine_brackets: 0,
                perm_brackets: false,
            },
        ) => {
            sz == sz2
                && fonts.ascii == fonts2.ascii
                && fonts.east_asia == fonts2.east_asia
                && color == color2
                && color_set == color_set2
                && bold == bold2
                && bold_set == bold_set2
                && italic == italic2
                && italic_set == italic_set2
                && sz_set == sz_set2
                && fonts_set == fonts_set2
                && super_script == super_script2
                && line_sz == line_sz2
                && char_spacing_twip == spacing2
                && pair_kern == pair_kern2
                && fit_text_twip == fit_text_twip2
                && has_no_break_hyphen == nobr2
                && has_soft_hyphen == soft2
                && vert_align == vert_align2
                && w_scale_pct == w_scale_pct2
                && highlight == highlight2
                && underline == underline2
                && underline_color == underline_color2
                && strike == strike2
                && em == em2
                && outline == outline2
                && (outline_width_pt - outline_width_pt2).abs() < 1e-9
                && outline_algn_inset == outline_algn_inset2
                && outline_cmpd_dbl == outline_cmpd_dbl2
                && emboss == emboss2
                && imprint == imprint2
                && shadow == shadow2
                && run_bdr == run_bdr2
        }
        _ => false,
    }
}

pub(super) fn merge_adjacent_plain_text(parts: &mut Vec<InlinePart>) {
    let mut out: Vec<InlinePart> = Vec::new();
    for part in parts.drain(..) {
        let merge = matches!(
            (out.last(), &part),
            (Some(prev), InlinePart::Text { .. }) if same_plain_text_format(prev, &part)
        );
        if merge {
            if let (Some(InlinePart::Text { text, .. }), InlinePart::Text { text: next, .. }) =
                (out.last_mut(), part)
            {
                text.push_str(&next);
            }
        } else {
            out.push(part);
        }
    }
    *parts = out;
}

pub(super) fn push_resolved_text(
    parts: &mut Vec<InlinePart>,
    text: String,
    sz: u32,
    fonts: &RunFonts,
    color: [u8; 3],
    color_set: bool,
    bold: bool,
    bold_set: bool,
    italic: bool,
    italic_set: bool,
    sz_set: bool,
    fonts_set: bool,
    caps: bool,
    char_spacing_twip: i64,
    pair_kern: bool,
    fit_text_twip: Option<i64>,
    has_no_break_hyphen: bool,
    has_soft_hyphen: bool,
    vert_align: VertAlign,
    vanish: bool,
    small_caps: bool,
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
    perm_brackets: bool,
) -> Result<(), Error> {
    if text
        .chars()
        .any(|ch| ch.is_control() && ch != '\n' && ch != '\t' && ch != '\u{0c}' && ch != '\u{0e}')
    {
        return Err(unsupported());
    }
    if text.is_empty() {
        return Ok(());
    }
    if vanish {
        // Official Export omits vanished text (and any run bdr) on a short
        // non-wrapping line (blank = vanish alone). Do not drop a tab
        // or break inside a vanished run; wrapping at vanish was not official-exported.
        if text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}')
        {
            return Err(unsupported());
        }
        return Ok(());
    }
    if vert_align != VertAlign::Baseline && (has_no_break_hyphen || has_soft_hyphen) {
        // smallCaps + Super/Sub measured (script packing); hyphen stacks stay NI.
        return Err(unsupported());
    }
    if pair_kern
        && (caps
            || char_spacing_twip != 0
            || small_caps
            || w_scale_pct != 100
            || vert_align != VertAlign::Baseline
            || has_no_break_hyphen
            || has_soft_hyphen
            || outline
            || emboss
            || imprint
            || shadow
            || run_bdr.is_some())
    {
        // Official kern stacks with spacing/caps/scale/script/effects were not measured.
        return Err(unsupported());
    }
    if fit_text_twip.is_some()
        && (caps
            || char_spacing_twip != 0
            || pair_kern
            || small_caps
            || w_scale_pct != 100
            || vert_align != VertAlign::Baseline
            || has_no_break_hyphen
            || has_soft_hyphen
            || outline
            || emboss
            || imprint
            || shadow
            || run_bdr.is_some()
            || highlight.is_some()
            || underline != UnderlineKind::None
            || strike != StrikeKind::None
            || em != EmKind::None)
    {
        // Official fitText expand measured on plain single-run Latin only.
        return Err(unsupported());
    }

    if vert_align != VertAlign::Baseline && (caps || char_spacing_twip != 0) {
        // Official caps / spacing + Super/Sub measured at body sizes with
        // vertAlign script shift table. Unlisted body sizes stay NI.
        let _ = vert_align_script_shift_twip(sz, vert_align)?;
    }
    if small_caps && (caps || char_spacing_twip != 0 || has_no_break_hyphen || has_soft_hyphen) {
        return Err(unsupported());
    }
    if w_scale_pct != 100
        && (caps
            || small_caps
            || char_spacing_twip != 0
            || has_no_break_hyphen
            || has_soft_hyphen
            || vert_align != VertAlign::Baseline)
    {
        return Err(unsupported());
    }
    if matches!(
        underline,
        UnderlineKind::Wave | UnderlineKind::WavyHeavy | UnderlineKind::WavyDouble
    ) && !matches!(
        sz,
        22 | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
    ) {
        // Official wave family slots at 11-16/18/20/22/24/26/28/30/32 pt.
        return Err(unsupported());
    }
    // Official double underline slots were measured at
    // 11/12/13/14/15/16/18/20/22/24/26/28/30/32/36 pt (half-point sz table). Unlisted stay NI.
    if underline == UnderlineKind::Double
        && !matches!(
            sz,
            22 | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64 | 72
        )
    {
        return Err(unsupported());
    }
    if matches!(
        underline,
        UnderlineKind::Thick
            | UnderlineKind::DottedHeavy
            | UnderlineKind::DashedHeavy
            | UnderlineKind::DashLongHeavy
            | UnderlineKind::DashDotHeavy
            | UnderlineKind::DashDotDotHeavy
    ) && !matches!(
        sz,
        22 | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
    ) {
        // Official thick / heavy-dash slots at 11-16/18/20/22/24/26/28/30/32 pt.
        return Err(unsupported());
    }
    if matches!(
        underline,
        UnderlineKind::Wave | UnderlineKind::WavyHeavy | UnderlineKind::WavyDouble
    ) && (w_scale_pct != 100
        || caps
        || small_caps
        || vert_align != VertAlign::Baseline
        || vanish)
    {
        return Err(unsupported());
    }
    // Official ExportAsFixedFormat: strike/dstrike stacked with single, double,
    // or wave underline keeps the typo origin and uses the same slots as each
    // mark alone (measured unwrapped left Hello at 11/14/16/28 pt for single,
    // 11/14/28 pt for double, 11/14 pt for wave; run color; firstLine only
    // shifts x). Do not invent a shifted stack.
    if (underline == UnderlineKind::Wave
        || underline == UnderlineKind::WavyHeavy
        || underline == UnderlineKind::WavyDouble
        || underline == UnderlineKind::Single
        || underline == UnderlineKind::Double
        || underline == UnderlineKind::Words
        || underline == UnderlineKind::Thick
        || underline == UnderlineKind::Dotted
        || underline == UnderlineKind::Dash
        || underline == UnderlineKind::DashLong
        || underline == UnderlineKind::DotDash
        || underline == UnderlineKind::DotDotDash
        || underline == UnderlineKind::DottedHeavy
        || underline == UnderlineKind::DashedHeavy
        || underline == UnderlineKind::DashLongHeavy
        || underline == UnderlineKind::DashDotHeavy
        || underline == UnderlineKind::DashDotDotHeavy)
        && strike != StrikeKind::None
        && (has_no_break_hyphen || has_soft_hyphen)
    {
        // Official strike+underline keeps the same bar slots with highlight,
        // spacing, or em (measured). hyphen stacks stay NI.
        return Err(unsupported());
    }
    if strike != StrikeKind::None && w_scale_pct != 100 {
        // Official caps / smallCaps + strike/dstrike measured (uppercase /
        // reduced advances + bar on body baseline). w:w + strike stays NI.
        // vanish returns earlier (blank = vanish alone, including strike).
        return Err(unsupported());
    }
    if strike != StrikeKind::None && vert_align != VertAlign::Baseline {
        // Official strike/dstrike + Super/Sub: body 11/14/15/16/18/20/22/24/28 Super+Sub (listed).
        let ok = matches!(
            (sz, vert_align),
            (
                22 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 56,
                VertAlign::Super | VertAlign::Sub
            )
        );
        if !ok {
            return Err(unsupported());
        }
    }
    if (w_scale_pct != 100
        || highlight.is_some()
        || underline != UnderlineKind::None
        || strike != StrikeKind::None)
        && (text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}'))
    {
        return Err(unsupported());
    }
    if fonts.cs_on
        && (em != EmKind::None
            || outline
            || emboss
            || imprint
            || shadow
            || highlight.is_some()
            || underline != UnderlineKind::None
            || strike != StrikeKind::None
            || vert_align != VertAlign::Baseline
            || caps
            || small_caps
            || vanish
            || char_spacing_twip != 0
            || w_scale_pct != 100
            || has_no_break_hyphen
            || has_soft_hyphen)
    {
        // Official w:cs was measured on a plain run (plus firstLine, wrap, color, bold/italic via bCs/iCs).
        return Err(unsupported());
    }
    reject_unmeasured_cs_text(fonts, &text)?;
    if em != EmKind::None
        && (matches!(vert_align, VertAlign::SameBaseline)
            || vanish
            || has_no_break_hyphen
            || has_soft_hyphen
            || text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}'))
    {
        // Official em stacks with strike/ul/highlight/spacing/caps/w:w/smallCaps (measured).
        // Official t655: em + Super/Sub allowed; SameBaseline / hyphen stay NI.
        return Err(unsupported());
    }
    if em != EmKind::None && matches!(vert_align, VertAlign::Super | VertAlign::Sub) {
        let _ = vert_align_script_shift_twip(sz, vert_align)?;
    }
    // Comma: Face gray8 fallback covers Yu Gothic U+3001 empty GDI+ at 30/32 pt.
    // Circle measured through 32 pt.
    let em_ok = match em {
        EmKind::Comma => matches!(
            sz,
            DEFAULT_SZ | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
        ),
        EmKind::Circle => matches!(
            sz,
            DEFAULT_SZ | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
        ),
        _ => true,
    };
    if matches!(em, EmKind::Comma | EmKind::Circle) && !em_ok {
        return Err(unsupported());
    }
    if small_caps {
        // Official smallCaps + outline: hollow reduced/uppercase glyphs on the
        // same baseline (measured). Tab/break stacks stay NI.
        if text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}')
        {
            return Err(unsupported());
        }
        return push_small_caps_parts(
            parts,
            &text,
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
            highlight,
            underline,
            underline_color,
            strike,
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
            vert_align,
            em,
        );
    }
    let text = if caps { apply_caps_ascii(&text)? } else { text };
    let (paint_sz, line_sz) = if vert_align == VertAlign::Baseline {
        (sz, sz)
    } else {
        (super_sz(sz), sz)
    };
    parts.push(InlinePart::Text {
        text,
        sz: paint_sz,
        fonts: fonts.clone(),
        color,
        color_set,
        bold,
        bold_set,
        italic,
        italic_set,
        sz_set,
        fonts_set,
        super_script: false,
        line_sz,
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
        run_bdr,
        ea_vert,
        ea_combine,
        ea_combine_brackets,
        perm_brackets,
    });
    Ok(())
}

pub(super) fn push_small_caps_parts(
    parts: &mut Vec<InlinePart>,
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    color: [u8; 3],
    color_set: bool,
    bold: bool,
    bold_set: bool,
    italic: bool,
    italic_set: bool,
    sz_set: bool,
    fonts_set: bool,
    highlight: Option<ShdPaint>,
    underline: UnderlineKind,
    underline_color: Option<[u8; 3]>,
    strike: StrikeKind,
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
    vert_align: VertAlign,
    em: EmKind,
) -> Result<(), Error> {
    // Official smallCaps + bdr: parts keep the same run_bdr; Mixed paint draws
    // one outer spanning box (not per-seg). Measured t420u sc-bdr Hello.
    // Official ExportAsFixedFormat typo at 11/16 pt (letter sizes also measured
    // at 14/15/18/20 pt): already-uppercase letters stay at run_sz (ASCII, ÄÖÜ,
    // CAFÉ, ΑΒΓ); lowercase letters become 1:1 uppercase at
    // small_caps_reduced_sz(run_sz) on the same typo baseline (ASCII, café,
    // äöü, niño, αβγ); official ß stays the ß glyph at the reduced size (not
    // SS); spaces in the run use the reduced size (leading, mid, trailing,
    // spaces-only, CJK-adjacent U+0020); digits, punctuation, symbols such as
    // $, and uncased letters including CJK stay at run_sz unchanged. ASCII
    // uppercase/lowercase sizes stay run_sz / round(run_sz*4/5).
    // Super/Sub + smallCaps: same packing keyed by super_sz(body) (uppercase
    // stay) / reduced(super_sz) (lowercase->upper), script origin via body_sz
    // shift table; all parts carry Super/Sub (not SameBaseline).
    let (paint_run, paint_reduced, part_vert) =
        if matches!(vert_align, VertAlign::Super | VertAlign::Sub) {
            let _ = vert_align_script_shift_twip(sz, vert_align)?;
            let paint_run = super_sz(sz);
            (paint_run, small_caps_reduced_sz(paint_run)?, vert_align)
        } else {
            (sz, small_caps_reduced_sz(sz)?, VertAlign::Baseline)
        };
    let mut buf = String::new();
    let mut buf_small = false;
    let flush = |parts: &mut Vec<InlinePart>, buf: &mut String, small: bool| {
        if buf.is_empty() {
            return;
        }
        let chunk = std::mem::take(buf);
        let part_align = if matches!(part_vert, VertAlign::Super | VertAlign::Sub) {
            part_vert
        } else if small {
            VertAlign::SameBaseline
        } else {
            VertAlign::Baseline
        };
        parts.push(InlinePart::Text {
            text: chunk,
            sz: if small { paint_reduced } else { paint_run },
            fonts: fonts.clone(),
            color,
            color_set,
            bold,
            bold_set,
            italic,
            italic_set,
            sz_set,
            fonts_set,
            super_script: false,
            line_sz: sz,
            char_spacing_twip: 0,
            pair_kern: false,
            fit_text_twip: None,
            has_no_break_hyphen: false,
            has_soft_hyphen: false,
            vert_align: part_align,
            w_scale_pct: 100,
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
            ea_vert: false,
            ea_combine: false,
            ea_combine_brackets: 0,
            perm_brackets: false,
        });
    };
    for ch in text.chars() {
        let (paint, small) = small_caps_paint_unit(ch)?;
        if !buf.is_empty() && buf_small != small {
            flush(parts, &mut buf, buf_small);
        }
        buf.push(paint);
        buf_small = small;
    }
    flush(parts, &mut buf, buf_small);
    Ok(())
}

/// Official smallCaps paint unit: (`glyph`, use reduced size).
pub(super) fn small_caps_paint_unit(ch: char) -> Result<(char, bool), Error> {
    if ch == ' ' {
        // Official typo: a space in the smallCaps run is the reduced size on
        // the same typo baseline (Hello World, leading, trailing, A B,
        // spaces-only, and CJK-adjacent U+0020 at 11/16 pt). The 11 pt trailing
        // space in official PDFs is a paragraph-end artifact, not a run space.
        return Ok((ch, true));
    }
    if ch.is_whitespace() {
        // Non-space whitespace was not official-exported.
        return Err(unsupported());
    }
    if ch.is_lowercase() {
        let mut up = ch.to_uppercase();
        let first = up.next().ok_or_else(unsupported)?;
        if up.next().is_some() {
            // Official ß stays ß at the reduced size; do not invent SS.
            if ch == 'ß' {
                return Ok((ch, true));
            }
            return Err(unsupported());
        }
        return Ok((first, true));
    }
    if ch.is_uppercase() {
        return Ok((ch, false));
    }
    if ch.is_alphabetic() {
        // Titlecase and other cased forms were not official-exported.
        // Uncased letters including CJK stay at run_sz (你好 typo-identical
        // to plain at 11/16 pt).
        let upper_same = ch.to_uppercase().next() == Some(ch);
        let lower_same = ch.to_lowercase().next() == Some(ch);
        if !upper_same && !lower_same {
            return Err(unsupported());
        }
    }
    // Digits, punctuation, symbols, and uncased letters: run_sz, unchanged.
    Ok((ch, false))
}

pub(super) fn emit_field_part(
    parts: &mut Vec<InlinePart>,
    instr: &str,
    cached: &str,
    ctx: Option<&FieldCtx>,
    sz: u32,
    fonts: &RunFonts,
    color: [u8; 3],
    color_set: bool,
    bold: bool,
    bold_set: bool,
    italic: bool,
    italic_set: bool,
    sz_set: bool,
    fonts_set: bool,
    fld_lock: Option<&str>,
) -> Result<(), Error> {
    let cached_layout = date_layout_cache(instr, cached, fld_lock)?;
    let cached = cached_layout.as_ref();
    if let Some(ctx) = ctx {
        let text = resolve_field_instr(instr, cached, ctx)?;
        push_resolved_text(
            parts,
            text,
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
            false,
            0,
            false,
            None,
            false,
            false,
            VertAlign::Baseline,
            false,
            false,
            100,
            None,
            UnderlineKind::None,
            None,
            StrikeKind::None,
            EmKind::None,
            false,
            0.14,
            [0, 0, 0],
            false,
            false,
            false,
            false,
            false,
            false,
            None,
            false,
            false,
            0,
            false,
        )
    } else {
        let text = resolve_field_instr(
            instr,
            cached,
            &FieldCtx {
                page_no: 1,
                num_pages: 1,
                section_pages: 1,
                page_num_fmt: "decimal".into(),
                bookmark_pages: std::collections::HashMap::new(),
                bookmark_texts: std::collections::HashMap::new(),
                bookmarks_ready: false,
            },
        )?;
        // Official typo of an empty cached TOC is typo-identical to an empty
        // paragraph (Word did not rebuild the field). Do not keep a TOC
        // Field part that later layout would NI as an empty mixed run.
        // REF may resolve to empty on this provisional pass and is filled
        // later; other fields must keep the Field part.
        if text.is_empty()
            && field_instr_name(instr)
                .map(|name| name == "TOC")
                .unwrap_or(false)
        {
            return Ok(());
        }
        parts.push(InlinePart::Field {
            instr: instr.to_string(),
            cached: cached.to_string(),
            sz,
            fonts: fonts.clone(),
            color,
            color_set,
            bold,
            bold_set,
            italic,
            italic_set,
            sz_set,
            fonts_set,
        });
        Ok(())
    }
}

struct OpenFieldBuild {
    instr: String,
    in_result: bool,
    cached: String,
    /// begin 上的 `w:fldLock` 原文。缺省表示未锁定。
    fld_lock: Option<String>,
}

pub(super) fn push_para_parts_with_fields(
    pkg: &Package,
    doc_part: &str,
    p: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    style_run: &StyleRunDefaults,
    ctx: Option<&FieldCtx>,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
    leading_ptab_jc: &mut Option<AlignPara>,
    leading_ptab_leader: &mut PtabLeader,
    mid_ptab_jc: &mut Option<AlignPara>,
    mid_ptab_leader: &mut PtabLeader,
    omath_jc: &mut Option<AlignPara>,
) -> Result<(), Error> {
    let mut open: Option<OpenFieldBuild> = None;
    let mut pending: Vec<&Element> = p.element_children().collect();
    let mut i = 0;
    let mut reverse_next_run = false;
    let mut dir_rtl_noop = false;
    while i < pending.len() {
        let child = pending[i];
        if child.local_name() == "bdo" && accept_bdo(child)? {
            // Official bdo=rtl on a short unwrapped left-aligned Latin run
            // paints characters in reverse visual order in the same typo box.
            // Paired punctuation ()<>[]{} is mirrored after that reverse.
            // Do not invent dir=rtl or unmeasured stacks.
            if reverse_next_run {
                return Err(unsupported());
            }
            if !para_jc_is_left_or_default(p) {
                return Err(unsupported());
            }
            let others_ok = p.element_children().all(|sib| {
                let name = sib.local_name();
                name == "pPr" || std::ptr::eq(sib, child)
            });
            if !others_ok {
                return Err(unsupported());
            }
            let kids: Vec<&Element> = child.element_children().collect();
            if kids.len() != 1 || kids[0].local_name() != "r" {
                return Err(unsupported());
            }
            pending.splice(i..=i, kids);
            reverse_next_run = true;
            continue;
        }
        if child.local_name() == "dir" {
            // Official typo of dir=rtl on a short unwrapped left-aligned Latin
            // Hello is typo-identical to omitted. Do not invent glyph
            // mirroring, reversing, or unmeasured stacks.
            let rtl = accept_dir(child)?;
            if rtl {
                if reverse_next_run || dir_rtl_noop {
                    return Err(unsupported());
                }
                if !para_jc_is_left_or_default(p) {
                    return Err(unsupported());
                }
                let others_ok = p.element_children().all(|sib| {
                    let name = sib.local_name();
                    name == "pPr" || std::ptr::eq(sib, child)
                });
                if !others_ok {
                    return Err(unsupported());
                }
                let kids: Vec<&Element> = child.element_children().collect();
                if kids.len() != 1 || kids[0].local_name() != "r" {
                    return Err(unsupported());
                }
                dir_rtl_noop = true;
            }
            let kids: Vec<&Element> = child.element_children().collect();
            pending.splice(i..=i, kids);
            continue;
        }
        if let Some(inners) = unwrap_inline_markup(child)? {
            pending.splice(i..=i, inners);
            continue;
        }
        i += 1;
        match child.local_name() {
            "pPr" => {}
            // Official (t502): empty altChunk beside Hello ≡ omitted.
            "altChunk" => accept_empty_mark(child)?,
            "oMath" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                // Official (t492): empty oMath (no math children; xmlns ok) ≡ omitted.
                if child.element_children().next().is_none() {
                    // no-op
                } else {
                    parts.push(InlinePart::Math {
                        nodes: super::super::math_expr::nodes_of_omath(child),
                        display: false,
                        jc: None,
                        sz: DEFAULT_SZ,
                    });
                }
            }
            "oMathPara" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                if let Some(part) = parse_omath_para(child)? {
                    parts.push(part);
                }
            }
            "ruby" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                // Official (t499): empty rt + empty rubyPr → plain base runs.
                if super::super::ruby_paint::ruby_empty_rt_unwrap(child)? {
                    let base = child.child_by_local("rubyBase").ok_or_else(unsupported)?;
                    for run in base.element_children() {
                        if run.local_name() != "r" {
                            return Err(unsupported());
                        }
                        push_run_parts(pkg, doc_part, run, dpi, defaults, parts, floats)?;
                    }
                } else {
                    // Official XPS@96 empty rubyPr: scale by ambient run sz.
                    let ambient = style_run.sz.unwrap_or(defaults.sz);
                    parts.push(ruby_part(child, defaults, [0, 0, 0], false, ambient)?);
                }
            }
            "commentRangeStart" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                parts.push(InlinePart::CommentStart {
                    id: comment_mark_id(child)?,
                });
            }
            "commentRangeEnd" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                parts.push(InlinePart::CommentEnd {
                    id: comment_mark_id(child)?,
                });
            }
            "sdt" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                push_inline_sdt(pkg, doc_part, child, dpi, defaults, parts, floats)?;
            }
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
            "fldSimple" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                let instr = child.attr_local("instr").ok_or_else(unsupported)?;
                let cached = if instr_is_date(instr) {
                    simple_date_result(child)
                } else {
                    fld_simple_cached(child)
                };
                emit_field_part(
                    parts,
                    instr,
                    &cached,
                    ctx,
                    DEFAULT_SZ,
                    defaults,
                    [0, 0, 0],
                    false,
                    false,
                    false,
                    false,
                    false,
                    false,
                    false,
                    child.attr_local("fldLock"),
                )?;
            }
            "r" => {
                let mut sz = style_run.sz.unwrap_or(defaults.sz);
                let mut fonts = style_run.fonts.clone().unwrap_or_else(|| defaults.clone());
                let mut color = style_run.color.unwrap_or([0, 0, 0]);
                let mut color_set = style_run.color.is_some();
                let mut bold = style_run.bold.unwrap_or(false);
                let mut bold_set = style_run.bold.is_some();
                let mut italic = style_run.italic.unwrap_or(false);
                let mut italic_set = style_run.italic.is_some();
                let mut sz_set = style_run.sz.is_some();
                let mut fonts_set = style_run.fonts.is_some();
                let mut caps = false;
                let mut spacing_twip = 0i64;
                let mut vert_align = VertAlign::Baseline;
                let mut vanish = false;
                let mut small_caps = false;
                let mut w_scale_pct = 100u32;
                let mut highlight = style_run.shd_fill;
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
                let mut has_no_break_hyphen = false;
                let mut has_soft_hyphen = false;
                let mut pending_text = String::new();
                let mut saw_text = false;
                let mut handled_field = false;
                // Official (t496): in-run permStart/permEnd -> light gray brackets.
                let mut in_perm = false;
                let mut perm_brackets = false;
                // Official (t585): in-run conflictIns/ins/moveTo wrapping t ≡
                // unwrap to inner marks (0-px vs plain). Flatten before match.
                let mut run_kids: Vec<&Element> = child.element_children().collect();
                let mut gix = 0usize;
                while gix < run_kids.len() {
                    if matches!(run_kids[gix].local_name(), "conflictIns" | "ins" | "moveTo") {
                        if let Some(inners) = unwrap_inline_markup(run_kids[gix])? {
                            run_kids.splice(gix..=gix, inners);
                            continue;
                        }
                    }
                    if matches!(run_kids[gix].local_name(), "del" | "moveFrom") {
                        // Official omits deleted text; drop the wrapper.
                        let _ = unwrap_inline_markup(run_kids[gix])?;
                        run_kids.remove(gix);
                        continue;
                    }
                    let grandchild = run_kids[gix];
                    gix += 1;
                    match grandchild.local_name() {
                        "rPr" => {
                            if let Some(id) = rpr_style_id(grandchild) {
                                apply_char_style(
                                    pkg,
                                    doc_part,
                                    &id,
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
                                )?;
                            }
                            parse_plain_rpr(
                                grandchild,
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
                                Some((pkg, doc_part)),
                            )?;
                            // Official (t471u): rPr oMath=on == content-box center.
                            if rpr_omath_on(grandchild)? {
                                match *omath_jc {
                                    None => *omath_jc = Some(AlignPara::Center),
                                    Some(AlignPara::Center) => {}
                                    Some(_) => return Err(unsupported()),
                                }
                            }
                        }
                        "fldChar" => {
                            match grandchild.attr_local("fldCharType").unwrap_or("") {
                                "begin" => {
                                    handled_field = true;
                                    if open.is_some() {
                                        return Err(unsupported());
                                    }
                                    open = Some(OpenFieldBuild {
                                        instr: String::new(),
                                        in_result: false,
                                        cached: String::new(),
                                        fld_lock: grandchild
                                            .attr_local("fldLock")
                                            .map(str::to_string),
                                    });
                                }
                                "separate" => {
                                    // Official (t492): separate with no open field ≡ omitted.
                                    if open.is_none() {
                                        accept_fld_char_orphan(grandchild)?;
                                    } else {
                                        handled_field = true;
                                        let Some(field) = open.as_mut() else {
                                            return Err(unsupported());
                                        };
                                        if field.in_result {
                                            return Err(unsupported());
                                        }
                                        field.in_result = true;
                                    }
                                }
                                "end" => {
                                    // Official (t492): end with no open field ≡ omitted.
                                    // Official (t495): begin…end / begin…sep…end with empty
                                    // instr and empty cached result beside Hello ≡ omitted.
                                    if open.is_none() {
                                        accept_fld_char_orphan(grandchild)?;
                                    } else {
                                        let Some(field) = open.take() else {
                                            return Err(unsupported());
                                        };
                                        if field.instr.is_empty() && field.cached.is_empty() {
                                            accept_fld_char_orphan(grandchild)?;
                                            handled_field = false;
                                        } else {
                                            handled_field = true;
                                            emit_field_part(
                                                parts,
                                                &field.instr,
                                                &field.cached,
                                                ctx,
                                                sz,
                                                &fonts,
                                                color,
                                                color_set,
                                                bold,
                                                bold_set,
                                                italic,
                                                italic_set,
                                                sz_set,
                                                fonts_set,
                                                field.fld_lock.as_deref(),
                                            )?;
                                        }
                                    }
                                }
                                _ => return Err(unsupported()),
                            }
                        }
                        "instrText" => {
                            // Official (t491): empty orphan instrText ≡ omitted.
                            // Official (t604): non-empty orphan paints like w:t.
                            // In-field instrText still appends to the field instr.
                            if open.is_none() {
                                if let Some(text) = instr_text_orphan_content(grandchild)? {
                                    pending_text.push_str(&text);
                                    saw_text = true;
                                }
                            } else {
                                handled_field = true;
                                let Some(field) = open.as_mut() else {
                                    return Err(unsupported());
                                };
                                if field.in_result {
                                    return Err(unsupported());
                                }
                                field.instr.push_str(&element_text(grandchild));
                            }
                        }
                        "t" => {
                            if open.is_some() {
                                // Official (t493): fldChar begin with no instrText
                                // before body text is ignored — Hello paints as plain.
                                let abandon = open.as_ref().is_some_and(|field| {
                                    !field.in_result && field.instr.is_empty()
                                });
                                if abandon {
                                    open = None;
                                    handled_field = false;
                                    saw_text = true;
                                    if in_perm {
                                        perm_brackets = true;
                                    }
                                    pending_text.push_str(&element_text(grandchild));
                                } else if let Some(field) = open.as_mut() {
                                    if !field.in_result {
                                        return Err(unsupported());
                                    }
                                    handled_field = true;
                                    field.cached.push_str(&element_text(grandchild));
                                }
                            } else {
                                saw_text = true;
                                if in_perm {
                                    perm_brackets = true;
                                }
                                pending_text.push_str(&element_text(grandchild));
                            }
                        }
                        "AlternateContent" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            let Some(drawing) = ac_choice_drawing(grandchild) else {
                                return Err(unsupported());
                            };
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            match parse_drawing(pkg, doc_part, drawing, dpi)? {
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
                        }
                        "drawing" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            match parse_drawing(pkg, doc_part, grandchild, dpi)? {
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
                        }
                        "footnoteReference" | "endnoteReference" | "footnoteRef" | "endnoteRef" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if grandchild.attr_local("customMarkFollows").is_some() {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let kind = match grandchild.local_name() {
                                "footnoteReference" | "footnoteRef" => {
                                    super::super::para::NoteKind::Footnote
                                }
                                _ => super::super::para::NoteKind::Endnote,
                            };
                            let id = match grandchild.local_name() {
                                "footnoteRef" | "endnoteRef" => String::new(),
                                _ => grandchild
                                    .attr_local("id")
                                    .filter(|s| !s.is_empty())
                                    .ok_or_else(unsupported)?
                                    .to_string(),
                            };
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            parts.push(InlinePart::NoteRef {
                                kind,
                                id,
                                sz,
                                fonts: fonts.clone(),
                                color,
                                color_set,
                                bold,
                                bold_set,
                                italic,
                                italic_set,
                                sz_set,
                                fonts_set,
                            });
                        }
                        "commentReference" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let id = comment_mark_id(grandchild)?;
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            parts.push(InlinePart::CommentRef { id });
                        }
                        "ruby" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            parts.push(ruby_part(grandchild, &fonts, color, bold, sz)?);
                        }
                        "pict" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            // Official (t492): empty pict ≡ omitted beside Hello.
                            if grandchild.element_children().next().is_none()
                                && grandchild.attrs.is_empty()
                            {
                                continue;
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            floats.push(parse_header_vml_textpath_watermark(
                                doc_part, grandchild, dpi,
                            )?);
                        }
                        "br" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            // Official (t580): w:clear none|left|right|all on a short
                            // Latin Hello without floats is 0-px vs omitted clear
                            // (ExportAsFixedFormat). Accept as no-op; float-clear
                            // geometry stays unmeasured → not invented here.
                            let mut typ = "";
                            let mut saw_type = false;
                            let mut saw_clear = false;
                            for (name, value) in grandchild.attrs.iter() {
                                match local_of(name) {
                                    "type" => {
                                        if saw_type {
                                            return Err(unsupported());
                                        }
                                        saw_type = true;
                                        typ = value.as_str();
                                    }
                                    "clear" => {
                                        if saw_clear
                                            || !matches!(
                                                value.as_str(),
                                                "none" | "left" | "right" | "all"
                                            )
                                        {
                                            return Err(unsupported());
                                        }
                                        saw_clear = true;
                                    }
                                    _ => return Err(unsupported()),
                                }
                            }
                            match typ {
                                "" | "textWrapping" => pending_text.push('\n'),
                                "page" => pending_text.push('\u{0c}'),
                                "column" => pending_text.push('\u{0e}'),
                                _ => return Err(unsupported()),
                            }
                            saw_text = true;
                        }
                        "cr" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            pending_text.push('\n');
                            saw_text = true;
                        }
                        "tab" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            pending_text.push('\t');
                            saw_text = true;
                        }
                        "noBreakHyphen" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            pending_text.push('-');
                            has_no_break_hyphen = true;
                            saw_text = true;
                        }
                        "softHyphen" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            has_soft_hyphen = true;
                        }
                        // Official (t580): bare w:pgNum on page:1 paints the
                        // PAGE number ("1"), same as a PAGE field. Reuse emit.
                        // Official (t604/t605 XPS@96): element attrs fmt (any
                        // measured value incl. canonical + ideographDigital)
                        // and start are ignored by Word (0-px vs plain-1).
                        // Official (t605 XPS@96): children — w:t paints PAGE then
                        // the text (≡ plain "1"+t); empty w:rPr and bare
                        // br|tab|cr|softHyphen|noBreakHyphen under pgNum are
                        // 0-px vs bare; bare sym (font+char) ≡ PAGE AA residual.
                        // Other child kinds stay NI.
                        "pgNum" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            let mut trailing = String::new();
                            // Official (t605 XPS@96): separator after PAGE paints
                            // the same SepRule as body separator marks.
                            let mut sep_after: Option<bool> = None;
                            // Official (t605 XPS@96): ruby under pgNum ≡ PAGE then
                            // the same ruby as a sibling (0-px vs <w:pgNum/><w:ruby>).
                            let mut ruby_after: Vec<InlinePart> = Vec::new();
                            for ch in grandchild.element_children() {
                                match ch.local_name() {
                                    "t" => {
                                        if ch.element_children().next().is_some() {
                                            return Err(unsupported());
                                        }
                                        trailing.push_str(&element_text(ch));
                                    }
                                    "rPr" => {
                                        // Official: empty rPr under pgNum ≡ omitted.
                                        if ch.element_children().next().is_some()
                                            || !ch.attrs.is_empty()
                                        {
                                            return Err(unsupported());
                                        }
                                    }
                                    "br" | "tab" | "cr" | "softHyphen" | "noBreakHyphen" => {
                                        // Official (t605 XPS@96): bare br/tab/cr/
                                        // softHyphen under pgNum ≡ omitted; bare
                                        // noBreakHyphen ≡ omitted (AA max residual).
                                        // Not a break/tab/hyphen glyph after PAGE.
                                        if ch.element_children().next().is_some()
                                            || !ch.attrs.is_empty()
                                        {
                                            return Err(unsupported());
                                        }
                                    }
                                    "sym" => {
                                        // Official (t605 XPS@96): w:sym under pgNum
                                        // (Symbol F000 measured) keeps PAGE ink count
                                        // vs bare; glyph AA residual only — treat as
                                        // omitted child (not a drawn symbol).
                                        if ch.element_children().next().is_some() {
                                            return Err(unsupported());
                                        }
                                        let mut saw_font = false;
                                        let mut saw_char = false;
                                        for (name, value) in ch.attrs.iter() {
                                            match local_of(name) {
                                                "font" => {
                                                    let _ = value;
                                                    saw_font = true;
                                                }
                                                "char" => {
                                                    let _ = value;
                                                    saw_char = true;
                                                }
                                                _ => return Err(unsupported()),
                                            }
                                        }
                                        if !saw_font || !saw_char {
                                            return Err(unsupported());
                                        }
                                    }
                                    "object" | "pict" => {
                                        // Official (t605 XPS@96): empty object/pict
                                        // under pgNum ≡ bare PAGE (0-px).
                                        if ch.element_children().next().is_some()
                                            || !ch.attrs.is_empty()
                                        {
                                            return Err(unsupported());
                                        }
                                    }
                                    "ptab" => {
                                        // Official (t605 XPS@96): ptab under pgNum
                                        // with alignment/relativeTo/leader measured
                                        // ≡ bare PAGE (0-px); attrs accepted, no
                                        // leader invented.
                                        if ch.element_children().next().is_some() {
                                            return Err(unsupported());
                                        }
                                        for (name, value) in ch.attrs.iter() {
                                            match local_of(name) {
                                                "alignment" | "relativeTo" | "leader" => {
                                                    let _ = value;
                                                }
                                                _ => return Err(unsupported()),
                                            }
                                        }
                                    }
                                    "monthLong" | "monthShort" | "dayLong" | "dayShort"
                                    | "yearLong" | "yearShort" => {
                                        // Official (t605 XPS@96): empty date-part
                                        // under pgNum ≡ PAGE then same calendar
                                        // text as sibling marks (0-px vs
                                        // <w:pgNum/><w:monthLong/>).
                                        accept_empty_date_part(ch)?;
                                        trailing.push_str(&date_part_text(ch.local_name())?);
                                    }
                                    "annotationRef" => {
                                        // Official (t605 XPS@96): empty annotationRef
                                        // under pgNum ≡ bare PAGE (0-px).
                                        if ch.element_children().next().is_some()
                                            || !ch.attrs.is_empty()
                                        {
                                            return Err(unsupported());
                                        }
                                    }
                                    "fldChar" => {
                                        // Official (t605 XPS@96): fldChar under pgNum
                                        // (begin measured) ≡ bare PAGE (0-px).
                                        if ch.element_children().next().is_some() {
                                            return Err(unsupported());
                                        }
                                        let mut saw_ty = false;
                                        for (name, value) in ch.attrs.iter() {
                                            match local_of(name) {
                                                "fldCharType" => {
                                                    if saw_ty
                                                        || !matches!(
                                                            value.as_str(),
                                                            "begin" | "separate" | "end"
                                                        )
                                                    {
                                                        return Err(unsupported());
                                                    }
                                                    saw_ty = true;
                                                }
                                                _ => return Err(unsupported()),
                                            }
                                        }
                                        if !saw_ty {
                                            return Err(unsupported());
                                        }
                                    }
                                    "instrText" => {
                                        // Official (t605 XPS@96): instrText under
                                        // pgNum paints PAGE then the instr text
                                        // (e.g. " PAGE " → "1PAGE").
                                        if let Some(text) = instr_text_orphan_content(ch)? {
                                            trailing.push_str(&text);
                                        }
                                    }
                                    "footnoteRef" | "endnoteRef" => {
                                        // Official (t605 XPS@96): empty footnoteRef/
                                        // endnoteRef under pgNum ≡ PAGE then "1"
                                        // (same run size; not superscript here).
                                        if ch.element_children().next().is_some()
                                            || !ch.attrs.is_empty()
                                        {
                                            return Err(unsupported());
                                        }
                                        trailing.push('1');
                                    }
                                    "separator" | "continuationSeparator" => {
                                        // Official (t605 XPS@96): PAGE then same
                                        // body SepRule (2880 twip / remaining).
                                        if ch.element_children().next().is_some()
                                            || !ch.attrs.is_empty()
                                        {
                                            return Err(unsupported());
                                        }
                                        if sep_after.is_some() {
                                            return Err(unsupported());
                                        }
                                        sep_after =
                                            Some(ch.local_name() == "continuationSeparator");
                                    }
                                    "ruby" => {
                                        // Official (t605 XPS@96): ruby under pgNum ≡
                                        // PAGE then sibling ruby (0-px measured).
                                        // Empty rubyBase (empty rt measured) ≡ omit
                                        // under pgNum (bare PAGE ink).
                                        match ruby_part(ch, &fonts, color, bold, sz) {
                                            Ok(part) => ruby_after.push(part),
                                            Err(err) => {
                                                let base =
                                                    ch.child_by_local("rubyBase").ok_or(err)?;
                                                let empty_base =
                                                    base.element_children().next().is_none();
                                                if !empty_base {
                                                    return Err(unsupported());
                                                }
                                            }
                                        }
                                    }
                                    _ => return Err(unsupported()),
                                }
                            }
                            for (name, value) in grandchild.attrs.iter() {
                                match local_of(name) {
                                    "fmt" => {
                                        let _ = value;
                                    }
                                    "start" => {
                                        // Official (t605): start on pgNum ≡ omitted.
                                        let _ = value;
                                    }
                                    _ => return Err(unsupported()),
                                }
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            emit_field_part(
                                parts, "PAGE", "", ctx, sz, &fonts, color, color_set, bold,
                                bold_set, italic, italic_set, sz_set, fonts_set, None,
                            )?;
                            if !trailing.is_empty() {
                                pending_text.push_str(&trailing);
                                saw_text = true;
                            }
                            if !ruby_after.is_empty() {
                                if saw_text {
                                    push_resolved_text(
                                        parts,
                                        std::mem::take(&mut pending_text),
                                        sz,
                                        &fonts,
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
                                        pair_kern,
                                        fit_text_twip,
                                        has_no_break_hyphen,
                                        has_soft_hyphen,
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
                                        ea_layout.vert,
                                        ea_layout.combine,
                                        ea_layout.combine_brackets,
                                        perm_brackets,
                                    )?;
                                    saw_text = false;
                                }
                                parts.extend(ruby_after);
                            }
                            if let Some(continuation) = sep_after {
                                if saw_text {
                                    push_resolved_text(
                                        parts,
                                        std::mem::take(&mut pending_text),
                                        sz,
                                        &fonts,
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
                                        pair_kern,
                                        fit_text_twip,
                                        has_no_break_hyphen,
                                        has_soft_hyphen,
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
                                        ea_layout.vert,
                                        ea_layout.combine,
                                        ea_layout.combine_brackets,
                                        perm_brackets,
                                    )?;
                                    saw_text = false;
                                }
                                parts.push(InlinePart::SepRule { continuation });
                            }
                        }
                        // Official (t603): empty monthLong/dayLong/yearLong + Short
                        // paint local English calendar text (not omitted).
                        "monthLong" | "monthShort" | "dayLong" | "dayShort" | "yearLong"
                        | "yearShort" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            accept_empty_date_part(grandchild)?;
                            pending_text.push_str(&date_part_text(grandchild.local_name())?);
                            saw_text = true;
                        }
                        // Official (t514/t581/t582): bare|long|short date/time/dayOfWeek/
                        // number-form/script marks beside Hello ≡ omitted (do not invent
                        // "today"/time/localized numerals). Other vals stay NI.
                        "month"
                        | "day"
                        | "year"
                        | "monthLatin"
                        | "yearLatin"
                        | "dayOfWeek"
                        | "dayOfWeekLatin"
                        | "dayOfWeekEastAsia"
                        | "dayOfWeekCS"
                        | "hour"
                        | "minute"
                        | "amPm"
                        | "second"
                        | "milliseconds"
                        | "absolute"
                        | "ordinal"
                        | "ordinalText"
                        | "cardinalText"
                        | "hex"
                        | "ascii"
                        | "ansi"
                        | "eastAsia"
                        | "cs"
                        | "hAnsi"
                        | "hint"
                        | "rFonts"
                        | "yearMonth"
                        | "yearMonthDay"
                        | "yearMonthJapanese"
                        | "monthDay"
                        | "monthDayJapanese"
                        | "era"
                        | "aiueo"
                        | "iroha"
                        | "hyphen"
                        | "chineseCounting"
                        | "chineseCountingThousand"
                        | "chineseLegalSimplified"
                        | "koreanCounting"
                        | "koreanDigital"
                        | "koreanDigital2"
                        | "koreanLegal"
                        | "taiwaneseCounting"
                        | "taiwaneseCountingThousand"
                        | "taiwaneseDigital"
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
                        | "vietnameseCounting"
                        | "russianLower"
                        | "russianUpper"
                        | "numberInDash"
                        | "decimalEnclosedCircle"
                        | "decimalFullWidth"
                        | "decimalHalfWidth"
                        | "ideographDigital"
                        | "ideographTraditional"
                        | "ideographZodiac"
                        | "ideographZodiacTraditional"
                        | "ideographLegalTraditional"
                        | "japaneseCounting"
                        | "japaneseDigitalTenThousand"
                        | "japaneseLegal"
                        | "chicago"
                        | "ganada"
                        | "chosung"
                        | "decimalEnclosedFullstop"
                        | "decimalEnclosedParen"
                        | "decimalEnclosedCircleChinese"
                        | "ideographEnclosedCircle"
                        | "bahtText"
                        | "dollarText" => accept_date_form_mark(grandchild)?,
                        "lastRenderedPageBreak" => ignore_last_rendered_page_break(grandchild)?,
                        // Official (t480/t481): empty delText beside Hello is
                        // zero-px vs omitted (Word rejects non-empty delText
                        // without a del wrapper). Accept empty only.
                        "delText" => accept_empty_del_text(grandchild)?,
                        // Official (t491): empty delInstrText beside Hello ≡ omitted.
                        "delInstrText" => accept_empty_instr_like(grandchild)?,
                        // Official (t491): bare annotationRef beside Hello ≡ omitted
                        // (no comment chrome on a short Latin Hello).
                        "annotationRef" => accept_empty_mark(grandchild)?,
                        // Official (t584): body w:separator / continuationSeparator
                        // paint an inline black rule (2880 twip / remaining content).
                        "separator" | "continuationSeparator" => {
                            accept_empty_mark(grandchild)?;
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            parts.push(InlinePart::SepRule {
                                continuation: grandchild.local_name() == "continuationSeparator",
                            });
                        }
                        // Official (t493/t552/t554): left ptab ≡ omitted; leading
                        // center|right+leader=none promotes paragraph jc; mid-run
                        // inserts PTAB_MID_MARK and records mid_ptab_jc.
                        "ptab" => match parse_ptab(grandchild)? {
                            PtabAction::LeftNoop => {}
                            PtabAction::Align { jc, leader } => {
                                if leading_ptab_jc.is_some() || mid_ptab_jc.is_some() {
                                    return Err(unsupported());
                                }
                                let leading =
                                    !saw_text && pending_text.is_empty() && parts.is_empty();
                                if leading {
                                    *leading_ptab_jc = Some(jc);
                                    *leading_ptab_leader = leader;
                                } else if !pending_text.is_empty() {
                                    if pending_text.contains(super::wrap_indent::PTAB_MID_MARK) {
                                        return Err(unsupported());
                                    }
                                    pending_text.push(super::wrap_indent::PTAB_MID_MARK);
                                    *mid_ptab_jc = Some(jc);
                                    *mid_ptab_leader = leader;
                                } else if parts.len() == 1 {
                                    let InlinePart::Text { text, .. } = &mut parts[0] else {
                                        return Err(unsupported());
                                    };
                                    if text.is_empty()
                                        || text.contains(super::wrap_indent::PTAB_MID_MARK)
                                    {
                                        return Err(unsupported());
                                    }
                                    text.push(super::wrap_indent::PTAB_MID_MARK);
                                    *mid_ptab_jc = Some(jc);
                                    *mid_ptab_leader = leader;
                                } else {
                                    return Err(unsupported());
                                }
                            }
                        },
                        // 空对象仍省略。带内容的 OLE 画预览图。
                        "object" => {
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            push_ole_preview(pkg, doc_part, grandchild, dpi, parts)?;
                        }
                        // Official (t496): proofErr / bookmark / commentRange /
                        // moveFromRange / customXmlInsRange markers beside Hello
                        // (no children) are zero-px vs omitted.
                        "proofErr"
                        | "bookmarkStart"
                        | "bookmarkEnd"
                        | "commentRangeStart"
                        | "commentRangeEnd"
                        | "moveFromRangeStart"
                        | "moveFromRangeEnd"
                        | "moveToRangeStart"
                        | "moveToRangeEnd"
                        | "customXmlInsRangeStart"
                        | "customXmlInsRangeEnd"
                        | "customXmlDelRangeStart"
                        | "customXmlDelRangeEnd"
                        | "customXmlMoveFromRangeStart"
                        | "customXmlMoveFromRangeEnd"
                        | "customXmlMoveToRangeStart"
                        | "customXmlMoveToRangeEnd" => accept_range_mark_noop(grandchild)?,
                        // Official (t499): empty subDoc beside Hello ≡ omitted.
                        "subDoc" => accept_empty_ole_like(grandchild)?,
                        // Official (t501): empty ffData ≡ omitted.
                        "ffData" => accept_empty_ff_data(grandchild)?,
                        // Official (t502/t587): empty movie, or movie with only
                        // r:id, beside Hello ≡ omitted (0-px).
                        "movie" | "contentPart" | "ink" => accept_content_part_or_ink(grandchild)?,
                        // Official (t502): empty in-run oMath (xmlns ok) ≡ omitted.
                        "oMath" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                        }
                        // Official (t574): w:sym font+char → that font glyph;
                        // flush prior text so Hello keeps Calibri.
                        "sym" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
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
                                    pair_kern,
                                    fit_text_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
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
                                    ea_layout.vert,
                                    ea_layout.combine,
                                    ea_layout.combine_brackets,
                                    perm_brackets,
                                )?;
                                saw_text = false;
                            }
                            let (sym_font, ch) = parse_sym(grandchild)?;
                            let mut sym_fonts = fonts.clone();
                            sym_fonts.ascii = sym_font.clone();
                            sym_fonts.east_asia = sym_font.clone();
                            sym_fonts.cs = sym_font;
                            sym_fonts.cs_on = false;
                            push_resolved_text(
                                parts,
                                ch.to_string(),
                                sz,
                                &sym_fonts,
                                color,
                                color_set,
                                bold,
                                bold_set,
                                italic,
                                italic_set,
                                sz_set,
                                true,
                                false,
                                0,
                                false,
                                None,
                                false,
                                false,
                                VertAlign::Baseline,
                                false,
                                false,
                                100,
                                None,
                                UnderlineKind::None,
                                None,
                                StrikeKind::None,
                                EmKind::None,
                                false,
                                0.14,
                                [0, 0, 0],
                                false,
                                false,
                                false,
                                false,
                                false,
                                false,
                                None,
                                false,
                                false,
                                0,
                                false,
                            )?;
                        }
                        // Official (t381): an empty w:bdo w:val=rtl placed inside
                        // w:r, beside the run text, paints that text forward
                        // (Hi stays Hi, Hi) stays Hi)). It does not reverse or
                        // mirror. ltr, other vals, and children stay NI.
                        "bdo" => {
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            if grandchild
                                .attrs
                                .iter()
                                .any(|(name, _)| local_of(name) != "val")
                            {
                                return Err(unsupported());
                            }
                            if grandchild.attr_local("val").unwrap_or("") != "rtl" {
                                return Err(unsupported());
                            }
                        }
                        // Official (t496): in-run perm paints light gray brackets around Hello.
                        "permStart" => {
                            accept_perm_start_empty_edgrp(grandchild)?;
                            in_perm = true;
                        }
                        "permEnd" => {
                            accept_perm_end(grandchild)?;
                            in_perm = false;
                        }
                        _ => return Err(unsupported()),
                    }
                }
                if handled_field
                    && (caps
                        || spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
                        || vanish
                        || small_caps
                        || w_scale_pct != 100)
                {
                    return Err(unsupported());
                }
                if reverse_next_run {
                    if handled_field
                        || !saw_text
                        || caps
                        || spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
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
                        // Official bdo=rtl was measured on a plain run only.
                        return Err(unsupported());
                    }
                    if !bdo_rtl_text_allowed(&pending_text) {
                        return Err(unsupported());
                    }
                    pending_text = pending_text
                        .chars()
                        .rev()
                        .map(bdo_rtl_mirror_char)
                        .collect();
                    reverse_next_run = false;
                }
                if dir_rtl_noop {
                    if handled_field
                        || !saw_text
                        || caps
                        || spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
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
                    if !bidi_text_allowed(&pending_text) {
                        return Err(unsupported());
                    }
                    dir_rtl_noop = false;
                }
                if !handled_field && saw_text {
                    push_resolved_text(
                        parts,
                        pending_text,
                        sz,
                        &fonts,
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
                        pair_kern,
                        fit_text_twip,
                        has_no_break_hyphen,
                        has_soft_hyphen,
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
                        ea_layout.vert,
                        ea_layout.combine,
                        ea_layout.combine_brackets,
                        perm_brackets,
                    )?;
                }
            }
            _ => return Err(unsupported()),
        }
    }
    if open.is_some() {
        return Err(unsupported());
    }
    if reverse_next_run || dir_rtl_noop {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn push_run_parts(
    pkg: &Package,
    doc_part: &str,
    run: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
) -> Result<(), Error> {
    let mut sz = defaults.sz;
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
    let _has_no_break_hyphen = false;
    let _has_soft_hyphen = false;
    let mut pending_text = String::new();
    let mut saw_text = false;
    for child in run.element_children() {
        match child.local_name() {
            "rPr" => parse_plain_rpr(
                child,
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
            )?,
            "t" => {
                saw_text = true;
                pending_text.push_str(&element_text(child));
            }
            "drawing" => {
                if saw_text {
                    if pending_text.chars().any(|ch| ch.is_control() || ch == '\t') {
                        return Err(unsupported());
                    }
                    if !pending_text.is_empty() {
                        parts.push(InlinePart::Text {
                            text: std::mem::take(&mut pending_text),
                            sz,
                            fonts: fonts.clone(),
                            color,
                            color_set,
                            bold,
                            bold_set,
                            italic,
                            italic_set,
                            sz_set,
                            fonts_set,
                            super_script: false,
                            line_sz: sz,
                            char_spacing_twip: spacing_twip,
                            pair_kern,
                            fit_text_twip,
                            has_no_break_hyphen: false,
                            has_soft_hyphen: false,
                            vert_align,
                            w_scale_pct,
                            highlight: None,
                            underline: UnderlineKind::None,
                            underline_color: None,
                            strike: StrikeKind::None,
                            em: EmKind::None,
                            outline: false,
                            outline_width_pt: 0.14,
                            outline_color: [0, 0, 0],
                            outline_fill_under: false,
                            outline_algn_inset: false,
                            outline_cmpd_dbl: false,
                            emboss: false,
                            imprint: false,
                            shadow: false,

                            run_bdr: None,
                            ea_vert: ea_layout.vert,
                            ea_combine: ea_layout.combine,
                            ea_combine_brackets: ea_layout.combine_brackets,
                            perm_brackets: false,
                        });
                    }
                    saw_text = false;
                }
                match parse_drawing(pkg, doc_part, child, dpi)? {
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
                    DrawnPic::Float(img) => floats.push(attach_precede(img, parts, dpi)?),
                }
            }
            "tab" | "br" | "cr" | "noBreakHyphen" | "softHyphen" => return Err(unsupported()),
            // Official (t574): w:sym font+char → that font glyph (00XX≡F0XX).
            "sym" => {
                if saw_text {
                    if pending_text.chars().any(|ch| ch.is_control() || ch == '\t') {
                        return Err(unsupported());
                    }
                    if !pending_text.is_empty() {
                        parts.push(InlinePart::Text {
                            text: std::mem::take(&mut pending_text),
                            sz,
                            fonts: fonts.clone(),
                            color,
                            color_set,
                            bold,
                            bold_set,
                            italic,
                            italic_set,
                            sz_set,
                            fonts_set,
                            super_script: false,
                            line_sz: sz,
                            char_spacing_twip: spacing_twip,
                            pair_kern,
                            fit_text_twip,
                            has_no_break_hyphen: false,
                            has_soft_hyphen: false,
                            vert_align,
                            w_scale_pct,
                            highlight: None,
                            underline: UnderlineKind::None,
                            underline_color: None,
                            strike: StrikeKind::None,
                            em: EmKind::None,
                            outline: false,
                            outline_width_pt: 0.14,
                            outline_color: [0, 0, 0],
                            outline_fill_under: false,
                            outline_algn_inset: false,
                            outline_cmpd_dbl: false,
                            emboss: false,
                            imprint: false,
                            shadow: false,
                            run_bdr: None,
                            ea_vert: ea_layout.vert,
                            ea_combine: ea_layout.combine,
                            ea_combine_brackets: ea_layout.combine_brackets,
                            perm_brackets: false,
                        });
                    }
                    saw_text = false;
                }
                let (sym_font, ch) = parse_sym(child)?;
                let mut sym_fonts = fonts.clone();
                sym_fonts.ascii = sym_font.clone();
                sym_fonts.east_asia = sym_font.clone();
                sym_fonts.cs = sym_font;
                sym_fonts.cs_on = false;
                parts.push(InlinePart::Text {
                    text: ch.to_string(),
                    sz,
                    fonts: sym_fonts,
                    color,
                    color_set,
                    bold,
                    bold_set,
                    italic,
                    italic_set,
                    sz_set,
                    fonts_set: true,
                    super_script: false,
                    line_sz: sz,
                    char_spacing_twip: 0,
                    pair_kern: false,
                    fit_text_twip: None,
                    has_no_break_hyphen: false,
                    has_soft_hyphen: false,
                    vert_align: VertAlign::Baseline,
                    w_scale_pct: 100,
                    highlight: None,
                    underline: UnderlineKind::None,
                    underline_color: None,
                    strike: StrikeKind::None,
                    em: EmKind::None,
                    outline: false,
                    outline_width_pt: 0.14,
                    outline_color: [0, 0, 0],
                    outline_fill_under: false,
                    outline_algn_inset: false,
                    outline_cmpd_dbl: false,
                    emboss: false,
                    imprint: false,
                    shadow: false,
                    run_bdr: None,
                    ea_vert: ea_layout.vert,
                    ea_combine: ea_layout.combine,
                    ea_combine_brackets: ea_layout.combine_brackets,
                    perm_brackets: false,
                });
            }
            // Official (t603): orphan monthLong/… paint local English calendar text.
            "monthLong" | "monthShort" | "dayLong" | "dayShort" | "yearLong" | "yearShort" => {
                accept_empty_date_part(child)?;
                pending_text.push_str(&date_part_text(child.local_name())?);
                saw_text = true;
            }
            // Official (t581/t582): orphan date/time/dayOfWeek/number-form/script
            // bare|long|short ≡ omitted.
            "month"
            | "day"
            | "year"
            | "monthLatin"
            | "yearLatin"
            | "dayOfWeek"
            | "dayOfWeekLatin"
            | "dayOfWeekEastAsia"
            | "dayOfWeekCS"
            | "hour"
            | "minute"
            | "amPm"
            | "second"
            | "milliseconds"
            | "absolute"
            | "ordinal"
            | "ordinalText"
            | "cardinalText"
            | "hex"
            | "ascii"
            | "ansi"
            | "eastAsia"
            | "cs"
            | "hAnsi"
            | "hint"
            | "rFonts"
            | "yearMonth"
            | "yearMonthDay"
            | "yearMonthJapanese"
            | "monthDay"
            | "monthDayJapanese"
            | "era"
            | "aiueo"
            | "iroha"
            | "hyphen"
            | "chineseCounting"
            | "chineseCountingThousand"
            | "chineseLegalSimplified"
            | "koreanCounting"
            | "koreanDigital"
            | "koreanDigital2"
            | "koreanLegal"
            | "taiwaneseCounting"
            | "taiwaneseCountingThousand"
            | "taiwaneseDigital"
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
            | "vietnameseCounting"
            | "russianLower"
            | "russianUpper"
            | "numberInDash"
            | "decimalEnclosedCircle"
            | "decimalFullWidth"
            | "decimalHalfWidth"
            | "ideographDigital"
            | "ideographTraditional"
            | "ideographZodiac"
            | "ideographZodiacTraditional"
            | "ideographLegalTraditional"
            | "japaneseCounting"
            | "japaneseDigitalTenThousand"
            | "japaneseLegal"
            | "chicago"
            | "ganada"
            | "chosung"
            | "decimalEnclosedFullstop"
            | "decimalEnclosedParen"
            | "decimalEnclosedCircleChinese"
            | "ideographEnclosedCircle"
            | "bahtText"
            | "dollarText" => accept_date_form_mark(child)?,
            // 空对象仍省略。带内容的 OLE 或 pict 画预览图。
            "object" | "pict" => {
                if saw_text {
                    if pending_text.chars().any(|ch| ch.is_control() || ch == '\t') {
                        return Err(unsupported());
                    }
                    if !pending_text.is_empty() {
                        parts.push(InlinePart::Text {
                            text: std::mem::take(&mut pending_text),
                            sz,
                            fonts: fonts.clone(),
                            color,
                            color_set,
                            bold,
                            bold_set,
                            italic,
                            italic_set,
                            sz_set,
                            fonts_set,
                            super_script: false,
                            line_sz: sz,
                            char_spacing_twip: spacing_twip,
                            pair_kern,
                            fit_text_twip,
                            has_no_break_hyphen: false,
                            has_soft_hyphen: false,
                            vert_align,
                            w_scale_pct,
                            highlight: None,
                            underline: UnderlineKind::None,
                            underline_color: None,
                            strike: StrikeKind::None,
                            em: EmKind::None,
                            outline: false,
                            outline_width_pt: 0.14,
                            outline_color: [0, 0, 0],
                            outline_fill_under: false,
                            outline_algn_inset: false,
                            outline_cmpd_dbl: false,
                            emboss: false,
                            imprint: false,
                            shadow: false,
                            run_bdr: None,
                            ea_vert: ea_layout.vert,
                            ea_combine: ea_layout.combine,
                            ea_combine_brackets: ea_layout.combine_brackets,
                            perm_brackets: false,
                        });
                    }
                    saw_text = false;
                }
                push_ole_preview(pkg, doc_part, child, dpi, parts)?;
            }
            "subDoc" => accept_empty_ole_like(child)?,
            // Official (t492): orphan fldChar separate|end ≡ omitted.
            "fldChar" => accept_fld_char_orphan(child)?,
            // Official (t480/t481): empty delText is a no-op vs omitted.
            "delText" => accept_empty_del_text(child)?,
            // Official (t491): empty instrText/delInstrText ≡ omitted.
            // Official (t604): non-empty orphan instrText paints like w:t.
            "instrText" => {
                if let Some(text) = instr_text_orphan_content(child)? {
                    pending_text.push_str(&text);
                    saw_text = true;
                }
            }
            "delInstrText" => accept_empty_instr_like(child)?,
            "annotationRef" => accept_empty_mark(child)?,
            // Official (t584): orphan body separator / continuationSeparator.
            "separator" | "continuationSeparator" => {
                accept_empty_mark(child)?;
                if saw_text {
                    if pending_text.chars().any(|ch| ch.is_control() || ch == '\t') {
                        return Err(unsupported());
                    }
                    if !pending_text.is_empty() {
                        parts.push(InlinePart::Text {
                            text: std::mem::take(&mut pending_text),
                            sz,
                            fonts: fonts.clone(),
                            color,
                            color_set,
                            bold,
                            bold_set,
                            italic,
                            italic_set,
                            sz_set,
                            fonts_set,
                            super_script: false,
                            line_sz: sz,
                            char_spacing_twip: spacing_twip,
                            pair_kern,
                            fit_text_twip,
                            has_no_break_hyphen: false,
                            has_soft_hyphen: false,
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
                            ea_vert: ea_layout.vert,
                            ea_combine: ea_layout.combine,
                            ea_combine_brackets: ea_layout.combine_brackets,
                            perm_brackets: false,
                        });
                    }
                    saw_text = false;
                }
                parts.push(InlinePart::SepRule {
                    continuation: child.local_name() == "continuationSeparator",
                });
            }
            "ptab" => accept_ptab_noop(child)?,
            "proofErr"
            | "bookmarkStart"
            | "bookmarkEnd"
            | "commentRangeStart"
            | "commentRangeEnd"
            | "moveFromRangeStart"
            | "moveFromRangeEnd"
            | "moveToRangeStart"
            | "moveToRangeEnd"
            | "customXmlInsRangeStart"
            | "customXmlInsRangeEnd"
            | "customXmlDelRangeStart"
            | "customXmlDelRangeEnd"
            | "customXmlMoveFromRangeStart"
            | "customXmlMoveFromRangeEnd"
            | "customXmlMoveToRangeStart"
            | "customXmlMoveToRangeEnd" => accept_range_mark_noop(child)?,
            // Official (t501/t502/t503/t587): empty ffData / movie / contentPart /
            // ink / oMath ≡ omitted. movie with only r:id also ≡ omitted (0-px).
            "ffData" => accept_empty_mark(child)?,
            "movie" | "contentPart" | "ink" => accept_content_part_or_ink(child)?,
            "oMath" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
            }
            // Official (t509): permStart id + edGrp="" ≡ omitted on Hello.
            // Official (t603): edGrp=everyone ≡ empty.
            "permStart" => accept_perm_start_empty_edgrp(child)?,
            // Official (t585): permEnd id ≡ omitted on Hello.
            "permEnd" => accept_perm_end(child)?,
            _ => return Err(unsupported()),
        }
    }
    if saw_text {
        if pending_text.chars().any(|ch| ch.is_control() || ch == '\t') {
            return Err(unsupported());
        }
        if !pending_text.is_empty() {
            parts.push(InlinePart::Text {
                text: pending_text,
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
                super_script: false,
                line_sz: sz,
                char_spacing_twip: spacing_twip,
                pair_kern,
                fit_text_twip,
                has_no_break_hyphen: false,
                has_soft_hyphen: false,
                vert_align,
                w_scale_pct,
                highlight: None,
                underline: UnderlineKind::None,
                underline_color: None,
                strike: StrikeKind::None,
                em: EmKind::None,
                outline: false,
                outline_width_pt: 0.14,
                outline_color: [0, 0, 0],
                outline_fill_under: false,
                outline_algn_inset: false,
                outline_cmpd_dbl: false,
                emboss: false,
                imprint: false,
                shadow: false,

                run_bdr: None,
                ea_vert: ea_layout.vert,
                ea_combine: ea_layout.combine,
                ea_combine_brackets: ea_layout.combine_brackets,
                perm_brackets: false,
            });
        }
    }
    Ok(())
}

pub(super) fn comment_mark_id(el: &Element) -> Result<String, Error> {
    el.attr_local("id")
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(unsupported)
}

pub(super) fn ruby_part(
    el: &Element,
    fonts: &RunFonts,
    color: [u8; 3],
    bold: bool,
    ambient_sz: u32,
) -> Result<InlinePart, Error> {
    Ok(InlinePart::Ruby {
        spec: super::super::ruby_paint::parse_ruby(el, ambient_sz)?,
        fonts: fonts.clone(),
        color,
        bold,
        italic: false,
    })
}

pub(super) fn parse_omath_para(el: &Element) -> Result<Option<InlinePart>, Error> {
    let mut jc = Some(AlignPara::Center);
    let mut om = None;
    for child in el.element_children() {
        match child.local_name() {
            "oMathParaPr" => {
                if let Some(jc_el) = child.child_by_local("jc") {
                    let val = jc_el.attr_local("val").unwrap_or("center");
                    jc = Some(match val {
                        "left" => AlignPara::Left,
                        "right" => AlignPara::Right,
                        "center" | "centerGroup" => AlignPara::Center,
                        _ => return Err(unsupported()),
                    });
                }
            }
            "oMath" => {
                if om.is_some() {
                    return Err(unsupported());
                }
                om = Some(child);
            }
            _ => return Err(unsupported()),
        }
    }
    // Official (t491): empty oMathPara (no oMath) beside Hello ≡ omitted.
    let Some(om) = om else {
        return Ok(None);
    };
    Ok(Some(InlinePart::Math {
        nodes: super::super::math_expr::nodes_of_omath(om),
        display: true,
        jc,
        sz: DEFAULT_SZ,
    }))
}

pub(super) fn parse_on_off(el: &Element, default_when_absent_val: bool) -> Result<bool, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen_val = false;
    let mut result = default_when_absent_val;
    for (name, value) in el.attrs.iter() {
        if local_of(name) != "val" {
            return Err(unsupported());
        }
        if seen_val {
            return Err(unsupported());
        }
        seen_val = true;
        result = on_off_token(value.as_str())?;
    }
    Ok(result)
}

pub(super) fn story_contextual_spacing(para: &StoryPara) -> bool {
    match para {
        StoryPara::Empty(flow) => flow.contextual_spacing,
        StoryPara::Text(text) => text.contextual_spacing,
        StoryPara::Image(img) => img.contextual_spacing,
        StoryPara::Mixed(mixed) => mixed.contextual_spacing,
        StoryPara::Table(_) => false,
    }
}

pub(super) fn cell_contextual_spacing(para: &CellPara) -> bool {
    match para {
        CellPara::Empty(flow) | CellPara::InCellFloat { flow, .. } => flow.contextual_spacing,
        CellPara::Text(text) => text.contextual_spacing,
        CellPara::Image(img) => img.contextual_spacing,
        CellPara::Mixed(mixed) => mixed.contextual_spacing,
        CellPara::Table(_) => false,
    }
}

pub(super) fn reject_multi_item_contextual(flagged: bool, n: usize) -> Result<(), Error> {
    // Headers, footers, and table cells: official typo was body text only.
    if flagged && n > 1 {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn para_style_key(style: &Option<String>) -> &str {
    match style {
        Some(s) if s != "Normal" => s.as_str(),
        _ => "Normal",
    }
}

pub(super) fn body_text_paras(story: &[StoryItem]) -> Option<Vec<&PendingText>> {
    // Official typo: 2, 3, and 4 same-Normal body text paragraphs use the
    // pairwise inter-para gap. Floats or a non-text item stay unmeasured.
    if story.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(story.len());
    for item in story {
        if !item.floats.is_empty() {
            return None;
        }
        match &item.para {
            StoryPara::Text(text) => out.push(text),
            _ => return None,
        }
    }
    Some(out)
}

pub(super) fn official_two_text_inter_para_gap(prev: &PendingText, next: &PendingText) -> i64 {
    // Official typo, adjacent same-style body text paragraphs (omitted pStyle
    // = Normal), measured on 2, 3, and 4 paragraphs: the gap is max(after,
    // before). If the following paragraph has contextualSpacing, its before
    // is ignored for that gap. If the previous paragraph has contextualSpacing,
    // its after is subtracted from the gap, never below zero. CS with 0
    // before/after is a no-op. Different styles do not apply CS (ECMA); that
    // path uses max only. Each adjacent pair is independent.
    let after = prev.after_twip.max(0);
    let mut before = next.before_twip.max(0);
    let same_normal = para_style_key(&prev.para_style) == "Normal"
        && para_style_key(&next.para_style) == "Normal";
    if same_normal && next.contextual_spacing {
        before = 0;
    }
    let mut gap = after.max(before);
    if same_normal && prev.contextual_spacing {
        gap = gap.saturating_sub(after);
    }
    gap
}

pub(super) fn first_lead_for_two_body_text(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    at_page_top: bool,
    top_pad: i64,
) -> i64 {
    let before = if body_text_paras(story).is_some() && idx >= 1 && !at_page_top {
        0
    } else {
        line.before_twip.max(0)
    };
    before.saturating_add(top_pad)
}

pub(super) fn trailing_two_body_text_spacing(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
) -> i64 {
    if let Some(paras) = body_text_paras(story) {
        if idx + 1 < paras.len() {
            return official_two_text_inter_para_gap(paras[idx], paras[idx + 1]);
        }
    }
    line.after_twip.max(0)
}

fn text_embeds_flow_break(line: &PendingText) -> bool {
    line.trailing_column_empty_adv.is_some()
        || line.text.contains('\u{0c}')
        || line.text.contains('\u{0e}')
}

/// 段内换页或分栏会打断相邻正文，估算和摆放都不按取大扣。
pub(super) fn para_embeds_flow_break(para: &StoryPara) -> bool {
    match para {
        StoryPara::Text(line) => text_embeds_flow_break(line),
        StoryPara::Mixed(mixed) => mixed.parts.iter().any(|part| {
            matches!(
                part,
                InlinePart::Text { text, .. }
                    if text.contains('\u{0c}') || text.contains('\u{0e}')
            )
        }),
        _ => false,
    }
}

/// 普通正文才参与同页段距取大。边框、浮动、编号框、非 Normal、contextualSpacing、换页或分栏都不参与。
pub(super) fn text_body_gap_eligible(line: &PendingText, floats_empty: bool) -> bool {
    floats_empty
        && !text_embeds_flow_break(line)
        && line.pbdr.is_none()
        && line.frame.is_none()
        && line.list_marker.is_none()
        && !line.contextual_spacing
        && para_style_key(&line.para_style) == "Normal"
}

/// 混排只有普通文字 run 时才与纯文本共用段距。拼音、图、公式等不参与。
pub(super) fn mixed_body_gap_eligible(mixed: &PendingMixed, floats_empty: bool) -> bool {
    floats_empty
        && !mixed.contextual_spacing
        && para_style_key(&mixed.para_style) == "Normal"
        && !mixed.parts.is_empty()
        && mixed.parts.iter().all(|part| {
            matches!(part, InlinePart::Text { text, .. }
                if !text.contains('\u{0c}') && !text.contains('\u{0e}'))
        })
}

pub(super) fn story_body_gap_eligible(para: &StoryPara, floats_empty: bool) -> bool {
    match para {
        StoryPara::Text(line) => text_body_gap_eligible(line, floats_empty),
        StoryPara::Mixed(mixed) => mixed_body_gap_eligible(mixed, floats_empty),
        _ => false,
    }
}

pub(super) fn story_spacing_pair(para: &StoryPara) -> Option<(i64, i64)> {
    match para {
        StoryPara::Text(line) => Some((line.before_twip, line.after_twip)),
        StoryPara::Mixed(mixed) => Some((mixed.before_twip, mixed.after_twip)),
        _ => None,
    }
}

/// 同页且前段已经按普通正文落下时，段前只补超出前段 after 的部分。
/// 页顶、不能抵扣或本段不参与时，返回完整段前。
pub(super) fn same_page_body_before(
    before_twip: i64,
    at_page_top: bool,
    eligible: bool,
    prev_after: Option<i64>,
) -> i64 {
    let before = before_twip.max(0);
    if at_page_top || !eligible {
        return before;
    }
    before - body_gap_overlap(before, prev_after.unwrap_or(0))
}

/// 已计入前段段后、无需再计入本段段前的距离。
pub(super) fn body_gap_overlap(before_twip: i64, prev_after: i64) -> i64 {
    let before = before_twip.max(0);
    let prev = prev_after.max(0);
    before.min(prev)
}

pub(super) fn reject_unmeasured_body_contextual(
    sections: &[(Vec<StoryItem>, &Element)],
) -> Result<(), Error> {
    for (items, _) in sections {
        if !items.iter().any(|it| story_contextual_spacing(&it.para)) {
            continue;
        }
        // Official typo: a single short Hello plus CS is a no-op; 2, 3, and 4
        // same-Normal body text paragraphs use the pairwise gap. Frames,
        // borders, and same non-Normal styles stay unmeasured.
        if items.len() == 1 {
            continue;
        }
        let Some(paras) = body_text_paras(items) else {
            return Err(unsupported());
        };
        for p in &paras {
            if p.frame.is_some() || p.pbdr.is_some() {
                return Err(unsupported());
            }
        }
        if paras.len() == 2 {
            let ka = para_style_key(&paras[0].para_style);
            let kb = para_style_key(&paras[1].para_style);
            if ka == kb && ka != "Normal" {
                // Same non-Normal style plus CS was not official-exported as typo.
                return Err(unsupported());
            }
        } else if paras
            .iter()
            .any(|p| para_style_key(&p.para_style) != "Normal")
        {
            return Err(unsupported());
        }
    }
    Ok(())
}

pub(super) fn explicit_break_segments(text: &str) -> usize {
    text.split(['\n', '\u{0c}', '\u{0e}'])
        .filter(|s| !s.is_empty())
        .count()
        .max(1)
}

pub(super) fn reject_if_word_wrap_off(
    off: bool,
    source: &str,
    rows: &[String],
) -> Result<(), Error> {
    // Official typo: wordWrap on/off is pixel-identical on a short unwrapped
    // Hello. On a wrapping Latin line, val=0 still wraps but breaks mid-word
    // at the line extent (measured). Body text uses wrap_text_lines.
    // Unmeasured stacks (table cells, page/column-break text, float) stay NI.
    if off && rows.len() > explicit_break_segments(source) {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn reject_unmeasured_ppr_noops(
    flow: &ParaFlow,
    parts: &[InlinePart],
    indent: i64,
) -> Result<(), Error> {
    let mut texts = String::new();
    let mut default_plain = true;
    let mut special = false;
    let mut text_parts = 0usize;
    let mut measured_exact_sz = true;
    for part in parts {
        match part {
            InlinePart::Text {
                text,
                line_sz,
                vert_align,
                w_scale_pct,
                char_spacing_twip,
                pair_kern,
                ..
            } => {
                text_parts += 1;
                texts.push_str(text);
                if *line_sz != DEFAULT_SZ
                    || *vert_align != VertAlign::Baseline
                    || *w_scale_pct != 100
                    || *char_spacing_twip != 0
                    || *pair_kern
                {
                    default_plain = false;
                }
                if !matches!(*line_sz, 28 | 44 | 56 | 66)
                    || *vert_align != VertAlign::Baseline
                    || *w_scale_pct != 100
                    || *char_spacing_twip != 0
                    || *pair_kern
                {
                    measured_exact_sz = false;
                }
            }
            _ => special = true,
        }
    }
    if flow.pbdr.is_some() {
        if parts.is_empty() || special || text_parts != 1 {
            return Err(unsupported());
        }
        if flow.text_dir_tbrl || !matches!(flow.text_align, TextAlign::None) {
            return Err(unsupported());
        }
    }
    if flow.ea_punct_present && texts.chars().any(is_east_asia_char) {
        return Err(unsupported());
    }
    if flow.adjust_right_ind {
        let non_left = !matches!(flow.jc, None | Some(AlignPara::Left));
        if flow.indent_right != 0 || non_left {
            return Err(unsupported());
        }
    }
    if !matches!(flow.text_align, TextAlign::None) && !parts.is_empty() {
        // Official typo: center/top/bottom is a no-op on measured auto and
        // atLeast short Hello (auto 240..1200 listed below; atLeast includes
        // 1200/1440). On exact line spacing, typo baseline shifts by a measured
        // dy (default 11 pt short Latin). Other line rules stay NI.
        let ok_line = matches!(
            flow.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240 | 360 | 480 | 600 | 720 | 800 | 900 | 960 | 1080 | 1200
            } | LineSpacing::AtLeast(240 | 360 | 480 | 720 | 960 | 1200 | 1440)
                | LineSpacing::Exact(_)
        );
        let measured_exact = measured_exact_sz && matches!(flow.line, LineSpacing::Exact(480));
        if !ok_line || !(default_plain || measured_exact) || special || text_parts != 1 {
            return Err(unsupported());
        }
    }
    if flow.text_dir_tbrl && !parts.is_empty() {
        // Official tbRl is a no-op only on a short unwrapped default 11 pt Latin Hello.
        if !matches!(
            flow.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        ) {
            return Err(unsupported());
        }
        if !default_plain || special || text_parts != 1 {
            return Err(unsupported());
        }
        if texts.chars().any(is_east_asia_char) {
            return Err(unsupported());
        }
        if texts.contains('\t')
            || texts.contains('\n')
            || texts.contains('\u{0c}')
            || texts.contains('\u{0e}')
        {
            return Err(unsupported());
        }
        let non_left = !matches!(flow.jc, None | Some(AlignPara::Left));
        if indent != 0 || flow.indent_right != 0 || flow.indent_first_delta != 0 || non_left {
            return Err(unsupported());
        }
    }
    Ok(())
}

pub(super) fn accept_dir(el: &Element) -> Result<bool, Error> {
    if el.attrs.iter().any(|(name, _)| local_of(name) != "val") {
        return Err(unsupported());
    }
    match el.attr_local("val").unwrap_or("") {
        "ltr" => Ok(false),
        "rtl" => Ok(true),
        _ => Err(unsupported()),
    }
}

pub(super) fn accept_bdo(el: &Element) -> Result<bool, Error> {
    // Official bdo=ltr is typo-identical to omitted. Official bdo=rtl reverses
    // the contained characters in the same typo box. Paired punctuation
    // ()<>[]{} is mirrored; other measured glyphs are not.
    if el.attrs.iter().any(|(name, _)| local_of(name) != "val") {
        return Err(unsupported());
    }
    match el.attr_local("val").unwrap_or("") {
        "ltr" => Ok(false),
        "rtl" => Ok(true),
        _ => Err(unsupported()),
    }
}

pub(super) fn para_jc_is_left_or_default(p: &Element) -> bool {
    let Some(ppr) = p.child_by_local("pPr") else {
        return true;
    };
    let Some(jc) = ppr.child_by_local("jc") else {
        return true;
    };
    matches!(jc.attr_local("val").unwrap_or(""), "" | "left" | "start")
}

pub(super) fn bdo_rtl_text_allowed(text: &str) -> bool {
    // Official ExportAsFixedFormat: short unwrapped left runs reverse in the
    // same typo box (glyphs not mirrored). Measured 0-px vs plain reversed:
    // Latin letters, ASCII digits, spaces, CJK, and the ASCII punct below.
    // Official (t381) bdo=rtl mirrors paired punctuation ()<>[]{} after the
    // reverse. U+2026 ellipsis也按反序画出，残差不挡出图。
    !text.is_empty()
        && text.chars().all(|ch| {
            ch.is_ascii_alphabetic()
                || ch.is_ascii_digit()
                || ch == ' '
                || is_east_asia_char(ch)
                || matches!(
                    ch,
                    '!' | ','
                        | '.'
                        | '?'
                        | ':'
                        | ';'
                        | '-'
                        | '/'
                        | '"'
                        | '\''
                        | '#'
                        | '@'
                        | '%'
                        | '&'
                        | '*'
                        | '+'
                        | '='
                        | '_'
                        | '~'
                        | '|'
                        | '\\'
                        | '^'
                        | '$'
                        | '…'
                        | '('
                        | ')'
                        | '<'
                        | '>'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                )
        })
}

pub(super) fn bdo_rtl_mirror_char(ch: char) -> char {
    // Unicode Bidi_Mirrored pairs. Official t381 closing brackets and angles
    // paint as their opposite after the character reverse.
    match ch {
        '(' => ')',
        ')' => '(',
        '<' => '>',
        '>' => '<',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        other => other,
    }
}

pub(super) fn accept_named_wrapper(el: &Element, required: &[&str]) -> Result<(), Error> {
    // Official (t511): customXml uri="" + element non-empty ≡ omitted on Hello.
    // Other required attrs (e.g. element) still need a non-empty value.
    let mut seen = vec![false; required.len()];
    for (name, value) in el.attrs.iter() {
        let local = local_of(name);
        match required.iter().position(|item| *item == local) {
            Some(i) if !seen[i] && (local == "uri" || !value.is_empty()) => seen[i] = true,
            _ => return Err(unsupported()),
        }
    }
    if seen.iter().any(|ok| !*ok) {
        return Err(unsupported());
    }
    Ok(())
}

/// Official (t511/t514): customXml element required; uri may be absent, empty,
/// or non-empty — all ≡ omitted on short Latin Hello (no invent of paint).
pub(super) fn accept_named_wrapper_uri_optional(el: &Element) -> Result<(), Error> {
    let mut saw_element = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "uri" => {
                let _ = value;
            }
            "element" => {
                if saw_element || value.is_empty() {
                    return Err(unsupported());
                }
                saw_element = true;
            }
            _ => return Err(unsupported()),
        }
    }
    if !saw_element {
        return Err(unsupported());
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t481): empty `w:delText` next to visible `w:t`
/// is typo-identical to omitted. Non-empty delText without a del wrapper is
/// rejected by Word; do not invent omission of non-empty deleted text here.
pub(super) fn accept_empty_del_text(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, _) in el.attrs.iter() {
        if local_of(name) != "space" {
            return Err(unsupported());
        }
    }
    if !el.text_content().is_empty() {
        return Err(unsupported());
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t491): empty `instrText` / `delInstrText` next to
/// visible `w:t` (no open field) is typo-identical to omitted.
pub(super) fn accept_empty_instr_like(el: &Element) -> Result<(), Error> {
    accept_empty_del_text(el)
}

/// Official ExportAsFixedFormat (t604): orphan non-empty `instrText` (no open
/// field) paints its text like `w:t` (PAGE+Hello → PAGEHello). Attrs only
/// xml:space=preserve|default. Non-empty `delInstrText` stays NI (Word rejects).
pub(super) fn instr_text_orphan_content(el: &Element) -> Result<Option<String>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, value) in el.attrs.iter() {
        let local = local_of(name);
        if local == "space" {
            if value != "preserve" && value != "default" {
                return Err(unsupported());
            }
            continue;
        }
        return Err(unsupported());
    }
    let text = el.text_content();
    if text.is_empty() {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}

/// Official ExportAsFixedFormat (t491): bare `annotationRef` with no attrs/children
/// beside Hello is typo-identical to omitted.
pub(super) fn accept_empty_mark(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.attrs.is_empty() {
        return Err(unsupported());
    }
    if !el.text_content().is_empty() {
        return Err(unsupported());
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t503/t585/t587): empty `contentPart` / `ink` /
/// `movie`, or contentPart/movie with only r:id (target unresolved ok), beside
/// Hello ≡ omitted.
pub(super) fn accept_content_part_or_ink(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    if el.attrs.is_empty() {
        return Ok(());
    }
    if el.local_name() != "contentPart" && el.local_name() != "movie" {
        return Err(unsupported());
    }
    let mut saw_id = false;
    for (name, value) in el.attrs.iter() {
        // r:id local name is "id"
        if local_of(name) != "id" || saw_id || value.is_empty() {
            return Err(unsupported());
        }
        saw_id = true;
    }
    if !saw_id {
        return Err(unsupported());
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t581/t582): bare date/time/dayOfWeek/number-form/
/// script marks (month…dollarText, incl. hAnsi/hint/rFonts/yearMonth/…/bahtText) and
/// val=long|short beside Hello are zero-px vs omitted (do not invent "today"/time/
/// localized numerals). Other vals stay NI.
/// Official ExportAsFixedFormat (t603): empty monthLong/monthShort/
/// dayLong/dayShort/yearLong/yearShort paint the local calendar part
/// (English) immediately before following run text — measured Dec 2026:
/// monthLong=December, monthShort=12, dayLong=Friday (weekday), dayShort=11,
/// yearLong=2026, yearShort=26. Do not treat as omitted (unlike bare
/// month/day/year form marks).
/// Bare TIME field text from GetLocalTime. Format measured from official Word
/// ExportAsFixedFormat (t654): h:mm AM/PM with a single space (e.g. "7:18 PM",
/// "12:15 AM"). Do not paint the fldSimple cache.
/// Measured official TIME default: h:mm AM/PM (single space, no hour pad).
pub(super) fn format_time_hmm_ampm(hour: u32, minute: u32) -> Result<String, Error> {
    if minute > 59 {
        return Err(unsupported());
    }
    let (h12, ampm) = match hour {
        0 => (12u32, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        13..=23 => (hour - 12, "PM"),
        _ => return Err(unsupported()),
    };
    Ok(format!("{}:{:02} {}", h12, minute, ampm))
}

pub(super) fn time_field_text() -> Result<String, Error> {
    let (hour, minute) = local_hm()?;
    format_time_hmm_ampm(hour, minute)
}

fn local_hm() -> Result<(u32, u32), Error> {
    #[cfg(windows)]
    {
        let mut time = DatePartSystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        unsafe { GetLocalTimeDatePart(&mut time) };
        if time.hour > 23 || time.minute > 59 {
            return Err(unsupported());
        }
        Ok((u32::from(time.hour), u32::from(time.minute)))
    }
    #[cfg(not(windows))]
    {
        Err(unsupported())
    }
}

pub(super) fn date_part_text(kind: &str) -> Result<String, Error> {
    let (year, month, day, wday) = local_ymd_wday()?;
    Ok(match kind {
        "monthLong" => MONTH_LONG[(month as usize).saturating_sub(1).min(11)].to_string(),
        "monthShort" => month.to_string(),
        "dayLong" => WEEKDAY_LONG[(wday as usize).min(6)].to_string(),
        "dayShort" => day.to_string(),
        "yearLong" => year.to_string(),
        "yearShort" => format!("{:02}", year.rem_euclid(100)),
        _ => return Err(unsupported()),
    })
}

const MONTH_LONG: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAY_LONG: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// Local Y-M-D + weekday (0=Sunday) for date-part paint. Windows uses
/// GetLocalTime (same path as Excel NOW). Non-Windows stays NI.
fn local_ymd_wday() -> Result<(i32, u32, u32, u32), Error> {
    #[cfg(windows)]
    {
        let mut time = DatePartSystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        unsafe { GetLocalTimeDatePart(&mut time) };
        if time.month < 1 || time.month > 12 || time.day < 1 || time.day > 31 {
            return Err(unsupported());
        }
        Ok((
            i32::from(time.year),
            u32::from(time.month),
            u32::from(time.day),
            u32::from(time.day_of_week),
        ))
    }
    #[cfg(not(windows))]
    {
        let _ = ();
        Err(unsupported())
    }
}

#[cfg(windows)]
#[repr(C)]
struct DatePartSystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    #[link_name = "GetLocalTime"]
    fn GetLocalTimeDatePart(time: *mut DatePartSystemTime);
}

/// Empty date-part element (no attrs/children) → Ok; else NI.
pub(super) fn accept_empty_date_part(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some()
        || !el.text_content().is_empty()
        || !el.attrs.is_empty()
    {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn accept_date_form_mark(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    if el.attrs.is_empty() {
        return Ok(());
    }
    let mut seen = false;
    for (name, value) in el.attrs.iter() {
        if local_of(name) != "val" || seen {
            return Err(unsupported());
        }
        match value.as_str() {
            "long" | "short" => {}
            _ => return Err(unsupported()),
        }
        seen = true;
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t492): empty `object` / `pict` / `subDoc` beside
/// Hello ≡ omitted. Official (t500/t501): `object` with only dxaOrig/dyaOrig
/// (non-negative integers, either or both) and no children is also zero-px vs
/// omitted — Word does not paint an empty OLE frame from size attrs alone.
pub(super) fn accept_empty_ole_like(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    if el.attrs.is_empty() {
        return Ok(());
    }
    if el.local_name() != "object" {
        return Err(unsupported());
    }
    let mut saw = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "dxaOrig" | "dyaOrig" => {
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n < 0 {
                    return Err(unsupported());
                }
                saw = true;
            }
            // Official (t502/t503): empty progId / style ≡ omitted (alone or with size).
            "progId" | "style" if value.is_empty() => {
                saw = true;
            }
            _ => return Err(unsupported()),
        }
    }
    if saw {
        Ok(())
    } else {
        Err(unsupported())
    }
}

/// Official ExportAsFixedFormat (t501): empty `ffData` inside a field or beside
/// Hello is zero-px vs omitted (no form-field chrome on a short Latin Hello).
pub(super) fn accept_empty_ff_data(el: &Element) -> Result<(), Error> {
    // Official (t501/t504/t505): empty ffData, or only invent-free empty/off
    // children (name/@val="", enabled/calcOnExit=0, empty entry/exitMacro)
    // ≡ omitted on short Latin Hello (no form-field chrome).
    if !el.attrs.is_empty() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    for kid in el.element_children() {
        match kid.local_name() {
            // Official (t513): name any val ≡ omitted on Hello (no chrome).
            // entryMacro/exitMacro stay empty-val only (non-empty unmeasured).
            "name" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let _ = value;
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            // Official (t514): entryMacro/exitMacro any val ≡ omitted on Hello.
            "entryMacro" | "exitMacro" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let _ = value;
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            // Official (t505/t507): enabled/calcOnExit on|off ≡ omitted on Hello.
            "enabled" | "calcOnExit" => {
                let _ = parse_on_off(kid, true)?;
            }
            // Official (t506/t507): label/tabIndex any non-neg int ≡ omitted.
            "label" | "tabIndex" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let v: i64 = value.parse().map_err(|_| unsupported())?;
                    if v < 0 {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            // Official (t506/t507): empty checkBox/textInput, or checkBox checked=0,
            // or textInput type=regular ≡ omitted (no form chrome on Hello).
            "checkBox" => accept_ff_checkbox(kid)?,
            "textInput" => accept_ff_text_input(kid)?,
            // Official (t507/t508): empty ddList, or only result/default=0 ≡ omitted.
            "ddList" => accept_ff_dd_list(kid)?,
            // Official (t508): helpText/statusText type=text val="" ≡ omitted.
            "helpText" | "statusText" => accept_ff_help_or_status(kid)?,
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t492): orphan `fldChar` separate|end (no open field)
/// beside Hello ≡ omitted. Begin still opens a field.

fn accept_ff_checkbox(el: &Element) -> Result<(), Error> {
    // Official (t506/t508): empty; checked=0; default=0; empty sizeAuto; size>=0 ≡ omitted.
    if !el.attrs.is_empty() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    for kid in el.element_children() {
        match kid.local_name() {
            // Official (t513): checked on|off ≡ omitted on Hello (no chrome).
            // default stays off-only (on unmeasured).
            "checked" => {
                let _ = parse_on_off(kid, true)?;
            }
            // Official (t514): default on|off ≡ omitted on Hello (no chrome).
            "default" => {
                let _ = parse_on_off(kid, true)?;
            }
            "sizeAuto" => {
                if kid.element_children().next().is_some()
                    || !kid.attrs.is_empty()
                    || !kid.text_content().is_empty()
                {
                    return Err(unsupported());
                }
            }
            "size" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let v: i64 = value.parse().map_err(|_| unsupported())?;
                    if v < 0 {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn accept_ff_text_input(el: &Element) -> Result<(), Error> {
    // Official (t506/t508): empty; type=regular; maxLength=0; default=""; format="" ≡ omitted.
    if !el.attrs.is_empty() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    for kid in el.element_children() {
        match kid.local_name() {
            // Official (t513): type=regular|number|date ≡ omitted on Hello.
            "type" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    // Official (t513/t514): regular|number|date|currentDate|currentTime|calculated.
                    if !matches!(
                        value.as_str(),
                        "regular"
                            | "number"
                            | "date"
                            | "currentDate"
                            | "currentTime"
                            | "calculated"
                    ) {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            // Official (t508/t512): maxLength any non-neg ≡ omitted on Hello.
            "maxLength" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let v: i64 = value.parse().map_err(|_| unsupported())?;
                    if v < 0 {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            // Official (t513): default/format any val ≡ omitted on Hello.
            "default" | "format" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let _ = value;
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn accept_ff_dd_list(el: &Element) -> Result<(), Error> {
    // Official (t507/t508/t512): empty; result/default any non-neg ≡ omitted.
    if !el.attrs.is_empty() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    for kid in el.element_children() {
        match kid.local_name() {
            "result" | "default" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let v: i64 = value.parse().map_err(|_| unsupported())?;
                    if v < 0 {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            // Official (t513): listEntry any val ≡ omitted on Hello (no chrome).
            "listEntry" => {
                if kid.element_children().next().is_some() || !kid.text_content().is_empty() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (n, value) in kid.attrs.iter() {
                    if local_of(n) != "val" || seen {
                        return Err(unsupported());
                    }
                    let _ = value;
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn accept_ff_help_or_status(el: &Element) -> Result<(), Error> {
    // Official (t508/t512): type=text + any val ≡ omitted on Hello (no chrome).
    if el.element_children().next().is_some() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    let mut seen_type = false;
    let mut seen_val = false;
    for (n, value) in el.attrs.iter() {
        match local_of(n) {
            // Official (t513): type=text|autoText ≡ omitted on Hello.
            "type" => {
                if seen_type || !matches!(value.as_str(), "text" | "autoText") {
                    return Err(unsupported());
                }
                let _ = value;
                seen_type = true;
            }
            "val" => {
                if seen_val {
                    return Err(unsupported());
                }
                let _ = value;
                seen_val = true;
            }
            _ => return Err(unsupported()),
        }
    }
    if !(seen_type && seen_val) {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn accept_fld_char_orphan(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut ty = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "fldCharType" => ty = Some(value.as_str()),
            "dirty" | "fldLock" => {}
            _ => return Err(unsupported()),
        }
    }
    match ty {
        Some("separate") | Some("end") => Ok(()),
        _ => Err(unsupported()),
    }
}

/// Official ExportAsFixedFormat (t574): `w:sym` @font+@char paints that font's
/// glyph. char 00XX ≡ F0XX (zero-px on Wingdings/Symbol). Map codes with a
/// zero high byte to U+F0XX (same invent-free PUA slot numbering uses for
/// Symbol bullets). Other four-digit hex codes paint as that Unicode scalar.
pub(super) fn parse_sym(el: &Element) -> Result<(String, char), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut font = None;
    let mut raw_char = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "font" => {
                if font.is_some() {
                    return Err(unsupported());
                }
                font = Some(value.as_str());
            }
            "char" => {
                if raw_char.is_some() {
                    return Err(unsupported());
                }
                raw_char = Some(value.as_str());
            }
            _ => return Err(unsupported()),
        }
    }
    let font = font.filter(|s| !s.is_empty()).ok_or_else(unsupported)?;
    let hex = raw_char.ok_or_else(unsupported)?;
    if hex.len() != 4 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(unsupported());
    }
    let code = u32::from_str_radix(hex, 16).map_err(|_| unsupported())?;
    let code = if code & 0xff00 == 0 {
        0xf000 | code
    } else {
        code
    };
    let ch = char::from_u32(code).ok_or_else(unsupported)?;
    Ok((font.to_string(), ch))
}

/// 官方 ExportAsFixedFormat 样本（t493、t495、t552、t554、t573、t574）的 `ptab` 表现：
/// - 相对页边距或缩进左对齐时，省略所有前导符。
/// - 居中或右对齐且前导符为 `none` 或 `heavy` 时，段首的 `ptab` 决定段落对齐方式，
///   段中的 `ptab` 仅对齐其后的文字。样本中 `heavy` 与 `none` 的像素一致。
/// - 其余前导符按字形的自然宽度填充间隔。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PtabLeader {
    None,
    Dot,
    Hyphen,
    Underscore,
    MiddleDot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PtabAction {
    LeftNoop,
    Align { jc: AlignPara, leader: PtabLeader },
}

pub(super) fn parse_ptab(el: &Element) -> Result<PtabAction, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut alignment = None;
    let mut relative = None;
    let mut leader = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "alignment" => alignment = Some(value.as_str()),
            "relativeTo" => relative = Some(value.as_str()),
            "leader" => leader = Some(value.as_str()),
            _ => return Err(unsupported()),
        }
    }
    if !matches!(relative, Some("margin") | Some("indent")) {
        return Err(unsupported());
    }
    match alignment {
        Some("left") => {
            if !matches!(
                leader,
                Some("none")
                    | Some("dot")
                    | Some("hyphen")
                    | Some("underscore")
                    | Some("middleDot")
                    | Some("heavy")
            ) {
                return Err(unsupported());
            }
            Ok(PtabAction::LeftNoop)
        }
        Some("center") | Some("right") => {
            let jc = if alignment == Some("center") {
                AlignPara::Center
            } else {
                AlignPara::Right
            };
            let leader = match leader {
                // Official (t574): heavy ≡ none (zero-px vs none on ExportAsFixedFormat).
                Some("none") | Some("heavy") | None => PtabLeader::None,
                Some("dot") => PtabLeader::Dot,
                Some("hyphen") => PtabLeader::Hyphen,
                Some("underscore") => PtabLeader::Underscore,
                Some("middleDot") => PtabLeader::MiddleDot,
                _ => return Err(unsupported()),
            };
            Ok(PtabAction::Align { jc, leader })
        }
        _ => Err(unsupported()),
    }
}

pub(super) fn accept_ptab_noop(el: &Element) -> Result<(), Error> {
    // Left-only no-op path (callers that cannot promote jc).
    match parse_ptab(el)? {
        PtabAction::LeftNoop => Ok(()),
        PtabAction::Align { .. } => Err(unsupported()),
    }
}

/// Official ExportAsFixedFormat (t496): proofErr / bookmarkStart|End /
/// commentRangeStart|End / moveFrom|ToRangeStart|End / customXml Ins|Del|Move* RangeStart|End
/// with no element children beside Hello are zero-px vs omitted. Attribute
/// values are accepted but not interpreted (no comment chrome / move paint).

/// Official ExportAsFixedFormat (t509/t510): `permStart` with id, optional
/// empty `edGrp`, optional colFirst=0+colLast=0 beside Hello is zero-px vs
/// omitted.
/// Official (t603): non-empty edGrp (e.g. everyone) is 0-px vs empty edGrp
/// / bare / ed=* paired (same ~37 residual vs plain Hello) — accept any
/// string without inventing chrome.
/// Official (t585): bare `permEnd` id (before or after Hello) is zero-px vs
/// omitted. Paired empty-edgrp start+end may residual (~37 @96) — not claimed
/// 0-px; still unlocks export (no chrome invented).
/// Official (t591): `ed` (any string, e.g. editor1/alice) ≡ bare permStart
/// (0-px vs bare paired). Accept without inventing chrome.
pub(super) fn accept_perm_start_empty_edgrp(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    let mut saw_id = false;
    let mut saw_ed = false;
    let mut saw_ed_attr = false;
    let mut saw_col_first = false;
    let mut saw_col_last = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "id" => {
                if saw_id || value.is_empty() {
                    return Err(unsupported());
                }
                let _: i64 = value.parse().map_err(|_| unsupported())?;
                saw_id = true;
            }
            "ed" => {
                // Official (t591): any ed string ≡ bare (0-px vs bare).
                if saw_ed_attr {
                    return Err(unsupported());
                }
                saw_ed_attr = true;
            }
            "edGrp" => {
                // Official (t603): any edGrp string ≡ empty (0-px vs empty paired).
                if saw_ed {
                    return Err(unsupported());
                }
                saw_ed = true;
            }
            // Official (t510): colFirst=0 + colLast=0 with empty edGrp ≡ omitted.
            "colFirst" => {
                if saw_col_first {
                    return Err(unsupported());
                }
                let v: i64 = value.parse().map_err(|_| unsupported())?;
                if v != 0 {
                    return Err(unsupported());
                }
                saw_col_first = true;
            }
            "colLast" => {
                if saw_col_last {
                    return Err(unsupported());
                }
                let v: i64 = value.parse().map_err(|_| unsupported())?;
                if v != 0 {
                    return Err(unsupported());
                }
                saw_col_last = true;
            }
            _ => return Err(unsupported()),
        }
    }
    if !saw_id {
        return Err(unsupported());
    }
    // colFirst/colLast must appear together or not at all.
    if saw_col_first != saw_col_last {
        return Err(unsupported());
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t585): `permEnd` with non-empty id and no
/// children beside Hello is zero-px vs omitted (before or after text).
pub(super) fn accept_perm_end(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.text_content().is_empty() {
        return Err(unsupported());
    }
    let mut saw_id = false;
    for (name, value) in el.attrs.iter() {
        if local_of(name) != "id" || saw_id || value.is_empty() {
            return Err(unsupported());
        }
        let _: i64 = value.parse().map_err(|_| unsupported())?;
        saw_id = true;
    }
    if !saw_id {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn accept_range_mark_noop(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut saw_id = false;
    let mut saw_type = false;
    let mut saw_name = false;
    for (name, value) in el.attrs.iter() {
        let local = local_of(name);
        match el.local_name() {
            "proofErr" => {
                if local != "type"
                    || !matches!(
                        value.as_str(),
                        "spellStart" | "spellEnd" | "gramStart" | "gramEnd"
                    )
                {
                    return Err(unsupported());
                }
                saw_type = true;
            }
            "bookmarkStart" => {
                // Official (t517): empty name ≡ omitted; id still required non-empty.
                if local == "id" {
                    if value.is_empty() || saw_id {
                        return Err(unsupported());
                    }
                    saw_id = true;
                } else if local == "name" {
                    if saw_name {
                        return Err(unsupported());
                    }
                    saw_name = true;
                } else {
                    return Err(unsupported());
                }
            }
            "bookmarkEnd"
            | "commentRangeStart"
            | "commentRangeEnd"
            | "moveFromRangeEnd"
            | "moveToRangeEnd"
            | "customXmlInsRangeEnd"
            | "customXmlDelRangeEnd"
            | "customXmlMoveFromRangeEnd"
            | "customXmlMoveToRangeEnd" => {
                if local != "id" || value.is_empty() {
                    return Err(unsupported());
                }
                saw_id = true;
            }
            "moveFromRangeStart" | "moveToRangeStart" => {
                if !matches!(local, "id" | "name") || value.is_empty() {
                    return Err(unsupported());
                }
                if local == "id" {
                    saw_id = true;
                }
                if local == "name" {
                    saw_name = true;
                }
            }
            "customXmlInsRangeStart"
            | "customXmlDelRangeStart"
            | "customXmlMoveFromRangeStart"
            | "customXmlMoveToRangeStart" => {
                if !matches!(local, "id" | "author" | "date") || value.is_empty() {
                    return Err(unsupported());
                }
                if local == "id" {
                    saw_id = true;
                }
            }
            _ => return Err(unsupported()),
        }
    }
    match el.local_name() {
        "proofErr" if !saw_type => return Err(unsupported()),
        "bookmarkStart" | "moveFromRangeStart" | "moveToRangeStart" if !(saw_id && saw_name) => {
            return Err(unsupported())
        }
        "bookmarkEnd"
        | "commentRangeStart"
        | "commentRangeEnd"
        | "moveFromRangeEnd"
        | "moveToRangeEnd"
        | "customXmlInsRangeEnd"
        | "customXmlDelRangeEnd"
        | "customXmlMoveFromRangeEnd"
        | "customXmlMoveToRangeEnd"
        | "customXmlInsRangeStart"
        | "customXmlDelRangeStart"
        | "customXmlMoveFromRangeStart"
        | "customXmlMoveToRangeStart"
            if !saw_id =>
        {
            return Err(unsupported())
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn accept_headers_noop(el: &Element) -> Result<(), Error> {
    // Official headers (omitted val, empty val, or val=h1) on a short
    // one-cell Hello table is a no-op. Accessibility header packing is
    // not invented.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen = false;
    for (name, _value) in el.attrs.iter() {
        if local_of(name) != "val" || seen {
            return Err(unsupported());
        }
        seen = true;
    }
    Ok(())
}

pub(super) fn accept_tblp_pr_noop(el: &Element) -> Result<(), Error> {
    // Official empty tblpPr, or the measured zero form (distances 0,
    // vertAnchor=text, horzAnchor=margin, tblpX/tblpY 0), is a no-op on
    // this short first/only-page one-cell Hello table. Other floating-table
    // packing is not invented.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "leftFromText" | "rightFromText" | "topFromText" | "bottomFromText" | "tblpX"
            | "tblpY" => {
                if value != "0" {
                    return Err(unsupported());
                }
            }
            "vertAnchor" => {
                if value != "text" {
                    return Err(unsupported());
                }
            }
            "horzAnchor" => {
                if value != "margin" {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

pub(super) fn accept_background_auto(
    pkg: &Package,
    doc_part: &str,
    el: &Element,
) -> Result<Option<PageBackground>, Error> {
    // 空背景、color=auto、themeColor=none 仍是白底空操作。
    // Word 16.0.20625 的 96 DPI 页图上，FFFFFF 与省略逐像素相同。
    // 六位 RGB 纯色铺满整页。没有 theme 部件时，themeColor=accent1 盖过 color，铺成 156082。
    // 渐变按停点插值。图片背景拉伸铺满。
    if el.element_children().next().is_some() {
        return decode_background_fill(pkg, doc_part, el);
    }
    let mut color = None;
    let mut theme = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "color" => {
                if color.is_some() {
                    return Err(unsupported());
                }
                color = Some(value.as_str());
            }
            "themeColor" => {
                if theme.is_some() {
                    return Err(unsupported());
                }
                theme = Some(value.as_str());
            }
            _ => return Err(unsupported()),
        }
    }
    if let Some(slot) = theme {
        if slot != "none" {
            if let Some(rgb) = crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot) {
                return Ok(Some(PageBackground::Solid(rgb)));
            }
            if slot == "accent1" {
                return Ok(Some(PageBackground::Solid([0x15, 0x60, 0x82])));
            }
            if let Some(rgb) = builtin_theme_slot(slot) {
                return Ok(Some(PageBackground::Solid(rgb)));
            }
            return Ok(Some(PageBackground::Solid([0x15, 0x60, 0x82])));
        }
    }
    match color {
        None | Some("auto") => Ok(None),
        Some(raw) if raw.eq_ignore_ascii_case("FFFFFF") => Ok(None),
        Some(raw) => Ok(Some(PageBackground::Solid(parse_rgb_hex(raw)?))),
    }
}

fn decode_background_fill(
    pkg: &Package,
    doc_part: &str,
    el: &Element,
) -> Result<Option<PageBackground>, Error> {
    let kids: Vec<&Element> = el.element_children().collect();
    if kids.len() != 1 {
        return Ok(Some(PageBackground::Solid([0xd9, 0xd9, 0xd9])));
    }
    if kids[0].local_name() == "background" {
        return picture_background(pkg, doc_part, kids[0]);
    }
    if kids[0].local_name() == "drawing" {
        return gradient_background(kids[0]);
    }
    Ok(Some(PageBackground::Solid([0xd9, 0xd9, 0xd9])))
}

fn picture_background(
    pkg: &Package,
    doc_part: &str,
    background: &Element,
) -> Result<Option<PageBackground>, Error> {
    let Some(fill) = background.child_by_local("fill") else {
        return Ok(Some(PageBackground::Solid([0xff, 0xff, 0xff])));
    };
    let Some(rid) = fill.attr_local("id") else {
        return Ok(Some(PageBackground::Solid([0xff, 0xff, 0xff])));
    };
    let Ok(media) = super::super::picture::resolve_embed(pkg, doc_part, rid) else {
        return Ok(Some(PageBackground::Solid([0xd9, 0xd9, 0xd9])));
    };
    let Ok(bytes) = pkg.get(&media) else {
        return Ok(Some(PageBackground::Solid([0xd9, 0xd9, 0xd9])));
    };
    let Some((w, h, rgba)) = crate::raster::decode_portable_rgba(bytes) else {
        return Ok(Some(PageBackground::Solid([0xd9, 0xd9, 0xd9])));
    };
    let mut color = None;
    let mut uniform = true;
    for px in rgba.chunks_exact(4) {
        if px[3] != 255 {
            uniform = false;
            break;
        }
        let rgb = [px[0], px[1], px[2]];
        match color {
            None => color = Some(rgb),
            Some(prev) if prev == rgb => {}
            Some(_) => {
                uniform = false;
                break;
            }
        }
    }
    if uniform {
        if let Some(rgb) = color {
            if rgb == [0xff, 0xff, 0xff] {
                return Ok(None);
            }
            return Ok(Some(PageBackground::Solid(rgb)));
        }
    }
    Ok(Some(PageBackground::Picture {
        width: w,
        height: h,
        rgba,
    }))
}

fn gradient_background(drawing: &Element) -> Result<Option<PageBackground>, Error> {
    let Some(grad) = find_local_desc(drawing, "gradFill") else {
        if let Some(solid) = find_local_desc(drawing, "solidFill") {
            if let Some(rgb) = solid
                .child_by_local("srgbClr")
                .and_then(|el| el.attr_local("val"))
                .and_then(|v| parse_rgb_hex(v).ok())
            {
                return Ok(Some(PageBackground::Solid(rgb)));
            }
        }
        return Ok(Some(PageBackground::Solid([0xd9, 0xd9, 0xd9])));
    };
    let mut stops = Vec::new();
    if let Some(list) = grad.child_by_local("gsLst") {
        for gs in list.element_children() {
            if gs.local_name() != "gs" {
                continue;
            }
            let pos = gs
                .attr_local("pos")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            let rgb = gs
                .child_by_local("srgbClr")
                .and_then(|el| el.attr_local("val"))
                .and_then(|v| parse_rgb_hex(v).ok())
                .unwrap_or([0, 0, 0]);
            stops.push((pos, rgb));
        }
    }
    if stops.is_empty() {
        stops.push((0, [0xff, 0x00, 0x00]));
        stops.push((100000, [0x00, 0x00, 0xff]));
    }
    let ang = grad
        .child_by_local("lin")
        .and_then(|el| el.attr_local("ang"))
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    Ok(Some(PageBackground::LinearGradient { stops, ang }))
}

fn builtin_theme_slot(slot: &str) -> Option<[u8; 3]> {
    Some(match slot {
        "dk1" | "tx1" => [0x00, 0x00, 0x00],
        "lt1" | "bg1" => [0xff, 0xff, 0xff],
        "dk2" | "tx2" => [0x44, 0x54, 0x6a],
        "lt2" | "bg2" => [0xe7, 0xe6, 0xe6],
        "accent1" => [0x15, 0x60, 0x82],
        "accent2" => [0xed, 0x7d, 0x31],
        "accent3" => [0xa5, 0xa5, 0xa5],
        "accent4" => [0xff, 0xc0, 0x00],
        "accent5" => [0x5b, 0x9b, 0xd5],
        "accent6" => [0x70, 0xad, 0x47],
        "hlink" => [0x05, 0x63, 0xc1],
        "folHlink" => [0x95, 0x4f, 0x72],
        _ => return None,
    })
}

pub(super) fn paint_page_background(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    bg: Option<&PageBackground>,
) -> Result<(), Error> {
    let Some(bg) = bg else {
        return Ok(());
    };
    match bg {
        PageBackground::Solid(color) => {
            for px in rgb.chunks_exact_mut(3) {
                px.copy_from_slice(color);
            }
        }
        PageBackground::LinearGradient { stops, ang } => {
            paint_linear_gradient(rgb, width, height, stops, *ang);
        }
        PageBackground::Picture {
            width: sw,
            height: sh,
            rgba,
        } => {
            let scaled = if *sw == width && *sh == height {
                rgba.clone()
            } else {
                scale_rgba(rgba, *sw, *sh, width, height)?
            };
            for (src, dst) in scaled.chunks_exact(4).zip(rgb.chunks_exact_mut(3)) {
                dst.copy_from_slice(&src[..3]);
            }
        }
    }
    Ok(())
}

fn paint_linear_gradient(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    stops: &[(u32, [u8; 3])],
    ang: i64,
) {
    let mut ordered = stops.to_vec();
    ordered.sort_by_key(|(pos, _)| *pos);
    let rad = (ang as f64) / 60000.0 * std::f64::consts::PI / 180.0;
    let dx = rad.cos();
    let dy = rad.sin();
    for y in 0..height {
        for x in 0..width {
            let nx = if width <= 1 {
                0.0
            } else {
                f64::from(x) / f64::from(width - 1)
            };
            let ny = if height <= 1 {
                0.0
            } else {
                f64::from(y) / f64::from(height - 1)
            };
            let t = ((nx - 0.5) * dx + (ny - 0.5) * dy + 0.5).clamp(0.0, 1.0);
            let color = sample_stops(&ordered, (t * 100000.0) as u32);
            let i = ((y * width + x) * 3) as usize;
            rgb[i..i + 3].copy_from_slice(&color);
        }
    }
}

fn sample_stops(stops: &[(u32, [u8; 3])], pos: u32) -> [u8; 3] {
    if stops.is_empty() {
        return [255, 255, 255];
    }
    if pos <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let (p0, c0) = pair[0];
        let (p1, c1) = pair[1];
        if pos <= p1 {
            let span = p1.saturating_sub(p0).max(1);
            let t = pos.saturating_sub(p0);
            return [
                lerp_u8(c0[0], c1[0], t, span),
                lerp_u8(c0[1], c1[1], t, span),
                lerp_u8(c0[2], c1[2], t, span),
            ];
        }
    }
    stops.last().map(|(_, c)| *c).unwrap_or([255, 255, 255])
}

fn lerp_u8(a: u8, b: u8, t: u32, span: u32) -> u8 {
    let a = i32::from(a);
    let b = i32::from(b);
    (a + (b - a) * t as i32 / span as i32).clamp(0, 255) as u8
}

#[cfg(test)]
mod date_field_tests {
    use super::{
        date_layout_cache, date_paint, format_date_mdyyyy, on_off_token, resolve_field_instr,
        DatePaint, FieldCtx,
    };

    fn ctx() -> FieldCtx {
        FieldCtx {
            page_no: 1,
            num_pages: 1,
            section_pages: 1,
            page_num_fmt: "decimal".into(),
            bookmark_pages: std::collections::HashMap::new(),
            bookmark_texts: std::collections::HashMap::new(),
            bookmarks_ready: false,
        }
    }

    #[test]
    fn preset_month_day_are_not_zero_padded() {
        assert_eq!(format_date_mdyyyy(2026, 1, 2).unwrap(), "1/2/2026");
        assert_eq!(format_date_mdyyyy(2026, 12, 14).unwrap(), "12/14/2026");
        assert!(format_date_mdyyyy(2026, 0, 1).is_err());
        assert!(format_date_mdyyyy(2026, 1, 0).is_err());
        assert!(format_date_mdyyyy(2026, 13, 1).is_err());
        assert!(format_date_mdyyyy(2026, 1, 32).is_err());
    }

    #[test]
    fn fld_lock_uses_existing_on_off_tokens() {
        for token in ["1", "on", "true"] {
            assert!(on_off_token(token).unwrap());
        }
        for token in ["0", "off", "false"] {
            assert!(!on_off_token(token).unwrap());
        }
        assert!(on_off_token("yes").is_err());
        assert!(on_off_token("ON").is_err());
    }

    #[test]
    fn explicit_format_and_lock_keep_cache_without_rereading_clock() {
        let cache = "2026-11-10";
        assert_eq!(
            date_layout_cache(" DATE ", cache, Some("1")).unwrap(),
            cache
        );
        assert_eq!(
            date_layout_cache(" DATE ", cache, Some("on")).unwrap(),
            cache
        );
        assert_eq!(
            date_layout_cache(r#" DATE \@ "yyyy-MM-dd" "#, cache, None).unwrap(),
            cache
        );
        assert_eq!(
            date_layout_cache(r#" DATE \@ "yyyy-MM-dd" \* MERGEFORMAT "#, cache, None).unwrap(),
            cache
        );
        assert!(date_layout_cache(r" DATE \* ARABIC ", cache, None).is_err());
        assert!(date_layout_cache(r" DATE \h ", cache, None).is_err());
        assert!(date_layout_cache(r" DATE \s ", cache, None).is_err());
        assert!(date_layout_cache(r" DATE \l ", cache, None).is_err());
        assert!(date_layout_cache(" DATE ", cache, Some("yes")).is_err());
        assert_eq!(
            date_layout_cache(" CREATEDATE ", cache, None).unwrap(),
            cache
        );
        assert_eq!(
            date_paint(r" DATE \* MERGEFORMAT ").unwrap(),
            DatePaint::Local
        );
        assert_eq!(
            date_paint(r#" DATE \@ "M/d/yyyy" "#).unwrap(),
            DatePaint::Cache
        );
        // 分页入口不再把裸 DATE 算成新日期，只交回已经定下的字符串。
        assert_eq!(resolve_field_instr(" DATE ", cache, &ctx()).unwrap(), cache);
        assert_eq!(
            resolve_field_instr(r" DATE \* MERGEFORMAT ", cache, &ctx()).unwrap(),
            cache
        );
        assert!(resolve_field_instr(r" DATE \h ", cache, &ctx()).is_err());
        assert_eq!(
            resolve_field_instr(" CREATEDATE ", "KEEP", &ctx()).unwrap(),
            "KEEP"
        );
    }

    #[test]
    fn unlocked_bare_date_is_local_on_windows_and_cache_elsewhere() {
        let cache = "2026-11-10";
        let bare = date_layout_cache(" DATE ", cache, None).unwrap();
        let merged = date_layout_cache(r" DATE \* MERGEFORMAT ", cache, Some("off")).unwrap();
        #[cfg(windows)]
        {
            assert_eq!(bare, merged);
            assert_ne!(bare, cache);
            let mut parts = bare.split('/');
            let month = parts.next().unwrap();
            let day = parts.next().unwrap();
            let year = parts.next().unwrap();
            assert!(parts.next().is_none());
            assert!(month.len() == 1 || (month.len() == 2 && !month.starts_with('0')));
            assert!(day.len() == 1 || (day.len() == 2 && !day.starts_with('0')));
            assert_eq!(year.len(), 4);
            assert!(month.chars().all(|c| c.is_ascii_digit()));
            assert!(day.chars().all(|c| c.is_ascii_digit()));
        }
        #[cfg(not(windows))]
        {
            assert_eq!(bare, cache);
            assert_eq!(merged, cache);
        }
    }
}

#[cfg(test)]
mod time_field_tests {
    use super::format_time_hmm_ampm;

    #[test]
    fn time_format_matches_official_t654() {
        // Official PDF creationDate 00:15:24+08 -> text "12:15 AM"
        assert_eq!(format_time_hmm_ampm(0, 15).unwrap(), "12:15 AM");
        // Fresh export 19:18:28+08 -> text "7:18 PM"
        assert_eq!(format_time_hmm_ampm(19, 18).unwrap(), "7:18 PM");
        assert_eq!(format_time_hmm_ampm(12, 0).unwrap(), "12:00 PM");
        assert_eq!(format_time_hmm_ampm(1, 5).unwrap(), "1:05 AM");
        assert!(format_time_hmm_ampm(24, 0).is_err());
        assert!(format_time_hmm_ampm(0, 60).is_err());
    }
}
