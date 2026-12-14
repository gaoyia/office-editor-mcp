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

pub(super) fn mixed_text_allows_unwrapped_float(mixed: &PendingMixed) -> Result<(), Error> {
    if mixed.indent_twip != 0 || mixed.word_wrap_off {
        // Official first/hanging/right or left indent plus mixed+float, and
        // wordWrap off plus float, were not measured.
        return Err(unsupported());
    }
    if mixed.parts.is_empty() {
        return Err(unsupported());
    }
    let mut saw_small = false;
    for part in &mixed.parts {
        match part {
            InlinePart::Text {
                text,
                char_spacing_twip,
                pair_kern,
                has_no_break_hyphen,
                has_soft_hyphen,
                vert_align,
                w_scale_pct,
                highlight,
                underline,
                underline_color,
                strike,
                ..
            } => {
                if text.contains('\t')
                    || text.contains('\n')
                    || text.contains('\u{0c}')
                    || text.contains('\u{0e}')
                {
                    return Err(unsupported());
                }
                if *char_spacing_twip != 0
                    || *pair_kern
                    || *has_no_break_hyphen
                    || *has_soft_hyphen
                    || *w_scale_pct != 100
                    || *underline != UnderlineKind::None
                    || underline_color.is_some()
                    || *strike != StrikeKind::None
                    || highlight.is_some()
                {
                    return Err(unsupported());
                }
                match *vert_align {
                    VertAlign::Baseline => {}
                    VertAlign::SameBaseline => saw_small = true,
                    VertAlign::Super | VertAlign::Sub => return Err(unsupported()),
                }
            }
            _ => return Err(unsupported()),
        }
    }
    if !saw_small {
        // Unwrapped smallCaps is the official-exported mixed+float case.
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn layout_mixed_with_floats(
    mixed: &PendingMixed,
    floats: &[PendingFloat],
    wrap_boxes: &mut Vec<WrapBox>,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    page_w: i64,
    page_h: i64,
    page_bottom: i64,
    dpi: RenderDpi,
    n_cols: i64,
) -> Result<(), Error> {
    if n_cols > 1 {
        return Err(unsupported());
    }
    mixed_text_allows_unwrapped_float(mixed)?;
    let adv = line_advance_spaced(DEFAULT_SZ, mixed.line)?;
    let first_lead = mixed.before_twip.max(0);
    ensure_space(
        pages,
        y,
        at_page_top,
        margin_top,
        page_bottom,
        first_lead.saturating_add(adv),
    )?;
    *y = y.saturating_add(first_lead);
    let page_index = current_page(pages);
    place_floats(
        floats,
        *y,
        pages.last_mut().ok_or_else(unsupported)?,
        page_index,
        wrap_boxes,
        page_w,
        page_h,
        margin_left,
        margin_top,
        body_w,
        body_h,
        margin_left,
        body_w,
        dpi,
        0,
    )?;
    let first_left = margin_left;
    let first_w = body_w;
    let gaps = prepare_float_typo_line(
        wrap_boxes,
        pages,
        y,
        at_page_top,
        true,
        first_left,
        first_left,
        first_w,
        first_w,
        margin_top,
        page_bottom,
        adv,
    )?;
    let (gx, gw) = gaps[0];
    let lines = wrap_mixed_lines(mixed, gx, gw, dpi)?;
    if lines.len() != 1 {
        // Official wrapping of smallCaps plus float wrap was not measured.
        return Err(unsupported());
    }
    let line = &lines[0];
    place_mixed_line(pages.last_mut().ok_or_else(unsupported)?, line, *y, dpi)?;
    *y = y.saturating_add(line.height_twip);
    *at_page_top = false;
    *y = y.saturating_add(mixed.after_twip.max(0));
    Ok(())
}

pub(super) fn layout_text_with_floats(
    line: &PendingText,
    floats: &[PendingFloat],
    wrap_boxes: &mut Vec<WrapBox>,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    page_w: i64,
    page_h: i64,
    page_bottom: i64,
    dpi: RenderDpi,
    n_cols: i64,
) -> Result<(), Error> {
    if matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute)) {
        return Err(unsupported());
    }
    if line.list_marker.is_some() {
        // Numbering plus float wrap was not official-exported.
        return Err(unsupported());
    }
    let special = typo_special(line);
    if n_cols > 1 && (line.text.contains('\u{0c}') || line.text.contains('\u{0e}')) {
        // Official page or column break plus float wrap inside a multi-column
        // section was not measured.
        return Err(unsupported());
    }
    if special
        && (line.text.contains('\n')
            || line.text.contains('\t')
            || line.text.contains('\u{0c}')
            || line.text.contains('\u{0e}'))
    {
        // Official spacing, hyphen, vertAlign, or w:w plus a break or tab
        // was not measured with float wrap.
        return Err(unsupported());
    }
    let (first_left, rest_left, first_w, rest_w) = indent_boxes_of(line, margin_left, body_w)?;
    reject_unmeasured_wrapped_character(
        floats,
        line,
        first_left,
        rest_left,
        first_w,
        rest_w,
        margin_left,
        body_w,
    )?;
    let adv = text_line_advance_twip(line)?;
    let first_lead = line.before_twip.max(0);
    ensure_space(
        pages,
        y,
        at_page_top,
        margin_top,
        page_bottom,
        first_lead.saturating_add(adv),
    )?;
    *y = y.saturating_add(first_lead);
    let mut first_typo = true;
    // MS-OI29500: wrapPolygon is 21600-space; vertices beyond 21600 extend outside
    // the picture. When that exclusion covers the content box (page-blocking),
    // official Export keeps full-width text on earlier pages and places the blip
    // on a later page — defer those floats until after the text segments.
    let body_remain = page_bottom.saturating_sub(*y);
    let mut deferred_idx: Vec<usize> = Vec::new();
    let page_index = current_page(pages);
    for (i, f) in floats.iter().enumerate() {
        let block = match f.polygon.as_deref() {
            Some(pts) if !pts.is_empty() => {
                let w = emu_twip(f.cx_emu)?;
                let h = emu_twip(f.cy_emu)?;
                polygon_page_blocks(pts, w, h, first_w, body_remain)
            }
            _ => false,
        };
        if block {
            deferred_idx.push(i);
        } else {
            place_floats(
                std::slice::from_ref(f),
                *y,
                pages.last_mut().ok_or_else(unsupported)?,
                page_index,
                wrap_boxes,
                page_w,
                page_h,
                margin_left,
                margin_top,
                body_w,
                body_h,
                first_left,
                first_w,
                dpi,
                0,
            )?;
        }
    }
    let mapped = if n_cols <= 1 {
        line.text.replace('\u{0e}', "\u{0c}")
    } else {
        line.text.clone()
    };
    let sections = float_text_sections(&mapped)?;
    let mut breaks_done = 0u32;
    for (seg, br) in sections {
        if special {
            layout_special_or_tab_with_floats(
                line,
                &seg,
                true,
                wrap_boxes,
                pages,
                y,
                at_page_top,
                first_left,
                rest_left,
                first_w,
                rest_w,
                &mut first_typo,
                margin_top,
                page_bottom,
                adv,
                dpi,
            )?;
        } else if seg.contains('\t') {
            layout_special_or_tab_with_floats(
                line,
                &seg,
                false,
                wrap_boxes,
                pages,
                y,
                at_page_top,
                first_left,
                rest_left,
                first_w,
                rest_w,
                &mut first_typo,
                margin_top,
                page_bottom,
                adv,
                dpi,
            )?;
        } else {
            layout_plain_segment_with_floats(
                line,
                &seg,
                wrap_boxes,
                pages,
                y,
                at_page_top,
                first_left,
                rest_left,
                first_w,
                rest_w,
                &mut first_typo,
                margin_top,
                page_bottom,
                adv,
                dpi,
            )?;
        }
        if let Some(FloatSegBreak::Page) = br {
            start_new_page(pages, y, at_page_top, margin_top);
            first_typo = false;
            breaks_done = breaks_done.saturating_add(1);
            let page_index = current_page(pages);
            place_floats(
                floats,
                *y,
                pages.last_mut().ok_or_else(unsupported)?,
                page_index,
                wrap_boxes,
                page_w,
                page_h,
                margin_left,
                margin_top,
                body_w,
                body_h,
                first_left,
                first_w,
                dpi,
                breaks_done,
            )?;
        } else if let Some(FloatSegBreak::Hard) = br {
            first_typo = false;
        }
    }
    if !deferred_idx.is_empty() {
        // Official page-blocking exterior wrapPolygon (MS-OI29500 21600-space
        // extending outside the picture): exclusion covers the content box, so
        // the float is deferred onto a later page. That float page still has no
        // square_gaps; Word paints the paragraph remnant at the unquantized
        // content-box bottom edge (margin_top+body_h; tight-rectemu PDF page3
        // text top ≈772pt on A4, glyphs into the bottom margin) — not at
        // quantized page_bottom-adv.
        //
        // Remnant slots on the float page: 1 (that bottom edge). With default
        // widowControl, Word will not leave the paragraph's last typo line
        // alone after the break that precedes the float page, so one companion
        // line is peeled with the remnant. The companion cannot share the
        // float page, so it takes an intermediate page. Official
        // ExportAsFixedFormat for the measured exterior-EMU sample is
        // (full-width lines) + 1 companion + (blip + remnant).
        let remnant_slots: usize = 1;
        let peel_n = if line.widow_control {
            remnant_slots.saturating_add(1)
        } else {
            remnant_slots
        };
        let mut peeled: Vec<TextLine> = Vec::new();
        if let Some(last) = pages.last_mut() {
            while peeled.len() < peel_n {
                match last.texts.pop() {
                    Some(t) => peeled.push(t),
                    None => break,
                }
            }
        }
        peeled.reverse();
        let companion = peeled.len().saturating_sub(remnant_slots);
        for _ in 0..companion {
            start_new_page(pages, y, at_page_top, margin_top);
            let mut mid = peeled.remove(0);
            mid.top_twip = *y;
            pages
                .last_mut()
                .ok_or_else(unsupported)?
                .texts
                .push(mid);
            *y = y.saturating_add(adv);
            *at_page_top = false;
        }
        start_new_page(pages, y, at_page_top, margin_top);
        let page_index = current_page(pages);
        for &i in &deferred_idx {
            let f = &floats[i];
            place_floats(
                std::slice::from_ref(f),
                *y,
                pages.last_mut().ok_or_else(unsupported)?,
                page_index,
                wrap_boxes,
                page_w,
                page_h,
                margin_left,
                margin_top,
                body_w,
                body_h,
                first_left,
                first_w,
                dpi,
                0,
            )?;
        }
        if let Some(mut last) = peeled.pop() {
            // Official remnant top = content bottom edge (not page_bottom-adv).
            let top = margin_top.saturating_add(body_h).max(margin_top);
            last.top_twip = top;
            pages
                .last_mut()
                .ok_or_else(unsupported)?
                .texts
                .push(last);
            *y = top.saturating_add(adv);
            *at_page_top = false;
        }
    }
    *y = y.saturating_add(line.after_twip.max(0));
    Ok(())
}

pub(super) fn prepare_float_typo_line(
    wrap_boxes: &[WrapBox],
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    first_typo: bool,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    margin_top: i64,
    page_bottom: i64,
    adv: i64,
) -> Result<Vec<(i64, i64)>, Error> {
    let mut stalled = 0u32;
    loop {
        ensure_space(pages, y, at_page_top, margin_top, page_bottom, adv)?;
        let page_index = current_page(pages);
        if let Some(bump) = top_and_bottom_bump(wrap_boxes, page_index, *y, adv) {
            if bump > *y {
                *y = bump;
                *at_page_top = false;
                stalled = 0;
                continue;
            }
        }
        let (line_left, line_right) = if first_typo {
            (first_left, first_left.saturating_add(first_w))
        } else {
            (rest_left, rest_left.saturating_add(rest_w))
        };
        let gaps = square_gaps(wrap_boxes, page_index, *y, adv, line_left, line_right);
        if gaps.is_empty() {
            if let Some(bump) = square_bottom_bump(wrap_boxes, page_index, *y, adv) {
                if bump > *y {
                    *y = bump;
                    *at_page_top = false;
                    stalled = 0;
                    continue;
                }
            }
            // Page-blocking wrap (polygon extending past the page in 21600 space):
            // advance to the next page rather than NI. WrapBox.page stays on the
            // float's page so later pages are clear for full-width text.
            if !*at_page_top {
                start_new_page(pages, y, at_page_top, margin_top);
                stalled = 0;
                continue;
            }
            stalled += 1;
            if stalled > 2 {
                return Err(unsupported());
            }
            return Err(unsupported());
        }
        return Ok(gaps);
    }
}

