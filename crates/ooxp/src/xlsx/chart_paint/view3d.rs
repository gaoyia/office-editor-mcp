//! 共用的三维图表出图。柱、条、折线和面积图共用相机和深度缓冲；
//! 曲面和饼图保留各自的旧路径，像素差仍需对照。

use fontdue::Font;

use crate::error::Error;

use super::*;

mod camera;
use camera::{Camera, Mesh, Point};
#[cfg(test)]
mod tests;

const WALL_EDGE: [u8; 3] = [137, 137, 137];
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
    let budget = axis::interval_budget_dpi(canvas.h, em, canvas.dpi);
    let scale = if matches!(chart.stacking, Stacking::Stacked) {
        let extents = if matches!(
            kind,
            Chart3DKind::AreaStacked | Chart3DKind::AreaPercent | Chart3DKind::Area
        ) {
            cumulative_extent_values(&chart.series)
        } else {
            stacked_extent_values(&chart.series)
        };
        let mut stacked_axis = chart.axis;
        if stacked_axis.min.is_none() && extents.iter().flatten().all(|v| *v >= 0.0) {
            stacked_axis.min = Some(0.0);
        }
        axis::scale_values(extents.into_iter(), stacked_axis, budget)?
    } else if matches!(chart.stacking, Stacking::PercentStacked) {
        // Axis min/max already pinned to 0..1 with percent tick format in read.
        axis::scale(&chart.series, chart.axis, budget)?
    } else {
        axis::scale(&chart.series, chart.axis, budget)?
    };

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
    let inset_right = if matches!(kind, Chart3DKind::Pie) {
        pie_legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi)
    } else if matches!(kind, Chart3DKind::Surface) {
        legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi).max(
            (text_width(font, gdi.as_ref(), "60-80", label_px) as i32) + canvas.dpi.scale_px(28),
        )
    } else {
        legend_right_inset(chart, font, gdi.as_ref(), label_px, canvas.dpi)
    };
    let mut plot_x = canvas.dpi.scale_px(12);
    let mut plot_r = canvas.w as i32 - inset_right;
    // 笛卡尔相机的绘图区会预留分类标签，基础画布只扣外框内边距。
    let bottom_inset = if matches!(kind, Chart3DKind::Pie | Chart3DKind::Surface) {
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
        )?,
    }

    if !title_lines.is_empty() {
        let face = title_face.as_ref().or(gdi.as_ref());
        draw_chart_title(canvas, font, face, &title_lines, title_px, title_top);
    }
    let legend_plot_r = plot_r;
    if matches!(kind, Chart3DKind::Surface) {
        draw_surface_legend(
            canvas,
            chart,
            font,
            gdi.as_ref(),
            label_px,
            &scale,
            legend_plot_r,
        );
    } else if matches!(kind, Chart3DKind::Pie) {
        draw_pie_legend(canvas, chart, font, gdi.as_ref(), label_px, legend_plot_r);
    } else if chart.legend.is_some() {
        draw_legend(canvas, chart, font, gdi.as_ref(), label_px, legend_plot_r)?;
    }
    let _ = em;
    Ok(())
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
    let y_min = scale.min;
    let y_max = scale.max;
    let y_span = (y_max - y_min).abs().max(1e-9);
    if matches!(kind, Chart3DKind::Surface) {
        let x_max = n_cat as f64;
        let y_h = x_max * (view.h_percent.unwrap_or(100.0) / 100.0).clamp(0.2, 4.0);
        let z_max = (x_max * (view.depth_percent / 100.0)).max(1.0);
        let proj = Projector::fit(
            view,
            WorldBox {
                x0: 0.0,
                x1: x_max,
                y0: 0.0,
                y1: y_h,
                z0: 0.0,
                z1: z_max,
            },
            viewport,
        );
        let map_y = |v| (v - y_min) / y_span * y_h;
        draw_walls(canvas, &proj, x_max, y_h, z_max, scale, map_y);
        draw_surface_mesh(
            canvas, chart, &proj, x_max, z_max, n_cat, n_ser, map_y, scale,
        );
        draw_3d_labels(
            canvas, chart, kind, &proj, x_max, y_h, z_max, n_cat, n_ser, scale, map_y, font, gdi,
            label_px,
        );
        return Ok(());
    }
    let plot = cartesian_viewport(viewport, chart, kind, scale, font, gdi, label_px);
    let model = Model::new(view, chart.gap_width, kind, &plot, n_cat, n_ser);
    let y_world_h = model.size[1];
    let camera = Camera::fit(view, model.size, &plot);
    let map_y = |v: f64| map_value(scale, v, y_world_h);
    let mut mesh = Mesh::new(&camera, &plot, canvas);
    let edges = draw_cartesian_frame(canvas, &camera, &model, chart, scale);

    match kind {
        Chart3DKind::ColumnClustered
        | Chart3DKind::ColumnStacked
        | Chart3DKind::ColumnPercent
        | Chart3DKind::Column
        | Chart3DKind::BarClustered
        | Chart3DKind::BarStacked
        | Chart3DKind::BarPercent => draw_boxes(canvas, chart, &mut mesh, &model, scale),
        Chart3DKind::Line => draw_line_ribbons(canvas, chart, &mut mesh, &model, map_y),
        Chart3DKind::Area | Chart3DKind::AreaStacked | Chart3DKind::AreaPercent => {
            draw_area_prisms(canvas, chart, &mut mesh, &model, map_y, scale.crossing())
        }
        _ => unreachable!("三维饼图和曲面使用各自的入口"),
    }

    draw_cartesian_labels(
        canvas, chart, &camera, &model, &edges, scale, font, gdi, label_px,
    );
    draw_3d_value_labels(canvas, chart, &camera, &model, map_y, font, gdi, label_px);
    Ok(())
}

