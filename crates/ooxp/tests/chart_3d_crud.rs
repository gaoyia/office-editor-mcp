//! 三维包裹增改查及三种宿主的出图烟测。出图烟测不等于像素验收。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode};
use serde_json::{json, Value};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-chart-3d-crud");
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

fn series() -> Value {
    json!([
        { "name": "S1", "categories": ["A", "B", "C"], "values": [1, 2, 3] },
        { "name": "S2", "values": [4, 5, 6] }
    ])
}

fn pie_series() -> Value {
    json!([{ "name": "S1", "categories": ["A", "B", "C"], "values": [1, 2, 3] }])
}

fn assert_3d_xml(xml: &str, wrap: &str, grouping: Option<&str>, bar_dir: Option<&str>) {
    assert!(
        xml.contains(&format!("<c:{wrap}>")),
        "missing wrapper {wrap}: {xml}"
    );
    assert!(xml.contains("view3D"), "missing view3D");
    assert!(xml.contains("floor"), "missing floor");
    if let Some(g) = grouping {
        assert!(
            xml.contains(&format!("grouping val=\"{g}\"")),
            "missing grouping={g}"
        );
    }
    if let Some(d) = bar_dir {
        assert!(
            xml.contains(&format!("barDir val=\"{d}\"")),
            "missing barDir={d}"
        );
        assert!(xml.contains("shape val=\"box\""), "missing shape=box");
    }
}

#[test]
fn xlsx_insert_twelve_3d_subtypes() {
    let cases: &[(&str, Option<&str>, &str, Option<&str>, Option<&str>)] = &[
        (
            "col",
            Some("clustered"),
            "bar3DChart",
            Some("col"),
            Some("clustered"),
        ),
        (
            "col",
            Some("stacked"),
            "bar3DChart",
            Some("col"),
            Some("stacked"),
        ),
        (
            "col",
            Some("percentStacked"),
            "bar3DChart",
            Some("col"),
            Some("percentStacked"),
        ),
        (
            "col",
            Some("standard"),
            "bar3DChart",
            Some("col"),
            Some("standard"),
        ),
        (
            "bar",
            Some("clustered"),
            "bar3DChart",
            Some("bar"),
            Some("clustered"),
        ),
        (
            "bar",
            Some("stacked"),
            "bar3DChart",
            Some("bar"),
            Some("stacked"),
        ),
        (
            "bar",
            Some("percentStacked"),
            "bar3DChart",
            Some("bar"),
            Some("percentStacked"),
        ),
        ("line", None, "line3DChart", None, Some("standard")),
        (
            "area",
            Some("standard"),
            "area3DChart",
            None,
            Some("standard"),
        ),
        (
            "area",
            Some("stacked"),
            "area3DChart",
            None,
            Some("stacked"),
        ),
        (
            "area",
            Some("percentStacked"),
            "area3DChart",
            None,
            Some("percentStacked"),
        ),
        ("pie", None, "pie3DChart", None, None),
    ];
    for (ty, grouping, wrap, bar_dir, expect_g) in cases {
        let src = create_xlsx(&format!("x-{ty}"));
        let out = tmp(&format!("x-{ty}-out")).with_extension("xlsx");
        let mut op = json!({
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": ty,
            "is3D": true,
            "series": if *ty == "pie" { pie_series() } else { series() },
            "from": "A10",
            "dataFrom": "A20"
        });
        if let Some(g) = grouping {
            op["grouping"] = json!(g);
        }
        apply(&src, &out, json!([op]));
        let xml = chart_xml(&out);
        assert_3d_xml(&xml, wrap, *expect_g, *bar_dir);
        let charts = inspect_xlsx_charts(&out);
        assert_eq!(charts[0]["type"], *ty);
        assert_eq!(charts[0]["is3D"], true);
        if let Some(g) = expect_g {
            assert_eq!(charts[0]["grouping"], *g);
        }
    }
}

#[test]
fn xlsx_set_chart_type_to_3d_and_back() {
    let src = create_xlsx("set3d");
    let mid = tmp("set3d-mid").with_extension("xlsx");
    let out = tmp("set3d-out").with_extension("xlsx");
    apply(
        &src,
        &mid,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "series": series(),
            "from": "A10",
            "dataFrom": "A20"
        }]),
    );
    let charts = inspect_xlsx_charts(&mid);
    let cid = charts[0]["id"].as_str().unwrap().to_string();
    apply(
        &mid,
        &out,
        json!([{
            "op": "setChartType",
            "id": cid,
            "type": "col",
            "is3D": true,
            "grouping": "stacked"
        }]),
    );
    let xml = chart_xml(&out);
    assert_3d_xml(&xml, "bar3DChart", Some("stacked"), Some("col"));
    let charts = inspect_xlsx_charts(&out);
    assert_eq!(charts[0]["is3D"], true);
    assert_eq!(charts[0]["grouping"], "stacked");
}

