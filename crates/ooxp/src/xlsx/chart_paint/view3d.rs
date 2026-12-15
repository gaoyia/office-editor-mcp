//! 共用的三维图表出图。柱、条、折线、面积和曲面共用相机与深度缓冲；
//! 饼图使用独立的水平圆盘视图。

use fontdue::Font;

use crate::error::Error;

use super::*;

mod camera;
mod raster;
mod ticks;
use camera::{Camera, Mesh, Point};
#[cfg(test)]
mod tests;

const AXIS_INK: [u8; 3] = [0, 0, 0];
const SURFACE_GRID_INK: [u8; 3] = [137, 137, 137];
const LABEL_RGB: [u8; 3] = [0, 0, 0];

pub(super) fn paint_3d(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    host: ChartHost,
) -> Result<(), Error> {
    let kind = chart
        .chart3d
        .ok_or_else(|| Error::with_path(crate::error::ErrorKind::ChartImageUnsupported, "id"))?;
    let view = chart
        .view3d
        .as_ref()
        .ok_or_else(|| Error::with_path(crate::error::ErrorKind::ChartImageUnsupported, "id"))?;

    let legend_layout = legend::Layout::new(canvas, chart, font)?;
    let label_px = canvas.dpi.pt_to_px_font(LABEL_PT) as f32;
    let gdi = super::super::chart_gdi::Face::open(label_px, false);
    let column_ticks = chart.axis_secondary.is_none()
        && matches!(
            kind,
            Chart3DKind::ColumnClustered
                | Chart3DKind::ColumnStacked
                | Chart3DKind::ColumnPercent
                | Chart3DKind::Column
        );
    let cat_tick = if column_ticks {
        open_explicit_tick(canvas.dpi, chart.cat_label_pt)
    } else {
        None
    };
    let val_tick = if column_ticks {
        open_explicit_tick(canvas.dpi, chart.val_label_pt)
    } else {
        None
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
    let em = if val_tick.is_some() {
        text_height(font, val_px).max(val_gdi.map_or(0.0, |face| face.em_box()))
    } else {
        text_height(font, label_px).max(gdi.as_ref().map_or(0.0, |f| f.em_box()))
    };
    let budget = axis::interval_budget_dpi(canvas.h, em, canvas.dpi);
    let scale = chart_scale_3d(chart, kind, budget)?;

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
    let surface_legend = if matches!(kind, Chart3DKind::Surface) {
        SurfaceLegend::new(canvas, chart, font, gdi.as_ref(), label_px, &scale)
    } else {
        None
    };
    let pie_legend_x = (matches!(kind, Chart3DKind::Pie)
        && chart.legend_spec.default_right_geometry())
    .then(|| {
        let names = pie_legend_items(chart).into_iter().map(|(name, _)| name);
        right_legend_x(canvas, font, gdi.as_ref(), label_px, names)
    });
    let mut plot_x = canvas.dpi.scale_px(12);
    let inset_right = if matches!(kind, Chart3DKind::Pie) {
        pie_legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi)
    } else {
        legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi)
    };
    let mut plot_r = canvas.w as i32 - inset_right;
    // 笛卡尔相机的绘图区会预留分类标签，基础画布只扣外框内边距。
    let bottom_inset = if matches!(kind, Chart3DKind::Pie) {
        INSET_BOTTOM
    } else {
        INSET_TOP
    };
    let mut plot_b = canvas.h as i32 - canvas.plot_trailing(bottom_inset);
    if !chart.legend_spec.legacy {
        let reserve = legend_layout.reserve();
        plot_x += reserve[0];
        plot_y += reserve[1];
        plot_r = canvas.w as i32 - 1 - canvas.plot_leading(INSET_TOP) - reserve[2];
        plot_b -= reserve[3];
    }
    if let Some(legend) = &surface_legend {
        plot_r = plot_r.min((legend.x - canvas.dpi.scale_px(8)).max(plot_x + 16));
    }
    if plot_r - plot_x < 16 || plot_b - plot_y < 16 {
        return Ok(());
    }
    let viewport = Rect {
        x: f64::from(plot_x),
        y: f64::from(plot_y),
        w: f64::from(plot_r - plot_x),
        h: f64::from(plot_b - plot_y),
    };

    match kind {
        Chart3DKind::Pie => draw_pie_3d(
            canvas,
            chart,
            view,
            &viewport,
            &scale,
            font,
            gdi.as_ref(),
            label_px,
        )?,
        Chart3DKind::Surface => draw_cartesian_3d(
            canvas,
            chart,
            view,
            kind,
            &viewport,
            &scale,
            font,
            gdi.as_ref(),
            label_px,
            cat_gdi,
            cat_px,
            val_gdi,
            val_px,
        )?,
        _ => draw_cartesian_3d(
            canvas,
            chart,
            view,
            kind,
            &viewport,
            &scale,
            font,
            gdi.as_ref(),
            label_px,
            cat_gdi,
            cat_px,
            val_gdi,
            val_px,
        )?,
    }

    if !title_lines.is_empty() {
        let face = title_face.as_ref().or(gdi.as_ref());
        draw_chart_title(canvas, font, face, &title_lines, title_px, title_top);
    }
    if let Some(legend) = surface_legend {
        legend.draw(canvas, font, gdi.as_ref(), label_px);
    } else if matches!(kind, Chart3DKind::Pie) {
        if let Some(x) = pie_legend_x {
            draw_pie_legend_at(canvas, chart, font, gdi.as_ref(), label_px, x);
        } else {
            draw_pie_legend(canvas, chart, font, gdi.as_ref(), label_px, plot_r);
        }
    } else if !matches!(kind, Chart3DKind::Surface) && chart.legend.is_some() {
        draw_legend(canvas, chart, font, gdi.as_ref(), label_px, plot_r)?;
    }
    Ok(())
}

