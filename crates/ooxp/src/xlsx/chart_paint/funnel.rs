//! Close-enough ChartEx layouts for slide and Excel/Word export. Funnel, waterfall, treemap,
//! sunburst, clusteredColumn, pareto, and boxWhisker (as insertChart encodes
//! short value marks, not statistical quartile boxes) may paint. Other
//! layouts stay skipped. Residuals stay under review and are not auto-marked
//! pass. Empty titles are not invented.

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
    let layout = peek_layout(root).ok_or_else(unsupported)?;
    match layout.as_str() {
        "funnel" => render_funnel(root, width, height, theme_xml, dpi),
        "waterfall" => render_waterfall(root, width, height, theme_xml, dpi),
        "treemap" => render_treemap(root, width, height, theme_xml, dpi),
        "sunburst" => render_sunburst(root, width, height, theme_xml, dpi),
        "clusteredColumn" => render_cx_columns(root, width, height, theme_xml, dpi, false),
        "pareto" => render_cx_columns(root, width, height, theme_xml, dpi, true),
        "boxWhisker" => render_box_whisker(root, width, height, theme_xml, dpi),
        _ => Err(unsupported()),
    }
}

fn peek_layout(root: &Element) -> Option<String> {
    let region = root
        .child_by_local("chart")?
        .child_by_local("plotArea")?
        .child_by_local("plotAreaRegion")?;
    let mut first = None;
    let mut pareto = false;
    for ser in region
        .element_children()
        .filter(|el| el.local_name() == "series")
    {
        let id = ser.attr_local("layoutId").unwrap_or("").to_string();
        if id == "paretoLine" {
            pareto = true;
        }
        if first.is_none() {
            first = Some(id);
        }
    }
    if pareto {
        Some("pareto".into())
    } else {
        first
    }
}

struct CxSeries {
    name: String,
    cats: Vec<String>,
    values: Vec<Option<f64>>,
    show_val: bool,
    show_cat: bool,
    layout: String,
}

