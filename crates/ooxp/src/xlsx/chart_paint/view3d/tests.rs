use super::*;

#[test]
fn line_ribbon_keeps_slopes_shared_edges_and_gaps() {
    let values = [
        Some(1.0),
        Some(4.0),
        Some(2.0),
        Some(2.0),
        None,
        Some(8.0),
        Some(9.0),
    ];
    let quads: Vec<_> = ribbon_segments(&values, (2.0, 3.0), |i, v| [i as f64, v]).collect();
    assert_eq!(quads.len(), 4);
    assert_eq!(
        quads[0],
        [
            [0.0, 1.0, 2.0],
            [1.0, 4.0, 2.0],
            [1.0, 4.0, 3.0],
            [0.0, 1.0, 3.0]
        ]
    );
    assert_eq!([quads[0][1], quads[0][2]], [quads[1][0], quads[1][3]]);
    assert_eq!(quads[1][1][1], 2.0);
    assert!(quads[2].iter().all(|p| p[1] == 2.0));
    assert_eq!(quads[3][0][0], 5.0);
}

#[test]
fn chart_height_and_depth_are_independent_and_use_slots() {
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 360.0,
        h: 180.0,
    };
    let view = View3D::default();
    let model = |v: &View3D, kind, n| Model::new(v, 150.0, kind, &rect, 3, n);
    let base = model(&view, Chart3DKind::ColumnClustered, 3);
    let higher = model(
        &View3D {
            h_percent: Some(100.0),
            ..view
        },
        Chart3DKind::ColumnClustered,
        3,
    );
    let deep = model(
        &View3D {
            depth_percent: 200.0,
            ..view
        },
        Chart3DKind::ColumnClustered,
        3,
    );
    assert_eq!(base.size[1], rect.h);
    assert_eq!(higher.size[1], rect.w);
    assert_eq!(higher.size[2], base.size[2]);
    assert_eq!(deep.size[2], base.size[2] * 2.0);
    assert_eq!(deep.size[..2], base.size[..2]);
    assert_eq!(base.depth_at(0), base.depth_at(2));
    assert!(base.band_at(0, 60.0, false).1 <= base.band_at(2, 60.0, false).0);
    let series = model(&view, Chart3DKind::Column, 3);
    assert!(series.depth_at(0).1 < series.depth_at(1).0);
    assert_eq!(
        series.band_at(0, 60.0, false),
        series.band_at(2, 60.0, false)
    );
}

#[test]
fn pie_ellipse_and_wall_use_the_same_perspective() {
    for (w, h) in [(450.0, 240.0), (150.0, 360.0)] {
        let viewport = Rect {
            x: 8.0,
            y: 30.0,
            w,
            h,
        };
        for (deg, perspective, expected, side) in [
            (0.0, 0.0, 0.002, 0.240),
            (15.0, 0.0, 0.259, 0.232),
            (15.0, 30.0, 0.207, 0.293),
            (30.0, 30.0, 0.465, 0.238),
            (45.0, 30.0, 0.687, 0.160),
            (90.0, 30.0, 1.0, 0.0),
        ] {
            let view = View3D {
                rot_x: deg,
                right_angle_axes: false,
                perspective,
                ..View3D::default()
            };
            let [cx, cy, rx, ry, thick] = pie_projection(&view, &viewport);
            assert!((ry / rx - expected).abs() < 0.001);
            assert!((thick / rx - side).abs() < 0.001);
            assert!(cx - rx > viewport.x && cx + rx < viewport.x + w);
            assert!(cy - ry > viewport.y && cy + ry + thick < viewport.y + h);
        }
        for angle in [0.0_f64, 15.0, 60.0, 90.0] {
            let view = View3D {
                rot_x: angle,
                right_angle_axes: false,
                perspective: 240.0,
                ..View3D::default()
            };
            assert!(pie_projection(&view, &viewport)
                .iter()
                .all(|v| v.is_finite()));
        }
    }
}

#[test]
fn surface_diagonal_follows_the_shallower_ridge() {
    assert_eq!(
        surface_triangles([1.0, 2.0, 3.0, 2.0]),
        [[0, 1, 3], [1, 2, 3]]
    );
    assert_eq!(
        surface_triangles([3.0, 2.0, 3.0, 4.0]),
        [[0, 1, 2], [0, 2, 3]]
    );
}

