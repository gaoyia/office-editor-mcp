//! 幻灯片图表：名单、插删、改系列与画布坐标、导出 embedding。

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode, RunOutput};
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-pptx-charts");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tmp(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    tmp_dir().join(format!("{tag}-{n}"))
}

fn create_deck(tag: &str) -> PathBuf {
    let path = tmp(tag).with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    })
    .to_string())
    .unwrap();
    path
}

fn apply(src: &Path, out: &Path, ops: Value) -> Result<RunOutput, ooxp::Error> {
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops,
    })
    .to_string())
}

fn inspect_bare(path: &Path) -> Value {
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy()
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    tree
}

fn inspect_charts(path: &Path) -> Value {
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": { "charts": true }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    tree
}

fn object_keys(v: &Value) -> Vec<&str> {
    v.as_object().unwrap().keys().map(String::as_str).collect()
}

fn part_bytes(path: &Path, name: &str) -> Vec<u8> {
    let bytes = std::fs::read(path).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = zip.by_name(name).unwrap();
    let mut out = Vec::new();
    file.read_to_end(&mut out).unwrap();
    out
}

fn part_names(path: &Path) -> Vec<String> {
    let bytes = std::fs::read(path).unwrap();
    let zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    zip.file_names().map(str::to_string).collect()
}

fn embed_part(path: &Path) -> String {
    part_names(path)
        .into_iter()
        .find(|n| n.starts_with("ppt/embeddings/") && n.ends_with(".xlsx"))
        .expect("应有 embedding")
}

fn insert_col(src: &Path, out: &Path) {
    apply(
        src,
        out,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "col",
            "title": "销量",
            "x": 914400,
            "y": 1371600,
            "cx": 5486400,
            "cy": 3200400,
            "series": [{
                "name": "系列甲",
                "categories": ["甲", "乙", "丙"],
                "values": [1, 2, 3]
            }]
        }]),
    )
    .unwrap();
}

fn nums(v: &Value) -> Vec<i64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)).unwrap())
        .collect()
}

#[test]
fn inspect_chart_count_without_list() {
    let path = create_deck("count");
    let tree = inspect_bare(&path);
    assert_eq!(tree["chartCount"], 0);
    assert_eq!(tree["slides"][0]["chartCount"], 0);
    assert!(tree["slides"][0].get("charts").is_none());
    assert_eq!(
        object_keys(&tree),
        [
            "schemaVersion",
            "format",
            "id",
            "slideCount",
            "pictureCount",
            "mathCount",
            "videoCount",
            "audioCount",
            "chartCount",
            "smartArtCount",
            "commentCount",
            "hyperlinkCount",
            "fieldCount",
            "tableCount",
            "oleObjectCount",
            "model3dCount",
            "inkCount",
            "zoomCount",
            "connectorCount",
            "animCount",
            "masterCount",
            "hasHandout",
            "sectionCount",
            "slideSize",
            "notesSize",
            "customShowCount",
            "showPr",
            "modifyProtection",
            "props",
            "slides"
        ]
    );
}

#[test]
fn charts_scope_does_not_need_slide() {
    let src = create_deck("scope");
    let out = tmp("scope").with_extension("pptx");
    insert_col(&src, &out);
    let tree = inspect_charts(&out);
    assert!(tree["slides"][0].get("shapes").is_none());
    assert_eq!(tree["chartCount"], 1);
    assert_eq!(tree["slides"][0]["charts"].as_array().unwrap().len(), 1);
}