pub(super) fn layout_special_or_tab_with_floats(
    line: &PendingText,
    seg: &str,
    special: bool,
    wrap_boxes: &[WrapBox],
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    first_typo: &mut bool,
    margin_top: i64,
    page_bottom: i64,
    adv: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if seg.is_empty() {
        return Err(unsupported());
    }
    let gaps = prepare_float_typo_line(
        wrap_boxes,
        pages,
        y,
        at_page_top,
        *first_typo,
        first_left,
        rest_left,
        first_w,
        rest_w,
        margin_top,
        page_bottom,
        adv,
    )?;
    let (gx, gw) = gaps[0];
    if special {
        let w = pending_typo_width(line, seg, dpi)?;
        if w > gw {
            // Wrapping plus spacing, hyphen marks, vertAlign, or w:w was not official-exported.
            return Err(unsupported());
        }
        push_pending_float_text(
            pages.last_mut().ok_or_else(unsupported)?,
            line,
            seg,
            gx,
            gw,
            *y,
            dpi,
        )?;
    } else {
        let origin = if *first_typo { first_left } else { rest_left };
        if gx < origin {
            return Err(unsupported());
        }
        let typo_left = origin.max(gx);
        let content_right = gx.saturating_add(gw);
        let (segs, leader_fills) = tab_segments(
            seg,
            typo_left,
            origin,
            content_right,
            line.tab_stop_twip,
            &line.custom_tabs,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
        )?;
        let page = pages.last_mut().ok_or_else(unsupported)?;
        for (x, text) in segs {
            page.texts.push(TextLine {
                text,
                sz: line.sz,
                left_twip: x,
                paint_origin_x: -1.0,
                top_twip: *y,
                body_w_twip: gw,
                fonts: line.fonts.clone(),
                color: line.color,
                bold: line.bold,
                italic: line.italic,
                super_script: false,
                vert_align: VertAlign::Baseline,
                body_sz: line.sz,
                char_spacing_twip: 0,
                pair_kern: false,
                w_scale_pct: line.w_scale_pct,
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
                auto_space: line.auto_space,
            });
        }
        for (start, end, leader) in leader_fills {
            push_ptab_leader_fill(page, line, *y, gw, dpi, start, end, leader)?;
        }
    }
    *first_typo = false;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    Ok(())
}

pub(super) fn layout_plain_segment_with_floats(
    line: &PendingText,
    seg: &str,
    wrap_boxes: &[WrapBox],
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    first_typo: &mut bool,
    margin_top: i64,
    page_bottom: i64,
    adv: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let mut rest = seg.to_string();
    let mut stalled = 0u32;
    while !rest.is_empty() {
        let gaps = prepare_float_typo_line(
            wrap_boxes,
            pages,
            y,
            at_page_top,
            *first_typo,
            first_left,
            rest_left,
            first_w,
            rest_w,
            margin_top,
            page_bottom,
            adv,
        )?;
        let mut consumed = false;
        for (gx, gw) in gaps {
            if rest.is_empty() {
                break;
            }
            match fit_text_chunk(&rest, line.sz, &line.fonts, gw, dpi, line.bold, line.italic)? {
                Some((prefix, tail)) if !prefix.is_empty() => {
                    push_pending_float_text(
                        pages.last_mut().ok_or_else(unsupported)?,
                        line,
                        &prefix,
                        gx,
                        gw,
                        *y,
                        dpi,
                    )?;
                    rest = tail.trim_start().to_string();
                    consumed = true;
                }
                _ => {}
            }
        }
        if !consumed {
            stalled += 1;
            if stalled > 2 {
                return Err(unsupported());
            }
            let page_index = current_page(pages);
            if let Some(bump) = square_bottom_bump(wrap_boxes, page_index, *y, adv) {
                if bump > *y {
                    *y = bump;
                    *at_page_top = false;
                    continue;
                }
            }
            return Err(unsupported());
        }
        stalled = 0;
        *first_typo = false;
        *y = y.saturating_add(adv);
        *at_page_top = false;
    }
    Ok(())
}

pub(super) fn sample_rgba(src: &[u8], src_w: u32, src_h: u32, x: i64, y: i64) -> [f64; 4] {
    let x = x.clamp(0, i64::from(src_w) - 1) as usize;
    let y = y.clamp(0, i64::from(src_h) - 1) as usize;
    let i = (y * src_w as usize + x) * 4;
    [
        f64::from(src[i]),
        f64::from(src[i + 1]),
        f64::from(src[i + 2]),
        f64::from(src[i + 3]),
    ]
}

/// 双线性把源 RGBA 缩到 extent 像素。尺寸以截断后的 extent 为准。
pub(super) fn scale_rgba(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dest_w: u32,
    dest_h: u32,
) -> Result<Vec<u8>, Error> {
    if dest_w == 0
        || dest_h == 0
        || u64::from(dest_w) > MAX_PX
        || u64::from(dest_h) > MAX_PX
        || src_w == 0
        || src_h == 0
    {
        return Err(unsupported());
    }
    let expect = (src_w as usize)
        .checked_mul(src_h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    if src.len() != expect {
        return Err(unsupported());
    }
    if src_w == dest_w && src_h == dest_h {
        return Ok(src.to_vec());
    }
    let mut dest = vec![0u8; (dest_w as usize) * (dest_h as usize) * 4];
    let sw = f64::from(src_w);
    let sh = f64::from(src_h);
    let dw = f64::from(dest_w);
    let dh = f64::from(dest_h);
    for y in 0..dest_h {
        let sy = (f64::from(y) + 0.5) * sh / dh - 0.5;
        let y0 = sy.floor() as i64;
        let fy = sy - y0 as f64;
        let y1 = y0 + 1;
        for x in 0..dest_w {
            let sx = (f64::from(x) + 0.5) * sw / dw - 0.5;
            let x0 = sx.floor() as i64;
            let fx = sx - x0 as f64;
            let x1 = x0 + 1;
            let c00 = sample_rgba(src, src_w, src_h, x0, y0);
            let c10 = sample_rgba(src, src_w, src_h, x1, y0);
            let c01 = sample_rgba(src, src_w, src_h, x0, y1);
            let c11 = sample_rgba(src, src_w, src_h, x1, y1);
            let o = (y as usize * dest_w as usize + x as usize) * 4;
            for c in 0..4 {
                let v0 = c00[c] + (c10[c] - c00[c]) * fx;
                let v1 = c01[c] + (c11[c] - c01[c]) * fx;
                dest[o + c] = (v0 + (v1 - v0) * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Ok(dest)
}

pub(super) fn crop_rgba(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    sx: u32,
    sy: u32,
    sw: u32,
    sh: u32,
) -> Result<Vec<u8>, Error> {
    if sx.checked_add(sw).is_none_or(|end| end > src_w)
        || sy.checked_add(sh).is_none_or(|end| end > src_h)
        || sw == 0
        || sh == 0
    {
        return Err(unsupported());
    }
    let expect = (src_w as usize)
        .checked_mul(src_h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    if src.len() != expect {
        return Err(unsupported());
    }
    if sx == 0 && sy == 0 && sw == src_w && sh == src_h {
        return Ok(src.to_vec());
    }
    let mut dest = Vec::with_capacity((sw as usize) * (sh as usize) * 4);
    for row in 0..sh {
        let i = (((sy + row) as usize) * (src_w as usize) + sx as usize) * 4;
        dest.extend_from_slice(&src[i..i + (sw as usize) * 4]);
    }
    Ok(dest)
}

/// 裁剪四边落到整像素时，返回源图上的窗口。没有裁剪或全 0 时返回 `None`。
/// 半像素百分比或空窗口让整页失败。与 PPT `source_window` / `percent_px` 同一套算法。
pub(super) fn src_rect_window(
    blip_fill: &Element,
    image_w: u32,
    image_h: u32,
) -> Result<Option<(u32, u32, u32, u32)>, Error> {
    let Some(rect) = blip_fill.child_by_local("srcRect") else {
        return Ok(None);
    };
    let (l, t, r, b) = (
        percent_attr(rect, "l")?,
        percent_attr(rect, "t")?,
        percent_attr(rect, "r")?,
        percent_attr(rect, "b")?,
    );
    if l == 0 && t == 0 && r == 0 && b == 0 {
        return Ok(None);
    }
    let left = percent_px(l, image_w).ok_or_else(unsupported)?;
    let top = percent_px(t, image_h).ok_or_else(unsupported)?;
    let right = percent_px(r, image_w).ok_or_else(unsupported)?;
    let bottom = percent_px(b, image_h).ok_or_else(unsupported)?;
    let Some(src_w) = image_w.checked_sub(left).and_then(|w| w.checked_sub(right)) else {
        return Err(unsupported());
    };
    let Some(src_h) = image_h.checked_sub(top).and_then(|h| h.checked_sub(bottom)) else {
        return Err(unsupported());
    };
    if src_w == 0 || src_h == 0 {
        return Err(unsupported());
    }
    Ok(Some((left, top, src_w, src_h)))
}

pub(super) fn percent_attr(el: &Element, name: &str) -> Result<i64, Error> {
    match el.attr_local(name) {
        None => Ok(0),
        Some(raw) => raw.parse().map_err(|_| unsupported()),
    }
}

/// 百分比换成像素。离整像素超过半个百分比量化步长时不认。
pub(super) fn percent_px(pct: i64, extent: u32) -> Option<u32> {
    if pct < 0 {
        return None;
    }
    let prod = i128::from(pct) * i128::from(extent);
    let n = (prod + 50_000) / 100_000;
    let err = (prod - n * 100_000).abs();
    if err * 2 > i128::from(extent) || n > i128::from(extent) {
        return None;
    }
    Some(n as u32)
}

pub(super) fn fill_rect_moves(fill: &Element) -> bool {
    let Some(rect) = fill
        .child_by_local("stretch")
        .and_then(|stretch| stretch.child_by_local("fillRect"))
    else {
        return false;
    };
    ["l", "t", "r", "b"].iter().any(|name| {
        rect.attr_local(name)
            .is_some_and(|raw| raw.parse::<i64>().ok() != Some(0))
    })
}

/// 空或 amt=100000 的 `a:alphaModFix` 视为无操作并返回 None。
/// 0..=100000 的其它 amt 返回该比例，由调用方按已有 8 位 src-over 乘到像素 alpha。
/// 非法 amt、多个 alphaModFix、或其它 alpha 效果仍 NI。
pub(super) fn blip_alpha_mod(blip: &Element) -> Result<Option<u32>, Error> {
    let mut amt: Option<u32> = None;
    for el in blip.element_children() {
        let n = el.local_name();
        if n == "alphaModFix" {
            if amt.is_some() || el.element_children().next().is_some() {
                return Err(unsupported());
            }
            match el.attr_local("amt") {
                None | Some("100000") => amt = Some(100_000),
                Some(raw) => {
                    let v: i64 = raw.parse().map_err(|_| unsupported())?;
                    if !(0..=100_000).contains(&v) {
                        return Err(unsupported());
                    }
                    amt = Some(v as u32);
                }
            }
            continue;
        }
        if n == "alpha" || n.contains("alpha") {
            return Err(unsupported());
        }
    }
    Ok(amt.filter(|&v| v != 100_000))
}

pub(super) fn apply_alpha_mod(rgba: &mut [u8], amt: u32) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        px[3] = ((a * amt + 50_000) / 100_000).min(255) as u8;
    }
}

pub(super) fn find_local_desc<'a>(root: &'a Element, local: &str) -> Option<&'a Element> {
    if root.local_name() == local {
        return Some(root);
    }
    for child in root.element_children() {
        if let Some(found) = find_local_desc(child, local) {
            return Some(found);
        }
    }
    None
}

pub(super) fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), Error> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().map_err(|_| unsupported())?;
    let info = reader.info();
    let w = info.width;
    let h = info.height;
    if !(1..=MAX_PX).contains(&(w as u64)) || !(1..=MAX_PX).contains(&(h as u64)) {
        return Err(unsupported());
    }
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|_| unsupported())?;
    let data = &buf[..frame.buffer_size()];
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    match frame.color_type {
        png::ColorType::Rgb => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            for chunk in data.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
        }
        png::ColorType::Rgba => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            rgba.extend_from_slice(data);
        }
        png::ColorType::Grayscale => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            for &g in data {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            for chunk in data.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
        }
        _ => return Err(unsupported()),
    }
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return Err(unsupported());
    }
    Ok((w, h, rgba))
}

/// 空单元格自动行高（仅 DEFAULT_SZ / 空单元格路径）。
/// Word COM：默认表 Top/Bottom padding=0、Left/Right=5.4pt(=108twip)；空单元格段落
/// Font=11、SpaceBefore=0，LineSpacing≈13.9pt（≈278–279 twip）。
/// TTF 单倍 `line_advance(22)=268` twip；与 Word 单元格行框差 **11 twip（0.55pt）**。
/// 96dpi PDF 横线累计验证 2–5 行：114/132/151/170/188/207。非 Calibri11 空行不走此常数。
pub(super) fn empty_auto_row_twip() -> Result<i64, Error> {
    Ok(line_advance_twip(DEFAULT_SZ)?.saturating_add(11))
}

