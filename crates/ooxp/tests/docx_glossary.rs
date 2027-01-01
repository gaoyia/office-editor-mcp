//! docx 构建基块：insertDocPart / insertDocPartContent / deleteDocPart、inspect 计数、xlsx/pptx 拒绝。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode, RunOutput};
use serde_json::{json, Value};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-docx-glossary");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn seq_path(tag: &str, ext: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    tmp_dir().join(format!("{tag}-{n}.{ext}"))
}

fn create_docx(tag: &str, document: Value) -> PathBuf {
    let path = seq_path(tag, "docx");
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

fn inspect(path: &Path, doc_parts: bool) -> Value {
    let RunOutput::Inspect(tree) = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": path.to_string_lossy(),
        "scope": {
            "from": 1,
            "maxParas": 20,
            "docParts": doc_parts,
            "headerFooter": true
        }
    })
    .to_string())
    .unwrap() else {
        panic!("inspect 应返回树");
    };
    tree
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

fn apply(path: &Path, out: &Path, ops: Value) {
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": path.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops
    })
    .to_string())
    .unwrap();
}

fn apply_err(path: &Path, ops: Value) -> ooxp::Error {
    let out = seq_path("should-not-write", "docx");
    let _ = std::fs::remove_file(&out);
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": path.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops
    })
    .to_string())
    .unwrap_err()
}

fn object_keys(v: &Value) -> Vec<&str> {
    v.as_object().unwrap().keys().map(|k| k.as_str()).collect()
}

fn part_exists(path: &Path, name: &str) -> bool {
    let f = std::fs::File::open(path).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();
    let ok = zip.by_name(name).is_ok();
    ok
}

fn part_text(path: &Path, name: &str) -> String {
    let f = std::fs::File::open(path).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();
    let mut zf = zip.by_name(name).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut zf, &mut s).unwrap();
    s
}

fn insert_op() -> Value {
    json!({
        "op": "insertDocPart",
        "id": "docx:document",
        "name": "Clause1",
        "text": "glossary clause"
    })
}