fn read_cx_series(root: &Element) -> Option<Vec<CxSeries>> {
    let chart = root.child_by_local("chart")?;
    let region = chart
        .child_by_local("plotArea")?
        .child_by_local("plotAreaRegion")?;
    let data_root = root.child_by_local("chartData")?;
    let mut out = Vec::new();
    for series in region
        .element_children()
        .filter(|el| el.local_name() == "series")
    {
        let layout = series.attr_local("layoutId").unwrap_or("").to_string();
        let data_id = series
            .child_by_local("dataId")
            .and_then(|el| el.attr_local("val"))
            .unwrap_or("0");
        let vis = series
            .child_by_local("dataLabels")
            .and_then(|el| el.child_by_local("visibility"));
        let show_val = vis
            .and_then(|el| el.attr_local("value"))
            .map(|v| !matches!(v, "0" | "false" | "off"))
            .unwrap_or(false);
        let show_cat = vis
            .and_then(|el| el.attr_local("categoryName"))
            .map(|v| !matches!(v, "0" | "false" | "off"))
            .unwrap_or(false);
        let name = series
            .child_by_local("tx")
            .and_then(|tx| tx.child_by_local("txData"))
            .and_then(|tx| tx.child_by_local("v"))
            .map(|v| v.text_content().to_string())
            .unwrap_or_default();
        let data = data_root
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
            } else if dim.local_name() == "numDim" && matches!(typ, "val" | "size") {
                if let Some(lvl) = dim.child_by_local("lvl") {
                    values = lvl_nums(lvl);
                }
            }
        }
        if cats.is_empty() || values.is_empty() {
            return None;
        }
        out.push(CxSeries {
            name,
            cats,
            values,
            show_val,
            show_cat,
            layout,
        });
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn render_funnel(
    root: &Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let series = read_cx_series(root).ok_or_else(unsupported)?;
    if series.len() != 1 || series[0].layout != "funnel" {
        return Err(unsupported());
    }
    let ser = &series[0];
    if ser.cats.len() != ser.values.len() {
        return Err(unsupported());
    }
    let max_v = ser
        .values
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
    let n = ser.cats.len().max(1) as f64;
    let left = dpi.scale_f(48.0);
    let right = f64::from(width) - dpi.scale_f(16.0);
    let top = dpi.scale_f(16.0);
    let bottom = f64::from(height) - dpi.scale_f(12.0);
    let plot_w = (right - left).max(8.0);
    let plot_h = (bottom - top).max(8.0);
    let slot = plot_h / n;
    let gap = slot * 0.08;
    let bar_h = (slot - gap).max(4.0);
    for (i, (cat, value)) in ser.cats.iter().zip(ser.values.iter()).enumerate() {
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
        if ser.show_val {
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

struct Frame {
    canvas: Canvas,
    font: Option<Font>,
    gdi: Option<super::super::chart_gdi::Face>,
    label_px: f32,
    plot_x: f64,
    plot_y: f64,
    plot_w: f64,
    plot_h: f64,
    accents: [[u8; 3]; 6],
    dpi: RenderDpi,
}

fn open_frame(width: u32, height: u32, theme_xml: Option<&[u8]>, dpi: RenderDpi) -> Frame {
    let mut canvas = Canvas::with_dpi(width, height, dpi);
    canvas.clear_to_transparent();
    let label_px = dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
    let left = dpi.scale_f(36.0);
    let top = dpi.scale_f(28.0);
    let right = f64::from(width) - dpi.scale_f(20.0);
    let bottom = f64::from(height) - dpi.scale_f(28.0);
    Frame {
        canvas,
        font: None,
        gdi,
        label_px,
        plot_x: left,
        plot_y: top,
        plot_w: (right - left).max(8.0),
        plot_h: (bottom - top).max(8.0),
        accents: theme_accents(theme_xml),
        dpi,
    }
}

fn nice_max(values: impl Iterator<Item = f64>) -> f64 {
    let m = values
        .filter(|v| v.is_finite())
        .fold(0.0_f64, |a, v| a.max(v));
    if m <= 0.0 {
        return 1.0;
    }
    let exp = m.log10().floor();
    let base = 10.0_f64.powf(exp);
    let n = m / base;
    let nice = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * base
}

fn y_at(frame: &Frame, value: f64, min: f64, max: f64) -> f64 {
    let span = (max - min).abs().max(1e-9);
    frame.plot_y + frame.plot_h * (1.0 - (value - min) / span)
}

fn draw_value_axis(frame: &mut Frame, min: f64, max: f64, ticks: usize) {
    let ticks = ticks.max(2);
    let axis_x = frame.plot_x;
    let top = frame.plot_y;
    let bot = frame.plot_y + frame.plot_h;
    frame.canvas.vline_i(
        axis_x.round() as i32,
        top.round() as i32,
        bot.round() as i32,
        INK,
    );
    frame.canvas.hline_i(
        axis_x.round() as i32,
        (axis_x + frame.plot_w).round() as i32,
        bot.round() as i32,
        INK,
    );
    for i in 0..=ticks {
        let v = min + (max - min) * i as f64 / ticks as f64;
        let y = y_at(frame, v, min, max);
        frame.canvas.hline_i(
            (axis_x - frame.dpi.scale_f(3.0)).round() as i32,
            axis_x.round() as i32,
            y.round() as i32,
            INK,
        );
        if let Some(text) = value_label_text(v) {
            let tw = text_width(
                frame.font.as_ref(),
                frame.gdi.as_ref(),
                &text,
                frame.label_px,
            );
            let th = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
            draw_text(
                &mut frame.canvas,
                frame.font.as_ref(),
                frame.gdi.as_ref(),
                &text,
                axis_x - frame.dpi.scale_f(6.0) - tw,
                y - th * 0.5,
                frame.label_px,
                INK,
            );
        }
    }
}

fn draw_cats(frame: &mut Frame, cats: &[String]) {
    let n = cats.len().max(1) as f64;
    let slot = frame.plot_w / n;
    let bot = frame.plot_y + frame.plot_h;
    let th = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
    for (i, cat) in cats.iter().enumerate() {
        let tw = text_width(frame.font.as_ref(), frame.gdi.as_ref(), cat, frame.label_px);
        let x = frame.plot_x + slot * (i as f64 + 0.5) - tw * 0.5;
        draw_text(
            &mut frame.canvas,
            frame.font.as_ref(),
            frame.gdi.as_ref(),
            cat,
            x,
            bot + frame.dpi.scale_f(4.0),
            frame.label_px,
            INK,
        );
        let _ = th;
    }
}

fn draw_legend(frame: &mut Frame, items: &[(String, [u8; 3])]) {
    if items.is_empty() {
        return;
    }
    let sw = frame.dpi.scale_f(8.0);
    let gap = frame.dpi.scale_f(6.0);
    let mut x = frame.plot_x;
    let y = (frame.plot_y - frame.dpi.scale_f(18.0)).max(2.0);
    let th = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
    for (name, color) in items {
        if name.is_empty() {
            continue;
        }
        frame.canvas.fill_rect_cov(
            x.round() as i32,
            y.round() as i32,
            (x + sw).round() as i32,
            (y + sw).round() as i32,
            *color,
            255,
        );
        let tw = text_width(
            frame.font.as_ref(),
            frame.gdi.as_ref(),
            name,
            frame.label_px,
        );
        draw_text(
            &mut frame.canvas,
            frame.font.as_ref(),
            frame.gdi.as_ref(),
            name,
            x + sw + gap * 0.4,
            y + (sw - th) * 0.5,
            frame.label_px,
            INK,
        );
        x += sw + gap * 0.4 + tw + gap;
    }
}

fn render_waterfall(
    root: &Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let series = read_cx_series(root).ok_or_else(unsupported)?;
    if series.len() != 1 {
        return Err(unsupported());
    }
    let ser = &series[0];
    let mut frame = open_frame(width, height, theme_xml, dpi);
    let up = frame.accents[0];
    let down = [0xC0, 0x39, 0x2B];
    let total_c = [0x89, 0x89, 0x89];
    let mut running = 0.0_f64;
    let mut ends = Vec::new();
    for v in &ser.values {
        let value = v.unwrap_or(0.0);
        running += value;
        ends.push(running);
    }
    let max_v = nice_max(
        ends.iter()
            .copied()
            .chain(std::iter::once(0.0))
            .map(|v| v.max(0.0)),
    );
    draw_value_axis(&mut frame, 0.0, max_v, 5);
    draw_cats(&mut frame, &ser.cats);
    draw_legend(
        &mut frame,
        &[
            ("增加".into(), up),
            ("减少".into(), down),
            ("汇总".into(), total_c),
        ],
    );
    let n = ser.cats.len().max(1) as f64;
    let slot = frame.plot_w / n;
    let bar_w = (slot * 0.62).max(4.0);
    let mut base = 0.0_f64;
    let ch = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
    for (i, value) in ser.values.iter().enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() {
            continue;
        }
        let start = base;
        let end = base + value;
        base = end;
        let y0 = y_at(&frame, start.min(end), 0.0, max_v);
        let y1 = y_at(&frame, start.max(end), 0.0, max_v);
        let x = frame.plot_x + slot * i as f64 + (slot - bar_w) * 0.5;
        let color = if value < 0.0 { down } else { up };
        frame.canvas.fill_rect_cov(
            x.round() as i32,
            y1.round() as i32,
            (x + bar_w).round() as i32,
            y0.round() as i32,
            color,
            255,
        );
        if ser.show_val {
            if let Some(text) = value_label_text(value) {
                let tw = text_width(
                    frame.font.as_ref(),
                    frame.gdi.as_ref(),
                    &text,
                    frame.label_px,
                );
                let ty = if value >= 0.0 {
                    y1 - ch - 2.0
                } else {
                    y0 + 2.0
                };
                draw_text(
                    &mut frame.canvas,
                    frame.font.as_ref(),
                    frame.gdi.as_ref(),
                    &text,
                    x + (bar_w - tw) * 0.5,
                    ty,
                    frame.label_px,
                    INK,
                );
            }
        }
    }
    frame.canvas.encode_png()
}

fn render_treemap(
    root: &Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let series = read_cx_series(root).ok_or_else(unsupported)?;
    if series.len() != 1 {
        return Err(unsupported());
    }
    let ser = &series[0];
    let mut items: Vec<(usize, f64)> = Vec::new();
    for (i, v) in ser.values.iter().enumerate() {
        if let Some(n) = *v {
            if n.is_finite() && n > 0.0 {
                items.push((i, n));
            }
        }
    }
    if items.is_empty() {
        return Err(unsupported());
    }
    let mut frame = open_frame(width, height, theme_xml, dpi);
    let rects = squarify(
        &items,
        frame.plot_x,
        frame.plot_y,
        frame.plot_w,
        frame.plot_h,
    );
    let ch = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
    for (idx, x, y, w, h) in rects {
        let color = frame.accents[idx % 6];
        frame.canvas.fill_rect_cov(
            x.round() as i32,
            y.round() as i32,
            (x + w).round() as i32,
            (y + h).round() as i32,
            color,
            255,
        );
        let label = if ser.show_cat {
            ser.cats.get(idx).cloned().unwrap_or_default()
        } else if ser.show_val {
            ser.values
                .get(idx)
                .and_then(|v| *v)
                .and_then(value_label_text)
                .unwrap_or_default()
        } else {
            String::new()
        };
        if !label.is_empty() {
            let tw = text_width(
                frame.font.as_ref(),
                frame.gdi.as_ref(),
                &label,
                frame.label_px,
            );
            draw_text(
                &mut frame.canvas,
                frame.font.as_ref(),
                frame.gdi.as_ref(),
                &label,
                x + (w - tw) * 0.5,
                y + (h - ch) * 0.5,
                frame.label_px,
                [255, 255, 255],
            );
        }
    }
    frame.canvas.encode_png()
}

fn squarify(
    items: &[(usize, f64)],
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Vec<(usize, f64, f64, f64, f64)> {
    let total: f64 = items.iter().map(|(_, v)| *v).sum();
    if items.is_empty() || !(total > 0.0) || w <= 1.0 || h <= 1.0 {
        return Vec::new();
    }
    if items.len() == 1 {
        return vec![(items[0].0, x, y, w, h)];
    }
    // Close-enough squarify: grow a row along the shorter side until aspect worsens.
    let vertical = w >= h;
    let mut row_area = 0.0;
    let mut take = 1;
    let short = if vertical { h } else { w };
    let mut best = f64::INFINITY;
    for i in 1..=items.len() {
        row_area += items[i - 1].1;
        let row_thick = if vertical {
            w * (row_area / total)
        } else {
            h * (row_area / total)
        };
        let mut worst = 0.0_f64;
        for j in 0..i {
            let side = short * (items[j].1 / row_area);
            let aspect = (side / row_thick).max(row_thick / side);
            worst = worst.max(aspect);
        }
        if worst <= best {
            best = worst;
            take = i;
        } else {
            break;
        }
    }
    let row = &items[..take];
    let rest = &items[take..];
    let frac = row.iter().map(|(_, v)| *v).sum::<f64>() / total;
    let mut out = Vec::new();
    if vertical {
        let rw = w * frac;
        let mut yy = y;
        let row_sum: f64 = row.iter().map(|(_, v)| *v).sum();
        for (idx, val) in row {
            let rh = h * (*val / row_sum);
            out.push((*idx, x, yy, rw, rh));
            yy += rh;
        }
        out.extend(squarify(rest, x + rw, y, w - rw, h));
    } else {
        let rh = h * frac;
        let mut xx = x;
        let row_sum: f64 = row.iter().map(|(_, v)| *v).sum();
        for (idx, val) in row {
            let rw = w * (*val / row_sum);
            out.push((*idx, xx, y, rw, rh));
            xx += rw;
        }
        out.extend(squarify(rest, x, y + rh, w, h - rh));
    }
    out
}

fn render_sunburst(
    root: &Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let series = read_cx_series(root).ok_or_else(unsupported)?;
    if series.len() != 1 {
        return Err(unsupported());
    }
    let ser = &series[0];
    let sum: f64 = ser
        .values
        .iter()
        .flatten()
        .filter(|v| v.is_finite() && **v > 0.0)
        .copied()
        .sum();
    if !(sum > 0.0) {
        return Err(unsupported());
    }
    let mut frame = open_frame(width, height, theme_xml, dpi);
    let cx = frame.plot_x + frame.plot_w * 0.5;
    let cy = frame.plot_y + frame.plot_h * 0.5;
    let outer = frame.plot_w.min(frame.plot_h) * 0.46;
    let inner = outer * 0.45;
    let mut start = 0.0_f64;
    let ch = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
    for (i, value) in ser.values.iter().enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() || value <= 0.0 {
            continue;
        }
        let end = start + 360.0 * (value / sum);
        frame
            .canvas
            .fill_ring_wedge(cx, cy, inner, outer, start, end, frame.accents[i % 6], 255);
        if ser.show_cat || ser.show_val {
            let mid = (start + end) * 0.5;
            let mid_rad = mid.to_radians();
            let r = (inner + outer) * 0.5;
            let text = if ser.show_cat {
                ser.cats.get(i).cloned().unwrap_or_default()
            } else {
                value_label_text(value).unwrap_or_default()
            };
            if !text.is_empty() {
                let tw = text_width(
                    frame.font.as_ref(),
                    frame.gdi.as_ref(),
                    &text,
                    frame.label_px,
                );
                let x = cx + mid_rad.sin() * r - tw * 0.5;
                let y = cy - mid_rad.cos() * r - ch * 0.5;
                draw_text(
                    &mut frame.canvas,
                    frame.font.as_ref(),
                    frame.gdi.as_ref(),
                    &text,
                    x,
                    y,
                    frame.label_px,
                    [255, 255, 255],
                );
            }
        }
        start = end;
    }
    frame.canvas.encode_png()
}

fn render_cx_columns(
    root: &Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
    pareto: bool,
) -> Result<Vec<u8>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let series = read_cx_series(root).ok_or_else(unsupported)?;
    let Some(cols) = series
        .iter()
        .find(|s| s.layout == "clusteredColumn" || (!pareto && s.layout == "clusteredColumn"))
        .or_else(|| series.first())
    else {
        return Err(unsupported());
    };
    let line = series.iter().find(|s| s.layout == "paretoLine");
    if pareto && line.is_none() {
        // insertChart layoutId=pareto always writes a line series in official packages.
        // If it is missing, still paint the columns.
    }
    let mut frame = open_frame(width, height, theme_xml, dpi);
    if pareto {
        frame.plot_w = (frame.plot_w - frame.dpi.scale_f(28.0)).max(8.0);
    }
    let col_max = nice_max(
        cols.values
            .iter()
            .copied()
            .flatten()
            .filter(|v| v.is_finite())
            .map(|v| v.max(0.0)),
    );
    draw_value_axis(&mut frame, 0.0, col_max, 5);
    draw_cats(&mut frame, &cols.cats);
    let mut legend: Vec<(String, [u8; 3])> = Vec::new();
    if !cols.name.is_empty() {
        legend.push((cols.name.clone(), frame.accents[0]));
    }
    if let Some(line) = line {
        if !line.name.is_empty() {
            legend.push((line.name.clone(), frame.accents[1]));
        }
    }
    draw_legend(&mut frame, &legend);
    let n = cols.cats.len().max(1) as f64;
    let slot = frame.plot_w / n;
    let bar_w = (slot * 0.6).max(4.0);
    let ch = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
    let zero = y_at(&frame, 0.0, 0.0, col_max);
    for (i, value) in cols.values.iter().enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() || value == 0.0 {
            continue;
        }
        let y = y_at(&frame, value.max(0.0), 0.0, col_max);
        let x = frame.plot_x + slot * i as f64 + (slot - bar_w) * 0.5;
        frame.canvas.fill_rect_cov(
            x.round() as i32,
            y.round() as i32,
            (x + bar_w).round() as i32,
            zero.round() as i32,
            frame.accents[0],
            255,
        );
        if cols.show_val {
            if let Some(text) = value_label_text(value) {
                let tw = text_width(
                    frame.font.as_ref(),
                    frame.gdi.as_ref(),
                    &text,
                    frame.label_px,
                );
                draw_text(
                    &mut frame.canvas,
                    frame.font.as_ref(),
                    frame.gdi.as_ref(),
                    &text,
                    x + (bar_w - tw) * 0.5,
                    y - ch - 2.0,
                    frame.label_px,
                    INK,
                );
            }
        }
    }
    if let Some(line) = line {
        let line_max = nice_max(
            line.values
                .iter()
                .copied()
                .flatten()
                .filter(|v| v.is_finite())
                .map(|v| v.max(0.0)),
        );
        // Right-hand cumulative scale; close-enough, not a unique lock.
        let rx = frame.plot_x + frame.plot_w;
        frame.canvas.vline_i(
            rx.round() as i32,
            frame.plot_y.round() as i32,
            (frame.plot_y + frame.plot_h).round() as i32,
            INK,
        );
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for (i, value) in line.values.iter().enumerate() {
            let Some(value) = *value else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let x = frame.plot_x + slot * (i as f64 + 0.5);
            let y = y_at(&frame, value, 0.0, line_max);
            pts.push((x, y));
            if line.show_val {
                if let Some(text) = value_label_text(value) {
                    let tw = text_width(
                        frame.font.as_ref(),
                        frame.gdi.as_ref(),
                        &text,
                        frame.label_px,
                    );
                    draw_text(
                        &mut frame.canvas,
                        frame.font.as_ref(),
                        frame.gdi.as_ref(),
                        &text,
                        x + 4.0,
                        y - ch * 0.5,
                        frame.label_px,
                        INK,
                    );
                    let _ = tw;
                }
            }
        }
        for w in pts.windows(2) {
            frame
                .canvas
                .stroke_segment(w[0].0, w[0].1, w[1].0, w[1].1, 1.5, frame.accents[1]);
        }
        for (x, y) in &pts {
            frame.canvas.fill_circle(*x, *y, 3.0, frame.accents[1]);
        }
        if let Some(text) = value_label_text(line_max) {
            let tw = text_width(
                frame.font.as_ref(),
                frame.gdi.as_ref(),
                &text,
                frame.label_px,
            );
            draw_text(
                &mut frame.canvas,
                frame.font.as_ref(),
                frame.gdi.as_ref(),
                &text,
                rx + frame.dpi.scale_f(4.0),
                frame.plot_y - ch * 0.5,
                frame.label_px,
                INK,
            );
            let _ = tw;
        }
    }
    frame.canvas.encode_png()
}