struct WorldBox {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    z0: f64,
    z1: f64,
}

struct Projector {
    rot_x: f64,
    rot_y: f64,
    perspective: Option<f64>,
    ox: f64,
    oy: f64,
    scale: f64,
}

impl Projector {
    fn raw(view: &View3D, x: f64, y: f64, z: f64) -> (f64, f64, f64) {
        let rx = view.rot_x.to_radians();
        let ry = view.rot_y.to_radians();
        // Yaw around Y, then pitch around X (elevation). Close-enough composition.
        let x1 = x * ry.cos() + z * ry.sin();
        let z1 = -x * ry.sin() + z * ry.cos();
        let y1 = y * rx.cos() - z1 * rx.sin();
        let z2 = y * rx.sin() + z1 * rx.cos();
        let (x2, y2) = if view.right_angle_axes {
            (x1, y1)
        } else {
            let p = view.perspective.max(0.0);
            let f = 1.0 / (1.0 + (z2.max(-0.5) + 0.5) * p / 2000.0);
            (x1 * f, y1 * f)
        };
        (x2, y2, z2)
    }

    fn fit(view: &View3D, world: WorldBox, screen: &Rect) -> Self {
        let corners = [
            (world.x0, world.y0, world.z0),
            (world.x1, world.y0, world.z0),
            (world.x0, world.y1, world.z0),
            (world.x1, world.y1, world.z0),
            (world.x0, world.y0, world.z1),
            (world.x1, world.y0, world.z1),
            (world.x0, world.y1, world.z1),
            (world.x1, world.y1, world.z1),
        ];
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &(x, y, z) in &corners {
            let (px, py, _) = Self::raw(view, x, y, z);
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            min_y = min_y.min(py);
            max_y = max_y.max(py);
        }
        let w = (max_x - min_x).max(1e-9);
        let h = (max_y - min_y).max(1e-9);
        let pad = 0.08;
        let avail_w = screen.w * (1.0 - 2.0 * pad);
        let avail_h = screen.h * (1.0 - 2.0 * pad);
        let scale = (avail_w / w).min(avail_h / h);
        let ox = screen.x + screen.w * 0.5 - scale * (min_x + max_x) * 0.5;
        // Screen Y grows downward; world Y grows up.
        let oy = screen.y + screen.h * 0.5 + scale * (min_y + max_y) * 0.5;
        Self {
            rot_x: view.rot_x,
            rot_y: view.rot_y,
            perspective: if view.right_angle_axes {
                None
            } else {
                Some(view.perspective)
            },
            ox,
            oy,
            scale,
        }
    }