#[test]
fn insert_inspect_series_pos_type_delete_export() {
    let src = create_deck("round");
    let inserted = tmp("ins").with_extension("pptx");
    insert_col(&src, &inserted);

    let tree = inspect_charts(&inserted);
    assert_eq!(tree["chartCount"], 1);
    assert_eq!(tree["slides"][0]["chartCount"], 1);
    let charts = tree["slides"][0]["charts"].as_array().unwrap();
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0]["id"], "slide:1/chart:3");
    assert_eq!(charts[0]["cNvPrId"], "3");
    assert_eq!(charts[0]["type"], "col");
    assert_eq!(charts[0]["title"], "销量");
    assert_eq!(charts[0]["x"], 914400);
    assert_eq!(charts[0]["y"], 1371600);
    assert_eq!(charts[0]["cx"], 5486400);
    assert_eq!(charts[0]["cy"], 3200400);
    assert_eq!(charts[0]["stable"], true);
    assert_eq!(
        object_keys(&charts[0]),
        [
            "id",
            "cNvPrId",
            "name",
            "x",
            "y",
            "cx",
            "cy",
            "type",
            "is3D",
            "grouping",
            "title",
            "catAxisTitle",
            "valAxisTitle",
            "series",
            "legend",
            "dataLabels",
            "flags",
            "stable"
        ]
    );
    let ser = &charts[0]["series"][0];
    assert_eq!(ser["id"], "slide:1/chart:3/series:0");
    assert_eq!(ser["index"], 0);
    assert_eq!(ser["name"], "系列甲");
    assert_eq!(ser["categories"], json!(["甲", "乙", "丙"]));
    assert_eq!(nums(&ser["values"]), vec![1, 2, 3]);
    assert_eq!(ser["axis"], "primary");
    assert!(ser.get("cacheStale").is_none());

    let names = part_names(&inserted);
    assert!(names.iter().any(|n| n == "ppt/charts/chart1.xml"));
    assert!(names
        .iter()
        .any(|n| n.starts_with("ppt/embeddings/") && n.ends_with(".xlsx")));
    let chart_xml = String::from_utf8(part_bytes(&inserted, "ppt/charts/chart1.xml")).unwrap();
    assert!(chart_xml.contains("externalData"));

    let embed_name = embed_part(&inserted);
    let embed = part_bytes(&inserted, &embed_name);
    let exported = tmp("exp").with_extension("xlsx");
    let RunOutput::Written { content_type, .. } = run(&json!({
        "schemaVersion": 1,
        "action": "exportChartData",
        "path": inserted.to_string_lossy(),
        "id": "slide:1/chart:3",
        "output": exported.to_string_lossy()
    })
    .to_string())
    .unwrap() else {
        panic!("exportChartData 应写出文件");
    };
    assert_eq!(std::fs::read(&exported).unwrap(), embed);
    assert_eq!(
        content_type.as_deref(),
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
    );

    let updated = tmp("ser").with_extension("pptx");
    apply(
        &inserted,
        &updated,
        json!([{
            "op": "setChartSeries",
            "id": "slide:1/chart:3/series:0",
            "values": [10, 20, 30]
        }]),
    )
    .unwrap();
    let after = inspect_charts(&updated);
    assert_eq!(
        nums(&after["slides"][0]["charts"][0]["series"][0]["values"]),
        vec![10, 20, 30]
    );
    assert!(after["slides"][0]["charts"][0]["series"][0]
        .get("cacheStale")
        .is_none());
    let embed2_name = embed_part(&updated);
    let embed2 = part_bytes(&updated, &embed2_name);
    let exported2 = tmp("exp2").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "exportChartData",
        "path": updated.to_string_lossy(),
        "id": "slide:1/chart:3",
        "output": exported2.to_string_lossy()
    })
    .to_string())
    .unwrap();
    assert_eq!(std::fs::read(&exported2).unwrap(), embed2);
    let RunOutput::Inspect(cells) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": exported2.to_string_lossy(),
        "scope": { "sheet": "Sheet1", "range": "B2:B4" }
    })
    .to_string())
    .unwrap() else {
        panic!("应能 inspect embedding");
    };
    let list = cells["sheets"][0]["cells"].as_array().unwrap();
    assert!(list
        .iter()
        .any(|c| c["id"] == "cell:Sheet1!B2" && nums(&json!([c["value"].clone()])) == vec![10]));
    assert!(list
        .iter()
        .any(|c| c["id"] == "cell:Sheet1!B4" && nums(&json!([c["value"].clone()])) == vec![30]));

    let lined = tmp("line").with_extension("pptx");
    apply(
        &updated,
        &lined,
        json!([{ "op": "setChartType", "id": "slide:1/chart:3", "type": "line" }]),
    )
    .unwrap();
    assert_eq!(
        inspect_charts(&lined)["slides"][0]["charts"][0]["type"],
        "line"
    );

    let titled = tmp("title").with_extension("pptx");
    apply(
        &lined,
        &titled,
        json!([{ "op": "setChartTitle", "id": "slide:1/chart:3", "title": "新标题" }]),
    )
    .unwrap();
    assert_eq!(
        inspect_charts(&titled)["slides"][0]["charts"][0]["title"],
        "新标题"
    );

    let sized = tmp("size").with_extension("pptx");
    apply(
        &titled,
        &sized,
        json!([{
            "op": "setChartSize",
            "id": "slide:1/chart:3",
            "cx": 1828800,
            "cy": 914400
        }]),
    )
    .unwrap();
    let after_sz = inspect_charts(&sized);
    assert_eq!(after_sz["slides"][0]["charts"][0]["cx"], 1828800);
    assert_eq!(after_sz["slides"][0]["charts"][0]["cy"], 914400);
    assert_eq!(after_sz["slides"][0]["charts"][0]["x"], 914400);

    let moved = tmp("pos").with_extension("pptx");
    apply(
        &sized,
        &moved,
        json!([{
            "op": "setChartPos",
            "id": "slide:1/chart:3",
            "x": 1828800,
            "y": 0
        }]),
    )
    .unwrap();
    let after_pos = inspect_charts(&moved);
    assert_eq!(after_pos["slides"][0]["charts"][0]["x"], 1828800);
    assert_eq!(after_pos["slides"][0]["charts"][0]["y"], 0);
    assert_eq!(after_pos["slides"][0]["charts"][0]["cx"], 1828800);

    let deleted = tmp("del").with_extension("pptx");
    apply(
        &moved,
        &deleted,
        json!([{ "op": "deleteChart", "id": "slide:1/chart:3" }]),
    )
    .unwrap();
    let after_del = inspect_charts(&deleted);
    assert_eq!(after_del["chartCount"], 0);
    assert_eq!(after_del["slides"][0]["charts"], json!([]));
    let names = part_names(&deleted);
    assert!(!names.iter().any(|n| n.starts_with("ppt/charts/")));
    assert!(!names.iter().any(|n| n.starts_with("ppt/embeddings/")));
}

