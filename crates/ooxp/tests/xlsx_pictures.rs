//! 工作表图：名单、换/插/删、尺寸、锚点、导出。

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode, RunOutput};
use serde_json::json;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

const PNG_1X1_B: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0x60, 0x60, 0x60, 0x00,
    0x00, 0x00, 0x04, 0x00, 0x01, 0xA3, 0x0A, 0x15, 0xE3, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-xlsx-pictures");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tmp(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    tmp_dir().join(format!("{tag}-{n}"))
}

fn write_png(tag: &str, bytes: &[u8]) -> PathBuf {
    let path = tmp(tag).with_extension("png");
    std::fs::write(&path, bytes).unwrap();
    path
}

fn create_book(tag: &str) -> PathBuf {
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

fn apply(src: &Path, out: &Path, ops: serde_json::Value) -> Result<RunOutput, ooxp::Error> {
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops,
    })
    .to_string())
}

fn inspect_pics(path: &Path) -> serde_json::Value {
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": { "pictures": true }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    tree
}

fn object_keys(v: &serde_json::Value) -> Vec<&str> {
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

fn rewrite_part(path: &Path, name: &str, f: impl FnOnce(Vec<u8>) -> Vec<u8>) {
    let bytes = std::fs::read(path).unwrap();
    let mut zip_in = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    let mut transform = Some(f);
    {
        let mut zip_out = ZipWriter::new(&mut out);
        let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let n = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if n == name {
                data = transform.take().expect("部件只应出现一次")(data);
            }
            zip_out.start_file(&n, opt).unwrap();
            zip_out.write_all(&data).unwrap();
        }
        zip_out.finish().unwrap();
    }
    std::fs::write(path, out.into_inner()).unwrap();
}

fn insert_one(src: &Path, out: &Path, png: &Path) {
    apply(
        src,
        out,
        json!([{
            "op": "insertPicture",
            "id": "sheet:Sheet1",
            "file": png.to_string_lossy(),
            "from": "B2",
            "cx": 914400,
            "cy": 914400
        }]),
    )
    .unwrap();
}

#[test]
fn inspect_picture_count_without_list() {
    let path = create_book("count");
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy()
    })
    .to_string())
    .unwrap() else {
        panic!();
    };
    assert_eq!(tree["pictureCount"], 0);
    assert_eq!(tree["sheets"][0]["pictureCount"], 0);
    assert!(tree["sheets"][0].get("pictures").is_none());
}

#[test]
fn insert_inspect_replace_size_anchor_delete_export() {
    let src = create_book("round");
    let png_a = write_png("a", PNG_1X1);
    let png_b = write_png("b", PNG_1X1_B);
    let inserted = tmp("ins").with_extension("xlsx");
    insert_one(&src, &inserted, &png_a);

    let tree = inspect_pics(&inserted);
    assert_eq!(tree["pictureCount"], 1);
    assert_eq!(tree["sheets"][0]["pictureCount"], 1);
    let pics = tree["sheets"][0]["pictures"].as_array().unwrap();
    assert_eq!(pics.len(), 1);
    assert_eq!(pics[0]["id"], "sheet:Sheet1/pic:1");
    assert_eq!(pics[0]["cNvPrId"], "1");
    assert_eq!(pics[0]["anchor"], "oneCell");
    assert_eq!(pics[0]["from"], "B2");
    assert_eq!(pics[0]["cx"], 914400);
    assert_eq!(pics[0]["cy"], 914400);
    assert_eq!(pics[0]["stable"], true);
    assert_eq!(
        object_keys(&pics[0]),
        [
            "id",
            "cNvPrId",
            "name",
            "anchor",
            "from",
            "fromOffX",
            "fromOffY",
            "cx",
            "cy",
            "flipH",
            "flipV",
            "rot",
            "noChangeAspect",
            "preferRelativeResize",
            "srcL",
            "srcT",
            "srcR",
            "srcB",
            "fillL",
            "fillT",
            "fillR",
            "fillB",
            "bright",
            "contrast",
            "grayscale",
            "biLevel",
            "duotone",
            "hsl",
            "tint",
            "shadow",
            "reflection",
            "glow",
            "softEdge",
            "bevel",
            "scene3d",
            "lineWidth",
            "lineColor",
            "lineDash",
            "prst",
            "avLst",
            "stable",
            "hyperlink"
        ]
    );
    assert!(pics[0]["hyperlink"].is_null());
    assert_eq!(part_bytes(&inserted, "xl/media/image1.png"), PNG_1X1);

    let replaced = tmp("rep").with_extension("xlsx");
    apply(
        &inserted,
        &replaced,
        json!([{
            "op": "replacePicture",
            "id": "sheet:Sheet1/pic:1",
            "file": png_b.to_string_lossy()
        }]),
    )
    .unwrap();
    assert_eq!(part_bytes(&replaced, "xl/media/image2.png"), PNG_1X1_B);
    let after_rep = inspect_pics(&replaced);
    assert_eq!(after_rep["sheets"][0]["pictures"][0]["anchor"], "oneCell");
    assert_eq!(after_rep["sheets"][0]["pictures"][0]["from"], "B2");

    let sized = tmp("size").with_extension("xlsx");
    apply(
        &replaced,
        &sized,
        json!([{
            "op": "setPictureSize",
            "id": "sheet:Sheet1/pic:1",
            "cx": 1828800,
            "cy": 914400
        }]),
    )
    .unwrap();
    let after_size = inspect_pics(&sized);
    assert_eq!(after_size["sheets"][0]["pictures"][0]["cx"], 1828800);
    assert_eq!(after_size["sheets"][0]["pictures"][0]["cy"], 914400);

    let moved = tmp("move").with_extension("xlsx");
    apply(
        &sized,
        &moved,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "from": "D5"
        }]),
    )
    .unwrap();
    let after_move = inspect_pics(&moved);
    assert_eq!(after_move["sheets"][0]["pictures"][0]["from"], "D5");
    assert_eq!(after_move["sheets"][0]["pictures"][0]["anchor"], "oneCell");

    let exported = tmp("exp").with_extension("png");
    run(&json!({
        "schemaVersion": 1,
        "action": "exportMedia",
        "path": moved.to_string_lossy(),
        "id": "sheet:Sheet1/pic:1",
        "output": exported.to_string_lossy()
    })
    .to_string())
    .unwrap();
    assert_eq!(std::fs::read(&exported).unwrap(), PNG_1X1_B);

    let deleted = tmp("del").with_extension("xlsx");
    apply(
        &moved,
        &deleted,
        json!([{ "op": "deletePicture", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap();
    let after_del = inspect_pics(&deleted);
    assert_eq!(after_del["pictureCount"], 0);
    assert_eq!(after_del["sheets"][0]["pictures"], json!([]));
    let names = part_names(&deleted);
    assert!(!names.iter().any(|n| n.starts_with("xl/drawings/")));
    assert!(!names.iter().any(|n| n.starts_with("xl/media/")));
}

#[test]
fn insert_two_cell_and_reject_size() {
    let src = create_book("two");
    let png = write_png("two", PNG_1X1);
    let out = tmp("two-out").with_extension("xlsx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertPicture",
            "id": "sheet:Sheet1",
            "file": png.to_string_lossy(),
            "anchor": "twoCell",
            "from": "A1",
            "to": "C4",
            "cx": 914400,
            "cy": 914400
        }]),
    )
    .unwrap();
    let tree = inspect_pics(&out);
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["anchor"], "twoCell");
    assert_eq!(pic["from"], "A1");
    assert_eq!(pic["to"], "C4");
    assert!(pic.get("cx").is_none());
    assert_eq!(
        object_keys(pic),
        [
            "id",
            "cNvPrId",
            "name",
            "anchor",
            "from",
            "fromOffX",
            "fromOffY",
            "to",
            "toOffX",
            "toOffY",
            "editAs",
            "flipH",
            "flipV",
            "rot",
            "noChangeAspect",
            "preferRelativeResize",
            "srcL",
            "srcT",
            "srcR",
            "srcB",
            "fillL",
            "fillT",
            "fillR",
            "fillB",
            "bright",
            "contrast",
            "grayscale",
            "biLevel",
            "duotone",
            "hsl",
            "tint",
            "shadow",
            "reflection",
            "glow",
            "softEdge",
            "bevel",
            "scene3d",
            "lineWidth",
            "lineColor",
            "lineDash",
            "prst",
            "avLst",
            "stable",
            "hyperlink"
        ]
    );
    assert!(pic["hyperlink"].is_null());
    let err = apply(
        &out,
        &tmp("two-size").with_extension("xlsx"),
        json!([{
            "op": "setPictureSize",
            "id": "sheet:Sheet1/pic:1",
            "cx": 1828800
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let sized = tmp("two-to").with_extension("xlsx");
    apply(
        &out,
        &sized,
        json!([{
            "op": "setPictureSize",
            "id": "sheet:Sheet1/pic:1",
            "to": "E9"
        }]),
    )
    .unwrap();
    let after = inspect_pics(&sized);
    let pic2 = &after["sheets"][0]["pictures"][0];
    assert_eq!(pic2["anchor"], "twoCell");
    assert_eq!(pic2["from"], "A1");
    assert_eq!(pic2["to"], "E9");
}

#[test]
fn convert_one_cell_to_two_cell() {
    let src = create_book("conv");
    let png = write_png("conv", PNG_1X1);
    let one = tmp("conv-one").with_extension("xlsx");
    insert_one(&src, &one, &png);
    let two = tmp("conv-two").with_extension("xlsx");
    apply(
        &one,
        &two,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "anchor": "twoCell",
            "to": "E8"
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&two)["sheets"][0]["pictures"][0];
    assert_eq!(pic["anchor"], "twoCell");
    assert_eq!(pic["from"], "B2");
    assert_eq!(pic["to"], "E8");
}

#[test]
fn insert_and_set_cell_share_sheet() {
    let src = create_book("mix");
    let png = write_png("mix", PNG_1X1);
    let out = tmp("mix-out").with_extension("xlsx");
    apply(
        &src,
        &out,
        json!([
            {
                "op": "insertPicture",
                "id": "sheet:Sheet1",
                "file": png.to_string_lossy(),
                "from": "C3",
                "cx": 914400,
                "cy": 914400
            },
            { "op": "setCell", "id": "cell:Sheet1!A1", "value": 9 }
        ]),
    )
    .unwrap();
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": out.to_string_lossy(),
        "scope": { "sheet": "Sheet1", "range": "A1", "pictures": true }
    })
    .to_string())
    .unwrap() else {
        panic!();
    };
    assert_eq!(tree["sheets"][0]["cells"][0]["value"], 9);
    assert_eq!(tree["sheets"][0]["pictures"][0]["from"], "C3");
}

