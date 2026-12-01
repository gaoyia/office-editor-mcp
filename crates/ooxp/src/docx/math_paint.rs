//! 把已解析的 OMML `MathNode` 排成可画的盒子。只覆盖稳定子集；其余报 NI。

use crate::error::{Error, ErrorKind};
use crate::render_dpi::RenderDpi;
use crate::xlsx::Face;

use super::math_expr::{BarPos, FracType, MathNode};

const LINE_NUM: u64 = 550_000;
const LINE_DEN: u64 = 2048;
const DEFAULT_SZ: u32 = 22;
const BAR_THICK_TWIP: i64 = 15;
const BAR_GAP_TWIP: i64 = 40;
const BAR_PAD_TWIP: i64 = 60;
const FRAC_SLASH: &str = "\u{2044}";
const SKW_OVERLAP_TWIP: i64 = 15;
const SCRIPT_GAP_TWIP: i64 = 20;
const RAD_PAD_TWIP: i64 = 40;

#[derive(Clone)]
pub(crate) struct MathGlyph {
    pub text: String,
    pub sz: u32,
    pub italic: bool,
    pub font: String,
    pub color: [u8; 3],
    pub left_twip: i64,
    pub top_twip: i64,
}

#[derive(Clone)]
pub(crate) struct MathRule {
    pub left_twip: i64,
    pub top_twip: i64,
    pub width_twip: i64,
    pub thickness_twip: i64,
    pub color: [u8; 3],
}

#[derive(Clone)]
pub(crate) struct MathLayout {
    pub width_twip: i64,
    pub height_twip: i64,
    pub ascent_twip: i64,
    pub glyphs: Vec<MathGlyph>,
    pub rules: Vec<MathRule>,
}

#[derive(Clone)]
pub(crate) struct MathBlit {
    pub left_twip: i64,
    pub top_twip: i64,
    pub layout: MathLayout,
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::PageImageUnsupported, "id")
}

fn line_advance_twip(sz: u32) -> Result<i64, Error> {
    let n = if sz == DEFAULT_SZ {
        LINE_NUM / LINE_DEN
    } else {
        u64::from(sz).saturating_mul(25_000) / LINE_DEN
    };
    i64::try_from(n).map_err(|_| unsupported())
}

fn text_ascent(sz: u32) -> Result<i64, Error> {
    let adv = line_advance_twip(sz)?;
    Ok((adv * 4) / 5)
}

fn script_sz(sz: u32) -> u32 {
    (sz * 2 / 3).max(8)
}

fn math_italic(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ('\u{0391}'..='\u{03C9}').contains(&ch)
}

fn font_name() -> &'static str {
    "Cambria Math"
}

fn open_face(sz: u32, dpi: RenderDpi, italic: bool) -> Result<Face, Error> {
    let pt = (sz as f32) / 2.0;
    let px = dpi.pt_to_px_font(f64::from(pt)) as f32;
    for name in ["Cambria Math", "Cambria", "Calibri"] {
        if let Some(face) = Face::open_cell(px, false, italic, name) {
            return Ok(face);
        }
        if let Some(face) = Face::open_named(px, false, name) {
            return Ok(face);
        }
    }
    Err(unsupported())
}

fn typo_width_twip(text: &str, sz: u32, dpi: RenderDpi, italic: bool) -> Result<i64, Error> {
    if text.is_empty() {
        return Ok(0);
    }
    let face = open_face(sz, dpi, italic)?;
    let px = face.typo_width(text);
    Ok((px * 1440.0 / f64::from(dpi.get())).round() as i64)
}

fn empty_box() -> MathLayout {
    MathLayout {
        width_twip: 0,
        height_twip: 0,
        ascent_twip: 0,
        glyphs: Vec::new(),
        rules: Vec::new(),
    }
}

fn shift(mut layout: MathLayout, dx: i64, dy: i64) -> MathLayout {
    for g in &mut layout.glyphs {
        g.left_twip = g.left_twip.saturating_add(dx);
        g.top_twip = g.top_twip.saturating_add(dy);
    }
    for r in &mut layout.rules {
        r.left_twip = r.left_twip.saturating_add(dx);
        r.top_twip = r.top_twip.saturating_add(dy);
    }
    layout
}

fn hbox(parts: Vec<MathLayout>, gap: i64) -> Result<MathLayout, Error> {
    if parts.is_empty() {
        return Ok(empty_box());
    }
    let mut ascent = 0i64;
    let mut descent = 0i64;
    for p in &parts {
        ascent = ascent.max(p.ascent_twip);
        descent = descent.max(p.height_twip.saturating_sub(p.ascent_twip));
    }
    let mut width = 0i64;
    let mut glyphs = Vec::new();
    let mut rules = Vec::new();
    for (i, p) in parts.into_iter().enumerate() {
        if i > 0 {
            width = width.saturating_add(gap);
        }
        let dy = ascent.saturating_sub(p.ascent_twip);
        let shifted = shift(p, width, dy);
        width = width.saturating_add(shifted.width_twip);
        glyphs.extend(shifted.glyphs);
        rules.extend(shifted.rules);
    }
    Ok(MathLayout {
        width_twip: width.max(0),
        height_twip: ascent.saturating_add(descent).max(1),
        ascent_twip: ascent,
        glyphs,
        rules,
    })
}

