use crate::error::{Error, ErrorKind};
use crate::xml::Element;

use super::*;

#[cfg(test)]
pub(super) fn read_frame(root: &Element) -> Result<FrameStyle, Error> {
    read_frame_with(root, &theme_scheme(None, FALLBACK_ACCENTS))
}

pub(super) fn read_frame_with(root: &Element, scheme: &ThemeScheme) -> Result<FrameStyle, Error> {
    let plot = root
        .child_by_local("chart")
        .and_then(|c| c.child_by_local("plotArea"));
    let rounded = flag(root, "roundedCorners").unwrap_or(true);
    let border = root
        .child_by_local("spPr")
        .and_then(|p| p.child_by_local("ln"))
        .is_none();
    // Visible chart/plot lines, rounded no-line, and outerShdw are parsed
    // here so Office-exportable frames produce an image. The locked default
    // 1px gray border (no `a:ln`) and rectangular no-line path are unchanged.
    Ok(FrameStyle {
        rounded,
        border,
        fill: read_frame_fill(root, scheme)?,
        plot_fill: plot
            .map(|node| read_frame_fill(node, scheme))
            .transpose()?
            .unwrap_or(FrameFill::Default),
        chart_line: read_visible_frame_line(root, scheme)?,
        plot_line: plot
            .map(|node| read_visible_frame_line(node, scheme))
            .transpose()?
            .flatten(),
        chart_shadow: read_outer_shadow(root, scheme)?,
    })
}

/// Slide-only official-like explicit chartSpace or plotArea fill: a single
/// opaque `a:srgbClr` solid with no color transforms, an official-like
/// `a:pattFill`, or an official-like linear `a:gradFill` (srgb stops;
/// omitted `a:lin` is horizontal). Other fills, alpha on a solid, sysClr,
/// scheme colors, blip, and path shade are not invented; the caller keeps
/// the default transparent slide chart area. Excel leftover frame parsing
/// (`read_frame_with`) is unchanged.
pub(super) fn read_slide_explicit_frame_fill(node: &Element) -> Option<SlideFrameFill> {
    let props = node.child_by_local("spPr")?;
    let mut fill = None;
    for prop in props.element_children() {
        match prop.local_name() {
            "solidFill" if fill.is_none() => {
                if color_has_non_opaque_alpha(prop) {
                    return None;
                }
                let color = pie_color_node(prop)?;
                if color.local_name() != "srgbClr" || color.element_children().next().is_some() {
                    return None;
                }
                fill = Some(SlideFrameFill::Solid(color_of_slot(
                    prop,
                    &FALLBACK_ACCENTS,
                )?));
            }
            "pattFill" if fill.is_none() => {
                fill = Some(SlideFrameFill::Pattern(
                    read_official_like_area_pattern(prop, FALLBACK_ACCENTS).ok()?,
                ));
            }
            "gradFill" if fill.is_none() => {
                fill = Some(SlideFrameFill::Linear(read_slide_area_grad(prop).ok()?));
            }
            "ln" | "effectLst" | "extLst" => {}
            _ => return None,
        }
    }
    fill
}

/// Slide-only official-like chartSpace or plotArea `a:ln`: opaque srgb solid
/// with an explicit width. Fancy dash, compound, cap, or line ends are not
/// invented. Excel leftover frame parsing is unchanged.
pub(super) fn read_slide_explicit_frame_line(node: &Element) -> Option<FrameLine> {
    let sp = node.child_by_local("spPr")?;
    read_slide_official_like_bar_outline(sp, FALLBACK_ACCENTS)
}

pub(super) fn read_frame_fill(node: &Element, scheme: &ThemeScheme) -> Result<FrameFill, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let Some(props) = node.child_by_local("spPr") else {
        return Ok(FrameFill::Default);
    };
    let mut fill = FrameFill::Default;
    let mut saw_fill = false;
    let mut saw_hidden_ext = false;
    let mut saw_line = false;
    let mut saw_hidden_line = false;
    for prop in props.element_children() {
        match prop.local_name() {
            "noFill" => {
                if saw_fill {
                    return Err(unsupported());
                }
                saw_fill = true;
                fill = FrameFill::NoFill;
            }
            "gradFill" => {
                if saw_fill {
                    return Err(unsupported());
                }
                saw_fill = true;
                fill = read_linear_frame_grad(prop, scheme)?;
            }
            "pattFill" => {
                if saw_fill {
                    return Err(unsupported());
                }
                saw_fill = true;
                fill = FrameFill::Pattern(read_pattern_fill(prop, scheme)?);
            }
            "blipFill" => {
                if saw_fill {
                    return Err(unsupported());
                }
                saw_fill = true;
                fill = FrameFill::Blip(read_blip_fill(prop)?);
            }
            "solidFill" => {
                if saw_fill {
                    return Err(unsupported());
                }
                saw_fill = true;
                let mut colors = prop.element_children();
                let color = colors.next().ok_or_else(unsupported)?;
                if colors.next().is_some() {
                    return Err(unsupported());
                }
                fill = resolve_frame_solid(color, scheme)?;
            }
            "ln" => saw_line = true,
            "effectLst" => (),
            // Excel 16 writes a:noFill plus an Office 2010 hiddenFill ext that
            // only remembers the previous fill; it is not a visible fill.
            "extLst" if is_office_hidden_fill_ext(prop) => saw_hidden_ext = true,
            "extLst" if is_office_hidden_line_ext(prop) => saw_hidden_line = true,
            _ => return Err(unsupported()),
        }
    }
    if (saw_hidden_ext && fill != FrameFill::NoFill) || (saw_hidden_line && !saw_line) {
        return Err(unsupported());
    }
    Ok(fill)
}

/// Excel's invisible line retains the old line in a14:hiddenLine. That
/// extension is editing memory, not a visible stroke or effect.
pub(super) fn is_office_hidden_line_ext(ext_lst: &Element) -> bool {
    let mut exts = ext_lst.element_children();
    let Some(ext) = exts.next() else {
        return false;
    };
    if exts.next().is_some()
        || ext.local_name() != "ext"
        || ext.attr_local("uri") != Some("{91240B29-F687-4F45-9708-019B960494DF}")
    {
        return false;
    }
    let mut kids = ext.element_children();
    matches!(kids.next(), Some(node) if node.local_name() == "hiddenLine") && kids.next().is_none()
}

pub(super) fn is_invisible_frame_line(line: &Element) -> bool {
    for (name, value) in &line.attrs {
        match name.as_str() {
            "w" if value.parse::<u32>().is_ok() => (),
            "cap" if value == "flat" => (),
            "cmpd" if value == "sng" => (),
            "algn" if value == "ctr" => (),
            _ => return false,
        }
    }
    let mut no_fill = false;
    let mut dash = false;
    let mut join = false;
    for child in line.element_children() {
        if child.element_children().next().is_some() {
            return false;
        }
        match child.local_name() {
            "noFill" if !no_fill && child.attrs.is_empty() => no_fill = true,
            "prstDash" if !dash && child.attr_local("val") == Some("solid") => dash = true,
            "round" if !join && child.attrs.is_empty() => join = true,
            _ => return false,
        }
    }
    no_fill
}

/// Close-enough visible `a:ln` on a chart or plot frame. `a:noFill` stays
/// invisible (the locked rectangular no-line path). Omitted `w` uses 1pt
/// (12700 EMU). Omitted fill uses opaque black so a bare `<a:ln w="..."/>`
/// still exports. Unresolved or non-solid fills also fall back to black.
/// This is not a unique official-matrix lock.
pub(super) fn read_visible_frame_line(
    node: &Element,
    scheme: &ThemeScheme,
) -> Result<Option<FrameLine>, Error> {
    let Some(line) = node
        .child_by_local("spPr")
        .and_then(|props| props.child_by_local("ln"))
    else {
        return Ok(None);
    };
    if is_invisible_frame_line(line)
        || line
            .element_children()
            .any(|child| child.local_name() == "noFill")
    {
        return Ok(None);
    }
    let width_emu = line
        .attr_local("w")
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|width| width.is_finite() && *width > 0.0)
        .unwrap_or(12_700.0);
    let mut color = [0_u8, 0, 0];
    let mut alpha = 255_u8;
    for child in line.element_children() {
        if child.local_name() == "solidFill" {
            let (rgb, a) = frame_line_color(child, scheme);
            color = rgb;
            alpha = a;
        }
    }
    Ok(Some(FrameLine {
        color,
        alpha,
        width_emu,
        dash_preset: None,
    }))
}

fn frame_line_color(fill: &Element, scheme: &ThemeScheme) -> ([u8; 3], u8) {
    let Some(color) = fill.element_children().next() else {
        return ([0, 0, 0], 255);
    };
    match resolve_frame_solid(color, scheme) {
        Ok(FrameFill::Solid(rgb)) => (rgb, 255),
        Ok(FrameFill::Translucent(rgb, a)) => (rgb, ooxml_alpha_to_u8(a)),
        Ok(FrameFill::AlphaProduct(rgb, product)) => (rgb, alpha_product_to_u8(product)),
        _ => ([0, 0, 0], 255),
    }
}

fn parse_emu_attr(node: &Element, name: &str) -> f64 {
    node.attr_local(name)
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(0.0)
}

/// Close-enough `a:outerShdw`. Missing color is opaque black; missing
/// blur/dist/dir are zero. Used by chart-area and legend-frame shadows.
/// Not a unique official lock.
pub(super) fn read_outer_shadow_effect(shadow: &Element, scheme: &ThemeScheme) -> OuterShadow {
    let mut color = [0_u8, 0, 0];
    let mut alpha = 255_u8;
    for child in shadow.element_children() {
        match resolve_frame_solid(child, scheme) {
            Ok(FrameFill::Solid(rgb)) => {
                color = rgb;
                alpha = 255;
            }
            Ok(FrameFill::Translucent(rgb, a)) => {
                color = rgb;
                alpha = ooxml_alpha_to_u8(a);
            }
            Ok(FrameFill::AlphaProduct(rgb, product)) => {
                color = rgb;
                alpha = alpha_product_to_u8(product);
            }
            _ => {}
        }
    }
    let dir = shadow
        .attr_local("dir")
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    OuterShadow {
        color,
        alpha,
        blur_emu: parse_emu_attr(shadow, "blurRad"),
        dist_emu: parse_emu_attr(shadow, "dist"),
        dir,
    }
}

/// Close-enough chart-area `a:outerShdw`. Other `effectLst` children are
/// ignored so the chart still exports. Not a unique official lock.
pub(super) fn read_outer_shadow(
    node: &Element,
    scheme: &ThemeScheme,
) -> Result<Option<OuterShadow>, Error> {
    let Some(shadow) = node
        .child_by_local("spPr")
        .and_then(|props| props.child_by_local("effectLst"))
        .and_then(|list| {
            list.element_children()
                .find(|child| child.local_name() == "outerShdw")
        })
    else {
        return Ok(None);
    };
    Ok(Some(read_outer_shadow_effect(shadow, scheme)))
}

pub(super) fn is_office_hidden_fill_ext(ext_lst: &Element) -> bool {
    let mut exts = ext_lst.element_children();
    let Some(ext) = exts.next() else {
        return false;
    };
    if exts.next().is_some() || ext.local_name() != "ext" {
        return false;
    }
    if ext.attr_local("uri") != Some("{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}") {
        return false;
    }
    let mut kids = ext.element_children();
    let Some(hidden) = kids.next() else {
        return false;
    };
    if kids.next().is_some() || hidden.local_name() != "hiddenFill" {
        return false;
    }
    let mut fills = hidden.element_children();
    let Some(remembered) = fills.next() else {
        return false;
    };
    fills.next().is_none() && matches!(remembered.local_name(), "solidFill" | "noFill")
}

/// DrawingML `a:alpha` is opacity in thousandths of a percent, 100000 = opaque.
pub(super) fn parse_ooxml_alpha(val: Option<&str>) -> Option<u32> {
    let raw = val?;
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let alpha: u32 = raw.parse().ok()?;
    (alpha <= 100_000).then_some(alpha)
}

pub(super) fn ooxml_alpha_to_u8(alpha: u32) -> u8 {
    ((u64::from(alpha) * 255 + 50_000) / 100_000) as u8
}

/// Pattern, blip, and gradient frame fills. Locked 0/90 opaque sRGB tables
/// and `ltHorz` / stretch-blip foundations are unchanged. Other Office-exportable
/// variants use close-enough rules so they produce an image instead of rejecting.

pub(super) fn read_pattern_fill(
    patt: &Element,
    scheme: &ThemeScheme,
) -> Result<pattern::PatternFill, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let prst = pattern::PatternPreset::parse(patt.attr_local("prst").ok_or_else(unsupported)?)
        .ok_or_else(unsupported)?;
    let mut fg = None;
    let mut bg = None;
    for child in patt.element_children() {
        match child.local_name() {
            "fgClr" if fg.is_none() => fg = Some(read_pattern_color(child, scheme)?),
            "bgClr" if bg.is_none() => bg = Some(read_pattern_color(child, scheme)?),
            _ => return Err(unsupported()),
        }
    }
    Ok(pattern::PatternFill {
        prst,
        fg: fg.ok_or_else(unsupported)?,
        bg: bg.ok_or_else(unsupported)?,
    })
}

fn read_pattern_color(slot: &Element, scheme: &ThemeScheme) -> Result<[u8; 3], Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut colors = slot.element_children();
    let color = colors.next().ok_or_else(unsupported)?;
    if colors.next().is_some() {
        return Err(unsupported());
    }
    match resolve_frame_solid(color, scheme) {
        Ok(FrameFill::Solid(rgb)) => Ok(rgb),
        Ok(FrameFill::Translucent(rgb, _)) | Ok(FrameFill::AlphaProduct(rgb, _)) => Ok(rgb),
        _ => Ok(resolve_stop_color(color, scheme).0),
    }
}

/// Picture fills. Stretch with empty/zero srcRect/fillRect and a no-op effect
/// list keeps the locked foundation. Tile, crop, non-zero fillRect, a non-zero
/// `dpi`, and remaining blip effects are stored and painted close-enough so
/// the chart exports when media is present.
pub(super) fn read_blip_fill(fill: &Element) -> Result<pattern::BlipFill, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut dpi = 0u32;
    for (name, value) in &fill.attrs {
        match name.as_str() {
            "rotWithShape" => {}
            "dpi" => {
                dpi = value.parse().unwrap_or(0);
            }
            _ => {}
        }
    }
    let mut embed = None;
    let mut src_rect = None;
    let mut fill_rect = None;
    let mut tile = None;
    let mut saw_stretch = false;
    for child in fill.element_children() {
        match child.local_name() {
            "blip" if embed.is_none() => {
                let id = child
                    .attr_local("embed")
                    .filter(|s| !s.is_empty())
                    .ok_or_else(unsupported)?;
                embed = Some(id.to_string());
            }
            "srcRect" if src_rect.is_none() => {
                src_rect = Some(read_percent_rect(child));
            }
            "stretch" if !saw_stretch && tile.is_none() => {
                saw_stretch = true;
                if let Some(rect) = child
                    .element_children()
                    .find(|el| el.local_name() == "fillRect")
                {
                    fill_rect = Some(read_percent_rect(rect));
                }
            }
            "tile" if tile.is_none() && !saw_stretch => {
                tile = Some(read_blip_tile(child));
            }
            _ => {}
        }
    }
    Ok(pattern::BlipFill {
        embed: embed.ok_or_else(unsupported)?,
        src_rect: src_rect.filter(|r| *r != [0, 0, 0, 0]),
        fill_rect: fill_rect.filter(|r| *r != [0, 0, 0, 0]),
        tile,
        dpi,
    })
}

fn read_percent_rect(node: &Element) -> [i64; 4] {
    let one = |name: &str| {
        node.attr_local(name)
            .or_else(|| node.attr(name))
            .and_then(|raw| raw.parse().ok())
            .unwrap_or(0)
    };
    [one("l"), one("t"), one("r"), one("b")]
}

fn read_blip_tile(node: &Element) -> pattern::BlipTile {
    let num = |name: &str, default: i64| {
        node.attr_local(name)
            .or_else(|| node.attr(name))
            .and_then(|raw| raw.parse().ok())
            .unwrap_or(default)
    };
    pattern::BlipTile {
        tx: num("tx", 0),
        ty: num("ty", 0),
        sx: num("sx", 100_000),
        sy: num("sy", 100_000),
        flip: pattern::BlipFlip::parse(node.attr_local("flip").or_else(|| node.attr("flip"))),
        algn: pattern::BlipAlign::parse(node.attr_local("algn").or_else(|| node.attr("algn"))),
    }
}

pub(super) fn read_linear_frame_grad(
    grad: &Element,
    scheme: &ThemeScheme,
) -> Result<FrameFill, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut gs_lst = None;
    let mut lin = None;
    let mut path = None;
    for child in grad.element_children() {
        match child.local_name() {
            "gsLst" if gs_lst.is_none() => gs_lst = Some(child),
            "lin" if lin.is_none() => lin = Some(child),
            "path" if path.is_none() => {
                path = Some(match child.attr_local("path").unwrap_or("rect") {
                    "circle" => PathShade::Circle,
                    "shape" => PathShade::Shape,
                    _ => PathShade::Rect,
                });
            }
            "tileRect" => {}
            _ => return Err(unsupported()),
        }
    }
    let gs_lst = gs_lst.ok_or_else(unsupported)?;
    let mut ang = LINEAR_ANG_HORIZONTAL;
    if let Some(lin) = lin {
        if let Some(raw) = lin.attr_local("ang") {
            ang = raw.parse().map_err(|_| unsupported())?;
        }
    }
    let mut raw_stops = Vec::new();
    let mut any_alpha = false;
    let mut any_non_srgb = false;
    for gs in gs_lst.element_children() {
        if gs.local_name() != "gs" {
            return Err(unsupported());
        }
        let pos: u32 = gs
            .attr_local("pos")
            .ok_or_else(unsupported)?
            .parse()
            .map_err(|_| unsupported())?;
        let mut colors = gs.element_children();
        let color = colors.next().ok_or_else(unsupported)?;
        if colors.next().is_some() {
            return Err(unsupported());
        }
        if color.local_name() != "srgbClr" || color.element_children().next().is_some() {
            any_non_srgb = true;
        }
        let (rgb, alpha) = resolve_stop_color(color, scheme);
        if alpha != 255 {
            any_alpha = true;
        }
        raw_stops.push((pos, rgb, alpha));
    }
    let use_close = any_alpha
        || any_non_srgb
        || raw_stops.len() < 2
        || raw_stops.first().is_some_and(|s| s.0 != 0)
        || raw_stops.last().is_some_and(|s| s.0 != 100_000)
        || {
            let mut ordered = raw_stops.clone();
            ordered.sort_by_key(|s| s.0);
            ordered.windows(2).any(|pair| pair[0].0 == pair[1].0)
        };
    let stops = if use_close {
        gradient::StopTable::close_enough(raw_stops).ok_or_else(unsupported)?
    } else {
        gradient::StopTable::new(raw_stops.into_iter().map(|(p, c, _)| (p, c)).collect())
            .ok_or_else(unsupported)?
    };
    Ok(FrameFill::Linear(LinearFrameGrad { stops, ang, path }))
}

#[allow(dead_code)]
pub(super) fn read_chart(
    root: &Element,
    accents: [[u8; 3]; 6],
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
) -> Result<ColumnChart, Error> {
    // Excel 工作表和单元测试走这里，并沿用既有官方阈值。
    // excel_workbook 为真时才允许主轴多簇柱；Word 与幻灯片页面出图传假。
    read_chart_hosted(root, accents, cells, sheet, dpi, ChartHost::Excel, true)
}