/// 单元格行框：默认 11 磅走已对照过的空单元格自动行高（TTF 单倍 + 11 twip）；其它字号用 TTF 单倍。
pub(super) fn parse_tbl_cell_mar(
    el: &Element,
    top: &mut i64,
    left: &mut i64,
    bottom: &mut i64,
    right: &mut i64,
) -> Result<(), Error> {
    for side in el.element_children() {
        let raw = side.attr_local("w").ok_or_else(unsupported)?;
        let n = parse_twip(raw)?;
        if n < 0 {
            return Err(unsupported());
        }
        let ty = side.attr_local("type").unwrap_or("dxa");
        if ty != "dxa" {
            return Err(unsupported());
        }
        match side.local_name() {
            "top" => *top = n,
            "left" | "start" => *left = n,
            "bottom" => *bottom = n,
            "right" | "end" => *right = n,
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

/// Official tcFitText fill width uses logical L/R border sz (eighths→twip),
/// even though painted table strokes stay ~1px.
pub(super) fn cell_lr_border_twip(table: &PendingTable, cell: &PendingCellBuild) -> (i64, i64) {
    let left = cell
        .borders
        .and_then(|b| b.left)
        .unwrap_or(table.borders.left);
    let right = cell
        .borders
        .and_then(|b| b.right)
        .unwrap_or(table.borders.right);
    (
        if left.on { left.sz_twip.max(0) } else { 0 },
        if right.on { right.sz_twip.max(0) } else { 0 },
    )
}

pub(super) fn cell_mar_top(table: &PendingTable, cell: &PendingCellBuild) -> i64 {
    cell.margin_top.unwrap_or(table.margin_top).max(0)
}

pub(super) fn cell_mar_left(table: &PendingTable, cell: &PendingCellBuild) -> i64 {
    cell.margin_left.unwrap_or(table.margin_left).max(0)
}

pub(super) fn cell_mar_bottom(table: &PendingTable, cell: &PendingCellBuild) -> i64 {
    cell.margin_bottom.unwrap_or(table.margin_bottom).max(0)
}

pub(super) fn cell_mar_right(table: &PendingTable, cell: &PendingCellBuild) -> i64 {
    cell.margin_right.unwrap_or(table.margin_right).max(0)
}

pub(super) fn inner_cell_width(
    col_w: i64,
    table: &PendingTable,
    cell: &PendingCellBuild,
    indent: i64,
) -> Result<i64, Error> {
    let inner = col_w
        .saturating_sub(cell_mar_left(table, cell))
        .saturating_sub(cell_mar_right(table, cell))
        .saturating_sub(indent.max(0));
    if inner <= 0 {
        return Err(unsupported());
    }
    Ok(inner)
}

pub(super) fn default_empty_after_nested_table(
    paras: &[CellPara],
    i: usize,
    flow: &ParaFlow,
) -> bool {
    // Official typo, 2x2 host with 0-margin borderless 720-twip nested
    // tables (depths 1–10, innermost empty or "A"): the required empty
    // paragraph immediately after a nested table does not add a typo line.
    // Leading empty before the table still keeps its line. Unmeasured
    // trailing typography (spacing, indent, shd, frame, borders, numbering)
    // stays uncollapsed.
    if i == 0 || !matches!(paras[i - 1], CellPara::Table(_)) {
        return false;
    }
    flow.before == 0
        && flow.after == 0
        && flow.line == LineSpacing::default()
        && flow.indent_first_delta == 0
        && flow.indent_right == 0
        && flow.shd_fill.is_none()
        && flow.pbdr.is_none()
        && flow.frame.is_none()
        && flow.num_id.is_none()
}

pub(super) fn cell_paras_height(
    paras: &[CellPara],
    col_w: i64,
    table: &PendingTable,
    cell: &PendingCellBuild,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let mut height = 0i64;
    for (i, para) in paras.iter().enumerate() {
        match para {
            CellPara::Empty(flow) => {
                if default_empty_after_nested_table(paras, i, flow) {
                    continue;
                }
                height = height
                    .saturating_add(flow.before.max(0))
                    .saturating_add(cell_line_box_spaced(DEFAULT_SZ, flow.line)?)
                    .saturating_add(flow.after.max(0));
            }
            CellPara::Text(line) => {
                if line.bidi {
                    return Err(unsupported());
                }
                if !matches!(cell.text_dir, super::borders_controls::CellTextDir::LrTb) {
                    // Vertical: row height ≥ typo advance (string width) and line box.
                    let text_w = typo_width_twip(
                        &line.text,
                        line.sz,
                        &line.fonts,
                        dpi,
                        line.bold,
                        line.italic,
                    )?;
                    let box_h = cell_line_box_spaced_for_text(
                        line.sz,
                        line.line,
                        &line.text,
                        &line.fonts,
                        line.bold,
                        line.italic,
                    )?;
                    height = height
                        .saturating_add(line.before_twip.max(0))
                        .saturating_add(text_w.max(box_h))
                        .saturating_add(line.after_twip.max(0));
                    continue;
                }
                let inner = inner_cell_width(col_w, table, cell, 0)?;
                let (_, _, first_w, rest_w) = indent_boxes_of(line, 0, inner)?;
                let rows = wrap_text_lines_var(
                    &line.text,
                    line.sz,
                    first_w,
                    rest_w,
                    dpi,
                    &line.fonts,
                    line.bold,
                    line.italic,
                    line.word_wrap_off,
                )?;
                reject_if_word_wrap_off(line.word_wrap_off, &line.text, &rows)?;
                reject_bidi_wrap(line, &rows)?;
                if rows.is_empty() {
                    return Err(unsupported());
                }
                let mut lines_h = 0i64;
                for row_text in &rows {
                    lines_h = lines_h.saturating_add(cell_line_box_spaced_for_text(
                        line.sz,
                        line.line,
                        row_text,
                        &line.fonts,
                        line.bold,
                        line.italic,
                    )?);
                }
                height = height
                    .saturating_add(line.before_twip.max(0))
                    .saturating_add(lines_h)
                    .saturating_add(line.after_twip.max(0));
            }
            CellPara::Image(img) => {
                height = height.saturating_add(cell_image_para_height(img, col_w, table, cell)?);
            }
            CellPara::InCellFloat { flow, img } => {
                // Official layoutInCell square left/top: image sits at the inline
                // cell origin, and the row also keeps the empty paragraph line box.
                let _ = inner_cell_width(col_w, table, cell, img.indent_twip)?;
                let h = emu_twip(img.cy_emu)?;
                if h <= 0 {
                    return Err(unsupported());
                }
                height = height
                    .saturating_add(flow.before.max(0))
                    .saturating_add(cell_line_box_spaced(DEFAULT_SZ, flow.line)?)
                    .saturating_add(h)
                    .saturating_add(flow.after.max(0));
            }
            CellPara::Mixed(mixed) => {
                height =
                    height.saturating_add(cell_mixed_para_height(mixed, col_w, table, cell, dpi)?);
            }
            CellPara::Table(inner) => {
                height = height
                    .saturating_add(cell_nested_table_height(inner, col_w, table, cell, dpi)?);
            }
        }
    }
    Ok(height)
}

pub(super) fn table_row_heights(table: &PendingTable, dpi: RenderDpi) -> Result<Vec<i64>, Error> {
    if table.rows.is_empty() || table.col_widths.is_empty() {
        return Err(unsupported());
    }
    let n_cols = table.col_widths.len();
    let n_rows = table.rows.len();
    let merges = &table.merges;
    // Official (t576): compound tblBorders pad matches run-bdr; extra=pad-sz.
    // Top/insideH extras inset into the row below the grid line; bottom outer
    // extra grows the last row. Measured 1-cell and 2-row Hello matrices.
    // Official (t577): solid shadow adds sz to first-row top and last-row bottom
    // (content +(sz,sz); bottom L another sz).
    let mut top_ex = super::borders_controls::border_edge_extra(table.borders.top).saturating_add(
        super::borders_controls::border_shadow_inset(table.borders.top),
    );
    let mut bot_ex = super::borders_controls::border_edge_extra(table.borders.bottom)
        .saturating_add(super::borders_controls::border_shadow_bottom_extra(
            table.borders.bottom,
        ));
    let inside_h_ex = super::borders_controls::border_edge_extra(table.borders.inside_h);
    // Official (t613/t615 XPS@96): leftcell/rightcell per-cell shadow grows
    // first/last row when tblBorders are off. Official (t617 mixed-tblon):
    // tbl solid no-shadow only contributes +sz; shadowed sibling still needs
    // +2sz top/bot — max so the row fits the shadow box. All-cells promote
    // keeps tbl extras only (no empty siblings).
    {
        let mut cell_top = 0i64;
        let mut cell_bot = 0i64;
        let mut any_shadow_box = false;
        let mut any_empty = false;
        for (ri, row) in table.cell_borders.iter().enumerate() {
            for cell in row {
                match cell {
                    None => any_empty = true,
                    Some(sides) => {
                        if super::borders_controls::tc_plain_box(sides).is_some() {
                            any_empty = true;
                        }
                        if let Some(edges) =
                            super::borders_controls::tc_solid_shadow_box(sides, false)
                        {
                            any_shadow_box = true;
                            if ri == 0 {
                                cell_top = cell_top
                                    .max(super::borders_controls::tc_shadow_box_top_extra(edges));
                            }
                            if ri + 1 == n_rows {
                                cell_bot = cell_bot
                                    .max(super::borders_controls::tc_shadow_box_bot_extra(edges));
                            }
                        }
                    }
                }
            }
        }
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
        // Official (t616): tbl full shadow → tbl extras only (ignore tc).
        if any_shadow_box && any_empty && !tbl_full_shadow {
            top_ex = top_ex.max(cell_top);
            bot_ex = bot_ex.max(cell_bot);
        } else if top_ex == 0 || bot_ex == 0 {
            if top_ex == 0 {
                top_ex = top_ex.saturating_add(cell_top);
            }
            if bot_ex == 0 {
                bot_ex = bot_ex.saturating_add(cell_bot);
            }
        }
    }
    let mut heights = Vec::with_capacity(n_rows);
    for (ri, row) in table.rows.iter().enumerate() {
        let mut content = 0i64;
        let mut saw_unmerged = false;
        let mut ci = 0usize;
        for cell in &row.cells {
            let c0 = ci;
            let c1 = ci + cell.grid_span as usize;
            if c1 > n_cols {
                return Err(unsupported());
            }
            if cell.v_merge.is_none() {
                saw_unmerged = true;
                let w = col_span_width(&table.col_widths, c0, c1)?;
                let mut h = cell_paras_height(&cell.paras, w, table, cell, dpi)?
                    .saturating_add(cell_mar_top(table, cell))
                    .saturating_add(cell_mar_bottom(table, cell));
                if ri == 0 {
                    h = h.saturating_add(top_ex);
                } else {
                    h = h.saturating_add(inside_h_ex);
                }
                if ri + 1 == n_rows {
                    h = h.saturating_add(bot_ex);
                }
                content = content.max(h);
            }
            ci = c1;
        }
        if ci != n_cols {
            return Err(unsupported());
        }
        if !saw_unmerged {
            content = cell_line_box_spaced(DEFAULT_SZ, LineSpacing::default())?
                .saturating_add(table.margin_top.max(0))
                .saturating_add(table.margin_bottom.max(0));
            if ri == 0 {
                content = content.saturating_add(top_ex);
            } else {
                content = content.saturating_add(inside_h_ex);
            }
            if ri + 1 == n_rows {
                content = content.saturating_add(bot_ex);
            }
        }
        let height = match row.height {
            RowHeight::Auto => content,
            RowHeight::AtLeast(n) => content.max(n),
            RowHeight::Exact(n) => n,
        };
        if height <= 0 {
            return Err(unsupported());
        }
        heights.push(height);
        let _ = ri;
    }
    for m in merges {
        if m.r1 <= m.r0 + 1 {
            continue;
        }
        let origin = origin_cell_at(&table.rows, m.r0, m.c0)?;
        let w = col_span_width(&table.col_widths, m.c0, m.c1)?;
        let need = cell_paras_height(&origin.paras, w, table, origin, dpi)?
            .saturating_add(cell_mar_top(table, origin))
            .saturating_add(cell_mar_bottom(table, origin));
        let sum_h = row_span_height(&heights, m.r0, m.r1)?;
        if need > sum_h {
            if let Some(idx) = (m.r0..m.r1)
                .rev()
                .find(|&i| !matches!(table.rows[i].height, RowHeight::Exact(_)))
            {
                heights[idx] = heights[idx].saturating_add(need - sum_h);
            }
        }
    }
    Ok(heights)
}

pub(super) fn cell_image_para_height(
    img: &PendingImage,
    col_w: i64,
    table: &PendingTable,
    cell: &PendingCellBuild,
) -> Result<i64, Error> {
    let content_w = inner_cell_width(col_w, table, cell, img.indent_twip)?;
    let w = emu_twip(img.cx_emu)?;
    let h = emu_twip(img.cy_emu)?;
    if w > content_w || w <= 0 || h <= 0 {
        return Err(unsupported());
    }
    Ok(img
        .before_twip
        .max(0)
        .saturating_add(h)
        .saturating_add(img.after_twip.max(0)))
}

pub(super) fn cell_mixed_para_height(
    mixed: &PendingMixed,
    col_w: i64,
    table: &PendingTable,
    cell: &PendingCellBuild,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let content_w = inner_cell_width(col_w, table, cell, mixed.indent_twip)?;
    let lines = wrap_mixed_lines(mixed, 0, content_w, dpi)?;
    let mut h = mixed
        .before_twip
        .max(0)
        .saturating_add(mixed.after_twip.max(0));
    for line in &lines {
        h = h.saturating_add(mixed_line_cell_height(line, mixed.line)?);
    }
    Ok(h)
}

pub(super) fn cell_nested_table_height(
    inner: &PendingTable,
    col_w: i64,
    outer: &PendingTable,
    outer_cell: &PendingCellBuild,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let content_w = inner_cell_width(col_w, outer, outer_cell, inner.indent_twip)?;
    let inner_w: i64 = inner.col_widths.iter().copied().sum();
    if inner_w <= 0 || inner_w > content_w {
        return Err(unsupported());
    }
    let row_h = table_row_heights(inner, dpi)?;
    let table_h: i64 = row_h.iter().copied().sum();
    if table_h <= 0 {
        return Err(unsupported());
    }
    Ok(table_h)
}

pub(super) fn mixed_line_cell_height(line: &MixedLine, spacing: LineSpacing) -> Result<i64, Error> {
    let mut h = line.height_twip;
    for seg in &line.segs {
        if let MixedSeg::Text {
            text,
            fonts,
            bold,
            italic,
            line_sz,
            ..
        } = seg
        {
            h = h.max(cell_line_box_spaced_for_text(
                *line_sz, spacing, text, fonts, *bold, *italic,
            )?);
        }
    }
    Ok(h.max(1))
}

/// Official (t600): one-cell short Latin with tcPr textDirection vertical.
/// PDF dirs: btLr = (0,-1) +90 left; tbRl/tbRlV = (0,+1) -90 right;
/// tbLrV = (0,+1) -90 left. Column width ≡ sz (half-points→twip).
fn place_cell_vertical_text(
    page: &mut Page,
    line: &PendingText,
    origin: &PendingCellBuild,
    cell_left: i64,
    cell_top: i64,
    cell_bottom: i64,
    col_w: i64,
    table: &PendingTable,
    mar_l: i64,
    mar_t: i64,
    mar_b: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    use super::borders_controls::CellTextDir;
    use super::export_layout::RotatedTextLine;
    if origin.fit_text
        || line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.list_marker.is_some()
        || line.outline
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || !matches!(line.jc.unwrap_or(AlignPara::Left), AlignPara::Left)
    {
        return Err(unsupported());
    }
    let inner = inner_cell_width(col_w, table, origin, 0)?;
    let content_left = cell_left.saturating_add(mar_l);
    let content_top = cell_top.saturating_add(mar_t);
    let content_bottom = cell_bottom.saturating_sub(mar_b);
    let content_h = content_bottom.saturating_sub(content_top);
    if content_h <= 0 || inner <= 0 {
        return Err(unsupported());
    }
    let text_w = typo_width_twip(
        &line.text,
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
    )?;
    // Official PDF column width ≡ font size (sz half-points → twip).
    let em = i64::from(line.sz).saturating_mul(10);
    if em <= 0 || text_w <= 0 {
        return Err(unsupported());
    }
    let content_right = content_left.saturating_add(inner);
    let (escapement, origin_left, origin_top) = match origin.text_dir {
        CellTextDir::LrTb => return Err(unsupported()),
        // +90: advance up. Typo top-left at bottom-left; ink extends right by em.
        CellTextDir::BtLr => (90.0_f64, content_left, content_bottom),
        // -90 left: typo top-left at left+em (column right edge); ink extends left.
        CellTextDir::TbLrV => (
            -90.0_f64,
            content_left.saturating_add(em).min(content_right),
            content_top,
        ),
        // -90 right: typo top-left at content right; ink extends left by em.
        CellTextDir::TbRl | CellTextDir::TbRlV => (-90.0_f64, content_right, content_top),
    };
    let _ = content_h;
    page.rotated_texts.push(RotatedTextLine {
        text: line.text.clone(),
        sz: line.sz,
        origin_left_twip: origin_left,
        origin_top_twip: origin_top,
        body_w_twip: text_w.saturating_add(40),
        fonts: line.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        escapement_deg: escapement,
    });
    Ok(())
}

pub(super) fn place_table_cells(
    table: &PendingTable,
    table_left: i64,
    table_top: i64,
    row_heights: &[i64],
    dpi: RenderDpi,
    page: &mut Page,
) -> Result<(), Error> {
    let n_cols = table.col_widths.len();
    for m in &table.merges {
        let origin = origin_cell_at(&table.rows, m.r0, m.c0)?;
        if matches!(origin.v_merge, Some(VMerge::Continue)) {
            continue;
        }
        let col_w = col_span_width(&table.col_widths, m.c0, m.c1)?;
        let span_h = row_span_height(row_heights, m.r0, m.r1)?;
        let cell_left = table_left.saturating_add(
            table.col_widths[..m.c0]
                .iter()
                .copied()
                .fold(0i64, i64::saturating_add),
        );
        let cell_top = table_top.saturating_add(
            row_heights[..m.r0]
                .iter()
                .copied()
                .fold(0i64, i64::saturating_add),
        );
        let cell_bottom = cell_top.saturating_add(span_h);
        let content_h = cell_paras_height(&origin.paras, col_w, table, origin, dpi)?;
        // Official (t576): compound extras inset content on the side where the
        // band grows into the cell (top/left/inside → +extra; bottom outer also
        // reserves extra inside the last row).
        // Official (t577): solid shadow insets content by sz on left/top and
        // reserves sz on bottom (L) / right (grown col).
        let mut top_ex = if m.r0 == 0 {
            super::borders_controls::border_edge_extra(table.borders.top).saturating_add(
                super::borders_controls::border_shadow_inset(table.borders.top),
            )
        } else {
            super::borders_controls::border_edge_extra(table.borders.inside_h)
        };
        let mut bot_ex = if m.r1 == table.rows.len() {
            super::borders_controls::border_edge_extra(table.borders.bottom).saturating_add(
                super::borders_controls::border_shadow_bottom_extra(table.borders.bottom),
            )
        } else {
            0
        };
        let mut left_ex = if m.c0 == 0 {
            super::borders_controls::border_edge_extra(table.borders.left).saturating_add(
                super::borders_controls::border_shadow_inset(table.borders.left),
            )
        } else {
            super::borders_controls::border_edge_extra(table.borders.inside_v)
        };
        // Official (t613/t615 XPS@96): per-cell shadow insets content to match
        // outer-rect growth (sz / 2sz bands) when tblBorders are off.
        if let Some(Some(sides)) = table.cell_borders.get(m.r0).and_then(|row| row.get(m.c0)) {
            if let Some(edges) = super::borders_controls::tc_solid_shadow_box(sides, false) {
                if top_ex == 0 {
                    top_ex = top_ex
                        .saturating_add(super::borders_controls::tc_shadow_box_top_extra(edges));
                }
                if bot_ex == 0 {
                    bot_ex = bot_ex
                        .saturating_add(super::borders_controls::tc_shadow_box_bot_extra(edges));
                }
                if left_ex == 0 {
                    left_ex = left_ex
                        .saturating_add(super::borders_controls::tc_shadow_box_left_extra(edges));
                }
            }
        }
        let mar_t = cell_mar_top(table, origin).saturating_add(top_ex);
        let mar_b = cell_mar_bottom(table, origin).saturating_add(bot_ex);
        let mar_l = cell_mar_left(table, origin).saturating_add(left_ex);
        let inner_h = span_h.saturating_sub(mar_t).saturating_sub(mar_b);
        let extra = (inner_h.saturating_sub(content_h)).max(0);
        let shift = match origin.v_align {
            VAlign::Top => 0,
            VAlign::Center => extra / 2,
            VAlign::Bottom => extra,
        };
        let mut y = cell_top.saturating_add(mar_t).saturating_add(shift);
        for (i, para) in origin.paras.iter().enumerate() {
            match para {
                CellPara::Empty(flow) => {
                    if default_empty_after_nested_table(&origin.paras, i, flow) {
                        continue;
                    }
                    y = y
                        .saturating_add(flow.before.max(0))
                        .saturating_add(cell_line_box_spaced(DEFAULT_SZ, flow.line)?)
                        .saturating_add(flow.after.max(0));
                }
                CellPara::Text(line) => {
                    if line.bidi {
                        return Err(unsupported());
                    }
                    // Official (t600): tcPr textDirection btLr/tbRl/tb*V rotate
                    // short single-line Latin; multi-line / fitText / complex stay NI.
                    if !matches!(origin.text_dir, super::borders_controls::CellTextDir::LrTb) {
                        place_cell_vertical_text(
                            page,
                            line,
                            origin,
                            cell_left,
                            cell_top,
                            cell_bottom,
                            col_w,
                            table,
                            mar_l,
                            mar_t,
                            mar_b,
                            dpi,
                        )?;
                        // vertical para consumes one line-box vertically via helper
                        let tw = typo_width_twip(
                            &line.text,
                            line.sz,
                            &line.fonts,
                            dpi,
                            line.bold,
                            line.italic,
                        )?;
                        y = y
                            .saturating_add(line.before_twip.max(0))
                            .saturating_add(tw.max(cell_line_box_spaced_for_text(
                                line.sz,
                                line.line,
                                &line.text,
                                &line.fonts,
                                line.bold,
                                line.italic,
                            )?))
                            .saturating_add(line.after_twip.max(0));
                        continue;
                    }
                    if origin.fit_text {
                        // Official tcFitText measured on short left-aligned
                        // one-line Latin in a one-cell table. Indents, jc,
                        // rPr spacing/scale, and multi-line wraps stay NI.
                        if line.indent_twip != 0
                            || line.indent_first_delta != 0
                            || line.indent_right != 0
                            || line.char_spacing_twip != 0
                            || line.w_scale_pct != 100
                            || line.list_marker.is_some()
                            || !matches!(line.jc.unwrap_or(AlignPara::Left), AlignPara::Left)
                        {
                            return Err(unsupported());
                        }
                    }
                    let inner = inner_cell_width(col_w, table, origin, 0)?;
                    let origin_left = cell_left.saturating_add(mar_l);
                    let (border_l, border_r) = cell_lr_border_twip(table, origin);
                    let (first_left, rest_left, first_w, rest_w) =
                        indent_boxes_of(line, origin_left, inner)?;
                    let rows = wrap_text_lines_var(
                        &line.text,
                        line.sz,
                        first_w,
                        rest_w,
                        dpi,
                        &line.fonts,
                        line.bold,
                        line.italic,
                        line.word_wrap_off,
                    )?;
                    reject_if_word_wrap_off(line.word_wrap_off, &line.text, &rows)?;
                    reject_bidi_wrap(line, &rows)?;
                    if origin.fit_text && rows.len() != 1 {
                        // Official long HelloWorldABC in 1440 stays one
                        // overflowing line (no shrink). Multi-line + fit
                        // was not measured.
                        return Err(unsupported());
                    }
                    y = y.saturating_add(line.before_twip.max(0));
                    let n_rows = rows.len();
                    for (i, row_text) in rows.into_iter().enumerate() {
                        let adv = cell_line_box_spaced_for_text(
                            line.sz,
                            line.line,
                            &row_text,
                            &line.fonts,
                            line.bold,
                            line.italic,
                        )?;
                        if y.saturating_add(adv) > cell_bottom {
                            break;
                        }
                        let (base_left, content_w) = if i == 0 {
                            (first_left, first_w)
                        } else {
                            (rest_left, rest_w)
                        };
                        let text_w = typo_width_twip(
                            &row_text,
                            line.sz,
                            &line.fonts,
                            dpi,
                            line.bold,
                            line.italic,
                        )?;
                        let left_twip = match line.jc.unwrap_or(AlignPara::Left) {
                            AlignPara::Left | AlignPara::Both | AlignPara::Distribute => base_left,
                            AlignPara::Center => base_left
                                .saturating_add(((content_w.saturating_sub(text_w)) / 2).max(0)),
                            AlignPara::Right => {
                                base_left.saturating_add(content_w.saturating_sub(text_w).max(0))
                            }
                        };
                        let measured = row_text.trim_end_matches(' ');
                        let typo_w = if measured.is_empty() {
                            0
                        } else {
                            typo_width_twip(
                                measured,
                                line.sz,
                                &line.fonts,
                                dpi,
                                line.bold,
                                line.italic,
                            )?
                        };
                        let last_typo = i + 1 == n_rows;
                        let (left_twip, content_w, justify, justify_gap_twip, justify_rem) =
                            if origin.fit_text {
                                // Official: text starts after L border; equal
                                // inter-char gaps fill tcW − L − R. Natural
                                // width ≥ target is a no-op (no shrink) ≡ omitted.
                                let fit_left = base_left.saturating_add(border_l);
                                let fit_w =
                                    content_w.saturating_sub(border_l).saturating_sub(border_r);
                                if fit_w <= 0 {
                                    return Err(unsupported());
                                }
                                if typo_w < fit_w {
                                    let (j, g, r) = justify_plan(
                                        &row_text,
                                        Some(AlignPara::Distribute),
                                        true,
                                        fit_w,
                                        typo_w,
                                    )?;
                                    (fit_left, fit_w, j, g, r)
                                } else {
                                    let (j, g, r) = justify_plan(
                                        &row_text, line.jc, last_typo, content_w, typo_w,
                                    )?;
                                    (left_twip, content_w, j, g, r)
                                }
                            } else {
                                let (j, g, r) =
                                    justify_plan(&row_text, line.jc, last_typo, content_w, typo_w)?;
                                (left_twip, content_w, j, g, r)
                            };
                        page.texts.push(TextLine {
                            text: row_text,
                            sz: line.sz,
                            left_twip,
                            paint_origin_x: -1.0,
                            top_twip: y,
                            body_w_twip: content_w,
                            fonts: line.fonts.clone(),
                            color: line.color,
                            bold: line.bold,
                            italic: line.italic,
                            super_script: false,
                            vert_align: VertAlign::Baseline,
                            body_sz: line.sz,
                            char_spacing_twip: 0,
                            pair_kern: false,
                            w_scale_pct: line.w_scale_pct,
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
                            justify,
                            justify_gap_twip,
                            justify_rem,
                            auto_space: line.auto_space,
                        });
                        y = y.saturating_add(adv);
                    }
                    y = y.saturating_add(line.after_twip.max(0));
                }
                CellPara::Image(img) => {
                    let _ = inner_cell_width(col_w, table, origin, img.indent_twip)?;
                    let h = emu_twip(img.cy_emu)?;
                    y = y.saturating_add(img.before_twip.max(0));
                    if y.saturating_add(h) <= cell_bottom && y >= 0 {
                        let left_twip = cell_left
                            .saturating_add(mar_l)
                            .saturating_add(img.indent_twip.max(0));
                        page.images.push(ImageBlit {
                            left_twip,
                            top_twip: y,
                            width_px: img.width_px,
                            height_px: img.height_px,
                            rgba: img.rgba.clone(),
                            front: false,
                            watermark: false,
                        });
                    }
                    y = y.saturating_add(h).saturating_add(img.after_twip.max(0));
                }
                CellPara::InCellFloat { flow, img } => {
                    let _ = inner_cell_width(col_w, table, origin, img.indent_twip)?;
                    let h = emu_twip(img.cy_emu)?;
                    let line = cell_line_box_spaced(DEFAULT_SZ, flow.line)?;
                    y = y.saturating_add(flow.before.max(0));
                    if y.saturating_add(h) <= cell_bottom && y >= 0 {
                        let left_twip = cell_left
                            .saturating_add(mar_l)
                            .saturating_add(img.indent_twip.max(0));
                        page.images.push(ImageBlit {
                            left_twip,
                            top_twip: y,
                            width_px: img.width_px,
                            height_px: img.height_px,
                            rgba: img.rgba.clone(),
                            front: false,
                            watermark: false,
                        });
                    }
                    y = y
                        .saturating_add(line)
                        .saturating_add(h)
                        .saturating_add(flow.after.max(0));
                }
                CellPara::Mixed(mixed) => {
                    let content_w = inner_cell_width(col_w, table, origin, mixed.indent_twip)?;
                    let left_base = cell_left
                        .saturating_add(mar_l)
                        .saturating_add(mixed.indent_twip.max(0));
                    let lines = wrap_mixed_lines(mixed, left_base, content_w, dpi)?;
                    y = y.saturating_add(mixed.before_twip.max(0));
                    for line in lines {
                        let h = mixed_line_cell_height(&line, mixed.line)?;
                        if y.saturating_add(h) > cell_bottom {
                            break;
                        }
                        let placed = MixedLine {
                            height_twip: h,
                            segs: line.segs,
                            shd_fill: line.shd_fill,
                            shd_left_twip: line.shd_left_twip,
                            shd_width_twip: line.shd_width_twip,
                            auto_space: line.auto_space,
                        };
                        place_mixed_line(page, &placed, y, dpi)?;
                        y = y.saturating_add(h);
                    }
                    y = y.saturating_add(mixed.after_twip.max(0));
                }
                CellPara::Table(inner) => {
                    let content_w = inner_cell_width(col_w, table, origin, inner.indent_twip)?;
                    let inner_w: i64 = inner.col_widths.iter().copied().sum();
                    if inner_w <= 0 || inner_w > content_w {
                        return Err(unsupported());
                    }
                    let row_h = table_row_heights(inner, dpi)?;
                    let table_h: i64 = row_h.iter().copied().sum();
                    if table_h <= 0 {
                        return Err(unsupported());
                    }
                    if y.saturating_add(table_h) <= cell_bottom && y >= 0 {
                        let left_twip = cell_left
                            .saturating_add(mar_l)
                            .saturating_add(inner.indent_twip.max(0));
                        let mut nest_cols = inner.col_widths.clone();
                        let right_ex =
                            super::borders_controls::border_edge_extra(inner.borders.right);
                        if right_ex > 0 {
                            if let Some(last) = nest_cols.last_mut() {
                                *last = last.saturating_add(right_ex);
                            }
                        }
                        page.tables.push(TableBlit {
                            left_twip,
                            top_twip: y,
                            col_widths: nest_cols,
                            row_heights: row_h.clone(),
                            fills: inner.fills.clone(),
                            pattern_fills: inner.pattern_fills.clone(),
                            borders: inner.borders,
                            merges: inner.merges.clone(),
                            cell_borders: inner.cell_borders.clone(),
                        });
                        place_table_cells(inner, left_twip, y, &row_h, dpi, page)?;
                    }
                    y = y.saturating_add(table_h);
                }
            }
        }
        let _ = n_cols;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TableLook {
    pub(super) first_row: bool,
    pub(super) last_row: bool,
    pub(super) first_column: bool,
    pub(super) last_column: bool,
    pub(super) no_h_band: bool,
    pub(super) no_v_band: bool,
}

impl TableLook {
    /// Word 缺省 tblLook 常为 04A0：firstRow + firstColumn + noVBand。
    pub(super) fn word_default() -> Self {
        Self {
            first_row: true,
            last_row: false,
            first_column: true,
            last_column: false,
            no_h_band: false,
            no_v_band: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum FillSpec {
    #[default]
    Unset,
    Auto,
    Solid([u8; 3]),
}

#[derive(Clone, Debug, Default)]
pub(super) struct CellStyleBits {
    pub(super) fill: FillSpec,
    pub(super) bold: Option<bool>,
    pub(super) italic: Option<bool>,
    pub(super) color: Option<[u8; 3]>,
    pub(super) sz: Option<u32>,
    pub(super) fonts: Option<RunFonts>,
    pub(super) jc: Option<AlignPara>,
}

#[derive(Clone, Debug)]
pub(super) struct TableStyleDef {
    pub(super) whole: CellStyleBits,
    pub(super) first_row: CellStyleBits,
    pub(super) last_row: CellStyleBits,
    pub(super) first_col: CellStyleBits,
    pub(super) last_col: CellStyleBits,
    pub(super) band1_h: CellStyleBits,
    pub(super) band2_h: CellStyleBits,
    pub(super) band1_v: CellStyleBits,
    pub(super) band2_v: CellStyleBits,
    pub(super) nw: CellStyleBits,
    pub(super) ne: CellStyleBits,
    pub(super) sw: CellStyleBits,
    pub(super) se: CellStyleBits,
    pub(super) borders: Option<BorderSet>,
    pub(super) row_band_size: u32,
    pub(super) col_band_size: u32,
}

impl Default for TableStyleDef {
    fn default() -> Self {
        Self {
            whole: CellStyleBits::default(),
            first_row: CellStyleBits::default(),
            last_row: CellStyleBits::default(),
            first_col: CellStyleBits::default(),
            last_col: CellStyleBits::default(),
            band1_h: CellStyleBits::default(),
            band2_h: CellStyleBits::default(),
            band1_v: CellStyleBits::default(),
            band2_v: CellStyleBits::default(),
            nw: CellStyleBits::default(),
            ne: CellStyleBits::default(),
            sw: CellStyleBits::default(),
            se: CellStyleBits::default(),
            borders: None,
            row_band_size: 1,
            col_band_size: 1,
        }
    }
}

pub(super) fn overlay_bits(dst: &mut CellStyleBits, src: &CellStyleBits) {
    match src.fill {
        FillSpec::Unset => {}
        other => dst.fill = other,
    }
    if src.bold.is_some() {
        dst.bold = src.bold;
    }
    if src.color.is_some() {
        dst.color = src.color;
    }
    if src.sz.is_some() {
        dst.sz = src.sz;
    }
    if src.fonts.is_some() {
        dst.fonts = src.fonts.clone();
    }
    if src.jc.is_some() {
        dst.jc = src.jc;
    }
}

pub(super) fn resolve_cell_style(
    def: &TableStyleDef,
    look: TableLook,
    r: usize,
    c: usize,
    n_rows: usize,
    n_cols: usize,
) -> CellStyleBits {
    let mut bits = def.whole.clone();
    let row_band = def.row_band_size.max(1) as usize;
    let col_band = def.col_band_size.max(1) as usize;
    if !look.no_h_band && n_rows > 0 {
        let start = if look.first_row { 1 } else { 0 };
        let end = if look.last_row && n_rows > start {
            n_rows - 1
        } else {
            n_rows
        };
        if r >= start && r < end && end > start {
            let band = (r - start) / row_band;
            if band.is_multiple_of(2) {
                overlay_bits(&mut bits, &def.band1_h);
            } else {
                overlay_bits(&mut bits, &def.band2_h);
            }
        }
    }
    if !look.no_v_band && n_cols > 0 {
        let start = if look.first_column { 1 } else { 0 };
        let end = if look.last_column && n_cols > start {
            n_cols - 1
        } else {
            n_cols
        };
        if c >= start && c < end && end > start {
            let band = (c - start) / col_band;
            if band.is_multiple_of(2) {
                overlay_bits(&mut bits, &def.band1_v);
            } else {
                overlay_bits(&mut bits, &def.band2_v);
            }
        }
    }
    // Official Word: firstCol/lastCol first, then firstRow/lastRow wins the corner
    // when no explicit nw/ne/sw/se tblStylePr is present.
    if look.first_column && c == 0 {
        overlay_bits(&mut bits, &def.first_col);
    }
    if look.last_column && n_cols > 0 && c + 1 == n_cols {
        overlay_bits(&mut bits, &def.last_col);
    }
    if look.first_row && r == 0 {
        overlay_bits(&mut bits, &def.first_row);
    }
    if look.last_row && n_rows > 0 && r + 1 == n_rows {
        overlay_bits(&mut bits, &def.last_row);
    }
    if look.first_row && look.first_column && r == 0 && c == 0 {
        overlay_bits(&mut bits, &def.nw);
    }
    if look.first_row && look.last_column && r == 0 && n_cols > 0 && c + 1 == n_cols {
        overlay_bits(&mut bits, &def.ne);
    }
    if look.last_row && look.first_column && n_rows > 0 && r + 1 == n_rows && c == 0 {
        overlay_bits(&mut bits, &def.sw);
    }
    if look.last_row
        && look.last_column
        && n_rows > 0
        && n_cols > 0
        && r + 1 == n_rows
        && c + 1 == n_cols
    {
        overlay_bits(&mut bits, &def.se);
    }
    bits
}

pub(super) fn parse_tbl_look(el: &Element) -> Result<TableLook, Error> {
    let from_val = |raw: &str| -> Result<TableLook, Error> {
        let bits = u32::from_str_radix(raw, 16).map_err(|_| unsupported())?;
        Ok(TableLook {
            first_row: bits & 0x0020 != 0,
            last_row: bits & 0x0040 != 0,
            first_column: bits & 0x0080 != 0,
            last_column: bits & 0x0100 != 0,
            no_h_band: bits & 0x0200 != 0,
            no_v_band: bits & 0x0400 != 0,
        })
    };
    let has_flag = el.attrs.iter().any(|(name, _)| {
        matches!(
            local_of(name),
            "firstRow" | "lastRow" | "firstColumn" | "lastColumn" | "noHBand" | "noVBand"
        )
    });
    if has_flag {
        let on = |key: &str, default: bool| -> Result<bool, Error> {
            match el.attr_local(key) {
                None => Ok(default),
                Some(v) => match v {
                    "1" | "true" | "on" => Ok(true),
                    "0" | "false" | "off" => Ok(false),
                    _ => Err(unsupported()),
                },
            }
        };
        Ok(TableLook {
            first_row: on("firstRow", true)?,
            last_row: on("lastRow", false)?,
            first_column: on("firstColumn", true)?,
            last_column: on("lastColumn", false)?,
            no_h_band: on("noHBand", false)?,
            no_v_band: on("noVBand", true)?,
        })
    } else if let Some(val) = el.attr_local("val") {
        from_val(val)
    } else {
        Ok(TableLook::word_default())
    }
}

pub(super) fn attr_has_theme(el: &Element) -> bool {
    el.attrs
        .iter()
        .any(|(name, _)| local_of(name).starts_with("theme"))
}

/// Official typo: when the package has a theme, `themeColor` wins over `val`
/// (Office default hlink 0000FF / folHlink 800080, typo-identical to the
/// same color written without themeColor). themeTint/themeShade use the same
/// HSL exact-fraction formula as themeFillTint/themeFillShade. When both tint
/// and shade are present, tint wins (either attribute order). A themeless
/// package is not given a host default theme. tint/shade without themeColor
/// stay NI.
pub(super) fn parse_run_color(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<[u8; 3], Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, _) in el.attrs.iter() {
        if !matches!(
            local_of(name),
            "val" | "color" | "themeColor" | "themeTint" | "themeShade"
        ) {
            return Err(unsupported());
        }
    }
    let tint = el.attr_local("themeTint");
    let shade = el.attr_local("themeShade");
    if let Some(name) = el.attr_local("themeColor") {
        let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
        let slot = theme_fill_slot(name).ok_or_else(unsupported)?;
        let mut rgb =
            crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot).ok_or_else(unsupported)?;
        if let Some(raw) = tint {
            rgb = theme_fill_tint(rgb, parse_uchar_hex(raw)?);
        } else if let Some(raw) = shade {
            rgb = theme_fill_shade(rgb, parse_uchar_hex(raw)?);
        }
        return Ok(rgb);
    }
    if tint.is_some() || shade.is_some() {
        return Err(unsupported());
    }
    let val = el.attr_local("val").unwrap_or("auto");
    if val.eq_ignore_ascii_case("auto") {
        Ok([0, 0, 0])
    } else {
        parse_rgb_hex(val)
    }
}

pub(super) fn theme_fill_slot(name: &str) -> Option<&'static str> {
    Some(match name {
        "dk1" | "dark1" | "text1" => "dk1",
        "lt1" | "light1" | "background1" => "lt1",
        "dk2" | "dark2" | "text2" => "dk2",
        "lt2" | "light2" | "background2" => "lt2",
        "accent1" => "accent1",
        "accent2" => "accent2",
        "accent3" => "accent3",
        "accent4" => "accent4",
        "accent5" => "accent5",
        "accent6" => "accent6",
        "hlink" | "hyperlink" => "hlink",
        "folHlink" | "followedHyperlink" => "folHlink",
        _ => return None,
    })
}

pub(super) fn parse_uchar_hex(raw: &str) -> Result<u8, Error> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 2 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(unsupported());
    }
    u8::from_str_radix(s, 16).map_err(|_| unsupported())
}

/// Official ExportAsFixedFormat border themeColor (run bdr / pBdr measured):
/// accent1..6 (+tint/shade) = scheme_slot_rgb / theme_fill_tint|shade; themeColor
/// wins over color; dk2/lt1/lt2/hlink/folHlink == auto black; tint/shade without
/// themeColor stay NI; themeless+themeColor NI.
/// Official ExportAsFixedFormat `w:u` color/themeColor (measured t460u):
/// accent1..6 (+tint/shade) paint scheme_slot_rgb / theme_fill_tint|shade;
/// themeColor wins over color. Long-form dark1/text1→dk1, dark2/text2→dk2,
/// light1/background1→lt1, light2/background2→lt2, hyperlink→hlink,
/// followedHyperlink→folHlink paint scheme. Short-form dk1/dk2/lt1/lt2/hlink/
/// folHlink inherit the run text color (tint/shade ignored). color=auto or
/// omitted inherits. None means inherit.
pub(super) fn resolve_underline_color(
    color: Option<&str>,
    theme_color: Option<&str>,
    theme_tint: Option<&str>,
    theme_shade: Option<&str>,
    theme: Option<(&Package, &str)>,
) -> Result<Option<[u8; 3]>, Error> {
    if let Some(name) = theme_color {
        if matches!(name, "dk1" | "dk2" | "lt1" | "lt2" | "hlink" | "folHlink") {
            return Ok(None);
        }
        let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
        let slot = match name {
            "accent1" | "accent2" | "accent3" | "accent4" | "accent5" | "accent6" => name,
            "dark1" | "text1" => "dk1",
            "dark2" | "text2" => "dk2",
            "light1" | "background1" => "lt1",
            "light2" | "background2" => "lt2",
            "hyperlink" => "hlink",
            "followedHyperlink" => "folHlink",
            _ => return Err(unsupported()),
        };
        let mut rgb =
            crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot).ok_or_else(unsupported)?;
        if let Some(raw) = theme_tint {
            rgb = theme_fill_tint(rgb, parse_uchar_hex(raw)?);
        } else if let Some(raw) = theme_shade {
            rgb = theme_fill_shade(rgb, parse_uchar_hex(raw)?);
        }
        return Ok(Some(rgb));
    }
    if theme_tint.is_some() || theme_shade.is_some() {
        return Err(unsupported());
    }
    match color {
        None => Ok(None),
        Some(raw) if raw.eq_ignore_ascii_case("auto") => Ok(None),
        Some(raw) => Ok(Some(parse_rgb_hex(raw)?)),
    }
}

pub(super) fn resolve_border_color(
    color: Option<&str>,
    theme_color: Option<&str>,
    theme_tint: Option<&str>,
    theme_shade: Option<&str>,
    theme: Option<(&Package, &str)>,
) -> Result<[u8; 3], Error> {
    if let Some(name) = theme_color {
        let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
        let slot = theme_fill_slot(name).ok_or_else(unsupported)?;
        let mut rgb = if matches!(slot, "dk2" | "lt1" | "lt2" | "hlink" | "folHlink") {
            [0_u8, 0, 0]
        } else {
            crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot).ok_or_else(unsupported)?
        };
        if let Some(raw) = theme_tint {
            rgb = theme_fill_tint(rgb, parse_uchar_hex(raw)?);
        } else if let Some(raw) = theme_shade {
            rgb = theme_fill_shade(rgb, parse_uchar_hex(raw)?);
        }
        return Ok(rgb);
    }
    if theme_tint.is_some() || theme_shade.is_some() {
        return Err(unsupported());
    }
    let color_raw = color.unwrap_or("auto");
    if color_raw.eq_ignore_ascii_case("auto") {
        Ok([0, 0, 0])
    } else {
        parse_rgb_hex(color_raw)
    }
}

/// Exact rational a/b in lowest terms, denominator > 0.
#[derive(Clone, Copy)]
pub(super) struct Frac {
    pub(super) n: i128,
    pub(super) d: i128,
}

pub(super) fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

impl Frac {
    pub(super) fn new(n: i128, d: i128) -> Self {
        assert!(d != 0);
        let (mut n, mut d) = (n, d);
        if d < 0 {
            n = -n;
            d = -d;
        }
        let g = gcd_i128(n, d);
        Self { n: n / g, d: d / g }
    }

    pub(super) fn from_u8_over_255(v: u8) -> Self {
        Self::new(i128::from(v), 255)
    }

    pub(super) fn zero() -> Self {
        Self { n: 0, d: 1 }
    }

    pub(super) fn one() -> Self {
        Self { n: 1, d: 1 }
    }

    pub(super) fn add(self, o: Self) -> Self {
        Self::new(self.n * o.d + o.n * self.d, self.d * o.d)
    }

    pub(super) fn sub(self, o: Self) -> Self {
        Self::new(self.n * o.d - o.n * self.d, self.d * o.d)
    }

    pub(super) fn mul(self, o: Self) -> Self {
        Self::new(self.n * o.n, self.d * o.d)
    }

    pub(super) fn rem_one(self) -> Self {
        Self::new(self.n.rem_euclid(self.d), self.d)
    }

    pub(super) fn cmp(self, o: Self) -> std::cmp::Ordering {
        (self.n * o.d).cmp(&(o.n * self.d))
    }

    pub(super) fn le(self, o: Self) -> bool {
        self.cmp(o) != std::cmp::Ordering::Greater
    }

    pub(super) fn lt(self, o: Self) -> bool {
        self.cmp(o) == std::cmp::Ordering::Less
    }

    pub(super) fn max(self, o: Self) -> Self {
        if self.lt(o) {
            o
        } else {
            self
        }
    }

    pub(super) fn min(self, o: Self) -> Self {
        if self.lt(o) {
            self
        } else {
            o
        }
    }

    pub(super) fn clamp01(self) -> Self {
        self.max(Self::zero()).min(Self::one())
    }

    /// Word-measured typo: truncate (floor for non-negative) of channel*255.
    pub(super) fn trunc_times_255(self) -> u8 {
        let n = self.n * 255;
        let q = if n >= 0 {
            n / self.d
        } else {
            -((n.abs() + self.d - 1) / self.d)
        };
        q.clamp(0, 255) as u8
    }

    /// Official DrawingML lumMod/lumOff (t598): round channel*255 (half up).
    /// blue L=1/4 → 127.5 → 128 (=#000080), not trunc 127.
    pub(super) fn round_times_255(self) -> u8 {
        let n = self.n * 255;
        let q = if n >= 0 {
            (n + self.d / 2) / self.d
        } else {
            -((n.abs() + self.d / 2) / self.d)
        };
        q.clamp(0, 255) as u8
    }
}

/// Official typo (ECMA-376 17.18.40, exact rationals, channel truncate):
/// HSL L' = L * (shade/255). shade=FF is identity; 00 is black.
pub(super) fn theme_fill_shade(rgb: [u8; 3], shade: u8) -> [u8; 3] {
    let (h, lum, sat) = rgb_to_hsl_exact(rgb);
    hsl_to_rgb_trunc(h, lum.mul(Frac::from_u8_over_255(shade)), sat)
}

/// Official typo: HSL L' = L * t + (1-t), t = tint/255. tint=FF is identity; 00 is white.
pub(super) fn theme_fill_tint(rgb: [u8; 3], tint: u8) -> [u8; 3] {
    let (h, lum, sat) = rgb_to_hsl_exact(rgb);
    let t = Frac::from_u8_over_255(tint);
    hsl_to_rgb_trunc(h, lum.mul(t).add(Frac::one().sub(t)), sat)
}

pub(super) fn rgb_to_hsl_exact(rgb: [u8; 3]) -> (Frac, Frac, Frac) {
    let rf = Frac::from_u8_over_255(rgb[0]);
    let gf = Frac::from_u8_over_255(rgb[1]);
    let bf = Frac::from_u8_over_255(rgb[2]);
    let hi = rf.max(gf).max(bf);
    let lo = rf.min(gf).min(bf);
    let lum = hi.add(lo).mul(Frac::new(1, 2));
    if hi.cmp(lo) == std::cmp::Ordering::Equal {
        return (Frac::zero(), lum, Frac::zero());
    }
    let span = hi.sub(lo);
    let sat = if lum.le(Frac::new(1, 2)) {
        let den = hi.add(lo);
        Frac::new(span.n * den.d, span.d * den.n)
    } else {
        let den = Frac::new(2, 1).sub(hi).sub(lo);
        Frac::new(span.n * den.d, span.d * den.n)
    };
    let hue = if hi.cmp(rf) == std::cmp::Ordering::Equal {
        Frac::new((gf.n * bf.d - bf.n * gf.d) * span.d, gf.d * bf.d * span.n)
    } else if hi.cmp(gf) == std::cmp::Ordering::Equal {
        Frac::new(2, 1).add(Frac::new(
            (bf.n * rf.d - rf.n * bf.d) * span.d,
            bf.d * rf.d * span.n,
        ))
    } else {
        Frac::new(4, 1).add(Frac::new(
            (rf.n * gf.d - gf.n * rf.d) * span.d,
            rf.d * gf.d * span.n,
        ))
    };
    (hue.mul(Frac::new(1, 6)).rem_one(), lum, sat)
}

pub(super) fn hue_to_channel(m1: Frac, m2: Frac, hue: Frac) -> Frac {
    let hue = hue.rem_one();
    let sixth = Frac::new(1, 6);
    let half = Frac::new(1, 2);
    let two_thirds = Frac::new(2, 3);
    if hue.lt(sixth) {
        m1.add(m2.sub(m1).mul(Frac::new(6, 1)).mul(hue))
    } else if hue.lt(half) {
        m2
    } else if hue.lt(two_thirds) {
        m1.add(m2.sub(m1).mul(two_thirds.sub(hue)).mul(Frac::new(6, 1)))
    } else {
        m1
    }
}

pub(super) fn hsl_to_rgb_trunc(h: Frac, lum: Frac, s: Frac) -> [u8; 3] {
    hsl_to_rgb_with(h, lum, s, true)
}

/// Official DrawingML (t598): same HSL path as trunc, but round channel*255.
pub(super) fn hsl_to_rgb_round(h: Frac, lum: Frac, s: Frac) -> [u8; 3] {
    hsl_to_rgb_with(h, lum, s, false)
}

fn hsl_to_rgb_with(h: Frac, lum: Frac, s: Frac, trunc: bool) -> [u8; 3] {
    let lum = lum.clamp01();
    let channels = if s.cmp(Frac::zero()) == std::cmp::Ordering::Equal {
        [lum, lum, lum]
    } else {
        let half = Frac::new(1, 2);
        let m2 = if lum.le(half) {
            lum.mul(Frac::one().add(s))
        } else {
            lum.add(s).sub(lum.mul(s))
        };
        let m1 = lum.mul(Frac::new(2, 1)).sub(m2);
        [
            hue_to_channel(m1, m2, h.add(Frac::new(1, 3))),
            hue_to_channel(m1, m2, h),
            hue_to_channel(m1, m2, h.sub(Frac::new(1, 3))),
        ]
    };
    if trunc {
        [
            channels[0].trunc_times_255(),
            channels[1].trunc_times_255(),
            channels[2].trunc_times_255(),
        ]
    } else {
        [
            channels[0].round_times_255(),
            channels[1].round_times_255(),
            channels[2].round_times_255(),
        ]
    }
}

pub(super) fn parse_theme_fill(
    pkg: &Package,
    doc_part: &str,
    shd: &Element,
) -> Result<Option<[u8; 3]>, Error> {
    let Some(name) = shd.attr_local("themeFill") else {
        return Ok(None);
    };
    let tint = shd.attr_local("themeFillTint");
    let shade = shd.attr_local("themeFillShade");
    let slot = theme_fill_slot(name).ok_or_else(unsupported)?;
    let rgb = crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot).ok_or_else(unsupported)?;
    // Official typo: when both tint and shade are present, tint wins
    // (either attribute order) on cells, paragraph shd, and run colors.
    if let Some(raw) = tint {
        return Ok(Some(theme_fill_tint(rgb, parse_uchar_hex(raw)?)));
    }
    if let Some(raw) = shade {
        return Ok(Some(theme_fill_shade(rgb, parse_uchar_hex(raw)?)));
    }
    Ok(Some(rgb))
}