fn layout_text_run(text: &str, sz: u32, dpi: RenderDpi) -> Result<MathLayout, Error> {
    if text.is_empty() {
        return Ok(empty_box());
    }
    let adv = line_advance_twip(sz)?;
    let ascent = text_ascent(sz)?;
    let mut x = 0i64;
    let mut glyphs = Vec::new();
    let mut buf = String::new();
    let mut italic = false;
    let flush = |buf: &mut String,
                 italic: bool,
                 x: &mut i64,
                 glyphs: &mut Vec<MathGlyph>,
                 sz: u32,
                 dpi: RenderDpi|
     -> Result<(), Error> {
        if buf.is_empty() {
            return Ok(());
        }
        let w = typo_width_twip(buf, sz, dpi, italic)?;
        glyphs.push(MathGlyph {
            text: std::mem::take(buf),
            sz,
            italic,
            font: font_name().into(),
            color: [0, 0, 0],
            left_twip: *x,
            top_twip: 0,
        });
        *x = x.saturating_add(w);
        Ok(())
    };
    for ch in text.chars() {
        let it = math_italic(ch);
        if !buf.is_empty() && it != italic {
            flush(&mut buf, italic, &mut x, &mut glyphs, sz, dpi)?;
        }
        italic = it;
        buf.push(ch);
    }
    flush(&mut buf, italic, &mut x, &mut glyphs, sz, dpi)?;
    Ok(MathLayout {
        width_twip: x.max(0),
        height_twip: adv.max(1),
        ascent_twip: ascent,
        glyphs,
        rules: Vec::new(),
    })
}

pub(crate) fn layout_math(
    nodes: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    layout_seq(nodes, sz, display, dpi)
}

fn layout_seq(
    nodes: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    if nodes.is_empty() {
        return Ok(empty_box());
    }
    let mut parts = Vec::with_capacity(nodes.len());
    for n in nodes {
        parts.push(layout_node(n, sz, display, dpi)?);
    }
    hbox(parts, 0)
}

fn layout_node(
    node: &MathNode,
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    match node {
        MathNode::Text { text, brk } => {
            if *brk {
                return Err(unsupported());
            }
            layout_text_run(text, sz, dpi)
        }
        MathNode::Frac {
            frac_type,
            num,
            den,
        } => layout_frac(*frac_type, num, den, sz, display, dpi),
        MathNode::Rad { deg_hide, deg, e } => layout_rad(*deg_hide, deg, e, sz, display, dpi),
        MathNode::SSub { e, sub } => layout_scripts(e, Some(sub), None, sz, display, dpi),
        MathNode::SSup { e, sup } => layout_scripts(e, None, Some(sup), sz, display, dpi),
        MathNode::SSubSup { e, sub, sup } => {
            layout_scripts(e, Some(sub), Some(sup), sz, display, dpi)
        }
        MathNode::Nary { chr, sub, sup, e } => {
            layout_nary(chr.as_deref(), sub, sup, e, sz, display, dpi)
        }
        MathNode::Delim { args } => layout_delim(args, sz, display, dpi),
        MathNode::Func { f_name, e } => {
            let name = layout_seq(f_name, sz, display, dpi)?;
            let body = layout_seq(e, sz, display, dpi)?;
            hbox(vec![name, body], SCRIPT_GAP_TWIP)
        }
        MathNode::Mat { rows } => layout_mat(rows, sz, display, dpi),
        MathNode::Acc { chr, e } => layout_acc(chr.as_deref(), e, sz, display, dpi),
        MathNode::Bar { pos, e } => layout_bar(*pos, e, sz, display, dpi),
        MathNode::LimLow { e, lim } => layout_lim(e, lim, false, sz, display, dpi),
        MathNode::LimUpp { e, lim } => layout_lim(e, lim, true, sz, display, dpi),
        MathNode::EqArr { rows } => layout_eq_arr(rows, sz, display, dpi),
        MathNode::SPre { e, sub, sup } => layout_s_pre(e, sub, sup, sz, display, dpi),
        MathNode::Phant { .. } | MathNode::BorderBox { .. } | MathNode::Other { .. } => {
            Err(unsupported())
        }
    }
}

/// Official Word 16 ExportAsFixedFormat of display `m:bar` (base "a")
/// keeps the base at the same place as unaccented math italic "a".
/// Omitted `m:pos` matches explicit `pos=bot`: a 1px-class rule under
/// the baseline with a small gap, slightly wider than the typo box.
/// Explicit `pos=top` is an overbar of the same width, with a small gap
/// above the letter ink. Do not invent overbar as the default.
const ACC_BAR_THICK_TWIP: i64 = 15;
const ACC_BAR_PAD_TWIP: i64 = 15;
const ACC_BAR_GAP_TWIP: i64 = 30;

