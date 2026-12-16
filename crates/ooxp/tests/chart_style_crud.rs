//! 第 3 项：折线 marker / 散点 scatterStyle / 雷达 radarStyle / 气泡 bubble3D 增改查。渲染不在本项。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode};
use serde_json::{json, Value};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-chart-style-crud");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tmp(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    tmp_dir().join(format!("{tag}-{n}"))
}

fn create_xlsx(tag: &str) -> PathBuf {
    let path = tmp(tag).with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": 1 }] }] }
    })
    .to_string())
    .unwrap();
    path
}

fn create_docx(tag: &str) -> PathBuf {
    let path = tmp(tag).with_extension("docx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "chart" }] }] }
    })
    .to_string())
    .unwrap();
    path
}

fn create_pptx(tag: &str) -> PathBuf {
    let path = tmp(tag).with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "t" }] }] }
    })
    .to_string())
    .unwrap();
    path
}

fn apply(src: &Path, out: &Path, ops: Value) {
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops,
    })
    .to_string())
    .unwrap();
}

fn apply_err(src: &Path, out: &Path, ops: Value) -> ooxp::Error {
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops,
    })
    .to_string())
    .unwrap_err()
}

fn inspect_xlsx_charts(path: &Path) -> Value {
    let ooxp::RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": { "charts": true }
    })
    .to_string())
    .unwrap() else {
        panic!("expected inspect")
    };
    tree["sheets"][0]["charts"].clone()
}

fn inspect_docx_charts(path: &Path) -> Value {
    let ooxp::RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": { "charts": true }
    })
    .to_string())
    .unwrap() else {
        panic!("expected inspect")
    };
    tree["charts"].clone()
}

fn inspect_pptx_charts(path: &Path) -> Value {
    let ooxp::RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": { "charts": true }
    })
    .to_string())
    .unwrap() else {
        panic!("expected inspect")
    };
    tree["slides"][0]["charts"].clone()
}

fn chart_xml(path: &Path) -> String {
    use std::io::Read;
    let file = std::fs::File::open(path).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let name = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().to_string())
        .find(|n| {
            n.contains("charts/chart")
                && n.ends_with(".xml")
                && !n.contains("colors")
                && !n.contains("style")
        })
        .expect("chart part");
    let mut part = zip.by_name(&name).unwrap();
    let mut s = String::new();
    part.read_to_string(&mut s).unwrap();
    s
}

fn cat_series() -> Value {
    json!([
        { "name": "S1", "categories": ["A", "B", "C"], "values": [1, 2, 3] },
        { "name": "S2", "values": [4, 5, 6] }
    ])
}

fn xy_series() -> Value {
    json!([{ "name": "S1", "categories": [1, 2, 3], "values": [10, 20, 15] }])
}

fn bubble_series() -> Value {
    json!([{
        "name": "S1",
        "categories": [1, 2, 3],
        "values": [10, 20, 15],
        "sizes": [5, 8, 6]
    }])
}