pub(super) fn read_chart_hosted(
    root: &Element,
    accents: [[u8; 3]; 6],
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
    host: ChartHost,
    excel_workbook: bool,
) -> Result<ColumnChart, Error> {
    read_chart_hosted_with_grid(root, accents, cells, sheet, dpi, host, excel_workbook, None)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn read_chart_hosted_with_grid(
    root: &Element,
    accents: [[u8; 3]; 6],
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
    host: ChartHost,
    excel_workbook: bool,
    grid_theme: Option<&SlideChartGridTheme>,
) -> Result<ColumnChart, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let slide = matches!(host, ChartHost::Slide);
    let chart = root.child_by_local("chart").ok_or_else(unsupported)?;
    let plot = chart.child_by_local("plotArea").ok_or_else(unsupported)?;
    let wrappers: Vec<&Element> = plot
        .element_children()
        .filter(|child| is_chart_wrapper(child.local_name()))
        .collect();
    if wrappers.is_empty() || wrappers.len() > 4 || (wrappers.len() == 4 && !slide) {
        return Err(unsupported());
    }
    let wrapper = wrappers[0];
    let n_val = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .count();
    let n_cat = plot
        .element_children()
        .filter(|e| e.local_name() == "catAx")
        .count();
    let n_date = plot
        .element_children()
        .filter(|e| e.local_name() == "dateAx")
        .count();
    let two_or_three = wrappers.len() == 2 || (slide && wrappers.len() == 3);
    let locked_secondary = if wrappers.len() >= 2 {
        if n_val == 2 && n_cat == 0 && n_date == 2 && official_like_volume_stock_combo(&wrappers) {
            // Excel VHLC/VOHLC: dateAx secondary pairing (primary + hidden).
            Some(axis::read_locked_volume_stock_secondary(plot)?)
        } else if n_val == 2 && n_cat == 2 && two_or_three {
            // Official F26-5 bar+line auto-secondary uses a mixed layout
            // (bar valAx at the bottom, line valAx on the right). Other
            // two-wrapper secondary encodings keep the F21 pairing.
            // Slide also accepts bar+col on that mixed reader, and a
            // three-wrapper with a secondary axis on the F21 pairing.
            if official_like_bar_line_wrappers(&wrappers)
                || (slide && official_like_bar_area_wrappers(&wrappers))
                || (slide && official_like_bar_col_wrappers(&wrappers))
            {
                if slide {
                    Some(axis::read_locked_bar_mixed_secondary_slide(plot)?)
                } else {
                    Some(axis::read_locked_bar_line_mixed_secondary(plot)?)
                }
            } else {
                Some(axis::read_locked_secondary_axes(plot)?)
            }
        } else if slide && n_val == 2 && n_cat == 1 && wrappers.len() == 2 {
            // Two valAx share one catAx; no hidden secondary catAx.
            Some(axis::read_locked_secondary_axes_slide_onecat(plot)?)
        } else if n_val == 1 && n_cat == 1 {
            official_like_shared_primary_combo(&wrappers, slide)?;
            None
        } else {
            return Err(unsupported());
        }
    } else {
        None
    };
    let mut area_missing_as_zero = false;
    let mut stacking = Stacking::Clustered;
    let mut other: Option<OtherSpec> = None;
    let mut hole_size: Option<f64> = None;
    let mut scatter_wrapper_smooth = false;
    let mut drop_lines = false;
    let mut drop_line_color = None;
    let mut drop_line_width = None;
    let mut hi_low_lines = false;
    let mut hi_low_line_color = None;
    let mut hi_low_line_width = None;
    let mut up_down_bars = false;
    let mut up_down_gap: Option<f64> = None;
    let mut up_bar_fill = None;
    let mut down_bar_fill = None;
    let mut wireframe = false;
    let mut stacked_ser_lines = false;
    let mut ser_line_color = None;
    let mut ser_line_width = None;
    let kind = match wrapper.local_name() {
        "barChart" => {
            let dir = wrapper
                .child_by_local("barDir")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("bar");
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("clustered");
            stacking = match grouping {
                "clustered" => Stacking::Clustered,
                "stacked" => Stacking::Stacked,
                "percentStacked" => Stacking::PercentStacked,
                _ => return Err(unsupported()),
            };
            if dir == "bar" {
                let blanks = chart
                    .child_by_local("dispBlanksAs")
                    .and_then(|el| el.attr_local("val"))
                    .unwrap_or("gap");
                // gap is the bar/column default. Official F13 Chart.Export of
                // clustered-column dispBlanksAs=zero and official F14
                // Chart.Export of clustered-column span both exist. The same
                // general rules apply to clustered bar: true blanks become 0
                // under zero; #N/A is skipped; span does not synthesize a
                // mid value (the official column has no mid column).
                if !matches!(blanks, "gap" | "zero" | "span") {
                    return Err(unsupported());
                }
                if flag(wrapper, "varyColors").unwrap_or(false)
                    && wrapper
                        .element_children()
                        .filter(|el| el.local_name() == "ser")
                        .count()
                        != 1
                {
                    return Err(unsupported());
                }
            }
            if slide && matches!(stacking, Stacking::Stacked | Stacking::PercentStacked) {
                for child in wrapper.element_children() {
                    if child.local_name() != "serLines" {
                        continue;
                    }
                    if official_like_empty_chart_decor(child) {
                        stacked_ser_lines = true;
                    } else if let Ok((color, width)) = read_slide_decor_sppr(child) {
                        // Official PowerPoint 16 paints official-like solid
                        // srgb + width on stacked serLines. Other line styles
                        // are not invented; the chart still paints.
                        stacked_ser_lines = true;
                        ser_line_color = color;
                        ser_line_width = width;
                    }
                }
            }
            match dir {
                "col" => PlotKind::ClusteredColumn,
                "bar" => PlotKind::ClusteredBar,
                _ => return Err(unsupported()),
            }
        }
        "lineChart" => {
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            stacking = match grouping {
                "standard" => Stacking::Clustered,
                "stacked" => Stacking::Stacked,
                "percentStacked" => Stacking::PercentStacked,
                _ => return Err(unsupported()),
            };
            if flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            if flag(wrapper, "smooth").unwrap_or(false) {
                // Official PowerPoint 16 still paints a standard line when the
                // wrapper is smooth=1 and each series is smooth=0 (no curve).
                // A slide accepts the wrapper so the chart is not skipped;
                // series c:smooth still decides the curve. Excel leftover
                // stays NI.
                if !slide {
                    return Err(unsupported());
                }
            }
            for child in wrapper.element_children() {
                match child.local_name() {
                    "dropLines"
                        if stacking == Stacking::Clustered
                            || (slide
                                && matches!(
                                    stacking,
                                    Stacking::Stacked | Stacking::PercentStacked
                                )) =>
                    {
                        if official_like_empty_chart_decor(child) {
                            drop_lines = true;
                        } else if slide {
                            let (color, width) = read_slide_decor_sppr(child)?;
                            drop_lines = true;
                            drop_line_color = color;
                            drop_line_width = width;
                        } else {
                            return Err(unsupported());
                        }
                    }
                    "hiLowLines" if stacking == Stacking::Clustered => {
                        if official_like_empty_chart_decor(child) {
                            hi_low_lines = true;
                        } else if slide {
                            let (color, width) = read_slide_decor_sppr(child)?;
                            hi_low_lines = true;
                            hi_low_line_color = color;
                            hi_low_line_width = width;
                        } else {
                            return Err(unsupported());
                        }
                    }
                    "upDownBars" if stacking == Stacking::Clustered => {
                        if let Some(gap) = official_like_up_down_bars(child) {
                            up_down_bars = true;
                            up_down_gap = Some(gap);
                        } else if slide {
                            let (gap, up, down) = read_slide_up_down_bars(child)?;
                            up_down_bars = true;
                            up_down_gap = Some(gap);
                            up_bar_fill = up;
                            down_bar_fill = down;
                        } else {
                            return Err(unsupported());
                        }
                    }
                    "dropLines" | "hiLowLines" | "upDownBars" => {
                        return Err(unsupported());
                    }
                    _ => {}
                }
            }
            let blanks = chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            if !matches!(blanks, "gap" | "zero" | "span") {
                return Err(unsupported());
            }
            PlotKind::StandardLine
        }
        "scatterChart" => {
            if flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            // Slide may paint wrapper showVal via read_value_label. Excel
            // leftover thresholds stay hidden-only.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            let blanks = chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            if blanks != "gap" {
                return Err(unsupported());
            }
            for child in wrapper.element_children() {
                if slide
                    && ((matches!(child.local_name(), "dropLines" | "hiLowLines")
                        && official_like_empty_chart_decor(child))
                        || (child.local_name() == "upDownBars"
                            && official_like_up_down_bars(child).is_some()))
                {
                    // Official PowerPoint 16 Export opens these encodings but
                    // paints no stems, hi-low lines, or up/down bars. Accept
                    // the official-like empty element and do not invent
                    // geometry. Missing up/down children stay rejected.
                    // Excel leftover F31 stays NI.
                    continue;
                }
                if matches!(
                    child.local_name(),
                    "dropLines" | "hiLowLines" | "upDownBars"
                ) {
                    return Err(unsupported());
                }
            }
            let style = wrapper
                .child_by_local("scatterStyle")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("lineMarker");
            // Official Excel 16.0 maps scatterStyle=marker (no series line hide,
            // smooth=0) to xlXYScatterLines (74) and draws connecting strokes.
            // Markers-only remains available via an explicit series a:ln/a:noFill.
            // Official Excel does not write COM ChartType names as
            // scatterStyle. xlXYScatterLinesNoMarkers is lineMarker +
            // symbol=none; xlXYScatterSmooth / SmoothNoMarkers are saved
            // as scatterStyle=smoothMarker plus series c:smooth=1.
            // Accept official-like smooth/smoothMarker as a close-enough
            // image (not a unique interpolation lock; F28 stays that).
            // scatterStyle=none and the unsaved COM name "line" stay NI.
            // Official PowerPoint 16 Export of scatterStyle=line matches
            // lineMarker. A slide accepts it as connected points and does
            // not invent a markers-off style. scatterStyle=none official
            // fails to open (0x80070570) and stays rejected. Excel leftover
            // F27 still rejects "line" / "none".
            let connect = match style {
                "marker" | "lineMarker" | "smooth" | "smoothMarker" => true,
                "line" if slide => true,
                _ => return Err(unsupported()),
            };
            scatter_wrapper_smooth = matches!(style, "smooth" | "smoothMarker");
            PlotKind::Scatter { connect }
        }
        "areaChart" => {
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            stacking = match grouping {
                "standard" => Stacking::Clustered,
                "stacked" => Stacking::Stacked,
                "percentStacked" => Stacking::PercentStacked,
                _ => return Err(unsupported()),
            };
            if flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            for child in wrapper.element_children() {
                if child.local_name() == "dropLines" {
                    let drop_ok = stacking == Stacking::Clustered
                        || (slide
                            && matches!(stacking, Stacking::Stacked | Stacking::PercentStacked));
                    if drop_ok && official_like_empty_chart_decor(child) {
                        drop_lines = true;
                    } else if slide && drop_ok {
                        let (color, width) = read_slide_decor_sppr(child)?;
                        drop_lines = true;
                        drop_line_color = color;
                        drop_line_width = width;
                    } else {
                        return Err(unsupported());
                    }
                }
            }
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            let blanks_el = chart.child_by_local("dispBlanksAs");
            let blanks = blanks_el
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            // Omitted dispBlanksAs is official area default (missing as 0).
            // Excel 16 public saves of that default write explicit val=zero,
            // which fills the same V-to-baseline. Explicit gap stays a hole.
            // Official Excel 16 area span paints the same V-to-baseline as
            // zero, including #N/A; it is not a 4-to-9 chord. Other errors
            // and non-area types remain NI.
            area_missing_as_zero = blanks_el.is_none() || blanks == "zero" || blanks == "span";
            if blanks != "gap" && !area_missing_as_zero {
                return Err(unsupported());
            }
            PlotKind::StandardArea
        }
        "pieChart" => {
            // Official F34 Chart.Export paints a standard pieChart with more
            // than one official-like series as a single pie from the lowest
            // c:order series. Reject only a missing series here; selection
            // happens after every series is read.
            if wrapper
                .element_children()
                .filter(|el| el.local_name() == "ser")
                .count()
                == 0
            {
                return Err(unsupported());
            }
            // Item 7: Excel and slides both paint pie labels when present.
            let blanks = chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            // Official pies often write zero (F09 gold). Unknown values stay NI.
            // zero/span with a blank point are rejected after the category
            // domain is applied, because pie blank geometry is not locked.
            if !matches!(blanks, "gap" | "zero" | "span") {
                return Err(unsupported());
            }
            if plot
                .element_children()
                .any(|el| matches!(el.local_name(), "valAx" | "catAx" | "dateAx" | "serAx"))
            {
                return Err(unsupported());
            }
            PlotKind::Pie
        }
        "doughnutChart" => {
            if wrapper
                .element_children()
                .filter(|el| el.local_name() == "ser")
                .count()
                != 1
            {
                return Err(unsupported());
            }
            // Item 7: Excel and slides both paint doughnut labels when present.
            let blanks = chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            if !matches!(blanks, "gap" | "zero" | "span") {
                return Err(unsupported());
            }
            if plot
                .element_children()
                .any(|el| matches!(el.local_name(), "valAx" | "catAx" | "dateAx" | "serAx"))
            {
                return Err(unsupported());
            }
            // Close-enough: holeSize is percent of the outer diameter.
            // ECMA default is 50; official F25 gold writes 50. Out of 10..=90 stays NI.
            let hole = number_val(wrapper, "holeSize").unwrap_or(50.0);
            // Item 7: Excel and slides both paint holeSize in 1..=90
            // (official-exportable small holes such as 5).
            let hole_ok = hole.is_finite() && (1.0..=90.0).contains(&hole);
            if !hole_ok {
                return Err(unsupported());
            }
            hole_size = Some(hole);
            PlotKind::Pie
        }
        "ofPieChart" => {
            let typ = wrapper
                .child_by_local("ofPieType")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("pie");
            // Pie-of-pie and bar-of-pie both paint on Excel and slides
            // (item 7). Bar uses the close-enough stacked-bar second pane in
            // paint_of_pie. Residuals stay under review.
            if typ != "pie" && typ != "bar" {
                return Err(unsupported());
            }
            if wrapper
                .element_children()
                .filter(|el| el.local_name() == "ser")
                .count()
                != 1
            {
                return Err(unsupported());
            }
            // Item 7: Excel and slides both paint of-pie labels when present.
            let blanks = chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            if !matches!(blanks, "gap" | "zero" | "span") {
                return Err(unsupported());
            }
            if plot
                .element_children()
                .any(|el| matches!(el.local_name(), "valAx" | "catAx" | "dateAx" | "serAx"))
            {
                return Err(unsupported());
            }
            // Default when omitted: last three points (Excel auto). Explicit
            // splitType=pos/val/percent/cust paint on Excel and slides (item 7).
            // Close-enough, not a unique official-matrix lock.
            let split_type = wrapper
                .child_by_local("splitType")
                .and_then(|el| el.attr_local("val"));
            let split_pos = number_val(wrapper, "splitPos");
            let cust = wrapper.child_by_local("custSplit");
            let (split_last, split_kind, split_threshold, split_points) =
                if split_type.is_some() || split_pos.is_some() || cust.is_some() {
                    // Item 7: Excel and slides both paint explicit of-pie splits
                    // (pos/val/percent/cust). Close-enough; residuals under review.
                    match split_type {
                        Some("auto") if split_pos.is_none() && cust.is_none() => {
                            (usize::MAX, OfPieSplit::Pos, None, Vec::new())
                        }
                        Some("pos") => {
                            if cust.is_some() {
                                return Err(unsupported());
                            }
                            let Some(pos) = split_pos else {
                                return Err(unsupported());
                            };
                            if !pos.is_finite() || pos < 1.0 || pos.fract() != 0.0 {
                                return Err(unsupported());
                            }
                            (pos as usize, OfPieSplit::Pos, None, Vec::new())
                        }
                        Some("val") | Some("percent") => {
                            if cust.is_some() {
                                return Err(unsupported());
                            }
                            let Some(pos) = split_pos else {
                                return Err(unsupported());
                            };
                            if !pos.is_finite() || pos < 0.0 {
                                return Err(unsupported());
                            }
                            let kind = if split_type == Some("val") {
                                OfPieSplit::Val
                            } else {
                                OfPieSplit::Percent
                            };
                            (3, kind, Some(pos), Vec::new())
                        }
                        Some("cust") => {
                            let Some(cust) = cust else {
                                return Err(unsupported());
                            };
                            if split_pos.is_some() {
                                return Err(unsupported());
                            }
                            let mut points = Vec::new();
                            for child in cust.element_children() {
                                if child.local_name() != "secondPiePt" {
                                    return Err(unsupported());
                                }
                                let idx = child
                                    .attr_local("val")
                                    .and_then(|s| s.parse::<usize>().ok())
                                    .ok_or_else(unsupported)?;
                                if !points.contains(&idx) {
                                    points.push(idx);
                                }
                            }
                            if points.is_empty() {
                                return Err(unsupported());
                            }
                            (3, OfPieSplit::Cust, None, points)
                        }
                        _ => return Err(unsupported()),
                    }
                } else {
                    // Omitted splitType is Excel auto: by position, last
                    // ceil(n/3) points (resolved once n is known, below).
                    (usize::MAX, OfPieSplit::Pos, None, Vec::new())
                };
            let gap = number_val(wrapper, "gapWidth").unwrap_or(150.0);
            let second = number_val(wrapper, "secondPieSize").unwrap_or(75.0);
            if !gap.is_finite() || gap < 0.0 || !second.is_finite() || second <= 0.0 {
                return Err(unsupported());
            }
            other = Some(OtherSpec {
                kind: OtherKind::OfPie,
                of_pie_gap: gap,
                second_pie_size: second,
                ser_lines: wrapper.child_by_local("serLines").is_some(),
                split_last,
                split_threshold,
                split_kind,
                split_points,
                bubble_scale: 100.0,
                of_pie_bar: typ == "bar",
                radar_style: RadarStyle::Marker,
                bubble_3d: false,
                bubble_size_width: false,
            });
            PlotKind::Pie
        }
        "radarChart" => {
            let style = wrapper
                .child_by_local("radarStyle")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            // Official F25 gold / Excel export is radarStyle=marker.
            // A slide may also paint standard (lines only) or filled
            // (filled polygon) close-enough. Residuals stay under review.
            let radar_style = match style {
                "marker" => RadarStyle::Marker,
                "standard" => RadarStyle::Standard,
                "filled" => RadarStyle::Filled,
                _ => return Err(unsupported()),
            };
            if flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            // Excel leftover stays hidden-only. A slide may paint official-like
            // visible radar labels via read_value_label_spec.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            other = Some(OtherSpec {
                kind: OtherKind::Radar,
                radar_style,
                ..OtherSpec::default()
            });
            PlotKind::StandardLine
        }
        "bubbleChart" => {
            if flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            // Excel leftover stays hidden-only. A slide may paint official-like
            // visible bubble labels via read_value_label_spec.
            // Excel leftover still rejects showNegBubbles. A slide may
            // accept the flag; negative-y bubbles use the existing scale,
            // and non-positive sizes stay unpainted. Hollow or inverted
            // negative-size rendering is not invented.
            if flag(wrapper, "showNegBubbles").unwrap_or(false) && !slide {
                return Err(unsupported());
            }
            // bubble3D paints a shaded sphere at the same 2D size and position
            // (Excel and slides).
            let bubble_3d = flag(wrapper, "bubble3D").unwrap_or(false);
            let scale = number_val(wrapper, "bubbleScale").unwrap_or(100.0);
            if !scale.is_finite() || scale <= 0.0 {
                return Err(unsupported());
            }
            // Official PowerPoint 16 sizeRepresents=w makes diameter
            // proportional to bubbleSize (area is the default). A slide
            // honors that relative mapping from package sizes only. Excel
            // leftover stays on the existing area scale.
            let bubble_size_width = slide
                && wrapper
                    .child_by_local("sizeRepresents")
                    .and_then(|el| el.attr_local("val"))
                    == Some("w");
            other = Some(OtherSpec {
                kind: OtherKind::Bubble,
                bubble_scale: scale,
                bubble_3d,
                bubble_size_width,
                ..OtherSpec::default()
            });
            PlotKind::Scatter { connect: false }
        }
        "stockChart" => {
            let nser = wrapper
                .element_children()
                .filter(|el| el.local_name() == "ser")
                .count();
            // HLC (3 series) or OHLC (4 series) with hiLowLines. Official Excel
            // Chart.Export of OHLC writes upDownBars; require that gap encoding
            // when present (same official_like_up_down_bars lock slides used).
            if wrapper.child_by_local("hiLowLines").is_none() {
                return Err(unsupported());
            }
            let up_down = wrapper.child_by_local("upDownBars");
            let up_down_ok = up_down.and_then(official_like_up_down_bars).is_some();
            if up_down.is_some() && !up_down_ok {
                return Err(unsupported());
            }
            if !(nser == 3 || (nser == 4 && up_down_ok)) {
                return Err(unsupported());
            }
            // Excel leftover stays hidden-only. A slide may paint official-like
            // visible stock labels via read_value_label_spec.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            other = Some(OtherSpec {
                kind: OtherKind::Stock,
                ..OtherSpec::default()
            });
            PlotKind::StandardLine
        }
        "surfaceChart" => {
            let wf = flag(wrapper, "wireframe").unwrap_or(false);
            // Contour (wireframe=0) and wireframe contour both export from
            // official Excel; paint_surface_top draws filled bands or a mesh.
            wireframe = wf;
            // Excel leftover stays hidden-only. Official contour showVal is
            // inert (no cell labels). A slide still accepts the chart.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            other = Some(OtherSpec {
                kind: OtherKind::SurfaceTop,
                ..OtherSpec::default()
            });
            PlotKind::StandardArea
        }
        "bar3DChart" => {
            let dir = wrapper
                .child_by_local("barDir")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("col");
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("clustered");
            let shape = wrapper
                .child_by_local("shape")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("box");
            // Official Excel Chart.Export covers col/bar × clustered/stacked/
            // percentStacked/standard with shape=box. Non-box prism shapes stay NI.
            if shape != "box" {
                return Err(unsupported());
            }
            if !matches!(dir, "col" | "bar") {
                return Err(unsupported());
            }
            stacking = match grouping {
                "clustered" | "standard" => Stacking::Clustered,
                "stacked" => Stacking::Stacked,
                "percentStacked" => Stacking::PercentStacked,
                _ => return Err(unsupported()),
            };
            // standard is only meaningful for columns (series along Z).
            if grouping == "standard" && dir != "col" {
                return Err(unsupported());
            }
            if flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            // Excel leftover_3d stays hidden-only. A slide may paint
            // official-like visible labels via read_value_label_spec.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            match dir {
                "col" => PlotKind::ClusteredColumn,
                "bar" => PlotKind::ClusteredBar,
                _ => return Err(unsupported()),
            }
        }
        "line3DChart" => {
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            if grouping != "standard" || flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            // Excel leftover_3d stays hidden-only. A slide may paint
            // official-like visible labels via read_value_label_spec.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            PlotKind::StandardLine
        }
        "area3DChart" => {
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            stacking = match grouping {
                "standard" => Stacking::Clustered,
                "stacked" => Stacking::Stacked,
                "percentStacked" => Stacking::PercentStacked,
                _ => return Err(unsupported()),
            };
            if flag(wrapper, "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            // Excel leftover_3d stays hidden-only. A slide may paint
            // official-like visible labels via read_value_label_spec.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            let blanks_el = chart.child_by_local("dispBlanksAs");
            let blanks = blanks_el
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            area_missing_as_zero = blanks_el.is_none() || blanks == "zero" || blanks == "span";
            if blanks != "gap" && !area_missing_as_zero {
                return Err(unsupported());
            }
            PlotKind::StandardArea
        }
        "pie3DChart" => {
            if wrapper
                .element_children()
                .filter(|el| el.local_name() == "ser")
                .count()
                != 1
            {
                return Err(unsupported());
            }
            // Excel leftover_3d stays hidden-only. A slide may paint
            // official-like visible labels via read_value_label_spec.
            if !slide {
                data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            }
            if plot
                .element_children()
                .any(|el| matches!(el.local_name(), "valAx" | "catAx" | "dateAx" | "serAx"))
            {
                return Err(unsupported());
            }
            PlotKind::Pie
        }
        "surface3DChart" => {
            let wf = flag(wrapper, "wireframe").unwrap_or(false);
            // 3D surface and 3D wireframe both export from official Excel;
            // draw_surface_mesh fills bands or strokes the mesh.
            wireframe = wf;
            data_labels_hidden(wrapper.child_by_local("dLbls"))?;
            PlotKind::StandardArea
        }
        _ => return Err(unsupported()),
    };
    // Official F31 gold is a single standard line or area wrapper. Combo
    // and secondary encodings with drop/hiLow/upDown stay NI (no gold).
    if wrappers.len() > 1 && (drop_lines || hi_low_lines || up_down_bars) {
        return Err(unsupported());
    }
    // A slide volume stock is barChart + stockChart sharing the primary
    // axis pair. Read hiLow / upDown from the stock wrapper after the
    // F31 combo-decor gate so Excel leftovers stay NI.
    if official_like_volume_stock_combo(&wrappers) {
        // Volume stock paints as clustered columns (volume) plus hiLow/upDown
        // from the stockChart wrapper — not OtherKind::Stock / paint_stock.
        let stock = wrappers[1];
        hi_low_lines = stock.child_by_local("hiLowLines").is_some();
        if let Some(ud) = stock.child_by_local("upDownBars") {
            if let Some(gap) = official_like_up_down_bars(ud) {
                up_down_bars = true;
                up_down_gap = Some(gap);
            }
        }
    }
    let chart3d = match wrapper.local_name() {
        "bar3DChart" => {
            let dir = wrapper
                .child_by_local("barDir")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("col");
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("clustered");
            Some(match (dir, grouping) {
                ("col", "clustered") => Chart3DKind::ColumnClustered,
                ("col", "stacked") => Chart3DKind::ColumnStacked,
                ("col", "percentStacked") => Chart3DKind::ColumnPercent,
                ("col", "standard") => Chart3DKind::Column,
                ("bar", "clustered") => Chart3DKind::BarClustered,
                ("bar", "stacked") => Chart3DKind::BarStacked,
                ("bar", "percentStacked") => Chart3DKind::BarPercent,
                _ => Chart3DKind::ColumnClustered,
            })
        }
        "line3DChart" => Some(Chart3DKind::Line),
        "area3DChart" => {
            let grouping = wrapper
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            Some(match grouping {
                "stacked" => Chart3DKind::AreaStacked,
                "percentStacked" => Chart3DKind::AreaPercent,
                _ => Chart3DKind::Area,
            })
        }
        "pie3DChart" => Some(Chart3DKind::Pie),
        "surface3DChart" => Some(Chart3DKind::Surface),
        _ => None,
    };
    let view3d = if chart3d.is_some()
        || matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::SurfaceTop))
    {
        Some(read_view3d(chart, wrapper))
    } else {
        None
    };
    if matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::SurfaceTop)) {
        // Official F25 surfaceChart gold is a top-down contour: rotX=90,
        // rotY=0, rAngAx=0, perspective=0, wireframe=0. Other views stay NI.
        let v = view3d.as_ref().ok_or_else(unsupported)?;
        if (v.rot_x - 90.0).abs() > 1e-6
            || v.rot_y.abs() > 1e-6
            || v.right_angle_axes
            || v.perspective.abs() > 1e-6
        {
            return Err(unsupported());
        }
    }
    if chart3d.is_some() && locked_secondary.is_some() {
        return Err(unsupported());
    }
    let mut source_group_legend = false;
    if let Some(sec) = &locked_secondary {
        // Official F21 still-NI gold: same-type clustered bar, standard area
        // (midCat already opened by F16), omitted min/max, and one official
        // clustered-column + standard-line combo. Close-enough composition
        // of already-locked pairing and paint paths; not a unique official
        // matrix lock, and not a general F26 heterogeneous-combo lock.
        // barChart covers both clustered bar and clustered column; a mixed
        // bar+col secondary must not be treated as two same-type bars.
        let same_wrapper = wrappers[1].local_name() == wrapper.local_name()
            && bar_chart_dir(wrappers[1]) == bar_chart_dir(wrapper);
        let official_col_line_combo =
            kind == PlotKind::ClusteredColumn && wrappers[1].local_name() == "lineChart";
        // Official F26-5: clustered bar + standard line on a right valAx.
        // Close-enough composition, not a general F26 combo lock.
        let official_bar_line_combo =
            kind == PlotKind::ClusteredBar && wrappers[1].local_name() == "lineChart";
        // Slide-only composition of already-locked secondary axes with
        // area or reversed line wrappers. Excel leftover gates stay closed.
        let official_col_area_combo =
            slide && kind == PlotKind::ClusteredColumn && wrappers[1].local_name() == "areaChart";
        let official_area_line_combo =
            slide && kind == PlotKind::StandardArea && wrappers[1].local_name() == "lineChart";
        let official_bar_area_combo =
            slide && kind == PlotKind::ClusteredBar && wrappers[1].local_name() == "areaChart";
        let official_line_area_combo =
            slide && kind == PlotKind::StandardLine && wrappers[1].local_name() == "areaChart";
        let official_area_col_combo =
            slide && kind == PlotKind::StandardArea && bar_chart_dir(wrappers[1]) == Some("col");
        let official_bar_col_combo =
            slide && kind == PlotKind::ClusteredBar && bar_chart_dir(wrappers[1]) == Some("col");
        let official_line_col_combo =
            slide && kind == PlotKind::StandardLine && bar_chart_dir(wrappers[1]) == Some("col");
        let official_line_bar_combo =
            slide && kind == PlotKind::StandardLine && bar_chart_dir(wrappers[1]) == Some("bar");
        let official_area_bar_combo =
            slide && kind == PlotKind::StandardArea && bar_chart_dir(wrappers[1]) == Some("bar");
        let official_col_bar_combo =
            slide && kind == PlotKind::ClusteredColumn && bar_chart_dir(wrappers[1]) == Some("bar");
        let official_three_secondary =
            slide && wrappers.len() == 3 && official_like_slide_secondary_wrappers(&wrappers);
        if official_three_secondary {
            // Validated below by the per-wrapper type helper, series count,
            // and primary/secondary axId pairing.
        } else if same_wrapper {
            if !matches!(
                kind,
                PlotKind::ClusteredColumn
                    | PlotKind::ClusteredBar
                    | PlotKind::StandardLine
                    | PlotKind::StandardArea
            ) {
                return Err(unsupported());
            }
        } else if !official_col_line_combo
            && !official_bar_line_combo
            && !official_col_area_combo
            && !official_area_line_combo
            && !official_bar_area_combo
            && !official_line_area_combo
            && !official_area_col_combo
            && !official_bar_col_combo
            && !official_line_col_combo
            && !official_line_bar_combo
            && !official_area_bar_combo
            && !official_col_bar_combo
            && !official_like_volume_stock_combo(&wrappers)
        {
            return Err(unsupported());
        }
        if stacking != Stacking::Clustered {
            return Err(unsupported());
        }
        if kind == PlotKind::ClusteredColumn && same_wrapper {
            let dir = wrappers[1]
                .child_by_local("barDir")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("bar");
            let grouping = wrappers[1]
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("clustered");
            if dir != "col" || grouping != "clustered" {
                return Err(unsupported());
            }
        }
        if kind == PlotKind::ClusteredBar && same_wrapper {
            let dir = wrappers[1]
                .child_by_local("barDir")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("col");
            let grouping = wrappers[1]
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("clustered");
            if dir != "bar" || grouping != "clustered" {
                return Err(unsupported());
            }
        }
        if official_area_col_combo || official_bar_col_combo || official_line_col_combo {
            let dir = wrappers[1]
                .child_by_local("barDir")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("bar");
            let grouping = wrappers[1]
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("clustered");
            if dir != "col" || grouping != "clustered" {
                return Err(unsupported());
            }
        }
        if official_line_bar_combo || official_area_bar_combo || official_col_bar_combo {
            let dir = wrappers[1]
                .child_by_local("barDir")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("col");
            let grouping = wrappers[1]
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("clustered");
            if dir != "bar" || grouping != "clustered" {
                return Err(unsupported());
            }
        }
        if wrappers[1].local_name() == "lineChart"
            && (kind == PlotKind::StandardLine
                || official_col_line_combo
                || official_bar_line_combo
                || official_area_line_combo)
        {
            let grouping = wrappers[1]
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            if grouping != "standard"
                || flag(wrappers[1], "varyColors").unwrap_or(false)
                || flag(wrappers[1], "smooth").unwrap_or(false)
            {
                return Err(unsupported());
            }
        }
        if official_col_area_combo
            || official_bar_area_combo
            || official_line_area_combo
            || (kind == PlotKind::StandardArea && same_wrapper)
        {
            let grouping = wrappers[1]
                .child_by_local("grouping")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("standard");
            if grouping != "standard" || flag(wrappers[1], "varyColors").unwrap_or(false) {
                return Err(unsupported());
            }
            for child in wrappers[1].element_children() {
                if matches!(child.local_name(), "dropLines") {
                    return Err(unsupported());
                }
            }
            data_labels_hidden(wrappers[1].child_by_local("dLbls"))?;
        }
        if same_wrapper {
            let gap1 = number_val(wrappers[1], "gapWidth").unwrap_or(150.0);
            let over1 = number_val(wrappers[1], "overlap").unwrap_or(0.0);
            if (gap1 - number_val(wrapper, "gapWidth").unwrap_or(150.0)).abs() > 1e-9
                || (over1 - number_val(wrapper, "overlap").unwrap_or(0.0)).abs() > 1e-9
            {
                return Err(unsupported());
            }
        }
        let volume_stock_sec = official_like_volume_stock_combo(&wrappers);
        // 两个包装各占一根值轴。柱包装实际占用主轴时，折线必在次轴，图例才按源分组。
        let mut any_primary = false;
        let mut any_secondary = false;
        for wrap in &wrappers {
            let (mut uses_primary, mut uses_secondary) = (false, false);
            for id in wrap
                .element_children()
                .filter(|el| el.local_name() == "axId")
                .filter_map(|el| el.attr_local("val"))
            {
                uses_primary |= id == sec.primary_val_id;
                uses_secondary |= id == sec.secondary_val_id;
            }
            if uses_primary == uses_secondary {
                return Err(unsupported());
            }
            let allow_primary_clusters = excel_workbook
                && !slide
                && wrappers.len() == 2
                && official_col_line_combo
                && uses_primary
                && wrap.local_name() == "barChart";
            source_group_legend |= allow_primary_clusters;
            any_primary |= uses_primary;
            any_secondary |= uses_secondary;
            let nser = wrap
                .element_children()
                .filter(|el| el.local_name() == "ser")
                .count();
            // 成交量股价：柱包装 1 条系列，股价包装 3 条（HLC）或 4 条（OHLC）。
            if volume_stock_sec {
                if wrap.local_name() == "barChart" && nser != 1 {
                    return Err(unsupported());
                }
                if wrap.local_name() == "stockChart" && nser != 3 && nser != 4 {
                    return Err(unsupported());
                }
            } else if official_col_line_combo || official_bar_line_combo {
                if wrap.local_name() == "lineChart" {
                    if !(1..=6).contains(&nser) {
                        return Err(unsupported());
                    }
                } else if nser == 0 || (nser > 1 && !allow_primary_clusters) {
                    return Err(unsupported());
                }
            } else if nser != 1 {
                return Err(unsupported());
            }
        }
        if !any_primary || !any_secondary {
            return Err(unsupported());
        }
        let _ = sec;
    }
    let vary = if kind == PlotKind::Pie {
        flag(wrapper, "varyColors").unwrap_or(true)
    } else {
        flag(wrapper, "varyColors").unwrap_or(false)
    };
    let mut gap_width = number_val(wrapper, "gapWidth").unwrap_or(150.0);
    if let Some(gap) = up_down_gap {
        gap_width = gap;
    }
    let mut overlap = number_val(wrapper, "overlap").unwrap_or(0.0);
    // Official Excel 16 stacked / percentStacked barChart writes overlap=100.
    // lineChart / areaChart have no overlap element. A package that only
    // changes grouping (no overlap element) still paints as fully overlapping
    // stacked bars/columns, close enough to Office — including Excel host so
    // insertChart / setChartType stacked col/bar export without a second pass.
    if stacking != Stacking::Clustered
        && matches!(kind, PlotKind::ClusteredColumn | PlotKind::ClusteredBar)
    {
        match number_val(wrapper, "overlap") {
            Some(v) if (v - 100.0).abs() <= 1e-9 => {}
            Some(_) => return Err(unsupported()),
            None => overlap = 100.0,
        }
    }
    let mut series = Vec::new();
    let ser_wrappers: Vec<&Element> = if locked_secondary.is_some() || wrappers.len() >= 2 {
        wrappers.clone()
    } else {
        vec![wrapper]
    };
    let chart_kind = kind;
    let mut legend_source_at = 0usize;
    let workbook_bubble = excel_workbook
        && other
            .as_ref()
            .is_some_and(|spec| spec.kind == OtherKind::Bubble)
        && !plot.element_children().any(|el| {
            el.local_name() == "valAx"
                && el
                    .child_by_local("scaling")
                    .is_some_and(|scaling| scaling.child_by_local("logBase").is_some())
        });
    for wrap in &ser_wrappers {
        let kind = match wrap.local_name() {
            "barChart" => {
                let dir = wrap
                    .child_by_local("barDir")
                    .and_then(|el| el.attr_local("val"))
                    .unwrap_or("bar");
                match dir {
                    "col" => PlotKind::ClusteredColumn,
                    "bar" => PlotKind::ClusteredBar,
                    _ => return Err(unsupported()),
                }
            }
            "lineChart" | "stockChart" => PlotKind::StandardLine,
            "areaChart" => PlotKind::StandardArea,
            // Official insertChart col+scatter on shared cat/val axes writes
            // category strings in xVal. Paint as a standard line+marker on the
            // category slots. Standalone scatter keeps PlotKind::Scatter.
            "scatterChart" if slide && !matches!(chart_kind, PlotKind::Scatter { .. }) => {
                PlotKind::StandardLine
            }
            "pieChart" if slide && !matches!(chart_kind, PlotKind::Pie) => PlotKind::Pie,
            _ => kind,
        };
        let on_secondary = locked_secondary.as_ref().is_some_and(|sec| {
            wrap.element_children()
                .filter(|el| el.local_name() == "axId")
                .filter_map(|el| el.attr_local("val"))
                .any(|id| id == sec.secondary_val_id)
        });
        for ser in wrap
            .element_children()
            .filter(|el| el.local_name() == "ser")
        {
            let order = number_val(ser, "order").unwrap_or(series.len() as f64) as usize;
            let (values, x_values) =
                if wrap.local_name() == "scatterChart" && matches!(kind, PlotKind::StandardLine) {
                    // Shared-primary combo: yVal on the category axis, same as a line.
                    let values = series_numbers(ser.child_by_local("yVal"), sheet, cells);
                    if values.is_empty() {
                        continue;
                    }
                    (values, Vec::new())
                } else if matches!(kind, PlotKind::Scatter { .. }) {
                    let ys = series_numbers(ser.child_by_local("yVal"), sheet, cells);
                    let x_val = ser.child_by_local("xVal");
                    let xs = workbook_bubble
                        .then(|| bubble_category_positions(x_val, ys.len()))
                        .flatten()
                        .unwrap_or_else(|| {
                            let values = series_numbers(x_val, sheet, cells);
                            if values.iter().any(|v| v.is_some_and(|n| n.is_finite())) {
                                values
                            } else {
                                cache_numeric_strings(x_val)
                            }
                        });
                    if xs.is_empty() && ys.is_empty() {
                        continue;
                    }
                    if !xs.iter().any(|v| v.is_some_and(|n| n.is_finite()))
                        || !ys.iter().any(|v| v.is_some_and(|n| n.is_finite()))
                    {
                        return Err(unsupported());
                    }
                    (ys, xs)
                } else {
                    let values = series_numbers(ser.child_by_local("val"), sheet, cells);
                    // Official all-empty pies omit every val cache pt while keeping
                    // category pts. Do not drop that series here; the category domain
                    // is applied below. Do not size the domain from untrusted ptCount
                    // alone.
                    if values.is_empty() && kind != PlotKind::Pie {
                        continue;
                    }
                    (values, Vec::new())
                };
            let label_spec = if matches!(
                kind,
                PlotKind::ClusteredColumn
                    | PlotKind::ClusteredBar
                    | PlotKind::StandardLine
                    | PlotKind::StandardArea
                    | PlotKind::Pie
            ) || (slide && matches!(kind, PlotKind::Scatter { .. }))
                || wrap.local_name() == "bubbleChart"
            {
                // Item 7: Excel pie/doughnut/of-pie labels via the same
                // read_value_label_spec path slides already used.
                read_value_label_spec(wrap, ser, kind, slide)?
            } else {
                data_labels_hidden(ser.child_by_local("dLbls"))?;
                None
            };
            // Excel leftover thresholds still reject a labelled secondary series.
            // A slide may place official-like secondary labels on the secondary scale.
            if on_secondary && label_spec.is_some() && !slide {
                return Err(unsupported());
            }
            let mut value_label = label_spec.map(|spec| spec.position);
            let mut label_show_val = label_spec.map(|spec| spec.show_val).unwrap_or(false);
            let label_show_cat = label_spec.map(|spec| spec.show_cat).unwrap_or(false);
            let label_show_percent = label_spec.map(|spec| spec.show_percent).unwrap_or(false);
            let label_show_ser = label_spec.map(|spec| spec.show_ser).unwrap_or(false);
            let label_show_legend_key =
                label_spec.map(|spec| spec.show_legend_key).unwrap_or(false);
            let label_show_bubble_size = label_spec
                .map(|spec| spec.show_bubble_size)
                .unwrap_or(false);
            let label_num_format = label_spec
                .map(|spec| spec.num_format)
                .unwrap_or(LabelNumFormat::General);
            let mut shown_label_points = Vec::new();
            if value_label.is_some()
                && values
                    .iter()
                    .flatten()
                    .any(|v| value_label_text(*v).is_none())
            {
                return Err(unsupported());
            }
            let (error_points, unavailable_points) = if matches!(
                kind,
                PlotKind::StandardLine | PlotKind::ClusteredColumn | PlotKind::ClusteredBar
            ) {
                series_error_points(ser.child_by_local("val"), sheet, cells, values.len())
            } else {
                (Vec::new(), Vec::new())
            };
            // Explicit area zero is locked only for true blanks / omitted cache
            // points. Official area span also locks #N/A as a baseline V, but
            // other errors stay NI under both modes.
            if kind == PlotKind::StandardArea
                && area_missing_as_zero
                && chart.child_by_local("dispBlanksAs").is_some()
            {
                let (errors, unavailable) =
                    series_error_points(ser.child_by_local("val"), sheet, cells, values.len());
                let blanks = chart
                    .child_by_local("dispBlanksAs")
                    .and_then(|el| el.attr_local("val"))
                    .unwrap_or("gap");
                let unverified = errors
                    .iter()
                    .zip(&unavailable)
                    .any(|(error, na)| *error && (blanks != "span" || !*na));
                if unverified {
                    return Err(unsupported());
                }
            }
            // Like the bubble-only flag, NA-as-blank is inert without NA points.
            // Do not reject a fully numeric ordinary line for an inactive option.
            if matches!(
                kind,
                PlotKind::StandardLine | PlotKind::ClusteredColumn | PlotKind::ClusteredBar
            ) && unavailable_points.iter().any(|na| *na)
                && find_deep(root, "dispNaAsBlank")
                    .is_some_and(|e| !matches!(e.attr_local("val"), Some("0" | "false" | "off")))
            {
                return Err(unsupported());
            }
            if value_label.is_some()
                && error_points
                    .iter()
                    .zip(&unavailable_points)
                    .any(|(error, na)| *error && !na)
            {
                return Err(unsupported());
            }
            if matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Bubble)) {
                if flag(ser, "bubble3D").unwrap_or(false) {
                    if let Some(spec) = other.as_mut() {
                        spec.bubble_3d = true;
                    }
                }
                for point in ser.element_children().filter(|el| el.local_name() == "dPt") {
                    if flag(point, "bubble3D").unwrap_or(false) {
                        if let Some(spec) = other.as_mut() {
                            spec.bubble_3d = true;
                        }
                    }
                }
            }
            let name =
                series_name(ser, sheet, cells).unwrap_or_else(|| format!("系列{}", order + 1));
            let mut line_color = None;
            let mut fill_alpha = 255u8;
            let mut area_no_fill = false;
            let mut area_pattern = None;
            let mut area_linear = None;
            let style = match kind {
                PlotKind::ClusteredColumn | PlotKind::ClusteredBar => LineSeriesStyle {
                    join: stroke::Join::Round,
                    dash: None,
                    cap: stroke::Cap::Round,
                    color: series_color(ser, accents),
                    visible: false,
                    width: 0.0,
                    marker: MarkerKind::None,
                    marker_color: None,
                    marker_hollow: false,
                    marker_line: None,
                    smooth: false,
                },
                PlotKind::StandardLine => {
                    let mut style = read_line_series(ser, accents, dpi, order, true, slide)?;
                    // Volume stock price series: official Excel shows hiLow /
                    // upDown / close markers only — no connecting polyline.
                    if official_like_volume_stock_combo(&wrappers)
                        && wrap.local_name() == "stockChart"
                    {
                        style.visible = false;
                    }
                    // Official F28 gold is a single standard lineChart
                    // (wrapper smooth=0) with per-series c:smooth. Combo,
                    // radar, stacked, 3D, and dashed pens stay NI on Excel.
                    // A slide may also paint an official-like smooth line in
                    // a shared-primary combo, inheriting wrapper c:smooth
                    // when the series flag is omitted. Official PowerPoint 16
                    // also paints stacked or percentStacked line series
                    // c:smooth=1; a slide reuses the existing smooth polyline
                    // on the cumulative stacked run.
                    if slide {
                        style.smooth = flag(ser, "smooth")
                            .unwrap_or(flag(wrap, "smooth").unwrap_or(style.smooth));
                    }
                    if style.smooth
                        && (stacking != Stacking::Clustered
                            || wrappers.len() > 1
                            || chart3d.is_some()
                            || matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Radar))
                            || style.dash.is_some())
                    {
                        let slide_combo_smooth = slide
                            && wrappers.len() > 1
                            && stacking == Stacking::Clustered
                            && chart3d.is_none()
                            && !matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Radar))
                            && style.dash.is_none();
                        let slide_stacked_smooth = slide
                            && stacking != Stacking::Clustered
                            && wrappers.len() == 1
                            && chart3d.is_none()
                            && !matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Radar))
                            && style.dash.is_none();
                        if !slide_combo_smooth && !slide_stacked_smooth {
                            return Err(unsupported());
                        }
                    }
                    style
                }
                PlotKind::StandardArea => {
                    let allow_complex_fills = stacking == Stacking::Clustered
                        && wrappers.len() == 1
                        && chart3d.is_none()
                        && !on_secondary;
                    let area = read_area_series(ser, accents, dpi, allow_complex_fills, slide)?;
                    line_color = area.line_color;
                    fill_alpha = area.fill_alpha;
                    area_no_fill = area.no_fill;
                    area_pattern = area.pattern;
                    area_linear = area.linear;
                    LineSeriesStyle {
                        join: stroke::Join::Round,
                        dash: area.dash,
                        cap: stroke::Cap::Round,
                        color: area.fill,
                        visible: area.line_visible,
                        width: area.line_width,
                        marker: MarkerKind::None,
                        marker_color: None,
                        marker_hollow: false,
                        marker_line: None,
                        smooth: false,
                    }
                }
                PlotKind::Pie => read_pie_series_style(
                    ser,
                    accents,
                    dpi,
                    chart3d.is_none()
                        && (wrapper.local_name() == "pieChart"
                            || (slide && wrapper.local_name() == "doughnutChart")),
                    slide,
                )?,
                PlotKind::Scatter { connect } => {
                    let mut style = read_line_series(ser, accents, dpi, order, false, slide)?;
                    // Official PowerPoint 16 paints a scatter series with an
                    // official-like a:prstDash. A slide reuses the existing
                    // dashed stroke. Non-round caps stay NI. Excel leftover
                    // still rejects a dashed scatter pen.
                    if style.cap != stroke::Cap::Round || (style.dash.is_some() && !slide) {
                        return Err(unsupported());
                    }
                    if !connect {
                        style.visible = false;
                    }
                    // Explicit series c:smooth wins. When the flag is omitted,
                    // official-like scatterStyle=smooth/smoothMarker still curves.
                    style.smooth = flag(ser, "smooth").unwrap_or(scatter_wrapper_smooth);
                    style
                }
            };
            if series.len() <= order {
                series.resize_with(order + 1, Series::default);
            }
            let is_bar = matches!(kind, PlotKind::ClusteredBar | PlotKind::ClusteredColumn);
            let mut point_inversion = vec![None; values.len()];
            if is_bar {
                for point in ser.element_children().filter(|el| el.local_name() == "dPt") {
                    if let Some(invert) = flag(point, "invertIfNegative") {
                        let index = number_val(point, "idx").ok_or_else(unsupported)?;
                        if !index.is_finite()
                            || index < 0.0
                            || index.fract() != 0.0
                            || index as usize >= point_inversion.len()
                            || point_inversion[index as usize].is_some()
                        {
                            return Err(unsupported());
                        }
                        point_inversion[index as usize] = Some(invert);
                    }
                }
            }
            let negative_outline = if is_bar {
                ser.child_by_local("spPr")
                    .and_then(|sp| sp.child_by_local("ln"))
                    .map(|ln| read_solid_ln(ln, accents, dpi.pt_to_px_font(0.75), dpi))
                    .transpose()?
            } else {
                None
            };
            let values_len = values.len();
            let mut series_color = style.color;
            let mut bar_outline = None;
            let mut point_bar_outline = vec![None; values_len];
            if slide && is_bar {
                let allow_complex_fills = matches!(
                    stacking,
                    Stacking::Clustered | Stacking::Stacked | Stacking::PercentStacked
                ) && wrappers.len() == 1
                    && chart3d.is_none()
                    && !on_secondary;
                if allow_complex_fills {
                    if let Some(sp) = ser.child_by_local("spPr") {
                        bar_outline = read_slide_official_like_bar_outline(sp, accents);
                        if let Some(fill) = read_slide_col_bar_complex_fill(sp, accents) {
                            match fill {
                                SlideColBarFill::NoFill => area_no_fill = true,
                                SlideColBarFill::Solid(color) => series_color = Some(color),
                                SlideColBarFill::Pattern(patt) => {
                                    series_color = Some(patt.fg);
                                    area_pattern = Some(patt);
                                }
                                SlideColBarFill::Linear(grad) => {
                                    series_color = Some(grad.sample(0.0));
                                    area_linear = Some(grad);
                                }
                            }
                        }
                    }
                }
            }
            let mut point_bar_fill = vec![None; values_len];
            if slide && is_bar {
                let allow_point_fills = matches!(
                    stacking,
                    Stacking::Clustered | Stacking::Stacked | Stacking::PercentStacked
                ) && wrappers.len() == 1
                    && chart3d.is_none()
                    && !on_secondary;
                if allow_point_fills {
                    for point in ser.element_children().filter(|el| el.local_name() == "dPt") {
                        let Some(idx) = number_val(point, "idx") else {
                            continue;
                        };
                        if !idx.is_finite() || idx < 0.0 || idx.fract() != 0.0 {
                            continue;
                        }
                        let index = idx as usize;
                        if index >= point_bar_fill.len() {
                            continue;
                        }
                        if let Some(sp) = point.child_by_local("spPr") {
                            point_bar_outline[index] =
                                read_slide_official_like_bar_outline(sp, accents);
                            if let Some(fill) = read_slide_col_bar_complex_fill(sp, accents) {
                                point_bar_fill[index] = Some(fill);
                            }
                        }
                    }
                }
            }
            if slide && matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Bubble)) {
                if let Some(sp) = ser.child_by_local("spPr") {
                    if matches!(
                        read_slide_col_bar_complex_fill(sp, accents),
                        Some(SlideColBarFill::NoFill)
                    ) {
                        area_no_fill = true;
                    }
                }
            }
            let (point_markers, trendline, err_bars) = if matches!(
                kind,
                PlotKind::StandardLine | PlotKind::StandardArea | PlotKind::Scatter { .. }
            ) {
                let decorations_ok = stacking == Stacking::Clustered
                    && wrappers.len() == 1
                    && chart3d.is_none()
                    && !on_secondary;
                if decorations_ok {
                    read_official_like_series_decor(ser, accents, dpi, values_len, kind, slide)?
                } else {
                    for name in ["dPt", "trendline", "errBars"] {
                        if ser.child_by_local(name).is_some() {
                            return Err(unsupported());
                        }
                    }
                    (vec![None; values_len], Vec::new(), Vec::new())
                }
            } else if slide && matches!(kind, PlotKind::ClusteredColumn | PlotKind::ClusteredBar) {
                // Slide-only official-like linear trendline and y/fixedVal error
                // bars on a clustered column or bar. Excel leftover still drops
                // these children. dPt invertIfNegative is already applied above.
                let decorations_ok = stacking == Stacking::Clustered
                    && wrappers.len() == 1
                    && chart3d.is_none()
                    && !on_secondary;
                if decorations_ok {
                    read_official_like_col_bar_decor(ser)?
                } else {
                    (Vec::new(), Vec::new(), Vec::new())
                }
            } else {
                (Vec::new(), Vec::new(), Vec::new())
            };
            let deleted_label_points = {
                let kinds = matches!(
                    kind,
                    PlotKind::ClusteredColumn | PlotKind::ClusteredBar | PlotKind::StandardLine
                );
                let mut visibility = if kinds {
                    read_deleted_label_points(ser.child_by_local("dLbls"), values_len)?
                } else {
                    PointLabelVisibility {
                        deleted: Vec::new(),
                        shown: Vec::new(),
                    }
                };
                if slide && kinds {
                    let wrapper_vis =
                        read_deleted_label_points(wrap.child_by_local("dLbls"), values_len)?;
                    visibility = merge_point_label_visibility(wrapper_vis, visibility);
                }
                if value_label.is_none() && !visibility.shown.is_empty() {
                    // Excel leftover still rejects per-point showVal when the
                    // series default is hidden. A slide paints those points
                    // with the kind's default position and showVal only; it
                    // does not invent series or category caption flags.
                    if !slide {
                        return Err(unsupported());
                    }
                    value_label = Some(match kind {
                        PlotKind::ClusteredColumn | PlotKind::ClusteredBar => {
                            ValueLabel::OutsideEnd
                        }
                        PlotKind::StandardLine => ValueLabel::Right,
                        _ => return Err(unsupported()),
                    });
                    label_show_val = true;
                    shown_label_points = visibility.shown.clone();
                    if shown_label_points.iter().any(|&idx| {
                        values
                            .get(idx)
                            .and_then(|v| *v)
                            .is_some_and(|v| value_label_text(v).is_none())
                    }) {
                        return Err(unsupported());
                    }
                }
                visibility.deleted
            };
            let legend_source_order = source_group_legend.then(|| {
                let index = legend_source_at;
                legend_source_at += 1;
                index
            });
            series[order] = Series {
                name,
                values,
                color: series_color,
                slot: order,
                line_visible: style.visible,
                line_width: style.width,
                line_cap: style.cap,
                line_join: style.join,
                line_dash: style.dash,
                marker: style.marker,
                marker_color: style.marker_color,
                marker_hollow: style.marker_hollow,
                marker_line: style.marker_line,
                line_color,
                x_values,
                // OOXML default invertIfNegative is true, but official stacked
                // bar/column paints still export when the flag is omitted.
                // Treat an omitted flag as false for stacked / percentStacked
                // so grouping-only stacked columns/bars can paint on Excel host.
                invert_if_negative: is_bar
                    && flag(ser, "invertIfNegative").unwrap_or(stacking == Stacking::Clustered),
                point_inversion,
                negative_outline,
                value_label,
                label_show_val,
                label_show_cat,
                label_show_percent,
                label_show_ser,
                label_show_legend_key,
                label_show_bubble_size,
                label_num_format,
                deleted_label_points,
                shown_label_points,
                error_points,
                unavailable_points,
                span_blanks: kind == PlotKind::StandardLine
                    && chart
                        .child_by_local("dispBlanksAs")
                        .and_then(|el| el.attr_local("val"))
                        == Some("span"),
                on_secondary,
                legend_source_order,
                plot_kind: kind,
                bubble_sizes: if matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Bubble)) {
                    series_numbers(ser.child_by_local("bubbleSize"), sheet, cells)
                } else {
                    Vec::new()
                },
                smooth: style.smooth,
                point_markers,
                trendline,
                err_bars,
                fill_alpha,
                area_no_fill,
                area_pattern,
                area_linear,
                point_bar_fill,
                bar_outline,
                point_bar_outline,
            };
        }
    }
    // Official Excel 16 Chart.Export of a standard pieChart with more than
    // one official-like series paints a single pie from the series with the
    // lowest c:order (then the lowest c:idx). F34 gold slice proportions
    // match that series (10/20/30/40), not a later series, and the layout is
    // the existing single-pie layout. This is a selection RULE from that
    // matrix, not an invented first-or-last layout.
    if kind == PlotKind::Pie {
        let (_painted_el, painted_order) = pie_painted_series(wrapper).ok_or_else(unsupported)?;
        if painted_order >= series.len() {
            return Err(unsupported());
        }
        let painted = std::mem::take(&mut series[painted_order]);
        series.clear();
        series.push(painted);
    }
    // Official all-empty pies keep category cache points but omit every val
    // pt. Do not drop that series before the category domain is applied.
    if kind != PlotKind::Pie {
        series.retain(|ser| !ser.values.is_empty() || !ser.x_values.is_empty());
    }
    if series.is_empty() {
        return Err(unsupported());
    }
    let mut n = series
        .iter()
        .map(|ser| {
            ser.values
                .len()
                .max(ser.x_values.len())
                .max(ser.bubble_sizes.len())
        })
        .max()
        .unwrap_or(0);
    if n == 0 && kind != PlotKind::Pie {
        return Err(unsupported());
    }
    let mut categories = if matches!(kind, PlotKind::Scatter { .. }) {
        Vec::new()
    } else {
        cache_labels(pie_or_first_series_cat(wrapper, kind))
    };
    if categories.is_empty() && !matches!(kind, PlotKind::Scatter { .. }) {
        if let Some(text) = formula_text(pie_or_first_series_cat(wrapper, kind)) {
            if let Some(labels) = labels_from_cells(&text, sheet, cells) {
                categories = labels;
            }
        }
    }
    if kind == PlotKind::StandardLine || kind == PlotKind::Pie {
        n = n.max(categories.len());
    }
    if n == 0 {
        return Err(unsupported());
    }
    if !matches!(kind, PlotKind::Scatter { .. }) {
        if categories.len() < n {
            let start = categories.len();
            categories.extend((start..n).map(|i| (i + 1).to_string()));
        }
        categories.truncate(n);
    }
    // Close-enough dateAx labels: format numeric Excel serials (1900
    // system) as yyyy-mm-dd. Evenly spaced category slots, not a
    // continuous time scale. Also used for stock. Not a unique official
    // date-axis lock.
    let has_date_ax = plot.element_children().any(|e| e.local_name() == "dateAx");
    if has_date_ax || matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Stock)) {
        categories = categories
            .into_iter()
            .map(|s| {
                s.parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 1.0)
                    .map(format_excel_date)
                    .unwrap_or(s)
            })
            .collect();
    }
    if let Some(spec) = other.as_mut() {
        if spec.kind == OtherKind::OfPie {
            let n_pts = series
                .first()
                .map(|ser| {
                    ser.values
                        .iter()
                        .filter(|v| v.is_some_and(|n| n.is_finite() && n.abs() > 0.0))
                        .count()
                })
                .unwrap_or(0);
            if spec.split_last == usize::MAX {
                // Excel auto split (COM SplitType=position, SplitValue for
                // n = 3,4,5,6,8,10 points: 1,2,2,2,3,4 = ceil(n/3)).
                spec.split_last = n_pts.div_ceil(3);
            }
            spec.split_last = spec.split_last.min(n_pts.saturating_sub(1));
            if matches!(
                spec.split_kind,
                OfPieSplit::Val | OfPieSplit::Percent | OfPieSplit::Cust
            ) {
                let finite: Vec<(usize, f64)> = series
                    .first()
                    .map(|ser| {
                        ser.values
                            .iter()
                            .enumerate()
                            .filter_map(|(i, v)| {
                                v.filter(|n| n.is_finite() && n.abs() > 0.0)
                                    .map(|n| (i, n.abs()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let total: f64 = finite.iter().map(|p| p.1).sum();
                let mut points = match spec.split_kind {
                    OfPieSplit::Cust => spec
                        .split_points
                        .iter()
                        .copied()
                        .filter(|i| finite.iter().any(|(j, _)| j == i))
                        .collect::<Vec<_>>(),
                    OfPieSplit::Val => {
                        let th = spec.split_threshold.unwrap_or(0.0);
                        finite
                            .iter()
                            .filter(|(_, v)| *v < th)
                            .map(|(i, _)| *i)
                            .collect()
                    }
                    OfPieSplit::Percent => {
                        let th = spec.split_threshold.unwrap_or(0.0);
                        finite
                            .iter()
                            .filter(|(_, v)| total > 0.0 && *v / total * 100.0 < th)
                            .map(|(i, _)| *i)
                            .collect()
                    }
                    OfPieSplit::Pos => Vec::new(),
                };
                if !finite.is_empty() && points.len() >= finite.len() {
                    let keep = finite[0].0;
                    points.retain(|i| *i != keep);
                }
                spec.split_points = points;
            }
        }
        if spec.kind == OtherKind::Bubble {
            let any_size = series.iter().any(|ser| {
                ser.bubble_sizes
                    .iter()
                    .any(|v| v.is_some_and(|n| n.is_finite() && n > 0.0))
            });
            if !any_size {
                return Err(unsupported());
            }
        }
    }
    if kind == PlotKind::StandardLine || series.iter().any(|s| s.value_label.is_some()) {
        // Do not silently shrink the category domain when both caches omit
        // trailing points. Sparse-domain/resource-budget support is separate;
        // this batch requires a complete domain from parsed values/categories.
        for wrap in &ser_wrappers {
            for ser in wrap.element_children().filter(|e| e.local_name() == "ser") {
                if let Some(count) = ser
                    .child_by_local("val")
                    .and_then(|e| find_deep(e, "numCache").or_else(|| find_deep(e, "numLit")))
                    .and_then(|e| e.child_by_local("ptCount"))
                {
                    let count = count
                        .attr_local("val")
                        .and_then(|v| v.parse::<u64>().ok())
                        .ok_or_else(unsupported)?;
                    if count > n as u64 {
                        return Err(unsupported());
                    }
                }
            }
        }
    }
    for ser in &mut series {
        ser.values.resize(n, None);
        // Column/bar blank or error label text has not been locked by a
        // public official probe. Reject before zero-fill so a labeled true
        // blank with dispBlanksAs=zero cannot silently drop the label.
        if matches!(kind, PlotKind::ClusteredColumn | PlotKind::ClusteredBar)
            && ser.value_label.is_some()
            && ser.values.iter().any(Option::is_none)
        {
            return Err(unsupported());
        }
        if kind == PlotKind::StandardLine {
            ser.error_points.resize(n, false);
            ser.unavailable_points.resize(n, false);
            let mode = chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            if mode != "gap"
                && ser
                    .error_points
                    .iter()
                    .zip(&ser.unavailable_points)
                    .any(|(error, na)| *error && !na)
            {
                return Err(unsupported());
            }
            if chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                == Some("zero")
            {
                for (value, error) in ser.values.iter_mut().zip(&ser.error_points) {
                    if value.is_none() && !error {
                        *value = Some(0.0);
                    }
                }
            }
        }
        // Official F13 Chart.Export of clustered-column dispBlanksAs=zero
        // exists. True blanks / omitted cache points become 0 (the same
        // general rule as StandardLine). A 0-height mark is not painted, so
        // an unlabeled negative-only official fixture can look like the gap
        // control except for the title. #N/A is not a blank: skip it and do
        // not fill it as 0. Other errors (#DIV/0!) stay NI under zero.
        // Official F14 Chart.Export of clustered-column span exists and has
        // no mid column; span does not synthesize a value, so blanks stay
        // None (not filled as 0) and are skipped like gap. That is a
        // documented general rule, not a unique “span equals gap” lock.
        if matches!(kind, PlotKind::ClusteredColumn | PlotKind::ClusteredBar) {
            ser.error_points.resize(n, false);
            ser.unavailable_points.resize(n, false);
            if chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                == Some("zero")
            {
                if ser
                    .error_points
                    .iter()
                    .zip(&ser.unavailable_points)
                    .any(|(error, na)| *error && !na)
                {
                    return Err(unsupported());
                }
                for (value, error) in ser.values.iter_mut().zip(&ser.error_points) {
                    if value.is_none() && !error {
                        *value = Some(0.0);
                    }
                }
            }
        }
        if matches!(kind, PlotKind::Scatter { .. }) {
            ser.x_values.resize(n, None);
            if matches!(other.as_ref().map(|o| o.kind), Some(OtherKind::Bubble)) {
                ser.bubble_sizes.resize(n, None);
            }
        }
        if kind == PlotKind::Pie {
            let mode = chart
                .child_by_local("dispBlanksAs")
                .and_then(|el| el.attr_local("val"))
                .unwrap_or("gap");
            // A complete numeric cache makes zero/span inert. Leave residual
            // NI when a blank or non-finite point exists, until official pie
            // blank/zero/span geometry is uniquely locked.
            if mode != "gap"
                && ser
                    .values
                    .iter()
                    .any(|v| v.is_none() || v.is_some_and(|n| !n.is_finite()))
            {
                return Err(unsupported());
            }
        }
    }
    let grid = plot.element_children().any(|el| {
        matches!(el.local_name(), "valAx" | "dateAx")
            && el.child_by_local("majorGridlines").is_some()
    });
    let between = plot
        .element_children()
        .filter(|el| el.local_name() == "valAx")
        .all(|el| {
            el.child_by_local("crossBetween")
                .and_then(|c| c.attr_local("val"))
                .unwrap_or("between")
                == "between"
        });
    // Official Excel 16 areaChart writes valAx crossBetween=midCat
    // (first/last categories on the plot edges), including the default
    // standard-area encoding. Line charts stay on the existing between path.
    // Stacked / percentStacked area prefer midCat; between reuses the
    // category-center slot path (official PowerPoint; close-enough Excel).
    // midCat composes with already-allowed catAx crosses=min/max and
    // crossesAt (official F17-8 / F16-8); that is reuse, not a new lock.
    let area_midcat = matches!(kind, PlotKind::StandardArea)
        && plot
            .element_children()
            .filter(|el| el.local_name() == "valAx")
            .all(|el| {
                el.child_by_local("crossBetween")
                    .and_then(|c| c.attr_local("val"))
                    == Some("midCat")
            });
    // Official Excel 16 scatter ChartTypes write crossBetween=midCat on both
    // numeric valAx. This is not the category-slot midCat rule; scatter x/y
    // still map linearly over the axis min/max.
    let scatter_midcat = matches!(kind, PlotKind::Scatter { .. })
        && plot
            .element_children()
            .filter(|el| el.local_name() == "valAx")
            .all(|el| {
                el.child_by_local("crossBetween")
                    .and_then(|c| c.attr_local("val"))
                    == Some("midCat")
            });
    // Official PowerPoint 16 Export of column, line, or bar midCat
    // (clustered, stacked, or percentStacked) centers categories on the
    // plot edges (first/last marks clip). A slide reuses the existing
    // area midCat slot. Official clustered-bar midCat does the same
    // along Y. Excel leftover still rejects column, line, and bar midCat.
    let val_axes: Vec<_> = plot
        .element_children()
        .filter(|el| el.local_name() == "valAx")
        .collect();
    let midcat_axes = !val_axes.is_empty()
        && val_axes.iter().all(|el| {
            el.child_by_local("crossBetween")
                .and_then(|c| c.attr_local("val"))
                == Some("midCat")
        });
    let col_midcat =
        slide && matches!(kind, PlotKind::ClusteredColumn | PlotKind::StandardLine) && midcat_axes;
    let bar_midcat = slide && matches!(kind, PlotKind::ClusteredBar) && midcat_axes;
    if !between && !area_midcat && !scatter_midcat && !col_midcat && !bar_midcat {
        return Err(unsupported());
    }
    let vary_points = (matches!(kind, PlotKind::ClusteredColumn | PlotKind::ClusteredBar)
        && vary
        && series.len() == 1)
        || (kind == PlotKind::Pie && vary);
    let first_slice_ang = if kind == PlotKind::Pie {
        pie_first_slice_ang(wrapper)?
    } else {
        0.0
    };
    let (point_colors, pie_explosion, point_explosions, series_fill, point_fills) =
        if kind == PlotKind::Pie {
            let (ser, _) = pie_painted_series(wrapper).ok_or_else(unsupported)?;
            read_pie_point_colors(
                ser,
                accents,
                n,
                dpi,
                chart3d.is_none()
                    && (wrapper.local_name() == "pieChart"
                        || (slide && wrapper.local_name() == "doughnutChart")),
                slide,
            )?
        } else {
            (Vec::new(), 0.0, Vec::new(), None, Vec::new())
        };
    if kind == PlotKind::Pie {
        // Official Excel 16 public pies paint finite non-zero values at |v|
        // even when every value is negative. All-zero and all-empty pies keep
        // the frame and legend but take no slice. The previous "at least one
        // finite positive" gate is therefore not required.
        if legend_pos(chart).is_some() {
            let spec = legend::Spec::read(root, accents)?;
            let standard_pie = wrapper.local_name() == "pieChart" && chart3d.is_none();
            if !(spec.default_right_ink() || (standard_pie && spec.official_like_pie_auto_legend()))
            {
                return Err(unsupported());
            }
        }
    }
    let (mut axis, axis_x, grid_x, cats_from_bottom) = if matches!(kind, PlotKind::Pie) {
        (axis::Spec::default(), None, false, true)
    } else if matches!(kind, PlotKind::Scatter { .. }) {
        let (x, y) = axis::scatter_axes(plot)?;
        let grid_x = plot.element_children().any(|el| {
            el.local_name() == "valAx"
                && matches!(
                    el.child_by_local("axPos")
                        .and_then(|p| p.attr_local("val"))
                        .unwrap_or(""),
                    "b" | "t"
                )
                && el.child_by_local("majorGridlines").is_some()
        });
        (y, Some(x), grid_x, true)
    } else if kind == PlotKind::ClusteredBar {
        let (spec, from_bottom) = if let Some(sec) = locked_secondary.as_ref() {
            (sec.primary, sec.cats_from_bottom)
        } else if stacking == Stacking::PercentStacked {
            if slide {
                axis::bar_axes_percent_stacked_slide(plot)?
            } else {
                axis::bar_axes_percent_stacked(plot)?
            }
        } else if slide {
            axis::bar_axes_slide(plot)?
        } else {
            axis::bar_axes(plot)?
        };
        (spec, None, false, from_bottom)
    } else if locked_secondary.is_some() {
        let sec = locked_secondary.as_ref().unwrap();
        (sec.primary, None, false, true)
    } else if stacking == Stacking::PercentStacked {
        let spec = if slide {
            axis::Spec::read_percent_stacked_slide(plot)?
        } else {
            axis::Spec::read_percent_stacked(plot)?
        };
        (spec, None, false, true)
    } else {
        let spec = if slide {
            axis::Spec::read_slide(plot)?
        } else {
            axis::Spec::read(plot)?
        };
        (spec, None, false, true)
    };
    // Official Excel / PowerPoint percentStacked with omitted min/max and
    // General numFmt still paints a 0..1 percent axis. Apply that default on
    // Excel host too so insertChart percentStacked (General, no min/max) exports.
    if stacking == Stacking::PercentStacked
        && matches!(
            kind,
            PlotKind::ClusteredColumn
                | PlotKind::ClusteredBar
                | PlotKind::StandardLine
                | PlotKind::StandardArea
        )
    {
        if axis.min.is_none() && axis.max.is_none() {
            axis.min = Some(0.0);
            axis.max = Some(1.0);
        }
        if matches!(axis.tick_format, axis::TickFormat::General) {
            axis.tick_format = axis::TickFormat::Percent;
        }
    }
    let axis_secondary = locked_secondary.as_ref().map(|sec| sec.secondary);
    if axis_secondary.is_some() {
        // Excel leftover thresholds still reject any labels on a secondary-axis
        // chart. A slide may paint official-like primary or secondary labels.
        if (!slide && series.iter().any(|ser| ser.value_label.is_some()))
            || !series.iter().any(|ser| ser.on_secondary)
            || !series.iter().any(|ser| !ser.on_secondary)
        {
            return Err(unsupported());
        }
    }
    if axis.log_base.is_some() {
        // Official PowerPoint 16 also paints clustered-area valAx logBase=10
        // and scatter y valAx logBase=10. Bubble log and percentStacked log
        // stay NI. Excel leftover still rejects those encodings.
        let is_bubble = matches!(
            other.as_ref().map(|spec| spec.kind),
            Some(OtherKind::Bubble)
        );
        let allowed = matches!(kind, PlotKind::ClusteredColumn | PlotKind::StandardLine)
            || (slide && matches!(kind, PlotKind::ClusteredBar | PlotKind::StandardArea))
            || (slide && matches!(kind, PlotKind::Scatter { .. }) && !is_bubble);
        if !allowed {
            return Err(unsupported());
        }
    }
    if axis_x.as_ref().is_some_and(|spec| spec.log_base.is_some()) {
        // Official PowerPoint 16 paints scatter x valAx logBase=10. Bubble
        // x log is not invented; Excel leftover still rejects x log.
        let is_bubble = matches!(
            other.as_ref().map(|spec| spec.kind),
            Some(OtherKind::Bubble)
        );
        if !(slide && matches!(kind, PlotKind::Scatter { .. }) && !is_bubble) {
            return Err(unsupported());
        }
    }
    if axis.log_base.is_some() && series.iter().any(|ser| ser.value_label.is_some()) {
        // Official PowerPoint 16 paints showVal on a log value axis for
        // clustered column and stacked column/bar/line/area. A slide reuses
        // the existing label placement and log map. Scatter log plus labels
        // and Excel leftover stay NI.
        let slide_ok = slide
            && matches!(
                kind,
                PlotKind::ClusteredColumn
                    | PlotKind::ClusteredBar
                    | PlotKind::StandardLine
                    | PlotKind::StandardArea
            );
        if !slide_ok {
            return Err(unsupported());
        }
    }
    if axis_x.as_ref().is_some_and(|spec| spec.log_base.is_some())
        && series.iter().any(|ser| ser.value_label.is_some())
    {
        // Scatter x log plus visible labels is not official-audited.
        return Err(unsupported());
    }
    if (axis.crosses_at.is_some() || !matches!(axis.cat_crosses, axis::CatCrosses::AutoZero))
        && !matches!(
            kind,
            PlotKind::ClusteredColumn | PlotKind::StandardLine | PlotKind::StandardArea
        )
        && !(slide && kind == PlotKind::ClusteredBar)
    {
        return Err(unsupported());
    }
    // Official F20 evidence is clustered column, standard line, and
    // clustered bar. Official PowerPoint 16 also paints scatter y valAx
    // delete=1 and standard-area valAx delete=1. Excel leftover still
    // rejects scatter and area delete.
    if axis.deleted
        && !matches!(
            kind,
            PlotKind::ClusteredColumn | PlotKind::StandardLine | PlotKind::ClusteredBar
        )
        && !(slide && matches!(kind, PlotKind::Scatter { .. } | PlotKind::StandardArea))
    {
        return Err(unsupported());
    }
    if stacking != Stacking::Clustered {
        // Official F22-6 / F23-7 omit min/max/major on stacked charts; that
        // reuses scale_values on stacked or algebraic-cumulative extents
        // (close-enough). percentStacked omitted min/max + General was filled
        // to 0..1 / Percent above. Official Office also paints showVal,
        // valAx delete / maxMin, auto or shaped markers on stacked lines, and
        // stacked area with crossBetween=between (category-center slots).
        // Excel host reuses those existing paint paths. Custom crossesAt /
        // non-autoZero cat crosses, invertIfNegative, and percentStacked
        // mixed / blank points stay NI. Stacked log stays slide-audited.
        if (axis.min.is_none() || axis.max.is_none())
            && !matches!(
                kind,
                PlotKind::ClusteredColumn
                    | PlotKind::ClusteredBar
                    | PlotKind::StandardLine
                    | PlotKind::StandardArea
            )
        {
            return Err(unsupported());
        }
        if (axis.log_base.is_some()
            && !(slide
                && stacking == Stacking::Stacked
                && matches!(
                    kind,
                    PlotKind::ClusteredColumn
                        | PlotKind::ClusteredBar
                        | PlotKind::StandardLine
                        | PlotKind::StandardArea
                )))
            || axis.crosses_at.is_some()
            || !matches!(axis.cat_crosses, axis::CatCrosses::AutoZero)
            || series.iter().any(|ser| {
                ser.invert_if_negative || ser.point_inversion.iter().any(|p| p.is_some())
            })
        {
            return Err(unsupported());
        }
        if stacking == Stacking::PercentStacked {
            if axis.min != Some(0.0)
                || axis.max != Some(1.0)
                || axis.tick_format != axis::TickFormat::Percent
            {
                return Err(unsupported());
            }
            for ser in &series {
                if ser
                    .values
                    .iter()
                    .any(|v| !v.is_some_and(|n| n.is_finite() && n > 0.0))
                {
                    return Err(unsupported());
                }
            }
        }
        // Official F23 line/area evidence has every cache point finite.
        // Blanks, packing, and percentStacked mixed/missing stay NI.
        if matches!(kind, PlotKind::StandardLine | PlotKind::StandardArea)
            && series
                .iter()
                .any(|ser| ser.values.iter().any(|v| !v.is_some_and(|n| n.is_finite())))
        {
            return Err(unsupported());
        }
        // Stacked / percentStacked line may carry auto or shaped markers
        // (including insertChart marker=true). Stacked area with
        // crossBetween=between paints on category-center slots, same as
        // official PowerPoint and close enough to Excel midCat gold.
        if !matches!(
            kind,
            PlotKind::ClusteredColumn
                | PlotKind::ClusteredBar
                | PlotKind::StandardLine
                | PlotKind::StandardArea
        ) {
            return Err(unsupported());
        }
    }
    // Excel leftover_3d stays NI when a 3D chart has visible labels.
    // A slide may place official-like labels on the projected geometry.
    if !slide && chart3d.is_some() && series.iter().any(|ser| ser.value_label.is_some()) {
        return Err(unsupported());
    }
    let disp_unit = if slide {
        read_disp_unit(plot, kind)
    } else {
        None
    };
    if let Some(u) = disp_unit {
        for ser in &mut series {
            for n in ser.values.iter_mut().flatten() {
                *n /= u;
            }
        }
    }
    let (
        hide_cat_tick_labels,
        cat_tick_lbl_high,
        val_tick_lbl_high,
        tick_lbl_skip,
        val_axis_line,
        cat_axis_line,
        val_ax_crosses,
        val_grid_line,
        cat_grid,
        cat_grid_line,
        cat_reversed,
        cat_ax_deleted,
    ) = read_slide_axis_view(plot, slide, kind, grid_theme);
    // Official evidence for valAx crosses=max is a column (vertical value
    // axis). A horizontal bar keeps that encoding NI for now.
    if matches!(kind, PlotKind::ClusteredBar) && matches!(val_ax_crosses, axis::CatCrosses::Max) {
        return Err(unsupported());
    }
    // 二维竖向主绘制的主数值轴刻度按配对 valAx 的 id 读取。
    // 横条、散点、饼图、雷达和三维仍用 of_plot 里先出现的竖向轴。
    let val_ticks = {
        let mut ticks = ValTicks::of_plot(plot);
        let vertical_primary = chart3d.is_none()
            && other.is_none()
            && !matches!(
                kind,
                PlotKind::Scatter { .. } | PlotKind::ClusteredBar | PlotKind::Pie
            );
        if let Some(id) = locked_secondary
            .as_ref()
            .filter(|_| vertical_primary)
            .map(|sec| sec.primary_val_id.as_str())
        {
            if let Some(ax) = plot.element_children().find(|el| {
                el.local_name() == "valAx"
                    && el
                        .child_by_local("axId")
                        .and_then(|node| node.attr_local("val"))
                        == Some(id)
            }) {
                ticks.y = AxisTicks::of(Some(ax));
            }
        }
        ticks
    };
    let combo_cat_axis = locked_secondary
        .as_ref()
        .filter(|sec| {
            excel_workbook
                && matches!(host, ChartHost::Excel)
                && kind == PlotKind::ClusteredColumn
                && !sec.line_on_right
                && !hi_low_lines
                && !up_down_bars
                && !drop_lines
                && column_secondary_line_series(&series)
        })
        .and_then(|sec| primary_cat_axis(plot, &sec.primary_val_id));
    let cat_ticks = AxisTicks::of(combo_cat_axis.or_else(|| {
        plot.child_by_local("catAx")
            .or_else(|| plot.child_by_local("dateAx"))
    }));
    let title = chart_title(chart, || {
        let supported = match other.as_ref().map(|spec| spec.kind) {
            Some(OtherKind::Radar) => kind == PlotKind::StandardLine,
            None => matches!(kind, PlotKind::ClusteredBar | PlotKind::Scatter { .. }),
            _ => false,
        };
        if !matches!(host, ChartHost::Excel) || !excel_workbook || !supported || chart3d.is_some() {
            return None;
        }
        // 只读唯一一条源系列的名字，不使用绘制层的默认图例名。
        let [wrap] = wrappers.as_slice() else {
            return None;
        };
        let mut sources = wrap
            .element_children()
            .filter(|el| el.local_name() == "ser");
        let source = sources.next()?;
        if sources.next().is_some() {
            return None;
        }
        series_name(source, sheet, cells)
    });
    let title_typo = title_typography(chart, title.is_some())?;
    let plain_slide_pie = slide
        && kind == PlotKind::Pie
        && hole_size.is_none()
        && other.is_none()
        && chart3d.is_none();
    let slide_pie_point_labels = if plain_slide_pie {
        let flags = series.first();
        let show_val = flags.map(|s| s.label_show_val).unwrap_or(false);
        let show_cat = flags.map(|s| s.label_show_cat).unwrap_or(false);
        let show_percent = flags.map(|s| s.label_show_percent).unwrap_or(false);
        let show_ser = flags.map(|s| s.label_show_ser).unwrap_or(false);
        let show_key = flags.map(|s| s.label_show_legend_key).unwrap_or(false);
        let mut points = Vec::new();
        if let Some(labels) = wrappers[0].child_by_local("dLbls") {
            points.extend(read_slide_pie_point_labels(
                labels,
                n,
                show_val,
                show_cat,
                show_percent,
                show_ser,
                show_key,
            )?);
        }
        if let Some(labels) =
            pie_painted_series(wrappers[0]).and_then(|(ser, _)| ser.child_by_local("dLbls"))
        {
            points.extend(read_slide_pie_point_labels(
                labels,
                n,
                show_val,
                show_cat,
                show_percent,
                show_ser,
                show_key,
            )?);
        }
        points.sort_by_key(|point| point.index);
        if points.windows(2).any(|pair| pair[0].index == pair[1].index) {
            return Err(unsupported());
        }
        points
    } else {
        Vec::new()
    };
    let plot_leaders = wrappers[0]
        .child_by_local("dLbls")
        .and_then(|labels| flag(labels, "showLeaderLines"))
        .unwrap_or(false);
    let series_leaders = pie_painted_series(wrappers[0])
        .and_then(|(ser, _)| ser.child_by_local("dLbls"))
        .and_then(|labels| flag(labels, "showLeaderLines"))
        .unwrap_or(false);
    let slide_pie_leaders = plain_slide_pie && (plot_leaders || series_leaders);
    Ok(ColumnChart {
        excel_workbook,
        categories,
        series,
        gap_width,
        overlap,
        stacking,
        vary_points,
        grid,
        grid_x,
        legend: legend_pos(chart),
        legend_spec: legend::Spec::read(root, accents)?,
        axis,
        axis_x,
        axis_secondary,
        secondary_line_on_right: locked_secondary
            .as_ref()
            .is_some_and(|sec| sec.line_on_right),
        cats_from_bottom,
        title,
        title_typo,
        cat_label_pt: primary_category_axis(plot).and_then(axis_tick_label_pt),
        val_label_pt: sole_plot_axis(plot, "valAx").and_then(axis_tick_label_pt),
        cat_axis_title: axis_titles_of_plot(plot).0,
        val_axis_title: axis_titles_of_plot(plot).1,
        accents,
        kind,
        first_slice_ang,
        point_colors,
        series_fill,
        point_fills,
        pie_explosion,
        point_explosions,
        area_missing_as_zero,
        area_midcat,
        view3d,
        chart3d,
        hole_size,
        other,
        drop_lines,
        drop_line_color,
        drop_line_width,
        hi_low_lines,
        hi_low_line_color,
        hi_low_line_width,
        up_down_bars,
        up_bar_fill,
        down_bar_fill,
        wireframe,
        stacked_ser_lines,
        ser_line_color,
        ser_line_width,
        disp_unit,
        hide_cat_tick_labels,
        cat_tick_lbl_high,
        val_tick_lbl_high,
        tick_lbl_skip,
        val_axis_line,
        cat_axis_line,
        val_ax_crosses,
        val_ticks,
        cat_ticks,
        workbook_combo_category_ticks: combo_cat_axis.is_some(),
        series_axis: plot.child_by_local("serAx").and_then(SeriesAxis::read),
        val_grid_line,
        cat_grid,
        cat_grid_line,
        cat_reversed,
        cat_ax_deleted,
        col_midcat,
        bar_midcat,
        slide_pie_point_labels,
        slide_pie_leaders,
    })
}

fn column_secondary_line_series(series: &[Series]) -> bool {
    let mut primary = false;
    let mut secondary = false;
    for ser in series {
        match (ser.on_secondary, ser.plot_kind) {
            (false, PlotKind::ClusteredColumn) => primary = true,
            (true, PlotKind::StandardLine) => secondary = true,
            _ => return false,
        }
    }
    primary && secondary
}

/// 按主数值轴的 `crossAx` 绑定主分类轴，隐藏的次轴即使排在前面也不使用。
fn primary_cat_axis<'a>(plot: &'a Element, primary_val_id: &str) -> Option<&'a Element> {
    let primary_val = plot.element_children().find(|el| {
        el.local_name() == "valAx"
            && el
                .child_by_local("axId")
                .and_then(|node| node.attr_local("val"))
                == Some(primary_val_id)
    })?;
    let primary_cat_id = primary_val
        .child_by_local("crossAx")
        .and_then(|node| node.attr_local("val"))?;
    plot.element_children().find(|el| {
        el.local_name() == "catAx"
            && el
                .child_by_local("axId")
                .and_then(|node| node.attr_local("val"))
                == Some(primary_cat_id)
    })
}

fn sole_plot_axis<'a>(plot: &'a Element, name: &str) -> Option<&'a Element> {
    let mut found = None;
    for el in plot.element_children() {
        if el.local_name() != name {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(el);
    }
    found
}

/// 分类轴和日期轴合计恰好一条，才当作主分类轴。
/// 两条分类轴再加一条日期轴时，不能改选那条日期轴。
pub(super) fn primary_category_axis(plot: &Element) -> Option<&Element> {
    let mut found = None;
    let mut count = 0usize;
    for el in plot.element_children() {
        let name = el.local_name();
        if name != "catAx" && name != "dateAx" {
            continue;
        }
        count += 1;
        if count > 1 {
            return None;
        }
        found = Some(el);
    }
    found
}

fn read_slide_axis_view(
    plot: &Element,
    slide: bool,
    kind: PlotKind,
    grid_theme: Option<&SlideChartGridTheme>,
) -> (
    bool,
    bool,
    bool,
    Option<u32>,
    Option<FrameLine>,
    Option<FrameLine>,
    axis::CatCrosses,
    Option<FrameLine>,
    bool,
    Option<FrameLine>,
    bool,
    bool,
) {
    if !slide {
        return (
            false,
            false,
            false,
            None,
            None,
            None,
            axis::CatCrosses::AutoZero,
            None,
            false,
            None,
            false,
            false,
        );
    }
    let cat = plot.child_by_local("catAx");
    let val = plot.child_by_local("valAx");
    let cat_pos = cat
        .and_then(|e| e.child_by_local("tickLblPos"))
        .and_then(|e| e.attr_local("val"));
    let val_pos = val
        .and_then(|e| e.child_by_local("tickLblPos"))
        .and_then(|e| e.attr_local("val"));
    let hide_cat = matches!(cat_pos, Some("none"));
    let cat_high = matches!(cat_pos, Some("high"));
    let val_high = matches!(val_pos, Some("high"));
    let tick_lbl_skip = cat
        .and_then(|e| e.child_by_local("tickLblSkip"))
        .and_then(|e| e.attr_local("val"))
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|n| *n >= 2);
    let val_axis_line = val.and_then(read_slide_axis_line);
    let cat_axis_line = cat.and_then(read_slide_explicit_frame_line);
    let val_ax_crosses = match val
        .and_then(|e| e.child_by_local("crosses"))
        .and_then(|e| e.attr_local("val"))
    {
        Some("min") => axis::CatCrosses::Min,
        Some("max") => axis::CatCrosses::Max,
        _ => axis::CatCrosses::AutoZero,
    };
    let val_grid_el = val.and_then(|e| e.child_by_local("majorGridlines"));
    // 59.7 只给普通簇状柱的数值轴主网格线单独取色。其它图仍走原实线读取。
    let val_grid_line = if slide && matches!(kind, PlotKind::ClusteredColumn) {
        val_grid_el.and_then(|grid| {
            read_slide_clustered_column_val_grid_line(grid, grid_theme)
                .or_else(|| read_slide_explicit_frame_line(grid))
        })
    } else {
        val_grid_el.and_then(read_slide_explicit_frame_line)
    };
    // Official PowerPoint 16 evidence for catAx orientation=maxMin and
    // catAx delete=1 covers clustered columns, standard lines, and
    // standard areas. Clustered bars already reverse via cats_from_bottom;
    // official bar delete hides the left category axis. Excel leftover
    // still ignores or rejects these encodings.
    let cartesian = matches!(
        kind,
        PlotKind::ClusteredColumn | PlotKind::StandardLine | PlotKind::StandardArea
    );
    let cat_reversed = cartesian
        && matches!(
            cat.and_then(|e| e.child_by_local("scaling"))
                .and_then(|s| s.child_by_local("orientation"))
                .and_then(|e| e.attr_local("val")),
            Some("maxMin")
        );
    let cat_ax_deleted = (cartesian || matches!(kind, PlotKind::ClusteredBar))
        && cat
            .and_then(|e| e.child_by_local("delete"))
            .and_then(|e| e.attr_local("val"))
            .is_some_and(|v| !matches!(v, "0" | "false" | "off"));
    let cat_grid_el = cat.and_then(|e| e.child_by_local("majorGridlines"));
    // Official PowerPoint 16 also paints clustered-bar category grids
    // (horizontal lines at category centers). Excel leftover still
    // rejects that encoding in bar_axes.
    let cat_grid = (cartesian || matches!(kind, PlotKind::ClusteredBar)) && cat_grid_el.is_some();
    let cat_grid_line = cat_grid_el.and_then(read_slide_explicit_frame_line);
    (
        hide_cat,
        cat_high,
        val_high,
        tick_lbl_skip,
        val_axis_line,
        cat_axis_line,
        val_ax_crosses,
        val_grid_line,
        cat_grid,
        cat_grid_line,
        cat_reversed,
        cat_ax_deleted,
    )
}

fn read_disp_unit(plot: &Element, kind: PlotKind) -> Option<f64> {
    if matches!(kind, PlotKind::Scatter { .. }) {
        return None;
    }
    let axis = plot.child_by_local("valAx")?;
    let units = axis.child_by_local("dispUnits")?;
    if let Some(el) = units.child_by_local("builtInUnit") {
        return match el.attr_local("val")? {
            "hundreds" => Some(100.0),
            "thousands" => Some(1_000.0),
            "tenThousands" => Some(10_000.0),
            "hundredThousands" => Some(100_000.0),
            "millions" => Some(1_000_000.0),
            "tenMillions" => Some(10_000_000.0),
            "hundredMillions" => Some(100_000_000.0),
            "billions" => Some(1_000_000_000.0),
            "trillions" => Some(1_000_000_000_000.0),
            _ => None,
        };
    }
    units
        .child_by_local("custUnit")
        .and_then(|el| el.attr_local("val"))
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite() && *n > 0.0)
}

