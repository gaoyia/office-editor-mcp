// Close-enough painters for official-like F25 chart types that Office can
// Chart.Export: doughnutChart, ofPieChart (pie of pie), radarChart
// (standard / marker / filled), bubbleChart (2D and bubble3D), stockChart (HLC + hiLowLines),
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
    let dpi = canvas.dpi;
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
    let em = text_height(font, label_px).max(gdi.as_ref().map_or(0.0, |f| f.em_box()));
    // Plot region (COM PlotArea outer): 7 pt left, title-aware top, 10 pt
    // above the chart bottom, and the legend-limited right edge (2.54 pt
    // past the cartesian inside plot) or 10 pt from the right without a
    // legend. Checked on 427x247 and 355x427 pt charts with and without
    // title / legend.
    let rx0 = dpi.pt_to_px_font(7.0);
    let ry0 = plot.y;
    let rx1 = if chart.legend.is_some() {
        plot.x + plot.w + dpi.pt_to_px_font(2.54)
    } else {
        f64::from(canvas.w) - dpi.pt_to_px_font(10.0)
    };
    let ry1 = f64::from(canvas.h) - dpi.pt_to_px_font(10.0);
    let (rw, rh) = ((rx1 - rx0).max(1.0), (ry1 - ry0).max(1.0));
    // The radar square leaves a category-label band on each side: the
    // label line (0.918 em, measured 10.08 pt at 9 pt Calibri) vertically
    // and the widest category label plus 0.84 pt horizontally. COM
    // PlotArea.InsideWidth == InsideHeight == that square.
    let by = em * 0.918;
    let widest = (0..n_cat)
        .filter_map(|i| chart.categories.get(i))
        .map(|name| text_width(font, gdi.as_ref(), name, label_px))
        .fold(0.0, f64::max);
    let bx = widest + dpi.pt_to_px_font(0.84);
    let side = (rw - 2.0 * bx).min(rh - 2.0 * by).max(8.0);
    let r_max = side / 2.0;
    let cx = rx0 + rw / 2.0;
    let cy = ry0 + rh / 2.0;
    // Major unit budget uses the radius before the horizontal label band
    // (long category names shrink the square but keep the 0..9 step 1 scale).
    let r_scale = rw.min(rh - 2.0 * by) / 2.0;
    let budget = axis::interval_budget_span(r_scale, em, 1.0);
    let mut scale = axis::scale(&chart.series, chart.axis, budget)?;
    let values: Vec<Option<f64>> = chart
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .collect();
    fit_auto_scale(&mut scale, chart.axis, &values, budget);
    let span = (scale.max - scale.min).max(1e-12);
    let ticks = tick_values(scale.min, scale.max, scale.major);
    let r_of = |v: f64| ((v - scale.min) / span * r_max).clamp(0.0, r_max);
    if chart.grid {
        let grid = super::paint::axis_ink(chart.val_grid_line.as_ref());
        for t in &ticks {
            let r = r_of(*t);
            if r <= 0.0 {
                continue;
            }
            for w in 0..n_cat {
                let a = radar_point(cx, cy, r, w, n_cat);
                let b = radar_point(cx, cy, r, (w + 1) % n_cat, n_cat);
                canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.0, grid);
            }
        }
    }
    // Spokes only for catAx majorGridlines (none by default).
    if chart.cat_grid {
        let ink = super::paint::axis_ink(chart.cat_grid_line.as_ref());
        for i in 0..n_cat {
            let outer = radar_point(cx, cy, r_max, i, n_cat);
            canvas.stroke_segment(cx, cy, outer.0, outer.1, 1.0, ink);
        }
    }
    let radar_style = chart
        .other
        .as_ref()
        .map(|spec| spec.radar_style)
        .unwrap_or(RadarStyle::Marker);
    let mut all_pts = Vec::new();
    for ser in &chart.series {
        let mut pts = Vec::new();
        for i in 0..n_cat {
            let v = ser.values.get(i).copied().flatten().unwrap_or(scale.min);
            pts.push(radar_point(cx, cy, r_of(v), i, n_cat));
        }
        all_pts.push(pts);
    }
    for (ser, pts) in chart.series.iter().zip(&all_pts) {
        let color = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        if radar_style == RadarStyle::Filled {
            // Official filled radar: opaque polygon, no outline, later
            // series on top.
            if pts.len() >= 3 && !ser.area_no_fill {
                canvas.fill_polygon(pts, color);
            }
            continue;
        }
        if ser.line_visible && ser.line_width > 0.0 && pts.len() >= 2 {
            let mut ring = pts.clone();
            ring.push(pts[0]);
            if ring.len() >= 3 {
                ring.push(pts[1]);
            }
            super::paint::stroke_run_style(
                canvas,
                &ring,
                super::stroke::Style {
                    width: ser.line_width,
                    cap: ser.line_cap,
                },
                color,
            );
        }
        if radar_style == RadarStyle::Marker {
            for p in pts {
                paint_marker(
                    canvas,
                    ser.marker,
                    p.0,
                    p.1,
                    ser.marker_color.unwrap_or(color),
                );
            }
        }
    }
    // Official Excel Chart.Export draws radar valAx minor tick marks on every
    // spoke at each minor unit (outside = left of the outward spoke, as on the
    // vertical first spoke), over the series (filled radar too); major tick
    // marks paint nothing visible.
    let minor = chart.val_ticks.y.minor;
    if minor != TickMark::None && !scale.deleted && scale.minor > 0.0 {
        let arm = f64::from(dpi.scale_px(VAL_MINOR_ARM));
        let (out, inside) = minor.arms(1, 1);
        let (out, inside) = (arm * f64::from(out), arm * f64::from(inside));
        let steps = ((scale.max - scale.min) / scale.minor + 1e-9).floor() as usize;
        for i in 0..n_cat {
            let outer = radar_point(cx, cy, r_max, i, n_cat);
            let (dx, dy) = (
                (outer.0 - cx) / r_max.max(1e-9),
                (outer.1 - cy) / r_max.max(1e-9),
            );
            let (nx, ny) = (dy, -dx);
            for k in 1..=steps.min(5000) {
                let r = r_of(scale.min + k as f64 * scale.minor);
                let (px, py) = (cx + dx * r, cy + dy * r);
                canvas.stroke_segment(
                    px + nx * out,
                    py + ny * out,
                    px - nx * inside,
                    py - ny * inside,
                    1.0,
                    [0, 0, 0],
                );
            }
        }
    }
    // Category labels outside each vertex: centred above (below) the top
    // (bottom) vertex, otherwise beside it and vertically centred.
    let gap = dpi.pt_to_px_font(4.0);
    let th = text_height(font, label_px);
    for i in 0..n_cat {
        let Some(name) = chart.categories.get(i) else {
            continue;
        };
        let (vx, vy) = radar_point(cx, cy, r_max, i, n_cat);
        let w = text_width(font, gdi.as_ref(), name, label_px);
        let deg = 360.0 * (i as f64) / (n_cat as f64);
        let (lx, ly) = if deg.abs() < 1e-6 {
            (vx - w / 2.0, vy - gap - th)
        } else if (deg - 180.0).abs() < 1e-6 {
            (vx - w / 2.0, vy + gap)
        } else if deg < 180.0 {
            (vx + gap, vy - th / 2.0)
        } else {
            (vx - gap - w, vy - th / 2.0)
        };
        draw_text(
            canvas,
            font,
            gdi.as_ref(),
            name,
            lx,
            ly,
            label_px,
            [0, 0, 0],
        );
    }
    if scale.value_labels_visible() {
        for t in &ticks {
            let r = r_of(*t);
            let s = fmt_tick_with(*t, scale.tick_format);
            let w = text_width(font, gdi.as_ref(), &s, label_px);
            draw_text(
                canvas,
                font,
                gdi.as_ref(),
                &s,
                cx - w - dpi.pt_to_px_font(4.0),
                cy - r - th / 2.0,
                label_px,
                [0, 0, 0],
            );
        }
    }
    for (ser, pts) in chart.series.iter().zip(&all_pts) {
        if ser.value_label.is_none() {
            continue;
        }
        let pad = dpi.pt_to_px_font(6.0);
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
    let region = Rect {
        x: cx - r_max,
        y: cy - r_max,
        w: side,
        h: side,
    };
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
        &region,
        host,
        true,
    )?;
    Ok(())
}