fn chart_scale_3d(
    chart: &ColumnChart,
    kind: Chart3DKind,
    budget: i32,
) -> Result<axis::Scale, Error> {
    let mut spec = chart.axis;
    if matches!(chart.stacking, Stacking::Stacked) {
        let extents = if matches!(kind, Chart3DKind::AreaStacked | Chart3DKind::Area) {
            cumulative_extent_values(&chart.series)
        } else {
            stacked_extent_values(&chart.series)
        };
        if spec.min.is_none() && extents.iter().flatten().all(|v| *v >= 0.0) {
            spec.min = Some(0.0);
        }
        return axis::scale_values_3d(extents.into_iter(), spec, budget);
    }
    if matches!(chart.stacking, Stacking::PercentStacked)
        && spec.min == Some(0.0)
        && spec.max == Some(1.0)
    {
        spec.major.get_or_insert(0.2);
    }
    let values = chart.series.iter().flat_map(|s| s.values.iter().copied());
    axis::scale_values_3d(values, spec, budget)
}

fn draw_cartesian_3d(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    view: &View3D,
    kind: Chart3DKind,
    viewport: &Rect,
    scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    cat_gdi: Option<&super::super::chart_gdi::Face>,
    cat_px: f32,
    val_gdi: Option<&super::super::chart_gdi::Face>,
    val_px: f32,
) -> Result<(), Error> {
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
    let plot = cartesian_viewport(
        viewport, chart, kind, scale, font, gdi, label_px, cat_gdi, cat_px, val_gdi, val_px,
    );
    let model = Model::new(view, chart.gap_width, kind, &plot, n_cat, n_ser);
    let y_world_h = model.size[1];
    let camera = Camera::fit(view, model.size, &plot);
    let map_y = |v: f64| map_value(scale, v, y_world_h);
    let mut mesh = Mesh::new(&camera, &plot, canvas);
    let edges = draw_cartesian_frame(canvas, &camera, &model, chart, scale);
    ticks::draw(canvas, &camera, &model, &edges, chart, scale);

    match kind {
        Chart3DKind::ColumnClustered
        | Chart3DKind::ColumnStacked
        | Chart3DKind::ColumnPercent
        | Chart3DKind::Column
        | Chart3DKind::BarClustered
        | Chart3DKind::BarStacked
        | Chart3DKind::BarPercent => draw_boxes(chart, &mut mesh, &model, scale),
        Chart3DKind::Line => draw_line_ribbons(chart, &mut mesh, &model, map_y),
        Chart3DKind::Area | Chart3DKind::AreaStacked | Chart3DKind::AreaPercent => {
            draw_area_prisms(chart, &mut mesh, &model, map_y, scale.crossing())
        }
        Chart3DKind::Surface => draw_surface_mesh(chart, &mut mesh, &model, map_y, scale),
        Chart3DKind::Pie => unreachable!("三维饼图使用独立入口"),
    }

    mesh.resolve(canvas);
    draw_cartesian_labels(
        canvas, chart, &camera, &model, &edges, scale, font, gdi, label_px, cat_gdi, cat_px,
        val_gdi, val_px,
    );
    draw_3d_value_labels(canvas, chart, &camera, &model, map_y, font, gdi, label_px);
    Ok(())
}

pub(super) fn shade(rgb: [u8; 3], k: f64) -> [u8; 3] {
    let t = |c: u8| -> u8 {
        let v = f64::from(c) * k;
        v.round().clamp(0.0, 255.0) as u8
    };
    [t(rgb[0]), t(rgb[1]), t(rgb[2])]
}

fn series_color(chart: &ColumnChart, si: usize) -> [u8; 3] {
    chart
        .series
        .get(si)
        .and_then(|s| s.color)
        .unwrap_or(chart.accents[si % 6])
}

struct Model {
    size: Point,
    kind: Chart3DKind,
    categories: usize,
    series: usize,
    band: f64,
    depth_slots: usize,
    depth_gap: f64,
}

impl Model {
    fn new(
        view: &View3D,
        gap_width: f64,
        kind: Chart3DKind,
        rect: &Rect,
        categories: usize,
        series: usize,
    ) -> Self {
        let w = rect.w;
        let h = view
            .h_percent
            .map_or(rect.h, |p| w * p.clamp(5.0, 500.0) / 100.0);
        if matches!(kind, Chart3DKind::Surface) {
            // 曲面网格铺满 X/Z；深度按 depthPercent 相对宽度伸缩。
            let d = (w * (view.depth_percent.clamp(20.0, 2000.0) / 100.0)).max(1.0);
            return Self {
                size: [w, h, d],
                kind,
                categories,
                series,
                band: w / categories.max(1) as f64,
                depth_slots: series.max(1),
                depth_gap: 0.0,
            };
        }
        let grouped = matches!(
            kind,
            Chart3DKind::ColumnClustered | Chart3DKind::BarClustered
        );
        let depth_slots = if matches!(
            kind,
            Chart3DKind::Column | Chart3DKind::Line | Chart3DKind::Area
        ) {
            series
        } else {
            1
        };
        let category_pitch = if Self::is_bar(kind) { h } else { w } / categories as f64;
        let bands = if grouped { series } else { 1 };
        let gap_width = if gap_width.is_finite() {
            gap_width.clamp(0.0, 500.0)
        } else {
            150.0
        };
        let band = category_pitch / (bands as f64 + gap_width / 100.0);
        let depth_gap = view.gap_depth / 100.0;
        let d = band
            * (1.0 + depth_gap)
            * depth_slots as f64
            * (view.depth_percent.clamp(20.0, 2000.0) / 100.0);
        Self {
            size: [w, h, d],
            kind,
            categories,
            series,
            band,
            depth_slots,
            depth_gap,
        }
    }

    fn is_bar(kind: Chart3DKind) -> bool {
        matches!(
            kind,
            Chart3DKind::BarClustered | Chart3DKind::BarStacked | Chart3DKind::BarPercent
        )
    }

    fn grouped(&self) -> bool {
        matches!(
            self.kind,
            Chart3DKind::ColumnClustered | Chart3DKind::BarClustered
        )
    }

    fn band_at(&self, series: usize, center: f64, reverse: bool) -> (f64, f64) {
        let bands = if self.grouped() { self.series } else { 1 };
        let index = if !self.grouped() {
            0
        } else if reverse {
            self.series - 1 - series
        } else {
            series
        };
        let a = center + (index as f64 - bands as f64 * 0.5) * self.band;
        let limit = self.size[usize::from(Self::is_bar(self.kind))];
        (a.max(0.0), (a + self.band).min(limit))
    }