fn layout_bar(
    pos: Option<BarPos>,
    e: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let base = layout_seq(e, sz, display, dpi)?;
    let pos = pos.unwrap_or(BarPos::Bot);
    let pad = ACC_BAR_PAD_TWIP;
    let thick = ACC_BAR_THICK_TWIP.max(1);
    let gap = ACC_BAR_GAP_TWIP;
    let bar_w = base.width_twip.saturating_add(pad.saturating_mul(2)).max(1);
    let mut laid = shift(base, pad, 0);
    match pos {
        BarPos::Bot => {
            let bar_y = laid.ascent_twip.saturating_add(gap);
            laid.rules.push(MathRule {
                left_twip: 0,
                top_twip: bar_y,
                width_twip: bar_w,
                thickness_twip: thick,
                color: [0, 0, 0],
            });
            laid.width_twip = bar_w;
            laid.height_twip = laid.height_twip.max(bar_y.saturating_add(thick)).max(1);
            Ok(laid)
        }
        BarPos::Top => {
            // Official overbar sits in the typo leading just above the
            // letter ink, with the base unmoved. Paint the rule at the
            // typo top rather than inventing extra space above the cell.
            laid.rules.push(MathRule {
                left_twip: 0,
                top_twip: 0,
                width_twip: bar_w,
                thickness_twip: thick,
                color: [0, 0, 0],
            });
            laid.width_twip = bar_w;
            Ok(laid)
        }
    }
}

/// Official Word 16 ExportAsFixedFormat of display `m:acc` (base "a")
/// keeps the base at the same place as unaccented math italic "a" and
/// paints a circumflex just above it. The default (omitted `m:chr`) is
/// combining circumflex U+0302; an explicit `m:chr` uses that character
/// at the same size. Official PDF text places a combining mark's origin
/// at the right edge of the whole base, so font bearings cover the
/// letter. Spacing accents (nonzero advance, such as U+02C6 or U+005E)
/// are centered on the base typo box. Do not invent a stretched wide
/// accent variant: official does stretch a hat over a multi-letter
/// base, but this layout keeps the unstretched glyph.
const DEFAULT_ACC_CHR: &str = "\u{0302}";

/// Official Word 16 ExportAsFixedFormat of display `m:limLow` / `m:limUpp`
/// paints a script-size limit, horizontally centered on the typo box of
/// the base. `limLow` keeps the base at the same typo place as unaccented
/// math and places the typo top of the limit at the typo baseline of the
/// base. `limUpp` places the typo baseline of the limit one script typo
/// height above the typo baseline of the base. Do not invent fences.
fn layout_lim(
    e: &[MathNode],
    lim: &[MathNode],
    upper: bool,
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let base = layout_seq(e, sz, display, dpi)?;
    if lim.is_empty() {
        return Ok(base);
    }
    let lim = layout_seq(lim, script_sz(sz), false, dpi)?;
    if lim.height_twip <= 0 && lim.width_twip <= 0 {
        return Ok(base);
    }
    let width = base.width_twip.max(lim.width_twip).max(1);
    let base_x = (width.saturating_sub(base.width_twip) / 2).max(0);
    let lim_x = (width.saturating_sub(lim.width_twip) / 2).max(0);
    let lim_h = lim.height_twip;
    if upper {
        let dy = (lim_h + lim.ascent_twip).saturating_sub(base.ascent_twip);
        let mut laid = shift(base, base_x, dy);
        let s = shift(lim, lim_x, 0);
        laid.glyphs.extend(s.glyphs);
        laid.rules.extend(s.rules);
        laid.width_twip = width;
        laid.ascent_twip = laid.ascent_twip.saturating_add(dy);
        laid.height_twip = laid.height_twip.saturating_add(dy).max(lim_h).max(1);
        Ok(laid)
    } else {
        let mut laid = shift(base, base_x, 0);
        let top = laid.ascent_twip;
        let s = shift(lim, lim_x, top.max(0));
        laid.glyphs.extend(s.glyphs);
        laid.rules.extend(s.rules);
        laid.width_twip = width;
        laid.height_twip = laid.height_twip.max(top.saturating_add(lim_h)).max(1);
        Ok(laid)
    }
}

/// Official Word 16 ExportAsFixedFormat of display `m:eqArr` paints
/// base-size rows stacked typo-box to typo-box, each row horizontally
/// centered on the typo width of the widest row. Do not invent fences
/// or alignment-point (`&`) packing.
fn nodes_have_align_mark(nodes: &[MathNode]) -> bool {
    nodes.iter().any(node_has_align_mark)
}

fn node_has_align_mark(node: &MathNode) -> bool {
    match node {
        MathNode::Text { text, .. } | MathNode::Other { text, .. } => text.contains('&'),
        MathNode::Frac { num, den, .. } => nodes_have_align_mark(num) || nodes_have_align_mark(den),
        MathNode::Rad { deg, e, .. } => nodes_have_align_mark(deg) || nodes_have_align_mark(e),
        MathNode::SSub { e, sub } => nodes_have_align_mark(e) || nodes_have_align_mark(sub),
        MathNode::SSup { e, sup } => nodes_have_align_mark(e) || nodes_have_align_mark(sup),
        MathNode::SSubSup { e, sub, sup }
        | MathNode::SPre { e, sub, sup }
        | MathNode::Nary { e, sub, sup, .. } => {
            nodes_have_align_mark(e) || nodes_have_align_mark(sub) || nodes_have_align_mark(sup)
        }
        MathNode::Delim { args } => args.iter().any(|a| nodes_have_align_mark(a)),
        MathNode::Func { f_name, e } => nodes_have_align_mark(f_name) || nodes_have_align_mark(e),
        MathNode::Mat { rows } => rows
            .iter()
            .any(|r| r.iter().any(|c| nodes_have_align_mark(c))),
        MathNode::Acc { e, .. }
        | MathNode::Bar { e, .. }
        | MathNode::Phant { e, .. }
        | MathNode::BorderBox { e, .. } => nodes_have_align_mark(e),
        MathNode::LimLow { e, lim } | MathNode::LimUpp { e, lim } => {
            nodes_have_align_mark(e) || nodes_have_align_mark(lim)
        }
        MathNode::EqArr { rows } => rows.iter().any(|r| nodes_have_align_mark(r)),
    }
}