    fn project(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        let view = View3D {
            rot_x: self.rot_x,
            rot_y: self.rot_y,
            right_angle_axes: self.perspective.is_none(),
            perspective: self.perspective.unwrap_or(0.0),
            depth_percent: 100.0,
            ..View3D::default()
        };
        let (px, py, _) = Self::raw(&view, x, y, z);
        (self.ox + self.scale * px, self.oy - self.scale * py)
    }

    fn depth(&self, x: f64, y: f64, z: f64) -> f64 {
        let view = View3D {
            rot_x: self.rot_x,
            rot_y: self.rot_y,
            right_angle_axes: self.perspective.is_none(),
            perspective: self.perspective.unwrap_or(0.0),
            depth_percent: 100.0,
            ..View3D::default()
        };
        Self::raw(&view, x, y, z).2
    }
}

fn draw_walls(
    canvas: &mut Canvas,
    proj: &Projector,
    x_max: f64,
    y_h: f64,
    z_max: f64,
    scale: &axis::Scale,
    map_y: impl Fn(f64) -> f64,
) {
    let floor = [
        proj.project(0.0, 0.0, 0.0),
        proj.project(x_max, 0.0, 0.0),
        proj.project(x_max, 0.0, z_max),
        proj.project(0.0, 0.0, z_max),
    ];
    let back = [
        proj.project(0.0, 0.0, z_max),
        proj.project(x_max, 0.0, z_max),
        proj.project(x_max, y_h, z_max),
        proj.project(0.0, y_h, z_max),
    ];
    let side = [
        proj.project(0.0, 0.0, 0.0),
        proj.project(0.0, 0.0, z_max),
        proj.project(0.0, y_h, z_max),
        proj.project(0.0, y_h, 0.0),
    ];
    canvas.fill_polygon(&back, [228, 240, 240]);
    canvas.fill_polygon(&side, [222, 234, 234]);
    canvas.fill_polygon(&floor, [216, 228, 228]);
    stroke_loop(canvas, &back);
    stroke_loop(canvas, &side);
    stroke_loop(canvas, &floor);

    let ticks = tick_values(scale.min, scale.max, scale.major);
    for v in &ticks {
        let y = map_y(*v);
        let a = proj.project(0.0, y, 0.0);
        let b = proj.project(0.0, y, z_max);
        let c = proj.project(x_max, y, z_max);
        canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.0, WALL_EDGE);
        canvas.stroke_segment(b.0, b.1, c.0, c.1, 1.0, WALL_EDGE);
    }
}

fn stroke_loop(canvas: &mut Canvas, pts: &[(f64, f64)]) {
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.0, WALL_EDGE);
    }
}

