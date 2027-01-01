use fontdue::Font;

use crate::error::{Error, ErrorKind};
use crate::xml::Element;

use super::*;

/// Plot insets at the request DPI: one EMU round, same spirit as Word/PPT
/// (`px96_to_px_native`). 96 dpi unchanged. Non-96 no longer uses the old
/// Excel Chart.Export ceil/floor 96-first pair (was 16/37 at 106; native is
/// 15/38). Residuals stay on the review page; do not auto-pass.
pub(super) fn scale_plot_leading(dpi: RenderDpi, px96: i32) -> i32 {
    dpi.px96_to_px_native(px96)
}

pub(super) fn scale_plot_trailing(dpi: RenderDpi, px96: i32) -> i32 {
    dpi.px96_to_px_native(px96)
}

/// Regular major-grid rows: truncate from the official plot top,
/// `y = plot_y + i * span / intervals`. The old `+ intervals - 1` bias
/// pushed several 106dpi ticks one pixel past unstretched official grids.
pub(super) fn regular_grid_y(plot_y: i32, plot_b: i32, i: i32, intervals: i32) -> i32 {
    plot_y + i * (plot_b - plot_y) / intervals
}

// Keep an on-major zero crossing on the very same raster row as its grid.
// Rounding y_of(0) separately puts mixed-sign axes one row below the 0 grid
// whenever the exact position is a half pixel (e.g. [-3,5], 106dpi).
pub(super) fn crossing_axis_y(plot: &Rect, min: f64, max: f64, major: f64, crossing: f64) -> i32 {
    crossing_axis_y_mode(plot, min, max, major, crossing, None, false)
}

pub(super) fn crossing_axis_y_mode(
    plot: &Rect,
    min: f64,
    max: f64,
    major: f64,
    crossing: f64,
    log_base: Option<f64>,
    reversed: bool,
) -> i32 {
    if log_base.is_some() {
        return y_map(crossing, min, max, plot, log_base, reversed).round() as i32;
    }
    let intervals = (max - min) / major;
    let index = if reversed {
        (crossing - min) / major
    } else {
        (max - crossing) / major
    };
    if major > 0.0
        && (intervals - intervals.round()).abs() < 1e-8
        && (index - index.round()).abs() < 1e-8
        && intervals >= 1.0
    {
        regular_grid_y(
            plot.y as i32,
            (plot.y + plot.h) as i32,
            index.round() as i32,
            intervals.round() as i32,
        )
    } else {
        y_map(crossing, min, max, plot, None, reversed).round() as i32
    }
}

pub(super) fn default_marker_symbol(slot: usize) -> MarkerSymbol {
    DEFAULT_MARKER_CYCLE[slot % DEFAULT_MARKER_CYCLE.len()]
}

pub(super) fn shaped_marker(symbol: MarkerSymbol, size_pt: f64, dpi: RenderDpi) -> MarkerKind {
    MarkerKind::Shaped {
        symbol,
        size: dpi.pt_to_px_font(size_pt),
    }
}

pub(super) fn marker_symbol_from_name(name: &str) -> Option<MarkerSymbol> {
    match name {
        "diamond" => Some(MarkerSymbol::Diamond),
        "square" => Some(MarkerSymbol::Square),
        "triangle" => Some(MarkerSymbol::Triangle),
        "x" => Some(MarkerSymbol::X),
        "star" => Some(MarkerSymbol::Star),
        "circle" => Some(MarkerSymbol::Circle),
        "plus" => Some(MarkerSymbol::Plus),
        "dot" => Some(MarkerSymbol::Dot),
        "dash" => Some(MarkerSymbol::Dash),
        _ => None,
    }
}

pub(super) fn with_marker_size(marker: MarkerKind, size: f64) -> MarkerKind {
    match marker {
        MarkerKind::None => MarkerKind::None,
        MarkerKind::Shaped { symbol, .. } => MarkerKind::Shaped { symbol, size },
    }
}

pub(super) fn paint_scatter(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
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
    let em = text_height(font, label_px).max(gdi.as_ref().map_or(0.0, |f| f.em_box()));
    // 气泡和散点共用这个框。Excel 线性气泡用初次边缘布局的宽，以及不含底部刻度槽的高，
    // 按全组最大半径各留一份圆面，再取不含贴边补格的刻度。幻灯片气泡仍按半径迭代。
    let bubble = chart.other.as_ref().filter(|o| o.kind == OtherKind::Bubble);
    let bubble_x_spec = chart.axis_x.unwrap_or(chart.axis);
    let excel_linear_bubble = bubble.is_some()
        && chart.excel_workbook
        && chart.axis.log_base.is_none()
        && bubble_x_spec.log_base.is_none()
        && [chart.axis, bubble_x_spec]
            .iter()
            .any(|spec| spec.min.is_none() || spec.max.is_none());
    let title_top = canvas.dpi.scale_f(4.0);
    let mut ext: Option<(Vec<Option<f64>>, Vec<Option<f64>>)> = None;
    let mut pass = 1;
    let mut use_tight = false;
    let mut bubble_plot_w: Option<f64> = None;
    let mut bubble_plot_h: Option<f64> = None;
    let mut bubble_x_budget: Option<i32> = None;
    let (
        y_scale,
        y_ticks,
        y_labels,
        y_intervals,
        widest_tick,
        axis_x,
        plot_x,
        plot_y,
        inset_right,
        plot_r,
        plot_b,
        y_cross_interior,
        x_scale,
        x_cross_interior,
        x_ticks,
        x_labels,
        plot,
    ) = loop {
        let y_budget = axis::interval_budget_dpi(canvas.h, em, canvas.dpi);
        let y_scale = match &ext {
            Some((ys, _)) if use_tight => {
                axis::scale_values_tight(ys.iter().copied(), chart.axis, y_budget)?
            }
            Some((ys, _)) => axis::scale_values(ys.iter().copied(), chart.axis, y_budget)?,
            None => axis::scale(&chart.series, chart.axis, y_budget)?,
        };
        // Official PowerPoint 16 Export of scatter y valAx orientation=maxMin
        // or delete=1 is paintable. Excel leftover still rejects those encodings.
        if (y_scale.reversed || y_scale.deleted) && !matches!(host, ChartHost::Slide) {
            return Err(unsupported());
        }
        let y_ticks = tick_values(y_scale.min, y_scale.max, y_scale.major);
        let y_labels: Vec<String> = y_ticks
            .iter()
            .copied()
            .map(|v| fmt_tick_with(v, y_scale.tick_format))
            .collect();
        let y_intervals = y_ticks.len().saturating_sub(1).max(1) as i32;
        let widest_tick = if matches!(host, ChartHost::Slide) && !y_scale.value_labels_visible() {
            0
        } else {
            y_labels
                .iter()
                .map(|label| text_width(font, gdi.as_ref(), label, label_px).ceil() as i32)
                .max()
                .unwrap_or(0)
        };
        let mut axis_x = axis_x_of(widest_tick, canvas.dpi);
        let mut plot_x = axis_x + 1;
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
        let inset_right = legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi);
        let mut plot_r = canvas.w as i32 - inset_right;
        let mut plot_b = canvas.h as i32 - canvas.plot_trailing(INSET_BOTTOM);
        if !chart.legend_spec.legacy {
            let reserve = legend_layout.reserve();
            axis_x += reserve[0];
            plot_x = axis_x + 1;
            plot_y += reserve[1];
            plot_r = canvas.w as i32 - 1 - canvas.plot_leading(INSET_TOP) - reserve[2];
            plot_b -= reserve[3];
            if plot_r <= plot_x || plot_b <= plot_y {
                return Err(legend::unsupported());
            }
        }
        // autoZero: when 0 is inside the Y scale, the horizontal axis sits at y=0
        // inside the plot, so the bottom no longer reserves a label gutter.
        let y_cross_interior = y_scale.min < -1e-12 && y_scale.max > 1e-12;
        if y_cross_interior {
            plot_b = canvas.h as i32 - canvas.plot_trailing(INSET_TOP);
            if !chart.legend_spec.legacy {
                plot_b -= legend_layout.reserve()[3];
            }
            if plot_r <= plot_x || plot_b <= plot_y {
                return Err(legend::unsupported());
            }
        }
        let x_spec = match chart.axis_x {
            Some(spec) => spec,
            None if bubble.is_some() => chart.axis,
            None => return Err(unsupported()),
        };
        let x_vals: Vec<Option<f64>> = match &ext {
            Some((_, xs)) => xs.clone(),
            None => chart
                .series
                .iter()
                .flat_map(|s| s.x_values.iter().copied())
                .collect(),
        };
        let edge_span = f64::from((plot_r - plot_x).max(1));
        if excel_linear_bubble && bubble_plot_w.is_none() {
            // 横轴移入会释放底部刻度槽。Y 的留白用释放后的高度，避免把这道槽扣两次。
            // X 固定用这次边缘宽度，轴移入后不再把水平预算放大。
            let legend_bottom = if chart.legend_spec.legacy {
                0
            } else {
                legend_layout.reserve()[3]
            };
            let open_b = canvas.h as i32 - canvas.plot_trailing(INSET_TOP) - legend_bottom;
            bubble_plot_w = Some(edge_span);
            bubble_plot_h = Some(f64::from((open_b - plot_y).max(1)));
            bubble_x_budget = Some(axis::interval_budget_span(edge_span, em, 3.0));
        }
        let x_budget = if use_tight {
            bubble_x_budget.unwrap_or_else(|| axis::interval_budget_span(edge_span, em, 3.0))
        } else {
            axis::interval_budget_span(edge_span, em, 3.0)
        };
        let mut x_scale = if use_tight {
            axis::scale_values_tight(x_vals.iter().copied(), x_spec, x_budget)?
        } else {
            axis::scale_values(x_vals.iter().copied(), x_spec, x_budget)?
        };
        // Official PowerPoint 16 Export of scatter x valAx orientation=maxMin
        // or delete=1 is paintable. Excel leftover still rejects those encodings.
        if (x_scale.reversed || x_scale.deleted) && !matches!(host, ChartHost::Slide) {
            return Err(unsupported());
        }
        // When 0 is inside the X scale, the vertical axis sits at x=0 inside the
        // plot; drop the left tick-label gutter and use the same frame inset as the top.
        let x_cross_interior = x_scale.min < -1e-12 && x_scale.max > 1e-12;
        if x_cross_interior {
            let mut slim = canvas.dpi.scale_px(INSET_TOP);
            if !chart.legend_spec.legacy {
                slim += legend_layout.reserve()[0];
            }
            if slim != plot_x {
                axis_x = slim;
                plot_x = slim;
                if !use_tight {
                    let widened = f64::from((plot_r - plot_x).max(1));
                    let x_budget = axis::interval_budget_span(widened, em, 3.0);
                    x_scale = axis::scale_values(x_vals.iter().copied(), x_spec, x_budget)?;
                }
            }
        }
        let x_ticks = tick_values(x_scale.min, x_scale.max, x_scale.major);
        let x_labels: Vec<String> = x_ticks
            .iter()
            .copied()
            .map(|v| fmt_tick_with(v, x_scale.tick_format))
            .collect();
        // Slide-only close-enough axis-title bands, same column-style layout:
        // rotated val title left of the Y ticks, cat title below the X labels.
        // Do not shrink a chart that has no titles. Excel leftover stays unpainted.
        if matches!(host, ChartHost::Slide) {
            let band = em.ceil() as i32;
            if chart.val_axis_title.as_ref().is_some_and(|s| !s.is_empty()) && !x_cross_interior {
                axis_x += band;
                plot_x = axis_x + 1;
                if plot_r <= plot_x {
                    return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
                }
            }
            if chart.cat_axis_title.as_ref().is_some_and(|s| !s.is_empty()) && !y_cross_interior {
                plot_b -= band;
                if plot_b <= plot_y {
                    return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
                }
            }
        }
        // Official scatter y maxMin with autoZero at min puts the horizontal
        // axis and its labels in the top gutter and releases the bottom.
        // Official x delete=1 likewise releases the X-label gutter. Slide-only;
        // Excel leftover still rejects reverse / delete.
        if matches!(host, ChartHost::Slide) {
            if (!y_scale.category_labels_below() || !x_scale.value_labels_visible())
                && !y_cross_interior
            {
                plot_b = canvas.h as i32 - canvas.plot_trailing(INSET_TOP);
                if !chart.legend_spec.legacy {
                    plot_b -= legend_layout.reserve()[3];
                }
            }
            if y_scale.category_labels_above() && x_scale.value_labels_visible() {
                plot_y += canvas.plot_trailing(INSET_BOTTOM) - canvas.plot_leading(INSET_TOP);
            }
            if plot_r <= plot_x || plot_b <= plot_y {
                return Err(legend::unsupported());
            }
        }
        let plot = Rect {
            x: f64::from(plot_x),
            y: f64::from(plot_y),
            w: f64::from(plot_r - plot_x),
            h: f64::from(plot_b - plot_y),
        };
        if let Some(spec) = bubble {
            if excel_linear_bubble && !use_tight {
                if let (Some(plot_w), Some(plot_h)) = (bubble_plot_w, bubble_plot_h) {
                    let radii = bubble_radii(canvas, chart, spec, &plot);
                    if let Some(padded) =
                        excel_bubble_padded_series(chart, &radii, x_spec, plot_w, plot_h)
                    {
                        ext = Some(padded);
                        use_tight = true;
                        continue;
                    }
                }
            }
            if !use_tight && pass < 3 {
                ext = Some(bubble_extents(
                    canvas, chart, spec, &plot, &x_scale, &y_scale,
                ));
                pass += 1;
                continue;
            }
        }
        break (
            y_scale,
            y_ticks,
            y_labels,
            y_intervals,
            widest_tick,
            axis_x,
            plot_x,
            plot_y,
            inset_right,
            plot_r,
            plot_b,
            y_cross_interior,
            x_scale,
            x_cross_interior,
            x_ticks,
            x_labels,
            plot,
        );
    };
    if let Some(fill) = canvas.plot_fill.clone() {
        canvas.paint_plot(
            plot.x as i32,
            plot.y as i32,
            (plot.x + plot.w) as i32,
            (plot.y + plot.h) as i32,
            fill,
        )?;
    }
    let y_regular = (((y_scale.max - y_scale.min) / y_scale.major).round() * y_scale.major
        - (y_scale.max - y_scale.min))
        .abs()
        <= y_scale.major * 1e-8;
    let ticks = chart.val_ticks;
    let (y_major_out, y_major_in) = ticks.y.major.arms(
        canvas.dpi.scale_px(TICK_OUT),
        canvas.dpi.scale_px(CAT_MAJOR_IN),
    );
    let grid_left = if x_cross_interior {
        plot_x
    } else {
        axis_x - y_major_out
    };
    if chart.grid && y_regular {
        for i in 0..=y_intervals {
            let y = regular_grid_y(plot_y, plot_b, i, y_intervals);
            canvas.hline_i(grid_left, plot_r, y, axis_ink(chart.val_grid_line.as_ref()));
        }
    }
    let y_at = |value: f64| {
        y_map(
            value,
            y_scale.min,
            y_scale.max,
            &plot,
            y_scale.log_base,
            y_scale.reversed,
        )
    };
    let x_at = |value: f64| {
        x_map(
            value,
            x_scale.min,
            x_scale.max,
            &plot,
            x_scale.log_base,
            x_scale.reversed,
        )
    };
    if chart.grid && !y_regular {
        for value in &y_ticks {
            let y = y_at(*value).ceil() as i32;
            canvas.hline_i(grid_left, plot_r, y, axis_ink(chart.val_grid_line.as_ref()));
        }
    }
    if chart.grid_x {
        for value in &x_ticks {
            let x = x_at(*value).round() as i32;
            canvas.vline_i(x, plot_y, plot_b, INK);
        }
    }
    let y_parts = y_scale.major / y_scale.minor;
    let y_tick_x = if x_cross_interior || (matches!(host, ChartHost::Slide) && x_scale.reversed) {
        x_at(x_scale.crossing()).round() as i32
    } else {
        axis_x
    };
    let minor_arm = canvas.dpi.scale_px(VAL_MINOR_ARM);
    let (y_minor_out, y_minor_in) = ticks.y.minor.arms(minor_arm, minor_arm);
    if !y_scale.deleted && ticks.y.minor != TickMark::None {
        if y_regular && (y_parts - y_parts.round()).abs() < 1e-8 && (1.0..=100.0).contains(&y_parts)
        {
            draw_value_minor_ticks_sided(
                canvas,
                y_tick_x,
                plot_y,
                plot_b,
                y_intervals,
                y_parts.round() as i32,
                (y_minor_out, y_minor_in),
            );
        } else {
            for value in tick_values(y_scale.min + y_scale.minor, y_scale.max, y_scale.minor) {
                let at_major = (value - y_scale.min) / y_scale.major;
                if (at_major - at_major.round()).abs() < 1e-8 {
                    continue;
                }
                let y = y_at(value).round() as i32;
                canvas.hline_i(y_tick_x - y_minor_out, y_tick_x + y_minor_in, y, INK);
            }
        }
    }
    if let Some(spec) = bubble {
        draw_bubbles(
            canvas,
            chart,
            spec,
            &plot,
            &x_scale,
            &y_scale,
            font,
            gdi.as_ref(),
            label_px,
        );
    } else {
        draw_scatter(canvas, chart, &plot, &x_scale, &y_scale);
        draw_scatter_value_labels(
            canvas,
            chart,
            &plot,
            &x_scale,
            &y_scale,
            font,
            gdi.as_ref(),
            label_px,
        )?;
    }
    let axis_line_x = x_at(x_scale.crossing()).round() as i32;
    let axis_line_y = y_at(y_scale.crossing()).round() as i32;
    if !y_scale.deleted {
        canvas.vline_i(axis_line_x, plot_y, plot_b, INK);
    }
    let axis_hline_left = if x_cross_interior { plot_x } else { axis_x };
    if !x_scale.deleted {
        canvas.hline_i(axis_hline_left, plot_r, axis_line_y, INK);
    }
    let interior_y_ticks =
        x_cross_interior || (matches!(host, ChartHost::Slide) && x_scale.reversed);
    if !y_scale.deleted && ticks.y.major != TickMark::None {
        // Interior Y axis: the longer category-style outside arm. Edge axis:
        // the outside arm is the TICK_OUT grid lead; the inside arm is
        // painted explicitly (Excel majorTickMark cross / in).
        let (out, inside) = if interior_y_ticks {
            ticks.y.major.arms(
                canvas.dpi.scale_px(CAT_MAJOR),
                canvas.dpi.scale_px(CAT_MAJOR_IN),
            )
        } else {
            (y_major_out, y_major_in)
        };
        let x0 = if interior_y_ticks {
            axis_line_x
        } else {
            y_tick_x
        };
        for value in &y_ticks {
            let y = y_at(*value).round() as i32;
            canvas.hline_i(x0 - out, x0 + inside, y, INK);
        }
    }
    if !x_scale.deleted {
        let (out, inside) = ticks.x.major.arms(
            canvas.dpi.scale_px(CAT_MAJOR),
            canvas.dpi.scale_px(CAT_MAJOR_IN),
        );
        if ticks.x.major != TickMark::None {
            for value in &x_ticks {
                let x = x_at(*value).round() as i32;
                canvas.vline_i(x, axis_line_y - inside, axis_line_y + out, INK);
            }
        }
        let (out, inside) = ticks.x.minor.arms(minor_arm, minor_arm);
        if ticks.x.minor != TickMark::None {
            for value in tick_values(x_scale.min + x_scale.minor, x_scale.max, x_scale.minor) {
                let at_major = (value - x_scale.min) / x_scale.major;
                if (at_major - at_major.round()).abs() < 1e-8 {
                    continue;
                }
                let x = x_at(value).round() as i32;
                canvas.vline_i(x, axis_line_y - inside, axis_line_y + out, INK);
            }
        }
    }
    let y_label_axis = if x_cross_interior
        || (matches!(host, ChartHost::Slide)
            && x_scale.reversed
            && (x_scale.crossing() - x_scale.min).abs() <= 1e-12)
    {
        axis_line_x
    } else {
        axis_x
    };
    if y_scale.value_labels_visible() {
        for (tick, label) in y_ticks.iter().zip(&y_labels) {
            let y = y_at(*tick);
            let w = text_width(font, gdi.as_ref(), label, label_px);
            let h = text_height(font, label_px);
            draw_text(
                canvas,
                font,
                gdi.as_ref(),
                label,
                f64::from(y_label_axis) - w - f64::from(canvas.dpi.scale_px(TICK_GAP)),
                y - h / 2.0,
                label_px,
                INK,
            );
        }
    }
    let mut baseline = if y_cross_interior {
        f64::from(axis_line_y) + canvas.dpi.scale_f(10.0)
    } else if matches!(host, ChartHost::Slide) && y_scale.category_labels_above() {
        f64::from(axis_line_y) - canvas.dpi.scale_f(10.0) - text_height(font, label_px)
    } else {
        f64::from(canvas.h as i32 - canvas.plot_trailing(INSET_BOTTOM)) + canvas.dpi.scale_f(10.0)
    };
    if matches!(host, ChartHost::Slide)
        && chart.cat_axis_title.as_ref().is_some_and(|s| !s.is_empty())
        && !y_cross_interior
        && !y_scale.category_labels_above()
    {
        // Keep category labels just below the reserved plot, leaving the
        // bottom band for the cat title. Untitled scatter stays as before.
        baseline = f64::from(plot_b) + canvas.dpi.scale_f(10.0);
    }
    if x_scale.value_labels_visible() {
        for (tick, label) in x_ticks.iter().zip(&x_labels) {
            let x = x_at(*tick);
            let w = text_width(font, gdi.as_ref(), label, label_px);
            draw_text(
                canvas,
                font,
                gdi.as_ref(),
                label,
                x - w / 2.0,
                baseline,
                label_px,
                INK,
            );
        }
    }
    if matches!(host, ChartHost::Slide) {
        draw_axis_titles(
            canvas,
            font,
            gdi.as_ref(),
            label_px,
            &plot,
            y_label_axis,
            widest_tick,
            axis_line_y,
            chart.cat_axis_title.as_deref(),
            chart.val_axis_title.as_deref(),
            false,
        );
    }
    if !title_lines.is_empty() {
        let face = title_face.as_ref().or(gdi.as_ref());
        draw_chart_title(canvas, font, face, &title_lines, title_px, title_top);
    }
    if chart.legend_spec.default_right_geometry() {
        let legend_plot_r = canvas.w as i32 - inset_right;
        draw_legend(canvas, chart, font, gdi.as_ref(), label_px, legend_plot_r)?;
    } else {
        legend_layout.draw(canvas, chart, font)?;
    }
    if matches!(host, ChartHost::Excel) {
        canvas.finish_excel_frame(Some(&plot));
    } else {
        canvas.finish_slide_frame_lines(Some(&plot));
    }
    Ok(())
}

pub(super) fn x_of(value: f64, axis_min: f64, axis_max: f64, plot: &Rect) -> f64 {
    x_of_dir(value, axis_min, axis_max, plot, false)
}

pub(super) fn x_of_dir(
    value: f64,
    axis_min: f64,
    axis_max: f64,
    plot: &Rect,
    reversed: bool,
) -> f64 {
    x_map(value, axis_min, axis_max, plot, None, reversed)
}

pub(super) fn x_map(
    value: f64,
    axis_min: f64,
    axis_max: f64,
    plot: &Rect,
    log_base: Option<f64>,
    reversed: bool,
) -> f64 {
    let mut t = if let Some(base) = log_base {
        let lo = axis_min.log(base);
        let hi = axis_max.log(base);
        let v = value.max(axis_min).log(base);
        (v - lo) / (hi - lo).max(1e-12)
    } else {
        let span = (axis_max - axis_min).max(1e-12);
        (value - axis_min) / span
    };
    if reversed {
        t = 1.0 - t;
    }
    plot.x + t * plot.w
}

fn stroke_points_for_smooth_run(run: &[(f64, f64)], smooth: bool) -> Vec<(f64, f64)> {
    if smooth {
        close_enough_smooth_run(run)
    } else {
        run.to_vec()
    }
}

/// Close-enough interpolating cubic for official-like series `c:smooth=1`
/// (scatter or standard line). Catmull-Rom converted to cubic Bezier
/// (tension 0.5) with duplicated endpoints, sampled into a polyline.
/// Official F28 gold supports a per-series rule on a standard lineChart
/// (wrapper smooth=0); this is not a unique official-matrix lock and not
/// a unique endpoint / blank contract.
fn close_enough_smooth_run(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    const STEPS: usize = 24;
    if points.len() < 3 {
        return points.to_vec();
    }
    let n = points.len();
    let mut out = Vec::with_capacity((n - 1) * STEPS + 1);
    out.push(points[0]);
    for i in 0..n - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < n {
            points[i + 2]
        } else {
            points[n - 1]
        };
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
        for step in 1..=STEPS {
            let t = step as f64 / STEPS as f64;
            let u = 1.0 - t;
            let x = u * u * u * p1.0
                + 3.0 * u * u * t * c1.0
                + 3.0 * u * t * t * c2.0
                + t * t * t * p2.0;
            let y = u * u * u * p1.1
                + 3.0 * u * u * t * c1.1
                + 3.0 * u * t * t * c2.1
                + t * t * t * p2.1;
            out.push((x, y));
        }
    }
    out
}