fn layout_eq_arr(
    rows: &[Vec<MathNode>],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    if rows.is_empty() || rows.iter().any(|row| row.is_empty()) {
        return Err(unsupported());
    }
    if rows.iter().any(|row| nodes_have_align_mark(row)) {
        return Err(unsupported());
    }
    let mut laid = Vec::with_capacity(rows.len());
    for row in rows {
        laid.push(layout_seq(row, sz, display, dpi)?);
    }
    let width = laid
        .iter()
        .map(|row| row.width_twip)
        .max()
        .unwrap_or(0)
        .max(1);
    let mut glyphs = Vec::new();
    let mut rules = Vec::new();
    let mut y = 0i64;
    let mut first_asc = 0i64;
    for (i, row) in laid.into_iter().enumerate() {
        if i == 0 {
            first_asc = row.ascent_twip;
        }
        let x = (width.saturating_sub(row.width_twip) / 2).max(0);
        let h = row.height_twip.max(1);
        let s = shift(row, x, y);
        glyphs.extend(s.glyphs);
        rules.extend(s.rules);
        y = y.saturating_add(h);
    }
    Ok(MathLayout {
        width_twip: width,
        height_twip: y.max(1),
        ascent_twip: first_asc.min(y.max(1)),
        glyphs,
        rules,
    })
}

/// Official Word 16 ExportAsFixedFormat of display `m:sPre` (base "x",
/// sub "n", sup "2") keeps the base at the same typo place as unaccented
/// math and paints script-size sub/sup in a column immediately left of
/// the base, right-aligned on the typo width of the wider script.
/// Vertical shifts match post-scripts. Do not invent fences.
fn layout_s_pre(
    e: &[MathNode],
    sub: &[MathNode],
    sup: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let base = layout_seq(e, sz, display, dpi)?;
    let ss = script_sz(sz);
    let sub = if sub.is_empty() {
        None
    } else {
        Some(layout_seq(sub, ss, false, dpi)?)
    };
    let sup = if sup.is_empty() {
        None
    } else {
        Some(layout_seq(sup, ss, false, dpi)?)
    };
    if sub.is_none() && sup.is_none() {
        return Ok(base);
    }
    let script_w = sub
        .as_ref()
        .map(|b| b.width_twip)
        .unwrap_or(0)
        .max(sup.as_ref().map(|b| b.width_twip).unwrap_or(0));
    let sup_shift = (base.ascent_twip * 2 / 5).max(line_advance_twip(ss)? / 3);
    let sub_shift =
        (base.height_twip.saturating_sub(base.ascent_twip) * 2 / 5).max(line_advance_twip(ss)? / 4);
    let mut ascent = base.ascent_twip;
    let mut descent = base.height_twip.saturating_sub(base.ascent_twip);
    if let Some(sup) = &sup {
        ascent = ascent.max(sup.ascent_twip.saturating_add(sup_shift));
    }
    if let Some(sub) = &sub {
        descent = descent.max(
            sub.height_twip
                .saturating_sub(sub.ascent_twip)
                .saturating_add(sub_shift),
        );
    }
    let height = ascent.saturating_add(descent).max(1);
    let base_dy = ascent.saturating_sub(base.ascent_twip);
    let base_w = base.width_twip;
    let mut out = shift(base, script_w, base_dy);
    if let Some(sup) = sup {
        let top = ascent
            .saturating_sub(sup.ascent_twip)
            .saturating_sub(sup_shift);
        let x = script_w.saturating_sub(sup.width_twip).max(0);
        let s = shift(sup, x, top.max(0));
        out.glyphs.extend(s.glyphs);
        out.rules.extend(s.rules);
    }
    if let Some(sub) = sub {
        let top = ascent
            .saturating_add(sub_shift)
            .saturating_sub(sub.ascent_twip);
        let x = script_w.saturating_sub(sub.width_twip).max(0);
        let s = shift(sub, x, top.max(0));
        out.glyphs.extend(s.glyphs);
        out.rules.extend(s.rules);
    }
    out.width_twip = script_w.saturating_add(base_w);
    out.height_twip = height;
    out.ascent_twip = ascent;
    Ok(out)
}

fn is_combining_accent(s: &str) -> bool {
    s.chars().next().is_some_and(|c| {
        let u = u32::from(c);
        (0x0300..=0x036F).contains(&u)
            || (0x1AB0..=0x1AFF).contains(&u)
            || (0x1DC0..=0x1DFF).contains(&u)
            || (0x20D0..=0x20FF).contains(&u)
    })
}

