//! 工作表文本框与 SmartArt：名单、插删改、锚点、跨格式拒绝。

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode, RunOutput};
use serde_json::{json, Value};

const UID_LIST: &str = "urn:microsoft.com/office/officeart/2005/8/layout/default";

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-xlsx-shapes");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tmp(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    tmp_dir().join(format!("{tag}-{n}.xlsx"))
}

fn create_book(tag: &str) -> PathBuf {
    let path = tmp(tag);
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [{ "ref": "A1", "value": 1 }]
            }]
        }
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

fn inspect_scope(path: &Path, scope: Value) -> Value {
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": scope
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

#[test]
fn default_counts_and_empty_lists() {
    let path = create_book("bare");
    let tree = inspect_bare(&path);
    assert_eq!(tree["textBoxCount"], 0);
    assert_eq!(tree["shapeCount"], 0);
    assert_eq!(tree["connectorCount"], 0);
    assert_eq!(tree["smartArtCount"], 0);
    assert_eq!(tree["sheets"][0]["textBoxCount"], 0);
    assert_eq!(tree["sheets"][0]["shapeCount"], 0);
    assert_eq!(tree["sheets"][0]["connectorCount"], 0);
    assert_eq!(tree["sheets"][0]["smartArtCount"], 0);
    assert!(tree["sheets"][0].get("textBoxes").is_none());
    assert!(tree["sheets"][0].get("shapes").is_none());
    assert!(tree["sheets"][0].get("connectors").is_none());
    assert!(tree["sheets"][0].get("smartArts").is_none());

    let listed = inspect_scope(
        &path,
        json!({ "textBoxes": true, "shapes": true, "connectors": true, "smartArt": true }),
    );
    assert_eq!(listed["sheets"][0]["textBoxes"], json!([]));
    assert_eq!(listed["sheets"][0]["shapes"], json!([]));
    assert_eq!(listed["sheets"][0]["connectors"], json!([]));
    assert_eq!(listed["sheets"][0]["smartArts"], json!([]));
}

#[test]
fn insert_textbox_set_text_delete() {
    let src = create_book("box");
    let inserted = tmp("box-ins");
    apply(
        &src,
        &inserted,
        json!([{
            "op": "insertTextBox",
            "id": "sheet:Sheet1",
            "from": "B2",
            "text": "你好"
        }]),
    )
    .unwrap();
    let tree = inspect_scope(&inserted, json!({ "textBoxes": true }));
    assert_eq!(tree["textBoxCount"], 1);
    assert_eq!(tree["sheets"][0]["textBoxCount"], 1);
    let boxes = tree["sheets"][0]["textBoxes"].as_array().unwrap();
    assert_eq!(boxes.len(), 1);
    assert_eq!(
        object_keys(&boxes[0])[..4],
        ["id", "cNvPrId", "name", "anchor"]
    );
    assert_eq!(boxes[0]["anchor"], "oneCell");
    assert_eq!(boxes[0]["from"], "B2");
    assert_eq!(boxes[0]["text"], "你好");
    assert_eq!(boxes[0]["stable"], true);
    let id = boxes[0]["id"].as_str().unwrap().to_string();
    assert!(id.starts_with("sheet:Sheet1/sp:"));

    let patched = tmp("box-text");
    apply(
        &inserted,
        &patched,
        json!([{ "op": "setShapeText", "id": id, "text": "改过" }]),
    )
    .unwrap();
    let after = inspect_scope(&patched, json!({ "textBoxes": true }));
    assert_eq!(after["sheets"][0]["textBoxes"][0]["text"], "改过");

    let gone = tmp("box-del");
    apply(
        &patched,
        &gone,
        json!([{ "op": "deleteTextBox", "id": after["sheets"][0]["textBoxes"][0]["id"] }]),
    )
    .unwrap();
    let empty = inspect_scope(&gone, json!({ "textBoxes": true }));
    assert_eq!(empty["textBoxCount"], 0);
    assert_eq!(empty["sheets"][0]["textBoxes"], json!([]));
}

#[test]
fn insert_smartart_list_and_delete() {
    let src = create_book("art");
    let inserted = tmp("art-ins");
    apply(
        &src,
        &inserted,
        json!([{
            "op": "insertSmartArt",
            "id": "sheet:Sheet1",
            "layout": "list",
            "from": "D4"
        }]),
    )
    .unwrap();
    let tree = inspect_scope(&inserted, json!({ "smartArt": true }));
    assert_eq!(tree["smartArtCount"], 1);
    let arts = tree["sheets"][0]["smartArts"].as_array().unwrap();
    assert_eq!(arts.len(), 1);
    assert_eq!(arts[0]["layout"], UID_LIST);
    assert_eq!(arts[0]["anchor"], "oneCell");
    assert_eq!(arts[0]["from"], "D4");
    let pts = arts[0]["points"].as_array().unwrap();
    assert!(!pts.is_empty());
    let id = arts[0]["id"].as_str().unwrap().to_string();
    assert!(id.starts_with("sheet:Sheet1/smartdiagram:"));
    let file = std::fs::File::open(&inserted).unwrap();
    let zip = zip::ZipArchive::new(file).unwrap();
    assert!(
        zip.file_names().any(|n| n.contains("diagrams/drawing")),
        "插入后应写出 drawing 缓存"
    );

    let gone = tmp("art-del");
    apply(
        &inserted,
        &gone,
        json!([{ "op": "deleteSmartArt", "id": id }]),
    )
    .unwrap();
    let empty = inspect_scope(&gone, json!({ "smartArt": true }));
    assert_eq!(empty["smartArtCount"], 0);
    assert_eq!(empty["sheets"][0]["smartArts"], json!([]));
}

#[test]
fn insert_textbox_requires_from() {
    let src = create_book("nofrom");
    let out = tmp("nofrom-out");
    let err = apply(
        &src,
        &out,
        json!([{ "op": "insertTextBox", "id": "sheet:Sheet1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!out.exists());
}

#[test]
fn create_rejects_textboxes_and_smartarts() {
    let path = tmp("create-bad");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [],
                "textBoxes": [{ "text": "框" }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [],
                "smartArts": [{ "layout": "list" }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [],
                "shapes": [{ "prst": "rect" }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [],
                "connectors": [{ "prst": "line" }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn word_box_attrs_and_smartart_pos_rejected() {
    let src = create_book("reject");
    let out = tmp("reject-out");
    let err = apply(
        &src,
        &out,
        json!([{ "op": "setTextBoxWrap", "id": "sheet:Sheet1/sp:2", "wrap": "square" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &src,
        &out,
        json!([{ "op": "setSmartArtPos", "id": "sheet:Sheet1/smartdiagram:3", "x": 0, "y": 0 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn set_shape_text_needs_textbox_id() {
    let src = create_book("badid");
    let out = tmp("badid-out");
    let err = apply(
        &src,
        &out,
        json!([{ "op": "setShapeText", "id": "sheet:Sheet1", "text": "x" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn insert_shape_and_connector_roundtrip() {
    let src = create_book("geom");
    let inserted = tmp("geom-ins");
    apply(
        &src,
        &inserted,
        json!([
            {
                "op": "insertShape",
                "id": "sheet:Sheet1",
                "from": "B2",
                "text": "矩形"
            },
            {
                "op": "insertConnector",
                "id": "sheet:Sheet1",
                "from": "D4"
            }
        ]),
    )
    .unwrap();
    let tree = inspect_scope(
        &inserted,
        json!({ "textBoxes": true, "shapes": true, "connectors": true }),
    );
    assert_eq!(tree["shapeCount"], 1);
    assert_eq!(tree["connectorCount"], 1);
    assert_eq!(tree["textBoxCount"], 0);
    assert_eq!(tree["sheets"][0]["textBoxes"], json!([]));
    let shapes = tree["sheets"][0]["shapes"].as_array().unwrap();
    assert_eq!(shapes.len(), 1);
    assert!(shapes[0]["id"]
        .as_str()
        .unwrap()
        .starts_with("sheet:Sheet1/shape:"));
    assert_eq!(shapes[0]["prst"], "rect");
    assert_eq!(shapes[0]["text"], "矩形");
    assert_eq!(shapes[0]["from"], "B2");
    assert_eq!(shapes[0]["stable"], true);
    let cxns = tree["sheets"][0]["connectors"].as_array().unwrap();
    assert_eq!(cxns.len(), 1);
    assert!(cxns[0]["id"]
        .as_str()
        .unwrap()
        .starts_with("sheet:Sheet1/cxn:"));
    assert_eq!(cxns[0]["prst"], "straightConnector1");
    assert!(cxns[0].get("text").is_none());
    let shape_id = shapes[0]["id"].as_str().unwrap().to_string();
    let cxn_id = cxns[0]["id"].as_str().unwrap().to_string();

    let patched = tmp("geom-text");
    apply(
        &inserted,
        &patched,
        json!([
            { "op": "setShapeText", "id": shape_id, "text": "改过" },
            { "op": "setTextBoxSize", "id": shape_id, "cx": 2000000, "cy": 1000000 }
        ]),
    )
    .unwrap();
    let after = inspect_scope(&patched, json!({ "shapes": true, "connectors": true }));
    assert_eq!(after["sheets"][0]["shapes"][0]["text"], "改过");
    assert_eq!(after["sheets"][0]["shapes"][0]["cx"], 2_000_000);
    let shape_id = after["sheets"][0]["shapes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let gone = tmp("geom-del");
    apply(
        &patched,
        &gone,
        json!([
            { "op": "deleteShape", "id": shape_id },
            { "op": "deleteConnector", "id": cxn_id }
        ]),
    )
    .unwrap();
    let empty = inspect_scope(&gone, json!({ "shapes": true, "connectors": true }));
    assert_eq!(empty["shapeCount"], 0);
    assert_eq!(empty["connectorCount"], 0);
    assert_eq!(empty["sheets"][0]["shapes"], json!([]));
    assert_eq!(empty["sheets"][0]["connectors"], json!([]));
}

#[test]
fn insert_shape_requires_from() {
    let src = create_book("noshape");
    let out = tmp("noshape-out");
    let err = apply(
        &src,
        &out,
        json!([{ "op": "insertShape", "id": "sheet:Sheet1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!out.exists());
}

#[test]
fn insert_shape_rejects_xy_and_connector_prst() {
    let src = create_book("badprst");
    let out = tmp("badprst-out");
    let err = apply(
        &src,
        &out,
        json!([{ "op": "insertShape", "id": "sheet:Sheet1", "from": "A1", "x": 0, "y": 0 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &src,
        &out,
        json!([{
            "op": "insertShape",
            "id": "sheet:Sheet1",
            "from": "A1",
            "prst": "straightConnector1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn delete_shape_rejects_textbox_id_and_set_text_rejects_cxn() {
    let src = create_book("badid2");
    let out = tmp("badid2-out");
    let err = apply(
        &src,
        &out,
        json!([{ "op": "deleteShape", "id": "sheet:Sheet1/sp:2" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &src,
        &out,
        json!([{ "op": "setShapeText", "id": "sheet:Sheet1/cxn:3", "text": "x" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    assert!(!out.exists());
}

fn drawing_xml(path: &Path) -> String {
    let file = std::fs::File::open(path).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let mut part = zip.by_name("xl/drawings/drawing1.xml").unwrap();
    let mut s = String::new();
    part.read_to_string(&mut s).unwrap();
    s
}

#[test]
fn group_and_ungroup_keep_child_ids() {
    let src = create_book("grp");
    let inserted = tmp("grp-ins");
    apply(
        &src,
        &inserted,
        json!([
            { "op": "insertShape", "id": "sheet:Sheet1", "from": "B2", "text": "甲" },
            { "op": "insertShape", "id": "sheet:Sheet1", "from": "E4", "text": "乙" }
        ]),
    )
    .unwrap();
    let tree = inspect_scope(&inserted, json!({ "shapes": true }));
    let a = tree["sheets"][0]["shapes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let b = tree["sheets"][0]["shapes"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let grouped = tmp("grp-out");
    apply(
        &inserted,
        &grouped,
        json!([{ "op": "groupShapes", "id": "sheet:Sheet1", "ids": [a, b] }]),
    )
    .unwrap();
    let after = inspect_scope(&grouped, json!({ "shapes": true }));
    let ids: Vec<_> = after["sheets"][0]["shapes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect();
    assert!(ids.contains(&a));
    assert!(ids.contains(&b));
    let xml = drawing_xml(&grouped);
    assert!(xml.contains("<xdr:grpSp"));
    assert!(xml.contains("组合 "));
    assert!(!xml.contains("editAs"));
    assert!(!xml.contains("xdr:nvPr"));

    let dest = tmp("grp-again");
    let err = apply(
        &grouped,
        &dest,
        json!([{ "op": "groupShapes", "id": "sheet:Sheet1", "ids": [a, b] }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!dest.exists());

    let opened = tmp("ungroup-out");
    apply(&grouped, &opened, json!([{ "op": "ungroup", "id": a }])).unwrap();
    let xml2 = drawing_xml(&opened);
    assert!(!xml2.contains("<xdr:grpSp"));
    let tree2 = inspect_scope(&opened, json!({ "shapes": true }));
    let ids2: Vec<_> = tree2["sheets"][0]["shapes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect();
    assert!(ids2.contains(&a));
    assert!(ids2.contains(&b));
}

#[test]
fn group_shape_with_connector_and_rejects() {
    let src = create_book("grpcxn");
    let inserted = tmp("grpcxn-ins");
    apply(
        &src,
        &inserted,
        json!([
            { "op": "insertShape", "id": "sheet:Sheet1", "from": "B2" },
            { "op": "insertConnector", "id": "sheet:Sheet1", "from": "D4" }
        ]),
    )
    .unwrap();
    let tree = inspect_scope(&inserted, json!({ "shapes": true, "connectors": true }));
    let sid = tree["sheets"][0]["shapes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let cid = tree["sheets"][0]["connectors"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let grouped = tmp("grpcxn-out");
    apply(
        &inserted,
        &grouped,
        json!([{ "op": "groupShapes", "id": "sheet:Sheet1", "ids": [sid, cid] }]),
    )
    .unwrap();
    let xml = drawing_xml(&grouped);
    assert!(xml.contains("<xdr:grpSp"));
    assert!(xml.contains("<xdr:cxnSp"));
    let listed = inspect_scope(&grouped, json!({ "shapes": true, "connectors": true }));
    assert_eq!(listed["shapeCount"], 1);
    assert_eq!(listed["connectorCount"], 1);

    let dest = tmp("grp-one");
    let err = apply(
        &inserted,
        &dest,
        json!([{ "op": "groupShapes", "id": "sheet:Sheet1", "ids": [sid] }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!dest.exists());

    let dest = tmp("grp-slide");
    let err = apply(
        &inserted,
        &dest,
        json!([{
            "op": "groupShapes",
            "id": "slide:1",
            "ids": [sid, cid]
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    assert!(!dest.exists());

    let dest = tmp("ungroup-bare");
    let err = apply(&inserted, &dest, json!([{ "op": "ungroup", "id": sid }])).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!dest.exists());
}

#[test]
fn set_shape_runs_cuts_textbox_between_two_anchors() {
    let src = create_book("span");
    let inserted = tmp("span-ins");
    let sentence = "前半这里是很长的中间，包括全部直接损失以及因此产生的合理费用结尾之后";
    apply(
        &src,
        &inserted,
        json!([{
            "op": "insertTextBox",
            "id": "sheet:Sheet1",
            "from": "B2",
            "text": sentence
        }]),
    )
    .unwrap();
    let tree = inspect_scope(&inserted, json!({ "textBoxes": true }));
    let id = tree["sheets"][0]["textBoxes"][0]["id"].as_str().unwrap();
    let out = tmp("span-out");
    apply(
        &inserted,
        &out,
        json!([{
            "op": "setShapeRuns",
            "id": id,
            "runs": [{
                "after": "前半",
                "before": "结尾",
                "color": "FF0000",
                "underline": "sng"
            }]
        }]),
    )
    .unwrap();
    let tree = inspect_scope(&out, json!({ "textBoxes": true }));
    let box_ = &tree["sheets"][0]["textBoxes"][0];
    assert_eq!(box_["text"], sentence);
    let runs = box_["runs"].as_array().unwrap();
    let colored: Vec<_> = runs
        .iter()
        .filter(|run| run["color"] == "FF0000")
        .map(|run| run["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        colored,
        ["这里是很长的中间，包括全部直接损失以及因此产生的合理费用"]
    );
}

fn keys_after<'a>(v: &'a Value, name: &str, n: usize) -> Vec<&'a str> {
    let keys = object_keys(v);
    let at = keys.iter().position(|k| *k == name).unwrap();
    keys[at + 1..at + 1 + n].to_vec()
}

fn body_prs(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<a:bodyPr") {
        let end = rest[start..].find("/>").unwrap();
        out.push(rest[start..start + end + 2].to_string());
        rest = &rest[start + end + 2..];
    }
    out
}

fn rewrite_drawing(path: &Path, from: &str, to: &str) {
    let bytes = std::fs::read(path).unwrap();
    let mut zip_in = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip_out = zip::ZipWriter::new(&mut out);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let name = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "xl/drawings/drawing1.xml" {
                let text = String::from_utf8(data).unwrap().replace(from, to);
                data = text.into_bytes();
            }
            zip_out.start_file(&name, opt).unwrap();
            zip_out.write_all(&data).unwrap();
        }
        zip_out.finish().unwrap();
    }
    std::fs::write(path, out.into_inner()).unwrap();
}

#[test]
fn shape_xfrm_round_trips_flip_and_rotation() {
    let src = create_book("xfrm");
    let plain = tmp("xfrm-plain");
    apply(
        &src,
        &plain,
        json!([{
            "op": "insertShape",
            "id": "sheet:Sheet1",
            "from": "B2",
            "prst": "rect"
        }]),
    )
    .unwrap();
    let plain_xml = drawing_xml(&plain);
    assert!(!plain_xml.contains("flipH"));
    assert!(!plain_xml.contains("flipV"));
    assert!(!plain_xml.contains("rot="));
    let plain_tree = inspect_scope(&plain, json!({ "shapes": true }));
    let plain_shape = &plain_tree["sheets"][0]["shapes"][0];
    assert_eq!(
        keys_after(plain_shape, "cy", 8),
        [
            "flipH",
            "flipV",
            "rot",
            "lineWidth",
            "lineColor",
            "lineDash",
            "fill",
            "prst"
        ]
    );
    assert_eq!(plain_shape["flipH"], false);
    assert_eq!(plain_shape["flipV"], false);
    assert_eq!(plain_shape["rot"], 0);

    let inserted = tmp("xfrm-ins");
    apply(
        &src,
        &inserted,
        json!([
            {
                "op": "insertShape",
                "id": "sheet:Sheet1",
                "from": "B2",
                "prst": "rect",
                "flipH": true,
                "rot": 5400000
            },
            {
                "op": "insertTextBox",
                "id": "sheet:Sheet1",
                "from": "D2",
                "text": "甲",
                "flipV": true
            },
            {
                "op": "insertConnector",
                "id": "sheet:Sheet1",
                "from": "F2",
                "prst": "straightConnector1",
                "rot": 10800000
            }
        ]),
    )
    .unwrap();
    let tree = inspect_scope(
        &inserted,
        json!({ "shapes": true, "textBoxes": true, "connectors": true }),
    );
    let shape = &tree["sheets"][0]["shapes"][0];
    let box_ = &tree["sheets"][0]["textBoxes"][0];
    let cxn = &tree["sheets"][0]["connectors"][0];
    assert_eq!(shape["flipH"], true);
    assert_eq!(shape["rot"], 5400000);
    assert_eq!(box_["flipV"], true);
    assert_eq!(
        keys_after(box_, "cy", 8),
        [
            "flipH",
            "flipV",
            "rot",
            "lineWidth",
            "lineColor",
            "lineDash",
            "fill",
            "text"
        ]
    );
    assert_eq!(cxn["rot"], 10800000);
    assert_eq!(
        keys_after(cxn, "cy", 8),
        [
            "flipH",
            "flipV",
            "rot",
            "lineWidth",
            "lineColor",
            "lineDash",
            "prst",
            "stable"
        ]
    );
    let xml = drawing_xml(&inserted);
    assert!(xml.contains("flipH=\"1\""));
    assert!(xml.contains("rot=\"5400000\""));
    assert!(xml.contains("flipV=\"1\""));
    assert!(xml.contains("rot=\"10800000\""));

    let shape_id = shape["id"].as_str().unwrap();
    let box_id = box_["id"].as_str().unwrap();
    let cleared = tmp("xfrm-clear");
    apply(
        &inserted,
        &cleared,
        json!([{
            "op": "setShapeXfrm",
            "id": shape_id,
            "flipH": false,
            "rot": 0
        }]),
    )
    .unwrap();
    let after = &inspect_scope(&cleared, json!({ "shapes": true }))["sheets"][0]["shapes"][0];
    assert_eq!(after["flipH"], false);
    assert_eq!(after["rot"], 0);
    let cleared_xml = drawing_xml(&cleared);
    assert!(!cleared_xml.contains("flipH"));
    assert!(!cleared_xml.contains("rot=\"5400000\""));
    assert!(cleared_xml.contains("rot=\"10800000\""));

    rewrite_drawing(&inserted, "rtlCol=\"0\"", "rtlCol=\"0\" vert=\"eaVert\"");
    let before_body = body_prs(&drawing_xml(&inserted));
    assert!(before_body
        .iter()
        .all(|tag| tag.contains("vert=\"eaVert\"")));
    assert!(!before_body.is_empty());
    let kept = tmp("xfrm-vert");
    apply(
        &inserted,
        &kept,
        json!([{
            "op": "setShapeXfrm",
            "id": box_id,
            "flipH": true
        }]),
    )
    .unwrap();
    let kept_xml = drawing_xml(&kept);
    assert_eq!(body_prs(&kept_xml), before_body);
    assert!(kept_xml.contains("flipH=\"1\""));

    let err = apply(
        &inserted,
        &tmp("xfrm-empty"),
        json!([{ "op": "setShapeXfrm", "id": shape_id }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &inserted,
        &tmp("xfrm-pic"),
        json!([{
            "op": "setShapeXfrm",
            "id": "sheet:Sheet1/pic:1",
            "flipH": true
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);

    let created = tmp("xfrm-create");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": created.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [{ "ref": "A1", "value": 1 }],
                "shapes": [{ "from": "B2", "prst": "rect", "flipH": true, "rot": 5400000 }],
                "connectors": [{ "from": "D2", "flipV": false, "rot": 0 }]
            }]
        }
    })
    .to_string())
    .unwrap();
    let created_tree = inspect_scope(&created, json!({ "shapes": true, "connectors": true }));
    assert_eq!(created_tree["sheets"][0]["shapes"][0]["flipH"], true);
    assert_eq!(created_tree["sheets"][0]["shapes"][0]["rot"], 5400000);
    assert_eq!(created_tree["sheets"][0]["connectors"][0]["flipV"], false);
    let created_xml = drawing_xml(&created);
    assert!(created_xml.contains("flipH=\"1\""));
    assert!(created_xml.contains("rot=\"5400000\""));
    assert!(!created_xml.contains("flipV"));

    let doc = tmp("xfrm-docx").with_extension("docx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": doc.to_string_lossy(),
        "format": "docx",
        "document": { "paragraphs": [{ "text": "甲" }] }
    })
    .to_string())
    .unwrap();
    let err = apply(
        &doc,
        &tmp("xfrm-docx-out").with_extension("docx"),
        json!([{ "op": "setShapeXfrm", "id": "para:1", "flipH": true }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &doc,
        &tmp("xfrm-docx-ins").with_extension("docx"),
        json!([{ "op": "insertShape", "id": "para:1/pic:1", "flipH": true }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);

    let ppt = tmp("xfrm-pptx").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": ppt.to_string_lossy(),
        "format": "pptx",
        "presentation": { "slides": [{ "shapes": [{ "text": "甲" }] }] }
    })
    .to_string())
    .unwrap();
    let err = apply(
        &ppt,
        &tmp("xfrm-pptx-out").with_extension("pptx"),
        json!([{ "op": "setShapeXfrm", "id": "slide:1/pic:1", "rot": 60000 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &ppt,
        &tmp("xfrm-pptx-ins").with_extension("pptx"),
        json!([{
            "op": "insertConnector",
            "id": "slide:1/pic:1",
            "flipV": true
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn shape_line_writes_scheme_color_and_dash() {
    let src = create_book("line");
    let made = tmp("line-on");
    apply(
        &src,
        &made,
        json!([
            { "op": "insertShape", "id": "sheet:Sheet1", "from": "B2", "prst": "rect" },
            { "op": "insertTextBox", "id": "sheet:Sheet1", "from": "D2", "text": "甲" },
            { "op": "insertConnector", "id": "sheet:Sheet1", "from": "F2", "prst": "straightConnector1" }
        ]),
    )
    .unwrap();
    let tree = inspect_scope(
        &made,
        json!({ "shapes": true, "textBoxes": true, "connectors": true }),
    );
    let shape_id = tree["sheets"][0]["shapes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let box_id = tree["sheets"][0]["textBoxes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let cxn_id = tree["sheets"][0]["connectors"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let painted = tmp("line-paint");
    apply(
        &made,
        &painted,
        json!([
            {
                "op": "setShapeLine",
                "id": shape_id,
                "color": "accent1",
                "dash": "dash",
                "width": 12700
            },
            {
                "op": "setShapeLine",
                "id": box_id,
                "color": "0000FF",
                "width": 6350
            },
            {
                "op": "setShapeLine",
                "id": cxn_id,
                "color": "tx1",
                "dash": "dot"
            }
        ]),
    )
    .unwrap();
    let tree = inspect_scope(
        &painted,
        json!({ "shapes": true, "textBoxes": true, "connectors": true }),
    );
    let shape = &tree["sheets"][0]["shapes"][0];
    assert_eq!(shape["lineColor"], "accent1");
    assert_eq!(shape["lineDash"], "dash");
    assert_eq!(shape["lineWidth"], 12700);
    let box_ = &tree["sheets"][0]["textBoxes"][0];
    assert_eq!(box_["lineColor"], "0000FF");
    assert!(box_["lineDash"].is_null());
    assert_eq!(box_["lineWidth"], 6350);
    let cxn = &tree["sheets"][0]["connectors"][0];
    assert_eq!(cxn["lineColor"], "tx1");
    assert_eq!(cxn["lineDash"], "dot");
    let xml = drawing_xml(&painted);
    assert!(xml.contains("val=\"accent1\""), "{xml}");
    assert!(xml.contains("prstDash val=\"dash\""), "{xml}");
    assert!(xml.contains("srgbClr val=\"0000FF\""), "{xml}");
    let rgb_start = xml.find("srgbClr val=\"0000FF\"").unwrap();
    let next_ln_end = xml[rgb_start..].find("</a:ln>").unwrap();
    assert!(
        !xml[rgb_start..rgb_start + next_ln_end].contains("prstDash"),
        "{xml}"
    );

    let err = apply(
        &painted,
        &tmp("line-bare"),
        json!([{ "op": "setShapeLine", "id": shape_id, "color": null, "dash": "dash" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn shape_fill_writes_tile_or_stretch() {
    let src = create_book("tile");
    let png = tmp_dir().join("tile.png");
    std::fs::write(&png, PNG_1X1).unwrap();
    let file = png.to_string_lossy().to_string();
    let made = tmp("tile-made");
    apply(
        &src,
        &made,
        json!([
            { "op": "insertShape", "id": "sheet:Sheet1", "from": "B2", "prst": "rect" },
            { "op": "insertTextBox", "id": "sheet:Sheet1", "from": "D2", "text": "甲" },
            {
                "op": "insertConnector",
                "id": "sheet:Sheet1",
                "from": "F2",
                "prst": "straightConnector1"
            }
        ]),
    )
    .unwrap();
    let tree = inspect_scope(
        &made,
        json!({ "shapes": true, "textBoxes": true, "connectors": true }),
    );
    assert_eq!(
        tree["sheets"][0]["shapes"][0]["fill"],
        json!({ "type": "solid", "color": "FFFFFF" })
    );
    assert!(tree["sheets"][0]["connectors"][0].get("fill").is_none());
    let shape_id = tree["sheets"][0]["shapes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let box_id = tree["sheets"][0]["textBoxes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let cxn_id = tree["sheets"][0]["connectors"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let stretched = tmp("tile-stretch");
    apply(
        &made,
        &stretched,
        json!([{
            "op": "setShapeFill",
            "id": shape_id,
            "fill": { "type": "blip", "file": file.clone() }
        }]),
    )
    .unwrap();
    let stretch_xml = drawing_xml(&stretched);
    assert!(
        stretch_xml.contains("<a:stretch><a:fillRect/></a:stretch>"),
        "{stretch_xml}"
    );
    assert!(!stretch_xml.contains("<a:tile"), "{stretch_xml}");
    let tiled = tmp("tile-on");
    apply(
        &stretched,
        &tiled,
        json!([{
            "op": "setShapeFill",
            "id": box_id,
            "fill": {
                "type": "blip",
                "file": file.clone(),
                "tile": { "sx": 50000, "tx": 0 }
            }
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&tiled);
    assert!(xml.contains("<a:tile tx=\"0\" sx=\"50000\"/>"), "{xml}");
    let tree = inspect_scope(&tiled, json!({ "textBoxes": true }));
    let tile = &tree["sheets"][0]["textBoxes"][0]["fill"]["tile"];
    assert_eq!(tile["sx"], 50000);
    assert_eq!(tile["tx"], 0);
    assert!(tile["ty"].is_null());
    assert!(tree["sheets"][0]["textBoxes"][0]["fill"]
        .get("stretch")
        .is_none());
    let recolored = tmp("tile-color");
    apply(
        &tiled,
        &recolored,
        json!([{ "op": "setShapeFill", "id": shape_id, "color": "FF0000" }]),
    )
    .unwrap();
    let tree = inspect_scope(&recolored, json!({ "shapes": true, "textBoxes": true }));
    assert_eq!(
        tree["sheets"][0]["shapes"][0]["fill"],
        json!({ "type": "solid", "color": "FF0000" })
    );
    assert_eq!(
        tree["sheets"][0]["textBoxes"][0]["fill"]["tile"]["sx"],
        50000
    );
    let err = apply(
        &tiled,
        &tmp("tile-cxn"),
        json!([{
            "op": "setShapeFill",
            "id": cxn_id,
            "fill": { "type": "blip", "file": file }
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn group_lists_and_set_shape_xfrm_flips_only_the_group() {
    let src = create_book("grp-xfrm");
    let inserted = tmp("grp-xfrm-ins");
    apply(
        &src,
        &inserted,
        json!([
            { "op": "insertShape", "id": "sheet:Sheet1", "from": "B2", "prst": "rect" },
            { "op": "insertShape", "id": "sheet:Sheet1", "from": "E4", "prst": "rect" }
        ]),
    )
    .unwrap();
    let before = inspect_scope(&inserted, json!({ "shapes": true, "groups": true }));
    assert!(before["sheets"][0]
        .get("groups")
        .unwrap()
        .as_array()
        .unwrap()
        .is_empty());
    let a = before["sheets"][0]["shapes"][0].clone();
    let b = before["sheets"][0]["shapes"][1].clone();
    let grouped = tmp("grp-xfrm-out");
    apply(
        &inserted,
        &grouped,
        json!([{
            "op": "groupShapes",
            "id": "sheet:Sheet1",
            "ids": [a["id"].as_str().unwrap(), b["id"].as_str().unwrap()]
        }]),
    )
    .unwrap();
    let bare = inspect_scope(&grouped, json!({ "shapes": true }));
    assert!(bare["sheets"][0].get("groups").is_none());
    let tree = inspect_scope(&grouped, json!({ "shapes": true, "groups": true }));
    let shapes = tree["sheets"][0]["shapes"].as_array().unwrap();
    let id0 = shapes[0]["id"].as_str().unwrap().to_string();
    let from0 = shapes[0]["from"].clone();
    let id1 = shapes[1]["id"].as_str().unwrap().to_string();
    let from1 = shapes[1]["from"].clone();
    let group = &tree["sheets"][0]["groups"][0];
    assert_eq!(group["flipH"], false);
    assert_eq!(group["rot"], 0);
    let gid = group["id"].as_str().unwrap();
    assert!(gid.contains("/group:"));
    let flipped = tmp("grp-xfrm-flip");
    apply(
        &grouped,
        &flipped,
        json!([{ "op": "setShapeXfrm", "id": gid, "flipH": true }]),
    )
    .unwrap();
    let after = inspect_scope(&flipped, json!({ "shapes": true, "groups": true }));
    assert_eq!(after["sheets"][0]["groups"][0]["flipH"], true);
    assert_eq!(after["sheets"][0]["shapes"][0]["id"], id0);
    assert_eq!(after["sheets"][0]["shapes"][0]["from"], from0);
    assert_eq!(after["sheets"][0]["shapes"][1]["id"], id1);
    assert_eq!(after["sheets"][0]["shapes"][1]["from"], from1);
    let xml = drawing_xml(&flipped);
    assert!(xml.contains("flipH=\"1\""));
    assert!(xml.contains("<a:chOff"));
    assert!(xml.contains("<a:chExt"));
}