pub(super) fn draw_scatter(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    x_scale: &axis::Scale,
    y_scale: &axis::Scale,
) {
    for ser in &chart.series {
        let color = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        let n = ser.values.len().max(ser.x_values.len());
        let mut run = Vec::new();
        let mut points = Vec::new();
        for i in 0..n {
            let x = ser.x_values.get(i).and_then(|v| *v);
            let y = ser.values.get(i).and_then(|v| *v);
            match (x, y) {
                (Some(x), Some(y)) if x.is_finite() && y.is_finite() => {
                    let px = x_map(
                        x.clamp(x_scale.min, x_scale.max),
                        x_scale.min,
                        x_scale.max,
                        plot,
                        x_scale.log_base,
                        x_scale.reversed,
                    );
                    let py = y_map(
                        y.clamp(y_scale.min, y_scale.max),
                        y_scale.min,
                        y_scale.max,
                        plot,
                        y_scale.log_base,
                        y_scale.reversed,
                    );
                    run.push((px, py));
                    points.push((px, py));
                }
                _ => {
                    if ser.line_visible && ser.line_width > 0.0 {
                        let pts = stroke_points_for_smooth_run(&run, ser.smooth);
                        stroke_run_style(
                            canvas,
                            &pts,
                            stroke::Style {
                                width: ser.line_width,
                                cap: ser.line_cap,
                            },
                            color,
                        );
                    }
                    run.clear();
                }
            }
        }
        if ser.line_visible && ser.line_width > 0.0 {
            let pts = stroke_points_for_smooth_run(&run, ser.smooth);
            stroke_run_style(
                canvas,
                &pts,
                stroke::Style {
                    width: ser.line_width,
                    cap: ser.line_cap,
                },
                color,
            );
        }
        if series_has_any_marker(ser) {
            let n_pts = ser.values.len().max(ser.x_values.len());
            let mut pi = 0;
            for i in 0..n_pts {
                let x = ser.x_values.get(i).and_then(|v| *v);
                let y = ser.values.get(i).and_then(|v| *v);
                match (x, y) {
                    (Some(x), Some(y)) if x.is_finite() && y.is_finite() => {
                        let (px, py) = points[pi];
                        pi += 1;
                        let (marker, marker_color, hollow, line) = series_point_marker(ser, i);
                        if !matches!(marker, MarkerKind::None) {
                            paint_marker_styled(
                                canvas,
                                marker,
                                px,
                                py,
                                marker_color.unwrap_or(color),
                                hollow,
                                line,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut samples = Vec::new();
        let n_pts = ser.values.len().max(ser.x_values.len());
        for i in 0..n_pts {
            let x = ser.x_values.get(i).and_then(|v| *v);
            let y = ser.values.get(i).and_then(|v| *v);
            if let (Some(x), Some(y)) = (x, y) {
                if x.is_finite() && y.is_finite() {
                    let px = x_map(
                        x.clamp(x_scale.min, x_scale.max),
                        x_scale.min,
                        x_scale.max,
                        plot,
                        x_scale.log_base,
                        x_scale.reversed,
                    );
                    samples.push((x, y, px));
                }
            }
        }
        let y_at = |v: f64| {
            y_map(
                v.clamp(y_scale.min, y_scale.max),
                y_scale.min,
                y_scale.max,
                plot,
                y_scale.log_base,
                y_scale.reversed,
            )
        };
        draw_official_like_trendline_err_bars(canvas, ser, &samples, y_at);
    }
}

pub(super) fn paint_bar(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let legend_layout = legend::Layout::new(canvas, chart, font)?;
    let label_px = canvas.dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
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
    let em = text_height(font, label_px).max(gdi.as_ref().map_or(0.0, |f| f.em_box()));
    let widest_cat = chart
        .categories
        .iter()
        .map(|label| text_width(font, cat_gdi, label, cat_px).ceil() as i32)
        .max()
        .unwrap_or(0);
    let mut axis_x = axis_x_of(widest_cat, canvas.dpi);
    let mut plot_x = axis_x + 1;
    let title_top = canvas.dpi.scale_f(4.0);
    // Official Excel 16.0 draws the value axis at the top when catAx is maxMin
    // (first category on top), and at the bottom when minMax, even if valAx
    // axPos is still `b`. Unused gutters reuse INSET_TOP; the label side reuses
    // INSET_BOTTOM. This is not a guessed 1px shift.
    let val_axis_at_top = !chart.cats_from_bottom;
    // tickLblPos=none releases the value-label gutter like delete=true, but
    // the axis line is still drawn (official F20-5).
    let val_labels = !chart.axis.deleted && !chart.axis.hide_tick_labels;
    // Official F21-5 secondary valAx is at the top (axPos=t, crosses=max)
    // while the primary stays at the bottom. Reserve both value-label gutters.
    // Close-enough composition, not a unique official-matrix lock.
    let sec_labels = chart
        .axis_secondary
        .as_ref()
        .is_some_and(|spec| !spec.deleted && !spec.hide_tick_labels)
        && !chart.secondary_line_on_right;
    let need_top_val = (val_axis_at_top && val_labels) || sec_labels;
    let need_bottom_val = !val_axis_at_top && val_labels;
    let val_gap = canvas.dpi.scale_f(10.0);
    let val_ink = tick_ink_height(font, val_gdi, val_px);
    let val_label_top = grown_band(
        canvas.plot_leading(INSET_BOTTOM),
        val_tick.is_some(),
        val_gap,
        val_ink,
    );
    let val_label_bottom = grown_band(
        canvas.plot_trailing(INSET_BOTTOM),
        val_tick.is_some(),
        val_gap,
        val_ink,
    );
    let unused_top = canvas.plot_leading(INSET_TOP);
    let unused_bottom = canvas.plot_trailing(INSET_TOP);
    let mut plot_y = if chart.title.is_some() {
        let mut y = titled_plot_y(
            canvas.dpi,
            host,
            title_face.as_ref(),
            gdi.as_ref(),
            font,
            label_px,
            title_lines.len(),
        );
        if need_top_val {
            y += val_label_top;
        }
        y
    } else if need_top_val {
        val_label_top
    } else {
        unused_top
    };
    let inset_right = legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi);
    let mut plot_r = canvas.w as i32 - inset_right;
    let mut plot_b = canvas.h as i32
        - if need_bottom_val {
            val_label_bottom
        } else {
            unused_bottom
        };
    if !chart.legend_spec.legacy {
        let reserve = legend_layout.reserve();
        axis_x += reserve[0];
        plot_x = axis_x + 1;
        plot_y += reserve[1];
        plot_r = canvas.w as i32 - 1 - canvas.plot_leading(INSET_TOP) - reserve[2];
        plot_b -= reserve[3];
        if plot_r <= plot_x || plot_b <= plot_y {
            return Err(legend::unsupported());
        }
    }
    // Official F26-5 line-on-right secondary uses a vertical budget, then
    // reserves the mirrored label column between the plot and the legend.
    // Close-enough composition of the F21 right-axis gutter, not a unique lock.
    let mixed_secondary_scale = if chart.secondary_line_on_right {
        if let Some(spec) = chart.axis_secondary {
            Some(axis::scale_values(
                chart
                    .series
                    .iter()
                    .filter(|ser| ser.on_secondary)
                    .flat_map(|ser| ser.values.iter().copied()),
                spec,
                axis::interval_budget_dpi(canvas.h, em, canvas.dpi),
            )?)
        } else {
            None
        }
    } else {
        None
    };
    let mut right_axis_x = plot_r;
    if let Some(sec) = mixed_secondary_scale.as_ref() {
        let labels: Vec<String> = tick_values(sec.min, sec.max, sec.major)
            .into_iter()
            .map(|v| fmt_tick_with(v, sec.tick_format))
            .collect();
        let widest = labels
            .iter()
            .map(|label| {
                let width = text_width(font, gdi.as_ref(), label, label_px);
                let hanging = if label.starts_with('-') {
                    text_width(font, gdi.as_ref(), "-", label_px) / 2.0
                } else {
                    0.0
                };
                (width - hanging).ceil() as i32
            })
            .max()
            .unwrap_or(0);
        let gutter = widest + canvas.dpi.scale_px(TICK_GAP);
        plot_r -= gutter;
        if plot_r <= plot_x {
            return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
        }
        right_axis_x = plot_r;
    }
    // Slide-only close-enough axis-title bands on a clustered bar: one
    // label-em left of the category labels for the rotated Category title,
    // and one band above a top value axis (or below a bottom value axis)
    // for the horizontal Value title. Not a unique official inset lock.
    if matches!(host, ChartHost::Slide) {
        let band = em.ceil() as i32;
        if chart.cat_axis_title.as_ref().is_some_and(|s| !s.is_empty()) {
            axis_x += band;
            plot_x = axis_x + 1;
            if plot_r <= plot_x {
                return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
            }
        }
        if chart.val_axis_title.as_ref().is_some_and(|s| !s.is_empty()) {
            if val_axis_at_top {
                plot_y += band;
            } else {
                plot_b -= band;
            }
            if plot_b <= plot_y {
                return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
            }
        }
    }
    let plot = Rect {
        x: f64::from(plot_x),
        y: f64::from(plot_y),
        w: f64::from(plot_r - plot_x),
        h: f64::from(plot_b - plot_y),
    };
    if let Some(fill) = canvas.plot_fill.clone() {
        canvas.paint_plot(
            plot.x as i32,
            plot.y as i32,
            (plot.x + plot.w) as i32,
            (plot.y + plot.h) as i32,
            fill,
        )?;
    }
    // 堆积、组合、对数和固定主单位仍用标签宽度加 1.8 个字号的水平预算。
    // Excel 普通无堆积单数值轴的线性自动主刻度从预算 10 起，按候选刻度实际
    // 格式化后的标签（含自动端点）缩小，直到这些标签能放进绘图区宽度。
    let widest_value_label = {
        let mut probes: Vec<f64> = vec![0.0];
        if let Some(v) = chart.axis.min {
            probes.push(v);
        }
        if let Some(v) = chart.axis.max {
            probes.push(v);
        }
        if chart.axis.min.is_none() || chart.axis.max.is_none() {
            let extents: Vec<Option<f64>> = if chart.stacking == Stacking::Stacked {
                stacked_extent_values(&chart.series)
            } else {
                chart
                    .series
                    .iter()
                    .flat_map(|ser| ser.values.iter().copied())
                    .collect()
            };
            for v in extents.into_iter().flatten().filter(|v| v.is_finite()) {
                probes.push(v);
            }
        }
        probes
            .iter()
            .map(|v| {
                text_width(
                    font,
                    val_gdi,
                    &fmt_tick_with(*v, chart.axis.tick_format),
                    val_px,
                )
            })
            .fold(0.0, f64::max)
    };
    let budget =
        axis::interval_budget_horizontal_labels(plot.w, widest_value_label, f64::from(val_px));
    let workbook_clustered = chart.excel_workbook
        && chart.kind == PlotKind::ClusteredBar
        && chart.stacking == Stacking::Clustered
        && chart.axis_secondary.is_none()
        && chart
            .series
            .iter()
            .all(|ser| ser.plot_kind == PlotKind::ClusteredBar);
    let plain_linear_auto =
        workbook_clustered && chart.axis.major.is_none() && chart.axis.log_base.is_none();
    let scale = if plain_linear_auto {
        let mut candidate = axis::scale(&chart.series, chart.axis, 10)?;
        for auto_budget in (1..10).rev() {
            let widths: Vec<f64> = tick_values(candidate.min, candidate.max, candidate.major)
                .into_iter()
                .map(|value| {
                    text_width(
                        font,
                        val_gdi,
                        &fmt_tick_with(value, candidate.tick_format),
                        val_px,
                    )
                })
                .collect();
            if axis::horizontal_labels_fit(plot.w, &widths, f64::from(val_px)) {
                break;
            }
            // 极窄的图可能无法再减少间隔，例如跨零的范围至少需要两格。
            // 这时保留仍能覆盖数据的尺度，避免整张图退回未实现。
            let Ok(smaller) = axis::scale(&chart.series, chart.axis, auto_budget) else {
                break;
            };
            candidate = smaller;
        }
        candidate
    } else if chart.axis_secondary.is_some() {
        axis::scale_values(
            chart
                .series
                .iter()
                .filter(|ser| !ser.on_secondary)
                .flat_map(|ser| ser.values.iter().copied()),
            chart.axis,
            budget,
        )?
    } else if chart.stacking == Stacking::Stacked && chart.axis.log_base.is_some() {
        stacked_log_scale(chart, budget)?
    } else if chart.stacking == Stacking::Stacked {
        // Official stacked Chart.Export auto bounds include the zero baseline.
        // Pinning min=0 skips scale_values' tight-cluster NI (raw_min in the
        // top sixth), which is for non-stacked one-sided data only.
        let mut stacked_axis = chart.axis;
        if stacked_axis.min.is_none() {
            stacked_axis.min = Some(0.0);
        }
        axis::scale_values(
            stacked_extent_values(&chart.series).into_iter(),
            stacked_axis,
            budget,
        )?
    } else {
        axis::scale(&chart.series, chart.axis, budget)?
    };
    let secondary_scale = if mixed_secondary_scale.is_some() {
        mixed_secondary_scale
    } else if let Some(spec) = chart.axis_secondary {
        Some(axis::scale_values(
            chart
                .series
                .iter()
                .filter(|ser| ser.on_secondary)
                .flat_map(|ser| ser.values.iter().copied()),
            spec,
            budget,
        )?)
    } else {
        None
    };
    let (axis_min, axis_max, step) = (scale.min, scale.max, scale.major);
    let ticks = if let Some(base) = scale.log_base {
        tick_values_log(axis_min, axis_max, base)
    } else {
        tick_values(axis_min, axis_max, step)
    };
    let tick_labels: Vec<String> = ticks
        .iter()
        .copied()
        .map(|v| fmt_tick_with(v, scale.tick_format))
        .collect();
    let axis_y = if val_axis_at_top { plot_y } else { plot_b };
    let (secondary_ticks, secondary_tick_labels) = if let Some(sec) = secondary_scale.as_ref() {
        let ticks = tick_values(sec.min, sec.max, sec.major);
        let labels: Vec<String> = ticks
            .iter()
            .copied()
            .map(|v| fmt_tick_with(v, sec.tick_format))
            .collect();
        (ticks, labels)
    } else {
        (Vec::new(), Vec::new())
    };
    // 主刻度、网格与条右缘共用 x_of 四舍五入，避免整数 ceil 网格与条端错开 1px。
    if chart.grid {
        for value in &ticks {
            let x = x_map(
                *value,
                axis_min,
                axis_max,
                &plot,
                scale.log_base,
                scale.reversed,
            )
            .round() as i32;
            canvas.vline_i(x, plot_y, plot_b, axis_ink(chart.val_grid_line.as_ref()));
        }
    }
    if chart.cat_grid {
        let n = chart.categories.len().max(1);
        for i in 0..n {
            let y = round_half_even(category_center_y(&plot, chart, i));
            canvas.hline_i(plot_x, plot_r, y, axis_ink(chart.cat_grid_line.as_ref()));
        }
    }
    // 工作簿普通横条只有一根数值轴，of_plot 会把它的刻度记在 y。
    let minor_mark = if workbook_clustered {
        chart.val_ticks.y.minor
    } else {
        TickMark::Cross
    };
    if !scale.deleted && minor_mark != TickMark::None {
        let arm = canvas.dpi.scale_px(VAL_MINOR_ARM);
        let (out, inside) = minor_mark.arms(arm, arm);
        // 底轴标签在下，顶轴标签在上。in 朝绘图区，out 朝标签。
        let (y0, y1) = if val_axis_at_top {
            (axis_y - out, axis_y + inside)
        } else {
            (axis_y - inside, axis_y + out)
        };
        for value in tick_values(axis_min + scale.minor, axis_max, scale.minor) {
            let at_major = (value - axis_min) / step;
            if (at_major - at_major.round()).abs() < 1e-8 {
                continue;
            }
            let x = x_map(
                value,
                axis_min,
                axis_max,
                &plot,
                scale.log_base,
                scale.reversed,
            )
            .round() as i32;
            canvas.vline_i(x, y0, y1, INK);
        }
    }
    if scale.reversed && chart.series.iter().any(|s| s.value_label.is_some()) {
        return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
    }
    if let Some(sec) = secondary_scale.as_ref() {
        if chart.secondary_line_on_right {
            // Official F26-5: primary clustered bars, then a standard line in
            // column orientation on the right valAx. Close-enough; not a
            // general F26 combo lock.
            draw_clustered_bars(
                canvas,
                chart,
                &plot,
                axis_min,
                axis_max,
                scale.crossing(),
                scale.reversed,
                Some(false),
            );
            draw_lines(
                canvas,
                chart,
                &plot,
                sec.min,
                sec.max,
                sec.log_base,
                sec.reversed,
                Some(true),
            )?;
            if chart
                .series
                .iter()
                .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::StandardArea)
            {
                draw_areas(
                    canvas,
                    chart,
                    &plot,
                    sec.min,
                    sec.max,
                    sec.crossing(),
                    sec.reversed,
                    Some(true),
                )?;
            }
            if chart
                .series
                .iter()
                .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::ClusteredColumn)
            {
                draw_bars(
                    canvas,
                    chart,
                    &plot,
                    sec.min,
                    sec.max,
                    sec.major,
                    sec.log_base,
                    sec.crossing(),
                    sec.reversed,
                    Some(true),
                );
            }
        } else {
            // Official same-type secondary bars overlap in the same category
            // slots: each wrapper is a one-series cluster. Paint primary first.
            draw_clustered_bars(
                canvas,
                chart,
                &plot,
                axis_min,
                axis_max,
                scale.crossing(),
                scale.reversed,
                Some(false),
            );
            draw_clustered_bars(
                canvas,
                chart,
                &plot,
                sec.min,
                sec.max,
                sec.crossing(),
                sec.reversed,
                Some(true),
            );
        }
    } else {
        // Shared-primary bar+area: paint the area in bar coordinates first,
        // then the clustered bars. Close-enough; not a general F26 lock.
        if chart
            .series
            .iter()
            .any(|ser| ser.plot_kind == PlotKind::StandardArea)
        {
            draw_areas_horizontal(
                canvas,
                chart,
                &plot,
                axis_min,
                axis_max,
                scale.crossing(),
                scale.reversed,
                None,
            )?;
        }
        draw_clustered_bars(
            canvas,
            chart,
            &plot,
            axis_min,
            axis_max,
            scale.crossing(),
            scale.reversed,
            None,
        );
        // bar+col: official keeps bar-axis display (cats on the left, values
        // at the bottom) and still paints barDir=col as vertical columns on
        // that plot. Reuse the existing column geometry; residuals stay
        // under review. Excel leftover gates do not reach here.
        if chart
            .series
            .iter()
            .any(|ser| ser.plot_kind == PlotKind::ClusteredColumn)
        {
            draw_bars(
                canvas,
                chart,
                &plot,
                axis_min,
                axis_max,
                step,
                scale.log_base,
                scale.crossing(),
                scale.reversed,
                None,
            );
        }
        // Shared-primary bar+line: paint the line in bar coordinates after
        // the bars. Close-enough; not a general F26 combo lock.
        if chart
            .series
            .iter()
            .any(|ser| ser.plot_kind == PlotKind::StandardLine)
        {
            draw_lines_horizontal(
                canvas,
                chart,
                &plot,
                axis_min,
                axis_max,
                scale.reversed,
                None,
            )?;
        }
    }
    draw_horizontal_value_labels(
        canvas,
        chart,
        &plot,
        axis_min,
        axis_max,
        font,
        gdi.as_ref(),
        label_px,
        scale.reversed,
    )?;
    let zero_x = x_map(
        scale.crossing(),
        axis_min,
        axis_max,
        &plot,
        scale.log_base,
        scale.reversed,
    )
    .round() as i32;
    if !chart.cat_ax_deleted {
        canvas.vline_i(
            zero_x,
            plot_y,
            plot_b,
            axis_ink(chart.cat_axis_line.as_ref()),
        );
        if chart.bar_midcat {
            let n = chart.categories.len().max(1);
            for i in 0..n {
                let y = round_half_even(category_y_midcat(&plot, i, n, chart.cats_from_bottom));
                canvas.hline_i(
                    zero_x - canvas.dpi.scale_px(CAT_MAJOR),
                    zero_x + canvas.dpi.scale_px(CAT_MAJOR_IN),
                    y,
                    INK,
                );
            }
        } else {
            draw_cat_ticks_y(
                canvas,
                chart.categories.len(),
                plot.y,
                plot.y + plot.h + 1.0,
                zero_x,
                chart.cats_from_bottom,
            );
        }
    }
    if !scale.deleted {
        stroke_axis_ink(
            canvas,
            plot_x,
            axis_y,
            plot_r,
            axis_y,
            chart.val_axis_line.as_ref(),
        );
    }
    // With an interior autoZero crossing, official category labels sit next
    // to that axis rather than remaining in the unused left label gutter.
    // Preserve edge-axis geometry and all plot gutters; this only moves ink.
    let cat_label_axis_x = if axis_min < scale.crossing() && scale.crossing() < axis_max {
        zero_x
    } else {
        axis_x
    };
    // 数值标签在顶轴上方或底轴下方，跟随官方 maxMin/minMax。
    for (i, label) in chart.categories.iter().enumerate() {
        if !cat_label_visible(chart, i) {
            continue;
        }
        let mid = category_center_y(&plot, chart, i);
        let w = text_width(font, cat_gdi, label, cat_px);
        let h = if cat_tick.is_some() {
            tick_ink_height(font, cat_gdi, cat_px)
        } else {
            text_height(font, cat_px)
        };
        draw_text(
            canvas,
            font,
            cat_gdi,
            label,
            f64::from(cat_label_axis_x) - w - f64::from(canvas.dpi.scale_px(TICK_GAP)),
            mid - h / 2.0,
            cat_px,
            INK,
        );
    }
    if scale.value_labels_visible() {
        let tick_h = if val_tick.is_some() {
            val_ink
        } else {
            text_height(font, label_px)
        };
        let label_top = if val_axis_at_top {
            f64::from(axis_y) - val_gap - tick_h
        } else {
            f64::from(axis_y) + val_gap
        };
        for (tick, label) in ticks.iter().zip(&tick_labels) {
            let w = text_width(font, val_gdi, label, val_px);
            let x = x_map(
                *tick,
                axis_min,
                axis_max,
                &plot,
                scale.log_base,
                scale.reversed,
            ) - w / 2.0;
            draw_text(canvas, font, val_gdi, label, x, label_top, val_px, INK);
        }
    }
    if let Some(sec) = secondary_scale.as_ref() {
        if chart.secondary_line_on_right {
            canvas.vline_i(right_axis_x, plot_y, plot_b, INK);
            if sec.value_labels_visible() {
                draw_right_tick_labels(
                    canvas,
                    font,
                    gdi.as_ref(),
                    label_px,
                    &plot,
                    right_axis_x,
                    &secondary_ticks,
                    &secondary_tick_labels,
                    sec.min,
                    sec.max,
                    sec.log_base,
                    sec.reversed,
                );
            }
        } else {
            let top_y = plot_y;
            canvas.hline_i(plot_x, plot_r, top_y, INK);
            for value in tick_values(sec.min + sec.minor, sec.max, sec.minor) {
                let at_major = (value - sec.min) / sec.major;
                if (at_major - at_major.round()).abs() < 1e-8 {
                    continue;
                }
                let x = x_map(value, sec.min, sec.max, &plot, sec.log_base, sec.reversed).round()
                    as i32;
                canvas.vline_i(
                    x,
                    top_y - canvas.dpi.scale_px(VAL_MINOR_ARM),
                    top_y + canvas.dpi.scale_px(VAL_MINOR_ARM),
                    INK,
                );
            }
            if sec.value_labels_visible() {
                let tick_h = text_height(font, label_px);
                let label_top = f64::from(top_y) - canvas.dpi.scale_f(10.0) - tick_h;
                for (tick, label) in secondary_ticks.iter().zip(&secondary_tick_labels) {
                    let w = text_width(font, gdi.as_ref(), label, label_px);
                    let x =
                        x_map(*tick, sec.min, sec.max, &plot, sec.log_base, sec.reversed) - w / 2.0;
                    draw_text(
                        canvas,
                        font,
                        gdi.as_ref(),
                        label,
                        x,
                        label_top,
                        label_px,
                        INK,
                    );
                }
            }
        }
    }
    if matches!(host, ChartHost::Slide) {
        draw_bar_axis_titles(
            canvas,
            font,
            gdi.as_ref(),
            label_px,
            &plot,
            axis_x,
            widest_cat,
            axis_y,
            val_axis_at_top,
            chart.cat_axis_title.as_deref(),
            chart.val_axis_title.as_deref(),
        );
    }
    if !title_lines.is_empty() {
        let face = title_face.as_ref().or(gdi.as_ref());
        draw_chart_title(canvas, font, face, &title_lines, title_px, title_top);
    }
    if chart.legend_spec.default_right_geometry() {
        let legend_plot_r = canvas.w as i32 - inset_right;
        draw_legend(canvas, chart, font, gdi.as_ref(), label_px, legend_plot_r)?;
    } else {
        legend_layout.draw(canvas, chart, font)?;
    }
    if matches!(host, ChartHost::Excel) {
        canvas.finish_excel_frame(Some(&plot));
    } else {
        canvas.finish_slide_frame_lines(Some(&plot));
    }
    Ok(())
}

pub(super) fn paint_pie(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let unsupported = || Error::with_path(ErrorKind::ChartImageUnsupported, "id");
    if chart.series.len() != 1 {
        return Err(unsupported());
    }
    let standard_pie =
        chart.hole_size.is_none() && chart.other.is_none() && chart.chart3d.is_none();
    let excel_overlay = chart.excel_workbook
        && matches!(host, ChartHost::Excel)
        && standard_pie
        && chart.legend_spec.official_like_pie_overlay_legend();
    let pie_manual = chart.excel_workbook
        && matches!(host, ChartHost::Excel)
        && standard_pie
        && chart.legend_spec.official_like_pie_manual_legend();
    if chart.legend.is_some()
        && !(chart.legend_spec.default_right_ink()
            || (standard_pie && chart.legend_spec.official_like_pie_auto_legend())
            || excel_overlay
            || pie_manual)
    {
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
    // Public Office PlotArea probes: the pie is not an inscribed circle of
    // the whole host. Title and right legend bands are removed first; Office
    // then contracts the shorter side by 7/8 and reserves 11 pt on each side.
    // These are point-space layout values, not export-pixel corrections.
    // ChartTitle TextFrame2 has 3.6 pt top/bottom margins; reserve the
    // additional 6 pt title/plot separation. Font fallback can still differ
    // from the host theme and remains a separately reported layout residual.
    let title_band = pie_title_band(
        canvas.dpi,
        title_face.as_ref(),
        font,
        label_px,
        title_lines.len(),
    );
    // 显式手动布局目标不预留右侧带，省略目标仍保留。
    let side_legend = (!pie_manual || chart.legend_spec.pie_manual_reserves_auto_band())
        && matches!(
            chart.legend,
            Some(LegendPos::Right | LegendPos::Left | LegendPos::TopRight)
        );
    let legend_band = if side_legend {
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
        // LegendEntry has 1.5 pt padding on either side. Its square key
        // measures 45% of the font line box; the entry reserves 2.5 keys
        // including its side spaces. The plot/legend separation is 6 pt.
        widest + line * 0.45 * 2.5 + canvas.dpi.pt_to_px_font(9.0)
    } else {
        0.0
    };
    // Horizontal-band height uses existing pie key/gap/pad tokens, not a
    // Cartesian reserve and not a new official constant.
    let horiz_band = if matches!(chart.legend, Some(LegendPos::Top | LegendPos::Bottom)) {
        f64::from(
            canvas.dpi.scale_px(LEGEND_SWATCH)
                + canvas.dpi.scale_px(LEGEND_PLOT_GAP)
                + canvas.dpi.scale_px(LEGEND_PAD),
        )
    } else {
        0.0
    };
    let left_band = if chart.legend == Some(LegendPos::Left) {
        legend_band
    } else {
        0.0
    };
    let right_band = if matches!(chart.legend, Some(LegendPos::Right | LegendPos::TopRight)) {
        legend_band
    } else {
        0.0
    };
    let top_legend_band = if chart.legend == Some(LegendPos::Top) {
        horiz_band
    } else {
        0.0
    };
    let bottom_band = if chart.legend == Some(LegendPos::Bottom) {
        horiz_band
    } else {
        0.0
    };
    // 叠加时饼框不预留图例边带；色块仍按 overlay=0 的预留框定位。
    let reserved_plot = pie_plot_bounds_reserved(
        f64::from(canvas.w),
        f64::from(canvas.h),
        title_band,
        left_band,
        right_band,
        top_legend_band,
        bottom_band,
        canvas.dpi,
    )
    .ok_or_else(unsupported)?;
    let overlay_plot = if excel_overlay {
        Some(
            pie_plot_bounds_reserved(
                f64::from(canvas.w),
                f64::from(canvas.h),
                title_band,
                0.0,
                0.0,
                0.0,
                0.0,
                canvas.dpi,
            )
            .ok_or_else(unsupported)?,
        )
    } else {
        None
    };
    let plot = overlay_plot.as_ref().unwrap_or(&reserved_plot);
    let inset_right = if matches!(chart.legend, Some(LegendPos::Right | LegendPos::TopRight)) {
        pie_legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi)
    } else {
        canvas.dpi.scale_px(INSET_TOP)
    };
    if let Some(fill) = canvas.plot_fill.clone() {
        canvas.paint_fractional_plot(plot, fill)?;
    }
    draw_pie_slices(canvas, chart, plot);
    draw_pie_value_labels(canvas, chart, plot, font, gdi.as_ref(), label_px, host)?;
    if !title_lines.is_empty() {
        let face = title_face.as_ref().or(gdi.as_ref());
        draw_chart_title(canvas, font, face, &title_lines, title_px, title_top);
    }
    if pie_manual {
        draw_pie_manual_legend(canvas, chart, font, gdi.as_ref(), label_px)?;
    } else if chart.legend == Some(LegendPos::Right) {
        let legend_plot_r = canvas.w as i32 - inset_right;
        draw_pie_legend(canvas, chart, font, gdi.as_ref(), label_px, legend_plot_r);
    } else if let Some(pos) = chart.legend {
        draw_pie_legend_pos(
            canvas,
            chart,
            font,
            gdi.as_ref(),
            label_px,
            pos,
            &reserved_plot,
            canvas.w as i32 - inset_right,
        );
    }
    if matches!(host, ChartHost::Excel) {
        canvas.finish_excel_frame(Some(plot));
    } else {
        canvas.finish_slide_frame_lines(Some(plot));
    }
    Ok(())
}

/// Auto-layout of the supported flat pie, in host-local pixels. The bands
/// include the title/legend padding. Public Excel/PowerPoint PlotArea values
/// have a 4 pt chart-local origin; host coordinates already include that origin.
pub(super) fn pie_plot_bounds(
    width: f64,
    height: f64,
    title_band: f64,
    legend_band: f64,
    dpi: RenderDpi,
) -> Option<Rect> {
    // Existing right-band (or no-legend) contract: the band is taken from
    // the right. Kept as a thin wrapper so locked PlotArea tests stay
    // bit-identical.
    pie_plot_bounds_reserved(width, height, title_band, 0.0, legend_band, 0.0, 0.0, dpi)
}

/// Pie square in a reserved rectangle. `pie_plot_bounds(w,h,title,right,dpi)`
/// is exactly this with only `right_band` set. Left/top/bottom bands are the
/// F39 close-enough reserves; they do not change the locked diameter
/// formula, and they are not a unique five-position official lock or a
/// new 0.875 guess.
pub(super) fn pie_plot_bounds_reserved(
    width: f64,
    height: f64,
    title_band: f64,
    left_band: f64,
    right_band: f64,
    top_legend_band: f64,
    bottom_band: f64,
    dpi: RenderDpi,
) -> Option<Rect> {
    let available_width = width - left_band - right_band;
    let available_height = height - title_band - top_legend_band - bottom_band;
    let diameter = available_width.min(available_height) * 0.875 - dpi.pt_to_px_font(22.0);
    (diameter > 1.0).then_some(Rect {
        x: left_band + (available_width - diameter) / 2.0,
        y: title_band + top_legend_band + (available_height - diameter) / 2.0,
        w: diameter,
        h: diameter,
    })
}

pub(super) fn pie_slice_fill(chart: &ColumnChart, index: usize) -> SliceFill {
    if let Some(Some(fill)) = chart.point_fills.get(index) {
        return fill.clone();
    }
    // RGB cache of a non-noFill dPt override; point_fills already won above
    // when both are populated together.
    if let Some(Some(color)) = chart.point_colors.get(index) {
        return SliceFill::solid(*color, 255);
    }
    if let Some(fill) = chart.series_fill.clone() {
        return fill;
    }
    let color = if chart.vary_points {
        chart.accents[index % 6]
    } else {
        chart.series[0]
            .color
            .unwrap_or(chart.accents[chart.series[0].slot % 6])
    };
    SliceFill::solid(color, 255)
}

pub(super) fn pie_legend_items(chart: &ColumnChart) -> Vec<(String, SliceFill)> {
    let ser = &chart.series[0];
    chart
        .categories
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            // Official Excel still lists omitted/blank categories in the pie
            // legend and keeps their accent slot, even though they take no slice.
            match ser.values.get(index).copied().flatten() {
                // Official Excel still lists omitted/blank/zero categories in
                // the pie legend and keeps their accent slot. Finite negatives
                // stay in the legend as well, because they take a |v| slice.
                Some(value) if !value.is_finite() => None,
                _ => Some((name.clone(), pie_slice_fill(chart, index))),
            }
        })
        .collect()
}

pub(super) fn pie_legend_right_inset(
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    dpi: RenderDpi,
) -> i32 {
    let from_layout = gdi.is_some();
    let widest = pie_legend_items(chart)
        .into_iter()
        .map(|(name, _)| match gdi {
            Some(face) => face.layout_width(&name),
            None => text_width(font, None, &name, px),
        })
        .fold(0.0, f64::max);
    let name_px = if from_layout {
        widest as i32
    } else {
        widest.ceil() as i32
    };
    let need = dpi.scale_px(LEGEND_PLOT_GAP)
        + dpi.scale_px(LEGEND_SWATCH)
        + legend_filled_key_reserve_gap(dpi)
        + name_px
        + dpi.scale_px(LEGEND_PAD);
    need.max(dpi.scale_px(INSET_RIGHT))
}

/// Typographic top for a legend label that shares a bottom edge with the
/// filled key. `draw_text` takes typographic top; the GDI baseline is
/// `top + line_height()` (TEXTMETRIC ascent). Official 106 dpi Chart.Export
/// year ink for lining figures sits on that baseline, and the baseline
/// should sit on the last swatch pixel (`y + swatch_h - 1`). Not a unique
/// Office lock and not a typography rewrite: this only changes where the
/// already-drawn cell is placed. Fontdue fallback uses the same ascent rule.
pub(super) fn legend_filled_label_top(
    swatch_y: i32,
    swatch_h: i32,
    gdi: Option<&super::super::chart_gdi::Face>,
    font: Option<&Font>,
    px: f32,
) -> f64 {
    let baseline = f64::from(swatch_y + swatch_h - 1);
    let ascent = if let Some(face) = gdi {
        face.line_height()
    } else if let Some(font) = font {
        font.horizontal_line_metrics(px)
            .map(|item| f64::from(item.ascent))
            .unwrap_or(f64::from(px))
    } else {
        return f64::from(swatch_y);
    };
    baseline - ascent
}

pub(super) fn draw_pie_legend(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    plot_r: i32,
) {
    let x = plot_r + canvas.dpi.scale_px(LEGEND_PLOT_GAP);
    draw_pie_legend_at(canvas, chart, font, gdi, px, x);
}

pub(super) fn draw_pie_legend_at(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    x: i32,
) {
    let items = pie_legend_items(chart);
    let n = items.len() as i32;
    if n == 0 {
        return;
    }
    let pitch = canvas.dpi.scale_px(24);
    let block = pitch * (n - 1) + canvas.dpi.scale_px(LEGEND_SWATCH);
    let title_band = if chart.title.is_some() {
        canvas.dpi.scale_px(LEGEND_TITLE_BAND)
    } else {
        0
    };
    let mut y = (title_band + canvas.h as i32 - block) / 2;
    for (name, fill) in items {
        if let Some(grad) = fill.linear.as_ref() {
            // Close-enough key: the swatch's own rectangle, not the pie
            // square and not a unique official legend-gradient lock.
            canvas.fill_linear_rect(
                x,
                y,
                x + canvas.dpi.scale_px(LEGEND_SWATCH),
                y + canvas.dpi.scale_px(LEGEND_SWATCH),
                grad,
            );
        } else if fill.alpha > 0 {
            canvas.fill_rect_cov(
                x,
                y,
                x + canvas.dpi.scale_px(LEGEND_SWATCH),
                y + canvas.dpi.scale_px(LEGEND_SWATCH),
                fill.color,
                fill.alpha,
            );
        }
        let swatch_h = canvas.dpi.scale_px(LEGEND_SWATCH);
        draw_text(
            canvas,
            font,
            gdi,
            &name,
            f64::from(x + swatch_h + canvas.filled_key_gap()),
            legend_filled_label_top(y, swatch_h, gdi, font, px),
            px,
            INK,
        );
        y += pitch;
    }
}

fn paint_pie_legend_entry(
    canvas: &mut Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    x: i32,
    y: i32,
    name: &str,
    fill: &SliceFill,
) {
    let swatch = canvas.dpi.scale_px(LEGEND_SWATCH);
    if let Some(patt) = fill.pattern.as_ref() {
        canvas.fill_pattern_rect(x, y, x + swatch, y + swatch, patt);
    } else if let Some(grad) = fill.linear.as_ref() {
        canvas.fill_linear_rect(x, y, x + swatch, y + swatch, grad);
    } else if fill.alpha > 0 {
        canvas.fill_rect_cov(x, y, x + swatch, y + swatch, fill.color, fill.alpha);
    }
    draw_text(
        canvas,
        font,
        gdi,
        name,
        f64::from(x + swatch + canvas.filled_key_gap()),
        legend_filled_label_top(y, swatch, gdi, font, px),
        px,
        INK,
    );
}

/// Close-enough l/t/b/tr pie legend. Right keeps `draw_pie_legend`.
/// Keys stay LTR (label to the right of the swatch); left is a side
/// reserve, not a mirrored key/text cluster. Top/bottom use the existing
/// `LEGEND_PLOT_GAP` as the shared boundary with the pie square. TopRight
/// reuses the right-band x and top-aligns with the pie square. Not a
/// unique official-matrix lock and not a Cartesian reserve copy.
pub(super) fn draw_pie_legend_pos(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    pos: LegendPos,
    plot: &Rect,
    plot_r: i32,
) {
    if pos == LegendPos::Right {
        draw_pie_legend(canvas, chart, font, gdi, px, plot_r);
        return;
    }
    let items = pie_legend_items(chart);
    let n = items.len() as i32;
    if n == 0 {
        return;
    }
    let pitch = canvas.dpi.scale_px(24);
    let swatch = canvas.dpi.scale_px(LEGEND_SWATCH);
    let gap = canvas.dpi.scale_px(LEGEND_PLOT_GAP);
    let pad = canvas.dpi.scale_px(LEGEND_PAD);
    let block = pitch * (n - 1) + swatch;
    let title_band = if chart.title.is_some() {
        canvas.dpi.scale_px(LEGEND_TITLE_BAND)
    } else {
        0
    };
    match pos {
        LegendPos::Left => {
            let mut y = (title_band + canvas.h as i32 - block) / 2;
            let x = pad;
            for (name, fill) in items {
                paint_pie_legend_entry(canvas, font, gdi, px, x, y, &name, &fill);
                y += pitch;
            }
        }
        LegendPos::TopRight => {
            let x = plot_r + gap;
            let mut y = plot.y.round() as i32;
            for (name, fill) in items {
                paint_pie_legend_entry(canvas, font, gdi, px, x, y, &name, &fill);
                y += pitch;
            }
        }
        LegendPos::Top => {
            let mut x = (canvas.w as i32 - block) / 2;
            let y = plot.y.round() as i32 - gap - swatch;
            for (name, fill) in items {
                paint_pie_legend_entry(canvas, font, gdi, px, x, y, &name, &fill);
                x += pitch;
            }
        }
        LegendPos::Bottom => {
            let mut x = (canvas.w as i32 - block) / 2;
            let y = (plot.y + plot.h).round() as i32 + gap;
            for (name, fill) in items {
                paint_pie_legend_entry(canvas, font, gdi, px, x, y, &name, &fill);
                x += pitch;
            }
        }
        LegendPos::Right => {}
    }
}

/// 把饼图类目项排进已经算好的手动图例框。框坐标复用柱形图同一套
/// 图表分数公式，但不走柱形图的系列图例绘制。
fn draw_pie_manual_legend(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
) -> Result<(), Error> {
    let frame = chart.legend_spec.pie_manual_frame(canvas)?;
    if frame.w <= 0.0 || frame.h <= 0.0 {
        return Ok(());
    }
    let items = pie_legend_items(chart);
    if items.is_empty() {
        return Ok(());
    }
    let swatch = canvas.dpi.scale_px(LEGEND_SWATCH);
    let pitch = canvas.dpi.scale_px(24);
    let gap = canvas.filled_key_gap();
    let widths: Vec<f64> = items
        .iter()
        .map(|(name, _)| {
            let text = match gdi {
                Some(face) => face.typo_width(name),
                None => text_width(font, None, name, px),
            };
            f64::from(swatch + gap) + text
        })
        .collect();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row = Vec::new();
    let mut used = 0.0;
    let max_w = frame.w.max(1.0);
    for (idx, width) in widths.iter().enumerate() {
        let need = if row.is_empty() {
            *width
        } else {
            used + f64::from(gap) + *width
        };
        if !row.is_empty() && need > max_w {
            rows.push(std::mem::take(&mut row));
            used = 0.0;
        }
        if !row.is_empty() {
            used += f64::from(gap);
        }
        row.push(idx);
        used += *width;
    }
    if !row.is_empty() {
        rows.push(row);
    }
    let block_h = pitch as f64 * rows.len() as f64;
    let mut y = frame.y + (frame.h - block_h) / 2.0;
    for row in rows {
        let row_w = row.iter().map(|idx| widths[*idx]).sum::<f64>()
            + f64::from(gap) * row.len().saturating_sub(1) as f64;
        let mut x = frame.x + (frame.w - row_w) / 2.0;
        let key_y = y + (pitch as f64 - f64::from(swatch)) / 2.0;
        for idx in row {
            let (name, fill) = &items[idx];
            paint_pie_legend_entry(
                canvas,
                font,
                gdi,
                px,
                x.round() as i32,
                key_y.round() as i32,
                name,
                fill,
            );
            x += widths[idx] + f64::from(gap);
        }
        y += pitch as f64;
    }
    Ok(())
}

pub(super) fn draw_pie_slices(canvas: &mut Canvas, chart: &ColumnChart, plot: &Rect) {
    let ser = &chart.series[0];
    // Official Chart.Export of mixed-sign pies matches the same categories
    // at |v|, not a skip-zero or omitted-category layout.
    let sum: f64 = ser
        .values
        .iter()
        .flatten()
        .filter(|value| value.is_finite() && value.abs() > 0.0)
        .map(|value| value.abs())
        .sum();
    if !sum.is_finite() || sum <= 0.0 {
        return;
    }
    let cx = plot.x + plot.w / 2.0;
    let cy = plot.y + plot.h / 2.0;
    let radius = plot.w.min(plot.h) / 2.0;
    if radius <= 0.5 {
        return;
    }
    // Official Excel 16 series explosion shrinks the pie about the same
    // center by 1/(1+e/100) and offsets every slice along its bisector by
    // (e/100)*R' so the outer radius stays R. A single dPt explosion leaves
    // the other slices and R unchanged and offsets only that slice by
    // (e/100)*R along its bisector. Series and dPt explosion together are
    // not uniquely locked and stay NI at read time.
    let series_exp = chart.pie_explosion;
    let scale = if series_exp > 0.0 {
        1.0 / (1.0 + series_exp / 100.0)
    } else {
        1.0
    };
    let r_draw = radius * scale;
    let mut start = chart.first_slice_ang.rem_euclid(360.0);
    for (index, value) in ser.values.iter().enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() || value.abs() <= 0.0 {
            continue;
        }
        let end = start + 360.0 * (value.abs() / sum);
        let mid = (start + end) / 2.0;
        let point_exp = chart.point_explosions.get(index).copied().unwrap_or(0.0);
        let offset = if series_exp > 0.0 {
            (series_exp / 100.0) * r_draw
        } else {
            (point_exp / 100.0) * radius
        };
        let mid_rad = mid.to_radians();
        let ox = cx + mid_rad.sin() * offset;
        let oy = cy - mid_rad.cos() * offset;
        let fill = pie_slice_fill(chart, index);
        if let Some(patt) = fill.pattern.as_ref() {
            // Official series pattFill is one pattern field over the pie
            // or ring; a dPt pattFill covers only that slice. Sampling
            // stays in canvas pixel space (existing pattern RULE). Slice
            // outlines are not invented.
            if let Some(hole) = chart.hole_size {
                let inner = r_draw * (hole / 100.0).clamp(0.05, 0.95);
                canvas.fill_ring_wedge_pattern(ox, oy, inner, r_draw, start, end, patt);
            } else {
                canvas.fill_wedge_pattern(ox, oy, r_draw, start, end, patt);
            }
        } else if let Some(grad) = fill.linear.as_ref() {
            // Sample in the existing pie plot square (the diameter box after
            // title/legend reserve), not the F06 chart-frame rectangle and
            // not a per-wedge rotated local box. Official F38 gold is one
            // linear field over that pie square.
            if let Some(hole) = chart.hole_size {
                let inner = r_draw * (hole / 100.0).clamp(0.05, 0.95);
                canvas.fill_ring_wedge_linear(
                    ox, oy, inner, r_draw, start, end, grad, plot.x, plot.y, plot.w, plot.h,
                );
            } else {
                canvas.fill_wedge_linear(
                    ox, oy, r_draw, start, end, grad, plot.x, plot.y, plot.w, plot.h,
                );
            }
        } else if fill.alpha > 0 {
            if let Some(hole) = chart.hole_size {
                let inner = r_draw * (hole / 100.0).clamp(0.05, 0.95);
                canvas.fill_ring_wedge(ox, oy, inner, r_draw, start, end, fill.color, fill.alpha);
            } else {
                canvas.fill_wedge(ox, oy, r_draw, start, end, fill.color, fill.alpha);
            }
        }
        start = end;
    }
}

