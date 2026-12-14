// Close-enough painters for official-like F25 chart types that Office can
// Chart.Export: doughnutChart, ofPieChart (pie of pie), radarChart
// (radarStyle=marker), bubbleChart (bubble3D=0), stockChart (HLC + hiLowLines),
// and surfaceChart viewed from above (wireframe=0, rotX=90).
//
// These are close-enough approximations, not unique official-matrix locks.
// Residual pixels stay on the review page. Do not auto-mark pass.

use fontdue::Font;

use crate::error::{Error, ErrorKind};

use super::*;

/// Default of-pie series-line colour (sampled from official Chart.Export).
const SER_LINE_RGB: [u8; 3] = [0, 0, 0];

fn unsupported() -> Error {
    Error::with_path(ErrorKind::ChartImageUnsupported, "id")
}

fn x_map(value: f64, axis_min: f64, axis_max: f64, plot: &Rect, reversed: bool) -> f64 {
    let span = (axis_max - axis_min).max(1e-12);
    let mut t = (value - axis_min) / span;
    if reversed {
        t = 1.0 - t;
    }
    plot.x + t * plot.w
}

pub(super) fn paint_of_pie(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let Some(spec) = chart.other.as_ref() else {
        return Err(unsupported());
    };
    // Reuse the pie frame (title, legend, plot fill) then draw two pies.
    // Layout is close-enough: main pie left, second pie right, gap from
    // gapWidth, second pie scaled by secondPieSize percent of the main.
    if chart.series.len() != 1 {
        return Err(unsupported());
    }
    if chart.legend.is_some() && !chart.legend_spec.default_right_ink() {
        return Err(unsupported());
    }
    let label_px = canvas.dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
    let title_px = title_face_px(chart.title_typo.as_ref(), canvas.dpi, label_px);
    let title_face = chart
        .title
        .as_ref()
        .and_then(|_| open_title_face(chart.title_typo.as_ref(), title_px, canvas.dpi));
    let title_lines = title_lines_for(
        chart.title.as_deref(),
        font,
        title_face.as_ref(),
        gdi.as_ref(),
        title_px,
        canvas,
    );
    let title_top = canvas.dpi.scale_f(4.0);
    let title_band = pie_title_band(
        canvas.dpi,
        title_face.as_ref(),
        font,
        label_px,
        title_lines.len(),
    );
    let legend_band = if chart.legend == Some(LegendPos::Right) {
        let line = gdi
            .as_ref()
            .map_or_else(|| text_height(font, label_px), |face| face.em_box());
        let widest = pie_legend_items(chart)
            .iter()
            .map(|(name, _)| {
                gdi.as_ref().map_or_else(
                    || text_width(font, None, name, label_px),
                    |face| face.typo_width(name),
                )
            })
            .fold(0.0, f64::max);
        widest + line * 0.45 * 2.5 + canvas.dpi.pt_to_px_font(9.0)
    } else {
        0.0
    };
    let plot = pie_plot_bounds(
        f64::from(canvas.w),
        f64::from(canvas.h),
        title_band,
        legend_band,
        canvas.dpi,
    )
    .ok_or_else(unsupported)?;
    // pie_plot_bounds is the pie square (avail * 7/8 - 22 pt, i.e. a 1/16 +
    // 11 pt inset per side). Excel's of-pie plot-inside rect keeps that
    // height and applies the same inset rule to the width (COM PlotArea
    // InsideLeft/Width on 427 and 643 pt wide charts both follow w/16 + c).
    let avail_w = f64::from(canvas.w) - legend_band;
    let inset_w = (avail_w - (avail_w * 0.875 - canvas.dpi.pt_to_px_font(22.0))) / 2.0;
    let plot = Rect {
        x: inset_w,
        y: plot.y,
        w: (avail_w - 2.0 * inset_w).max(plot.w),
        h: plot.h,
    };
    if let Some(fill) = canvas.plot_fill.clone() {
        canvas.paint_fractional_plot(&plot, fill)?;
    }
    draw_of_pie_slices(canvas, chart, spec, &plot, font, gdi.as_ref(), label_px);
    if !title_lines.is_empty() {
        let face = title_face.as_ref().or(gdi.as_ref());
        draw_chart_title(canvas, font, face, &title_lines, title_px, title_top);
    }
    if chart.legend == Some(LegendPos::Right) {
        let inset_right = pie_legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi);
        let legend_plot_r = canvas.w as i32 - inset_right;
        draw_pie_legend(canvas, chart, font, gdi.as_ref(), label_px, legend_plot_r);
    }
    if matches!(host, ChartHost::Excel) {
        canvas.finish_excel_frame(Some(&plot));
    } else {
        canvas.finish_slide_frame_lines(Some(&plot));
    }
    Ok(())
}

