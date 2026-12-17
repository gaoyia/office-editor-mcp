//! 单元格渐变的领域契约、原生 XML 和共享样式隔离。

use std::io::{Cursor, Read, Write};

use ooxp::{run_bytes, ByteOutput, Error, ErrorCode, Lang};
use serde_json::{json, Value};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const STYLES: &str = "xl/styles.xml";

fn bytes(output: ByteOutput) -> Vec<u8> {
    let ByteOutput::Bytes { bytes, .. } = output else {
        panic!("应返回工作簿字节");
    };
    bytes
}

fn create(workbook: Value) -> Vec<u8> {
    let request = json!({
        "schemaVersion": 1, "action": "create", "path": "gradient.xlsx", "workbook": workbook
    });
    bytes(run_bytes(&request.to_string(), None, &[]).unwrap())
}

fn base_book() -> Vec<u8> {
    create(json!({
        "sheets": [{
            "name": "Sheet1",
            "cells": [{ "ref": "A1", "value": 9 }, { "ref": "B1", "value": 8 }]
        }]
    }))
}

fn apply(package: &[u8], ops: Value) -> Result<ByteOutput, Error> {
    let request = json!({
        "schemaVersion": 1, "action": "apply", "path": "gradient.xlsx",
        "output": "result.xlsx", "ops": ops
    });
    run_bytes(&request.to_string(), Some(package), &[])
}

fn inspect(package: &[u8], scope: Value) -> Value {
    let request = json!({
        "schemaVersion": 1, "action": "inspect", "path": "gradient.xlsx", "scope": scope
    });
    let ByteOutput::Inspect(tree) = run_bytes(&request.to_string(), Some(package), &[]).unwrap()
    else {
        panic!("应返回检查树");
    };
    tree
}

fn inspect_cells(package: &[u8]) -> Value {
    inspect(
        package,
        json!({ "sheet": "Sheet1", "range": "A1:B1", "cellStyles": true }),
    )
}