pub(super) fn paint(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    if chart.chart3d.is_some() {
        paint_3d(canvas, chart, font, host)?;
        // 只收尾图表区域外框，不把三维相机视口当作矩形绘图区。
        match host {
            ChartHost::Excel => canvas.finish_excel_frame(None),
            ChartHost::Slide => canvas.finish_slide_frame_lines(None),
        }
        return Ok(());
    }
    if let Some(spec) = chart.other.as_ref() {
        return match spec.kind {
            OtherKind::OfPie => paint_of_pie(canvas, chart, font, host),
            OtherKind::Radar => paint_radar(canvas, chart, font, host),
            OtherKind::Bubble => paint_scatter(canvas, chart, font, host),
            OtherKind::Stock => paint_stock(canvas, chart, font, host),
            OtherKind::SurfaceTop => paint_surface_top(canvas, chart, font, host),
        };
    }
    if matches!(chart.kind, PlotKind::Scatter { .. }) {
        return paint_scatter(canvas, chart, font, host);
    }
    if chart.kind == PlotKind::ClusteredBar {
        return paint_bar(canvas, chart, font, host);
    }
    if chart.kind == PlotKind::Pie {
        return paint_pie(canvas, chart, font, host);
    }
    let legend_layout = legend::Layout::new(canvas, chart, font)?;
    let label_px = canvas.dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
    // 另有一条数值轴时不采用轴字号，避免改动未证实的多轴布局。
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
    // Use the full supplied font line box, not just the GDI raster ascent.
    // Glyph drawing can use the existing GDI fallback; label packing must reserve
    // the larger declared line box so the two paths cannot over-pack the axis.
    let em = text_height(font, label_px)
        .max(gdi.as_ref().map_or(0.0, |f| f.em_box()))
        .max(calibri_line_height(label_px).unwrap_or(0.0));
    let val_em = if val_tick.is_some() {
        text_height(font, val_px)
            .max(val_gdi.map_or(0.0, |face| face.em_box()))
            .max(calibri_line_height(val_px).unwrap_or(0.0))
    } else {
        em
    };
    let budget = axis::interval_budget_dpi(canvas.h, val_em, canvas.dpi);
    let scale = if chart.axis_secondary.is_some() {
        axis::scale_values(
            chart
                .series
                .iter()
                .filter(|ser| !ser.on_secondary)
                .flat_map(|ser| ser.values.iter().copied()),
            chart.axis,
            budget,
        )?
    } else if chart.stacking == Stacking::Stacked && chart.axis.log_base.is_some() {
        stacked_log_scale(chart, budget)?
    } else if chart.stacking == Stacking::Stacked {
        let extents = if matches!(chart.kind, PlotKind::StandardLine | PlotKind::StandardArea) {
            cumulative_extent_values(&chart.series)
        } else {
            stacked_extent_values(&chart.series)
        };
        let mut stacked_axis = chart.axis;
        if stacked_axis.min.is_none() {
            stacked_axis.min = Some(0.0);
        }
        axis::scale_values(extents.into_iter(), stacked_axis, budget)?
    } else {
        axis::scale(&chart.series, chart.axis, budget)?
    };
    let secondary_scale = if let Some(spec) = chart.axis_secondary {
        Some(axis::scale_values(
            chart
                .series
                .iter()
                .filter(|ser| ser.on_secondary)
                .flat_map(|ser| ser.values.iter().copied()),
            spec,
            budget,
        )?)
    } else {
        None
    };
    // Official remaps a clustered-bar series on a column-style F21
    // secondary (valAx r) to a top value axis, and still paints
    // horizontal bars. Close-enough composition of already-locked bar
    // geometry; not a general F26 combo lock.
    let secondary_bars_on_top = secondary_scale.is_some()
        && chart
            .series
            .iter()
            .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::ClusteredBar)
        && chart
            .series
            .iter()
            .all(|ser| !ser.on_secondary || ser.plot_kind == PlotKind::ClusteredBar);
    let (axis_min, axis_max, step) = (scale.min, scale.max, scale.major);
    let log_base = scale.log_base;
    let ticks = if let Some(base) = log_base {
        tick_values_log(axis_min, axis_max, base)
    } else {
        tick_values(axis_min, axis_max, step)
    };
    let tick_labels: Vec<String> = ticks
        .iter()
        .copied()
        .map(|v| fmt_tick_with(v, scale.tick_format))
        .collect();
    let intervals = ticks.len().saturating_sub(1).max(1) as i32;
    let labels_on_right = val_axis_on_far_side(chart);
    // 负号有一半挂在数字列外面。把它算成整字会把所有带符号的图加宽。
    let measured_val = tick_labels
        .iter()
        .map(|label| {
            let width = text_width(font, val_gdi, label, val_px);
            let hanging = if label.starts_with('-') {
                text_width(font, val_gdi, "-", val_px) / 2.0
            } else {
                0.0
            };
            (width - hanging).ceil() as i32
        })
        .max()
        .unwrap_or(0);
    let widest_tick = if !scale.value_labels_visible() || labels_on_right {
        // delete=true 和 tickLblPos=none 都放开左侧数值标签槽。
        // 标签改到对侧时，左侧槽同样放开，宽度改记在对侧。
        0
    } else {
        measured_val
    };
    let mut axis_x = axis_x_of(widest_tick, canvas.dpi);
    let mut plot_x = axis_x + 1;
    let title_top = canvas.dpi.scale_f(4.0);
    let mut plot_y = if chart.title.is_some() {
        let band = title_face
            .as_ref()
            .map(|face| face.em_box().ceil() as i32)
            .unwrap_or_else(|| text_height(font, label_px).ceil() as i32);
        let half = gdi
            .as_ref()
            .map(|face| face.line_height().ceil() as i32 / 2)
            .unwrap_or(0);
        // 标题占一行，下面再空一行，顶上的刻度才不压住标题。
        let mut y = title_top as i32 + 2 * (band + half);
        if matches!(host, ChartHost::Slide) {
            y += canvas.dpi.scale_px(TITLE_DROP as i32);
        }
        y
    } else {
        canvas.plot_leading(INSET_TOP)
    };
    let inset_right = legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi);
    let mut plot_r = canvas.w as i32 - inset_right;
    let legacy_bottom = canvas.plot_trailing(INSET_BOTTOM);
    let cat_gap = canvas.dpi.scale_f(10.0);
    let bottom_band = grown_band(
        legacy_bottom,
        cat_tick.is_some(),
        cat_gap,
        tick_ink_height(font, cat_gdi, cat_px),
    );
    let mut plot_b = canvas.h as i32 - bottom_band;
    if !chart.legend_spec.legacy {
        let reserve = legend_layout.reserve();
        axis_x += reserve[0];
        plot_x = axis_x + 1;
        plot_y += reserve[1];
        plot_r = canvas.w as i32 - 1 - canvas.plot_leading(INSET_TOP) - reserve[2];
        plot_b -= reserve[3];
        if plot_r <= plot_x || plot_b <= plot_y {
            return Err(legend::unsupported());
        }
    }
    // autoZero category labels follow the crossing axis. When that axis is
    // inside the plot (or at its top for negative-only values), keeping the
    // bottom category-label gutter shortens every tick interval and moves 0.
    if !scale.category_labels_below() {
        plot_b = canvas.h as i32 - 1 - canvas.plot_leading(INSET_TOP);
        if !chart.legend_spec.legacy {
            plot_b -= legend_layout.reserve()[3];
        }
    }
    // Official crosses=max keeps the category-label gutter on the top edge and
    // releases the unused bottom gutter. A crossesAt that merely clamps to max
    // (F16-6) does not get this top gutter. Official valAx maxMin with the
    // crossing at min likewise keeps the category labels in the top gutter.
    if scale.category_labels_above() {
        let legacy_lift = canvas.plot_trailing(INSET_BOTTOM) - canvas.plot_leading(INSET_TOP);
        plot_y += legacy_lift + (bottom_band - legacy_bottom);
    } else if chart.cat_tick_lbl_high && cat_tick.is_some() {
        // 分类标签在顶侧时，多出来的行盒加在绘图区上方，不留在已经放开的底槽。
        plot_y += bottom_band - legacy_bottom;
    }
    let (secondary_ticks, secondary_tick_labels, right_axis_x) =
        if let Some(sec) = secondary_scale.as_ref() {
            let ticks = tick_values(sec.min, sec.max, sec.major);
            let labels: Vec<String> = ticks
                .iter()
                .copied()
                .map(|v| fmt_tick_with(v, sec.tick_format))
                .collect();
            if secondary_bars_on_top {
                // Official paints the secondary bar values on a top axis.
                // Reuse the bar-chart top-label gutter; do not also keep a
                // right-axis column that official does not draw.
                plot_y += canvas.plot_leading(INSET_BOTTOM) - canvas.plot_leading(INSET_TOP);
                if plot_b <= plot_y {
                    return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
                }
                (ticks, labels, plot_r)
            } else {
                let widest = labels
                    .iter()
                    .map(|label| {
                        let width = text_width(font, gdi.as_ref(), label, label_px);
                        let hanging = if label.starts_with('-') {
                            text_width(font, gdi.as_ref(), "-", label_px) / 2.0
                        } else {
                            0.0
                        };
                        (width - hanging).ceil() as i32
                    })
                    .max()
                    .unwrap_or(0);
                // Reserve the mirrored label column between the plot and the
                // already-reserved legend. The right axis sits on the new plot
                // edge; labels start TICK_GAP to its right. Not a 1px fudge.
                let gutter = widest + canvas.dpi.scale_px(TICK_GAP);
                plot_r -= gutter;
                if plot_r <= plot_x {
                    return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
                }
                (ticks, labels, plot_r)
            }
        } else {
            (Vec::new(), Vec::new(), plot_r)
        };
    if labels_on_right && val_tick.is_some() && scale.value_labels_visible() {
        let gutter = measured_val + canvas.dpi.scale_px(TICK_GAP);
        plot_r -= gutter;
        if plot_r <= plot_x {
            return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
        }
    }
    // Slide-only close-enough axis-title bands: one label-em so the rotated
    // val title sits left of the ticks and the cat title sits below the
    // category labels. Not a unique official inset lock. Excel leftover
    // keeps the existing unpainted layout.
    if matches!(host, ChartHost::Slide) {
        let band = em.ceil() as i32;
        if chart.val_axis_title.as_ref().is_some_and(|s| !s.is_empty()) {
            axis_x += band;
            plot_x = axis_x + 1;
            if plot_r <= plot_x {
                return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
            }
        }
        if chart.cat_axis_title.as_ref().is_some_and(|s| !s.is_empty())
            && scale.category_labels_below()
        {
            plot_b -= band;
            if plot_b <= plot_y {
                return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
            }
        }
    }
    let plot = Rect {
        x: f64::from(plot_x),
        y: f64::from(plot_y),
        w: f64::from(plot_r - plot_x),
        h: f64::from(plot_b - plot_y),
    };
    if let Some(fill) = canvas.plot_fill.clone() {
        canvas.paint_plot(
            plot.x as i32,
            plot.y as i32,
            (plot.x + plot.w) as i32,
            (plot.y + plot.h) as i32,
            fill,
        )?;
    }
    let regular = log_base.is_some()
        || (((axis_max - axis_min) / step).round() * step - (axis_max - axis_min)).abs()
            <= step * 1e-8;
    let grid_x0 = if scale.deleted {
        plot_x
    } else {
        axis_x - canvas.dpi.scale_px(TICK_OUT)
    };
    let grid_x1 = if secondary_scale.is_some() && !secondary_bars_on_top {
        right_axis_x + canvas.dpi.scale_px(TICK_OUT)
    } else {
        plot_r
    };
    if chart.grid && regular {
        for i in 0..=intervals {
            let y = regular_grid_y(plot_y, plot_b, i, intervals);
            canvas.hline_i(grid_x0, grid_x1, y, axis_ink(chart.val_grid_line.as_ref()));
        }
    }
    if chart.grid && !regular {
        for value in &ticks {
            let y =
                y_map(*value, axis_min, axis_max, &plot, log_base, scale.reversed).ceil() as i32;
            canvas.hline_i(grid_x0, grid_x1, y, axis_ink(chart.val_grid_line.as_ref()));
        }
    }
    if chart.cat_grid {
        let n = chart.categories.len().max(1);
        for i in 0..n {
            let x = round_half_even(category_center_x(&plot, chart, i));
            canvas.vline_i(x, plot_y, plot_b, axis_ink(chart.cat_grid_line.as_ref()));
        }
    }
    let parts = step / scale.minor;
    let minor_arm = canvas.dpi.scale_px(VAL_MINOR_ARM);
    let (minor_out, minor_in) = chart.val_ticks.y.minor.arms(minor_arm, minor_arm);
    if scale.deleted {
        // Official F20 omits value-axis tick marks along with the axis line.
    } else if log_base.is_some() {
        // Official Excel 16 log axes in this subset have minorTickMark=none.
    } else if chart.val_ticks.y.minor == TickMark::None {
        // 主数值轴写了 minorTickMark=none 时不画次刻度。零长度仍会涂到轴线像素，所以直接跳过。
    } else if regular && (parts - parts.round()).abs() < 1e-8 && (1.0..=100.0).contains(&parts) {
        draw_value_minor_ticks_sided(
            canvas,
            axis_x,
            plot_y,
            plot_b,
            intervals,
            parts.round() as i32,
            (minor_out, minor_in),
        );
    } else {
        for value in tick_values(axis_min + scale.minor, axis_max, scale.minor) {
            let at_major = (value - axis_min) / step;
            if (at_major - at_major.round()).abs() < 1e-8 {
                continue;
            }
            let y = y_map(value, axis_min, axis_max, &plot, None, scale.reversed).round() as i32;
            canvas.hline_i(axis_x - minor_out, axis_x + minor_in, y, INK);
        }
    }
    match chart.kind {
        PlotKind::ClusteredColumn => {
            if secondary_scale.is_some() {
                // Official same-type secondary columns overlap: each wrapper
                // is a one-series cluster. A three-wrapper secondary also
                // paints a primary line (or area/bar) with the shared combo
                // layers, then the secondary series on the right scale.
                // Close-enough; not a general F26 combo lock.
                paint_combo_layers(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    step,
                    log_base,
                    scale.crossing(),
                    scale.reversed,
                    Some(false),
                )?;
                let sec = secondary_scale.as_ref().unwrap();
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::StandardLine)
                {
                    // Volume stock (barChart + stockChart on secondary): paint
                    // hiLow / upDown on the price scale, then markers/lines.
                    // Stock series usually keep line_visible=false so only
                    // stems + close markers show (official VHLC/VOHLC).
                    draw_official_like_drop_hi_low_up_down(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.log_base,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                    draw_lines(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.log_base,
                        sec.reversed,
                        Some(true),
                    )?;
                }
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::StandardArea)
                {
                    draw_areas(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    )?;
                }
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::ClusteredColumn)
                {
                    draw_bars(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.major,
                        sec.log_base,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                }
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::ClusteredBar)
                {
                    draw_clustered_bars(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                }
            } else {
                paint_combo_layers(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    step,
                    log_base,
                    scale.crossing(),
                    scale.reversed,
                    None,
                )?;
            }
        }
        PlotKind::StandardLine => {
            if let Some(sec) = secondary_scale.as_ref() {
                draw_official_like_drop_hi_low_up_down(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    log_base,
                    scale.crossing(),
                    scale.reversed,
                    Some(false),
                );
                draw_lines(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    log_base,
                    scale.reversed,
                    Some(false),
                )?;
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::StandardLine)
                {
                    draw_official_like_drop_hi_low_up_down(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.log_base,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                    draw_lines(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.log_base,
                        sec.reversed,
                        Some(true),
                    )?;
                }
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::StandardArea)
                {
                    draw_areas(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    )?;
                }
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::ClusteredColumn)
                {
                    draw_bars(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.major,
                        sec.log_base,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                }
                if chart
                    .series
                    .iter()
                    .any(|ser| ser.on_secondary && ser.plot_kind == PlotKind::ClusteredBar)
                {
                    draw_clustered_bars(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                }
            } else if chart
                .series
                .iter()
                .any(|ser| ser.plot_kind != PlotKind::StandardLine)
            {
                // Shared-primary line+area (and similar) reuse the existing
                // combo layer order. Pure line charts keep the F31 path.
                paint_combo_layers(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    step,
                    log_base,
                    scale.crossing(),
                    scale.reversed,
                    None,
                )?;
            } else {
                draw_official_like_drop_hi_low_up_down(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    log_base,
                    scale.crossing(),
                    scale.reversed,
                    None,
                );
                draw_lines(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    log_base,
                    scale.reversed,
                    None,
                )?;
            }
        }
        PlotKind::StandardArea => {
            if let Some(sec) = secondary_scale.as_ref() {
                draw_areas(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    scale.crossing(),
                    scale.reversed,
                    Some(false),
                )?;
                let sec_kind = chart
                    .series
                    .iter()
                    .find(|ser| ser.on_secondary)
                    .map(|ser| ser.plot_kind)
                    .unwrap_or(PlotKind::StandardArea);
                if sec_kind == PlotKind::StandardLine {
                    draw_lines(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.log_base,
                        sec.reversed,
                        Some(true),
                    )?;
                } else if sec_kind == PlotKind::ClusteredColumn {
                    draw_bars(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.major,
                        sec.log_base,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                } else if sec_kind == PlotKind::ClusteredBar {
                    draw_clustered_bars(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    );
                } else {
                    draw_areas(
                        canvas,
                        chart,
                        &plot,
                        sec.min,
                        sec.max,
                        sec.crossing(),
                        sec.reversed,
                        Some(true),
                    )?;
                }
            } else {
                paint_combo_layers(
                    canvas,
                    chart,
                    &plot,
                    axis_min,
                    axis_max,
                    step,
                    log_base,
                    scale.crossing(),
                    scale.reversed,
                    None,
                )?;
            }
        }
        PlotKind::ClusteredBar | PlotKind::Pie | PlotKind::Scatter { .. } => {
            unreachable!("bar/pie/scatter charts use dedicated paint")
        }
    }
    if scale.reversed && chart.series.iter().any(|s| s.value_label.is_some()) {
        return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
    }
    draw_value_labels(
        canvas,
        chart,
        &plot,
        axis_min,
        axis_max,
        secondary_scale.as_ref().map(|sec| (sec.min, sec.max)),
        font,
        gdi.as_ref(),
        label_px,
    )?;
    let val_axis_x = if val_axis_on_far_side(chart) {
        plot_r
    } else {
        axis_x
    };
    if !scale.deleted {
        stroke_axis_ink(
            canvas,
            val_axis_x,
            plot_y,
            val_axis_x,
            plot_b,
            chart.val_axis_line.as_ref(),
        );
    }
    // 次刻度在类目正中，会穿过柱底。先画柱再画刻度，向上的那一截才留得住。
    let category_y = crossing_axis_y_mode(
        &plot,
        axis_min,
        axis_max,
        step,
        scale.crossing(),
        log_base,
        scale.reversed,
    );
    if !chart.cat_ax_deleted {
        canvas.hline_i(
            axis_x,
            plot_r,
            category_y,
            axis_ink(chart.cat_axis_line.as_ref()),
        );
        if chart.col_midcat || chart.area_midcat {
            let n = chart.categories.len().max(1);
            for i in 0..n {
                let x = round_half_even(category_x_midcat(&plot, i, n as f64));
                canvas.vline_i(
                    x,
                    category_y - canvas.dpi.scale_px(CAT_MAJOR_IN),
                    category_y + canvas.dpi.scale_px(CAT_MAJOR),
                    INK,
                );
            }
        } else if chart.workbook_combo_category_ticks {
            // 只有工作簿纵向柱加次轴折线按主分类轴刻线方向画臂。
            draw_cat_ticks_marked(
                canvas,
                chart.categories.len(),
                f64::from(axis_x),
                f64::from(plot_r + 1),
                category_y,
                chart.cat_ticks,
            );
        } else {
            draw_cat_ticks(
                canvas,
                chart.categories.len(),
                f64::from(axis_x),
                f64::from(plot_r + 1),
                category_y,
            );
        }
    }
    draw_tick_labels(
        canvas,
        font,
        val_gdi,
        val_px,
        &plot,
        axis_x,
        &ticks,
        &tick_labels,
        axis_min,
        axis_max,
        chart,
        category_y,
        log_base,
        scale.category_labels_above(),
        scale.reversed,
        scale.value_labels_visible()
            && !chart.val_tick_lbl_high
            && !matches!(chart.val_ax_crosses, axis::CatCrosses::Max)
            && !chart.cat_reversed,
        cat_gdi,
        cat_px,
        cat_tick.is_some(),
    );
    if scale.value_labels_visible() && val_axis_on_far_side(chart) {
        // 主数值轴在对侧时，字号和左侧槽用同一套字体。
        draw_right_tick_labels(
            canvas,
            font,
            val_gdi,
            val_px,
            &plot,
            val_axis_x,
            &ticks,
            &tick_labels,
            axis_min,
            axis_max,
            log_base,
            scale.reversed,
        );
    }
    if let Some(sec) = secondary_scale.as_ref() {
        if secondary_bars_on_top {
            // Official F21 bar-on-secondary: values run along X, axis at the
            // top of the plot. Reuse the same-type secondary bar top axis.
            let top_y = plot_y;
            canvas.hline_i(plot_x, plot_r, top_y, INK);
            if sec.major.is_finite() && sec.major > 0.0 {
                for value in tick_values(sec.min + sec.minor, sec.max, sec.minor) {
                    let at_major = (value - sec.min) / sec.major;
                    if (at_major - at_major.round()).abs() < 1e-8 {
                        continue;
                    }
                    let x = x_of_dir(value, sec.min, sec.max, &plot, sec.reversed).round() as i32;
                    canvas.vline_i(
                        x,
                        top_y - canvas.dpi.scale_px(VAL_MINOR_ARM),
                        top_y + canvas.dpi.scale_px(VAL_MINOR_ARM),
                        INK,
                    );
                }
            }
            if sec.value_labels_visible() {
                let tick_h = text_height(font, label_px);
                let label_top = f64::from(top_y) - canvas.dpi.scale_f(10.0) - tick_h;
                for (tick, label) in secondary_ticks.iter().zip(&secondary_tick_labels) {
                    let w = text_width(font, gdi.as_ref(), label, label_px);
                    let x = x_of_dir(*tick, sec.min, sec.max, &plot, sec.reversed) - w / 2.0;
                    draw_text(
                        canvas,
                        font,
                        gdi.as_ref(),
                        label,
                        x,
                        label_top,
                        label_px,
                        INK,
                    );
                }
            }
        } else {
            canvas.vline_i(right_axis_x, plot_y, plot_b, INK);
            draw_right_tick_labels(
                canvas,
                font,
                gdi.as_ref(),
                label_px,
                &plot,
                right_axis_x,
                &secondary_ticks,
                &secondary_tick_labels,
                sec.min,
                sec.max,
                sec.log_base,
                sec.reversed,
            );
        }
    }
    if matches!(host, ChartHost::Slide) {
        draw_axis_titles(
            canvas,
            font,
            gdi.as_ref(),
            label_px,
            &plot,
            axis_x,
            widest_tick,
            category_y,
            chart.cat_axis_title.as_deref(),
            chart.val_axis_title.as_deref(),
            scale.category_labels_above(),
        );
    }
    if !title_lines.is_empty() {
        let face = title_face.as_ref().or(gdi.as_ref());
        draw_chart_title(canvas, font, face, &title_lines, title_px, title_top);
    }
    if chart.legend_spec.default_right_geometry() {
        // An overlay must release plot space without changing the default legend.
        // Anchor its ink at the same right edge, not at the expanded plot edge.
        let legend_plot_r = canvas.w as i32 - inset_right;
        draw_legend(canvas, chart, font, gdi.as_ref(), label_px, legend_plot_r)?;
    } else {
        legend_layout.draw(canvas, chart, font)?;
    }
    if matches!(host, ChartHost::Excel) {
        canvas.finish_excel_frame(Some(&plot));
    } else {
        canvas.finish_slide_frame_lines(Some(&plot));
    }
    Ok(())
}