fn layout_acc(
    chr: Option<&str>,
    e: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let base = layout_seq(e, sz, display, dpi)?;
    let acc_text = match chr {
        Some(s) if !s.is_empty() => s,
        _ => DEFAULT_ACC_CHR,
    };
    let acc_italic = acc_text.chars().next().is_some_and(math_italic);
    let acc_w = typo_width_twip(acc_text, sz, dpi, acc_italic)?;
    let acc_left = if is_combining_accent(acc_text) || acc_w <= 0 {
        base.width_twip
    } else {
        (base.width_twip.saturating_sub(acc_w) / 2).max(0)
    };
    let mut glyphs = base.glyphs;
    glyphs.push(MathGlyph {
        text: acc_text.to_string(),
        sz,
        italic: acc_italic,
        font: font_name().into(),
        color: [0, 0, 0],
        left_twip: acc_left,
        top_twip: 0,
    });
    let width = base.width_twip.max(acc_left.saturating_add(acc_w.max(0)));
    Ok(MathLayout {
        width_twip: width,
        height_twip: base.height_twip.max(1),
        ascent_twip: base.ascent_twip,
        glyphs,
        rules: base.rules,
    })
}

/// Official Word 16 ExportAsFixedFormat of a display 1×2 `m:m` (cells "1" over "2")
/// paints stacked cell glyphs and no fences. OMML matrices also have no built-in
/// delimiters. Do not invent brackets.
fn layout_mat(
    rows: &[Vec<Vec<MathNode>>],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    if rows.is_empty() || rows.iter().any(|row| row.is_empty()) {
        return Err(unsupported());
    }
    let n_cols = rows[0].len();
    if n_cols == 0 || rows.iter().any(|row| row.len() != n_cols) {
        return Err(unsupported());
    }
    let mut laid: Vec<Vec<MathLayout>> = Vec::with_capacity(rows.len());
    for row in rows {
        let mut cells = Vec::with_capacity(n_cols);
        for cell in row {
            cells.push(layout_seq(cell, sz, display, dpi)?);
        }
        laid.push(cells);
    }
    let mut col_w = vec![0i64; n_cols];
    let mut row_h = vec![0i64; laid.len()];
    let mut row_asc = vec![0i64; laid.len()];
    for (r, row) in laid.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            col_w[c] = col_w[c].max(cell.width_twip);
            row_h[r] = row_h[r].max(cell.height_twip);
            row_asc[r] = row_asc[r].max(cell.ascent_twip);
        }
        row_h[r] = row_h[r].max(1);
    }
    let mut glyphs = Vec::new();
    let mut rules = Vec::new();
    let mut y = 0i64;
    for (r, row) in laid.into_iter().enumerate() {
        let mut x = 0i64;
        for (c, cell) in row.into_iter().enumerate() {
            let dx = (col_w[c].saturating_sub(cell.width_twip) / 2).max(0);
            let dy = row_asc[r].saturating_sub(cell.ascent_twip).max(0);
            let s = shift(cell, x.saturating_add(dx), y.saturating_add(dy));
            glyphs.extend(s.glyphs);
            rules.extend(s.rules);
            x = x.saturating_add(col_w[c]);
        }
        y = y.saturating_add(row_h[r]);
    }
    let width = col_w.iter().copied().fold(0i64, i64::saturating_add).max(1);
    let height = y.max(1);
    let ascent = row_asc.first().copied().unwrap_or(0).min(height);
    Ok(MathLayout {
        width_twip: width,
        height_twip: height,
        ascent_twip: ascent,
        glyphs,
        rules,
    })
}

fn layout_frac(
    frac_type: FracType,
    num: &[MathNode],
    den: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    match frac_type {
        FracType::Bar => layout_frac_bar(num, den, sz, display, dpi),
        FracType::NoBar => layout_frac_nobar(num, den, sz, display, dpi),
        FracType::Lin => layout_frac_lin(num, den, sz, display, dpi),
        FracType::Skw => layout_frac_skw(num, den, sz, display, dpi),
    }
}

fn layout_frac_bar(
    num: &[MathNode],
    den: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let num = layout_seq(num, sz, display, dpi)?;
    let den = layout_seq(den, sz, display, dpi)?;
    let inner = num.width_twip.max(den.width_twip);
    let bar_w = inner.saturating_add(BAR_PAD_TWIP.saturating_mul(2)).max(1);
    let num_x = (bar_w.saturating_sub(num.width_twip) / 2).max(0);
    let den_x = (bar_w.saturating_sub(den.width_twip) / 2).max(0);
    let mut glyphs = Vec::new();
    let mut rules = Vec::new();
    let num_s = shift(num, num_x, 0);
    let bar_y = num_s.height_twip.saturating_add(BAR_GAP_TWIP);
    let den_y = bar_y
        .saturating_add(BAR_THICK_TWIP)
        .saturating_add(BAR_GAP_TWIP);
    let den_s = shift(den, den_x, den_y);
    glyphs.extend(num_s.glyphs);
    rules.extend(num_s.rules);
    rules.push(MathRule {
        left_twip: 0,
        top_twip: bar_y,
        width_twip: bar_w,
        thickness_twip: BAR_THICK_TWIP,
        color: [0, 0, 0],
    });
    glyphs.extend(den_s.glyphs);
    rules.extend(den_s.rules);
    let height = den_y.saturating_add(den_s.height_twip).max(1);
    // 基线略低于分数线，使行内公式的分数线靠近正文中轴。
    let ascent = bar_y.saturating_add(BAR_THICK_TWIP / 2).saturating_add(40);
    Ok(MathLayout {
        width_twip: bar_w,
        height_twip: height,
        ascent_twip: ascent.min(height),
        glyphs,
        rules,
    })
}