/// Official tc shd stripe/cross (t580 tc-diag): same 8x8 page-absolute Pattern
/// as paragraph/run shd. Returns None when val is not a stripe/cross so the
/// solid/pct path stays unchanged. Theme attributes on a pattern stay NI.
pub(super) fn parse_tc_stripe_shd(
    shd: &Element,
) -> Result<Option<([u8; 8], [u8; 3], [u8; 3])>, Error> {
    if shd.element_children().next().is_some() {
        return Ok(None);
    }
    let mut val = None;
    let mut color = None;
    let mut fill = None;
    let mut theme = false;
    for (name, value) in shd.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "color" => color = Some(value.as_str()),
            "fill" => fill = Some(value.as_str()),
            "themeFill" | "themeFillTint" | "themeFillShade" | "themeColor" | "themeTint"
            | "themeShade" => theme = true,
            _ => return Ok(None),
        }
    }
    let Some(val) = val else {
        return Ok(None);
    };
    let Some(mask) = shd_stripe_mask(val) else {
        return Ok(None);
    };
    if theme {
        return Err(unsupported());
    }
    let fg = shd_resolve_color_attr(color)?;
    let bg = shd_resolve_fill_attr(fill)?.unwrap_or([255, 255, 255]);
    Ok(Some((mask, fg, bg)))
}