fn read_view3d(chart: &Element, wrapper: &Element) -> View3D {
    let percent = |el: &Element, name: &str, default: f64| {
        let value = el.child_by_local(name)?.attr_local("val").unwrap_or("");
        if value.is_empty() {
            return Some(default);
        }
        value
            .strip_suffix('%')
            .unwrap_or(value)
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    };
    let mut view = View3D::default();
    if let Some(gap) = percent(wrapper, "gapDepth", 150.0) {
        view.gap_depth = gap.clamp(0.0, 500.0);
    }
    let Some(node) = chart.child_by_local("view3D") else {
        return view;
    };
    if let Some(v) = number_val(node, "rotX").filter(|v| v.is_finite()) {
        view.rot_x = v;
    }
    if let Some(v) = number_val(node, "rotY").filter(|v| v.is_finite()) {
        view.rot_y = v;
    }
    if let Some(v) = number_val(node, "perspective").filter(|v| v.is_finite()) {
        view.perspective = v;
    }
    if let Some(v) = percent(node, "depthPercent", 100.0) {
        view.depth_percent = v;
    }
    view.h_percent = percent(node, "hPercent", 100.0);
    if let Some(el) = node.child_by_local("rAngAx") {
        let flag = el
            .attr_local("val")
            .map(|v| !matches!(v, "0" | "false" | "off"))
            .unwrap_or(true);
        view.right_angle_axes = flag;
    }
    view
}

