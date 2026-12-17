//! 工作表与图表工作表上的原生圆角和填充。

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use ooxp::{run_bytes, ByteOutput, Error, ErrorCode};
use serde_json::{json, Value};

fn create(shapes: Value) -> Result<Vec<u8>, Error> {
    let request = json!({
        "action": "create", "path": "book.xlsx",
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "cells": [{ "ref": "A1", "value": 1 }],
            "shapes": shapes
        }]}
    });
    document_bytes(&request, None)
}

fn apply(input: &[u8], ops: Value) -> Result<Vec<u8>, Error> {
    let request = json!({ "action": "apply", "path": "book.xlsx", "ops": ops });
    document_bytes(&request, Some(input))
}

fn document_bytes(request: &Value, input: Option<&[u8]>) -> Result<Vec<u8>, Error> {
    let ByteOutput::Bytes { bytes, .. } = run_bytes(&request.to_string(), input, &[])? else {
        panic!("应返回文档字节");
    };
    Ok(bytes)
}

fn inspect(input: &[u8]) -> Value {
    let request = json!({
        "action": "inspect", "path": "book.xlsx",
        "scope": { "shapes": true, "textBoxes": true, "groups": true }
    });
    let ByteOutput::Inspect(tree) = run_bytes(&request.to_string(), Some(input), &[]).unwrap()
    else {
        panic!("应返回查看树");
    };
    tree
}

fn members(input: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut member = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            (member.name().to_owned(), bytes)
        })
        .collect()
}

fn only_changed_part(before: &[u8], after: &[u8], expected_element: &str) -> String {
    let before = members(before);
    let after = members(after);
    assert!(before.keys().eq(after.keys()));
    let changed: Vec<_> = after
        .iter()
        .filter(|(name, bytes)| *bytes != &before[*name])
        .collect();
    assert_eq!(changed.len(), 1);
    let (name, bytes) = changed[0];
    assert!(name.starts_with("xl/drawings/"), "{name}");
    let xml = std::str::from_utf8(bytes).unwrap();
    assert!(xml.contains(expected_element), "{xml}");
    xml.to_owned()
}

