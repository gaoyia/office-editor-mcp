fn run_rpr(para: &Element) -> Option<&Element> {
    para.element_children()
        .find(|el| el.local_name() == "r" && el.child_by_local("t").is_some())?
        .child_by_local("rPr")
}

fn sp_prst(sp: &Element) -> Option<&str> {
    sp.child_by_local("spPr")?
        .child_by_local("prstGeom")?
        .attr("prst")
}

/// OOXML presetShapeDefinitions `ellipse` text rect width:
/// `il = wd2 * 29289 / 100000` → content width = w/√2.
/// Official PowerPoint (t325/t544 seq badges): that width (minus bodyPr
/// lIns/rIns) forces "01" to wrap; wrapped lines still use the full shape
/// height minus tIns/bIns (centers ~32px apart inside the 58px badge), so
/// only the horizontal inset from the preset rect is applied here.
fn ellipse_text_box(x: i32, y: i32, w: i32, h: i32) -> Option<(i32, i32, i32, i32)> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let il = (i64::from(w) * 29_289) / 200_000;
    let tw = i64::from(w).checked_sub(il.saturating_mul(2))?;
    if tw <= 0 {
        return None;
    }
    Some((x.checked_add(il as i32)?, y, tw as i32, h))
}

fn paint_tx(
    pkg: &Package,
    part: &str,
    sp: &Element,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) {
    let Some(tx) = sp.child_by_local("txBody") else {
        return;
    };
    let (x, y, w, h) = if sp_prst(sp) == Some("ellipse") {
        match ellipse_text_box(x, y, w, h) {
            Some(box_) => box_,
            None => return,
        }
    } else {
        (x, y, w, h)
    };
    let body = tx.child_by_local("bodyPr");
    let inset = |name: &str, default: i64| {
        body.and_then(|el| el.attr(name))
            .and_then(|raw| raw.parse().ok())
            .map(|v| emu_px(v, dpi))
            .unwrap_or_else(|| emu_px(default, dpi))
    };
    let left = x + inset("lIns", 91_440);
    let top = y + inset("tIns", 45_720);
    let right = x + w - inset("rIns", 91_440);
    let bottom = y + h - inset("bIns", 45_720);
    let inner_w = right - left;
    let inner_h = bottom - top;
    if inner_w <= 0 || inner_h <= 0 {
        return;
    }
    let anchor = body.and_then(|el| el.attr("anchor")).unwrap_or("t");
    let wrap_none = body.and_then(|el| el.attr("wrap")) == Some("none");
    let default_color = style_font_rgba(pkg, part, sp);
    let mut lines: Vec<TextLine> = Vec::new();
    let paras: Vec<&Element> = tx
        .element_children()
        .filter(|el| el.local_name() == "p")
        .collect();
    let allow_autonum = paras.len() == 1;
    for para in paras {
        lines.extend(para_lines(
            pkg,
            part,
            para,
            dpi,
            default_color,
            tx.child_by_local("lstStyle"),
            allow_autonum,
        ));
    }
    paint_text_block(
        &lines, left, top, right, bottom, anchor, wrap_none, rgb, width, height,
    );
}

fn wrap_line_pieces(line: &TextLine, left: i32, right: i32, wrap_none: bool) -> Vec<String> {
    let line_left = f64::from(left) + line.margin_left;
    let line_w = (f64::from(right) - line_left).max(0.0);
    let first_x = (line_left + line.first_indent).max(f64::from(left));
    let left_align = line.align != "ctr" && line.align != "r";
    let hang_bullet = left_align && !line.hang_bullet.is_empty() && first_x + 0.5 < line_left;
    let first_w = if hang_bullet || !left_align {
        line_w
    } else {
        (f64::from(right) - first_x).max(0.0)
    };
    if wrap_none {
        vec![line.text.clone()]
    } else if (first_w - line_w).abs() < 0.01 {
        wrap_text(&line.text, line_w.max(1.0), |piece| piece_width(line, piece))
    } else {
        wrap_text_first(&line.text, first_w.max(1.0), line_w.max(1.0), |piece| {
            piece_width(line, piece)
        })
    }
}

