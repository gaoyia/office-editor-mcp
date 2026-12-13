//! docx 图与文本框 DrawingML 链。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode, RunOutput};
use serde_json::{json, Value};
use zip::ZipArchive;

const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-docx-drawing-hlink");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tmp(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    tmp_dir().join(format!("{tag}-{n}.docx"))
}

fn write_png(tag: &str) -> PathBuf {
    let path = tmp_dir().join(format!("{tag}-{}.png", SEQ.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, PNG_1X1).unwrap();
    path
}

fn create_doc(tag: &str, document: Value) -> PathBuf {
    let path = tmp(tag);
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "format": "docx",
        "document": document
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
        "ops": ops
    })
    .to_string())
    .unwrap();
}

fn apply_err(src: &Path, ops: Value) -> ooxp::Error {
    let out = tmp("err");
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops
    })
    .to_string())
    .unwrap_err()
}

fn inspect(path: &Path, scope: Value) -> Value {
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

fn part_text(path: &Path, name: &str) -> String {
    let f = std::fs::File::open(path).unwrap();
    let mut zip = ZipArchive::new(f).unwrap();
    let mut zf = zip.by_name(name).unwrap();
    let mut out = String::new();
    zf.read_to_string(&mut out).unwrap();
    out
}

fn listed(path: &Path) -> Value {
    inspect(
        path,
        json!({
            "from": 1,
            "maxParas": 20,
            "pictures": true,
            "textBoxes": true,
            "hyperlinks": true
        }),
    )
}

#[test]
fn picture_drawing_hyperlink_insert_set_delete() {
    let png = write_png("a");
    let src = create_doc(
        "pic",
        json!({
            "paragraphs": [{
                "text": "图",
                "pictures": [{ "file": png.to_string_lossy() }]
            }]
        }),
    );
    let tree0 = listed(&src);
    assert_eq!(tree0["hyperlinkCount"], 0);
    assert_eq!(tree0["hyperlinks"], json!([]));
    let pic = &tree0["paragraphs"][0]["pictures"][0];
    assert!(pic["hyperlink"].is_null());
    assert_eq!(
        object_keys(pic),
        [
            "id",
            "docPrId",
            "name",
            "kind",
            "cx",
            "cy",
            "flipH",
            "flipV",
            "rot",
            "srcL",
            "srcT",
            "srcR",
            "srcB",
            "fillL",
            "fillT",
            "fillR",
            "fillB",
            "lineWidth",
            "lineColor",
            "lineDash",
            "prst",
            "avLst",
            "wrap",
            "stable",
            "hyperlink"
        ]
    );
    let pic_id = pic["id"].as_str().unwrap().to_string();

    let with_link = tmp("link");
    apply(
        &src,
        &with_link,
        json!([{
            "op": "insertHyperlink",
            "id": pic_id,
            "url": "https://example.com/pic"
        }]),
    );
    let tree = listed(&with_link);
    assert_eq!(tree["hyperlinkCount"], 0);
    assert_eq!(tree["hyperlinks"], json!([]));
    let h = &tree["paragraphs"][0]["pictures"][0]["hyperlink"];
    assert_eq!(h["kind"], "url");
    assert_eq!(h["url"], "https://example.com/pic");
    assert!(h["anchor"].is_null());
    assert!(!h["rId"].as_str().unwrap_or("").is_empty());
    let doc = part_text(&with_link, "word/document.xml");
    assert!(doc.contains("hlinkClick"), "{doc}");
    let rels = part_text(&with_link, "word/_rels/document.xml.rels");
    assert!(rels.contains("/hyperlink"), "{rels}");
    assert!(rels.contains("TargetMode=\"External\""), "{rels}");

    let set_out = tmp("set");
    apply(
        &with_link,
        &set_out,
        json!([{
            "op": "setHyperlink",
            "id": pic_id,
            "url": "https://example.org/pic2"
        }]),
    );
    let tree_set = listed(&set_out);
    assert_eq!(
        tree_set["paragraphs"][0]["pictures"][0]["hyperlink"]["url"],
        "https://example.org/pic2"
    );

    let del = tmp("del");
    apply(
        &set_out,
        &del,
        json!([{ "op": "deleteHyperlink", "id": pic_id }]),
    );
    let tree_del = listed(&del);
    assert_eq!(tree_del["pictureCount"], 1);
    assert!(tree_del["paragraphs"][0]["pictures"][0]["hyperlink"].is_null());
    let doc_del = part_text(&del, "word/document.xml");
    assert!(!doc_del.contains("hlinkClick"), "{doc_del}");
}

#[test]
fn picture_drawing_hyperlink_anchor() {
    let png = write_png("bm");
    let src = create_doc(
        "anchor",
        json!({
            "paragraphs": [
                {
                    "text": "图",
                    "pictures": [{ "file": png.to_string_lossy() }],
                    "bookmarks": [{ "name": "SrcBm" }]
                }
            ]
        }),
    );
    let tree0 = listed(&src);
    let pic_id = tree0["paragraphs"][0]["pictures"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let out = tmp("anchor-out");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertHyperlink",
            "id": pic_id,
            "anchor": "SrcBm"
        }]),
    );
    let tree = listed(&out);
    let h = &tree["paragraphs"][0]["pictures"][0]["hyperlink"];
    assert_eq!(h["kind"], "anchor");
    assert_eq!(h["anchor"], "SrcBm");
    assert!(h["url"].is_null());
    let rels = part_text(&out, "word/_rels/document.xml.rels");
    assert!(rels.contains("Target=\"#SrcBm\""), "{rels}");
    assert!(!rels.contains("TargetMode"), "{rels}");
}