#[test]
fn insert_doc_part_content_then_delete() {
    let src = create_docx(
        "gl-src",
        json!({
            "paragraphs": [
                { "style": "Heading1", "text": "第一章" },
                { "text": "hello" }
            ],
            "headers": [{ "type": "default", "paragraphs": [{ "text": "页眉" }] }]
        }),
    );
    let bare = inspect_bare(&src);
    assert_eq!(bare["docPartCount"], 0);
    assert!(bare.get("docParts").is_none());
    let keys = object_keys(&bare);
    let bib = keys.iter().position(|k| *k == "bibliographyCount").unwrap();
    let dp = keys.iter().position(|k| *k == "docPartCount").unwrap();
    let math = keys.iter().position(|k| *k == "mathCount").unwrap();
    assert!(bib < dp && dp < math, "{keys:?}");

    let with_part = seq_path("gl-insert", "docx");
    apply(&src, &with_part, json!([insert_op()]));
    let tree = inspect(&with_part, true);
    assert_eq!(tree["docPartCount"], 1);
    assert_eq!(tree["docParts"].as_array().unwrap().len(), 1);
    let item = &tree["docParts"][0];
    assert_eq!(
        object_keys(item),
        ["id", "index", "name", "gallery", "category", "type", "behavior", "guid", "text"]
    );
    assert_eq!(item["id"], "docPart:1");
    assert_eq!(item["index"], 1);
    assert_eq!(item["name"], "Clause1");
    assert_eq!(item["gallery"], "custQuickParts");
    assert_eq!(item["category"], "General");
    assert!(item["type"].is_null());
    assert_eq!(item["behavior"], "content");
    let guid = item["guid"].as_str().unwrap();
    assert!(
        guid.starts_with('{') && guid.ends_with('}') && guid.len() == 38,
        "{guid}"
    );
    assert_eq!(item["text"], "glossary clause");
    assert!(part_exists(&with_part, "word/glossary/document.xml"));
    assert!(part_exists(&with_part, "word/glossary/styles.xml"));
    assert!(part_exists(&with_part, "word/glossary/settings.xml"));
    assert!(part_exists(&with_part, "word/glossary/webSettings.xml"));
    assert!(part_exists(&with_part, "word/glossary/fontTable.xml"));
    assert!(part_exists(
        &with_part,
        "word/glossary/_rels/document.xml.rels"
    ));
    let rels = part_text(&with_part, "word/_rels/document.xml.rels");
    assert!(rels.contains("/glossaryDocument"), "{rels}");
    let xml = part_text(&with_part, "word/glossary/document.xml");
    assert!(xml.contains("w:val=\"Clause1\""), "{xml}");
    assert!(xml.contains("w:val=\"custQuickParts\""), "{xml}");
    assert!(xml.contains("mc:Ignorable=\"w14\""), "{xml}");

    let with_body = seq_path("gl-content", "docx");
    apply(
        &with_part,
        &with_body,
        json!([{
            "op": "insertDocPartContent",
            "id": "docx:document",
            "docPart": "docPart:1"
        }]),
    );
    let tree_c = inspect(&with_body, true);
    assert_eq!(tree_c["docPartCount"], 1);
    let texts: Vec<&str> = tree_c["paragraphs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["text"].as_str().unwrap())
        .collect();
    assert!(texts.contains(&"glossary clause"), "{texts:?}");
    assert!(texts.contains(&"hello"), "{texts:?}");

    let gone = seq_path("gl-del", "docx");
    apply(
        &with_body,
        &gone,
        json!([{ "op": "deleteDocPart", "id": "docPart:1" }]),
    );
    let tree2 = inspect(&gone, true);
    assert_eq!(tree2["docPartCount"], 0);
    assert_eq!(tree2["docParts"].as_array().unwrap().len(), 0);
    assert!(!part_exists(&gone, "word/glossary/document.xml"));
    assert!(!part_exists(&gone, "word/glossary/styles.xml"));
    assert!(!part_exists(&gone, "word/glossary/settings.xml"));
    assert!(!part_exists(&gone, "word/glossary/webSettings.xml"));
    assert!(!part_exists(&gone, "word/glossary/fontTable.xml"));
    assert!(!part_exists(&gone, "word/glossary/_rels/document.xml.rels"));
    let rels2 = part_text(&gone, "word/_rels/document.xml.rels");
    assert!(!rels2.contains("/glossaryDocument"), "{rels2}");

    let tree0 = inspect(&src, false);
    let hf = tree0["headers"][0]["paragraphs"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let err_hf = apply_err(
        &src,
        json!([{
            "op": "insertDocPartContent",
            "id": hf,
            "docPart": "docPart:1"
        }]),
    );
    assert_eq!(err_hf.code(), ErrorCode::InvalidId);

    let err_name = apply_err(
        &src,
        json!([{
            "op": "insertDocPart",
            "id": "docx:document",
            "name": "  ",
            "text": "glossary clause"
        }]),
    );
    assert_eq!(err_name.code(), ErrorCode::InvalidField);

    let err_text = apply_err(
        &src,
        json!([{
            "op": "insertDocPart",
            "id": "docx:document",
            "name": "Clause1",
            "text": ""
        }]),
    );
    assert_eq!(err_text.code(), ErrorCode::InvalidField);

    let err_gallery = apply_err(
        &src,
        json!([{
            "op": "insertDocPart",
            "id": "docx:document",
            "name": "Clause1",
            "text": "glossary clause",
            "gallery": "general"
        }]),
    );
    assert_eq!(err_gallery.code(), ErrorCode::InvalidField);

    let err_dup = apply_err(&with_part, json!([insert_op()]));
    assert_eq!(err_dup.code(), ErrorCode::InvalidField);

    let err_id = apply_err(
        &src,
        json!([{
            "op": "insertDocPart",
            "id": tree0["paragraphs"][0]["id"].as_str().unwrap(),
            "name": "Clause1",
            "text": "glossary clause"
        }]),
    );
    assert_eq!(err_id.code(), ErrorCode::InvalidId);

    let err_del = apply_err(&src, json!([{ "op": "deleteDocPart", "id": "docPart:1" }]));
    assert_eq!(err_del.code(), ErrorCode::IdNotFound);

    let err_prefix = apply_err(&src, json!([{ "op": "deleteDocPart", "id": "source:1" }]));
    assert_eq!(err_prefix.code(), ErrorCode::InvalidId);

    let err_content = apply_err(
        &src,
        json!([{
            "op": "insertDocPartContent",
            "id": "docx:document",
            "docPart": "docPart:1"
        }]),
    );
    assert_eq!(err_content.code(), ErrorCode::IdNotFound);
}

#[test]
fn glossary_ops_not_for_xlsx_or_pptx() {
    let xlsx = seq_path("gl-x", "xlsx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": xlsx.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1" }] }
    })
    .to_string())
    .unwrap();
    let xout = seq_path("gl-x-out", "xlsx");
    let err_x = run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": xlsx.to_string_lossy(),
        "output": xout.to_string_lossy(),
        "ops": [{
            "op": "insertDocPart",
            "id": "docx:document",
            "name": "Clause1",
            "text": "glossary clause"
        }]
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err_x.code(), ErrorCode::InvalidField);
    assert!(!xout.exists());

    let err_scope = run(&json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": xlsx.to_string_lossy(),
        "scope": { "docParts": true }
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err_scope.code(), ErrorCode::InvalidField);

    let pptx = seq_path("gl-p", "pptx");
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": pptx.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "a" }] }] }
    })
    .to_string())
    .unwrap();
    let pout = seq_path("gl-p-out", "pptx");
    let err_p = run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": pptx.to_string_lossy(),
        "output": pout.to_string_lossy(),
        "ops": [{
            "op": "insertDocPart",
            "id": "docx:document",
            "name": "Clause1",
            "text": "glossary clause"
        }]
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err_p.code(), ErrorCode::InvalidField);
}