fn paint_text_block(
    lines: &[TextLine],
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    anchor: &str,
    wrap_none: bool,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    if lines.is_empty() {
        return;
    }
    let inner_w = right - left;
    let inner_h = bottom - top;
    if inner_w <= 0 || inner_h <= 0 {
        return;
    }
    // Official ellipse badges (t544): wrap first, then vertical ctr/b use the
    // wrapped line count * line_em. Counting only pre-wrap paras left "01"
    // clipped after the ellipse text-rect forced a wrap.
    let wrapped_lines: Vec<Vec<String>> = lines
        .iter()
        .map(|line| wrap_line_pieces(line, left, right, wrap_none))
        .collect();
    let mut block = 0.0;
    for (line, wrapped) in lines.iter().zip(&wrapped_lines) {
        let em = line_em(line);
        let n = wrapped.len().max(1) as f64;
        block += line.space_before + em * n + line.space_after;
    }
    let mut cursor_y = match anchor {
        "ctr" => f64::from(top) + (f64::from(inner_h) - block) / 2.0,
        "b" => f64::from(bottom) - block,
        _ => f64::from(top),
    };
    for (line, wrapped) in lines.iter().zip(&wrapped_lines) {
        let em = line_em(line);
        if em <= 0.0 && line.space_before <= 0.0 && line.space_after <= 0.0 {
            continue;
        }
        cursor_y += line.space_before;
        let line_left = f64::from(left) + line.margin_left;
        let line_w = (f64::from(right) - line_left).max(0.0);
        let first_x = (line_left + line.first_indent).max(f64::from(left));
        let left_align = line.align != "ctr" && line.align != "r";
        let hang_bullet = left_align && !line.hang_bullet.is_empty() && first_x + 0.5 < line_left;
        for (index, piece) in wrapped.iter().enumerate() {
            if index > 0 {
                cursor_y += em;
            }
            let tw = piece_width(line, piece);
            let indent = if index == 0 { first_x - line_left } else { 0.0 };
            let cursor_x = match line.align.as_str() {
                "ctr" => line_left + indent + (line_w - indent - tw) / 2.0,
                "r" => f64::from(right) - tw,
                _ if hang_bullet => line_left,
                _ => line_left + indent,
            };
            let mut line_ascent = typo_line_ascent(line, piece);
            if index == 0 && hang_bullet {
                line_ascent = line_ascent.max(typo_line_ascent(line, &line.hang_bullet));
                paint_line_text(
                    line,
                    &line.hang_bullet,
                    first_x,
                    cursor_y,
                    line_ascent,
                    rgb,
                    width,
                    height,
                );
            }
            paint_line_text(
                line,
                piece,
                cursor_x,
                cursor_y,
                line_ascent,
                rgb,
                width,
                height,
            );
        }
        cursor_y += em;
        cursor_y += line.space_after;
    }
}

struct TextLine {
    text: String,
    px: f32,
    bold: bool,
    italic: bool,
    color: [u8; 3],
    latin: String,
    ea: String,
    cs: String,
    sym: String,
    lang: String,
    align: String,
    space_before: f64,
    space_after: f64,
    margin_left: f64,
    first_indent: f64,
    hang_bullet: String,
    alpha: u8,
    spc_px: f64,
    small_cap_px: f32,
    small_cap: Vec<bool>,
    baseline_dy: f64,
}