    fn depth_at(&self, series: usize) -> (f64, f64) {
        let pitch = self.size[2] / self.depth_slots as f64;
        let index = if self.depth_slots == 1 { 0 } else { series };
        let half = pitch / (1.0 + self.depth_gap) * 0.5;
        let mid = (index as f64 + 0.5) * pitch;
        (mid - half, mid + half)
    }

    fn category(&self, chart: &ColumnChart, index: usize) -> f64 {
        let bar = Self::is_bar(self.kind);
        let reverse = if bar {
            !chart.cats_from_bottom
        } else {
            chart.cat_reversed
        };
        let i = if reverse {
            self.categories - 1 - index
        } else {
            index
        };
        cat_x(
            i,
            self.categories,
            self.size[usize::from(bar)],
            self.categories_at_ends(chart),
        )
    }

    fn categories_at_ends(&self, chart: &ColumnChart) -> bool {
        if Self::is_bar(self.kind) {
            chart.bar_midcat
        } else {
            self.kind == Chart3DKind::Surface || chart.area_midcat || chart.col_midcat
        }
    }

    fn series_axis(&self, chart: &ColumnChart) -> Option<SeriesAxis> {
        matches!(
            self.kind,
            Chart3DKind::Column | Chart3DKind::Line | Chart3DKind::Area | Chart3DKind::Surface
        )
        .then_some(chart.series_axis)
        .flatten()
    }

    fn series_position(&self, index: usize) -> f64 {
        if self.kind == Chart3DKind::Surface {
            cat_x(index, self.series, self.size[2], true)
        } else {
            let (a, b) = self.depth_at(index);
            a.midpoint(b)
        }
    }
}

fn map_value(scale: &axis::Scale, value: f64, extent: f64) -> f64 {
    let v = (value.clamp(scale.min, scale.max) - scale.min) / (scale.max - scale.min);
    if scale.reversed {
        (1.0 - v) * extent
    } else {
        v * extent
    }
}

fn cartesian_viewport(
    viewport: &Rect,
    chart: &ColumnChart,
    kind: Chart3DKind,
    scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    cat_gdi: Option<&super::super::chart_gdi::Face>,
    cat_px: f32,
    val_gdi: Option<&super::super::chart_gdi::Face>,
    val_px: f32,
) -> Rect {
    let (left, top, right, bottom) = if Model::is_bar(kind) {
        // 三维条形不读轴字号，预留仍按 10 磅。
        let em = f64::from(label_px);
        let width = |text: &str| text_width(font, gdi, text, label_px);
        let cats = chart
            .categories
            .iter()
            .map(|name| width(name))
            .fold(0.0, f64::max);
        let ticks = tick_values(scale.min, scale.max, scale.major)
            .iter()
            .map(|&v| width(&fmt_tick_with(v, scale.tick_format)))
            .fold(0.0, f64::max);
        (
            cats.max(ticks * 0.5) + em,
            em * 1.6,
            ticks * 0.5 + em,
            em * 0.6,
        )
    } else {
        let legacy_em = f64::from(label_px);
        let val_em = f64::from(val_px);
        let cat_em = f64::from(cat_px);
        let cat_width = |text: &str| text_width(font, cat_gdi, text, cat_px);
        let val_width = |text: &str| text_width(font, val_gdi, text, val_px);
        let cats = chart
            .categories
            .iter()
            .map(|name| cat_width(name))
            .fold(0.0, f64::max);
        let ticks = tick_values(scale.min, scale.max, scale.major)
            .iter()
            .map(|&v| val_width(&fmt_tick_with(v, scale.tick_format)))
            .fold(0.0, f64::max);
        // 系列名仍用缺省字号，不把分类轴字号套到深度轴。
        let depth_width = if matches!(
            kind,
            Chart3DKind::Column | Chart3DKind::Line | Chart3DKind::Area | Chart3DKind::Surface
        ) && chart.series_axis.is_some_and(|axis| !axis.hide_labels)
        {
            chart
                .series
                .iter()
                .map(|s| text_width(font, gdi, &s.name, label_px))
                .fold(0.0, f64::max)
        } else {
            0.0
        };
        (
            ticks.max(cats * 0.5) + val_em,
            val_em * 0.5,
            depth_width.max(cats * 0.5) + legacy_em,
            cat_em * 1.55,
        )
    };
    // 极小画布也应保留绘图区；文字预留最多占各边的四分之一。
    let left = left.min(viewport.w * 0.25);
    let right = right.min(viewport.w * 0.25);
    let top = top.min(viewport.h * 0.25);
    let bottom = bottom.min(viewport.h * 0.25);
    Rect {
        x: viewport.x + left,
        y: viewport.y + top,
        w: viewport.w - left - right,
        h: viewport.h - top - bottom,
    }
}

struct PlotEdges {
    side_x: f64,
    front_z: f64,
    back_z: f64,
    value_y: f64,
}

impl PlotEdges {
    fn series_point(&self, width: f64, z: f64) -> Point {
        [width - self.side_x, self.value_y, z]
    }
}