#[test]
fn header_has_no_doc_part_count() {
    let src = create_docx(
        "gl-hf",
        json!({
            "paragraphs": [{ "text": "body" }],
            "headers": [{ "type": "default", "paragraphs": [{ "text": "页眉" }] }]
        }),
    );
    let tree = inspect(&src, true);
    assert!(tree["headers"][0].get("docPartCount").is_none());
    assert!(tree["headers"][0].get("docParts").is_none());
}

#[test]
fn insert_doc_part_content_copies_glossary_picture() {
    let src = create_docx("gl-pic-src", json!({ "paragraphs": [{ "text": "hello" }] }));
    let with_part = seq_path("gl-pic-part", "docx");
    apply(&src, &with_part, json!([insert_op()]));
    inject_glossary_picture(&with_part);
    let out = seq_path("gl-pic-out", "docx");
    apply(
        &with_part,
        &out,
        json!([{
            "op": "insertDocPartContent",
            "id": "docx:document",
            "docPart": "docPart:1"
        }]),
    );
    let doc = part_text(&out, "word/document.xml");
    assert!(doc.contains("a:blip"), "{doc}");
    assert!(!doc.contains("r:embed=\"rIdImg\""), "{doc}");
    let rels = part_text(&out, "word/_rels/document.xml.rels");
    assert!(rels.contains("/image"), "{rels}");
    let has_media = {
        let f = std::fs::File::open(&out).unwrap();
        let mut zip = zip::ZipArchive::new(f).unwrap();
        let mut found = false;
        for i in 0..zip.len() {
            if zip.by_index(i).unwrap().name().starts_with("word/media/") {
                found = true;
                break;
            }
        }
        found
    };
    assert!(has_media);
}

fn inject_glossary_picture(path: &Path) {
    let png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8,
        0xCF, 0xC0, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x18, 0xDD, 0x8D, 0xB4, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let drawing = concat!(
        r#"<w:p><w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">"#,
        r#"<wp:extent cx="914400" cy="914400"/><wp:docPr id="1" name="图"/>"#,
        r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
        r#"<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:nvPicPr><pic:cNvPr id="1" name="图"/><pic:cNvPicPr/></pic:nvPicPr>"#,
        r#"<pic:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
        r#"</a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
    );
    let bytes = std::fs::read(path).unwrap();
    let mut zip_in = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut zip_out = zip::ZipWriter::new(&mut out);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let name = file.name().replace('\\', "/");
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut data).unwrap();
            if name == "word/glossary/document.xml" {
                let mut xml = String::from_utf8(data).unwrap();
                if !xml.contains("xmlns:r=") {
                    xml = xml.replace(
                        "<w:glossaryDocument",
                        r#"<w:glossaryDocument xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
                    );
                }
                xml = xml.replace("</w:docPartBody>", &format!("{drawing}</w:docPartBody>"));
                data = xml.into_bytes();
            }
            if name == "word/glossary/_rels/document.xml.rels" {
                let mut xml = String::from_utf8(data).unwrap();
                xml = xml.replace(
                    "</Relationships>",
                    r#"<Relationship Id="rIdImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/glossary.png"/></Relationships>"#,
                );
                data = xml.into_bytes();
            }
            if name == "[Content_Types].xml" {
                let mut xml = String::from_utf8(data).unwrap();
                if !xml.contains("Extension=\"png\"") {
                    xml = xml.replace(
                        "</Types>",
                        r#"<Default Extension="png" ContentType="image/png"/></Types>"#,
                    );
                }
                data = xml.into_bytes();
            }
            zip_out.start_file(&name, opt).unwrap();
            std::io::Write::write_all(&mut zip_out, &data).unwrap();
        }
        zip_out
            .start_file("word/glossary/media/glossary.png", opt)
            .unwrap();
        std::io::Write::write_all(&mut zip_out, png).unwrap();
        zip_out.finish().unwrap();
    }
    std::fs::write(path, out.into_inner()).unwrap();
}