fn roman_uc(n: u32) -> Option<String> {
    if !(1..=3999).contains(&n) {
        return None;
    }
    let vals = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut n = n;
    let mut out = String::new();
    for (v, s) in vals {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    Some(out)
}

fn format_bu_autonum(typ: &str, n: u32) -> Option<String> {
    // Official typo-prepend (no added space) on a short unwrapped single-para
    // text box: arabicPeriod "1.Hello", arabicPlain "1Hello", romanUcPeriod
    // "I.Hello"; startAt is that number. Other types and multi-para packing
    // were not typo-identical to those literals and are not invented.
    match typ {
        "arabicPeriod" => Some(format!("{n}.")),
        "arabicPlain" => Some(format!("{n}")),
        "romanUcPeriod" => Some(format!("{}.", roman_uc(n)?)),
        _ => None,
    }
}

fn ppr_has_bu_autonum(ppr: Option<&Element>) -> bool {
    ppr.is_some_and(|el| el.element_children().any(|c| c.local_name() == "buAutoNum"))
}

fn bu_autonum_prefix(ppr: Option<&Element>) -> Option<String> {
    let ppr = ppr?;
    let mut typ = None;
    let mut start = 1u32;
    let mut saw = false;
    for child in ppr.element_children() {
        match child.local_name() {
            "buAutoNum" => {
                if saw || child.element_children().next().is_some() {
                    return None;
                }
                saw = true;
                let mut typ_seen = false;
                let mut start_seen = false;
                for (name, value) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    match local {
                        "type" => {
                            if typ_seen || value.is_empty() {
                                return None;
                            }
                            typ_seen = true;
                            typ = Some(value.clone());
                        }
                        "startAt" => {
                            if start_seen {
                                return None;
                            }
                            start_seen = true;
                            start = value.parse().ok()?;
                            if start == 0 {
                                return None;
                            }
                        }
                        _ => return None,
                    }
                }
                typ.as_ref()?;
            }
            "buFont" => {
                if child.element_children().next().is_some() {
                    return None;
                }
                let mut typeface = None;
                for (name, value) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    if local != "typeface" || typeface.is_some() {
                        return None;
                    }
                    typeface = Some(value.as_str());
                }
                if typeface != Some("Calibri") {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if !saw {
        return None;
    }
    format_bu_autonum(typ.as_deref()?, start)
}

fn bullet_char_prefix(ppr: Option<&Element>) -> Option<String> {
    // Official buChar on a short unwrapped text-box Hello is typo-identical
    // to painting that one character immediately before the run text.
    // buFont typeface=Calibri was a no-op versus the run font.
    let ppr = ppr?;
    let mut ch = None;
    for child in ppr.element_children() {
        match child.local_name() {
            "buChar" => {
                if ch.is_some() || child.element_children().next().is_some() {
                    return None;
                }
                let Some(raw) = child.attr("char") else {
                    return None;
                };
                if raw.chars().count() != 1 {
                    return None;
                }
                for (name, _) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    if local != "char" {
                        return None;
                    }
                }
                ch = Some(raw.to_string());
            }
            "buFont" => {
                if child.element_children().next().is_some() {
                    return None;
                }
                let mut typeface = None;
                for (name, value) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    if local != "typeface" || typeface.is_some() {
                        return None;
                    }
                    typeface = Some(value.as_str());
                }
                if typeface != Some("Calibri") {
                    return None;
                }
            }
            _ => return None,
        }
    }
    ch
}

fn typo_ppr_lvl(ppr: Option<&Element>) -> Option<u32> {
    match ppr.and_then(|el| el.attr("lvl")) {
        None => Some(0),
        Some(raw) => raw.parse().ok().filter(|&n| n <= 3),
    }
}

fn lst_lvl_ppr<'a>(lst: Option<&'a Element>, ppr: Option<&Element>) -> Option<&'a Element> {
    // Official typo: pPr lvl="n" uses lstStyle lvl{n+1}pPr. Measured n = 0..=3.
    let lvl = typo_ppr_lvl(ppr)?;
    lst.and_then(|el| el.child_by_local(&format!("lvl{}pPr", lvl + 1)))
}

fn lst_lvl_def_rpr<'a>(lst: Option<&'a Element>, ppr: Option<&Element>) -> Option<&'a Element> {
    lst_lvl_ppr(lst, ppr).and_then(|el| el.child_by_local("defRPr"))
}

fn typo_para_indent(ppr: Option<&Element>, lst: Option<&Element>, dpi: RenderDpi) -> (f64, f64) {
    let p_mar = ppr.and_then(|el| el.attr("marL"));
    let p_ind = ppr.and_then(|el| el.attr("indent"));
    let (mar, ind) = if p_mar.is_some() || p_ind.is_some() {
        // Explicit pPr attrs win, including marL="0" over the default
        // level indent.
        (
            p_mar.and_then(|raw| raw.parse().ok()).unwrap_or(0),
            p_ind.and_then(|raw| raw.parse().ok()).unwrap_or(0),
        )
    } else if let Some(lp) = lst_lvl_ppr(lst, ppr) {
        let l_mar = lp.attr("marL");
        let l_ind = lp.attr("indent");
        if l_mar.is_some() {
            // Official typo: lstStyle level marL, and indent when present
            // (half hanging), replaces the default n×0.5" indent. A level
            // pPr that only writes indent is unmeasured and is not inherited.
            (
                l_mar.and_then(|raw| raw.parse().ok()).unwrap_or(0),
                l_ind.and_then(|raw| raw.parse().ok()).unwrap_or(0),
            )
        } else {
            typo_default_lvl_indent(ppr)
        }
    } else {
        typo_default_lvl_indent(ppr)
    };
    let margin_left = emu_f(mar, dpi);
    let mut first_indent = emu_f(ind, dpi);
    // Official first line is clamped so it does not start left of the
    // text-box inset: negative indent alone is typo-identical to flush.
    if first_indent < -margin_left {
        first_indent = -margin_left;
    }
    (margin_left, first_indent)
}