fn draw_of_pie_slices(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    spec: &OtherSpec,
    plot: &Rect,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
) {
    let ser = &chart.series[0];
    let mut pts: Vec<(usize, f64)> = ser
        .values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            v.filter(|n| n.is_finite() && n.abs() > 0.0)
                .map(|n| (i, n.abs()))
        })
        .collect();
    if pts.is_empty() {
        return;
    }
    let n = pts.len();
    let second: Vec<(usize, f64)> = if !spec.split_points.is_empty() {
        let mut sec = Vec::new();
        let mut rest = Vec::new();
        for pt in pts.iter().copied() {
            if spec.split_points.contains(&pt.0) {
                sec.push(pt);
            } else {
                rest.push(pt);
            }
        }
        if rest.is_empty() && !sec.is_empty() {
            rest.push(sec.remove(0));
        }
        pts = rest;
        sec
    } else {
        let split = spec.split_last.min(n.saturating_sub(1));
        if split == 0 {
            Vec::new()
        } else {
            pts.split_off(n - split)
        }
    };
    let other_sum: f64 = second.iter().map(|p| p.1).sum();
    let mut main = pts;
    // Excel's composite "Other" point is the point after the last category
    // (COM Points(n+1)); its default fill is that point's accent slot.
    let other_idx = ser.values.len();
    if other_sum > 0.0 {
        main.push((usize::MAX, other_sum));
    }
    let main_sum: f64 = main.iter().map(|p| p.1).sum();
    if main_sum <= 0.0 {
        return;
    }
    // Excel of-pie layout, from Chart.Export plus PlotArea/Point COM probes
    // over gapWidth 0..500 and secondPieSize 25..200. In units of the primary
    // radius R the block is
    //   pie: 2 + gap/100 + 2*second/100 wide (gap edge-to-edge = gap/100*R)
    //   bar: 2 + gap/200 + second/100 wide (bar w = second/100*R, h = 2*second/100*R)
    // and max(2, 2*second/100) tall. R is the largest that fits the plot-inside
    // rect; the block is centred in it and both plots sit on its midline.
    let g = spec.of_pie_gap.max(0.0) / 100.0;
    let s = spec.second_pie_size.max(0.0) / 100.0;
    let bar = spec.of_pie_bar;
    let wu = if bar {
        2.0 + g * 0.5 + s
    } else {
        2.0 + g + 2.0 * s
    };
    let hu = (2.0 * s).max(2.0);
    let main_r = (plot.w / wu).min(plot.h / hu);
    if main_r <= 0.5 {
        return;
    }
    let left = plot.x + (plot.w - main_r * wu) / 2.0;
    let cy = plot.y + plot.h / 2.0;
    let main_cx = left + main_r;
    let sec_r = s * main_r;
    let sec_left = left + 2.0 * main_r + if bar { g * 0.5 * main_r } else { g * main_r };
    let sec_cx = sec_left + sec_r;
    // Angles (official boundary measurements): the Other wedge is centred on
    // 3 o'clock, facing the second plot. The first primary point starts at
    // the Other wedge's lower edge (90 + other/2, clockwise from 12) and
    // Other is drawn last. The second pie starts at the same angle.
    let other_ang = 360.0 * other_sum / main_sum;
    let start0 = 90.0 + other_ang / 2.0;
    let mut label_pts: Vec<(f64, f64, usize, f64)> = Vec::new();
    let mut start = start0;
    for (idx, value) in &main {
        let end = start + 360.0 * (value / main_sum);
        let fill = if *idx == usize::MAX {
            pie_slice_fill(chart, other_idx)
        } else {
            pie_slice_fill(chart, *idx)
        };
        if fill.alpha > 0 {
            canvas.fill_wedge(main_cx, cy, main_r, start, end, fill.color, fill.alpha);
        }
        let mid = ((start + end) / 2.0).to_radians();
        label_pts.push((
            main_cx + mid.sin() * main_r * 0.55,
            cy - mid.cos() * main_r * 0.55,
            *idx,
            *value,
        ));
        start = end;
    }

    let sec_sum: f64 = second.iter().map(|p| p.1).sum();
    let bar_w = sec_r;
    let bar_h = 2.0 * sec_r;
    let bar_top = cy - sec_r;
    if sec_sum > 0.0 && sec_r > 0.0 {
        if bar {
            // First second-plot point on top (COM Point.Top order).
            let mut y = bar_top;
            for (idx, value) in &second {
                let h = bar_h * (value / sec_sum);
                let fill = pie_slice_fill(chart, *idx);
                if fill.alpha > 0 && h > 0.0 {
                    canvas.fill_fractional_rect_cov(
                        &Rect {
                            x: sec_left,
                            y,
                            w: bar_w,
                            h,
                        },
                        fill.color,
                        fill.alpha,
                    );
                }
                label_pts.push((sec_left + bar_w / 2.0, y + h / 2.0, *idx, *value));
                y += h;
            }
        } else {
            let mut s0 = start0;
            for (idx, value) in &second {
                let end = s0 + 360.0 * (value / sec_sum);
                let fill = pie_slice_fill(chart, *idx);
                if fill.alpha > 0 {
                    canvas.fill_wedge(sec_cx, cy, sec_r, s0, end, fill.color, fill.alpha);
                }
                let mid = ((s0 + end) / 2.0).to_radians();
                label_pts.push((
                    sec_cx + mid.sin() * sec_r * 0.55,
                    cy - mid.cos() * sec_r * 0.55,
                    *idx,
                    *value,
                ));
                s0 = end;
            }
        }
    }

    if spec.ser_lines && other_sum > 0.0 && sec_r > 0.0 {
        // Series lines run from the Other wedge's edges (upper 90-o/2, lower
        // 90+o/2) to the bar's left corners, or tangent to the second pie.
        let at = |a: f64| {
            let t = a.to_radians();
            (main_cx + t.sin() * main_r, cy - t.cos() * main_r)
        };
        let p_up = at(90.0 - other_ang / 2.0);
        let p_lo = at(90.0 + other_ang / 2.0);
        let (q_up, q_lo) = if bar {
            ((sec_left, bar_top), (sec_left, bar_top + bar_h))
        } else {
            let tangent = |p: (f64, f64), upper: bool| {
                let dx = sec_cx - p.0;
                let dy = cy - p.1;
                let d = dx.hypot(dy);
                if d <= sec_r + 1e-9 {
                    return (sec_cx, if upper { cy - sec_r } else { cy + sec_r });
                }
                let phi = dy.atan2(dx);
                let alpha = (sec_r / d).asin();
                let a = if upper { phi - alpha } else { phi + alpha };
                let l = (d * d - sec_r * sec_r).sqrt();
                (p.0 + l * a.cos(), p.1 + l * a.sin())
            };
            (tangent(p_up, true), tangent(p_lo, false))
        };
        let w = canvas.dpi.scale_f(1.0);
        canvas.stroke_segment(p_up.0, p_up.1, q_up.0, q_up.1, w, SER_LINE_RGB);
        canvas.stroke_segment(p_lo.0, p_lo.1, q_lo.0, q_lo.1, w, SER_LINE_RGB);
    }
    if ser.value_label.is_some() {
        let total: f64 = ser
            .values
            .iter()
            .flatten()
            .filter(|value| value.is_finite() && value.abs() > 0.0)
            .map(|value| value.abs())
            .sum();
        for (x, y, idx, value) in label_pts {
            // Other has no category text of its own (Excel shows a UI-locale
            // word); point_label_text omits the missing category.
            let pi = if idx == usize::MAX { other_idx } else { idx };
            let Some(text) = point_label_text(chart, ser, pi, value, Some(total)) else {
                continue;
            };
            let key = ser.label_show_legend_key.then_some(if idx == usize::MAX {
                pie_slice_fill(chart, other_idx).color
            } else {
                series_label_color(chart, ser, idx)
            });
            let w = label_block_width(canvas, font, gdi, &text, label_px, key.is_some());
            let h = value_label_height(font, gdi, label_px);
            draw_label_block(
                canvas,
                font,
                gdi,
                &text,
                x - w / 2.0,
                y - h / 2.0,
                label_px,
                key,
            );
        }
    }
}