#[test]
fn insert_rejects_cell_id() {
    let src = create_book("bad-id");
    let png = write_png("bad-id", PNG_1X1);
    let err = apply(
        &src,
        &tmp("bad-id-out").with_extension("xlsx"),
        json!([{
            "op": "insertPicture",
            "id": "cell:Sheet1!A1",
            "file": png.to_string_lossy(),
            "from": "A1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn set_picture_anchor_absolute_roundtrip() {
    let src = create_book("abs");
    let png = write_png("abs", PNG_1X1);
    let one = tmp("abs-one").with_extension("xlsx");
    insert_one(&src, &one, &png);
    let missing = tmp("abs-missing").with_extension("xlsx");
    let err = apply(
        &one,
        &missing,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "anchor": "absolute"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!missing.exists());

    let abs_path = tmp("abs-out").with_extension("xlsx");
    apply(
        &one,
        &abs_path,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "anchor": "absolute",
            "posX": 914400,
            "posY": 1828800
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&abs_path)["sheets"][0]["pictures"][0];
    assert_eq!(pic["anchor"], "absolute");
    assert_eq!(pic["posX"], 914400);
    assert_eq!(pic["posY"], 1828800);
    assert_eq!(pic["cx"], 914400);
    assert_eq!(pic["cy"], 914400);

    let moved = tmp("abs-moved").with_extension("xlsx");
    apply(
        &abs_path,
        &moved,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "posX": 2000000
        }]),
    )
    .unwrap();
    let pic2 = &inspect_pics(&moved)["sheets"][0]["pictures"][0];
    assert_eq!(pic2["anchor"], "absolute");
    assert_eq!(pic2["posX"], 2000000);
    assert_eq!(pic2["posY"], 1828800);

    let back = tmp("abs-back").with_extension("xlsx");
    apply(
        &moved,
        &back,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "anchor": "oneCell",
            "from": "C3"
        }]),
    )
    .unwrap();
    let pic3 = &inspect_pics(&back)["sheets"][0]["pictures"][0];
    assert_eq!(pic3["anchor"], "oneCell");
    assert_eq!(pic3["from"], "C3");
    assert_eq!(pic3["cx"], 914400);
}

#[test]
fn two_cell_to_one_cell_needs_size() {
    let src = create_book("two-one");
    let png = write_png("two-one", PNG_1X1);
    let two = tmp("two-one-in").with_extension("xlsx");
    apply(
        &src,
        &two,
        json!([{
            "op": "insertPicture",
            "id": "sheet:Sheet1",
            "file": png.to_string_lossy(),
            "anchor": "twoCell",
            "from": "A1",
            "to": "C4"
        }]),
    )
    .unwrap();
    let fail = tmp("two-one-fail").with_extension("xlsx");
    let err = apply(
        &two,
        &fail,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "anchor": "oneCell"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!fail.exists());
    let ok = tmp("two-one-ok").with_extension("xlsx");
    apply(
        &two,
        &ok,
        json!([{
            "op": "setPictureAnchor",
            "id": "sheet:Sheet1/pic:1",
            "anchor": "oneCell",
            "cx": 1828800,
            "cy": 914400
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&ok)["sheets"][0]["pictures"][0];
    assert_eq!(pic["anchor"], "oneCell");
    assert_eq!(pic["from"], "A1");
    assert_eq!(pic["cx"], 1828800);
    assert_eq!(pic["cy"], 914400);
}

#[test]
fn insert_into_excel_like_drawing_adds_r_ns_and_short_rel() {
    let src = create_book("excel-like");
    let png_a = write_png("excel-like-a", PNG_1X1);
    let png_b = write_png("excel-like-b", PNG_1X1_B);
    let first = tmp("excel-like-1").with_extension("xlsx");
    insert_one(&src, &first, &png_a);
    rewrite_part(&first, "xl/drawings/drawing1.xml", |data| {
        let text = String::from_utf8(data).unwrap();
        text.replacen(
            r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#,
            "",
            1,
        )
        .into_bytes()
    });
    let second = tmp("excel-like-2").with_extension("xlsx");
    apply(
        &first,
        &second,
        json!([{
            "op": "insertPicture",
            "id": "sheet:Sheet1",
            "file": png_b.to_string_lossy(),
            "from": "A10",
            "cx": 914400,
            "cy": 914400
        }]),
    )
    .unwrap();
    let drawing = String::from_utf8(part_bytes(&second, "xl/drawings/drawing1.xml")).unwrap();
    assert!(
        drawing.contains(
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#
        ),
        "往无 xmlns:r 的 drawing 插图后应补上关系命名空间"
    );
    let rels =
        String::from_utf8(part_bytes(&second, "xl/drawings/_rels/drawing1.xml.rels")).unwrap();
    assert!(
        rels.contains(r#"Target="../media/image2.png""#),
        "drawing 到媒体的关系应写成 ../media/，实际：{rels}"
    );
    assert!(
        !rels.contains("../../xl/media/"),
        "不应再写出 ../../xl/media/ 这种绕路 Target"
    );
}

#[test]
fn create_writes_one_cell_and_two_cell() {
    let png = write_png("create", PNG_1X1);
    let path = tmp("create-pics").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [{ "ref": "A1", "value": 1 }],
                "pictures": [
                    { "file": png.to_string_lossy(), "from": "B2" },
                    {
                        "file": png.to_string_lossy(),
                        "from": "D2",
                        "to": "F8",
                        "anchor": "twoCell"
                    }
                ]
            }]
        }
    })
    .to_string())
    .unwrap();

    let tree = inspect_pics(&path);
    assert_eq!(tree["pictureCount"], 2);
    assert_eq!(tree["sheets"][0]["pictureCount"], 2);
    let pics = tree["sheets"][0]["pictures"].as_array().unwrap();
    assert_eq!(pics[0]["id"], "sheet:Sheet1/pic:1");
    assert_eq!(pics[0]["anchor"], "oneCell");
    assert_eq!(pics[0]["from"], "B2");
    assert_eq!(pics[1]["id"], "sheet:Sheet1/pic:2");
    assert_eq!(pics[1]["anchor"], "twoCell");
    assert_eq!(pics[1]["from"], "D2");
    assert_eq!(pics[1]["to"], "F8");
    assert!(part_names(&path)
        .iter()
        .any(|n| n == "xl/drawings/drawing1.xml"));
    assert!(part_names(&path).iter().any(|n| n.starts_with("xl/media/")));
    let drawing = String::from_utf8(part_bytes(&path, "xl/drawings/drawing1.xml")).unwrap();
    assert!(drawing.contains("xdr:clientData"));
    assert!(!drawing.contains("externalData"));
}

#[test]
fn create_rejects_kind_wrap_and_missing_from() {
    let png = write_png("bad", PNG_1X1);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("kind").with_extension("xlsx").to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "from": "B2",
                    "kind": "inline"
                }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert_eq!(
        err.field_path(),
        Some("workbook.sheets[0].pictures[0].kind")
    );

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("nofrom").with_extension("xlsx").to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "pictures": [{ "file": png.to_string_lossy() }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert_eq!(
        err.field_path(),
        Some("workbook.sheets[0].pictures[0].from")
    );

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("chart-kind").with_extension("xlsx").to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "charts": [{
                    "type": "col",
                    "from": "E2",
                    "dataFrom": "A10",
                    "kind": "inline",
                    "series": [{ "values": [1, 2, 3] }]
                }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert_eq!(err.field_path(), Some("workbook.sheets[0].charts[0].kind"));
}

#[test]
fn create_empty_charts_writes_no_chart() {
    let path = tmp("empty-charts").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": 1 }], "charts": [] }]
        }
    })
    .to_string())
    .unwrap();
    assert!(!part_names(&path).iter().any(|n| n.contains("charts")));
    assert!(!part_names(&path).iter().any(|n| n.contains("drawings")));
}

