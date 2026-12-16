//! Excel 线性气泡的自动轴留白。

use crate::xml::Element;

use super::{
    axis, bubble_axis_margin, bubble_envelope_span, expand_bubble_ends, nice_ceiling_span,
    read_chart, read_chart_hosted, render_chart_at, widest_bubble_radius, ChartHost, ColumnChart,
    RenderDpi, FALLBACK_ACCENTS,
};

fn chart_root(xml: &str) -> Element {
    crate::xml::parse(xml.as_bytes()).unwrap().root.clone()
}

fn read_excel(xml: &str) -> ColumnChart {
    read_chart(
        &chart_root(xml),
        FALLBACK_ACCENTS,
        None,
        "Sheet1",
        RenderDpi::DEFAULT,
    )
    .unwrap_or_else(|err| panic!("excel chart should read: {:?} {}", err.code(), err))
}

fn bubble_body(x_xml: &str, y_xml: &str, size_xml: &str, scale: &str, axis_extra: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
  <c:chart>
    <c:plotArea>
      <c:bubbleChart>
        <c:varyColors val="0"/>
        <c:ser>
          <c:idx val="0"/><c:order val="0"/><c:tx><c:v>S1</c:v></c:tx>
          <c:xVal>{x_xml}</c:xVal>
          <c:yVal>{y_xml}</c:yVal>
          <c:bubbleSize>{size_xml}</c:bubbleSize>
        </c:ser>
        <c:bubbleScale val="{scale}"/>
        <c:showNegBubbles val="0"/>
        <c:axId val="1"/><c:axId val="2"/>
      </c:bubbleChart>
      <c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/>{axis_extra}</c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/></c:valAx>
      <c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:majorTickMark val="out"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/></c:valAx>
    </c:plotArea>
    <c:legend><c:legendPos val="r"/></c:legend>
  </c:chart>
</c:chartSpace>"#
    )
}