pub(super) fn paint_radar(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let (plot, font_bits) = cartesian_frame(canvas, chart, font, host)?;
    let (font, gdi, label_px, title_lines, title_px, title_top, title_face) = font_bits;
    let n_cat = chart
        .categories
        .len()
        .max(
            chart
                .series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(0),
        )
        .max(3);
    let budget = axis::interval_budget_dpi(canvas.h, 12.0, canvas.dpi);
    let scale = axis::scale(&chart.series, chart.axis, budget)?;
    let cx = plot.x + plot.w / 2.0;
    let cy = plot.y + plot.h / 2.0;
    let r_max = plot.w.min(plot.h) * 0.38;
    let ticks = tick_values(scale.min, scale.max, scale.major);
    let grid = [137, 137, 137];
    for t in &ticks {
        let r = ((*t - scale.min) / (scale.max - scale.min).max(1e-12) * r_max).max(0.0);
        let mut ring = Vec::with_capacity(n_cat + 1);
        for i in 0..n_cat {
            ring.push(radar_point(cx, cy, r, i, n_cat));
        }
        if ring.len() >= 2 {
            for w in 0..n_cat {
                let a = ring[w];
                let b = ring[(w + 1) % n_cat];
                canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.0, grid);
            }
        }
    }
    for i in 0..n_cat {
        let outer = radar_point(cx, cy, r_max, i, n_cat);
        canvas.stroke_segment(cx, cy, outer.0, outer.1, 1.0, grid);
        if let Some(name) = chart.categories.get(i) {
            let lab = radar_point(cx, cy, r_max + canvas.dpi.scale_f(14.0), i, n_cat);
            let w = text_width(font, gdi.as_ref(), name, label_px);
            draw_text(
                canvas,
                font,
                gdi.as_ref(),
                name,
                lab.0 - w / 2.0,
                lab.1 - text_height(font, label_px) / 2.0,
                label_px,
                [0, 0, 0],
            );
        }
    }
    // Value labels along the first (top) spoke.
    for t in &ticks {
        let r = ((*t - scale.min) / (scale.max - scale.min).max(1e-12) * r_max).max(0.0);
        let p = radar_point(cx, cy, r, 0, n_cat);
        let s = fmt_tick_with(*t, scale.tick_format);
        let w = text_width(font, gdi.as_ref(), &s, label_px);
        draw_text(
            canvas,
            font,
            gdi.as_ref(),
            &s,
            p.0 - w - canvas.dpi.scale_f(4.0),
            p.1 - text_height(font, label_px) / 2.0,
            label_px,
            [0, 0, 0],
        );
    }
    for ser in &chart.series {
        let color = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        let mut pts = Vec::new();
        for i in 0..n_cat {
            let v = ser.values.get(i).copied().flatten().unwrap_or(scale.min);
            let r = ((v - scale.min) / (scale.max - scale.min).max(1e-12) * r_max).max(0.0);
            pts.push(radar_point(cx, cy, r, i, n_cat));
        }
        let radar_style = chart
            .other
            .as_ref()
            .map(|spec| spec.radar_style)
            .unwrap_or(RadarStyle::Marker);
        if radar_style == RadarStyle::Filled && pts.len() >= 3 {
            // Close-enough filled radar: a translucent polygon, then the outline.
            canvas.fill_polygon_alpha(&pts, color, 160);
        }
        if pts.len() >= 2 {
            for w in 0..pts.len() {
                let a = pts[w];
                let b = pts[(w + 1) % pts.len()];
                canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.5, color);
            }
        }
        if radar_style == RadarStyle::Marker {
            for p in &pts {
                paint_marker(
                    canvas,
                    ser.marker,
                    p.0,
                    p.1,
                    ser.marker_color.unwrap_or(color),
                );
            }
        }
        if ser.value_label.is_some() {
            let pad = canvas.dpi.pt_to_px_font(6.0);
            for (i, p) in pts.iter().enumerate() {
                let Some(value) = ser.values.get(i).copied().flatten() else {
                    continue;
                };
                if !value.is_finite() {
                    continue;
                }
                let Some(text) = point_label_text(chart, ser, i, value, None) else {
                    continue;
                };
                let key = ser
                    .label_show_legend_key
                    .then_some(series_label_color(chart, ser, i));
                let h = value_label_height(font, gdi.as_ref(), label_px);
                let dx = p.0 - cx;
                let dy = p.1 - cy;
                let len = (dx * dx + dy * dy).sqrt().max(1.0);
                draw_label_block(
                    canvas,
                    font,
                    gdi.as_ref(),
                    &text,
                    p.0 + dx / len * pad,
                    p.1 + dy / len * pad - h / 2.0,
                    label_px,
                    key,
                );
            }
        }
    }
    finish_frame(
        canvas,
        chart,
        font,
        gdi.as_ref(),
        label_px,
        &title_lines,
        title_px,
        title_top,
        title_face.as_ref(),
        &plot,
        host,
        true,
    )?;
    Ok(())
}

