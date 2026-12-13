//! 幻灯片图：名单、换/插/删、尺寸、位置、导出。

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
    let dir = std::env::temp_dir().join("ooxp-pptx-pictures");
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

fn rewrite_part(path: &Path, name: &str, next: &str) {
    let bytes = std::fs::read(path).unwrap();
    let mut zip_in = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip_out = ZipWriter::new(&mut out);
        let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let n = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if n == name {
                data = next.as_bytes().to_vec();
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
            "id": "slide:1",
            "file": png.to_string_lossy(),
            "x": 914400,
            "y": 685800,
            "cx": 1828800,
            "cy": 914400
        }]),
    )
    .unwrap();
}

#[test]
fn inspect_picture_count_without_list() {
    let path = create_deck("count");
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
    assert_eq!(tree["slides"][0]["pictureCount"], 0);
    assert!(tree["slides"][0].get("pictures").is_none());
}

#[test]
fn pictures_scope_does_not_need_slide() {
    let src = create_deck("scope");
    let png = write_png("a", PNG_1X1);
    let inserted = tmp("ins").with_extension("pptx");
    insert_one(&src, &inserted, &png);
    let tree = inspect_pics(&inserted);
    assert!(tree["slides"][0].get("shapes").is_none());
    assert_eq!(tree["slides"][0]["pictures"].as_array().unwrap().len(), 1);
}

