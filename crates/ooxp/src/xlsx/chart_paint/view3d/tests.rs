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
