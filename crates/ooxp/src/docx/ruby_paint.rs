//! 把 `w:ruby` 排成可画的盒子。只覆盖稳定子集；其余报 NI。
//! 接受段子 `w:p/w:ruby` 与库插入的 `w:r/w:ruby` 两种写法。

use crate::error::{Error, ErrorKind};
use crate::xml::{Element, Node};

const DEFAULT_HPS: u32 = 12;
const DEFAULT_HPS_BASE: u32 = 24;
/// OOXML default for w:hpsRaise when the attribute is omitted.
const DEFAULT_HPS_RAISE: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RubyAlign {
    Center,
    Left,
    Right,
    DistributeLetter,
    DistributeSpace,
    RightVertical,
}

#[derive(Clone)]
pub(crate) struct RubySpec {
    pub base: String,
    pub rt: String,
    pub align: RubyAlign,
    pub hps: u32,
    pub hps_raise: u32,
    pub hps_base: u32,
}

#[derive(Clone)]
pub(crate) struct RubyGlyph {
    pub text: String,
    pub sz: u32,
    pub left_twip: i64,
    pub top_twip: i64,
    pub body_w_twip: i64,
    /// GDI escapement degrees (counter-clockwise). 0 is upright;
    /// -90 is official rightVertical (clockwise 90, reading down).
    pub escapement_deg: f64,
}

#[derive(Clone)]
pub(crate) struct RubyLayout {
    pub width_twip: i64,
    pub height_twip: i64,
    /// 盒子顶到基础字基线。
    pub ascent_twip: i64,
    pub glyphs: Vec<RubyGlyph>,
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::PageImageUnsupported, "id")
}