#[test]
fn insert_without_coords_avoids_origin() {
    let src = create_deck("auto");
    let out = tmp("auto").with_extension("pptx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "col",
            "series": [{
                "name": "S1",
                "categories": ["a", "b"],
                "values": [1, 2]
            }]
        }]),
    )
    .unwrap();
    let c = &inspect_charts(&out)["slides"][0]["charts"][0];
    assert_eq!(c["cx"], 5486400);
    assert_eq!(c["cy"], 3200400);
    let x = c["x"].as_i64().unwrap();
    let y = c["y"].as_i64().unwrap();
    assert!(x > 0 || y > 0, "缺坐标时应避开原点 x={x} y={y}");
}

#[test]
fn add_and_delete_series() {
    let src = create_deck("add");
    let inserted = tmp("add-ins").with_extension("pptx");
    insert_col(&src, &inserted);
    let added = tmp("added").with_extension("pptx");
    apply(
        &inserted,
        &added,
        json!([{
            "op": "addChartSeries",
            "id": "slide:1/chart:3",
            "name": "系列乙",
            "values": [4, 5, 6]
        }]),
    )
    .unwrap();
    let tree = inspect_charts(&added);
    let series = tree["slides"][0]["charts"][0]["series"].as_array().unwrap();
    assert_eq!(series.len(), 2);
    assert_eq!(series[1]["name"], "系列乙");
    assert_eq!(nums(&series[1]["values"]), vec![4, 5, 6]);

    let trimmed = tmp("trim").with_extension("pptx");
    apply(
        &added,
        &trimmed,
        json!([{ "op": "deleteChartSeries", "id": "slide:1/chart:3/series:1" }]),
    )
    .unwrap();
    assert_eq!(
        inspect_charts(&trimmed)["slides"][0]["charts"][0]["series"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let err = apply(
        &trimmed,
        &tmp("last").with_extension("pptx"),
        json!([{ "op": "deleteChartSeries", "id": "slide:1/chart:3/series:0" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn rejects_foreign_chart_fields_and_set_chart_pos_on_other_formats() {
    let src = create_deck("rej");
    let err = apply(
        &src,
        &tmp("from").with_extension("pptx"),
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "col",
            "from": "A1",
            "dataFrom": "A10",
            "series": [{ "values": [1, 2], "categories": ["a", "b"] }]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let err = apply(
        &src,
        &tmp("kind").with_extension("pptx"),
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "col",
            "kind": "anchor",
            "wrap": "square",
            "series": [{ "values": [1, 2], "categories": ["a", "b"] }]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let inserted = tmp("ok").with_extension("pptx");
    insert_col(&src, &inserted);
    let err = apply(
        &inserted,
        &tmp("wrap").with_extension("pptx"),
        json!([{
            "op": "setChartWrap",
            "id": "slide:1/chart:3",
            "kind": "anchor",
            "wrap": "square"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &inserted,
        &tmp("anchor").with_extension("pptx"),
        json!([{
            "op": "setChartAnchor",
            "id": "slide:1/chart:3",
            "from": "A1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &inserted,
        &tmp("para").with_extension("pptx"),
        json!([{ "op": "setChartTitle", "id": "para:AAAA0001/chart:7", "title": "x" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &inserted,
        &tmp("needs-slide").with_extension("pptx"),
        json!([{
            "op": "insertChart",
            "id": "slide:1/chart:3",
            "type": "col",
            "series": [{ "values": [1], "categories": ["a"] }]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);

    let xlsx = tmp("book").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": xlsx.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": 1 }] }] }
    })
    .to_string())
    .unwrap();
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": xlsx.to_string_lossy(),
        "output": tmp("xlsx-pos").with_extension("xlsx").to_string_lossy(),
        "ops": [{ "op": "setChartPos", "id": "sheet:Sheet1/chart:1", "x": 1, "y": 1 }]
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportChartData",
        "path": xlsx.to_string_lossy(),
        "id": "sheet:Sheet1/chart:1",
        "output": tmp("xlsx-exp").with_extension("xlsx").to_string_lossy()
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let docx = tmp("doc").with_extension("docx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": docx.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "hi" }] }
    })
    .to_string())
    .unwrap();
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": docx.to_string_lossy(),
        "output": tmp("docx-pos").with_extension("docx").to_string_lossy(),
        "ops": [{ "op": "setChartPos", "id": "para:AAAA0001/chart:7", "x": 1, "y": 1 }]
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn create_writes_slide_chart() {
    let path = tmp("create-chart").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{ "text": "标题" }],
                "charts": [{
                    "type": "col",
                    "title": "销量",
                    "x": 914400,
                    "y": 1828800,
                    "cx": 5486400,
                    "cy": 3200400,
                    "series": [{
                        "name": "系列甲",
                        "categories": ["甲", "乙", "丙"],
                        "values": [1, 2, 3]
                    }]
                }]
            }]
        }
    })
    .to_string())
    .unwrap();
    let tree = inspect_charts(&path);
    assert_eq!(tree["chartCount"], 1);
    assert_eq!(tree["slides"][0]["chartCount"], 1);
    let c = &tree["slides"][0]["charts"][0];
    assert_eq!(c["id"], "slide:1/chart:3");
    assert_eq!(c["type"], "col");
    assert_eq!(c["title"], "销量");
    assert_eq!(c["x"], 914400);
    assert_eq!(c["y"], 1828800);
    assert_eq!(nums(&c["series"][0]["values"]), vec![1, 2, 3]);
    let names = part_names(&path);
    assert!(names.iter().any(|n| n == "ppt/charts/chart1.xml"));
    assert!(names
        .iter()
        .any(|n| n.starts_with("ppt/embeddings/") && n.ends_with(".xlsx")));
    let embed = part_bytes(&path, &embed_part(&path));
    let exported = tmp("create-exp").with_extension("xlsx");
    let RunOutput::Written { .. } = run(&json!({
        "schemaVersion": 1,
        "action": "exportChartData",
        "path": path.to_string_lossy(),
        "id": "slide:1/chart:3",
        "output": exported.to_string_lossy()
    })
    .to_string())
    .unwrap() else {
        panic!("exportChartData 应写出文件");
    };
    assert_eq!(std::fs::read(&exported).unwrap(), embed);
}

#[test]
fn create_empty_charts_writes_no_chart() {
    let path = tmp("empty-charts").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": {
            "slides": [{ "shapes": [{ "text": "a" }], "charts": [] }]
        }
    })
    .to_string())
    .unwrap();
    let tree = inspect_charts(&path);
    assert_eq!(tree["chartCount"], 0);
    assert_eq!(tree["slides"][0]["charts"], json!([]));
    assert!(!part_names(&path).iter().any(|n| n.contains("charts/chart")));
}