pub(super) fn draw_cat_ticks(canvas: &mut Canvas, n: usize, x0: f64, x1: f64, axis_y: i32) {
    draw_cat_ticks_marked(canvas, n, x0, x1, axis_y, AxisTicks::default());
}

/// 工作簿纵向柱加次轴折线：主分类轴 `majorTickMark` / `minorTickMark` 决定臂向。
/// 外臂朝标签，内臂朝绘图区。主刻度仍在类目分界，次刻度仍在类目正中，横坐标仍半偶舍入。
/// 缺省 `AxisTicks` 是 cross，与原来的双侧刻度相同。`none` 不画，避免零长度涂到轴线像素。
pub(super) fn draw_cat_ticks_marked(
    canvas: &mut Canvas,
    n: usize,
    x0: f64,
    x1: f64,
    axis_y: i32,
    ticks: AxisTicks,
) {
    let n = n.max(1);
    let slot = (x1 - x0) / n as f64;
    if slot <= 0.0 {
        return;
    }
    stroke_cat_arms(
        canvas,
        axis_y,
        ticks.major.arms(
            canvas.dpi.scale_px(CAT_MAJOR),
            canvas.dpi.scale_px(CAT_MAJOR_IN),
        ),
        (0..=n).map(|i| round_half_even(x0 + slot * i as f64)),
    );
    stroke_cat_arms(
        canvas,
        axis_y,
        ticks.minor.arms(
            canvas.dpi.scale_px(CAT_MINOR),
            canvas.dpi.scale_px(CAT_MINOR_IN),
        ),
        (0..n).map(|i| round_half_even(x0 + slot * (i as f64 + 0.5))),
    );
}

fn stroke_cat_arms(
    canvas: &mut Canvas,
    axis_y: i32,
    arms: (i32, i32),
    xs: impl Iterator<Item = i32>,
) {
    let (out, inside) = arms;
    if out == 0 && inside == 0 {
        return;
    }
    for x in xs {
        canvas.vline_i(x, axis_y - inside, axis_y + out, INK);
    }
}

/// 正好在两个整数中间时取偶数。Excel 16.0 的类目分界是这样取的。
pub(super) fn round_half_even(value: f64) -> i32 {
    let base = value.floor();
    let frac = value - base;
    if frac < 0.5 - 1e-8 {
        return base as i32;
    }
    if frac > 0.5 + 1e-8 {
        return base as i32 + 1;
    }
    let down = base as i32;
    if down % 2 == 0 {
        down
    } else {
        down + 1
    }
}

/// Minor ticks with an explicit (outside, inside) arm pair; cross is both.
pub(super) fn draw_value_minor_ticks_sided(
    canvas: &mut Canvas,
    axis_x: i32,
    plot_y: i32,
    plot_b: i32,
    intervals: i32,
    parts: i32,
    (out, inside): (i32, i32),
) {
    let span = plot_b - plot_y;
    if intervals < 1 || span <= 0 {
        return;
    }
    for i in 0..intervals {
        let y0 = regular_grid_y(plot_y, plot_b, i, intervals);
        let y1 = regular_grid_y(plot_y, plot_b, i + 1, intervals);
        let gap = y1 - y0;
        for k in 1..parts {
            let y = y0 + (k * gap + parts / 2) / parts;
            if y <= y0 || y >= y1 {
                continue;
            }
            canvas.hline_i(axis_x - out, axis_x + inside, y, INK);
        }
    }
}

/// Close-enough official-like empty dropLines, hiLowLines, and upDownBars.
/// Geometry follows the OOXML meanings: drop to the axis crossing, high-low
/// between the category min and max, up/down bars between the first and last
/// series with the existing single-column gapWidth formula. Empty elements
/// reuse axis INK for strokes and a close-enough light/dark fill for bars;
/// this is not a unique official-matrix color or width lock.
/// Close-enough official-like linear trendline and y/fixedVal error bars.
/// Ink is the existing axis INK; width is the same 1px stroke as F31 empty
/// decorations. Cap half-width is a short close-enough tick, not a unique
/// official cap-length lock. Domain is the finite data domain (no forward
/// or backward extension).
fn decor_stroke(
    canvas: &Canvas,
    color: Option<[u8; 3]>,
    width_emu: Option<f64>,
    default_w: f64,
) -> (f64, [u8; 3]) {
    let width = width_emu
        .map(|emu| excel_chart_line_width_px(canvas.dpi.emu_to_px_f(emu)))
        .filter(|w| w.is_finite() && *w > 0.0)
        .unwrap_or(default_w);
    (width, color.unwrap_or(INK))
}

fn draw_official_like_trendline_err_bars(
    canvas: &mut Canvas,
    ser: &Series,
    samples: &[(f64, f64, f64)],
    y_at: impl Fn(f64) -> f64,
) {
    const STROKE_W: f64 = 1.0;
    const CAP_HALF: f64 = 2.0;
    for trend in &ser.trendline {
        draw_official_like_trendline(canvas, ser, trend, samples, &y_at, STROKE_W, false);
    }
    for bars in &ser.err_bars {
        let (width, color) = decor_stroke(canvas, bars.line_color, bars.line_width, STROKE_W);
        let finite: Vec<f64> = ser
            .values
            .iter()
            .filter_map(|v| v.filter(|n| n.is_finite()))
            .collect();
        let idxs: Vec<usize> = ser
            .values
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.filter(|n| n.is_finite()).map(|_| i))
            .collect();
        let c_at = sample_c_at(samples);
        for (j, &(x, y, cx)) in samples.iter().enumerate() {
            let idx = idxs.get(j).copied().unwrap_or(j);
            let (plus_d, minus_d) = err_bar_deltas(bars, y, idx, &finite);
            if bars.dir == ErrBarDir::X {
                let (x_hi, x_lo) = match bars.typ {
                    ErrBarType::Both => (x + plus_d, x - minus_d),
                    ErrBarType::Plus => (x + plus_d, x),
                    ErrBarType::Minus => (x, x - minus_d),
                };
                let cx1 = c_at(x_hi);
                let cx2 = c_at(x_lo);
                let cy = y_at(y);
                canvas.stroke_segment(cx1, cy, cx2, cy, width, color);
                if bars.end_caps {
                    if !matches!(bars.typ, ErrBarType::Minus) {
                        canvas.stroke_segment(cx1, cy - CAP_HALF, cx1, cy + CAP_HALF, width, color);
                    }
                    if !matches!(bars.typ, ErrBarType::Plus) {
                        canvas.stroke_segment(cx2, cy - CAP_HALF, cx2, cy + CAP_HALF, width, color);
                    }
                }
                continue;
            }
            let plus = y + plus_d;
            let minus = y - minus_d;
            let (y_hi, y_lo) = match bars.typ {
                ErrBarType::Both => (plus, minus),
                ErrBarType::Plus => (plus, y),
                ErrBarType::Minus => (y, minus),
            };
            let cy1 = y_at(y_hi);
            let cy2 = y_at(y_lo);
            canvas.stroke_segment(cx, cy1, cx, cy2, width, color);
            if bars.end_caps {
                if !matches!(bars.typ, ErrBarType::Minus) {
                    canvas.stroke_segment(cx - CAP_HALF, cy1, cx + CAP_HALF, cy1, width, color);
                }
                if !matches!(bars.typ, ErrBarType::Plus) {
                    canvas.stroke_segment(cx - CAP_HALF, cy2, cx + CAP_HALF, cy2, width, color);
                }
            }
        }
    }
}

/// Horizontal (bar-chart) counterpart: error bars run along the value axis,
/// and the trendline is mapped through bar mid-rows. Close-enough, not a
/// unique official cap or domain lock.
fn draw_official_like_trendline_err_bars_h(
    canvas: &mut Canvas,
    ser: &Series,
    samples: &[(f64, f64, f64)],
    x_at: impl Fn(f64) -> f64,
) {
    const STROKE_W: f64 = 1.0;
    const CAP_HALF: f64 = 2.0;
    for trend in &ser.trendline {
        draw_official_like_trendline(canvas, ser, trend, samples, &x_at, STROKE_W, true);
    }
    for bars in &ser.err_bars {
        let (width, color) = decor_stroke(canvas, bars.line_color, bars.line_width, STROKE_W);
        let finite: Vec<f64> = ser
            .values
            .iter()
            .filter_map(|v| v.filter(|n| n.is_finite()))
            .collect();
        let idxs: Vec<usize> = ser
            .values
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.filter(|n| n.is_finite()).map(|_| i))
            .collect();
        let c_at = sample_c_at(samples);
        for (j, &(x, y, cy)) in samples.iter().enumerate() {
            let idx = idxs.get(j).copied().unwrap_or(j);
            let (plus_d, minus_d) = err_bar_deltas(bars, y, idx, &finite);
            if bars.dir == ErrBarDir::X {
                let (x_hi, x_lo) = match bars.typ {
                    ErrBarType::Both => (x + plus_d, x - minus_d),
                    ErrBarType::Plus => (x + plus_d, x),
                    ErrBarType::Minus => (x, x - minus_d),
                };
                let cy1 = c_at(x_hi);
                let cy2 = c_at(x_lo);
                let px = x_at(y);
                canvas.stroke_segment(px, cy1, px, cy2, width, color);
                if bars.end_caps {
                    if !matches!(bars.typ, ErrBarType::Minus) {
                        canvas.stroke_segment(px - CAP_HALF, cy1, px + CAP_HALF, cy1, width, color);
                    }
                    if !matches!(bars.typ, ErrBarType::Plus) {
                        canvas.stroke_segment(px - CAP_HALF, cy2, px + CAP_HALF, cy2, width, color);
                    }
                }
                continue;
            }
            let plus = y + plus_d;
            let minus = y - minus_d;
            let (v_hi, v_lo) = match bars.typ {
                ErrBarType::Both => (plus, minus),
                ErrBarType::Plus => (plus, y),
                ErrBarType::Minus => (y, minus),
            };
            let x1 = x_at(v_hi);
            let x2 = x_at(v_lo);
            canvas.stroke_segment(x1, cy, x2, cy, width, color);
            if bars.end_caps {
                if !matches!(bars.typ, ErrBarType::Minus) {
                    canvas.stroke_segment(x1, cy - CAP_HALF, x1, cy + CAP_HALF, width, color);
                }
                if !matches!(bars.typ, ErrBarType::Plus) {
                    canvas.stroke_segment(x2, cy - CAP_HALF, x2, cy + CAP_HALF, width, color);
                }
            }
        }
    }
}

fn sample_c_at(samples: &[(f64, f64, f64)]) -> impl Fn(f64) -> f64 + '_ {
    let finite: Vec<(f64, f64)> = samples
        .iter()
        .filter(|(x, _, c)| x.is_finite() && c.is_finite())
        .map(|(x, _, c)| (*x, *c))
        .collect();
    let left = finite
        .iter()
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .copied();
    let right = finite
        .iter()
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .copied();
    move |x: f64| {
        let Some((x0, c0)) = left else {
            return 0.0;
        };
        let Some((x1, c1)) = right else {
            return c0;
        };
        if (x1 - x0).abs() < 1e-12 {
            return c0;
        }
        c0 + (x - x0) / (x1 - x0) * (c1 - c0)
    }
}

fn err_bar_deltas(bars: &SeriesErrBars, y: f64, idx: usize, finite: &[f64]) -> (f64, f64) {
    match bars.kind {
        ErrValKind::Fixed => (bars.fixed_val, bars.fixed_val),
        ErrValKind::Percentage => {
            let d = y.abs() * bars.fixed_val / 100.0;
            (d, d)
        }
        ErrValKind::StdDev => {
            let d = sample_stdev(finite) * bars.fixed_val;
            (d, d)
        }
        ErrValKind::StdErr => {
            let n = finite.len() as f64;
            let d = if n > 0.0 {
                sample_stdev(finite) / n.sqrt()
            } else {
                0.0
            };
            (d, d)
        }
        ErrValKind::Custom => (
            bars.plus.get(idx).copied().unwrap_or(0.0),
            bars.minus.get(idx).copied().unwrap_or(0.0),
        ),
    }
}

fn sample_stdev(values: &[f64]) -> f64 {
    let n = values.len();
    if n < 2 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / n as f64;
    let var = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (n - 1) as f64;
    var.max(0.0).sqrt()
}

fn trend_span(min_x: f64, max_x: f64, trend: &SeriesTrendline, positive: bool) -> (f64, f64) {
    let mut x0 = min_x - trend.backward;
    let mut x1 = max_x + trend.forward;
    if positive {
        if x0 <= 0.0 {
            x0 = min_x;
        }
        if x1 <= 0.0 {
            x1 = max_x;
        }
    }
    (x0, x1)
}

fn fmt_eq_r2(pts: &[(f64, f64, f64)], yhat: impl Fn(f64) -> f64, eq: String) -> (String, String) {
    (
        eq,
        format!("R² = {}", fmt_trend_num_eq(r_squared(pts, yhat))),
    )
}

fn fmt_trend_num_eq(v: f64) -> String {
    // Close-enough official equation rounding (about four decimals), not a
    // unique digit lock.
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 10_000.0).round() / 10_000.0;
    fmt_trend_num(r)
}

fn fmt_log_eq(a: f64, b: f64) -> String {
    format!(
        "y = {}ln(x){}",
        fmt_trend_term_eq(b, true),
        fmt_trend_add_eq(a)
    )
}

fn fmt_exp_eq(a: f64, b: f64) -> String {
    format!("y = {}e^({}x)", fmt_trend_num_eq(a), fmt_trend_num_eq(b))
}

fn fmt_power_eq(a: f64, b: f64) -> String {
    format!("y = {}x^{}", fmt_trend_num_eq(a), fmt_trend_num_eq(b))
}

fn fmt_poly_eq(coeff: &[f64]) -> String {
    let mut out = String::from("y = ");
    let mut first = true;
    for (p, &c) in coeff.iter().enumerate().rev() {
        if c.abs() < 1e-12 {
            continue;
        }
        let n = fmt_trend_num_eq(c.abs());
        let sign = if first {
            if c < 0.0 {
                "-".to_string()
            } else {
                String::new()
            }
        } else if c < 0.0 {
            " - ".to_string()
        } else {
            " + ".to_string()
        };
        let term = match p {
            0 => n,
            1 => format!("{n}x"),
            2 => format!("{n}x²"),
            3 => format!("{n}x³"),
            _ => format!("{n}x^{p}"),
        };
        out.push_str(&sign);
        out.push_str(&term);
        first = false;
    }
    out
}

fn fmt_trend_term_eq(v: f64, first: bool) -> String {
    let n = fmt_trend_num_eq(v.abs());
    if first {
        if v < 0.0 {
            format!("-{n}")
        } else {
            n
        }
    } else if v < 0.0 {
        format!(" - {n}")
    } else {
        format!(" + {n}")
    }
}

fn fmt_trend_add_eq(v: f64) -> String {
    if v.abs() < 1e-12 {
        String::new()
    } else if v < 0.0 {
        format!(" - {}", fmt_trend_num_eq(v.abs()))
    } else {
        format!(" + {}", fmt_trend_num_eq(v))
    }
}

fn draw_official_like_trendline(
    canvas: &mut Canvas,
    ser: &Series,
    trend: &SeriesTrendline,
    samples: &[(f64, f64, f64)],
    map: &impl Fn(f64) -> f64,
    stroke_w: f64,
    horizontal: bool,
) {
    let pts: Vec<(f64, f64, f64)> = samples
        .iter()
        .copied()
        .filter(|(x, y, _)| x.is_finite() && y.is_finite())
        .collect();
    if pts.len() < 2 {
        return;
    }
    let Some(left) = pts
        .iter()
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
    else {
        return;
    };
    let Some(right) = pts
        .iter()
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
    else {
        return;
    };
    if (right.0 - left.0).abs() < 1e-12 {
        return;
    }
    let c_at = |x: f64| left.2 + (x - left.0) / (right.0 - left.0) * (right.2 - left.2);
    let color = trend.line_color.unwrap_or(INK);
    let width = trend
        .line_width
        .map(|emu| excel_chart_line_width_px(canvas.dpi.emu_to_px_f(emu)))
        .filter(|w| w.is_finite() && *w > 0.0)
        .unwrap_or(stroke_w);
    let stroke = |canvas: &mut Canvas, x0: f64, v0: f64, x1: f64, v1: f64| {
        if horizontal {
            canvas.stroke_segment(map(v0), c_at(x0), map(v1), c_at(x1), width, color);
        } else {
            canvas.stroke_segment(c_at(x0), map(v0), c_at(x1), map(v1), width, color);
        }
    };
    let fitted: Option<(Vec<(f64, f64)>, Option<(String, String)>)> = match trend.kind {
        TrendlineKind::Linear => {
            linear_xy_maybe_intercept(&pts, trend.intercept).map(|(slope, intercept)| {
                let data0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                let data1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
                let (x0, x1) = trend_span(data0, data1, trend, false);
                let y0 = intercept + slope * x0;
                let y1 = intercept + slope * x1;
                let eq = format!(
                    "y = {}x{}",
                    fmt_trend_term(slope, true),
                    fmt_trend_add(intercept)
                );
                let r2 = format!(
                    "R\u{00b2} = {}",
                    fmt_trend_num(r_squared(&pts, |x| intercept + slope * x))
                );
                (vec![(x0, y0), (x1, y1)], Some((eq, r2)))
            })
        }
        TrendlineKind::Log => {
            let fit: Vec<(f64, f64)> = pts
                .iter()
                .filter(|(x, _, _)| *x > 0.0)
                .map(|(x, y, _)| (x.ln(), *y))
                .collect();
            linear_xy_pair(&fit).map(|(b, a)| {
                let data0 = pts
                    .iter()
                    .filter(|p| p.0 > 0.0)
                    .map(|p| p.0)
                    .fold(f64::INFINITY, f64::min);
                let data1 = pts
                    .iter()
                    .filter(|p| p.0 > 0.0)
                    .map(|p| p.0)
                    .fold(f64::NEG_INFINITY, f64::max);
                let (x0, x1) = trend_span(data0, data1, trend, true);
                let mut curve = Vec::new();
                if x0.is_finite() && x1.is_finite() && x1 > x0 {
                    for i in 0..=32 {
                        let t = i as f64 / 32.0;
                        let x = x0 + (x1 - x0) * t;
                        curve.push((x, a + b * x.ln()));
                    }
                }
                let labels = Some(fmt_eq_r2(&pts, |x| a + b * x.ln(), fmt_log_eq(a, b)));
                (curve, labels)
            })
        }
        TrendlineKind::Exp => {
            let fit: Vec<(f64, f64)> = pts
                .iter()
                .filter(|(_, y, _)| *y > 0.0)
                .map(|(x, y, _)| (*x, y.ln()))
                .collect();
            linear_xy_pair(&fit).map(|(b, ln_a)| {
                let data0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                let data1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
                let (x0, x1) = trend_span(data0, data1, trend, false);
                let mut curve = Vec::new();
                if x0.is_finite() && x1.is_finite() && x1 > x0 {
                    for i in 0..=32 {
                        let t = i as f64 / 32.0;
                        let x = x0 + (x1 - x0) * t;
                        curve.push((x, (ln_a + b * x).exp()));
                    }
                }
                let a = ln_a.exp();
                let labels = Some(fmt_eq_r2(&pts, |x| (ln_a + b * x).exp(), fmt_exp_eq(a, b)));
                (curve, labels)
            })
        }
        TrendlineKind::Power => {
            let fit: Vec<(f64, f64)> = pts
                .iter()
                .filter(|(x, y, _)| *x > 0.0 && *y > 0.0)
                .map(|(x, y, _)| (x.ln(), y.ln()))
                .collect();
            linear_xy_pair(&fit).map(|(b, ln_a)| {
                let a = ln_a.exp();
                let data0 = pts
                    .iter()
                    .filter(|p| p.0 > 0.0)
                    .map(|p| p.0)
                    .fold(f64::INFINITY, f64::min);
                let data1 = pts
                    .iter()
                    .filter(|p| p.0 > 0.0)
                    .map(|p| p.0)
                    .fold(f64::NEG_INFINITY, f64::max);
                let (x0, x1) = trend_span(data0, data1, trend, true);
                let mut curve = Vec::new();
                if x0.is_finite() && x1.is_finite() && x1 > x0 {
                    for i in 0..=32 {
                        let t = i as f64 / 32.0;
                        let x = x0 + (x1 - x0) * t;
                        curve.push((x, a * x.powf(b)));
                    }
                }
                let labels = Some(fmt_eq_r2(&pts, |x| a * x.powf(b), fmt_power_eq(a, b)));
                (curve, labels)
            })
        }
        TrendlineKind::Poly => {
            let order = trend.order.clamp(2, 6) as usize;
            let xs: Vec<f64> = pts.iter().map(|p| p.0).collect();
            let ys: Vec<f64> = pts.iter().map(|p| p.1).collect();
            poly_fit(&xs, &ys, order).map(|coeff| {
                let data0 = xs.iter().copied().fold(f64::INFINITY, f64::min);
                let data1 = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let (x0, x1) = trend_span(data0, data1, trend, false);
                let mut curve = Vec::new();
                if x0.is_finite() && x1.is_finite() && x1 > x0 {
                    for i in 0..=32 {
                        let t = i as f64 / 32.0;
                        let x = x0 + (x1 - x0) * t;
                        curve.push((x, poly_eval(&coeff, x)));
                    }
                }
                let labels = Some(fmt_eq_r2(
                    &pts,
                    |x| poly_eval(&coeff, x),
                    fmt_poly_eq(&coeff),
                ));
                (curve, labels)
            })
        }
        TrendlineKind::MovingAvg => {
            let p = trend.period.max(2) as usize;
            if pts.len() < p {
                None
            } else {
                let mut curve = Vec::new();
                for i in (p - 1)..pts.len() {
                    let mean = pts[i + 1 - p..=i].iter().map(|s| s.1).sum::<f64>() / p as f64;
                    curve.push((pts[i].0, mean));
                }
                Some((curve, None))
            }
        }
    };
    let Some((curve, labels)) = fitted else {
        return;
    };
    for w in curve.windows(2) {
        stroke(canvas, w[0].0, w[0].1, w[1].0, w[1].1);
    }
    if let Some((eq, r2)) = labels {
        let _ = ser;
        draw_trendline_eq_r2(canvas, &curve, &c_at, map, horizontal, trend, &eq, &r2);
    }
}

fn curve_point_at(curve: &[(f64, f64)], t: f64) -> (f64, f64) {
    if curve.is_empty() {
        return (0.0, 0.0);
    }
    if curve.len() == 1 {
        return curve[0];
    }
    let t = t.clamp(0.0, 1.0);
    let f = t * (curve.len() - 1) as f64;
    let i = (f.floor() as usize).min(curve.len() - 2);
    let u = f - i as f64;
    (
        curve[i].0 + (curve[i + 1].0 - curve[i].0) * u,
        curve[i].1 + (curve[i + 1].1 - curve[i].1) * u,
    )
}

fn draw_trendline_eq_r2(
    canvas: &mut Canvas,
    curve: &[(f64, f64)],
    c_at: &impl Fn(f64) -> f64,
    map: &impl Fn(f64) -> f64,
    horizontal: bool,
    trend: &SeriesTrendline,
    eq: &str,
    r2: &str,
) {
    if curve.is_empty() || (!trend.disp_eq && !trend.disp_r2) {
        return;
    }
    // Place the label along the fitted curve, not at curve[len/2] which
    // for a two-point linear segment is the last sample and sits on a marker.
    // A mid-right fraction is close enough; not a unique official inset.
    let mid = curve_point_at(curve, 0.6);
    let (px, py) = if horizontal {
        (map(mid.1), c_at(mid.0))
    } else {
        (c_at(mid.0), map(mid.1))
    };
    let label_px = canvas.dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
    let em = text_height(None, label_px).max(gdi.as_ref().map_or(0.0, |f| f.em_box()));
    let lines: Vec<&str> = if trend.disp_eq && trend.disp_r2 {
        vec![eq, r2]
    } else if trend.disp_eq {
        vec![eq]
    } else {
        vec![r2]
    };
    let width = lines
        .iter()
        .map(|s| text_width(None, gdi.as_ref(), s, label_px))
        .fold(0.0_f64, f64::max);
    let x = (px - width / 2.0).max(0.0);
    let mut y = py - em * (lines.len() as f64 + 0.3);
    for line in lines {
        draw_text(canvas, None, gdi.as_ref(), line, x, y, label_px, INK);
        y += em;
    }
}

fn linear_xy_maybe_intercept(
    pts: &[(f64, f64, f64)],
    intercept: Option<f64>,
) -> Option<(f64, f64)> {
    match intercept {
        None => linear_xy(pts),
        Some(b) => {
            let pairs: Vec<(f64, f64)> = pts.iter().map(|p| (p.0, p.1)).collect();
            linear_xy_pair_fixed(&pairs, b)
        }
    }
}

fn linear_xy_pair_fixed(pts: &[(f64, f64)], intercept: f64) -> Option<(f64, f64)> {
    if pts.len() < 2 {
        return None;
    }
    let sum_xx: f64 = pts.iter().map(|p| p.0 * p.0).sum();
    if sum_xx.abs() < 1e-12 {
        return None;
    }
    // OLS slope with a forced intercept: Σ x (y - b) / Σ x².
    let sum_x_yb: f64 = pts.iter().map(|p| p.0 * (p.1 - intercept)).sum();
    Some((sum_x_yb / sum_xx, intercept))
}

fn linear_xy(pts: &[(f64, f64, f64)]) -> Option<(f64, f64)> {
    let pairs: Vec<(f64, f64)> = pts.iter().map(|p| (p.0, p.1)).collect();
    linear_xy_pair(&pairs)
}