#[test]
fn insert_inspect_replace_size_pos_delete_export() {
    let src = create_deck("round");
    let png_a = write_png("a", PNG_1X1);
    let png_b = write_png("b", PNG_1X1_B);
    let inserted = tmp("ins").with_extension("pptx");
    insert_one(&src, &inserted, &png_a);

    let tree = inspect_pics(&inserted);
    assert_eq!(tree["pictureCount"], 1);
    assert_eq!(tree["slides"][0]["pictureCount"], 1);
    let pics = tree["slides"][0]["pictures"].as_array().unwrap();
    assert_eq!(pics.len(), 1);
    assert_eq!(pics[0]["id"], "slide:1/pic:3");
    assert_eq!(pics[0]["cNvPrId"], "3");
    assert_eq!(pics[0]["x"], 914400);
    assert_eq!(pics[0]["y"], 685800);
    assert_eq!(pics[0]["cx"], 1828800);
    assert_eq!(pics[0]["cy"], 914400);
    assert_eq!(pics[0]["flipH"], false);
    assert_eq!(pics[0]["flipV"], false);
    assert_eq!(pics[0]["rot"], 0);
    assert_eq!(pics[0]["srcL"], 0);
    assert_eq!(pics[0]["srcT"], 0);
    assert_eq!(pics[0]["srcR"], 0);
    assert_eq!(pics[0]["srcB"], 0);
    assert_eq!(pics[0]["stable"], true);
    assert_eq!(
        object_keys(&pics[0]),
        [
            "id",
            "cNvPrId",
            "name",
            "x",
            "y",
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
            "stable"
        ]
    );
    assert_eq!(part_bytes(&inserted, "ppt/media/image1.png"), PNG_1X1);

    let xml = String::from_utf8(part_bytes(&inserted, "ppt/slides/slide1.xml")).unwrap();
    assert!(xml.contains(r#"id="3""#));
    assert!(!xml.contains(r#"<p:cNvPr id="1" name="图片"#));

    let replaced = tmp("rep").with_extension("pptx");
    apply(
        &inserted,
        &replaced,
        json!([{
            "op": "replacePicture",
            "id": "slide:1/pic:3",
            "file": png_b.to_string_lossy()
        }]),
    )
    .unwrap();
    let after_rep = inspect_pics(&replaced);
    assert_eq!(after_rep["slides"][0]["pictures"][0]["x"], 914400);
    assert_eq!(after_rep["slides"][0]["pictures"][0]["cx"], 1828800);
    assert_eq!(part_bytes(&replaced, "ppt/media/image2.png"), PNG_1X1_B);
    let names = part_names(&replaced);
    assert!(!names.iter().any(|n| n == "ppt/media/image1.png"));

    let sized = tmp("sz").with_extension("pptx");
    apply(
        &replaced,
        &sized,
        json!([{
            "op": "setPictureSize",
            "id": "slide:1/pic:3",
            "cx": 2743200,
            "cy": 1371600
        }]),
    )
    .unwrap();
    let after_sz = inspect_pics(&sized);
    assert_eq!(after_sz["slides"][0]["pictures"][0]["cx"], 2743200);
    assert_eq!(after_sz["slides"][0]["pictures"][0]["cy"], 1371600);
    assert_eq!(after_sz["slides"][0]["pictures"][0]["x"], 914400);

    let moved = tmp("pos").with_extension("pptx");
    apply(
        &sized,
        &moved,
        json!([{
            "op": "setPicturePos",
            "id": "slide:1/pic:3",
            "x": 1828800,
            "y": 0
        }]),
    )
    .unwrap();
    let after_pos = inspect_pics(&moved);
    assert_eq!(after_pos["slides"][0]["pictures"][0]["x"], 1828800);
    assert_eq!(after_pos["slides"][0]["pictures"][0]["y"], 0);
    assert_eq!(after_pos["slides"][0]["pictures"][0]["cx"], 2743200);

    let exported = tmp("exp").with_extension("png");
    run(&json!({
        "schemaVersion": 1,
        "action": "exportMedia",
        "path": moved.to_string_lossy(),
        "id": "slide:1/pic:3",
        "output": exported.to_string_lossy()
    })
    .to_string())
    .unwrap();
    assert_eq!(std::fs::read(&exported).unwrap(), PNG_1X1_B);

    let deleted = tmp("del").with_extension("pptx");
    apply(
        &moved,
        &deleted,
        json!([{ "op": "deletePicture", "id": "slide:1/pic:3" }]),
    )
    .unwrap();
    let after_del = inspect_pics(&deleted);
    assert_eq!(after_del["pictureCount"], 0);
    assert_eq!(
        after_del["slides"][0]["pictures"].as_array().unwrap().len(),
        0
    );
    let names = part_names(&deleted);
    assert!(!names.iter().any(|n| n.starts_with("ppt/media/")));
}

#[test]
fn insert_without_coords_avoids_origin() {
    let src = create_deck("auto");
    let png = write_png("a", PNG_1X1);
    let out = tmp("auto").with_extension("pptx");
    apply(
        &src,
        &out,
        json!([{
            "op": "insertPicture",
            "id": "slide:1",
            "file": png.to_string_lossy()
        }]),
    )
    .unwrap();
    let tree = inspect_pics(&out);
    let pic = &tree["slides"][0]["pictures"][0];
    assert_ne!((pic["x"].as_i64(), pic["y"].as_i64()), (Some(0), Some(0)));
}

#[test]
fn insert_rejects_shape_id_and_wrap_fields() {
    let src = create_deck("bad");
    let png = write_png("a", PNG_1X1);
    let out = tmp("bad").with_extension("pptx");
    let err = apply(
        &src,
        &out,
        json!([{
            "op": "insertPicture",
            "id": "slide:1/shape:2",
            "file": png.to_string_lossy()
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);

    let err = apply(
        &src,
        &out,
        json!([{
            "op": "insertPicture",
            "id": "slide:1",
            "file": png.to_string_lossy(),
            "from": "A1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn wrap_and_anchor_still_rejected_on_pptx() {
    let src = create_deck("wrap");
    let png = write_png("a", PNG_1X1);
    let inserted = tmp("ins").with_extension("pptx");
    insert_one(&src, &inserted, &png);
    let out = tmp("wrap").with_extension("pptx");
    let err = apply(
        &inserted,
        &out,
        json!([{
            "op": "setPictureWrap",
            "id": "slide:1/pic:3",
            "kind": "inline"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &inserted,
        &out,
        json!([{
            "op": "setPictureAnchor",
            "id": "slide:1/pic:3",
            "from": "A1"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn set_picture_pos_rejected_on_xlsx_and_docx() {
    let xlsx = tmp("pos").with_extension("xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": xlsx.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1" }] }
    })
    .to_string())
    .unwrap();
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": xlsx.to_string_lossy(),
        "ops": [{ "op": "setPicturePos", "id": "sheet:Sheet1/pic:1", "x": 1 }]
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let docx = tmp("pos").with_extension("docx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": docx.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "a" }] }
    })
    .to_string())
    .unwrap();
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": docx.to_string_lossy(),
        "ops": [{ "op": "setPicturePos", "id": "para:index:1/pic:1", "x": 1 }]
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[test]
fn set_shape_text_does_not_touch_picture() {
    let src = create_deck("mix");
    let png = write_png("a", PNG_1X1);
    let inserted = tmp("ins").with_extension("pptx");
    insert_one(&src, &inserted, &png);
    let out = tmp("mix").with_extension("pptx");
    apply(
        &inserted,
        &out,
        json!([{ "op": "setShapeText", "id": "slide:1/shape:2", "text": "新标题" }]),
    )
    .unwrap();
    let tree = inspect_pics(&out);
    assert_eq!(tree["slides"][0]["pictures"][0]["id"], "slide:1/pic:3");
    let RunOutput::Inspect(scoped) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": out.to_string_lossy(),
        "scope": { "slide": 1 }
    })
    .to_string())
    .unwrap() else {
        panic!();
    };
    assert_eq!(scoped["slides"][0]["shapes"][0]["text"], "新标题");
}

#[test]
fn create_writes_two_pictures() {
    let png = write_png("create", PNG_1X1);
    let path = tmp("create-pics").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{ "text": "标题" }],
                "pictures": [
                    {
                        "file": png.to_string_lossy(),
                        "x": 914400,
                        "y": 1828800,
                        "cx": 1828800,
                        "cy": 1828800
                    },
                    {
                        "file": png.to_string_lossy(),
                        "x": 3657600,
                        "y": 1828800,
                        "cx": 1828800,
                        "cy": 1828800
                    }
                ]
            }]
        }
    })
    .to_string())
    .unwrap();

    let tree = inspect_pics(&path);
    assert_eq!(tree["pictureCount"], 2);
    assert_eq!(tree["slides"][0]["pictureCount"], 2);
    let pics = tree["slides"][0]["pictures"].as_array().unwrap();
    assert_eq!(pics[0]["id"], "slide:1/pic:3");
    assert_eq!(pics[0]["x"], 914400);
    assert_eq!(pics[0]["y"], 1828800);
    assert_eq!(pics[0]["cx"], 1828800);
    assert_eq!(pics[0]["cy"], 1828800);
    assert_eq!(pics[1]["id"], "slide:1/pic:4");
    assert_eq!(pics[1]["x"], 3657600);
    assert!(part_names(&path)
        .iter()
        .any(|n| n.starts_with("ppt/media/")));
    let rels = String::from_utf8(part_bytes(&path, "ppt/slides/_rels/slide1.xml.rels")).unwrap();
    assert!(rels.contains("/image"), "页关系应含 image：{rels}");
}

#[test]
fn create_empty_pictures_writes_no_pic() {
    let path = tmp("empty-pics").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": {
            "slides": [{ "shapes": [{ "text": "a" }], "pictures": [] }]
        }
    })
    .to_string())
    .unwrap();
    let tree = inspect_pics(&path);
    assert_eq!(tree["pictureCount"], 0);
    assert_eq!(tree["slides"][0]["pictures"], json!([]));
    assert!(!part_names(&path).iter().any(|n| n.contains("media")));
}