fn typo_default_lvl_indent(ppr: Option<&Element>) -> (i64, i64) {
    // Official typo without an explicit marL/indent: pPr lvl="n" for
    // measured n=1,2,3 starts at n×0.5" (457200 emu), even with no lstStyle.
    match typo_ppr_lvl(ppr) {
        Some(lvl) if (1..=3).contains(&lvl) => (i64::from(lvl) * 457_200, 0),
        _ => (0, 0),
    }
}

fn para_lines(
    pkg: &Package,
    part: &str,
    para: &Element,
    dpi: RenderDpi,
    default_color: Option<([u8; 3], u8)>,
    lst: Option<&Element>,
    allow_autonum: bool,
) -> Vec<TextLine> {
    let ppr = para.child_by_local("pPr");
    let align = ppr
        .and_then(|el| el.attr("algn"))
        .unwrap_or("l")
        .to_string();
    let space_before = para_spc_px(ppr, "spcBef", dpi);
    let space_after = para_spc_px(ppr, "spcAft", dpi);
    let (margin_left, first_indent) = typo_para_indent(ppr, lst, dpi);
    let mut lines = Vec::new();
    // Official typo-prepend of buChar (no added space) on a short unwrapped
    // text-box line that is not hanging. Official buChar + hanging paints the
    // bullet at the hang origin and the body at marL, not typo-prepend.
    // Measured single-para buAutoNum is typo-prepended the same way as a
    // flush buChar; hanging autonum packing is not invented.
    let hanging = first_indent < 0.0;
    let hang_bullet = if hanging && !ppr_has_bu_autonum(ppr) {
        bullet_char_prefix(ppr).unwrap_or_default()
    } else {
        String::new()
    };
    let mut text = if !hang_bullet.is_empty() {
        String::new()
    } else if allow_autonum {
        bu_autonum_prefix(ppr)
            .or_else(|| bullet_char_prefix(ppr))
            .unwrap_or_default()
    } else if ppr_has_bu_autonum(ppr) {
        String::new()
    } else {
        bullet_char_prefix(ppr).unwrap_or_default()
    };
    let mut rpr: Option<&Element> = None;
    let mut flush = |text: &mut String, rpr: &mut Option<&Element>| {
        if text.trim().is_empty() {
            text.clear();
            *rpr = None;
            return;
        }
        lines.push(text_line(
            std::mem::take(text),
            rpr.take(),
            align.clone(),
            dpi,
            pkg,
            part,
            default_color,
            typo_def_rpr(ppr, lst),
        ));
    };
    for child in para.element_children() {
        match child.local_name() {
            "r" | "fld" => {
                if let Some(t) = child.child_by_local("t") {
                    if rpr.is_none() {
                        // Official pPr defRPr, then lstStyle lvl{n+1}pPr
                        // defRPr for measured pPr lvl="n" (n = 0..=3), is
                        // typo-identical to the same attributes on a:rPr
                        // when the run has no rPr. A partial run rPr still
                        // wins on attributes it writes, including explicit
                        // off values; missing sz, solidFill, latin, cap,
                        // baseline, spc, b, or i are filled from that same
                        // defRPr (official typo-identical to the completed
                        // rPr). Official lstStyle defPPr defRPr was a no-op
                        // and is not invented. Missing run ea is filled
                        // from that same defRPr (official typo-identical
                        // to the completed rPr). cs / sym remain unmeasured.
                        rpr = child
                            .child_by_local("rPr")
                            .or_else(|| ppr.and_then(|el| el.child_by_local("defRPr")))
                            .or_else(|| lst_lvl_def_rpr(lst, ppr));
                    }
                    text.push_str(&t.text_content());
                }
            }
            "br" => flush(&mut text, &mut rpr),
            _ => {}
        }
    }
    flush(&mut text, &mut rpr);
    if let Some(first) = lines.first_mut() {
        first.space_before = space_before;
        first.margin_left = margin_left;
        first.first_indent = first_indent;
        first.hang_bullet = hang_bullet;
    }
    if let Some(last) = lines.last_mut() {
        last.space_after = space_after;
        last.margin_left = margin_left;
    }
    for line in lines.iter_mut().skip(1) {
        line.margin_left = margin_left;
        line.first_indent = 0.0;
    }
    lines
}

#[cfg(test)]
fn para_line(pkg: &Package, part: &str, para: &Element, dpi: RenderDpi) -> Option<TextLine> {
    para_lines(pkg, part, para, dpi, None, None, false)
        .into_iter()
        .next()
}