fn linear_xy_pair(pts: &[(f64, f64)]) -> Option<(f64, f64)> {
    if pts.len() < 2 {
        return None;
    }
    let n = pts.len() as f64;
    let sum_x: f64 = pts.iter().map(|p| p.0).sum();
    let sum_y: f64 = pts.iter().map(|p| p.1).sum();
    let sum_xx: f64 = pts.iter().map(|p| p.0 * p.0).sum();
    let sum_xy: f64 = pts.iter().map(|p| p.0 * p.1).sum();
    let denom = n * sum_xx - sum_x * sum_x;
    if denom.abs() < 1e-12 {
        return None;
    }
    let slope = (n * sum_xy - sum_x * sum_y) / denom;
    let intercept = (sum_y - slope * sum_x) / n;
    Some((slope, intercept))
}

fn r_squared(pts: &[(f64, f64, f64)], yhat: impl Fn(f64) -> f64) -> f64 {
    let mean = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
    let ss_tot: f64 = pts.iter().map(|p| (p.1 - mean) * (p.1 - mean)).sum();
    let ss_res: f64 = pts
        .iter()
        .map(|p| {
            let e = p.1 - yhat(p.0);
            e * e
        })
        .sum();
    if ss_tot.abs() < 1e-15 {
        0.0
    } else {
        (1.0 - ss_res / ss_tot).clamp(0.0, 1.0)
    }
}

fn poly_fit(xs: &[f64], ys: &[f64], order: usize) -> Option<Vec<f64>> {
    let n = order + 1;
    if xs.len() < n {
        return None;
    }
    let mut a = vec![vec![0.0; n]; n];
    let mut b = vec![0.0; n];
    for (&x, &y) in xs.iter().zip(ys) {
        let mut pow = vec![1.0; n];
        for p in 1..n {
            pow[p] = pow[p - 1] * x;
        }
        for i in 0..n {
            b[i] += pow[i] * y;
            for j in 0..n {
                a[i][j] += pow[i] * pow[j];
            }
        }
    }
    for i in 0..n {
        let mut piv = i;
        for r in (i + 1)..n {
            if a[r][i].abs() > a[piv][i].abs() {
                piv = r;
            }
        }
        if a[piv][i].abs() < 1e-12 {
            return None;
        }
        a.swap(i, piv);
        b.swap(i, piv);
        let den = a[i][i];
        for c in i..n {
            a[i][c] /= den;
        }
        b[i] /= den;
        for r in 0..n {
            if r == i {
                continue;
            }
            let f = a[r][i];
            for c in i..n {
                a[r][c] -= f * a[i][c];
            }
            b[r] -= f * b[i];
        }
    }
    Some(b)
}

fn poly_eval(coeff: &[f64], x: f64) -> f64 {
    let mut acc = 0.0;
    let mut p = 1.0;
    for c in coeff {
        acc += c * p;
        p *= x;
    }
    acc
}

fn fmt_trend_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 1e10).round() / 1e10;
    if (r - r.round()).abs() < 1e-9 {
        format!("{}", r.round() as i64)
    } else {
        let s = format!("{:.10}", r);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn fmt_trend_term(v: f64, first: bool) -> String {
    let n = fmt_trend_num(v.abs());
    if first {
        if v < 0.0 {
            format!("-{n}")
        } else {
            n
        }
    } else if v < 0.0 {
        format!(" - {n}")
    } else {
        format!(" + {n}")
    }
}

fn fmt_trend_add(v: f64) -> String {
    if v.abs() < 1e-12 {
        String::new()
    } else if v < 0.0 {
        format!(" - {}", fmt_trend_num(v.abs()))
    } else {
        format!(" + {}", fmt_trend_num(v))
    }
}

fn series_point_marker(
    ser: &Series,
    index: usize,
) -> (MarkerKind, Option<[u8; 3]>, bool, Option<MarkerLine>) {
    if let Some(Some(point)) = ser.point_markers.get(index) {
        (point.marker, point.color, point.hollow, point.line)
    } else {
        (
            ser.marker,
            ser.marker_color,
            ser.marker_hollow,
            ser.marker_line,
        )
    }
}

pub(super) fn paint_stock_close_marker(
    canvas: &mut Canvas,
    ser: &Series,
    index: usize,
    x: f64,
    y: f64,
    accents: &[[u8; 3]; 6],
) {
    let (marker, fill, hollow, line) = series_point_marker(ser, index);
    let color = fill
        .or(ser.color)
        .unwrap_or(accents[ser.slot % accents.len()]);
    if let MarkerKind::Shaped {
        symbol: MarkerSymbol::Dot,
        size,
    } = marker
    {
        // HLC 的点标记左边贴着高低线，只有短边伸向右侧。
        let edge = canvas.dpi.scale_f(0.5);
        let width = size * 0.5;
        let height = size * 0.2;
        if !hollow {
            canvas.stroke_segment(x - edge, y, x + width, y, height.max(1.0), color);
            return;
        }
    }
    paint_marker_styled(canvas, marker, x, y, color, hollow, line);
}

fn series_has_any_marker(ser: &Series) -> bool {
    !matches!(ser.marker, MarkerKind::None)
        || ser.point_markers.iter().any(|point| {
            point
                .as_ref()
                .is_some_and(|m| !matches!(m.marker, MarkerKind::None))
        })
}

fn draw_official_like_drop_hi_low_up_down(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    log_base: Option<f64>,
    origin: f64,
    reversed: bool,
    group_secondary: Option<bool>,
) {
    if !chart.drop_lines && !chart.hi_low_lines && !chart.up_down_bars {
        return;
    }
    let group: Vec<&Series> = chart
        .series
        .iter()
        .filter(|ser| {
            matches!(
                ser.plot_kind,
                PlotKind::StandardLine | PlotKind::StandardArea
            ) && !ser.values.is_empty()
                && group_secondary
                    .map(|flag| ser.on_secondary == flag)
                    .unwrap_or(true)
        })
        .collect();
    if group.is_empty() {
        return;
    }
    let cats = chart
        .categories
        .len()
        .max(group.iter().map(|ser| ser.values.len()).max().unwrap_or(0))
        .max(1);
    let cats_f = cats as f64;
    let slot = (plot.w + 1.0) / cats_f;
    if slot <= 0.0 {
        return;
    }
    let midcat = chart.area_midcat
        && group
            .iter()
            .any(|ser| ser.plot_kind == PlotKind::StandardArea)
        && group
            .iter()
            .all(|ser| ser.plot_kind != PlotKind::StandardLine);
    let x_at = |ci: usize| -> f64 {
        if midcat {
            category_x_midcat(plot, category_slot_index(chart, ci), cats_f)
        } else {
            category_center_x(plot, chart, ci)
        }
    };
    let y_at = |v: f64| {
        y_map(
            v.clamp(axis_min, axis_max),
            axis_min,
            axis_max,
            plot,
            log_base,
            reversed,
        )
    };
    let y_axis = y_map(
        origin.clamp(axis_min, axis_max),
        axis_min,
        axis_max,
        plot,
        log_base,
        reversed,
    );
    let stroke_w = 1.0;
    let (drop_w, drop_c) = decor_stroke(
        canvas,
        chart.drop_line_color,
        chart.drop_line_width,
        stroke_w,
    );
    let (hi_w, hi_c) = decor_stroke(
        canvas,
        chart.hi_low_line_color,
        chart.hi_low_line_width,
        stroke_w,
    );
    // Close-enough default fills for empty upBars/downBars, not a unique RGB lock.
    const UP_BAR_FILL: [u8; 3] = [255, 255, 255];
    const DOWN_BAR_FILL: [u8; 3] = [0, 0, 0];
    if chart.up_down_bars && group.len() >= 2 {
        let first = group[0];
        let last = group[group.len() - 1];
        let bar_w = slot / (1.0 + chart.gap_width / 100.0);
        for ci in 0..cats {
            let Some(va) = first
                .values
                .get(ci)
                .copied()
                .flatten()
                .filter(|n| n.is_finite())
            else {
                continue;
            };
            let Some(vb) = last
                .values
                .get(ci)
                .copied()
                .flatten()
                .filter(|n| n.is_finite())
            else {
                continue;
            };
            if (va - vb).abs() <= 1e-12 {
                continue;
            }
            let x = x_at(ci);
            let y1 = y_at(va);
            let y2 = y_at(vb);
            let top = y1.min(y2);
            let bot = y1.max(y2);
            let left = x - bar_w / 2.0;
            let right = left + bar_w;
            let fill = if vb > va {
                chart.up_bar_fill.unwrap_or(UP_BAR_FILL)
            } else {
                chart.down_bar_fill.unwrap_or(DOWN_BAR_FILL)
            };
            canvas.fill_rect(
                left.round() as i32,
                top.round() as i32,
                right.round() as i32,
                bot.round() as i32,
                fill,
            );
            canvas.stroke_segment(left, top, right, top, stroke_w, INK);
            canvas.stroke_segment(right, top, right, bot, stroke_w, INK);
            canvas.stroke_segment(right, bot, left, bot, stroke_w, INK);
            canvas.stroke_segment(left, bot, left, top, stroke_w, INK);
        }
    }
    if chart.hi_low_lines {
        for ci in 0..cats {
            let mut lo = None;
            let mut hi = None;
            for ser in &group {
                if let Some(v) = ser
                    .values
                    .get(ci)
                    .copied()
                    .flatten()
                    .filter(|n| n.is_finite())
                {
                    lo = Some(lo.map_or(v, |m: f64| m.min(v)));
                    hi = Some(hi.map_or(v, |m: f64| m.max(v)));
                }
            }
            if let (Some(lo), Some(hi)) = (lo, hi) {
                if (hi - lo).abs() > 1e-12 {
                    let x = x_at(ci);
                    canvas.stroke_segment(x, y_at(hi), x, y_at(lo), hi_w, hi_c);
                }
            }
        }
    }
    if chart.drop_lines {
        if matches!(chart.stacking, Stacking::Stacked | Stacking::PercentStacked) {
            // Official stacked / percentStacked dropLines are a stem from
            // the cumulative stack top down to the axis, one per category.
            // Do not use raw series values (those sit below the stack top).
            let percent = chart.stacking == Stacking::PercentStacked;
            for ci in 0..cats {
                let mut end = None;
                for si in 0..group.len() {
                    if let Some((_, e)) = stack_cumulative(&group, ci, si, percent) {
                        end = Some(e);
                    }
                }
                if let Some(v) = end.filter(|n| n.is_finite()) {
                    let x = x_at(ci);
                    canvas.stroke_segment(x, y_at(v), x, y_axis, drop_w, drop_c);
                }
            }
        } else {
            for ser in &group {
                for (ci, value) in ser.values.iter().enumerate() {
                    let Some(v) = value.filter(|n| n.is_finite()) else {
                        continue;
                    };
                    let x = x_at(ci);
                    canvas.stroke_segment(x, y_at(v), x, y_axis, drop_w, drop_c);
                }
            }
        }
    }
}

/// Official-like F26 shared-primary combos paint already-locked paths in
/// official back-to-front order: area, then columns, then lines. Cluster
/// width follows only the column series. Close-enough; not a general
/// heterogeneous-combo lock. Plain single-kind charts take the same path.

fn draw_combo_pie_in_plot(canvas: &mut Canvas, chart: &ColumnChart, plot: &Rect) {
    let Some(ser) = chart.series.iter().find(|s| s.plot_kind == PlotKind::Pie) else {
        return;
    };
    let sum: f64 = ser
        .values
        .iter()
        .flatten()
        .filter(|value| value.is_finite() && value.abs() > 0.0)
        .map(|value| value.abs())
        .sum();
    if !sum.is_finite() || sum <= 0.0 {
        return;
    }
    let cx = plot.x + plot.w / 2.0;
    let cy = plot.y + plot.h / 2.0;
    let radius = plot.w.min(plot.h) / 2.0;
    if radius <= 0.5 {
        return;
    }
    let mut start = chart.first_slice_ang.rem_euclid(360.0);
    for (index, value) in ser.values.iter().enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() || value.abs() <= 0.0 {
            continue;
        }
        let end = start + 360.0 * (value.abs() / sum);
        let color = chart.accents[index % 6];
        canvas.fill_wedge(cx, cy, radius, start, end, color, 255);
        start = end;
    }
}

fn label_point_is_shown(ser: &Series, ci: usize) -> bool {
    if ser.deleted_label_points.binary_search(&ci).is_ok() {
        return false;
    }
    if !ser.shown_label_points.is_empty() {
        return ser.shown_label_points.binary_search(&ci).is_ok();
    }
    true
}

fn draw_pie_value_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    host: ChartHost,
) -> Result<(), Error> {
    let Some(ser) = chart.series.first() else {
        return Ok(());
    };
    if ser.value_label.is_none() {
        return Ok(());
    }
    let sum: f64 = ser
        .values
        .iter()
        .flatten()
        .filter(|value| value.is_finite() && value.abs() > 0.0)
        .map(|value| value.abs())
        .sum();
    if !sum.is_finite() || sum <= 0.0 {
        return Ok(());
    }
    let cx = plot.x + plot.w / 2.0;
    let cy = plot.y + plot.h / 2.0;
    let radius = plot.w.min(plot.h) / 2.0;
    if radius <= 0.5 {
        return Ok(());
    }
    let slide_out = matches!(host, ChartHost::Slide)
        && matches!(ser.value_label, Some(ValueLabel::PieOutEnd))
        && chart.hole_size.is_none()
        && chart.other.is_none()
        && chart.chart3d.is_none();
    let mut labels = Vec::new();
    let mut leaders = Vec::new();
    let mut start = chart.first_slice_ang.rem_euclid(360.0);
    for (ci, value) in ser.values.iter().enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() || value.abs() <= 0.0 {
            continue;
        }
        let end = start + 360.0 * (value.abs() / sum);
        if !label_point_is_shown(ser, ci) {
            start = end;
            continue;
        }
        let mid = (start + end) / 2.0;
        let mid_rad = mid.to_radians();
        let points = &chart.slide_pie_point_labels;
        let point = points
            .binary_search_by_key(&ci, |point| point.index)
            .ok()
            .map(|index| &points[index]);
        if point.is_some_and(|point| point.deleted) {
            start = end;
            continue;
        }
        let offset = point.and_then(|point| point.offset);
        let (show_val, show_cat, show_percent, show_ser, show_key) = if let Some(point) = point {
            (
                point.show_val,
                point.show_cat,
                point.show_percent,
                point.show_ser,
                point.show_legend_key,
            )
        } else {
            (
                ser.label_show_val,
                ser.label_show_cat,
                ser.label_show_percent,
                ser.label_show_ser,
                ser.label_show_legend_key,
            )
        };
        let Some(text) = pie_point_caption(
            chart,
            ser,
            ci,
            value,
            sum,
            show_val,
            show_cat,
            show_percent,
            show_ser,
        ) else {
            start = end;
            continue;
        };
        let key = show_key.then_some(series_label_color(chart, ser, ci));
        let w = label_block_width(canvas, font, gdi, &text, px, key.is_some());
        let h = value_label_height(font, gdi, px);
        let dir_x = mid_rad.sin();
        let dir_y = -mid_rad.cos();
        let (x, y) = if slide_out {
            // 外侧标签按朝向贴边：右侧左对齐，左侧右对齐，上下居中。
            // 宽标签若仍按中心对齐，会伸进扇区，这与官方图不符。
            let gap = canvas.dpi.pt_to_px_font(8.0);
            let mut ax = cx + dir_x * (radius + gap);
            let mut ay = cy + dir_y * (radius + gap);
            if let Some((x, y)) = offset {
                ax += x * f64::from(canvas.w);
                ay += y * f64::from(canvas.h);
            }
            let left = if dir_x > 0.25 {
                ax
            } else if dir_x < -0.25 {
                ax - w
            } else {
                ax - w / 2.0
            };
            let top = if dir_y > 0.25 {
                ay
            } else if dir_y < -0.25 {
                ay - h
            } else {
                ay - h / 2.0
            };
            (left, top)
        } else {
            // 圆环标签落在环带中部。普通饼图的旧路径仍用扇区中部 0.55。
            let mid_frac = chart
                .hole_size
                .map(|hole| ((hole / 100.0).clamp(0.05, 0.95) + 1.0) * 0.5)
                .unwrap_or(0.55);
            (
                cx + dir_x * radius * mid_frac,
                cy + dir_y * radius * mid_frac,
            )
        };
        if let Some((dx, dy)) = offset.filter(|_| slide_out && chart.slide_pie_leaders) {
            let ascent = gdi.map_or_else(
                || {
                    font.and_then(|font| font.horizontal_line_metrics(px))
                        .map_or(f64::from(px), |metrics| f64::from(metrics.ascent))
                },
                |face| face.line_height(),
            );
            let shift_along_radius =
                dx * f64::from(canvas.w) * dir_x + dy * f64::from(canvas.h) * dir_y;
            leaders.push((dir_x, dir_y, x, y, w, h, ascent, shift_along_radius));
        }
        labels.push((
            text,
            x - if slide_out { 0.0 } else { w / 2.0 },
            y - if slide_out { 0.0 } else { h / 2.0 },
            key,
        ));
        start = end;
    }
    let leader_gap = canvas.dpi.pt_to_px_font(1.5);
    let leader_shoulder = canvas.dpi.pt_to_px_font(4.5);
    let leader_width = canvas.dpi.pt_to_px_font(0.75);
    for (dir_x, dir_y, left, top, w, h, ascent, shift_along_radius) in leaders {
        let ex = cx + dir_x * radius;
        let ey = cy + dir_y * radius;
        let label_box = Rect {
            x: left,
            y: top,
            w,
            h,
        };
        if !(left..=left + w).contains(&ex) && shift_along_radius < 0.0 {
            continue;
        }
        let path = pie_leader_path(
            ex,
            ey,
            &label_box,
            top + ascent - 0.5,
            leader_gap,
            leader_shoulder,
        );
        // 折线先进入饼图内部时不描线。用非零的第一段判断出射方向。
        let draws_out = path
            .iter()
            .skip(1)
            .find(|&&(x, y)| x != ex || y != ey)
            .is_some_and(|&(x, y)| (x - ex) * dir_x + (y - ey) * dir_y >= 0.0);
        if let Some(style) =
            stroke::Style::new(leader_width, stroke::Cap::Flat).filter(|_| draws_out)
        {
            stroke_run_style(canvas, &path, style, INK);
        }
    }
    for (text, x, y, key) in labels {
        draw_label_block(canvas, font, gdi, &text, x, y, px, key);
    }
    Ok(())
}

/// 竖线接到标签近边；带横段的折线落在标签的字形基线。
fn pie_leader_path(
    ex: f64,
    ey: f64,
    label: &Rect,
    baseline: f64,
    gap: f64,
    shoulder: f64,
) -> Vec<(f64, f64)> {
    let left = label.x;
    let right = left + label.w;
    if left <= ex && ex <= right {
        let ty = ey.clamp(label.y, label.y + label.h);
        return vec![(ex, ey), (ex, ty)];
    }
    if left > ex {
        let end_x = left - gap;
        if end_x <= ex {
            // 标签离外缘很近时，折点不得越过起点，否则线段会折回扇区。
            let near_x = (left - 1.0).max(ex);
            return vec![(ex, ey), (ex, baseline), (near_x, baseline)];
        }
        let elbow_x = (end_x - shoulder).max(ex);
        vec![(ex, ey), (elbow_x, baseline), (end_x, baseline)]
    } else {
        let end_x = right + gap;
        if end_x >= ex {
            let near_x = (right + 1.0).min(ex);
            return vec![(ex, ey), (ex, baseline), (near_x, baseline)];
        }
        let elbow_x = (end_x + shoulder).min(ex);
        vec![(ex, ey), (elbow_x, baseline), (end_x, baseline)]
    }
}