/// Official ExportAsFixedFormat (t499): `ruby` with empty `rt`, empty `rubyPr`
/// (no pr children), and a non-empty `rubyBase` is typo-identical to the base
/// runs alone. Returns true when the caller should unwrap `rubyBase` children.
pub(crate) fn ruby_empty_rt_unwrap(el: &Element) -> Result<bool, Error> {
    let mut saw_pr_kids = false;
    let mut saw_pr = false;
    let mut rt_empty = false;
    let mut saw_rt = false;
    let mut base_nonempty = false;
    for child in el.element_children() {
        match child.local_name() {
            "rubyPr" => {
                if saw_pr {
                    return Err(unsupported());
                }
                saw_pr = true;
                saw_pr_kids = child.element_children().next().is_some();
            }
            "rt" => {
                if saw_rt {
                    return Err(unsupported());
                }
                saw_rt = true;
                rt_empty = ruby_side_text(child)?.is_empty();
            }
            "rubyBase" => {
                if base_nonempty {
                    return Err(unsupported());
                }
                base_nonempty = !ruby_side_text(child)?.is_empty();
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(saw_rt && rt_empty && base_nonempty && !saw_pr_kids)
}

pub(crate) fn parse_ruby(el: &Element, ambient_sz: u32) -> Result<RubySpec, Error> {
    let mut base = None;
    let mut rt = None;
    let mut align = RubyAlign::DistributeSpace;
    let mut hps = None;
    let mut hps_raise = None;
    let mut hps_base = None;
    let mut saw_pr = false;
    for child in el.element_children() {
        match child.local_name() {
            "rubyPr" => {
                if saw_pr {
                    return Err(unsupported());
                }
                saw_pr = true;
                let (a, h, r, b) = parse_ruby_pr(child)?;
                align = a;
                hps = h;
                hps_raise = r;
                hps_base = b;
            }
            "rt" => {
                if rt.is_some() {
                    return Err(unsupported());
                }
                rt = Some(ruby_side_text(child)?);
            }
            "rubyBase" => {
                if base.is_some() {
                    return Err(unsupported());
                }
                base = Some(ruby_side_text(child)?);
            }
            _ => return Err(unsupported()),
        }
    }
    let base = base.filter(|s| !s.is_empty()).ok_or_else(unsupported)?;
    let rt = rt.unwrap_or_default();
    // Official XPS@96 (t605 empty <w:rubyPr/>): Word scales schema defaults by
    // ambient run sz / 24 — base=ambient, hps=12*ambient/24, hpsRaise=22*ambient/24
    // (e.g. sz=22 → 11pt base, 5.5pt rt, raise≈20). Missing hpsRaise must NOT
    // fall back to hps (that stacked rt onto the base).
    let ambient = ambient_sz.max(1);
    let hps_base = hps_base.unwrap_or(ambient);
    let scale = |def: u32| -> u32 {
        ((def as u64 * hps_base as u64) / DEFAULT_HPS_BASE as u64).max(1) as u32
    };
    let hps = hps.unwrap_or_else(|| scale(DEFAULT_HPS));
    let hps_raise = hps_raise.unwrap_or_else(|| scale(DEFAULT_HPS_RAISE));
    // Official (t601): empty rt + non-empty rubyPr still paints base-only
    // (layout_ruby empty-rt arm); hpsBaseText/hpsRaise metrics apply.
    Ok(RubySpec {
        base,
        rt,
        align,
        hps,
        hps_raise,
        hps_base,
    })
}

fn parse_ruby_pr(
    pr: &Element,
) -> Result<(RubyAlign, Option<u32>, Option<u32>, Option<u32>), Error> {
    let mut align = RubyAlign::DistributeSpace;
    let mut hps = None;
    let mut raise = None;
    let mut base = None;
    for child in pr.element_children() {
        match child.local_name() {
            "rubyAlign" => align = parse_align(child)?,
            "hps" => hps = Some(parse_hps(child)?),
            "hpsRaise" => raise = Some(parse_hps(child)?),
            "hpsBaseText" => base = Some(parse_hps(child)?),
            "lid" | "hpsCs" => {}
            // Official (t602): matchSrc on/off with empty-rt base-only paint.
            "matchSrc" => {
                let _ = child.attr_local("val");
            }
            _ => return Err(unsupported()),
        }
    }
    Ok((align, hps, raise, base))
}

fn parse_align(el: &Element) -> Result<RubyAlign, Error> {
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    match raw {
        "center" => Ok(RubyAlign::Center),
        "left" => Ok(RubyAlign::Left),
        "right" => Ok(RubyAlign::Right),
        "distributeLetter" => Ok(RubyAlign::DistributeLetter),
        "distributeSpace" => Ok(RubyAlign::DistributeSpace),
        "rightVertical" => Ok(RubyAlign::RightVertical),
        _ => Err(unsupported()),
    }
}

fn parse_hps(el: &Element) -> Result<u32, Error> {
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    let n: u32 = raw.parse().map_err(|_| unsupported())?;
    if n == 0 || n > 200 {
        return Err(unsupported());
    }
    Ok(n)
}

fn ruby_side_text(side: &Element) -> Result<String, Error> {
    let mut out = String::new();
    for child in side.element_children() {
        match child.local_name() {
            "r" => {
                for g in child.element_children() {
                    match g.local_name() {
                        "rPr" => {}
                        "t" => out.push_str(&element_text(g)),
                        _ => return Err(unsupported()),
                    }
                }
            }
            _ => return Err(unsupported()),
        }
    }
    // Official (t499): empty `rt` is allowed so callers can unwrap to plain base.
    // Non-empty ruby still requires non-empty rt via parse_ruby.
    Ok(out)
}

fn element_text(el: &Element) -> String {
    let mut s = String::new();
    for node in &el.children {
        match node {
            Node::Text(text) => s.push_str(text),
            Node::Element(child) => s.push_str(&element_text(child)),
            Node::Raw(_) => {}
        }
    }
    s
}

/// `measure(text, sz) -> (width_twip, line_advance_twip)`
pub(crate) fn layout_ruby(
    spec: &RubySpec,
    measure: impl Fn(&str, u32) -> Result<(i64, i64), Error>,
) -> Result<RubyLayout, Error> {
    if spec.align == RubyAlign::RightVertical {
        return layout_ruby_right_vertical(spec, measure);
    }
    let (base_w, base_adv) = measure(&spec.base, spec.hps_base)?;
    if base_w <= 0 || base_adv <= 0 {
        return Err(unsupported());
    }
    // Official (t499): empty rt → base-only box (plain Hello).
    if spec.rt.is_empty() {
        let base_ascent = (base_adv * 4) / 5;
        return Ok(RubyLayout {
            width_twip: base_w,
            height_twip: base_adv,
            ascent_twip: base_ascent,
            glyphs: vec![RubyGlyph {
                text: spec.base.clone(),
                sz: spec.hps_base,
                left_twip: 0,
                top_twip: 0,
                body_w_twip: base_w.max(1),
                escapement_deg: 0.0,
            }],
        });
    }
    let (rt_w, rt_adv) = measure(&spec.rt, spec.hps)?;
    if rt_w <= 0 || rt_adv <= 0 {
        return Err(unsupported());
    }
    let raise = i64::from(spec.hps_raise) * 10;
    let base_ascent = (base_adv * 4) / 5;
    let rt_ascent = (rt_adv * 4) / 5;
    let ascent = base_ascent.max(raise.saturating_add(rt_ascent));
    let base_top = ascent.saturating_sub(base_ascent);
    let rt_top = ascent.saturating_sub(raise).saturating_sub(rt_ascent);
    if base_top < 0 || rt_top < 0 {
        return Err(unsupported());
    }
    let height = (base_top.saturating_add(base_adv)).max(rt_top.saturating_add(rt_adv));

    let chars: Vec<char> = spec.rt.chars().collect();
    let mut glyphs = Vec::new();
    let width;
    if chars.len() > 1
        && rt_w < base_w
        && matches!(
            spec.align,
            RubyAlign::DistributeLetter | RubyAlign::DistributeSpace
        )
    {
        width = base_w;
        let extra = base_w - rt_w;
        let (pad, gap) = if spec.align == RubyAlign::DistributeSpace {
            let slots = chars.len() as i64 + 1;
            let g = extra / slots;
            (g, g)
        } else {
            let slots = chars.len() as i64 - 1;
            if slots <= 0 {
                (0, 0)
            } else {
                (0, extra / slots)
            }
        };
        let mut x = pad;
        for (i, ch) in chars.iter().enumerate() {
            let s = ch.to_string();
            let (cw, _) = measure(&s, spec.hps)?;
            glyphs.push(RubyGlyph {
                text: s,
                sz: spec.hps,
                left_twip: x,
                top_twip: rt_top,
                body_w_twip: cw.max(1),
                escapement_deg: 0.0,
            });
            x = x.saturating_add(cw);
            if i + 1 < chars.len() {
                x = x.saturating_add(gap);
            }
        }
        let base_left = align_offset(spec.align, width, base_w, true);
        glyphs.push(RubyGlyph {
            text: spec.base.clone(),
            sz: spec.hps_base,
            left_twip: base_left,
            top_twip: base_top,
            body_w_twip: base_w,
            escapement_deg: 0.0,
        });
    } else {
        width = base_w.max(rt_w);
        let rt_left = align_offset(spec.align, width, rt_w, false);
        let base_left = align_offset(spec.align, width, base_w, true);
        glyphs.push(RubyGlyph {
            text: spec.rt.clone(),
            sz: spec.hps,
            left_twip: rt_left,
            top_twip: rt_top,
            body_w_twip: rt_w,
            escapement_deg: 0.0,
        });
        glyphs.push(RubyGlyph {
            text: spec.base.clone(),
            sz: spec.hps_base,
            left_twip: base_left,
            top_twip: base_top,
            body_w_twip: base_w,
            escapement_deg: 0.0,
        });
    }
    Ok(RubyLayout {
        width_twip: width,
        height_twip: height.max(1),
        ascent_twip: ascent.max(1),
        glyphs,
    })
}

/// Official rightVertical: a font-em-wide column to the right of the base,
/// phonetic glyphs rotated 90 degrees clockwise (GDI escapement -90) and
/// stacked by typographic width, vertically centered on the base.
fn layout_ruby_right_vertical(
    spec: &RubySpec,
    measure: impl Fn(&str, u32) -> Result<(i64, i64), Error>,
) -> Result<RubyLayout, Error> {
    let (base_w, base_adv) = measure(&spec.base, spec.hps_base)?;
    let col_w = i64::from(spec.hps).saturating_mul(10);
    let mut rt_h = 0i64;
    for ch in spec.rt.chars() {
        let (cw, _) = measure(&ch.to_string(), spec.hps)?;
        if cw <= 0 {
            return Err(unsupported());
        }
        rt_h = rt_h.saturating_add(cw);
    }
    if base_w <= 0 || col_w <= 0 || base_adv <= 0 || rt_h <= 0 {
        return Err(unsupported());
    }
    let width = base_w.saturating_add(col_w);
    let height = base_adv.max(rt_h);
    let base_top = (height.saturating_sub(base_adv)) / 2;
    let rt_top = (height.saturating_sub(rt_h)) / 2;
    let base_ascent = (base_adv * 4) / 5;
    let ascent = base_top.saturating_add(base_ascent);
    if base_top < 0 || rt_top < 0 || ascent <= 0 {
        return Err(unsupported());
    }
    Ok(RubyLayout {
        width_twip: width,
        height_twip: height.max(1),
        ascent_twip: ascent.max(1),
        glyphs: vec![
            RubyGlyph {
                text: spec.base.clone(),
                sz: spec.hps_base,
                left_twip: 0,
                top_twip: base_top,
                body_w_twip: base_w,
                escapement_deg: 0.0,
            },
            RubyGlyph {
                text: spec.rt.clone(),
                sz: spec.hps,
                // typographic top-left origin sits at the right edge of the
                // em column so a -90 escapement extends left into the column
                // and down the stack, matching official Word.
                left_twip: base_w.saturating_add(col_w),
                top_twip: rt_top,
                body_w_twip: rt_h,
                escapement_deg: -90.0,
            },
        ],
    })
}

fn align_offset(align: RubyAlign, box_w: i64, item_w: i64, is_base: bool) -> i64 {
    let extra = box_w.saturating_sub(item_w).max(0);
    match align {
        RubyAlign::Left => 0,
        RubyAlign::Right => extra,
        RubyAlign::Center => extra / 2,
        RubyAlign::DistributeLetter | RubyAlign::DistributeSpace => {
            if is_base {
                extra / 2
            } else {
                extra / 2
            }
        }
        RubyAlign::RightVertical => extra / 2,
    }
}