/// Official Word 16 ExportAsFixedFormat of display `m:f` `noBar` stacks
/// the num and den like a bar fraction (same typo gaps, centered on the
/// wider typo box) but paints no rule and does not add the bar's side pad.
fn layout_frac_nobar(
    num: &[MathNode],
    den: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let num = layout_seq(num, sz, display, dpi)?;
    let den = layout_seq(den, sz, display, dpi)?;
    let width = num.width_twip.max(den.width_twip).max(1);
    let num_x = (width.saturating_sub(num.width_twip) / 2).max(0);
    let den_x = (width.saturating_sub(den.width_twip) / 2).max(0);
    let mut glyphs = Vec::new();
    let mut rules = Vec::new();
    let num_s = shift(num, num_x, 0);
    let bar_y = num_s.height_twip.saturating_add(BAR_GAP_TWIP);
    let den_y = bar_y
        .saturating_add(BAR_THICK_TWIP)
        .saturating_add(BAR_GAP_TWIP);
    let den_s = shift(den, den_x, den_y);
    glyphs.extend(num_s.glyphs);
    rules.extend(num_s.rules);
    glyphs.extend(den_s.glyphs);
    rules.extend(den_s.rules);
    let height = den_y.saturating_add(den_s.height_twip).max(1);
    let ascent = bar_y.saturating_add(BAR_THICK_TWIP / 2).saturating_add(40);
    Ok(MathLayout {
        width_twip: width,
        height_twip: height,
        ascent_twip: ascent.min(height),
        glyphs,
        rules,
    })
}

/// Official Word 16 ExportAsFixedFormat of display `m:f` `lin` places
/// num, fraction slash U+2044, and den on the same typo baseline.
fn layout_frac_lin(
    num: &[MathNode],
    den: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let num = layout_seq(num, sz, display, dpi)?;
    let slash = layout_text_run(FRAC_SLASH, sz, dpi)?;
    let den = layout_seq(den, sz, display, dpi)?;
    hbox(vec![num, slash, den], 0)
}

/// Official Word 16 ExportAsFixedFormat of display `m:f` `skw` uses the
/// same fraction slash, raises the num and lowers the den by ascent*2/5,
/// and overlaps each side of the slash by a small typo pad. Do not invent
/// width-dependent slash placement or custom fences.
fn layout_frac_skw(
    num: &[MathNode],
    den: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let num = layout_seq(num, sz, display, dpi)?;
    let slash = layout_text_run(FRAC_SLASH, sz, dpi)?;
    let den = layout_seq(den, sz, display, dpi)?;
    let shift_y = (num.ascent_twip * 2 / 5).max(1);
    let overlap = SKW_OVERLAP_TWIP;
    let slash_x = num.width_twip.saturating_sub(overlap).max(0);
    let den_x = slash_x
        .saturating_add(slash.width_twip)
        .saturating_sub(overlap)
        .max(0);
    let num_base = num.ascent_twip;
    let mut num_top = 0i64;
    let mut slash_top = (num_base + shift_y).saturating_sub(slash.ascent_twip);
    let mut den_top = (num_base + shift_y + shift_y).saturating_sub(den.ascent_twip);
    let lift = num_top.min(slash_top).min(den_top);
    if lift < 0 {
        let adj = -lift;
        num_top = num_top.saturating_add(adj);
        slash_top = slash_top.saturating_add(adj);
        den_top = den_top.saturating_add(adj);
    }
    let num_s = shift(num, 0, num_top);
    let slash_s = shift(slash, slash_x, slash_top.max(0));
    let den_s = shift(den, den_x, den_top.max(0));
    let width = den_x
        .saturating_add(den_s.width_twip)
        .max(slash_x.saturating_add(slash_s.width_twip))
        .max(1);
    let height = (num_top + num_s.height_twip)
        .max(slash_top + slash_s.height_twip)
        .max(den_top + den_s.height_twip)
        .max(1);
    let ascent = num_top.saturating_add(num_base).saturating_add(shift_y);
    let mut glyphs = Vec::new();
    let mut rules = Vec::new();
    glyphs.extend(num_s.glyphs);
    rules.extend(num_s.rules);
    glyphs.extend(slash_s.glyphs);
    rules.extend(slash_s.rules);
    glyphs.extend(den_s.glyphs);
    rules.extend(den_s.rules);
    Ok(MathLayout {
        width_twip: width,
        height_twip: height,
        ascent_twip: ascent.min(height),
        glyphs,
        rules,
    })
}

