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
/// 股价图数值标签离轴线的间距，96 dpi 像素。测量和绘制共用。
const STOCK_VAL_GAP_PX96: f64 = 6.0;
/// 股价图分类标签离轴线的间距，96 dpi 像素。测量和绘制共用。
const STOCK_CAT_GAP_PX96: f64 = 4.0;
const STOCK_MIN_PLOT_EDGE: f64 = 16.0;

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
    paint_plot_fill_once(canvas, &plot)?;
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
    // 其他宿主或写明 min/max/major 的图仍沿用旧预算，不扣除左右类别带。
    let r_scale = rw.min(rh - 2.0 * by) / 2.0;
    let legacy_budget = axis::interval_budget_span(r_scale, em, 1.0);
    // 只改径向数字的字号。类别标签继续用原来的 10 磅字体和几何。
    let val_tick = chart
        .excel_workbook
        .then(|| open_explicit_tick(dpi, chart.val_label_pt))
        .flatten();
    let (val_px, val_gdi) = resolve_tick_face(&val_tick, label_px, gdi.as_ref());
    let auto_ends = chart.axis.min.is_none()
        && chart.axis.max.is_none()
        && chart.axis.major.is_none()
        && chart.axis.log_base.is_none();
    let budget = if chart.excel_workbook && auto_ends {
        // 小字号仍给一整行默认文字和网格留空间，放大字号后按显式字号排布。
        let min_slot = em + dpi.scale_f(2.0);
        axis::interval_budget_radial(r_max, f64::from(val_px), min_slot)
    } else {
        legacy_budget
    };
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
        let radial_th = if val_tick.is_some() {
            text_height(font, val_px)
        } else {
            th
        };
        for t in &ticks {
            let r = r_of(*t);
            let s = fmt_tick_with(*t, scale.tick_format);
            let w = text_width(font, val_gdi, &s, val_px);
            draw_text(
                canvas,
                font,
                val_gdi,
                &s,
                cx - w - dpi.pt_to_px_font(4.0),
                cy - r - radial_th / 2.0,
                val_px,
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

/// 1/2/5 序列上不小于 `span` 的最小跨度。6、7、9 都落到 10，不另写阈值。
pub(super) fn nice_ceiling_span(span: f64) -> f64 {
    if !span.is_finite() || span <= 0.0 {
        return 0.0;
    }
    let exp = span.log10().floor() as i32;
    let mut best = f64::INFINITY;
    for mag in (exp - 1)..=(exp + 2) {
        for nice in [1.0, 2.0, 5.0] {
            let value = nice * 10f64.powi(mag);
            if value * (1.0 + 1e-9) >= span && value < best {
                best = value;
            }
        }
    }
    if best.is_finite() {
        best
    } else {
        0.0
    }
}

/// 零包含原始跨度的漂亮上包络。没有有限坐标时为 0。
pub(super) fn bubble_envelope_span(values: &[Option<f64>]) -> f64 {
    let mut raw_min = f64::INFINITY;
    let mut raw_max = f64::NEG_INFINITY;
    for value in values
        .iter()
        .flatten()
        .copied()
        .filter(|value| value.is_finite())
    {
        raw_min = raw_min.min(value);
        raw_max = raw_max.max(value);
    }
    if !raw_min.is_finite() {
        return 0.0;
    }
    nice_ceiling_span(raw_max.max(0.0) - raw_min.min(0.0))
}

/// 全组里实际画出的最大半径。半径 0 的点不抬高这个值，但坐标仍另计。
pub(super) fn widest_bubble_radius(radii: &[Vec<f64>]) -> f64 {
    radii
        .iter()
        .flatten()
        .copied()
        .filter(|radius| radius.is_finite() && *radius > 0.0)
        .fold(0.0, f64::max)
}

/// 圆面在数据单位上的留白：`d = S * r / (P - 2r)`。
/// 半径、图幅或跨度退化时返回 `None`，调用方保持原端点。
pub(super) fn bubble_axis_margin(envelope: f64, radius_px: f64, plot_px: f64) -> Option<f64> {
    if !envelope.is_finite() || !radius_px.is_finite() || !plot_px.is_finite() {
        return None;
    }
    if envelope <= 0.0 || radius_px <= 0.0 || plot_px <= 0.0 {
        return None;
    }
    let denom = plot_px - 2.0 * radius_px;
    if denom <= 0.0 {
        return None;
    }
    let margin = envelope * radius_px / denom;
    if margin.is_finite() && margin >= 0.0 {
        Some(margin)
    } else {
        None
    }
}

/// 把自动端点各外推 `margin`。显式上下界保持不动。非有限留白时原样返回。
pub(super) fn expand_bubble_ends(
    values: impl IntoIterator<Item = Option<f64>>,
    spec: axis::Spec,
    margin: f64,
) -> Vec<Option<f64>> {
    let mut out: Vec<_> = values.into_iter().collect();
    if !margin.is_finite() || margin <= 0.0 || spec.log_base.is_some() {
        return out;
    }
    let mut raw_min = f64::INFINITY;
    let mut raw_max = f64::NEG_INFINITY;
    for value in out
        .iter()
        .flatten()
        .copied()
        .filter(|value| value.is_finite())
    {
        raw_min = raw_min.min(value);
        raw_max = raw_max.max(value);
    }
    if !raw_min.is_finite() {
        return out;
    }
    if spec.min.is_none() {
        let end = raw_min - margin;
        if end.is_finite() {
            out.push(Some(end));
        }
    }
    if spec.max.is_none() {
        let end = raw_max + margin;
        if end.is_finite() {
            out.push(Some(end));
        }
    }
    out
}

/// Excel 线性气泡的圆面留白。半径不是正数，或图幅无效时返回 `None`，沿用旧路径。
/// `plot_w` 是边缘布局的初始宽度，`plot_h` 是尚未扣除底部刻度槽的可用高度。
pub(super) fn excel_bubble_padded_series(
    chart: &ColumnChart,
    radii: &[Vec<f64>],
    x_spec: axis::Spec,
    plot_w: f64,
    plot_h: f64,
) -> Option<(Vec<Option<f64>>, Vec<Option<f64>>)> {
    let radius = widest_bubble_radius(radii);
    if !radius.is_finite()
        || radius <= 0.0
        || !plot_w.is_finite()
        || !plot_h.is_finite()
        || plot_w <= 0.0
        || plot_h <= 0.0
    {
        return None;
    }
    let ys: Vec<Option<f64>> = chart
        .series
        .iter()
        .flat_map(|series| series.values.iter().copied())
        .collect();
    let xs: Vec<Option<f64>> = chart
        .series
        .iter()
        .flat_map(|series| series.x_values.iter().copied())
        .collect();
    let y_margin = bubble_axis_margin(bubble_envelope_span(&ys), radius, plot_h).unwrap_or(0.0);
    let x_margin = bubble_axis_margin(bubble_envelope_span(&xs), radius, plot_w).unwrap_or(0.0);
    Some((
        expand_bubble_ends(ys, chart.axis, y_margin),
        expand_bubble_ends(xs, x_spec, x_margin),
    ))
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
    let (mut plot, font_bits) = cartesian_frame(canvas, chart, font, host)?;
    let (font, gdi, label_px, title_lines, title_px, title_top, title_face) = font_bits;
    let (cat_tick, val_tick) = if chart.axis_secondary.is_some() {
        (None, None)
    } else {
        (
            open_explicit_tick(canvas.dpi, chart.cat_label_pt),
            open_explicit_tick(canvas.dpi, chart.val_label_pt),
        )
    };
    let (cat_px, cat_gdi) = resolve_tick_face(&cat_tick, label_px, gdi.as_ref());
    let (val_px, val_gdi) = resolve_tick_face(&val_tick, label_px, gdi.as_ref());
    let budget = if val_tick.is_some() {
        let em = tick_ink_height(font, val_gdi, val_px).max(12.0);
        axis::interval_budget_dpi(canvas.h, em, canvas.dpi)
    } else {
        axis::interval_budget_dpi(canvas.h, 12.0, canvas.dpi)
    };
    let scale = axis::scale(&chart.series, chart.axis, budget)?;
    let val_line = val_tick
        .is_some()
        .then(|| tick_ink_height(font, val_gdi, val_px));
    let legacy_line = text_height(font, label_px);
    let frame = (f64::from(canvas.plot_leading(INSET_TOP)) - legacy_line / 2.0).max(1.0);
    if val_tick.is_some() && scale.value_labels_visible() {
        let ticks = tick_values(scale.min, scale.max, scale.major);
        let widest = ticks
            .iter()
            .map(|value| {
                text_width(
                    font,
                    val_gdi,
                    &fmt_tick_with(*value, scale.tick_format),
                    val_px,
                )
            })
            .fold(0.0, f64::max);
        let gap = canvas.dpi.scale_f(STOCK_VAL_GAP_PX96);
        let min_axis = f64::from(canvas.dpi.scale_px(LABEL_EDGE)) + widest + gap;
        if min_axis > plot.x {
            let shift = min_axis - plot.x;
            plot.x += shift;
            plot.w -= shift;
        }
        if let Some(line) = val_line {
            let min_top = frame + line / 2.0;
            if plot.y < min_top {
                let shift = min_top - plot.y;
                plot.y += shift;
                plot.h -= shift;
            }
            let below = f64::from(canvas.h) - (plot.y + plot.h);
            let min_below = frame + line / 2.0;
            if below < min_below {
                plot.h -= min_below - below;
            }
        }
    }
    let n = chart
        .series
        .iter()
        .map(|s| s.values.len())
        .max()
        .unwrap_or(0)
        .max(chart.categories.len())
        .max(1);
    let date_labels: Vec<(usize, f64)> = if cat_tick.is_some() {
        (0..n)
            .filter_map(|index| {
                let name = chart.categories.get(index)?;
                if name.is_empty() {
                    None
                } else {
                    Some((index, text_width(font, cat_gdi, name, cat_px)))
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let date_plan = if date_labels.is_empty() {
        Vec::new()
    } else {
        let legend_limit = stock_legend_limit(canvas, chart, font, gdi.as_ref(), label_px, frame);
        let (next, placed) = layout_stock_dates(
            plot,
            n,
            &date_labels,
            tick_ink_height(font, cat_gdi, cat_px),
            canvas.dpi.scale_f(STOCK_CAT_GAP_PX96),
            f64::from(canvas.w),
            f64::from(canvas.h),
            legend_limit,
            frame,
            cat_gdi.is_some(),
        );
        plot = next;
        placed
    };
    if plot.w < STOCK_MIN_PLOT_EDGE || plot.h < STOCK_MIN_PLOT_EDGE {
        return Err(unsupported());
    }
    paint_plot_fill_once(canvas, &plot)?;
    draw_val_grid_y_only(
        canvas,
        chart,
        &plot,
        &scale,
        font,
        val_gdi,
        val_px,
        if cat_tick.is_none() { n } else { 0 },
        true,
        cat_gdi,
        cat_px,
        val_line,
    );
    if !date_plan.is_empty() {
        draw_stock_dates(canvas, chart, font, cat_gdi, cat_px, &date_plan);
    }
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
        let close_value = close
            .values
            .get(i)
            .copied()
            .flatten()
            .filter(|v| v.is_finite());
        let (h, l) = match (ohlc, close_value) {
            (false, Some(c)) => (h.max(l).max(c), h.min(l).min(c)),
            _ => (h, l),
        };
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
        if let Some(c) = close_value {
            let y_c = y_map(
                c,
                scale.min,
                scale.max,
                &plot,
                scale.log_base,
                scale.reversed,
            );
            paint_stock_close_marker(canvas, close, i, x, y_c, &chart.accents);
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
    let (mut plot, font_bits) = cartesian_frame(canvas, chart, font, host)?;
    paint_plot_fill_once(canvas, &plot)?;
    let (font, gdi, label_px, title_lines, title_px, title_top, title_face) = font_bits;
    let scale = axis::scale_contour(&chart.series, chart.axis)?;
    let legend =
        super::view3d::SurfaceLegend::new(canvas, chart, font, gdi.as_ref(), label_px, &scale);
    if let Some(legend) = &legend {
        let right = f64::from(legend.x - canvas.dpi.scale_px(8));
        plot.w = plot.w.min((right - plot.x).max(16.0));
    }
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
    // 俯视时分类轴横向排列，第一条系列在下；按网格平面的比例等比拟合。
    let names = chart
        .series
        .iter()
        .map(|ser| text_width(font, gdi.as_ref(), &ser.name, label_px))
        .fold(0.0, f64::max);
    let gutter = canvas.dpi.scale_f(8.0) + names;
    let depth = chart
        .view3d
        .as_ref()
        .map_or(1.0, |v| v.depth_percent / 100.0)
        .clamp(0.2, 20.0);
    let width = (plot.w - gutter.min(plot.w * 0.25)).min(plot.h / depth);
    let plot = Rect {
        x: plot.x + (plot.w - gutter.min(plot.w * 0.25) - width) / 2.0,
        y: plot.y + (plot.h - width * depth) / 2.0,
        w: width,
        h: width * depth,
    };
    let position = |c: f64, s: f64| {
        let frac = if n_cat > 1 {
            c / (n_cat - 1) as f64
        } else {
            0.5
        };
        let frac = if chart.cat_reversed { 1.0 - frac } else { frac };
        let row = if n_ser > 1 {
            s / (n_ser - 1) as f64
        } else {
            0.5
        };
        (plot.x + plot.w * frac, plot.y + plot.h * (1.0 - row))
    };
    let cell = |i, j| {
        use super::view3d::surface_value;
        let [a, b, c, d] = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            .map(|(c, s)| surface_value(chart, c, s));
        Some([a?, b?, c?, d?])
    };
    if n_cat >= 2 && n_ser >= 2 {
        if chart.wireframe {
            use super::view3d::{surface_color, surface_spans, surface_triangles};
            let mut edges = std::collections::BTreeSet::new();
            for j in 0..n_ser - 1 {
                for i in 0..n_cat - 1 {
                    let Some(values) = cell(i, j) else { continue };
                    let indices = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                    for [a, b, c] in surface_triangles(values) {
                        for (a, b) in [(a, b), (b, c), (c, a)] {
                            let (m, n) = (indices[a], indices[b]);
                            if !edges.insert((m.min(n), m.max(n))) {
                                continue;
                            }
                            let p = position(m.0 as f64, m.1 as f64);
                            let q = position(n.0 as f64, n.1 as f64);
                            let va = values[a].clamp(scale.min, scale.max);
                            let vb = values[b].clamp(scale.min, scale.max);
                            for (lo, hi) in surface_spans(&scale, va.min(vb), va.max(vb)) {
                                let point = |v| {
                                    let t = (v - va) / (vb - va);
                                    (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)
                                };
                                let ((x0, y0), (x1, y1)) = if va == vb {
                                    (p, q)
                                } else {
                                    (point(lo), point(hi))
                                };
                                canvas.stroke_segment(
                                    x0,
                                    y0,
                                    x1,
                                    y1,
                                    1.25,
                                    surface_color(chart, &scale, lo.midpoint(hi)),
                                );
                            }
                        }
                    }
                }
            }
        } else {
            use super::view3d::{shade, surface_color, surface_triangles, ContourLight};
            let view = chart.view3d.as_ref().ok_or_else(unsupported)?;
            let light = ContourLight::new(view, &plot, &scale, n_cat, n_ser, chart.cat_reversed);
            let mut last_cell = (usize::MAX, usize::MAX);
            let mut face_data = None;
            super::coverage::paint(canvas, &plot, |x, y| {
                let u = (x - plot.x) / plot.w;
                let v = 1.0 - (y - plot.y) / plot.h;
                if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                    return None;
                }
                let u = if chart.cat_reversed { 1.0 - u } else { u } * (n_cat - 1) as f64;
                let v = v * (n_ser - 1) as f64;
                let i = (u as usize).min(n_cat - 2);
                let j = (v as usize).min(n_ser - 2);
                if last_cell != (i, j) {
                    face_data = cell(i, j).map(|heights| {
                        let triangles = surface_triangles(heights);
                        let heights = heights.map(|v| v.clamp(scale.min, scale.max));
                        (
                            heights,
                            triangles[0] == [0, 1, 2],
                            light.shades(heights, triangles),
                        )
                    });
                    last_cell = (i, j);
                }
                let (heights, forward, light) = face_data?;
                let (value, face) = contour_value(heights, forward, u - i as f64, v - j as f64);
                Some(shade(surface_color(chart, &scale, value), light[face]))
            });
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
            position(i as f64, 0.0).0 - w / 2.0,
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
            position(0.0, j as f64).1 - text_height(font, label_px) / 2.0,
            label_px,
            [0, 0, 0],
        );
    }
    if let Some(legend) = legend {
        legend.draw(canvas, font, gdi.as_ref(), label_px);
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
        false,
    )?;
    Ok(())
}

fn contour_value(heights: [f64; 4], forward: bool, u: f64, v: f64) -> (f64, usize) {
    let [a, b, c, d] = heights;
    if forward {
        if u >= v {
            (a * (1.0 - u) + b * (u - v) + c * v, 0)
        } else {
            (a * (1.0 - v) + c * u + d * (v - u), 1)
        }
    } else if u + v <= 1.0 {
        (a * (1.0 - u - v) + b * u + d * v, 0)
    } else {
        (b * (1.0 - v) + c * (u + v - 1.0) + d * (1.0 - u), 1)
    }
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
    // 底色由调用方在自己的最终矩形上铺一次。这里先铺会让股价图在边距收完之前留下旧填充。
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

/// 每个图只铺一次绘图区底色。不透明色直接盖住，半透明色也只混合这一次。
fn paint_plot_fill_once(canvas: &mut Canvas, plot: &Rect) -> Result<(), Error> {
    if let Some(fill) = canvas.plot_fill.clone() {
        canvas.paint_fractional_plot(plot, fill)?;
    }
    Ok(())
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
        gdi,
        label_px,
        None,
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

/// 显式日期字号的布局结果。`deg` 为 0 时 `(x, y)` 是水平字的左上角；
/// 为 45 时是 `draw_cells_rotated` 的原点，旋转后字的右上角落在槽位中心下方。
pub(super) struct StockDatePlacement {
    pub index: usize,
    pub x: f64,
    pub y: f64,
    pub deg: f64,
}

fn escapement_xy(x: f64, y: f64, deg: f64) -> (f64, f64) {
    let rad = deg.to_radians();
    let (sin, cos) = (rad.sin(), rad.cos());
    (x * cos + y * sin, -x * sin + y * cos)
}

/// 45° 时，未旋转字框的右上角 `(width, 0)` 映射到 `(center, attach)`。
fn stock_date_anchor(center: f64, attach: f64, width: f64) -> (f64, f64) {
    let (rx, ry) = escapement_xy(width, 0.0, 45.0);
    (center - rx, attach - ry)
}

/// 旋转后字框在画布上的左右上下。上沿就是锚点所在的横线。
fn stock_date_rot_bounds(center: f64, attach: f64, width: f64, ink: f64) -> (f64, f64, f64, f64) {
    let (sin, cos) = (45_f64.to_radians().sin(), 45_f64.to_radians().cos());
    let left = center - width * cos;
    let right = center + ink * sin;
    let top = attach;
    let bottom = attach + width * sin + ink * cos;
    (left, top, right, bottom)
}

fn stock_legend_limit(
    canvas: &Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    frame: f64,
) -> f64 {
    let page = f64::from(canvas.w) - frame;
    if chart.legend != Some(LegendPos::Right) {
        return page;
    }
    let inset = f64::from(legend_right_inset(chart, font, gdi, label_px, canvas.dpi));
    let text_x = f64::from(canvas.w) - inset + f64::from(canvas.dpi.scale_px(LEGEND_PLOT_GAP));
    let swatch = canvas.dpi.scale_f(f64::from(LEGEND_SWATCH));
    page.min(text_x - swatch)
}

fn horizontal_date_overlap(centers: &[f64], widths: &[f64]) -> bool {
    for index in 1..widths.len() {
        let left = centers[index - 1] - widths[index - 1] / 2.0;
        let right = centers[index - 1] + widths[index - 1] / 2.0;
        let next_left = centers[index] - widths[index] / 2.0;
        let next_right = centers[index] + widths[index] / 2.0;
        if left < next_right - 0.5 && next_left < right - 0.5 {
            return true;
        }
    }
    false
}

fn keep_separated_dates(centers: &[f64], widths: &[f64]) -> Vec<bool> {
    let mut keep = vec![false; widths.len()];
    let mut last: Option<(f64, f64)> = None;
    for index in 0..widths.len() {
        let left = centers[index] - widths[index] / 2.0;
        let right = centers[index] + widths[index] / 2.0;
        let hits = last.is_some_and(|(prev_left, prev_right)| {
            left < prev_right - 0.5 && prev_left < right - 0.5
        });
        if !hits {
            keep[index] = true;
            last = Some((left, right));
        }
    }
    keep
}

fn ranges_overlap(a: (f64, f64), b: (f64, f64)) -> bool {
    a.0 < b.1 - 0.5 && b.0 < a.1 - 0.5
}

/// 45° 局部字框在文本切线和法线上的区间。锚点是旋转后的右上角。
fn slant_label_axes(center: f64, attach: f64, width: f64, ink: f64) -> ((f64, f64), (f64, f64)) {
    let (ox, oy) = stock_date_anchor(center, attach, width);
    let rad = 45_f64.to_radians();
    let (sin, cos) = (rad.sin(), rad.cos());
    let tangent = ox * cos + oy * -sin;
    let normal = ox * sin + oy * cos;
    ((tangent, tangent + width), (normal, normal + ink))
}

fn box_inside(
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    frame: f64,
    right_limit: f64,
    page_bottom: f64,
) -> bool {
    left >= frame - 0.5
        && top >= frame - 0.5
        && right <= right_limit + 0.5
        && bottom <= page_bottom + 0.5
}

/// 按槽位从左到右保留整段标签。越界的不留下，斜排时切线与法线同时重叠的也不留下。
fn keep_fitting_dates(
    centers: &[f64],
    widths: &[f64],
    ink: f64,
    attach: f64,
    frame: f64,
    right_limit: f64,
    page_bottom: f64,
    slanted: bool,
) -> Vec<bool> {
    let mut keep = vec![false; widths.len()];
    let mut held_flat: Option<(f64, f64)> = None;
    let mut held_slant: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for index in 0..widths.len() {
        let center = centers[index];
        let width = widths[index];
        let (left, top, right, bottom) = if slanted {
            stock_date_rot_bounds(center, attach, width, ink)
        } else {
            (
                center - width / 2.0,
                attach,
                center + width / 2.0,
                attach + ink,
            )
        };
        if !box_inside(left, top, right, bottom, frame, right_limit, page_bottom) {
            continue;
        }
        if slanted {
            let axes = slant_label_axes(center, attach, width, ink);
            let hits = held_slant
                .iter()
                .any(|prev| ranges_overlap(prev.0, axes.0) && ranges_overlap(prev.1, axes.1));
            if hits {
                continue;
            }
            held_slant.push(axes);
        } else {
            let span = (left, right);
            let hits = held_flat.is_some_and(|prev| ranges_overlap(prev, span));
            if hits {
                continue;
            }
            held_flat = Some(span);
        }
        keep[index] = true;
    }
    keep
}

/// 在数值边距已经更新的绘图区上决定日期标签水平还是 45°。
/// 只把绘图区往更大边距的方向收，收完用同一结果再量一次。
pub(super) fn layout_stock_dates(
    mut plot: Rect,
    n_slots: usize,
    labels: &[(usize, f64)],
    ink: f64,
    gap: f64,
    canvas_w: f64,
    canvas_h: f64,
    legend_limit: f64,
    frame: f64,
    can_rotate: bool,
) -> (Rect, Vec<StockDatePlacement>) {
    if n_slots == 0 || labels.is_empty() || plot.w < 1.0 || plot.h < 1.0 {
        return (plot, Vec::new());
    }
    let right_limit = legend_limit.min(canvas_w - frame);
    let mut must_rotate = false;
    for _ in 0..8 {
        if plot.w < 1.0 || plot.h < 1.0 {
            break;
        }
        let slot = plot.w / n_slots as f64;
        let centers: Vec<f64> = labels
            .iter()
            .map(|(index, _)| plot.x + slot * (*index as f64 + 0.5))
            .collect();
        let widths: Vec<f64> = labels.iter().map(|(_, width)| *width).collect();
        if horizontal_date_overlap(&centers, &widths) {
            must_rotate = true;
        }
        let attach = plot.y + plot.h + gap;
        let mut need_left = plot.x;
        let mut need_right = plot.x + plot.w;
        let mut need_bottom = plot.y + plot.h;
        let page_bottom = if must_rotate {
            canvas_h - frame
        } else {
            canvas_h
        };
        let kept = if must_rotate && !can_rotate {
            keep_separated_dates(&centers, &widths)
        } else {
            vec![true; labels.len()]
        };
        let min_plot_w = plot.w.min(STOCK_MIN_PLOT_EDGE);
        let min_plot_h = plot.h.min(STOCK_MIN_PLOT_EDGE);
        for (pos, (&keep, &(index, width))) in kept.iter().zip(labels).enumerate() {
            if !keep {
                continue;
            }
            let center = centers[pos];
            let (left, _top, right, bottom) = if must_rotate && can_rotate {
                stock_date_rot_bounds(center, attach, width, ink)
            } else {
                (
                    center - width / 2.0,
                    attach,
                    center + width / 2.0,
                    attach + ink,
                )
            };
            // 即使把绘图区缩到最小也装不下的标签，不能再为它预留边距。
            let slot_fraction = (index as f64 + 0.5) / n_slots as f64;
            let min_center = plot.x + min_plot_w * slot_fraction;
            let max_center = plot.x + plot.w - min_plot_w * (1.0 - slot_fraction);
            let left_offset = left - center;
            let right_offset = right - center;
            if min_center.max(frame - left_offset) > max_center.min(right_limit - right_offset)
                || plot.y + min_plot_h + gap + (bottom - attach) > page_bottom
            {
                continue;
            }
            if left < frame {
                need_left = need_left.max(plot.x + (frame - left));
            }
            if right > right_limit {
                need_right = need_right.min(plot.x + plot.w - (right - right_limit));
            }
            if bottom > page_bottom {
                need_bottom = need_bottom.min(plot.y + plot.h - (bottom - page_bottom));
            }
        }
        let previous = (plot.x, plot.y, plot.w, plot.h);
        if need_right - need_left >= min_plot_w {
            plot.x = need_left;
            plot.w = need_right - need_left;
        }
        if need_bottom - plot.y >= min_plot_h {
            plot.h = need_bottom - plot.y;
        }
        let next = (plot.x, plot.y, plot.w, plot.h);
        if (previous.0 - next.0).abs() < 0.25
            && (previous.1 - next.1).abs() < 0.25
            && (previous.2 - next.2).abs() < 0.25
            && (previous.3 - next.3).abs() < 0.25
        {
            break;
        }
    }
    let slot = plot.w / n_slots as f64;
    let centers: Vec<f64> = labels
        .iter()
        .map(|(index, _)| plot.x + slot * (*index as f64 + 0.5))
        .collect();
    let widths: Vec<f64> = labels.iter().map(|(_, width)| *width).collect();
    let attach = plot.y + plot.h + gap;
    let page_bottom = if must_rotate {
        canvas_h - frame
    } else {
        canvas_h
    };
    // 缩边结束后仍越界或斜排仍相交的标签整段丢掉，不按包围盒裁开。
    let kept = keep_fitting_dates(
        &centers,
        &widths,
        ink,
        attach,
        frame,
        right_limit,
        page_bottom,
        must_rotate && can_rotate,
    );
    let mut placed = Vec::new();
    for (pos, ((index, width), keep)) in labels.iter().zip(kept.iter()).enumerate() {
        if !*keep {
            continue;
        }
        let center = centers[pos];
        if must_rotate && can_rotate {
            let (x, y) = stock_date_anchor(center, attach, *width);
            placed.push(StockDatePlacement {
                index: *index,
                x,
                y,
                deg: 45.0,
            });
        } else {
            placed.push(StockDatePlacement {
                index: *index,
                x: center - *width / 2.0,
                y: attach,
                deg: 0.0,
            });
        }
    }
    (plot, placed)
}

fn draw_stock_dates(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    face: Option<&super::super::chart_gdi::Face>,
    px: f32,
    placed: &[StockDatePlacement],
) {
    for item in placed {
        let Some(name) = chart.categories.get(item.index) else {
            continue;
        };
        if item.deg.abs() < 1e-6 {
            draw_text(canvas, font, face, name, item.x, item.y, px, INK);
            continue;
        }
        let Some(face) = face else {
            continue;
        };
        face.draw_cells_rotated(name, item.x, item.y, item.deg, INK, |col, row, rgb, cov| {
            canvas.blend(col, row, rgb, cov);
        });
    }
}

fn draw_val_grid_y_only(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    scale: &axis::Scale,
    font: Option<&Font>,
    val_gdi: Option<&super::super::chart_gdi::Face>,
    val_px: f32,
    n_cat: usize,
    draw_horizontal_axis: bool,
    cat_gdi: Option<&super::super::chart_gdi::Face>,
    cat_px: f32,
    val_line: Option<f64>,
) {
    let hide_val = !scale.value_labels_visible();
    let ticks = tick_values(scale.min, scale.max, scale.major);
    let val_gap = canvas.dpi.scale_f(STOCK_VAL_GAP_PX96);
    let cat_gap = canvas.dpi.scale_f(STOCK_CAT_GAP_PX96);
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
            let w = text_width(font, val_gdi, &s, val_px);
            let line = val_line.unwrap_or_else(|| text_height(font, val_px));
            draw_text(
                canvas,
                font,
                val_gdi,
                &s,
                plot.x - w - val_gap,
                y - line / 2.0,
                val_px,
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
                let w = text_width(font, cat_gdi, name, cat_px);
                draw_text(
                    canvas,
                    font,
                    cat_gdi,
                    name,
                    x - w / 2.0,
                    plot.y + plot.h + cat_gap,
                    cat_px,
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
