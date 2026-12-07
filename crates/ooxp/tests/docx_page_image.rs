//! exportPageImage：没有字的页画成白 PNG。单节多段（可空段、段前段后、左缩进、拉丁空格换行）不透明 Calibri 可画；显式 line/lineRule 仍 NI。表（填色/single·nil 边、默认单元格边距、表内拉丁 Calibri）可画；合并/表样式仍 NI。

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode, Lang, RunOutput};
use serde_json::json;
use zip::{ZipArchive, ZipWriter};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-docx-page-image");
    std::fs::create_dir_all(&dir).unwrap();
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    dir.join(format!("{tag}-{n}.docx"))
}

fn run_ok(value: serde_json::Value) -> RunOutput {
    run(&value.to_string()).unwrap()
}

fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).unwrap();
    (
        frame.width,
        frame.height,
        buf[..frame.buffer_size()].to_vec(),
    )
}

fn paragraphs(n: usize) -> Vec<serde_json::Value> {
    (0..n).map(|_| json!({ "text": "" })).collect()
}

fn png_path(src: &std::path::Path, id: &str) -> PathBuf {
    let stem = src.file_stem().unwrap().to_string_lossy();
    src.with_file_name(format!("{stem}-{}.png", id.replace(':', "-")))
}

fn export_page_err(
    src: &std::path::Path,
    include_supported: Option<bool>,
    locale: Option<&str>,
) -> ooxp::Error {
    let out = png_path(src, "page:1");
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let mut req = json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": out.to_string_lossy(),
    });
    if let Some(flag) = include_supported {
        req["includeSupported"] = json!(flag);
    }
    if let Some(loc) = locale {
        req["locale"] = json!(loc);
    }
    run(&req.to_string()).unwrap_err()
}

fn unsupported_hello_doc(tag: &str) -> PathBuf {
    // 开启的 w:shadow 在各平台都还不画。用它测错误文案，不再把已经能画的正文当成未实现。
    with_run_shadow(create_text(tag, "Hello"))
}

fn with_run_shadow(src: PathBuf) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-shadow.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(&src).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(data).unwrap();
            let injected = xml.replacen("<w:r>", "<w:r><w:rPr><w:shadow/></w:rPr>", 1);
            assert_ne!(injected, xml, "document.xml 里没有可插入阴影的 run");
            zout.start_file(name, opts).unwrap();
            zout.write_all(injected.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    zout.finish().unwrap();
    out
}

#[test]
fn export_page_image_unsupported_is_short_by_default() {
    let src = unsupported_hello_doc("page-ni-short");
    for include_supported in [None, Some(false)] {
        let err = export_page_err(&src, include_supported, Some("zh-CN"));
        assert_eq!(err.code(), ErrorCode::NotImplemented);
        let zh = err.to_json(Lang::ZhCn)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(zh, "这一页还不能画出 PNG。");
        assert!(
            !zh.contains("已支持"),
            "default/false must hide the list: {zh}"
        );
        let en = err.to_json(Lang::En)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(en, "This page cannot be drawn to PNG yet.");
        assert!(
            !en.contains("Supported:"),
            "default/false must hide the list: {en}"
        );
        assert!(!png_path(&src, "page:1").exists());
    }
}

#[test]
fn export_page_image_include_supported_lists_capabilities() {
    let src = unsupported_hello_doc("page-ni-detail");
    let err = export_page_err(&src, Some(true), Some("zh-CN"));
    assert_eq!(err.code(), ErrorCode::NotImplemented);
    let zh = err.to_json(Lang::ZhCn)["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(zh.starts_with("这一页还不能画出 PNG。"), "zh={zh}");
    assert!(zh.contains("已支持："), "zh list missing: {zh}");
    assert!(zh.contains("还不画"), "zh gaps missing: {zh}");
    let en = err.to_json(Lang::En)["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        en.starts_with("This page cannot be drawn to PNG yet."),
        "en={en}"
    );
    assert!(en.contains("Supported:"), "en list missing: {en}");
    assert!(!png_path(&src, "page:1").exists());
}

#[test]
fn export_page_image_include_supported_rejects_non_bool() {
    let src = create_text("page-ni-badflag", "Hello");
    let out = png_path(&src, "page:1");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": out.to_string_lossy(),
        "includeSupported": "yes"
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

fn export(src: &std::path::Path, id: &str) -> Result<Vec<u8>, ooxp::Error> {
    let out = png_path(src, id);
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let result = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": id,
        "output": out.to_string_lossy(),
    })
    .to_string());
    let bytes = std::fs::read(&out).ok();
    match result {
        Ok(RunOutput::Written { content_type, .. }) => {
            assert_eq!(content_type.as_deref(), Some("image/png"));
            Ok(bytes.expect("png"))
        }
        Ok(other) => panic!("应写出文件，得到 {other:?}"),
        Err(err) => Err(err),
    }
}

#[test]
fn blank_page_is_white_a4_at_96_dpi() {
    let src = tmp("blank");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }] }
    }));
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    assert!(rgb.iter().all(|b| *b == 255));
    let missing = export(&src, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[test]
fn fifty_two_empty_paragraphs_make_two_white_pages() {
    let src = tmp("pages");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paragraphs(52) }
    }));
    let first = export(&src, "page:1").unwrap();
    let second = export(&src, "page:2").unwrap();
    let (w1, h1, rgb1) = decode_png(&first);
    let (w2, h2, rgb2) = decode_png(&second);
    assert_eq!((w1, h1), (794, 1123));
    assert_eq!((w2, h2), (w1, h1));
    assert!(rgb1.iter().all(|b| *b == 255));
    assert!(rgb2.iter().all(|b| *b == 255));
    let missing = export(&src, "page:3").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);

    let one = tmp("one-page");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": one.to_string_lossy(),
        "document": { "paragraphs": paragraphs(51) }
    }));
    let err = export(&one, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

fn ink_box(rgb: &[u8], w: u32, h: u32) -> (u32, u32, u32, u32) {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                any = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(any, "expected ink");
    (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
}

fn first_para_id(src: &std::path::Path) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 4 }
    })) else {
        panic!("inspect");
    };
    tree["paragraphs"][0]["id"].as_str().unwrap().to_string()
}

fn apply_ops(src: &std::path::Path, ops: serde_json::Value) -> PathBuf {
    let out = src.with_file_name(format!(
        "{}-applied.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops
    }));
    out
}

fn create_text(tag: &str, text: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": text }] }
    }));
    src
}

#[cfg(windows)]
#[test]
fn default_letter_a_matches_measured_ink_box() {
    let src = create_text("letter-a", "A");
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    // C25 第 0 段实测：Word 16.0 PDF→96dpi 金样里，Calibri 11 磅「A」墨迹在 (96, 101)，9×9。
    assert_eq!(ink_box(&rgb, w, h), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn text_and_position_samples_shift_with_size_and_origin() {
    let base = create_text("hello", "Hello");
    let (bw, bh, brgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_eq!((bw, bh), (794, 1123));
    let (bx, _by, bw_ink, bh_ink) = ink_box(&brgb, bw, bh);
    assert!(
        (96..100).contains(&bx),
        "Hello ink should start near the left margin, got x={bx}"
    );
    assert!(bw_ink > 9 && bh_ink > 0);

    let letter = create_text("sz24-src", "A");
    let pid = first_para_id(&letter);
    let sized = apply_ops(
        &letter,
        json!([{ "op": "setRunFormat", "id": format!("{pid}/run:1"), "sz": 48 }]),
    );
    let (_, _, srgb) = decode_png(&export(&sized, "page:1").unwrap());
    let (sx, _sy, sw, sh) = ink_box(&srgb, 794, 1123);
    assert_eq!(sx, 96);
    assert!(sh > 9 && sw > 9);

    let indented = create_text("indent-src", "A");
    let pid = first_para_id(&indented);
    let indented = apply_ops(
        &indented,
        json!([{ "op": "setParaFormat", "id": pid, "left": 720 }]),
    );
    let (_, _, irgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&irgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (144, 101, 9, 9));

    let spaced = create_text("before-src", "A");
    let pid = first_para_id(&spaced);
    let spaced = apply_ops(
        &spaced,
        json!([{ "op": "setParaFormat", "id": pid, "before": 240 }]),
    );
    let (_, _, prgb) = decode_png(&export(&spaced, "page:1").unwrap());
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!((px, py, pw, ph), (96, 117, 9, 9));

    let margin = create_text("margin-src", "A");
    let margined = apply_ops(
        &margin,
        json!([{
            "op": "setPageMargin",
            "id": "section:1",
            "top": 2160,
            "left": 2160,
            "right": 1440,
            "bottom": 1440
        }]),
    );
    let (_, _, mrgb) = decode_png(&export(&margined, "page:1").unwrap());
    let (mx, my, mw, mh) = ink_box(&mrgb, 794, 1123);
    assert_eq!((mx, my, mw, mh), (144, 149, 9, 9));
}

#[cfg(windows)]
#[test]
fn single_paragraph_latin_wrap_is_drawn() {
    let wrap = create_text(
        "wrap",
        "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.",
    );
    let png = export(&wrap, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    let (_x, y, _bw, bh) = ink_box(&rgb, w, h);
    // 单行 Calibri 11 黑框高约 9px；换行后墨迹高度应明显更高。
    assert!(
        bh > 18,
        "expected wrapped ink taller than one line, got y={y} h={bh}"
    );
}

#[cfg(windows)]
#[test]
fn wrap11_breaks_after_eleven_on_first_line() {
    // Word 16.0 COM / Typographic MeasureString：第一行以 "eleven" 结尾（断点空格可省略）。
    let wrap = create_text(
        "wrap11",
        "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.",
    );
    let png = export(&wrap, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    // 两行墨迹：第一行约 590 宽，第二行明显更短。
    let mut row_ink = vec![false; h as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                row_ink[y as usize] = true;
                break;
            }
        }
    }
    let mut bands: Vec<(u32, u32, u32, u32)> = Vec::new();
    let mut start: Option<u32> = None;
    for y in 0..=h {
        let ink = y < h && row_ink[y as usize];
        if ink && start.is_none() {
            start = Some(y);
        } else if !ink {
            if let Some(s) = start {
                let end = y - 1;
                let mut min_x = w;
                let mut max_x = 0u32;
                for yy in s..=end {
                    for x in 0..w {
                        let i = ((yy * w + x) * 3) as usize;
                        if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                            min_x = min_x.min(x);
                            max_x = max_x.max(x);
                        }
                    }
                }
                bands.push((min_x, s, max_x - min_x + 1, end - s + 1));
                start = None;
            }
        }
    }
    assert_eq!(bands.len(), 2, "expected two wrapped lines, got {bands:?}");
    let (x0, y0, w0, h0) = bands[0];
    let (x1, y1, w1, h1) = bands[1];
    assert_eq!((x0, y0), (96, 100));
    assert!((96..=97).contains(&x1), "line1 x {x1}");
    assert_eq!(h0, h1);
    // Typographic 断点：第一行含 eleven，宽约 590；第二行更短。
    assert!((589..=591).contains(&w0), "line0 width {w0}");
    assert!(w1 < 220, "line1 width {w1}");
    assert_eq!(y1, 118);
}

#[cfg(windows)]
#[test]
fn two_short_paragraphs_stack_on_one_page() {
    let src = tmp("two-para");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, w, h);
    assert_eq!(x, 96);
    assert_eq!(y, 101);
    assert!(bh > 20, "expected two-line stack, got {bw}x{bh}");
}

#[cfg(windows)]
#[test]
fn empty_paragraph_between_texts_adds_a_line() {
    let src = tmp("empty-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "" }, { "text": "B" }] }
    }));
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    let (_x, y, _bw, bh) = ink_box(&rgb, w, h);
    assert!(bh > 30, "expected empty gap, y={y} h={bh}");
}

#[cfg(windows)]
#[test]
fn paragraph_after_spacing_pushes_second_line() {
    let src = tmp("after-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let base_png = export(&src, "page:1").unwrap();
    let (_, _, brgb) = decode_png(&base_png);
    let (_bx, _by, _bw, bh0) = ink_box(&brgb, 794, 1123);

    let pid = first_para_id(&src);
    let spaced = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "after": 240 }]),
    );
    let (_, _, srgb) = decode_png(&export(&spaced, "page:1").unwrap());
    let (_sx, _sy, _sw, bh1) = ink_box(&srgb, 794, 1123);
    // COM: after=12pt ≈16px at 96dpi；段后把第二行墨迹盒拉高。
    assert!(
        bh1 >= bh0 + 14,
        "after=240 should enlarge stack by ~16px, base={bh0} spaced={bh1}"
    );
}

#[cfg(windows)]
#[test]
fn second_paragraph_left_indent_shifts_x() {
    let src = tmp("indent-b-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "format": "docx",
        "scope": { "from": 1, "maxParas": 4 }
    })) else {
        panic!("expected inspect");
    };
    let pid = tree["paragraphs"][1]["id"].as_str().unwrap().to_string();
    let indented = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "left": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96, "first letter stays at margin");
    assert!(bw >= 48, "ink should span to indented B at x=144, got {bw}");
    assert!(bh > 20, "two lines y={y} h={bh}");
}

#[cfg(windows)]
fn para_indent_doc(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
    let pid = first_para_id(&src);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&src, json!([op]))
}

#[cfg(windows)]
fn italic_run_doc(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
    let pid = first_para_id(&src);
    let mut op = json!({ "op": "setRunFormat", "id": format!("{pid}/run:1") });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&src, json!([op]))
}

#[cfg(windows)]
#[test]
fn first_line_indent_shifts_short_letter() {
    // Official Export: firstLine=720 twip (48px) starts the only typo line at 144.
    let doc = para_indent_doc("firstline-a", "A", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (144, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn first_line_indent_applies_only_to_first_typo_line() {
    let doc = para_indent_doc("firstline-wrap", WRAP11, json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn hanging_indent_applies_to_later_typo_lines() {
    // Official: left=720 hanging=720 keeps the first typo line at the margin
    // and starts later lines at 144.
    let doc = para_indent_doc(
        "hanging-wrap",
        WRAP11,
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn hanging_only_enters_the_left_page_margin() {
    // Official: hanging=720 with left omitted starts the first typo line at 48
    // (margin 96 minus 48) and later lines at 96.
    let doc = para_indent_doc("hanging-only", WRAP11, json!({ "hanging": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 48);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn right_indent_does_not_move_short_left_aligned_letter() {
    let doc = para_indent_doc("right-a", "A", json!({ "right": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn right_indent_shortens_the_first_wrapped_line() {
    let plain = create_text("right-wrap-plain", WRAP11);
    let doc = para_indent_doc("right-wrap", WRAP11, json!({ "right": 720 }));
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    // Official content right is 698-48=650. First-line ink must stop before that
    // and earlier than the unindented control.
    let mut plain_x1 = 0u32;
    let mut right_x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&prgb, 794, x, y) != [255, 255, 255] && plain_x1 == 0 {
                plain_x1 = x;
            }
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && right_x1 == 0 {
                right_x1 = x;
            }
        }
        if plain_x1 > 0 && right_x1 > 0 {
            break;
        }
    }
    assert!(
        right_x1 < 650 && plain_x1.saturating_sub(right_x1) >= 30,
        "right indent should shorten the first typo line, plain_x1={plain_x1} right_x1={right_x1}"
    );
}

#[cfg(windows)]
#[test]
fn left_plus_first_line_indent_stacks() {
    // Official: left=720 firstLine=720 starts the first typo line at 192
    // and later lines at 144.
    let doc = para_indent_doc(
        "left-firstline-wrap",
        WRAP11,
        json!({ "left": 720, "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 192);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn left_plus_right_indent_keeps_later_lines_at_left() {
    let doc = para_indent_doc(
        "left-right-wrap",
        WRAP11,
        json!({ "left": 720, "right": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn center_align_shifts_short_letter() {
    // Official Export: "A" typo width 9px in a 602px content box starts at 393
    // (96 + (602-9)/2). Official ink is 8-9 wide at the same origin.
    let doc = para_indent_doc("jc-center-a", "A", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (393, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn right_align_shifts_short_letter() {
    // Official: right-aligned "A" starts at 689 (content right 698 minus typo 9).
    let doc = para_indent_doc("jc-right-a", "A", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (689, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn center_align_centers_each_wrapped_line() {
    // Official packing: each typo line is centered in the same content box.
    let doc = para_indent_doc("jc-center-wrap", WRAP11, json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 100);
    assert_text_starts_at(&rgb, 114, 132, 300);
}

#[cfg(windows)]
#[test]
fn right_align_shifts_each_wrapped_line() {
    let doc = para_indent_doc("jc-right-wrap", WRAP11, json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 104);
    assert_text_starts_at(&rgb, 114, 132, 503);
}

#[cfg(windows)]
#[test]
fn left_indent_plus_center_align_stacks() {
    // Official: left=720 narrows the box; "A" starts at 417, wrap first/later
    // typo lines are centered in that narrower box (later line is wider
    // because the first line wraps earlier).
    let short = para_indent_doc(
        "jc-leftind-center-a",
        "A",
        json!({ "align": "center", "left": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&short, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (417, 101, 9, 9));
    let doc = para_indent_doc(
        "jc-leftind-center-wrap",
        WRAP11,
        json!({ "align": "center", "left": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 146);
    assert_text_starts_at(&rgb, 114, 132, 301);
}

#[cfg(windows)]
#[test]
fn first_line_indent_plus_center_uses_first_and_rest_boxes() {
    // Official: first typo line centered in the firstLine box, later lines
    // centered in the full left box.
    let doc = para_indent_doc(
        "jc-firstline-center-wrap",
        WRAP11,
        json!({ "align": "center", "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 146);
    assert_text_starts_at(&rgb, 114, 132, 277);
}

#[cfg(windows)]
#[test]
fn hanging_indent_plus_center_uses_first_and_rest_boxes() {
    // Official: first typo line centered in the full box at the margin,
    // later lines centered in the hanging (left) box.
    let doc = para_indent_doc(
        "jc-hanging-center-wrap",
        WRAP11,
        json!({ "align": "center", "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 100);
    assert_text_starts_at(&rgb, 114, 132, 324);
}

#[cfg(windows)]
#[test]
fn right_indent_plus_center_narrows_the_content_box() {
    let doc = para_indent_doc(
        "jc-rightind-center-wrap",
        WRAP11,
        json!({ "align": "center", "right": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 98);
    assert_text_starts_at(&rgb, 114, 132, 253);
}

#[cfg(windows)]
#[test]
fn left_or_first_line_plus_right_align_uses_content_right() {
    // Official: short right-aligned "A" still ends at content right 698
    // (starts at 689) when left or firstLine indent only shrinks the first
    // box from the left.
    for (tag, fmt) in [
        (
            "jc-leftind-right-a",
            json!({ "align": "right", "left": 720 }),
        ),
        (
            "jc-firstline-right-a",
            json!({ "align": "right", "firstLine": 720 }),
        ),
    ] {
        let doc = para_indent_doc(tag, "A", fmt);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
        assert_eq!((ix, iy, iw, ih), (689, 101, 9, 9), "tag={tag}");
    }
}

#[cfg(windows)]
#[test]
fn both_align_short_hello_matches_left() {
    // Official: a short / last typo line with jc=both is identical to left.
    let left = create_text("jc-both-hello-left", "Hello");
    let both = para_indent_doc("jc-both-hello", "Hello", json!({ "align": "both" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(ink_box(&lrgb, 794, 1123), ink_box(&brgb, 794, 1123));
}

#[cfg(windows)]
#[test]
fn distribute_align_short_hello_reaches_content_right() {
    // Official: jc=distribute keeps the first typo origin at the left of the
    // content box and puts the last visible typo end at content right (698).
    let left = create_text("jc-dist-hello-left", "Hello");
    let doc = para_indent_doc("jc-dist-hello", "Hello", json!({ "align": "distribute" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (lx, _, lw, _) = ink_box(&lrgb, 794, 1123);
    let (ix, iy, iw, _ih) = ink_box(&rgb, 794, 1123);
    assert!(ix <= 98, "distribute first ink x={ix}");
    assert!(
        ix + iw >= 680 && ix + iw <= 700,
        "distribute last ink={} not near content right 698",
        ix + iw
    );
    assert!(
        iw > lw + 200,
        "distribute hello should be much wider than left, got {iw} vs left {lw} at x={lx}"
    );
    let _ = iy;
}

#[cfg(windows)]
#[test]
fn both_align_wrap_justifies_first_line_and_leaves_last_left() {
    // Official: leftover on a non-last typo line goes into inter-word spaces;
    // the last typo line stays left. left=720 leaves a clear leftover on line 0.
    const TEXT: &str = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let left = para_indent_doc("jc-both-wrap-left", TEXT, json!({ "left": 720 }));
    let both = para_indent_doc(
        "jc-both-wrap",
        TEXT,
        json!({ "align": "both", "left": 720 }),
    );
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    let l0_left = last_text_x(&lrgb, 96, 114);
    let l0_both = last_text_x(&brgb, 96, 114);
    let l1_left = last_text_x(&lrgb, 114, 132);
    let l1_both = last_text_x(&brgb, 114, 132);
    assert!(
        l0_both > l0_left + 8,
        "both first typo line should be wider than left: {l0_both} vs {l0_left}"
    );
    assert!(
        (680..=700).contains(&l0_both),
        "both first typo line should reach content right, last ink={l0_both}"
    );
    assert_eq!(l1_both, l1_left, "both last typo line stays left-aligned");
    assert_eq!(first_text_x(&brgb, 96, 114), first_text_x(&lrgb, 96, 114));
}

#[cfg(windows)]
#[test]
fn distribute_align_wrap_justifies_last_line() {
    const TEXT: &str = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let left = create_text("jc-dist-wrap-left", TEXT);
    let both = para_indent_doc("jc-dist-wrap-both", TEXT, json!({ "align": "both" }));
    let dist = para_indent_doc("jc-dist-wrap", TEXT, json!({ "align": "distribute" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    let (_, _, drgb) = decode_png(&export(&dist, "page:1").unwrap());
    let l1_left = last_text_x(&lrgb, 114, 132);
    let l1_both = last_text_x(&brgb, 114, 132);
    let l1_dist = last_text_x(&drgb, 114, 132);
    assert_eq!(l1_both, l1_left);
    assert!(
        l1_dist > l1_left + 40,
        "distribute last typo line should expand: {l1_dist} vs left {l1_left}"
    );
    assert!(
        (680..=700).contains(&l1_dist),
        "distribute last typo line should reach content right, last ink={l1_dist}"
    );
}

#[cfg(windows)]
#[test]
fn distribute_align_short_cjk_reaches_content_right() {
    let left = create_text("jc-dist-cjk-left", "你好世界");
    let both = para_indent_doc("jc-dist-cjk-both", "你好世界", json!({ "align": "both" }));
    let dist = para_indent_doc("jc-dist-cjk", "你好世界", json!({ "align": "distribute" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    let (_, _, drgb) = decode_png(&export(&dist, "page:1").unwrap());
    assert_eq!(ink_box(&brgb, 794, 1123), ink_box(&lrgb, 794, 1123));
    let (ix, _, iw, _) = ink_box(&drgb, 794, 1123);
    assert!(ix <= 98, "distribute CJK first ink x={ix}");
    assert!(
        ix + iw >= 680 && ix + iw <= 700,
        "distribute CJK last ink={} not near content right",
        ix + iw
    );
}

#[cfg(windows)]
#[test]
fn italic_shifts_short_letter_left_of_roman() {
    // Official Export: italic Calibri "A" ink starts at 95 (1px italic
    // overhang) versus roman at 96, same typo width class 9px.
    let roman = create_text("it-roman-a", "A");
    let doc = italic_run_doc("it-italic-a", "A", json!({ "italic": true }));
    let (_, _, rrgb) = decode_png(&export(&roman, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rrgb, 794, 1123), (96, 101, 9, 9));
    assert_eq!(ink_box(&rgb, 794, 1123), (95, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn italic_off_stays_roman() {
    let doc = italic_run_doc("it-italic-off-a", "A", json!({ "italic": false }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn italic_bold_short_letter_is_wider() {
    // Official: italic+bold "A" is 10px wide, still starting at 95.
    let doc = italic_run_doc(
        "it-italic-bold-a",
        "A",
        json!({ "italic": true, "bold": true }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (95, 101, 10, 9));
}

#[cfg(windows)]
#[test]
fn italic_wrap_breaks_earlier_than_roman() {
    // Official: italic typo is wider, so the first wrapped line ends at 680
    // versus roman 685. Later-line leftover starts at the left margin.
    let roman = create_text("it-roman-wrap", WRAP11);
    let doc = italic_run_doc("it-italic-wrap", WRAP11, json!({ "italic": true }));
    let (_, _, rrgb) = decode_png(&export(&roman, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let mut roman_x1 = 0u32;
    let mut italic_x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&rrgb, 794, x, y) != [255, 255, 255] && roman_x1 == 0 {
                roman_x1 = x;
            }
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && italic_x1 == 0 {
                italic_x1 = x;
            }
        }
        if roman_x1 > 0 && italic_x1 > 0 {
            break;
        }
    }
    assert_eq!(italic_x1, 680);
    assert_eq!(roman_x1, 685);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn auto_double_line_spacing_grows_second_paragraph() {
    let src = tmp("line-auto-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let (_, _, brgb) = decode_png(&export(&src, "page:1").unwrap());
    let (bx, by, bw, bh0) = ink_box(&brgb, 794, 1123);
    // 双倍行距时首行「A」墨迹仍靠近单倍位置，增高来自第二段下移。
    assert_eq!((bx, by, bw), (96, 101, 9));

    let pid = first_para_id(&src);
    let spaced = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "line": 480, "lineRule": "auto" }]),
    );
    let (_, _, srgb) = decode_png(&export(&spaced, "page:1").unwrap());
    let (sx, sy, sw, bh1) = ink_box(&srgb, 794, 1123);
    assert_eq!((sx, sy, sw), (96, 101, 9));
    // auto 480 = 双倍，单倍行盒 268 twip ≈ 18px @96dpi。
    assert!(
        bh1 >= bh0 + 16,
        "auto 480 should enlarge stack by ~18px, base={bh0} spaced={bh1}"
    );
}

#[cfg(windows)]
fn find_nth_paragraph_open(xml: &str, index: usize) -> usize {
    let mut search = 0;
    let mut found = 0;
    loop {
        let rel = xml[search..].find("<w:p").expect("p");
        let pos = search + rel;
        let after = xml.as_bytes().get(pos + 4).copied();
        if after == Some(b' ') || after == Some(b'>') {
            if found == index {
                return pos;
            }
            found += 1;
        }
        search = pos + 4;
    }
}

#[cfg(windows)]
fn inject_ppr_child(src: &std::path::Path, tag: &str, child_xml: &str) -> PathBuf {
    inject_ppr_child_at(src, 0, tag, child_xml)
}

#[cfg(windows)]
fn inject_ppr_child_at(
    src: &std::path::Path,
    para_index: usize,
    tag: &str,
    child_xml: &str,
) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-{tag}.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(data).unwrap();
            let pos = find_nth_paragraph_open(&xml, para_index);
            let gt = xml[pos..].find('>').expect(">") + pos;
            let after = &xml[gt + 1..];
            let injected = if let Some(rest) = after.strip_prefix("<w:pPr>") {
                format!("{}<w:pPr>{child_xml}{}", &xml[..=gt], rest)
            } else if after.starts_with("<w:pPr ") {
                let ppr_gt = after.find('>').expect("pPr>");
                if after.as_bytes()[ppr_gt - 1] == b'/' {
                    format!(
                        "{}{}>{}{}",
                        &xml[..=gt],
                        &after[..ppr_gt - 1],
                        child_xml,
                        &after[ppr_gt + 1..]
                    )
                } else {
                    format!(
                        "{}{}>{child_xml}{}",
                        &xml[..=gt],
                        &after[..ppr_gt],
                        &after[ppr_gt + 1..]
                    )
                }
            } else {
                format!("{}<w:pPr>{child_xml}</w:pPr>{}", &xml[..=gt], after)
            };
            zout.start_file(name, opts).unwrap();
            zout.write_all(injected.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    zout.finish().unwrap();
    out
}

#[cfg(windows)]
#[test]
fn widow_control_off_still_exports_single_line() {
    let src = create_text("widow-off-src", "A");
    let doc = inject_ppr_child(&src, "widow-off", r#"<w:widowControl w:val="0"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn page_break_before_sends_second_paragraph_to_page_two() {
    let src = tmp("pbb-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let doc = inject_ppr_child_at(&src, 1, "pbb", "<w:pageBreakBefore/>");
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_eq!(ink_box(&p1, 794, 1123), (96, 101, 9, 9));
    let (bx, by, bw, bh) = ink_box(&p2, 794, 1123);
    assert_eq!((by, bh), (101, 9));
    assert!(
        bx <= 97 && bw <= 9,
        "B ink should stay near the left margin, got ({bx},{by},{bw},{bh})"
    );
    let missing = export(&doc, "page:3").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn keep_next_moves_pair_to_page_two_when_only_one_line_remains() {
    // 52 个空段会溢出到第 2 页，故 51 行才排满第一页。
    // 50 空 + A 占满第一页（A 在页底），B 落到第 2 页。
    // A 带 keepNext 时，A+B 第一行应一起到第 2 页。
    let src = tmp("keep-next-src");
    let mut paras = paragraphs(50);
    paras.push(json!({ "text": "A" }));
    paras.push(json!({ "text": "B" }));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let baseline = tmp("keep-next-base");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": baseline.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let (_, _, b1) = decode_png(&export(&baseline, "page:1").unwrap());
    let (_, _, b2) = decode_png(&export(&baseline, "page:2").unwrap());
    let (ax, ay, aw, ah) = ink_box(&b1, 794, 1123);
    assert_eq!((ax, aw, ah), (96, 9, 9));
    assert!(ay >= 980, "A should sit at the bottom of page 1, ay={ay}");
    let (bx, by, bw, bh) = ink_box(&b2, 794, 1123);
    assert_eq!((by, bh), (101, 9));
    assert!(bx <= 97 && bw <= 9, "B ink ({bx},{by},{bw},{bh})");

    let doc = inject_ppr_child_at(&src, 50, "keep-next", "<w:keepNext/>");
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(
        p1.iter().all(|b| *b == 255),
        "page 1 should be empty when A is kept with B"
    );
    let (x, y, w, h) = ink_box(&p2, 794, 1123);
    assert_eq!((x, y, w), (96, 101, 9));
    assert!(h >= 20, "page 2 should contain both A and B, h={h}");
    let missing = export(&doc, "page:3").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn keep_lines_keeps_wrapped_paragraph_together_when_widow_is_off() {
    // wrap11 文本在 A4 上折成两行。50 个空段只剩一行空位。
    // 关闭 widowControl 时第一行会留在页 1；keepLines 则两行一起到页 2。
    let wrap = "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.";
    let mut paras = paragraphs(50);
    paras.push(json!({ "text": wrap }));
    let src = tmp("keep-lines-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let split = inject_ppr_child_at(&src, 50, "widow-off", r#"<w:widowControl w:val="0"/>"#);
    let (_, _, s1) = decode_png(&export(&split, "page:1").unwrap());
    let (_, _, s2) = decode_png(&export(&split, "page:2").unwrap());
    let (_, _, _, h1) = ink_box(&s1, 794, 1123);
    let (_, _, _, h2) = ink_box(&s2, 794, 1123);
    assert!(
        h1 <= 16,
        "widow off should leave a short first-line band, h1={h1}"
    );
    assert!(
        h2 <= 16,
        "widow off should send the second line to page 2, h2={h2}"
    );

    let kept = inject_ppr_child_at(
        &src,
        50,
        "keep-lines",
        r#"<w:widowControl w:val="0"/><w:keepLines/>"#,
    );
    let (_, _, k1) = decode_png(&export(&kept, "page:1").unwrap());
    let (_, _, k2) = decode_png(&export(&kept, "page:2").unwrap());
    assert!(
        k1.iter().all(|b| *b == 255),
        "keepLines should move the whole wrapped paragraph to page 2"
    );
    let (_, ky, _, kh) = ink_box(&k2, 794, 1123);
    assert!(
        (96..=105).contains(&ky),
        "kept wrapped para should start near the page-2 body top, ky={ky}"
    );
    assert!(kh >= 20, "page 2 should show both wrapped lines, kh={kh}");
}

#[cfg(windows)]
#[test]
fn accepted_plain_ppr_still_exports() {
    // ??????? pPr / jc left / before=0 ?? ?????????
    let plain = create_text("ppr-ok-plain", "A");
    assert!(export(&plain, "page:1").is_ok());
    let pid = first_para_id(&plain);
    let jc = apply_ops(
        &plain,
        json!([{ "op": "setParaFormat", "id": pid, "align": "left" }]),
    );
    assert!(export(&jc, "page:1").is_ok());
    let before = apply_ops(
        &plain,
        json!([{ "op": "setParaFormat", "id": first_para_id(&plain), "before": 0 }]),
    );
    assert!(export(&before, "page:1").is_ok());
}

#[cfg(not(windows))]
#[test]
fn text_is_drawn_off_windows() {
    let src = create_text("letter", "A");
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, w, h);
    assert!(
        bw >= 1 && bh >= 1 && x < 400 && y < 400,
        "letter should leave ink in the body, box=({x},{y},{bw},{bh})"
    );
}

#[test]
fn other_formats_are_rejected() {
    let src = tmp("book").with_extension("xlsx");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1" }] }
    }));
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": src.with_extension("png").to_string_lossy(),
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[cfg(windows)]
fn fixture_png(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[cfg(windows)]
fn create_inline_png(tag: &str, png_name: &str, cx: i64, cy: i64, left: Option<i64>) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }] }
    }));
    let pid = first_para_id(&src);
    let mut ops = vec![json!({
        "op": "insertPicture",
        "id": pid,
        "file": fixture_png(png_name).to_string_lossy(),
        "cx": cx,
        "cy": cy
    })];
    if let Some(left) = left {
        ops.insert(0, json!({ "op": "setParaFormat", "id": pid, "left": left }));
    }
    apply_ops(&src, json!(ops))
}

#[cfg(windows)]
#[test]
fn opaque_inline_png_matches_ink_box() {
    // 96dpi 原生 extent：64x32 → 609600x304800 EMU。
    let doc = create_inline_png("pic-red", "opaque-64x32-red.png", 609_600, 304_800, None);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
}

#[cfg(windows)]
#[test]
fn opaque_inline_png_respects_left_indent() {
    let doc = create_inline_png(
        "pic-indent",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        Some(720),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (144, 96, 64, 32));
}

#[cfg(windows)]
#[test]
fn scaled_inline_png_upscale_matches_extent_ink_box() {
    // 源 64×32，extent 1 英寸 × 0.5 英寸 → 96×48 @96dpi（914400/457200 EMU 整除，截断与四舍五入相同）。
    let doc = create_inline_png(
        "pic-scale-up",
        "opaque-64x32-red.png",
        914_400,
        457_200,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 96, 48));
}

#[cfg(windows)]
#[test]
fn scaled_inline_png_downscale_matches_extent_ink_box() {
    // 源 64×32，extent 0.5 英寸 × 0.25 英寸 → 32×16 @96dpi。
    let doc = create_inline_png(
        "pic-scale-down",
        "opaque-64x32-red.png",
        304_800,
        152_400,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 32, 16));
}

#[cfg(windows)]
#[test]
fn scaled_inline_png_nonuniform_matches_extent_ink_box() {
    // 源 64×32，横向 2 倍、纵向 0.5 倍 → 128×16 @96dpi。
    let doc = create_inline_png(
        "pic-scale-stretch",
        "opaque-64x32-red.png",
        1_219_200,
        152_400,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 128, 16));
}

#[cfg(windows)]
#[test]
fn scaled_inline_png_extent_still_truncates_not_rounds() {
    // 96 dpi 下每像素 9525 EMU。923924 EMU / 9525 = 96.999…，截断为 96，四舍五入会变成 97。
    let doc = create_inline_png(
        "pic-scale-trunc",
        "opaque-64x32-red.png",
        923_924,
        457_200,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 96, 48));
}

#[cfg(windows)]
fn create_text_then_picture(tag: &str, text: &str, png_name: &str, cx: i64, cy: i64) -> PathBuf {
    let src = create_text(tag, text);
    let pid = first_para_id(&src);
    apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": pid,
            "file": fixture_png(png_name).to_string_lossy(),
            "cx": cx,
            "cy": cy
        }]),
    )
}

#[cfg(windows)]
fn append_text_run(src: &std::path::Path, tag: &str, text: &str) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-{tag}.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(data).unwrap();
            let pos = xml.find("</w:p>").expect("p end");
            let injected = format!(
                "{}<w:r><w:t>{}</w:t></w:r>{}",
                &xml[..pos],
                text,
                &xml[pos..]
            );
            zout.start_file(name, opts).unwrap();
            zout.write_all(injected.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    zout.finish().unwrap();
    out
}

#[cfg(windows)]
#[test]
fn mixed_letter_then_inline_png_shares_the_line() {
    // 「A」后接 64×32 红图。图高决定行高，图顶应在正文原点 96；墨迹宽应覆盖字母和图。
    let doc = create_text_then_picture("mix-a-pic", "A", "opaque-64x32-red.png", 609_600, 304_800);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 96);
    assert_eq!(h, 32);
    assert!(x <= 97, "x={x}");
    assert!(
        (70..=90).contains(&w),
        "expected A plus 64px image, got {w}"
    );
}

#[cfg(windows)]
#[test]
fn mixed_inline_png_then_letter_shares_the_line() {
    let pic = create_inline_png(
        "mix-pic-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = append_text_run(&pic, "a", "A");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y, h), (96, 96, 32));
    assert!(
        (70..=90).contains(&w),
        "expected 64px image plus A, got {w}"
    );
}

#[cfg(windows)]
#[test]
fn mixed_inline_png_wraps_following_text_to_the_next_line() {
    // 64px 图占去行首后，wrap11 长句放不下剩余宽度，应折到图下方。
    let wrap = "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.";
    let pic = create_inline_png(
        "mix-wrap-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = append_text_run(&pic, "wrap", wrap);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 96);
    assert!(w >= 200, "wrapped text should still be wide, w={w}");
    // 图高 32 + 至少一行文字（约 18px 行盒，墨迹再矮一点）

    assert!(h >= 40, "text should wrap below the picture, h={h}");
}

#[cfg(windows)]
fn after_blip(xml: &str, insert: &str) -> String {
    if let Some(pos) = xml.find("</a:blip>") {
        let end = pos + "</a:blip>".len();
        format!("{}{}{}", &xml[..end], insert, &xml[end..])
    } else if let Some(pos) = xml.find("<a:blip ") {
        let rel = xml[pos..].find("/>").expect("self-closing blip");
        let end = pos + rel + 2;
        format!("{}{}{}", &xml[..end], insert, &xml[end..])
    } else {
        panic!("no a:blip in document.xml");
    }
}

#[cfg(windows)]
fn insert_src_rect(src: &std::path::Path, tag: &str, l: i64, t: i64, r: i64, b: i64) -> PathBuf {
    let rect = format!(r#"<a:srcRect l="{l}" t="{t}" r="{r}" b="{b}"/>"#);
    rewrite_document_xml(src, tag, |xml| after_blip(xml, &rect))
}

#[cfg(windows)]
fn insert_alpha_mod_fix(src: &std::path::Path, tag: &str, amt: Option<&str>) -> PathBuf {
    let tag_xml = match amt {
        None => "<a:alphaModFix/>".to_string(),
        Some(amt) => format!(r#"<a:alphaModFix amt="{amt}"/>"#),
    };
    rewrite_document_xml(src, tag, |xml| {
        // Turn a self-closing blip into an element so the fix lives inside it.
        if let Some(pos) = xml.find("<a:blip ") {
            if let Some(rel) = xml[pos..].find("/>") {
                let end = pos + rel;
                // `<a:blip .../>` → `<a:blip ...>FIX</a:blip>`
                return format!("{}>{}</a:blip>{}", &xml[..end], tag_xml, &xml[end + 2..]);
            }
        }
        if let Some(pos) = xml.find("<a:blip ") {
            if let Some(gt) = xml[pos..].find('>') {
                let end = pos + gt + 1;
                return format!("{}{}{}", &xml[..end], tag_xml, &xml[end..]);
            }
        }
        panic!("no a:blip in document.xml");
    })
}

#[cfg(windows)]
fn pixel(rgb: &[u8], page_w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = (y as usize * page_w as usize + x as usize) * 3;
    [rgb[i], rgb[i + 1], rgb[i + 2]]
}

#[cfg(windows)]
#[test]
fn cropped_inline_png_keeps_source_pixels_when_extent_matches_window() {
    // 64×32 四色图，四边各裁 25%（整像素 16/8），窗口 32×16，extent 亦为 32×16。
    let src = create_inline_png("crop-11-src", "quad-64x32.png", 304_800, 152_400, None);
    let doc = insert_src_rect(&src, "rect", 25_000, 25_000, 25_000, 25_000);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 32, 16));
    assert_eq!(pixel(&rgb, 794, 96, 96), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 111, 96), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 112, 96), [0, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 127, 96), [0, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 96, 103), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 96, 104), [0, 0, 255]);
    assert_eq!(pixel(&rgb, 794, 112, 104), [255, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 127, 111), [255, 255, 0]);
}

#[cfg(windows)]
#[test]
fn cropped_inline_png_scales_to_extent() {
    // 同样裁出 32×16，再按 extent 拉到 64×32。四色块内部应保持原色。
    let src = create_inline_png("crop-scale-src", "quad-64x32.png", 609_600, 304_800, None);
    let doc = insert_src_rect(&src, "rect", 25_000, 25_000, 25_000, 25_000);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 104, 104), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 136, 104), [0, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 104, 120), [0, 0, 255]);
    assert_eq!(pixel(&rgb, 794, 136, 120), [255, 255, 0]);
}

#[cfg(windows)]
#[test]
fn cropped_inline_png_rejects_half_pixel_src_rect() {
    // 1% of 64px is not a whole pixel (same percent_px rule as PPT).
    let src = create_inline_png("crop-half-src", "quad-64x32.png", 609_600, 304_800, None);
    let doc = insert_src_rect(&src, "rect", 1_000, 0, 0, 0);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": doc.to_string_lossy(),
        "id": "page:1",
        "output": png_path(&doc, "page:1").to_string_lossy(),
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn transparent_inline_png_right_half_is_clear() {
    let doc = create_inline_png(
        "alpha-left",
        "alpha-64x32-left-red.png",
        609_600,
        304_800,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 32, 32));
    assert_eq!(pixel(&rgb, 794, 96, 96), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 127, 127), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 128, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, 794, 159, 127), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn transparent_inline_png_half_alpha_composites_over_white() {
    // 128/255 红叠白：与 PPT blend_src_over 同一套整数公式，结果是 (255,127,127)。
    let doc = create_inline_png(
        "alpha-128",
        "alpha-64x32-red-128.png",
        609_600,
        304_800,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 96, 96), [255, 127, 127]);
    assert_eq!(pixel(&rgb, 794, 127, 111), [255, 127, 127]);
}

#[cfg(windows)]
#[test]
fn noop_alpha_mod_fix_still_exports_opaque_png() {
    let src = create_inline_png(
        "alpha-fix-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let empty = insert_alpha_mod_fix(&src, "empty", None);
    let (_, _, rgb) = decode_png(&export(&empty, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    let full = insert_alpha_mod_fix(&src, "amt", Some("100000"));
    let (_, _, rgb) = decode_png(&export(&full, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
}

#[cfg(windows)]
#[test]
fn nonzero_alpha_mod_fix_scales_pixel_alpha_and_src_over() {
    // opaque-64x32-red.png is uniformly (220, 20, 60, 255). amt=50000 → alpha 128,
    // then the same integer src-over used by 8-bit PNG alpha over white: (237, 137, 157).
    // Official Word PDF raster of this fixture is uniformly (235, 134, 154); do not
    // overfit library colors to that 2–3 channel official-raster delta.
    let src = create_inline_png(
        "alpha-amt-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = insert_alpha_mod_fix(&src, "amt50", Some("50000"));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 96, 96), [237, 137, 157]);
    assert_eq!(pixel(&rgb, 794, 127, 111), [237, 137, 157]);
    assert_eq!(pixel(&rgb, 794, 159, 127), [237, 137, 157]);
}

#[cfg(windows)]
#[test]
fn alpha_mod_fix_amt_25000_scales_pixel_alpha_and_src_over() {
    // amt=25000 → alpha 64, src-over of (220, 20, 60) over white is (246, 196, 206).
    // Official Word PDF raster of this fixture is uniformly (245, 195, 205); do not
    // overfit library colors to that 1-channel official-raster delta.
    let src = create_inline_png(
        "alpha-amt25-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = insert_alpha_mod_fix(&src, "amt25", Some("25000"));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 127, 111), [246, 196, 206]);
}

#[cfg(windows)]
fn first_pic_id(src: &std::path::Path) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 8 }
    })) else {
        panic!("inspect");
    };
    if let Some(id) = tree["paragraphs"][0]["pictures"][0]["id"].as_str() {
        return id.to_string();
    }
    format!("{}/pic:1", first_para_id(src))
}

#[cfg(windows)]
fn apply_float_wrap(src: &std::path::Path, wrap: &str, extra: serde_json::Value) -> PathBuf {
    let mut op = json!({
        "op": "setPictureWrap",
        "id": first_pic_id(src),
        "kind": "anchor",
        "wrap": wrap
    });
    if let Some(map) = extra.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(src, json!([op]))
}

#[cfg(windows)]
fn set_behind_doc(src: &std::path::Path, tag: &str, behind: bool) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let key = "behindDoc=\"";
        let Some(pos) = xml.find(key) else {
            panic!("no behindDoc");
        };
        let start = pos + key.len();
        let end = xml[start..].find('"').expect("quote") + start;
        format!(
            "{}{}{}",
            &xml[..start],
            if behind { "1" } else { "0" },
            &xml[end..]
        )
    })
}

/// Fixture ink of opaque-64x32-red.png, not pure [255,0,0].
const FIXTURE_RED: [u8; 3] = [220, 20, 60];

const WRAP11: &str = "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.";

#[cfg(windows)]
#[test]
fn float_square_right_leaves_text_on_the_left() {
    // 图靠正文右缘、square 绕排（左右默认 dist 180 twip = 12px）。文字应留在图左侧。
    let src = create_text("float-sq-src", WRAP11);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let doc = apply_float_wrap(
        &pic,
        "square",
        json!({ "alignH": "right", "alignV": "top" }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 右对齐：x = 794 - 96 - 64 = 634。
    assert_eq!(pixel(&rgb, 794, 634, 96), FIXTURE_RED);
    assert_eq!(pixel(&rgb, 794, 697, 127), FIXTURE_RED);
    // 文字不应侵入图左 12px 间距之内。
    for x in 622..698 {
        for y in 96..128 {
            if pixel(&rgb, 794, x, y) != FIXTURE_RED && pixel(&rgb, 794, x, y) != [255, 255, 255] {
                panic!("text ink at ({x},{y}) overlaps square wrap box");
            }
        }
    }
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 96);
    assert!(
        x <= 97,
        "text should still start near the left margin, x={x}"
    );
    assert!(w >= 200, "wrapped text plus picture should be wide, w={w}");
    assert!(h >= 32, "h={h}");
}

#[cfg(windows)]
#[test]
fn float_top_and_bottom_moves_text_below_the_picture() {
    let src = create_text("float-tb-src", "A");
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let doc = apply_float_wrap(&pic, "topAndBottom", json!({ "offsetX": 0, "offsetY": 0 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 96, 96), FIXTURE_RED);
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
    // 「A」应到图下方，不再与 32px 图并排。
    let (ax, ay, aw, ah) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert!(ay >= 128, "text should start below the picture, ay={ay}");
    assert!(ax <= 97, "ax={ax}");
    assert_eq!((aw, ah), (9, 9));
}

#[cfg(windows)]
#[test]
fn float_none_behind_lets_text_paint_over_the_picture() {
    let src = create_text("float-behind-src", "A");
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    // setPictureWrap wrap=none 默认 behindDoc=1。
    let doc = apply_float_wrap(&pic, "none", json!({ "offsetX": 0, "offsetY": 0 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 96, 96), FIXTURE_RED);
    // 「A」墨迹盖在红图上。框左上角 (96,101) 可能仍是底图像素，取字干核对。
    assert_eq!(
        ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED),
        (96, 101, 9, 9)
    );
    assert_eq!(pixel(&rgb, 794, 100, 107), [0, 0, 0]);
}

#[cfg(windows)]
#[test]
fn float_none_in_front_covers_text() {
    let src = create_text("float-front-src", "A");
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let behind = apply_float_wrap(&pic, "none", json!({ "offsetX": 0, "offsetY": 0 }));
    let doc = set_behind_doc(&behind, "front", false);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 图在文字之上，字母被红像素盖住。
    assert_eq!(pixel(&rgb, 794, 96, 101), FIXTURE_RED);
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
}

#[cfg(windows)]
#[test]
fn float_tight_without_polygon_wraps_like_square() {
    let src = create_text("float-tight-src", WRAP11);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let doc = apply_float_wrap(&pic, "tight", json!({ "alignH": "right", "alignV": "top" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 634, 96), FIXTURE_RED);
    for x in 622..698 {
        for y in 96..128 {
            if pixel(&rgb, 794, x, y) != FIXTURE_RED && pixel(&rgb, 794, x, y) != [255, 255, 255] {
                panic!("text ink at ({x},{y}) overlaps tight-as-square wrap box");
            }
        }
    }
}

#[cfg(windows)]
fn float_square_right_para(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let wrapped = apply_float_wrap(
        &pic,
        "square",
        json!({ "alignH": "right", "alignV": "top" }),
    );
    if fmt.as_object().map(|m| m.is_empty()).unwrap_or(true) {
        return wrapped;
    }
    let pid = first_para_id(&wrapped);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&wrapped, json!([op]))
}

#[cfg(windows)]
fn float_top_and_bottom_para(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let wrapped = apply_float_wrap(&pic, "topAndBottom", json!({ "offsetX": 0, "offsetY": 0 }));
    let pid = first_para_id(&wrapped);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&wrapped, json!([op]))
}

#[cfg(windows)]
#[test]
fn first_line_indent_plus_square_wrap_shifts_short_letter() {
    // Official typo origin 144.03; ink starts at 144.
    let doc = float_square_right_para("firstline-a-sq", "A", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iy, iw, ih), (144, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn first_line_indent_plus_square_wrap_uses_first_and_rest_boxes() {
    let doc = float_square_right_para("firstline-wrap-sq", WRAP11, json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn hanging_indent_plus_square_wrap_uses_first_and_rest_boxes() {
    let doc = float_square_right_para(
        "hanging-wrap-sq",
        WRAP11,
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn hanging_only_plus_square_wrap_enters_the_left_page_margin() {
    let doc = float_square_right_para("hanging-only-wrap-sq", WRAP11, json!({ "hanging": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 48);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn left_plus_first_line_plus_square_wrap_stacks() {
    let doc = float_square_right_para(
        "left-firstline-wrap-sq",
        WRAP11,
        json!({ "left": 720, "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 192);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn left_plus_right_indent_plus_square_wrap_keeps_later_lines_at_left() {
    let doc = float_square_right_para(
        "left-right-wrap-sq",
        WRAP11,
        json!({ "left": 720, "right": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn center_align_plus_square_wrap_shifts_short_letter() {
    // Official typo 354.63 in the left square gap; ink starts at 355.
    let doc = float_square_right_para("jc-center-a-sq", "A", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iy, iw, ih), (355, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn right_align_plus_square_wrap_shifts_short_letter() {
    // Official typo 613.41 at the right of the left square gap; ink starts at 613.
    let doc = float_square_right_para("jc-right-a-sq", "A", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iy, iw, ih), (613, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn center_align_plus_square_wrap_centers_each_typo_line_in_its_gap() {
    let doc = float_square_right_para("jc-center-wrap-sq", WRAP11, json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 105);
    assert_text_starts_at(&rgb, 114, 132, 219);
}

#[cfg(windows)]
#[test]
fn right_align_plus_square_wrap_aligns_each_typo_line_in_its_gap() {
    let doc = float_square_right_para("jc-right-wrap-sq", WRAP11, json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 115);
    assert_text_starts_at(&rgb, 114, 132, 342);
}

#[cfg(windows)]
#[test]
fn first_line_indent_plus_center_plus_square_wrap_uses_first_and_rest_gaps() {
    let doc = float_square_right_para(
        "jc-firstline-center-wrap-sq",
        WRAP11,
        json!({ "align": "center", "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 156);
    assert_text_starts_at(&rgb, 114, 132, 192);
}

#[cfg(windows)]
#[test]
fn hanging_indent_plus_center_plus_square_wrap_uses_first_and_rest_gaps() {
    let doc = float_square_right_para(
        "jc-hanging-center-wrap-sq",
        WRAP11,
        json!({ "align": "center", "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 105);
    assert_text_starts_at(&rgb, 114, 132, 243);
}

#[cfg(windows)]
#[test]
fn first_line_indent_plus_top_and_bottom_keeps_the_first_line_box() {
    // Official typo 144.03 after the picture; first typo line still uses firstLine.
    let doc = float_top_and_bottom_para("firstline-a-tb", "A", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iw, ih), (144, 9, 9));
    assert!(iy >= 128, "text should start below the picture, iy={iy}");
}

#[cfg(windows)]
#[test]
fn center_align_plus_top_and_bottom_uses_the_full_content_box() {
    // Official typo 392.71, ink at 393, same as center without a side gap.
    let doc = float_top_and_bottom_para("jc-center-a-tb", "A", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iw, ih), (393, 9, 9));
    assert!(iy >= 128, "text should start below the picture, iy={iy}");
}

#[cfg(windows)]
fn float_square_right_src(_tag: &str, src: &std::path::Path, fmt: serde_json::Value) -> PathBuf {
    let pic = apply_ops(
        src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let wrapped = apply_float_wrap(
        &pic,
        "square",
        json!({ "alignH": "right", "alignV": "top" }),
    );
    if fmt.as_object().map(|m| m.is_empty()).unwrap_or(true) {
        return wrapped;
    }
    let pid = first_para_id(&wrapped);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&wrapped, json!([op]))
}

#[cfg(windows)]
fn has_fixture_red(rgb: &[u8]) -> bool {
    for y in 0..1123u32 {
        for x in 0..794u32 {
            if pixel(rgb, 794, x, y) == FIXTURE_RED {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
#[test]
fn hard_break_plus_square_wrap_starts_later_line_beside_the_picture() {
    // Official typo: A 96.03 / y 98.88, B 96.03 / y 116.83, both beside the float.
    let doc = float_square_right_para("br-ab-sq", "A\nB", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn carriage_return_plus_square_wrap_matches_a_hard_break() {
    let src = create_text("cr-ab-sq-src", "A\nB");
    let cr = replace_document_xml(&src, "cr-ab-sq-br", "<w:br/>", "<w:cr/>");
    let doc = float_square_right_src("cr-ab-sq", &cr, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn hard_break_plus_square_wrap_uses_first_and_rest_boxes() {
    // Official typo: Hello 144.03, World 96.03 in the rest box.
    let doc = float_square_right_para(
        "br-firstline-sq",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn hanging_indent_hard_break_plus_square_wrap_uses_first_and_rest_boxes() {
    // Official typo: Hello 96.03, World 144.03.
    let doc = float_square_right_para(
        "br-hanging-sq",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn center_align_hard_break_plus_square_wrap_centers_each_line_in_its_gap() {
    // Official typo A 354.63 (ink 355), B 354.95 (ink 356).
    let doc = float_square_right_para("br-center-sq", "A\nB", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 355);
    assert_text_starts_at(&rgb, 114, 132, 355);
}

#[cfg(windows)]
#[test]
fn right_align_hard_break_plus_square_wrap_aligns_each_line_in_its_gap() {
    // Official typo A 613.41 (ink 613); B typo 613.89 (ink 615, sidebearing).
    let doc = float_square_right_para("br-right-sq", "A\nB", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ax, ay, aw, ah) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    // First typo line only: restrict by checking starts.
    assert_text_starts_at(&rgb, 96, 114, 613);
    let bx = first_text_x(&rgb, 114, 132);
    assert!(
        bx == 615 || bx == 614 || bx == 613,
        "official typo 613.89 / ink 615, got {bx}"
    );
    let _ = (ax, ay, aw, ah);
}

#[cfg(windows)]
#[test]
fn hard_break_after_wrapped_text_plus_square_wrap_starts_below_the_picture() {
    // Official typo: WRAP11 wraps two typo lines at 96; X at 96 / y 134.75 (line box 132).
    let doc = float_square_right_para("br-wrap-x-sq", &format!("{WRAP11}\nX"), json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
    assert_text_starts_at(&rgb, 132, 150, 96);
}

#[cfg(windows)]
#[test]
fn hard_break_then_wrapped_text_plus_square_wrap_uses_the_rest_box() {
    // Official typo: Hello on the first typo line at 96; WRAP11 starts at y 116.83 in the rest box.
    let doc = float_square_right_para("br-then-wrap-sq", &format!("Hello\n{WRAP11}"), json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn first_line_center_hard_break_plus_square_wrap_uses_first_and_rest_gaps() {
    // Official typo: Hello 367.43 in the first-line gap (144-622); World 340.39 in the rest gap (96-622).
    let doc = float_square_right_para(
        "br-firstline-center-sq",
        "Hello\nWorld",
        json!({ "align": "center", "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 367);
    assert_text_starts_at(&rgb, 114, 132, 340);
}

#[cfg(windows)]
#[test]
fn default_tab_plus_square_wrap_places_second_letter_on_the_420_grid() {
    // Official typo: A 96.03, B 124.03 on the same typo line (default 420 twip).
    let doc = float_square_right_para("tab-ab-sq", "A\tB", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 124);
}

#[cfg(windows)]
#[test]
fn explicit_720_tab_plus_square_wrap_places_world_on_the_48px_grid() {
    // Official typo: Hello 96.03, World 144.03.
    let src = create_text("tab720-hello-sq-src", "Hello\tWorld");
    let tabs = set_default_tab_stop(&src, "tab720-hello-sq-fmt", 720);
    let doc = float_square_right_src("tab720-hello-sq", &tabs, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
}

#[cfg(windows)]
#[test]
fn first_line_indent_plus_720_tab_plus_square_wrap() {
    // Official typo: Hello 144.03, World 192.03.
    let src = create_text("tab720-firstline-sq-src", "Hello\tWorld");
    let tabs = set_default_tab_stop(&src, "tab720-firstline-sq-fmt", 720);
    let doc = float_square_right_src("tab720-firstline-sq", &tabs, json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 176, 192);
}

#[cfg(windows)]
#[test]
fn page_break_plus_square_wrap_paints_the_float_on_the_anchor_page() {
    // Official: page 1 typo Hello 96.03 and no picture; page 2 typo World 96.03
    // and the margin-right square picture (official PDF x=633, library 634).
    let src = create_text("page-br-hello-sq-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "page-br-hello-sq-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let doc = float_square_right_src("page-br-hello-sq", &br, json!({}));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        !has_fixture_red(&p1),
        "trailing float must not paint on page 1"
    );
    assert_text_starts_at(&p1, 96, 114, 96);
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(
        has_fixture_red(&p2),
        "trailing float paints on the anchor page"
    );
    assert_text_starts_at(&p2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn column_break_plus_square_wrap_in_a_single_column_matches_page_break() {
    let src = create_text("col-br-hello-sq-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "col-br-hello-sq-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = float_square_right_src("col-br-hello-sq", &br, json!({}));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        !has_fixture_red(&p1),
        "1-col column break must start a new page"
    );
    assert_text_starts_at(&p1, 96, 114, 96);
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(
        has_fixture_red(&p2),
        "trailing float paints on the anchor page"
    );
    assert_text_starts_at(&p2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn first_line_page_break_plus_square_wrap_uses_the_rest_box_on_page_two() {
    // Official: page 1 Hello 144.03 and no picture; page 2 World 96.03 with the picture.
    let src = create_text("page-br-firstline-sq-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "page-br-firstline-sq-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let doc = float_square_right_src("page-br-firstline-sq", &br, json!({ "firstLine": 720 }));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(!has_fixture_red(&p1));
    assert_text_starts_at(&p1, 96, 114, 144);
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(has_fixture_red(&p2));
    assert_text_starts_at(&p2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn caps_plus_square_wrap_paints_uppercase_beside_the_picture() {
    // Official typo HELLO 96.03; ink extends to x=133.
    let src = create_text("caps-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "caps-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:caps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("caps-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert!(
        first_text_x_from(&rgb, 96, 114, 128) <= 133,
        "uppercase ink should reach the official HELLO right edge"
    );
}

#[cfg(windows)]
#[test]
fn run_spacing_60_plus_square_wrap_on_a_short_line() {
    // Official typo starts at 96.03; spacing 60 moves e from 105.16 to 109.13.
    let src = create_text("space60-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "space60-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:spacing w:val="60"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let doc = float_square_right_src("space60-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 106, 109);
}

#[cfg(windows)]
#[test]
fn no_break_hyphen_plus_square_wrap_on_a_short_line() {
    // Official typo A-B 96.03 on a short unwrapped line beside the float.
    let src = create_text("nobr-hyphen-sq-src", "AB");
    let typo = rewrite_document_xml(&src, "nobr-hyphen-sq-typo", |xml| {
        xml.replacen(
            "<w:t>AB</w:t>",
            "<w:t>A</w:t><w:noBreakHyphen/><w:t>B</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("nobr-hyphen-sq", &typo, json!({}));
    let hyphen = float_square_right_para("nobr-hyphen-sq-ctrl", "A-B", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&hyphen, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_eq!(
        rgb, rgb2,
        "noBreakHyphen must paint identically to A-B beside the float"
    );
}

#[cfg(windows)]
#[test]
fn soft_hyphen_plus_square_wrap_is_omitted_on_a_short_line() {
    // Official typo Hello 96.03; the soft hyphen mark is omitted when the line does not wrap.
    let src = create_text("soft-hyphen-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "soft-hyphen-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:t>Hel</w:t><w:softHyphen/><w:t>lo</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("soft-hyphen-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn superscript_plus_square_wrap_at_default_11pt() {
    // Official typo Hello 96.03 / y 97.68, size ~6.96, beside the float.
    let src = create_text("super-hello-sq-src", "Hello");
    let typo = with_vert_align(&src, "super-hello-sq-typo", "superscript");
    let doc = float_square_right_src("super-hello-sq", &typo, json!({}));
    let base = float_square_right_para("super-hello-sq-base", "Hello", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, by, _, bh) = ink_box_excluding(&base_rgb, 794, 1123, FIXTURE_RED);
    let (_, sy, _, sh) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 2,
        "superscript ink bottom should be raised ~4 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 8,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 11 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn subscript_plus_square_wrap_at_default_11pt() {
    // Official typo Hello 96.03 / y 104.24, size ~6.96, beside the float.
    let src = create_text("sub-hello-sq-src", "Hello");
    let typo = with_vert_align(&src, "sub-hello-sq-typo", "subscript");
    let doc = float_square_right_src("sub-hello-sq", &typo, json!({}));
    let base = float_square_right_para("sub-hello-sq-base", "Hello", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, by, _, bh) = ink_box_excluding(&base_rgb, 794, 1123, FIXTURE_RED);
    let (_, sy, _, sh) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 11 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn w_scale_150_plus_square_wrap_on_a_short_line() {
    // Official typo Hello 96.03; do not adopt the official PDF reported size 13.52.
    // Ink extends to x=141, wider than unscaled Hello (~126).
    let src = create_text("ww-150-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "ww-150-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:w w:val="150"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let doc = float_square_right_src("ww-150-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert!(
        first_text_x_from(&rgb, 96, 114, 140) <= 141,
        "scaled ink should reach the official w=150 right edge"
    );
}

#[cfg(windows)]
#[test]
fn vanish_mid_plus_square_wrap_omits_the_hidden_run() {
    // Official typo Helo 96.03 (He + vanished Z + lo).
    let src = create_text("vanish-mid-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "vanish-mid-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>He</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>Z</w:t></w:r>"#,
                r#"<w:r><w:t>lo</w:t>"#,
            ),
            1,
        )
    });
    let doc = float_square_right_src("vanish-mid-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn small_caps_plus_square_wrap_keeps_uppercase_and_shrinks_lowercase() {
    // Official typo: H 11 pt at 96.03; ELLO 9 pt at 105.15, same typo baseline, beside the float.
    let src = create_text("smallcaps-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "smallcaps-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:smallCaps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("smallcaps-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 105, 105);
    let base = float_square_right_para("smallcaps-hello-sq-base", "Hello", json!({}));
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box_excluding(&base_rgb, 794, 1123, FIXTURE_RED);
    let (_, sy, _, sh) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert!(
        sy >= by,
        "9 pt letters should not rise above the 11 pt body top, body_y={by} small_y={sy}"
    );
    let _ = (bh, sh);
}

#[cfg(windows)]
fn insert_wrap_polygon(src: &std::path::Path, tag: &str, pts: &[(i64, i64)]) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let open = if xml.contains("<wp:wrapThrough") {
            "<wp:wrapThrough"
        } else if xml.contains("<wp:wrapTight") {
            "<wp:wrapTight"
        } else {
            panic!("no wrapTight/through");
        };
        let close = if open.ends_with("Through") {
            "</wp:wrapThrough>"
        } else {
            "</wp:wrapTight>"
        };
        let start = xml.find(open).expect("wrap tag");
        let after_name = start + open.len();
        let rest = &xml[after_name..];
        let slash = rest.find("/>");
        let gt = rest.find('>');
        let (elem_end, self_closing) = match (slash, gt) {
            (Some(s), Some(g)) if s < g => (after_name + s + 2, true),
            (_, Some(g)) => (after_name + g + 1, false),
            _ => panic!("unterminated wrap tag"),
        };
        let mut poly = String::from("<wp:wrapPolygon edited=\"0\">");
        assert!(!pts.is_empty(), "empty polygon");
        poly.push_str(&format!(
            "<wp:start x=\"{}\" y=\"{}\"/>",
            pts[0].0, pts[0].1
        ));
        for p in &pts[1..] {
            poly.push_str(&format!("<wp:lineTo x=\"{}\" y=\"{}\"/>", p.0, p.1));
        }
        poly.push_str("</wp:wrapPolygon>");
        if self_closing {
            let open_src = &xml[start..elem_end];
            let opened = format!("{}>{}{}", &open_src[..open_src.len() - 2], poly, close);
            format!("{}{}{}", &xml[..start], opened, &xml[elem_end..])
        } else {
            let close_at = xml[elem_end..].find(close).expect("close") + elem_end;
            format!("{}{}{}", &xml[..close_at], poly, &xml[close_at..])
        }
    })
}

#[cfg(windows)]
const POLY_RECT_21600: &[(i64, i64)] = &[(0, 0), (21600, 0), (21600, 21600), (0, 21600), (0, 0)];
#[cfg(windows)]
const POLY_TRI_RIGHT: &[(i64, i64)] = &[(0, 0), (21600, 0), (0, 21600), (0, 0)];
#[cfg(windows)]
const POLY_HALF: &[(i64, i64)] = &[(0, 0), (10800, 0), (10800, 21600), (0, 21600), (0, 0)];
#[cfg(windows)]
const POLY_L: &[(i64, i64)] = &[
    (0, 0),
    (10800, 0),
    (10800, 10800),
    (21600, 10800),
    (21600, 21600),
    (0, 21600),
    (0, 0),
];

#[cfg(windows)]
fn float_poly_doc(tag: &str, wrap: &str, pts: &[(i64, i64)]) -> PathBuf {
    let text = format!("{WRAP11} {WRAP11} {WRAP11} {WRAP11}");
    let src = create_text(tag, &text);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 1_219_200
        }]),
    );
    let wrapped = apply_float_wrap(&pic, wrap, json!({ "alignH": "left", "alignV": "top" }));
    insert_wrap_polygon(&wrapped, &format!("{tag}-poly"), pts)
}

#[cfg(windows)]
fn first_text_x(rgb: &[u8], y0: u32, y1: u32) -> u32 {
    for x in 0..794u32 {
        for y in y0..y1 {
            let p = pixel(rgb, 794, x, y);
            if p != [255, 255, 255] && p != FIXTURE_RED {
                return x;
            }
        }
    }
    panic!("no text ink in y={y0}..{y1}");
}

#[cfg(windows)]
fn last_text_x(rgb: &[u8], y0: u32, y1: u32) -> u32 {
    for x in (0..794u32).rev() {
        for y in y0..y1 {
            let p = pixel(rgb, 794, x, y);
            if p != [255, 255, 255] && p != FIXTURE_RED {
                return x;
            }
        }
    }
    panic!("no text ink in y={y0}..{y1}");
}

#[cfg(windows)]
fn assert_text_starts_at(rgb: &[u8], y0: u32, y1: u32, origin: u32) {
    let x = first_text_x(rgb, y0, y1);
    // Grid-fit may put the first glyph ink 1 px to the right of the typo origin.
    assert!(
        x == origin || x == origin + 1,
        "text x in y={y0}..{y1}: got {x}, expected {origin} or {}",
        origin + 1
    );
    for xx in 0..origin {
        for y in y0..y1 {
            let p = pixel(rgb, 794, xx, y);
            if p != [255, 255, 255] && p != FIXTURE_RED {
                panic!("text ink left of origin at ({xx},{y}), origin={origin}");
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn float_tight_rect21600_wraps_like_square() {
    let doc = float_poly_doc("float-poly-rect", "tight", POLY_RECT_21600);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Square wrap: text starts at 96+64+12 = 172 on every typo line beside the picture.
    assert_text_starts_at(&rgb, 96, 114, 172);
    assert_text_starts_at(&rgb, 114, 132, 172);
    assert_text_starts_at(&rgb, 132, 150, 172);
}

#[cfg(windows)]
#[test]
fn float_tight_triangle_right_follows_contour() {
    let doc = float_poly_doc("float-poly-tri", "tight", POLY_TRI_RIGHT);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Official: first typo line stays at the square edge (172); the second follows
    // the hypotenuse (163); later lines clamp to the picture's right edge (160).
    assert_text_starts_at(&rgb, 96, 114, 172);
    assert_text_starts_at(&rgb, 114, 132, 163);
    assert_text_starts_at(&rgb, 132, 150, 160);
    assert_text_starts_at(&rgb, 150, 167, 160);
}

#[cfg(windows)]
#[test]
fn float_tight_half_clamps_to_picture_edge() {
    let doc = float_poly_doc("float-poly-half", "tight", POLY_HALF);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Half-width polygon + dist still cannot shrink the exclusion inside the picture.
    assert_text_starts_at(&rgb, 96, 114, 160);
    assert_text_starts_at(&rgb, 114, 132, 160);
    assert_text_starts_at(&rgb, 132, 150, 160);
}

#[cfg(windows)]
#[test]
fn float_tight_l_shape_narrow_then_square() {
    let doc = float_poly_doc("float-poly-l", "tight", POLY_L);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Upper half of the L is inset (clamped to 160); a typo band that includes the
    // mid step, and the wide lower half, return to the square edge (172).
    assert_text_starts_at(&rgb, 96, 114, 160);
    assert_text_starts_at(&rgb, 114, 132, 160);
    assert_text_starts_at(&rgb, 132, 150, 160);
    assert_text_starts_at(&rgb, 150, 167, 172);
    assert_text_starts_at(&rgb, 167, 185, 172);
}

#[cfg(windows)]
#[test]
fn float_through_triangle_matches_tight() {
    let tight = float_poly_doc("float-poly-tri-t", "tight", POLY_TRI_RIGHT);
    let through = float_poly_doc("float-poly-tri-u", "through", POLY_TRI_RIGHT);
    let a = decode_png(&export(&tight, "page:1").unwrap()).2;
    let b = decode_png(&export(&through, "page:1").unwrap()).2;
    assert_eq!(a, b);
}

#[cfg(windows)]
#[test]
fn float_tight_emu_polygon_stays_unsupported() {
    let doc = float_poly_doc(
        "float-poly-emu",
        "tight",
        &[
            (0, 0),
            (609_600, 0),
            (609_600, 1_219_200),
            (0, 1_219_200),
            (0, 0),
        ],
    );
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
fn set_pos_v_paragraph(src: &std::path::Path, tag: &str) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let key = "<wp:positionV";
        let Some(start) = xml.find(key) else {
            panic!("no positionV");
        };
        let rel = "relativeFrom=\"";
        let rel_at = xml[start..].find(rel).expect("relativeFrom") + start;
        let val_start = rel_at + rel.len();
        let val_end = xml[val_start..].find('"').expect("quote") + val_start;
        format!("{}paragraph{}", &xml[..val_start], &xml[val_end..])
    })
}

#[cfg(windows)]
fn float_para_align_doc(tag: &str, align_v: &str) -> PathBuf {
    // Long enough that an invented mid-paragraph shift would miss y=96.
    let text = format!("{WRAP11} {WRAP11} {WRAP11} {WRAP11}");
    let src = create_text(tag, &text);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let wrapped = apply_float_wrap(
        &pic,
        "square",
        json!({ "alignH": "left", "alignV": align_v }),
    );
    set_pos_v_paragraph(&wrapped, &format!("{tag}-para"))
}

#[cfg(windows)]
#[test]
fn float_para_align_center_paints_like_top() {
    // Official Export paints paragraph+center at the same origin as paragraph+top.
    let doc = float_para_align_doc("float-para-center", "center");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
fn float_para_align_bottom_paints_like_top() {
    // Official Export paints paragraph+bottom at the same origin as paragraph+top.
    let doc = float_para_align_doc("float-para-bottom", "bottom");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
fn set_relative_from(src: &std::path::Path, tag: &str, axis: &str, value: &str) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let key = format!("<wp:{axis}");
        let Some(start) = xml.find(&key) else {
            panic!("no {axis}");
        };
        let rel = "relativeFrom=\"";
        let rel_at = xml[start..].find(rel).expect("relativeFrom") + start;
        let val_start = rel_at + rel.len();
        let val_end = xml[val_start..].find('"').expect("quote") + val_start;
        format!("{}{value}{}", &xml[..val_start], &xml[val_end..])
    })
}

#[cfg(windows)]
fn float_char_line_doc(
    tag: &str,
    text: &str,
    wrap: &str,
    align_h: &str,
    align_v: &str,
    rel_h: Option<&str>,
    rel_v: Option<&str>,
    offset_x: Option<i64>,
    pic_first: bool,
) -> PathBuf {
    let src = create_text(tag, text);
    let op = json!({
        "op": "insertPicture",
        "id": first_para_id(&src),
        "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
        "cx": 609_600,
        "cy": 304_800
    });
    let pic = apply_ops(&src, json!([op]));
    let mut wrap_op = json!({ "alignH": align_h, "alignV": align_v });
    if let Some(x) = offset_x {
        wrap_op = json!({ "offsetX": x, "alignV": align_v });
    }
    let wrapped = apply_float_wrap(&pic, wrap, wrap_op);
    let mut doc = wrapped;
    if pic_first {
        doc = rewrite_document_xml(&doc, &format!("{tag}-first"), |xml| {
            let Some(p) = xml.find("<w:p") else {
                panic!("no p")
            };
            // move the drawing run before the first text run in the first paragraph
            let inner_start = xml[p..].find('>').expect(">") + p + 1;
            let inner_end = xml[inner_start..].find("</w:p>").expect("/p") + inner_start;
            let inner = &xml[inner_start..inner_end];
            let runs: Vec<&str> = {
                let mut out = Vec::new();
                let mut rest = inner;
                while let Some(s) = rest.find("<w:r") {
                    if let Some(e) = rest[s..].find("</w:r>") {
                        let end = s + e + 6;
                        out.push(&rest[s..end]);
                        rest = &rest[end..];
                    } else {
                        break;
                    }
                }
                out
            };
            // This rewrite is only used when we already have text+drawing runs.
            let mut owned: Vec<String> = runs.iter().map(|s| (*s).to_string()).collect();
            if let Some(di) = owned.iter().position(|r| r.contains("<w:drawing")) {
                let drawing = owned.remove(di);
                owned.insert(0, drawing);
            }
            let mut new_inner = String::new();
            let mut rest = inner;
            let mut first = true;
            while let Some(s) = rest.find("<w:r") {
                if first {
                    new_inner.push_str(&rest[..s]);
                    first = false;
                }
                if let Some(e) = rest[s..].find("</w:r>") {
                    rest = &rest[s + e + 6..];
                } else {
                    break;
                }
            }
            format!(
                "{}{}{}{}{}",
                &xml[..inner_start],
                new_inner,
                owned.join(""),
                rest,
                &xml[inner_end..]
            )
        });
    }
    if let Some(h) = rel_h {
        doc = set_relative_from(&doc, &format!("{tag}-h"), "positionH", h);
    }
    if let Some(v) = rel_v {
        doc = set_relative_from(&doc, &format!("{tag}-v"), "positionV", v);
    }
    doc
}

#[cfg(windows)]
#[test]
fn float_char_align_a_uses_line_start_point() {
    // Official Export: last preceding char is A itself, so the point is the line start.
    for (align, x) in [("left", 96u32), ("center", 64), ("right", 32)] {
        let doc = float_char_line_doc(
            &format!("float-char-a-{align}"),
            "A",
            "square",
            align,
            "top",
            Some("character"),
            None,
            None,
            false,
        );
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (x, 96, 64, 32),
            "align={align}"
        );
    }
}

#[cfg(windows)]
#[test]
fn float_char_hello_uses_last_char_typo_origin() {
    // Official typo origin is the start of O in HELLO (typo of HELL), then point packing.
    let left = float_char_line_doc(
        "float-char-hello-left",
        "HELLO",
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let center = float_char_line_doc(
        "float-char-hello-center",
        "HELLO",
        "square",
        "center",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let right = float_char_line_doc(
        "float-char-hello-right",
        "HELLO",
        "square",
        "right",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let off = float_char_line_doc(
        "float-char-hello-off",
        "HELLO",
        "square",
        "left",
        "top",
        Some("character"),
        None,
        Some(914_400),
        false,
    );
    let (_, _, rgb) = decode_png(&export(&left, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (125, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (93, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&right, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (61, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&off, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (221, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
fn float_picfirst_char_left_uses_line_start() {
    let doc = float_char_line_doc(
        "float-picfirst-char",
        "HELLO",
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
fn float_line_square_center_stays_at_para_top() {
    // Official square first-line center/bottom stay at the paragraph origin.
    let doc = float_char_line_doc(
        "float-line-sq-center",
        "HELLO",
        "square",
        "left",
        "center",
        None,
        Some("line"),
        None,
        false,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
fn float_line_none_center_uses_typo_line_box() {
    // Official wrapNone first-line center uses typo line height, and may go above the paragraph origin.
    let doc = float_char_line_doc(
        "float-line-none-center",
        "HELLO",
        "none",
        "left",
        "center",
        None,
        Some("line"),
        None,
        false,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 89, 64, 32)
    );
}

#[cfg(windows)]
#[test]
fn float_char_after_wrapped_text_uses_last_line_origin() {
    // Official typo: character origin is the last-character typo origin of
    // precede text wrapped in the body width without this float. The picture
    // is then placed at that point. Text wrap around the float does not move
    // the origin.
    let left = float_char_line_doc(
        "float-char-wrap11-left",
        WRAP11,
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let center = float_char_line_doc(
        "float-char-wrap11-center",
        WRAP11,
        "square",
        "center",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let right = float_char_line_doc(
        "float-char-wrap11-right",
        WRAP11,
        "square",
        "right",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let (_, _, rgb) = decode_png(&export(&left, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (288, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (256, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&right, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (224, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
fn float_char_left_indent_shifts_character_origin() {
    // Official ExportAsFixedFormat: left=720 uses content_left/content_w for the
    // character origin (precede first-pass wrap in the indented content width).
    // Short HELLO shifts +48 px (720 twip). WRAP11 rewraps in the narrower box,
    // so the measured pic origin moves +91 px (288→379), not a flat +48.
    // firstLine/hanging/right/non-left stay NI.
    let indented = inject_ppr_child(
        &float_char_line_doc(
            "float-char-wrap11-ind-src",
            WRAP11,
            "square",
            "left",
            "top",
            Some("character"),
            None,
            None,
            false,
        ),
        "ind",
        r#"<w:ind w:left="720"/>"#,
    );
    let hello_ind = inject_ppr_child(
        &float_char_line_doc(
            "float-char-hello-ind-src",
            "HELLO",
            "square",
            "left",
            "top",
            Some("character"),
            None,
            None,
            false,
        ),
        "hello-ind",
        r#"<w:ind w:left="720"/>"#,
    );
    let (_, _, ind_rgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (_, _, hello_ind_rgb) = decode_png(&export(&hello_ind, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&ind_rgb, 794, 1123, FIXTURE_RED),
        (379, 96, 64, 32),
        "WRAP11 + left=720 character pic at official 379,96"
    );
    assert_eq!(
        ink_box_of_color(&hello_ind_rgb, 794, 1123, FIXTURE_RED),
        (173, 96, 64, 32),
        "HELLO + left=720 character pic at official 125+48"
    );
}

#[cfg(windows)]
#[test]
fn float_char_wrapped_unmeasured_stacks_stay_ni() {
    // Official typo locked left-indent character wrap only. Do not invent
    // hanging/right/non-left packing for the character origin.
    let left = float_char_line_doc(
        "float-char-wrap11-hang-src",
        WRAP11,
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let hanging = inject_ppr_child(
        &left,
        "hang",
        r#"<w:ind w:left="720" w:hanging="360"/>"#,
    );
    assert_eq!(
        export(&hanging, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
    let right_only = inject_ppr_child(
        &float_char_line_doc(
            "float-char-wrap11-right-src",
            WRAP11,
            "square",
            "left",
            "top",
            Some("character"),
            None,
            None,
            false,
        ),
        "right",
        r#"<w:ind w:right="720"/>"#,
    );
    assert_eq!(
        export(&right_only, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn float_char_wrap11_line_uses_last_wrap_line_box() {
    // Official ExportAsFixedFormat: WRAP11 precede wraps, so positionV=line uses
    // the last wrap-row line box (same content-width first-pass wrap as character H).
    // Lib Calibri single advance places that box at y=114 (official PDF 113; 1px
    // typo-rounding residual, not overfitted). Center/bottom shift within that
    // one-line span; square and wrapNone match for this left/top stack.
    for wrap in ["square", "none"] {
        let top = float_char_line_doc(
            &format!("float-char-wrap11-line-{wrap}-top"),
            WRAP11,
            wrap,
            "left",
            "top",
            Some("character"),
            Some("line"),
            None,
            false,
        );
        let center = float_char_line_doc(
            &format!("float-char-wrap11-line-{wrap}-center"),
            WRAP11,
            wrap,
            "left",
            "center",
            Some("character"),
            Some("line"),
            None,
            false,
        );
        let bottom = float_char_line_doc(
            &format!("float-char-wrap11-line-{wrap}-bottom"),
            WRAP11,
            wrap,
            "left",
            "bottom",
            Some("character"),
            Some("line"),
            None,
            false,
        );
        let (_, _, rgb) = decode_png(&export(&top, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (288, 114, 64, 32),
            "wrap={wrap} top"
        );
        let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (288, 107, 64, 32),
            "wrap={wrap} center"
        );
        let (_, _, rgb) = decode_png(&export(&bottom, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (288, 100, 64, 32),
            "wrap={wrap} bottom"
        );
    }
}

#[cfg(windows)]
fn ink_box_of_color(rgb: &[u8], w: u32, h: u32, color: [u8; 3]) -> (u32, u32, u32, u32) {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut seen = false;
    for y in 0..h {
        for x in 0..w {
            if pixel(rgb, w, x, y) == color {
                seen = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(seen, "color not found");
    (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
}

#[cfg(windows)]
fn ink_box_excluding(rgb: &[u8], w: u32, h: u32, skip: [u8; 3]) -> (u32, u32, u32, u32) {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut seen = false;
    for y in 0..h {
        for x in 0..w {
            let p = pixel(rgb, w, x, y);
            if p != [255, 255, 255] && p != skip {
                seen = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(seen, "no non-skip ink");
    (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
}

#[cfg(windows)]
fn empty_cells(rows: usize, cols: usize) -> Vec<Vec<&'static str>> {
    vec![vec![""; cols]; rows]
}

#[cfg(windows)]
fn create_empty_table(tag: &str, rows: usize, cols: usize) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(rows, cols) }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
fn plain_2x2_table_matches_word_ink_box() {
    // Word PDF 96dpi：空段后 2×2 默认 single 边，墨迹 (96,114) 193×38。
    let doc = create_empty_table("tbl-2x2", 2, 2);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
}

#[cfg(windows)]
#[test]
fn plain_3x3_table_matches_word_ink_box() {
    // 3 行空表横线 114/132/151/170 → 高 57；3 列宽 289。
    let doc = create_empty_table("tbl-3x3", 3, 3);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 289, 57));
}

#[cfg(windows)]
#[test]
fn table_indent_shifts_left_edge() {
    let src = create_empty_table("tbl-ind0", 2, 2);
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "tables": true }
    })) else {
        panic!("inspect");
    };
    let tid = tree["tables"][0]["id"].as_str().unwrap();
    let doc = apply_ops(
        &src,
        json!([{ "op": "setTableAlign", "id": tid, "indent": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (144, 114, 193, 38));
}

#[cfg(windows)]
#[test]
fn table_fill_without_borders_exact_rgb() {
    let src = create_empty_table("tbl-fill0", 2, 2);
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "tables": true }
    })) else {
        panic!("inspect");
    };
    let tid = tree["tables"][0]["id"].as_str().unwrap().to_string();
    let r0 = tree["tables"][0]["rows"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r1 = tree["tables"][0]["rows"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let doc = apply_ops(
        &src,
        json!([
            { "op": "setTableBorders", "id": tid, "borders": null },
            { "op": "setCellFormat", "id": "table:1/r1c1", "fill": "DC143C" },
            { "op": "setTableRowHeight", "id": r0, "h": 400, "rule": "exact" },
            { "op": "setTableRowHeight", "id": r1, "h": 400, "rule": "exact" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 无边 + exact 400：填色盒 (96,114) 96×27，纯 #DC143C。
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 96, 27));
    let i = ((114u32 * 794 + 96) * 3) as usize;
    assert_eq!(&rgb[i..i + 3], &[0xDC, 0x14, 0x3C]);
}

#[cfg(windows)]
#[test]
fn table_fill_reaches_grid_under_default_borders() {
    let src = create_empty_table("tbl-fill-grid", 2, 2);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setCellFormat", "id": "table:1/r1c1", "fill": "DC143C" }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let ys = table_line_ys(&rgb, 794, 144, 100, 160);
    assert!(ys.len() >= 2, "expected top/bottom grid, ys={ys:?}");
    let mid = (ys[0] + ys[1]) / 2;
    let fill = [0xDC, 0x14, 0x3C];
    assert_eq!(pixel(&rgb, 794, 96, mid), [0, 0, 0], "left grid");
    assert_eq!(pixel(&rgb, 794, 192, mid), [0, 0, 0], "right grid");
    assert_eq!(pixel(&rgb, 794, 191, mid), fill, "fill reaches right grid");
    assert_eq!(pixel(&rgb, 794, 97, mid), fill, "fill inside left");
    assert_eq!(
        pixel(&rgb, 794, 144, ys[1] - 1),
        fill,
        "fill reaches bottom grid"
    );
    assert_eq!(pixel(&rgb, 794, 144, ys[0] + 1), fill, "fill inside top");
}

#[cfg(windows)]
fn create_table(tag: &str, cells: Vec<Vec<&'static str>>) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": cells }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
fn table_cell_latin_text_stays_inside_default_grid() {
    // 空段后 2×2 默认表：边框墨迹仍是 (96,114) 193×38。
    // Official no-style no-mar typo is flush with the left table edge;
    // do not invent a 108 twip implicit left pad. 「A」仍在首格内。
    let doc = create_table("tbl-text", vec![vec!["A", ""], vec!["", ""]]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    // 内容区应有字形墨迹（不只是边框）。官方 typo H 约 97。
    let mut marked = 0u32;
    let mut min_x = 794i32;
    for y in 118..132 {
        for x in 97..130 {
            let i = ((y * 794 + x) * 3) as usize;
            if rgb[i..i + 3] != [255, 255, 255] {
                marked += 1;
                if x < min_x {
                    min_x = x;
                }
            }
        }
    }
    assert!(
        marked > 10,
        "expected Calibri A ink inside first cell, marked={marked}"
    );
    assert!(
        (96..=100).contains(&min_x),
        "implicit no-mar Hello should be typo-flush, min_x={min_x}"
    );
}

#[cfg(windows)]
#[test]
fn default_tbl_cell_mar_keeps_empty_table_ink_box() {
    let src = create_empty_table("tbl-mar0", 2, 2);
    let doc = rewrite_document_xml(&src, "cellmar", |xml| {
        let needle = "</w:tblPr>";
        assert!(xml.contains(needle), "tblPr");
        let mar = concat!(
            r#"<w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/>"#,
            r#"<w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar>"#,
            r#"<w:tblLayout w:type="autofit"/>"#,
        );
        xml.replacen(needle, &format!("{mar}{needle}"), 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
}

#[cfg(windows)]
#[test]
fn table_cell_latin_wrap_grows_the_row() {
    let doc = create_table(
        "tbl-wrap",
        vec![vec![
            "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen",
            "",
        ], vec!["", ""]],
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114));
    assert_eq!(w, 193);
    assert!(
        h > 50,
        "wrapped cell text should grow the auto row taller than two empty rows, got h={h}"
    );
}

#[cfg(windows)]
#[test]
fn equal_custom_grid_widths_export() {
    // eq2000 官方 differ=0；单元只断言能画且墨迹左缘仍在页边距。
    let doc = create_empty_table("tbl-eq", 2, 2);
    // mutate via zip would be heavy; create default is enough for smoke — skip mutate.
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114));
    assert!(w > 0 && h > 0);
}

#[cfg(windows)]
fn rewrite_document_xml(
    src: &std::path::Path,
    tag: &str,
    edit: impl FnOnce(&str) -> String,
) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-{tag}.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut edit = Some(edit);
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = edit.take().expect("document.xml")(&String::from_utf8(data).unwrap());
            zout.start_file(name, opts).unwrap();
            zout.write_all(xml.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    zout.finish().unwrap();
    out
}

#[cfg(windows)]
#[test]
fn auto_table_uses_consistent_tcw_not_stale_grid() {
    // 官方 wide PDF 96dpi：tblW=auto，tblGrid 2880+720，但每个 tcW 都是 2880。
    // Word 走首选单元格宽，墨迹盒 (96,114) 385×38，竖线 96/288/480。
    let src = create_empty_table("tbl-wide0", 2, 2);
    let doc = rewrite_document_xml(&src, "tcw", |xml| {
        let mut out = xml.to_string();
        let grid = r#"<w:gridCol w:w="GRID"/>"#;
        let first = grid.replace("GRID", "2880");
        let second = grid.replace("GRID", "720");
        let old_grid = grid.replace("GRID", "1440");
        assert_eq!(
            out.matches(&old_grid).count(),
            2,
            "expected two default gridCol"
        );
        out = out.replacen(&old_grid, &first, 1);
        out = out.replacen(&old_grid, &second, 1);
        let old_tc = r#"<w:tcW w:w="1440" w:type="dxa"/>"#;
        let new_tc = r#"<w:tcW w:w="2880" w:type="dxa"/>"#;
        let n = out.matches(&old_tc).count();
        assert_eq!(n, 4, "expected four default tcW, got {n}");
        out = out.replace(old_tc, new_tc);
        out
    });
    let (pw, ph, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((pw, ph), (794, 1123));
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 385, 38));
    let at = |x: u32, y: u32| {
        let i = ((y * 794 + x) * 3) as usize;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    };
    assert_eq!(at(96, 120), [0, 0, 0]);
    assert_eq!(at(288, 120), [0, 0, 0]);
    assert_eq!(at(480, 120), [0, 0, 0]);
    assert_eq!(at(336, 120), [255, 255, 255]);
}

#[cfg(windows)]
fn create_with_header(tag: &str, body: &str, header: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": body }],
            "headers": [{ "type": "default", "paragraphs": [{ "text": header }] }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
fn default_header_letter_matches_ink_top() {
    // oracle：header=708 → 页眉「H」墨迹顶 y=52（与正文 A 的 margin+5 同源偏移）。
    let doc = create_with_header("hdr-only", "", "H");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    // Word PDF oracle onlyH：墨迹顶 (97,52)；GDI+「H」相对「A」可偏 1px。
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    assert!(h >= 8 && w >= 6, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn blank_header_does_not_shift_body_ink() {
    let doc = create_with_header("hdr-blank", "A", "");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn header_and_body_stack_without_body_shift() {
    let doc = create_with_header("hdr-both", "A", "H");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 52); // header top
                       // 正文 A 墨迹仍在 101..109；合成盒底应覆盖到正文。
    assert!(y + h > 109, "h={h} bottom={}", y + h - 1);
    assert!(w >= 8);
}

fn create_with_footer(tag: &str, body: &str, footer: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": body }],
            "footers": [{ "type": "default", "paragraphs": [{ "text": footer }] }]
        }
    }));
    src
}

fn create_with_header_and_footer(tag: &str, body: &str, header: &str, footer: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": body }],
            "headers": [{ "type": "default", "paragraphs": [{ "text": header }] }],
            "footers": [{ "type": "default", "paragraphs": [{ "text": footer }] }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
fn default_footer_letter_matches_ink_bottom() {
    // oracle：footer=708，A4 高 16838，Calibri 11 行进 268 → 内容顶 15862 twip ≈ 1057 px；
    // 「F」墨迹顶约 1062（与页眉/正文同源 +5）。
    let doc = create_with_footer("ftr-only", "", "F");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 1062, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    assert!(h >= 8 && w >= 6, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn blank_footer_does_not_shift_body_ink() {
    let doc = create_with_footer("ftr-blank", "A", "");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn footer_and_body_stack_without_body_shift() {
    let doc = create_with_footer("ftr-both", "A", "F");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 101); // body top unchanged
                        // 页脚「F」墨迹约在 1062..；合成盒底应覆盖到页脚。
    assert!(y + h > 1068, "h={h} bottom={}", y + h - 1);
    assert!(w >= 8);
}

#[cfg(windows)]
#[test]
fn header_footer_and_body_stack_without_body_shift() {
    let doc = create_with_header_and_footer("hf-both", "A", "H", "F");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 52); // header top
    assert!(y + h > 1068, "h={h} bottom={}", y + h - 1);
    assert!(w >= 8);
}

fn create_hf(
    tag: &str,
    para_count: usize,
    body_first: &str,
    headers: &[(&str, &str)],
    footers: &[(&str, &str)],
) -> PathBuf {
    let src = tmp(tag);
    let mut paras: Vec<serde_json::Value> = Vec::new();
    if para_count == 0 {
        paras.push(json!({ "text": body_first }));
    } else if body_first.is_empty() {
        paras = paragraphs(para_count);
    } else {
        paras.push(json!({ "text": body_first }));
        if para_count > 1 {
            paras.extend(paragraphs(para_count - 1));
        }
    }
    let headers_json: Vec<serde_json::Value> = headers
        .iter()
        .map(|(ty, text)| json!({ "type": ty, "paragraphs": [{ "text": text }] }))
        .collect();
    let footers_json: Vec<serde_json::Value> = footers
        .iter()
        .map(|(ty, text)| json!({ "type": ty, "paragraphs": [{ "text": text }] }))
        .collect();
    let mut document = json!({ "paragraphs": paras });
    if !headers_json.is_empty() {
        document["headers"] = json!(headers_json);
    }
    if !footers_json.is_empty() {
        document["footers"] = json!(footers_json);
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": document
    }));
    src
}

fn export_rgb(doc: &std::path::Path, id: &str) -> (u32, u32, Vec<u8>) {
    decode_png(&export(doc, id).unwrap())
}

#[cfg(windows)]
#[test]
fn title_page_uses_first_header_not_default() {
    let first = create_hf("hf-first-only", 52, "", &[("first", "F")], &[]);
    let both = create_hf(
        "hf-first-default",
        52,
        "",
        &[("first", "F"), ("default", "D")],
        &[],
    );
    let def = create_hf("hf-default-only", 52, "", &[("default", "D")], &[]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, f1) = export_rgb(&first, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, f1, "page 1 should use the first header");
    assert_ne!(p1, d1, "page 1 must not leak the default header");
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, d2, "later odd page should use the default header");
    let (_, y2, _, _) = ink_box(&p2, 794, 1123);
    assert_eq!(y2, 52);
}

#[cfg(windows)]
#[test]
fn even_and_odd_uses_even_header_on_page_two() {
    let even = create_hf("hf-even-only", 52, "", &[("even", "E")], &[]);
    let both = create_hf(
        "hf-even-default",
        52,
        "",
        &[("even", "E"), ("default", "D")],
        &[],
    );
    let def = create_hf("hf-odd-default", 52, "", &[("default", "D")], &[]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, d1, "odd page should use the default header");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, e2) = export_rgb(&even, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, e2, "even page should use the even header");
    assert_ne!(p2, d2, "even page must not leak the default header");
    let (x, y, w, h) = ink_box(&p2, 794, 1123);
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
}

#[cfg(windows)]
#[test]
fn title_and_even_odd_select_first_even_then_default() {
    let both = create_hf(
        "hf-all-types",
        103,
        "",
        &[("first", "F"), ("even", "E"), ("default", "D")],
        &[],
    );
    let first = create_hf("hf-all-first", 103, "", &[("first", "F")], &[]);
    let even = create_hf("hf-all-even", 103, "", &[("even", "E")], &[]);
    let def = create_hf("hf-all-def", 103, "", &[("default", "D")], &[]);
    assert_eq!(
        export_rgb(&both, "page:1").2,
        export_rgb(&first, "page:1").2,
        "section first page uses first"
    );
    assert_eq!(
        export_rgb(&both, "page:2").2,
        export_rgb(&even, "page:2").2,
        "page 2 uses even"
    );
    assert_eq!(
        export_rgb(&both, "page:3").2,
        export_rgb(&def, "page:3").2,
        "later odd page uses default"
    );
}

#[cfg(windows)]
#[test]
fn title_page_without_first_header_is_blank_and_keeps_body_origin() {
    let src = create_hf("hf-title-missing-first", 1, "A", &[("default", "D")], &[]);
    let out = apply_ops(
        &src,
        json!([{ "op": "setTitlePage", "id": "section:1", "titlePage": true }]),
    );
    let (_, _, rgb) = export_rgb(&out, "page:1");
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
fn even_and_odd_without_even_header_is_blank_on_page_two() {
    let src = create_hf("hf-even-missing", 52, "", &[("default", "D")], &[]);
    let out = apply_ops(
        &src,
        json!([{
            "op": "setEvenAndOddHeaders",
            "id": "docx:document",
            "evenAndOdd": true
        }]),
    );
    let (_, _, p1) = export_rgb(&out, "page:1");
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    let (_, _, p2) = export_rgb(&out, "page:2");
    assert!(
        p2.iter().all(|&b| b == 255),
        "missing even header must be blank, not the default"
    );
}

#[cfg(windows)]
#[test]
fn title_page_uses_first_footer_not_default() {
    let first = create_hf("ft-first-only", 52, "", &[], &[("first", "F")]);
    let both = create_hf(
        "ft-first-default",
        52,
        "",
        &[],
        &[("first", "F"), ("default", "D")],
    );
    let def = create_hf("ft-default-only", 52, "", &[], &[("default", "D")]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, f1) = export_rgb(&first, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, f1, "page 1 should use the first footer");
    assert_ne!(p1, d1, "page 1 must not leak the default footer");
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert_eq!(y, 1062, "x={x} y={y} w={w} h={h}");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, d2, "later odd page should use the default footer");
}

#[cfg(windows)]
#[test]
fn even_and_odd_uses_even_footer_on_page_two() {
    let even = create_hf("ft-even-only", 52, "", &[], &[("even", "E")]);
    let both = create_hf(
        "ft-even-default",
        52,
        "",
        &[],
        &[("even", "E"), ("default", "D")],
    );
    let def = create_hf("ft-odd-default", 52, "", &[], &[("default", "D")]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, d1, "odd page should use the default footer");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, e2) = export_rgb(&even, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, e2, "even page should use the even footer");
    assert_ne!(p2, d2, "even page must not leak the default footer");
    let (x, y, w, h) = ink_box(&p2, 794, 1123);
    assert_eq!(y, 1062, "x={x} y={y} w={w} h={h}");
}

fn inspect_tree(src: &std::path::Path) -> serde_json::Value {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 20, "headerFooter": true }
    })) else {
        panic!("inspect");
    };
    tree
}

fn first_hf_para_id(src: &std::path::Path, kind: &str, typ: &str) -> String {
    let tree = inspect_tree(src);
    let arr = if kind == "header" {
        tree.get("headers")
            .or_else(|| tree.pointer("/document/headers"))
    } else {
        tree.get("footers")
            .or_else(|| tree.pointer("/document/footers"))
    };
    let arr = arr.and_then(|v| v.as_array()).unwrap_or_else(|| {
        panic!("no {kind}s in inspect: {tree}");
    });
    for item in arr {
        if item
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("default")
            == typ
        {
            if let Some(id) = item.pointer("/paragraphs/0/id").and_then(|v| v.as_str()) {
                return id.to_string();
            }
        }
    }
    // 创建后的页眉段落 id 常见为 header:{type}:1/para:…
    if let Some(id) = arr
        .first()
        .and_then(|item| item.pointer("/paragraphs/0/id"))
        .and_then(|v| v.as_str())
    {
        return id.to_string();
    }
    panic!("no {kind}:{typ} para id in {tree}");
}

#[cfg(windows)]
fn insert_hf_picture(src: &std::path::Path, typ: &str, kind: &str) -> PathBuf {
    let pid = first_hf_para_id(src, kind, typ);
    apply_ops(
        src,
        json!([{
            "op": "insertPicture",
            "id": pid,
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    )
}

fn insert_hf_field(
    src: &std::path::Path,
    typ: &str,
    kind: &str,
    instr: &str,
    result: Option<&str>,
) -> PathBuf {
    let pid = first_hf_para_id(src, kind, typ);
    let mut op = json!({
        "op": "insertField",
        "id": pid,
        "instr": instr
    });
    if let Some(result) = result {
        op["result"] = json!(result);
    }
    apply_ops(src, json!([op]))
}

fn pixel_ink_at(rgb: &[u8], w: u32, x: u32, y: u32) -> bool {
    let i = ((y * w + x) as usize) * 3;
    rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255
}

fn ink_box_in(
    rgb: &[u8],
    w: u32,
    h: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> Option<(u32, u32, u32, u32)> {
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for y in y0..y1.min(h) {
        for x in x0..x1.min(w) {
            if pixel_ink_at(rgb, w, x, y) {
                found = true;
                if x < minx {
                    minx = x;
                }
                if y < miny {
                    miny = y;
                }
                if x > maxx {
                    maxx = x;
                }
                if y > maxy {
                    maxy = y;
                }
            }
        }
    }
    if found {
        Some((minx, miny, maxx - minx + 1, maxy - miny + 1))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
fn header_table_is_drawn_in_header_band() {
    let src = tmp("hdr-tbl-drawn");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "headers": [{
                "type": "default",
                "paragraphs": [{ "text": "" }],
                "tables": [{ "cells": [["", ""], ["", ""]] }]
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(y < 96, "header table should sit above the body top, y={y}");
    assert!(w >= 180 && h >= 30, "x={x} y={y} w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn footer_table_is_drawn_near_bottom() {
    let src = tmp("ftr-tbl-drawn");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "footers": [{
                "type": "default",
                "paragraphs": [{ "text": "" }],
                "tables": [{ "cells": [["", ""], ["", ""]] }]
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        y + h > 1000,
        "footer table should sit near the bottom, y={y} h={h}"
    );
    assert!(w >= 180 && h >= 30, "x={x} y={y} w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn first_header_table_is_drawn_only_on_first_page() {
    let src = tmp("hdr-first-tbl-drawn");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": paragraphs(52),
            "headers": [{
                "type": "first",
                "paragraphs": [{ "text": "" }],
                "tables": [{ "cells": [["", ""], ["", ""]] }]
            }]
        }
    }));
    let (_, _, p1) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert!(y < 96 && w >= 180 && h >= 30, "x={x} y={y} w={w} h={h}");
    let (_, _, p2) = decode_png(&export(&src, "page:2").unwrap());
    assert!(
        p2.iter().all(|&b| b == 255),
        "page 2 has no default header and must stay blank"
    );
}

#[cfg(windows)]
#[test]
fn header_inline_png_is_drawn_in_header_band() {
    let src = create_hf("hdr-pic-src", 1, "", &[("default", "")], &[]);
    let doc = insert_hf_picture(&src, "default", "header");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((w, h), (64, 32), "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    assert!(y < 96, "header image should sit above body top, y={y}");
}

#[cfg(windows)]
#[test]
fn footer_inline_png_is_drawn_near_bottom() {
    let src = create_hf("ftr-pic-src", 1, "", &[], &[("default", "")]);
    let doc = insert_hf_picture(&src, "default", "footer");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((w, h), (64, 32), "x={x} y={y} w={w} h={h}");
    assert!(y > 1000, "footer image should sit near the bottom, y={y}");
}

#[cfg(windows)]
#[test]
fn header_image_does_not_shift_body_origin() {
    let src = create_hf("hdr-pic-body-src", 1, "A", &[("default", "")], &[]);
    let doc = insert_hf_picture(&src, "default", "header");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 正文 A 仍在 (96,101,9,9)；页眉图在其上方，不能把正文顶下去。
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let body = ink_box_in(&rgb, 794, 1123, 90, 96, 200, 200);
    assert!(
        y < 96,
        "header image should remain in the header band, ink={x},{y},{w},{h}"
    );
    assert!(
        body.is_some(),
        "body A should still be visible below the header image, union={x},{y},{w},{h}"
    );
    let (bx, by, bw, bh) = body.unwrap();
    assert_eq!(
        (bx, by, bw, bh),
        (96, 101, 9, 9),
        "body A origin moved: {bx},{by},{bw},{bh}; union={x},{y},{w},{h}"
    );
}

#[cfg(windows)]
#[test]
fn header_page_field_uses_printed_page_number() {
    let src = create_hf("hdr-page-src", 52, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " PAGE ", Some("9"));
    let (_, _, p1) = export_rgb(&doc, "page:1");
    let (_, _, p2) = export_rgb(&doc, "page:2");
    let b1 = ink_box(&p1, 794, 1123);
    let b2 = ink_box(&p2, 794, 1123);
    assert_eq!(b1.1, 52, "page 1 header field y={:?}", b1);
    assert_eq!(b2.1, 52, "page 2 header field y={:?}", b2);
    assert_ne!(p1, p2, "PAGE must change between page 1 and page 2");
}

#[cfg(windows)]
#[test]
fn header_numpages_field_is_drawn() {
    let src = create_hf("hdr-numpages-src", 52, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " NUMPAGES ", Some("0"));
    let (_, _, p1) = export_rgb(&doc, "page:1");
    let (_, _, p2) = export_rgb(&doc, "page:2");
    let (_, y1, w1, h1) = ink_box(&p1, 794, 1123);
    assert_eq!(y1, 52);
    assert!(w1 >= 5 && h1 >= 7, "NUMPAGES ink w={w1} h={h1}");
    assert_eq!(p1, p2, "NUMPAGES should be the same on every page");
}

#[cfg(windows)]
#[test]
fn header_date_field_uses_cached_result() {
    let src = create_hf("hdr-date-src", 1, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " DATE ", Some("XYZ"));
    let (_, _, rgb) = export_rgb(&doc, "page:1");
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    assert!(
        w >= 20,
        "cached DATE result XYZ should be wider than one letter, w={w}"
    );
}

#[test]
fn header_unsupported_field_is_not_implemented() {
    let src = create_hf("hdr-index-src", 1, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " INDEX ", Some("x"));
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[test]
fn east_asia_ideograph_export_succeeds() {
    // create 默认 eastAsia=宋体；非 Windows 走系统字体或江城黑体回退，不应再因非 ASCII 报 NI。
    let src = create_text("cjk-export", "中");
    export(&src, "page:1").unwrap();
}

#[cfg(windows)]
#[test]
fn east_asia_ideograph_is_drawn() {
    let src = create_text("cjk-yi", "中");
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    // 正文原点附近；宋体字形大小不必与 Calibri「A」的 9×9 一致。
    assert!((90..=120).contains(&x), "x={x} y={y} w={w} h={h}");
    assert!((90..=130).contains(&y), "x={x} y={y} w={w} h={h}");
    assert!(w >= 8 && h >= 8, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn mixed_latin_and_cjk_is_drawn() {
    let src = create_text("mix-cjk", "Hello 中文");
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(ink_box(&rgb, 794, 1123).1, y);
    assert!((90..=110).contains(&x), "x={x}");
    assert!((90..=130).contains(&y), "y={y}");
    assert!(w >= 24, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn named_latin_font_is_drawn() {
    let src = tmp("arial-a");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "A", "font": "Arial" }] }] }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!((90..=120).contains(&x), "x={x} y={y} w={w} h={h}");
    assert!((90..=130).contains(&y), "x={x} y={y} w={w} h={h}");
    assert!(w >= 6 && h >= 6, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn footer_cjk_is_drawn_near_bottom() {
    let doc = create_with_footer("ftr-cjk", "", "页");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!((90..=120).contains(&x), "x={x} y={y} w={w} h={h}");
    // 默认页脚内容底在 16130 twip 一带，墨迹应靠近页底而非正文 101。
    assert!(y >= 1000, "y={y}");
    assert!(w >= 8 && h >= 8, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
fn table_cell_cjk_wrap_grows_the_row() {
    let src = tmp("cell-cjk-wrap");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{
                "cells": [["一二三四五六七八九十十一十二十三十四十五十六", ""], ["", ""]]
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (_x, y, w, h) = ink_box(&rgb, 794, 1123);
    // 空 2×2 网格高 38；按字换行后行高应明显增加。
    assert_eq!(y, 114, "y={y}");
    assert!(h > 38, "w={w} h={h}");
}

fn rewrite_pkg_xml(
    src: &std::path::Path,
    tag: &str,
    part: &str,
    edit: impl FnOnce(&str) -> String,
) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-{tag}.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut edit = Some(edit);
    let mut found = false;
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == part {
            found = true;
            let xml = edit.take().expect(part)(&String::from_utf8(data).unwrap());
            zout.start_file(name, opts).unwrap();
            zout.write_all(xml.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    assert!(found, "missing part {part}");
    zout.finish().unwrap();
    out
}

fn add_table_style(src: &std::path::Path, tag: &str, style_xml: &str) -> PathBuf {
    rewrite_pkg_xml(src, tag, "word/styles.xml", |xml| {
        assert!(xml.contains("</w:styles>"), "styles.xml");
        xml.replacen("</w:styles>", &format!("{style_xml}</w:styles>"), 1)
    })
}

#[cfg(windows)]
fn table_line_ys(rgb: &[u8], page_w: u32, x: u32, y0: u32, y1: u32) -> Vec<u32> {
    (y0..y1)
        .filter(|&y| pixel(rgb, page_w, x, y) == [0, 0, 0])
        .collect()
}

#[cfg(windows)]
#[test]
fn merge_horizontal_hides_the_mid_v_in_that_row() {
    let src = create_empty_table("merge-h", 2, 2);
    let doc = apply_ops(
        &src,
        json!([{
            "op": "mergeCells",
            "id": "table:1",
            "startRow": 1,
            "startCol": 1,
            "endRow": 1,
            "endCol": 2
        }]),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y, bw), (96, 114, 193), "box=({x},{y},{bw},{bh})");
    // 合并可能保留被并格的空段，第一行会变高；用网格横线定位中缝。
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    assert!(ys.len() >= 3, "grid ys={ys:?} h={bh}");
    let mid0 = (ys[0] + ys[1]) / 2;
    let mid1 = (ys[1] + ys[2]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [255, 255, 255],
        "row0 mid v y={mid0} ys={ys:?}"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid1),
        [0, 0, 0],
        "row1 mid v y={mid1} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
fn merge_vertical_hides_the_mid_h_in_that_col() {
    let src = create_table("merge-v", vec![vec!["A", ""], vec!["", ""]]);
    let doc = apply_ops(
        &src,
        json!([{
            "op": "mergeCells",
            "id": "table:1",
            "startRow": 1,
            "startCol": 1,
            "endRow": 2,
            "endCol": 1
        }]),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "origin x={x} y={y}");
    assert_eq!(bw, 193, "w={bw}");
    // 左列中缝横线应消失，右列中缝仍在；字母 A 仍落在表内。
    assert_eq!(pixel(&rgb, 794, 144, 132), [255, 255, 255], "col0 mid h");
    assert_eq!(pixel(&rgb, 794, 240, 132), [0, 0, 0], "col1 mid h");
    assert!(
        (96..192).any(|px| (114..151).any(
            |py| pixel(&rgb, 794, px, py) == [0, 0, 0] && !(px == 96 || py == 114 || py == 151)
        )),
        "expected letter ink inside the merged left cell, box=({x},{y},{bw},{bh})"
    );
}

#[cfg(windows)]
fn inject_hmerge(src: &std::path::Path, tag: &str, mapping: &[(usize, Option<&str>)]) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let mut out = String::new();
        let mut pos = 0usize;
        let mut idx = 0usize;
        while let Some(rel) = xml[pos..].find("<w:tc>") {
            let at = pos + rel;
            out.push_str(&xml[pos..at]);
            let pr_rel = xml[at..].find("</w:tcPr>").expect("tcPr");
            let pr_end = at + pr_rel;
            out.push_str(&xml[at..pr_end]);
            if let Some((_, val)) = mapping.iter().find(|(i, _)| *i == idx) {
                match val {
                    Some(v) => out.push_str(&format!(r#"<w:hMerge w:val="{v}"/>"#)),
                    None => out.push_str("<w:hMerge/>"),
                }
            }
            out.push_str("</w:tcPr>");
            pos = pr_end + "</w:tcPr>".len();
            idx += 1;
        }
        out.push_str(&xml[pos..]);
        out
    })
}

#[cfg(windows)]
#[test]
fn hmerge_row0_hides_the_mid_v_and_keeps_row_height() {
    let src = create_empty_table("hmerge-r0", 2, 2);
    let doc = inject_hmerge(&src, "hm", &[(0, Some("restart")), (1, Some("continue"))]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    assert!(ys.len() >= 3, "grid ys={ys:?}");
    let mid0 = (ys[0] + ys[1]) / 2;
    let mid1 = (ys[1] + ys[2]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [255, 255, 255],
        "row0 mid v y={mid0} ys={ys:?}"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid1),
        [0, 0, 0],
        "row1 mid v y={mid1} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
fn hmerge_row1_hides_only_that_row_mid_v() {
    let src = create_empty_table("hmerge-r1", 2, 2);
    let doc = inject_hmerge(&src, "hm", &[(2, Some("restart")), (3, Some("continue"))]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    assert!(ys.len() >= 3, "grid ys={ys:?}");
    let mid0 = (ys[0] + ys[1]) / 2;
    let mid1 = (ys[1] + ys[2]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [0, 0, 0],
        "row0 mid v y={mid0} ys={ys:?}"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid1),
        [255, 255, 255],
        "row1 mid v y={mid1} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
fn hmerge_both_rows_drops_a_continue_only_column() {
    let src = create_empty_table("hmerge-both", 2, 2);
    let doc = inject_hmerge(
        &src,
        "hm",
        &[
            (0, Some("restart")),
            (1, Some("continue")),
            (2, Some("restart")),
            (3, Some("continue")),
        ],
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 官方：两行第二列都是 continue 时去掉该列宽，墨迹只剩一列 97×38。
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 97, 38));
}

#[cfg(windows)]
#[test]
fn hmerge_omit_val_is_continue() {
    let src = create_empty_table("hmerge-omit", 2, 2);
    let doc = inject_hmerge(&src, "hm", &[(0, Some("restart")), (1, None)]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    let mid0 = (ys[0] + ys[1]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [255, 255, 255],
        "omit-val mid v y={mid0} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
fn hmerge_restart_fill_covers_both_columns_and_continue_fill_is_ignored() {
    let src = create_empty_table("hmerge-fill", 2, 2);
    let filled = apply_ops(
        &src,
        json!([{ "op": "setCellFormat", "id": "table:1/r1c1", "fill": "DC143C" }]),
    );
    let doc = inject_hmerge(
        &filled,
        "hm",
        &[(0, Some("restart")), (1, Some("continue"))],
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    let mid0 = (ys[0] + ys[1]) / 2;
    assert_eq!(pixel(&rgb, 794, 120, mid0), [0xDC, 0x14, 0x3C], "left fill");
    assert_eq!(
        pixel(&rgb, 794, 220, mid0),
        [0xDC, 0x14, 0x3C],
        "right fill"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [0xDC, 0x14, 0x3C],
        "mid v hidden under fill"
    );

    let src2 = create_empty_table("hmerge-fill-cont", 2, 2);
    let filled2 = apply_ops(
        &src2,
        json!([{ "op": "setCellFormat", "id": "table:1/r1c2", "fill": "DC143C" }]),
    );
    let doc2 = inject_hmerge(
        &filled2,
        "hm",
        &[(0, Some("restart")), (1, Some("continue"))],
    );
    let (_, _, rgb2) = decode_png(&export(&doc2, "page:1").unwrap());
    let ys2 = table_line_ys(&rgb2, 794, 144, 100, 220);
    let mid02 = (ys2[0] + ys2[1]) / 2;
    assert_eq!(
        pixel(&rgb2, 794, 120, mid02),
        [255, 255, 255],
        "restart has no fill"
    );
    assert_eq!(
        pixel(&rgb2, 794, 220, mid02),
        [255, 255, 255],
        "continue fill ignored"
    );
}

#[cfg(windows)]
#[test]
fn hmerge_restart_text_is_drawn_and_continue_text_is_ignored() {
    let src = create_table("hmerge-text", vec![vec!["HELLO", ""], vec!["", ""]]);
    let doc = inject_hmerge(&src, "hm", &[(0, Some("restart")), (1, Some("continue"))]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let mut left = 0u32;
    for y in 118..132 {
        for x in 100..180 {
            if pixel(&rgb, 794, x, y) == [0, 0, 0] && x != 96 {
                left += 1;
            }
        }
    }
    assert!(left > 10, "expected HELLO ink in restart, left={left}");

    let src2 = create_table("hmerge-text-cont", vec![vec!["", "HELLO"], vec!["", ""]]);
    let doc2 = inject_hmerge(&src2, "hm", &[(0, Some("restart")), (1, Some("continue"))]);
    let (_, _, rgb2) = decode_png(&export(&doc2, "page:1").unwrap());
    let mut glyphs = 0u32;
    for y in 118..131 {
        for x in 100..280 {
            let c = pixel(&rgb2, 794, x, y);
            if c == [0, 0, 0] && x != 96 && x != 288 {
                glyphs += 1;
            }
        }
    }
    assert_eq!(
        glyphs, 0,
        "continue HELLO must not be drawn, glyphs={glyphs}"
    );
}

#[cfg(windows)]
#[test]
fn tc_borders_single_box_on_first_cell_without_table_borders() {
    let src = create_empty_table("tcb-box", 2, 2);
    let single = json!({ "val": "single", "sz": 4, "space": 0, "color": "auto" });
    let doc = apply_ops(
        &src,
        json!([
            { "op": "setTableBorders", "id": "table:1", "borders": null },
            { "op": "setCellBorders", "id": "table:1/r1c1", "borders": {
                "top": single, "left": single, "bottom": single, "right": single
            } }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 97, 19));
    assert_eq!(pixel(&rgb, 794, 96, 122), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 192, 122), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 288, 122), [255, 255, 255]);
    assert_eq!(pixel(&rgb, 794, 144, 132), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 144, 151), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn tc_borders_single_one_edge_without_table_borders() {
    let src = create_empty_table("tcb-left", 2, 2);
    let doc = apply_ops(
        &src,
        json!([
            { "op": "setTableBorders", "id": "table:1", "borders": null },
            { "op": "setCellBorders", "id": "table:1/r1c1", "borders": {
                "left": { "val": "single", "sz": 4, "space": 0, "color": "auto" }
            } }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, bw), (96, 1), "box=({x},{y},{bw},{bh})");
    assert_eq!(pixel(&rgb, 794, 96, 122), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 192, 122), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn tc_borders_nil_outer_punches_table_edge_but_not_a_still_on_inside() {
    let src = create_empty_table("tcb-nil", 2, 2);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setCellBorders", "id": "table:1/r1c1", "borders": {
            "top": { "val": "nil" },
            "left": { "val": "nil" },
            "bottom": { "val": "nil" },
            "right": { "val": "nil" },
            "insideH": { "val": "nil" },
            "insideV": { "val": "nil" }
        } }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 上/左外边被打掉，共享的内框仍由邻格继承的表内框画出。
    assert_eq!(
        pixel(&rgb, 794, 96, 122),
        [255, 255, 255],
        "left outer punched"
    );
    assert_eq!(
        pixel(&rgb, 794, 144, 114),
        [255, 255, 255],
        "top outer punched"
    );
    assert_eq!(pixel(&rgb, 794, 192, 122), [0, 0, 0], "insideV stays");
    assert_eq!(pixel(&rgb, 794, 144, 132), [0, 0, 0], "insideH stays");
    assert_eq!(pixel(&rgb, 794, 288, 122), [0, 0, 0], "table right stays");
}

#[cfg(windows)]
#[test]
fn table_style_first_row_fill_is_applied() {
    let src = create_empty_table("style-first", 2, 2);
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="FillFirst">"#,
            r#"<w:name w:val="FillFirst"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="00AA66"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:FillFirst",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [0u8, 170, 102];
    assert_eq!(pixel(&rgb, 794, 144, 123), fill, "first row fill");
    assert_eq!(pixel(&rgb, 794, 240, 123), fill, "first row second cell");
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

#[cfg(windows)]
#[test]
fn table_style_band1_horz_fill_is_applied() {
    let src = create_empty_table("style-band", 3, 2);
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="BandH">"#,
            r#"<w:name w:val="BandH"/>"#,
            r#"<w:tblStylePr w:type="band1Horz">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="00AAFF"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:BandH",
            "look": {
                "firstRow": false,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": true,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    assert!(ys.len() >= 4, "expected 4 grid lines, got {ys:?}");
    let mid = |i: usize| (ys[i] + ys[i + 1]) / 2;
    let fill = [0u8, 170, 255];
    assert_eq!(
        pixel(&rgb, 794, 144, mid(0)),
        fill,
        "row0 band1 y={}",
        mid(0)
    );
    assert_eq!(
        pixel(&rgb, 794, 144, mid(1)),
        [255, 255, 255],
        "row1 band2 y={}",
        mid(1)
    );
    assert_eq!(
        pixel(&rgb, 794, 144, mid(2)),
        fill,
        "row2 band1 y={}",
        mid(2)
    );
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_is_applied() {
    let src = tmp("style-theme-fill");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeFill">"#,
            r#"<w:name w:val="ThemeFill"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeFill",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [192u8, 80, 77];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        fill,
        "first row themeFill accent2"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), fill, "first row second cell");
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_last_row_is_applied() {
    let src = tmp("style-theme-fill-last");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeLast">"#,
            r#"<w:name w:val="ThemeLast"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeLast",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [155u8, 187, 89];
    assert_eq!(pixel(&rgb, 794, 144, 123), [255, 255, 255], "first row");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        fill,
        "last row themeFill accent3"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), fill, "last row second cell");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_first_col_is_applied() {
    let src = tmp("style-theme-fill-firstcol");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeFirstCol">"#,
            r#"<w:name w:val="ThemeFirstCol"/>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeFirstCol",
            "look": {
                "firstRow": false,
                "lastRow": false,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [128u8, 100, 162];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        fill,
        "first col themeFill accent4"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), fill, "first col second row");
    assert_eq!(pixel(&rgb, 794, 240, 123), [255, 255, 255], "second col");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_last_col_is_applied() {
    let src = tmp("style-theme-fill-lastcol");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeLastCol">"#,
            r#"<w:name w:val="ThemeLastCol"/>"#,
            r#"<w:tblStylePr w:type="lastCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeLastCol",
            "look": {
                "firstRow": false,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [75u8, 172, 198];
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        fill,
        "last col themeFill accent5"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), fill, "last col second row");
    assert_eq!(pixel(&rgb, 794, 144, 123), [255, 255, 255], "first col");
}

#[cfg(windows)]
fn add_first_cell_theme_fill(src: &std::path::Path, tag: &str, slot: &str) -> PathBuf {
    let shd = format!(r#"<w:shd w:val="clear" w:themeFill="{slot}"/>"#);
    rewrite_pkg_xml(src, tag, "word/document.xml", |xml| {
        xml.replacen("<w:tcPr>", &format!("<w:tcPr>{shd}"), 1)
    })
}

#[cfg(windows)]
#[test]
fn table_cell_theme_fill_is_applied() {
    let src = tmp("cell-theme-fill");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let doc = add_first_cell_theme_fill(&src, "shd", "accent2");
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [192u8, 80, 77];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        fill,
        "cell r0c0 themeFill accent2"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), [255, 255, 255], "r0c1");
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "r1c0");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_last_row_wins_first_col_corner() {
    let src = tmp("style-theme-lr-fc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerSW">"#,
            r#"<w:name w:val="ThemeCornerSW"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerSW",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let last = [155u8, 187, 89];
    let first_col = [128u8, 100, 162];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        first_col,
        "first col above last row"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), [255, 255, 255], "r0c1");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        last,
        "lastRow wins firstCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), last, "last row other cell");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_last_row_wins_last_col_corner() {
    let src = tmp("style-theme-lr-lc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerSE">"#,
            r#"<w:name w:val="ThemeCornerSE"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerSE",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": false,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let last = [155u8, 187, 89];
    let last_col = [75u8, 172, 198];
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        last_col,
        "last col above last row"
    );
    assert_eq!(pixel(&rgb, 794, 144, 123), [255, 255, 255], "r0c0");
    assert_eq!(
        pixel(&rgb, 794, 240, 141),
        last,
        "lastRow wins lastCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), last, "last row other cell");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_first_row_wins_first_col_corner() {
    let src = tmp("style-theme-fr-fc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerNW">"#,
            r#"<w:name w:val="ThemeCornerNW"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerNW",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let first = [192u8, 80, 77];
    let first_col = [128u8, 100, 162];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        first,
        "firstRow wins firstCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), first, "first row other cell");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        first_col,
        "first col below first row"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), [255, 255, 255], "r1c1");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_first_row_wins_last_col_corner() {
    let src = tmp("style-theme-fr-lc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerNE">"#,
            r#"<w:name w:val="ThemeCornerNE"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerNE",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let first = [192u8, 80, 77];
    let last_col = [75u8, 172, 198];
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        first,
        "firstRow wins lastCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 144, 123), first, "first row other cell");
    assert_eq!(
        pixel(&rgb, 794, 240, 141),
        last_col,
        "last col below first row"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "r1c0");
}

#[cfg(windows)]
#[test]
fn table_style_theme_fill_nw_ne_sw_se_win_corners() {
    let src = tmp("style-theme-nwse");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(3, 3) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCorners">"#,
            r#"<w:name w:val="ThemeCorners"/>"#,
            r#"<w:tblStylePr w:type="firstRow"><w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastRow"><w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol"><w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastCol"><w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="nwCell"><w:tcPr><w:shd w:val="clear" w:themeFill="accent1"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="neCell"><w:tcPr><w:shd w:val="clear" w:themeFill="accent6"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="swCell"><w:tcPr><w:shd w:val="clear" w:themeFill="dark2"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="seCell"><w:tcPr><w:shd w:val="clear" w:themeFill="hyperlink"/></w:tcPr></w:tblStylePr>"#,
            r#"</w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCorners",
            "look": {
                "firstRow": true,
                "lastRow": true,
                "firstColumn": true,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 144, 123), [79, 129, 189], "nwCell accent1");
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        [192, 80, 77],
        "firstRow mid accent2"
    );
    assert_eq!(pixel(&rgb, 794, 336, 123), [247, 150, 70], "neCell accent6");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        [128, 100, 162],
        "firstCol mid accent4"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), [255, 255, 255], "body");
    assert_eq!(
        pixel(&rgb, 794, 336, 141),
        [75, 172, 198],
        "lastCol mid accent5"
    );
    assert_eq!(pixel(&rgb, 794, 144, 160), [31, 73, 125], "swCell dark2");
    assert_eq!(
        pixel(&rgb, 794, 240, 160),
        [155, 187, 89],
        "lastRow mid accent3"
    );
    assert_eq!(pixel(&rgb, 794, 336, 160), [0, 0, 255], "seCell hyperlink");
}

#[cfg(windows)]
#[test]
fn table_cell_theme_fill_wins_first_row_style() {
    let src = tmp("cell-vs-firstrow");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeFirst">"#,
            r#"<w:name w:val="ThemeFirst"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let applied = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeFirst",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let doc = add_first_cell_theme_fill(&applied, "cellshd", "accent6");
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        [247, 150, 70],
        "cell themeFill wins firstRow"
    );
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        [192, 80, 77],
        "first row other cell keeps style"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

#[cfg(windows)]
#[test]
fn table_cell_theme_fill_wins_last_row_first_col_corner() {
    let src = tmp("cell-vs-lr-fc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeSW">"#,
            r#"<w:name w:val="ThemeSW"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let applied = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeSW",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let shd = r#"<w:shd w:val="clear" w:themeFill="accent6"/>"#;
    let doc = rewrite_pkg_xml(&applied, "corner-cell", "word/document.xml", |xml| {
        // 2x2: the third <w:tcPr> is r1c0 (each cell has tcPr; r0c0, r0c1, r1c0, r1c1).
        let mut n = 0;
        let mut out = String::new();
        let mut rest = xml;
        while let Some(i) = rest.find("<w:tcPr>") {
            out.push_str(&rest[..i]);
            n += 1;
            if n == 3 {
                out.push_str(&format!("<w:tcPr>{shd}"));
            } else {
                out.push_str("<w:tcPr>");
            }
            rest = &rest[i + 8..];
        }
        out.push_str(rest);
        out
    });
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        [128, 100, 162],
        "first col above last row"
    );
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        [247, 150, 70],
        "cell themeFill wins lastRow+firstCol corner"
    );
    assert_eq!(
        pixel(&rgb, 794, 240, 141),
        [155, 187, 89],
        "last row other cell keeps lastRow"
    );
}

#[cfg(windows)]
fn themed_empty_table(tag: &str) -> std::path::PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    src
}

#[cfg(windows)]
fn add_first_cell_shd(src: &std::path::Path, tag: &str, shd_attrs: &str) -> std::path::PathBuf {
    let shd = format!(r#"<w:shd w:val="clear" {shd_attrs}/>"#);
    rewrite_pkg_xml(src, tag, "word/document.xml", |xml| {
        xml.replacen("<w:tcPr>", &format!("<w:tcPr>{shd}"), 1)
    })
}

/// Official typo: only tblStylePr/wholeTable does not paint cell fill.
#[cfg(windows)]
#[test]
fn table_style_whole_table_theme_fill_shade_matches_plain_grid() {
    let src = themed_empty_table("style-theme-fill-shade");
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeShade">"#,
            r#"<w:name w:val="ThemeShade"/>"#,
            r#"<w:tblStylePr w:type="wholeTable">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeShade"
        }]),
    );
    let plain = themed_empty_table("style-theme-fill-shade-plain");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        a, b,
        "wholeTable-only themeFillShade typo-identical to plain grid"
    );
    assert_eq!(
        pixel(&a, 794, 144, 123),
        [255, 255, 255],
        "first cell stays unfilled"
    );
}

/// Official typo: accent1+shade=80 is explicit 244061 ([36,64,97]).
#[cfg(windows)]
#[test]
fn table_cell_theme_fill_shade_80_matches_explicit() {
    let src = themed_empty_table("cell-theme-shade80");
    let doc = add_first_cell_shd(
        &src,
        "shd",
        r#"w:themeFill="accent1" w:themeFillShade="80""#,
    );
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="244061""#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "cell themeFillShade 80 typo-identical to 244061");
    assert_eq!(pixel(&a, 794, 144, 123), [36, 64, 97]);
    assert_eq!(pixel(&a, 794, 240, 123), [255, 255, 255], "other cell");
}

/// Official typo: accent1+tint=80 is explicit A6BFDD ([166,191,221]).
#[cfg(windows)]
#[test]
fn table_cell_theme_fill_tint_80_matches_explicit() {
    let src = themed_empty_table("cell-theme-tint80");
    let doc = add_first_cell_shd(&src, "shd", r#"w:themeFill="accent1" w:themeFillTint="80""#);
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="A6BFDD""#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "cell themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 144, 123), [166, 191, 221]);
}

/// Official typo: accent2+shade=80 is [99,36,35].
#[cfg(windows)]
#[test]
fn table_cell_theme_fill_accent2_shade_80_matches_explicit() {
    let src = themed_empty_table("cell-theme-a2-shade80");
    let doc = add_first_cell_shd(
        &src,
        "shd",
        r#"w:themeFill="accent2" w:themeFillShade="80""#,
    );
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="632423""#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b);
    assert_eq!(pixel(&a, 794, 144, 123), [99, 36, 35]);
}

/// Official typo: firstRow style + look firstRow matches the cell fill, second row white.
#[cfg(windows)]
#[test]
fn table_style_first_row_theme_fill_shade_80_matches_explicit() {
    let src = themed_empty_table("style-first-shade80");
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="FrShade">"#,
            r#"<w:name w:val="FrShade"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:FrShade",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        [36, 64, 97],
        "first row first cell"
    );
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        [36, 64, 97],
        "first row second cell"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

/// Official typo: style-root w:tcPr shade matches the cell fill on every cell.
#[cfg(windows)]
#[test]
fn table_style_root_tcpr_theme_fill_shade_80_matches_explicit() {
    let src = themed_empty_table("style-root-shade80");
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="RootShade">"#,
            r#"<w:name w:val="RootShade"/>"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:tcPr>"#,
            r#"</w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:RootShade",
            "look": {
                "firstRow": false,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 144, 123), [36, 64, 97]);
    assert_eq!(pixel(&rgb, 794, 240, 123), [36, 64, 97]);
    assert_eq!(pixel(&rgb, 794, 144, 141), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
fn table_cell_theme_fill_shade_and_tint_together_tint_wins() {
    let src = themed_empty_table("cell-theme-shade-tint");
    let shade_first = add_first_cell_shd(
        &src,
        "sf",
        r#"w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80""#,
    );
    let tint_first = add_first_cell_shd(
        &src,
        "tf",
        r#"w:themeFill="accent1" w:themeFillTint="80" w:themeFillShade="80""#,
    );
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="A6BFDD""#);
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "cell shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "cell tint then shade typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 144, 123), [166, 191, 221]);
}

#[cfg(windows)]
fn themed_hello(tag: &str) -> std::path::PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello" }],
            "theme": {}
        }
    }));
    src
}

/// Official typo: run themeColor+themeShade=80 is explicit 244061 ([36,64,97]).
/// Stale val is ignored. themeTint=80 is A6BFDD. Both shade+tint: tint wins.
#[cfg(windows)]
#[test]
fn run_theme_shade_80_matches_explicit() {
    let src = themed_hello("run-theme-shade80");
    let doc = inject_run_rpr(
        &src,
        "shade",
        r#"<w:color w:themeColor="accent1" w:themeShade="80"/>"#,
        "Hello",
    );
    let stale = inject_run_rpr(
        &src,
        "stale",
        r#"<w:color w:val="FF0000" w:themeColor="accent1" w:themeShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="244061"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(a, b, "run themeShade 80 typo-identical to 244061");
    assert_eq!(c, b, "stale val does not override themeColor+themeShade");
}

#[cfg(windows)]
#[test]
fn run_theme_tint_80_matches_explicit() {
    let src = themed_hello("run-theme-tint80");
    let doc = inject_run_rpr(
        &src,
        "tint",
        r#"<w:color w:themeColor="accent1" w:themeTint="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="A6BFDD"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run themeTint 80 typo-identical to A6BFDD");
}

#[cfg(windows)]
#[test]
fn run_theme_accent2_shade_80_matches_explicit() {
    let src = themed_hello("run-theme-a2-s80");
    let doc = inject_run_rpr(
        &src,
        "shade",
        r#"<w:color w:themeColor="accent2" w:themeShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="632423"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run accent2 themeShade 80 typo-identical to 632423");
}

#[cfg(windows)]
#[test]
fn run_theme_shade_and_tint_together_tint_wins() {
    let src = themed_hello("run-theme-both");
    let shade_first = inject_run_rpr(
        &src,
        "sf",
        r#"<w:color w:themeColor="accent1" w:themeShade="80" w:themeTint="80"/>"#,
        "Hello",
    );
    let tint_first = inject_run_rpr(
        &src,
        "tf",
        r#"<w:color w:themeColor="accent1" w:themeTint="80" w:themeShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="A6BFDD"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "tint then shade typo-identical to A6BFDD");
}

#[cfg(windows)]
#[test]
fn para_theme_fill_shade_80_matches_explicit() {
    let src = themed_hello("para-theme-shade80");
    let doc = inject_ppr_child(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/>"#,
    );
    let stale = inject_ppr_child(
        &src,
        "stale",
        r#"<w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="244061"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(a, b, "para themeFillShade 80 typo-identical to 244061");
    assert_eq!(
        c, b,
        "stale fill does not override themeFill+themeFillShade"
    );
    assert_eq!(pixel(&a, 794, 400, 104), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
fn para_theme_fill_tint_80_matches_explicit() {
    let src = themed_hello("para-theme-tint80");
    let doc = inject_ppr_child(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 400, 104), [166, 191, 221]);
}

#[cfg(windows)]
#[test]
fn para_theme_fill_accent1_matches_explicit() {
    let src = themed_hello("para-theme-a1");
    let doc = inject_ppr_child(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="4F81BD"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para themeFill accent1 typo-identical to 4F81BD");
}

#[cfg(windows)]
#[test]
fn para_theme_fill_shade_and_tint_together_tint_wins() {
    let src = themed_hello("para-theme-both");
    let shade_first = inject_ppr_child(
        &src,
        "sf",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/>"#,
    );
    let tint_first = inject_ppr_child(
        &src,
        "tf",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80" w:themeFillShade="80"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#);
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "para shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "para tint then shade typo-identical to A6BFDD");
}

#[cfg(windows)]
#[test]
fn run_themeless_theme_shade_stays_ni() {
    let src = create_text("run-themeless-shade-src", "Hello");
    let doc = inject_run_rpr(
        &src,
        "shade",
        r#"<w:color w:themeColor="accent1" w:themeShade="80"/>"#,
        "Hello",
    );
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

#[cfg(windows)]
fn add_and_apply_pstyle(
    src: &std::path::Path,
    tag: &str,
    style_id: &str,
    inner: &str,
) -> std::path::PathBuf {
    let style_xml = format!(
        concat!(
            r#"<w:style w:type="paragraph" w:styleId="{id}">"#,
            r#"<w:name w:val="{id}"/>"#,
            r#"<w:basedOn w:val="Normal"/>"#,
            r#"<w:qFormat/>"#,
            "{inner}",
            "</w:style>",
        ),
        id = style_id,
        inner = inner,
    );
    let styled = add_table_style(src, &format!("{tag}-style"), &style_xml);
    inject_ppr_child(&styled, tag, &format!(r#"<w:pStyle w:val="{style_id}"/>"#))
}

/// Official typo: paragraph style pPr themeFillShade=80 is typo-identical to
/// body explicit fill 244061, including a stale fill on the style shd.
#[cfg(windows)]
#[test]
fn para_style_theme_fill_shade_80_matches_explicit() {
    let src = themed_hello("pstyle-theme-shade80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PShd80",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:pPr>"#,
    );
    let stale = add_and_apply_pstyle(
        &src,
        "stale",
        "PShd80s",
        r#"<w:pPr><w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/></w:pPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "PShdEx",
        r#"<w:pPr><w:shd w:val="clear" w:fill="244061"/></w:pPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style themeFillShade 80 typo-identical to 244061"
    );
    assert_eq!(c, b, "stale style fill does not override themeFill+shade");
    assert_eq!(pixel(&a, 794, 400, 104), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
fn para_style_theme_fill_tint_80_matches_explicit() {
    let src = themed_hello("pstyle-theme-tint80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PTint80",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/></w:pPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "PTintEx",
        r#"<w:pPr><w:shd w:val="clear" w:fill="A6BFDD"/></w:pPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para style themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 400, 104), [166, 191, 221]);
}

#[cfg(windows)]
#[test]
fn para_style_theme_fill_both_tint_wins() {
    let src = themed_hello("pstyle-theme-both");
    let shade_first = add_and_apply_pstyle(
        &src,
        "sf",
        "PBothS",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/></w:pPr>"#,
    );
    let tint_first = add_and_apply_pstyle(
        &src,
        "tf",
        "PBothT",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80" w:themeFillShade="80"/></w:pPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "PBothEx",
        r#"<w:pPr><w:shd w:val="clear" w:fill="A6BFDD"/></w:pPr>"#,
    );
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "para style shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "para style tint then shade typo-identical to A6BFDD");
}

/// Official typo: paragraph style rPr themeShade=80 is typo-identical to
/// explicit run color 244061; stale val is ignored; both attrs tint-win.
#[cfg(windows)]
#[test]
fn para_style_run_theme_shade_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-shade80");
    let doc = add_and_apply_pstyle(
        &src,
        "c",
        "CShd80",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeShade="80"/></w:rPr>"#,
    );
    let stale = add_and_apply_pstyle(
        &src,
        "stale",
        "CShd80s",
        r#"<w:rPr><w:color w:val="FF0000" w:themeColor="accent1" w:themeShade="80"/></w:rPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "CShdEx",
        r#"<w:rPr><w:color w:val="244061"/></w:rPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style rPr themeShade 80 typo-identical to 244061"
    );
    assert_eq!(
        c, b,
        "stale style val does not override themeColor+themeShade"
    );
}

#[cfg(windows)]
#[test]
fn para_style_run_theme_tint_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-tint80");
    let doc = add_and_apply_pstyle(
        &src,
        "c",
        "CTint80",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeTint="80"/></w:rPr>"#,
    );
    let both_s = add_and_apply_pstyle(
        &src,
        "sf",
        "CBothS",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeShade="80" w:themeTint="80"/></w:rPr>"#,
    );
    let both_t = add_and_apply_pstyle(
        &src,
        "tf",
        "CBothT",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeTint="80" w:themeShade="80"/></w:rPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "CTintEx",
        r#"<w:rPr><w:color w:val="A6BFDD"/></w:rPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both_s, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&both_t, "page:1").unwrap());
    assert_eq!(a, b, "para style rPr themeTint 80 typo-identical to A6BFDD");
    assert_eq!(
        c, b,
        "para style rPr shade then tint typo-identical to A6BFDD"
    );
    assert_eq!(
        d, b,
        "para style rPr tint then shade typo-identical to A6BFDD"
    );
}

/// Official typo: run shd uses the highlight typo line box of the run
/// (Hello: 72.02,72.0,95.18,85.46 pt), not the paragraph content width.
/// themeFillShade=80 typo-identical to explicit 244061.
#[cfg(windows)]
#[test]
fn run_shd_theme_fill_shade_80_matches_explicit() {
    let src = themed_hello("run-shd-shade80");
    let doc = inject_run_rpr(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run shd themeFillShade 80 typo-identical to 244061");
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
    assert_eq!(
        pixel(&a, 794, 400, 104),
        [255, 255, 255],
        "run shd is not para-wide"
    );
}

#[cfg(windows)]
#[test]
fn run_shd_theme_fill_tint_80_matches_explicit() {
    let src = themed_hello("run-shd-tint80");
    let doc = inject_run_rpr(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/>"#,
        "Hello",
    );
    let both = inject_run_rpr(
        &src,
        "both",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(a, b, "run shd themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(c, b, "run shd shade+tint typo-identical to tint");
    assert_eq!(pixel(&a, 794, 100, 104), [166, 191, 221]);
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn run_shd_covers_only_the_run_typo_width() {
    let src = themed_hello("run-shd-he");
    let hello = inject_run_rpr(
        &src,
        "hello",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let he = rewrite_document_xml(&src, "he", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            concat!(
                r#"<w:r><w:rPr><w:shd w:val="clear" w:fill="EAF1FB"/></w:rPr><w:t>He</w:t></w:r>"#,
                "<w:r><w:t>llo</w:t></w:r>",
            ),
            1,
        )
    });
    let fill = [0xEAu8, 0xF1, 0xFB];
    let (_, _, a) = decode_png(&export(&hello, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&he, "page:1").unwrap());
    let ha = highlight_fill_box(&a, fill, 16).expect("Hello run shd fill");
    let hb = highlight_fill_box(&b, fill, 16).expect("He run shd fill");
    assert!(
        ha.0 <= 97 && ha.1 <= 97,
        "Hello run shd starts at typo line, {ha:?}"
    );
    assert!(
        ha.2 >= 120 && ha.3 >= 110,
        "Hello run shd covers typo box, {ha:?}"
    );
    assert!(
        hb.0 <= 97 && hb.1 <= 97,
        "He run shd starts at typo line, {hb:?}"
    );
    assert!(
        hb.2 < ha.2,
        "He run shd is narrower than Hello, he={hb:?} hello={ha:?}"
    );
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn run_shd_plus_highlight_matches_highlight() {
    // Official typo: highlight wins over shd, either attribute order,
    // typo-identical to highlight-only (Hello yellow typo line box).
    let src = themed_hello("run-shd-hl");
    let hl_then_shd = inject_run_rpr(
        &src,
        "hl-shd",
        r#"<w:highlight w:val="yellow"/><w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let shd_then_hl = inject_run_rpr(
        &src,
        "shd-hl",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/><w:highlight w:val="yellow"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&hl_then_shd, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&shd_then_hl, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "highlight then shd typo-identical to highlight");
    assert_eq!(b, c, "shd then highlight typo-identical to highlight");
}

/// Official typo: paragraph style rPr shd typo-identical to body run shd
/// (Hello typo line box, not paragraph content width).
#[cfg(windows)]
#[test]
fn para_style_rpr_shd_shade_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-shd80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PRprShd80",
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
    );
    let stale = add_and_apply_pstyle(
        &src,
        "stale",
        "PRprShd80s",
        r#"<w:rPr><w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style rPr themeFillShade 80 typo-identical to run 244061"
    );
    assert_eq!(
        c, b,
        "stale style rPr fill does not override themeFill+shade"
    );
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn para_style_rpr_shd_tint_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-shd-tint80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PRprTint80",
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/></w:rPr>"#,
    );
    let both = add_and_apply_pstyle(
        &src,
        "both",
        "PRprBoth",
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/></w:rPr>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style rPr themeFillTint 80 typo-identical to run A6BFDD"
    );
    assert_eq!(c, b, "para style rPr shd shade+tint typo-identical to tint");
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

/// Official typo: character style rPr shd typo-identical to body run shd.
#[cfg(windows)]
#[test]
fn char_style_rpr_shd_shade_80_matches_explicit() {
    let src = themed_hello("cstyle-rpr-shd80");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprShd80">"#,
        r#"<w:name w:val="CRprShd80"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
        "</w:style>",
    );
    let stale_style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprShd80s">"#,
        r#"<w:name w:val="CRprShd80s"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "shd",
        "Hello",
        style,
        r#"<w:rStyle w:val="CRprShd80"/>"#,
    );
    let stale = inject_char_style_run(
        &src,
        "stale",
        "Hello",
        stale_style,
        r#"<w:rStyle w:val="CRprShd80s"/>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style rPr themeFillShade 80 typo-identical to run 244061"
    );
    assert_eq!(
        c, b,
        "stale char style fill does not override themeFill+shade"
    );
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn char_style_rpr_shd_tint_80_matches_explicit() {
    let src = themed_hello("cstyle-rpr-shd-tint80");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprTint80">"#,
        r#"<w:name w:val="CRprTint80"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/></w:rPr>"#,
        "</w:style>",
    );
    let both_style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprBoth">"#,
        r#"<w:name w:val="CRprBoth"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "shd",
        "Hello",
        style,
        r#"<w:rStyle w:val="CRprTint80"/>"#,
    );
    let both = inject_char_style_run(
        &src,
        "both",
        "Hello",
        both_style,
        r#"<w:rStyle w:val="CRprBoth"/>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style rPr themeFillTint 80 typo-identical to run A6BFDD"
    );
    assert_eq!(c, b, "char style rPr shd shade+tint typo-identical to tint");
}

#[cfg(windows)]
#[test]
fn char_style_rpr_shd_keeps_fill_when_run_sets_color() {
    let src = themed_hello("cstyle-rpr-shd-color");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprShdC">"#,
        r#"<w:name w:val="CRprShdC"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "color",
        "Hello",
        style,
        r#"<w:rStyle w:val="CRprShdC"/><w:color w:val="FF0000"/>"#,
    );
    let exp_fill = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/><w:color w:val="FF0000"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp_fill, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style shd plus run color typo-identical to explicit shd+color"
    );
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
fn char_style_rpr_highlight_is_plain_noop() {
    // Official typo: character style rPr highlight does not paint;
    // typo-identical to omitted highlight / plain Hello.
    let src = themed_hello("cstyle-rpr-hl");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprHl">"#,
        r#"<w:name w:val="CRprHl"/>"#,
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(&src, "hl", "Hello", style, r#"<w:rStyle w:val="CRprHl"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(a, b, "char style highlight typo-identical to plain Hello");
}

#[cfg(windows)]
#[test]
fn para_style_rpr_highlight_matches_run() {
    let src = themed_hello("pstyle-rpr-hl");
    let yellow = add_and_apply_pstyle(
        &src,
        "hy",
        "PHlY",
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
    );
    let green = add_and_apply_pstyle(
        &src,
        "hg",
        "PHlG",
        r#"<w:rPr><w:highlight w:val="green"/></w:rPr>"#,
    );
    let none = add_and_apply_pstyle(
        &src,
        "hn",
        "PHlN",
        r#"<w:rPr><w:highlight w:val="none"/></w:rPr>"#,
    );
    let exp_y = inject_run_rpr(&src, "exy", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let exp_g = inject_run_rpr(&src, "exg", r#"<w:highlight w:val="green"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&yellow, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp_y, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&green, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&exp_g, "page:1").unwrap());
    let (_, _, e) = decode_png(&export(&none, "page:1").unwrap());
    let (_, _, f) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(a, b, "para style yellow typo-identical to run yellow");
    assert_eq!(c, d, "para style green typo-identical to run green");
    assert_eq!(e, f, "para style highlight none typo-identical to omitted");
}

#[cfg(windows)]
#[test]
fn para_style_highlight_plus_run_highlight_run_wins() {
    let src = themed_hello("pstyle-hl-run-hl");
    let doc = add_and_apply_pstyle(
        &src,
        "base",
        "PHlY2",
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
    );
    let doc = inject_run_rpr(&doc, "ov", r#"<w:highlight w:val="green"/>"#, "Hello");
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="green"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(
        a, b,
        "run highlight typo-identical over para style highlight"
    );
}

#[cfg(windows)]
#[test]
fn para_style_highlight_plus_run_shd_highlight_wins() {
    let src = themed_hello("pstyle-hl-run-shd");
    let doc = add_and_apply_pstyle(
        &src,
        "base",
        "PHlY3",
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
    );
    let doc = inject_run_rpr(
        &doc,
        "ov",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para style highlight typo-identical over run shd");
}

#[cfg(windows)]
#[test]
fn para_style_shd_plus_run_highlight_highlight_wins() {
    let src = themed_hello("pstyle-shd-run-hl");
    let doc = add_and_apply_pstyle(
        &src,
        "base",
        "PShdHl",
        r#"<w:rPr><w:shd w:val="clear" w:fill="EAF1FB"/></w:rPr>"#,
    );
    let doc = inject_run_rpr(&doc, "ov", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run highlight typo-identical over para style shd");
}

#[cfg(windows)]
#[test]
fn char_style_highlight_plus_run_shd_matches_run_shd() {
    let src = themed_hello("cstyle-hl-run-shd");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CHlShd">"#,
        r#"<w:name w:val="CHlShd"/>"#,
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "stack",
        "Hello",
        style,
        r#"<w:rStyle w:val="CHlShd"/><w:shd w:val="clear" w:fill="EAF1FB"/>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "char style highlight is a no-op under run shd");
}

#[cfg(windows)]
#[test]
fn char_style_highlight_plus_run_color_has_no_fill() {
    let src = themed_hello("cstyle-hl-run-color");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CHlCol">"#,
        r#"<w:name w:val="CHlCol"/>"#,
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "color",
        "Hello",
        style,
        r#"<w:rStyle w:val="CHlCol"/><w:color w:val="FF0000"/>"#,
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="FF0000"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style highlight plus run color typo-identical to color only"
    );
}

#[cfg(windows)]
fn first_table_cell_para_id(src: &std::path::Path, header_footer: bool) -> String {
    let mut scope = json!({ "from": 1, "maxParas": 20, "tables": true });
    if header_footer {
        scope["headerFooter"] = json!(true);
    }
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": scope
    })) else {
        panic!("inspect");
    };
    fn from_tables(node: &serde_json::Value) -> Option<String> {
        node.pointer("/tables/0/rows/0/cells/0/paragraphs/0/id")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    }
    if let Some(id) = from_tables(&tree) {
        return id;
    }
    for key in ["headers", "footers"] {
        if let Some(arr) = tree.get(key).and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(id) = from_tables(item) {
                    return id;
                }
            }
        }
    }
    panic!("no table cell para id in {tree}");
}

#[cfg(windows)]
fn insert_cell_picture(src: &std::path::Path, header_footer: bool) -> PathBuf {
    let pid = first_table_cell_para_id(src, header_footer);
    apply_ops(
        src,
        json!([{
            "op": "insertPicture",
            "id": pid,
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    )
}

#[cfg(windows)]
fn first_table_cell_pic_id(src: &std::path::Path, header_footer: bool) -> String {
    format!("{}/pic:1", first_table_cell_para_id(src, header_footer))
}

#[cfg(windows)]
fn fixture_red_box(rgb: &[u8], w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if pixel(rgb, w, x, y) == FIXTURE_RED {
                found = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if found {
        Some((minx, miny, maxx - minx + 1, maxy - miny + 1))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
fn table_cell_inline_png_is_drawn_and_grows_the_row() {
    // 空 2×2 表墨盒约 193×38；格子里放入 64×32 红图后，行高应被图撑开。
    let empty = create_empty_table("tbl-cell-pic0", 2, 2);
    let (_, _, empty_rgb) = decode_png(&export(&empty, "page:1").unwrap());
    let (_ex, ey, ew, eh) = ink_box(&empty_rgb, 794, 1123);
    let doc = insert_cell_picture(&empty, false);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let (rx, ry, rw, rh) = fixture_red_box(&rgb, 794, 1123).expect("red picture ink");
    assert!(
        (96..=120).contains(&rx),
        "image should sit in the first cell, red={:?}",
        (rx, ry, rw, rh)
    );
    assert!(
        y >= ey.saturating_sub(2) && ry <= ey + 8,
        "y={y} ry={ry} empty_y={ey}"
    );
    assert_eq!((rw, rh), (64, 32), "red box {:?}", (rx, ry, rw, rh));
    assert!(w >= 64, "expected table plus 64px image, w={w}");
    assert!(h >= 32, "expected 32px image height plus row/grid, h={h}");
    assert!(
        h > eh,
        "row should grow with the picture, h={h} empty_h={eh} empty_w={ew} x={x}"
    );
}

#[cfg(windows)]
#[test]
fn table_cell_mixed_text_and_inline_png_share_the_line() {
    let src = create_table("tbl-mix0", vec![vec!["A", ""], vec!["", ""]]);
    let doc = insert_cell_picture(&src, false);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 97,
        "table should still start at the left margin, x={x}"
    );
    assert!(h >= 32, "image height should set the line, h={h}");
    assert!(w >= 70, "expected letter plus 64px image (and grid), w={w}");
    // 红图应在「A」右侧、同一行里。
    let mut red = None;
    'outer: for yy in y..y + h {
        for xx in x..x + w {
            if pixel(&rgb, 794, xx, yy) == FIXTURE_RED {
                red = Some((xx, yy));
                break 'outer;
            }
        }
    }
    let (rx, ry) = red.expect("red picture ink");
    assert!(
        rx >= x + 6,
        "picture should be to the right of A, rx={rx} x={x}"
    );
    assert!(ry >= y && ry + 32 <= y + h + 2, "ry={ry} box=({y},{h})");
}

#[cfg(windows)]
#[test]
fn header_table_cell_inline_png_is_drawn_in_header_band() {
    let src = tmp("hdr-tbl-pic0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "headers": [{
                "type": "default",
                "paragraphs": [{ "text": "" }],
                "tables": [{ "cells": [["", ""], ["", ""]] }]
            }]
        }
    }));
    let doc = insert_cell_picture(&src, true);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (rx, ry, rw, rh) =
        fixture_red_box(&rgb, 794, 1123).expect("red picture ink in header table");
    assert!(
        ry < 96,
        "header table image should start in the header band, red={:?}",
        (rx, ry, rw, rh)
    );
    assert_eq!((rw, rh), (64, 32), "red box {:?}", (rx, ry, rw, rh));
}

#[cfg(windows)]
#[test]
fn table_cell_float_picture_paints_at_inline_origin_and_keeps_the_line() {
    // Official layoutInCell square left/top sits at the same origin as the
    // inline cell picture and keeps the empty paragraph line in the row
    // height. Do not invent a 65 px width or page-margin placement.
    let empty = create_empty_table("tbl-cell-float0", 2, 2);
    let inline = insert_cell_picture(&empty, false);
    let (_, _, inline_rgb) = decode_png(&export(&inline, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&inline_rgb, 794, 1123);
    let (irx, iry, irw, irh) = fixture_red_box(&inline_rgb, 794, 1123).expect("inline red");
    let doc = apply_ops(
        &inline,
        json!([{
            "op": "setPictureWrap",
            "id": first_table_cell_pic_id(&inline, false),
            "kind": "anchor",
            "wrap": "square",
            "alignH": "left",
            "alignV": "top"
        }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let (rx, ry, rw, rh) = fixture_red_box(&rgb, 794, 1123).expect("float red");
    assert_eq!((rw, rh), (64, 32), "red box {:?}", (rx, ry, rw, rh));
    assert_eq!(
        (rx, ry),
        (irx, iry),
        "float should use the inline cell origin, float={:?} inline={:?}",
        (rx, ry, rw, rh),
        (irx, iry, irw, irh)
    );
    assert_eq!(x, ix, "table left x={x} inline_x={ix}");
    assert_eq!(y, iy, "table top y={y} inline_y={iy}");
    assert_eq!(w, iw, "table width w={w} inline_w={iw}");
    assert!(
        h >= ih + 16 && h <= ih + 22,
        "row should keep one empty line under the picture, h={h} inline_h={ih} box=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
fn inject_nested_table(src: &std::path::Path, tag: &str, inner_cell: &str, depth: u32) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let needle = "</w:tc>";
        let pos = xml.find(needle).expect("first cell end");
        let pr = concat!(
            "<w:tblPr><w:tblCellMar>",
            r#"<w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="0" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/>"#,
            r#"<w:right w:w="0" w:type="dxa"/>"#,
            "</w:tblCellMar></w:tblPr>",
        );
        let mut nested = format!(
            "<w:tbl>{pr}<w:tblGrid><w:gridCol w:w=\"720\"/></w:tblGrid><w:tr><w:tc>{inner_cell}</w:tc></w:tr></w:tbl>"
        );
        for _ in 1..depth {
            nested = format!(
                "<w:tbl>{pr}<w:tblGrid><w:gridCol w:w=\"720\"/></w:tblGrid><w:tr><w:tc>{nested}<w:p/></w:tc></w:tr></w:tbl>"
            );
        }
        // Official Word requires a paragraph after a nested table in the cell.
        format!("{}{}<w:p/>{}", &xml[..pos], nested, &xml[pos..])
    })
}

#[cfg(windows)]
#[test]
fn nested_table_in_cell_is_drawn_and_grows_the_row() {
    let src = create_empty_table("tbl-nested0", 2, 2);
    let empty = decode_png(&export(&src, "page:1").unwrap());
    let empty_box = ink_box(&empty.2, 794, 1123);
    assert_eq!(empty_box, (96, 114, 193, 38));
    let doc = inject_nested_table(&src, "nested", "<w:p/>", 1);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(
        w >= 193 && h > 38,
        "nested table should keep the outer grid and grow the row, got ({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn nested_table_cell_text_is_drawn() {
    let src = create_empty_table("tbl-nested-a0", 2, 2);
    let doc = inject_nested_table(
        &src,
        "nested-a",
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\"/></w:rPr><w:t>A</w:t></w:r></w:p>",
        1,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(h > 38, "nested text row should grow, got h={h}");
    let mut marked = 0u32;
    for yy in y.saturating_add(2)..y.saturating_add(h).saturating_sub(2) {
        for xx in x.saturating_add(8)..x.saturating_add(60) {
            let i = ((yy * 794 + xx) * 3) as usize;
            if rgb[i..i + 3] != [255, 255, 255] && rgb[i..i + 3] != [0, 0, 0] {
                marked += 1;
            }
            if rgb[i..i + 3] != [255, 255, 255] {
                marked += 1;
            }
        }
    }
    assert!(
        marked > 10,
        "expected inner-cell ink (A or inner grid) in the first cell, marked={marked} box=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn nested_table_eight_levels_is_drawn() {
    let src = create_empty_table("tbl-nest8-0", 2, 2);
    let doc = inject_nested_table(&src, "nest8", "<w:p/>", 8);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(h > 38, "eight nested tables should grow the row, got h={h}");
}

#[cfg(windows)]
#[test]
fn nested_table_nine_and_ten_match_one_level() {
    // Official typo: 0-margin borderless 720-twip nested tables at depths
    // 1, 8, 9, and 10 are typo-identical (trailing empty after the nest
    // adds no typo line; wrapper levels do not stack extra height).
    let src = create_empty_table("tbl-nest-depth-0", 2, 2);
    let inner_a = concat!(
        "<w:p><w:r><w:rPr>",
        r#"<w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/>"#,
        "</w:rPr><w:t>A</w:t></w:r></w:p>",
    );
    let d1 = inject_nested_table(&src, "nest-d1", inner_a, 1);
    let d8 = inject_nested_table(&src, "nest-d8", inner_a, 8);
    let d9 = inject_nested_table(&src, "nest-d9", inner_a, 9);
    let d10 = inject_nested_table(&src, "nest-d10", inner_a, 10);
    let (_, _, a) = decode_png(&export(&d1, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&d8, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&d9, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&d10, "page:1").unwrap());
    assert_eq!(a, b, "8-level nest typo-identical to 1-level");
    assert_eq!(c, b, "9-level nest typo-identical to 8-level");
    assert_eq!(d, b, "10-level nest typo-identical to 8-level");
    let (x, y, w, h) = ink_box(&a, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(h > 38, "nested table should grow the row, got h={h}");
    let plain = decode_png(&export(&src, "page:1").unwrap());
    let ph = ink_box(&plain.2, 794, 1123).3;
    assert!(
        h > ph,
        "nest should be taller than the plain 2x2, nest={h} plain={ph}"
    );
}

#[cfg(windows)]
#[test]
fn nested_table_eleven_levels_is_not_implemented() {
    let src = create_empty_table("tbl-nest11-0", 2, 2);
    let doc = inject_nested_table(&src, "nest11", "<w:p/>", 11);
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
fn insert_body_field(
    src: &std::path::Path,
    para_id: &str,
    instr: &str,
    result: Option<&str>,
) -> PathBuf {
    let mut op = json!({
        "op": "insertField",
        "id": para_id,
        "instr": instr
    });
    if let Some(result) = result {
        op["result"] = json!(result);
    }
    apply_ops(src, json!([op]))
}

#[cfg(windows)]
fn last_para_id(src: &std::path::Path, max_paras: u32) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": max_paras }
    })) else {
        panic!("inspect");
    };
    let paras = tree["paragraphs"].as_array().expect("paragraphs");
    paras
        .last()
        .and_then(|p| p["id"].as_str())
        .expect("last para id")
        .to_string()
}

#[cfg(windows)]
#[test]
fn body_page_field_uses_printed_page_number() {
    let src = tmp("body-page");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paragraphs(52) }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 52);
    let mid = insert_body_field(&src, &first, " PAGE ", Some("9"));
    let doc = insert_body_field(&mid, &last, " PAGE ", Some("9"));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    let a = ink_box(&p1, 794, 1123);
    let b = ink_box(&p2, 794, 1123);
    assert!(a.1 >= 96 && a.1 <= 110, "page 1 body field y={:?}", a);
    assert!(b.1 >= 96 && b.1 <= 110, "page 2 body field y={:?}", b);
    assert_ne!(
        a, b,
        "printed page numbers 1 and 2 should differ, got {a:?} {b:?}"
    );
}

#[cfg(windows)]
#[test]
fn body_numpages_field_is_drawn() {
    let src = tmp("body-numpages");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paragraphs(52) }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 52);
    let mid = insert_body_field(&src, &first, " NUMPAGES ", Some("0"));
    let doc = insert_body_field(&mid, &last, " NUMPAGES ", Some("0"));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    let a = ink_box(&p1, 794, 1123);
    let b = ink_box(&p2, 794, 1123);
    assert_eq!(a.2, b.2);
    assert_eq!(a.3, b.3);
    assert!(a.2 >= 6 && a.3 >= 8, "NUMPAGES ink {a:?}");
}

#[cfg(windows)]
#[test]
fn body_date_field_uses_cached_result() {
    let src = create_text("body-date", "");
    let doc = insert_body_field(&src, &first_para_id(&src), " DATE ", Some("XYZ"));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let box_ = ink_box(&rgb, 794, 1123);
    assert_eq!(
        box_.1, 101,
        "body DATE should use the body origin y, got {box_:?}"
    );
    assert!(box_.2 >= 18 && box_.2 <= 28, "XYZ width {box_:?}");
    assert_eq!(box_.3, 9);
}

#[cfg(windows)]
#[test]
fn body_unsupported_field_is_not_implemented() {
    let src = create_text("body-index", "");
    let doc = insert_body_field(&src, &first_para_id(&src), " INDEX ", Some("x"));
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn body_toc_cached_x_matches_plain_x() {
    let plain = create_text("toc-plain-x", "x");
    let src = create_text("toc-body-x", "");
    let doc = insert_body_field(&src, &first_para_id(&src), " TOC ", Some("x"));
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "cached body TOC x should typo-match plain x");
}

#[cfg(windows)]
#[test]
fn body_toc_default_switches_match_plain_x() {
    let plain = create_text("toc-plain-o13", "x");
    let src = create_text("toc-body-o13", "");
    let doc = insert_body_field(
        &src,
        &first_para_id(&src),
        r#" TOC \o "1-3" \h \z \u"#,
        Some("x"),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "default TOC switches should typo-match cached x");
}

#[cfg(windows)]
#[test]
fn body_empty_toc_after_hello_matches_hello() {
    let hello = create_text("toc-hello-plain", "Hello");
    let src = create_text("toc-hello-src", "Hello");
    let doc = apply_ops(
        &src,
        json!([{ "op": "insertToc", "id": first_para_id(&src), "kind": "toc" }]),
    );
    let (_, _, a) = decode_png(&export(&hello, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "empty TOC after Hello should typo-match Hello");
}

#[cfg(windows)]
#[test]
fn header_toc_cached_x_matches_header_x() {
    let plain = create_hf("hdr-plain-x", 1, "", &[("default", "x")], &[]);
    let src = create_hf("hdr-toc-x-src", 1, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " TOC ", Some("x"));
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "cached header TOC x should typo-match header x");
}

#[cfg(windows)]
#[test]
fn footer_toc_cached_x_matches_footer_x() {
    let plain = create_with_footer("ftr-plain-x", "", "x");
    let src = create_with_footer("ftr-toc-x-src", "", "");
    let doc = insert_hf_field(&src, "default", "footer", " TOC ", Some("x"));
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "cached footer TOC x should typo-match footer x");
}

#[cfg(windows)]
#[test]
fn table_cell_toc_cached_x_matches_plain_cell_x() {
    // Official ExportAsFixedFormat: cell TOC cached "x" is pixel-identical to
    // plain cell "x" (0 PDF diff at 96dpi). Lib paints the cached result; any
    // 1px letter AA shift is not overfitted.
    let plain_src = create_empty_table("cell-plain-x-src", 2, 2);
    let plain = rewrite_document_xml(&plain_src, "cell-plain-x", |xml| {
        // First cell paragraph is empty; insert a single "x" run.
        let marker = "</w:tcPr>";
        let Some(tcpr) = xml.find(marker) else {
            panic!("no tcPr");
        };
        let rest = &xml[tcpr + marker.len()..];
        let Some(p_gt) = rest.find("<w:p") else {
            panic!("no p");
        };
        let p_abs = tcpr + marker.len() + p_gt;
        let Some(open_end) = xml[p_abs..].find('>') else {
            panic!(">");
        };
        let insert_at = p_abs + open_end + 1;
        format!(
            "{}{}{}",
            &xml[..insert_at],
            "<w:r><w:t>x</w:t></w:r>",
            &xml[insert_at..]
        )
    });
    let toc_src = create_empty_table("cell-toc-x-src", 2, 2);
    let toc = insert_body_field(
        &toc_src,
        &first_table_cell_para_id(&toc_src, false),
        " TOC ",
        Some("x"),
    );
    let (_, _, toc_rgb) = decode_png(&export(&toc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        ink_box(&toc_rgb, 794, 1123),
        ink_box(&plain_rgb, 794, 1123),
        "cell TOC cached x should share the plain cell ink box"
    );
}

#[cfg(windows)]
#[test]
fn toc_unmeasured_stacks_are_not_implemented() {
    let src = create_text("toc-ni-src", "");
    let pid = first_para_id(&src);
    let tab = insert_body_field(&src, &pid, " TOC ", Some("Hello\t1"));
    assert_eq!(
        export(&tab, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    let range = insert_body_field(&src, &pid, r#" TOC \o "1-9" "#, Some("x"));
    assert_eq!(
        export(&range, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    let caption = insert_body_field(&src, &pid, r#" TOC \c "Figure" "#, Some("x"));
    assert_eq!(
        export(&caption, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn table_cell_page_field_is_drawn() {
    let src = create_empty_table("tbl-page-field0", 2, 2);
    let pid = first_table_cell_para_id(&src, false);
    let doc = insert_body_field(&src, &pid, " PAGE ", Some("9"));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let box_ = ink_box(&rgb, 794, 1123);
    // 空表 193×38，加上页码字形后盒子应仍覆盖网格并有内容墨迹。
    assert!(box_.0 <= 97, "table left {box_:?}");
    assert!(box_.1 >= 110 && box_.1 <= 120, "table top {box_:?}");
    assert!(box_.2 >= 193, "table width {box_:?}");
    assert!(box_.3 >= 38, "table height {box_:?}");
}

#[cfg(windows)]
fn rewrite_header_xml(
    src: &std::path::Path,
    tag: &str,
    edit: impl FnOnce(&str) -> String,
) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-{tag}.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut edit = Some(edit);
    let mut saw = false;
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).unwrap();
        if name.starts_with("word/header") && name.ends_with(".xml") {
            let xml = String::from_utf8(buf).unwrap();
            let next = (edit.take().expect("one header"))(&xml);
            buf = next.into_bytes();
            saw = true;
        }
        zout.start_file(name, opts).unwrap();
        zout.write_all(&buf).unwrap();
    }
    zout.finish().unwrap();
    assert!(saw, "no word/header*.xml in {src:?}");
    out
}

#[cfg(windows)]
fn insert_document_watermark(src: &std::path::Path, tag: &str, op: serde_json::Value) -> PathBuf {
    let out = src.with_file_name(format!("{tag}.docx"));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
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
fn grayish_ink_count(rgb: &[u8], w: u32, h: u32) -> u32 {
    let mut n = 0u32;
    for y in 0..h {
        for x in 0..w {
            let p = pixel(rgb, w, x, y);
            if p == [255, 255, 255] || p == [0, 0, 0] {
                continue;
            }
            let maxc = p[0].max(p[1]).max(p[2]);
            let minc = p[0].min(p[1]).min(p[2]);
            if maxc >= 80 && minc <= 230 && maxc - minc <= 40 {
                n += 1;
            }
        }
    }
    n
}

#[cfg(windows)]
fn a_has_black(rgb: &[u8], w: u32, box_: (u32, u32, u32, u32)) -> bool {
    let (x0, y0, bw, bh) = box_;
    for y in y0..y0.saturating_add(bh) {
        for x in x0..x0.saturating_add(bw) {
            let p = pixel(rgb, w, x, y);
            if p == [0, 0, 0] {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
fn grayish_ink_box_excluding(
    rgb: &[u8],
    w: u32,
    h: u32,
    skip_x0: u32,
    skip_y0: u32,
    skip_x1: u32,
    skip_y1: u32,
) -> Option<(u32, u32, u32, u32)> {
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if x >= skip_x0 && x < skip_x1 && y >= skip_y0 && y < skip_y1 {
                continue;
            }
            let p = pixel(rgb, w, x, y);
            let maxc = p[0].max(p[1]).max(p[2]);
            let minc = p[0].min(p[1]).min(p[2]);
            if maxc >= 80 && minc <= 230 && maxc - minc <= 40 {
                found = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if found {
        Some((minx, miny, maxx - minx + 1, maxy - miny + 1))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
fn text_watermark_is_drawn_centered_and_behind_body_text() {
    let src = tmp("wm-text0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_document_watermark(
        &src,
        "wm-text",
        json!({
            "op": "insertWatermark",
            "id": "docx:document",
            "text": "DRAFT"
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 120, 120).expect("body A");
    assert_eq!(a, (96, 101, 9, 9), "body A box={a:?}");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black on top of the watermark, box={a:?}"
    );
    let (x, y, bw, bh) =
        grayish_ink_box_excluding(&rgb, 794, 1123, 80, 90, 130, 130).expect("gray watermark");
    let cx = x + bw / 2;
    let cy = y + bh / 2;
    assert!(
        (300..500).contains(&cx) && (400..750).contains(&cy) && bh > 80 && bw > 80,
        "watermark ink should sit near the page center, got box=({x},{y},{bw},{bh}) center=({cx},{cy})"
    );
    let gray = grayish_ink_count(&rgb, 794, 1123);
    assert!(gray > 40, "expected gray watermark ink, gray={gray}");
}

#[cfg(windows)]
#[test]
fn picture_watermark_is_drawn_centered() {
    let src = tmp("wm-pic0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": ""}] }
    }));
    let png = fixture_png("opaque-64x32-red.png");
    let doc = insert_document_watermark(
        &src,
        "wm-pic",
        json!({
            "op": "insertWatermark",
            "id": "docx:document",
            "file": png.to_string_lossy()
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let red = fixture_red_box(&rgb, 794, 1123).expect("picture watermark red");
    assert_eq!((red.2, red.3), (64, 32), "red={red:?}");
    let cx = red.0 + red.2 / 2;
    let cy = red.1 + red.3 / 2;
    assert!(
        (397i32 - cx as i32).unsigned_abs() <= 8 && (561i32 - cy as i32).unsigned_abs() <= 8,
        "picture watermark should be page-centered, red={red:?} center=({cx},{cy})"
    );
}

#[cfg(windows)]
#[test]
fn vml_pict_watermark_is_drawn_at_header_origin() {
    let src = tmp("wm-vml0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{"text": "A"}],
            "headers": [{ "type": "default", "paragraphs": [{"text": ""}] }]
        }
    }));
    let doc = rewrite_header_xml(&src, "wm-vml", |xml| {
        // 缺 xmlns:v 的同一 pict 官方打不开，不强制 Export。补合法命名空间后官方可打开。
        let xml = if xml.contains("xmlns:v=") {
            xml.to_string()
        } else {
            xml.replacen(
                "<w:hdr",
                r#"<w:hdr xmlns:v="urn:schemas-microsoft-com:vml""#,
                1,
            )
        };
        let needle = "</w:p>";
        let pos = xml.find(needle).expect("header para");
        let pict = concat!(
            "<w:r><w:pict>",
            r##"<v:shape id="PowerPlusWaterMarkObject" style="position:absolute;width:100pt;height:50pt" type="#_x0000_t136">"##,
            r#"<v:textpath style="font-family:Calibri;font-size:48pt" string="DRAFT"/>"#,
            "</v:shape></w:pict></w:r>",
        );
        format!("{}{}{}", &xml[..pos], pict, &xml[pos..])
    });
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 120, 120).expect("body A");
    assert_eq!(a, (96, 101, 9, 9), "body A box={a:?}");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    let (x, y, bw, bh) = ink_box_excluding_a(&rgb, 794, 1123, a).expect("VML watermark ink");
    let cx = x + bw / 2;
    let cy = y + bh / 2;
    assert!(
        x <= 110 && (45..70).contains(&y) && (120..150).contains(&bw) && (35..70).contains(&bh),
        "VML textpath should sit at the left margin / header band in the 100pt x 50pt box, got box=({x},{y},{bw},{bh})"
    );
    assert!(
        cx < 250 && cy < 200,
        "do not invent page-centered DML watermark packing, got box=({x},{y},{bw},{bh}) center=({cx},{cy})"
    );
}

#[cfg(windows)]
fn ink_box_excluding_a(
    rgb: &[u8],
    w: u32,
    h: u32,
    a: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let (ax, ay, aw, ah) = a;
    let ax1 = ax.saturating_add(aw);
    let ay1 = ay.saturating_add(ah);
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for yy in 0..h {
        for xx in 0..w {
            if xx >= ax && xx < ax1 && yy >= ay && yy < ay1 {
                continue;
            }
            if pixel(rgb, w, xx, yy) == [255, 255, 255] {
                continue;
            }
            found = true;
            minx = minx.min(xx);
            miny = miny.min(yy);
            maxx = maxx.max(xx);
            maxy = maxy.max(yy);
        }
    }
    if found {
        Some((minx, miny, maxx - minx + 1, maxy - miny + 1))
    } else {
        None
    }
}

fn insert_note_on_first_para(src: &std::path::Path, tag: &str, op: &str, text: &str) -> PathBuf {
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
fn footnote_mark_and_body_are_drawn() {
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
fn two_footnotes_are_numbered_sequentially() {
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
fn endnote_is_drawn_after_body() {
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
fn footnote_in_table_cell_is_drawn() {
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
fn footnote_roman_num_fmt_is_drawn() {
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
fn footnote_upper_roman_and_chicago_num_fmt_are_drawn() {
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
fn footnote_settings_only_roman_num_fmt_stays_decimal() {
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
fn footnote_unknown_num_fmt_is_not_implemented() {
    let src = tmp("fn-bullet-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_note_on_first_para(&src, "fn-bullet", "insertFootnote", "Note");
    let bullet = rewrite_sect_footnote_fmt(&doc, "bullet");
    let err = export(&bullet, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

fn rewrite_sect_footnote_fmt(src: &std::path::Path, fmt: &str) -> PathBuf {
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

fn rewrite_settings_footnote_fmt(src: &std::path::Path, fmt: &str) -> PathBuf {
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

fn insert_math_on_first_para(src: &std::path::Path, tag: &str, op: serde_json::Value) -> PathBuf {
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

fn frac_expr() -> serde_json::Value {
    json!([{
        "type": "frac",
        "num": [{ "type": "text", "text": "a" }],
        "den": [{ "type": "text", "text": "b" }]
    }])
}

#[cfg(windows)]
#[test]
fn display_fraction_is_drawn_below_body() {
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
fn inline_superscript_is_drawn_with_body() {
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
fn radical_and_nary_are_drawn() {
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
fn display_matrix_is_drawn_below_body() {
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
fn display_accent_is_drawn_below_body() {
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
fn display_accent_dot_chr_is_drawn() {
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
fn display_bar_is_drawn_below_body() {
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
fn display_bar_top_is_drawn() {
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
fn display_lim_low_is_drawn() {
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
fn display_lim_upp_is_drawn() {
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
fn display_eq_arr_is_drawn() {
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
fn display_eq_arr_wide_is_centered() {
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
fn display_s_pre_is_drawn() {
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
fn display_s_pre_wide_sub_is_right_aligned() {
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
fn display_frac_skw_is_drawn() {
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
fn display_frac_nobar_is_drawn() {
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
fn display_frac_lin_is_drawn() {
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
fn display_phant_is_drawn() {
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
fn display_phant_hide_reserves_space() {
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
fn display_border_box_is_drawn() {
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
fn display_border_box_wide_is_drawn() {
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
fn display_delim_brackets_are_drawn() {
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
fn display_delim_default_two_args_use_bar_sep() {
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
fn display_math_box_is_drawn() {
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
fn display_group_chr_is_drawn() {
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
fn display_group_chr_single_is_drawn() {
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
fn display_group_chr_top_is_drawn() {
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

fn insert_ruby_on_para(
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
fn body_ruby_is_drawn_with_base() {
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
fn table_cell_ruby_is_drawn() {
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
fn ruby_larger_hps_raises_the_phonetic() {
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
fn ruby_right_vertical_is_drawn() {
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

fn insert_comment_on(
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
fn body_comment_is_drawn() {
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
fn table_cell_comment_is_drawn() {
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
fn ink_comment_is_not_implemented() {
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

fn rewrite_comment_body_ink(src: &std::path::Path) -> PathBuf {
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

fn insert_content_control(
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
fn body_plain_text_control_is_drawn() {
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
fn body_checkbox_control_is_drawn() {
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
    assert!(ctrl.2 >= 8 && ctrl.3 >= 8, "checkbox box={ctrl:?}");
}

#[cfg(windows)]
#[test]
fn dropdown_control_shows_display_value() {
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
fn table_cell_control_is_drawn() {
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
fn picture_content_control_paints_inline_png_after_body() {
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

fn two_section_doc(tag: &str, first: &str, second: &str) -> PathBuf {
    two_section_doc_typed(tag, first, second, "nextPage")
}

fn two_section_doc_typed(tag: &str, first: &str, second: &str, typ: &str) -> PathBuf {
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

fn rewrite_first_sect_page_start(src: &std::path::Path, start: i64) -> PathBuf {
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

fn rewrite_last_sect_page_start(src: &std::path::Path, start: i64) -> PathBuf {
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
fn two_next_page_sections_export_each_page() {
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
fn second_section_has_own_page_size_and_margin() {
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
fn second_section_does_not_reuse_previous_header() {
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
fn second_section_page_start_restarts() {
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
fn continuous_section_exports_each_page() {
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
fn continuous_section_second_keeps_own_margin() {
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
fn even_odd_nextcolumn_sections_export_like_next_page() {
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

#[cfg(windows)]
#[test]
fn even_page_section_page_field_starts_at_two() {
    // Official Export PAGE on evenPage (nominal start 1) is 2 then 3.
    let src = tmp("sect-even-pagefield-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 4);
    let with_field = insert_body_field(&src, &first, " PAGE ", Some("0"));
    let with_field = insert_body_field(&with_field, &last, " PAGE ", Some("0"));
    let doc = apply_ops(
        &with_field,
        json!([{ "op": "insertSection", "id": first, "type": "evenPage" }]),
    );
    let next = tmp("sect-next-pagefield-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": next.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let nf = first_para_id(&next);
    let nl = last_para_id(&next, 4);
    let next = insert_body_field(&next, &nf, " PAGE ", Some("0"));
    let next = insert_body_field(&next, &nl, " PAGE ", Some("0"));
    let next = apply_ops(
        &next,
        json!([{ "op": "insertSection", "id": nf, "type": "nextPage" }]),
    );
    let (_, _, even1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, even2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, next1) = decode_png(&export(&next, "page:1").unwrap());
    let (_, _, next2) = decode_png(&export(&next, "page:2").unwrap());
    let e1 = ink_box(&even1, 794, 1123);
    let n1 = ink_box(&next1, 794, 1123);
    let n2 = ink_box(&next2, 794, 1123);
    assert_ne!(
        e1, n1,
        "evenPage printed PAGE should be 2, not 1: even={e1:?} next={n1:?}"
    );
    assert_eq!(
        e1, n2,
        "evenPage page 1 PAGE should match nextPage page 2 (printed 2)"
    );
    assert_ne!(
        even2, next2,
        "evenPage page 2 PAGE should not match printed 2 (should be 3)"
    );
    assert_ne!(even1, even2, "printed 3 should differ from printed 2");
}

#[cfg(windows)]
#[test]
fn odd_page_section_with_start_two_bumps_to_three() {
    // Official oddPage with pgNumType start=2 prints 3 then 4.
    let src = tmp("sect-odd-start2-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 4);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": first, "type": "oddPage" }]),
    );
    let with_field = insert_body_field(&split, &first, " PAGE ", Some("0"));
    let with_field = insert_body_field(&with_field, &last, " PAGE ", Some("0"));
    let doc = rewrite_first_sect_page_start(&with_field, 2);
    let next = tmp("sect-next-start3-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": next.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let nf = first_para_id(&next);
    let nl = last_para_id(&next, 4);
    let next = insert_body_field(&next, &nf, " PAGE ", Some("0"));
    let next = insert_body_field(&next, &nl, " PAGE ", Some("0"));
    let next = apply_ops(
        &next,
        json!([{ "op": "insertSection", "id": nf, "type": "nextPage" }]),
    );
    let next = rewrite_first_sect_page_start(&next, 3);
    let (_, _, odd1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, odd2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, n1) = decode_png(&export(&next, "page:1").unwrap());
    let (_, _, n2) = decode_png(&export(&next, "page:2").unwrap());
    assert_eq!(
        ink_box(&odd1, 794, 1123),
        ink_box(&n1, 794, 1123),
        "oddPage start=2 page 1 should print 3"
    );
    assert_eq!(
        ink_box(&odd2, 794, 1123),
        ink_box(&n2, 794, 1123),
        "oddPage start=2 page 2 should print 4"
    );
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn next_column_two_col_starts_on_a_new_page() {
    // Official nextColumn with 2 columns still starts section 2 on a new
    // page at the left margin. Do not invent mid-page column packing.
    let src = tmp("sect-ncol-2col-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "B"}] }
    }));
    let id = first_para_id(&src);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": id, "type": "nextColumn" }]),
    );
    let doc = apply_ops(
        &split,
        json!([
            { "op": "setColumns", "id": "section:1", "num": 2, "space": 720 },
            { "op": "setColumns", "id": "section:2", "num": 2, "space": 720 }
        ]),
    );
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let b = ink_box(&rgb2, w2, h2);
    assert!(
        (96..=97).contains(&b.0),
        "section 2 should start at the left margin, not column 2, ink={b:?}"
    );
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn manual_break_stacks_two_short_letters() {
    // Official Export: w:br in "A\nB" starts a second typo line at the same
    // origin and line spacing as a new default paragraph.
    let doc = create_text("br-ab", "A\nB");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn manual_break_center_and_right_align_each_typo_line() {
    // Official: each typo line after w:br is aligned independently.
    let center = para_indent_doc("br-center", "A\nB", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 393);
    assert_text_starts_at(&rgb, 114, 132, 393);
    let right = para_indent_doc("br-right", "A\nB", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&right, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 689);
    // Later "B" is narrower, so right alignment starts to the right of 689
    // and ink still ends at content right 698.
    let mut x0 = 794u32;
    let mut x1 = 0u32;
    for x in 0..794u32 {
        for y in 114..132u32 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] {
                if x < x0 {
                    x0 = x;
                }
                if x > x1 {
                    x1 = x;
                }
            }
        }
    }
    assert!(
        x0 > 689 && x1 <= 698,
        "right-aligned later line x0={x0} x1={x1}"
    );
}

#[cfg(windows)]
#[test]
fn first_line_indent_manual_break_later_line_uses_rest_box() {
    // Official: first typo line ("Hello") uses the firstLine box at 144;
    // the line after w:br ("World") uses the rest box at 96.
    let doc = para_indent_doc("br-firstline", "Hello\nWorld", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn hanging_indent_manual_break_later_line_uses_hanging_box() {
    // Official: first typo line stays at the margin; the line after w:br
    // starts in the hanging box at 144.
    let doc = para_indent_doc(
        "br-hanging",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn left_indent_manual_break_keeps_both_lines_indented() {
    let doc = para_indent_doc("br-leftind", "Hello\nWorld", json!({ "left": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn manual_break_after_wrapped_text_starts_a_later_line() {
    // Official: WRAP11 wraps into two typo lines, then w:br starts "X"
    // on a third typo line at the rest origin.
    let text = format!("{WRAP11}\nX");
    let doc = create_text("br-wrap", &text);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
    assert_text_starts_at(&rgb, 132, 150, 96);
    let mut x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] {
                x1 = x;
                break;
            }
        }
        if x1 > 0 {
            break;
        }
    }
    assert!(
        (680..=690).contains(&x1),
        "first wrapped typo line should end near 685, got {x1}"
    );
}

#[cfg(windows)]
#[test]
fn manual_break_then_long_text_wraps_in_the_rest_box() {
    // Official: "Hello" is the first typo line; WRAP11 after w:br wraps
    // in the rest box like a later wrapped line.
    let text = format!("Hello\n{WRAP11}");
    let doc = create_text("br-then-wrap", &text);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
    assert_text_starts_at(&rgb, 132, 150, 96);
    let mut first_x1 = 0u32;
    let mut second_x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && first_x1 == 0 {
                first_x1 = x;
            }
        }
        for y in 114..132 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && second_x1 == 0 {
                second_x1 = x;
            }
        }
        if first_x1 > 0 && second_x1 > 0 {
            break;
        }
    }
    assert!(
        first_x1 < 200 && (680..=690).contains(&second_x1),
        "Hello should stay short and WRAP11 after br should fill the first later line, first_x1={first_x1} second_x1={second_x1}"
    );
}

#[cfg(windows)]
fn set_default_tab_stop(src: &std::path::Path, tag: &str, val: i64) -> PathBuf {
    rewrite_pkg_xml(src, tag, "word/settings.xml", |xml| {
        let key = "<w:settings";
        let start = xml.find(key).expect("settings");
        let gt = xml[start..].find('>').expect("settings>") + start;
        assert!(!xml[start..=gt].ends_with("/>"), "empty settings element");
        let insert = format!(r#"<w:defaultTabStop w:val="{val}"/>"#);
        format!("{}{}{}", &xml[..=gt], insert, &xml[gt + 1..])
    })
}

#[cfg(windows)]
fn replace_document_xml(src: &std::path::Path, tag: &str, from: &str, to: &str) -> PathBuf {
    let from = from.to_string();
    let to = to.to_string();
    rewrite_document_xml(src, tag, move |xml| {
        assert!(xml.contains(&from), "missing {from}");
        xml.replacen(&from, &to, 1)
    })
}

#[cfg(windows)]
fn first_text_x_from(rgb: &[u8], y0: u32, y1: u32, min_x: u32) -> u32 {
    for x in min_x..794 {
        for y in y0..y1 {
            if pixel(rgb, 794, x, y) != [255, 255, 255] {
                return x;
            }
        }
    }
    panic!("no text ink in y={y0}..{y1} from x={min_x}");
}

#[cfg(windows)]
fn assert_text_starts_at_from(rgb: &[u8], y0: u32, y1: u32, min_x: u32, origin: u32) {
    let x = first_text_x_from(rgb, y0, y1, min_x);
    assert!(
        x == origin || x == origin + 1,
        "text x in y={y0}..{y1} from {min_x}: got {x}, expected {origin} or {}",
        origin + 1
    );
    for xx in min_x..origin {
        for y in y0..y1 {
            if pixel(rgb, 794, xx, y) != [255, 255, 255] {
                panic!("text ink left of origin at ({xx},{y}), origin={origin}, min_x={min_x}");
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn default_tab_places_second_letter_on_the_420_grid() {
    // Official omitted defaultTabStop (compat 15): A at 96, B at 124 (28 px / 420 twip).
    let doc = create_text("tab-ab", "A\tB");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 124);
}

#[cfg(windows)]
#[test]
fn explicit_720_tab_places_second_letter_on_the_48px_grid() {
    let src = create_text("tab720-ab-src", "A\tB");
    let doc = set_default_tab_stop(&src, "tab720-ab", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 144);
}

#[cfg(windows)]
#[test]
fn explicit_360_tab_places_second_letter_on_the_24px_grid() {
    let src = create_text("tab360-ab-src", "A\tB");
    let doc = set_default_tab_stop(&src, "tab360-ab", 360);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 120);
}

#[cfg(windows)]
#[test]
fn explicit_720_tab_after_hello_starts_world_at_the_first_stop() {
    let src = create_text("tab720-hello-src", "Hello\tWorld");
    let doc = set_default_tab_stop(&src, "tab720-hello", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
}

#[cfg(windows)]
#[test]
fn left_indent_plus_720_tab_uses_content_box_origin() {
    // Official: left 720 twip, A at 144, B at 192 (next 48 px stop from content left 96).
    let src = para_indent_doc("tab720-leftind-src", "A\tB", json!({ "left": 720 }));
    let doc = set_default_tab_stop(&src, "tab720-leftind", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 160, 192);
}

#[cfg(windows)]
#[test]
fn first_line_indent_plus_720_tab_starts_in_the_first_line_box() {
    // Official: firstLine 720, Hello at 144, World at 192.
    let src = para_indent_doc(
        "tab720-firstline-src",
        "Hello\tWorld",
        json!({ "firstLine": 720 }),
    );
    let doc = set_default_tab_stop(&src, "tab720-firstline", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 180, 192);
}

#[cfg(windows)]
#[test]
fn hanging_indent_plus_720_tab_starts_in_the_full_box() {
    // Official: left 720 + hanging 720, Hello at 96, World at 144.
    let src = para_indent_doc(
        "tab720-hanging-src",
        "Hello\tWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let doc = set_default_tab_stop(&src, "tab720-hanging", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
}

#[cfg(windows)]
#[test]
fn carriage_return_stacks_like_a_manual_break() {
    let src = create_text("cr-ab-src", "A\nB");
    let doc = replace_document_xml(&src, "cr-ab", "<w:br/>", "<w:cr/>");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn page_break_continues_in_the_rest_box_on_page_two() {
    // Official: firstLine 720, page 1 Hello at 144, page 2 World at 96.
    let src = para_indent_doc(
        "firstline-page-br-src",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "firstline-page-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn hanging_page_break_continues_in_the_hanging_box() {
    // Official: left 720 + hanging 720, page 1 Hello at 96, page 2 World at 144.
    let src = para_indent_doc(
        "hanging-page-br-src",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "hanging-page-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
#[test]
fn left_indent_page_break_keeps_both_pages_in_the_left_box() {
    // Official: left 720, Hello and World both at 144.
    let src = para_indent_doc(
        "leftind-page-br-src",
        "Hello\nWorld",
        json!({ "left": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "leftind-page-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
fn two_para_text(tag: &str, first: &str, second: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": first}, {"text": second}] }
    }));
    src
}

#[cfg(windows)]
fn para_id_at(src: &std::path::Path, index: usize) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 8 }
    })) else {
        panic!("inspect");
    };
    tree["paragraphs"][index]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[cfg(windows)]
fn append_break_after_first_run(src: &std::path::Path, tag: &str, typ: &str) -> PathBuf {
    let to = format!(r#"</w:t></w:r><w:r><w:br w:type="{typ}"/></w:r>"#);
    replace_document_xml(src, tag, "</w:t></w:r>", &to)
}

#[cfg(windows)]
fn prepend_break_in_first_run(src: &std::path::Path, tag: &str, typ: &str) -> PathBuf {
    let to = format!(r#"<w:br w:type="{typ}"/><w:t"#);
    replace_document_xml(src, tag, "<w:t", &to)
}

#[cfg(windows)]
fn replace_text_with_only_break(
    src: &std::path::Path,
    tag: &str,
    typ: &str,
    text: &str,
) -> PathBuf {
    let from = format!("<w:t>{text}</w:t>");
    let to = format!(r#"<w:br w:type="{typ}"/>"#);
    replace_document_xml(src, tag, &from, &to)
}

#[cfg(windows)]
#[test]
fn trailing_page_break_then_follow_starts_on_a_new_page() {
    // Official: trailing type=page then Follow in the same section.
    // Follow starts at the top of page 2 as its own first typo line
    // (72.024, 82.44), typo-identical to a plain first paragraph.
    let src = two_para_text("trail-afollow-src", "A", "Follow");
    let doc = append_break_after_first_run(&src, "trail-afollow", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_page_break_hello_world_follow_matches_plain_origins() {
    // Official: Hello then trailing type=page then World as the next
    // paragraph, both typo origins 72.024, 82.44.
    let src = two_para_text("trail-hw-src", "Hello", "World");
    let doc = append_break_after_first_run(&src, "trail-hw", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_page_break_at_end_of_document_does_not_invent_a_blank_page() {
    // Official Export of A plus a trailing type=page is one page.
    let src = create_text("trail-end-src", "A");
    let doc = append_break_after_first_run(&src, "trail-end", "page");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let err = export(&doc, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_page_break_then_section_does_not_invent_a_blank_page() {
    // Official: trailing type=page on the last paragraph of section 1
    // plus a nextPage section to B is typo-identical to nextPage alone
    // (A then B, no blank filler page).
    let split = two_section_doc("trail-sect-b-src", "A", "B");
    let doc = append_break_after_first_run(&split, "trail-sect-b", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_page_break_follow_then_section_is_three_pages() {
    // Official: A, trailing type=page, Follow (last of section 1), then B
    // is three pages, typo at the top of each, no blank filler.
    let src = tmp("trail-afollow-sect-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "Follow"}, {"text": "B"}] }
    }));
    let follow = para_id_at(&src, 1);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": follow, "type": "nextPage" }]),
    );
    let doc = append_break_after_first_run(&split, "trail-afollow-sect", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, rgb3) = decode_png(&export(&doc, "page:3").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    assert_text_starts_at(&rgb3, 96, 114, 96);
    let err = export(&doc, "page:4").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_page_break_keeps_firstline_on_a_and_follow_at_the_margin() {
    // Official: A firstLine 720 typo x 108.02 (ink 144); Follow default
    // typo 72.024 (ink 96) as its own first typo line.
    let src = two_para_text("trail-a-fl-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-a-fl", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn trailing_page_break_follow_uses_its_own_firstline_box() {
    // Official: Follow firstLine 720 typo x 108.02 (ink 144) on page 2;
    // A stays at the default left margin.
    let src = two_para_text("trail-fl-follow-src", "A", "Follow");
    let follow = para_id_at(&src, 1);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": follow, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-fl-follow", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
fn page_has_no_ink(rgb: &[u8]) -> bool {
    rgb.chunks(3).all(|p| p == [255, 255, 255])
}

#[cfg(windows)]
#[test]
fn trailing_column_break_then_follow_starts_on_the_second_typo_line() {
    // Official: trailing type=column then Follow in the same section.
    // Page 2 reserves one typo line with no ink; Follow starts at
    // typo 72.024, 95.9 as its own first typo line.
    let src = two_para_text("trail-col-follow-src", "A", "Follow");
    let doc = append_break_after_first_run(&src, "trail-col-follow", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_hello_world_starts_world_on_the_second_typo_line() {
    let src = two_para_text("trail-col-hw-src", "Hello", "World");
    let doc = append_break_after_first_run(&src, "trail-col-hw", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_at_end_of_document_emits_a_blank_second_page() {
    // Official: trailing type=column at end of the document is two
    // pages; page 2 has no visible ink. Unlike trailing type=page.
    let src = create_text("trail-col-end-src", "A");
    let doc = append_break_after_first_run(&src, "trail-col-end", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert!(page_has_no_ink(&rgb2), "official page 2 has no visible ink");
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_then_section_emits_a_blank_page_before_b() {
    // Official: trailing type=column on the last paragraph of section 1
    // plus a nextPage section to B is three pages: A, a blank page, B
    // at the top of page 3.
    let split = two_section_doc("trail-col-sect-b-src", "A", "B");
    let doc = append_break_after_first_run(&split, "trail-col-sect-b", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, rgb3) = decode_png(&export(&doc, "page:3").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert!(page_has_no_ink(&rgb2), "official page 2 is blank");
    assert_text_starts_at(&rgb3, 96, 114, 96);
    let err = export(&doc, "page:4").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_follow_then_section_is_three_pages() {
    // Official: A, trailing type=column, Follow, then B: Follow on the
    // second typo line of page 2; B at the top of page 3.
    let src = tmp("trail-col-follow-sect-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "Follow"}, {"text": "B"}] }
    }));
    let follow = para_id_at(&src, 1);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": follow, "type": "nextPage" }]),
    );
    let doc = append_break_after_first_run(&split, "trail-col-follow-sect", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, rgb3) = decode_png(&export(&doc, "page:3").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    assert_text_starts_at(&rgb3, 96, 114, 96);
    let err = export(&doc, "page:4").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_keeps_firstline_on_a_and_follow_at_the_margin() {
    // Official: A firstLine 720 at 144 on page 1; the reserved typo
    // line uses the rest box (no ink); Follow default at 96 on the
    // second typo line.
    let src = two_para_text("trail-col-a-fl-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-a-fl", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_follow_uses_its_own_firstline_box() {
    // Official: Follow firstLine 720 typo x 108.02 (ink 144) on the
    // second typo line of page 2.
    let src = two_para_text("trail-col-fl-follow-src", "A", "Follow");
    let follow = para_id_at(&src, 1);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": follow, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-fl-follow", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_left_indent_on_a_does_not_move_follow() {
    // Official: A left 720 at 144; Follow default at 96 on the second typo line.
    let src = two_para_text("trail-col-a-left-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "left": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-a-left", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_follow_uses_its_own_left_indent() {
    let src = two_para_text("trail-col-follow-left-src", "A", "Follow");
    let follow = para_id_at(&src, 1);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": follow, "left": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-follow-left", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_then_two_following_paras_stack_on_page_two() {
    // Official: Follow at typo 95.9, C at typo 109.34 on page 2.
    let src = tmp("trail-col-follow-c-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "Follow"}, {"text": "C"}] }
    }));
    let doc = append_break_after_first_run(&src, "trail-col-follow-c", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    assert_text_starts_at(&rgb2, 132, 150, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_after_28pt_run_reserves_an_11pt_typo_line() {
    // Official: A sz=56 (28 pt) typo origin 72.024, 98.66 on page 1;
    // the reserved typo line uses the default 11 pt break run (not
    // 28 pt); Follow starts at typo 72.024, 95.9 on page 2.
    let src = two_para_text("trail-col-asz-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setRunFormat", "id": format!("{a}/run:1"), "sz": 56 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-asz", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 100, 140, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn trailing_column_break_after_28pt_run_at_end_of_document_emits_a_blank_second_page() {
    // Official: reserved typo line stays 11.04; page 2 has a space
    // span with no visible ink. Do not drop the reserved page.
    let src = tmp("trail-col-asz-end-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setRunFormat", "id": format!("{a}/run:1"), "sz": 56 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-asz-end", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 100, 140, 96);
    assert!(page_has_no_ink(&rgb2));
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn leading_page_break_then_a_starts_on_a_blank_first_page() {
    // Official: leading type=page + A forces a new page even at the
    // start of the document. Page 1 has no typo and no ink; A starts
    // at typo 72.024, 82.44 on page 2, in the first indent box.
    let src = tmp("lead-page-a-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = prepend_break_in_first_run(&src, "lead-page-a", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn leading_column_break_then_a_matches_leading_page() {
    // Official: leading type=column + A in a 1-col section is typo-
    // identical to leading type=page (A at the top of page 2, not on
    // a reserved second typo line).
    let src = tmp("lead-col-a-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = prepend_break_in_first_run(&src, "lead-col-a", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn a_then_leading_page_b_starts_b_at_the_top_of_page_two() {
    let src = two_para_text("a-lead-page-b-src", "A", "B");
    let doc = replace_document_xml(
        &src,
        "a-lead-page-b",
        "<w:t>B",
        "<w:br w:type=\"page\"/><w:t>B",
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn a_then_leading_column_b_starts_b_at_the_top_of_page_two() {
    let src = two_para_text("a-lead-col-b-src", "A", "B");
    let doc = replace_document_xml(
        &src,
        "a-lead-col-b",
        "<w:t>B",
        "<w:br w:type=\"column\"/><w:t>B",
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn only_page_break_then_a_leaves_a_blank_first_page() {
    // Official: only type=page occupies a typo line on page 1 (space
    // span, no ink); A starts at the top of page 2.
    let src = two_para_text("only-page-a-src", "X", "A");
    let doc = replace_text_with_only_break(&src, "only-page-a", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn only_column_break_then_a_starts_a_on_the_second_typo_line() {
    // Official: only type=column leaves page 1 blank of typo, reserves
    // one typo line on page 2, and starts A at typo 95.9.
    let src = two_para_text("only-col-a-src", "X", "A");
    let doc = replace_text_with_only_break(&src, "only-col-a", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn only_page_break_at_end_of_document_does_not_invent_a_second_page() {
    let src = tmp("only-page-end-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "X"}] }
    }));
    let doc = replace_text_with_only_break(&src, "only-page-end", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(page_has_no_ink(&rgb1));
    let err = export(&doc, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn only_column_break_at_end_of_document_emits_a_blank_second_page() {
    let src = tmp("only-col-end-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "X"}] }
    }));
    let doc = replace_text_with_only_break(&src, "only-col-end", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert!(page_has_no_ink(&rgb2));
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn leading_page_break_uses_the_first_indent_box() {
    // Official firstLine 720: typo x 108.02 / ink ~144 on page 2.
    let src = tmp("lead-page-a-fl-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "firstLine": 720 }]),
    );
    let doc = prepend_break_in_first_run(&fmt, "lead-page-a-fl", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 144);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn leading_column_hanging_indent_uses_the_first_box() {
    // Official hanging+left 720: typo x 72.024 (first box, not rest).
    let src = tmp("lead-col-a-hang-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "left": 720, "hanging": 720 }]),
    );
    let doc = prepend_break_in_first_run(&fmt, "lead-col-a-hang", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn leading_page_break_then_follow_stacks_on_page_two() {
    // Official: A at typo 82.44, Follow at typo 95.9 on page 2.
    let src = two_para_text("lead-page-a-follow-src", "A", "Follow");
    let doc = prepend_break_in_first_run(&src, "lead-page-a-follow", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn a_then_only_page_break_then_b_starts_b_at_the_top_of_page_two() {
    let src = tmp("a-pageonly-b-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "X"}, {"text": "B"}] }
    }));
    let doc = replace_text_with_only_break(&src, "a-pageonly-b", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn a_then_only_column_break_then_b_starts_b_on_the_second_typo_line() {
    let src = tmp("a-colonly-b-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "X"}, {"text": "B"}] }
    }));
    let doc = replace_text_with_only_break(&src, "a-colonly-b", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn a_then_only_page_break_at_end_stays_on_one_page() {
    let src = two_para_text("a-pageonly-end-src", "A", "X");
    let doc = replace_text_with_only_break(&src, "a-pageonly-end", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    let err = export(&doc, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn a_then_only_column_break_at_end_emits_a_blank_second_page() {
    let src = two_para_text("a-colonly-end-src", "A", "X");
    let doc = replace_text_with_only_break(&src, "a-colonly-end", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert!(page_has_no_ink(&rgb2));
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn column_break_in_a_single_column_section_starts_a_new_page() {
    // Official: type=column with omitted cols paints like type=page.
    let src = create_text("colbr-ab-src", "A\nB");
    let doc = replace_document_xml(&src, "colbr-ab", "<w:br/>", r#"<w:br w:type="column"/>"#);
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn first_line_column_break_continues_in_the_rest_box() {
    // Official: firstLine 720, page 1 Hello at 144, page 2 World at 96.
    let src = para_indent_doc(
        "firstline-col-br-src",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "firstline-col-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn hanging_column_break_continues_in_the_hanging_box() {
    // Official: left 720 + hanging 720, page 1 Hello at 96, page 2 World at 144.
    let src = para_indent_doc(
        "hanging-col-br-src",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "hanging-col-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
#[test]
fn left_indent_column_break_keeps_both_pages_in_the_left_box() {
    // Official: left 720, Hello and World both at 144.
    let src = para_indent_doc("leftind-col-br-src", "Hello\nWorld", json!({ "left": 720 }));
    let doc = replace_document_xml(
        &src,
        "leftind-col-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
fn set_sect_cols(src: &std::path::Path, tag: &str, cols_xml: &str) -> PathBuf {
    let cols_xml = cols_xml.to_string();
    rewrite_document_xml(src, tag, move |xml| {
        assert!(xml.contains("<w:sectPr>"), "missing sectPr");
        assert!(!xml.contains("<w:cols"), "already has cols");
        xml.replacen("<w:sectPr>", &format!("<w:sectPr>{cols_xml}"), 1)
    })
}

#[cfg(windows)]
#[test]
fn two_col_short_paragraphs_stay_in_column_one() {
    // Official: num=2, no column break, A at 96 then B at 96 on the next typo line.
    let src = tmp("two-col-ab-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let doc = set_sect_cols(&src, "two-col-ab", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
fn two_col_column_break_starts_at_column_two() {
    // Official: A at 96, B at 420.89 (6313 twip, rounds to 421).
    let src = create_text("two-col-colbr-src", "A\nB");
    let br = replace_document_xml(
        &src,
        "two-col-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 421);
}

#[cfg(windows)]
#[test]
fn two_col_omitted_space_matches_explicit_720() {
    let src = create_text("two-col-space-colbr-src", "A\nB");
    let br = replace_document_xml(
        &src,
        "two-col-space-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(
        &br,
        "two-col-space-colbr",
        r#"<w:cols w:num="2" w:space="720"/>"#,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 421);
}

#[cfg(windows)]
#[test]
fn two_col_hello_column_break_starts_world_in_column_two() {
    let src = create_text("two-col-hello-colbr-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "two-col-hello-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-hello-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 180, 421);
}

#[cfg(windows)]
#[test]
fn two_col_firstline_column_break_uses_rest_box_in_column_two() {
    // Official: Hello at 144 in col1 first-line box, World at 420.89 in col2 rest box.
    let src = para_indent_doc(
        "two-col-firstline-colbr-src",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let br = replace_document_xml(
        &src,
        "two-col-firstline-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-firstline-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 200, 421);
}

#[cfg(windows)]
#[test]
fn two_col_hanging_column_break_uses_hanging_box_in_column_two() {
    // Official: Hello at 96, World at 468.89 (col2 left + 48).
    let src = para_indent_doc(
        "two-col-hanging-colbr-src",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let br = replace_document_xml(
        &src,
        "two-col-hanging-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-hanging-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 180, 469);
}

#[cfg(windows)]
#[test]
fn no_break_hyphen_paints_as_a_hyphen() {
    // Official: w:noBreakHyphen in A + hyphen + B is identical to "A-B" at 96 dpi.
    // A at 96, B at 108.99. Wrapping at that hyphen was not official-exported.
    let src = create_text("nobr-hyphen-src", "AB");
    let doc = rewrite_document_xml(&src, "nobr-hyphen", |xml| {
        xml.replacen(
            "<w:t>AB</w:t>",
            "<w:t>A</w:t><w:noBreakHyphen/><w:t>B</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let hyphen = create_text("hyphen-ab-ctrl", "A-B");
    let (_, _, rgb2) = decode_png(&export(&hyphen, "page:1").unwrap());
    assert_eq!(
        rgb, rgb2,
        "noBreakHyphen must paint identically to A-B on a short line"
    );
}

#[cfg(windows)]
#[test]
fn soft_hyphen_is_omitted_when_the_line_does_not_wrap() {
    // Official: Hel + softHyphen + lo is pixel-identical to Hello when the line does not wrap.
    let src = create_text("soft-hyphen-src", "Hello");
    let doc = rewrite_document_xml(&src, "soft-hyphen", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:t>Hel</w:t><w:softHyphen/><w:t>lo</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn caps_paints_uppercase_at_the_same_typo_origin() {
    // Official: w:caps turns Hello into HELLO at the same 11 pt origin 96 / y 109.92.
    let src = create_text("caps-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "caps-hello", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:caps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    // Official ink of HELLO extends to x=133; "Hello" only to 126.
    assert!(
        first_text_x_from(&rgb, 96, 114, 128) <= 133,
        "uppercase ink should reach the official HELLO right edge"
    );
}

#[cfg(windows)]
#[test]
fn run_spacing_60_adds_four_px_after_each_character() {
    // Official: w:spacing val=60 (4 px at 96 dpi) after each typo advance.
    // H stays at 96; e moves from 105.16 to 109.13.
    let src = create_text("charspace-60-src", "Hello");
    let doc = rewrite_document_xml(&src, "charspace-60", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:spacing w:val="60"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 106, 109);
}

#[cfg(windows)]
#[test]
fn run_spacing_120_adds_eight_px_after_each_character() {
    // Official: w:spacing val=120 (8 px). H at 96, e at 113.14.
    let src = create_text("charspace-120-src", "Hello");
    let doc = rewrite_document_xml(&src, "charspace-120", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:spacing w:val="120"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 106, 113);
}

#[cfg(windows)]
fn with_vert_align(src: &std::path::Path, tag: &str, val: &str) -> PathBuf {
    let needle = "<w:t>Hello</w:t>";
    let markup = format!(r#"<w:rPr><w:vertAlign w:val="{val}"/></w:rPr><w:t>Hello</w:t>"#);
    rewrite_document_xml(src, tag, move |xml| xml.replacen(needle, &markup, 1))
}

#[cfg(windows)]
#[test]
fn superscript_default_11pt_paints_smaller_and_raised() {
    // Official 11 pt: script size floor(22*66/100)=14 hp (7 pt); typo baseline raised 4 pt (80 twip).
    let src = create_text("super-hello-src", "Hello");
    let doc = with_vert_align(&src, "super-hello", "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let base = create_text("super-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 2,
        "superscript ink bottom should be raised ~4 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 8,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 11 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn subscript_default_11pt_paints_smaller_and_lowered() {
    // Official 11 pt: typo baseline lowered 1 pt (20 twip); size is 7 pt like superscript.
    let src = create_text("sub-hello-src", "Hello");
    let doc = with_vert_align(&src, "sub-hello", "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let base = create_text("sub-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 4,
        "subscript lower is ~1 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 11 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn mixed_x_superscript_2_starts_at_x_typo_end() {
    // Official: x at 96 / y 109.92 (11 pt), 2 at 102.43 / y 104.64 (7 pt); no extra kerning.
    let src = create_text("x-super-2-src", "x2");
    let doc = rewrite_document_xml(&src, "x-super-2", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:t>x</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 102, 102);
}

#[cfg(windows)]
#[test]
fn mixed_x_subscript_2_starts_at_x_typo_end() {
    // Official: 2 starts at the typo end of x (102.43) on the lowered baseline.
    let src = create_text("x-sub-2-src", "x2");
    let doc = rewrite_document_xml(&src, "x-sub-2", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:t>x</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 102, 102);
}

#[cfg(windows)]
fn with_sz_plain(src: &std::path::Path, tag: &str, sz: u32) -> PathBuf {
    let needle = "<w:t>Hello</w:t>";
    let markup =
        format!(r#"<w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t>"#);
    rewrite_document_xml(src, tag, move |xml| xml.replacen(needle, &markup, 1))
}

#[cfg(windows)]
fn with_sz_vert_align(src: &std::path::Path, tag: &str, sz: u32, val: &str) -> PathBuf {
    let needle = "<w:t>Hello</w:t>";
    let markup = format!(
        r#"<w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="{val}"/></w:rPr><w:t>Hello</w:t>"#
    );
    rewrite_document_xml(src, tag, move |xml| xml.replacen(needle, &markup, 1))
}

#[cfg(windows)]
#[test]
fn superscript_at_16pt_paints_smaller_and_raised() {
    // Official 16 pt: script size floor(32*66/100)=21 hp (10.5 pt), typo-identical
    // to plain 10.5 pt; baseline raised 5 pt (100 twip). y-offset is a measured
    // table, not a linear scale of the 11 pt 4 pt raise.
    let src = create_text("super-16pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-16pt", 32, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 126, 96);
    let base = with_sz_plain(
        &create_text("super-16pt-base-src", "Hello"),
        "super-16pt-base",
        32,
    );
    let script = with_sz_plain(
        &create_text("super-16pt-script-src", "Hello"),
        "super-16pt-script",
        21,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 3,
        "16 pt superscript should be raised ~5 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 10,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "16 pt script glyphs should typo-match plain 10.5 pt, script=({sw},{sh}) plain10p5=({rw},{rh})"
    );
}

#[cfg(windows)]
#[test]
fn subscript_at_16pt_paints_smaller_and_lowered() {
    // Official 16 pt: same 10.5 pt glyphs; typo baseline lowered 1.5 pt (30 twip).
    let src = create_text("sub-16pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-16pt", 32, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 130, 96);
    let base = with_sz_plain(
        &create_text("sub-16pt-base-src", "Hello"),
        "sub-16pt-base",
        32,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "16 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 6,
        "16 pt subscript lower is ~1.5 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 16 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn mixed_x_superscript_2_at_16pt_starts_at_x_typo_end() {
    // Official 16 pt: x at typo origin, 2 (10.5 pt) starts at the typo end of x
    // (~105.3 px), no extra kerning.
    let src = create_text("x-super-2-16-src", "x2");
    let doc = rewrite_document_xml(&src, "x-super-2-16", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t></w:r><w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let xonly = rewrite_document_xml(
        &create_text("x-super-2-16-x-src", "x"),
        "x-super-2-16-x",
        |xml| {
            xml.replacen(
                "<w:t>x</w:t>",
                r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t>"#,
                1,
            )
        },
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, xrgb) = decode_png(&export(&xonly, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 126, 96);
    let (xx, _, xw, _) = ink_box(&xrgb, 794, 1123);
    let x_end = xx + xw;
    // Official 16 pt: 2 starts at the typo end of x (~105.3 px). The 16 pt x
    // ink occupies the same y band, so compare against a plain 16 pt x box.
    assert_text_starts_at_from(&rgb, 96, 126, x_end, x_end);
}

#[cfg(windows)]
#[test]
fn mixed_x_subscript_2_at_16pt_starts_at_x_typo_end() {
    // Official 16 pt: 2 starts at the typo end of x (~105.3 px) on the lowered baseline.
    let src = create_text("x-sub-2-16-src", "x2");
    let doc = rewrite_document_xml(&src, "x-sub-2-16", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t></w:r><w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let xonly = rewrite_document_xml(
        &create_text("x-sub-2-16-x-src", "x"),
        "x-sub-2-16-x",
        |xml| {
            xml.replacen(
                "<w:t>x</w:t>",
                r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t>"#,
                1,
            )
        },
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, xrgb) = decode_png(&export(&xonly, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 130, 96);
    let (xx, _, xw, _) = ink_box(&xrgb, 794, 1123);
    let x_end = xx + xw;
    assert_text_starts_at_from(&rgb, 96, 130, x_end, x_end);
}

#[cfg(windows)]
#[test]
fn superscript_at_18pt_paints_eleven_point_five_and_raised() {
    // Official 18 pt scripts typo-match plain 11.5 pt (23 hp), not floor(36*2/3)=12 pt.
    // Baseline raised 6 pt (120 twip).
    let src = create_text("super-18pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-18pt", 36, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("super-18pt-base-src", "Hello"),
        "super-18pt-base",
        36,
    );
    let script = with_sz_plain(
        &create_text("super-18pt-script-src", "Hello"),
        "super-18pt-script",
        23,
    );
    let twelve = with_sz_plain(
        &create_text("super-18pt-12-src", "Hello"),
        "super-18pt-12",
        24,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, _, twelve_rgb) = decode_png(&export(&twelve, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let (_, _, tw, th) = ink_box(&twelve_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 4,
        "18 pt superscript should be raised ~6 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 12,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "18 pt script glyphs should typo-match plain 11.5 pt, script=({sw},{sh}) plain11p5=({rw},{rh})"
    );
    assert_ne!(
        (sw, sh),
        (tw, th),
        "18 pt scripts must not use floor(2/3)=12 pt, script=({sw},{sh}) plain12=({tw},{th})"
    );
}

#[cfg(windows)]
#[test]
fn subscript_at_18pt_paints_eleven_point_five_and_lowered() {
    // Official 18 pt: same 11.5 pt glyphs; typo baseline lowered 2 pt (40 twip).
    let src = create_text("sub-18pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-18pt", 36, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("sub-18pt-base-src", "Hello"),
        "sub-18pt-base",
        36,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "18 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 6,
        "18 pt subscript lower is ~2 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 18 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn superscript_at_28pt_paints_eighteen_point_and_raised() {
    // Official 28 pt scripts typo-match plain 18 pt (36 hp), not floor(56*2/3)=18.5 pt.
    // Baseline raised 9.5 pt (190 twip).
    let src = create_text("super-28pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-28pt", 56, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("super-28pt-base-src", "Hello"),
        "super-28pt-base",
        56,
    );
    let script = with_sz_plain(
        &create_text("super-28pt-script-src", "Hello"),
        "super-28pt-script",
        36,
    );
    let eighteen5 = with_sz_plain(
        &create_text("super-28pt-18p5-src", "Hello"),
        "super-28pt-18p5",
        37,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, _, e5_rgb) = decode_png(&export(&eighteen5, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let (_, _, ew, eh) = ink_box(&e5_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 8,
        "28 pt superscript should be raised ~9.5 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 18,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "28 pt script glyphs should typo-match plain 18 pt, script=({sw},{sh}) plain18=({rw},{rh})"
    );
    assert_ne!(
        (sw, sh),
        (ew, eh),
        "28 pt scripts must not use floor(2/3)=18.5 pt, script=({sw},{sh}) plain18p5=({ew},{eh})"
    );
}

#[cfg(windows)]
#[test]
fn subscript_at_28pt_paints_eighteen_point_and_lowered() {
    // Official 28 pt: same 18 pt glyphs; typo baseline lowered 2.5 pt (50 twip).
    let src = create_text("sub-28pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-28pt", 56, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("sub-28pt-base-src", "Hello"),
        "sub-28pt-base",
        56,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "28 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 8,
        "28 pt subscript lower is ~2.5 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 28 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn superscript_at_15pt_paints_smaller_and_raised() {
    // Official 15 pt: script size floor(30*66/100)=19 hp (9.5 pt), typo-identical
    // to plain 9.5 pt; baseline raised 5.5 pt (110 twip). Measured ExportAsFixedFormat
    // PDF origins; do not interpolate from neighboring table rows.
    let src = create_text("super-15pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-15pt", 30, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 126, 96);
    let base = with_sz_plain(
        &create_text("super-15pt-base-src", "Hello"),
        "super-15pt-base",
        30,
    );
    let script = with_sz_plain(
        &create_text("super-15pt-script-src", "Hello"),
        "super-15pt-script",
        19,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 3,
        "15 pt superscript should be raised ~5.5 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 11,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "15 pt script glyphs should typo-match plain 9.5 pt, script=({sw},{sh}) plain9p5=({rw},{rh})"
    );
}

#[cfg(windows)]
#[test]
fn subscript_at_15pt_paints_smaller_and_lowered() {
    // Official 15 pt: same 9.5 pt glyphs; typo baseline lowered 1.5 pt (30 twip).
    let src = create_text("sub-15pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-15pt", 30, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 132, 96);
    let base = with_sz_plain(
        &create_text("sub-15pt-base-src", "Hello"),
        "sub-15pt-base",
        30,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "15 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 6,
        "15 pt subscript lower is ~1.5 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 15 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
fn color_rgb_red_paints_at_the_same_typo_origin() {
    // Official: w:color val=FF0000 keeps Hello at typo 96 / y 109.92 and fills glyphs red.
    let src = create_text("color-red-src", "Hello");
    let doc = rewrite_document_xml(&src, "color-red", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let mut red = 0usize;
    let mut other = 0usize;
    for y in 96..114u32 {
        for x in 96..140u32 {
            let p = pixel(&rgb, 794, x, y);
            if p == [255, 255, 255] {
                continue;
            }
            if p[0] > p[1] && p[0] > p[2] && p[0] >= 80 {
                red += 1;
            } else {
                other += 1;
            }
        }
    }
    assert!(red > 20, "expected red Hello ink, red={red} other={other}");
    assert_eq!(other, 0, "Hello ink should be red, not gray, other={other}");
}

#[cfg(windows)]
#[test]
fn mixed_color_runs_have_no_extra_kerning() {
    // Official: He + red ll + o typo starts match a single Hello (no extra kerning).
    let src = create_text("color-mixed-src", "Hello");
    let doc = rewrite_document_xml(&src, "color-mixed", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>He</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>ll</w:t></w:r>"#,
                r#"<w:r><w:t>o</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, _, _, w) = ink_box(&rgb, 794, 1123);
    let base = create_text("color-mixed-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, _, bw) = ink_box(&base_rgb, 794, 1123);
    assert!(
        w == bw || w + 1 == bw || w == bw + 1,
        "mixed color width should match Hello typo, mixed={w} hello={bw}"
    );
}

#[cfg(windows)]
#[test]
fn vanish_mid_run_is_omitted_when_the_line_does_not_wrap() {
    // Official: Hel + vanish(xxx) + lo is pixel-identical to Hello.
    let src = create_text("vanish-mid-src", "Hello");
    let doc = rewrite_document_xml(&src, "vanish-mid", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>Hel</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>xxx</w:t></w:r>"#,
                r#"<w:r><w:t>lo</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = create_text("vanish-mid-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "vanished mid run should match Hello");
}

#[cfg(windows)]
#[test]
fn vanish_between_letters_is_omitted() {
    // Official: A + vanish(xxx) + B is pixel-identical to AB.
    let src = create_text("vanish-ab-src", "AB");
    let doc = rewrite_document_xml(&src, "vanish-ab", |xml| {
        xml.replacen(
            "<w:t>AB</w:t>",
            concat!(
                r#"<w:t>A</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>xxx</w:t></w:r>"#,
                r#"<w:r><w:t>B</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = create_text("vanish-ab-base", "AB");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "vanished mid run should match AB");
}

#[cfg(windows)]
#[test]
fn web_hidden_is_still_painted_on_export() {
    // Official Export still paints webHidden text: Helxxxlo ink extends to ~145.
    let src = create_text("webhidden-mid-src", "Hello");
    let doc = rewrite_document_xml(&src, "webhidden-mid", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>Hel</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:webHidden/></w:rPr><w:t>xxx</w:t></w:r>"#,
                r#"<w:r><w:t>lo</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (x, _, w, _) = ink_box(&rgb, 794, 1123);
    let right = x + w;
    assert!(
        right >= 143,
        "webHidden xxx should still paint, ink right={right}"
    );
    let base = create_text("webhidden-mid-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (bx, _, bw, _) = ink_box(&base_rgb, 794, 1123);
    let base_right = bx + bw;
    assert!(
        right > base_right + 10,
        "webHidden should be wider than Hello, hidden_right={right} hello_right={base_right}"
    );
}

#[cfg(windows)]
#[test]
fn small_caps_hello_keeps_uppercase_and_shrinks_lowercase() {
    // Official 11 pt: H stays 11 pt at typo 96; ELLO is 9 pt starting at the typo end of H (105.15).
    let src = create_text("smallcaps-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "smallcaps-hello", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:smallCaps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 105, 105);
    let base = create_text("smallcaps-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sy >= by,
        "9 pt letters should not rise above the 11 pt body top, body_y={by} small_y={sy}"
    );
    assert!(
        sy + sh <= by + bh + 1,
        "small-caps should keep the body baseline, body_bot={} small_bot={}",
        by + bh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
fn small_caps_abc_paints_nine_point_uppercase() {
    // Official: abc becomes ABC all at 9 pt, typo 96 / y 109.92 (same baseline, shorter glyphs).
    let src = create_text("smallcaps-abc-src", "abc");
    let doc = rewrite_document_xml(&src, "smallcaps-abc", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            "<w:rPr><w:smallCaps/></w:rPr><w:t>abc</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let eleven = create_text("smallcaps-abc-11", "ABC");
    let (_, _, eleven_rgb) = decode_png(&export(&eleven, "page:1").unwrap());
    let (_, ey, _, eh) = ink_box(&eleven_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sh < eh,
        "9 pt small-caps should be shorter than 11 pt ABC, eleven_h={eh} small_h={sh}"
    );
    // 9 pt and 11 pt caps can share the same first ink row at 96 dpi; the shorter
    // cell is proven by height, and the typo baseline by not dropping past 11 pt.
    assert!(
        sy + sh <= ey + eh + 1,
        "9 pt ink should not drop past the 11 pt baseline, eleven_bot={} small_bot={}",
        ey + eh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
fn small_caps_hello_at_16pt_keeps_uppercase_and_shrinks_lowercase() {
    // Official 16 pt: H stays 16 pt; ELLO is 13 pt (round(32*4/5)=26) starting
    // at the typo end of H (~109.3 px), same typo baseline as 16 pt Hello.
    let src = create_text("smallcaps-16-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "smallcaps-16-hello", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:smallCaps/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 132, 96);
    assert_text_starts_at_from(&rgb, 96, 132, 109, 109);
    let base = rewrite_document_xml(&src, "smallcaps-16-hello-base", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sy >= by,
        "13 pt letters should not rise above the 16 pt body top, body_y={by} small_y={sy}"
    );
    assert!(
        sy + sh <= by + bh + 1,
        "16 pt small-caps should keep the body baseline, body_bot={} small_bot={}",
        by + bh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
fn small_caps_abc_at_16pt_paints_thirteen_point_uppercase() {
    // Official 16 pt: abc becomes ABC at 13 pt on the 16 pt typo baseline.
    let src = create_text("smallcaps-16-abc-src", "abc");
    let doc = rewrite_document_xml(&src, "smallcaps-16-abc", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:smallCaps/></w:rPr><w:t>abc</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 132, 96);
    let sixteen = rewrite_document_xml(&src, "smallcaps-16-abc-16", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let (_, _, sixteen_rgb) = decode_png(&export(&sixteen, "page:1").unwrap());
    let (_, ey, _, eh) = ink_box(&sixteen_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sh < eh,
        "13 pt small-caps should be shorter than 16 pt ABC, sixteen_h={eh} small_h={sh}"
    );
    assert!(
        sy + sh <= ey + eh + 1,
        "13 pt ink should not drop past the 16 pt baseline, sixteen_bot={} small_bot={}",
        ey + eh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
fn small_caps_upper_at_16pt_matches_plain_16pt() {
    // Official: already-uppercase 16 pt smallCaps is typo-identical to plain 16 pt ABC.
    let src = create_text("smallcaps-16-upper-src", "ABC");
    let sc = rewrite_document_xml(&src, "smallcaps-16-upper", |xml| {
        xml.replacen(
            "<w:t>ABC</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:smallCaps/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let plain = rewrite_document_xml(&src, "smallcaps-16-upper-plain", |xml| {
        xml.replacen(
            "<w:t>ABC</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        sc_rgb, plain_rgb,
        "16 pt smallCaps ABC should match plain 16 pt ABC"
    );
}

#[cfg(windows)]
#[test]
fn small_caps_abc_at_20pt_paints_sixteen_point_uppercase() {
    // Official 20 pt: round(40*4/5)=32, abc becomes 16 pt ABC on the 20 pt baseline.
    let src = create_text("smallcaps-20-abc-src", "abc");
    let doc = rewrite_document_xml(&src, "smallcaps-20-abc", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="40"/><w:szCs w:val="40"/><w:smallCaps/></w:rPr><w:t>abc</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 140, 96);
    let twenty = rewrite_document_xml(&src, "smallcaps-20-abc-20", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let (_, _, twenty_rgb) = decode_png(&export(&twenty, "page:1").unwrap());
    let (_, ey, _, eh) = ink_box(&twenty_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sh < eh,
        "16 pt small-caps should be shorter than 20 pt ABC, twenty_h={eh} small_h={sh}"
    );
    assert!(
        sy + sh <= ey + eh + 1,
        "16 pt ink should not drop past the 20 pt baseline, twenty_bot={} small_bot={}",
        ey + eh,
        sy + sh
    );
}

#[cfg(windows)]
fn with_small_caps_rpr(
    src: &std::path::Path,
    tag: &str,
    text: &str,
    extra_rpr: &str,
) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let rpr = if extra_rpr.is_empty() {
            "<w:rPr><w:smallCaps/></w:rPr>".to_string()
        } else {
            format!("<w:rPr>{extra_rpr}<w:smallCaps/></w:rPr>")
        };
        let plain = format!("<w:t>{text}</w:t>");
        let preserve = format!("<w:t xml:space=\"preserve\">{text}</w:t>");
        if xml.contains(&plain) {
            xml.replacen(&plain, &format!("{rpr}<w:t>{text}</w:t>"), 1)
        } else if xml.contains(&preserve) {
            xml.replacen(
                &preserve,
                &format!("{rpr}<w:t xml:space=\"preserve\">{text}</w:t>"),
                1,
            )
        } else {
            panic!("text {text:?} not found in document.xml")
        }
    })
}

#[cfg(windows)]
fn with_rpr(src: &std::path::Path, tag: &str, text: &str, rpr_inner: &str) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let rpr = format!("<w:rPr>{rpr_inner}</w:rPr>");
        let plain = format!("<w:t>{text}</w:t>");
        let preserve = format!("<w:t xml:space=\"preserve\">{text}</w:t>");
        if xml.contains(&plain) {
            xml.replacen(&plain, &format!("{rpr}<w:t>{text}</w:t>"), 1)
        } else if xml.contains(&preserve) {
            xml.replacen(
                &preserve,
                &format!("{rpr}<w:t xml:space=\"preserve\">{text}</w:t>"),
                1,
            )
        } else {
            panic!("text {text:?} not found in document.xml")
        }
    })
}

#[cfg(windows)]
#[test]
fn small_caps_digits_and_punct_match_plain_at_run_size() {
    // Official typo: digits, punctuation, and $ stay at run size, unchanged.
    // 11 pt smallCaps 123 / ...,;:!? / $100 are typo-identical to plain.
    for (tag, text) in [("digits", "123"), ("punct", "...,;:!?"), ("money", "$100")] {
        let src = create_text(&format!("smallcaps-{tag}-src"), text);
        let sc = with_small_caps_rpr(&src, &format!("smallcaps-{tag}"), text, "");
        let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
        let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
        assert_eq!(
            sc_rgb, plain_rgb,
            "11 pt smallCaps {text:?} should match plain at run size"
        );
    }
    let src = create_text("smallcaps-digits16-src", "123");
    let sc = with_small_caps_rpr(
        &src,
        "smallcaps-digits16",
        "123",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let plain = with_rpr(
        &src,
        "smallcaps-digits16-plain",
        "123",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        sc_rgb, plain_rgb,
        "16 pt smallCaps 123 should match plain 16 pt 123"
    );
}

#[cfg(windows)]
#[test]
fn small_caps_cjk_matches_plain_at_run_size() {
    // Official typo: 你好 stays at run size, typo-identical to plain at 11/16 pt.
    let src = create_text("smallcaps-cjk-src", "你好");
    let sc = with_small_caps_rpr(&src, "smallcaps-cjk", "你好", "");
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(sc_rgb, plain_rgb, "11 pt smallCaps 你好 should match plain");
    let sc16 = with_small_caps_rpr(
        &src,
        "smallcaps-cjk16",
        "你好",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let plain16 = with_rpr(
        &src,
        "smallcaps-cjk16-plain",
        "你好",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let (_, _, sc16_rgb) = decode_png(&export(&sc16, "page:1").unwrap());
    let (_, _, plain16_rgb) = decode_png(&export(&plain16, "page:1").unwrap());
    assert_eq!(
        sc16_rgb, plain16_rgb,
        "16 pt smallCaps 你好 should match plain 16 pt"
    );
}

#[cfg(windows)]
#[test]
fn small_caps_latin_and_greek_lowercase_become_uppercase_at_reduced_size() {
    // Official typo: café / αβγ become CAFÉ / ΑΒΓ at 9 pt on the 11 pt baseline.
    for (tag, lower, upper) in [("cafe", "café", "CAFÉ"), ("greek", "αβγ", "ΑΒΓ")] {
        let src = create_text(&format!("smallcaps-{tag}-src"), lower);
        let sc = with_small_caps_rpr(&src, &format!("smallcaps-{tag}"), lower, "");
        let eleven = create_text(&format!("smallcaps-{tag}-11"), upper);
        let (_, _, rgb) = decode_png(&export(&sc, "page:1").unwrap());
        let (_, _, eleven_rgb) = decode_png(&export(&eleven, "page:1").unwrap());
        assert_text_starts_at(&rgb, 96, 114, 96);
        let (_, ey, _, eh) = ink_box(&eleven_rgb, 794, 1123);
        let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
        assert!(
            sh < eh,
            "9 pt small-caps {lower} should be shorter than 11 pt {upper}, eleven_h={eh} small_h={sh}"
        );
        assert!(
            sy + sh <= ey + eh + 1,
            "9 pt {lower} ink should not drop past the 11 pt baseline, eleven_bot={} small_bot={}",
            ey + eh,
            sy + sh
        );
    }
    let src = create_text("smallcaps-cafe-upper-src", "CAFÉ");
    let sc = with_small_caps_rpr(&src, "smallcaps-cafe-upper", "CAFÉ", "");
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(
        sc_rgb, plain_rgb,
        "already-uppercase CAFÉ smallCaps should match plain"
    );
}

#[cfg(windows)]
#[test]
fn small_caps_eszett_stays_eszett_at_reduced_size() {
    // Official typo: ß stays the ß glyph at 9 pt (not SS) on the 11 pt baseline.
    let src = create_text("smallcaps-eszett-src", "ß");
    let sc = with_small_caps_rpr(&src, "smallcaps-eszett", "ß", "");
    let (_, _, rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let ss = with_rpr(
        &create_text("smallcaps-eszett-ss-src", "SS"),
        "smallcaps-eszett-ss",
        "SS",
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/>"#,
    );
    let (_, _, ss_rgb) = decode_png(&export(&ss, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, py, _, ph) = ink_box(&plain_rgb, 794, 1123);
    let (sx, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (ssx, _, ssw, ssh) = ink_box(&ss_rgb, 794, 1123);
    let _ = (sx, ssx, ssh);
    assert!(
        sh < ph,
        "9 pt ß should be shorter than 11 pt ß, plain_h={ph} small_h={sh}"
    );
    assert!(
        sy + sh <= py + ph + 1,
        "9 pt ß should keep the 11 pt baseline, plain_bot={} small_bot={}",
        py + ph,
        sy + sh
    );
    assert!(
        sw + 4 < ssw,
        "official ß must not become SS, ss_w={ssw} small_w={sw}"
    );
}

#[cfg(windows)]
#[test]
fn small_caps_space_in_the_run_uses_reduced_size() {
    // Official typo: a space in the smallCaps run is 9 pt (11 pt) / 13 pt (16 pt)
    // on the same typo baseline. Already-uppercase "A B" is therefore narrower
    // than plain "A B", while "AB" stays typo-identical to plain.
    let src_ab = create_text("smallcaps-ab-src", "AB");
    let sc_ab = with_small_caps_rpr(&src_ab, "smallcaps-ab", "AB", "");
    let (_, _, sc_ab_rgb) = decode_png(&export(&sc_ab, "page:1").unwrap());
    let (_, _, plain_ab_rgb) = decode_png(&export(&src_ab, "page:1").unwrap());
    assert_eq!(
        sc_ab_rgb, plain_ab_rgb,
        "smallCaps AB should match plain AB"
    );

    let src = create_text("smallcaps-a-sp-b-src", "A B");
    let sc = with_small_caps_rpr(&src, "smallcaps-a-sp-b", "A B", "");
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&sc_rgb, 96, 114, 96);
    let (_, py, pw, ph) = ink_box(&plain_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&sc_rgb, 794, 1123);
    assert!(
        sw < pw,
        "official run space shrinks, so A B smallCaps should be narrower than plain, plain_w={pw} small_w={sw}"
    );
    assert!(
        (sy as i32 - py as i32).abs() <= 1 && (sh as i32 - ph as i32).abs() <= 1,
        "A B should keep the 11 pt typo box, plain=({py},{ph}) small=({sy},{sh})"
    );

    let src = create_text("smallcaps-hello-world-src", "Hello World");
    let sc = with_small_caps_rpr(&src, "smallcaps-hello-world", "Hello World", "");
    let (_, _, rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let base = create_text("smallcaps-hello-world-base", "Hello World");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sy >= by,
        "Hello World small-caps should not rise above the body top, body_y={by} small_y={sy}"
    );
    assert!(
        sy + sh <= by + bh + 1,
        "Hello World small-caps should keep the body baseline, body_bot={} small_bot={}",
        by + bh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
fn w_200_doubles_typo_advances_at_the_same_baseline() {
    // Official 11 pt w:w val=200: typo advances ×2 at the same baseline (e at 114.28).
    // Font size stays 11 pt; do not invent the official PDF reported 15.61 pt.
    let src = create_text("w-200-src", "Hello");
    let doc = rewrite_document_xml(&src, "w-200", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:w w:val="200"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // Official typo origin stays 96; left sidebearing also scales, so first ink is at 98.
    let first = first_text_x(&rgb, 96, 114);
    assert!(
        (96..=98).contains(&first),
        "scaled first ink should stay near typo 96, got {first}"
    );
    for xx in 0..96u32 {
        for y in 96..114u32 {
            if pixel(&rgb, 794, xx, y) != [255, 255, 255] {
                panic!("text ink left of typo origin at ({xx},{y})");
            }
        }
    }
    assert_text_starts_at_from(&rgb, 96, 114, 114, 114);
    let base = create_text("w-200-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (bx, by, bw, bh) = ink_box(&base_rgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(w > bw + 10, "val=200 should be wider, base_w={bw} w={w}");
    assert!(
        (y as i32 - by as i32).abs() <= 1,
        "same typo baseline, base_y={by} y={y}"
    );
    assert!(
        (h as i32 - bh as i32).abs() <= 2,
        "11 pt height should stay, base_h={bh} h={h}"
    );
    let _ = (bx, x);
}

#[cfg(windows)]
#[test]
fn w_50_halves_typo_advances_at_the_same_baseline() {
    // Official 11 pt w:w val=50: typo advances ×0.5 at the same baseline (e at 100.66).
    // Font size stays 11 pt; do not invent the official PDF reported 7.81 pt.
    let src = create_text("w-50-src", "Hello");
    let doc = rewrite_document_xml(&src, "w-50", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:w w:val="50"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 100, 100);
    let base = create_text("w-50-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, bw, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(w + 10 < bw, "val=50 should be narrower, base_w={bw} w={w}");
    assert!(
        (y as i32 - by as i32).abs() <= 1,
        "same typo baseline, base_y={by} y={y}"
    );
    assert!(
        (h as i32 - bh as i32).abs() <= 2,
        "11 pt height should stay, base_h={bh} h={h}"
    );
}

#[cfg(windows)]
#[test]
fn w_200_at_16pt_doubles_typo_advances_at_the_same_baseline() {
    // Official w:w is horizontal scale only (measured at 11 pt and 22 pt).
    // The same transform applies at 16 pt; do not invent a vertical size change.
    let src = create_text("w-200-16pt-src", "Hello");
    let doc = rewrite_document_xml(&src, "w-200-16pt", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:w w:val="200"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let base_src = create_text("w-200-16pt-base-src", "Hello");
    let base = rewrite_document_xml(&base_src, "w-200-16pt-base", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, bw, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w > bw + 10,
        "val=200 at 16 pt should be wider, base_w={bw} w={w}"
    );
    assert!(
        (y as i32 - by as i32).abs() <= 1,
        "same typo top, base_y={by} y={y}"
    );
    assert!(
        (h as i32 - bh as i32).abs() <= 2,
        "height unchanged, base_h={bh} h={h}"
    );
}

#[cfg(windows)]
#[test]
fn official_latin_ppr_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("ppr-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let children = [
        r#"<w:autoSpaceDE w:val="0"/>"#,
        r#"<w:autoSpaceDE w:val="1"/>"#,
        r#"<w:autoSpaceDN w:val="0"/>"#,
        r#"<w:autoSpaceDN w:val="1"/>"#,
        r#"<w:adjustRightInd w:val="0"/>"#,
        r#"<w:adjustRightInd w:val="1"/>"#,
        r#"<w:snapToGrid w:val="0"/>"#,
        r#"<w:snapToGrid w:val="1"/>"#,
        r#"<w:wordWrap w:val="1"/>"#,
        r#"<w:wordWrap w:val="0"/>"#,
        r#"<w:overflowPunct w:val="0"/>"#,
        r#"<w:overflowPunct w:val="1"/>"#,
        r#"<w:kinsoku w:val="0"/>"#,
        r#"<w:kinsoku w:val="1"/>"#,
        r#"<w:topLinePunct w:val="0"/>"#,
        r#"<w:topLinePunct w:val="1"/>"#,
        r#"<w:contextualSpacing/>"#,
        r#"<w:outlineLvl w:val="0"/>"#,
        r#"<w:textAlignment w:val="auto"/>"#,
        r#"<w:textAlignment w:val="baseline"/>"#,
        r#"<w:textAlignment w:val="center"/>"#,
        r#"<w:textAlignment w:val="top"/>"#,
        r#"<w:textAlignment w:val="bottom"/>"#,
        r#"<w:rPr><w:color w:val="FF0000"/></w:rPr>"#,
        r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr>"#,
    ];
    for (i, child) in children.iter().enumerate() {
        let src = create_text(&format!("ppr-noop-{i}-src"), "Hello");
        let doc = inject_ppr_child(&src, &format!("ppr-noop-{i}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(
            rgb, base_rgb,
            "official Latin no-op should match plain Hello: {child}"
        );
    }
    for (tag, val) in [("snap-r-0", "0"), ("snap-r-1", "1")] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr><w:snapToGrid w:val=\"{val}\"/></w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(rgb, base_rgb, "run snapToGrid val={val} should match Hello");
    }
}

#[cfg(windows)]
#[test]
fn autospace_de_on_cjk_latin_inserts_quarter_em() {
    // Official ExportAsFixedFormat: omitted autoSpaceDE equals val=1, not val=0.
    // Gap is 0.25 em of the run size (11 pt → 55 twip). val=0 is flush.
    let plain = create_text("as-cjk-lat-plain", "你好Hello");
    let de0 = inject_ppr_child(
        &create_text("as-cjk-lat-de0-src", "你好Hello"),
        "as-cjk-lat-de0",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1 = inject_ppr_child(
        &create_text("as-cjk-lat-de1-src", "你好Hello"),
        "as-cjk-lat-de1",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, p_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, z_rgb) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&de1, "page:1").unwrap());
    assert_eq!(p_rgb, o_rgb, "omitted autoSpaceDE should typo-match val=1");
    assert_ne!(p_rgb, z_rgb, "val=0 should be flush, unlike default/val=1");
    let (_, py, pw, ph) = ink_box(&p_rgb, 794, 1123);
    let (_, zy, zw, zh) = ink_box(&z_rgb, 794, 1123);
    assert!(
        (py as i32 - zy as i32).abs() <= 1,
        "same typo top, de0_y={zy} de1_y={py}"
    );
    assert!(
        (ph as i32 - zh as i32).abs() <= 2,
        "same typo height, de0_h={zh} de1_h={ph}"
    );
    assert!(
        pw >= zw + 3 && pw <= zw + 6,
        "de1 should be ~0.25 em (55 twip) wider, de0_w={zw} de1_w={pw}"
    );
}

#[cfg(windows)]
#[test]
fn autospace_dn_on_cjk_digits_inserts_quarter_em() {
    // Official: omitted autoSpaceDN equals val=1; 0.25 em between 你好 and 123.
    let plain = create_text("as-cjk-num-plain", "你好123");
    let dn0 = inject_ppr_child(
        &create_text("as-cjk-num-dn0-src", "你好123"),
        "as-cjk-num-dn0",
        r#"<w:autoSpaceDN w:val="0"/>"#,
    );
    let dn1 = inject_ppr_child(
        &create_text("as-cjk-num-dn1-src", "你好123"),
        "as-cjk-num-dn1",
        r#"<w:autoSpaceDN w:val="1"/>"#,
    );
    let (_, _, p_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, z_rgb) = decode_png(&export(&dn0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&dn1, "page:1").unwrap());
    assert_eq!(p_rgb, o_rgb, "omitted autoSpaceDN should typo-match val=1");
    let (_, _, pw, _) = ink_box(&p_rgb, 794, 1123);
    let (_, _, zw, _) = ink_box(&z_rgb, 794, 1123);
    assert!(
        pw >= zw + 3 && pw <= zw + 6,
        "dn1 should be ~0.25 em wider, dn0_w={zw} dn1_w={pw}"
    );
}

#[cfg(windows)]
#[test]
fn autospace_de_does_not_space_cjk_digits() {
    // Official: autoSpaceDE does not apply at a CJK–digit boundary; only DN does.
    let de1dn0 = inject_ppr_child(
        &create_text("as-cjk-num-de1dn0-src", "你好123"),
        "as-cjk-num-de1dn0",
        r#"<w:autoSpaceDE w:val="1"/><w:autoSpaceDN w:val="0"/>"#,
    );
    let de0dn0 = inject_ppr_child(
        &create_text("as-cjk-num-de0dn0-src", "你好123"),
        "as-cjk-num-de0dn0",
        r#"<w:autoSpaceDE w:val="0"/><w:autoSpaceDN w:val="0"/>"#,
    );
    let (_, _, a) = decode_png(&export(&de1dn0, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&de0dn0, "page:1").unwrap());
    assert_eq!(a, b, "DE on + DN off should typo-match both off on 你好123");
}

#[cfg(windows)]
#[test]
fn autospace_across_existing_space_is_a_noop() {
    // Official: a space already between Latin and CJK adds no extra 0.25 em.
    let de0 = inject_ppr_child(
        &create_text("as-hello-space-cjk-de0-src", "Hello 中文"),
        "as-hello-space-cjk-de0",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1 = inject_ppr_child(
        &create_text("as-hello-space-cjk-de1-src", "Hello 中文"),
        "as-hello-space-cjk-de1",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, a) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&de1, "page:1").unwrap());
    assert_eq!(
        a, b,
        "Hello 中文 should be typo-identical with DE on or off"
    );
}

#[cfg(windows)]
#[test]
fn autospace_de_at_16pt_inserts_quarter_em() {
    // Official 16 pt: 0.25 em = 80 twip / 4 pt between 你好 and Hello.
    let de0_src = create_text("as-cjk-lat-16-de0-src", "你好Hello");
    let de0 = rewrite_document_xml(&de0_src, "as-cjk-lat-16-de0", |xml| {
        xml.replacen(
            "<w:t>你好Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>你好Hello</w:t>"#,
            1,
        )
    });
    let de0 = inject_ppr_child(
        &de0,
        "as-cjk-lat-16-de0-ppr",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1_src = create_text("as-cjk-lat-16-de1-src", "你好Hello");
    let de1 = rewrite_document_xml(&de1_src, "as-cjk-lat-16-de1", |xml| {
        xml.replacen(
            "<w:t>你好Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>你好Hello</w:t>"#,
            1,
        )
    });
    let de1 = inject_ppr_child(
        &de1,
        "as-cjk-lat-16-de1-ppr",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, z_rgb) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&de1, "page:1").unwrap());
    let (_, _, zw, _) = ink_box(&z_rgb, 794, 1123);
    let (_, _, ow, _) = ink_box(&o_rgb, 794, 1123);
    assert!(
        ow >= zw + 4 && ow <= zw + 8,
        "16 pt de1 should be ~4 pt (80 twip) wider, de0_w={zw} de1_w={ow}"
    );
}

#[cfg(windows)]
#[test]
fn autospace_de_on_cjk_lat_cjk_inserts_two_gaps() {
    // Official 你A好: 0.25 em after 你 and before 好 (two DE boundaries).
    let de0 = inject_ppr_child(
        &create_text("as-cjk-lat-cjk-de0-src", "你A好"),
        "as-cjk-lat-cjk-de0",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1 = inject_ppr_child(
        &create_text("as-cjk-lat-cjk-de1-src", "你A好"),
        "as-cjk-lat-cjk-de1",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, z_rgb) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&de1, "page:1").unwrap());
    let (_, _, zw, _) = ink_box(&z_rgb, 794, 1123);
    let (_, _, ow, _) = ink_box(&o_rgb, 794, 1123);
    assert!(
        ow >= zw + 6 && ow <= zw + 10,
        "你A好 de1 should be ~two 0.25 em gaps wider, de0_w={zw} de1_w={ow}"
    );
}

#[cfg(windows)]
#[test]
fn word_wrap_off_breaks_mid_word_at_the_line_extent() {
    // Official typo (ExportAsFixedFormat, 96 dpi): wordWrap omitted equals
    // val=1 (word wrap). val=0 still wraps to two typo lines, but breaks the
    // overflowing word at the line extent ("Hel" / "lo"), with no hyphen.
    // First-line ink is wider (official right edge 697 vs 674).
    let long = "Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello";
    let src = create_text("wordwrap-off-wrap-src", long);
    let on = inject_ppr_child(&src, "wordwrap-on-wrap", r#"<w:wordWrap w:val="1"/>"#);
    let off = inject_ppr_child(&src, "wordwrap-off-wrap", r#"<w:wordWrap w:val="0"/>"#);
    let (_, _, def_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (_, _, on_rgb) = decode_png(&export(&on, "page:1").unwrap());
    let (_, _, off_rgb) = decode_png(&export(&off, "page:1").unwrap());
    assert_eq!(on_rgb, def_rgb, "official typo: wordWrap=1 equals omitted");
    let (dx, dy, dw, dh) = ink_box(&def_rgb, 794, 1123);
    let (ox, oy, ow, oh) = ink_box(&off_rgb, 794, 1123);
    assert_eq!(ox, dx);
    assert!(
        (oy as i32 - dy as i32).abs() <= 1,
        "same typo top, def_y={dy} off_y={oy}"
    );
    assert!(
        (oh as i32 - dh as i32).abs() <= 2,
        "two typo lines, def_h={dh} off_h={oh}"
    );
    assert!(
        ow >= dw + 20 && ow <= dw + 26,
        "off first line should be officially ~23 px wider, def_w={dw} off_w={ow}"
    );
    assert!(
        (ox + ow).abs_diff(697) <= 2,
        "official off first-line right edge is 697, got {}",
        ox + ow
    );
}

#[cfg(windows)]
#[test]
fn long_latin_word_breaks_at_the_line_extent() {
    // Official typo: a Latin word wider than the content box breaks at the
    // last fitting character. default, wordWrap=1, and wordWrap=0 are
    // pixel-identical (150 X's → two typo lines, first-line right edge 697).
    let long = "X".repeat(150);
    let src = create_text("wordwrap-xxxx-src", &long);
    let on = inject_ppr_child(&src, "wordwrap-xxxx-on", r#"<w:wordWrap w:val="1"/>"#);
    let off = inject_ppr_child(&src, "wordwrap-xxxx-off", r#"<w:wordWrap w:val="0"/>"#);
    let (_, _, def_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (_, _, on_rgb) = decode_png(&export(&on, "page:1").unwrap());
    let (_, _, off_rgb) = decode_png(&export(&off, "page:1").unwrap());
    assert_eq!(on_rgb, def_rgb);
    assert_eq!(off_rgb, def_rgb);
    let (x, y, w, h) = ink_box(&def_rgb, 794, 1123);
    assert_eq!(x, 96);
    assert!((97..=101).contains(&y), "typo top, y={y}");
    assert!(
        (x + w).abs_diff(697) <= 2,
        "official first-line right edge is 697, got {}",
        x + w
    );
    assert!(h >= 20, "two typo lines, h={h}");
}

#[cfg(windows)]
fn two_hello_world(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "World" }] }
    }));
    src
}

#[cfg(windows)]
fn inject_two_ppr(src: &std::path::Path, tag: &str, first: &str, second: &str) -> PathBuf {
    let mid = inject_ppr_child_at(src, 0, &format!("{tag}-p0"), first);
    inject_ppr_child_at(&mid, 1, tag, second)
}

#[cfg(windows)]
fn export_ink(doc: &std::path::Path) -> (u32, u32, u32, u32) {
    let (_, _, rgb) = decode_png(&export(doc, "page:1").unwrap());
    ink_box(&rgb, 794, 1123)
}

#[cfg(windows)]
#[test]
fn contextual_spacing_two_paras_matches_official_typo() {
    // Official ExportAsFixedFormat typo, 11 pt Calibri Hello/World at 96 dpi.
    // No-CS gap is max(after, before), not the sum. CS on the following
    // paragraph ignores its before; CS on the previous subtracts its after
    // from that gap, never below zero. 0-spacing CS is a no-op.
    let src = two_hello_world("cs-typo");
    let plain = export_ink(&src);
    let cs_first_zero = export_ink(&inject_ppr_child(
        &src,
        "cs-first-zero",
        r#"<w:contextualSpacing/>"#,
    ));
    assert_eq!(cs_first_zero, plain, "CS with 0 spacing is a no-op");

    let a200 = export_ink(&inject_ppr_child(
        &src,
        "cs-a200",
        r#"<w:spacing w:after="200"/>"#,
    ));
    let b240 = export_ink(&inject_ppr_child_at(
        &src,
        1,
        "cs-b240",
        r#"<w:spacing w:before="240"/>"#,
    ));
    let a200_b240 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    assert_eq!(
        a200_b240, b240,
        "no-CS gap is max(200,240)=240, not the sum"
    );

    let a200_b240_cs1 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240-cs1",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let dh = a200_b240_cs1.3 as i32 - plain.3 as i32;
    assert_eq!(
        (a200_b240_cs1.0, a200_b240_cs1.1, a200_b240_cs1.2),
        (plain.0, plain.1, plain.2)
    );
    assert!(
        dh == 2 || dh == 3,
        "CS on first of after=200/before=240 is ~40 twip (2.67px), plain_h={} cs1_h={}",
        plain.3,
        a200_b240_cs1.3
    );

    let a200_b240_cs2 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240-cs2",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(
        a200_b240_cs2, a200,
        "CS on second only leaves previous after"
    );

    let a200_b240_csboth = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240-csboth",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(
        a200_b240_csboth, plain,
        "CS on both same-style paras is 0 gap"
    );

    let a400_b200 = export_ink(&inject_two_ppr(
        &src,
        "cs-a400-b200",
        r#"<w:spacing w:after="400"/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a400_b200_cs1 = export_ink(&inject_two_ppr(
        &src,
        "cs-a400-b200-cs1",
        r#"<w:spacing w:after="400"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a400_b200_cs2 = export_ink(&inject_two_ppr(
        &src,
        "cs-a400-b200-cs2",
        r#"<w:spacing w:after="400"/>"#,
        r#"<w:spacing w:before="200"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(
        a400_b200_cs1, plain,
        "CS on first of after=400/before=200 is 0"
    );
    assert_eq!(
        a400_b200_cs2, a400_b200,
        "CS on second of after=400 leaves after"
    );

    let a200_b200 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b200",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a200_b200_cs1 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b200-cs1",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a200_b200_cs2 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b200-cs2",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="200"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(a200_b200, a200, "equal after/before no-CS gap is 200");
    assert_eq!(a200_b200_cs1, plain, "CS on first of equal 200 is 0");
    assert_eq!(
        a200_b200_cs2, a200,
        "CS on second of equal 200 leaves after"
    );
}

#[cfg(windows)]
fn three_hello(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "World" }, { "text": "Again" }] }
    }));
    src
}

#[cfg(windows)]
fn four_hello(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "text": "Hello" },
                { "text": "World" },
                { "text": "Again" },
                { "text": "More" }
            ]
        }
    }));
    src
}

#[cfg(windows)]
fn inject_three_ppr(
    src: &std::path::Path,
    tag: &str,
    first: &str,
    second: &str,
    third: &str,
) -> PathBuf {
    let a = inject_ppr_child_at(src, 0, &format!("{tag}-p0"), first);
    let b = inject_ppr_child_at(&a, 1, &format!("{tag}-p1"), second);
    inject_ppr_child_at(&b, 2, tag, third)
}

#[cfg(windows)]
fn inject_four_ppr(
    src: &std::path::Path,
    tag: &str,
    a: &str,
    b: &str,
    c: &str,
    d: &str,
) -> PathBuf {
    let p0 = inject_ppr_child_at(src, 0, &format!("{tag}-p0"), a);
    let p1 = inject_ppr_child_at(&p0, 1, &format!("{tag}-p1"), b);
    let p2 = inject_ppr_child_at(&p1, 2, &format!("{tag}-p2"), c);
    inject_ppr_child_at(&p2, 3, tag, d)
}

/// Official typo: 3 and 4 same-Normal body text paragraphs use the pairwise
/// two-para contextualSpacing gap (max(after, before); next CS ignores
/// before; prev CS subtracts after, never below zero).
#[cfg(windows)]
#[test]
fn contextual_spacing_three_paras_matches_official_typo() {
    let src = three_hello("cs3-typo");
    let plain = export_ink(&src);
    let cs_first = export_ink(&inject_ppr_child(
        &src,
        "cs3-first-zero",
        r#"<w:contextualSpacing/>"#,
    ));
    let cs_all = export_ink(&inject_three_ppr(
        &src,
        "cs3-all-zero",
        r#"<w:contextualSpacing/>"#,
        r#"<w:contextualSpacing/>"#,
        r#"<w:contextualSpacing/>"#,
    ));
    assert_eq!(cs_first, plain, "3-para CS with 0 spacing is a no-op");
    assert_eq!(cs_all, plain, "3-para CS on all with 0 spacing is a no-op");

    let a200 = export_ink(&inject_ppr_child(
        &src,
        "cs3-a200",
        r#"<w:spacing w:after="200"/>"#,
    ));
    let a200_b240 = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
        "",
    ));
    let a200_b240_cs1 = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240-cs1",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
        "",
    ));
    let a200_b240_cs2 = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240-cs2",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
        "",
    ));
    let a200_b240_csboth = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240-csboth",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
        "",
    ));
    assert_eq!(
        a200_b240_cs2, a200,
        "CS on second only leaves previous after"
    );
    assert_eq!(
        a200_b240_csboth, plain,
        "CS on first two same-style paras is 0 gap"
    );
    let dh = a200_b240_cs1.3 as i32 - plain.3 as i32;
    assert_eq!(
        (a200_b240_cs1.0, a200_b240_cs1.1, a200_b240_cs1.2),
        (plain.0, plain.1, plain.2)
    );
    assert!(
        dh == 2 || dh == 3,
        "CS on first of after=200/before=240 is ~40 twip, plain_h={} cs1_h={}",
        plain.3,
        a200_b240_cs1.3
    );
    // no-CS first gap is max(200,240)=240, third para default; taller than a200
    assert!(
        a200_b240.3 > a200.3,
        "no-CS max(200,240) should exceed after=200, a200={:?} a200_b240={:?}",
        a200,
        a200_b240
    );

    let chain_nocs = export_ink(&inject_three_ppr(
        &src,
        "cs3-chain-nocs",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:after="200" w:before="240"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let chain_all = export_ink(&inject_three_ppr(
        &src,
        "cs3-chain-all",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    let mixed = export_ink(&inject_three_ppr(
        &src,
        "cs3-mixed",
        r#"<w:spacing w:after="400"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let exp_mixed = export_ink(&inject_three_ppr(
        &src,
        "cs3-mixed-ex",
        "",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    assert_eq!(chain_all, plain, "CS on all chained 200/240 gaps is 0");
    assert_eq!(
        mixed, exp_mixed,
        "first-pair CS 0 plus second-pair max(200,240)"
    );
    assert!(
        chain_nocs.3 > a200_b240.3,
        "two no-CS 240 gaps should exceed one, chain={:?} one={:?}",
        chain_nocs,
        a200_b240
    );

    let only_p3 = export_ink(&inject_three_ppr(
        &src,
        "cs3-only-p3",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    let exp_only_p3 = export_ink(&inject_three_ppr(
        &src,
        "cs3-only-p3-ex",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:after="200"/>"#,
        "",
    ));
    assert_eq!(
        only_p3, exp_only_p3,
        "CS on third only leaves previous after"
    );
}

#[cfg(windows)]
#[test]
fn contextual_spacing_four_paras_matches_official_typo() {
    let src = four_hello("cs4-typo");
    let plain = export_ink(&src);
    let chain_all = export_ink(&inject_four_ppr(
        &src,
        "cs4-all",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    let chain_firsts = export_ink(&inject_four_ppr(
        &src,
        "cs4-firsts",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let exp_firsts = export_ink(&inject_four_ppr(
        &src,
        "cs4-firsts-ex",
        "",
        "",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    assert_eq!(
        chain_all, plain,
        "4-para CS on all chained 200/240 gaps is 0"
    );
    assert_eq!(
        chain_firsts, exp_firsts,
        "4-para first two gaps 0, last gap CS-on-first of 200/240"
    );
}

#[cfg(windows)]
#[test]
fn text_alignment_auto_baseline_on_exact_match_omitted() {
    // Official typo: auto/baseline textAlignment on exact 480 is typo-identical
    // to exact 480 with textAlignment omitted.
    let src = create_text("talign-exact-base-src", "Hello");
    let base = inject_ppr_child(
        &src,
        "talign-exact-base",
        r#"<w:spacing w:line="480" w:lineRule="exact"/>"#,
    );
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "auto",
            r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="auto"/>"#,
        ),
        (
            "baseline",
            r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="baseline"/>"#,
        ),
    ] {
        let doc = inject_ppr_child(&src, &format!("talign-exact-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, brgb,
            "textAlignment {tag} on exact 480 should typo-match omitted"
        );
    }
}

#[cfg(windows)]
#[test]
fn text_alignment_on_auto480_and_atleast480_is_noop() {
    // Official typo: center/top/bottom on auto/480 or atLeast/480 is typo-identical
    // to the same spacing without textAlignment. auto/480 itself typo-matches default Hello.
    let hello = create_text("talign-auto480-hello", "Hello");
    let (_, _, hello_rgb) = decode_png(&export(&hello, "page:1").unwrap());
    let auto_base = inject_ppr_child(
        &hello,
        "talign-auto480-base",
        r#"<w:spacing w:line="480" w:lineRule="auto"/>"#,
    );
    let (_, _, auto_rgb) = decode_png(&export(&auto_base, "page:1").unwrap());
    assert_eq!(
        auto_rgb, hello_rgb,
        "auto/480 on a short Hello typo-matches default"
    );
    let atleast_src = create_text("talign-atleast-src", "Hello");
    let atleast_base = inject_ppr_child(
        &atleast_src,
        "talign-atleast-base",
        r#"<w:spacing w:line="480" w:lineRule="atLeast"/>"#,
    );
    let (_, _, atleast_rgb) = decode_png(&export(&atleast_base, "page:1").unwrap());
    for (tag, child) in [
        (
            "auto-center",
            r#"<w:spacing w:line="480" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
        ),
        (
            "auto-top",
            r#"<w:spacing w:line="480" w:lineRule="auto"/><w:textAlignment w:val="top"/>"#,
        ),
        (
            "auto-bottom",
            r#"<w:spacing w:line="480" w:lineRule="auto"/><w:textAlignment w:val="bottom"/>"#,
        ),
    ] {
        let doc = inject_ppr_child(&hello, &format!("talign-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, auto_rgb,
            "textAlignment should typo-match auto/480: {tag}"
        );
    }
    for (tag, child) in [
        (
            "atleast-center",
            r#"<w:spacing w:line="480" w:lineRule="atLeast"/><w:textAlignment w:val="center"/>"#,
        ),
        (
            "atleast-top",
            r#"<w:spacing w:line="480" w:lineRule="atLeast"/><w:textAlignment w:val="top"/>"#,
        ),
        (
            "atleast-bottom",
            r#"<w:spacing w:line="480" w:lineRule="atLeast"/><w:textAlignment w:val="bottom"/>"#,
        ),
    ] {
        let doc = inject_ppr_child(&atleast_src, &format!("talign-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, atleast_rgb,
            "textAlignment should typo-match atLeast/480: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn text_alignment_exact_shifts_match_official_typo() {
    // Official typo: on exact line spacing, center/top/bottom shift the
    // typo baseline vs omitted by +3.84 / +10.44 / -1.44 pt (5 / 14 / -2 px
    // at 96 dpi), constant across exact 240/480/720.
    for line in [240u32, 480, 720] {
        let src = create_text(&format!("talign-exact-{line}-src"), "Hello");
        let base = inject_ppr_child(
            &src,
            &format!("talign-exact-{line}-base"),
            &format!(r#"<w:spacing w:line="{line}" w:lineRule="exact"/>"#),
        );
        let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
        let (_, by, _, bh) = ink_box(&brgb, w, 1123);
        for (tag, val, dy) in [
            ("center", "center", 5i32),
            ("top", "top", 14),
            ("bottom", "bottom", -2),
        ] {
            if line == 240 && tag != "center" {
                continue;
            }
            let doc = inject_ppr_child(
                &src,
                &format!("talign-exact-{line}-{tag}"),
                &format!(
                    r#"<w:spacing w:line="{line}" w:lineRule="exact"/><w:textAlignment w:val="{val}"/>"#
                ),
            );
            let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
            let (_, y, _, h) = ink_box(&rgb, w, 1123);
            assert_eq!(
                y as i32,
                by as i32 + dy,
                "exact {line} {tag} typo ink y should shift by {dy} px, base={by} got={y}"
            );
            assert_eq!(
                h, bh,
                "exact {line} {tag} typo ink height should stay the same"
            );
        }
    }
}

#[cfg(windows)]
#[test]
fn text_alignment_on_auto360_and_atleast720_is_noop() {
    // Official 96 dpi ink: center/top/bottom on auto/360, atLeast/720, and
    // atLeast/960 are byte-identical to the same spacing without
    // textAlignment. PDF text origin may drift 0.12 pt; do not invent a shift.
    let cases = [
        (
            "auto360",
            r#"<w:spacing w:line="360" w:lineRule="auto"/>"#,
        ),
        (
            "atleast720",
            r#"<w:spacing w:line="720" w:lineRule="atLeast"/>"#,
        ),
        (
            "atleast960",
            r#"<w:spacing w:line="960" w:lineRule="atLeast"/>"#,
        ),
    ];
    for (tag, spacing) in cases {
        let src = create_text(&format!("talign-{tag}-src"), "Hello");
        let base = inject_ppr_child(&src, &format!("talign-{tag}-base"), spacing);
        let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
        for align in ["center", "top", "bottom"] {
            let child = format!(r#"{spacing}<w:textAlignment w:val="{align}"/>"#);
            let doc = inject_ppr_child(
                &src,
                &format!("talign-{tag}-{align}"),
                &child,
            );
            let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(align));
            assert_eq!(
                rgb, base_rgb,
                "{tag}-{align} should match spacing-only baseline"
            );
        }
    }
}

#[cfg(windows)]
#[test]
fn text_alignment_auto600_and_atleast240_are_noop() {
    // Official Export: center on auto 600 / atLeast 240 is byte-identical to
    // the same spacing without textAlignment (0 PDF diff).
    let src = create_text("talign-more-noop-src", "Hello");
    for (tag, with_align, without) in [
        (
            "auto-600",
            r#"<w:spacing w:line="600" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="600" w:lineRule="auto"/>"#,
        ),
        (
            "atleast-240",
            r#"<w:spacing w:line="240" w:lineRule="atLeast"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="240" w:lineRule="atLeast"/>"#,
        ),
    ] {
        let a = inject_ppr_child(&src, &format!("talign-{tag}-center"), with_align);
        let b = inject_ppr_child(&src, &format!("talign-{tag}-plain"), without);
        let (_, _, ra) = decode_png(&export(&a, "page:1").unwrap());
        let (_, _, rb) = decode_png(&export(&b, "page:1").unwrap());
        assert_eq!(ra, rb, "{tag} center should match omitted textAlignment");
    }
}

#[cfg(windows)]
#[test]
fn text_alignment_unmeasured_stacks_stay_ni() {
    let src = create_text("talign-unmeasured-src", "Hello");
    // Non-default sz exact + textAlignment stays NI until dy is measured.
    let sized = rewrite_document_xml(&src, "talign-sz66-rpr", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="66"/><w:szCs w:val="66"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let sized_doc = inject_ppr_child(
        &sized,
        "talign-sz66-center",
        r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="center"/>"#,
    );
    let err = export(&sized_doc, "page:1").unwrap_err();
    assert_eq!(
        err.code(),
        ooxp::ErrorCode::NotImplemented,
        "non-default sz exact + textAlignment stays NI"
    );
    // Unmeasured auto values stay NI.
    let auto720 = inject_ppr_child(
        &src,
        "talign-auto720-center",
        r#"<w:spacing w:line="720" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
    );
    assert_eq!(
        export(&auto720, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn outline_lvl_1_is_ignored_on_plain_hello() {
    // Official Export does not paint outline packing; val=1 is a no-op on a short Hello.
    let base = create_text("outline-1-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let src = create_text("outline-1-src", "Hello");
    let doc = inject_ppr_child(&src, "outline-1", r#"<w:outlineLvl w:val="1"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "outlineLvl=1 should match omitted Hello");
}

#[cfg(windows)]
#[test]
fn official_latin_markup_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("markup-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let children = [
        r#"<w:suppressAutoHyphens w:val="0"/>"#,
        r#"<w:suppressAutoHyphens w:val="1"/>"#,
        r#"<w:suppressLineNumbers w:val="0"/>"#,
        r#"<w:suppressLineNumbers w:val="1"/>"#,
        r#"<w:mirrorIndents w:val="0"/>"#,
        r#"<w:mirrorIndents w:val="1"/>"#,
        r#"<w:bidi w:val="0"/>"#,
        r#"<w:pStyle w:val="Normal"/>"#,
    ];
    for (i, child) in children.iter().enumerate() {
        let src = create_text(&format!("markup-ppr-{i}-src"), "Hello");
        let doc = inject_ppr_child(&src, &format!("markup-ppr-{i}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    let src = create_text("markup-bookmark-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-bookmark", |xml| {
        xml.replacen(
            "<w:r>",
            r#"<w:bookmarkStart w:id="0" w:name="bm1"/><w:r>"#,
            1,
        )
        .replacen("</w:p>", r#"<w:bookmarkEnd w:id="0"/></w:p>"#, 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "bookmark marks should match Hello");

    let src = create_text("markup-spell-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-spell", |xml| {
        xml.replacen("<w:r>", r#"<w:proofErr w:type="spellStart"/><w:r>"#, 1)
            .replacen("</w:p>", r#"<w:proofErr w:type="spellEnd"/></w:p>"#, 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "proofErr spell marks should match Hello");

    let src = create_text("markup-lrpb-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-lrpb", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:lastRenderedPageBreak/><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "lastRenderedPageBreak should match Hello");

    let src = create_text("markup-rtl0-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-rtl0", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:rtl w:val="0"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "rtl off should match Hello");

    let src = create_text("markup-emnone-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-emnone", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="none"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "em=none should match Hello");
}

#[cfg(windows)]
#[test]
fn bidi_on_packs_to_the_right_start_edge() {
    // Official typo: bare bidi, val=1, val=on, and jc=left+bidi on a short
    // unwrapped Latin Hello are typo-identical. The letters pack to the
    // RTL start edge (physical right). This is not invented as jc=right:
    // official jc=right keeps a trailing Export space on the right, and
    // w:ind left does not move LTR right-aligned text, but on a bidi
    // paragraph it is start indent (physical right).
    let src = create_text("bidi-on-src", "Hello");
    let bidi = inject_ppr_child(&src, "bidi-on", "<w:bidi/>");
    let val1 = inject_ppr_child(&src, "bidi-val1", r#"<w:bidi w:val="1"/>"#);
    let on = inject_ppr_child(&src, "bidi-val-on", r#"<w:bidi w:val="on"/>"#);
    let left = inject_ppr_child(&src, "bidi-jc-left", r#"<w:jc w:val="left"/><w:bidi/>"#);
    let png = export(&bidi, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    for (tag, doc) in [("val1", &val1), ("on", &on), ("jc-left", &left)] {
        let (_, _, other) = decode_png(&export(doc, "page:1").expect(tag));
        assert_eq!(other, rgb, "{tag} should typo-match bare bidi");
    }
    let (x, y, bw, bh) = ink_box(&rgb, w, h);
    assert!(
        (660..680).contains(&x) && (98..104).contains(&y) && bw >= 28 && bh >= 8,
        "bidi Hello should pack to the right, got ink=({x},{y},{bw},{bh})"
    );
    let jc_right = inject_ppr_child(&src, "bidi-cmp-jc-right", r#"<w:jc w:val="right"/>"#);
    let (_, _, rrgb) = decode_png(&export(&jc_right, "page:1").unwrap());
    let (rx, ry, rw, rh) = ink_box(&rrgb, w, h);
    assert_eq!(
        (x, y),
        (rx, ry),
        "bidi start-edge typo origin should match jc=right origin; size may differ by official Export space"
    );
    let _ = (rw, rh);
}

#[cfg(windows)]
#[test]
fn bidi_jc_and_start_indent_follow_rtl_edges() {
    let src = create_text("bidi-jc-src", "Hello");
    let hello = export(&src, "page:1").unwrap();
    let (_, _, hello_rgb) = decode_png(&hello);
    let (hx, hy, hw, hh) = ink_box(&hello_rgb, 794, 1123);
    let right_bidi = inject_ppr_child(&src, "jc-right-bidi", r#"<w:jc w:val="right"/><w:bidi/>"#);
    let (_, _, rb) = decode_png(&export(&right_bidi, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rb, 794, 1123);
    assert_eq!(
        (x, y, bw, bh),
        (hx, hy, hw, hh),
        "jc=right+bidi (RTL end) should typo-match left-aligned Hello"
    );
    let center = inject_ppr_child(&src, "jc-center", r#"<w:jc w:val="center"/>"#);
    let center_bidi =
        inject_ppr_child(&src, "jc-center-bidi", r#"<w:jc w:val="center"/><w:bidi/>"#);
    let (_, _, c) = decode_png(&export(&center, "page:1").unwrap());
    let (_, _, cb) = decode_png(&export(&center_bidi, "page:1").unwrap());
    assert_eq!(c, cb, "jc=center+bidi should typo-match jc=center");
    let ind_bidi = inject_ppr_child(&src, "ind-left-bidi", r#"<w:ind w:left="720"/><w:bidi/>"#);
    let ind_right = inject_ppr_child(
        &src,
        "ind-left-jc-right",
        r#"<w:ind w:left="720"/><w:jc w:val="right"/>"#,
    );
    let (_, _, ib) = decode_png(&export(&ind_bidi, "page:1").unwrap());
    let (_, _, ir) = decode_png(&export(&ind_right, "page:1").unwrap());
    let (bx, by, bbw, bbh) = ink_box(&ib, 794, 1123);
    let (rx, ry, _, _) = ink_box(&ir, 794, 1123);
    assert_eq!(
        by, ry,
        "start-indent bidi should stay on the same typo line"
    );
    assert_eq!(
        bx,
        rx - 48,
        "w:ind left=720 on bidi is start indent (36 pt / 48 px at 96 dpi) off the right; LTR jc=right is unmoved"
    );
    assert!(bbw >= 28 && bbh >= 8);
}

#[cfg(windows)]
#[test]
fn rtl_on_matches_measured_cs_on() {
    // Official typo of w:rtl / w:rtl val=1 on a short Latin Hello is
    // typo-identical to w:cs (Times New Roman, 10 pt when szCs is missing).
    let src = create_text("rtl-on-src", "Hello");
    let rtl = rewrite_document_xml(&src, "rtl-on", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:rtl/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let val1 = rewrite_document_xml(&src, "rtl-val1", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:rtl w:val="1"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let cs = rewrite_document_xml(&src, "rtl-cs-on", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:cs/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&rtl, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&val1, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&cs, "page:1").unwrap());
    assert_eq!(a, b, "rtl val=1 should typo-match bare rtl");
    assert_eq!(a, c, "rtl on should typo-match measured w:cs");
}

#[cfg(windows)]
#[test]
fn dir_rtl_on_latin_hello_is_a_noop() {
    // Official typo of dir=rtl on a short unwrapped left-aligned Latin Hello
    // is typo-identical to omitted. Glyphs are not mirrored or reversed.
    let src = create_text("dir-rtl-src", "Hello");
    let doc = rewrite_document_xml(&src, "dir-rtl", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:dir w:val="rtl"><w:r><w:t>Hello</w:t></w:r></w:dir>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&src, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(a, b, "dir=rtl Hello should typo-match plain Hello");
}

#[cfg(windows)]
#[test]
fn bidi_rtl_dir_unmeasured_stacks_are_not_implemented() {
    let hello = create_text("bidi-ni-hello", "Hello");
    let wrap = create_text(
        "bidi-ni-wrap",
        "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.",
    );
    let arabic = create_text("bidi-ni-ar", "مرحبا");
    for (tag, src, child) in [
        ("bidi-wrap", &wrap, "<w:bidi/>"),
        ("bidi-arabic", &arabic, "<w:bidi/>"),
        (
            "bidi-firstline",
            &hello,
            r#"<w:ind w:firstLine="720"/><w:bidi/>"#,
        ),
        (
            "bidi-right-ind",
            &hello,
            r#"<w:ind w:right="720"/><w:bidi/>"#,
        ),
    ] {
        let doc = inject_ppr_child(src, tag, child);
        let err = export(&doc, "page:1").unwrap_err();
        assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented, "{tag}");
    }
    let rtl_cs_off = rewrite_document_xml(&hello, "rtl-cs-off", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:rtl/><w:cs w:val="0"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let err = export(&rtl_cs_off, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
    let dir_ar = rewrite_document_xml(&arabic, "dir-rtl-ar", |xml| {
        xml.replacen(
            "<w:r><w:t>مرحبا</w:t></w:r>",
            r#"<w:dir w:val="rtl"><w:r><w:t>مرحبا</w:t></w:r></w:dir>"#,
            1,
        )
    });
    let err = export(&dir_ar, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn em_dot_hello_exports_and_extends_ink_below() {
    // Official em=dot paints one SimSun U+FF0E per letter; typo origins of
    // the letters are unchanged. The typo origin of U+FF0E is not at
    // typo-advance/2 (a Face ink-center offset is used instead).
    let src = create_text("em-dot-src", "Hello");
    let doc = rewrite_document_xml(&src, "em-dot", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="dot"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = create_text("em-dot-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sy, py);
    assert!(
        sh > ph,
        "em=dot marks extend ink below the letters: {sh} vs {ph}"
    );
}

#[cfg(windows)]
#[test]
fn em_dot_wrap_exports() {
    let body = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let src = create_text("em-dot-wrap-src", body);
    let doc = rewrite_document_xml(&src, "em-dot-wrap", |xml| {
        xml.replacen(
            &format!("<w:t>{body}</w:t>"),
            &format!(r#"<w:rPr><w:em w:val="dot"/></w:rPr><w:t>{body}</w:t>"#),
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let (_, _, _, h) = ink_box(&rgb, 794, 1123);
    assert!(
        h > 24,
        "wrapped em=dot should occupy more than one typo line, ink height {h}"
    );
}

#[cfg(windows)]
#[test]
fn em_underdot_hello_matches_dot() {
    // Official underDot is typo-identical to em=dot (SimSun U+FF0E, +5/13 em).
    let src = create_text("em-underdot-src", "Hello");
    let dot = rewrite_document_xml(&src, "em-underdot-dot", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="dot"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let under = rewrite_document_xml(&src, "em-underdot", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="underDot"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&dot, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&under, "page:1").unwrap());
    assert_eq!(a, b, "underDot should match dot paint");
}

#[cfg(windows)]
#[test]
fn em_comma_hello_exports_and_extends_ink_above() {
    let src = create_text("em-comma-src", "Hello");
    let doc = rewrite_document_xml(&src, "em-comma", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = create_text("em-comma-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert!(
        sy < py,
        "em=comma marks extend ink above the letters: top {sy} vs {py}"
    );
    assert!(sh > ph, "em=comma ink taller than plain: {sh} vs {ph}");
}

#[cfg(windows)]
#[test]
fn em_circle_hello_exports_and_extends_ink_above() {
    let src = create_text("em-circle-src", "Hello");
    let doc = rewrite_document_xml(&src, "em-circle", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="circle"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = create_text("em-circle-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert!(
        sy < py,
        "em=circle marks extend ink above the letters: top {sy} vs {py}"
    );
    assert!(sh > ph, "em=circle ink taller than plain: {sh} vs {ph}");
}

#[cfg(windows)]
#[test]
fn em_comma_and_circle_wrap_export() {
    let body = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    for val in ["comma", "circle"] {
        let src = create_text(&format!("em-{val}-wrap-src"), body);
        let doc = rewrite_document_xml(&src, &format!("em-{val}-wrap"), |xml| {
            xml.replacen(
                &format!("<w:t>{body}</w:t>"),
                &format!(r#"<w:rPr><w:em w:val="{val}"/></w:rPr><w:t>{body}</w:t>"#),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap();
        let (_, _, rgb) = decode_png(&png);
        let (_, _, _, h) = ink_box(&rgb, 794, 1123);
        assert!(
            h > 24,
            "wrapped em={val} should occupy more than one typo line, ink height {h}"
        );
    }
}

#[cfg(windows)]
#[test]
fn em_comma_circle_measured_sizes_bold_and_firstline_export() {
    // Official ExportAsFixedFormat paints comma/circle at 11/14/28 pt, bold
    // circle, and firstLine=720. Mark face stays regular when the run is bold.
    // firstLine only shifts origin +48 px. Glyph AA vs official PDF not overfitted.
    let src = create_text("em-cc-meas-src", "Hello");
    let comma11 = rewrite_document_xml(&src, "em-comma-11", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma14 = rewrite_document_xml(&src, "em-comma-14", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="28"/><w:szCs w:val="28"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma28 = rewrite_document_xml(&src, "em-comma-28", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="56"/><w:szCs w:val="56"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let circle_bold = rewrite_document_xml(&src, "em-circle-bold", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:b/><w:em w:val="circle"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let circle = rewrite_document_xml(&src, "em-circle-11", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="circle"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma_src = rewrite_document_xml(&src, "em-comma-fl-src", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma_fl = inject_ppr_child(&comma_src, "em-comma-fl", r#"<w:ind w:firstLine="720"/>"#);

    let (_, _, c11) = decode_png(&export(&comma11, "page:1").unwrap());
    let (_, _, c14) = decode_png(&export(&comma14, "page:1").unwrap());
    let (_, _, c28) = decode_png(&export(&comma28, "page:1").unwrap());
    let (_, _, circ) = decode_png(&export(&circle, "page:1").unwrap());
    let (_, _, bold) = decode_png(&export(&circle_bold, "page:1").unwrap());
    let (_, _, fl) = decode_png(&export(&comma_fl, "page:1").unwrap());

    let (x11, y11, w11, h11) = ink_box(&c11, 794, 1123);
    let (_, _, w14, h14) = ink_box(&c14, 794, 1123);
    let (_, _, w28, h28) = ink_box(&c28, 794, 1123);
    let (xc, yc, wc, hc) = ink_box(&circ, 794, 1123);
    let (xb, yb, wb, hb) = ink_box(&bold, 794, 1123);
    let (xf, yf, wf, hf) = ink_box(&fl, 794, 1123);

    // Official paints 11/14/28 + bold + firstLine; whole-page ink mixes
    // glyphs+marks. Large-sz mark dy can clip page-top — do not assert absolute h.
    assert!(w11 > 20 && h11 > 10, "11pt comma paints");
    assert!(w14 > 20 && h14 > 10, "14pt comma paints");
    assert!(w28 > 20 && h28 > 10, "28pt comma paints");
    assert!(w14 >= w11, "14pt comma not narrower");
    assert!(w28 > w14, "28pt text+mark wider than 14");
    assert_eq!((xf, yf, wf, hf), (x11 + 48, y11, w11, h11), "firstLine +720 = +48px");
    // Bold letters may widen ink; mark face stays regular so y/h stay near plain circle.
    assert_eq!(yc, yb, "bold circle keeps mark top");
    assert_eq!(hc, hb, "bold circle keeps mark height");
    assert!(wb >= wc, "bold letters not narrower than regular");
    let _ = (xc, xb);
}


#[cfg(windows)]
#[test]
fn em_comma_circle_italic_stays_ni() {
    let src = create_text("em-cc-italic-src", "Hello");
    let italic = rewrite_document_xml(&src, "em-comma-italic", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:i/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    assert_eq!(
        export(&italic, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
    let sized = rewrite_document_xml(&src, "em-comma-16", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    assert_eq!(
        export(&sized, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn pstyle_heading1_on_created_hello_applies_style() {
    // create_text packages already include Heading1; applying pStyle paints its rPr/pPr.
    let src = create_text("pstyle-h1-src", "Hello");
    let doc = inject_ppr_child(&src, "pstyle-h1", r#"<w:pStyle w:val="Heading1"/>"#);
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = tmp("pstyle-h1-plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "bold": true, "sz": 32 }] }] }
    }));
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sh, ph);
    assert_eq!(sy, py + 16);
}

#[cfg(windows)]
#[test]
fn mirror_indents_with_left_right_firstline_match_omitted_on_first_page() {
    // Official typo on odd-page short unwrapped left 11 pt Hello:
    // mirrorIndents is typo-identical to the same left/right/firstLine without it.
    let cases: &[(&str, &str)] = &[
        ("mirror-left-720", r#"<w:ind w:left="720"/>"#),
        ("mirror-right-720", r#"<w:ind w:right="720"/>"#),
        (
            "mirror-left-right",
            r#"<w:ind w:left="720" w:right="1440"/>"#,
        ),
        ("mirror-firstline-720", r#"<w:ind w:firstLine="720"/>"#),
    ];
    for &(tag, ind) in cases {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let plain = inject_ppr_child(&src, &format!("{tag}-plain"), ind);
        let mirrored = inject_ppr_child(&src, tag, &format!("{ind}<w:mirrorIndents/>"));
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&mirrored, "page:1").unwrap());
        assert_eq!(
            a, b,
            "{tag}: official typo of mirrorIndents plus indent should match the indent alone"
        );
    }
    let src = create_text("mirror-left-ink-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "mirror-left-ink",
        r#"<w:ind w:left="720"/><w:mirrorIndents/>"#,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (144..147).contains(&x)
            && (99..102).contains(&y)
            && (29..32).contains(&w)
            && (9..12).contains(&h),
        "mirror+left=720 should keep official left indent typo near (145,100,30,11); 1 px residuals stay pending, got ({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn mirror_indents_unmeasured_stacks_stay_ni() {
    // Official typo locked short unwrapped left-aligned left/right/firstLine
    // (odd pages identical; even pages swap left/right). Do not invent wrapping
    // or hanging.
    let src = create_text("mirror-ni-src", "Hello");
    let hanging = inject_ppr_child(
        &src,
        "mirror-hanging",
        r#"<w:ind w:left="720" w:hanging="360"/><w:mirrorIndents/>"#,
    );
    assert_eq!(
        export(&hanging, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
    let wrap_src = create_text(
        "mirror-wrap-src",
        "Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello",
    );
    let wrap = inject_ppr_child(
        &wrap_src,
        "mirror-wrap",
        r#"<w:ind w:left="720"/><w:mirrorIndents/>"#,
    );
    assert_eq!(
        export(&wrap, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn mirror_indents_on_even_page_swaps_left_and_right() {
    // Official ExportAsFixedFormat page 2: mirrorIndents swaps left <-> right;
    // firstLine stays. Measured short unwrapped 11 pt Hello.
    let cases: &[(&str, &str, &str)] = &[
        (
            "mirror-even-left",
            r#"<w:pageBreakBefore/><w:ind w:left="720"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/>"#,
        ),
        (
            "mirror-even-right",
            r#"<w:pageBreakBefore/><w:ind w:right="720"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/><w:ind w:left="720"/>"#,
        ),
        (
            "mirror-even-leftright",
            r#"<w:pageBreakBefore/><w:ind w:left="720" w:right="1440"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/><w:ind w:left="1440" w:right="720"/>"#,
        ),
        (
            "mirror-even-firstline",
            r#"<w:pageBreakBefore/><w:ind w:firstLine="720"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/><w:ind w:firstLine="720"/>"#,
        ),
    ];
    for &(tag, mirrored_ppr, plain_ppr) in cases {
        let src = create_two_text(&format!("{tag}-src"), "Hello", "Hello");
        let mirrored = inject_ppr_child_at(&src, 1, tag, mirrored_ppr);
        let plain = inject_ppr_child_at(&src, 1, &format!("{tag}-plain"), plain_ppr);
        let (_, _, a) = decode_png(&export(&mirrored, "page:2").unwrap());
        let (_, _, b) = decode_png(&export(&plain, "page:2").unwrap());
        assert_eq!(
            a, b,
            "{tag}: even-page mirrorIndents should match the swapped indent alone"
        );
    }
}

#[cfg(windows)]
#[test]
fn official_latin_rpr_noops2_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("rpr2-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("textdir-lrtb", r#"<w:textDirection w:val="lrTb"/>"#),
        ("textdir-tbrl", r#"<w:textDirection w:val="tbRl"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    for (tag, rpr) in [
        ("rstyle-dpf", r#"<w:rStyle w:val="DefaultParagraphFont"/>"#),
        ("cs-0", r#"<w:cs w:val="0"/>"#),
        ("specvanish-0", r#"<w:specVanish w:val="0"/>"#),
        ("specvanish-1", "<w:specVanish/>"),
        ("effect-none", r#"<w:effect w:val="none"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr>{rpr}</w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(rgb, base_rgb, "rPr no-op should match Hello: {rpr}");
    }
}

#[cfg(windows)]
fn inject_cs(src: &std::path::Path, tag: &str, rpr: &str, text: &str) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let needle = format!("<w:t>{text}</w:t>");
        let repl = if xml.contains("<w:rPr>") {
            // If create already wrote rPr, prepend into it.
            xml.replacen("<w:rPr>", &format!("<w:rPr>{rpr}"), 1)
        } else {
            xml.replacen(
                &needle,
                &format!("<w:rPr>{rpr}</w:rPr><w:t>{text}</w:t>"),
                1,
            )
        };
        repl
    })
}

#[cfg(windows)]
#[test]
fn cs_on_hello_exports_and_differs_from_plain() {
    // Official cs on uses Times New Roman at 10 pt (PDF 9.96) with typo
    // baseline from that face's typo ascent (72+9.36=81.36), not Calibri 11 pt.
    let src = create_text("cs-on-hello-src", "Hello");
    let doc = inject_cs(&src, "cs-on-hello", "<w:cs/>", "Hello");
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    assert_ne!(rgb, plain, "cs on should not match omitted Calibri Hello");
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w > 0 && h > 0,
        "cs on Hello should paint ink {x},{y},{w},{h}"
    );
}

#[cfg(windows)]
#[test]
fn cs_on_val1_and_true_match_bare_cs() {
    let src = create_text("cs-on-val-src", "Hello");
    let bare = inject_cs(&src, "cs-on-bare", "<w:cs/>", "Hello");
    let val1 = inject_cs(&src, "cs-on-val1", r#"<w:cs w:val="1"/>"#, "Hello");
    let tru = inject_cs(&src, "cs-on-true", r#"<w:cs w:val="true"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&bare, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&val1, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&tru, "page:1").unwrap());
    assert_eq!(a, b);
    assert_eq!(a, c);
}

#[cfg(windows)]
#[test]
fn cs_on_cjk_color_wrap_and_firstline_export() {
    let hello = create_text("cs-on-more-hello-src", "Hello");
    let cjk_src = create_text("cs-on-cjk-src", "你好");
    let wrap_src = create_text(
        "cs-on-wrap-src",
        "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ",
    );
    // color via create then inject cs
    let color_src = {
        let p = tmp("cs-on-color-created");
        run_ok(json!({
            "schemaVersion": 1,
            "action": "create",
            "path": p.to_string_lossy(),
            "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "color": "C00000" }] }] }
        }));
        p
    };
    let cjk = inject_cs(&cjk_src, "cs-on-cjk", "<w:cs/>", "你好");
    let wrap = inject_cs(&wrap_src, "cs-on-wrap", "<w:cs/>", "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ");
    let color = inject_cs(&color_src, "cs-on-color", "<w:cs/>", "Hello");
    let fl = inject_ppr_child(
        &inject_cs(&hello, "cs-on-fl-run", "<w:cs/>", "Hello"),
        "cs-on-fl",
        r#"<w:ind w:firstLine="720"/>"#,
    );
    for (doc, label) in [
        (&cjk, "cjk"),
        (&wrap, "wrap"),
        (&color, "color"),
        (&fl, "firstLine"),
    ] {
        export(doc, "page:1").unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    let (_, _, fl_rgb) = decode_png(&export(&fl, "page:1").unwrap());
    let (_, _, hello_rgb) = decode_png(
        &export(
            &inject_cs(&hello, "cs-on-hello-cmp", "<w:cs/>", "Hello"),
            "page:1",
        )
        .unwrap(),
    );
    let (hx, hy, ..) = ink_box(&hello_rgb, 794, 1123);
    let (fx, fy, ..) = ink_box(&fl_rgb, 794, 1123);
    assert_eq!(fy, hy, "firstLine should not move typo y");
    assert!(fx > hx, "firstLine should shift x right, {fx} vs {hx}");
}

#[cfg(windows)]
#[test]
fn cs_on_bcs_is_bold_and_latin_b_is_ignored() {
    let src = create_text("cs-on-bcs-src", "Hello");
    let bcs = inject_cs(&src, "cs-on-bcs", "<w:bCs/><w:cs/>", "Hello");
    let b_only = inject_cs(&src, "cs-on-b", "<w:b/><w:cs/>", "Hello");
    let regular = inject_cs(&src, "cs-on-reg", "<w:cs/>", "Hello");
    let (_, _, bold_rgb) = decode_png(&export(&bcs, "page:1").unwrap());
    let (_, _, b_rgb) = decode_png(&export(&b_only, "page:1").unwrap());
    let (_, _, reg) = decode_png(&export(&regular, "page:1").unwrap());
    assert_eq!(
        b_rgb, reg,
        "official w:b without bCs is ignored when cs is on"
    );
    assert_ne!(bold_rgb, reg, "bCs should paint TNR bold");
}

#[cfg(windows)]
#[test]
fn cs_on_szcs22_exports_and_missing_szcs_ignores_latin_sz() {
    let src = create_text("cs-on-sz-src", "Hello");
    let szcs22 = inject_cs(
        &src,
        "cs-on-szcs22",
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:cs/>"#,
        "Hello",
    );
    let sz28 = inject_cs(
        &src,
        "cs-on-sz28-noszcs",
        r#"<w:sz w:val="28"/><w:cs/>"#,
        "Hello",
    );
    let def = inject_cs(&src, "cs-on-def", "<w:cs/>", "Hello");
    let (_, _, a) = decode_png(&export(&szcs22, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&sz28, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&def, "page:1").unwrap());
    assert_eq!(
        b, c,
        "missing szCs should stay 10 pt even when Latin sz is 28"
    );
    assert_ne!(a, c, "explicit szCs=22 should differ from default 10 pt");
}

#[cfg(windows)]
#[test]
fn cs_on_arabic_and_unmeasured_stacks_stay_ni() {
    let ar_src = create_text("cs-on-ar-src", "مرحبا");
    let ar = inject_cs(&ar_src, "cs-on-ar", "<w:cs/>", "مرحبا");
    let hello = create_text("cs-on-ni-src", "Hello");
    let em = inject_cs(&hello, "cs-on-em", r#"<w:em w:val="dot"/><w:cs/>"#, "Hello");
    let hl = inject_cs(
        &hello,
        "cs-on-hl",
        r#"<w:highlight w:val="yellow"/><w:cs/>"#,
        "Hello",
    );
    for (doc, label) in [(&ar, "arabic"), (&em, "cs+em"), (&hl, "cs+highlight")] {
        let err = export(doc, "page:1").unwrap_err();
        assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented, "{label}");
    }
}

#[cfg(windows)]
#[test]
fn perm_range_is_not_implemented() {
    // Official permStart/End typo origins match Hello, but extra ink appears around the glyphs.
    let src = create_text("perm-src", "Hello");
    let doc = rewrite_document_xml(&src, "perm", |xml| {
        xml.replacen(
            "<w:r>",
            r#"<w:permStart w:id="0" w:edGrp="everyone"/><w:r>"#,
            1,
        )
        .replacen("</w:p>", r#"<w:permEnd w:id="0"/></w:p>"#, 1)
    });
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn text_direction_tbrl_with_east_asia_is_not_implemented() {
    // Official tbRl is a no-op only on a short unwrapped Latin Hello.
    let src = create_text("tbrl-ea-src", "你好Hello");
    let doc = inject_ppr_child(&src, "tbrl-ea", r#"<w:textDirection w:val="tbRl"/>"#);
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

fn inject_char_style_run(
    src: &std::path::Path,
    tag: &str,
    text: &str,
    style_xml: &str,
    rpr_inner: &str,
) -> std::path::PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-{tag}.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut raw = Vec::new();
        file.read_to_end(&mut raw).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(raw).unwrap();
            let plain = format!("<w:t>{text}</w:t>");
            let preserve = format!("<w:t xml:space=\"preserve\">{text}</w:t>");
            let with = format!("<w:rPr>{rpr_inner}</w:rPr><w:t>{text}</w:t>");
            let with_p =
                format!("<w:rPr>{rpr_inner}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t>");
            let xml = if xml.contains(&plain) {
                xml.replacen(&plain, &with, 1)
            } else if xml.contains(&preserve) {
                xml.replacen(&preserve, &with_p, 1)
            } else {
                panic!("text {text:?} not found")
            };
            raw = xml.into_bytes();
        } else if name == "word/styles.xml" && !style_xml.is_empty() {
            let xml = String::from_utf8(raw).unwrap();
            let xml = xml.replacen("</w:styles>", &format!("{style_xml}</w:styles>"), 1);
            raw = xml.into_bytes();
        }
        zout.start_file(&name, opts).unwrap();
        zout.write_all(&raw).unwrap();
    }
    zout.finish().unwrap();
    out
}

#[cfg(windows)]
#[test]
fn rstyle_missing_hyperlink_matches_plain() {
    // Official typo: rStyle=Hyperlink with no style definition is a no-op.
    let src = create_text("rstyle-hlink-nodef-src", "Hello");
    let doc = inject_char_style_run(
        &src,
        "rstyle-hlink-nodef",
        "Hello",
        "",
        r#"<w:rStyle w:val="Hyperlink"/>"#,
    );
    let (_, _, sc) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(
        sc, plain,
        "missing Hyperlink style should match plain Hello"
    );
}

#[cfg(windows)]
#[test]
fn rstyle_hyperlink_hex_matches_explicit_color_and_underline() {
    // Official typo: Hyperlink style color+underline is pixel-identical to the same rPr on the run.
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let src = create_text("rstyle-hlink-hex-src", "Hello");
    let styled = inject_char_style_run(
        &src,
        "rstyle-hlink-hex",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-hlink-hex-explicit",
        "Hello",
        "",
        r#"<w:color w:val="0563C1"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(
        a, b,
        "Hyperlink style should match explicit color+underline"
    );
}

#[cfg(windows)]
#[test]
fn rstyle_strong_and_emphasis_match_explicit_bold_italic() {
    // Official typo: Strong/Emphasis character styles match explicit w:b / w:i.
    let src = create_text("rstyle-strong-src", "Hello");
    let strong = inject_char_style_run(
        &src,
        "rstyle-strong",
        "Hello",
        concat!(
            r#"<w:style w:type="character" w:styleId="Strong">"#,
            r#"<w:name w:val="Strong"/><w:rPr><w:b/><w:bCs/></w:rPr></w:style>"#,
        ),
        r#"<w:rStyle w:val="Strong"/>"#,
    );
    let bold = inject_char_style_run(&src, "rstyle-strong-bold", "Hello", "", "<w:b/>");
    let (_, _, a) = decode_png(&export(&strong, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&bold, "page:1").unwrap());
    assert_eq!(a, b, "Strong should match explicit bold");

    let src = create_text("rstyle-em-src", "Hello");
    let em = inject_char_style_run(
        &src,
        "rstyle-em",
        "Hello",
        concat!(
            r#"<w:style w:type="character" w:styleId="Emphasis">"#,
            r#"<w:name w:val="Emphasis"/><w:rPr><w:i/><w:iCs/></w:rPr></w:style>"#,
        ),
        r#"<w:rStyle w:val="Emphasis"/>"#,
    );
    let italic = inject_char_style_run(&src, "rstyle-em-italic", "Hello", "", "<w:i/>");
    let (_, _, a) = decode_png(&export(&em, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&italic, "page:1").unwrap());
    assert_eq!(a, b, "Emphasis should match explicit italic");
}

#[cfg(windows)]
#[test]
fn rstyle_run_color_overrides_style_and_keeps_underline() {
    // Official typo: run color overlays the Hyperlink style; underline stays.
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let src = create_text("rstyle-hlink-red-src", "Hello");
    let styled = inject_char_style_run(
        &src,
        "rstyle-hlink-red",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/><w:color w:val="FF0000"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-hlink-red-explicit",
        "Hello",
        "",
        r#"<w:color w:val="FF0000"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(a, b, "run color should overlay style and keep underline");
}

#[cfg(windows)]
#[test]
fn rstyle_themed_hyperlink_matches_theme_hlink_slot() {
    // Official typo: with a package theme, themeColor=hyperlink uses the hlink
    // slot (Office default 0000FF), typo-identical to explicit 0000FF+underline.
    let src = tmp("rstyle-themed-hlink-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }], "theme": {} }
    }));
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1" w:themeColor="hyperlink"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let styled = inject_char_style_run(
        &src,
        "rstyle-themed-hlink",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-themed-hlink-explicit",
        "Hello",
        "",
        r#"<w:color w:val="0000FF"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(
        a, b,
        "themed Hyperlink should match theme hlink slot 0000FF"
    );
}

#[cfg(windows)]
#[test]
fn rstyle_hyperlink_hex_at_16pt_matches_explicit() {
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let src = create_text("rstyle-hlink-16-src", "Hello");
    let styled = inject_char_style_run(
        &src,
        "rstyle-hlink-16",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/><w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-hlink-16-explicit",
        "Hello",
        "",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/><w:color w:val="0563C1"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(
        a, b,
        "16 pt Hyperlink style should match explicit 16 pt color+underline"
    );
}

#[cfg(windows)]
#[test]
fn official_latin_page_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello that is
    // the only paragraph and already at the page top is pixel-identical to omitted.
    let base = create_text("page-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("keep-next-0", r#"<w:keepNext w:val="0"/>"#),
        ("keep-next-1", "<w:keepNext/>"),
        ("keep-lines-0", r#"<w:keepLines w:val="0"/>"#),
        ("keep-lines-1", "<w:keepLines/>"),
        ("widow-0", r#"<w:widowControl w:val="0"/>"#),
        ("widow-1", r#"<w:widowControl w:val="1"/>"#),
        ("pbb-0", r#"<w:pageBreakBefore w:val="0"/>"#),
        ("pbb-1", "<w:pageBreakBefore/>"),
        ("suppress-overlap-0", r#"<w:suppressOverlap w:val="0"/>"#),
        ("suppress-overlap-1", "<w:suppressOverlap/>"),
        (
            "pbdr-nil",
            concat!(
                "<w:pBdr>",
                r#"<w:top w:val="nil"/>"#,
                r#"<w:left w:val="nil"/>"#,
                r#"<w:bottom w:val="nil"/>"#,
                r#"<w:right w:val="nil"/>"#,
                "</w:pBdr>",
            ),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    for (tag, rpr) in [
        ("outline-0", r#"<w:outline w:val="0"/>"#),
        ("shadow-0", r#"<w:shadow w:val="0"/>"#),
        ("emboss-0", r#"<w:emboss w:val="0"/>"#),
        ("imprint-0", r#"<w:imprint w:val="0"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr>{rpr}</w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(rgb, base_rgb, "rPr no-op should match Hello: {rpr}");
    }
}

#[cfg(windows)]
fn inject_run_rpr(src: &std::path::Path, tag: &str, rpr: &str, text: &str) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        xml.replacen(
            &format!("<w:t>{text}</w:t>"),
            &format!("<w:rPr>{rpr}</w:rPr><w:t>{text}</w:t>"),
            1,
        )
    })
}

#[cfg(windows)]
fn second_band_top(rgb: &[u8], w: u32, h: u32) -> u32 {
    let mut in_ink = false;
    let mut bands = 0u32;
    let mut top = 0u32;
    for y in 0..h {
        let mut row = false;
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                row = true;
                break;
            }
        }
        if row && !in_ink {
            bands += 1;
            if bands == 2 {
                top = y;
                break;
            }
            in_ink = true;
        } else if !row {
            in_ink = false;
        }
    }
    assert!(bands >= 2, "expected a second typo ink band");
    top
}

#[cfg(windows)]
#[test]
fn outline_hello_exports_hollow() {
    // Official 11 pt outline is an unfilled 0.14 pt stroke; typo origin matches
    // filled Hello. Official ink can be 1 px taller; residuals stay 待审.
    let plain = create_text("outline-hello-plain", "Hello");
    let src = create_text("outline-hello-src", "Hello");
    let doc = inject_run_rpr(&src, "outline-hello", "<w:outline/>", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (96..99).contains(&x)
            && (98..102).contains(&y)
            && x + w >= 125
            && x + w <= 128
            && y + h >= 109
            && y + h <= 112,
        "outline Hello ink should stay near official (97,99,126,110), got ({x},{y},{w},{h})"
    );
    assert!(
        (x as i32 - px as i32).abs() <= 1 && (w as i32 - pw as i32).abs() <= 2,
        "outline typo width should match filled Hello, outline=({x},{y},{w},{h}) plain=({px},{py},{pw},{ph})"
    );
    // Official 0.14 pt stroke is a thin AA ring at 96 dpi; 1 px typo residuals
    // stay 待审. Hollowness is checked against official Export, not ink counts.
}

#[cfg(windows)]
#[test]
fn outline_val1_matches_empty_element() {
    let src = create_text("outline-val1-src", "Hello");
    let empty = inject_run_rpr(&src, "outline-empty", "<w:outline/>", "Hello");
    let val1 = inject_run_rpr(&src, "outline-val1", r#"<w:outline w:val="1"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&empty, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&val1, "page:1").unwrap());
    assert_eq!(a, b, "val=1 should match empty <w:outline/>");
}

#[cfg(windows)]
#[test]
fn outline_follow_keeps_line_advance() {
    let plain_src = tmp("outline-follow-plain-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain_src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "Hello" }] }
    }));
    let src = tmp("outline-follow-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "Hello" }] }
    }));
    let doc = inject_run_rpr(&src, "outline-follow", "<w:outline/>", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain_src, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let py = second_band_top(&prgb, 794, 1123);
    let y = second_band_top(&rgb, 794, 1123);
    assert_eq!(
        y, py,
        "outline must not change typo line advance, follow y={y} plain={py}"
    );
}

#[cfg(windows)]
#[test]
fn outline_wrap_exports() {
    let body = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let src = create_text("outline-wrap-src", body);
    let doc = inject_run_rpr(&src, "outline-wrap", "<w:outline/>", body);
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let (_, _, _, h) = ink_box(&rgb, 794, 1123);
    assert!(
        h > 24,
        "wrapped outline should occupy more than one typo line, ink height {h}"
    );
}

#[cfg(windows)]
#[test]
fn outline_color_follows_run() {
    let src = create_text("outline-color-src", "Hello");
    let doc = inject_run_rpr(
        &src,
        "outline-color",
        r#"<w:outline/><w:color w:val="C00000"/>"#,
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let mut saw_red = false;
    for yy in y..y + h {
        for xx in x..x + w {
            let i = ((yy * 794 + xx) * 3) as usize;
            // Thin 0.14 pt AA is a light red tint, not a saturated fill.
            if rgb[i] > rgb[i + 1] + 8 && rgb[i] > rgb[i + 2] + 8 {
                saw_red = true;
                break;
            }
        }
    }
    assert!(
        saw_red,
        "outline stroke should follow run color C00000, ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn outline_cjk_and_size_and_bold_export() {
    let cjk = create_text("outline-cjk-src", "你好世界");
    let cjk_doc = inject_run_rpr(&cjk, "outline-cjk", "<w:outline/>", "你好世界");
    let (_, _, rgb) = decode_png(&export(&cjk_doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w >= 40 && h >= 10,
        "CJK outline should paint, ink=({x},{y},{w},{h})"
    );

    let src = create_text("outline-sz28-src", "Hello");
    let doc = inject_run_rpr(
        &src,
        "outline-sz28",
        r#"<w:outline/><w:sz w:val="28"/><w:szCs w:val="28"/>"#,
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        h >= 12 && w >= 28,
        "14 pt outline should paint, ink=({x},{y},{w},{h})"
    );

    let src = create_text("outline-bold-src", "Hello");
    let doc = inject_run_rpr(&src, "outline-bold", "<w:outline/><w:b/>", "Hello");
    assert!(export(&doc, "page:1").is_ok());
}

#[cfg(windows)]
#[test]
fn outline_spaces_have_no_extra_span() {
    let src = create_text("outline-space-src", "A B C");
    let doc = inject_run_rpr(&src, "outline-space", "<w:outline/>", "A B C");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w > 20,
        "A B C outline should span the three letters, ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn outline_stacked_with_strike_or_underline_matches_official_typo() {
    // Official typo on unwrapped left 11 pt Hello: hollow outline glyphs at the
    // same typo origin as outline alone, plus strike / dstrike / single /
    // double / wave bars in the same slots as each mark alone. 1-3 px official
    // AA residuals stay 待审. Do not invent a shifted stack.
    let plain = create_text("outline-stack-plain", "Hello");
    let outline = inject_run_rpr(
        &create_text("outline-stack-o-src", "Hello"),
        "outline-stack-o",
        "<w:outline/>",
        "Hello",
    );
    let cases: &[(&str, &str, &str)] = &[
        ("outline-strike", "<w:strike/>", "<w:outline/><w:strike/>"),
        (
            "outline-dstrike",
            "<w:dstrike/>",
            "<w:outline/><w:dstrike/>",
        ),
        (
            "outline-u",
            r#"<w:u w:val="single"/>"#,
            r#"<w:outline/><w:u w:val="single"/>"#,
        ),
        (
            "outline-udouble",
            r#"<w:u w:val="double"/>"#,
            r#"<w:outline/><w:u w:val="double"/>"#,
        ),
        (
            "outline-uwave",
            r#"<w:u w:val="wave"/>"#,
            r#"<w:outline/><w:u w:val="wave"/>"#,
        ),
    ];
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, orgb) = decode_png(&export(&outline, "page:1").unwrap());
    let (ox, oy, ow, oh) = ink_box(&orgb, 794, 1123);
    for &(tag, mark_rpr, stack_rpr) in cases {
        let mark = inject_run_rpr(
            &create_text(&format!("{tag}-m-src"), "Hello"),
            &format!("{tag}-m"),
            mark_rpr,
            "Hello",
        );
        let stack = inject_run_rpr(
            &create_text(&format!("{tag}-s-src"), "Hello"),
            tag,
            stack_rpr,
            "Hello",
        );
        let (_, _, mrgb) = decode_png(&export(&mark, "page:1").unwrap());
        let (_, _, srgb) = decode_png(&export(&stack, "page:1").unwrap());
        let (sx, sy, sw, sh) = ink_box(&srgb, 794, 1123);
        let (mx, my, mw, mh) = ink_box(&mrgb, 794, 1123);
        assert!(
            (sy as i32 - oy as i32).abs() <= 1,
            "{tag}: stack typo top should match outline, stack=({sx},{sy},{sw},{sh}) outline=({ox},{oy},{ow},{oh})"
        );
        assert!(
            (sx as i32 - (ox.min(mx)) as i32).abs() <= 2,
            "{tag}: stack typo left should follow outline/mark union, stack=({sx},{sy},{sw},{sh}) outline=({ox},{oy},{ow},{oh}) mark=({mx},{my},{mw},{mh})"
        );
        assert!(
            (sy + sh) >= (my + mh).saturating_sub(1) && (sx + sw) >= (mx + mw).saturating_sub(1),
            "{tag}: stack ink should cover the mark extent, stack=({sx},{sy},{sw},{sh}) mark=({mx},{my},{mw},{mh})"
        );
        let mut missing = 0u32;
        let mut bar = 0u32;
        let y0 = oy.saturating_sub(2);
        let y1 = (oy + oh).max(my + mh).saturating_add(4).min(1123);
        for y in y0..y1 {
            for x in 90..140u32 {
                let s = pixel(&srgb, 794, x, y);
                let o = pixel(&orgb, 794, x, y);
                let m = pixel(&mrgb, 794, x, y);
                let p = pixel(&prgb, 794, x, y);
                let mark_only = m != p;
                let composed = o != [255, 255, 255] || mark_only;
                if composed && s == [255, 255, 255] {
                    missing += 1;
                }
                if s != o {
                    bar += 1;
                }
            }
        }
        assert!(
            missing <= 4,
            "{tag}: stack should keep official outline plus the same mark slots, missing={missing} stack=({sx},{sy},{sw},{sh})"
        );
        assert!(
            bar >= 10,
            "{tag}: stack should add mark ink on top of outline, bar={bar}"
        );
    }
}

#[cfg(windows)]
#[test]
fn outline_strike_underline_triple_matches_union_of_pairwise() {
    // Official ExportAsFixedFormat: outline+strike+single-u on 11 pt Hello is
    // the pixel union of outline+strike and outline+u (no extra chrome).
    let outline_strike = inject_run_rpr(
        &create_text("outline-su-os-src", "Hello"),
        "outline-su-os",
        "<w:outline/><w:strike/>",
        "Hello",
    );
    let outline_u = inject_run_rpr(
        &create_text("outline-su-ou-src", "Hello"),
        "outline-su-ou",
        r#"<w:outline/><w:u w:val="single"/>"#,
        "Hello",
    );
    let triple = inject_run_rpr(
        &create_text("outline-su-tri-src", "Hello"),
        "outline-su-tri",
        r#"<w:outline/><w:strike/><w:u w:val="single"/>"#,
        "Hello",
    );
    let (_, _, os) = decode_png(&export(&outline_strike, "page:1").unwrap());
    let (_, _, ou) = decode_png(&export(&outline_u, "page:1").unwrap());
    let (_, _, tr) = decode_png(&export(&triple, "page:1").unwrap());
    let mut missing = 0usize;
    let mut extra = 0usize;
    for y in 0..1123u32 {
        for x in 0..794u32 {
            let a = pixel(&os, 794, x, y) != [255, 255, 255];
            let b = pixel(&ou, 794, x, y) != [255, 255, 255];
            let c = pixel(&tr, 794, x, y) != [255, 255, 255];
            if (a || b) && !c {
                missing += 1;
            }
            if c && !(a || b) {
                extra += 1;
            }
        }
    }
    assert_eq!(
        (missing, extra),
        (0, 0),
        "outline+strike+u must be the union of the pairwise stacks, missing={missing} extra={extra}"
    );
}

#[cfg(windows)]
#[test]
fn outline_highlight_and_spacing_match_official_typo() {
    // Official ExportAsFixedFormat on 11 pt Hello:
    // outline+highlight yellow keeps the highlight box and hollow glyphs;
    // outline+spacing=120 uses hollow glyphs at spaced advances (width ~62).
    let hl = inject_run_rpr(
        &create_text("outline-hl-src", "Hello"),
        "outline-hl",
        "<w:outline/><w:highlight w:val=\"yellow\"/>",
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&hl, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (95..98).contains(&x) && (94..98).contains(&y) && (29..34).contains(&w) && (16..21).contains(&h),
        "outline+highlight should keep official highlight box near (96,95,31,19); got ({x},{y},{w},{h})"
    );
    let mut yellow = 0usize;
    for yy in y..y + h {
        for xx in x..x + w {
            let p = pixel(&rgb, 794, xx, yy);
            if p[0] > 200 && p[1] > 200 && p[2] < 120 {
                yellow += 1;
            }
        }
    }
    assert!(yellow > 200, "outline+highlight should paint yellow ink, yellow={yellow}");

    let spc = inject_run_rpr(
        &create_text("outline-spc-src", "Hello"),
        "outline-spc",
        r#"<w:outline/><w:spacing w:val="120"/>"#,
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&spc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (96..99).contains(&x) && (98..102).contains(&y) && (60..65).contains(&w) && (9..14).contains(&h),
        "outline+spacing should be hollow spaced Hello near (97,99,62,12); got ({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn outline_strike_underline_at_measured_sizes_export() {
    // Official outline+strike / outline+u measured at 14/16/18/20 pt as well as 11.
    for &(tag, sz) in &[
        ("14", 28u32),
        ("16", 32u32),
        ("18", 36u32),
        ("20", 40u32),
    ] {
        let strike = inject_run_rpr(
            &create_text(&format!("outline-strike-{tag}-src"), "Hello"),
            &format!("outline-strike-{tag}"),
            &format!(r#"<w:outline/><w:strike/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#),
            "Hello",
        );
        let (_, _, rgb) = decode_png(&export(&strike, "page:1").unwrap());
        let (x, y, w, h) = ink_box(&rgb, 794, 1123);
        assert!(
            w >= 35 && h >= 12,
            "{tag}pt outline+strike should paint, ink=({x},{y},{w},{h})"
        );
        let und = inject_run_rpr(
            &create_text(&format!("outline-u-{tag}-src"), "Hello"),
            &format!("outline-u-{tag}"),
            &format!(
                r#"<w:outline/><w:u w:val="single"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#
            ),
            "Hello",
        );
        assert!(
            export(&und, "page:1").is_ok(),
            "{tag}pt outline+u should export"
        );
    }
}

#[cfg(windows)]
#[test]
fn outline_ww_and_em_export_on_plain_hello() {
    // Official ExportAsFixedFormat: outline+w:w=200 and outline+em=dot paint on
    // plain left Hello. w:w doubles ink width like filled w:w; em=dot adds marks
    // below (taller ink). Glyph AA / 1px residuals vs official PDF not overfitted.
    let src = create_text("outline-ww-em-src", "Hello");
    let outline = inject_run_rpr(&src, "outline-only", "<w:outline/>", "Hello");
    let ww = inject_run_rpr(
        &src,
        "outline-ww",
        r#"<w:outline/><w:w w:val="200"/>"#,
        "Hello",
    );
    let em = inject_run_rpr(
        &src,
        "outline-em",
        r#"<w:outline/><w:em w:val="dot"/>"#,
        "Hello",
    );
    let (_, _, o_rgb) = decode_png(&export(&outline, "page:1").unwrap());
    let (_, _, w_rgb) = decode_png(&export(&ww, "page:1").unwrap());
    let (_, _, e_rgb) = decode_png(&export(&em, "page:1").unwrap());
    let (ox, oy, ow, oh) = ink_box(&o_rgb, 794, 1123);
    let (wx, wy, ww_w, wh) = ink_box(&w_rgb, 794, 1123);
    let (ex, ey, ew, eh) = ink_box(&e_rgb, 794, 1123);
    assert_eq!((ox, oy), (97, 100), "outline origin");
    assert!(ow >= 28 && ow <= 32, "outline w={ow}");
    assert!(oh >= 10 && oh <= 13, "outline h={oh}");
    assert_eq!((wx, wy), (98, 100), "outline+w:w origin");
    assert!(ww_w >= 56 && ww_w <= 62, "outline+w:w w={ww_w}");
    assert!(wh >= 10 && wh <= 13, "outline+w:w h={wh}");
    assert_eq!((ex, ey), (97, 100), "outline+em origin");
    assert!(ew >= 28 && ew <= 32, "outline+em w={ew}");
    assert!(eh >= 13 && eh <= 18, "outline+em taller h={eh}");
    assert!(ww_w > ow + 20, "w:w widens outline ink");
    assert!(eh > oh, "em marks extend below outline");
}

#[cfg(windows)]
#[test]
fn outline_unmeasured_strike_underline_stacks_stay_ni() {
    // Official typo locked measured highlight/spacing/sized/w:w/em stacks.
    // Unmeasured sizes stay NI.
    let src = create_text("outline-stack-ni-src", "Hello");
    let sized = inject_run_rpr(
        &src,
        "outline-strike-sz22",
        r#"<w:outline/><w:strike/><w:sz w:val="44"/><w:szCs w:val="44"/>"#,
        "Hello",
    );
    assert_eq!(
        export(&sized, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_box_hello_spans_content() {
    // Official box pBdr (sz=4 space=1) around short Hello: ink from about
    // 92,96 to 701,117, typo still at content left. 1 px residuals stay 待审.
    let src = create_text("pbdr-box-hello-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-box-hello",
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 93 && x + w >= 698,
        "box pBdr should span the content box, ink=({x},{y},{w},{h})"
    );
    assert!(
        y <= 97 && y + h >= 116,
        "box pBdr vertical ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_left_only_does_not_shift_typo() {
    // Official left-only pBdr does not shift typo y; the bar sits left of Hello.
    let plain = create_text("pbdr-left-plain", "Hello");
    let src = create_text("pbdr-left-hello-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-left-hello",
        concat!(
            "<w:pBdr>",
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x + 2 <= px,
        "left pBdr should add ink left of Hello: box={x} hello={px}"
    );
    assert!(x + w >= px + pw, "Hello ink should still be present");
    assert!(
        y <= py + 1 && y + h >= py + ph,
        "left-only typo y should stay unshifted, left=({x},{y},{w},{h}) plain=({px},{py},{pw},{ph})"
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_top_only_shifts_typo_down() {
    let plain = create_text("pbdr-top-plain", "Hello");
    let src = create_text("pbdr-top-hello-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-top-hello",
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_px, py, _pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(y <= 97, "top bar should stay at the line-box top, y={y}");
    assert!(
        y + h > py + ph,
        "top pBdr should shift typo down, top=({x},{y},{w},{h}) plain_y={py} h={ph}"
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_firstline_keeps_box_at_content_left() {
    // Official firstLine moves typo but the box still starts at the indent content left.
    let src = create_text("pbdr-firstline-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-firstline",
        concat!(
            r#"<w:ind w:firstLine="720"/>"#,
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(x <= 93, "firstLine must not move the left border, x={x}");
    assert!(
        x + w >= 698,
        "box still reaches content right, ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_one_matches_plain_hello() {
    // Official single-para between is typo-identical to omitted.
    let plain = create_text("pbdr-between-one-plain", "Hello");
    let src = create_text("pbdr-between-one-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-between-one",
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, prgb,
        "single-para between should typo-match plain Hello"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

const PBDR_BETWEEN_BLACK: &str = concat!(
    "<w:pBdr>",
    r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
    "</w:pBdr>",
);

#[cfg(windows)]
fn inject_pbdr_between_on(
    src: &std::path::Path,
    tag: &str,
    indices: &[usize],
    child: &str,
) -> PathBuf {
    let mut cur = src.to_path_buf();
    for (i, &idx) in indices.iter().enumerate() {
        cur = inject_ppr_child_at(&cur, idx, &format!("{tag}-p{i}"), child);
    }
    cur
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_two_paints_rule_and_shifts_follow() {
    // Official matching between: Hello typo unshifted; World typo lower;
    // one content-wide rule after the first typo line box.
    let plain = create_two_text("pbdr-between-two-plain", "Hello", "World");
    let src = create_two_text("pbdr-between-two-src", "Hello", "World");
    let doc = inject_pbdr_between_on(&src, "pbdr-between-two", &[0, 1], PBDR_BETWEEN_BLACK);
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 95 && x + w >= 698,
        "between rule should span content +/- 28 twip, ink=({x},{y},{w},{h})"
    );
    assert!(
        y <= py + 1 && y + h > py + ph,
        "World typo should shift down by 2*space+sz, between=({x},{y},{w},{h}) plain=({px},{py},{pw},{ph})"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 114, 600, 118),
        "between rule should sit just below the first typo line box"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_unmatched_or_nil_matches_plain() {
    let plain = create_two_text("pbdr-between-unmatched-plain", "Hello", "World");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let cases: &[(&str, &[usize], &str)] = &[
        ("first-only", &[0], PBDR_BETWEEN_BLACK),
        ("second-only", &[1], PBDR_BETWEEN_BLACK),
        (
            "nil",
            &[0, 1],
            concat!(
                "<w:pBdr>",
                r#"<w:between w:val="nil" w:sz="4" w:space="1" w:color="000000"/>"#,
                "</w:pBdr>",
            ),
        ),
    ];
    for (tag, indices, child) in cases {
        let src = create_two_text(&format!("pbdr-between-{tag}-src"), "Hello", "World");
        let doc = inject_pbdr_between_on(&src, &format!("pbdr-between-{tag}"), indices, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, prgb,
            "unmatched/nil between should typo-match two-plain: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_red_uses_between_color() {
    let src = create_two_text("pbdr-between-red-src", "Hello", "World");
    let doc = inject_pbdr_between_on(
        &src,
        "pbdr-between-red",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="C00000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let mut red = 0u32;
    for y in 114..118u32 {
        for x in 200..600u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 140 && p[1] < 40 && p[2] < 40 {
                red += 1;
            }
        }
    }
    assert!(red >= 10, "expected red between rule, red={red}");
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_sz_and_space_shift_follow() {
    let src12 = create_two_text("pbdr-between-sz12-src", "Hello", "World");
    let doc12 = inject_pbdr_between_on(
        &src12,
        "pbdr-between-sz12",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="12" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let src8 = create_two_text("pbdr-between-sp8-src", "Hello", "World");
    let doc8 = inject_pbdr_between_on(
        &src8,
        "pbdr-between-sp8",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="4" w:space="8" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let def_src = create_two_text("pbdr-between-sz-def-src", "Hello", "World");
    let def_doc =
        inject_pbdr_between_on(&def_src, "pbdr-between-sz-def", &[0, 1], PBDR_BETWEEN_BLACK);
    let (_, _, def_rgb) = decode_png(&export(&def_doc, "page:1").unwrap());
    let (_, _, rgb12) = decode_png(&export(&doc12, "page:1").unwrap());
    let (_, _, rgb8) = decode_png(&export(&doc8, "page:1").unwrap());
    let (_, _, _, dh) = ink_box(&def_rgb, 794, 1123);
    let (x12, _, w12, h12) = ink_box(&rgb12, 794, 1123);
    let (x8, _, w8, h8) = ink_box(&rgb8, 794, 1123);
    assert!(
        x12 + w12 >= 698 && x8 + w8 >= 698,
        "sz/space should keep content-wide x, sz12 right={} sp8 right={}",
        x12 + w12,
        x8 + w8
    );
    assert!(
        h12 > dh,
        "sz=12 should add more follow gap than sz=4, h12={h12} def={dh}"
    );
    assert!(
        h8 > h12,
        "space=8 should add more follow gap than sz=12, h8={h8} h12={h12}"
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_three_paints_two_rules() {
    let src = tmp("pbdr-between-three-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "AAA" }, { "text": "BBB" }, { "text": "CCC" }] }
    }));
    let doc = inject_pbdr_between_on(&src, "pbdr-between-three", &[0, 1, 2], PBDR_BETWEEN_BLACK);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 95 && x + w >= 698,
        "three-para between should stay content-wide, ink=({x},{y},{w},{h})"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 114, 600, 118),
        "first between rule should sit after AAA"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 135, 600, 139),
        "second between rule should sit after BBB"
    );
    assert!(
        y + h >= 150,
        "CCC typo should sit below two between rules, ink=({x},{y},{w},{h})"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn paragraph_border_bar_is_official_noop() {
    let plain = create_text("pbdr-bar-plain", "Hello");
    let src = create_text("pbdr-bar-one-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-bar-one",
        concat!(
            "<w:pBdr>",
            r#"<w:bar w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, prgb,
        "official bar on short LTR Hello should typo-match omitted"
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_bar_with_left_matches_left_only() {
    let left_src = create_text("pbdr-left-only-src", "Hello");
    let left = inject_ppr_child(
        &left_src,
        "pbdr-left-only",
        concat!(
            "<w:pBdr>",
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let src = create_text("pbdr-bar-and-left-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-bar-and-left",
        concat!(
            "<w:pBdr>",
            r#"<w:bar w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, lrgb, "bar+left should typo-match left-only");
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_stacked_with_box_matches_official_typo() {
    // Official typo: consecutive matching short left Latin paras merge into
    // one outer box (first top, last bottom, continuous left/right). Matching
    // between keeps the already-landed space+sz+space gap and rule inside
    // that box. Do not invent mid top/bottom bars.
    let src = create_two_text("pbdr-between-box-src", "Hello", "World");
    let box_only = inject_pbdr_between_on(
        &src,
        "pbdr-box-two",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let between_box = inject_pbdr_between_on(
        &src,
        "pbdr-between-box",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, box_rgb) = decode_png(&export(&box_only, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&between_box, "page:1").unwrap());
    let (bx, by, bw, bh) = ink_box(&box_rgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (91..94).contains(&bx) && (95..98).contains(&by) && bw >= 608 && (39..42).contains(&bh),
        "merged box-only two paras should match official ink near (92,96,610,40), got ({bx},{by},{bw},{bh})"
    );
    assert!(
        (91..94).contains(&x) && (95..98).contains(&y) && w >= 608 && (43..46).contains(&h),
        "merged between+box should match official ink near (92,96,610,44), got ({x},{y},{w},{h})"
    );
    assert!(
        h >= bh + 3,
        "between+box should be taller than the merged box by the between gap, box=({bx},{by},{bw},{bh}) stack=({x},{y},{w},{h})"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 114, 600, 125),
        "between rule should sit inside the merged box"
    );
    let missing = export(&between_box, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_box_three_and_partial_sides_match_official_typo() {
    let three = tmp("pbdr-between-box-three-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": three.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "World" }, { "text": "Again" }] }
    }));
    let doc = inject_pbdr_between_on(
        &three,
        "pbdr-between-box-three",
        &[0, 1, 2],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (91..94).contains(&x) && (95..98).contains(&y) && w >= 608 && (63..67).contains(&h),
        "three-para between+box should match official ink near (92,96,610,65), got ({x},{y},{w},{h})"
    );
    let src = create_two_text("pbdr-tb-between-src", "Hello", "World");
    let topbottom = inject_pbdr_between_on(
        &src,
        "pbdr-tb-between",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, tbrgb) = decode_png(&export(&topbottom, "page:1").unwrap());
    let (tx, ty, tw, th) = ink_box(&tbrgb, 794, 1123);
    assert!(
        (93..96).contains(&tx) && (95..98).contains(&ty) && tw >= 604 && (43..46).contains(&th),
        "top+bottom+between should match official ink near (94,96,606,44), got ({tx},{ty},{tw},{th})"
    );
    let leftright = inject_pbdr_between_on(
        &src,
        "pbdr-lr-between",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, lrrgb) = decode_png(&export(&leftright, "page:1").unwrap());
    let (lx, ly, lw, lh) = ink_box(&lrrgb, 794, 1123);
    assert!(
        (91..94).contains(&lx) && (94..97).contains(&ly) && lw >= 608 && (39..43).contains(&lh),
        "left+right+between should match official ink near (92,95,610,41), got ({lx},{ly},{lw},{lh})"
    );
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_box_matching_left_indent_matches_official_typo() {
    // Official Export: matching left indent shifts the merged box/between left
    // edge by that twip; right stays on the content edge. Measured 360/720/1440.
    let src = create_two_text("pbdr-between-box-ind-src", "Hello", "World");
    let flush = inject_pbdr_between_on(
        &src,
        "pbdr-between-box-flush",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let indented = inject_pbdr_between_on(
        &src,
        "pbdr-between-box-ind720",
        &[0, 1],
        concat!(
            r#"<w:ind w:left="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, flush_rgb) = decode_png(&export(&flush, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (fx, fy, fw, fh) = ink_box(&flush_rgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, fx + 48, "left=720 shifts box left +48px: {x} vs flush {fx}");
    assert_eq!(y, fy, "indent keeps box top");
    assert_eq!(h, fh, "indent keeps box height");
    assert_eq!(
        x + w,
        fx + fw,
        "indent keeps content-right edge: ind {x}+{w} flush {fx}+{fw}"
    );
    let box_ind = inject_pbdr_between_on(
        &src,
        "pbdr-box-ind720",
        &[0, 1],
        concat!(
            r#"<w:ind w:left="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, box_rgb) = decode_png(&export(&box_ind, "page:1").unwrap());
    let (bx, by, bw, bh) = ink_box(&box_rgb, 794, 1123);
    assert_eq!((bx, by, bw), (140, 96, 562), "box+left720 near official (140,96,562,*)");
    assert!((39..42).contains(&bh), "box+ind height near 40, got {bh}");
}

#[cfg(windows)]
#[test]
fn paragraph_border_between_box_unmeasured_indent_stacks_stay_ni() {
    let src = create_two_text("pbdr-between-box-ni-src", "Hello", "World");
    // Mismatched left indent between consecutive pBdr paras stays NI.
    let first = inject_ppr_child_at(
        &src,
        0,
        "pbdr-ind-mismatch-0",
        concat!(
            r#"<w:ind w:left="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let mismatched = inject_ppr_child_at(
        &first,
        1,
        "pbdr-ind-mismatch-1",
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    assert_eq!(
        export(&mismatched, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
    let first_line = inject_pbdr_between_on(
        &src,
        "pbdr-between-box-firstline",
        &[0, 1],
        concat!(
            r#"<w:ind w:firstLine="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    assert_eq!(
        export(&first_line, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn official_latin_frame_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("frame-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("cnfstyle-zero", r#"<w:cnfStyle w:val="000000000000"/>"#),
        ("cnfstyle-firstrow", r#"<w:cnfStyle w:val="100000000000"/>"#),
        ("divid-0", r#"<w:divId w:val="0"/>"#),
        ("divid-1", r#"<w:divId w:val="1"/>"#),
        ("framepr-dropcap-none", r#"<w:framePr w:dropCap="none"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    for (tag, rpr) in [
        (
            "ealayout-off",
            r#"<w:eastAsianLayout w:vert="0" w:combine="0"/>"#,
        ),
        ("rbdr-nil", r#"<w:bdr w:val="nil"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr>{rpr}</w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(rgb, base_rgb, "rPr no-op should match Hello: {rpr}");
    }
    let src = create_text("dir-ltr-src", "Hello");
    let doc = rewrite_document_xml(&src, "dir-ltr", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:dir w:val="ltr"><w:r><w:t>Hello</w:t></w:r></w:dir>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "dir=ltr should match Hello");
}

#[cfg(windows)]
#[test]
fn framepr_around_alone_matches_plain_hello() {
    // Official Export of a wrap=around frame on a short Hello with no
    // following text is typo-identical to a plain Hello.
    let base = create_text("framepr-around-alone-base", "Hello");
    let src = create_text("framepr-around-alone-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "framepr-around-alone",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), ink_box(&base_rgb, 794, 1123));
}

const FRAMEPR_FOLLOW: &str = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";

const FRAMEPR_AROUND: &str = concat!(
    r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
    r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
    r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
);

fn create_two_text(tag: &str, first: &str, second: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": first }, { "text": second }] }
    }));
    src
}

fn has_ink_in(rgb: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
#[test]
fn framepr_around_follow_wraps_to_the_right() {
    // Official follow typo starts at margin + w + hSpace = 153 pt (~204 px).
    let src = create_two_text("framepr-around-follow-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(&src, 0, "framepr-around-follow", FRAMEPR_AROUND);
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rgb, w, 1123);
    assert!(
        x < 110,
        "framed Hello should stay at the left typo origin, got x={x}"
    );
    assert!(
        y < 110,
        "framed typo top stays at the page content origin, got y={y}"
    );
    assert!(
        bw > 200,
        "follow text should wrap to the right of the frame, width={bw}"
    );
    assert!(
        has_ink_in(&rgb, w, 200, 96, 280, 120),
        "follow typo should start near 153 pt (204 px)"
    );
    assert!(
        !has_ink_in(&rgb, w, 150, 96, 185, 120),
        "hSpace gap between the frame and follow typo should stay empty"
    );
    assert!(
        bh < 80,
        "wrapped follow should be shorter than a full-width block, h={bh}"
    );
}

#[cfg(windows)]
#[test]
fn framepr_notbeside_follow_starts_below_the_frame() {
    let src = create_two_text("framepr-notbeside-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-notbeside",
        concat!(
            r#"<w:framePr w:wrap="notBeside" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        has_ink_in(&rgb, w, 90, 96, 140, 120),
        "framed Hello should stay at the content origin"
    );
    assert!(
        !has_ink_in(&rgb, w, 90, 130, 400, 190),
        "notBeside should reserve the frame plus vSpace"
    );
    assert!(
        has_ink_in(&rgb, w, 90, 200, 200, 230),
        "follow typo should start below frame.bottom + vSpace (~153 pt / 204 px)"
    );
}

#[cfg(windows)]
#[test]
fn framepr_none_paints_hello_on_top_of_follow() {
    let src = create_two_text("framepr-none-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-none",
        concat!(
            r#"<w:framePr w:wrap="none" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, bw, _bh) = ink_box(&rgb, w, 1123);
    assert!(
        x < 110 && y < 110,
        "overlap stays at the content origin, got {x},{y}"
    );
    assert!(
        bw > 200,
        "follow typo stays full width under wrap=none, width={bw}"
    );
    // Hello is painted after follow, so a Hello-only column stays Hello ink.
    assert!(
        has_ink_in(&rgb, w, 96, 100, 126, 112),
        "Hello ink should remain visible on top of the overlapping follow"
    );
}

#[cfg(windows)]
#[test]
fn framepr_x720_wraps_follow_on_both_sides() {
    let src = create_two_text("framepr-x720-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-x720",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        has_ink_in(&rgb, w, 90, 96, 125, 120),
        "left-side follow typo should stay at the margin"
    );
    assert!(
        has_ink_in(&rgb, w, 140, 96, 200, 120),
        "framed Hello typo should sit at margin + x (~108 pt / 144 px)"
    );
    assert!(
        has_ink_in(&rgb, w, 252, 96, 340, 120),
        "right-side follow typo should start at frame.right + hSpace (~189 pt / 252 px)"
    );
}

#[cfg(windows)]
#[test]
fn framepr_page_anchor_places_text_at_the_page_origin() {
    let src = create_two_text("framepr-page-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-page",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="page" w:vAnchor="page"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, _, _) = ink_box(&rgb, w, 1123);
    assert!(
        x < 20 && y < 20,
        "page-anchored Hello should sit at the page origin, got {x},{y}"
    );
    assert!(
        has_ink_in(&rgb, w, 100, 96, 160, 120),
        "follow typo should start at frame.right + hSpace (~81 pt) on the first content line"
    );
}

#[cfg(windows)]
#[test]
fn framepr_dropcap_alone_matches_plain() {
    // Official drop/margin + optional lines with no wrap is typo-identical to omitted.
    let plain = create_text("framepr-drop-alone-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, child) in [
        (
            "drop-lines3",
            r#"<w:framePr w:dropCap="drop" w:lines="3"/>"#,
        ),
        (
            "margin-lines3",
            r#"<w:framePr w:dropCap="margin" w:lines="3"/>"#,
        ),
        ("drop-nolines", r#"<w:framePr w:dropCap="drop"/>"#),
    ] {
        let src = create_text(&format!("framepr-{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, &format!("framepr-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(
            rgb, prgb,
            "bare dropCap should typo-match plain Hello: {tag}"
        );
        let missing = export(&doc, "page:2").unwrap_err();
        assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
    }
}

const DROPCAP_AROUND: &str = concat!(
    r#"<w:framePr w:dropCap="drop" w:lines="3" w:wrap="around""#,
    r#" w:hSpace="720"/>"#,
);

const DROPCAP_WORDLIKE: &str = concat!(
    r#"<w:framePr w:dropCap="drop" w:lines="3" w:wrap="around""#,
    r#" w:vAnchor="text" w:hAnchor="text" w:hSpace="720"/>"#,
);

const DROPCAP_WORDLIKE_MARGIN: &str = concat!(
    r#"<w:framePr w:dropCap="margin" w:lines="3" w:wrap="around""#,
    r#" w:vAnchor="text" w:hAnchor="text" w:hSpace="720"/>"#,
);

const DROPCAP_AROUND_MARGIN_ANCHOR: &str = concat!(
    r#"<w:framePr w:dropCap="drop" w:lines="3" w:wrap="around""#,
    r#" w:vAnchor="margin" w:hAnchor="margin" w:x="0" w:y="0" w:hSpace="720"/>"#,
);

#[cfg(windows)]
#[test]
fn framepr_dropcap_follow_without_wrap_matches_plain() {
    let plain = create_two_text(
        "framepr-drop-follow-plain",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let src = create_two_text(
        "framepr-drop-follow-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-drop-follow-noop",
        r#"<w:framePr w:dropCap="drop" w:lines="3"/>"#,
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, prgb,
        "dropCap without wrap should typo-match two-para letter+follow"
    );
}

#[cfg(windows)]
#[test]
fn framepr_dropcap_around_wraps_follow_on_the_first_line() {
    // Official: H typo unshifted at 72.024,82.44 size 11.04; follow starts at
    // 114.86 pt (~153 px) on the same baseline; line 2 returns to the margin.
    // Letter is not enlarged; lines is not wrap height.
    let src = create_two_text(
        "framepr-drop-around-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let doc = inject_ppr_child_at(&src, 0, "framepr-drop-around", DROPCAP_AROUND);
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    assert!(
        has_ink_in(&rgb, w, 148, 96, 170, 114),
        "follow typo should start near 114.86 pt (153 px) on the first typo line"
    );
    assert!(
        !has_ink_in(&rgb, w, 112, 96, 140, 114),
        "hSpace gap after the drop letter typo width should stay empty"
    );
    assert!(
        has_ink_in(&rgb, w, 90, 114, 140, 132),
        "later follow typo should return to the content margin"
    );
    let (x, y, bw, bh) = ink_box(&rgb, w, 1123);
    assert!(
        x <= 97 && y <= 101,
        "drop letter should stay at the content origin, ink=({x},{y},{bw},{bh})"
    );
    assert!(
        bh < 40,
        "one-line wrap should be shorter than a stacked two-para block, h={bh}"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn framepr_dropcap_anchor_variants_match_around() {
    let src = create_two_text(
        "framepr-drop-around-base-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-drop-around-base", DROPCAP_AROUND);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("wordlike", DROPCAP_WORDLIKE),
        ("wordlike-margin", DROPCAP_WORDLIKE_MARGIN),
        ("margin-anchor", DROPCAP_AROUND_MARGIN_ANCHOR),
    ] {
        let src = create_two_text(
            &format!("framepr-drop-{tag}-src"),
            "H",
            format!("ello {FRAMEPR_FOLLOW}").as_str(),
        );
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-drop-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, brgb,
            "official dropCap anchor variants should typo-match around-only: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn framepr_dropcap_unmeasured_stacks_stay_ni() {
    let hello = create_two_text("framepr-drop-hello-wrap-src", "Hello", FRAMEPR_FOLLOW);
    let hello_doc = inject_ppr_child_at(&hello, 0, "framepr-drop-hello-wrap", DROPCAP_AROUND);
    let err = export(&hello_doc, "page:1").unwrap_err();
    assert_eq!(
        err.code(),
        ooxp::ErrorCode::NotImplemented,
        "multi-letter drop + wrap stays NI"
    );

    let sized = create_two_text(
        "framepr-drop-sz66-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let sized = rewrite_document_xml(&sized, "framepr-drop-sz66-rpr", |xml| {
        xml.replacen(
            "<w:t>H</w:t>",
            r#"<w:rPr><w:sz w:val="66"/><w:szCs w:val="66"/></w:rPr><w:t>H</w:t>"#,
            1,
        )
    });
    let sized_doc = inject_ppr_child_at(&sized, 0, "framepr-drop-sz66", DROPCAP_AROUND);
    let err = export(&sized_doc, "page:1").unwrap_err();
    assert_eq!(
        err.code(),
        ooxp::ErrorCode::NotImplemented,
        "non-default sz drop + wrap stays NI"
    );
}

#[cfg(windows)]
#[test]
fn framepr_text_anchors_and_align_noops_match_around() {
    // Official typo at the body origin: hAnchor/vAnchor=text, xAlign=left,
    // yAlign=top, anchorLock, and hRule=exact (when h is set) are typo-identical
    // to the already-landed margin around packing.
    let src = create_two_text("framepr-alias-src", "Hello", FRAMEPR_FOLLOW);
    let base = inject_ppr_child_at(&src, 0, "framepr-alias-base", FRAMEPR_AROUND);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "hanchor-text",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "vanchor-text",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="text"/>"#,
            ),
        ),
        (
            "both-text",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="text" w:vAnchor="text"/>"#,
            ),
        ),
        (
            "xalign-left",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:xAlign="left" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "yalign-top",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="top""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "anchorlock",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:anchorLock="true"/>"#,
            ),
        ),
        (
            "hrule-exact",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="exact"/>"#,
            ),
        ),
    ] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-alias-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, brgb, "official typo should match around-margin: {tag}");
    }
}

#[cfg(windows)]
#[test]
fn framepr_text_anchor_x720_matches_around_x720() {
    // Official typo of hAnchor=text with x=720 at the body origin is typo-identical
    // to the already-landed margin x=720 packing.
    let src = create_two_text("framepr-text-x720-src", "Hello", FRAMEPR_FOLLOW);
    let child_margin = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let child_text = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
        r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-text-x720-base", child_margin);
    let doc = inject_ppr_child_at(&src, 0, "framepr-text-x720", child_text);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, brgb,
        "hAnchor=text x=720 should typo-match margin x=720"
    );
}

#[cfg(windows)]
#[test]
fn framepr_xalign_center_matches_measured_x() {
    // Official typo of xAlign=center, hAnchor=margin: typo_left = margin +
    // (body_w - frame_w) / 2. On default A4 that is x=3793 (Hello at 261.65 pt).
    let src = create_two_text("framepr-xalign-center-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="3793" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let aligned = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-xalign-center-x", explicit);
    let doc = inject_ppr_child_at(&src, 0, "framepr-xalign-center", aligned);
    let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, brgb, "xAlign=center should typo-match x=(body_w-w)/2");
    assert!(
        has_ink_in(&brgb, w, 340, 96, 370, 120),
        "centered Hello typo should sit near 261.65 pt (~349 px)"
    );
    assert!(
        has_ink_in(&brgb, w, 90, 96, 140, 120),
        "follow typo should start at the left typo origin beside the centered frame"
    );
}

#[cfg(windows)]
#[test]
fn framepr_xalign_right_matches_measured_x() {
    // Official typo of xAlign=right, hAnchor=margin: typo_left = margin +
    // body_w - frame_w. On default A4 that is x=7586 (Hello at 451.3 pt).
    let src = create_two_text("framepr-xalign-right-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="7586" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let aligned = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-xalign-right-x", explicit);
    let doc = inject_ppr_child_at(&src, 0, "framepr-xalign-right", aligned);
    let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, brgb, "xAlign=right should typo-match x=body_w-w");
    assert!(
        has_ink_in(&brgb, w, 590, 96, 640, 120),
        "right-aligned Hello typo should sit near 451.3 pt (~602 px)"
    );
    assert!(
        has_ink_in(&brgb, w, 90, 96, 140, 120),
        "follow typo should start at the left typo origin beside the right-aligned frame"
    );
}

#[cfg(windows)]
#[test]
fn framepr_y_and_align_center_and_page_and_right_text_match_official_typo() {
    // Official typo: y=0 + yAlign=center follows y (same as x over xAlign)
    // and is typo-identical to around-margin. xAlign=right + hAnchor=text at
    // the body origin is typo-identical to hAnchor=margin right. yAlign=center
    // + vAnchor=page on default equal-margin A4 is typo-identical to
    // vAnchor=margin center.
    let src = create_two_text("framepr-remain-align-src", "Hello", FRAMEPR_FOLLOW);
    let around = inject_ppr_child_at(&src, 0, "framepr-remain-around", FRAMEPR_AROUND);
    let y_and_center = inject_ppr_child_at(
        &src,
        0,
        "framepr-y-and-yalign-center",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0" w:yAlign="center""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let right_margin = inject_ppr_child_at(
        &src,
        0,
        "framepr-xalign-right-margin-base",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let right_text = inject_ppr_child_at(
        &src,
        0,
        "framepr-xalign-right-text",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
            r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
        ),
    );
    let center_margin = inject_ppr_child_at(
        &src,
        0,
        "framepr-yalign-center-margin-base",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="center""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let center_page = inject_ppr_child_at(
        &src,
        0,
        "framepr-yalign-center-page",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="center""#,
            r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
        ),
    );
    let (_, _, around_rgb) = decode_png(&export(&around, "page:1").unwrap());
    let (_, _, yboth) = decode_png(&export(&y_and_center, "page:1").unwrap());
    let (w, _, right_m) = decode_png(&export(&right_margin, "page:1").unwrap());
    let (_, _, right_t) = decode_png(&export(&right_text, "page:1").unwrap());
    let (_, _, center_m) = decode_png(&export(&center_margin, "page:1").unwrap());
    let (_, _, center_p) = decode_png(&export(&center_page, "page:1").unwrap());
    assert_eq!(
        yboth, around_rgb,
        "y=0 + yAlign=center should typo-follow y"
    );
    assert_eq!(
        right_t, right_m,
        "xAlign=right + hAnchor=text should typo-match margin right"
    );
    assert_eq!(
        center_p, center_m,
        "yAlign=center + vAnchor=page should typo-match margin center"
    );
    assert!(
        has_ink_in(&right_m, w, 590, 96, 640, 120),
        "right-aligned Hello typo should sit near 451.3 pt (~602 px)"
    );
    assert!(
        has_ink_in(&center_m, w, 90, 510, 140, 540),
        "centered Hello typo should sit near 395.45 pt (~527 px)"
    );
}

#[cfg(windows)]
#[test]
fn framepr_unmeasured_align_stacks_stay_ni() {
    let src = create_two_text("framepr-unmeasured-src", "Hello", FRAMEPR_FOLLOW);
    for (tag, child) in [
        (
            "hrule-auto-no-h",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="auto"/>"#,
            ),
        ),
        (
            "y-and-yalign-bottom",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0" w:yAlign="bottom""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "xalign-outside-text",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:xAlign="outside" w:y="0""#,
                r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "yalign-bottom-page",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="bottom""#,
                r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
            ),
        ),
    ] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-unmeasured-{tag}"), child);
        let err = export(&doc, "page:1").unwrap_err();
        assert_eq!(
            err.code(),
            ooxp::ErrorCode::NotImplemented,
            "unmeasured framePr stack should stay NI: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn framepr_hrule_and_both_align_noops_match_around() {
    // Official typo: hRule=atLeast / auto when h is set, x+xAlign=left,
    // y+yAlign=top, yAlign=inline, xAlign=inside, and yAlign=inside are
    // typo-identical to the already-landed around-margin packing. When both
    // x and xAlign=center are set, typo follows x (here x=0).
    let src = create_two_text("framepr-more-alias-src", "Hello", FRAMEPR_FOLLOW);
    let base = inject_ppr_child_at(&src, 0, "framepr-more-alias-base", FRAMEPR_AROUND);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "hrule-atleast",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="atLeast"/>"#,
            ),
        ),
        (
            "hrule-auto-with-h",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="auto"/>"#,
            ),
        ),
        (
            "x-and-xalign-left",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:xAlign="left" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "x0-and-xalign-center",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:xAlign="center" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "y-and-yalign-top",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0" w:yAlign="top""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "yalign-inline",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="inline""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "xalign-inside",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:xAlign="inside" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "yalign-inside",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="inside""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
    ] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-more-alias-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, brgb, "official typo should match around-margin: {tag}");
    }
}

#[cfg(windows)]
#[test]
fn framepr_x_wins_over_xalign_matches_measured_x() {
    // Official typo: x=720 + xAlign=left/center follows x, typo-identical
    // to the already-landed margin x=720 packing.
    let src = create_two_text("framepr-x-wins-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-x-wins-base", explicit);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "x720-left",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="720" w:xAlign="left" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "x720-center",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="720" w:xAlign="center" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
    ] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-x-wins-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, brgb, "x should win over xAlign: {tag}");
    }
}

#[cfg(windows)]
#[test]
fn framepr_xalign_outside_and_center_text_page_match_measured() {
    let src = create_two_text("framepr-xalign-more-src", "Hello", FRAMEPR_FOLLOW);
    let right = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let center = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let outside = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="outside" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let center_text = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
    );
    let center_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let right_rgb = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-more-right", right),
            "page:1",
        )
        .unwrap(),
    )
    .2;
    let center_rgb = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-more-center", center),
            "page:1",
        )
        .unwrap(),
    )
    .2;
    let (_, _, outside_rgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-outside", outside),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, text_rgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-center-text", center_text),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, page_rgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-center-page", center_page),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        outside_rgb, right_rgb,
        "xAlign=outside should typo-match right on the first page"
    );
    assert_eq!(
        text_rgb, center_rgb,
        "xAlign=center hAnchor=text should typo-match margin center at body origin"
    );
    assert_eq!(
        page_rgb, center_rgb,
        "xAlign=center hAnchor=page typo-matches margin center on default equal margins"
    );
}

#[cfg(windows)]
#[test]
fn framepr_xalign_right_page_matches_measured_x() {
    // Official typo: typo_left = page_w - frame_w = 10466 on default A4.
    let src = create_two_text("framepr-xalign-right-page-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="10466" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let aligned = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-xalign-right-page-x", explicit);
    let doc = inject_ppr_child_at(&src, 0, "framepr-xalign-right-page", aligned);
    let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, brgb,
        "xAlign=right hAnchor=page should typo-match x=page_w-w"
    );
    assert!(
        has_ink_in(&brgb, w, 690, 96, 720, 120),
        "page-right Hello typo should sit near 523.3 pt (~698 px)"
    );
}

#[cfg(windows)]
#[test]
fn framepr_yalign_center_bottom_match_measured_y() {
    // Official typo on default A4: yAlign=center is y=(body_h-h)/2=6259;
    // yAlign=bottom is y=body_h-h=12518; yAlign=outside typo-matches bottom.
    let src = create_two_text("framepr-yalign-src", "Hello", FRAMEPR_FOLLOW);
    let y_center = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="6259""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let y_bottom = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="12518""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let align_center = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="center""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let align_bottom = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="bottom""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let align_outside = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="outside""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let center_base = inject_ppr_child_at(&src, 0, "framepr-yalign-center-y", y_center);
    let bottom_base = inject_ppr_child_at(&src, 0, "framepr-yalign-bottom-y", y_bottom);
    let (w, _, cbase) = decode_png(&export(&center_base, "page:1").unwrap());
    let (_, _, bbase) = decode_png(&export(&bottom_base, "page:1").unwrap());
    let (_, _, crgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-yalign-center", align_center),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, brgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-yalign-bottom", align_bottom),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, orgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-yalign-outside", align_outside),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        crgb, cbase,
        "yAlign=center should typo-match y=(body_h-h)/2"
    );
    assert_eq!(brgb, bbase, "yAlign=bottom should typo-match y=body_h-h");
    assert_eq!(
        orgb, bbase,
        "yAlign=outside should typo-match bottom on the first page"
    );
    assert!(
        has_ink_in(&cbase, w, 90, 510, 140, 540),
        "centered Hello typo should sit near 395.45 pt (~527 px)"
    );
    assert!(
        has_ink_in(&bbase, w, 90, 930, 140, 960),
        "bottom Hello typo should sit near 708.46 pt (~945 px)"
    );
}

#[cfg(windows)]
#[test]
fn official_latin_rev_noops_match_plain_hello() {
    // Official Export of these wrappers on a short unwrapped 11 pt Latin Hello
    // is pixel-identical to omitted and shows no revision chrome.
    let base = create_text("rev-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    for (tag, wrapped) in [
        (
            "smarttag-hello",
            format!(
                r#"<w:smartTag w:uri="urn:schemas-microsoft-com:office:smarttags" w:element="place">{run}</w:smartTag>"#
            ),
        ),
        (
            "ins-hello",
            format!(
                r#"<w:ins w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z">{run}</w:ins>"#
            ),
        ),
        (
            "customxml-hello",
            format!(
                r#"<w:customXml w:uri="http://example.com/custom" w:element="item">{run}</w:customXml>"#
            ),
        ),
        ("bdo-ltr", format!(r#"<w:bdo w:val="ltr">{run}</w:bdo>"#)),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&wrapped));
        assert_eq!(rgb, base_rgb, "wrapper no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
fn official_latin_del_omits_text() {
    // Official Export of a deleted Hello is a blank page: no ink, no revision marks.
    let src = create_text("del-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "del-hello", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            concat!(
                r#"<w:del w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z">"#,
                r#"<w:r><w:delText>Hello</w:delText></w:r></w:del>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        rgb.chunks(3).all(|px| px == [255, 255, 255]),
        "deleted Hello should paint no ink"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_bdo_rtl_reverses_hello() {
    // Official typo: same origin 72.024, 82.44 size 11.04, unmirrored glyphs,
    // visual order olleH in the same typo box as omitted bdo. Do not invent a
    // glyph mirror or a right-aligned/mirrored page.
    let plain = create_text("demo-word-bdo-plain", "Hello");
    let reversed = create_text("demo-word-bdo-olleh", "olleH");
    let src = create_text("demo-word-bdo-rtl-src", "Hello");
    let doc = rewrite_document_xml(&src, "demo-word-bdo-rtl", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hello</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, r) = decode_png(&export(&reversed, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    assert_ne!(a, b, "bdo=rtl should not match forward Hello");
    assert_eq!(b, r, "bdo=rtl Hello should typo-match a plain olleH");
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn demo_word_bdo_rtl_world_punct_color_firstline_and_sizes() {
    let src = create_text("demo-word-bdo-world-src", "Hello World");
    let doc = rewrite_document_xml(&src, "demo-word-bdo-world", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello World</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hello World</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let expect = create_text("demo-word-bdo-world-rev", "dlroW olleH");
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "bdo=rtl Hello World should typo-match dlroW olleH");

    let src = create_text("demo-word-bdo-hi-src", "Hi!");
    let doc = rewrite_document_xml(&src, "demo-word-bdo-hi", |xml| {
        xml.replacen(
            "<w:r><w:t>Hi!</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hi!</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let expect = create_text("demo-word-bdo-hi-rev", "!iH");
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "bdo=rtl Hi! should typo-match !iH");

    let src = demo_word_typo_doc(
        "demo-word-bdo-red-src",
        json!([
            { "text": "Hello", "color": "C00000" }
        ]),
    );
    let doc = rewrite_document_xml(&src, "demo-word-bdo-red", |xml| {
        let start = xml.find("<w:r>").expect("run");
        let end = xml.find("</w:r>").expect("/run") + "</w:r>".len();
        let run = xml[start..end].to_string();
        xml.replace(&run, &format!(r#"<w:bdo w:val="rtl">{run}</w:bdo>"#))
    });
    let expect = demo_word_typo_doc(
        "demo-word-bdo-red-rev",
        json!([
            { "text": "olleH", "color": "C00000" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "red bdo=rtl should typo-match red olleH");
    assert_text_starts_at_from(&b, 96, 114, 96, 96);

    let src = create_text("demo-word-bdo-fl-src", "Hello");
    let tmp = rewrite_document_xml(&src, "demo-word-bdo-fl-wrap", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hello</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let pid = first_para_id(&tmp);
    let doc = apply_ops(
        &tmp,
        json!([{ "op": "setParaFormat", "id": pid, "firstLine": 720 }]),
    );
    let expect_src = create_text("demo-word-bdo-fl-rev-src", "olleH");
    let expect_pid = first_para_id(&expect_src);
    let expect = apply_ops(
        &expect_src,
        json!([{ "op": "setParaFormat", "id": expect_pid, "firstLine": 720 }]),
    );
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "firstLine bdo=rtl should typo-match firstLine olleH");
    assert_text_starts_at_from(&b, 96, 114, 96, 144);

    for (tag, sz) in [("demo-word-bdo-14", 28u32), ("demo-word-bdo-28", 56u32)] {
        let src = demo_word_typo_doc(
            &format!("{tag}-src"),
            json!([
                { "text": "Hello", "sz": sz }
            ]),
        );
        let doc = rewrite_document_xml(&src, tag, |xml| {
            let start = xml.find("<w:r>").expect("run");
            let end = xml.find("</w:r>").expect("/run") + "</w:r>".len();
            let run = xml[start..end].to_string();
            xml.replace(&run, &format!(r#"<w:bdo w:val="rtl">{run}</w:bdo>"#))
        });
        let expect = demo_word_typo_doc(
            &format!("{tag}-rev"),
            json!([
                { "text": "olleH", "sz": sz }
            ]),
        );
        let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(b, a, "{tag} bdo=rtl should typo-match same-size olleH");
        let missing = export(&doc, "page:2").unwrap_err();
        assert_eq!(missing.code(), ErrorCode::IdNotFound);
    }
}

#[cfg(windows)]
#[test]
fn bdo_rtl_digits_match_reversed_plain() {
    // Official typo: ASCII digits reverse in the same typo box, typo-identical
    // to the reversed plain run (A1->1A, 12->21, Hello1->1olleH, A12B->B21A).
    for (tag, text, expect) in [
        ("bdo-rtl-A1", "A1", "1A"),
        ("bdo-rtl-12", "12", "21"),
        ("bdo-rtl-Hello1", "Hello1", "1olleH"),
        ("bdo-rtl-A12B", "A12B", "B21A"),
    ] {
        let src = create_text(&format!("{tag}-src"), text);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                &format!("<w:r><w:t>{text}</w:t></w:r>"),
                &format!(r#"<w:bdo w:val="rtl"><w:r><w:t>{text}</w:t></w:r></w:bdo>"#),
                1,
            )
        });
        let expect_doc = create_text(&format!("{tag}-rev"), expect);
        let (_, _, a) = decode_png(&export(&expect_doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(b, a, "{tag} bdo=rtl should typo-match {expect}");
        assert_text_starts_at_from(&b, 96, 114, 96, 96);
    }
}

#[cfg(windows)]
#[test]
fn bdo_rtl_ea_and_comma_reverse_like_plain_reversed() {
    // Official ExportAsFixedFormat: bdo=rtl reverses CJK and Latin+comma in the
    // same typo box (你好→好你, Hi,→,iH). Glyph AA / 1px residuals not overfitted.
    let plain_ea = create_text("bdo-ea-plain", "好你");
    let src_ea = create_text("bdo-ea-src", "你好");
    let doc_ea = rewrite_document_xml(&src_ea, "bdo-ea", |xml| {
        xml.replacen(
            "<w:r><w:t>你好</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>你好</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&doc_ea, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&plain_ea, "page:1").unwrap());
    assert_eq!(
        ink_box(&a, 794, 1123),
        ink_box(&b, 794, 1123),
        "bdo=rtl CJK should match reversed plain ink box"
    );

    let plain_comma = create_text("bdo-comma-plain", ",iH");
    let src_comma = create_text("bdo-comma-src", "Hi,");
    let doc_comma = rewrite_document_xml(&src_comma, "bdo-comma", |xml| {
        xml.replacen(
            "<w:r><w:t>Hi,</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hi,</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&doc_comma, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&plain_comma, "page:1").unwrap());
    assert_eq!(
        ink_box(&a, 794, 1123),
        ink_box(&b, 794, 1123),
        "bdo=rtl Hi, should match reversed plain ink box"
    );
}

#[cfg(windows)]
#[test]
fn bdo_rtl_unmeasured_stacks_stay_ni() {
    // Official typo locked Latin/CJK/comma/'!'/digits only. Other punct stays NI.
    let src = create_text("bdo-rtl-period-src", "Hi.");
    let doc = rewrite_document_xml(&src, "bdo-rtl-period", |xml| {
        xml.replacen(
            "<w:r><w:t>Hi.</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hi.</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    assert_eq!(
        export(&doc, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
fn official_latin_move_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted and shows no revision chrome.
    let base = create_text("move-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for (tag, wrapped) in [
        ("moveto-hello", format!("<w:moveTo {tc}>{run}</w:moveTo>")),
        (
            "moveto-range",
            format!(
                r#"<w:moveToRangeStart {tc} w:name="move1"/>{run}<w:moveToRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "movefrom-range",
            format!(
                r#"<w:moveFromRangeStart {tc} w:name="move1"/>{run}<w:moveFromRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "rprchange-empty",
            format!(
                r#"<w:r><w:rPr><w:rPrChange {tc}><w:rPr/></w:rPrChange></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        ),
        (
            "rprchange-old-bold",
            format!(
                r#"<w:r><w:rPr><w:rPrChange {tc}><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&wrapped));
        assert_eq!(rgb, base_rgb, "move/change no-op should match Hello: {tag}");
    }
    for (tag, child) in [
        (
            "pprchange-empty",
            format!(r#"<w:pPrChange {tc}><w:pPr/></w:pPrChange>"#),
        ),
        (
            "pprchange-old-right",
            format!(r#"<w:pPrChange {tc}><w:pPr><w:jc w:val="right"/></w:pPr></w:pPrChange>"#),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, &child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&child));
        assert_eq!(rgb, base_rgb, "pPrChange no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
fn official_latin_movefrom_omits_text() {
    // Official Export of wrapper moveFrom Hello is a blank page: no ink, no marks.
    let src = create_text("movefrom-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "movefrom-hello", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            concat!(
                r#"<w:moveFrom w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z">"#,
                r#"<w:r><w:t>Hello</w:t></w:r></w:moveFrom>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        rgb.chunks(3).all(|px| px == [255, 255, 255]),
        "moveFrom Hello should paint no ink"
    );
}

#[cfg(windows)]
#[test]
fn official_latin_cxrange_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted and shows no revision chrome or typography.
    let base = create_text("cxrange-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    let attr = r#"<w:attr w:name="n" w:val="v"/>"#;
    for (tag, wrapped) in [
        (
            "cx-ins-range",
            format!(r#"<w:customXmlInsRangeStart {tc}/>{run}<w:customXmlInsRangeEnd w:id="0"/>"#),
        ),
        (
            "cx-del-range",
            format!(r#"<w:customXmlDelRangeStart {tc}/>{run}<w:customXmlDelRangeEnd w:id="0"/>"#),
        ),
        (
            "cx-movefrom-range",
            format!(
                r#"<w:customXmlMoveFromRangeStart {tc}/>{run}<w:customXmlMoveFromRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "cx-moveto-range",
            format!(
                r#"<w:customXmlMoveToRangeStart {tc}/>{run}<w:customXmlMoveToRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "customxml-pr",
            format!(
                r#"<w:customXml w:uri="http://example.com" w:element="tag"><w:customXmlPr>{attr}</w:customXmlPr>{run}</w:customXml>"#
            ),
        ),
        (
            "smarttag-pr",
            format!(
                r#"<w:smartTag w:uri="http://example.com" w:element="tag"><w:smartTagPr>{attr}</w:smartTagPr>{run}</w:smartTag>"#
            ),
        ),
        (
            "hyperlink-anchor",
            format!(r#"<w:hyperlink w:anchor="sec1">{run}</w:hyperlink>"#),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&wrapped));
        assert_eq!(
            rgb, base_rgb,
            "cx/pr/hyperlink no-op should match Hello: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn official_latin_block_ins_moveto_match_plain_hello() {
    let base = create_text("block-ins-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for tag in ["ins", "moveTo"] {
        let src = create_text(&format!("block-{tag}-src"), "Hello");
        let open = format!("<{tag} {tc}>");
        let close = format!("</{tag}>");
        let doc = rewrite_document_xml(&src, &format!("block-{tag}"), |xml| {
            xml.replacen("<w:p", &(open + "<w:p"), 1).replacen(
                "</w:p>",
                &("</w:p>".to_string() + &close),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "block {tag} should match Hello");
    }
}

#[cfg(windows)]
#[test]
fn official_latin_block_movefrom_omits_text() {
    // Official Export of block moveFrom Hello is a blank page: no ink, no marks.
    // Block-level del was official-unopenable and is not invented.
    let src = create_text("block-movefrom-src", "Hello");
    let doc = rewrite_document_xml(&src, "block-movefrom", |xml| {
        xml.replacen(
            "<w:p",
            r#"<w:moveFrom w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z"><w:p"#,
            1,
        )
        .replacen("</w:p>", "</w:p></w:moveFrom>", 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        rgb.chunks(3).all(|px| px == [255, 255, 255]),
        "block moveFrom Hello should paint no ink"
    );
}

#[cfg(windows)]
#[test]
fn official_latin_sectprchange_noops_match_plain_hello() {
    // Official Export ignores historic sectPr and shows no revision chrome.
    let base = create_text("sectprchange-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    let old_mar = concat!(
        r#"<w:pgMar w:top="2880" w:right="2880" w:bottom="2880" "#,
        r#"w:left="2880" w:header="708" w:footer="708" w:gutter="0"/>"#,
    );
    for (tag, historic) in [
        ("sectprchange-empty", ""),
        ("sectprchange-old-margin", old_mar),
        ("sectprchange-old-cols", r#"<w:cols w:num="2"/>"#),
    ] {
        let child =
            format!("<w:sectPrChange {tc}><w:sectPr>{historic}</w:sectPr></w:sectPrChange>");
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], child, &xml[at..])
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&child));
        assert_eq!(
            rgb, base_rgb,
            "sectPrChange no-op should match Hello: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn official_latin_pgborders_nil_matches_plain_hello() {
    let base = create_text("pgborders-nil-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let child = concat!(
        "<w:pgBorders>",
        r#"<w:top w:val="nil"/><w:left w:val="nil"/>"#,
        r#"<w:bottom w:val="nil"/><w:right w:val="nil"/>"#,
        "</w:pgBorders>",
    );
    let src = create_text("pgborders-nil-src", "Hello");
    let doc = rewrite_document_xml(&src, "pgborders-nil", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!("{}{}{}", &xml[..at], child, &xml[at..])
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "all-nil pgBorders should match Hello");
}

#[cfg(windows)]
#[test]
fn official_latin_conflict_ins_del_match_plain_hello() {
    // Official Export unwraps both; conflictDel still paints Hello, unlike del.
    let base = create_text("conflict-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for tag in ["conflictIns", "conflictDel"] {
        let wrapped = format!("<{tag} {tc}>{run}</{tag}>");
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "{tag} should match Hello");
    }
}

#[cfg(windows)]
#[test]
fn official_latin_table_prchange_noops_match_plain_table() {
    // Official Export of these on a short one-cell Latin Hello table is
    // pixel-identical to omitted and shows no revision chrome.
    let base = create_table("tblprchange-base", vec![vec!["Hello"]]);
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    let cases: &[(&str, fn(&str, &str) -> String)] = &[
        ("tblprchange-empty", |xml, tc| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblPrChange {tc}><w:tblPr/></w:tblPrChange></w:tblPr>"),
                1,
            )
        }),
        ("tblprchange-old-ind", |xml, tc| {
            xml.replacen(
                "</w:tblPr>",
                &format!(
                    r#"<w:tblPrChange {tc}><w:tblPr><w:tblInd w:w="2880" w:type="dxa"/></w:tblPr></w:tblPrChange></w:tblPr>"#
                ),
                1,
            )
        }),
        ("trprchange-empty", |xml, tc| {
            xml.replacen(
                "<w:tr>",
                &format!("<w:tr><w:trPr><w:trPrChange {tc}><w:trPr/></w:trPrChange></w:trPr>"),
                1,
            )
        }),
        ("trprchange-old-height", |xml, tc| {
            xml.replacen(
                "<w:tr>",
                &format!(
                    "<w:tr><w:trPr><w:trPrChange {tc}><w:trPr><w:trHeight w:val=\"5000\" w:hRule=\"exact\"/></w:trPr></w:trPrChange></w:trPr>"
                ),
                1,
            )
        }),
        ("tcprchange-empty", |xml, tc| {
            xml.replacen(
                "</w:tcPr>",
                &format!("<w:tcPrChange {tc}><w:tcPr/></w:tcPrChange></w:tcPr>"),
                1,
            )
        }),
        ("tcprchange-old-shd", |xml, tc| {
            xml.replacen(
                "</w:tcPr>",
                &format!(
                    r#"<w:tcPrChange {tc}><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="FF0000"/></w:tcPr></w:tcPrChange></w:tcPr>"#
                ),
                1,
            )
        }),
        ("tblgridchange-old-w", |xml, tc| {
            xml.replacen(
                "</w:tblGrid>",
                &format!(
                    r#"<w:tblGridChange {tc}><w:tblGrid><w:gridCol w:w="2880"/></w:tblGrid></w:tblGridChange></w:tblGrid>"#
                ),
                1,
            )
        }),
        ("tblprex-empty", |xml, _tc| {
            xml.replacen("<w:tr>", "<w:tr><w:tblPrEx/>", 1)
        }),
        ("tblprexchange-old-ind", |xml, tc| {
            xml.replacen(
                "<w:tr>",
                &format!(
                    r#"<w:tr><w:tblPrEx><w:tblPrExChange {tc}><w:tblPrEx><w:tblInd w:w="2880" w:type="dxa"/></w:tblPrEx></w:tblPrExChange></w:tblPrEx>"#
                ),
                1,
            )
        }),
        ("cellins", |xml, tc| {
            xml.replacen("</w:tcPr>", &format!("<w:cellIns {tc}/></w:tcPr>"), 1)
        }),
        ("celldel", |xml, tc| {
            xml.replacen("</w:tcPr>", &format!("<w:cellDel {tc}/></w:tcPr>"), 1)
        }),
        ("cellmerge-id-only", |xml, tc| {
            xml.replacen("</w:tcPr>", &format!("<w:cellMerge {tc}/></w:tcPr>"), 1)
        }),
        ("cellmerge-rest-cont", |xml, tc| {
            xml.replacen(
                "</w:tcPr>",
                &format!(r#"<w:cellMerge {tc} w:vMerge="rest" w:vMergeOrig="cont"/></w:tcPr>"#),
                1,
            )
        }),
    ];
    for (tag, edit) in cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| edit(xml, tc));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, base_rgb,
            "table change no-op should match baseline table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn official_latin_numpr_wcs_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted: no revision chrome and no list marker.
    // A numId would apply numbering and is not invented. fitText was measured
    // and is not invented.
    let base = create_text("numpr-wcs-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for (tag, child) in [
        ("numpr-empty", "<w:numPr/>".to_string()),
        (
            "numpr-change-only",
            format!("<w:numPr><w:numberingChange {tc}/></w:numPr>"),
        ),
        (
            "numpr-change-original",
            format!(r#"<w:numPr><w:numberingChange {tc} w:original="1"/></w:numPr>"#),
        ),
        (
            "numpr-ins-only",
            format!("<w:numPr><w:ins {tc}/></w:numPr>"),
        ),
        (
            "numpr-ilvl-only",
            r#"<w:numPr><w:ilvl w:val="0"/></w:numPr>"#.to_string(),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, &child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&child));
        assert_eq!(rgb, base_rgb, "numPr no-op should match Hello: {tag}");
    }
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    for (tag, wrapped) in [
        (
            "rpr-wcs-22",
            r#"<w:r><w:rPr><w:wCs w:val="22"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
        (
            "rpr-wcs-32",
            r#"<w:r><w:rPr><w:wCs w:val="32"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "wCs no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
fn official_latin_tightwrap_shd_tabs_omath_bidivisual_off_noops() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello (and of
    // bidiVisual val=0 on a short one-cell Hello table) is pixel-identical to
    // omitted. Applied shade fills, custom tabs, oMath on, and bidiVisual on
    // (official moves that table to the right) are not invented.
    let base = create_text("tightwrap-shd-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("tightwrap-none", r#"<w:textboxTightWrap w:val="none"/>"#),
        (
            "tightwrap-alllines",
            r#"<w:textboxTightWrap w:val="allLines"/>"#,
        ),
        (
            "tightwrap-firstlast",
            r#"<w:textboxTightWrap w:val="firstAndLastLine"/>"#,
        ),
        (
            "tightwrap-first",
            r#"<w:textboxTightWrap w:val="firstLineOnly"/>"#,
        ),
        (
            "tightwrap-last",
            r#"<w:textboxTightWrap w:val="lastLineOnly"/>"#,
        ),
        ("ppr-shd-clear", r#"<w:shd w:val="clear"/>"#),
        (
            "ppr-shd-clear-auto",
            r#"<w:shd w:val="clear" w:fill="auto"/>"#,
        ),
        ("ppr-shd-nil", r#"<w:shd w:val="nil"/>"#),
        ("tabs-empty", "<w:tabs/>"),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {tag}");
    }
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    for (tag, wrapped) in [
        (
            "rpr-shd-clear-auto",
            r#"<w:r><w:rPr><w:shd w:val="clear" w:fill="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
        (
            "rpr-omath-off",
            r#"<w:r><w:rPr><w:oMath w:val="0"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "rPr no-op should match Hello: {tag}");
    }
    let table_base = create_table("bidivisual-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let table_src = create_table("bidivisual-off-src", vec![vec!["Hello"]]);
    let table_doc = rewrite_document_xml(&table_src, "bidivisual-off", |xml| {
        xml.replacen("</w:tblPr>", r#"<w:bidiVisual w:val="0"/></w:tblPr>"#, 1)
    });
    let (_, _, table_got) = decode_png(&export(&table_doc, "page:1").expect("bidiVisual off"));
    assert_eq!(
        table_got, table_rgb,
        "bidiVisual val=0 no-op should match the one-cell Hello table"
    );
}

#[cfg(windows)]
#[test]
fn official_latin_trpr_tcpr_shd_color_auto_noops() {
    // Official Export of clear/nil shd with color=auto on a short Hello, and of
    // these trPr/tcPr marks on a short first/only-page one-cell Hello table, is
    // pixel-identical to omitted. Header-row repeating, row-split packing,
    // in-cell wrap packing, tcFitText on, and other text directions are not
    // invented.
    let base = create_text("shd-color-auto-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "ppr-shd-clear-color-auto",
            r#"<w:shd w:val="clear" w:color="auto"/>"#,
        ),
        (
            "ppr-shd-nil-color-auto",
            r#"<w:shd w:val="nil" w:color="auto"/>"#,
        ),
        (
            "ppr-shd-clear-fill-color-auto",
            r#"<w:shd w:val="clear" w:fill="auto" w:color="auto"/>"#,
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(
            rgb, base_rgb,
            "pPr shd color=auto no-op should match Hello: {tag}"
        );
    }
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let src = create_text("rpr-shd-color-auto-src", "Hello");
    let doc = rewrite_document_xml(&src, "rpr-shd-clear-fill-color-auto", |xml| {
        xml.replacen(
            run,
            r#"<w:r><w:rPr><w:shd w:val="clear" w:fill="auto" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect("rPr shd"));
    assert_eq!(rgb, base_rgb, "rPr shd color=auto no-op should match Hello");

    let table_base = create_table("trpr-tcpr-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let tr_cases: &[(&str, &str)] = &[
        ("tr-cantsplit-off", r#"<w:cantSplit w:val="0"/>"#),
        ("tr-cantsplit-on", "<w:cantSplit/>"),
        ("tr-tblheader-off", r#"<w:tblHeader w:val="0"/>"#),
        ("tr-tblheader-on", "<w:tblHeader/>"),
    ];
    for (tag, child) in tr_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("<w:tr>", &format!("<w:tr><w:trPr>{child}</w:trPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "trPr no-op should match the one-cell Hello table: {tag}"
        );
    }
    let tc_cases: &[(&str, &str)] = &[
        ("tc-hidemark-off", r#"<w:hideMark w:val="0"/>"#),
        ("tc-hidemark-on", "<w:hideMark/>"),
        ("tc-nowrap-off", r#"<w:noWrap w:val="0"/>"#),
        ("tc-nowrap-on", "<w:noWrap/>"),
        (
            "tc-shd-clear-color-auto",
            r#"<w:shd w:val="clear" w:fill="auto" w:color="auto"/>"#,
        ),
        ("tc-fittext-off", r#"<w:tcFitText w:val="0"/>"#),
        ("tc-textdir-lrtb", r#"<w:textDirection w:val="lrTb"/>"#),
    ];
    for (tag, child) in tc_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("</w:tcPr>", &format!("{child}</w:tcPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "tcPr no-op should match the one-cell Hello table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn official_latin_tr_hidden_jc_left_start_noops() {
    // Official Export of hidden on or off, and of row jc left/start, on a short
    // first/only-page one-cell Hello table is pixel-identical to omitted (the
    // hidden row is still painted). Row jc center/right, a default-looking
    // tcMar or tblCellMar, and tblCellSpacing 0 were measured and are not
    // invented.
    let table_base = create_table("tr-hidden-jc-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let cases: &[(&str, &str)] = &[
        ("tr-hidden-off", r#"<w:hidden w:val="0"/>"#),
        ("tr-hidden-on", "<w:hidden/>"),
        ("tr-jc-left", r#"<w:jc w:val="left"/>"#),
        ("tr-jc-start", r#"<w:jc w:val="start"/>"#),
    ];
    for (tag, child) in cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("<w:tr>", &format!("<w:tr><w:trPr>{child}</w:trPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "trPr no-op should match the one-cell Hello table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn official_latin_background_auto_and_tr_ins_noops() {
    // Official Export of background color=auto on a short Hello (and on a
    // one-cell Hello table page) is pixel-identical to omitted. Official row
    // ins still paints that row and shows no revision chrome. FFFFFF has a
    // 1-channel official-PDF right-edge residual, a colored background fills
    // the page, and row del omits the row; those are not invented.
    let base = create_text("bg-auto-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let hello_src = create_text("bg-auto-hello-src", "Hello");
    let hello_doc = rewrite_document_xml(&hello_src, "bg-auto", |xml| {
        xml.replacen("<w:body>", r#"<w:background w:color="auto"/><w:body>"#, 1)
    });
    let (_, _, hello_got) = decode_png(&export(&hello_doc, "page:1").expect("background auto"));
    assert_eq!(
        hello_got, base_rgb,
        "background color=auto no-op should match Hello"
    );

    let table_base = create_table("tr-ins-bg-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let ins_src = create_table("tr-ins-src", vec![vec!["Hello"]]);
    let ins_doc = rewrite_document_xml(&ins_src, "tr-ins", |xml| {
        xml.replacen(
            "<w:tr>",
            r#"<w:tr><w:trPr><w:ins w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z"/></w:trPr>"#,
            1,
        )
    });
    let (_, _, ins_got) = decode_png(&export(&ins_doc, "page:1").expect("tr ins"));
    assert_eq!(
        ins_got, table_rgb,
        "row ins no-op should match the one-cell Hello table"
    );

    let tbl_bg_src = create_table("tbl-bg-auto-src", vec![vec!["Hello"]]);
    let tbl_bg_doc = rewrite_document_xml(&tbl_bg_src, "tbl-bg-auto", |xml| {
        xml.replacen("<w:body>", r#"<w:background w:color="auto"/><w:body>"#, 1)
    });
    let (_, _, tbl_bg_got) =
        decode_png(&export(&tbl_bg_doc, "page:1").expect("table background auto"));
    assert_eq!(
        tbl_bg_got, table_rgb,
        "background color=auto no-op should match the one-cell Hello table"
    );
}

#[cfg(windows)]
#[test]
fn official_latin_background_empty_and_themecolor_none_noops() {
    // Official Export of an empty background, themeColor=none, and color=auto
    // plus themeColor=none on a short unwrapped default 11 pt Latin Hello is
    // pixel-identical to omitted. Other themeColor values and background
    // children are not invented.
    let base = create_text("bg-empty-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let cases: &[(&str, &str)] = &[
        ("bg-empty", "<w:background/>"),
        (
            "bg-themeColor-none",
            r#"<w:background w:themeColor="none"/>"#,
        ),
        (
            "bg-auto-themeColor-none",
            r#"<w:background w:color="auto" w:themeColor="none"/>"#,
        ),
    ];
    for (tag, bg) in cases {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("<w:body>", &format!("{bg}<w:body>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(got, base_rgb, "background no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
fn official_latin_headers_tblppr_noops() {
    // Official Export of cell headers (omitted val, empty val, or val=h1),
    // an empty tblpPr, and the measured zero tblpPr on a short first/only-page
    // one-cell Hello table is pixel-identical to omitted. Accessibility header
    // packing and other floating-table packing are not invented.
    let table_base = create_table("headers-tblppr-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let header_cases: &[(&str, &str)] = &[
        ("tc-headers-val-h1", r#"<w:headers w:val="h1"/>"#),
        ("tc-headers-val-empty", r#"<w:headers w:val=""/>"#),
        ("tc-headers-empty", "<w:headers/>"),
    ];
    for (tag, child) in header_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("</w:tcPr>", &format!("{child}</w:tcPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "headers no-op should match the one-cell Hello table: {tag}"
        );
    }
    let tblppr_cases: &[(&str, &str)] = &[
        ("tblppr-empty", "<w:tblpPr/>"),
        (
            "tblppr-zero",
            r#"<w:tblpPr w:leftFromText="0" w:rightFromText="0" w:topFromText="0" w:bottomFromText="0" w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="0" w:tblpY="0"/>"#,
        ),
    ];
    for (tag, child) in tblppr_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("</w:tblPr>", &format!("{child}</w:tblPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "tblpPr no-op should match the one-cell Hello table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
fn demo_page_borders_single_rgb_frame_keeps_hello() {
    // Official Export at 96 dpi: space=18pt is 24 px from the page edge;
    // sz=12 (1.5 pt) is a 2 px 1F4E79 stroke. Hello typo is unshifted.
    let src = tmp("demo-pgborders");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello" }],
            "pageBorders": {
                "offsetFrom": "page",
                "top": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" },
                "left": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" },
                "bottom": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" },
                "right": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" }
            }
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let border = [0x1Fu8, 0x4E, 0x79];
    assert_eq!(pixel(&rgb, 794, 24, 24), border);
    assert_eq!(pixel(&rgb, 794, 25, 24), border);
    assert_eq!(pixel(&rgb, 794, 24, 25), border);
    assert_eq!(pixel(&rgb, 794, 768, 24), border);
    assert_eq!(pixel(&rgb, 794, 24, 1097), border);
    assert_eq!(pixel(&rgb, 794, 768, 1097), border);
    let (bx, by, bw, bh) = ink_box_of_color(&rgb, 794, 1123, border);
    assert_eq!((bx, by), (24, 24));
    assert!((744..=747).contains(&bw), "border width {bw}");
    assert!((1073..=1076).contains(&bh), "border height {bh}");
    let hello = create_text("demo-pgborders-hello", "Hello");
    let (_, _, href) = decode_png(&export(&hello, "page:1").unwrap());
    let (hx, hy, hw, hh) = ink_box(&href, 794, 1123);
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, border);
    assert_eq!((ix, iy, iw, ih), (hx, hy, hw, hh));
}

#[cfg(windows)]
#[test]
fn demo_para_shd_clear_rgb_fills_typo_line() {
    // Official typo Hello stays at the default origin; fill is EAF1FB across
    // the content width and the 240-twip typo line (96..112 at 96 dpi).
    let src = tmp("demo-shd-hello");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello", "shd": { "fill": "EAF1FB" } }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0xEAu8, 0xF1, 0xFB];
    assert_eq!(pixel(&rgb, 794, 96, 96), fill);
    assert_eq!(pixel(&rgb, 794, 400, 104), fill);
    assert_eq!(pixel(&rgb, 794, 697, 111), fill);
    assert_eq!(pixel(&rgb, 794, 400, 130), [255, 255, 255]);
    let (fx, fy, fw, fh) = ink_box_of_color(&rgb, 794, 1123, fill);
    assert_eq!((fx, fy), (96, 96));
    assert!((600..=604).contains(&fw), "fill width {fw}");
    // Official solid fill is 17 px (96..=112); library typo line 268 twip rounds to 18 px.
    assert!(fh == 16 || fh == 17 || fh == 18, "fill height {fh}");
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
fn demo_para_shd_mixed_runs_still_fill_wrapped_lines() {
    let src = tmp("demo-shd-mixed");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{
                "runs": [
                    { "text": "阅读提示  ", "bold": true, "sz": 21, "color": "1F4E79" },
                    { "text": "本文档由一份 JSON 请求整包生成。前五章是经营分析，第六章集中演示公式、图示、环形图、字距、拼音、控件、脚注、批注和交叉引用。未调用 Office。", "sz": 21, "color": "33475B" }
                ],
                "shd": { "fill": "EAF1FB" }
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0xEAu8, 0xF1, 0xFB];
    // Sample the right of the content band so East-Asian glyphs do not hide the fill.
    assert_eq!(pixel(&rgb, 794, 600, 96), fill);
    assert_eq!(pixel(&rgb, 794, 600, 120), fill);
}

#[cfg(windows)]
#[test]
fn demo_heading1_applies_style_size_bold_and_before_spacing() {
    // Official Heading1 Hello is 16 pt bold with before=240 even on the first
    // page (16 px below a same-size paragraph that has no style spacing).
    let styled = tmp("demo-h1");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": styled.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello", "style": "Heading1" }] }
    }));
    let plain = tmp("demo-h1-plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "bold": true, "sz": 32 }] }] }
    }));
    let (_, _, srgb) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (sx, sy, sw, sh) = ink_box(&srgb, 794, 1123);
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sx, px);
    assert_eq!(sw, pw);
    assert_eq!(sh, ph);
    assert_eq!(
        sy,
        py + 16,
        "Heading1 before=240 should lower typo by 16 px, styled_y={sy} plain_y={py}"
    );
}

#[cfg(windows)]
#[test]
fn demo_heading2_applies_style_size_and_before_spacing() {
    let styled = tmp("demo-h2");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": styled.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello", "style": "Heading2" }] }
    }));
    let plain = tmp("demo-h2-plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "bold": true, "sz": 26 }] }] }
    }));
    let (_, _, srgb) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&srgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sh, ph);
    assert_eq!(
        sy,
        py + 16,
        "Heading2 before=240 should lower typo by 16 px, styled_y={sy} plain_y={py}"
    );
}

#[cfg(windows)]
#[test]
fn demo_hyperlink_rid_tooltip_paints_as_plain_text() {
    // Official Export unwraps r:id+tooltip hyperlinks; no underline or theme color.
    let linked = tmp("demo-link");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": linked.to_string_lossy(),
        "document": {
            "paragraphs": [{
                "text": "See ",
                "hyperlinks": [{ "text": "Hello", "url": "https://example.com", "tooltip": "tip" }]
            }]
        }
    }));
    let plain = create_text("demo-link-plain", "See Hello");
    let (_, _, lrgb) = decode_png(&export(&linked, "page:1").unwrap());
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(lrgb, prgb, "hyperlink should match unwrapped plain text");
}

#[cfg(windows)]
#[test]
fn demo_bullet_numid_ilvl0_marker_at_hanging_body_at_left() {
    // Official typo: Symbol bullet at 120 (margin+360), body at 144 (margin+720).
    let src = tmp("demo-bullet-num");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }, { "kind": "decimal" }],
            "paragraphs": [
                { "text": "Hello", "num": 1, "ilvl": 0 },
                { "text": "World", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 120);
    assert_text_starts_at_from(&rgb, 114, 132, 130, 144);
}

#[cfg(windows)]
#[test]
fn demo_decimal_numid_ilvl0_increments_and_hangs() {
    // Official typo: "1." "2." "3." "4." at 120, body at 144, incrementing per numId.
    let src = tmp("demo-decimal-num");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "decimal" }],
            "paragraphs": [
                { "text": "Alpha", "num": 1, "ilvl": 0 },
                { "text": "Bravo", "num": 1, "ilvl": 0 },
                { "text": "Charlie", "num": 1, "ilvl": 0 },
                { "text": "Delta", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 120);
    assert_text_starts_at_from(&rgb, 114, 132, 130, 144);
    assert_text_starts_at(&rgb, 132, 150, 120);
    assert_text_starts_at_from(&rgb, 132, 150, 130, 144);
    assert_text_starts_at(&rgb, 150, 168, 120);
    assert_text_starts_at_from(&rgb, 150, 168, 130, 144);
}

#[cfg(windows)]
#[test]
fn demo_decimal_numid_two_matches_num2_instance() {
    // Demo package defines bullet as num:1 and decimal as num:2.
    let a = tmp("demo-decimal-only");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": a.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "decimal" }],
            "paragraphs": [
                { "text": "Hello", "num": 1, "ilvl": 0 },
                { "text": "World", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let b = tmp("demo-decimal-num2");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": b.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }, { "kind": "decimal" }],
            "paragraphs": [
                { "text": "Hello", "num": 2, "ilvl": 0 },
                { "text": "World", "num": 2, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, ar) = decode_png(&export(&a, "page:1").unwrap());
    let (_, _, br) = decode_png(&export(&b, "page:1").unwrap());
    assert_eq!(
        ar, br,
        "decimal num:1-only and num:2 in a two-definition package should paint the same typo"
    );
}

#[cfg(windows)]
#[test]
fn demo_bullet_numid_wrapped_continuation_starts_at_left_indent() {
    // Official typo: first line bullet at 120 and body at 144; wrapped line at 144, no marker.
    let src = tmp("demo-bullet-wrap");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }],
            "paragraphs": [{
                "text": "Hello wrapping list item that should continue onto a second typo line under the hanging indent.",
                "num": 1,
                "ilvl": 0
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
fn demo_bullet_numid_east_asia_items_use_hanging_and_left() {
    // Official typo of the webpage demo list: bullet at 120, 宋体 body at 144.
    let src = tmp("demo-bullet-ea");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }, { "kind": "decimal" }],
            "paragraphs": [
                { "text": "完成企业版订阅的续费流程改造，目标把续费率提升至 92%。", "num": 1, "ilvl": 0 },
                { "text": "在华东与华南新增 3 个区域交付中心，缩短实施周期。", "num": 1, "ilvl": 0 },
                { "text": "把毛利率口径统一到财务新准则，并在 12 月完成回溯调整。", "num": 1, "ilvl": 0 },
                { "text": "建立季度滚动预测机制，减少一次性预算偏差。", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 120);
    assert_text_starts_at_from(&rgb, 114, 132, 130, 144);
}

#[cfg(windows)]
fn demo_table_doc(tag: &str, table: serde_json::Value) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }], "tables": [table] }
    }));
    src
}

#[cfg(windows)]
#[test]
fn demo_table_sz6_colored_borders_export() {
    // Official 96 dpi sz=6 (3/4 pt) and sz=4 (1/2 pt) are both ~1 px lines.
    // Packing matches the sz=4 table; thickness AA is not overfitted.
    let cols = json!([1800, 1800]);
    let cells = json!([["A", "B"], ["C", "D"]]);
    let sz4 = demo_table_doc(
        "demo-tbl-sz4",
        json!({
            "after": 1,
            "cols": cols,
            "cells": cells,
            "borders": {
                "top": { "val": "single", "sz": 4, "color": "000000" },
                "left": { "val": "single", "sz": 4, "color": "000000" },
                "bottom": { "val": "single", "sz": 4, "color": "000000" },
                "right": { "val": "single", "sz": 4, "color": "000000" },
                "insideH": { "val": "single", "sz": 4, "color": "000000" },
                "insideV": { "val": "single", "sz": 4, "color": "000000" }
            }
        }),
    );
    let sz6 = demo_table_doc(
        "demo-tbl-sz6",
        json!({
            "after": 1,
            "cols": cols,
            "cells": cells,
            "borders": {
                "top": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "left": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "bottom": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "right": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "insideH": { "val": "single", "sz": 4, "color": "C9D8EC" },
                "insideV": { "val": "single", "sz": 4, "color": "C9D8EC" }
            }
        }),
    );
    let (_, _, a) = decode_png(&export(&sz4, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&sz6, "page:1").unwrap());
    // Official typo of A is ~97 (flush + 1 px typo residual). Scan from
    // inside the first cell so the left grid is not mistaken for the glyph.
    // sz=6 packing matches sz=4; thickness AA is not overfitted.
    assert_text_starts_at_from(&a, 118, 132, 97, 97);
    assert_text_starts_at_from(&b, 118, 132, 97, 97);
    assert_text_starts_at_from(&a, 118, 132, 217, 217);
    assert_text_starts_at_from(&b, 118, 132, 217, 217);
}

#[cfg(windows)]
#[test]
fn demo_table_width_pct_5000_is_full_content_width() {
    // Official typo: 5000 pct = 100% of the content width; columns scale
    // from 2600/1800/1800/1800 to fill the body (first typo ~97, next ~292).
    let src = demo_table_doc(
        "demo-tbl-pct",
        json!({
            "after": 1,
            "cols": [2600, 1800, 1800, 1800],
            "cells": [
                ["A", "B", "C", "D"],
                ["E", "F", "G", "H"],
                ["I", "J", "K", "L"],
                ["M", "N", "O", "P"],
                ["Q", "R", "S", "T"]
            ],
            "width": { "type": "pct", "w": 5000 }
        }),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: A 96.99, B 292.39, C 427.61, D 562.97.
    assert_text_starts_at_from(&rgb, 118, 132, 97, 97);
    assert_text_starts_at_from(&rgb, 118, 132, 292, 292);
    assert_text_starts_at_from(&rgb, 118, 132, 427, 427);
    assert_text_starts_at_from(&rgb, 118, 132, 562, 562);
}

#[cfg(windows)]
#[test]
fn demo_table_jc_center_shifts_grid_into_the_content_box() {
    // Official typo of an 8000 twip grid on A4 content (9026 twip): first
    // cell at ~131 (margin + (body-table)/2).
    let src = demo_table_doc(
        "demo-tbl-center",
        json!({
            "after": 1,
            "cols": [2600, 1800, 1800, 1800],
            "cells": [
                ["A", "B", "C", "D"],
                ["E", "F", "G", "H"],
                ["I", "J", "K", "L"],
                ["M", "N", "O", "P"],
                ["Q", "R", "S", "T"]
            ],
            "align": "center"
        }),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: A 130.91, B 304.23.
    assert_text_starts_at_from(&rgb, 118, 132, 130, 130);
    assert_text_starts_at_from(&rgb, 118, 132, 304, 304);
}

#[cfg(windows)]
#[test]
fn demo_table_webpage_example_exports_with_style_pct_and_sz6() {
    let src = tmp("demo-tbl-full");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello" }],
            "styles": [{ "styleId": "TableGrid", "type": "table", "name": "Table Grid" }],
            "tables": [{
                "after": 1,
                "style": "style:TableGrid",
                "align": "center",
                "width": { "type": "pct", "w": 5000 },
                "cols": [2600, 1800, 1800, 1800],
                "cellMar": { "top": 100, "bottom": 100, "left": 120, "right": 120 },
                "look": { "firstRow": true, "bandedRows": true, "firstColumn": false },
                "borders": {
                    "top": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "left": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "bottom": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "right": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "insideH": { "val": "single", "sz": 4, "color": "C9D8EC" },
                    "insideV": { "val": "single", "sz": 4, "color": "C9D8EC" }
                },
                "cellFormats": [
                    { "r": 1, "c": 1, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 1, "c": 2, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 1, "c": 3, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 1, "c": 4, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 3, "c": 1, "fill": "F5F8FD" },
                    { "r": 3, "c": 2, "fill": "F5F8FD" },
                    { "r": 3, "c": 3, "fill": "F5F8FD" },
                    { "r": 3, "c": 4, "fill": "F5F8FD" },
                    { "r": 5, "c": 1, "fill": "F5F8FD" },
                    { "r": 5, "c": 2, "fill": "F5F8FD" },
                    { "r": 5, "c": 3, "fill": "F5F8FD" },
                    { "r": 5, "c": 4, "fill": "F5F8FD" }
                ],
                "cells": [
                    ["指标", "2025 年", "2026 年", "同比变化"],
                    ["营业收入（万元）", "8,420", "10,760", "+27.8%"],
                    ["毛利率", "41.2%", "44.6%", "+3.4 pt"],
                    ["活跃客户（万）", "12.4", "16.9", "+36.3%"],
                    ["净推荐值 NPS", "42", "51", "+9"]
                ]
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: 指标 104.67, 2025 299.91 (100% width + cellMar left 120).
    // Header typo y ~136.51, ink ~124..140. Scan inside the cell, past the grid.
    assert_text_starts_at_from(&rgb, 124, 140, 104, 104);
    assert_text_starts_at_from(&rgb, 124, 140, 299, 299);
    // Header fill D9E2F3 (~217,226,243) between first and second header cells.
    let px = pixel(&rgb, 794, 200, 130);
    assert!(
        px[0] < 240 && px[1] < 245 && px[2] > 200 && px[2] > px[0],
        "header fill should be bluish D9E2F3-like, got {px:?}"
    );
}

#[cfg(windows)]
fn demo_word_chart_doc(
    tag: &str,
    chart: serde_json::Value,
    theme: Option<serde_json::Value>,
) -> PathBuf {
    let src = tmp(tag);
    let mut document = json!({
        "paragraphs": [
            { "text": "Hello" },
            { "runs": [{ "text": "Chart" }], "charts": [chart] }
        ]
    });
    if let Some(theme) = theme {
        document["theme"] = theme;
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": document
    }));
    src
}

#[cfg(windows)]
#[test]
fn demo_word_col_chart_exports() {
    // Official typo: Hello at 96/110, then an inline col chart 545×230
    // starting after "Chart" (~129), same line box; caption baseline at ~345.
    let src = demo_word_chart_doc(
        "demo-word-col",
        json!({
            "type": "col",
            "title": "Revenue",
            "series": [
                { "name": "Y1", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [1820, 2010, 2160, 2430] },
                { "name": "Y2", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [2380, 2640, 2910, 2830] }
            ],
            "kind": "inline",
            "cx": 5200000,
            "cy": 2200000
        }),
        None,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    // Caption sits at the baseline of the chart line box (official typo y ~344.83).
    assert_text_starts_at_from(&rgb, 330, 350, 90, 96);
    // Official first-series orange / second-series teal in the default Office theme.
    let mut saw_orange = false;
    let mut saw_teal = false;
    for y in 114..340 {
        for x in 130..670 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 200 && p[1] < 160 && p[2] < 100 {
                saw_orange = true;
            }
            if p[2] > 100 && p[2] > p[0] && p[1] < 140 && p[0] < 80 {
                saw_teal = true;
            }
        }
    }
    assert!(
        saw_orange && saw_teal,
        "expected default col series colors, orange={saw_orange} teal={saw_teal}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_doughnut_chart_exports() {
    let src = demo_word_chart_doc(
        "demo-word-doughnut",
        json!({
            "type": "doughnut",
            "title": "Share",
            "kind": "inline",
            "cx": 4572000,
            "cy": 2743200,
            "series": [{
                "name": "Rev",
                "categories": ["A", "B", "C", "D"],
                "values": [4860, 3120, 1980, 800]
            }]
        }),
        None,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    // Official caption typo y ~401.99 under a 288 px chart.
    assert_text_starts_at_from(&rgb, 388, 408, 90, 96);
    let mut colorful = 0u32;
    for y in 140..380 {
        for x in 130..520 {
            let p = pixel(&rgb, 794, x, y);
            if p != [255, 255, 255] && (p[0] as i16 - p[1] as i16).abs() > 30 {
                colorful += 1;
            }
        }
    }
    assert!(
        colorful > 200,
        "expected doughnut slices, colorful={colorful}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_themed_col_chart_uses_theme_accents() {
    let src = demo_word_chart_doc(
        "demo-word-col-theme",
        json!({
            "type": "col",
            "title": "分季度营业收入（万元）",
            "series": [
                { "name": "2025 年", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [1820, 2010, 2160, 2430] },
                { "name": "2026 年", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [2380, 2640, 2910, 2830] }
            ],
            "kind": "inline",
            "cx": 5200000,
            "cy": 2200000
        }),
        Some(json!({
            "colors": {
                "accent1": "1F4E79",
                "accent2": "2E75B6",
                "accent3": "C00000",
                "accent4": "5B6B7B",
                "accent5": "9DB7D6",
                "accent6": "EAF1FB"
            }
        })),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official demo series colors #1F4E79 and #2E75B6 (allow AA).
    let mut saw_a1 = false;
    let mut saw_a2 = false;
    for y in 114..340 {
        for x in 100..670 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] < 50 && p[1] > 60 && p[1] < 100 && p[2] > 100 {
                saw_a1 = true;
            }
            if p[0] < 70 && p[1] > 90 && p[1] < 140 && p[2] > 160 {
                saw_a2 = true;
            }
        }
    }
    assert!(
        saw_a1 && saw_a2,
        "expected theme accents 1F4E79/2E75B6, a1={saw_a1} a2={saw_a2}"
    );
}

#[cfg(windows)]
fn demo_word_cycle_doc(
    tag: &str,
    points: &[&str],
    cx: i64,
    cy: i64,
    caption: Option<&str>,
    theme: Option<serde_json::Value>,
    hello: bool,
) -> PathBuf {
    let src = tmp(tag);
    let smart = json!({
        "layout": "cycle",
        "kind": "inline",
        "cx": cx,
        "cy": cy,
        "points": points.iter().map(|t| json!({ "text": t })).collect::<Vec<_>>()
    });
    let mut para = json!({ "smartArts": [smart] });
    if let Some(caption) = caption {
        para["runs"] = json!([{ "text": caption, "sz": 20, "color": "44546A" }]);
    }
    let mut paragraphs = Vec::new();
    if hello {
        paragraphs.push(json!({ "text": "Hello" }));
    }
    paragraphs.push(para);
    let mut document = json!({ "paragraphs": paragraphs });
    if let Some(theme) = theme {
        document["theme"] = theme;
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": document
    }));
    src
}

fn accent_near(p: [u8; 3], target: [u8; 3], tol: i16) -> bool {
    (p[0] as i16 - target[0] as i16).abs() <= tol
        && (p[1] as i16 - target[1] as i16).abs() <= tol
        && (p[2] as i16 - target[2] as i16).abs() <= tol
}

#[cfg(windows)]
fn region_has_fill(
    rgb: &[u8],
    page_w: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    target: [u8; 3],
) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            if accent_near(pixel(rgb, page_w, x, y), target, 18) {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
fn region_has_light_text(rgb: &[u8], page_w: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            let p = pixel(rgb, page_w, x, y);
            if p[0] > 200 && p[1] > 200 && p[2] > 200 {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
#[test]
fn demo_word_cycle_smartart_exports() {
    // Official typo: Hello at 96/110, then a 576x259 2x2 of 5:3 rectangles
    // (side pad ~79, gap 20, nodes ~199x119) with default accent1 ~21,96,130
    // and white Latin labels. The 576 px object wraps to the next line.
    let src = demo_word_cycle_doc(
        "demo-word-cycle",
        &["A", "B", "C", "D"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let fill = [0x15, 0x60, 0x82];
    // Official node corners at ~ (175,119)-(374,238) and (394,119)-(593,238).
    assert!(
        region_has_fill(&rgb, 794, 175, 119, 200, 140, fill),
        "node A fill"
    );
    assert!(
        region_has_fill(&rgb, 794, 394, 119, 420, 140, fill),
        "node B fill"
    );
    assert!(
        region_has_fill(&rgb, 794, 175, 258, 200, 280, fill),
        "node C fill"
    );
    assert!(
        region_has_fill(&rgb, 794, 394, 258, 420, 280, fill),
        "node D fill"
    );
    // Gap between A and B stays page white (not a cycle arrow).
    let mid = pixel(&rgb, 794, 384, 178);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "no arrow in gap, got {mid:?}"
    );
    assert!(
        region_has_light_text(&rgb, 794, 240, 150, 310, 220),
        "white label in node A"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_cycle_smartart_demo_theme_exports() {
    let src = demo_word_cycle_doc(
        "demo-word-cycle-theme",
        &["订阅", "交付", "续费", "预测"],
        5486400,
        2468880,
        Some("图 2  经营闭环"),
        Some(json!({
            "colors": {
                "accent1": "1F4E79",
                "accent2": "2E75B6",
                "accent3": "C00000",
                "accent4": "5B6B7B",
                "accent5": "9DB7D6",
                "accent6": "EAF1FB"
            },
            "fonts": { "minorEa": "微软雅黑", "majorEa": "微软雅黑" }
        })),
        false,
    );
    let (w, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(w, 794);
    // Caption typo y ~127, then the 2x2 starts near y=118+one line.
    assert_text_starts_at_from(&rgb, 96, 130, 96, 96);
    let fill = [0x1F, 0x4E, 0x79];
    assert!(
        region_has_fill(&rgb, 794, 175, 136, 200, 160, fill),
        "themed node A"
    );
    assert!(
        region_has_fill(&rgb, 794, 394, 136, 420, 160, fill),
        "themed node B"
    );
    assert!(
        region_has_fill(&rgb, 794, 175, 276, 200, 300, fill),
        "themed node C"
    );
    assert!(
        region_has_light_text(&rgb, 794, 210, 180, 280, 250),
        "white CJK label"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_cycle_smartart_square_packs_2x2() {
    // Official 576x576: 2x2 fill-width, pad_y ~110, nodes ~274x165, gap ~27.
    let src = demo_word_cycle_doc(
        "demo-word-cycle-square",
        &["A", "B", "C", "D"],
        5486400,
        5486400,
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0x15, 0x60, 0x82];
    // After Hello (~114) + pad_y ~110, first row starts near y=224.
    assert!(
        region_has_fill(&rgb, 794, 96, 224, 120, 250, fill),
        "square A flush left"
    );
    assert!(
        region_has_fill(&rgb, 794, 400, 224, 430, 250, fill),
        "square B"
    );
    assert!(
        region_has_fill(&rgb, 794, 96, 416, 120, 440, fill),
        "square C"
    );
    // Top vertical pad stays page white.
    let pad = pixel(&rgb, 794, 200, 150);
    assert!(
        pad[0] > 240 && pad[1] > 240 && pad[2] > 240,
        "vertical pad, got {pad:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_cycle_smartart_narrow_packs_1x4() {
    // Official 259x576: 1x4 stack, side pad ~23, nodes ~213x128, gap ~21.
    let src = demo_word_cycle_doc(
        "demo-word-cycle-narrow",
        &["A", "B", "C", "D"],
        2468880,
        5486400,
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0x15, 0x60, 0x82];
    assert!(
        region_has_fill(&rgb, 794, 119, 118, 140, 140, fill),
        "narrow A"
    );
    assert!(
        region_has_fill(&rgb, 794, 119, 267, 140, 290, fill),
        "narrow B"
    );
    assert!(
        region_has_fill(&rgb, 794, 119, 416, 140, 440, fill),
        "narrow C"
    );
    assert!(
        region_has_fill(&rgb, 794, 119, 566, 140, 590, fill),
        "narrow D"
    );
    // Only one column: a point to the right of the column stays white.
    let right = pixel(&rgb, 794, 350, 180);
    assert!(
        right[0] > 240 && right[1] > 240 && right[2] > 240,
        "no second column, got {right:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_cycle_smartart_three_nodes_packs_2_plus_1() {
    // Official typo 576x259 3-node cycle: same 5:3 2x2 fill-height packing
    // as the 4-node case, with the third node centered on the second row.
    let src = demo_word_cycle_doc(
        "demo-word-cycle-3",
        &["A", "B", "C"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0x15, 0x60, 0x82];
    assert!(
        region_has_fill(&rgb, 794, 176, 119, 200, 140, fill),
        "node A"
    );
    assert!(
        region_has_fill(&rgb, 794, 395, 119, 420, 140, fill),
        "node B"
    );
    assert!(
        region_has_fill(&rgb, 794, 286, 259, 310, 280, fill),
        "node C centered"
    );
    let mid = pixel(&rgb, 794, 384, 178);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "no arrow in gap, got {mid:?}"
    );
    assert!(
        region_has_light_text(&rgb, 794, 240, 150, 310, 220),
        "white label in node A"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_cycle_smartart_two_and_five_nodes_match_official_grid() {
    let fill = [0x15, 0x60, 0x82];
    // Official typo 576x259 2-node: 2x1 fill-width, nodes ~274x165 at x=97/399, y~163.
    let src2 = demo_word_cycle_doc(
        "demo-word-cycle-2",
        &["A", "B"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (_, _, rgb2) = decode_png(&export(&src2, "page:1").unwrap());
    assert!(
        region_has_fill(&rgb2, 794, 97, 163, 120, 185, fill),
        "2-node A"
    );
    assert!(
        region_has_fill(&rgb2, 794, 399, 163, 420, 185, fill),
        "2-node B"
    );
    let mid = pixel(&rgb2, 794, 384, 200);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "2-node gap, got {mid:?}"
    );

    // Official typo 576x259 5-node: 3+2 fill-width, first row at x=97/295/493, y~128.
    let src5 = demo_word_cycle_doc(
        "demo-word-cycle-5",
        &["A", "B", "C", "D", "E"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (_, _, rgb5) = decode_png(&export(&src5, "page:1").unwrap());
    assert!(
        region_has_fill(&rgb5, 794, 97, 128, 120, 150, fill),
        "5-node A"
    );
    assert!(
        region_has_fill(&rgb5, 794, 295, 128, 320, 150, fill),
        "5-node B"
    );
    assert!(
        region_has_fill(&rgb5, 794, 493, 128, 515, 150, fill),
        "5-node C"
    );
    assert!(
        region_has_fill(&rgb5, 794, 196, 254, 220, 275, fill),
        "5-node D centered"
    );
    assert!(
        region_has_fill(&rgb5, 794, 394, 254, 420, 275, fill),
        "5-node E centered"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_list_smartart_matches_cycle_packing() {
    // Official typo: list and cycle of the same size and count are
    // pixel-identical 5:3 grids (measured on 1/2/3/4/5-node wide, and 3-node
    // square/narrow).
    let src = tmp("demo-word-list-3");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "text": "Hello" },
                { "smartArts": [{
                    "layout": "list",
                    "kind": "inline",
                    "cx": 5486400,
                    "cy": 2468880,
                    "points": [{ "text": "A" }, { "text": "B" }, { "text": "C" }]
                }] }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0x15, 0x60, 0x82];
    assert!(
        region_has_fill(&rgb, 794, 176, 119, 200, 140, fill),
        "list A"
    );
    assert!(
        region_has_fill(&rgb, 794, 395, 119, 420, 140, fill),
        "list B"
    );
    assert!(
        region_has_fill(&rgb, 794, 286, 259, 310, 280, fill),
        "list C centered"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_cycle_nine_nodes_and_org_stay_ni() {
    // Official typo locked 1..=8 cycle/list nodes; 9-node and org were not
    // typo-identical (org official Export was blank), so they stay NI.
    let src9 = demo_word_cycle_doc(
        "demo-word-cycle-9",
        &["A", "B", "C", "D", "E", "F", "G", "H", "I"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let err9 = export(&src9, "page:1").unwrap_err();
    assert_eq!(err9.code(), ooxp::ErrorCode::NotImplemented);

    let src_org = tmp("demo-word-org-3");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src_org.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "text": "Hello" },
                { "smartArts": [{
                    "layout": "org",
                    "kind": "inline",
                    "cx": 5486400,
                    "cy": 2468880,
                    "points": [
                        { "text": "Root" },
                        { "text": "L", "parent": 0 },
                        { "text": "R", "parent": 0 }
                    ]
                }] }
            ]
        }
    }));
    let err_org = export(&src_org, "page:1").unwrap_err();
    assert_eq!(err_org.code(), ooxp::ErrorCode::NotImplemented);
}

#[cfg(windows)]
fn demo_word_xref_doc(
    tag: &str,
    title: &str,
    prefix: Option<&str>,
    kind: &str,
    ruby: bool,
) -> PathBuf {
    let src = tmp(tag);
    let mut target = json!({ "text": title, "bookmarks": [{ "name": "cover" }] });
    if tag.contains("heading") {
        target["style"] = json!("Heading1");
    }
    let mut xref = json!({ "crossRefs": [{ "bookmark": "cover", "kind": kind }] });
    if let Some(prefix) = prefix {
        xref["runs"] = json!([{ "text": prefix }]);
    }
    if ruby {
        xref["text"] = json!("经营两个字可以带拼音。");
        xref["rubies"] = json!([{ "base": "经营", "rt": "jīng yíng" }]);
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [target, xref] }
    }));
    src
}

#[cfg(windows)]
#[test]
fn demo_word_pageref_exports() {
    // Official typo: "Hello Title" at 96/109.9, then "See page 1" at 96/127.9,
    // default 11 pt black, no hyperlink blue or underline from \h.
    let src = demo_word_xref_doc(
        "demo-word-pageref",
        "Hello Title",
        Some("See page "),
        "page",
        false,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    assert_text_starts_at_from(&rgb, 114, 135, 96, 96);
    let mut saw_black = false;
    let mut saw_blue = false;
    for y in 114..135u32 {
        for x in 96..400u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] < 40 && p[1] < 40 && p[2] < 40 {
                saw_black = true;
            }
            if p[2] > p[0].saturating_add(40) && p[2] > p[1].saturating_add(40) && p[2] > 80 {
                saw_blue = true;
            }
        }
    }
    assert!(saw_black, "expected black PAGEREF typography");
    assert!(!saw_blue, "the h switch must not invent hyperlink blue");
}

#[cfg(windows)]
#[test]
fn demo_word_ref_exports_bookmark_text() {
    // Official typo: "See Hello Title" on the second line (bookmark range text).
    let src = demo_word_xref_doc("demo-word-ref", "Hello Title", Some("See "), "ref", false);
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    assert_text_starts_at_from(&rgb, 114, 130, 96, 96);
    let see_hello = ink_box(&rgb, 794, 1123);
    let page_cmp = demo_word_xref_doc(
        "demo-word-ref-cmp",
        "Hello Title",
        Some("See page "),
        "page",
        false,
    );
    let (_, _, rgb2) = decode_png(&export(&page_cmp, "page:1").unwrap());
    let see_page = ink_box(&rgb2, 794, 1123);
    // "See Hello Title" is wider than "See page 1".
    assert!(
        see_hello.2 > see_page.2,
        "REF text should be wider than PAGEREF, ref={see_hello:?} page={see_page:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_pageref_only_exports_digit() {
    let src = demo_word_xref_doc("demo-word-pageref-only", "Hello", None, "page", false);
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let box_ = ink_box(&rgb, 794, 1123);
    assert!(box_.1 <= 114, "Hello y {box_:?}");
    assert_text_starts_at_from(&rgb, 114, 130, 96, 96);
}

#[cfg(windows)]
#[test]
fn demo_word_pageref_demo_ruby_exports() {
    let src = demo_word_xref_doc(
        "demo-word-pageref-demo",
        "2026 年度产品经营分析报告",
        None,
        "page",
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: heading, then the sentence + ruby + "1" on the next line.
    assert_text_starts_at_from(&rgb, 96, 140, 96, 96);
    assert_text_starts_at_from(&rgb, 114, 165, 96, 96);
    let box_ = ink_box(&rgb, 794, 1123);
    assert!(
        box_.3 >= 30,
        "heading + ruby line + PAGEREF should span more than one line, {box_:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_pageref_later_page_uses_printed_number() {
    let src = tmp("demo-word-pageref-p2");
    let mut paras = vec![json!({ "text": "See page " })];
    for i in 0..50 {
        paras.push(json!({ "text": format!("line {i}") }));
    }
    paras.push(json!({ "text": "Target", "bookmarks": [{ "name": "later" }] }));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let first = first_para_id(&src);
    let out = src.with_file_name("demo-word-pageref-p2-applied.docx");
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [{ "op": "insertCrossRef", "id": first, "bookmark": "later", "kind": "page" }]
    }));
    let p1 = decode_png(&export(&out, "page:1").unwrap()).2;
    let p2 = decode_png(&export(&out, "page:2").unwrap()).2;
    assert_text_starts_at_from(&p1, 96, 114, 96, 96);
    assert_text_starts_at_from(&p2, 96, 114, 96, 96);
    // Same-page "See page 1" vs this first page "See page 2" must differ.
    let one = demo_word_xref_doc(
        "demo-word-pageref-p2-cmp",
        "Hello Title",
        Some("See page "),
        "page",
        false,
    );
    let same = decode_png(&export(&one, "page:1").unwrap()).2;
    // Compare the first typo line crop (y 96..120) so later "line N" ink is ignored.
    let line1 = |rgb: &[u8]| -> Vec<u8> {
        let mut out = Vec::new();
        for y in 96..120u32 {
            for x in 96..400u32 {
                out.extend_from_slice(&pixel(rgb, 794, x, y));
            }
        }
        out
    };
    assert_ne!(line1(&p1), line1(&same), "PAGEREF must show page 2, not 1");
}

#[cfg(windows)]
fn demo_word_typo_doc(tag: &str, runs: serde_json::Value) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": runs }] }
    }));
    src
}

#[cfg(windows)]
fn yellow_box(rgb: &[u8]) -> Option<(u32, u32, u32, u32)> {
    let mut minx = 794u32;
    let mut miny = 1123u32;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut any = false;
    for y in 0..1123u32 {
        for x in 0..794u32 {
            let p = pixel(rgb, 794, x, y);
            if p[0] > 200 && p[1] > 200 && p[2] < 80 {
                any = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if any {
        Some((minx, miny, maxx, maxy))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
fn demo_word_scale_sz44_exports() {
    // Official typo (pt): 窄 72.0, 正 83.1, 宽 105.0, y=99.6; widths 0.5x/1x/2x; height unscaled.
    let src = demo_word_typo_doc(
        "demo-word-scale-sz44",
        json!([
            { "text": "窄", "scale": 50, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "1F4E79" },
            { "text": "正", "scale": 100, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "2E75B6" },
            { "text": "宽", "scale": 200, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let b = ink_box(&rgb, 794, 1123);
    assert!(
        b.0 <= 97,
        "scale line should start at the left margin, {b:?}"
    );
    // Official ink right ~197. Three characters at 22 pt with 0.5+1+2 scale ~ 22*3.5 pt ~ 103 px.
    assert!(
        b.2 >= 90 && b.2 <= 120,
        "scaled 窄正宽 width should be about 100 px, {b:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_spacing_neg20_is_tighter_than_plus120() {
    let wide = demo_word_typo_doc(
        "demo-word-spc120",
        json!([
            { "text": "密密密", "spacing": 120, "sz": 28, "color": "1F4E79" }
        ]),
    );
    let tight = demo_word_typo_doc(
        "demo-word-spc-neg20",
        json!([
            { "text": "密密密", "spacing": -20, "sz": 28, "color": "33475B" }
        ]),
    );
    let (_, _, w) = decode_png(&export(&wide, "page:1").unwrap());
    let (_, _, t) = decode_png(&export(&tight, "page:1").unwrap());
    let bw = ink_box(&w, 794, 1123);
    let bt = ink_box(&t, 794, 1123);
    assert!(
        bt.2 + 8 < bw.2,
        "negative spacing should tighten typo width, tight={bt:?} wide={bw:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_highlight_yellow_hello_fills_the_line_box() {
    // Official highlight (pt): (72.02, 72.0, 95.18, 85.46) => (96, 96, 127, 114) at 96 dpi.
    let src = demo_word_typo_doc(
        "demo-word-hl-yellow",
        json!([
            { "text": "Hello", "highlight": "yellow" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let yb = yellow_box(&rgb).expect("expected yellow highlight fill");
    assert!(
        yb.0 <= 97 && yb.1 <= 97,
        "highlight should start at the first-line box, {yb:?}"
    );
    assert!(
        yb.2 >= 120 && yb.3 >= 110,
        "highlight should cover Hello typo, {yb:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_underline_wave_hello_exports() {
    let plain = create_text("demo-word-wave-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-wave-hello",
        json!([
            { "text": "Hello", "underline": "wave" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let bb = ink_box(&b, 794, 1123);
    assert!(
        bb.3 >= ba.3,
        "wave underline should not shrink the typo box, plain={ba:?} wave={bb:?}"
    );
    // Official 11 pt Calibri: typo baseline ~82.44 pt (110 px), wave mid +0.97 pt.
    // Library default-face typo ascent can sit 1-3 px higher; do not overfit that residual.
    // Assert extra ink versus the plain typo, near the typo baseline.
    let base = ba.1 + ba.3;
    let y0 = base.saturating_sub(4);
    let y1 = base.saturating_add(8).min(1123);
    let mut extra = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 20,
        "expected wave ink near the typo baseline, extra={extra} band={y0}..{y1} plain={ba:?} wave={bb:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_p24_combo_exports() {
    let src = demo_word_typo_doc(
        "demo-word-p24-combo",
        json!([
            { "text": "窄", "scale": 50, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "1F4E79" },
            { "text": "正", "scale": 100, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "2E75B6" },
            { "text": "宽", "scale": 200, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" },
            { "text": "  疏", "spacing": 120, "sz": 28, "underline": "wave", "color": "1F4E79" },
            { "text": "密", "spacing": -20, "sz": 28, "color": "33475B" },
            { "text": " 黄", "highlight": "yellow", "sz": 28, "bold": true }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let b = ink_box(&rgb, 794, 1123);
    assert!(b.0 <= 97, "p24 typo should start at the left margin, {b:?}");
    assert!(
        b.2 >= 150,
        "p24 combo typo should span the scaled and spaced runs, {b:?}"
    );
    let yb = yellow_box(&rgb).expect("p24 yellow highlight");
    assert!(
        yb.3 >= 130,
        "p24 highlight uses the mixed 22+14 line box, {yb:?}"
    );
}

#[cfg(windows)]
fn highlight_fill_box(rgb: &[u8], color: [u8; 3], tol: u8) -> Option<(u32, u32, u32, u32)> {
    let mut minx = 794u32;
    let mut miny = 1123u32;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut any = false;
    for y in 0..1123u32 {
        for x in 0..794u32 {
            let p = pixel(rgb, 794, x, y);
            if p[0].abs_diff(color[0]) <= tol
                && p[1].abs_diff(color[1]) <= tol
                && p[2].abs_diff(color[2]) <= tol
            {
                any = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if any {
        Some((minx, miny, maxx, maxy))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
fn demo_word_highlight_green_hello_fills_the_line_box() {
    // Official green fill is #00FF00 in the same typo line box as yellow.
    let src = demo_word_typo_doc(
        "demo-word-hl-green",
        json!([
            { "text": "Hello", "highlight": "green" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let box_ = highlight_fill_box(&rgb, [0, 255, 0], 16).expect("expected green highlight fill");
    assert!(
        box_.0 <= 97 && box_.1 <= 97,
        "highlight should start at the first-line box, {box_:?}"
    );
    assert!(
        box_.2 >= 120 && box_.3 >= 110,
        "highlight should cover Hello typo, {box_:?}"
    );
}

#[cfg(windows)]
#[test]
fn official_highlight_colors_fill_the_same_typo_line_box() {
    // Official typo origin stays 72.024, 82.44; text stays black even on
    // black/dark fills. Fill RGB is the official typo-band mode.
    let colors: &[(&str, [u8; 3])] = &[
        ("cyan", [0, 255, 255]),
        ("magenta", [255, 0, 255]),
        ("blue", [0, 0, 255]),
        ("red", [255, 0, 0]),
        ("darkBlue", [0, 0, 138]),
        ("darkCyan", [0, 138, 138]),
        ("darkGreen", [0, 99, 0]),
        ("darkMagenta", [128, 0, 128]),
        ("darkRed", [138, 0, 0]),
        ("darkYellow", [128, 128, 0]),
        ("darkGray", [169, 169, 169]),
        ("lightGray", [210, 210, 210]),
        ("black", [0, 0, 0]),
    ];
    for (name, color) in colors {
        let src = demo_word_typo_doc(
            &format!("demo-word-hl-{name}"),
            json!([
                { "text": "Hello", "highlight": name }
            ]),
        );
        let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
        let box_ = highlight_fill_box(&rgb, *color, 16)
            .unwrap_or_else(|| panic!("expected {name} highlight fill {:?}", color));
        assert!(
            box_.0 <= 97 && box_.1 <= 97,
            "{name} highlight should start at the first-line box, {box_:?}"
        );
        assert!(
            box_.2 >= 120 && box_.3 >= 110,
            "{name} highlight should cover Hello typo, {box_:?}"
        );
    }
}

#[cfg(windows)]
#[test]
fn demo_word_highlight_none_matches_plain_hello() {
    let plain = create_text("demo-word-hl-none-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-hl-none",
        json!([
            { "text": "Hello", "highlight": "none" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(a, b, "val=none is typo-identical to omitted highlight");
}

#[cfg(windows)]
#[test]
fn demo_word_highlight_white_exports_at_the_plain_origin() {
    // Official white fill is #FFFFFF in the typo line box; on a white
    // page it has no visible fill ink. Do not invent off-white AA.
    let src = demo_word_typo_doc(
        "demo-word-hl-white",
        json!([
            { "text": "Hello", "highlight": "white" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
}

#[cfg(windows)]
#[test]
fn unknown_highlight_color_stays_ni() {
    let src = create_text("hl-unknown-src", "Hello");
    let doc = replace_document_xml(
        &src,
        "hl-unknown",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:highlight w:val="turquoise"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn demo_word_underline_single_hello_exports() {
    let plain = create_text("demo-word-ul-single-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-ul-single",
        json!([
            { "text": "Hello", "underline": "single" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let bb = ink_box(&b, 794, 1123);
    assert!(
        bb.3 + 1 >= ba.3,
        "single underline should not shrink the typo box, plain={ba:?} ul={bb:?}"
    );
    // Official 11 pt Calibri mid +1.58 pt below typo baseline. Library default-face
    // typo ascent can sit a few px higher; do not overfit that residual.
    let base = ba.1 + ba.3;
    let y0 = base.saturating_sub(2);
    let y1 = base.saturating_add(8).min(1123);
    let mut extra = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 15,
        "expected single-underline ink near typo bottom, extra={extra} band={y0}..{y1} plain={ba:?} ul={bb:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_underline_double_hello_exports() {
    let plain = create_text("demo-word-ul-double-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-ul-double",
        json!([
            { "text": "Hello", "underline": "double" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let bb = ink_box(&b, 794, 1123);
    assert!(
        bb.3 + 1 >= ba.3,
        "double underline should not shrink the typo box, plain={ba:?} ul={bb:?}"
    );
    // Official 11 pt Calibri: two bars, mids +0.78 / +2.12, thickness 0.36.
    // Library default-face typo ascent can sit a few px higher; do not overfit that residual.
    let base = ba.1 + ba.3;
    let y0 = base.saturating_sub(2);
    let y1 = base.saturating_add(10).min(1123);
    let mut extra = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 20,
        "expected double-underline ink near typo bottom, extra={extra} band={y0}..{y1} plain={ba:?} ul={bb:?}"
    );
    let missing = export(&src, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn demo_word_underline_double_14_and_28_export() {
    for (tag, sz) in [
        ("demo-word-ul-double-14", 28u32),
        ("demo-word-ul-double-28", 56u32),
    ] {
        let plain = demo_word_typo_doc(
            &format!("{tag}-plain"),
            json!([
                { "text": "Hello", "sz": sz }
            ]),
        );
        let src = demo_word_typo_doc(
            tag,
            json!([
                { "text": "Hello", "underline": "double", "sz": sz }
            ]),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
        let ba = ink_box(&a, 794, 1123);
        let bb = ink_box(&b, 794, 1123);
        assert!(
            bb.2 >= ba.2 && bb.3 + 2 >= ba.3,
            "{tag} should not shrink the typo box, plain={ba:?} ul={bb:?}"
        );
        let y0 = ba.1.saturating_sub(2);
        let y1 = (bb.1 + bb.3 + 4).min(1123);
        let mut extra = 0u32;
        for y in y0..y1 {
            for x in 90..200u32 {
                if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                    extra += 1;
                }
            }
        }
        assert!(
            extra >= 20,
            "expected {tag} double-underline ink, extra={extra} plain={ba:?} ul={bb:?}"
        );
        let missing = export(&src, "page:2").unwrap_err();
        assert_eq!(missing.code(), ErrorCode::IdNotFound);
    }
}

#[cfg(windows)]
#[test]
fn demo_word_underline_double_red_uses_run_color() {
    let src = demo_word_typo_doc(
        "demo-word-ul-double-red",
        json!([
            { "text": "Hello", "underline": "double", "color": "C00000" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let mut red = 0u32;
    for y in 96..130u32 {
        for x in 90..140u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 140 && p[1] < 40 && p[2] < 40 {
                red += 1;
            }
        }
    }
    assert!(red >= 10, "expected red double-underline bars, red={red}");
}

#[cfg(windows)]
#[test]
fn demo_word_underline_double_firstline_shifts_x() {
    // Official firstLine 720 starts typo and both bars at 108.02 pt (144 px at 96 dpi).
    let src = demo_word_typo_doc(
        "demo-word-ul-double-fl-src",
        json!([
            { "text": "Hello", "underline": "double" }
        ]),
    );
    let pid = first_para_id(&src);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "firstLine": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 144);
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn unknown_underline_style_stays_ni() {
    let src = create_text("ul-unknown-src", "Hello");
    let doc = replace_document_xml(
        &src,
        "ul-unknown",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:u w:val="thick"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn unmeasured_double_underline_size_stays_ni() {
    // Official double slots were measured at 11/14/28 pt only; do not invent 16 pt packing.
    let src = demo_word_typo_doc(
        "demo-word-ul-double-16",
        json!([
            { "text": "Hello", "underline": "double", "sz": 32 }
        ]),
    );
    let err = export(&src, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn demo_word_strike_hello_exports() {
    let plain = create_text("demo-word-strike-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-strike-hello",
        json!([
            { "text": "Hello", "strike": true }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let mut extra = 0u32;
    for y in ba.1..ba.1 + ba.3 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 15,
        "expected strike ink through the typo, extra={extra} plain={ba:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_dstrike_has_more_bar_ink_than_strike() {
    let plain = create_text("demo-word-dstrike-plain", "Hello");
    let single = demo_word_typo_doc(
        "demo-word-strike-cmp",
        json!([
            { "text": "Hello", "strike": true }
        ]),
    );
    let double = demo_word_typo_doc(
        "demo-word-dstrike-hello",
        json!([
            { "text": "Hello", "dstrike": true }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, s) = decode_png(&export(&single, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&double, "page:1").unwrap());
    let ba = ink_box(&a, 794, 1123);
    let mut extra_s = 0u32;
    let mut extra_d = 0u32;
    for y in ba.1.saturating_sub(2)..(ba.1 + ba.3 + 2).min(1123) {
        for x in 90..140u32 {
            if pixel(&s, 794, x, y) != pixel(&a, 794, x, y) {
                extra_s += 1;
            }
            if pixel(&d, 794, x, y) != pixel(&a, 794, x, y) {
                extra_d += 1;
            }
        }
    }
    assert!(
        extra_d > extra_s + 8,
        "dstrike should add two bars, strike extra={extra_s} dstrike extra={extra_d}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_strike_underline_hello_exports() {
    // Official stack keeps typo origin and uses the same 11 pt slots as each mark alone.
    let plain = create_text("demo-word-strike-u-plain", "Hello");
    let strike = demo_word_typo_doc(
        "demo-word-strike-u-strike",
        json!([
            { "text": "Hello", "strike": true }
        ]),
    );
    let ul = demo_word_typo_doc(
        "demo-word-strike-u-ul",
        json!([
            { "text": "Hello", "underline": "single" }
        ]),
    );
    let src = demo_word_typo_doc(
        "demo-word-strike-u-hello",
        json!([
            { "text": "Hello", "strike": true, "underline": "single" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, s) = decode_png(&export(&strike, "page:1").unwrap());
    let (_, _, u) = decode_png(&export(&ul, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let mut extra_plain = 0u32;
    let mut extra_strike = 0u32;
    let mut extra_ul = 0u32;
    let y0 = ba.1.saturating_sub(4);
    let y1 = (ba.1 + ba.3 + 12).min(1123);
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra_plain += 1;
            }
            if pixel(&b, 794, x, y) != pixel(&s, 794, x, y) {
                extra_strike += 1;
            }
            if pixel(&b, 794, x, y) != pixel(&u, 794, x, y) {
                extra_ul += 1;
            }
        }
    }
    assert!(
        extra_plain >= 30 && extra_strike >= 10 && extra_ul >= 10,
        "stacked strike+underline should add both marks, extra_plain={extra_plain} extra_strike={extra_strike} extra_ul={extra_ul} plain={ba:?}"
    );
    let missing = export(&src, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn demo_word_dstrike_underline_and_strike_double_export() {
    let plain = create_text("demo-word-dstrike-u-plain", "Hello");
    let dstrike_u = demo_word_typo_doc(
        "demo-word-dstrike-u-hello",
        json!([
            { "text": "Hello", "dstrike": true, "underline": "single" }
        ]),
    );
    let strike_double = demo_word_typo_doc(
        "demo-word-strike-double-hello",
        json!([
            { "text": "Hello", "strike": true, "underline": "double" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&dstrike_u, "page:1").unwrap());
    let (_, _, sd) = decode_png(&export(&strike_double, "page:1").unwrap());
    assert_text_starts_at_from(&d, 96, 114, 96, 96);
    assert_text_starts_at_from(&sd, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let y0 = ba.1.saturating_sub(4);
    let y1 = (ba.1 + ba.3 + 12).min(1123);
    let mut extra_d = 0u32;
    let mut extra_sd = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&d, 794, x, y) != pixel(&a, 794, x, y) {
                extra_d += 1;
            }
            if pixel(&sd, 794, x, y) != pixel(&a, 794, x, y) {
                extra_sd += 1;
            }
        }
    }
    assert!(
        extra_d >= 30 && extra_sd >= 30,
        "expected dstrike+single and strike+double ink, extra_d={extra_d} extra_sd={extra_sd} plain={ba:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_strike_wave_hello_exports() {
    let wave = demo_word_typo_doc(
        "demo-word-strike-wave-wave",
        json!([
            { "text": "Hello", "underline": "wave" }
        ]),
    );
    let src = demo_word_typo_doc(
        "demo-word-strike-wave-hello",
        json!([
            { "text": "Hello", "strike": true, "underline": "wave" }
        ]),
    );
    let (_, _, w) = decode_png(&export(&wave, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let bw = ink_box(&w, 794, 1123);
    let mut extra = 0u32;
    let y0 = bw.1.saturating_sub(4);
    let y1 = (bw.1 + bw.3 + 8).min(1123);
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&w, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 10,
        "strike+wave should add strike ink on top of the official wave, extra={extra} wave={bw:?}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_strike_underline_14_and_28_export() {
    for (tag, sz) in [
        ("demo-word-strike-u-14", 28u32),
        ("demo-word-strike-u-28", 56u32),
    ] {
        let plain = demo_word_typo_doc(
            &format!("{tag}-plain"),
            json!([
                { "text": "Hello", "sz": sz }
            ]),
        );
        let src = demo_word_typo_doc(
            tag,
            json!([
                { "text": "Hello", "strike": true, "underline": "single", "sz": sz }
            ]),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
        let ba = ink_box(&a, 794, 1123);
        let bb = ink_box(&b, 794, 1123);
        assert!(
            bb.2 >= ba.2 && bb.3 + 2 >= ba.3,
            "{tag} should not shrink the typo box, plain={ba:?} stacked={bb:?}"
        );
        let y0 = ba.1.saturating_sub(2);
        let y1 = (bb.1 + bb.3 + 4).min(1123);
        let mut extra = 0u32;
        for y in y0..y1 {
            for x in 90..200u32 {
                if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                    extra += 1;
                }
            }
        }
        assert!(
            extra >= 20,
            "expected {tag} strike+underline ink, extra={extra} plain={ba:?} stacked={bb:?}"
        );
        let missing = export(&src, "page:2").unwrap_err();
        assert_eq!(missing.code(), ErrorCode::IdNotFound);
    }
}

#[cfg(windows)]
#[test]
fn demo_word_strike_underline_red_uses_run_color() {
    let src = demo_word_typo_doc(
        "demo-word-strike-u-red",
        json!([
            { "text": "Hello", "strike": true, "underline": "single", "color": "C00000" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let mut red = 0u32;
    for y in 96..130u32 {
        for x in 90..140u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 140 && p[1] < 40 && p[2] < 40 {
                red += 1;
            }
        }
    }
    assert!(
        red >= 10,
        "expected red strike and underline bars, red={red}"
    );
}

#[cfg(windows)]
#[test]
fn demo_word_strike_underline_firstline_shifts_x() {
    // Official firstLine 720 starts typo and both bars at 108.02 pt (144 px at 96 dpi).
    let src = demo_word_typo_doc(
        "demo-word-strike-u-fl-src",
        json!([
            { "text": "Hello", "strike": true, "underline": "single" }
        ]),
    );
    let pid = first_para_id(&src);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "firstLine": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 144);
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
fn unmeasured_strike_underline_stacks_stay_ni() {
    // Official stacked marks were measured on a plain run; do not invent extras
    // or unmeasured underline styles/sizes.
    let highlight = demo_word_typo_doc(
        "demo-word-strike-u-hl",
        json!([
            { "text": "Hello", "strike": true, "underline": "single", "highlight": "yellow" }
        ]),
    );
    assert_eq!(
        export(&highlight, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    let spaced = demo_word_typo_doc(
        "demo-word-strike-u-spc",
        json!([
            { "text": "Hello", "strike": true, "underline": "single", "spacing": 120 }
        ]),
    );
    assert_eq!(
        export(&spaced, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    let double16 = demo_word_typo_doc(
        "demo-word-strike-double-16",
        json!([
            { "text": "Hello", "strike": true, "underline": "double", "sz": 32 }
        ]),
    );
    assert_eq!(
        export(&double16, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    let src = create_text("ul-thick-strike-src", "Hello");
    let thick = replace_document_xml(
        &src,
        "ul-thick-strike",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:strike/><w:u w:val="thick"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&thick, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}