fn part_text(package: &[u8], name: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    let mut text = String::new();
    zip.by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn replace_gradient(package: &[u8], replacement: &str) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(package)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for idx in 0..input.len() {
        let mut part = input.by_index(idx).unwrap();
        let name = part.name().to_owned();
        output
            .start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        if name == STYLES {
            let mut xml = String::new();
            part.read_to_string(&mut xml).unwrap();
            let start = xml.find("<gradientFill").unwrap();
            let end = xml.find("</gradientFill>").unwrap() + "</gradientFill>".len();
            xml.replace_range(start..end, replacement);
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut part, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn create_cell_and_named_gradients() {
    let book = create(json!({
        "cellStyles": [{
            "name": "Path",
            "fill": {
                "pattern": "gradient", "type": "path", "left": 0.3, "bottom": 1,
                "stops": [{ "position": 0.75, "color": { "indexed": 4 } }]
            }
        }],
        "sheets": [{
            "name": "Sheet1",
            "cells": [
                { "ref": "A1", "value": 9, "fill": { "pattern": "gradient", "stops": [
                    { "position": 1, "color": { "rgb": "aa3300" } },
                    { "position": 0.4, "color": { "indexed": 64 } },
                    { "position": 0, "color": { "theme": 4, "tint": -0.5 } }
                ] } },
                { "ref": "B1", "value": 8, "namedStyle": "Path" }
            ]
        }]
    }));
    let tree = inspect_cells(&book);
    assert_eq!(tree["cellStyles"][1]["name"], "Path");
    assert!(tree["cellStyles"][1].get("fill").is_none());
    let cells = &tree["sheets"][0]["cells"];
    assert_eq!(
        cells[0]["fill"],
        json!({
            "pattern": "gradient", "type": "linear", "degree": 0.0, "stops": [
                { "position": 0.0, "color": { "theme": 4, "tint": -0.5 } },
                { "position": 0.4, "color": { "indexed": 64 } },
                { "position": 1.0, "color": { "rgb": "FFAA3300" } }
            ]
        })
    );
    assert_eq!(
        cells[1]["fill"],
        json!({
            "pattern": "gradient", "type": "path",
            "left": 0.3, "right": 0.0, "top": 0.0, "bottom": 1.0,
            "stops": [{ "position": 0.75, "color": { "indexed": 4 } }]
        })
    );
    let xml = part_text(&book, STYLES);
    let z = xml.find(r#"<stop position="0">"#).unwrap();
    let m = xml.find(r#"<stop position="0.4">"#).unwrap();
    let n = xml.find(r#"<stop position="1">"#).unwrap();
    assert!(z < m && m < n, "{xml}");
    assert!(xml.contains(r#"<gradientFill type="path""#), "{xml}");
    assert!(xml.contains(r#"<color theme="4" tint="-0.5"/>"#), "{xml}");
    assert!(inspect(&book, json!({}))["sheets"][0]
        .get("cells")
        .is_none());
}

#[test]
fn insert_and_apply_named_gradient() {
    let updated = bytes(
        apply(
            &base_book(),
            json!([
                { "op": "insertCellStyle", "id": "xlsx:workbook", "name": "Linear", "fill": {
                    "pattern": "gradient", "degree": 45.5,
                    "stops": [{ "position": 0.25, "color": { "rgb": "112233" } }]
                } },
                { "op": "setCellNamedStyle", "id": "cell:Sheet1!A1", "style": "cellStyle:2" }
            ]),
        )
        .unwrap(),
    );
    let tree = inspect_cells(&updated);
    assert_eq!(tree["cellStyles"][1]["name"], "Linear");
    assert_eq!(tree["sheets"][0]["cells"][0]["fill"]["degree"], 45.5);
    assert!(tree["sheets"][0]["cells"][1].get("fill").is_none());
}

#[test]
fn replacing_a_shared_gradient_leaves_other_cell_and_styles_unchanged() {
    let mut fill = json!({
        "pattern": "gradient", "degree": 360, "stops": [
            { "position": 0, "color": { "rgb": "11223344" } },
            { "position": 1, "color": { "rgb": "FF556677" } }
        ]
    });
    let sorted = fill.clone();
    fill["stops"].as_array_mut().unwrap().reverse();
    let shared = bytes(
        apply(
            &base_book(),
            json!([
                { "op": "setCellStyle", "id": "cell:Sheet1!A1", "fill": sorted },
                { "op": "setCellStyle", "id": "cell:Sheet1!B1", "fill": fill }
            ]),
        )
        .unwrap(),
    );
    let old_xml = part_text(&shared, STYLES);
    assert_eq!(old_xml.matches("<gradientFill ").count(), 1, "{old_xml}");
    let fill = inspect_cells(&shared)["sheets"][0]["cells"][1]["fill"].clone();
    let updated = bytes(
        apply(
            &shared,
            json!([{
                "op": "setCellStyle", "id": "cell:Sheet1!A1",
                "fill": { "fg": { "rgb": "009900" } }
            }]),
        )
        .unwrap(),
    );
    let tree = inspect_cells(&updated);
    let cells = &tree["sheets"][0]["cells"];
    assert_eq!(cells[0]["fill"]["pattern"], "solid");
    assert_eq!(cells[0]["fill"]["fg"]["rgb"], "FF009900");
    assert_eq!(cells[0]["value"], 9);
    assert_eq!(cells[1]["fill"], fill);
    assert_eq!(cells[1]["value"], 8);
    let xml = part_text(&updated, STYLES);
    let start = old_xml.find("<gradientFill").unwrap();
    let end = old_xml.find("</gradientFill>").unwrap() + "</gradientFill>".len();
    assert!(xml.contains(&old_xml[start..end]));
    let old_sheet = part_text(&shared, "xl/worksheets/sheet1.xml");
    let new_sheet = part_text(&updated, "xl/worksheets/sheet1.xml");
    let b1 = old_sheet
        .split("<c ")
        .find(|c| c.contains(r#"r="B1""#))
        .unwrap();
    assert!(new_sheet.contains(b1));
}

#[test]
fn inspect_existing_default_and_unrepresentable_gradients() {
    let book = bytes(
        apply(
            &base_book(),
            json!([{
                "op": "setCellStyle", "id": "cell:Sheet1!A1",
                "fill": { "pattern": "gradient", "stops": [
                    { "position": 0, "color": { "rgb": "000000" } }
                ] }
            }]),
        )
        .unwrap(),
    );
    let existing = replace_gradient(
        &book,
        r#"<gradientFill><stop position="0.5"><color indexed="3"/></stop></gradientFill>"#,
    );
    let tree = inspect_cells(&existing);
    assert_eq!(
        tree["sheets"][0]["cells"][0]["fill"],
        json!({
            "pattern": "gradient", "type": "linear", "degree": 0.0,
            "stops": [{ "position": 0.5, "color": { "indexed": 3 } }]
        })
    );

    for unreadable in [
        r#"<gradientFill type="future"><stop position="0"><color theme="2"/></stop></gradientFill>"#,
        r#"<gradientFill><stop position="0"><color auto="1"/></stop></gradientFill>"#,
        r#"<gradientFill><stop position="0"><color rgb="FFFF0000" theme="1"/></stop></gradientFill>"#,
        r#"<gradientFill><stop position="0"><color theme="2"/></stop><stop position="0"><color indexed="2"/></stop></gradientFill>"#,
        r#"<gradientFill><stop position="1.5"><color theme="2"/></stop></gradientFill>"#,
    ] {
        let old = replace_gradient(&book, unreadable);
        let updated = bytes(
            apply(
                &old,
                json!([{
                    "op": "setCellStyle", "id": "cell:Sheet1!B1", "font": { "bold": true }
                }]),
            )
            .unwrap(),
        );
        assert!(part_text(&updated, STYLES).contains(unreadable));
        assert_eq!(
            inspect_cells(&updated)["sheets"][0]["cells"][0]["fill"],
            json!({ "pattern": "gradient" })
        );
    }
}

#[test]
fn invalid_gradients_report_the_exact_field() {
    let book = base_book();
    let stop = json!({ "position": 0, "color": { "rgb": "000000" } });
    let valid = json!({ "pattern": "gradient", "stops": [stop] });
    for (field, value) in [
        ("type", json!("radial")),
        ("type", Value::Null),
        ("degree", json!(360.1)),
        ("degree", json!("90")),
        ("left", json!(0.1)),
        ("fg", json!({ "rgb": "FFFFFF" })),
        ("bg", json!({ "indexed": 0 })),
        ("stops", json!([])),
    ] {
        let mut fill = valid.clone();
        fill[field] = value;
        assert_invalid_fill(&book, fill, field);
    }
    assert_invalid_fill(
        &book,
        json!({ "pattern": "gradient", "type": "path", "right": -0.1, "stops": [stop] }),
        "right",
    );
    assert_invalid_fill(
        &book,
        json!({ "pattern": "gradient", "type": "path", "degree": 0, "stops": [stop] }),
        "degree",
    );
    assert_invalid_fill(
        &book,
        json!({ "pattern": "gradient", "stops": [stop, { "position": -0.0, "color": { "theme": 2 } }] }),
        "stops[1].position",
    );
    assert_invalid_fill(
        &book,
        json!({ "pattern": "gradient", "stops": [{ "position": 1.1, "color": { "theme": 2 } }] }),
        "stops[0].position",
    );
    assert_invalid_fill(
        &book,
        json!({ "pattern": "gradient", "stops": [{ "position": 0, "color": { "theme": 2, "rgb": "FFFFFF" } }] }),
        "stops[0].color",
    );
    assert_invalid_fill(
        &book,
        json!({ "pattern": "gradient", "stops": [{ "position": 0 }] }),
        "stops[0].color",
    );
}

fn assert_invalid_fill(book: &[u8], fill: Value, field: &str) {
    let ops = json!([{ "op": "setCellStyle", "id": "cell:Sheet1!A1", "fill": fill }]);
    let error = apply(book, ops).unwrap_err();
    assert_eq!(error.code(), ErrorCode::InvalidField);
    assert_eq!(
        error.to_json(Lang::En)["error"]["path"],
        format!("ops[0].fill.{field}")
    );
}

#[test]
fn conditional_format_does_not_accept_gradients() {
    let error = apply(
        &base_book(),
        json!([{
            "op": "insertConditionalFormat", "id": "sheet:Sheet1",
            "sqref": "A1", "type": "expression", "formulas": ["TRUE"],
            "dxf": { "fill": { "pattern": "gradient" } }
        }]),
    )
    .unwrap_err();
    assert_eq!(error.code(), ErrorCode::InvalidField);
    assert_eq!(
        error.to_json(Lang::En)["error"]["path"],
        "ops[0].dxf.fill.pattern"
    );
}