fn draw_cartesian_frame(
    canvas: &mut Canvas,
    camera: &Camera,
    model: &Model,
    chart: &ColumnChart,
    scale: &axis::Scale,
) -> PlotEdges {
    let [w, h, d] = model.size;
    let side_x = camera.far_side(0, w);
    let back_z = camera.far_side(2, d);
    let front_z = d - back_z;
    let floor_y = camera.far_side(1, h);
    let bar = Model::is_bar(model.kind);
    let value_y = if bar && !chart.cats_from_bottom {
        h
    } else {
        floor_y
    };
    let p = |x, y, z| camera.project([x, y, z]);
    let value_ink = chart
        .val_axis_line
        .as_ref()
        .map_or(AXIS_INK, |line| line.color);
    let category_ink = chart
        .cat_axis_line
        .as_ref()
        .map_or(AXIS_INK, |line| line.color);
    let stroke_width = canvas.dpi.scale_f(1.0);
    let mut edge = |a: (f64, f64), b: (f64, f64), rgb| {
        canvas.stroke_segment(a.0, a.1, b.0, b.1, stroke_width, rgb);
    };
    let edges = PlotEdges {
        side_x,
        back_z,
        front_z,
        value_y,
    };
    // 墙面由网格线勾出；不在背墙转角补一条竖线，也不把三面都封起来。
    if bar {
        let x = map_value(scale, scale.crossing(), w);
        edge(p(x, 0.0, front_z), p(x, h, front_z), category_ink);
        edge(p(x, value_y, front_z), p(x, value_y, back_z), AXIS_INK);
        edge(p(0.0, value_y, back_z), p(w, value_y, back_z), value_ink);
    } else {
        let y = map_value(scale, scale.crossing(), h);
        edge(p(side_x, 0.0, front_z), p(side_x, h, front_z), value_ink);
        edge(p(0.0, y, front_z), p(w, y, front_z), category_ink);
        if model.series_axis(chart).is_some() {
            edge(
                camera.project(edges.series_point(w, front_z)),
                camera.project(edges.series_point(w, back_z)),
                AXIS_INK,
            );
        } else {
            edge(
                p(w - side_x, y, front_z),
                p(w - side_x, y, back_z),
                AXIS_INK,
            );
        }
    }
    if chart.grid {
        let default_grid = if model.kind == Chart3DKind::Surface {
            SURFACE_GRID_INK
        } else {
            AXIS_INK
        };
        let grid_ink = chart
            .val_grid_line
            .as_ref()
            .map_or(default_grid, |line| line.color);
        for value in tick_values(scale.min, scale.max, scale.major) {
            let (a, b, c) = if bar {
                let x = map_value(scale, value, w);
                (
                    p(x, value_y, back_z),
                    p(x, h - value_y, back_z),
                    p(x, h - value_y, front_z),
                )
            } else {
                let y = map_value(scale, value, h);
                (
                    p(side_x, y, front_z),
                    p(side_x, y, back_z),
                    p(w - side_x, y, back_z),
                )
            };
            edge(a, b, grid_ink);
            edge(b, c, grid_ink);
        }
    }
    edges
}

fn draw_cartesian_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    camera: &Camera,
    model: &Model,
    edges: &PlotEdges,
    scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    cat_gdi: Option<&super::super::chart_gdi::Face>,
    cat_px: f32,
    val_gdi: Option<&super::super::chart_gdi::Face>,
    val_px: f32,
) {
    let [w, h, _] = model.size;
    let bar = Model::is_bar(model.kind);
    // 三维条形继续用缺省字号。柱图的分类轴和数值轴可以分开。
    let (v_gdi, v_px, c_gdi, c_px) = if bar {
        (gdi, label_px, gdi, label_px)
    } else {
        (val_gdi, val_px, cat_gdi, cat_px)
    };
    let v_em = f64::from(v_px);
    let c_em = f64::from(c_px);
    let series_em = f64::from(label_px);
    let val_gap = ticks::label_gap(canvas.dpi, chart.val_ticks.y);
    let cat_gap = ticks::label_gap(canvas.dpi, chart.cat_ticks);
    let align_left = |x, width| {
        if edges.side_x == 0.0 {
            x - width - val_gap
        } else {
            x + val_gap
        }
    };
    for v in tick_values(scale.min, scale.max, scale.major) {
        if scale.deleted || scale.hide_tick_labels {
            break;
        }
        let s = fmt_tick_with(v, scale.tick_format);
        let width = text_width(font, v_gdi, &s, v_px);
        let p = if bar {
            [map_value(scale, v, w), edges.value_y, edges.back_z]
        } else {
            [edges.side_x, map_value(scale, v, h), edges.front_z]
        };
        let (x, y) = camera.project(p);
        let (x, y) = if bar {
            (
                x - width * 0.5,
                if edges.value_y == 0.0 {
                    y + val_gap
                } else {
                    y - v_em - val_gap
                },
            )
        } else {
            (align_left(x, width), y - v_em * 0.5)
        };
        draw_text(canvas, font, v_gdi, &s, x, y, v_px, LABEL_RGB);
    }
    if !chart.hide_cat_tick_labels && !chart.cat_ax_deleted {
        for (i, name) in chart.categories.iter().enumerate() {
            let cat = model.category(chart, i);
            let p = if bar {
                [map_value(scale, scale.crossing(), w), cat, edges.front_z]
            } else {
                [cat, map_value(scale, scale.crossing(), h), edges.front_z]
            };
            let (x, y) = camera.project(p);
            let width = text_width(font, c_gdi, name, c_px);
            let (x, y) = if bar {
                (x - width - cat_gap, y - c_em * 0.5)
            } else {
                (x - width * 0.5, y + cat_gap)
            };
            draw_text(canvas, font, c_gdi, name, x, y, c_px, LABEL_RGB);
        }
    }
    if let Some(axis) = model.series_axis(chart).filter(|axis| !axis.hide_labels) {
        let gap = ticks::label_gap(canvas.dpi, axis.ticks);
        for (i, ser) in chart.series.iter().enumerate() {
            let edge_x = w - edges.side_x;
            let (x, y) = camera.project(edges.series_point(w, model.series_position(i)));
            let x = if edge_x == 0.0 {
                x - text_width(font, gdi, &ser.name, label_px) - gap
            } else {
                x + gap
            };
            draw_text(
                canvas,
                font,
                gdi,
                &ser.name,
                x,
                y - series_em * 0.4,
                label_px,
                LABEL_RGB,
            );
        }
    }
}

fn draw_extrusion(mesh: &mut Mesh<'_>, outline: [[f64; 2]; 4], depth: (f64, f64), rgb: [u8; 3]) {
    let front = outline.map(|[x, y]| [x, y, depth.0]);
    let back = outline.map(|[x, y]| [x, y, depth.1]);
    mesh.quad(front, rgb, false);
    mesh.quad([back[3], back[2], back[1], back[0]], rgb, false);
    for (i, factor) in [0.66, 0.75, 0.88, 0.75].into_iter().enumerate() {
        let j = (i + 1) % 4;
        mesh.quad(
            [front[j], front[i], back[i], back[j]],
            shade(rgb, factor),
            false,
        );
    }
}