/// Official radar auto axis: no headroom step and no 4..8 interval
/// preference. The smallest 1-2-5 step whose 0-anchored range holds the
/// values within the budget wins: max 9 -> 0..10/2 at r 94 pt and 0..9/1 at
/// r 140 pt, max 8 -> 0..8/1, max 40 -> 0..40/5. Explicit min/max/major or
/// log keep the regular scale. (Bubble axes do not follow this: official
/// 1.3..10.0 extents still give 0..12/2.)
fn fit_auto_scale(scale: &mut axis::Scale, spec: axis::Spec, values: &[Option<f64>], budget: i32) {
    if spec.min.is_some() || spec.max.is_some() || spec.major.is_some() || spec.log_base.is_some() {
        return;
    }
    let (lo, hi) = values
        .iter()
        .copied()
        .flatten()
        .filter(|v| v.is_finite())
        .fold((0.0_f64, 0.0_f64), |(a, b), v| (a.min(v), b.max(v)));
    if hi <= lo {
        return;
    }
    let exp = (hi - lo).log10().floor() as i32;
    for mag in (exp - 2)..=(exp + 1) {
        for nice in [1.0, 2.0, 5.0] {
            let step = nice * 10f64.powi(mag);
            let a = (lo / step + 1e-9).floor() * step;
            let b = (hi / step - 1e-9).ceil() * step;
            let n = ((b - a) / step).round() as i32;
            if n >= 1 && n <= budget {
                scale.min = a;
                scale.max = b;
                scale.major = step;
                scale.minor = spec.minor.unwrap_or(step / 5.0);
                return;
            }
        }
    }
}