fn radar_point(cx: f64, cy: f64, r: f64, i: usize, n: usize) -> (f64, f64) {
    // Close-enough: first category at 12 o'clock, clockwise (same as pie).
    let deg = 360.0 * (i as f64) / (n as f64);
    let a = deg.to_radians();
    (cx + a.sin() * r, cy - a.cos() * r)
}

pub(super) fn paint_bubble(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let (plot, font_bits) = cartesian_frame(canvas, chart, font, host)?;
    let (font, gdi, label_px, title_lines, title_px, title_top, title_face) = font_bits;
    let y_budget = axis::interval_budget_dpi(canvas.h, 12.0, canvas.dpi);
    let y_scale = axis::scale(&chart.series, chart.axis, y_budget)?;
    let x_spec = chart.axis_x.unwrap_or(chart.axis);
    let x_budget = axis::interval_budget_span(plot.w.max(1.0), 12.0, 3.0);
    let x_scale = axis::scale_values(
        chart.series.iter().flat_map(|s| s.x_values.iter().copied()),
        x_spec,
        x_budget,
    )?;
    let scale_pct = chart
        .other
        .as_ref()
        .map(|o| o.bubble_scale / 100.0)
        .unwrap_or(1.0)
        .clamp(0.2, 3.0);
    let max_size = chart
        .series
        .iter()
        .flat_map(|s| s.bubble_sizes.iter().copied())
        .flatten()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0_f64, f64::max)
        .max(1.0);
    // Close-enough: area scales with bubbleSize; max diameter is a fraction
    // of the shorter plot side times bubbleScale/100. Not a unique lock.
    let max_d = plot.w.min(plot.h) * 0.28 * scale_pct;
    draw_val_grid(
        canvas,
        chart,
        &plot,
        &x_scale,
        &y_scale,
        font,
        gdi.as_ref(),
        label_px,
    );
    for ser in &chart.series {
        let color = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        let n = ser
            .values
            .len()
            .max(ser.x_values.len())
            .max(ser.bubble_sizes.len());
        for i in 0..n {
            let Some(x) = ser.x_values.get(i).copied().flatten() else {
                continue;
            };
            let Some(y) = ser.values.get(i).copied().flatten() else {
                continue;
            };
            let Some(sz) = ser.bubble_sizes.get(i).copied().flatten() else {
                continue;
            };
            if !x.is_finite() || !y.is_finite() || !sz.is_finite() || sz <= 0.0 {
                continue;
            }
            let px = x_map(x, x_scale.min, x_scale.max, &plot, x_scale.reversed);
            let py = y_map(
                y,
                y_scale.min,
                y_scale.max,
                &plot,
                y_scale.log_base,
                y_scale.reversed,
            );
            // Default / sizeRepresents=area: area scales with size.
            // Slide-only sizeRepresents=w: width (diameter) scales with size.
            // The largest bubble still uses max_d; smaller ones stay relative
            // to package sizes. Size labels are not invented here.
            let width_mode = chart.other.as_ref().is_some_and(|o| o.bubble_size_width);
            let ratio = if width_mode {
                sz / max_size
            } else {
                (sz / max_size).sqrt()
            };
            let r = ratio * (max_d / 2.0);
            if r > 0.5 && !ser.area_no_fill {
                canvas.fill_circle(px, py, r, color);
                // Close-enough bubble3D: same 2D position and size, plus a
                // simple highlight. Not a view3d projection and not a unique
                // official lighting lock.
                if chart.other.as_ref().is_some_and(|o| o.bubble_3d) && r > 1.5 {
                    let mix =
                        |c: u8, amt: f64| ((c as f64) * (1.0 - amt) + 255.0 * amt).round() as u8;
                    let hi = [
                        mix(color[0], 0.55),
                        mix(color[1], 0.55),
                        mix(color[2], 0.55),
                    ];
                    canvas.fill_circle(px - r * 0.28, py - r * 0.30, r * 0.42, hi);
                    canvas.fill_circle(px - r * 0.25, py - r * 0.32, r * 0.16, [255, 255, 255]);
                }
            }
            if ser.value_label.is_some() {
                // Official PowerPoint typo: showVal alone paints the y
                // value. showVal+showBubbleSize paints "y size" with a
                // single space. showBubbleSize alone is typo-identical
                // to no labels and is not invented here.
                let Some(mut text) = point_label_text(chart, ser, i, y, None) else {
                    continue;
                };
                if ser.label_show_val && ser.label_show_bubble_size {
                    if let Some(sz_text) = value_label_text(sz) {
                        if !text.is_empty() {
                            text.push(' ');
                        }
                        text.push_str(&sz_text);
                    }
                }
                let key = ser
                    .label_show_legend_key
                    .then_some(series_label_color(chart, ser, i));
                let h = value_label_height(font, gdi.as_ref(), label_px);
                let pad = canvas.dpi.pt_to_px_font(4.0);
                let w =
                    label_block_width(canvas, font, gdi.as_ref(), &text, label_px, key.is_some());
                // Official-like bubble dLblPos reuses the scatter label
                // sides. Close-enough; size text is unchanged. Excel
                // leftover still rejects non-default positions.
                let (lx, top) = match ser.value_label {
                    Some(ValueLabel::Top) => (px - w / 2.0, py - r - pad - h),
                    Some(ValueLabel::Bottom) => (px - w / 2.0, py + r + pad),
                    Some(ValueLabel::Left) => (px - r - pad - w, py - h / 2.0),
                    Some(ValueLabel::Center) => (px - w / 2.0, py - h / 2.0),
                    _ => (px + r + pad, py - h / 2.0),
                };
                draw_label_block(canvas, font, gdi.as_ref(), &text, lx, top, label_px, key);
            }
        }
    }
    finish_frame(
        canvas,
        chart,
        font,
        gdi.as_ref(),
        label_px,
        &title_lines,
        title_px,
        title_top,
        title_face.as_ref(),
        &plot,
        host,
        true,
    )?;
    Ok(())
}