fn draw_boxes(chart: &ColumnChart, mesh: &mut Mesh<'_>, model: &Model, scale: &axis::Scale) {
    let bar = Model::is_bar(model.kind);
    let group: Vec<_> = chart.series.iter().collect();
    let percent = matches!(
        model.kind,
        Chart3DKind::BarPercent | Chart3DKind::ColumnPercent
    );
    let stacked = percent
        || matches!(
            model.kind,
            Chart3DKind::BarStacked | Chart3DKind::ColumnStacked
        );
    let extent = model.size[usize::from(!bar)];
    for (si, ser) in chart.series.iter().enumerate() {
        let depth = model.depth_at(si);
        for (ci, value) in ser.values.iter().enumerate() {
            let Some((base, end)) = (if stacked {
                stack_segment(&group, ci, si, percent)
            } else {
                value
                    .filter(|v| v.is_finite())
                    .map(|v| (scale.crossing(), v))
            }) else {
                continue;
            };
            let a = map_value(scale, base, extent);
            let b = map_value(scale, end, extent);
            let (lo, hi) = (a.min(b), a.max(b));
            let (cat0, cat1) = model.band_at(
                si,
                model.category(chart, ci),
                bar && !chart.cats_from_bottom,
            );
            let (x0, x1, y0, y1) = if bar {
                (lo, hi, cat0, cat1)
            } else {
                (cat0, cat1, lo, hi)
            };
            if x1 > x0 && y1 > y0 {
                draw_extrusion(
                    mesh,
                    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                    depth,
                    series_color(chart, si),
                );
            }
        }
    }
}

fn cat_x(ci: usize, n_cat: usize, x_max: f64, midcat: bool) -> f64 {
    if n_cat <= 1 {
        return x_max * 0.5;
    }
    if midcat {
        ci as f64 / (n_cat as f64 - 1.0) * x_max
    } else {
        (ci as f64 + 0.5) / n_cat as f64 * x_max
    }
}

fn draw_area_section(
    mesh: &mut Mesh<'_>,
    mut a: [f64; 3],
    mut b: [f64; 3],
    depth: (f64, f64),
    color: [u8; 3],
) {
    if b[0] < a[0] {
        std::mem::swap(&mut a, &mut b);
    }
    let da = a[2] - a[1];
    let db = b[2] - b[1];
    if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
        let t = da / (da - db);
        let x = a[0] + (b[0] - a[0]) * t;
        let y = a[1] + (b[1] - a[1]) * t;
        draw_area_section(mesh, a, [x, y, y], depth, color);
        draw_area_section(mesh, [x, y, y], b, depth, color);
    } else if da != 0.0 || db != 0.0 {
        draw_extrusion(
            mesh,
            [
                [a[0], a[1].min(a[2])],
                [b[0], b[1].min(b[2])],
                [b[0], b[1].max(b[2])],
                [a[0], a[1].max(a[2])],
            ],
            depth,
            color,
        );
    }
}

fn draw_line_ribbons(
    chart: &ColumnChart,
    mesh: &mut Mesh<'_>,
    model: &Model,
    map_y: impl Fn(f64) -> f64,
) {
    for (si, ser) in chart.series.iter().enumerate() {
        let depth = model.depth_at(si);
        let rgb = series_color(chart, si);
        for points in ribbon_segments(&ser.values, depth, |ci, v| {
            [model.category(chart, ci), map_y(v)]
        }) {
            mesh.quad(points, rgb, true);
        }
    }
}

fn ribbon_segments<'a>(
    values: &'a [Option<f64>],
    (z0, z1): (f64, f64),
    point: impl Fn(usize, f64) -> [f64; 2] + 'a,
) -> impl Iterator<Item = [Point; 4]> + 'a {
    values.windows(2).enumerate().filter_map(move |(i, pair)| {
        let a = pair[0].filter(|v| v.is_finite())?;
        let b = pair[1].filter(|v| v.is_finite())?;
        let [x0, y0] = point(i, a);
        let [x1, y1] = point(i + 1, b);
        Some([[x0, y0, z0], [x1, y1, z0], [x1, y1, z1], [x0, y0, z1]])
    })
}

fn draw_area_prisms(
    chart: &ColumnChart,
    mesh: &mut Mesh<'_>,
    model: &Model,
    map_y: impl Fn(f64) -> f64,
    crossing: f64,
) {
    let percent = matches!(model.kind, Chart3DKind::AreaPercent);
    let stacked = percent || matches!(model.kind, Chart3DKind::AreaStacked);
    let group: Vec<_> = chart.series.iter().collect();
    for (si, ser) in chart.series.iter().enumerate() {
        let depth = model.depth_at(si);
        let rgb = series_color(chart, si);
        let vertex = |ci| {
            let (base, end) = if stacked {
                stack_cumulative(&group, ci, si, percent)?
            } else {
                let value = ser
                    .values
                    .get(ci)
                    .copied()
                    .flatten()
                    .or_else(|| chart.area_missing_as_zero.then_some(0.0))?;
                (crossing, value)
            };
            (base.is_finite() && end.is_finite())
                .then(|| [model.category(chart, ci), map_y(base), map_y(end)])
        };
        let mut previous = None;
        for ci in 0..model.categories {
            let next = vertex(ci);
            if let (Some(a), Some(b)) = (previous, next) {
                draw_area_section(mesh, a, b, depth, rgb);
            }
            previous = next;
        }
    }
}