fn shade(rgb: [u8; 3], k: f64) -> [u8; 3] {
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
        let midcat = if bar {
            chart.bar_midcat
        } else {
            chart.area_midcat || chart.col_midcat
        };
        cat_x(i, self.categories, self.size[usize::from(bar)], midcat)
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
) -> Rect {
    let em = f64::from(label_px);
    let cat_width = |text: &str| text_width(font, gdi, text, label_px);
    let cats = chart
        .categories
        .iter()
        .map(|name| cat_width(name))
        .fold(0.0, f64::max);
    let ticks = tick_values(scale.min, scale.max, scale.major)
        .iter()
        .map(|&v| cat_width(&fmt_tick_with(v, scale.tick_format)))
        .fold(0.0, f64::max);
    let depth_width = if matches!(
        kind,
        Chart3DKind::Column | Chart3DKind::Line | Chart3DKind::Area
    ) {
        chart
            .series
            .iter()
            .map(|s| cat_width(&s.name))
            .fold(0.0, f64::max)
    } else {
        0.0
    };
    let (left, top, right, bottom) = if Model::is_bar(kind) {
        (
            cats.max(ticks * 0.5) + em,
            em * 1.6,
            ticks * 0.5 + em,
            em * 0.6,
        )
    } else {
        (
            ticks.max(cats * 0.5) + em,
            em * 0.5,
            depth_width.max(cats * 0.5) + em,
            em * 1.55,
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
    let axis_ink = [42, 42, 42];
    let mut edge = |a: (f64, f64), b: (f64, f64), rgb| {
        canvas.stroke_segment(a.0, a.1, b.0, b.1, 1.0, rgb);
    };
    // 墙面由网格线勾出；不在背墙转角补一条竖线，也不把三面都封起来。
    if bar {
        let x = map_value(scale, scale.crossing(), w);
        edge(p(x, 0.0, front_z), p(x, h, front_z), axis_ink);
        edge(p(x, value_y, front_z), p(x, value_y, back_z), axis_ink);
        edge(p(0.0, value_y, back_z), p(w, value_y, back_z), axis_ink);
    } else {
        let y = map_value(scale, scale.crossing(), h);
        edge(p(side_x, 0.0, front_z), p(side_x, h, front_z), axis_ink);
        edge(p(0.0, y, front_z), p(w, y, front_z), axis_ink);
        edge(
            p(w - side_x, y, front_z),
            p(w - side_x, y, back_z),
            axis_ink,
        );
    }
    if chart.grid {
        let grid_ink = chart
            .val_grid_line
            .as_ref()
            .map_or(WALL_EDGE, |line| line.color);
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
    PlotEdges {
        side_x,
        back_z,
        front_z,
        value_y,
    }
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
) {
    let [w, h, _] = model.size;
    let bar = Model::is_bar(model.kind);
    let em = f64::from(label_px);
    let align_left = |x, width| {
        if edges.side_x == 0.0 {
            x - width - 3.0
        } else {
            x + 3.0
        }
    };
    for v in tick_values(scale.min, scale.max, scale.major) {
        if scale.deleted || scale.hide_tick_labels {
            break;
        }
        let s = fmt_tick_with(v, scale.tick_format);
        let width = text_width(font, gdi, &s, label_px);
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
                    y + 3.0
                } else {
                    y - em - 3.0
                },
            )
        } else {
            (align_left(x, width), y - em * 0.5)
        };
        draw_text(canvas, font, gdi, &s, x, y, label_px, LABEL_RGB);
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
            let width = text_width(font, gdi, name, label_px);
            let (x, y) = if bar {
                (x - width - 3.0, y - em * 0.5)
            } else {
                (x - width * 0.5, y + 3.0)
            };
            draw_text(canvas, font, gdi, name, x, y, label_px, LABEL_RGB);
        }
    }
    if matches!(
        model.kind,
        Chart3DKind::Column | Chart3DKind::Line | Chart3DKind::Area
    ) {
        for (i, ser) in chart.series.iter().enumerate() {
            let (a, b) = model.depth_at(i);
            let edge_x = w - edges.side_x;
            let (x, y) = camera.project([edge_x, 0.0, (a + b) * 0.5]);
            let x = if edge_x == 0.0 {
                x - text_width(font, gdi, &ser.name, label_px) - 3.0
            } else {
                x + 3.0
            };
            draw_text(
                canvas,
                font,
                gdi,
                &ser.name,
                x,
                y - em * 0.4,
                label_px,
                LABEL_RGB,
            );
        }
    }
}

fn draw_extrusion(
    canvas: &mut Canvas,
    mesh: &mut Mesh<'_>,
    outline: [[f64; 2]; 4],
    depth: (f64, f64),
    rgb: [u8; 3],
) {
    let front = outline.map(|[x, y]| [x, y, depth.0]);
    let back = outline.map(|[x, y]| [x, y, depth.1]);
    mesh.quad(canvas, front, rgb, false);
    mesh.quad(canvas, [back[3], back[2], back[1], back[0]], rgb, false);
    for (i, factor) in [0.66, 0.75, 0.88, 0.75].into_iter().enumerate() {
        let j = (i + 1) % 4;
        mesh.quad(
            canvas,
            [front[j], front[i], back[i], back[j]],
            shade(rgb, factor),
            false,
        );
    }
}