fn typo_def_rpr<'a>(ppr: Option<&'a Element>, lst: Option<&'a Element>) -> Option<&'a Element> {
    ppr.and_then(|el| el.child_by_local("defRPr"))
        .or_else(|| lst_lvl_def_rpr(lst, ppr))
}

fn typo_rpr_attr<'a>(
    rpr: Option<&'a Element>,
    fallback: Option<&'a Element>,
    name: &str,
) -> Option<&'a str> {
    rpr.and_then(|el| el.attr(name))
        .or_else(|| fallback.and_then(|el| el.attr(name)))
}

fn typo_rpr_child<'a>(
    rpr: Option<&'a Element>,
    fallback: Option<&'a Element>,
    name: &str,
) -> Option<&'a Element> {
    rpr.and_then(|el| el.child_by_local(name))
        .or_else(|| fallback.and_then(|el| el.child_by_local(name)))
}

fn typo_typeface(rpr: Option<&Element>, fallback: Option<&Element>, slot: &str) -> String {
    let face = typeface(rpr, slot);
    if face.is_empty() {
        typeface(fallback, slot)
    } else {
        face
    }
}

fn text_line(
    text: String,
    rpr: Option<&Element>,
    align: String,
    dpi: RenderDpi,
    pkg: &Package,
    part: &str,
    default_color: Option<([u8; 3], u8)>,
    fallback: Option<&Element>,
) -> TextLine {
    // Official typo: missing run sz / solidFill / latin / cap / baseline /
    // spc / b / i / ea are filled from pPr defRPr or lstStyle lvl1pPr
    // defRPr (not defPPr). Present run attributes still win, including
    // explicit off values (b=0, i=0, cap=none, spc=0) and an explicit
    // run ea. Official typo of a short unwrapped 你好: no run rPr, or a
    // run rPr that omits ea, plus defRPr ea is typo-identical to the
    // same ea on a:rPr (微软雅黑 / 黑体). cs / sym remain unmeasured.
    let sz = typo_rpr_attr(rpr, fallback, "sz")
        .and_then(|raw| raw.parse::<f32>().ok())
        .unwrap_or(1800.0);
    let bold = typo_rpr_attr(rpr, fallback, "b").is_some_and(|v| v == "1" || v == "true");
    let italic = typo_rpr_attr(rpr, fallback, "i").is_some_and(|v| v == "1" || v == "true");
    let cap = typo_rpr_attr(rpr, fallback, "cap").unwrap_or("");
    let (color, alpha) = typo_rpr_child(rpr, fallback, "solidFill")
        .and_then(|fill| solid_fill_rgba(pkg, part, fill))
        .or(default_color)
        .unwrap_or(([0, 0, 0], 255));
    let sz_raw = typo_rpr_attr(rpr, fallback, "sz").unwrap_or("");
    // Official rPr spc (hundredths of a point) on a short unwrapped 18 pt
    // text-box Hello is typo-advance plus that spacing after each character
    // except the last. spc=0 is a no-op. Measured negative values down to
    // -300 match the same typo-advance. Official -600 already diverges, and
    // -1200 is typo-identical to -2400, so collapsing/inverted advances are
    // not invented.
    let spc_px = typo_rpr_attr(rpr, fallback, "spc")
        .and_then(|raw| raw.parse::<f64>().ok())
        .and_then(|val| {
            if val >= 0.0 {
                Some(val)
            } else if val >= -300.0
                && (sz_raw == "1800" || (sz_raw.is_empty() && (sz - 1800.0).abs() < f32::EPSILON))
            {
                Some(val)
            } else {
                None
            }
        })
        .map(|val| dpi.pt_to_px_font(val / 100.0))
        .unwrap_or(0.0);
    // Official cap=small on a short unwrapped Calibri text box at measured
    // sizes 11/14/18/24/36 pt (sz=1100/1400/1800/2400/3600): already-uppercase
    // ASCII stays the run size; lowercase ASCII becomes uppercase at 80% of
    // the run size on the run typo baseline. Wrap, non-ASCII, digits/punct,
    // other sizes, or combos are not invented.
    const MEASURED_SMALL_CAP_SZ: &[&str] = &["1100", "1400", "1800", "2400", "3600"];
    let apply_small = cap == "small"
        && MEASURED_SMALL_CAP_SZ.contains(&sz_raw)
        && !bold
        && !italic
        && spc_px == 0.0
        && text.chars().all(|ch| ch.is_ascii_alphabetic());
    let small_cap = if apply_small {
        text.chars().map(|ch| ch.is_ascii_lowercase()).collect()
    } else {
        Vec::new()
    };
    let small_cap_px = if apply_small {
        dpi.pt_to_px_font(f64::from(sz) / 100.0 * 0.8) as f32
    } else {
        0.0
    };
    let text = if cap == "all" || apply_small {
        text.to_uppercase()
    } else {
        text
    };
    // Official non-zero a:rPr/@baseline on a short unwrapped Calibri text box
    // at measured sizes 11/14/18/24/36 pt (sz=1100/1400/1800/2400/3600) and
    // |val| 1000-50000 paints at round(sz*2/3) hundredths, then shifts by
    // -round(val/100000 * pt * 96/72) pixels. For a negative val, official
    // is 1 px less down than that when the rounded offset is not 0.
    // val 0 and ±1 are official no-ops. Official vertAlign superscript and
    // subscript on the 18 pt fixture were no-ops. Wrap, other sizes, or
    // combos are not invented.
    let baseline = typo_rpr_attr(rpr, fallback, "baseline").and_then(|raw| raw.parse::<i32>().ok());
    const MEASURED_BASELINE_SZ: &[&str] = &["1100", "1400", "1800", "2400", "3600"];
    let apply_baseline = cap.is_empty()
        && !apply_small
        && MEASURED_BASELINE_SZ.contains(&sz_raw)
        && !bold
        && !italic
        && spc_px == 0.0
        && text.chars().all(|ch| ch.is_ascii_alphabetic())
        && baseline.is_some_and(|val| {
            let abs = val.unsigned_abs();
            (1000..=50000).contains(&abs)
        });
    let (px, baseline_dy) = if apply_baseline {
        let val = baseline.unwrap() as f64;
        let pt = f64::from(sz) / 100.0;
        let mut dy = -(val / 100000.0 * pt * 96.0 / 72.0).round();
        if val < 0.0 && dy > 0.0 {
            dy -= 1.0;
        }
        let two3 = (f64::from(sz) * 2.0 / 3.0).round() / 100.0;
        (dpi.pt_to_px_font(two3) as f32, dy)
    } else {
        (dpi.pt_to_px_font((sz / 100.0) as f64) as f32, 0.0)
    };
    TextLine {
        text,
        px,
        bold,
        italic,
        color,
        latin: typo_typeface(rpr, fallback, "latin"),
        ea: typo_typeface(rpr, fallback, "ea"),
        cs: typeface(rpr, "cs"),
        sym: typeface(rpr, "sym"),
        lang: rpr.and_then(|el| el.attr("lang")).unwrap_or("").to_string(),
        align,
        space_before: 0.0,
        space_after: 0.0,
        margin_left: 0.0,
        first_indent: 0.0,
        hang_bullet: String::new(),
        alpha,
        spc_px,
        small_cap_px,
        small_cap,
        baseline_dy,
    }
}