#[test]
fn textbox_drawing_hyperlink() {
    let src = create_doc(
        "txbx",
        json!({
            "paragraphs": [{
                "text": "外",
                "textBoxes": [{ "text": "框" }]
            }]
        }),
    );
    let tree0 = listed(&src);
    let box_id = tree0["paragraphs"][0]["textBoxes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(tree0["paragraphs"][0]["textBoxes"][0]["hyperlink"].is_null());
    let keys = object_keys(&tree0["paragraphs"][0]["textBoxes"][0]);
    assert!(keys.contains(&"hyperlink"), "{keys:?}");
    let out = tmp("txbx-link");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertHyperlink",
            "id": box_id,
            "url": "https://example.net/box",
            "tooltip": "框链"
        }]),
    );
    let tree = listed(&out);
    assert_eq!(tree["hyperlinkCount"], 0);
    let h = &tree["paragraphs"][0]["textBoxes"][0]["hyperlink"];
    assert_eq!(h["kind"], "url");
    assert_eq!(h["url"], "https://example.net/box");
    assert_eq!(h["tooltip"], "框链");
}

#[test]
fn drawing_hyperlink_rejects() {
    let png = write_png("rej");
    let src = create_doc(
        "rej",
        json!({
            "paragraphs": [{
                "text": "外",
                "pictures": [{ "file": png.to_string_lossy() }],
                "textBoxes": [{ "text": "框" }]
            }]
        }),
    );
    let tree = listed(&src);
    let pic_id = tree["paragraphs"][0]["pictures"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let err_text = apply_err(
        &src,
        json!([{
            "op": "insertHyperlink",
            "id": pic_id,
            "text": "不要",
            "url": "https://example.com"
        }]),
    );
    assert_eq!(err_text.code(), ErrorCode::InvalidField);

    let inner_para = inspect(
        &src,
        json!({
            "from": 1,
            "maxParas": 20,
            "textBoxes": true,
            "textBoxContent": true
        }),
    )["paragraphs"][0]["textBoxes"][0]["paragraphs"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let with_inner = tmp("inner-pic");
    apply(
        &src,
        &with_inner,
        json!([{
            "op": "insertPicture",
            "id": inner_para,
            "file": png.to_string_lossy()
        }]),
    );
    let listed_inner = inspect(
        &with_inner,
        json!({
            "from": 1,
            "maxParas": 20,
            "pictures": true,
            "textBoxes": true,
            "textBoxContent": true
        }),
    );
    let inner_pic = listed_inner["paragraphs"][0]["textBoxes"][0]["paragraphs"][0]["pictures"][0]
        ["id"]
        .as_str()
        .unwrap()
        .to_string();
    let linked_inner = tmp("inner-link");
    apply(
        &with_inner,
        &linked_inner,
        json!([{
            "op": "insertHyperlink",
            "id": inner_pic,
            "url": "https://example.com/inner"
        }]),
    );
    let tree_inner = inspect(
        &linked_inner,
        json!({
            "from": 1,
            "maxParas": 20,
            "pictures": true,
            "textBoxes": true,
            "textBoxContent": true,
            "hyperlinks": true
        }),
    );
    assert_eq!(tree_inner["hyperlinkCount"], 0);
    assert_eq!(
        tree_inner["paragraphs"][0]["textBoxes"][0]["paragraphs"][0]["pictures"][0]["hyperlink"]
            ["url"],
        "https://example.com/inner"
    );

    let with_link = tmp("dup");
    apply(
        &src,
        &with_link,
        json!([{
            "op": "insertHyperlink",
            "id": pic_id,
            "url": "https://example.com"
        }]),
    );
    let err_dup = apply_err(
        &with_link,
        json!([{
            "op": "insertHyperlink",
            "id": pic_id,
            "url": "https://example.org"
        }]),
    );
    assert_eq!(err_dup.code(), ErrorCode::InvalidField);
}

#[test]
fn picture_xfrm_round_trips_flip_and_rotation() {
    let png = write_png("xfrm");
    let plain = create_doc(
        "xfrm-plain",
        json!({
            "paragraphs": [{
                "text": "图",
                "pictures": [{ "file": png.to_string_lossy() }]
            }]
        }),
    );
    let plain_xml = part_text(&plain, "word/document.xml");
    assert!(
        !plain_xml.contains("flipH") && !plain_xml.contains("flipV") && !plain_xml.contains("rot="),
        "{plain_xml}"
    );
    let tree = listed(&plain);
    let pic = &tree["paragraphs"][0]["pictures"][0];
    assert_eq!(pic["flipH"], false);
    assert_eq!(pic["flipV"], false);
    assert_eq!(pic["rot"], 0);
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let created = create_doc(
        "xfrm-create",
        json!({
            "paragraphs": [{
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "flipH": true,
                    "rot": 10800000
                }]
            }]
        }),
    );
    let created_tree = listed(&created);
    let created_pic = &created_tree["paragraphs"][0]["pictures"][0];
    assert_eq!(created_pic["flipH"], true);
    assert_eq!(created_pic["flipV"], false);
    assert_eq!(created_pic["rot"], 10800000);
    let created_xml = part_text(&created, "word/document.xml");
    assert!(created_xml.contains("flipH=\"1\""), "{created_xml}");
    assert!(created_xml.contains("rot=\"10800000\""), "{created_xml}");
    assert!(!created_xml.contains("flipV"), "{created_xml}");

    let host = create_doc("xfrm-host", json!({ "paragraphs": [{ "text": "甲" }] }));
    let host_tree = listed(&host);
    let para_id = host_tree["paragraphs"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let inserted = tmp("xfrm-ins");
    apply(
        &host,
        &inserted,
        json!([{
            "op": "insertPicture",
            "id": para_id,
            "file": png.to_string_lossy(),
            "flipH": true,
            "rot": 10800000
        }]),
    );
    let inserted_tree = listed(&inserted);
    let inserted_pic = &inserted_tree["paragraphs"][0]["pictures"][0];
    assert_eq!(inserted_pic["flipH"], true);
    assert_eq!(inserted_pic["rot"], 10800000);

    let turned = tmp("xfrm-set");
    apply(
        &plain,
        &turned,
        json!([{
            "op": "setPictureXfrm",
            "id": &pic_id,
            "flipH": true,
            "rot": 10800000
        }]),
    );
    let turned_tree = listed(&turned);
    let turned_pic = &turned_tree["paragraphs"][0]["pictures"][0];
    assert_eq!(turned_pic["flipH"], true);
    assert_eq!(turned_pic["flipV"], false);
    assert_eq!(turned_pic["rot"], 10800000);
    assert_eq!(turned_pic["cx"], cx);
    let turned_xml = part_text(&turned, "word/document.xml");
    assert!(turned_xml.contains("flipH=\"1\""), "{turned_xml}");
    assert!(turned_xml.contains("rot=\"10800000\""), "{turned_xml}");

    let cleared = tmp("xfrm-clear");
    apply(
        &turned,
        &cleared,
        json!([{
            "op": "setPictureXfrm",
            "id": &pic_id,
            "flipH": false,
            "rot": 0
        }]),
    );
    let cleared_xml = part_text(&cleared, "word/document.xml");
    assert!(!cleared_xml.contains("flipH"), "{cleared_xml}");
    assert!(!cleared_xml.contains("rot="), "{cleared_xml}");

    let err = apply_err(&plain, json!([{ "op": "setPictureXfrm", "id": &pic_id }]));
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply_err(
        &plain,
        json!([{ "op": "setPictureXfrm", "id": "para:1/shape:1", "flipH": true }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_crop_round_trips_one_edge() {
    let png = write_png("crop");
    let plain = create_doc(
        "crop-plain",
        json!({
            "paragraphs": [{
                "text": "图",
                "pictures": [{ "file": png.to_string_lossy() }]
            }]
        }),
    );
    let plain_xml = part_text(&plain, "word/document.xml");
    assert!(!plain_xml.contains("srcRect"), "{plain_xml}");
    let tree = listed(&plain);
    let pic = &tree["paragraphs"][0]["pictures"][0];
    assert_eq!(pic["srcL"], 0);
    let pic_id = pic["id"].as_str().unwrap().to_string();

    let created = create_doc(
        "crop-create",
        json!({
            "paragraphs": [{
                "pictures": [{ "file": png.to_string_lossy(), "srcL": 25000 }]
            }]
        }),
    );
    let created_tree = listed(&created);
    assert_eq!(created_tree["paragraphs"][0]["pictures"][0]["srcL"], 25000);
    assert_eq!(created_tree["paragraphs"][0]["pictures"][0]["srcT"], 0);
    let created_xml = part_text(&created, "word/document.xml");
    assert!(created_xml.contains("l=\"25000\""), "{created_xml}");
    assert!(created_xml.contains("srcRect"), "{created_xml}");

    let turned = tmp("crop-set");
    apply(
        &plain,
        &turned,
        json!([{ "op": "setPictureCrop", "id": &pic_id, "srcL": 25000 }]),
    );
    let turned_tree = listed(&turned);
    assert_eq!(turned_tree["paragraphs"][0]["pictures"][0]["srcL"], 25000);
    assert_eq!(turned_tree["paragraphs"][0]["pictures"][0]["cx"], pic["cx"]);
    let turned_xml = part_text(&turned, "word/document.xml");
    assert!(turned_xml.contains("l=\"25000\""), "{turned_xml}");

    let cleared = tmp("crop-clear");
    apply(
        &turned,
        &cleared,
        json!([{ "op": "setPictureCrop", "id": &pic_id, "srcL": 0 }]),
    );
    let cleared_xml = part_text(&cleared, "word/document.xml");
    assert!(!cleared_xml.contains("srcRect"), "{cleared_xml}");

    let err = apply_err(&plain, json!([{ "op": "setPictureCrop", "id": &pic_id }]));
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply_err(
        &plain,
        json!([{ "op": "setPictureCrop", "id": "para:1/shape:1", "srcL": 1000 }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_fill_rect_keeps_the_empty_element_when_edges_return_to_zero() {
    let png = write_png("fill");
    let plain = create_doc(
        "fill-plain",
        json!({
            "paragraphs": [{
                "text": "图",
                "pictures": [{ "file": png.to_string_lossy() }]
            }]
        }),
    );
    let plain_xml = part_text(&plain, "word/document.xml");
    assert!(
        plain_xml.contains("<a:fillRect/>") || plain_xml.contains("<a:fillRect></a:fillRect>"),
        "{plain_xml}"
    );
    let tree = listed(&plain);
    let pic = &tree["paragraphs"][0]["pictures"][0];
    assert_eq!(pic["fillL"], 0);
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let created = create_doc(
        "fill-create",
        json!({
            "paragraphs": [{
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "kind": "anchor",
                    "wrap": "square",
                    "fillL": 15000
                }]
            }]
        }),
    );
    let created_pic = &listed(&created)["paragraphs"][0]["pictures"][0];
    assert_eq!(created_pic["kind"], "anchor");
    assert_eq!(created_pic["fillL"], 15000);
    assert_eq!(created_pic["fillT"], 0);
    let created_xml = part_text(&created, "word/document.xml");
    assert!(created_xml.contains("l=\"15000\""), "{created_xml}");
    assert!(!created_xml.contains("srcRect"), "{created_xml}");

    let turned = tmp("fill-set");
    apply(
        &plain,
        &turned,
        json!([{ "op": "setPictureFillRect", "id": &pic_id, "fillL": 15000 }]),
    );
    let turned_pic = &listed(&turned)["paragraphs"][0]["pictures"][0];
    assert_eq!(turned_pic["fillL"], 15000);
    assert_eq!(turned_pic["cx"], cx);

    let cleared = tmp("fill-clear");
    apply(
        &turned,
        &cleared,
        json!([{ "op": "setPictureFillRect", "id": &pic_id, "fillL": 0 }]),
    );
    let cleared_xml = part_text(&cleared, "word/document.xml");
    assert!(cleared_xml.contains("<a:fillRect/>"), "{cleared_xml}");
    assert!(!cleared_xml.contains("<a:fillRect "), "{cleared_xml}");

    let err = apply_err(
        &plain,
        json!([{ "op": "setPictureFillRect", "id": &pic_id }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply_err(
        &plain,
        json!([{ "op": "setPictureFillRect", "id": "para:1/shape:1", "fillL": 1000 }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_line_writes_width_color_and_dash_then_drops_the_line() {
    let png = write_png("line");
    let plain = create_doc(
        "line-plain",
        json!({
            "paragraphs": [{
                "text": "图",
                "pictures": [{ "file": png.to_string_lossy() }]
            }]
        }),
    );
    let plain_xml = part_text(&plain, "word/document.xml");
    assert!(!plain_xml.contains("<a:ln"), "{plain_xml}");
    let pic = &listed(&plain)["paragraphs"][0]["pictures"][0];
    assert!(pic["lineWidth"].is_null());
    assert!(pic["lineColor"].is_null());
    assert!(pic["lineDash"].is_null());
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let bare = tmp("line-bare");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": bare.to_string_lossy(),
        "format": "docx",
        "document": { "paragraphs": [{
            "pictures": [{ "file": png.to_string_lossy(), "lineWidth": 12700 }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let created = create_doc(
        "line-create",
        json!({
            "paragraphs": [{
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "kind": "anchor",
                    "wrap": "square",
                    "lineWidth": 12700,
                    "lineColor": "ff0000",
                    "lineDash": "dash"
                }]
            }]
        }),
    );
    let created_pic = &listed(&created)["paragraphs"][0]["pictures"][0];
    assert_eq!(created_pic["kind"], "anchor");
    assert_eq!(created_pic["lineWidth"], 12700);
    assert_eq!(created_pic["lineColor"], "FF0000");
    assert_eq!(created_pic["lineDash"], "dash");
    let created_xml = part_text(&created, "word/document.xml");
    assert!(created_xml.contains("w=\"12700\""), "{created_xml}");
    assert!(created_xml.contains("val=\"FF0000\""), "{created_xml}");
    assert!(created_xml.contains("val=\"dash\""), "{created_xml}");

    let turned = tmp("line-set");
    apply(
        &plain,
        &turned,
        json!([{
            "op": "setPictureLine",
            "id": &pic_id,
            "lineWidth": 12700,
            "lineColor": "ff0000",
            "lineDash": "dash"
        }]),
    );
    let turned_pic = &listed(&turned)["paragraphs"][0]["pictures"][0];
    assert_eq!(turned_pic["lineWidth"], 12700);
    assert_eq!(turned_pic["lineColor"], "FF0000");
    assert_eq!(turned_pic["lineDash"], "dash");
    assert_eq!(turned_pic["cx"], cx);

    let cleared = tmp("line-clear");
    apply(
        &turned,
        &cleared,
        json!([{ "op": "setPictureLine", "id": &pic_id, "lineColor": null }]),
    );
    let cleared_xml = part_text(&cleared, "word/document.xml");
    assert!(!cleared_xml.contains("<a:ln"), "{cleared_xml}");
    let cleared_pic = &listed(&cleared)["paragraphs"][0]["pictures"][0];
    assert!(cleared_pic["lineWidth"].is_null());
    assert!(cleared_pic["lineColor"].is_null());

    let lum = tmp("line-lum");
    apply(
        &turned,
        &lum,
        json!([{
            "op": "setPictureLine",
            "id": &pic_id,
            "lineColor": { "scheme": "accent1", "lumMod": 60000 }
        }]),
    );
    let lum_pic = &listed(&lum)["paragraphs"][0]["pictures"][0];
    assert_eq!(lum_pic["lineColor"]["scheme"], "accent1");
    assert_eq!(lum_pic["lineColor"]["lumMod"], 60000);
    assert!(lum_pic["lineColor"]["lumOff"].is_null());
    assert_eq!(lum_pic["lineWidth"], 12700);
    let lum_xml = part_text(&lum, "word/document.xml");
    assert!(
        lum_xml.contains("<a:schemeClr val=\"accent1\"><a:lumMod val=\"60000\"/></a:schemeClr>"),
        "{lum_xml}"
    );

    let err = apply_err(&plain, json!([{ "op": "setPictureLine", "id": &pic_id }]));
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply_err(
        &plain,
        json!([{ "op": "setPictureLine", "id": "para:1/shape:1", "lineColor": "FF0000" }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_geom_writes_preset_and_keeps_unnamed_guides() {
    let png = write_png("geom");
    let plain = create_doc(
        "geom-plain",
        json!({
            "paragraphs": [{
                "text": "图",
                "pictures": [{ "file": png.to_string_lossy() }]
            }]
        }),
    );
    let plain_xml = part_text(&plain, "word/document.xml");
    assert!(plain_xml.contains("prst=\"rect\""), "{plain_xml}");
    assert!(
        plain_xml.contains("<a:avLst/>") || plain_xml.contains("<a:avLst></a:avLst>"),
        "{plain_xml}"
    );
    assert!(!plain_xml.contains("srcRect"), "{plain_xml}");
    let pic = &listed(&plain)["paragraphs"][0]["pictures"][0];
    assert_eq!(pic["prst"], "rect");
    assert_eq!(pic["avLst"], json!([]));
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("geom-bad").to_string_lossy(),
        "format": "docx",
        "document": { "paragraphs": [{
            "pictures": [{ "file": png.to_string_lossy(), "prst": "straightConnector1" }]
        }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let created = create_doc(
        "geom-create",
        json!({
            "paragraphs": [{
                "pictures": [{
                    "file": png.to_string_lossy(),
                    "kind": "anchor",
                    "wrap": "square",
                    "prst": "roundRect",
                    "avLst": [{ "name": "adj", "fmla": "val 25000" }]
                }]
            }]
        }),
    );
    let created_pic = &listed(&created)["paragraphs"][0]["pictures"][0];
    assert_eq!(created_pic["prst"], "roundRect");
    assert_eq!(
        created_pic["avLst"],
        json!([{ "name": "adj", "fmla": "val 25000" }])
    );
    let created_xml = part_text(&created, "word/document.xml");
    assert!(created_xml.contains("prst=\"roundRect\""), "{created_xml}");
    assert!(created_xml.contains("name=\"adj\""), "{created_xml}");
    assert!(!created_xml.contains("srcRect"), "{created_xml}");

    let turned = tmp("geom-set");
    apply(
        &plain,
        &turned,
        json!([{ "op": "setPictureGeom", "id": &pic_id, "prst": "ellipse" }]),
    );
    let turned_pic = &listed(&turned)["paragraphs"][0]["pictures"][0];
    assert_eq!(turned_pic["prst"], "ellipse");
    assert_eq!(turned_pic["avLst"], json!([]));
    assert_eq!(turned_pic["cx"], cx);
    let turned_xml = part_text(&turned, "word/document.xml");
    assert!(turned_xml.contains("prst=\"ellipse\""), "{turned_xml}");
    assert!(!turned_xml.contains("<a:gd"), "{turned_xml}");
    assert!(!turned_xml.contains("srcRect"), "{turned_xml}");

    let created_id = created_pic["id"].as_str().unwrap().to_string();
    let renamed = tmp("geom-keep");
    apply(
        &created,
        &renamed,
        json!([{ "op": "setPictureGeom", "id": &created_id, "prst": "diamond" }]),
    );
    let renamed_pic = &listed(&renamed)["paragraphs"][0]["pictures"][0];
    assert_eq!(renamed_pic["prst"], "diamond");
    assert_eq!(
        renamed_pic["avLst"],
        json!([{ "name": "adj", "fmla": "val 25000" }])
    );

    let cleared = tmp("geom-clear");
    apply(
        &renamed,
        &cleared,
        json!([{ "op": "setPictureGeom", "id": &created_id, "avLst": [] }]),
    );
    let cleared_xml = part_text(&cleared, "word/document.xml");
    assert!(cleared_xml.contains("prst=\"diamond\""), "{cleared_xml}");
    assert!(!cleared_xml.contains("<a:gd"), "{cleared_xml}");
    assert!(
        cleared_xml.contains("<a:avLst/>") || cleared_xml.contains("<a:avLst></a:avLst>"),
        "{cleared_xml}"
    );
    let cleared_pic = &listed(&cleared)["paragraphs"][0]["pictures"][0];
    assert_eq!(cleared_pic["prst"], "diamond");
    assert_eq!(cleared_pic["avLst"], json!([]));

    let err = apply_err(&plain, json!([{ "op": "setPictureGeom", "id": &pic_id }]));
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply_err(
        &plain,
        json!([{ "op": "setPictureGeom", "id": "para:1/shape:1", "prst": "ellipse" }]),
    );
    assert_eq!(err.code(), ErrorCode::InvalidId);
}