fn radar_point(cx: f64, cy: f64, r: f64, i: usize, n: usize) -> (f64, f64) {
    // First category at 12 o'clock, clockwise.
    let deg = 360.0 * (i as f64) / (n as f64);
    let a = deg.to_radians();
    (cx + a.sin() * r, cy - a.cos() * r)
}

/// Bubble radius in px per series point (0 when not painted).
///
/// Excel sizes bubbles from the plot area's outer rect (inside plot plus the
/// axis-label bands): largest diameter = (min(outer w, outer h) + 12 pt) *
/// 3b / (3b + 1000), b = bubbleScale; area (or width) scales with size.
/// From COM Point.Width across bubbleScale 25..300 and charts 245..427 pt
/// wide by 145..495 pt tall, with and without title and legend. It does not
/// depend on axis min/max or the inside-plot size.
pub(super) fn bubble_radii(
    canvas: &Canvas,
    chart: &ColumnChart,
    spec: &OtherSpec,
    plot: &Rect,
) -> Vec<Vec<f64>> {
    let dpi = canvas.dpi;
    let outer_w = plot.x + plot.w + dpi.pt_to_px_font(2.54) - dpi.pt_to_px_font(7.0);
    let outer_h = f64::from(canvas.h) - dpi.pt_to_px_font(10.0) - plot.y + dpi.pt_to_px_font(0.1);
    let b = spec.bubble_scale.max(0.0);
    let d_max =
        (outer_w.min(outer_h) + dpi.pt_to_px_font(12.0)).max(0.0) * 3.0 * b / (3.0 * b + 1000.0);
    let max_size = chart
        .series
        .iter()
        .flat_map(|s| s.bubble_sizes.iter().copied())
        .flatten()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0_f64, f64::max);
    chart
        .series
        .iter()
        .map(|ser| {
            let n = ser
                .values
                .len()
                .max(ser.x_values.len())
                .max(ser.bubble_sizes.len());
            (0..n)
                .map(|i| match ser.bubble_sizes.get(i).copied().flatten() {
                    Some(sz) if sz.is_finite() && sz > 0.0 && max_size > 0.0 => {
                        let ratio = if spec.bubble_size_width {
                            sz / max_size
                        } else {
                            (sz / max_size).sqrt()
                        };
                        ratio * d_max / 2.0
                    }
                    _ => 0.0,
                })
                .collect()
        })
        .collect()
}