fn pie_point_caption(
    chart: &ColumnChart,
    ser: &Series,
    index: usize,
    value: f64,
    sum: f64,
    show_val: bool,
    show_cat: bool,
    show_percent: bool,
    show_ser: bool,
) -> Option<String> {
    let mut parts = Vec::new();
    if show_ser && !ser.name.is_empty() {
        parts.push(ser.name.clone());
    }
    if show_cat {
        if let Some(cat) = chart.categories.get(index) {
            if !cat.is_empty() {
                parts.push(cat.clone());
            }
        }
    }
    if show_val {
        if let Some(text) = value_label_text_formatted(value, ser.label_num_format) {
            parts.push(text);
        }
    }
    if show_percent && sum > 0.0 && value.is_finite() {
        let pct = (value.abs() / sum * 100.0).round();
        if pct.is_finite() {
            parts.push(format!("{pct:.0}%"));
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

fn draw_scatter_value_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    x_scale: &axis::Scale,
    y_scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
) -> Result<(), Error> {
    let pad = canvas.dpi.pt_to_px_font(6.0);
    for ser in &chart.series {
        if ser.value_label.is_none() {
            continue;
        }
        for (i, value) in ser.values.iter().enumerate() {
            let Some(value) = value.filter(|n| n.is_finite()) else {
                continue;
            };
            if !label_point_is_shown(ser, i) {
                continue;
            }
            let Some(x_value) = ser.x_values.get(i).copied().flatten() else {
                continue;
            };
            if !x_value.is_finite() {
                continue;
            }
            let Some(text) = point_label_text(chart, ser, i, value, None) else {
                continue;
            };
            let key = ser
                .label_show_legend_key
                .then_some(series_label_color(chart, ser, i));
            let h = value_label_height(font, gdi, px);
            let x = x_map(
                x_value,
                x_scale.min,
                x_scale.max,
                plot,
                x_scale.log_base,
                x_scale.reversed,
            );
            let y = y_map(
                value,
                y_scale.min,
                y_scale.max,
                plot,
                y_scale.log_base,
                y_scale.reversed,
            );
            let marker_r = match ser.marker {
                MarkerKind::None => 0.0,
                MarkerKind::Shaped { size, .. } => size / 2.0,
            };
            let w = label_block_width(canvas, font, gdi, &text, px, key.is_some());
            let (lx, top) = match ser.value_label {
                Some(ValueLabel::Top) => (x - w / 2.0, y - h - pad - marker_r),
                Some(ValueLabel::Bottom) => (x - w / 2.0, y + pad + marker_r),
                Some(ValueLabel::Left) => (x - pad - marker_r - w, y - h / 2.0),
                Some(ValueLabel::Center) => (x - w / 2.0, y - h / 2.0),
                _ => (x + pad + marker_r, y - h / 2.0),
            };
            draw_label_block(canvas, font, gdi, &text, lx, top, px, key);
        }
    }
    Ok(())
}

fn paint_combo_layers(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    step: f64,
    log_base: Option<f64>,
    origin: f64,
    reversed: bool,
    group_secondary: Option<bool>,
) -> Result<(), Error> {
    let in_group = |ser: &Series| {
        group_secondary
            .map(|flag| ser.on_secondary == flag)
            .unwrap_or(true)
    };
    if chart
        .series
        .iter()
        .any(|ser| ser.plot_kind == PlotKind::StandardArea && in_group(ser))
    {
        draw_areas(
            canvas,
            chart,
            plot,
            axis_min,
            axis_max,
            origin,
            reversed,
            group_secondary,
        )?;
    }
    if chart
        .series
        .iter()
        .any(|ser| ser.plot_kind == PlotKind::ClusteredColumn && in_group(ser))
    {
        draw_bars(
            canvas,
            chart,
            plot,
            axis_min,
            axis_max,
            step,
            log_base,
            origin,
            reversed,
            group_secondary,
        );
    }
    // line+bar / area+bar keep the first-wrapper column-style axes (cats
    // at the bottom, values at the left). Official still paints barDir=bar
    // as horizontal bars on that plot. Reuse the existing bar geometry;
    // residuals stay under review. Excel leftover gates do not reach here.
    if chart
        .series
        .iter()
        .any(|ser| ser.plot_kind == PlotKind::ClusteredBar && in_group(ser))
    {
        draw_clustered_bars(
            canvas,
            chart,
            plot,
            axis_min,
            axis_max,
            origin,
            reversed,
            group_secondary,
        );
    }
    draw_official_like_drop_hi_low_up_down(
        canvas,
        chart,
        plot,
        axis_min,
        axis_max,
        log_base,
        origin,
        reversed,
        group_secondary,
    );
    if chart
        .series
        .iter()
        .any(|ser| ser.plot_kind == PlotKind::StandardLine && in_group(ser))
    {
        draw_lines(
            canvas,
            chart,
            plot,
            axis_min,
            axis_max,
            log_base,
            reversed,
            group_secondary,
        )?;
    }
    // Official PowerPoint paints a pie wrapper in the same plot as the
    // columns. Close-enough composition; residuals stay under review.
    if group_secondary.is_none()
        && chart
            .series
            .iter()
            .any(|ser| ser.plot_kind == PlotKind::Pie && in_group(ser))
    {
        draw_combo_pie_in_plot(canvas, chart, plot);
    }
    Ok(())
}

pub(super) fn draw_lines(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    log_base: Option<f64>,
    reversed: bool,
    group_secondary: Option<bool>,
) -> Result<(), Error> {
    let cats = chart.categories.len().max(1) as f64;
    let slot = (plot.w + 1.0) / cats;
    if slot <= 0.0 {
        return Ok(());
    }
    let stacked = chart.stacking != Stacking::Clustered;
    let percent = chart.stacking == Stacking::PercentStacked;
    let group: Vec<&Series> = chart
        .series
        .iter()
        .filter(|ser| !ser.values.is_empty() && ser.plot_kind == PlotKind::StandardLine)
        .collect();
    for (si, ser) in group.iter().enumerate() {
        if !group_secondary
            .map(|flag| ser.on_secondary == flag)
            .unwrap_or(true)
        {
            continue;
        }
        let color = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        if ser.line_visible && ser.line_width > 0.0 {
            let mut run = Vec::new();
            for (ci, value) in ser.values.iter().enumerate() {
                let plotted = if stacked {
                    stack_cumulative(&group, ci, si, percent).map(|(_, end)| end)
                } else if let Some(v) = value {
                    if v.is_finite() {
                        Some(*v)
                    } else {
                        None
                    }
                } else if ser.unavailable_points.get(ci).copied().unwrap_or(false)
                    || (ser.span_blanks && !ser.error_points.get(ci).copied().unwrap_or(false))
                {
                    None
                } else {
                    let pts = stroke_points_for_smooth_run(&run, ser.smooth);
                    stroke_run_pattern_join(
                        canvas,
                        &pts,
                        stroke::Style {
                            width: ser.line_width,
                            cap: ser.line_cap,
                        },
                        ser.line_dash.as_deref(),
                        ser.line_join,
                        color,
                    )?;
                    run.clear();
                    None
                };
                if let Some(v) = plotted {
                    run.push(line_point(
                        v, ci, chart, plot, axis_min, axis_max, log_base, reversed,
                    ));
                }
            }
            let pts = stroke_points_for_smooth_run(&run, ser.smooth);
            stroke_run_pattern_join(
                canvas,
                &pts,
                stroke::Style {
                    width: ser.line_width,
                    cap: ser.line_cap,
                },
                ser.line_dash.as_deref(),
                ser.line_join,
                color,
            )?;
        }
        if series_has_any_marker(ser) {
            for (ci, value) in ser.values.iter().enumerate() {
                let plotted = if stacked {
                    stack_cumulative(&group, ci, si, percent).map(|(_, end)| end)
                } else {
                    value.filter(|n| n.is_finite())
                };
                let Some(v) = plotted else {
                    continue;
                };
                let (marker, marker_color, hollow, line) = series_point_marker(ser, ci);
                if matches!(marker, MarkerKind::None) {
                    continue;
                }
                let (x, y) = line_point(v, ci, chart, plot, axis_min, axis_max, log_base, reversed);
                paint_marker_styled(
                    canvas,
                    marker,
                    x,
                    y,
                    marker_color.unwrap_or(color),
                    hollow,
                    line,
                );
            }
        }
        if !stacked {
            let mut samples = Vec::new();
            for (ci, value) in ser.values.iter().enumerate() {
                let Some(v) = value.filter(|n| n.is_finite()) else {
                    continue;
                };
                let (x, _) = line_point(v, ci, chart, plot, axis_min, axis_max, log_base, reversed);
                samples.push((ci as f64 + 1.0, v, x));
            }
            let y_at = |v: f64| {
                y_map(
                    v.clamp(axis_min, axis_max),
                    axis_min,
                    axis_max,
                    plot,
                    log_base,
                    reversed,
                )
            };
            draw_official_like_trendline_err_bars(canvas, ser, &samples, y_at);
        }
    }
    Ok(())
}

pub(super) fn line_point(
    value: f64,
    ci: usize,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    log_base: Option<f64>,
    reversed: bool,
) -> (f64, f64) {
    let x = category_center_x(plot, chart, ci);
    let y = y_map(
        value.clamp(axis_min, axis_max),
        axis_min,
        axis_max,
        plot,
        log_base,
        reversed,
    );
    (x, y)
}

/// Standard area vertices: midCat puts first/last categories on the plot
/// edges (same formula as stacked area). The between path keeps the
/// half-slot line/column formula. Close-enough reuse of the existing
/// midCat rule, not a new unique lock.
fn area_vertex(
    value: f64,
    ci: usize,
    _slot: f64,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    reversed: bool,
    midcat: bool,
    cats: f64,
    chart: &ColumnChart,
) -> (f64, f64) {
    if midcat {
        let x = category_x_midcat(plot, category_slot_index(chart, ci), cats);
        let y = y_map(
            value.clamp(axis_min, axis_max),
            axis_min,
            axis_max,
            plot,
            None,
            reversed,
        );
        (x, y)
    } else {
        line_point(value, ci, chart, plot, axis_min, axis_max, None, reversed)
    }
}

pub(super) fn stroke_run(canvas: &mut Canvas, run: &[(f64, f64)], width: f64, color: [u8; 3]) {
    if let Some(style) = stroke::Style::new(width, stroke::Cap::Round) {
        stroke_run_style(canvas, run, style, color);
    }
}
pub(super) fn stroke_run_pattern(
    canvas: &mut Canvas,
    points: &[(f64, f64)],
    style: stroke::Style,
    pattern: Option<&stroke::DashPattern>,
    color: [u8; 3],
) -> Result<(), Error> {
    stroke_run_pattern_join(canvas, points, style, pattern, stroke::Join::Round, color)
}
pub(super) fn stroke_run_pattern_join(
    canvas: &mut Canvas,
    points: &[(f64, f64)],
    style: stroke::Style,
    pattern: Option<&stroke::DashPattern>,
    join: stroke::Join,
    color: [u8; 3],
) -> Result<(), Error> {
    if let Some(pattern) = pattern {
        if let Some(run) = stroke::Run::new(points) {
            let paths = run
                .dashed_capped(pattern, style, canvas.custom_dash_budget)
                .ok_or_else(|| Error::with_path(ErrorKind::ChartImageUnsupported, "id"))?;
            canvas.custom_dash_budget -= paths.len();
            for mut piece in paths {
                // Do not brighten an otherwise identical straight dash merely
                // because a category/cache point split it into two edges.
                stroke::simplify_collinear(&mut piece.points);
                // No internal join exists on one edge or a zero-body dot. Keep
                // the locked endpoint caps and single-circle primitive.
                if join == stroke::Join::Round || piece.points.len() <= 2 {
                    stroke_run_dash_caps(
                        canvas,
                        &piece.points,
                        style.width,
                        piece.first,
                        piece.last,
                        color,
                    );
                } else {
                    canvas.stroke_custom_dash_union_join(
                        &piece.points,
                        style.width,
                        piece.first,
                        piece.last,
                        join,
                        color,
                    );
                }
            }
        }
    } else if join != stroke::Join::Round {
        // One solid run, not a fabricated enormous dash. Gaps are split by the
        // caller, so both true ends get their cap and no dash budget is spent.
        let mut run = points.to_vec();
        stroke::simplify_collinear(&mut run);
        if run.len() <= 2 {
            stroke_run_style(canvas, &run, style, color);
        } else {
            canvas.stroke_custom_dash_union_join(
                &run,
                style.width,
                style.cap,
                style.cap,
                join,
                color,
            );
        }
    } else {
        stroke_run_style(canvas, points, style, color);
    }
    Ok(())
}

// Only the new custom-dash path uses independently resolved dash/run caps.
// The accepted solid rasterizer and default cap behavior stay byte-for-byte.
pub(super) fn stroke_run_dash_caps(
    canvas: &mut Canvas,
    points: &[(f64, f64)],
    width: f64,
    first: stroke::Cap,
    last: stroke::Cap,
    color: [u8; 3],
) {
    // Only an explicit zero-body ROUND dash is a point. Do not change legacy
    // solid degenerate runs or turn a closed polyline into a dot.
    if points.len() == 2
        && points[0] == points[1]
        && first == stroke::Cap::Round
        && last == stroke::Cap::Round
    {
        canvas.stroke_segment(
            points[0].0,
            points[0].1,
            points[0].0,
            points[0].1,
            width,
            color,
        );
        return;
    }
    if points.len() == 2 {
        canvas.stroke_segment_capped(points[0], points[1], width, first, last, color);
    } else {
        canvas.stroke_custom_dash_union(points, width, first, last, color);
    }
}

pub(super) fn stroke_run_style(
    canvas: &mut Canvas,
    points: &[(f64, f64)],
    style: stroke::Style,
    color: [u8; 3],
) {
    if let Some(run) = stroke::Run::new(points) {
        let endpoints = if style.cap == stroke::Cap::Round {
            Some((0, run.last_segment()))
        } else {
            let mut nonzero = run.segments().filter(|segment| segment.length > 0.0);
            nonzero.next().map(|first| {
                (
                    first.index,
                    nonzero.last().map_or(first.index, |last| last.index),
                )
            })
        };
        let Some((first_index, last_index)) = endpoints else {
            return;
        };
        for segment in run.segments() {
            if style.cap != stroke::Cap::Round && segment.length == 0.0 {
                continue;
            }
            // Only true run endpoints receive caps; internal joins retain the
            // existing round-join baseline. Arc coordinates never reset here.
            let first = if segment.index == first_index {
                style.cap
            } else {
                stroke::Cap::Round
            };
            let last = if segment.index == last_index {
                style.cap
            } else {
                stroke::Cap::Round
            };
            canvas.stroke_segment_capped(segment.from, segment.to, style.width, first, last, color);
        }
    } else if style.cap == stroke::Cap::Round {
        // Preserve the old valid-segment behavior for a nonfinite legacy run.
        for pair in points.windows(2) {
            canvas.stroke_segment(
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1,
                style.width,
                color,
            );
        }
    }
}

fn stroke_area_outline(
    canvas: &mut Canvas,
    run: &[(f64, f64)],
    ser: &Series,
    color: [u8; 3],
) -> Result<(), Error> {
    // Official PowerPoint 16 paints official-like a:prstDash on an area
    // outline. Reuse the existing dashed stroke on the same top run that
    // a solid area outline already uses. Solid outlines stay on stroke_run
    // so already-painted area strokes are unchanged.
    if !ser.line_visible || ser.line_width <= 0.0 {
        return Ok(());
    }
    if ser.line_dash.is_some() {
        if let Some(style) = stroke::Style::new(ser.line_width, ser.line_cap) {
            stroke_run_pattern_join(
                canvas,
                run,
                style,
                ser.line_dash.as_deref(),
                ser.line_join,
                color,
            )?;
        }
    } else {
        stroke_run(canvas, run, ser.line_width, color);
    }
    Ok(())
}

pub(super) fn draw_areas(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    origin: f64,
    reversed: bool,
    group_secondary: Option<bool>,
) -> Result<(), Error> {
    let cats = chart.categories.len().max(1) as f64;
    let slot = (plot.w + 1.0) / cats;
    if slot <= 0.0 {
        return Ok(());
    }
    let zero_y = y_map(
        origin.clamp(axis_min, axis_max),
        axis_min,
        axis_max,
        plot,
        None,
        reversed,
    );
    if chart.stacking != Stacking::Clustered {
        draw_stacked_areas(canvas, chart, plot, axis_min, axis_max, reversed)?;
        return Ok(());
    }
    for ser in &chart.series {
        if ser.plot_kind != PlotKind::StandardArea {
            continue;
        }
        if !group_secondary
            .map(|flag| ser.on_secondary == flag)
            .unwrap_or(true)
        {
            continue;
        }
        let fill = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        let stroke = ser.line_color.unwrap_or(fill);
        let paint = area_band_paint(ser, fill, plot);
        let mut run = Vec::new();
        for (ci, value) in ser.values.iter().enumerate() {
            match value {
                Some(v) if v.is_finite() => {
                    run.push(area_vertex(
                        *v,
                        ci,
                        slot,
                        plot,
                        axis_min,
                        axis_max,
                        reversed,
                        chart.area_midcat,
                        cats,
                        chart,
                    ));
                }
                None if chart.area_missing_as_zero => {
                    run.push(area_vertex(
                        0.0,
                        ci,
                        slot,
                        plot,
                        axis_min,
                        axis_max,
                        reversed,
                        chart.area_midcat,
                        cats,
                        chart,
                    ));
                }
                _ => {
                    fill_area_run_paint(canvas, &run, zero_y, paint);
                    stroke_area_outline(canvas, &run, ser, stroke)?;
                    run.clear();
                }
            }
        }
        fill_area_run_paint(canvas, &run, zero_y, paint);
        stroke_area_outline(canvas, &run, ser, stroke)?;
        let mut samples = Vec::new();
        for (ci, value) in ser.values.iter().enumerate() {
            let Some(v) = value.filter(|n| n.is_finite()) else {
                continue;
            };
            let (x, _) = area_vertex(
                v,
                ci,
                slot,
                plot,
                axis_min,
                axis_max,
                reversed,
                chart.area_midcat,
                cats,
                chart,
            );
            samples.push((ci as f64 + 1.0, v, x));
        }
        let y_at = |v: f64| {
            y_map(
                v.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                None,
                reversed,
            )
        };
        draw_official_like_trendline_err_bars(canvas, ser, &samples, y_at);
    }
    Ok(())
}

pub(super) fn draw_stacked_areas(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    reversed: bool,
) -> Result<(), Error> {
    let cats = chart.categories.len().max(1) as f64;
    let percent = chart.stacking == Stacking::PercentStacked;
    // Mixed combo (stacked area + clustered col) must not fold column
    // series into the area stack; only StandardArea series share a stack.
    let group: Vec<&Series> = chart
        .series
        .iter()
        .filter(|ser| !ser.values.is_empty())
        .filter(|ser| ser.plot_kind == PlotKind::StandardArea)
        .collect();
    for (si, ser) in group.iter().enumerate() {
        let fill = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        let stroke = ser.line_color.unwrap_or(fill);
        let mut tops = Vec::new();
        let mut bases = Vec::new();
        for ci in 0..ser.values.len() {
            let Some((base, end)) = stack_cumulative(&group, ci, si, percent) else {
                fill_area_bands(canvas, &tops, &bases, fill);
                stroke_area_outline(canvas, &tops, ser, stroke)?;
                tops.clear();
                bases.clear();
                continue;
            };
            // Official PowerPoint 16 stacked area with valAx crossBetween=between
            // puts first/last vertices on the same category-center slots as the
            // A/B/C labels and drop lines, not the midCat plot edges.
            let x = if chart.area_midcat {
                category_x_midcat(plot, category_slot_index(chart, ci), cats)
            } else {
                category_center_x(plot, chart, ci)
            };
            let y_end = y_map(
                end.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                None,
                reversed,
            );
            let y_base = y_map(
                base.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                None,
                reversed,
            );
            tops.push((x, y_end));
            bases.push((x, y_base));
        }
        fill_area_bands(canvas, &tops, &bases, fill);
        stroke_area_outline(canvas, &tops, ser, stroke)?;
    }
    Ok(())
}

pub(super) fn category_x_midcat(plot: &Rect, ci: usize, cats: f64) -> f64 {
    if cats <= 1.0 {
        plot.x + plot.w / 2.0
    } else {
        plot.x + plot.w * (ci as f64) / (cats - 1.0)
    }
}

fn fill_area_run_paint(
    canvas: &mut Canvas,
    run: &[(f64, f64)],
    zero_y: f64,
    paint: AreaBandPaint<'_>,
) {
    for pair in run.windows(2) {
        fill_area_span_paint(canvas, pair[0], pair[1], zero_y, paint);
    }
}

fn fill_area_span_paint(
    canvas: &mut Canvas,
    start: (f64, f64),
    end: (f64, f64),
    zero_y: f64,
    paint: AreaBandPaint<'_>,
) {
    fill_area_band_paint(
        canvas,
        start,
        (start.0, zero_y),
        end,
        (end.0, zero_y),
        paint,
    );
}

pub(super) fn fill_area_bands(
    canvas: &mut Canvas,
    tops: &[(f64, f64)],
    bases: &[(f64, f64)],
    color: [u8; 3],
) {
    let n = tops.len().min(bases.len());
    for i in 1..n {
        fill_area_band(canvas, tops[i - 1], bases[i - 1], tops[i], bases[i], color);
    }
}

/// Fill the band between the previous cumulative polyline and the current one.
/// Official mixed stacked areas can have those polylines cross; split there
/// so the fill does not depend on a self-intersecting quad.
pub(super) fn fill_area_band(
    canvas: &mut Canvas,
    top0: (f64, f64),
    base0: (f64, f64),
    top1: (f64, f64),
    base1: (f64, f64),
    color: [u8; 3],
) {
    fill_area_band_paint(
        canvas,
        top0,
        base0,
        top1,
        base1,
        AreaBandPaint::Solid(color, 255),
    );
}

#[derive(Clone, Copy)]
enum AreaBandPaint<'a> {
    Solid([u8; 3], u8),
    Pattern(&'a super::pattern::PatternFill),
    Linear {
        grad: &'a LinearFrameGrad,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
    Skip,
}

fn area_band_paint<'a>(ser: &'a Series, fallback: [u8; 3], plot: &Rect) -> AreaBandPaint<'a> {
    if ser.area_no_fill {
        AreaBandPaint::Skip
    } else if let Some(grad) = ser.area_linear.as_ref() {
        AreaBandPaint::Linear {
            grad,
            x: plot.x,
            y: plot.y,
            w: plot.w,
            h: plot.h,
        }
    } else if let Some(pattern) = ser.area_pattern.as_ref() {
        AreaBandPaint::Pattern(pattern)
    } else {
        AreaBandPaint::Solid(fallback, ser.fill_alpha)
    }
}

fn fill_area_band_paint(
    canvas: &mut Canvas,
    top0: (f64, f64),
    base0: (f64, f64),
    top1: (f64, f64),
    base1: (f64, f64),
    paint: AreaBandPaint<'_>,
) {
    if matches!(paint, AreaBandPaint::Skip) {
        return;
    }
    let (x0, y0) = top0;
    let (_, b0) = base0;
    let (x1, y1) = top1;
    let (_, b1) = base1;
    if ![x0, y0, b0, x1, y1, b1].iter().all(|v| v.is_finite()) {
        return;
    }
    if (y0 - b0).abs() < 1e-12 && (y1 - b1).abs() < 1e-12 {
        return;
    }
    let s0 = y0 - b0;
    let s1 = y1 - b1;
    if s0 * s1 < 0.0 {
        let t = s0 / (s0 - s1);
        let xc = x0 + t * (x1 - x0);
        let yc = y0 + t * (y1 - y0);
        fill_area_polygon(canvas, &[(x0, b0), (x0, y0), (xc, yc)], paint);
        fill_area_polygon(canvas, &[(xc, yc), (x1, y1), (x1, b1)], paint);
    } else {
        fill_area_polygon(canvas, &[(x0, b0), (x0, y0), (x1, y1), (x1, b1)], paint);
    }
}

fn fill_area_polygon(canvas: &mut Canvas, pts: &[(f64, f64)], paint: AreaBandPaint<'_>) {
    match paint {
        AreaBandPaint::Skip => {}
        AreaBandPaint::Solid(color, alpha) => canvas.fill_polygon_alpha(pts, color, alpha),
        AreaBandPaint::Pattern(patt) => canvas.fill_polygon_pattern(pts, patt),
        AreaBandPaint::Linear { grad, x, y, w, h } => {
            canvas.fill_polygon_linear(pts, grad, x, y, w, h)
        }
    }
}

pub(super) fn paint_marker(
    canvas: &mut Canvas,
    marker: MarkerKind,
    x: f64,
    y: f64,
    color: [u8; 3],
) {
    paint_marker_styled(canvas, marker, x, y, color, false, None);
}

fn stroke_closed_poly(canvas: &mut Canvas, pts: &[(f64, f64)], width: f64, color: [u8; 3]) {
    if pts.len() < 2 || !(width > 0.0) {
        return;
    }
    for i in 0..pts.len() {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % pts.len()];
        canvas.stroke_segment(x0, y0, x1, y1, width, color);
    }
}

/// Slide-only official-like hollow markers (`a:noFill`) stroke the existing
/// marker path. Filled markers keep the current fill. Legend keys stay filled;
/// hollow legend swatches are a residual, not invented here.
pub(super) fn paint_marker_styled(
    canvas: &mut Canvas,
    marker: MarkerKind,
    x: f64,
    y: f64,
    color: [u8; 3],
    hollow: bool,
    line: Option<MarkerLine>,
) {
    let MarkerKind::Shaped { symbol, size } = marker else {
        return;
    };
    if size <= 0.0 || !x.is_finite() || !y.is_finite() {
        return;
    }
    let half = size / 2.0;
    let stroke_color = line.map(|l| l.color).unwrap_or(color);
    let stroke_w = line
        .map(|l| l.width)
        .unwrap_or_else(|| canvas.dpi.scale_f(1.0));
    if hollow {
        match symbol {
            MarkerSymbol::Circle => {
                let inner = (half - stroke_w / 2.0).max(0.0);
                let outer = half + stroke_w / 2.0;
                canvas.fill_ring_wedge(x, y, inner, outer, 0.0, 360.0, stroke_color, 255);
            }
            MarkerSymbol::Square => stroke_closed_poly(
                canvas,
                &[
                    (x - half, y - half),
                    (x + half, y - half),
                    (x + half, y + half),
                    (x - half, y + half),
                ],
                stroke_w,
                stroke_color,
            ),
            MarkerSymbol::Diamond => stroke_closed_poly(
                canvas,
                &[(x, y - half), (x + half, y), (x, y + half), (x - half, y)],
                stroke_w,
                stroke_color,
            ),
            MarkerSymbol::Triangle => stroke_closed_poly(
                canvas,
                &[(x, y - half), (x + half, y + half), (x - half, y + half)],
                stroke_w,
                stroke_color,
            ),
            MarkerSymbol::X | MarkerSymbol::Plus | MarkerSymbol::Star => {
                paint_marker(canvas, marker, x, y, stroke_color);
            }
            MarkerSymbol::Dash => {
                let h = canvas.dpi.pt_to_px_font(2.0);
                let hh = h / 2.0;
                stroke_closed_poly(
                    canvas,
                    &[
                        (x - half, y - hh),
                        (x + half, y - hh),
                        (x + half, y + hh),
                        (x - half, y + hh),
                    ],
                    stroke_w,
                    stroke_color,
                );
            }
            MarkerSymbol::Dot => {
                let h = canvas.dpi.pt_to_px_font(2.0).max(size * 0.35);
                let hh = h / 2.0;
                let hw = (size * 0.55).max(canvas.dpi.pt_to_px_font(3.0));
                stroke_closed_poly(
                    canvas,
                    &[
                        (x - hw, y - hh),
                        (x + hw, y - hh),
                        (x + hw, y + hh),
                        (x - hw, y + hh),
                    ],
                    stroke_w,
                    stroke_color,
                );
            }
        }
        return;
    }
    match symbol {
        MarkerSymbol::Circle => canvas.fill_circle(x, y, half, color),
        MarkerSymbol::Square => canvas.fill_polygon(
            &[
                (x - half, y - half),
                (x + half, y - half),
                (x + half, y + half),
                (x - half, y + half),
            ],
            color,
        ),
        MarkerSymbol::Diamond => canvas.fill_polygon(
            &[(x, y - half), (x + half, y), (x, y + half), (x - half, y)],
            color,
        ),
        MarkerSymbol::Triangle => canvas.fill_polygon(
            &[(x, y - half), (x + half, y + half), (x - half, y + half)],
            color,
        ),
        MarkerSymbol::X => {
            let w = canvas.dpi.scale_f(1.0);
            canvas.stroke_segment(x - half, y - half, x + half, y + half, w, color);
            canvas.stroke_segment(x + half, y - half, x - half, y + half, w, color);
        }
        MarkerSymbol::Plus => {
            let w = canvas.dpi.scale_f(1.0);
            canvas.stroke_segment(x - half, y, x + half, y, w, color);
            canvas.stroke_segment(x, y - half, x, y + half, w, color);
        }
        MarkerSymbol::Star => {
            // Official auto star is an asterisk: X plus a vertical bar (no horizontal).
            let w = canvas.dpi.scale_f(1.0);
            canvas.stroke_segment(x - half, y - half, x + half, y + half, w, color);
            canvas.stroke_segment(x + half, y - half, x - half, y + half, w, color);
            canvas.stroke_segment(x, y - half, x, y + half, w, color);
        }
        MarkerSymbol::Dash => {
            let h = canvas.dpi.pt_to_px_font(2.0);
            let hh = h / 2.0;
            canvas.fill_polygon(
                &[
                    (x - half, y - hh),
                    (x + half, y - hh),
                    (x + half, y + hh),
                    (x - half, y + hh),
                ],
                color,
            );
        }
        MarkerSymbol::Dot => {
            // Horizontal close tick: wider than tall so it reads on a stem.
            let h = canvas.dpi.pt_to_px_font(2.0).max(size * 0.35);
            let hh = h / 2.0;
            let hw = (size * 0.55).max(canvas.dpi.pt_to_px_font(3.0));
            canvas.fill_polygon(
                &[
                    (x - hw, y - hh),
                    (x + hw, y - hh),
                    (x + hw, y + hh),
                    (x - hw, y + hh),
                ],
                color,
            );
        }
    }
}

// Excel's line sample is a 20pt segment, not the square marker box.
// Public 10/14/20pt legend-font probes at 432/600pt chart widths keep the
// same 32px ink span at 106dpi (20pt centreline plus the 2.25pt round caps).
// LegendKey.Width reports the marker box and is not the segment extent.
/// 三维折线的图例表示色带，不使用二维折线的线段和标记。
pub(super) fn legend_series_key_kind(chart: &ColumnChart) -> PlotKind {
    if chart.chart3d == Some(Chart3DKind::Line) {
        PlotKind::ClusteredColumn
    } else {
        chart.kind
    }
}

/// Right-legend key width for a whole chart. Marker-only scatter and bubble
/// keep marker-sized keys; filled radar uses the filled square key.
pub(super) fn chart_legend_key_width(chart: &ColumnChart, square: i32, dpi: RenderDpi) -> i32 {
    if legend_filled_radar(chart) {
        return square;
    }
    if legend_marker_only(chart) {
        return dpi.pt_to_px_font(7.0).round() as i32;
    }
    legend_key_width(legend_series_key_kind(chart), square, dpi)
}

pub(super) fn legend_is_bubble(chart: &ColumnChart) -> bool {
    chart
        .other
        .as_ref()
        .is_some_and(|o| o.kind == OtherKind::Bubble)
}

pub(super) fn legend_filled_radar(chart: &ColumnChart) -> bool {
    chart
        .other
        .as_ref()
        .is_some_and(|o| o.kind == OtherKind::Radar && o.radar_style == RadarStyle::Filled)
}

fn legend_marker_only(chart: &ColumnChart) -> bool {
    legend_is_bubble(chart)
        || (matches!(chart.kind, PlotKind::Scatter { .. })
            && chart.other.is_none()
            && !chart.series.is_empty()
            && chart
                .series
                .iter()
                .all(|s| !s.line_visible || s.line_width <= 0.0))
}

pub(super) fn legend_key_width(kind: PlotKind, square: i32, dpi: RenderDpi) -> i32 {
    if matches!(kind, PlotKind::StandardLine | PlotKind::Scatter { .. }) {
        dpi.pt_to_px_font(20.0).round() as i32
    } else {
        square
    }
}

/// Drawn swatch-to-series-name gap for filled square keys (column, bar, area,
/// pie). 96 dpi keeps the locked `LEGEND_GAP` (6). Non-96 uses one EMU
/// round (`px96_to_px_native(LEGEND_GAP)`), same spirit as Word/PPT. Not the
/// old fixed `LEGEND_GAP_SCALED_DPI=2` close-enough hack. Plot reservation
/// still uses `legend_filled_key_reserve_gap`. Line/scatter keys keep 1.5pt.
pub(super) fn legend_filled_key_gap(dpi: RenderDpi) -> i32 {
    if dpi.is_default() {
        LEGEND_GAP
    } else {
        dpi.px96_to_px_native(LEGEND_GAP)
    }
}

/// Plot-area reservation for a filled-key gap. One EMU round of LEGEND_GAP
/// so 96 dpi stays 6 and non-96 matches `px96_to_px_native`.
pub(super) fn legend_filled_key_reserve_gap(dpi: RenderDpi) -> i32 {
    dpi.px96_to_px_native(LEGEND_GAP)
}

pub(super) fn legend_key_gap(kind: PlotKind, dpi: RenderDpi) -> i32 {
    if matches!(kind, PlotKind::StandardLine | PlotKind::Scatter { .. }) {
        dpi.pt_to_px_font(1.5).round() as i32
    } else {
        legend_filled_key_gap(dpi)
    }
}

#[cfg(test)]
pub(super) fn draw_plot_key(
    canvas: &mut Canvas,
    kind: PlotKind,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
    marker: MarkerKind,
) {
    draw_plot_key_styled(canvas, kind, x0, y0, x1, y1, color, marker, None, None).unwrap();
}

pub(super) fn draw_plot_key_styled(
    canvas: &mut Canvas,
    kind: PlotKind,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
    marker: MarkerKind,
    style: Option<stroke::Style>,
    pattern: Option<&stroke::DashPattern>,
) -> Result<(), Error> {
    match kind {
        PlotKind::ClusteredColumn
        | PlotKind::ClusteredBar
        | PlotKind::StandardArea
        | PlotKind::Pie => canvas.fill_rect(x0, y0, x1, y1, color),
        PlotKind::StandardLine | PlotKind::Scatter { connect: true } => {
            let mid_y = (f64::from(y0) + f64::from(y1)) / 2.0;
            let line_end = f64::from(x0) + canvas.dpi.pt_to_px_font(20.0);
            let mid_x = (f64::from(x0) + line_end) / 2.0;
            if let Some(style) = style {
                stroke_run_pattern(
                    canvas,
                    &[(f64::from(x0), mid_y), (line_end, mid_y)],
                    style,
                    pattern,
                    color,
                )?;
            } else {
                canvas.stroke_segment(
                    f64::from(x0),
                    mid_y,
                    line_end,
                    mid_y,
                    excel_chart_line_width_px(canvas.dpi.pt_to_px_font(2.25)),
                    color,
                );
            }
            let size = f64::from((x1 - x0).abs().min((y1 - y0).abs()));
            paint_marker(canvas, with_marker_size(marker, size), mid_x, mid_y, color);
        }
        PlotKind::Scatter { connect: false } => {
            let mid_y = (f64::from(y0) + f64::from(y1)) / 2.0;
            let mid_x = (f64::from(x0) + f64::from(x1)) / 2.0;
            let size = f64::from((x1 - x0).abs().min((y1 - y0).abs()));
            paint_marker(canvas, with_marker_size(marker, size), mid_x, mid_y, color);
        }
    }
    Ok(())
}

pub(super) fn category_slot_origin(
    plot: &Rect,
    index: usize,
    cats: usize,
    from_bottom: bool,
) -> f64 {
    let cats = cats.max(1) as f64;
    let slot = (plot.h + 1.0) / cats;
    if from_bottom {
        plot.y + plot.h + 1.0 - slot * (index as f64 + 1.0)
    } else {
        plot.y + slot * index as f64
    }
}

pub(super) fn category_mid_y(plot: &Rect, index: usize, cats: usize, from_bottom: bool) -> f64 {
    let cats = cats.max(1) as f64;
    let slot = (plot.h + 1.0) / cats;
    category_slot_origin(plot, index, cats as usize, from_bottom) + slot / 2.0
}

fn category_y_midcat(plot: &Rect, ci: usize, cats: usize, from_bottom: bool) -> f64 {
    let cats = cats.max(1) as f64;
    if cats <= 1.0 {
        plot.y + plot.h / 2.0
    } else if from_bottom {
        plot.y + plot.h * (cats - 1.0 - ci as f64) / (cats - 1.0)
    } else {
        plot.y + plot.h * (ci as f64) / (cats - 1.0)
    }
}

fn category_center_y(plot: &Rect, chart: &ColumnChart, index: usize) -> f64 {
    if chart.bar_midcat {
        category_y_midcat(plot, index, chart.categories.len(), chart.cats_from_bottom)
    } else {
        category_mid_y(plot, index, chart.categories.len(), chart.cats_from_bottom)
    }
}

fn bar_cluster_origin(
    plot: &Rect,
    chart: &ColumnChart,
    index: usize,
    side: f64,
    cluster: f64,
) -> f64 {
    if chart.bar_midcat {
        category_y_midcat(plot, index, chart.categories.len(), chart.cats_from_bottom)
            - cluster / 2.0
    } else {
        category_slot_origin(plot, index, chart.categories.len(), chart.cats_from_bottom) + side
    }
}

/// Office inversion is a white negative fill with an automatic black 0.75 pt
/// outline, NOT a solid accent and NOT transparent. Public Point.Fill/Line
/// properties and toggled Series.InvertIfNegative exports lock this default.
/// The 0.75 pt hairline snaps to a 1 device-pixel solid stroke on the integer
/// edges; it is not a centered anti-aliased strip of that width.
pub(super) fn draw_bar_value(
    canvas: &mut Canvas,
    series: &Series,
    index: usize,
    value: f64,
    bounds: [i32; 4],
    color: [u8; 3],
) {
    let [x0, y0, x1, y1] = bounds;
    let invert = series
        .point_inversion
        .get(index)
        .copied()
        .flatten()
        .unwrap_or(series.invert_if_negative);
    let point_fill = series
        .point_bar_fill
        .get(index)
        .and_then(|fill| fill.as_ref());
    let outline = series
        .point_bar_outline
        .get(index)
        .and_then(|line| line.as_ref())
        .or(series.bar_outline.as_ref());
    if matches!(point_fill, Some(SlideColBarFill::NoFill)) {
        if let Some(line) = outline {
            canvas.stroke_frame_rect(
                f64::from(x0),
                f64::from(y0),
                f64::from(x1),
                f64::from(y1),
                line,
            );
        }
        return;
    }
    if series.area_no_fill && point_fill.is_none() {
        if let Some(line) = outline {
            canvas.stroke_frame_rect(
                f64::from(x0),
                f64::from(y0),
                f64::from(x1),
                f64::from(y1),
                line,
            );
        }
        return;
    }
    if value >= 0.0 || !invert {
        if let Some(fill) = point_fill {
            match fill {
                SlideColBarFill::NoFill => {}
                SlideColBarFill::Solid(solid) => {
                    canvas.fill_rect(x0, y0, x1, y1, *solid);
                }
                SlideColBarFill::Linear(grad) => {
                    canvas.fill_linear_rect(x0, y0, x1, y1, grad);
                }
                SlideColBarFill::Pattern(patt) => {
                    canvas.fill_pattern_rect(x0, y0, x1, y1, patt);
                }
            }
        } else if let Some(grad) = series.area_linear.as_ref() {
            canvas.fill_linear_rect(x0, y0, x1, y1, grad);
        } else if let Some(patt) = series.area_pattern.as_ref() {
            canvas.fill_pattern_rect(x0, y0, x1, y1, patt);
        } else {
            canvas.fill_rect(x0, y0, x1, y1, color);
        }
        if let Some(line) = outline {
            canvas.stroke_frame_rect(
                f64::from(x0),
                f64::from(y0),
                f64::from(x1),
                f64::from(y1),
                line,
            );
        }
        return;
    }
    canvas.fill_rect(x0, y0, x1, y1, [255; 3]);
    let (visible, width, stroke) = series
        .negative_outline
        .as_ref()
        .map_or((true, canvas.dpi.pt_to_px_font(0.75), INK), |line| {
            (line.visible, line.width, line.color.unwrap_or(INK))
        });
    if visible && width > 0.0 {
        // Official automatic 0.75 pt outline is a 1 device-pixel solid black
        // hairline on the integer edges: left on the value tick, right on the
        // zero axis for a negative bar. Centered stroke_segment along those
        // same integers at ~1.10 px (0.75 pt at 106 dpi) covers both adjacent
        // pixel centers at ~55% and paints a 2 px #727272 double line with no
        // black core; overlapping end caps also dirty the corners. Do not thin
        // the 0.75 pt source width to fake a 1 px AA stroke; snap to the grid.
        canvas.hline_i(x0, x1, y0, stroke);
        canvas.hline_i(x0, x1, y1, stroke);
        canvas.vline_i(x0, y0, y1, stroke);
        canvas.vline_i(x1, y0, y1, stroke);
    }
}