pub(super) fn series_cat(bar: &Element) -> Option<&Element> {
    bar.element_children()
        .find(|el| el.local_name() == "ser")
        .and_then(|ser| ser.child_by_local("cat"))
}

fn pie_or_first_series_cat(wrapper: &Element, kind: PlotKind) -> Option<&Element> {
    if kind == PlotKind::Pie {
        pie_painted_series(wrapper).and_then(|(ser, _)| ser.child_by_local("cat"))
    } else {
        series_cat(wrapper)
    }
}

/// Official-like multi-series pie: the painted series is the one with the
/// lowest c:order, then the lowest c:idx, then document order. The returned
/// usize is the c:order slot used when series were stored.
fn pie_painted_series(wrapper: &Element) -> Option<(&Element, usize)> {
    wrapper
        .element_children()
        .filter(|el| el.local_name() == "ser")
        .enumerate()
        .min_by_key(|(fallback, ser)| {
            let order = number_val(ser, "order")
                .map(|v| v as usize)
                .unwrap_or(*fallback);
            let idx = number_val(ser, "idx")
                .map(|v| v as usize)
                .unwrap_or(*fallback);
            (order, idx)
        })
        .map(|(fallback, ser)| {
            let order = number_val(ser, "order")
                .map(|v| v as usize)
                .unwrap_or(fallback);
            (ser, order)
        })
}