#[test]
fn create_picture_then_chart_ids() {
    let png = tmp("pic").with_extension("png");
    std::fs::write(
        &png,
        [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08,
            0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D,
            0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let path = tmp("pic-then-chart").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{ "text": "标题" }],
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "x": 0,
                    "y": 0,
                    "cx": 914400,
                    "cy": 914400
                }],
                "charts": [{
                    "type": "col",
                    "series": [{ "categories": ["a", "b"], "values": [1, 2] }]
                }]
            }]
        }
    })
    .to_string())
    .unwrap();
    let tree = inspect_charts(&path);
    assert_eq!(tree["pictureCount"], 1);
    assert_eq!(tree["chartCount"], 1);
    assert_eq!(tree["slides"][0]["charts"][0]["id"], "slide:1/chart:4");
}

#[test]
fn create_rejects_data_from_kind_and_root_charts() {
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("data-from").with_extension("pptx").to_string_lossy(),
        "presentation": {
            "slides": [{
                "charts": [{
                    "type": "col",
                    "from": "A1",
                    "dataFrom": "A10",
                    "series": [{ "values": [1], "categories": ["a"] }]
                }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("kind").with_extension("pptx").to_string_lossy(),
        "presentation": {
            "slides": [{
                "charts": [{
                    "type": "col",
                    "kind": "anchor",
                    "series": [{ "values": [1], "categories": ["a"] }]
                }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("root-charts").with_extension("pptx").to_string_lossy(),
        "presentation": {
            "charts": [{ "type": "col", "series": [{ "values": [1] }] }],
            "slides": [{ "shapes": [{ "text": "a" }] }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

fn insert_col_deck(tag: &str) -> PathBuf {
    let src = create_deck(tag);
    let inserted = tmp(&format!("{tag}-ins")).with_extension("pptx");
    apply(
        &src,
        &inserted,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "col",
            "title": "销量",
            "series": [
                { "name": "系列甲", "categories": ["甲", "乙", "丙"], "values": [1, 2, 3] },
                { "name": "系列乙", "categories": ["甲", "乙", "丙"], "values": [4, 5, 6] }
            ]
        }]),
    )
    .unwrap();
    inserted
}

#[test]
fn trendline_set_delete_and_axis() {
    let src = insert_col_deck("tl");
    let out = tmp("tl-out").with_extension("pptx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertTrendline",
            "id": "slide:1/chart:3/series:0",
            "type": "linear"
        }]),
    )
    .unwrap();
    let tree = inspect_charts(&out);
    let ser = &tree["slides"][0]["charts"][0]["series"][0];
    assert_eq!(ser["axis"], "primary");
    assert_eq!(ser["trendlines"][0]["type"], "linear");
    let tl_id = ser["trendlines"][0]["id"].as_str().unwrap().to_string();
    let out2 = tmp("tl-set").with_extension("pptx");
    apply(
        &out,
        &out2,
        json!([{ "op": "setTrendline", "id": tl_id, "type": "exp" }]),
    )
    .unwrap();
    let tree2 = inspect_charts(&out2);
    assert_eq!(
        tree2["slides"][0]["charts"][0]["series"][0]["trendlines"][0]["type"],
        "exp"
    );
    let tl_id2 = tree2["slides"][0]["charts"][0]["series"][0]["trendlines"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let out3 = tmp("tl-del").with_extension("pptx");
    apply(
        &out2,
        &out3,
        json!([{ "op": "deleteTrendline", "id": tl_id2 }]),
    )
    .unwrap();
    let tree3 = inspect_charts(&out3);
    assert!(tree3["slides"][0]["charts"][0]["series"][0]
        .get("trendlines")
        .is_none());
    let out4 = tmp("ax").with_extension("pptx");
    apply(
        &src,
        &out4,
        json!([{
            "op": "setChartSeriesAxis",
            "id": "slide:1/chart:3/series:1",
            "axis": "secondary"
        }]),
    )
    .unwrap();
    let tree4 = inspect_charts(&out4);
    assert_eq!(
        tree4["slides"][0]["charts"][0]["series"][1]["axis"],
        "secondary"
    );
    let xml = String::from_utf8(part_bytes(&out4, "ppt/charts/chart1.xml")).unwrap();
    let second = xml.split("<c:barChart>").nth(2).unwrap_or("");
    let wrap_end = second.find("</c:barChart>").unwrap_or(second.len());
    let wrap = &second[..wrap_end];
    assert!(
        !wrap.contains(r#"<c:axId val="1"/>"#),
        "次轴包裹不能共用主分类轴：{wrap}"
    );
    assert!(
        xml.contains(r#"<c:delete val="1"/>"#),
        "次轴必须带隐藏分类轴"
    );
}

#[test]
fn insert_stock_surface_ofpie() {
    let src = create_deck("rare");
    let out = tmp("ins-rare").with_extension("pptx");
    apply(
        &src,
        &out,
        json!([
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "stock",
                "title": "股价",
                "x": 914400,
                "y": 200000,
                "cx": 3657600,
                "cy": 1828800,
                "series": [
                    { "name": "高", "categories": ["甲", "乙", "丙"], "values": [30, 40, 50] },
                    { "name": "低", "categories": ["甲", "乙", "丙"], "values": [10, 15, 20] },
                    { "name": "收", "categories": ["甲", "乙", "丙"], "values": [20, 25, 35] }
                ]
            },
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "surface",
                "x": 914400,
                "y": 2200000,
                "cx": 3657600,
                "cy": 1828800,
                "series": [
                    { "name": "甲", "categories": ["A", "B"], "values": [1, 2] },
                    { "name": "乙", "categories": ["A", "B"], "values": [3, 3] },
                    { "name": "丙", "categories": ["A", "B"], "values": [2, 4] }
                ]
            },
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "ofPie",
                "ofPieType": "bar",
                "x": 4700000,
                "y": 200000,
                "cx": 3657600,
                "cy": 1828800,
                "series": [{ "name": "份额", "categories": ["A", "B", "C"], "values": [1, 2, 3] }]
            }
        ]),
    )
    .unwrap();
    let tree = inspect_charts(&out);
    let charts = tree["slides"][0]["charts"].as_array().unwrap();
    let stock = charts.iter().find(|c| c["type"] == "stock").unwrap();
    assert_eq!(stock["series"].as_array().unwrap().len(), 3);
    assert_eq!(stock["stockKind"], "hlc");
    let xml = String::from_utf8(part_bytes(&out, "ppt/charts/chart1.xml")).unwrap();
    assert!(xml.contains("stockChart"));
    assert!(xml.contains("hiLowLines"));
    let surface = charts.iter().find(|c| c["type"] == "surface").unwrap();
    assert_eq!(surface["series"].as_array().unwrap().len(), 3);
    assert_eq!(surface["surfaceKind"], "surface3d");
    let sxml = String::from_utf8(part_bytes(&out, "ppt/charts/chart2.xml")).unwrap();
    assert!(sxml.contains("surface3DChart"));
    assert!(sxml.contains("view3D"));
    assert!(sxml.contains("serAx"));
    let ofpie = charts.iter().find(|c| c["type"] == "ofPie").unwrap();
    assert_eq!(ofpie["ofPieType"], "bar");
    let oxml = String::from_utf8(part_bytes(&out, "ppt/charts/chart3.xml")).unwrap();
    assert!(oxml.contains("ofPieChart"));
    assert!(oxml.contains(r#"<c:ofPieType val="bar"/>"#));
    assert!(oxml.contains(r#"gapWidth val="150""#));
    let out2 = tmp("ins-rare-type").with_extension("pptx");
    apply(
        &out,
        &out2,
        json!([
            { "op": "setChartType", "id": stock["id"], "type": "col" },
            { "op": "setChartType", "id": ofpie["id"], "type": "pie" }
        ]),
    )
    .unwrap();
    let tree2 = inspect_charts(&out2);
    let charts2 = tree2["slides"][0]["charts"].as_array().unwrap();
    assert_eq!(
        charts2.iter().find(|c| c["id"] == stock["id"]).unwrap()["type"],
        "col"
    );
    assert_eq!(
        charts2.iter().find(|c| c["id"] == ofpie["id"]).unwrap()["type"],
        "pie"
    );
}

#[test]
fn insert_rare_rejects_wrong_series_and_chartex() {
    let src = create_deck("rare-bad");
    let err = apply(
        &src,
        &tmp("rare-stock-2").with_extension("pptx"),
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "stock",
            "series": [
                { "values": [1, 2] },
                { "values": [3, 4] }
            ]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &src,
        &tmp("rare-chartex").with_extension("pptx"),
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "chartex",
            "series": [{ "values": [1, 2] }]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let col = insert_col_deck("rare-col");
    let err = apply(
        &col,
        &tmp("rare-to-stock").with_extension("pptx"),
        json!([{
            "op": "setChartType",
            "id": "slide:1/chart:3",
            "type": "stock"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
    let err = apply(
        &col,
        &tmp("rare-ofpie-on-col").with_extension("pptx"),
        json!([{
            "op": "setChartType",
            "id": "slide:1/chart:3",
            "type": "col",
            "ofPieType": "pie"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let stock = tmp("rare-add").with_extension("pptx");
    apply(
        &src,
        &stock,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "stock",
            "series": [
                { "name": "高", "categories": ["甲", "乙"], "values": [3, 4] },
                { "name": "低", "categories": ["甲", "乙"], "values": [1, 2] },
                { "name": "收", "categories": ["甲", "乙"], "values": [2, 3] }
            ]
        }]),
    )
    .unwrap();
    let tree = inspect_charts(&stock);
    let stock_id = tree["slides"][0]["charts"][0]["id"].as_str().unwrap();
    let before = std::fs::read(&stock).unwrap();
    let err = apply(
        &stock,
        &tmp("rare-add-out").with_extension("pptx"),
        json!([{
            "op": "addChartSeries",
            "id": stock_id,
            "values": [1, 2]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
    assert_eq!(std::fs::read(&stock).unwrap(), before);
}

#[test]
fn insert_ohlc_contour_chartex_and_cust_error_bars() {
    let src = create_deck("cx-remain");
    let out = tmp("cx-remain").with_extension("pptx");
    apply(
        &src,
        &out,
        json!([
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "stock",
                "stockKind": "ohlc",
                "series": [
                    { "name": "开", "categories": ["甲", "乙"], "values": [20, 25] },
                    { "name": "高", "categories": ["甲", "乙"], "values": [30, 40] },
                    { "name": "低", "categories": ["甲", "乙"], "values": [10, 15] },
                    { "name": "收", "categories": ["甲", "乙"], "values": [22, 28] }
                ]
            },
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "surface",
                "surfaceKind": "contourWire",
                "series": [
                    { "name": "甲", "categories": ["A", "B"], "values": [1, 2] },
                    { "name": "乙", "categories": ["A", "B"], "values": [3, 3] },
                    { "name": "丙", "categories": ["A", "B"], "values": [2, 4] }
                ]
            },
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "chartex",
                "layoutId": "funnel",
                "title": "漏斗",
                "series": [{ "name": "阶段", "categories": ["A", "B", "C"], "values": [10, 6, 2] }]
            }
        ]),
    )
    .unwrap();
    let tree = inspect_charts(&out);
    let charts = tree["slides"][0]["charts"].as_array().unwrap();
    let ohlc = charts.iter().find(|c| c["type"] == "stock").unwrap();
    assert_eq!(ohlc["stockKind"], "ohlc");
    assert_eq!(ohlc["series"].as_array().unwrap().len(), 4);
    let xml = String::from_utf8(part_bytes(&out, "ppt/charts/chart1.xml")).unwrap();
    assert!(xml.contains("upDownBars"));
    assert!(xml.contains(r#"gapWidth val="150""#));
    let surface = charts.iter().find(|c| c["type"] == "surface").unwrap();
    assert_eq!(surface["surfaceKind"], "contourWire");
    let sxml = String::from_utf8(part_bytes(&out, "ppt/charts/chart2.xml")).unwrap();
    assert!(sxml.contains("surfaceChart"));
    assert!(sxml.contains(r#"<c:wireframe val="1"/>"#));
    assert!(sxml.contains(r#"<c:rotX val="90"/>"#));
    let cx = charts.iter().find(|c| c["type"] == "chartex").unwrap();
    assert_eq!(cx["layoutId"], "funnel");
    assert_eq!(cx["title"], "漏斗");
    let names = part_names(&out);
    assert!(names.iter().any(|n| n.contains("chartEx")));
    let cxml = String::from_utf8(part_bytes(&out, "ppt/charts/chartEx1.xml")).unwrap();
    assert!(cxml.contains("cx:chartSpace"));
    assert!(cxml.contains(r#"layoutId="funnel""#));
    let crels = String::from_utf8(part_bytes(&out, "ppt/charts/_rels/chartEx1.xml.rels")).unwrap();
    assert!(crels.contains("chartStyle"));
    assert!(crels.contains("chartColorStyle"));
    let slide = String::from_utf8(part_bytes(&out, "ppt/slides/slide1.xml")).unwrap();
    assert!(slide.contains("http://schemas.microsoft.com/office/drawing/2014/chartex"));
    assert!(slide.contains("cx:chart"));
    let vol = tmp("cx-vhlc").with_extension("pptx");
    apply(
        &src,
        &vol,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "stock",
            "stockKind": "vhlc",
            "series": [
                { "name": "量", "categories": ["甲", "乙"], "values": [100, 80] },
                { "name": "高", "categories": ["甲", "乙"], "values": [30, 40] },
                { "name": "低", "categories": ["甲", "乙"], "values": [10, 15] },
                { "name": "收", "categories": ["甲", "乙"], "values": [22, 28] }
            ]
        }]),
    )
    .unwrap();
    let vtree = inspect_charts(&vol);
    let vch = &vtree["slides"][0]["charts"][0];
    assert_eq!(vch["type"], "stock");
    assert_eq!(vch["stockKind"], "vhlc");
    let col = insert_col_deck("cx-eb");
    let eb = tmp("cx-eb").with_extension("pptx");
    apply(
        &col,
        &eb,
        json!([{
            "op": "insertErrorBars",
            "id": "slide:1/chart:3/series:0",
            "valType": "cust",
            "plus": [0.5, 0.4, 0.3],
            "minus": [0.2, 0.1, 0.1]
        }]),
    )
    .unwrap();
    let etree = inspect_charts(&eb);
    let bars = &etree["slides"][0]["charts"][0]["series"][0]["errorBars"][0];
    assert_eq!(bars["dir"], "y");
    assert_eq!(bars["valType"], "cust");
    assert_eq!(bars["plus"], json!([0.5, 0.4, 0.3]));
    assert_eq!(bars["minus"], json!([0.2, 0.1, 0.1]));
    let exml = String::from_utf8(part_bytes(&eb, "ppt/charts/chart1.xml")).unwrap();
    assert!(!exml.contains("<c:errDir"));
    assert!(exml.contains("<c:plus>"));
    let err = apply(
        &src,
        &tmp("cx-region").with_extension("pptx"),
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "chartex",
            "layoutId": "regionMap",
            "series": [{ "values": [1] }]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
    let err = apply(
        &col,
        &tmp("cx-set-type").with_extension("pptx"),
        json!([{
            "op": "setChartType",
            "id": "slide:1/chart:3",
            "type": "chartex",
            "layoutId": "funnel"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &col,
        &tmp("cx-lcaps").with_extension("pptx"),
        json!([{
            "op": "insertErrorBars",
            "id": "slide:1/chart:3/series:0",
            "valType": "lCaps"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let edited = tmp("cx-data").with_extension("pptx");
    apply(
        &out,
        &edited,
        json!([{
            "op": "setChartSeries",
            "id": format!("{}/series:0", cx["id"].as_str().unwrap()),
            "values": [1, 2, 3]
        }]),
    )
    .unwrap();
    let cxml = String::from_utf8(part_bytes(&edited, "ppt/charts/chartEx1.xml")).unwrap();
    assert!(cxml.contains(">1</cx:pt>"), "{cxml}");
    assert!(cxml.contains(">3</cx:pt>"), "{cxml}");
}

#[test]
fn chartex_numeric_point_escapes_text() {
    let src = create_deck("cx-esc");
    let out = tmp("cx-esc").with_extension("pptx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "chartex",
            "layoutId": "funnel",
            "series": [{ "name": "阶段", "categories": ["A"], "values": ["a&b"] }]
        }]),
    )
    .unwrap();
    let bytes = std::fs::read(&out).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        let Ok(data) = String::from_utf8(data) else {
            continue;
        };
        if data.contains("cx:pt") {
            xml = data;
            break;
        }
    }
    assert!(xml.contains("a&amp;b"), "{xml}");
}

#[test]
fn chartex_series_updates_cache_and_embedding() {
    let src = create_deck("cx-edit");
    let made = tmp("cx-made").with_extension("pptx");
    apply(
        &src,
        &made,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "chartex",
            "layoutId": "treemap",
            "series": [{
                "name": "值",
                "categories": ["甲", "乙"],
                "values": [3, 1]
            }]
        }]),
    )
    .unwrap();
    let tree = inspect_charts(&made);
    let id = tree["slides"][0]["charts"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let edited = tmp("cx-edited").with_extension("pptx");
    apply(
        &made,
        &edited,
        json!([{
            "op": "setChartSeries",
            "id": format!("{id}/series:0"),
            "values": [9, 8]
        }]),
    )
    .unwrap();
    let bytes = std::fs::read(&edited).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut saw_chart = false;
    let mut saw_embed = false;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let name = file.name().to_string();
        if name.contains("chartEx") && name.ends_with(".xml") {
            let mut text = String::new();
            file.read_to_string(&mut text).unwrap();
            assert!(text.contains(">9</cx:pt>"), "{text}");
            saw_chart = true;
        }
        if name.ends_with(".xlsx") {
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let mut inner = ZipArchive::new(Cursor::new(data)).unwrap();
            for j in 0..inner.len() {
                let mut part = inner.by_index(j).unwrap();
                if !part.name().ends_with(".xml") {
                    continue;
                }
                let mut xml = String::new();
                part.read_to_string(&mut xml).unwrap();
                if xml.contains(">9<") && xml.contains(">8<") {
                    saw_embed = true;
                }
            }
        }
    }
    assert!(saw_chart && saw_embed);
}

fn strip_lvl(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<cx:lvl") {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let end = after.find("</cx:lvl>").expect("cx:lvl");
        rest = &after[end + "</cx:lvl>".len()..];
    }
    out.push_str(rest);
    out
}

fn rewrite_chart(src: &Path, dest: &Path, text: &str) {
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zout = ZipWriter::new(&mut buf);
        let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for i in 0..zin.len() {
            let mut file = zin.by_index(i).unwrap();
            let name = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "ppt/charts/chartEx1.xml" {
                data = text.as_bytes().to_vec();
            }
            zout.start_file(name, opt).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(dest, buf.into_inner()).unwrap();
}

#[test]
fn chartex_without_cache_reads_the_embedding() {
    let src = create_deck("cx-bare");
    let made = tmp("cx-bare-made").with_extension("pptx");
    apply(
        &src,
        &made,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "chartex",
            "layoutId": "treemap",
            "title": "树",
            "series": [{ "name": "值", "categories": ["甲", "乙"], "values": [5, 2] }]
        }]),
    )
    .unwrap();
    let chart =
        strip_lvl(&String::from_utf8(part_bytes(&made, "ppt/charts/chartEx1.xml")).unwrap());
    assert!(!chart.contains("<cx:lvl"), "{chart}");
    let bare = tmp("cx-bare-gone").with_extension("pptx");
    rewrite_chart(&made, &bare, &chart);
    let ser = &inspect_charts(&bare)["slides"][0]["charts"][0]["series"][0];
    assert_eq!(ser["categories"], json!(["甲", "乙"]));
    assert_eq!(ser["values"], json!([5, 2]));
    assert_eq!(ser["name"], "值");
    assert_eq!(ser["valRef"], "Sheet1!$B$2:$B$3");
}

#[test]
fn powerpoint_saved_histogram_choice_is_the_chart() {
    let src = create_deck("cx-ac");
    let made = tmp("cx-ac-made").with_extension("pptx");
    apply(
        &src,
        &made,
        json!([{
            "op": "insertChart",
            "id": "slide:1",
            "type": "chartex",
            "layoutId": "clusteredColumn",
            "title": "直方",
            "series": [{ "name": "值", "categories": ["甲", "乙"], "values": [5, 2] }]
        }]),
    )
    .unwrap();
    let xml = String::from_utf8(part_bytes(&made, "ppt/slides/slide1.xml")).unwrap();
    let start = xml.find("<p:graphicFrame").expect("frame");
    let end = xml[start..].find("</p:graphicFrame>").expect("frame end")
        + start
        + "</p:graphicFrame>".len();
    let inner = &xml[start..end];
    let wrapped = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:cx7="http://schemas.microsoft.com/office/drawing/2016/5/13/chartex" Requires="cx7">{inner}</mc:Choice><mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="90" name="海报"/></p:nvPicPr></p:pic></mc:Fallback></mc:AlternateContent>"#
    );
    let slide = format!("{}{wrapped}{}", &xml[..start], &xml[end..]);
    let packed = tmp("cx-ac").with_extension("pptx");
    let bytes = std::fs::read(&made).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zout = ZipWriter::new(&mut buf);
        let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for i in 0..zin.len() {
            let mut file = zin.by_index(i).unwrap();
            let name = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "ppt/slides/slide1.xml" {
                data = slide.as_bytes().to_vec();
            }
            zout.start_file(name, opt).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(&packed, buf.into_inner()).unwrap();
    let tree = inspect_charts(&packed);
    let slide_node = &tree["slides"][0];
    assert_eq!(slide_node["chartCount"], 1);
    assert_eq!(slide_node["pictureCount"], 0);
    assert_eq!(slide_node["charts"][0]["layoutId"], "clusteredColumn");
    let id = slide_node["charts"][0]["id"].as_str().unwrap();
    let edited = tmp("cx-ac-set").with_extension("pptx");
    apply(
        &packed,
        &edited,
        json!([{
            "op": "setChartSeries",
            "id": format!("{id}/series:0"),
            "values": [7, 8]
        }]),
    )
    .unwrap();
    let after = String::from_utf8(part_bytes(&edited, "ppt/slides/slide1.xml")).unwrap();
    assert!(after.contains(r#"Requires="cx7""#), "{after}");
    assert!(after.contains("海报"), "{after}");
    assert_eq!(
        inspect_charts(&edited)["slides"][0]["charts"][0]["series"][0]["values"],
        json!([7, 8])
    );
}


#[test]
fn combo_secondary_and_volume_stock() {
    let src = create_deck("combo4");
    let out = tmp("combo4").with_extension("pptx");
    apply(
        &src,
        &out,
        json!([
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "combo",
                "x": 914400,
                "y": 200000,
                "cx": 3657600,
                "cy": 1828800,
                "series": [
                    { "type": "col", "name": "柱", "categories": ["A", "B"], "values": [1, 2] },
                    {
                        "type": "line",
                        "name": "线",
                        "categories": ["A", "B"],
                        "values": [10, 20],
                        "axis": "secondary"
                    }
                ]
            },
            {
                "op": "insertChart",
                "id": "slide:1",
                "type": "stock",
                "stockKind": "vohlc",
                "x": 914400,
                "y": 2200000,
                "cx": 3657600,
                "cy": 1828800,
                "series": [
                    { "name": "成交量", "categories": ["甲", "乙"], "values": [80, 95] },
                    { "name": "开", "categories": ["甲", "乙"], "values": [18, 22] },
                    { "name": "高", "categories": ["甲", "乙"], "values": [30, 40] },
                    { "name": "低", "categories": ["甲", "乙"], "values": [10, 15] },
                    { "name": "收", "categories": ["甲", "乙"], "values": [20, 25] }
                ]
            }
        ]),
    )
    .unwrap();
    let tree = inspect_charts(&out);
    let charts = tree["slides"][0]["charts"].as_array().unwrap();
    let combo = charts.iter().find(|c| c["type"] == "combo").unwrap();
    assert_eq!(combo["series"][1]["axis"], "secondary");
    let stock = charts.iter().find(|c| c["type"] == "stock").unwrap();
    assert_eq!(stock["stockKind"], "vohlc");
    let cxml = String::from_utf8(part_bytes(&out, "ppt/charts/chart1.xml")).unwrap();
    assert!(cxml.contains("lineChart") && cxml.contains("barChart"));
    assert!(cxml.contains(r#"<c:axId val="3"/>"#));
    let sxml = String::from_utf8(part_bytes(&out, "ppt/charts/chart2.xml")).unwrap();
    assert!(sxml.contains("barChart") && sxml.contains("stockChart"));
    assert!(sxml.contains("upDownBars"));
}