#[test]
fn create_empty_pictures_writes_no_drawing() {
    let path = tmp("empty-pics").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": 1 }], "pictures": [] }]
        }
    })
    .to_string())
    .unwrap();
    assert!(!part_names(&path).iter().any(|n| n.contains("drawings")));
}

#[test]
fn create_picture_then_chart_shares_drawing() {
    let png = write_png("pic-then-chart", PNG_1X1);
    let path = tmp("pic-then-chart").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "pictures": [{ "file": png.to_string_lossy(), "from": "B2" }],
                "charts": [{
                    "type": "col",
                    "from": "E2",
                    "dataFrom": "A10",
                    "series": [{
                        "name": "Q1",
                        "categories": ["甲", "乙", "丙"],
                        "values": [1, 2, 3]
                    }]
                }]
            }]
        }
    })
    .to_string())
    .unwrap();
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": { "pictures": true, "charts": true }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    assert_eq!(tree["sheets"][0]["pictures"][0]["id"], "sheet:Sheet1/pic:1");
    assert_eq!(tree["sheets"][0]["charts"][0]["id"], "sheet:Sheet1/chart:2");
    let names = part_names(&path);
    assert_eq!(
        names
            .iter()
            .filter(|n| n.starts_with("xl/drawings/drawing") && n.ends_with(".xml"))
            .count(),
        1
    );
}

fn drawing_xml(path: &Path) -> Vec<(String, String)> {
    part_names(path)
        .into_iter()
        .filter(|name| name.contains("drawing") && name.ends_with(".xml"))
        .map(|name| {
            let text = String::from_utf8(part_bytes(path, &name)).unwrap();
            (name, text)
        })
        .collect()
}