pub(super) fn is_chart_wrapper(name: &str) -> bool {
    matches!(
        name,
        "barChart"
            | "bar3DChart"
            | "lineChart"
            | "line3DChart"
            | "pieChart"
            | "pie3DChart"
            | "doughnutChart"
            | "ofPieChart"
            | "areaChart"
            | "area3DChart"
            | "scatterChart"
            | "radarChart"
            | "bubbleChart"
            | "stockChart"
            | "surfaceChart"
            | "surface3DChart"
    )
}

fn wrapper_ax_ids(wrap: &Element) -> Vec<&str> {
    wrap.element_children()
        .filter(|el| el.local_name() == "axId")
        .filter_map(|el| el.attr_local("val"))
        .collect()
}

fn wrapper_ser_count(wrap: &Element) -> usize {
    wrap.element_children()
        .filter(|el| el.local_name() == "ser")
        .count()
}

fn clustered_col_wrapper(wrap: &Element) -> bool {
    if wrap.local_name() != "barChart" {
        return false;
    }
    let dir = wrap
        .child_by_local("barDir")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("bar");
    let grouping = wrap
        .child_by_local("grouping")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("clustered");
    dir == "col"
        && grouping == "clustered"
        && !flag(wrap, "varyColors").unwrap_or(false)
        && (number_val(wrap, "gapWidth").unwrap_or(150.0) - 150.0).abs() <= 1e-9
        && number_val(wrap, "overlap").unwrap_or(0.0).abs() <= 1e-9
}

fn clustered_bar_wrapper(wrap: &Element) -> bool {
    if wrap.local_name() != "barChart" {
        return false;
    }
    let dir = wrap
        .child_by_local("barDir")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("bar");
    let grouping = wrap
        .child_by_local("grouping")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("clustered");
    dir == "bar"
        && grouping == "clustered"
        && !flag(wrap, "varyColors").unwrap_or(false)
        && (number_val(wrap, "gapWidth").unwrap_or(150.0) - 150.0).abs() <= 1e-9
        && number_val(wrap, "overlap").unwrap_or(0.0).abs() <= 1e-9
}

/// Official F31 empty decoration: no children and no non-xmlns attributes.
fn official_like_empty_chart_decor(el: &Element) -> bool {
    el.element_children().next().is_none()
        && el
            .attrs
            .iter()
            .all(|(k, _)| k == "xmlns" || k.starts_with("xmlns:"))
}

/// Official-like c:upDownBars: gapWidth (default 150) plus empty upBars and
/// downBars. Styled spPr, missing bars, or unknown children stay NI.
fn official_like_up_down_bars(el: &Element) -> Option<f64> {
    if !el
        .attrs
        .iter()
        .all(|(k, _)| k == "xmlns" || k.starts_with("xmlns:"))
    {
        return None;
    }
    let mut gap = 150.0;
    let mut saw_up = false;
    let mut saw_down = false;
    for child in el.element_children() {
        match child.local_name() {
            "gapWidth" => {
                if !official_like_empty_chart_decor(child)
                    && child.element_children().next().is_some()
                {
                    return None;
                }
                let Some(raw) = child.attr_local("val") else {
                    return None;
                };
                let Ok(v) = raw.parse::<f64>() else {
                    return None;
                };
                if !v.is_finite() || v < 0.0 {
                    return None;
                }
                // gapWidth may only carry val (plus xmlns).
                if child.attrs.iter().any(|(k, _)| {
                    k != "val"
                        && k.rsplit(':').next() != Some("val")
                        && k != "xmlns"
                        && !k.starts_with("xmlns:")
                }) {
                    return None;
                }
                if child.element_children().next().is_some() {
                    return None;
                }
                gap = v;
            }
            "upBars" if official_like_empty_chart_decor(child) && !saw_up => {
                saw_up = true;
            }
            "downBars" if official_like_empty_chart_decor(child) && !saw_down => {
                saw_down = true;
            }
            _ => return None,
        }
    }
    if saw_up && saw_down {
        Some(gap)
    } else {
        None
    }
}

/// Slide-only official-like c:upDownBars: gapWidth (default 150) plus
/// upBars and downBars that are empty or carry a single official-like
/// solid srgb fill. Missing bars, gradients, or unknown children stay
/// NI. Excel leftover F31 still uses official_like_up_down_bars.
fn read_slide_up_down_bars(el: &Element) -> Result<(f64, Option<[u8; 3]>, Option<[u8; 3]>), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if !el
        .attrs
        .iter()
        .all(|(k, _)| k == "xmlns" || k.starts_with("xmlns:"))
    {
        return Err(unsupported());
    }
    let mut gap = 150.0;
    let mut saw_up = false;
    let mut saw_down = false;
    let mut up_fill = None;
    let mut down_fill = None;
    for child in el.element_children() {
        match child.local_name() {
            "gapWidth" => {
                let Some(raw) = child.attr_local("val") else {
                    return Err(unsupported());
                };
                let v = raw.parse::<f64>().map_err(|_| unsupported())?;
                if !v.is_finite() || v < 0.0 {
                    return Err(unsupported());
                }
                if child.attrs.iter().any(|(k, _)| {
                    k != "val"
                        && k.rsplit(':').next() != Some("val")
                        && k != "xmlns"
                        && !k.starts_with("xmlns:")
                }) {
                    return Err(unsupported());
                }
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                gap = v;
            }
            "upBars" if !saw_up => {
                up_fill = read_slide_up_down_bar_fill(child)?;
                saw_up = true;
            }
            "downBars" if !saw_down => {
                down_fill = read_slide_up_down_bar_fill(child)?;
                saw_down = true;
            }
            _ => return Err(unsupported()),
        }
    }
    if saw_up && saw_down {
        Ok((gap, up_fill, down_fill))
    } else {
        Err(unsupported())
    }
}

fn read_slide_up_down_bar_fill(el: &Element) -> Result<Option<[u8; 3]>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if official_like_empty_chart_decor(el) {
        return Ok(None);
    }
    let mut sppr = None;
    for child in el.element_children() {
        if child.local_name() == "spPr" && sppr.is_none() {
            sppr = Some(child);
        } else {
            return Err(unsupported());
        }
    }
    let sppr = sppr.ok_or_else(unsupported)?;
    let mut fill = None;
    for child in sppr.element_children() {
        if child.local_name() == "solidFill" && fill.is_none() {
            let mut colors = child.element_children();
            let color = colors.next().ok_or_else(unsupported)?;
            if colors.next().is_some() {
                return Err(unsupported());
            }
            if color.local_name() != "srgbClr" {
                return Err(unsupported());
            }
            let rgb = parse_hex(color.attr_local("val").ok_or_else(unsupported)?)
                .ok_or_else(unsupported)?;
            if color.element_children().next().is_some() {
                return Err(unsupported());
            }
            fill = Some(rgb);
        } else {
            return Err(unsupported());
        }
    }
    fill.ok_or_else(unsupported).map(Some)
}

/// Official-like inert metadata: an extLst that only carries uniqueId
/// values. Other extensions stay NI.
fn official_like_inert_unique_id_ext_lst(el: &Element) -> bool {
    if el.local_name() != "extLst" {
        return false;
    }
    if !el
        .attrs
        .iter()
        .all(|(k, _)| k == "xmlns" || k.starts_with("xmlns:"))
    {
        return false;
    }
    let mut saw = false;
    for ext in el.element_children() {
        if ext.local_name() != "ext" {
            return false;
        }
        let mut id_count = 0;
        for child in ext.element_children() {
            if child.local_name() == "uniqueId" {
                if child.element_children().next().is_some() {
                    return false;
                }
                id_count += 1;
            } else {
                return false;
            }
        }
        if id_count != 1 {
            return false;
        }
        saw = true;
    }
    saw
}

fn official_like_flag_off(el: &Element, name: &str) -> bool {
    !flag(el, name).unwrap_or(false)
}

/// Slide-only official-like linear trendline and y/fixedVal error bars on a
/// clustered column or bar. Point markers stay unread here; invertIfNegative
/// dPt is already applied by the bar/column path.
fn read_official_like_col_bar_decor(
    ser: &Element,
) -> Result<
    (
        Vec<Option<PointMarker>>,
        Vec<SeriesTrendline>,
        Vec<SeriesErrBars>,
    ),
    Error,
> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut trendline: Vec<SeriesTrendline> = Vec::new();
    let mut err_bars: Vec<SeriesErrBars> = Vec::new();
    for child in ser.element_children() {
        match child.local_name() {
            "trendline" => {
                trendline.push(read_official_like_trendline_kind(child, true)?);
            }
            "errBars" => {
                let bars = read_official_like_err_bars_kind(child, true)?;
                if err_bars.iter().any(|e| e.dir == bars.dir) {
                    return Err(unsupported());
                }
                err_bars.push(bars);
            }
            _ => {}
        }
    }
    Ok((Vec::new(), trendline, err_bars))
}

/// Official-like line/scatter/area dPt, linear trendline, and y/fixedVal
/// error bars. Styled, other types, or unknown children stay NI.
fn read_official_like_series_decor(
    ser: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    n: usize,
    kind: PlotKind,
    slide: bool,
) -> Result<
    (
        Vec<Option<PointMarker>>,
        Vec<SeriesTrendline>,
        Vec<SeriesErrBars>,
    ),
    Error,
> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let is_area = kind == PlotKind::StandardArea;
    let mut point_markers = vec![None; n];
    let mut area_used = vec![false; n];
    let mut trendline: Vec<SeriesTrendline> = Vec::new();
    let mut err_bars: Vec<SeriesErrBars> = Vec::new();
    for child in ser.element_children() {
        match child.local_name() {
            "dPt" => {
                let idx = number_val(child, "idx").ok_or_else(unsupported)?;
                if !idx.is_finite() || idx < 0.0 || idx.fract() != 0.0 || idx as usize >= n {
                    return Err(unsupported());
                }
                let index = idx as usize;
                if is_area {
                    if area_used[index] {
                        return Err(unsupported());
                    }
                    read_official_like_area_dpt(child, accents)?;
                    area_used[index] = true;
                    // Official Chart.Export of the F32 area dPt (explicit
                    // srgb FF0000 at idx=3) shows no distinct point-region
                    // fill. Do not invent a category-band paint rule.
                } else {
                    if point_markers[index].is_some() {
                        return Err(unsupported());
                    }
                    point_markers[index] = Some(read_official_like_line_scatter_dpt(
                        child, accents, dpi, slide,
                    )?);
                }
            }
            "trendline" => {
                if !slide && !trendline.is_empty() {
                    return Err(unsupported());
                }
                trendline.push(read_official_like_trendline_kind(child, slide)?);
            }
            "errBars" => {
                let bars = read_official_like_err_bars_kind(child, slide)?;
                if !slide && !err_bars.is_empty() {
                    return Err(unsupported());
                }
                if err_bars.iter().any(|e| e.dir == bars.dir) {
                    return Err(unsupported());
                }
                err_bars.push(bars);
            }
            _ => {}
        }
    }
    Ok((point_markers, trendline, err_bars))
}

fn read_official_like_line_scatter_dpt(
    dpt: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    slide: bool,
) -> Result<PointMarker, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if !official_like_flag_off(dpt, "bubble3D") {
        return Err(unsupported());
    }
    let mut marker = None;
    for child in dpt.element_children() {
        match child.local_name() {
            "idx" | "bubble3D" => {}
            "marker" => {
                if marker.is_some() {
                    return Err(unsupported());
                }
                marker = Some(read_official_like_dpt_marker(child, accents, dpi, slide)?);
            }
            "extLst" => {
                if !official_like_inert_unique_id_ext_lst(child) {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    // Require an explicit marker symbol and size. An omitted dPt marker
    // would need an invented default color/symbol, which stays NI.
    let (kind, color, hollow, line) = marker.ok_or_else(unsupported)?;
    Ok(PointMarker {
        marker: kind,
        color,
        hollow,
        line,
    })
}

fn read_official_like_dpt_marker(
    marker: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    slide: bool,
) -> Result<(MarkerKind, Option<[u8; 3]>, bool, Option<MarkerLine>), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let symbol = marker
        .child_by_local("symbol")
        .and_then(|el| el.attr_local("val"))
        .ok_or_else(unsupported)?;
    if symbol == "none" || symbol == "auto" {
        return Err(unsupported());
    }
    let symbol = marker_symbol_from_name(symbol).ok_or_else(unsupported)?;
    let size_pt = number_val(marker, "size").ok_or_else(unsupported)?;
    if !size_pt.is_finite() || size_pt <= 0.0 {
        return Err(unsupported());
    }
    let mut marker_color = None;
    let mut hollow = false;
    let mut line = None;
    for child in marker.element_children() {
        match child.local_name() {
            "symbol" | "size" => {}
            "spPr" => {
                for sp in child.element_children() {
                    match sp.local_name() {
                        "solidFill" => {
                            marker_color =
                                Some(color_of_slot(sp, &accents).ok_or_else(unsupported)?);
                        }
                        "noFill" => {
                            if !slide {
                                return Err(unsupported());
                            }
                            hollow = true;
                        }
                        "ln" => {
                            let style = read_solid_ln(sp, accents, 1.0, dpi)?;
                            if let Some(color) = style.color {
                                if style.visible && style.width > 0.0 {
                                    line = Some(MarkerLine {
                                        color,
                                        width: style.width,
                                    });
                                }
                            }
                        }
                        "effectLst" => {
                            if sp.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok((
        shaped_marker(symbol, size_pt, dpi),
        marker_color,
        hollow,
        line,
    ))
}

fn read_official_like_area_dpt(dpt: &Element, accents: [[u8; 3]; 6]) -> Result<(), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if !official_like_flag_off(dpt, "bubble3D") {
        return Err(unsupported());
    }
    let mut saw_fill = false;
    for child in dpt.element_children() {
        match child.local_name() {
            "idx" | "bubble3D" => {}
            "spPr" => {
                for sp in child.element_children() {
                    match sp.local_name() {
                        "solidFill" => {
                            if color_has_non_opaque_alpha(sp) {
                                return Err(unsupported());
                            }
                            let _ = color_of_slot(sp, &accents).ok_or_else(unsupported)?;
                            saw_fill = true;
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
            "extLst" => {
                if !official_like_inert_unique_id_ext_lst(child) {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    // Accept the written opaque solidFill so the chart can export. The
    // official F32 matrix does not discriminate a painted point region.
    if !saw_fill {
        return Err(unsupported());
    }
    Ok(())
}

fn axis_titles_of_plot(plot: &Element) -> (Option<String>, Option<String>) {
    if let Some(cat) = plot.child_by_local("catAx") {
        (
            axis_title_text(cat),
            plot.child_by_local("valAx").and_then(axis_title_text),
        )
    } else {
        // Scatter: first valAx is the bottom (cat) axis, second is the left (val) axis.
        let vals: Vec<&Element> = plot.children_by_local("valAx");
        (
            vals.first().copied().and_then(axis_title_text),
            vals.get(1).copied().and_then(axis_title_text),
        )
    }
}

fn read_official_like_trendline(el: &Element) -> Result<SeriesTrendline, Error> {
    read_official_like_trendline_kind(el, false)
}

fn read_official_like_trendline_kind(el: &Element, slide: bool) -> Result<SeriesTrendline, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if !el
        .attrs
        .iter()
        .all(|(k, _)| k == "xmlns" || k.starts_with("xmlns:"))
    {
        return Err(unsupported());
    }
    let mut kind = None;
    let mut order = 2u32;
    let mut period = 2u32;
    let mut disp_eq = false;
    let mut disp_r2 = false;
    let mut forward = 0.0;
    let mut backward = 0.0;
    let mut intercept = None;
    let mut name = None;
    let mut line_color = None;
    let mut line_width = None;
    for child in el.element_children() {
        if child.local_name() == "spPr" {
            // Excel leftover still rejects a styled trendline, including a
            // width-only a:ln. A slide may paint official-like solid a:ln
            // + a:solidFill (srgb). Locale trendline legend text is not
            // invented.
            if !slide {
                return Err(unsupported());
            }
            let (color, width) = read_slide_trendline_sppr(child)?;
            line_color = color;
            line_width = width;
            continue;
        }
        if child.element_children().next().is_some() {
            return Err(unsupported());
        }
        match child.local_name() {
            "trendlineType" => {
                let typ = child.attr_local("val").ok_or_else(unsupported)?;
                kind = Some(match typ {
                    "linear" => TrendlineKind::Linear,
                    "log" if slide => TrendlineKind::Log,
                    "exp" if slide => TrendlineKind::Exp,
                    "power" if slide => TrendlineKind::Power,
                    "poly" if slide => TrendlineKind::Poly,
                    "movingAvg" if slide => TrendlineKind::MovingAvg,
                    _ => return Err(unsupported()),
                });
            }
            "order" => {
                let parsed = child
                    .attr_local("val")
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|n| (2..=6).contains(n))
                    .ok_or_else(unsupported)?;
                order = parsed;
            }
            "period" => {
                let parsed = child
                    .attr_local("val")
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|n| *n >= 2)
                    .ok_or_else(unsupported)?;
                period = parsed;
            }
            "dispRSqr" => {
                disp_r2 = !matches!(child.attr_local("val"), Some("0" | "false" | "off") | None);
                if disp_r2 && !slide {
                    return Err(unsupported());
                }
            }
            "dispEq" => {
                disp_eq = !matches!(child.attr_local("val"), Some("0" | "false" | "off") | None);
                if disp_eq && !slide {
                    return Err(unsupported());
                }
            }
            "forward" if slide => {
                forward = child
                    .attr_local("val")
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .ok_or_else(unsupported)?;
            }
            "backward" if slide => {
                backward = child
                    .attr_local("val")
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .ok_or_else(unsupported)?;
            }
            "intercept" if slide => {
                intercept = Some(
                    child
                        .attr_local("val")
                        .and_then(|s| s.parse::<f64>().ok())
                        .filter(|n| n.is_finite())
                        .ok_or_else(unsupported)?,
                );
            }
            "name" if slide => {
                // Write contract uses <c:name>text</c:name> (direct text, not a:t).
                let trimmed = child.text_content().trim().to_string();
                if trimmed.is_empty() {
                    return Err(unsupported());
                }
                name = Some(trimmed);
            }
            _ => return Err(unsupported()),
        }
    }
    let kind = kind.ok_or_else(unsupported)?;
    Ok(SeriesTrendline {
        kind,
        order,
        period,
        disp_eq,
        disp_r2,
        forward,
        backward,
        intercept,
        name,
        line_color,
        line_width,
    })
}

/// Official-like solid trendline line: a single a:ln with a:solidFill and
/// srgbClr, optional w in EMU. Other fills, dashes, or effects stay
/// unsupported so Excel leftover width-only fixtures stay NI on Excel and
/// do not invent a color on a slide.
fn read_slide_trendline_sppr(sppr: &Element) -> Result<(Option<[u8; 3]>, Option<f64>), Error> {
    read_slide_solid_or_width_ln(sppr)
}

/// Official-like solid or width-only a:ln in c:spPr. A width-only line
/// keeps the default INK color (locale captions are not invented). Other
/// fills, dashes, or effects stay unsupported so Excel leftover
/// width-only fixtures stay NI on Excel.
fn read_slide_solid_or_width_ln(sppr: &Element) -> Result<(Option<[u8; 3]>, Option<f64>), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut ln = None;
    for child in sppr.element_children() {
        if child.local_name() == "ln" && ln.is_none() {
            ln = Some(child);
        } else {
            return Err(unsupported());
        }
    }
    let ln = ln.ok_or_else(unsupported)?;
    let width_emu = ln
        .attr_local("w")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|w| w.is_finite() && *w > 0.0);
    let mut color = None;
    for child in ln.element_children() {
        if child.local_name() != "solidFill" {
            return Err(unsupported());
        }
        let Some(clr) = child.element_children().next() else {
            return Err(unsupported());
        };
        if clr.local_name() != "srgbClr" {
            return Err(unsupported());
        }
        let val = clr.attr_local("val").ok_or_else(unsupported)?;
        if val.len() != 6 {
            return Err(unsupported());
        }
        let parse_byte = |s: &str| u8::from_str_radix(s, 16).map_err(|_| unsupported());
        color = Some([
            parse_byte(&val[0..2])?,
            parse_byte(&val[2..4])?,
            parse_byte(&val[4..6])?,
        ]);
    }
    if color.is_none() && width_emu.is_none() {
        return Err(unsupported());
    }
    Ok((color, width_emu))
}

/// Slide-only line decoration (dropLines / hiLowLines) with a single
/// official-like c:spPr. Empty decorations stay on the existing path.
fn read_slide_decor_sppr(el: &Element) -> Result<(Option<[u8; 3]>, Option<f64>), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut sppr = None;
    for child in el.element_children() {
        if child.local_name() == "spPr" && sppr.is_none() {
            sppr = Some(child);
        } else {
            return Err(unsupported());
        }
    }
    let sppr = sppr.ok_or_else(unsupported)?;
    read_slide_solid_or_width_ln(sppr)
}

fn read_official_like_err_bars(el: &Element) -> Result<SeriesErrBars, Error> {
    read_official_like_err_bars_kind(el, false)
}

fn read_official_like_err_bars_kind(el: &Element, slide: bool) -> Result<SeriesErrBars, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if !el
        .attrs
        .iter()
        .all(|(k, _)| k == "xmlns" || k.starts_with("xmlns:"))
    {
        return Err(unsupported());
    }
    let mut typ = None;
    let mut val = None;
    let mut val_kind = None;
    let mut plus = Vec::new();
    let mut minus = Vec::new();
    let mut end_caps = true;
    let mut dir = ErrBarDir::Y;
    let mut line_color = None;
    let mut line_width = None;
    for child in el.element_children() {
        match child.local_name() {
            "errDir" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                match child.attr_local("val") {
                    Some("y") | None => {}
                    Some("x") if slide => dir = ErrBarDir::X,
                    _ => return Err(unsupported()),
                }
            }
            "errBarType" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                typ = Some(match child.attr_local("val") {
                    Some("both") => ErrBarType::Both,
                    Some("plus") => ErrBarType::Plus,
                    Some("minus") => ErrBarType::Minus,
                    _ => return Err(unsupported()),
                });
            }
            "errValType" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                val_kind = Some(match child.attr_local("val") {
                    Some("fixedVal") => ErrValKind::Fixed,
                    Some("stdErr") if slide => ErrValKind::StdErr,
                    Some("stdDev") if slide => ErrValKind::StdDev,
                    Some("percentage") if slide => ErrValKind::Percentage,
                    Some("cust") if slide => ErrValKind::Custom,
                    _ => return Err(unsupported()),
                });
            }
            "noEndCap" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                end_caps = matches!(child.attr_local("val"), Some("0" | "false" | "off") | None);
            }
            "val" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let parsed = child
                    .attr_local("val")
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .ok_or_else(unsupported)?;
                val = Some(parsed);
            }
            "plus" if slide => {
                plus = read_err_cust_values(child).ok_or_else(unsupported)?;
            }
            "minus" if slide => {
                minus = read_err_cust_values(child).ok_or_else(unsupported)?;
            }
            "spPr" if slide => {
                let (color, width) = read_slide_solid_or_width_ln(child)?;
                line_color = color;
                line_width = width;
            }
            _ => return Err(unsupported()),
        }
    }
    let typ = typ.ok_or_else(unsupported)?;
    let kind = val_kind.ok_or_else(unsupported)?;
    let fixed_val = match kind {
        ErrValKind::Fixed | ErrValKind::Percentage | ErrValKind::StdDev => {
            val.ok_or_else(unsupported)?
        }
        ErrValKind::StdErr => 0.0,
        ErrValKind::Custom => {
            if plus.is_empty() || minus.is_empty() {
                return Err(unsupported());
            }
            0.0
        }
    };
    Ok(SeriesErrBars {
        typ,
        kind,
        fixed_val,
        plus,
        minus,
        end_caps,
        dir,
        line_color,
        line_width,
    })
}

fn read_err_cust_values(el: &Element) -> Option<Vec<f64>> {
    let lit = el.child_by_local("numLit")?;
    let mut out = Vec::new();
    for pt in lit.children_by_local("pt") {
        let v = pt.child_by_local("v")?.text_content().parse::<f64>().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        out.push(v);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn standard_line_combo_wrapper(wrap: &Element) -> bool {
    line_combo_wrapper(wrap, false)
}

fn line_combo_wrapper(wrap: &Element, slide: bool) -> bool {
    if wrap.local_name() != "lineChart" {
        return false;
    }
    let grouping = wrap
        .child_by_local("grouping")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("standard");
    // Excel keeps official F26 wrapper smooth=0. A slide may also paint
    // an official-like smooth line with the existing line path.
    if grouping != "standard"
        || flag(wrap, "varyColors").unwrap_or(false)
        || (flag(wrap, "smooth").unwrap_or(false) && !slide)
    {
        return false;
    }
    if wrap.element_children().any(|child| {
        matches!(
            child.local_name(),
            "dropLines" | "hiLowLines" | "upDownBars"
        )
    }) {
        return false;
    }
    wrap.element_children()
        .filter(|el| el.local_name() == "ser")
        .all(|ser| {
            slide
                || ser
                    .child_by_local("marker")
                    .and_then(|m| m.child_by_local("symbol"))
                    .and_then(|s| s.attr_local("val"))
                    == Some("none")
        })
}

fn standard_area_combo_wrapper(wrap: &Element) -> bool {
    area_combo_wrapper(wrap, "standard")
}

fn stacked_area_combo_wrapper(wrap: &Element) -> bool {
    area_combo_wrapper(wrap, "stacked")
}

fn area_combo_wrapper(wrap: &Element, grouping_want: &str) -> bool {
    if wrap.local_name() != "areaChart" {
        return false;
    }
    let grouping = wrap
        .child_by_local("grouping")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("standard");
    grouping == grouping_want
        && !flag(wrap, "varyColors").unwrap_or(false)
        && !wrap
            .element_children()
            .any(|child| child.local_name() == "dropLines")
}

fn official_like_bar_line_wrappers(wrappers: &[&Element]) -> bool {
    wrappers.len() == 2
        && clustered_bar_wrapper(wrappers[0])
        && standard_line_combo_wrapper(wrappers[1])
        && wrapper_ser_count(wrappers[0]) == 1
        && wrapper_ser_count(wrappers[1]) == 1
}

fn official_like_bar_area_wrappers(wrappers: &[&Element]) -> bool {
    wrappers.len() == 2
        && clustered_bar_wrapper(wrappers[0])
        && standard_area_combo_wrapper(wrappers[1])
        && wrapper_ser_count(wrappers[0]) == 1
        && wrapper_ser_count(wrappers[1]) == 1
}

fn bar_chart_dir(wrap: &Element) -> Option<&str> {
    if wrap.local_name() != "barChart" {
        return None;
    }
    Some(
        wrap.child_by_local("barDir")
            .and_then(|el| el.attr_local("val"))
            .unwrap_or("col"),
    )
}

fn official_like_bar_col_wrappers(wrappers: &[&Element]) -> bool {
    wrappers.len() == 2
        && clustered_bar_wrapper(wrappers[0])
        && clustered_col_wrapper(wrappers[1])
        && wrapper_ser_count(wrappers[0]) == 1
        && wrapper_ser_count(wrappers[1]) == 1
}

fn official_like_slide_secondary_wrappers(wrappers: &[&Element]) -> bool {
    (wrappers.len() == 2 || wrappers.len() == 3)
        && wrappers.iter().all(|wrap| {
            wrapper_ser_count(wrap) == 1
                && (clustered_col_wrapper(wrap)
                    || clustered_bar_wrapper(wrap)
                    || standard_line_combo_wrapper(wrap)
                    || standard_area_combo_wrapper(wrap))
        })
}

fn col_combo_wrapper(wrap: &Element, slide: bool) -> bool {
    if wrap.local_name() != "barChart" {
        return false;
    }
    let dir = wrap
        .child_by_local("barDir")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("bar");
    let grouping = wrap
        .child_by_local("grouping")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("clustered");
    // Excel keeps official F26 col grouping=clustered. A slide may also
    // compose an already-locked stacked column path with a line.
    let grouping_ok = grouping == "clustered" || (slide && grouping == "stacked");
    dir == "col"
        && grouping_ok
        && !flag(wrap, "varyColors").unwrap_or(false)
        && (number_val(wrap, "gapWidth").unwrap_or(150.0) - 150.0).abs() <= 1e-9
        && number_val(wrap, "overlap").unwrap_or(0.0).abs() <= 1e-9
}

fn official_like_volume_stock_wrapper(wrap: &Element) -> bool {
    if wrap.local_name() != "stockChart" || wrap.child_by_local("hiLowLines").is_none() {
        return false;
    }
    let n = wrapper_ser_count(wrap);
    let up = wrap.child_by_local("upDownBars");
    match (n, up) {
        (3, None) => true,
        (4, Some(el)) => official_like_up_down_bars(el).is_some(),
        _ => false,
    }
}

fn official_like_volume_stock_combo(wrappers: &[&Element]) -> bool {
    wrappers.len() == 2
        && clustered_col_wrapper(wrappers[0])
        && wrapper_ser_count(wrappers[0]) == 1
        && official_like_volume_stock_wrapper(wrappers[1])
}

fn official_like_four_wrapper_combo(wrappers: &[&Element], slide: bool) -> bool {
    if !slide || wrappers.len() != 4 {
        return false;
    }
    let mut saw_col = false;
    let mut saw_line = false;
    let mut saw_area = false;
    let mut saw_bar = false;
    for wrap in wrappers {
        if wrapper_ser_count(wrap) != 1 {
            return false;
        }
        if clustered_col_wrapper(wrap) && !saw_col {
            saw_col = true;
        } else if line_combo_wrapper(wrap, true) && !saw_line {
            saw_line = true;
        } else if standard_area_combo_wrapper(wrap) && !saw_area {
            saw_area = true;
        } else if clustered_bar_wrapper(wrap) && !saw_bar {
            saw_bar = true;
        } else {
            return false;
        }
    }
    saw_col && saw_line && saw_area && saw_bar
}

fn official_like_three_wrapper_combo(wrappers: &[&Element], slide: bool) -> bool {
    if !slide || wrappers.len() != 3 {
        return false;
    }
    let mut saw_col = false;
    let mut saw_line = false;
    let mut saw_area = false;
    for wrap in wrappers {
        if wrapper_ser_count(wrap) != 1 {
            return false;
        }
        if clustered_col_wrapper(wrap) && !saw_col {
            saw_col = true;
        } else if line_combo_wrapper(wrap, true) && !saw_line {
            saw_line = true;
        } else if standard_area_combo_wrapper(wrap) && !saw_area {
            saw_area = true;
        } else {
            return false;
        }
    }
    saw_col && saw_line && saw_area
}

/// Official F26 shared-primary combos: clustered col + standard line
/// (1 or 2 column series), or standard area + clustered col (1+1), sharing
/// one catAx/valAx pair with crossBetween=between. Close-enough composition
/// of already-locked paint paths; not a general F26 combo lock.
/// A slide may also paint 3 column series, a stacked col+line, line+area,
/// bar+area, line+bar, area+bar, line+col, area+line, bar+col, col+bar,
/// a three-wrapper col+line+area, a four-wrapper col+line+area+bar,
/// or a volume (vhlc/vohlc) stock.
fn official_like_shared_primary_combo(wrappers: &[&Element], slide: bool) -> Result<(), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if wrappers.len() != 2 && wrappers.len() != 3 && !(slide && wrappers.len() == 4) {
        return Err(unsupported());
    }
    let ids: Vec<Vec<_>> = wrappers.iter().map(|wrap| wrapper_ax_ids(wrap)).collect();
    // Official PowerPoint exports a clustered-col + pieChart combo whose pie
    // wrapper has no axId. Slide-only; Excel leftover gates stay closed.
    if official_like_col_pie_combo(wrappers, slide) {
        return Ok(());
    }
    if ids.iter().any(|pair| pair.len() != 2) {
        return Err(unsupported());
    }
    let same_axes = ids.iter().all(|pair| {
        pair.iter().all(|id| ids[0].contains(id)) && ids[0].iter().all(|id| pair.contains(id))
    });
    if !same_axes {
        return Err(unsupported());
    }
    // A slide may paint wrapper showVal on already-locked combo types.
    // Excel leftover thresholds still require hidden labels.
    if !slide {
        for wrap in wrappers {
            data_labels_hidden(wrap.child_by_local("dLbls"))?;
        }
    }
    if wrappers.len() == 4 {
        if official_like_four_wrapper_combo(wrappers, slide) {
            return Ok(());
        }
        return Err(unsupported());
    }
    if wrappers.len() == 3 {
        if official_like_three_wrapper_combo(wrappers, slide) {
            return Ok(());
        }
        return Err(unsupported());
    }
    let n0 = wrapper_ser_count(wrappers[0]);
    let n1 = wrapper_ser_count(wrappers[1]);
    // Excel keeps official F26 marker=none on the line wrapper. A slide may
    // also paint auto or shaped markers with the existing line path.
    let line_ok = line_combo_wrapper(wrappers[1], slide);
    let n0_col_ok = n0 == 1 || n0 == 2 || (slide && n0 == 3);
    let col_line = col_combo_wrapper(wrappers[0], slide) && line_ok && n0_col_ok && n1 == 1;
    let area_col = standard_area_combo_wrapper(wrappers[0])
        && clustered_col_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    // insertChart stacked-area + clustered-col on one primary axis pair.
    let area_stacked_col = stacked_area_combo_wrapper(wrappers[0])
        && clustered_col_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    let col_area = clustered_col_wrapper(wrappers[0])
        && standard_area_combo_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    // Close-enough composition of already-locked bar and line paths on a
    // shared primary axis pair; not a general F26 combo lock.
    let bar_line = slide && clustered_bar_wrapper(wrappers[0]) && line_ok && n0 == 1 && n1 == 1;
    let line_area = slide
        && line_combo_wrapper(wrappers[0], slide)
        && standard_area_combo_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    let bar_area = slide
        && clustered_bar_wrapper(wrappers[0])
        && standard_area_combo_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    // Reversed wrapper order: official PowerPoint exports these on a
    // shared primary pair. Slide-only; Excel leftover gates stay closed.
    let line_bar = slide
        && line_combo_wrapper(wrappers[0], slide)
        && clustered_bar_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    let area_bar = slide
        && standard_area_combo_wrapper(wrappers[0])
        && clustered_bar_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    let line_col = slide
        && line_combo_wrapper(wrappers[0], slide)
        && clustered_col_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    let area_line = slide
        && standard_area_combo_wrapper(wrappers[0])
        && line_combo_wrapper(wrappers[1], slide)
        && n0 == 1
        && n1 == 1;
    let bar_col = slide
        && clustered_bar_wrapper(wrappers[0])
        && clustered_col_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    let col_bar = slide
        && clustered_col_wrapper(wrappers[0])
        && clustered_bar_wrapper(wrappers[1])
        && n0 == 1
        && n1 == 1;
    let volume_stock = official_like_volume_stock_combo(wrappers);
    let col_scatter = official_like_col_scatter_combo(wrappers, slide);
    if col_line
        || area_col
        || area_stacked_col
        || col_area
        || bar_line
        || line_area
        || bar_area
        || line_bar
        || area_bar
        || line_col
        || area_line
        || bar_col
        || col_bar
        || volume_stock
        || col_scatter
    {
        Ok(())
    } else {
        Err(unsupported())
    }
}

fn official_like_col_scatter_combo(wrappers: &[&Element], slide: bool) -> bool {
    if !slide || wrappers.len() != 2 {
        return false;
    }
    if !clustered_col_wrapper(wrappers[0]) || wrappers[1].local_name() != "scatterChart" {
        return false;
    }
    if wrapper_ser_count(wrappers[0]) != 1 || wrapper_ser_count(wrappers[1]) != 1 {
        return false;
    }
    if flag(wrappers[1], "varyColors").unwrap_or(false) {
        return false;
    }
    let style = wrappers[1]
        .child_by_local("scatterStyle")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("lineMarker");
    matches!(style, "lineMarker" | "marker" | "line")
}

fn official_like_col_pie_combo(wrappers: &[&Element], slide: bool) -> bool {
    if !slide || wrappers.len() != 2 {
        return false;
    }
    if !clustered_col_wrapper(wrappers[0]) || wrappers[1].local_name() != "pieChart" {
        return false;
    }
    if wrapper_ser_count(wrappers[0]) != 1 || wrapper_ser_count(wrappers[1]) != 1 {
        return false;
    }
    wrapper_ax_ids(wrappers[0]).len() == 2 && wrapper_ax_ids(wrappers[1]).is_empty()
}

pub(super) fn series_numbers(
    parent: Option<&Element>,
    sheet: &str,
    cells: Option<&super::super::sparkline::CellCache>,
) -> Vec<Option<f64>> {
    let cached = cache_numbers(parent);
    if !cached.is_empty() {
        return cached;
    }
    let Some(text) = formula_text(parent) else {
        return Vec::new();
    };
    numbers_from_cells(&text, sheet, cells).unwrap_or_default()
}

pub(super) fn formula_text(parent: Option<&Element>) -> Option<String> {
    let text = find_deep(parent?, "f")?.text_content();
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

pub(super) fn numbers_from_cells(
    formula: &str,
    sheet: &str,
    cells: Option<&super::super::sparkline::CellCache>,
) -> Option<Vec<Option<f64>>> {
    let values = super::super::sparkline::range_values(formula, sheet, cells?)?;
    Some(values.into_iter().map(json_number).collect())
}

pub(super) fn labels_from_cells(
    formula: &str,
    sheet: &str,
    cells: Option<&super::super::sparkline::CellCache>,
) -> Option<Vec<String>> {
    let values = super::super::sparkline::range_values(formula, sheet, cells?)?;
    Some(values.into_iter().map(json_label).collect())
}

pub(super) fn json_number(value: serde_json::Value) -> Option<f64> {
    match value {
        serde_json::Value::Number(n) => n.as_f64().filter(|n| n.is_finite()),
        serde_json::Value::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
        serde_json::Value::String(s) => parse_chart_number(&s),
        _ => None,
    }
}

/// Excel charts treat an empty string (empty `inlineStr`, empty cached `<c:v>`) as 0
/// and keep the stroke connected. A missing cell, an omitted cache point, or an
/// unparsable value such as `#N/A` stays `None` and breaks the stroke.
pub(super) fn parse_chart_number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        Some(0.0)
    } else {
        text.parse().ok().filter(|n: &f64| n.is_finite())
    }
}

pub(super) fn json_label(value: serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s,
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(true) => "TRUE".into(),
        serde_json::Value::Bool(false) => "FALSE".into(),
        _ => String::new(),
    }
}

pub(super) fn series_name(
    ser: &Element,
    sheet: &str,
    cells: Option<&super::super::sparkline::CellCache>,
) -> Option<String> {
    let tx = ser.child_by_local("tx")?;
    if let Some(v) = tx.child_by_local("v") {
        let text = v.text_content();
        if !text.is_empty() {
            return Some(text);
        }
    }
    if let Some(cache) = find_deep(tx, "strCache").or_else(|| find_deep(tx, "numCache")) {
        let text = cache_labels_of(cache).into_iter().next()?;
        if !text.is_empty() {
            return Some(text);
        }
    }
    let text = formula_text(Some(tx))?;
    labels_from_cells(&text, sheet, cells)?
        .into_iter()
        .find(|label| !label.is_empty())
}

/// Preserved inherited chart pen / legacy scatter normalization. Native
/// explicit width controls have a distinct nearest-pixel rule (chart_stroke).
/// In particular omitted w remains the accepted 2.25pt/default 4px at 106dpi;
/// an explicit 2.25pt resolves to 3px. Do not globally replace this old rule.
pub(super) fn excel_chart_line_width_px(px: f64) -> f64 {
    if !px.is_finite() || px <= 0.0 {
        return px;
    }
    let rounded = px.round();
    if (px - rounded).abs() <= 1e-6 {
        rounded
    } else {
        px.ceil()
    }
}

pub(super) fn read_line_series(
    ser: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    slot: usize,
    explicit_pens: bool,
    slide: bool,
) -> Result<LineSeriesStyle, Error> {
    // Official-like standard line series may set c:smooth=1. The
    // StandardLine arm still rejects combo / radar / stacked / 3D /
    // dashed cases. Scatter may override the flag after this returns.
    // Official-like dPt / trendline / errBars are accepted later in
    // the series constructor, not rejected here.
    let mut dash = None;
    let mut cap = stroke::Cap::Round;
    let mut join = stroke::Join::Round;
    let mut visible = true;
    let mut width = excel_chart_line_width_px(dpi.pt_to_px_font(2.25));
    let mut color = None;
    if let Some(sp) = ser.child_by_local("spPr") {
        let style = read_line_sp_pr(sp, accents, dpi, explicit_pens, slide)?;
        dash = style.dash;
        cap = style.cap;
        join = style.join;
        visible = style.visible;
        width = excel_chart_line_width_px(style.width);
        color = style.color;
    }
    if color.is_none() {
        color = series_color(ser, accents);
    }
    let (marker, marker_color, marker_hollow, marker_line) =
        read_line_marker(ser, accents, dpi, slot, slide)?;
    Ok(LineSeriesStyle {
        dash,
        cap,
        join,
        color,
        visible,
        width,
        marker,
        marker_color,
        marker_hollow,
        marker_line,
        smooth: flag(ser, "smooth").unwrap_or(false),
    })
}

pub(super) fn read_line_sp_pr(
    sp: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    explicit_pens: bool,
    allow_slide_preset_dash: bool,
) -> Result<LineSeriesStyle, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut dash = None;
    let mut cap = stroke::Cap::Round;
    let mut join = stroke::Join::Round;
    let mut visible = true;
    let mut width = excel_chart_line_width_px(dpi.pt_to_px_font(2.25));
    let mut color = None;
    for child in sp.element_children() {
        match child.local_name() {
            "noFill" | "solidFill" => {}
            "effectLst" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
            }
            "ln" => {
                let line = read_ln_ex(
                    child,
                    accents,
                    width,
                    dpi,
                    explicit_pens,
                    allow_slide_preset_dash,
                )?;
                dash = line.dash;
                cap = line.cap;
                join = line.join;
                visible = line.visible;
                width = excel_chart_line_width_px(line.width);
                if line.color.is_some() {
                    color = line.color;
                }
            }
            _ => return Err(unsupported()),
        }
    }
    if color.is_none() {
        if let Some(fill) = sp.child_by_local("solidFill") {
            color = color_of_slot(fill, &accents);
        }
    }
    Ok(LineSeriesStyle {
        dash,
        cap,
        join,
        color,
        visible,
        width,
        marker: MarkerKind::None,
        marker_color: None,
        marker_hollow: false,
        marker_line: None,
        smooth: false,
    })
}