fn draw_surface_mesh(
    chart: &ColumnChart,
    mesh: &mut Mesh<'_>,
    model: &Model,
    map_y: impl Fn(f64) -> f64,
    scale: &axis::Scale,
) {
    let mut edges = std::collections::BTreeSet::new();
    let light = mesh.camera.surface_key_light();
    for si in 0..model.series.saturating_sub(1) {
        for ci in 0..model.categories.saturating_sub(1) {
            let indices = [(ci, si), (ci + 1, si), (ci + 1, si + 1), (ci, si + 1)];
            let values = indices.map(|(c, s)| surface_value(chart, c, s));
            let [Some(a), Some(b), Some(c), Some(d)] = values else {
                continue;
            };
            let values = [a, b, c, d];
            let tris = surface_triangles(values);
            let vertices = std::array::from_fn::<_, 4, _>(|i| {
                let (c, s) = indices[i];
                let v = values[i].clamp(scale.min, scale.max);
                let z = cat_x(s, model.series, model.size[2], true);
                ([model.category(chart, c), map_y(v), z], v)
            });
            for triangle in tris {
                if chart.wireframe {
                    let [a, b, c] = triangle;
                    for (i, j) in [(a, b), (b, c), (c, a)] {
                        let (a, b) = (indices[i], indices[j]);
                        if edges.insert((a.min(b), a.max(b))) {
                            let [(a, va), (b, vb)] = [vertices[i], vertices[j]];
                            for (lo, hi) in surface_spans(scale, va.min(vb), va.max(vb)) {
                                let t = |v| if va == vb { 0.0 } else { (v - va) / (vb - va) };
                                let p = lerp3(a, b, t(lo));
                                let q = if va == vb { b } else { lerp3(a, b, t(hi)) };
                                mesh.line(p, q, 1.25, surface_color(chart, scale, lo.midpoint(hi)));
                            }
                        }
                    }
                } else {
                    fill_surface_iso_tri(mesh, triangle.map(|i| vertices[i]), chart, scale, light);
                }
            }
        }
    }
}

pub(super) fn surface_value(chart: &ColumnChart, c: usize, s: usize) -> Option<f64> {
    chart.series[s]
        .values
        .get(c)
        .copied()
        .flatten()
        .filter(|v| v.is_finite())
}

pub(super) fn surface_triangles([a, b, c, d]: [f64; 4]) -> [[usize; 3]; 2] {
    // 同一张网格从三维和俯视观察时，采用同一条较平的脊线。
    if (a - c).abs() <= (b - d).abs() {
        [[0, 1, 2], [0, 2, 3]]
    } else {
        [[0, 1, 3], [1, 2, 3]]
    }
}

fn surface_step(scale: &axis::Scale) -> f64 {
    if scale.major.is_finite() && scale.major > 0.0 {
        scale.major
    } else {
        (scale.max - scale.min) / 4.0
    }
}

fn surface_count(scale: &axis::Scale) -> usize {
    (((scale.max - scale.min) / surface_step(scale) - 1e-10).ceil() as usize).max(1)
}

fn surface_index(scale: &axis::Scale, value: f64) -> usize {
    (((value - scale.min) / surface_step(scale)).floor() as usize).min(surface_count(scale) - 1)
}

pub(super) fn surface_spans(
    scale: &axis::Scale,
    low: f64,
    high: f64,
) -> impl Iterator<Item = (f64, f64)> + '_ {
    let first = surface_index(scale, low);
    let last = surface_index(scale, high);
    let step = surface_step(scale);
    (first..=last).take(1024).filter_map(move |i| {
        let lo = low.max(scale.min + step * i as f64);
        let hi = if i == last {
            high
        } else {
            high.min(scale.min + step * (i + 1) as f64)
        };
        (lo < hi || low == high).then_some((lo, hi))
    })
}

fn lerp3(a: Point, b: Point, t: f64) -> Point {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn fill_surface_iso_tri(
    mesh: &mut Mesh<'_>,
    verts: [(Point, f64); 3],
    chart: &ColumnChart,
    scale: &axis::Scale,
    light: Point,
) {
    let vals = verts.map(|p| p.1);
    let low = vals[0].min(vals[1]).min(vals[2]);
    let high = vals[0].max(vals[1]).max(vals[2]);
    let light = surface_light(verts.map(|p| p.0), light);
    for (lo, hi) in surface_spans(scale, low, high) {
        let poly = clip_tri3_band(verts, lo, hi);
        let color = shade(surface_color(chart, scale, lo.midpoint(hi)), light);
        for i in 1..poly.len().saturating_sub(1) {
            mesh.filled_tri([poly[0].0, poly[i].0, poly[i + 1].0], color);
        }
    }
}

fn surface_light([a, b, c]: [Point; 3], light: Point) -> f64 {
    let [x, y, z] = std::array::from_fn(|i| b[i] - a[i]);
    let [u, v, w] = std::array::from_fn(|i| c[i] - a[i]);
    let mut n = [y * w - z * v, z * u - x * w, x * v - y * u];
    let length = n[0].hypot(n[1]).hypot(n[2]);
    if length <= f64::EPSILON {
        return 1.0;
    }
    // 分类轴反向时三角形的绕序也会反转，光照仍应使用朝上的法线。
    if n[1] < 0.0 {
        n = n.map(|v| -v);
    }
    let diffuse = n.into_iter().zip(light).map(|(a, b)| a * b).sum::<f64>() / length;
    0.44 + 0.84 * diffuse.max(0.0)
}

pub(super) struct ContourLight {
    step: Point,
    direction: Point,
}

impl ContourLight {
    pub(super) fn new(
        view: &View3D,
        plot: &Rect,
        scale: &axis::Scale,
        categories: usize,
        series: usize,
        reversed: bool,
    ) -> Self {
        let height = plot.w * view.h_percent.unwrap_or(100.0).clamp(5.0, 500.0) / 100.0;
        let direction = Camera::fit(view, [plot.w, height, plot.h], plot).surface_key_light();
        let sign = if reversed { -1.0 } else { 1.0 };
        Self {
            step: [
                sign * plot.w / (categories - 1) as f64,
                height / (scale.max - scale.min),
                plot.h / (series - 1) as f64,
            ],
            direction,
        }
    }

    pub(super) fn shades(&self, heights: [f64; 4], triangles: [[usize; 3]; 2]) -> [f64; 2] {
        let [dx, dy, dz] = self.step;
        let [a, b, c, d] = heights.map(|v| (v - heights[0]) * dy);
        let corners = [[0.0, a, 0.0], [dx, b, 0.0], [dx, c, dz], [0.0, d, dz]];
        triangles.map(|face| surface_light(face.map(|i| corners[i]), self.direction))
    }
}

fn clip_tri3_band(verts: [(Point, f64); 3], lo: f64, hi: f64) -> Vec<(Point, f64)> {
    let mut pts = verts.to_vec();
    pts = clip_poly3_half(pts, lo, true);
    pts = clip_poly3_half(pts, hi, false);
    pts
}

fn clip_poly3_half(pts: Vec<(Point, f64)>, level: f64, keep_above: bool) -> Vec<(Point, f64)> {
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
        let cin = inside(cur.1);
        let pin = inside(prev.1);
        if cin {
            if !pin {
                let dv = cur.1 - prev.1;
                if dv.abs() > 1e-12 {
                    let t = (level - prev.1) / dv;
                    out.push((lerp3(prev.0, cur.0, t), level));
                }
            }
            out.push(cur);
        } else if pin {
            let dv = cur.1 - prev.1;
            if dv.abs() > 1e-12 {
                let t = (level - prev.1) / dv;
                out.push((lerp3(prev.0, cur.0, t), level));
            }
        }
    }
    out
}