pub(super) fn parse_style_fill(
    pkg: &Package,
    doc_part: &str,
    shd: &Element,
) -> Result<FillSpec, Error> {
    // Official ExportAsFixedFormat (t580): clear uses fill; solid uses color
    // (auto/omit=black); pct* blend fill(auto/omit=white) with color via locked
    // ink weights. Prior solid≡fill mismatched official solid=color.
    if let Some(rgb) = parse_theme_fill(pkg, doc_part, shd)? {
        return Ok(FillSpec::Solid(rgb));
    }
    if attr_has_theme(shd) {
        return Err(unsupported());
    }
    if shd.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    let mut color = None;
    let mut fill = None;
    for (name, value) in shd.attrs.iter() {
        match local_of(name) {
            "val" => {
                if val.is_some() {
                    return Err(unsupported());
                }
                val = Some(value.as_str());
            }
            "color" => color = Some(value.as_str()),
            "fill" => fill = Some(value.as_str()),
            // theme* handled above; unexpected attrs stay NI.
            _ => return Err(unsupported()),
        }
    }
    let val = val.unwrap_or("clear");
    match val {
        "nil" | "none" => Ok(FillSpec::Auto),
        "clear" => match shd_resolve_fill_attr(fill)? {
            None => Ok(FillSpec::Auto),
            Some(rgb) => Ok(FillSpec::Solid(rgb)),
        },
        _ => {
            let Some(ink) = shd_pattern_ink(val) else {
                return Err(unsupported());
            };
            let fg = shd_resolve_color_attr(color)?;
            let bg = if val == "solid" {
                [255, 255, 255]
            } else {
                shd_resolve_fill_attr(fill)?.unwrap_or([255, 255, 255])
            };
            Ok(FillSpec::Solid(shd_blend_rgb(bg, fg, ink)))
        }
    }
}