pub(super) fn read_solid_ln(
    ln: &Element,
    accents: [[u8; 3]; 6],
    default_width: f64,
    dpi: RenderDpi,
) -> Result<LineSeriesStyle, Error> {
    read_ln_with_caps(ln, accents, default_width, dpi, false)
}

pub(super) fn read_ln_with_caps(
    ln: &Element,
    accents: [[u8; 3]; 6],
    default_width: f64,
    dpi: RenderDpi,
    explicit_caps: bool,
) -> Result<LineSeriesStyle, Error> {
    read_ln_ex(ln, accents, default_width, dpi, explicit_caps, false)
}

fn read_ln_ex(
    ln: &Element,
    accents: [[u8; 3]; 6],
    default_width: f64,
    dpi: RenderDpi,
    explicit_caps: bool,
    allow_slide_preset_dash: bool,
) -> Result<LineSeriesStyle, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    // Omitted cap deliberately retains the accepted chart baseline, not a new
    // guessed global default. Only explicit cap values are expanded here.
    let cap = match ln.attr_local("cap") {
        Some(v) => stroke::Cap::from_ooxml(v).ok_or_else(unsupported)?,
        None => stroke::Cap::Round,
    };
    if !explicit_caps && cap != stroke::Cap::Round {
        return Err(unsupported());
    }
    // Official-like standard line charts may write non-sng ST_CompoundLine
    // and algn=in. Close-enough export keeps the existing single centered
    // stroke of the resolved pen; stripe ratios and inset offsets are not
    // uniquely locked from the official one-width horizontal matrix and
    // are not invented here. Other hosts keep the legacy sng/ctr gate.
    let cmpd_allowed: &[&str] = if explicit_caps {
        &["sng", "dbl", "thinThick", "thickThin", "tri"]
    } else {
        &["sng"]
    };
    let algn_allowed: &[&str] = if explicit_caps {
        &["ctr", "in"]
    } else {
        &["ctr"]
    };
    for (attr, allowed) in [("cmpd", cmpd_allowed), ("algn", algn_allowed)] {
        if let Some(val) = ln.attr_local(attr) {
            if !allowed.contains(&val) {
                return Err(unsupported());
            }
        }
    }
    for (name, _) in &ln.attrs {
        let local = name.rsplit(':').next().unwrap_or(name.as_str());
        if local == "xmlns" || name.starts_with("xmlns:") {
            continue;
        }
        if !matches!(local, "w" | "cap" | "cmpd" | "algn") {
            return Err(unsupported());
        }
    }
    let mut width = ln
        .attr_local("w")
        .and_then(|raw| raw.parse::<f64>().ok())
        .map(|emu| dpi.emu_to_px_f(emu))
        .unwrap_or(default_width);
    if !width.is_finite() || width < 0.0 {
        return Err(unsupported());
    }
    if explicit_caps && ln.attr_local("w").is_some() {
        width = stroke::explicit_pen_width_px(width).ok_or_else(unsupported)?;
    }
    let mut join = stroke::Join::Round;
    let mut dash = None;
    let mut dash_declared = false;
    let mut visible = true;
    let mut color = None;
    for child in ln.element_children() {
        match child.local_name() {
            "noFill" => visible = false,
            "solidFill" => {
                if cap != stroke::Cap::Round
                    && child
                        .element_children()
                        .any(|node| node.element_children().next().is_some())
                {
                    // New cap coverage is an opaque-color baseline, not permission
                    // to flatten alpha or invent additional color transforms.
                    return Err(unsupported());
                }
                color = Some(color_of_slot(child, &accents).ok_or_else(unsupported)?);
            }
            "custDash" => {
                // Explicit opaque custom dashes: flat and square positive stops;
                // round includes its caps and clamps short positive d to a dot.
                // Omitted caps and zero dash/space remain separately gated.
                if dash_declared
                    || !explicit_caps
                    || ln.attr_local("cap").is_none()
                    || child.attrs.iter().any(|(key, _)| !key.starts_with("xmlns"))
                    || ln
                        .attr_local("w")
                        .and_then(|v| v.parse::<f64>().ok())
                        .is_none_or(|w| !w.is_finite() || w <= 0.0)
                {
                    return Err(unsupported());
                }
                let mut stops = Vec::new();
                for stop in child.element_children() {
                    if stop.local_name() != "ds"
                        || stop.element_children().next().is_some()
                        || stop.attrs.iter().any(|(k, _)| {
                            !matches!(k.as_str(), "d" | "sp") && !k.starts_with("xmlns")
                        })
                    {
                        return Err(unsupported());
                    }
                    let percentage = |key| {
                        stop.attr_local(key)
                            .and_then(|v| v.parse::<i32>().ok())
                            .filter(|v| *v > 0)
                            .map(f64::from)
                            .ok_or_else(unsupported)
                    };
                    let d = percentage("d")?;
                    stops.push((d, percentage("sp")?));
                }
                dash = Some(std::sync::Arc::new(
                    stroke::DashPattern::from_width_percent(&stops, width)
                        .ok_or_else(unsupported)?,
                ));
                dash_declared = true;
            }
            "prstDash" => {
                if dash_declared {
                    return Err(unsupported());
                }
                dash_declared = true;
                let value = child.attr_local("val").unwrap_or("solid");
                if value != "solid" {
                    // Official-like standard line charts may omit cap and w.
                    // Presets reuse the same run/cap/join sampler and the
                    // DrawingML ST_PresetLineDashVal width-percent contract.
                    // Omitted cap keeps the accepted Round baseline; omitted w
                    // keeps the accepted default width (2.25pt / 4px at 106dpi).
                    // Explicit caps already accepted for this pen (flat/sq/rnd)
                    // reuse the same sampler. Close-enough export, not a unique
                    // official-matrix lock of period or phase. Invalid explicit
                    // widths, other hosts, and inferred COM weights stay out.
                    let explicit_w = ln.attr_local("w");
                    let parsed_w = explicit_w.and_then(|v| v.parse::<f64>().ok());
                    // Official PowerPoint 16 paints a slide scatter series
                    // with official-like a:prstDash. Reuse the existing
                    // preset dash sampler without opening the explicit-pen
                    // width, compound, cap, or line-end path. Excel leftover
                    // still rejects a dashed scatter pen.
                    if !(explicit_caps || allow_slide_preset_dash)
                        || (explicit_w.is_some()
                            && parsed_w.is_none_or(|w| !w.is_finite() || w <= 0.0))
                        || child.element_children().next().is_some()
                        || child
                            .attrs
                            .iter()
                            .any(|(k, _)| k != "val" && !k.starts_with("xmlns"))
                    {
                        return Err(unsupported());
                    }
                    dash = Some(std::sync::Arc::new(
                        stroke::DashPattern::from_preset_width(value, width)
                            .ok_or_else(unsupported)?,
                    ));
                }
            }
            "round" => {}
            "bevel" | "miter" if explicit_caps => {}
            "miter" | "bevel" if cap == stroke::Cap::Round => {}
            "headEnd" | "tailEnd" => {
                // Official-like standard line charts may include line ends.
                // Close-enough export paints the existing shaft; arrowhead
                // geometry, shaft shortening, and sm/med/lg size contracts
                // are not uniquely locked from the official one-width
                // horizontal matrix and are not invented here.
                if !explicit_caps
                    || child.element_children().next().is_some()
                    || child.attr_local("type").is_none_or(|v| {
                        !matches!(v, "triangle" | "arrow" | "stealth" | "oval" | "diamond")
                    })
                    || child
                        .attr_local("w")
                        .is_some_and(|v| !matches!(v, "sm" | "med" | "lg"))
                    || child
                        .attr_local("len")
                        .is_some_and(|v| !matches!(v, "sm" | "med" | "lg"))
                    || child.attrs.iter().any(|(k, _)| {
                        !matches!(k.as_str(), "type" | "w" | "len") && !k.starts_with("xmlns")
                    })
                {
                    return Err(unsupported());
                }
            }
            "effectLst" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    let joins: Vec<_> = ln
        .element_children()
        .filter(|c| matches!(c.local_name(), "round" | "bevel" | "miter"))
        .collect();
    // New noncustom joins require an explicitly resolved simple pen. Omitted
    // width/cap, default/round joins and other stroke readers keep their exact
    // legacy path; a styled join must not silently become a round join.
    let explicit_solid_join = dash.is_none()
        && explicit_caps
        && ln.attr_local("cap").is_some()
        && ln
            .attr_local("w")
            .and_then(|v| v.parse::<f64>().ok())
            .is_some_and(|w| w.is_finite() && w > 0.0)
        && joins
            .iter()
            .any(|c| matches!(c.local_name(), "bevel" | "miter"));
    if (dash.is_some() || explicit_solid_join)
        && (!visible
            || ln.element_children().any(|child| {
                child.local_name() == "solidFill"
                    && child
                        .element_children()
                        .any(|color| color.element_children().next().is_some())
            }))
    {
        return Err(unsupported());
    }
    if dash.is_some() || explicit_solid_join {
        if joins.len() > 1 {
            return Err(unsupported());
        }
        if let Some(c) = joins.first() {
            if c.element_children().next().is_some()
                || c.attrs.iter().any(|(k, _)| {
                    !k.starts_with("xmlns") && !(c.local_name() == "miter" && k == "lim")
                })
            {
                return Err(unsupported());
            }
            join = match c.local_name() {
                "bevel" => stroke::Join::Bevel,
                "miter" => {
                    // Office DrawingML default: 800%; verified against omitted
                    // lim native controls, not an invented renderer constant.
                    let limit = match c.attr_local("lim") {
                        Some(v) => v
                            .parse::<i32>()
                            .ok()
                            .filter(|v| *v >= 0)
                            .ok_or_else(unsupported)? as u32,
                        None => 800000,
                    };
                    stroke::Join::Miter { limit }
                }
                _ => stroke::Join::Round,
            };
        }
    } else if cap != stroke::Cap::Round
        && joins
            .iter()
            .any(|c| matches!(c.local_name(), "bevel" | "miter"))
    {
        // Unresolved/non-explicit solid pens remain outside this new path.
        return Err(unsupported());
    }
    if !visible {
        color = None;
    }
    Ok(LineSeriesStyle {
        dash,
        cap,
        join,
        color,
        visible,
        width,
        marker: MarkerKind::None,
        marker_color: None,
        marker_hollow: false,
        marker_line: None,
        smooth: false,
    })
}

pub(super) fn read_line_marker(
    ser: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    slot: usize,
    slide: bool,
) -> Result<(MarkerKind, Option<[u8; 3]>, bool, Option<MarkerLine>), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let Some(marker) = ser.child_by_local("marker") else {
        return Ok((
            shaped_marker(default_marker_symbol(slot), OMITTED_MARKER_SIZE_PT, dpi),
            None,
            false,
            None,
        ));
    };
    let symbol = marker
        .child_by_local("symbol")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("auto");
    if symbol == "none" {
        return Ok((MarkerKind::None, None, false, None));
    }
    let symbol = if symbol == "auto" {
        default_marker_symbol(slot)
    } else {
        marker_symbol_from_name(symbol).ok_or_else(unsupported)?
    };
    let size_pt = number_val(marker, "size").unwrap_or(EXPLICIT_MARKER_DEFAULT_SIZE_PT);
    if !size_pt.is_finite() || size_pt <= 0.0 {
        return Err(unsupported());
    }
    let mut marker_color = None;
    let mut marker_hollow = false;
    let mut marker_line = None;
    if let Some(sp) = marker.child_by_local("spPr") {
        for child in sp.element_children() {
            match child.local_name() {
                "solidFill" => {
                    marker_color = Some(color_of_slot(child, &accents).ok_or_else(unsupported)?);
                }
                "noFill" => {
                    if !slide {
                        return Err(unsupported());
                    }
                    marker_hollow = true;
                }
                "ln" => {
                    let style = read_solid_ln(child, accents, 1.0, dpi)?;
                    if let Some(color) = style.color {
                        if style.visible && style.width > 0.0 {
                            marker_line = Some(MarkerLine {
                                color,
                                width: style.width,
                            });
                        }
                    }
                }
                "effectLst" => {
                    if child.element_children().next().is_some() {
                        return Err(unsupported());
                    }
                }
                _ => return Err(unsupported()),
            }
        }
    }
    Ok((
        shaped_marker(symbol, size_pt, dpi),
        marker_color,
        marker_hollow,
        marker_line,
    ))
}

pub(super) fn pie_first_slice_ang(wrapper: &Element) -> Result<f64, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let Some(el) = wrapper.child_by_local("firstSliceAng") else {
        return Ok(0.0);
    };
    let angle = el
        .attr_local("val")
        .unwrap_or("0")
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(unsupported)?;
    if !(0.0..=360.0).contains(&angle) {
        return Err(unsupported());
    }
    if (angle - 360.0).abs() < 1e-9 {
        Ok(0.0)
    } else {
        Ok(angle)
    }
}