/// Official Excel 16 stacked / percentStacked: positives accumulate upward
/// (or right) from zero in series order; negatives accumulate the other way
/// from zero, independently. Omitted or non-finite points are skipped and
/// later series pack onto the running total. percentStacked uses value/sum
/// of all (required positive finite) points in the category.
fn stacked_log_scale(chart: &ColumnChart, budget: i32) -> Result<axis::Scale, Error> {
    if chart
        .series
        .iter()
        .flat_map(|series| series.values.iter().flatten())
        .any(|value| *value <= 0.0)
    {
        return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
    }
    // 对数轴不从零开始。只用实际堆叠端点定范围，零基线裁到轴的下限。
    axis::scale_values(
        cumulative_extent_values(&chart.series).into_iter(),
        chart.axis,
        budget,
    )
}

/// Per-category positive and negative stack totals for auto scale. Official
/// F22-6 omits min/max/major; feeding raw point values would clip the stack
/// (max 40 vs stacked 70). Reuses scale_values, not a unique official lock.
pub(super) fn stacked_extent_values(series: &[Series]) -> Vec<Option<f64>> {
    // Mixed combo charts may carry chart.stacking from an area wrapper while
    // also holding clustered columns. Sum only within each plot_kind so the
    // shared axis top matches independent overlay extents.
    let mut kinds = Vec::new();
    for ser in series {
        if !kinds.contains(&ser.plot_kind) {
            kinds.push(ser.plot_kind);
        }
    }
    let mut out = Vec::new();
    for kind in kinds {
        let group: Vec<&Series> = series.iter().filter(|ser| ser.plot_kind == kind).collect();
        let n = group.iter().map(|ser| ser.values.len()).max().unwrap_or(0);
        for ci in 0..n {
            let mut pos = 0.0;
            let mut neg = 0.0;
            let mut any = false;
            for ser in &group {
                let Some(v) = ser.values.get(ci).copied().flatten() else {
                    continue;
                };
                if !v.is_finite() {
                    continue;
                }
                any = true;
                if v >= 0.0 {
                    pos += v;
                } else {
                    neg += v;
                }
            }
            if any {
                if pos > 0.0 {
                    out.push(Some(pos));
                }
                if neg < 0.0 {
                    out.push(Some(neg));
                }
            }
        }
    }
    out
}

/// Algebraic running totals in series order, for line/area stacked auto
/// scale. Official F23-7 omits min/max/major on a stacked line; feeding
/// raw point values would clip the cumulative (max 40 vs 70). This is
/// not the F22 bar pos/neg packing extent. Reuses scale_values, not a
/// unique official lock.
pub(super) fn cumulative_extent_values(series: &[Series]) -> Vec<Option<f64>> {
    // Mixed combo (stacked area/line + clustered col) must not fold foreign
    // plot kinds into the cumulative stack; sum only within each plot_kind.
    let mut kinds = Vec::new();
    for ser in series {
        if !kinds.contains(&ser.plot_kind) {
            kinds.push(ser.plot_kind);
        }
    }
    let mut out = Vec::new();
    for kind in kinds {
        let group: Vec<&Series> = series.iter().filter(|ser| ser.plot_kind == kind).collect();
        let n = group.iter().map(|ser| ser.values.len()).max().unwrap_or(0);
        for ci in 0..n {
            let mut run = 0.0;
            for ser in &group {
                let Some(v) = ser.values.get(ci).copied().flatten() else {
                    continue;
                };
                if !v.is_finite() {
                    continue;
                }
                run += v;
                out.push(Some(run));
            }
        }
    }
    out
}

pub(super) fn stack_segment(
    group: &[&Series],
    ci: usize,
    si: usize,
    percent: bool,
) -> Option<(f64, f64)> {
    if si >= group.len() {
        return None;
    }
    let mut denom = 0.0;
    if percent {
        for ser in group {
            let v = ser.values.get(ci).copied().flatten()?;
            if !v.is_finite() || v <= 0.0 {
                return None;
            }
            denom += v;
        }
        if denom <= 0.0 {
            return None;
        }
    }
    let mut pos = 0.0;
    let mut neg = 0.0;
    for (i, ser) in group.iter().enumerate() {
        let Some(v) = ser.values.get(ci).copied().flatten() else {
            continue;
        };
        if !v.is_finite() {
            continue;
        }
        let v = if percent { v / denom } else { v };
        let (base, end) = if v >= 0.0 {
            let b = pos;
            pos += v;
            (b, pos)
        } else {
            let b = neg;
            neg += v;
            (b, neg)
        };
        if i == si {
            if (end - base).abs() < 1e-12 {
                return None;
            }
            return Some((base, end));
        }
    }
    None
}

/// Official Excel 16 lineChart / areaChart stacked and percentStacked use an
/// algebraic running total in series order (F23). This is not the F22 bar
/// rule that stacks positives and negatives independently from zero.
pub(super) fn stack_cumulative(
    group: &[&Series],
    ci: usize,
    si: usize,
    percent: bool,
) -> Option<(f64, f64)> {
    if si >= group.len() {
        return None;
    }
    let mut denom = 0.0;
    if percent {
        for ser in group {
            let v = ser.values.get(ci).copied().flatten()?;
            if !v.is_finite() || v <= 0.0 {
                return None;
            }
            denom += v;
        }
        if denom <= 0.0 {
            return None;
        }
    }
    let mut acc = 0.0;
    for (i, ser) in group.iter().enumerate() {
        let v = ser.values.get(ci).copied().flatten()?;
        if !v.is_finite() {
            return None;
        }
        let v = if percent { v / denom } else { v };
        let base = acc;
        acc += v;
        if i == si {
            return Some((base, acc));
        }
    }
    None
}

pub(super) fn stacked_edge_y(
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    step: f64,
    edge: f64,
    log_base: Option<f64>,
    reversed: bool,
    axis_origin: f64,
) -> i32 {
    let clipped = edge.clamp(axis_min, axis_max);
    if (edge - axis_origin).abs() <= 1e-12 || (edge < axis_origin && log_base.is_none()) {
        crossing_axis_y_mode(
            plot,
            axis_min,
            axis_max,
            step,
            clipped,
            if (edge - axis_origin).abs() <= 1e-12 {
                log_base
            } else {
                None
            },
            reversed,
        )
    } else {
        y_map(clipped, axis_min, axis_max, plot, log_base, reversed).round() as i32
    }
}

/// Close-enough line in bar coordinates (value along X, category along Y).
fn draw_lines_horizontal(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    reversed: bool,
    group_secondary: Option<bool>,
) -> Result<(), Error> {
    let _cats = chart.categories.len().max(1);
    for ser in &chart.series {
        if ser.plot_kind != PlotKind::StandardLine {
            continue;
        }
        if !group_secondary
            .map(|flag| ser.on_secondary == flag)
            .unwrap_or(true)
        {
            continue;
        }
        let color = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        let point_at = |ci: usize, v: f64| -> (f64, f64) {
            let y = category_center_y(plot, chart, ci);
            let x = x_of_dir(
                v.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                reversed,
            );
            (x, y)
        };
        if ser.line_visible && ser.line_width > 0.0 {
            let mut run = Vec::new();
            for (ci, value) in ser.values.iter().enumerate() {
                if let Some(v) = value.filter(|n| n.is_finite()) {
                    run.push(point_at(ci, v));
                } else {
                    let pts = stroke_points_for_smooth_run(&run, ser.smooth);
                    stroke_run_pattern_join(
                        canvas,
                        &pts,
                        stroke::Style {
                            width: ser.line_width,
                            cap: ser.line_cap,
                        },
                        ser.line_dash.as_deref(),
                        ser.line_join,
                        color,
                    )?;
                    run.clear();
                }
            }
            let pts = stroke_points_for_smooth_run(&run, ser.smooth);
            stroke_run_pattern_join(
                canvas,
                &pts,
                stroke::Style {
                    width: ser.line_width,
                    cap: ser.line_cap,
                },
                ser.line_dash.as_deref(),
                ser.line_join,
                color,
            )?;
        }
        if series_has_any_marker(ser) {
            for (ci, value) in ser.values.iter().enumerate() {
                let Some(v) = value.filter(|n| n.is_finite()) else {
                    continue;
                };
                let (marker, marker_color, hollow, line) = series_point_marker(ser, ci);
                if matches!(marker, MarkerKind::None) {
                    continue;
                }
                let (x, y) = point_at(ci, v);
                paint_marker_styled(
                    canvas,
                    marker,
                    x,
                    y,
                    marker_color.unwrap_or(color),
                    hollow,
                    line,
                );
            }
        }
    }
    Ok(())
}

/// Close-enough area in bar coordinates (value along X, category along Y).
/// Reuses the existing band fill; residuals stay under review.
fn draw_areas_horizontal(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    origin: f64,
    reversed: bool,
    group_secondary: Option<bool>,
) -> Result<(), Error> {
    let _cats = chart.categories.len().max(1);
    let x_zero = x_of_dir(
        origin.clamp(axis_min, axis_max),
        axis_min,
        axis_max,
        plot,
        reversed,
    );
    for ser in &chart.series {
        if ser.plot_kind != PlotKind::StandardArea {
            continue;
        }
        if !group_secondary
            .map(|flag| ser.on_secondary == flag)
            .unwrap_or(true)
        {
            continue;
        }
        let fill = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        let stroke = ser.line_color.unwrap_or(fill);
        let paint = area_band_paint(ser, fill, plot);
        let mut run = Vec::new();
        for (ci, value) in ser.values.iter().enumerate() {
            match value {
                Some(v) if v.is_finite() => {
                    let y = category_center_y(plot, chart, ci);
                    let x = x_of_dir(
                        v.clamp(axis_min, axis_max),
                        axis_min,
                        axis_max,
                        plot,
                        reversed,
                    );
                    run.push((x, y));
                }
                None if chart.area_missing_as_zero => {
                    let y = category_center_y(plot, chart, ci);
                    run.push((x_zero, y));
                }
                _ => {
                    fill_horizontal_area_run(canvas, &run, x_zero, paint);
                    stroke_area_outline(canvas, &run, ser, stroke)?;
                    run.clear();
                }
            }
        }
        fill_horizontal_area_run(canvas, &run, x_zero, paint);
        stroke_area_outline(canvas, &run, ser, stroke)?;
    }
    Ok(())
}

fn fill_horizontal_area_run(
    canvas: &mut Canvas,
    run: &[(f64, f64)],
    x_zero: f64,
    paint: AreaBandPaint<'_>,
) {
    // fill_area_band_paint assumes a vertical value axis (same X, varying Y).
    // Bar+area is the opposite: value along X, category along Y.
    for pair in run.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if ![x0, y0, x1, y1, x_zero].iter().all(|v| v.is_finite()) {
            continue;
        }
        if (x0 - x_zero).abs() < 1e-12 && (x1 - x_zero).abs() < 1e-12 {
            continue;
        }
        let s0 = x0 - x_zero;
        let s1 = x1 - x_zero;
        if s0 * s1 < 0.0 {
            let t = s0 / (s0 - s1);
            let xc = x0 + t * (x1 - x0);
            let yc = y0 + t * (y1 - y0);
            fill_area_polygon(canvas, &[(x_zero, y0), (x0, y0), (xc, yc)], paint);
            fill_area_polygon(canvas, &[(xc, yc), (x1, y1), (x_zero, y1)], paint);
        } else {
            fill_area_polygon(
                canvas,
                &[(x_zero, y0), (x0, y0), (x1, y1), (x_zero, y1)],
                paint,
            );
        }
    }
}

pub(super) fn draw_clustered_bars(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    axis_origin: f64,
    reversed: bool,
    group_secondary: Option<bool>,
) {
    let group: Vec<&Series> = chart
        .series
        .iter()
        .filter(|ser| {
            ser.plot_kind == PlotKind::ClusteredBar
                && group_secondary
                    .map(|flag| ser.on_secondary == flag)
                    .unwrap_or(true)
        })
        .collect();
    if group.is_empty() {
        return;
    }
    let cats = chart.categories.len().max(1) as f64;
    let stacked = !matches!(chart.stacking, Stacking::Clustered);
    let n = if stacked {
        1.0
    } else {
        group.len().max(1) as f64
    };
    let overlap = if stacked { 0.0 } else { chart.overlap / 100.0 };
    let gap = chart.gap_width / 100.0;
    let slot = (plot.h + 1.0) / cats;
    let denom = n - (n - 1.0) * overlap + gap;
    if denom <= 0.0 || slot <= 0.0 {
        return;
    }
    let bar_h = slot / denom;
    let cluster = bar_h * (n - (n - 1.0) * overlap);
    let side = (slot - cluster) / 2.0;
    let log_base = if group_secondary == Some(true) {
        chart.axis_secondary.and_then(|s| s.log_base)
    } else {
        chart.axis.log_base
    };
    // Official PowerPoint 16 bar crossesAt grows from the value-scale
    // crossing, matching the category-axis line. Default autoZero is 0,
    // so existing Excel leftover bars are unchanged.
    let x_zero = x_map(
        axis_origin.clamp(axis_min, axis_max),
        axis_min,
        axis_max,
        plot,
        log_base,
        reversed,
    );
    if !matches!(chart.stacking, Stacking::Clustered) {
        draw_stacked_horizontal_bars(
            canvas, chart, plot, axis_min, axis_max, reversed, side, slot,
        );
        return;
    }
    let n_ser = group.len();
    for (ci, _) in chart.categories.iter().enumerate() {
        let origin = bar_cluster_origin(plot, chart, ci, side, cluster);
        for (si, ser) in group.iter().enumerate() {
            let Some(value) = ser.values[ci] else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            // 系列 0 在类目轴方向的槽起点：maxMin（第一类在上）时靠槽顶，minMax 时靠槽底。
            let place = if chart.cats_from_bottom {
                n_ser.saturating_sub(1).saturating_sub(si)
            } else {
                si
            };
            let y = origin + place as f64 * bar_h * (1.0 - overlap);
            let x_val = x_map(
                value.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                log_base,
                reversed,
            );
            let w = (x_zero - x_val).abs();
            if w < 0.2 || bar_h < 0.2 {
                continue;
            }
            let color = if chart.vary_points {
                chart.accents[ci % 6]
            } else {
                ser.color.unwrap_or(chart.accents[ser.slot % 6])
            };
            // fill_rect 是左闭右开。数值端包含对应刻度像素，零端不越过零轴：
            // 正条为 [zero, tick]，负条为 [tick, zero)。值 8 的右缘因此落在自己的
            // 8 刻度上，不再在刻度前空出 1px 白缝。不是把宽度盲目 +1。
            let x_zero_i = x_zero.round() as i32;
            let x_val_i = x_val.round() as i32;
            let (x0, x1) = if x_val_i >= x_zero_i {
                (x_zero_i, x_val_i + 1)
            } else {
                (x_val_i, x_zero_i)
            };
            let (y0f, y1f) = if chart.bar_midcat {
                (y.max(plot.y), (y + bar_h).min(plot.y + plot.h + 1.0))
            } else {
                (y, y + bar_h)
            };
            let y0 = round_half_even(y0f);
            let y1 = round_half_even(y1f);
            if y1 <= y0 {
                continue;
            }
            draw_bar_value(canvas, ser, ci, value, [x0, y0, x1, y1], color);
        }
    }
    for (si, ser) in group.iter().enumerate() {
        if ser.trendline.is_empty() && ser.err_bars.is_empty() {
            continue;
        }
        let mut samples = Vec::new();
        for (ci, value) in ser.values.iter().enumerate() {
            let Some(v) = value.filter(|n| n.is_finite()) else {
                continue;
            };
            let origin = bar_cluster_origin(plot, chart, ci, side, cluster);
            let place = if chart.cats_from_bottom {
                n_ser.saturating_sub(1).saturating_sub(si)
            } else {
                si
            };
            let y = origin + place as f64 * bar_h * (1.0 - overlap);
            samples.push((ci as f64 + 1.0, v, y + bar_h * 0.5));
        }
        let x_at = |v: f64| {
            x_of_dir(
                v.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                reversed,
            )
        };
        draw_official_like_trendline_err_bars_h(canvas, ser, &samples, x_at);
    }
}

/// OutsideEnd and InsideEnd on horizontal bars follow the same category/cluster
/// order as the marks. InsideEnd sits inward from the bar end with the same
/// 6pt (3pt gap + 3pt inset) pad as the locked outEnd path. A zero value
/// falls back to the locked non-negative OutsideEnd geometry (close-enough,
/// not a unique lock). Short or narrow bars that cannot hold the box stay
/// unsupported. Overflow off the canvas is still rejected rather than
/// silently clipped.
pub(super) fn draw_horizontal_value_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    reversed: bool,
) -> Result<(), Error> {
    let n = chart.series.len().max(1);
    let overlap = chart.overlap / 100.0;
    let slot = (plot.h + 1.0) / chart.categories.len().max(1) as f64;
    let bar_h = slot / (n as f64 - (n - 1) as f64 * overlap + chart.gap_width / 100.0);
    let cluster = bar_h * (n as f64 - (n - 1) as f64 * overlap);
    let side = (slot - cluster) / 2.0;
    let pad = canvas.dpi.pt_to_px_font(6.0);
    for (si, ser) in chart.series.iter().enumerate() {
        let Some(position) = ser.value_label else {
            continue;
        };
        if !matches!(
            position,
            ValueLabel::OutsideEnd
                | ValueLabel::InsideEnd
                | ValueLabel::InsideBase
                | ValueLabel::Center
        ) {
            continue;
        }
        let place = if chart.cats_from_bottom {
            n - 1 - si
        } else {
            si
        };
        for (ci, value) in ser.values.iter().enumerate() {
            if !label_point_is_shown(ser, ci) {
                continue;
            }
            let Some(value) = value else {
                continue;
            };
            let Some(text) = point_label_text(chart, ser, ci, *value, None) else {
                continue;
            };
            let key = ser
                .label_show_legend_key
                .then_some(series_label_color(chart, ser, ci));
            let end = x_of_dir(
                value.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                reversed,
            );
            let width = label_block_width(canvas, font, gdi, &text, px, key.is_some());
            let height = value_label_height(font, gdi, px);
            let zero = x_of_dir(
                0.0_f64.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                reversed,
            );
            let fallback_outside = position == ValueLabel::InsideEnd && *value == 0.0;
            if position == ValueLabel::InsideEnd
                && !fallback_outside
                && ((end - zero).abs() < width + 2.0 * pad || bar_h < height)
            {
                return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
            }
            let place_as = if fallback_outside {
                ValueLabel::OutsideEnd
            } else {
                position
            };
            let x = match place_as {
                ValueLabel::Center => (end + zero) / 2.0 - width / 2.0,
                ValueLabel::InsideBase => {
                    // Official inBase sits near the origin, inside the bar.
                    // Close-enough 6pt pad; do not skip short bars (that
                    // would skip the whole official-exportable chart).
                    if end >= zero {
                        zero + pad
                    } else {
                        zero - pad - width
                    }
                }
                ValueLabel::InsideEnd if *value >= 0.0 => end - pad - width,
                ValueLabel::OutsideEnd if *value < 0.0 => end - pad - width,
                _ => end + pad,
            };
            let top = bar_cluster_origin(plot, chart, ci, side, cluster)
                + place as f64 * bar_h * (1.0 - overlap)
                + (bar_h - height) / 2.0;
            if !x.is_finite()
                || !top.is_finite()
                || x < 0.0
                || top < 0.0
                || x + width > f64::from(canvas.w)
                || top + height > f64::from(canvas.h)
            {
                return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
            }
            draw_label_block(canvas, font, gdi, &text, x, top, px, key);
        }
    }
    Ok(())
}

pub(super) fn draw_cat_ticks_y(
    canvas: &mut Canvas,
    n: usize,
    y0: f64,
    y1: f64,
    axis_x: i32,
    from_bottom: bool,
) {
    let n = n.max(1);
    let slot = (y1 - y0) / n as f64;
    if slot <= 0.0 {
        return;
    }
    for i in 0..=n {
        let t = if from_bottom { n - i } else { i };
        let y = round_half_even(y0 + slot * t as f64);
        canvas.hline_i(
            axis_x - canvas.dpi.scale_px(CAT_MAJOR),
            axis_x + canvas.dpi.scale_px(CAT_MAJOR_IN),
            y,
            INK,
        );
    }
    for i in 0..n {
        let t = if from_bottom { n - 1 - i } else { i };
        let y = round_half_even(y0 + slot * (t as f64 + 0.5));
        canvas.hline_i(
            axis_x - canvas.dpi.scale_px(CAT_MINOR),
            axis_x + canvas.dpi.scale_px(CAT_MINOR_IN),
            y,
            INK,
        );
    }
}

/// Labels share the exact category slot / clustered-bar geometry with the marks.
/// This deliberately supports only plain General showVal: unsupported label
/// semantics are rejected during parsing, never reported as successful omission.

fn label_key_size(canvas: &Canvas) -> f64 {
    // Official showLegendKey swatches are about 7px at 96 dpi. Close-enough,
    // not a unique official size lock.
    canvas.dpi.scale_f(7.0).max(5.0)
}

fn label_key_gap(canvas: &Canvas) -> f64 {
    canvas.dpi.scale_f(3.0).max(2.0)
}

pub(super) fn series_label_color(chart: &ColumnChart, ser: &Series, index: usize) -> [u8; 3] {
    if matches!(chart.kind, PlotKind::Pie) {
        return chart
            .point_colors
            .get(index)
            .and_then(|color| *color)
            .unwrap_or(chart.accents[index % 6]);
    }
    ser.color.unwrap_or(chart.accents[ser.slot % 6])
}

pub(super) fn label_block_width(
    canvas: &Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    text: &str,
    px: f32,
    with_key: bool,
) -> f64 {
    let width = text_width(font, gdi, text, px);
    if with_key {
        width + label_key_size(canvas) + label_key_gap(canvas)
    } else {
        width
    }
}

pub(super) fn draw_label_block(
    canvas: &mut Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    text: &str,
    x: f64,
    top: f64,
    px: f32,
    key: Option<[u8; 3]>,
) {
    let mut tx = x;
    if let Some(color) = key {
        let sw = label_key_size(canvas);
        let h = value_label_height(font, gdi, px);
        let sy = top + (h - sw) * 0.5;
        canvas.fill_rect_cov(
            tx.round() as i32,
            sy.round() as i32,
            (tx + sw).round() as i32,
            (sy + sw).round() as i32,
            color,
            255,
        );
        tx += sw + label_key_gap(canvas);
    }
    draw_text(canvas, font, gdi, text, tx, top, px, INK);
}

pub(super) fn draw_value_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    secondary: Option<(f64, f64)>,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
) -> Result<(), Error> {
    let slot = (plot.w + 1.0) / chart.categories.len().max(1) as f64;
    let n = chart.series.len().max(1) as f64;
    let overlap = chart.overlap / 100.0;
    let width = slot / (n - (n - 1.0) * overlap + chart.gap_width / 100.0);
    let side = (slot - width * (n - (n - 1.0) * overlap)) / 2.0;
    // Public Excel label boxes have 3pt mark-to-box gap and 3pt text inset.
    // The marker's actual requested size, not a fixed pixel offset, is excluded.
    let pad = canvas.dpi.pt_to_px_font(6.0);
    for (si, ser) in chart.series.iter().enumerate() {
        let Some(position) = ser.value_label else {
            continue;
        };
        for (ci, value) in ser.values.iter().enumerate() {
            if !label_point_is_shown(ser, ci) {
                continue;
            }
            let Some(value) = value.filter(|n| n.is_finite()) else {
                continue;
            };
            let (amin, amax) = if ser.on_secondary {
                secondary.unwrap_or((axis_min, axis_max))
            } else {
                (axis_min, axis_max)
            };
            let percent_sum = if ser.label_show_percent {
                let sum: f64 = ser
                    .values
                    .iter()
                    .flatten()
                    .filter(|n| n.is_finite() && n.abs() > 0.0)
                    .map(|n| n.abs())
                    .sum();
                Some(sum)
            } else {
                None
            };
            let Some(text) = point_label_text(chart, ser, ci, value, percent_sum) else {
                continue;
            };
            let key = ser
                .label_show_legend_key
                .then_some(series_label_color(chart, ser, ci));
            let w = label_block_width(canvas, font, gdi, &text, px, key.is_some());
            let h = value_label_height(font, gdi, px);
            let y = y_of(value.clamp(amin, amax), amin, amax, plot);
            let zero = y_of(0.0_f64.clamp(amin, amax), amin, amax, plot);
            let bar_x = plot.x
                + slot * ci as f64
                + side
                + si as f64 * width * (1.0 - overlap)
                + width / 2.0;
            let (x, top) = match position {
                ValueLabel::InsideBase => {
                    // Official inBase sits near the origin, inside the mark.
                    // Close-enough 6pt pad; do not skip short marks.
                    let top = if value < 0.0 {
                        zero + pad
                    } else {
                        zero - h - pad
                    };
                    (bar_x - w / 2.0, top)
                }
                ValueLabel::Top => {
                    let x = plot.x + slot * (ci as f64 + 0.5);
                    let marker_r = match ser.marker {
                        MarkerKind::None => 0.0,
                        MarkerKind::Shaped { size, .. } => size / 2.0,
                    };
                    (x - w / 2.0, y - h - pad - marker_r)
                }
                ValueLabel::Bottom => {
                    let x = plot.x + slot * (ci as f64 + 0.5);
                    let marker_r = match ser.marker {
                        MarkerKind::None => 0.0,
                        MarkerKind::Shaped { size, .. } => size / 2.0,
                    };
                    (x - w / 2.0, y + pad + marker_r)
                }
                ValueLabel::Left => {
                    let x = plot.x + slot * (ci as f64 + 0.5)
                        - pad
                        - w
                        - match ser.marker {
                            MarkerKind::None => 0.0,
                            MarkerKind::Shaped { size, .. } => size / 2.0,
                        };
                    (x, y - h / 2.0)
                }
                ValueLabel::OutsideEnd | ValueLabel::InsideEnd => {
                    let x = plot.x
                        + slot * ci as f64
                        + side
                        + si as f64 * width * (1.0 - overlap)
                        + width / 2.0;
                    // Official inEnd for 0 falls back outside the axis using the
                    // locked non-negative OutsideEnd 6pt pad. Close-enough, not
                    // a unique official-probe lock.
                    let fallback_outside = position == ValueLabel::InsideEnd && value == 0.0;
                    let top = if position == ValueLabel::InsideEnd && !fallback_outside {
                        // Public inEnd box is 3pt from the mark end; its text
                        // has the same 3pt inset as the locked outEnd labels.
                        let zero = y_of(0.0_f64.clamp(amin, amax), amin, amax, plot);
                        // Short/narrow marks that cannot hold the box stay NI
                        // rather than auto-fit, clip, or stretch.
                        if (zero - y).abs() < h + 2.0 * pad || width < w + pad {
                            return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
                        }
                        if value < 0.0 {
                            y - h - pad
                        } else {
                            y + pad
                        }
                    } else if value < 0.0 {
                        y + pad
                    } else {
                        y - h - pad
                    };
                    (x - w / 2.0, top)
                }
                ValueLabel::Right => (
                    plot.x
                        + slot * (ci as f64 + 0.5)
                        + pad
                        + match ser.marker {
                            MarkerKind::None => 0.0,
                            MarkerKind::Shaped { size, .. } => size / 2.0,
                        },
                    y - h / 2.0,
                ),
                ValueLabel::PieOutEnd | ValueLabel::Center => {
                    if matches!(
                        ser.plot_kind,
                        PlotKind::ClusteredColumn | PlotKind::ClusteredBar
                    ) {
                        let x = bar_x;
                        let mid = (y + zero) / 2.0;
                        (x - w / 2.0, mid - h / 2.0)
                    } else {
                        let x = plot.x + slot * (ci as f64 + 0.5);
                        (x - w / 2.0, y - h / 2.0)
                    }
                }
            };
            if position == ValueLabel::InsideEnd
                && value != 0.0
                && (!x.is_finite()
                    || !top.is_finite()
                    || x < 0.0
                    || top < 0.0
                    || x + w > f64::from(canvas.w)
                    || top + h > f64::from(canvas.h))
            {
                return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
            }
            draw_label_block(canvas, font, gdi, &text, x, top, px, key);
        }
    }
    Ok(())
}

pub(super) fn column_bar_bounds(
    x0: f64,
    x1: f64,
    y_zero: i32,
    y_val: i32,
    value: f64,
    origin: f64,
    invert: bool,
) -> [i32; 4] {
    if value < 0.0 && invert {
        // A 1px sharp outline chooses the pixel center nearest each continuous
        // path edge (ties toward the positive side): floor(x) + 0.5. Both path
        // edges are inclusive; a fill's rounded half-open end minus 1 is not
        // an outline edge and can inset both sides of the same narrow column.
        [
            x0.floor() as i32,
            y_zero.min(y_val),
            x1.floor() as i32,
            y_zero.max(y_val),
        ]
    } else {
        let x0 = round_half_even(x0);
        let x1_open = round_half_even(x1);
        // Inclusive edge at the crossing belongs to the visually upper
        // bar; the lower bar starts on the next row. Using y_val vs y_zero
        // (not value vs origin) keeps this true when orientation=maxMin
        // flips the growth direction.
        let _ = origin;
        if y_val <= y_zero {
            [x0, y_val, x1_open, y_zero]
        } else {
            [x0, y_zero + 1, x1_open, y_val]
        }
    }
}