/// 斜体只走已有的单元格字体路径，普通字形仍走原来的 `open_named`，以免改掉已画出的非斜体文字。
fn open_slide_face(line: &TextLine, name: &str) -> Option<Face> {
    open_slide_face_px(line, name, line.px)
}

fn open_slide_face_px(line: &TextLine, name: &str, px: f32) -> Option<Face> {
    if line.italic {
        Face::open_cell(px, line.bold, true, name)
    } else {
        Face::open_named(px, line.bold, name)
    }
}

fn char_px(line: &TextLine, index: usize) -> f32 {
    if line.small_cap_px > 0.0 && line.small_cap.get(index).copied().unwrap_or(false) {
        line.small_cap_px
    } else {
        line.px
    }
}

fn piece_start(line: &TextLine, piece: &str) -> usize {
    if line.small_cap.is_empty() || piece.is_empty() {
        return 0;
    }
    let full: Vec<char> = line.text.chars().collect();
    let part: Vec<char> = piece.chars().collect();
    if part.len() > full.len() {
        return 0;
    }
    full.windows(part.len())
        .position(|window| window == part.as_slice())
        .unwrap_or(0)
}

fn sized_spans(line: &TextLine, text: &str) -> Vec<(String, String, f32)> {
    let start = piece_start(line, text);
    let mut out: Vec<(String, String, f32)> = Vec::new();
    for (offset, ch) in text.chars().enumerate() {
        let name = span_name(line, ch);
        let px = char_px(line, start + offset);
        if let Some((prev_name, buf, prev_px)) = out.last_mut() {
            if prev_name == &name && (*prev_px - px).abs() < f32::EPSILON {
                buf.push(ch);
                continue;
            }
        }
        out.push((name, ch.to_string(), px));
    }
    out
}

