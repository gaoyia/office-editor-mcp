use super::*;

pub(super) fn insert_note_on_first_para(
    src: &std::path::Path,
    tag: &str,
    op: &str,
    text: &str,
) -> PathBuf {
    let id = first_para_id(src);
    let out = src.with_file_name(format!("{tag}.docx"));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [{ "op": op, "id": id, "text": text }]
    }));
    out
}

#[cfg(windows)]
#[test]
pub(super) fn footnote_mark_and_body_are_drawn() {
    let src = tmp("fn-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "fn-one", "insertFootnote", "Note");
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 90, 180, 140).expect("body A + mark");
    assert_eq!(a.0, 96, "body left box={a:?}");
    assert!(
        (96..=103).contains(&a.1),
        "body top should stay near the origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Footnote area sits above the bottom margin (~96 px).
    let bottom = ink_box_in(&rgb, 794, 1123, 90, 900, 500, 1040).expect("footnote area");
    assert!(
        bottom.1 >= 900 && bottom.1 + bottom.3 <= 1040 && bottom.2 > 20,
        "footnote ink should sit near the page bottom, got {bottom:?}"
    );
    let mut has_note = false;
    for y in bottom.1..bottom.1 + bottom.3 {
        for x in bottom.0..bottom.0 + bottom.2 {
            if pixel(&rgb, 794, x, y) == [0, 0, 0] {
                has_note = true;
            }
        }
    }
    assert!(
        has_note,
        "footnote body should have black ink, box={bottom:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn two_footnotes_are_numbered_sequentially() {
    let src = tmp("fn2-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "AB"}] }
    }));
    let first = insert_note_on_first_para(&src, "fn2-one", "insertFootnote", "One");
    let id = first_para_id(&first);
    let doc = first.with_file_name("fn2-two.docx");
    if doc.exists() {
        std::fs::remove_file(&doc).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": first.to_string_lossy(),
        "output": doc.to_string_lossy(),
        "ops": [{ "op": "insertFootnote", "id": id, "text": "Two" }]
    }));
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let bottom = ink_box_in(&rgb, 794, 1123, 90, 850, 500, 1040).expect("two footnotes");
    assert!(
        bottom.3 > 24,
        "two footnote bodies should stack, box={bottom:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn endnote_is_drawn_after_body() {
    let src = tmp("en-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "en-one", "insertEndnote", "End");
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 90, 180, 130).expect("body A + mark");
    assert_eq!(a.0, 96, "body left box={a:?}");
    assert!(
        (96..=103).contains(&a.1),
        "body top should stay near the origin, box={a:?}"
    );
    let rest =
        ink_box_in(&rgb, 794, 1123, 90, a.1 + a.3 + 2, 500, 800).expect("endnote after body");
    assert!(
        rest.1 > 110 && rest.1 < 250,
        "endnote should start after the body paragraph, got {rest:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn footnote_in_table_cell_is_drawn() {
    let src = tmp("fn-tbl-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{"text": ""}],
            "tables": [{ "cells": [["A", ""], ["", ""]] }]
        }
    }));
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 20, "tables": true }
    })) else {
        panic!("inspect");
    };
    let cell_id = tree["tables"][0]["rows"][0]["cells"][0]["paragraphs"][0]["id"]
        .as_str()
        .expect("cell para")
        .to_string();
    let doc = src.with_file_name("fn-tbl.docx");
    if doc.exists() {
        std::fs::remove_file(&doc).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": doc.to_string_lossy(),
        "ops": [{ "op": "insertFootnote", "id": cell_id, "text": "Cell" }]
    }));
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let bottom = ink_box_in(&rgb, 794, 1123, 90, 850, 500, 1040).expect("cell footnote");
    assert!(
        bottom.2 > 10 && bottom.3 > 8,
        "table-cell footnote box={bottom:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn footnote_roman_num_fmt_is_drawn() {
    let src = tmp("fn-roman-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "fn-roman", "insertFootnote", "Note");
    let roman = rewrite_sect_footnote_fmt(&doc, "lowerRoman");
    let (w, h, rgb) = decode_png(&export(&roman, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 90, 180, 140).expect("body A + roman mark");
    assert_eq!(a.0, 96, "body left box={a:?}");
    assert!(
        (96..=103).contains(&a.1),
        "body top should stay near the origin, box={a:?}"
    );
    let bottom = ink_box_in(&rgb, 794, 1123, 90, 900, 500, 1040).expect("roman footnote area");
    assert!(
        bottom.1 >= 900 && bottom.1 + bottom.3 <= 1040 && bottom.2 > 20,
        "lowerRoman footnote should sit near the page bottom, got {bottom:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn footnote_upper_roman_and_chicago_num_fmt_are_drawn() {
    let src = tmp("fn-fmt-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "fn-fmt", "insertFootnote", "Note");
    for fmt in ["upperRoman", "chicago", "lowerLetter", "upperLetter"] {
        let out = rewrite_sect_footnote_fmt(&doc, fmt);
        let (_w, _h, rgb) = decode_png(&export(&out, "page:1").unwrap());
        let bottom = ink_box_in(&rgb, 794, 1123, 90, 900, 500, 1040).expect(fmt);
        assert!(
            bottom.1 >= 900 && bottom.1 + bottom.3 <= 1040 && bottom.2 > 8,
            "{fmt} footnote should sit near the page bottom, got {bottom:?}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn footnote_settings_only_roman_num_fmt_stays_decimal() {
    let src = tmp("fn-settings-roman-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "fn-settings-roman", "insertFootnote", "Note");
    let settings_only = rewrite_settings_footnote_fmt(&doc, "lowerRoman");
    let decimal = export(&doc, "page:1").unwrap();
    let painted = export(&settings_only, "page:1").unwrap();
    assert_eq!(
        painted, decimal,
        "settings-only lowerRoman must keep official decimal marks"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn footnote_export_alias_num_fmts_match_canonical() {
    // Official ExportAsFixedFormat (t469/t470): bullet|hex ≡ decimal;
    // russianLower ≡ lowerLetter; russianUpper ≡ upperLetter.
    let src = tmp("fn-alias-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "fn-alias", "insertFootnote", "Note");
    let decimal = rewrite_sect_footnote_fmt(&doc, "decimal");
    let lower = rewrite_sect_footnote_fmt(&doc, "lowerLetter");
    let upper = rewrite_sect_footnote_fmt(&doc, "upperLetter");
    let decimal_png = export(&decimal, "page:1").unwrap();
    let lower_png = export(&lower, "page:1").unwrap();
    let upper_png = export(&upper, "page:1").unwrap();
    for fmt in ["bullet", "hex"] {
        let out = rewrite_sect_footnote_fmt(&doc, fmt);
        assert_eq!(
            export(&out, "page:1").unwrap(),
            decimal_png,
            "{fmt} must match decimal Export paint"
        );
    }
    let rl = rewrite_sect_footnote_fmt(&doc, "russianLower");
    assert_eq!(
        export(&rl, "page:1").unwrap(),
        lower_png,
        "russianLower must match lowerLetter"
    );
    let ru = rewrite_sect_footnote_fmt(&doc, "russianUpper");
    assert_eq!(
        export(&ru, "page:1").unwrap(),
        upper_png,
        "russianUpper must match upperLetter"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn footnote_unknown_num_fmt_is_not_implemented() {
    let src = tmp("fn-aiueo-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "fn-aiueo", "insertFootnote", "Note");
    let aiueo = rewrite_sect_footnote_fmt(&doc, "aiueo");
    let err = export(&aiueo, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

pub(super) fn rewrite_sect_footnote_fmt(src: &std::path::Path, fmt: &str) -> PathBuf {
    use std::io::{Cursor, Read, Write};
    let out = src.with_file_name(format!(
        "{}-{}.docx",
        src.file_stem().unwrap().to_string_lossy(),
        fmt
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zout = zip::ZipWriter::new(&mut buf);
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name == "word/document.xml" {
                let mut xml = String::from_utf8(data).unwrap();
                let pr =
                    format!("<w:footnotePr><w:numFmt w:val=\"{fmt}\"/></w:footnotePr></w:sectPr>");
                if xml.contains("</w:sectPr>") {
                    xml = xml.replacen("</w:sectPr>", &pr, 1);
                } else {
                    panic!("no sectPr");
                }
                data = xml.into_bytes();
            }
            let opts = zip::write::SimpleFileOptions::default();
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(&out, buf.into_inner()).unwrap();
    out
}

pub(super) fn rewrite_settings_footnote_fmt(src: &std::path::Path, fmt: &str) -> PathBuf {
    use std::io::{Cursor, Read, Write};
    let out = src.with_file_name(format!(
        "{}-settings-{}.docx",
        src.file_stem().unwrap().to_string_lossy(),
        fmt
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zout = zip::ZipWriter::new(&mut buf);
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name == "word/settings.xml" {
                let mut xml = String::from_utf8(data).unwrap();
                let extra = format!(r#"<w:numFmt w:val="{fmt}"/>"#);
                if xml.contains("<w:footnotePr>") {
                    xml = xml.replacen("<w:footnotePr>", &format!("<w:footnotePr>{extra}"), 1);
                } else if xml.contains("</w:settings>") {
                    xml = xml.replacen(
                        "</w:settings>",
                        &format!("<w:footnotePr>{extra}</w:footnotePr></w:settings>"),
                        1,
                    );
                } else {
                    panic!("no settings footnotePr");
                }
                data = xml.into_bytes();
            }
            let opts = zip::write::SimpleFileOptions::default();
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(&out, buf.into_inner()).unwrap();
    out
}

pub(super) fn insert_math_on_first_para(
    src: &std::path::Path,
    tag: &str,
    op: serde_json::Value,
) -> PathBuf {
    let id = first_para_id(src);
    let out = src.with_file_name(format!("{tag}.docx"));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let mut obj = op;
    obj["id"] = json!(id);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [obj]
    }));
    out
}

pub(super) fn frac_expr() -> serde_json::Value {
    json!([{
        "type": "frac",
        "num": [{ "type": "text", "text": "a" }],
        "den": [{ "type": "text", "text": "b" }]
    }])
}

#[cfg(windows)]
#[test]
pub(super) fn display_fraction_is_drawn_below_body() {
    let src = tmp("math-frac-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-frac",
        json!({ "op": "insertMath", "kind": "display", "expr": frac_expr() }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!((a.0, a.1), (96, 101), "body origin box={a:?}");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    let math = ink_box_in(&rgb, 794, 1123, 200, 110, 600, 400).expect("display fraction");
    assert!(
        math.2 > 8 && math.3 > 12,
        "fraction should have width and height, box={math:?}"
    );
    assert!(
        math.1 > a.1 + a.3,
        "display math should sit below body A, body={a:?} math={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn inline_superscript_is_drawn_with_body() {
    let src = tmp("math-sup-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-sup",
        json!({
            "op": "insertMath",
            "kind": "inline",
            "expr": [{
                "type": "sSup",
                "e": [{ "type": "text", "text": "x" }],
                "sup": [{ "type": "text", "text": "2" }]
            }]
        }),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let box_ = ink_box_in(&rgb, 794, 1123, 90, 90, 250, 180).expect("A and x^2");
    assert_eq!(box_.0, 96, "body left box={box_:?}");
    assert!(
        (96..=110).contains(&box_.1),
        "inline math should stay near the body origin, box={box_:?}"
    );
    assert!(
        box_.2 > 12,
        "A plus superscript should be wider than A alone, box={box_:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn radical_and_nary_are_drawn() {
    let src = tmp("math-rad-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let rad = insert_math_on_first_para(
        &src,
        "math-rad",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "rad",
                "degHide": true,
                "e": [{ "type": "text", "text": "x" }]
            }]
        }),
    );
    let (_w, _h, rgb) = decode_png(&export(&rad, "page:1").unwrap());
    let math = ink_box_in(&rgb, 794, 1123, 200, 110, 600, 400).expect("radical");
    assert!(math.2 > 8 && math.3 > 8, "radical box={math:?}");

    let nary = insert_math_on_first_para(
        &src,
        "math-nary",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "nary",
                "chr": "∑",
                "sub": [{ "type": "text", "text": "i=1" }],
                "sup": [{ "type": "text", "text": "n" }],
                "e": [{ "type": "text", "text": "i" }]
            }]
        }),
    );
    let (_w, _h, rgb) = decode_png(&export(&nary, "page:1").unwrap());
    let math = ink_box_in(&rgb, 794, 1123, 200, 110, 650, 450).expect("nary");
    assert!(math.2 > 12 && math.3 > 16, "sum box={math:?}");
}

#[cfg(windows)]
#[test]
pub(super) fn display_matrix_is_drawn_below_body() {
    let src = tmp("math-mat-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-mat",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "mat",
                "rows": [
                    { "cells": [[{ "type": "text", "text": "1" }]] },
                    { "cells": [[{ "type": "text", "text": "2" }]] }
                ]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        (98..=110).contains(&a.1),
        "body A top should stay near the first-line origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for this fixture is centered near x=393–399, y=116–142.
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 110, 500, 200).expect("display matrix");
    assert!(
        math.1 > a.1 + a.3,
        "display matrix should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 40,
        "display matrix should be a narrow centered stack, box={math:?}"
    );
    assert!(
        math.3 > 16 && math.3 < 50,
        "two-row matrix should have stacked height close to official, box={math:?}"
    );
    assert!(
        (110..=130).contains(&math.1),
        "matrix top should be close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_accent_is_drawn_below_body() {
    let src = tmp("math-acc-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-acc",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{ "type": "acc", "e": [{ "type": "text", "text": "a" }] }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        (98..=110).contains(&a.1),
        "body A top should stay near the first-line origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for default acc on "a" is (393,117)–(401,128).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 110, 500, 200).expect("display accent");
    assert!(
        math.1 > a.1 + a.3,
        "display accent should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 24,
        "display accent should stay a narrow centered mark, box={math:?}"
    );
    assert!(
        math.3 > 8 && math.3 < 28,
        "accented italic a should be taller than a bare letter, box={math:?}"
    );
    assert!(
        (110..=128).contains(&math.1),
        "accent top should be close to official y=117, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_accent_dot_chr_is_drawn() {
    let src = tmp("math-acc-dot-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-acc-dot",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "acc",
                "chr": "\u{0307}",
                "e": [{ "type": "text", "text": "a" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    let math = ink_box_in(&rgb, 794, 1123, 300, 110, 500, 200).expect("display dot accent");
    assert!(
        math.1 > a.1 + a.3,
        "display dot accent should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 24 && math.3 > 7 && math.3 < 28,
        "explicit combining dot should paint a compact mark above the base, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_bar_is_drawn_below_body() {
    let src = tmp("math-bar-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-bar",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{ "type": "bar", "e": [{ "type": "text", "text": "a" }] }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        (98..=110).contains(&a.1),
        "body A top should stay near the first-line origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for default/bot m:bar on "a" is (392,121)–(402,132).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 110, 500, 200).expect("display underbar");
    assert!(
        math.1 > a.1 + a.3,
        "display bar should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 28,
        "display underbar should stay a narrow centered mark, box={math:?}"
    );
    assert!(
        math.3 > 9 && math.3 < 28,
        "underbar should extend below the bare letter, box={math:?}"
    );
    assert!(
        (110..=130).contains(&math.1),
        "underbar letter top should stay close to official y=121, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_bar_top_is_drawn() {
    let src = tmp("math-bar-top-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-bar-top",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "bar",
                "pos": "top",
                "e": [{ "type": "text", "text": "a" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for pos=top is (392,117)–(402,128).
    let math = ink_box_in(&rgb, 794, 1123, 300, 110, 500, 200).expect("display overbar");
    assert!(
        math.1 > a.1 + a.3,
        "display overbar should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 28 && math.3 > 8 && math.3 < 28,
        "explicit pos=top should paint a compact overbar above the base, box={math:?}"
    );
    assert!(
        (108..=126).contains(&math.1),
        "overbar top should be close to official y=117, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_lim_low_is_drawn() {
    let src = tmp("math-limlow-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-limlow",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "limLow",
                "e": [{ "type": "text", "text": "lim" }],
                "lim": [{ "type": "text", "text": "n" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        (98..=110).contains(&a.1),
        "body A top should stay near the first-line origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for limLow "lim"/"n" is (387,117)–(408,137).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 220).expect("display limLow");
    assert!(
        math.1 > a.1 + a.3,
        "display limLow should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 14 && math.2 < 40,
        "limLow should stay a centered script under the base, box={math:?}"
    );
    assert!(
        math.3 > 14 && math.3 < 40,
        "limLow should be taller than the bare base, box={math:?}"
    );
    assert!(
        (108..=128).contains(&math.1),
        "limLow top should stay close to official y=117, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_lim_upp_is_drawn() {
    let src = tmp("math-limupp-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-limupp",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "limUpp",
                "e": [{ "type": "text", "text": "x" }],
                "lim": [{ "type": "text", "text": "n" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for limUpp "x"/"n" is (393,115)–(401,133).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 220).expect("display limUpp");
    assert!(
        math.1 > a.1 + a.3,
        "display limUpp should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 24 && math.3 > 12 && math.3 < 40,
        "explicit limUpp should paint a compact script over the base, box={math:?}"
    );
    assert!(
        (100..=128).contains(&math.1),
        "limUpp top should stay close to official y=115, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_eq_arr_is_drawn() {
    let src = tmp("math-eqarr-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-eqarr",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "eqArr",
                "rows": [
                    [{ "type": "text", "text": "a" }],
                    [{ "type": "text", "text": "x" }]
                ]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        (98..=110).contains(&a.1),
        "body A top should stay near the first-line origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for eqArr a/x is (393,116)–(401,141).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 230).expect("display eqArr");
    assert!(
        math.1 > a.1 + a.3,
        "display eqArr should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 24,
        "eqArr a/x should stay a narrow stacked column, box={math:?}"
    );
    assert!(
        math.3 > 18 && math.3 < 45,
        "eqArr should be taller than a single letter, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "eqArr top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_eq_arr_wide_is_centered() {
    let src = tmp("math-eqarr-wide-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-eqarr-wide",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "eqArr",
                "rows": [
                    [{ "type": "text", "text": "abc" }],
                    [{ "type": "text", "text": "x" }]
                ]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for eqArr abc/x is (386,115)–(408,145).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 230).expect("display wide eqArr");
    assert!(
        math.1 > a.1 + a.3,
        "display wide eqArr should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 16 && math.2 < 40 && math.3 > 20 && math.3 < 50,
        "wide eqArr should be as wide as the abc row, with x centered under it, box={math:?}"
    );
    assert!(
        (100..=128).contains(&math.1),
        "wide eqArr top should stay close to official y=115, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_s_pre_is_drawn() {
    let src = tmp("math-spre-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-spre",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "sPre",
                "e": [{ "type": "text", "text": "x" }],
                "sub": [{ "type": "text", "text": "n" }],
                "sup": [{ "type": "text", "text": "2" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        (98..=110).contains(&a.1),
        "body A top should stay near the first-line origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for sPre n/2 to the left of x is (390,116)–(405,131).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display sPre");
    assert!(
        math.1 > a.1 + a.3,
        "display sPre should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 10 && math.2 < 32,
        "sPre should be a compact pre-script cluster left of the base, box={math:?}"
    );
    assert!(
        math.3 > 10 && math.3 < 28,
        "sPre should be taller than a bare letter, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "sPre top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_s_pre_wide_sub_is_right_aligned() {
    let src = tmp("math-spre-wide-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-spre-wide",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "sPre",
                "e": [{ "type": "text", "text": "x" }],
                "sub": [{ "type": "text", "text": "nn" }],
                "sup": [{ "type": "text", "text": "2" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for sPre nn/2 left of x is (386,116)–(408,131).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display wide sPre");
    assert!(
        math.1 > a.1 + a.3,
        "display wide sPre should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 16 && math.2 < 36 && math.3 > 10 && math.3 < 28,
        "wider pre-sub should right-align against the base, box={math:?}"
    );
    assert!(
        (100..=128).contains(&math.1),
        "wide sPre top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_frac_skw_is_drawn() {
    let src = tmp("math-frac-skw-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-frac-skw",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "frac",
                "fracType": "skw",
                "num": [{ "type": "text", "text": "a" }],
                "den": [{ "type": "text", "text": "b" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        (98..=110).contains(&a.1),
        "body A top should stay near the first-line origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for skw a/b is (386,116)–(408,135).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 230).expect("display skw frac");
    assert!(
        math.1 > a.1 + a.3,
        "display skw frac should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 16 && math.2 < 40,
        "skw frac should be a compact diagonal a-slash-b, box={math:?}"
    );
    assert!(
        math.3 > 14 && math.3 < 36,
        "skw frac should be taller than a linear row, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "skw frac top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_frac_nobar_is_drawn() {
    let src = tmp("math-frac-nobar-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-frac-nobar",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "frac",
                "fracType": "noBar",
                "num": [{ "type": "text", "text": "a" }],
                "den": [{ "type": "text", "text": "b" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for noBar a/b is (393,116)–(401,144).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 230).expect("display noBar frac");
    assert!(
        math.1 > a.1 + a.3,
        "display noBar frac should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 < 24 && math.3 > 20 && math.3 < 45,
        "noBar frac should stack a over b without a rule, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "noBar frac top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_frac_lin_is_drawn() {
    let src = tmp("math-frac-lin-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-frac-lin",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "frac",
                "fracType": "lin",
                "num": [{ "type": "text", "text": "a" }],
                "den": [{ "type": "text", "text": "b" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for lin a/b is (385,116)–(409,130).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display lin frac");
    assert!(
        math.1 > a.1 + a.3,
        "display lin frac should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 16 && math.2 < 40 && math.3 > 8 && math.3 < 28,
        "lin frac should be a compact a-slash-b on one baseline, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "lin frac top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_phant_is_drawn() {
    let src = tmp("math-phant-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-phant",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "phant",
                "e": [{ "type": "text", "text": "a" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for default phant a is (393,121)–(401,128).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display phant");
    assert!(
        math.1 > a.1 + a.3,
        "display phant should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 4 && math.2 < 20 && math.3 > 4 && math.3 < 20,
        "default phant should paint like a single math italic a, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "phant top should stay close to official y=121, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_phant_hide_reserves_space() {
    let src = tmp("math-phant-hide-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let hidden = insert_math_on_first_para(
        &src,
        "math-phant-hide",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "phant",
                "show": false,
                "e": [{ "type": "text", "text": "a" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&hidden, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    assert!(
        ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).is_none(),
        "show=false phant should reserve typo space but paint no math ink"
    );
    let gap = insert_math_on_first_para(
        &src,
        "math-phant-gap",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [
                { "type": "text", "text": "x" },
                {
                    "type": "phant",
                    "show": false,
                    "e": [{ "type": "text", "text": "a" }]
                },
                { "type": "text", "text": "y" }
            ]
        }),
    );
    let (_, _, rgb) = decode_png(&export(&gap, "page:1").unwrap());
    // Official 96dpi ink for x + hidden a + y is (384,121)–(409,132).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display phant gap");
    assert!(
        (350..=430).contains(&math.0) && math.2 > 16 && math.2 < 40,
        "hidden phant should keep typo width between x and y, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_border_box_is_drawn() {
    let src = tmp("math-borderbox-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-borderbox",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "borderBox",
                "e": [{ "type": "text", "text": "a" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for borderBox a is (389,117)–(405,132).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 230).expect("display borderBox");
    assert!(
        math.1 > a.1 + a.3,
        "display borderBox should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=430).contains(&math.0) && math.2 > 10 && math.2 < 30 && math.3 > 10 && math.3 < 28,
        "borderBox should frame a compact math italic a, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "borderBox top should stay close to official y=117, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_border_box_wide_is_drawn() {
    let src = tmp("math-borderbox-wide-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-borderbox-wide",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "borderBox",
                "e": [{ "type": "text", "text": "abc" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for borderBox abc is (381,116)–(413,134).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 230).expect("display wide borderBox");
    assert!(
        math.1 > a.1 + a.3,
        "wide borderBox should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=430).contains(&math.0) && math.2 > 22 && math.2 < 50 && math.3 > 12 && math.3 < 32,
        "wide borderBox should be wider than a single-letter box, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "wide borderBox top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_delim_brackets_are_drawn() {
    let src = tmp("math-delim-brack-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-delim-brack",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "delim",
                "begChr": "[",
                "endChr": "]",
                "args": [[{ "type": "text", "text": "a" }]]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert_eq!(a.0, 96, "body origin box={a:?}");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for [a] is (389,116)–(405,131).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display bracket delim");
    assert!(
        math.1 > a.1 + a.3,
        "display bracket delim should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=430).contains(&math.0) && math.2 > 10 && math.2 < 30 && math.3 > 8 && math.3 < 28,
        "bracket delim should be a compact [a], box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "bracket delim top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_delim_default_two_args_use_bar_sep() {
    let src = tmp("math-delim-default-ab-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-delim-default-ab",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "delim",
                "args": [
                    [{ "type": "text", "text": "a" }],
                    [{ "type": "text", "text": "b" }]
                ]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    let math =
        ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display default two-arg delim");
    assert!(
        math.1 > a.1 + a.3,
        "default two-arg delim should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=430).contains(&math.0) && math.2 > 18 && math.2 < 45 && math.3 > 8 && math.3 < 28,
        "omitted sepChr should paint (a|b), box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "default two-arg delim top should stay close to official y=116, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_math_box_is_drawn() {
    let src = tmp("math-box-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-box",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "box",
                "e": [{ "type": "text", "text": "a" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for default box a is (393,121)–(401,128), same as plain a.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display math box");
    assert!(
        math.1 > a.1 + a.3,
        "display math box should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 4 && math.2 < 20 && math.3 > 4 && math.3 < 20,
        "default box should paint like a single math italic a, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "math box top should stay close to official y=121, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_group_chr_is_drawn() {
    let src = tmp("math-groupchr-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-groupchr",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "groupChr",
                "e": [{ "type": "text", "text": "abc" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for default/bot groupChr abc is (386,117)–(408,136).
    // Do not require glyph-level pixel match; position and size should be close.
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display groupChr abc");
    assert!(
        math.1 > a.1 + a.3,
        "display groupChr should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 14 && math.2 < 36 && math.3 > 12 && math.3 < 32,
        "default groupChr abc should be a compact underbrace, box={math:?}"
    );
    assert!(
        (105..=128).contains(&math.1),
        "groupChr top should stay close to official y=117, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_group_chr_single_is_drawn() {
    let src = tmp("math-groupchr-a-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-groupchr-a",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "groupChr",
                "e": [{ "type": "text", "text": "a" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for default groupChr a is (392,121)–(402,136).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display groupChr a");
    assert!(
        math.1 > a.1 + a.3,
        "display groupChr a should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (360..=420).contains(&math.0) && math.2 > 6 && math.2 < 22 && math.3 > 8 && math.3 < 26,
        "default groupChr a should stay close to a single letter plus underbrace, box={math:?}"
    );
    assert!(
        (108..=128).contains(&math.1),
        "groupChr a top should stay close to official y=121, box={math:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn display_group_chr_top_is_drawn() {
    let src = tmp("math-groupchr-top-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_math_on_first_para(
        &src,
        "math-groupchr-top",
        json!({
            "op": "insertMath",
            "kind": "display",
            "expr": [{
                "type": "groupChr",
                "pos": "top",
                "e": [{ "type": "text", "text": "abc" }]
            }]
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 140, 130).expect("body A");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    // Official 96dpi ink for pos=top groupChr abc is (388,115)–(406,137).
    let math = ink_box_in(&rgb, 794, 1123, 300, 100, 500, 200).expect("display groupChr top");
    assert!(
        math.1 > a.1 + a.3,
        "display groupChr top should sit below body A, body={a:?} math={math:?}"
    );
    assert!(
        (350..=420).contains(&math.0) && math.2 > 10 && math.2 < 36 && math.3 > 12 && math.3 < 36,
        "pos=top groupChr should paint script-size abc under a base-size overbrace, box={math:?}"
    );
    assert!(
        (100..=128).contains(&math.1),
        "groupChr top should stay close to official y=115, box={math:?}"
    );
}

pub(super) fn insert_ruby_on_para(
    src: &std::path::Path,
    tag: &str,
    id: &str,
    op: serde_json::Value,
) -> PathBuf {
    let out = src.with_file_name(format!("{tag}.docx"));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let mut obj = op;
    obj["id"] = json!(id);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [obj]
    }));
    out
}

#[cfg(windows)]
#[test]
pub(super) fn body_ruby_is_drawn_with_base() {
    let src = tmp("ruby-body-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let doc = insert_ruby_on_para(
        &src,
        "ruby-body",
        &id,
        json!({
            "op": "insertRuby",
            "base": "汉",
            "rt": "hàn"
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let box_ = ink_box_in(&rgb, 794, 1123, 90, 80, 250, 200).expect("A plus ruby");
    assert_eq!(box_.0, 96, "body left box={box_:?}");
    assert!(
        (80..=110).contains(&box_.1),
        "ruby line should stay near the body origin, box={box_:?}"
    );
    assert!(
        box_.2 > 16 && box_.3 > 12,
        "A plus han should be wider and taller than A alone, box={box_:?}"
    );
    assert!(
        a_has_black(&rgb, 794, box_),
        "body + ruby should stay black, box={box_:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_ruby_is_drawn() {
    let src = tmp("ruby-tbl-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{"text": ""}],
            "tables": [{ "cells": [["A", ""], ["", ""]] }]
        }
    }));
    let id = first_table_cell_para_id(&src, false);
    let doc = insert_ruby_on_para(
        &src,
        "ruby-tbl",
        &id,
        json!({
            "op": "insertRuby",
            "base": "汉",
            "rt": "hàn"
        }),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let box_ = ink_box_in(&rgb, 794, 1123, 90, 90, 400, 280).expect("cell ruby");
    assert!(
        box_.2 > 12 && box_.3 > 10,
        "table-cell ruby should paint base and phonetic, box={box_:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn ruby_larger_hps_raises_the_phonetic() {
    let src = tmp("ruby-hps-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let small = insert_ruby_on_para(
        &src,
        "ruby-hps-small",
        &id,
        json!({
            "op": "insertRuby",
            "base": "汉",
            "rt": "hàn",
            "hps": 10,
            "hpsRaise": 10,
            "hpsBaseText": 24
        }),
    );
    let large = insert_ruby_on_para(
        &src,
        "ruby-hps-large",
        &id,
        json!({
            "op": "insertRuby",
            "base": "汉",
            "rt": "hàn",
            "hps": 20,
            "hpsRaise": 20,
            "hpsBaseText": 24
        }),
    );
    let (_w, _h, rgb_s) = decode_png(&export(&small, "page:1").unwrap());
    let (_w, _h, rgb_l) = decode_png(&export(&large, "page:1").unwrap());
    let s = ink_box_in(&rgb_s, 794, 1123, 90, 70, 280, 220).expect("small ruby");
    let l = ink_box_in(&rgb_l, 794, 1123, 90, 70, 280, 220).expect("large ruby");
    assert!(
        l.3 > s.3,
        "larger hps/hpsRaise should produce a taller ink box, small={s:?} large={l:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn ruby_right_vertical_is_drawn() {
    let src = tmp("ruby-rv-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let above = insert_ruby_on_para(
        &src,
        "ruby-rightVertical-above",
        &id,
        json!({
            "op": "insertRuby",
            "base": "汉",
            "rt": "hàn"
        }),
    );
    let doc = insert_ruby_on_para(
        &src,
        "ruby-rightVertical",
        &id,
        json!({
            "op": "insertRuby",
            "base": "汉",
            "rt": "hàn",
            "align": "rightVertical"
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let box_ = ink_box_in(&rgb, 794, 1123, 90, 80, 280, 200).expect("A plus rightVertical ruby");
    assert_eq!(box_.0, 96, "body left box={box_:?}");
    assert!(
        (80..=110).contains(&box_.1),
        "rightVertical ruby should stay near the body origin, box={box_:?}"
    );
    assert!(
        box_.2 > 20 && box_.3 > 10,
        "A plus a side ruby column should be wider than A alone, box={box_:?}"
    );
    let (_w, _h, rgb_above) = decode_png(&export(&above, "page:1").unwrap());
    let above_box = ink_box_in(&rgb_above, 794, 1123, 90, 80, 280, 200).expect("above ruby");
    assert!(
        box_.2 > above_box.2,
        "rightVertical should extend to the right of the base, rv={box_:?} above={above_box:?}"
    );
}

pub(super) fn insert_comment_on(
    src: &std::path::Path,
    tag: &str,
    start: &str,
    end: &str,
    text: &str,
    author: &str,
) -> PathBuf {
    let out = src.with_file_name(format!("{tag}.docx"));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [{
            "op": "insertComment",
            "start": start,
            "end": end,
            "text": text,
            "author": author
        }]
    }));
    out
}

#[cfg(windows)]
#[test]
pub(super) fn body_comment_is_drawn() {
    let src = tmp("cmt-body-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let doc = insert_comment_on(&src, "cmt-body", &id, &id, "批注甲", "Alice");
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 130, 130).expect("body A");
    assert_eq!(a.0, 96, "body left box={a:?}");
    assert!(
        (96..=110).contains(&a.1),
        "body A should stay near the origin, box={a:?}"
    );
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    let balloon = ink_box_in(&rgb, 794, 1123, 680, 80, 794, 400).expect("margin balloon");
    assert!(
        balloon.2 > 20 && balloon.3 > 16,
        "comment balloon should appear in the right margin, box={balloon:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_comment_is_drawn() {
    let src = tmp("cmt-tbl-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{"text": ""}],
            "tables": [{ "cells": [["A", ""], ["", ""]] }]
        }
    }));
    let id = first_table_cell_para_id(&src, false);
    let doc = insert_comment_on(&src, "cmt-tbl", &id, &id, "单元格批注", "Alice");
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let balloon = ink_box_in(&rgb, 794, 1123, 680, 80, 794, 450).expect("cell comment balloon");
    assert!(
        balloon.2 > 16 && balloon.3 > 12,
        "table-cell comment balloon box={balloon:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn ink_comment_is_not_implemented() {
    let src = tmp("cmt-ink-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let doc = insert_comment_on(&src, "cmt-ink-base", &id, &id, "文本", "Ink");
    let ink = rewrite_comment_body_ink(&doc);
    let err = export(&ink, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

pub(super) fn rewrite_comment_body_ink(src: &std::path::Path) -> PathBuf {
    use std::io::{Cursor, Read, Write};
    let out = src.with_file_name(format!(
        "{}-ink.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zout = zip::ZipWriter::new(&mut buf);
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name == "word/comments.xml" {
                let mut xml = String::from_utf8(data).unwrap();
                if let Some(at) = xml.find("</w:p>") {
                    xml.insert_str(
                        at,
                        "<inkml:ink xmlns:inkml=\"http://www.w3.org/2003/InkML\"/>",
                    );
                } else {
                    panic!("no comment para");
                }
                if !xml.contains("xmlns:inkml") {
                    xml = xml.replacen(
                        "<w:comments ",
                        "<w:comments xmlns:inkml=\"http://www.w3.org/2003/InkML\" ",
                        1,
                    );
                }
                data = xml.into_bytes();
            }
            let opts = zip::write::SimpleFileOptions::default();
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(&out, buf.into_inner()).unwrap();
    out
}

pub(super) fn insert_content_control(
    src: &std::path::Path,
    stem: &str,
    id: &str,
    extra: serde_json::Value,
) -> PathBuf {
    let out = tmp(stem);
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let mut op = json!({
        "op": "insertContentControl",
        "id": id,
    });
    if let Some(map) = extra.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [op]
    }));
    out
}

#[cfg(windows)]
#[test]
pub(super) fn body_plain_text_control_is_drawn() {
    let src = tmp("sdt-body-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let doc = insert_content_control(
        &src,
        "sdt-body",
        &id,
        json!({ "kind": "plainText", "text": "已填" }),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let a = ink_box_in(&rgb, 794, 1123, 90, 90, 130, 130).expect("body A");
    assert_eq!(a.0, 96, "body A left");
    assert!(
        (80..=110).contains(&a.1),
        "body A top should stay near 101, got {}",
        a.1
    );
    let ctrl = ink_box_in(&rgb, 794, 1123, 110, 80, 400, 200).expect("plain text control");
    assert!(
        ctrl.2 > 20 && ctrl.3 > 10,
        "plain-text control box={ctrl:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn body_checkbox_control_is_drawn() {
    let src = tmp("sdt-check-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let doc = insert_content_control(
        &src,
        "sdt-check",
        &id,
        json!({ "kind": "checkbox", "checked": true }),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let a = ink_box_in(&rgb, 794, 1123, 90, 90, 130, 130).expect("body A");
    assert_eq!(a.0, 96, "body A left");
    let ctrl = ink_box_in(&rgb, 794, 1123, 110, 80, 280, 200).expect("checkbox control");
    // Official ExportAsFixedFormat: checkbox is the MS Gothic mark only (no SDT chrome).
    assert!(ctrl.2 >= 6 && ctrl.3 >= 8, "checkbox mark box={ctrl:?}");
}

#[cfg(windows)]
#[test]
pub(super) fn dropdown_control_shows_display_value() {
    let src = tmp("sdt-drop-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let doc = insert_content_control(
        &src,
        "sdt-drop",
        &id,
        json!({
            "kind": "dropDown",
            "text": "选项一",
            "items": ["选项一", "选项二"]
        }),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let ctrl = ink_box_in(&rgb, 794, 1123, 110, 80, 450, 220).expect("dropdown control");
    assert!(ctrl.2 > 24 && ctrl.3 > 10, "dropdown display box={ctrl:?}");
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_control_is_drawn() {
    let src = tmp("sdt-tbl-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{"text": ""}],
            "tables": [{ "cells": [["A", ""], ["", ""]] }]
        }
    }));
    let id = first_table_cell_para_id(&src, false);
    let doc = insert_content_control(
        &src,
        "sdt-tbl",
        &id,
        json!({ "kind": "plainText", "text": "单元格" }),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let ink = ink_box_in(&rgb, 794, 1123, 90, 90, 400, 400).expect("table cell control");
    assert!(ink.2 > 16 && ink.3 > 10, "table-cell control box={ink:?}");
}

#[cfg(windows)]
#[test]
pub(super) fn picture_content_control_paints_inline_png_after_body() {
    // Official extent is 609600×304800 EMU = 64×32 px at 96 dpi. Official PDF raster
    // showed a 65×32 solid-red box; do not invent a 65 px width or a control frame.
    let src = tmp("sdt-pic-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let id = first_para_id(&src);
    let doc = insert_content_control(
        &src,
        "sdt-pic",
        &id,
        json!({
            "kind": "picture",
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy()
        }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 96, "box=({x},{y},{w},{h})");
    assert!(
        (32..=33).contains(&h),
        "image is 32 px tall; body A may add 1 px of ink, box=({x},{y},{w},{h})"
    );
    assert!(
        x <= 97,
        "body A should stay at the left, box=({x},{y},{w},{h})"
    );
    assert!(
        (70..=90).contains(&w),
        "expected A plus a 64 px image, not a control frame, box=({x},{y},{w},{h})"
    );
    // First red column after A; image is exactly 64×32 of FIXTURE_RED.
    let mut left = None;
    for col in x..(x + w) {
        if pixel(&rgb, 794, col, 96) == [220, 20, 60] {
            left = Some(col);
            break;
        }
    }
    let left = left.expect("red image should start on the same line as A");
    assert!(
        left > x,
        "image should sit after body A, left={left}, box=({x},{y},{w},{h})"
    );
    assert_eq!(pixel(&rgb, 794, left, 96), [220, 20, 60]);
    assert_eq!(pixel(&rgb, 794, left + 63, 96), [220, 20, 60]);
    assert_eq!(pixel(&rgb, 794, left, 127), [220, 20, 60]);
    assert_eq!(pixel(&rgb, 794, left + 63, 127), [220, 20, 60]);
    assert_ne!(
        pixel(&rgb, 794, left + 64, 96),
        [220, 20, 60],
        "do not invent a 65 px image width, left={left}"
    );
}

pub(super) fn two_section_doc(tag: &str, first: &str, second: &str) -> PathBuf {
    two_section_doc_typed(tag, first, second, "nextPage")
}

pub(super) fn two_section_doc_typed(tag: &str, first: &str, second: &str, typ: &str) -> PathBuf {
    let src_tag = format!("{tag}-src");
    let src = tmp(&src_tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": first}, {"text": second}] }
    }));
    let id = first_para_id(&src);
    apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": id, "type": typ }]),
    )
}

pub(super) fn rewrite_first_sect_page_start(src: &std::path::Path, start: i64) -> PathBuf {
    use std::io::{Cursor, Read, Write};
    let out = src.with_file_name(format!(
        "{}-pgstart1.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zout = zip::ZipWriter::new(&mut buf);
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name == "word/document.xml" {
                let mut xml = String::from_utf8(data).unwrap();
                let needle = "</w:sectPr>";
                if let Some(at) = xml.find(needle) {
                    let insert = format!("<w:pgNumType w:start=\"{start}\"/>");
                    xml.insert_str(at, &insert);
                } else {
                    panic!("no first sectPr");
                }
                data = xml.into_bytes();
            }
            let opts = zip::write::SimpleFileOptions::default();
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(&out, buf.into_inner()).unwrap();
    out
}

pub(super) fn rewrite_last_sect_page_start(src: &std::path::Path, start: i64) -> PathBuf {
    use std::io::{Cursor, Read, Write};
    let out = src.with_file_name(format!(
        "{}-pgstart.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zout = zip::ZipWriter::new(&mut buf);
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name == "word/document.xml" {
                let mut xml = String::from_utf8(data).unwrap();
                let needle = "</w:sectPr>";
                if let Some(at) = xml.rfind(needle) {
                    let insert = format!("<w:pgNumType w:start=\"{start}\"/>");
                    xml.insert_str(at, &insert);
                } else {
                    panic!("no body sectPr");
                }
                data = xml.into_bytes();
            }
            let opts = zip::write::SimpleFileOptions::default();
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(&out, buf.into_inner()).unwrap();
    out
}

#[cfg(windows)]
#[test]
pub(super) fn two_next_page_sections_export_each_page() {
    let doc = two_section_doc("sect-two", "A", "B");
    let (w1, h1, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_eq!((w1, h1), (794, 1123));
    assert_eq!((w2, h2), (794, 1123));
    let a = ink_box(&rgb1, w1, h1);
    assert_eq!(a.0, 96, "page 1 A left");
    assert!((80..=110).contains(&a.1), "page 1 A top {}", a.1);
    let b = ink_box(&rgb2, w2, h2);
    assert!(
        (96..=97).contains(&b.0),
        "page 2 B left should stay near 96, got {}",
        b.0
    );
    assert!((80..=110).contains(&b.1), "page 2 B top {}", b.1);
    assert_ne!(rgb1, rgb2, "the two section pages should differ");
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn second_section_has_own_page_size_and_margin() {
    let base = two_section_doc("sect-size", "A", "B");
    let doc = apply_ops(
        &base,
        json!([
            {
                "op": "setPageSize",
                "id": "section:2",
                "pageWidth": 16838,
                "pageHeight": 11906,
                "orient": "landscape"
            },
            { "op": "setPageMargin", "id": "section:2", "left": 2880 }
        ]),
    );
    let (w1, h1, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_eq!((w1, h1), (794, 1123));
    assert_eq!((w2, h2), (1123, 794));
    let a = ink_box(&rgb1, w1, h1);
    assert_eq!(a.0, 96, "section 1 keeps default left margin");
    let b = ink_box(&rgb2, w2, h2);
    assert!(
        (190..=194).contains(&b.0),
        "section 2 left 2880 twip should be near 192 px, got {}",
        b.0
    );
}

#[cfg(windows)]
#[test]
pub(super) fn second_section_does_not_reuse_previous_header() {
    let src = tmp("sect-hf-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{"text": "A"}, {"text": "B"}],
            "headers": [{ "type": "default", "paragraphs": [{ "text": "H1" }] }]
        }
    }));
    let id = first_para_id(&src);
    let doc = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": id, "type": "nextPage" }]),
    );
    let (w1, h1, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_eq!((w1, h1), (794, 1123));
    assert_eq!((w2, h2), (794, 1123));
    let p1 = ink_box(&rgb1, w1, h1);
    assert_eq!(p1.1, 52, "section 1 keeps its default header, box={p1:?}");
    let b = ink_box_in(&rgb2, w2, h2, 80, 80, 160, 160).expect("section 2 body");
    assert!(
        (80..=110).contains(&b.1),
        "section 2 body top {}, not a copied header at 52",
        b.1
    );
    assert!(
        ink_box_in(&rgb2, w2, h2, 80, 40, 200, 70).is_none(),
        "section 2 must not reuse section 1 header (no fallback when refs are stripped)"
    );
    assert_ne!(rgb1, rgb2);
}

#[cfg(windows)]
#[test]
pub(super) fn second_section_page_start_restarts() {
    let src = tmp("sect-start-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": ""}, {"text": ""}] }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 4);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": first, "type": "nextPage" }]),
    );
    let with_field = insert_body_field(&split, &last, " PAGE ", Some("0"));
    let doc = rewrite_last_sect_page_start(&with_field, 5);
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let ink = ink_box(&rgb2, w2, h2);
    assert!(ink.2 >= 5 && ink.3 >= 7, "PAGE start=5 ink={ink:?}");
}

#[cfg(windows)]
#[test]
pub(super) fn continuous_section_exports_each_page() {
    // Official ExportAsFixedFormat starts a new page at a continuous break
    // (A on page 1, B on page 2). Do not invent same-page mid-flow packing.
    let src = tmp("sect-cont-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "B"}] }
    }));
    let id = first_para_id(&src);
    let doc = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": id, "type": "continuous" }]),
    );
    let (w1, h1, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_eq!((w1, h1), (794, 1123));
    assert_eq!((w2, h2), (794, 1123));
    let a = ink_box(&rgb1, w1, h1);
    assert_eq!(a.0, 96, "page 1 A left");
    assert!((80..=110).contains(&a.1), "page 1 A top {}", a.1);
    let b = ink_box(&rgb2, w2, h2);
    assert!(
        (96..=97).contains(&b.0),
        "page 2 B left should stay near 96, got {}",
        b.0
    );
    assert!((80..=110).contains(&b.1), "page 2 B top {}", b.1);
    assert_ne!(rgb1, rgb2, "the two section pages should differ");
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn continuous_section_second_keeps_own_margin() {
    // Official page 2 of a continuous break uses section 2's left margin
    // (2880 twip near 192 px). Do not invent mid-page margin packing.
    let src = tmp("sect-cont-margin-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "B"}] }
    }));
    let id = first_para_id(&src);
    let base = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": id, "type": "continuous" }]),
    );
    let doc = apply_ops(
        &base,
        json!([{ "op": "setPageMargin", "id": "section:2", "left": 2880 }]),
    );
    let (w1, h1, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_eq!((w1, h1), (794, 1123));
    assert_eq!((w2, h2), (794, 1123));
    let a = ink_box(&rgb1, w1, h1);
    assert_eq!(a.0, 96, "section 1 keeps default left margin");
    let b = ink_box(&rgb2, w2, h2);
    assert!(
        (190..=194).contains(&b.0),
        "section 2 left 2880 twip should be near 192 px, got {}",
        b.0
    );
}

#[cfg(windows)]
#[test]
pub(super) fn even_odd_nextcolumn_sections_export_like_next_page() {
    // Official Export starts evenPage, oddPage, and nextColumn on a new
    // page, typo-identical to nextPage. No blank filler page is emitted.
    let next = two_section_doc("sect-next-ab", "A", "B");
    let (_, _, next1) = decode_png(&export(&next, "page:1").unwrap());
    let (_, _, next2) = decode_png(&export(&next, "page:2").unwrap());
    for typ in ["evenPage", "oddPage", "nextColumn"] {
        let doc = two_section_doc_typed(&format!("sect-{typ}-ab"), "A", "B", typ);
        let (w1, h1, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
        let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
        assert_eq!((w1, h1), (794, 1123), "{typ}");
        assert_eq!((w2, h2), (794, 1123), "{typ}");
        assert_eq!(
            ink_box(&rgb1, w1, h1),
            ink_box(&next1, 794, 1123),
            "{typ} page 1 typo"
        );
        assert_eq!(
            ink_box(&rgb2, w2, h2),
            ink_box(&next2, 794, 1123),
            "{typ} page 2 typo"
        );
        let err = export(&doc, "page:3").unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::IdNotFound,
            "{typ} must not invent a blank page"
        );
    }
}