pub(super) fn paint_stock(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    if chart.series.len() != 3 && chart.series.len() != 4 {
        return Err(unsupported());
    }
    let (plot, font_bits) = cartesian_frame(canvas, chart, font, host)?;
    let (font, gdi, label_px, title_lines, title_px, title_top, title_face) = font_bits;
    let budget = axis::interval_budget_dpi(canvas.h, 12.0, canvas.dpi);
    let scale = axis::scale(&chart.series, chart.axis, budget)?;
    let n = chart
        .series
        .iter()
        .map(|s| s.values.len())
        .max()
        .unwrap_or(0)
        .max(chart.categories.len())
        .max(1);
    draw_val_grid_y_only(
        canvas,
        chart,
        &plot,
        &scale,
        font,
        gdi.as_ref(),
        label_px,
        n,
        true,
    );
    let ohlc = chart.series.len() == 4;
    let (open, high, low, close) = if ohlc {
        (
            Some(&chart.series[0]),
            &chart.series[1],
            &chart.series[2],
            &chart.series[3],
        )
    } else {
        (None, &chart.series[0], &chart.series[1], &chart.series[2])
    };
    let stem = [60, 60, 60];
    const UP_BAR_FILL: [u8; 3] = [255, 255, 255];
    const DOWN_BAR_FILL: [u8; 3] = [0, 0, 0];
    let slot = plot.w / n.max(1) as f64;
    let bar_w = slot / (1.0 + chart.gap_width / 100.0);
    for i in 0..n {
        let x = cat_center(i, n, &plot);
        let Some(h) = high.values.get(i).copied().flatten() else {
            continue;
        };
        let Some(l) = low.values.get(i).copied().flatten() else {
            continue;
        };
        if !h.is_finite() || !l.is_finite() {
            continue;
        }
        let y_h = y_map(
            h,
            scale.min,
            scale.max,
            &plot,
            scale.log_base,
            scale.reversed,
        );
        let y_l = y_map(
            l,
            scale.min,
            scale.max,
            &plot,
            scale.log_base,
            scale.reversed,
        );
        canvas.stroke_segment(x, y_h, x, y_l, 1.25, stem);
        if ohlc {
            if let (Some(open), Some(o), Some(c)) = (
                open,
                open.and_then(|s| s.values.get(i).copied().flatten()),
                close.values.get(i).copied().flatten(),
            ) {
                let _ = open;
                if o.is_finite() && c.is_finite() && (c - o).abs() > 1e-12 {
                    let y_o = y_map(
                        o,
                        scale.min,
                        scale.max,
                        &plot,
                        scale.log_base,
                        scale.reversed,
                    );
                    let y_c = y_map(
                        c,
                        scale.min,
                        scale.max,
                        &plot,
                        scale.log_base,
                        scale.reversed,
                    );
                    let top = y_o.min(y_c);
                    let bot = y_o.max(y_c);
                    let left = x - bar_w / 2.0;
                    let right = left + bar_w;
                    let fill = if c >= o { UP_BAR_FILL } else { DOWN_BAR_FILL };
                    canvas.fill_rect(
                        left.round() as i32,
                        top.round() as i32,
                        right.round() as i32,
                        bot.round() as i32,
                        fill,
                    );
                    canvas.stroke_segment(left, top, right, top, 1.0, stem);
                    canvas.stroke_segment(right, top, right, bot, 1.0, stem);
                    canvas.stroke_segment(right, bot, left, bot, 1.0, stem);
                    canvas.stroke_segment(left, bot, left, top, 1.0, stem);
                }
            }
            continue;
        }
        if let Some(c) = close.values.get(i).copied().flatten() {
            if c.is_finite() {
                let y_c = y_map(
                    c,
                    scale.min,
                    scale.max,
                    &plot,
                    scale.log_base,
                    scale.reversed,
                );
                let color = close.color.unwrap_or(chart.accents[close.slot % 6]);
                paint_marker(
                    canvas,
                    if matches!(close.marker, MarkerKind::None) {
                        MarkerKind::Shaped {
                            symbol: MarkerSymbol::Circle,
                            size: canvas.dpi.pt_to_px_font(5.0),
                        }
                    } else {
                        close.marker
                    },
                    x,
                    y_c,
                    close.marker_color.unwrap_or(color),
                );
            }
        }
    }
    let pad = canvas.dpi.pt_to_px_font(6.0);
    for ser in &chart.series {
        if ser.value_label.is_none() {
            continue;
        }
        for i in 0..n {
            let Some(value) = ser.values.get(i).copied().flatten() else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let Some(text) = point_label_text(chart, ser, i, value, None) else {
                continue;
            };
            let key = ser
                .label_show_legend_key
                .then_some(series_label_color(chart, ser, i));
            let h = value_label_height(font, gdi.as_ref(), label_px);
            let x = cat_center(i, n, &plot);
            let y = y_map(
                value,
                scale.min,
                scale.max,
                &plot,
                scale.log_base,
                scale.reversed,
            );
            draw_label_block(
                canvas,
                font,
                gdi.as_ref(),
                &text,
                x + pad,
                y - h / 2.0,
                label_px,
                key,
            );
        }
    }
    finish_frame(
        canvas,
        chart,
        font,
        gdi.as_ref(),
        label_px,
        &title_lines,
        title_px,
        title_top,
        title_face.as_ref(),
        &plot,
        host,
        true,
    )?;
    Ok(())
}