pub(super) fn draw_bars(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    step: f64,
    log_base: Option<f64>,
    axis_origin: f64,
    reversed: bool,
    group_secondary: Option<bool>,
) {
    let group: Vec<&Series> = chart
        .series
        .iter()
        .filter(|ser| {
            ser.plot_kind == PlotKind::ClusteredColumn
                && group_secondary
                    .map(|flag| ser.on_secondary == flag)
                    .unwrap_or(true)
        })
        .collect();
    if group.is_empty() {
        return;
    }
    let cats = chart.categories.len().max(1) as f64;
    let stacked = !matches!(chart.stacking, Stacking::Clustered);
    let n = if stacked {
        1.0
    } else {
        group.len().max(1) as f64
    };
    let overlap = if stacked { 0.0 } else { chart.overlap / 100.0 };
    let gap = chart.gap_width / 100.0;
    // 右端那一列算进槽宽。左缘仍是轴线右侧的第一列。
    let slot = (plot.w + 1.0) / cats;
    let denom = n - (n - 1.0) * overlap + gap;
    if denom <= 0.0 || slot <= 0.0 {
        return;
    }
    let bar_w = slot / denom;
    let cluster = bar_w * (n - (n - 1.0) * overlap);
    let side = (slot - cluster) / 2.0;
    // Use the same major-grid raster as the axis. Independent y_of(0).round()
    // lands one row below the 0-grid on mixed-sign half-pixel spans (e.g.
    // [-3, 5] at 106dpi), so the inverted "A" box missed the axis by 1px.
    let y_zero = crossing_axis_y_mode(
        plot,
        axis_min,
        axis_max,
        step,
        axis_origin.clamp(axis_min, axis_max),
        log_base,
        reversed,
    );
    if !matches!(chart.stacking, Stacking::Clustered) {
        draw_stacked_columns(
            canvas,
            chart,
            &group,
            plot,
            axis_min,
            axis_max,
            step,
            log_base,
            axis_origin,
            reversed,
            side,
            slot,
            y_zero,
        );
        return;
    }
    for (ci, _) in chart.categories.iter().enumerate() {
        let origin = column_cluster_origin(plot, chart, ci, slot, side, cluster);
        for (si, ser) in group.iter().enumerate() {
            let Some(value) = ser.values[ci] else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let x = origin + si as f64 * bar_w * (1.0 - overlap);
            let clipped = value.clamp(axis_min, axis_max);
            // Official F15-6 Chart.Export paints a 1px-tall sliver for a
            // positive value below the explicit log min (A=1 with min=10).
            // Close-enough, not a unique clip-offset lock.
            let below_log_min = log_base.is_some() && value > 0.0 && value < axis_min;
            let y_val = if below_log_min {
                y_zero.saturating_sub(1)
            } else if value < axis_origin && log_base.is_none() {
                crossing_axis_y_mode(plot, axis_min, axis_max, step, clipped, None, reversed)
            } else {
                y_map(clipped, axis_min, axis_max, plot, log_base, reversed).round() as i32
            };
            if bar_w < 0.2 || (!below_log_min && y_val == y_zero) {
                continue;
            }
            let color = if chart.vary_points {
                chart.accents[ci % 6]
            } else {
                ser.color.unwrap_or(chart.accents[ser.slot % 6])
            };
            let invert = ser
                .point_inversion
                .get(ci)
                .copied()
                .flatten()
                .unwrap_or(ser.invert_if_negative);
            let (x0, x1) = if chart.col_midcat {
                (x.max(plot.x), (x + bar_w).min(plot.x + plot.w + 1.0))
            } else {
                (x, x + bar_w)
            };
            let bounds = column_bar_bounds(x0, x1, y_zero, y_val, value, axis_origin, invert);
            // Inclusive outline edges may coincide for a visible 1px column;
            // coincident half-open fill edges are empty.
            if bounds[2] < bounds[0]
                || bounds[3] <= bounds[1]
                || (bounds[2] == bounds[0] && !(value < 0.0 && invert))
            {
                continue;
            }
            draw_bar_value(canvas, ser, ci, value, bounds, color);
        }
    }
    for (si, ser) in group.iter().enumerate() {
        if ser.trendline.is_empty() && ser.err_bars.is_empty() {
            continue;
        }
        let mut samples = Vec::new();
        for (ci, value) in ser.values.iter().enumerate() {
            let Some(v) = value.filter(|n| n.is_finite()) else {
                continue;
            };
            let origin = column_cluster_origin(plot, chart, ci, slot, side, cluster);
            let x = origin + si as f64 * bar_w * (1.0 - overlap);
            samples.push((ci as f64 + 1.0, v, x + bar_w * 0.5));
        }
        let y_at = |v: f64| {
            y_map(
                v.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                log_base,
                reversed,
            )
        };
        draw_official_like_trendline_err_bars(canvas, ser, &samples, y_at);
    }
}

pub(super) fn draw_stacked_columns(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    group: &[&Series],
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    step: f64,
    log_base: Option<f64>,
    axis_origin: f64,
    reversed: bool,
    side: f64,
    slot: f64,
    y_zero: i32,
) {
    let percent = matches!(chart.stacking, Stacking::PercentStacked);
    let bar_w = slot / (1.0 + chart.gap_width / 100.0);
    let _ = y_zero;
    for (ci, _) in chart.categories.iter().enumerate() {
        let x = plot.x + slot * ci as f64 + side;
        for (si, ser) in group.iter().enumerate() {
            let Some((base, end)) = stack_segment(group, ci, si, percent) else {
                continue;
            };
            if bar_w < 0.2 {
                continue;
            }
            let y_base = stacked_edge_y(
                plot,
                axis_min,
                axis_max,
                step,
                base,
                log_base,
                reversed,
                axis_origin,
            );
            let y_end = stacked_edge_y(
                plot,
                axis_min,
                axis_max,
                step,
                end,
                log_base,
                reversed,
                axis_origin,
            );
            if y_base == y_end {
                continue;
            }
            let color = if chart.vary_points {
                chart.accents[ci % 6]
            } else {
                ser.color.unwrap_or(chart.accents[ser.slot % 6])
            };
            let value = end - base;
            let bounds = column_bar_bounds(x, x + bar_w, y_base, y_end, value, axis_origin, false);
            if bounds[2] < bounds[0]
                || bounds[3] <= bounds[1]
                || (bounds[2] == bounds[0] && !(value < 0.0))
            {
                continue;
            }
            let raw = ser.values[ci].unwrap_or(value);
            draw_bar_value(canvas, ser, ci, raw, bounds, color);
        }
    }
    if chart.stacked_ser_lines {
        let (ser_w, ser_c) = decor_stroke(canvas, chart.ser_line_color, chart.ser_line_width, 1.0);
        draw_stacked_ser_lines_v(
            canvas,
            group,
            plot,
            axis_min,
            axis_max,
            step,
            log_base,
            axis_origin,
            reversed,
            side,
            slot,
            bar_w,
            percent,
            ser_w,
            ser_c,
        );
    }
}

pub(super) fn draw_stacked_horizontal_bars(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    reversed: bool,
    side: f64,
    slot: f64,
) {
    let percent = matches!(chart.stacking, Stacking::PercentStacked);
    let bar_h = slot / (1.0 + chart.gap_width / 100.0);
    let group: Vec<&Series> = chart.series.iter().collect();
    for (ci, _) in chart.categories.iter().enumerate() {
        let origin =
            category_slot_origin(plot, ci, chart.categories.len(), chart.cats_from_bottom) + side;
        for (si, ser) in group.iter().enumerate() {
            let Some((base, end)) = stack_segment(&group, ci, si, percent) else {
                continue;
            };
            if bar_h < 0.2 {
                continue;
            }
            let log_base = chart.axis.log_base;
            let x_base = x_map(
                base.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                log_base,
                reversed,
            );
            let x_end = x_map(
                end.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                log_base,
                reversed,
            );
            let w = (x_end - x_base).abs();
            if w < 0.2 {
                continue;
            }
            let color = if chart.vary_points {
                chart.accents[ci % 6]
            } else {
                ser.color.unwrap_or(chart.accents[ser.slot % 6])
            };
            let x_base_i = x_base.round() as i32;
            let x_end_i = x_end.round() as i32;
            let (x0, x1) = if x_end_i >= x_base_i {
                (x_base_i, x_end_i + 1)
            } else {
                (x_end_i, x_base_i)
            };
            let y0 = round_half_even(origin);
            let y1 = round_half_even(origin + bar_h);
            let raw = ser.values[ci].unwrap_or(end - base);
            draw_bar_value(canvas, ser, ci, raw, [x0, y0, x1, y1], color);
        }
    }
    if chart.stacked_ser_lines {
        let (ser_w, ser_c) = decor_stroke(canvas, chart.ser_line_color, chart.ser_line_width, 1.0);
        draw_stacked_ser_lines_h(
            canvas,
            &group,
            plot,
            axis_min,
            axis_max,
            chart.axis.log_base,
            reversed,
            side,
            slot,
            bar_h,
            percent,
            chart.categories.len(),
            chart.cats_from_bottom,
            ser_w,
            ser_c,
        );
    }
}

fn draw_stacked_ser_lines_v(
    canvas: &mut Canvas,
    group: &[&Series],
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    step: f64,
    log_base: Option<f64>,
    axis_origin: f64,
    reversed: bool,
    side: f64,
    slot: f64,
    bar_w: f64,
    percent: bool,
    width: f64,
    color: [u8; 3],
) {
    let n_cats = group.iter().map(|ser| ser.values.len()).max().unwrap_or(0);
    for si in 0..group.len() {
        let mut prev: Option<(f64, f64)> = None;
        for ci in 0..n_cats {
            let Some((_, end)) = stack_segment(group, ci, si, percent) else {
                prev = None;
                continue;
            };
            let x = plot.x + slot * ci as f64 + side + bar_w * 0.5;
            let y = stacked_edge_y(
                plot,
                axis_min,
                axis_max,
                step,
                end,
                log_base,
                reversed,
                axis_origin,
            ) as f64;
            if let Some((px, py)) = prev {
                canvas.stroke_segment(px, py, x, y, width, color);
            }
            prev = Some((x, y));
        }
    }
}

fn draw_stacked_ser_lines_h(
    canvas: &mut Canvas,
    group: &[&Series],
    plot: &Rect,
    axis_min: f64,
    axis_max: f64,
    log_base: Option<f64>,
    reversed: bool,
    side: f64,
    _slot: f64,
    bar_h: f64,
    percent: bool,
    n_cats: usize,
    cats_from_bottom: bool,
    width: f64,
    color: [u8; 3],
) {
    let n_cats = n_cats.max(group.iter().map(|ser| ser.values.len()).max().unwrap_or(0));
    for si in 0..group.len() {
        let mut prev: Option<(f64, f64)> = None;
        for ci in 0..n_cats {
            let Some((_, end)) = stack_segment(group, ci, si, percent) else {
                prev = None;
                continue;
            };
            let origin = category_slot_origin(plot, ci, n_cats, cats_from_bottom) + side;
            let y = origin + bar_h * 0.5;
            let x = x_map(
                end.clamp(axis_min, axis_max),
                axis_min,
                axis_max,
                plot,
                log_base,
                reversed,
            );
            if let Some((px, py)) = prev {
                canvas.stroke_segment(px, py, x, y, width, color);
            }
            prev = Some((x, y));
        }
    }
}

pub(super) fn axis_x_of(widest_tick: i32, dpi: RenderDpi) -> i32 {
    dpi.scale_px(LABEL_EDGE) + widest_tick + dpi.scale_px(TICK_GAP)
}

fn val_axis_on_far_side(chart: &ColumnChart) -> bool {
    chart.axis_secondary.is_none()
        && (chart.val_tick_lbl_high
            || matches!(chart.val_ax_crosses, axis::CatCrosses::Max)
            || chart.cat_reversed)
}

fn category_slot_index(chart: &ColumnChart, index: usize) -> usize {
    if chart.cat_reversed {
        chart
            .categories
            .len()
            .saturating_sub(1)
            .saturating_sub(index)
    } else {
        index
    }
}

fn category_center_x(plot: &Rect, chart: &ColumnChart, index: usize) -> f64 {
    let n = chart.categories.len().max(1);
    let slot_i = category_slot_index(chart, index);
    // Area midCat (standard/stacked/percentStacked) and slide column midCat
    // put first/last categories on the plot edges; labels must use the same
    // slots as the area/column geometry.
    if chart.col_midcat || chart.area_midcat {
        category_x_midcat(plot, slot_i, n as f64)
    } else {
        let slot = (plot.w + 1.0) / n as f64;
        plot.x + slot * (slot_i as f64 + 0.5)
    }
}

fn column_cluster_origin(
    plot: &Rect,
    chart: &ColumnChart,
    index: usize,
    slot: f64,
    side: f64,
    cluster: f64,
) -> f64 {
    let slot_i = category_slot_index(chart, index);
    if chart.col_midcat {
        category_x_midcat(plot, slot_i, chart.categories.len().max(1) as f64) - cluster / 2.0
    } else {
        plot.x + slot * slot_i as f64 + side
    }
}

fn cat_label_visible(chart: &ColumnChart, index: usize) -> bool {
    if chart.hide_cat_tick_labels || chart.cat_ax_deleted {
        return false;
    }
    match chart.tick_lbl_skip {
        Some(n) if n >= 2 => index.is_multiple_of(n as usize),
        _ => true,
    }
}

fn stroke_axis_ink(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    line: Option<&FrameLine>,
) {
    if let Some(line) = line {
        if let Some(name) = line.dash_preset.as_deref() {
            let width = canvas.dpi.emu_to_px_f(line.width_emu);
            if let (true, Some(pattern)) = (
                width.is_finite() && width > 0.0,
                stroke::DashPattern::from_preset_width(name, width),
            ) {
                if let Some(style) = stroke::Style::new(width, stroke::Cap::Round) {
                    let pts = [
                        (f64::from(x0), f64::from(y0)),
                        (f64::from(x1), f64::from(y1)),
                    ];
                    if stroke_run_pattern(canvas, &pts, style, Some(&pattern), line.color).is_ok() {
                        return;
                    }
                }
            }
        }
    }
    let color = axis_ink(line);
    if x0 == x1 {
        canvas.vline_i(x0, y0, y1, color);
    } else {
        canvas.hline_i(x0, x1, y0, color);
    }
}

pub(super) fn axis_ink(line: Option<&FrameLine>) -> [u8; 3] {
    line.map(|l| l.color).unwrap_or(INK)
}

pub(super) fn draw_tick_labels(
    canvas: &mut Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    plot: &Rect,
    axis_x: i32,
    ticks: &[f64],
    labels: &[String],
    axis_min: f64,
    axis_max: f64,
    chart: &ColumnChart,
    category_y: i32,
    log_base: Option<f64>,
    labels_above: bool,
    reversed: bool,
    draw_value: bool,
    cat_gdi: Option<&super::super::chart_gdi::Face>,
    cat_px: f32,
    cat_explicit: bool,
) {
    if draw_value {
        for (tick, label) in ticks.iter().zip(labels) {
            let y = y_map(*tick, axis_min, axis_max, plot, log_base, reversed);
            let w = text_width(font, gdi, label, px);
            let h = text_height(font, px);
            draw_text(
                canvas,
                font,
                gdi,
                label,
                f64::from(axis_x) - w - f64::from(canvas.dpi.scale_px(TICK_GAP)),
                y - h / 2.0,
                px,
                INK,
            );
        }
    }
    let categories = &chart.categories;
    let gap = canvas.dpi.scale_f(10.0);
    // 显式分类字号用同一行盒上移，缺省仍只用 fontdue 行高，避免改旧基线。
    let cat_h = if cat_explicit {
        tick_ink_height(font, cat_gdi, cat_px)
    } else {
        text_height(font, cat_px)
    };
    // tickLblPos=high 把分类标签放到绘图区顶侧。
    let baseline = if chart.cat_tick_lbl_high {
        plot.y - gap - cat_h
    } else if labels_above {
        f64::from(category_y) - gap - cat_h
    } else {
        f64::from(category_y) + gap
    };
    for (i, label) in categories.iter().enumerate() {
        if !cat_label_visible(chart, i) {
            continue;
        }
        let w = text_width(font, cat_gdi, label, cat_px);
        let x = category_center_x(plot, chart, i) - w / 2.0;
        draw_text(canvas, font, cat_gdi, label, x, baseline, cat_px, INK);
    }
}

pub(super) fn draw_right_tick_labels(
    canvas: &mut Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    plot: &Rect,
    axis_x: i32,
    ticks: &[f64],
    labels: &[String],
    axis_min: f64,
    axis_max: f64,
    log_base: Option<f64>,
    reversed: bool,
) {
    for (tick, label) in ticks.iter().zip(labels) {
        let y = y_map(*tick, axis_min, axis_max, plot, log_base, reversed);
        let h = text_height(font, px);
        draw_text(
            canvas,
            font,
            gdi,
            label,
            f64::from(axis_x) + f64::from(canvas.dpi.scale_px(TICK_GAP)),
            y - h / 2.0,
            px,
            INK,
        );
    }
}

fn legend_is_stock(chart: &ColumnChart) -> bool {
    matches!(chart.other.as_ref().map(|o| o.kind), Some(OtherKind::Stock))
}

fn legend_volume_stock(chart: &ColumnChart) -> bool {
    // Volume stock: clustered column (volume) plus line-kind price series.
    chart.hi_low_lines
        && chart
            .series
            .iter()
            .any(|s| matches!(s.plot_kind, PlotKind::ClusteredColumn))
        && chart
            .series
            .iter()
            .any(|s| matches!(s.plot_kind, PlotKind::StandardLine))
}

pub(super) fn draw_legend(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    plot_r: i32,
) -> Result<(), Error> {
    if chart.legend != Some(LegendPos::Right) {
        return Ok(());
    }
    let key_width = chart_legend_key_width(chart, canvas.dpi.scale_px(LEGEND_SWATCH), canvas.dpi);
    let filled_radar = legend_filled_radar(chart);
    let bubble = legend_is_bubble(chart);
    let marker_only = legend_marker_only(chart);
    let key_kind = legend_series_key_kind(chart);
    let key_gap =
        if matches!(key_kind, PlotKind::StandardLine | PlotKind::Scatter { .. }) && !filled_radar {
            legend_key_gap(key_kind, canvas.dpi)
        } else {
            canvas.filled_key_gap()
        };
    let pitch = canvas.dpi.scale_px(24);
    let named_trends = named_trendline_legend_names(chart);
    let n = (chart.series.len() + named_trends.len()) as i32;
    if n == 0 {
        return Ok(());
    }
    let block = pitch * (n - 1) + canvas.dpi.scale_px(LEGEND_SWATCH);
    let title_band = if chart.title.is_some() {
        canvas.dpi.scale_px(LEGEND_TITLE_BAND)
    } else {
        0
    };
    let mut y = (title_band + canvas.h as i32 - block) / 2;
    let x = plot_r + canvas.dpi.scale_px(LEGEND_PLOT_GAP);
    // Official Excel 16.0 keeps series-index order for maxMin bars (S1 above
    // S2) but flips the default right legend when catAx is minMax, so the
    // keys follow the visual stack (S2 above S1). Package legend/series XML
    // is otherwise identical.
    // Official stacked/percentStacked column, line, and area also reverse the
    // default right legend so keys follow the visual top-to-bottom stack
    // (S3 above S1). Clustered of those kinds keep series-index order.
    // Stacked bars stack left-to-right and keep series-index order.
    // Official F26-5 keeps series-index order (S1 above S2). The visual-stack
    // flips are same-type rules and are not applied to a mixed combo.
    let mixed_combo = chart.series.iter().any(|ser| ser.plot_kind != chart.kind);
    let legend_series = legend::series_paint_order(chart);
    for (index, ser) in legend_series {
        let color = ser.color.unwrap_or(chart.accents[ser.slot % 6]);
        // 股价的高低项无色样，HLC 的收盘项保留标记；成交量柱仍用填充色块。
        let stock_plain = legend_is_stock(chart)
            || (legend_volume_stock(chart) && matches!(ser.plot_kind, PlotKind::StandardLine));
        if stock_plain {
            if legend_is_stock(chart) && chart.series.len() == 3 && index == 2 {
                let swatch = canvas.dpi.scale_f(f64::from(LEGEND_SWATCH));
                paint_stock_close_marker(
                    canvas,
                    ser,
                    usize::MAX,
                    f64::from(x) - swatch,
                    f64::from(y) + swatch * 0.5,
                    &chart.accents,
                );
            }
            draw_text(
                canvas,
                font,
                gdi,
                &ser.name,
                f64::from(x),
                legend_filled_label_top(y, canvas.dpi.scale_px(LEGEND_SWATCH), gdi, font, px),
                px,
                chart.legend_spec.entry_text_color(index),
            );
            y += pitch;
            continue;
        }
        if marker_only && !bubble {
            // Marker-only scatter: the key is the series marker alone.
            let swatch = canvas.dpi.scale_px(LEGEND_SWATCH);
            let (marker, marker_color, hollow, line) = series_point_marker(ser, usize::MAX);
            paint_marker_styled(
                canvas,
                marker,
                f64::from(x) + f64::from(key_width) / 2.0,
                f64::from(y) + f64::from(swatch) / 2.0,
                marker_color.unwrap_or(color),
                hollow,
                line,
            );
        } else if bubble {
            // Official bubble legend key: a small filled circle.
            let swatch = canvas.dpi.scale_px(LEGEND_SWATCH);
            canvas.fill_circle(
                f64::from(x) + f64::from(key_width) / 2.0,
                f64::from(y) + f64::from(swatch) / 2.0,
                canvas.dpi.pt_to_px_font(2.6),
                color,
            );
        } else {
            draw_plot_key_styled(
                canvas,
                if filled_radar {
                    PlotKind::ClusteredColumn
                } else if mixed_combo {
                    ser.plot_kind
                } else {
                    key_kind
                },
                x,
                y,
                x + key_width,
                y + canvas.dpi.scale_px(LEGEND_SWATCH),
                color,
                ser.marker,
                if ser.line_visible {
                    stroke::Style::new(ser.line_width, ser.line_cap)
                } else {
                    None
                },
                ser.line_dash.as_deref(),
            )?;
        }
        draw_text(
            canvas,
            font,
            gdi,
            &ser.name,
            f64::from(x + key_width + key_gap),
            legend_filled_label_top(y, canvas.dpi.scale_px(LEGEND_SWATCH), gdi, font, px),
            px,
            chart.legend_spec.entry_text_color(index),
        );
        y += pitch;
    }
    // Package-resident c:name only. Locale captions such as Linear (S1)
    // are not invented. Official PowerPoint 16 places these after the
    // series entries.
    for name in &named_trends {
        let mid_y = y + canvas.dpi.scale_px(LEGEND_SWATCH) / 2;
        canvas.stroke_segment(
            f64::from(x),
            f64::from(mid_y),
            f64::from(x + key_width),
            f64::from(mid_y),
            1.0,
            INK,
        );
        draw_text(
            canvas,
            font,
            gdi,
            name,
            f64::from(x + key_width + key_gap),
            legend_filled_label_top(y, canvas.dpi.scale_px(LEGEND_SWATCH), gdi, font, px),
            px,
            INK,
        );
        y += pitch;
    }
    Ok(())
}

fn named_trendline_legend_names(chart: &ColumnChart) -> Vec<String> {
    let mut names = Vec::new();
    for ser in &chart.series {
        for trend in &ser.trendline {
            if let Some(name) = trend.name.as_deref().map(str::trim) {
                if !name.is_empty() {
                    names.push(name.to_string());
                }
            }
        }
    }
    names
}

/// 短名字维持测过的 60 像素。长名字把绘图区右缘向左推，避免字被画布切掉。
pub(super) fn legend_right_inset(
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    dpi: RenderDpi,
) -> i32 {
    if chart.legend != Some(LegendPos::Right) {
        return dpi.scale_px(INSET_RIGHT);
    }
    // Excel 和幻灯片都按 GDI+ 默认排版宽度把绘图区向左推。
    // 字形前进宽度更窄，类目槽会被撑开，右边的柱跟着偏出去。
    let from_layout = gdi.is_some();
    let named_trends = named_trendline_legend_names(chart);
    let widest = chart
        .series
        .iter()
        .map(|ser| ser.name.as_str())
        .chain(named_trends.iter().map(String::as_str))
        .map(|name| match gdi {
            Some(face) => face.layout_width(name),
            None => text_width(font, None, name, px),
        })
        .fold(0.0, f64::max);
    // 默认排版宽度已经含防裁切的边，再向上取整会把绘图区多让出 1 像素。
    let name_px = if from_layout {
        widest as i32
    } else {
        widest.ceil() as i32
    };
    let square = dpi.scale_px(LEGEND_SWATCH);
    let key_width = chart_legend_key_width(chart, square, dpi);
    // Reservation keeps the 96-dpi-scaled filled-key gap so the plot edge
    // (and therefore the swatch) does not shift at 106 dpi. Drawn text uses
    // the tighter t200u `legend_key_gap` and sits closer to the swatch.
    let key_kind = legend_series_key_kind(chart);
    let reserved_gap = if matches!(key_kind, PlotKind::StandardLine | PlotKind::Scatter { .. })
        && !legend_filled_radar(chart)
    {
        legend_key_gap(key_kind, dpi)
    } else {
        legend_filled_key_reserve_gap(dpi)
    };
    let need = dpi.scale_px(LEGEND_PLOT_GAP)
        + key_width
        + reserved_gap
        + name_px
        + dpi.scale_px(LEGEND_PAD);
    let reference = gdi
        .map(|f| f.layout_width("S1"))
        .unwrap_or_else(|| text_width(font, None, "S1", px));
    let short_reduction = (reference - widest).max(0.0) as i32;
    need.max(dpi.scale_px(INSET_RIGHT) + key_width - square - short_reduction)
}

#[cfg(test)]
pub(super) fn axis_range(series: &[Series]) -> (f64, f64, f64) {
    let s = axis::scale(series, axis::Spec::default(), 10).unwrap();
    (s.min, s.max, s.major)
}

pub(super) fn tick_values(min: f64, max: f64, step: f64) -> Vec<f64> {
    if step <= 0.0 {
        return vec![min, max];
    }
    let mut out = Vec::new();
    let mut v = min;
    let guard = ((max - min) / step).ceil() as i32 + 2;
    for _ in 0..guard.max(0) {
        if v > max + step * 0.01 {
            break;
        }
        // Decimal stepping can leave a tiny nonzero residue at 0. Rendering
        // that as scientific notation creates an enormous, spurious label
        // gutter (e.g. -0.3..0.5 by 0.1). This is scale-relative, so genuine
        // small axes still retain their scientific labels.
        out.push(if v.abs() <= step.abs() * 1e-10 {
            0.0
        } else {
            v
        });
        v += step;
    }
    if out.is_empty() {
        out.push(min);
    }
    out
}

pub(super) fn y_of(value: f64, axis_min: f64, axis_max: f64, plot: &Rect) -> f64 {
    y_map(value, axis_min, axis_max, plot, None, false)
}

pub(super) fn y_map(
    value: f64,
    axis_min: f64,
    axis_max: f64,
    plot: &Rect,
    log_base: Option<f64>,
    reversed: bool,
) -> f64 {
    let mut t = if let Some(base) = log_base {
        let lo = axis_min.log(base);
        let hi = axis_max.log(base);
        let v = value.max(axis_min).log(base);
        (v - lo) / (hi - lo).max(1e-12)
    } else {
        let span = (axis_max - axis_min).max(1e-12);
        (value - axis_min) / span
    };
    if reversed {
        t = 1.0 - t;
    }
    plot.y + plot.h - t * plot.h
}

pub(super) fn tick_values_log(min: f64, max: f64, base: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut v = min;
    for _ in 0..64 {
        if v > max * (1.0 + 1e-9) {
            break;
        }
        out.push(v);
        v *= base;
        if !v.is_finite() {
            break;
        }
    }
    if out.is_empty() {
        out.push(min);
    }
    out
}

#[cfg(test)]
pub(super) fn fmt_tick(value: f64) -> String {
    fmt_tick_with(value, axis::TickFormat::General)
}

pub(super) fn fmt_tick_with(value: f64, format: axis::TickFormat) -> String {
    if !value.is_finite() {
        return String::new();
    }
    match format {
        axis::TickFormat::General => fmt_tick_general(value),
        axis::TickFormat::Integer => fmt_fixed_int(value, false),
        axis::TickFormat::Fixed2 => fmt_fixed(value, 2, false),
        axis::TickFormat::Fixed3 => fmt_fixed(value, 3, false),
        axis::TickFormat::Percent => fmt_fixed_int(value * 100.0, true),
        axis::TickFormat::PercentFixed2 => fmt_fixed(value * 100.0, 2, true),
        axis::TickFormat::Thousands => fmt_thousands(value),
        axis::TickFormat::Scientific2 => fmt_scientific2(value),
    }
}

pub(super) fn fmt_tick_general(value: f64) -> String {
    let abs = value.abs();
    if abs != 0.0 && !(0.0001..10_000_000.0).contains(&abs) {
        return format!("{value:.2e}");
    }
    if (value - value.round()).abs() < 1e-8 * abs.max(1.0) {
        return format!("{}", value.round() as i64);
    }
    let mut text = format!("{value:.4}");
    while text.contains('.') && (text.ends_with('0') || text.ends_with('.')) {
        text.pop();
    }
    text
}

pub(super) fn fmt_fixed_int(value: f64, percent: bool) -> String {
    let n = value.round();
    let n = if n == 0.0 { 0_i64 } else { n as i64 };
    if percent {
        format!("{n}%")
    } else {
        format!("{n}")
    }
}

pub(super) fn fmt_fixed(value: f64, places: u32, percent: bool) -> String {
    let factor = 10f64.powi(places as i32);
    let mut n = (value * factor).round();
    if n == 0.0 {
        n = 0.0;
    }
    let sign = if n < 0.0 { "-" } else { "" };
    let abs = n.abs() as u64;
    let div = 10u64.pow(places);
    let whole = abs / div;
    let frac = abs % div;
    let width = places as usize;
    let body = format!("{sign}{whole}.{frac:0width$}");
    if percent {
        format!("{body}%")
    } else {
        body
    }
}

pub(super) fn fmt_thousands(value: f64) -> String {
    let n = value.round();
    let n = if n == 0.0 { 0_i64 } else { n as i64 };
    let sign = if n < 0 { "-" } else { "" };
    let digits = n.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    format!("{sign}{grouped}")
}

pub(super) fn fmt_scientific2(value: f64) -> String {
    if value == 0.0 {
        return "0.00E+00".to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let abs = value.abs();
    let mut exp = abs.log10().floor() as i32;
    let mant = abs / 10f64.powi(exp);
    let mut scaled = (mant * 100.0).round();
    if scaled >= 1000.0 {
        scaled = 100.0;
        exp += 1;
    }
    if scaled == 0.0 {
        return format!("{sign}0.00E+00");
    }
    let whole = (scaled as u64) / 100;
    let frac = (scaled as u64) % 100;
    format!("{sign}{whole}.{frac:02}E{exp:+03}")
}

pub(super) fn legend_pos(chart: &Element) -> Option<LegendPos> {
    let legend = chart.child_by_local("legend")?;
    if flag(legend, "delete").unwrap_or(false) {
        return None;
    }
    let pos = legend
        .child_by_local("legendPos")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("r");
    Some(match pos {
        "l" => LegendPos::Left,
        "t" => LegendPos::Top,
        "b" => LegendPos::Bottom,
        "tr" => LegendPos::TopRight,
        _ => LegendPos::Right,
    })
}
