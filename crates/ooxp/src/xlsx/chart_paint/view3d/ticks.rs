use super::*;

// 轴外侧的方向由标注所在一侧确定，刻线与屏幕上的轴边垂直。
fn outward(a: (f64, f64), b: (f64, f64), side: [f64; 2]) -> Option<[f64; 2]> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        return None;
    }
    let sign = if -dy * side[0] + dx * side[1] < 0.0 {
        -1.0
    } else {
        1.0
    };
    Some([-sign * dy / length, sign * dx / length])
}

fn arms(dpi: RenderDpi, mark: TickMark, minor: bool) -> (f64, f64) {
    let n = dpi.scale_px(if minor { 2 } else { 4 });
    let (out, inside) = mark.arms(n, n);
    (f64::from(out), f64::from(inside))
}

pub(super) fn label_gap(dpi: RenderDpi, marks: AxisTicks) -> f64 {
    let out = arms(dpi, marks.major, false)
        .0
        .max(arms(dpi, marks.minor, true).0);
    dpi.scale_f(3.0).max(out + dpi.scale_f(1.0))
}

fn stroke(
    canvas: &mut Canvas,
    (x, y): (f64, f64),
    [nx, ny]: [f64; 2],
    mark: TickMark,
    minor: bool,
    color: [u8; 3],
) {
    if mark == TickMark::None {
        return;
    }
    let (out, inside) = arms(canvas.dpi, mark, minor);
    canvas.stroke_segment(
        x - nx * inside,
        y - ny * inside,
        x + nx * out,
        y + ny * out,
        canvas.dpi.scale_f(1.0),
        color,
    );
}

fn minor_values(scale: &axis::Scale) -> impl Iterator<Item = f64> + '_ {
    tick_values(scale.min, scale.max, scale.minor)
        .into_iter()
        .filter(|&v| {
            let major_index = (v - scale.min) / scale.major;
            (major_index - major_index.round()).abs() > 1e-8
        })
}

fn category_marks(
    count: usize,
    extent: f64,
    at_ends: bool,
    minor: bool,
) -> impl Iterator<Item = f64> {
    let intervals = if at_ends {
        count.saturating_sub(1)
    } else {
        count
    };
    let n = if minor { intervals } else { intervals + 1 };
    (0..n).map(move |i| {
        if intervals == 0 {
            extent * 0.5
        } else {
            (i as f64 + if minor { 0.5 } else { 0.0 }) * extent / intervals as f64
        }
    })
}

pub(super) fn draw(
    canvas: &mut Canvas,
    camera: &Camera,
    model: &Model,
    edges: &PlotEdges,
    chart: &ColumnChart,
    scale: &axis::Scale,
) {
    let [w, h, _] = model.size;
    let bar = Model::is_bar(model.kind);
    if !scale.deleted {
        let extent = if bar { w } else { h };
        let point = |p| {
            if bar {
                camera.project([p, edges.value_y, edges.back_z])
            } else {
                camera.project([edges.side_x, p, edges.front_z])
            }
        };
        let side = if bar {
            [0.0, if edges.value_y == 0.0 { 1.0 } else { -1.0 }]
        } else {
            [if edges.side_x == 0.0 { -1.0 } else { 1.0 }, 0.0]
        };
        let marks = chart.val_ticks.y;
        let color = chart
            .val_axis_line
            .as_ref()
            .map_or(AXIS_INK, |line| line.color);
        if let Some(normal) = outward(point(0.0), point(extent), side) {
            if marks.minor != TickMark::None {
                for v in minor_values(scale) {
                    stroke(
                        canvas,
                        point(map_value(scale, v, extent)),
                        normal,
                        marks.minor,
                        true,
                        color,
                    );
                }
            }
            if marks.major != TickMark::None {
                for v in tick_values(scale.min, scale.max, scale.major) {
                    stroke(
                        canvas,
                        point(map_value(scale, v, extent)),
                        normal,
                        marks.major,
                        false,
                        color,
                    );
                }
            }
        }
    }
    if !chart.cat_ax_deleted {
        let at_ends = model.categories_at_ends(chart);
        let extent = if bar { h } else { w };
        let point = |p| {
            if bar {
                camera.project([map_value(scale, scale.crossing(), w), p, edges.front_z])
            } else {
                camera.project([p, map_value(scale, scale.crossing(), h), edges.front_z])
            }
        };
        let side = if bar { [-1.0, 0.0] } else { [0.0, 1.0] };
        let color = chart
            .cat_axis_line
            .as_ref()
            .map_or(AXIS_INK, |line| line.color);
        if let Some(normal) = outward(point(0.0), point(extent), side) {
            for (minor, mark) in [
                (true, chart.cat_ticks.minor),
                (false, chart.cat_ticks.major),
            ] {
                if mark != TickMark::None {
                    for p in category_marks(model.categories, extent, at_ends, minor) {
                        stroke(canvas, point(p), normal, mark, minor, color);
                    }
                }
            }
        }
    }
    if let Some(axis) = model.series_axis(chart) {
        let d = model.size[2];
        let point = |z| camera.project(edges.series_point(w, z));
        let side = [if edges.side_x == 0.0 { 1.0 } else { -1.0 }, 0.0];
        if let Some(normal) = outward(point(0.0), point(d), side) {
            for (minor, mark) in [(true, axis.ticks.minor), (false, axis.ticks.major)] {
                if mark != TickMark::None {
                    for z in
                        category_marks(model.series, d, model.kind == Chart3DKind::Surface, minor)
                    {
                        stroke(canvas, point(z), normal, mark, minor, AXIS_INK);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_marks_follow_boundaries_or_category_points() {
        let values = |at_ends, minor| category_marks(3, 60.0, at_ends, minor).collect::<Vec<_>>();
        assert_eq!(values(false, false), [0.0, 20.0, 40.0, 60.0]);
        assert_eq!(values(false, true), [10.0, 30.0, 50.0]);
        assert_eq!(values(true, false), [0.0, 30.0, 60.0]);
        assert_eq!(values(true, true), [15.0, 45.0]);
    }

    #[test]
    fn custom_minor_unit_skips_overlapping_major_marks() {
        let scale = axis::scale_values_3d(
            [Some(6.0)].into_iter(),
            axis::Spec {
                min: Some(0.0),
                max: Some(6.0),
                major: Some(3.0),
                minor: Some(1.5),
                ..axis::Spec::default()
            },
            10,
        )
        .unwrap();
        assert_eq!(minor_values(&scale).collect::<Vec<_>>(), [1.5, 4.5]);
    }

    #[test]
    fn tick_normal_stays_on_label_side_when_axis_flips() {
        let left = [-1.0, 0.0];
        let right = [1.0, 0.0];
        assert_eq!(outward((0.0, 0.0), (0.0, -20.0), left), Some(left));
        assert_eq!(outward((0.0, 0.0), (0.0, -20.0), right), Some(right));
        assert_eq!(outward((0.0, 0.0), (0.0, 20.0), left), Some(left));
        assert_eq!(outward((0.0, 0.0), (0.0, 0.0), left), None);
    }
}