fn cat_center(i: usize, n: usize, plot: &Rect) -> f64 {
    let slot = plot.w / n.max(1) as f64;
    plot.x + slot * (i as f64 + 0.5)
}

pub(super) fn paint_surface_top(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let (plot, font_bits) = cartesian_frame(canvas, chart, font, host)?;
    let (font, gdi, label_px, title_lines, title_px, title_top, title_face) = font_bits;
    let budget = axis::interval_budget_dpi(canvas.h, 12.0, canvas.dpi);
    let scale = axis::scale(&chart.series, chart.axis, budget)?;
    let n_cat = chart
        .categories
        .len()
        .max(
            chart
                .series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(0),
        )
        .max(1);
    let n_ser = chart.series.len().max(1);
    // Vertex grid: categories along X, series along Y (series 0 at the bottom).
    let vx: Vec<f64> = (0..n_cat)
        .map(|i| {
            if n_cat == 1 {
                plot.x + plot.w / 2.0
            } else {
                plot.x + plot.w * (i as f64) / (n_cat as f64 - 1.0)
            }
        })
        .collect();
    let vy: Vec<f64> = (0..n_ser)
        .map(|j| {
            if n_ser == 1 {
                plot.y + plot.h / 2.0
            } else {
                plot.y + plot.h - plot.h * (j as f64) / (n_ser as f64 - 1.0)
            }
        })
        .collect();
    let val = |j: usize, i: usize| -> f64 {
        chart
            .series
            .get(j)
            .and_then(|s| s.values.get(i).copied().flatten())
            .unwrap_or(scale.min)
    };
    if n_cat >= 2 && n_ser >= 2 {
        for j in 0..n_ser - 1 {
            for i in 0..n_cat - 1 {
                let a = (vx[i], vy[j], val(j, i));
                let b = (vx[i + 1], vy[j], val(j, i + 1));
                let c = (vx[i + 1], vy[j + 1], val(j + 1, i + 1));
                let d = (vx[i], vy[j + 1], val(j + 1, i));
                if chart.wireframe {
                    let ink = [80, 80, 80];
                    canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.0, ink);
                    canvas.stroke_segment(b.0, b.1, c.0, c.1, 1.0, ink);
                    canvas.stroke_segment(c.0, c.1, d.0, d.1, 1.0, ink);
                    canvas.stroke_segment(d.0, d.1, a.0, a.1, 1.0, ink);
                } else {
                    // Close-enough: two triangles, each a solid major-unit band
                    // of the average of its vertices.
                    fill_band_tri(canvas, a, b, c, &scale);
                    fill_band_tri(canvas, a, c, d, &scale);
                }
            }
        }
    }
    // Outline.
    canvas.stroke_segment(plot.x, plot.y, plot.x + plot.w, plot.y, 1.0, [80, 80, 80]);
    canvas.stroke_segment(
        plot.x + plot.w,
        plot.y,
        plot.x + plot.w,
        plot.y + plot.h,
        1.0,
        [80, 80, 80],
    );
    canvas.stroke_segment(
        plot.x + plot.w,
        plot.y + plot.h,
        plot.x,
        plot.y + plot.h,
        1.0,
        [80, 80, 80],
    );
    canvas.stroke_segment(plot.x, plot.y + plot.h, plot.x, plot.y, 1.0, [80, 80, 80]);
    for (i, name) in chart.categories.iter().enumerate().take(n_cat) {
        let w = text_width(font, gdi.as_ref(), name, label_px);
        draw_text(
            canvas,
            font,
            gdi.as_ref(),
            name,
            vx[i] - w / 2.0,
            plot.y + plot.h + canvas.dpi.scale_f(4.0),
            label_px,
            [0, 0, 0],
        );
    }
    for (j, ser) in chart.series.iter().enumerate().take(n_ser) {
        draw_text(
            canvas,
            font,
            gdi.as_ref(),
            &ser.name,
            plot.x + plot.w + canvas.dpi.scale_f(4.0),
            vy[j] - text_height(font, label_px) / 2.0,
            label_px,
            [0, 0, 0],
        );
    }
    draw_surface_band_legend(canvas, chart, font, gdi.as_ref(), label_px, &scale);
    finish_frame(
        canvas,
        chart,
        font,
        gdi.as_ref(),
        label_px,
        &title_lines,
        title_px,
        title_top,
        title_face.as_ref(),
        &plot,
        host,
        false,
    )?;
    Ok(())
}