fn layout_rad(
    deg_hide: bool,
    deg: &[MathNode],
    e: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let body = layout_seq(e, sz, display, dpi)?;
    let surd = layout_text_run("√", sz, dpi)?;
    let surd_w = surd.width_twip;
    let surd_h = surd.height_twip;
    let bar_y = 0i64;
    let body_x = surd_w;
    // 根号字形顶与底包住主体；主体略右移，上头加横线。
    let content_h = body.height_twip.saturating_add(BAR_GAP_TWIP);
    let surd_dy = content_h.saturating_sub(surd_h).max(0);
    let body_y = BAR_GAP_TWIP.saturating_add(BAR_THICK_TWIP);
    let mut laid = shift(surd, 0, surd_dy);
    let body_s = shift(body, body_x, body_y);
    let bar_w = body_s.width_twip.saturating_add(RAD_PAD_TWIP).max(1);
    laid.rules.push(MathRule {
        left_twip: body_x,
        top_twip: bar_y,
        width_twip: bar_w,
        thickness_twip: BAR_THICK_TWIP,
        color: [0, 0, 0],
    });
    let width = body_x.saturating_add(bar_w);
    let mut height = body_y
        .saturating_add(body_s.height_twip)
        .max(laid.height_twip.saturating_add(surd_dy));
    let mut ascent = body_s
        .ascent_twip
        .saturating_add(body_y)
        .max(laid.ascent_twip.saturating_add(surd_dy));
    laid.glyphs.extend(body_s.glyphs);
    laid.rules.extend(body_s.rules);
    if !deg_hide && !deg.is_empty() {
        let deg_box = layout_seq(deg, script_sz(sz), false, dpi)?;
        let deg_x = 0i64;
        let deg_y = 0i64;
        // 次数靠左上，把盒子向右下撑开。
        let shift_x = deg_box.width_twip.saturating_sub(surd_w / 3).max(0);
        laid = shift(laid, shift_x, deg_box.height_twip / 3);
        let deg_s = shift(deg_box, deg_x, deg_y);
        let new_w = laid
            .width_twip
            .saturating_add(shift_x)
            .max(deg_s.width_twip);
        height = laid
            .height_twip
            .saturating_add(deg_s.height_twip / 3)
            .max(deg_s.height_twip);
        ascent = laid.ascent_twip.saturating_add(deg_s.height_twip / 3);
        laid.glyphs.extend(deg_s.glyphs);
        laid.rules.extend(deg_s.rules);
        laid.width_twip = new_w;
        laid.height_twip = height;
        laid.ascent_twip = ascent.min(height);
        return Ok(laid);
    }
    laid.width_twip = width;
    laid.height_twip = height.max(1);
    laid.ascent_twip = ascent.min(laid.height_twip);
    Ok(laid)
}

fn layout_scripts(
    base: &[MathNode],
    sub: Option<&[MathNode]>,
    sup: Option<&[MathNode]>,
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let base = layout_seq(base, sz, display, dpi)?;
    let ss = script_sz(sz);
    let sub = match sub {
        Some(n) if !n.is_empty() => Some(layout_seq(n, ss, false, dpi)?),
        _ => None,
    };
    let sup = match sup {
        Some(n) if !n.is_empty() => Some(layout_seq(n, ss, false, dpi)?),
        _ => None,
    };
    let script_w = sub
        .as_ref()
        .map(|b| b.width_twip)
        .unwrap_or(0)
        .max(sup.as_ref().map(|b| b.width_twip).unwrap_or(0));
    let sup_shift = (base.ascent_twip * 2 / 5).max(line_advance_twip(ss)? / 3);
    let sub_shift =
        (base.height_twip.saturating_sub(base.ascent_twip) * 2 / 5).max(line_advance_twip(ss)? / 4);
    let script_x = base.width_twip.saturating_add(SCRIPT_GAP_TWIP);
    let mut ascent = base.ascent_twip;
    let mut descent = base.height_twip.saturating_sub(base.ascent_twip);
    if let Some(sup) = &sup {
        ascent = ascent.max(sup.ascent_twip.saturating_add(sup_shift));
    }
    if let Some(sub) = &sub {
        descent = descent.max(
            sub.height_twip
                .saturating_sub(sub.ascent_twip)
                .saturating_add(sub_shift),
        );
    }
    let height = ascent.saturating_add(descent).max(1);
    let base_dy = ascent.saturating_sub(base.ascent_twip);
    let mut out = shift(base, 0, base_dy);
    if let Some(sup) = sup {
        let top = ascent
            .saturating_sub(sup.ascent_twip)
            .saturating_sub(sup_shift);
        let s = shift(sup, script_x, top.max(0));
        out.glyphs.extend(s.glyphs);
        out.rules.extend(s.rules);
    }
    if let Some(sub) = sub {
        let top = ascent
            .saturating_add(sub_shift)
            .saturating_sub(sub.ascent_twip);
        let s = shift(sub, script_x, top.max(0));
        out.glyphs.extend(s.glyphs);
        out.rules.extend(s.rules);
    }
    out.width_twip = script_x.saturating_add(script_w);
    out.height_twip = height;
    out.ascent_twip = ascent;
    Ok(out)
}

fn layout_nary(
    chr: Option<&str>,
    sub: &[MathNode],
    sup: &[MathNode],
    e: &[MathNode],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let op_ch = chr.unwrap_or("∫");
    let op_sz = if display { (sz * 3 / 2).max(sz) } else { sz };
    if display {
        return layout_nary_display(op_ch, op_sz, sub, sup, e, sz, dpi);
    }
    let cluster = layout_scripts(
        &[MathNode::Text {
            text: op_ch.to_string(),
            brk: false,
        }],
        if sub.is_empty() { None } else { Some(sub) },
        if sup.is_empty() { None } else { Some(sup) },
        op_sz,
        false,
        dpi,
    )?;
    let body = layout_seq(e, sz, display, dpi)?;
    hbox(vec![cluster, body], SCRIPT_GAP_TWIP)
}