/// Official-like pie series/dPt linear gradient. Coordinates are the pie
/// plot square at paint time, not the F06 chart-frame rectangle. Only the
/// official F38 0° / 90° `a:lin` encodings (flip none, rotWithShape 1,
/// scaled 1, opaque or straight-alpha sRGB stops, empty tileRect, no path
/// shade) are accepted. Close-enough, not a unique official-matrix lock.
fn read_pie_sector_linear(grad: &Element, slide: bool) -> Result<LinearFrameGrad, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let flip = grad.attr_local("flip").unwrap_or("none");
    if flip != "none" {
        return Err(unsupported());
    }
    let rot = grad.attr_local("rotWithShape").unwrap_or("1");
    if rot != "1" {
        return Err(unsupported());
    }
    let mut gs_lst = None;
    let mut lin = None;
    let mut path = None;
    for child in grad.element_children() {
        match child.local_name() {
            "gsLst" if gs_lst.is_none() => gs_lst = Some(child),
            "lin" if lin.is_none() => lin = Some(child),
            "path" if slide && path.is_none() => {
                path = Some(read_measured_center_path_shade(child)?);
            }
            "tileRect" => {}
            _ => return Err(unsupported()),
        }
    }
    if path.is_some() && lin.is_some() {
        return Err(unsupported());
    }
    let gs_lst = gs_lst.ok_or_else(unsupported)?;
    // Official PowerPoint 16 of omitted a:lin, or a:lin ang=0 scaled=0, is
    // the same horizontal field as the F38 0° / scaled=1 encoding. A slide
    // accepts those official-same forms. Excel leftover F38 stays NI.
    let ang: i64 = if let Some(lin) = lin {
        let scaled = lin.attr_local("scaled").unwrap_or("1");
        if scaled != "1" && !(slide && scaled == "0") {
            return Err(unsupported());
        }
        lin.attr_local("ang")
            .ok_or_else(unsupported)?
            .parse()
            .map_err(|_| unsupported())?
    } else if slide {
        LINEAR_ANG_HORIZONTAL
    } else {
        return Err(unsupported());
    };
    if ang != LINEAR_ANG_HORIZONTAL && ang != LINEAR_ANG_VERTICAL {
        return Err(unsupported());
    }
    let mut raw_stops = Vec::new();
    let mut any_alpha = false;
    for gs in gs_lst.element_children() {
        if gs.local_name() != "gs" {
            return Err(unsupported());
        }
        let pos: u32 = gs
            .attr_local("pos")
            .ok_or_else(unsupported)?
            .parse()
            .map_err(|_| unsupported())?;
        let mut colors = gs.element_children();
        let color = colors.next().ok_or_else(unsupported)?;
        if colors.next().is_some() {
            return Err(unsupported());
        }
        if color.local_name() != "srgbClr" {
            return Err(unsupported());
        }
        let rgb =
            parse_hex(color.attr_local("val").ok_or_else(unsupported)?).ok_or_else(unsupported)?;
        let mut alpha = 255u8;
        let mut saw_alpha = false;
        for child in color.element_children() {
            match child.local_name() {
                "alpha" => {
                    if saw_alpha {
                        return Err(unsupported());
                    }
                    saw_alpha = true;
                    let raw = child.attr_local("val").ok_or_else(unsupported)?;
                    let val = raw
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 100_000.0)
                        .ok_or_else(unsupported)?;
                    alpha = ooxml_alpha_to_u8(val.round() as u32);
                }
                _ => return Err(unsupported()),
            }
        }
        if alpha != 255 {
            any_alpha = true;
        }
        raw_stops.push((pos, rgb, alpha));
    }
    let use_close = any_alpha
        || raw_stops.len() < 2
        || raw_stops.first().is_some_and(|s| s.0 != 0)
        || raw_stops.last().is_some_and(|s| s.0 != 100_000)
        || {
            let mut ordered = raw_stops.clone();
            ordered.sort_by_key(|s| s.0);
            ordered.windows(2).any(|pair| pair[0].0 == pair[1].0)
        };
    let stops = if use_close {
        gradient::StopTable::close_enough(raw_stops).ok_or_else(unsupported)?
    } else {
        gradient::StopTable::new(raw_stops.into_iter().map(|(p, c, _)| (p, c)).collect())
            .ok_or_else(unsupported)?
    };
    Ok(LinearFrameGrad { stops, ang, path })
}

pub(super) fn read_pie_series_style(
    ser: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    allow_sector_grad: bool,
    slide: bool,
) -> Result<LineSeriesStyle, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    data_labels_hidden(ser.child_by_local("dLbls"))?;
    for name in ["trendline", "errBars"] {
        if ser.child_by_local(name).is_some() {
            return Err(unsupported());
        }
    }
    // Series explosion is applied in draw_pie_slices after the category
    // domain is known. A non-zero value is accepted here and validated
    // together with dPt explosion in read_pie_point_colors.
    if let Some(explosion) = number_val(ser, "explosion") {
        if !explosion.is_finite() || explosion < 0.0 {
            return Err(unsupported());
        }
    }
    if let Some(sp) = ser.child_by_local("spPr") {
        let _ = read_pie_sp_pr(sp, accents, dpi, allow_sector_grad, slide)?;
    }
    Ok(LineSeriesStyle {
        join: stroke::Join::Round,
        dash: None,
        cap: stroke::Cap::Round,
        color: series_color(ser, accents),
        visible: false,
        width: 0.0,
        marker: MarkerKind::None,
        marker_color: None,
        marker_hollow: false,
        marker_line: None,
        smooth: false,
    })
}

pub(super) fn pie_color_node(slot: &Element) -> Option<&Element> {
    slot.child_by_local("srgbClr")
        .or_else(|| slot.child_by_local("sysClr"))
        .or_else(|| slot.child_by_local("schemeClr"))
        .or_else(|| {
            if matches!(slot.local_name(), "srgbClr" | "sysClr" | "schemeClr") {
                Some(slot)
            } else {
                None
            }
        })
}

pub(super) fn pie_solid_fill(slot: &Element, accents: &[[u8; 3]; 6]) -> Result<SliceFill, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let color = color_of_slot(slot, accents).ok_or_else(unsupported)?;
    let Some(node) = pie_color_node(slot) else {
        return Err(unsupported());
    };
    let mut alpha = 255u8;
    let mut saw_alpha = false;
    for child in node.element_children() {
        match child.local_name() {
            "alpha" => {
                if saw_alpha {
                    return Err(unsupported());
                }
                saw_alpha = true;
                let raw = child.attr_local("val").ok_or_else(unsupported)?;
                let val = raw
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 100_000.0)
                    .ok_or_else(unsupported)?;
                alpha = ooxml_alpha_to_u8(val.round() as u32);
            }
            "alphaMod" | "alphaOff" => return Err(unsupported()),
            // `color_of_slot` 已处理不透明填充的颜色变换。饼图样本尚未验证这些变换与半透明填充的组合。
            "lumMod" | "lumOff" | "shade" | "tint"
                if saw_alpha || color_has_non_opaque_alpha(slot) =>
            {
                return Err(unsupported());
            }
            _ => {}
        }
    }
    if alpha < 255 && node.local_name() != "srgbClr" {
        return Err(unsupported());
    }
    Ok(SliceFill::solid(color, alpha))
}

pub(super) fn pie_hidden_fill_memory(ext_lst: &Element) -> bool {
    let mut count = 0;
    for ext in ext_lst.element_children() {
        if ext.local_name() != "ext" {
            return false;
        }
        count += 1;
        let uri = ext.attr_local("uri").unwrap_or("");
        if uri != PIE_HIDDEN_FILL_URI {
            return false;
        }
        let mut kids = ext.element_children();
        let Some(hidden) = kids.next() else {
            return false;
        };
        if kids.next().is_some() || hidden.local_name() != "hiddenFill" {
            return false;
        }
    }
    count == 1
}

pub(super) fn read_pie_sp_pr(
    sp: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    allow_sector_grad: bool,
    slide: bool,
) -> Result<Option<SliceFill>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut fill = None;
    let mut no_fill = false;
    for child in sp.element_children() {
        match child.local_name() {
            "solidFill" => {
                if no_fill || fill.is_some() {
                    return Err(unsupported());
                }
                fill = Some(pie_solid_fill(child, &accents)?);
            }
            "noFill" => {
                if no_fill || fill.is_some() {
                    return Err(unsupported());
                }
                no_fill = true;
                fill = Some(SliceFill::solid([0, 0, 0], 0));
            }
            "gradFill" => {
                if !allow_sector_grad || no_fill || fill.is_some() {
                    return Err(unsupported());
                }
                fill = Some(SliceFill::from_linear(read_pie_sector_linear(
                    child, slide,
                )?));
            }
            "pattFill" => {
                // Excel leftover F38 pie pattFill stays NI. Slide-only
                // official-like opaque pattern reuses the area parser.
                if !slide || !allow_sector_grad || no_fill || fill.is_some() {
                    return Err(unsupported());
                }
                fill = Some(SliceFill::from_pattern(read_official_like_area_pattern(
                    child, accents,
                )?));
            }
            "blipFill" => return Err(unsupported()),
            "ln" => {
                let line = read_solid_ln(child, accents, 0.0, dpi)?;
                if line.visible {
                    return Err(unsupported());
                }
            }
            "effectLst" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
            }
            "extLst" => {
                if !no_fill || !pie_hidden_fill_memory(child) {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(fill)
}

pub(super) fn read_pie_point_colors(
    ser: &Element,
    accents: [[u8; 3]; 6],
    n: usize,
    dpi: RenderDpi,
    allow_sector_grad: bool,
    slide: bool,
) -> Result<
    (
        Vec<Option<[u8; 3]>>,
        f64,
        Vec<f64>,
        Option<SliceFill>,
        Vec<Option<SliceFill>>,
    ),
    Error,
> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let pie_explosion = match number_val(ser, "explosion") {
        Some(v) if v.is_finite() && v >= 0.0 => v,
        None => 0.0,
        _ => return Err(unsupported()),
    };
    let series_fill = match ser.child_by_local("spPr") {
        Some(sp) => read_pie_sp_pr(sp, accents, dpi, allow_sector_grad, slide)?,
        None => None,
    };
    let mut colors = vec![None; n];
    let mut point_fills = vec![None; n];
    let mut point_explosions = vec![0.0; n];
    for dpt in ser.element_children().filter(|el| el.local_name() == "dPt") {
        let idx = number_val(dpt, "idx").ok_or_else(unsupported)?;
        if !idx.is_finite() || idx < 0.0 || idx.fract() != 0.0 {
            return Err(unsupported());
        }
        let idx = idx as usize;
        if idx >= n
            || colors[idx].is_some()
            || point_fills[idx].is_some()
            || point_explosions[idx] != 0.0
        {
            return Err(unsupported());
        }
        if let Some(explosion) = number_val(dpt, "explosion") {
            if !explosion.is_finite() || explosion < 0.0 {
                return Err(unsupported());
            }
            // Official point explosion and series explosion were not written
            // together; that combination stays NI.
            if pie_explosion != 0.0 && explosion != 0.0 {
                return Err(unsupported());
            }
            point_explosions[idx] = explosion;
        }
        if let Some(bubble) = dpt.child_by_local("bubble3D") {
            // Official exploded dPt writes bubble3D=0 on a 2D pie; treat that
            // as a no-op. Other values stay NI.
            let val = bubble
                .attr_local("val")
                .unwrap_or("1")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(unsupported)?;
            if val != 0.0 {
                return Err(unsupported());
            }
        }
        for name in ["invertIfNegative", "marker", "pictureOptions"] {
            if dpt.child_by_local(name).is_some() {
                return Err(unsupported());
            }
        }
        if let Some(sp) = dpt.child_by_local("spPr") {
            if let Some(fill) = read_pie_sp_pr(sp, accents, dpi, allow_sector_grad, slide)? {
                if fill.alpha > 0 {
                    colors[idx] = Some(fill.color);
                }
                point_fills[idx] = Some(fill);
            }
        }
    }
    Ok((
        colors,
        pie_explosion,
        point_explosions,
        series_fill,
        point_fills,
    ))
}

pub(super) fn read_area_series(
    ser: &Element,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
    allow_complex_fills: bool,
    slide: bool,
) -> Result<AreaSeriesStyle, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if flag(ser, "smooth").unwrap_or(false) {
        return Err(unsupported());
    }
    data_labels_hidden(ser.child_by_local("dLbls"))?;
    // Official-like dPt / trendline / errBars are accepted later in
    // the series constructor, not rejected here.
    if let Some(marker) = ser.child_by_local("marker") {
        let symbol = marker
            .child_by_local("symbol")
            .and_then(|el| el.attr_local("val"))
            .unwrap_or("auto");
        if symbol != "none" {
            return Err(unsupported());
        }
    }
    let mut fill = None;
    let mut fill_alpha = 255u8;
    let mut no_fill = false;
    let mut pattern = None;
    let mut linear = None;
    let mut line_visible = false;
    let mut line_width = dpi.pt_to_px_font(2.25);
    let mut line_color = None;
    let mut dash = None;
    let mut saw_fill = false;
    let mut saw_hidden_ext = false;
    if let Some(sp) = ser.child_by_local("spPr") {
        for child in sp.element_children() {
            match child.local_name() {
                "solidFill" => {
                    if saw_fill {
                        return Err(unsupported());
                    }
                    saw_fill = true;
                    let (color, alpha) =
                        read_official_like_area_solid(child, accents, allow_complex_fills)?;
                    fill = Some(color);
                    fill_alpha = alpha;
                }
                "noFill" => {
                    if !allow_complex_fills || saw_fill {
                        return Err(unsupported());
                    }
                    saw_fill = true;
                    no_fill = true;
                }
                "pattFill" => {
                    if !allow_complex_fills || saw_fill {
                        return Err(unsupported());
                    }
                    saw_fill = true;
                    pattern = Some(read_official_like_area_pattern(child, accents)?);
                    fill = Some(pattern.as_ref().unwrap().fg);
                }
                "gradFill" => {
                    // Excel leftover F33 still rejects a series gradFill.
                    if !slide || !allow_complex_fills || saw_fill {
                        return Err(unsupported());
                    }
                    saw_fill = true;
                    let grad = read_slide_area_grad(child)?;
                    fill = Some(grad.sample(0.0));
                    linear = Some(grad);
                }
                "ln" => {
                    if let Some(solid) = child.child_by_local("solidFill") {
                        if color_has_non_opaque_alpha(solid) {
                            return Err(unsupported());
                        }
                    }
                    // Official PowerPoint 16 paints an area series with an
                    // official-like a:prstDash. A slide reuses the existing
                    // dashed stroke on the area outline. Non-round caps and
                    // the explicit-pen path stay NI. Excel leftover still
                    // rejects a dashed area pen.
                    let line = if slide {
                        read_ln_ex(child, accents, line_width, dpi, false, true)?
                    } else {
                        read_solid_ln(child, accents, line_width, dpi)?
                    };
                    line_visible = line.visible;
                    line_width = line.width;
                    line_color = line.color;
                    dash = line.dash;
                }
                "effectLst" => {
                    if child.element_children().next().is_some() {
                        return Err(unsupported());
                    }
                }
                "extLst" if is_office_hidden_fill_ext(child) => {
                    saw_hidden_ext = true;
                }
                _ => return Err(unsupported()),
            }
        }
    }
    if saw_hidden_ext && !no_fill {
        return Err(unsupported());
    }
    Ok(AreaSeriesStyle {
        fill,
        fill_alpha,
        no_fill,
        pattern,
        linear,
        line_visible,
        line_width,
        line_color,
        dash,
    })
}

/// Official-like area solid fill, including straight `a:alpha` on srgb/scheme
/// colors. alphaMod/alphaOff stay NI. Close-enough compositing reuses the
/// existing OOXML thousandths-of-a-percent mapping, not a unique table.
fn read_official_like_area_solid(
    slot: &Element,
    accents: [[u8; 3]; 6],
    allow_alpha: bool,
) -> Result<([u8; 3], u8), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if color_has_non_opaque_alpha(slot) && !allow_alpha {
        return Err(unsupported());
    }
    let color = color_of_slot(slot, &accents).ok_or_else(unsupported)?;
    let Some(node) = slot
        .child_by_local("srgbClr")
        .or_else(|| slot.child_by_local("sysClr"))
        .or_else(|| slot.child_by_local("schemeClr"))
    else {
        return Ok((color, 255));
    };
    let mut alpha = 255u8;
    let mut saw_alpha = false;
    for child in node.element_children() {
        match child.local_name() {
            "alpha" => {
                if saw_alpha {
                    return Err(unsupported());
                }
                saw_alpha = true;
                let val = parse_ooxml_alpha(child.attr_local("val")).ok_or_else(unsupported)?;
                alpha = ooxml_alpha_to_u8(val);
            }
            "alphaMod" | "alphaOff" => return Err(unsupported()),
            "lumMod" | "lumOff" | "shade" | "tint" => {}
            _ => {}
        }
    }
    Ok((color, alpha))
}

fn merge_point_label_visibility(
    wrapper: PointLabelVisibility,
    series: PointLabelVisibility,
) -> PointLabelVisibility {
    let mut deleted = wrapper.deleted;
    let mut shown = wrapper.shown;
    for idx in series.deleted {
        shown.retain(|item| *item != idx);
        if !deleted.contains(&idx) {
            deleted.push(idx);
        }
    }
    for idx in series.shown {
        deleted.retain(|item| *item != idx);
        if !shown.contains(&idx) {
            shown.push(idx);
        }
    }
    deleted.sort_unstable();
    shown.sort_unstable();
    PointLabelVisibility { deleted, shown }
}

/// Slide-only official-like area series gradFill: srgb stops, optional
/// `a:lin` (omitted defaults to horizontal, same as the frame parser).
/// A path shade stays skipped. Close-enough plot-rect sampling; not a
/// unique official-matrix lock. Excel leftover F33 stays NI.
/// Slide-only official-like column/bar series fill: a:noFill, a:pattFill,
/// or a:gradFill (srgb stops; omitted a:lin uses the horizontal default).
/// Path shade and other fills are not invented; the caller keeps the
/// existing default solid. Excel leftover still ignores these fills.
/// Slide-only official-like column/bar `a:ln`: opaque srgb solid with an
/// explicit width. Fancy dash, compound, cap, or line ends are ignored
/// (no outline), not invented, and do not skip the chart. Excel leftover
/// does not paint this series outline.

/// Slide-only official-like valAx `a:ln`: opaque srgb solid with an
/// explicit width, plus a measured `a:prstDash` preset. Unknown dashes
/// stay unread (default axis, chart not skipped). Compound, cap, or
/// line ends other than the accepted solid-outline defaults are not
/// invented. Excel leftover still ignores this axis outline.
fn read_slide_axis_line(node: &Element) -> Option<FrameLine> {
    let sp = node.child_by_local("spPr")?;
    let ln = sp.child_by_local("ln")?;
    if let Some(cap) = ln.attr_local("cap") {
        if cap != "rnd" {
            return None;
        }
    }
    if let Some(cmpd) = ln.attr_local("cmpd") {
        if cmpd != "sng" {
            return None;
        }
    }
    if let Some(algn) = ln.attr_local("algn") {
        if algn != "ctr" {
            return None;
        }
    }
    let width_emu: f64 = ln
        .attr_local("w")?
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.0)?;
    let mut color = None;
    let mut dash_preset = None;
    for child in ln.element_children() {
        match child.local_name() {
            "solidFill" if color.is_none() => {
                if color_has_non_opaque_alpha(child) {
                    return None;
                }
                let node = pie_color_node(child)?;
                if node.local_name() != "srgbClr" || node.element_children().next().is_some() {
                    return None;
                }
                color = Some(color_of_slot(child, &FALLBACK_ACCENTS)?);
            }
            "prstDash" => {
                let val = child.attr_local("val").unwrap_or("solid");
                if val == "solid" {
                    continue;
                }
                // Reuse the existing ST_PresetLineDashVal table. Unknown
                // tokens stay unread so the chart is not skipped.
                stroke::DashPattern::from_preset_width(val, 1.0)?;
                dash_preset = Some(val.to_string());
            }
            "extLst" => {}
            _ => return None,
        }
    }
    Some(FrameLine {
        color: color?,
        alpha: 255,
        width_emu,
        dash_preset,
    })
}

/// 59.7：普通簇状柱数值轴主网格线的不透明实线。接受原样本的平头和圆接缝。
/// 主题色按传入的有效色板和色表求值，再按 XML 顺序对每个通道应用 `lumMod`、`lumOff`。
pub(super) fn read_slide_clustered_column_val_grid_line(
    node: &Element,
    theme: Option<&SlideChartGridTheme>,
) -> Option<FrameLine> {
    let theme = theme?;
    let sp = node.child_by_local("spPr")?;
    let ln = sp.child_by_local("ln")?;
    if let Some(cap) = ln.attr_local("cap") {
        if cap != "rnd" && cap != "flat" {
            return None;
        }
    }
    if let Some(cmpd) = ln.attr_local("cmpd") {
        if cmpd != "sng" {
            return None;
        }
    }
    if let Some(algn) = ln.attr_local("algn") {
        if algn != "ctr" {
            return None;
        }
    }
    let width_emu: f64 = ln
        .attr_local("w")?
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.0)?;
    let mut color = None;
    for child in ln.element_children() {
        match child.local_name() {
            "solidFill" if color.is_none() => {
                if color_has_non_opaque_alpha(child) {
                    return None;
                }
                color = Some(slide_grid_solid_rgb(child, theme)?);
            }
            "prstDash" => {
                let val = child.attr_local("val").unwrap_or("solid");
                if val != "solid" {
                    return None;
                }
            }
            "round" | "extLst" => {}
            _ => return None,
        }
    }
    Some(FrameLine {
        color: color?,
        alpha: 255,
        width_emu,
        dash_preset: None,
    })
}

fn slide_grid_solid_rgb(fill: &Element, theme: &SlideChartGridTheme) -> Option<[u8; 3]> {
    let node = pie_color_node(fill)?;
    match node.local_name() {
        "srgbClr" => {
            if node.element_children().next().is_some() {
                return None;
            }
            parse_hex(node.attr_local("val")?)
        }
        "schemeClr" => {
            let rgb = resolve_slide_grid_scheme_rgb(theme, node.attr_local("val")?)?;
            let mut ch = rgb.map(f64::from);
            for child in node.element_children() {
                let raw = child.attr_local("val")?;
                let num = raw.parse::<f64>().ok()?;
                let frac = num / 100_000.0;
                match child.local_name() {
                    "lumMod" => {
                        for c in &mut ch {
                            *c *= frac;
                        }
                    }
                    "lumOff" => {
                        for c in &mut ch {
                            *c += 255.0 * frac;
                        }
                    }
                    _ => return None,
                }
            }
            Some(ch.map(|c| c.round().clamp(0.0, 255.0) as u8))
        }
        _ => None,
    }
}

fn read_slide_official_like_bar_outline(sp: &Element, accents: [[u8; 3]; 6]) -> Option<FrameLine> {
    let ln = sp.child_by_local("ln")?;
    if let Some(cap) = ln.attr_local("cap") {
        if cap != "rnd" {
            return None;
        }
    }
    if let Some(cmpd) = ln.attr_local("cmpd") {
        if cmpd != "sng" {
            return None;
        }
    }
    if let Some(algn) = ln.attr_local("algn") {
        if algn != "ctr" {
            return None;
        }
    }
    let width_emu: f64 = ln
        .attr_local("w")?
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.0)?;
    let mut color = None;
    for child in ln.element_children() {
        match child.local_name() {
            "solidFill" if color.is_none() => {
                if color_has_non_opaque_alpha(child) {
                    return None;
                }
                let node = pie_color_node(child)?;
                if node.local_name() != "srgbClr" || node.element_children().next().is_some() {
                    return None;
                }
                color = Some(color_of_slot(child, &accents)?);
            }
            "prstDash" => {
                let val = child.attr_local("val").unwrap_or("solid");
                if val != "solid" {
                    return None;
                }
            }
            "extLst" => {}
            _ => return None,
        }
    }
    Some(FrameLine {
        color: color?,
        alpha: 255,
        width_emu,
        dash_preset: None,
    })
}

fn read_slide_col_bar_complex_fill(sp: &Element, accents: [[u8; 3]; 6]) -> Option<SlideColBarFill> {
    let mut fill = None;
    for child in sp.element_children() {
        match child.local_name() {
            "noFill" if fill.is_none() && official_like_empty_chart_decor(child) => {
                fill = Some(SlideColBarFill::NoFill);
            }
            "pattFill" if fill.is_none() => {
                fill = Some(SlideColBarFill::Pattern(
                    read_official_like_area_pattern(child, accents).ok()?,
                ));
            }
            "gradFill" if fill.is_none() => {
                fill = Some(SlideColBarFill::Linear(
                    read_slide_area_grad_ex(child, true).ok()?,
                ));
            }
            "solidFill" if fill.is_none() => {
                if color_has_non_opaque_alpha(child) {
                    return None;
                }
                fill = Some(SlideColBarFill::Solid(color_of_slot(child, &accents)?));
            }
            "ln" | "effectLst" | "extLst" => {}
            _ => return None,
        }
    }
    fill
}

/// Official PowerPoint typo of a column/bar or pie series path shade
/// with fillToRect l=t=r=b=50000: path=circle is distinct from omitted-
/// path linear; path=rect is typo-identical to path=shape. Other
/// fillToRect values and a path+lin combination are not invented. Area
/// series path shade is still unmeasured and stays rejected.
fn read_measured_center_path_shade(path: &Element) -> Result<PathShade, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let kind = match path.attr_local("path").unwrap_or("") {
        "circle" => PathShade::Circle,
        "rect" => PathShade::Rect,
        "shape" => PathShade::Shape,
        _ => return Err(unsupported()),
    };
    let mut fill_to = None;
    for child in path.element_children() {
        if child.local_name() == "fillToRect" && fill_to.is_none() {
            fill_to = Some(child);
        } else {
            return Err(unsupported());
        }
    }
    let fill_to = fill_to.ok_or_else(unsupported)?;
    let attr = |name: &str| fill_to.attr_local(name).unwrap_or("0");
    if !matches!(
        (attr("l"), attr("t"), attr("r"), attr("b")),
        ("50000", "50000", "50000", "50000")
    ) {
        return Err(unsupported());
    }
    Ok(kind)
}

fn read_slide_area_grad(grad: &Element) -> Result<LinearFrameGrad, Error> {
    read_slide_area_grad_ex(grad, false)
}

fn read_slide_area_grad_ex(grad: &Element, allow_path: bool) -> Result<LinearFrameGrad, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let flip = grad.attr_local("flip").unwrap_or("none");
    if flip != "none" {
        return Err(unsupported());
    }
    let rot = grad.attr_local("rotWithShape").unwrap_or("1");
    if rot != "1" {
        return Err(unsupported());
    }
    let mut gs_lst = None;
    let mut lin = None;
    let mut path = None;
    for child in grad.element_children() {
        match child.local_name() {
            "gsLst" if gs_lst.is_none() => gs_lst = Some(child),
            "lin" if lin.is_none() => lin = Some(child),
            "path" if allow_path && path.is_none() => {
                path = Some(read_measured_center_path_shade(child)?);
            }
            "tileRect" => {}
            _ => return Err(unsupported()),
        }
    }
    if path.is_some() && lin.is_some() {
        return Err(unsupported());
    }
    let gs_lst = gs_lst.ok_or_else(unsupported)?;
    let mut ang = LINEAR_ANG_HORIZONTAL;
    if let Some(lin) = lin {
        if let Some(raw) = lin.attr_local("ang") {
            ang = raw.parse().map_err(|_| unsupported())?;
        }
    }
    let mut raw_stops = Vec::new();
    let mut any_alpha = false;
    for gs in gs_lst.element_children() {
        if gs.local_name() != "gs" {
            return Err(unsupported());
        }
        let pos: u32 = gs
            .attr_local("pos")
            .ok_or_else(unsupported)?
            .parse()
            .map_err(|_| unsupported())?;
        let mut colors = gs.element_children();
        let color = colors.next().ok_or_else(unsupported)?;
        if colors.next().is_some() {
            return Err(unsupported());
        }
        if color.local_name() != "srgbClr" {
            return Err(unsupported());
        }
        let rgb =
            parse_hex(color.attr_local("val").ok_or_else(unsupported)?).ok_or_else(unsupported)?;
        let mut alpha = 255u8;
        let mut saw_alpha = false;
        for child in color.element_children() {
            match child.local_name() {
                "alpha" => {
                    if saw_alpha {
                        return Err(unsupported());
                    }
                    saw_alpha = true;
                    let raw = child.attr_local("val").ok_or_else(unsupported)?;
                    let val = raw
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 100_000.0)
                        .ok_or_else(unsupported)?;
                    alpha = ooxml_alpha_to_u8(val.round() as u32);
                }
                _ => return Err(unsupported()),
            }
        }
        if alpha != 255 {
            any_alpha = true;
        }
        raw_stops.push((pos, rgb, alpha));
    }
    let use_close = any_alpha
        || raw_stops.len() < 2
        || raw_stops.first().is_some_and(|s| s.0 != 0)
        || raw_stops.last().is_some_and(|s| s.0 != 100_000)
        || {
            let mut ordered = raw_stops.clone();
            ordered.sort_by_key(|s| s.0);
            ordered.windows(2).any(|pair| pair[0].0 == pair[1].0)
        };
    let stops = if use_close {
        gradient::StopTable::close_enough(raw_stops).ok_or_else(unsupported)?
    } else {
        gradient::StopTable::new(raw_stops.into_iter().map(|(p, c, _)| (p, c)).collect())
            .ok_or_else(unsupported)?
    };
    Ok(LinearFrameGrad { stops, ang, path })
}