fn fill_band_tri(
    canvas: &mut Canvas,
    a: (f64, f64, f64),
    b: (f64, f64, f64),
    c: (f64, f64, f64),
    scale: &axis::Scale,
) {
    let avg = (a.2 + b.2 + c.2) / 3.0;
    canvas.fill_polygon(
        &[(a.0, a.1), (b.0, b.1), (c.0, c.1)],
        band_color(avg, scale),
    );
}

fn band_color(v: f64, scale: &axis::Scale) -> [u8; 3] {
    // Close-enough Excel-like surface bands; not a unique official palette.
    let step = if scale.major.abs() > 1e-12 {
        scale.major.abs()
    } else {
        ((scale.max - scale.min).abs() / 4.0).max(1.0)
    };
    let idx = ((v - scale.min) / step).floor().max(0.0) as usize;
    const BANDS: [[u8; 3]; 4] = [[47, 84, 150], [237, 125, 49], [84, 130, 53], [68, 158, 191]];
    BANDS[idx.min(BANDS.len() - 1)]
}

fn draw_surface_band_legend(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    scale: &axis::Scale,
) {
    let step = if scale.major.abs() > 1e-12 {
        scale.major.abs()
    } else {
        ((scale.max - scale.min).abs() / 4.0).max(1.0)
    };
    let mut bands = Vec::new();
    let mut v = scale.max;
    while v - step > scale.min - 1e-9 && bands.len() < 8 {
        let lo = (v - step).max(scale.min);
        bands.push((lo, v));
        v -= step;
    }
    if bands.is_empty() {
        bands.push((scale.min, scale.max));
    }
    let x = canvas.w as f64 - canvas.dpi.scale_f(70.0);
    let mut y = canvas.dpi.scale_f(36.0);
    let sw = canvas.dpi.scale_f(10.0);
    for (lo, hi) in bands {
        let mid = (lo + hi) * 0.5;
        canvas.fill_rect(
            x as i32,
            y as i32,
            (x + sw) as i32,
            (y + sw) as i32,
            band_color(mid, scale),
        );
        let label = format!("{:.0}-{:.0}", lo, hi);
        draw_text(
            canvas,
            font,
            gdi,
            &label,
            x + sw + canvas.dpi.scale_f(4.0),
            y,
            label_px,
            [0, 0, 0],
        );
        y += canvas.dpi.scale_f(18.0);
    }
    let _ = chart;
}

type FontBits<'a> = (
    Option<&'a Font>,
    Option<super::super::chart_gdi::Face>,
    f32,
    Vec<String>,
    f32,
    f64,
    Option<super::super::chart_gdi::Face>,
);

fn cartesian_frame<'a>(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&'a Font>,
    host: ChartHost,
) -> Result<(Rect, FontBits<'a>), Error> {
    let legend_layout = legend::Layout::new(canvas, chart, font)?;
    let label_px = canvas.dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
    let title_px = title_face_px(chart.title_typo.as_ref(), canvas.dpi, label_px);
    let title_face = chart
        .title
        .as_ref()
        .and_then(|_| open_title_face(chart.title_typo.as_ref(), title_px, canvas.dpi));
    let title_lines = title_lines_for(
        chart.title.as_deref(),
        font,
        title_face.as_ref(),
        gdi.as_ref(),
        title_px,
        canvas,
    );
    let title_top = canvas.dpi.scale_f(4.0);
    let mut plot_y = if chart.title.is_some() {
        titled_plot_y(
            canvas.dpi,
            host,
            title_face.as_ref(),
            gdi.as_ref(),
            font,
            label_px,
            title_lines.len(),
        )
    } else {
        canvas.plot_leading(INSET_TOP)
    };
    let inset_right = legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi)
        .max(canvas.dpi.scale_px(48));
    let mut plot_x = canvas.dpi.scale_px(36);
    let mut plot_r = canvas.w as i32 - inset_right;
    let mut plot_b = canvas.h as i32 - canvas.plot_trailing(INSET_BOTTOM + 8);
    if !chart.legend_spec.legacy {
        let reserve = legend_layout.reserve();
        plot_x += reserve[0];
        plot_y += reserve[1];
        plot_r = canvas.w as i32 - 1 - canvas.plot_leading(INSET_TOP) - reserve[2];
        plot_b -= reserve[3];
    }
    if plot_r - plot_x < 16 || plot_b - plot_y < 16 {
        return Err(unsupported());
    }
    let plot = Rect {
        x: f64::from(plot_x),
        y: f64::from(plot_y),
        w: f64::from(plot_r - plot_x),
        h: f64::from(plot_b - plot_y),
    };
    if let Some(fill) = canvas.plot_fill.clone() {
        canvas.paint_fractional_plot(&plot, fill)?;
    }
    Ok((
        plot,
        (
            font,
            gdi,
            label_px,
            title_lines,
            title_px,
            title_top,
            title_face,
        ),
    ))
}