pub(super) fn parse_border_edge(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<BorderEdge, Error> {
    // Official ExportAsFixedFormat tblBorders/tcBorders: same themeColor +
    // thick|outset|inset≡single contract as run bdr / pBdr / pgBorders
    // (measured t457u zero-pixel theme↔hex / thick↔single).
    let mut val = None;
    let mut color = None;
    let mut theme_color = None;
    let mut theme_tint = None;
    let mut theme_shade = None;
    let mut sz = None;
    let mut space = None;
    let mut shadow = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "color" => color = Some(value.as_str()),
            "themeColor" => theme_color = Some(value.as_str()),
            "themeTint" => theme_tint = Some(value.as_str()),
            "themeShade" => theme_shade = Some(value.as_str()),
            "sz" => sz = Some(value.as_str()),
            "space" => space = Some(value.as_str()),
            // Official ExportAsFixedFormat (t461u/t577): shadow=0|false|off ≡ omitted
            // (zero-px). shadow=1|true|on on solid tblBorders: main left/top +sz,
            // right/bottom +sz L, plus extra left strip at original left (t577).
            // dash/compound/threeD+shadow stay NI. 1-cell tc solid shadow (t579).
            // frame=0|1|false|true|off|on ≡ omitted (zero-px); accept as no-op.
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
    let val = val.unwrap_or("nil");
    if val == "nil" || val == "none" {
        if color.is_some()
            || theme_color.is_some()
            || theme_tint.is_some()
            || theme_shade.is_some()
            || sz.is_some()
            || space.is_some()
        {
            return Err(unsupported());
        }
        return Ok(BorderEdge::off());
    }
    // Official ExportAsFixedFormat (t574/t576): dashed/* reuse run-bdr dash
    // cycles on 1px strokes; double/triple/thinThick* reuse invent-free run-bdr
    // band pads and concentric strokes (pad=space+N*sz; extra=pad-sz grows
    // layout). Official (t605): wave/doubleWave/dashDotStroked on tblBorders
    // reuse run border-art stamps (1-cell outer box). threeD* stay as below.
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
    let sz_raw = sz.unwrap_or("4");
    let sz_eighths: i64 = sz_raw.parse().map_err(|_| unsupported())?;
    // Official 96 dpi single/thick/outset/inset at sz=4 (1/2 pt) and sz=6
    // (3/4 pt) are both ~1 px. Thickness beyond the 1 px line is table-line
    // AA and is not invented.
    if sz_eighths <= 0 {
        return Err(unsupported());
    }
    if let Some(raw) = space {
        let space_pt: i64 = raw.parse().map_err(|_| unsupported())?;
        if space_pt < 0 {
            return Err(unsupported());
        }
    }
    let sz_twip = sz_eighths.saturating_mul(20) / 8;
    if sz_twip <= 0 {
        return Err(unsupported());
    }
    let rgb = resolve_border_color(color, theme_color, theme_tint, theme_shade, theme)?;
    // Official (t576): threeD* shade table locked for black/auto only; other
    // colors use a different lighten/darken curve not yet invent-free.
    if matches!(
        kind,
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
    ) && rgb != [0, 0, 0]
    {
        return Err(unsupported());
    }
    // Official (t577/t604): tbl/tcBorders shadow unlocked for solid|dashed
    // (thick/outset/inset == solid). tblBorders wave+shadow is validated in
    // parse_border_set; tcBorders wave+shadow stays NI there.
    if shadow
        && !matches!(
            kind,
            RunBorderKind::Solid | RunBorderKind::Dashed | RunBorderKind::Wave
        )
    {
        return Err(unsupported());
    }
    Ok(BorderEdge {
        on: true,
        color: rgb,
        sz_twip,
        kind,
        shadow,
    })
}

pub(super) fn parse_border_set(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<BorderSet, Error> {
    let mut set = BorderSet::all_off();
    for b in el.element_children() {
        let edge = parse_border_edge(b, theme)?;
        match b.local_name() {
            "top" => set.top = edge,
            "left" | "start" => set.left = edge,
            "bottom" => set.bottom = edge,
            "right" | "end" => set.right = edge,
            "insideH" => set.inside_h = edge,
            "insideV" => set.inside_v = edge,
            // Official ExportAsFixedFormat (t575u): tblBorders tl2br|tr2bl on
            // ≡ omitted (zero-px) on 1-cell and 2x2 Hello tables. Do not invent
            // table-level diagonal paint; tcBorders diagonals paint separately.
            "tl2br" | "tr2bl" => {}
            _ => return Err(unsupported()),
        }
    }
    // Official (t577): tblBorders shadow requires all four outer solid edges
    // on with matching sz/color/shadow; insideH/V shadow unmeasured → NI.
    let outer = [set.top, set.left, set.bottom, set.right];
    let any_shadow = outer.iter().any(|e| e.shadow) || set.inside_h.shadow || set.inside_v.shadow;
    if any_shadow {
        if set.inside_h.shadow || set.inside_v.shadow {
            return Err(unsupported());
        }
        if !outer.iter().all(|e| e.on && e.shadow) {
            return Err(unsupported());
        }
        let sample = set.top;
        // Official (t605 XPS@96): tblBorders wave on all four outer sides with
        // shadow paints the wave frame shifted down by one art band, black
        // shadow strips inside the left wave, outside the right wave and below
        // the bottom wave. Other wave-family kinds with shadow stay NI.
        if !outer.iter().all(|e| {
            e.kind == sample.kind
                && e.sz_twip == sample.sz_twip
                && e.color == sample.color
                && matches!(e.kind, RunBorderKind::Solid | RunBorderKind::Wave)
        }) {
            return Err(unsupported());
        }
    }
    Ok(set)
}

pub(super) fn parse_style_rpr(rpr: &Element, bits: &mut CellStyleBits) -> Result<(), Error> {
    let mut sz = bits.sz.unwrap_or(DEFAULT_SZ);
    let mut fonts = bits.fonts.clone().unwrap_or_default();
    let mut color = bits.color.unwrap_or([0, 0, 0]);
    let mut color_set = bits.color.is_some();
    let mut bold = bits.bold.unwrap_or(false);
    let mut bold_set = bits.bold.is_some();
    let mut italic = bits.italic.unwrap_or(false);
    let mut italic_set = bits.italic.is_some();
    let mut sz_set = bits.sz.is_some();
    let mut fonts_set = bits.fonts.is_some();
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
        None,
    )?;
    if caps
        || spacing_twip != 0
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
        || run_bdr.is_some()
        || fonts.cs_on
    {
        return Err(unsupported());
    }
    if bold_set {
        bits.bold = Some(bold);
    }
    if italic_set {
        bits.italic = Some(italic);
    }
    if color_set {
        bits.color = Some(color);
    }
    // 样式里出现 sz / rFonts 即覆盖。
    let mut saw_sz = false;
    let mut saw_fonts = false;
    for child in rpr.element_children() {
        match child.local_name() {
            "sz" | "szCs" => saw_sz = true,
            "rFonts" => saw_fonts = true,
            _ => {}
        }
    }
    if saw_sz {
        bits.sz = Some(sz);
    }
    if saw_fonts {
        bits.fonts = Some(fonts);
    }
    Ok(())
}

pub(super) fn parse_style_ppr_jc(ppr: &Element, bits: &mut CellStyleBits) -> Result<(), Error> {
    if let Some(jc) = ppr.child_by_local("jc") {
        bits.jc = Some(parse_jc_val(jc.attr_local("val").unwrap_or("left"))?);
    }
    Ok(())
}

pub(super) fn parse_jc_val(val: &str) -> Result<AlignPara, Error> {
    match val {
        "left" | "start" => Ok(AlignPara::Left),
        // Official ExportAsFixedFormat (t466u/t467u): medium/low/highKashida
        // and thaiDistribute on short Latin Hello are zero-px vs left; map to
        // Left, no invent.
        "mediumKashida" | "lowKashida" | "highKashida" | "thaiDistribute" => Ok(AlignPara::Left),
        "center" => Ok(AlignPara::Center),
        "right" | "end" => Ok(AlignPara::Right),
        "both" => Ok(AlignPara::Both),
        "distribute" => Ok(AlignPara::Distribute),
        _ => Err(unsupported()),
    }
}

pub(super) fn apply_style_pr(
    pkg: &Package,
    doc_part: &str,
    el: &Element,
    bits: &mut CellStyleBits,
    mut borders: Option<&mut Option<BorderSet>>,
    apply_fill: bool,
) -> Result<(), Error> {
    match el.local_name() {
        "tblPr" => {
            for p in el.element_children() {
                match p.local_name() {
                    "tblBorders" => {
                        if let Some(slot) = borders.as_mut() {
                            **slot = Some(parse_border_set(p, Some((pkg, doc_part)))?);
                        }
                    }
                    "shd" => {
                        let fill = parse_style_fill(pkg, doc_part, p)?;
                        if apply_fill {
                            bits.fill = fill;
                        }
                    }
                    "tblStyleRowBandSize"
                    | "tblStyleColBandSize"
                    | "tblW"
                    | "tblInd"
                    | "tblLayout"
                    | "tblCellMar"
                    | "jc"
                    | "tblLook"
                    | "tblOverlap" => {}
                    _ => {}
                }
            }
        }
        "tcPr" => {
            for p in el.element_children() {
                match p.local_name() {
                    "shd" => {
                        let fill = parse_style_fill(pkg, doc_part, p)?;
                        if apply_fill {
                            bits.fill = fill;
                        }
                    }
                    "tcBorders" => {
                        // 条件单元格边框本切片不画，避免假称完整。Direct
                        // tblBorders/tcBorders theme is unlocked via
                        // parse_border_edge; style tcBorders stay unpainted.
                        let _ = p;
                    }
                    "tcW" | "tcMar" | "vAlign" | "cnfStyle" | "gridSpan" | "vMerge" | "noWrap"
                    | "textDirection" | "tcFitText" | "hideMark" => {}
                    _ => {}
                }
            }
        }
        "pPr" => parse_style_ppr_jc(el, bits)?,
        "rPr" => parse_style_rpr(el, bits)?,
        "trPr" => {}
        _ => {}
    }
    Ok(())
}

pub(super) fn apply_table_style_el(
    pkg: &Package,
    doc_part: &str,
    def: &mut TableStyleDef,
    style: &Element,
) -> Result<(), Error> {
    for child in style.element_children() {
        match child.local_name() {
            "name" | "basedOn" | "next" | "link" | "autoRedefine" | "hidden" | "uiPriority"
            | "semiHidden" | "unhideWhenUsed" | "qFormat" | "locked" | "personal"
            | "personalCompose" | "personalReply" | "rsid" | "aliases" => {}
            "tblPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "tblStyleRowBandSize" => {
                            let raw = p.attr_local("val").ok_or_else(unsupported)?;
                            let n: u32 = raw.parse().map_err(|_| unsupported())?;
                            if n == 0 {
                                return Err(unsupported());
                            }
                            def.row_band_size = n;
                        }
                        "tblStyleColBandSize" => {
                            let raw = p.attr_local("val").ok_or_else(unsupported)?;
                            let n: u32 = raw.parse().map_err(|_| unsupported())?;
                            if n == 0 {
                                return Err(unsupported());
                            }
                            def.col_band_size = n;
                        }
                        "tblBorders" => {
                            def.borders = Some(parse_border_set(p, Some((pkg, doc_part)))?)
                        }
                        "shd" => def.whole.fill = parse_style_fill(pkg, doc_part, p)?,
                        _ => {}
                    }
                }
            }
            "trPr" => {}
            "tcPr" => apply_style_pr(
                pkg,
                doc_part,
                child,
                &mut def.whole,
                Some(&mut def.borders),
                true,
            )?,
            "pPr" => apply_style_pr(pkg, doc_part, child, &mut def.whole, None, true)?,
            "rPr" => apply_style_pr(pkg, doc_part, child, &mut def.whole, None, true)?,
            "tblStylePr" => {
                let ty = child.attr_local("type").ok_or_else(unsupported)?;
                let is_whole = ty == "wholeTable";
                let bits = match ty {
                    "wholeTable" => &mut def.whole,
                    "firstRow" => &mut def.first_row,
                    "lastRow" => &mut def.last_row,
                    "firstCol" | "firstColumn" => &mut def.first_col,
                    "lastCol" | "lastColumn" => &mut def.last_col,
                    "band1Horz" => &mut def.band1_h,
                    "band2Horz" => &mut def.band2_h,
                    "band1Vert" => &mut def.band1_v,
                    "band2Vert" => &mut def.band2_v,
                    "nwCell" => &mut def.nw,
                    "neCell" => &mut def.ne,
                    "swCell" => &mut def.sw,
                    "seCell" => &mut def.se,
                    _ => return Err(unsupported()),
                };
                for p in child.element_children() {
                    if is_whole {
                        // Official typo: tblStylePr type=wholeTable does not paint
                        // cell fill; style-root tcPr and firstRow/etc. do.
                        // Still parse shd so unmeasured attrs stay NI.
                        apply_style_pr(pkg, doc_part, p, bits, Some(&mut def.borders), false)?;
                    } else {
                        apply_style_pr(pkg, doc_part, p, bits, None, true)?;
                    }
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

pub(super) fn load_table_style(
    pkg: &Package,
    doc_part: &str,
    style_id: &str,
) -> Result<TableStyleDef, Error> {
    let part = styles::styles_part(pkg, doc_part)?.ok_or_else(unsupported)?;
    let doc = xml::parse(pkg.get(&part)?)?;
    let mut chain: Vec<&Element> = Vec::new();
    let mut cur = style_id.to_string();
    for _ in 0..16 {
        let el = styles::find_style(&doc.root, &cur).ok_or_else(unsupported)?;
        if el.attr_local("type") != Some("table") {
            return Err(unsupported());
        }
        if chain
            .iter()
            .any(|s| s.attr_local("styleId") == Some(cur.as_str()))
        {
            return Err(unsupported());
        }
        chain.push(el);
        match el
            .child_by_local("basedOn")
            .and_then(|e| e.attr_local("val"))
        {
            Some(base) if !base.is_empty() => cur = base.to_string(),
            _ => break,
        }
    }
    chain.reverse();
    let mut def = TableStyleDef::default();
    for el in chain {
        apply_table_style_el(pkg, doc_part, &mut def, el)?;
    }
    Ok(def)
}

pub(super) fn apply_style_to_cell(cell: &mut PendingCellBuild, bits: &CellStyleBits) {
    if cell.fill.is_none() {
        match bits.fill {
            FillSpec::Solid(rgb) => cell.fill = Some(rgb),
            FillSpec::Auto | FillSpec::Unset => {}
        }
    }
    for para in &mut cell.paras {
        match para {
            CellPara::Text(text) => {
                if !text.bold_set {
                    if let Some(bold) = bits.bold {
                        text.bold = bold;
                    }
                }
                if !text.italic_set {
                    if let Some(italic) = bits.italic {
                        text.italic = italic;
                    }
                }
                if !text.color_set {
                    if let Some(color) = bits.color {
                        text.color = color;
                    }
                }
                if !text.sz_set {
                    if let Some(sz) = bits.sz {
                        text.sz = sz;
                    }
                }
                if !text.fonts_set {
                    if let Some(fonts) = bits.fonts.clone() {
                        text.fonts = fonts;
                    }
                }
                if text.jc.is_none() {
                    text.jc = bits.jc;
                }
            }
            CellPara::Mixed(mixed) => {
                for part in &mut mixed.parts {
                    if let InlinePart::Text {
                        bold,
                        bold_set,
                        italic,
                        italic_set,
                        color,
                        color_set,
                        sz,
                        sz_set,
                        fonts,
                        fonts_set,
                        ..
                    }
                    | InlinePart::Field {
                        bold,
                        bold_set,
                        italic,
                        italic_set,
                        color,
                        color_set,
                        sz,
                        sz_set,
                        fonts,
                        fonts_set,
                        ..
                    } = part
                    {
                        if !*bold_set {
                            if let Some(v) = bits.bold {
                                *bold = v;
                            }
                        }
                        if !*italic_set {
                            if let Some(v) = bits.italic {
                                *italic = v;
                            }
                        }
                        if !*color_set {
                            if let Some(v) = bits.color {
                                *color = v;
                            }
                        }
                        if !*sz_set {
                            if let Some(v) = bits.sz {
                                *sz = v;
                            }
                        }
                        if !*fonts_set {
                            if let Some(v) = bits.fonts.clone() {
                                *fonts = v;
                            }
                        }
                    }
                }
            }
            CellPara::Empty(_)
            | CellPara::Image(_)
            | CellPara::InCellFloat { .. }
            | CellPara::Table(_) => {}
        }
    }
}

/// 把每行的单元格映射到网格列，校验 gridSpan 之和，并解析 vMerge 延续到 restart。
pub(super) fn normalize_merges(
    rows: &[PendingRowBuild],
    n_cols: usize,
) -> Result<Vec<MergeRect>, Error> {
    if rows.is_empty() || n_cols == 0 {
        return Err(unsupported());
    }
    let n_rows = rows.len();
    let mut owner: Vec<Vec<Option<(usize, usize)>>> = vec![vec![None; n_cols]; n_rows];
    let mut starts: Vec<(usize, usize, usize)> = Vec::new(); // r0, c0, c1
    for (ri, row) in rows.iter().enumerate() {
        let mut ci = 0usize;
        for cell in &row.cells {
            let span = cell.grid_span as usize;
            if span == 0 || ci + span > n_cols {
                return Err(unsupported());
            }
            let c0 = ci;
            let c1 = ci + span;
            match cell.v_merge {
                Some(VMerge::Continue) => {
                    if cell_has_visible_text(&cell.paras) {
                        return Err(unsupported());
                    }
                    if ri == 0 {
                        return Err(unsupported());
                    }
                    let (or, oc) = owner[ri - 1][c0].ok_or_else(unsupported)?;
                    let origin = origin_cell_at(rows, or, oc)?;
                    if origin.grid_span as usize != span {
                        return Err(unsupported());
                    }
                    if origin.v_merge == Some(VMerge::Continue) {
                        return Err(unsupported());
                    }
                    for c in c0..c1 {
                        if owner[ri][c].is_some() {
                            return Err(unsupported());
                        }
                        // 延续必须与上一行同一 origin 且列对齐。
                        if owner[ri - 1][c] != Some((or, oc)) {
                            return Err(unsupported());
                        }
                        owner[ri][c] = Some((or, oc));
                    }
                }
                Some(VMerge::Restart) | None => {
                    for c in c0..c1 {
                        if owner[ri][c].is_some() {
                            return Err(unsupported());
                        }
                        owner[ri][c] = Some((ri, c0));
                    }
                    starts.push((ri, c0, c1));
                }
            }
            ci = c1;
        }
        if ci != n_cols {
            return Err(unsupported());
        }
    }
    if owner.iter().any(|row| row.iter().any(|c| c.is_none())) {
        return Err(unsupported());
    }
    let mut merges = Vec::new();
    for (r0, c0, c1) in starts {
        let mut r1 = r0 + 1;
        for r in r0 + 1..n_rows {
            if (c0..c1).all(|c| owner[r][c] == Some((r0, c0))) {
                r1 = r + 1;
            } else {
                break;
            }
        }
        merges.push(MergeRect { r0, c0, r1, c1 });
    }
    Ok(merges)
}

pub(super) fn origin_cell_at(
    rows: &[PendingRowBuild],
    r: usize,
    c: usize,
) -> Result<&PendingCellBuild, Error> {
    let row = rows.get(r).ok_or_else(unsupported)?;
    let mut ci = 0usize;
    for cell in &row.cells {
        let next = ci + cell.grid_span as usize;
        if ci == c {
            return Ok(cell);
        }
        ci = next;
    }
    Err(unsupported())
}

pub(super) fn origin_cell_at_mut(
    rows: &mut [PendingRowBuild],
    r: usize,
    c: usize,
) -> Result<&mut PendingCellBuild, Error> {
    let row = rows.get_mut(r).ok_or_else(unsupported)?;
    let mut ci = 0usize;
    for cell in &mut row.cells {
        let next = ci + cell.grid_span as usize;
        if ci == c {
            return Ok(cell);
        }
        ci = next;
    }
    Err(unsupported())
}

pub(super) fn cell_has_visible_text(paras: &[CellPara]) -> bool {
    paras.iter().any(|p| match p {
        CellPara::Text(t) => !t.text.is_empty(),
        CellPara::Empty(_) => false,
        CellPara::Image(_)
        | CellPara::InCellFloat { .. }
        | CellPara::Mixed(_)
        | CellPara::Table(_) => true,
    })
}

pub(super) fn merge_covers_h(merges: &[MergeRect], y_index: usize, col: usize) -> bool {
    merges
        .iter()
        .any(|m| m.r0 < y_index && y_index < m.r1 && m.c0 <= col && col < m.c1)
}

pub(super) fn merge_covers_v(merges: &[MergeRect], x_index: usize, row: usize) -> bool {
    merges
        .iter()
        .any(|m| m.c0 < x_index && x_index < m.c1 && m.r0 <= row && row < m.r1)
}

pub(super) fn col_span_width(col_widths: &[i64], c0: usize, c1: usize) -> Result<i64, Error> {
    if c1 <= c0 || c1 > col_widths.len() {
        return Err(unsupported());
    }
    Ok(col_widths[c0..c1]
        .iter()
        .copied()
        .fold(0i64, i64::saturating_add))
}

pub(super) fn row_span_height(row_heights: &[i64], r0: usize, r1: usize) -> Result<i64, Error> {
    if r1 <= r0 || r1 > row_heights.len() {
        return Err(unsupported());
    }
    Ok(row_heights[r0..r1]
        .iter()
        .copied()
        .fold(0i64, i64::saturating_add))
}

pub(super) const MAX_TABLE_NEST: u32 = 10;

/// Official ExportAsFixedFormat (t495): `tcBorders` edge `val=none` with
/// `sz=0 space=0 color=auto` is typo-identical to omitted (inherit tblBorders).
/// Bare `nil`/`none` still mean off (suppress). Other attr mixes stay NI.
pub(super) fn tc_border_none_sz0_inherit(el: &Element) -> bool {
    let mut val = None;
    let mut sz = None;
    let mut space = None;
    let mut color = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "sz" => sz = Some(value.as_str()),
            "space" => space = Some(value.as_str()),
            "color" => color = Some(value.as_str()),
            _ => return false,
        }
    }
    val == Some("none") && sz == Some("0") && space == Some("0") && color == Some("auto")
}