fn str_lit(values: &[&str]) -> String {
    let pts: String = values
        .iter()
        .enumerate()
        .map(|(idx, value)| format!(r#"<c:pt idx="{idx}"><c:v>{value}</c:v></c:pt>"#))
        .collect();
    format!(
        r#"<c:strLit><c:ptCount val="{}"/>{pts}</c:strLit>"#,
        values.len()
    )
}

fn num_lit(values: &[Option<f64>]) -> String {
    let pts: String = values
        .iter()
        .enumerate()
        .filter_map(|(idx, value)| {
            value.map(|value| format!(r#"<c:pt idx="{idx}"><c:v>{value}</c:v></c:pt>"#))
        })
        .collect();
    format!(
        r#"<c:numLit><c:ptCount val="{}"/>{pts}</c:numLit>"#,
        values.len()
    )
}

fn scatter_with_x(x_xml: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart">
  <c:chart>
    <c:plotArea>
      <c:scatterChart>
        <c:scatterStyle val="lineMarker"/>
        <c:varyColors val="0"/>
        <c:ser>
          <c:idx val="0"/><c:order val="0"/><c:tx><c:v>S1</c:v></c:tx>
          <c:xVal>{x_xml}</c:xVal>
          <c:yVal>{}</c:yVal>
          <c:marker><c:symbol val="none"/></c:marker>
        </c:ser>
        <c:axId val="1"/><c:axId val="2"/>
      </c:scatterChart>
      <c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="b"/><c:crossAx val="2"/><c:crosses val="autoZero"/></c:valAx>
      <c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="l"/><c:crossAx val="1"/><c:crosses val="autoZero"/></c:valAx>
    </c:plotArea>
  </c:chart>
</c:chartSpace>"#,
        num_lit(&[Some(0.0), Some(4.0), Some(9.0)])
    )
}

#[test]
fn nice_ceiling_treats_six_seven_and_nine_alike() {
    assert_eq!(nice_ceiling_span(5.0), 5.0);
    assert_eq!(nice_ceiling_span(6.0), 10.0);
    assert_eq!(nice_ceiling_span(7.0), 10.0);
    assert_eq!(nice_ceiling_span(9.0), 10.0);
    assert_eq!(nice_ceiling_span(10.0), 10.0);
    assert_eq!(nice_ceiling_span(11.0), 20.0);
    assert_eq!(nice_ceiling_span(0.0), 0.0);
    assert_eq!(nice_ceiling_span(f64::NAN), 0.0);
    assert_eq!(nice_ceiling_span(f64::INFINITY), 0.0);
    let shared = bubble_axis_margin(nice_ceiling_span(6.0), 20.0, 220.0);
    assert_eq!(
        shared,
        bubble_axis_margin(nice_ceiling_span(7.0), 20.0, 220.0)
    );
    assert_eq!(
        shared,
        bubble_axis_margin(nice_ceiling_span(9.0), 20.0, 220.0)
    );
}

#[test]
fn margin_rejects_degenerate_geometry() {
    let margin = bubble_axis_margin(10.0, 24.0, 240.0).unwrap();
    assert!((margin - 10.0 * 24.0 / (240.0 - 48.0)).abs() < 1e-9);
    assert!(bubble_axis_margin(10.0, 0.0, 240.0).is_none());
    assert!(bubble_axis_margin(10.0, f64::NAN, 240.0).is_none());
    assert!(bubble_axis_margin(0.0, 24.0, 240.0).is_none());
    assert!(bubble_axis_margin(10.0, 30.0, 60.0).is_none());
    assert!(bubble_axis_margin(10.0, 40.0, 50.0).is_none());
    let original = vec![Some(1.0), Some(7.0)];
    assert_eq!(
        expand_bubble_ends(original.clone(), axis::Spec::default(), f64::NAN),
        original
    );
}

#[test]
fn widest_radius_ignores_zero_and_the_first_point() {
    assert_eq!(widest_bubble_radius(&[vec![0.0, 4.0], vec![1.5, 9.0]]), 9.0);
    assert_eq!(widest_bubble_radius(&[vec![0.0, f64::NAN, -3.0]]), 0.0);
}

#[test]
fn zero_size_coordinate_moves_the_raw_end() {
    let with_zero = vec![Some(1.0), Some(2.0), Some(7.0)];
    let without = vec![Some(2.0), Some(7.0)];
    let margin = bubble_axis_margin(10.0, 24.0, 239.0).unwrap();
    assert!(margin > 1.0 && margin < 2.0, "{margin}");
    let spec = axis::Spec::default();
    let kept = expand_bubble_ends(with_zero, spec, margin);
    let dropped = expand_bubble_ends(without, spec, margin);
    let kept_scale = axis::scale_values_tight(kept.into_iter(), spec, 7).unwrap();
    let dropped_scale = axis::scale_values_tight(dropped.into_iter(), spec, 7).unwrap();
    assert_eq!(
        (kept_scale.min, kept_scale.max, kept_scale.major),
        (-2.0, 10.0, 2.0)
    );
    assert_ne!(kept_scale.min, dropped_scale.min);
}

#[test]
fn primary_text_group_pads_both_axes_through_zero() {
    let xs: Vec<Option<f64>> = (1..=7).map(|value| Some(value as f64)).collect();
    let ys = [0.0, 4.0, 6.0, 9.0, 7.0, 5.0, 8.0].map(Some);
    assert_eq!(bubble_envelope_span(&xs), 10.0);
    assert_eq!(bubble_envelope_span(&ys), 10.0);
    let x_margin = bubble_axis_margin(10.0, 24.0, 239.0).unwrap();
    let y_margin = bubble_axis_margin(10.0, 24.0, 196.0).unwrap();
    let spec = axis::Spec::default();
    let x = axis::scale_values_tight(expand_bubble_ends(xs, spec, x_margin).into_iter(), spec, 7)
        .unwrap();
    let y = axis::scale_values_tight(expand_bubble_ends(ys, spec, y_margin).into_iter(), spec, 10)
        .unwrap();
    assert_eq!((x.min, x.max, x.major), (-2.0, 10.0, 2.0));
    assert_eq!((y.min, y.max, y.major), (-2.0, 12.0, 2.0));
    assert_eq!(x.crossing(), 0.0);
    assert_eq!(y.crossing(), 0.0);
}

#[test]
fn explicit_ends_major_and_cross_stay_put() {
    let spec = axis::Spec {
        min: Some(0.0),
        max: Some(16.0),
        major: Some(5.0),
        minor: Some(1.0),
        crosses_at: Some(4.0),
        ..axis::Spec::default()
    };
    let values = expand_bubble_ends([Some(1.0), Some(7.0)], spec, 4.0);
    assert_eq!(values, vec![Some(1.0), Some(7.0)]);
    let scale = axis::scale_values_tight(values.into_iter(), spec, 10).unwrap();
    assert_eq!(
        (scale.min, scale.max, scale.major, scale.minor),
        (0.0, 16.0, 5.0, 1.0)
    );
    assert_eq!(scale.crossing(), 4.0);
}

#[test]
fn tight_scale_skips_the_extra_edge_step() {
    let values = [Some(0.0), Some(9.6)];
    let spec = axis::Spec::default();
    let loose = axis::scale_values(values.into_iter(), spec, 10).unwrap();
    let tight = axis::scale_values_tight(values.into_iter(), spec, 10).unwrap();
    assert_eq!((tight.min, tight.max, tight.major), (0.0, 10.0, 1.0));
    assert_ne!(
        (loose.min, loose.max, loose.major),
        (tight.min, tight.max, tight.major)
    );
}

#[test]
fn text_x_on_excel_bubble_uses_one_based_positions() {
    let y = num_lit(&[
        Some(0.0),
        Some(4.0),
        Some(6.0),
        Some(9.0),
        Some(7.0),
        Some(5.0),
        Some(8.0),
    ]);
    let size = num_lit(&[
        Some(0.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
    ]);
    let text = bubble_body(
        &str_lit(&["X", "1", "2", "3", "4", "5", "6"]),
        &y,
        &size,
        "100",
        "",
    );
    let chart = read_excel(&text);
    assert_eq!(
        chart.series[0].x_values,
        (1..=7).map(|value| Some(value as f64)).collect::<Vec<_>>()
    );
    let numeric = bubble_body(
        &str_lit(&["1", "1", "2", "3", "4", "5", "6"]),
        &y,
        &size,
        "100",
        "",
    );
    let numeric = read_excel(&numeric);
    assert_eq!(
        numeric.series[0].x_values,
        vec![
            Some(1.0),
            Some(1.0),
            Some(2.0),
            Some(3.0),
            Some(4.0),
            Some(5.0),
            Some(6.0)
        ]
    );
}

#[test]
fn numeric_gap_does_not_become_positions() {
    let y = num_lit(&[Some(1.0), None, Some(4.0)]);
    let size = num_lit(&[Some(2.0), None, Some(3.0)]);
    let xml = bubble_body(
        &num_lit(&[Some(1.0), None, Some(8.0)]),
        &y,
        &size,
        "100",
        "",
    );
    let chart = read_excel(&xml);
    assert_eq!(chart.series[0].x_values, vec![Some(1.0), None, Some(8.0)]);
}

fn render_excel(xml: &str, width: u32, height: u32) -> (u32, u32, Vec<u8>) {
    let doc = crate::xml::parse(xml.as_bytes()).unwrap();
    let png = render_chart_at(
        &doc.root,
        width,
        height,
        FALLBACK_ACCENTS,
        None,
        ChartHost::Excel,
        None,
        "Sheet1",
        RenderDpi::DEFAULT,
    )
    .unwrap_or_else(|err| panic!("bubble should paint: {:?} {}", err.code(), err));
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    let stride = if info.color_type == png::ColorType::Rgba {
        4
    } else {
        3
    };
    let mut rgb = Vec::with_capacity((info.width * info.height * 3) as usize);
    for pixel in buf[..info.buffer_size()].chunks(stride) {
        rgb.extend_from_slice(&pixel[..3]);
    }
    (info.width, info.height, rgb)
}

fn vertical_axis_x(rgb: &[u8], width: u32, height: u32) -> u32 {
    let mut columns = vec![0_u32; width as usize];
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 3) as usize;
            let pixel = [rgb[i], rgb[i + 1], rgb[i + 2]];
            if pixel.iter().all(|channel| *channel < 40) {
                columns[x as usize] += 1;
            }
        }
    }
    columns
        .iter()
        .enumerate()
        .max_by_key(|(_, count)| *count)
        .map(|(x, _)| x as u32)
        .unwrap()
}

#[test]
fn painted_text_bubble_crosses_inside_once_the_radius_grows() {
    let y = num_lit(&[
        Some(0.0),
        Some(4.0),
        Some(6.0),
        Some(9.0),
        Some(7.0),
        Some(5.0),
        Some(8.0),
    ]);
    let sized = num_lit(&[
        Some(0.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
        Some(10.0),
    ]);
    let x = str_lit(&["X", "1", "2", "3", "4", "5", "6"]);
    let (width, height, rgb) = render_excel(&bubble_body(&x, &y, &sized, "200", ""), 480, 288);
    let axis = vertical_axis_x(&rgb, width, height);
    let (_, _, small_rgb) = render_excel(&bubble_body(&x, &y, &sized, "25", ""), 480, 288);
    let small_axis = vertical_axis_x(&small_rgb, width, height);
    assert!(
        small_axis < 48,
        "小半径应把纵轴留在左缘，axis x={small_axis}"
    );
    assert!(
        axis > small_axis + 12 && axis < width / 2,
        "半径变大后零点应移入图内，axis x={axis}，small x={small_axis}"
    );
}

#[test]
fn scatter_and_embedded_bubble_keep_numeric_text() {
    let x = str_lit(&["X", "10", "20"]);
    let scatter = read_excel(&scatter_with_x(&x));
    assert_eq!(
        scatter.series[0].x_values,
        vec![None, Some(10.0), Some(20.0)]
    );
    let y = num_lit(&[Some(0.0), Some(4.0), Some(9.0)]);
    let size = num_lit(&[Some(0.0), Some(10.0), Some(10.0)]);
    let bubble = bubble_body(&x, &y, &size, "100", "");
    for host in [ChartHost::Slide, ChartHost::Excel] {
        let embedded = read_chart_hosted(
            &chart_root(&bubble),
            FALLBACK_ACCENTS,
            None,
            "Sheet1",
            RenderDpi::DEFAULT,
            host,
            false,
        )
        .unwrap();
        assert_eq!(
            embedded.series[0].x_values,
            vec![None, Some(10.0), Some(20.0)]
        );
    }
}