fn finish_frame(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    title_lines: &[String],
    title_px: f32,
    title_top: f64,
    title_face: Option<&super::super::chart_gdi::Face>,
    plot: &Rect,
    host: ChartHost,
    draw_right_legend: bool,
) -> Result<(), Error> {
    if !title_lines.is_empty() {
        let face = title_face.or(gdi);
        draw_chart_title(canvas, font, face, title_lines, title_px, title_top);
    }
    if draw_right_legend && chart.legend.is_some() {
        let inset_right = legend_right_inset(chart, font, gdi, label_px, canvas.dpi);
        let legend_plot_r = canvas.w as i32 - inset_right;
        draw_legend(canvas, chart, font, gdi, label_px, legend_plot_r)?;
    }
    if matches!(host, ChartHost::Excel) {
        canvas.finish_excel_frame(Some(plot));
    } else {
        canvas.finish_slide_frame_lines(Some(plot));
    }
    Ok(())
}

fn draw_val_grid(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    x_scale: &axis::Scale,
    y_scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
) {
    draw_val_grid_y_only(
        canvas,
        chart,
        plot,
        y_scale,
        font,
        gdi,
        label_px,
        0,
        !x_scale.deleted,
    );
    let xt = tick_values(x_scale.min, x_scale.max, x_scale.major);
    for t in &xt {
        let x = x_map(*t, x_scale.min, x_scale.max, plot, x_scale.reversed);
        canvas.stroke_segment(x, plot.y, x, plot.y + plot.h, 1.0, [220, 220, 220]);
        if x_scale.value_labels_visible() {
            let s = fmt_tick_with(*t, x_scale.tick_format);
            let w = text_width(font, gdi, &s, label_px);
            draw_text(
                canvas,
                font,
                gdi,
                &s,
                x - w / 2.0,
                plot.y + plot.h + canvas.dpi.scale_f(3.0),
                label_px,
                [0, 0, 0],
            );
        }
    }
}

fn draw_val_grid_y_only(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    n_cat: usize,
    draw_horizontal_axis: bool,
) {
    let hide_val = !scale.value_labels_visible();
    let ticks = tick_values(scale.min, scale.max, scale.major);
    for t in &ticks {
        let y = y_map(
            *t,
            scale.min,
            scale.max,
            plot,
            scale.log_base,
            scale.reversed,
        );
        if chart.grid {
            canvas.stroke_segment(plot.x, y, plot.x + plot.w, y, 1.0, [200, 200, 200]);
        }
        if !hide_val {
            let s = fmt_tick_with(*t, scale.tick_format);
            let w = text_width(font, gdi, &s, label_px);
            draw_text(
                canvas,
                font,
                gdi,
                &s,
                plot.x - w - canvas.dpi.scale_f(6.0),
                y - text_height(font, label_px) / 2.0,
                label_px,
                [0, 0, 0],
            );
        }
    }
    if !scale.deleted {
        canvas.stroke_segment(plot.x, plot.y, plot.x, plot.y + plot.h, 1.0, [0, 0, 0]);
    }
    if draw_horizontal_axis {
        canvas.stroke_segment(
            plot.x,
            plot.y + plot.h,
            plot.x + plot.w,
            plot.y + plot.h,
            1.0,
            [0, 0, 0],
        );
    }
    if n_cat > 0 {
        for i in 0..n_cat {
            let x = cat_center(i, n_cat, plot);
            if let Some(name) = chart.categories.get(i) {
                let w = text_width(font, gdi, name, label_px);
                draw_text(
                    canvas,
                    font,
                    gdi,
                    name,
                    x - w / 2.0,
                    plot.y + plot.h + canvas.dpi.scale_f(4.0),
                    label_px,
                    [0, 0, 0],
                );
            }
        }
    }
}

pub(super) fn excel_serial_ymd(serial: f64) -> Option<(i32, u32, u32)> {
    if !serial.is_finite() || serial < 1.0 {
        return None;
    }
    // 1900 date system. Excel serial 25569 is 1970-01-01 (Unix day 0).
    // The formula holds for serials >= 61 (after Excel's fake 1900-02-29).
    // Close-enough for daily stock labels; not a unique official date-axis lock.
    let days = serial.floor() as i64;
    civil_from_days(days - 25569)
}

fn civil_from_days(z: i64) -> Option<(i32, u32, u32)> {
    // Howard Hinnant civil_from_days (Unix day 0 = 1970-01-01).
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    if y < 0 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y as i32, m as u32, d as u32))
}

pub(super) fn format_excel_date(serial: f64) -> String {
    match excel_serial_ymd(serial) {
        Some((y, m, d)) => format!("{y:04}-{m:02}-{d:02}"),
        None => format!("{serial:.0}"),
    }
}