fn layout_nary_display(
    op_ch: &str,
    op_sz: u32,
    sub: &[MathNode],
    sup: &[MathNode],
    e: &[MathNode],
    sz: u32,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let op = layout_text_run(op_ch, op_sz, dpi)?;
    let ss = script_sz(sz);
    let sub_box = if sub.is_empty() {
        empty_box()
    } else {
        layout_seq(sub, ss, false, dpi)?
    };
    let sup_box = if sup.is_empty() {
        empty_box()
    } else {
        layout_seq(sup, ss, false, dpi)?
    };
    let body = layout_seq(e, sz, true, dpi)?;
    let col_w = op
        .width_twip
        .max(sub_box.width_twip)
        .max(sup_box.width_twip);
    let mut glyphs = Vec::new();
    let mut rules = Vec::new();
    let mut y = 0i64;
    let sup_w = sup_box.width_twip;
    let sup_h = sup_box.height_twip;
    if sup_h > 0 {
        let s = shift(sup_box, (col_w.saturating_sub(sup_w) / 2).max(0), y);
        glyphs.extend(s.glyphs);
        rules.extend(s.rules);
        y = y.saturating_add(sup_h);
    }
    let op_w = op.width_twip;
    let op_h = op.height_twip;
    let op_asc = op.ascent_twip;
    let op_s = shift(op, (col_w.saturating_sub(op_w) / 2).max(0), y);
    let op_top = y;
    glyphs.extend(op_s.glyphs);
    rules.extend(op_s.rules);
    y = y.saturating_add(op_h);
    let sub_w = sub_box.width_twip;
    let sub_h = sub_box.height_twip;
    if sub_h > 0 {
        let s = shift(sub_box, (col_w.saturating_sub(sub_w) / 2).max(0), y);
        glyphs.extend(s.glyphs);
        rules.extend(s.rules);
        y = y.saturating_add(sub_h);
    }
    let col = MathLayout {
        width_twip: col_w,
        height_twip: y.max(1),
        ascent_twip: op_top.saturating_add(op_asc),
        glyphs,
        rules,
    };
    hbox(vec![col, body], SCRIPT_GAP_TWIP.max(40))
}

fn layout_delim(
    args: &[Vec<MathNode>],
    sz: u32,
    display: bool,
    dpi: RenderDpi,
) -> Result<MathLayout, Error> {
    let left = layout_text_run("(", sz, dpi)?;
    let right = layout_text_run(")", sz, dpi)?;
    let comma = layout_text_run(",", sz, dpi)?;
    let mut parts = vec![left];
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            parts.push(comma.clone());
        }
        parts.push(layout_seq(arg, sz, display, dpi)?);
    }
    parts.push(right);
    hbox(parts, 0)
}

fn twip_px(twip: i64, dpi: RenderDpi) -> Result<i32, Error> {
    let v = dpi.twip_to_px_round(twip);
    i32::try_from(v).map_err(|_| unsupported())
}

fn blend(rgb: &mut [u8], width: u32, height: u32, x: i32, y: i32, color: [u8; 3], cov: u8) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    if cov == 255 {
        rgb[i..i + 3].copy_from_slice(&color);
        return;
    }
    let c = u16::from(cov);
    let inv = 255 - c;
    for (k, src) in color.into_iter().enumerate() {
        let dst = u16::from(rgb[i + k]);
        rgb[i + k] = ((u16::from(src) * c + 127) / 255 + (dst * inv + 127) / 255) as u8;
    }
}

pub(crate) fn paint_math_blit(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    blit: &MathBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let ox = blit.left_twip;
    let oy = blit.top_twip;
    for g in &blit.layout.glyphs {
        if g.text.is_empty() {
            continue;
        }
        let face = open_face(g.sz, dpi, g.italic)?;
        let x = f64::from(twip_px(ox.saturating_add(g.left_twip), dpi)?);
        let y = f64::from(twip_px(oy.saturating_add(g.top_twip), dpi)?);
        face.draw(&g.text, x, y, g.color, |px, py, color, cov| {
            blend(rgb, width, height, px, py, color, cov);
        });
    }
    for r in &blit.layout.rules {
        let x0 = twip_px(ox.saturating_add(r.left_twip), dpi)?;
        let y0 = twip_px(oy.saturating_add(r.top_twip), dpi)?;
        let rw = twip_px(r.width_twip, dpi)?.max(1);
        let rh = twip_px(r.thickness_twip, dpi)?.max(1);
        for y in y0..(y0 + rh) {
            if y < 0 || y >= height as i32 {
                continue;
            }
            for x in x0..(x0 + rw) {
                if x < 0 || x >= width as i32 {
                    continue;
                }
                let i = (y as usize * width as usize + x as usize) * 3;
                rgb[i..i + 3].copy_from_slice(&r.color);
            }
        }
    }
    Ok(())
}
