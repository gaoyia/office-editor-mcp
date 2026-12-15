//! Value-axis tick marks on scatter and radar (ECMA ST_TickMark; omitted is
//! cross). Checked against official Excel Chart.Export variants.

use std::io::Cursor;

use crate::xlsx::RenderDpi;

use super::{render_chart_at, theme_accents, ChartHost, TickMark, ValTicks};

fn scatter(x_ticks: &str, y_ticks: &str) -> String {
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:scatterChart><c:scatterStyle val="lineMarker"/><c:ser><c:order val="0"/><c:spPr><a:ln xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker><c:xVal><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>1</c:v></c:pt><c:pt idx="1"><c:v>6</c:v></c:pt></c:numLit></c:xVal><c:yVal><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>9</c:v></c:pt></c:numLit></c:yVal></c:ser><c:axId val="1"/><c:axId val="2"/></c:scatterChart><c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{x_ticks}<c:crossAx val="2"/><c:crosses val="autoZero"/></c:valAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>{y_ticks}<c:crossAx val="1"/><c:crosses val="autoZero"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn plot(xml: &str) -> crate::xml::Document {
    crate::xml::parse(xml.as_bytes()).unwrap()
}

fn ticks_of(xml: &str) -> ValTicks {
    let doc = plot(xml);
    let area = doc
        .root
        .child_by_local("chart")
        .and_then(|c| c.child_by_local("plotArea"))
        .unwrap();
    ValTicks::of_plot(area)
}

fn dark(xml: &str) -> usize {
    let doc = plot(xml);
    let png = render_chart_at(
        &doc.root,
        576,
        336,
        theme_accents(None),
        None,
        ChartHost::Excel,
        None,
        "",
        RenderDpi::DEFAULT,
    )
    .unwrap();
    let decoder = png::Decoder::new(Cursor::new(png));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).unwrap();
    let step = match frame.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => panic!("unexpected color type"),
    };
    buf[..frame.buffer_size()]
        .chunks(step)
        .filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 200)
        .count()
}

#[test]
fn omitted_tick_marks_are_cross() {
    let t = ticks_of(&scatter("", ""));
    assert_eq!(t.x.major, TickMark::Cross);
    assert_eq!(t.x.minor, TickMark::Cross);
    assert_eq!(t.y.major, TickMark::Cross);
    assert_eq!(t.y.minor, TickMark::Cross);
    let t = ticks_of(&scatter(
        r#"<c:majorTickMark val="in"/><c:minorTickMark val="none"/>"#,
        r#"<c:majorTickMark val="out"/><c:minorTickMark val="in"/>"#,
    ));
    assert_eq!((t.x.major, t.x.minor), (TickMark::In, TickMark::None));
    assert_eq!((t.y.major, t.y.minor), (TickMark::Out, TickMark::In));
}

#[test]
fn scatter_tick_marks_follow_the_axis_elements() {
    let none = r#"<c:majorTickMark val="none"/><c:minorTickMark val="none"/>"#;
    let out_none = r#"<c:majorTickMark val="out"/><c:minorTickMark val="none"/>"#;
    let bare = dark(&scatter(none, none));
    let excel_ui = dark(&scatter(out_none, out_none));
    let omitted = dark(&scatter("", ""));
    assert!(bare < excel_ui, "out majors add ink: {bare} vs {excel_ui}");
    assert!(
        excel_ui < omitted,
        "omitted = cross majors and minors: {excel_ui} vs {omitted}"
    );
}

#[test]
fn radar_minor_tick_marks_hatch_every_spoke() {
    let radar = |val_ticks: &str| {
        format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:radarChart><c:radarStyle val="marker"/><c:ser><c:order val="0"/><c:marker><c:symbol val="none"/></c:marker><c:cat><c:strLit><c:ptCount val="5"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt><c:pt idx="2"><c:v>C</c:v></c:pt><c:pt idx="3"><c:v>D</c:v></c:pt><c:pt idx="4"><c:v>E</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="5"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>7</c:v></c:pt><c:pt idx="2"><c:v>4</c:v></c:pt><c:pt idx="3"><c:v>9</c:v></c:pt><c:pt idx="4"><c:v>6</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:radarChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/>{val_ticks}<c:crossAx val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
        )
    };
    let lone = ticks_of(&radar(""));
    assert_eq!(lone.y.minor, TickMark::Cross);
    let plain = dark(&radar(
        r#"<c:majorTickMark val="out"/><c:minorTickMark val="none"/>"#,
    ));
    let hatched = dark(&radar(""));
    assert!(
        hatched > plain + 100,
        "minor cross hatches spokes: {plain} vs {hatched}"
    );
}
