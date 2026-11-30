//! Slide-only close-enough ChartEx funnel. Other layouts stay skipped.
//! Residuals stay under review and are not auto-marked pass.

use fontdue::Font;

use crate::error::{Error, ErrorKind};
use crate::xml::Element;

use super::*;

pub(crate) fn render_funnel_at(
    root: &Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if root.local_name() != "chartSpace" {
        return Err(unsupported());
    }
    let (cats, values, show_val) = read_funnel(root).ok_or_else(unsupported)?;
    if cats.is_empty() || values.is_empty() || cats.len() != values.len() {
        return Err(unsupported());
    }
    let max_v = values
        .iter()
        .copied()
        .flatten()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0_f64, f64::max);
    if !(max_v > 0.0) {
        return Err(unsupported());
    }
    let accents = theme_accents(theme_xml);
    let fill = accents[0];
    let mut canvas = Canvas::with_dpi(width, height, dpi);
    canvas.clear_to_transparent();
    let label_px = dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
    let font: Option<Font> = None;
    let n = cats.len().max(1) as f64;
    let left = dpi.scale_f(48.0);
    let right = f64::from(width) - dpi.scale_f(16.0);
    let top = dpi.scale_f(16.0);
    let bottom = f64::from(height) - dpi.scale_f(12.0);
    let plot_w = (right - left).max(8.0);
    let plot_h = (bottom - top).max(8.0);
    let slot = plot_h / n;
    // Official catScaling gapWidth is ~0.06; close-enough, not a unique lock.
    let gap = slot * 0.08;
    let bar_h = (slot - gap).max(4.0);
    for (i, (cat, value)) in cats.iter().zip(values.iter()).enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() || value <= 0.0 {
            continue;
        }
        let frac = (value / max_v).clamp(0.0, 1.0);
        let bar_w = (plot_w * frac).max(2.0);
        let y = top + slot * i as f64 + (slot - bar_h) / 2.0;
        let x = left + (plot_w - bar_w) / 2.0;
        canvas.fill_rect_cov(
            x.round() as i32,
            y.round() as i32,
            (x + bar_w).round() as i32,
            (y + bar_h).round() as i32,
            fill,
            255,
        );
        let ch = value_label_height(font.as_ref(), gdi.as_ref(), label_px);
        let cat_w = text_width(font.as_ref(), gdi.as_ref(), cat, label_px);
        draw_text(
            &mut canvas,
            font.as_ref(),
            gdi.as_ref(),
            cat,
            (left - dpi.scale_f(8.0) - cat_w).max(2.0),
            y + (bar_h - ch) / 2.0,
            label_px,
            INK,
        );
        if show_val {
            if let Some(text) = value_label_text(value) {
                let tw = text_width(font.as_ref(), gdi.as_ref(), &text, label_px);
                draw_text(
                    &mut canvas,
                    font.as_ref(),
                    gdi.as_ref(),
                    &text,
                    x + (bar_w - tw) / 2.0,
                    y + (bar_h - ch) / 2.0,
                    label_px,
                    [255, 255, 255],
                );
            }
        }
    }
    canvas.encode_png()
}

fn read_funnel(root: &Element) -> Option<(Vec<String>, Vec<Option<f64>>, bool)> {
    let chart = root.child_by_local("chart")?;
    let plot = chart.child_by_local("plotArea")?;
    let region = plot.child_by_local("plotAreaRegion")?;
    let series = region
        .element_children()
        .find(|el| el.local_name() == "series")?;
    if series.attr_local("layoutId").unwrap_or("") != "funnel" {
        return None;
    }
    if region
        .element_children()
        .filter(|el| el.local_name() == "series")
        .count()
        != 1
    {
        return None;
    }
    let data_id = series
        .child_by_local("dataId")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("0");
    let show_val = series
        .child_by_local("dataLabels")
        .and_then(|el| el.child_by_local("visibility"))
        .and_then(|el| el.attr_local("value"))
        .map(|v| !matches!(v, "0" | "false" | "off"))
        .unwrap_or(false);
    let data = root
        .child_by_local("chartData")?
        .element_children()
        .find(|el| el.local_name() == "data" && el.attr_local("id").unwrap_or("") == data_id)?;
    let mut cats = Vec::new();
    let mut values = Vec::new();
    for dim in data.element_children() {
        let typ = dim.attr_local("type").unwrap_or("");
        if dim.local_name() == "strDim" && typ == "cat" {
            if let Some(lvl) = dim.child_by_local("lvl") {
                cats = lvl_text(lvl);
            }
        } else if dim.local_name() == "numDim" && typ == "val" {
            if let Some(lvl) = dim.child_by_local("lvl") {
                values = lvl_nums(lvl);
            }
        }
    }
    if cats.is_empty() || values.is_empty() {
        return None;
    }
    Some((cats, values, show_val))
}

fn lvl_text(lvl: &Element) -> Vec<String> {
    let mut pts: Vec<(u32, String)> = Vec::new();
    for pt in lvl.element_children() {
        if pt.local_name() != "pt" {
            continue;
        }
        let idx = pt
            .attr_local("idx")
            .and_then(|s| s.parse().ok())
            .unwrap_or(pts.len() as u32);
        pts.push((idx, pt.text_content().to_string()));
    }
    pts.sort_by_key(|(i, _)| *i);
    pts.into_iter().map(|(_, s)| s).collect()
}

fn lvl_nums(lvl: &Element) -> Vec<Option<f64>> {
    let mut pts: Vec<(u32, Option<f64>)> = Vec::new();
    for pt in lvl.element_children() {
        if pt.local_name() != "pt" {
            continue;
        }
        let idx = pt
            .attr_local("idx")
            .and_then(|s| s.parse().ok())
            .unwrap_or(pts.len() as u32);
        let n = pt.text_content().parse::<f64>().ok().filter(|v| v.is_finite());
        pts.push((idx, n));
    }
    pts.sort_by_key(|(i, _)| *i);
    pts.into_iter().map(|(_, n)| n).collect()
}