/// Axis-scale inputs for a bubble chart: each bubble contributes its centre
/// plus/minus its radius in data units on the current plot, so auto axes
/// grow to hold the bubbles (official 0..9 data with bubbles -> 0..12).
pub(super) fn bubble_extents(
    canvas: &Canvas,
    chart: &ColumnChart,
    spec: &OtherSpec,
    plot: &Rect,
    x_scale: &axis::Scale,
    y_scale: &axis::Scale,
) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let radii = bubble_radii(canvas, chart, spec, plot);
    let yspan = (y_scale.max - y_scale.min).max(1e-12);
    let xspan = (x_scale.max - x_scale.min).max(1e-12);
    let linear_y = y_scale.log_base.is_none();
    let linear_x = x_scale.log_base.is_none();
    let mut ys = Vec::new();
    let mut xs = Vec::new();
    for (ser, rs) in chart.series.iter().zip(&radii) {
        let n = ser.values.len().max(ser.x_values.len());
        for i in 0..n {
            let x = ser.x_values.get(i).copied().flatten();
            let y = ser.values.get(i).copied().flatten();
            let r = rs.get(i).copied().unwrap_or(0.0);
            if let Some(y) = y {
                let dy = if linear_y {
                    r / plot.h.max(1.0) * yspan
                } else {
                    0.0
                };
                ys.push(Some(y - dy));
                ys.push(Some(y + dy));
            }
            if let Some(x) = x {
                let dx = if linear_x {
                    r / plot.w.max(1.0) * xspan
                } else {
                    0.0
                };
                xs.push(Some(x - dx));
                xs.push(Some(x + dx));
            }
        }
    }
    (ys, xs)
}