pub(super) fn parse_cell_borders(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<CellBorderSides, Error> {
    let mut sides = CellBorderSides::default();
    for c in el.element_children() {
        match c.local_name() {
            "top" => {
                if !tc_border_none_sz0_inherit(c) {
                    let edge = parse_border_edge(c, theme)?;
                    // Official (t579/t604): solid|dashed tcBorders shadow on 1-cell ≡ tbl
                    // shadow; validated at table finalize. Other kinds stay NI.
                    if edge.shadow
                        && !matches!(edge.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                    {
                        return Err(unsupported());
                    }
                    sides.top = Some(edge);
                }
            }
            "left" | "start" => {
                if !tc_border_none_sz0_inherit(c) {
                    let edge = parse_border_edge(c, theme)?;
                    if edge.shadow
                        && !matches!(edge.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                    {
                        return Err(unsupported());
                    }
                    sides.left = Some(edge);
                }
            }
            "bottom" => {
                if !tc_border_none_sz0_inherit(c) {
                    let edge = parse_border_edge(c, theme)?;
                    if edge.shadow
                        && !matches!(edge.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                    {
                        return Err(unsupported());
                    }
                    sides.bottom = Some(edge);
                }
            }
            "right" | "end" => {
                if !tc_border_none_sz0_inherit(c) {
                    let edge = parse_border_edge(c, theme)?;
                    if edge.shadow
                        && !matches!(edge.kind, RunBorderKind::Solid | RunBorderKind::Dashed)
                    {
                        return Err(unsupported());
                    }
                    sides.right = Some(edge);
                }
            }
            "insideH" | "insideV" => {
                // 格内内框不是正交四边；官方未单独测量开边，开则仍 NI，nil/none 忽略。
                // Official (t495): none sz=0 space=0 color=auto ≡ omitted.
                if tc_border_none_sz0_inherit(c) {
                    continue;
                }
                if parse_border_edge(c, theme)?.on {
                    return Err(unsupported());
                }
            }
            "tl2br" => {
                if !tc_border_none_sz0_inherit(c) {
                    let mut edge = parse_border_edge(c, theme)?;
                    // Official (t575u/t578): solid + dash-family diagonals paint;
                    // compound/threeD stay NI.
                    // Official (t616 PDF@96): shadow on diagonal is zero-effect.
                    if edge.shadow {
                        edge.shadow = false;
                    }
                    if edge.on
                        && super::borders_controls::page_bdr_dash_cycle(edge.kind).is_none()
                        && edge.kind != RunBorderKind::Solid
                    {
                        return Err(unsupported());
                    }
                    sides.tl2br = Some(edge);
                }
            }
            "tr2bl" => {
                if !tc_border_none_sz0_inherit(c) {
                    let mut edge = parse_border_edge(c, theme)?;
                    if edge.shadow {
                        edge.shadow = false;
                    }
                    if edge.on
                        && super::borders_controls::page_bdr_dash_cycle(edge.kind).is_none()
                        && edge.kind != RunBorderKind::Solid
                    {
                        return Err(unsupported());
                    }
                    sides.tr2bl = Some(edge);
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(sides)
}
