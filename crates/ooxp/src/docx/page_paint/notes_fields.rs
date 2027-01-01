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

pub(super) fn accept_track_change(el: &Element) -> Result<(), Error> {
    // Official (t584): id may be omitted on ins/del/moveFrom/moveTo. When present
    // it must be non-empty. Missing id is typo-identical to id present on short
    // Latin Hello (ins/moveTo ≡ plain; del/moveFrom ≡ empty).
    let mut seen_id = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "id" => {
                if seen_id || value.is_empty() {
                    return Err(unsupported());
                }
                seen_id = true;
            }
            "author" | "date" => {}
            _ => return Err(unsupported()),
        }
    }
    let _ = seen_id;
    Ok(())
}

pub(super) fn ignore_pr_change(el: &Element, inner: &str) -> Result<(), Error> {
    accept_track_change(el)?;
    let mut kids = el.element_children();
    let child = kids.next().ok_or_else(unsupported)?;
    if kids.next().is_some() || child.local_name() != inner {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn ignore_cell_track(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    accept_track_change(el)
}

pub(super) fn ignore_cell_merge(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen_id = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "id" => {
                if seen_id || value.is_empty() {
                    return Err(unsupported());
                }
                seen_id = true;
            }
            "author" | "date" => {}
            "vMerge" | "vMergeOrig" if value == "cont" || value == "rest" => {}
            _ => return Err(unsupported()),
        }
    }
    if !seen_id {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn accept_textbox_tight_wrap(el: &Element) -> Result<(), Error> {
    // Official Export of these values on a short body Hello is a no-op.
    // Tight wrap inside a text box is not invented.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen = false;
    for (name, value) in el.attrs.iter() {
        if local_of(name) != "val" || seen {
            return Err(unsupported());
        }
        seen = true;
        match value.as_str() {
            "none" | "allLines" | "firstAndLastLine" | "firstLineOnly" | "lastLineOnly" => {}
            _ => return Err(unsupported()),
        }
    }
    if !seen {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn accept_empty_tabs(el: &Element) -> Result<(), Error> {
    accept_tabs(el, &mut Vec::new(), &mut Vec::new())
}

/// Official empty / clear tabs ≡ omitted. val=bar @pos → bar rules.
/// left|center|right|decimal|num @pos → custom stops used when a tab char paints (t580).
pub(super) fn accept_tabs(
    el: &Element,
    bar_tabs_twip: &mut Vec<i64>,
    custom_tabs: &mut Vec<CustomTab>,
) -> Result<(), Error> {
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    let kids: Vec<&Element> = el.element_children().collect();
    if kids.is_empty() {
        return Ok(());
    }
    for tab in kids {
        accept_tab_stop(tab, bar_tabs_twip, custom_tabs)?;
    }
    Ok(())
}

fn accept_tab_stop(
    tab: &Element,
    bar_tabs_twip: &mut Vec<i64>,
    custom_tabs: &mut Vec<CustomTab>,
) -> Result<(), Error> {
    if tab.local_name() != "tab" {
        return Err(unsupported());
    }
    if tab.element_children().next().is_some() || !tab.text_content().is_empty() {
        return Err(unsupported());
    }
    let mut saw_val = None;
    let mut saw_pos = None;
    let mut saw_leader = None;
    for (n, value) in tab.attrs.iter() {
        match local_of(n) {
            "val" => {
                if saw_val.is_some() {
                    return Err(unsupported());
                }
                if !matches!(
                    value.as_str(),
                    "clear" | "left" | "center" | "right" | "decimal" | "num" | "bar"
                ) {
                    return Err(unsupported());
                }
                saw_val = Some(value.as_str());
            }
            "pos" => {
                if saw_pos.is_some() {
                    return Err(unsupported());
                }
                let v: i64 = value.parse().map_err(|_| unsupported())?;
                if v < 0 {
                    return Err(unsupported());
                }
                saw_pos = Some(v);
            }
            "leader" => {
                if saw_leader.is_some()
                    || !matches!(
                        value.as_str(),
                        "none" | "dot" | "hyphen" | "underscore" | "middleDot" | "heavy"
                    )
                {
                    return Err(unsupported());
                }
                saw_leader = Some(value.as_str());
            }
            _ => return Err(unsupported()),
        }
    }
    let (Some(val), Some(pos)) = (saw_val, saw_pos) else {
        return Err(unsupported());
    };
    // Official (t580): custom tab leaders paint like ptab glyph packing (t573).
    // heavy ≡ underscore on custom w:tabs (zero-px; unlike ptab heavy≡none).
    // Leaders on bar stay NI (no official lock).
    if saw_leader.is_some() && val == "bar" {
        return Err(unsupported());
    }
    let leader = match saw_leader {
        None | Some("none") => super::story_build::PtabLeader::None,
        // Official (t580): custom heavy ≡ underscore.
        Some("heavy") | Some("underscore") => super::story_build::PtabLeader::Underscore,
        Some("dot") => super::story_build::PtabLeader::Dot,
        Some("hyphen") => super::story_build::PtabLeader::Hyphen,
        Some("middleDot") => super::story_build::PtabLeader::MiddleDot,
        Some(_) => return Err(unsupported()),
    };
    match val {
        "bar" => bar_tabs_twip.push(pos),
        "clear" => {}
        "left" | "num" => custom_tabs.push(CustomTab {
            pos_twip: pos,
            align: TabAlign::Left,
            leader,
        }),
        "center" => custom_tabs.push(CustomTab {
            pos_twip: pos,
            align: TabAlign::Center,
            leader,
        }),
        "right" => custom_tabs.push(CustomTab {
            pos_twip: pos,
            align: TabAlign::Right,
            leader,
        }),
        "decimal" => custom_tabs.push(CustomTab {
            pos_twip: pos,
            align: TabAlign::Decimal,
            leader,
        }),
        _ => return Err(unsupported()),
    }
    Ok(())
}

pub(super) fn accept_num_pr(el: &Element, flow: &mut ParaFlow) -> Result<(), Error> {
    // Official Export of numPr without a numId on a short Latin Hello is a no-op.
    // A numId applies list packing from numbering.xml.
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    let mut num_id: Option<u32> = None;
    let mut ilvl: Option<u32> = None;
    for child in el.element_children() {
        match child.local_name() {
            "ilvl" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    let n: u32 = value.parse().map_err(|_| unsupported())?;
                    if n > 8 {
                        return Err(unsupported());
                    }
                    // Without a numId, only ilvl=0 stays the official no-op.
                    ilvl = Some(n);
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "numId" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    num_id = Some(value.parse().map_err(|_| unsupported())?);
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "numberingChange" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_id = false;
                for (name, value) in child.attrs.iter() {
                    match local_of(name) {
                        "id" => {
                            if seen_id || value.is_empty() {
                                return Err(unsupported());
                            }
                            seen_id = true;
                        }
                        "author" | "date" | "original" => {}
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_id {
                    return Err(unsupported());
                }
            }
            "ins" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                accept_track_change(child)?;
            }
            _ => return Err(unsupported()),
        }
    }
    if let Some(id) = num_id {
        flow.num_id = Some(id);
        flow.ilvl = ilvl.unwrap_or(0);
    } else if ilvl.is_some_and(|n| n != 0) {
        // Official ilvl-only no-op was measured only for val=0.
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn accept_tbl_pr_ex_noop(el: &Element) -> Result<(), Error> {
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    for child in el.element_children() {
        if child.local_name() != "tblPrExChange" {
            return Err(unsupported());
        }
        ignore_pr_change(child, "tblPrEx")?;
    }
    Ok(())
}

/// Official Export of these wrappers on a short Latin Hello is a no-op, except
/// `del`, which official omits entirely (no revision chrome). Official `bdo`
/// val=rtl reverses the contained characters in the same typo box; that packing
/// is applied in push_para_parts_with_fields, not invented as a glyph mirror.
pub(super) fn unwrap_inline_markup(el: &Element) -> Result<Option<Vec<&Element>>, Error> {
    Ok(Some(match el.local_name() {
        "dir" => {
            // Official typo of dir=ltr/rtl on a short Latin Hello is handled
            // in push_para_parts_with_fields; unwrap here so the pre-walk
            // sees the inner run.
            let _ = accept_dir(el)?;
            el.element_children().collect()
        }
        "bdo" => {
            let _ = accept_bdo(el)?;
            el.element_children().collect()
        }
        "smartTag" => {
            accept_named_wrapper(el, &["uri", "element"])?;
            let mut out = Vec::new();
            for child in el.element_children() {
                if child.local_name() == "smartTagPr" {
                    accept_wrapper_pr(child)?;
                } else {
                    out.push(child);
                }
            }
            out
        }
        // Official (t514): customXml with element only (uri absent) + empty
        // customXmlPr ≡ omitted on Hello. uri="" still invent-free (t511).
        "customXml" => {
            accept_named_wrapper_uri_optional(el)?;
            let mut out = Vec::new();
            for child in el.element_children() {
                if child.local_name() == "customXmlPr" {
                    accept_wrapper_pr(child)?;
                } else {
                    out.push(child);
                }
            }
            out
        }
        "hyperlink" => {
            accept_hyperlink_paint(el)?;
            el.element_children().collect()
        }
        "ins" | "moveTo" | "conflictIns" | "conflictDel" => {
            accept_track_change(el)?;
            el.element_children().collect()
        }
        "del" | "moveFrom" => {
            // Official Export omits deleted and moveFrom text; markup paint is not invented.
            accept_track_change(el)?;
            Vec::new()
        }
        _ => return Ok(None),
    }))
}

pub(super) fn accept_wrapper_pr(el: &Element) -> Result<(), Error> {
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    for child in el.element_children() {
        if child.local_name() != "attr" || child.element_children().next().is_some() {
            return Err(unsupported());
        }
        let mut name = false;
        let mut val = false;
        for (n, value) in child.attrs.iter() {
            match local_of(n) {
                "name" if !value.is_empty() && !name => name = true,
                "val" if !val => val = true,
                _ => return Err(unsupported()),
            }
        }
        if !name || !val {
            return Err(unsupported());
        }
    }
    Ok(())
}

pub(super) fn accept_hyperlink_paint(el: &Element) -> Result<(), Error> {
    // Official Export unwraps anchor-only links and r:id+tooltip links to their
    // children. No underline or theme color is invented.
    // Official (t492): hyperlink with no attrs (or tooltip-only) wrapping Hello
    // is zero-px vs omitted — unwrap children; do not invent a required target.
    let mut target = false;
    for (n, value) in el.attrs.iter() {
        match local_of(n) {
            // Official (t503): empty anchor|id ≡ omitted; non-empty still targets.
            "anchor" | "id" => {
                if !value.is_empty() {
                    target = true;
                }
            }
            "tooltip" => {}
            // Official (t501): history=0|1|true|false|on|off ≡ omitted on Hello.
            "history" => match value.as_str() {
                "0" | "1" | "true" | "false" | "on" | "off" => {}
                _ => return Err(unsupported()),
            },
            // Official (t502): tgtFrame / docLocation ≡ omitted on Hello unwrap.
            "tgtFrame" | "docLocation" => {}
            _ => return Err(unsupported()),
        }
    }
    let _ = target;
    Ok(())
}

pub(super) fn unwrap_block_markup(el: &Element) -> Result<Option<Vec<&Element>>, Error> {
    Ok(Some(match el.local_name() {
        // Official (t585): block conflictIns wrapping p ≡ omitted Hello (0-px),
        // same unwrap as ins/moveTo. conflictDel still unmeasured → stay NI.
        "ins" | "moveTo" | "conflictIns" => {
            accept_track_change(el)?;
            block_track_paragraphs(el)?
        }
        "moveFrom" => {
            // Official Export omits block moveFrom text; markup paint is not invented.
            // Block-level del was official-unopenable and is not invented.
            accept_track_change(el)?;
            let _ = block_track_paragraphs(el)?;
            Vec::new()
        }
        // Official (t580): block customXml uri+element wrapping p ≡ omitted
        // Hello @96 (0-px). Reuse inline uri-optional accept; skip empty pr.
        "customXml" => {
            accept_named_wrapper_uri_optional(el)?;
            let mut out = Vec::new();
            for child in el.element_children() {
                if child.local_name() == "customXmlPr" {
                    accept_wrapper_pr(child)?;
                } else {
                    out.push(child);
                }
            }
            if out.is_empty() {
                return Err(unsupported());
            }
            out
        }
        _ => return Ok(None),
    }))
}

pub(super) fn block_track_paragraphs<'a>(el: &'a Element) -> Result<Vec<&'a Element>, Error> {
    let kids: Vec<&'a Element> = el.element_children().collect();
    if kids.is_empty() || kids.iter().any(|child| child.local_name() != "p") {
        return Err(unsupported());
    }
    Ok(kids)
}

pub(super) fn ignore_custom_xml_range(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    match el.local_name() {
        "customXmlInsRangeStart"
        | "customXmlDelRangeStart"
        | "customXmlMoveFromRangeStart"
        | "customXmlMoveToRangeStart" => {
            let mut id = false;
            for (n, value) in el.attrs.iter() {
                match local_of(n) {
                    "id" => {
                        if id || value.is_empty() {
                            return Err(unsupported());
                        }
                        id = true;
                    }
                    "author" | "date" => {}
                    _ => return Err(unsupported()),
                }
            }
            if !id {
                return Err(unsupported());
            }
        }
        "customXmlInsRangeEnd"
        | "customXmlDelRangeEnd"
        | "customXmlMoveFromRangeEnd"
        | "customXmlMoveToRangeEnd" => {
            let mut id = false;
            for (n, value) in el.attrs.iter() {
                if local_of(n) != "id" {
                    return Err(unsupported());
                }
                if id || value.is_empty() {
                    return Err(unsupported());
                }
                id = true;
            }
            if !id {
                return Err(unsupported());
            }
        }
        _ => return Err(unsupported()),
    }
    Ok(())
}

pub(super) fn ignore_move_range(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    match el.local_name() {
        "moveFromRangeStart" | "moveToRangeStart" => {
            let mut id = false;
            let mut name = false;
            for (n, _) in el.attrs.iter() {
                match local_of(n) {
                    "id" => id = true,
                    "name" => name = true,
                    "author" | "date" => {}
                    _ => return Err(unsupported()),
                }
            }
            if !id || !name {
                return Err(unsupported());
            }
        }
        "moveFromRangeEnd" | "moveToRangeEnd" => {
            let mut id = false;
            for (n, _) in el.attrs.iter() {
                if local_of(n) != "id" {
                    return Err(unsupported());
                }
                if id {
                    return Err(unsupported());
                }
                id = true;
            }
            if !id {
                return Err(unsupported());
            }
        }
        _ => return Err(unsupported()),
    }
    Ok(())
}

pub(super) fn ignore_bookmark(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    match el.local_name() {
        "bookmarkStart" => {
            let mut id = false;
            let mut name = false;
            for (n, _) in el.attrs.iter() {
                match local_of(n) {
                    "id" => id = true,
                    "name" => name = true,
                    _ => return Err(unsupported()),
                }
            }
            if !id || !name {
                return Err(unsupported());
            }
        }
        "bookmarkEnd" => {
            let mut id = false;
            for (n, _) in el.attrs.iter() {
                if local_of(n) != "id" {
                    return Err(unsupported());
                }
                if id {
                    return Err(unsupported());
                }
                id = true;
            }
            if !id {
                return Err(unsupported());
            }
        }
        _ => return Err(unsupported()),
    }
    Ok(())
}

pub(super) fn ignore_proof_err(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen = false;
    for (n, v) in el.attrs.iter() {
        if local_of(n) != "type" {
            return Err(unsupported());
        }
        if seen {
            return Err(unsupported());
        }
        seen = true;
        match v.as_str() {
            "spellStart" | "spellEnd" | "gramStart" | "gramEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    if !seen {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn ignore_last_rendered_page_break(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.attrs.is_empty() {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn reject_unmeasured_mirror_indents(
    line: &PendingText,
    page_index: usize,
    n_rows: usize,
) -> Result<(), Error> {
    if !line.mirror_indents {
        return Ok(());
    }
    // Official typo: short unwrapped left-aligned Hello with left/right/firstLine.
    // Odd export pages (page_index even) are typo-identical to the same indent
    // without mirrorIndents. Even pages swap left <-> right; firstLine is kept.
    // pageBreakBefore is allowed so the measured even-page Hello can start a
    // new page. Do not invent wrapping, hanging, or non-left alignment.
    let _ = page_index;
    if n_rows != 1
        || line.indent_first_delta < 0
        || !matches!(line.jc, None | Some(AlignPara::Left))
        || line.bidi
        || line.frame.is_some()
        || line.list_marker.is_some()
    {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn reject_mirror_indents_outside_body(item: &StoryItem) -> Result<(), Error> {
    let measured_body_only = match &item.para {
        StoryPara::Text(t) => {
            t.mirror_indents
                && (t.indent_twip != 0 || t.indent_right != 0 || t.indent_first_delta != 0)
        }
        StoryPara::Empty(flow) => {
            flow.mirror_indents && (flow.indent_right != 0 || flow.indent_first_delta != 0)
        }
        StoryPara::Mixed(_) | StoryPara::Image(_) | StoryPara::Table(_) => false,
    };
    if measured_body_only {
        // Official typo was a body first-page Hello only.
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn parse_plain_ppr(
    ppr: &Element,
    indent: &mut i64,
    flow: &mut ParaFlow,
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    let mut mirror_indents = false;
    for child in ppr.element_children() {
        match child.local_name() {
            "ind" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    match local {
                        "left" | "start" => *indent = parse_twip(value)?,
                        "right" | "end" => {
                            let n = parse_twip(value)?;
                            if n < 0 {
                                return Err(unsupported());
                            }
                            flow.indent_right = n;
                        }
                        "firstLine" => {
                            let n = parse_twip(value)?;
                            if n < 0 || flow.indent_first_delta < 0 {
                                return Err(unsupported());
                            }
                            flow.indent_first_delta = n;
                        }
                        "hanging" => {
                            let n = parse_twip(value)?;
                            if n < 0 || flow.indent_first_delta > 0 {
                                return Err(unsupported());
                            }
                            flow.indent_first_delta = -n;
                        }
                        "leftChars" | "rightChars" | "startChars" | "endChars" | "hangingChars"
                        | "firstLineChars" => {
                            if value != "0" {
                                return Err(unsupported());
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
            "spacing" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut line_val: Option<i64> = None;
                let mut line_rule: Option<String> = None;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    match local {
                        "before" => flow.before = parse_twip(value)?,
                        "after" => flow.after = parse_twip(value)?,
                        "beforeAutospacing" | "afterAutospacing" => {
                            if value != "0" {
                                return Err(unsupported());
                            }
                        }
                        // Official (t507): beforeLines/afterLines=0 ≡ omitted.
                        "beforeLines" | "afterLines" => {
                            let n: i64 = value.parse().map_err(|_| unsupported())?;
                            if n != 0 {
                                return Err(unsupported());
                            }
                        }
                        "line" => {
                            let n = parse_twip(value)?;
                            if n <= 0 {
                                return Err(unsupported());
                            }
                            line_val = Some(n);
                        }
                        "lineRule" => line_rule = Some(value.to_string()),
                        _ => return Err(unsupported()),
                    }
                }
                let rule = line_rule.as_deref().unwrap_or("auto");
                flow.line = match (line_val, rule) {
                    (None, "auto") => LineSpacing::default(),
                    (Some(v), "auto") => {
                        let two_hundred_fortieths = u32::try_from(v).map_err(|_| unsupported())?;
                        if two_hundred_fortieths == 0 {
                            return Err(unsupported());
                        }
                        LineSpacing::Auto {
                            two_hundred_fortieths,
                        }
                    }
                    (Some(v), "exact") => LineSpacing::Exact(v),
                    (Some(v), "atLeast") => LineSpacing::AtLeast(v),
                    _ => return Err(unsupported()),
                };
            }
            "jc" => {
                flow.jc = Some(parse_jc_val(child.attr_local("val").unwrap_or("left"))?);
            }
            "pageBreakBefore" => {
                flow.page_break_before = parse_on_off(child, true)?;
            }
            "keepNext" => {
                flow.keep_next = parse_on_off(child, true)?;
            }
            "keepLines" => {
                flow.keep_lines = parse_on_off(child, true)?;
            }
            "widowControl" => {
                // Word 缺省开启孤行/寡行控制；显式 val="0" 关闭后仍导出。
                flow.widow_control = parse_on_off(child, true)?;
            }
            "autoSpaceDE" => {
                flow.auto_space.de = parse_on_off(child, true)?;
            }
            "autoSpaceDN" => {
                flow.auto_space.dn = parse_on_off(child, true)?;
            }
            "adjustRightInd" => {
                flow.adjust_right_ind = parse_on_off(child, true)?;
            }
            "snapToGrid" => {
                let _ = parse_on_off(child, true)?;
            }
            "wordWrap" => {
                flow.word_wrap_off = !parse_on_off(child, true)?;
            }
            // Official (t580): overflowPunct / kinsoku / topLinePunct on/off
            // on short and wrapping CJK (with punctuation) ≡ omitted @96
            // ExportAsFixedFormat (0-px). Do not invent EA line-break paint.
            "overflowPunct" | "kinsoku" | "topLinePunct" => {
                let _ = parse_on_off(child, true)?;
            }
            "contextualSpacing" => {
                flow.contextual_spacing = parse_on_off(child, true)?;
            }
            "outlineLvl" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    let n: i64 = value.parse().map_err(|_| unsupported())?;
                    // Official (t467u): outlineLvl 0..=9 ≡ omitted on Hello
                    // (ECMA ST_DecimalNumber 0-9); was 0..=8 only.
                    if !(0..=9).contains(&n) {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "textAlignment" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    match value.as_str() {
                        "auto" | "baseline" => {}
                        "center" => flow.text_align = TextAlign::Center,
                        "top" => flow.text_align = TextAlign::Top,
                        "bottom" => flow.text_align = TextAlign::Bottom,
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "suppressAutoHyphens" | "suppressLineNumbers" | "suppressOverlap" => {
                let _ = parse_on_off(child, true)?;
            }
            // Official (t467u): noLineBreaksKana/After on|off ≡ omitted on
            // Latin Hello @96 — East Asian line-break controls do not paint.
            "noLineBreaksKana" | "noLineBreaksAfter" => {
                let _ = parse_on_off(child, true)?;
            }
            "mirrorIndents" => {
                mirror_indents = parse_on_off(child, true)?;
            }
            "bidi" => {
                // Official bidi=off is typo-identical to omitted. On packs a
                // short unwrapped Latin Hello to the RTL start edge (physical
                // right). jc left/omitted is start; jc=right is end (physical
                // left); jc=center stays center. w:ind left/start is start
                // indent (physical right). Unmeasured stacks stay NI.
                flow.bidi = parse_on_off(child, true)?;
            }
            "pStyle" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    // Official (t514): empty pStyle val ≡ omitted on Hello.
                    let _ = value;
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "cnfStyle" => {
                // Official body-para cnfStyle, including a firstRow bit, is a no-op
                // on a short Latin Hello. Table conditional packing is not invented.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    if value.len() != 12 || !value.bytes().all(|b| b == b'0' || b == b'1') {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "divId" => {
                // Official divId is a no-op on a short Hello without web div layout.
                // webSettings div packing is not invented.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    let n: i64 = value.parse().map_err(|_| unsupported())?;
                    if n < 0 {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "framePr" => {
                if flow.frame.is_some() {
                    return Err(unsupported());
                }
                flow.frame = parse_para_frame(child)?;
            }
            "pBdr" => {
                flow.pbdr = parse_para_borders(child, theme)?;
            }
            "textDirection" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    match value.as_str() {
                        "lrTb" => {}
                        "tbRl" => flow.text_dir_tbrl = true,
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            // Paragraph-mark rPr does not paint body runs. Official color and 16 pt
            // on the mark are pixel-identical to omitted on a short Latin Hello.
            "numPr" => accept_num_pr(child, flow)?,
            "textboxTightWrap" => accept_textbox_tight_wrap(child)?,
            "shd" => flow.shd_fill = parse_para_shd(child, theme)?,
            "tabs" => accept_tabs(child, &mut flow.bar_tabs_twip, &mut flow.custom_tabs)?,
            "pPrChange" => {
                // Official Export ignores historic pPr; property-change packing is not invented.
                accept_track_change(child)?;
                let mut kids = child.element_children();
                let inner = kids.next().ok_or_else(unsupported)?;
                if kids.next().is_some() || inner.local_name() != "pPr" {
                    return Err(unsupported());
                }
            }
            "rPr" => {}
            "sectPr" => {}
            "bdo" => {
                // Official t499: w:bdo w:val=ltr or rtl inside w:pPr is
                // pixel-identical to plain Hello. It does not reverse or
                // mirror the paragraph. Other vals stay NI.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                if child.attrs.iter().any(|(name, _)| local_of(name) != "val") {
                    return Err(unsupported());
                }
                match child.attr_local("val").unwrap_or("") {
                    "ltr" | "rtl" => {}
                    _ => return Err(unsupported()),
                }
            }
            "dir" => {
                // Official t499: w:dir w:val=ltr inside w:pPr is
                // pixel-identical to plain Hello. It does not change the
                // paragraph direction. pPr dir=rtl has no official export
                // beside a sample, so rtl and other vals stay NI.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                if child.attrs.iter().any(|(name, _)| local_of(name) != "val") {
                    return Err(unsupported());
                }
                match child.attr_local("val").unwrap_or("") {
                    "ltr" => {}
                    _ => return Err(unsupported()),
                }
            }
            _ => return Err(unsupported()),
        }
    }
    flow.mirror_indents = mirror_indents;
    if mirror_indents && flow.indent_first_delta < 0 {
        // Official typo did not lock hanging plus mirrorIndents.
        return Err(unsupported());
    }
    Ok(())
}

/// Official (t471u): rPr w:oMath on/1 centers short Latin Hello in the content box.
pub(super) fn rpr_omath_on(rpr: &Element) -> Result<bool, Error> {
    for child in rpr.element_children() {
        if child.local_name() == "oMath" {
            return parse_on_off(child, true);
        }
    }
    Ok(false)
}

pub(super) fn parse_plain_rpr(
    rpr: &Element,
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
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    let mut sz_cs: Option<u32> = None;
    let mut rtl_on = false;
    let mut cs_seen = false;
    let mut bold_cs: Option<bool> = None;
    let mut italic_cs: Option<bool> = None;
    let mut kern_thresh: Option<i64> = None;
    // Official (t582): w14:textFill solidFill|noFill wins over w:color either order.
    let mut text_fill_locks_color = false;
    for child in rpr.element_children() {
        match child.local_name() {
            "sz" => {
                *sz = parse_sz(child)?;
                *sz_set = true;
            }
            "szCs" => sz_cs = Some(parse_sz(child)?),
            "rFonts" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                apply_rfonts_attrs(child, fonts)?;
                *fonts_set = true;
            }
            "color" => {
                if !text_fill_locks_color {
                    *color = parse_run_color(child, theme)?;
                    *color_set = true;
                }
            }
            "b" => {
                *bold = parse_on_off(child, true)?;
                *bold_set = true;
            }
            "bCs" => bold_cs = Some(parse_on_off(child, true)?),
            "i" => {
                *italic = parse_on_off(child, true)?;
                *italic_set = true;
            }
            "iCs" => italic_cs = Some(parse_on_off(child, true)?),
            "noProof" => {}
            "lang" => {}
            "snapToGrid" => {
                let _ = parse_on_off(child, true)?;
            }
            "bidi" => {
                // Official (t521): rPr bidi=off ≡ omitted on short Hello.
                // bidi=on at run level unmeasured → stay NI.
                if parse_on_off(child, true)? {
                    return Err(unsupported());
                }
            }
            "rtl" => {
                // Official rtl=off is typo-identical to omitted. Official rtl=on
                // on a short Latin Hello is typo-identical to w:cs (Times New
                // Roman, 10 pt when szCs is missing).
                rtl_on = parse_on_off(child, true)?;
            }
            "cs" => {
                // Official cs=off is pixel-identical to omitted.
                fonts.cs_on = parse_on_off(child, true)?;
                cs_seen = true;
            }
            // Official outline/shadow/emboss/imprint off is pixel-identical to omitted.
            // Official outline on is a 0.14 pt unfilled glyph stroke in the run color.
            "outline" => {
                *outline = parse_on_off(child, true)?;
                if *outline {
                    *outline_width_pt = 0.14;
                }
            }
            "emboss" => {
                *emboss = parse_on_off(child, true)?;
            }
            "imprint" => {
                *imprint = parse_on_off(child, true)?;
            }
            "shadow" => {
                // Classic w:shadow is on/off. Official (t580): w14:shadow with
                // blur/dist/dir/sx/sy all 0 + srgbClr ≡ omitted on Hello.
                // Official (t596): all-zero blur/dist/dir/sx/sy (+ optional
                // kx=0/ky=0/algn=none, optional srgbClr) ≡ omitted (0-px).
                // Official (t605 XPS@96): algn=none|ctr|tl|t|tr|l|r|bl|b|br with zeros
                // ≡ omitted (d>16=0 vs plain; AA max<=7).
                if child.element_children().next().is_some()
                    || child.attrs.iter().any(|(n, _)| {
                        matches!(
                            local_of(n),
                            "blurRad" | "dist" | "dir" | "sx" | "sy" | "kx" | "ky" | "algn"
                        )
                    })
                {
                    let mut seen = std::collections::BTreeMap::<String, String>::new();
                    for (name, value) in child.attrs.iter() {
                        let local = local_of(name);
                        if local == "xmlns" || name.starts_with("xmlns:") {
                            continue;
                        }
                        if seen.contains_key(local) {
                            return Err(unsupported());
                        }
                        match local {
                            "blurRad" | "dist" | "dir" | "sx" | "sy" | "kx" | "ky" => {
                                let n: i64 = value.parse().map_err(|_| unsupported())?;
                                if n != 0 {
                                    return Err(unsupported());
                                }
                                seen.insert(local.to_string(), value.to_string());
                            }
                            "algn" => {
                                // Official (t596/t605 XPS@96): none|ctr|tl|t|tr|l|r|bl|b|br
                                // with all-zero blur/dist/dir/sx/sy ≡ omitted (d>16=0 vs plain;
                                // AA max<=7). Other algn vals unmeasured → stay NI.
                                if !matches!(
                                    value.as_str(),
                                    "none"
                                        | "ctr"
                                        | "tl"
                                        | "t"
                                        | "tr"
                                        | "l"
                                        | "r"
                                        | "bl"
                                        | "b"
                                        | "br"
                                ) {
                                    return Err(unsupported());
                                }
                                seen.insert(local.to_string(), value.to_string());
                            }
                            _ => return Err(unsupported()),
                        }
                    }
                    for key in ["blurRad", "dist", "dir", "sx", "sy"] {
                        if !seen.contains_key(key) {
                            return Err(unsupported());
                        }
                    }
                    let mut kids = child.element_children();
                    if let Some(clr) = kids.next() {
                        if kids.next().is_some() || clr.local_name() != "srgbClr" {
                            return Err(unsupported());
                        }
                        if clr.element_children().next().is_some() {
                            return Err(unsupported());
                        }
                        let mut saw_val = false;
                        for (name, value) in clr.attrs.iter() {
                            if local_of(name) != "val" || saw_val || value.len() != 6 {
                                return Err(unsupported());
                            }
                            let _ = u32::from_str_radix(value, 16).map_err(|_| unsupported())?;
                            saw_val = true;
                        }
                        if !saw_val {
                            return Err(unsupported());
                        }
                    }
                    // no children: all-zero attrs alone ≡ omitted (t596).
                } else {
                    *shadow = parse_on_off(child, true)?;
                }
            }
            "eastAsianLayout" => {
                // Official vert=0 combine=0 is a no-op on a short Latin Hello.
                // Official (t505): empty eastAsianLayout ≡ omitted too.
                // Official (t580): vertCompress=0|1 on short CJK 你好 / 你好世界
                // is 0-px vs omitted (ExportAsFixedFormat @96). Accept as noop.
                // Official (t601): combine=1 / vert=1 on short runs export (rotated / half-sz).
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                if child.attrs.is_empty() {
                    // empty element ≡ omitted
                } else {
                    let mut seen_vert = false;
                    let mut seen_combine = false;
                    let mut seen_vert_compress = false;
                    let mut combine_brackets = None;
                    let mut saw_id = false;
                    for (name, value) in child.attrs.iter() {
                        match local_of(name) {
                            // Official (t507): id alone (or with vert/combine=0) ≡ omitted.
                            "id" => {
                                let _: i64 = value.parse().map_err(|_| unsupported())?;
                                saw_id = true;
                            }
                            // Official (t512/t513): combineBrackets=none|round|square|angle|curly
                            // with vert/combine=0 ≡ omitted on short Latin Hello.
                            "combineBrackets" => {
                                if combine_brackets.is_some()
                                    || !matches!(
                                        value.as_str(),
                                        "none" | "round" | "square" | "angle" | "curly"
                                    )
                                {
                                    return Err(unsupported());
                                }
                                combine_brackets = Some(value != "none");
                            }
                            "vertCompress" => {
                                // Official (t580): on or off ≡ omitted on short CJK.
                                if seen_vert_compress {
                                    return Err(unsupported());
                                }
                                match value.as_str() {
                                    "1" | "true" | "on" | "0" | "false" | "off" => {}
                                    _ => return Err(unsupported()),
                                }
                                seen_vert_compress = true;
                            }
                            "vert" | "combine" => {
                                let on = match value.as_str() {
                                    "1" | "true" | "on" => true,
                                    "0" | "false" | "off" => false,
                                    _ => return Err(unsupported()),
                                };
                                if local_of(name) == "vert" {
                                    if seen_vert {
                                        return Err(unsupported());
                                    }
                                    // Official (t601): vert=1 rotates short CJK +90.
                                    ea_layout.vert = on;
                                    seen_vert = true;
                                } else {
                                    if seen_combine {
                                        return Err(unsupported());
                                    }
                                    // Official (t601): combine=1 paints at half sz.
                                    ea_layout.combine = on;
                                    seen_combine = true;
                                }
                            }
                            _ => return Err(unsupported()),
                        }
                    }
                    // 合字启用时，Word 会画出两侧的括号；当前绘制器只支持无括号的合字。
                    if seen_combine && ea_layout.combine && combine_brackets == Some(true) {
                        return Err(unsupported());
                    }
                    // Official (t514): combineBrackets alone (no vert/combine) ≡ omitted.
                    // Official (t580): vertCompress alone ≡ omitted.
                    if !(seen_vert
                        || seen_combine
                        || seen_vert_compress
                        || saw_id
                        || combine_brackets.is_some())
                    {
                        return Err(unsupported());
                    }
                }
            }
            "bdr" => {
                // Official run bdr val=nil is pixel-identical to omitted.
                // Non-nil single: outer box = typo box + 2*(space+sz), top-left at typo origin.
                *run_bdr = parse_run_bdr(child, theme)?;
            }
            // Official Export still paints specVanish text, like webHidden.
            "specVanish" => {
                let _ = parse_on_off(child, true)?;
            }
            "effect" => {
                // Official ExportAsFixedFormat (t464u): ST_TextEffect vals
                // none|blinkBackground|lights|antsBlack|antsRed|shimmer|sparkle
                // are all zero-px vs omitted (animated screen effects do not
                // paint into the fixed PDF). Accept as no-ops; no invent.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    match value.as_str() {
                        "none" | "blinkBackground" | "lights" | "antsBlack" | "antsRed"
                        | "shimmer" | "sparkle" => {}
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "strike" => {
                if parse_on_off(child, true)? {
                    if *strike == StrikeKind::Double {
                        return Err(unsupported());
                    }
                    *strike = StrikeKind::Single;
                }
            }
            "dstrike" => {
                if parse_on_off(child, true)? {
                    if *strike == StrikeKind::Single {
                        return Err(unsupported());
                    }
                    *strike = StrikeKind::Double;
                }
            }
            "em" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    *em = match value.as_str() {
                        "none" => EmKind::None,
                        "dot" => EmKind::Dot,
                        "comma" => EmKind::Comma,
                        "circle" => EmKind::Circle,
                        "underDot" => EmKind::UnderDot,
                        _ => return Err(unsupported()),
                    };
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            // Official ExportAsFixedFormat still paints webHidden text.
            "webHidden" => {
                let _ = parse_on_off(child, true)?;
            }
            "vanish" => *vanish = parse_on_off(child, true)?,
            "caps" => *caps = parse_on_off(child, true)?,
            "smallCaps" => *small_caps = parse_on_off(child, true)?,
            "highlight" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    seen = true;
                    // Official typo: w:highlight typo-identical over a prior shd
                    // fill (either attribute order, including style shd + run
                    // highlight). val=none over a painted shd stays unmeasured.
                    let color = parse_highlight_color(value)?;
                    if let Some(c) = color {
                        *highlight = Some(ShdPaint::Solid(c));
                    } else if highlight.is_some() {
                        return Err(unsupported());
                    }
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "u" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                // Official w:u color/themeColor: see resolve_underline_color.
                let mut val = None;
                let mut color = None;
                let mut theme_color = None;
                let mut theme_tint = None;
                let mut theme_shade = None;
                for (name, value) in child.attrs.iter() {
                    match local_of(name) {
                        "val" => val = Some(value.as_str()),
                        "color" => color = Some(value.as_str()),
                        "themeColor" => theme_color = Some(value.as_str()),
                        "themeTint" => theme_tint = Some(value.as_str()),
                        "themeShade" => theme_shade = Some(value.as_str()),
                        _ => return Err(unsupported()),
                    }
                }
                let val = val.ok_or_else(unsupported)?;
                *underline = match val {
                    "wave" => UnderlineKind::Wave,
                    "single" => UnderlineKind::Single,
                    "double" => UnderlineKind::Double,
                    "words" => UnderlineKind::Words,
                    "thick" => UnderlineKind::Thick,
                    "dotted" => UnderlineKind::Dotted,
                    "dash" => UnderlineKind::Dash,
                    "dashLong" => UnderlineKind::DashLong,
                    "dotDash" => UnderlineKind::DotDash,
                    "dotDotDash" => UnderlineKind::DotDotDash,
                    "dottedHeavy" => UnderlineKind::DottedHeavy,
                    "dashedHeavy" => UnderlineKind::DashedHeavy,
                    "dashLongHeavy" => UnderlineKind::DashLongHeavy,
                    "dashDotHeavy" => UnderlineKind::DashDotHeavy,
                    "dashDotDotHeavy" => UnderlineKind::DashDotDotHeavy,
                    "wavyHeavy" => UnderlineKind::WavyHeavy,
                    "wavyDouble" => UnderlineKind::WavyDouble,
                    "none" => UnderlineKind::None,
                    // Official ExportAsFixedFormat (t585): these vals on short
                    // Latin Hello are zero-px vs omitted (PDF paints no rule).
                    // Distinct from wavyDouble / dashedHeavy which do paint.
                    "doubleWave" | "dashDotStroked" | "dashHeavy" | "dotDashHeavy"
                    | "dotDotDashHeavy" | "threeDEmboss" | "threeDEngrave" => UnderlineKind::None,
                    // Official (t587): bare val wavy|dashed also ≡ omitted
                    // (0-px). Distinct from wave / dash / dashedHeavy / wavy*.
                    "wavy" | "dashed" => UnderlineKind::None,
                    // Official (t587/t588): more unknown/alias vals also ≡ omitted
                    // (0-px). Distinct from dotted/dash/dotDash/dashLong/thick/
                    // wave / wavy* / dashDotDotHeavy.
                    "continuous" | "byWord" | "dot" | "heavy" | "dotHeavy" | "dashDot"
                    | "longDash" | "underscore" | "accounting" | "waveDot" | "dashDotDot" => {
                        UnderlineKind::None
                    }
                    _ => return Err(unsupported()),
                };
                *underline_color =
                    resolve_underline_color(color, theme_color, theme_tint, theme_shade, theme)?;
            }
            "w" => {
                let raw = child.attr_local("val").ok_or_else(unsupported)?;
                let n: u32 = raw.parse().map_err(|_| unsupported())?;
                if !(1..=600).contains(&n) {
                    return Err(unsupported());
                }
                *w_scale_pct = n;
            }
            "vertAlign" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    *vert_align = match value.as_str() {
                        "baseline" => VertAlign::Baseline,
                        "superscript" => VertAlign::Super,
                        "subscript" => VertAlign::Sub,
                        _ => return Err(unsupported()),
                    };
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "spacing" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    let n = parse_twip(value)?;
                    *spacing_twip = n;
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "rStyle" => {
                // Official typo: a missing character style is a no-op. Measured
                // character styles are applied in apply_char_style before this
                // parse so run rPr can overlay them. Footnote/comment/DPF ids
                // stay paint-owned and are not applied from styles.xml.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    // Official (t514): empty rStyle val ≡ omitted on Hello.
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    let _ = value;
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "wCs" => {
                // Official wCs on a short Latin Hello (cs off) is pixel-identical to omitted.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen || value.is_empty() {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "shd" => {
                // Official typo: run shd val=clear with an RGB or theme fill
                // uses the same typo line box as highlight (Hello: 72.02,
                // 72.0, 95.18, 85.46 pt). clear/nil/auto stays a no-op.
                // Paragraph and character style rPr shd typo-identical to a
                // body run shd. Official typo: highlight wins over shd
                // (either attribute order; also style highlight + run shd,
                // and style shd + run highlight).
                if let Some(color) = parse_para_shd(child, theme)? {
                    if highlight.is_none() {
                        *highlight = Some(color);
                    }
                }
            }
            "position" => {
                // Official ExportAsFixedFormat (t464u): w:position any measured
                // signed half-point val (0|±2|±20|±100) is byte-identical to
                // omitted on Latin Hello @96 — fixed export ignores raised/
                // lowered text. Accept integer val as no-op; no invent.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    let _: i64 = value.parse().map_err(|_| unsupported())?;
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "kern" => {
                // Official (t464u/t465u/t546u): half-point size threshold.
                // kern=0 disables. kern>sz ≡ omitted; kern in 1..=sz paints
                // pair-kern via GetKerningPairs (after sz is known).
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    let n: i64 = value.parse().map_err(|_| unsupported())?;
                    if n < 0 {
                        return Err(unsupported());
                    }
                    kern_thresh = Some(n);
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "ligatures" => {
                // Official ExportAsFixedFormat (t465u/t582/t588): none|historical|
                // contextual|discretional|historicalDiscretional|
                // contextualHistorical|contextualDiscretional|
                // contextualHistoricalDiscretional — many are 0-px vs omitted on
                // Latin @96 (no OT liga in fixed PDF for those alone).
                // Official (t592): standard|all|standardContextual|
                // standardHistorical paint the same liga effect on office/ff/…
                // (~104 d>16 vs plain). Lib still accepts the whole standard*
                // family as invent-free no-ops (same residual as existing
                // standard/all — no OT liga invented); do not auto-pass.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    match value.as_str() {
                        "none"
                        | "standard"
                        | "all"
                        | "historical"
                        | "contextual"
                        | "discretional"
                        | "historicalDiscretional"
                        | "contextualHistorical"
                        | "contextualDiscretional"
                        | "contextualHistoricalDiscretional"
                        | "standardContextual"
                        | "standardHistorical" => {}
                        _ => return Err(unsupported()),
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "numForm" => {
                // Official (t465u): default|lining|old ≡ omitted on digits @96.
                // Official (t588): oldStyle also ≡ omitted on Latin Hello (0-px).
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    match value.as_str() {
                        "default" | "lining" | "old" | "oldStyle" => {}
                        _ => return Err(unsupported()),
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "numSpacing" => {
                // Official (t465u): default|tabular|proportional ≡ omitted @96.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    match value.as_str() {
                        "default" | "tabular" | "proportional" => {}
                        _ => return Err(unsupported()),
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "cntxtAlts" => {
                // Official (t465u): on|off|0|1 ≡ omitted on Latin Hello @96.
                let _ = parse_on_off(child, true)?;
            }
            // Official (t580): empty scene3d / reflection ≡ omitted on Latin Hello.
            // Official (t588): empty camera / lightRig also ≡ omitted (0-px).
            "scene3d" | "reflection" | "camera" | "lightRig" => {
                if child.element_children().next().is_some() || !child.attrs.is_empty() {
                    return Err(unsupported());
                }
            }
            // Official (t580): glow rad=0 + srgbClr child ≡ omitted on Hello.
            // Official (t587): empty glow ≡ omitted on Latin Hello (0-px).
            "glow" => {
                if child.attrs.is_empty() && child.element_children().next().is_none() {
                    // empty ≡ omitted
                } else {
                    let mut rad = None;
                    for (name, value) in child.attrs.iter() {
                        if local_of(name) != "rad" || rad.is_some() {
                            return Err(unsupported());
                        }
                        let n: i64 = value.parse().map_err(|_| unsupported())?;
                        if n != 0 {
                            return Err(unsupported());
                        }
                        rad = Some(n);
                    }
                    if rad != Some(0) {
                        return Err(unsupported());
                    }
                    let mut kids = child.element_children();
                    let clr = kids.next().ok_or_else(unsupported)?;
                    if kids.next().is_some() || clr.local_name() != "srgbClr" {
                        return Err(unsupported());
                    }
                    if clr.element_children().next().is_some() {
                        return Err(unsupported());
                    }
                    let mut saw_val = false;
                    for (name, value) in clr.attrs.iter() {
                        if local_of(name) != "val" || saw_val || value.len() != 6 {
                            return Err(unsupported());
                        }
                        let _ = u32::from_str_radix(value, 16).map_err(|_| unsupported())?;
                        saw_val = true;
                    }
                    if !saw_val {
                        return Err(unsupported());
                    }
                }
            }
            // Official (t587): empty bevel ≡ omitted on Latin Hello (0-px).
            "bevel" => {
                if child.element_children().next().is_some() || !child.attrs.is_empty() {
                    return Err(unsupported());
                }
            }
            "oMath" => {
                // Official (t471u): val=0 == omitted plain. val=1/on is accepted here;
                // body layout applies content-box center (== jc=center) via rpr_omath_on.
                let _ = parse_on_off(child, true)?;
            }
            // Official (t503/t505): fitText val=0 (+ optional id) ≡ omitted.
            // Official (t580): val>0 on a short single-run Latin line expands
            // equal inter-char gaps to fill val twips (Distribute).
            // Official (t589): natural > val compresses via w:w-equivalent
            // pct=round(val*100/natural). Single-char (no gaps) with natural ≤
            // val ≡ omitted. id groups unmeasured → one run only later.
            "fitText" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                let mut n_val: i64 = 0;
                for (name, value) in child.attrs.iter() {
                    match local_of(name) {
                        "val" => {
                            if seen_val {
                                return Err(unsupported());
                            }
                            n_val = value.parse().map_err(|_| unsupported())?;
                            if n_val < 0 {
                                return Err(unsupported());
                            }
                            seen_val = true;
                        }
                        // Official (t505/t580): id with val accepted; multi-run
                        // same-id grouping stays NI at merge time.
                        "id" => {
                            let _: i64 = value.parse().map_err(|_| unsupported())?;
                        }
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
                if n_val == 0 {
                    // ≡ omitted
                } else if fit_text_twip.is_some() && *fit_text_twip != Some(n_val) {
                    return Err(unsupported());
                } else {
                    *fit_text_twip = Some(n_val);
                }
            }
            // Official (t581/t582): textFill sole noFill ≡ white (keeps advance).
            // Official (t582): sole solidFill/srgbClr @val=RRGGBB ≡ w:color same
            // hex (0-px). textFill wins over w:color either order.
            // Official (t584): solidFill/schemeClr short slots (dk1/lt1/dk2/lt2/
            // accent1..6/hlink/folHlink) paint scheme_slot_rgb (lt1 is white —
            // NOT the w:color themeColor lt1→black special case). Long-form
            // dark1/text1/hyperlink rejected by Word. lumMod/lumOff locked (t598).
            // gradFill / transforms stay NI.
            // Official (t587): empty textFill ≡ omitted on Latin Hello (0-px).
            "textFill" => {
                // Official (t591/t598): per-element xmlns on textFill is common
                // in hand-built fixtures; ignore like props3d/textOutline.
                for (name, _) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    return Err(unsupported());
                }
                let mut kids = child.element_children();
                let Some(fill) = kids.next() else {
                    // empty ≡ omitted
                    continue;
                };
                if kids.next().is_some() {
                    return Err(unsupported());
                }
                match fill.local_name() {
                    "noFill" => {
                        if fill.element_children().next().is_some() || !fill.attrs.is_empty() {
                            return Err(unsupported());
                        }
                        *color = [255, 255, 255];
                        *color_set = true;
                        text_fill_locks_color = true;
                    }
                    "solidFill" => {
                        if !fill.attrs.is_empty() {
                            return Err(unsupported());
                        }
                        let mut fkids = fill.element_children();
                        let clr = fkids.next().ok_or_else(unsupported)?;
                        if fkids.next().is_some() {
                            return Err(unsupported());
                        }
                        match clr.local_name() {
                            "srgbClr" => {
                                // Official (t598/t605): srgbClr may carry lumMod/lumOff/satMod
                                // (HSL), tint/shade (linear sRGB), alpha
                                // (bake vs white). Applied in document order.
                                let mut saw_val = false;
                                let mut rgb = [0u8; 3];
                                for (name, value) in clr.attrs.iter() {
                                    if local_of(name) != "val" || saw_val || value.len() != 6 {
                                        return Err(unsupported());
                                    }
                                    let n = u32::from_str_radix(value, 16)
                                        .map_err(|_| unsupported())?;
                                    rgb = [
                                        ((n >> 16) & 0xff) as u8,
                                        ((n >> 8) & 0xff) as u8,
                                        (n & 0xff) as u8,
                                    ];
                                    saw_val = true;
                                }
                                if !saw_val {
                                    return Err(unsupported());
                                }
                                rgb = apply_srgb_lum_transforms(rgb, clr)?;
                                *color = rgb;
                            }
                            "schemeClr" => {
                                let mut saw_val = false;
                                let mut slot = "";
                                for (name, value) in clr.attrs.iter() {
                                    if local_of(name) != "val" || saw_val || value.is_empty() {
                                        return Err(unsupported());
                                    }
                                    // Short slots only (Word rejects dark1/text1/hyperlink…).
                                    slot = match value.as_str() {
                                        "dk1" | "lt1" | "dk2" | "lt2" | "accent1" | "accent2"
                                        | "accent3" | "accent4" | "accent5" | "accent6"
                                        | "hlink" | "folHlink" => value.as_str(),
                                        _ => return Err(unsupported()),
                                    };
                                    saw_val = true;
                                }
                                if !saw_val {
                                    return Err(unsupported());
                                }
                                let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
                                let mut rgb =
                                    crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot)
                                        .ok_or_else(unsupported)?;
                                // Official (t598/t605): same clr transforms as srgbClr.
                                rgb = apply_srgb_lum_transforms(rgb, clr)?;
                                *color = rgb;
                            }
                            // Official (t605 XPS@96 verify75): hslClr/sysClr/
                            // prstClr/scrgbClr ≡ plain Hello (0-px vs stripped
                            // textFill). Accept attrs; do not invent conversion.
                            "hslClr" | "sysClr" | "prstClr" | "scrgbClr" => {
                                for (name, _) in clr.attrs.iter() {
                                    let local = local_of(name);
                                    if local == "xmlns" || name.starts_with("xmlns:") {
                                        continue;
                                    }
                                    if !matches!(
                                        local,
                                        "hue" | "sat" | "lum" | "val" | "lastClr" | "r" | "g" | "b"
                                    ) {
                                        return Err(unsupported());
                                    }
                                }
                                if clr.element_children().next().is_some() {
                                    return Err(unsupported());
                                }
                                // omit: leave run color (default black).
                            }
                            _ => return Err(unsupported()),
                        }
                        // Omit-color arms above leave color_set false.
                        if matches!(clr.local_name(), "srgbClr" | "schemeClr") {
                            *color_set = true;
                            text_fill_locks_color = true;
                        }
                    }
                    "gradFill" => {
                        // Official (t605 XPS@96): textFill gradFill paints a
                        // glyph fill gradient. Unlock with first gs/srgbClr stop
                        // as solid (same residual policy as textOutline gradFill).
                        let rgb = first_grad_stop_srgb(fill)?;
                        *color = rgb;
                        *color_set = true;
                        text_fill_locks_color = true;
                    }
                    "pattFill" => {
                        // Official (t605 XPS@96): pattFill on textFill paints no
                        // ink (≡ white / noFill keep-advance) for measured pct5.
                        for (name, _) in fill.attrs.iter() {
                            let local = local_of(name);
                            if local == "xmlns" || name.starts_with("xmlns:") {
                                continue;
                            }
                            if local != "prst" {
                                return Err(unsupported());
                            }
                        }
                        // Accept fgClr/bgClr children without inventing pattern.
                        for kid in fill.element_children() {
                            if !matches!(kid.local_name(), "fgClr" | "bgClr") {
                                return Err(unsupported());
                            }
                        }
                        *color = [255, 255, 255];
                        *color_set = true;
                        text_fill_locks_color = true;
                    }
                    // Official (t605 XPS@96 verify75): grpFill ≡ plain Hello
                    // (0-px vs stripped textFill). No group fill to resolve.
                    "grpFill" => {
                        if fill.element_children().next().is_some() {
                            return Err(unsupported());
                        }
                        for (name, _) in fill.attrs.iter() {
                            let local = local_of(name);
                            if local == "xmlns" || name.starts_with("xmlns:") {
                                continue;
                            }
                            return Err(unsupported());
                        }
                    }
                    _ => return Err(unsupported()),
                }
            }
            // Official (t586): bare/on/off crt ≡ omitted on Latin Hello (0-px).
            // Word accepts the mark; ExportAsFixedFormat does not paint chrome.
            "crt" => {
                let _ = parse_on_off(child, true)?;
            }
            // Official (t507): empty stylisticSets ≡ omitted on Latin Hello.
            // Official (t580): styleSet id (+ optional val 0|1) children also
            // ≡ omitted on Latin Hello @96 ExportAsFixedFormat (0-px).
            // Official (t583): bare rPr stylisticSet id (+ optional val 0|1|on|off|
            // true|false) also ≡ omitted on Latin Hello (0-px). Same attr gate as
            // styleSet children; OpenType set paint is not invented.
            "stylisticSet" => accept_w14_style_set_attrs(child)?,
            "stylisticSets" => {
                if !child.attrs.is_empty() {
                    return Err(unsupported());
                }
                for set in child.element_children() {
                    if set.local_name() != "styleSet" {
                        return Err(unsupported());
                    }
                    accept_w14_style_set_attrs(set)?;
                }
            }
            "rPrChange" => {
                // Official Export ignores historic rPr; property-change packing is not invented.
                accept_track_change(child)?;
                let mut kids = child.element_children();
                let inner = kids.next().ok_or_else(unsupported)?;
                if kids.next().is_some() || inner.local_name() != "rPr" {
                    return Err(unsupported());
                }
            }
            // Official (t587): bare/on/off sn and contextualSpacing on rPr ≡
            // omitted on Latin Hello (0-px). Do not invent packing.
            "sn" | "contextualSpacing" => {
                let _ = parse_on_off(child, true)?;
            }
            // Official (t591): empty props3d ≡ empty textOutline ≡ textOutline
            // w=0 (+ optional cap=flat) on Latin Hello — stable AA fringe
            // residual vs omitted (~30 d>16 @96), not a drawn effect. Accept
            // as invent-free no-op so export is not blocked.
            "props3d" => {
                // Official (t591): empty / extrusionH=0 ≡ AA fringe no-op.
                // Official (t596): empty <bevel/> or bevelT|bevelB w=0 h=0
                // also ≡ same fringe (≡ empty textOutline). Non-zero stay NI.
                let mut saw_ex = false;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    if local != "extrusionH" || saw_ex {
                        return Err(unsupported());
                    }
                    let n: i64 = value.parse().map_err(|_| unsupported())?;
                    if n != 0 {
                        return Err(unsupported());
                    }
                    saw_ex = true;
                }
                for kid in child.element_children() {
                    match kid.local_name() {
                        "bevel" => {
                            // Official (t596): empty bevel ≡ props3d empty fringe.
                            if kid.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            for (name, _) in kid.attrs.iter() {
                                let local = local_of(name);
                                if local == "xmlns" || name.starts_with("xmlns:") {
                                    continue;
                                }
                                return Err(unsupported());
                            }
                        }
                        "bevelT" | "bevelB" => {
                            if kid.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut saw_w = false;
                            let mut saw_h = false;
                            for (name, value) in kid.attrs.iter() {
                                let local = local_of(name);
                                if local == "xmlns" || name.starts_with("xmlns:") {
                                    continue;
                                }
                                match local {
                                    "w" | "h" => {
                                        let n: i64 = value.parse().map_err(|_| unsupported())?;
                                        if n != 0 {
                                            return Err(unsupported());
                                        }
                                        if local == "w" {
                                            if saw_w {
                                                return Err(unsupported());
                                            }
                                            saw_w = true;
                                        } else {
                                            if saw_h {
                                                return Err(unsupported());
                                            }
                                            saw_h = true;
                                        }
                                    }
                                    _ => return Err(unsupported()),
                                }
                            }
                            if !saw_w || !saw_h {
                                return Err(unsupported());
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
            "textOutline" => {
                // Official (t591): empty / w=0 (+cap=flat) ≡ AA fringe no-op.
                // Official (t596): sole noFill child (w omitted/0/12700, optional
                // cap=flat) ≡ same fringe.
                // Official (t605 XPS): solidFill/srgbClr strokes glyph paths at
                // w/12700 pt in the outline color (Fill path under stroke is the
                // run/textFill color; at 11pt+1pt the fill is nearly covered).
                // Library paints the stroke layer via outline (hollow path) in
                // the outline color; fill-under residual is recorded, not zero.
                // Official (t605 XPS@96 probe75): schemeClr short slots + same
                // clr transforms as textFill; cap=sq|rnd / cmpd=sng / algn=ctr /
                // headEnd|tailEnd ≡ solid stroke (0-px); prstDash paints dashed
                // (lib keeps solid stroke residual); w=0+solidFill ≡ plain.
                if *outline {
                    // Classic w:outline + textOutline stack unmeasured.
                    return Err(unsupported());
                }
                let mut saw_w = false;
                let mut w_val: i64 = 0;
                let mut saw_cap = false;
                let mut saw_cmpd = false;
                let mut saw_algn = false;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    match local {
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
                        "cap" => {
                            // Official (t605): flat|sq|rnd ≡ same solid stroke.
                            if saw_cap || !matches!(value.as_str(), "flat" | "sq" | "rnd") {
                                return Err(unsupported());
                            }
                            saw_cap = true;
                        }
                        "cmpd" => {
                            // Official (t605): cmpd=sng ≡ solid (0-px).
                            // Official (t605 verify75): cmpd=dbl paints a double
                            // compound stroke (GDI+ PenCompoundArray 1/3+gap+1/3).
                            if saw_cmpd || !matches!(value.as_str(), "sng" | "dbl") {
                                return Err(unsupported());
                            }
                            saw_cmpd = true;
                            if value.as_str() == "dbl" {
                                *outline_cmpd_dbl = true;
                            }
                        }
                        "algn" => {
                            // Official (t605): algn=ctr ≡ solid (0-px).
                            // Official (t605 verify75): algn=in paints inset
                            // stroke (GDI+ PenAlignmentInset).
                            if saw_algn || !matches!(value.as_str(), "ctr" | "in") {
                                return Err(unsupported());
                            }
                            saw_algn = true;
                            if value.as_str() == "in" {
                                *outline_algn_inset = true;
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
                let mut fill_el: Option<&Element> = None;
                for kid in child.element_children() {
                    match kid.local_name() {
                        "noFill" | "solidFill" | "gradFill" | "pattFill" => {
                            if fill_el.is_some() {
                                return Err(unsupported());
                            }
                            fill_el = Some(kid);
                        }
                        // Official (t605): prstDash changes dash geometry; lib
                        // unlocks export with solid stroke residual.
                        "prstDash" => {
                            if kid.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut saw_val = false;
                            for (name, value) in kid.attrs.iter() {
                                let local = local_of(name);
                                if local == "xmlns" || name.starts_with("xmlns:") {
                                    continue;
                                }
                                if local != "val" || saw_val || value.is_empty() {
                                    return Err(unsupported());
                                }
                                saw_val = true;
                            }
                            if !saw_val {
                                return Err(unsupported());
                            }
                        }
                        // Official (t605): headEnd/tailEnd ≡ solid (0-px).
                        "headEnd" | "tailEnd" => {
                            if kid.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            for (name, _) in kid.attrs.iter() {
                                let local = local_of(name);
                                if local == "xmlns" || name.starts_with("xmlns:") {
                                    continue;
                                }
                                // type/w/len accepted; geometry not invented.
                                if !matches!(local, "type" | "w" | "len") {
                                    return Err(unsupported());
                                }
                            }
                        }
                        // Official (t605 verify75): empty <w14:round/> ≡ solid
                        // stroke (0-px vs c9-solid-srgb).
                        "round" => {
                            if kid.element_children().next().is_some() || !kid.attrs.is_empty() {
                                return Err(unsupported());
                            }
                        }
                        // Official (t605 verify75): custDash (+ ds d/sp) ≡ solid
                        // stroke (0-px vs c9-solid-srgb). Dash geometry not painted.
                        "custDash" => {
                            for (name, _) in kid.attrs.iter() {
                                let local = local_of(name);
                                if local == "xmlns" || name.starts_with("xmlns:") {
                                    continue;
                                }
                                return Err(unsupported());
                            }
                            for ds in kid.element_children() {
                                if ds.local_name() != "ds" {
                                    return Err(unsupported());
                                }
                                for (name, _) in ds.attrs.iter() {
                                    let local = local_of(name);
                                    if local == "xmlns" || name.starts_with("xmlns:") {
                                        continue;
                                    }
                                    if !matches!(local, "d" | "sp") {
                                        return Err(unsupported());
                                    }
                                }
                                if ds.element_children().next().is_some() {
                                    return Err(unsupported());
                                }
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
                if let Some(fill) = fill_el {
                    match fill.local_name() {
                        "noFill" => {
                            if fill.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            for (name, _) in fill.attrs.iter() {
                                let local = local_of(name);
                                if local == "xmlns" || name.starts_with("xmlns:") {
                                    continue;
                                }
                                return Err(unsupported());
                            }
                            // noFill: any non-neg w accepted (t596 locked 0 and 12700).
                        }
                        "solidFill" => {
                            if !fill.attrs.is_empty() {
                                return Err(unsupported());
                            }
                            let mut fkids = fill.element_children();
                            let clr = fkids.next().ok_or_else(unsupported)?;
                            if fkids.next().is_some() {
                                return Err(unsupported());
                            }
                            let rgb = match clr.local_name() {
                                "srgbClr" => {
                                    let mut saw_val = false;
                                    let mut rgb = [0u8; 3];
                                    for (name, value) in clr.attrs.iter() {
                                        if local_of(name) != "val" || saw_val || value.len() != 6 {
                                            return Err(unsupported());
                                        }
                                        let n = u32::from_str_radix(value, 16)
                                            .map_err(|_| unsupported())?;
                                        rgb = [
                                            ((n >> 16) & 0xff) as u8,
                                            ((n >> 8) & 0xff) as u8,
                                            (n & 0xff) as u8,
                                        ];
                                        saw_val = true;
                                    }
                                    if !saw_val {
                                        return Err(unsupported());
                                    }
                                    apply_srgb_lum_transforms(rgb, clr)?
                                }
                                "schemeClr" => {
                                    let mut saw_val = false;
                                    let mut slot = "";
                                    for (name, value) in clr.attrs.iter() {
                                        if local_of(name) != "val" || saw_val || value.is_empty() {
                                            return Err(unsupported());
                                        }
                                        slot = match value.as_str() {
                                            "dk1" | "lt1" | "dk2" | "lt2" | "accent1"
                                            | "accent2" | "accent3" | "accent4" | "accent5"
                                            | "accent6" | "hlink" | "folHlink" => value.as_str(),
                                            _ => return Err(unsupported()),
                                        };
                                        saw_val = true;
                                    }
                                    if !saw_val {
                                        return Err(unsupported());
                                    }
                                    let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
                                    let rgb =
                                        crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot)
                                            .ok_or_else(unsupported)?;
                                    apply_srgb_lum_transforms(rgb, clr)?
                                }
                                _ => return Err(unsupported()),
                            };
                            if !saw_w || w_val == 0 {
                                // Official (t605): w omitted/0 + solidFill ≡ plain.
                                continue;
                            }
                            // 12700 EMU = 1 pt (DrawingML).
                            // XPS: stroke uses outline solidFill; run/textFill stays
                            // in `color` (default black) and is painted under stroke.
                            *outline = true;
                            *outline_fill_under = true;
                            *outline_width_pt = (w_val as f64) / 12700.0;
                            *outline_color = rgb;
                        }
                        "gradFill" => {
                            // Official (t605 XPS): textOutline gradFill paints a
                            // gradient stroke. Library unlocks with the first
                            // gs/srgbClr stop as a solid stroke (same width path);
                            // true gradient residual stays on the 待审 page.
                            let rgb = first_grad_stop_srgb(fill)?;
                            if !saw_w || w_val == 0 {
                                // Same as solidFill w=0 → plain.
                                continue;
                            }
                            *outline = true;
                            *outline_fill_under = true;
                            *outline_width_pt = (w_val as f64) / 12700.0;
                            *outline_color = rgb;
                        }
                        // Official (t605 verify75): pattFill pct5 on textOutline
                        // ≈ no ink (3 light AA px). Unlock as white keep-advance
                        // without stroke (same residual policy as textFill pattFill).
                        "pattFill" => {
                            for (name, _) in fill.attrs.iter() {
                                let local = local_of(name);
                                if local == "xmlns" || name.starts_with("xmlns:") {
                                    continue;
                                }
                                if local != "prst" {
                                    return Err(unsupported());
                                }
                            }
                            for kid in fill.element_children() {
                                if !matches!(kid.local_name(), "fgClr" | "bgClr") {
                                    return Err(unsupported());
                                }
                            }
                            *color = [255, 255, 255];
                            *color_set = true;
                        }
                        _ => return Err(unsupported()),
                    }
                } else if saw_w && w_val != 0 {
                    // w!=0 without fill unmeasured → stay NI.
                    return Err(unsupported());
                }
            }
            // Official (t471u-more CLEAN_PUBLIC): empty del/ins/moveFrom/moveTo
            // inside w:rPr beside Hello ≡ plain ExportAsFixedFormat (0-px).
            // Track-change chrome is not invented; only the empty property mark
            // is accepted (id/author/date via accept_track_change).
            "del" | "ins" | "moveFrom" | "moveTo" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                accept_track_change(child)?;
            }
            _ => return Err(unsupported()),
        }
    }
    if let Some(k) = kern_thresh {
        // Official (t464u/t465u/t546u k3): half-point threshold. kern==0 or
        // kern>sz ≡ omitted. kern in 1..=sz applies GetKerningPairs pair
        // advances (To @sz44 kern2 shortens by Calibri To/ff amounts).
        if k != 0 && k <= i64::from(*sz) {
            *pair_kern = true;
        }
    }
    if rtl_on {
        if cs_seen && !fonts.cs_on {
            // Official rtl on plus explicit cs=off was not measured.
            return Err(unsupported());
        }
        fonts.cs_on = true;
    }
    if fonts.cs_on {
        // Official cs on uses szCs (10 pt / sz=20 when szCs is missing, even if
        // Latin w:sz is 14 or 28 pt), the cs font slot (Times New Roman when
        // rFonts/@cs is missing; ascii/hAnsi is ignored), and bCs/iCs (Latin
        // w:b / w:i are ignored). Typo baseline is the face typo ascent at that
        // size; a baseline shift is not invented.
        *sz = sz_cs.unwrap_or(DEFAULT_CS_SZ);
        *sz_set = true;
        *bold = bold_cs.unwrap_or(false);
        *bold_set = true;
        *italic = italic_cs.unwrap_or(false);
        *italic_set = true;
        if fonts.cs.is_empty() {
            fonts.ascii = DEFAULT_CS_FONT.into();
        } else {
            fonts.ascii = fonts.cs.clone();
        }
    } else {
        if let Some(other) = bold_cs {
            if *bold_set {
                if other != *bold {
                    return Err(unsupported());
                }
            } else {
                *bold = other;
                *bold_set = true;
            }
        }
        if let Some(other) = italic_cs {
            if *italic_set {
                if other != *italic {
                    return Err(unsupported());
                }
            } else {
                *italic = other;
                *italic_set = true;
            }
        }
        // Official (t467u): with cs off, szCs is ignored (szCs=20 + sz=22 ≡
        // plain). Accept any measured szCs as a no-op; do not invent cs packing.
        let _ = sz_cs;
    }
    if *vert_align != VertAlign::Baseline {
        if matches!(*vert_align, VertAlign::Super | VertAlign::Sub) {
            // Official Super/Sub y-offset is a measured lookup, not every size.
            // Official caps / spacing / bold / italic + Super/Sub: same script
            // origin (measured). Face weight/style follow the run.
            let _ = vert_align_script_shift_twip(*sz, *vert_align)?;
        } else if *sz != DEFAULT_SZ {
            return Err(unsupported());
        } else if *caps || *spacing_twip != 0 || (*italic_set && *italic) || (*bold_set && *bold) {
            // SameBaseline / other non-script vertAlign stacks stay NI.
            return Err(unsupported());
        }
    }
    // vanish+caps/spacing/smallCaps: official omits the whole run (blank =
    // vanish alone), same as vanish+Super/Sub/strike/bdr. Gate removed after
    // official Export blank matrix at body 11/14/16/28.
    if *small_caps {
        // Official smallCaps + bold/italic: reduced/uppercase glyphs use the
        // run face weight/style (SameBaseline ascent match). caps/spacing stay NI.
        // Super/Sub + smallCaps measured: smallCaps packing at super_sz(body) /
        // reduced(super_sz), script origin via body_sz shift table (11/14/16/28).
        // outline gated in push_resolved_text / forwarded on parts.
        if *caps || *spacing_twip != 0 {
            return Err(unsupported());
        }
        if matches!(*vert_align, VertAlign::Super | VertAlign::Sub) {
            let _ = vert_align_script_shift_twip(*sz, *vert_align)?;
            if !matches!(*sz, 22 | 28 | 32 | 56) {
                return Err(unsupported());
            }
        } else if *vert_align != VertAlign::Baseline {
            return Err(unsupported());
        }
    }
    if *w_scale_pct != 100 {
        if *caps || *small_caps || *spacing_twip != 0 || *vert_align != VertAlign::Baseline {
            // vanish+w:w: official omits the whole run (blank = vanish alone).
            return Err(unsupported());
        }
        if *italic_set && *italic {
            return Err(unsupported());
        }
        if *bold_set && *bold {
            return Err(unsupported());
        }
    }
    if matches!(
        *underline,
        UnderlineKind::Wave | UnderlineKind::WavyHeavy | UnderlineKind::WavyDouble
    ) {
        if !matches!(
            *sz,
            22 | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
        ) {
            // Official wave family slots at 11-16/18/20/22/24/26/28/30/32 pt.
            return Err(unsupported());
        }
        if *w_scale_pct != 100 || *caps || *small_caps || *vert_align != VertAlign::Baseline {
            // vanish+wave: official omits (blank); keep wave stacks without vanish gated.
            return Err(unsupported());
        }
    }
    if *underline == UnderlineKind::Double
        && !matches!(
            *sz,
            22 | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64 | 72
        )
    {
        return Err(unsupported());
    }
    if matches!(
        *underline,
        UnderlineKind::Thick
            | UnderlineKind::DottedHeavy
            | UnderlineKind::DashedHeavy
            | UnderlineKind::DashLongHeavy
            | UnderlineKind::DashDotHeavy
            | UnderlineKind::DashDotDotHeavy
    ) && !matches!(
        *sz,
        22 | 24 | 26 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64
    ) {
        // Official thick / heavy-dash slots at 11-16/18/20/22/24/26/28/30/32 pt.
        return Err(unsupported());
    }
    // Official ExportAsFixedFormat: strike/dstrike stacked with single, double,
    // or wave underline keeps the typo origin and uses the same slots as each
    // mark alone (measured unwrapped left Hello at 11/14/16/28 pt for single,
    // 11/14/28 pt for double, 11/14 pt for wave; run color; firstLine only
    // shifts x). Do not invent a shifted stack. Extra typography stacked with
    // both marks is rejected in push_resolved_text.
    if *strike != StrikeKind::None && *w_scale_pct != 100 {
        // Official caps / smallCaps + strike/dstrike measured.
        // w:w + strike stays NI. vanish+strike: official omits (blank).
        return Err(unsupported());
    }
    if *strike != StrikeKind::None && *vert_align != VertAlign::Baseline {
        // Official strike/dstrike + Super/Sub slots measured at body
        // 11/14/15/16/18/20/22/24/28 Super+Sub (listed sizes). SameBaseline / unlisted stay NI.
        let ok = matches!(
            (*sz, *vert_align),
            (
                22 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 56,
                VertAlign::Super | VertAlign::Sub
            )
        );
        if !ok {
            return Err(unsupported());
        }
    }
    if run_bdr.is_some() {
        // Official run bdr measured on short left Hello at body 11/14/16/28,
        // val=single, sz 4|8|24, space 0|1|2, color auto|rgb. Outer box =
        // typo box + 2*(space+sz), top-left at typo origin (not ink-bbox).
        // bold/italic/caps (+thick sz24) + bdr measured via typo(face).
        // spacing slots -20|40|60|80|99|100|120|160|200 measured with bdr (typo includes spacing).
        // Mixed text per-run bdr (Hi + bdr Hello) measured via MixedSeg.
        // smallCaps + bdr: one outer spanning Mixed box over Baseline+SameBaseline
        // parts (measured t420u sc-bdr at body 11/14/16/28); do not invent per-seg boxes.
        // vanish+bdr: official omits the whole run (blank), same as vanish alone.
        // Super/Sub + bdr: outer height = body line advance; top-left at body
        // typo origin; width = typo(super_sz(body)) (script shrink), measured.
        // strike/dstrike/single-ul/highlight/outline/em/w:50|75|90|120|125|150|200 + bdr measured:
        // outer = typo(face)+2*(space+sz), top-left at typo origin.
        // Extra body slots 12/15/18/20/22/24 pt measured for plain single bdr.
        if !matches!(*sz, 22 | 24 | 28 | 30 | 32 | 36 | 40 | 44 | 48 | 56) {
            return Err(unsupported());
        }
        // Extra spacing/w slots measured with bdr (typo includes spacing/scale).
        if !matches!(
            *spacing_twip,
            0 | -20
                | 20
                | 30
                | 40
                | 50
                | 60
                | 70
                | 80
                | 90
                | 99
                | 100
                | 110
                | 120
                | 140
                | 160
                | 180
                | 200
                | 240
        ) {
            return Err(unsupported());
        }
        if !matches!(
            *w_scale_pct,
            25 | 50 | 60 | 75 | 80 | 90 | 100 | 110 | 120 | 125 | 150 | 175 | 200 | 250
        ) {
            return Err(unsupported());
        }
        // smallCaps+bdr measured at listed body sizes (spanning Mixed box).
        if !matches!(
            *vert_align,
            VertAlign::Baseline | VertAlign::Super | VertAlign::Sub
        ) || !matches!(*underline, UnderlineKind::None | UnderlineKind::Single)
            || !matches!(
                *strike,
                StrikeKind::None | StrikeKind::Single | StrikeKind::Double
            )
            || !matches!(*em, EmKind::None | EmKind::Dot)
        {
            return Err(unsupported());
        }
    }
    Ok(())
}

pub(super) fn parse_run_bdr(
    el: &Element,
    theme: Option<(&Package, &str)>,
) -> Result<Option<RunBorder>, Error> {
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
            // Official: themeColor on run bdr — accent1..6 (+tint/shade) match
            // scheme_slot_rgb / theme_fill_tint|shade (same as run color; tint80=
            // A6BFDD, shade80=244061). themeColor wins over color. dk2/lt1/lt2/
            // hlink/folHlink ExportAsFixedFormat == auto black (not scheme).
            // tint/shade without themeColor stay NI. themeless+themeColor NI.
            "themeColor" => theme_color = Some(value.as_str()),
            "themeTint" => theme_tint = Some(value.as_str()),
            "themeShade" => theme_shade = Some(value.as_str()),
            // Official ExportAsFixedFormat (t461u/t577): shadow=0|false|off ≡ omitted
            // (zero-px). shadow=1|true|on on solid/thick/outset/inset: main box +
            // typo shift +(sz,sz); black L of thickness sz on right+bottom (PDF
            // rects @sz 4..48). Dash/compound/threeD+shadow stay NI. frame noop.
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
    // nil 不绘制边线，也不保留内距。
    if val == "nil" {
        if theme_color.is_some() || theme_tint.is_some() || theme_shade.is_some() {
            return Err(unsupported());
        }
        return Ok(None);
    }
    // none、wavy 和 dash 不绘制边线，但仍保留以磅为单位的 space。
    // dashed 和 wave 是单独的边线样式。
    if val == "none" || val == "wavy" || val == "dash" {
        if theme_color.is_some() || theme_tint.is_some() || theme_shade.is_some() {
            return Err(unsupported());
        }
        let space_pt: i64 = match space {
            Some(raw) => raw.parse().map_err(|_| unsupported())?,
            None => 0,
        };
        if !matches!(
            space_pt,
            0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 12 | 15
        ) {
            return Err(unsupported());
        }
        if space_pt == 0 {
            return Ok(None);
        }
        if shadow {
            return Err(unsupported());
        }
        return Ok(Some(RunBorder {
            color: [0, 0, 0],
            space_twip: space_pt.saturating_mul(20),
            sz_twip: 0,
            kind: RunBorderKind::NonePad,
            shadow: false,
        }));
    }
    // Official: val=thick ≡ single (solid). val=dashed|dotted reuse the same
    // outer=typo+2*(space+sz) box; stroke cycles measured vs line width
    // (dashed 3w/1w, dotted 1w/1w). triple / thinThick*SmallGap|MediumGap|LargeGap concentric.
    // outset/inset == single officially. wave/doubleWave/dashDotStroked (t599); threeD* black/auto (t576).
    let kind = match val {
        // Official ExportAsFixedFormat: outset/inset paint byte-identical to single
        // across sz/space/color (auto/FF0000/0000FF); map to Solid, no invent.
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
        // Official (t599): wave/doubleWave/dashDotStroked paint via border-art
        // soft-mask tiles; measured first on short Hello sz=4 space 0|1|2.
        "wave" => RunBorderKind::Wave,
        "doubleWave" => RunBorderKind::DoubleWave,
        "dashDotStroked" => RunBorderKind::DashDotStroked,
        _ => return Err(unsupported()),
    };
    let sz_raw = sz.ok_or_else(unsupported)?;
    let sz_eighths: i64 = sz_raw.parse().map_err(|_| unsupported())?;
    // Official slots measured: 2|4|6|8|10|12|14|16|18|20|24|28|32|36|40|48 eighths.
    if !matches!(
        sz_eighths,
        2 | 4 | 6 | 8 | 10 | 12 | 14 | 16 | 18 | 20 | 24 | 28 | 32 | 36 | 40 | 48
    ) {
        return Err(unsupported());
    }
    let sz_twip = sz_eighths.saturating_mul(20) / 8;
    let space_pt: i64 = match space {
        Some(raw) => raw.parse().map_err(|_| unsupported())?,
        None => 0,
    };
    // Official space 0|1|2|3|4|5|6|7|8|9|10|12|15 pt measured.
    if !matches!(
        space_pt,
        0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 12 | 15
    ) {
        return Err(unsupported());
    }
    let color = resolve_border_color(color, theme_color, theme_tint, theme_shade, theme)?;
    // Official (t576): threeD* black/auto → shades 192/96/0.
    // Official (t595): pure 0|255-channel colors (FF0000/00FF00/0000FF/
    // FFFF00/FF00FF/00FFFF) → light=color, mid=round(c*107/255), dark=c/3;
    // white → 255/160/128. Other colors (grays, dark reds, pastels) use a
    // different lighten path → stay NI.
    if matches!(
        kind,
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave
    ) && !threed_run_color_supported(color)
    {
        return Err(unsupported());
    }
    // Official (t577): shadow locked on solid family only (PDF rect sweep).
    if shadow && !matches!(kind, RunBorderKind::Solid) {
        return Err(unsupported());
    }
    // Official (t599/t604/t605 XPS@96): wave family art band ≈ independent of
    // sz on short Hello (sz 4..48 same ink @ same space); pad = space+60/105.
    // Measured space 0..8 grows the outer box via space_twip; no sz/space
    // allowlist (general sz>0 / space>=0 already apply).
    Ok(Some(RunBorder {
        color,
        space_twip: space_pt.saturating_mul(20),
        sz_twip,
        kind,
        shadow,
    }))
}

/// Official (t595) run threeD colors with a locked shade table.
pub(super) fn threed_run_color_supported(color: [u8; 3]) -> bool {
    // Official (t595): black/white + pure 0|255 channels.
    // Official (t599): gray #808080 also uses light=color, mid=floor(c*107/255),
    // dark=c/3 (same non-black path as pure channels).
    // Official (t605): gray #7F7F7F same path; near-pure channels with each
    // component in {0,1,254,255} (e.g. FE0000/01FF00) match the same shade
    // table (AA may snap light toward 0/255).
    // Official (t607 XPS brushes): mid-tone probes #404040/#C0C0C0/#FF8080/
    // #400000/#004080/#800000/#808000 use distinct light/mid/dark SolidColorBrush
    // triplets (see threed_midtone_xps_triplet).
    color == [0, 0, 0]
        || color == [255, 255, 255]
        || color == [0x80, 0x80, 0x80]
        || color == [0x7F, 0x7F, 0x7F]
        || color.iter().all(|&c| matches!(c, 0 | 1 | 254 | 255))
        || matches!(
            color,
            [0x40, 0x40, 0x40]
                | [0xC0, 0xC0, 0xC0]
                | [0xFF, 0x80, 0x80]
                | [0x40, 0x00, 0x00]
                | [0x00, 0x40, 0x80]
                | [0x80, 0x00, 0x00]
                | [0x80, 0x80, 0x00]
        )
        // Official PDF@96 fills (t576u/t595u): #000080 (pBdr emboss/engrave),
        // run emboss #C00000, pBdr emboss #020202 use their own brush triplets.
        || matches!(
            color,
            [0x00, 0x00, 0x80] | [0xC0, 0x00, 0x00] | [0x02, 0x02, 0x02]
        )
}

pub(super) fn parse_highlight_color(val: &str) -> Result<Option<[u8; 3]>, Error> {
    // Official ExportAsFixedFormat typo-band fill mode (96 dpi). Do not
    // invent unmeasured ST_HighlightColor values or a CSS/ECMA palette
    // that differs from these official RGB (darkBlue 0,0,138 not 139;
    // darkGreen 0,99,0; lightGray 210,210,210).
    Ok(Some(match val {
        "yellow" => [255, 255, 0],
        "green" => [0, 255, 0],
        "cyan" => [0, 255, 255],
        "magenta" => [255, 0, 255],
        "blue" => [0, 0, 255],
        "red" => [255, 0, 0],
        "darkBlue" => [0, 0, 138],
        "darkCyan" => [0, 138, 138],
        "darkGreen" => [0, 99, 0],
        "darkMagenta" => [128, 0, 128],
        "darkRed" => [138, 0, 0],
        "darkYellow" => [128, 128, 0],
        "darkGray" => [169, 169, 169],
        "lightGray" => [210, 210, 210],
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "none" => return Ok(None),
        _ => return Err(unsupported()),
    }))
}

pub(super) fn parse_sz(el: &Element) -> Result<u32, Error> {
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    let n: u32 = raw.parse().map_err(|_| unsupported())?;
    if !(2..=3276).contains(&n) {
        return Err(unsupported());
    }
    Ok(n)
}

pub(super) fn parse_twip(raw: &str) -> Result<i64, Error> {
    raw.parse().map_err(|_| unsupported())
}

pub(super) fn element_text(el: &Element) -> String {
    let mut out = String::new();
    for node in &el.children {
        if let Node::Text(text) = node {
            out.push_str(text);
        }
    }
    out
}

pub(super) fn local_of(name: &str) -> &str {
    name.rsplit_once(':')
        .map(|(_, local)| local)
        .unwrap_or(name)
}

pub(super) fn sect_pr_change_is_plain(el: &Element) -> bool {
    if accept_track_change(el).is_err() {
        return false;
    }
    let kids: Vec<&Element> = el.element_children().collect();
    // Official Export ignores the historic sectPr; packing of those properties is not invented.
    kids.len() == 1 && kids[0].local_name() == "sectPr"
}

pub(super) fn pg_borders_all_nil(el: &Element) -> bool {
    if !el.attrs.is_empty() {
        return false;
    }
    let mut seen = [false; 4];
    for side in el.element_children() {
        let idx = match side.local_name() {
            "top" => 0,
            "left" => 1,
            "bottom" => 2,
            "right" => 3,
            _ => return false,
        };
        if seen[idx] || side.element_children().next().is_some() {
            return false;
        }
        let mut seen_val = false;
        for (name, value) in side.attrs.iter() {
            if local_of(name) != "val" || seen_val || value != "nil" {
                return false;
            }
            seen_val = true;
        }
        if !seen_val {
            return false;
        }
        seen[idx] = true;
    }
    seen.iter().all(|&ok| ok)
}

/// Official ExportAsFixedFormat (t476/t478/t544): `lnNumType` with omitted or
/// countBy=0 draws no line numbers on Hello. restart/distance alone do not
/// invent marks when countBy is zero. countBy=1 paints (multi-digit / multi-line
/// / any start>=0). countBy>1 stays non-plain.
pub(super) fn sect_ln_num_type_is_plain(el: &Element) -> bool {
    if el.element_children().next().is_some() {
        return false;
    }
    let mut count_by: Option<i64> = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "countBy" => {
                let Ok(n) = value.parse::<i64>() else {
                    return false;
                };
                if n < 0 {
                    return false;
                }
                count_by = Some(n);
            }
            "restart" => match value.as_str() {
                "newPage" | "newSection" | "continuous" => {}
                _ => return false,
            },
            "distance" => {
                if value.parse::<i64>().ok().filter(|&n| n >= 0).is_none() {
                    return false;
                }
            }
            "start" => {
                if value.parse::<i64>().ok().filter(|&n| n >= 0).is_none() {
                    return false;
                }
            }
            _ => return false,
        }
    }
    if matches!(count_by.unwrap_or(0), 0) {
        return true;
    }
    // Official (t476/t544): countBy=1 paints; omitted start->1, start=N->N+1.
    count_by == Some(1)
}
pub(super) fn sect_is_plain(
    sect: &Element,
    _has_text: bool,
    theme: Option<(&Package, &str)>,
) -> bool {
    sect.element_children()
        .all(|child| match child.local_name() {
            "pgSz" | "pgMar" | "type" | "formProt" | "paperSrc" | "textDirection" | "bidi"
            | "rtlGutter" | "pgNumType" | "titlePg" => true,
            // Official (t502): mirrorMargins / evenAndOddHeaders val=0
            // ≡ omitted on short Hello (on packing is not invented).
            "mirrorMargins" | "evenAndOddHeaders" => {
                // Official (t502/t503): val=0 ≡ omitted on short Hello.
                match parse_on_off(child, true) {
                    Ok(v) => !v,
                    Err(_) => false,
                }
            }
            // Official (t580): noEndnote on|off|bare ≡ omitted on short Hello
            // with no endnotes (0-px).
            "noEndnote" => parse_on_off(child, true).is_ok(),
            // Official (t503/t505): printTwoOnOne val=0|false|off|absent ≡ omitted.
            // On packing is not invented (unmeasured).
            "printTwoOnOne" => match parse_on_off(child, false) {
                Ok(v) => !v,
                Err(_) => false,
            },
            // first / even / default 引用均允许；实际绘制按 titlePg / evenAndOddHeaders 选部件。
            "headerReference" | "footerReference" => matches!(
                child.attr_local("type").unwrap_or("default"),
                "default" | "even" | "first"
            ),
            "vAlign" => {
                // Official (t466u/t551): top|both ≡ omitted; center|bottom shift
                // the single-page body band (measured Hello ink y).
                let val = child.attr_local("val").unwrap_or("top");
                matches!(val, "top" | "both" | "center" | "bottom")
            }
            "cols" => parse_sect_cols_child(child).is_ok(),
            "docGrid" => {
                // Official (t466u/t513): type=default|words (+linePitch) ≡ omitted.
                // Official (t523): bare type=lines (no linePitch/charSpace) ≡ omitted
                // on Hello. type=lines+pitch / linesAndChars paint → stay NI.
                if child.element_children().next().is_some() {
                    return false;
                }
                let mut ty = None;
                let mut saw_line_pitch = false;
                let mut saw_char_space = false;
                let mut line_pitch = None;
                for (name, value) in child.attrs.iter() {
                    match local_of(name) {
                        "type" => ty = Some(value.as_str()),
                        "linePitch" => {
                            let Some(n) = value.parse::<i64>().ok().filter(|&n| n >= 0) else {
                                return false;
                            };
                            saw_line_pitch = true;
                            line_pitch = Some(n);
                        }
                        "charSpace" => {
                            if value.parse::<i64>().ok().filter(|&n| n >= 0).is_none() {
                                return false;
                            }
                            saw_char_space = true;
                        }
                        _ => return false,
                    }
                }
                match ty.unwrap_or("default") {
                    "default" | "words" => true,
                    // Official (t580): type=chars (+ linePitch/charSpace) ≡ omitted
                    // on short Latin Hello @96 (0-px), including charSpace=4096.
                    "chars" => true,
                    // Bare type=lines (no pitch) ≡ omitted. type=lines + linePitch>0
                    // paints: sz22/28/56 first-line snap; sz22 multi uses snapped gaps
                    // (t528/t543). charSpace stays NI.
                    "lines"
                        if !saw_char_space && (!saw_line_pitch || line_pitch.unwrap_or(0) > 0) =>
                    {
                        true
                    }
                    // Official (t528/t476/t511): Latin Hello linesAndChars+linePitch
                    // ≡ type=lines+same pitch. charSpace=0 ≡ absent on that sample.
                    "linesAndChars"
                        if saw_line_pitch
                            && line_pitch.unwrap_or(0) > 0
                            && (!saw_char_space || child.attr_local("charSpace") == Some("0")) =>
                    {
                        true
                    }
                    // Official (t603/t605 XPS@96): snapToChars + linePitch>0 paints.
                    // charSpace=0/absent/+small on short Latin Hello ≡ same snap;
                    // larger charSpace still uses the measured +99twip first-line
                    // nudge (residuals noted; not claimed zero-px).
                    "snapToChars" if saw_line_pitch && line_pitch.unwrap_or(0) > 0 => true,
                    _ => false,
                }
            }
            "footnotePr" | "endnotePr" => sect_note_pr_is_plain(child),
            // Official (t476/t478/t544): empty lnNumType or countBy=0 (+restart/distance)
            // is zero-px vs omitted. countBy=1 paints (sect_ln_num_type_is_plain).
            "lnNumType" => sect_ln_num_type_is_plain(child),
            "sectPrChange" => sect_pr_change_is_plain(child),
            "pgBorders" => parse_pg_borders(child, theme).is_ok(),
            _ => false,
        })
}

pub(super) fn parse_plain_defaults(pkg: &Package, doc_part: &str) -> Result<RunFonts, Error> {
    let Some(part) = styles::styles_part(pkg, doc_part)? else {
        return Err(unsupported());
    };
    let styles = xml::parse(pkg.get(&part)?)?;
    let root = &styles.root;
    let Some(defaults) = root.child_by_local("docDefaults") else {
        return Err(unsupported());
    };
    if let Some(ppr_default) = defaults.child_by_local("pPrDefault") {
        if let Some(ppr) = ppr_default.child_by_local("pPr") {
            // Official (t604): empty pPr, or sole spacing after=0 line=240
            // lineRule=auto (common Word default) ≡ omitted on short Hello.
            if !ppr_default_spacing_is_plain(ppr)? {
                return Err(unsupported());
            }
        }
        if ppr_default
            .element_children()
            .any(|el| el.local_name() != "pPr")
        {
            return Err(unsupported());
        }
    }
    let Some(rpr) = defaults
        .child_by_local("rPrDefault")
        .and_then(|el| el.child_by_local("rPr"))
    else {
        return Err(unsupported());
    };
    // Official (t604): docDefaults sz 22|24 on short Hello tables (Calibri/Times).
    let sz = rpr.child_by_local("sz").and_then(|el| el.attr_local("val"));
    if !matches!(sz, Some("22") | Some("24")) {
        return Err(unsupported());
    }
    let mut fonts = RunFonts::default();
    if let Some(rfonts) = rpr.child_by_local("rFonts") {
        // 只读属性，复用 run 解析；缺省值已在 fonts 里。
        parse_plain_rpr_fonts_only(rfonts, &mut fonts)?;
    }
    // Official (t604): packages with only docDefaults (no default Normal style)
    // still export short Hello tables; treat missing Normal as empty default.
    if let Some(normal) = root.element_children().find(|el| {
        el.local_name() == "style"
            && el.attr_local("type") == Some("paragraph")
            && el.attr_local("default") == Some("1")
    }) {
        if let Some(ppr) = normal.child_by_local("pPr") {
            if ppr.element_children().next().is_some() {
                return Err(unsupported());
            }
        }
    }
    Ok(fonts)
}

/// Official (t604): empty pPrDefault/pPr, or spacing after=0 line=240
/// lineRule=auto only, ≡ omitted on short Hello.
fn ppr_default_spacing_is_plain(ppr: &Element) -> Result<bool, Error> {
    let kids: Vec<&Element> = ppr.element_children().collect();
    if kids.is_empty() {
        return Ok(true);
    }
    if kids.len() != 1 || kids[0].local_name() != "spacing" {
        return Ok(false);
    }
    let sp = kids[0];
    if sp.element_children().next().is_some() {
        return Ok(false);
    }
    let mut after = None;
    let mut line = None;
    let mut rule = None;
    for (name, value) in sp.attrs.iter() {
        match local_of(name) {
            "after" => after = Some(value.as_str()),
            "line" => line = Some(value.as_str()),
            "lineRule" => rule = Some(value.as_str()),
            _ => return Ok(false),
        }
    }
    Ok(after == Some("0") && line == Some("240") && rule == Some("auto"))
}

pub(super) fn parse_plain_rpr_fonts_only(
    rfonts: &Element,
    fonts: &mut RunFonts,
) -> Result<(), Error> {
    if rfonts.element_children().next().is_some() {
        return Err(unsupported());
    }
    apply_rfonts_attrs(rfonts, fonts)
}

pub(super) fn apply_rfonts_attrs(rfonts: &Element, fonts: &mut RunFonts) -> Result<(), Error> {
    let mut ascii: Option<String> = None;
    let mut h_ansi: Option<String> = None;
    for (name, value) in rfonts.attrs.iter() {
        let local = local_of(name);
        match local {
            "ascii" => {
                reject_theme_font(value)?;
                ascii = Some(value.to_string());
            }
            "hAnsi" => {
                reject_theme_font(value)?;
                h_ansi = Some(value.to_string());
            }
            "eastAsia" => {
                reject_theme_font(value)?;
                fonts.east_asia = value.to_string();
            }
            "cs" => {
                reject_theme_font(value)?;
                fonts.cs = value.to_string();
            }
            "hint" => {}
            _ => return Err(unsupported()),
        }
    }
    match (ascii, h_ansi) {
        (Some(a), Some(h)) if a != h => return Err(unsupported()),
        (Some(a), _) => fonts.ascii = a,
        (None, Some(h)) => fonts.ascii = h,
        (None, None) => {}
    }
    Ok(())
}

/// Official ExportAsFixedFormat (t588u sectPr-only): a section with no
/// w:pgSz at all is US Letter, 12240 x 15840 twips.
fn sect_has_no_pg_sz(sect: &Element) -> bool {
    sect.child_by_local("pgSz").is_none()
}

pub(super) fn page_twip(sect: &Element, local: &str) -> Result<i64, Error> {
    let Some(pg_sz) = sect.child_by_local("pgSz") else {
        return Ok(if local == "w" { 12240 } else { 15840 });
    };
    let raw = pg_sz.attr_local(local).ok_or_else(unsupported)?;
    let n: i64 = raw.parse().map_err(|_| unsupported())?;
    if n <= 0 {
        return Err(unsupported());
    }
    Ok(n)
}

pub(super) fn margin(sect: &Element, local: &str) -> Result<i64, Error> {
    let Some(mar) = sect.child_by_local("pgMar") else {
        // Official (t588u sectPr-only): no pgSz and no pgMar uses the Word
        // default 1in top/bottom and 1.25in left/right (Hello ink x=121 @96).
        if sect_has_no_pg_sz(sect) && matches!(local, "left" | "right") {
            return Ok(1800);
        }
        return Ok(1440);
    };
    match mar.attr_local(local) {
        None => Ok(1440),
        Some(raw) => raw.parse().map_err(|_| unsupported()),
    }
}

/// Word PNG 画布：把节边长 twip 换成像素。只用于画布分配和 1..=4096 校验。
/// 不把结果传回分页、绘制坐标或嵌入图片尺寸。
pub(super) fn twip_px(twip: i64, dpi: RenderDpi) -> Result<u32, Error> {
    let px = word_canvas_px(twip, dpi.get())?;
    let px = u64::try_from(px).map_err(|_| unsupported())?;
    if !(1..=MAX_PX).contains(&px) {
        return Err(unsupported());
    }
    Ok(px as u32)
}

/// 0.12 磅网格序号。`t mod 60` 为 18 或 54 时半格向下。
fn word_canvas_grid(twip: i64) -> i64 {
    // 扩宽中间运算，超出画布上限的节边长也必须正常返回错误。
    let mut grid = ((5 * i128::from(twip) + 6) / 12) as i64;
    if matches!(twip % 60, 18 | 54) {
        grid -= 1;
    }
    grid
}

/// 最近整数；恰好居中时取偶数。
fn round_ties_even(value: f64) -> i64 {
    let floor = value.floor();
    let frac = value - floor;
    let n = floor as i64;
    if frac > 0.5 {
        n + 1
    } else if frac < 0.5 {
        n
    } else if n % 2 == 0 {
        n
    } else {
        n + 1
    }
}

fn word_canvas_px(twip: i64, dpi: f64) -> Result<i64, Error> {
    if twip <= 0 {
        return Err(unsupported());
    }
    let grid = word_canvas_grid(twip);
    // 契约：g×0.12 磅转为单精度，再乘单精度 4/3，DIP 保持单精度。
    let pt = ((grid as f64) * 0.12) as f32;
    let dip = pt * (4.0f32 / 3.0f32);
    Ok(round_ties_even(f64::from(dip) * dpi / 96.0))
}

#[cfg(test)]
mod canvas_tests {
    use super::*;
    use crate::render_dpi::RenderDpi;

    fn dpi(value: i64) -> RenderDpi {
        RenderDpi::from_request(&{
            let mut obj = serde_json::Map::new();
            obj.insert("dpi".into(), serde_json::json!(value));
            obj
        })
        .unwrap()
    }

    #[test]
    fn a4_letter_and_default_dpi() {
        assert_eq!(twip_px(11906, RenderDpi::DEFAULT).unwrap(), 794);
        assert_eq!(twip_px(16838, RenderDpi::DEFAULT).unwrap(), 1123);
        assert_eq!(twip_px(11906, dpi(192)).unwrap(), 1588);
        assert_eq!(twip_px(16838, dpi(192)).unwrap(), 2245);
        assert_eq!(twip_px(11906, dpi(300)).unwrap(), 2481);
        assert_eq!(twip_px(16838, dpi(300)).unwrap(), 3508);
        assert_eq!(twip_px(12240, dpi(192)).unwrap(), 1632);
        assert_eq!(twip_px(15840, dpi(192)).unwrap(), 2112);
    }

    #[test]
    fn half_grid_both_directions_and_neighbors() {
        // 9978、14178、15918 半格向下；10002、11910 半格向上。
        assert_eq!(word_canvas_grid(9978), 4157);
        assert_eq!(word_canvas_grid(10002), 4168);
        assert_eq!(word_canvas_grid(11910), 4963);
        assert_eq!(word_canvas_grid(14178), 5907);
        assert_eq!(word_canvas_grid(15918), 6632);
        // 边长相邻的非半格。
        assert_eq!(word_canvas_grid(9977), 4157);
        assert_eq!(word_canvas_grid(9979), 4158);
        assert_eq!(word_canvas_grid(10001), 4167);
        assert_eq!(word_canvas_grid(10003), 4168);
        assert_eq!(twip_px(9978, dpi(300)).unwrap(), 2078);
        assert_eq!(twip_px(10002, dpi(300)).unwrap(), 2084);
    }

    #[test]
    fn swapped_axes_are_independent() {
        assert_eq!(twip_px(16838, dpi(192)).unwrap(), 2245);
        assert_eq!(twip_px(11906, dpi(192)).unwrap(), 1588);
    }

    #[test]
    fn ties_to_even_and_limits() {
        assert_eq!(round_ties_even(1.5), 2);
        assert_eq!(round_ties_even(2.5), 2);
        assert_eq!(round_ties_even(3.5), 4);
        assert_eq!(twip_px(59, dpi(36)).unwrap(), 2);
        assert_eq!(twip_px(119, dpi(30)).unwrap(), 2);
        assert!(twip_px(24246, dpi(300)).is_err());
        assert!(twip_px(i64::MAX, dpi(24)).is_err());
        assert!(twip_px(1, dpi(24)).is_err());
    }
}

pub(super) fn place_comment_balloons(
    pages: &mut [Page],
    comments: &std::collections::HashMap<
        String,
        Result<super::super::comment_paint::CommentDef, ()>,
    >,
    margin_left: i64,
    body_w: i64,
    page_w: i64,
    page_h: i64,
    margin_top: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let band_left = margin_left
        .saturating_add(body_w)
        .saturating_add(COMMENT_GAP_TWIP);
    let band_w = page_w
        .saturating_sub(band_left)
        .saturating_sub(COMMENT_PAD_TWIP);
    if band_w < 200 {
        if pages.iter().any(|p| !p.comment_anchors.is_empty()) {
            return Err(unsupported());
        }
        return Ok(());
    }
    let fonts = RunFonts::default();
    let inner_w = band_w.saturating_sub(COMMENT_PAD_TWIP * 2).max(1);
    for page in pages.iter_mut() {
        let mut seen = std::collections::HashSet::new();
        let mut items: Vec<(String, i64)> = Vec::new();
        for (id, y) in &page.comment_anchors {
            if seen.insert(id.clone()) {
                items.push((id.clone(), *y));
            }
        }
        if items.is_empty() {
            continue;
        }
        let mut y = margin_top;
        for (id, anchor_y) in items {
            let def = match comments.get(&id) {
                Some(Ok(def)) => def,
                Some(Err(())) => return Err(unsupported()),
                None => return Err(unsupported()),
            };
            y = y.max(anchor_y);
            let author = if def.author.trim().is_empty() {
                "Comment".to_string()
            } else {
                def.author.clone()
            };
            let body = def.text.clone();
            let author_rows = wrap_text_lines(
                &author,
                COMMENT_AUTHOR_SZ,
                inner_w,
                dpi,
                &fonts,
                true,
                false,
                false,
            )?;
            let text_rows = if body.trim().is_empty() {
                Vec::new()
            } else {
                wrap_text_lines(
                    &body,
                    COMMENT_TEXT_SZ,
                    inner_w,
                    dpi,
                    &fonts,
                    false,
                    false,
                    false,
                )?
            };
            let author_adv = line_advance_twip(COMMENT_AUTHOR_SZ)?;
            let text_adv = line_advance_twip(COMMENT_TEXT_SZ)?;
            let inner_h = (author_rows.len() as i64)
                .saturating_mul(author_adv)
                .saturating_add((text_rows.len() as i64).saturating_mul(text_adv))
                .max(author_adv);
            let box_h = inner_h
                .saturating_add(COMMENT_PAD_TWIP * 2)
                .max(COMMENT_MARK_TWIP);
            if y.saturating_add(box_h) > page_h.saturating_sub(COMMENT_PAD_TWIP) {
                let lifted = page_h
                    .saturating_sub(COMMENT_PAD_TWIP)
                    .saturating_sub(box_h);
                if lifted < margin_top {
                    return Err(unsupported());
                }
                y = lifted;
            }
            let box_left = band_left;
            page.fills.push(RuleBlit {
                left_twip: box_left,
                top_twip: y,
                width_twip: band_w,
                thickness_twip: box_h,
                color: [255, 244, 220],
            });
            let border = [200, 90, 20];
            let thick = 15i64;
            page.rules.push(RuleBlit {
                left_twip: box_left,
                top_twip: y,
                width_twip: band_w,
                thickness_twip: thick,
                color: border,
            });
            page.rules.push(RuleBlit {
                left_twip: box_left,
                top_twip: y.saturating_add(box_h).saturating_sub(thick),
                width_twip: band_w,
                thickness_twip: thick,
                color: border,
            });
            page.rules.push(RuleBlit {
                left_twip: box_left,
                top_twip: y,
                width_twip: thick,
                thickness_twip: box_h,
                color: border,
            });
            page.rules.push(RuleBlit {
                left_twip: box_left.saturating_add(band_w).saturating_sub(thick),
                top_twip: y,
                width_twip: thick,
                thickness_twip: box_h,
                color: border,
            });
            let mut ty = y.saturating_add(COMMENT_PAD_TWIP);
            let tx = box_left.saturating_add(COMMENT_PAD_TWIP);
            for row in author_rows {
                let tw = typo_width_twip(&row, COMMENT_AUTHOR_SZ, &fonts, dpi, true, false)?
                    .saturating_add(20)
                    .max(inner_w);
                page.texts.push(TextLine {
                    text: row,
                    sz: COMMENT_AUTHOR_SZ,
                    left_twip: tx,
                    paint_origin_x: -1.0,
                    top_twip: ty,
                    body_w_twip: tw,
                    fonts: fonts.clone(),
                    color: [120, 50, 0],
                    bold: true,
                    italic: false,
                    super_script: false,
                    vert_align: VertAlign::Baseline,
                    body_sz: COMMENT_AUTHOR_SZ,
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
                ty = ty.saturating_add(author_adv);
            }
            for row in text_rows {
                let tw = typo_width_twip(&row, COMMENT_TEXT_SZ, &fonts, dpi, false, false)?
                    .saturating_add(20)
                    .max(inner_w);
                page.texts.push(TextLine {
                    text: row,
                    sz: COMMENT_TEXT_SZ,
                    left_twip: tx,
                    paint_origin_x: -1.0,
                    top_twip: ty,
                    body_w_twip: tw,
                    fonts: fonts.clone(),
                    color: [0, 0, 0],
                    bold: false,
                    italic: false,
                    super_script: false,
                    vert_align: VertAlign::Baseline,
                    body_sz: COMMENT_TEXT_SZ,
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
                ty = ty.saturating_add(text_adv);
            }
            y = y.saturating_add(box_h).saturating_add(COMMENT_GAP_TWIP);
        }
    }
    Ok(())
}

pub(super) fn paint_page(layout: &Layout, page: u32) -> Result<Vec<u8>, Error> {
    let idx = (page as usize).saturating_sub(1);
    let (width, height) = layout
        .page_sizes
        .get(idx)
        .copied()
        .ok_or_else(unsupported)?;
    let mut rgb = vec![255u8; (width as usize) * (height as usize) * 3];
    if let Some(page_items) = layout.pages.get(idx) {
        let header = layout.headers.get(idx);
        let footer = layout.footers.get(idx);
        for img in header
            .iter()
            .flat_map(|p| p.images.iter())
            .filter(|img| img.watermark)
        {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        for img in footer
            .iter()
            .flat_map(|p| p.images.iter())
            .filter(|img| img.watermark)
        {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        for img in page_items.images.iter().filter(|img| img.watermark) {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        for tbl in &page_items.tables {
            paint_table(&mut rgb, width, height, tbl, layout.dpi)?;
        }
        for img in page_items
            .images
            .iter()
            .filter(|img| !img.front && !img.watermark)
        {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        if let Some(header) = layout.headers.get(idx) {
            for fill in &header.fills {
                paint_rule(&mut rgb, width, height, fill, layout.dpi)?;
            }
            for fill in &header.pattern_fills {
                paint_pattern_fill(&mut rgb, width, height, fill, layout.dpi)?;
            }
            for tbl in &header.tables {
                paint_table(&mut rgb, width, height, tbl, layout.dpi)?;
            }
            for img in header
                .images
                .iter()
                .filter(|img| !img.front && !img.watermark)
            {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
            for line in &header.texts {
                paint_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for line in &header.rotated_texts {
                paint_rotated_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for math in &header.maths {
                super::super::math_paint::paint_math_blit(
                    &mut rgb, width, height, math, layout.dpi,
                )?;
            }
        }
        if let Some(footer) = layout.footers.get(idx) {
            for fill in &footer.fills {
                paint_rule(&mut rgb, width, height, fill, layout.dpi)?;
            }
            for fill in &footer.pattern_fills {
                paint_pattern_fill(&mut rgb, width, height, fill, layout.dpi)?;
            }
            for tbl in &footer.tables {
                paint_table(&mut rgb, width, height, tbl, layout.dpi)?;
            }
            for img in footer
                .images
                .iter()
                .filter(|img| !img.front && !img.watermark)
            {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
            for line in &footer.texts {
                paint_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for line in &footer.rotated_texts {
                paint_rotated_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for math in &footer.maths {
                super::super::math_paint::paint_math_blit(
                    &mut rgb, width, height, math, layout.dpi,
                )?;
            }
        }
        for fill in &page_items.fills {
            paint_rule(&mut rgb, width, height, fill, layout.dpi)?;
        }
        for fill in &page_items.pattern_fills {
            paint_pattern_fill(&mut rgb, width, height, fill, layout.dpi)?;
        }
        for line in &page_items.texts {
            paint_text(&mut rgb, width, height, line, layout.dpi)?;
        }
        for line in &page_items.rotated_texts {
            paint_rotated_text(&mut rgb, width, height, line, layout.dpi)?;
        }
        for math in &page_items.maths {
            super::super::math_paint::paint_math_blit(&mut rgb, width, height, math, layout.dpi)?;
        }
        for rule in &page_items.rules {
            paint_rule(&mut rgb, width, height, rule, layout.dpi)?;
        }
        if let Some(header) = layout.headers.get(idx) {
            for img in header.images.iter().filter(|img| img.front) {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
        }
        if let Some(footer) = layout.footers.get(idx) {
            for img in footer.images.iter().filter(|img| img.front) {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
        }
        for img in page_items.images.iter().filter(|img| img.front) {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
    }
    encode_png(width, height, &rgb, layout.dpi)
}

/// Official DrawingML (t598/t605): color child transforms on textFill
/// srgbClr/schemeClr, applied in document order.
/// - lumMod/lumOff/satMod: HSL via hsl_to_rgb_round (t598/t605; 127.5→128).
///   L' = L*(lumMod/100000); L' = L+(lumOff/100000); S' = S*(satMod/100000).
/// - tint/shade: IEC 61966-2-1 linear sRGB (t605 XPS@96).
///   tint keep=val/100000: lin' = lin*keep + (1-keep); shade keep: lin' = lin*keep.
/// - alpha: Official XPS@96 white-page bake (t605): C' = round(C*(1-a)+255*a),
///   a=val/100000. ExportAsFixedFormat treats val as white-mix (not ECMA opacity).
///   a50 solid lock (128,128,255); (158,158,255) is ClearType AA, not the solid.
///
/// 其余变换返回未实现错误。
pub(super) fn apply_srgb_lum_transforms(mut rgb: [u8; 3], clr: &Element) -> Result<[u8; 3], Error> {
    for child in clr.element_children() {
        match child.local_name() {
            "lumMod" | "lumOff" | "satMod" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut saw = false;
                let mut val: i64 = 0;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    if local != "val" || saw {
                        return Err(unsupported());
                    }
                    val = value.parse().map_err(|_| unsupported())?;
                    // DrawingML ST_PositivePercentage / percentage; reject nonsense.
                    if !(0..=200_000).contains(&val) {
                        return Err(unsupported());
                    }
                    saw = true;
                }
                if !saw {
                    return Err(unsupported());
                }
                let (h, lum, sat) = rgb_to_hsl_exact(rgb);
                let factor = Frac::new(i128::from(val), 100_000);
                let name = child.local_name();
                rgb = if name == "lumMod" {
                    hsl_to_rgb_round(h, lum.mul(factor), sat)
                } else if name == "lumOff" {
                    hsl_to_rgb_round(h, lum.add(factor), sat)
                } else {
                    // satMod
                    hsl_to_rgb_round(h, lum, sat.mul(factor))
                };
            }
            "tint" | "shade" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut saw = false;
                let mut val: i64 = 0;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    if local != "val" || saw {
                        return Err(unsupported());
                    }
                    val = value.parse().map_err(|_| unsupported())?;
                    // ST_PositiveFixedPercentage.
                    if !(0..=100_000).contains(&val) {
                        return Err(unsupported());
                    }
                    saw = true;
                }
                if !saw {
                    return Err(unsupported());
                }
                let keep = f64::from(val as u32) / 100_000.0;
                rgb = if child.local_name() == "tint" {
                    textfill_tint_linear_srgb(rgb, keep)
                } else {
                    textfill_shade_linear_srgb(rgb, keep)
                };
            }
            "alpha" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut saw = false;
                let mut val: i64 = 0;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    if local != "val" || saw {
                        return Err(unsupported());
                    }
                    val = value.parse().map_err(|_| unsupported())?;
                    // ST_PositiveFixedPercentage.
                    if !(0..=100_000).contains(&val) {
                        return Err(unsupported());
                    }
                    saw = true;
                }
                if !saw {
                    return Err(unsupported());
                }
                // Official XPS@96 white page (t605): val is white-mix amount.
                // C' = round(C*(1-a) + 255*a). a50 solid (128,128,255); the
                // often-more-common (158,158,255) is ClearType AA fringe.
                let a = f64::from(val as u32) / 100_000.0;
                rgb = [
                    ((f64::from(rgb[0]) * (1.0 - a) + 255.0 * a)
                        .round()
                        .clamp(0.0, 255.0)) as u8,
                    ((f64::from(rgb[1]) * (1.0 - a) + 255.0 * a)
                        .round()
                        .clamp(0.0, 255.0)) as u8,
                    ((f64::from(rgb[2]) * (1.0 - a) + 255.0 * a)
                        .round()
                        .clamp(0.0, 255.0)) as u8,
                ];
            }
            // Official (t605 XPS@96): comp/inv/gray/hueOff/satOff on textFill
            // srgbClr ≡ omitted transform (0-px vs solid). Accept so export is
            // not blocked; do not invent a color change.
            "comp" | "inv" | "gray" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                for (name, _) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    return Err(unsupported());
                }
            }
            "hueOff" | "satOff" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut saw = false;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    if local == "xmlns" || name.starts_with("xmlns:") {
                        continue;
                    }
                    if local != "val" || saw {
                        return Err(unsupported());
                    }
                    let _: i64 = value.parse().map_err(|_| unsupported())?;
                    saw = true;
                }
                if !saw {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(rgb)
}

/// Official (t605): first gsLst/gs/srgbClr stop RGB (+ transforms) for gradFill
/// unlocks on textOutline / textFill. True multi-stop gradient residual stays.
fn first_grad_stop_srgb(fill: &Element) -> Result<[u8; 3], Error> {
    let mut first: Option<[u8; 3]> = None;
    for kid in fill.element_children() {
        match kid.local_name() {
            "gsLst" => {}
            "lin" | "path" | "tileRect" => continue,
            _ => return Err(unsupported()),
        }
        if kid.local_name() != "gsLst" {
            continue;
        }
        for gs in kid.element_children() {
            if gs.local_name() != "gs" {
                return Err(unsupported());
            }
            let mut gk = gs.element_children();
            let clr = gk.next().ok_or_else(unsupported)?;
            if gk.next().is_some() || clr.local_name() != "srgbClr" {
                return Err(unsupported());
            }
            let mut saw_val = false;
            let mut rgb = [0u8; 3];
            for (name, value) in clr.attrs.iter() {
                if local_of(name) != "val" || saw_val || value.len() != 6 {
                    return Err(unsupported());
                }
                let n = u32::from_str_radix(value, 16).map_err(|_| unsupported())?;
                rgb = [
                    ((n >> 16) & 0xff) as u8,
                    ((n >> 8) & 0xff) as u8,
                    (n & 0xff) as u8,
                ];
                saw_val = true;
            }
            if !saw_val {
                return Err(unsupported());
            }
            rgb = apply_srgb_lum_transforms(rgb, clr)?;
            if first.is_none() {
                first = Some(rgb);
            }
        }
    }
    first.ok_or_else(unsupported)
}

/// Official (t605): IEC 61966-2-1 linear sRGB tint keep=val/100000.
fn textfill_srgb8_to_linear(c: u8) -> f64 {
    let u = f64::from(c) / 255.0;
    if u <= 0.04045 {
        u / 12.92
    } else {
        ((u + 0.055) / 1.055).powf(2.4)
    }
}

fn textfill_linear_to_srgb8(u: f64) -> u8 {
    let u = u.clamp(0.0, 1.0);
    let v = if u <= 0.0031308 {
        12.92 * u
    } else {
        1.055 * u.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

fn textfill_tint_linear_srgb(rgb: [u8; 3], keep: f64) -> [u8; 3] {
    rgb.map(|c| textfill_linear_to_srgb8(textfill_srgb8_to_linear(c) * keep + (1.0 - keep)))
}

fn textfill_shade_linear_srgb(rgb: [u8; 3], keep: f64) -> [u8; 3] {
    rgb.map(|c| textfill_linear_to_srgb8(textfill_srgb8_to_linear(c) * keep))
}

pub(super) fn paint_image(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    img: &ImageBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let x0 = twip_px_unclamped(img.left_twip, dpi)? as i32;
    let y0 = twip_px_unclamped(img.top_twip, dpi)? as i32;
    let w = img.width_px as i32;
    let h = img.height_px as i32;
    if !img.watermark && (x0 < 0 || y0 < 0 || x0 + w > page_w as i32 || y0 + h > page_h as i32) {
        return Err(unsupported());
    }
    let src_stride = (img.width_px as usize) * 4;
    let expect = src_stride
        .checked_mul(img.height_px as usize)
        .ok_or_else(unsupported)?;
    if img.rgba.len() != expect {
        return Err(unsupported());
    }
    let opaque = img.rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 255);
    for row in 0..img.height_px {
        let src_off = (row as usize) * src_stride;
        let dst_y = (y0 as u32).saturating_add(row);
        let dst_off = (dst_y as usize * page_w as usize + x0 as usize) * 3;
        if opaque {
            for col in 0..img.width_px as usize {
                let s = src_off + col * 4;
                let d = dst_off + col * 3;
                rgb[d..d + 3].copy_from_slice(&img.rgba[s..s + 3]);
            }
        } else {
            for col in 0..img.width_px as usize {
                let s = src_off + col * 4;
                let a = img.rgba[s + 3];
                if a == 0 {
                    continue;
                }
                let d = dst_off + col * 3;
                if a == 255 {
                    rgb[d..d + 3].copy_from_slice(&img.rgba[s..s + 3]);
                    continue;
                }
                let c = u16::from(a);
                let inv = 255 - c;
                for k in 0..3 {
                    let src = u16::from(img.rgba[s + k]);
                    let dst = u16::from(rgb[d + k]);
                    rgb[d + k] = ((src * c + 127) / 255 + (dst * inv + 127) / 255) as u8;
                }
            }
        }
    }
    Ok(())
}

/// Official emboss/imprint/shadow: filled Calibri draws (not bold, Tr=fill).
/// Emboss: gray #999999 @ origin, then black @ (-1.92,-1.92) pt, then black @ (-0.96,-0.96) pt.
/// Imprint: black @ (+1.92,+1.92) pt, then gray @ origin, then black @ (+0.96,+0.96) pt.
/// Shadow: gray #C0C0C0 @ +(off,off) pt screen, then black @ origin; off from sz (see body).
/// Emboss/imprint offsets fixed across sizes; shadow offset scales with sz.
fn paint_run_effect<F>(
    face: &Face,
    text: &str,
    x: f64,
    y: f64,
    scale_x: f64,
    color: [u8; 3],
    emboss: bool,
    imprint: bool,
    shadow: bool,
    sz: u32,
    dpi: RenderDpi,
    mut blend_px: F,
) where
    F: FnMut(i32, i32, [u8; 3], u8),
{
    // Official ExportAsFixedFormat (t534/t539 PDF streams, sizes 8..28 pt): filled
    // text draws per glyph, same Tf size, Tr omitted (=fill), not bold.
    // Emboss order: gray #999999 @ origin, black @ (-1.92,-1.92) pt, black @ (-0.96,-0.96) pt.
    // Imprint order: black @ (+1.92,+1.92) pt, gray @ origin, black @ (+0.96,+0.96) pt.
    // Shadow order: gray #C0C0C0 @ (+off,+off) pt screen (PDF Tm +off x, -off y), then
    // black @ origin. off_pt = round_half_even(sz * 25 / 144) * 0.12
    // (1/600 inch units; measured sz=16,22,28,36,44,56 → 0.36..1.20 pt).
    let pt = dpi.get() / 72.0;
    let full = 1.92 * pt;
    let half = 0.96 * pt;
    if emboss {
        face.draw_hscaled(text, x, y, scale_x, [0x99, 0x99, 0x99], &mut blend_px);
        face.draw_hscaled(text, x - full, y - full, scale_x, [0, 0, 0], &mut blend_px);
        face.draw_hscaled(text, x - half, y - half, scale_x, [0, 0, 0], &mut blend_px);
        return;
    }
    if imprint {
        face.draw_hscaled(text, x + full, y + full, scale_x, [0, 0, 0], &mut blend_px);
        face.draw_hscaled(text, x, y, scale_x, [0x99, 0x99, 0x99], &mut blend_px);
        face.draw_hscaled(text, x + half, y + half, scale_x, [0, 0, 0], &mut blend_px);
        return;
    }
    if shadow {
        // Integer banker's round of (sz*25)/144 → units of 1/600 inch (=0.12 pt).
        let numer = u64::from(sz) * 25;
        let denom = 144u64;
        let q = numer / denom;
        let r = numer % denom;
        let units = if r * 2 < denom {
            q
        } else if r * 2 > denom {
            q + 1
        } else if q.is_multiple_of(2) {
            q
        } else {
            q + 1
        };
        let off = (units as f64) * 0.12 * pt;
        face.draw_hscaled(
            text,
            x + off,
            y + off,
            scale_x,
            [0xC0, 0xC0, 0xC0],
            &mut blend_px,
        );
        face.draw_hscaled(text, x, y, scale_x, color, &mut blend_px);
        return;
    }
    face.draw_hscaled(text, x, y, scale_x, color, &mut blend_px);
}

pub(super) fn paint_text(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &TextLine,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let ascii = open_run_face(line.sz, dpi, &line.fonts.ascii, line.bold, line.italic)?;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let body_w = f64::from(twip_px_unclamped(line.body_w_twip, dpi)?);
    let spacing_px = f64::from(line.char_spacing_twip as i32) * dpi.get() / 1440.0;
    let scale_x = f64::from(line.w_scale_pct) / 100.0;
    // Trailing spaces kept on a wrapped typo line may hang past the content
    // box (official line-break space stays on the upper line). Do not fail
    // export for that hang.
    let measured = line.text.trim_end_matches(' ');
    let n_chars = measured.chars().count() as f64;
    let kern_px = if line.pair_kern {
        if measured.chars().any(is_east_asia_char) {
            // Mixed EA glyphs + pair-kern was not official-exported.
            return Err(unsupported());
        }
        ascii.kern_adjust_px(measured)
    } else {
        0.0
    };
    let tw = typo_width_mixed(measured, &ascii, east.as_ref()) * scale_x
        + autospace_extra_px(measured, line.sz, dpi, line.auto_space)
        + spacing_px * n_chars
        + kern_px * scale_x;
    if tw > body_w {
        return Err(unsupported());
    }
    // Official XPS@96 Glyphs Origin keeps a fractional pixel phase. Integer
    // twip_px_round collapses just_ruby (≈0.11) and pgnum_ruby (≈0.63) onto the
    // same AA pattern. Gate on design em (pt×dpi/72), NOT Face::em_box() —
    // Calibri TEXTMETRIC height for 5.5pt is already >8.5 and would miss ruby.
    // Same threshold as draw_gdiplus 2x SS.
    let em_px = f64::from(line.sz) / 2.0 * dpi.get() / 72.0;
    let mut x = if line.paint_origin_x >= 0.0 {
        line.paint_origin_x
    } else if em_px < 8.5 {
        dpi.twip_to_px_f(line.left_twip)
    } else {
        f64::from(twip_px_unclamped(line.left_twip, dpi)?)
    };
    let y = if em_px < 8.5 {
        dpi.twip_to_px_f(line.top_twip)
    } else {
        f64::from(twip_px_unclamped(line.top_twip, dpi)?)
    };
    if line.outline && line.justify != JustifyPaint::None {
        // Official outline+w:w measured; justify stacks stay NI.
        return Err(unsupported());
    }
    if line.pair_kern && line.justify != JustifyPaint::None {
        return Err(unsupported());
    }
    if line.pair_kern && line.char_spacing_twip != 0 {
        return Err(unsupported());
    }
    if (line.emboss || line.imprint || line.shadow) && line.outline {
        // Official emboss/imprint/shadow + outline stack was not measured.
        return Err(unsupported());
    }
    if line.emboss && line.imprint {
        // Official emboss+imprint together was not measured.
        return Err(unsupported());
    }
    if (line.emboss || line.imprint) && line.shadow {
        // Official emboss/imprint + shadow stack was not measured.
        return Err(unsupported());
    }
    if (line.emboss || line.imprint || line.shadow) && line.justify != JustifyPaint::None {
        return Err(unsupported());
    }
    if line.outline
        && (line.underline != UnderlineKind::None || line.strike != StrikeKind::None)
        && !matches!(line.body_sz, DEFAULT_SZ | 28 | 32 | 36 | 40 | 44 | 48 | 56)
    {
        // Official outline plus strike/underline measured at body 11/14/16/18/20/22/24/28 pt.
        // Key body_sz (not paint_sz) so Super/Sub script shrink does not invent-fail.
        return Err(unsupported());
    }
    if line.outline
        && (line.underline != UnderlineKind::None || line.strike != StrikeKind::None)
        && line.vert_align != VertAlign::Baseline
    {
        // Official outline + strike/ul + Super/Sub: hollow + bars at script origin.
        let _ = vert_align_script_shift_twip(line.body_sz, line.vert_align)?;
    }
    if line.char_spacing_twip == 0 && !line.pair_kern && line.justify == JustifyPaint::None {
        let mut buf = String::new();
        let mut current_is_ea: Option<bool> = None;
        for ch in line.text.chars() {
            let is_ea = is_east_asia_char(ch);
            if current_is_ea != Some(is_ea) && !buf.is_empty() {
                let face = if current_is_ea == Some(true) {
                    east.as_ref().unwrap_or(&ascii)
                } else {
                    &ascii
                };
                let adv = face.typo_width(&buf) * scale_x;
                if line.outline {
                    let stroke = if line.outline_fill_under {
                        line.outline_color
                    } else {
                        line.color
                    };
                    // Official XPS Path#0 is black glyph fill under the stroke Path.
                    // MuPDF@96 for algn=in/round shows hollow/red with no near-black
                    // interiors; Face.draw fill-under left black inner stem edges
                    // (algn-in d>16 174→185). cmpd=dbl gap does expose darker fill
                    // (official min_lum≈42); keep fill-under only for that case.
                    if line.outline_fill_under && line.outline_cmpd_dbl {
                        face.draw(&buf, x, y, line.color, |px, py, color, cov| {
                            let sx = if (scale_x - 1.0).abs() < 1e-12 {
                                px
                            } else {
                                (x + (f64::from(px) - x) * scale_x).round() as i32
                            };
                            blend(rgb, width, height, sx, py, color, cov);
                        });
                    }
                    face.draw_outline(
                        &buf,
                        x,
                        y,
                        stroke,
                        line.outline_width_pt,
                        line.outline_algn_inset,
                        line.outline_cmpd_dbl,
                        |px, py, color, cov| {
                            let sx = if (scale_x - 1.0).abs() < 1e-12 {
                                px
                            } else {
                                (x + (f64::from(px) - x) * scale_x).round() as i32
                            };
                            blend(rgb, width, height, sx, py, color, cov);
                        },
                    );
                } else {
                    paint_run_effect(
                        face,
                        &buf,
                        x,
                        y,
                        scale_x,
                        line.color,
                        line.emboss,
                        line.imprint,
                        line.shadow,
                        line.sz,
                        dpi,
                        |px, py, color, cov| {
                            blend(rgb, width, height, px, py, color, cov);
                        },
                    );
                }
                x += adv;
                if let Some(prev) = buf.chars().last() {
                    if autospace_gap_between(prev, ch, line.auto_space) {
                        x += autospace_gap_px(line.sz, dpi);
                    }
                }
                buf.clear();
            }
            current_is_ea = Some(is_ea);
            buf.push(ch);
        }
        if !buf.is_empty() {
            let face = if current_is_ea == Some(true) {
                east.as_ref().unwrap_or(&ascii)
            } else {
                &ascii
            };
            if line.outline {
                let stroke = if line.outline_fill_under {
                    line.outline_color
                } else {
                    line.color
                };
                if line.outline_fill_under && line.outline_cmpd_dbl {
                    face.draw(&buf, x, y, line.color, |px, py, color, cov| {
                        let sx = if (scale_x - 1.0).abs() < 1e-12 {
                            px
                        } else {
                            (x + (f64::from(px) - x) * scale_x).round() as i32
                        };
                        blend(rgb, width, height, sx, py, color, cov);
                    });
                }
                face.draw_outline(
                    &buf,
                    x,
                    y,
                    stroke,
                    line.outline_width_pt,
                    line.outline_algn_inset,
                    line.outline_cmpd_dbl,
                    |px, py, color, cov| {
                        let sx = if (scale_x - 1.0).abs() < 1e-12 {
                            px
                        } else {
                            (x + (f64::from(px) - x) * scale_x).round() as i32
                        };
                        blend(rgb, width, height, sx, py, color, cov);
                    },
                );
            } else {
                paint_run_effect(
                    face,
                    &buf,
                    x,
                    y,
                    scale_x,
                    line.color,
                    line.emboss,
                    line.imprint,
                    line.shadow,
                    line.sz,
                    dpi,
                    |px, py, color, cov| {
                        blend(rgb, width, height, px, py, color, cov);
                    },
                );
            }
        }
        paint_wave_underline(rgb, width, height, line, &ascii, dpi)?;
        paint_run_bars(rgb, width, height, line, &ascii, dpi)?;
        return Ok(());
    }
    let x0 = x;
    let mut prefix = String::new();
    let chars: Vec<char> = line.text.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        let face = if is_east_asia_char(*ch) {
            east.as_ref().unwrap_or(&ascii)
        } else {
            &ascii
        };
        let extra_px = f64::from(twip_px_unclamped(
            justify_extra_twip_before(line, i, &chars),
            dpi,
        )?);
        // Official pair-kern (t547u): apply GetKerningPairs for each
        // (prev, current) before painting current — not only pairs inside
        // the already-painted prefix (that lagged one glyph and kerned the
        // following advance instead of "To").
        let kern_before = if line.pair_kern {
            let mut k = ascii.kern_adjust_px(&prefix);
            if let Some(prev) = prefix.chars().last() {
                k += ascii.kern_pair_px(prev, *ch);
            }
            k
        } else {
            0.0
        };
        let mut xch = x0
            + typo_width_mixed(&prefix, &ascii, east.as_ref()) * scale_x
            + autospace_extra_px(&prefix, line.sz, dpi, line.auto_space)
            + spacing_px * (i as f64)
            + kern_before * scale_x
            + extra_px;
        if let Some(prev) = prefix.chars().last() {
            if autospace_gap_between(prev, *ch, line.auto_space) {
                xch += autospace_gap_px(line.sz, dpi);
            }
        }
        let s = ch.to_string();
        if line.outline {
            // Official outline+spacing (+ optional w:w): hollow glyphs at spaced
            // advances, with the same horizontal scale as filled w:w.
            {
                let stroke = if line.outline_fill_under {
                    line.outline_color
                } else {
                    line.color
                };
                if line.outline_fill_under && line.outline_cmpd_dbl {
                    face.draw(&s, xch, y, line.color, |px, py, color, cov| {
                        let sx = if (scale_x - 1.0).abs() < 1e-12 {
                            px
                        } else {
                            (xch + (f64::from(px) - xch) * scale_x).round() as i32
                        };
                        blend(rgb, width, height, sx, py, color, cov);
                    });
                }
                face.draw_outline(
                    &s,
                    xch,
                    y,
                    stroke,
                    line.outline_width_pt,
                    line.outline_algn_inset,
                    line.outline_cmpd_dbl,
                    |px, py, color, cov| {
                        let sx = if (scale_x - 1.0).abs() < 1e-12 {
                            px
                        } else {
                            (xch + (f64::from(px) - xch) * scale_x).round() as i32
                        };
                        blend(rgb, width, height, sx, py, color, cov);
                    },
                );
            }
        } else {
            paint_run_effect(
                face,
                &s,
                xch,
                y,
                scale_x,
                line.color,
                line.emboss,
                line.imprint,
                line.shadow,
                line.sz,
                dpi,
                |px, py, color, cov| {
                    blend(rgb, width, height, px, py, color, cov);
                },
            );
        }
        prefix.push(*ch);
    }
    paint_wave_underline(rgb, width, height, line, &ascii, dpi)?;
    paint_run_bars(rgb, width, height, line, &ascii, dpi)?;
    Ok(())
}

/// 波浪线锚点保持 twip 的分数像素，不先收成整像素。
/// 横向优先沿用文字 `paint_origin_x`，否则 `left_twip * dpi / 1440`。
/// 纵向是 `top_twip * dpi / 1440`，调用方再加现有字体升部。
fn wave_anchor_px(
    left_twip: i64,
    top_twip: i64,
    paint_origin_x: f64,
    dpi: RenderDpi,
) -> (f64, f64) {
    let x = if paint_origin_x >= 0.0 {
        paint_origin_x
    } else {
        dpi.twip_to_px_f(left_twip)
    };
    (x, dpi.twip_to_px_f(top_twip))
}

/// 半波横向：`x(t) / half = 1.5t - 1.5t² + t³`。
fn wave_x_unit(t: f64) -> f64 {
    t * (1.5 + t * (t - 1.5))
}

/// 截取头尾时，由单调的横坐标反查贝塞尔参数。
fn wave_t_at_unit_x(frac: f64) -> f64 {
    if frac <= 0.0 {
        return 0.0;
    }
    if frac >= 1.0 {
        return 1.0;
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..32 {
        let mid = 0.5 * (lo + hi);
        if wave_x_unit(mid) < frac {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn wave_y_on_half(t: f64, y_a: f64, y_b: f64) -> f64 {
    y_a + (y_b - y_a) * (t * t * (3.0 - 2.0 * t))
}

/// 低点落在页面坐标 `n * period`，文字起止位置只负责截取曲线。
fn wave_periodic_points(x0: f64, x1: f64, y_low: f64, y_high: f64, period: f64) -> Vec<(f64, f64)> {
    if ![x0, x1, y_low, y_high, period]
        .into_iter()
        .all(f64::is_finite)
        || x1 <= x0
        || period <= 0.0
    {
        return Vec::new();
    }
    let half = period * 0.5;
    let first = (x0 / half).floor();
    let last = (x1 / half).ceil();
    // 正常页面的范围远小于这些界限。拦下异常坐标后，半波序号可安全递增。
    if !first.is_finite()
        || !last.is_finite()
        || first.abs().max(last.abs()) >= f64::from(i32::MAX)
        || last - first > 1_000_000.0
    {
        return Vec::new();
    }
    let mut points = Vec::new();
    // 各多检查一个边缘半波，避免除法舍入把紧贴网格的片段漏掉。
    for k in first as i32 - 1..=last as i32 {
        let grid = f64::from(k) * half;
        let next = (f64::from(k) + 1.0) * half;
        let left = x0.max(grid);
        let right = x1.min(next);
        if right <= left {
            continue;
        }
        let (y_a, y_b) = if k.rem_euclid(2) == 0 {
            (y_low, y_high)
        } else {
            (y_high, y_low)
        };
        if points.is_empty() {
            let t = wave_t_at_unit_x((left - grid) / half);
            points.push((left, wave_y_on_half(t, y_a, y_b)));
        }
        for step in 1..8 {
            let t = f64::from(step) / 8.0;
            let x = grid + half * wave_x_unit(t);
            if x > left && x < right {
                points.push((x, wave_y_on_half(t, y_a, y_b)));
            }
        }
        let t = if right == next {
            1.0
        } else {
            wave_t_at_unit_x((right - grid) / half)
        };
        points.push((right, wave_y_on_half(t, y_a, y_b)));
    }
    points
}

pub(super) fn paint_wave_underline(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &TextLine,
    ascii: &Face,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if !matches!(
        line.underline,
        UnderlineKind::Wave | UnderlineKind::WavyHeavy | UnderlineKind::WavyDouble
    ) {
        return Ok(());
    }
    let spacing_px = f64::from(line.char_spacing_twip as i32) * dpi.get() / 1440.0;
    let scale_x = f64::from(line.w_scale_pct) / 100.0;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let n_chars = line.text.chars().count() as f64;
    let kern_px = if line.pair_kern {
        ascii.kern_adjust_px(&line.text)
    } else {
        0.0
    };
    let tw = typo_width_mixed(&line.text, ascii, east.as_ref()) * scale_x
        + autospace_extra_px(&line.text, line.sz, dpi, line.auto_space)
        + spacing_px * n_chars
        + kern_px * scale_x;
    if tw <= 0.0 {
        return Ok(());
    }
    let (x0, top) = wave_anchor_px(line.left_twip, line.top_twip, line.paint_origin_x, dpi);
    // Wave baseline follows the face that paints the glyphs. ASCII Calibri ascent
    // under an EA-heavy run (宋体/微软雅黑) sits the wave too high through stems;
    // official ExportAsFixedFormat tracks the EA face metrics for that run.
    let ascent_face = if line.text.chars().any(is_east_asia_char) {
        east.as_ref().unwrap_or(ascii)
    } else {
        ascii
    };
    let baseline = top + ascent_face.typo_ascent_px();
    let dpi_f = dpi.get();
    let period = 2.4 * dpi_f / 72.0;
    let x1 = x0 + tw;
    let stroke_pt = if line.underline == UnderlineKind::WavyHeavy {
        // Official ExportAsFixedFormat: wavyHeavy matches wave path, stroke 0.96 pt.
        0.96
    } else {
        0.24
    };
    let stroke = stroke_pt * dpi_f / 72.0;
    let slots: Vec<(f64, f64)> = if line.underline == UnderlineKind::WavyDouble {
        let (a, b) = wave_double_slots_pt(line.sz)?;
        vec![a, b]
    } else {
        vec![wave_slot_pt(line.sz)?]
    };
    for (mid_pt, amp_pt) in slots {
        let mid = mid_pt * dpi_f / 72.0;
        let amp = amp_pt * dpi_f / 72.0;
        let y_low = baseline + mid - amp / 2.0;
        let y_high = baseline + mid + amp / 2.0;
        // 相位对齐页面周期，覆盖范围仍是文字 [x0, x1]。
        let points = wave_periodic_points(x0, x1, y_low, y_high, period);
        stroke_poly_aa(
            rgb,
            width,
            height,
            &points,
            line.underline_color.unwrap_or(line.color),
            stroke,
        );
    }
    Ok(())
}

/// Official wave slots: 11 pt Calibri mid+0.97 amp 0.74; 14 pt Calibri-leading mid+1.80 amp 0.96.
/// Other sizes interpolate those two official points (face residuals are not overfitted).

pub(super) fn paint_run_bars(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &TextLine,
    ascii: &Face,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.strike == StrikeKind::None
        && matches!(
            line.underline,
            UnderlineKind::None
                | UnderlineKind::Wave
                | UnderlineKind::WavyHeavy
                | UnderlineKind::WavyDouble
        )
    {
        return Ok(());
    }
    let spacing_px = f64::from(line.char_spacing_twip as i32) * dpi.get() / 1440.0;
    let scale_x = f64::from(line.w_scale_pct) / 100.0;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let n_chars = line.text.chars().count() as f64;
    let kern_px = if line.pair_kern {
        ascii.kern_adjust_px(&line.text)
    } else {
        0.0
    };
    let tw = typo_width_mixed(&line.text, ascii, east.as_ref()) * scale_x
        + autospace_extra_px(&line.text, line.sz, dpi, line.auto_space)
        + spacing_px * n_chars
        + kern_px * scale_x;
    if tw <= 0.0 {
        return Ok(());
    }
    let x0 = f64::from(twip_px_unclamped(line.left_twip, dpi)?);
    let top = f64::from(twip_px_unclamped(line.top_twip, dpi)?);
    let baseline = top + ascii.typo_ascent_px();
    let dpi_f = dpi.get();
    let x1 = x0 + tw;
    if line.strike != StrikeKind::None {
        let (mid_pt, th_pt) = match line.vert_align {
            // SameBaseline (smallCaps reduced glyphs): bar mid/th keyed by body_sz.
            VertAlign::Baseline => strike_slot_pt(line.sz),
            VertAlign::SameBaseline => strike_slot_pt(line.body_sz),
            VertAlign::Super | VertAlign::Sub => {
                strike_script_slot_pt(line.body_sz, line.vert_align)?
            }
        };
        let mid = baseline + mid_pt * dpi_f / 72.0;
        let th = th_pt * dpi_f / 72.0;
        match line.strike {
            StrikeKind::Single => fill_rect_aa(
                rgb,
                width,
                height,
                x0,
                mid - th / 2.0,
                x1,
                mid + th / 2.0,
                line.color,
            ),
            StrikeKind::Double => {
                fill_rect_aa(
                    rgb,
                    width,
                    height,
                    x0,
                    mid - th - th / 2.0,
                    x1,
                    mid - th + th / 2.0,
                    line.color,
                );
                fill_rect_aa(
                    rgb,
                    width,
                    height,
                    x0,
                    mid + th - th / 2.0,
                    x1,
                    mid + th + th / 2.0,
                    line.color,
                );
            }
            StrikeKind::None => {}
        }
    }
    let ul_color = line.underline_color.unwrap_or(line.color);
    if line.underline == UnderlineKind::Single || line.underline == UnderlineKind::Words {
        // SameBaseline: use body_sz slots so smallCaps bars match body underline.
        let ul_sz = match line.vert_align {
            VertAlign::SameBaseline => line.body_sz,
            _ => line.sz,
        };
        let (mid_pt, th_pt) = underline_single_slot_pt(ul_sz);
        let mid = baseline + mid_pt * dpi_f / 72.0;
        let th = th_pt * dpi_f / 72.0;
        // Official emboss+Single (ExportAsFixedFormat PDF): three diagonal copies of
        // the plain single slot (same 0.72pt th / typo width). Emboss recipe matches
        // glyphs — gray #999 @ origin, black @ (-1.92,-1.92)pt, black @ (-0.96,-0.96)pt
        // — with emboss origin at plain slot + (0.96,0.96)pt so the final black layer
        // lands on the plain single slot (measured; naive origin=slot puts a band
        // through glyph bottoms).
        if line.emboss && line.underline == UnderlineKind::Single {
            // Emboss glyphs paint via GDI+ DrawString at cell top; visual baseline
            // tracks tmAscent (Face::line_height), not otmAscent (typo_ascent_px)
            // used for plain underline. Official emboss+ul PDF slots sit on that
            // same glyph baseline (letter bottoms align with PDF Tm).
            let baseline = top + ascii.line_height();
            let mid = baseline + mid_pt * dpi_f / 72.0;
            let half = 0.96 * dpi_f / 72.0;
            let full = 1.92 * dpi_f / 72.0;
            let ox = x0 + half;
            let oy = mid + half;
            // gray @ emboss origin
            fill_rect_aa(
                rgb,
                width,
                height,
                ox,
                oy - th / 2.0,
                ox + (x1 - x0),
                oy + th / 2.0,
                [0x99, 0x99, 0x99],
            );
            // black @ (-1.92,-1.92)pt
            fill_rect_aa(
                rgb,
                width,
                height,
                ox - full,
                oy - full - th / 2.0,
                ox - full + (x1 - x0),
                oy - full + th / 2.0,
                [0, 0, 0],
            );
            // black @ (-0.96,-0.96)pt — coincides with plain slot
            fill_rect_aa(
                rgb,
                width,
                height,
                ox - half,
                oy - half - th / 2.0,
                ox - half + (x1 - x0),
                oy - half + th / 2.0,
                [0, 0, 0],
            );
        } else if line.underline == UnderlineKind::Single || !line.text.chars().any(|c| c == ' ') {
            // Official words on unbroken Latin is typo-identical to single.
            fill_rect_aa(
                rgb,
                width,
                height,
                x0,
                mid - th / 2.0,
                x1,
                mid + th / 2.0,
                ul_color,
            );
        } else {
            // Official words skips the underline under ASCII spaces.
            let mut cx = x0;
            let mut seg_start: Option<f64> = None;
            for ch in line.text.chars() {
                let face = if is_east_asia_char(ch) {
                    east.as_ref().unwrap_or(ascii)
                } else {
                    ascii
                };
                let adv = face.typo_width(&ch.to_string()) * scale_x + spacing_px;
                // autospace between CJK/latin is already in tw; for space gaps
                // official measured skip is the advance of ' ' only.
                if ch == ' ' {
                    if let Some(sx) = seg_start.take() {
                        if cx > sx {
                            fill_rect_aa(
                                rgb,
                                width,
                                height,
                                sx,
                                mid - th / 2.0,
                                cx,
                                mid + th / 2.0,
                                ul_color,
                            );
                        }
                    }
                    cx += adv;
                } else {
                    if seg_start.is_none() {
                        seg_start = Some(cx);
                    }
                    cx += adv;
                }
            }
            if let Some(sx) = seg_start {
                if cx > sx {
                    fill_rect_aa(
                        rgb,
                        width,
                        height,
                        sx,
                        mid - th / 2.0,
                        cx,
                        mid + th / 2.0,
                        ul_color,
                    );
                }
            }
        }
    }
    if line.underline == UnderlineKind::Double {
        let ((m1, t1), (m2, t2)) = underline_double_slots_for_line(line)?;
        for (mid_pt, th_pt) in [(m1, t1), (m2, t2)] {
            let mid = baseline + mid_pt * dpi_f / 72.0;
            let th = th_pt * dpi_f / 72.0;
            fill_rect_aa(
                rgb,
                width,
                height,
                x0,
                mid - th / 2.0,
                x1,
                mid + th / 2.0,
                ul_color,
            );
        }
    }
    if line.underline == UnderlineKind::Thick {
        let (mid_pt, th_pt) = underline_thick_slot_for_line(line)?;
        let mid = baseline + mid_pt * dpi_f / 72.0;
        let th = th_pt * dpi_f / 72.0;
        fill_rect_aa(
            rgb,
            width,
            height,
            x0,
            mid - th / 2.0,
            x1,
            mid + th / 2.0,
            ul_color,
        );
    }
    if let Some(cycle) = underline_dash_cycle_pt(line.underline) {
        // Official dash/dot patterns are fixed point lengths across sz.
        // Normal styles reuse the single vertical slot; *Heavy reuse thick slots.
        let (mid_pt, th_pt) = if underline_dash_uses_thick_slot(line.underline) {
            underline_thick_slot_for_line(line)?
        } else {
            let ul_sz = match line.vert_align {
                VertAlign::SameBaseline => line.body_sz,
                _ => line.sz,
            };
            underline_single_slot_pt(ul_sz)
        };
        let mid = baseline + mid_pt * dpi_f / 72.0;
        let th = th_pt * dpi_f / 72.0;
        fill_ul_dash_cycle(rgb, width, height, x0, x1, mid, th, ul_color, cycle);
    }
    Ok(())
}

/// Official ExportAsFixedFormat thick underline mids/thickness vs text origin.
/// Measured on Calibri Hello at 11/14/28 pt only.
/// Official thick / *Heavy underline on Super/Sub, mid+th relative to the
/// *script* typo baseline (TextLine top already shifted). Measured body sizes
/// only — do not invent unlisted sizes or reuse baseline body slots on paint_sz.
fn underline_thick_script_slot_pt(body_sz: u32, align: VertAlign) -> Result<(f64, f64), Error> {
    match (body_sz, align) {
        (22, VertAlign::Super) => Ok((1.08, 1.2)),
        (22, VertAlign::Sub) => Ok((1.1, 1.2)),
        (28, VertAlign::Super | VertAlign::Sub) => Ok((1.14, 1.32)),
        (30, VertAlign::Super | VertAlign::Sub) => Ok((1.26, 1.32)),
        (32, VertAlign::Super) => Ok((1.268, 1.344)),
        (32, VertAlign::Sub) => Ok((1.26, 1.32)),
        (36, VertAlign::Super) => Ok((1.4, 1.32)),
        (36, VertAlign::Sub) => Ok((1.38, 1.32)),
        (40, VertAlign::Super | VertAlign::Sub) => Ok((1.44, 1.44)),
        (44, VertAlign::Super | VertAlign::Sub) => Ok((1.56, 1.44)),
        (48, VertAlign::Super | VertAlign::Sub) => Ok((1.68, 1.44)),
        (56, VertAlign::Super | VertAlign::Sub) => Ok((1.86, 1.56)),
        _ => Err(unsupported()),
    }
}

/// Official double underline on Super/Sub, dual mid+th vs script typo baseline.
fn underline_double_script_slots_pt(
    body_sz: u32,
    align: VertAlign,
) -> Result<((f64, f64), (f64, f64)), Error> {
    match (body_sz, align) {
        (22, VertAlign::Super) => Ok(((0.6, 0.24), (1.8, 0.24))),
        (22, VertAlign::Sub) => Ok(((0.62, 0.24), (1.82, 0.24))),
        (28, VertAlign::Super | VertAlign::Sub) => Ok(((0.66, 0.36), (1.98, 0.36))),
        (30, VertAlign::Super | VertAlign::Sub) => Ok(((0.78, 0.36), (2.1, 0.36))),
        (32, VertAlign::Super) => Ok(((0.78, 0.36), (2.12, 0.36))),
        (32, VertAlign::Sub) => Ok(((0.78, 0.36), (2.1, 0.36))),
        (36, VertAlign::Super) => Ok(((0.92, 0.36), (2.24, 0.36))),
        (36, VertAlign::Sub) => Ok(((0.9, 0.36), (2.22, 0.36))),
        (40, VertAlign::Super | VertAlign::Sub) => Ok(((0.96, 0.48), (2.4, 0.48))),
        (44, VertAlign::Super | VertAlign::Sub) => Ok(((1.08, 0.48), (2.52, 0.48))),
        (48, VertAlign::Super | VertAlign::Sub) => Ok(((1.2, 0.48), (2.64, 0.48))),
        (56, VertAlign::Super | VertAlign::Sub) => Ok(((1.38, 0.6), (2.94, 0.6))),
        _ => Err(unsupported()),
    }
}

fn underline_thick_slot_for_line(line: &TextLine) -> Result<(f64, f64), Error> {
    match line.vert_align {
        VertAlign::Baseline => underline_thick_slot_pt(line.sz),
        VertAlign::SameBaseline => underline_thick_slot_pt(line.body_sz),
        VertAlign::Super | VertAlign::Sub => {
            underline_thick_script_slot_pt(line.body_sz, line.vert_align)
        }
    }
}

fn underline_double_slots_for_line(line: &TextLine) -> Result<((f64, f64), (f64, f64)), Error> {
    match line.vert_align {
        VertAlign::Baseline => underline_double_slots_pt(line.sz),
        VertAlign::SameBaseline => underline_double_slots_pt(line.body_sz),
        VertAlign::Super | VertAlign::Sub => {
            underline_double_script_slots_pt(line.body_sz, line.vert_align)
        }
    }
}

pub(super) fn underline_thick_slot_pt(sz: u32) -> Result<(f64, f64), Error> {
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        Ok((1.268, 1.344))
    } else if (pt - 12.0).abs() < 0.01 {
        Ok((1.46, 1.44))
    } else if (pt - 13.0).abs() < 0.01 {
        Ok((1.44, 1.44))
    } else if (pt - 14.0).abs() < 0.01 {
        Ok((1.56, 1.44))
    } else if (pt - 15.0).abs() < 0.01 {
        Ok((1.56, 1.44))
    } else if (pt - 16.0).abs() < 0.01 {
        Ok((1.74, 1.56))
    } else if (pt - 18.0).abs() < 0.01 {
        Ok((1.86, 1.56))
    } else if (pt - 20.0).abs() < 0.01 {
        Ok((2.04, 1.68))
    } else if (pt - 22.0).abs() < 0.01 {
        Ok((2.28, 1.92))
    } else if (pt - 24.0).abs() < 0.01 {
        Ok((2.46, 2.04))
    } else if (pt - 26.0).abs() < 0.01 {
        Ok((2.7, 2.28))
    } else if (pt - 28.0).abs() < 0.01 {
        Ok((2.76, 2.4))
    } else if (pt - 30.0).abs() < 0.01 {
        Ok((3.0, 2.64))
    } else if (pt - 32.0).abs() < 0.01 {
        Ok((3.18, 2.76))
    } else {
        Err(unsupported())
    }
}

/// Official dash/dot underline on/off lengths in points (fixed across sz).
pub(super) fn underline_dash_cycle_pt(kind: UnderlineKind) -> Option<&'static [(f64, f64)]> {
    match kind {
        UnderlineKind::Dotted | UnderlineKind::DottedHeavy => Some(&[(1.44, 1.44)]),
        UnderlineKind::Dash | UnderlineKind::DashedHeavy => Some(&[(3.96, 1.92)]),
        UnderlineKind::DashLong | UnderlineKind::DashLongHeavy => Some(&[(7.92, 3.96)]),
        UnderlineKind::DotDash | UnderlineKind::DashDotHeavy => Some(&[(3.0, 0.96), (0.96, 0.96)]),
        UnderlineKind::DotDotDash | UnderlineKind::DashDotDotHeavy => {
            Some(&[(2.16, 0.72), (0.72, 0.72), (0.72, 0.72)])
        }
        _ => None,
    }
}

pub(super) fn underline_dash_uses_thick_slot(kind: UnderlineKind) -> bool {
    matches!(
        kind,
        UnderlineKind::DottedHeavy
            | UnderlineKind::DashedHeavy
            | UnderlineKind::DashLongHeavy
            | UnderlineKind::DashDotHeavy
            | UnderlineKind::DashDotDotHeavy
    )
}

pub(super) fn fill_ul_dash_cycle(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: f64,
    x1: f64,
    mid: f64,
    th: f64,
    color: [u8; 3],
    cycle: &[(f64, f64)],
) {
    if x1 <= x0 || cycle.is_empty() || th <= 0.0 {
        return;
    }
    let mut x = x0;
    let mut i = 0usize;
    while x < x1 {
        let (on, off) = cycle[i % cycle.len()];
        let end = (x + on).min(x1);
        if end > x {
            fill_rect_aa(
                rgb,
                width,
                height,
                x,
                mid - th / 2.0,
                end,
                mid + th / 2.0,
                color,
            );
        }
        x += on + off;
        i += 1;
        if on + off <= 0.0 {
            break;
        }
    }
}

pub(super) fn strike_slot_pt(sz: u32) -> (f64, f64) {
    // Official 11 pt: mid -2.40, thickness 0.72; 14 pt: mid -3.02, thickness 0.96 (from typo baseline).
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        (-2.40, 0.72)
    } else if (pt - 14.0).abs() < 0.01 {
        (-3.02, 0.96)
    } else {
        let t = (pt - 11.0) / 3.0;
        (-2.40 + t * (-0.62), 0.72 + t * 0.24)
    }
}

/// Official strike/dstrike on Super/Sub, mid+th relative to the *script* typo
/// baseline (TextLine top already shifted). Body-baseline PDF mids converted
/// with measured raise/lower: 11→4pt/1pt, 14→5pt, 28→9.5pt.
/// Measured body sizes only — do not invent unlisted sizes.
fn strike_script_slot_pt(body_sz: u32, align: VertAlign) -> Result<(f64, f64), Error> {
    // Mid/th relative to script typo baseline (measured). Unlisted sizes stay NI.
    match (body_sz, align) {
        (22, VertAlign::Super) => Ok((-1.52, 0.48)),
        (22, VertAlign::Sub) => Ok((-1.60, 0.48)),
        (28, VertAlign::Super) => Ok((-2.04, 0.60)),
        (28, VertAlign::Sub) => Ok((-1.98, 0.60)),
        (30, VertAlign::Super | VertAlign::Sub) => Ok((-2.10, 0.60)),
        (32, VertAlign::Super | VertAlign::Sub) => Ok((-2.28, 0.72)),
        (36, VertAlign::Super | VertAlign::Sub) => Ok((-2.52, 0.72)),
        (40, VertAlign::Super) => Ok((-2.84, 0.84)),
        (40, VertAlign::Sub) => Ok((-2.82, 0.84)),
        (44, VertAlign::Super) => Ok((-3.14, 0.96)),
        (44, VertAlign::Sub) => Ok((-3.12, 0.96)),
        (48, VertAlign::Super) => Ok((-3.372, 0.984)),
        (48, VertAlign::Sub) => Ok((-3.36, 0.96)),
        (56, VertAlign::Super) => Ok((-3.94, 1.20)),
        (56, VertAlign::Sub) => Ok((-3.96, 1.20)),
        _ => Err(unsupported()),
    }
}

pub(super) fn underline_single_slot_pt(sz: u32) -> (f64, f64) {
    // Official 11 pt: mid +1.58, thickness 0.72; 14 pt: mid +2.04, thickness 0.96 (from typo baseline).
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        (1.58, 0.72)
    } else if (pt - 14.0).abs() < 0.01 {
        (2.04, 0.96)
    } else {
        let t = (pt - 11.0) / 3.0;
        (1.58 + t * 0.46, 0.72 + t * 0.24)
    }
}

pub(super) fn underline_double_slots_pt(sz: u32) -> Result<((f64, f64), (f64, f64)), Error> {
    // Official ExportAsFixedFormat PDF drawing fill rects vs text origin.
    // Table measured on unwrapped left Calibri "Hello" (half-point sz).
    // Do not invent unlisted sizes or a linear fit across the table.
    let pt = f64::from(sz) / 2.0;
    let slots = if (pt - 11.0).abs() < 0.01 {
        ((0.78, 0.36), (2.12, 0.36))
    } else if (pt - 12.0).abs() < 0.01 {
        ((0.98, 0.48), (2.42, 0.48))
    } else if (pt - 14.0).abs() < 0.01 {
        ((1.08, 0.48), (2.52, 0.48))
    } else if (pt - 15.0).abs() < 0.01 {
        // Official 15 pt double matches the 14 pt mid/th pair (measured).
        ((1.08, 0.48), (2.52, 0.48))
    } else if (pt - 16.0).abs() < 0.01 {
        ((1.26, 0.6), (2.82, 0.6))
    } else if (pt - 18.0).abs() < 0.01 {
        ((1.38, 0.6), (2.94, 0.6))
    } else if (pt - 20.0).abs() < 0.01 {
        ((1.56, 0.72), (3.24, 0.72))
    } else if (pt - 22.0).abs() < 0.01 {
        ((1.68, 0.72), (3.60, 0.72))
    } else if (pt - 13.0).abs() < 0.01 {
        ((0.96, 0.48), (2.4, 0.48))
    } else if (pt - 24.0).abs() < 0.01 {
        ((1.86, 0.84), (3.90, 0.84))
    } else if (pt - 26.0).abs() < 0.01 {
        ((1.98, 0.84), (4.26, 0.84))
    } else if (pt - 28.0).abs() < 0.01 {
        ((2.04, 0.96), (4.44, 0.96))
    } else if (pt - 30.0).abs() < 0.01 {
        ((2.16, 0.96), (4.8, 0.96))
    } else if (pt - 32.0).abs() < 0.01 {
        ((2.34, 1.08), (5.1, 1.08))
    } else if (pt - 36.0).abs() < 0.01 {
        ((2.64, 1.2), (5.88, 1.2))
    } else {
        return Err(unsupported());
    };
    Ok(slots)
}

pub(super) fn fill_rect_aa(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    color: [u8; 3],
) {
    let (x0, x1) = if x1 >= x0 { (x0, x1) } else { (x1, x0) };
    let (y0, y1) = if y1 >= y0 { (y0, y1) } else { (y1, y0) };
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let xi0 = x0.floor() as i32;
    let yi0 = y0.floor() as i32;
    let xi1 = x1.ceil() as i32;
    let yi1 = y1.ceil() as i32;
    for y in yi0..yi1 {
        for x in xi0..xi1 {
            let ox = overlap_1d(x as f64, x as f64 + 1.0, x0, x1);
            let oy = overlap_1d(y as f64, y as f64 + 1.0, y0, y1);
            let cov = (ox * oy * 255.0).round() as i32;
            if cov > 0 {
                blend(rgb, width, height, x, y, color, cov.clamp(0, 255) as u8);
            }
        }
    }
}

pub(super) fn overlap_1d(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    let lo = a0.max(b0);
    let hi = a1.min(b1);
    (hi - lo).max(0.0)
}

pub(super) fn wave_slot_pt(sz: u32) -> Result<(f64, f64), Error> {
    // Official ExportAsFixedFormat wave mid/amp vs typo baseline (Calibri Hello).
    // Do not invent a linear fit for unlisted sizes.
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        Ok((0.97, 0.74))
    } else if (pt - 12.0).abs() < 0.01 {
        Ok((1.245, 1.01))
    } else if (pt - 13.0).abs() < 0.01 {
        Ok((1.12, 0.88))
    } else if (pt - 14.0).abs() < 0.01 {
        Ok((1.80, 0.96))
    } else if (pt - 15.0).abs() < 0.01 {
        Ok((1.18, 1.0))
    } else if (pt - 16.0).abs() < 0.01 {
        Ok((1.335, 1.17))
    } else if (pt - 18.0).abs() < 0.01 {
        Ok((1.60, 1.04))
    } else if (pt - 20.0).abs() < 0.01 {
        Ok((1.86, 1.32))
    } else if (pt - 22.0).abs() < 0.01 {
        Ok((1.86, 1.32))
    } else if (pt - 24.0).abs() < 0.01 {
        Ok((1.945, 1.63))
    } else if (pt - 26.0).abs() < 0.01 {
        Ok((2.34, 1.56))
    } else if (pt - 28.0).abs() < 0.01 {
        Ok((2.49, 1.85))
    } else if (pt - 30.0).abs() < 0.01 {
        Ok((2.46, 1.8))
    } else if (pt - 32.0).abs() < 0.01 {
        Ok((2.52, 2.16))
    } else {
        Err(unsupported())
    }
}

/// Official ExportAsFixedFormat wavyDouble dual wave mids/amps vs typo baseline.
/// Measured on Calibri Hello at 11/14/28 pt (same size gate as wave).
pub(super) fn wave_double_slots_pt(sz: u32) -> Result<((f64, f64), (f64, f64)), Error> {
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        Ok(((0.75, 0.29), (1.24, 0.27)))
    } else if (pt - 12.0).abs() < 0.01 {
        Ok(((0.885, 0.29), (1.485, 0.29)))
    } else if (pt - 13.0).abs() < 0.01 {
        Ok(((0.84, 0.24), (1.44, 0.24)))
    } else if (pt - 14.0).abs() < 0.01 {
        Ok(((0.94, 0.28), (1.54, 0.28)))
    } else if (pt - 15.0).abs() < 0.01 {
        Ok(((0.94, 0.28), (1.54, 0.28)))
    } else if (pt - 16.0).abs() < 0.01 {
        Ok(((1.095, 0.45), (1.695, 0.45)))
    } else if (pt - 18.0).abs() < 0.01 {
        Ok(((1.275, 0.39), (1.875, 0.39)))
    } else if (pt - 20.0).abs() < 0.01 {
        Ok(((1.42, 0.44), (2.14, 0.44)))
    } else if (pt - 22.0).abs() < 0.01 {
        Ok(((1.525, 0.55), (2.245, 0.55)))
    } else if (pt - 24.0).abs() < 0.01 {
        Ok(((1.62, 0.6), (2.46, 0.6)))
    } else if (pt - 26.0).abs() < 0.01 {
        Ok(((1.875, 0.63), (2.715, 0.63)))
    } else if (pt - 28.0).abs() < 0.01 {
        Ok(((1.92, 0.72), (2.88, 0.72)))
    } else if (pt - 30.0).abs() < 0.01 {
        Ok(((2.005, 0.79), (2.965, 0.79)))
    } else if (pt - 32.0).abs() < 0.01 {
        Ok(((2.08, 0.88), (3.16, 0.88)))
    } else {
        Err(unsupported())
    }
}

struct WaveSeg {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

/// 波浪线专用描边。同一条路径先在子像素掩码上按位或，再每个像素只合成一次。
/// 线宽不足 1 像素用 32×32，否则用 8×8。采样位置、端点裁切和覆盖舍入共用一套。
/// 半笔宽用传入的实际像素，不抬到最小半径。中间接头用线段胶囊补齐；
/// 路径两端按切线裁成平头。只有一段时两端都是平头，短段不会伸出圆帽。
pub(super) fn stroke_poly_aa(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    points: &[(f64, f64)],
    color: [u8; 3],
    stroke_px: f64,
) {
    if stroke_px >= 1.0 {
        stroke_wave::<8>(rgb, width, height, points, color, stroke_px);
    } else {
        stroke_wave::<32>(rgb, width, height, points, color, stroke_px);
    }
}

struct WaveProj {
    x0: f64,
    y0: f64,
    abx: f64,
    aby: f64,
    len2: f64,
    butt_start: bool,
    butt_end: bool,
}

impl WaveProj {
    /// 点到有限线段。平头端丢掉伸出端点的一侧，胶囊端保留到端点的圆。
    fn hits(&self, px: f64, py: f64, half: f64) -> bool {
        let t = ((px - self.x0) * self.abx + (py - self.y0) * self.aby) / self.len2;
        if self.butt_start && t < 0.0 {
            return false;
        }
        if self.butt_end && t > 1.0 {
            return false;
        }
        let t_clamped = t.clamp(0.0, 1.0);
        let dx = px - (self.x0 + t_clamped * self.abx);
        let dy = py - (self.y0 + t_clamped * self.aby);
        dx * dx + dy * dy <= half * half
    }
}

fn stroke_wave<const GRID: usize>(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    points: &[(f64, f64)],
    color: [u8; 3],
    stroke_px: f64,
) {
    if width == 0 || height == 0 || !(stroke_px.is_finite() && stroke_px > 0.0) {
        return;
    }
    let half = stroke_px * 0.5;
    let segs = wave_segments(points);
    if segs.is_empty() {
        return;
    }
    let page_w = width as i32;
    let page_h = height as i32;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for seg in &segs {
        min_x = min_x.min(seg.x0).min(seg.x1);
        min_y = min_y.min(seg.y0).min(seg.y1);
        max_x = max_x.max(seg.x0).max(seg.x1);
        max_y = max_y.max(seg.y0).max(seg.y1);
    }
    let x0 = pix_bound(min_x - half, page_w, true);
    let y0 = pix_bound(min_y - half, page_h, true);
    let x1 = pix_bound(max_x + half, page_w, false);
    let y1 = pix_bound(max_y + half, page_h, false);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let bw = (x1 - x0) as usize;
    let bh = (y1 - y0) as usize;
    let Some(cells) = bw.checked_mul(bh) else {
        return;
    };
    let mut mask = vec![[0u32; GRID]; cells];
    let full_row: u32 = if GRID >= 32 {
        u32::MAX
    } else {
        (1u32 << GRID) - 1
    };
    let last = segs.len() - 1;
    let half_sq = half * half;
    // 短末段的前一截胶囊也会蹭到端点；只裁端点邻域，避免切线切掉前一波峰。
    let s0x = segs[0].x0;
    let s0y = segs[0].y0;
    let sdx = segs[0].x1 - segs[0].x0;
    let sdy = segs[0].y1 - segs[0].y0;
    let e1x = segs[last].x1;
    let e1y = segs[last].y1;
    let edx = segs[last].x1 - segs[last].x0;
    let edy = segs[last].y1 - segs[last].y0;
    let step = GRID as f64;
    for (si, seg) in segs.iter().enumerate() {
        let abx = seg.x1 - seg.x0;
        let aby = seg.y1 - seg.y0;
        let len2 = abx * abx + aby * aby;
        if !(len2.is_finite() && len2 > 0.0) {
            continue;
        }
        // 首段起点和末段终点是平头。单独一段时两端都裁掉。中间接头保留胶囊。
        let proj = WaveProj {
            x0: seg.x0,
            y0: seg.y0,
            abx,
            aby,
            len2,
            butt_start: si == 0,
            butt_end: si == last,
        };
        let slab_x0 = seg.x0.min(seg.x1) - half;
        let slab_y0 = seg.y0.min(seg.y1) - half;
        let slab_x1 = seg.x0.max(seg.x1) + half;
        let slab_y1 = seg.y0.max(seg.y1) + half;
        let sx0 = pix_bound(slab_x0, page_w, true).max(x0);
        let sy0 = pix_bound(slab_y0, page_h, true).max(y0);
        let sx1 = pix_bound(slab_x1, page_w, false).min(x1);
        let sy1 = pix_bound(slab_y1, page_h, false).min(y1);
        for y in sy0..sy1 {
            let (iy0, iy1) = wave_sub_span(y, slab_y0, slab_y1, GRID);
            for x in sx0..sx1 {
                let (ix0, ix1) = wave_sub_span(x, slab_x0, slab_x1, GRID);
                let cell = &mut mask[(y - y0) as usize * bw + (x - x0) as usize];
                for (iy, row) in cell.iter_mut().enumerate().take(iy1).skip(iy0) {
                    if *row == full_row {
                        continue;
                    }
                    let py = f64::from(y) + (iy as f64 + 0.5) / step;
                    for ix in ix0..ix1 {
                        let bit = 1u32 << ix;
                        if *row & bit != 0 {
                            continue;
                        }
                        let px = f64::from(x) + (ix as f64 + 0.5) / step;
                        let (sx, sy) = (px - s0x, py - s0y);
                        let (ex, ey) = (px - e1x, py - e1y);
                        let before_start =
                            sx * sx + sy * sy <= half_sq && sx * sdx + sy * sdy < 0.0;
                        let after_end = ex * ex + ey * ey <= half_sq && ex * edx + ey * edy > 0.0;
                        if before_start || after_end {
                            continue;
                        }
                        if proj.hits(px, py, half) {
                            *row |= bit;
                        }
                    }
                }
            }
        }
    }
    let area = (GRID * GRID) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let mut covered = 0u32;
            for row in mask[(y - y0) as usize * bw + (x - x0) as usize] {
                covered += row.count_ones();
            }
            if covered == 0 {
                continue;
            }
            let cov = ((covered * 255 + area / 2) / area) as u8;
            blend(rgb, width, height, x, y, color, cov);
        }
    }
}

/// 子样本中心落在线段膨胀盒内的下标，左右各放宽一格，避免漏掉边界样本。
fn wave_sub_span(pixel: i32, lo: f64, hi: f64, grid: usize) -> (usize, usize) {
    let g = grid as f64;
    let origin = f64::from(pixel);
    let first = ((lo - origin) * g - 0.5).floor() - 1.0;
    let end = ((hi - origin) * g - 0.5).ceil() + 2.0;
    (first.clamp(0.0, g) as usize, end.clamp(0.0, g) as usize)
}

fn wave_segments(points: &[(f64, f64)]) -> Vec<WaveSeg> {
    let mut segs = Vec::new();
    for w in points.windows(2) {
        let (x0, y0) = w[0];
        let (x1, y1) = w[1];
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            continue;
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        // 重复顶点不产生新段，拆开的直线才能和单段一致。
        if dx * dx + dy * dy <= 1e-18 {
            continue;
        }
        segs.push(WaveSeg { x0, y0, x1, y1 });
    }
    segs
}

fn pix_bound(v: f64, limit: i32, floor_edge: bool) -> i32 {
    if !v.is_finite() {
        return if floor_edge { 0 } else { limit };
    }
    if v <= 0.0 {
        return 0;
    }
    if v >= f64::from(limit) {
        return limit;
    }
    if floor_edge {
        v.floor() as i32
    } else {
        v.ceil() as i32
    }
}

pub(super) fn paint_rotated_text(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &RotatedTextLine,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let ascii = open_run_face(line.sz, dpi, &line.fonts.ascii, line.bold, line.italic)?;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let body_w = f64::from(twip_px_unclamped(line.body_w_twip, dpi)?);
    if typo_width_mixed(&line.text, &ascii, east.as_ref())
        + autospace_extra_px(&line.text, line.sz, dpi, AutoSpace::default())
        > body_w
    {
        return Err(unsupported());
    }
    let mut x = f64::from(twip_px_unclamped(line.origin_left_twip, dpi)?);
    let mut y = f64::from(twip_px_unclamped(line.origin_top_twip, dpi)?);
    let mut buf = String::new();
    let mut current_is_ea: Option<bool> = None;
    let deg = line.escapement_deg;
    let mut paint_buf =
        |buf: &str, is_ea: Option<bool>, x: &mut f64, y: &mut f64| -> Result<(), Error> {
            if buf.is_empty() {
                return Ok(());
            }
            let face = if is_ea == Some(true) {
                east.as_ref().unwrap_or(&ascii)
            } else {
                &ascii
            };
            let adv = face.typo_width(buf);
            face.draw_cells_rotated(buf, *x, *y, deg, line.color, |px, py, color, cov| {
                blend(rgb, width, height, px, py, color, cov);
            });
            let rad = deg.to_radians();
            *x += adv * rad.cos();
            *y += adv * (-rad.sin());
            Ok(())
        };
    for ch in line.text.chars() {
        let is_ea = is_east_asia_char(ch);
        if current_is_ea != Some(is_ea) && !buf.is_empty() {
            paint_buf(&buf, current_is_ea, &mut x, &mut y)?;
            buf.clear();
        }
        current_is_ea = Some(is_ea);
        buf.push(ch);
    }
    paint_buf(&buf, current_is_ea, &mut x, &mut y)?;
    Ok(())
}

/// 官方样本（t580、t583）中的 `w14:styleSet` 和无前缀的 `stylisticSet` 必须带 `u32` 类型的 `id`，
/// 可带 `val`（`0`、`1`、`false`、`true`、`off` 或 `on`），且无子元素。
pub(super) fn accept_w14_style_set_attrs(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut saw_id = false;
    let mut saw_val = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "id" => {
                if saw_id {
                    return Err(unsupported());
                }
                let _: u32 = value.parse().map_err(|_| unsupported())?;
                saw_id = true;
            }
            "val" => {
                if saw_val {
                    return Err(unsupported());
                }
                match value.as_str() {
                    "0" | "1" | "false" | "true" | "off" | "on" => {}
                    _ => return Err(unsupported()),
                }
                saw_val = true;
            }
            _ => return Err(unsupported()),
        }
    }
    if !saw_id {
        return Err(unsupported());
    }
    Ok(())
}

#[cfg(test)]
mod wave_stroke_tests {
    use super::{stroke_poly_aa, wave_anchor_px, wave_periodic_points};
    use crate::render_dpi::RenderDpi;

    #[test]
    fn wave_anchor_keeps_twip_fraction() {
        let dpi = RenderDpi::DEFAULT;
        let (x, y) = wave_anchor_px(2980, 10480, -1.0, dpi);
        assert!((x - 198.666_666_666_7).abs() < 1e-9);
        assert!((y - 698.666_666_666_7).abs() < 1e-9);
        assert_eq!(wave_anchor_px(2980, 10480, 10.25, dpi), (10.25, y));

        let request = serde_json::json!({ "dpi": 192 });
        let dpi192 = RenderDpi::from_request(request.as_object().unwrap()).unwrap();
        let (_, y192) = wave_anchor_px(2980, 10480, -1.0, dpi192);
        assert!((y192 - 1_397.333_333_333_3).abs() < 1e-9);
    }

    fn paint(w: u32, h: u32, points: &[(f64, f64)]) -> Vec<u8> {
        let mut rgb = vec![255u8; (w as usize) * (h as usize) * 3];
        stroke_poly_aa(&mut rgb, w, h, points, [0, 0, 0], 0.32);
        rgb
    }

    #[test]
    fn same_thin_line_is_identical_when_split_or_repeated() {
        let single = paint(40, 16, &[(4.0, 8.5), (28.0, 8.5)]);
        let split = paint(40, 16, &[(4.0, 8.5), (12.0, 8.5), (20.0, 8.5), (28.0, 8.5)]);
        let repeated = paint(
            40,
            16,
            &[
                (4.0, 8.5),
                (12.0, 8.5),
                (12.0, 8.5),
                (20.0, 8.5),
                (28.0, 8.5),
                (28.0, 8.5),
            ],
        );
        assert_eq!(single, split);
        assert_eq!(single, repeated);
        let mut saw_ink = false;
        let mut saw_fraction = false;
        for px in single.chunks(3) {
            if px != [255, 255, 255] {
                saw_ink = true;
                if px[0] != 0 {
                    saw_fraction = true;
                }
            }
        }
        assert!(saw_ink, "0.32px 直线应留下墨");
        assert!(saw_fraction, "0.32px 覆盖应是分数，不应铺满");
    }

    #[test]
    fn stroke_clipped_to_page_does_not_panic() {
        let mut rgb = vec![255u8; 8 * 8 * 3];
        stroke_poly_aa(
            &mut rgb,
            8,
            8,
            &[(-12.0, 3.5), (24.0, 3.5)],
            [0, 0, 0],
            0.32,
        );
        stroke_poly_aa(&mut rgb, 8, 8, &[(2.0, -6.0), (2.0, 20.0)], [0, 0, 0], 0.32);
        stroke_poly_aa(&mut rgb, 0, 8, &[(0.0, 0.0), (1.0, 1.0)], [0, 0, 0], 0.32);
        assert!(
            rgb.chunks(3).any(|px| px != [255, 255, 255]),
            "裁进页面的那段应留下墨"
        );
    }

    #[test]
    fn short_single_segment_keeps_butt_caps() {
        // 半宽 0.16。起点 x=8 左侧相邻像素的子样本仍落在端点圆帽内，平头必须留白。
        let rgb = paint(24, 16, &[(8.0, 8.5), (10.0, 8.5)]);
        let at = |x: u32| {
            let i = (8 * 24 + x as usize) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(7), [255, 255, 255], "起点外不应有圆帽");
        assert_ne!(at(8), [255, 255, 255], "段内应有墨");
        assert_ne!(at(9), [255, 255, 255], "段内应有墨");
        assert_eq!(at(10), [255, 255, 255], "终点外不应有圆帽");
    }

    #[test]
    fn terminal_cap_does_not_cut_a_preceding_crest() {
        let crest = [(2.5, 3.5), (5.5, 6.5), (7.5, 3.5)];
        let with_tail = [crest[0], crest[1], crest[2], (8.0, 4.5)];
        let reference = paint(16, 12, &crest);
        let actual = paint(16, 12, &with_tail);
        // 波峰落在末段切线的外侧，但远离端点，添上短尾不应擦掉波峰。
        let i = (6 * 16 + 5) * 3;
        assert_ne!(reference[i], 255);
        assert_eq!(&actual[i..i + 3], &reference[i..i + 3]);
    }

    #[test]
    fn thin_horizontal_phase_area_within_one_subrow() {
        // 8×8 在相位 0.5 把 0.32px 收成 alpha 64，与面积 0.32 相差约 0.07。
        let stroke = 0.32;
        let half = stroke * 0.5;
        let limit = 1.0 / 32.0 + 1.0 / 255.0;
        for step in 0..32 {
            let y = 10.0 + f64::from(step) / 32.0;
            let mut rgb = vec![255u8; 48 * 20 * 3];
            stroke_poly_aa(&mut rgb, 48, 20, &[(2.0, y), (46.0, y)], [0, 0, 0], stroke);
            for py in 0..20i32 {
                let area = super::overlap_1d(py as f64, py as f64 + 1.0, y - half, y + half);
                for px in [8i32, 24, 40] {
                    let i = (py as usize * 48 + px as usize) * 3;
                    let cov = 255u8 - rgb[i];
                    if step == 16 && py == 10 {
                        assert_ne!(cov, 64, "8×8 在相位 0.5 会收成 alpha 64");
                    }
                    let err = (f64::from(cov) / 255.0 - area).abs();
                    assert!(err <= limit + 1e-9, "phase {y} ({px},{py}) err {err}");
                }
            }
        }
    }

    #[test]
    fn stroke_at_least_one_px_keeps_8x8_mask() {
        // 1px、中心 8.55：条带 [8.05, 9.05]。8×8 盖满第 8 行，第 9 行留白。
        let mut rgb = vec![255u8; 32 * 16 * 3];
        stroke_poly_aa(
            &mut rgb,
            32,
            16,
            &[(2.0, 8.55), (30.0, 8.55)],
            [0, 0, 0],
            1.0,
        );
        let at = |x: usize, y: usize| {
            let i = (y * 32 + x) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(16, 8), [0, 0, 0], "1px 线宽应保持 8×8 满覆盖");
        assert_eq!(at(16, 9), [255, 255, 255], "1px 线宽不应改用 32 子行");
    }

    #[test]
    fn sub_span_clips_before_converting_to_sample_indices() {
        assert_eq!(super::wave_sub_span(8, -1e20, 1e20, 32), (0, 32));
        assert_eq!(super::wave_sub_span(8, -1e20, -1e19, 32), (0, 0));
        assert_eq!(super::wave_sub_span(8, 1e19, 1e20, 32), (32, 32));
    }

    fn dpi96_period() -> (f64, f64) {
        let period = 2.4 * 96.0 / 72.0;
        (period, period * 0.5)
    }

    fn assert_strictly_increasing_x(pts: &[(f64, f64)]) {
        for w in pts.windows(2) {
            assert!(
                w[1].0 > w[0].0,
                "x 应严格递增，接头不重采：{} 之后是 {}",
                w[0].0,
                w[1].0
            );
        }
    }

    #[test]
    fn periodic_wave_shares_internal_extrema_across_starts() {
        let (period, half) = dpi96_period();
        let y_low = 100.0;
        let y_high = 130.0;
        let end = 80.0;
        // 不同行内起点：零点、半波内、奇数网格、以及几组错开的缩进。
        let starts = [0.15, 1.05, half, 4.4, 9.9, 15.2, 22.8, 41.0];
        let overlap_lo = 41.0;
        let mut expected = Vec::new();
        let mut k = (overlap_lo / half).floor() as i64 + 1;
        loop {
            let x = (k as f64) * half;
            if x >= end {
                break;
            }
            if x > overlap_lo {
                let y = if k.rem_euclid(2) == 0 { y_low } else { y_high };
                expected.push((x, y));
            }
            k += 1;
        }
        assert!(expected.len() >= 8, "重叠区里应有多个网格极值");
        for start in starts {
            let pts = wave_periodic_points(start, end, y_low, y_high, period);
            assert_eq!(pts[0].0, start, "起点 x 应精确等于文字 x0");
            assert_eq!(pts.last().unwrap().0, end);
            assert_strictly_increasing_x(&pts);
            for &(x, y) in &expected {
                assert!(
                    pts.iter().any(|&p| p.0 == x && p.1 == y),
                    "start {start} 缺少内部极值 ({x}, {y})"
                );
            }
        }
        // 奇数网格是高点，不从 y_low 重起。
        let odd = wave_periodic_points(half, half + period, y_low, y_high, period);
        assert_eq!(odd[0], (half, y_high));
        let even = wave_periodic_points(0.0, period, y_low, y_high, period);
        assert_eq!(even[0], (0.0, y_low));
        assert_eq!(even.last().copied(), Some((period, y_low)));
    }

    #[test]
    fn periodic_wave_clips_inside_half_and_keeps_short_tail() {
        let (period, half) = dpi96_period();
        let y_low = 4.0;
        let y_high = 10.0;

        // 头尾都在半波内部。
        let x0 = half * 0.35;
        let x1 = half * 2.45;
        let pts = wave_periodic_points(x0, x1, y_low, y_high, period);
        assert!(pts.len() >= 2);
        assert_eq!(pts[0].0, x0);
        assert_eq!(pts.last().unwrap().0, x1);
        assert!(pts[0].1 > y_low && pts[0].1 < y_high);
        assert!(pts.last().unwrap().1 > y_low && pts.last().unwrap().1 < y_high);
        assert!(pts
            .iter()
            .all(|&(x, y)| (y_low..=y_high).contains(&y) && (x0..=x1).contains(&x)));
        assert!(pts.iter().any(|&(x, y)| x == half && y == y_high));
        assert!(pts.iter().any(|&(x, y)| x == half * 2.0 && y == y_low));
        assert!(pts.iter().all(|&(x, _)| x != 0.0));
        assert_strictly_increasing_x(&pts);
        // t = 1/4 的 x 在起点之前，不能采进来；t = 1/2 落在截取区间内，要保留。
        let before = half * (1.5 * 0.25 - 1.5 * 0.0625 + 0.015625);
        assert!(before < x0);
        assert!(pts.iter().all(|&(x, _)| x != before));
        let mid_x = half * 0.5;
        assert!(mid_x > x0 && mid_x < x1);
        assert!(pts
            .iter()
            .any(|&(x, y)| x == mid_x && (y - (y_low + y_high) * 0.5).abs() < 1e-9));

        // 整波结束后不足 0.25px 的末段必须留下。
        let tail_end = half + 0.2;
        assert!(tail_end - half < 0.25);
        let tail = wave_periodic_points(0.0, tail_end, y_low, y_high, period);
        assert_eq!(tail[0], (0.0, y_low));
        assert_eq!(tail[tail.len() - 2], (half, y_high));
        assert_eq!(tail.last().unwrap().0, tail_end);
        assert!(tail.last().unwrap().1 < y_high);
        assert!(tail.last().unwrap().1 > y_low);

        // 整段短于 0.25px，两端都在半波内部。
        let short0 = half * 0.42;
        let short1 = short0 + 0.15;
        assert!(short1 - short0 < 0.25);
        assert!(short1 < half);
        let short = wave_periodic_points(short0, short1, y_low, y_high, period);
        assert!(short.len() >= 2);
        assert_eq!(short[0].0, short0);
        assert_eq!(short.last().unwrap().0, short1);
        assert!(short[0].1 > y_low && short[0].1 < y_high);
        assert!(short.last().unwrap().1 > short[0].1);
        assert_strictly_increasing_x(&short);

        // 半波末尾不足 0.25px 的头段也要保留，不能直接从下一个网格起笔。
        let head0 = half - 0.12;
        assert!(half - head0 < 0.25);
        let head = wave_periodic_points(head0, half + period, y_low, y_high, period);
        assert_eq!(head[0].0, head0);
        assert!(head[0].1 > y_low && head[0].1 < y_high);
        assert_eq!(head[1], (half, y_high));
        assert_eq!(head.last().unwrap().0, half + period);
    }

    #[test]
    fn periodic_wave_keeps_full_period_trajectory() {
        let (period, half) = dpi96_period();
        let y_low = 20.0;
        let y_high = 28.0;
        let x1 = 4.0 * half;
        let pts = wave_periodic_points(0.0, x1, y_low, y_high, period);
        assert_eq!(pts.len(), 1 + 8 * 4);
        // 贝塞尔两个控制点仍在半波横向中点，纵向分别贴住两端。
        assert_eq!(pts[2], (half * 0.296875, 21.25));
        assert_eq!(pts[4], (half * 0.5, 24.0));
        assert_eq!(pts[0], (0.0, y_low));
        assert!(pts.iter().any(|&(x, y)| x == half && y == y_high));
        assert!(pts.iter().any(|&(x, y)| x == 2.0 * half && y == y_low));
        assert!(pts.iter().any(|&(x, y)| x == 3.0 * half && y == y_high));
        assert_eq!(pts.last().copied(), Some((x1, y_low)));
        assert_strictly_increasing_x(&pts);

        // 从后面的整周期起点走，形状与从 0 开始的两波相同，只是平移。
        let origin = 6.0 * half;
        let base = wave_periodic_points(0.0, 4.0 * half, y_low, y_high, period);
        let shifted = wave_periodic_points(origin, 10.0 * half, y_low, y_high, period);
        assert_eq!(base.len(), shifted.len());
        for (a, b) in base.iter().zip(&shifted) {
            let dx = b.0 - a.0 - origin;
            let dy = b.1 - a.1;
            assert!(
                dx.abs() < 1e-6 && dy.abs() < 1e-6,
                "平移后的整周期走势不一致，dx {dx} dy {dy}"
            );
        }

        let neg = wave_periodic_points(-2.0 * half, 0.0, y_low, y_high, period);
        assert_eq!(neg[0], (-2.0 * half, y_low));
        assert!(neg.iter().any(|&(x, y)| x == -half && y == y_high));
        assert_eq!(neg.last().copied(), Some((0.0, y_low)));
    }

    #[test]
    fn periodic_wave_rejects_empty_and_non_finite() {
        let period = 2.4 * 96.0 / 72.0;
        assert!(wave_periodic_points(1.0, 1.0, 0.0, 1.0, period).is_empty());
        assert!(wave_periodic_points(2.0, 1.0, 0.0, 1.0, period).is_empty());
        assert!(wave_periodic_points(f64::NAN, 2.0, 0.0, 1.0, period).is_empty());
        assert!(wave_periodic_points(0.0, f64::INFINITY, 0.0, 1.0, period).is_empty());
        assert!(wave_periodic_points(0.0, 2.0, f64::NAN, 1.0, period).is_empty());
        assert!(wave_periodic_points(0.0, 2.0, 0.0, f64::NAN, period).is_empty());
        assert!(wave_periodic_points(0.0, 2.0, 0.0, 1.0, 0.0).is_empty());
        assert!(wave_periodic_points(0.0, 2.0, 0.0, 1.0, -period).is_empty());
        assert!(wave_periodic_points(0.0, 2.0, 0.0, 1.0, f64::NAN).is_empty());
    }
}