fn draw_boxes(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    mesh: &mut Mesh<'_>,
    model: &Model,
    scale: &axis::Scale,
) {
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
                    canvas,
                    mesh,
                    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                    depth,
                    series_color(chart, si),
                );
            }
        }
    }
}

fn series_z(si: usize, n_ser: usize, z_max: f64) -> (f64, f64) {
    let slot = z_max / n_ser as f64;
    let z0 = (si as f64 + 0.15) * slot;
    let z1 = (si as f64 + 0.85) * slot;
    (z0, z1)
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
    canvas: &mut Canvas,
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
        draw_area_section(canvas, mesh, a, [x, y, y], depth, color);
        draw_area_section(canvas, mesh, [x, y, y], b, depth, color);
    } else if da != 0.0 || db != 0.0 {
        draw_extrusion(
            canvas,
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
    canvas: &mut Canvas,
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
            mesh.quad(canvas, points, rgb, true);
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
    canvas: &mut Canvas,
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
                draw_area_section(canvas, mesh, a, b, depth, rgb);
            }
            previous = next;
        }
    }
}

fn draw_surface_mesh(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    proj: &Projector,
    x_max: f64,
    z_max: f64,
    n_cat: usize,
    n_ser: usize,
    map_y: impl Fn(f64) -> f64,
    scale: &axis::Scale,
) {
    let midcat = true;
    // Each cell → two triangles (diag 0→2). Sort by depth for painter's algorithm.
    let mut tris: Vec<(f64, [(f64, f64, f64); 3], [f64; 3])> = Vec::new();
    let mut edges: Vec<(f64, (f64, f64, f64), (f64, f64, f64), f64, f64)> = Vec::new();
    for si in 0..n_ser.saturating_sub(1) {
        for ci in 0..n_cat.saturating_sub(1) {
            let pts = [(ci, si), (ci + 1, si), (ci + 1, si + 1), (ci, si + 1)];
            let mut world = [(0.0, 0.0, 0.0); 4];
            let mut vals = [0.0; 4];
            let mut ok = true;
            for (k, (c, s)) in pts.iter().enumerate() {
                let Some(ser) = chart.series.get(*s) else {
                    ok = false;
                    break;
                };
                let Some(Some(v)) = ser.values.get(*c).copied() else {
                    ok = false;
                    break;
                };
                if !v.is_finite() {
                    ok = false;
                    break;
                }
                let x = cat_x(*c, n_cat, x_max, midcat);
                let z = if n_ser <= 1 {
                    z_max * 0.5
                } else {
                    *s as f64 / (n_ser as f64 - 1.0) * z_max
                };
                world[k] = (x, map_y(v), z);
                vals[k] = v;
            }
            if !ok {
                continue;
            }
            // Triangles (0,1,2) and (0,2,3) — official-like diagonal.
            for (ia, ib, ic) in [(0usize, 1, 2), (0, 2, 3)] {
                let tw = [world[ia], world[ib], world[ic]];
                let tv = [vals[ia], vals[ib], vals[ic]];
                let mid = (
                    (tw[0].0 + tw[1].0 + tw[2].0) / 3.0,
                    (tw[0].1 + tw[1].1 + tw[2].1) / 3.0,
                    (tw[0].2 + tw[1].2 + tw[2].2) / 3.0,
                );
                tris.push((proj.depth(mid.0, mid.1, mid.2), tw, tv));
            }
            // Wireframe edges: cell border + diagonal (dedupe later via depth sort).
            let edge_pairs = [(0usize, 1), (1, 2), (2, 3), (3, 0), (0, 2)];
            for (ia, ib) in edge_pairs {
                let mid = (
                    (world[ia].0 + world[ib].0) * 0.5,
                    (world[ia].1 + world[ib].1) * 0.5,
                    (world[ia].2 + world[ib].2) * 0.5,
                );
                edges.push((
                    proj.depth(mid.0, mid.1, mid.2),
                    world[ia],
                    world[ib],
                    vals[ia],
                    vals[ib],
                ));
            }
        }
    }
    tris.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if chart.wireframe {
        edges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, wa, wb, va, vb) in edges {
            stroke_surface_edge(canvas, proj, wa, wb, va, vb, chart, scale);
        }
    } else {
        for (_, world, vals) in tris {
            fill_surface_iso_tri(canvas, proj, world, vals, chart, scale);
        }
    }
}