/// Official bubble3D shading, fitted on Chart.Export pixels of two lone
/// bubbles: light from upper left (-0.2, -0.3, 0.93), colour =
/// base * (0.45 + 0.58 d) + white * 0.28 d^16 with d the Lambert term.
/// Close-enough (rms about 12 levels); the darker rim reflection is not drawn.
fn fill_bubble_3d(canvas: &mut Canvas, cx: f64, cy: f64, r: f64, base: [u8; 3]) {
    let (lx, ly, lz) = (-0.2_f64, -0.3_f64, 0.93_f64);
    let min_x = (cx - r - 1.0).floor() as i32;
    let max_x = (cx + r + 1.0).ceil() as i32;
    let min_y = (cy - r - 1.0).floor() as i32;
    let max_y = (cy + r + 1.0).ceil() as i32;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = f64::from(x) + 0.5;
            let py = f64::from(y) + 0.5;
            let dist = (px - cx).hypot(py - cy);
            let cov = super::canvas::coverage(dist, r);
            if cov == 0 {
                continue;
            }
            let u = ((px - cx) / r).clamp(-1.0, 1.0);
            let v = ((py - cy) / r).clamp(-1.0, 1.0);
            let w = (1.0 - u * u - v * v).max(0.0).sqrt();
            let d = (u * lx + v * ly + w * lz).clamp(0.0, 1.0);
            let spec = 0.28 * 255.0 * d.powi(16);
            let ch = |c: u8| {
                (f64::from(c) * (0.45 + 0.58 * d) + spec)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            canvas.blend(x, y, [ch(base[0]), ch(base[1]), ch(base[2])], cov);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_bubbles(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    spec: &OtherSpec,
    plot: &Rect,
    x_scale: &axis::Scale,
    y_scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
) {
    let radii = bubble_radii(canvas, chart, spec, plot);
    for (ser, rs) in chart.series.iter().zip(&radii) {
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
            let px = x_map(x, x_scale.min, x_scale.max, plot, x_scale.reversed);
            let py = y_map(
                y,
                y_scale.min,
                y_scale.max,
                plot,
                y_scale.log_base,
                y_scale.reversed,
            );
            let r = rs.get(i).copied().unwrap_or(0.0);
            if r > 0.5 && !ser.area_no_fill {
                if spec.bubble_3d && r > 1.5 {
                    fill_bubble_3d(canvas, px, py, r, color);
                } else {
                    canvas.fill_circle(px, py, r, color);
                }
            }
            if ser.value_label.is_none() {
                continue;
            }
            // showVal paints y; showVal + showBubbleSize "y size". Excel
            // showBubbleSize alone (official, omitted flag) paints the size.
            let sz_text = value_label_text(sz);
            let mut text = point_label_text(chart, ser, i, y, None).unwrap_or_default();
            if ser.label_show_bubble_size {
                if let Some(s) = sz_text {
                    if ser.label_show_val {
                        if !text.is_empty() {
                            text.push(' ');
                        }
                        text.push_str(&s);
                    } else if text.is_empty() {
                        text = s;
                    }
                }
            }
            if text.is_empty() {
                continue;
            }
            let key = ser
                .label_show_legend_key
                .then_some(series_label_color(chart, ser, i));
            let h = value_label_height(font, gdi, label_px);
            let pad = canvas.dpi.pt_to_px_font(4.0);
            let w = label_block_width(canvas, font, gdi, &text, label_px, key.is_some());
            let (lx, top) = match ser.value_label {
                Some(ValueLabel::Top) => (px - w / 2.0, py - r - pad - h),
                Some(ValueLabel::Bottom) => (px - w / 2.0, py + r + pad),
                Some(ValueLabel::Left) => (px - r - pad - w, py - h / 2.0),
                Some(ValueLabel::Center) => (px - w / 2.0, py - h / 2.0),
                _ => (px + r + pad, py - h / 2.0),
            };
            draw_label_block(canvas, font, gdi, &text, lx, top, label_px, key);
        }
    }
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
                // Close tick: short horizontal bar centered on the hi-low stem.
                let tick = (slot * 0.22).clamp(
                    canvas.dpi.pt_to_px_font(3.0),
                    canvas.dpi.pt_to_px_font(7.0),
                );
                let color = close
                    .marker_color
                    .or(close.color)
                    .unwrap_or(chart.accents[close.slot % 6]);
                canvas.stroke_segment(x - tick, y_c, x + tick, y_c, 1.5, color);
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
                // Cell split: pick the diagonal whose endpoint values are
                // closer (flatter ridge), so iso-bands form diamond facets
                // when a peak sits near a cell corner.
                let diag_ac = (a.2 - c.2).abs();
                let diag_bd = (b.2 - d.2).abs();
                let use_ac = diag_ac <= diag_bd;
                if chart.wireframe {
                    stroke_band_seg(canvas, a, b, &scale);
                    stroke_band_seg(canvas, b, c, &scale);
                    stroke_band_seg(canvas, c, d, &scale);
                    stroke_band_seg(canvas, d, a, &scale);
                    if use_ac {
                        stroke_band_seg(canvas, a, c, &scale);
                    } else {
                        stroke_band_seg(canvas, b, d, &scale);
                    }
                } else if use_ac {
                    fill_iso_tri(canvas, a, b, c, &scale);
                    fill_iso_tri(canvas, a, c, d, &scale);
                } else {
                    fill_iso_tri(canvas, a, b, d, &scale);
                    fill_iso_tri(canvas, b, c, d, &scale);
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

fn fmt_band_edge(v: f64, step: f64) -> String {
    if (step - step.round()).abs() < 1e-9 && step.abs() >= 1.0 - 1e-9 {
        format!("{:.0}", v)
    } else if (step * 2.0 - (step * 2.0).round()).abs() < 1e-9 {
        format!("{:.1}", v)
    } else {
        format!("{:.2}", v)
    }
}

fn surface_step(scale: &axis::Scale) -> f64 {
    if scale.major.abs() > 1e-12 {
        scale.major.abs()
    } else {
        ((scale.max - scale.min).abs() / 4.0).max(1.0)
    }
}

fn band_color(v: f64, scale: &axis::Scale) -> [u8; 3] {
    // Close-enough Excel accent-order bands (high band first in legend).
    let step = surface_step(scale);
    let n = ((scale.max - scale.min) / step).round().max(1.0) as i32;
    let idx = ((v - scale.min) / step).floor() as i32;
    let from_top = (n - 1 - idx).clamp(0, 5) as usize;
    // Theme accents approximate official contour legend order.
    const BANDS: [[u8; 3]; 6] = [
        [91, 155, 213],
        [237, 125, 49],
        [165, 165, 165],
        [255, 192, 0],
        [68, 114, 196],
        [112, 173, 71],
    ];
    BANDS[from_top]
}

fn lerp2(a: (f64, f64, f64), b: (f64, f64, f64), t: f64) -> (f64, f64, f64) {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

fn edge_cross(a: (f64, f64, f64), b: (f64, f64, f64), level: f64) -> Option<(f64, f64, f64)> {
    let da = a.2 - level;
    let db = b.2 - level;
    if da.abs() < 1e-12 {
        return Some(a);
    }
    if db.abs() < 1e-12 {
        return None; // endpoint claimed by next edge
    }
    if da * db > 0.0 {
        return None;
    }
    let t = da / (da - db);
    Some(lerp2(a, b, t))
}

/// Clip triangle to the closed-open band [lo, hi) and fill. Close-enough
/// Excel contour: iso-lines at major-unit thresholds split each facet.
fn fill_iso_tri(
    canvas: &mut Canvas,
    a: (f64, f64, f64),
    b: (f64, f64, f64),
    c: (f64, f64, f64),
    scale: &axis::Scale,
) {
    let step = surface_step(scale);
    let vmin = a.2.min(b.2).min(c.2);
    let vmax = a.2.max(b.2).max(c.2);
    if !vmin.is_finite() || !vmax.is_finite() {
        return;
    }
    let mut lo = (vmin / step).floor() * step;
    // Include a band below vmin when vmin sits on a threshold.
    if (vmin - lo).abs() < 1e-12 {
        lo -= step;
    }
    while lo < vmax - 1e-12 {
        let hi = lo + step;
        let poly = clip_tri_band(a, b, c, lo, hi);
        if poly.len() >= 3 {
            let mid = (lo.max(scale.min) + hi.min(scale.max)) * 0.5;
            canvas.fill_polygon(&poly, band_color(mid, scale));
        }
        lo = hi;
        if lo > scale.max + step {
            break;
        }
    }
}

fn clip_tri_band(
    a: (f64, f64, f64),
    b: (f64, f64, f64),
    c: (f64, f64, f64),
    lo: f64,
    hi: f64,
) -> Vec<(f64, f64)> {
    // Keep the portion where lo <= v <= hi (inclusive both for flat facets).
    let mut pts = vec![a, b, c];
    pts = clip_poly_half(pts, lo, true);
    pts = clip_poly_half(pts, hi, false);
    pts.into_iter().map(|p| (p.0, p.1)).collect()
}

fn clip_poly_half(pts: Vec<(f64, f64, f64)>, level: f64, keep_above: bool) -> Vec<(f64, f64, f64)> {
    if pts.is_empty() {
        return pts;
    }
    let inside = |v: f64| {
        if keep_above {
            v + 1e-12 >= level
        } else {
            v - 1e-12 <= level
        }
    };
    let mut out = Vec::new();
    for i in 0..pts.len() {
        let cur = pts[i];
        let prev = pts[if i == 0 { pts.len() - 1 } else { i - 1 }];
        let cin = inside(cur.2);
        let pin = inside(prev.2);
        if cin {
            if !pin {
                if let Some(x) = edge_cross(prev, cur, level) {
                    out.push(x);
                }
            }
            out.push(cur);
        } else if pin {
            if let Some(x) = edge_cross(prev, cur, level) {
                out.push(x);
            }
        }
    }
    out
}

fn stroke_band_seg(
    canvas: &mut Canvas,
    a: (f64, f64, f64),
    b: (f64, f64, f64),
    scale: &axis::Scale,
) {
    let step = surface_step(scale);
    let vmin = a.2.min(b.2);
    let vmax = a.2.max(b.2);
    if (vmax - vmin).abs() < 1e-12 {
        canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.25, band_color(a.2, scale));
        return;
    }
    // Split the segment at major thresholds so colors follow elevation.
    let mut levels = vec![vmin, vmax];
    let mut t = (vmin / step).ceil() * step;
    while t < vmax - 1e-12 {
        levels.push(t);
        t += step;
    }
    levels.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    levels.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    for w in levels.windows(2) {
        let (lo, hi) = (w[0], w[1]);
        if (hi - lo).abs() < 1e-12 {
            continue;
        }
        let ta = (lo - a.2) / (b.2 - a.2);
        let tb = (hi - a.2) / (b.2 - a.2);
        let pa = lerp2(a, b, ta.clamp(0.0, 1.0));
        let pb = lerp2(a, b, tb.clamp(0.0, 1.0));
        let mid = (lo + hi) * 0.5;
        canvas.stroke_segment(pa.0, pa.1, pb.0, pb.1, 1.25, band_color(mid, scale));
    }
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
        let label = format!("{}-{}", fmt_band_edge(lo, step), fmt_band_edge(hi, step));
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