pub(super) fn surface_color(chart: &ColumnChart, scale: &axis::Scale, value: f64) -> [u8; 3] {
    let index = surface_index(scale, value);
    let rgb = chart.accents[index % chart.accents.len()];
    let cycle = index / chart.accents.len();
    rgb.map(|channel| {
        let tint = 1.0 - 0.72_f64.powf(cycle as f64);
        (f64::from(channel) + (255.0 - f64::from(channel)) * tint).round() as u8
    })
}

fn draw_pie_3d(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    view: &View3D,
    viewport: &Rect,
    _scale: &axis::Scale,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
) -> Result<(), Error> {
    let Some(ser) = chart.series.first() else {
        return Ok(());
    };
    let mut slices = Vec::new();
    let mut total = 0.0;
    for (i, v) in ser.values.iter().enumerate() {
        let Some(n) = v.map(f64::abs) else { continue };
        if !n.is_finite() || n == 0.0 {
            continue;
        }
        total += n;
        let color = chart
            .point_colors
            .get(i)
            .and_then(|c| *c)
            .unwrap_or(chart.accents[i % 6]);
        slices.push((total, color));
    }
    if !total.is_finite() || total <= 0.0 {
        return Ok(());
    }
    let [cx, cy, rx, ry, thick] = pie_projection(view, viewport);
    let (sin, cos) = pie_elevation(view.rot_x);
    let bounds = Rect {
        x: cx - rx,
        y: cy - ry,
        w: 2.0 * rx,
        h: 2.0 * ry + thick,
    };
    coverage::paint(canvas, &bounds, |x, y| {
        let u = (x - cx) / rx;
        if u.abs() > 1.0 {
            return None;
        }
        let rim = (1.0 - u * u).sqrt();
        let dy = y - cy;
        let v = dy / ry;
        let (angle, side) = if v.abs() <= rim {
            (u.atan2(-v), false)
        } else if dy > 0.0 && dy <= rim * ry + thick {
            // 侧面的扇区由前缘上的角度决定，不按屏幕 y 重新分段。
            (u.atan2(-rim), true)
        } else {
            return None;
        };
        let value = (angle.to_degrees() - chart.first_slice_ang).rem_euclid(360.0) / 360.0 * total;
        let i = slices
            .partition_point(|(end, _)| *end <= value)
            .min(slices.len() - 1);
        let color = slices[i].1;
        Some(shade(color, pie_light(sin, cos, side.then_some((u, rim)))))
    });
    draw_pie_3d_value_labels(canvas, chart, cx, cy, rx, ry, font, gdi, label_px);
    Ok(())
}

fn pie_elevation(rot_x: f64) -> (f64, f64) {
    rot_x.abs().min(90.0).to_radians().sin_cos()
}

fn pie_light(sin: f64, cos: f64, side: Option<(f64, f64)>) -> f64 {
    if let Some((x, front)) = side {
        // 面向观察者的径向法线随仰角向屏幕下方倾斜。
        let diffuse = -0.45 * x + front * (0.60 * cos - 0.65 * sin);
        0.40 + 0.86 * diffuse.max(0.0)
    } else {
        0.55 + 0.45 * (0.74 * cos + 0.65 * sin)
    }
}

fn pie_projection(view: &View3D, viewport: &Rect) -> [f64; 5] {
    let (sin, cos) = pie_elevation(view.rot_x);
    // 圆盘及侧壁共用同一个透视投影。计算时将半径设为 1，拟合后再还原为像素。
    const HEIGHT: f64 = 0.24;
    let k = if view.right_angle_axes {
        0.0
    } else {
        (view.perspective.clamp(0.0, 120.0) * 0.5)
            .to_radians()
            .sin()
    };
    let depth = k * cos;
    let top_depth = 1.0 - k * HEIGHT * sin;
    let inv_rx = (top_depth.powi(2) - depth.powi(2)).sqrt();
    let top = ((sin - k * HEIGHT) / inv_rx).clamp(0.002, 1.0);
    let side = (HEIGHT * (cos - k) * inv_rx / ((top_depth - depth) * (1.0 - depth))).max(0.0);
    let rx = (viewport.w * 0.425).min(viewport.h * 0.88 / (2.0 * top + side));
    let thick = rx * side;
    [
        viewport.x + viewport.w * 0.5,
        viewport.y + (viewport.h - thick) * 0.5,
        rx,
        rx * top,
        thick,
    ]
}

fn draw_3d_value_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    camera: &Camera,
    model: &Model,
    map_y: impl Fn(f64) -> f64,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
) {
    if Model::is_bar(model.kind) || !chart.series.iter().any(|ser| ser.value_label.is_some()) {
        return;
    }
    let group: Vec<_> = chart.series.iter().collect();
    for (si, ser) in chart.series.iter().enumerate() {
        if ser.value_label.is_none() {
            continue;
        }
        for (ci, value) in ser.values.iter().enumerate() {
            if ser.deleted_label_points.binary_search(&ci).is_ok() {
                continue;
            }
            let Some(value) = value.filter(|n| n.is_finite()) else {
                continue;
            };
            let Some(text) = point_label_text(chart, ser, ci, value, None) else {
                continue;
            };
            let cat = model.category(chart, ci);
            let (a, b) = model.depth_at(si);
            let (wx, end) = match model.kind {
                Chart3DKind::ColumnStacked | Chart3DKind::ColumnPercent => {
                    let percent = matches!(model.kind, Chart3DKind::ColumnPercent);
                    let Some((_, end)) = stack_segment(&group, ci, si, percent) else {
                        continue;
                    };
                    (cat, end)
                }
                Chart3DKind::ColumnClustered | Chart3DKind::Column => {
                    let (x0, x1) = model.band_at(si, cat, false);
                    ((x0 + x1) * 0.5, value)
                }
                Chart3DKind::Line | Chart3DKind::Area => (cat, value),
                Chart3DKind::AreaStacked | Chart3DKind::AreaPercent => {
                    let percent = matches!(model.kind, Chart3DKind::AreaPercent);
                    let Some((_, end)) = stack_cumulative(&group, ci, si, percent) else {
                        continue;
                    };
                    (cat, end)
                }
                Chart3DKind::BarClustered
                | Chart3DKind::BarStacked
                | Chart3DKind::BarPercent
                | Chart3DKind::Surface
                | Chart3DKind::Pie => continue,
            };
            let (x, y) = camera.project([wx, map_y(end), (a + b) * 0.5]);
            let w = text_width(font, gdi, &text, label_px);
            let h = value_label_height(font, gdi, label_px);
            draw_text(
                canvas,
                font,
                gdi,
                &text,
                x - w * 0.5,
                y - h - 2.0,
                label_px,
                INK,
            );
        }
    }
}