fn para_spc_px(ppr: Option<&Element>, name: &str, dpi: RenderDpi) -> f64 {
    let Some(ppr) = ppr else {
        return 0.0;
    };
    let Some(spc) = ppr.child_by_local(name) else {
        return 0.0;
    };
    let Some(pts) = spc.child_by_local("spcPts") else {
        return 0.0;
    };
    let Ok(val) = pts.attr("val").unwrap_or("").parse::<f64>() else {
        return 0.0;
    };
    // spcPts 是百分之一磅；24 磅 = 2400。
    dpi.pt_to_px_font(val / 100.0)
}

fn typeface(rpr: Option<&Element>, slot: &str) -> String {
    rpr.and_then(|el| el.child_by_local(slot))
        .and_then(|el| el.attr("typeface"))
        .unwrap_or("")
        .to_string()
}

/// ECMA-376 21.1.2.3：每个字符四选一。表里没点名的用东亚字体。
enum FontSlot {
    Latin,
    Ea,
    Cs,
    Sym,
}

fn font_slot(ch: char, lang: &str) -> FontSlot {
    let n = ch as u32;
    if (0x2018..=0x201F).contains(&n) && quote_uses_ea(lang) {
        return FontSlot::Ea;
    }
    if (0xF000..=0xF0FF).contains(&n) {
        return FontSlot::Sym;
    }
    if latin_range(n) {
        return FontSlot::Latin;
    }
    if cs_range(n) {
        return FontSlot::Cs;
    }
    FontSlot::Ea
}

fn quote_uses_ea(lang: &str) -> bool {
    matches!(
        lang,
        "ii-CN" | "ja-JP" | "ko-KR" | "zh-CN" | "zh-HK" | "zh-MO" | "zh-SG" | "zh-TW"
    )
}

fn latin_range(n: u32) -> bool {
    matches!(
        n,
        0x0000..=0x007F
            | 0x0080..=0x00A6
            | 0x00A9..=0x00AF
            | 0x00B2..=0x00B3
            | 0x00B5..=0x00D6
            | 0x00D8..=0x00F6
            | 0x00F8..=0x058F
            | 0x10A0..=0x10FF
            | 0x1200..=0x137F
            | 0x13A0..=0x177F
            | 0x1D00..=0x1D7F
            | 0x1D400..=0x1D7FF
            | 0x1E00..=0x1FFF
            | 0x2000..=0x200B
            | 0x2010..=0x2029
            | 0x2030..=0x2046
            | 0x204A..=0x245F
            | 0x27C0..=0x2BFF
            | 0xFB00..=0xFB17
            | 0xFE50..=0xFE6F
    )
}

fn cs_range(n: u32) -> bool {
    matches!(
        n,
        0x0590..=0x074F
            | 0x0780..=0x07BF
            | 0x0900..=0x109F
            | 0x1780..=0x18AF
            | 0x200C..=0x200F
            | 0x202A..=0x202F
            | 0x2670..=0x2671
            | 0xFB1D..=0xFB4F
    )
}

/// 槽上没写字体时，退回同一 run 里已经写明的拉丁或东亚字体。
fn span_name(line: &TextLine, ch: char) -> String {
    let picked = match font_slot(ch, &line.lang) {
        FontSlot::Latin => line.latin.as_str(),
        FontSlot::Ea => line.ea.as_str(),
        FontSlot::Cs => line.cs.as_str(),
        FontSlot::Sym => line.sym.as_str(),
    };
    if !picked.is_empty() {
        picked.to_string()
    } else if !line.latin.is_empty() {
        line.latin.clone()
    } else if !line.ea.is_empty() {
        line.ea.clone()
    } else {
        "微软雅黑".to_string()
    }
}

fn face_spans(line: &TextLine, text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for ch in text.chars() {
        let name = span_name(line, ch);
        if let Some((prev, buf)) = out.last_mut() {
            if prev == &name {
                buf.push(ch);
                continue;
            }
        }
        out.push((name, ch.to_string()));
    }
    out
}

fn piece_width(line: &TextLine, text: &str) -> f64 {
    let typo: f64 = sized_spans(line, text)
        .into_iter()
        .map(|(name, span, px)| {
            open_slide_face_px(line, &name, px)
                .map(|face| face.width(&span))
                .unwrap_or(0.0)
        })
        .sum();
    if line.spc_px == 0.0 {
        typo
    } else {
        typo + line.spc_px * text.chars().count().saturating_sub(1) as f64
    }
}