fn assert_line_marker_xml(xml: &str, marker: bool) {
    let none = xml.contains(r#"symbol val="none""#) || xml.contains(r#"symbol val='none'"#);
    if marker {
        assert!(!none, "expected markers (no symbol=none): {xml}");
    } else {
        assert!(none, "expected symbol=none: {xml}");
    }
}

fn assert_scatter_xml(xml: &str, style: &str) {
    assert!(xml.contains("scatterChart"), "missing scatterChart");
    match style {
        "marker" => {
            assert!(
                xml.contains(r#"scatterStyle val="lineMarker""#),
                "marker-only still writes lineMarker: {xml}"
            );
            assert!(xml.contains("noFill"), "marker-only needs ln noFill: {xml}");
            assert!(
                !xml.contains(r#"symbol val="none""#),
                "marker-only should show markers"
            );
            assert!(xml.contains(r#"smooth val="0""#), "marker-only smooth=0");
        }
        "lineMarker" => {
            assert!(xml.contains(r#"scatterStyle val="lineMarker""#));
            assert!(!xml.contains("noFill") || !xml.contains(r#"<a:noFill/>"#));
            // may still have other fills; ensure not marker-none
            assert!(!xml.contains(r#"symbol val="none""#));
            assert!(xml.contains(r#"smooth val="0""#));
        }
        "line" => {
            assert!(xml.contains(r#"scatterStyle val="lineMarker""#));
            assert!(xml.contains(r#"symbol val="none""#));
            assert!(xml.contains(r#"smooth val="0""#));
            assert!(
                !xml.contains(r#"<a:noFill/>"#),
                "line style should draw lines"
            );
        }
        "smoothMarker" => {
            assert!(xml.contains(r#"scatterStyle val="smoothMarker""#));
            assert!(!xml.contains(r#"symbol val="none""#));
            assert!(xml.contains(r#"smooth val="1""#));
        }
        "smooth" => {
            assert!(xml.contains(r#"scatterStyle val="smoothMarker""#));
            assert!(xml.contains(r#"symbol val="none""#));
            assert!(xml.contains(r#"smooth val="1""#));
        }
        _ => panic!("unknown style {style}"),
    }
}

fn assert_radar_xml(xml: &str, style: &str) {
    assert!(xml.contains("radarChart"), "missing radarChart");
    match style {
        "standard" => {
            assert!(xml.contains(r#"radarStyle val="marker""#));
            assert!(xml.contains(r#"symbol val="none""#));
        }
        "marker" => {
            assert!(xml.contains(r#"radarStyle val="marker""#));
            assert!(!xml.contains(r#"symbol val="none""#));
        }
        "filled" => {
            assert!(xml.contains(r#"radarStyle val="filled""#));
        }
        _ => panic!("unknown radar {style}"),
    }
}

fn assert_bubble_xml(xml: &str, bubble3d: bool) {
    assert!(xml.contains("bubbleChart"));
    let want = if bubble3d {
        r#"bubble3D val="1""#
    } else {
        r#"bubble3D val="0""#
    };
    assert!(xml.contains(want), "missing {want}: {xml}");
}

#[test]
fn xlsx_insert_style_subtypes() {
    // line marker true/false + stacked with markers
    for (marker, grouping, tag) in [
        (true, None, "line-mark"),
        (false, None, "line-none"),
        (true, Some("stacked"), "line-mark-stack"),
        (true, Some("percentStacked"), "line-mark-pct"),
        (false, Some("stacked"), "line-none-stack"),
    ] {
        let src = create_xlsx(tag);
        let out = tmp(&format!("{tag}-out")).with_extension("xlsx");
        let mut op = json!({
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "line",
            "marker": marker,
            "series": cat_series(),
            "from": "A10",
            "dataFrom": "A20",
        });
        if let Some(g) = grouping {
            op["grouping"] = json!(g);
        }
        apply(&src, &out, json!([op]));
        let xml = chart_xml(&out);
        assert_line_marker_xml(&xml, marker);
        let charts = inspect_xlsx_charts(&out);
        assert_eq!(charts[0]["type"], "line");
        assert_eq!(charts[0]["marker"], marker);
        if let Some(g) = grouping {
            assert_eq!(charts[0]["grouping"], g);
        }
    }

    for style in ["marker", "lineMarker", "line", "smoothMarker", "smooth"] {
        let src = create_xlsx(style);
        let out = tmp(&format!("sc-{style}")).with_extension("xlsx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "sheet:Sheet1",
                "type": "scatter",
                "scatterStyle": style,
                "series": xy_series(),
                "from": "A10",
                "dataFrom": "A20",
            }]),
        );
        let xml = chart_xml(&out);
        assert_scatter_xml(&xml, style);
        let charts = inspect_xlsx_charts(&out);
        assert_eq!(charts[0]["scatterStyle"], style);
    }

    for style in ["standard", "marker", "filled"] {
        let src = create_xlsx(style);
        let out = tmp(&format!("rd-{style}")).with_extension("xlsx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "sheet:Sheet1",
                "type": "radar",
                "radarStyle": style,
                "series": cat_series(),
                "from": "A10",
                "dataFrom": "A20",
            }]),
        );
        let xml = chart_xml(&out);
        assert_radar_xml(&xml, style);
        let charts = inspect_xlsx_charts(&out);
        assert_eq!(charts[0]["radarStyle"], style);
    }

    for on in [false, true] {
        let src = create_xlsx("bub");
        let out = tmp(&format!("bub-{on}")).with_extension("xlsx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "sheet:Sheet1",
                "type": "bubble",
                "bubble3D": on,
                "series": bubble_series(),
                "from": "A10",
                "dataFrom": "A20",
            }]),
        );
        let xml = chart_xml(&out);
        assert_bubble_xml(&xml, on);
        let charts = inspect_xlsx_charts(&out);
        assert_eq!(charts[0]["bubble3D"], on);
    }
}

#[test]
fn xlsx_set_chart_type_styles() {
    let src = create_xlsx("set");
    let mid = tmp("set-mid").with_extension("xlsx");
    apply(
        &src,
        &mid,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "series": cat_series(),
            "from": "A10",
            "dataFrom": "A20",
        }]),
    );
    let charts = inspect_xlsx_charts(&mid);
    let id = charts[0]["id"].as_str().unwrap().to_string();

    let out = tmp("set-line").with_extension("xlsx");
    apply(
        &mid,
        &out,
        json!([{ "op": "setChartType", "id": id, "type": "line", "marker": false }]),
    );
    assert_line_marker_xml(&chart_xml(&out), false);
    assert_eq!(inspect_xlsx_charts(&out)[0]["marker"], false);

    let out2 = tmp("set-sc").with_extension("xlsx");
    apply(
        &out,
        &out2,
        json!([{ "op": "setChartType", "id": id, "type": "scatter", "scatterStyle": "smooth" }]),
    );
    assert_scatter_xml(&chart_xml(&out2), "smooth");
    assert_eq!(inspect_xlsx_charts(&out2)[0]["scatterStyle"], "smooth");

    let out3 = tmp("set-rd").with_extension("xlsx");
    apply(
        &mid,
        &out3,
        json!([{ "op": "setChartType", "id": id, "type": "radar", "radarStyle": "filled" }]),
    );
    assert_radar_xml(&chart_xml(&out3), "filled");
    assert_eq!(inspect_xlsx_charts(&out3)[0]["radarStyle"], "filled");
}

#[test]
fn xlsx_reject_style_on_wrong_type() {
    let src = create_xlsx("bad");
    let out = tmp("bad-out").with_extension("xlsx");
    let e = apply_err(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "marker": false,
            "series": cat_series(),
        }]),
    );
    assert_eq!(e.code(), ErrorCode::InvalidField);

    let e = apply_err(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "line",
            "scatterStyle": "marker",
            "series": cat_series(),
        }]),
    );
    assert_eq!(e.code(), ErrorCode::InvalidField);

    let e = apply_err(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "radarStyle": "filled",
            "series": cat_series(),
        }]),
    );
    assert_eq!(e.code(), ErrorCode::InvalidField);

    let e = apply_err(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "bubble3D": true,
            "series": cat_series(),
        }]),
    );
    assert_eq!(e.code(), ErrorCode::InvalidField);
}

#[test]
fn docx_insert_style_subtypes() {
    // create-embedded charts（与第 2 项相同，避免 paragraph id 前缀差异）
    for (marker, tag) in [(true, "d-line-m"), (false, "d-line-n")] {
        let out = tmp(&format!("{tag}-out")).with_extension("docx");
        run(&json!({
            "schemaVersion": 1,
            "action": "create",
            "path": out.to_string_lossy(),
            "document": {
                "paragraphs": [{
                    "text": "hello",
                    "charts": [{
                        "type": "line",
                        "marker": marker,
                        "series": cat_series()
                    }]
                }]
            }
        })
        .to_string())
        .unwrap();
        assert_line_marker_xml(&chart_xml(&out), marker);
        assert_eq!(inspect_docx_charts(&out)[0]["marker"], marker);
    }
    for style in ["marker", "lineMarker", "line", "smoothMarker", "smooth"] {
        let out = tmp(&format!("d-sc-{style}")).with_extension("docx");
        run(&json!({
            "schemaVersion": 1,
            "action": "create",
            "path": out.to_string_lossy(),
            "document": {
                "paragraphs": [{
                    "text": "hello",
                    "charts": [{
                        "type": "scatter",
                        "scatterStyle": style,
                        "series": xy_series()
                    }]
                }]
            }
        })
        .to_string())
        .unwrap();
        assert_scatter_xml(&chart_xml(&out), style);
        assert_eq!(inspect_docx_charts(&out)[0]["scatterStyle"], style);
    }
    for style in ["standard", "marker", "filled"] {
        let out = tmp(&format!("d-rd-{style}")).with_extension("docx");
        run(&json!({
            "schemaVersion": 1,
            "action": "create",
            "path": out.to_string_lossy(),
            "document": {
                "paragraphs": [{
                    "text": "hello",
                    "charts": [{
                        "type": "radar",
                        "radarStyle": style,
                        "series": cat_series()
                    }]
                }]
            }
        })
        .to_string())
        .unwrap();
        assert_radar_xml(&chart_xml(&out), style);
        assert_eq!(inspect_docx_charts(&out)[0]["radarStyle"], style);
    }
    for on in [false, true] {
        let out = tmp(&format!("d-bub-{on}")).with_extension("docx");
        run(&json!({
            "schemaVersion": 1,
            "action": "create",
            "path": out.to_string_lossy(),
            "document": {
                "paragraphs": [{
                    "text": "hello",
                    "charts": [{
                        "type": "bubble",
                        "bubble3D": on,
                        "series": bubble_series()
                    }]
                }]
            }
        })
        .to_string())
        .unwrap();
        assert_bubble_xml(&chart_xml(&out), on);
        assert_eq!(inspect_docx_charts(&out)[0]["bubble3D"], on);
    }
}

#[test]
fn pptx_insert_style_subtypes() {
    for (marker, tag) in [(true, "p-line-m"), (false, "p-line-n")] {
        let src = create_pptx(tag);
        let out = tmp(&format!("{tag}-out")).with_extension("pptx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "slide:1",
                "type": "line",
                "marker": marker,
                "series": cat_series(),
            }]),
        );
        assert_line_marker_xml(&chart_xml(&out), marker);
        assert_eq!(inspect_pptx_charts(&out)[0]["marker"], marker);
    }
    for style in ["marker", "lineMarker", "line", "smoothMarker", "smooth"] {
        let src = create_pptx(style);
        let out = tmp(&format!("p-sc-{style}")).with_extension("pptx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "slide:1",
                "type": "scatter",
                "scatterStyle": style,
                "series": xy_series(),
            }]),
        );
        assert_scatter_xml(&chart_xml(&out), style);
        assert_eq!(inspect_pptx_charts(&out)[0]["scatterStyle"], style);
    }
    for style in ["standard", "marker", "filled"] {
        let src = create_pptx(style);
        let out = tmp(&format!("p-rd-{style}")).with_extension("pptx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "slide:1",
                "type": "radar",
                "radarStyle": style,
                "series": cat_series(),
            }]),
        );
        assert_radar_xml(&chart_xml(&out), style);
        assert_eq!(inspect_pptx_charts(&out)[0]["radarStyle"], style);
    }
    for on in [false, true] {
        let src = create_pptx("bub");
        let out = tmp(&format!("p-bub-{on}")).with_extension("pptx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "slide:1",
                "type": "bubble",
                "bubble3D": on,
                "series": bubble_series(),
            }]),
        );
        assert_bubble_xml(&chart_xml(&out), on);
        assert_eq!(inspect_pptx_charts(&out)[0]["bubble3D"], on);
    }
}

#[test]
fn xlsx_default_scatter_radar_match_excel() {
    let src = create_xlsx("def");
    let out = tmp("def-sc").with_extension("xlsx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "scatter",
            "series": xy_series(),
            "from": "A10",
            "dataFrom": "A20",
        }]),
    );
    assert_scatter_xml(&chart_xml(&out), "marker");
    assert_eq!(inspect_xlsx_charts(&out)[0]["scatterStyle"], "marker");

    let out2 = tmp("def-rd").with_extension("xlsx");
    apply(
        &src,
        &out2,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "radar",
            "series": cat_series(),
            "from": "A10",
            "dataFrom": "A20",
        }]),
    );
    assert_radar_xml(&chart_xml(&out2), "standard");
    assert_eq!(inspect_xlsx_charts(&out2)[0]["radarStyle"], "standard");
}
