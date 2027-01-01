use super::*;

fn office_theme(dk1: &str, accent2: &str) -> Vec<u8> {
    format!(
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
  <a:themeElements>
    <a:clrScheme name="Office">
      <a:dk1><a:srgbClr val="{dk1}"/></a:dk1>
      <a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="44546A"/></a:dk2>
      <a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>
      <a:accent1><a:srgbClr val="4472C4"/></a:accent1>
      <a:accent2><a:srgbClr val="{accent2}"/></a:accent2>
      <a:accent3><a:srgbClr val="A5A5A5"/></a:accent3>
      <a:accent4><a:srgbClr val="FFC000"/></a:accent4>
      <a:accent5><a:srgbClr val="5B9BD5"/></a:accent5>
      <a:accent6><a:srgbClr val="70AD47"/></a:accent6>
      <a:hlink><a:srgbClr val="0563C1"/></a:hlink>
      <a:folHlink><a:srgbClr val="954F72"/></a:folHlink>
    </a:clrScheme>
  </a:themeElements>
</a:theme>"#
    )
    .into_bytes()
}

fn native_grid() -> Element {
    grid_with_lum_mod("15000")
}

fn grid_with_lum_mod(lum_mod: &str) -> Element {
    let xml = format!(
        r#"<c:majorGridlines xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
  <c:spPr>
    <a:ln w="9525" cap="flat" cmpd="sng" algn="ctr">
      <a:solidFill>
        <a:schemeClr val="tx1"><a:lumMod val="{lum_mod}"/><a:lumOff val="85000"/></a:schemeClr>
      </a:solidFill>
      <a:round/>
    </a:ln>
  </c:spPr>
</c:majorGridlines>"#,
    );
    crate::xml::parse(xml.as_bytes()).unwrap().take_root()
}

fn tint(rgb: [u8; 3]) -> [u8; 3] {
    rgb.map(|c| (f64::from(c) * 0.15 + 255.0 * 0.85).round() as u8)
}

#[test]
fn native_tx1_grid_uses_dk1_then_lum_transforms() {
    let theme = slide_chart_grid_theme(
        &office_theme("000000", "ED7D31"),
        SlideChartColorMap::default(),
    )
    .unwrap();
    let line = read_slide_clustered_column_val_grid_line(&native_grid(), Some(&theme)).unwrap();
    assert_eq!(line.color, tint([0, 0, 0]));
    assert_eq!(line.color, [0xD9, 0xD9, 0xD9]);
}

#[test]
fn mapped_tx1_reads_accent2_from_the_same_scheme() {
    let map = SlideChartColorMap::from_attrs([("tx1", "accent2")]);
    let theme = slide_chart_grid_theme(&office_theme("000000", "ED7D31"), map).unwrap();
    let line = read_slide_clustered_column_val_grid_line(&native_grid(), Some(&theme)).unwrap();
    assert_eq!(line.color, tint([0xED, 0x7D, 0x31]));
    assert_eq!(line.color, [0xFC, 0xEC, 0xE0]);
}

#[test]
fn linked_override_scheme_recolors_tx1() {
    let theme = slide_chart_grid_theme(
        &office_theme("FF0000", "00FF00"),
        SlideChartColorMap::default(),
    )
    .unwrap();
    let line = read_slide_clustered_column_val_grid_line(&native_grid(), Some(&theme)).unwrap();
    assert_eq!(line.color, tint([0xFF, 0x00, 0x00]));
    assert_eq!(line.color, [0xFF, 0xD9, 0xD9]);
}

#[test]
fn incomplete_scheme_does_not_build_grid_theme() {
    let xml = br#"<a:clrScheme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
      <a:dk1><a:srgbClr val="FF0000"/></a:dk1>
    </a:clrScheme>"#;
    assert!(slide_chart_grid_theme(xml, SlideChartColorMap::default()).is_none());
}

#[test]
fn old_bar_outline_reader_still_rejects_native_grid_encoding() {
    assert!(read_slide_explicit_frame_line(&native_grid()).is_none());
}

#[test]
fn missing_theme_does_not_invent_a_grid_color() {
    assert!(read_slide_clustered_column_val_grid_line(&native_grid(), None).is_none());
}

#[test]
fn malformed_lum_mod_does_not_invent_a_grid_color() {
    let theme = slide_chart_grid_theme(
        &office_theme("000000", "ED7D31"),
        SlideChartColorMap::default(),
    )
    .unwrap();
    assert!(
        read_slide_clustered_column_val_grid_line(&grid_with_lum_mod("NaN"), Some(&theme))
            .is_none()
    );
}
