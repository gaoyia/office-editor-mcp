//! 第 1 项：堆积/百分比堆积的增改查（grouping）。不把出图算作本项通过。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode};
use serde_json::{json, Value};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-chart-grouping-crud");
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

fn inspect_charts(path: &Path) -> Value {
    let ooxp::RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": { "charts": true }
    })
    .to_string())
    .unwrap() else {
        panic!("expected inspect");
    };
    tree["sheets"][0]["charts"].clone()
}

fn chart_xml(path: &Path) -> String {
    use std::io::Read;
    let file = std::fs::File::open(path).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let name = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().to_string())
        .find(|n| n.contains("charts/chart") && n.ends_with(".xml"))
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

#[test]
fn xlsx_insert_col_stacked_writes_and_inspects_grouping() {
    let src = create_xlsx("col-stacked");
    let out = tmp("col-stacked-out").with_extension("xlsx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "grouping": "stacked",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": series()
        }]),
    );
    let xml = chart_xml(&out);
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "expected stacked grouping: {xml}"
    );
    assert!(
        xml.contains(r#"overlap val="100""#),
        "stacked col should write overlap=100: {xml}"
    );
    let charts = inspect_charts(&out);
    let c0 = &charts[0];
    assert_eq!(c0["type"], "col");
    assert_eq!(c0["grouping"], "stacked");
}

#[test]
fn xlsx_insert_line_percent_stacked_writes_and_inspects() {
    let src = create_xlsx("line-pct");
    let out = tmp("line-pct-out").with_extension("xlsx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "line",
            "grouping": "percentStacked",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": series()
        }]),
    );
    let xml = chart_xml(&out);
    assert!(
        xml.contains(r#"grouping val="percentStacked""#),
        "{xml}"
    );
    let charts = inspect_charts(&out);
    assert_eq!(charts[0]["type"], "line");
    assert_eq!(charts[0]["grouping"], "percentStacked");
}

#[test]
fn xlsx_set_chart_type_changes_grouping_on_same_col() {
    let src = create_xlsx("set-g");
    let mid = tmp("set-g-mid").with_extension("xlsx");
    apply(
        &src,
        &mid,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": series()
        }]),
    );
    let out = tmp("set-g-out").with_extension("xlsx");
    apply(
        &mid,
        &out,
        json!([{
            "op": "setChartType",
            "id": "sheet:Sheet1/chart:1",
            "type": "col",
            "grouping": "percentStacked"
        }]),
    );
    let xml = chart_xml(&out);
    assert!(xml.contains(r#"grouping val="percentStacked""#), "{xml}");
    let charts = inspect_charts(&out);
    assert_eq!(charts[0]["grouping"], "percentStacked");
}

#[test]
fn xlsx_rejects_standard_on_col_and_clustered_on_line() {
    let src = create_xlsx("bad-g");
    let err = apply_err(
        &src,
        &tmp("bad-col").with_extension("xlsx"),
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "grouping": "standard",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": series()
        }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let err2 = apply_err(
        &src,
        &tmp("bad-line").with_extension("xlsx"),
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "line",
            "grouping": "clustered",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": series()
        }]),
    );
    assert_eq!(err2.code(), ErrorCode::InvalidField);

    let err3 = apply_err(
        &src,
        &tmp("bad-pie").with_extension("xlsx"),
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "pie",
            "grouping": "stacked",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": [{ "name": "S1", "categories": ["A", "B"], "values": [1, 2] }]
        }]),
    );
    assert_eq!(err3.code(), ErrorCode::InvalidField);
}

#[test]
fn xlsx_default_omitted_grouping_is_clustered_col_and_standard_line() {
    let src = create_xlsx("def");
    let col = tmp("def-col").with_extension("xlsx");
    apply(
        &src,
        &col,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "col",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": series()
        }]),
    );
    assert_eq!(inspect_charts(&col)[0]["grouping"], "clustered");

    let line = tmp("def-line").with_extension("xlsx");
    apply(
        &src,
        &line,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "line",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": series()
        }]),
    );
    assert_eq!(inspect_charts(&line)[0]["grouping"], "standard");
}