fn surface_step3(scale: &axis::Scale) -> f64 {
    if scale.major.abs() > 1e-12 {
        scale.major.abs()
    } else {
        ((scale.max - scale.min).abs() / 4.0).max(1.0)
    }
}

fn lerp3(a: (f64, f64, f64), b: (f64, f64, f64), t: f64) -> (f64, f64, f64) {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

fn fill_surface_iso_tri(
    canvas: &mut Canvas,
    proj: &Projector,
    world: [(f64, f64, f64); 3],
    vals: [f64; 3],
    chart: &ColumnChart,
    scale: &axis::Scale,
) {
    let step = surface_step3(scale);
    let vmin = vals[0].min(vals[1]).min(vals[2]);
    let vmax = vals[0].max(vals[1]).max(vals[2]);
    let mut lo = (vmin / step).floor() * step;
    if (vmin - lo).abs() < 1e-12 {
        lo -= step;
    }
    let verts = [
        (world[0], vals[0]),
        (world[1], vals[1]),
        (world[2], vals[2]),
    ];
    while lo < vmax - 1e-12 {
        let hi = lo + step;
        let poly = clip_tri3_band(verts, lo, hi);
        if poly.len() >= 3 {
            let screen: Vec<(f64, f64)> = poly
                .iter()
                .map(|&(w, _)| proj.project(w.0, w.1, w.2))
                .collect();
            let mid = (lo.max(scale.min) + hi.min(scale.max)) * 0.5;
            canvas.fill_polygon(&screen, band_color(chart, scale, mid));
        }
        lo = hi;
        if lo > scale.max + step {
            break;
        }
    }
}

fn clip_tri3_band(
    verts: [((f64, f64, f64), f64); 3],
    lo: f64,
    hi: f64,
) -> Vec<((f64, f64, f64), f64)> {
    let mut pts = verts.to_vec();
    pts = clip_poly3_half(pts, lo, true);
    pts = clip_poly3_half(pts, hi, false);
    pts
}

fn clip_poly3_half(
    pts: Vec<((f64, f64, f64), f64)>,
    level: f64,
    keep_above: bool,
) -> Vec<((f64, f64, f64), f64)> {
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

fn stroke_surface_edge(
    canvas: &mut Canvas,
    proj: &Projector,
    wa: (f64, f64, f64),
    wb: (f64, f64, f64),
    va: f64,
    vb: f64,
    chart: &ColumnChart,
    scale: &axis::Scale,
) {
    let step = surface_step3(scale);
    let vmin = va.min(vb);
    let vmax = va.max(vb);
    if (vmax - vmin).abs() < 1e-12 {
        let (x0, y0) = proj.project(wa.0, wa.1, wa.2);
        let (x1, y1) = proj.project(wb.0, wb.1, wb.2);
        canvas.stroke_segment(x0, y0, x1, y1, 1.25, band_color(chart, scale, va));
        return;
    }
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
        let ta = ((lo - va) / (vb - va)).clamp(0.0, 1.0);
        let tb = ((hi - va) / (vb - va)).clamp(0.0, 1.0);
        let pa = lerp3(wa, wb, ta);
        let pb = lerp3(wa, wb, tb);
        let (x0, y0) = proj.project(pa.0, pa.1, pa.2);
        let (x1, y1) = proj.project(pb.0, pb.1, pb.2);
        let mid = (lo + hi) * 0.5;
        canvas.stroke_segment(x0, y0, x1, y1, 1.25, band_color(chart, scale, mid));
    }
}

fn band_color(chart: &ColumnChart, scale: &axis::Scale, value: f64) -> [u8; 3] {
    let step = if scale.major.abs() > 1e-12 {
        scale.major.abs()
    } else {
        ((scale.max - scale.min).abs() / 4.0).max(1.0)
    };
    let idx = ((value - scale.min) / step).floor() as i32;
    let n = ((scale.max - scale.min) / step).round().max(1.0) as i32;
    // High band uses early accents to match official legend order 60-80 first.
    let band_from_top = (n - 1 - idx).clamp(0, 5) as usize;
    chart.accents[band_from_top % 6]
}

fn draw_3d_labels(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    kind: Chart3DKind,
    proj: &Projector,
    x_max: f64,
    y_h: f64,
    z_max: f64,
    n_cat: usize,
    n_ser: usize,
    scale: &axis::Scale,
    map_y: impl Fn(f64) -> f64,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
) {
    let ticks = tick_values(scale.min, scale.max, scale.major);
    for v in &ticks {
        let (x, y) = proj.project(-x_max * 0.06, map_y(*v), 0.0);
        let label = fmt_tick_with(*v, scale.tick_format);
        let w = text_width(font, gdi, &label, label_px);
        draw_text(
            canvas,
            font,
            gdi,
            &label,
            x - w - 2.0,
            y - f64::from(label_px) * 0.5,
            label_px,
            LABEL_RGB,
        );
        let _ = y_h;
    }
    for (ci, name) in chart.categories.iter().enumerate() {
        if ci >= n_cat {
            break;
        }
        let xw = cat_x(
            ci,
            n_cat,
            x_max,
            matches!(
                kind,
                Chart3DKind::Area
                    | Chart3DKind::AreaStacked
                    | Chart3DKind::AreaPercent
                    | Chart3DKind::Surface
            ),
        );
        let (x, y) = proj.project(xw, 0.0, -z_max * 0.06);
        let w = text_width(font, gdi, name, label_px);
        draw_text(
            canvas,
            font,
            gdi,
            name,
            x - w * 0.5,
            y + 2.0,
            label_px,
            LABEL_RGB,
        );
    }
    if matches!(
        kind,
        Chart3DKind::Line | Chart3DKind::Area | Chart3DKind::Column | Chart3DKind::Surface
    ) {
        for (si, ser) in chart.series.iter().enumerate() {
            // Surface depth labels sit on the series axis (z), same slot rule
            // as 3D line/area/column series names.
            let z = if matches!(kind, Chart3DKind::Surface) {
                if n_ser <= 1 {
                    z_max * 0.5
                } else {
                    si as f64 / (n_ser as f64 - 1.0) * z_max
                }
            } else {
                let (z0, z1) = series_z(si, n_ser, z_max);
                (z0 + z1) * 0.5
            };
            let (x, y) = proj.project(x_max + x_max * 0.04, 0.0, z);
            draw_text(
                canvas,
                font,
                gdi,
                &ser.name,
                x,
                y - f64::from(label_px) * 0.4,
                label_px,
                LABEL_RGB,
            );
        }
    }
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
    let mut slices: Vec<(usize, f64, [u8; 3])> = Vec::new();
    let mut total = 0.0;
    for (i, v) in ser.values.iter().enumerate() {
        let Some(n) = *v else { continue };
        if !n.is_finite() || n <= 0.0 {
            continue;
        }
        total += n;
        let color = chart
            .point_colors
            .get(i)
            .and_then(|c| *c)
            .unwrap_or(chart.accents[i % 6]);
        slices.push((i, n, color));
    }
    if total <= 0.0 || slices.is_empty() {
        return Ok(());
    }
    let cx = viewport.x + viewport.w * 0.46;
    let cy = viewport.y + viewport.h * 0.52;
    let rx = viewport.w.min(viewport.h * 1.4) * 0.38;
    // Close-enough tilt from rotX; not a unique official ellipse lock.
    let ry = (rx * view.rot_x.to_radians().cos().abs()).max(rx * 0.25);
    let thick = rx * 0.22; // close-enough pie thickness
    let start0 = chart.first_slice_ang;
    // Side wall (front half) first.
    let mut ang = start0;
    for (_, n, color) in &slices {
        let sweep = *n / total * 360.0;
        let a0 = ang;
        let _a1 = ang + sweep;
        ang += sweep;
        // Sample the front-facing rim (degrees clockwise from up, matching 2D pie).
        let steps = ((sweep.abs() / 6.0).ceil() as usize).max(2);
        for s in 0..steps {
            let t0 = a0 + sweep * (s as f64 / steps as f64);
            let t1 = a0 + sweep * ((s + 1) as f64 / steps as f64);
            let (x0, y0) = pie_ellipse(cx, cy, rx, ry, t0);
            let (x1, y1) = pie_ellipse(cx, cy, rx, ry, t1);
            // Only draw sides that face the viewer (lower half of the ellipse).
            if (y0 + y1) * 0.5 < cy {
                continue;
            }
            let poly = [(x0, y0), (x1, y1), (x1, y1 + thick), (x0, y0 + thick)];
            canvas.fill_polygon(&poly, shade(*color, 0.68));
        }
    }
    // Top ellipse slices.
    ang = start0;
    for (_, n, color) in &slices {
        let sweep = *n / total * 360.0;
        let a0 = ang;
        let a1 = ang + sweep;
        ang += sweep;
        let mut poly = vec![(cx, cy)];
        let steps = ((sweep.abs() / 4.0).ceil() as usize).max(3);
        for s in 0..=steps {
            let t = a0 + (a1 - a0) * (s as f64 / steps as f64);
            poly.push(pie_ellipse(cx, cy, rx, ry, t));
        }
        canvas.fill_polygon(&poly, *color);
        canvas.stroke_segment(cx, cy, poly[1].0, poly[1].1, 1.0, shade(*color, 0.6));
        let last = *poly.last().unwrap();
        canvas.stroke_segment(cx, cy, last.0, last.1, 1.0, shade(*color, 0.6));
    }
    draw_pie_3d_value_labels(canvas, chart, cx, cy, rx, ry, font, gdi, label_px);
    Ok(())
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

fn draw_surface_legend(
    canvas: &mut Canvas,
    chart: &ColumnChart,
    font: Option<&Font>,
    gdi: Option<&super::super::chart_gdi::Face>,
    label_px: f32,
    scale: &axis::Scale,
    plot_r: i32,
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
    let box_s = canvas.dpi.scale_px(10) as f64;
    let x = f64::from(plot_r) + canvas.dpi.scale_f(8.0);
    let mut y = canvas.dpi.scale_f(36.0);
    for (i, (lo, hi)) in bands.iter().enumerate() {
        let mean = (*lo + *hi) * 0.5;
        let color = band_color(chart, scale, mean);
        canvas.fill_rect(
            x as i32,
            y as i32,
            (x + box_s) as i32,
            (y + box_s) as i32,
            color,
        );
        let label = format!(
            "{}-{}",
            fmt_tick_with(*lo, scale.tick_format),
            fmt_tick_with(*hi, scale.tick_format)
        );
        // Prefer compact integers for the official 0-20 style.
        let label =
            if step >= 1.0 && (*lo - lo.floor()).abs() < 1e-9 && (*hi - hi.floor()).abs() < 1e-9 {
                format!("{}-{}", *lo as i64, *hi as i64)
            } else {
                label
            };
        draw_text(
            canvas,
            font,
            gdi,
            &label,
            x + box_s + 4.0,
            y - 1.0,
            label_px,
            LABEL_RGB,
        );
        y += box_s + 6.0;
        let _ = i;
    }
}