fn line_em(line: &TextLine) -> f64 {
    // Office 16.0 未写 lnSpc 时，18/36/72 磅 Calibri 行距是 29/58/115，合 1.2 倍字号像素经游标累加后四舍五入。
    // 不用 GDI tmHeight（59/29/117），以免打乱图表共用的 Face::em_box。
    f64::from(line.px) * 1.2
}

fn wrap_text(text: &str, max_w: f64, width: impl Fn(&str) -> f64) -> Vec<String> {
    if max_w <= 0.0 || width(text) <= max_w {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        let mut trial = cur.clone();
        trial.push(ch);
        if width(&trial) > max_w && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur.push(ch);
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        vec![text.to_string()]
    } else {
        lines
    }
}

fn wrap_text_first(
    text: &str,
    first_w: f64,
    rest_w: f64,
    width: impl Fn(&str) -> f64,
) -> Vec<String> {
    // Official hanging wrap: the first line starts at the hang origin and
    // uses the wider first-line width; continuation is at marL. Official
    // net-zero hanging first line is typo-identical to flush.
    let mut first = String::new();
    let mut rest_at = text.len();
    for (i, ch) in text.char_indices() {
        let mut trial = first.clone();
        trial.push(ch);
        if width(&trial) > first_w && !first.is_empty() {
            rest_at = i;
            break;
        }
        first = trial;
        rest_at = i + ch.len_utf8();
    }
    if rest_at >= text.len() {
        return vec![text.to_string()];
    }
    let mut out = vec![first];
    out.extend(wrap_text(&text[rest_at..], rest_w, width));
    out
}

fn typo_line_ascent(line: &TextLine, text: &str) -> f64 {
    let spans = sized_spans(line, text);
    let mut line_ascent = spans
        .iter()
        .filter_map(|(name, _, px)| {
            open_slide_face_px(line, name, *px).map(|face| face.line_height())
        })
        .fold(0.0f64, f64::max);
    // Official cap=small keeps the original 18 pt typo baseline even
    // when every letter is painted at 14.4 pt.
    if line.small_cap_px > 0.0 {
        if let Some((name, _, _)) = spans.first() {
            if let Some(face) = open_slide_face(line, name) {
                line_ascent = line_ascent.max(face.line_height());
            }
        }
    }
    line_ascent
}

fn paint_line_text(
    line: &TextLine,
    text: &str,
    mut cursor_x: f64,
    cursor_y: f64,
    line_ascent: f64,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    let spans = sized_spans(line, text);
    if line.spc_px == 0.0 {
        for (name, span, px) in spans {
            let Some(face) = open_slide_face_px(line, &name, px) else {
                continue;
            };
            let draw_top = cursor_y + (line_ascent - face.line_height()) + line.baseline_dy;
            // 幻灯片独立路径：Windows 单元格基线，不改图表共用的 typographic draw。
            face.draw_slide(&span, cursor_x, draw_top, line.color, |cx, cy, ink, cov| {
                let cov = if line.alpha == 255 {
                    cov
                } else {
                    ((u16::from(cov) * u16::from(line.alpha) + 127) / 255) as u8
                };
                blend(rgb, width, height, cx, cy, ink, cov);
            });
            cursor_x += face.width(&span);
        }
    } else {
        let mut chars = Vec::new();
        for (name, span, px) in &spans {
            for ch in span.chars() {
                chars.push((name.as_str(), ch, *px));
            }
        }
        let last = chars.len().saturating_sub(1);
        for (index, (name, ch, px)) in chars.iter().enumerate() {
            let Some(face) = open_slide_face_px(line, name, *px) else {
                continue;
            };
            let glyph = ch.to_string();
            let draw_top = cursor_y + (line_ascent - face.line_height()) + line.baseline_dy;
            face.draw_slide(
                &glyph,
                cursor_x,
                draw_top,
                line.color,
                |cx, cy, ink, cov| {
                    let cov = if line.alpha == 255 {
                        cov
                    } else {
                        ((u16::from(cov) * u16::from(line.alpha) + 127) / 255) as u8
                    };
                    blend(rgb, width, height, cx, cy, ink, cov);
                },
            );
            cursor_x += face.width(&glyph);
            if index != last {
                cursor_x += line.spc_px;
            }
        }
    }
}