#[test]
fn create_round_rect_and_patch_grouped_shape_locally() {
    let gradient = json!({
        "type": "grad", "ang": 5400000, "alpha": 80000,
        "stops": [
            { "pos": 0, "color": "1166CC" },
            { "pos": 14000, "color": "1166CC" },
            { "pos": 14001, "color": "F7FAFF" },
            { "pos": 100000, "color": "F7FAFF" }
        ]
    });
    let initial = create(json!([
        {
            "from": "B2", "anchor": "twoCell", "to": "F8",
            "text": "带圆角的卡片", "prst": "roundRect", "adj": 12500, "fill": gradient
        },
        { "from": "G7", "text": "保持不变", "fill": "FEF1CC" }
    ]))
    .unwrap();
    let tree = inspect(&initial);
    let shape = &tree["sheets"][0]["shapes"][0];
    let other = &tree["sheets"][0]["shapes"][1];
    let shape_id = &shape["id"];
    let other_id = &other["id"];
    assert_eq!(shape["adj"], 12500);
    assert_eq!(shape["fill"], gradient);
    assert_eq!(other["fill"], json!({ "type": "solid", "color": "FEF1CC" }));
    assert!(other.get("adj").is_none());
    let grouped = apply(
        &initial,
        json!([{ "op": "groupShapes", "id": "sheet:Sheet1", "ids": [shape_id, other_id] }]),
    )
    .unwrap();
    let original = inspect(&grouped);
    let patched = apply(
        &grouped,
        json!([
            { "op": "setShapeGeom", "id": shape_id, "adj": 0 },
            { "op": "setShapeFill", "id": shape_id, "color": "abcdef", "alpha": 45000 }
        ]),
    )
    .unwrap();

    let mut expected = original.clone();
    let shape = &mut expected["sheets"][0]["shapes"][0];
    shape["adj"] = json!(0);
    shape["fill"] = json!({ "type": "solid", "color": "ABCDEF", "alpha": 45000 });
    assert_eq!(inspect(&patched), expected);
    let xml = only_changed_part(&grouped, &patched, "<xdr:grpSp>");
    assert!(xml.contains(r#"<a:gd name="adj" fmla="val 0"/>"#), "{xml}");

    let reset = apply(
        &patched,
        json!([
            { "op": "setShapeGeom", "id": shape_id, "adj": null },
            { "op": "setShapeFill", "id": shape_id, "fill": null }
        ]),
    )
    .unwrap();
    let shape = expected["sheets"][0]["shapes"][0].as_object_mut().unwrap();
    shape.remove("adj");
    shape.insert("fill".into(), Value::Null);
    assert_eq!(inspect(&reset), expected);
    let xml = only_changed_part(&patched, &reset, "<a:noFill/>");
    assert!(
        xml.contains(r#"<a:prstGeom prst="roundRect"><a:avLst/>"#),
        "{xml}"
    );
}

#[test]
fn chart_sheet_and_text_box_use_native_fill() {
    let input = create(json!([])).unwrap();
    let inserted = apply(
        &input,
        json!([
            {
                "op": "insertChartSheet", "id": "xlsx:workbook",
                "name": "销售图", "dataFrom": "A10", "type": "col",
                "series": [{ "name": "季度", "categories": ["一"], "values": [3] }]
            },
            {
                "op": "insertShape", "id": "sheet:销售图",
                "fromX": 0.1, "fromY": 0.2, "toX": 0.6, "toY": 0.7,
                "prst": "roundRect", "adj": 50000, "fill": null, "text": "图中说明"
            },
            {
                "op": "insertTextBox", "id": "sheet:销售图",
                "fromX": 0.2, "fromY": 0.3, "toX": 0.6, "toY": 0.5,
                "text": "文本框"
            }
        ]),
    )
    .unwrap();
    let mut expected = inspect(&inserted);
    let chart_sheet = &expected["sheets"][1];
    let shape = &chart_sheet["shapes"][0];
    assert_eq!(shape["anchor"], "relSize");
    assert_eq!(shape["fromX"], 0.1);
    assert_eq!(shape["adj"], 50000);
    assert!(shape["fill"].is_null());

    let grad = json!({
        "type": "grad", "ang": 0,
        "stops": [{ "pos": 0, "color": "111111" }, { "pos": 100000, "color": "FFFFFF" }]
    });
    let output = apply(
        &inserted,
        json!([
            { "op": "setShapeGeom", "id": shape["id"], "adj": 7654 },
            { "op": "setShapeFill", "id": shape["id"], "fill": grad, "alpha": 66000 },
            { "op": "setShapeFill", "id": chart_sheet["textBoxes"][0]["id"],
              "fill": { "type": "solid", "color": "8ACA9B", "alpha": 0 } }
        ]),
    )
    .unwrap();
    let chart_sheet = &mut expected["sheets"][1];
    chart_sheet["shapes"][0]["adj"] = json!(7654);
    chart_sheet["shapes"][0]["fill"] = grad;
    chart_sheet["shapes"][0]["fill"]["alpha"] = json!(66000);
    chart_sheet["textBoxes"][0]["fill"] = json!({ "type": "solid", "color": "8ACA9B", "alpha": 0 });
    assert_eq!(inspect(&output), expected);
    let xml = only_changed_part(&inserted, &output, "<cdr:relSizeAnchor>");
    assert!(
        xml.contains(r#"<a:gd name="adj" fmla="val 7654"/>"#),
        "{xml}"
    );
    assert!(xml.contains(r#"<a:alpha val="66000"/>"#), "{xml}");
}

#[test]
fn shape_style_rejects_invalid_input() {
    for (shape, path, code) in [
        (
            json!({ "from": "A2", "adj": 100 }),
            "adj",
            ErrorCode::InvalidField,
        ),
        (
            json!({ "from": "A2", "prst": "roundRect", "adj": 50001 }),
            "adj",
            ErrorCode::TruncatedLimit,
        ),
        (
            json!({ "from": "A2", "prst": "roundRect", "adj": null }),
            "adj",
            ErrorCode::InvalidField,
        ),
        (
            json!({ "from": "A2", "fill": { "type": "blip", "file": "pic.png" } }),
            "fill.type",
            ErrorCode::InvalidField,
        ),
    ] {
        let err = create(json!([shape])).unwrap_err();
        assert_eq!(err.code(), code);
        assert_eq!(
            err.field_path(),
            Some(format!("workbook.sheets[0].shapes[0].{path}").as_str())
        );
    }

    let input = create(json!([{ "from": "A2", "prst": "ellipse" }])).unwrap();
    let tree = inspect(&input);
    let id = &tree["sheets"][0]["shapes"][0]["id"];
    for (op, code) in [
        (
            json!({ "op": "setShapeGeom", "id": id, "adj": 100 }),
            ErrorCode::InvalidField,
        ),
        (
            json!({ "op": "setShapeGeom", "id": id }),
            ErrorCode::InvalidField,
        ),
        (
            json!({ "op": "setShapeGeom", "id": "sheet:Sheet1/sp:1", "adj": null }),
            ErrorCode::InvalidId,
        ),
        (
            json!({ "op": "setShapeGeom", "id": "sheet:Sheet1/shape:999", "adj": null }),
            ErrorCode::IdNotFound,
        ),
        (
            json!({ "op": "setShapeFill", "id": id, "color": "FFFFFF", "fill": null }),
            ErrorCode::InvalidField,
        ),
        (
            json!({ "op": "setShapeFill", "id": id, "fill": null, "alpha": 1 }),
            ErrorCode::InvalidField,
        ),
        (
            json!({ "op": "setShapeFill", "id": id, "fill": { "type": "blip", "file": "pic.png" }, "alpha": 1 }),
            ErrorCode::InvalidField,
        ),
        (
            json!({ "op": "insertShape", "id": "sheet:Sheet1", "from": "A6", "fill": { "type": "blip", "file": "pic.png" } }),
            ErrorCode::InvalidField,
        ),
    ] {
        assert_eq!(apply(&input, json!([op])).unwrap_err().code(), code);
    }
}