#[test]
fn picture_xfrm_round_trips_without_touching_the_box() {
    let png = write_png("xfrm", PNG_1X1);
    let path = tmp("xfrm").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "cx": 914400,
                "cy": 914400,
                "flipH": true,
                "flipV": false,
                "rot": 10800000
            }],
            "headerFooters": [{
                "kind": "odd",
                "side": "header",
                "pictures": [{ "file": png.to_string_lossy(), "flipV": true }]
            }]
        }] }
    })
    .to_string())
    .unwrap();

    let tree = inspect_scope(&path, json!({ "pictures": true, "headerFooter": true }));
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["flipH"], true);
    assert_eq!(pic["flipV"], false);
    assert_eq!(pic["rot"], 10800000);
    assert_eq!(pic["cx"], 914400);
    let hf = &tree["sheets"][0]["headerFooters"][0]["pictures"][0];
    assert_eq!(hf["flipH"], false);
    assert_eq!(hf["flipV"], true);
    assert_eq!(hf["rot"], 0);

    let parts = drawing_xml(&path);
    let sheet = parts
        .iter()
        .find(|(_, xml)| xml.contains("rot=\"10800000\""))
        .unwrap();
    assert!(sheet.1.contains("flipH=\"1\""), "{}", sheet.1);
    assert!(!sheet.1.contains("flipV"), "{}", sheet.1);
    let hf_xml = parts
        .iter()
        .find(|(_, xml)| xml.contains("flipV=\"1\""))
        .unwrap();
    assert!(!hf_xml.1.contains("flipH"), "{}", hf_xml.1);
    assert!(!hf_xml.1.contains("rot="), "{}", hf_xml.1);

    let cleared = tmp("xfrm-clear").with_extension("xlsx");
    apply(
        &path,
        &cleared,
        json!([{
            "op": "setPictureXfrm",
            "id": "sheet:Sheet1/pic:1",
            "flipH": false
        }]),
    )
    .unwrap();
    let after = inspect_pics(&cleared);
    let pic = &after["sheets"][0]["pictures"][0];
    assert_eq!(pic["flipH"], false);
    assert_eq!(pic["flipV"], false);
    assert_eq!(pic["rot"], 10800000);
    assert_eq!(pic["cx"], 914400);
    let sheet = drawing_xml(&cleared)
        .into_iter()
        .find(|(_, xml)| xml.contains("rot=\"10800000\""))
        .unwrap();
    assert!(!sheet.1.contains("flipH"), "{}", sheet.1);

    let zero = tmp("xfrm-zero").with_extension("xlsx");
    apply(
        &cleared,
        &zero,
        json!([{
            "op": "setPictureXfrm",
            "id": "sheet:Sheet1/pic:1",
            "rot": 0
        }]),
    )
    .unwrap();
    let gone = drawing_xml(&zero)
        .into_iter()
        .find(|(_, xml)| !xml.contains("flipV"))
        .unwrap();
    assert!(!gone.1.contains("rot="), "{}", gone.1);
    assert!(!gone.1.contains("flipH"), "{}", gone.1);

    let plain = tmp("xfrm-plain").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "A1",
                "flipH": false,
                "flipV": false,
                "rot": 0
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&plain).pop().unwrap().1;
    assert!(
        !xml.contains("flipH") && !xml.contains("flipV") && !xml.contains("rot="),
        "{xml}"
    );
    let pic = &inspect_pics(&plain)["sheets"][0]["pictures"][0];
    assert_eq!(pic["flipH"], false);
    assert_eq!(pic["rot"], 0);

    let err = apply(
        &plain,
        &tmp("xfrm-empty").with_extension("xlsx"),
        json!([{
            "op": "setPictureXfrm",
            "id": "sheet:Sheet1/pic:1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &plain,
        &tmp("xfrm-sheet").with_extension("xlsx"),
        json!([{
            "op": "setPictureXfrm",
            "id": "sheet:Sheet1",
            "flipH": true
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);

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
        json!([{
            "op": "setPictureXfrm",
            "id": "para:1",
            "flipH": true
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let RunOutput::Inspect(doc_tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": doc.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 5 }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    let para_id = doc_tree["paragraphs"][0]["id"].as_str().unwrap();
    apply(
        &doc,
        &tmp("xfrm-docx-ins").with_extension("docx"),
        json!([{
            "op": "insertPicture",
            "id": para_id,
            "file": png.to_string_lossy(),
            "flipH": true
        }]),
    )
    .unwrap();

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
        json!([{
            "op": "setPictureXfrm",
            "id": "slide:1",
            "rot": 60000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_locks_keep_the_written_default_and_round_trip_false() {
    let png = write_png("locks", PNG_1X1);
    let plain = tmp("locks-plain").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{ "file": png.to_string_lossy(), "from": "B2" }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&plain).pop().unwrap().1;
    assert!(xml.contains("noChangeAspect=\"1\""), "{xml}");
    assert!(!xml.contains("preferRelativeResize"), "{xml}");
    let pic = &inspect_pics(&plain)["sheets"][0]["pictures"][0];
    assert_eq!(pic["noChangeAspect"], true);
    assert_eq!(pic["preferRelativeResize"], true);

    let off = tmp("locks-off").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": off.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "noChangeAspect": false,
                "preferRelativeResize": false
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&off).pop().unwrap().1;
    assert!(xml.contains("noChangeAspect=\"0\""), "{xml}");
    assert!(xml.contains("preferRelativeResize=\"0\""), "{xml}");
    let pic = &inspect_pics(&off)["sheets"][0]["pictures"][0];
    assert_eq!(pic["noChangeAspect"], false);
    assert_eq!(pic["preferRelativeResize"], false);

    let restored = tmp("locks-restored").with_extension("xlsx");
    apply(
        &off,
        &restored,
        json!([{
            "op": "setPictureLocks",
            "id": "sheet:Sheet1/pic:1",
            "preferRelativeResize": true
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&restored)["sheets"][0]["pictures"][0];
    assert_eq!(pic["noChangeAspect"], false);
    assert_eq!(pic["preferRelativeResize"], true);
    let xml = drawing_xml(&restored).pop().unwrap().1;
    assert!(xml.contains("noChangeAspect=\"0\""), "{xml}");
    assert!(!xml.contains("preferRelativeResize"), "{xml}");

    let err = apply(
        &plain,
        &tmp("locks-empty").with_extension("xlsx"),
        json!([{
            "op": "setPictureLocks",
            "id": "sheet:Sheet1/pic:1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("locks-docx").with_extension("docx");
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
        &tmp("locks-docx-out").with_extension("docx"),
        json!([{
            "op": "setPictureLocks",
            "id": "para:1",
            "noChangeAspect": false
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_crop_writes_one_edge_and_drops_src_rect_at_zero() {
    let png = write_png("crop", PNG_1X1);
    let plain = tmp("crop-plain").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{ "file": png.to_string_lossy(), "from": "B2" }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&plain).pop().unwrap().1;
    assert!(!xml.contains("srcRect"), "{xml}");
    let pic = &inspect_pics(&plain)["sheets"][0]["pictures"][0];
    assert_eq!(pic["srcL"], 0);
    assert_eq!(pic["srcT"], 0);
    assert_eq!(pic["srcR"], 0);
    assert_eq!(pic["srcB"], 0);

    let cropped = tmp("crop-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": cropped.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "srcL": 25000,
                "srcB": -5000
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&cropped).pop().unwrap().1;
    assert!(xml.contains("l=\"25000\""), "{xml}");
    assert!(xml.contains("b=\"-5000\""), "{xml}");
    assert!(!xml.contains(" t=\""), "{xml}");
    assert!(!xml.contains(" r=\""), "{xml}");
    let pic = &inspect_pics(&cropped)["sheets"][0]["pictures"][0];
    let cx = pic["cx"].clone();
    assert_eq!(pic["srcL"], 25000);
    assert_eq!(pic["srcT"], 0);
    assert_eq!(pic["srcR"], 0);
    assert_eq!(pic["srcB"], -5000);

    let patched = tmp("crop-patch").with_extension("xlsx");
    apply(
        &cropped,
        &patched,
        json!([{
            "op": "setPictureCrop",
            "id": "sheet:Sheet1/pic:1",
            "srcT": 10000,
            "srcL": 0
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&patched)["sheets"][0]["pictures"][0];
    assert_eq!(pic["srcL"], 0);
    assert_eq!(pic["srcT"], 10000);
    assert_eq!(pic["srcB"], -5000);
    assert_eq!(pic["cx"], cx);
    let xml = drawing_xml(&patched).pop().unwrap().1;
    assert!(xml.contains("t=\"10000\""), "{xml}");
    assert!(xml.contains("b=\"-5000\""), "{xml}");
    assert!(!xml.contains(" l=\""), "{xml}");

    let cleared = tmp("crop-clear").with_extension("xlsx");
    apply(
        &patched,
        &cleared,
        json!([{
            "op": "setPictureCrop",
            "id": "sheet:Sheet1/pic:1",
            "srcT": 0,
            "srcB": 0
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared).pop().unwrap().1;
    assert!(!xml.contains("srcRect"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert_eq!(pic["srcT"], 0);
    assert_eq!(pic["srcB"], 0);

    let err = apply(
        &plain,
        &tmp("crop-empty").with_extension("xlsx"),
        json!([{
            "op": "setPictureCrop",
            "id": "sheet:Sheet1/pic:1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("crop-docx").with_extension("docx");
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
        &tmp("crop-docx-out").with_extension("docx"),
        json!([{
            "op": "setPictureCrop",
            "id": "para:1",
            "srcL": 1000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_fill_rect_keeps_the_empty_element_when_edges_return_to_zero() {
    let png = write_png("fill", PNG_1X1);
    let plain = tmp("fill-plain").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{ "file": png.to_string_lossy(), "from": "B2" }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&plain).pop().unwrap().1;
    assert!(
        xml.contains("<a:fillRect/>") || xml.contains("<a:fillRect></a:fillRect>"),
        "{xml}"
    );
    assert!(
        !xml.contains("fillRect l=") && !xml.contains(" l=\""),
        "{xml}"
    );
    let pic = &inspect_pics(&plain)["sheets"][0]["pictures"][0];
    assert_eq!(pic["fillL"], 0);
    assert_eq!(pic["fillT"], 0);
    assert_eq!(pic["fillR"], 0);
    assert_eq!(pic["fillB"], 0);

    let stretched = tmp("fill-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": stretched.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "fillL": 15000,
                "fillB": -1000
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&stretched).pop().unwrap().1;
    assert!(xml.contains("l=\"15000\""), "{xml}");
    assert!(xml.contains("b=\"-1000\""), "{xml}");
    assert!(!xml.contains("srcRect"), "{xml}");
    let pic = &inspect_pics(&stretched)["sheets"][0]["pictures"][0];
    let cx = pic["cx"].clone();
    assert_eq!(pic["fillL"], 15000);
    assert_eq!(pic["fillT"], 0);
    assert_eq!(pic["fillR"], 0);
    assert_eq!(pic["fillB"], -1000);

    let patched = tmp("fill-patch").with_extension("xlsx");
    apply(
        &stretched,
        &patched,
        json!([{
            "op": "setPictureFillRect",
            "id": "sheet:Sheet1/pic:1",
            "fillT": 20000,
            "fillL": 0
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&patched)["sheets"][0]["pictures"][0];
    assert_eq!(pic["fillL"], 0);
    assert_eq!(pic["fillT"], 20000);
    assert_eq!(pic["fillB"], -1000);
    assert_eq!(pic["cx"], cx);

    let cleared = tmp("fill-clear").with_extension("xlsx");
    apply(
        &patched,
        &cleared,
        json!([{
            "op": "setPictureFillRect",
            "id": "sheet:Sheet1/pic:1",
            "fillT": 0,
            "fillB": 0
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared).pop().unwrap().1;
    assert!(
        xml.contains("<a:fillRect/>") || xml.contains("<a:fillRect></a:fillRect>"),
        "{xml}"
    );
    assert!(!xml.contains(" l=\""), "{xml}");
    assert!(!xml.contains(" t=\""), "{xml}");
    assert!(!xml.contains(" b=\""), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert_eq!(pic["fillT"], 0);
    assert_eq!(pic["fillB"], 0);

    let tiled = tmp("fill-tile").with_extension("xlsx");
    std::fs::copy(&plain, &tiled).unwrap();
    rewrite_part(&tiled, "xl/drawings/drawing1.xml", |bytes| {
        let text = String::from_utf8(bytes).unwrap();
        text.replace("<a:stretch><a:fillRect/></a:stretch>", "<a:tile/>")
            .into_bytes()
    });
    let kept = tmp("fill-tile-out").with_extension("xlsx");
    apply(
        &tiled,
        &kept,
        json!([{
            "op": "setPictureFillRect",
            "id": "sheet:Sheet1/pic:1",
            "fillL": 10000
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&kept).pop().unwrap().1;
    assert!(
        xml.contains("<a:tile/>") || xml.contains("<a:tile"),
        "{xml}"
    );
    assert!(!xml.contains("stretch"), "{xml}");
    let pic = &inspect_pics(&kept)["sheets"][0]["pictures"][0];
    assert_eq!(pic["fillL"], 0);

    let err = apply(
        &plain,
        &tmp("fill-empty").with_extension("xlsx"),
        json!([{
            "op": "setPictureFillRect",
            "id": "sheet:Sheet1/pic:1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("fill-docx").with_extension("docx");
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
        &tmp("fill-docx-out").with_extension("docx"),
        json!([{
            "op": "setPictureFillRect",
            "id": "para:1",
            "fillL": 1000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_line_writes_width_color_and_dash_then_drops_the_line() {
    let png = write_png("line", PNG_1X1);
    let plain = tmp("line-plain").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{ "file": png.to_string_lossy(), "from": "B2" }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&plain).pop().unwrap().1;
    assert!(!xml.contains("<a:ln"), "{xml}");
    let pic = &inspect_pics(&plain)["sheets"][0]["pictures"][0];
    assert!(pic["lineWidth"].is_null());
    assert!(pic["lineColor"].is_null());
    assert!(pic["lineDash"].is_null());

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("line-bare").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "lineWidth": 12700
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let lined = tmp("line-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": lined.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "lineWidth": 12700,
                "lineColor": "ff0000",
                "lineDash": "dash"
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&lined).pop().unwrap().1;
    assert!(xml.contains("w=\"12700\""), "{xml}");
    assert!(
        xml.contains("<a:srgbClr val=\"FF0000\"/>") || xml.contains("<a:srgbClr val=\"FF0000\">"),
        "{xml}"
    );
    assert!(xml.contains("val=\"dash\""), "{xml}");
    let solid_at = xml.find("<a:solidFill").unwrap();
    let dash_at = xml.find("<a:prstDash").unwrap();
    assert!(solid_at < dash_at, "{xml}");
    let pic = &inspect_pics(&lined)["sheets"][0]["pictures"][0];
    let cx = pic["cx"].clone();
    assert_eq!(pic["lineWidth"], 12700);
    assert_eq!(pic["lineColor"], "FF0000");
    assert_eq!(pic["lineDash"], "dash");

    let dashed = tmp("line-dash").with_extension("xlsx");
    apply(
        &lined,
        &dashed,
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineDash": "solid"
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&dashed)["sheets"][0]["pictures"][0];
    assert_eq!(pic["lineWidth"], 12700);
    assert_eq!(pic["lineColor"], "FF0000");
    assert_eq!(pic["lineDash"], "solid");
    assert_eq!(pic["cx"], cx);

    let scheme = tmp("line-scheme").with_extension("xlsx");
    apply(
        &dashed,
        &scheme,
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineColor": "accent1"
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&scheme).pop().unwrap().1;
    assert!(
        xml.contains("<a:schemeClr val=\"accent1\"/>")
            || xml.contains("<a:schemeClr val=\"accent1\">"),
        "{xml}"
    );
    assert!(!xml.contains("srgbClr"), "{xml}");
    let pic = &inspect_pics(&scheme)["sheets"][0]["pictures"][0];
    assert_eq!(pic["lineColor"], "accent1");
    assert_eq!(pic["lineWidth"], 12700);
    assert_eq!(pic["lineDash"], "solid");

    let err = apply(
        &plain,
        &tmp("line-width-only").with_extension("xlsx"),
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineWidth": 12700
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert!(!drawing_xml(&plain).pop().unwrap().1.contains("<a:ln"));

    let err = apply(
        &scheme,
        &tmp("line-null-width").with_extension("xlsx"),
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineColor": null,
            "lineWidth": 6350
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let err = apply(
        &scheme,
        &tmp("line-bad-dash").with_extension("xlsx"),
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineDash": "dashDotDot"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let cleared = tmp("line-clear").with_extension("xlsx");
    apply(
        &scheme,
        &cleared,
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineColor": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared).pop().unwrap().1;
    assert!(!xml.contains("<a:ln"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["lineWidth"].is_null());
    assert!(pic["lineColor"].is_null());
    assert!(pic["lineDash"].is_null());

    let tinted = tmp("line-lum").with_extension("xlsx");
    std::fs::copy(&plain, &tinted).unwrap();
    rewrite_part(&tinted, "xl/drawings/drawing1.xml", |bytes| {
        let text = String::from_utf8(bytes).unwrap();
        text.replace(
            "</xdr:spPr>",
            "<a:ln w=\"10000\"><a:solidFill><a:schemeClr val=\"accent1\"><a:lumMod val=\"50000\"/></a:schemeClr></a:solidFill><a:prstDash val=\"sysDot\"/></a:ln></xdr:spPr>",
        )
        .into_bytes()
    });
    let pic = &inspect_pics(&tinted)["sheets"][0]["pictures"][0];
    assert_eq!(pic["lineWidth"], 10000);
    assert_eq!(pic["lineColor"]["scheme"], "accent1");
    assert_eq!(pic["lineColor"]["lumMod"], 50000);
    assert!(pic["lineColor"]["lumOff"].is_null());
    assert_eq!(pic["lineDash"], "sysDot");
    let widened = tmp("line-lum-w").with_extension("xlsx");
    apply(
        &tinted,
        &widened,
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineWidth": 20000
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&widened).pop().unwrap().1;
    assert!(xml.contains("w=\"20000\""), "{xml}");
    assert!(xml.contains("<a:lumMod val=\"50000\"/>"), "{xml}");
    assert!(xml.contains("val=\"sysDot\""), "{xml}");

    let none = tmp("line-none").with_extension("xlsx");
    std::fs::copy(&plain, &none).unwrap();
    rewrite_part(&none, "xl/drawings/drawing1.xml", |bytes| {
        let text = String::from_utf8(bytes).unwrap();
        text.replace("</xdr:spPr>", "<a:ln><a:noFill/></a:ln></xdr:spPr>")
            .into_bytes()
    });
    let pic = &inspect_pics(&none)["sheets"][0]["pictures"][0];
    assert!(pic["lineWidth"].is_null());
    assert!(pic["lineColor"].is_null());
    assert!(pic["lineDash"].is_null());

    let lum_write = tmp("line-lum-write").with_extension("xlsx");
    apply(
        &scheme,
        &lum_write,
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineColor": { "scheme": "accent1", "lumMod": 60000 }
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&lum_write)["sheets"][0]["pictures"][0];
    assert_eq!(pic["lineColor"]["scheme"], "accent1");
    assert_eq!(pic["lineColor"]["lumMod"], 60000);
    assert!(pic["lineColor"]["lumOff"].is_null());
    assert_eq!(
        object_keys(&pic["lineColor"]),
        ["scheme", "lumMod", "lumOff"]
    );
    let xml = drawing_xml(&lum_write).pop().unwrap().1;
    assert!(
        xml.contains("<a:schemeClr val=\"accent1\"><a:lumMod val=\"60000\"/></a:schemeClr>"),
        "{xml}"
    );
    assert_eq!(pic["lineWidth"], 12700);
    assert_eq!(pic["lineDash"], "solid");
    let err = apply(
        &scheme,
        &tmp("line-lum-neg").with_extension("xlsx"),
        json!([{
            "op": "setPictureLine",
            "id": "sheet:Sheet1/pic:1",
            "lineColor": { "scheme": "accent1", "lumMod": -1 }
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("line-docx").with_extension("docx");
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
        &tmp("line-docx-out").with_extension("docx"),
        json!([{
            "op": "setPictureLine",
            "id": "para:1",
            "lineColor": "FF0000"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_geom_writes_preset_and_keeps_unnamed_guides() {
    let png = write_png("geom", PNG_1X1);
    let plain = tmp("geom-plain").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{ "file": png.to_string_lossy(), "from": "B2" }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&plain).pop().unwrap().1;
    assert!(xml.contains("prst=\"rect\""), "{xml}");
    assert!(
        xml.contains("<a:avLst/>") || xml.contains("<a:avLst></a:avLst>"),
        "{xml}"
    );
    let pic = &inspect_pics(&plain)["sheets"][0]["pictures"][0];
    assert_eq!(pic["prst"], "rect");
    assert_eq!(pic["avLst"], json!([]));

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("geom-bad").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "prst": "straightConnector1"
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let oval = tmp("geom-ellipse").with_extension("xlsx");
    apply(
        &plain,
        &oval,
        json!([{
            "op": "setPictureGeom",
            "id": "sheet:Sheet1/pic:1",
            "prst": "ellipse"
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&oval).pop().unwrap().1;
    assert!(xml.contains("prst=\"ellipse\""), "{xml}");
    assert!(!xml.contains("<a:gd"), "{xml}");
    let pic = &inspect_pics(&oval)["sheets"][0]["pictures"][0];
    assert_eq!(pic["prst"], "ellipse");
    assert_eq!(pic["avLst"], json!([]));

    let shaped = tmp("geom-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": shaped.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "prst": "roundRect",
                "avLst": [{ "name": "adj", "fmla": "val 25000" }]
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&shaped).pop().unwrap().1;
    assert!(xml.contains("prst=\"roundRect\""), "{xml}");
    assert!(xml.contains("name=\"adj\""), "{xml}");
    assert!(xml.contains("fmla=\"val 25000\""), "{xml}");
    assert!(!xml.contains("srcRect"), "{xml}");
    let pic = &inspect_pics(&shaped)["sheets"][0]["pictures"][0];
    let cx = pic["cx"].clone();
    assert_eq!(pic["prst"], "roundRect");
    assert_eq!(
        pic["avLst"],
        json!([{ "name": "adj", "fmla": "val 25000" }])
    );

    let renamed = tmp("geom-prst").with_extension("xlsx");
    apply(
        &shaped,
        &renamed,
        json!([{
            "op": "setPictureGeom",
            "id": "sheet:Sheet1/pic:1",
            "prst": "diamond"
        }]),
    )
    .unwrap();
    let pic = &inspect_pics(&renamed)["sheets"][0]["pictures"][0];
    assert_eq!(pic["prst"], "diamond");
    assert_eq!(
        pic["avLst"],
        json!([{ "name": "adj", "fmla": "val 25000" }])
    );
    assert_eq!(pic["cx"], cx);

    let cleared = tmp("geom-clear").with_extension("xlsx");
    apply(
        &renamed,
        &cleared,
        json!([{
            "op": "setPictureGeom",
            "id": "sheet:Sheet1/pic:1",
            "avLst": []
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared).pop().unwrap().1;
    assert!(xml.contains("prst=\"diamond\""), "{xml}");
    assert!(!xml.contains("<a:gd"), "{xml}");
    assert!(
        xml.contains("<a:avLst/>") || xml.contains("<a:avLst></a:avLst>"),
        "{xml}"
    );
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert_eq!(pic["prst"], "diamond");
    assert_eq!(pic["avLst"], json!([]));

    let err = apply(
        &plain,
        &tmp("geom-empty").with_extension("xlsx"),
        json!([{
            "op": "setPictureGeom",
            "id": "sheet:Sheet1/pic:1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("geom-docx").with_extension("docx");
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
        &tmp("geom-docx-out").with_extension("docx"),
        json!([{
            "op": "setPictureGeom",
            "id": "para:1",
            "prst": "ellipse"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_lum_writes_bright_and_contrast_then_drops_the_element() {
    let png = write_png("lum", PNG_1X1);
    let plain = tmp("lum-plain").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{ "file": png.to_string_lossy(), "from": "B2", "bright": 0 }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&plain).pop().unwrap().1;
    assert!(!xml.contains("<a:lum"), "{xml}");
    let pic = &inspect_pics(&plain)["sheets"][0]["pictures"][0];
    assert_eq!(pic["bright"], 0);
    assert_eq!(pic["contrast"], 0);

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("lum-hi").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "bright": 100001
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let made = tmp("lum-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": made.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "bright": 20000
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&made).pop().unwrap().1;
    assert!(xml.contains("<a:lum bright=\"20000\"/>"), "{xml}");
    assert!(!xml.contains("contrast="), "{xml}");
    let pic = &inspect_pics(&made)["sheets"][0]["pictures"][0];
    assert_eq!(pic["bright"], 20000);
    assert_eq!(pic["contrast"], 0);

    let both = tmp("lum-both").with_extension("xlsx");
    apply(
        &made,
        &both,
        json!([{
            "op": "setPictureLum",
            "id": "sheet:Sheet1/pic:1",
            "contrast": -10000
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&both).pop().unwrap().1;
    assert!(
        xml.contains("<a:lum bright=\"20000\" contrast=\"-10000\"/>"),
        "{xml}"
    );
    let pic = &inspect_pics(&both)["sheets"][0]["pictures"][0];
    assert_eq!(pic["bright"], 20000);
    assert_eq!(pic["contrast"], -10000);

    let cleared = tmp("lum-off").with_extension("xlsx");
    apply(
        &both,
        &cleared,
        json!([{
            "op": "setPictureLum",
            "id": "sheet:Sheet1/pic:1",
            "bright": 0,
            "contrast": 0
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared).pop().unwrap().1;
    assert!(!xml.contains("<a:lum"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert_eq!(pic["bright"], 0);
    assert_eq!(pic["contrast"], 0);

    let err = apply(
        &cleared,
        &tmp("lum-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureLum", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &cleared,
        &tmp("lum-cell").with_extension("xlsx"),
        json!([{
            "op": "setPictureLum",
            "id": "sheet:Sheet1",
            "bright": 1
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);

    let doc = tmp("lum-docx").with_extension("docx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": doc.to_string_lossy(),
        "format": "docx",
        "document": { "paragraphs": [{ "text": "甲" }] }
    })
    .to_string())
    .unwrap();
    let RunOutput::Inspect(doc_tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": doc.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 5 }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    let para_id = doc_tree["paragraphs"][0]["id"].as_str().unwrap();
    let err = apply(
        &doc,
        &tmp("lum-docx-out").with_extension("docx"),
        json!([{
            "op": "insertPicture",
            "id": para_id,
            "file": png.to_string_lossy(),
            "bright": 20000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &doc,
        &tmp("lum-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureLum",
            "id": "para:1",
            "bright": 20000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let ppt = tmp("lum-pptx").with_extension("pptx");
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
        &tmp("lum-pptx-out").with_extension("pptx"),
        json!([{
            "op": "setPictureLum",
            "id": "slide:1/pic:1",
            "contrast": 1000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_color_writes_modes_then_drops_them() {
    let png = write_png("color", PNG_1X1);
    let gray = tmp("color-gray").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": gray.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "grayscale": true
            }],
            "headerFooters": [{
                "kind": "odd",
                "side": "header",
                "pictures": [{ "file": png.to_string_lossy(), "grayscale": true }]
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let tree = inspect_scope(&gray, json!({ "pictures": true, "headerFooter": true }));
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["grayscale"], true);
    assert!(pic["biLevel"].is_null());
    assert!(pic["duotone"].is_null());
    assert!(pic["hsl"].is_null());
    assert!(pic["tint"].is_null());
    let hf = &tree["sheets"][0]["headerFooters"][0]["pictures"][0];
    assert_eq!(hf["grayscale"], true);
    let xmls = drawing_xml(&gray);
    assert!(
        xmls.iter().all(|(_, xml)| xml.contains("<a:grayscl/>")),
        "{xmls:?}"
    );

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("color-both").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "grayscale": true,
                "biLevel": 50000
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let mono = tmp("color-mono").with_extension("xlsx");
    apply(
        &gray,
        &mono,
        json!([{
            "op": "setPictureColor",
            "id": "sheet:Sheet1/pic:1",
            "biLevel": 0
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&mono)
        .into_iter()
        .find(|(_, xml)| xml.contains("biLevel"))
        .unwrap()
        .1;
    assert!(xml.contains("<a:biLevel thresh=\"0\"/>"), "{xml}");
    assert!(!xml.contains("grayscl"), "{xml}");
    let pic = &inspect_pics(&mono)["sheets"][0]["pictures"][0];
    assert!(pic["grayscale"].is_null());
    assert_eq!(pic["biLevel"], 0);

    let duo = tmp("color-duo").with_extension("xlsx");
    apply(
        &mono,
        &duo,
        json!([{
            "op": "setPictureColor",
            "id": "sheet:Sheet1/pic:1",
            "duotone": ["ff0000", { "scheme": "accent1", "lumMod": 60000 }]
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&duo)
        .into_iter()
        .find(|(_, xml)| xml.contains("duotone"))
        .unwrap()
        .1;
    assert!(xml.contains("<a:srgbClr val=\"FF0000\"/>"), "{xml}");
    assert!(xml.contains("lumMod"), "{xml}");
    assert!(!xml.contains("biLevel"), "{xml}");
    let pic = &inspect_pics(&duo)["sheets"][0]["pictures"][0];
    assert_eq!(pic["duotone"][0], "FF0000");
    assert_eq!(pic["duotone"][1]["scheme"], "accent1");
    assert_eq!(pic["duotone"][1]["lumMod"], 60000);
    assert!(pic["duotone"][1]["lumOff"].is_null());

    let hsl = tmp("color-hsl").with_extension("xlsx");
    apply(
        &duo,
        &hsl,
        json!([{
            "op": "setPictureColor",
            "id": "sheet:Sheet1/pic:1",
            "hsl": { "sat": 20000 },
            "tint": { "amt": -5000 }
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&hsl)
        .into_iter()
        .find(|(_, xml)| xml.contains("<a:hsl"))
        .unwrap()
        .1;
    assert!(xml.contains("<a:hsl sat=\"20000\"/>"), "{xml}");
    assert!(xml.contains("<a:tint amt=\"-5000\"/>"), "{xml}");
    assert!(xml.contains("duotone"), "{xml}");
    let pic = &inspect_pics(&hsl)["sheets"][0]["pictures"][0];
    assert_eq!(pic["hsl"]["hue"], 0);
    assert_eq!(pic["hsl"]["sat"], 20000);
    assert_eq!(pic["hsl"]["lum"], 0);
    assert_eq!(pic["tint"]["hue"], 0);
    assert_eq!(pic["tint"]["amt"], -5000);

    let cleared = tmp("color-off").with_extension("xlsx");
    apply(
        &hsl,
        &cleared,
        json!([{
            "op": "setPictureColor",
            "id": "sheet:Sheet1/pic:1",
            "duotone": null,
            "hsl": { "sat": 0 },
            "tint": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared)
        .into_iter()
        .find(|(_, xml)| xml.contains("name=\"图片 1\""))
        .unwrap()
        .1;
    assert!(!xml.contains("duotone"), "{xml}");
    assert!(!xml.contains("<a:hsl"), "{xml}");
    assert!(!xml.contains("<a:tint"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["duotone"].is_null());
    assert!(pic["hsl"].is_null());
    assert!(pic["tint"].is_null());

    let err = apply(
        &cleared,
        &tmp("color-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureColor", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &cleared,
        &tmp("color-hue").with_extension("xlsx"),
        json!([{
            "op": "setPictureColor",
            "id": "sheet:Sheet1/pic:1",
            "hsl": { "hue": 21600000 }
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("color-docx").with_extension("docx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": doc.to_string_lossy(),
        "format": "docx",
        "document": { "paragraphs": [{ "text": "甲" }] }
    })
    .to_string())
    .unwrap();
    let RunOutput::Inspect(doc_tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": doc.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 5 }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    let para_id = doc_tree["paragraphs"][0]["id"].as_str().unwrap();
    let err = apply(
        &doc,
        &tmp("color-docx-out").with_extension("docx"),
        json!([{
            "op": "insertPicture",
            "id": para_id,
            "file": png.to_string_lossy(),
            "grayscale": true
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &doc,
        &tmp("color-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureColor",
            "id": "para:1",
            "grayscale": true
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_shadow_writes_one_kind_then_drops_the_element() {
    let png = write_png("shadow", PNG_1X1);
    let made = tmp("shadow-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": made.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "shadow": { "kind": "outer", "color": "000000", "dist": 95250 }
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let xml = drawing_xml(&made).pop().unwrap().1;
    assert!(xml.contains("<a:effectLst>"), "{xml}");
    assert!(xml.contains("dist=\"95250\""), "{xml}");
    assert!(xml.contains("<a:srgbClr val=\"000000\"/>"), "{xml}");
    assert!(!xml.contains("blurRad"), "{xml}");
    assert!(!xml.contains("effectDag"), "{xml}");
    let pic = &inspect_pics(&made)["sheets"][0]["pictures"][0];
    assert_eq!(pic["shadow"]["kind"], "outer");
    assert_eq!(pic["shadow"]["color"], "000000");
    assert_eq!(pic["shadow"]["dist"], 95250);
    assert_eq!(pic["shadow"]["blurRad"], 0);
    assert_eq!(pic["shadow"]["dir"], 0);
    assert_eq!(pic["shadow"]["sx"], 100000);
    assert_eq!(pic["shadow"]["algn"], "b");
    assert_eq!(pic["shadow"]["rotWithShape"], true);

    let inner = tmp("shadow-inner").with_extension("xlsx");
    apply(
        &made,
        &inner,
        json!([{
            "op": "setPictureShadow",
            "id": "sheet:Sheet1/pic:1",
            "shadow": { "kind": "inner", "color": "accent1", "blurRad": 50800 }
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&inner).pop().unwrap().1;
    assert!(xml.contains("<a:innerShdw"), "{xml}");
    assert!(xml.contains("blurRad=\"50800\""), "{xml}");
    assert!(!xml.contains("outerShdw"), "{xml}");
    let pic = &inspect_pics(&inner)["sheets"][0]["pictures"][0];
    assert_eq!(pic["shadow"]["kind"], "inner");
    assert_eq!(pic["shadow"]["blurRad"], 50800);
    assert_eq!(pic["shadow"]["dist"], 0);

    let preset = tmp("shadow-prst").with_extension("xlsx");
    apply(
        &inner,
        &preset,
        json!([{
            "op": "setPictureShadow",
            "id": "sheet:Sheet1/pic:1",
            "shadow": { "kind": "preset", "color": "FF0000", "prst": "shdw14" }
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&preset).pop().unwrap().1;
    assert!(xml.contains("prst=\"shdw14\""), "{xml}");
    assert!(!xml.contains("innerShdw"), "{xml}");
    let pic = &inspect_pics(&preset)["sheets"][0]["pictures"][0];
    assert_eq!(pic["shadow"]["kind"], "preset");
    assert_eq!(pic["shadow"]["prst"], "shdw14");
    assert_eq!(pic["shadow"]["dist"], 0);

    let cleared = tmp("shadow-off").with_extension("xlsx");
    apply(
        &preset,
        &cleared,
        json!([{
            "op": "setPictureShadow",
            "id": "sheet:Sheet1/pic:1",
            "shadow": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared).pop().unwrap().1;
    assert!(!xml.contains("effectLst"), "{xml}");
    assert!(!xml.contains("prstShdw"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["shadow"].is_null());

    let err = apply(
        &cleared,
        &tmp("shadow-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureShadow", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("shadow-skew").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "shadow": { "kind": "outer", "color": "000000", "kx": 5400000 }
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("shadow-docx").with_extension("docx");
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
        &tmp("shadow-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureShadow",
            "id": "para:1",
            "shadow": { "kind": "outer", "color": "000000" }
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_reflection_writes_attributes_then_drops_the_element() {
    let png = write_png("reflection", PNG_1X1);
    let made = tmp("refl-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": made.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "shadow": { "kind": "outer", "color": "000000", "dist": 95250 },
                "reflection": { "sy": -100000, "stA": 50000, "blurRad": 0 }
            }],
            "headerFooters": [{
                "kind": "odd",
                "side": "header",
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "reflection": {}
                }]
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let tree = inspect_scope(&made, json!({ "pictures": true, "headerFooter": true }));
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["reflection"]["sy"], -100000);
    assert_eq!(pic["reflection"]["stA"], 50000);
    assert_eq!(pic["reflection"]["blurRad"], 0);
    assert_eq!(pic["reflection"]["dist"], 0);
    assert_eq!(pic["reflection"]["endA"], 0);
    assert_eq!(pic["reflection"]["endPos"], 100000);
    assert_eq!(pic["reflection"]["fadeDir"], 5400000);
    assert_eq!(pic["reflection"]["sx"], 100000);
    assert_eq!(pic["reflection"]["algn"], "b");
    assert_eq!(pic["reflection"]["rotWithShape"], true);
    assert_eq!(pic["shadow"]["kind"], "outer");
    let hf = &tree["sheets"][0]["headerFooters"][0]["pictures"][0];
    assert_eq!(hf["reflection"]["sy"], 100000);
    assert_eq!(hf["reflection"]["stA"], 100000);
    let xmls = drawing_xml(&made);
    let sheet_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("outerShdw"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(sheet_xml.contains("sy=\"-100000\""), "{sheet_xml}");
    assert!(sheet_xml.contains("stA=\"50000\""), "{sheet_xml}");
    assert!(!sheet_xml.contains("blurRad"), "{sheet_xml}");
    assert!(!sheet_xml.contains("fadeDir"), "{sheet_xml}");
    assert!(sheet_xml.contains("outerShdw"), "{sheet_xml}");
    let hf_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("reflection") && !xml.contains("outerShdw"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(hf_xml.contains("a:reflection"), "{hf_xml}");
    assert!(!hf_xml.contains("stA="), "{hf_xml}");

    let cleared = tmp("refl-off").with_extension("xlsx");
    apply(
        &made,
        &cleared,
        json!([{
            "op": "setPictureReflection",
            "id": "sheet:Sheet1/pic:1",
            "reflection": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared)
        .into_iter()
        .find(|(_, xml)| xml.contains("outerShdw"))
        .unwrap()
        .1;
    assert!(!xml.contains("reflection"), "{xml}");
    assert!(xml.contains("outerShdw"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["reflection"].is_null());
    assert_eq!(pic["shadow"]["kind"], "outer");

    let err = apply(
        &cleared,
        &tmp("refl-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureReflection", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("refl-range").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "reflection": { "stA": 100001 }
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("refl-docx").with_extension("docx");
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
        &tmp("refl-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureReflection",
            "id": "para:1",
            "reflection": {}
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_glow_writes_color_and_radius_then_drops_the_element() {
    let png = write_png("glow", PNG_1X1);
    let made = tmp("glow-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": made.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "reflection": { "sy": -100000 },
                "glow": { "color": "00B0F0", "rad": 0 }
            }],
            "headerFooters": [{
                "kind": "odd",
                "side": "header",
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "glow": { "color": { "scheme": "accent1", "lumMod": 60000 }, "rad": 127000 }
                }]
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let tree = inspect_scope(&made, json!({ "pictures": true, "headerFooter": true }));
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["glow"]["color"], "00B0F0");
    assert_eq!(pic["glow"]["rad"], 0);
    assert_eq!(pic["reflection"]["sy"], -100000);
    let hf = &tree["sheets"][0]["headerFooters"][0]["pictures"][0];
    assert_eq!(hf["glow"]["color"]["scheme"], "accent1");
    assert_eq!(hf["glow"]["color"]["lumMod"], 60000);
    assert_eq!(hf["glow"]["rad"], 127000);
    let xmls = drawing_xml(&made);
    let sheet_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("00B0F0"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(sheet_xml.contains("<a:glow>"), "{sheet_xml}");
    assert!(!sheet_xml.contains("rad="), "{sheet_xml}");
    assert!(sheet_xml.contains("a:reflection"), "{sheet_xml}");
    let hf_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("lumMod"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(hf_xml.contains("rad=\"127000\""), "{hf_xml}");

    let cleared = tmp("glow-off").with_extension("xlsx");
    apply(
        &made,
        &cleared,
        json!([{
            "op": "setPictureGlow",
            "id": "sheet:Sheet1/pic:1",
            "glow": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared)
        .into_iter()
        .find(|(_, xml)| xml.contains("reflection"))
        .unwrap()
        .1;
    assert!(!xml.contains("glow"), "{xml}");
    assert!(xml.contains("reflection"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["glow"].is_null());
    assert_eq!(pic["reflection"]["sy"], -100000);

    let err = apply(
        &cleared,
        &tmp("glow-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureGlow", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("glow-range").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "glow": { "rad": 127000 }
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("glow-neg").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "glow": { "color": "000000", "rad": -1 }
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("glow-docx").with_extension("docx");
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
        &tmp("glow-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureGlow",
            "id": "para:1",
            "glow": { "color": "000000" }
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_soft_edge_writes_radius_then_drops_the_element() {
    let png = write_png("soft", PNG_1X1);
    let made = tmp("soft-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": made.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "glow": { "color": "00B0F0" },
                "softEdge": { "rad": 0 }
            }],
            "headerFooters": [{
                "kind": "odd",
                "side": "header",
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "softEdge": { "rad": 63500 }
                }]
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let tree = inspect_scope(&made, json!({ "pictures": true, "headerFooter": true }));
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["softEdge"]["rad"], 0);
    assert_eq!(pic["glow"]["color"], "00B0F0");
    let hf = &tree["sheets"][0]["headerFooters"][0]["pictures"][0];
    assert_eq!(hf["softEdge"]["rad"], 63500);
    let xmls = drawing_xml(&made);
    let sheet_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("00B0F0"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(sheet_xml.contains("rad=\"0\""), "{sheet_xml}");
    assert!(sheet_xml.contains("a:glow"), "{sheet_xml}");
    let hf_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("63500"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(hf_xml.contains("<a:softEdge"), "{hf_xml}");

    let cleared = tmp("soft-off").with_extension("xlsx");
    apply(
        &made,
        &cleared,
        json!([{
            "op": "setPictureSoftEdge",
            "id": "sheet:Sheet1/pic:1",
            "softEdge": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared)
        .into_iter()
        .find(|(_, xml)| xml.contains("glow"))
        .unwrap()
        .1;
    assert!(!xml.contains("softEdge"), "{xml}");
    assert!(xml.contains("glow"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["softEdge"].is_null());
    assert_eq!(pic["glow"]["color"], "00B0F0");

    let err = apply(
        &cleared,
        &tmp("soft-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureSoftEdge", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("soft-missing").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "softEdge": {}
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("soft-docx").with_extension("docx");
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
        &tmp("soft-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureSoftEdge",
            "id": "para:1",
            "softEdge": { "rad": 63500 }
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_bevel_writes_top_face_then_drops_the_element() {
    let png = write_png("bevel", PNG_1X1);
    let made = tmp("bevel-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": made.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "glow": { "color": "00B0F0" },
                "bevel": { "w": 127000, "h": 76200, "prst": "circle" }
            }],
            "headerFooters": [{
                "kind": "odd",
                "side": "header",
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "bevel": { "prst": "slope", "h": 50800 }
                }]
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let tree = inspect_scope(&made, json!({ "pictures": true, "headerFooter": true }));
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["bevel"]["w"], 127000);
    assert_eq!(pic["bevel"]["h"], 76200);
    assert_eq!(pic["bevel"]["prst"], "circle");
    assert_eq!(pic["glow"]["color"], "00B0F0");
    let hf = &tree["sheets"][0]["headerFooters"][0]["pictures"][0];
    assert_eq!(hf["bevel"]["prst"], "slope");
    assert_eq!(hf["bevel"]["h"], 50800);
    assert_eq!(hf["bevel"]["w"], 76200);
    let xmls = drawing_xml(&made);
    let sheet_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("00B0F0"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    let bevel_tag = sheet_xml
        .split("<a:bevelT")
        .nth(1)
        .and_then(|rest| rest.split('>').next())
        .unwrap();
    assert!(bevel_tag.contains("w=\"127000\""), "{bevel_tag}");
    assert!(!bevel_tag.contains("prst"), "{bevel_tag}");
    assert!(!bevel_tag.contains("h="), "{bevel_tag}");
    assert!(sheet_xml.contains("a:glow"), "{sheet_xml}");
    assert!(!sheet_xml.contains("bevelB"), "{sheet_xml}");
    let hf_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("slope"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    let hf_tag = hf_xml
        .split("<a:bevelT")
        .nth(1)
        .and_then(|rest| rest.split('>').next())
        .unwrap();
    assert!(hf_tag.contains("h=\"50800\""), "{hf_tag}");
    assert!(hf_tag.contains("prst=\"slope\""), "{hf_tag}");
    assert!(!hf_tag.contains("w="), "{hf_tag}");

    let cleared = tmp("bevel-off").with_extension("xlsx");
    apply(
        &made,
        &cleared,
        json!([{
            "op": "setPictureBevel",
            "id": "sheet:Sheet1/pic:1",
            "bevel": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared)
        .into_iter()
        .find(|(_, xml)| xml.contains("glow"))
        .unwrap()
        .1;
    assert!(!xml.contains("bevel"), "{xml}");
    assert!(!xml.contains("sp3d"), "{xml}");
    assert!(xml.contains("glow"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["bevel"].is_null());
    assert_eq!(pic["glow"]["color"], "00B0F0");

    let err = apply(
        &cleared,
        &tmp("bevel-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureBevel", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("bevel-prst").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "bevel": { "prst": "cube" }
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("bevel-docx").with_extension("docx");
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
        &tmp("bevel-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureBevel",
            "id": "para:1",
            "bevel": {}
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_scene3d_writes_camera_and_light_then_drops_the_element() {
    let png = write_png("scene", PNG_1X1);
    let made = tmp("scene-on").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": made.to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "rot": 5400000,
                "bevel": { "prst": "slope" },
                "scene3d": {
                    "camera": { "prst": "orthographicFront", "zoom": 100000 },
                    "lightRig": { "rig": "threePt", "dir": "t" }
                }
            }],
            "headerFooters": [{
                "kind": "odd",
                "side": "header",
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "scene3d": {
                        "camera": {
                            "prst": "perspectiveFront",
                            "fov": 2700000,
                            "zoom": 50000,
                            "rot": { "lat": 0, "lon": 0, "rev": 0 }
                        },
                        "lightRig": {
                            "rig": "soft",
                            "dir": "tl",
                            "rot": { "lat": 18900000, "lon": 0, "rev": 0 }
                        }
                    }
                }]
            }]
        }] }
    })
    .to_string())
    .unwrap();
    let tree = inspect_scope(&made, json!({ "pictures": true, "headerFooter": true }));
    let pic = &tree["sheets"][0]["pictures"][0];
    assert_eq!(pic["rot"], 5400000);
    assert_eq!(pic["bevel"]["prst"], "slope");
    assert_eq!(pic["scene3d"]["camera"]["prst"], "orthographicFront");
    assert!(pic["scene3d"]["camera"]["fov"].is_null());
    assert_eq!(pic["scene3d"]["camera"]["zoom"], 100000);
    assert!(pic["scene3d"]["camera"]["rot"].is_null());
    assert_eq!(pic["scene3d"]["lightRig"]["rig"], "threePt");
    assert_eq!(pic["scene3d"]["lightRig"]["dir"], "t");
    assert!(pic["scene3d"]["lightRig"]["rot"].is_null());
    let hf = &tree["sheets"][0]["headerFooters"][0]["pictures"][0];
    assert_eq!(hf["scene3d"]["camera"]["fov"], 2700000);
    assert_eq!(hf["scene3d"]["camera"]["zoom"], 50000);
    assert_eq!(hf["scene3d"]["camera"]["rot"]["lat"], 0);
    assert_eq!(hf["scene3d"]["lightRig"]["rot"]["lat"], 18900000);
    let xmls = drawing_xml(&made);
    let sheet_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("orthographicFront"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(sheet_xml.contains("rot=\"5400000\""), "{sheet_xml}");
    assert!(!sheet_xml.contains("fov="), "{sheet_xml}");
    assert!(!sheet_xml.contains("zoom="), "{sheet_xml}");
    assert!(!sheet_xml.contains("backdrop"), "{sheet_xml}");
    assert!(sheet_xml.contains("prst=\"slope\""), "{sheet_xml}");
    let hf_xml = xmls
        .iter()
        .find(|(_, xml)| xml.contains("perspectiveFront"))
        .map(|(_, xml)| xml.as_str())
        .unwrap();
    assert!(hf_xml.contains("lat=\"0\""), "{hf_xml}");
    assert!(hf_xml.contains("fov=\"2700000\""), "{hf_xml}");
    assert!(hf_xml.contains("zoom=\"50000\""), "{hf_xml}");

    let cleared = tmp("scene-off").with_extension("xlsx");
    apply(
        &made,
        &cleared,
        json!([{
            "op": "setPictureScene3d",
            "id": "sheet:Sheet1/pic:1",
            "scene3d": null
        }]),
    )
    .unwrap();
    let xml = drawing_xml(&cleared)
        .into_iter()
        .find(|(_, xml)| xml.contains("slope"))
        .unwrap()
        .1;
    assert!(!xml.contains("scene3d"), "{xml}");
    assert!(xml.contains("rot=\"5400000\""), "{xml}");
    assert!(xml.contains("bevelT"), "{xml}");
    let pic = &inspect_pics(&cleared)["sheets"][0]["pictures"][0];
    assert!(pic["scene3d"].is_null());
    assert_eq!(pic["rot"], 5400000);
    assert_eq!(pic["bevel"]["prst"], "slope");

    let err = apply(
        &cleared,
        &tmp("scene-empty").with_extension("xlsx"),
        json!([{ "op": "setPictureScene3d", "id": "sheet:Sheet1/pic:1" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("scene-fov").with_extension("xlsx").to_string_lossy(),
        "workbook": { "sheets": [{
            "name": "Sheet1",
            "pictures": [{
                "file": png.to_string_lossy(),
                "from": "B2",
                "scene3d": {
                    "camera": { "prst": "perspectiveFront", "fov": 10800001 },
                    "lightRig": { "rig": "threePt", "dir": "t" }
                }
            }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let doc = tmp("scene-docx").with_extension("docx");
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
        &tmp("scene-docx-op").with_extension("docx"),
        json!([{
            "op": "setPictureScene3d",
            "id": "para:1",
            "scene3d": {
                "camera": { "prst": "orthographicFront" },
                "lightRig": { "rig": "threePt", "dir": "t" }
            }
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

fn inspect_scope(path: &Path, scope: serde_json::Value) -> serde_json::Value {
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