fn read_official_like_area_pattern(
    patt: &Element,
    accents: [[u8; 3]; 6],
) -> Result<super::pattern::PatternFill, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let prst =
        super::pattern::PatternPreset::parse(patt.attr_local("prst").ok_or_else(unsupported)?)
            .ok_or_else(unsupported)?;
    let mut fg = None;
    let mut bg = None;
    for child in patt.element_children() {
        match child.local_name() {
            "fgClr" if fg.is_none() => {
                if color_has_non_opaque_alpha(child) {
                    return Err(unsupported());
                }
                fg = Some(color_of_slot(child, &accents).ok_or_else(unsupported)?);
            }
            "bgClr" if bg.is_none() => {
                if color_has_non_opaque_alpha(child) {
                    return Err(unsupported());
                }
                bg = Some(color_of_slot(child, &accents).ok_or_else(unsupported)?);
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(super::pattern::PatternFill {
        prst,
        fg: fg.ok_or_else(unsupported)?,
        bg: bg.ok_or_else(unsupported)?,
    })
}

pub(super) fn cache_numbers(parent: Option<&Element>) -> Vec<Option<f64>> {
    let Some(parent) = parent else {
        return Vec::new();
    };
    let Some(cache) = find_deep(parent, "numCache").or_else(|| find_deep(parent, "numLit")) else {
        return Vec::new();
    };
    points_to_values(&read_pts(cache), parse_chart_number)
}

/// Excel 气泡的 xVal 若是 strRef/strLit，且含非空非数字文字，则整组用一基位置。
/// 数值缓存（含缺口）返回 None，让调用方继续用数字。
fn bubble_category_positions(
    parent: Option<&Element>,
    value_len: usize,
) -> Option<Vec<Option<f64>>> {
    let parent = parent?;
    let cache = parent
        .child_by_local("strRef")
        .and_then(|reference| reference.child_by_local("strCache"))
        .or_else(|| parent.child_by_local("strLit"))?;
    let pts = read_pts(cache);
    if !pts.iter().any(|(idx, text)| {
        let text = text.trim();
        *idx < value_len && !text.is_empty() && parse_chart_number(text).is_none()
    }) {
        return None;
    }
    let mut out = vec![None; value_len];
    for (idx, _) in pts {
        if let Some(value) = out.get_mut(idx) {
            *value = Some(idx as f64 + 1.0);
        }
    }
    Some(out)
}

/// Parse numeric text from a strCache/strLit (or numCache) as numbers.
/// Non-numeric cells (headers like "X") stay None.
pub(super) fn cache_numeric_strings(parent: Option<&Element>) -> Vec<Option<f64>> {
    let Some(parent) = parent else {
        return Vec::new();
    };
    let Some(cache) = find_cache(parent) else {
        return Vec::new();
    };
    points_to_values(&read_pts(cache), |text| {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        parse_chart_number(text).or_else(|| text.parse::<f64>().ok().filter(|n| n.is_finite()))
    })
}

pub(super) fn cache_labels(parent: Option<&Element>) -> Vec<String> {
    let Some(parent) = parent else {
        return Vec::new();
    };
    let Some(cache) = find_cache(parent) else {
        return Vec::new();
    };
    cache_labels_of(cache)
}

pub(super) fn cache_labels_of(cache: &Element) -> Vec<String> {
    points_to_values(&read_pts(cache), |text| Some(text.to_string()))
        .into_iter()
        .map(|item| item.unwrap_or_default())
        .collect()
}

pub(super) fn find_cache(el: &Element) -> Option<&Element> {
    find_deep(el, "strCache")
        .or_else(|| find_deep(el, "numCache"))
        .or_else(|| find_deep(el, "strLit"))
        .or_else(|| find_deep(el, "numLit"))
}

pub(super) fn read_pts(cache: &Element) -> Vec<(usize, String)> {
    let mut pts = Vec::new();
    for pt in cache.element_children() {
        if pt.local_name() != "pt" {
            continue;
        }
        let Some(idx) = pt.attr_local("idx").and_then(|s| s.parse().ok()) else {
            continue;
        };
        let text = pt
            .child_by_local("v")
            .map(|el| el.text_content())
            .unwrap_or_default();
        pts.push((idx, text));
    }
    pts
}

pub(super) fn points_to_values<T>(
    pts: &[(usize, String)],
    map: impl Fn(&str) -> Option<T>,
) -> Vec<Option<T>> {
    let len = pts.iter().map(|(idx, _)| *idx + 1).max().unwrap_or(0);
    let mut out = Vec::new();
    out.resize_with(len, || None);
    for (idx, text) in pts {
        if let Some(value) = map(text.trim()) {
            out[*idx] = Some(value);
        }
    }
    out
}

/// Use the renderer that will actually draw the label. On Windows chart text
/// is GDI; fontdue's fallback line leading is not its line box and would shift
/// outside-end labels upward, even when the visible glyph itself is correct.
pub(super) fn value_label_height(
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
) -> f64 {
    gdi.map_or_else(|| text_height(font, px), |face| face.em_box())
}

/// Locked General integers are unchanged (no scientific notation or locale
/// separators). Finite non-integers use a close-enough General decimal: 10
/// fraction digits with trailing zeros trimmed, so official 9.1999… becomes
/// "9.2". This is not a unique official precision lock. Non-finite values
/// and magnitudes >= 1e11 still stay unsupported.
pub(super) fn value_label_text(value: f64) -> Option<String> {
    if !value.is_finite() || value.abs() >= 100_000_000_000.0 {
        return None;
    }
    if value.fract() == 0.0 {
        return Some(if value == 0.0 {
            "0".to_owned()
        } else {
            format!("{value:.0}")
        });
    }
    let mut text = format!("{value:.10}");
    if let Some(dot) = text.find('.') {
        while text.ends_with('0') && text.len() > dot + 1 {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    Some(text)
}

/// Slide-only close-enough dLbl numFmt. Official PowerPoint 16
/// formatCode=0.00 keeps two fraction digits and formatCode=0.0 keeps
/// one, including trailing zeros. This is not a unique official
/// format-engine lock. Other codes stay NI.
pub(super) fn value_label_text_formatted(value: f64, format: LabelNumFormat) -> Option<String> {
    match format {
        LabelNumFormat::General => value_label_text(value),
        LabelNumFormat::FixedOne => {
            if !value.is_finite() || value.abs() >= 100_000_000_000.0 {
                None
            } else {
                Some(format!("{value:.1}"))
            }
        }
        LabelNumFormat::FixedTwo => {
            if !value.is_finite() || value.abs() >= 100_000_000_000.0 {
                None
            } else {
                Some(format!("{value:.2}"))
            }
        }
        LabelNumFormat::FixedThree => {
            if !value.is_finite() || value.abs() >= 100_000_000_000.0 {
                None
            } else {
                Some(format!("{value:.3}"))
            }
        }
    }
}

/// Slide-only close-enough label text. Official pie percent uses half-up
/// rounding of value/sum (4/9 -> 45%). Category + percent is "A, 22%".
/// This is not a unique official format lock.
pub(super) fn point_label_text(
    chart: &ColumnChart,
    ser: &Series,
    index: usize,
    value: f64,
    percent_sum: Option<f64>,
) -> Option<String> {
    ser.value_label?;
    let mut parts: Vec<String> = Vec::new();
    if ser.label_show_ser && !ser.name.is_empty() {
        parts.push(ser.name.clone());
    }
    if ser.label_show_cat {
        if let Some(cat) = chart.categories.get(index) {
            if !cat.is_empty() {
                parts.push(cat.clone());
            }
        }
    }
    if ser.label_show_val {
        if let Some(text) = value_label_text_formatted(value, ser.label_num_format) {
            parts.push(text);
        }
    }
    if ser.label_show_percent {
        if let Some(sum) = percent_sum.filter(|sum| *sum > 0.0 && value.is_finite()) {
            let pct = (value.abs() / sum * 100.0).round();
            if pct.is_finite() {
                parts.push(format!("{pct:.0}%"));
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

/// Series-level point visibility is a general rule, not a unique pixel lock.
/// `delete=true` or `showVal=false` hides that label; `delete=false` or
/// `showVal=true` keeps it. Known Excel editing identity extensions stay
/// inert; unknown extensions, conflicting flags, and visible position/style
/// or custom text remain NI.
#[derive(Debug)]
pub(super) struct PointLabelVisibility {
    pub deleted: Vec<usize>,
    pub shown: Vec<usize>,
}

fn parse_onoff_attr(e: &Element) -> Option<bool> {
    match e.attr_local("val") {
        None | Some("1") | Some("true") => Some(true),
        Some("0") | Some("false") | Some("off") => Some(false),
        _ => None,
    }
}

pub(super) fn read_deleted_label_points(
    labels: Option<&Element>,
    len: usize,
) -> Result<PointLabelVisibility, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let empty = || PointLabelVisibility {
        deleted: Vec::new(),
        shown: Vec::new(),
    };
    let Some(labels) = labels else {
        return Ok(empty());
    };
    let scalar = |e: &Element| {
        e.element_children().next().is_none()
            && e.attrs
                .iter()
                .filter(|(k, _)| !k.starts_with("xmlns"))
                .all(|(k, _)| k == "val")
            && e.attrs.iter().filter(|(k, _)| k == "val").count() <= 1
    };
    let mut deleted = Vec::new();
    let mut shown = Vec::new();
    for point in labels
        .element_children()
        .filter(|e| e.local_name() == "dLbl")
    {
        if point.attrs.iter().any(|(k, _)| !k.starts_with("xmlns")) {
            return Err(unsupported());
        }
        let mut idx = None;
        let mut delete = None;
        let mut show_val = None;
        let mut ext_seen = false;
        for child in point.element_children() {
            match child.local_name() {
                "idx" if idx.is_none() && scalar(child) => {
                    let raw = child.attr_local("val").ok_or_else(unsupported)?;
                    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(unsupported());
                    }
                    idx = Some(raw.parse::<usize>().map_err(|_| unsupported())?);
                }
                "delete" if delete.is_none() && scalar(child) => {
                    delete = Some(parse_onoff_attr(child).ok_or_else(unsupported)?);
                }
                "showVal" if show_val.is_none() && scalar(child) => {
                    show_val = Some(parse_onoff_attr(child).ok_or_else(unsupported)?);
                }
                "extLst" if !ext_seen => {
                    ext_seen = true;
                    for ext in child.element_children() {
                        if ext.local_name() != "ext" {
                            return Err(unsupported());
                        }
                        let mut settings = ext.element_children();
                        let inert = match ext.attr_local("uri") {
                            Some("{CE6537A1-D6FC-4f65-9D91-7224C49458BB}") => {
                                settings.next().is_none()
                            }
                            Some("{C3380CC4-5D6E-409C-BE32-E72D297353CC}") => {
                                settings.next().is_some_and(|e| {
                                    e.local_name() == "uniqueId"
                                        && scalar(e)
                                        && e.attr_local("val").is_some()
                                }) && settings.next().is_none()
                            }
                            _ => false,
                        };
                        if !inert {
                            return Err(unsupported());
                        }
                    }
                }
                _ => return Err(unsupported()),
            }
        }
        let idx = idx.ok_or_else(unsupported)?;
        if idx >= len {
            return Err(unsupported());
        }
        let hide = match (delete, show_val) {
            (Some(true), None | Some(false)) => true,
            (Some(false), None | Some(true)) => false,
            (None, Some(false)) => true,
            (None, Some(true)) => false,
            (None, None) | (Some(true), Some(true)) | (Some(false), Some(false)) => {
                return Err(unsupported());
            }
        };
        if hide {
            deleted.push(idx);
        } else {
            shown.push(idx);
        }
    }
    // Keep input-sized work O(n log n), including duplicate validation and
    // point lookup during painting; do not add a quadratic resource path.
    deleted.sort_unstable();
    shown.sort_unstable();
    if deleted.windows(2).any(|pair| pair[0] == pair[1])
        || shown.windows(2).any(|pair| pair[0] == pair[1])
    {
        return Err(unsupported());
    }
    Ok(PointLabelVisibility { deleted, shown })
}

/// Only these non-bubble chart kinds reach this parser. Excel writes
/// showBubbleSize=1 on ordinary line/column wrappers; it has no visible meaning
/// there. Real label flags, custom formatting and visible point overrides remain guarded.
pub(super) fn read_value_label(
    wrapper: &Element,
    ser: &Element,
    kind: PlotKind,
) -> Result<Option<ValueLabel>, Error> {
    Ok(read_value_label_spec(wrapper, ser, kind, false)?.map(|spec| spec.position))
}

pub(super) fn read_value_label_spec(
    wrapper: &Element,
    ser: &Element,
    kind: PlotKind,
    slide: bool,
) -> Result<Option<ValueLabelSpec>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let mut visible = false;
    let mut show_val = false;
    let mut show_cat = false;
    let mut show_percent = false;
    let mut show_ser = false;
    let mut show_legend_key = false;
    let mut show_bubble_size = false;
    let mut num_format = LabelNumFormat::General;
    let mut position = if matches!(kind, PlotKind::StandardLine | PlotKind::Scatter { .. }) {
        "r"
    } else if matches!(kind, PlotKind::StandardArea | PlotKind::Pie) {
        "ctr"
    } else {
        "outEnd"
    };
    let configs: Vec<_> = [
        (false, wrapper.child_by_local("dLbls")),
        (true, ser.child_by_local("dLbls")),
    ]
    .into_iter()
    .filter_map(|(series_level, labels)| labels.map(|labels| (series_level, labels)))
    .collect();
    // Excel treats a show* flag omitted from a present c:dLbls as on (COM
    // DataLabels on pie / of-pie / column variants with only showVal written
    // report ShowSeriesName, ShowCategoryName, ShowPercentage, ShowLegendKey
    // all true, and Chart.Export paints them). Applied to the pie family here.
    // Excel bubble: the same rule (official bubble with showBubbleSize
    // omitted and the other flags 0 paints the sizes).
    let bubble = wrapper.local_name() == "bubbleChart" && !slide;
    let omitted = (matches!(kind, PlotKind::Pie) || bubble).then_some(true);
    let flag = |labels: &Element, name: &str| -> Option<bool> {
        let v = flag(labels, name);
        if v.is_none()
            && omitted.is_some()
            && matches!(
                name,
                "showLegendKey" | "showVal" | "showCatName" | "showSerName" | "showPercent"
            )
            || (bubble && omitted.is_some() && v.is_none() && name == "showBubbleSize")
        {
            return omitted;
        }
        v
    };
    for (series_level, labels) in &configs {
        if flag(labels, "delete").unwrap_or(false) {
            visible = false;
            continue;
        }
        if labels.element_children().any(|e| e.local_name() == "dLbl") {
            // Excel leftover still rejects a wrapper-level dLbl. A slide
            // may paint official-like per-point showVal from either level.
            if !series_level && !slide {
                return Err(unsupported());
            }
            // Shape is checked here even for this parser's direct callers;
            // read_chart additionally checks indices against real values.
            if slide && wrapper.local_name() == "pieChart" {
                // 只有普通饼图接受单标签布局。圆环仍走原来的删点门限。
                read_slide_pie_point_labels(labels, usize::MAX, true, false, false, false, false)?;
            } else {
                read_deleted_label_points(Some(labels), usize::MAX)?;
            }
        }
        if let Some(v) = flag(labels, "showSerName") {
            if v && !slide && !matches!(kind, PlotKind::Pie) {
                return Err(unsupported());
            }
            show_ser = v;
        }
        if let Some(v) = flag(labels, "showLegendKey") {
            if v && !slide && !matches!(kind, PlotKind::Pie) {
                return Err(unsupported());
            }
            show_legend_key = v;
        }
        if let Some(v) = flag(labels, "showCatName") {
            // Item 7: Excel pie/doughnut/of-pie may show category names too.
            if v && !slide && !matches!(kind, PlotKind::Pie) {
                return Err(unsupported());
            }
            show_cat = v;
        }
        if let Some(v) = flag(labels, "showPercent") {
            // Item 7: Excel pie family may show percent (was slide+Pie only).
            if v && !matches!(kind, PlotKind::Pie) {
                return Err(unsupported());
            }
            show_percent = v;
        }
        // showLeaderLines is not a content flag: official F24 pie3D and F25
        // radar/stock write it on hidden dLbls. Reject only when labels are
        // visible (leader geometry is not locked).
        if let Some(v) = flag(labels, "showVal") {
            show_val = v;
        }
        if let Some(v) = flag(labels, "showBubbleSize") {
            // Official typo: showBubbleSize alone is a no-op and does not
            // make labels visible. Combined with showVal it appends size.
            show_bubble_size = v;
        }
        visible = show_val
            || show_cat
            || show_percent
            || show_ser
            || show_legend_key
            || (bubble && show_bubble_size);
        if let Some(p) = labels
            .child_by_local("dLblPos")
            .and_then(|e| e.attr_local("val"))
        {
            position = p;
        }
    }
    if !visible {
        return Ok(None);
    }
    // showLeaderLines is often written on official packages. Default pie or
    // doughnut leaders are inert. Leader geometry is not locked — paint labels
    // and do not invent leader paths (Excel + slides, item 7).
    if !matches!(kind, PlotKind::Pie)
        && !slide
        && configs
            .iter()
            .any(|(_, labels)| flag(labels, "showLeaderLines").unwrap_or(false))
    {
        return Err(unsupported());
    }
    for (_, labels) in configs {
        // Hidden label styling cannot affect output. Visible custom styling is
        // not approximated by the default font/background.

        for child in labels.element_children() {
            match child.local_name() {
                "spPr" => {
                    for style in child.element_children() {
                        match style.local_name() {
                            "noFill" => {}
                            "ln" if style
                                .element_children()
                                .all(|e| e.local_name() == "noFill") => {}
                            "effectLst" if style.element_children().next().is_none() => {}
                            _ => return Err(unsupported()),
                        }
                    }
                }
                "numFmt" => {
                    let code = child.attr_local("formatCode").unwrap_or("General");
                    if code == "General" {
                    } else if slide && code == "0.00" {
                        // Official PowerPoint 16 paints clustered and stacked
                        // column showVal labels with formatCode=0.00 as two
                        // fixed decimals. Other codes stay unsupported.
                        num_format = LabelNumFormat::FixedTwo;
                    } else if slide && code == "0.0" {
                        // Official PowerPoint 16 paints clustered and stacked
                        // column showVal labels with formatCode=0.0 as one
                        // fixed decimal. Other codes stay unsupported.
                        num_format = LabelNumFormat::FixedOne;
                    } else if slide && code == "0.000" {
                        // Official PowerPoint 16 paints clustered-column
                        // showVal labels with formatCode=0.000 as three
                        // fixed decimals. A third locked literal, not a
                        // general format engine. Other codes stay unsupported.
                        num_format = LabelNumFormat::FixedThree;
                    } else {
                        return Err(unsupported());
                    }
                }
                "txPr" | "layout" => return Err(unsupported()),
                "extLst" => {
                    for ext in child.element_children() {
                        for setting in ext.element_children() {
                            if setting.local_name() != "showLeaderLines"
                                || !matches!(setting.attr_local("val"), Some("0" | "false"))
                            {
                                return Err(unsupported());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(cache) = ser
        .child_by_local("val")
        .and_then(|v| find_deep(v, "numCache").or_else(|| find_deep(v, "numLit")))
    {
        if cache
            .child_by_local("formatCode")
            .is_some_and(|e| e.text_content() != "General")
        {
            return Err(unsupported());
        }
    }
    let position = match (kind, position) {
        (PlotKind::ClusteredColumn | PlotKind::ClusteredBar, "outEnd") => ValueLabel::OutsideEnd,
        (PlotKind::ClusteredColumn | PlotKind::ClusteredBar, "inEnd") => ValueLabel::InsideEnd,
        (PlotKind::ClusteredColumn | PlotKind::ClusteredBar, "inBase") if slide => {
            ValueLabel::InsideBase
        }
        (PlotKind::ClusteredColumn | PlotKind::ClusteredBar, "ctr") if slide => ValueLabel::Center,
        (PlotKind::StandardLine, "r") => ValueLabel::Right,
        (PlotKind::StandardLine, "t") if slide => ValueLabel::Top,
        (PlotKind::StandardLine, "l") if slide => ValueLabel::Left,
        (PlotKind::StandardLine, "b") if slide => ValueLabel::Bottom,
        (PlotKind::StandardLine, "ctr") if slide => ValueLabel::Center,
        (PlotKind::Scatter { .. }, "t") if slide => ValueLabel::Top,
        (PlotKind::Scatter { .. }, "l") if slide => ValueLabel::Left,
        (PlotKind::Scatter { .. }, "b") if slide => ValueLabel::Bottom,
        (PlotKind::Scatter { .. }, "ctr") if slide => ValueLabel::Center,
        (PlotKind::StandardArea, "ctr" | "t" | "outEnd") => ValueLabel::Center,
        (PlotKind::Pie, "outEnd") if slide => ValueLabel::PieOutEnd,
        (PlotKind::Pie, "ctr" | "inEnd" | "bestFit" | "outEnd") => ValueLabel::Center,
        (PlotKind::Scatter { .. }, "r") => ValueLabel::Right,
        _ => return Err(unsupported()),
    };
    Ok(Some(ValueLabelSpec {
        position,
        show_val,
        show_cat,
        show_percent,
        show_ser,
        show_legend_key,
        show_bubble_size,
        num_format,
    }))
}

/// Excel16 public probes show #N/A is not a zero point and the line connects
/// across it (including zero/span); an actual blank follows dispBlanksAs.
/// Other explicit non-numeric errors remain distinguishable and are not silently
/// treated as blanks when opting into the newly supported zero/span modes.
pub(super) fn series_error_points(
    parent: Option<&Element>,
    sheet: &str,
    cells: Option<&super::super::sparkline::CellCache>,
    len: usize,
) -> (Vec<bool>, Vec<bool>) {
    let mut errors = vec![false; len];
    let mut unavailable = vec![false; len];
    let cache = parent
        .and_then(|p| find_deep(p, "numCache").or_else(|| find_deep(p, "numLit")))
        .filter(|_| !cache_numbers(parent).is_empty());
    if let Some(cache) = cache {
        for (idx, text) in read_pts(cache) {
            if let Some(error) = errors.get_mut(idx) {
                *error = parse_chart_number(text.trim()).is_none();
                unavailable[idx] = text.trim() == "#N/A";
            }
        }
    } else if let Some(values) = cells.and_then(|cells| {
        formula_text(parent).and_then(|f| super::super::sparkline::range_values(&f, sheet, cells))
    }) {
        for (idx, value) in values.into_iter().take(len).enumerate() {
            unavailable[idx] = value.as_str() == Some("#N/A");
            errors[idx] = !value.is_null() && json_number(value).is_none();
        }
    }
    (errors, unavailable)
}

/// 幻灯片普通饼图的单标签布局。Excel 仍走 `read_deleted_label_points`。
fn read_slide_pie_point_labels(
    labels: &Element,
    len: usize,
    series_val: bool,
    series_cat: bool,
    series_percent: bool,
    series_ser: bool,
    series_key: bool,
) -> Result<Vec<SlidePiePointLabel>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let scalar = |e: &Element| {
        e.element_children().next().is_none()
            && e.attrs
                .iter()
                .filter(|(k, _)| !k.starts_with("xmlns"))
                .all(|(k, _)| k == "val")
            && e.attrs.iter().filter(|(k, _)| k == "val").count() <= 1
    };
    let mut points = Vec::new();
    for point in labels
        .element_children()
        .filter(|e| e.local_name() == "dLbl")
    {
        if point.attrs.iter().any(|(k, _)| !k.starts_with("xmlns")) {
            return Err(unsupported());
        }
        let mut idx = None;
        let mut x = None;
        let mut y = None;
        let mut saw_layout = false;
        let mut show_val = None;
        let mut show_cat = None;
        let mut show_percent = None;
        let mut show_ser = None;
        let mut show_key = None;
        let mut ext_seen = false;
        for child in point.element_children() {
            match child.local_name() {
                "idx" if idx.is_none() && scalar(child) => {
                    let raw = child.attr_local("val").ok_or_else(unsupported)?;
                    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(unsupported());
                    }
                    idx = Some(raw.parse::<usize>().map_err(|_| unsupported())?);
                }
                "layout" if !saw_layout => {
                    saw_layout = true;
                    let manual = child
                        .child_by_local("manualLayout")
                        .ok_or_else(unsupported)?;
                    if child
                        .element_children()
                        .any(|e| e.local_name() != "manualLayout")
                    {
                        return Err(unsupported());
                    }
                    for item in manual.element_children() {
                        match item.local_name() {
                            "x" if x.is_none() && scalar(item) => {
                                x = Some(
                                    item.attr_local("val")
                                        .ok_or_else(unsupported)?
                                        .parse::<f64>()
                                        .ok()
                                        .filter(|v| v.is_finite())
                                        .ok_or_else(unsupported)?,
                                );
                            }
                            "y" if y.is_none() && scalar(item) => {
                                y = Some(
                                    item.attr_local("val")
                                        .ok_or_else(unsupported)?
                                        .parse::<f64>()
                                        .ok()
                                        .filter(|v| v.is_finite())
                                        .ok_or_else(unsupported)?,
                                );
                            }
                            "xMode" | "yMode"
                                if scalar(item)
                                    && matches!(item.attr_local("val"), Some("factor") | None) => {}
                            _ => return Err(unsupported()),
                        }
                    }
                }
                "dLblPos"
                    if scalar(child)
                        && matches!(child.attr_local("val"), Some("bestFit" | "outEnd")) => {}
                "showVal" if show_val.is_none() && scalar(child) => {
                    show_val = Some(parse_onoff_attr(child).ok_or_else(unsupported)?);
                }
                "showCatName" if show_cat.is_none() && scalar(child) => {
                    show_cat = Some(parse_onoff_attr(child).ok_or_else(unsupported)?);
                }
                "showPercent" if show_percent.is_none() && scalar(child) => {
                    show_percent = Some(parse_onoff_attr(child).ok_or_else(unsupported)?);
                }
                "showSerName" if show_ser.is_none() && scalar(child) => {
                    show_ser = Some(parse_onoff_attr(child).ok_or_else(unsupported)?);
                }
                "showLegendKey" if show_key.is_none() && scalar(child) => {
                    show_key = Some(parse_onoff_attr(child).ok_or_else(unsupported)?);
                }
                "showBubbleSize" if scalar(child) => {
                    parse_onoff_attr(child).ok_or_else(unsupported)?;
                }
                "extLst" if !ext_seen => {
                    ext_seen = true;
                    for ext in child.element_children() {
                        if ext.local_name() != "ext" {
                            return Err(unsupported());
                        }
                        let mut settings = ext.element_children();
                        let inert = match ext.attr_local("uri") {
                            Some("{CE6537A1-D6FC-4f65-9D91-7224C49458BB}") => {
                                settings.next().is_none()
                            }
                            Some("{C3380CC4-5D6E-409C-BE32-E72D297353CC}") => {
                                settings.next().is_some_and(|e| {
                                    e.local_name() == "uniqueId"
                                        && scalar(e)
                                        && e.attr_local("val").is_some()
                                }) && settings.next().is_none()
                            }
                            _ => false,
                        };
                        if !inert {
                            return Err(unsupported());
                        }
                    }
                }
                _ => return Err(unsupported()),
            }
        }
        let idx = idx.ok_or_else(unsupported)?;
        if !saw_layout || idx >= len {
            return Err(unsupported());
        }
        let omitted = show_val.is_none()
            && show_cat.is_none()
            && show_percent.is_none()
            && show_ser.is_none()
            && show_key.is_none();
        points.push(SlidePiePointLabel {
            index: idx,
            x: x.unwrap_or(0.0),
            y: y.unwrap_or(0.0),
            show_val: if omitted {
                true
            } else {
                show_val.unwrap_or(series_val)
            },
            show_cat: if omitted {
                true
            } else {
                show_cat.unwrap_or(series_cat)
            },
            show_percent: if omitted {
                true
            } else {
                show_percent.unwrap_or(series_percent)
            },
            show_ser: if omitted {
                true
            } else {
                show_ser.unwrap_or(series_ser)
            },
            show_legend_key: if omitted {
                true
            } else {
                show_key.unwrap_or(series_key)
            },
        });
    }
    points.sort_by_key(|point| point.index);
    if points.windows(2).any(|pair| pair[0].index == pair[1].index) {
        return Err(unsupported());
    }
    Ok(points)
}

pub(super) fn data_labels_hidden(dlbls: Option<&Element>) -> Result<(), Error> {
    let Some(dlbls) = dlbls else {
        return Ok(());
    };
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if dlbls
        .element_children()
        .any(|child| child.local_name() == "dLbl")
    {
        return Err(unsupported());
    }
    // Official Excel 16 pie3D writes showLeaderLines=1 with every content
    // flag off. With no visible labels there is nothing to lead, so the
    // flag is inert and must not block Chart.Export. Visible label content
    // (showVal / showCatName / …) still stays NI here.
    for name in [
        "showLegendKey",
        "showVal",
        "showCatName",
        "showSerName",
        "showPercent",
    ] {
        if flag(dlbls, name).unwrap_or(false) {
            return Err(unsupported());
        }
    }
    Ok(())
}

pub(super) fn flag(el: &Element, name: &str) -> Option<bool> {
    let child = el.child_by_local(name)?;
    Some(!matches!(
        child.attr_local("val"),
        Some("0" | "false" | "off")
    ))
}

pub(super) fn number_val(el: &Element, name: &str) -> Option<f64> {
    el.child_by_local(name)?.attr_local("val")?.parse().ok()
}

pub(super) fn find_deep<'a>(el: &'a Element, name: &str) -> Option<&'a Element> {
    if el.local_name() == name {
        return Some(el);
    }
    for child in el.element_children() {
        if let Some(found) = find_deep(child, name) {
            return Some(found);
        }
    }
    None
}

pub(super) fn join_text(el: &Element) -> String {
    let mut text = String::new();
    if el.local_name() == "t" {
        text.push_str(&el.text_content());
    }
    for child in el.element_children() {
        text.push_str(&join_text(child));
    }
    text
}