#[test]
fn create_rejects_kind_one_size_and_shape_pictures() {
    let png = write_png("bad", PNG_1X1);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("kind").with_extension("pptx").to_string_lossy(),
        "presentation": {
            "slides": [{
                "pictures": [{
                    "file": png.to_string_lossy(),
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
        Some("presentation.slides[0].pictures[0].kind")
    );

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("onesz").with_extension("pptx").to_string_lossy(),
        "presentation": {
            "slides": [{
                "pictures": [{ "file": png.to_string_lossy(), "cx": 914400 }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert_eq!(err.field_path(), Some("presentation.slides[0].pictures[0]"));

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("shapepic").with_extension("pptx").to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{ "text": "a", "pictures": [] }]
            }]
        }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert_eq!(
        err.field_path(),
        Some("presentation.slides[0].shapes[0].pictures")
    );

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("nofile").with_extension("pptx").to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{ "x": 0, "y": 0 }] }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    assert_eq!(
        err.field_path(),
        Some("presentation.slides[0].pictures[0].file")
    );
}

#[test]
fn picture_descr_newline_survives_shape_text_edit() {
    let png = write_png("descr", PNG_1X1);
    let src = create_deck("descr");
    let with_pic = tmp("descr-pic").with_extension("pptx");
    insert_one(&src, &with_pic, &png);
    let slide = "ppt/slides/slide1.xml";
    let xml = String::from_utf8(part_bytes(&with_pic, slide)).unwrap();
    let at = xml.find("name=\"图片").expect(&xml);
    let end = xml[at..].find("/>").expect(&xml) + at;
    let mut patched = xml.clone();
    patched.insert_str(end, " descr=\"line1&#10;line2\"");
    rewrite_part(&with_pic, slide, &patched);

    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": with_pic.to_string_lossy(),
        "scope": { "slide": 1 }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"]
        .as_str()
        .expect("应有形状 id");
    let out = tmp("descr-out").with_extension("pptx");
    apply(
        &with_pic,
        &out,
        json!([{ "op": "setShapeText", "id": shape_id, "text": "改过" }]),
    )
    .unwrap();
    let written = String::from_utf8(part_bytes(&out, slide)).unwrap();
    assert!(written.contains(r#"descr="line1&#10;line2""#), "{written}");
    assert!(!written.contains("descr=\"line1\n"), "{written}");
}

#[test]
fn picture_xfrm_round_trips_flip_and_rotation() {
    let png = write_png("xfrm", PNG_1X1);
    let src = create_deck("xfrm");
    let plain = tmp("xfrm-plain").with_extension("pptx");
    insert_one(&src, &plain, &png);
    let plain_xml = String::from_utf8(part_bytes(&plain, "ppt/slides/slide1.xml")).unwrap();
    assert!(
        !plain_xml.contains("flipH") && !plain_xml.contains("flipV") && !plain_xml.contains("rot="),
        "{plain_xml}"
    );
    let tree = inspect_pics(&plain);
    let pic = &tree["slides"][0]["pictures"][0];
    assert_eq!(pic["flipH"], false);
    assert_eq!(pic["flipV"], false);
    assert_eq!(pic["rot"], 0);
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let created = tmp("xfrm-create").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": created.to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{
            "file": png.to_string_lossy(),
            "x": 0,
            "y": 0,
            "flipH": true,
            "rot": 10800000
        }] }] }
    })
    .to_string())
    .unwrap();
    let created_tree = inspect_pics(&created);
    let created_pic = &created_tree["slides"][0]["pictures"][0];
    assert_eq!(created_pic["flipH"], true);
    assert_eq!(created_pic["flipV"], false);
    assert_eq!(created_pic["rot"], 10800000);
    let created_xml = String::from_utf8(part_bytes(&created, "ppt/slides/slide1.xml")).unwrap();
    assert!(created_xml.contains("flipH=\"1\""), "{created_xml}");
    assert!(created_xml.contains("rot=\"10800000\""), "{created_xml}");
    assert!(!created_xml.contains("flipV"), "{created_xml}");

    let turned = tmp("xfrm-set").with_extension("pptx");
    apply(
        &plain,
        &turned,
        json!([{
            "op": "setPictureXfrm",
            "id": &pic_id,
            "flipH": true,
            "rot": 10800000
        }]),
    )
    .unwrap();
    let turned_tree = inspect_pics(&turned);
    let turned_pic = &turned_tree["slides"][0]["pictures"][0];
    assert_eq!(turned_pic["flipH"], true);
    assert_eq!(turned_pic["flipV"], false);
    assert_eq!(turned_pic["rot"], 10800000);
    assert_eq!(turned_pic["cx"], cx);
    let turned_xml = String::from_utf8(part_bytes(&turned, "ppt/slides/slide1.xml")).unwrap();
    assert!(turned_xml.contains("flipH=\"1\""), "{turned_xml}");
    assert!(turned_xml.contains("rot=\"10800000\""), "{turned_xml}");

    let cleared = tmp("xfrm-clear").with_extension("pptx");
    apply(
        &turned,
        &cleared,
        json!([{
            "op": "setPictureXfrm",
            "id": &pic_id,
            "flipH": false,
            "rot": 0
        }]),
    )
    .unwrap();
    let cleared_xml = String::from_utf8(part_bytes(&cleared, "ppt/slides/slide1.xml")).unwrap();
    assert!(!cleared_xml.contains("flipH"), "{cleared_xml}");
    assert!(!cleared_xml.contains("rot="), "{cleared_xml}");

    let err = apply(
        &plain,
        &tmp("xfrm-empty").with_extension("pptx"),
        json!([{ "op": "setPictureXfrm", "id": &pic_id }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &plain,
        &tmp("xfrm-shape").with_extension("pptx"),
        json!([{ "op": "setPictureXfrm", "id": "slide:1/shape:1", "flipH": true }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("xfrm-video").with_extension("pptx"),
        json!([{ "op": "setPictureXfrm", "id": "slide:1/video:1", "rot": 60000 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("xfrm-comment").with_extension("pptx"),
        json!([{
            "op": "setPictureXfrm",
            "id": "slide:1/comment:abc/pic:1",
            "flipH": true
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_crop_round_trips_one_edge() {
    let png = write_png("crop", PNG_1X1);
    let src = create_deck("crop");
    let plain = tmp("crop-plain").with_extension("pptx");
    insert_one(&src, &plain, &png);
    let plain_xml = String::from_utf8(part_bytes(&plain, "ppt/slides/slide1.xml")).unwrap();
    assert!(!plain_xml.contains("srcRect"), "{plain_xml}");
    let tree = inspect_pics(&plain);
    let pic = &tree["slides"][0]["pictures"][0];
    assert_eq!(pic["srcL"], 0);
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let created = tmp("crop-create").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": created.to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{
            "file": png.to_string_lossy(),
            "x": 0,
            "y": 0,
            "srcL": 25000
        }] }] }
    })
    .to_string())
    .unwrap();
    let created_pic = &inspect_pics(&created)["slides"][0]["pictures"][0];
    assert_eq!(created_pic["srcL"], 25000);
    assert_eq!(created_pic["srcT"], 0);
    let created_xml = String::from_utf8(part_bytes(&created, "ppt/slides/slide1.xml")).unwrap();
    assert!(created_xml.contains("l=\"25000\""), "{created_xml}");

    let turned = tmp("crop-set").with_extension("pptx");
    apply(
        &plain,
        &turned,
        json!([{ "op": "setPictureCrop", "id": &pic_id, "srcL": 25000 }]),
    )
    .unwrap();
    let turned_pic = &inspect_pics(&turned)["slides"][0]["pictures"][0];
    assert_eq!(turned_pic["srcL"], 25000);
    assert_eq!(turned_pic["cx"], cx);

    let cleared = tmp("crop-clear").with_extension("pptx");
    apply(
        &turned,
        &cleared,
        json!([{ "op": "setPictureCrop", "id": &pic_id, "srcL": 0 }]),
    )
    .unwrap();
    let cleared_xml = String::from_utf8(part_bytes(&cleared, "ppt/slides/slide1.xml")).unwrap();
    assert!(!cleared_xml.contains("srcRect"), "{cleared_xml}");

    let err = apply(
        &plain,
        &tmp("crop-empty").with_extension("pptx"),
        json!([{ "op": "setPictureCrop", "id": &pic_id }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &plain,
        &tmp("crop-shape").with_extension("pptx"),
        json!([{ "op": "setPictureCrop", "id": "slide:1/shape:1", "srcL": 1000 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("crop-video").with_extension("pptx"),
        json!([{ "op": "setPictureCrop", "id": "slide:1/video:1", "srcL": 1000 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("crop-comment").with_extension("pptx"),
        json!([{
            "op": "setPictureCrop",
            "id": "slide:1/comment:abc/pic:1",
            "srcL": 1000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_fill_rect_keeps_the_empty_element_when_edges_return_to_zero() {
    let png = write_png("fill", PNG_1X1);
    let src = create_deck("fill");
    let plain = tmp("fill-plain").with_extension("pptx");
    insert_one(&src, &plain, &png);
    let plain_xml = String::from_utf8(part_bytes(&plain, "ppt/slides/slide1.xml")).unwrap();
    assert!(
        plain_xml.contains("<a:fillRect/>") || plain_xml.contains("<a:fillRect></a:fillRect>"),
        "{plain_xml}"
    );
    let tree = inspect_pics(&plain);
    let pic = &tree["slides"][0]["pictures"][0];
    assert_eq!(pic["fillL"], 0);
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let created = tmp("fill-create").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": created.to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{
            "file": png.to_string_lossy(),
            "x": 0,
            "y": 0,
            "fillL": 15000
        }] }] }
    })
    .to_string())
    .unwrap();
    let created_pic = &inspect_pics(&created)["slides"][0]["pictures"][0];
    assert_eq!(created_pic["fillL"], 15000);
    assert_eq!(created_pic["fillT"], 0);
    let created_xml = String::from_utf8(part_bytes(&created, "ppt/slides/slide1.xml")).unwrap();
    assert!(created_xml.contains("l=\"15000\""), "{created_xml}");
    assert!(!created_xml.contains("srcRect"), "{created_xml}");

    let turned = tmp("fill-set").with_extension("pptx");
    apply(
        &plain,
        &turned,
        json!([{ "op": "setPictureFillRect", "id": &pic_id, "fillL": 15000 }]),
    )
    .unwrap();
    let turned_pic = &inspect_pics(&turned)["slides"][0]["pictures"][0];
    assert_eq!(turned_pic["fillL"], 15000);
    assert_eq!(turned_pic["cx"], cx);

    let cleared = tmp("fill-clear").with_extension("pptx");
    apply(
        &turned,
        &cleared,
        json!([{ "op": "setPictureFillRect", "id": &pic_id, "fillL": 0 }]),
    )
    .unwrap();
    let cleared_xml = String::from_utf8(part_bytes(&cleared, "ppt/slides/slide1.xml")).unwrap();
    assert!(cleared_xml.contains("<a:fillRect/>"), "{cleared_xml}");
    assert!(!cleared_xml.contains("<a:fillRect "), "{cleared_xml}");

    let tiled = tmp("fill-tile").with_extension("pptx");
    std::fs::copy(&plain, &tiled).unwrap();
    let text = String::from_utf8(part_bytes(&tiled, "ppt/slides/slide1.xml")).unwrap();
    rewrite_part(
        &tiled,
        "ppt/slides/slide1.xml",
        &text.replace("<a:stretch><a:fillRect/></a:stretch>", "<a:tile/>"),
    );
    let kept = tmp("fill-tile-out").with_extension("pptx");
    apply(
        &tiled,
        &kept,
        json!([{ "op": "setPictureFillRect", "id": &pic_id, "fillL": 10000 }]),
    )
    .unwrap();
    let kept_xml = String::from_utf8(part_bytes(&kept, "ppt/slides/slide1.xml")).unwrap();
    assert!(kept_xml.contains("<a:tile"), "{kept_xml}");
    assert!(!kept_xml.contains("stretch"), "{kept_xml}");
    assert_eq!(inspect_pics(&kept)["slides"][0]["pictures"][0]["fillL"], 0);

    let err = apply(
        &plain,
        &tmp("fill-empty").with_extension("pptx"),
        json!([{ "op": "setPictureFillRect", "id": &pic_id }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &plain,
        &tmp("fill-shape").with_extension("pptx"),
        json!([{ "op": "setPictureFillRect", "id": "slide:1/shape:1", "fillL": 1000 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("fill-video").with_extension("pptx"),
        json!([{ "op": "setPictureFillRect", "id": "slide:1/video:1", "fillL": 1000 }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("fill-comment").with_extension("pptx"),
        json!([{
            "op": "setPictureFillRect",
            "id": "slide:1/comment:abc/pic:1",
            "fillL": 1000
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_line_writes_width_color_and_dash_then_drops_the_line() {
    let png = write_png("line", PNG_1X1);
    let src = create_deck("line");
    let plain = tmp("line-plain").with_extension("pptx");
    insert_one(&src, &plain, &png);
    let pic = &inspect_pics(&plain)["slides"][0]["pictures"][0];
    assert!(pic["lineWidth"].is_null());
    assert!(pic["lineColor"].is_null());
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let bare = tmp("line-bare").with_extension("pptx");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": bare.to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{
            "file": png.to_string_lossy(),
            "lineWidth": 12700
        }] }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let created = tmp("line-create").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": created.to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{
            "file": png.to_string_lossy(),
            "x": 0,
            "y": 0,
            "lineWidth": 12700,
            "lineColor": "ff0000",
            "lineDash": "dash"
        }] }] }
    })
    .to_string())
    .unwrap();
    let created_pic = &inspect_pics(&created)["slides"][0]["pictures"][0];
    assert_eq!(created_pic["lineWidth"], 12700);
    assert_eq!(created_pic["lineColor"], "FF0000");
    assert_eq!(created_pic["lineDash"], "dash");

    let turned = tmp("line-set").with_extension("pptx");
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
    )
    .unwrap();
    let turned_pic = &inspect_pics(&turned)["slides"][0]["pictures"][0];
    assert_eq!(turned_pic["lineWidth"], 12700);
    assert_eq!(turned_pic["lineColor"], "FF0000");
    assert_eq!(turned_pic["lineDash"], "dash");
    assert_eq!(turned_pic["cx"], cx);

    let cleared = tmp("line-clear").with_extension("pptx");
    apply(
        &turned,
        &cleared,
        json!([{ "op": "setPictureLine", "id": &pic_id, "lineColor": null }]),
    )
    .unwrap();
    let cleared_pic = &inspect_pics(&cleared)["slides"][0]["pictures"][0];
    assert!(cleared_pic["lineWidth"].is_null());
    assert!(cleared_pic["lineColor"].is_null());
    assert!(cleared_pic["lineDash"].is_null());
    let cleared_xml = String::from_utf8(part_bytes(&cleared, "ppt/slides/slide1.xml")).unwrap();
    let pic_xml = cleared_xml
        .split_once("<p:pic>")
        .unwrap()
        .1
        .split_once("</p:pic>")
        .unwrap()
        .0;
    assert!(!pic_xml.contains("<a:ln"), "{pic_xml}");

    let lum = tmp("line-lum").with_extension("pptx");
    apply(
        &turned,
        &lum,
        json!([{
            "op": "setPictureLine",
            "id": &pic_id,
            "lineColor": { "scheme": "accent1", "lumMod": 60000 }
        }]),
    )
    .unwrap();
    let lum_pic = &inspect_pics(&lum)["slides"][0]["pictures"][0];
    assert_eq!(lum_pic["lineColor"]["scheme"], "accent1");
    assert_eq!(lum_pic["lineColor"]["lumMod"], 60000);
    assert!(lum_pic["lineColor"]["lumOff"].is_null());
    assert_eq!(lum_pic["lineWidth"], 12700);
    let lum_xml = String::from_utf8(part_bytes(&lum, "ppt/slides/slide1.xml")).unwrap();
    assert!(
        lum_xml.contains("<a:schemeClr val=\"accent1\"><a:lumMod val=\"60000\"/></a:schemeClr>"),
        "{lum_xml}"
    );

    let err = apply(
        &plain,
        &tmp("line-empty").with_extension("pptx"),
        json!([{ "op": "setPictureLine", "id": &pic_id }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &plain,
        &tmp("line-video").with_extension("pptx"),
        json!([{ "op": "setPictureLine", "id": "slide:1/video:1", "lineColor": "FF0000" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("line-comment").with_extension("pptx"),
        json!([{
            "op": "setPictureLine",
            "id": "slide:1/comment:abc/pic:1",
            "lineColor": "FF0000"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}

#[test]
fn picture_geom_writes_preset_and_keeps_unnamed_guides() {
    let png = write_png("geom", PNG_1X1);
    let src = create_deck("geom");
    let plain = tmp("geom-plain").with_extension("pptx");
    insert_one(&src, &plain, &png);
    let xml = String::from_utf8(part_bytes(&plain, "ppt/slides/slide1.xml")).unwrap();
    let pic_xml = xml
        .split_once("<p:pic>")
        .unwrap()
        .1
        .split_once("</p:pic>")
        .unwrap()
        .0;
    assert!(pic_xml.contains("prst=\"rect\""), "{pic_xml}");
    assert!(
        pic_xml.contains("<a:avLst/>") || pic_xml.contains("<a:avLst></a:avLst>"),
        "{pic_xml}"
    );
    assert!(!pic_xml.contains("srcRect"), "{pic_xml}");
    let pic = &inspect_pics(&plain)["slides"][0]["pictures"][0];
    assert_eq!(pic["prst"], "rect");
    assert_eq!(pic["avLst"], json!([]));
    let pic_id = pic["id"].as_str().unwrap().to_string();
    let cx = pic["cx"].clone();

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": tmp("geom-bad").with_extension("pptx").to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{
            "file": png.to_string_lossy(),
            "prst": "straightConnector1"
        }] }] }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);

    let created = tmp("geom-create").with_extension("pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": created.to_string_lossy(),
        "presentation": { "slides": [{ "pictures": [{
            "file": png.to_string_lossy(),
            "x": 0,
            "y": 0,
            "prst": "roundRect",
            "avLst": [{ "name": "adj", "fmla": "val 25000" }]
        }] }] }
    })
    .to_string())
    .unwrap();
    let created_pic = &inspect_pics(&created)["slides"][0]["pictures"][0];
    assert_eq!(created_pic["prst"], "roundRect");
    assert_eq!(
        created_pic["avLst"],
        json!([{ "name": "adj", "fmla": "val 25000" }])
    );
    let created_id = created_pic["id"].as_str().unwrap().to_string();

    let turned = tmp("geom-set").with_extension("pptx");
    apply(
        &plain,
        &turned,
        json!([{ "op": "setPictureGeom", "id": &pic_id, "prst": "ellipse" }]),
    )
    .unwrap();
    let turned_pic = &inspect_pics(&turned)["slides"][0]["pictures"][0];
    assert_eq!(turned_pic["prst"], "ellipse");
    assert_eq!(turned_pic["avLst"], json!([]));
    assert_eq!(turned_pic["cx"], cx);
    let turned_xml = String::from_utf8(part_bytes(&turned, "ppt/slides/slide1.xml")).unwrap();
    let turned_pic_xml = turned_xml
        .split_once("<p:pic>")
        .unwrap()
        .1
        .split_once("</p:pic>")
        .unwrap()
        .0;
    assert!(
        turned_pic_xml.contains("prst=\"ellipse\""),
        "{turned_pic_xml}"
    );
    assert!(!turned_pic_xml.contains("<a:gd"), "{turned_pic_xml}");
    assert!(!turned_pic_xml.contains("srcRect"), "{turned_pic_xml}");

    let renamed = tmp("geom-keep").with_extension("pptx");
    apply(
        &created,
        &renamed,
        json!([{ "op": "setPictureGeom", "id": &created_id, "prst": "diamond" }]),
    )
    .unwrap();
    let renamed_pic = &inspect_pics(&renamed)["slides"][0]["pictures"][0];
    assert_eq!(renamed_pic["prst"], "diamond");
    assert_eq!(
        renamed_pic["avLst"],
        json!([{ "name": "adj", "fmla": "val 25000" }])
    );

    let cleared = tmp("geom-clear").with_extension("pptx");
    apply(
        &renamed,
        &cleared,
        json!([{ "op": "setPictureGeom", "id": &created_id, "avLst": [] }]),
    )
    .unwrap();
    let cleared_pic = &inspect_pics(&cleared)["slides"][0]["pictures"][0];
    assert_eq!(cleared_pic["prst"], "diamond");
    assert_eq!(cleared_pic["avLst"], json!([]));
    let cleared_xml = String::from_utf8(part_bytes(&cleared, "ppt/slides/slide1.xml")).unwrap();
    let cleared_pic_xml = cleared_xml
        .split_once("<p:pic>")
        .unwrap()
        .1
        .split_once("</p:pic>")
        .unwrap()
        .0;
    assert!(
        cleared_pic_xml.contains("prst=\"diamond\""),
        "{cleared_pic_xml}"
    );
    assert!(!cleared_pic_xml.contains("<a:gd"), "{cleared_pic_xml}");
    assert!(
        cleared_pic_xml.contains("<a:avLst/>") || cleared_pic_xml.contains("<a:avLst></a:avLst>"),
        "{cleared_pic_xml}"
    );

    let err = apply(
        &plain,
        &tmp("geom-empty").with_extension("pptx"),
        json!([{ "op": "setPictureGeom", "id": &pic_id }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
    let err = apply(
        &plain,
        &tmp("geom-video").with_extension("pptx"),
        json!([{ "op": "setPictureGeom", "id": "slide:1/video:1", "prst": "ellipse" }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
    let err = apply(
        &plain,
        &tmp("geom-comment").with_extension("pptx"),
        json!([{
            "op": "setPictureGeom",
            "id": "slide:1/comment:abc/pic:1",
            "prst": "ellipse"
        }]),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);
}