fn draw_pie_3d_value_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
) {
    let Some(ser) = chart.series.first() else {
        return;
    };
    if ser.value_label.is_none() {
        return;
    }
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
    let mut start = chart.first_slice_ang.rem_euclid(360.0);
    for (ci, value) in ser.values.iter().enumerate() {
        let Some(value) = *value else {
            continue;
        };
        if !value.is_finite() || value.abs() <= 0.0 {
            continue;
        }
        let end = start + 360.0 * (value.abs() / sum);
        let mid = (start + end) / 2.0;
        let Some(text) = point_label_text(chart, ser, ci, value, Some(sum)) else {
            start = end;
            continue;
        };
        let (x, y) = pie_ellipse(cx, cy, rx * 0.55, ry * 0.55, mid);
        let w = text_width(font, gdi, &text, label_px);
        let h = value_label_height(font, gdi, label_px);
        draw_text(
            canvas,
            font,
            gdi,
            &text,
            x - w * 0.5,
            y - h * 0.5,
            label_px,
            INK,
        );
        start = end;
    }
}

fn pie_ellipse(cx: f64, cy: f64, rx: f64, ry: f64, deg_cw_from_up: f64) -> (f64, f64) {
    // Convert clockwise-from-up to standard math angle: 0 at +X, CCW.
    // 2D pie starts at 12 o'clock going clockwise: angle from +X is 90° - deg.
    let a = (90.0 - deg_cw_from_up).to_radians();
    (cx + rx * a.cos(), cy - ry * a.sin())
}

fn right_legend_x(
    canvas: &Canvas,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    px: f32,
    labels: impl Iterator<Item = impl AsRef<str>>,
) -> i32 {
    let width = labels
        .map(|s| {
            let s = s.as_ref();
            gdi.map_or_else(|| text_width(font, None, s, px), |f| f.layout_width(s))
        })
        .fold(0.0, f64::max)
        .ceil() as i32;
    let right = canvas.w as i32 - canvas.dpi.scale_px(LEGEND_PAD + 3);
    (right - canvas.dpi.scale_px(LEGEND_SWATCH) - canvas.filled_key_gap() - width).max(0)
}

pub(super) struct SurfaceLegend {
    pub(super) x: i32,
    entries: Vec<(String, [u8; 3])>,
    swatch: i32,
    top: i32,
    pitch: i32,
}

impl SurfaceLegend {
    pub(super) fn new(
        canvas: &Canvas,
        chart: &ColumnChart,
        font: Option<&Font>,
        gdi: Option<&super::super::chart_gdi::Face>,
        px: f32,
        scale: &axis::Scale,
    ) -> Option<Self> {
        chart.legend?;
        let mut entries: Vec<_> = surface_spans(scale, scale.min, scale.max)
            .map(|(lo, hi)| {
                let label = format!(
                    "{}-{}",
                    fmt_tick_with(lo, scale.tick_format),
                    fmt_tick_with(hi, scale.tick_format),
                );
                (label, surface_color(chart, scale, lo.midpoint(hi)))
            })
            .collect();
        entries.reverse();
        let dpi = canvas.dpi;
        let title = if chart.title.is_some() {
            dpi.scale_px(LEGEND_TITLE_BAND)
        } else {
            0
        };
        let pad = dpi.scale_px(LEGEND_PAD);
        let swatch = dpi.scale_px(LEGEND_SWATCH);
        let min_pitch = dpi.scale_px(12).max(px.ceil() as i32 + dpi.scale_px(2));
        let (top, pitch, count) = surface_legend_rows(
            entries.len(),
            title + pad,
            canvas.h as i32 - pad,
            swatch,
            min_pitch,
            dpi.scale_px(24),
        )?;
        entries.truncate(count);
        let x = right_legend_x(canvas, font, gdi, px, entries.iter().map(|(s, _)| s));
        Some(Self {
            x,
            entries,
            swatch,
            top,
            pitch,
        })
    }

    pub(super) fn draw(
        self,
        canvas: &mut Canvas,
        font: Option<&Font>,
        gdi: Option<&super::super::chart_gdi::Face>,
        px: f32,
    ) {
        for (i, (name, color)) in self.entries.into_iter().enumerate() {
            let y = self.top + i as i32 * self.pitch;
            canvas.fill_rect(self.x, y, self.x + self.swatch, y + self.swatch, color);
            draw_text(
                canvas,
                font,
                gdi,
                &name,
                f64::from(self.x + self.swatch + canvas.filled_key_gap()),
                legend_filled_label_top(y, self.swatch, gdi, font, px),
                px,
                LABEL_RGB,
            );
        }
    }
}

fn surface_legend_rows(
    count: usize,
    top: i32,
    bottom: i32,
    swatch: i32,
    min_pitch: i32,
    ideal_pitch: i32,
) -> Option<(i32, i32, usize)> {
    let available = bottom - top - swatch;
    if count == 0 || available < 0 {
        return None;
    }
    let count = count.min(1 + (available / min_pitch) as usize);
    let gaps = count as i32 - 1;
    let pitch = ideal_pitch.min(available / gaps.max(1));
    Some((top + (available - pitch * gaps) / 2, pitch, count))
}
