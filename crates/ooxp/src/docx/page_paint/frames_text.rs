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

pub(super) fn parse_para_frame(el: &Element) -> Result<Option<ParaFrame>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut wrap = None;
    let mut w_twip = None;
    let mut h_twip = None;
    let mut h_space = None;
    let mut v_space = None;
    let mut x_twip = None;
    let mut y_twip = None;
    let mut h_anchor = None;
    let mut v_anchor = None;
    let mut x_align = None;
    let mut y_align = None;
    let mut anchor_lock = None;
    let mut h_rule = None;
    let mut drop_cap = None;
    let mut lines = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "dropCap" => {
                if drop_cap.is_some() {
                    return Err(unsupported());
                }
                drop_cap = Some(match value.as_str() {
                    "none" | "drop" | "margin" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            "lines" => {
                if lines.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n <= 0 {
                    return Err(unsupported());
                }
                lines = Some(n);
            }
            "wrap" => {
                if wrap.is_some() {
                    return Err(unsupported());
                }
                wrap = Some(match value.as_str() {
                    "around" | "auto" | "tight" | "through" => FrameWrap::Around,
                    "notBeside" => FrameWrap::NotBeside,
                    "none" => FrameWrap::None,
                    _ => return Err(unsupported()),
                });
            }
            "w" => {
                if w_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n <= 0 {
                    return Err(unsupported());
                }
                w_twip = Some(n);
            }
            "h" => {
                if h_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n <= 0 {
                    return Err(unsupported());
                }
                h_twip = Some(n);
            }
            "hSpace" => {
                if h_space.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n < 0 {
                    return Err(unsupported());
                }
                h_space = Some(n);
            }
            "vSpace" => {
                if v_space.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n < 0 {
                    return Err(unsupported());
                }
                v_space = Some(n);
            }
            "x" => {
                if x_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                x_twip = Some(n);
            }
            "y" => {
                if y_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                y_twip = Some(n);
            }
            "hAnchor" => {
                if h_anchor.is_some() {
                    return Err(unsupported());
                }
                h_anchor = Some(match value.as_str() {
                    "margin" => FrameHAnchor::Margin,
                    "page" => FrameHAnchor::Page,
                    "text" => FrameHAnchor::Text,
                    _ => return Err(unsupported()),
                });
            }
            "vAnchor" => {
                if v_anchor.is_some() {
                    return Err(unsupported());
                }
                v_anchor = Some(match value.as_str() {
                    "margin" => FrameVAnchor::Margin,
                    "page" => FrameVAnchor::Page,
                    "text" => FrameVAnchor::Text,
                    _ => return Err(unsupported()),
                });
            }
            "xAlign" => {
                if x_align.is_some() {
                    return Err(unsupported());
                }
                x_align = Some(match value.as_str() {
                    "left" | "center" | "right" | "inside" | "outside" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            "yAlign" => {
                if y_align.is_some() {
                    return Err(unsupported());
                }
                y_align = Some(match value.as_str() {
                    "top" | "center" | "bottom" | "inline" | "inside" | "outside" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            "anchorLock" => {
                if anchor_lock.is_some() {
                    return Err(unsupported());
                }
                // Official typo of true on the measured rectangle is a no-op.
                match value.as_str() {
                    "true" | "false" | "1" | "0" | "on" | "off" => {
                        anchor_lock = Some(value.as_str())
                    }
                    _ => return Err(unsupported()),
                }
            }
            "hRule" => {
                if h_rule.is_some() {
                    return Err(unsupported());
                }
                h_rule = Some(match value.as_str() {
                    "exact" | "auto" | "atLeast" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            _ => return Err(unsupported()),
        }
    }
    // Official typo does not use lines for letter size or wrap height.
    let _ = lines;
    let has_geom = wrap.is_some()
        || w_twip.is_some()
        || h_twip.is_some()
        || h_space.is_some()
        || v_space.is_some()
        || x_twip.is_some()
        || y_twip.is_some()
        || h_anchor.is_some()
        || v_anchor.is_some()
        || x_align.is_some()
        || y_align.is_some()
        || anchor_lock.is_some()
        || h_rule.is_some();
    // Official dropCap=none, and official drop/margin with only optional
    // lines, are typo-identical to omitted when no wrap or geometry is set.
    if !has_geom {
        match drop_cap {
            Some("none") | Some("drop") | Some("margin") => return Ok(None),
            // Official (t504): empty framePr (no attrs) ≡ omitted on short Hello.
            None if lines.is_none() => return Ok(None),
            _ => return Err(unsupported()),
        }
    }
    let is_drop = matches!(drop_cap, Some("drop") | Some("margin"));
    if is_drop && w_twip.is_none() && h_twip.is_none() {
        // Official drop/margin + wrap=around + hSpace, no explicit w/h:
        // typo-width of the letter, one typo line tall. lines is ignored.
        // drop vs margin, omitted anchors, margin 0,0, and text anchors
        // are typo-identical on a first short Latin letter at the body origin.
        let Some(FrameWrap::Around) = wrap else {
            return Err(unsupported());
        };
        let Some(h_space) = h_space else {
            return Err(unsupported());
        };
        if v_space.unwrap_or(0) != 0 {
            return Err(unsupported());
        }
        let (h_anchor, v_anchor, x_twip, y_twip) = match (h_anchor, v_anchor, x_twip, y_twip) {
            (None, None, None, None) => (FrameHAnchor::Margin, FrameVAnchor::Margin, 0, 0),
            (Some(FrameHAnchor::Margin), Some(FrameVAnchor::Margin), x, y) => (
                FrameHAnchor::Margin,
                FrameVAnchor::Margin,
                x.unwrap_or(0),
                y.unwrap_or(0),
            ),
            (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), None, None)
            | (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), Some(0), None)
            | (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), None, Some(0))
            | (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), Some(0), Some(0)) => {
                (FrameHAnchor::Margin, FrameVAnchor::Margin, 0, 0)
            }
            _ => return Err(unsupported()),
        };
        if x_align.is_some() || y_align.is_some() || anchor_lock.is_some() || h_rule.is_some() {
            // Official drop typo-extent did not measure these attrs.
            return Err(unsupported());
        }
        return Ok(Some(ParaFrame {
            wrap: FrameWrap::Around,
            w_twip: 0,
            h_twip: 0,
            h_space,
            v_space: 0,
            x_twip,
            y_twip,
            x_align: FrameXAlign::Offset,
            y_align: FrameYAlign::Offset,
            h_anchor,
            v_anchor,
            typo_extent: true,
        }));
    }
    if is_drop {
        // Official dropCap with explicit w/h or other unmeasured stacks.
        return Err(unsupported());
    }
    let (Some(wrap), Some(w_twip), Some(h_twip), Some(h_anchor), Some(v_anchor)) =
        (wrap, w_twip, h_twip, h_anchor, v_anchor)
    else {
        return Err(unsupported());
    };
    // Official typo of hRule=exact / atLeast / auto when h is set is a no-op.
    // auto without h is official-hash-identical to h=1440 on the short follow
    // packing, but the height would not show if follow only needs one
    // beside-line; do not invent auto height (h remains required).
    match h_rule {
        None | Some("exact") | Some("atLeast") | Some("auto") => {}
        _ => return Err(unsupported()),
    }
    let (x_twip, x_align) = match (x_twip, x_align) {
        // Official typo: when both x and xAlign are set, typo follows x.
        (Some(x), None) | (Some(x), Some(_)) => (x, FrameXAlign::Offset),
        (None, Some("left")) => (0, FrameXAlign::Offset),
        (None, Some("inside")) => (0, FrameXAlign::Inside),
        (None, Some("center")) => (0, FrameXAlign::Center),
        (None, Some("right")) => (0, FrameXAlign::Right),
        (None, Some("outside")) => (0, FrameXAlign::Outside),
        _ => return Err(unsupported()),
    };
    let (y_twip, y_align) = match (y_twip, y_align) {
        (Some(y), None) => (y, FrameYAlign::Offset),
        // Official typo of y=0 + yAlign=top is typo-identical to y.
        (Some(y), Some("top")) => (y, FrameYAlign::Offset),
        // Official typo: when both y and yAlign=center/bottom are set, typo
        // follows y (same precedence as x over xAlign). outside stays NI.
        (Some(y), Some("center")) => (y, FrameYAlign::Offset),
        (Some(y), Some("bottom")) => (y, FrameYAlign::Offset),
        (None, Some("top")) => (0, FrameYAlign::Offset),
        (None, Some("inline")) => (0, FrameYAlign::Inline),
        (None, Some("inside")) => (0, FrameYAlign::Inside),
        (None, Some("center")) => (0, FrameYAlign::Center),
        (None, Some("bottom")) => (0, FrameYAlign::Bottom),
        (None, Some("outside")) => (0, FrameYAlign::Outside),
        _ => return Err(unsupported()),
    };
    if matches!(y_align, FrameYAlign::Center)
        && !matches!(v_anchor, FrameVAnchor::Margin | FrameVAnchor::Page)
    {
        // Official typo of yAlign=center + vAnchor=page on default equal-margin
        // A4 is typo-identical to vAnchor=margin center. Do not invent
        // outside + page, or center + text.
        return Err(unsupported());
    }
    if matches!(y_align, FrameYAlign::Bottom)
        && !matches!(v_anchor, FrameVAnchor::Margin | FrameVAnchor::Page)
    {
        // Official typo of yAlign=bottom + vAnchor=page was measured as
        // typo_top=page_h-h.
        return Err(unsupported());
    }
    if matches!(y_align, FrameYAlign::Outside)
        && !matches!(v_anchor, FrameVAnchor::Margin | FrameVAnchor::Page)
    {
        // Official typo of vertical outside was measured with vAnchor=margin
        // (≡ bottom) and vAnchor=page (page_h-h-footer/2). Keep text NI.
        return Err(unsupported());
    }
    let _ = anchor_lock;
    Ok(Some(ParaFrame {
        wrap,
        w_twip,
        h_twip,
        h_space: h_space.unwrap_or(0),
        v_space: v_space.unwrap_or(0),
        x_twip,
        y_twip,
        x_align,
        y_align,
        h_anchor,
        v_anchor,
        typo_extent: false,
    }))
}

pub(super) fn stash_frame_para(
    line: &PendingText,
    wrap_boxes: &mut Vec<WrapBox>,
    frame_paints: &mut Vec<PendingFramePaint>,
    page_index: usize,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    page_w: i64,
    page_h: i64,
    footer_dist: i64,
    story_y: i64,
    at_page_top: bool,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let frame = line.frame.ok_or_else(unsupported)?;
    if line.page_break_before
        || line.keep_next
        || line.keep_lines
        || line.list_marker.is_some()
        || line.pbdr.is_some()
        || line.shd_fill.is_some()
        || line.highlight.is_some()
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.em != EmKind::None
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.vert_align != VertAlign::Baseline
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.super_script
        || line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.before_twip != 0
        || line.after_twip != 0
        || line.text.contains('\t')
        || line.text.contains('\n')
        || line.text.contains('\u{0c}')
        || line.text.contains('\u{0e}')
    {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if (matches!(frame.h_anchor, FrameHAnchor::Text)
        || matches!(frame.v_anchor, FrameVAnchor::Text))
        && (!at_page_top || story_y != margin_top)
    {
        // Official text-anchor typo was measured only at the body origin.
        return Err(unsupported());
    }
    let (frame_w, frame_h) = if frame.typo_extent {
        official_dropcap_typo_extent(line, dpi)?
    } else {
        (frame.w_twip, frame.h_twip)
    };
    if matches!(frame.x_align, FrameXAlign::Inside | FrameXAlign::Outside)
        || matches!(frame.y_align, FrameYAlign::Inside | FrameYAlign::Outside)
    {
        // Official inside/outside typo was measured only on the first page.
        if page_index != 0 {
            return Err(unsupported());
        }
    }
    if matches!(frame.y_align, FrameYAlign::Inline) && (!at_page_top || story_y != margin_top) {
        // Official yAlign=inline typo was measured only at the body origin.
        return Err(unsupported());
    }
    let typo_left = match (frame.h_anchor, frame.x_align) {
        (FrameHAnchor::Margin | FrameHAnchor::Text, FrameXAlign::Offset | FrameXAlign::Inside) => {
            // 正文起点的文本锚与页边距锚位置一致，首页的 inside 按左对齐计算。
            margin_left.saturating_add(frame.x_twip)
        }
        (FrameHAnchor::Page, FrameXAlign::Offset) => frame.x_twip,
        (FrameHAnchor::Page, FrameXAlign::Inside) => {
            // Official: first-page inside+page ≡ left+page ≡ x=0+page → typo_left=0.
            if frame_w > page_w {
                return Err(unsupported());
            }
            0
        }
        (FrameHAnchor::Margin | FrameHAnchor::Text, FrameXAlign::Center) => {
            if frame_w > body_w {
                return Err(unsupported());
            }
            margin_left.saturating_add((body_w.saturating_sub(frame_w)) / 2)
        }
        (FrameHAnchor::Page, FrameXAlign::Center) => {
            if frame_w > page_w {
                return Err(unsupported());
            }
            (page_w.saturating_sub(frame_w)) / 2
        }
        (FrameHAnchor::Margin, FrameXAlign::Right | FrameXAlign::Outside)
        | (FrameHAnchor::Text, FrameXAlign::Right | FrameXAlign::Outside) => {
            // Official typo of xAlign=right/outside + hAnchor=text at the body
            // origin is typo-identical to hAnchor=margin right/outside. Do not
            // invent inside + text, or text anchors off the body origin.
            if frame_w > body_w {
                return Err(unsupported());
            }
            margin_left.saturating_add(body_w.saturating_sub(frame_w))
        }
        (FrameHAnchor::Page, FrameXAlign::Right | FrameXAlign::Outside) => {
            // Official typo: outside + page matches right + page.
            if frame_w > page_w {
                return Err(unsupported());
            }
            page_w.saturating_sub(frame_w)
        }
    };
    let typo_top = match (frame.v_anchor, frame.y_align) {
        (
            FrameVAnchor::Margin | FrameVAnchor::Text,
            FrameYAlign::Offset | FrameYAlign::Inline | FrameYAlign::Inside,
        ) => margin_top.saturating_add(frame.y_twip),
        (FrameVAnchor::Page, FrameYAlign::Offset) => frame.y_twip,
        (FrameVAnchor::Margin, FrameYAlign::Center) => {
            if frame_h > body_h {
                return Err(unsupported());
            }
            margin_top.saturating_add((body_h.saturating_sub(frame_h)) / 2)
        }
        (FrameVAnchor::Page, FrameYAlign::Center) => {
            // Official typo on default equal-margin A4 is typo-identical to
            // vAnchor=margin center; (page_h-h)/2 matches that packing there
            // and is the same formula already landed for xAlign=center+page.
            if frame_h > page_h {
                return Err(unsupported());
            }
            (page_h.saturating_sub(frame_h)) / 2
        }
        (FrameVAnchor::Margin, FrameYAlign::Bottom | FrameYAlign::Outside) => {
            if frame_h > body_h {
                return Err(unsupported());
            }
            margin_top.saturating_add(body_h.saturating_sub(frame_h))
        }
        (FrameVAnchor::Page, FrameYAlign::Bottom) => {
            // Official typo: bottom edge on the page edge (page_h-h). Differs
            // from margin-bottom by the bottom margin (~96 px on default A4).
            if frame_h > page_h {
                return Err(unsupported());
            }
            page_h.saturating_sub(frame_h)
        }
        (FrameVAnchor::Page, FrameYAlign::Outside) => {
            // Official ExportAsFixedFormat (footer 0/360/708/1440): first-page
            // yAlign=outside + vAnchor=page is typo_top = page_h - h - footer/2
            // (pgMar/@footer; default 708). footer=0 is typo-identical to bottom.
            // Not a fixed 360 twip; uses the section footer distance.
            if frame_h > page_h {
                return Err(unsupported());
            }
            if footer_dist < 0 {
                return Err(unsupported());
            }
            page_h
                .saturating_sub(frame_h)
                .saturating_sub(footer_dist / 2)
        }
        _ => return Err(unsupported()),
    };
    if typo_left < 0 || typo_top < 0 {
        return Err(unsupported());
    }
    let right = typo_left.saturating_add(frame_w);
    let bottom = typo_top.saturating_add(frame_h);
    if right > page_w || bottom > page_h {
        return Err(unsupported());
    }
    let row_w = if frame.typo_extent {
        // typo_width_run and wrap_text_lines_var can differ by a twip;
        // official drop packing uses typo width only for the wrap box.
        frame_w.saturating_add(200)
    } else {
        frame_w
    };
    let rows = typo_rows_of_text(line, row_w, row_w, dpi)?;
    if rows.len() != 1 {
        // Official wrap was measured on a short unwrapped frame body only.
        return Err(unsupported());
    }
    let typo_w = typo_width_run(
        rows[0].trim_end_matches(' '),
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        line.w_scale_pct,
        line.char_spacing_twip,
    )?;
    if typo_w > frame_w {
        return Err(unsupported());
    }
    if frame.wrap != FrameWrap::None {
        wrap_boxes.push(WrapBox {
            page: page_index,
            left: typo_left,
            top: typo_top,
            right,
            bottom,
            dist_t: frame.v_space,
            dist_b: frame.v_space,
            dist_l: frame.h_space,
            dist_r: frame.h_space,
            mode: match frame.wrap {
                FrameWrap::Around => FloatWrap::Square,
                FrameWrap::NotBeside => FloatWrap::TopAndBottom,
                FrameWrap::None => FloatWrap::None,
            },
            side: WrapSide::Both,
            polygon: None,
        });
    }
    frame_paints.push(PendingFramePaint {
        page: page_index,
        typo_left,
        typo_top,
        frame_w,
        typo_extent: frame.typo_extent,
        line: line.clone(),
    });
    Ok(())
}

pub(super) fn official_dropcap_typo_extent(
    line: &PendingText,
    dpi: RenderDpi,
) -> Result<(i64, i64), Error> {
    // Official Export of drop/margin + wrap=around + hSpace on a short
    // default 11 pt Latin letter does not enlarge the letter, does not
    // honor lines as wrap height, and uses the typo width of the letter
    // (trailing paragraph-mark space excluded) plus one typo line.
    if line.sz != DEFAULT_SZ
        || !matches!(
            line.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        )
    {
        return Err(unsupported());
    }
    let visible = line.text.trim_end_matches(' ');
    let mut chars = visible.chars();
    let Some(ch) = chars.next() else {
        return Err(unsupported());
    };
    if chars.next().is_some() || !ch.is_ascii_alphabetic() {
        return Err(unsupported());
    }
    let typo_w = typo_width_run(
        visible,
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        line.w_scale_pct,
        line.char_spacing_twip,
    )?;
    if typo_w <= 0 {
        return Err(unsupported());
    }
    let typo_h = line_advance_spaced(line.sz, line.line)?;
    Ok((typo_w, typo_h))
}

pub(super) fn paint_stashed_frames(
    pages: &mut [Page],
    paints: &[PendingFramePaint],
    dpi: RenderDpi,
) -> Result<(), Error> {
    for paint in paints {
        let page = pages.get_mut(paint.page).ok_or_else(unsupported)?;
        let row_w = if paint.typo_extent {
            // typo_width_run and wrap_text_lines_var can differ by a twip.
            paint.frame_w.saturating_add(200)
        } else {
            paint.frame_w
        };
        let rows = typo_rows_of_text(&paint.line, row_w, row_w, dpi)?;
        if rows.len() != 1 {
            return Err(unsupported());
        }
        let content_right = paint.typo_left.saturating_add(paint.frame_w);
        // typo_width_twip rounds px to twip; paint_text compares typo px
        // to twip_px_round(body_w). A tight typo-width body box can then
        // NI on a one-letter dropCap. Slack is paint-only; wrap stays typo_w.
        let content_w = if paint.typo_extent {
            paint.frame_w.saturating_add(200)
        } else {
            paint.frame_w
        };
        place_text_row(
            page,
            &paint.line,
            &rows[0],
            paint.typo_left,
            content_w,
            paint.typo_left,
            content_right,
            paint.typo_top,
            dpi,
            true,
            true,
            false,
        )?;
    }
    Ok(())
}

pub(super) fn line_advance_twip(sz: u32) -> Result<i64, Error> {
    line_offset_twip(1, sz)
}

pub(super) fn line_advance_spaced(sz: u32, line: LineSpacing) -> Result<i64, Error> {
    line_advance_spaced_single(line_advance_twip(sz)?, line)
}

fn line_advance_spaced_single(single: i64, line: LineSpacing) -> Result<i64, Error> {
    match line {
        LineSpacing::Auto {
            two_hundred_fortieths,
        } => {
            if two_hundred_fortieths == 0 {
                return Err(unsupported());
            }
            if two_hundred_fortieths == 240 {
                return Ok(single);
            }
            Ok(single.saturating_mul(i64::from(two_hundred_fortieths)) / 240)
        }
        LineSpacing::Exact(twips) => {
            if twips <= 0 {
                return Err(unsupported());
            }
            Ok(twips)
        }
        LineSpacing::AtLeast(twips) => {
            if twips <= 0 {
                return Err(unsupported());
            }
            Ok(single.max(twips))
        }
    }
}

pub(super) fn cell_line_box_spaced(sz: u32, line: LineSpacing) -> Result<i64, Error> {
    let adv = line_advance_spaced(sz, line)?;
    if sz == DEFAULT_SZ {
        if matches!(
            line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        ) {
            empty_auto_row_twip()
        } else {
            let extra = empty_auto_row_twip()? - line_advance_twip(DEFAULT_SZ)?;
            Ok(adv.saturating_add(extra.max(0)))
        }
    } else {
        Ok(adv)
    }
}

/// Table cell line box for actual run text: font-aware single advance (EA 1.3 /
/// Latin design), then the same DEFAULT_SZ cell extra as empty_auto_row_twip
/// (Word COM/PDF: cell row box is ~11 twip taller than body single at 11pt).
/// Empty cells keep `cell_line_box_spaced(DEFAULT_SZ, …)`.
pub(super) fn cell_line_box_spaced_for_text(
    sz: u32,
    line: LineSpacing,
    text: &str,
    fonts: &RunFonts,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    if text.chars().all(|c| c.is_whitespace()) {
        return cell_line_box_spaced(sz, line);
    }
    let adv = line_advance_spaced_for_text(sz, line, text, fonts, bold, italic)?;
    if sz == DEFAULT_SZ {
        let extra = empty_auto_row_twip()? - line_advance_twip(DEFAULT_SZ)?;
        Ok(adv.saturating_add(extra.max(0)))
    } else {
        Ok(adv)
    }
}

fn face_word_line_ratio(sz: u32, name: &str, bold: bool, italic: bool) -> Option<f64> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<(String, bool, bool), Option<f64>>> = RefCell::new(HashMap::new());
    }
    let key = (name.to_string(), bold, italic);
    if let Some(hit) = CACHE.with(|c| c.borrow().get(&key).copied()) {
        return hit;
    }
    let ratio = open_run_face(sz.max(2), RenderDpi::default(), name, bold, italic)
        .ok()
        .and_then(|face| face.word_line_em_ratio());
    CACHE.with(|c| c.borrow_mut().insert(key, ratio));
    ratio
}

// 正文分页用 1/2048 twip 为单位，保留已验证字族的设计行高。
pub(super) fn body_single_line_units(sz: u32, name: &str, bold: bool, italic: bool) -> Option<i64> {
    if bold || italic || !matches!(name, "Calibri" | "Arial") {
        return None;
    }
    let ratio = face_word_line_ratio(sz, name, bold, italic)?;
    let design = ratio * LINE_DEN as f64;
    if design.fract() != 0.0 {
        return None;
    }
    Some(i64::from(sz) * 10 * design as i64)
}

/// Single-line advance from the fonts of the characters actually on the line.
/// East Asian faces use Word's 1.3 cell metric; Latin faces use design line spacing.
pub(super) fn line_advance_twip_for_text(
    sz: u32,
    text: &str,
    fonts: &RunFonts,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    let fallback = line_advance_twip(sz)?;
    if text.is_empty() {
        return Ok(fallback);
    }
    let mut best: Option<f64> = None;
    let mut saw_ascii = false;
    let mut saw_ea = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if is_east_asia_char(ch) {
            saw_ea = true;
        } else {
            saw_ascii = true;
        }
    }
    if !saw_ascii && !saw_ea {
        saw_ascii = true;
    }
    if saw_ascii {
        if let Some(ratio) = face_word_line_ratio(sz, &fonts.ascii, bold, italic) {
            best = Some(ratio);
        }
    }
    if saw_ea {
        if let Some(ratio) = face_word_line_ratio(sz, &fonts.east_asia, bold, italic) {
            best = Some(best.map_or(ratio, |prev| prev.max(ratio)));
        }
    }
    let Some(ratio) = best else {
        return Ok(fallback);
    };
    let twips = (f64::from(sz) * 10.0 * ratio).round();
    if !twips.is_finite() || twips <= 0.0 {
        return Ok(fallback);
    }
    Ok(twips as i64)
}

pub(super) fn line_advance_spaced_for_text(
    sz: u32,
    line: LineSpacing,
    text: &str,
    fonts: &RunFonts,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    let single = line_advance_twip_for_text(sz, text, fonts, bold, italic)?;
    line_advance_spaced_single(single, line)
}

/// Calibri 单倍：`sz` 半磅 × 25000 / 2048 twip（见文件头 Calibri TTF 2500/2048）。
pub(super) fn line_offset_twip(line_index: u64, sz: u32) -> Result<i64, Error> {
    // DEFAULT_SZ 走 LINE_NUM，与历史空段分页同一整数除法路径。
    let n = if sz == DEFAULT_SZ {
        line_index.saturating_mul(LINE_NUM) / LINE_DEN
    } else {
        line_index
            .saturating_mul(u64::from(sz))
            .saturating_mul(25_000)
            / LINE_DEN
    };
    i64::try_from(n).map_err(|_| unsupported())
}

pub(super) struct MixedLine {
    pub(super) height_twip: i64,
    pub(super) segs: Vec<MixedSeg>,
    pub(super) shd_fill: Option<ShdPaint>,
    pub(super) shd_left_twip: i64,
    pub(super) shd_width_twip: i64,
    pub(super) auto_space: AutoSpace,
}

pub(super) enum MixedSeg {
    Text {
        text: String,
        sz: u32,
        fonts: RunFonts,
        left_twip: i64,
        body_w_twip: i64,
        color: [u8; 3],
        bold: bool,
        italic: bool,
        super_script: bool,
        line_sz: u32,
        vert_align: VertAlign,
        char_spacing_twip: i64,
        pair_kern: bool,
        w_scale_pct: u32,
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
        run_bdr: Option<RunBorder>,
        em: EmKind,
    },
    Image {
        left_twip: i64,
        height_twip: i64,
        width_px: u32,
        height_px: u32,
        rgba: Vec<u8>,
    },
    Math {
        left_twip: i64,
        layout: super::super::math_paint::MathLayout,
    },
    Ruby {
        left_twip: i64,
        /// Unrounded px origin (XPS Glyphs Origin phase); paint prefers this.
        left_px: f64,
        layout: super::super::ruby_paint::RubyLayout,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
    CommentStart {
        #[allow(dead_code)]
        id: String,
    },
    CommentEnd {
        #[allow(dead_code)]
        id: String,
    },
    CommentRef {
        left_twip: i64,
        id: String,
    },
    Control {
        left_twip: i64,
        width_twip: i64,
        height_twip: i64,
        text: String,
        text_w_twip: i64,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
    /// Official body separator / continuationSeparator rule (t584).
    SepRule {
        left_twip: i64,
        width_twip: i64,
    },
}

pub(super) const OMITTED_DEFAULT_TAB_TWIP: i64 = 420;

pub(super) fn parse_default_tab_stop(pkg: &Package, doc_part: &str) -> Result<i64, Error> {
    let Some(part) = super::super::notes::settings_part_name(pkg, doc_part)? else {
        return Ok(OMITTED_DEFAULT_TAB_TWIP);
    };
    let doc = xml::parse(pkg.get(&part)?)?;
    let Some(el) = doc.root.child_by_local("defaultTabStop") else {
        return Ok(OMITTED_DEFAULT_TAB_TWIP);
    };
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    if el.attrs.iter().any(|(name, _)| local_of(name) != "val") {
        return Err(unsupported());
    }
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    let n = parse_twip(raw)?;
    if n <= 0 {
        return Err(unsupported());
    }
    Ok(n)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TabAlign {
    Left,
    Center,
    Right,
    Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CustomTab {
    pub(super) pos_twip: i64,
    pub(super) align: TabAlign,
    /// Official (t580 custom w:tabs): none|omit = no fill; heavy ≡ underscore;
    /// dot|hyphen|underscore|middleDot pack glyphs like ptab (t573).
    pub(super) leader: super::story_build::PtabLeader,
}

pub(super) fn next_tab_stop_twip(pos: i64, origin: i64, stop: i64) -> Result<i64, Error> {
    if stop <= 0 || pos < origin {
        return Err(unsupported());
    }
    let rel = pos - origin;
    Ok(origin.saturating_add((rel / stop + 1).saturating_mul(stop)))
}

fn tab_align_left_twip(
    stop_abs: i64,
    align: TabAlign,
    _seg: &str,
    seg_w: i64,
    prefix_w: i64,
) -> i64 {
    match align {
        TabAlign::Left => stop_abs,
        TabAlign::Center => stop_abs.saturating_sub(seg_w / 2),
        TabAlign::Right => stop_abs.saturating_sub(seg_w),
        // Official (t580): '.' left edge at stop; no '.' ⇒ right-align.
        TabAlign::Decimal => stop_abs.saturating_sub(prefix_w),
    }
}

fn decimal_prefix_twip(
    seg: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    seg_w: i64,
) -> Result<i64, Error> {
    match seg.find('.') {
        Some(i) => typo_width_twip(&seg[..i], sz, fonts, dpi, bold, italic),
        None => Ok(seg_w),
    }
}

fn next_tab_x(
    pos: i64,
    origin: i64,
    default_stop: i64,
    custom: &[CustomTab],
    seg: &str,
    seg_w: i64,
    prefix_w: i64,
) -> Result<(i64, super::story_build::PtabLeader), Error> {
    let mut best: Option<(i64, i64, super::story_build::PtabLeader)> = None;
    for tab in custom {
        let abs = origin.saturating_add(tab.pos_twip);
        let aligned = tab_align_left_twip(abs, tab.align, seg, seg_w, prefix_w);
        if aligned >= pos {
            best = Some(match best {
                None => (abs, aligned, tab.leader),
                Some((babs, _, _)) if abs < babs => (abs, aligned, tab.leader),
                Some(prev) => prev,
            });
        }
    }
    if let Some((_, aligned, leader)) = best {
        return Ok((aligned, leader));
    }
    Ok((
        next_tab_stop_twip(pos, origin, default_stop)?,
        super::story_build::PtabLeader::None,
    ))
}

/// Official ExportAsFixedFormat (t580): custom w:tabs left|center|right|decimal
/// @pos from left margin; else defaultTabStop grid. Leading tabs OK;
/// trailing/consecutive empty stay NI. center mid==stop; right edge==stop;
/// left edge==stop; decimal '.' at stop (else right).
/// Leader fill (t580): same glyph packing as ptab (t573) into [prev_end, seg_x);
/// custom heavy ≡ underscore (not ptab heavy≡none).
pub(super) fn tab_segments(
    text: &str,
    typo_left: i64,
    origin_left: i64,
    content_right: i64,
    stop: i64,
    custom: &[CustomTab],
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<
    (
        Vec<(i64, String)>,
        Vec<(i64, i64, super::story_build::PtabLeader)>,
    ),
    Error,
> {
    if text.ends_with('\t')
        || text.contains('\n')
        || text.contains('\u{0c}')
        || text.contains('\u{0e}')
    {
        return Err(unsupported());
    }
    let parts: Vec<&str> = text.split('\t').collect();
    let mut out = Vec::new();
    let mut fills = Vec::new();
    let mut x = typo_left;
    for (i, seg) in parts.iter().enumerate() {
        if i > 0 {
            if seg.is_empty() {
                // Consecutive tabs were not official-exported.
                return Err(unsupported());
            }
            let w = typo_width_twip(seg, sz, fonts, dpi, bold, italic)?;
            let prefix_w = decimal_prefix_twip(seg, sz, fonts, dpi, bold, italic, w)?;
            let gap_start = x;
            let (nx, leader) = next_tab_x(x, origin_left, stop, custom, seg, w, prefix_w)?;
            x = nx;
            if x >= content_right {
                return Err(unsupported());
            }
            if x.saturating_add(w) > content_right {
                return Err(unsupported());
            }
            if leader != super::story_build::PtabLeader::None && x > gap_start {
                fills.push((gap_start, x, leader));
            }
            out.push((x, (*seg).to_string()));
            x = x.saturating_add(w);
            continue;
        }
        // First segment: may be empty when the run starts with a tab.
        if seg.is_empty() {
            continue;
        }
        let w = typo_width_twip(seg, sz, fonts, dpi, bold, italic)?;
        if x.saturating_add(w) > content_right {
            return Err(unsupported());
        }
        out.push((x, (*seg).to_string()));
        x = x.saturating_add(w);
    }
    if out.is_empty() {
        return Err(unsupported());
    }
    Ok((out, fills))
}

/// Official typo line advance for measured em marks grows by 4/13 of the
/// run em (11 pt wrap: second typo line 16.82 pt vs default 13.43 pt),
/// including comma and circle whose marks sit above the letters.
pub(super) fn em_dot_extra_twip(sz: u32, em: EmKind) -> i64 {
    match em {
        EmKind::Dot | EmKind::UnderDot | EmKind::Comma | EmKind::Circle => {
            i64::from(sz) * 10 * 4 / 13
        }
        EmKind::None => 0,
    }
}

/// Official run-bdr origin shift: shadow solid +(sz,sz) (t577); none+space
/// +(space,space) twip with no stroke (t594).
pub(super) fn run_bdr_origin_shift_twip(bdr: RunBorder) -> i64 {
    let shadow = if bdr.shadow { bdr.sz_twip.max(1) } else { 0 };
    let none_pad = if matches!(bdr.kind, RunBorderKind::NonePad) {
        bdr.space_twip
    } else {
        0
    };
    shadow.saturating_add(none_pad)
}

/// Official XPS@96 threeDEmboss/Engrave (t609): Glyphs Origin = outer + pad on
/// both axes, where pad = space + sz + 2*max(15, sz/2). Solid/dash keep text at
/// the typo origin (side-bearings/leading clear the single stroke); threeD
/// bands are thicker, so content must sit in the inner box.
pub(super) fn run_bdr_threed_content_inset_twip(bdr: RunBorder) -> i64 {
    match bdr.kind {
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave => {
            let sz = bdr.sz_twip.max(1);
            let outer = (sz / 2).max(15);
            bdr.space_twip
                .saturating_add(sz)
                .saturating_add(outer.saturating_mul(2))
        }
        _ => 0,
    }
}

/// Official ExportAsFixedFormat (t496): in-run permStart/permEnd draws light gray
/// square brackets around the run text. Hello ink origin stays put; chrome sits
/// just outside the typo box. Measured on Calibri 11 (sz=22) @600dpi box→96:
/// stem ≈0.24pt of #7F7F7F, height ≈13.44pt, top aligned to line top, left stem
/// ≈0.24pt before typo_left; right stem just after typo width; 0.48pt inward arms.
fn paint_perm_brackets(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    typo_left: i64,
    y: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.list_marker.is_some()
        || line.outline
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.run_bdr.is_some()
        || line.highlight.is_some()
        || line.shd_fill.is_some()
        || line.pbdr.is_some()
        || line.frame.is_some()
        || line.emboss
        || line.imprint
        || line.shadow
        || line.bidi
        || line.em != EmKind::None
        || line.ea_vert
        || line.ea_combine
        || !matches!(line.jc.unwrap_or(AlignPara::Left), AlignPara::Left)
        || line.vert_align != VertAlign::Baseline
        || line.sz < 2
        || row.contains('\t')
        || row.contains('\n')
        || row.contains('\u{0c}')
        || row.contains('\u{0e}')
    {
        return Err(unsupported());
    }
    let sz_pt = f64::from(line.sz) / 2.0;
    let scale = sz_pt / 11.0;
    let stem_twip = ((0.24 * scale) * 20.0).round() as i64;
    let arm_twip = ((0.48 * scale) * 20.0).round() as i64;
    let height_twip = ((13.44 * scale) * 20.0).round() as i64;
    let stem_twip = stem_twip.max(1);
    let arm_twip = arm_twip.max(1);
    let height_twip = height_twip.max(stem_twip);
    let gap_twip = ((0.24 * scale) * 20.0).round() as i64;
    let color = [0x7fu8, 0x7f, 0x7f];
    let tw = typo_width_run(
        row,
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        line.w_scale_pct,
        line.char_spacing_twip,
    )?;
    let left_stem_x = typo_left.saturating_sub(gap_twip.saturating_add(stem_twip));
    let right_stem_x = typo_left.saturating_add(tw.max(0));
    page.rules.push(RuleBlit {
        left_twip: left_stem_x,
        top_twip: y,
        width_twip: stem_twip,
        thickness_twip: height_twip,
        color,
    });
    page.rules.push(RuleBlit {
        left_twip: right_stem_x,
        top_twip: y,
        width_twip: stem_twip,
        thickness_twip: height_twip,
        color,
    });
    page.rules.push(RuleBlit {
        left_twip: left_stem_x,
        top_twip: y,
        width_twip: stem_twip.saturating_add(arm_twip),
        thickness_twip: stem_twip,
        color,
    });
    page.rules.push(RuleBlit {
        left_twip: right_stem_x.saturating_sub(arm_twip),
        top_twip: y,
        width_twip: stem_twip.saturating_add(arm_twip),
        thickness_twip: stem_twip,
        color,
    });
    let bot = y.saturating_add(height_twip).saturating_sub(stem_twip);
    page.rules.push(RuleBlit {
        left_twip: left_stem_x,
        top_twip: bot,
        width_twip: stem_twip.saturating_add(arm_twip),
        thickness_twip: stem_twip,
        color,
    });
    page.rules.push(RuleBlit {
        left_twip: right_stem_x.saturating_sub(arm_twip),
        top_twip: bot,
        width_twip: stem_twip.saturating_add(arm_twip),
        thickness_twip: stem_twip,
        color,
    });
    Ok(())
}

pub(super) fn paint_run_bdr(
    page: &mut Page,
    left: i64,
    top: i64,
    inner_w: i64,
    inner_h: i64,
    bdr: RunBorder,
) {
    // Official (t594): val=none+space — origin shift only, no stroke.
    if matches!(bdr.kind, RunBorderKind::NonePad) {
        let _ = (page, left, top, inner_w, inner_h);
        return;
    }
    // Official: solid/dash family pad=space+sz; double pad=space+3*sz;
    // triple pad=space+5*sz; thinThick/thickThin SmallGap pad=space+sz+30;
    // thinThickThin SmallGap pad=space+sz+60; MediumGap 2-band pad=space+2*sz;
    // MediumGap 3-band pad=space+3*sz; LargeGap 2-band pad=space+sz+45;
    // LargeGap 3-band pad=space+2*sz+60 (outer = typo + 2*pad).
    let sz = bdr.sz_twip.max(1);
    let pad = match bdr.kind {
        RunBorderKind::Double => bdr.space_twip.saturating_add(sz.saturating_mul(3)),
        RunBorderKind::Triple => bdr.space_twip.saturating_add(sz.saturating_mul(5)),
        RunBorderKind::ThinThickSmallGap | RunBorderKind::ThickThinSmallGap => {
            bdr.space_twip.saturating_add(sz).saturating_add(30)
        }
        RunBorderKind::ThinThickThinSmallGap => {
            bdr.space_twip.saturating_add(sz).saturating_add(60)
        }
        RunBorderKind::ThinThickMediumGap | RunBorderKind::ThickThinMediumGap => {
            bdr.space_twip.saturating_add(sz.saturating_mul(2))
        }
        RunBorderKind::ThinThickThinMediumGap => {
            bdr.space_twip.saturating_add(sz.saturating_mul(3))
        }
        RunBorderKind::ThinThickLargeGap | RunBorderKind::ThickThinLargeGap => {
            bdr.space_twip.saturating_add(sz).saturating_add(45)
        }
        RunBorderKind::ThinThickThinLargeGap => bdr
            .space_twip
            .saturating_add(sz.saturating_mul(2))
            .saturating_add(60),
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave => {
            let outer = (sz / 2).max(15);
            bdr.space_twip
                .saturating_add(sz)
                .saturating_add(outer.saturating_mul(2))
        }
        // Official (t599) wave family @sz=4: art band ~3pt (=60twip) beyond space.
        // Measured vs dashed: outer +7..8px @96 (~space+60 vs space+sz).
        RunBorderKind::Wave | RunBorderKind::DashDotStroked => bdr.space_twip.saturating_add(60),
        RunBorderKind::DoubleWave => bdr.space_twip.saturating_add(105),
        _ => bdr.space_twip.saturating_add(sz),
    };
    let outer_w = inner_w.saturating_add(pad.saturating_mul(2));
    let outer_h = inner_h.saturating_add(pad.saturating_mul(2));
    let th = sz;
    let color = bdr.color;
    // Concentric solid bands: (stroke_twip from outer). Equal-th double/triple
    // keep gap=th; SmallGap family uses thin=15 gap=15; MediumGap uses
    // thin=gap=sz/2; LargeGap uses thick=30 thin=15 gap=sz (w:sz sets gap).
    // Official (t576): threeD* black/auto — per-side highlight/shadow (not a
    // uniform concentric stroke color). Top+left outer get highlight for
    // emboss; bottom+right outer get shadow. Engrave swaps.
    if matches!(
        bdr.kind,
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
    ) {
        let emboss = matches!(bdr.kind, RunBorderKind::ThreeDEmboss);
        paint_threed_bdr_box(page, left, top, outer_w, outer_h, sz, emboss, bdr.color);
        return;
    }
    if matches!(
        bdr.kind,
        RunBorderKind::Wave | RunBorderKind::DoubleWave | RunBorderKind::DashDotStroked
    ) {
        paint_wave_art_bdr_box(page, left, top, outer_w, outer_h, bdr.kind, color);
        return;
    }
    let thin_med = (sz / 2).max(1);
    let band: Option<(Vec<i64>, i64)> = match bdr.kind {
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
    };
    if let Some((strokes, gap)) = band {
        let mut inset = 0i64;
        for (i, &stroke) in strokes.iter().enumerate() {
            let iw = outer_w.saturating_sub(inset.saturating_mul(2));
            let ih = outer_h.saturating_sub(inset.saturating_mul(2));
            if iw > 0 && ih > 0 && stroke > 0 {
                paint_run_bdr_rect(
                    page,
                    left.saturating_add(inset),
                    top.saturating_add(inset),
                    iw,
                    ih,
                    stroke,
                    color,
                );
            }
            if i + 1 < strokes.len() {
                inset = inset.saturating_add(stroke).saturating_add(gap);
            }
        }
        return;
    }
    let cycle = run_bdr_dash_cycle(bdr.kind, th);
    // Official: dashed family keep the same outer box as solid; only the
    // stroke is segmented. Measured cycles are multiples of line width.
    paint_run_bdr_h(page, left, top, outer_w, th, color, cycle);
    paint_run_bdr_h(
        page,
        left,
        top.saturating_add(outer_h.saturating_sub(th)),
        outer_w,
        th,
        color,
        cycle,
    );
    paint_run_bdr_v(page, left, top, th, outer_h, color, cycle);
    paint_run_bdr_v(
        page,
        left.saturating_add(outer_w.saturating_sub(th)),
        top,
        th,
        outer_h,
        color,
        cycle,
    );
    // Official (t577): after the shifted main box, black L of thickness sz on
    // the outer right and bottom (PDF filled rects; not text-shadow gray).
    if bdr.shadow {
        paint_run_bdr_shadow_l(page, left, top, outer_w, outer_h, th, color);
    }
}

/// Official (t577) run-bdr shadow L: thickness=sz outside the main box on the
/// right and bottom, including the bottom-right corner.
fn paint_run_bdr_shadow_l(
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
    // Right strip: from main top to main bottom+th (covers corner height).
    paint_run_bdr_v(
        page,
        right,
        top,
        th,
        outer_h.saturating_add(th),
        color,
        None,
    );
    // Bottom strip: from main left to main right (corner already in right strip).
    paint_run_bdr_h(page, left, bottom, outer_w, th, color, None);
}

fn paint_run_bdr_rect(
    page: &mut Page,
    left: i64,
    top: i64,
    outer_w: i64,
    outer_h: i64,
    th: i64,
    color: [u8; 3],
) {
    paint_run_bdr_h(page, left, top, outer_w, th, color, None);
    paint_run_bdr_h(
        page,
        left,
        top.saturating_add(outer_h.saturating_sub(th)),
        outer_w,
        th,
        color,
        None,
    );
    paint_run_bdr_v(page, left, top, th, outer_h, color, None);
    paint_run_bdr_v(
        page,
        left.saturating_add(outer_w.saturating_sub(th)),
        top,
        th,
        outer_h,
        color,
        None,
    );
}

/// Official ExportAsFixedFormat dash cycles vs line width `th` (= sz_twip):
/// solid none; dashed on=3th off=th; dotted on=th off=th.
fn run_bdr_dash_cycle(kind: RunBorderKind, _th: i64) -> Option<&'static [(i64, i64)]> {
    match kind {
        RunBorderKind::Solid => None,
        RunBorderKind::Dashed => Some(&[(3, 1)]), // scaled by th below
        RunBorderKind::Dotted => Some(&[(1, 1)]),
        RunBorderKind::DotDash => Some(&[(3, 1), (1, 1)]),
        RunBorderKind::DotDotDash => Some(&[(3, 1), (1, 1), (1, 1)]),
        RunBorderKind::DashSmallGap => Some(&[(4, 1)]),
        RunBorderKind::Double
        | RunBorderKind::Triple
        | RunBorderKind::ThinThickSmallGap
        | RunBorderKind::ThickThinSmallGap
        | RunBorderKind::ThinThickThinSmallGap
        | RunBorderKind::ThinThickMediumGap
        | RunBorderKind::ThickThinMediumGap
        | RunBorderKind::ThinThickThinMediumGap
        | RunBorderKind::ThinThickLargeGap
        | RunBorderKind::ThickThinLargeGap
        | RunBorderKind::ThinThickThinLargeGap
        | RunBorderKind::ThreeDEmboss
        | RunBorderKind::ThreeDEngrave
        | RunBorderKind::NonePad
        | RunBorderKind::Wave
        | RunBorderKind::DoubleWave
        | RunBorderKind::DashDotStroked => None, // concentric / threeD / none+space / art
    }
}

pub(super) fn threed_run_shade_triplet(color: [u8; 3]) -> ([u8; 3], [u8; 3], [u8; 3]) {
    if color == [0, 0, 0] {
        ([192, 192, 192], [96, 96, 96], [0, 0, 0])
    } else if color == [255, 255, 255] {
        ([255, 255, 255], [160, 160, 160], [128, 128, 128])
    } else if let Some(t) = threed_midtone_xps_triplet(color) {
        // Official XPS SolidColorBrush bands (t607 threed-mid probes).
        t
    } else if color.iter().all(|&c| matches!(c, 0 | 1 | 254 | 255))
        || color == [0x80, 0x80, 0x80]
        || color == [0x7F, 0x7F, 0x7F]
    {
        // Pure 0|255 channels (t595) and gray #808080/#7F7F7F (t599/t605):
        // mid = floor(c*107/255) — gray official mid≈53 not round 54.
        let mid = [
            (u16::from(color[0]) * 107 / 255) as u8,
            (u16::from(color[1]) * 107 / 255) as u8,
            (u16::from(color[2]) * 107 / 255) as u8,
        ];
        let dark = [color[0] / 3, color[1] / 3, color[2] / 3];
        (color, mid, dark)
    } else {
        // XPS-measured midtone path for remaining supported colors:
        // per-channel light=floor(c*5/3) (or c when that saturates), mid=c/2,
        // dark=round(c/3). Matches #404040/#004080/#800000/#808000 brushes.
        let map = |c: u8| -> (u8, u8, u8) {
            let light = {
                let x = (u16::from(c) * 5 / 3) as u8;
                if x == 255 && c < 255 {
                    c
                } else {
                    x
                }
            };
            let mid = c / 2;
            let dark = ((u32::from(c) * 2 + 3) / 6) as u8; // round(c/3)
            (light, mid, dark)
        };
        let (l0, m0, d0) = map(color[0]);
        let (l1, m1, d1) = map(color[1]);
        let (l2, m2, d2) = map(color[2]);
        ([l0, l1, l2], [m0, m1, m2], [d0, d1, d2])
    }
}

/// Official XPS@96 threeDEmboss brush triplets for mid-tone colors that do not
/// follow the pure-channel floor(c*107/255) table (t607 threed-mid).
fn threed_midtone_xps_triplet(color: [u8; 3]) -> Option<([u8; 3], [u8; 3], [u8; 3])> {
    match color {
        [0x40, 0x40, 0x40] => Some(([0x6A, 0x6A, 0x6A], [0x20, 0x20, 0x20], [0x15, 0x15, 0x15])),
        [0xC0, 0xC0, 0xC0] => Some(([0xC0, 0xC0, 0xC0], [0x75, 0x75, 0x75], [0x6B, 0x6B, 0x6B])),
        [0xFF, 0x80, 0x80] => Some(([0xFF, 0x80, 0x80], [0xD5, 0x16, 0x16], [0xD5, 0x00, 0x00])),
        [0x40, 0x00, 0x00] => Some(([0xEA, 0x00, 0x00], [0x55, 0x00, 0x00], [0x40, 0x00, 0x00])),
        [0x00, 0x40, 0x80] => Some(([0x00, 0x6A, 0xD5], [0x00, 0x20, 0x40], [0x00, 0x15, 0x2B])),
        [0x80, 0x00, 0x00] => Some(([0xD5, 0x00, 0x00], [0x40, 0x00, 0x00], [0x2B, 0x00, 0x00])),
        [0x80, 0x80, 0x00] => Some(([0xD5, 0xD5, 0x00], [0x40, 0x40, 0x00], [0x2B, 0x2B, 0x00])),
        // Official PDF@96 SolidColorBrush fills: #000080 mirrors #800000 on blue;
        // #C00000 light is (255,21,21); #020202 light/mid 87/22 with dark=color.
        [0x00, 0x00, 0x80] => Some(([0x00, 0x00, 0xD5], [0x00, 0x00, 0x40], [0x00, 0x00, 0x2B])),
        [0xC0, 0x00, 0x00] => Some(([0xFF, 0x15, 0x15], [0x80, 0x00, 0x00], [0x6A, 0x00, 0x00])),
        [0x02, 0x02, 0x02] => Some(([0x57, 0x57, 0x57], [0x16, 0x16, 0x16], [0x02, 0x02, 0x02])),
        _ => None,
    }
}

/// Official (t576) threeDEmboss/Engrave black/auto: shades 192/96/0.
/// Official (t595) pure 0|255-channel colors: light=color, mid=round(c*107/255),
/// dark=c/3; white 255/160/128. Emboss: top/left outer highlight; engrave swaps.
fn paint_threed_bdr_box(
    page: &mut Page,
    left: i64,
    top: i64,
    outer_w: i64,
    outer_h: i64,
    sz: i64,
    emboss: bool,
    color: [u8; 3],
) {
    let outer = (sz / 2).max(15);
    let mid_th = sz.max(1);
    let (light, mid_c, dark) = threed_run_shade_triplet(color);
    let (top_cols, bot_cols) = if emboss {
        ([light, mid_c, dark], [dark, mid_c, light])
    } else {
        ([dark, mid_c, light], [light, mid_c, dark])
    };
    let thicknesses = [outer, mid_th, outer];
    // Top: grow +y from outer edge.
    let mut y = top;
    for i in 0..3 {
        paint_run_bdr_h(page, left, y, outer_w, thicknesses[i], top_cols[i], None);
        y = y.saturating_add(thicknesses[i]);
    }
    // Bottom: grow -y from outer bottom (paint outer band first at bottom).
    let mut yb = top.saturating_add(outer_h);
    for i in 0..3 {
        yb = yb.saturating_sub(thicknesses[i]);
        paint_run_bdr_h(page, left, yb, outer_w, thicknesses[i], bot_cols[i], None);
    }
    // Left: grow +x; same colors as top.
    let mut x = left;
    for i in 0..3 {
        paint_run_bdr_v(page, x, top, thicknesses[i], outer_h, top_cols[i], None);
        x = x.saturating_add(thicknesses[i]);
    }
    // Right: grow -x; same colors as bottom.
    let mut xr = left.saturating_add(outer_w);
    for i in 0..3 {
        xr = xr.saturating_sub(thicknesses[i]);
        paint_run_bdr_v(page, xr, top, thicknesses[i], outer_h, bot_cols[i], None);
    }
}

/// Official (t599): wave / dashDotStroked / doubleWave border-art diagonals.
/// PDF uses soft-mask tiles; we stamp 15-twip (1px@96) squares along locked
/// diagonal segments. Period 120twip (~8px@96); band depth from pad.
pub(super) fn paint_wave_art_bdr_box(
    page: &mut Page,
    left: i64,
    top: i64,
    outer_w: i64,
    outer_h: i64,
    kind: RunBorderKind,
    color: [u8; 3],
) {
    if outer_w <= 0 || outer_h <= 0 {
        return;
    }
    let px = 15i64; // 1px @96dpi in twip
    let period = 120i64;
    let seg = 60i64; // diagonal run ~4px
    let rows = match kind {
        RunBorderKind::DoubleWave => 2i64,
        _ => 1i64,
    };
    let dense = matches!(kind, RunBorderKind::DashDotStroked);
    let right = left.saturating_add(outer_w);
    let bottom = top.saturating_add(outer_h);

    let mut stamp = |x: i64, y: i64| {
        page.fills.push(RuleBlit {
            left_twip: x,
            top_twip: y,
            width_twip: px,
            thickness_twip: px,
            color,
        });
    };

    // Top: backslash diagonals (x+, y+); bottom: slash (x+, y-).
    for row in 0..rows {
        let y0 = top.saturating_add(row.saturating_mul(px.saturating_mul(3)));
        let y1 = bottom
            .saturating_sub(px)
            .saturating_sub(row.saturating_mul(px.saturating_mul(3)));
        let mut x = left;
        while x + seg <= right {
            for i in 0i64..4 {
                let dx = i.saturating_mul(px);
                // top \
                stamp(x.saturating_add(dx), y0.saturating_add(dx));
                // bottom /
                stamp(x.saturating_add(dx), y1.saturating_sub(dx));
                if dense {
                    stamp(
                        x.saturating_add(dx).saturating_add(px),
                        y0.saturating_add(dx),
                    );
                }
            }
            x = x.saturating_add(period);
        }
    }
    // Left/right vertical edges: slash stamps
    for row in 0..rows {
        let x0 = left.saturating_add(row.saturating_mul(px.saturating_mul(3)));
        let x1 = right
            .saturating_sub(px)
            .saturating_sub(row.saturating_mul(px.saturating_mul(3)));
        let mut y = top;
        while y + seg <= bottom {
            for i in 0i64..4 {
                let dy = i.saturating_mul(px);
                stamp(x0.saturating_add(dy), y.saturating_add(dy));
                stamp(x1.saturating_sub(dy), y.saturating_add(dy));
                if dense {
                    stamp(
                        x0.saturating_add(dy),
                        y.saturating_add(dy).saturating_add(px),
                    );
                }
            }
            y = y.saturating_add(period);
        }
    }
}

fn paint_run_bdr_h(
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
        page.fills.push(RuleBlit {
            left_twip: left,
            top_twip: top,
            width_twip: length,
            thickness_twip: th,
            color,
        });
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
            page.fills.push(RuleBlit {
                left_twip: x,
                top_twip: top,
                width_twip: seg,
                thickness_twip: th,
                color,
            });
        }
        x = x.saturating_add(on.saturating_add(off));
        i = i.saturating_add(1);
        if on.saturating_add(off) <= 0 {
            break;
        }
    }
}

fn paint_run_bdr_v(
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
        page.fills.push(RuleBlit {
            left_twip: left,
            top_twip: top,
            width_twip: th,
            thickness_twip: length,
            color,
        });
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
            page.fills.push(RuleBlit {
                left_twip: left,
                top_twip: y,
                width_twip: th,
                thickness_twip: seg,
                color,
            });
        }
        y = y.saturating_add(on.saturating_add(off));
        i = i.saturating_add(1);
        if on.saturating_add(off) <= 0 {
            break;
        }
    }
}

pub(super) fn text_line_advance_twip(line: &PendingText) -> Result<i64, Error> {
    Ok(line_advance_spaced_for_text(
        line.sz,
        line.line,
        &line.text,
        &line.fonts,
        line.bold,
        line.italic,
    )?
    .saturating_add(em_dot_extra_twip(line.sz, line.em)))
}

pub(super) fn typo_rows_of_text(
    line: &PendingText,
    first_w: i64,
    rest_w: i64,
    dpi: RenderDpi,
) -> Result<Vec<String>, Error> {
    if line.text.contains('\u{0c}') || line.text.contains('\u{0e}') {
        return Err(unsupported());
    }
    if line.mid_ptab_jc.is_some() {
        if line.text.contains('\t')
            || line.text.contains('\n')
            || line.text.contains('\u{0c}')
            || line.text.contains('\u{0e}')
            || line.char_spacing_twip != 0
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.vert_align != VertAlign::Baseline
            || line.w_scale_pct != 100
            || line.em != EmKind::None
            || line.outline
            || line.list_marker.is_some()
            || line.frame.is_some()
        {
            return Err(unsupported());
        }
        return Ok(vec![line.text.clone()]);
    }
    if line.text.contains('\t') {
        if line.text.contains('\n') {
            return Err(unsupported());
        }
        if line.char_spacing_twip != 0
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.vert_align != VertAlign::Baseline
            || line.w_scale_pct != 100
            || line.em != EmKind::None
        {
            return Err(unsupported());
        }
        return Ok(vec![line.text.clone()]);
    }
    if line.char_spacing_twip != 0
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.vert_align != VertAlign::Baseline
        || line.w_scale_pct != 100
    {
        let w = if line.w_scale_pct != 100 {
            typo_width_twip_scaled(
                &line.text,
                line.sz,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
                line.w_scale_pct,
            )?
        } else {
            typo_width_spaced(
                &line.text,
                line.sz,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
                line.char_spacing_twip,
            )?
        };
        if w <= first_w {
            return Ok(vec![line.text.clone()]);
        }
        // Wrapping plus character spacing, hyphen marks, vertAlign, or w:w was not official-exported.
        return Err(unsupported());
    }
    if line.word_wrap_off && first_w != rest_w {
        // Official typo was measured on default indents only.
        return Err(unsupported());
    }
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
    reject_bidi_wrap(line, &rows)?;
    if line.mirror_indents && rows.len() > 1 {
        // Official typo of mirrorIndents plus indent was measured on a
        // short unwrapped first-page Hello only.
        return Err(unsupported());
    }
    if !matches!(line.text_align, TextAlign::None) && rows.len() > 1 {
        // Official typo of textAlignment was measured on a short unwrapped Hello.
        return Err(unsupported());
    }
    Ok(rows)
}

pub(super) fn first_section_text(text: &str) -> &str {
    text.split('\u{0c}')
        .next()
        .unwrap_or(text)
        .split('\u{0e}')
        .next()
        .unwrap_or(text)
}

fn body_plain_latin_row(row: &str) -> bool {
    let mut saw_ink = false;
    for ch in row.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if !ch.is_ascii() || is_east_asia_char(ch) {
            return false;
        }
        saw_ink = true;
    }
    saw_ink
}

fn body_plain_undecorated(line: &PendingText) -> bool {
    line.frame.is_none()
        && line.pbdr.is_none()
        && line.run_bdr.is_none()
        && line.highlight.is_none()
        && line.shd_fill.is_none()
        && line.underline == UnderlineKind::None
        && line.strike == StrikeKind::None
        && line.em == EmKind::None
        && !line.outline
        && !line.emboss
        && !line.imprint
        && !line.shadow
        && !line.ea_combine
        && !line.ea_vert
        && !line.bidi
        && !line.super_script
        && line.vert_align == VertAlign::Baseline
        && line.list_marker.is_none()
}

/// 最小行距撑大行框时，按该行有效字体的普通单倍行高下移绘制顶。
/// 行推进仍由 `line_advance_spaced_for_text` 决定。`atLeast` 不大于 0、未撑大、或缺字体度量时保持原行顶。
fn at_least_plain_latin_paint_top(
    plain_body_baseline: bool,
    line: &PendingText,
    row: &str,
    line_top: i64,
) -> Result<Option<i64>, Error> {
    let LineSpacing::AtLeast(height) = line.line else {
        return Ok(None);
    };
    if !plain_body_baseline
        || height <= 0
        || !body_plain_undecorated(line)
        || !body_plain_latin_row(row)
        || face_word_line_ratio(line.sz, &line.fonts.ascii, line.bold, line.italic).is_none()
    {
        return Ok(None);
    }
    let single = line_advance_twip_for_text(line.sz, row, &line.fonts, line.bold, line.italic)?;
    if height <= single {
        return Ok(None);
    }
    Ok(Some(line_top.saturating_add(height.saturating_sub(single))))
}

/// Official typo on default 11 pt Calibri exact line: baseline shift vs
/// omitted textAlignment is constant across exact 240/480/720.
/// top +10.44 pt, center +3.84 pt, bottom -1.44 pt, stored as twips.
/// Measured auto/atLeast short Hello: center/top/bottom are ink no-ops.
pub(super) const TEXT_ALIGN_TOP_DY_TWIP: i64 = 209;
pub(super) const TEXT_ALIGN_CENTER_DY_TWIP: i64 = 77;
pub(super) const TEXT_ALIGN_BOTTOM_DY_TWIP: i64 = -29;

pub(super) fn text_align_dy_twip(line: &PendingText) -> Result<i64, Error> {
    if matches!(line.text_align, TextAlign::None) {
        return Ok(0);
    }
    if line.sz != DEFAULT_SZ {
        // Official (t378) exact/480 short Latin Hello at measured half-point
        // sizes 28/44/56/66: center/top/bottom shift the run baseline vs the
        // same-size omitted textAlignment. Shifts are the measured PDF deltas,
        // stored as twips. Other sizes, and non-default sizes on auto/atLeast
        // or other exact values, stay NI.
        if !matches!(line.line, LineSpacing::Exact(480)) {
            return Err(unsupported());
        }
        let (top, center, bottom) = match line.sz {
            28 => (264, 96, -36),
            44 => (415, 151, -58),
            56 => (530, 192, -74),
            66 => (626, 226, -89),
            _ => return Err(unsupported()),
        };
        return Ok(match line.text_align {
            TextAlign::None => 0,
            TextAlign::Top => top,
            TextAlign::Center => center,
            TextAlign::Bottom => bottom,
        });
    }
    match line.line {
        // Official 96 dpi ink of center/top/bottom on measured auto and
        // atLeast short Hello is byte-identical to the same spacing without
        // textAlignment (PDF text origin may drift 0.12 pt; do not invent a
        // shift). Measured auto: 240/360/480/600/720/800/900/960/1080/1200;
        // atLeast: 240/360/480/720/960/1200/1440.
        LineSpacing::Auto {
            two_hundred_fortieths: 240 | 360 | 480 | 600 | 720 | 800 | 900 | 960 | 1080 | 1200,
        }
        | LineSpacing::AtLeast(240 | 360 | 480 | 720 | 960 | 1200 | 1440) => Ok(0),
        LineSpacing::Exact(_) => Ok(match line.text_align {
            TextAlign::None => 0,
            TextAlign::Top => TEXT_ALIGN_TOP_DY_TWIP,
            TextAlign::Center => TEXT_ALIGN_CENTER_DY_TWIP,
            TextAlign::Bottom => TEXT_ALIGN_BOTTOM_DY_TWIP,
        }),
        _ => Err(unsupported()),
    }
}

/// Official (t580): eastAsianLayout combine=1 + vert=1 on short CJK.
/// ExportAsFixedFormat paints half-sz upright glyphs stacked top-to-bottom
/// (same x), not +90 rotation. Line box keeps body sz. Measured on 你好 @11pt:
/// each glyph sz/2; vertical pitch = half line advance; stack centered in the
/// body line box (same centering rule as combine-only).
fn place_ea_combine_vert_row(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    typo_left: i64,
    content_w: i64,
    y: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let _ = dpi;
    if line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.list_marker.is_some()
        || line.outline
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.run_bdr.is_some()
        || line.highlight.is_some()
        || line.shd_fill.is_some()
        || line.pbdr.is_some()
        || line.frame.is_some()
        || line.emboss
        || line.imprint
        || line.shadow
        || line.bidi
        || line.em != EmKind::None
        || !matches!(line.jc.unwrap_or(AlignPara::Left), AlignPara::Left)
        || line.sz != DEFAULT_SZ
        || line.sz < 2
    {
        return Err(unsupported());
    }
    let chars: Vec<char> = row.chars().collect();
    // Measured: two CJK. Longer / Latin stacks stay NI until sized.
    if chars.len() != 2 || !chars.iter().all(|ch| *ch > '\u{7f}') {
        return Err(unsupported());
    }
    let paint_sz = line.sz / 2;
    let body_adv = text_line_advance_twip(line)?;
    let half_adv = line_advance_spaced(paint_sz, line.line)?;
    let stack_h = half_adv.saturating_mul(chars.len() as i64);
    let dy0 = ((body_adv.saturating_sub(stack_h)) / 2).max(0);
    // body_w is the line content box (same as combine-only), not one em —
    // paint_text rejects typo_width > body_w (half-sz CJK can exceed sz*10 px).
    for (i, ch) in chars.iter().enumerate() {
        let top = y
            .saturating_add(dy0)
            .saturating_add(half_adv.saturating_mul(i as i64));
        page.texts.push(TextLine {
            text: ch.to_string(),
            sz: paint_sz,
            left_twip: typo_left,
            paint_origin_x: -1.0,
            top_twip: top,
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
            auto_space: line.auto_space,
        });
    }
    Ok(())
}

/// Official (t601): eastAsianLayout vert=1 — GDI +90, advance up.
/// Measured on short CJK (≤4) and Latin Hello (5) (t471u ea-vert1).
fn place_ea_vert_row(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    typo_left: i64,
    y: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    use super::export_layout::RotatedTextLine;
    if line.ea_combine
        || line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.list_marker.is_some()
        || line.outline
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.run_bdr.is_some()
        || line.highlight.is_some()
        || line.shd_fill.is_some()
        || line.pbdr.is_some()
        || line.frame.is_some()
        || line.emboss
        || line.imprint
        || line.shadow
        || line.bidi
        || !matches!(line.jc.unwrap_or(AlignPara::Left), AlignPara::Left)
        || row.chars().count() > 5
    {
        return Err(unsupported());
    }
    let text_w = typo_width_twip(row, line.sz, &line.fonts, dpi, line.bold, line.italic)?;
    // +90: typo top-left at bottom of glyph column (= y + text_w for advance-up).
    let origin_top = y.saturating_add(text_w);
    page.rotated_texts.push(RotatedTextLine {
        text: row.to_string(),
        sz: line.sz,
        origin_left_twip: typo_left,
        origin_top_twip: origin_top,
        body_w_twip: text_w.saturating_add(40),
        fonts: line.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        escapement_deg: 90.0,
    });
    Ok(())
}

/// Official (t601): combine=1 paints half-sz glyphs; line box keeps body sz.
fn place_ea_combine_row(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    typo_left: i64,
    content_w: i64,
    origin_left: i64,
    content_right: i64,
    y: i64,
    dpi: RenderDpi,
    first_typo: bool,
    last_typo: bool,
) -> Result<(), Error> {
    if line.ea_vert
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.list_marker.is_some()
        || line.outline
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.run_bdr.is_some()
        || line.highlight.is_some()
        || line.emboss
        || line.imprint
        || line.shadow
        || line.bidi
        || !matches!(line.jc.unwrap_or(AlignPara::Left), AlignPara::Left)
        || line.sz < 2
    {
        return Err(unsupported());
    }
    let paint_sz = (line.sz / 2).max(1);
    // Vertically center half-size glyphs in the body line box (official PDF).
    let body_adv = text_line_advance_twip(line)?;
    let half_adv = line_advance_spaced(paint_sz, line.line)?;
    let dy = ((body_adv.saturating_sub(half_adv)) / 2).max(0);
    let _ = (first_typo, last_typo, origin_left, content_right);
    let mut left = typo_left;
    let brackets = match line.ea_combine_brackets {
        1 => Some(("(", ")")),
        2 => Some(("[", "]")),
        3 => Some(("<", ">")),
        4 => Some(("{", "}")),
        _ => None,
    };
    if let Some((open, _)) = brackets {
        let open_w = typo_width_run(
            open,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            100,
            0,
        )?;
        page.texts.push(TextLine {
            text: open.to_string(),
            sz: line.sz,
            left_twip: left,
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
            auto_space: line.auto_space,
        });
        left = left.saturating_add(open_w);
    }
    let combine_w = typo_width_run(
        row,
        paint_sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        100,
        0,
    )?;
    page.texts.push(TextLine {
        text: row.to_string(),
        sz: paint_sz,
        left_twip: left,
        paint_origin_x: -1.0,
        top_twip: y.saturating_add(dy),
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
        auto_space: line.auto_space,
    });
    if let Some((_, close)) = brackets {
        left = left.saturating_add(combine_w);
        page.texts.push(TextLine {
            text: close.to_string(),
            sz: line.sz,
            left_twip: left,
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
            auto_space: line.auto_space,
        });
    }
    Ok(())
}

pub(super) fn place_text_row(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    typo_left: i64,
    content_w: i64,
    origin_left: i64,
    content_right: i64,
    y: i64,
    dpi: RenderDpi,
    first_typo: bool,
    last_typo: bool,
    plain_body_baseline: bool,
) -> Result<(), Error> {
    // 先保留行框顶。普通正文的最小行距可下移绘制顶，再叠加已覆盖的 textAlignment 相对位移。
    let line_top = y;
    let align_dy = text_align_dy_twip(line)?;
    let y = line_top.saturating_add(align_dy);
    // Official (t580/t601): combine=1 + vert=1 → half-sz upright stacked (not rotated).
    if line.ea_vert && line.ea_combine {
        return place_ea_combine_vert_row(page, line, row, typo_left, content_w, y, dpi);
    }
    // Official (t601): eastAsianLayout vert=1 → +90 escapement on short run.
    if line.ea_vert {
        return place_ea_vert_row(page, line, row, typo_left, y, dpi);
    }
    // Official (t601): combine=1 → paint glyphs at half sz; line metrics stay body sz.
    if line.ea_combine {
        return place_ea_combine_row(
            page,
            line,
            row,
            typo_left,
            content_w,
            origin_left,
            content_right,
            y,
            dpi,
            first_typo,
            last_typo,
        );
    }
    if line.outline
        && (line.frame.is_some()
            || line.list_marker.is_some()
            || line.has_no_break_hyphen
            || line.has_soft_hyphen)
    {
        // Official outline+highlight/spacing/strike/u/w:w/em measured on plain
        // left Hello. frame / list / hyphen stay NI.
        return Err(unsupported());
    }
    // Official emboss+Single underline (ExportAsFixedFormat PDF): same three-layer
    // emboss recipe as glyphs (gray #999 @ origin, black @ -1.92pt, black @ -0.96pt),
    // with emboss origin at plain underline_single_slot + (0.96pt, 0.96pt) so the
    // final black layer coincides with the plain single slot. Other
    // emboss/imprint/shadow x underline/em/highlight/outline stacks stay NI.
    let emboss_single_ul =
        line.emboss && !line.imprint && !line.shadow && line.underline == UnderlineKind::Single;
    if (line.emboss || line.imprint || line.shadow)
        && (line.outline
            || line.frame.is_some()
            || line.list_marker.is_some()
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.em != EmKind::None
            || line.highlight.is_some()
            || (line.underline != UnderlineKind::None && !emboss_single_ul)
            || line.run_bdr.is_some())
    {
        // Official emboss/imprint/shadow: strike stack measured for shadow+single (t397).
        // underline (except emboss+Single above)/em/highlight/outline/frame/list/hyphen/bdr stay NI.
        return Err(unsupported());
    }
    if (line.emboss || line.imprint) && line.strike != StrikeKind::None {
        // Official emboss/imprint + strike not measured; shadow+strike is (t397).
        return Err(unsupported());
    }
    if line.shadow && line.strike != StrikeKind::None && line.strike != StrikeKind::Single {
        return Err(unsupported());
    }
    if line.emboss && line.imprint {
        return Err(unsupported());
    }
    if (line.emboss || line.imprint) && line.shadow {
        return Err(unsupported());
    }
    if !line.bar_tabs_twip.is_empty() && (line.frame.is_some() || line.list_marker.is_some()) {
        // Official tabs bar + frame/list was not measured.
        return Err(unsupported());
    }
    if line.outline && matches!(line.vert_align, VertAlign::Super | VertAlign::Sub) {
        // Official outline + Super/Sub: same hollow paint at script origin.
        // Body sizes limited to the vertAlign script-shift table.
        // SameBaseline (smallCaps reduced glyphs + outline) needs no script shift.
        let _ = vert_align_script_shift_twip(line.sz, line.vert_align)?;
    }
    if first_typo {
        place_list_marker(page, line, typo_left, y, content_w)?;
    }
    if !line.bar_tabs_twip.is_empty() {
        // Official tabs val=bar: 0.14pt black vertical rule at margin+pos.
        // y spans para box: with before-spacing, top is still para top (y - before).
        let adv = text_line_advance_twip(line)?;
        let bar_top = if first_typo {
            y.saturating_sub(line.before_twip.max(0))
        } else {
            y
        };
        let bar_bottom = y.saturating_add(adv);
        let height = bar_bottom.saturating_sub(bar_top).max(1);
        // 0.14pt ≈ 2.8 twips; RuleBlit .max(1)px solid at 96dpi.
        const TAB_BAR_STROKE_TWIP: i64 = 3;
        for &pos in &line.bar_tabs_twip {
            page.rules.push(RuleBlit {
                left_twip: origin_left.saturating_add(pos),
                top_twip: bar_top,
                width_twip: TAB_BAR_STROKE_TWIP,
                thickness_twip: height,
                color: [0, 0, 0],
            });
        }
    }
    if let Some(paint) = line.shd_fill {
        let width = content_right.saturating_sub(origin_left);
        let height = text_line_advance_twip(line)?;
        push_shd_paint(page, origin_left, y, width, height, paint);
    }
    if let Some(paint) = line.highlight {
        let height = text_line_advance_twip(line)?;
        let tw = typo_width_run(
            row,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.w_scale_pct,
            line.char_spacing_twip,
        )?;
        push_shd_paint(page, typo_left, y, tw.max(0), height, paint);
    }
    let bdr_shadow_shift = line.run_bdr.map(run_bdr_origin_shift_twip).unwrap_or(0);
    if let Some(bdr) = line.run_bdr {
        // Official: outer box = typo box inflated by 2*(space+sz), top-left at typo origin.
        // Height is the plain line advance (not em_dot_extra); em/ul marks may
        // ink slightly past the bottom like official Export.
        // Super/Sub + bdr: same body-origin height/y; width uses super_sz typo
        // (script shrink), not body typo width.
        // Official (t577) shadow: main+typo origin shift +(sz,sz); L painted in paint_run_bdr.
        let height = line_advance_spaced(line.sz, line.line)?;
        let bdr_sz = if matches!(line.vert_align, VertAlign::Super | VertAlign::Sub) {
            let _ = vert_align_script_shift_twip(line.sz, line.vert_align)?;
            super_sz(line.sz)
        } else {
            line.sz
        };
        let tw = typo_width_run(
            row,
            bdr_sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.w_scale_pct,
            line.char_spacing_twip,
        )?;
        paint_run_bdr(
            page,
            typo_left.saturating_add(bdr_shadow_shift),
            y.saturating_add(bdr_shadow_shift),
            tw.max(0),
            height,
            bdr,
        );
    }
    if line.perm_brackets {
        paint_perm_brackets(page, line, row, typo_left, y, dpi)?;
    }
    if let Some(jc) = line.mid_ptab_jc {
        // Official (t554): prefix at left; suffix center|right on the body box.
        if line.outline
            || line.frame.is_some()
            || line.list_marker.is_some()
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.char_spacing_twip != 0
            || line.vert_align != VertAlign::Baseline
            || line.w_scale_pct != 100
            || line.em != EmKind::None
            || line.highlight.is_some()
            || line.underline != UnderlineKind::None
            || line.strike != StrikeKind::None
            || line.run_bdr.is_some()
            || line.emboss
            || line.imprint
            || line.shadow
            || row.contains('\t')
            || row.contains('\n')
            || row.contains('\u{0c}')
            || row.contains('\u{0e}')
        {
            return Err(unsupported());
        }
        match line.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
        let mut bits = row.split(super::wrap_indent::PTAB_MID_MARK);
        let prefix = bits.next().unwrap_or("");
        let suffix = bits.next().ok_or_else(unsupported)?;
        if bits.next().is_some() || prefix.is_empty() || suffix.is_empty() {
            return Err(unsupported());
        }
        let mut prefix_left = typo_left;
        let mut suffix_left = typo_left;
        for (seg, seg_jc) in [(prefix, None), (suffix, Some(jc))] {
            let left_twip = align_text_left(
                typo_left,
                content_w,
                seg,
                line.sz,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
                seg_jc,
            )?;
            if seg_jc.is_none() {
                prefix_left = left_twip;
            } else {
                suffix_left = left_twip;
            }
            page.texts.push(TextLine {
                text: seg.to_string(),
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
                pair_kern: line.pair_kern,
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
        let prefix_w = typo_width_run(
            prefix,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.w_scale_pct,
            0,
        )?;
        push_ptab_leader_fill(
            page,
            line,
            y,
            content_w,
            dpi,
            prefix_left.saturating_add(prefix_w),
            suffix_left,
            line.ptab_leader,
        )?;
        return Ok(());
    }
    if row.contains('\t') {
        if line.outline {
            return Err(unsupported());
        }
        match line.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
        if line.indent_right != 0 {
            return Err(unsupported());
        }
        if line.char_spacing_twip != 0
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.vert_align != VertAlign::Baseline
            || line.w_scale_pct != 100
        {
            return Err(unsupported());
        }
        let (segs, leader_fills) = tab_segments(
            row,
            typo_left,
            origin_left,
            content_right,
            line.tab_stop_twip,
            &line.custom_tabs,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
        )?;
        for (x, text) in segs {
            page.texts.push(TextLine {
                text,
                sz: line.sz,
                left_twip: x,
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
                justify: JustifyPaint::None,
                justify_gap_twip: 0,
                justify_rem: 0,
                auto_space: line.auto_space,
            });
        }
        for (start, end, leader) in leader_fills {
            push_ptab_leader_fill(page, line, y, content_w, dpi, start, end, leader)?;
        }
        return Ok(());
    }
    if row.contains('\n') || row.contains('\u{0c}') || row.contains('\u{0e}') {
        return Err(unsupported());
    }
    if matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute))
        && (line.char_spacing_twip != 0
            || line.w_scale_pct != 100
            || line.vert_align != VertAlign::Baseline
            || line.highlight.is_some()
            || line.underline != UnderlineKind::None
            || line.strike != StrikeKind::None
            || line.em != EmKind::None
            || line.list_marker.is_some()
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.text.contains('\n')
            || line.text.contains('\u{0c}')
            || line.text.contains('\u{0e}'))
    {
        return Err(unsupported());
    }
    if line.em != EmKind::None
        && (matches!(line.vert_align, VertAlign::SameBaseline)
            || line.shd_fill.is_some()
            || line.pbdr.is_some()
            || line.list_marker.is_some()
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.super_script
            || line.text.contains('\t')
            || line.text.contains('\n')
            || line.text.contains('\u{0c}')
            || line.text.contains('\u{0e}'))
    {
        // Official em stacks with strike/ul/highlight/spacing/w:w (measured).
        // Official t655: em + Super/Sub uses the same emphasis dy keyed by the
        // painted script size, relative to the script letter top (not body top).
        // SameBaseline / para chrome / hyphen stacks stay NI.
        return Err(unsupported());
    }
    if line.em != EmKind::None && matches!(line.vert_align, VertAlign::Super | VertAlign::Sub) {
        // Script-shift table must cover body size (same as plain Super/Sub).
        let _ = vert_align_script_shift_twip(line.sz, line.vert_align)?;
    }
    let em_ok = match line.em {
        EmKind::Comma => matches!(
            line.sz,
            DEFAULT_SZ | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
        ),
        EmKind::Circle => matches!(
            line.sz,
            DEFAULT_SZ | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
        ),
        _ => true,
    };
    if matches!(line.em, EmKind::Comma | EmKind::Circle) && !em_ok {
        // Comma Yu Gothic U+3001: GDI+ may paint empty at >=28pt; Face falls back to gray8.
        return Err(unsupported());
    }
    let bdr_content_inset = line
        .run_bdr
        .map(run_bdr_threed_content_inset_twip)
        .unwrap_or(0);
    let left_twip = align_text_left(
        typo_left,
        content_w,
        row,
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        resolve_bidi_jc(line.jc, line.bidi),
    )?
    .saturating_add(bdr_shadow_shift)
    .saturating_add(bdr_content_inset);
    let paint_line_top =
        match at_least_plain_latin_paint_top(plain_body_baseline, line, row, line_top)? {
            Some(top) => top.saturating_add(align_dy),
            None => y,
        };
    let (paint_sz, top_twip) = if line.vert_align == VertAlign::Baseline {
        (
            line.sz,
            paint_line_top
                .saturating_add(bdr_shadow_shift)
                .saturating_add(bdr_content_inset),
        )
    } else {
        let paint_sz = super_sz(line.sz);
        (
            paint_sz,
            vert_align_top_twip(
                y,
                line.sz,
                paint_sz,
                line.vert_align,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
            )?
            .saturating_add(bdr_shadow_shift)
            .saturating_add(bdr_content_inset),
        )
    };
    let measured = row.trim_end_matches(' ');
    let typo_w = if measured.is_empty() {
        0
    } else if line.pair_kern {
        typo_width_kerned_twip(measured, line.sz, &line.fonts, dpi, line.bold, line.italic)?
    } else {
        typo_width_twip(measured, line.sz, &line.fonts, dpi, line.bold, line.italic)?
    };
    let (justify, justify_gap_twip, justify_rem, w_scale_pct) = if let Some(fit_w) =
        line.fit_text_twip
    {
        // Official (t580): fitText val>0 and natural ≤ val expands equal
        // inter-char gaps to fill val twips (Distribute).
        // Official (t589): natural > val compresses via the same advance
        // scale as w:w, pct = round(val * 100 / natural) on Latin Hello
        // (byte-identical to the matching w:w). Single-char with natural ≤
        // val stays distribute (no gaps ≡ omitted).
        if line.char_spacing_twip != 0
            || line.w_scale_pct != 100
            || line.pair_kern
            || line.bidi
            || !matches!(line.jc.unwrap_or(AlignPara::Left), AlignPara::Left)
        {
            return Err(unsupported());
        }
        if typo_w > fit_w {
            let pct = ((fit_w.saturating_mul(100) + typo_w / 2) / typo_w).clamp(1, 99);
            let (j, g, r) = justify_plan(row, line.jc, last_typo, content_w, typo_w)?;
            (j, g, r, pct as u32)
        } else {
            let (j, g, r) = justify_plan(row, Some(AlignPara::Distribute), true, fit_w, typo_w)?;
            (j, g, r, 100u32)
        }
    } else {
        let (j, g, r) = justify_plan(row, line.jc, last_typo, content_w, typo_w)?;
        (j, g, r, line.w_scale_pct)
    };
    page.texts.push(TextLine {
        text: row.to_string(),
        sz: paint_sz,
        left_twip,
        paint_origin_x: -1.0,
        top_twip,
        body_w_twip: content_w,
        fonts: line.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        super_script: false,
        vert_align: line.vert_align,
        body_sz: line.sz,
        char_spacing_twip: line.char_spacing_twip,
        pair_kern: line.pair_kern,
        w_scale_pct,
        underline: line.underline,
        underline_color: line.underline_color,
        strike: line.strike,
        outline: line.outline,
        outline_width_pt: line.outline_width_pt,
        outline_color: line.outline_color,
        outline_fill_under: line.outline_fill_under,
        outline_algn_inset: line.outline_algn_inset,
        outline_cmpd_dbl: line.outline_cmpd_dbl,
        emboss: line.emboss,
        imprint: line.imprint,
        shadow: line.shadow,
        justify,
        justify_gap_twip,
        justify_rem,
        auto_space: line.auto_space,
    });
    // Official leading ptab center|right + leader (t573): fill [body, text).
    push_ptab_leader_fill(
        page,
        line,
        y,
        content_w,
        dpi,
        typo_left,
        left_twip,
        line.ptab_leader,
    )?;
    if line.em != EmKind::None {
        // Baseline: marks keyed by body sz at body top (place_em_marks).
        // Super/Sub (t655): same emphasis dy/face keyed by paint_sz at script top.
        if matches!(line.vert_align, VertAlign::Super | VertAlign::Sub) {
            place_em_marks_on_run(
                page,
                line.em,
                row,
                paint_sz,
                paint_sz,
                &line.fonts,
                line.color,
                line.bold,
                line.italic,
                w_scale_pct,
                left_twip,
                top_twip,
                content_w,
                dpi,
                line.vert_align,
            )?;
        } else {
            place_em_marks(page, line, row, left_twip, y, content_w, dpi)?;
        }
    }
    Ok(())
}

/// Place em marks for one mixed/smallCaps/script seg. Mark face/dy keyed by
/// body_sz (pass paint_sz for Super/Sub so dy matches painted letter size;
/// pass run body_sz for baseline/smallCaps). Letter advances keyed by paint_sz.

/// Official script comma mark face: MS Mincho when present; otherwise MS Gothic.
/// When GDI cannot open MS Mincho by name (Windows cloud font not registered for
/// CreateFontW), privately register the CloudFonts copy under LOCALAPPDATA and
/// retry before falling back to MS Gothic.
fn open_script_comma_mark_face(mark_sz: u32, dpi: RenderDpi) -> Result<(Face, RunFonts), Error> {
    let primary = "MS Mincho";
    let mark_fonts = |name: &str| RunFonts {
        ascii: name.into(),
        east_asia: name.into(),
        cs: String::new(),
        cs_on: false,
        sz: DEFAULT_SZ,
    };
    let is_mincho = |actual: &str| {
        actual.eq_ignore_ascii_case("MS Mincho")
            || actual.to_ascii_lowercase().contains("mincho")
            || actual.contains("明朝")
    };
    let face = open_run_face(mark_sz, dpi, primary, false, false)?;
    if is_mincho(face.family_name()) {
        return Ok((face, mark_fonts(primary)));
    }
    drop(face);
    if crate::xlsx::ensure_ms_mincho_cloud_font() {
        let face = open_run_face(mark_sz, dpi, primary, false, false)?;
        if is_mincho(face.family_name()) {
            return Ok((face, mark_fonts(primary)));
        }
    }
    let fallback = "MS Gothic";
    let face = open_run_face(mark_sz, dpi, fallback, false, false)?;
    Ok((face, mark_fonts(fallback)))
}

pub(super) fn place_em_marks_on_run(
    page: &mut Page,
    em: EmKind,
    row: &str,
    paint_sz: u32,
    body_sz: u32,
    fonts: &RunFonts,
    color: [u8; 3],
    bold: bool,
    italic: bool,
    w_scale_pct: u32,
    left_twip: i64,
    y: i64,
    content_w: i64,
    dpi: RenderDpi,
    vert_align: VertAlign,
) -> Result<(), Error> {
    let script_comma =
        matches!(em, EmKind::Comma) && matches!(vert_align, VertAlign::Super | VertAlign::Sub);
    if script_comma {
        // Official Super/Sub comma (ExportAsFixedFormat PDF): MS Mincho U+3001,
        // mark_sz_hp = paint_sz - ceil(paint_sz/18), PDF Tm baseline = script
        // letter baseline - mark_sz/2 pt (screen: subtract delta). PDF Tm is the
        // glyph baseline, not the ink bottom: MS Mincho U+3001 ink extends below
        // that Tm (~0.9pt @6.48pt / ~2.4pt @17pt). Place mark Face baseline at
        // that Tm (top = baseline - typo_ascent); do not retarget ink bottom to Tm.
        // When MS Mincho is not registered for CreateFontW (Windows cloud font),
        // open_script_comma_mark_face privately registers the CloudFonts copy.
        // If that is unavailable, fall back to MS Gothic for metrics/paint.
        let units = (paint_sz + 17) / 18;
        let mark_sz = paint_sz.saturating_sub(units).max(8);
        let glyph = '\u{3001}';
        let letter_face = open_run_face(paint_sz, dpi, &fonts.ascii, bold, italic)?;
        let (mark_face, mark_fonts) = open_script_comma_mark_face(mark_sz, dpi)?;
        let Some(ink_cx_px) = mark_face.typo_ink_center_x(glyph) else {
            return Err(unsupported());
        };
        let dpi_f = dpi.get();
        let ink_cx_twip = (ink_cx_px * 1440.0 / dpi_f).round() as i64;
        let letter_top_px = f64::from(twip_px_unclamped(y, dpi)?);
        // GDI+ DrawString and gray8 place the visual baseline at top+tmAscent
        // (Face::line_height), not otmAscent. Calibri tm/otm differ by ~6px @7pt/300;
        // using otm here left the comma mark ~one internal-leading too high.
        let letter_ascent = letter_face.line_height();
        let mark_ascent = mark_face.line_height();
        let delta_px = f64::from(mark_sz) / 2.0 * dpi_f / 72.0;
        let mark_baseline_px = letter_top_px + letter_ascent - delta_px;
        let mark_top_px = mark_baseline_px - mark_ascent;
        let mark_top = (mark_top_px * 1440.0 / dpi_f).round() as i64;
        let mut x = left_twip;
        for ch in row.chars() {
            if ch == '\t' || ch == '\n' || ch == '\u{0c}' || ch == '\u{0e}' {
                return Err(unsupported());
            }
            let g = ch.to_string();
            let adv = typo_width_twip_scaled(&g, paint_sz, fonts, dpi, bold, italic, w_scale_pct)?;
            if !ch.is_whitespace() {
                let mark_left = x + adv / 2 - ink_cx_twip;
                page.texts.push(TextLine {
                    text: glyph.to_string(),
                    sz: mark_sz,
                    left_twip: mark_left,
                    paint_origin_x: -1.0,
                    top_twip: mark_top,
                    body_w_twip: content_w,
                    fonts: mark_fonts.clone(),
                    color,
                    bold: false,
                    italic: false,
                    super_script: false,
                    vert_align: VertAlign::Baseline,
                    body_sz: mark_sz,
                    char_spacing_twip: 0,
                    pair_kern: false,
                    w_scale_pct,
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
            }
            x = x.saturating_add(adv);
        }
        return Ok(());
    }
    let (font, glyph, dy_twip) = match em {
        EmKind::None => return Ok(()),
        EmKind::Dot | EmKind::UnderDot => ("宋体", '．', i64::from(body_sz) * 10 * 5 / 13),
        EmKind::Comma => ("Yu Gothic", '、', -i64::from(body_sz) * 10 * 72 / 55),
        EmKind::Circle => ("Malgun Gothic", '˚', -i64::from(body_sz) * 10 * 5 / 13),
    };
    let mark_fonts = RunFonts {
        ascii: font.into(),
        east_asia: font.into(),
        cs: String::new(),
        cs_on: false,
        sz: DEFAULT_SZ,
    };
    let mark_face = open_run_face(body_sz, dpi, &mark_fonts.east_asia, false, false)?;
    let Some(ink_cx_px) = mark_face.typo_ink_center_x(glyph) else {
        return Err(unsupported());
    };
    let dpi_f = dpi.get();
    let ink_cx_twip = (ink_cx_px * 1440.0 / dpi_f).round() as i64;
    let mark_top = y.saturating_add(dy_twip);
    let mut x = left_twip;
    for ch in row.chars() {
        if ch == '\t' || ch == '\n' || ch == '\u{0c}' || ch == '\u{0e}' {
            return Err(unsupported());
        }
        let g = ch.to_string();
        let adv = typo_width_twip_scaled(&g, paint_sz, fonts, dpi, bold, italic, w_scale_pct)?;
        if !ch.is_whitespace() {
            let mark_left = x + adv / 2 - ink_cx_twip;
            page.texts.push(TextLine {
                text: glyph.to_string(),
                sz: body_sz,
                left_twip: mark_left,
                paint_origin_x: -1.0,
                top_twip: mark_top,
                body_w_twip: content_w,
                fonts: mark_fonts.clone(),
                color,
                bold: false,
                italic: false,
                super_script: false,
                vert_align: VertAlign::Baseline,
                body_sz,
                char_spacing_twip: 0,
                pair_kern: false,
                w_scale_pct,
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
        }
        x = x.saturating_add(adv);
    }
    Ok(())
}

fn ptab_leader_char(leader: super::story_build::PtabLeader) -> Option<char> {
    use super::story_build::PtabLeader;
    match leader {
        PtabLeader::None => None,
        PtabLeader::Dot => Some('.'),
        PtabLeader::Hyphen => Some('-'),
        PtabLeader::Underscore => Some('_'),
        PtabLeader::MiddleDot => Some('\u{00b7}'),
    }
}

/// Official (t573): pack leader glyphs at natural typo advances into [start, end).
pub(super) fn push_ptab_leader_fill(
    page: &mut Page,
    line: &PendingText,
    y: i64,
    content_w: i64,
    dpi: RenderDpi,
    start_twip: i64,
    end_twip: i64,
    leader: super::story_build::PtabLeader,
) -> Result<(), Error> {
    let Some(ch) = ptab_leader_char(leader) else {
        return Ok(());
    };
    if end_twip <= start_twip {
        return Ok(());
    }
    if line.outline
        || line.frame.is_some()
        || line.list_marker.is_some()
        || line.char_spacing_twip != 0
        || line.vert_align != VertAlign::Baseline
        || line.w_scale_pct != 100
        || line.em != EmKind::None
        || line.pair_kern
    {
        return Err(unsupported());
    }
    let one = ch.to_string();
    let step = typo_width_run(
        &one,
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        100,
        0,
    )?;
    if step <= 0 {
        return Ok(());
    }
    let gap = end_twip.saturating_sub(start_twip);
    let n = gap / step;
    if n <= 0 {
        return Ok(());
    }
    let n = usize::try_from(n).map_err(|_| unsupported())?;
    let text: String = std::iter::repeat_n(ch, n).collect();
    page.texts.push(TextLine {
        text,
        sz: line.sz,
        left_twip: start_twip,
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
        auto_space: line.auto_space,
    });
    Ok(())
}

pub(super) fn place_em_marks(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    left_twip: i64,
    y: i64,
    content_w: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    // Official Export paints one regular mark per visible non-space letter,
    // at the run size and run color (the mark face stays regular even when
    // the run is bold). Letter typo origins are unchanged. The typo origin
    // of the mark is not at typo-advance/2; it is the letter typo-advance
    // center minus that mark glyph's ink-center offset (a Face metric).
    // A typo_ascent_px difference between the letter face and the mark face
    // is not used to invent a center/ascent compensation.
    //
    // underDot is typo-identical to em=dot: SimSun U+FF0E, typo baseline
    // +5/13 em, typo line advance +4/13 em.
    // comma at default 11 pt regular uses Yu Gothic U+3001 with typo
    // baseline -72/55 em (official 14.4 pt at 11 pt).
    // circle at default 11 pt regular uses Malgun Gothic U+02DA with typo
    // baseline -5/13 em (official 4.2 pt at 11 pt).
    let (font, glyph, dy_twip) = match line.em {
        EmKind::None => return Ok(()),
        EmKind::Dot | EmKind::UnderDot => ("宋体", '\u{ff0e}', i64::from(line.sz) * 10 * 5 / 13),
        EmKind::Comma => ("Yu Gothic", '\u{3001}', -i64::from(line.sz) * 10 * 72 / 55),
        EmKind::Circle => (
            "Malgun Gothic",
            '\u{02da}',
            -i64::from(line.sz) * 10 * 5 / 13,
        ),
    };
    let mark_fonts = RunFonts {
        ascii: font.into(),
        east_asia: font.into(),
        cs: String::new(),
        cs_on: false,
        sz: DEFAULT_SZ,
    };
    let mark_face = open_run_face(line.sz, dpi, &mark_fonts.east_asia, false, false)?;
    let Some(ink_cx_px) = mark_face.typo_ink_center_x(glyph) else {
        return Err(unsupported());
    };
    let dpi_f = dpi.get();
    let ink_cx_twip = (ink_cx_px * 1440.0 / dpi_f).round() as i64;
    let mark_top = y.saturating_add(dy_twip);
    let mut x = left_twip;
    for ch in row.chars() {
        if ch == '\t' || ch == '\n' || ch == '\u{0c}' || ch == '\u{0e}' {
            return Err(unsupported());
        }
        let g = ch.to_string();
        let adv = typo_width_twip_scaled(
            &g,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.w_scale_pct,
        )?;
        if !ch.is_whitespace() {
            let mark_left = x + adv / 2 - ink_cx_twip;
            page.texts.push(TextLine {
                text: glyph.to_string(),
                sz: line.sz,
                left_twip: mark_left,
                paint_origin_x: -1.0,
                top_twip: mark_top,
                body_w_twip: content_w,
                fonts: mark_fonts.clone(),
                color: line.color,
                bold: false,
                italic: false,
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
                auto_space: AutoSpace::default(),
            });
        }
        x = x.saturating_add(adv);
    }
    Ok(())
}

pub(super) fn layout_leading_page_break_text(
    line: &PendingText,
    first_left: i64,
    first_w: i64,
    rest_w: i64,
    content_right: i64,
    margin_left: i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.text.contains('\t') || line.text.contains('\n') {
        return Err(unsupported());
    }
    if line.before_twip != 0 || line.after_twip != 0 {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if !line.text.starts_with('\u{0c}') {
        return Err(unsupported());
    }
    let rest = &line.text['\u{0c}'.len_utf8()..];
    if rest.is_empty() || rest.contains('\u{0c}') || rest.contains('\u{0e}') {
        return Err(unsupported());
    }
    // Official: force a new page even at the start of the document
    // (page 1 is blank of typo and ink). Text after the leading break
    // is the first typo line of that new page and uses the first
    // indent box, not the rest box of a mid-paragraph continuation.
    force_new_page(pages, y, at_page_top, margin_top);
    let mut rest_line = line.clone();
    rest_line.text = rest.to_string();
    let rows = typo_rows_of_text(&rest_line, first_w, rest_w, dpi)?;
    if rows.len() != 1 {
        return Err(unsupported());
    }
    reject_unmeasured_mirror_indents(&rest_line, pages.len().saturating_sub(1), rows.len())?;
    let adv = text_line_advance_twip(line)?;
    let fn_limit = body_limit(pages);
    ensure_space(pages, y, at_page_top, margin_top, fn_limit, adv)?;
    place_text_row(
        pages.last_mut().ok_or_else(unsupported)?,
        line,
        &rows[0],
        first_left,
        first_w,
        margin_left,
        content_right,
        *y,
        dpi,
        true,
        true,
        false,
    )?;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    Ok(())
}

pub(super) fn layout_only_page_break(
    line: &PendingText,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    pending_page_break: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
) -> Result<(), Error> {
    if line.text != "\u{0c}" {
        return Err(unsupported());
    }
    if line.before_twip != 0 || line.after_twip != 0 || line.text.contains('\t') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    // Official: a paragraph that is only type=page occupies one typo
    // line on the current page with no visible glyph, then later
    // same-section content starts at the top of the next page. Do
    // not emit a second page when this is last in the section or
    // document (pending_page_break is dropped at end of story).
    let adv = text_line_advance_twip(line)?;
    let fn_limit = body_limit(pages);
    ensure_space(pages, y, at_page_top, margin_top, fn_limit, adv)?;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    *pending_page_break = true;
    Ok(())
}

pub(super) fn layout_only_column_break(
    line: &PendingText,
    pending_column_break: &mut bool,
    pending_column_empty_adv: &mut i64,
) -> Result<(), Error> {
    if line.text != "\u{0e}" {
        return Err(unsupported());
    }
    if line.before_twip != 0 || line.after_twip != 0 || line.text.contains('\t') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    // Official: a paragraph that is only type=column in a 1-col
    // section starts a new page (even leaving a blank current page
    // at the top of the document) and reserves one typo line before
    // later content, typo-identical to a trailing type=column. The
    // reserved page is still emitted at end of section or document.
    *pending_column_break = true;
    *pending_column_empty_adv = text_line_advance_twip(line)?;
    Ok(())
}

pub(super) fn layout_page_break_text(
    line: &PendingText,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    content_right: i64,
    margin_left: i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    pending_page_break: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.text.contains('\t') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    // A leading type=page was not official-exported in this batch.
    if line.text.starts_with('\u{0c}') {
        return Err(unsupported());
    }
    let trailing = line.text.ends_with('\u{0c}');
    let mut sections: Vec<&str> = line.text.split('\u{0c}').collect();
    if trailing {
        // "A\u{0c}" splits to ["A", ""]; drop the empty tail.
        if sections.last() == Some(&"") {
            sections.pop();
        }
    }
    // Mid-paragraph empty slices (A\u{0c}\u{0c}B) stay NI.
    if sections.is_empty() || sections.iter().any(|s| s.is_empty()) {
        return Err(unsupported());
    }
    // A continued typo line after a mid-paragraph break still needs two
    // or more slices. A trailing-only break has exactly one slice.
    if !trailing && sections.len() < 2 {
        return Err(unsupported());
    }
    let adv = text_line_advance_twip(line)?;
    for (si, section) in sections.iter().enumerate() {
        if si > 0 {
            start_new_page(pages, y, at_page_top, margin_top);
        }
        let (base_first_left, base_first_w) = if si == 0 {
            (first_left, first_w)
        } else {
            (rest_left, rest_w)
        };
        let rows = wrap_text_lines_var(
            section,
            line.sz,
            base_first_w,
            rest_w,
            dpi,
            &line.fonts,
            line.bold,
            line.italic,
            line.word_wrap_off,
        )?;
        reject_if_word_wrap_off(line.word_wrap_off, section, &rows)?;
        reject_bidi_wrap(line, &rows)?;
        let n = rows.len();
        if n == 0 {
            return Err(unsupported());
        }
        // Wrapping plus a page break was not official-exported.
        if n > 1 {
            return Err(unsupported());
        }
        let first_lead = if si == 0 { line.before_twip.max(0) } else { 0 };
        for (i, row) in rows.into_iter().enumerate() {
            let lead = if i == 0 { first_lead } else { 0 };
            let fn_limit = body_limit(pages);
            ensure_space(
                pages,
                y,
                at_page_top,
                margin_top,
                fn_limit,
                lead.saturating_add(adv),
            )?;
            *y = y.saturating_add(lead);
            let (base_left, content_w) = if i == 0 {
                (base_first_left, base_first_w)
            } else {
                (rest_left, rest_w)
            };
            place_text_row(
                pages.last_mut().ok_or_else(unsupported)?,
                line,
                &row,
                base_left,
                content_w,
                margin_left,
                content_right,
                *y,
                dpi,
                si == 0 && i == 0,
                false,
                false,
            )?;
            *y = y.saturating_add(adv);
            *at_page_top = false;
        }
    }
    *y = y.saturating_add(line.after_twip.max(0));
    // Official: trailing type=page starts a new page for a following
    // paragraph in this section. Do not push a blank page here; the
    // story loop starts the page only when later content needs it.
    if trailing {
        *pending_page_break = true;
    }
    Ok(())
}

pub(super) fn layout_trailing_column_break_text(
    line: &PendingText,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    content_right: i64,
    margin_left: i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    pending_column_break: &mut bool,
    pending_column_empty_adv: &mut i64,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.text.contains('\t') || line.text.contains('\u{0c}') || line.text.contains('\n') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if line.text.starts_with('\u{0e}') || !line.text.ends_with('\u{0e}') {
        return Err(unsupported());
    }
    let mut sections: Vec<&str> = line.text.split('\u{0e}').collect();
    if sections.last() == Some(&"") {
        sections.pop();
    }
    // Mid-paragraph type=column stacked with a trailing type=column,
    // or an empty pre-break slice, was not official-exported here.
    if sections.len() != 1 || sections[0].is_empty() {
        return Err(unsupported());
    }
    let pre = sections[0];
    let adv = text_line_advance_twip(line)?;
    let rows = wrap_text_lines_var(
        pre,
        line.sz,
        first_w,
        rest_w,
        dpi,
        &line.fonts,
        line.bold,
        line.italic,
        line.word_wrap_off,
    )?;
    reject_if_word_wrap_off(line.word_wrap_off, pre, &rows)?;
    reject_bidi_wrap(line, &rows)?;
    let n = rows.len();
    if n == 0 || n > 1 {
        // Wrapping plus a trailing column break was not official-exported.
        return Err(unsupported());
    }
    let first_lead = line.before_twip.max(0);
    let row = &rows[0];
    let fn_limit = body_limit(pages);
    ensure_space(
        pages,
        y,
        at_page_top,
        margin_top,
        fn_limit,
        first_lead.saturating_add(adv),
    )?;
    *y = y.saturating_add(first_lead);
    place_text_row(
        pages.last_mut().ok_or_else(unsupported)?,
        line,
        row,
        first_left,
        first_w,
        margin_left,
        content_right,
        *y,
        dpi,
        true,
        false,
        false,
    )?;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    *y = y.saturating_add(line.after_twip.max(0));
    *pending_column_empty_adv = adv;
    *pending_column_break = true;
    let _ = rest_left;
    Ok(())
}

pub(super) fn start_new_column(
    col_i: &mut i64,
    n_cols: i64,
    page_margin_left: i64,
    col_w: i64,
    col_space: i64,
    col_left: &mut i64,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
) -> Result<(), Error> {
    if *col_i + 1 >= n_cols {
        // type=column in the last column (next-page behavior) was not official-exported.
        return Err(unsupported());
    }
    *col_i += 1;
    *col_left =
        page_margin_left.saturating_add((*col_i).saturating_mul(col_w.saturating_add(col_space)));
    *y = margin_top;
    *at_page_top = true;
    Ok(())
}

pub(super) fn layout_column_break_text(
    line: &PendingText,
    col_i: &mut i64,
    n_cols: i64,
    page_margin_left: i64,
    col_w: i64,
    col_space: i64,
    col_left: &mut i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.bidi {
        return Err(unsupported());
    }
    if line.text.contains('\t') || line.text.contains('\u{0c}') || line.text.contains('\n') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if line.indent_right != 0 {
        return Err(unsupported());
    }
    if line.text.starts_with('\u{0e}') || line.text.ends_with('\u{0e}') {
        return Err(unsupported());
    }
    let sections: Vec<&str> = line.text.split('\u{0e}').collect();
    if sections.len() < 2 || sections.iter().any(|s| s.is_empty()) {
        return Err(unsupported());
    }
    let adv = text_line_advance_twip(line)?;
    for (si, section) in sections.iter().enumerate() {
        if si > 0 {
            start_new_column(
                col_i,
                n_cols,
                page_margin_left,
                col_w,
                col_space,
                col_left,
                y,
                at_page_top,
                margin_top,
            )?;
        }
        let (first_left, rest_left, first_w, rest_w) = indent_boxes_of(line, *col_left, col_w)?;
        let (base_first_left, base_first_w) = if si == 0 {
            (first_left, first_w)
        } else {
            (rest_left, rest_w)
        };
        let rows = wrap_text_lines_var(
            section,
            line.sz,
            base_first_w,
            rest_w,
            dpi,
            &line.fonts,
            line.bold,
            line.italic,
            line.word_wrap_off,
        )?;
        reject_if_word_wrap_off(line.word_wrap_off, section, &rows)?;
        reject_bidi_wrap(line, &rows)?;
        if rows.len() != 1 {
            // Wrap overflow inside a column, or wrapping plus a column
            // break, was not official-exported.
            return Err(unsupported());
        }
        let first_lead = if si == 0 { line.before_twip.max(0) } else { 0 };
        let row = &rows[0];
        let fn_limit = body_limit(pages);
        let n_pages = pages.len();
        ensure_space(
            pages,
            y,
            at_page_top,
            margin_top,
            fn_limit,
            first_lead.saturating_add(adv),
        )?;
        if pages.len() != n_pages {
            return Err(unsupported());
        }
        *y = y.saturating_add(first_lead);
        place_text_row(
            pages.last_mut().ok_or_else(unsupported)?,
            line,
            row,
            base_first_left,
            base_first_w,
            *col_left,
            base_first_left.saturating_add(base_first_w),
            *y,
            dpi,
            si == 0,
            false,
            false,
        )?;
        *y = y.saturating_add(adv);
        *at_page_top = false;
    }
    *y = y.saturating_add(line.after_twip.max(0));
    Ok(())
}

pub(super) fn typo_width_twip(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    typo_width_twip_as(text, sz, fonts, dpi, bold, italic, AutoSpace::default())
}

pub(super) fn typo_width_twip_as(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    auto_space: AutoSpace,
) -> Result<i64, Error> {
    if text.chars().any(|ch| ch.is_control()) {
        return Err(unsupported());
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let px = typo_width_mixed(text, &ascii, east.as_ref())
        + autospace_extra_px(text, sz, dpi, auto_space);
    Ok((px * 1440.0 / dpi.get()).round() as i64)
}

pub(super) fn typo_width_px_as(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    auto_space: AutoSpace,
) -> Result<f64, Error> {
    if text.chars().any(|ch| ch.is_control()) {
        return Err(unsupported());
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    Ok(typo_width_mixed(text, &ascii, east.as_ref())
        + autospace_extra_px(text, sz, dpi, auto_space))
}

/// Official XPS@96 Glyphs Origin advances (t611): page-unit widths snap to a
/// 0.12pt grid — digits use ceil, other latin round — then ×96/72. Measured
/// against ExportAsFixedFormat Origins ('1'=5.64pt, 'b'/'X'/space slot=5.76pt).
/// Used only for the ruby paint-origin cursor so per-ruby fracs track XPS.
pub(super) fn typo_width_px_xps_origin(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<f64, Error> {
    if text.chars().any(|ch| ch.is_control()) {
        return Err(unsupported());
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let mut acc = 0.0f64;
    const GRID_PT: f64 = 0.12;
    for ch in text.chars() {
        let face = face_for_char(ch, &ascii, east.as_ref());
        let raw_px = face.typo_width(&ch.to_string());
        if raw_px <= 0.0 {
            // GenericTypographic space is often 0; XPS still advances a latin
            // slot (~5.76pt at 11pt). Fall back to Face::width (GDI advance).
            let fallback = face.width(&ch.to_string());
            let pt = fallback * 72.0 / dpi.get();
            let snapped = if ch.is_ascii_digit() {
                (pt / GRID_PT).ceil() * GRID_PT
            } else {
                (pt / GRID_PT).round() * GRID_PT
            };
            acc += snapped * dpi.get() / 72.0;
            continue;
        }
        let pt = raw_px * 72.0 / dpi.get();
        let snapped = if ch.is_ascii_digit() {
            (pt / GRID_PT).ceil() * GRID_PT
        } else {
            (pt / GRID_PT).round() * GRID_PT
        };
        acc += snapped * dpi.get() / 72.0;
    }
    Ok(acc)
}

pub(super) fn typo_width_twip_scaled(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    w_scale_pct: u32,
) -> Result<i64, Error> {
    if w_scale_pct == 100 {
        return typo_width_twip(text, sz, fonts, dpi, bold, italic);
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let px = typo_width_mixed(text, &ascii, east.as_ref()) * f64::from(w_scale_pct) / 100.0
        + autospace_extra_px(text, sz, dpi, AutoSpace::default());
    Ok((px * 1440.0 / dpi.get()).round() as i64)
}

pub(super) fn typo_width_spaced(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    spacing_twip: i64,
) -> Result<i64, Error> {
    let base = typo_width_twip(text, sz, fonts, dpi, bold, italic)?;
    let n = i64::try_from(text.chars().count()).map_err(|_| unsupported())?;
    Ok(base.saturating_add(spacing_twip.saturating_mul(n)))
}

/// Official w:kern in 1..=sz: typo_width plus GetKerningPairs adjust (twips).
pub(super) fn typo_width_kerned_twip(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    if text.chars().any(is_east_asia_char) {
        // Mixed EA + pair-kern was not official-exported.
        return Err(unsupported());
    }
    let face = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let px = face.typo_width_kerned(text) + autospace_extra_px(text, sz, dpi, AutoSpace::default());
    Ok((px * 1440.0 / dpi.get()).round() as i64)
}

pub(super) fn typo_width_run(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    w_scale_pct: u32,
    spacing_twip: i64,
) -> Result<i64, Error> {
    if w_scale_pct != 100 && spacing_twip != 0 {
        // Same-run w:w plus spacing was not official-exported.
        return Err(unsupported());
    }
    if w_scale_pct != 100 {
        typo_width_twip_scaled(text, sz, fonts, dpi, bold, italic, w_scale_pct)
    } else if spacing_twip != 0 {
        typo_width_spaced(text, sz, fonts, dpi, bold, italic, spacing_twip)
    } else {
        typo_width_twip(text, sz, fonts, dpi, bold, italic)
    }
}

pub(super) fn justify_plan(
    text: &str,
    jc: Option<AlignPara>,
    last_typo: bool,
    content_w: i64,
    typo_w: i64,
) -> Result<(JustifyPaint, i64, i64), Error> {
    let kind = match jc.unwrap_or(AlignPara::Left) {
        AlignPara::Both if !last_typo => JustifyPaint::Spaces,
        AlignPara::Distribute => JustifyPaint::Chars,
        _ => return Ok((JustifyPaint::None, 0, 0)),
    };
    let measured = text.trim_end_matches(' ');
    if measured.is_empty() {
        return Ok((JustifyPaint::None, 0, 0));
    }
    let leftover = content_w.saturating_sub(typo_w).max(0);
    if leftover == 0 {
        return Ok((JustifyPaint::None, 0, 0));
    }
    let n_gaps = match kind {
        JustifyPaint::Spaces => measured.chars().filter(|&ch| ch == ' ').count(),
        JustifyPaint::Chars => measured.chars().count().saturating_sub(1),
        JustifyPaint::None => 0,
    };
    if n_gaps == 0 {
        // jc=both with no inter-word spaces stays left. Do not invent
        // CJK letter-spacing for a packed typo line.
        return Ok((JustifyPaint::None, 0, 0));
    }
    let n_gaps = i64::try_from(n_gaps).map_err(|_| unsupported())?;
    Ok((kind, leftover / n_gaps, leftover % n_gaps))
}

pub(super) fn justify_extra_twip_before(line: &TextLine, char_index: usize, chars: &[char]) -> i64 {
    if line.justify == JustifyPaint::None {
        return 0;
    }
    let measured_len = line.text.trim_end_matches(' ').chars().count();
    let mut acc = 0i64;
    let mut gap_i = 0i64;
    let upto = char_index.min(chars.len());
    for i in 0..upto {
        let in_gap = i + 1 < measured_len;
        let apply = match line.justify {
            JustifyPaint::Spaces => in_gap && chars[i] == ' ',
            JustifyPaint::Chars => in_gap,
            JustifyPaint::None => false,
        };
        if apply {
            acc = acc.saturating_add(line.justify_gap_twip);
            if gap_i < line.justify_rem {
                acc = acc.saturating_add(1);
            }
            gap_i += 1;
        }
    }
    acc
}

pub(super) fn apply_caps_ascii(text: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_uppercase());
        } else if ch.is_alphabetic() {
            return Err(unsupported());
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

pub(super) fn fit_text_chunk(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    avail_twip: i64,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<Option<(String, String)>, Error> {
    if text.is_empty() {
        return Ok(Some((String::new(), String::new())));
    }
    if avail_twip <= 0 {
        return Ok(None);
    }
    if text.contains('\n') {
        return Ok(None);
    }
    if typo_width_twip(text, sz, fonts, dpi, bold, italic)? <= avail_twip {
        return Ok(Some((text.to_string(), String::new())));
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let max_w = f64::from(twip_px_unclamped(avail_twip, dpi)?);
    let chars: Vec<char> = text.chars().collect();
    let mut last_space: Option<usize> = None;
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == ' ' {
            last_space = Some(i);
        }
        let candidate: String = chars[..=i].iter().collect();
        if typo_width_mixed(&candidate, &ascii, east.as_ref())
            + autospace_extra_px(&candidate, sz, dpi, AutoSpace::default())
            <= max_w
        {
            i += 1;
            continue;
        }
        // Official mixed CJK/Latin (web-sample tip / §7): when the overflow sits
        // on an East-Asian boundary, break there (e.g. after 「图示、」). Preferring
        // a much earlier ASCII last_space (e.g. after 「JSON 」) pulls the wrap
        // point back across the whole CJK run and mismatches Word.
        if i > 0 && (is_east_asia_char(chars[i]) || is_east_asia_char(chars[i - 1])) {
            let line: String = chars[..i].iter().collect();
            let tail: String = chars[i..].iter().collect();
            return Ok(Some((line, tail)));
        }
        if let Some(sp) = last_space {
            let line: String = chars[..=sp].iter().collect();
            if line.trim().is_empty() {
                return Ok(None);
            }
            let tail: String = chars[sp + 1..].iter().collect();
            return Ok(Some((line, tail)));
        }
        // Official square wrap skips a gap that cannot hold the next typo word
        // and continues in the next gap on the same typo line.
        return Ok(None);
    }
    Ok(Some((text.to_string(), String::new())))
}

pub(super) fn wrap_mixed_lines(
    mixed: &PendingMixed,
    left_base: i64,
    content_w: i64,
    dpi: RenderDpi,
) -> Result<Vec<MixedLine>, Error> {
    if mixed
        .parts
        .iter()
        .any(|part| matches!(part, InlinePart::Text { em, .. } if *em != EmKind::None))
    {
        // Official em + smallCaps packs as Mixed (Baseline + SameBaseline).
        // Allow em only on text-only Baseline/SameBaseline short lines.
        if mixed
            .parts
            .iter()
            .any(|part| !matches!(part, InlinePart::Text { .. }))
        {
            return Err(unsupported());
        }
        if mixed.parts.iter().any(|part| {
            matches!(
                part,
                InlinePart::Text { vert_align, .. }
                    if !matches!(
                        *vert_align,
                        VertAlign::Baseline | VertAlign::SameBaseline
                    )
            )
        }) {
            return Err(unsupported());
        }
    }
    if mixed.parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text { emboss: true, .. }
                | InlinePart::Text { imprint: true, .. }
                | InlinePart::Text { shadow: true, .. }
        )
    }) {
        // Official emboss/imprint/shadow on Mixed packing was not measured.
        return Err(unsupported());
    }
    if mixed
        .parts
        .iter()
        .any(|part| matches!(part, InlinePart::Text { outline, .. } if *outline))
    {
        // Official smallCaps + outline packs as Mixed (Baseline + SameBaseline).
        // Allow outline only on text-only Baseline/SameBaseline short lines.
        if mixed
            .parts
            .iter()
            .any(|part| !matches!(part, InlinePart::Text { .. }))
        {
            return Err(unsupported());
        }
        if mixed.parts.iter().any(|part| {
            matches!(
                part,
                InlinePart::Text { vert_align, .. }
                    if !matches!(*vert_align, VertAlign::Baseline | VertAlign::SameBaseline)
            )
        }) {
            return Err(unsupported());
        }
    }
    let has_vert = mixed.parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                vert_align,
                ..
            } if *vert_align != VertAlign::Baseline
        )
    });
    if has_vert
        && mixed
            .parts
            .iter()
            .any(|part| !matches!(part, InlinePart::Text { .. }))
    {
        return Err(unsupported());
    }
    let mut lines: Vec<MixedLine> = Vec::new();
    let mut segs: Vec<MixedSeg> = Vec::new();
    let mut x = 0i64;
    // Parallel unrounded px cursor so ruby Glyphs Origin fracs track XPS
    // (rounded twip sums collapsed t_ruby onto just_ruby and two_ruby twins).
    let mut x_px = 0.0f64;
    // Official XPS@96 page units start at 72.024pt (=96.032px), not 72.0.
    let left_base_px = dpi.twip_to_px_f(left_base) + 0.032;
    let mut height = 0i64;

    let flush = |lines: &mut Vec<MixedLine>,
                 segs: &mut Vec<MixedSeg>,
                 x: &mut i64,
                 x_px: &mut f64,
                 height: &mut i64| {
        if segs.is_empty() {
            return;
        }
        let taken = std::mem::take(segs);
        let h = recompute_mixed_height(&taken, *height);
        lines.push(MixedLine {
            height_twip: h,
            segs: taken,
            shd_fill: mixed.shd_fill,
            shd_left_twip: left_base,
            shd_width_twip: content_w,
            auto_space: mixed.auto_space,
        });
        *x = 0;
        *x_px = 0.0;
        *height = 0;
    };

    for part in &mixed.parts {
        match part {
            InlinePart::Image {
                cx_emu,
                cy_emu,
                width_px,
                height_px,
                rgba,
            } => {
                let w = emu_twip(*cx_emu)?;
                let h = emu_twip(*cy_emu)?;
                if w > content_w || w <= 0 || h <= 0 {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                }
                segs.push(MixedSeg::Image {
                    left_twip: left_base.saturating_add(x),
                    height_twip: h,
                    width_px: *width_px,
                    height_px: *height_px,
                    rgba: rgba.clone(),
                });
                x = x.saturating_add(w);
                x_px += w as f64 * dpi.get() / 1440.0;
                height = height.max(h);
            }
            InlinePart::Math {
                nodes,
                display,
                jc,
                sz,
            } => {
                let layout = super::super::math_paint::layout_math(nodes, *sz, *display, dpi)?;
                let w = layout.width_twip;
                let h = layout.height_twip;
                if w > content_w || w <= 0 || h <= 0 {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                }
                let mut left = left_base.saturating_add(x);
                if *display && x == 0 {
                    let extra = content_w.saturating_sub(w);
                    left = match jc {
                        Some(AlignPara::Center) | None if extra > 0 => {
                            left.saturating_add(extra / 2)
                        }
                        Some(AlignPara::Right) if extra > 0 => left.saturating_add(extra),
                        _ => left,
                    };
                }
                segs.push(MixedSeg::Math {
                    left_twip: left,
                    layout,
                });
                x = x.saturating_add(w);
                x_px += w as f64 * dpi.get() / 1440.0;
                height = height.max(h);
            }
            InlinePart::Ruby {
                spec,
                fonts,
                color,
                bold,
                italic,
            } => {
                let fonts = fonts.clone();
                let layout = super::super::ruby_paint::layout_ruby(spec, |text, sz| {
                    let w = typo_width_twip(text, sz, &fonts, dpi, *bold, *italic)?;
                    let h = line_advance_twip(sz)?;
                    Ok((w, h))
                })?;
                let w = layout.width_twip;
                let h = layout.height_twip;
                if w > content_w || w <= 0 || h <= 0 {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                }
                let ruby_adv_px = layout
                    .glyphs
                    .iter()
                    .max_by_key(|g| g.sz)
                    .map(|g| typo_width_px_xps_origin(&g.text, g.sz, &fonts, dpi, *bold, *italic))
                    .transpose()?
                    .unwrap_or(w as f64 * dpi.get() / 1440.0);
                segs.push(MixedSeg::Ruby {
                    left_twip: left_base.saturating_add(x),
                    left_px: left_base_px + x_px,
                    layout,
                    fonts,
                    color: *color,
                    bold: *bold,
                    italic: *italic,
                });
                x = x.saturating_add(w);
                x_px += ruby_adv_px;
                height = height.max(h);
            }
            InlinePart::CommentStart { id } => {
                segs.push(MixedSeg::CommentStart { id: id.clone() });
            }
            InlinePart::CommentEnd { id } => {
                segs.push(MixedSeg::CommentEnd { id: id.clone() });
            }
            InlinePart::CommentRef { id } => {
                let w = COMMENT_MARK_TWIP;
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                }
                segs.push(MixedSeg::CommentRef {
                    left_twip: left_base.saturating_add(x),
                    id: id.clone(),
                });
                x = x.saturating_add(w);
                x_px += w as f64 * dpi.get() / 1440.0;
                height = height.max(line_advance_twip(DEFAULT_SZ)?);
            }
            InlinePart::Control {
                text,
                sz,
                fonts,
                color,
                bold,
                italic,
            } => {
                // Official ExportAsFixedFormat: content-control chrome (gray
                // fill + border) is UI-only and absent from the fixed-format
                // page. Pack the display text at natural typo size.
                let adv = line_advance_twip(*sz)?;
                let (text_w, fonts) = if text.is_empty() {
                    (0, fonts.clone())
                } else {
                    typo_width_control(text, *sz, fonts, dpi, *bold, *italic)?
                };
                let w = text_w.max(1);
                let h = adv.max(1);
                if w > content_w {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                }
                segs.push(MixedSeg::Control {
                    left_twip: left_base.saturating_add(x),
                    width_twip: w,
                    height_twip: h,
                    text: text.clone(),
                    text_w_twip: text_w.saturating_add(20),
                    sz: *sz,
                    fonts,
                    color: *color,
                    bold: *bold,
                    italic: *italic,
                });
                x = x.saturating_add(w);
                x_px += w as f64 * dpi.get() / 1440.0;
                height = height.max(h);
            }
            InlinePart::SepRule { continuation } => {
                // Official (t584): separator = SEP_WIDTH_TWIP; continuation =
                // remaining content width (full body_w at line start).
                let w = if *continuation {
                    content_w.saturating_sub(x)
                } else {
                    SEP_WIDTH_TWIP
                };
                if w <= 0 {
                    return Err(unsupported());
                }
                if !*continuation && w > content_w {
                    return Err(unsupported());
                }
                if !*continuation && x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                }
                let use_w = if *continuation {
                    content_w.saturating_sub(x)
                } else {
                    w
                };
                if use_w <= 0 {
                    return Err(unsupported());
                }
                segs.push(MixedSeg::SepRule {
                    left_twip: left_base.saturating_add(x),
                    width_twip: use_w,
                });
                x = x.saturating_add(use_w);
                x_px += use_w as f64 * dpi.get() / 1440.0;
                if let Ok(adv) = line_advance_twip(DEFAULT_SZ) {
                    height = height.max(adv);
                }
            }
            InlinePart::NoteRef { .. } => return Err(unsupported()),
            InlinePart::Text {
                text,
                sz,
                fonts,
                color,
                bold,
                italic,
                super_script,
                line_sz,
                vert_align,
                char_spacing_twip,
                pair_kern,
                w_scale_pct,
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
                run_bdr,
                em,
                ..
            } => {
                let mut rest = text.clone();
                let mut after_break: Option<String> = None;
                while !rest.is_empty() {
                    if after_break.is_none() {
                        if let Some(idx) = rest.find(['\n', '\u{0c}', '\u{0e}']) {
                            after_break = Some(rest[idx + 1..].to_string());
                            rest.truncate(idx);
                            if rest.is_empty() {
                                flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                                rest = after_break.take().unwrap_or_default();
                                continue;
                            }
                        }
                    }
                    let avail = content_w.saturating_sub(x);
                    // A later script run on the same typo line (mixed x+2) is official.
                    // Wrapping a vertAlign run onto a later typo line was not official-exported.
                    if *vert_align != VertAlign::Baseline && rest != *text {
                        return Err(unsupported());
                    }
                    if (*w_scale_pct != 100
                        || *char_spacing_twip != 0
                        || *underline != UnderlineKind::None
                        || *strike != StrikeKind::None
                        || highlight.is_some())
                        && rest != *text
                    {
                        // Wrapping a scaled, spaced, highlighted, or waved run was not official-exported.
                        return Err(unsupported());
                    }
                    match fit_text_chunk(&rest, *sz, fonts, avail, dpi, *bold, *italic)? {
                        None if x > 0 => {
                            if *vert_align != VertAlign::Baseline
                                || *w_scale_pct != 100
                                || *char_spacing_twip != 0
                                || *underline != UnderlineKind::None
                                || *strike != StrikeKind::None
                                || highlight.is_some()
                            {
                                return Err(unsupported());
                            }
                            flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                        }
                        None => return Err(unsupported()),
                        Some((chunk, next)) => {
                            if chunk.is_empty() {
                                if x > 0 {
                                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                                    continue;
                                }
                                return Err(unsupported());
                            }
                            let tw = typo_width_run(
                                &chunk,
                                *sz,
                                fonts,
                                dpi,
                                *bold,
                                *italic,
                                *w_scale_pct,
                                *char_spacing_twip,
                            )?;
                            let chunk_px = if *w_scale_pct == 100 && *char_spacing_twip == 0 {
                                typo_width_px_xps_origin(&chunk, *sz, fonts, dpi, *bold, *italic)?
                            } else {
                                tw as f64 * dpi.get() / 1440.0
                            };
                            let adv = line_advance_spaced_for_text(
                                *line_sz, mixed.line, &chunk, fonts, *bold, *italic,
                            )?;
                            segs.push(MixedSeg::Text {
                                text: chunk,
                                sz: *sz,
                                fonts: fonts.clone(),
                                left_twip: left_base.saturating_add(x),
                                body_w_twip: avail.max(0),
                                color: *color,
                                bold: *bold,
                                italic: *italic,
                                super_script: *super_script,
                                line_sz: *line_sz,
                                vert_align: *vert_align,
                                char_spacing_twip: *char_spacing_twip,
                                pair_kern: *pair_kern,
                                w_scale_pct: *w_scale_pct,
                                highlight: *highlight,
                                underline: *underline,
                                underline_color: *underline_color,
                                strike: *strike,
                                outline: *outline,
                                outline_width_pt: *outline_width_pt,
                                outline_color: *outline_color,
                                outline_fill_under: *outline_fill_under,
                                outline_algn_inset: *outline_algn_inset,
                                outline_cmpd_dbl: *outline_cmpd_dbl,
                                run_bdr: *run_bdr,
                                em: *em,
                            });
                            x = x.saturating_add(tw);
                            x_px += chunk_px;
                            height = height.max(adv);
                            rest = next;
                            if rest.is_empty() {
                                if let Some(tail) = after_break.take() {
                                    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                                    rest = tail;
                                }
                            } else if !rest.is_empty() {
                                flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
                            }
                        }
                    }
                }
            }
            InlinePart::Field { .. } => return Err(unsupported()),
        }
    }
    flush(&mut lines, &mut segs, &mut x, &mut x_px, &mut height);
    if lines.is_empty() {
        return Err(unsupported());
    }
    if mixed.word_wrap_off {
        let explicit = mixed
            .parts
            .iter()
            .map(|part| match part {
                InlinePart::Text { text, .. } => text
                    .chars()
                    .filter(|&c| c == '\n' || c == '\u{0c}' || c == '\u{0e}')
                    .count(),
                _ => 0,
            })
            .sum::<usize>();
        if lines.len() > explicit.max(1) {
            return Err(unsupported());
        }
    }
    Ok(lines)
}

/// 有墨时用哪一种字体量单元格升部与降部。
enum InkScript<'a> {
    /// 只有空白，不进入这一行的字形盒。
    Blank,
    /// 有墨，按这个字体名。
    Face(&'a str),
    /// 同一 run 里两种脚本还不能共用一个字体。
    Split,
}

/// 跳过空白。汉字 run 的前导空格不改字体选择，也不改量宽。
fn ink_script<'a>(text: &str, fonts: &'a RunFonts) -> InkScript<'a> {
    let mut east = false;
    let mut other = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if is_east_asia_char(ch) {
            east = true;
        } else {
            other = true;
        }
    }
    if !east && !other {
        return InkScript::Blank;
    }
    if east && other && fonts.ascii != fonts.east_asia {
        return InkScript::Split;
    }
    if east {
        InkScript::Face(fonts.east_asia.as_str())
    } else {
        InkScript::Face(fonts.ascii.as_str())
    }
}

fn cell_ascent_descent_twip(
    sz: u32,
    name: &str,
    bold: bool,
    italic: bool,
    dpi: RenderDpi,
) -> Option<(i64, i64)> {
    let face = open_run_face(sz, dpi, name, bold, italic).ok()?;
    let (ascent_px, descent_px) = face.cell_metrics()?;
    let dpi_f = dpi.get();
    if !dpi_f.is_finite() || dpi_f <= 0.0 {
        return None;
    }
    let to_twip = |px: f64| -> Option<i64> {
        if !px.is_finite() || px < 0.0 {
            return None;
        }
        let tw = px * 1440.0 / dpi_f;
        if !tw.is_finite() || tw < 0.0 {
            return None;
        }
        Some(tw.round() as i64)
    };
    Some((to_twip(ascent_px)?, to_twip(descent_px)?))
}

struct RunPlan<'a> {
    sz: u32,
    bold: bool,
    italic: bool,
    /// 有墨时用这个字体；空白 run 为 None，不进入字形盒。
    face: Option<&'a str>,
    /// 空白 run 绘制时用的西文字体，不参与最大升部与降部。
    blank_ascii: &'a str,
}

/// 正文普通流、缺省单倍、这一行确实有不同字号时，返回每个文字段的绘制顶。
/// 同字号（只改颜色）返回空，调用方继续按行距框底对齐，缺省纯文字像素不变。
/// 字形盒放不进行盒，或量不到单元格度量时，返回空，不裁切。
fn body_mixed_size_tops(line: &MixedLine, top_twip: i64, dpi: RenderDpi) -> Option<Vec<i64>> {
    let mut plans = Vec::new();
    for seg in &line.segs {
        match seg {
            MixedSeg::CommentStart { .. } | MixedSeg::CommentEnd { .. } => {}
            MixedSeg::Text {
                text,
                sz,
                fonts,
                bold,
                italic,
                super_script,
                vert_align,
                run_bdr,
                outline,
                em,
                ..
            } => {
                if *super_script
                    || *vert_align != VertAlign::Baseline
                    || run_bdr.is_some()
                    || *outline
                    || *em != EmKind::None
                {
                    return None;
                }
                let face = match ink_script(text, fonts) {
                    InkScript::Split => return None,
                    InkScript::Blank => None,
                    InkScript::Face(name) => Some(name),
                };
                plans.push(RunPlan {
                    sz: *sz,
                    bold: *bold,
                    italic: *italic,
                    face,
                    blank_ascii: fonts.ascii.as_str(),
                });
            }
            _ => return None,
        }
    }
    // 只有有墨的文字段出现不同字号才进入共基线。颜色、空格和横向缩放都不算。
    let mut sizes = plans
        .iter()
        .filter(|plan| plan.face.is_some())
        .map(|plan| plan.sz);
    let first = sizes.next()?;
    if !sizes.any(|sz| sz != first) {
        return None;
    }
    let mut ascents = Vec::with_capacity(plans.len());
    let mut max_ascent = 0i64;
    let mut max_descent = 0i64;
    for plan in &plans {
        let (name, in_box) = match plan.face {
            Some(name) => (name, true),
            None => (plan.blank_ascii, false),
        };
        let (ascent, descent) =
            cell_ascent_descent_twip(plan.sz, name, plan.bold, plan.italic, dpi)?;
        if in_box {
            max_ascent = max_ascent.max(ascent);
            max_descent = max_descent.max(descent);
        }
        ascents.push(ascent);
    }
    let glyph = max_ascent.saturating_add(max_descent);
    if glyph <= 0 || glyph > line.height_twip {
        return None;
    }
    let leading = line.height_twip - glyph;
    let half = leading / 2;
    let baseline = top_twip.saturating_add(half).saturating_add(max_ascent);
    Some(
        ascents
            .into_iter()
            .map(|ascent| baseline.saturating_sub(ascent))
            .collect(),
    )
}

pub(super) fn place_mixed_line(
    page: &mut Page,
    line: &MixedLine,
    top_twip: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    place_mixed_line_inner(page, line, top_twip, dpi, false)
}

/// 正文普通流才尝试共基线。表格、脚注、浮动绕排仍走 `place_mixed_line`。
pub(super) fn place_body_mixed_line(
    page: &mut Page,
    line: &MixedLine,
    top_twip: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    place_mixed_line_inner(page, line, top_twip, dpi, true)
}

fn place_mixed_line_inner(
    page: &mut Page,
    line: &MixedLine,
    top_twip: i64,
    dpi: RenderDpi,
    body_share: bool,
) -> Result<(), Error> {
    if let Some(paint) = line.shd_fill {
        push_shd_paint(
            page,
            line.shd_left_twip,
            top_twip,
            line.shd_width_twip,
            line.height_twip,
            paint,
        );
    }
    let shared_tops = if body_share {
        body_mixed_size_tops(line, top_twip, dpi)
    } else {
        None
    };
    let mut shared_at = 0usize;
    for (seg_i, seg) in line.segs.iter().enumerate() {
        match seg {
            MixedSeg::Text {
                text,
                sz,
                fonts,
                left_twip,
                body_w_twip,
                color,
                bold,
                italic,
                super_script,
                line_sz,
                vert_align,
                char_spacing_twip,
                pair_kern,
                w_scale_pct,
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
                run_bdr,
                em,
            } => {
                let bdr_shadow_shift = run_bdr.map(run_bdr_origin_shift_twip).unwrap_or(0);
                let bdr_content_inset = run_bdr.map(run_bdr_threed_content_inset_twip).unwrap_or(0);
                if let Some(bdr) = run_bdr {
                    // Official per-run bdr on mixed packing (e.g. Hi + bdr(Hello)):
                    // one box around that seg only; height = mixed line box
                    // (body advance on a short non-wrap line).
                    // Official smallCaps + bdr (t420u sc-bdr): consecutive Mixed
                    // Baseline/SameBaseline parts from one smallCaps run share the
                    // same bdr — paint one outer spanning box (sum of seg typo
                    // widths), not per-seg boxes. Skip when the previous Text seg
                    // already started this same-bdr span.
                    // Official (t577) shadow: shift main+text by +(sz,sz); L in paint.
                    let already = seg_i
                        .checked_sub(1)
                        .and_then(|j| match &line.segs[j] {
                            MixedSeg::Text {
                                run_bdr: Some(prev),
                                ..
                            } if prev == bdr => Some(()),
                            _ => None,
                        })
                        .is_some();
                    if !already {
                        let mut tw = typo_width_run(
                            text,
                            *sz,
                            fonts,
                            dpi,
                            *bold,
                            *italic,
                            *w_scale_pct,
                            *char_spacing_twip,
                        )?;
                        let mut k = seg_i + 1;
                        while k < line.segs.len() {
                            match &line.segs[k] {
                                MixedSeg::Text {
                                    text: t2,
                                    sz: sz2,
                                    fonts: f2,
                                    bold: b2,
                                    italic: i2,
                                    w_scale_pct: w2,
                                    char_spacing_twip: cs2,
                                    run_bdr: Some(b2bdr),
                                    ..
                                } if b2bdr == bdr => {
                                    tw = tw.saturating_add(typo_width_run(
                                        t2, *sz2, f2, dpi, *b2, *i2, *w2, *cs2,
                                    )?);
                                    k += 1;
                                }
                                _ => break,
                            }
                        }
                        paint_run_bdr(
                            page,
                            left_twip.saturating_add(bdr_shadow_shift),
                            top_twip.saturating_add(bdr_shadow_shift),
                            tw.max(0),
                            line.height_twip,
                            *bdr,
                        );
                    }
                }
                if let Some(fill) = highlight {
                    let tw = typo_width_run(
                        text,
                        *sz,
                        fonts,
                        dpi,
                        *bold,
                        *italic,
                        *w_scale_pct,
                        *char_spacing_twip,
                    )?;
                    push_shd_paint(
                        page,
                        *left_twip,
                        top_twip,
                        tw.max(0),
                        line.height_twip,
                        *fill,
                    );
                }
                let adv = line_advance_twip_for_text(*sz, text, fonts, *bold, *italic)?;
                // 缺省路径仍按各自行距框底对齐。行距框含行距留白，不能当成字形基线。
                // 注引用上标贴行顶，避免与正文同一基线。
                // 正文 vertAlign 按已有基线位移，不用注引的行顶路径。
                // 同行有公式或注音时按 ascent 对齐，避免基础字被整行抬高后压到行底。
                // 正文混合字号的共基线只改绘制顶。下划线和字符间距仍读这个顶。
                let stacking = line_has_stacking(line);
                let top = if let Some(tops) = shared_tops.as_ref() {
                    let top = tops[shared_at];
                    shared_at += 1;
                    top
                } else if *super_script {
                    top_twip
                } else if *vert_align != VertAlign::Baseline {
                    let body_adv =
                        line_advance_twip_for_text(*line_sz, text, fonts, *bold, *italic)?;
                    let body_top = if stacking {
                        let a = (body_adv * 4) / 5;
                        top_twip.saturating_add(mixed_line_ascent(line).saturating_sub(a).max(0))
                    } else {
                        top_twip.saturating_add(line.height_twip.saturating_sub(body_adv).max(0))
                    };
                    vert_align_top_twip(
                        body_top,
                        *line_sz,
                        *sz,
                        *vert_align,
                        fonts,
                        dpi,
                        *bold,
                        *italic,
                    )?
                } else if stacking {
                    let a = (adv * 4) / 5;
                    top_twip.saturating_add(mixed_line_ascent(line).saturating_sub(a).max(0))
                } else {
                    top_twip.saturating_add(line.height_twip.saturating_sub(adv).max(0))
                };
                page.texts.push(TextLine {
                    text: text.clone(),
                    sz: *sz,
                    left_twip: left_twip
                        .saturating_add(bdr_shadow_shift)
                        .saturating_add(bdr_content_inset),
                    paint_origin_x: -1.0,
                    top_twip: top
                        .saturating_add(bdr_shadow_shift)
                        .saturating_add(bdr_content_inset),
                    body_w_twip: *body_w_twip,
                    fonts: fonts.clone(),
                    color: *color,
                    bold: *bold,
                    italic: *italic,
                    super_script: *super_script,
                    vert_align: *vert_align,
                    body_sz: *line_sz,
                    char_spacing_twip: *char_spacing_twip,
                    pair_kern: *pair_kern,
                    w_scale_pct: *w_scale_pct,
                    underline: *underline,
                    underline_color: *underline_color,
                    strike: *strike,
                    outline: *outline,
                    outline_width_pt: *outline_width_pt,
                    outline_color: *outline_color,
                    outline_fill_under: *outline_fill_under,
                    outline_algn_inset: *outline_algn_inset,
                    outline_cmpd_dbl: *outline_cmpd_dbl,
                    emboss: false,
                    imprint: false,
                    shadow: false,
                    justify: JustifyPaint::None,
                    justify_gap_twip: 0,
                    justify_rem: 0,
                    auto_space: line.auto_space,
                });
                if *em != EmKind::None {
                    // Official t655: Super/Sub emphasis dy/face use painted script
                    // size; baseline (incl. smallCaps) keeps body_sz for marks.
                    let em_metric_sz = if matches!(*vert_align, VertAlign::Super | VertAlign::Sub) {
                        *sz
                    } else {
                        *line_sz
                    };
                    place_em_marks_on_run(
                        page,
                        *em,
                        text,
                        *sz,
                        em_metric_sz,
                        fonts,
                        *color,
                        *bold,
                        *italic,
                        *w_scale_pct,
                        left_twip
                            .saturating_add(bdr_shadow_shift)
                            .saturating_add(bdr_content_inset),
                        top.saturating_add(bdr_shadow_shift)
                            .saturating_add(bdr_content_inset),
                        *body_w_twip,
                        dpi,
                        *vert_align,
                    )?;
                }
            }
            MixedSeg::Image {
                left_twip,
                height_twip,
                width_px,
                height_px,
                rgba,
            } => {
                let top =
                    top_twip.saturating_add(line.height_twip.saturating_sub(*height_twip).max(0));
                if top < 0 {
                    return Err(unsupported());
                }
                page.images.push(ImageBlit {
                    left_twip: *left_twip,
                    top_twip: top,
                    width_px: *width_px,
                    height_px: *height_px,
                    rgba: rgba.clone(),
                    front: false,
                    watermark: false,
                });
            }
            MixedSeg::Math { left_twip, layout } => {
                let top = math_seg_top(line, layout, top_twip);
                if top < 0 {
                    return Err(unsupported());
                }
                page.maths.push(super::super::math_paint::MathBlit {
                    left_twip: *left_twip,
                    top_twip: top,
                    layout: layout.clone(),
                });
            }
            MixedSeg::Ruby {
                left_twip,
                left_px,
                layout,
                fonts,
                color,
                bold,
                italic,
            } => {
                let top = ruby_seg_top(line, layout, top_twip);
                if top < 0 {
                    return Err(unsupported());
                }
                for g in &layout.glyphs {
                    if g.escapement_deg.abs() > 1e-9 {
                        page.rotated_texts.push(RotatedTextLine {
                            text: g.text.clone(),
                            sz: g.sz,
                            origin_left_twip: left_twip.saturating_add(g.left_twip),
                            origin_top_twip: top.saturating_add(g.top_twip),
                            body_w_twip: g.body_w_twip.saturating_add(20),
                            fonts: fonts.clone(),
                            color: *color,
                            bold: *bold,
                            italic: *italic,
                            escapement_deg: g.escapement_deg,
                        });
                    } else {
                        // Prefer unrounded center for rt over integer twip pad
                        // so just_ruby≈0.11 and t_ruby≈0.31 can diverge.
                        let origin_x = if layout.glyphs.len() >= 2 {
                            let base = layout.glyphs.iter().max_by_key(|x| x.sz).unwrap_or(g);
                            if g.sz < base.sz && g.escapement_deg.abs() < 1e-9 {
                                let base_px = typo_width_px_xps_origin(
                                    &base.text, base.sz, fonts, dpi, *bold, *italic,
                                )?;
                                let rt_px = typo_width_px_xps_origin(
                                    &g.text, g.sz, fonts, dpi, *bold, *italic,
                                )?;
                                left_px + (base_px - rt_px) * 0.5
                            } else {
                                left_px + dpi.twip_to_px_f(g.left_twip)
                            }
                        } else {
                            left_px + dpi.twip_to_px_f(g.left_twip)
                        };
                        page.texts.push(TextLine {
                            text: g.text.clone(),
                            sz: g.sz,
                            left_twip: left_twip.saturating_add(g.left_twip),
                            paint_origin_x: origin_x,
                            top_twip: top.saturating_add(g.top_twip),
                            body_w_twip: g.body_w_twip.max(layout.width_twip).saturating_add(20),
                            fonts: fonts.clone(),
                            color: *color,
                            bold: *bold,
                            italic: *italic,
                            super_script: false,
                            vert_align: VertAlign::Baseline,
                            body_sz: g.sz,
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
                            auto_space: line.auto_space,
                        });
                    }
                }
            }
            MixedSeg::CommentStart { .. } | MixedSeg::CommentEnd { .. } => {}
            MixedSeg::CommentRef { left_twip, id } => {
                let adv = line_advance_twip(DEFAULT_SZ)?;
                let top = top_twip.saturating_add(line.height_twip.saturating_sub(adv).max(0));
                let mark = COMMENT_MARK_TWIP;
                page.fills.push(RuleBlit {
                    left_twip: *left_twip,
                    top_twip: top.saturating_add(adv.saturating_sub(mark).max(0)),
                    width_twip: mark,
                    thickness_twip: mark,
                    color: [200, 90, 20],
                });
                page.comment_anchors.push((id.clone(), top));
            }
            MixedSeg::Control {
                left_twip,
                width_twip,
                height_twip,
                text,
                text_w_twip,
                sz,
                fonts,
                color,
                bold,
                italic,
            } => {
                let top =
                    top_twip.saturating_add(line.height_twip.saturating_sub(*height_twip).max(0));
                if top < 0 {
                    return Err(unsupported());
                }
                // Official fixed-format export omits SDT UI chrome.
                let _ = width_twip;
                if !text.is_empty() {
                    let text_left = *left_twip;
                    let text_top = top;
                    page.texts.push(TextLine {
                        text: text.clone(),
                        sz: *sz,
                        left_twip: text_left,
                        paint_origin_x: -1.0,
                        top_twip: text_top,
                        body_w_twip: *text_w_twip,
                        fonts: fonts.clone(),
                        color: *color,
                        bold: *bold,
                        italic: *italic,
                        super_script: false,
                        vert_align: VertAlign::Baseline,
                        body_sz: *sz,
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
                        auto_space: line.auto_space,
                    });
                }
            }
            MixedSeg::SepRule {
                left_twip,
                width_twip,
            } => {
                // Official (t584): BODY_SEP_TOP_TWIP below the line box top.
                let adv = line_advance_twip(DEFAULT_SZ)?;
                let line_top = top_twip.saturating_add(line.height_twip.saturating_sub(adv).max(0));
                let rule_top = line_top.saturating_add(BODY_SEP_TOP_TWIP);
                if rule_top < 0 {
                    return Err(unsupported());
                }
                page.rules.push(RuleBlit {
                    left_twip: *left_twip,
                    top_twip: rule_top,
                    width_twip: *width_twip,
                    thickness_twip: SEP_THICKNESS_TWIP,
                    color: [0, 0, 0],
                });
            }
        }
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod mixed_baseline_tests {
    use super::*;

    fn dpi_of(dpi: i64) -> RenderDpi {
        let mut map = serde_json::Map::new();
        map.insert("dpi".into(), serde_json::json!(dpi));
        RenderDpi::from_request(&map).unwrap()
    }

    fn fonts(ascii: &str, east: &str) -> RunFonts {
        RunFonts {
            ascii: ascii.into(),
            east_asia: east.into(),
            cs: String::new(),
            cs_on: false,
            sz: DEFAULT_SZ,
        }
    }

    fn text_seg(text: &str, sz: u32, fonts: RunFonts, color: [u8; 3]) -> MixedSeg {
        MixedSeg::Text {
            text: text.into(),
            sz,
            fonts,
            left_twip: 0,
            body_w_twip: 10_000,
            color,
            bold: false,
            italic: false,
            super_script: false,
            line_sz: sz,
            vert_align: VertAlign::Baseline,
            char_spacing_twip: 0,
            pair_kern: false,
            w_scale_pct: 100,
            highlight: None,
            underline: UnderlineKind::None,
            underline_color: None,
            strike: StrikeKind::None,
            outline: false,
            outline_width_pt: 0.0,
            outline_color: [0, 0, 0],
            outline_fill_under: false,
            outline_algn_inset: false,
            outline_cmpd_dbl: false,
            run_bdr: None,
            em: EmKind::None,
        }
    }

    fn line_of(height: i64, segs: Vec<MixedSeg>) -> MixedLine {
        MixedLine {
            height_twip: height,
            segs,
            shd_fill: None,
            shd_left_twip: 0,
            shd_width_twip: 0,
            auto_space: AutoSpace::default(),
        }
    }

    fn placed(line: &MixedLine, dpi: RenderDpi, body: bool) -> Vec<TextLine> {
        let mut page = Page::default();
        let result = if body {
            place_body_mixed_line(&mut page, line, 1_000, dpi)
        } else {
            place_mixed_line(&mut page, line, 1_000, dpi)
        };
        result.unwrap();
        page.texts
    }

    fn advance(sz: u32, text: &str, fonts: &RunFonts) -> i64 {
        line_advance_twip_for_text(sz, text, fonts, false, false).unwrap()
    }

    fn old_top(height: i64, adv: i64) -> i64 {
        1_000 + (height - adv).max(0)
    }

    #[test]
    fn cell_height_is_still_the_sum() {
        let dpi = dpi_of(96);
        let face = open_run_face(44, dpi, "微软雅黑", false, false).unwrap();
        let (ascent, descent) = face.cell_metrics().unwrap();
        let height = face.cell_height().unwrap();
        assert!((ascent + descent - height).abs() < 1e-6);
        assert!(ascent > 0.0 && descent >= 0.0);
    }

    #[test]
    fn same_size_different_color_keeps_bottom_align() {
        let dpi = dpi_of(96);
        let face = fonts("Calibri", "微软雅黑");
        let height = advance(44, "宽", &face);
        let line = line_of(
            height,
            vec![
                text_seg("宽", 44, face.clone(), [192, 0, 0]),
                text_seg("正", 44, face, [0, 0, 192]),
            ],
        );
        let texts = placed(&line, dpi, true);
        assert_eq!(texts.len(), 2);
        assert_eq!(texts[0].top_twip, old_top(height, height));
        assert_eq!(texts[1].top_twip, texts[0].top_twip);
        let (ascent, descent) =
            cell_ascent_descent_twip(44, "微软雅黑", false, false, dpi).unwrap();
        let half = (height - ascent - descent) / 2;
        assert!(half > 0, "留白应大于 0，才能区分共基线与底对齐");
        assert_ne!(texts[0].top_twip, 1_000 + half);
    }

    #[test]
    fn different_sizes_share_one_baseline() {
        let yahei = fonts("Calibri", "微软雅黑");
        let song = fonts("Calibri", "宋体");
        let height = advance(44, "宽", &yahei).max(advance(28, "疏", &song));
        let line = line_of(
            height,
            vec![
                text_seg("宽", 44, yahei, [192, 0, 0]),
                text_seg("疏", 28, song, [31, 78, 121]),
            ],
        );
        for dpi_n in [96, 144] {
            let dpi = dpi_of(dpi_n);
            let (a1, d1) = cell_ascent_descent_twip(44, "微软雅黑", false, false, dpi).unwrap();
            let (a2, d2) = cell_ascent_descent_twip(28, "宋体", false, false, dpi).unwrap();
            let max_a = a1.max(a2);
            let glyph = max_a + d1.max(d2);
            assert!(
                glyph <= height,
                "样张字形盒应放得进行盒，dpi={dpi_n} glyph={glyph} height={height}"
            );
            let half = (height - glyph) / 2;
            let baseline = 1_000 + half + max_a;
            let texts = placed(&line, dpi, true);
            assert_eq!(texts[0].top_twip, baseline - a1, "dpi={dpi_n}");
            assert_eq!(texts[1].top_twip, baseline - a2, "dpi={dpi_n}");
            assert_eq!(texts[0].top_twip + a1, texts[1].top_twip + a2);
            let adv1 = advance(44, "宽", &texts[0].fonts);
            assert_ne!(texts[0].top_twip, old_top(height, adv1));
        }
    }

    #[test]
    fn leading_spaces_do_not_switch_the_han_face() {
        let dpi = dpi_of(96);
        let yahei = fonts("Calibri", "微软雅黑");
        let song = fonts("Calibri", "宋体");
        let (han, _) = cell_ascent_descent_twip(44, "微软雅黑", false, false, dpi).unwrap();
        let (latin, _) = cell_ascent_descent_twip(44, "Calibri", false, false, dpi).unwrap();
        assert_ne!(han, latin, "两种字体的升部应能区分空格有没有换字体");
        let height = advance(44, "宽", &yahei).max(advance(28, "疏", &song));
        let plain = line_of(
            height,
            vec![
                text_seg("宽", 44, yahei.clone(), [192, 0, 0]),
                text_seg("疏", 28, song.clone(), [31, 78, 121]),
            ],
        );
        let spaced = line_of(
            height,
            vec![
                text_seg("  宽", 44, yahei, [192, 0, 0]),
                text_seg("疏", 28, song, [31, 78, 121]),
            ],
        );
        let a = placed(&plain, dpi, true);
        let b = placed(&spaced, dpi, true);
        assert_eq!(a[0].top_twip, b[0].top_twip);
        assert_eq!(a[1].top_twip, b[1].top_twip);
        let (a2, _) = cell_ascent_descent_twip(28, "宋体", false, false, dpi).unwrap();
        assert_eq!(b[0].top_twip + han, b[1].top_twip + a2);
    }

    #[test]
    fn mixed_script_run_falls_back() {
        let dpi = dpi_of(96);
        let mixed = fonts("Calibri", "微软雅黑");
        let song = fonts("Calibri", "宋体");
        let height = advance(44, "A宽", &mixed).max(advance(28, "疏", &song));
        let line = line_of(
            height,
            vec![
                text_seg("A宽", 44, mixed.clone(), [0, 0, 0]),
                text_seg("疏", 28, song.clone(), [0, 0, 0]),
            ],
        );
        let texts = placed(&line, dpi, true);
        let adv1 = advance(44, "A宽", &mixed);
        let adv2 = advance(28, "疏", &song);
        assert_eq!(texts[0].top_twip, old_top(height, adv1));
        assert_eq!(texts[1].top_twip, old_top(height, adv2));
    }

    #[test]
    fn image_on_the_line_falls_back() {
        let dpi = dpi_of(96);
        let yahei = fonts("Calibri", "微软雅黑");
        let song = fonts("Calibri", "宋体");
        let height = advance(44, "宽", &yahei).max(advance(28, "疏", &song));
        let mut segs = vec![
            text_seg("宽", 44, yahei.clone(), [0, 0, 0]),
            MixedSeg::Image {
                left_twip: 200,
                height_twip: 200,
                width_px: 1,
                height_px: 1,
                rgba: vec![255, 0, 0, 255],
            },
            text_seg("疏", 28, song.clone(), [0, 0, 0]),
        ];
        let line = line_of(height, segs.split_off(0));
        let texts = placed(&line, dpi, true);
        assert_eq!(
            texts[0].top_twip,
            old_top(height, advance(44, "宽", &yahei))
        );
        assert_eq!(texts[1].top_twip, old_top(height, advance(28, "疏", &song)));
    }

    #[test]
    fn scale_and_spacing_do_not_change_the_top() {
        let dpi = dpi_of(96);
        let yahei = fonts("Calibri", "微软雅黑");
        let song = fonts("Calibri", "宋体");
        let height = advance(44, "宽", &yahei).max(advance(28, "疏", &song));
        let mut wide = text_seg("宽", 44, yahei, [192, 0, 0]);
        let mut spaced = text_seg("疏", 28, song, [31, 78, 121]);
        if let MixedSeg::Text {
            w_scale_pct,
            underline,
            ..
        } = &mut wide
        {
            *w_scale_pct = 200;
            *underline = UnderlineKind::Wave;
        }
        if let MixedSeg::Text {
            char_spacing_twip, ..
        } = &mut spaced
        {
            *char_spacing_twip = 120;
        }
        let line = line_of(height, vec![wide, spaced]);
        let texts = placed(&line, dpi, true);
        let (a1, d1) = cell_ascent_descent_twip(44, "微软雅黑", false, false, dpi).unwrap();
        let (a2, d2) = cell_ascent_descent_twip(28, "宋体", false, false, dpi).unwrap();
        let max_a = a1.max(a2);
        let half = (height - max_a - d1.max(d2)) / 2;
        let baseline = 1_000 + half + max_a;
        assert_eq!(texts[0].top_twip, baseline - a1);
        assert_eq!(texts[1].top_twip, baseline - a2);
        assert_eq!(texts[0].underline, UnderlineKind::Wave);
        assert_eq!(texts[0].w_scale_pct, 200);
        assert_eq!(texts[1].char_spacing_twip, 120);
    }

    #[test]
    fn table_path_keeps_bottom_align() {
        let dpi = dpi_of(96);
        let yahei = fonts("Calibri", "微软雅黑");
        let song = fonts("Calibri", "宋体");
        let height = advance(44, "宽", &yahei).max(advance(28, "疏", &song));
        let line = line_of(
            height,
            vec![
                text_seg("宽", 44, yahei.clone(), [0, 0, 0]),
                text_seg("疏", 28, song.clone(), [0, 0, 0]),
            ],
        );
        let texts = placed(&line, dpi, false);
        assert_eq!(
            texts[0].top_twip,
            old_top(height, advance(44, "宽", &yahei))
        );
        assert_eq!(texts[1].top_twip, old_top(height, advance(28, "疏", &song)));
    }

    #[test]
    fn glyph_box_taller_than_the_line_falls_back() {
        let dpi = dpi_of(96);
        let yahei = fonts("Calibri", "微软雅黑");
        let song = fonts("Calibri", "宋体");
        let line = line_of(
            40,
            vec![
                text_seg("宽", 44, yahei.clone(), [0, 0, 0]),
                text_seg("疏", 28, song.clone(), [0, 0, 0]),
            ],
        );
        let texts = placed(&line, dpi, true);
        assert_eq!(texts[0].top_twip, old_top(40, advance(44, "宽", &yahei)));
        assert_eq!(texts[1].top_twip, old_top(40, advance(28, "疏", &song)));
    }
}