#[test]
fn xlsx_reject_is3d_on_scatter() {
    let src = create_xlsx("bad3d");
    let out = tmp("bad3d-out").with_extension("xlsx");
    let err = apply_err(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "scatter",
            "is3D": true,
            "series": series(),
            "from": "A10",
            "dataFrom": "A20"
        }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn xlsx_reject_standard_on_2d_col() {
    let src = create_xlsx("badstd");
    let out = tmp("badstd-out").with_extension("xlsx");
    let err = apply_err(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "grouping": "standard",
            "series": series(),
            "from": "A10",
            "dataFrom": "A20"
        }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn docx_pptx_insert_3d_col_and_pie() {
    // docx: create with chart in paragraph so we do not need a floating para id dance
    {
        let out = tmp("d3-out").with_extension("docx");
        run(&json!({
            "schemaVersion": 1,
            "action": "create",
            "path": out.to_string_lossy(),
            "document": {
                "paragraphs": [{
                    "text": "hello",
                    "charts": [{
                        "type": "col",
                        "is3D": true,
                        "grouping": "clustered",
                        "series": series()
                    }]
                }]
            }
        })
        .to_string())
        .unwrap();
        let xml = chart_xml(&out);
        assert_3d_xml(&xml, "bar3DChart", Some("clustered"), Some("col"));
        let charts = inspect_docx_charts(&out);
        assert_eq!(charts[0]["type"], "col");
        assert_eq!(charts[0]["is3D"], true);
        assert_eq!(charts[0]["grouping"], "clustered");
    }
    // pptx
    {
        let src = create_pptx("p3");
        let out = tmp("p3-out").with_extension("pptx");
        apply(
            &src,
            &out,
            json!([{
                "op": "insertChart",
                "id": "slide:1",
                "type": "pie",
                "is3D": true,
                "series": pie_series(),
                "x": 914400,
                "y": 1371600,
                "cx": 5486400,
                "cy": 3200400
            }]),
        );
        let xml = chart_xml(&out);
        assert_3d_xml(&xml, "pie3DChart", None, None);
        assert!(xml.contains("rotY val=\"0\""));
        let charts = inspect_pptx_charts(&out);
        assert_eq!(charts[0]["type"], "pie");
        assert_eq!(charts[0]["is3D"], true);
    }
}

#[test]
fn docx_and_pptx_3d_line_render_series_ink() {
    let docx = tmp("line3d-page").with_extension("docx");
    let pptx = tmp("line3d-slide").with_extension("pptx");
    let data = series();
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": docx.to_string_lossy(),
        "document": {
            "paragraphs": [{
                "charts": [{ "type": "line", "is3D": true, "series": data }]
            }]
        }
    })
    .to_string())
    .unwrap();

    let src = create_pptx("line3d-slide-base");
    apply(
        &src,
        &pptx,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "line",
            "is3D": true,
            "series": data,
            "x": 914400,
            "y": 1371600,
            "cx": 5486400,
            "cy": 3200400
        }]),
    );

    for (source, action, id) in [
        (docx, "exportPageImage", "page:1"),
        (pptx, "exportSlideImage", "slide:1"),
    ] {
        let output = tmp("line3d-image").with_extension("png");
        run(&json!({
            "schemaVersion": 1, "action": action,
            "path": source.to_string_lossy(), "id": id, "output": output.to_string_lossy()
        })
        .to_string())
        .unwrap();
        let decoder = png::Decoder::new(std::fs::File::open(output).unwrap());
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).unwrap();
        let channels = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            color => panic!("{action} 输出了非 RGB 图像：{color:?}"),
        };
        let colored = buf[..info.buffer_size()]
            .chunks_exact(channels)
            .filter(|p| {
                let [r, g, b] = [p[0], p[1], p[2]];
                r.max(g).max(b) - r.min(g).min(b) > 40
            })
            .count();
        assert!(
            colored > 180,
            "{action} 应绘制三维折线色带，得到 {colored} 个彩色像素"
        );
    }
}