#[test]
fn automatic_3d_axis_rounds_outward_without_an_extra_interval() {
    let calc = |peak: f64, spec| {
        axis::scale_values_3d([Some(peak / 3.0), Some(peak)].into_iter(), spec, 10).unwrap()
    };
    for (peak, end, step) in [
        (8.0, 8.0, 1.0),
        (20.0, 20.0, 2.0),
        (24.0, 25.0, 5.0),
        (25.0, 25.0, 5.0),
        (29.0, 30.0, 5.0),
        (30.0, 30.0, 5.0),
        (31.0, 35.0, 5.0),
        (35.0, 35.0, 5.0),
        (40.0, 40.0, 5.0),
        (60.0, 60.0, 10.0),
        (95.0, 100.0, 10.0),
    ] {
        let s = calc(peak, axis::Spec::default());
        assert_eq!((s.min, s.max, s.major), (0.0, end, step), "{peak}");
    }
    let spec = axis::Spec {
        min: Some(5.0),
        max: Some(45.0),
        major: Some(10.0),
        ..axis::Spec::default()
    };
    let s = calc(30.0, spec);
    assert_eq!((s.min, s.max, s.major), (5.0, 45.0, 10.0));
    let s = axis::scale_values_3d(
        [Some(-30.0), Some(-10.0)].into_iter(),
        axis::Spec::default(),
        10,
    )
    .unwrap();
    assert_eq!((s.min, s.max, s.major), (-30.0, 0.0, 5.0));
    let s = axis::scale_values(
        [Some(10.0), Some(30.0)].into_iter(),
        axis::Spec::default(),
        10,
    )
    .unwrap();
    assert_eq!((s.max, s.major), (35.0, 5.0));
}

#[test]
fn face_lighting_follows_orientation_not_winding_or_band() {
    let light = [-0.6, 0.8, 0.0];
    let facing = [[0.0; 3], [1.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let away = [[0.0; 3], [1.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
    let bright = surface_light(facing, light);
    assert!(bright > surface_light(away, light) + 0.5);
    assert_eq!(
        bright,
        surface_light([facing[0], facing[2], facing[1]], light)
    );
    let (sin, cos) = pie_elevation(15.0);
    assert!(pie_light(sin, cos, Some((-0.6, 0.8))) > pie_light(sin, cos, Some((0.6, 0.8))));
    let (higher_sin, higher_cos) = pie_elevation(60.0);
    assert!(
        pie_light(sin, cos, Some((0.0, 1.0))) > pie_light(higher_sin, higher_cos, Some((0.0, 1.0)))
    );
    assert!(pie_light(1.0, 0.0, None) < pie_light(sin, cos, None));
}

#[test]
fn surface_key_light_turns_with_the_camera() {
    let viewport = Rect {
        x: 0.0,
        y: 0.0,
        w: 360.0,
        h: 220.0,
    };
    let view = View3D {
        rot_x: 15.0,
        rot_y: 20.0,
        right_angle_axes: false,
        ..View3D::default()
    };
    let opposite = View3D {
        rot_y: view.rot_y + 180.0,
        ..view
    };
    let a = Camera::fit(&view, [4.0, 2.0, 4.0], &viewport).surface_key_light();
    let b = Camera::fit(&opposite, [4.0, 2.0, 4.0], &viewport).surface_key_light();
    let left = [[0.0; 3], [1.0, 0.5, 0.0], [0.0, 0.0, 1.0]];
    let right = [[0.0; 3], [1.0, -0.5, 0.0], [0.0, 0.0, 1.0]];
    assert!(surface_light(right, a) > surface_light(left, a));
    assert!(surface_light(right, b) < surface_light(left, b));
}

#[test]
fn contour_keeps_planar_cells_uniform_and_relights_mirrored_slopes() {
    let plot = Rect {
        x: 0.0,
        y: 0.0,
        w: 360.0,
        h: 220.0,
    };
    let scale = axis::scale_values_3d([Some(6.0)].into_iter(), axis::Spec::default(), 10).unwrap();
    let view = View3D {
        rot_x: 90.0,
        rot_y: 0.0,
        right_angle_axes: false,
        ..View3D::default()
    };
    let normal = ContourLight::new(&view, &plot, &scale, 4, 4, false);
    let mirror = ContourLight::new(&view, &plot, &scale, 4, 4, true);
    let heights = [1.0, 3.0, 3.0, 1.0];
    let triangles = surface_triangles(heights);
    let a = normal.shades(heights, triangles);
    let b = mirror.shades(heights, triangles);
    assert!((a[0] - a[1]).abs() < 1e-12 && (b[0] - b[1]).abs() < 1e-12);
    assert!(a[0] + 0.25 < b[0]);
    let uneven = [3.0, 1.0, 3.0, 3.0];
    let c = normal.shades(uneven, surface_triangles(uneven));
    assert!((c[0] - c[1]).abs() > 0.05);
}

#[test]
fn surface_legend_centers_and_compacts_to_available_height() {
    assert_eq!(
        surface_legend_rows(10, 4, 396, 8, 14, 24),
        Some((88, 24, 10))
    );
    assert_eq!(
        surface_legend_rows(5, 4, 396, 8, 14, 24),
        Some((148, 24, 5))
    );
    assert_eq!(
        surface_legend_rows(10, 10, 70, 8, 12, 24),
        Some((10, 13, 5))
    );
    assert_eq!(surface_legend_rows(10, 10, 15, 8, 12, 24), None);
}