fn render_box_whisker(
    root: &Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    let series = read_cx_series(root).ok_or_else(unsupported)?;
    if series.is_empty() {
        return Err(unsupported());
    }
    let cats = series[0].cats.clone();
    let mut frame = open_frame(width, height, theme_xml, dpi);
    let max_v = nice_max(
        series
            .iter()
            .flat_map(|s| s.values.iter().copied().flatten())
            .map(|v| v.max(0.0)),
    );
    draw_value_axis(&mut frame, 0.0, max_v, 5);
    draw_cats(&mut frame, &cats);
    let legend: Vec<(String, [u8; 3])> = series
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.name.is_empty())
        .map(|(i, s)| (s.name.clone(), frame.accents[i % 6]))
        .collect();
    draw_legend(&mut frame, &legend);
    let n = cats.len().max(1) as f64;
    let slot = frame.plot_w / n;
    let mark_w = (slot * 0.22).max(6.0);
    let n_ser = series.len().max(1) as f64;
    let ch = value_label_height(frame.font.as_ref(), frame.gdi.as_ref(), frame.label_px);
    for (si, ser) in series.iter().enumerate() {
        let color = frame.accents[si % 6];
        for (ci, value) in ser.values.iter().enumerate() {
            let Some(value) = *value else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let cx = frame.plot_x
                + slot * (ci as f64 + 0.5)
                + (si as f64 - (n_ser - 1.0) * 0.5) * mark_w * 0.15;
            let y = y_at(&frame, value, 0.0, max_v);
            frame
                .canvas
                .stroke_segment(cx - mark_w * 0.5, y, cx + mark_w * 0.5, y, 2.0, color);
            if ser.show_val {
                if let Some(text) = value_label_text(value) {
                    let tw = text_width(
                        frame.font.as_ref(),
                        frame.gdi.as_ref(),
                        &text,
                        frame.label_px,
                    );
                    draw_text(
                        &mut frame.canvas,
                        frame.font.as_ref(),
                        frame.gdi.as_ref(),
                        &text,
                        cx - tw * 0.5,
                        y - ch - 1.0,
                        frame.label_px,
                        INK,
                    );
                }
            }
        }
    }
    frame.canvas.encode_png()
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
        let n = pt
            .text_content()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite());
        pts.push((idx, n));
    }
    pts.sort_by_key(|(i, _)| *i);
    pts.into_iter().map(|(_, n)| n).collect()
}
